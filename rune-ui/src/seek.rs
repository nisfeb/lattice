//! The one search box: pages, their text, memories and commands. Each
//! shortcut opens it on its own scope. What it lists is worked out when it
//! opens, when something is typed and when the ship is read again, and
//! kept, so a frame costs no search.

use super::*;

/// What the box looks through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    All,
    Pages,
    Memories,
    Commands,
}

/// One line of the list.
#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    /// A page or a memory, by its name, its text, or because it was open lately.
    Hit(search::Hit),
    Cmd(&'static str, &'static str),
    /// Makes the page typed, or the memory.
    New { path: String, memory: bool },
}

impl Row {
    /// The row's key on the screen, and what it is known by when the list changes under it.
    pub fn key(&self) -> String {
        match self {
            Row::Hit(h) => match &h.ship {
                Some((_, url)) => format!("jump-ship:{url}:{}", h.key),
                None if h.know => format!("jump-know:{}", h.key),
                None => format!("jump:{}", h.key),
            },
            Row::Cmd(id, _) => format!("cmd:{id}"),
            Row::New { .. } => "jump-create".to_owned(),
        }
    }
}

pub struct Seek {
    pub q: TextEdit,
    pub scope: Scope,
    pub rows: Vec<Row>,
    pub at: usize,
    /// Pages whose text is not held here, so was not looked through.
    pub skipped: usize,
}

impl Seek {
    /// The scope in force: `>` is for commands whatever is picked.
    pub fn scope(&self) -> Scope {
        if self.q.text.trim_start().starts_with('>') { Scope::Commands } else { self.scope }
    }
    /// What is looked for, without the `>`.
    pub fn words(&self) -> &str {
        let t = self.q.text.trim();
        t.strip_prefix('>').map_or(t, str::trim)
    }
}

/// Opens the box on `scope` with `text` in it.
pub fn open(s: &mut App, scope: Scope, text: &str) {
    let mut q = TextEdit::new(text);
    q.focused = true;
    s.edit.focused = false;
    s.global.mobile_drawer = None;
    s.seek = Some(Seek { q, scope, rows: Vec::new(), at: 0, skipped: 0 });
    look(s);
}

/// Looks for the same words in another scope.
pub fn turn(s: &mut App, scope: Scope) {
    if let Some(b) = &mut s.seek {
        if b.q.text.trim_start().starts_with('>') {
            b.q = TextEdit::new(b.words());
        }
        b.scope = scope;
        b.q.focused = true;
    }
    look(s);
}

/// The scope Ctrl+O opens on: the half that is showing.
pub fn here(s: &App) -> Scope {
    if s.memory { Scope::Memories } else { Scope::Pages }
}

/// Looks again for what is typed, and goes to the best answer.
fn look(s: &mut App) {
    refresh(s);
    if let Some(b) = &mut s.seek {
        b.at = 0;
    }
}

/// Looks again and stays on the row that was picked, for when what is held changed and not what is typed.
pub fn refresh(s: &mut App) {
    let Some(b) = &s.seek else { return };
    let (rows, skipped) = rows(s, b.words(), b.scope());
    let b = s.seek.as_mut().expect("it is open");
    let was = b.rows.get(b.at).map(Row::key);
    b.at = rows.iter().position(|r| Some(r.key()) == was).unwrap_or(b.at.min(rows.len().saturating_sub(1)));
    (b.rows, b.skipped) = (rows, skipped);
}

/// The pages and the memories, whichever half is showing: the names, then the texts held.
type Half<'a> = (&'a [String], &'a HashMap<String, Page>);
fn halves(s: &App) -> (Half<'_>, Half<'_>) {
    let (front, back) = ((s.names.as_slice(), &s.cache), (s.other.1.as_slice(), &s.other.2));
    if s.memory { (back, front) } else { (front, back) }
}

/// How well a name answers: its title before its folder, and the words side by side before the words apart. Less is
/// better, and `None` is not at all. All of them are in small letters.
fn rank(title: &str, path: &str, q: &str) -> Option<u8> {
    let all = |hay: &dyn Fn(&str) -> bool| q.split_whitespace().all(hay);
    if title.starts_with(q) {
        Some(0)
    } else if title.contains(q) {
        Some(1)
    } else if all(&|w| title.contains(w)) {
        Some(2)
    } else if all(&|w| title.contains(w) || path.contains(w)) {
        Some(3)
    } else {
        None
    }
}

/// The page typed, when there is none of exactly that name, or the memory.
pub fn creatable(s: &App, query: &str, memory: bool) -> Option<String> {
    let rn = api::real_name(query.trim())?;
    let (pages, knows) = halves(s);
    (!if memory { knows } else { pages }.0.contains(&rn.name)).then_some(rn.name)
}

/// The most names listed, and the most when the letters are only there in order.
const NAMES: usize = 30;
const LOOSE: usize = 8;

/// The list for a query: names, commands, then text, each with the best first. Also how many pages were not read.
pub fn rows(s: &App, query: &str, scope: Scope) -> (Vec<Row>, usize) {
    let q = query.trim().to_lowercase();
    if scope == Scope::Commands {
        return (commands(s, query).into_iter().map(|(id, label)| Row::Cmd(id, label)).collect(), 0);
    }
    let (pages, knows) = halves(s);
    let bare = |name: &str, know: bool| search::Hit {
        key: name.to_owned(),
        dpath: String::new(),
        scope: if know { "knowledge" } else { search::scope(s.shares.get(name).map(String::as_str)) },
        in_path: true,
        know,
        hits: 0,
        snip: String::new(),
        ship: None,
    };
    if q.is_empty() {
        // nothing typed: the pages opened last, newest first, without the one in front
        let open = s.open.as_ref().filter(|_| !s.memory).map(|p| p.name.as_str());
        let mut out: Vec<Row> = Vec::new();
        if scope != Scope::Memories {
            out.extend(s.prefs.recent.iter().filter(|n| Some(n.as_str()) != open && pages.0.contains(n)).map(|n| Row::Hit(bare(n, false))));
        } else {
            // memories are not kept as opened: the ones written last
            let mut last: Vec<&String> = knows.0.iter().collect();
            last.sort_by(|a, b| s.know_meta.get(*b).map(|m| &m.1).cmp(&s.know_meta.get(*a).map(|m| &m.1)).then(a.cmp(b)));
            out.extend(last.into_iter().take(10).map(|n| Row::Hit(bare(n, true))));
        }
        return (out, 0);
    }
    let filter = match scope {
        Scope::Pages => SearchFilter::Pages,
        Scope::Memories => SearchFilter::Memories,
        _ => SearchFilter::All,
    };
    let (mut text, skipped) = if q.chars().count() >= search::LEAST { gather(s, &q, filter) } else { (Vec::new(), 0) };
    search::sort(&mut text);

    let mut named: Vec<(u8, usize, search::Hit)> = Vec::new();
    let mut loose: Vec<(usize, usize, search::Hit)> = Vec::new();
    for (names, know) in [(pages.0, false), (knows.0, true)] {
        if filter == (if know { SearchFilter::Pages } else { SearchFilter::Memories }) {
            continue;
        }
        for name in names {
            let title = shown(s, name, know).title;
            let path = if know { name.to_lowercase() } else { format!("{name} {}", display_path(&s.dnames, name)).to_lowercase() };
            match rank(&title.to_lowercase(), &path, &q) {
                Some(r) => named.push((r, title.chars().count(), bare(name, know))),
                None => loose.extend(score(&title, &q).into_iter().chain(score(name, &q)).min().map(|c| (c, title.len(), bare(name, know)))),
            }
        }
    }
    named.sort_by(|a, b| (a.0, a.1, &a.2.key).cmp(&(b.0, b.1, &b.2.key)));
    let mut names: Vec<search::Hit> = named.into_iter().take(NAMES).map(|n| n.2).collect();
    // a page found by its name shows its line too, and is not listed again for its text
    let same = |a: &search::Hit, b: &search::Hit| a.key == b.key && a.know == b.know && a.ship == b.ship;
    // no name holds the words: one with the letters in their order may be the one meant, after the pages with the words
    if names.is_empty() {
        loose.retain(|l| !text.iter().any(|t| same(t, &l.2)));
        loose.sort_by(|a, b| (a.0, a.1, &a.2.key).cmp(&(b.0, b.1, &b.2.key)));
        loose.truncate(LOOSE);
    } else {
        loose.clear();
    }
    for n in &mut names {
        if let Some(i) = text.iter().position(|t| same(t, n)) {
            let t = text.remove(i);
            (n.hits, n.snip) = (t.hits, t.snip);
        }
    }
    // the other ships' names come with the search of their pages
    let (far, text): (Vec<_>, Vec<_>) = text.into_iter().partition(|t| t.ship.is_some() && t.in_path);
    let mut out: Vec<Row> = names.into_iter().chain(far).map(Row::Hit).collect();
    if scope == Scope::All {
        out.extend(commands(s, "").into_iter().filter(|c| rank(&c.1.to_lowercase(), "", &q).is_some()).map(|(id, label)| Row::Cmd(id, label)));
    }
    out.extend(text.into_iter().take(search::MOST).map(Row::Hit));
    out.extend(loose.into_iter().map(|n| Row::Hit(n.2)));
    let memory = scope == Scope::Memories || (scope == Scope::All && s.memory);
    out.extend(creatable(s, query, memory).map(|path| Row::New { path, memory }));
    (out, skipped)
}

/// What a row is called, and where it is. A memory goes by the last part of its key here, with the rest as its folder.
fn shown(s: &App, name: &str, know: bool) -> names::Shown {
    if !know {
        return page_shown_as(s, name);
    }
    let (dir, leaf) = name.rsplit_once('/').unwrap_or(("", name));
    names::Shown { title: leaf.to_owned(), folder: std::iter::once("Knowledge").chain(dir.split('/').filter(|d| !d.is_empty())).collect::<Vec<_>>().join(" / ") }
}

fn hit_name(s: &App, h: &search::Hit) -> names::Shown {
    if h.ship.is_some() { hit_shown(s, h) } else { shown(s, &h.key, h.know) }
}

/// Makes what is typed, as New page would.
pub fn make(s: &mut App) {
    let Some((text, memory)) = s.seek.as_ref().and_then(|b| b.rows.iter().find_map(|r| if let Row::New { memory, .. } = r { Some((b.q.text.trim().to_owned(), *memory)) } else { None })) else { return };
    s.seek = None;
    if memory != s.memory {
        flip(s);
        if memory != s.memory {
            return;
        }
    }
    s.prompt = Some(Prompt::New(newpage::NewPage::new(&text, String::new(), "md").into()));
    confirm(s);
}

/// Goes to the row of that key: the list may have changed since it was drawn.
fn go(s: &mut App, key: &str, tab: bool, tx: &mut Tx) {
    let Some(row) = s.seek.as_ref().and_then(|b| b.rows.iter().find(|r| r.key() == key)).cloned() else { return };
    match row {
        Row::Cmd(id, _) => run_command(s, id, tx),
        Row::New { .. } if tab => {}
        Row::New { .. } => make(s),
        Row::Hit(h) => {
            s.seek = None;
            go_hit(s, &h, tab);
            if s.memory == h.know && h.ship.is_none() {
                s.files.reveal(&h.key, tx);
            }
        }
    }
}

/// Moves what is typed to the sidebar, where it stays while its results are worked through.
fn keep(s: &mut App) {
    let Some(b) = s.seek.take() else { return };
    s.search_filter = match b.scope() {
        Scope::Pages => SearchFilter::Pages,
        Scope::Memories => SearchFilter::Memories,
        _ => SearchFilter::All,
    };
    s.squery = TextEdit::new(b.words());
    open_search(s);
}

fn key(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    // a search shortcut turns the open box to its scope
    if let Some(scope) = chord(s, ev).and_then(|c| search_scope(s, &c)) {
        turn(s, scope);
        return true;
    }
    let Some(b) = &mut s.seek else { return false };
    let n = b.rows.len();
    match ev.key {
        Key::Down | Key::Up if n > 0 => {
            b.at = (b.at + if ev.key == Key::Down { 1 } else { n - 1 }) % n;
            tx.scroll_into_view_in("jump-rows", b.rows[b.at].key());
        }
        Key::Down | Key::Up => {}
        // Shift-Return makes the typed name whatever was found
        Key::Enter if ev.mods.shift && b.rows.iter().any(|r| matches!(r, Row::New { .. })) => make(s),
        // Ctrl-Return opens the page chosen in a new tab
        Key::Enter => {
            let Some(at) = b.rows.get(b.at).map(Row::key) else { return true };
            go(s, &at, ev.mods.cmd || ev.mods.ctrl, tx);
        }
        Key::Escape => s.seek = None,
        _ => return false,
    }
    true
}

/// How high a scope is under a finger.
const TOUCH: f32 = 40.0;

/// How much of a page the preview shows, and how much of it stands before the match.
const PREVIEW: usize = 5000;
const BEFORE: usize = 400;

/// The part of a page to show for a match at `at`: from the start of a block a little before it. A fence is not cut.
fn window(body: &str, at: Option<usize>) -> std::ops::Range<usize> {
    let floor = |mut i: usize| {
        while !body.is_char_boundary(i) {
            i -= 1;
        }
        i
    };
    let from = match at.filter(|at| *at > BEFORE * 2) {
        None => 0,
        Some(at) => {
            let near = floor(at - BEFORE);
            let start = body[near..at].find("\n\n").map(|i| near + i + 2).or_else(|| body[near..at].rfind('\n').map(|i| near + i + 1)).unwrap_or(near);
            // inside a fence it starts where the fence does, unless that is far off
            let (mut fence, mut pos) = (None, 0);
            for line in body[..start].split_inclusive('\n') {
                if line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~") {
                    fence = if fence.is_some() { None } else { Some(pos) };
                }
                pos += line.len();
            }
            fence.filter(|f| start - f < PREVIEW / 2).unwrap_or(start)
        }
    };
    from..floor((from + PREVIEW).min(body.len()))
}

/// Where the words are in a page's own text: the whole of what is typed, or else the first word there is.
fn first(body: &str, q: &str) -> Option<usize> {
    let fold = rune_kit::search::Fold::default();
    std::iter::once(q).chain(q.split_whitespace().filter(|w| w.chars().count() >= search::LEAST)).filter(|w| !w.is_empty()).find_map(|w| fold.find(body, w).first().map(|r| r.start))
}

/// What the picked row is, on the right of the list.
fn preview(s: &App, b: &Seek, k: &Kit) -> El {
    let c = &k.c;
    let quiet = |t: String| text(t).font(k.ty.small).color(c.text_muted).wrap();
    let head = |over: String, title: String| col().w_full().gap(3.0).child(quiet(over)).child(text(title).font(rune::TextStyle::new(17.0, 600.0)).color(c.text_base).wrap());
    let pane = col().key("jump-preview").w_full().min_w(0.0).padding(16.0).gap(10.0);
    let q = b.words();
    let h = match b.rows.get(b.at) {
        None if q.is_empty() => return pane,
        None => return pane.child(quiet("Nothing matches that.".into())),
        Some(Row::New { memory, .. }) if b.rows.len() == 1 => {
            return pane.child(quiet(format!("No match. Press Enter to make a {} with this name.", if *memory { "memory" } else { "page" })));
        }
        Some(Row::New { path, memory }) => return pane.child(head(if *memory { "New memory" } else { "New page" }.into(), q.to_owned())).child(quiet(format!("Saved as {path}"))),
        Some(Row::Cmd(id, label)) => return pane.child(head("Command".into(), (*label).to_owned())).children(command_shortcut(id).map(|keys| quiet(keys.to_owned()))),
        Some(Row::Hit(h)) => h,
    };
    let name = hit_name(s, h);
    let over = match &h.ship {
        Some((label, _)) if name.folder.is_empty() => label.clone(),
        Some((label, _)) => format!("{label} / {}", name.folder),
        None if name.folder.is_empty() => "Pages".into(),
        None => name.folder.clone(),
    };
    let mut pane = pane.child(head(over, name.title.clone()));
    let (pages, knows) = halves(s);
    let page = if h.know { knows } else { pages }.1.get(&h.key).filter(|_| h.ship.is_none());
    let plain = |t: String| {
        let spans = highlight_spans(&t, q, k);
        rune::rich(t, spans).font(k.ty.ui.lh(21.0)).color(c.text_base).wrap_anywhere()
    };
    pane = pane.child(match page {
        Some(p) if p.kind == "md" => {
            let style = page_style_for(k, &s.prefs.read_font);
            rune::memo("jump-md", (&p.body, q, &name.title, s.memory, s.pics_gen, s.tlon_groups_rev, &style, rune_kit::math::version("jump-md")), || {
                let cut = window(&p.body, first(&p.body, q));
                let part = &p.body[cut.clone()];
                // the page's first heading is over it already
                let part = part.strip_prefix(&format!("# {}\n", name.title)).filter(|_| cut.start == 0).unwrap_or(part);
                let src = reader_src(part, s);
                let mut found = find_in(&src, q);
                if found.is_empty() {
                    found = q.split_whitespace().filter(|w| w.chars().count() >= search::LEAST).flat_map(|w| find_in(&src, w)).collect();
                }
                let mark = rune_kit::Highlight::new().bg(sel_tint(k)).fg(c.text_accent);
                let pics = s.pics.clone();
                let md = style_tlon_links(Markdown::new(src).highlights(found.into_iter().map(|r| (r, mark.clone())).collect::<Vec<_>>()).images(move |src| pics.get(src).cloned()).style(style.clone()), &s.tlon_groups, k).tasks_read_only();
                rune_kit::math::collect("jump-md", || md.build(k))
            })
        }
        // a map's text is its numbers: only the line that was found says anything
        Some(p) if p.kind != "geojson" => {
            let body = search::text_of(&p.kind, &p.body);
            plain(body[window(&body, first(&body, q))].to_owned())
        }
        _ if h.snip.is_empty() => quiet(if page.is_some() { "A map." } else { "Its text is not on this device yet." }.into()),
        _ => plain(clean_search_snippet(&h.snip)),
    });
    let saved = s.know_meta.get(&h.key).filter(|_| h.know).and_then(|m| changes::day_and_time(&m.1, (api::now_millis() / 1000) as i64, api::utc_offset_secs()));
    let opened = page.filter(|_| !h.know).and_then(|_| home::opened(s, &h.key));
    pane.children(opened.map(quiet)).children(saved.map(|(day, _)| quiet(format!("Saved {}", if matches!(day.as_str(), "Today" | "Yesterday") { day.to_lowercase() } else { day }))))
}

fn row_view(s: &App, b: &Seek, i: usize, mobile: bool, k: &Kit) -> El {
    let c = &k.c;
    let q = b.words();
    let r = &b.rows[i];
    let marked = |t: String, font: rune::TextStyle, color: rune::Color| {
        let spans = highlight_spans(&t, q, k);
        rune::rich(t, spans).font(font).color(color)
    };
    let title = |t: String| marked(t, k.ty.ui_medium, c.text_base).truncate().min_w(0.0);
    let line = || row().w_full().min_w(0.0).gap(8.0).center_y();
    let (icon, tint, said, body) = match r {
        Row::Hit(h) => {
            let name = hit_name(s, h);
            let kind = if h.know { "" } else { halves(s).0.1.get(&h.key).map_or("md", |p| p.kind.as_str()) };
            let (icon, tint) = if h.know { (&head::KNOW, c.text_accent) } else { head::kind_icon_color(kind) };
            // only a page someone else can read says so
            let shared = (h.scope == "urbit" || h.scope == "clearweb").then(|| share_tag(h.scope, k));
            let ship = h.ship.as_ref().map(|(label, _)| text(label.clone()).font(k.ty.text_xsmall_medium).color(c.text_accent).truncate().max_w(110.0).min_w(0.0));
            let near = name.folder.rsplit(" / ").next().unwrap_or_default().to_owned();
            let top = line()
                .child(title(name.title.clone()))
                .children(ship)
                .children(shared)
                .child(if mobile { el().grow(1.0) } else { text(near).font(k.ty.small).color(c.text_muted).truncate().w(0.0).grow(1.0).min_w(0.0).align(rune::Align::End) });
            let mut body = col().grow(1.0).min_w(0.0).gap(1.0).child(top);
            if mobile && !name.folder.is_empty() {
                body = body.child(text(name.folder.clone()).font(k.ty.small).color(c.text_muted).truncate().min_w(0.0));
            }
            if !h.snip.is_empty() {
                let snip = marked(clean_search_snippet(&h.snip), k.ty.small, c.text_muted);
                body = body.child(if mobile { snip.wrap_anywhere() } else { snip.truncate().min_w(0.0) });
            }
            let mut said = name.said();
            if h.scope == "clearweb" || h.scope == "urbit" {
                said.push_str(if h.scope == "urbit" { ", shared" } else { ", on the web" });
            }
            (icon, tint, said, body)
        }
        Row::Cmd(id, label) => {
            let keys = command_shortcut(id).filter(|_| !mobile).unwrap_or(if b.scope() == Scope::Commands { "" } else { "Command" });
            (&ribbon::TERM, c.icon_muted, (*label).to_owned(), line().grow(1.0).child(title((*label).to_owned())).child(el().grow(1.0)).child(text(keys).font(k.ty.small).color(c.text_muted)))
        }
        Row::New { path, memory } => {
            let what = format!("New {} \u{201c}{q}\u{201d}", if *memory { "memory" } else { "page" });
            let keys = (!mobile && b.rows.len() > 1).then(|| text("Shift+Return").font(k.ty.small).color(c.text_muted));
            (&head::PLUS, c.text_accent, format!("Create {path}"), line().grow(1.0).child(text(what).font(k.ty.ui_medium).color(c.text_accent).truncate().min_w(0.0)).child(el().grow(1.0)).children(keys))
        }
    };
    let on = i == b.at && !mobile;
    let (press, middle) = (r.key(), r.key());
    let mut out = row()
        .key(r.key())
        .role("button")
        .label(said)
        .w_full()
        .min_w(0.0)
        .min_h(if mobile { 44.0 } else { 30.0 })
        .px(10.0)
        .py(5.0)
        .gap(8.0)
        .items_start()
        .radius(k.radius.sm)
        .cursor(rune::Cursor::Pointer)
        .on_press_tx(move |s: &mut App, tx| go(s, &press, false, tx))
        .on_middle_press(move |s: &mut App, tx| go(s, &middle, true, tx))
        .child(el().pt(2.0).child(rune::icon(icon, 14.0).color(tint).a11y_hidden()))
        .child(body);
    if !mobile {
        // the pointer moving picks a row: a list that scrolls under a still one does not
        out = out.on_pointer_move(move |s: &mut App, _| {
            if let Some(b) = s.seek.as_mut().filter(|b| b.at != i) {
                b.at = i;
            }
        });
    }
    if on { out.fill(sel_tint(k)).border(1.0, sel_border(k)) } else { out.border(1.0, rune::Color::TRANSPARENT).hover(c.hover) }
}

/// The box, over everything.
pub fn view(s: &App, k: &Kit, band: f32, layer: &mut Vec<El>) {
    let Some(b) = &s.seek else { return };
    let c = &k.c;
    let mobile = is_mobile_width(s.global.viewport_w);
    let scope = b.scope();
    let mut field = TextInput::new(&b.q)
        .label("Search")
        .placeholder(if mobile { "Search everything" } else { "Search, or > for commands" })
        .leading_icon(&head::SEARCH)
        .plain()
        .height(if mobile { 44.0 } else { 40.0 })
        .text_style(rune::TextStyle::new(if mobile { 16.0 } else { 15.0 }, 400.0))
        .active_descendant(b.rows.get(b.at).map(Row::key))
        .on_edit(|s: &mut App| &mut s.seek.as_mut().expect("the search is open").q)
        .on_change(|s: &mut App, tx| {
            look(s);
            if let Some(r) = s.seek.as_ref().and_then(|b| b.rows.first()) {
                tx.scroll_into_view_in("jump-rows", r.key());
            }
        })
        .on_key(key);
    if !mobile {
        field = field.trailing(text("Esc").font(k.ty.small).color(c.text_muted));
    }
    let mut top = row().w_full().min_w(0.0).gap(6.0).center_y().px(if mobile { 6.0 } else { 8.0 }).border_sides([0.0, 0.0, 1.0, 0.0], c.border_weak).child(field.build(k).w_full().grow(1.0).min_w(0.0).key("jump-q"));
    if mobile {
        top = top.child(IconButton::new(&head::X).control_size(ControlSize::Large).variant(IconButtonVariant::GhostMuted).label("Close the search").help("Close").on_press(|s: &mut App| s.seek = None).build(k).key("jump-close"));
    }
    let mut scopes = row().key("jump-scopes").role("group").label("What to search").gap(4.0).flex_wrap().grow(1.0).min_w(0.0);
    for (at, label, key) in [(Scope::All, "All", "jump-all"), (Scope::Pages, "Pages", "jump-pages"), (Scope::Memories, "Memories", "jump-memories"), (Scope::Commands, "Commands", "jump-commands")] {
        // a reader with no memories is not asked about them
        if at == Scope::Memories && !usable(s, "half") {
            continue;
        }
        let pill = seg_pill(label, scope == at, k).key(key).on_press(move |s: &mut App| turn(s, at));
        scopes = scopes.child(if mobile { pill.h(TOUCH) } else { pill });
    }
    if s.ships.len() > 1 && !cfg!(target_arch = "wasm32") && scope != Scope::Commands {
        let all = s.global.search_all_ships;
        scopes = scopes.child(
            seg_pill("All ships", all, k)
                .key("jump-all-ships")
                .on_press(move |s: &mut App| {
                    s.global.search_all_ships = !all;
                    look(s);
                })
                .h(if mobile { TOUCH } else { 24.0 }),
        );
    }
    let pin = (!mobile && scope != Scope::Commands && !b.words().is_empty())
        .then(|| Button::new("Keep in sidebar").icon(&topbar::PANE_LEFT).control_size(ControlSize::Small).variant(ButtonVariant::Ghost).on_press(keep).build(k).key("jump-keep"));
    let scopes = row().w_full().min_w(0.0).gap(8.0).px(12.0).py(8.0).center_y().border_sides([0.0, 0.0, 1.0, 0.0], c.border_weak).child(scopes).children(pin);

    let quiet = |t: String| text(t).font(k.ty.small).color(c.text_muted).px(10.0).py(6.0).wrap();
    let mut list = col().key("jump-list").w_full().min_w(0.0).gap(1.0).padding(6.0);
    let blank = b.words().is_empty() && scope != Scope::Commands;
    if blank && !b.rows.is_empty() {
        list = list.child(quiet(if scope == Scope::Memories { "Saved lately" } else { "Recent" }.into()));
    }
    if b.rows.is_empty() {
        list = list.child(quiet(if blank { "Nothing here yet." } else if scope == Scope::Commands { "No command matches that." } else { "Nothing matches that." }.into()));
    }
    for i in 0..b.rows.len() {
        if matches!(b.rows[i], Row::New { .. }) && i > 0 {
            list = list.child(el().w_full().py(4.0).child(Divider::horizontal().build(k)));
        }
        list = list.child(row_view(s, b, i, mobile, k));
    }
    if b.skipped > 0 {
        list = list.child(quiet(format!("The text of {} is not on this device yet, so it was not searched.", if b.skipped == 1 { "1 page".into() } else { format!("{} pages", b.skipped) })));
    }
    let list = col().key("jump-rows").min_w(0.0).min_h(0.0).child(list).scroll(ScrollSpec { stick_bottom: false }).scroll_bar(k);
    if mobile {
        // the whole of the window but the bar along the bottom
        layer.push(
            col()
                .key("jump")
                .role("dialog")
                .label("Search")
                .pin(Some(0.0), Some(band), Some(0.0), Some(MOB_BAR_H))
                .fill(c.bg_base)
                .child(top)
                .child(scopes)
                // not modal: the bar along the bottom still works under it
                .child(list.w_full().grow(1.0)),
        );
        return;
    }
    let h = if s.global.viewport_h > 0.0 { (s.global.viewport_h - 180.0).clamp(160.0, 360.0) } else { 360.0 };
    let panes = row().w_full().h(h).min_h(0.0).child(list.h_full().w_frac(0.56)).child(
        // it starts at its top for each row
        col().key(format!("jump-pane:{}", b.rows.get(b.at).map(Row::key).unwrap_or_default())).h_full().w(0.0).grow(1.0).min_w(0.0).min_h(0.0).border_sides([0.0, 0.0, 0.0, 1.0], c.border_weak).child(preview(s, b, k)).scroll(ScrollSpec { stick_bottom: false }).scroll_bar(k),
    );
    let panel = k.elevate(
        col().key("jump").role("dialog").label("Search").w_full().max_w(780.0).radius(k.radius.lg).clip_rounded(k.radius.lg).fill(c.bg_base).child(top).child(scopes).child(panes).token_motion(k.motion.overlay),
        &k.elevation.overlay,
    );
    layer.push(el().key("jump-scrim").absolute(0.0, 0.0).w_full().h_full().fill(c.scrim).token_motion(k.motion.overlay).a11y_hidden());
    layer.push(el().key("jump-layer").absolute(0.0, 0.0).w_full().h_full().padding(16.0).center().child(panel.modal(true, |s: &mut App| s.seek = None)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::sample;

    fn keys(s: &App) -> Vec<String> {
        s.seek.as_ref().map(|b| b.rows.iter().map(Row::key).collect()).unwrap_or_default()
    }
    fn window_of(s: App, w: f32) -> rune::Runtime<App> {
        let mut rt = rune::Runtime::new(s, crate::view, (w, 844.0), rune::Env::new(true, 1.0));
        rt.state.global.viewport_w = w;
        rt.frame(0.0);
        rt
    }
    fn press(rt: &mut rune::Runtime<App>, key: Key, mods: rune::Mods, t: f64) {
        rt.key(KeyEvent { key, mods });
        rt.frame(t);
    }
    fn cmd(c: char, shift: bool) -> KeyEvent {
        KeyEvent { key: Key::Command(c), mods: rune::Mods { cmd: true, ctrl: true, shift, ..rune::Mods::default() } }
    }

    #[test]
    fn each_shortcut_opens_the_one_box_on_its_own_scope() {
        for (c, shift, scope) in [('o', false, Scope::Pages), ('f', true, Scope::All), ('p', false, Scope::Commands), ('k', false, Scope::Commands)] {
            let mut s = sample("welcome");
            assert!(on_key(&mut s, &cmd(c, shift), &mut Tx::default()), "{c}");
            assert_eq!(s.seek.as_ref().map(|b| b.scope()), Some(scope), "{c}");
        }
        let mut s = sample("welcome");
        flip(&mut s);
        on_key(&mut s, &cmd('o', false), &mut Tx::default());
        assert_eq!(s.seek.as_ref().map(|b| b.scope()), Some(Scope::Memories), "Ctrl+O stays in the half that is showing");
    }

    #[test]
    fn a_shortcut_in_the_open_box_turns_it_and_keeps_the_words() {
        let mut s = sample("welcome");
        open(&mut s, Scope::Pages, "budge");
        let mut rt = window_of(s, 1200.0);
        for (i, (c, shift, scope)) in [('p', false, Scope::Commands), ('f', true, Scope::All), ('o', false, Scope::Pages)].into_iter().enumerate() {
            let ev = cmd(c, shift);
            rt.key(ev);
            rt.frame(0.1 * (i + 1) as f64);
            let b = rt.state.seek.as_ref().unwrap();
            assert_eq!((b.scope(), b.words()), (scope, "budge"), "{c}");
        }
    }

    #[test]
    fn names_come_before_text_and_a_mark_turns_to_commands() {
        let mut s = sample("welcome");
        s.cache.insert("aaa".into(), Page { name: "aaa".into(), body: "The budget is not here, the budget.\n".into(), kind: "md".into(), rev: 1 });
        s.names.push("aaa".into());
        open(&mut s, Scope::All, "budget");
        let k = keys(&s);
        assert_eq!(k[0], "jump:budget");
        assert!(k.contains(&"jump:aaa".to_owned()) && k.iter().filter(|x| *x == "jump:budget").count() == 1, "{k:?}");
        // the text names nothing: a name that is typed whole is not offered again
        assert!(!k.contains(&"jump-create".to_owned()));
        // commands by their words, only when something is typed
        open(&mut s, Scope::All, "template");
        assert!(keys(&s).contains(&"cmd:template".to_owned()), "{:?}", keys(&s));
        open(&mut s, Scope::All, "");
        assert!(keys(&s).iter().all(|k| !k.starts_with("cmd:")));
        open(&mut s, Scope::Pages, "template");
        assert!(keys(&s).iter().all(|k| !k.starts_with("cmd:")));
        // the mark is for commands wherever it is typed, and nothing is made from there
        open(&mut s, Scope::Pages, "> template");
        assert_eq!((s.seek.as_ref().unwrap().scope(), keys(&s)[0].as_str()), (Scope::Commands, "cmd:template"));
        assert!(!keys(&s).contains(&"jump-create".to_owned()));
        // both halves are looked through at once
        open(&mut s, Scope::All, "answers");
        assert_eq!(keys(&s)[0], "jump-know:feedback/short-answers");
        open(&mut s, Scope::Pages, "short-answers");
        assert_eq!(keys(&s), ["jump-create"]);
    }

    #[test]
    fn a_page_with_the_words_comes_before_a_name_with_only_the_letters() {
        let mut s = sample("welcome");
        for (n, b) in [("aaa", "The outside tap runs.\n"), ("t-r-a-p", "Nothing.\n")] {
            s.cache.insert(n.into(), Page { name: n.into(), body: b.into(), kind: "md".into(), rev: 1 });
            s.names.push(n.into());
        }
        open(&mut s, Scope::Pages, "tap");
        assert_eq!(keys(&s)[..2], ["jump:aaa", "jump:t-r-a-p"]);
        // with no text to find, the letters are enough
        s.cache.remove("aaa");
        open(&mut s, Scope::Pages, "tap");
        assert_eq!(keys(&s)[0], "jump:t-r-a-p");
    }

    #[test]
    fn a_page_is_found_by_what_it_is_called_and_by_its_folder() {
        let mut s = sample("welcome");
        s.cache.insert("g/p1".into(), Page { name: "g/p1".into(), body: "# Garden plan\n\nWords.\n".into(), kind: "md".into(), rev: 1 });
        s.names.push("g/p1".into());
        open(&mut s, Scope::Pages, "garden plan");
        assert_eq!(keys(&s)[0], "jump:g/p1");
        assert_eq!((rank("garden plan", "projects/garden/x", "plan"), rank("garden plan", "", "plan garden"), rank("garden plan", "projects/x", "projects plan"), rank("garden plan", "p", "zz")), (Some(1), Some(2), Some(3), None));
        assert_eq!(rank("garden plan", "", "gard"), Some(0));
    }

    #[test]
    fn the_row_picked_stays_picked_when_what_is_held_changes() {
        let mut s = sample("welcome");
        open(&mut s, Scope::Pages, "budge");
        let last = keys(&s).len() - 1;
        assert_eq!(keys(&s)[last], "jump-create");
        s.seek.as_mut().unwrap().at = last;
        for n in ["budgets/a", "budgets/b"] {
            s.names.push(n.into());
        }
        refresh(&mut s);
        let b = s.seek.as_ref().unwrap();
        assert!(b.at > last && b.rows[b.at].key() == "jump-create");
    }

    #[test]
    fn return_opens_ctrl_return_opens_a_tab_and_shift_return_makes() {
        let none = rune::Mods::default();
        let start = |q: &str, scope| {
            let mut s = sample("welcome");
            open(&mut s, scope, q);
            window_of(s, 1200.0)
        };
        let open_name = |rt: &rune::Runtime<App>| rt.state.open.as_ref().map(|p| p.name.clone()).unwrap_or_default();

        let mut rt = start("budge", Scope::Pages);
        let tabs = rt.state.tabs.len();
        press(&mut rt, Key::Enter, none, 0.1);
        assert_eq!((open_name(&rt).as_str(), rt.state.tabs.len(), rt.state.seek.is_none()), ("budget", tabs, true));

        let mut rt = start("budge", Scope::Pages);
        press(&mut rt, Key::Enter, rune::Mods { cmd: true, ctrl: true, ..none }, 0.1);
        assert_eq!((open_name(&rt).as_str(), rt.state.tabs.len()), ("budget", tabs + 1));

        let mut rt = start("budge", Scope::Pages);
        press(&mut rt, Key::Enter, rune::Mods { shift: true, ..none }, 0.1);
        assert_eq!(open_name(&rt), "budge");

        // the last row makes it too, and the arrows go round
        let mut rt = start("budge", Scope::Pages);
        press(&mut rt, Key::Up, none, 0.1);
        press(&mut rt, Key::Enter, none, 0.2);
        assert_eq!(open_name(&rt), "budge");

        // a memory found from the pages turns to the memories, and one is made there
        let mut rt = start("short-answers", Scope::All);
        press(&mut rt, Key::Enter, none, 0.1);
        assert_eq!((open_name(&rt).as_str(), rt.state.memory), ("feedback/short-answers", true));
        let mut rt = start("project/new-one", Scope::Memories);
        press(&mut rt, Key::Enter, rune::Mods { shift: true, ..none }, 0.1);
        assert_eq!((open_name(&rt).as_str(), rt.state.memory), ("project/new-one", true));

        // Escape leaves everything as it was
        let mut rt = start("budge", Scope::Pages);
        press(&mut rt, Key::Escape, none, 0.1);
        assert_eq!((open_name(&rt).as_str(), rt.state.seek.is_none()), ("welcome", true));
    }

    #[test]
    fn looking_at_a_preview_opens_nothing() {
        let mut s = sample("welcome");
        s.prefs.recent = vec!["welcome".into()];
        open(&mut s, Scope::Pages, "o");
        let mut rt = window_of(s, 1200.0);
        for i in 0..4 {
            press(&mut rt, Key::Down, rune::Mods::default(), 0.1 * f64::from(i + 1));
        }
        assert_eq!((rt.state.prefs.recent.as_slice(), rt.state.open.as_ref().unwrap().name.as_str()), (["welcome".to_owned()].as_slice(), "welcome"));
        assert!(rt.elements().iter().any(|e| e.key.as_deref() == Some("jump-preview")));
        // and the phone has none
        let mut s = sample("welcome");
        open(&mut s, Scope::Pages, "o");
        s.global.viewport_w = 390.0;
        assert!(window_of(s, 390.0).elements().iter().all(|e| e.key.as_deref() != Some("jump-preview")));
    }

    #[test]
    fn what_is_kept_in_the_sidebar_is_what_was_searched() {
        let mut s = sample("welcome");
        open(&mut s, Scope::Memories, "answers");
        keep(&mut s);
        assert!(s.seek.is_none() && s.over == Some(Over::Search));
        assert_eq!((s.squery.text.as_str(), s.search_filter == SearchFilter::Memories), ("answers", true));
        assert_eq!(s.shits.iter().map(|h| h.key.as_str()).collect::<Vec<_>>(), ["feedback/short-answers"]);
    }

    #[test]
    fn the_preview_starts_a_little_before_the_match() {
        assert_eq!(window("short", Some(2)), 0..5);
        let body = format!("{}The \u{c9}t\u{e9} garden.\n{}", "Word \u{e9}\u{e9}\u{e9}.\n\n".repeat(200), "after \u{e9}\n".repeat(2000));
        // a query outside ascii, in another case, in a page outside ascii
        let at = first(&body, "\u{e9}t\u{c9}").unwrap();
        assert!(body[at..].starts_with("\u{c9}t\u{e9}"));
        let w = window(&body, Some(at));
        assert!(w.start > 0 && w.start < at && at - w.start <= BEFORE && w.len() <= PREVIEW && body[w.clone()].starts_with("Word"), "{w:?}");
        // a match in a fence takes the fence with it
        let code = format!("{}```\n{}needle\n```\n", "text\n\n".repeat(200), "line\n\n".repeat(150));
        let w = window(&code, first(&code, "needle"));
        assert!(code[w].starts_with("```\n"));
        // deep in one long line there is no line to start from
        let long = format!("{}needle{}", "word ".repeat(2000), " word".repeat(2000));
        let at = first(&long, "needle").unwrap();
        assert!(window(&long, Some(at)).contains(&at));
        // the words apart, when they are not side by side
        assert_eq!(first("one two three", "three two"), Some(8));
        assert_eq!(first("one", "zz"), None);
    }

    #[test]
    fn only_a_page_others_can_read_is_marked() {
        let mut s = sample("welcome");
        s.shares.clear();
        s.shares.insert("budget".into(), "clearweb".into());
        open(&mut s, Scope::Pages, "budget");
        let texts = |rt: &rune::Runtime<App>| rt.elements().iter().filter_map(|e| e.text.clone()).collect::<Vec<_>>();
        assert!(texts(&window_of(s, 1200.0)).contains(&"On the web".to_owned()));
        let mut s = sample("welcome");
        s.shares.clear();
        open(&mut s, Scope::Pages, "budget");
        assert!(texts(&window_of(s, 1200.0)).iter().all(|t| t != "On the web" && t != "private" && t != "Shared"));
    }
}

//! The New page dialog: a title, the folder it goes in and its kind. It says
//! where the page will be kept, or that its name is taken, while it is typed.

use super::*;
use std::collections::HashSet;

/// The kinds named in the dialog, each with what it is written in. The rest are under More.
const KINDS: [(&str, &str); 5] = [("md", "Markdown"), ("fodt", "Writer, .fodt"), ("fods", ".fods"), ("geojson", ".geojson"), ("scad", ".scad")];

pub struct NewPage {
    pub title: TextEdit,
    /// The folder it goes in, empty for the top. A folder made here is held
    /// as typed, and is only a place in a path until the page is made.
    pub dir: String,
    pub kind: &'static str,
    picking: bool,
    more: bool,
    /// The name of a folder being made.
    pub naming: Option<TextEdit>,
}

/// What a title comes to.
#[derive(Debug, PartialEq)]
enum Name {
    Empty,
    /// It has nothing a path can keep.
    Nothing,
    Taken(String),
    Free(api::RealName),
}

/// `typed` in the folder `dir`, or from the top when it starts with a slash.
fn join(dir: &str, typed: &str) -> String {
    let t = typed.trim();
    if dir.is_empty() || t.starts_with('/') { t.to_owned() } else { format!("{dir}/{t}") }
}

impl NewPage {
    pub fn new(title: &str, dir: String, kind: &'static str) -> Self {
        let mut title = TextEdit::new(title);
        title.focused = true;
        NewPage { title, dir, kind, picking: false, more: !KINDS.iter().any(|(k, _)| *k == kind), naming: None }
    }

    fn name(&self, s: &App) -> Name {
        // a memory's folder is in its title, so one that ends in a slash has no title yet
        let t = self.title.text.trim();
        if api::trim_name_path(t).is_empty() || (s.memory && t.ends_with('/')) {
            return Name::Empty;
        }
        match api::real_name(&join(&self.dir, t)) {
            None => Name::Nothing,
            Some(rn) if s.names.contains(&rn.name) => Name::Taken(rn.name),
            Some(rn) => Name::Free(rn),
        }
    }

    /// The page to make, or why there is none.
    pub fn real(&self, s: &App) -> Result<api::RealName, &'static str> {
        match self.name(s) {
            Name::Free(rn) => Ok(rn),
            Name::Empty => Err("give it a title"),
            Name::Nothing => Err("that name has nothing a path can keep"),
            Name::Taken(_) if s.memory => Err("there is a memory of that name"),
            Name::Taken(_) => Err("there is a page of that name"),
        }
    }
}

/// Opens the dialog, in the folder showing or beside the open page.
pub fn ask(s: &mut App, kind: &'static str) {
    if no_node(s) {
        return;
    }
    let dir = match (&s.folder, &s.open) {
        (Some(f), None) => f.clone(),
        // another ship's page is in none of this one's folders
        (_, Some(p)) if s.remote.is_none() => p.name.rsplit_once('/').map_or(String::new(), |(d, _)| d.to_owned()),
        _ => String::new(),
    };
    s.prompt = Some(Prompt::New(if s.memory {
        // a memory's folder is only the start of its name
        NewPage::new(&if dir.is_empty() { dir } else { format!("{dir}/") }, String::new(), "md").into()
    } else {
        NewPage::new("", dir, kind).into()
    }));
}

/// What a page of a kind starts with.
pub fn blank(kind: &str, rn: &api::RealName) -> String {
    let leaf = if rn.dname.is_empty() { rn.name.rsplit('/').next().unwrap_or(&rn.name) } else { rn.dname.as_str() };
    match kind {
        "fodt" => writer::BLANK_FODT.to_owned(),
        "fods" => sheet::BLANK_FODS.to_owned(),
        "scad" => scad::BLANK_SCAD.to_owned(),
        "geojson" => "{\"type\":\"FeatureCollection\",\"lattice\":{},\"features\":[\n]}\n".to_owned(),
        "md" | "gmi" => format!("# {leaf}\n"),
        "html" => {
            let safe = leaf.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
            format!("<!doctype html>\n<meta charset=\"utf-8\">\n<title>{safe}</title>\n<h1>{safe}</h1>\n")
        }
        _ => "\n".to_owned(),
    }
}

/// Every folder, by the name it shows under.
fn folders(s: &App) -> Vec<(String, String)> {
    let mut all: HashSet<&str> = s.dirs.iter().map(String::as_str).filter(|d| !d.is_empty()).collect();
    for n in &s.names {
        if let Some((d, _)) = n.rsplit_once('/') {
            all.extend(head::chain(d));
        }
    }
    let mut all: Vec<(String, String)> = all.into_iter().map(|d| (folder_name(s, d), d.to_owned())).collect();
    all.sort_by(|a, b| rune_kit::natural_cmp(&a.0, &b.0).then_with(|| a.1.cmp(&b.1)));
    all
}

fn folder_name(s: &App, dir: &str) -> String {
    if dir.is_empty() { "Top level".into() } else { display_path(&s.dnames, dir).replace('/', " / ") }
}

fn held(s: &mut App) -> Option<&mut NewPage> {
    match &mut s.prompt {
        Some(Prompt::New(n)) => Some(n),
        _ => None,
    }
}

fn pick(s: &mut App, dir: String) {
    if let Some(n) = held(s) {
        n.dir = dir;
        n.picking = false;
        n.naming = None;
        n.title.focused = true;
    }
}

/// Puts the page in the folder typed. One of that name already there is the one picked.
fn add_folder(s: &mut App) {
    let Some(typed) = held(s).and_then(|n| n.naming.as_ref().map(|t| (join(&n.dir, t.text.trim_end_matches(|c: char| c == '/' || c.is_whitespace())), t.text.trim().is_empty()))) else { return };
    match api::real_name(&typed.0) {
        Some(rn) if !typed.1 => {
            let dir = if folders(s).iter().any(|(_, d)| *d == rn.name) { rn.name } else { api::trim_name_path(&typed.0).to_owned() };
            pick(s, dir);
        }
        _ => s.note = "that name has nothing a path can keep".into(),
    }
}

/// Makes no folder after all, and goes back to the title.
fn no_folder(s: &mut App) -> bool {
    let Some(n) = held(s) else { return false };
    n.naming = None;
    n.title.focused = true;
    true
}

fn open_it(s: &mut App, name: &str) {
    s.prompt = None;
    open_page(s, name);
}

/// The template dialog, with the folder and the title as they stand here.
fn template(s: &mut App) {
    let Some((dir, title)) = held(s).map(|n| (n.dir.clone(), n.title.text.trim().to_owned())) else { return };
    s.prompt = None;
    ask_template(s);
    if let Some((chosen, name)) = &mut s.tmpl {
        let leaf = if title.is_empty() { chosen.clone() } else { title };
        *name = TextEdit::new(if leaf.is_empty() && !dir.is_empty() { format!("{dir}/") } else { join(&dir, &leaf) });
        name.focused = true;
    }
}

fn upload(s: &mut App, tx: &mut Tx) {
    let dir = held(s).and_then(|n| api::real_name(&n.dir)).map_or(String::new(), |rn| rn.name);
    let was = s.prompt.take();
    // refused: what was typed is still there, under whatever it was refused for
    if !ask_upload(s, false, Some(dir), tx) && s.prompt.is_none() {
        s.prompt = was;
    }
}

fn close(s: &mut App) {
    s.prompt = None;
}

fn kinds(n: &NewPage, k: &Kit, phone: bool) -> El {
    let cell = |key: String, icon: El, name: &str, sub: String, on: bool| {
        row()
            .key(key)
            .role("button")
            .label(format!("{name}, {sub}"))
            .w(0.0)
            .grow(1.0)
            .min_h(46.0)
            .px(9.0)
            .py(6.0)
            .gap(8.0)
            .center_y()
            .radius(k.radius.md)
            .cursor(rune::Cursor::Pointer)
            .fill(if on { sel_tint(k) } else { k.c.bg_base })
            .border(1.0, if on { k.c.text_accent } else { k.c.border_base })
            .hover(k.c.hover)
            .child(icon)
            .child(
                col()
                    .min_w(0.0)
                    .grow(1.0)
                    .child(text(name.to_owned()).font(k.ty.small_medium).color(k.c.text_base).truncate())
                    .child(text(sub).font(rune::TextStyle { size: 10.5, ..k.ty.small }).color(k.c.text_muted).truncate()),
            )
    };
    let of = |kind: &'static str, sub: String| {
        let dt = head::doc_type(kind);
        let on = n.kind == kind;
        cell(format!("new-kind-{kind}"), rune::icon(dt.icon, 16.0).color(dt.color()).a11y_hidden(), dt.name, sub, on).role("radio").checked(on).on_press(move |s: &mut App| {
            if let Some(n) = held(s) {
                n.kind = kind;
            }
        })
    };
    let mut cells: Vec<El> = KINDS.iter().map(|(kind, sub)| of(kind, (*sub).to_owned())).collect();
    cells.push(cell("new-kind-more".into(), rune::icon(&tabhead::DOTS, 16.0).color(k.c.text_muted).a11y_hidden(), "More", if phone { "Text, code" } else { "Text, web, code" }.into(), false).expanded(n.more).on_press(|s: &mut App| {
        if let Some(n) = held(s) {
            n.more ^= true;
        }
    }));
    // folded, the one picked under it still shows
    cells.extend(head::DOC_TYPES.iter().filter(|d| !KINDS.iter().any(|(k, _)| *k == d.kind) && (n.more || d.kind == n.kind)).map(|d| of(d.kind, format!(".{}", d.ext))));
    let mut grid = col().key("new-kinds").role("radiogroup").label("Kind").w_full().gap(7.0);
    let mut cells = cells.into_iter().peekable();
    while cells.peek().is_some() {
        let mut line = row().w_full().gap(7.0);
        for _ in 0..3 {
            line = line.child(cells.next().unwrap_or_else(|| el().w(0.0).grow(1.0).px(9.0)));
        }
        grid = grid.child(line);
    }
    grid
}

/// The folder the page goes in: a button with the list under it, or the name of one being made.
fn folder(s: &App, n: &NewPage, k: &Kit, over: &mut Vec<El>, wide: f32) -> El {
    if let Some(t) = &n.naming {
        let hint = if n.dir.is_empty() { "New folder at the top level".to_owned() } else { format!("New folder in {}", folder_name(s, &n.dir)) };
        return row()
            .w_full()
            .gap(6.0)
            .center_y()
            .child(
                TextInput::new(t)
                    .label("The new folder's name")
                    .placeholder(hint)
                    .on_edit(|s: &mut App| held(s).and_then(|n| n.naming.as_mut()).expect("a folder is being named"))
                    .on_submit(|s: &mut App, _| add_folder(s))
                    .on_key(|s: &mut App, ev, _| ev.key == Key::Escape && no_folder(s))
                    .build(k)
                    .w_full()
                    .grow(1.0)
                    .min_w(0.0)
                    .key("new-folder-name"),
            )
            .child(Button::new("Add").variant(ButtonVariant::Ghost).on_press(add_folder).build(k).key("new-folder-add"))
            .child(IconButton::new(&head::X).variant(IconButtonVariant::GhostMuted).label("No new folder").help("No new folder").on_press(|s: &mut App| {
                no_folder(s);
            }).build(k).key("new-folder-no"));
    }
    let name = folder_name(s, &n.dir);
    let trigger = row()
        .key("new-dir")
        .role("button")
        .label(format!("Folder: {name}"))
        .expanded(n.picking)
        .w(wide)
        .h(34.0)
        .px(10.0)
        .gap(8.0)
        .center_y()
        .radius(k.radius.md)
        .cursor(rune::Cursor::Pointer)
        .fill(k.c.bg_base)
        .border(1.0, if n.picking { k.c.text_accent } else { k.c.border_base })
        .hover(k.c.hover)
        .on_press(|s: &mut App| {
            if let Some(n) = held(s) {
                n.picking ^= true;
            }
        })
        .child(rune::icon(&head::FOLDER, 15.0).color(k.c.text_muted))
        .child(text(name).font(k.ty.ui).color(k.c.text_base).grow(1.0).min_w(0.0).truncate())
        .child(rune::icon(&head::DOWN, 12.0).color(k.c.text_muted));
    let mut menu = Menu::new("new-dirs").trigger(trigger).open(n.picking).min_width(wide).on_close(|s: &mut App| {
        if let Some(n) = held(s) {
            n.picking = false;
        }
    });
    if n.picking {
        menu = menu.item(MenuItem::new(folder_name(s, "")).icon(&head::FOLDER).checked(n.dir.is_empty()).on_select(|s: &mut App| pick(s, String::new())));
        for (name, dir) in folders(s) {
            menu = menu.item(MenuItem::new(name).icon(&head::FOLDER).checked(dir == n.dir).on_select(move |s: &mut App| pick(s, dir.clone())));
        }
        menu = menu.separator().item(MenuItem::new("New folder").icon(&head::PLUS).on_select(|s: &mut App| {
            if let Some(n) = held(s) {
                n.picking = false;
                n.title.focused = false;
                let mut t = TextEdit::new("");
                t.focused = true;
                n.naming = Some(t);
            }
        }));
    }
    menu.build(k, over)
}

/// Where the page will be, or what is wrong with its name.
fn said(s: &App, name: &Name, k: &Kit) -> El {
    let line = row().key("new-said").role("status").w_full().min_h(20.0).gap(6.0).center_y().flex_wrap();
    let quiet = |t: &str| text(t.to_owned()).font(k.ty.small).color(k.c.text_muted);
    match name {
        Name::Empty => line.child(quiet("Give it a title.")),
        Name::Nothing => line.child(quiet("That name has nothing a path can keep.").color(k.c.warning.fg)),
        Name::Taken(n) => {
            let n = n.clone();
            line.child(quiet(if s.memory { "There is already a memory with this name." } else { "There is already a page with this name here." }).color(k.c.warning.fg))
                .child(Button::new("Open it").control_size(ControlSize::Small).variant(ButtonVariant::Ghost).on_press(move |s: &mut App| open_it(s, &n)).build(k).key("new-open-it"))
        }
        Name::Free(rn) => line.child(quiet("Saved as")).child(text(rn.name.clone()).font(rune::TextStyle { size: k.ty.small.size, ..k.ty.mono }).color(k.c.text_base).min_w(0.0).wrap_anywhere()),
    }
}

pub fn view(s: &App, n: &NewPage, k: &Kit, band: f32, layer: &mut Vec<El>) {
    let mobile = is_mobile_width(s.global.viewport_w);
    let title = if s.memory { "New memory" } else { "New page" };
    let name = n.name(s);
    let ok = matches!(name, Name::Free(_));
    let label = |t: &str| text(t.to_owned()).font(k.ty.small_medium).color(k.c.text_muted).a11y_hidden();
    let part = |t: &str, e: El| col().w_full().gap(5.0).child(label(t)).child(e);
    let wide = if mobile { s.global.viewport_w - 32.0 } else { 408.0_f32.min(s.global.viewport_w - 64.0) };
    // the folder list opens over the dialog, so it goes after it
    let mut over = Vec::new();
    let mut body = col().w_full().gap(14.0).child(part(
        "Title",
        TextInput::new(&n.title)
            .label("Title")
            .placeholder(if s.memory { "folder/name" } else { "Title" })
            .on_edit(|s: &mut App| &mut held(s).expect("the dialog is open").title)
            .on_submit(|s: &mut App, _| confirm(s))
            .build(k)
            .w_full()
            .key("prompt-field"),
    ));
    if !s.memory {
        body = body.child(part("Folder", folder(s, n, k, &mut over, wide))).child(part("Kind", kinds(n, k, mobile)));
    }
    body = body.child(said(s, &name, k));
    let others = |v: ButtonVariant| {
        [
            Button::new("From a template").variant(v).help("Start from one of the ship's templates").on_press(template).build(k).key("prompt-template"),
            Button::new("Upload").variant(v).help("Make a page in this folder from a file on this machine").on_press_tx(upload).build(k).key("prompt-upload"),
        ]
    };
    let cancel = Button::new("Cancel")
        .variant(ButtonVariant::Ghost)
        .on_press_tx(|s: &mut App, tx| {
            s.prompt = None;
            if s.editing {
                tx.focus_when_shown(live::field(s), false);
            }
        })
        .build(k)
        .key("prompt-cancel");
    let create = Button::new("Create")
        .variant(ButtonVariant::Contrast)
        .disabled(!ok)
        .on_press_tx(|s: &mut App, tx| {
            confirm(s);
            if s.prompt.is_none() && s.editing {
                tx.focus_when_shown(live::field(s), false);
            }
        })
        .build(k)
        .key("prompt-ok");
    if mobile {
        if !s.memory {
            body = body.child(row().w_full().gap(8.0).children(others(ButtonVariant::Neutral)));
        }
        let top = row()
            .w_full()
            .h(48.0)
            .px(8.0)
            .gap(8.0)
            .center_y()
            .border_sides([0.0, 0.0, 1.0, 0.0], k.c.border_weak)
            .child(cancel)
            .child(row().grow(1.0).min_w(0.0).center().child(text(title).font(k.ty.ui_medium).color(k.c.text_base)))
            .child(create);
        // the whole of the window, over the bar along the bottom too
        layer.push(
            col()
                .key("prompt-page")
                .role("dialog")
                .label(title)
                .pin(Some(0.0), Some(band), Some(0.0), Some(0.0))
                .fill(k.c.bg_base)
                .child(top)
                .child(col().key("prompt-page-body").w_full().grow(1.0).min_h(0.0).child(body.padding(16.0)).scroll(ScrollSpec { stick_bottom: false }).scroll_bar(k))
                .modal(false, close),
        );
    } else {
        let mut foot = row().w_full().gap(8.0).center_y();
        if !s.memory {
            foot = foot.children(others(ButtonVariant::Ghost));
        }
        let foot = foot.child(el().grow(1.0)).child(cancel).child(create);
        // a short window scrolls the fields and keeps the buttons
        let most = if s.global.viewport_h > 0.0 { (s.global.viewport_h - 160.0).max(120.0) } else { 2000.0 };
        let fields = col().key("new-fields").w_full().min_h(0.0).max_h(most).child(body.px(16.0)).scroll(ScrollSpec { stick_bottom: false }).scroll_bar(k);
        Dialog::new("prompt", title).open(true).width(440.0).fit().on_close(close).child(col().w_full().pb(16.0).gap(14.0).child(fields).child(foot.px(16.0))).build(k, layer);
    }
    layer.append(&mut over);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::sample;

    fn page(title: &str, dir: &str) -> NewPage {
        NewPage::new(title, dir.into(), "md")
    }
    fn new(s: &App) -> &NewPage {
        match &s.prompt {
            Some(Prompt::New(n)) => n,
            _ => panic!("the dialog is not open"),
        }
    }
    fn named(s: &App, title: &str, dir: &str) -> String {
        page(title, dir).real(s).map_or_else(str::to_owned, |rn| rn.name)
    }

    #[test]
    fn a_title_goes_in_the_folder_picked() {
        let s = sample("welcome");
        assert_eq!(named(&s, "Spring planting", ""), "spring-planting");
        assert_eq!(named(&s, "Spring planting", "projects/garden"), "projects/garden/spring-planting");
        // a folder typed in the title is made inside it, and a slash first starts from the top
        assert_eq!(named(&s, "Beds/North", "projects"), "projects/beds/north");
        assert_eq!(named(&s, "/Beds/North", "projects"), "beds/north");
        // only what was typed gets a name to show: the folder's own is not written over
        let rn = page("Spring planting", "projects/garden").real(&s).unwrap();
        assert_eq!((rn.dname.as_str(), rn.dnames.as_str()), ("Spring planting", "//Spring planting"));
        assert_eq!(page("plain", "projects/garden").real(&s).unwrap().dnames, "");
        // a folder made here keeps the name typed for it
        let rn = page("plain", "projects/Raised Beds").real(&s).unwrap();
        assert_eq!((rn.name.as_str(), rn.dnames.as_str()), ("projects/raised-beds/plain", "/Raised Beds/"));
    }

    #[test]
    fn a_name_taken_or_empty_is_said_and_not_made() {
        let mut s = sample("welcome");
        assert_eq!(page("", "notes").name(&s), Name::Empty);
        assert_eq!(page(" / ", "notes").name(&s), Name::Empty);
        assert_eq!(page("!!!", "notes").name(&s), Name::Nothing);
        assert_eq!(page("Today", "notes").name(&s), Name::Taken("notes/today".into()));
        assert!(matches!(page("Today", "").name(&s), Name::Free(_)));
        let before = s.names.clone();
        for t in ["", "!!!", "Today"] {
            s.prompt = Some(Prompt::New(page(t, "notes").into()));
            confirm(&mut s);
            assert_eq!((new(&s).title.text.as_str(), &s.names), (t, &before), "the dialog stays with what was typed");
        }
        open_it(&mut s, "notes/today");
        assert!(s.prompt.is_none() && s.open.as_ref().is_some_and(|p| p.name == "notes/today"));
    }

    #[test]
    fn it_starts_where_the_reader_is() {
        let mut s = sample("notes/today");
        ask(&mut s, "md");
        assert_eq!((new(&s).dir.as_str(), new(&s).title.text.as_str()), ("notes", ""));
        // another ship's page says nothing about a folder here
        s.remote = Some(Shared { host: "~nec".into(), ..Shared::default() });
        ask(&mut s, "md");
        assert_eq!(new(&s).dir, "");
        s.remote = None;
        s.open = None;
        s.folder = Some("notes/ideas".into());
        ask(&mut s, "fods");
        assert_eq!((new(&s).dir.as_str(), new(&s).kind, new(&s).more), ("notes/ideas", "fods", false));
        ask(&mut s, "tex");
        assert!(new(&s).more, "a kind under More shows as picked");
    }

    #[test]
    fn the_folders_are_every_one_with_the_new_one_last() {
        let mut s = sample("welcome");
        s.dirs.push("empty".into());
        s.dnames.insert("notes/ideas".into(), "Big Ideas".into());
        let all = folders(&s);
        assert!(all.contains(&("empty".into(), "empty".into())) && all.contains(&("notes / Big Ideas".into(), "notes/ideas".into())), "{all:?}");
        let name = |s: &mut App, t: &str| {
            held(s).unwrap().naming = Some(TextEdit::new(t));
            add_folder(s);
        };
        s.prompt = Some(Prompt::New(page("one", "notes").into()));
        // one that is there is the one picked, by its path
        name(&mut s, "Ideas");
        assert_eq!((new(&s).dir.as_str(), new(&s).naming.is_none()), ("notes/ideas", true));
        name(&mut s, "Raised Beds/");
        assert_eq!(new(&s).dir, "notes/ideas/Raised Beds");
        name(&mut s, "!!!");
        assert!(new(&s).naming.is_some() && new(&s).dir == "notes/ideas/Raised Beds");
        name(&mut s, "  ");
        assert!(new(&s).naming.is_some());
        name(&mut s, "/Top");
        assert_eq!(new(&s).dir, "Top");
        confirm(&mut s);
        assert_eq!(s.open.as_ref().map(|p| p.name.as_str()), Some("top/one"));
        assert_eq!(s.dnames["top"], "Top");
    }

    #[test]
    fn five_kinds_and_more_are_all_of_them() {
        let names: Vec<_> = KINDS.iter().map(|(k, _)| head::doc_type(k).name).collect();
        assert_eq!(names, ["Note", "Document", "Spreadsheet", "Map", "3D part"]);
        let rest = head::DOC_TYPES.iter().filter(|d| !KINDS.iter().any(|(k, _)| *k == d.kind)).count();
        assert_eq!(rest + KINDS.len(), head::DOC_TYPES.len());
        // each is made as its own kind
        for d in &head::DOC_TYPES {
            let mut s = sample("welcome");
            s.prompt = Some(Prompt::New(NewPage::new("Made Here", String::new(), d.kind).into()));
            confirm(&mut s);
            assert_eq!(s.open.as_ref().map(|p| (p.name.as_str(), p.kind.as_str())), Some(("made-here", d.kind)));
        }
    }

    #[test]
    fn the_kind_picked_shows_with_more_folded() {
        let mut s = sample("welcome");
        let mut n = page("x", "");
        (n.kind, n.more) = ("tex", false);
        s.prompt = Some(Prompt::New(n.into()));
        let mut rt = rune::Runtime::new(s, crate::view, (1200.0, 844.0), rune::Env::new(true, 1.0));
        rt.frame(0.0);
        let keys: Vec<_> = rt.elements().iter().filter_map(|e| e.key.clone()).filter(|k| k.starts_with("new-kind-")).collect();
        assert!(keys.contains(&"new-kind-tex".to_owned()) && keys.len() == KINDS.len() + 2, "{keys:?}");
    }

    #[test]
    fn escape_leaves_the_folder_being_named_and_then_the_dialog() {
        let mut s = sample("welcome");
        let mut n = page("Typed", "");
        n.title.focused = false;
        let mut t = TextEdit::new("Beds");
        t.focused = true;
        n.naming = Some(t);
        s.prompt = Some(Prompt::New(n.into()));
        let mut rt = rune::Runtime::new(s, crate::view, (1200.0, 844.0), rune::Env::new(true, 1.0));
        rt.state.global.viewport_w = 1200.0;
        rt.frame(0.0);
        let esc = || KeyEvent { key: Key::Escape, mods: rune::Mods::default() };
        rt.key(esc());
        rt.frame(0.1);
        assert!(new(&rt.state).naming.is_none() && new(&rt.state).title.text == "Typed");
        rt.key(esc());
        rt.frame(0.2);
        assert!(rt.state.prompt.is_none());
    }

    #[test]
    fn a_memory_has_its_folder_in_its_name() {
        let mut s = sample("welcome");
        flip(&mut s);
        assert!(s.memory);
        let known = s.names[0].clone();
        s.open = None;
        s.folder = Some("feedback".into());
        ask(&mut s, "fods");
        assert_eq!((new(&s).title.text.as_str(), new(&s).kind), ("feedback/", "md"));
        assert_eq!(new(&s).name(&s), Name::Empty);
        assert_eq!(page(&known, "").name(&s), Name::Taken(known.clone()), "one that is there is never written over");
        s.prompt = Some(Prompt::New(page("feedback/new one", "").into()));
        confirm(&mut s);
        assert!(s.memory && s.names.contains(&"feedback/new-one".to_owned()));
    }

    #[test]
    fn a_template_starts_from_the_folder_and_the_title() {
        let mut s = sample("welcome");
        s.prompt = Some(Prompt::New(page("Trip", "notes").into()));
        template(&mut s);
        assert_eq!(s.tmpl.as_ref().map(|t| t.1.text.as_str()), Some("notes/Trip"));
        s.prompt = Some(Prompt::New(page("", "notes").into()));
        template(&mut s);
        assert_eq!(s.tmpl.as_ref().map(|t| t.1.text.as_str()), Some("notes/note"));
    }

    #[test]
    fn every_way_in_opens_it_and_it_fits_a_phone() {
        for (w, key) in [(1280.0, "home-new"), (1280.0, "new-doc"), (390.0, "mob-new")] {
            let mut s = sample("welcome");
            s.open = None;
            s.folder = None;
            let mut rt = rune::Runtime::new(s, crate::view, (w, 844.0), rune::Env::new(true, 1.0));
            rt.state.global.viewport_w = w;
            rt.frame(0.0);
            rt.frame(0.1);
            let (x, y) = rt.find(key).unwrap_or_else(|| panic!("{key} is not drawn"));
            rt.pointer_move(x, y);
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
            for i in 0..4 {
                rt.frame(0.2 + f64::from(i) * 0.1);
            }
            assert!(matches!(rt.state.prompt, Some(Prompt::New(_))), "{key}");
            for part in ["prompt-field", "new-dir", "new-kind-md", "new-kind-more", "prompt-template", "prompt-upload", "prompt-cancel", "prompt-ok"] {
                let at = rt.elements().into_iter().find(|e| e.key.as_deref() == Some(part)).unwrap_or_else(|| panic!("{key}: no {part}")).rect;
                assert!(at[0] >= 0.0 && at[0] + at[2] <= w && at[1] >= 0.0 && at[1] + at[3] <= 844.0, "{key}: {part} at {at:?}");
            }
        }
    }
}

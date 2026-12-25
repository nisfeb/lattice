//! Home: a line to write something down on, the page that was left and where, what waits, and
//! what is new. Knowledge has a home of its own: what was saved lately, and what needs checking.

use super::*;
use std::rc::Rc;

/// The most headings of a page whose places are kept.
pub(super) const HEADS: usize = 200;
/// How far under the top a heading still is where the reader is, and where one gone back to is put.
const NEAR: f32 = 80.0;
const BACK_AT: f32 = 24.0;
/// What is said of a line kept, and while it is on its way to the ship.
pub(super) const KEPT: &str = "Kept in the inbox folder";
pub(super) const KEPT_SENDING: &str = "Kept in the inbox folder, and being sent\u{2026}";

/// Where the reader is in the page in front. Written while it is drawn and scrolled, and read when it is left.
#[derive(Default)]
pub(super) struct Place {
    /// The page these are of, and its headings' words in order.
    pub page: String,
    pub heads: Vec<String>,
    /// How far down each heading is. One not laid out yet has no number.
    pub tops: Vec<f32>,
    /// How far down the page is scrolled, and the furthest it goes.
    pub at: Rc<std::cell::Cell<(f32, f32)>>,
}

fn now_secs() -> u64 {
    api::now_millis() / 1000
}

/// The key of a heading's block in the reader.
pub(super) fn head_key(i: usize) -> String {
    format!("md-h-{i}")
}

/// A heading's words, as they are read.
pub(super) fn head_words(h: &outline::Heading) -> String {
    names::plain(&h.text, "md").unwrap_or_default()
}

/// Whether Home is what shows: nothing is open, and no other screen is in its place.
pub(super) fn shown(s: &App) -> bool {
    s.open.is_none() && s.old.is_none() && s.folder.is_none() && s.remote.is_none() && s.want.is_none() && !s.editing && s.know_tidy.is_none()
        && s.settings.is_none() && s.forum.is_none() && !s.access && !s.shared_open && !s.inbox && !s.exploring && !s.conflicts_open && s.grub.is_none() && s.skills.is_none()
}

/// Goes to Home: the empty tab there is, or a new one. A phone shows no tabs, so there it takes the place of the one in front.
pub(super) fn go(s: &mut App) {
    s.global.mobile_drawer = None;
    if shown(s) {
        return;
    }
    let (was, many) = (s.tab, s.tabs.len());
    let kind = if s.memory { TabKind::Know } else { TabKind::Page };
    if let Some(i) = s.tabs.iter().enumerate().position(|(i, t)| i != was && std::mem::discriminant(&t.kind) == std::mem::discriminant(&kind) && t.trail.is_empty()) {
        switch_tab(s, i);
        return;
    }
    new_tab(s);
    if is_mobile_width(s.global.viewport_w) && s.tabs.len() > many {
        close_tab(s, was);
    }
}

/// The page read in its own right: this ship's, as it stands now.
fn own_page(s: &App) -> Option<&Page> {
    s.open.as_ref().filter(|_| page_shown(s) && !s.memory && s.remote.is_none() && s.old.is_none())
}

/// Asks where the page's headings are laid out. The view runs again when that changes.
pub(super) fn watch(s: &App) {
    let mut place = s.place.borrow_mut();
    let here = !s.editing && own_page(s).is_some_and(|p| p.name == place.page);
    let top = if here { rune::memo::layout("reader").map(|r| r[1]) } else { None };
    place.tops = match top {
        Some(top) => (0..place.heads.len()).map(|i| rune::memo::layout(&head_key(i)).map_or(f32::NAN, |r| r[1] - top)).collect(),
        None => Vec::new(),
    };
}

/// The heading the reader is at: the last one at or above the top, or the last of all at the page's end.
/// None at the very top, or before the first.
fn heading_at(tops: &[f32], at: f32, most: f32) -> Option<usize> {
    if at <= 1.0 {
        return None;
    }
    let end = if at >= most - 1.0 { f32::INFINITY } else { at + NEAR };
    tops.iter().rposition(|y| *y <= end)
}

/// Notes where the page in front was left, to carry on from.
pub(super) fn note_stop(s: &mut App) {
    let Some(name) = own_page(s).map(|p| p.name.clone()) else { return };
    let (head, nth) = if s.editing {
        // the heading the caret is under
        let caret = s.edit.anchor.min(s.edit.focus);
        let heads = outline_of(s);
        heads.iter().rposition(|h| h.at <= caret && caret > 0).map(|i| (head_words(&heads[i]), i))
    } else {
        let p = s.place.borrow();
        // left before it was laid out: where it was left before still stands
        if (p.page != name || p.tops.iter().all(|y| y.is_nan())) && let Some(was) = s.prefs.stops.get(&name) {
            Some((was.head.clone(), was.nth))
        } else {
            let (at, most) = p.at.get();
            heading_at(&p.tops, at, most).filter(|_| p.page == name).map(|i| (p.heads[i].clone(), i))
        }
    }
    .unwrap_or_default();
    if s.prefs.stopped(&name, api::Stop { at: now_secs(), head, nth }) {
        save_prefs(s);
    }
}

/// Opens a page at the heading it was left at. One whose heading is gone opens at its top.
fn carry_on(s: &mut App, name: &str, tx: &mut Tx) {
    let stop = s.prefs.stops.get(name).cloned().unwrap_or_default();
    jump_to(s, name, tx);
    // ponytail: a page whose text is not on this device yet opens at its top. Keep the heading until it comes if that is missed
    if stop.head.is_empty() || s.open.as_ref().is_none_or(|p| p.name != name || p.kind != "md") {
        return;
    }
    let heads = outline_of(s);
    // of two alike, the one nearest to where it was
    let to = heads.iter().take(HEADS).enumerate().filter(|(_, h)| head_words(h) == stop.head).min_by_key(|(i, _)| i.abs_diff(stop.nth));
    if let Some((i, _)) = to {
        tx.scroll_key_to(head_key(i), BACK_AT);
    }
}

/// When a page was last had open on this device, for the switcher's preview.
pub(super) fn opened(s: &App, name: &str) -> Option<String> {
    s.prefs.stops.get(name).filter(|x| x.at > 0).map(|x| format!("Opened {}", api::ago(now_secs().saturating_sub(x.at))))
}

/// The name a captured page goes by: its first line with words, cut at a word when it is long.
fn title_of(body: &str) -> String {
    let line = body.lines().map(|l| l.trim().trim_start_matches('#').trim()).find(|l| !l.is_empty()).unwrap_or_default();
    // the names of a path's parts are kept joined by slashes
    let line = line.replace('/', "\u{2044}");
    let Some((cut, _)) = line.char_indices().nth(60) else { return line };
    let end = line[..cut].rfind(' ').filter(|e| *e > cut / 2).unwrap_or(cut);
    format!("{}\u{2026}", line[..end].trim_end())
}

/// Keeps what is typed as a page of the inbox folder. It is put by on this device and then sent, as a save
/// made with the ship away is, and the field is emptied once it is put by and not before.
fn keep(s: &mut App) {
    let body = s.jot.text.trim().to_owned();
    if body.is_empty() || no_node(s) {
        return;
    }
    let seed = api::since_epoch().map_or(0, |d| u64::from(d.subsec_nanos()));
    let name = api::capture_name(&api::today(), seed, &|n| s.names.iter().any(|x| x == n) || s.cache.contains_key(n) || s.queue.contains_key(n));
    let title = title_of(&body);
    let page = Page { name: name.clone(), body: format!("{body}\n"), kind: "md".into(), rev: 0 };
    let dnames = format!("/{title}");
    let at = now_secs();
    if let Err(e) = change_waiting(s, |_, saves| api::enqueue_named(saves, &page, None, true, at, title.clone(), dnames)) {
        s.note = format!("not kept: it could not be put by on this device ({e})");
        return;
    }
    s.jot = TextEdit::new("");
    s.jot.focused = true;
    s.cache.insert(name.clone(), page);
    s.names.push(name.clone());
    s.dnames.insert(name.clone(), title);
    // among the recent ones, and not the page to carry on with: it was not opened
    s.prefs.opened(&name, at);
    save_prefs(s);
    redraw_tree(s);
    s.note = KEPT.into();
    // one kept while others are being sent goes right after them
    s.save_behind |= s.drain_req.is_pending();
    if s.offline.is_none() && !s.drain_req.is_pending() {
        drain(s);
        if s.drain_req.is_pending() {
            s.note = KEPT_SENDING.into();
        }
    }
}

/// Asks for what Home shows and nothing else reads: whom the news is from, and which memories need checking.
pub(super) fn ask(s: &mut App) {
    if !shown(s) || s.offline.is_some() {
        return;
    }
    let Some(c) = s.conn.clone() else { return };
    if s.memory {
        // once for each ship: it reads every memory
        if !s.lint_asked && !s.know_meta.is_empty() {
            s.lint_asked = true;
            s.lint_req.request(c, |c| c.know_lint());
        }
        return;
    }
    // the count came alone. Asked once for each count, as a ship of before may not say more
    let count = (s.waiting.held, s.waiting.unread);
    let held = s.notices.iter().filter(|n| !n.read).count() as u32;
    if count.1 != held && s.news_asked != Some(count) && !s.inbox_fast_req.is_pending() {
        s.news_asked = Some(count);
        s.inbox_fast_req.request(c, |c| c.inbox_fast());
    }
}

/// What waits, in two lines: the one that matters most, and the rest. None when nothing does.
fn waiting_words(held: u32, unread: u32, on: Option<&str>) -> Option<(String, String)> {
    let of = |n: u32, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    let new = match on {
        Some(on) => format!("{unread} new on {on}"),
        None => format!("{unread} new"),
    };
    match (held, unread) {
        (0, 0) => None,
        (0, _) => Some((new, "In the Inbox".into())),
        (_, 0) => Some((of(held, "comment to approve", "comments to approve"), "In the Inbox".into())),
        _ => Some((of(held, "comment to approve", "comments to approve"), format!("and {new}"))),
    }
}

/// What the news is on: the page's name, or how many pages. None until the ship has said, or when it is not all pages.
fn news_on(s: &App) -> Option<String> {
    let new: Vec<&Notice> = s.notices.iter().filter(|n| !n.read).collect();
    if new.len() as u32 != s.waiting.unread || new.iter().any(|n| n.kind != "comment") {
        return None;
    }
    let pages: std::collections::BTreeSet<&str> = new.iter().map(|n| n.place.as_str()).collect();
    match pages.len() {
        0 => None,
        1 => pages.first().map(|p| page_shown_as(s, p).title),
        n => Some(format!("{n} pages")),
    }
}

type Go = Rc<dyn Fn(&mut App, &mut Tx)>;

/// One line of a list on Home.
struct Line {
    key: String,
    icon: &'static rune::Icon,
    tint: rune::Color,
    name: names::Shown,
    when: Option<El>,
    go: Go,
}

fn list(head: &'static str, lines: Vec<Line>, mobile: bool, k: &Kit) -> Option<El> {
    if lines.is_empty() {
        return None;
    }
    let c = &k.c;
    let mut rows = col().w_full().min_w(0.0).gap(1.0).padding(4.0).radius(k.radius.md).fill(c.layer_01).border(1.0, c.border_weak);
    for l in lines {
        let go = l.go;
        rows = rows.child(
            row()
                .key(l.key)
                .role("button")
                .label(l.name.said())
                .w_full()
                .min_w(0.0)
                .h(if mobile { 44.0 } else { 32.0 })
                .px(8.0)
                .gap(8.0)
                .center_y()
                .radius(k.radius.sm)
                .hover(c.hover)
                .cursor(rune::Cursor::Pointer)
                .on_press_tx(move |s: &mut App, tx| go(s, tx))
                .child(rune::icon(l.icon, 14.0).color(l.tint).a11y_hidden())
                .child(name_cells(&l.name, k.ty.ui, c.text_base, mobile, k))
                .children(l.when),
        );
    }
    Some(col().w_full().min_w(0.0).gap(6.0).child(text(head).font(k.ty.small_medium).color(c.text_muted)).child(rows))
}

/// A card that says one thing and goes to it.
fn card(key: &'static str, head: &'static str, name: String, sub: String, warn: bool, k: &Kit) -> El {
    let c = &k.c;
    let card = col()
        .key(key)
        .role("button")
        .label(format!("{head}: {name}. {sub}"))
        .w_full()
        .min_w(0.0)
        .px(14.0)
        .py(12.0)
        .gap(3.0)
        .radius(k.radius.md)
        .fill(c.layer_01)
        .hover(c.hover)
        .cursor(rune::Cursor::Pointer)
        .child(text(head).font(k.ty.small_medium).color(c.text_muted))
        .child(text(name).font(k.ty.body_medium).color(c.text_base).truncate().min_w(0.0))
        .child(text(sub).font(k.ty.small).color(c.text_muted).truncate().min_w(0.0));
    if warn { card.border_sides([1.0, 1.0, 1.0, 3.0], c.warning.icon) } else { card.border(1.0, c.border_weak) }
}

fn when_at(at: u64, k: &Kit) -> El {
    let said = inbox::short_time(at as i64, now_secs() as i64, api::utc_offset_secs());
    text(said).help(format!("Opened {}", api::ago(now_secs().saturating_sub(at)))).font(k.ty.small).color(k.c.text_muted)
}

fn recent(s: &App, mobile: bool, k: &Kit) -> Option<El> {
    let pages = page_names(s);
    let mut list_of: Vec<&String> = s.prefs.recent.iter().filter(|n| pages.contains(n)).take(5).collect();
    let head = if list_of.is_empty() { "Pages" } else { "Recent" };
    if list_of.is_empty() {
        list_of = pages.iter().take(5).collect();
    }
    let lines = list_of.into_iter().enumerate().map(|(i, name)| {
        let kind = s.files.get(name).and_then(|n| n.data.as_ref()).map_or("md", |d| d.kind.as_str());
        let (icon, tint) = head::kind_icon_color(kind);
        let pick = name.clone();
        Line {
            key: format!("home-recent-{i}"),
            icon,
            tint,
            name: page_shown_as(s, name),
            when: s.prefs.stops.get(name).filter(|x| x.at > 0).map(|x| when_at(x.at, k)),
            go: Rc::new(move |s, tx| jump_to(s, &pick, tx)),
        }
    });
    list(head, lines.collect(), mobile, k)
}

/// What other ships sent: news of the folders followed, and what was shared with this one, the newest first.
fn from_others(s: &App, mobile: bool, k: &Kit) -> Option<El> {
    let mut all: Vec<(i64, Line)> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut folders: Vec<&Notice> = s.notices.iter().filter(|n| n.kind == "folder" && !n.read).collect();
    folders.sort_by_key(|n| std::cmp::Reverse(api::da_secs(&n.when)));
    for n in folders {
        if !seen.insert((&n.host, &n.place)) {
            continue;
        }
        let of = n.clone();
        all.push((api::da_secs(&n.when).unwrap_or(0), Line {
            key: String::new(),
            icon: &head::FOLDER,
            tint: k.c.text_accent,
            name: names::Shown { title: format!("{}: {}", inbox::words_of(&n.place), inbox::words(n)), folder: inbox::short_ship(&n.host) },
            when: Some(inbox::when_short(&n.when, k)),
            go: Rc::new(move |s, _| open_notice(s, &of)),
        }));
    }
    for sh in s.shared.iter().filter(|sh| !(sh.know() && sh.dir)) {
        let id = swm::row_id(sh);
        let at = api::da_secs(&sh.when);
        all.push((at.unwrap_or(0), Line {
            key: String::new(),
            icon: &head::LINK,
            tint: k.c.text_accent,
            name: names::Shown { title: inbox::words_of(&swm::name(sh)), folder: inbox::short_ship(&sh.host) },
            when: at.map(|_| inbox::when_short(&sh.when, k)),
            go: Rc::new(move |s, _| open_shared(s, &id)),
        }));
    }
    all.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    let lines = all.into_iter().take(4).enumerate().map(|(i, (_, l))| Line { key: format!("home-shared-{i}"), ..l }).collect();
    list("New from others", lines, mobile, k)
}

/// The memories saved last.
fn saved_lately(s: &App, mobile: bool, k: &Kit) -> Option<El> {
    let mut all: Vec<(i64, &String, &str)> = s.names.iter().map(|n| s.know_meta.get(n).map_or((0, n, ""), |m| (api::da_secs(&m.1).unwrap_or(0), n, m.1.as_str()))).collect();
    all.sort_by_key(|(at, n, _)| (std::cmp::Reverse(*at), *n));
    let lines = all.into_iter().take(6).enumerate().map(|(i, (at, name, when))| {
        let pick = name.clone();
        Line {
            key: format!("home-recent-{i}"),
            icon: &head::KNOW,
            tint: k.c.text_accent,
            name: memory_shown(name),
            when: (at > 0).then(|| inbox::when_short(when, k)),
            go: Rc::new(move |s, tx| jump_to(s, &pick, tx)),
        }
    });
    list("Saved lately", lines.collect(), mobile, k)
}

/// A memory's key as words: `project/garden/irrigation-choice` is `Irrigation choice`, in `project / garden`.
fn memory_shown(key: &str) -> names::Shown {
    names::Shown { title: inbox::words_of(key), folder: key.rsplit_once('/').map_or(String::new(), |(dir, _)| dir.replace('/', " / ")) }
}

/// What the ship says needs checking, by the names memories go by here: it writes a slash before each.
pub(super) fn lint_of(stale: &[api::KnowLintStale]) -> Vec<api::KnowLintStale> {
    stale.iter().map(|x| api::KnowLintStale { key: x.key.trim_start_matches('/').to_owned(), days: x.days }).collect()
}

/// The memories not checked for the longest, in two lines.
fn stale_words(stale: &[api::KnowLintStale]) -> Option<(String, String)> {
    let days = stale.iter().map(|x| x.days).min()?;
    let n = stale.len();
    let mut names = stale.iter().take(3).map(|x| inbox::words_of(&x.key)).collect::<Vec<_>>().join(", ");
    if n > 3 {
        names.push_str(&format!(" and {} more", n - 3));
    }
    Some((format!("{n} {} not been checked in {days} days", if n == 1 { "memory has" } else { "memories have" }), names))
}

/// Pages or Knowledge, in Home's header. Only where Knowledge is shown at all.
pub(super) fn halves(s: &App, k: &Kit) -> Option<El> {
    if !shown(s) || !(s.prefs.show_know || s.memory || !s.other.1.is_empty()) {
        return None;
    }
    let half = |name: &'static str, key: &'static str, memory: bool| {
        let pill = seg_pill(name, s.memory == memory, k);
        let pill = if is_mobile_width(s.global.viewport_w) { pill.h(32.0).px(12.0) } else { pill };
        pill.key(key).on_press_tx(move |s: &mut App, tx| {
            if s.memory != memory {
                flip_to(s, true);
                tx.instant();
            }
        })
    };
    Some(row().key("home-half").role("group").label("Pages or Knowledge").gap(2.0).padding(2.0).radius(k.radius.md).fill(k.c.layer_01).border(1.0, k.c.border_weak).child(half("Pages", "home-pages", false)).child(half("Knowledge", "home-know", true)))
}

pub(super) fn view(s: &App, k: &Kit) -> El {
    let c = &k.c;
    let mobile = is_mobile_width(s.global.viewport_w);
    let size = if mobile { ControlSize::Large } else { ControlSize::Small };
    let press = |key: &'static str, icon: Option<&'static rune::Icon>, name: &'static str| {
        let b = Button::new(name).control_size(size).variant(ButtonVariant::Neutral);
        (match icon {
            Some(i) => b.icon(i),
            None => b,
        }, key)
    };
    let mut out = col().key("home-view").w_full().max_w(680.0).min_w(0.0).gap(14.0);
    out = if mobile { out.padding(12.0) } else { out.px(22.0).py(18.0) };
    let mut actions = row().key("home-actions").w_full().gap(6.0).flex_wrap();
    let search = |s: &mut App| seek::open(s, seek::here(s), "");
    if s.memory {
        let (new, key) = press("home-new", Some(&head::PLUS), "New memory");
        actions = actions.child(new.on_press_tx(|s: &mut App, tx| run_command(s, "new", tx)).build(k).key(key));
        let (tidy, key) = press("home-tidy", None, "Tidy");
        actions = actions.child(tidy.on_press(open_know_tidy).build(k).key(key));
        let (find, key) = press("home-jump", Some(&head::SEARCH), "Search memories");
        actions = actions.child(find.on_press(search).build(k).key(key));
        let stale: Vec<api::KnowLintStale> = s.lint.iter().filter(|x| s.names.contains(&x.key)).cloned().collect();
        out = out
            .child(actions)
            .children(stale_words(&stale).map(|(name, sub)| card("home-stale", "Worth checking", name, sub, true, k).on_press(open_know_tidy)))
            .children(saved_lately(s, mobile, k));
    } else {
        if !s.anon {
            let field = TextInput::new(&s.jot)
                .plain()
                .label("Capture")
                .placeholder("Write something down")
                .spellcheck(!s.prefs.no_spell)
                .text_style(if mobile { k.ty.body } else { k.ty.ui })
                .on_edit(|s: &mut App| &mut s.jot)
                .on_submit(|s: &mut App, _| keep(s))
                .build(k)
                .grow(1.0)
                .min_w(0.0)
                .key("home-jot");
            out = out.child(
                row()
                    .key("home-capture")
                    .w_full()
                    .min_w(0.0)
                    .pl(12.0)
                    .pr(6.0)
                    .py(6.0)
                    .gap(8.0)
                    .center_y()
                    .radius(k.radius.md)
                    .fill(c.layer_01)
                    .border(1.0, if s.jot.focused { c.border_strong } else { c.border_weak })
                    .child(rune::icon(&head::MD, 16.0).color(c.icon_muted).a11y_hidden())
                    .child(field)
                    .child(Button::new("Keep").control_size(size).variant(ButtonVariant::Neutral).help("Keep it as a page in the inbox folder").on_press_tx(|s: &mut App, tx| {
                        keep(s);
                        s.jot.focused = true;
                        tx.focus_when_shown("home-jot", false);
                    }).build(k).key("home-keep")),
            );
        }
        let last = s.prefs.last.clone();
        let back = (!last.is_empty() && page_names(s).contains(&last)).then(|| {
            let stop = s.prefs.stops.get(&last).cloned().unwrap_or_default();
            let ago = (stop.at > 0).then(|| api::ago(now_secs().saturating_sub(stop.at)));
            let sub = match (stop.head.is_empty(), ago) {
                (false, Some(ago)) => format!("You stopped at {}, {ago}", stop.head),
                (_, Some(ago)) => format!("Opened {ago}"),
                _ => "The page you had open last".into(),
            };
            card("home-carry", "Carry on", page_shown_as(s, &last).title, sub, false, k).on_press_tx(move |s: &mut App, tx| carry_on(s, &last, tx))
        });
        let waits = waiting_words(s.waiting.held, s.waiting.unread, news_on(s).as_deref()).map(|(name, sub)| card("home-waiting", "Waiting for you", name, sub, true, k).on_press(go_inbox));
        if back.is_some() || waits.is_some() {
            let cards = [back, waits].into_iter().flatten();
            out = out.child(if mobile {
                col().w_full().gap(10.0).children(cards)
            } else {
                row().w_full().gap(10.0).children(cards.map(|e| e.w(0.0).grow(1.0)))
            });
        }
        let (new, key) = press("home-new", Some(&head::PLUS), "New page");
        actions = actions.child(new.on_press_tx(|s: &mut App, tx| run_command(s, "new", tx)).build(k).key(key));
        let (today, key) = press("home-today", Some(&ribbon::CAL), "Today");
        actions = actions.child(today.help("Today's journal page").on_press_tx(|s: &mut App, tx| ribbon_go(s, ribbon::Go::Today, tx)).build(k).key(key));
        let (find, key) = press("home-jump", Some(&head::SEARCH), "Search");
        actions = actions.child(find.on_press(search).build(k).key(key));
        out = out.child(actions).children(recent(s, mobile, k)).children(from_others(s, mobile, k));
    }
    col().w_full().h_full().min_h(0.0).child(col().w_full().items_center().child(out)).scroll(ScrollSpec { stick_bottom: false }).scroll_bar(k)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::sample;

    fn run(s: App, w: f32) -> rune::Runtime<App> {
        let mut rt = rune::Runtime::new(s, crate::view, (w, 900.0), rune::Env::default());
        rt.frame(0.0);
        rt
    }

    fn at_home(memory: bool) -> App {
        let mut s = sample("welcome");
        if memory {
            flip(&mut s);
        }
        s.open = None;
        s.want = None;
        s
    }

    fn press(rt: &mut rune::Runtime<App>, key: &str, t: f64) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(t);
    }

    fn has(rt: &rune::Runtime<App>, key: &str) -> bool {
        rt.elements().iter().any(|e| e.key.as_deref() == Some(key))
    }

    fn words(rt: &rune::Runtime<App>) -> String {
        rt.elements().iter().filter_map(|e| e.text.clone()).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn the_heading_is_the_last_one_passed() {
        let tops = [0.0, 400.0, 900.0, 1500.0];
        assert_eq!(heading_at(&tops, 0.0, 2000.0), None, "a page not scrolled was only opened");
        assert_eq!(heading_at(&tops, 330.0, 2000.0), Some(1));
        assert_eq!(heading_at(&tops, 300.0, 2000.0), Some(0));
        assert_eq!(heading_at(&tops, 1100.0, 2000.0), Some(2));
        assert_eq!(heading_at(&tops, 1100.0, 1100.0), Some(3), "the page's end is its last part");
        assert_eq!(heading_at(&[f32::NAN, 100.0], 50.0, 900.0), Some(1));
        assert_eq!(heading_at(&[], 50.0, 900.0), None);
    }

    #[test]
    fn carry_on_goes_back_to_the_heading_the_reader_stopped_at() {
        let mut s = sample("welcome");
        let part = |h: &str| format!("## {h}\n\n{}\n", "Some words of this part of the page.\n\n".repeat(20));
        let body = format!("# Plan\n\n{}{}{}{}", part("Beds"), part("**Time**line"), part("Beds"), part("Costs"));
        s.names.push("plan".into());
        s.cache.insert("plan".into(), Page { name: "plan".into(), body, kind: "md".into(), rev: 1 });
        open_page(&mut s, "plan");
        let mut rt = run(s, 1200.0);
        rt.frame(0.1);
        let tops = rt.state.place.borrow().tops.clone();
        assert_eq!(tops.len(), 5);
        assert!(tops.windows(2).all(|w| w[0] < w[1]), "{tops:?}");
        // scrolled to a little under the second heading
        let to = tops[2] + 60.0;
        rt.update(move |_, tx| tx.scroll_to_y("reader", to));
        rt.frame(0.2);
        assert_eq!(rt.state.place.borrow().at.get().0, to);
        rt.update(|s, _| open_page(s, "welcome"));
        rt.frame(0.3);
        let stop = rt.state.prefs.stops["plan"].clone();
        assert_eq!((stop.head.as_str(), stop.nth), ("Timeline", 2));
        assert_eq!(rt.state.prefs.stops["welcome"].head, "");
        rt.update(|s, tx| carry_on(s, "plan", tx));
        rt.frame(0.4);
        let at = rt.state.place.borrow().at.get().0;
        assert!((at - (tops[2] - BACK_AT)).abs() < 2.0, "{at} is not at {}", tops[2]);
        // leaving at once is leaving at the same place, and the second of two alike is told from the first
        rt.update(|s, _| note_stop(s));
        assert_eq!(rt.state.prefs.stops["plan"].nth, 2);
        rt.update(|s, tx| {
            open_page(s, "welcome");
            s.prefs.stops.insert("plan".into(), api::Stop { at: 1, head: "Beds".into(), nth: 3 });
            carry_on(s, "plan", tx);
        });
        rt.frame(0.5);
        let at = rt.state.place.borrow().at.get().0;
        assert!((at - (tops[3] - BACK_AT)).abs() < 2.0, "{at} is not at {}", tops[3]);
        // left before it was drawn, it keeps the place it had
        rt.update(|s, _| open_page(s, "welcome"));
        rt.frame(0.55);
        rt.update(|s, _| {
            s.prefs.stops.insert("plan".into(), api::Stop { at: 1, head: "Costs".into(), nth: 4 });
            open_page(s, "plan");
            open_page(s, "welcome");
        });
        assert_eq!(rt.state.prefs.stops["plan"].head, "Costs");
        // a heading since taken out is no reason not to open the page
        rt.update(|s, tx| {
            open_page(s, "welcome");
            s.prefs.stops.insert("plan".into(), api::Stop { at: 1, head: "Gone".into(), nth: 3 });
            carry_on(s, "plan", tx);
        });
        rt.frame(0.6);
        assert_eq!(rt.state.open.as_ref().unwrap().name, "plan");
    }

    #[test]
    fn a_page_left_while_edited_stops_at_the_carets_heading() {
        let mut s = sample("welcome");
        let body = "# Plan\n\none\n\n## Beds\n\ntwo\n";
        s.names.push("plan".into());
        s.cache.insert("plan".into(), Page { name: "plan".into(), body: body.into(), kind: "md".into(), rev: 1 });
        open_page(&mut s, "plan");
        start_edit(&mut s);
        let at = s.edit.text.find("two").unwrap();
        s.edit.set_selection(at, at);
        note_stop(&mut s);
        assert_eq!(s.prefs.stops["plan"].head, "Beds");
    }

    #[test]
    fn a_line_written_down_is_a_page_in_the_inbox_folder() {
        assert_eq!(title_of("\n# Buy string\nand nails"), "Buy string");
        assert_eq!(title_of("1/2 inch pipe"), "1\u{2044}2 inch pipe");
        let long = title_of(&"word ".repeat(30));
        assert!(long.ends_with("word\u{2026}") && long.chars().count() <= 61, "{long}");
        assert!(title_of(&"\u{e9}".repeat(100)).chars().count() <= 61);

        let mut s = at_home(false);
        s.prefs.last = "welcome".into();
        s.prefs.opened("welcome", 5);
        let mut rt = run(s, 1200.0);
        let n = rt.state.names.len();
        rt.state.jot = TextEdit::new("   ");
        rt.update(|s, _| keep(s));
        assert_eq!(rt.state.names.len(), n, "nothing typed is nothing kept");
        for line in ["Ask about hoses", "Ask about hoses"] {
            rt.state.jot = TextEdit::new(line);
            rt.update(|s, _| keep(s));
        }
        rt.frame(0.1);
        let s = &rt.state;
        assert_eq!(s.names.len(), n + 2, "the same words twice are two pages");
        let name = s.names.last().unwrap();
        assert!(name.starts_with("inbox/"));
        assert_eq!((s.cache[name].body.as_str(), page_shown_as(s, name).title.as_str()), ("Ask about hoses\n", "Ask about hoses"));
        assert!(s.jot.text.is_empty() && s.jot.focused);
        assert!(s.open.is_none(), "Home stays");
        assert_eq!((s.prefs.recent[0].as_str(), s.prefs.last.as_str()), (name.as_str(), "welcome"), "it is recent, and not what to carry on with");
        assert!(s.files.get(name).is_some());
        assert!(words(&rt).contains("Ask about hoses"));
        press(&mut rt, "home-recent-0", 0.2);
        assert_eq!(rt.state.prefs.last, *rt.state.names.last().unwrap(), "opened, it is");
    }

    #[test]
    fn what_waits_is_said_and_goes_away() {
        let two = |a: &str, b: &str| Some((a.to_owned(), b.to_owned()));
        assert_eq!(waiting_words(0, 0, None), None);
        assert_eq!(waiting_words(1, 4, Some("Garden plan")), two("1 comment to approve", "and 4 new on Garden plan"));
        assert_eq!(waiting_words(2, 0, None), two("2 comments to approve", "In the Inbox"));
        assert_eq!(waiting_words(0, 3, Some("2 pages")), two("3 new on 2 pages", "In the Inbox"));
        let mut s = at_home(false);
        s.waiting = Waiting { held: 1, unread: 0 };
        let mut rt = run(s, 1200.0);
        assert!(has(&rt, "home-waiting"));
        press(&mut rt, "home-waiting", 0.1);
        assert!(rt.state.inbox);
        let mut s = at_home(false);
        s.waiting = Waiting::default();
        assert!(!has(&run(s, 1200.0), "home-waiting"));
    }

    #[test]
    fn knowledge_has_its_own_home_and_the_tab_stays() {
        let mut s = at_home(false);
        s.prefs.show_know = true;
        s.tabs = vec![Tab::default(), Tab { kind: TabKind::Know, trail: vec!["feedback/short-answers".into()], ..Tab::default() }];
        s.tab = 0;
        let mut rt = run(s, 1200.0);
        press(&mut rt, "home-know", 0.1);
        assert!(rt.state.memory && shown(&rt.state), "Home stays, and shows the other half");
        assert_eq!((rt.state.tab, rt.state.tabs.len()), (0, 2));
        let mut s = at_home(true);
        s.lint = lint_of(&[api::KnowLintStale { key: format!("/{}", s.names[0]), days: 91 }, api::KnowLintStale { key: "/gone/away".into(), days: 40 }]);
        let rt = run(s, 1200.0);
        let said = words(&rt);
        assert!(said.contains("1 memory has not been checked in 91 days"), "{said}");
        assert!(has(&rt, "home-tidy") && !has(&rt, "home-today") && !has(&rt, "home-jot"));
        assert!(!said.contains("Orrery"));
    }

    #[test]
    fn home_is_gone_to_and_makes_one_tab_at_most() {
        for (w, tabs) in [(1200.0, 2), (390.0, 1)] {
            let mut s = sample("welcome");
            s.global.viewport_w = w;
            s.inbox = true;
            go(&mut s);
            assert!(shown(&s) && s.tabs.len() == tabs, "{w}: {}", s.tabs.len());
            go(&mut s);
            assert_eq!(s.tabs.len(), tabs);
            if tabs == 2 {
                switch_tab(&mut s, 0);
                assert_eq!(s.open.as_ref().unwrap().name, "welcome");
                go(&mut s);
                assert!(shown(&s) && s.tab == 1 && s.tabs.len() == 2, "the empty one is gone back to");
            }
            assert_eq!(s.prefs.last, "welcome", "there is a page to carry on with");
        }
    }

    #[test]
    fn a_phone_is_told_of_no_keys() {
        for memory in [false, true] {
            let mut s = at_home(memory);
            s.global.viewport_w = 390.0;
            let said = words(&run(s, 390.0));
            assert!(!said.contains("Ctrl") && !said.contains("Cmd"), "{said}");
        }
    }
}

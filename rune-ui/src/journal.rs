//! The journal by day: the header that steps through the days, the small
//! month that shows which of them have writing, and how the tree lists the
//! day pages. All of it is display. A day is a page like any other, no page
//! moves, and a day nothing was written on is only shown: its page is
//! made when writing starts and is saved.

use super::*;
use std::cmp::Ordering;

/// The folder the ship's journal pass writes its days in.
const DIR: &str = "journal";
/// A month's row in the tree. A path has no space in it, so this is no page's.
const MONTH: &str = " month/";
/// How many of the newest days the tree lists before it folds the rest by month.
const LISTED: usize = 3;

/// Today where this computer is, as a day number.
pub fn today() -> i64 {
    (api::now_millis() as i64 / 1000 + api::utc_offset_secs()).div_euclid(86_400)
}

/// The day a page is the journal of: `journal/2026-12-23`, or with dots as older ones are named.
pub fn day_of(path: &str) -> Option<i64> {
    names::date(path.strip_prefix(DIR)?.strip_prefix('/')?)
}

pub fn iso(d: i64) -> String {
    let (y, m, d) = sheet::civil_from_days(d);
    format!("{y:04}-{m:02}-{d:02}")
}

/// The page there is for a day. Of two names for one day it is the one the rail's Today would open.
fn written(names: &[String], d: i64) -> Option<&String> {
    let forms = api::journal_forms(&iso(d));
    names.iter().filter(|n| day_of(n) == Some(d)).min_by_key(|n| forms.iter().position(|f| f == *n).unwrap_or(forms.len()))
}

/// The first day of the month a day is in, and how many days that month has.
fn month_of(d: i64) -> (i64, i64) {
    let (y, m, _) = sheet::civil_from_days(d);
    let first = sheet::days_from_civil(y, m, 1);
    let next = if m == 12 { sheet::days_from_civil(y + 1, 1, 1) } else { sheet::days_from_civil(y, m + 1, 1) };
    (first, next - first)
}

/// The same day of the month before or after, or that month's last day. Never past today, unless the day it is from was.
fn month_step(d: i64, by: i64, today: i64) -> i64 {
    let (first, len) = month_of(d);
    let there = if by < 0 { first - 1 } else { first + len };
    let (to, n) = month_of(there);
    let at = to + (d - first).min(n - 1);
    if to <= today { at.min(today) } else { at }
}

/* ---------- the tree ---------- */

pub fn is_month(id: &str) -> bool {
    id.starts_with(MONTH)
}

fn month_id(d: i64) -> String {
    format!("{MONTH}{}", &iso(d)[..7])
}

fn month_name(d: i64, today: i64) -> String {
    let (y, m, _) = sheet::civil_from_days(d);
    let name = names::MONTHS[(m - 1) as usize];
    if y == sheet::civil_from_days(today).0 { name.to_owned() } else { format!("{name} {y}") }
}

/// `Monday 21`, for a day whose month is said elsewhere or is plain.
fn in_month(d: i64) -> String {
    format!("{} {}", names::weekday(d), sheet::civil_from_days(d).2)
}

/// What the tree calls one of the newest days.
fn lately(d: i64, today: i64) -> String {
    match today - d {
        0 => "Today".into(),
        1 => "Yesterday".into(),
        2..=6 => in_month(d),
        _ => names::said(d, sheet::civil_from_days(today).0),
    }
}

/// Takes the days to fold away out of what the tree is built from: all but the newest few.
/// A day with pages of its own under it is a folder, and stays where it is.
pub fn take_older(pages: &mut Vec<Node>, dirs: &[String]) -> Vec<Node> {
    let mut days: Vec<(i64, String)> = pages.iter().filter_map(|n| Some((day_of(&n.path)?, n.path.clone()))).collect();
    if days.len() <= LISTED {
        return Vec::new();
    }
    let parents: std::collections::HashSet<&str> = pages.iter().map(|n| n.path.as_str()).chain(dirs.iter().map(String::as_str)).filter_map(|p| p.strip_prefix(DIR)?.strip_prefix('/')?.split_once('/').map(|(d, _)| d)).collect();
    days.retain(|(_, p)| !parents.contains(&p[DIR.len() + 1..]));
    days.sort_by(|a, b| b.cmp(a));
    let old: std::collections::HashSet<String> = days.into_iter().skip(LISTED).map(|(_, p)| p).collect();
    let (older, rest) = std::mem::take(pages).into_iter().partition(|n| old.contains(&n.path));
    *pages = rest;
    older
}

/// Names the days the tree lists, and puts the older ones back under their months. `true` when the tree has days, and so is to be sorted.
pub fn fold_months(m: &mut Files, older: Vec<Node>, today: i64) -> bool {
    let named = |n: &Node| (!n.dname.is_empty() && names::date(&n.dname).is_none()).then(|| n.dname.clone());
    let listed: Vec<(String, i64)> = m.children(Some(DIR)).filter_map(|id| Some((id.to_owned(), day_of(id)?))).collect();
    let any = !listed.is_empty();
    for (id, d) in listed {
        if let Some(n) = m.get_mut(&id).filter(|n| !n.dir) {
            n.name = n.data.as_ref().and_then(named).unwrap_or_else(|| lately(d, today));
        }
    }
    for n in older {
        let Some(d) = day_of(&n.path) else { continue };
        let month = month_id(d);
        if !m.contains(&month) {
            m.insert(Some(DIR), &month, FileNode { name: month_name(d, today), path: month.clone(), dir: true, data: None });
        }
        let path = n.path.clone();
        m.insert(Some(&month), &path, FileNode { name: named(&n).unwrap_or_else(|| in_month(d)), path: path.clone(), dir: false, data: Some(n) });
    }
    any
}

/// The order of rows when either is a day or a month: the days, newest first, then the months, newest first, then
/// what else is in the folder. `None` when neither is, for the tree's own order.
pub fn order(a: &FileNode<Node>, b: &FileNode<Node>) -> Option<Ordering> {
    fn rank(n: &FileNode<Node>) -> (u8, i64, &str) {
        match day_of(&n.path).filter(|_| !n.dir) {
            Some(d) => (0, -d, ""),
            None => n.path.strip_prefix(MONTH).map_or((2, 0, ""), |m| (1, 0, m)),
        }
    }
    let (x, y) = (rank(a), rank(b));
    (x.0 < 2 || y.0 < 2).then(|| x.0.cmp(&y.0).then(x.1.cmp(&y.1)).then(y.2.cmp(x.2)).then_with(|| a.path.cmp(&b.path)))
}

/// What each month's row says of the days in it: `15`, or `17 more` when others of that month are listed above it.
pub fn badges(m: &Files) -> HashMap<String, String> {
    let listed: Vec<String> = m.children(Some(DIR)).filter_map(day_of).map(month_id).collect();
    m.children(Some(DIR))
        .filter(|id| is_month(id))
        .map(|id| {
            let n = m.children(Some(id)).count();
            (id.to_owned(), if listed.iter().any(|x| x == id) { format!("{n} more") } else { n.to_string() })
        })
        .collect()
}

/* ---------- a day in front ---------- */

/// A day's name, with its year when that is not this one.
pub fn said(d: i64) -> String {
    names::said(d, names::this_year())
}

/// The day shown that has no page.
pub fn blank_day(s: &App) -> Option<i64> {
    s.day.filter(|_| !s.memory && s.open.is_none() && s.folder.as_deref() == Some(DIR) && no_screen(s))
}

/// The day in front, written or not. Another ship's page, and an old version of one, is not walked from.
pub fn in_front(s: &App) -> Option<i64> {
    if s.memory || s.remote.is_some() || s.old.is_some() || !no_screen(s) {
        return None;
    }
    match s.open.as_ref().map(|p| p.name.as_str()).or(s.want.as_deref()) {
        Some(name) => day_of(name),
        None => blank_day(s),
    }
}

/// Shows a day: its page, or that there is none. Nothing is made and nothing is asked of the ship for a day with no page.
pub fn go(s: &mut App, d: i64) {
    if !leave_edit(s) {
        return;
    }
    if let Some(name) = written(&s.names, d).cloned() {
        s.files.select(&name);
        open_page(s, &name);
        return;
    }
    s.files.select(DIR);
    show_folder(s, DIR);
    s.day = Some(d);
}

/// Goes back to the day a page was started for, when it was let go before it was kept.
pub fn back_to_blank(s: &mut App, name: &str) {
    if !s.memory
        && let Some(d) = day_of(name)
    {
        (s.folder, s.day) = (Some(DIR.to_owned()), Some(d));
    }
}

/// Opens the day shown when a read of the ship brought its page.
pub fn arrived(s: &mut App) {
    if let Some(d) = blank_day(s)
        && written(&s.names, d).is_some()
    {
        go(s, d);
    }
}

/// Whether a day can be gone to: any up to today, and one after it that has a page.
fn reachable(s: &App, d: i64, today: i64) -> bool {
    d <= today || written(&s.names, d).is_some()
}

/// The month opened or shut by the day's own button. In a window with a sidebar it stands under the tree, so both are shown.
fn turn_month(s: &mut App) {
    if is_mobile_width(s.global.viewport_w) {
        s.global.month_shut ^= true;
        return;
    }
    let hidden = !s.global.sidebar.is_open() || s.over.is_some();
    s.global.month_shut = !hidden && !s.global.month_shut;
    s.global.sidebar.set_open(true);
    s.over = None;
}

/// The day header: the day before, the day itself, the day after, and back to today. `short` is for a bar with little room.
pub fn header(s: &App, d: i64, short: bool, k: &Kit) -> El {
    let now = today();
    let mobile = is_mobile_width(s.global.viewport_w);
    let year = sheet::civil_from_days(now).0;
    let whole = names::said(d, year);
    let shown = if short {
        let (y, m, n) = sheet::civil_from_days(d);
        let month = &names::MONTHS[(m - 1) as usize][..3];
        if y == year { format!("{} {n} {month}", &names::weekday(d)[..3]) } else { format!("{n} {month} {y}") }
    } else {
        whole.clone()
    };
    let step = |key: &'static str, icon: &'static rune::Icon, name: &'static str, to: i64| IconButton::new(icon).variant(IconButtonVariant::GhostMuted).help(name).disabled(!reachable(s, to, now)).on_press(move |s: &mut App| go(s, to)).build(k).key(key);
    let open = month_shown(s);
    let day = row()
        .key("day")
        .role("button")
        .label(format!("{whole}: {} the month", if open { "hide" } else { "show" }))
        .help(if open { "Hide the month" } else { "Show the month" })
        .expanded(open)
        .min_w(0.0)
        .shrink()
        .gap(4.0)
        .px(6.0)
        .h(if mobile { 40.0 } else { 24.0 })
        .center_y()
        .radius(k.radius.sm)
        .hover(k.c.hover)
        .on_press(turn_month)
        .child(text(shown).key("title").font(k.ty.ui_medium).color(k.c.text_base).truncate().min_w(0.0).help_when_truncated(whole.clone()))
        .children(mobile.then(|| rune::icon(&head::DOWN, 12.0).color(k.c.text_muted).a11y_hidden()));
    let mut out = row().key("day-nav").min_w(0.0).shrink().gap(2.0).center_y().child(step("day-before", &tabhead::LEFT, "Day before", d - 1)).child(day).child(step("day-after", &tabhead::RIGHT, "Day after", d + 1));
    if d != now {
        out = out.child(Button::new("Today").control_size(ControlSize::Small).variant(ButtonVariant::Ghost).help("Back to today").on_press(move |s: &mut App| go(s, now)).build(k).key("day-today"));
    }
    out
}

/// Whether the month is on the screen.
pub fn month_shown(s: &App) -> bool {
    !s.global.month_shut && in_front(s).is_some() && if is_mobile_width(s.global.viewport_w) { !s.editing } else { s.global.sidebar.is_open() && s.over.is_none() }
}

/// The month of the day in front. The days with writing are marked, and pressing one shows it.
pub fn month(s: &App, d: i64, k: &Kit) -> El {
    let c = &k.c;
    let mobile = is_mobile_width(s.global.viewport_w);
    let now = today();
    let (first, len) = month_of(d);
    let has: std::collections::HashSet<i64> = s.names.iter().filter_map(|n| day_of(n)).collect();
    let (y, m, _) = sheet::civil_from_days(d);
    let title = format!("{} {y}", names::MONTHS[(m - 1) as usize]);
    let next = first + len;
    let turn = |key: &'static str, icon: &'static rune::Icon, name: &'static str, by: i64, on: bool| {
        let to = month_step(d, by, now);
        IconButton::new(icon).variant(IconButtonVariant::GhostMuted).help(name).disabled(!on).on_press(move |s: &mut App| go(s, to)).build(k).key(key)
    };
    let top = row()
        .w_full()
        .pl(4.0)
        .center_y()
        .child(text(title.clone()).key("month-name").font(k.ty.ui_medium).color(c.text_base).truncate().grow(1.0).min_w(0.0))
        .child(turn("month-before", &tabhead::LEFT, "Month before", -1, true))
        .child(turn("month-after", &tabhead::RIGHT, "Month after", 1, next <= now || has.iter().any(|x| *x >= next)));
    let cell = |e: El| e.w(0.0).grow(1.0).min_w(0.0);
    let mut grid = col().w_full().gap(2.0).child(row().w_full().gap(2.0).a11y_hidden().children(["M", "T", "W", "T", "F", "S", "S"].map(|x| cell(row().justify_center()).child(text(x).font(k.ty.text_xsmall).color(c.text_muted)))));
    // the week starts on Monday, and 1970-01-01 was a Thursday
    let mut at = first - (first + 3).rem_euclid(7);
    while at < next {
        let mut week = row().w_full().gap(2.0);
        for x in at..at + 7 {
            if x < first || x >= next {
                week = week.child(cell(el()));
                continue;
            }
            let (on, wrote) = (x == d, has.contains(&x));
            let can = x <= now || wrote;
            let color = if on { c.text_accent } else if wrote { c.text_base } else { c.text_muted };
            let mut b = cell(el())
                .key(format!("day:{}", iso(x)))
                .role("button")
                .label(format!("{}{}{}", names::said(x, y), if wrote { ", written" } else { "" }, if on { ", showing" } else { "" }))
                .h(if mobile { 36.0 } else { 26.0 })
                .center()
                .radius(k.radius.sm)
                .child(text((x - first + 1).to_string()).font(if wrote { k.ty.small_medium } else { k.ty.small }).color(color));
            if wrote {
                b = b.child(row().justify_center().pin(Some(0.0), None, Some(0.0), Some(if mobile { 4.0 } else { 2.0 })).inert().child(el().size(4.0, 4.0).radius(2.0).fill(c.text_accent)));
            }
            if on {
                b = b.fill(sel_tint(k)).border(1.0, sel_border(k));
            }
            week = week.child(if can {
                b.cursor(rune::Cursor::Pointer).hover(c.hover).on_press(move |s: &mut App| {
                    // a phone's month stands over the page it was opened to find
                    s.global.month_shut |= is_mobile_width(s.global.viewport_w);
                    go(s, x);
                })
            } else {
                b.opacity(0.4).disabled(true)
            });
        }
        grid = grid.child(week);
        at += 7;
    }
    col().key("month").role("group").label(title).w_full().gap(4.0).child(top).child(grid)
}

/// A day with no page: what it is, and the way to write on it.
pub fn blank_view(d: i64, s: &App, k: &Kit) -> El {
    let mobile = is_mobile_width(s.global.viewport_w);
    let page = col()
        .key("blank-day")
        .w_full()
        .max_w(760.0)
        .min_w(0.0)
        .padding(if mobile { 16.0 } else { 28.0 })
        .gap(14.0)
        .items_start()
        .child(text(said(d)).key("blank-title").role("heading").font(rune::TextStyle { size: 28.0, weight: 650.0, line_height: 36.0, ..k.ty.body }).color(k.c.text_base).wrap())
        .child(text("Nothing written this day.").font(k.ty.body).color(k.c.text_muted))
        .child(Button::new("Start writing").control_size(if mobile { ControlSize::Large } else { ControlSize::Regular }).variant(ButtonVariant::Contrast).help("The page is made when you save").on_press_tx(move |s: &mut App, tx| {
            start_named(s, format!("{DIR}/{}", iso(d)));
            tx.instant();
            tx.focus_when_shown(live::field(s), false);
        }).build(k).key("day-start"));
    col().w_full().items_center().child(page)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::sample;

    fn day(y: i64, m: i64, d: i64) -> i64 {
        sheet::days_from_civil(y, m, d)
    }

    fn page(p: &str) -> Node {
        Node { path: p.into(), page: true, kind: "md".into(), ..Node::default() }
    }

    fn rows(m: &Files, at: &str) -> Vec<String> {
        m.children(Some(at)).map(|id| m.get(id).unwrap().name.clone()).collect()
    }

    /// The sample with these day pages in its journal and no other.
    fn with_days(days: &[i64]) -> App {
        let mut s = sample("welcome");
        s.names.retain(|n| day_of(n).is_none());
        for d in days {
            let name = format!("journal/{}", iso(*d));
            s.names.push(name.clone());
            s.cache.insert(name.clone(), Page { name, body: format!("wrote {d}\n"), kind: "md".into(), rev: 1 });
        }
        redraw_tree(&mut s);
        s
    }

    fn run(s: App, w: f32) -> rune::Runtime<App> {
        let mut rt = rune::Runtime::new(s, crate::view, (w, 900.0), rune::Env::default());
        rt.frame(0.0);
        rt
    }

    fn press(rt: &mut rune::Runtime<App>, key: &str, t: f64) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(t);
    }

    #[test]
    fn an_empty_day_makes_nothing_until_writing_on_it_is_saved() {
        let now = today();
        let mut s = with_days(&[now, now - 5]);
        open_page(&mut s, &format!("journal/{}", iso(now)));
        let kept = |s: &App| (s.names.clone(), s.cache.len(), s.queue.len(), s.prefs.recent.clone(), s.prefs.last.clone(), s.trail.clone(), s.dirs.clone());
        let was = kept(&s);
        for d in 1..=4 {
            go(&mut s, now - d);
            assert_eq!((blank_day(&s), in_front(&s)), (Some(now - d), Some(now - d)));
            assert!(s.open.is_none() && !s.editing && !home::shown(&s) && !s.page_req.is_pending());
        }
        assert_eq!(kept(&s), was);
        // started and let go: still nothing, and the day is shown again
        start_named(&mut s, format!("journal/{}", iso(now - 4)));
        assert!(s.editing && s.capture && blank_day(&s).is_none());
        cancel_edit(&mut s);
        assert_eq!((blank_day(&s), kept(&s)), (Some(now - 4), was));
        // written on and saved: a page as any other
        start_named(&mut s, format!("journal/{}", iso(now - 4)));
        s.edit = TextEdit::new("garlic\n");
        s.rich = false;
        save(&mut s);
        assert!(written(&s.names, now - 4).is_some() && in_front(&s) == Some(now - 4) && blank_day(&s).is_none());
        // and the next day back has its page
        go(&mut s, now - 5);
        assert_eq!(s.open.as_ref().map(|p| p.name.clone()), Some(format!("journal/{}", iso(now - 5))));
    }

    #[test]
    fn a_day_shown_empty_opens_when_its_page_comes_and_goes_when_another_screen_does() {
        let now = today();
        let mut s = with_days(&[]);
        go(&mut s, now);
        s.inbox = true;
        assert!(blank_day(&s).is_none() && in_front(&s).is_none());
        s.inbox = false;
        // the journal's own folder is the folder
        show_folder(&mut s, DIR);
        assert!(blank_day(&s).is_none() && s.folder.as_deref() == Some(DIR));
        go(&mut s, now);
        open_page(&mut s, "welcome");
        assert!(s.day.is_none() && in_front(&s).is_none());
        go(&mut s, now);
        let name = format!("journal/{}", iso(now));
        arrived(&mut s);
        assert_eq!(blank_day(&s), Some(now), "nothing came");
        s.names.push(name.clone());
        s.cache.insert(name.clone(), Page { name: name.clone(), body: "from the phone\n".into(), kind: "md".into(), rev: 1 });
        arrived(&mut s);
        assert_eq!(s.open.as_ref().map(|p| p.name.clone()), Some(name));
    }

    #[test]
    fn a_day_is_found_under_each_of_its_names() {
        let d = day(2026, 11, 7);
        for n in ["journal/2026-11-07", "journal/2026.11.7", "journal/2026.11.07"] {
            assert_eq!(day_of(n), Some(d), "{n}");
        }
        for n in ["journal/2026-13-01", "journal/2026-02-30", "journal/daily", "journal/2026-11-07/more", "2026-11-07", "journals/2026-11-07", "journal"] {
            assert_eq!(day_of(n), None, "{n}");
        }
        let names: Vec<String> = ["journal/2026.11.7", "journal/2026-11-07"].map(String::from).into();
        assert_eq!(written(&names, d).map(String::as_str), Some("journal/2026-11-07"));
        assert_eq!(written(&names[..1], d).map(String::as_str), Some("journal/2026.11.7"));
        assert_eq!(written(&names, d + 1), None);
    }

    #[test]
    fn a_month_is_stepped_by_its_days_and_never_past_today() {
        let now = day(2026, 12, 23);
        assert_eq!(month_of(day(2028, 2, 9)), (day(2028, 2, 1), 29));
        assert_eq!(month_step(day(2026, 12, 31), -1, day(2026, 12, 31)), day(2026, 11, 30));
        assert_eq!(month_step(day(2026, 11, 30), 1, now), now);
        assert_eq!(month_step(day(2026, 11, 3), 1, now), day(2026, 12, 3));
        assert_eq!(month_step(day(2027, 1, 5), -1, now), day(2026, 12, 5));
        // a page dated ahead is gone to all the same
        assert_eq!(month_step(now, 1, now), day(2027, 1, 23));
    }

    #[test]
    fn the_tree_lists_the_last_days_and_folds_the_rest_by_month() {
        let now = day(2026, 12, 23);
        let mut paths: Vec<String> = (1..=23).map(|d| format!("journal/2026-12-{d:02}")).collect();
        paths.extend(["journal/2026-11-30", "journal/2026.11.2", "journal/2025-12-31", "journal/daily", "journal/2026-12-02/photos", "garden/plan", "top"].map(String::from));
        let build = |keep: &Files, desc: bool, paths: &[String]| files_of(paths.iter().map(|p| page(p)).collect(), keep, desc, Some(now), |d| starts_open(false, d));
        let mut m = build(&Files::default(), false, &paths);
        assert_eq!(rows(&m, "journal"), ["Today", "Yesterday", "Monday 21", "December", "November", "December 2025", "2026-12-02", "daily"]);
        let said = badges(&m);
        assert_eq!((said[" month/2026-12"].as_str(), said[" month/2026-11"].as_str(), said[" month/2025-12"].as_str()), ("19 more", "2", "1"));
        assert_eq!(rows(&m, " month/2026-12")[..2], ["Sunday 20", "Saturday 19"]);
        // every page has its row, under its own path
        assert!(paths.iter().all(|p| m.get(p).is_some_and(|n| n.path == *p)));
        // months start shut, and the folder open
        assert!(m.is_expanded("journal") && !m.is_expanded(" month/2026-12"));
        m.expand_to("journal/2026-12-05");
        m.select("journal/2026-12-05");
        assert!(m.is_expanded(" month/2026-12") && m.is_selected("journal/2026-12-05"));
        // an open month stays open over a read, and Sort leaves the days as they were
        let mut m = build(&m, false, &paths);
        assert!(m.is_expanded(" month/2026-12") && !m.is_expanded(" month/2026-11"));
        sort_files(&mut m, true, true);
        assert_eq!(rows(&m, "journal")[..5], ["Today", "Yesterday", "Monday 21", "December", "November"]);
        // few days are only listed, and those long gone say their month
        let few = build(&Files::default(), false, &["journal/2026-10-05", "journal/2026-12-22", "journal/2024-01-01"].map(String::from));
        assert_eq!(rows(&few, "journal"), ["Yesterday", "Monday 5 October", "Monday 1 January 2024"]);
        // memories of the same names are not days
        let know = files_of(paths.iter().map(|p| page(p)).collect(), &Files::default(), false, None, |_| true);
        assert!(!know.contains(" month/2026-12") && know.get("journal/2026-12-23").is_some_and(|n| n.name == "2026-12-23"));
    }

    #[test]
    fn a_day_given_a_name_keeps_it_in_the_tree() {
        let now = day(2026, 12, 23);
        let named = |p: &str, d: &str| Node { dname: d.into(), ..page(p) };
        let nodes = vec![named("journal/2026-12-23", "2026-12-23"), named("journal/2026-12-22", "The flood"), page("journal/2026-12-21"), named("journal/2026-12-20", "Solstice eve")];
        let m = files_of(nodes, &Files::default(), false, Some(now), |_| true);
        assert_eq!(rows(&m, "journal"), ["Today", "The flood", "Monday 21", "December"]);
        assert_eq!(rows(&m, " month/2026-12"), ["Solstice eve"]);
    }

    #[test]
    fn the_day_header_walks_and_the_month_marks_what_is_written() {
        let now = today();
        let mut s = with_days(&[now, now - 1]);
        s.global.sidebar.set_open(true);
        open_page(&mut s, &format!("journal/{}", iso(now)));
        let mut rt = run(s, 1300.0);
        assert!(rt.find("day-today").is_none() && rt.find("rename").is_none() && rt.find("month").is_some());
        press(&mut rt, "day-after", 0.1);
        assert_eq!(in_front(&rt.state), Some(now), "there is no going past today");
        press(&mut rt, "day-before", 0.2);
        press(&mut rt, "day-before", 0.3);
        assert_eq!(blank_day(&rt.state), Some(now - 2));
        assert_eq!(tab_label(&rt.state, 0), said(now - 2));
        assert!(rt.find("blank-day").is_some() && rt.find("edit").is_none());
        press(&mut rt, "month-before", 0.4);
        assert!(in_front(&rt.state).is_some_and(|d| d < now - 2 && blank_day(&rt.state) == Some(d)));
        press(&mut rt, "day-today", 0.5);
        assert!(rt.state.open.is_some() && in_front(&rt.state) == Some(now));
        press(&mut rt, "day", 0.6);
        assert!(!month_shown(&rt.state));
        // with the sidebar put away the day brings both back
        rt.update(|s, _| s.global.sidebar.set_open(false));
        rt.frame(0.7);
        press(&mut rt, "day", 0.8);
        assert!(month_shown(&rt.state) && rt.state.global.sidebar.is_open());
    }

    #[test]
    fn on_a_phone_a_day_picked_in_the_month_puts_the_month_away() {
        let now = today();
        let mut s = with_days(&[now]);
        s.global.viewport_w = 390.0;
        open_page(&mut s, &format!("journal/{}", iso(now)));
        let mut rt = run(s, 390.0);
        let (first, _) = month_of(now);
        assert!(rt.find("month").is_some());
        press(&mut rt, &format!("day:{}", iso(first)), 0.1);
        assert_eq!(in_front(&rt.state), Some(first));
        assert!(!month_shown(&rt.state));
        press(&mut rt, "day", 0.2);
        assert!(month_shown(&rt.state));
        press(&mut rt, "day-start", 0.3);
        assert!(rt.state.capture == (first != now) && !month_shown(&rt.state));
    }

    #[test]
    fn a_month_row_only_folds() {
        let now = today();
        let mut s = with_days(&(0..60).map(|d| now - d).collect::<Vec<_>>());
        let month = month_id(now - 59);
        assert!(s.files.contains(&month) && !s.files.is_expanded(&month));
        // opening a day in it opens it, and that is kept as any folder's fold is
        s.files.expand_to(&format!("journal/{}", iso(now - 59)));
        assert!(note_folds(&mut s) && s.prefs.pages_turned.contains(&month));
        s.files = Files::default();
        redraw_tree(&mut s);
        assert!(s.files.is_expanded(&month));
    }
}

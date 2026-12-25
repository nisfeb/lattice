//! The Inbox: a row for each page, thread or folder that has news, with how
//! many are new. A row opens to its thread, read in order and answered there.
//! What waits for a yes stays on top.

use super::*;
use std::borrow::Cow;

/// One message of a thread: a comment, or a notice that has none.
pub(super) struct Msg<'a> {
    who: &'a str,
    when: &'a str,
    body: Cow<'a, str>,
    new: bool,
    /// The comment's id, where it is one the ship still has.
    id: Option<&'a str>,
}

/// One row: what it is about, and all that was said of it, oldest first.
pub(super) struct Row<'a> {
    key: String,
    /// The page of this ship whose comments these are.
    page: Option<&'a str>,
    /// The newest notice in it, for what is not a page of this ship.
    about: Option<&'a Notice>,
    msgs: Vec<Msg<'a>>,
    /// The notices in it that are not read.
    unread: Vec<&'a str>,
}

impl Row<'_> {
    fn at(&self) -> i64 {
        self.msgs.last().and_then(|m| api::da_secs(m.when)).unwrap_or(0)
    }
}

/// What a notice's row goes by: notices of one page, thread, share or folder are one row.
fn key_of(n: &Notice) -> String {
    match (n.kind.as_str(), n.opens()) {
        ("comment", _) => page_key(&n.place),
        (_, Opens::Thread(board, post)) => format!("thread:{board}:{}", post.unwrap_or(0)),
        (_, Opens::Access) => format!("ask:{}:{}", n.place, n.title),
        (kind, _) => format!("{}:{}{}", if kind == "folder" { "folder" } else { "share" }, n.host, n.place),
    }
}

fn page_key(page: &str) -> String {
    format!("page:{page}")
}

/// What a notice says: its own words, after what happened where the row's name does not tell that.
pub(super) fn words(n: &Notice) -> Cow<'_, str> {
    match n.kind.as_str() {
        // "3 new pages in notes from ~zod", under a row that has the folder and the ship already
        "folder" => Cow::Borrowed(n.title.rsplit_once(" in ").map_or(n.title.as_str(), |(first, _)| first)),
        "comment" | "reply" | "remote" if !n.body.is_empty() => Cow::Borrowed(&n.body),
        _ if n.body.is_empty() => Cow::Owned(n.label()),
        _ => Cow::Owned(format!("{}: {}", n.label(), n.body)),
    }
}

/// Whether a notice is about this comment. The ship cuts a notice's text short, perhaps inside a letter.
fn tells_of(n: &Notice, m: &Comment) -> bool {
    n.who == m.author && m.body.trim_start().starts_with(n.body.trim().trim_end_matches(['\u{fffd}', '\u{2026}']))
}

/// The rows, the one with the newest message first. `whole` says that `comments` is every comment there is,
/// so that a notice already read whose comment is not among them is of one since removed.
pub(super) fn rows<'a>(comments: &'a [Comment], whole: bool, notices: &'a [Notice]) -> Vec<Row<'a>> {
    let mut at: HashMap<String, usize> = HashMap::new();
    let mut out: Vec<Row<'a>> = Vec::new();
    let mut slot = |key: String, page: Option<&'a str>, out: &mut Vec<Row<'a>>| {
        *at.entry(key.clone()).or_insert_with(|| {
            out.push(Row { key, page, about: None, msgs: Vec::new(), unread: Vec::new() });
            out.len() - 1
        })
    };
    // each page's comments, with where each stands among its row's messages
    let mut of: HashMap<&str, Vec<&Comment>> = HashMap::new();
    for m in comments {
        let i = slot(page_key(&m.page), Some(&m.page), &mut out);
        out[i].msgs.push(Msg { who: &m.author, when: &m.when, body: Cow::Borrowed(&m.body), new: false, id: Some(&m.id) });
        of.entry(&m.page).or_default().push(m);
    }
    let mut told: std::collections::HashSet<&str> = std::collections::HashSet::new();
    for n in notices {
        let page = (n.kind == "comment").then_some(n.place.as_str());
        // the comment it tells of, and of two alike the one made nearest to it
        let when = api::da_secs(&n.when).unwrap_or(0);
        let hit = page
            .and_then(|p| of.get(p))
            .and_then(|list| list.iter().enumerate().filter(|(_, m)| !told.contains(m.id.as_str()) && tells_of(n, m)).min_by_key(|(_, m)| api::da_secs(&m.when).unwrap_or(0).abs_diff(when)));
        if hit.is_none() && n.read && whole && page.is_some() {
            continue;
        }
        let i = slot(key_of(n), page, &mut out);
        let row = &mut out[i];
        match hit {
            Some((j, m)) => {
                told.insert(&m.id);
                row.msgs[j].new = !n.read;
            }
            None => row.msgs.push(Msg { who: &n.who, when: &n.when, body: words(n), new: !n.read, id: None }),
        }
        if !n.read {
            row.unread.push(&n.id);
        }
        if row.about.is_none_or(|a| api::da_secs(&a.when) < api::da_secs(&n.when)) {
            row.about = Some(n);
        }
    }
    for r in &mut out {
        r.msgs.sort_by_key(|m| api::da_secs(m.when).unwrap_or(0));
    }
    out.sort_by_key(|r| std::cmp::Reverse(r.at()));
    out
}

fn rows_of(s: &App) -> Vec<Row<'_>> {
    let whole = s.comments_known && s.comments_total <= s.comments.len() as u64;
    rows(&s.comments, whole, &s.notices)
}

/// The row that stands open: the one chosen, and until one is the first with something new. Empty is none.
fn open_key(s: &App) -> String {
    s.inbox_open.clone().unwrap_or_else(|| rows_of(s).iter().find(|r| !r.unread.is_empty()).map(|r| r.key.clone()).unwrap_or_default())
}

/// Holds the row that opened by itself, so that news on another page does not shut it.
pub(super) fn settle(s: &mut App) {
    if s.inbox && s.inbox_open.is_none() {
        s.inbox_open = Some(open_key(s)).filter(|k| !k.is_empty());
    }
}

/// The page a reply typed in the Inbox is for: the open row's, or none.
pub(super) fn answers(s: &App) -> String {
    open_key(s).strip_prefix("page:").unwrap_or_default().to_owned()
}

/// Opens a row and shuts the one before it. What was typed stays with its own page.
fn turn(s: &mut App, key: &str) {
    s.inbox_open = Some(if open_key(s) == key { String::new() } else { key.to_owned() });
    sync_draft(s);
}

/// How long ago something was, in a few letters: `now`, `12m`, `9h`, then the day.
pub(super) fn short_time(at: i64, now: i64, offset: i64) -> String {
    let past = (now - at).max(0);
    if past < 60 {
        return "now".into();
    }
    if past < 3600 {
        return format!("{}m", past / 60);
    }
    let (day, today) = ((at + offset).div_euclid(86_400), (now + offset).div_euclid(86_400));
    let (y, m, d) = sheet::civil_from_days(day);
    let said = names::day(&format!("{y:04}-{m:02}-{d:02}"), sheet::civil_from_days(today).0).unwrap_or_default();
    let (week, date) = said.split_once(' ').unwrap_or((&said, &said));
    match today - day {
        ..=0 => format!("{}h", past / 3600),
        1 => "Yesterday".into(),
        2..=6 => week.to_owned(),
        _ => date.to_owned(),
    }
}

/// When something was, in a few letters, with the whole date on hover.
pub(super) fn when_short(when: &str, k: &Kit) -> El {
    let full = Rev::format_when(when);
    let said = api::da_secs(when).map_or_else(|| full.clone(), |at| short_time(at, (api::now_millis() / 1000) as i64, api::utc_offset_secs()));
    text(said).help(full).font(k.ty.small).color(k.c.text_muted)
}

/// A ship's name as it is read. A comet's is eight words long, and goes by its first and last.
pub(super) fn short_ship(ship: &str) -> String {
    if !api::is_comet(ship) {
        return ship.to_owned();
    }
    let end = |c: char| !c.is_ascii_lowercase();
    let first = ship.trim_start_matches('~').split(end).next().unwrap_or_default();
    format!("~{first}\u{2026}{}", ship.rsplit(end).next().unwrap_or_default())
}

/// A folder's name as words: `/plans/field-notes` is `Field notes`. Another ship's folder has no title here.
pub(super) fn words_of(path: &str) -> String {
    let leaf = path.trim_end_matches('/').rsplit('/').next().unwrap_or_default().replace('-', " ");
    let mut c = leaf.chars();
    c.next().map(|first| first.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// What a row is called, and where that is.
fn named(s: &App, r: &Row) -> names::Shown {
    if let Some(p) = r.page {
        return page_shown_as(s, p);
    }
    let Some(n) = r.about else { return names::Shown { title: String::new(), folder: String::new() } };
    let or_place = |t: &str| if t.is_empty() { n.place.clone() } else { t.to_owned() };
    match n.opens() {
        Opens::Thread(board, _) => names::Shown { title: or_place(&n.title), folder: format!("Forum / {board}") },
        Opens::Access if page_names(s).contains(&n.title) => names::Shown { folder: "Asks to edit".into(), ..page_shown_as(s, &n.title) },
        Opens::Access => names::Shown { title: or_place(&n.title), folder: "Asks to edit".into() },
        _ if n.kind == "folder" => names::Shown { title: words_of(&n.place), folder: format!("{}\u{2019}s folder", short_ship(&n.host)) },
        _ => names::Shown { title: or_place(&swm::name(&swm::from_path(&n.host, &n.place))), folder: format!("From {}", short_ship(&n.host)) },
    }
}

/// Marks notices read behind what is on the screen. The marks going is all there is to say of it.
pub(super) fn mark_behind(s: &mut App, ids: Vec<String>) {
    let mut went = 0;
    for n in s.notices.iter_mut().filter(|n| !n.read && ids.contains(&n.id)) {
        n.read = true;
        went += 1;
    }
    s.waiting.unread = s.waiting.unread.saturating_sub(went);
    if let Some(c) = s.conn.clone() {
        spawn(move || {
            for id in &ids {
                drop(c.notice_read(Some(id)));
            }
        });
    }
}

/// Marks a row's notices read, one request for each: the ship takes one or all.
fn mark_group(s: &mut App, ids: Vec<String>) {
    match s.conn.clone() {
        Some(c) => s.op_req.request((c, ids), |(c, ids)| {
            let left: Vec<String> = ids.iter().filter_map(|id| c.notice_read(Some(id)).err()).collect();
            match left.first() {
                Some(e) if left.len() == ids.len() => Err(e.clone()),
                Some(e) => Ok(Op::Commented(format!("{} of {} could not be marked read: {e}", left.len(), ids.len()))),
                None => Ok(Op::Commented("marked read".into())),
            }
        }),
        None => mark_behind(s, ids),
    }
}

/// Posts what is typed under the open row on its page, and marks what was new there read. A post that
/// fails leaves the text in its field and the thread as it was.
fn reply(s: &mut App) {
    sync_draft(s);
    let page = answers(s);
    let body = s.comment.text.trim().to_owned();
    if page.is_empty() || body.is_empty() || s.comment_sending {
        return;
    }
    settle(s);
    let ids: Vec<String> = rows_of(s).iter().filter(|r| r.page == Some(&page)).flat_map(|r| &r.unread).map(|i| (*i).to_owned()).collect();
    let title = page_shown_as(s, &page).title;
    let Some(c) = s.conn.clone() else {
        s.note = "sample pages take no comments".into();
        return;
    };
    s.comment_sending = true;
    s.comment_req.request((c, page, body, ids, title), |(c, page, body, ids, title)| {
        c.comment(&page, &body)?;
        // it is posted: a mark that does not take is said, and is no reason to keep the text to send again
        let left = ids.iter().filter(|id| c.notice_read(Some(id)).is_err()).count();
        let say = match (ids.len(), left) {
            (0, _) => format!("posted on {title}"),
            (_, 0) => format!("posted on {title}, and marked read"),
            _ => format!("posted on {title}, but it could not be marked read"),
        };
        // the ship writes it in a step of its own behind the answer
        api::pause(std::time::Duration::from_millis(1500));
        Ok(Op::Posted(say, page, body))
    });
}

/// Answers a comment that waits. One let in is at its thread, which opens.
fn answer(s: &mut App, m: &Comment, yes: bool) {
    if yes {
        s.inbox_open = Some(page_key(&m.page));
        sync_draft(s);
    }
    match s.conn.clone() {
        Some(c) => s.op_req.request((c, m.page.clone(), m.id.clone()), move |(c, page, id)| {
            c.held_answer(&page, &id, yes)?;
            Ok(Op::Commented(if yes { "comment approved" } else { "comment rejected" }.into()))
        }),
        None => {
            s.held.retain(|h| h.id != m.id);
            s.waiting.held = s.held.len() as u32;
            if yes {
                s.comments.insert(0, m.clone());
            }
        }
    }
}

/// Opens a page from its row, with its comments beside it at the first new one.
fn open_thread(s: &mut App, page: &str, ids: Vec<String>, first: Option<String>, tx: &mut Tx) {
    open_comment_page(s, page);
    if s.inbox || s.open.as_ref().is_none_or(|p| p.name != page) && s.want.as_deref() != Some(page) {
        return;
    }
    pane_tab(s, rpane::Tab::Comments);
    if let Some(id) = first {
        tx.scroll_into_view(format!("comment-{id}"));
    }
    mark_behind(s, ids);
}

/// A comment that waits for a yes. The two answers stand at the two ends, so neither is pressed for the other.
fn held_card(s: &App, m: &Comment, busy: bool, k: &Kit) -> El {
    let tall = if is_mobile_width(s.global.viewport_w) { 40.0 } else { 0.0 };
    let c = &k.c;
    let size = if is_mobile_width(s.global.viewport_w) { ControlSize::Large } else { ControlSize::Small };
    let (yes, no, page) = (m.clone(), m.clone(), m.page.clone());
    let who = if api::is_comet(&m.author) { format!("{}, a comet, on", short_ship(&m.author)) } else { format!("{} on", m.author) };
    let title = page_shown_as(s, &m.page).title;
    col()
        .key(format!("held-{}", m.id))
        .w_full()
        .min_w(0.0)
        .px(12.0)
        .py(10.0)
        .gap(6.0)
        .radius(k.radius.md)
        .fill(c.layer_01)
        .border_sides([1.0, 1.0, 1.0, 3.0], c.warning.icon)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(text("Waiting for your yes").font(k.ty.small_medium).color(c.warning.fg).px(7.0).py(2.0).radius(999.0).fill(c.warning.bg))
                .child(when_short(&m.when, k)),
        )
        .child(text(format!("\u{201c}{}\u{201d}", m.body)).font(k.ty.ui).color(c.text_base).w_full().wrap_anywhere().selectable(true))
        .child(
            row()
                .w_full()
                .min_w(0.0)
                .gap(4.0)
                .center_y()
                .child(text(who).help(m.author.clone()).font(k.ty.small).color(c.text_muted).truncate().min_w(0.0))
                .child(
                    text(title.clone())
                        .key(format!("comment-page-{}", m.id))
                        .role("button")
                        .label(format!("Open {title}"))
                        .font(k.ty.small)
                        .color(c.text_accent)
                        .truncate()
                        .min_w(0.0)
                        .cursor(rune::Cursor::Pointer)
                        .on_press(move |s: &mut App| open_comment_page(s, &page)),
                ),
        )
        .child(
            row()
                .w_full()
                .pt(2.0)
                .center_y()
                .justify_between()
                .child(Button::new("Approve").control_size(size).variant(ButtonVariant::Contrast).disabled(busy).on_press(move |s: &mut App| answer(s, &yes, true)).build(k).min_h(tall).key(format!("held-approve-{}", m.id)))
                .child(Button::new("Reject").control_size(size).variant(ButtonVariant::Danger).disabled(busy).on_press(move |s: &mut App| answer(s, &no, false)).build(k).min_h(tall).key(format!("held-reject-{}", m.id))),
        )
}

/// A thread's row, and under it the thread when it is open.
fn thread_row(s: &App, r: &Row, open: bool, busy: bool, k: &Kit) -> El {
    let c = &k.c;
    let mobile = is_mobile_width(s.global.viewport_w);
    let size = if mobile { ControlSize::Large } else { ControlSize::Small };
    let shown = named(s, r);
    let new = r.unread.len();
    let last = r.msgs.last();
    let said = last.map(|m| format!("{}: {}", short_ship(m.who), m.body.split_whitespace().collect::<Vec<_>>().join(" "))).unwrap_or_default();
    let mut label = shown.said();
    if new > 0 {
        label.push_str(&format!(", {new} new"));
    }
    if !open {
        label.push_str(&format!(". {said}"));
    }
    let key = r.key.clone();
    // on a desktop the folder stands with the time, in the middle of the row's two lines
    let (name, folder) = if mobile {
        (shown.clone(), None)
    } else {
        let folder = (!shown.folder.is_empty()).then(|| text(shown.folder.clone()).font(k.ty.small).color(c.text_muted).truncate().max_w(260.0));
        (names::Shown { folder: String::new(), ..shown.clone() }, folder)
    };
    let head = row()
        .key(format!("inbox-row-{}", r.key))
        .role("button")
        .label(label)
        .expanded(open)
        .w_full()
        .min_w(0.0)
        .px(12.0)
        .py(10.0)
        .gap(9.0)
        .center_y()
        .radius(k.radius.md)
        .hover(c.hover)
        .cursor(rune::Cursor::Pointer)
        .on_press(move |s: &mut App| turn(s, &key))
        // its place is kept when there is nothing new, so the names stay in one line
        .child(el().w(7.0).h(7.0).radius(4.0).fill(if new > 0 { c.icon_accent } else { rune::Color::TRANSPARENT }))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(row().w_full().min_w(0.0).child(name_cells(&name, k.ty.ui_medium, c.text_base, mobile, k)))
                .children((!open).then(|| text(said).font(k.ty.small).color(c.text_muted).truncate().min_w(0.0))),
        )
        .children(folder)
        .children((new > 0).then(|| text(format!("{new} new")).font(k.ty.text_xsmall_medium).color(c.text_accent).px(7.0).py(2.0).radius(999.0).fill(sel_tint(k))))
        .children(last.map(|m| when_short(m.when, k)));
    let whole = col().key(format!("inbox-box-{}", r.key)).w_full().min_w(0.0).radius(k.radius.md).fill(c.layer_01).border(1.0, c.border_weak).child(head);
    if !open {
        return whole;
    }
    let mut body = col().w_full().min_w(0.0).pr(12.0).pb(12.0).pl(if mobile { 12.0 } else { 28.0 }).gap(10.0);
    for m in &r.msgs {
        let mut top = row().w_full().min_w(0.0).gap(7.0).center_y().child(text(short_ship(m.who)).help(m.who.to_owned()).font(k.ty.small_medium).color(c.text_base).truncate().min_w(0.0)).child(when_short(m.when, k));
        if m.new {
            top = top.child(text("new").font(k.ty.text_xsmall_medium).color(c.text_accent));
        }
        let mut one = col().w_full().min_w(0.0).gap(2.0);
        if let (Some(id), Some(page)) = (m.id, r.page) {
            one = one.key(format!("inbox-msg-{id}"));
            let (page, id) = (page.to_owned(), id.to_owned());
            let del = format!("comment-del-{id}");
            top = top.child(el().grow(1.0)).child(
                IconButton::new(&head::X)
                    .control_size(size)
                    .variant(IconButtonVariant::GhostMuted)
                    .label(format!("Remove the comment by {}", m.who))
                    .help("Remove this comment")
                    .disabled(busy)
                    .on_press(move |s: &mut App| {
                        if s.conn.is_some() {
                            s.prompt = Some(Prompt::CommentRemove(page.clone(), id.clone()));
                        }
                    })
                    .build(k)
                    .key(del),
            );
        }
        body = body.child(one.child(top).child(text(m.body.clone().into_owned()).font(k.ty.ui).color(c.text_base).w_full().wrap_anywhere().selectable(true)));
    }
    let here = r.page.filter(|p| page_names(s).iter().any(|n| n == p));
    if here.is_some() {
        let ready = !s.comment.text.trim().is_empty() && !s.comment_sending;
        body = body.child(
            row()
                .w_full()
                .min_w(0.0)
                .gap(6.0)
                .items_end()
                .child(
                    TextArea::new(&s.comment)
                        .label(format!("Reply on {}", shown.title))
                        .placeholder(format!("Reply on {}", shown.title))
                        .spellcheck(!s.prefs.no_spell)
                        .width(None)
                        .rows(1)
                        .auto_grow(1, 8)
                        .on_edit(|s: &mut App| &mut s.comment)
                        .on_key(|s: &mut App, ev, _| {
                            let send = ev.key == Key::Enter && !ev.mods.shift;
                            if send {
                                reply(s);
                            }
                            send
                        })
                        .build(k)
                        .grow(1.0)
                        .min_w(0.0)
                        .key("inbox-reply"),
                )
                .child(Button::new(if s.comment_sending { "Sending" } else { "Send" }).control_size(if mobile { ControlSize::Large } else { ControlSize::Regular }).variant(ButtonVariant::Contrast).disabled(!ready).on_press(reply).build(k).min_h(if mobile { 34.0 } else { 24.0 }).key("inbox-send")),
        );
    }
    let ids: Vec<String> = r.unread.iter().map(|i| (*i).to_owned()).collect();
    let mut acts = row().w_full().gap(6.0).center_y().flex_wrap();
    let button = |label: &'static str| Button::new(label).control_size(size).variant(ButtonVariant::Ghost);
    if let Some(page) = here {
        let (page, ids, first) = (page.to_owned(), ids.clone(), r.msgs.iter().find(|m| m.new).and_then(|m| m.id).map(str::to_owned));
        acts = acts.child(button("Open page").on_press_tx(move |s: &mut App, tx| open_thread(s, &page, ids.clone(), first.clone(), tx)).build(k).key(format!("inbox-go-{}", r.key)));
    } else if let Some((n, does)) = r.about.filter(|_| r.page.is_none()).and_then(|n| {
        let does = match n.opens() {
            Opens::Nothing => return None,
            Opens::Thread(..) => "Open thread",
            Opens::Access => "Answer in Access",
            _ if n.kind == "folder" => "Open folder",
            _ => "Open",
        };
        Some((n.clone(), does))
    }) {
        let ids = ids.clone();
        acts = acts.child(
            button(does)
                .on_press(move |s: &mut App| {
                    open_notice(s, &n);
                    if !s.inbox {
                        mark_behind(s, ids.clone());
                    }
                })
                .build(k)
                .key(format!("inbox-go-{}", r.key)),
        );
    } else if r.page.is_some() {
        acts = acts.child(text("This page is gone.").font(k.ty.small).color(c.text_muted));
    }
    if new > 0 {
        acts = acts.child(
            button("Mark read")
                .disabled(busy)
                .on_press(move |s: &mut App| {
                    settle(s);
                    mark_group(s, ids.clone());
                })
                .build(k)
                .key(format!("inbox-mark-{}", r.key)),
        );
    }
    whole.child(body.child(acts))
}

/// The Inbox: what waits for a yes, then a row for each thread.
pub(super) fn view(s: &App, k: &Kit) -> El {
    let c = &k.c;
    let mobile = is_mobile_width(s.global.viewport_w);
    // one answer at a time: a second press while the first is out would be a second request
    let busy = s.op_req.is_pending();
    let list = rows_of(s);
    let need = s.held.len() + list.iter().filter(|r| !r.unread.is_empty()).count();
    let mut filters = row().key("inbox-filters").gap(4.0);
    for (what, label, key) in [(InboxFilter::All, "All", "inbox-tab-all"), (InboxFilter::New, "New", "inbox-tab-new"), (InboxFilter::Read, "Read", "inbox-tab-read")] {
        let pill = seg_pill(label, s.inbox_filter == what, k).on_press(move |s: &mut App| s.inbox_filter = what).key(key);
        filters = filters.child(if mobile { pill.h(40.0).px(13.0) } else { pill });
    }
    let loading = s.inbox_fast_req.is_pending() || s.notices_req.is_pending() || s.comments_req.is_pending();
    let status = match need {
        0 if loading && list.is_empty() => "Loading".to_owned(),
        0 => "All caught up".to_owned(),
        1 => "1 needs you".to_owned(),
        n => format!("{n} need you"),
    };
    let top = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .flex_wrap()
        .child(filters)
        .child(text(status).key("inbox-need").role("status").font(k.ty.small).color(c.text_muted).grow(1.0))
        .children(s.notices.iter().any(|n| !n.read).then(|| {
            Button::new("Mark all read")
                .control_size(if mobile { ControlSize::Large } else { ControlSize::Small })
                .variant(ButtonVariant::Ghost)
                .disabled(busy)
                .on_press(|s: &mut App| {
                    settle(s);
                    mark_all_read(s);
                })
                .build(k)
                .key("notice-read-all")
        }));
    let mut body = col()
        .w_full()
        .max_w(760.0)
        .min_w(0.0)
        .padding(if mobile { 12.0 } else { 28.0 })
        .gap(8.0)
        .child(el().w_full().pb(4.0).child(top));
    let mut any = false;
    if s.inbox_filter != InboxFilter::Read {
        for m in &s.held {
            any = true;
            body = body.child(held_card(s, m, busy, k));
        }
    }
    let open = open_key(s);
    for r in list.iter().filter(|r| match s.inbox_filter {
        InboxFilter::All => true,
        InboxFilter::New => !r.unread.is_empty(),
        InboxFilter::Read => r.unread.is_empty(),
    }) {
        any = true;
        body = body.child(thread_row(s, r, r.key == open, busy, k));
    }
    if !any {
        let said = match s.inbox_filter {
            _ if loading => "Loading\u{2026}",
            InboxFilter::All => "Nothing here. Comments on your pages, forum replies, shares and asks to edit show here.",
            _ => "Nothing here.",
        };
        body = body.child(text(said).key("inbox-none").font(k.ty.small).color(c.text_muted).wrap_anywhere().py(24.0));
    }
    let shown = s.comments.len() as u64;
    if s.comments_total > shown && s.inbox_filter != InboxFilter::New {
        body = body.child(text(format!("With the newest {shown} of {} comments. A page has the rest beside it.", s.comments_total)).key("inbox-count").font(k.ty.small).color(c.text_muted).wrap());
    }
    col()
        .key("inbox")
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(col().w_full().items_center().child(body))
        .scroll(ScrollSpec { stick_bottom: false })
        .scroll_bar(k)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::sample;

    fn said(id: &str, page: &str, who: &str, when: &str, body: &str) -> Comment {
        Comment { page: page.into(), id: id.into(), author: who.into(), when: when.into(), body: body.into() }
    }

    fn note(id: &str, place: &str, who: &str, when: &str, body: &str, read: bool) -> Notice {
        Notice { id: id.into(), kind: "comment".into(), when: when.into(), who: who.into(), host: "~zod".into(), place: place.into(), body: body.into(), read, ..Notice::default() }
    }

    fn told(r: &Row) -> Vec<(String, bool)> {
        r.msgs.iter().map(|m| (m.body.to_string(), m.new)).collect()
    }

    #[test]
    fn a_page_is_one_row_with_its_thread_in_order() {
        let comments = [
            said("c3", "plan", "~bus", "~2026.12.3..9.0.0", "third"),
            said("c2", "bread", "~bus", "~2026.12.2..9.0.0", "rye?"),
            said("c1", "plan", "~nec", "~2026.12.1..9.0.0", "first"),
        ];
        let notices = [note("n3", "plan", "~bus", "~2026.12.3..9.0.1", "third", false), note("n1", "plan", "~nec", "~2026.12.1..9.0.1", "first", true)];
        let r = rows(&comments, true, &notices);
        assert_eq!(r.iter().map(|r| r.key.as_str()).collect::<Vec<_>>(), ["page:plan", "page:bread"], "the newest first");
        assert_eq!(told(&r[0]), [("first".to_owned(), false), ("third".to_owned(), true)], "a notice is its comment, not a second message");
        assert_eq!((r[0].unread.as_slice(), r[1].unread.len()), (["n3"].as_slice(), 0));
    }

    #[test]
    fn a_notice_finds_its_comment_when_the_ship_cut_it_short_and_when_two_are_alike() {
        let long = "\u{e9}".repeat(200);
        let comments = [said("c1", "plan", "~bus", "~2026.12.1..9.0.0", &long), said("c2", "plan", "~nec", "~2026.12.1..10.0.0", "+1"), said("c3", "plan", "~nec", "~2026.12.2..10.0.0", "+1")];
        let cut = format!("{}\u{fffd}", "\u{e9}".repeat(139));
        let notices = [note("a", "plan", "~nec", "~2026.12.2..10.0.1", "+1", false), note("b", "plan", "~nec", "~2026.12.1..10.0.1", "+1", true), note("c", "plan", "~bus", "~2026.12.1..9.0.1", &cut, false)];
        let r = rows(&comments, true, &notices);
        assert_eq!(r[0].msgs.iter().map(|m| (m.id, m.new)).collect::<Vec<_>>(), [(Some("c1"), true), (Some("c2"), false), (Some("c3"), true)]);
    }

    #[test]
    fn a_notice_with_no_comment_still_shows_while_it_is_new() {
        let notices = [note("a", "plan", "~nec", "~2026.12.2..10.0.0", "gone since", false), note("b", "bread", "~nec", "~2026.12.1..10.0.0", "read and gone", true)];
        assert_eq!(rows(&[], true, &notices).iter().map(|r| r.key.as_str()).collect::<Vec<_>>(), ["page:plan"]);
        assert_eq!(rows(&[], false, &notices).len(), 2, "until every comment is known, one read may only be older than the list goes");
    }

    #[test]
    fn a_folder_a_thread_and_an_ask_are_rows_too() {
        let n = |id: &str, kind: &str, place: &str, post: u64, title: &str| Notice { id: id.into(), kind: kind.into(), when: "~2026.12.2..10.0.0".into(), who: "~nec".into(), host: "~nec".into(), place: place.into(), post, title: title.into(), ..Notice::default() };
        let s = sample("welcome");
        let list = [
            n("a", "folder", "/field-notes", 0, "3 new pages in field-notes from ~nec"),
            n("b", "folder", "/field-notes", 0, "New page in field-notes from ~nec"),
            n("c", "reply", "chat", 3, "Hello"),
            n("d", "reply", "chat", 4, "Other"),
            n("e", "ask", "/x", 0, "welcome"),
        ];
        let r = rows(&[], false, &list);
        assert_eq!(r.iter().map(|r| r.unread.len()).collect::<Vec<_>>(), [2, 1, 1, 1]);
        let name = |i: usize| (named(&s, &r[i]).title, named(&s, &r[i]).folder);
        assert_eq!((name(0), r[0].msgs[0].body.as_ref()), (("Field notes".into(), "~nec\u{2019}s folder".into()), "3 new pages"));
        assert_eq!(name(1), ("Hello".into(), "Forum / chat".into()));
        assert_eq!(name(3).1, "Asks to edit");
    }

    #[test]
    fn a_short_time_says_minutes_then_hours_then_the_day() {
        // Wednesday 23 December 2026, 18:00 UTC
        let now = api::da_secs("~2026.12.23..18.0.0").unwrap();
        let at = |da: &str| short_time(api::da_secs(da).unwrap(), now, 0);
        assert_eq!(at("~2026.12.23..17.59.30"), "now");
        assert_eq!(at("~2026.12.23..17.48.0"), "12m");
        assert_eq!(at("~2026.12.23..9.0.0"), "9h");
        assert_eq!(at("~2026.12.22..23.0.0"), "Yesterday");
        assert_eq!(at("~2026.12.20..9.0.0"), "Sunday");
        assert_eq!(at("~2026.12.16..9.0.0"), "16 December");
        assert_eq!(at("~2025.12.16..9.0.0"), "16 December 2025");
        // a day is a day where the reader is
        assert_eq!(short_time(api::da_secs("~2026.12.23..2.0.0").unwrap(), now, -5 * 3600), "Yesterday");
        assert_eq!(at("~2026.12.23..18.5.0"), "now", "a clock that runs ahead");
    }

    #[test]
    fn a_comet_goes_by_two_words() {
        assert_eq!(short_ship("~doznec-salfun-naptul-habrys--todlux-mosmep-linsub-binzod"), "~doznec\u{2026}binzod");
        assert_eq!(short_ship("~sampel-palnet"), "~sampel-palnet");
    }

    /// Two pages with news, the newest first, and nothing held.
    fn two() -> App {
        let mut s = sample("welcome");
        s.held.clear();
        s.comments = vec![said("c1", "welcome", "~bus", "~2026.12.3..9.0.0", "one"), said("c2", "notes/today", "~bus", "~2026.12.2..9.0.0", "two")];
        (s.comments_total, s.comments_known) = (2, true);
        s.notices = vec![note("n1", "welcome", "~bus", "~2026.12.3..9.0.0", "one", false), note("n2", "notes/today", "~bus", "~2026.12.2..9.0.0", "two", false)];
        s.waiting = Waiting { held: 0, unread: 2 };
        go_inbox(&mut s);
        s
    }

    #[test]
    fn one_row_is_open_and_what_was_typed_stays_with_its_page() {
        let mut s = two();
        assert_eq!(open_key(&s), "page:welcome", "the first with something new opens by itself");
        sync_draft(&mut s);
        s.comment = TextEdit::new("for welcome");
        turn(&mut s, "page:notes/today");
        assert_eq!((s.comment.text.as_str(), s.comment_for.as_str()), ("", "notes/today"));
        // news on another page does not move what is open, and nor does the last mark going
        s.notices.insert(0, note("n3", "welcome", "~nec", "~2026.12.4..9.0.0", "three", false));
        mark_group(&mut s, vec!["n2".into()]);
        settle(&mut s);
        assert_eq!(open_key(&s), "page:notes/today");
        turn(&mut s, "page:notes/today");
        settle(&mut s);
        assert_eq!((open_key(&s).as_str(), answers(&s).as_str()), ("", ""), "all shut stays shut");
        turn(&mut s, "page:welcome");
        assert_eq!(s.comment.text, "for welcome");
        // and the page itself has the same words begun beside it
        open_page(&mut s, "welcome");
        sync_draft(&mut s);
        assert_eq!(s.comment.text, "for welcome");
    }

    #[test]
    fn a_reply_that_fails_keeps_the_words_and_leaves_the_thread_new() {
        let mut s = two();
        sync_draft(&mut s);
        s.comment = TextEdit::new("yes, bring it");
        s.conn = Some(api::Conn { url: "http://127.0.0.1:9".into(), cookie: "urbauth-~zod=abc".into() });
        reply(&mut s);
        assert!(s.comment_sending);
        reply(&mut s);
        let r = loop {
            if let Some(r) = s.comment_req.take() {
                break r;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        commented(&mut s, r);
        assert_eq!((s.comment.text.as_str(), s.comment_sending), ("yes, bring it", false));
        assert_eq!((s.waiting.unread, s.notices.iter().filter(|n| !n.read).count()), (2, 2), "{}", s.note);
        assert!(s.note.starts_with("not done"), "{}", s.note);
    }

    #[test]
    fn letting_a_comment_in_puts_it_in_its_thread_and_turning_one_away_does_not() {
        let mut s = two();
        let m = said("h1", "notes/today", "~nec", "~2026.12.1..9.0.0", "let me in");
        s.held = vec![m.clone()];
        s.waiting.held = 1;
        answer(&mut s, &m, true);
        assert_eq!((s.held.len(), s.waiting.held, open_key(&s).as_str()), (0, 0, "page:notes/today"));
        assert_eq!(rows_of(&s)[1].msgs.len(), 2);
        s.held = vec![said("h2", "welcome", "~nec", "~2026.12.1..9.0.0", "no")];
        let m = s.held[0].clone();
        answer(&mut s, &m, false);
        assert_eq!((s.held.len(), s.comments.len(), open_key(&s).as_str()), (0, 3, "page:notes/today"));
    }

    fn keys(rt: &rune::Runtime<App>) -> Vec<String> {
        rt.elements().iter().filter_map(|e| e.key.clone()).collect()
    }

    #[test]
    fn the_filters_show_what_is_new_and_what_is_read() {
        let show = |f: InboxFilter| {
            let mut s = two();
            s.notices[1].read = true;
            s.held = vec![said("h1", "welcome", "~nec", "~2026.12.1..9.0.0", "held")];
            s.inbox_filter = f;
            let mut rt = rune::Runtime::new(s, crate::view, (1200.0, 844.0), rune::Env::new(true, 1.0));
            rt.frame(0.0);
            let k = keys(&rt);
            ["held-h1", "inbox-row-page:welcome", "inbox-row-page:notes/today"].map(|w| k.iter().any(|x| x == w))
        };
        assert_eq!(show(InboxFilter::All), [true, true, true]);
        assert_eq!(show(InboxFilter::New), [true, true, false]);
        assert_eq!(show(InboxFilter::Read), [false, false, true]);
    }

    #[test]
    fn a_row_opens_its_page_at_the_thread_and_marks_it_read() {
        let mut rt = rune::Runtime::new(two(), crate::view, (1200.0, 844.0), rune::Env::new(true, 1.0));
        rt.frame(0.0);
        let r = rt.elements().iter().find(|e| e.key.as_deref() == Some("inbox-go-page:welcome")).unwrap().rect;
        let (x, y) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.1);
        let s = &rt.state;
        assert_eq!((s.inbox, s.open.as_ref().map(|p| p.name.as_str()), pane_now(s)), (false, Some("welcome"), rpane::Tab::Comments));
        assert_eq!((s.waiting.unread, s.notices.iter().filter(|n| !n.read).map(|n| n.id.as_str()).collect::<Vec<_>>()), (1, vec!["n2"]));
    }

    #[test]
    fn enter_sends_and_shift_enter_makes_a_line() {
        let mut s = two();
        sync_draft(&mut s);
        s.comment = TextEdit::new("hello");
        s.comment.focused = true;
        let mut rt = rune::Runtime::new(s, crate::view, (1200.0, 844.0), rune::Env::new(true, 1.0));
        rt.frame(0.0);
        rt.key(KeyEvent { key: Key::Enter, mods: rune::Mods { shift: true, ..Default::default() } });
        rt.frame(0.1);
        assert!(rt.state.comment.text.contains('\n'));
        let note = rt.state.note.clone();
        rt.key(KeyEvent { key: Key::Enter, mods: rune::Mods::default() });
        rt.frame(0.2);
        assert_eq!(rt.state.comment.text.matches('\n').count(), 1);
        assert_ne!(rt.state.note, note);
    }
}

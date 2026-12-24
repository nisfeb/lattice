//! The open page's history: which of its versions is on screen, their
//! texts, and what each changed, marked in the page itself. The version
//! shown is `App::old`. What is here is what is told of it.

use super::*;
use changes::{Diff, Entry};
use std::collections::HashSet;

/// How many entries of a history are counted, and listed, before more are asked for: each is a request or two.
const FIRST: usize = 12;

/// A version's text, and what it is compared by: the Markdown the reader is given, before its links are made.
pub type Text = (Page, String);

#[derive(Default)]
pub struct Past {
    /// The page or memory all of this is of.
    of: (bool, String),
    texts: HashMap<u64, Text>,
    /// The versions that could not be read, not asked for again until the history is.
    failed: HashSet<u64>,
    /// How many lines each version wrote and took away, next to the one it is compared with. No other version is 0.
    counts: HashMap<(u64, u64), (usize, usize)>,
    diff: Option<((u64, u64), Diff)>,
    /// The version is shown as it was, with nothing marked.
    pub plain: bool,
    /// The entries whose saves are listed one by one, by their oldest.
    open: HashSet<u64>,
    /// The save picked by itself, out of the ones it is told with.
    one: Option<u64>,
    /// How many entries past the first are listed.
    more: usize,
    /// The first change is still to be brought into view.
    scroll: bool,
}

/// The newest version there is of the open page.
pub fn newest(s: &App) -> Option<u64> {
    let p = s.open.as_ref()?;
    // a memory in hand has no number of its own: its newest revision is the one showing
    if s.memory { revs(s).iter().map(|r| r.rev).max() } else { Some(p.rev) }
}

fn revs(s: &App) -> &[Rev] {
    match (&s.revs, &s.open) {
        (Some((n, r)), Some(p)) if *n == p.name => r,
        _ => &[],
    }
}

fn told(s: &App) -> Vec<Entry> {
    changes::entries(revs(s), api::utc_offset_secs())
}

/// What `rev` is compared with: the version before it, or before all the saves it is told with. 0 for the page's first, which is compared with nothing. None when the one before it is not kept.
fn base(s: &App, told: &[Entry], rev: u64) -> Option<u64> {
    let e = told.iter().find(|e| e.revs.iter().any(|r| r.rev == rev))?;
    let at = e.revs.iter().position(|r| r.rev == rev)?;
    let own = if at == 0 && s.past.one != Some(rev) { None } else { e.revs.get(at + 1).map(|r| r.rev) };
    own.or(e.base).or(e.made().then_some(0))
}

/// Reads one version, and makes it ready to be compared. `had` is its text, when it is in hand.
pub fn read_rev(c: &Conn, at: (bool, String, String), rev: u64, had: Option<Page>) -> Result<Text, String> {
    let (memory, name, kind) = at;
    let mut p = match had {
        Some(p) => p,
        None if memory => Page { body: c.know_at(&format!("/{name}"), rev)?, name, kind: "md".into(), rev },
        None => c.page_at(&name, rev)?,
    };
    if p.kind.is_empty() {
        p.kind = kind;
    }
    let src = match (memory, p.kind.as_str()) {
        (true, _) => know_body_without_frontmatter(&p.body).to_owned(),
        // its links are made when it is drawn
        (_, "md") => p.body.clone(),
        (_, kind) => scrub_src(kind, &p.body, &|_| false),
    };
    Ok((p, src))
}

fn at(s: &App) -> Option<(bool, String, String)> {
    s.open.as_ref().map(|p| (s.memory, p.name.clone(), p.kind.clone()))
}

/// Whether the history is where it can be seen.
fn seen(s: &App) -> bool {
    s.old.is_some() || (pane_shown(s) && pane_now(s) == rpane::Tab::Page)
}

/// The versions whose texts are wanted, the ones on screen first.
fn wanted(s: &App, told: &[Entry]) -> Vec<u64> {
    let mut out = Vec::new();
    if let Some(o) = &s.old {
        out.extend([Some(o.rev), base(s, told, o.rev)].into_iter().flatten());
    }
    // one that could not be read: the ship is away, or slow, and the rest would each be waited for
    if s.past.failed.is_empty() {
        for e in told.iter().take(FIRST + s.past.more) {
            out.extend([Some(e.rev()), e.base].into_iter().flatten());
            if e.revs.last().is_some_and(|r| s.past.open.contains(&r.rev)) {
                out.extend(e.revs.iter().map(|r| r.rev));
            }
        }
    }
    out.retain(|r| *r > 0 && !s.past.texts.contains_key(r) && !s.past.failed.contains(r));
    out
}

/// Counts and compares what is in hand, and asks for the next text that is wanted. Called whenever any of it changed.
pub fn feed(s: &mut App) {
    let Some(at) = at(s) else { return };
    let of = (at.0, at.1.clone());
    if s.past.of != of {
        s.past_req.cancel();
        s.past = Past { of, ..Past::default() };
    }
    if s.remote.is_some() || !seen(s) {
        return;
    }
    let told = told(s);
    let text = |s: &App, rev: u64| if rev == 0 { Some(String::new()) } else { s.past.texts.get(&rev).map(|t| t.1.clone()) };
    let mut pairs: Vec<(u64, u64)> = Vec::new();
    for e in &told {
        pairs.extend(e.base.map(|b| (e.rev(), b)));
        if s.past.open.contains(&e.revs[e.revs.len() - 1].rev) {
            pairs.extend(e.revs.windows(2).map(|w| (w[0].rev, w[1].rev)));
            pairs.extend(e.base.map(|b| (e.revs[e.revs.len() - 1].rev, b)));
        }
    }
    for (rev, base) in pairs {
        if !s.past.counts.contains_key(&(rev, base))
            && let (Some(new), Some(old)) = (s.past.texts.get(&rev), s.past.texts.get(&base))
        {
            let n = changes::count(&old.1, &new.1);
            s.past.counts.insert((rev, base), n);
        }
    }
    if let Some((rev, base)) = s.old.as_ref().and_then(|o| Some((o.rev, base(s, &told, o.rev)?)))
        && s.past.diff.as_ref().is_none_or(|d| d.0 != (rev, base))
        && let (Some(old), Some(new)) = (text(s, base), text(s, rev))
    {
        let md = |r: u64| s.memory || s.past.texts.get(&r).is_none_or(|t| t.0.kind == "md");
        let drawn = |r: u64, src: &str| if md(r) { reader_src(src, s) } else { md::shallow(src).into_owned() };
        let diff = changes::diff(&drawn(base, &old), &drawn(rev, &new));
        s.past.diff = Some(((rev, base), diff));
    }
    if s.past_req.is_pending() {
        return;
    }
    let (Some(c), Some(&rev)) = (s.conn.clone(), wanted(s, &told).first()) else { return };
    let had = s.open.clone().filter(|p| !s.memory && p.rev == rev);
    s.past_req.request((c, at, rev, had), |(c, at, rev, had)| {
        let name = at.1.clone();
        (name, rev, read_rev(&c, at, rev, had))
    });
}

/// Takes in what was read. Whether anything changed.
pub fn poll(s: &mut App, tx: &mut Tx) -> bool {
    let mut changed = false;
    if let Some((name, rev, r)) = s.past_req.take() {
        changed = true;
        if s.past.of.1 == name {
            match r {
                Ok(t) => {
                    s.past.texts.insert(rev, t);
                }
                Err(_) => {
                    s.past.failed.insert(rev);
                }
            }
        }
        feed(s);
    }
    if s.past.scroll && marked(s).is_some() {
        s.past.scroll = false;
        tx.scroll_into_view("first-change");
        changed = true;
    }
    changed
}

/// The history was read again: what could not be read before may be now.
pub fn again(s: &mut App) {
    s.past.failed.clear();
    feed(s);
}

/// A version arrived that was asked for to be shown.
pub fn came(s: &mut App, t: Text) {
    s.old = Some(t.0.clone());
    s.past.scroll = true;
    s.past.texts.insert(t.0.rev, t);
    feed(s);
}

/// Shows the open page as it was at `rev`, read-only, with what it changed.
pub fn view_rev(s: &mut App, rev: u64) {
    let Some(at) = at(s) else { return };
    if s.conn.is_none() {
        return;
    }
    if s.editing {
        s.note = "Finish editing to see an older version".into();
        return;
    }
    // each look at the history starts with the changes
    s.past.plain &= s.old.is_some();
    s.global.mobile_drawer = None;
    feed(s);
    s.past.failed.clear();
    s.old_req.cancel();
    if let Some(t) = s.past.texts.get(&rev).cloned() {
        return came(s, t);
    }
    let (Some(c), Some(p)) = (s.conn.clone(), &s.open) else { return };
    if newest(s) == Some(rev) {
        // it is in hand. A memory is compared once its text is read as a version
        s.old = Some(Page { rev, ..p.clone() });
        s.past.scroll = true;
        return feed(s);
    }
    s.old_req.request((c, at, rev), |(c, at, rev)| read_rev(&c, at, rev, None));
}

/// A version was pressed in the list: by itself, or as the entry it is told in.
fn pick(s: &mut App, rev: u64, alone: bool) {
    match s.scrub.as_ref().and_then(|sc| sc.film.as_ref()?.frames.iter().position(|f| f.rev == rev)) {
        Some(at) => scrub_to(s, at),
        // a film still being read may yet hold it: the press does nothing until it is read
        None if s.scrub.as_ref().is_some_and(|sc| sc.film.is_none()) => {}
        // a revision the film does not hold, older than it reaches: the scrubber is left for it
        None => {
            s.scrub = None;
            feed(s);
            s.past.one = alone.then_some(rev);
            view_rev(s, rev);
        }
    }
}

/// The version on screen with its changes, when they are known and wanted.
fn marked(s: &App) -> Option<&Diff> {
    let o = s.old.as_ref().filter(|_| !s.past.plain && !s.editing)?;
    let ((rev, with), d) = s.past.diff.as_ref()?;
    (*rev == o.rev && s.past.of == (s.memory, o.name.clone()) && base(s, &told(s), *rev) == Some(*with)).then_some(d)
}

/// The version on screen as a page, with what it changed marked in it. None to have it drawn as it was.
pub fn changes_view(s: &App, k: &Kit) -> Option<El> {
    let (o, d) = (s.old.as_ref()?, marked(s)?);
    let style = page_style_for(k, &s.prefs.read_font);
    let page = rune::memo("changes-md", (&d.src, o.rev, s.pics_gen, s.tlon_groups_rev, &style, rune_kit::math::version("changes-md")), || {
        let pics = s.pics.clone();
        let (new, gone) = (
            rune_kit::Highlight::new().bg(k.c.success.icon.alpha(if k.dark { 0.2 } else { 0.16 })),
            rune_kit::Highlight::new().bg(k.c.danger.icon.alpha(if k.dark { 0.14 } else { 0.1 })).fg(k.c.danger.icon),
        );
        let first = d.added.iter().chain(&d.removed).map(|r| r.start).min();
        let marks: Vec<_> = d.added.iter().map(|r| (r, &new)).chain(d.removed.iter().map(|r| (r, &gone))).map(|(r, h)| (vec![r.clone()], if Some(r.start) == first { h.clone().key("first-change") } else { h.clone() })).collect();
        let md = style_tlon_links(Markdown::new(d.src.clone()).highlights(marks).selectable(true).on_link_tx(follow).images(move |src| pics.get(src).cloned()).style(style.clone()), &s.tlon_groups, k).tasks_read_only();
        rune_kit::math::collect("changes-md", || md.build(k))
    });
    let pad = if is_mobile_width(s.global.viewport_w) { 16.0 } else { 28.0 };
    Some(col().key("changes-page").w_full().h_full().min_h(0.0).items_center().child(col().w_full().max_w(760.0).padding(pad).gap(12.0).child(page)).scroll(ScrollSpec { stick_bottom: false }).scroll_bar(k))
}

/// A version's day, with its time where the day alone would not tell it from the others: `Today, 14:10`, `2 December`.
fn label(told: &[Entry], r: &Rev) -> String {
    let (now, off) = ((api::now_millis() / 1000) as i64, api::utc_offset_secs());
    let day = |r: &Rev| changes::day_and_time(&r.updated, now, off);
    let Some((d, t)) = day(r) else { return r.when() };
    let alone = told.iter().filter(|e| e.revs.iter().any(|x| day(x).is_some_and(|x| x.0 == d))).count() == 1 && told.iter().any(|e| e.rev() == r.rev);
    if alone && d != "Today" && d != "Yesterday" { d } else { format!("{d}, {t}") }
}

/// `+2 −1`: the lines a version wrote and took away. Nothing where it is not known, or none were.
fn counted(n: Option<&(usize, usize)>) -> String {
    let (plus, minus) = n.copied().unwrap_or_default();
    [(plus, '+'), (minus, '\u{2212}')].iter().filter(|(n, _)| *n > 0).map(|(n, sign)| format!("{sign}{n}")).collect::<Vec<_>>().join(" ")
}

/// The same for a screen reader.
fn counted_aloud(n: Option<&(usize, usize)>) -> String {
    n.map_or(String::new(), |(plus, minus)| format!(", {plus} lines added, {minus} removed"))
}

/// The version a list marks: the one a scrubber shows, the one on screen, or the newest.
fn shown(s: &App) -> Option<u64> {
    let scrubbed = s.scrub.as_ref().and_then(|sc| sc.film.as_ref()?.frames.get(sc.at)).map(|f| f.rev);
    scrubbed.or(s.old.as_ref().map(|o| o.rev)).or_else(|| newest(s))
}

/// The Page tab's history: the page's versions, newest first, each with when it was, how many saves it is and how much they changed.
pub fn history_view(s: &App, k: &Kit) -> El {
    let c = &k.c;
    let head = row().w_full().gap(8.0).center_y().child(pane_heading("History".into(), k).grow(1.0)).children(
        can_scrub(s).then(|| Button::new("Scrub through").control_size(ControlSize::Small).variant(ButtonVariant::Ghost).help("Drag through every revision of this page").on_press(start_scrub).build(k).key("scrub")),
    );
    let mut list = col().key("revs").w_full().gap(2.0);
    if s.revs.as_ref().is_none_or(|(n, _)| s.open.as_ref().is_none_or(|p| p.name != *n)) {
        let say = if s.conn.is_some() { "Reading the history" } else if s.anon { "A page read anonymously shows no history." } else { "Sample pages keep no history" };
        list = list.child(text(say).font(k.ty.small).color(c.text_muted).px(8.0).wrap_anywhere());
        return col().key("history").w_full().gap(4.0).child(head).child(list);
    }
    let told = told(s);
    let (shown, now) = (shown(s), newest(s));
    let line = |r: &Rev, key: String, on: bool, did: String, n: Option<&(usize, usize)>, alone: bool| {
        let rev = r.rev;
        let when = label(&told, r);
        let who = changes::who(r);
        let below = row()
            .w_full()
            .gap(6.0)
            .center_y()
            .child(text(did.clone()).font(k.ty.small).color(c.text_muted))
            .children(who.map(|w| text(w.clone()).key(format!("{key}-writer")).font(k.ty.small).color(c.text_muted).truncate().min_w(0.0).help(w)));
        let line = row()
            .key(key)
            .role("button")
            .label(format!("{when}, {did}{}", counted_aloud(n)))
            .grow(1.0)
            .min_w(0.0)
            .px(8.0)
            .py(6.0)
            .gap(8.0)
            .center_y()
            .radius(k.radius.sm)
            .cursor(rune::Cursor::Pointer)
            .help(format!("{} \u{b7} revision {rev}{}", r.when(), if now == Some(rev) { ", the newest" } else { "" }))
            .on_press(move |s: &mut App| pick(s, rev, alone))
            .child(col().grow(1.0).min_w(0.0).gap(1.0).child(text(when).font(k.ty.small_medium).color(c.text_base).truncate()).child(below))
            .child(text(counted(n)).font(k.ty.small).color(c.text_muted));
        if on { line.fill(sel_tint(k)) } else { line.hover(c.hover) }
    };
    for e in told.iter().take(FIRST + s.past.more) {
        let last = e.revs[e.revs.len() - 1].rev;
        let open = s.past.open.contains(&last);
        let here = e.revs.iter().any(|r| Some(r.rev) == shown);
        // the save marked in the list below is not marked twice
        let on = here && !(open && (s.past.one == shown || Some(e.rev()) != shown));
        let n = e.base.and_then(|b| s.past.counts.get(&(e.rev(), b)));
        let mut whole = row().w_full().gap(2.0).center_y().child(line(&e.revs[0], format!("rev-{}", e.rev()), on, e.did(), n, false));
        if e.revs.len() > 1 {
            whole = whole.child(
                IconButton::new(if open { &head::DOWN } else { &head::RIGHT })
                    .control_size(ControlSize::Small)
                    .variant(IconButtonVariant::GhostMuted)
                    .help(if open { "Show them as one".to_owned() } else { format!("Show each of the {} saves", e.revs.len()) })
                    .on_press(move |s: &mut App| {
                        if !s.past.open.remove(&last) {
                            s.past.open.insert(last);
                        }
                        feed(s);
                    })
                    .build(k)
                    .key(format!("saves-{last}")),
            );
        }
        list = list.child(whole);
        if open {
            let mut saves = col().w_full().pl(14.0).gap(2.0);
            for (i, r) in e.revs.iter().enumerate() {
                let before = e.revs.get(i + 1).map(|r| r.rev).or(e.base);
                let n = before.and_then(|b| s.past.counts.get(&(r.rev, b)));
                saves = saves.child(line(r, format!("save-{}", r.rev), here && !on && Some(r.rev) == shown, "Saved".into(), n, true));
            }
            list = list.child(saves);
        }
    }
    let left = told.len().saturating_sub(FIRST + s.past.more);
    if left > 0 {
        list = list.child(row().w_full().px(4.0).pt(4.0).child(older_button(left, k)));
    }
    col().key("history").w_full().gap(4.0).child(head).child(list)
}

fn older_button(left: usize, k: &Kit) -> El {
    Button::new(format!("Show older ({left})"))
        .control_size(ControlSize::Small)
        .variant(ButtonVariant::Ghost)
        .on_press(|s: &mut App| {
            s.past.more += 2 * FIRST;
            feed(s);
        })
        .build(k)
        .key("revs-older")
}

/// Saves the version on screen as the newest, and says so.
fn bring_back(s: &mut App) {
    let when = s.old.as_ref().and_then(|o| revs(s).iter().find(|r| r.rev == o.rev)).map(|r| label(&told(s), r));
    restore(s);
    if let Some(when) = when.filter(|_| s.old.is_none()) {
        s.note = format!("Bringing back the page as of {when}. What was there stays in the history");
    }
}

/// The bar over an old version: which it is, the way to bring it back, its changes or itself, and the way out. On a phone the versions are in it, side by side.
pub fn bar(s: &App, o: &Page, k: &Kit) -> El {
    let c = &k.c;
    let told = told(s);
    let mobile = is_mobile_width(s.global.viewport_w);
    let what = if s.memory { "memory" } else { "page" };
    let here = told.iter().find(|e| e.revs.iter().any(|r| r.rev == o.rev));
    let when = here.and_then(|e| e.revs.iter().find(|r| r.rev == o.rev)).map_or_else(|| format!("Revision {}", o.rev), |r| label(&told, r));
    let with = base(s, &told, o.rev);
    let failed = s.past.failed.contains(&o.rev) || with.is_some_and(|b| s.past.failed.contains(&b));
    let say = if s.past.plain {
        format!("The {what} as it was")
    } else if let Some(d) = marked(s) {
        match (d.added.is_empty(), d.removed.is_empty()) {
            // a memory's tags and dates are in front of its text
            (true, true) if s.memory => "Its text is the same. Its tags may not be".into(),
            (true, true) => "Nothing in its text changed".into(),
            _ if with == Some(0) => format!("The {what} as it was made"),
            // a phone says it with the version, above
            _ if mobile => String::new(),
            _ => here.filter(|e| e.rev() == o.rev && s.past.one != Some(o.rev)).map_or_else(|| "1 save".into(), Entry::did),
        }
    } else if failed {
        "The version before this could not be read, so its changes are not marked".into()
    } else if !told.is_empty() && with.is_none() {
        "The version before this is not kept, so its changes are not marked".into()
    } else {
        "Finding what changed".into()
    };
    let restore = (newest(s) != Some(o.rev)).then(|| {
        Button::new("Restore").control_size(ControlSize::Small).variant(ButtonVariant::Contrast).help(format!("Brings back the {what} as of {when}. What is there now stays in the history")).on_press(bring_back).build(k).key("restore")
    });
    let mut switch = row().role("radiogroup").label("Show").gap(4.0).center_y();
    for (name, key, plain) in [("Changes", "past-changes", false), ("Page", "past-page", true)] {
        switch = switch.child(seg_pill(name, s.past.plain == plain, k).key(key).on_press(move |s: &mut App| {
            s.past.plain = plain;
            s.past.scroll = !plain;
        }));
    }
    let leave = |s: &mut App| {
        s.old_req.cancel();
        s.old = None;
    };
    let said = text(say).key("past-said").font(k.ty.small).color(c.text_muted).wrap_anywhere();
    let bar = col().key("old-banner").w_full().fill(c.layer_01).border_sides([0.0, 0.0, 1.0, 0.0], c.border_weak);
    if !mobile {
        return bar.child(
            row()
                .w_full()
                .px(16.0)
                .py(8.0)
                .gap(8.0)
                .center_y()
                .child(text(when).key("past-when").font(k.ty.ui_medium).color(c.text_base))
                .child(said.grow(1.0).min_w(0.0))
                .children(restore)
                .child(switch)
                .child(IconButton::new(&head::X).control_size(ControlSize::Small).variant(IconButtonVariant::GhostMuted).help(format!("Back to the {what} as it is now")).on_press(leave).build(k).key("leave-old")),
        );
    }
    let top = row()
        .w_full()
        .px(8.0)
        .py(6.0)
        .gap(6.0)
        .center_y()
        .child(IconButton::new(&head::LEFT).variant(IconButtonVariant::GhostMuted).help(format!("Back to the {what} as it is now")).on_press(leave).build(k).key("leave-old"))
        .child(text("History").font(k.ty.ui_medium).color(c.text_base).grow(1.0))
        .children(restore);
    let mut strip = row().gap(4.0).px(8.0).center_y();
    for e in told.iter().take(FIRST + s.past.more) {
        let (rev, on) = (e.rev(), e.revs.iter().any(|r| r.rev == o.rev));
        let (when, did) = (label(&told, &e.revs[0]), e.did());
        let one = col()
            .key(format!("strip-{rev}"))
            .role("button")
            .label(format!("{when}, {did}"))
            .min_h(44.0)
            .px(10.0)
            .py(6.0)
            .gap(1.0)
            .justify_center()
            .radius(k.radius.sm)
            .cursor(rune::Cursor::Pointer)
            .on_press(move |s: &mut App| pick(s, rev, false))
            .child(text(when).font(k.ty.small_medium).color(c.text_base))
            .child(text(did).font(k.ty.small).color(c.text_muted));
        let several = on && e.revs.len() > 1;
        strip = strip.child(if on && !(several && s.past.one.is_some()) { one.fill(sel_tint(k)) } else { one.hover(c.hover) });
        // the saves of the entry on screen follow it, each to be seen by itself
        for r in e.revs.iter().filter(|_| several) {
            let rev = r.rev;
            let when = changes::day_and_time(&r.updated, (api::now_millis() / 1000) as i64, api::utc_offset_secs()).map_or_else(|| r.when(), |(_, t)| t);
            let one = row()
                .key(format!("strip-save-{rev}"))
                .role("button")
                .label(format!("The save at {when}"))
                .min_h(44.0)
                .px(8.0)
                .center_y()
                .radius(k.radius.sm)
                .cursor(rune::Cursor::Pointer)
                .on_press(move |s: &mut App| pick(s, rev, true))
                .child(text(when).font(k.ty.small).color(c.text_muted));
            strip = strip.child(if s.past.one == Some(rev) { one.fill(sel_tint(k)) } else { one.hover(c.hover) });
        }
    }
    let left = told.len().saturating_sub(FIRST + s.past.more);
    if left > 0 {
        strip = strip.child(older_button(left, k));
    }
    bar.child(top)
        .children((!told.is_empty()).then(|| el().key("past-strip").w_full().min_w(0.0).scroll_x().child(strip)))
        .child(row().w_full().px(12.0).py(8.0).gap(10.0).center_y().child(switch).child(said.grow(1.0).min_w(0.0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A page with a history: two saves by the owner close together, over and over, with an agent's between.
    fn paged(n: u64) -> App {
        let mut s = crate::tests::sample("welcome");
        s.conn = Some(Conn { url: "http://127.0.0.1:9".into(), cookie: "urbauth-~zod=abc".into() });
        s.inspector.set_open(true);
        s.pane = Some(rpane::Tab::Page);
        s.open = Some(Page { name: "doc".into(), kind: "md".into(), body: format!("Line {n} here now"), rev: n });
        let rev = |rev: u64| {
            let agent = rev.is_multiple_of(3);
            Rev { rev, updated: format!("~2026.11.{}..12.{}.00", 1 + rev / 3, rev % 3), writer: Some(if agent { "claude" } else { "owner" }.into()), writer_kind: Some(if agent { "agent" } else { "owner" }.into()), op: Some("save".into()) }
        };
        s.revs = Some(("doc".into(), (1..=n).rev().map(rev).collect()));
        feed(&mut s);
        for r in 1..=n {
            let p = Page { name: "doc".into(), kind: "md".into(), body: format!("Line {r} here now"), rev: r };
            s.past.texts.insert(r, (p.clone(), p.body));
        }
        s
    }

    /// Every version of a long history has its row once the older ones are asked for and the groups are open, and pressing one shows it, whether or not its text is in hand.
    #[test]
    fn every_version_can_be_reached() {
        let mut s = paged(100);
        let told = told(&s);
        assert!(told.len() > 2 * FIRST && told.iter().any(|e| e.revs.len() == 2), "a history longer than the list, with groups in it");
        assert_eq!(told.iter().map(|e| e.revs.len()).sum::<usize>(), 100);
        s.past.open = told.iter().map(|e| e.revs[e.revs.len() - 1].rev).collect();
        let draw: fn(&App, &mut Cx<App>) -> El = |s, _| history_view(s, &Kit::neutral(true));
        let drawn = |s: App| {
            let mut rt = rune::Runtime::new(s, draw, (400.0, 9000.0), rune::Env::default());
            rt.frame(0.0);
            rt
        };
        let rt = drawn(s);
        let has = |rt: &rune::Runtime<App>, key: &str| rt.elements().iter().any(|e| e.key.as_deref() == Some(key));
        assert!(has(&rt, "rev-100") && has(&rt, "revs-older") && !has(&rt, "rev-1"));
        let mut s = paged(100);
        s.past.open = told.iter().map(|e| e.revs[e.revs.len() - 1].rev).collect();
        s.past.more = 100;
        let mut rt = drawn(s);
        for r in 1..=100 {
            assert!(has(&rt, &format!("rev-{r}")) || has(&rt, &format!("save-{r}")), "version {r} has no row");
        }
        let s = &mut rt.state;
        pick(s, 7, true);
        assert_eq!(s.old.as_ref().map(|o| o.body.as_str()), Some("Line 7 here now"), "one in hand is shown at once");
        s.past.texts.remove(&8);
        pick(s, 8, false);
        // nothing listens there, so the answer may be back already
        assert!(s.old_req.is_pending() || s.old_req.take().is_some(), "one that is not is asked for");
    }

    /// What a version is compared with, and how its changes are said: the entry it is told in, or the save by itself.
    #[test]
    fn a_version_shows_what_it_changed() {
        let mut s = paged(8);
        // 8 and 7 were saved together, after the agent's 6
        pick(&mut s, 8, false);
        assert_eq!(marked(&s).map(|d| d.src.as_str()), Some("Line ~~6~~ 8 here now"));
        assert_eq!(s.past.counts.get(&(8, 6)), Some(&(1, 1)));
        pick(&mut s, 8, true);
        assert_eq!(marked(&s).map(|d| d.src.as_str()), Some("Line ~~7~~ 8 here now"));
        pick(&mut s, 1, false);
        assert_eq!(marked(&s).map(|d| (d.removed.len(), d.added.len())), Some((0, 1)), "all of the first is new");
        // while the page is being written none is put over it
        (s.old, s.editing) = (None, true);
        pick(&mut s, 6, false);
        assert!(s.old.is_none() && !s.old_req.is_pending());
        s.editing = false;
        // left as it was, the next look starts with the changes, and one to the next version does not
        s.past.plain = true;
        pick(&mut s, 6, false);
        assert!(marked(&s).is_some());
        s.past.plain = true;
        pick(&mut s, 1, false);
        // as it was, with nothing marked
        assert!(marked(&s).is_none());
        s.past.plain = false;
        // another page's history is not this one's
        s.open = Some(Page { name: "other".into(), kind: "md".into(), body: String::new(), rev: 1 });
        s.old = None;
        feed(&mut s);
        assert!(s.past.texts.is_empty() && s.past.diff.is_none());
        // the newest is not offered to be brought back, and an older one is
        for (rev, offered) in [(8, false), (6, true)] {
            let mut s = paged(8);
            pick(&mut s, rev, false);
            let mut rt = rune::Runtime::new(s, view, (1280.0, 800.0), rune::Env::new(true, 1.0));
            rt.frame(0.0);
            let keys: Vec<String> = rt.elements().iter().filter_map(|e| e.key.clone()).collect();
            assert!(keys.iter().any(|k| k == "old-banner") && keys.iter().any(|k| k == "changes-page"));
            assert_eq!(keys.iter().any(|k| k == "restore"), offered, "version {rev}");
        }
    }
}

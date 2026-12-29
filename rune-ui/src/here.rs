//! Who else has a shared page open, and where in it. The ship keeps a
//! table for each page and streams it (`/presence-stream`). This is the
//! client's side of it: the table as it is read, the others in it, and
//! a name for the place a window is in that two windows agree on while
//! their texts differ by what one of them has typed.

use serde::Deserialize;

/// One window on the page.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Row {
    /// The ship and the window, as `~ship/window`.
    #[serde(default)]
    pub who: String,
    #[serde(default)]
    pub ship: String,
    /// Where it is, as `place` names it. Empty for a reader.
    #[serde(default)]
    pub block: String,
    /// `read` or `edit`.
    #[serde(default)]
    pub mode: String,
}

/// A page's table as the ship sends it.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Table {
    #[serde(default)]
    pub page: String,
    /// A number that goes up with each table while the ship's presence runs. One stream is read in order, so it is not needed to tell a late table: it tells whether anything changed.
    #[serde(default)]
    pub seq: u64,
    #[serde(default)]
    pub here: Vec<Row>,
}

impl Row {
    pub fn editing(&self) -> bool {
        self.mode == "edit"
    }
}

/// The most windows of a table that are kept. The ship holds 256 streams over all its pages.
const ROWS_MOST: usize = 256;

/// A name or a place as it may be shown and compared: nothing that is
/// not printed, and no longer than the ship lets one be.
fn clean(s: &mut String, most: usize) {
    if s.len() > most || s.chars().any(char::is_control) {
        s.retain(|c| !c.is_control());
        let mut end = most.min(s.len());
        while !s.is_char_boundary(end) {
            end -= 1;
        }
        s.truncate(end);
    }
}

/// A place as the ship sent it, or no place when it is not one this
/// client could have named: too long, or with something unprinted other
/// than the mark `place` puts between a heading and a count. It is
/// compared whole, so it is never cut.
fn clean_place(s: &mut String) {
    if s.len() > 128 || s.chars().any(|c| c.is_control() && c != '\u{1f}') {
        s.clear();
    }
}

/// A table from what a stream's `here` event carries, cut to what a
/// ship of this version could have sent: the words are shown, and each
/// row is worked on, so a ship is not taken at its word on their size.
pub fn table(data: &str) -> Option<Table> {
    let mut t: Table = serde_json::from_str(data).ok()?;
    t.here.truncate(ROWS_MOST);
    for r in &mut t.here {
        // a comet's name, a stroke and 64 bytes of window
        clean(&mut r.who, 160);
        clean(&mut r.ship, 64);
        clean_place(&mut r.block);
    }
    Some(t)
}

/// The windows on the page other than this one, those editing first.
pub fn others(t: &Table, me: &str) -> Vec<Row> {
    let mut out: Vec<Row> = t.here.iter().filter(|r| r.who != me).cloned().collect();
    out.sort_by(|a, b| b.editing().cmp(&a.editing()).then(a.who.cmp(&b.who)));
    out
}

/// What is said of another window: its ship, or that it is another
/// window of this ship's, and whether it is editing.
pub fn said(r: &Row, our: &str) -> String {
    let who = if r.ship == our { "another window".to_owned() } else { r.ship.clone() };
    if r.editing() { format!("{who} \u{b7} editing") } else { who }
}

/// An id for this run of the app, to tell its window from another of the
/// same ship's: sixteen hex figures. On native targets this hashes the clock
/// and process id; on `wasm32` (where `std::process::id()` panics) it draws
/// a per-tab random id persisted in `sessionStorage`.
pub fn client_id() -> String {
    #[cfg(target_arch = "wasm32")]
    {
        const KEY: &str = "lattice-rune.client-id";
        let storage = web_sys::window().and_then(|w| w.session_storage().ok().flatten());
        if let Some(id) = storage.as_ref().and_then(|st| st.get_item(KEY).ok().flatten())
            && id.len() == 16
            && id.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return id;
        }
        let id = crate::api::random_hex(8).unwrap_or_else(|_| {
            let t = crate::api::since_epoch().map_or(0, |d| d.as_nanos());
            let mut h: u64 = 0xcbf2_9ce4_8422_2325;
            for b in t.to_le_bytes() {
                h = (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
            }
            format!("{h:016x}")
        });
        if let Some(st) = storage {
            let _ = st.set_item(KEY, &id);
        }
        id
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let t = crate::api::since_epoch().map_or(0, |d| d.as_nanos());
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in t.to_le_bytes().into_iter().chain(std::process::id().to_le_bytes()) {
            h = (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
        }
        format!("{h:016x}")
    }
}

/// The blocks of a page's text: Markdown's own top blocks, and for any
/// other kind each run of lines between blank lines.
pub fn blocks(kind: &str, text: &str) -> Vec<std::ops::Range<usize>> {
    if kind == "md" {
        return crate::scrub::blocks(text);
    }
    let (mut out, mut from, mut at) = (Vec::new(), None, 0);
    for line in text.split_inclusive('\n') {
        match (line.trim().is_empty(), from) {
            (true, Some(f)) => {
                out.push(f..at);
                from = None;
            }
            (false, None) => from = Some(at),
            _ => {}
        }
        at += line.len();
    }
    if let Some(f) = from {
        out.push(f..at);
    }
    out
}

/// A heading's words, as a place is named by them: no marks, lower case, 60 characters and 100 bytes at most.
fn heading(block: &str) -> Option<String> {
    let line = block.lines().next()?.trim_start();
    let marks = line.bytes().take_while(|b| *b == b'#').count();
    if !(1..=6).contains(&marks) || !line[marks..].starts_with([' ', '\t']) {
        return None;
    }
    // the ship keeps 128 bytes of a place: a heading is cut to 100, at a whole character
    let mut out = String::new();
    for ch in line[marks..].trim().trim_end_matches('#').trim().to_lowercase().chars().take(60) {
        if out.len() + ch.len_utf8() > 100 {
            break;
        }
        out.push(ch);
    }
    Some(out)
}

/// The place of each block: the heading it is under, and which block it
/// is after that heading, the heading itself being the first.
// ponytail: a place is its heading's words and a count. Two headings with the same words share their places, and the first is the one found. The heading's own turn in the page added to the name is the fix
pub fn places(kind: &str, text: &str) -> Vec<(String, std::ops::Range<usize>)> {
    let (mut under, mut n) = (String::new(), 0usize);
    blocks(kind, text)
        .into_iter()
        .map(|r| {
            match heading(&text[r.clone()]).filter(|_| kind == "md") {
                Some(h) => (under, n) = (h, 0),
                None => n += 1,
            }
            (format!("{under}\u{1f}{n}"), r)
        })
        .collect()
}

/// The place the caret is in: the block it is in or just after. Named by
/// the heading above and the block's turn under it, so text typed in one
/// block, or a section added elsewhere, leaves every other place its
/// name. Empty when the page has no text.
pub fn place(kind: &str, text: &str, caret: usize) -> String {
    place_in(&places(kind, text), caret)
}

/// `place`, among places already worked out.
pub fn place_in(all: &[(String, std::ops::Range<usize>)], caret: usize) -> String {
    all.iter().rev().find(|(_, r)| r.start <= caret).or(all.first()).map(|(p, _)| p.clone()).unwrap_or_default()
}

/// Where a place lies in this text, when it has such a place.
#[cfg(test)]
pub fn place_range(kind: &str, text: &str, place: &str) -> Option<std::ops::Range<usize>> {
    range_in(&places(kind, text), text, place)
}

/// `place_range`, among places already worked out for `text`.
pub fn range_in(all: &[(String, std::ops::Range<usize>)], text: &str, place: &str) -> Option<std::ops::Range<usize>> {
    if place.is_empty() {
        return None;
    }
    all.iter().find(|(p, _)| p == place).map(|(_, r)| r.start..r.start + text[r.clone()].trim_end().len())
}

/// A line without the marks a list, a heading or a quote starts with, for
/// finding it again in the same page written another way.
fn bare(line: &str) -> &str {
    let l = line.trim().trim_start_matches(['#', '>', ' ']);
    let l = l.strip_prefix(['-', '*', '+', '\u{2022}']).map_or(l, str::trim_start);
    let digits = l.bytes().take_while(u8::is_ascii_digit).count();
    let l = if digits > 0 { l[digits..].strip_prefix(['.', ')']).map_or(l, str::trim_start) } else { l };
    l.strip_prefix("[ ]").or(l.strip_prefix("[x]")).map_or(l, str::trim_start)
}

/// Where the line at `at` in one text is in another text of the same
/// page: the start of the line there that reads the same, the nearest
/// to where it would be were the two alike. The editor shows a page as
/// rich text or as its source, and a place is named in the source.
// ponytail: a line is found again by its text. A line that repeats lands on the nearest copy, and one not found on a guess by its share of the way through. A map kept as the rich text is made into source is the fix
pub fn across(from: &str, at: usize, to: &str) -> usize {
    // at a whole character, at or before the place asked for
    let at = (0..=at.min(from.len())).rev().find(|i| from.is_char_boundary(*i)).unwrap_or(0);
    let start = from[..at].rfind('\n').map_or(0, |i| i + 1);
    let key = bare(from[start..].lines().next().unwrap_or(""));
    let guess = (at as f64 / from.len().max(1) as f64 * to.len() as f64) as usize;
    let mut best: Option<usize> = None;
    let mut pos: usize = 0;
    for line in to.split_inclusive('\n') {
        if !key.is_empty() && bare(line) == key && best.is_none_or(|b| pos.abs_diff(guess) < b.abs_diff(guess)) {
            best = Some(pos);
        }
        pos += line.len();
    }
    best.unwrap_or_else(|| {
        // no such line: the start of the line at the same share of the way through
        let g = (0..=guess.min(to.len())).rev().find(|i| to.is_char_boundary(*i)).unwrap_or(0);
        to[..g].rfind('\n').map_or(0, |i| i + 1)
    })
}

/// A range of whole lines in one text, as the lines that read the same in another.
pub fn across_range(from: &str, r: std::ops::Range<usize>, to: &str) -> std::ops::Range<usize> {
    let start = across(from, r.start, to);
    // the start of the range's last character, so the line it is on is found without cutting a character
    let tail = from.get(r.start..r.end.min(from.len())).and_then(|s| s.char_indices().next_back()).map_or(r.start, |(i, _)| r.start + i);
    let last = across(from, tail, to);
    let end = last + to[last..].lines().next().map_or(0, str::len);
    start..end.max(start)
}

/// A place as people read it: the heading it is under, when it has one.
pub fn place_said(place: &str) -> String {
    match place.split('\u{1f}').next().filter(|h| !h.is_empty()) {
        Some(h) => format!("under \u{201c}{h}\u{201d}"),
        None => "at the top".to_owned(),
    }
}

/// Seconds without a heartbeat before another window's local edit lock is considered stale.
#[cfg(not(target_arch = "wasm32"))]
pub const LOCK_STALE_SECS: u64 = 15;

/// Whether a lock stamped `ts` is a live window's at `now`. A stamp from the future counts as live,
/// so a clock stepped back never lets a second window take a live lock; the callers pull such a
/// stamp back to `now`, so a dead holder frees within the stale window.
#[cfg(not(target_arch = "wasm32"))]
fn lock_live(ts: u64, now: u64) -> bool {
    now.saturating_sub(ts) <= LOCK_STALE_SECS
}

/// On-disk record for a same-device multi-window edit lock (matching `36-editlock.js`).
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Debug, Default, serde::Deserialize, serde::Serialize, PartialEq, Eq)]
pub struct LockFile {
    pub holder: String,
    #[serde(default)]
    pub ts: u64,
    #[serde(default)]
    pub give_to: String,
}

/// Result of attempting to acquire or heartbeat a local edit lock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LockStatus {
    /// This window holds the lock.
    Held,
    /// This window holds the lock, and another window requested handover.
    GiveRequested(String),
    /// Another live window on this device holds the lock.
    Busy { holder: String, requested: bool },
}

/// Default directory for same-device edit locks (inside the app config dir).
#[cfg(not(target_arch = "wasm32"))]
pub fn lock_dir() -> Option<std::path::PathBuf> {
    crate::api::config_dir().map(|d| d.join("edit-locks"))
}

/// Deterministic filename for a `(ship_url, ship, page)` edit lock.
#[cfg(not(target_arch = "wasm32"))]
pub fn lock_key(url: &str, ship: &str, page: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for part in [url, "\0", ship, "\0", page] {
        for b in part.bytes() {
            h = (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
        }
    }
    format!("{h:016x}.json")
}

#[cfg(not(target_arch = "wasm32"))]
fn lock_path(dir: &std::path::Path, key: &str) -> std::path::PathBuf {
    dir.join(key)
}

#[cfg(not(target_arch = "wasm32"))]
fn read_lock(path: &std::path::Path) -> Option<LockFile> {
    let raw = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

#[cfg(not(target_arch = "wasm32"))]
fn write_lock(dir: &std::path::Path, key: &str, rec: &LockFile) -> bool {
    let _ = std::fs::create_dir_all(dir);
    let path = lock_path(dir, key);
    let tmp = dir.join(format!("{key}.{}.tmp", rec.holder));
    let Ok(body) = serde_json::to_string(rec) else { return false };
    if std::fs::write(&tmp, body).is_err() {
        return false;
    }
    std::fs::rename(&tmp, &path).is_ok()
}

/// Acquires or refreshes the local edit lock for `key` on behalf of window `me`.
#[cfg(not(target_arch = "wasm32"))]
pub fn lock_poll(dir: &std::path::Path, key: &str, me: &str, now: u64) -> LockStatus {
    let path = lock_path(dir, key);
    match read_lock(&path) {
        Some(cur) if cur.holder == me => {
            if !cur.give_to.is_empty() && cur.give_to != me {
                // Keep the holder's heartbeat fresh while a handover request is pending
                // so the requester does not treat the lock as abandoned while we flush a save.
                let _ = write_lock(dir, key, &LockFile { holder: me.to_owned(), ts: now, give_to: cur.give_to.clone() });
                return LockStatus::GiveRequested(cur.give_to);
            }
            let _ = write_lock(dir, key, &LockFile { holder: me.to_owned(), ts: now, give_to: String::new() });
            LockStatus::Held
        }
        Some(mut cur) if lock_live(cur.ts, now) => {
            if cur.ts > now {
                cur.ts = now;
                let _ = write_lock(dir, key, &cur);
            }
            LockStatus::Busy { holder: cur.holder, requested: cur.give_to == me }
        }
        _ => {
            let _ = write_lock(dir, key, &LockFile { holder: me.to_owned(), ts: now, give_to: String::new() });
            LockStatus::Held
        }
    }
}

/// Asks the current holder of `key` to save and release the edit lock to window `me`.
#[cfg(not(target_arch = "wasm32"))]
pub fn lock_ask_takeover(dir: &std::path::Path, key: &str, me: &str, now: u64) -> LockStatus {
    let path = lock_path(dir, key);
    match read_lock(&path) {
        Some(mut cur) if cur.holder != me && lock_live(cur.ts, now) => {
            cur.give_to = me.to_owned();
            cur.ts = cur.ts.min(now);
            let _ = write_lock(dir, key, &cur);
            LockStatus::Busy { holder: cur.holder, requested: true }
        }
        _ => {
            let _ = write_lock(dir, key, &LockFile { holder: me.to_owned(), ts: now, give_to: String::new() });
            LockStatus::Held
        }
    }
}

/// Releases the local edit lock for `key` if held by window `me`.
#[cfg(not(target_arch = "wasm32"))]
pub fn lock_release(dir: &std::path::Path, key: &str, me: &str) {
    let path = lock_path(dir, key);
    if let Some(cur) = read_lock(&path)
        && cur.holder == me {
            let _ = std::fs::remove_file(&path);
        }
}

/// Hands the local edit lock over to `to` (called by the holder after saving).
#[cfg(not(target_arch = "wasm32"))]
pub fn lock_handover(dir: &std::path::Path, key: &str, me: &str, to: &str, now: u64) {
    let path = lock_path(dir, key);
    if let Some(cur) = read_lock(&path)
        && cur.holder == me {
            let _ = write_lock(dir, key, &LockFile { holder: to.to_owned(), ts: now, give_to: String::new() });
        }
}

/// Refuses a pending handover request, clearing the one-shot `give_to` flag and refreshing
/// the holder's heartbeat timestamp so the requester does not treat the lock as abandoned.
#[cfg(not(target_arch = "wasm32"))]
pub fn lock_refuse_handover(dir: &std::path::Path, key: &str, me: &str, now: u64) {
    let path = lock_path(dir, key);
    if let Some(cur) = read_lock(&path)
        && cur.holder == me {
            let _ = write_lock(dir, key, &LockFile { holder: me.to_owned(), ts: now, give_to: String::new() });
        }
}

/// The same lock in a browser: `navigator.locks` keeps it and a `BroadcastChannel` asks for it, under the
/// names the classic client uses (`36-editlock.js`), so a tab of each hears the other. The browser keys both
/// to the origin and frees a closed tab's lock, so the folder, the window's id and the time are not used.
#[cfg(target_arch = "wasm32")]
mod web_lock {
    use super::LockStatus;
    use crate::api::web::edit_lock as ask;
    use std::path::{Path, PathBuf};

    pub fn lock_dir() -> Option<PathBuf> {
        Some(PathBuf::new())
    }

    pub fn lock_key(_url: &str, _ship: &str, page: &str) -> String {
        page.to_owned()
    }

    pub fn lock_poll(_dir: &Path, key: &str, _me: &str, _now: u64) -> LockStatus {
        super::web_status(&ask("poll", key))
    }

    pub fn lock_ask_takeover(_dir: &Path, key: &str, _me: &str, _now: u64) -> LockStatus {
        super::web_status(&ask("ask", key))
    }

    pub fn lock_release(_dir: &Path, key: &str, _me: &str) {
        ask("drop", key);
    }

    pub fn lock_handover(_dir: &Path, key: &str, _me: &str, _to: &str, _now: u64) {
        ask("drop", key);
    }

    pub fn lock_refuse_handover(_dir: &Path, key: &str, _me: &str, _now: u64) {
        ask("refuse", key);
    }
}
#[cfg(target_arch = "wasm32")]
pub use web_lock::*;

/// What the browser's lock answered. While it has not answered yet the page stays editable, as in the
/// classic client, so anything but a known other holder is `Held`.
#[cfg(any(target_arch = "wasm32", test))]
fn web_status(said: &str) -> LockStatus {
    match said {
        "busy" | "asked" => LockStatus::Busy { holder: "another tab".into(), requested: said == "asked" },
        "give" => LockStatus::GiveRequested("another tab".into()),
        _ => LockStatus::Held,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "# The shed\n\nA plan.\n\n## Site\n\nBehind the tree.\n\nOn the slab.\n\n## Cost\n\n- Timber\n";

    #[test]
    fn a_browser_lock_is_read_only_once_another_tab_is_known_to_hold_it() {
        assert_eq!(web_status("held"), LockStatus::Held);
        assert_eq!(web_status("wait"), LockStatus::Held, "not answered yet: still editable");
        assert!(matches!(web_status("busy"), LockStatus::Busy { requested: false, .. }));
        assert!(matches!(web_status("asked"), LockStatus::Busy { requested: true, .. }));
        assert!(matches!(web_status("give"), LockStatus::GiveRequested(_)));
    }

    #[test]
    fn a_table_is_cut_to_what_a_ship_could_send() {
        let rows: Vec<String> = (0..400).map(|i| format!(r#"{{"who":"~zod/{i}","ship":"~zod","block":"","mode":"read"}}"#)).collect();
        let t = table(&format!(r#"{{"page":"a","seq":1,"here":[{}]}}"#, rows.join(","))).unwrap();
        assert_eq!(t.here.len(), ROWS_MOST);
        let long = "x".repeat(500);
        let t = table(&format!(r#"{{"page":"a","here":[{{"who":"~zod/1","ship":"~z\u0007od\n{long}","block":"{long}","mode":"edit"}}]}}"#)).unwrap();
        assert_eq!(t.here[0].ship.len(), 64);
        assert!(t.here[0].ship.starts_with("~zodx"));
        assert_eq!(t.here[0].block, "");
        // a place comes back as it was named, mark and all
        let named = place("md", "# Site\n\none\n\ntwo\n", 12);
        assert!(named.contains('\u{1f}'));
        let t = table(&serde_json::json!({"page": "a", "here": [{"who": "~zod/1", "ship": "~zod", "block": named, "mode": "edit"}]}).to_string()).unwrap();
        assert_eq!(t.here[0].block, named);
    }

    #[test]
    fn a_place_is_the_heading_above_and_the_blocks_turn_under_it() {
        let at = |needle: &str| PAGE.find(needle).unwrap() + 2;
        assert_eq!(place("md", PAGE, at("A plan")), "the shed\u{1f}1");
        assert_eq!(place("md", PAGE, at("## Site")), "site\u{1f}0");
        assert_eq!(place("md", PAGE, at("On the slab")), "site\u{1f}2");
        assert_eq!(place("md", PAGE, PAGE.len()), "cost\u{1f}1");
        assert_eq!(place("md", "", 0), "");
        // the blank line after a block is that block's
        assert_eq!(place("md", PAGE, PAGE.find("\n\n## Cost").unwrap() + 1), "site\u{1f}2");
        assert_eq!((place_said("site\u{1f}2"), place_said("\u{1f}1")), ("under \u{201c}site\u{201d}".to_owned(), "at the top".to_owned()));
    }

    #[test]
    fn a_place_keeps_its_name_while_another_window_types_elsewhere() {
        let theirs = PAGE.replace("A plan.", "A plan, with more words typed into it.").replace("## Cost", "## Paint\n\nGreen.\n\n## Cost");
        let mine = place("md", PAGE, PAGE.find("On the slab").unwrap());
        let r = place_range("md", &theirs, &mine).unwrap();
        assert_eq!(&theirs[r], "On the slab.");
        assert_eq!(place_range("md", &theirs, "gone\u{1f}3"), None);
        assert_eq!(place_range("md", &theirs, ""), None);
    }

    #[test]
    fn a_line_is_found_again_in_the_page_written_another_way() {
        // the rich editor's text: no blank lines between blocks, a bullet for a list's dash
        let rich = "# The shed\nA plan.\n## Site\nBehind the tree.\nOn the slab.\n## Cost\n\u{2022} Timber\n";
        let at = |s: &str, needle: &str| s.find(needle).unwrap();
        assert_eq!(across(rich, at(rich, "On the slab") + 4, PAGE), at(PAGE, "On the slab"));
        assert_eq!(across(rich, at(rich, "Timber") + 2, PAGE), at(PAGE, "- Timber"));
        assert_eq!(across(PAGE, at(PAGE, "## Site") + 3, rich), at(rich, "## Site"));
        // a place named in the source is the same place for a caret in the rich text
        assert_eq!(place("md", PAGE, across(rich, at(rich, "On the slab") + 4, PAGE)), "site\u{1f}2");
        // and a block's range in the source is whole lines of the rich text
        let r = place_range("md", PAGE, "site\u{1f}2").unwrap();
        assert_eq!(&rich[across_range(PAGE, r, rich)], "On the slab.");
        // a block that ends in a character of more than one byte, and a place asked for inside one
        let (src, shown) = ("caf\u{e9}\n\nnext\n", "caf\u{e9}\nnext\n");
        assert_eq!(&shown[across_range(src, 0..5, shown)], "caf\u{e9}");
        assert_eq!(across(src, 4, shown), 0);
        // a line that is not there lands on a line's start, never mid-character
        assert_eq!(across("zzz", 1, "caf\u{e9}\nb"), 0);
        assert_eq!(across("", 0, ""), 0);
    }

    #[test]
    fn source_is_placed_by_its_runs_of_lines() {
        let src = "a = 1\nb = 2\n\n# not a heading here\nc = 3\n";
        assert_eq!(place("js", src, src.find("c = 3").unwrap()), "\u{1f}2");
        assert_eq!(&src[place_range("js", src, "\u{1f}1").unwrap()], "a = 1\nb = 2");
    }

    #[test]
    fn the_table_is_read_and_this_window_left_out() {
        let t = table(r#"{"here":[{"who":"~zod/a","mode":"read","ship":"~zod","block":""},{"who":"~nec/x","mode":"edit","ship":"~nec","block":"site\u001f2"},{"who":"~zod/b","mode":"read","ship":"~zod","block":""}],"seq":7,"page":"notes/plan"}"#).unwrap();
        assert_eq!((t.seq, t.page.as_str(), t.here.len()), (7, "notes/plan", 3));
        let o = others(&t, "~zod/a");
        assert_eq!(o.iter().map(|r| r.who.as_str()).collect::<Vec<_>>(), ["~nec/x", "~zod/b"], "the one editing first");
        assert_eq!([said(&o[0], "~zod"), said(&o[1], "~zod")], ["~nec \u{b7} editing", "another window"]);
        assert_eq!(table("not json"), None);
        assert_ne!(client_id(), "");
    }

    #[test]
    fn phase3d_same_device_edit_lock_lifecycle() {
        let dir = std::env::temp_dir().join(format!("lattice-lock-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let key = lock_key("http://localhost:8080", "~zod", "notes/plan");

        // Window A acquires lock.
        assert_eq!(lock_poll(&dir, &key, "win-a", 100), LockStatus::Held);
        // Window B sees it busy.
        assert_eq!(lock_poll(&dir, &key, "win-b", 101), LockStatus::Busy { holder: "win-a".into(), requested: false });
        // Window B requests takeover.
        assert_eq!(lock_ask_takeover(&dir, &key, "win-b", 102), LockStatus::Busy { holder: "win-a".into(), requested: true });
        // Window A polls while waiting on a save: heartbeat advances and request stays live.
        assert_eq!(lock_poll(&dir, &key, "win-a", 100 + LOCK_STALE_SECS), LockStatus::GiveRequested("win-b".into()));
        // Window B must still see it busy (not stale) because A's heartbeat moved forward.
        assert_eq!(
            lock_poll(&dir, &key, "win-b", 100 + LOCK_STALE_SECS + 5),
            LockStatus::Busy { holder: "win-a".into(), requested: true }
        );
        // Window A refuses handover: clears one-shot request and refreshes heartbeat.
        lock_refuse_handover(&dir, &key, "win-a", 100 + LOCK_STALE_SECS + 6);
        assert_eq!(
            lock_poll(&dir, &key, "win-b", 100 + LOCK_STALE_SECS + 10),
            LockStatus::Busy { holder: "win-a".into(), requested: false }
        );
        // Window B asks again and Window A hands over lock to Window B.
        assert_eq!(lock_ask_takeover(&dir, &key, "win-b", 100 + LOCK_STALE_SECS + 11), LockStatus::Busy { holder: "win-a".into(), requested: true });
        assert_eq!(lock_poll(&dir, &key, "win-a", 100 + LOCK_STALE_SECS + 12), LockStatus::GiveRequested("win-b".into()));
        lock_handover(&dir, &key, "win-a", "win-b", 100 + LOCK_STALE_SECS + 13);
        let b_ts = 100 + LOCK_STALE_SECS + 14;
        assert_eq!(lock_poll(&dir, &key, "win-b", b_ts), LockStatus::Held);
        // Stale lock after LOCK_STALE_SECS is automatically taken over by Window C.
        assert_eq!(lock_poll(&dir, &key, "win-c", b_ts + LOCK_STALE_SECS + 1), LockStatus::Held);
        // Window C releases lock; Window A can acquire immediately.
        lock_release(&dir, &key, "win-c");
        assert_eq!(lock_poll(&dir, &key, "win-a", 200), LockStatus::Held);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_lock_stamped_in_the_future_is_pulled_back_not_taken() {
        let dir = std::env::temp_dir().join(format!("lattice-lock-skew-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let key = lock_key("http://localhost:8080", "~zod", "notes/plan");
        let busy = |requested| LockStatus::Busy { holder: "win-a".into(), requested };
        let stale = LOCK_STALE_SECS;

        // a window that dies holding the lock while the clock was ahead: the clock then steps back 1 h
        assert_eq!(lock_poll(&dir, &key, "win-a", 1_000_000), LockStatus::Held);
        let t0 = 1_000_000 - 3600;
        assert_eq!(lock_poll(&dir, &key, "win-b", t0), busy(false), "a stamp from the future is still live");
        assert_eq!(read_lock(&lock_path(&dir, &key)).unwrap().ts, t0, "the stamp is pulled back to now");
        assert_eq!(lock_poll(&dir, &key, "win-b", t0 + stale), busy(false));
        assert_eq!(lock_poll(&dir, &key, "win-b", t0 + stale + 1), LockStatus::Held, "freed within the stale window");
        let _ = std::fs::remove_dir_all(&dir);

        // the same through a takeover request
        assert_eq!(lock_poll(&dir, &key, "win-a", 1_000_000), LockStatus::Held);
        assert_eq!(lock_ask_takeover(&dir, &key, "win-b", t0), busy(true));
        assert_eq!(read_lock(&lock_path(&dir, &key)).unwrap().ts, t0);
        assert_eq!(lock_ask_takeover(&dir, &key, "win-b", t0 + stale + 1), LockStatus::Held);
        let _ = std::fs::remove_dir_all(&dir);

        // a live holder keeps its lock across a 60 s step back
        assert_eq!(lock_poll(&dir, &key, "win-a", 1_000_000), LockStatus::Held);
        let back = 1_000_000 - 60;
        assert_eq!(lock_poll(&dir, &key, "win-b", back), busy(false));
        assert_eq!(lock_poll(&dir, &key, "win-a", back + 1), LockStatus::Held);
        assert_eq!(lock_poll(&dir, &key, "win-b", back + 2), busy(false));
        let _ = std::fs::remove_dir_all(&dir);

        // boundaries: 15 s old is live, 16 s old is not
        assert_eq!(lock_poll(&dir, &key, "win-a", 100), LockStatus::Held);
        assert_eq!(lock_poll(&dir, &key, "win-b", 100 + 15), busy(false));
        assert_eq!(lock_poll(&dir, &key, "win-b", 100 + 16), LockStatus::Held);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(lock_poll(&dir, &key, "win-a", 100), LockStatus::Held);
        assert_eq!(lock_ask_takeover(&dir, &key, "win-b", 100 + 15), busy(true));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(lock_poll(&dir, &key, "win-a", 100), LockStatus::Held);
        assert_eq!(lock_ask_takeover(&dir, &key, "win-b", 100 + 16), LockStatus::Held);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

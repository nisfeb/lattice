//! What one version of a page changed: the page as it became, with the
//! words that went left in and struck through, and the places of both
//! kinds. And a page's history as people read it: close saves by one
//! writer are one entry.

use crate::api::Rev;
use crate::{names, scrub, sheet};
use pulldown_cmark::{Event, Options, Parser, Tag};
use std::ops::Range;

/// The two versions of a text as one Markdown source.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Diff {
    pub src: String,
    /// What was written: where each piece lies in `src`.
    pub added: Vec<Range<usize>>,
    /// What went, struck in `src` where Markdown can strike.
    pub removed: Vec<Range<usize>>,
}

/// How many lines were written and how many went. A changed line is one of each, and an empty one is none.
pub fn count(old: &str, new: &str) -> (usize, usize) {
    fn lines(s: &str) -> Vec<&str> {
        s.lines().map(str::trim_end).filter(|l| !l.is_empty()).collect()
    }
    let (a, b) = (lines(old), lines(new));
    let same = scrub::same(&a, &b).len();
    (b.len() - same, a.len() - same)
}

/// What a block is, as far as it says how its text is taken apart.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Code,
    Table,
    Heading,
    List,
    Quote,
    Other,
}

const OPTS: Options = Options::ENABLE_STRIKETHROUGH.union(Options::ENABLE_TABLES).union(Options::ENABLE_TASKLISTS);

fn kind_of(block: &str) -> Kind {
    match Parser::new_ext(block, OPTS).next() {
        Some(Event::Start(Tag::CodeBlock(_))) => Kind::Code,
        Some(Event::Start(Tag::Table(_))) => Kind::Table,
        Some(Event::Start(Tag::Heading { .. })) => Kind::Heading,
        Some(Event::Start(Tag::List(_))) => Kind::List,
        Some(Event::Start(Tag::BlockQuote(_))) => Kind::Quote,
        _ => Kind::Other,
    }
}

/// The version `new` of a Markdown text, with what it changed of `old` in it.
pub fn diff(old: &str, new: &str) -> Diff {
    let parts = |src: &str| -> Vec<Range<usize>> { scrub::blocks(src).into_iter().map(|r| r.start..r.start + src[r.clone()].trim_end().len()).filter(|r| !r.is_empty()).collect() };
    let (o, n) = (parts(old), parts(new));
    let (os, ns): (Vec<&str>, Vec<&str>) = (o.iter().map(|r| &old[r.clone()]).collect(), n.iter().map(|r| &new[r.clone()]).collect());
    let mut out = Diff::default();
    let (mut i, mut j) = (0, 0);
    for (si, sj) in scrub::same(&os, &ns).into_iter().chain([(os.len(), ns.len())]) {
        gap(&mut out, &os[i..si], &ns[j..sj]);
        if let Some(same) = ns.get(sj) {
            out.block();
            out.src.push_str(same);
        }
        (i, j) = (si + 1, sj + 1);
    }
    out
}

/// The blocks between two that stayed: each new one against the old one it was made of, where there is one.
fn gap(out: &mut Diff, old: &[&str], new: &[&str]) {
    let (kinds, new_kinds): (Vec<Kind>, Vec<Kind>) = (old.iter().map(|b| kind_of(b)).collect(), new.iter().map(|b| kind_of(b)).collect());
    let made_of = pairs(old, new, |x, y| kinds[x] == new_kinds[y] && kin(old[x], new[y]));
    let (mut i, mut j) = (0, 0);
    for (x, y) in made_of.into_iter().chain([(old.len(), new.len())]) {
        old[i..x].iter().for_each(|gone| whole(out, gone, kind_of(gone), false));
        new[j..y].iter().for_each(|b| whole(out, b, kind_of(b), true));
        if let Some(b) = new.get(y) {
            out.block();
            match kinds[x] {
                Kind::Table => table(out, old[x], b),
                Kind::Code => code(out, old[x], b),
                _ => lines(out, old[x], b),
            }
        }
        (i, j) = (x + 1, y + 1);
    }
}

/// Whether one could have been made of the other: half their words are the same, or one is the other with more said.
fn kin(a: &str, b: &str) -> bool {
    let words = |s: &str| s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).count();
    let (alike, a, b) = (scrub::alike(a, b), words(a), words(b));
    // `alike` is out of the longer one's words: how much of the shorter is in it is told from that
    alike > 0.5 || (a.min(b) >= 4 && alike * a.max(b) as f32 / a.min(b) as f32 > 0.8)
}

/// The most text `pairs` reads to find what was made of what, in bytes: a part of a second of it.
const MOST_READ: usize = 8_000_000;

/// Which old thing each new one was made of, in order, where `fits` says it could be.
// ponytail: each against every other. A long list or page that was all written anew is shown as all of it gone and all of it new
fn pairs(old: &[&str], new: &[&str], mut fits: impl FnMut(usize, usize) -> bool) -> Vec<(usize, usize)> {
    let (mut out, mut i) = (Vec::new(), 0);
    let bytes = |l: &[&str]| l.iter().map(|s| s.len()).sum::<usize>();
    if old.len() * new.len() > 10_000 || old.len() * bytes(new) + new.len() * bytes(old) > MOST_READ {
        return out;
    }
    for y in 0..new.len() {
        if let Some(x) = (i..old.len()).find(|&x| fits(x, y)) {
            out.push((x, y));
            i = x + 1;
        }
    }
    out
}

impl Diff {
    /// Starts a block: an empty line after what is there.
    fn block(&mut self) {
        if !self.src.is_empty() {
            self.src.push_str("\n\n");
        }
    }

    /// Starts a line of the block being written.
    fn line(&mut self, first: &mut bool) {
        if !std::mem::take(first) {
            self.src.push('\n');
        }
    }

    fn add(&mut self, said: &str) {
        let at = self.src.len();
        self.src.push_str(said);
        self.added.push(at..self.src.len());
    }

    /// Struck. Marks of its own that strike would end this one early, so they go.
    fn strike(&mut self, said: &str) {
        let said = said.replace("~~", "");
        if !said.trim().is_empty() {
            let at = self.src.len();
            self.src.push_str(&format!("~~{}~~", said.trim()));
            self.removed.push(at..self.src.len());
        }
    }

    /// One line that is all new, or all gone.
    fn side(&mut self, line: &str, new: bool, first: &mut bool) {
        let (mark, said) = line.split_at(lead(line));
        // an underline of a heading, or a rule, that went leaves nothing to strike
        if !new && said.chars().all(|c| matches!(c, '-' | '=' | '*' | '_' | ' ')) {
            return;
        }
        self.line(first);
        self.src.push_str(mark);
        if new { self.add(said) } else { self.strike(said) }
    }
}

/// How much of a line's start is Markdown's own: its indent, and the marks of a quote, a heading, a list or a task.
fn lead(line: &str) -> usize {
    let mut at = 0;
    loop {
        let rest = &line[at..];
        let space = rest.len() - rest.trim_start().len();
        if space > 0 {
            at += space;
            continue;
        }
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        let mark = if rest.starts_with('>') {
            1
        } else if rest.starts_with(['-', '*', '+']) && rest[1..].starts_with([' ', '\t']) {
            2
        } else if (1..=9).contains(&digits) && rest[digits..].starts_with(['.', ')']) && rest[digits + 1..].starts_with([' ', '\t']) {
            digits + 2
        } else if ["[ ] ", "[x] ", "[X] "].iter().any(|b| rest.starts_with(b)) {
            4
        } else {
            let hashes = rest.bytes().take_while(|b| *b == b'#').count();
            return at + if (1..=6).contains(&hashes) && rest[hashes..].starts_with(' ') { hashes + 1 } else { 0 };
        };
        at += mark;
    }
}

/// A block that is all new, or all gone.
fn whole(out: &mut Diff, block: &str, kind: Kind, new: bool) {
    out.block();
    let mut first = true;
    match kind {
        Kind::Code => code(out, if new { "" } else { block }, if new { block } else { "" }),
        Kind::Table => {
            for (at, row) in block.lines().enumerate() {
                out.line(&mut first);
                if at == 1 {
                    out.src.push_str(row);
                } else {
                    cells_of(out, &cells(row), |out, cell, _| if new { out.add(cell) } else { out.strike(cell) });
                }
            }
        }
        _ => block.lines().for_each(|l| out.side(l, new, &mut first)),
    }
}

/// A block of prose, line by line. A line made of an old one is shown word by word.
fn lines(out: &mut Diff, old: &str, new: &str) {
    let (o, n): (Vec<&str>, Vec<&str>) = (old.lines().map(str::trim_end).collect(), new.lines().map(str::trim_end).collect());
    let (mut i, mut j, mut first) = (0, 0, true);
    for (si, sj) in scrub::same(&o, &n).into_iter().chain([(o.len(), n.len())]) {
        let (was, now) = (&o[i..si], &n[j..sj]);
        let (mut x, mut y) = (0, 0);
        for (px, py) in pairs(was, now, |x, y| kin(was[x], now[y])).into_iter().chain([(was.len(), now.len())]) {
            was[x..px].iter().for_each(|gone| out.side(gone, false, &mut first));
            now[y..py].iter().for_each(|b| out.side(b, true, &mut first));
            if let Some(b) = now.get(py) {
                out.line(&mut first);
                let ((_, was), (mark, now)) = (was[px].split_at(lead(was[px])), b.split_at(lead(b)));
                out.src.push_str(mark);
                // only the marks changed, as when a task is ticked: the line is said to be new
                if was == now { out.add(now) } else { words(out, was, now) }
            }
            (x, y) = (px + 1, py + 1);
        }
        if let Some(same) = n.get(sj) {
            out.line(&mut first);
            out.src.push_str(same);
        }
        (i, j) = (si + 1, sj + 1);
    }
}

/// The words of a line, where each lies. A link, a run of code or of bold is one, so that nothing is struck through half of its marks.
fn tokens(line: &str) -> Vec<Range<usize>> {
    let mut whole: Vec<Range<usize>> = Vec::new();
    let mut depth = 0;
    for (ev, at) in Parser::new_ext(line, OPTS).into_offset_iter() {
        match ev {
            Event::Start(Tag::Emphasis | Tag::Strong | Tag::Strikethrough | Tag::Link { .. } | Tag::Image { .. }) => {
                if depth == 0 {
                    whole.push(at);
                }
                depth += 1;
            }
            Event::End(pulldown_cmark::TagEnd::Emphasis | pulldown_cmark::TagEnd::Strong | pulldown_cmark::TagEnd::Strikethrough | pulldown_cmark::TagEnd::Link | pulldown_cmark::TagEnd::Image) => depth -= 1,
            Event::Code(_) if depth == 0 => whole.push(at),
            _ => {}
        }
    }
    let (mut out, mut start, mut in_whole): (Vec<Range<usize>>, Option<usize>, usize) = (Vec::new(), None, 0);
    for (i, ch) in line.char_indices() {
        while whole.get(in_whole).is_some_and(|w| w.end <= i) {
            in_whole += 1;
        }
        if ch.is_whitespace() && !whole.get(in_whole).is_some_and(|w| w.contains(&i)) {
            out.extend(start.take().map(|s| s..i));
        } else if start.is_none() {
            start = Some(i);
        }
    }
    out.extend(start.map(|s| s..line.len()));
    out
}

/// The words of a changed line: what went, struck, then what came in its place.
fn words(out: &mut Diff, old: &str, new: &str) {
    // a formula's marks are not words: the line is taken whole
    if [old, new].iter().any(|l| l.matches('$').count() > 1) {
        out.strike(old);
        out.src.push(' ');
        return out.add(new);
    }
    let (o, n) = (tokens(old), tokens(new));
    let (os, ns): (Vec<&str>, Vec<&str>) = (o.iter().map(|r| &old[r.clone()]).collect(), n.iter().map(|r| &new[r.clone()]).collect());
    let (mut i, mut j, start) = (0, 0, out.src.len());
    let space = |out: &mut Diff| {
        if out.src.len() > start && !out.src.ends_with(' ') {
            out.src.push(' ');
        }
    };
    for (si, sj) in scrub::same(&os, &ns).into_iter().chain([(o.len(), n.len())]) {
        if i < si {
            space(out);
            out.strike(&old[o[i].start..o[si - 1].end]);
        }
        if j < sj {
            space(out);
            out.add(&new[n[j].start..n[sj - 1].end]);
        }
        if let Some(same) = ns.get(sj) {
            space(out);
            out.src.push_str(same);
        }
        (i, j) = (si + 1, sj + 1);
    }
}

/// The cells of a table's row.
fn cells(row: &str) -> Vec<&str> {
    let row = row.trim();
    let row = row.strip_prefix('|').unwrap_or(row);
    let (mut out, mut from) = (Vec::new(), 0);
    for (i, _) in row.match_indices('|').filter(|(i, _)| !row[..*i].ends_with('\\')) {
        out.push(row[from..i].trim());
        from = i + 1;
    }
    // what follows the last bar, when the row does not end with it
    if !row[from..].trim().is_empty() {
        out.push(row[from..].trim());
    }
    out
}

fn cells_of(out: &mut Diff, cells: &[&str], mut put: impl FnMut(&mut Diff, &str, usize)) {
    out.src.push('|');
    for (at, cell) in cells.iter().enumerate() {
        out.src.push(' ');
        if !cell.is_empty() {
            put(out, cell, at);
        }
        out.src.push_str(" |");
    }
}

/// A changed table: rows that went are struck, new ones marked, and of a row that changed the cells that did.
fn table(out: &mut Diff, old: &str, new: &str) {
    let (o, n): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
    let wide = |rows: &[&str]| rows.first().map_or(0, |r| cells(r).len());
    if wide(&o) != wide(&n) {
        // columns came or went: no row is a row of the other
        whole_after(out, old, new, Kind::Table);
        return;
    }
    let mut first = true;
    let row = |out: &mut Diff, was: Option<&str>, now: &str, first: &mut bool| {
        out.line(first);
        let before = was.map(cells);
        cells_of(out, &cells(now), |out, cell, at| match before.as_ref().map(|b| b.get(at).copied().unwrap_or("")) {
            Some(b) if b == cell => out.src.push_str(cell),
            Some("") | None => out.add(cell),
            Some(b) => words(out, b, cell),
        });
    };
    let gone = |out: &mut Diff, was: &str, first: &mut bool| {
        out.line(first);
        cells_of(out, &cells(was), |out, cell, _| out.strike(cell));
    };
    row(out, o.first().copied(), n[0], &mut first);
    out.line(&mut first);
    out.src.push_str(n.get(1).copied().unwrap_or_default());
    let (o, n) = (&o[2.min(o.len())..], &n[2.min(n.len())..]);
    let (mut i, mut j) = (0, 0);
    for (si, sj) in scrub::same(o, n).into_iter().chain([(o.len(), n.len())]) {
        let (was, now) = (&o[i..si], &n[j..sj]);
        let (mut x, mut y) = (0, 0);
        // the same row: named the same in its first cell, or mostly the same words
        let made_of = pairs(was, now, |x, y| cells(was[x]).first() == cells(now[y]).first() || kin(was[x], now[y]));
        for (px, py) in made_of.into_iter().chain([(was.len(), now.len())]) {
            was[x..px].iter().for_each(|g| gone(out, g, &mut first));
            now[y..py].iter().for_each(|b| row(out, None, b, &mut first));
            if let Some(b) = now.get(py) {
                row(out, Some(was[px]), b, &mut first);
            }
            (x, y) = (px + 1, py + 1);
        }
        if let Some(same) = n.get(sj) {
            out.line(&mut first);
            out.src.push_str(same);
        }
        (i, j) = (si + 1, sj + 1);
    }
}

/// The old block, all gone, then the new one, in the place of the block that was started.
fn whole_after(out: &mut Diff, old: &str, new: &str, kind: Kind) {
    out.src.truncate(out.src.trim_end().len());
    whole(out, old, kind, false);
    whole(out, new, kind, true);
}

/// A changed block of code. Nothing can be struck in it, so what went stands in its place and is marked as gone.
fn code(out: &mut Diff, old: &str, new: &str) {
    let fenced = |s: &str| s.trim_start().starts_with("```") || s.trim_start().starts_with("~~~");
    let inner = |s: &str| -> (Vec<String>, Vec<String>, Vec<String>) {
        let all: Vec<String> = s.lines().map(str::to_owned).collect();
        if !fenced(s) || all.len() < 2 {
            return (Vec::new(), all, Vec::new());
        }
        let shut = if fenced(&all[all.len() - 1]) { all.len() - 1 } else { all.len() };
        (vec![all[0].clone()], all[1..shut].to_vec(), all[shut..].to_vec())
    };
    let ((open_o, o, shut_o), (open_n, n, shut_n)) = (inner(old), inner(new));
    // a fence only one of them has, or marks of another length, is not taken apart
    if !old.is_empty() && !new.is_empty() && open_o.is_empty() != open_n.is_empty() {
        return whole_after(out, old, new, Kind::Code);
    }
    let mut first = true;
    let mut plain = |out: &mut Diff, l: &str| {
        out.line(&mut first);
        out.src.push_str(l);
    };
    let (open, shut) = if new.is_empty() { (open_o, shut_o) } else { (open_n, shut_n) };
    open.iter().for_each(|l| plain(out, l));
    let mark = |out: &Diff, l: &str| out.src.len() - l.trim_start().len()..out.src.len();
    let (os, ns): (Vec<&str>, Vec<&str>) = (o.iter().map(String::as_str).collect(), n.iter().map(String::as_str).collect());
    let (mut i, mut j) = (0, 0);
    for (si, sj) in scrub::same(&os, &ns).into_iter().chain([(o.len(), n.len())]) {
        for l in &os[i..si] {
            plain(out, l);
            out.removed.push(mark(out, l));
        }
        for l in &ns[j..sj] {
            plain(out, l);
            out.added.push(mark(out, l));
        }
        if let Some(same) = ns.get(sj) {
            plain(out, same);
        }
        (i, j) = (si + 1, sj + 1);
    }
    shut.iter().for_each(|l| plain(out, l));
    out.added.retain(|r| !r.is_empty());
    out.removed.retain(|r| !r.is_empty());
}

/// One line of a page's history: a version, and the saves just before it that it is told with.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// The saves, newest first. Never empty.
    pub revs: Vec<Rev>,
    /// The version before all of them, which they are compared with. None when they are the first.
    pub base: Option<u64>,
}

impl Entry {
    pub fn rev(&self) -> u64 {
        self.revs[0].rev
    }

    /// Whether this is the page's start.
    pub fn made(&self) -> bool {
        self.base.is_none() && (self.revs[0].op.as_deref() == Some("create") || self.rev() <= 1)
    }

    /// What was done, said beside the day: how many saves, or the one thing it was.
    pub fn did(&self) -> String {
        let r = &self.revs[0];
        match (self.made(), self.revs.len(), r.op.as_deref()) {
            (true, ..) => "Created".to_owned(),
            (_, 1, None | Some("" | "save")) => "1 save".to_owned(),
            (_, 1, _) => {
                let said = Rev { writer: None, ..r.clone() }.attribution().unwrap_or_default();
                let mut letters = said.chars();
                letters.next().map_or(String::new(), |c| c.to_uppercase().chain(letters).collect())
            }
            (_, n, _) => format!("{n} saves"),
        }
    }
}

/// Who wrote a version, when it was not the owner.
pub fn who(r: &Rev) -> Option<String> {
    Rev { op: None, ..r.clone() }.attribution().filter(|w| w != "owner")
}

/// Saves further apart than this are told apart, in seconds.
const CLOSE: i64 = 30 * 60;

/// A history as people read it, newest first: saves close together by one writer, on one day, are one entry.
/// Every version is in one of them. `offset` is what local time is ahead of UTC by, in seconds.
pub fn entries(revs: &[Rev], offset: i64) -> Vec<Entry> {
    let mut all = revs.to_vec();
    all.sort_by_key(|r| std::cmp::Reverse(r.rev));
    let plain = |r: &Rev| matches!(r.op.as_deref(), None | Some("" | "save"));
    let secs = |r: &Rev| crate::api::da_secs(&r.updated);
    let close = |newer: &Rev, older: &Rev| match (secs(newer), secs(older)) {
        (Some(a), Some(b)) => (a - b).abs() <= CLOSE && (a + offset).div_euclid(86_400) == (b + offset).div_euclid(86_400),
        _ => false,
    };
    let mut out: Vec<Entry> = Vec::new();
    for r in all {
        // the page's first version stands alone, as its start
        let start = r.rev <= 1;
        match out.last_mut() {
            Some(e) if !start && plain(&r) && e.revs.last().is_some_and(|n| plain(n) && close(n, &r) && (&n.writer, &n.writer_kind) == (&r.writer, &r.writer_kind)) => e.revs.push(r),
            _ => out.push(Entry { revs: vec![r], base: None }),
        }
    }
    for at in 1..out.len() {
        out[at - 1].base = Some(out[at].rev());
    }
    out
}

/// A ship's date as a day and a time, on the clock `offset` seconds ahead of UTC: `("Today", "14:10")`, `("2 December", "09:05")`.
pub fn day_and_time(da: &str, now: i64, offset: i64) -> Option<(String, String)> {
    let at = crate::api::da_secs(da)? + offset;
    let (day, today) = (at.div_euclid(86_400), (now + offset).div_euclid(86_400));
    let time = format!("{:02}:{:02}", at.rem_euclid(86_400) / 3600, at.rem_euclid(3600) / 60);
    let said = match today - day {
        0 => "Today".to_owned(),
        1 => "Yesterday".to_owned(),
        _ => {
            let (y, m, d) = sheet::civil_from_days(day);
            let said = names::day(&format!("{y:04}-{m:02}-{d:02}"), sheet::civil_from_days(today).0)?;
            said.split_once(' ').map_or(said.clone(), |(_, rest)| rest.to_owned())
        }
    };
    Some((said, time))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The words of a text without its marks.
    fn said(s: &str) -> Vec<String> {
        s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_owned).collect()
    }

    fn without(src: &str, cut: &[Range<usize>]) -> String {
        let (mut out, mut at) = (String::new(), 0);
        for r in cut {
            out.push_str(&src[at..r.start]);
            out.push('\n');
            at = r.end;
        }
        out + &src[at..]
    }

    /// Without what went it is the new text, and without what came the old one: no word is lost or made up.
    fn whole_both_ways(old: &str, new: &str) -> Diff {
        let d = diff(old, new);
        assert_eq!(said(&without(&d.src, &d.removed)), said(new), "\n{}", d.src);
        assert_eq!(said(&without(&d.src, &d.added)), said(old), "\n{}", d.src);
        d
    }

    #[test]
    fn a_changed_sentence_is_told_word_by_word() {
        let d = whole_both_ways("It costs three thousand dollars, see [the budget](b).", "It costs four thousand dollars, see [the plan](b).");
        assert_eq!(d.src, "It costs ~~three~~ four thousand dollars, see ~~[the budget](b).~~ [the plan](b).");
        assert_eq!(d.added.iter().map(|r| &d.src[r.clone()]).collect::<Vec<_>>(), ["four", "[the plan](b)."]);
        // a paragraph that grew is itself, with more said
        let d = whole_both_ways("A plan for the lot.", "A plan for the lot behind the hall, from clearing in January to the first harvest in July.");
        assert_eq!(d.removed.len(), 1, "{}", d.src);
        assert!(d.src.starts_with("A plan for the ~~lot.~~ lot behind"), "{}", d.src);
        // the same twice is no change
        let d = diff("# A\n\ntext\n", "# A\n\ntext\n");
        assert_eq!((d.src.as_str(), d.added.len(), d.removed.len()), ("# A\n\ntext", 0, 0));
    }

    #[test]
    fn blocks_of_every_kind_keep_all_their_words() {
        let old = "# Plan\n\nIntro here for all.\n\n- one apple pie\n- two\n  - deep\n- [ ] ring the hall today\n\n| Month | Work |\n| --- | --- |\n| May | dig |\n| June | rest |\n\n```sh\necho a\necho b\n```\n\nThe end.\n\n> said once";
        let new = "# Plan\n\nIntro here for us all.\n\n- one cherry pie\n- two\n- three\n- [ ] ring the hall today\n\n| Month | Work |\n| --- | --- |\n| May | dig deep |\n| July | reap |\n\n```sh\necho a\necho c\n```\n\n## New part\n\nA paragraph that was not there.\n\n> said twice";
        let d = whole_both_ways(old, new);
        assert!(d.src.contains("- one ~~apple~~ cherry pie"), "{}", d.src);
        assert!(d.src.contains("  - ~~deep~~\n- three\n- [ ] ring the hall today"), "{}", d.src);
        assert!(d.src.contains("| ~~dig~~ dig deep |") || d.src.contains("| dig deep |"), "{}", d.src);
        assert!(d.src.contains("| ~~June~~ | ~~rest~~ |"), "{}", d.src);
        assert!(d.src.contains("```sh\necho a\necho b\necho c\n```"), "nothing is struck in code: {}", d.src);
        assert!(d.src.contains("~~The end.~~"), "{}", d.src);
        // a task that was ticked is its line said anew
        let ticked = diff("- [ ] ring the hall\n- b", "- [x] ring the hall\n- b");
        assert_eq!((ticked.src.as_str(), &ticked.src[ticked.added[0].clone()]), ("- [x] ring the hall\n- b", "ring the hall"));
        // from nothing, all of it is new; to nothing, all of it is gone
        let first = diff("", new);
        assert_eq!(said(&first.src), said(new));
        assert!(first.removed.is_empty() && first.src.contains("## New part"));
        let last = diff(old, "");
        assert_eq!((said(&last.src), last.added.len()), (said(old), 0));
        // a table that gains a column is told as one gone and one come
        whole_both_ways("| a | b |\n| --- | --- |\n| c | d |", "| a | b | e |\n| --- | --- | --- |\n| c | d | f |");
    }

    #[test]
    fn marks_inside_a_line_are_never_cut_in_two() {
        let d = whole_both_ways("Use `cargo test now` and **be very bold** ~~old~~ here please.", "Use `cargo test later` and **be quite bold** here please.");
        assert!(d.src.contains("~~`cargo test now`~~ `cargo test later`"), "{}", d.src);
        assert!(d.src.contains("~~**be very bold** old~~ **be quite bold** here"), "{}", d.src);
        assert_eq!(lead("  > - [ ] hi"), 10);
        assert_eq!((lead("## hi"), lead("12. hi"), lead("-hi"), lead("#hi"), lead("")), (3, 4, 0, 0, 0));
        // a formula is not taken apart
        assert_eq!(diff("so $a + b$ holds", "so $a + c$ holds").src, "~~so $a + b$ holds~~ so $a + c$ holds");
    }

    /// A long page written anew is compared in a moment, and two edits far apart in one are two edits.
    #[test]
    fn long_pages_are_compared_in_a_moment() {
        let long = |w: &str| (0..3000).map(|i| format!("- {w} number {i} of the list")).collect::<Vec<_>>().join("\n");
        let began = std::time::Instant::now();
        let (a, b) = (long("one thing"), long("another matter"));
        assert_eq!(count(&a, &b), (3000, 3000));
        whole_both_ways(&a, &b);
        whole_both_ways(&a.replace('\n', "\n\n"), &b.replace('\n', "\n\n"));
        assert!(began.elapsed().as_secs() < 20, "{:?}", began.elapsed());
        let c = a.replacen("number 3 ", "number three ", 1).replacen("number 2990 ", "number last ", 1);
        assert_eq!(count(&a, &c), (2, 2));
        assert_eq!(diff(&a, &c).added.len(), 2);
    }

    #[test]
    fn lines_are_counted_as_a_reader_would() {
        assert_eq!(count("a\n\nb\nc\n", "a\nb2\n\n\nc\nd\n"), (2, 1));
        assert_eq!(count("", "a\nb"), (2, 0));
        assert_eq!(count("a  \n", "a\n"), (0, 0));
    }

    fn rev(rev: u64, updated: &str, writer: &str, op: &str) -> Rev {
        Rev { rev, updated: updated.into(), writer: Some(writer.into()), writer_kind: Some(if writer == "owner" { "owner" } else { "agent" }.into()), op: Some(op.into()) }
    }

    #[test]
    fn close_saves_are_one_entry_and_no_version_is_lost() {
        let revs = [
            rev(9, "~2026.12.23..14.10.00", "owner", "save"),
            rev(8, "~2026.12.23..14.00.00", "owner", "save"),
            rev(7, "~2026.12.23..13.20.00", "owner", "save"),
            rev(6, "~2026.12.23..13.19.00", "claude", "save"),
            rev(5, "~2026.12.23..13.18.00", "claude", "restore"),
            rev(4, "~2026.12.23..00.10.00", "owner", "save"),
            rev(3, "~2026.12.22..23.55.00", "owner", "save"),
            rev(2, "~2026.12.22..23.54.00", "owner", "save"),
            rev(1, "~2026.12.22..23.53.00", "owner", "create"),
        ];
        let e = entries(&revs, 0);
        let shape = |e: &[Entry]| e.iter().map(|e| (e.revs.iter().map(|r| r.rev).collect::<Vec<_>>(), e.base)).collect::<Vec<_>>();
        assert_eq!(shape(&e), [(vec![9, 8], Some(7)), (vec![7], Some(6)), (vec![6], Some(5)), (vec![5], Some(4)), (vec![4], Some(3)), (vec![3, 2], Some(1)), (vec![1], None)]);
        assert_eq!(e.iter().map(Entry::did).collect::<Vec<_>>(), ["2 saves", "1 save", "1 save", "Restored", "1 save", "2 saves", "Created"]);
        assert_eq!((who(&e[0].revs[0]), who(&e[2].revs[0])), (None, Some("claude (agent)".into())));
        // in New York the day has not turned between them
        assert_eq!(shape(&entries(&revs, -4 * 3600))[4], (vec![4, 3, 2], Some(1)));
        // what an older ship sends, with no writer and no time it can read, is all there
        let bare: Vec<Rev> = (1..=40).map(|n| Rev { rev: n, updated: String::new(), ..Rev::default() }).collect();
        assert_eq!(entries(&bare, 0).iter().map(|e| e.revs.len()).sum::<usize>(), 40);
        // a history whose start was let go does not call its oldest version the start
        assert!(!entries(&revs[..4], 0).last().unwrap().made());
    }

    #[test]
    fn a_version_has_its_day_and_time_on_the_readers_clock() {
        let now = crate::api::da_secs("~2026.12.23..02.00.00").unwrap();
        let at = |da: &str, off: i64| day_and_time(da, now, off).map(|(d, t)| format!("{d}, {t}"));
        assert_eq!(at("~2026.12.23..01.10.00", 0).as_deref(), Some("Today, 01:10"));
        assert_eq!(at("~2026.12.22..23.05.00..b165", 0).as_deref(), Some("Yesterday, 23:05"));
        assert_eq!(at("~2026.12.22..23.05.00", -4 * 3600).as_deref(), Some("Today, 19:05"));
        assert_eq!(at("~2026.12.2..9.05.00", 0).as_deref(), Some("2 December, 09:05"));
        assert_eq!(at("~2025.12.2..9.05.00", 0).as_deref(), Some("2 December 2025, 09:05"));
        assert_eq!(at("nonsense", 0), None);
    }
}

//! The rich editor, drawn as the page is read.
//!
//! `App::edit` holds the whole page as one rich text, and is the only truth: what is saved, undone,
//! found and merged is that. This draws it a block at a time, each block a small field of its own
//! (a `Leaf`), set as the reader sets it. The words of a block are read by the reader's own parser, so what
//! is bold, what a link is called and how a table is laid out cannot differ from Read. A change
//! typed into a leaf is put into `App::edit` where it belongs, and the leaves are made again.
//! A block the parser reads as something with no words of its own (a picture, a rule, a formula)
//! is drawn by the reader, and shows its Markdown while the cursor is in it.

use super::*;
use rune_kit::markdown::{Block as Md, Inline, Style};
use std::collections::HashMap as Map;
use std::ops::Range;
use std::rc::Rc;

/// How a stretch of a leaf's text is set.
#[derive(Clone, Debug, PartialEq)]
enum Ink {
    Strong,
    Em,
    Strike,
    Code,
    Link,
}

/// What a leaf is a piece of.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Para,
    Head(u8),
    Item,
    Quote,
    Code,
    /// A cell of a table: its row, the heading's being 0, and its column.
    Cell(usize, usize),
    /// Text shown as it is written.
    Raw,
}

/// A stretch of `App::edit` drawn as one field, and how the text in the field lies on it.
#[derive(Clone, Debug)]
struct Leaf {
    kind: Kind,
    /// The lines of the text it lies on.
    lines: Range<usize>,
    /// The stretch of the text it stands for, any marker of the block's left out.
    raw: Range<usize>,
    shown: String,
    /// For each byte shown, where the character it is in begins in the text. One more at the end.
    starts: Vec<usize>,
    /// For each byte shown, where the character before it ends in the text.
    ends: Vec<usize>,
    inks: Vec<(Range<usize>, Ink)>,
    /// The links to pages: where each is shown.
    names: Vec<Range<usize>>,
}

impl Leaf {
    /// A leaf that shows its stretch of the text as it is.
    fn plain(kind: Kind, lines: Range<usize>, raw: Range<usize>, e: &TextEdit) -> Leaf {
        let shown = e.text[raw.clone()].to_owned();
        let inks = e
            .marks()
            .iter()
            .filter(|m| m.start < raw.end && m.end > raw.start)
            .filter_map(|m| {
                let ink = match m.mark {
                    Mark::Bold => Ink::Strong,
                    Mark::Italic => Ink::Em,
                    Mark::Strike => Ink::Strike,
                    Mark::Code => Ink::Code,
                    Mark::Link(_) => Ink::Link,
                    _ => return None,
                };
                Some((m.start.max(raw.start) - raw.start..m.end.min(raw.end) - raw.start, ink))
            })
            .collect();
        let at: Vec<usize> = (raw.start..=raw.end).collect();
        Leaf { kind, lines, raw, shown, starts: at.clone(), ends: at, inks, names: Vec::new() }
    }

    /// Where in the text a caret at `p` in the field is.
    fn to_raw(&self, p: usize) -> usize {
        self.ends[p.min(self.shown.len())]
    }

    /// Where in the field a place in the text is shown.
    fn place_of(&self, r: usize) -> usize {
        let n = self.ends.partition_point(|e| *e <= r).saturating_sub(1);
        self.shown.floor_char_boundary(n)
    }
}

/// A block of the page, by the leaves it is made of.
#[derive(Clone, Debug)]
enum Node {
    /// A paragraph or a heading.
    Text(usize),
    List { start: Option<u64>, items: Vec<Item> },
    Quote(Vec<usize>),
    Code { leaf: usize, lang: Option<String> },
    /// A table's cells by row. A row written with fewer cells than its table has none there.
    Table { align: Vec<rune::Align>, rows: Vec<Vec<Option<usize>>> },
    /// Something the reader draws, as it is written, and the space it keeps above and below.
    Drawn { leaf: usize, src: String, margins: (f32, f32) },
}

#[derive(Clone, Debug)]
struct Item {
    leaf: usize,
    /// Whether its box is ticked, when it is a task.
    task: Option<bool>,
    kids: Vec<Node>,
}

#[derive(Debug, Default)]
struct Tree {
    leaves: Vec<Leaf>,
    nodes: Vec<Node>,
}

/// Stands for the link being edited, which is shown as it is written.
const OPEN_LINK: &str = "\u{e001}";

/// The `[ ] ` a task's text begins with: whether it is ticked, and how long it is.
fn task_mark(text: &str) -> Option<(bool, usize)> {
    let done = match text.as_bytes() {
        [b'[', b' ', b']', ..] => false,
        [b'[', b'x' | b'X', b']', ..] => true,
        _ => return None,
    };
    match text.as_bytes().get(3) {
        None => Some((done, 3)),
        Some(b' ') => Some((done, 4)),
        Some(_) => None,
    }
}

/// The `#`s a heading's line begins with, and the length of them and the space after.
fn head_mark(text: &str) -> Option<(usize, usize)> {
    let n = text.len() - text.trim_start_matches('#').len();
    if !(1..=6).contains(&n) {
        return None;
    }
    match text.as_bytes().get(n) {
        None => Some((n, n)),
        Some(b' ') => Some((n, n + 1)),
        Some(_) => None,
    }
}

/// The words of a stretch as the reader shows it, without the padding it puts round code, and how each part is set.
#[allow(clippy::type_complexity)]
fn words(inl: &Inline) -> (String, Vec<(Range<usize>, Ink)>, Vec<Range<usize>>) {
    let mut pads: Vec<(usize, usize)> = inl.spans.iter().filter(|s| s.2 == Style::CodePad).map(|s| (s.0, s.1)).collect();
    pads.sort_unstable();
    let mut text = String::with_capacity(inl.text.len());
    let mut from = 0;
    for &(a, b) in &pads {
        text.push_str(&inl.text[from..a]);
        from = b;
    }
    text.push_str(&inl.text[from..]);
    let at = |p: usize| p - pads.iter().take_while(|(a, _)| *a < p).map(|(a, b)| b.min(&p) - a).sum::<usize>();
    let mut inks: Vec<(Range<usize>, Ink)> = inl
        .spans
        .iter()
        .filter_map(|&(a, b, st)| {
            let ink = match st {
                Style::Strong => Ink::Strong,
                Style::Em => Ink::Em,
                Style::Strike => Ink::Strike,
                Style::Code => Ink::Code,
                Style::Link => Ink::Link,
                Style::CodePad | Style::Math => return None,
            };
            Some((at(a)..at(b), ink))
        })
        .collect();
    // of two stretches one over the other the later is drawn on top: code last, as the reader has it
    inks.sort_by_key(|(_, i)| *i == Ink::Code);
    let names = inl.links.iter().filter(|l| l.2.starts_with(md::WIKI)).map(|l| at(l.0)..at(l.1)).collect();
    (text, inks, names)
}

/// How long a stretch at the start of `t` that ends in a line break is, and the spaces it begins
/// with: what the reader shows as one space, or one line break.
fn break_at(t: &str) -> Option<(usize, usize)> {
    let blank = |c: char| c == ' ' || c == '\t';
    let spaces = t.len() - t.trim_start_matches(blank).len();
    let rest = &t[spaces..];
    let rest = rest.strip_prefix('\\').unwrap_or(rest).strip_prefix('\n')?;
    Some((t.len() - rest.trim_start_matches(blank).len(), spaces))
}

/// Lays what the reader shows of `raw` on the text it came from. `at` is where `raw` starts in
/// the text, and `caret` where the caret is in it: spaces typed at an end of a line are not shown by the reader,
/// and are kept while the caret is behind them. None when the two cannot be matched.
fn align(kind: Kind, lines: Range<usize>, raw: &str, at: usize, inl: &Inline, caret: usize, link: Option<&str>) -> Option<Leaf> {
    if inl.spans.iter().any(|s| s.2 == Style::Math) {
        return None;
    }
    let (text, mut inks, mut names) = words(inl);
    let mut out = String::with_capacity(text.len());
    let (mut starts, mut ends) = (Vec::with_capacity(text.len() + 1), Vec::with_capacity(text.len() + 1));
    ends.push(at);
    let mut put = |out: &mut String, s: &str, a: usize, b: usize| {
        out.push_str(s);
        starts.extend(std::iter::repeat_n(at + a, s.len()));
        ends.extend(std::iter::repeat_n(at + b, s.len()));
    };
    // each character of a stretch by itself
    let each = |put: &mut dyn FnMut(&mut String, &str, usize, usize), out: &mut String, a: usize, b: usize| {
        for (n, c) in raw[a..b].char_indices() {
            put(out, &raw[a + n..a + n + c.len_utf8()], a + n, a + n + c.len_utf8());
        }
    };
    // a piece of Markdown the reader leaves out, at the start of `t`
    let hidden = |t: &str| -> Option<usize> {
        match t.as_bytes()[0] {
            b'*' | b'_' | b'~' | b'`' | b'<' | b'>' | b'[' => Some(1),
            b']' => match t.as_bytes().get(1)? {
                b'(' => Some(t.find(')')? + 1),
                b'[' => Some(1 + t[1..].find(']')? + 1),
                _ => None,
            },
            _ => None,
        }
    };
    let coded = |j: usize| inks.iter().any(|(r, i)| *i == Ink::Code && r.contains(&j));
    // where the open link was put in, and by how much it is longer than what stood for it
    let mut grown: Option<(usize, usize)> = None;
    let (mut i, mut j) = (0, 0);
    while j < text.len() {
        let rest = raw.get(i..).filter(|r| !r.is_empty())?;
        let (rc, sc) = (rest.chars().next()?, text[j..].chars().next()?);
        if text[j..].starts_with(OPEN_LINK) {
            let l = link.filter(|l| rest.starts_with(*l))?;
            grown = Some((j, l.len() - OPEN_LINK.len()));
            each(&mut put, &mut out, i, i + l.len());
            (i, j) = (i + l.len(), j + OPEN_LINK.len());
            continue;
        }
        if rest.starts_with("[[")
            && let Some(name) = names.iter().find(|n| n.start == j && !n.is_empty()) {
                let z = rest.find("]]")? + 2;
                put(&mut out, &text[name.clone()], i, i + z);
                (i, j) = (i + z, name.end);
                continue;
            }
        if matches!(sc, ' ' | '\n')
            && let Some((len, spaces)) = break_at(rest) {
                let kept = caret.saturating_sub(at + i).min(spaces);
                if kept > 0 && caret <= at + i + spaces {
                    each(&mut put, &mut out, i, i + kept);
                    grown = grown.or(Some((j, kept)));
                    i += kept;
                    put(&mut out, &text[j..j + 1], i, i + len - kept);
                    i += len - kept;
                } else {
                    put(&mut out, &text[j..j + 1], i, i + len);
                    i += len;
                }
                j += 1;
                continue;
            }
        if rc == '\\' && !coded(j)
            && let Some(n) = rest[1..].chars().next().filter(|n| n.is_ascii_punctuation() && *n == sc) {
                put(&mut out, &text[j..j + n.len_utf8()], i, i + 1 + n.len_utf8());
                (i, j) = (i + 1 + n.len_utf8(), j + n.len_utf8());
                continue;
            }
        if rc == sc {
            let n = rc.len_utf8();
            put(&mut out, &text[j..j + n], i, i + n);
            (i, j) = (i + n, j + n);
            continue;
        }
        i += hidden(rest)?;
    }
    while i < raw.len() {
        let c = raw[i..].chars().next()?;
        if c == ' ' || c == '\t' {
            // a table's cells are padded with spaces to line up: they are not words
            if !matches!(kind, Kind::Cell(..)) || at + i < caret {
                put(&mut out, &raw[i..i + 1], i, i + 1);
            }
            i += 1;
        } else {
            i += hidden(&raw[i..])?;
        }
    }
    starts.push(at + raw.len());
    if let Some((from, by)) = grown {
        let moved = |p: usize| if p > from { p + by } else { p };
        for r in inks.iter_mut().map(|i| &mut i.0).chain(names.iter_mut()) {
            *r = moved(r.start)..moved(r.end);
        }
    }
    Some(Leaf { kind, lines, raw: at..at + raw.len(), shown: out, starts, ends, inks, names })
}

/// Where the cells of a table's row are in `line`, each without the spaces round it. A bar that a
/// backslash escapes, or that is in a link to a page, parts nothing.
fn cells(line: &str) -> Vec<Range<usize>> {
    let b = line.as_bytes();
    let mut cuts = Vec::new();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 1,
            b'[' if line[i..].starts_with("[[") => {
                if let Some(z) = line[i..].find("]]") {
                    i += z + 1;
                }
            }
            b'|' => cuts.push(i),
            _ => {}
        }
        i += 1;
    }
    let mut out = Vec::new();
    let mut from = 0;
    for (n, cut) in cuts.iter().copied().chain([line.len()]).enumerate() {
        let edge = (n == 0 || n == cuts.len()) && line[from..cut].trim().is_empty();
        if !edge {
            let t = &line[from..cut];
            let lead = t.len() - t.trim_start().len();
            // an empty cell's text goes one space in
            let a = from + if lead == t.len() { lead.min(1) } else { lead };
            out.push(a..from + t.trim_end().len().max(a - from));
        }
        from = cut + 1;
    }
    out
}

/// The space the reader keeps above and below a block.
fn margins(b: &Md) -> (f32, f32) {
    match b {
        Md::Para(_) => (0.0, 12.0),
        Md::Heading(1, _) => (28.0, 12.0),
        Md::Heading(2, _) => (24.0, 10.0),
        Md::Heading(..) => (20.0, 8.0),
        Md::Code(_) | Md::Diff(_) | Md::Mermaid(_) => (12.0, 24.0),
        Md::List { .. } => (8.0, 12.0),
        Md::Quote(_) => (16.0, 16.0),
        Md::Rule => (32.0, 32.0),
        Md::Table(_) => (12.0, 16.0),
        Md::Image { .. } => (24.0, 24.0),
    }
}

/// What a page is read with: the reader's own steps before its parser, and what was parsed before.
struct Reading<'a> {
    e: &'a TextEdit,
    read: &'a dyn Fn(&str) -> String,
    link: Option<Range<usize>>,
    had: Map<String, Rc<Vec<Md>>>,
    kept: Map<String, Rc<Vec<Md>>>,
    /// Each line of the text, and each as it is written.
    at: Vec<Range<usize>>,
    srcs: Vec<String>,
    /// The page's link addresses, which any block may name.
    refs: String,
    /// Where the words begin, after what a memory says of itself.
    top: usize,
    tree: Tree,
}

/// A line that says where a link named elsewhere goes.
fn is_ref(line: &str) -> bool {
    let t = line.trim_start();
    line.len() - t.len() <= 3 && t.starts_with('[') && !t.starts_with("[^") && t.find("]:").is_some_and(|n| n > 1 && !t[1..n].contains(']'))
}

/// A line of a list, or a paragraph that belongs to the item above it.
struct Unit {
    lines: Range<usize>,
    item: bool,
}

impl Reading<'_> {
    fn parse(&mut self, src: &str) -> Rc<Vec<Md>> {
        if let Some(b) = self.kept.get(src) {
            return b.clone();
        }
        let b = self.had.remove(src).unwrap_or_else(|| Rc::new(rune_kit::markdown::parse(&(self.read)(&format!("{src}\n{}", self.refs)))));
        self.kept.insert(src.to_owned(), b.clone());
        b
    }

    fn block(&self, n: usize) -> Option<Block> {
        self.e.blocks().get(n).copied().filter(|_| n < self.at.len())
    }

    fn soft(&self, n: usize) -> bool {
        self.e.soft_breaks().binary_search(&(n as u32)).is_ok()
    }

    fn span(&self, lines: &Range<usize>) -> Range<usize> {
        self.at[lines.start].start..self.at[lines.end - 1].end
    }

    /// The link being edited, when it is in `raw`.
    fn open_link(&self, raw: &Range<usize>) -> Option<String> {
        let l = self.link.clone().filter(|l| raw.start <= l.start && l.end <= raw.end && !l.is_empty())?;
        self.e.text.get(l).map(str::to_owned)
    }

    /// Lines as they are written, with a mark in the place of the link being edited.
    fn written(&self, lines: &Range<usize>) -> String {
        let src = self.srcs[lines.clone()].join("\n");
        match self.open_link(&self.span(lines)) {
            Some(l) => src.replacen(&l, OPEN_LINK, 1),
            None => src,
        }
    }

    fn lay(&self, kind: Kind, lines: Range<usize>, raw: Range<usize>, inl: &Inline) -> Option<Leaf> {
        let link = self.open_link(&raw);
        align(kind, lines, &self.e.text[raw.clone()], raw.start, inl, self.e.focus, link.as_deref())
    }

    fn push(&mut self, leaf: Leaf) -> usize {
        self.tree.leaves.push(leaf);
        self.tree.leaves.len() - 1
    }

    /// Lines the reader draws, for want of a way to type into what it draws of them.
    fn drawn(&mut self, lines: Range<usize>, src: String, blocks: &[Md]) {
        let raw = self.span(&lines);
        let leaf = self.push(Leaf::plain(Kind::Raw, lines, raw, self.e));
        let edge = |b: Option<&Md>| b.map_or((0.0, 0.0), margins);
        self.tree.nodes.push(Node::Drawn { leaf, src: format!("{src}\n{}", self.refs), margins: (edge(blocks.first()).0, edge(blocks.last()).1) });
    }

    fn page(&mut self) {
        let mut i = 0;
        while let Some(b) = self.block(i) {
            let mut j = i + 1;
            match b {
                Block::Paragraph => {
                    while self.block(j) == Some(Block::Paragraph) && self.soft(j) && self.at[j].start != self.top {
                        j += 1;
                    }
                    self.paragraph(i..j);
                }
                Block::Quote => {
                    while self.block(j) == Some(Block::Quote) {
                        j += 1;
                    }
                    self.quote(i..j);
                }
                Block::Code => j = self.code(i),
                _ => j = self.list(i),
            }
            i = j;
        }
    }

    fn paragraph(&mut self, lines: Range<usize>) {
        let raw = self.span(&lines);
        let text = &self.e.text[raw.clone()];
        let kind = if text.trim().is_empty() { Some(Kind::Para) } else if self.srcs[lines.clone()].iter().all(|l| is_ref(l)) { Some(Kind::Raw) } else { None };
        if let Some(kind) = kind {
            let leaf = self.push(Leaf::plain(kind, lines, raw, self.e));
            self.tree.nodes.push(Node::Text(leaf));
            return;
        }
        let src = self.written(&lines);
        let blocks = self.parse(&src);
        let leaf = match &blocks[..] {
            [Md::Para(inl)] => {
                let lead = text.len() - text.trim_start_matches(' ').len();
                self.lay(Kind::Para, lines.clone(), raw.start + lead..raw.end, inl)
            }
            [Md::Heading(level, inl)] if lines.len() == 1 => head_mark(text).and_then(|(_, n)| self.lay(Kind::Head(*level), lines.clone(), raw.start + n..raw.end, inl)),
            [Md::Table(t)] if lines.len() >= 2 && self.table(&lines, t) => return,
            _ => None,
        };
        match leaf {
            Some(leaf) => {
                let leaf = self.push(leaf);
                self.tree.nodes.push(Node::Text(leaf));
            }
            None => self.drawn(lines, src, &blocks),
        }
    }

    fn table(&mut self, lines: &Range<usize>, t: &rune_kit::markdown::Table) -> bool {
        let had = self.tree.leaves.len();
        let mut rows = Vec::new();
        let written = std::iter::once(lines.start).chain(lines.start + 2..lines.end);
        if lines.len() - 1 != t.rows.len() + 1 {
            return false;
        }
        for (n, (line, drawn)) in written.zip(std::iter::once(&t.head).chain(&t.rows)).enumerate() {
            let at = self.at[line].clone();
            let found = cells(&self.e.text[at.clone()]);
            // the heading says how many cells a row has: more are not shown, and the reader fills up a row with fewer
            if n == 0 && found.len() != t.head.len() {
                return false;
            }
            let mut row = Vec::new();
            for (c, inl) in drawn.iter().enumerate().take(t.head.len()) {
                let Some(r) = found.get(c) else {
                    row.push(None);
                    continue;
                };
                let mut raw = at.start + r.start..at.start + r.end;
                // a space just typed is kept while the caret is behind it
                let next = found.get(c + 1).map_or(at.end, |r| at.start + r.start);
                if self.e.focus > raw.end && self.e.focus < next && self.e.text[raw.end..self.e.focus].bytes().all(|b| b == b' ') {
                    raw.end = self.e.focus;
                }
                let kind = Kind::Cell(n, c);
                let leaf = self.lay(kind, line..line + 1, raw.clone(), inl).unwrap_or_else(|| Leaf::plain(kind, line..line + 1, raw, self.e));
                row.push(Some(self.push(leaf)));
            }
            row.resize(t.head.len(), None);
            rows.push(row);
        }
        if rows.iter().flatten().flatten().next().is_none() {
            self.tree.leaves.truncate(had);
            return false;
        }
        self.tree.nodes.push(Node::Table { align: t.align.clone(), rows });
        true
    }

    /// One fenced block, or lines of code with no fence. Where it ends is given back.
    fn code(&mut self, i: usize) -> usize {
        let line = |n: usize| &self.e.text[self.at[n].clone()];
        let open = md::fence_open(line(i));
        let mut j = i + 1;
        let mut closed = false;
        while self.block(j) == Some(Block::Code) {
            match open {
                Some(o) if md::fence_close(line(j), o) => {
                    closed = true;
                    j += 1;
                    break;
                }
                None if md::fence_open(line(j)).is_some() => break,
                _ => j += 1,
            }
        }
        let within = if open.is_some() { i + 1..j - usize::from(closed) } else { i..j };
        let src = if open.is_some() { self.srcs[i..j].join("\n") } else { format!("````\n{}\n````", self.srcs[i..j].join("\n")) };
        let lang = open.and_then(|_| rich_fence_open(line(i))).and_then(|f| f.2).map(str::to_owned);
        let blocks = self.parse(&src);
        let text = if within.is_empty() { String::new() } else { self.srcs[within.clone()].join("\n") };
        match &blocks[..] {
            // a fence with no line in it has no place for a caret, so it shows as it is written
            [Md::Code(t)] if !within.is_empty() && t.trim_end_matches('\n') == text.trim_end_matches('\n') => {
                let raw = self.span(&within);
                let leaf = self.push(Leaf::plain(Kind::Code, within, raw, self.e));
                self.tree.nodes.push(Node::Code { leaf, lang });
            }
            _ => self.drawn(i..j, src, &blocks),
        }
        j
    }

    fn quote(&mut self, lines: Range<usize>) {
        let src = lines.clone().map(|n| if self.soft(n) { self.srcs[n].clone() } else { format!("> {}", self.srcs[n]) }).collect::<Vec<_>>().join("\n");
        // a line of a quote with nothing in it parts two paragraphs, and any more of them are paragraphs still to be written
        let empty: Vec<bool> = self.at[lines.clone()].iter().map(|l| matches!(self.e.text[l.clone()].trim(), "" | ">")).collect();
        let bare = |n: usize| empty[n - lines.start];
        let mut parts: Vec<Range<usize>> = Vec::new();
        let mut n = lines.start;
        while n < lines.end {
            let from = n;
            if bare(n) {
                while n < lines.end && bare(n) {
                    n += 1;
                }
                let skip = usize::from(from > lines.start);
                parts.extend((from + skip..n).map(|n| n..n + 1));
            } else {
                while n < lines.end && !bare(n) {
                    n += 1;
                }
                parts.push(from..n);
            }
        }
        let blocks = self.parse(&src);
        let inner: Vec<&Inline> = match &blocks[..] {
            [Md::Quote(inner)] => inner.iter().filter_map(|b| if let Md::Para(i) = b { Some(i) } else { None }).collect(),
            _ => Vec::new(),
        };
        let whole = matches!(&blocks[..], [Md::Quote(q)] if q.len() == inner.len());
        let full = parts.iter().filter(|p| !bare(p.start)).count();
        if !whole || full != inner.len() || parts.is_empty() {
            self.drawn(lines.clone(), src, &blocks);
            return;
        }
        let mut inner = inner.into_iter();
        let mut leaves = Vec::new();
        for p in parts {
            let raw = self.span(&p);
            let leaf = if bare(p.start) { None } else { inner.next().and_then(|i| self.lay(Kind::Quote, p.clone(), raw.clone(), i)) };
            leaves.push(leaf.unwrap_or_else(|| Leaf::plain(Kind::Quote, p, raw, self.e)));
        }
        let leaves = leaves.into_iter().map(|l| self.push(l)).collect();
        self.tree.nodes.push(Node::Quote(leaves));
    }

    /// A list, with the paragraphs set in under its items. Where it ends is given back.
    fn list(&mut self, i: usize) -> usize {
        let listed = |b: Option<Block>| b.is_some_and(Block::is_list);
        let mut units: Vec<Unit> = Vec::new();
        let mut plain = true;
        let mut src = String::new();
        let mut counts = [0u32; 4];
        let mut j = i;
        while let Some(b) = self.block(j) {
            let from = j;
            let set_in = self.srcs[j].starts_with("  ") && !self.srcs[j].trim().is_empty();
            if !listed(Some(b)) && !set_in {
                break;
            }
            j += 1;
            if b == Block::Code {
                while self.block(j) == Some(Block::Code) {
                    j += 1;
                }
                plain = false;
            } else {
                while self.soft(j) && self.block(j) == Some(b) {
                    j += 1;
                }
            }
            let lead = match b {
                Block::Bullet(l) => {
                    counts[l as usize + 1..].fill(0);
                    format!("{}- ", "  ".repeat(l as usize))
                }
                Block::Numbered(l) => {
                    counts[l as usize] += 1;
                    counts[l as usize + 1..].fill(0);
                    format!("{}{}. ", "   ".repeat(l as usize), counts[l as usize])
                }
                _ => String::new(),
            };
            if from > i {
                src.push_str(if listed(Some(b)) { "\n" } else { "\n\n" });
            }
            src.push_str(&lead);
            src.push_str(&self.written(&(from..j)));
            units.push(Unit { lines: from..j, item: listed(Some(b)) });
        }
        let blocks = self.parse(&src);
        let had = self.tree.leaves.len();
        let mut next = 0;
        if plain
            && let Some(nodes) = self.items(&blocks, &units, &mut next, false)
            && next == units.len() {
                self.tree.nodes.extend(nodes);
                return j;
            }
        self.tree.leaves.truncate(had);
        if units.iter().all(|u| u.item) {
            let mut next = 0;
            while next < units.len() {
                let node = self.by_level(&units, &mut next);
                self.tree.nodes.push(node);
            }
        } else {
            self.drawn(i..j, src, &blocks);
        }
        j
    }

    /// The lists the parser read, with the lines they came from laid under them in turn.
    fn items(&mut self, blocks: &[Md], units: &[Unit], next: &mut usize, within: bool) -> Option<Vec<Node>> {
        let mut out = Vec::new();
        for b in blocks {
            match b {
                Md::List { start, items } => {
                    let mut got = Vec::new();
                    for item in items {
                        let u = units.get(*next).filter(|u| u.item)?;
                        *next += 1;
                        let raw = self.span(&u.lines);
                        let text = &self.e.text[raw.clone()];
                        let task = task_mark(text);
                        let raw = raw.start + task.map_or(0, |t| t.1)..raw.end;
                        let (words, rest) = match &item[..] {
                            [Md::Para(i), rest @ ..] => (Some(i), rest),
                            rest => (None, rest),
                        };
                        // the parser leaves a box with nothing after it as text
                        let bare = self.e.text[raw.clone()].trim().is_empty();
                        if words.is_none() && !bare {
                            return None;
                        }
                        let leaf = words.filter(|_| !bare).and_then(|i| self.lay(Kind::Item, u.lines.clone(), raw.clone(), i));
                        let leaf = self.push(leaf.unwrap_or_else(|| Leaf::plain(Kind::Item, u.lines.clone(), raw, self.e)));
                        let kids = self.items(rest, units, next, true)?;
                        got.push(Item { leaf, task: task.map(|t| t.0), kids });
                    }
                    out.push(Node::List { start: *start, items: got });
                }
                Md::Para(i) if within => {
                    let u = units.get(*next).filter(|u| !u.item)?;
                    *next += 1;
                    let raw = self.span(&u.lines);
                    let text = &self.e.text[raw.clone()];
                    let lead = text.len() - text.trim_start_matches(' ').len();
                    let leaf = self.lay(Kind::Para, u.lines.clone(), raw.start + lead..raw.end, i)?;
                    out.push(Node::Text(self.push(leaf)));
                }
                _ => return None,
            }
        }
        Some(out)
    }

    /// A list by the levels its lines are kept with: how it is shown while a line of it reads as something else.
    fn by_level(&mut self, units: &[Unit], next: &mut usize) -> Node {
        let of = |r: &Self, n: usize| r.block(units[n].lines.start).unwrap_or_default();
        let level = |b: Block| b.list_level().unwrap_or(0);
        let first = of(self, *next);
        let mut items: Vec<Item> = Vec::new();
        while *next < units.len() {
            let b = of(self, *next);
            if level(b) < level(first) || (level(b) == level(first) && !b.same_kind(first)) {
                break;
            }
            if level(b) > level(first)
                && let Some(n) = items.len().checked_sub(1) {
                    let kid = self.by_level(units, next);
                    items[n].kids.push(kid);
                    continue;
                }
            let lines = units[*next].lines.clone();
            *next += 1;
            let raw = self.span(&lines);
            let task = task_mark(&self.e.text[raw.clone()]);
            let raw = raw.start + task.map_or(0, |t| t.1)..raw.end;
            let blocks = self.parse(&self.written(&lines)[task.map_or(0, |t| t.1)..]);
            let leaf = if let [Md::Para(i)] = &blocks[..] { self.lay(Kind::Item, lines.clone(), raw.clone(), i) } else { None };
            let leaf = self.push(leaf.unwrap_or_else(|| Leaf::plain(Kind::Item, lines, raw, self.e)));
            items.push(Item { leaf, task: task.map(|t| t.0), kids: Vec::new() });
        }
        Node::List { start: matches!(first, Block::Numbered(_)).then_some(1), items }
    }
}

/// Reads the text of a rich field as the blocks it is drawn by. `had` is what was parsed for the
/// text before, and what was parsed for this one is given back.
fn tree(e: &TextEdit, top: usize, link: Option<Range<usize>>, read: &dyn Fn(&str) -> String, had: Map<String, Rc<Vec<Md>>>) -> (Tree, Map<String, Rc<Vec<Md>>>) {
    let mut at = Vec::new();
    let mut from = 0;
    for line in e.text.split('\n') {
        at.push(from..from + line.len());
        from += line.len() + 1;
    }
    let srcs = md::line_sources(&e.text, e.marks(), e.blocks());
    let refs = srcs.iter().enumerate().filter(|(n, l)| e.blocks().get(*n) == Some(&Block::Paragraph) && is_ref(l)).map(|(_, l)| format!("\n{l}\n")).collect();
    let mut r = Reading { e, read, link, had, kept: Map::new(), at, srcs, refs, top, tree: Tree::default() };
    r.page();
    r.tree.cut(top);
    (r.tree, r.kept)
}

impl Tree {
    /// Takes away what is before a place in the text: what a memory page says of itself, which is not read in the page.
    fn cut(&mut self, from: usize) {
        let gone = self.leaves.partition_point(|l| l.raw.start < from);
        // with no words under it there is nowhere else to type
        if gone == 0 || gone == self.leaves.len() {
            return;
        }
        self.leaves.drain(..gone);
        let keep = |i: &mut usize| i.checked_sub(gone).map(|n| *i = n).is_some();
        fn items(list: &mut Vec<Item>, keep: &impl Fn(&mut usize) -> bool) {
            list.retain_mut(|i| keep(&mut i.leaf) && { nodes(&mut i.kids, keep); true });
        }
        fn nodes(list: &mut Vec<Node>, keep: &impl Fn(&mut usize) -> bool) {
            list.retain_mut(|n| match n {
                Node::Text(i) | Node::Code { leaf: i, .. } | Node::Drawn { leaf: i, .. } => keep(i),
                Node::List { items: list, .. } => { items(list, keep); !list.is_empty() }
                Node::Quote(list) => { list.retain_mut(keep); !list.is_empty() }
                Node::Table { rows, .. } => rows.iter_mut().flatten().flatten().all(keep),
            });
        }
        nodes(&mut self.nodes, &keep);
    }
}

/// What the leaves were last made from.
#[derive(PartialEq)]
struct Seen {
    text: String,
    marks: Vec<rune::MarkRange>,
    blocks: Vec<Block>,
    soft: Vec<u32>,
    link: Option<Range<usize>>,
    /// The caret, when it is behind a space: one at the end of a line shows only then.
    blank: Option<usize>,
    names: u64,
}

/// The rich editor's fields, and where the caret is among them.
#[derive(Default)]
pub struct Live {
    seen: Option<Seen>,
    tree: Rc<Tree>,
    had: Map<String, Rc<Vec<Md>>>,
    fields: Vec<TextEdit>,
    /// Stands in for a field that is gone, for whatever still asks for it.
    spare: TextEdit,
    /// The leaf the caret is in.
    at: usize,
    /// The selection in that leaf's field, and in the text, when the two last agreed.
    laid: (usize, usize),
    synced: (usize, usize),
    /// Whether a leaf had the keyboard when last looked at.
    lit: bool,
    /// The leaf the keyboard is still in while it is on its way to another.
    leaving: Option<usize>,
    /// How wide the caret's leaf is set, and how.
    wide: f32,
    /// How wide those before and after it are.
    beside: [f32; 2],
    style: Option<rune::TextStyle>,
    /// A page opened part of the way down waits here for its first leaf in sight, to put the caret in.
    seek: Option<Option<usize>>,
}

/// In the place of a leaf the keyboard is on its way from, when that leaf is no more.
const GONE: usize = usize::MAX;

fn leaf_key(i: usize) -> String {
    format!("page-leaf-{i}")
}

/// The key of the field that has the caret, to ask for the keyboard by.
pub fn field(s: &App) -> String {
    if !(s.editing && s.rich) {
        return FIELD.to_owned();
    }
    refresh(s);
    let l = s.live.borrow();
    if l.seek.is_some() {
        // not settled yet: `sync` asks again when it is
        return "page-leaf".to_owned();
    }
    leaf_key(l.at)
}

/// Has the page opened with the caret in what is in sight, and not scrolled to its top.
pub fn seek(s: &mut App) {
    *s.live.get_mut() = Live { seek: Some(None), ..Live::default() };
}

fn names_seen(s: &App) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (&s.names, &s.other.1, dnames_hash(&s.dnames), s.tlon_groups_rev, s.memory, s.remote.is_some()).hash(&mut h);
    h.finish()
}

/// Makes the leaves again when the text is not what they were made from, and puts the caret where the text has it.
fn refresh(s: &App) {
    let l = &mut *s.live.borrow_mut();
    let e = &s.edit;
    let link = s.link_open.and_then(|o| Some(o.start..o.end(e.text.len())?));
    let blank = e.text.get(..e.focus).is_some_and(|t| t.ends_with([' ', '\t'])).then_some(e.focus);
    let names = names_seen(s);
    let same = l.seen.as_ref().is_some_and(|x| x.text == e.text && x.names == names && x.link == link && x.blank == blank && x.blocks == e.blocks() && x.soft == e.soft_breaks() && x.marks == e.marks());
    if !same {
        let had = if l.seen.as_ref().is_some_and(|x| x.names == names) { std::mem::take(&mut l.had) } else { Map::new() };
        let top = if is_memory_doc(s) { e.text.len() - know_body_without_frontmatter(&e.text).len() } else { 0 };
        let (made, had) = tree(e, top, link.clone(), &|b| reader_src(b, s), had);
        l.had = had;
        let held = l.fields.iter().any(|f| f.focused);
        l.fields.resize_with(made.leaves.len(), TextEdit::default);
        for (f, leaf) in l.fields.iter_mut().zip(&made.leaves) {
            if f.text != leaf.shown {
                let on = f.focused;
                *f = TextEdit::new(leaf.shown.as_str());
                f.focused = on;
            }
        }
        // the one with the keyboard went, as when an undo takes a line away: the caret's is to have it
        if held && !l.fields.iter().any(|f| f.focused) {
            l.leaving = Some(GONE);
        }
        l.tree = Rc::new(made);
        l.seen = Some(Seen { text: e.text.clone(), marks: e.marks().to_vec(), blocks: e.blocks().to_vec(), soft: e.soft_breaks().to_vec(), link, blank, names });
    }
    let sel = (e.anchor, e.focus);
    if (same && sel == l.synced) || l.tree.leaves.is_empty() {
        return;
    }
    l.synced = sel;
    let leaves = &l.tree.leaves;
    let within = |i: usize, r: usize| leaves.get(i).is_some_and(|x| x.raw.start <= r && r <= x.raw.end);
    let was = l.at;
    let all = e.range() == (0, e.text.len()) && !e.text.is_empty();
    if !within(was, e.focus) && !(all && was < leaves.len()) {
        l.at = leaves.partition_point(|x| x.raw.end < e.focus).min(leaves.len() - 1);
    }
    let (leaf, f) = (&leaves[l.at], &mut l.fields[l.at]);
    if (span_of(leaf, f.anchor, f.focus), l.at) != (sel, was) {
        if within(l.at, e.anchor) && within(l.at, e.focus) {
            f.set_selection(leaf.place_of(e.anchor), leaf.place_of(e.focus));
        } else {
            f.set_caret(leaf.place_of(e.focus));
        }
    }
    l.laid = (f.anchor, f.focus);
    let on = l.fields.iter().position(|f| f.focused);
    l.leaving = match on {
        Some(i) => Some(i).filter(|i| *i != l.at),
        None => l.leaving.filter(|i| *i == GONE),
    };
}

/// A selection in a leaf's field, in the text.
fn span_of(leaf: &Leaf, anchor: usize, focus: usize) -> (usize, usize) {
    let n = leaf.shown.len();
    let (a, f) = (anchor.min(n), focus.min(n));
    match a.cmp(&f) {
        std::cmp::Ordering::Equal => (leaf.ends[a], leaf.ends[a]),
        std::cmp::Ordering::Less => (leaf.starts[a], leaf.ends[f]),
        std::cmp::Ordering::Greater => (leaf.ends[a], leaf.starts[f]),
    }
}

/// Brings the text up to the field that is being typed in: what was typed there, or where the caret was put.
pub fn pull(s: &mut App) {
    refresh(s);
    let l = s.live.get_mut();
    let leaving = l.leaving;
    let Some(i) = l.fields.iter().enumerate().position(|(i, f)| f.focused && Some(i) != leaving) else { return };
    // the one left may have gone from the page before it could be told
    if let Some(was) = l.leaving.take().and_then(|i| l.fields.get_mut(i)) {
        was.focused = false;
    }
    let f = &l.fields[i];
    if f.text != l.tree.leaves[i].shown {
        apply(s, i);
        refresh(s);
        return;
    }
    let sel = (f.anchor, f.focus);
    if i == l.at && sel == l.laid {
        return;
    }
    let (a, b) = span_of(&l.tree.leaves[i], sel.0, sel.1);
    (l.at, l.laid, l.synced) = (i, sel, (a, b));
    if (s.edit.anchor, s.edit.focus) != (a, b) {
        s.edit.set_selection(a, b);
    }
}

/// Puts what was typed in a leaf's field into the text.
fn apply(s: &mut App, i: usize) {
    let l = s.live.get_mut();
    let leaf = l.tree.leaves[i].clone();
    let (old, new, caret) = (leaf.shown.as_str(), l.fields[i].text.clone(), l.fields[i].focus);
    let shared = |a: &mut dyn Iterator<Item = (char, char)>, most: usize| {
        let mut n = 0;
        for (x, y) in a {
            if x != y || n + x.len_utf8() > most {
                break;
            }
            n += x.len_utf8();
        }
        n
    };
    let tail = shared(&mut old.chars().rev().zip(new.chars().rev()), new.len() - caret);
    let head = shared(&mut old.chars().zip(new.chars()), old.len().min(new.len()) - tail);
    let (a, b) = (head, old.len() - tail);
    let mut put = new[head..new.len() - tail].to_owned();
    if matches!(leaf.kind, Kind::Cell(..)) {
        put = cell_text(&put);
    }
        let (mut from, mut to) = if a == b { (leaf.ends[a], leaf.ends[a]) } else { (leaf.starts[a], leaf.ends[b]) };
    let e = &mut s.edit;
    if matches!(leaf.kind, Kind::Cell(..)) && !put.is_empty() {
        // a backslash of the text's own next to the one that keeps a bar would undo it: it is kept by one too
        let odd = |t: &str| (t.len() - t.trim_end_matches('\\').len()) % 2 == 1;
        if put.starts_with("\\|") && odd(&e.text[leaf.raw.start..from]) {
            put.insert(0, '\\');
        }
        if odd(&put) && e.text[to..].starts_with('\\') {
            put.push('\\');
        }
    }
    // a link to a page is shown by a name: a change to a part of the name gives the link that name
    let cut = |n: &&Range<usize>| if a == b { n.start < a && a < n.end } else { (n.start < a && a < n.end) || (n.start < b && b < n.end) };
    let hit: Vec<&Range<usize>> = leaf.names.iter().filter(cut).collect();
    if !hit.is_empty() {
        let mut out = String::new();
        let within = hit.len() == 1 && hit[0].start <= a && b <= hit[0].end;
        for (n, name) in hit.iter().enumerate() {
            let (x, y) = (leaf.starts[name.start], leaf.ends[name.end]);
            (from, to) = (from.min(x), to.max(y));
            let label = if within {
                format!("{}{put}{}", &old[name.start..a], &old[b..name.end])
            } else if name.start < a {
                old[name.start..a.min(name.end)].to_owned()
            } else {
                old[b.max(name.start)..name.end].to_owned()
            };
            let label: String = label.chars().filter(|c| !matches!(c, '[' | ']' | '|' | '\n')).collect();
            let inner = e.text[x..y].trim_start_matches("[[").trim_end_matches("]]");
            let path = inner.split('|').next().unwrap_or(inner);
            let linked = if label.trim().is_empty() { String::new() } else { format!("[[{path}|{label}]]") };
            if n == 0 && !within && name.start >= a {
                out.push_str(&put);
            }
            out.push_str(&linked);
            if n == 0 && !within && name.start < a {
                out.push_str(&put);
            }
        }
        put = out;
    } else if put.is_empty() {
        // with all that two marks held gone, the marks go too
        let (g, h) = (&e.text[leaf.ends[a]..leaf.starts[a]], &e.text[leaf.ends[b]..leaf.starts[b]]);
        if !g.is_empty() && g.chars().rev().eq(h.chars()) && g.chars().all(|c| matches!(c, '*' | '_' | '~' | '`')) {
            (from, to) = (leaf.ends[a], leaf.starts[b]);
        }
    }
    let one = |t: &str| t.chars().count() == 1;
    let erased = put.is_empty() && to > from && one(&e.text[from..to]) && caret == a;
    let place = if from == to { (from, from) } else if erased { (to, to) } else { (from, to) };
    if (e.anchor, e.focus) != place {
        e.set_selection(place.0, place.1);
    }
    if erased && !e.text[..to].ends_with('\n') {
        e.key(&KeyEvent { key: Key::Backspace, mods: rune::Mods::default() }, None);
    } else if put.is_empty() {
        e.insert("");
    } else {
        e.key(&KeyEvent { key: Key::Text(put.clone()), mods: rune::Mods::default() }, None);
    }
    // a mark on a line of its own reads as an empty list or quote already, and shows as written
    if put == " " && (leaf.kind == Kind::Para || leaf.kind == Kind::Raw && leaf.lines.len() == 1) {
        begin_block(e);
    }
}

/// What may be kept in a table's cell of a text: no line's end, and a bar only behind a backslash.
fn cell_text(t: &str) -> String {
    t.replace("\r\n", " ").replace(['\n', '\r'], " ").replace('|', "\\|")
}

/// A paragraph whose start was just typed as a list's or a quote's is one.
fn begin_block(e: &mut TextEdit) {
    let line = e.line_range(e.line_of_byte(e.focus));
    let block = match &e.text[line.start..e.focus] {
        "- " | "* " | "+ " => Block::Bullet(0),
        "1. " | "1) " => Block::Numbered(0),
        "> " => Block::Quote,
        _ => return,
    };
    let caret = e.focus;
    e.undo_group(|e| {
        e.set_selection(line.start, caret);
        e.insert("");
        e.set_block(block);
    });
}

/// Ends the caret's line: a new one of this block begins there, with what was selected gone.
fn split(e: &mut TextEdit, block: Block, with: &str) {
    e.undo_group(|e| {
        let (mut a, mut b) = e.range();
        // a line that ended here within a paragraph gives up its end for the new one
        let soft = |e: &TextEdit, at: usize| e.soft_breaks().binary_search(&(e.line_of_byte(at) as u32)).is_ok();
        if e.text[b..].starts_with('\n') && soft(e, b + 1) {
            b += 1;
        } else if e.text[..a].ends_with('\n') && soft(e, a) {
            a -= 1;
        }
        if e.text[..a].ends_with('\\') && b > a {
            a -= 1;
        }
        e.set_selection(a, b);
        e.insert("\n");
        e.set_block(block);
        if !with.is_empty() {
            e.insert(with);
        }
    });
}

/// Adds a line within the caret's paragraph.
fn soft_line(e: &mut TextEdit, with: &str) {
    e.key(&KeyEvent { key: Key::Enter, mods: rune::Mods { shift: true, ..Default::default() } }, None);
    e.insert(with);
}

fn cut(e: &mut TextEdit, r: Range<usize>) {
    e.set_selection(r.start, r.end);
    e.insert("");
}

/// Does something to every line of a leaf at once, with the caret left where it was.
fn on_lines(e: &mut TextEdit, lines: &Range<usize>, f: impl FnOnce(&mut TextEdit)) {
    let was = (e.anchor, e.focus);
    e.undo_group(|e| {
        e.set_selection(e.line_range(lines.start).start, e.line_range(lines.end - 1).end);
        f(e);
        e.set_selection(was.0, was.1);
    });
}

/// The row and column of a cell's neighbours: the leaf `down` rows and `along` columns from it.
fn beside(tree: &Tree, at: usize, down: isize) -> Option<usize> {
    let (rows, r, c) = grid(tree, at)?;
    rows.get(r.checked_add_signed(down)?)?.get(c).copied().flatten()
}

/// A table's cells, by the leaf each is. A row may be short of some.
type Rows = Vec<Vec<Option<usize>>>;

/// The table a leaf is a cell of, and where in it.
fn grid(tree: &Tree, at: usize) -> Option<(&Rows, usize, usize)> {
    let Kind::Cell(r, c) = tree.leaves.get(at)?.kind else { return None };
    tree.nodes.iter().find_map(|n| match n {
        Node::Table { rows, .. } if rows.get(r).and_then(|x| x.get(c)) == Some(&Some(at)) => Some((rows, r, c)),
        _ => None,
    })
}

/// The first and last leaf of a table.
fn ends_of(rows: &[Vec<Option<usize>>]) -> Option<(usize, usize)> {
    let mut all = rows.iter().flatten().flatten().copied();
    let first = all.next()?;
    Some((first, all.last().unwrap_or(first)))
}

/// Adds a row under a table, with the caret in its first cell.
fn add_row(e: &mut TextEdit, tree: &Tree, last: usize, width: usize) {
    let line = tree.leaves[last].lines.end - 1;
    // the rule under a heading with no rows yet comes before the first
    let line = if matches!(tree.leaves[last].kind, Kind::Cell(0, _)) { line + 1 } else { line };
    e.undo_group(|e| {
        let end = e.line_range(line).end;
        e.set_caret(end);
        soft_line(e, &format!("|{}", "  |".repeat(width)));
        e.set_caret(end + 3);
    });
}

fn has_offers(s: &App) -> bool {
    link_offers(s).is_some()
}

/// A leaf's text as it is wrapped, to go up and down in.
struct Lines<'a> {
    text: &'a str,
    style: rune::TextStyle,
    wide: f32,
}

impl Lines<'_> {
    /// How far down the line that holds a place ends. The word it is in may be what begins the line.
    fn down(&self, p: usize) -> f32 {
        let p = p.min(self.text.len());
        let to = self.text[p..].find([' ', '\n']).map_or(self.text.len(), |n| p + n);
        let high = |t: &str| rune::text::measure_with(t, &[], self.style, (self.wide > 0.0).then_some(self.wide), rune::text::RichLayoutOptions::new().wrap_anywhere()).1;
        let t = &self.text[..to];
        // a line begun by the last character has no height of its own yet
        if t.is_empty() || t.ends_with('\n') { high(&format!("{t}x")) } else { high(t) }
    }

    fn same(&self, p: usize, q: usize) -> bool {
        (self.down(p) - self.down(q)).abs() < self.style.line_height * 0.5
    }

    /// Where the line that holds a place begins.
    fn from(&self, p: usize) -> usize {
        let all: Vec<usize> = self.text.char_indices().map(|c| c.0).filter(|q| *q < p).collect();
        all.get(all.partition_point(|q| !self.same(*q, p))).copied().unwrap_or(p)
    }

    fn across(&self, p: usize) -> f32 {
        rune::text::measure(&self.text[self.from(p)..p], &[], self.style, None).0
    }

    /// The place across the line that begins at `from` which is nearest to `x`.
    fn near(&self, from: usize, x: f32) -> usize {
        let mut best = (x, from);
        for (n, c) in self.text[from..].char_indices() {
            let to = from + n + c.len_utf8();
            if c == '\n' || !self.same(to, from) {
                break;
            }
            let w = rune::text::measure(&self.text[from..to], &[], self.style, None).0;
            if (w - x).abs() < best.0 {
                best = ((w - x).abs(), to);
            }
            if w > x {
                break;
            }
        }
        best.1
    }
}

/// How a leaf's text is set.
fn face(k: &Kit, read_font: &str, kind: Kind) -> rune::TextStyle {
    let mut body = rune::TextStyle { line_height: 23.5, ..k.ty.body };
    if let Some(fam) = read_family(read_font) {
        body.family = fam;
    }
    let head = |size: f32, line: f32| rune::TextStyle { size, weight: 650.0, line_height: line, ..body };
    match kind {
        Kind::Head(1) => head(28.0, 36.0),
        Kind::Head(2) => head(22.0, 30.0),
        Kind::Head(3) => head(18.0, 25.0),
        Kind::Head(_) => head(15.5, 22.0),
        Kind::Code | Kind::Raw => rune::TextStyle { size: 13.0, line_height: 20.0, ..k.ty.mono },
        Kind::Cell(0, _) => rune::TextStyle { weight: 670.0, ..body },
        _ => body,
    }
}

/// A key pressed in a leaf. True when it is done with here.
fn key(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    pull(s);
    if s.live.get_mut().tree.leaves.is_empty() {
        return false;
    }
    // the keyboard is still on its way from the leaf this came to: it is meant for the one the caret is in
    let away = s.live.get_mut().leaving.is_some();
    let done = act(s, ev) || (away && matches!(ev.key, Key::Text(_) | Key::Backspace | Key::Delete) && {
        s.edit.key(ev, None);
        true
    });
    if done || away {
        settle(s, tx);
    }
    // to the clipboard goes what is selected in the text, with its marks
    if let Some(c) = ev.edit_command().filter(|c| matches!(c, 'c' | 'x')) {
        if s.edit.anchor != s.edit.focus {
            tx.copy_rich(rune::ClipboardContent::new(s.edit.selected()).with_html(s.edit.selected_html()));
            if c == 'x' {
                s.edit.insert("");
                settle(s, tx);
            }
        }
        return true;
    }
    done
}

/// Shows what was done to the text, and has the keyboard follow the caret.
pub fn settle(s: &mut App, tx: &mut Tx) {
    refresh(s);
    let l = s.live.get_mut();
    if l.leaving.is_some() {
        tx.focus_when_shown(leaf_key(l.at), false);
        tx.scroll_into_view(leaf_key(l.at));
    }
}

fn act(s: &mut App, ev: &KeyEvent) -> bool {
    if (has_offers(s) || ['b', 'i', 'k'].iter().any(|c| ev.is_command(*c))) && !(ev.key == Key::Enter && !has_offers(s)) && editor_key_rich(s, ev) {
        return true;
    }
    let tree = s.live.get_mut().tree.clone();
    let (a, b) = s.edit.range();
    let l = s.live.get_mut();
    let at = l.at;
    let leaf = &tree.leaves[at];
    let (sel_a, sel_b) = (l.laid.0.min(l.laid.1), l.laid.0.max(l.laid.1));
    let wide = a != b && (a < leaf.raw.start || b > leaf.raw.end);
    match ev.edit_command() {
        Some('z' | 'y') => {
            s.edit.key(ev, None);
            return true;
        }
        Some('a') => {
            if !wide && (sel_a, sel_b) != (0, leaf.shown.len()) {
                return false;
            }
            let n = s.edit.text.len();
            let from = s.edit.line_range(tree.leaves[0].lines.start).start;
            s.edit.set_selection(from, n);
            return true;
        }
        _ => {}
    }
    let step = match ev.key {
        Key::Left | Key::Up => Some(at.checked_sub(1)),
        Key::Right | Key::Down => Some(Some(at + 1).filter(|n| *n < tree.leaves.len())),
        _ => None,
    };
    let word = ev.mods.ctrl || ev.mods.alt || ev.mods.cmd;
    if wide {
        match &ev.key {
            Key::Text(_) | Key::Backspace | Key::Delete => {
                s.edit.undo_group(|e| {
                    e.key(ev, None);
                    if e.text.is_empty() {
                        e.set_block(Block::Paragraph);
                    }
                });
            }
            Key::Enter => split(&mut s.edit, Block::Paragraph, ""),
            Key::Tab => {
                s.edit.key(ev, None);
            }
            Key::Left | Key::Right | Key::Up | Key::Down if ev.mods.shift => {
                let back = matches!(ev.key, Key::Left | Key::Up);
                let p = leaf.place_of(s.edit.focus);
                let to = match ev.key {
                    Key::Left if p > 0 => leaf.ends[leaf.shown.floor_char_boundary(p - 1)],
                    Key::Right if p < leaf.shown.len() => leaf.ends[leaf.shown.ceil_char_boundary(p + 1)],
                    _ => match step.flatten() {
                        Some(n) if back => if ev.key == Key::Up { tree.leaves[n].raw.start } else { tree.leaves[n].raw.end },
                        Some(n) => if ev.key == Key::Down { tree.leaves[n].raw.end } else { tree.leaves[n].raw.start },
                        None if back => leaf.raw.start,
                        None => leaf.raw.end,
                    },
                };
                let from = s.edit.anchor;
                s.edit.set_selection(from, to);
            }
            Key::Left | Key::Up => s.edit.set_caret(a),
            Key::Right | Key::Down => s.edit.set_caret(b),
            _ => return false,
        }
        return true;
    }
    if let Some(next) = step {
        let collapsed = sel_a == sel_b;
        let edge = match ev.key {
            Key::Left => l.laid.1 == 0,
            Key::Right => l.laid.1 == leaf.shown.len(),
            _ => {
                l.style.is_none_or(|style| {
                    let lines = Lines { text: &leaf.shown, style, wide: l.wide };
                    lines.same(l.laid.1.min(leaf.shown.len()), if ev.key == Key::Up { 0 } else { leaf.shown.len() })
                })
            }
        };
        if !edge || word || !(collapsed || ev.mods.shift) {
            return false;
        }
        if ev.mods.shift {
            let Some(n) = next.map(|n| &tree.leaves[n]) else { return false };
            let to = match ev.key {
                Key::Up => n.raw.start,
                Key::Left => n.raw.end,
                Key::Down => n.raw.end,
                _ => n.raw.start,
            };
            let from = s.edit.anchor;
            s.edit.set_selection(from, to);
            return true;
        }
        // up and down go by rows in a table, and out of it at its ends
        let next = match (ev.key == Key::Up, ev.key == Key::Down, grid(&tree, at)) {
            (up, down, Some((rows, ..))) if up || down => match beside(&tree, at, if up { -1 } else { 1 }) {
                Some(n) => Some(n),
                None => {
                    let (first, last) = ends_of(rows).unwrap_or((at, at));
                    if up { first.checked_sub(1) } else { Some(last + 1).filter(|n| *n < tree.leaves.len()) }
                }
            },
            _ => next,
        };
        let across = l.style.filter(|_| matches!(ev.key, Key::Up | Key::Down)).map(|style| (Lines { text: &leaf.shown, style, wide: l.wide }.across(l.laid.1.min(leaf.shown.len())), l.beside));
        return match next {
            Some(n) if across.is_some() => {
                let (x, wide) = across.unwrap_or_default();
                let up = ev.key == Key::Up;
                let n = &tree.leaves[n];
                let lines = Lines { text: &n.shown, style: face(&Kit::neutral(true), &s.prefs.read_font, n.kind), wide: wide[usize::from(!up)] };
                let from = if up { lines.from(n.shown.len()) } else { 0 };
                let to = n.to_raw(lines.near(from, x));
                s.edit.set_caret(to);
                true
            }
            Some(n) => {
                let n = &tree.leaves[n];
                s.edit.set_caret(if matches!(ev.key, Key::Left | Key::Up) { n.raw.end } else { n.raw.start });
                true
            }
            // a page that ends in something with an end of its own gets a paragraph under it
            None if matches!(ev.key, Key::Down | Key::Right) && matches!(leaf.kind, Kind::Code | Kind::Quote | Kind::Cell(..) | Kind::Raw) => {
                let n = s.edit.text.len();
                s.edit.set_caret(n);
                split(&mut s.edit, Block::Paragraph, "");
                true
            }
            None => false,
        };
    }
    match ev.key {
        Key::Home | Key::End if ev.mods.ctrl && !ev.mods.shift && !cfg!(target_os = "macos") => {
            let to = if ev.key == Key::Home { tree.leaves[0].raw.start } else { tree.leaves[tree.leaves.len() - 1].raw.end };
            s.edit.set_caret(to);
            true
        }
        // the tick box by keyboard. Alt+Enter is Enter
        Key::Enter if (ev.mods.ctrl || ev.mods.cmd) && !ev.mods.alt && !ev.mods.shift && leaf.kind == Kind::Item => {
            tick(s, at);
            true
        }
        Key::Enter if !ev.mods.ctrl && !ev.mods.cmd => {
            enter(&mut s.edit, &tree, at, ev.mods.shift);
            true
        }
        Key::Backspace if sel_a == sel_b && sel_a == 0 && !ev.mods.shift => {
            rub_back(&mut s.edit, &tree, at);
            true
        }
        Key::Delete if sel_a == sel_b && sel_a == leaf.shown.len() && !ev.mods.shift => {
            rub_forward(&mut s.edit, &tree, at);
            true
        }
        Key::Tab if !word => match leaf.kind {
            Kind::Cell(..) => {
                let Some((rows, ..)) = grid(&tree, at) else { return false };
                let (first, last) = ends_of(rows).unwrap_or((at, at));
                if ev.mods.shift {
                    if at == first {
                        return false;
                    }
                    s.edit.set_caret(tree.leaves[at - 1].raw.end);
                } else if at == last {
                    add_row(&mut s.edit, &tree, last, rows[0].len());
                } else {
                    s.edit.set_caret(tree.leaves[at + 1].raw.end);
                }
                true
            }
            Kind::Item => {
                on_lines(&mut s.edit, &leaf.lines, |e| {
                    if ev.mods.shift { e.outdent_list() } else { e.indent_list() };
                });
                true
            }
            Kind::Code if !ev.mods.shift => {
                s.edit.insert("\t");
                true
            }
            _ => false,
        },
        _ => false,
    }
}

/// The formatting keys and those of the link list, which the source editor has too.
fn editor_key_rich(s: &mut App, ev: &KeyEvent) -> bool {
    // ponytail: `editor_key` takes no use of the event's effects, so it is asked with an idle one
    let mut tx = Tx::default();
    editor_key(s, ev, &mut tx)
}

fn enter(e: &mut TextEdit, tree: &Tree, at: usize, soft: bool) {
    let leaf = &tree.leaves[at];
    let first = e.line_range(leaf.lines.start);
    let block = e.blocks().get(leaf.lines.start).copied().unwrap_or_default();
    let empty = leaf.shown.trim().is_empty();
    if soft && !matches!(leaf.kind, Kind::Code | Kind::Cell(..) | Kind::Head(_)) {
        // a break the reader shows is one with a backslash before it
        e.undo_group(|e| {
            if leaf.kind != Kind::Raw {
                e.insert("\\");
            }
            soft_line(e, "");
        });
        return;
    }
    match leaf.kind {
        Kind::Cell(..) => {
            let Some((rows, ..)) = grid(tree, at) else { return };
            match beside(tree, at, 1) {
                Some(n) => e.set_caret(tree.leaves[n].raw.end),
                None => {
                    let last = ends_of(rows).map_or(at, |r| r.1);
                    add_row(e, tree, last, rows[0].len());
                }
            }
        }
        Kind::Code => split_code(e),
        Kind::Head(_) => {
            // at a heading's start the line comes in above it
            if e.anchor == e.focus && e.focus == leaf.raw.start && !empty {
                e.undo_group(|e| {
                    e.set_caret(first.start);
                    e.insert("\n");
                    e.set_caret(leaf.raw.start + 1);
                });
            } else {
                split(e, Block::Paragraph, "");
            }
        }
        Kind::Item if empty => e.undo_group(|e| {
            cut(e, first);
            e.set_block(Block::Paragraph);
        }),
        Kind::Item => {
            let task = task_mark(&e.text[first]).is_some();
            split(e, block, if task { "[ ] " } else { "" });
        }
        Kind::Quote if empty => {
            // out of the quote, with the empty lines round it that parted its paragraphs
            let bare = |e: &TextEdit, n: usize| n < e.blocks().len() && e.blocks()[n] == Block::Quote && matches!(e.text[e.line_range(n)].trim(), "" | ">");
            let n = leaf.lines.start;
            e.undo_group(|e| {
                if bare(e, n + 1) {
                    let next = e.line_range(n + 1);
                    cut(e, first.end..next.end);
                }
                if n > 0 && bare(e, n - 1) {
                    let last = e.line_range(n - 1);
                    cut(e, last.start..first.end);
                } else {
                    cut(e, first);
                }
                e.set_block(Block::Paragraph);
            });
        }
        Kind::Quote => e.undo_group(|e| {
            split(e, Block::Quote, "");
            split(e, Block::Quote, "");
        }),
        Kind::Para | Kind::Raw => {
            // a fence typed out begins a block of code, and its end is put in for it
            let line = e.line_range(e.line_of_byte(e.focus));
            if e.anchor == e.focus
                && e.focus == line.end
                && block == Block::Paragraph
                && let Some((ch, n, _)) = rich_fence_open(&e.text[line.clone()]) {
                    let close = String::from(char::from(ch)).repeat(n);
                    e.undo_group(|e| {
                        e.set_block(Block::Code);
                        e.insert(&format!("\n\n{close}"));
                        e.set_selection(line.start, line.end + 2 + close.len());
                        e.set_block(Block::Code);
                        e.set_caret(line.end + 1);
                    });
                    return;
                }
            split(e, block, "");
        }
    }
}

fn split_code(e: &mut TextEdit) {
    e.undo_group(|e| {
        e.insert("\n");
        e.set_block(Block::Code);
    });
}

/// The lines of a block of code with its fences, from a leaf in it.
fn fenced(e: &TextEdit, leaf: &Leaf) -> Range<usize> {
    let code = |n: usize| e.blocks().get(n) == Some(&Block::Code);
    let (mut from, mut to) = (leaf.lines.start, leaf.lines.end);
    if from > 0
        && code(from - 1)
        && let Some(open) = md::fence_open(&e.text[e.line_range(from - 1)]) {
            from -= 1;
            if code(to) && md::fence_close(&e.text[e.line_range(to)], open) {
                to += 1;
            }
        }
    from..to
}

/// Code is made paragraphs again, its fences gone.
fn uncode(e: &mut TextEdit, leaf: &Leaf) {
    let lines = fenced(e, leaf);
    let inner = e.text[leaf.raw.clone()].to_owned();
    e.undo_group(|e| {
        e.set_selection(e.line_range(lines.start).start, e.line_range(lines.end - 1).end);
        let from = e.range().0;
        e.insert(&inner);
        e.set_selection(from, from + inner.len());
        e.set_block(Block::Paragraph);
        e.set_caret(from + inner.len());
    });
}

/// Backspace at a leaf's start.
fn rub_back(e: &mut TextEdit, tree: &Tree, at: usize) {
    let leaf = &tree.leaves[at];
    let line = e.line_range(leaf.lines.start);
    match leaf.kind {
        // the block's own mark goes first
        Kind::Head(_) => cut(e, line.start..leaf.raw.start),
        Kind::Item if line.start < leaf.raw.start => cut(e, line.start..leaf.raw.start),
        Kind::Item => {
            let to = match e.current_block() {
                b if b.list_level().is_some_and(|l| l > 0) => b.with_level(b.list_level().unwrap_or(1) - 1),
                _ => Block::Paragraph,
            };
            on_lines(e, &leaf.lines, |e| e.set_block(to));
        }
        Kind::Code => {
            if leaf.shown.is_empty() {
                uncode(e, leaf);
            }
        }
        Kind::Cell(..) => {
            // a table with nothing in it goes at a Backspace in its first cell
            if let Some((rows, 0, 0)) = grid(tree, at)
                && let Some((first, last)) = ends_of(rows)
                && tree.leaves[first..=last].iter().all(|l| l.shown.trim().is_empty()) {
                    let end = tree.leaves[last].lines.end.max(leaf.lines.start + 2);
                    let end = e.line_range(end - 1).end;
                    cut(e, line.start..end);
                }
        }
        Kind::Quote if at == 0 || tree.leaves[at - 1].kind != Kind::Quote || !e.blocks()[tree.leaves[at - 1].lines.start..leaf.lines.start].iter().all(|b| *b == Block::Quote) => {
            let n = leaf.lines.end;
            let parted = e.blocks().get(n) == Some(&Block::Quote) && matches!(e.text[e.line_range(n)].trim(), "" | ">");
            e.undo_group(|e| {
                on_lines(e, &leaf.lines, |e| e.set_block(Block::Paragraph));
                if parted {
                    let (caret, r) = (e.focus, e.line_range(n));
                    cut(e, r.start - 1..r.end);
                    e.set_caret(caret);
                }
            });
        }
        Kind::Para | Kind::Quote | Kind::Raw => {
            let Some(prev) = at.checked_sub(1).map(|n| &tree.leaves[n]) else { return };
            match prev.kind {
                Kind::Code | Kind::Cell(..) | Kind::Raw => {
                    if leaf.shown.is_empty() && line.start > 0 {
                        cut(e, line.start - 1..line.end);
                    }
                    e.set_caret(prev.raw.end);
                }
                _ => cut(e, prev.raw.end..leaf.raw.start),
            }
        }
    }
}

/// Delete at a leaf's end: what the next one's Backspace would do.
fn rub_forward(e: &mut TextEdit, tree: &Tree, at: usize) {
    let leaf = &tree.leaves[at];
    let Some(next) = tree.leaves.get(at + 1) else { return };
    let apart = |k: Kind| matches!(k, Kind::Code | Kind::Cell(..) | Kind::Raw);
    if matches!(leaf.kind, Kind::Code | Kind::Cell(..)) {
        return;
    }
    if apart(next.kind) {
        let line = e.line_range(leaf.lines.start);
        if leaf.shown.is_empty() && leaf.kind == Kind::Para {
            let start = next.raw.start - (line.end + 1 - line.start);
            cut(e, line.start..line.end + 1);
            e.set_caret(start);
        } else {
            e.set_caret(next.raw.start);
        }
    } else {
        cut(e, leaf.raw.end..next.raw.start);
    }
}

fn paste(s: &mut App, content: &rune::ClipboardContent, tx: &mut Tx) -> bool {
    pull(s);
    let (a, b) = s.edit.range();
    let l = s.live.get_mut();
    let Some(kind) = l.tree.leaves.get(l.at).map(|x| x.kind) else { return false };
    let within = l.tree.leaves[l.at].raw.start <= a && b <= l.tree.leaves[l.at].raw.end;
    let plain = content.text();
    match kind {
        Kind::Cell(..) if within => s.edit.insert(&cell_text(plain.trim_end())),
        Kind::Code if within => s.edit.undo_group(|e| {
            let from = e.range().0;
            e.insert(&plain.replace("\r\n", "\n"));
            let to = e.focus;
            e.set_selection(from, to);
            e.set_block(Block::Code);
            e.set_caret(to);
        }),
        _ => match content.html() {
            Some(html) => {
                s.edit.paste_html(html, plain);
            }
            None => {
                s.edit.paste(plain);
            }
        },
    }
    settle(s, tx);
    true
}

/// What a button of the strip does to the caret's block.
#[derive(Clone, Copy, PartialEq)]
pub enum Shape {
    Head(usize),
    Bullet,
    Numbered,
    Task,
    Quote,
    Code,
    Table,
}

/// The shape of the block the caret is in.
pub fn shape(s: &App) -> Option<Shape> {
    refresh(s);
    let l = s.live.borrow();
    let leaf = l.tree.leaves.get(l.at)?;
    Some(match leaf.kind {
        Kind::Head(n) => Shape::Head(n.into()),
        Kind::Quote => Shape::Quote,
        Kind::Code => Shape::Code,
        Kind::Cell(..) => Shape::Table,
        Kind::Item if s.edit.line_range(leaf.lines.start).start < leaf.raw.start => Shape::Task,
        Kind::Item => match s.edit.blocks().get(leaf.lines.start) {
            Some(Block::Numbered(_)) => Shape::Numbered,
            _ => Shape::Bullet,
        },
        Kind::Para | Kind::Raw => return None,
    })
}

/// Gives the caret's block a shape, or makes it a paragraph again when it has that shape.
pub fn reshape(s: &mut App, to: Shape) {
    pull(s);
    let now = shape(s);
    let l = s.live.get_mut();
    let tree = l.tree.clone();
    let Some(leaf) = tree.leaves.get(l.at) else { return };
    let e = &mut s.edit;
    // a table's cells hold words only, and a table does not go inside another block
    if now == Some(Shape::Table) || (to == Shape::Table && now == Some(Shape::Code)) {
        return;
    }
    let (a, b) = e.range();
    let wide = a < leaf.raw.start || b > leaf.raw.end;
    if to == Shape::Table {
        e.undo_group(|e| {
            let end = e.line_range(leaf.lines.end - 1).end;
            if leaf.kind != Kind::Para || !leaf.shown.is_empty() {
                e.set_caret(end);
                e.insert("\n");
                e.set_block(Block::Paragraph);
            }
            e.insert("|  |  |");
            let from = e.focus - "|  |  |".len();
            soft_line(e, "|---|---|");
            soft_line(e, "|  |  |");
            e.set_caret(from + 2);
        });
        return;
    }
    if now == Some(Shape::Code) {
        uncode(e, leaf);
        if to == Shape::Code {
            return;
        }
    }
    if let Shape::Head(n) = to {
        e.undo_group(|e| {
            if e.current_block() != Block::Paragraph {
                e.set_block(Block::Paragraph);
            }
            heading(e, n);
        });
        return;
    }
    let block = match to {
        Shape::Bullet | Shape::Task => Block::Bullet(0),
        Shape::Numbered => Block::Numbered(0),
        Shape::Quote => Block::Quote,
        _ => Block::Code,
    };
    if wide {
        e.toggle_block(block);
        return;
    }
    let line = e.line_range(leaf.lines.start);
    e.undo_group(|e| {
        let mark = task_mark(&e.text[line.clone()]).filter(|_| leaf.kind == Kind::Item).map_or(0, |t| t.1);
        let head = if leaf.kind == Kind::Head(0) || matches!(leaf.kind, Kind::Head(_)) { leaf.raw.start - line.start } else { 0 };
        let (anchor, focus) = (e.anchor, e.focus);
        let gone = mark.max(head);
        if gone > 0 {
            cut(e, line.start..line.start + gone);
        }
        let add = if to == Shape::Task && now != Some(Shape::Task) { "[ ] " } else { "" };
        if !add.is_empty() {
            e.set_caret(line.start);
            e.insert(add);
        }
        let moved = |p: usize| (p + add.len()).saturating_sub(gone).max(line.start + add.len());
        e.set_selection(moved(anchor), moved(focus));
        let list = |b: Block| if let (Some(lvl), Some(_)) = (e.current_block().list_level(), b.list_level()) { b.with_level(lvl) } else { b };
        let block = if now == Some(to) { Block::Paragraph } else { list(block) };
        on_lines(e, &leaf.lines, |e| e.set_block(block));
    });
}

/// Ticks a task, or takes its tick away.
fn tick(s: &mut App, leaf: usize) {
    pull(s);
    let tree = s.live.get_mut().tree.clone();
    let Some(line) = tree.leaves.get(leaf).map(|l| s.edit.line_range(l.lines.start)) else { return };
    let Some((done, _)) = task_mark(&s.edit.text[line.clone()]) else { return };
    let was = (s.edit.anchor, s.edit.focus);
    s.edit.undo_group(|e| {
        e.set_selection(line.start + 1, line.start + 2);
        e.insert(if done { " " } else { "x" });
        e.set_selection(was.0, was.1);
    });
}

/// Keeps the text and the fields together as the app runs, and the keyboard where the caret is.
pub fn sync(s: &mut App, tx: &mut Tx) -> bool {
    if !(s.editing && s.rich) {
        if s.live.get_mut().seen.is_some() {
            *s.live.get_mut() = Live::default();
        }
        return false;
    }
    let before = (s.edit.anchor, s.edit.focus, s.live.get_mut().at);
    match s.live.get_mut().seek {
        Some(None) => tx.wake_after(std::time::Duration::from_millis(20)),
        Some(Some(i)) => {
            let l = s.live.get_mut();
            l.seek = None;
            let to = l.tree.leaves.get(i).map(|x| x.raw.start);
            // what opened the page may have put the caret somewhere already
            if let Some(to) = to.filter(|_| (s.edit.anchor, s.edit.focus) == (0, 0)) {
                s.edit.set_caret(to);
            }
            if s.edit.focused {
                tx.focus_when_shown(field(s), false);
            }
        }
        None => {}
    }
    pull(s);
    settle(s, tx);
    let l = s.live.get_mut();
    let (on, was, at) = (l.fields.iter().any(|f| f.focused), l.lit, l.at);
    l.lit = on;
    if (on || was) && l.leaving != Some(GONE) {
        s.edit.focused = on;
    }
    before != (s.edit.anchor, s.edit.focus, at)
}

type Strikes = Vec<(usize, usize, Option<rune::Color>)>;

/// How a page is drawn, for one build of it.
struct Draw<'a> {
    s: &'a App,
    k: &'a Kit,
    l: &'a Live,
    tree: &'a Tree,
    /// What find matches and what others are at, by where it is in the text.
    marks: Vec<Span>,
    wide: Option<(usize, usize)>,
}

impl Draw<'_> {
    fn spans(&self, i: usize) -> (Vec<Span>, Strikes) {
        let (leaf, k) = (&self.tree.leaves[i], self.k);
        let base = face(k, &self.s.prefs.read_font, leaf.kind);
        let mut out = Vec::new();
        let mut strikes = Vec::new();
        let linked = |r: &Range<usize>| leaf.inks.iter().any(|(x, i)| *i == Ink::Link && x.start < r.end && r.start < x.end);
        for (r, ink) in &leaf.inks {
            let span = Span::new(r.start, r.end);
            out.push(match ink {
                Ink::Strong => span.weight(670.0),
                Ink::Em => span.italic(),
                Ink::Strike => {
                    strikes.push((r.start, r.end, None));
                    continue;
                }
                Ink::Code => {
                    let span = span.mono().weight(400.0).size(base.size * 0.9);
                    if linked(r) { span } else { span.bg(k.c.text_base.alpha(0.08), 3.5) }
                }
                Ink::Link => span.color(k.c.text_accent).underline(k.c.text_accent.alpha(0.45)),
            });
        }
        let within = |a: usize, b: usize| {
            let (x, y) = (leaf.place_of(a.clamp(leaf.raw.start, leaf.raw.end)), leaf.place_of(b.clamp(leaf.raw.start, leaf.raw.end)));
            if x < y { Some((x, y)) } else { leaf.names.iter().find(|n| n.start == x && !n.is_empty()).map(|n| (n.start, n.end)) }
        };
        for m in self.marks.iter().filter(|m| (m.start as usize) < leaf.raw.end && (m.end as usize) > leaf.raw.start) {
            if let Some((a, b)) = within(m.start as usize, m.end as usize) {
                out.push(Span { start: a as u32, end: b as u32, ..m.clone() });
            }
        }
        if let Some((a, b)) = self.wide.filter(|(a, b)| *a < leaf.raw.end && *b > leaf.raw.start)
            && let Some((a, b)) = within(a, b) {
                out.push(Span::new(a, b).bg(selection_of(k), 0.0));
            }
        (out, strikes)
    }

    fn field(&self, i: usize, spans: Vec<Span>, strikes: Strikes) -> El {
        let (leaf, k, c) = (&self.tree.leaves[i], self.k, &self.k.c);
        let label = match leaf.kind {
            Kind::Para => "Paragraph".to_owned(),
            Kind::Head(n) => format!("Heading {n}"),
            Kind::Item => "List item".to_owned(),
            Kind::Quote => "Quote".to_owned(),
            Kind::Code => "Code".to_owned(),
            Kind::Cell(0, n) => format!("Heading of column {}", n + 1),
            Kind::Cell(r, n) => format!("Row {r}, column {}", n + 1),
            Kind::Raw => "Markdown".to_owned(),
        };
        let ink = match leaf.kind {
            Kind::Head(4..) => c.text_muted,
            Kind::Raw => c.text_muted,
            _ => c.text_base,
        };
        let mut field = rune::text_input(&self.l.fields[i], face(k, &self.s.prefs.read_font, leaf.kind))
            .key(leaf_key(i))
            .label(label)
            .color(ink)
            .caret(c.text_base, selection_of(k))
            .spans(spans)
            .strikes(strikes)
            .spellcheck(!self.s.prefs.no_spell && !matches!(leaf.kind, Kind::Code | Kind::Raw))
            .exact_lines()
            .w_full()
            .wrap_anywhere()
            .on_edit(rune::edit_access(move |s: &mut App| {
                let l = s.live.get_mut();
                if i < l.fields.len() { &mut l.fields[i] } else { &mut l.spare }
            }))
            .on_input_change(|s: &mut App, tx: &mut Tx| {
                pull(s);
                settle(s, tx);
            })
            .on_input_key(key)
            .on_input_paste(paste);
        if self.l.at == i {
            field = field.on_layout_tx(|s: &mut App, r: [f32; 4], tx: &mut Tx| {
                s.live.get_mut().wide = r[2];
                tx.live_only();
            });
        }
        // a page with nothing in it says where to begin
        if self.tree.leaves.len() == 1 && leaf.kind == Kind::Para {
            field = field.placeholder("Write something", c.text_faint);
        }
        field
    }

    /// A leaf with the mark its block is written with, beside it in the margin while the caret is in it.
    fn text(&self, i: usize) -> El {
        let (spans, strikes) = self.spans(i);
        let leaf = &self.tree.leaves[i];
        let field = self.field(i, spans, strikes);
        let mark = match leaf.kind {
            Kind::Head(_) => self.s.edit.text[..leaf.raw.start].rsplit('\n').next().unwrap_or_default().trim().to_owned(),
            Kind::Quote => ">".to_owned(),
            _ => String::new(),
        };
        if mark.is_empty() || self.l.at != i || !self.s.edit.focused {
            return col().w_full().child(field);
        }
        let style = face(self.k, "", Kind::Code);
        let line = face(self.k, "", leaf.kind).line_height;
        let wide = rune::text::measure(&mark, &[], style, None).0.ceil();
        // the quote's bar and its space are between the words and the margin
        let off = if leaf.kind == Kind::Quote { 20.0 } else { 6.0 };
        let mark = text(mark).font(style).color(self.k.c.text_muted).a11y_hidden().key("page-mark").absolute(-(wide + off), ((line - style.line_height) / 2.0).max(0.0));
        col().w_full().child(field).child(mark)
    }

    fn margins(&self, n: &Node) -> (f32, f32) {
        match n {
            Node::Text(i) => match self.tree.leaves[*i].kind {
                Kind::Head(1) => (28.0, 12.0),
                Kind::Head(2) => (24.0, 10.0),
                Kind::Head(_) => (20.0, 8.0),
                _ => (0.0, 12.0),
            },
            Node::List { .. } => (8.0, 12.0),
            Node::Quote(_) => (16.0, 16.0),
            Node::Code { .. } => (12.0, 24.0),
            Node::Table { .. } => (12.0, 16.0),
            Node::Drawn { margins, .. } => *margins,
        }
    }

    /// Blocks one under another, spaced as the reader spaces them, and the space the last one keeps below.
    fn stack(&self, nodes: &[Node], nested: bool) -> (Vec<El>, f32) {
        let mut out = Vec::with_capacity(nodes.len());
        let mut below: Option<(f32, bool)> = if nested { Some((0.0, false)) } else { None };
        for n in nodes {
            let (mut top, mut bottom) = self.margins(n);
            if nested && matches!(n, Node::List { .. }) {
                (top, bottom) = (4.0, 4.0);
            } else if nested {
                (top, bottom) = (8.0, 12.0);
            }
            let head = matches!(n, Node::Text(i) if matches!(self.tree.leaves[*i].kind, Kind::Head(_)));
            let gap = match below {
                None => 0.0,
                Some((prev, true)) if !head => prev,
                Some((prev, _)) => prev.max(top),
            };
            let (view, own) = self.node(n);
            out.push(view.mt(gap));
            below = Some((bottom.max(own), head));
        }
        (out, below.map_or(0.0, |b| b.0))
    }

    fn node(&self, n: &Node) -> (El, f32) {
        let (k, c) = (self.k, &self.k.c);
        let body = face(k, &self.s.prefs.read_font, Kind::Para);
        match n {
            Node::Text(i) => {
                let view = self.text(*i);
                let view = match self.tree.leaves[*i].kind {
                    Kind::Head(n) => view.role("heading").level(n.into()),
                    _ => view,
                };
                (view, 0.0)
            }
            Node::List { start, items } => {
                let mut list = col().role("list").w_full();
                let mut below = 0.0f32;
                for (n, item) in items.iter().enumerate() {
                    let gap = if n == 0 { 0.0 } else { below.max(4.0) };
                    let mark = match (item.task, start) {
                        (Some(done), _) => {
                            let leaf = item.leaf;
                            let name = self.tree.leaves[leaf].shown.clone();
                            row()
                                .key(format!("page-task-{leaf}"))
                                .role("checkbox")
                                .label(if name.is_empty() { "Task".to_owned() } else { name })
                                .checked(done)
                                .size(16.0, 16.0)
                                .ml(8.0)
                                .mr(8.0)
                                .mt((body.line_height - 16.0) / 2.0)
                                .center()
                                .radius(k.radius.sm)
                                .fill(if done { c.surface_weak } else { rune::Color::TRANSPARENT })
                                .border(1.0, if done { c.std_border } else { c.border_weak })
                                .hover(c.surface_hover)
                                .cursor(rune::Cursor::Pointer)
                                .on_press_tx(move |s: &mut App, tx: &mut Tx| {
                                    tick(s, leaf);
                                    settle(s, tx);
                                    if s.edit.focused {
                                        tx.focus_when_shown(field(s), false);
                                    }
                                })
                                .child(rune::icon(k.glyph.check, 10.0).color(c.std_icon).opacity(if done { 1.0 } else { 0.0 }))
                        }
                        (None, None) => text("\u{2022}").font(body).color(c.text_muted).exact_lines().w(32.0).align(rune::Align::Center).a11y_hidden(),
                        (None, Some(from)) => text(format!("{}.", from + n as u64)).font(body.features("'tnum' 1")).color(c.text_muted).exact_lines().w(32.0).align(rune::Align::Center).a11y_hidden(),
                    };
                    let (kids, last) = self.stack(&item.kids, true);
                    below = last;
                    let words = col().w(0.0).grow(1.0).min_w(0.0).child(self.text(item.leaf)).children(kids);
                    list = list.child(row().role("listitem").position_in_set(n + 1, items.len()).w_full().mt(gap).child(mark).child(words));
                }
                (list, below.max(4.0))
            }
            Node::Quote(leaves) => {
                let mut said = col().w(0.0).grow(1.0).min_w(0.0).pl(12.0);
                for (n, i) in leaves.iter().enumerate() {
                    said = said.child(self.text(*i).mt(if n == 0 { 0.0 } else { 12.0 }));
                }
                (row().role("blockquote").w_full().child(el().w(2.0).h_full().radius(1.0).fill(c.layer_03)).child(said), 0.0)
            }
            Node::Code { leaf, lang } => {
                let (mut spans, strikes) = self.spans(*leaf);
                let code = &self.tree.leaves[*leaf].shown;
                let mut all = SyntaxTheme::from_kit(k).spans(&rich_code_highlights(lang.as_deref(), code), 0);
                all.append(&mut spans);
                let field = self.field(*leaf, all, strikes);
                (col().role("code").w_full().radius(6.0).fill(c.layer_01).border(0.5, c.border_muted).border_layout().px(12.0).py(12.0).child(field), 0.0)
            }
            Node::Table { align, rows, .. } => (self.table(align, rows), 0.0),
            Node::Drawn { leaf, src, .. } => {
                let i = *leaf;
                if self.l.at == i && (self.s.edit.focused || self.s.find.is_some()) {
                    return (self.text(i), 0.0);
                }
                let pics = self.s.pics.clone();
                let src = reader_src(src, self.s);
                let view = style_tlon_links(
                    Markdown::new(src).images(move |src| pics.get(src).cloned()).on_link_tx(move |s: &mut App, _, tx| go_to(s, i, tx)).style(page_style_for(k, &self.s.prefs.read_font)),
                    &self.s.tlon_groups,
                    k,
                )
                .tasks_read_only()
                .build(k);
                let view = col()
                    .key(format!("page-drawn-{i}"))
                    .role("button")
                    .label("Edit this block's Markdown")
                    .w_full()
                    .on_press_tx(move |s: &mut App, tx: &mut Tx| go_to(s, i, tx))
                    // a rule is a hair high: it is pressed by what is round it
                    .child(el().pin(Some(0.0), Some(-6.0), Some(0.0), Some(-6.0)))
                    .child(view);
                (view, 0.0)
            }
        }
    }

    fn table(&self, align: &[rune::Align], rows: &[Vec<Option<usize>>]) -> El {
        let (k, c) = (self.k, &self.k.c);
        let cols = rows[0].len();
        let mut wide = vec![(0.0f32, 0.0f32); cols];
        for row in rows {
            for (n, i) in row.iter().enumerate() {
                let Some(i) = *i else { continue };
                let leaf = &self.tree.leaves[i];
                let (least, most) = rune::text::content_widths(&leaf.shown, &self.spans(i).0, face(k, &self.s.prefs.read_font, leaf.kind));
                wide[n] = (wide[n].0.max(least.min(120.0)), wide[n].1.max(most + 0.01));
            }
        }
        let wide: Vec<(f32, f32)> = wide.into_iter().map(|(a, b)| (a + 20.0, b.max(a) + 20.0)).collect();
        let total: f32 = wide.iter().map(|w| w.1).sum();
        let b = if rows.len() > 1 { 0.0 } else { 5.5 };
        let mut frame = col().role("table").w_full().padding(0.5).max_w(total + 1.0).border(0.5, c.border_muted).radius(6.0).clip_rounded(6.0);
        for (r, cells) in rows.iter().enumerate() {
            let mut line = row().role("row").w_full();
            if r == 0 {
                line = line.fill(c.layer_01).clip_corners([5.5, 5.5, b, b]);
            } else {
                frame = frame.child(el().w_full().h(0.5).fill(c.border_muted).a11y_hidden());
            }
            for (n, i) in cells.iter().enumerate() {
                let mut cell = col().role(if r == 0 { "columnheader" } else { "cell" }).w(wide[n].1).shrink().min_w(wide[n].0).pl(10.0).pr(10.0).py(6.0);
                if let Some(i) = *i {
                    let (spans, strikes) = self.spans(i);
                    let at = align.get(n).copied().unwrap_or_default();
                    cell = cell.child(self.field(i, spans, strikes).align(at));
                }
                line = line.child(cell);
            }
            frame = frame.child(line);
        }
        let Some((_, last)) = ends_of(rows) else { return frame };
        // the button stands in the space the table keeps below it, so the page is as long as when it is read
        let more = row()
            .key(format!("page-row-{last}"))
            .role("button")
            .label("Add a row")
            .h(16.0)
            .px(4.0)
            .gap(3.0)
            .center()
            .radius(k.radius.sm)
            .hover(c.hover)
            .cursor(rune::Cursor::Pointer)
            .on_press_tx(move |s: &mut App, tx: &mut Tx| {
                pull(s);
                let tree = s.live.get_mut().tree.clone();
                if tree.leaves.get(last).is_some_and(|l| matches!(l.kind, Kind::Cell(..))) {
                    add_row(&mut s.edit, &tree, last, cols);
                }
                s.edit.focused = true;
                tx.focus_when_shown(field(s), false);
            })
            .child(text("+ Row").font(k.ty.text_xsmall).color(c.text_muted));
        col().w_full().child(frame).child(more.pin(Some(0.0), None, None, Some(-16.0)))
    }
}

/// Puts the caret at the start of a leaf, and the keyboard in it.
fn go_to(s: &mut App, i: usize, tx: &mut Tx) {
    pull(s);
    if let Some(to) = s.live.get_mut().tree.leaves.get(i).map(|l| l.raw.start) {
        s.edit.set_caret(to);
        s.edit.focused = true;
        tx.focus_when_shown(field(s), false);
    }
}

/// Puts the caret at the page's end: a press on the empty room under it.
pub fn go_to_end(s: &mut App, tx: &mut Tx) {
    let n = s.edit.text.len();
    s.edit.set_caret(n);
    refresh(s);
    let l = s.live.get_mut();
    if l.tree.leaves.last().is_some_and(|x| matches!(x.kind, Kind::Code | Kind::Cell(..) | Kind::Raw)) {
        split(&mut s.edit, Block::Paragraph, "");
    }
    s.edit.focused = true;
    tx.focus_when_shown(field(s), false);
}

/// The page, drawn as it is read, each block a field.
pub fn page(s: &App, marks: Vec<Span>, k: &Kit) -> El {
    refresh(s);
    let mut l = s.live.borrow_mut();
    if l.seek == Some(None) {
        // where things are is known only of what was asked for in the view before: all of it is asked for each time
        // a layout is where a thing is with the page scrolled to its top
        let down = s.place.borrow().at.get().0;
        let (page, room) = (rune::memo::layout("page-live"), rune::memo::layout("reader"));
        let at: Vec<_> = (0..l.tree.leaves.len()).map(|i| rune::memo::layout(&leaf_key(i))).collect();
        if let (Some(_), Some(room)) = (page, room) {
            l.seek = Some(at.iter().position(|r| r.is_some_and(|r| r[1] >= room[1] + down)).or(Some(0)));
        }
    }
    l.style = l.tree.leaves.get(l.at).map(|x| face(k, &s.prefs.read_font, x.kind));
    let wide = |i: Option<usize>| i.and_then(|i| rune::memo::layout(&leaf_key(i))).map_or(l.wide, |r| r[2]);
    l.beside = [wide(l.at.checked_sub(1)), wide(Some(l.at + 1))];
    let tree = l.tree.clone();
    let l = &*l;
    let (a, b) = s.edit.range();
    let wide = tree.leaves.get(l.at).is_some_and(|x| a < x.raw.start || b > x.raw.end) && a != b;
    let d = Draw { s, k, l, tree: &tree, marks, wide: wide.then_some((a, b)) };
    let (blocks, _) = d.stack(&tree.nodes, false);
    col().key("page-live").role("document").label("Page").w_full().children(blocks)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A page as the rich editor would have it, when it can be opened there.
    fn rich(src: &str) -> Option<TextEdit> {
        Some(rich_edit(md::exact(src)?, &mut md::Seps::default()))
    }

    fn of(src: &str) -> (TextEdit, Tree) {
        let e = rich(src).unwrap_or_else(|| panic!("not a page the rich editor opens: {src:?}"));
        let t = tree(&e, 0, None, &|b| md::wikilinks_named(b, &|_| false, &|n| (n == "notes/today").then_some("Today")), Map::new()).0;
        sound(&e, &t);
        (e, t)
    }

    /// What must hold of any tree: every line is in one leaf or has no text of its own, leaves come in order,
    /// and each place shown is a place in the leaf's stretch of the text.
    fn sound(e: &TextEdit, t: &Tree) {
        let mut from = 0;
        for l in &t.leaves {
            assert!(l.raw.start >= from && l.raw.end >= l.raw.start, "{l:?}");
            from = l.raw.end;
            let n = l.shown.len();
            assert_eq!((l.starts.len(), l.ends.len()), (n + 1, n + 1), "{l:?}");
            assert!(l.starts.is_sorted() && l.ends.is_sorted(), "{l:?}");
            assert!(l.starts[n] == l.raw.end && l.ends[0] == l.raw.start, "{l:?}");
            for p in (0..=n).filter(|p| l.shown.is_char_boundary(*p)) {
                assert!(l.starts[p] >= l.ends[p] || l.names.iter().any(|n| n.start < p && p < n.end), "{l:?} at {p}");
                assert!(e.text.is_char_boundary(l.starts[p]) && e.text.is_char_boundary(l.ends[p]));
                // inside a page's name every place is the link's end
                assert_eq!(l.to_raw(l.place_of(l.to_raw(p))), l.to_raw(p), "{l:?}");
                assert!(l.place_of(l.to_raw(p)) == p || l.names.iter().any(|n| n.start < p && p < n.end), "{l:?}");
            }
            for r in l.inks.iter().map(|i| &i.0).chain(&l.names) {
                assert!(r.start <= r.end && r.end <= n && l.shown.is_char_boundary(r.start) && l.shown.is_char_boundary(r.end), "{l:?}");
            }
        }
    }

    fn shown(t: &Tree) -> Vec<(Kind, &str)> {
        t.leaves.iter().map(|l| (l.kind, l.shown.as_str())).collect()
    }

    #[test]
    fn a_page_is_read_into_the_blocks_the_reader_draws() {
        let (_, t) = of("# A **bold** head\n\nSome *slanted*, `code` and [[notes/today]].\n\n- one\n- two\n  - deep\n\n> said\n");
        assert_eq!(
            shown(&t),
            [(Kind::Head(1), "A bold head"), (Kind::Para, "Some slanted, code and Today."), (Kind::Item, "one"), (Kind::Item, "two"), (Kind::Item, "deep"), (Kind::Quote, "said")]
        );
        let Node::List { items, .. } = &t.nodes[2] else { panic!("{:?}", t.nodes) };
        assert_eq!(items.len(), 2);
        assert!(matches!(&items[1].kids[..], [Node::List { items, .. }] if items.len() == 1));
        assert_eq!(t.leaves[1].inks.iter().map(|(r, i)| (&t.leaves[1].shown[r.clone()], i.clone())).collect::<Vec<_>>(), [("slanted", Ink::Em), ("Today", Ink::Link), ("code", Ink::Code)]);
    }

    #[test]
    fn tasks_tables_and_fences_are_read() {
        let src = "- [ ] buy milk\n- [x] done\n\n| Name | Said |\n|---|--:|\n| **a** | b \\| c |\n| d |\n\n```rust\nfn a() {}\n\nb\n```\n";
        let (e, t) = of(src);
        assert_eq!(
            shown(&t),
            [
                (Kind::Item, "buy milk"),
                (Kind::Item, "done"),
                (Kind::Cell(0, 0), "Name"),
                (Kind::Cell(0, 1), "Said"),
                (Kind::Cell(1, 0), "a"),
                (Kind::Cell(1, 1), "b | c"),
                (Kind::Cell(2, 0), "d"),
                (Kind::Code, "fn a() {}\n\nb"),
            ]
        );
        let Node::List { items, .. } = &t.nodes[0] else { panic!() };
        assert_eq!(items.iter().map(|i| i.task).collect::<Vec<_>>(), [Some(false), Some(true)]);
        assert!(matches!(&t.nodes[1], Node::Table { rows, .. } if rows.len() == 3 && rows[2][1].is_none()));
        assert!(matches!(&t.nodes[2], Node::Code { lang: Some(l), .. } if l == "rust"));
        assert_eq!(md::emit_with(&e.text, e.marks(), e.blocks(), e.soft_breaks(), &md::exact(src).unwrap().seps), src);
    }

    #[test]
    fn pages_of_every_kind_are_laid_soundly() {
        let odd = [
            "",
            "one\ntwo  \nthree\\\nfour\n",
            "a_b_c and *x* and __y__ and ~~z~~ \\* star\n",
            "[a link](https://example.com/x) and <https://example.com> and https://example.org\n",
            "[named][one] here\n\n[one]: https://example.com\n",
            "![a picture](x.png)\n\n---\n\nafter\n",
            "$$x^2$$\n",
            "> one\n>\n> two\n",
            "> - a list\n> - said\n",
            "1. one\n2. two\n\n   more of two\n3. three\n",
            "- a\n- \n- b\n",
            "| a |\n|---|\n",
            "|  |  |\n|---|---|\n|  |  |\n",
            "```\n```\n",
            "    set in\n",
            "é **ü** 日本語 `日本`\n",
            "[[notes/today|A name]] [[gone]] [[]]\n",
            "&amp; and &copy;\n",
            "Setext\n===\n",
            "[^1] a note\n\n[^1]: the note\n",
            "<div>html</div>\n",
            "**[[notes/today]]** then `[[notes/today]]`\n",
        ];
        for src in odd.into_iter().chain(SAMPLE.iter().map(|s| s.1)) {
            if rich(src).is_some() {
                of(src);
            }
        }
    }

    fn app(body: &str) -> App {
        let mut s = crate::tests::sample("welcome");
        s.conn = Some(Conn { url: "http://127.0.0.1:9".into(), ..Default::default() });
        s.open = Some(Page { name: "notes/p".into(), kind: "md".into(), body: body.into(), ..Default::default() });
        s.prefs.edit_rich = true;
        s
    }

    fn view(s: &App, _: &mut rune::Cx<App>) -> El {
        let k = kit_of(&s.prefs, true);
        el().size(s.global.viewport_w, 900.0).child(page_body(s, &k, &mut Vec::new()))
    }

    fn open(body: &str, w: f32) -> rune::Runtime<App> {
        let mut s = app(body);
        s.global.viewport_w = w;
        rune::Runtime::new(s, view, (w, 900.0), rune::Env::new(true, 1.0))
    }

    /// Draws a few times, looking at the fields between as the app does.
    fn run(rt: &mut rune::Runtime<App>, at: &mut f64) {
        for _ in 0..4 {
            rt.update(|s, tx| {
                sync(s, tx);
            });
            *at += 0.05;
            rt.frame(0.05);
        }
    }

    fn pages() -> Vec<String> {
        let mut all: Vec<String> = SAMPLE.iter().map(|p| p.1.to_owned()).collect();
        all.extend(ODD.iter().map(|p| (*p).to_owned()));
        all.extend(all.clone().iter().map(|p| p.trim_end().to_owned()));
        all
    }

    const ODD: [&str; 8] = [
        "",
        "plain",
        "# One\n\ntwo\n\n## Three\n\n- a\n- b\n  - c\n\n1. x\n2. y\n\n> said\n> more\n",
        "- [ ] a\n- [x] b\n",
        "| a | b |\n|---|---|\n| 1 | 2 |\n| 3 | 4 |\n",
        "one\n\n```rust\nfn a() {}\n\nb\n```\n\nend\n",
        "a [[notes/today]] b [[x|y]] c\n\n---\n\nlast\n",
        "| [[a|b]] | `c \\| d` |\n|:-:|--:|\n| | **x** |\n",
    ];

    #[test]
    fn a_page_is_not_changed_by_being_opened_and_walked_through() {
        for body in pages() {
            if md::exact(&body).is_none() {
                continue;
            }
            let mut rt = open(&body, 1000.0);
            rt.update(|s, _| start_edit(s));
            assert!(rt.state.rich, "{body:?}");
            let mut at = 0.0;
            run(&mut rt, &mut at);
            let n = rt.state.live.borrow().tree.leaves.len();
            for i in 0..n {
                rt.update(move |s, tx| go_to(s, i, tx));
                run(&mut rt, &mut at);
                let s = &rt.state;
                assert_eq!(edited(s), body, "leaf {i}");
                let l = s.live.borrow();
                assert_eq!(l.at, i, "{body:?}");
                assert_eq!(l.fields.iter().filter(|f| f.focused).count(), 1, "{body:?} leaf {i}");
                assert!(l.fields[i].focused);
            }
            assert!(rt.state.save_for.is_none());
        }
    }

    /// Where each block's words are, read and then edited.
    #[test]
    fn nothing_moves_when_edit_is_pressed() {
        let body = "# One\n\nTwo words and more\n\n## Three\n\n- a\n- b\n  - c\n- d\n\n1. x\n2. y\n\n> said\n\n- [ ] t\n- [x] u\n\n### Four\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n```\ncode\nmore\n```\n\nlong long long long long long long long long long long long long long long long long long long long long long long long long long long\n\n---\n\nend\n";
        for w in [1280.0, 390.0] {
            let mut rt = open(body, w);
            let mut at = 0.0;
            run(&mut rt, &mut at);
            let find = |rt: &rune::Runtime<App>| -> Vec<(String, [f32; 2])> {
                ["One", "Two words and more", "Three", "a", "c", "d", "x", "said", "t", "Four", "code\nmore", "end"].iter().map(|t| {
                    let r = rt.elements().iter().find(|e| !e.exiting && e.text.as_deref() == Some(*t)).unwrap_or_else(|| panic!("no {t:?}")).rect;
                    ((*t).to_owned(), [r[0], r[1]])
                }).collect()
            };
            let read = find(&rt);
            rt.update(|s, _| start_edit(s));
            run(&mut rt, &mut at);
            assert_eq!(rt.state.live.borrow().at, 0, "at {w}");
            let edit = find(&rt);
            // the strip and the page are both in the window whole
            let tall = |key: &str| rt.elements().iter().find(|e| e.key.as_deref() == Some(key)).map(|e| e.rect).unwrap();
            let (page, strip) = (tall("reader"), tall("format"));
            assert!(page[1] + page[3] <= 900.5 && strip[1] + strip[3] <= 900.5, "at {w}: {page:?} {strip:?}");
            for (a, b) in read.iter().zip(&edit) {
                assert!((a.1[0] - b.1[0]).abs() < 0.6 && (a.1[1] - b.1[1]).abs() < 0.6, "at {w}: {a:?} {b:?}");
            }
        }
    }

    /// Types on a page with the caret put at a place in one of its leaves: `{name}` is a key, `{+name}` one with Shift.
    fn typed(rt: &mut rune::Runtime<App>, keys: &str) {
        let mut rest = keys;
        while let Some(ch) = rest.chars().next() {
            let mut mods = rune::Mods::default();
            let key = if let Some((name, after)) = rest.strip_prefix('{').and_then(|r| r.split_once('}')) {
                rest = after;
                let name = name.strip_prefix('+').inspect(|_| mods.shift = true).unwrap_or(name);
                match name {
                    "enter" => Key::Enter,
                    "tick" => {
                        mods.ctrl = true;
                        Key::Enter
                    }
                    "alttick" => {
                        mods.alt = true;
                        Key::Enter
                    }
                    "back" => Key::Backspace,
                    "del" => Key::Delete,
                    "tab" => Key::Tab,
                    "up" => Key::Up,
                    "down" => Key::Down,
                    "left" => Key::Left,
                    "right" => Key::Right,
                    "end" => Key::End,
                    c => {
                        (mods.ctrl, mods.cmd) = (true, true);
                        Key::Command(c.chars().next().unwrap())
                    }
                }
            } else {
                rest = &rest[ch.len_utf8()..];
                Key::Text(ch.into())
            };
            rt.key(KeyEvent { key, mods });
            run(rt, &mut 0.0);
        }
    }

    fn at(body: &str, leaf: usize, p: usize) -> rune::Runtime<App> {
        let mut rt = open(body, 1000.0);
        rt.window_focus(true);
        rt.update(|s, _| start_edit(s));
        assert!(rt.state.rich, "{body:?}");
        run(&mut rt, &mut 0.0);
        rt.update(move |s, tx| {
            go_to(s, leaf, tx);
            let to = s.live.get_mut().tree.leaves[leaf].to_raw(p);
            s.edit.set_caret(to);
            settle(s, tx);
        });
        run(&mut rt, &mut 0.0);
        rt
    }

    #[test]
    fn keys_do_to_the_page_what_they_do_to_its_blocks() {
        let end = usize::MAX;
        let table = "| a | b |\n|---|---|\n| 1 | 2 |\n";
        let cases: &[(&str, usize, usize, &str, &str)] = &[
            // words, and what is hidden round them
            ("one\n", 0, end, " two", "one two\n"),
            ("**one**\n", 0, end, "s", "**ones**\n"),
            ("a **b** c\n", 0, 3, "{back}", "a  c\n"),
            ("one\n\ntwo\n", 1, 0, "x{up}y", "oyne\n\nxtwo\n"),
            ("one\n\ntwo\n", 0, end, "{right}x", "one\n\nxtwo\n"),
            // lines and paragraphs
            ("onetwo\n", 0, 3, "{enter}", "one\n\ntwo\n"),
            ("one\n\ntwo\n", 1, 0, "{back}", "onetwo\n"),
            ("one\n\ntwo\n", 0, end, "{del}", "onetwo\n"),
            ("one\n", 0, end, "{+enter}two", "one\\\ntwo\n"),
            // headings
            ("# One\n", 0, end, "{enter}two", "# One\n\ntwo\n"),
            ("# One\n", 0, 0, "{back}", "One\n"),
            ("one\n\n# Two\n", 1, 0, "{enter}", "one\n\n# Two\n"),
            // lists and tasks
            ("- a\n", 0, end, "{enter}b", "- a\n- b\n"),
            ("- a\n", 0, end, "{enter}{enter}b", "- a\n\nb\n"),
            ("- a\n- b\n", 1, 0, "{tab}", "- a\n  - b\n"),
            ("- a\n  - b\n", 1, 0, "{+tab}", "- a\n- b\n"),
            ("- a\n", 0, 0, "{back}", "a\n"),
            ("- [ ] a\n", 0, end, "{enter}b", "- [ ] a\n- [ ] b\n"),
            ("- [x] a\n", 0, 0, "{back}", "- a\n"),
            ("", 0, 0, "- a", "- a\n"),
            ("", 0, 0, "1. a", "1. a\n"),
            ("", 0, 0, "> a", "> a\n"),
            ("", 0, 0, "# a", "# a\n"),
            // quotes
            ("> a\n", 0, end, "{enter}b", "> a\n> \n> b\n"),
            ("> a\n", 0, end, "{enter}{enter}b", "> a\n\nb\n"),
            ("> a\n", 0, 0, "{back}", "a\n"),
            // code
            ("```rust\na\n```\n", 0, end, "{enter}b", "```rust\na\nb\n```\n"),
            ("```\na\n```\n", 0, end, "{right}b", "```\na\n```\n\nb\n"),
            ("", 0, 0, "```rust{enter}a", "```rust\na\n```\n"),
            // tables
            (table, 0, end, "c", "| ac | b |\n|---|---|\n| 1 | 2 |\n"),
            (table, 0, end, "|", "| a\\| | b |\n|---|---|\n| 1 | 2 |\n"),
            (table, 0, end, "\\|", "| a\\\\\\| | b |\n|---|---|\n| 1 | 2 |\n"),
            (table, 0, end, "|{left}\\c", "| a\\\\c\\| | b |\n|---|---|\n| 1 | 2 |\n"),
            ("x\n", 0, end, "{enter}- a{enter}b", "x\n\n- a\n- b\n"),
            ("x\n", 0, end, "{enter}1. a{enter}b", "x\n\n1. a\n2. b\n"),
            ("x\n", 0, end, "{enter}> a{enter}b", "x\n\n> a\n> \n> b\n"),
            // a leaf an undo takes away leaves the keyboard with the caret
            ("***\n", 0, end, "{right}{z}", "***\n"),
            ("```\na\n```\n", 0, end, "{right}{z}", "```\na\n```\n"),
            (table, 0, end, "{tab}x{tab}y", "| a | bx |\n|---|---|\n| 1y | 2 |\n"),
            (table, 1, end, "{down}x", "| a | b |\n|---|---|\n| 1 | 2x |\n"),
            (table, 0, end, "{enter}x", "| a | b |\n|---|---|\n| 1x | 2 |\n"),
            (table, 3, end, "{tab}x", "| a | b |\n|---|---|\n| 1 | 2 |\n| x |  |\n"),
            // undone, it is what it was
            (table, 3, end, "{tab}{z}", table),
            ("- a\n- b\n", 0, end, "{enter}{z}", "- a\n- b\n"),
        ];
        let mut wrong = Vec::new();
        for (body, leaf, p, keys, want) in cases {
            let mut rt = at(body, *leaf, *p);
            typed(&mut rt, keys);
            let got = edited(&rt.state);
            if got != *want {
                wrong.push(format!("{body:?} {leaf} {keys:?}\n   got {got:?}\n  want {want:?}"));
            }
            let l = rt.state.live.borrow();
            sound(&rt.state.edit, &l.tree);
            let lit: Vec<usize> = l.fields.iter().enumerate().filter(|(_, f)| f.focused).map(|(i, _)| i).collect();
            if lit != [l.at] {
                wrong.push(format!("{body:?} {leaf} {keys:?} has the keyboard in {lit:?}, not {}", l.at));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// What a memory says of itself is hidden and out of reach, unless there is nothing else to put the caret in.
    #[test]
    fn a_memory_shows_its_words_alone() {
        for (body, shown) in [
            ("---\nsource: agent\n---\n", None),
            ("---\nsource: agent\n---\none\n\ntwo\n", Some(vec!["one", "two"])),
            ("---\nsource: agent\n---\n\none\n", Some(vec!["one"])),
            ("---\nsource: agent\n---\n# one\n", Some(vec!["one"])),
            ("---\nsource: agent\n---\n- one\n", Some(vec!["one"])),
        ] {
            let mut rt = open(body, 1000.0);
            rt.window_focus(true);
            rt.update(|s, _| { s.memory = true; start_edit(s) });
            run(&mut rt, &mut 0.0);
            let got: Vec<String> = rt.state.live.borrow().tree.leaves.iter().map(|l| l.shown.trim().to_owned()).collect();
            match shown {
                Some(want) => {
                    assert_eq!(got.iter().filter(|t| !t.is_empty()).collect::<Vec<_>>(), want, "{body:?}");
                    rt.update(|s, tx| go_to(s, 0, tx));
                    run(&mut rt, &mut 0.0);
                    typed(&mut rt, "{back}{back}{back}{back}");
                    assert!(edited(&rt.state).starts_with("---\nsource: agent\n---\n"), "{:?}", edited(&rt.state));
                }
                None => assert!(!got.is_empty()),
            }
        }
    }

    #[test]
    fn the_strip_shapes_the_caret_s_block() {
        let cases: &[(&str, Shape, &str)] = &[
            ("a", Shape::Head(2), "## a"),
            ("## a", Shape::Head(2), "a"),
            ("# a", Shape::Bullet, "- a"),
            ("a", Shape::Task, "- [ ] a"),
            ("- a", Shape::Task, "- [ ] a"),
            ("- [x] a", Shape::Task, "a"),
            ("- [ ] a", Shape::Quote, "> a"),
            ("- a", Shape::Numbered, "1. a"),
            ("> a", Shape::Quote, "a"),
            ("a", Shape::Code, "```\na\n```"),
            ("```rust\na\n```", Shape::Code, "a"),
            ("", Shape::Table, "|  |  |\n|---|---|\n|  |  |\n"),
            ("one\ntwo", Shape::Quote, "> one\ntwo"),
        ];
        for (body, to, want) in cases {
            let mut rt = at(body, 0, 0);
            let to = *to;
            rt.update(move |s, tx| {
                reshape(s, to);
                settle(s, tx);
            });
            run(&mut rt, &mut 0.0);
            assert_eq!(edited(&rt.state), *want, "{body:?}");
            sound(&rt.state.edit, &rt.state.live.borrow().tree);
        }
        let mut rt = at("a\n\nb\n", 0, 0);
        rt.update(|s, tx| {
            reshape(s, Shape::Table);
            settle(s, tx);
        });
        run(&mut rt, &mut 0.0);
        typed(&mut rt, "x{tab}y");
        assert_eq!(edited(&rt.state), "a\n\n| x | y |\n|---|---|\n|  |  |\n\nb\n");
    }

    #[test]
    fn a_whole_page_is_selected_copied_and_put_back() {
        let body = "# One\n\ntwo [[notes/today]]\n\n- three\n";
        let mut rt = at(body, 1, 1);
        typed(&mut rt, "{a}");
        assert_eq!(rt.state.edit.range(), (6, 9 + "[[notes/today]] ".len()));
        typed(&mut rt, "{a}{x}");
        assert_eq!(edited(&rt.state), "");
        typed(&mut rt, "{z}");
        assert_eq!(edited(&rt.state), body);
        typed(&mut rt, "{a}n");
        assert_eq!(edited(&rt.state), "n\n");
    }

    #[test]
    fn a_task_is_ticked_and_a_link_named() {
        let mut rt = at("- [ ] a\n- [x] b\n", 0, 0);
        rt.update(|s, _| tick(s, 0));
        rt.update(|s, _| tick(s, 1));
        assert_eq!(edited(&rt.state), "- [x] a\n- [ ] b\n");
        // and by keyboard, where the caret stays and a line that is no task is left alone
        typed(&mut rt, "{tick}{tick}{tick}z");
        assert_eq!(edited(&rt.state), "- [ ] za\n- [ ] b\n");
        typed(&mut rt, "{alttick}y");
        assert_eq!(edited(&rt.state), "- [ ] z\n- [ ] ya\n- [ ] b\n");
        let mut rt = at("- a\n", 0, 0);
        typed(&mut rt, "{tick}");
        assert_eq!(edited(&rt.state), "- a\n");
        let mut rt = at("see [[a/b|Bee]] now\n", 0, 0);
        rt.update(|s, _| s.live.get_mut().fields[0].set_caret(6));
        typed(&mut rt, "z");
        assert_eq!(edited(&rt.state), "see [[a/b|Beze]] now\n");
    }

    #[test]
    fn a_page_read_halfway_down_is_edited_there() {
        let body: Vec<String> = (0..80).map(|n| format!("paragraph {n}\n")).collect();
        let mut rt = open(&body.join("\n"), 1000.0);
        rt.window_focus(true);
        run(&mut rt, &mut 0.0);
        rt.pointer_move(500.0, 500.0);
        for _ in 0..5 {
            rt.wheel_event(rune::WheelEvent::new(0.0, -120.0).at(500.0, 500.0));
            run(&mut rt, &mut 0.0);
        }
        for _ in 0..10 {
            run(&mut rt, &mut 0.0);
        }
        let find = |rt: &rune::Runtime<App>, t: &str| rt.elements().iter().find(|e| !e.exiting && e.text.as_deref() == Some(t)).unwrap().rect[1];
        let was = find(&rt, "paragraph 40");
        assert!(find(&rt, "paragraph 0") < -200.0);
        rt.update(|s, tx| {
            start_edit(s);
            assert!(s.rich);
            tx.focus_when_shown(field(s), false);
        });
        for _ in 0..10 {
            run(&mut rt, &mut 0.0);
        }
        assert_eq!(find(&rt, "paragraph 40"), was);
        let l = rt.state.live.borrow();
        assert!(l.at > 5 && l.fields[l.at].focused, "{}", l.at);
        let at = l.at;
        drop(l);
        // the caret is followed as it goes down past what is in sight, and back up
        for (key, by, to) in [(Key::Down, 30, at + 30), (Key::Up, 40, at - 10)] {
            for _ in 0..by {
                rt.key(KeyEvent { key: key.clone(), mods: rune::Mods::default() });
                run(&mut rt, &mut 0.0);
            }
            for _ in 0..10 {
                run(&mut rt, &mut 0.0);
            }
            assert_eq!(rt.state.live.borrow().at, to);
            let r = rt.elements().iter().find(|e| e.key.as_deref() == Some(&leaf_key(to))).unwrap().rect;
            assert!(r[1] >= 37.0 && r[1] + r[3] <= 900.0, "{key:?} {r:?}");
        }
        let was = find(&rt, "paragraph 40");
        rt.update(|s, _| s.editing = false);
        for _ in 0..10 {
            run(&mut rt, &mut 0.0);
        }
        assert_eq!(find(&rt, "paragraph 40"), was);
    }
}

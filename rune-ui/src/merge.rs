//! A page changed in two places at once, put together by its blocks.
//! When a page was saved somewhere else while it was being edited here,
//! there are three texts: the one both started from, this window's, and
//! the other's. A block only one of them changed is taken from the one
//! that changed it. A block both changed is a conflict: this window's is
//! kept and the other's is handed back beside it, to be chosen between.

/// Which side to keep for a single merge conflict.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Mine,
    Theirs,
    Both,
}

/// A part both changed.
#[derive(Clone, Debug, PartialEq)]
pub struct Conflict {
    /// Where it is, as `here::place` names it in the merged text.
    pub place: String,
    /// This window's text of it, which is what the merged text holds.
    pub mine: String,
    /// The other's text of it.
    pub theirs: String,
}

#[derive(Clone, Debug, PartialEq)]
enum Step {
    Clean(Vec<(bool, usize, String)>),
    Conflict {
        mine: Vec<(bool, usize, String)>,
        theirs: Vec<(bool, usize, String)>,
    },
}

#[derive(Clone, Debug, PartialEq)]
struct Plan {
    steps: Vec<Step>,
    mine_len: usize,
    mine_ends_nl: bool,
    mine_empty: bool,
    theirs_ends_nl: bool,
}

impl Plan {
    fn render(&self, picks: &[Pick]) -> (String, Vec<usize>) {
        let mut items: Vec<(bool, usize, &str)> = Vec::new();
        let mut conflict_starts: Vec<usize> = Vec::new();
        let mut ci = 0usize;
        for step in &self.steps {
            match step {
                Step::Clean(v) => items.extend(v.iter().map(|(is_m, idx, s)| (*is_m, *idx, s.as_str()))),
                Step::Conflict { mine, theirs } => {
                    let pick = picks.get(ci).copied().unwrap_or(Pick::Mine);
                    ci += 1;
                    // For a deletion conflict (empty mine), anchor to the preceding block so it stays under the section it was deleted from rather than the following heading.
                    let anchor = if matches!(pick, Pick::Mine) && mine.is_empty() {
                        items.len().saturating_sub(1)
                    } else {
                        items.len()
                    };
                    conflict_starts.push(anchor);
                    match pick {
                        Pick::Mine => items.extend(mine.iter().map(|(is_m, idx, s)| (*is_m, *idx, s.as_str()))),
                        Pick::Theirs => items.extend(theirs.iter().map(|(is_m, idx, s)| (*is_m, *idx, s.as_str()))),
                        Pick::Both => {
                            items.extend(mine.iter().map(|(is_m, idx, s)| (*is_m, *idx, s.as_str())));
                            items.extend(theirs.iter().map(|(is_m, idx, s)| (*is_m, *idx, s.as_str())));
                        }
                    }
                }
            }
        }
        let mut text = String::new();
        let mut starts = Vec::with_capacity(items.len());
        for (n, (mine_one, x, block)) in items.iter().enumerate() {
            starts.push(text.len());
            // two blocks that did not stand together where they came from get a blank line between them, unless the first ends in one
            let together = items.get(n + 1).is_none_or(|(next_mine, y, _)| next_mine == mine_one && *y == x + 1);
            if together || block.ends_with("\n\n") || block.trim().is_empty() {
                text.push_str(block);
            } else {
                text.push_str(block.trim_end());
                text.push_str("\n\n");
            }
        }
        // the text ends as this window's did, when the last block is not this window's last
        if items.last().is_some_and(|(mine_one, x, _)| !(*mine_one && *x + 1 == self.mine_len)) {
            let cut = text.trim_end().len();
            text.truncate(cut);
            if !text.is_empty() && (self.mine_ends_nl || (self.mine_empty && self.theirs_ends_nl)) {
                text.push('\n');
            }
        }
        let c_byte_starts = conflict_starts
            .into_iter()
            .map(|at| starts.get(at).or(starts.last()).copied().unwrap_or(0))
            .collect();
        (text, c_byte_starts)
    }
}

/// The three texts merged.
#[derive(Clone, Debug, PartialEq)]
pub struct Merged {
    pub text: String,
    pub conflicts: Vec<Conflict>,
    plan: Plan,
}

impl Merged {
    /// Reconstructs the merged text using one `Pick` per conflict (defaults to `Pick::Mine` for any omitted index).
    pub fn resolve(&self, picks: &[Pick]) -> String {
        self.plan.render(picks).0
    }
}

/// A text as its blocks, each with the blank lines after it. What
/// stands before the first block is a block of its own, the first, so
/// it is merged as any other is: it may be empty.
fn parts<'a>(kind: &str, text: &'a str) -> Vec<&'a str> {
    let at = crate::here::blocks(kind, text);
    let first = at.first().map_or(text.len(), |r| r.start);
    let starts: Vec<usize> = at.iter().map(|r| r.start).chain([text.len()]).collect();
    std::iter::once(&text[..first]).chain(starts.windows(2).map(|w| &text[w[0]..w[1]])).collect()
}

/// A run of the base's blocks that one side replaced with a run of its
/// own. Either run may be empty: blocks written in, or blocks cut.
#[derive(Clone, Copy, Debug)]
struct Hunk {
    base: (usize, usize),
    side: (usize, usize),
}

impl Hunk {
    /// Whether two sides' changes cannot both be made: they replace some
    /// of the same blocks, or one writes inside what the other replaced,
    /// or both write at the same point. Changes that only touch do not.
    fn meets(&self, from: usize, to: usize) -> bool {
        let (a, b) = self.base;
        (a < to && from < b) || (a == b && from == to && a == from)
    }
}

/// What a side changed of the base, in order. Blocks are the same when
/// their text is, whatever blank lines follow.
fn hunks(base: &[&str], side: &[&str]) -> Vec<Hunk> {
    let (mut out, mut b0, mut s0) = (Vec::new(), 0, 0);
    for (b1, s1) in crate::scrub::same(base, side).into_iter().chain([(base.len(), side.len())]) {
        if b1 > b0 || s1 > s0 {
            out.push(Hunk { base: (b0, b1), side: (s0, s1) });
        }
        (b0, s0) = (b1 + 1, s1 + 1);
    }
    out
}

/// Merges this window's text and the other's, both made from `base`.
///
/// Each side's changes are runs of blocks it replaced. A run only one
/// side changed is taken from that side. Where the two sides' runs
/// meet, this window's blocks stand for the whole of it, and the
/// other's are handed back as a conflict: nothing either side wrote is
/// dropped without being said. Every block of the base that neither
/// side changed is kept, as this window has it.
// ponytail: blocks are alike only when their text is the same, and a block one side moved is a cut and a write. Two sides that move the same block to different places leave it twice. A merge that knows a move is the fix
/// The merge, or nothing when it cannot be trusted: a block was moved, or
/// a text stands more than once, in a way the merge would lose or double.
/// Then the owner chooses between the two whole, as before there was a merge.
pub fn safe(kind: &str, base: &str, mine: &str, theirs: &str) -> Option<Merged> {
    Some(walk(kind, base, mine, theirs)).filter(|w| w.1).map(|w| w.0)
}

/// Whether `kind` is a line-oriented text format that uses line-level 3-way auto-merge
/// (ported from commit 199ab92f `looseKind` in `ui-src/lattice/35-pages.js`).
/// Structured document formats (`fodt`, `fods`, `geojson`) keep strict single-span merge.
pub fn loose_kind(kind: &str) -> bool {
    !matches!(kind, "fodt" | "fods" | "geojson")
}

/// Three-way merge of one changed stretch on each side (ported from commit 199ab92f `spanMerge`).
pub fn span_merge(b: &str, o: &str, t: &str, loose: bool) -> Option<String> {
    if o == b || t == o {
        return Some(t.to_owned());
    }
    if t == b {
        return Some(o.to_owned());
    }
    fn span<'a>(b: &str, x: &'a str) -> (usize, usize, &'a str) {
        let bb = b.as_bytes();
        let xb = x.as_bytes();
        let n = bb.len().min(xb.len());
        let mut p = 0;
        while p < n && bb[p] == xb[p] {
            p += 1;
        }
        while p > 0 && (!b.is_char_boundary(p) || !x.is_char_boundary(p)) {
            p -= 1;
        }
        let mut q = 0;
        while q < n - p && bb[bb.len() - 1 - q] == xb[xb.len() - 1 - q] {
            q += 1;
        }
        while q > 0 && (!b.is_char_boundary(bb.len() - q) || !x.is_char_boundary(xb.len() - q)) {
            q -= 1;
        }
        (p, bb.len() - q, &x[p..xb.len() - q])
    }
    let a = span(b, o);
    let c = span(b, t);
    let join = |x: (usize, usize, &str), y: (usize, usize, &str)| -> String {
        format!("{}{}{}{}{}", &b[..x.0], x.2, &b[x.1..y.0], y.2, &b[y.1..])
    };
    if a.1 < c.0 {
        return Some(join(a, c));
    }
    if c.1 < a.0 {
        return Some(join(c, a));
    }
    if !loose {
        return None;
    }
    // Both inserted at the same point and deleted nothing.
    if a.0 == a.1 && c.0 == c.1 && a.0 == c.0 {
        if a.2.starts_with(c.2) {
            return Some(o.to_owned());
        }
        if c.2.starts_with(a.2) {
            return Some(t.to_owned());
        }
        if a.0 > 0 && b.as_bytes()[a.0 - 1] != b'\n' {
            return None;
        }
        let sep = if c.2.ends_with('\n') { "" } else { "\n" };
        return Some(format!("{}{}{}{}{}", &b[..a.0], c.2, sep, a.2, &b[a.0..]));
    }
    // Stretches meet at a boundary without sharing deleted text of `b`.
    if a.1 == c.0 && a.0 < c.0 {
        return Some(join(a, c));
    }
    if c.1 == a.0 && c.0 < a.0 {
        return Some(join(c, a));
    }
    if a.0 == a.1 && a.0 == c.0 {
        return Some(join(a, c));
    }
    if c.0 == c.1 && c.0 == a.0 {
        return Some(join(c, a));
    }
    None
}

const MERGE_CELLS: usize = 4_000_000;

/// Line-level hunks `(from, to, replacement_lines)` of `x` relative to `b`.
fn line_hunks<'a>(b: &[&'a str], x: &[&'a str]) -> Option<Vec<(usize, usize, Vec<&'a str>)>> {
    let n = b.len().min(x.len());
    let mut p = 0;
    while p < n && b[p] == x[p] {
        p += 1;
    }
    let mut q = 0;
    while q < n - p && b[b.len() - 1 - q] == x[x.len() - 1 - q] {
        q += 1;
    }
    let bm = &b[p..b.len() - q];
    let xm = &x[p..x.len() - q];
    if bm.is_empty() || xm.is_empty() {
        return Some(if !bm.is_empty() || !xm.is_empty() { vec![(p, p + bm.len(), xm.to_vec())] } else { Vec::new() });
    }
    if bm.len().saturating_mul(xm.len()) > MERGE_CELLS {
        return None;
    }
    let w = xm.len() + 1;
    let mut lcs = vec![0u32; (bm.len() + 1) * w];
    for i in (0..bm.len()).rev() {
        for j in (0..xm.len()).rev() {
            lcs[i * w + j] = if bm[i] == xm[j] {
                lcs[(i + 1) * w + j + 1] + 1
            } else {
                lcs[(i + 1) * w + j].max(lcs[i * w + j + 1])
            };
        }
    }
    let mut out = Vec::new();
    let (mut i, mut j) = (0usize, 0usize);
    let (mut hi, mut hj): (Option<usize>, usize) = (None, 0);
    while i < bm.len() || j < xm.len() {
        if i < bm.len() && j < xm.len() && bm[i] == xm[j] {
            if let Some(start_i) = hi.take() {
                out.push((p + start_i, p + i, xm[hj..j].to_vec()));
            }
            i += 1;
            j += 1;
            continue;
        }
        if hi.is_none() {
            hi = Some(i);
            hj = j;
        }
        if j < xm.len() && (i == bm.len() || lcs[i * w + j + 1] >= lcs[(i + 1) * w + j]) {
            j += 1;
        } else {
            i += 1;
        }
    }
    if let Some(start_i) = hi {
        out.push((p + start_i, p + i, xm[hj..j].to_vec()));
    }
    Some(out)
}

/// Line-level three-way auto-merge ported from commit 199ab92f (`merge3` in `35-pages.js`).
/// Returns `Some(merged)` when both sides merge cleanly without conflict, or `None` on conflict.
pub fn merge_lines(kind: &str, base: &str, mine: &str, theirs: &str) -> Option<String> {
    if mine == base || theirs == mine {
        return Some(theirs.to_owned());
    }
    if theirs == base {
        return Some(mine.to_owned());
    }
    let loose = loose_kind(kind);
    if !loose {
        return span_merge(base, mine, theirs, false);
    }
    fn split(s: &str) -> Vec<&str> {
        s.split_inclusive('\n').collect()
    }
    let (b, o, t) = (split(base), split(mine), split(theirs));
    let (Some(ho), Some(ht)) = (line_hunks(&b, &o), line_hunks(&b, &t)) else {
        return span_merge(base, mine, theirs, true);
    };
    let mut out = String::with_capacity(base.len().max(mine.len()).max(theirs.len()));
    let (mut at, mut i, mut j) = (0usize, 0usize, 0usize);
    while i < ho.len() || j < ht.len() {
        let (from, mut to) = if j >= ht.len() || (i < ho.len() && ho[i].0 <= ht[j].0) {
            (ho[i].0, ho[i].1)
        } else {
            (ht[j].0, ht[j].1)
        };
        let mut hm = Vec::new();
        let mut ht_grp = Vec::new();
        let mut grew = true;
        while grew {
            grew = false;
            while i < ho.len() && ho[i].0 <= to {
                to = to.max(ho[i].1);
                hm.push(&ho[i]);
                i += 1;
                grew = true;
            }
            while j < ht.len() && ht[j].0 <= to {
                to = to.max(ht[j].1);
                ht_grp.push(&ht[j]);
                j += 1;
                grew = true;
            }
        }
        let put = |hs: &[&(usize, usize, Vec<&str>)]| -> String {
            let mut s = String::new();
            let mut k = from;
            for h in hs {
                for l in &b[k..h.0] {
                    s.push_str(l);
                }
                for l in &h.2 {
                    s.push_str(l);
                }
                k = h.1;
            }
            for l in &b[k..to] {
                s.push_str(l);
            }
            s
        };
        let base_part: String = b[from..to].concat();
        let part = span_merge(&base_part, &put(&hm), &put(&ht_grp), true)?;
        for l in &b[at..from] {
            out.push_str(l);
        }
        out.push_str(&part);
        at = to;
    }
    for l in &b[at..] {
        out.push_str(l);
    }
    Some(out)
}

/// The merge whether it can be trusted or not.
#[cfg(test)]
fn merge3(kind: &str, base: &str, mine: &str, theirs: &str) -> Merged {
    walk(kind, base, mine, theirs).0
}

/// The merge, and whether every text of the base stands in it as often as it should.
fn walk(kind: &str, base: &str, mine: &str, theirs: &str) -> (Merged, bool) {
    let (b, m, t) = (parts(kind, base), parts(kind, mine), parts(kind, theirs));
    let trim = |v: &[&'_ str]| -> Vec<String> { v.iter().map(|s| s.trim_end().to_owned()).collect() };
    let (bt, mt, tt) = (trim(&b), trim(&m), trim(&t));
    fn refs(v: &[String]) -> Vec<&str> {
        v.iter().map(String::as_str).collect()
    }
    let (hm, ht) = (hunks(&refs(&bt), &refs(&mt)), hunks(&refs(&bt), &refs(&tt)));
    // each block put out, with the side and place it came from
    let mut out: Vec<(bool, usize)> = Vec::new();
    let mut steps: Vec<Step> = Vec::new();
    let mut marks = Vec::new();
    let to_owned_blocks = |is_m: bool, range: std::ops::Range<usize>, src: &[&str]| -> Vec<(bool, usize, String)> {
        range.map(|x| (is_m, x, src[x].to_owned())).collect()
    };
    // where the walk stands in the base, and in each side, and the next change of each
    let (mut i, mut mp, mut tp, mut im, mut it) = (0usize, 0usize, 0usize, 0usize, 0usize);
    loop {
        // the next change of either side, a write at a point before a replacement from it
        let next = [hm.get(im), ht.get(it)].into_iter().flatten().map(|h| h.base).min();
        let Some((g0, first_end)) = next else {
            out.extend((mp..m.len()).map(|x| (true, x)));
            if mp < m.len() {
                steps.push(Step::Clean(to_owned_blocks(true, mp..m.len(), &m)));
            }
            break;
        };
        // what stands unchanged before it, as this window has it
        if g0 > i {
            out.extend((mp..mp + (g0 - i)).map(|x| (true, x)));
            steps.push(Step::Clean(to_owned_blocks(true, mp..mp + (g0 - i), &m)));
        }
        (mp, tp) = (mp + (g0 - i), tp + (g0 - i));
        // the change, and every change of either side that meets it
        let (mut g1, mut mine_in, mut theirs_in) = (first_end, Vec::new(), Vec::new());
        // it starts with one side's change, this window's when both have the same one
        if hm.get(im).is_some_and(|h| h.base == (g0, first_end)) {
            mine_in.push(hm[im]);
            im += 1;
        } else {
            theirs_in.push(ht[it]);
            it += 1;
        }
        loop {
            let before = mine_in.len() + theirs_in.len();
            while let Some(h) = hm.get(im).filter(|h| h.meets(g0, g1)) {
                mine_in.push(*h);
                (g1, im) = (g1.max(h.base.1), im + 1);
            }
            while let Some(h) = ht.get(it).filter(|h| h.meets(g0, g1)) {
                theirs_in.push(*h);
                (g1, it) = (g1.max(h.base.1), it + 1);
            }
            if mine_in.len() + theirs_in.len() == before {
                break;
            }
        }
        // each side's blocks for the whole of it: its own where it changed, the base's between
        let end = |taken: &[Hunk], at: usize| taken.last().map_or(at + (g1 - g0), |h| h.side.1 + (g1 - h.base.1));
        let (m1, t1) = (end(&mine_in, mp), end(&theirs_in, tp));
        match (mine_in.is_empty(), theirs_in.is_empty()) {
            (false, true) => {
                out.extend((mp..m1).map(|x| (true, x)));
                if mp < m1 {
                    steps.push(Step::Clean(to_owned_blocks(true, mp..m1, &m)));
                }
            }
            (true, false) => {
                out.extend((tp..t1).map(|x| (false, x)));
                if tp < t1 {
                    steps.push(Step::Clean(to_owned_blocks(false, tp..t1, &t)));
                }
            }
            _ => {
                if mt[mp..m1] != tt[tp..t1] {
                    marks.push((mt[mp..m1].join("\n\n"), tt[tp..t1].join("\n\n")));
                    steps.push(Step::Conflict {
                        mine: to_owned_blocks(true, mp..m1, &m),
                        theirs: to_owned_blocks(false, tp..t1, &t),
                    });
                } else if mp < m1 {
                    steps.push(Step::Clean(to_owned_blocks(true, mp..m1, &m)));
                }
                out.extend((mp..m1).map(|x| (true, x)));
            }
        }
        (i, mp, tp) = (g1, m1, t1);
    }
    // The walk knows a block by where it stands, so a block one side
    // moved, or a text that stands more than once, can come out a time
    // too many or too few. Each text of the base is counted in all four.
    // What neither side changed the count of stands as often as it did,
    // and what one side alone changed the count of stands as often as
    // that side has it. Where both wrote, this window's stays, so only
    // its count is held to then.
    // ponytail: a merge that fails this is not mended, it is not made. A diff that knows a move is the fix
    fn counts<'a>(v: impl Iterator<Item = &'a str>) -> std::collections::HashMap<&'a str, usize> {
        let mut n = std::collections::HashMap::new();
        for x in v {
            *n.entry(x).or_default() += 1;
        }
        n
    }
    let (cm, ct) = (counts(mt.iter().map(String::as_str)), counts(tt.iter().map(String::as_str)));
    let co = counts(out.iter().map(|o| if o.0 { mt[o.1].as_str() } else { tt[o.1].as_str() }));
    let sound = counts(bt.iter().map(String::as_str)).into_iter().filter(|(x, _)| !x.is_empty()).all(|(x, b)| {
        let at = |c: &std::collections::HashMap<&str, usize>| c.get(x).copied().unwrap_or(0);
        let (m, t, o) = (at(&cm), at(&ct), at(&co));
        if t == b {
            o == m
        } else if m == b {
            // theirs, or as far towards this window's as what was kept over theirs goes
            o == t || (!marks.is_empty() && o >= m.min(t) && o <= m.max(t))
        } else {
            // both changed how often it stands: no more than either has it, and no fewer, unless this window's was kept over theirs
            (m > b || t > b || o <= m.max(t)) && (o >= m.min(t) || !marks.is_empty())
        }
    });
    let plan = Plan {
        steps,
        mine_len: m.len(),
        mine_ends_nl: mine.ends_with('\n'),
        mine_empty: mine.is_empty(),
        theirs_ends_nl: theirs.ends_with('\n'),
    };
    let (text, c_starts) = plan.render(&[]);
    let conflicts = marks
        .into_iter()
        .zip(c_starts)
        .map(|((mine, theirs), start)| {
            let place = crate::here::place(kind, &text, start);
            Conflict { place, mine, theirs }
        })
        .collect();
    (Merged { text, conflicts, plan }, sound)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "# The shed\n\nA plan.\n\n## Site\n\nBehind the tree.\n\n## Cost\n\n- Timber\n";

    #[test]
    fn what_each_changed_alone_is_kept_from_both() {
        let mine = BASE.replace("A plan.", "A plan, done by June.");
        let theirs = BASE.replace("- Timber", "- Timber\n- Felt").replace("## Cost", "## Paint\n\nGreen.\n\n## Cost");
        let got = merge3("md", BASE, &mine, &theirs);
        assert_eq!(got.text, "# The shed\n\nA plan, done by June.\n\n## Site\n\nBehind the tree.\n\n## Paint\n\nGreen.\n\n## Cost\n\n- Timber\n- Felt\n");
        assert!(got.conflicts.is_empty());
        // and the same the other way round
        assert_eq!(merge3("md", BASE, &theirs, &mine).text, got.text);
    }

    #[test]
    fn nothing_changed_on_one_side_is_the_other_side_whole() {
        let theirs = BASE.replace("Behind the tree.", "Behind the apple tree.");
        assert_eq!(merge3("md", BASE, BASE, &theirs).text, theirs);
        let same_side = merge3("md", BASE, &theirs, BASE);
        assert_eq!((same_side.text, same_side.conflicts), (theirs.clone(), Vec::new()));
        assert_eq!(merge3("md", BASE, &theirs, &theirs).conflicts, []);
        assert_eq!(merge3("md", BASE, &theirs, &theirs).text, theirs);
        // typed here, in a text nobody else touched: not a letter is moved
        let mine = "# The shed\nA plan.\n\n\n\n## Site\nBehind the tree.\n## Cost\n- Timber";
        assert_eq!(merge3("md", mine, mine, mine).text, mine);
    }

    #[test]
    fn a_block_both_changed_keeps_this_windows_and_hands_back_the_others() {
        let mine = BASE.replace("Behind the tree.", "Behind the apple tree.").replace("- Timber", "- Timber\n- Screws");
        let theirs = BASE.replace("Behind the tree.", "Beside the wall.");
        let got = merge3("md", BASE, &mine, &theirs);
        assert_eq!(got.text, mine, "this window's text stands where both wrote");
        assert_eq!(got.conflicts, [Conflict { place: "site\u{1f}1".into(), mine: "Behind the apple tree.".into(), theirs: "Beside the wall.".into() }]);
    }

    #[test]
    fn a_block_cut_by_one_and_left_by_the_other_is_cut() {
        let theirs = BASE.replace("## Site\n\nBehind the tree.\n\n", "");
        let mine = BASE.replace("A plan.", "A better plan.");
        let got = merge3("md", BASE, &mine, &theirs);
        assert_eq!(got.text, "# The shed\n\nA better plan.\n\n## Cost\n\n- Timber\n");
        assert!(got.conflicts.is_empty());
        // one adds at the end where the base had no blank line after its last block
        let (base, mine, theirs) = ("One.", "One.\n\nTwo.", "Zero.\n\nOne.");
        assert_eq!(merge3("md", base, mine, theirs).text, "Zero.\n\nOne.\n\nTwo.");
    }

    #[test]
    fn a_block_changed_by_one_and_cut_by_the_other_is_said() {
        let mine = BASE.replace("Behind the tree.", "Behind the apple tree.");
        let theirs = BASE.replace("Behind the tree.\n\n", "");
        let got = merge3("md", BASE, &mine, &theirs);
        assert_eq!(got.text, mine);
        assert_eq!(got.conflicts, [Conflict { place: "site\u{1f}1".into(), mine: "Behind the apple tree.".into(), theirs: String::new() }]);
        // and cut here, changed there: the cut stands and theirs is handed back
        let got = merge3("md", BASE, &theirs, &mine);
        assert_eq!(got.text, theirs);
        assert_eq!((got.conflicts.len(), got.conflicts[0].theirs.as_str(), got.conflicts[0].mine.as_str()), (1, "Behind the apple tree.", ""));
    }

    /// Every block of every text, for saying nothing was lost.
    fn has_all(text: &str, blocks: &[&str]) -> bool {
        blocks.iter().all(|b| text.contains(b))
    }

    #[test]
    fn a_block_written_beside_one_the_other_changed_loses_neither() {
        // found by a review on 2026-11-20: the paragraph B went, and its change with it
        let (base, mine, theirs) = ("A.\n\nB.\n\nC.\n", "A.\n\nX.\n\nB.\n\nC.\n", "A.\n\nB changed.\n\nC.\n");
        let got = merge3("md", base, mine, theirs);
        assert_eq!(got.text, "A.\n\nX.\n\nB changed.\n\nC.\n");
        assert!(got.conflicts.is_empty());
        // and the other way round
        assert_eq!(merge3("md", base, theirs, mine).text, got.text);
        // edits to blocks next to each other are both kept
        let got = merge3("md", base, "A mine.\n\nB.\n\nC.\n", "A.\n\nB theirs.\n\nC.\n");
        assert_eq!((got.text.as_str(), got.conflicts.len()), ("A mine.\n\nB theirs.\n\nC.\n", 0));
    }

    #[test]
    fn where_changes_meet_nothing_is_put_twice_and_the_other_side_is_said() {
        let base = "A.\n\nB.\n\nC.\n";
        // this window changed B, they changed A and B
        let got = merge3("md", base, "A.\n\nB mine.\n\nC.\n", "A theirs.\n\nB theirs.\n\nC.\n");
        assert_eq!(got.text, "A.\n\nB mine.\n\nC.\n");
        assert_eq!(got.conflicts, [Conflict { place: "\u{1f}1".into(), mine: "A.\n\nB mine.".into(), theirs: "A theirs.\n\nB theirs.".into() }]);
        // this window cut B, they changed A and B: the cut stands, and what they wrote is handed back
        let got = merge3("md", base, "A.\n\nC.\n", "A theirs.\n\nB theirs.\n\nC.\n");
        assert_eq!((got.text.as_str(), got.conflicts.len()), ("A.\n\nC.\n", 1));
        assert_eq!(got.conflicts[0].theirs, "A theirs.\n\nB theirs.");
        // this window changed A and B, they cut B
        let got = merge3("md", base, "A mine.\n\nB mine.\n\nC.\n", "A.\n\nC.\n");
        assert_eq!((got.text.as_str(), got.conflicts.len()), ("A mine.\n\nB mine.\n\nC.\n", 1));
        // both wrote at the same point
        let got = merge3("md", base, "A.\n\nX.\n\nB.\n\nC.\n", "A.\n\nY.\n\nB.\n\nC.\n");
        assert_eq!((got.text.as_str(), got.conflicts.len(), got.conflicts[0].theirs.as_str()), ("A.\n\nX.\n\nB.\n\nC.\n", 1, "Y."));
    }

    #[test]
    fn nothing_either_side_wrote_goes_without_a_word() {
        // every pair of small edits to a four block page: what is not in the text is in a conflict
        let base = ["A.", "B.", "C.", "D."];
        let edits: Vec<Vec<&str>> = vec![
            vec!["A.", "B.", "C.", "D."],
            vec!["A1.", "B.", "C.", "D."],
            vec!["A.", "B1.", "C.", "D."],
            vec!["A.", "C.", "D."],
            vec!["A.", "B.", "D."],
            vec!["N.", "A.", "B.", "C.", "D."],
            vec!["A.", "N.", "B.", "C.", "D."],
            vec!["A.", "B.", "C.", "D.", "N."],
            vec!["A.", "B1.", "C1.", "D."],
            vec!["B.", "C.", "D."],
            vec![],
        ];
        let join = |v: &[&str]| if v.is_empty() { String::new() } else { format!("{}\n", v.join("\n\n")) };
        for mine in &edits {
            for theirs in &edits {
                let got = merge3("md", &join(&base), &join(mine), &join(theirs));
                let said: String = got.conflicts.iter().map(|c| format!("{}\n{}\n", c.mine, c.theirs)).collect();
                for wrote in mine.iter().chain(theirs.iter()).filter(|b| !base.contains(b)) {
                    assert!(got.text.contains(wrote) || said.contains(wrote), "{wrote} lost: {mine:?} with {theirs:?} gave {:?}", got.text);
                }
                // a block of the base that neither side changed or cut is still there, once
                for kept in base.iter().filter(|b| mine.contains(b) && theirs.contains(b)) {
                    assert_eq!(got.text.matches(kept).count(), 1, "{kept}: {mine:?} with {theirs:?} gave {:?}", got.text);
                }
                // and this window's text is what stands wherever there is a conflict
                assert!(has_all(&got.text, &got.conflicts.iter().flat_map(|c| c.mine.split("\n\n")).filter(|s| !s.is_empty()).collect::<Vec<_>>()));
            }
        }
    }

    #[test]
    fn what_stands_before_the_first_block_is_merged_too() {
        // a link's address, written before any block, changed by them while this window wrote at the end
        let base = "[a]: http://x\n\nA [a].\n";
        let got = merge3("md", base, "[a]: http://x\n\nA [a].\n\nMore.\n", "[a]: http://y\n\nA [a].\n");
        assert!(got.text.contains("http://y") && got.text.contains("More."), "{:?}", got.text);
        // blank lines this window keeps between its blocks stay as they are
        let got = merge3("js", "a = 1\n\n\nb = 2\n\nc = 3\n", "a = 1\n\n\nb = 2\n\nc = 3\n", "a = 1\n\n\nb = 2\n\nc = 30\n");
        assert_eq!(got.text, "a = 1\n\n\nb = 2\n\nc = 30\n");
    }

    #[test]
    fn a_merge_that_would_double_or_lose_a_block_is_not_made() {
        // both moved a block alike, which the walk would put twice
        assert_eq!(safe("md", "C.\n\nD.\n\nE.", "D.\n\nC.", "D.\n\nC.\n\nE."), None);
        // this window cut a block and they moved it: it would come back
        assert_eq!(safe("md", "A.\n\nB.\n", "B.\n", "B.\n\nA.\n"), None);
        // this window moved a block and they cut it: it would stay without a word
        assert_eq!(safe("md", "x\n\ny\n", "y\n\nx\n", "y\n"), None);
        // a text that stands twice, and one of the two would go
        assert_eq!(safe("md", "x\n\nx\n\ny\n", "x\n\ny\n\nx\n", "y\n\nx\n\ny\n\nx\n"), None);
        assert_eq!(safe("md", "A.\n\nx\n\nx\n", "M.\n\nx\n\nE1.\n", "A.\n\nx\n\nE2.\n"), None);
        // a block neither touched that would be left only in what is handed back
        assert_eq!(safe("md", "A.\n\nB.\n\nC.\n", "A.\n", "B.\n\nA.\n"), None);
    }

    #[test]
    fn a_plain_merge_is_made() {
        let m = safe("md", "A.\n\nB.\n\nC.\n", "A mine.\n\nB.\n\nC.\n", "A.\n\nB.\n\nC theirs.\n").unwrap();
        assert_eq!((m.text.as_str(), m.conflicts.len()), ("A mine.\n\nB.\n\nC theirs.\n", 0));
        // a rule each side wrote beside its own writing: all three stay
        let m = safe("md", "Intro.\n\n---\n\nEnd.\n", "Intro.\n\n---\n\nEnd.\n\n---\n\nMine.\n", "Theirs.\n\n---\n\nIntro.\n\n---\n\nEnd.\n").unwrap();
        assert_eq!(m.text.matches("---").count(), 3, "{}", m.text);
        // both wrote in one block: this window's stays and theirs is handed back
        let m = safe("md", "A.\n\nB.\n", "A mine.\n\nB.\n", "A theirs.\n\nB.\n").unwrap();
        assert_eq!((m.text.as_str(), m.conflicts.len()), ("A mine.\n\nB.\n", 1));
        // one cut a block the other left, beside a block both wrote
        assert!(safe("md", "Base0.\n\nBase1.", "Base1.", "").is_some());
    }

    /// Every page of up to `most` blocks from `of`, as texts.
    fn pages(of: &[&str], most: usize) -> Vec<String> {
        let mut all = vec![Vec::<&str>::new()];
        let mut from = 0;
        for _ in 0..most {
            let upto = all.len();
            for i in from..upto {
                for w in of {
                    let mut next = all[i].clone();
                    next.push(w);
                    all.push(next);
                }
            }
            from = upto;
        }
        all.into_iter().map(|p| p.join("\n\n")).collect()
    }

    #[test]
    fn a_merge_that_is_made_holds_every_block_as_often_as_it_should() {
        let count = |text: &str, w: &str| text.split("\n\n").filter(|b| b.trim() == w).count();
        let (mut made, mut not) = (0, 0);
        for base in pages(&["x", "y"], 3) {
            for mine in pages(&["x", "y", "z"], 3) {
                for theirs in pages(&["x", "y", "z"], 3) {
                    let Some(m) = safe("txt", &base, &mine, &theirs) else {
                        not += 1;
                        continue;
                    };
                    made += 1;
                    let case = format!("{base:?} {mine:?} {theirs:?} -> {:?}", m.text);
                    for w in ["x", "y", "z"] {
                        let (b, mi, th, o) = (count(&base, w), count(&mine, w), count(&theirs, w), count(&m.text, w));
                        let handed = m.conflicts.iter().any(|c| count(&c.theirs, w) > 0);
                        // what either wrote is in the text or handed back
                        assert!(o > 0 || handed || (mi == 0 && th == 0) || b > 0, "lost {w}: {case}");
                        if th == b {
                            assert_eq!(o, mi, "this window's {w}: {case}");
                        } else if mi == b && m.conflicts.is_empty() {
                            assert_eq!(o, th, "their {w}: {case}");
                        }
                        if b > 0 && mi <= b && th <= b {
                            assert!(o <= mi.max(th), "a {w} too many: {case}");
                        }
                    }
                    if mine == base {
                        assert_eq!(m.text.trim_end(), theirs.trim_end(), "{case}");
                    }
                    if theirs == base {
                        assert_eq!(m.text, mine, "{case}");
                    }
                }
            }
        }
        // most are made: the refusals are the moves and the repeats
        assert!(made > not * 3, "{made} made, {not} not");
    }

    #[test]
    fn edits_cuts_and_writes_of_blocks_that_stand_once_are_always_merged() {
        let base = ["A.", "B.", "C.", "D.", "E."];
        // each side does one thing to each block: 0 leaves it, 1 edits it, 2 cuts it, 3 writes a block after it
        let side = |ops: usize, tag: &str| -> String {
            let mut out = Vec::new();
            for (i, b) in base.iter().enumerate() {
                match (ops >> (2 * i)) & 3 {
                    1 => out.push(format!("{b} {tag}{i}")),
                    2 => {}
                    3 => out.extend([(*b).to_owned(), format!("new {tag}{i}")]),
                    _ => out.push((*b).to_owned()),
                }
            }
            out.join("\n\n")
        };
        for a in 0..1024 {
            for b in (0..1024).step_by(7) {
                assert!(safe("md", &base.join("\n\n"), &side(a, "m"), &side(b, "t")).is_some(), "{a} {b}");
            }
        }
    }

    #[test]
    fn source_is_merged_by_its_runs_of_lines() {
        let base = "a = 1\n\nb = 2\n\nc = 3\n";
        let got = merge3("js", base, &base.replace("a = 1", "a = 10"), &base.replace("c = 3", "c = 30"));
        assert_eq!((got.text.as_str(), got.conflicts.len()), ("a = 10\n\nb = 2\n\nc = 30\n", 0));
        assert_eq!(merge3("js", "", "", "x = 1\n").text, "x = 1\n");
    }

    #[test]
    fn resolve_picks_mine_theirs_or_both_per_conflict() {
        let mine = BASE
            .replace("A plan.", "Mine plan.")
            .replace("Behind the tree.", "Mine site.");
        let theirs = BASE
            .replace("A plan.", "Their plan.")
            .replace("Behind the tree.", "Their site.")
            .replace("- Timber", "- Timber\n- Nails");
        let m = safe("md", BASE, &mine, &theirs).unwrap();
        assert_eq!(m.conflicts.len(), 2);
        // default (all Mine) matches m.text byte-for-byte
        assert_eq!(m.resolve(&[Pick::Mine, Pick::Mine]), m.text);
        // mix: first conflict takes Theirs, second takes Both; non-conflicting Nails is preserved
        let mixed = m.resolve(&[Pick::Theirs, Pick::Both]);
        assert!(mixed.contains("Their plan."), "{mixed}");
        assert!(!mixed.contains("Mine plan."), "{mixed}");
        assert!(mixed.contains("Mine site.\n\nTheir site."), "{mixed}");
        assert!(mixed.contains("- Nails"), "{mixed}");
        // deletion conflict: picking the empty side omits the block cleanly
        let del_theirs = BASE.replace("Behind the tree.\n\n", "");
        let m2 = safe("md", BASE, &BASE.replace("Behind the tree.", "Mine site."), &del_theirs).unwrap();
        assert_eq!(m2.conflicts.len(), 1);
        assert_eq!(m2.resolve(&[Pick::Theirs]), del_theirs);
        assert_eq!(m2.resolve(&[Pick::Both]), BASE.replace("Behind the tree.", "Mine site."));
        // deletion conflict where mine deleted the block under ## Site right before ## Cost stays attributed to ## Site
        let m3 = safe("md", BASE, &del_theirs, &BASE.replace("Behind the tree.", "Their site.")).unwrap();
        assert_eq!(m3.conflicts.len(), 1);
        assert!(m3.conflicts[0].place.starts_with("site\u{1f}"), "got {}", m3.conflicts[0].place);
        // deleting all blocks via Pick::Theirs yields empty string, not "\n"
        let m4 = safe("md", "A.\n", "A mine.\n", "").unwrap();
        assert_eq!(m4.resolve(&[Pick::Theirs]), "");
    }

    #[test]
    fn phase3d_line_level_3way_auto_merge() {
        // Disjoint line edits inside the same paragraph merge cleanly.
        let base = "line 1\nline 2\nline 3\nline 4\n";
        let mine = "line 1 mine\nline 2\nline 3\nline 4\n";
        let theirs = "line 1\nline 2\nline 3\nline 4 theirs\n";
        assert_eq!(merge_lines("md", base, mine, theirs).as_deref(), Some("line 1 mine\nline 2\nline 3\nline 4 theirs\n"));

        // Identical edits on the same line resolve cleanly without conflict.
        assert_eq!(merge_lines("md", base, mine, mine).as_deref(), Some(mine));

        // Overlapping edits to the same line return None (conflict).
        let mine_c = "line 1\nline 2 mine\nline 3\nline 4\n";
        let theirs_c = "line 1\nline 2 theirs\nline 3\nline 4\n";
        assert_eq!(merge_lines("md", base, mine_c, theirs_c), None);

        // Structured/strict kinds (geojson, fodt, fods) refuse same-point/adjacent insertions while loose kinds (md, text, gmi) merge them.
        let b_adj = "alpha\n";
        let m_adj = "alpha\nmine\n";
        let t_adj = "alpha\ntheirs\n";
        assert_eq!(merge_lines("geojson", b_adj, m_adj, t_adj), None);
        assert_eq!(merge_lines("fodt", b_adj, m_adj, t_adj), None);
        assert_eq!(merge_lines("fods", b_adj, m_adj, t_adj), None);
        assert_eq!(merge_lines("md", b_adj, m_adj, t_adj).as_deref(), Some("alpha\ntheirs\nmine\n"));
        assert!(merge_lines("text", b_adj, m_adj, t_adj).is_some());
        assert!(merge_lines("gmi", b_adj, m_adj, t_adj).is_some());
    }
}

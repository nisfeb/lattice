//! The sentence a page links from, for the Links tab: read out of the page's
//! own source, already on this device, with its marks taken off.

use crate::md;
use std::ops::Range;

/// How much of a long sentence is kept on each side of the link, in characters.
const AROUND: usize = 80;

/// The first sentence of `src` that says something and links to a page `hit` answers for, and
/// where the link's words are in it. A link that says only a page's path is called by `title`. None when the
/// link stands alone, as in a list of links.
pub fn sentence(src: &str, hit: &dyn Fn(&str) -> bool, title: &dyn Fn(&str) -> String) -> Option<(String, Range<usize>)> {
    let mut part = String::new();
    let mut fence: Option<&str> = None;
    for line in src.lines().chain([""]) {
        let l = line.trim();
        let mark = if l.starts_with("```") { Some("```") } else if l.starts_with("~~~") { Some("~~~") } else { None };
        if fence.is_some() {
            if mark == fence {
                fence = None;
            }
            continue;
        }
        let words = bare(l);
        // a blank line, a fence, or a line with a marker of its own ends what came before it
        if l.is_empty() || mark.is_some() || words.len() != l.len() || l.starts_with('|') {
            if let Some(found) = in_part(&part, hit, title) {
                return Some(found);
            }
            part.clear();
        }
        fence = mark;
        if mark.is_none() {
            if !part.is_empty() {
                part.push(' ');
            }
            part.push_str(words);
        }
    }
    None
}

/// A line without what makes it a list item, a task, a quote or a heading.
fn bare(line: &str) -> &str {
    let mut l = line;
    loop {
        let digits = l.len() - l.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let numbered = (digits > 0).then(|| l[digits..].strip_prefix(". ").or_else(|| l[digits..].strip_prefix(") "))).flatten();
        let next = ["> ", "- ", "* ", "+ ", "[ ] ", "[x] ", "[X] "].iter().find_map(|m| l.strip_prefix(m)).or(numbered).or_else(|| {
            let rest = l.trim_start_matches('#');
            (rest.len() < l.len() && rest.starts_with(' ')).then_some(rest)
        });
        match next {
            Some(n) => l = n.trim_start(),
            None => return l,
        }
    }
}

fn in_part(part: &str, hit: &dyn Fn(&str) -> bool, title: &dyn Fn(&str) -> String) -> Option<(String, Range<usize>)> {
    if !part.contains("](") && !part.contains("[[") {
        return None;
    }
    let src = md::wikilinks(part, &|_| false);
    let (mut out, mut hits) = (String::new(), Vec::<Range<usize>>::new());
    let mut i = 0;
    while let Some(ch) = src[i..].chars().next() {
        let rest = &src[i..];
        if let Some((label, url, len)) = (ch == '[').then(|| link(rest)).flatten() {
            let name = md::page_of(url).map(|raw| crate::api::wiki_target(&raw).map_or(raw, |t| t.name));
            let from = out.len();
            match &name {
                Some(n) if label.trim_matches('/') == n => out.push_str(&title(n)),
                _ => out.extend(label.chars().filter(|c| !matches!(c, '*' | '`' | '\\'))),
            }
            if name.as_deref().is_some_and(hit) && out.len() > from {
                hits.push(from..out.len());
            }
            i += len;
            continue;
        }
        let next = rest[ch.len_utf8()..].chars().next();
        match ch {
            '*' | '`' => {}
            '~' if rest.starts_with("~~") => i += 1,
            '!' if next == Some('[') => {}
            '\\' if next.is_some_and(|c| c.is_ascii_punctuation()) => {
                out.push(next.unwrap_or_default());
                i += 1;
            }
            _ => out.push(ch),
        }
        i += ch.len_utf8();
    }
    hits.into_iter().find_map(|h| cut(&out, h))
}

/// The link `s` starts with: its words, its address, and its length.
fn link(s: &str) -> Option<(&str, &str, usize)> {
    let mid = s.find("](")?;
    if s[1..mid].contains('[') {
        return None;
    }
    let end = mid + 2 + s[mid + 2..].find(')')?;
    let url = s[mid + 2..end].split_whitespace().next().unwrap_or("");
    Some((&s[1..mid], url.trim_matches(['<', '>']), end + 1))
}

/// The sentence of `s` around `at`, cut short on a word when it is long.
fn cut(s: &str, at: Range<usize>) -> Option<(String, Range<usize>)> {
    // a cell of a table ends a sentence too
    let ends = |w: &str| w.starts_with('|') || [". ", "! ", "? "].iter().any(|e| w.starts_with(e));
    let from = s[..at.start].char_indices().rev().find(|&(i, _)| ends(&s[i..])).map_or(0, |(i, _)| i + 1);
    let to = s[at.end..].char_indices().map(|(i, c)| (at.end + i, c)).find(|&(i, _)| ends(&s[i..])).map_or(s.len(), |(i, c)| if c == '|' { i } else { i + 1 });
    let (before, after) = (s[from..at.start].trim_start(), s[at.end..to].trim_end());
    if !before.chars().chain(after.chars()).any(char::is_alphanumeric) {
        return None;
    }
    let mut out = String::new();
    match before.char_indices().rev().nth(AROUND) {
        Some((i, _)) => {
            out.push('\u{2026}');
            out.push_str(before[i..].split_once(' ').map_or(&before[i..], |w| w.1));
        }
        None => out.push_str(before),
    }
    let start = out.len();
    out.push_str(&s[at.clone()]);
    let end = out.len();
    match after.char_indices().nth(AROUND) {
        Some((i, _)) => {
            out.push_str(after[..i].rsplit_once(' ').map_or(&after[..i], |w| w.0));
            out.push('\u{2026}');
        }
        None => out.push_str(after),
    }
    Some((out, start..end))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(src: &str) -> Option<(String, String)> {
        let title = |n: &str| if n == "projects/plan" { "Garden plan".to_owned() } else { n.rsplit('/').next().unwrap_or(n).to_owned() };
        sentence(src, &|n| n == "projects/plan", &title).map(|(s, r)| (s[r].to_owned(), s))
    }

    #[test]
    fn a_link_is_said_with_the_sentence_it_is_in() {
        let of = |src: &str| said(src).map(|(w, s)| format!("{w}|{s}")).unwrap_or_default();
        assert_eq!(of("Hello there. This week is about the [[projects/plan]] and *more*. Later."), "Garden plan|This week is about the Garden plan and more.");
        assert_eq!(of("- [ ] Ask about [[projects/plan|the plan]] today"), "the plan|Ask about the plan today");
        assert_eq!(of("A line that\nwraps to [it](/apps/lattice/page/projects/plan)\nhere."), "it|A line that wraps to it here.");
        assert_eq!(of("| Where | See [[projects/plan]] first | no |"), "Garden plan|See Garden plan first");
        assert_eq!(of("See [[other/page]] and [[projects/plan]]."), "Garden plan|See page and Garden plan.");
        // a link alone says nothing, and the next one that says something is taken
        assert_eq!(of("- [[projects/plan]]"), "");
        assert_eq!(of("- [[projects/plan]]\n\nIt is in [[projects/plan]]."), "Garden plan|It is in Garden plan.");
        // code is not a mention, and neither is a page with no link
        assert_eq!(of("```\nsee [[projects/plan]] now\n```\n"), "");
        assert_eq!(of("nothing \u{2014} here"), "");
    }

    #[test]
    fn a_long_sentence_is_cut_on_a_word_each_side_of_the_link() {
        let (w, s) = said(&format!("{}see [[projects/plan]] {}", "h\u{e9}llo ".repeat(60), "again ".repeat(60))).unwrap();
        assert_eq!(w, "Garden plan");
        assert!(s.starts_with("\u{2026}h\u{e9}llo") && s.ends_with("again\u{2026}") && s.chars().count() < 190, "{s}");
    }
}

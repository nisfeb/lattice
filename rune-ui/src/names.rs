//! What a page is called on the screen: its name first and the folder it is
//! in after it, quieter. Only for showing. A rename, a move, a match and a
//! link go by the page's path, which nothing here changes.

use crate::{md, outline, sheet};
use std::collections::HashMap;

/// How much of a page is looked through for its first heading.
const LOOK: usize = 4096;

/// A page's name, and the folder it is in: empty at the top.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub title: String,
    pub folder: String,
}

impl Shown {
    /// Both, as a screen reader is told: `Garden plan, in Projects / Garden`.
    pub fn said(&self) -> String {
        if self.folder.is_empty() { self.title.clone() } else { format!("{}, in {}", self.title, self.folder) }
    }
}

/// The name of the page at `path`: the name it was given, a day for a date,
/// its first heading, or the file's own name, the first of them there is.
pub fn shown(path: &str, dnames: &HashMap<String, String>, page: Option<(&str, &str)>, this_year: i64) -> Shown {
    let (dir, leaf) = path.rsplit_once('/').unwrap_or(("", path));
    let given = dnames.get(path).map(|d| d.trim()).filter(|d| !d.is_empty());
    let title = day(given.unwrap_or(leaf), this_year)
        .or_else(|| given.map(str::to_owned))
        .or_else(|| page.and_then(|(body, kind)| heading(body, kind)))
        .unwrap_or_else(|| leaf.to_owned());
    Shown { title, folder: crate::display_path(dnames, dir).replace('/', " / ") }
}

pub const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/// The day a name says it is, counted from 1970: `2026-12-23`, or with dots as older journal pages have it.
pub fn date(leaf: &str) -> Option<i64> {
    let sep = if leaf.contains('-') { '-' } else { '.' };
    let mut parts = leaf.split(sep);
    let (y, m, d) = (parts.next()?, parts.next()?, parts.next()?);
    let number = |s: &str, most: usize| (s.len() <= most && !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse::<i64>().ok()).flatten();
    if y.len() != 4 || parts.next().is_some() {
        return None;
    }
    let ymd = (number(y, 4)?, number(m, 2)?, number(d, 2)?);
    let days = sheet::days_from_civil(ymd.0, ymd.1, ymd.2);
    (sheet::civil_from_days(days) == ymd).then_some(days)
}

pub fn weekday(days: i64) -> &'static str {
    // 1970-01-01 was a Thursday
    ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"][(days + 3).rem_euclid(7) as usize]
}

/// A day as it is read: `Wednesday 23 December`. The year is said when it is not this one.
pub fn said(days: i64, this_year: i64) -> String {
    let (y, m, d) = sheet::civil_from_days(days);
    let said = format!("{} {d} {}", weekday(days), MONTHS[(m - 1) as usize]);
    if y == this_year { said } else { format!("{said} {y}") }
}

/// A name that is a date, as the day it is.
pub fn day(leaf: &str, this_year: i64) -> Option<String> {
    date(leaf).map(|d| said(d, this_year))
}

/// The year it is now, where this computer is.
pub fn this_year() -> i64 {
    sheet::civil_from_days(crate::journal::today()).0
}

/// The words of a page's first heading, without their marks. Only the start of the page is read, as this is
/// asked of every row drawn.
fn heading(body: &str, kind: &str) -> Option<String> {
    if !matches!(kind, "md" | "gmi") {
        return None;
    }
    let mut end = body.len().min(LOOK);
    while !body.is_char_boundary(end) {
        end -= 1;
    }
    // a line cut in two is not a heading's whole words
    let end = if end < body.len() { body[..end].rfind('\n').unwrap_or(end) } else { end };
    let first = outline::outline(&body[..end], kind).into_iter().find(|h| !h.text.is_empty())?.text;
    plain(&first, kind)
}

/// A heading's words without their marks, as they are read.
pub fn plain(words: &str, kind: &str) -> Option<String> {
    let words = if kind == "md" { md::parse(&md::wikilinks(&format!("# {words}"), &|_| false)).text } else { words.to_owned() };
    let words = words.trim_start_matches('#').trim_end_matches('#').trim().to_owned();
    (!words.is_empty()).then_some(words)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_is_called_by_its_given_name_then_its_day_then_its_heading() {
        let dn: HashMap<String, String> = [("projects", "Projects"), ("projects/garden", "Garden"), ("projects/garden/plan", "Garden plan"), ("journal/2026-12-22", "2026-12-22")].iter().map(|(a, b)| ((*a).to_owned(), (*b).to_owned())).collect();
        let of = |path: &str, body: Option<&str>| {
            let s = shown(path, &dn, body.map(|b| (b, "md")), 2026);
            (s.title, s.folder)
        };
        let is = |a: &str, b: &str| (a.to_owned(), b.to_owned());
        assert_eq!(of("projects/garden/plan", Some("# Something else\n")), is("Garden plan", "Projects / Garden"));
        assert_eq!(of("projects/garden/seeds", Some("Some words.\n\n## The **seed** [[list|List]]\n")), is("The seed List", "Projects / Garden"));
        assert_eq!(of("projects/garden/seeds", Some("no heading")), is("seeds", "Projects / Garden"));
        assert_eq!(of("notes", None), is("notes", ""));
        // a journal page is its day, whatever its first line says
        assert_eq!(of("journal/2026-12-23", Some("# Tuesday\n")), is("Wednesday 23 December", "journal"));
        assert_eq!(of("journal/2026-12-22", None), is("Tuesday 22 December", "journal"));
        assert_eq!(of("a/b", None).1, "a");
        assert_eq!(shown("a/b", &dn, None, 2026).said(), "b, in a");
        assert_eq!(shown("b", &dn, None, 2026).said(), "b");
    }

    #[test]
    fn only_a_whole_real_date_is_a_day() {
        assert_eq!(day("2026.1.5", 2026).as_deref(), Some("Monday 5 January"));
        assert_eq!(day("2024-02-29", 2026).as_deref(), Some("Thursday 29 February 2024"));
        for no in ["2026-02-30", "2026-13-01", "2026-12", "1.2.3", "2026-12-23-notes", "v2026-12-23", "2026-12-0x", ""] {
            assert_eq!(day(no, 2026), None, "{no}");
        }
    }

    #[test]
    fn a_heading_is_looked_for_at_the_start_only_and_in_text_only() {
        let far = format!("{}\n# Late\n", "word ".repeat(1000));
        assert_eq!(heading(&far, "md"), None);
        let cut = format!("{}\n# {}", "x".repeat(LOOK - 10), "long ".repeat(20));
        assert_eq!(heading(&cut, "md"), None, "a heading cut in two is not shown in part");
        assert_eq!(heading("```\n# not this\n```\n# This #\n", "md").as_deref(), Some("This"));
        assert_eq!(heading("# 1. First things\n", "md").as_deref(), Some("1. First things"));
        assert_eq!(heading("#Gem\n", "gmi").as_deref(), Some("Gem"));
        assert_eq!(heading("# made of cubes", "scad"), None);
        let accents = "\u{e9}".repeat(LOOK);
        assert_eq!(heading(&accents, "md"), None);
    }
}

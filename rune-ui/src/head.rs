//! The head of the left pane, as the web client has it
//! (`ui-src/lattice/13-frame.js` for the tabs, `30-tree.js` for the
//! toolbar): icon tabs for files and knowledge, a toolbar of icons over
//! the tree, and the order the tree is sorted in. What is in each is
//! worked out here, and `lib.rs` draws it.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use crate::ribbon::{fill, line, seti};
use rune::{Color, Icon};

line!(DOC, "lat-doc", "M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8zM14 3v5h5");
line!(KNOW, "lat-know", "M2 5h6a4 4 0 0 1 4 4v11a3 3 0 0 0-3-3H2zM22 5h-6a4 4 0 0 0-4 4v11a3 3 0 0 1 3-3h7z");
line!(DOWN, "lat-down", "M6 9l6 6 6-6");
line!(GLOBE, "lat-globe", "M3 12a9 9 0 1 0 18 0a9 9 0 1 0-18 0M3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18");
line!(LINK, "lat-link", "M14 4h6v6M20 4l-9 9M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5");
line!(FODT, "lat-fodt", "M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8zM14 3v5h5M8 11h8M8 14.5h8M8 18h5");
line!(FODS, "lat-fods", "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zM3 9h18M3 15h18M9 9v12");
line!(MD, "lat-md", "M5 4h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM7 15V9l3 3 3-3v6M17 9v6m-2-2l2 2 2-2");
line!(TXT, "lat-txt", "M6 4h12a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM8 9h8M8 13h8M8 17h5");
line!(GEOJSON, "lat-geojson", "M3 6l6-2 6 2 6-2v14l-6 2-6-2-6 2zM9 4v14M15 6v14");
line!(SCAD, "lat-scad", "M12 3l8 4.5v9L12 21l-8-4.5v-9zM12 12l8-4.5M12 12v9M12 12L4 7.5");
seti!(TEX, "lat-tex", 24.0, -4, -4, "M7.9 17.5H6.5v1.3h4.4v-1.3H9.6V11h.4c1.2 0 1.4.1 1.6 1h1.2l-.2-2.3H4.8l-.3 3.6h1.2v-.5c.2-1.7.3-1.8 1.8-1.8h.4v6.5zM15.8 21.1h-1.7v-2.8h.6c.7 0 .7 0 .7.9v.5h1.2v-4.1h-1.2v.5c0 .9 0 .9-.7.9h-.6v-2.4h1.6c1.5 0 1.6.4 1.7 1.8h1.2l-.3-3.2h-7v1.3h1v6.4h-1v1.3h7.1l.4-2.6h-1.3c0 1.1-.4 1.5-1.7 1.5zM21.7 17.6h-.5l1.5-2.2 1.5 2.2h-.3v1.1h3.6v-1.2H27c-.6 0-.6 0-.7-.2l-2.4-3.5 1.6-2.3c.2-.2.4-.6 1.1-.6h.5V9.6H24v1.2h.5l-.1.1-1.2 1.7-1.3-1.6h.3V9.6h-3.6V11h.5c.6 0 .6 0 .7.2l2.1 3.1-1.8 2.7-.3.3c-.2.2-.5.3-.8.3h-.5v1.2h3.2v-1.2z");
line!(GMI, "lat-gmi", "M12 3l2.5 6.5L21 12l-6.5 2.5L12 21l-2.5-6.5L3 12l6.5-2.5z");
seti!(HTML, "lat-html", 24.0, -4, -4, "M8 15l6-5.6V12l-4.5 4 4.5 4v2.6L8 17v-2zm16 2.1l-6 5.6V20l4.6-4-4.6-4V9.3l6 5.6v2.2z");
seti!(CSS, "lat-css", 24.0, -4, -4, "M10.3 23.3l.8-4H8.6v-2.1h3l.5-2.5H9.5v-2.1h3.1l.8-3.9h2.8l-.8 3.9h2.8l.8-3.9h2.8l-.8 3.9h2.5v2.1h-2.9l-.6 2.5h2.6v2.1h-3l-.8 4H16l.8-4H14l-.8 4h-2.9zm6.9-6.1l.5-2.5h-2.8l-.5 2.5h2.8z");
seti!(JS, "lat-js", 24.0, -4, -4, "M11.4 10h2.7v7.6c0 3.4-1.6 4.6-4.3 4.6-.6 0-1.5-.1-2-.3l.3-2.2c.4.2.9.3 1.4.3 1.1 0 1.9-.5 1.9-2.4V10zm5.1 9.2c.7.4 1.9.8 3 .8 1.3 0 1.9-.5 1.9-1.3s-.6-1.2-2-1.7c-2-.7-3.3-1.8-3.3-3.6 0-2.1 1.7-3.6 4.6-3.6 1.4 0 2.4.3 3.1.6l-.6 2.2c-.5-.2-1.3-.6-2.5-.6s-1.8.5-1.8 1.2c0 .8.7 1.1 2.2 1.7 2.1.8 3.1 1.9 3.1 3.6 0 2-1.6 3.7-4.9 3.7-1.4 0-2.7-.4-3.4-.7l.6-2.3z");
line!(HOON, "lat-hoon", "M8 7l-5 5 5 5M16 7l5 5-5 5M14 4l-4 16");
seti!(FILE, "lat-file", 700.0, -250, -150, "M394.1 537.8h411.7v54.7H394.1v-54.7zm0-130.3H624v54.7H394.1v-54.7zm0-130.3h411.7v54.7H394.1v-54.7zm0 390.9H700v54.7H394.1v-54.7z");

/// Canonical document type entry for the + New popover, tree icons, and kind labels.
#[derive(Clone, Copy, Debug)]
pub struct DocType {
    pub kind: &'static str,
    pub ext: &'static str,
    pub name: &'static str,
    pub group: &'static str,
    pub icon: &'static Icon,
    pub color_hex: &'static str,
}

impl DocType {
    pub fn color(self) -> Color {
        rune::color::hex(self.color_hex).unwrap_or(Color::BLACK)
    }
}

pub const DOC_TYPES: [DocType; 12] = [
    DocType { kind: "fodt", ext: "fodt", name: "Document", group: "Documents", icon: &FODT, color_hex: "#4285f4" },
    DocType { kind: "fods", ext: "fods", name: "Spreadsheet", group: "Documents", icon: &FODS, color_hex: "#188038" },
    DocType { kind: "md", ext: "md", name: "Note / Markdown", group: "Documents", icon: &MD, color_hex: "#519aba" },
    DocType { kind: "text", ext: "txt", name: "Plain Text", group: "Documents", icon: &TXT, color_hex: "#6d8086" },
    DocType { kind: "geojson", ext: "geojson", name: "Map", group: "Visual & Structured", icon: &GEOJSON, color_hex: "#2aa198" },
    DocType { kind: "scad", ext: "scad", name: "3D Model", group: "Visual & Structured", icon: &SCAD, color_hex: "#d99b26" },
    DocType { kind: "tex", ext: "tex", name: "LaTeX", group: "Visual & Structured", icon: &TEX, color_hex: "#8dc149" },
    DocType { kind: "gmi", ext: "gmi", name: "Gemtext", group: "Visual & Structured", icon: &GMI, color_hex: "#9b72cf" },
    DocType { kind: "html", ext: "html", name: "Web Page", group: "Web & Code", icon: &HTML, color_hex: "#e37933" },
    DocType { kind: "css", ext: "css", name: "Stylesheet", group: "Web & Code", icon: &CSS, color_hex: "#519aba" },
    DocType { kind: "js", ext: "js", name: "Script", group: "Web & Code", icon: &JS, color_hex: "#cbcb41" },
    DocType { kind: "hoon", ext: "hoon", name: "Hoon Source", group: "Web & Code", icon: &HOON, color_hex: "#8b7ec8" },
];

pub fn doc_type(kind: &str) -> &'static DocType {
    DOC_TYPES.iter().find(|d| d.kind == kind).unwrap_or(&DOC_TYPES[2])
}

/// The web client's file-type icon and devicons color for a page kind
/// (`kindExt` in `30-tree.js`, `ICON` in `10-shell.js`, `.ic-*` in `index.html`).
pub fn kind_icon_color(kind: &str) -> (&'static Icon, Color) {
    let k = match kind {
        "" => return (&FILE, doc_type("text").color()),
        "index" => "md",
        "txt" => "text",
        k => k,
    };
    let d = DOC_TYPES.iter().find(|d| d.kind == k).unwrap_or(&DOC_TYPES[11]);
    (d.icon, d.color())
}

/// Every folder path in the tree that should carry the clearweb public
/// indicator, matching `treeShare(path) === 'clearweb'` in `ui-src/lattice/30-tree.js`:
/// a folder's own non-empty `dshare` wins, otherwise every page under it must be
/// `clearweb` (with at least one page). Single pass over `pages` (O(pages * depth)).
pub fn clearweb_dirs(
    pages: &[String],
    shares: &HashMap<String, String>,
    dshares: &HashMap<String, String>,
) -> HashSet<String> {
    let mut all_cw: HashMap<&str, bool> = HashMap::new();
    for p in pages {
        let cw = shares.get(p).is_some_and(|m| m == "clearweb");
        let mut at = p.as_str();
        while let Some((dir, _)) = at.rsplit_once('/') {
            *all_cw.entry(dir).or_insert(true) &= cw;
            at = dir;
        }
    }
    let has_own = |d: &str| dshares.get(d).is_some_and(|m| !m.is_empty());
    let mut out: HashSet<String> = all_cw
        .into_iter()
        .filter(|&(d, ok)| ok && !has_own(d))
        .map(|(d, _)| d.to_owned())
        .collect();
    out.extend(dshares.iter().filter(|(_, m)| m.as_str() == "clearweb").map(|(d, _)| d.clone()));
    out
}

pub fn doc_type_label(kind: &str) -> String {
    let d = doc_type(kind);
    format!("{} (.{})", d.name, d.ext)
}
/// The theme's button: a circle, half of it filled.
pub static CONTRAST: Icon = Icon {
    name: "lat-contrast",
    view: 24.0,
    body: r#"<circle cx="12" cy="12" r="8.5" fill="none" stroke="currentColor" stroke-width="1.5"/><path d="M12 3.5a8.5 8.5 0 0 1 0 17z" fill="currentColor"/>"#,
};
fill!(SEARCH, "lat-search", "M10.68 11.74a6 6 0 0 1-7.922-8.982 6 6 0 0 1 8.982 7.922l3.04 3.04a.749.749 0 0 1-.326 1.275.749.749 0 0 1-.734-.215ZM11.5 7a4.499 4.499 0 1 0-8.997 0A4.499 4.499 0 0 0 11.5 7Z");
line!(MARK, "lat-mark", "M6 3h12v18l-6-4-6 4z");
fill!(FOLDER, "lat-folder", "M1.75 1A1.75 1.75 0 0 0 0 2.75v10.5C0 14.216.784 15 1.75 15h12.5A1.75 1.75 0 0 0 16 13.25v-8.5A1.75 1.75 0 0 0 14.25 3H7.5a.25.25 0 0 1-.2-.1l-.9-1.2C6.07 1.26 5.55 1 5 1H1.75Z");
fill!(FOLDER_OPEN, "lat-folder-open", "M.513 1.513A1.75 1.75 0 0 1 1.75 1h3.5c.55 0 1.07.26 1.4.7l.9 1.2a.25.25 0 0 0 .2.1H13a1 1 0 0 1 1 1v.5H2.75a.75.75 0 0 0 0 1.5h11.978a1 1 0 0 1 .994 1.117L15 13.25A1.75 1.75 0 0 1 13.25 15H1.75A1.75 1.75 0 0 1 0 13.25V2.75c0-.464.184-.91.513-1.237Z");
line!(X, "lat-x", "M6 6l12 12M18 6L6 18");
line!(LEFT, "lat-left", "M15 6l-6 6 6 6");
line!(RIGHT, "lat-right", "M9 6l6 6-6 6");
line!(PLUS, "lat-plus", "M12 5v14M5 12h14");
line!(FPLUS, "lat-fplus", "M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2zM12 10v6M9 13h6");
line!(TPL, "lat-tpl", "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zM3 9h18M9 9v12");
line!(UPLOAD, "lat-upload", "M12 16V4M7 9l5-5 5 5M4 20h16");
line!(UPDIR, "lat-updir", "M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2zM12 16v-6M9 13l3-3 3 3");
line!(SORT, "lat-sort", "M7 4v16M3 16l4 4 4-4M17 20V4M13 8l4-4 4 4");
line!(FOLD, "lat-fold", "M7 15l5 5 5-5M7 9l5-5 5 5");
line!(SKILL, "lat-skill", "M13 3L5 13h6l-1 8 8-10h-6z");

/// What a tab shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Half {
    Files,
    Knowledge,
    Search,
    Marks,
}

/// One of the pane's tabs.
#[derive(Debug)]
pub struct Tab {
    pub what: Half,
    /// The key scripts press it by: the one its word button had.
    pub key: &'static str,
    pub name: &'static str,
    pub keys: Option<&'static str>,
    pub icon: &'static Icon,
    pub on: bool,
    /// The name with how many it holds, for a screen reader.
    pub said: String,
}

/// The tabs, in the web client's order: files, knowledge, search and
/// bookmarks. `showing` is the one in front.
#[cfg_attr(not(test), allow(dead_code))]
pub fn tabs(showing: Half, pages: usize, knows: usize) -> [Tab; 4] {
    let n = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    let tab = |what, key, name, keys, icon, said| Tab { what, key, name, keys, icon, on: showing == what, said };
    [
        tab(Half::Files, "half-pages", "Files", Some("Ctrl+Shift+L"), &DOC, format!("Files, {}", n(pages, "page", "pages"))),
        tab(Half::Knowledge, "half-memory", "Knowledge", None, &KNOW, format!("Knowledge, {}", n(knows, "memory", "memories"))),
        tab(Half::Search, "half-search", "Search", Some("Ctrl+Shift+F"), &SEARCH, "Search".to_owned()),
        tab(Half::Marks, "half-marks", "Bookmarks", None, &MARK, "Bookmarks".to_owned()),
    ]
}

/// The visible tabs for the left pane. Knowledge is hidden from the initial
/// view for new users (zero memories and `show_know` off) unless active.
pub fn visible_tabs(showing: Half, pages: usize, knows: usize, show_know: bool) -> Vec<Tab> {
    let keep_know = show_know || knows > 0 || showing == Half::Knowledge;
    tabs(showing, pages, knows).into_iter().filter(|t| keep_know || t.what != Half::Knowledge).collect()
}

/// What a press on a sidebar tree action does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Do {
    New,
    Skills,
    NewFolder,
    Template,
    Upload,
    UploadFolder,
    Sort,
    Fold,
}

/// One icon in the tree header or knowledge toolbar.
#[derive(Debug)]
pub struct Tool {
    pub act: Do,
    pub key: &'static str,
    pub name: &'static str,
    pub keys: Option<&'static str>,
    pub icon: &'static Icon,
    /// After the gap, at the toolbar's far end: what changes how the tree shows.
    #[allow(dead_code)]
    pub end: bool,
}

/// The sidebar's tree tools. Files has the + New and Upload menus at the top
/// of the pane, so only sort and collapse stay beside the FILES heading.
/// Knowledge keeps its toolbar for New memory, Skills, sort and collapse.
pub fn tools(memory: bool, desc: bool) -> Vec<Tool> {
    let t = |act, key, name, icon| Tool { act, key, name, keys: None, icon, end: false };
    let mut out = Vec::new();
    if memory {
        out.push(t(Do::New, "new", "New memory", &PLUS));
        out.push(t(Do::Skills, "skills-open", "Skills", &SKILL));
    }
    out.push(Tool { end: true, ..t(Do::Sort, "tree-sort", if desc { "Sort: name, descending" } else { "Sort: name" }, &SORT) });
    out.push(Tool { end: true, ..t(Do::Fold, "tree-fold", "Collapse all", &FOLD) });
    out
}

/// A folder's path and every folder it is in, outermost first: what the
/// tree needs rows for when a folder holds no page yet.
pub fn chain(path: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut from = 0;
    for part in path.split('/') {
        let end = from + part.len();
        if !part.is_empty() {
            out.push(&path[..end]);
        }
        from = end + 1;
    }
    out
}

/// What a row is sorted by: its own part of the path, or the whole of
/// its name when the row stands for several folders at once (`a/b/c`).
/// A name given to a page is not what it is sorted by, as on the web.
pub fn sort_key<'a>(path: &'a str, name: &'a str) -> &'a str {
    if name.contains('/') && path.ends_with(name) { name } else { path.rsplit('/').next().unwrap_or(path) }
}

/// The tree's order among the rows of one folder: folders first either
/// way, then by name in natural order, turned round when `desc`. Two
/// names that order calls equal are told apart by their bytes.
pub fn order(a: (bool, &str), b: (bool, &str), desc: bool) -> Ordering {
    if a.0 != b.0 {
        return if a.0 { Ordering::Less } else { Ordering::Greater };
    }
    let by = rune_kit::natural_cmp(a.1, b.1).then_with(|| a.1.cmp(b.1));
    if desc { by.reverse() } else { by }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tabs_keep_their_keys_and_say_their_counts() {
        let t = tabs(Half::Files, 7, 1);
        assert_eq!([t[0].key, t[1].key, t[2].key, t[3].key], ["half-pages", "half-memory", "half-search", "half-marks"]);
        assert!(t[0].on && !t[1].on);
        assert_eq!(t[0].said, "Files, 7 pages");
        assert_eq!(t[1].said, "Knowledge, 1 memory");
        let t = tabs(Half::Knowledge, 1, 0);
        assert!(!t[0].on && t[1].on && !t[2].on && !t[3].on);
        assert_eq!(t[0].said, "Files, 1 page");
        assert_eq!(t[1].said, "Knowledge, 0 memories");
    }

    #[test]
    fn only_the_tab_in_front_is_marked() {
        for what in [Half::Files, Half::Knowledge, Half::Search, Half::Marks] {
            assert_eq!(tabs(what, 0, 0).iter().filter(|t| t.on).map(|t| t.what).collect::<Vec<_>>(), [what]);
        }
        assert_eq!(tabs(Half::Search, 0, 0)[2].keys, Some("Ctrl+Shift+F"));
        assert_eq!(tabs(Half::Files, 0, 0)[3].name, "Bookmarks");
    }

    #[test]
    fn files_tools_only_keep_sort_and_collapse() {
        let t = tools(false, false);
        let keys: Vec<_> = t.iter().map(|t| t.key).collect();
        assert_eq!(keys, ["tree-sort", "tree-fold"]);
        let end: Vec<_> = t.iter().filter(|t| t.end).map(|t| t.act).collect();
        assert_eq!(end, [Do::Sort, Do::Fold]);
    }

    #[test]
    fn the_memories_toolbar_is_shorter() {
        let t = tools(true, false);
        let acts: Vec<_> = t.iter().map(|t| t.act).collect();
        assert_eq!(acts, [Do::New, Do::Skills, Do::Sort, Do::Fold]);
        assert_eq!(t[0].name, "New memory");
        assert_eq!(t[0].key, "new");
        assert_eq!(t[1].name, "Skills");
        assert_eq!(t[1].key, "skills-open");
    }

    #[test]
    fn a_folder_and_the_folders_it_is_in() {
        assert_eq!(chain("a/b/c"), ["a", "a/b", "a/b/c"]);
        assert_eq!(chain("top"), ["top"]);
        assert_eq!(chain(""), Vec::<&str>::new());
        assert_eq!(chain("a//b/"), ["a", "a//b"], "an empty part makes no row");
    }

    #[test]
    fn the_sort_tool_says_which_way() {
        let name = |desc| tools(false, desc).into_iter().find(|t| t.act == Do::Sort).unwrap().name;
        assert_eq!(name(false), "Sort: name");
        assert_eq!(name(true), "Sort: name, descending");
    }

    #[test]
    fn folders_stay_first_and_names_turn_round() {
        let mut rows = vec![(false, "b"), (true, "z"), (false, "a10"), (false, "a2"), (true, "m")];
        rows.sort_by(|a, b| order(*a, *b, false));
        assert_eq!(rows, [(true, "m"), (true, "z"), (false, "a2"), (false, "a10"), (false, "b")]);
        rows.sort_by(|a, b| order(*a, *b, true));
        assert_eq!(rows, [(true, "z"), (true, "m"), (false, "b"), (false, "a10"), (false, "a2")]);
    }

    #[test]
    fn a_row_is_sorted_by_its_path_and_not_its_given_name() {
        assert_eq!(sort_key("notes/today", "Today's Notes"), "today");
        assert_eq!(sort_key("top", "top"), "top");
        // a row standing for several folders keeps all of them
        assert_eq!(sort_key("docs/guide/intro", "guide/intro"), "guide/intro");
        // a given name with a slash in it is still not the key
        assert_eq!(sort_key("a/b", "either/or"), "b");
    }

    #[test]
    fn knowledge_tab_is_hidden_for_new_users_and_shown_when_enabled_or_populated() {
        let keys = |v: Vec<Tab>| v.into_iter().map(|t| t.key).collect::<Vec<_>>();
        assert_eq!(keys(visible_tabs(Half::Files, 0, 0, false)), ["half-pages", "half-search", "half-marks"]);
        assert_eq!(keys(visible_tabs(Half::Files, 0, 0, true)), ["half-pages", "half-memory", "half-search", "half-marks"]);
        assert_eq!(keys(visible_tabs(Half::Files, 0, 1, false)), ["half-pages", "half-memory", "half-search", "half-marks"]);
        assert_eq!(keys(visible_tabs(Half::Knowledge, 0, 0, false)), ["half-pages", "half-memory", "half-search", "half-marks"]);
    }

    #[test]
    fn doc_types_cover_all_twelve_kinds_with_expected_top_items() {
        assert_eq!(DOC_TYPES.len(), 12);
        assert_eq!(doc_type_label("fodt"), "Document (.fodt)");
        assert_eq!(doc_type_label("fods"), "Spreadsheet (.fods)");
        assert_eq!(doc_type_label("md"), "Note / Markdown (.md)");
        assert_eq!(doc_type_label("text"), "Plain Text (.txt)");
        assert_eq!(doc_type_label("geojson"), "Map (.geojson)");
        assert_eq!(doc_type_label("scad"), "3D Model (.scad)");
    }

    #[test]
    fn kind_icon_color_matches_web_client_formats() {
        for dt in &DOC_TYPES {
            let (ic, col) = kind_icon_color(dt.kind);
            assert_eq!(ic.name, dt.icon.name, "kind {}", dt.kind);
            assert_eq!(col, dt.color(), "kind {}", dt.kind);
        }
        let check = |k: &str, name: &str, hex: &str| {
            let (ic, col) = kind_icon_color(k);
            assert_eq!(ic.name, name, "kind {k}");
            assert_eq!(col, rune::color::hex(hex).unwrap(), "kind {k}");
        };
        check("index", "lat-md", "#519aba");
        check("txt", "lat-txt", "#6d8086");
        check("custom", "lat-hoon", "#8b7ec8");
        check("", "lat-file", "#6d8086");
    }

    #[test]
    fn clearweb_dirs_matches_web_tree_share_rules() {
        let pages: Vec<String> = [
            "pub/a",
            "pub/b",
            "public/x",
            "mix/a",
            "mix/b",
            "own-shared/a",
            "empty-dshare/a",
            "deep/sub/p",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();
        let shares: HashMap<String, String> = [
            ("pub/a", "clearweb"),
            ("pub/b", "clearweb"),
            ("mix/a", "clearweb"),
            ("mix/b", "shared"),
            ("own-shared/a", "clearweb"),
            ("empty-dshare/a", "clearweb"),
            ("deep/sub/p", "clearweb"),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect();
        let dshares: HashMap<String, String> = [
            ("empty-pub", "clearweb"),
            ("parent/empty-child", "clearweb"),
            ("own-shared", "shared"),
            ("empty-dshare", ""),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect();

        let cw = clearweb_dirs(&pages, &shares, &dshares);
        assert!(cw.contains("pub"), "all pages under pub/ are clearweb (and public/x must not leak)");
        assert!(!cw.contains("public"), "private page under public/ is not clearweb");
        assert!(cw.contains("empty-pub"), "folder own dshare=clearweb");
        assert!(cw.contains("parent/empty-child"), "nested folder with own dshare=clearweb");
        assert!(!cw.contains("parent"), "page-less parent of a dshare=clearweb child is not clearweb");
        assert!(cw.contains("empty-dshare"), "empty dshare falls through to pages");
        assert!(!cw.contains("own-shared"), "folder own dshare=shared wins even if child pages are clearweb");
        assert!(cw.contains("deep"), "ancestor of all-clearweb subtree");
        assert!(cw.contains("deep/sub"), "nested all-clearweb folder");
        assert!(!cw.contains("mix"), "mixed folder is not clearweb");
        assert!(!cw.contains("empty-priv"), "empty folder without dshare is not clearweb");
    }

    #[test]
    fn all_web_icons_rasterize_to_visible_pixels() {
        let mut all: Vec<&Icon> = vec![&FOLDER, &FOLDER_OPEN, &SEARCH, &GLOBE, &LINK, &FILE];
        for dt in &DOC_TYPES {
            all.push(dt.icon);
        }
        for ic in all {
            let cov = rune::text::icon_coverage(ic, 24);
            let mut lit = 0usize;
            let (mut sx, mut sy, mut sw) = (0.0f64, 0.0f64, 0.0f64);
            for (i, &b) in cov.iter().enumerate() {
                if b > 16 {
                    lit += 1;
                    let w = f64::from(b);
                    sx += (i % 24) as f64 * w;
                    sy += (i / 24) as f64 * w;
                    sw += w;
                }
            }
            assert!(lit >= 12, "icon {} rasterized too few pixels ({lit})", ic.name);
            let (cx, cy) = (sx / sw, sy / sw);
            assert!(
                (cx - 11.5).abs() <= 3.0 && (cy - 11.5).abs() <= 3.0,
                "icon {} off-center at ({cx:.1}, {cy:.1})",
                ic.name
            );
        }
    }
}

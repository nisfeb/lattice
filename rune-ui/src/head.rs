//! The head of the left pane, as the web client has it
//! (`ui-src/lattice/13-frame.js` for the tabs, `30-tree.js` for the
//! toolbar): icon tabs for files and knowledge, a toolbar of icons over
//! the tree, and the order the tree is sorted in. What is in each is
//! worked out here, and `lib.rs` draws it.

use std::cmp::Ordering;

use crate::ribbon::line;
use rune::Icon;

line!(DOC, "lat-doc", "M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8zM14 3v5h5");
line!(KNOW, "lat-know", "M2 5h6a4 4 0 0 1 4 4v11a3 3 0 0 0-3-3H2zM22 5h-6a4 4 0 0 0-4 4v11a3 3 0 0 1 3-3h7z");
line!(DOWN, "lat-down", "M6 9l6 6 6-6");
line!(FODT, "lat-fodt", "M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8zM14 3v5h5M8 11h8M8 14.5h8M8 18h5");
line!(FODS, "lat-fods", "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zM3 9h18M3 15h18M9 9v12");
line!(MD, "lat-md", "M5 4h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM7 15V9l3 3 3-3v6M17 9v6m-2-2l2 2 2-2");
line!(TXT, "lat-txt", "M6 4h12a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM8 9h8M8 13h8M8 17h5");
line!(GEOJSON, "lat-geojson", "M3 6l6-2 6 2 6-2v14l-6 2-6-2-6 2zM9 4v14M15 6v14");
line!(SCAD, "lat-scad", "M12 3l8 4.5v9L12 21l-8-4.5v-9zM12 12l8-4.5M12 12v9M12 12L4 7.5");
line!(TEX, "lat-tex", "M5 6h14M12 6v13M8 19h8");
line!(GMI, "lat-gmi", "M12 3l2.5 6.5L21 12l-6.5 2.5L12 21l-2.5-6.5L3 12l6.5-2.5z");
line!(HTML, "lat-html", "M8 7l-5 5 5 5M16 7l5 5-5 5");
line!(CSS, "lat-css", "M10 4L8 20M16 4l-2 16M5 9h15M4 15h15");
line!(JS, "lat-js", "M5 5h14a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2zM10 9v5a1.5 1.5 0 0 1-3 0M17 10a1.5 1.5 0 0 0-3 0c0 2 3 1.5 3 3.5a1.5 1.5 0 0 1-3 0");
line!(HOON, "lat-hoon", "M8 7l-5 5 5 5M16 7l5 5-5 5M14 4l-4 16");

/// Canonical document type entry for the + New popover and kind labels.
#[derive(Clone, Copy, Debug)]
pub struct DocType {
    pub kind: &'static str,
    pub ext: &'static str,
    pub name: &'static str,
    pub group: &'static str,
    pub icon: &'static Icon,
}

pub const DOC_TYPES: [DocType; 12] = [
    DocType { kind: "fodt", ext: "fodt", name: "Document", group: "Documents", icon: &FODT },
    DocType { kind: "fods", ext: "fods", name: "Spreadsheet", group: "Documents", icon: &FODS },
    DocType { kind: "md", ext: "md", name: "Note / Markdown", group: "Documents", icon: &MD },
    DocType { kind: "text", ext: "txt", name: "Plain Text", group: "Documents", icon: &TXT },
    DocType { kind: "geojson", ext: "geojson", name: "Map", group: "Visual & Structured", icon: &GEOJSON },
    DocType { kind: "scad", ext: "scad", name: "3D Model", group: "Visual & Structured", icon: &SCAD },
    DocType { kind: "tex", ext: "tex", name: "LaTeX", group: "Visual & Structured", icon: &TEX },
    DocType { kind: "gmi", ext: "gmi", name: "Gemtext", group: "Visual & Structured", icon: &GMI },
    DocType { kind: "html", ext: "html", name: "Web Page", group: "Web & Code", icon: &HTML },
    DocType { kind: "css", ext: "css", name: "Stylesheet", group: "Web & Code", icon: &CSS },
    DocType { kind: "js", ext: "js", name: "Script", group: "Web & Code", icon: &JS },
    DocType { kind: "hoon", ext: "hoon", name: "Hoon Source", group: "Web & Code", icon: &HOON },
];

#[cfg_attr(not(test), allow(dead_code))]
pub fn doc_type(kind: &str) -> &'static DocType {
    DOC_TYPES.iter().find(|d| d.kind == kind).unwrap_or(&DOC_TYPES[2])
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn doc_type_label(kind: &str) -> String {
    let d = doc_type(kind);
    format!("{} (.{})", d.name, d.ext)
}
line!(SEARCH, "lat-search", "M4 11a7 7 0 1 0 14 0a7 7 0 1 0-14 0M16 16l5 5");
line!(MARK, "lat-mark", "M6 3h12v18l-6-4-6 4z");
line!(FOLDER, "lat-folder", "M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z");
line!(X, "lat-x", "M6 6l12 12M18 6L6 18");
line!(QOPEN, "lat-qopen", "M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h4M14 3l5 5v3M14 3v5h5M13 16a3 3 0 1 0 6 0a3 3 0 1 0-6 0M18.2 18.2L21 21");
line!(PLUS, "lat-plus", "M12 5v14M5 12h14");
line!(FPLUS, "lat-fplus", "M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2zM12 10v6M9 13h6");
line!(TPL, "lat-tpl", "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zM3 9h18M9 9v12");
line!(UPLOAD, "lat-upload", "M12 16V4M7 9l5-5 5 5M4 20h16");
line!(UPDIR, "lat-updir", "M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2zM12 16v-6M9 13l3-3 3 3");
line!(PEN, "lat-pen", "M12 20h9M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4z");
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

/// What a press on a tool does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Do {
    Open,
    New,
    Skills,
    NewFolder,
    Template,
    Upload,
    UploadFolder,
    Capture,
    Sort,
    Fold,
}

/// One icon in the toolbar over the tree.
#[derive(Debug)]
pub struct Tool {
    pub act: Do,
    pub key: &'static str,
    pub name: &'static str,
    pub keys: Option<&'static str>,
    pub icon: &'static Icon,
    /// After the gap, at the toolbar's far end: what changes how the tree shows.
    pub end: bool,
}

/// The toolbar's tools, in the web client's order. The memories have
/// no templates, uploads or inbox, so their toolbar is shorter.
pub fn tools(memory: bool, desc: bool) -> Vec<Tool> {
    let t = |act, key, name, icon| Tool { act, key, name, keys: None, icon, end: false };
    let mut out = Vec::new();
    if memory {
        out.push(t(Do::New, "new", "New memory", &PLUS));
        out.push(t(Do::Skills, "skills-open", "Skills", &SKILL));
    } else {
        out.push(Tool { keys: Some("Ctrl+O"), ..t(Do::Open, "jump-open", "Open a page", &QOPEN) });
        out.push(t(Do::New, "new", "New page", &PLUS));
        out.push(t(Do::NewFolder, "new-folder", "New folder", &FPLUS));
        out.push(t(Do::Template, "new-template", "New from template", &TPL));
        out.push(t(Do::Upload, "upload-files", "Upload files", &UPLOAD));
        out.push(t(Do::UploadFolder, "upload-folder", "Upload a folder", &UPDIR));
        out.push(t(Do::Capture, "capture", "Capture a page to the inbox", &PEN));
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
    fn the_tools_in_the_web_clients_order() {
        let t = tools(false, false);
        let keys: Vec<_> = t.iter().map(|t| t.key).collect();
        assert_eq!(keys, ["jump-open", "new", "new-folder", "new-template", "upload-files", "upload-folder", "capture", "tree-sort", "tree-fold"]);
        assert_eq!(t[2].name, "New folder");
        let end: Vec<_> = t.iter().filter(|t| t.end).map(|t| t.act).collect();
        assert_eq!(end, [Do::Sort, Do::Fold]);
        assert_eq!(t[0].keys, Some("Ctrl+O"));
        assert_eq!(t[1].name, "New page");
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
}

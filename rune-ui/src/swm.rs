//! Shared with me, as a folder in the files tree, the way the web client
//! has it (`ui-src/lattice/69-shared.js`): "shared with me", a folder for
//! each ship, and under it each page that ship shared, by its own name
//! there. A folder shared whole is one entry, which reads as `folder/`.
//! What the rows are and what each stands for is worked out here.

use crate::api::Shared;

/// The folder's place in the tree. A leading space is in no page's name,
/// so no page can stand where these rows do.
pub const ROOT: &str = " shared";

/// The folder's name as shown.
pub const LABEL: &str = "shared with me";

/// Whether an entry is a folder shared whole: it names the folder's index.
/// A path alone says of a page only, so a memory folder is told by the ship's own `kind`.
pub fn is_dir_at(path: &str) -> bool {
    dir_rel(path).is_some()
}

/// Whether a row is a folder: of pages, or of memories.
pub fn is_dir(sh: &Shared) -> bool {
    if sh.know() { sh.dir } else { is_dir_at(&sh.path) }
}

/// A shared folder's path on its host, with its leading slash.
fn dir_rel(path: &str) -> Option<&str> {
    let rest = path.split_once("/page/")?.1.strip_suffix("/dir-index")?;
    (!rest.is_empty()).then(|| &path[path.len() - "/dir-index".len() - rest.len() - 1..path.len() - "/dir-index".len()])
}

/// A row's name on its host: a memory's is its key.
pub fn name(sh: &Shared) -> String {
    if sh.know() {
        return format!("{}{}", sh.name(), if sh.dir { "/" } else { "" });
    }
    name_at(&sh.path)
}

/// An entry's name on its host: a page's own, or a folder's with a slash after it.
pub fn name_at(path: &str) -> String {
    if let Some(rel) = dir_rel(path) {
        return format!("{}/", &rel[1..]);
    }
    match path.split_once("/page/").and_then(|(_, r)| r.strip_suffix("/code")) {
        Some(n) => n.to_owned(),
        None => path.trim_start_matches('/').to_owned(),
    }
}

/// The last part of a page's name: what a link to it is called when moved into the tree.
pub fn leaf(path: &str) -> String {
    let n = name_at(path);
    n.trim_end_matches('/').rsplit('/').next().unwrap_or("").to_owned()
}

/// The address a shared folder is read at.
pub fn address(host: &str, path: &str) -> Option<String> {
    dir_rel(path).map(|rel| format!("urb://{host}{rel}/"))
}

/// A ship's folder in the tree.
pub fn host_id(host: &str) -> String {
    format!("{ROOT}/{host}")
}

/// An entry's row in the tree.
pub fn row_id(sh: &Shared) -> String {
    format!("{ROOT}/{}/{}", sh.host, sh.path)
}

/// Whether a row of the tree is this folder's, or one under it.
pub fn is_ours(id: &str) -> bool {
    id == ROOT || id.strip_prefix(ROOT).is_some_and(|r| r.starts_with('/'))
}

/// A page of a shared folder, under the folder's row. A path has no space in it, so the mark between them is in neither.
pub fn page_id(sh: &Shared, key: &str) -> String {
    format!("{} >{key}", row_id(sh))
}

/// The entry a row of the tree stands for, and, for a page of a shared
/// folder, that page's place on its host.
pub fn at<'a, 'b>(list: &'a [Shared], id: &'b str) -> Option<(&'a Shared, Option<&'b str>)> {
    let rest = id.strip_prefix(ROOT)?.strip_prefix('/')?;
    let (entry, page) = match rest.split_once(" >") {
        Some((e, k)) => (e, Some(k)),
        None => (rest, None),
    };
    list.iter().find(|sh| entry.strip_prefix(sh.host.as_str()).and_then(|r| r.strip_prefix('/')) == Some(sh.path.as_str())).map(|sh| (sh, page))
}

/// A row as a notice names it, by path alone: a notice carries no `kind`. A path with `/know/vault/` and no
/// `/page/` before it, ending in `/entry` or `/dir-index`, is a memory or a folder of them, and is read as the
/// ship's own `kind` would. Any other path is a page, as it was.
pub fn from_path(host: &str, path: &str) -> Shared {
    let page = Shared { host: host.to_owned(), path: path.to_owned(), mode: "read".into(), ..Shared::default() };
    let Some((_, rest)) = path.split_once("/know/vault/").filter(|(b, _)| !format!("{b}/").contains("/page/")) else { return page };
    let (key, dir) = match (rest.strip_suffix("/dir-index"), rest.strip_suffix("/entry")) {
        (Some(k), _) => (k, true),
        (_, Some(k)) => (k, false),
        _ => return page,
    };
    if key.is_empty() || key.starts_with('/') {
        return page;
    }
    Shared { kind: "know".into(), rel: format!("/{key}"), dir, ..page }
}

/// A shared folder's place on its host, as the ship is asked for its pages: `/trip`.
/// A folder of memories is its key.
pub fn folder(sh: &Shared) -> Option<&str> {
    if sh.know() { sh.dir.then_some(sh.rel.as_str()) } else { dir_rel(&sh.path) }
}

/// A memory of a shared folder, as a row of its own: the folder's host and mode, at its entry on the host.
/// The path is the folder's with the folder's key swapped for the memory's.
pub fn know_in(dir: &Shared, key: &str) -> Option<Shared> {
    let base = dir.path.strip_suffix(&format!("{}/dir-index", dir.rel)).filter(|_| dir.know())?;
    Some(Shared { path: format!("{base}{key}/entry"), kind: "know".into(), rel: key.to_owned(), dir: false, ..dir.clone() })
}

/// The address a row is read at, when it is not a page read as a shared
/// page is: a folder at its own, and a page of a folder at its place on the host.
pub fn row_address(sh: &Shared, page: Option<&str>) -> Option<String> {
    // a memory is read through the ship, as a shared page is, and a folder of them is no document
    if sh.know() {
        return None;
    }
    match page {
        Some(key) => Some(format!("urb://{}/{}", sh.host, key.trim_start_matches('/'))),
        None => address(&sh.host, &sh.path),
    }
}

/// What a page of a shared folder is called in the tree: its title, or the last part of its place.
pub fn page_label(key: &str, title: &str) -> String {
    if title.trim().is_empty() { key.trim_end_matches('/').rsplit('/').next().unwrap_or(key).to_owned() } else { title.trim().to_owned() }
}

/// The ships that shared something, in order, each with its entries by name.
pub fn hosts(list: &[Shared]) -> Vec<(&str, Vec<&Shared>)> {
    let mut hosts: Vec<&str> = list.iter().map(|s| s.host.as_str()).collect();
    hosts.sort_unstable();
    hosts.dedup();
    hosts
        .into_iter()
        .map(|h| {
            let mut mine: Vec<&Shared> = list.iter().filter(|s| s.host == h).collect();
            mine.sort_by_key(|s| name(s));
            (h, mine)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sh(host: &str, path: &str) -> Shared {
        Shared { host: host.into(), path: path.into(), mode: "read".into(), ..Shared::default() }
    }

    #[test]
    fn a_page_reads_by_its_own_name_and_a_folder_with_a_slash() {
        assert_eq!(name_at("/apps/lattice/page/notes/plan/code"), "notes/plan");
        assert_eq!(name_at("/x/page/trip/dir-index"), "trip/");
        assert_eq!(name_at("/x/page/a/b/dir-index"), "a/b/");
        assert_eq!(name_at("/odd/path"), "odd/path", "a path with no such part is shown whole");
        assert!(is_dir_at("/x/page/trip/dir-index") && !is_dir_at("/x/page/trip/code") && !is_dir_at("/x/page/dir-index"));
        assert_eq!((leaf("/x/page/notes/plan/code"), leaf("/x/page/a/b/dir-index")), ("plan".to_owned(), "b".to_owned()));
    }

    #[test]
    fn a_shared_folder_is_read_at_its_address() {
        assert_eq!(address("~sampel-palnet", "/x/page/trip/dir-index").as_deref(), Some("urb://~sampel-palnet/trip/"));
        assert_eq!(address("~bus", "/x/page/a/b/dir-index").as_deref(), Some("urb://~bus/a/b/"));
        assert_eq!(address("~bus", "/x/page/a/code"), None);
    }

    #[test]
    fn a_page_of_a_shared_folder_stands_under_it_and_reads_at_its_place() {
        let dir = sh("~bus", "/x/page/trip/dir-index");
        let list = [dir.clone(), sh("~bus", "/x/page/z/code")];
        let id = page_id(&dir, "/trip/day-one");
        assert!(is_ours(&id));
        assert_eq!(at(&list, &id), Some((&list[0], Some("/trip/day-one"))));
        assert_eq!(row_address(&dir, Some("/trip/day-one")).as_deref(), Some("urb://~bus/trip/day-one"));
        assert_eq!(row_address(&dir, None).as_deref(), Some("urb://~bus/trip/"));
        assert_eq!(row_address(&list[1], None), None, "a page is read as a shared page is");
        assert_eq!(folder(&dir), Some("/trip"));
        assert_eq!((page_label("/trip/day-one", ""), page_label("/trip/day-one", " Day One ")), ("day-one".to_owned(), "Day One".to_owned()));
    }

    #[test]
    fn ships_in_order_each_with_its_entries_by_name() {
        let list = [sh("~wex", "/x/page/b/code"), sh("~bus", "/x/page/z/code"), sh("~wex", "/x/page/a/dir-index"), sh("~bus", "/x/page/c/d/code")];
        let got: Vec<(&str, Vec<String>)> = hosts(&list).into_iter().map(|(h, e)| (h, e.into_iter().map(name).collect())).collect();
        assert_eq!(got, [("~bus", vec!["c/d".to_owned(), "z".to_owned()]), ("~wex", vec!["a/".to_owned(), "b".to_owned()])]);
    }

    #[test]
    fn a_row_of_the_tree_finds_its_entry_and_no_page_stands_there() {
        let list = [sh("~bus", "/x/page/z/code"), sh("~bus-two", "/x/page/z/code")];
        assert_eq!(row_id(&list[0]), " shared/~bus//x/page/z/code");
        assert_eq!(at(&list, &row_id(&list[0])), Some((&list[0], None)));
        assert_eq!(at(&list, &row_id(&list[1])), Some((&list[1], None)), "one ship's name at the start of another's");
        assert_eq!(at(&list, &host_id("~bus")), None);
        assert_eq!(at(&list, "notes/plan"), None);
        assert!(is_ours(ROOT) && is_ours(&host_id("~bus")) && is_ours(&row_id(&list[0])));
        assert!(!is_ours("shared") && !is_ours(" sharedx") && !is_ours("notes/ shared"));
        assert!(!crate::api::valid_name(ROOT), "no page can be named as the folder is");
    }

    #[test]
    fn a_memory_row_is_read_by_the_ships_kind_and_an_old_row_is_a_page() {
        let know: Shared = serde_json::from_str(r#"{"host":"~bus","path":"/x/know/vault/a/dir-index","mode":"edit","when":"","kind":"know","rel":"/a","dir":true}"#).unwrap();
        let old: Shared = serde_json::from_str(r#"{"host":"~bus","path":"/x/page/a/dir-index","mode":"read"}"#).unwrap();
        assert_eq!((name(&know), is_dir(&know), folder(&know)), ("a/".to_owned(), true, Some("/a")));
        assert_eq!((name(&old), is_dir(&old), folder(&old)), ("a/".to_owned(), true, Some("/a")));
        assert_eq!(row_address(&know, None), None, "a folder of memories is no address to browse");
        let mem = know_in(&know, "/a/b").unwrap();
        assert_eq!((mem.path.as_str(), mem.rel.as_str(), mem.mode.as_str(), mem.dir, mem.name()), ("/x/know/vault/a/b/entry", "/a/b", "edit", false, "a/b"));
        assert_eq!(know_in(&old, "/a/b"), None);
    }

    #[test]
    fn a_notice_path_is_a_memory_only_when_nothing_of_a_page_comes_before_the_vault() {
        let e = from_path("~bus", "/x/know/vault/a/b/entry");
        assert_eq!((e.kind.as_str(), e.rel.as_str(), e.dir, e.mode.as_str(), name(&e)), ("know", "/a/b", false, "read", "a/b".to_owned()));
        let d = from_path("~bus", "/x/know/vault/a/dir-index");
        assert_eq!((d.kind.as_str(), d.rel.as_str(), d.dir, name(&d)), ("know", "/a", true, "a/".to_owned()));
        // a page that happens to be named so is still a page
        for path in ["/x/page/know/vault/a/entry/code", "/x/page/q/know/vault/a/entry", "/x/page/know/vault/a/dir-index", "/x/know/vault/entry", "/x/know/vault/a/code"] {
            let p = from_path("~bus", path);
            assert!(!p.know() && p.rel.is_empty() && p.path == path, "{path}");
        }
        assert_eq!(name(&from_path("~bus", "/x/page/know/vault/a/dir-index")), "know/vault/a/");
    }
}

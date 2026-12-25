//! The ship's HTTP API, as the web client calls it. Every call blocks, so
//! each runs on a `rune::Latest` worker and never on the UI thread.

use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Where the ship is and the session cookie that opens it.
#[derive(Clone, Default)]
pub struct Conn {
    pub url: String,
    pub cookie: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Node {
    pub path: String,
    #[serde(default)]
    pub page: bool,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub rev: u64,
    /// Who may read it: `shared` (over Urbit) or `clearweb`. Empty for a
    /// private page: the dump names only the shared ones.
    #[serde(default)]
    pub share: String,
    /// The name to show in place of the path's last part, when the page
    /// or folder was named with capitals, spaces or punctuation.
    #[serde(default)]
    pub dname: String,
    /// A folder's own share setting, which its pages take: `shared` or
    /// `clearweb`, empty for none.
    #[serde(default)]
    pub dshare: String,
    /// When a page inherits its share mode from an ancestor folder, the
    /// path of that folder (`""` when the page has its own setting or none).
    #[serde(default)]
    pub via: String,
    /// The page's text, when the dump carried it: every page on a first
    /// dump, then only those written since.
    #[serde(default)]
    pub body: Option<String>,
    /// The page is a link to one another ship shared, moved into this tree.
    /// It is read and saved through this ship like any page, and never
    /// carried in a dump.
    #[serde(default)]
    pub link: Option<LinkTo>,
}

/// An address the address field offers: one saved or one visited, with its title.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Suggest {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub title: String,
    /// `bookmark` or `history`.
    #[serde(default)]
    pub source: String,
}

/// An address the reader visited: when last, and how often.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct Visit {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub last: String,
    #[serde(default)]
    pub hits: u64,
}

#[derive(Deserialize)]
struct Items<T> {
    #[serde(default = "Vec::new")]
    items: Vec<T>,
}

/// Who a memory is shared with: a ship or a group.
#[derive(Clone, Debug, PartialEq)]
pub enum Holder {
    Ship(String),
    Group(String),
}

impl Holder {
    pub fn name(&self) -> &str {
        match self {
            Holder::Ship(n) | Holder::Group(n) => n,
        }
    }

    fn query(&self) -> String {
        match self {
            Holder::Ship(n) => format!("ship={}", enc(n)),
            Holder::Group(n) => format!("group={}", enc(n)),
        }
    }
}

/// One ship or group holding a memory, and how.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct KnowHolder {
    #[serde(default, alias = "ship")]
    pub name: String,
    #[serde(default)]
    pub mode: String,
}

/// One ship or group holding a memory through an ancestor folder.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct KnowInheritedHolder {
    #[serde(default, alias = "ship")]
    pub name: String,
    #[serde(default)]
    pub mode: String,
    #[serde(default, alias = "via")]
    pub from: String,
}

/// Inherited folder grants on a memory or folder of memories (`GET /know-shares`).
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct KnowInherited {
    #[serde(default)]
    pub ships: Vec<KnowInheritedHolder>,
    #[serde(default)]
    pub groups: Vec<KnowInheritedHolder>,
}

/// Who holds a memory or a folder of memories, and the sensitive memories a grant would carry.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct KnowShares {
    #[serde(default)]
    pub ships: Vec<KnowHolder>,
    #[serde(default)]
    pub groups: Vec<KnowHolder>,
    #[serde(default)]
    pub sensitive: u32,
    #[serde(default)]
    pub inherited: KnowInherited,
}

/// How a grant of a memory came out.
#[derive(Clone, Debug, PartialEq)]
pub enum KnowGrant {
    /// The grant landed, with notification or folder status when reported by the ship.
    Done(Option<Granted>),
    /// The ship counts this many sensitive memories now, not the number sent.
    Sens(u32),
}

#[derive(Deserialize)]
struct Conflict {
    #[serde(default)]
    sensitive: Option<u32>,
}

/// A page of a folder another ship shared: its place on that ship, and its title.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct FoldPage {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub title: String,
}

/// What a link in the tree points at: the page on its host, and whether it may be changed.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct LinkTo {
    #[serde(default)]
    pub host: String,
    #[serde(default)]
    pub path: String,
    /// `read` or `edit`, as the host granted it when the link was made.
    #[serde(default)]
    pub mode: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Page {
    #[serde(skip)]
    pub name: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub rev: u64,
}

/// A bookmark the reader keeps on the ship: an address on the network
/// or the web, the title it was kept under, and the folder it is in,
/// empty for none (`bookmarks-json`).
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct Bookmark {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub folder: String,
}

/// The whole tree with page bodies, in one request (`page-dump`).
#[derive(Debug, Default, Deserialize, Serialize)]
pub struct Dump {
    pub nodes: Vec<Node>,
    /// Handed back on the next dump, which then carries only what changed.
    #[serde(default)]
    pub since: String,
}

/// One memory: a fact kept under a path-like key.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Know {
    /// Starts with a slash: `/project/lattice/status`.
    pub key: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub updated: String,
}

#[derive(Deserialize)]
struct Knows {
    items: Vec<Know>,
}

/// Summary counts from `GET /know-lint`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct KnowLintCounts {
    #[serde(default)]
    pub duplicates: usize,
    #[serde(default)]
    pub broken_links: usize,
    #[serde(default)]
    pub bad_supersede: usize,
    #[serde(default)]
    pub untagged: usize,
    #[serde(default)]
    pub oversized: usize,
    #[serde(default)]
    pub stale: usize,
    #[serde(default)]
    pub orphans: usize,
}

impl KnowLintCounts {
    pub fn total(&self) -> usize {
        self.duplicates + self.broken_links + self.bad_supersede + self.untagged + self.oversized + self.stale + self.orphans
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct KnowLintDup {
    #[serde(default)]
    pub a: String,
    #[serde(default)]
    pub b: String,
    #[serde(default)]
    pub overlap: u64,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct KnowLintBroken {
    #[serde(default)]
    pub from: String,
    #[serde(default)]
    pub to: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct KnowLintBadSuper {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub to: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct KnowLintBig {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub bytes: u64,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct KnowLintStale {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub days: u64,
}

/// Full tidy report from `GET /know-lint`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct KnowLint {
    #[serde(default)]
    pub counts: KnowLintCounts,
    #[serde(default)]
    pub duplicates: Vec<KnowLintDup>,
    #[serde(default)]
    pub broken_links: Vec<KnowLintBroken>,
    #[serde(default)]
    pub bad_supersede: Vec<KnowLintBadSuper>,
    #[serde(default)]
    pub untagged: Vec<String>,
    #[serde(default)]
    pub oversized: Vec<KnowLintBig>,
    #[serde(default)]
    pub stale: Vec<KnowLintStale>,
    #[serde(default)]
    pub orphans: Vec<String>,
}

/// Result of `POST /know-prune`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct KnowPruneRes {
    #[serde(default)]
    pub dropped: u64,
    #[serde(default)]
    pub kept: u64,
}

/// Result of `GET /legacy-status`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct LegacyStatus {
    #[serde(default)]
    pub prompt: bool,
    #[serde(default)]
    pub reason: String,
}

/// Result of `POST /legacy-migrate`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct LegacyMigrate {
    #[serde(default)]
    pub imported: u64,
    #[serde(default)]
    pub skipped: u64,
    #[serde(default)]
    pub complete: bool,
    #[serde(default, rename = "pagesImported")]
    pub pages_imported: u64,
    #[serde(default)]
    pub pages: u64,
    #[serde(default, rename = "pagesKnown")]
    pub pages_known: bool,
    #[serde(default, rename = "pagesCollided")]
    pub pages_collided: u64,
}

/// A group of ships and what it may read (`peek`) and write (`make`), as
/// the ship's access list gives it. The paths are whole paths on the ship.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Group {
    pub name: String,
    #[serde(default)]
    pub ships: Vec<String>,
    #[serde(default)]
    pub peek: Vec<String>,
    #[serde(default)]
    pub make: Vec<String>,
    /// Poke (eval) grant paths preserved verbatim by the ship; shown read-only in Access control.
    #[serde(default)]
    pub poke: Vec<String>,
    /// Count of advanced/non-directory weir rules preserved verbatim by the ship; shown read-only.
    #[serde(default)]
    pub opaque: u64,
    /// The ship whose own group this is (`~nec` for `nec`), and none for a group named by its owner.
    #[serde(default)]
    pub ship: Option<String>,
    /// The version of the save protocol the ship that listed it speaks: 2 when its list is authoritative on a save
    /// (every line not sent back is removed). It is sent back as it came, and 0 for a ship that says none.
    #[serde(default)]
    pub v: u8,
}

/// The groups in what `/share-groups` answers: a list of them, or an object with the list in `groups` and the
/// save protocol's version in `v`, which each group then carries to its save.
pub fn parse_groups(raw: &str) -> Result<Vec<Group>, String> {
    let value: serde_json::Value = serde_json::from_str(raw).map_err(|e| e.to_string())?;
    let (v, list) = match value {
        serde_json::Value::Object(mut o) => (o.get("v").and_then(|v| v.as_u64()).unwrap_or(0).min(u8::MAX as u64) as u8, o.remove("groups").unwrap_or_default()),
        list => (0, list),
    };
    let mut groups: Vec<Group> = serde_json::from_value(list).map_err(|e| e.to_string())?;
    for g in &mut groups {
        g.v = g.v.max(v);
    }
    Ok(groups)
}

/// A sharing group from before lattice kept its own (`/legacy-groups`,
/// since lattice 141). The ship keeps it in its own settings, where
/// lattice may not change it: the owner removes it on the Peers page.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct OldGroup {
    pub name: String,
    #[serde(default)]
    pub ships: Vec<String>,
    /// What its ships can read, as paths on the ship.
    #[serde(default)]
    pub roads: Vec<String>,
    /// Where it is removed: a path on the ship, to its Peers page.
    #[serde(default)]
    pub peers: String,
}

impl OldGroup {
    /// Where on the ship it is removed, when what the ship said is a
    /// path of its own: it is put after the ship's address and opened,
    /// so anything else is not followed.
    pub fn peers_path(&self) -> Option<&str> {
        let p = self.peers.as_str();
        (p.starts_with("/apps/") && !p.contains(['@', '\\', '\n', '\r', ' '])).then_some(p)
    }

    /// The group in a line, as the web client says it.
    pub fn said(&self) -> String {
        let ships = if self.ships.is_empty() { "no ships".to_owned() } else { self.ships.join(" ") };
        format!("{}: {ships} can read {} item{}", self.name, self.roads.len(), if self.roads.len() == 1 { "" } else { "s" })
    }
}

/// The old groups in what `/legacy-groups` answers. None for what is not a list of them.
pub fn old_groups(raw: &str) -> Option<Vec<OldGroup>> {
    serde_json::from_str(raw).ok()
}

/// What a group may do with one page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    None,
    Read,
    Edit,
}

impl Group {
    /// The path that names the page `name` in a grant, as the ship's
    /// access list gives it and takes it: the page's own path. The ship
    /// grants that as a read of the page's text.
    fn road(base: &str, name: &str) -> String {
        format!("{base}/page/{name}")
    }

    /// The page's text path, which this client used to send. The ship takes
    /// it as the page too, so it is matched and taken out with the page.
    fn code_road(base: &str, name: &str) -> String {
        format!("{base}/page/{name}/code")
    }

    /// Whether this group holds the folder at the page's own path whole: the ship lists such a
    /// folder as its path and as `<path>/dir-index`, and a save that leaves the path out but keeps
    /// the index line unshares the folder.
    fn holds_folder(&self, base: &str, name: &str) -> bool {
        let index = format!("{}/dir-index", Group::road(base, name));
        self.peek.iter().chain(&self.make).any(|p| *p == index)
    }

    /// Whether `path` names the page `name` under the lattice at `base`. Where the group holds a
    /// folder at that path, the plain path is the folder's line, and only the page's text path
    /// is the page's.
    fn names_page(&self, path: &str, base: &str, name: &str) -> bool {
        *path == Group::code_road(base, name) || (*path == Group::road(base, name) && !self.holds_folder(base, name))
    }

    /// The path that grants the page `name` to this group: the page's path, or its text path
    /// where the plain path is a folder's line.
    fn grant_road(&self, base: &str, name: &str) -> String {
        if self.holds_folder(base, name) { Group::code_road(base, name) } else { Group::road(base, name) }
    }

    /// Visible read paths (`peek` without the ship's `/dir-index` bookkeeping entries).
    pub fn visible_peek(&self) -> Vec<&str> {
        self.peek.iter().map(String::as_str).filter(|p| !p.ends_with("/dir-index")).collect()
    }

    /// Deduplicated path grants (`(path, can_edit)`), merging `visible_peek` and `make`
    /// so each granted page or folder appears once with its effective level.
    pub fn merged_grants(&self) -> Vec<(&str, bool)> {
        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::new();
        for p in self.visible_peek().into_iter().chain(self.make.iter().map(String::as_str)) {
            if seen.insert(p) {
                let edit = self.make.iter().any(|m| m == p);
                out.push((p, edit));
            }
        }
        out
    }

    /// Adds a raw ball path grant (`peek`, and `make` when `edit` is true), matching `72-acl.js`.
    pub fn with_path_grant(&self, path: &str, edit: bool) -> Group {
        let p = path.trim();
        let mut g = self.clone();
        if p.is_empty() {
            return g;
        }
        if !g.peek.iter().any(|x| x == p) {
            g.peek.push(p.to_owned());
        }
        if edit && !g.make.iter().any(|x| x == p) {
            g.make.push(p.to_owned());
        }
        g
    }

    /// Removes read (and therefore edit, plus any `<path>/dir-index` bookkeeping entry) for `path`.
    pub fn without_read_path(&self, path: &str) -> Group {
        let idx = format!("{path}/dir-index");
        let mut g = self.clone();
        g.peek.retain(|x| x != path && x != &idx);
        g.make.retain(|x| x != path);
        g
    }

    /// Downgrades a grant from edit to read-only, adding `path` to `peek` if
    /// it was stored in `make` alone so saving never revokes read access.
    pub fn downgrade_to_read(&self, path: &str) -> Group {
        let mut g = self.clone();
        if !g.peek.iter().any(|x| x == path) {
            g.peek.push(path.to_owned());
        }
        g.make.retain(|x| x != path);
        g
    }

    /// What this group may do with the page `name` by the page's own grant.
    pub fn level(&self, base: &str, name: &str) -> Level {
        if self.make.iter().any(|p| self.names_page(p, base, name)) {
            Level::Edit
        } else if self.peek.iter().any(|p| self.names_page(p, base, name)) {
            Level::Read
        } else {
            Level::None
        }
    }

    /// What this group may do with the folder `name` directly (not `/code`).
    pub fn level_dir(&self, base: &str, name: &str) -> Level {
        let road = Group::road(base, name);
        if self.make.iter().any(|p| p == &road) {
            Level::Edit
        } else if self.peek.iter().any(|p| p == &road) {
            Level::Read
        } else {
            Level::None
        }
    }

    /// Strongest access this group inherits on `name` (page or folder) from an ancestor folder grant.
    /// Returns `(Level::Edit | Level::Read, folder_path)` when an ancestor folder grants access.
    pub fn inherited_level(&self, base: &str, name: &str, _folder: bool) -> Option<(Level, String)> {
        let ancestor_of = |path: &str| -> Option<String> {
            let rel = if !base.is_empty() {
                path.strip_prefix(base)?.strip_prefix("/page/")?.trim_end_matches('/')
            } else {
                path.split_once("/page/")?.1.trim_end_matches('/')
            };
            if rel.is_empty() || rel.ends_with("/code") || rel.ends_with("/dir-index") {
                return None;
            }
            name.strip_prefix(rel).is_some_and(|r| r.starts_with('/')).then(|| rel.to_owned())
        };
        let mut best_edit: Option<String> = None;
        for p in &self.make {
            if let Some(dir) = ancestor_of(p)
                && best_edit.as_ref().is_none_or(|cur| dir.len() > cur.len())
            {
                best_edit = Some(dir);
            }
        }
        if let Some(dir) = best_edit {
            return Some((Level::Edit, dir));
        }
        let mut best_read: Option<String> = None;
        for p in &self.peek {
            if let Some(dir) = ancestor_of(p)
                && best_read.as_ref().is_none_or(|cur| dir.len() > cur.len())
            {
                best_read = Some(dir);
            }
        }
        best_read.map(|dir| (Level::Read, dir))
    }

    /// This group with its grant on the folder `name` set to `level`.
    /// Matches `ui-src/lattice/66-share.js`: folder grants use the plain path
    /// (never `/code`) and drop `<road>/dir-index` when removing read access.
    pub fn with_dir_level(&self, base: &str, name: &str, level: Level) -> Group {
        let road = Group::road(base, name);
        let index = format!("{road}/dir-index");
        let mut g = self.clone();
        g.peek.retain(|p| p != &road && (level != Level::None || p != &index));
        g.make.retain(|p| p != &road);
        if level != Level::None {
            g.peek.push(road.clone());
        }
        if level == Level::Edit {
            g.make.push(road);
        }
        g
    }

    /// This group with the ships typed in place of its own. Its paths stay.
    pub fn with_ships(&self, typed: &str) -> Result<Group, String> {
        let mut ships = ship_list(typed)?;
        ships.sort();
        ships.dedup();
        Ok(Group { ships, ..self.clone() })
    }

    /// This group with its grant on the page `name` set to `level`. Every
    /// other path it holds is kept as it is.
    pub fn with_level(&self, base: &str, name: &str, level: Level) -> Group {
        let road = self.grant_road(base, name);
        let mut g = self.clone();
        g.peek.retain(|p| !self.names_page(p, base, name));
        g.make.retain(|p| !self.names_page(p, base, name));
        if level != Level::None {
            g.peek.push(road.clone());
        }
        if level == Level::Edit {
            g.make.push(road);
        }
        g
    }
}

/// The ships in a list as typed, between spaces or commas, each with its
/// sig. `Err` names the first that is not a ship's name.
pub fn ship_list(typed: &str) -> Result<Vec<String>, String> {
    typed.split(|c: char| c.is_whitespace() || c == ',').filter(|t| !t.is_empty()).map(|t| ship_name_input(t).ok_or_else(|| format!("{t} is not a ship's name"))).collect()
}

/// Whether a `@p` names a comet (128-bit ship, written with `--`).
pub fn is_comet(ship: &str) -> bool {
    ship.trim().contains("--")
}

/// What to ban, as typed: a ship's name with its sig, or `comets` for every
/// comet at once. `None` for anything else.
pub fn ban_target(typed: &str) -> Option<String> {
    let t = typed.trim();
    if t.eq_ignore_ascii_case("comets") { Some("comets".to_owned()) } else { ship_name_input(t) }
}

/// A group's name as the ship takes it: lowercase letters, digits and
/// hyphens, starting with a letter.
pub fn group_name_ok(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_lowercase()) && name.len() <= 40 && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

#[derive(Deserialize)]
struct Streams {
    base: String,
}

/// One ship's access to a page: `edit` or `read`, and the folder it comes
/// through when the grant is a folder's and not the page's own.
#[cfg(test)]
#[derive(Clone, Debug, PartialEq)]
pub struct Reader {
    pub ship: String,
    pub edit: bool,
    pub via: Option<String>,
}

/// One ship's effective access to a page or folder and the direct + inherited sources that grant it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccessEntry {
    pub ship: String,
    /// Effective level across all direct and inherited grants (`Level::Read` or `Level::Edit`).
    pub effective: Level,
    /// Direct grant on this page or folder itself (`Level::None`, `Level::Read`, or `Level::Edit`).
    pub direct: Level,
    /// Inherited ancestor-folder grants `(level, folder_path)`, sorted strongest then nearest first.
    pub inherited: Vec<(Level, String)>,
}

impl AccessEntry {
    pub fn has_direct(&self) -> bool {
        self.direct != Level::None
    }

    /// Human-readable description of effective access and its direct/inherited sources.
    pub fn summary(&self) -> String {
        let best_inh = self.inherited.first();
        let via = |dir: &str| if dir.is_empty() || dir == "/" { "all pages".to_owned() } else { format!("folder {dir}") };
        match (self.direct, best_inh) {
            (Level::Edit, None) => "Can edit".to_owned(),
            (Level::Read, None) => "Can read".to_owned(),
            (Level::None, Some((Level::Edit, dir))) => format!("Can edit through {}", via(dir)),
            (Level::None, Some((Level::Read, dir))) => format!("Can read through {}", via(dir)),
            (Level::Read, Some((Level::Edit, dir))) => format!("Can edit through {} (direct: read)", via(dir)),
            (Level::Edit, Some((Level::Edit, dir))) => format!("Can edit (direct and through {})", via(dir)),
            (Level::Edit, Some((Level::Read, dir))) => format!("Can edit (direct; also read through {})", via(dir)),
            (Level::Read, Some((Level::Read, dir))) => format!("Can read (direct and through {})", via(dir)),
            _ => "Can read".to_owned(),
        }
    }
}

/// Computes each ship's effective access and its direct + inherited folder sources for `name`.
/// When `sensitive` is true (a page marked sensitive), inherited folder grants do not apply.
pub fn effective_readers(groups: &[Group], name: &str, folder: bool, sensitive: bool) -> Vec<AccessEntry> {
    let classify = |path: &str| -> Option<Option<String>> {
        let trimmed = path.trim_end_matches('/');
        if trimmed.ends_with("/page") && !trimmed.contains("/page/") {
            if sensitive && !folder {
                return None;
            }
            return Some(Some(String::new()));
        }
        let rel = path.split_once("/page/")?.1.trim_end_matches('/');
        if rel.is_empty() || rel.ends_with("/dir-index") {
            return None;
        }
        if folder {
            if rel.ends_with("/code") {
                return None;
            }
            if rel == name {
                return Some(None);
            }
            return name.strip_prefix(rel).is_some_and(|r| r.starts_with('/')).then(|| Some(rel.to_owned()));
        }
        if rel == name || rel.strip_suffix("/code") == Some(name) {
            return Some(None);
        }
        if sensitive {
            return None;
        }
        (!rel.ends_with("/code") && name.strip_prefix(rel).is_some_and(|r| r.starts_with('/'))).then(|| Some(rel.to_owned()))
    };
    let upgrade = |cur: Level, next: Level| match (cur, next) {
        (Level::Edit, _) | (_, Level::Edit) => Level::Edit,
        (Level::Read, _) | (_, Level::Read) => Level::Read,
        _ => Level::None,
    };
    let mut by_ship: std::collections::BTreeMap<String, (Level, std::collections::BTreeMap<String, Level>)> = std::collections::BTreeMap::new();
    for g in groups {
        let mut g_direct = Level::None;
        let mut g_inh: std::collections::BTreeMap<String, Level> = std::collections::BTreeMap::new();
        for p in &g.peek {
            match classify(p) {
                Some(None) => g_direct = upgrade(g_direct, Level::Read),
                Some(Some(dir)) => {
                    let e = g_inh.entry(dir).or_insert(Level::None);
                    *e = upgrade(*e, Level::Read);
                }
                None => {}
            }
        }
        for p in &g.make {
            match classify(p) {
                Some(None) => g_direct = upgrade(g_direct, Level::Edit),
                Some(Some(dir)) => {
                    let e = g_inh.entry(dir).or_insert(Level::None);
                    *e = upgrade(*e, Level::Edit);
                }
                None => {}
            }
        }
        if g_direct == Level::None && g_inh.is_empty() {
            continue;
        }
        for ship in &g.ships {
            let entry = by_ship.entry(ship.clone()).or_insert_with(|| (Level::None, std::collections::BTreeMap::new()));
            entry.0 = upgrade(entry.0, g_direct);
            for (dir, lvl) in &g_inh {
                let e = entry.1.entry(dir.clone()).or_insert(Level::None);
                *e = upgrade(*e, *lvl);
            }
        }
    }
    by_ship
        .into_iter()
        .map(|(ship, (direct, inh_map))| {
            let mut inherited: Vec<(Level, String)> = inh_map.into_iter().filter(|(_, l)| *l != Level::None).map(|(d, l)| (l, d)).collect();
            inherited.sort_by(|a, b| {
                let rank = |l: Level| match l {
                    Level::Edit => 2u8,
                    Level::Read => 1,
                    Level::None => 0,
                };
                rank(b.0).cmp(&rank(a.0)).then_with(|| b.1.len().cmp(&a.1.len())).then_with(|| a.1.cmp(&b.1))
            });
            let mut effective = direct;
            for (l, _) in &inherited {
                effective = upgrade(effective, *l);
            }
            AccessEntry { ship, effective, direct, inherited }
        })
        .collect()
}

/// The ships that may read the page `name`, from the access list: each
/// with the widest access any of its groups gives, sorted by ship.
#[cfg(test)]
pub fn readers(groups: &[Group], name: &str) -> Vec<Reader> {
    readers_for(groups, name, false)
}

/// Ships granted access to the folder `name` directly or through an ancestor folder.
#[cfg(test)]
pub fn dir_readers(groups: &[Group], name: &str) -> Vec<Reader> {
    readers_for(groups, name, true)
}

#[cfg(test)]
fn readers_for(groups: &[Group], name: &str, folder: bool) -> Vec<Reader> {
    // what a path grants on this page or folder: its own path, or a folder above it
    let on = |path: &str| -> Option<Option<String>> {
        let rel = path.split_once("/page/")?.1.trim_end_matches('/');
        if folder {
            if rel.ends_with("/code") || rel.ends_with("/dir-index") {
                return None;
            }
            if rel == name {
                return Some(None);
            }
            return name.strip_prefix(rel).is_some_and(|r| r.starts_with('/')).then(|| Some(rel.to_owned()));
        }
        // the page's own grant: its path, as the ship lists it, or its text path
        if rel == name || rel.strip_suffix("/code") == Some(name) {
            return Some(None);
        }
        let dir = rel.strip_suffix("/code").unwrap_or(rel);
        (!rel.ends_with("/code") && name.strip_prefix(dir).is_some_and(|r| r.starts_with('/'))).then(|| Some(dir.to_owned()))
    };
    let best = |paths: &[String]| -> Option<Option<String>> {
        let mut found: Option<Option<String>> = None;
        for p in paths {
            if let Some(via) = on(p) {
                if via.is_none() {
                    return Some(None);
                }
                if found.is_none() {
                    found = Some(via);
                }
            }
        }
        found
    };
    let mut out: Vec<Reader> = Vec::new();
    for g in groups {
        let read = best(&g.peek);
        let edit = best(&g.make);
        let via = match (&edit, &read) {
            (Some(None), _) | (_, Some(None)) => None,
            (Some(v), _) | (None, Some(v)) => v.clone(),
            (None, None) => continue,
        };
        for ship in &g.ships {
            match out.iter_mut().find(|r| r.ship == *ship) {
                Some(r) => {
                    r.edit |= edit.is_some();
                    // the page's own grant is the one to show
                    if via.is_none() {
                        r.via = None;
                    }
                }
                None => out.push(Reader { ship: ship.clone(), edit: edit.is_some(), via: via.clone() }),
            }
        }
    }
    out.sort_by(|a, b| a.ship.cmp(&b.ship));
    out
}

/// The ship a session cookie names (`urbauth-~zod=..` is `~zod`'s), when the name is a ship's.
/// The name comes from whatever answered the sign-in and goes on to name files and a folder to
/// mount at, so one that is not a ship's name is no session at all.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub fn cookie_ship(cookie: &str) -> Option<&str> {
    let name = cookie.split('=').next()?.strip_prefix("urbauth-")?;
    (name.starts_with('~') && ship_name(name).as_deref() == Some(name)).then_some(name)
}

/// A ship's name as typed, with its sig: `nec` and `~nec` are both `~nec`.
/// Accepts 128-bit comet `@p` names (including Groundwire comets, 56 chars
/// without `~`) and trims surrounding whitespace. `None` for text that cannot
/// be a ship's name.
pub fn ship_name(typed: &str) -> Option<String> {
    let t = typed.trim().trim_start_matches('~');
    let ok = !t.is_empty()
        && t.len() <= 60
        && !t.starts_with('-')
        && !t.ends_with('-')
        && t.bytes().all(|b| b.is_ascii_lowercase() || b == b'-');
    ok.then(|| format!("~{t}"))
}

/// Like [`ship_name`], but also folds ASCII uppercase for interactive share
/// inputs where a user may paste a capitalized `@p` or Groundwire comet name.
pub fn ship_name_input(typed: &str) -> Option<String> {
    ship_name(&typed.to_ascii_lowercase())
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct Granted {
    #[serde(default)]
    pub notified: bool,
    #[serde(default)]
    pub folder: bool,
}

/// Parses `Granted` from a `/share-file` body when the response carries
/// `notified` or `folder`. Returns `None` for empty or minimal bodies so
/// callers can keep a plain fallback message.
fn parse_granted_opt(body: &str) -> Option<Granted> {
    #[derive(Deserialize)]
    struct Raw {
        #[serde(default)]
        notified: Option<bool>,
        #[serde(default)]
        folder: Option<bool>,
    }
    let raw: Raw = serde_json::from_str(body).ok()?;
    if raw.notified.is_none() && raw.folder.is_none() {
        return None;
    }
    Some(Granted { notified: raw.notified.unwrap_or(false), folder: raw.folder.unwrap_or(false) })
}

/// A page another ship shared with this one: a notice it sent, not proof.
/// Opening it is what shows the grant still holds.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct Shared {
    pub host: String,
    /// The page's whole path on the host.
    pub path: String,
    /// `read` or `edit`.
    #[serde(default)]
    pub mode: String,
    #[serde(default)]
    pub when: String,
    /// What the ship classed the row as: `page` or `know` (a memory or a
    /// memory folder). Empty from a ship that does not say, and that is a page.
    #[serde(default)]
    pub kind: String,
    /// A memory's key on its host, with its leading slash. Empty for a page.
    #[serde(default)]
    pub rel: String,
    /// Whether a memory row is a folder of memories.
    #[serde(default)]
    pub dir: bool,
}

impl Shared {
    /// Whether this is a memory or a folder of memories, as the ship classed it.
    pub fn know(&self) -> bool {
        self.kind == "know"
    }

    /// The page's name on its host: the path after `/page/`, without the
    /// `/code` a page's text sits under. The whole path when it has no such part.
    /// A memory's is its key, with no leading slash.
    pub fn name(&self) -> &str {
        if self.know() {
            return self.rel.trim_matches('/');
        }
        let rel = self.path.split_once("/page/").map_or(self.path.as_str(), |(_, r)| r);
        rel.strip_suffix("/code").unwrap_or(rel)
    }

    pub fn editable(&self) -> bool {
        self.mode == "edit"
    }
}

#[derive(Deserialize)]
struct Browsed {
    #[serde(default)]
    body: String,
    #[serde(default)]
    builder: Option<String>,
    /// Whether this ship may write it back: false for a memory whose share here does not say edit. A ship that says nothing is taken at the share's word.
    #[serde(default)]
    editable: Option<bool>,
    #[serde(default)]
    rev: u64,
}

#[derive(Deserialize)]
struct RemoteSaved {
    #[serde(default)]
    outcome: String,
    #[serde(default)]
    rev: u64,
}

#[derive(Deserialize)]
struct Flag {
    #[serde(default)]
    on: bool,
    #[serde(default)]
    shared: bool,
}

/// One comment on a page.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Comment {
    /// Empty in another ship's thread, which is one page's, and in a page's own held list.
    #[serde(default)]
    pub page: String,
    /// Empty in another ship's thread: its comments are not this ship's to answer or remove.
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub author: String,
    #[serde(default, deserialize_with = "when_text")]
    pub when: String,
    #[serde(default)]
    pub body: String,
}

/// A date the ship gives as its own text or, for held comments, as
/// milliseconds since 1970. Both come out as the ship's text.
fn when_text<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(match serde_json::Value::deserialize(d)? {
        serde_json::Value::String(s) => s,
        serde_json::Value::Number(n) => da_of_ms(n.as_f64().unwrap_or(0.0) as i64),
        _ => String::new(),
    })
}

/// How far this computer's clock is ahead of UTC, in seconds. 0 where it does not say.
/// Read once an hour, so an app left open follows its clock when that changes.
// ponytail: today's, for every date: a time from the other half of the year can be an hour out where clocks change
#[cfg(target_arch = "wasm32")]
pub fn utc_offset_secs() -> i64 {
    -(js_sys::Date::new_0().get_timezone_offset() as i64) * 60
}

#[cfg(not(target_arch = "wasm32"))]
pub fn utc_offset_secs() -> i64 {
    static AT: std::sync::Mutex<Option<(u64, i64)>> = std::sync::Mutex::new(None);
    let hour = now_millis() / 3_600_000;
    let mut at = AT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, secs)) = at.filter(|(read, _)| *read == hour) {
        return secs;
    }
    let secs = std::process::Command::new("date").arg("+%z").output().ok().and_then(|o| String::from_utf8(o.stdout).ok()).and_then(|z| {
            let n: i64 = z.trim().parse().ok()?;
            Some((n / 100 * 60 + n % 100) * 60)
        }).unwrap_or(0);
    *at = Some((hour, secs));
    secs
}

/// Milliseconds since 1970 as the ship writes a date: `~2026.11.17..20.36.35`.
pub fn da_of_ms(ms: i64) -> String {
    let secs = ms.div_euclid(1000);
    let (days, rem) = (secs.div_euclid(86400), secs.rem_euclid(86400));
    // days to a civil date (Howard Hinnant's algorithm)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("~{y}.{m}.{d}..{}.{}.{}", rem / 3600, rem % 3600 / 60, rem % 60)
}

/// One activity notice: a comment from another ship, a reply on a
/// forum, a share or its end, an ask to edit, a followed folder's news.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Notice {
    pub id: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default, deserialize_with = "when_text")]
    pub when: String,
    #[serde(default)]
    pub who: String,
    #[serde(default)]
    pub host: String,
    #[serde(default, rename = "where")]
    pub place: String,
    /// The thread a forum notice is about, or 0.
    #[serde(default)]
    pub post: u64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub read: bool,
}

/// Whether text is a board's name as the ship writes one: a term.
fn board_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_lowercase()) && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// What pressing Open on a notice shows here.
#[derive(Debug, PartialEq)]
pub enum Opens {
    /// A page of this ship.
    Page(String),
    /// A page another ship shared: its host and whole path. Or one memory.
    Shared(Shared),
    /// A folder of memories another ship shared: its row in shared with me, which is unfolded. Its index is no document.
    KnowDir(Shared),
    /// The Access screen, where an ask is answered.
    Access,
    /// A forum thread: the board's key as the forum screen has it (its name, or `~host/name` for
    /// another ship's), and the thread. The board itself when the notice names no thread.
    Thread(String, Option<u64>),
    /// An address to read in the browser: a followed folder on its host.
    Address(String),
    /// Nothing this client can show.
    Nothing,
}

impl Notice {
    /// The line that says what it is about, in the web client's words.
    pub fn label(&self) -> String {
        let title = if self.title.is_empty() { String::new() } else { format!(": {}", self.title) };
        let shared = || crate::swm::from_path(&self.host, &self.place).name().to_owned();
        match self.kind.as_str() {
            "comment" => format!("comment on {}", self.place),
            "ask" => format!("asks to edit {}", self.title),
            "share" => format!("shared {}", shared()),
            "reshare" => format!("changed the share of {}", shared()),
            "unshare" => format!("stopped sharing {}", shared()),
            "asked" => format!("answered your ask on {}", shared()),
            "remote" => format!("reply on {}/{}{title}", self.host, self.place),
            "reply" => format!("reply on {}{title}", self.place),
            "folder" if !self.title.is_empty() => self.title.clone(),
            _ => self.place.clone(),
        }
    }

    pub fn opens(&self) -> Opens {
        match self.kind.as_str() {
            "comment" => Opens::Page(self.place.clone()),
            "ask" => Opens::Access,
            // a memory is classed by its path, as the notice has no kind: one opens as a shared memory, and a folder of them unfolds
            "share" | "reshare" | "asked" if crate::swm::from_path(&self.host, &self.place).know() => {
                let sh = crate::swm::from_path(&self.host, &self.place);
                if sh.dir { Opens::KnowDir(sh) } else { Opens::Shared(sh) }
            }
            // a folder shared whole is read at its address, as the web does: its index is no page
            "share" | "reshare" | "asked" if crate::swm::address(&self.host, &self.place).is_some() => Opens::Address(crate::swm::address(&self.host, &self.place).unwrap_or_default()),
            "share" | "reshare" | "asked" if !self.place.ends_with('/') => Opens::Shared(crate::swm::from_path(&self.host, &self.place)),
            // a reply on a board of this ship's, or on another's: as the web goes to `/forum/<where>/<post>` and `/forum-remote/<host>/...`
            "reply" | "remote" if board_name(&self.place) => {
                let key = if self.kind == "remote" { format!("{}/{}", self.host, self.place) } else { self.place.clone() };
                Opens::Thread(key, (self.post > 0).then_some(self.post))
            }
            // a followed folder's news: the folder on its host
            "folder" if self.place.starts_with('/') && self.host.starts_with('~') => Opens::Address(format!("urb://{}{}/", self.host, self.place.trim_end_matches('/'))),
            _ => Opens::Nothing,
        }
    }
}

#[derive(Deserialize)]
struct Notices {
    #[serde(default)]
    items: Vec<Notice>,
}

/// Combined fast inbox response from `GET /apps/lattice/inbox`.
#[derive(Debug, Default, Deserialize)]
pub struct InboxFast {
    #[serde(default)]
    pub held: Vec<Comment>,
    #[serde(default)]
    pub items: Vec<Notice>,
    #[serde(default)]
    pub asks: Asks,
}

/// The inbox's counts: held comet comments and unread notices.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
pub struct Waiting {
    #[serde(default)]
    pub held: u32,
    #[serde(default)]
    pub unread: u32,
}

/// An ask for edit on a page, folder, or single memory: one waiting on this ship
/// (`ship` asked), or one this ship sent (`host` was asked).
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Ask {
    #[serde(default, alias = "host")]
    pub ship: String,
    pub path: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub note: String,
    #[serde(default, deserialize_with = "when_text")]
    pub when: String,
    /// `"page"` or `"know"` (empty on older ships that omit `kind`).
    #[serde(default)]
    pub kind: String,
}

#[derive(Debug, Default, Deserialize, PartialEq)]
pub struct Asks {
    #[serde(default)]
    pub pending: Vec<Ask>,
    #[serde(default)]
    pub sent: Vec<Ask>,
}

/// Shared HTTP agent for authenticated ship requests. Redirects are disabled
/// structurally so session cookies are never forwarded to another host.
/// Callers set per-request overall timeouts on each `ureq::Request`.
#[cfg(not(target_arch = "wasm32"))]
fn ship_agent() -> &'static ureq::Agent {
    static AGENT: std::sync::OnceLock<ureq::Agent> = std::sync::OnceLock::new();
    AGENT.get_or_init(|| ureq::AgentBuilder::new().redirects(0).build())
}

/// Shared HTTP agent for unauthenticated external fetches where redirects are allowed.
/// Callers set per-request overall timeouts on each `ureq::Request`.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn public_agent() -> &'static ureq::Agent {
    static AGENT: std::sync::OnceLock<ureq::Agent> = std::sync::OnceLock::new();
    AGENT.get_or_init(|| ureq::AgentBuilder::new().build())
}

/// Shared HTTP agent for long-lived authenticated SSE streams with per-read
/// silence timeout `quiet` seconds and no overall request deadline.
#[cfg(not(target_arch = "wasm32"))]
fn sse_agent(quiet: u64) -> ureq::Agent {
    static AGENTS: std::sync::OnceLock<std::sync::Mutex<std::collections::BTreeMap<u64, ureq::Agent>>> = std::sync::OnceLock::new();
    let map = AGENTS.get_or_init(Default::default);
    let mut guard = map.lock().unwrap_or_else(|e| e.into_inner());
    guard
        .entry(quiet)
        .or_insert_with(|| ureq::AgentBuilder::new().redirects(0).timeout_connect(Duration::from_secs(15)).timeout_read(Duration::from_secs(quiet)).build())
        .clone()
}

/// The most an image may weigh, fetched.
const IMAGE_MAX: u64 = 8 * 1024 * 1024;

/// Returns true if a URL path segment is a dot traversal (`.` or `..`), including
/// percent-encoded `%2e` variants or encoded slashes/backslashes (`%2f`, `%5c`).
fn is_traversal_segment(seg: &str) -> bool {
    let lower = seg.to_ascii_lowercase();
    if lower.contains('\\') || lower.contains("%2f") || lower.contains("%5c") {
        return true;
    }
    let decoded = lower.replace("%2e", ".");
    decoded == "." || decoded == ".."
}

/// Whether a cookie-authenticated page subresource URL is safe to fetch from
/// the owner's ship: path must stay strictly under `/apps/lattice/` with no
/// ASCII control characters, no `.`/`..` or `%2e`-encoded traversal, and no
/// query string other than optional bare `?data`.
pub fn cookie_image_url_ok(url: &str) -> bool {
    if url.bytes().any(|b| b < 0x20 || b == 0x7f) {
        return false;
    }
    let trimmed = url.trim();
    let path_and_q = if let Some(rest) = trimmed.strip_prefix("http://").or_else(|| trimmed.strip_prefix("https://")) {
        let Some(slash) = rest.find('/') else { return false };
        &rest[slash..]
    } else if trimmed.starts_with('/') {
        trimmed
    } else {
        return false;
    };
    let before_hash = path_and_q.split('#').next().unwrap_or(path_and_q);
    let (path, query) = match before_hash.split_once('?') {
        Some((p, q)) => (p, Some(q)),
        None => (before_hash, None),
    };
    if !path.starts_with("/apps/lattice/") {
        return false;
    }
    if path.split('/').any(is_traversal_segment) {
        return false;
    }
    query.is_none_or(|q| q == "data")
}

/// Fetches bytes for a page-referenced image/asset. When `cookie` is attached,
/// enforces `cookie_image_url_ok` so untrusted page markup can never invoke
/// state-changing ship routes or paths outside `/apps/lattice/`.
pub fn fetch_page_image(url: &str, cookie: Option<&str>) -> Result<Vec<u8>, String> {
    if cookie.is_some() && !cookie_image_url_ok(url) {
        return Err("refused authenticated subresource URL".into());
    }
    fetch_bytes(url, cookie)
}

/// The bytes at a URL, for an image: `http` and `https` only, 8 MB at
/// most, twenty seconds at most. The cookie goes only where it is given.
pub fn fetch_bytes(url: &str, cookie: Option<&str>) -> Result<Vec<u8>, String> {
    #[cfg(target_arch = "wasm32")]
    {
        web::fetch_bytes_fiber(url, cookie.is_some())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return Err("not a web address".into());
        }
        let agent = if cookie.is_some() { ship_agent() } else { public_agent() };
        let mut req = agent.get(url).timeout(Duration::from_secs(20));
        if let Some(c) = cookie {
            req = req.set("cookie", c).set("sec-fetch-dest", "image");
        }
        let res = req.call().map_err(|e| match e {
            ureq::Error::Status(code, _) => format!("{code}"),
            e => e.to_string(),
        })?;
        if cookie.is_some() && (300..400).contains(&res.status()) {
            return Err(format!("{}", res.status()));
        }
        let mut out = Vec::new();
        std::io::Read::read_to_end(&mut std::io::Read::take(res.into_reader(), IMAGE_MAX + 1), &mut out).map_err(|e| e.to_string())?;
        if out.len() as u64 > IMAGE_MAX {
            return Err("larger than 8 MB".into());
        }
        Ok(out)
    }
}

/// A captured page's name: `inbox/YYYY-MM-DD-NNNN`, the date and four
/// digits drawn from `seed`, drawn again while `taken` says the name is used.
pub fn capture_name(date: &str, mut seed: u64, taken: &dyn Fn(&str) -> bool) -> String {
    loop {
        let name = format!("inbox/{date}-{:04}", seed % 10_000);
        if !taken(&name) {
            return name;
        }
        // any step that walks all ten thousand
        seed = seed.wrapping_add(7919);
    }
}

/// The names a day's journal page may have: the dashed one the ship's
/// journal pass writes, then two dotted ones older pages were started at.
pub fn journal_forms(date: &str) -> Vec<String> {
    let p: Vec<&str> = date.split('-').collect();
    let [y, m, d] = p.as_slice() else { return vec![format!("journal/{date}")] };
    let bare = |n: &str| n.trim_start_matches('0').to_owned();
    vec![format!("journal/{date}"), format!("journal/{y}.{}.{}", bare(m), bare(d)), format!("journal/{y}.{m}.{d}")]
}

/// The local date, `YYYY-MM-DD`: the same day the journal is on.
pub fn today() -> String {
    crate::journal::iso(crate::journal::today())
}

/// A note cut to whole characters within the 280 bytes a host keeps.
pub fn clip_note(s: &str) -> &str {
    let mut end = s.len().min(280);
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// What the ship says of map tiles: whether a Mapbox token is set (the
/// token itself is never told), and the deepest zoom it gives.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct TileStatus {
    #[serde(default)]
    pub token: bool,
    /// The token in use is the one set in orrery, none being set here.
    #[serde(default)]
    pub orrery: bool,
    #[serde(default)]
    pub max: u32,
    #[serde(default)]
    pub styles: Vec<String>,
}

#[derive(Deserialize)]
struct Templates {
    #[serde(default)]
    templates: Vec<String>,
}

/// Pages and memories that link to a document.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BacklinkSet {
    pub pages: Vec<String>,
    pub memories: Vec<String>,
}

#[derive(Deserialize)]
struct Backlinks {
    #[serde(default)]
    links: Vec<String>,
    #[serde(default)]
    memories: Vec<String>,
}

#[derive(Deserialize)]
struct Comets {
    #[serde(default)]
    mode: String,
    /// The comets' comments on this page that wait for the owner's yes, newest first.
    #[serde(default)]
    pending: Vec<Comment>,
}

#[derive(Deserialize)]
struct Inbox {
    #[serde(default)]
    items: Vec<Comment>,
    /// How many there are in all: the ship sends the newest 200.
    #[serde(default)]
    total: u64,
}

#[derive(Deserialize)]
struct Rendered {
    #[serde(default)]
    comments: bool,
    /// The page as the ship renders it, for a kind it renders.
    #[serde(default)]
    html: String,
    /// Said only of `orrery/map`: whether orrery keeps it.
    #[serde(default)]
    kept: Option<bool>,
}

/// Whether an address is a picture's, as the ship's forum reckons it (`+is-image-url` in
/// `lattice-forum-render.hoon`): on the web, and ending as a picture's name ends.
pub fn is_image_url(url: &str) -> bool {
    let u = url.trim().to_lowercase();
    (u.starts_with("http://") || u.starts_with("https://")) && [".jpg", ".jpeg", ".png", ".gif", ".webp", ".svg", ".bmp"].iter().any(|e| u.ends_with(e))
}

/// The pictures a forum post's text names, in the order they come, each once and eight at most: a
/// Markdown image, a link to a picture, or a picture's address on its own. Only an address
/// `is_image_url` takes, so nothing that is not plainly a picture on the web is ever offered.
pub fn text_images(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut fenced = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        for word in line.split(|c: char| c.is_whitespace() || matches!(c, '(' | ')' | '<' | '>' | '[' | ']' | '"' | '\'')) {
            let at = word.find("https://").or_else(|| word.find("http://"));
            let Some(url) = at.map(|i| word[i..].trim_end_matches(['.', ',', ';', ':', '!', '?'])) else { continue };
            if is_image_url(url) && !out.iter().any(|u| u == url) && out.len() < 8 {
                out.push(url.to_owned());
            }
        }
    }
    out
}

/// A date as the ship writes one (`~2026.11.17..17.25.11..b165`), in seconds since 1970. None for
/// what is not one. Dates are compared by this, never as text: as text the 9th comes after the 10th.
pub fn da_secs(da: &str) -> Option<i64> {
    let mut parts = da.trim().strip_prefix('~')?.split("..");
    let mut date = parts.next()?.split('.').map(|n| n.parse::<i64>().ok());
    let (y, m, d) = (date.next()??, date.next()??, date.next()??);
    let mut time = parts.next().unwrap_or("0.0.0").split('.').map(|n| n.parse::<i64>().ok());
    let (h, min, sec) = (time.next()??, time.next().flatten().unwrap_or(0), time.next().flatten().unwrap_or(0));
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || !(0..24).contains(&h) || !(0..60).contains(&min) || !(0..60).contains(&sec) {
        return None;
    }
    if !(-1_000_000..=1_000_000).contains(&y) {
        return None;
    }
    // days since 1970 of a date in the calendar in use, by the usual count of eras of 400 years
    let y = if m <= 2 { y.checked_sub(1)? } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let days = era
        .checked_mul(146_097)?
        .checked_add(yoe.checked_mul(365)?)?
        .checked_add(yoe / 4)?
        .checked_sub(yoe / 100)?
        .checked_add(doy)?
        .checked_sub(719_468)?;
    days.checked_mul(86_400)?
        .checked_add(h.checked_mul(3_600)?)?
        .checked_add(min.checked_mul(60)?)?
        .checked_add(sec)
}

/// One stored revision of a page or memory.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Rev {
    pub rev: u64,
    /// When it was written, as the ship writes a date (`~2026.11.17..17.25.11..b165`).
    #[serde(default)]
    pub updated: String,
    /// Who wrote this revision: `"owner"`, an agent key's `by`, or a peer `@p`.
    #[serde(default)]
    pub writer: Option<String>,
    /// Writer category: `"owner"`, `"agent"`, or `"peer"`.
    #[serde(default)]
    pub writer_kind: Option<String>,
    /// Operation that produced this revision (`"create"`, `"save"`, `"conflict-save"`, `"remote-save"`, `"verify"`, `"tag"`, etc.).
    #[serde(default)]
    pub op: Option<String>,
}

impl Rev {
    /// Formats a ship date (`~2026.11.17..17.25.11..b165`) as `2026-11-17 17:25`.
    pub fn format_when(updated: &str) -> String {
        let parts: Vec<&str> = updated.trim_start_matches('~').split("..").collect();
        let date: Vec<&str> = parts.first().map_or(Vec::new(), |d| d.split('.').collect());
        let time: Vec<&str> = parts.get(1).map_or(Vec::new(), |t| t.split('.').collect());
        match (date.as_slice(), time.as_slice()) {
            ([y, m, d], [h, min, ..]) => format!("{y}-{m:0>2}-{d:0>2} {h:0>2}:{min:0>2}"),
            ([y, m, d], _) => format!("{y}-{m:0>2}-{d:0>2}"),
            _ => updated.to_owned(),
        }
    }

    /// The date as people write it: `2026-11-17 17:25`. The ship's own
    /// text when it is not a date this reads.
    pub fn when(&self) -> String {
        Self::format_when(&self.updated)
    }

    /// Compact writer + operation attribution line for the History pane (`None` on pre-attribution revisions).
    pub fn attribution(&self) -> Option<String> {
        let writer = self.writer.as_deref().map(str::trim).filter(|w| !w.is_empty()).map(|w| match self.writer_kind.as_deref() {
            Some("agent") => format!("{w} (agent)"),
            Some("owner") => "owner".to_owned(),
            _ => w.to_owned(),
        });
        let op = self.op.as_deref().map(str::trim).filter(|o| !o.is_empty()).map(|o| match o {
            "create" => "created",
            "save" => "saved",
            "conflict-save" => "conflict save",
            "remote-save" => "remote save",
            "verify" => "verified",
            "supersede" => "superseded",
            "tag" => "tagged",
            "untag" => "untagged",
            "restore" => "restored",
            "move" => "moved",
            "link-rewrite" => "links updated",
            "keep" => "kept",
            "import" => "imported",
            other => other,
        });
        match (writer, op) {
            (Some(w), Some(o)) => Some(format!("{w} \u{b7} {o}")),
            (Some(w), None) => Some(w),
            (None, Some(o)) => Some(o.to_owned()),
            (None, None) => None,
        }
    }
}

#[derive(Deserialize)]
struct History {
    revisions: Vec<Rev>,
}

#[derive(Deserialize)]
struct Saved {
    /// None when the ship did not see the write yet on a page that was not there before: a new page's first rev is 0, or above the old ones at a name used before.
    #[serde(default)]
    rev: Option<u64>,
    /// The page had changed since the revision the save named: it was applied all the same, and what it replaced is kept at `kept`.
    #[serde(default)]
    conflicted: bool,
    #[serde(default)]
    kept: String,
}

/// Now, in seconds since 1970.
#[cfg(not(target_arch = "wasm32"))]
fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The ships signed in on this computer, and the one in front. None in a test, which never reads
/// the sessions of whoever runs it, and none in a browser, where the ship is the page's own.
pub fn ships() -> Vec<Ship> {
    #[cfg(not(target_arch = "wasm32"))]
    if !cfg!(test)
        && let Some(dir) = session_path().as_deref().and_then(std::path::Path::parent) {
            let all = crate::accounts::load_at(dir, now_secs());
            return all.list.iter().map(|a| Ship { url: a.url.clone(), name: a.name().to_owned(), ship: a.ship().to_owned(), expired: a.expired, front: all.front.as_deref() == Some(a.url.as_str()), label: a.label.clone(), colour: a.colour.clone() }).collect();
        }
    Vec::new()
}

/// One ship signed in, as the window lists it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ship {
    pub url: String,
    /// What it is called: the owner's label, or the ship's name.
    pub name: String,
    pub ship: String,
    pub expired: bool,
    pub front: bool,
    /// The owner's own name for it and the colour they gave it, when they gave any.
    pub label: String,
    pub colour: String,
}

/// The colours a ship can be given, to tell it from the others at a glance.
pub const SHIP_COLOURS: [&str; 8] = ["#D1495B", "#E08E45", "#E6C229", "#4A7C59", "#2A9D8F", "#3A86C8", "#7A5AF8", "#B5179E"];

/// Gives a ship a label and a colour, or takes them off. False when it is not signed in.
pub fn ship_dress(url: &str, label: &str, colour: &str) -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    if !cfg!(test)
        && let Some(dir) = session_path().as_deref().and_then(std::path::Path::parent) {
            return crate::accounts::update_at(dir, now_secs(), |all| {
                let ok = all.dress(url, label, colour);
                (ok, ok)
            })
            .unwrap_or(false);
        }
    let _ = (url, label, colour);
    false
}

/// What to say when a ship's sign-in page answers with an error. Only a code turned away is the code's fault.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub fn login_refused(url: &str, status: u16) -> String {
    match status {
        400 | 401 | 403 => "that access code was refused".to_owned(),
        404 => format!("{url} answers, but has no sign-in page there. Is it the ship's own address?"),
        500..=599 => format!("{url} answered with an error of its own ({status}). It may be starting up: try again in a moment"),
        other => format!("{url} answered {other} to the sign-in"),
    }
}

/// What a ship that took the code says of lattice, from its answer to an owner's route: nothing
/// when it is there or cannot be told, and why not when it is plainly missing.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub fn lattice_missing(ship: &str, answer: &Result<String, String>) -> Option<String> {
    match answer {
        Err(e) if e.starts_with("404") || (e.starts_with("307") && !e.contains("/~/login")) => {
            Some(format!("{ship} took the code, but lattice does not answer there. It needs grubbery installed, and lattice on it"))
        }
        _ => None,
    }
}

/// The session of every ship signed in whose session still stands: its address and its cookie.
/// A mount of a ship is made with that ship's own, whichever ship is in front.
pub fn ship_sessions() -> Vec<(String, String)> {
    #[cfg(not(target_arch = "wasm32"))]
    if !cfg!(test)
        && let Some(dir) = session_path().as_deref().and_then(std::path::Path::parent) {
            return crate::accounts::load_at(dir, now_secs()).list.into_iter().filter(|a| !a.expired).map(|a| (a.url, a.cookie)).collect();
        }
    Vec::new()
}

/// One thing that waited and was sent to a ship: by the watcher while the ship was not in front,
/// or by the window when the files could not be written after it.
#[derive(Clone, Debug, PartialEq)]
pub enum BgSent {
    Save(String, Queued),
    Op(QueuedOp),
}

/// Held while anything that waited is being sent to a ship, by the window or by the watcher of the
/// ships not in front: one sender at a time, so nothing is ever sent by both.
#[cfg(not(target_arch = "wasm32"))]
static SENDING: std::sync::Mutex<()> = std::sync::Mutex::new(());
/// What the watcher sent, by `(url, ship)`, until the window has taken it out of its own list.
static BG_SENT: std::sync::Mutex<Vec<(String, String, BgSent)>> = std::sync::Mutex::new(Vec::new());

/// The lock every sender of waiting saves holds.
#[cfg(not(target_arch = "wasm32"))]
pub fn send_lock() -> std::sync::MutexGuard<'static, ()> {
    SENDING.lock().unwrap_or_else(|e| e.into_inner())
}

/// Non-blocking reentrancy guard for `drain()`: holds `SENDING` on native targets,
/// and uses an `AtomicBool` on `wasm32` so a suspended JSPI fiber never deadlocks on
/// `std::sync::Mutex` if another fiber enters `drain()`.
#[cfg(not(target_arch = "wasm32"))]
pub struct SendGuard(#[allow(dead_code)] std::sync::MutexGuard<'static, ()>);

#[cfg(target_arch = "wasm32")]
pub struct SendGuard;

#[cfg(target_arch = "wasm32")]
static WASM_SENDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(target_arch = "wasm32")]
impl Drop for SendGuard {
    fn drop(&mut self) {
        WASM_SENDING.store(false, std::sync::atomic::Ordering::Release);
    }
}

pub fn try_send_guard() -> Option<SendGuard> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        Some(SendGuard(send_lock()))
    }
    #[cfg(target_arch = "wasm32")]
    {
        WASM_SENDING
            .compare_exchange(false, true, std::sync::atomic::Ordering::AcqRel, std::sync::atomic::Ordering::Acquire)
            .ok()
            .map(|_| SendGuard)
    }
}

/// What the watcher has sent to `(url, ship)` that the window has not yet been told of.
pub fn bg_sent(url: &str, ship: &str, take: bool) -> Vec<BgSent> {
    let mut all = BG_SENT.lock().unwrap_or_else(|e| e.into_inner());
    let mine: Vec<BgSent> = all.iter().filter(|(u, s, _)| u == url && s == ship).map(|(_, _, x)| x.clone()).collect();
    if take {
        all.retain(|(u, s, _)| !(u == url && s == ship));
    }
    mine
}

#[cfg(not(target_arch = "wasm32"))]
fn bg_clear(url: &str, ship: &str) {
    BG_SENT.lock().unwrap_or_else(|e| e.into_inner()).retain(|(u, s, _)| !(u == url && s == ship));
}

fn bg_clear_url(url: &str) {
    let norm = url.trim().trim_end_matches('/');
    BG_SENT.lock().unwrap_or_else(|e| e.into_inner()).retain(|(u, _, _)| u.trim().trim_end_matches('/') != norm);
}

fn bg_clear_all() {
    BG_SENT.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

/// Notes a thing as sent by the watcher, for a test of how the window takes it.
#[cfg(test)]
pub fn bg_note_for_test(url: &str, ship: &str, x: BgSent) {
    BG_SENT.lock().unwrap_or_else(|e| e.into_inner()).push((url.to_owned(), ship.to_owned(), x));
}

/// What is known of a ship signed in that is not in front, from one look at it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShipSeen {
    /// It answered.
    pub up: bool,
    /// The notices on it not read yet.
    pub unread: usize,
    /// The saves and other changes made here that wait to be sent to it. They go when it is gone to.
    pub waiting: usize,
    /// It turned the session away: its code is wanted again.
    pub expired: bool,
    /// How many of the waiting saves the ship refused for good, each kept as a page of its own there.
    pub aside: usize,
}

/// What a ship's answer to a look says of it. `waiting` is counted from what is kept here.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub fn ship_seen(notices: Result<Vec<Notice>, String>, waiting: usize) -> ShipSeen {
    match notices {
        Ok(n) => ShipSeen { up: true, unread: n.iter().filter(|x| !x.read).count(), waiting, expired: false, aside: 0 },
        // the ship answers and will not have this session
        Err(e) if lapsed(&e) => ShipSeen { up: true, unread: 0, waiting, expired: true, aside: 0 },
        Err(_) => ShipSeen { up: false, unread: 0, waiting, expired: false, aside: 0 },
    }
}

/// Looks at a ship signed in: one light request, its notices. A session it turns away is marked,
/// so the list of ships says its code is wanted again.
#[cfg(all(not(target_arch = "wasm32"), not(test)))]
pub fn ship_look(url: &str, cookie: &str, stop: &std::sync::atomic::AtomicBool) -> ShipSeen {
    let c = Conn { url: url.to_owned(), cookie: cookie.to_owned() };
    let mut seen = ship_seen(c.notices(), c.queue().len() + c.ops().len());
    // a ship that answers is sent what waited for it, as it would be were it in front
    if seen.up && !seen.expired && seen.waiting > 0 {
        seen.aside = c.send_waiting(stop);
        seen.waiting = c.queue().len() + c.ops().len();
    }
    if seen.expired
        && let Some(dir) = session_path().as_deref().and_then(std::path::Path::parent) {
            let _ = crate::accounts::update_at(dir, now_secs(), |all| {
                // only the session that was turned away is marked: one signed in again since holds another cookie, and is good
                if all.get(url).is_some_and(|a| a.cookie == cookie) {
                    all.expire(url);
                    (true, ())
                } else {
                    (false, ())
                }
            });
        }
    seen
}

/// Brings another ship signed in to the front, for the next `Conn::load`. False when it is not signed in.
pub fn ship_bring(url: &str) -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    if !cfg!(test)
        && let Some(dir) = session_path().as_deref().and_then(std::path::Path::parent) {
            return crate::accounts::update_at(dir, now_secs(), |all| {
                let ok = all.bring(url, now_secs());
                (ok, ok)
            })
            .unwrap_or(false);
        }
    let _ = url;
    false
}

/// Signs out of every ship.
pub fn ships_forget() {
    bg_clear_all();
    #[cfg(not(target_arch = "wasm32"))]
    if !cfg!(test)
        && let Some(dir) = session_path().as_deref().and_then(std::path::Path::parent)
        && let Ok(list) = crate::accounts::update_at(dir, now_secs(), |all| {
            let list = std::mem::take(&mut all.list);
            all.front = None;
            (true, list)
        })
    {
        for a in list {
            end_session(a.url, a.cookie);
        }
    }
}

/// Removes `kept` only if `(url, ship)` has not been re-added as an active account in `dir`.
#[cfg(not(target_arch = "wasm32"))]
fn remove_kept_if_inactive(dir: Option<&std::path::Path>, url: &str, ship: &str, kept: Option<std::path::PathBuf>) {
    let Some(kept) = kept else { return };
    let norm = url.trim().trim_end_matches('/');
    let active = dir.is_some_and(|d| {
        crate::accounts::load_at(d, now_secs())
            .list
            .iter()
            .any(|a| a.url == norm && a.ship() == ship)
    });
    if !active {
        let _ = std::fs::remove_file(kept);
    }
}

/// Ends a session that was signed out of: the ship is asked to end it,
/// so the cookie is good for nothing, and the copy of every page's text
/// kept on this device for it is taken away, with the copy of the session
/// handed to a mounter. Before this, signing out only forgot the session
/// here, and these stayed. What still waits to
/// be sent to the ship is left: it is work not yet saved there.
#[cfg(not(target_arch = "wasm32"))]
fn end_session(url: String, cookie: String) {
    let ship = (Conn { url: url.clone(), cookie: cookie.clone() }).ship().to_owned();
    let kept = kept_path(&url, &ship);
    let accounts_dir = session_path().as_deref().and_then(std::path::Path::parent).map(std::path::Path::to_path_buf);
    bg_clear(&url, &ship);
    // and the copy of the session a mount of this ship was started with: a ship that is away now never ends it, and it would stay good on disk
    crate::mounts::forget_session(&url);
    let (url_after, ship_after, kept_after, dir_after) = (url.clone(), ship.clone(), kept.clone(), accounts_dir.clone());
    // asked once and not waited for: a ship that is away keeps the session until it lapses
    let spawned = std::thread::Builder::new().name("sign-out".to_owned()).spawn(move || {
        // what still waits is sent first, while the session is good and the kept tree is still on disk for `kept_link`
        let c = Conn { url: url_after.clone(), cookie: cookie.clone() };
        if !c.queue().is_empty() || !c.ops().is_empty() {
            let _ = c.send_waiting_inner(&std::sync::atomic::AtomicBool::new(false), false);
        }
        remove_kept_if_inactive(dir_after.as_deref(), &url_after, &ship_after, kept_after);
        let _ = ship_agent().post(&format!("{url_after}/~/logout")).timeout(Duration::from_secs(10)).set("cookie", &cookie).send_string("");
    });
    if spawned.is_err() {
        remove_kept_if_inactive(accounts_dir.as_deref(), &url, &ship, kept);
    }
}

/// Where a signed-in session is kept between runs: the app's own file,
/// readable by its owner alone.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn session_path() -> Option<std::path::PathBuf> {
    let dir = config_dir()?;
    // before anything is read or signed in to: what was kept under an address alone is given to its ship
    // only while the sessions on disk are those of before. A test's own folder alone is looked at in a test
    #[cfg(all(not(test), not(target_arch = "wasm32")))]
    adopt_old_names(&dir);
    #[cfg(all(test, not(target_arch = "wasm32")))]
    if TEST_CONFIG.with(|t| t.borrow().is_some()) {
        adopt_old_names(&dir);
    }
    Some(dir.join("session.json"))
}

/// The part of a kept file's name that says whose it is: the ship's name, then its address. Every
/// byte that is not a letter, a digit or one of `.-~` is written `%XX`, so two ships or two
/// addresses never make one name, and `+` stands only between the two. A name too long for a file
/// is cut and ends in a sum of the whole of it, after `%%`, which no other name holds.
fn ship_key(url: &str, ship: &str) -> String {
    let esc = |t: &str| t.bytes().map(|b| if b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'~') { (b as char).to_string() } else { format!("%{b:02X}") }).collect::<String>();
    let key = format!("{}+{}", esc(ship), esc(url));
    if key.len() <= 180 {
        return key;
    }
    // ponytail: FNV-1a, to tell long names apart, not to keep anyone out. The address is the owner's own
    let sum = key.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    format!("{}%%{sum:016x}", &key[..160])
}

/// The part of a file's name an address made before files were named for a ship: every character
/// that is not a letter or a digit a dash. Two addresses could make one, and it names no ship.
#[cfg(not(target_arch = "wasm32"))]
fn old_key(url: &str) -> String {
    url.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect()
}

/// One of a ship's own files: `what` is `kept`, `waiting`, `ops` or `prefs`.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn ship_file(what: &str, url: &str, ship: &str) -> Option<std::path::PathBuf> {
    let name = format!("{what}-{}.json", ship_key(url, ship));
    #[cfg(test)]
    if let Some(dir) = TEST_SHIP_DIRS.lock().unwrap_or_else(|e| e.into_inner()).get(url) {
        return Some(dir.join(name));
    }
    Some(session_path()?.with_file_name(name))
}

#[cfg(test)]
/// A folder for each address a test's stand-in ship answers at: what is kept for a ship there is
/// made and read in it from any thread, the window's workers too, and goes with the test.
pub(crate) static TEST_SHIP_DIRS: std::sync::Mutex<std::collections::BTreeMap<String, std::path::PathBuf>> = std::sync::Mutex::new(std::collections::BTreeMap::new());

/// The file that says the files in a folder are named for their ships.
#[cfg(not(target_arch = "wasm32"))]
const NAMED_BY_SHIP: &str = "named-by-ship";

/// Gives the files kept under an address alone to the ship they are for, once, at the first run
/// that names files for a ship. Such a file says nothing of whose it is, so it is given only to
/// the ship signed in at its address at that moment, and only when no other ship signed in makes
/// the same old name. Any other is left as it is, under its old name, and is never read or sent
/// again: a ship signed in later may not be the one it was written for.
#[cfg(not(target_arch = "wasm32"))]
fn adopt_old_names(dir: &std::path::Path) {
    let mark = dir.join(NAMED_BY_SHIP);
    if mark.exists() {
        return;
    }
    let ships = signed_in_at(dir);
    for (url, ship) in &ships {
        let old = old_key(url);
        if ships.iter().filter(|(u, _)| old_key(u) == old).count() != 1 {
            continue;
        }
        for what in ["kept", "waiting", "ops", "prefs"] {
            let (from, to) = (dir.join(format!("{what}-{old}.json")), dir.join(format!("{what}-{}.json", ship_key(url, ship))));
            if std::fs::symlink_metadata(&from).is_ok_and(|m| m.is_file()) && std::fs::symlink_metadata(&to).is_err() {
                let _ = std::fs::rename(&from, &to);
            }
        }
    }
    // the mark is what stops a ship signed in later from being given what is left
    let _ = write_private(&mark, b"");
}

/// The ships signed in on this computer, by address and name: those kept, and the environment's.
#[cfg(not(target_arch = "wasm32"))]
fn signed_in_at(dir: &std::path::Path) -> Vec<(String, String)> {
    let mut ships: Vec<(String, String)> = crate::accounts::load_at(dir, now_secs()).list.iter().map(|a| (a.url.clone(), a.ship().to_owned())).collect();
    if let Some(c) = Conn::from_env().map(|c| (c.url.clone(), c.ship().to_owned()))
        && !ships.contains(&c) {
            ships.push(c);
        }
    ships
}

/// An older version, after this one's first run, still keeps what waits under an address alone,
/// as it always did: a window of it left open, or the older program run again. At each start a
/// file of that kind written since the mark is taken in by the ship signed in at its address, by
/// the first run's rule (one ship signed in makes that old name), and only while that ship has
/// nothing waiting of its own: two lists of deletes and saves cannot be put in one order. A file
/// from before the mark is never taken in: a ship signed in since may not be the one it was for.
/// Answers the files under an address alone that still hold a save, a delete or a move and were
/// not taken in. Whose they are cannot be told, so they are never sent, and the window says where
/// they are.
#[cfg(not(target_arch = "wasm32"))]
pub fn adopt_late() -> Vec<std::path::PathBuf> {
    let Some(dir) = config_dir() else { return Vec::new() };
    // a test's own folder alone is looked at in a test
    #[cfg(test)]
    if TEST_CONFIG.with(|t| t.borrow().is_none()) {
        return Vec::new();
    }
    adopt_old_names(&dir);
    let Some(mark) = std::fs::metadata(dir.join(NAMED_BY_SHIP)).and_then(|m| m.modified()).ok() else { return Vec::new() };
    // no file, one written since the mark, or one from before it
    let since = |p: &std::path::Path| std::fs::symlink_metadata(p).ok().filter(std::fs::Metadata::is_file).map(|m| m.modified().is_ok_and(|t| t > mark));
    // a file that is not there is empty, and one that cannot be read is not taken in
    fn read<T: serde::de::DeserializeOwned + Default>(p: &std::path::Path) -> Option<T> {
        match std::fs::read(p) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(T::default()),
            Err(_) => None,
            Ok(b) => serde_json::from_slice(&b).ok(),
        }
    }
    let ships = signed_in_at(&dir);
    for (url, ship) in &ships {
        let old = old_key(url);
        if ships.iter().filter(|(u, _)| old_key(u) == old).count() != 1 {
            continue;
        }
        let (oq, oo) = (dir.join(format!("waiting-{old}.json")), dir.join(format!("ops-{old}.json")));
        let (wq, wo) = (since(&oq), since(&oo));
        if !(wq == Some(true) || wo == Some(true)) || wq == Some(false) || wo == Some(false) {
            continue;
        }
        let (Some(qp), Some(op)) = (queue_path(url, ship), ops_path(url, ship)) else { continue };
        let _held = waiting_lock(&qp);
        let (Some(q), Some(o)) = (read::<Queue>(&oq), read::<Vec<QueuedOp>>(&oo)) else { continue };
        // the ship's own lists, empty: one that holds anything, or cannot be read, is not written over
        if read::<Queue>(&qp).is_none_or(|q| !q.is_empty()) || read::<Vec<QueuedOp>>(&op).is_none_or(|o| !o.is_empty()) {
            continue;
        }
        // serialize both before touching disk, write queue first, and roll it back if ops fails so neither file is left non-empty on partial failure
        let wrote = (|| -> Result<(), String> {
            let qb = serde_json::to_vec(&q).map_err(|e| e.to_string())?;
            let ob = serde_json::to_vec(&o).map_err(|e| e.to_string())?;
            write_private(&qp, &qb)?;
            if let Err(e) = write_private(&op, &ob) {
                let _ = std::fs::remove_file(&qp);
                return Err(e);
            }
            Ok(())
        })();
        if wrote.is_ok() {
            let _ = std::fs::remove_file(&oq);
            let _ = std::fs::remove_file(&oo);
        }
    }
    let mut left: Vec<std::path::PathBuf> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            // a ship's own file has a `+` between its ship and its address. One named for an address alone has none
            let alone = ["waiting-", "ops-"].iter().any(|w| name.strip_prefix(w).and_then(|r| r.strip_suffix(".json")).is_some_and(|k| !k.contains('+')));
            let holds = || match std::fs::read(e.path()).ok().map(|b| serde_json::from_slice::<serde_json::Value>(&b)) {
                Some(Ok(serde_json::Value::Object(m))) => !m.is_empty(),
                Some(Ok(serde_json::Value::Array(a))) => !a.is_empty(),
                Some(Ok(_)) | None => false,
                Some(Err(_)) => true,
            };
            alone && holds()
        })
        .map(|e| e.path())
        .collect();
    left.sort();
    left
}

#[cfg(test)]
thread_local! {
    /// The folder a test keeps the app's files in, on its own thread: the folder of whoever runs the tests is not written to.
    pub(crate) static TEST_CONFIG: std::cell::RefCell<Option<std::path::PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// Resolves the user's home directory from environment variables:
/// `HOME`, then `USERPROFILE`, then `HOMEDRIVE` + `HOMEPATH` (Windows).
pub(crate) fn home_dir_from(
    home: Option<std::ffi::OsString>,
    userprofile: Option<std::ffi::OsString>,
    homedrive: Option<std::ffi::OsString>,
    homepath: Option<std::ffi::OsString>,
) -> Option<std::path::PathBuf> {
    let non_empty = |v: Option<std::ffi::OsString>| v.filter(|s| !s.is_empty());
    if let Some(h) = non_empty(home) {
        return Some(std::path::PathBuf::from(h));
    }
    if let Some(up) = non_empty(userprofile) {
        return Some(std::path::PathBuf::from(up));
    }
    if let (Some(mut drive), Some(path)) = (non_empty(homedrive), non_empty(homepath)) {
        drive.push(path);
        return Some(std::path::PathBuf::from(drive));
    }
    None
}

/// The current user's home directory across Linux, macOS, and Windows.
pub(crate) fn home_dir() -> Option<std::path::PathBuf> {
    home_dir_from(
        std::env::var_os("HOME"),
        std::env::var_os("USERPROFILE"),
        std::env::var_os("HOMEDRIVE"),
        std::env::var_os("HOMEPATH"),
    )
}

/// The app's own folder for what it keeps between runs.
pub(crate) fn config_dir() -> Option<std::path::PathBuf> {
    #[cfg(test)]
    if let Some(dir) = TEST_CONFIG.with(|t| t.borrow().clone()) {
        return Some(dir);
    }
    // one set and empty is not set: it would name the folder the app was started in
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(std::path::PathBuf::from);
    // a test run that names no folder keeps what it writes among the system's temporary files, never in the folder of whoever runs it: their preferences and what waits for their ships are there
    #[cfg(test)]
    if var("XDG_CONFIG_HOME").is_none() {
        return Some(std::env::temp_dir().join("lattice-rune-tests").join("lattice-rune"));
    }
    let base = var("XDG_CONFIG_HOME");
    #[cfg(target_os = "windows")]
    let base = base.or_else(|| var("APPDATA")).or_else(|| var("LOCALAPPDATA"));
    let base = base.or_else(|| home_dir().map(|h| h.join(".config")))?;
    Some(base.join("lattice-rune"))
}

/// Where a ship's tree and pages are kept between runs, to read when it
/// does not answer: beside the session, one file for each ship at each address.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn kept_path(url: &str, ship: &str) -> Option<std::path::PathBuf> {
    ship_file("kept", url, ship)
}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn keep_at(p: &std::path::Path, nodes: Vec<Node>) -> Result<(), String> {
    write_private(p, &serde_json::to_vec(&Dump { nodes, since: String::new() }).map_err(|e| e.to_string())?)
}

/// Waits for `d`. On `wasm32`, suspends the active JSPI task fiber via `setTimeout`
/// when inside a fiber instead of busy-looping or skipping retry backoffs.
pub fn pause(d: Duration) {
    #[cfg(target_arch = "wasm32")]
    {
        if rune::task::can_wait() {
            let ms = d.as_millis().min(i32::MAX as u128) as i32;
            let p = js_sys::Promise::new(&mut |resolve, _| {
                if let Some(w) = web_sys::window() {
                    let _ = w.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms);
                } else {
                    let _ = resolve.call0(&wasm_bindgen::JsValue::NULL);
                }
            });
            let _ = rune::task::wait(&p);
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    std::thread::sleep(d);
}

/// The time since 1970. The browser has no system clock to ask but its own.
pub fn since_epoch() -> Result<Duration, std::time::SystemTimeError> {
    #[cfg(target_arch = "wasm32")]
    return Ok(Duration::from_millis(js_sys::Date::now() as u64));
    #[cfg(not(target_arch = "wasm32"))]
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
}

/// Current epoch timestamp in milliseconds, safe on both native and `wasm32`.
pub fn now_millis() -> u64 {
    since_epoch().map_or(0, |d| d.as_millis() as u64)
}

/// Checks whether a browser fetch response indicates an expired session redirected to `/~/login`.
/// Browsers follow `307 -> /~/login` transparently and return HTTP 200 HTML; inspecting the
/// final response URL, `redirected` flag, and HTML login form prevents JSON parse errors and
/// triggers clean session-expiry handling.
#[cfg(any(target_arch = "wasm32", test))]
pub fn is_login_redirect(req_url: &str, final_url: &str, redirected: bool, status: u16, body: &str) -> bool {
    let req_is_login = req_url.contains("/~/login");
    if req_is_login {
        return false;
    }
    if final_url.contains("/~/login") {
        return true;
    }
    if (200..300).contains(&status) {
        let head: String = body.trim_start().chars().take(2048).collect();
        let lower = head.to_ascii_lowercase();
        if (lower.starts_with("<!doctype html") || lower.starts_with("<html"))
            && (lower.contains("action=\"/~/login")
                || lower.contains("action='/~/login")
                || (lower.contains("/~/login") && lower.contains("name=\"password\""))
                || (redirected && lower.contains("name=\"password\"") && lower.contains("<form")))
        {
            return true;
        }
    }
    false
}

/// Validates a browser fetch response, surfacing expired-session `/~/login` redirects as
/// `401: ...` (which `api::lapsed` recognizes) instead of returning HTML to JSON parsers.
#[cfg(any(target_arch = "wasm32", test))]
pub fn check_web_response(req_url: &str, final_url: &str, redirected: bool, status: u16, body: String) -> Result<String, String> {
    if status == 0 {
        return Err("the ship could not be reached".into());
    }
    if is_login_redirect(req_url, final_url, redirected, status, &body) {
        return Err("401: session expired (redirected to /~/login)".into());
    }
    if status >= 400 {
        return Err(format!("{status}: {body}"));
    }
    Ok(body)
}

/// Origin- and ship-scoped key for browser `localStorage` and IndexedDB records.
#[cfg(any(target_arch = "wasm32", test))]
pub fn web_storage_key(kind: &str, url: &str, ship: &str) -> String {
    format!("lattice-rune.{kind}.{}", ship_key(url, ship))
}

/// Cached tree payload stored in browser storage with its save timestamp.
#[cfg(any(target_arch = "wasm32", test))]
#[derive(Debug, Default, Deserialize, Serialize)]
pub struct WebKeptTree {
    pub saved_at: u64,
    pub dump: Dump,
}

/// Serializes a cached tree dump for browser storage.
#[cfg(any(target_arch = "wasm32", test))]
pub fn encode_web_kept(nodes: Vec<Node>, saved_at: u64) -> Result<String, String> {
    serde_json::to_string(&WebKeptTree { saved_at, dump: Dump { nodes, since: String::new() } }).map_err(|e| e.to_string())
}

/// Deserializes a cached tree dump from browser storage, returning `(dump, age_secs)`.
#[cfg(any(target_arch = "wasm32", test))]
pub fn decode_web_kept(raw: &str, now_secs: u64) -> Option<(Dump, u64)> {
    let mut rec: WebKeptTree = serde_json::from_str(raw).ok()?;
    rec.dump.since.clear();
    Some((rec.dump, now_secs.saturating_sub(rec.saved_at)))
}

/// Purpose of an asynchronous browser `<input type="file">` pick operation.
#[cfg(target_arch = "wasm32")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WebPickKind {
    Upload,
    VaultRestore,
    MapImport,
    #[allow(dead_code)]
    IdentityImport,
}

/// Files delivered asynchronously by the browser file picker for draining in `poll()`.
#[cfg(target_arch = "wasm32")]
#[derive(Clone, Debug)]
pub struct WebPicked {
    pub kind: WebPickKind,
    pub files: Vec<(String, Vec<u8>)>,
    /// An upload's files that no page kind holds, not read: name, size and the number `web::put_file` takes.
    pub held: Vec<(String, u64, usize)>,
}

/// Result of the asynchronous startup session check on `wasm32`.
#[cfg(target_arch = "wasm32")]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebSessionProbe {
    pub origin: String,
    pub authed: bool,
    pub ship: Option<String>,
}

/// The browser's async requests, storage, SSE streams, file pickers, downloads and print bridge.
/// Never uses synchronous `XmlHttpRequest`.
#[cfg(target_arch = "wasm32")]
pub mod web {
    use std::cell::{Cell, RefCell};
    use std::collections::{HashMap, HashSet, VecDeque};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::{JsCast, JsValue};

    pub const FORM: &str = "application/x-www-form-urlencoded";
    /// The name the preferences are kept under in the browser's storage.
    pub const PREFS: &str = "lattice-rune.prefs";
    /// Cached ship name for the current browser origin so `init()` starts without blocking.
    const SHIP_NAME_KEY: &str = "lattice-rune.ship-name";
    /// Maximum payload size mirrored into `localStorage` (larger payloads stay in memory + IndexedDB).
    const LOCAL_STORAGE_MAX: usize = 2 * 1024 * 1024;
    /// Default request timeout (ms) for fiber API fetches so hung calls cannot wedge the 4 JSPI fibers.
    const FETCH_TIMEOUT_MS: i32 = 30_000;
    /// Longer timeout (ms) for binary asset/blob fiber fetches.
    const FETCH_BYTES_TIMEOUT_MS: i32 = 120_000;
    /// Maximum cumulative bytes read from `<input type="file">` in one pick operation.
    const PICK_MAX_BYTES: u64 = 64 * 1024 * 1024;
    const IDB_NAME: &str = "lattice-rune-db";
    const IDB_STORE: &str = "kv";
    const KV_CHANNEL_NAME: &str = "lattice-rune-kv";

    struct PresenceHandle {
        es: web_sys::EventSource,
        _on_open: Closure<dyn FnMut(web_sys::Event)>,
        _on_here: Closure<dyn FnMut(web_sys::MessageEvent)>,
        _on_err: Closure<dyn FnMut(web_sys::Event)>,
    }

    struct KvChannelHandle {
        ch: web_sys::BroadcastChannel,
        _on_msg: Closure<dyn FnMut(web_sys::MessageEvent)>,
    }

    /// RAII cross-tab Web Lock guard (`navigator.locks.request`). Releases the lock on drop.
    pub struct WebLockGuard {
        release: Option<js_sys::Function>,
    }

    impl Drop for WebLockGuard {
        fn drop(&mut self) {
            if let Some(rel) = self.release.take() {
                let _ = rel.call0(&JsValue::NULL);
            }
        }
    }

    struct FetchTimeoutGuard {
        id: i32,
        _cb: Closure<dyn FnMut()>,
    }

    impl Drop for FetchTimeoutGuard {
        fn drop(&mut self) {
            if let Some(w) = web_sys::window() {
                w.clear_timeout_with_handle(self.id);
            }
        }
    }

    thread_local! {
        /// In-memory mirror of browser KV storage (hydrated authoritatively from IndexedDB on startup).
        static MEM_KV: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
        /// Keys written via `kv_set` during this session (protected from being overwritten by late startup hydration).
        static DIRTY_KEYS: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
        /// Single cached IndexedDB connection reused across reads/writes.
        static IDB_DB: RefCell<Option<web_sys::IdbDatabase>> = const { RefCell::new(None) };
        /// Last asynchronous IndexedDB write error, surfaced in `poll()`.
        static IDB_LAST_ERR: RefCell<Option<String>> = const { RefCell::new(None) };
        /// Cross-tab BroadcastChannel syncing KV updates between open browser tabs.
        static KV_CHANNEL: RefCell<Option<KvChannelHandle>> = const { RefCell::new(None) };
        /// Async startup session probe result, drained in `poll()`.
        static SESSION_PROBE: RefCell<Option<super::WebSessionProbe>> = const { RefCell::new(None) };
        /// Async `<input type="file">` picks, drained in `poll()`.
        static PICKED_QUEUE: RefCell<VecDeque<super::WebPicked>> = const { RefCell::new(VecDeque::new()) };
        /// Set when IndexedDB hydration or a cross-tab KV update arrives so `poll()` reloads offline ops/queue/tree.
        static IDB_HYDRATED: Cell<bool> = const { Cell::new(false) };
        /// Active presence `EventSource` handle (closed cleanly on page change or sign-out).
        static PRESENCE_ES: RefCell<Option<PresenceHandle>> = const { RefCell::new(None) };
    }

    /// Acquires an exclusive cross-tab browser Web Lock (`navigator.locks`) while inside a JSPI fiber.
    pub fn acquire_web_lock(name: &str) -> Option<WebLockGuard> {
        if !rune::task::can_wait() {
            return None;
        }
        let f = js_sys::Function::new_with_args(
            "name",
            r#"
            return new Promise((resolveAcquired) => {
              if (!navigator || !navigator.locks || typeof navigator.locks.request !== 'function') {
                resolveAcquired(null);
                return;
              }
              navigator.locks.request(name, () => new Promise((release) => {
                resolveAcquired(release);
              })).catch(() => resolveAcquired(null));
            });
            "#,
        );
        let p_val = f.call1(&JsValue::NULL, &JsValue::from_str(name)).ok()?;
        let p = js_sys::Promise::from(p_val);
        let rel_val = rune::task::wait(&p)?.ok()?;
        let release = rel_val.dyn_into::<js_sys::Function>().ok()?;
        Some(WebLockGuard { release: Some(release) })
    }

    /// The controller, and what it calls when another tab changes how the lock stands.
    type EditLock = (js_sys::Function, Closure<dyn FnMut()>);

    /// The page's edit lock among this browser's tabs, named as the classic client names it
    /// (`ui-src/lattice/36-editlock.js`). `poll` holds `name`, or waits for it, and says how it stands.
    /// `ask` asks the holder for it, `refuse` keeps it after being asked, `drop` lets go.
    const EDIT_LOCK_JS: &str = r#"
        const locks = navigator.locks;
        const ch = typeof BroadcastChannel === 'function' ? new BroadcastChannel('lat-edit') : null;
        let name = null, held = false, busy = false, give = 0, free = null, wait = null, asked = 0;
        const letGo = () => {
          if (wait) wait.abort();
          if (free) free();
          name = wait = free = null;
          held = busy = false;
          give = asked = 0;
        };
        const hold = (ac) => {
          held = true; busy = false; asked = 0;
          wake();
          return new Promise((res) => { if (wait === ac) free = res; else res(); });
        };
        const take = (n) => {
          letGo();
          name = n;
          const ac = wait = new AbortController(), key = 'lat-edit:' + n;
          locks.request(key, { ifAvailable: true }, (l) => {
            if (wait !== ac) return null;
            if (l) return hold(ac);
            // a document this tab is leaving still holds it for a moment
            const grace = setTimeout(() => { if (wait === ac && !held) { busy = true; wake(); } }, 2000);
            locks.request(key, { signal: ac.signal }, () => {
              clearTimeout(grace);
              return wait === ac ? hold(ac) : null;
            }).catch(() => clearTimeout(grace));
            return null;
          }).catch(() => {});
        };
        if (ch) ch.onmessage = (e) => {
          const m = e.data || {};
          if (!m.give || !held || m.give !== name) return;
          give = Date.now();
          wake();
          // a hidden tab draws nothing, so nothing polls: Rune runs one pass when it hears this
          if (document.hidden) document.dispatchEvent(new Event('visibilitychange'));
        };
        // a page kept for the back button keeps its locks: let go, and the next poll takes it again
        addEventListener('pagehide', letGo);
        return (cmd, n) => {
          if (!locks) return 'held';
          if (cmd === 'drop') { if (n === name) letGo(); return ''; }
          if (n !== name) take(n);
          if (cmd === 'refuse') give = 0;
          if (cmd === 'ask' && !held && ch) { ch.postMessage({ give: n }); asked = Date.now(); }
          // a save that lands long after the ask hands the page to nobody
          if (held) return Date.now() - give < 30000 ? 'give' : 'held';
          // a holder that cannot save keeps it and says nothing: offer the button again
          if (!busy || Date.now() - asked >= 10000) return busy ? 'busy' : 'wait';
          // asked again at each poll: a hidden holder saves on one ask and lets go on the next
          if (ch && cmd !== 'ask') ch.postMessage({ give: n });
          return 'asked';
        };
    "#;

    thread_local! {
        static EDIT_LOCK: RefCell<Option<EditLock>> = const { RefCell::new(None) };
        static EDIT_LOCK_CHANGED: Cell<bool> = const { Cell::new(false) };
    }

    /// Sets up the edit lock once. `waker` runs when another tab changes how it stands.
    pub fn edit_lock_ready(waker: rune::Waker) {
        EDIT_LOCK.with(|slot| {
            if slot.borrow().is_some() {
                return;
            }
            let wake = Closure::wrap(Box::new(move || {
                EDIT_LOCK_CHANGED.with(|c| c.set(true));
                waker();
            }) as Box<dyn FnMut()>);
            let made = js_sys::Function::new_with_args("wake", EDIT_LOCK_JS).call1(&JsValue::NULL, wake.as_ref());
            if let Some(f) = made.ok().and_then(|v| v.dyn_into::<js_sys::Function>().ok()) {
                *slot.borrow_mut() = Some((f, wake));
            }
        });
    }

    /// One command to the edit lock and how it stands after, or nothing in a browser without it.
    pub fn edit_lock(cmd: &str, name: &str) -> String {
        let f = EDIT_LOCK.with(|slot| slot.borrow().as_ref().map(|(f, _)| f.clone()));
        f.and_then(|f| f.call2(&JsValue::NULL, &JsValue::from_str(cmd), &JsValue::from_str(name)).ok()).and_then(|v| v.as_string()).unwrap_or_default()
    }

    /// Whether another tab changed how the edit lock stands since this was last asked.
    pub fn edit_lock_changed() -> bool {
        EDIT_LOCK_CHANGED.with(|c| c.replace(false))
    }

    // The web client's edge swipe (97-mobar.js): one finger that starts within EDGE px of a side
    // and travels EDGE px inward, more across than down. Until then it only listens, so a tap or a
    // scroll at the edge still reaches the app. From then on the finger is taken from the app, which
    // would else press the row it started on when it lifts. An open drawer is swiped back out from
    // anywhere. `swiped(way, edge)` says whether a swipe that way does anything, and if it started at
    // the edge it comes from.
    const EDGE_SWIPE_JS: &str = r#"
        const EDGE = 24, how = { capture: true };
        const down = new Set();
        let sw = null, taken = null;
        addEventListener('pointerdown', (e) => {
          if (e.pointerType !== 'touch') return;
          if (e.isPrimary) { down.clear(); taken = null; }
          down.add(e.pointerId);
          sw = null;
          if (down.size !== 1) return;
          const { clientX: x, clientY: y } = e;
          sw = { side: x <= EDGE ? 1 : x >= innerWidth - EDGE ? -1 : 0, x, y, id: e.pointerId };
        }, how);
        addEventListener('pointermove', (e) => {
          if (e.pointerId === taken) { e.stopImmediatePropagation(); return; }
          if (!sw || e.pointerId !== sw.id) return;
          const mx = e.clientX - sw.x, dx = Math.abs(mx), dy = Math.abs(e.clientY - sw.y);
          if (dy > EDGE && dy >= dx) { sw = null; return; }
          if (dx < EDGE || dx <= dy) return;
          const way = Math.sign(mx), edge = sw.side === way; sw = null;
          if (!swiped(way, edge)) return;
          e.stopImmediatePropagation();
          const { pointerId, clientX, clientY, screenX, screenY } = e;
          e.target.dispatchEvent(new PointerEvent('pointercancel', { pointerId, clientX, clientY, screenX, screenY, pointerType: 'touch', isPrimary: true, bubbles: true }));
          taken = pointerId;
        }, how);
        for (const n of ['pointerup', 'pointercancel']) addEventListener(n, (e) => {
          down.delete(e.pointerId);
          if (sw && e.pointerId === sw.id) sw = null;
          if (e.pointerId === taken) { taken = null; e.stopImmediatePropagation(); }
        }, how);
    "#;

    thread_local! {
        static EDGE_SWIPE_ON: Cell<bool> = const { Cell::new(false) };
        static EDGE_SWIPED: Cell<Option<bool>> = const { Cell::new(None) };
        static EDGE_SWIPE_SIDES: Cell<(Swipe, Swipe)> = const { Cell::new((Swipe::Off, Swipe::Off)) };
    }

    /// Where a swipe one way has to start to do something.
    #[derive(Clone, Copy)]
    pub enum Swipe {
        Off,
        Edge,
        Anywhere,
    }

    /// Starts listening for a swipe in from a side of the screen, once. `waker` runs when there is one.
    pub fn edge_swipe_ready(waker: rune::Waker) {
        if EDGE_SWIPE_ON.replace(true) {
            return;
        }
        let swiped = Closure::<dyn FnMut(f64, bool) -> bool>::new(move |way: f64, edge: bool| {
            let (right, left) = EDGE_SWIPE_SIDES.get();
            let does = match if way > 0.0 { right } else { left } {
                Swipe::Off => false,
                Swipe::Edge => edge,
                Swipe::Anywhere => true,
            };
            if does {
                EDGE_SWIPED.set(Some(way > 0.0));
                waker();
            }
            does
        });
        let _ = js_sys::Function::new_with_args("swiped", EDGE_SWIPE_JS).call1(&JsValue::NULL, swiped.as_ref());
        // the page listens for as long as it lives
        swiped.forget();
    }

    /// What a swipe to the right and one to the left may do now. Any other swipe is left to the app.
    pub fn edge_swipe_sides(rightward: Swipe, leftward: Swipe) {
        EDGE_SWIPE_SIDES.set((rightward, leftward));
    }

    /// The way swiped since this was last asked: true for rightward.
    pub fn edge_swiped() -> Option<bool> {
        EDGE_SWIPED.take()
    }

    fn broadcast_kv(key: &str, val: &str) {
        let msg = js_sys::Array::of2(&JsValue::from_str(key), &JsValue::from_str(val));
        KV_CHANNEL.with(|slot| {
            if let Some(h) = slot.borrow().as_ref() {
                let _ = h.ch.post_message(&msg);
            } else if let Ok(ch) = web_sys::BroadcastChannel::new(KV_CHANNEL_NAME) {
                let _ = ch.post_message(&msg);
                ch.close();
            }
        });
    }

    fn ensure_kv_channel(waker: rune::Waker) {
        KV_CHANNEL.with(|slot| {
            if slot.borrow().is_some() {
                return;
            }
            let Ok(ch) = web_sys::BroadcastChannel::new(KV_CHANNEL_NAME) else { return };
            let on_msg = Closure::wrap(Box::new(move |ev: web_sys::MessageEvent| {
                let data = ev.data();
                if js_sys::Array::is_array(&data) {
                    let arr = js_sys::Array::from(&data);
                    if let (Some(k), Some(v)) = (arr.get(0).as_string(), arr.get(1).as_string()) {
                        MEM_KV.with(|m| {
                            m.borrow_mut().insert(k.clone(), v);
                        });
                        DIRTY_KEYS.with(|d| {
                            d.borrow_mut().insert(k);
                        });
                        IDB_HYDRATED.with(|f| f.set(true));
                        waker();
                    }
                }
            }) as Box<dyn FnMut(web_sys::MessageEvent)>);
            ch.set_onmessage(Some(on_msg.as_ref().unchecked_ref()));
            *slot.borrow_mut() = Some(KvChannelHandle { ch, _on_msg: on_msg });
        });
    }

    /// Returns any asynchronous IndexedDB persistence error recorded since the last poll.
    pub fn take_idb_error() -> Option<String> {
        IDB_LAST_ERR.with(|e| e.borrow_mut().take())
    }

    /// The browser's `localStorage` for this origin, when available.
    pub fn storage() -> Option<web_sys::Storage> {
        web_sys::window()?.local_storage().ok().flatten()
    }

    /// Reads a value from the in-memory mirror or `localStorage`.
    pub fn kv_get(key: &str) -> Option<String> {
        if let Some(v) = MEM_KV.with(|m| m.borrow().get(key).cloned()) {
            return Some(v);
        }
        let v = storage().and_then(|st| st.get_item(key).ok().flatten())?;
        MEM_KV.with(|m| {
            m.borrow_mut().insert(key.to_owned(), v.clone());
        });
        Some(v)
    }

    fn idb_put_fiber(key: &str, val: &str) -> Result<(), String> {
        let helper = js_sys::Function::new_with_args(
            "dbName, storeName, key, val",
            r#"
            return new Promise((resolve, reject) => {
              if (!indexedDB) { resolve(); return; }
              const open = indexedDB.open(dbName, 1);
              open.onupgradeneeded = () => { try { open.result.createObjectStore(storeName); } catch {} };
              open.onerror = () => reject(String(open.error || 'IndexedDB open failed'));
              open.onsuccess = () => {
                const db = open.result;
                try {
                  const tx = db.transaction(storeName, 'readwrite');
                  tx.oncomplete = () => { db.close(); resolve(); };
                  tx.onerror = () => { const e = String(tx.error || 'IndexedDB write failed'); db.close(); reject(e); };
                  tx.onabort = () => { const e = String(tx.error || 'IndexedDB write aborted'); db.close(); reject(e); };
                  tx.objectStore(storeName).put(val, key);
                } catch (e) { db.close(); reject(String(e)); }
              };
            });
            "#,
        );
        let args = js_sys::Array::new();
        args.push(&JsValue::from_str(IDB_NAME));
        args.push(&JsValue::from_str(IDB_STORE));
        args.push(&JsValue::from_str(key));
        args.push(&JsValue::from_str(val));
        let p_val = helper.apply(&JsValue::NULL, &args).map_err(|_| "IndexedDB write could not start".to_owned())?;
        rune::task::wait(&js_sys::Promise::from(p_val))
            .ok_or_else(|| "IndexedDB write suspended outside fiber".to_owned())?
            .map_err(|e| e.as_string().unwrap_or_else(|| "IndexedDB write failed".to_owned()))?;
        Ok(())
    }

    /// Synchronously writes a value to the in-memory mirror, `localStorage` (removing any stale
    /// copy when over budget or quota-exceeded), and broadcasts it to other tabs. Contains zero
    /// suspension points so callers can perform atomic read-modify-write sequences.
    pub fn kv_set_sync(key: &str, val: &str) {
        MEM_KV.with(|m| {
            m.borrow_mut().insert(key.to_owned(), val.to_owned());
        });
        DIRTY_KEYS.with(|d| {
            d.borrow_mut().insert(key.to_owned());
        });
        if let Some(st) = storage() {
            if val.len() <= LOCAL_STORAGE_MAX {
                if st.set_item(key, val).is_err() {
                    // Quota exceeded: remove any stale copy so reload reads IndexedDB, never old localStorage.
                    let _ = st.remove_item(key);
                }
            } else {
                let _ = st.remove_item(key);
            }
        }
        broadcast_kv(key, val);
    }

    /// Persists `(key, val)` to IndexedDB (awaited with error reporting inside JSPI fibers,
    /// queued on the cached `IDBDatabase` connection outside fibers).
    pub fn kv_flush_idb(key: &str, val: &str) -> Result<(), String> {
        if rune::task::can_wait() {
            let mut cur = val.to_owned();
            for _ in 0..4 {
                idb_put_fiber(key, &cur)?;
                // If a main-thread write updated MEM_KV while this IDB transaction was opening/running,
                // flush the newer value so the older fiber write cannot land last in IndexedDB.
                match kv_get(key) {
                    Some(latest) if latest != cur => cur = latest,
                    _ => break,
                }
            }
        } else {
            idb_put_async(key.to_owned(), val.to_owned());
        }
        Ok(())
    }

    /// Writes a value to the in-memory mirror, `localStorage`, IndexedDB, and BroadcastChannel.
    pub fn kv_set(key: &str, val: &str) -> Result<(), String> {
        kv_set_sync(key, val);
        kv_flush_idb(key, val)
    }

    fn write_with_db(db: &web_sys::IdbDatabase, key: &str, val: &str) {
        let Ok(tx) = db.transaction_with_str_and_mode(IDB_STORE, web_sys::IdbTransactionMode::Readwrite) else {
            IDB_LAST_ERR.with(|e| *e.borrow_mut() = Some("IndexedDB transaction could not start".into()));
            return;
        };
        let on_err = Closure::once_into_js(move |_ev: web_sys::Event| {
            IDB_LAST_ERR.with(|e| *e.borrow_mut() = Some("failed to persist offline data to IndexedDB".into()));
        });
        tx.set_onerror(Some(on_err.unchecked_ref()));
        let on_abort = Closure::once_into_js(move |_ev: web_sys::Event| {
            IDB_LAST_ERR.with(|e| *e.borrow_mut() = Some("offline IndexedDB write was aborted".into()));
        });
        tx.set_onabort(Some(on_abort.unchecked_ref()));
        if let Ok(store) = tx.object_store(IDB_STORE) {
            let _ = store.put_with_key(&JsValue::from_str(val), &JsValue::from_str(key));
        }
    }

    /// Writes `(key, val)` to IndexedDB reusing the cached `IDBDatabase` connection when open.
    fn idb_put_async(key: String, val: String) {
        let cached = IDB_DB.with(|slot| slot.borrow().clone());
        if let Some(db) = cached {
            write_with_db(&db, &key, &val);
            return;
        }
        let Some(idb) = web_sys::window().and_then(|w| w.indexed_db().ok().flatten()) else { return };
        let Ok(open_req) = idb.open_with_u32(IDB_NAME, 1) else { return };
        let on_upgrade = Closure::once_into_js(move |ev: web_sys::Event| {
            if let Some(target) = ev.target()
                && let Ok(req) = target.dyn_into::<web_sys::IdbOpenDbRequest>()
                && let Ok(res) = req.result()
                && let Ok(db) = res.dyn_into::<web_sys::IdbDatabase>()
            {
                let _ = db.create_object_store(IDB_STORE);
            }
        });
        open_req.set_onupgradeneeded(Some(on_upgrade.unchecked_ref()));
        let on_open_err = Closure::once_into_js(move |_ev: web_sys::Event| {
            IDB_LAST_ERR.with(|e| *e.borrow_mut() = Some("could not open IndexedDB for offline storage".into()));
        });
        open_req.set_onerror(Some(on_open_err.unchecked_ref()));
        let on_ok = Closure::once_into_js(move |ev: web_sys::Event| {
            if let Some(target) = ev.target()
                && let Ok(req) = target.dyn_into::<web_sys::IdbOpenDbRequest>()
                && let Ok(res) = req.result()
                && let Ok(db) = res.dyn_into::<web_sys::IdbDatabase>()
            {
                write_with_db(&db, &key, &val);
                IDB_DB.with(|slot| *slot.borrow_mut() = Some(db));
            }
        });
        open_req.set_onsuccess(Some(on_ok.unchecked_ref()));
    }

    /// Hydrates `keys` authoritatively from IndexedDB into `MEM_KV` on startup (overwriting
    /// any stale `localStorage` copies for keys not modified in this session), installs the
    /// cross-tab `BroadcastChannel` listener, and wakes `poll()`.
    pub fn hydrate_idb(keys: Vec<String>, waker: rune::Waker) {
        ensure_kv_channel(waker.clone());
        let finish_all = |wake: &rune::Waker| {
            IDB_HYDRATED.with(|f| f.set(true));
            wake();
        };
        if keys.is_empty() {
            finish_all(&waker);
            return;
        }
        let Some(idb) = web_sys::window().and_then(|w| w.indexed_db().ok().flatten()) else {
            finish_all(&waker);
            return;
        };
        let Ok(open_req) = idb.open_with_u32(IDB_NAME, 1) else {
            finish_all(&waker);
            return;
        };
        let on_upgrade = Closure::once_into_js(move |ev: web_sys::Event| {
            if let Some(target) = ev.target()
                && let Ok(req) = target.dyn_into::<web_sys::IdbOpenDbRequest>()
                && let Ok(res) = req.result()
                && let Ok(db) = res.dyn_into::<web_sys::IdbDatabase>()
            {
                let _ = db.create_object_store(IDB_STORE);
            }
        });
        open_req.set_onupgradeneeded(Some(on_upgrade.unchecked_ref()));
        let waker_err = waker.clone();
        let on_open_err = Closure::once_into_js(move |_ev: web_sys::Event| {
            IDB_HYDRATED.with(|f| f.set(true));
            waker_err();
        });
        open_req.set_onerror(Some(on_open_err.unchecked_ref()));
        let on_ok = Closure::once_into_js(move |ev: web_sys::Event| {
            let done_now = || {
                IDB_HYDRATED.with(|f| f.set(true));
                waker();
            };
            let Some(target) = ev.target() else { done_now(); return };
            let Ok(req) = target.dyn_into::<web_sys::IdbOpenDbRequest>() else { done_now(); return };
            let Ok(res) = req.result() else { done_now(); return };
            let Ok(db) = res.dyn_into::<web_sys::IdbDatabase>() else { done_now(); return };
            IDB_DB.with(|slot| *slot.borrow_mut() = Some(db.clone()));
            let Ok(tx) = db.transaction_with_str_and_mode(IDB_STORE, web_sys::IdbTransactionMode::Readonly) else { done_now(); return };
            let Ok(store) = tx.object_store(IDB_STORE) else { done_now(); return };
            let remaining = Arc::new(std::sync::atomic::AtomicUsize::new(keys.len()));
            for key in keys {
                let Ok(get_req) = store.get(&JsValue::from_str(&key)) else {
                    if remaining.fetch_sub(1, Ordering::AcqRel) == 1 {
                        done_now();
                    }
                    continue;
                };
                let (k, rem, wake) = (key.clone(), remaining.clone(), waker.clone());
                let on_val = Closure::once_into_js(move |ev: web_sys::Event| {
                    if let Some(t) = ev.target()
                        && let Ok(r) = t.dyn_into::<web_sys::IdbRequest>()
                        && let Ok(v) = r.result()
                        && let Some(s) = v.as_string()
                    {
                        let dirty = DIRTY_KEYS.with(|d| d.borrow().contains(&k));
                        if !dirty {
                            // IndexedDB is authoritative over any stale localStorage copy.
                            MEM_KV.with(|m| {
                                m.borrow_mut().insert(k, s);
                            });
                        }
                    }
                    if rem.fetch_sub(1, Ordering::AcqRel) == 1 {
                        IDB_HYDRATED.with(|f| f.set(true));
                        wake();
                    }
                });
                let (rem_e, wake_e) = (remaining.clone(), waker.clone());
                let on_get_err = Closure::once_into_js(move |_ev: web_sys::Event| {
                    if rem_e.fetch_sub(1, Ordering::AcqRel) == 1 {
                        IDB_HYDRATED.with(|f| f.set(true));
                        wake_e();
                    }
                });
                get_req.set_onsuccess(Some(on_val.unchecked_ref()));
                get_req.set_onerror(Some(on_get_err.unchecked_ref()));
            }
        });
        open_req.set_onsuccess(Some(on_ok.unchecked_ref()));
    }

    /// Returns true once when IndexedDB startup hydration or a cross-tab KV update arrives.
    pub fn take_idb_hydrated() -> bool {
        IDB_HYDRATED.with(|f| f.replace(false))
    }

    fn build_request_with_signal(
        method: &str,
        url: &str,
        content_type: Option<&str>,
        accept: Option<&str>,
        body: Option<&str>,
        same_origin: bool,
        signal: Option<&web_sys::AbortSignal>,
    ) -> Result<web_sys::Request, String> {
        let js_err = |e: JsValue| e.as_string().unwrap_or_else(|| "the ship could not be reached".into());
        let init = web_sys::RequestInit::new();
        init.set_method(method);
        init.set_credentials(if same_origin { web_sys::RequestCredentials::SameOrigin } else { web_sys::RequestCredentials::Omit });
        init.set_redirect(web_sys::RequestRedirect::Follow);
        if let Some(sig) = signal {
            init.set_signal(Some(sig));
        }
        let hdrs = web_sys::Headers::new().map_err(js_err)?;
        for (name, value) in [("content-type", content_type), ("accept", accept)] {
            if let Some(v) = value {
                hdrs.set(name, v).map_err(js_err)?;
            }
        }
        init.set_headers(&hdrs);
        if let Some(b) = body {
            init.set_body(&JsValue::from_str(b));
        }
        web_sys::Request::new_with_str_and_init(url, &init).map_err(js_err)
    }

    fn build_request(method: &str, url: &str, content_type: Option<&str>, accept: Option<&str>, body: Option<&str>, same_origin: bool) -> Result<web_sys::Request, String> {
        build_request_with_signal(method, url, content_type, accept, body, same_origin, None)
    }

    fn abort_after(win: &web_sys::Window, ms: i32) -> Option<(web_sys::AbortController, FetchTimeoutGuard)> {
        let ctrl = web_sys::AbortController::new().ok()?;
        let ctrl_cl = ctrl.clone();
        let cb = Closure::wrap(Box::new(move || ctrl_cl.abort()) as Box<dyn FnMut()>);
        let id = win.set_timeout_with_callback_and_timeout_and_arguments_0(cb.as_ref().unchecked_ref(), ms).ok()?;
        Some((ctrl, FetchTimeoutGuard { id, _cb: cb }))
    }

    async fn fetch_text_future(method: &str, url: &str, content_type: Option<&str>, accept: Option<&str>, body: Option<&str>) -> Result<(u16, String, String, bool), String> {
        let win = web_sys::window().ok_or_else(|| "no browser window".to_owned())?;
        let req = build_request(method, url, content_type, accept, body, true)?;
        let resp_val = wasm_bindgen_futures::JsFuture::from(win.fetch_with_request(&req))
            .await
            .map_err(|_| "the ship could not be reached".to_owned())?;
        let resp: web_sys::Response = resp_val.dyn_into().map_err(|_| "invalid fetch response".to_owned())?;
        let status = resp.status();
        let final_url = resp.url();
        let redirected = resp.redirected();
        let text_promise = resp.text().map_err(|_| "failed to read response text".to_owned())?;
        let text_val = wasm_bindgen_futures::JsFuture::from(text_promise)
            .await
            .map_err(|_| "failed to decode response text".to_owned())?;
        Ok((status, text_val.as_string().unwrap_or_default(), final_url, redirected))
    }

    async fn fetch_bytes_future(url: &str, same_origin: bool) -> Result<Vec<u8>, String> {
        if !(url.starts_with("http://") || url.starts_with("https://") || url.starts_with('/')) {
            return Err("not a web address".into());
        }
        let win = web_sys::window().ok_or_else(|| "no browser window".to_owned())?;
        let req = build_request("GET", url, None, None, None, same_origin)?;
        let resp_val = wasm_bindgen_futures::JsFuture::from(win.fetch_with_request(&req))
            .await
            .map_err(|_| "could not fetch image".to_owned())?;
        let resp: web_sys::Response = resp_val.dyn_into().map_err(|_| "invalid fetch response".to_owned())?;
        let status = resp.status();
        let final_url = resp.url();
        let redirected = resp.redirected();
        if same_origin && super::is_login_redirect(url, &final_url, redirected, status, "") {
            return Err("401: session expired (redirected to /~/login)".into());
        }
        if !(200..300).contains(&status) {
            return Err(format!("{status}"));
        }
        let ab_promise = resp.array_buffer().map_err(|_| "failed to read binary response".to_owned())?;
        let ab = wasm_bindgen_futures::JsFuture::from(ab_promise)
            .await
            .map_err(|_| "failed to decode binary response".to_owned())?;
        let arr = js_sys::Uint8Array::new(&ab);
        if u64::from(arr.byte_length()) > super::IMAGE_MAX {
            return Err("image too large".into());
        }
        Ok(arr.to_vec())
    }

    /// Non-blocking async `fetch` executed on a Rune JSPI task fiber (suspending only the
    /// fiber while the browser UI thread keeps rendering at 60fps), bounded by an
    /// `AbortController` timeout so hung calls cannot starve the 4 JSPI fibers.
    pub(super) fn request_with_url(method: &str, url: &str, content_type: Option<&str>, accept: Option<&str>, body: Option<&str>) -> Result<(u16, String, String, bool), String> {
        if !rune::task::can_wait() {
            return Err("async fetch requires active task fiber".into());
        }
        let win = web_sys::window().ok_or_else(|| "no browser window".to_owned())?;
        let abort_guard = abort_after(&win, FETCH_TIMEOUT_MS);
        let sig = abort_guard.as_ref().map(|(c, _)| c.signal());
        let req = build_request_with_signal(method, url, content_type, accept, body, true, sig.as_ref())?;
        let fetch_p = win.fetch_with_request(&req);
        let resp_val = rune::task::wait(&fetch_p)
            .ok_or_else(|| "async fetch suspended outside fiber".to_owned())?
            .map_err(|_| "the ship could not be reached".to_owned())?;
        let resp: web_sys::Response = resp_val.dyn_into().map_err(|_| "invalid fetch response".to_owned())?;
        let status = resp.status();
        let final_url = resp.url();
        let redirected = resp.redirected();
        let text_p = resp.text().map_err(|_| "failed to read response text".to_owned())?;
        let text_val = rune::task::wait(&text_p)
            .ok_or_else(|| "async fetch suspended outside fiber".to_owned())?
            .map_err(|_| "failed to decode response text".to_owned())?;
        Ok((status, text_val.as_string().unwrap_or_default(), final_url, redirected))
    }

    /// Non-blocking async `fetch` on a Rune task fiber, rejecting expired `/~/login` redirects.
    pub fn request(method: &str, url: &str, content_type: Option<&str>, accept: Option<&str>, body: Option<&str>) -> Result<(u16, String), String> {
        let (code, text, final_url, redirected) = request_with_url(method, url, content_type, accept, body)?;
        if super::is_login_redirect(url, &final_url, redirected, code, &text) {
            return Err("401: session expired (redirected to /~/login)".into());
        }
        Ok((code, text))
    }

    /// Non-blocking async `fetch` returning raw bytes on a Rune task fiber, bounded by
    /// an `AbortController` timeout.
    pub fn fetch_bytes_fiber(url: &str, same_origin: bool) -> Result<Vec<u8>, String> {
        if !(url.starts_with("http://") || url.starts_with("https://") || url.starts_with('/')) {
            return Err("not a web address".into());
        }
        if !rune::task::can_wait() {
            return Err("async fetch requires active task fiber".into());
        }
        let win = web_sys::window().ok_or_else(|| "no browser window".to_owned())?;
        let abort_guard = abort_after(&win, FETCH_BYTES_TIMEOUT_MS);
        let sig = abort_guard.as_ref().map(|(c, _)| c.signal());
        let req = build_request_with_signal("GET", url, None, None, None, same_origin, sig.as_ref())?;
        let fetch_p = win.fetch_with_request(&req);
        let resp_val = rune::task::wait(&fetch_p)
            .ok_or_else(|| "async fetch suspended outside fiber".to_owned())?
            .map_err(|_| "could not fetch bytes".to_owned())?;
        let resp: web_sys::Response = resp_val.dyn_into().map_err(|_| "invalid fetch response".to_owned())?;
        let status = resp.status();
        let final_url = resp.url();
        let redirected = resp.redirected();
        if same_origin && super::is_login_redirect(url, &final_url, redirected, status, "") {
            return Err("401: session expired (redirected to /~/login)".into());
        }
        if !(200..300).contains(&status) {
            return Err(format!("{status}"));
        }
        let ab_p = resp.array_buffer().map_err(|_| "failed to read binary response".to_owned())?;
        let ab = rune::task::wait(&ab_p)
            .ok_or_else(|| "async fetch suspended outside fiber".to_owned())?
            .map_err(|_| "failed to decode binary response".to_owned())?;
        let arr = js_sys::Uint8Array::new(&ab);
        if u64::from(arr.byte_length()) > super::IMAGE_MAX {
            return Err("image too large".into());
        }
        Ok(arr.to_vec())
    }

    /// Launches a browser-native async `fetch` for image/tile bytes on the microtask queue
    /// and invokes `on_done` when resolved (used by `sync_pics` and `sync_tiles` so images
    /// and tiles fetch concurrently without occupying JSPI fibers).
    pub fn fetch_bytes_async(url: String, same_origin: bool, on_done: impl FnOnce(Result<Vec<u8>, String>) + 'static) {
        wasm_bindgen_futures::spawn_local(async move {
            let res = fetch_bytes_future(&url, same_origin).await;
            on_done(res);
        });
    }

    /// Instant, non-blocking initial session for `init()`: reads the page's own origin and
    /// any cached ship name from `localStorage`. Actual session validation and `/~/name`
    /// resolution run asynchronously via `start_session_probe` and drain in `poll()`.
    pub fn session() -> Option<super::Conn> {
        let loc = web_sys::window()?.location();
        let url = loc.origin().ok()?;
        let name = storage()
            .and_then(|st| st.get_item(SHIP_NAME_KEY).ok().flatten())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| "ship".into());
        Some(super::Conn { url, cookie: format!("urbauth-{name}=the-browsers") })
    }

    /// Starts an asynchronous startup probe (`GET /apps/lattice/streams` and `GET /~/name`)
    /// pushing the outcome into `SESSION_PROBE` and waking `poll()`.
    pub fn start_session_probe(origin: String, waker: rune::Waker) {
        wasm_bindgen_futures::spawn_local(async move {
            let streams_url = format!("{origin}/apps/lattice/streams");
            let authed = match fetch_text_future("GET", &streams_url, None, None, None).await {
                Ok((code, body, final_url, redirected)) => {
                    code == 200
                        && !super::is_login_redirect(&streams_url, &final_url, redirected, code, &body)
                        && body.trim_start().starts_with('{')
                }
                Err(_) => true, // Network unreachable: stay in offline mode using cached tree.
            };
            let ship = if authed {
                let name_url = format!("{origin}/~/name");
                fetch_text_future("GET", &name_url, None, None, None)
                    .await
                    .ok()
                    .filter(|(code, body, final_url, redirected)| {
                        (200..300).contains(code) && !super::is_login_redirect(&name_url, final_url, *redirected, *code, body)
                    })
                    .and_then(|(_, body, _, _)| super::ship_name(&body))
            } else {
                None
            };
            if let Some(ref name) = ship
                && let Some(st) = storage()
            {
                let _ = st.set_item(SHIP_NAME_KEY, name);
            }
            SESSION_PROBE.with(|slot| {
                *slot.borrow_mut() = Some(super::WebSessionProbe { origin, authed, ship });
            });
            waker();
        });
    }

    /// Takes the startup session probe result once it arrives.
    pub fn take_session_probe() -> Option<super::WebSessionProbe> {
        SESSION_PROBE.with(|slot| slot.borrow_mut().take())
    }

    /// Navigates the browser to the ship's `/~/login?redirect=...` page.
    pub fn redirect_to_login(origin: &str) {
        if let Some(loc) = web_sys::window().map(|w| w.location()) {
            let back = loc.pathname().unwrap_or_default();
            let _ = loc.set_href(&format!("{origin}/~/login?redirect={}", super::enc(&back)));
        }
    }

    /// The text of an answer the ship did not refuse, or its refusal as the native client words one.
    pub fn text(r: Result<(u16, String), String>) -> Result<String, String> {
        match r? {
            (0, _) => Err("the ship could not be reached".into()),
            (code, text) if code >= 400 => Err(format!("{code}: {text}")),
            (_, text) => Ok(text),
        }
    }

    /// Triggers a browser file download via `Blob` + `<a download>`.
    pub fn download_bytes(filename: &str, mime: &str, bytes: &[u8]) -> Result<(), String> {
        let win = web_sys::window().ok_or_else(|| "no browser window".to_owned())?;
        let doc = win.document().ok_or_else(|| "no document".to_owned())?;
        let arr = js_sys::Uint8Array::from(bytes);
        let parts = js_sys::Array::of1(&arr.into());
        let bag = web_sys::BlobPropertyBag::new();
        bag.set_type(mime);
        let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &bag)
            .map_err(|_| "could not create download blob".to_owned())?;
        let url = web_sys::Url::create_object_url_with_blob(&blob)
            .map_err(|_| "could not create object URL".to_owned())?;
        let el = doc.create_element("a").map_err(|_| "could not create link element".to_owned())?;
        let a: web_sys::HtmlAnchorElement = el.dyn_into().map_err(|_| "not an anchor element".to_owned())?;
        a.set_href(&url);
        a.set_download(filename);
        if let Some(body) = doc.body() {
            let _ = body.append_child(&a);
            a.click();
            let _ = body.remove_child(&a);
        } else {
            a.click();
        }
        let revoke_url = url.clone();
        let cb = Closure::once_into_js(move || {
            let _ = web_sys::Url::revoke_object_url(&revoke_url);
        });
        let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(cb.unchecked_ref(), 60_000);
        Ok(())
    }

    /// Opens a browser `<input type="file">` picker (or `webkitdirectory` folder picker when
    /// `folder` is true) and delivers picked `(relative_or_file_name, Vec<u8>)` items
    /// asynchronously into `PICKED_QUEUE`, waking `poll()`.
    pub fn pick_files(kind: super::WebPickKind, accept: &str, multiple: bool, folder: bool, waker: rune::Waker) -> Result<(), String> {
        let win = web_sys::window().ok_or_else(|| "no browser window".to_owned())?;
        let doc = win.document().ok_or_else(|| "no document".to_owned())?;
        let el = doc.create_element("input").map_err(|_| "could not create file input".to_owned())?;
        let input: web_sys::HtmlInputElement = el.dyn_into().map_err(|_| "not an input element".to_owned())?;
        input.set_type("file");
        if !accept.is_empty() && !folder {
            input.set_accept(accept);
        }
        input.set_multiple(multiple || folder);
        if folder {
            let _ = input.set_attribute("webkitdirectory", "");
            let _ = input.set_attribute("directory", "");
        }
        let _ = input.style().set_property("display", "none");
        let input_clone = input.clone();
        let on_change = Closure::once_into_js(move || {
            let Some(list) = input_clone.files() else {
                input_clone.remove();
                return;
            };
            let mut files = Vec::new();
            for i in 0..list.length() {
                if let Some(f) = list.get(i) {
                    files.push(f);
                }
            }
            input_clone.remove();
            if files.is_empty() {
                return;
            }
            wasm_bindgen_futures::spawn_local(async move {
                let mut out = Vec::with_capacity(files.len());
                let mut held = Vec::new();
                let mut total_bytes: u64 = 0;
                for f in files {
                    let sz = f.size().max(0.0) as u64;
                    let rel = js_sys::Reflect::get(&f, &JsValue::from_str("webkitRelativePath"))
                        .ok()
                        .and_then(|v| v.as_string())
                        .filter(|s| !s.is_empty());
                    let name = rel.unwrap_or_else(|| f.name());
                    if kind == super::WebPickKind::Upload && crate::upload::file_kind(&name).is_none() {
                        held.push((name, sz, hold(f)));
                        continue;
                    }
                    if total_bytes.saturating_add(sz) > PICK_MAX_BYTES {
                        continue;
                    }
                    if let Ok(ab) = wasm_bindgen_futures::JsFuture::from(f.array_buffer()).await {
                        let bytes = js_sys::Uint8Array::new(&ab).to_vec();
                        total_bytes = total_bytes.saturating_add(bytes.len() as u64);
                        out.push((name, bytes));
                    }
                }
                if !out.is_empty() || !held.is_empty() {
                    PICKED_QUEUE.with(|q| q.borrow_mut().push_back(super::WebPicked { kind, files: out, held }));
                    waker();
                }
            });
        });
        input.set_onchange(Some(on_change.unchecked_ref()));
        let input_cancel = input.clone();
        let on_cancel = Closure::once_into_js(move |_ev: web_sys::Event| {
            input_cancel.remove();
        });
        let _ = input.add_event_listener_with_callback("cancel", on_cancel.unchecked_ref());
        if let Some(body) = doc.body() {
            let _ = body.append_child(&input);
        }
        input.click();
        Ok(())
    }

    thread_local! {
        /// Files picked and not read, by number, until `put_file` takes them.
        // ponytail: one left out of an upload stays here until the tab closes. It is a handle, not the bytes
        static HELD: RefCell<(usize, HashMap<usize, web_sys::File>)> = RefCell::default();
    }

    fn hold(f: web_sys::File) -> usize {
        HELD.with(|h| {
            let mut h = h.borrow_mut();
            h.0 += 1;
            let id = h.0;
            h.1.insert(id, f);
            id
        })
    }

    /// PUTs a held file to another site with no cookies, straight from the
    /// disk, and gives the status and the answer. `url` holds a signature,
    /// so no error repeats it. A redirect is not followed.
    pub fn put_file(url: &str, headers: &[(&str, &str)], id: usize, timeout_secs: u64) -> Result<(u16, String), String> {
        if !rune::task::can_wait() {
            return Err("async fetch requires active task fiber".into());
        }
        let file = HELD.with(|h| h.borrow_mut().1.remove(&id)).ok_or("the picked file is gone")?;
        let win = web_sys::window().ok_or("no browser window")?;
        let abort_guard = abort_after(&win, i32::try_from(timeout_secs * 1000).unwrap_or(i32::MAX));
        let bad = |_: JsValue| "the S3 bucket's address is not one a browser can use".to_owned();
        let init = web_sys::RequestInit::new();
        init.set_method("PUT");
        init.set_credentials(web_sys::RequestCredentials::Omit);
        init.set_redirect(web_sys::RequestRedirect::Error);
        init.set_signal(abort_guard.as_ref().map(|(c, _)| c.signal()).as_ref());
        let hdrs = web_sys::Headers::new().map_err(bad)?;
        for (k, v) in headers {
            hdrs.set(k, v).map_err(bad)?;
        }
        init.set_headers(&hdrs);
        init.set_body(&file);
        let req = web_sys::Request::new_with_str_and_init(url, &init).map_err(bad)?;
        let resp = rune::task::wait(&win.fetch_with_request(&req)).ok_or("async fetch suspended outside fiber")?.map_err(|_| {
            if abort_guard.as_ref().is_some_and(|(c, _)| c.signal().aborted()) {
                "the S3 upload took too long"
            } else {
                "the S3 bucket could not be reached, or its CORS rules do not allow this site"
            }
        })?;
        let resp: web_sys::Response = resp.dyn_into().map_err(|_| "invalid fetch response")?;
        let said = resp.text().ok().and_then(|p| rune::task::wait(&p)).and_then(Result::ok).and_then(|t| t.as_string()).unwrap_or_default();
        Ok((resp.status(), said))
    }

    /// Drains any files picked via `pick_files` since the last `poll()`.
    pub fn drain_picked() -> Vec<super::WebPicked> {
        PICKED_QUEUE.with(|q| q.borrow_mut().drain(..).collect())
    }

    /// Opens a hidden print iframe populated with clean rendered HTML and invokes `print()`
    /// (falling back to `window.print()` if iframe printing is blocked).
    pub fn print_html(title: &str, html_doc: &str) -> Result<(), String> {
        let win = web_sys::window().ok_or_else(|| "no browser window".to_owned())?;
        let doc = win.document().ok_or_else(|| "no document".to_owned())?;
        let Some(body) = doc.body() else {
            let _ = win.print();
            return Ok(());
        };
        let el = doc.create_element("iframe").map_err(|_| "could not create print frame".to_owned())?;
        let iframe: web_sys::HtmlIFrameElement = el.dyn_into().map_err(|_| "not an iframe".to_owned())?;
        // Sandbox print iframe WITHOUT `allow-scripts` so untrusted/remote HTML can never
        // execute script in the app's origin (layered with pdf::seal_or_document's CSP).
        let _ = iframe.set_attribute("sandbox", "allow-same-origin allow-modals");
        iframe.set_title(title);
        let style = iframe.style();
        let _ = style.set_property("position", "fixed");
        let _ = style.set_property("right", "0");
        let _ = style.set_property("bottom", "0");
        let _ = style.set_property("width", "0");
        let _ = style.set_property("height", "0");
        let _ = style.set_property("border", "0");
        let iframe_for_load = iframe.clone();
        let on_load = Closure::once_into_js(move || {
            if let Some(cw) = iframe_for_load.content_window() {
                let _ = cw.focus();
                let _ = cw.print();
            } else if let Some(w) = web_sys::window() {
                let _ = w.print();
            }
            let cleanup_frame = iframe_for_load.clone();
            if let Some(w) = web_sys::window() {
                let rm = Closure::once_into_js(move || cleanup_frame.remove());
                let _ = w.set_timeout_with_callback_and_timeout_and_arguments_0(rm.unchecked_ref(), 60_000);
            }
        });
        iframe.set_onload(Some(on_load.unchecked_ref()));
        iframe.set_srcdoc(html_doc);
        let _ = body.append_child(&iframe);
        Ok(())
    }

    /// Registers a ship-served custom Talon font face via the browser CSS `FontFace` API
    /// (`document.fonts.add(...)`) in addition to Rune's canvas font loader (`rune::web::font_url_now`).
    pub fn load_font_face(family: &str, url: &str) {
        let Ok(ctor) = js_sys::Reflect::get(&js_sys::global(), &JsValue::from_str("FontFace")) else { return };
        let Ok(func) = ctor.dyn_into::<js_sys::Function>() else { return };
        let src = format!("url(\"{}\")", url.replace('"', "%22"));
        let args = js_sys::Array::of2(&JsValue::from_str(family), &JsValue::from_str(&src));
        let Ok(face) = js_sys::Reflect::construct(&func, &args) else { return };
        if let Some(doc) = web_sys::window().and_then(|w| w.document())
            && let Ok(fonts) = js_sys::Reflect::get(&doc, &JsValue::from_str("fonts"))
            && let Ok(add_fn) = js_sys::Reflect::get(&fonts, &JsValue::from_str("add")).and_then(|f| f.dyn_into::<js_sys::Function>())
        {
            let _ = add_fn.call1(&fonts, &face);
        }
        if let Ok(load_fn) = js_sys::Reflect::get(&face, &JsValue::from_str("load")).and_then(|f| f.dyn_into::<js_sys::Function>()) {
            let _ = load_fn.call0(&face);
        }
    }

    async fn sleep_ms(ms: u32) {
        let p = js_sys::Promise::new(&mut |resolve, _| {
            if let Some(w) = web_sys::window() {
                let _ = w.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms as i32);
            } else {
                let _ = resolve.call0(&JsValue::NULL);
            }
        });
        let _ = wasm_bindgen_futures::JsFuture::from(p).await;
    }

    /// [`super::Conn::ai_ask`] in the browser.
    pub fn start_ai_stream(origin: String, payload: String, stop: Arc<AtomicBool>, say: impl Fn(super::AiHeard) + 'static) {
        use super::AiHeard;
        wasm_bindgen_futures::spawn_local(async move {
            let (Some(win), Ok(ctrl)) = (web_sys::window(), web_sys::AbortController::new()) else { return say(AiHeard::Away) };
            // the request is let go as soon as the answer is not wanted, so the ship stops too
            let (watch_stop, watch_ctrl) = (stop.clone(), ctrl.clone());
            let watch = Closure::wrap(Box::new(move || {
                if watch_stop.load(Ordering::Relaxed) {
                    watch_ctrl.abort();
                }
            }) as Box<dyn FnMut()>);
            let id = win.set_interval_with_callback_and_timeout_and_arguments_0(watch.as_ref().unchecked_ref(), 250).ok();
            let sig = ctrl.signal();
            let ask = async |what: &str| -> Result<(String, web_sys::Response), ()> {
                let url = format!("{origin}/apps/grubbery/helper/{what}");
                let req = build_request_with_signal("POST", &url, Some("application/json"), Some(super::AI_ACCEPT), Some(&payload), true, Some(&sig)).map_err(|_| ())?;
                let r = wasm_bindgen_futures::JsFuture::from(win.fetch_with_request(&req)).await.map_err(|_| ())?;
                Ok((url, r.dyn_into().map_err(|_| ())?))
            };
            let end = async {
                let mut got = ask("stream").await.map_err(|_| AiHeard::Away)?;
                if got.1.status() == 404 && !stop.load(Ordering::Relaxed) {
                    got = ask("ask").await.map_err(|_| AiHeard::Away)?;
                }
                let (url, r) = got;
                let code = r.status();
                let kind = r.headers().get("content-type").ok().flatten().unwrap_or_default();
                if code != 200 || !kind.starts_with("text/event-stream") {
                    let text = wasm_bindgen_futures::JsFuture::from(r.text().map_err(|_| AiHeard::Broke)?).await.map_err(|_| AiHeard::Broke)?.as_string().unwrap_or_default();
                    // signed out, the ship sends the browser to its sign-in page
                    let out = super::is_login_redirect(&url, &r.url(), r.redirected(), code, &text);
                    return Ok(if out { AiHeard::Answer(401, String::new()) } else { AiHeard::Answer(code, text) });
                }
                let reader: web_sys::ReadableStreamDefaultReader = r.body().ok_or(AiHeard::Broke)?.get_reader().dyn_into().map_err(|_| AiHeard::Broke)?;
                let mut buf: Vec<u8> = Vec::new();
                loop {
                    let chunk = wasm_bindgen_futures::JsFuture::from(reader.read()).await.map_err(|_| AiHeard::Broke)?;
                    if stop.load(Ordering::Relaxed) {
                        ctrl.abort();
                        return Ok(AiHeard::End);
                    }
                    let done = js_sys::Reflect::get(&chunk, &JsValue::from_str("done")).ok().and_then(|v| v.as_bool()).unwrap_or(true);
                    match js_sys::Reflect::get(&chunk, &JsValue::from_str("value")) {
                        Ok(v) if !done => super::push_sse_bytes(&mut buf, &js_sys::Uint8Array::new(&v).to_vec()),
                        // a last event with no blank line after it counts
                        _ => super::push_sse_bytes(&mut buf, b"\n\n"),
                    }
                    for (name, data) in super::sse_events_bytes(&mut buf) {
                        say(AiHeard::Event(name, data));
                    }
                    if done {
                        return Ok(AiHeard::End);
                    }
                    if buf.len() > super::SSE_MOST {
                        ctrl.abort();
                        return Err(AiHeard::Broke);
                    }
                }
            }
            .await;
            if let Some(id) = id {
                win.clear_interval_with_handle(id);
            }
            drop(watch);
            say(end.unwrap_or_else(|e| e));
        });
    }

    /// Connects to the ship's live change beacon stream asynchronously on `wasm32`, parsing
    /// dynamic `old /...` and `upd /...` SSE frames from `/grubbery/api/keep{base}/beacon/rev`
    /// (with `/apps/lattice/beacon` fallback), pushing `Beacon` events into `heard` and waking
    /// `poll()`. Reconnects automatically with backoff until `stop` is set or the session lapses.
    pub fn start_beacon_stream(origin: String, stop: Arc<AtomicBool>, heard: Arc<Mutex<Vec<super::Beacon>>>, waker: rune::Waker) {
        wasm_bindgen_futures::spawn_local(async move {
            let (mut fail, mut base) = (0u32, None::<String>);
            while !stop.load(Ordering::Relaxed) {
                let began_ms = super::now_millis();
                if base.is_none() {
                    let streams_url = format!("{origin}/apps/lattice/streams");
                    if let Ok((200, body, final_url, redirected)) = fetch_text_future("GET", &streams_url, None, None, None).await {
                        if super::is_login_redirect(&streams_url, &final_url, redirected, 200, &body) {
                            if let Ok(mut h) = heard.lock() {
                                h.push(super::Beacon::Down);
                            }
                            waker();
                            return;
                        }
                        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&body) {
                            base = v["base"].as_str().filter(|b| !b.is_empty()).map(str::to_owned);
                        }
                    }
                }
                let stream_url = match &base {
                    Some(b) => format!("{origin}/grubbery/api/keep{b}/beacon/rev"),
                    None => format!("{origin}/apps/lattice/beacon"),
                };
                let (mut registered, mut bumped, mut lapsed) = (false, false, false);
                let ok_stream = async {
                    let win = web_sys::window().ok_or(())?;
                    let ctrl = web_sys::AbortController::new().ok();
                    let sig = ctrl.as_ref().map(|c| c.signal());
                    // Abort the in-flight fetch/stream promptly as soon as `stop` flips so
                    // dead SSE connections do not exhaust the browser's per-origin HTTP/1.1 pool.
                    let watch_stop = stop.clone();
                    let watch_ctrl = ctrl.clone();
                    let watch_cb = Closure::wrap(Box::new(move || {
                        if watch_stop.load(Ordering::Relaxed)
                            && let Some(c) = &watch_ctrl
                        {
                            c.abort();
                        }
                    }) as Box<dyn FnMut()>);
                    let watch_id = win
                        .set_interval_with_callback_and_timeout_and_arguments_0(watch_cb.as_ref().unchecked_ref(), 250)
                        .ok();
                    struct IntervalGuard(Option<i32>, #[allow(dead_code)] Closure<dyn FnMut()>);
                    impl Drop for IntervalGuard {
                        fn drop(&mut self) {
                            if let (Some(id), Some(w)) = (self.0, web_sys::window()) {
                                w.clear_interval_with_handle(id);
                            }
                        }
                    }
                    let _watch_guard = IntervalGuard(watch_id, watch_cb);
                    let req = build_request_with_signal("GET", &stream_url, None, Some("text/event-stream"), None, true, sig.as_ref()).map_err(|_| ())?;
                    let resp_val = wasm_bindgen_futures::JsFuture::from(win.fetch_with_request(&req)).await.map_err(|_| ())?;
                    let resp: web_sys::Response = resp_val.dyn_into().map_err(|_| ())?;
                    let status = resp.status();
                    if status == 401 || status == 403 || super::is_login_redirect(&stream_url, &resp.url(), resp.redirected(), status, "") {
                        lapsed = true;
                        return Err(());
                    }
                    if status != 200 {
                        return Err(());
                    }
                    let body = resp.body().ok_or(())?;
                    let reader: web_sys::ReadableStreamDefaultReader = body.get_reader().dyn_into().map_err(|_| ())?;
                    let mut buf: Vec<u8> = Vec::new();
                    while !stop.load(Ordering::Relaxed) {
                        let chunk = wasm_bindgen_futures::JsFuture::from(reader.read()).await.map_err(|_| ())?;
                        if stop.load(Ordering::Relaxed) {
                            break;
                        }
                        let done = js_sys::Reflect::get(&chunk, &JsValue::from_str("done"))
                            .ok()
                            .and_then(|v| v.as_bool())
                            .unwrap_or(true);
                        if done {
                            break;
                        }
                        if let Ok(val) = js_sys::Reflect::get(&chunk, &JsValue::from_str("value"))
                            && !val.is_undefined()
                            && !val.is_null()
                        {
                            let bytes = js_sys::Uint8Array::new(&val).to_vec();
                            super::push_sse_bytes(&mut buf, &bytes);
                            let events = super::sse_events_bytes(&mut buf);
                            if buf.len() > super::SSE_MOST {
                                break;
                            }
                            for (name, data) in events {
                                if stop.load(Ordering::Relaxed) {
                                    break;
                                }
                                if let Some(ev) = super::beacon_of(&name, &data) {
                                    match &ev {
                                        super::Beacon::Rev { old: true, .. } => registered = true,
                                        super::Beacon::Rev { old: false, .. } => bumped = true,
                                        _ => {}
                                    }
                                    if let Ok(mut h) = heard.lock() {
                                        h.push(ev);
                                    }
                                    waker();
                                }
                            }
                        }
                    }
                    if stop.load(Ordering::Relaxed) {
                        if let Some(c) = &ctrl {
                            c.abort();
                        }
                        let _ = reader.cancel();
                    }
                    Ok(())
                }
                .await;
                if ok_stream.is_err() && !registered && !stop.load(Ordering::Relaxed) {
                    base = None;
                    if let Ok(mut h) = heard.lock() {
                        h.push(super::Beacon::Down);
                    }
                    waker();
                }
                if lapsed || stop.load(Ordering::Relaxed) {
                    return;
                }
                let elapsed_ms = u128::from(super::now_millis().saturating_sub(began_ms));
                fail = super::beacon_fail(fail, registered, elapsed_ms, bumped);
                let jitter = f64::from(super::since_epoch().map_or(0, |d| d.subsec_nanos())) / 1e9;
                let wait_ms = super::beacon_wait(fail, jitter).min(60_000) as u32;
                sleep_ms(wait_ms.max(250)).await;
            }
        });
    }

    /// Closes any active browser `EventSource` presence stream cleanly and drops its closures.
    pub fn stop_presence_stream() {
        PRESENCE_ES.with(|slot| {
            if let Some(handle) = slot.borrow_mut().take() {
                handle.es.set_onopen(None);
                handle.es.set_onerror(None);
                let _ = handle.es.remove_event_listener_with_callback("here", handle._on_here.as_ref().unchecked_ref());
                handle.es.close();
            }
        });
    }

    /// Connects a browser `EventSource` to `/apps/lattice/presence-stream` for live page
    /// presence, invoking `on_table` on each `"here"` event and `on_down` on disconnect.
    pub fn start_presence_stream(
        origin: &str,
        page: &str,
        client: &str,
        stop: Arc<AtomicBool>,
        on_table: impl Fn(crate::here::Table) + 'static,
        on_down: impl Fn(bool) + 'static,
    ) {
        stop_presence_stream();
        let url = format!("{origin}/apps/lattice/presence-stream?page={}&client={}", super::enc(page), super::enc(client));
        let init = web_sys::EventSourceInit::new();
        init.set_with_credentials(true);
        let Ok(es) = web_sys::EventSource::new_with_event_source_init_dict(&url, &init) else {
            on_down(true);
            return;
        };
        let fails = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let fails_open = fails.clone();
        let on_open = Closure::<dyn FnMut(web_sys::Event)>::new(move |_ev: web_sys::Event| {
            fails_open.store(0, Ordering::Release);
        });
        es.set_onopen(Some(on_open.as_ref().unchecked_ref()));

        let stop_msg = stop.clone();
        let fails_here = fails.clone();
        let on_here = Closure::<dyn FnMut(web_sys::MessageEvent)>::new(move |ev: web_sys::MessageEvent| {
            if stop_msg.load(Ordering::Relaxed) {
                stop_presence_stream();
                return;
            }
            fails_here.store(0, Ordering::Release);
            if let Some(data) = ev.data().as_string()
                && let Some(t) = crate::here::table(&data)
            {
                on_table(t);
            }
        });
        let _ = es.add_event_listener_with_callback("here", on_here.as_ref().unchecked_ref());

        let stop_err = stop;
        let on_err = Closure::<dyn FnMut(web_sys::Event)>::new(move |_ev: web_sys::Event| {
            if stop_err.load(Ordering::Relaxed) {
                stop_presence_stream();
                return;
            }
            let n = fails.fetch_add(1, Ordering::AcqRel) + 1;
            let off = n >= 5;
            if off {
                stop_presence_stream();
            }
            on_down(off);
        });
        es.set_onerror(Some(on_err.as_ref().unchecked_ref()));

        PRESENCE_ES.with(|slot| {
            *slot.borrow_mut() = Some(PresenceHandle {
                es,
                _on_open: on_open,
                _on_here: on_here,
                _on_err: on_err,
            });
        });
    }
}

/// Random hex bytes for unpredictable temporary file and folder names,
/// drawn from each platform's OS CSPRNG (ring SystemRandom on Unix,
/// BCryptGenRandom on Windows, Web Crypto getRandomValues on wasm32).
pub(crate) fn random_hex(n: usize) -> Result<String, String> {
    let mut buf = vec![0u8; n];
    fill_csprng(&mut buf)?;
    Ok(buf.iter().map(|b| format!("{b:02x}")).collect())
}

fn fill_csprng(buf: &mut [u8]) -> Result<(), String> {
    if buf.is_empty() {
        return Ok(());
    }
    #[cfg(unix)]
    {
        use ring::rand::{SecureRandom, SystemRandom};
        SystemRandom::new().fill(buf).map_err(|_| "could not draw random bytes".to_owned())
    }
    #[cfg(windows)]
    {
        #[link(name = "bcrypt")]
        unsafe extern "system" {
            fn BCryptGenRandom(h_algorithm: *mut core::ffi::c_void, pb_buffer: *mut u8, cb_buffer: u32, dw_flags: u32) -> i32;
        }
        const BCRYPT_USE_SYSTEM_PREFERRED_RNG: u32 = 0x0000_0002;
        let len = u32::try_from(buf.len()).map_err(|_| "random request too large".to_owned())?;
        // SAFETY: `buf` is valid for `len` writable bytes; null algorithm handle with
        // BCRYPT_USE_SYSTEM_PREFERRED_RNG requests the Windows OS CSPRNG.
        let status = unsafe { BCryptGenRandom(core::ptr::null_mut(), buf.as_mut_ptr(), len, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
        if status < 0 {
            return Err(format!("could not draw random bytes (NTSTATUS 0x{:08x})", status as u32));
        }
        Ok(())
    }
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsCast;
        let global = js_sys::global();
        let crypto = js_sys::Reflect::get(&global, &wasm_bindgen::JsValue::from_str("crypto"))
            .map_err(|_| "Web Crypto API unavailable".to_owned())?;
        let get_rv = js_sys::Reflect::get(&crypto, &wasm_bindgen::JsValue::from_str("getRandomValues"))
            .map_err(|_| "crypto.getRandomValues unavailable".to_owned())?
            .dyn_into::<js_sys::Function>()
            .map_err(|_| "crypto.getRandomValues is not a function".to_owned())?;
        // Web Crypto caps a single getRandomValues call at 65536 bytes.
        for chunk in buf.chunks_mut(65536) {
            let arr = js_sys::Uint8Array::new_with_length(chunk.len() as u32);
            get_rv
                .call1(&crypto, &arr)
                .map_err(|_| "crypto.getRandomValues failed".to_owned())?;
            arr.copy_to(chunk);
        }
        Ok(())
    }
    #[cfg(not(any(unix, windows, target_arch = "wasm32")))]
    {
        let _ = buf;
        Err("no CSPRNG available on this target".to_owned())
    }
}

/// Creates a private temporary directory non-recursively with an unpredictable name (0700 on Unix).
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub(crate) fn make_temp_dir(prefix: &str) -> Result<std::path::PathBuf, String> {
    let base = std::env::temp_dir();
    for _ in 0..16 {
        let suffix = random_hex(12)?;
        let dir = base.join(format!("{prefix}-{}-{suffix}", std::process::id()));
        #[cfg_attr(not(unix), allow(unused_mut))]
        let mut b = std::fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            b.mode(0o700);
        }
        match b.create(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("could not create a temporary folder".into())
}

/// `sha256` as hex.
pub fn sha256_hex(data: &[u8]) -> String {
    sha256(data).iter().map(|b| format!("{b:02x}")).collect()
}

/// Pure-Rust FIPS 180-4 SHA-256 digest (used on all platforms including Windows and wasm32).
pub fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = Vec::with_capacity((data.len() + 9).div_ceil(64) * 64);
    msg.extend_from_slice(data);
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[i * 4], chunk[i * 4 + 1], chunk[i * 4 + 2], chunk[i * 4 + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, delta) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(delta);
        }
    }
    let mut out = [0u8; 32];
    for (four, v) in out.as_chunks_mut::<4>().0.iter_mut().zip(h) {
        *four = v.to_be_bytes();
    }
    out
}

/// Writes a file only its owner reads, whole or not at all: beside it first, then moved into place.
pub fn write_private(p: &std::path::Path, body: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let parent = p.parent().ok_or("no parent")?;
    if !parent.as_os_str().is_empty() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let base = p.file_name().and_then(|n| n.to_str()).unwrap_or("tmp");
    for _ in 0..16 {
        let suffix = random_hex(12)?;
        let tmp = parent.join(format!(".{base}.{}.{suffix}.part", std::process::id()));
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let wrote = {
            let mut f = match opts.open(&tmp) {
                Ok(f) => f,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e.to_string()),
            };
            f.write_all(body).and_then(|()| f.sync_all()).map_err(|e| e.to_string())
        };
        let done = wrote.and_then(|()| std::fs::rename(&tmp, p).map_err(|e| e.to_string()));
        if done.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        return done;
    }
    Err("could not create a temporary file".into())
}

/// The most of one answer that is read: a whole store comes as one answer, with every page's
/// text. `ureq`'s own way of reading an answer as text stops at 10 MB, which a store with a few
/// large maps or sheets is over. This is far above any store, and is still a limit: a ship, or
/// what answers in its place, cannot fill the memory.
#[cfg(not(target_arch = "wasm32"))]
const ANSWER_LIMIT: u64 = 256 * 1024 * 1024;

/// An answer's text, up to `limit` bytes. One over it is refused by name, with its status, so it
/// is not taken for a ship that is away.
#[cfg(not(target_arch = "wasm32"))]
fn read_text(r: ureq::Response, limit: u64) -> Result<String, String> {
    use std::io::Read;
    let code = r.status();
    let mut body = Vec::new();
    r.into_reader().take(limit.saturating_add(1)).read_to_end(&mut body).map_err(|e| format!("{code}: the answer could not be read: {e}"))?;
    if body.len() as u64 > limit {
        return Err(format!("{code}: the answer is too large to read: over {} MB", limit.div_ceil(1024 * 1024)));
    }
    Ok(String::from_utf8(body).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned()))
}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn kept_at(p: &std::path::Path) -> Option<(Dump, u64)> {
    let d: Dump = serde_json::from_slice(&std::fs::read(p).ok()?).ok()?;
    let age = std::fs::metadata(p).ok()?.modified().ok()?.elapsed().map_or(0, |d| d.as_secs());
    Some((d, age))
}

/// Whether sharing in `mode` over `was` is going public, which asks
/// first: from private, or from a folder whose pages differ, to either
/// public mode. Moving between the two public modes does not ask.
pub fn goes_public(was: &str, mode: &str) -> bool {
    let public = |m: &str| m == "shared" || m == "clearweb";
    public(mode) && !public(was)
}

/// One event of the ship's change stream (`ui-src/lattice/90-sync.js`).
/// The ship stamps a file under `/beacon` on every change and the
/// stream carries each stamp: first as it stood when the stream was
/// registered (`old`), then as it moves.
#[derive(Clone, Debug, PartialEq)]
pub enum Beacon {
    /// Pages changed. `old` is the stamp as it stood at registration: from then on the stream is the ship's word.
    Rev { old: bool, stamp: String },
    /// Memories changed.
    Know { old: bool, stamp: String },
    /// What is shared with this ship changed.
    Shares { old: bool, stamp: String },
    /// The inbox moved: a held comment, or something to read.
    Notify { old: bool, stamp: String },
    /// A comment landed.
    Comments,
    /// A followed folder moved (`op: stale` or `op: new`).
    Folds { old: bool, data: String },
    /// The stream ended, as it does every minute or so, or broke.
    Down,
}

/// The most of one unfinished event that is kept, in bytes. A table of 256 windows is about 50,000.
const SSE_MOST: usize = 1 << 20;

/// Appends raw SSE bytes while normalizing `\r\n` pairs to `\n` without splitting UTF-8 sequences.
fn push_sse_bytes(buf: &mut Vec<u8>, chunk: &[u8]) {
    for &b in chunk {
        if b == b'\n' && buf.last() == Some(&b'\r') {
            *buf.last_mut().unwrap() = b'\n';
        } else {
            buf.push(b);
        }
    }
}

/// Decodes complete `\n\n`-delimited SSE event frames from a raw byte buffer so multibyte UTF-8
/// characters split across reads are never corrupted.
fn sse_events_bytes(buf: &mut Vec<u8>) -> Vec<(String, String)> {
    let mut out = Vec::new();
    while let Some(end) = buf.windows(2).position(|w| w == b"\n\n") {
        let frame = String::from_utf8_lossy(&buf[..end]);
        let (mut name, mut data) = (String::new(), Vec::new());
        for ln in frame.split('\n') {
            if let Some(n) = ln.strip_prefix("event:") {
                name = n.trim().to_owned();
            } else if let Some(d) = ln.strip_prefix("data:") {
                data.push(d.strip_prefix(' ').unwrap_or(d).trim_end_matches('\r'));
            }
        }
        let data = data.join("\n");
        buf.drain(..end + 2);
        if !name.is_empty() {
            out.push((name, data));
        }
    }
    out
}

/// One thing heard while the ship's AI helper answers.
#[derive(Clone, Debug, PartialEq)]
pub enum AiHeard {
    /// An event of the stream: its name and its data.
    Event(String, String),
    /// The whole answer at once, with its status: from a helper that does not stream, or a refusal.
    Answer(u16, String),
    /// The stream ended.
    End,
    /// It broke, or ran on past what one event may be.
    Broke,
    /// The ship could not be reached.
    Away,
}

/// An answer on its way from the ship's AI helper. Dropped, it stops.
pub struct AiStream {
    heard: std::sync::Arc<std::sync::Mutex<Vec<AiHeard>>>,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl AiStream {
    /// What came since the last look.
    pub fn take(&self) -> Vec<AiHeard> {
        std::mem::take(&mut *self.heard.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

impl Drop for AiStream {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

const AI_ACCEPT: &str = "text/event-stream, application/json";

/// Reads a streamed answer to its end, saying each event as it comes. `read` gives the next bytes, and none at the end.
#[cfg(not(target_arch = "wasm32"))]
fn ai_events(mut read: impl FnMut() -> Result<Vec<u8>, ()>, stopped: impl Fn() -> bool, say: impl Fn(AiHeard)) {
    let mut buf = Vec::new();
    loop {
        let Ok(got) = read() else { return say(AiHeard::Broke) };
        if stopped() {
            return;
        }
        let done = got.is_empty();
        // a last event with no blank line after it counts
        push_sse_bytes(&mut buf, if done { b"\n\n" } else { &got });
        for (name, data) in sse_events_bytes(&mut buf) {
            say(AiHeard::Event(name, data));
        }
        if done {
            return say(AiHeard::End);
        }
        if buf.len() > SSE_MOST {
            return say(AiHeard::Broke);
        }
    }
}

/// The event a stream's name and data are: `old /rev`, `upd /know` and
/// the like. `None` for one this client does nothing with.
pub fn beacon_of(name: &str, data: &str) -> Option<Beacon> {
    let old = name.starts_with("old");
    let stamp = data.to_owned();
    match name.rsplit(' ').next()? {
        "/rev" => Some(Beacon::Rev { old, stamp }),
        "/know" => Some(Beacon::Know { old, stamp }),
        "/shares" => Some(Beacon::Shares { old, stamp }),
        "/notify" => Some(Beacon::Notify { old, stamp }),
        "/comments" if !old => Some(Beacon::Comments),
        "/folds" => Some(Beacon::Folds { old, data: stamp }),
        _ => None,
    }
}

/// The last stamp seen of each thing the stream tells of, and whether a
/// stream is registered. It turns events into what to read again.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BeaconState {
    pub live: bool,
    rev: String,
    know: String,
    shares: String,
    notify: String,
    folds: String,
}

/// What an event asks to be read again.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wants {
    pub tree: bool,
    pub know: bool,
    pub shared: bool,
    pub inbox: bool,
    pub folds: bool,
}

impl BeaconState {
    /// Takes one event. A stamp as it stood at registration is news only
    /// when it differs from the last one seen: something changed while
    /// nobody was listening. For shares and inbox notifications, a non-zero
    /// stamp at first registration is also news, catching arrivals that
    /// landed before the stream registered. A stamp that moves on a live
    /// stream is news.
    pub fn take(&mut self, ev: Beacon) -> Wants {
        let mut w = Wants::default();
        // a stamp at registration is a missed change when one was seen before and it is not this one
        let moved = |last: &mut String, old: bool, stamp: String| {
            let news = if old { !last.is_empty() && !stamp.is_empty() && *last != stamp } else { true };
            if !stamp.is_empty() {
                *last = stamp;
            }
            news
        };
        // for shares and inbox, a non-zero stamp at first registration means an arrival
        // landed before the beacon stream registered
        let moved_or_boot = |last: &mut String, old: bool, stamp: String| {
            let news = if old {
                if last.is_empty() {
                    !stamp.is_empty() && stamp != "0"
                } else {
                    !stamp.is_empty() && *last != stamp
                }
            } else {
                stamp != *last
            };
            if !stamp.is_empty() {
                *last = stamp;
            }
            news
        };
        match ev {
            Beacon::Rev { old, stamp } => {
                self.live |= old;
                w.tree = moved(&mut self.rev, old, stamp);
            }
            Beacon::Know { old, stamp } => w.know = moved(&mut self.know, old, stamp),
            // these two say the same stamp again when nothing moved
            Beacon::Shares { old, stamp } => w.shared = moved_or_boot(&mut self.shares, old, stamp),
            Beacon::Notify { old, stamp } => w.inbox = moved_or_boot(&mut self.notify, old, stamp),
            Beacon::Folds { old, data } => w.folds = data != self.folds && moved(&mut self.folds, old, data),
            Beacon::Comments => w.inbox = true,
            Beacon::Down => self.live = false,
        }
        w
    }
}

/// How long to wait before listening again, in milliseconds, after `fail`
/// tries in a row that did not hold: three seconds, doubling to thirty,
/// and from half to one and a half of that by `jitter` (0 to 1), so that
/// windows dropped together do not all come back on the same tick.
pub fn beacon_wait(fail: u32, jitter: f64) -> u64 {
    let base = (3000u64 << fail.saturating_sub(1).min(4)).min(30_000);
    ((base as f64 * (0.5 + jitter.clamp(0.0, 1.0))).round() as u64).min(30_000)
}

/// The count of failed tries after one more: none when the stream was
/// registered and then lived a minute or carried a change, which is the
/// stream ending on schedule. Five at most.
pub fn beacon_fail(fail: u32, registered: bool, lived_ms: u128, bumped: bool) -> u32 {
    if registered && (lived_ms >= 60_000 || bumped) {
        0
    } else {
        (fail + 1).min(5)
    }
}

/// What of lattice's software a ship has (`desktop/src/stack.rs`): %mcp,
/// the bootstrap that installs the rest, with the name its server gives.
/// %grubbery, the framework lattice runs inside. And lattice itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stack {
    pub mcp: Option<String>,
    pub grubbery: bool,
    pub lattice: bool,
}

/// Whether a route's answer shows something bound there. The ship
/// redirects (307) a path nothing has bound, and a 404 is the same.
/// Anything else, a refusal included, is something listening.
pub fn bound(status: u16) -> bool {
    status != 307 && status != 404
}

impl Stack {
    /// The list as the desktop app shows it: for each, whether it is there, its name, and a word on it.
    pub fn lines(&self) -> [(bool, &'static str, String); 3] {
        let word = |on: bool, note: &str| if on { note.to_owned() } else { "not installed".to_owned() };
        [
            (self.mcp.is_some(), "%mcp", word(self.mcp.is_some(), self.mcp.as_deref().unwrap_or("the bootstrap, which installs everything else"))),
            (self.grubbery, "%grubbery", word(self.grubbery, "the framework lattice runs inside")),
            (self.lattice, "lattice", word(self.lattice, "the app itself")),
        ]
    }

    /// Whether the list is worth showing: lattice is not there to use. A ship that runs lattice lacks nothing that matters here, whether or not it still has the %mcp that installed it.
    pub fn missing(&self) -> bool {
        !self.grubbery || !self.lattice
    }
}

/// How the connection to the ship stands, as the desktop app's settings say it.
#[derive(Clone, Debug, PartialEq)]
pub enum Link {
    Connected,
    /// The ship does not answer.
    Unreachable,
    /// The ship answers, and no longer takes this session.
    SignedOut,
}

/// The state of the connection from what was last seen of it: reads
/// that got no answer, or a read the ship refused as not signed in.
pub fn link(offline: bool, lapsed: bool) -> Link {
    if offline {
        Link::Unreachable
    } else if lapsed {
        Link::SignedOut
    } else {
        Link::Connected
    }
}

/// Whether an error is the ship saying this session is not signed in.
pub fn lapsed(error: &str) -> bool {
    error.starts_with("401") || error.starts_with("403") || (error.starts_with("30") && error.contains("/~/login"))
}

/// Parses the optional `pruned` folder list and unchanged destination `rev` returned by `POST /page-move`.
/// Returns `rev` only when the ship confirms the page body was not rewritten (`unchanged: true`) and `rev > 0`.
/// Returns an empty list and `None` rev for empty or non-JSON answers from older ships.
pub fn parse_move_result(raw: &str) -> (Vec<String>, Option<u64>) {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(raw) else {
        return (Vec::new(), None);
    };
    let pruned = v["pruned"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str())
                .map(|s| s.trim_start_matches('/').to_owned())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let unchanged = v["unchanged"].as_bool().unwrap_or(false);
    let rev = unchanged.then(|| v["rev"].as_u64().filter(|&r| r > 0)).flatten();
    (pruned, rev)
}

/// Comet comment policy reported by a peer for one of its published pages.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CometPolicy {
    pub mode: String,
    pub until: Option<u64>,
}

/// What stands at a `urb://` address, as the ship reads it (`GET /urb-read`).
#[derive(Clone, Debug, PartialEq)]
pub enum Urb {
    /// A page: its ship, its path there, its kind and its text, and how many comments its public thread has.
    /// `comments` is the page's public thread as the ship read it, oldest first: who, when and what.
    /// `comments_open` and `comet` carry the host's public comment policy when the ship reports them.
    Page {
        ship: String,
        path: String,
        kind: String,
        body: String,
        comments: Vec<Comment>,
        comments_open: Option<bool>,
        comet: Option<CometPolicy>,
    },
    /// A folder: its path, and what is in it, each with its address and whether it is a folder too.
    Folder { path: String, entries: Vec<(String, String, bool)> },
    /// A forum board or one of its threads: read as the forum reads it.
    Forum,
    /// A file that is no page: what it is, and its size in bytes.
    Binary { kind: String, size: u64 },
}

/// An address as typed, made whole: `urb://` is put before `~ship/path`
/// when it was left off. `None` for what names no ship.
pub fn urb_address(typed: &str) -> Option<String> {
    let t = typed.trim();
    let rest = t.strip_prefix("urb://").unwrap_or(t);
    let ship = rest.split('/').next().unwrap_or_default();
    (ship.starts_with('~') && ship_name(ship).is_some()).then(|| format!("urb://{rest}"))
}

/// Whether an address is a forum's: `urb://~ship/forum` and under it.
pub fn urb_is_forum(url: &str) -> bool {
    url.trim_start_matches("urb://").split('/').nth(1) == Some("forum")
}

/// Reads the ship's answer for an address.
pub fn urb_parse(json: &str) -> Result<Urb, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let text = |k: &str| v[k].as_str().unwrap_or_default().to_owned();
    match v["kind"].as_str() {
        Some("page") => {
            // this ship's own page comes with its name, another's with its path there
            let path = if v["name"].is_string() { text("name") } else { text("path").trim_start_matches('/').to_owned() };
            let comments_open = v["comments-open"].as_bool();
            let comet = v["comet"].as_object().map(|o| CometPolicy {
                mode: o.get("mode").and_then(|x| x.as_str()).unwrap_or_default().to_owned(),
                until: o.get("until").and_then(|x| x.as_u64()),
            });
            Ok(Urb::Page {
                ship: text("ship"),
                path,
                kind: text("mode"),
                body: text("body"),
                comments: serde_json::from_value(v["comments"].clone()).unwrap_or_default(),
                comments_open,
                comet,
            })
        }
        Some("folder") => {
            let entries = v["entries"].as_array().map_or_else(Vec::new, |a| a.iter().filter_map(|e| Some((e["name"].as_str()?.to_owned(), e["url"].as_str()?.to_owned(), e["folder"].as_bool().unwrap_or(false)))).collect());
            Ok(Urb::Folder { path: text("path"), entries })
        }
        Some("board" | "thread") => Ok(Urb::Forum),
        Some("binary") => Ok(Urb::Binary { kind: text("type"), size: v["size"].as_u64().unwrap_or(0) }),
        _ => Err("the ship gave nothing this reads at that address".into()),
    }
}

/// What the ship says of the map token, as its settings page words it.
pub fn tiles_say(t: &TileStatus) -> &'static str {
    match (t.token, t.orrery) {
        (true, true) => "Using the Mapbox token set in orrery. A token saved here is used instead.",
        (true, false) => "A token is set. It is never shown again.",
        _ => "No token is set.",
    }
}

/// Validates a configured local or custom Mapbox tile proxy URL.
/// Must be an http:// or https:// URL without control characters, whitespace, or userinfo.
pub fn tile_proxy_ok(raw: &str) -> bool {
    let t = raw.trim();
    let Some(rest) = t.strip_prefix("http://").or_else(|| t.strip_prefix("https://")) else {
        return false;
    };
    if rest.is_empty() || t.len() > 1024 {
        return false;
    }
    if t.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return false;
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    !authority.is_empty() && !authority.contains('@')
}

/// Builds the actual fetch URL for a map tile, routing through `tile_proxy` when configured.
/// Returns `(url, send_ship_cookie)`: external/local tile proxies never receive the ship's session cookie.
pub fn tile_fetch_url(ship_tile_url: &str, tile_proxy: &str, style: &str, z: u32, x: u32, y: u32) -> (String, bool) {
    let proxy = tile_proxy.trim();
    if proxy.is_empty() || !tile_proxy_ok(proxy) {
        return (ship_tile_url.to_owned(), true);
    }
    let style_enc = enc(style);
    if proxy.contains("{z}") || proxy.contains("{x}") || proxy.contains("{y}") || proxy.contains("{style}") {
        let url = proxy
            .replace("{style}", &style_enc)
            .replace("{z}", &z.to_string())
            .replace("{x}", &x.to_string())
            .replace("{y}", &y.to_string());
        return (url, false);
    }
    let base = proxy.trim_end_matches('/');
    (format!("{base}/{style_enc}/{z}/{x}/{y}"), false)
}

/// Extracts the clean `scheme://host[:port]` origin from a ship URL and builds
/// the two Web Clipping bookmarklets matching `app.hoon` (`+settings-html`):
/// `(clip_to_lattice, send_page_to_lattice)`.
pub fn bookmarklets(ship_url: &str) -> Option<(String, String)> {
    let trimmed = ship_url.trim();
    let (scheme, rest) = if let Some(r) = trimmed.strip_prefix("https://") {
        ("https", r)
    } else {
        let r = trimmed.strip_prefix("http://")?;
        ("http", r)
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') || authority.chars().any(|c| c.is_control() || c.is_whitespace() || matches!(c, '\'' | '"' | '\\' | '<' | '>')) {
        return None;
    }
    let origin = format!("{scheme}://{authority}");
    let clip = format!(
        "javascript:(function(){{location.href='{origin}/apps/lattice/clip?url='+encodeURIComponent(location.href)}})()"
    );
    let origin_json = serde_json::to_string(&origin).ok()?;
    let send = format!(
        "javascript:(function(){{var h=document.documentElement.outerHTML;var o={origin_json};var w=window.open(o+\"/apps/lattice/clip-paste?url=\"+encodeURIComponent(location.href),\"_blank\");if(!w){{alert(\"Allow popups for this site to send the page to lattice.\");return}}var n=0;var t=setInterval(function(){{n++;try{{w.postMessage({{lattice:1,html:h}},o)}}catch(e){{}}if(n>40)clearInterval(t)}},250);window.addEventListener(\"message\",function(e){{if(e.data&&e.data.lattice===\"ready\"){{try{{w.postMessage({{lattice:1,html:h}},o)}}catch(x){{}}}}}})}})()"
    );
    Some((clip, send))
}

/// The OpenSCAD runtime the ship keeps for browsers (`GET /scad-status`):
/// the version it offers and its size, the one installed, and whether an
/// install is running or failed.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct ScadStatus {
    #[serde(default)]
    pub pin: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub have: Option<String>,
    /// Map of installed runtime file name to SHA-256 hex digest.
    #[serde(default)]
    pub files: Option<std::collections::HashMap<String, String>>,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub busy: bool,
    /// Whether this build of lattice names an address to install from.
    #[serde(default)]
    pub source: bool,
}

impl ScadStatus {
    /// Whether the ship currently has both `openscad.wasm` and `openscad.js` installed.
    pub fn ready(&self) -> bool {
        self.have.as_deref().is_some_and(|h| !h.is_empty())
            && self.files.as_ref().is_some_and(|f| {
                f.get("openscad.wasm").is_some_and(|h| !h.is_empty())
                    && f.get("openscad.js").is_some_and(|h| !h.is_empty())
            })
    }
    /// The runtime's state in the ship's settings page's words, the label
    /// of the button that installs or updates it when one is offered, and
    /// whether it can be uninstalled.
    pub fn says(&self) -> (String, Option<String>, bool) {
        let have = self.have.as_deref().filter(|h| !h.is_empty());
        let mb = format!("{} MB", (self.size as f64 / 1e5).round() / 10.0);
        let err = self.error.as_deref().filter(|e| !e.is_empty());
        let text = match (self.busy, have) {
            (true, _) => "installing, this takes a little while...".to_owned(),
            (false, Some(h)) => format!("OpenSCAD {h} is installed.{}{}", if h == self.pin { String::new() } else { format!(" This lattice offers {}.", self.pin) }, err.map_or_else(String::new, |e| format!(" The last update failed: {e}"))),
            (false, None) if !self.source => "This build of lattice names no address to install from.".to_owned(),
            (false, None) => err.map_or_else(|| "Not installed.".to_owned(), |e| format!("Not installed: {e}")),
        };
        let install = match have {
            _ if self.busy => None,
            Some(h) if h == self.pin => None,
            Some(_) => Some(format!("Update to {} ({mb})", self.pin)),
            None if !self.source => None,
            None => Some(format!("Install ({mb})")),
        };
        (text, install, have.is_some() && !self.busy)
    }
}

/// The Commons mirror (`GET /obelisk-status`): whether %obelisk, the
/// database it copies into, is installed, and whether the mirror is on.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
pub struct Obelisk {
    #[serde(default)]
    pub installed: bool,
    #[serde(default)]
    pub enabled: bool,
}

/// An agent key as the ship lists it, in the words the ship's own
/// settings page says it in: whose it is, what it may touch, and the
/// parsed scope fields so Settings can edit it in place without rotating it.
#[derive(Clone, Debug, PartialEq)]
pub struct AgentKey {
    pub id: String,
    pub title: String,
    pub detail: String,
    /// Current editable fields in form shape, ready to pre-fill the editor.
    pub ask: KeyAsk,
    /// Any additional ships in `web.some` beyond `ask.web_ship`, kept intact on edit.
    pub extra_web: serde_json::Map<String, serde_json::Value>,
}

/// The keys of the ship's answer (`GET /keys`), newest first as it gives them.
pub fn agent_keys(json: &str) -> Result<Vec<AgentKey>, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let day = |da: &serde_json::Value| da.as_str().map(|d| format!("{} UTC", Rev::format_when(d)));
    let list = |v: &serde_json::Value| v.as_array().map_or_else(String::new, |a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(" "));
    let csv = |v: &serde_json::Value| v.as_array().map_or_else(String::new, |a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", "));
    let rows = v.as_array().ok_or("the ship did not give a list of keys")?;
    Ok(rows
        .iter()
        .map(|k| {
            let sc = &k["scope"];
            let name = k["name"].as_str().unwrap_or_default().to_owned();
            let by = k["by"].as_str().unwrap_or_default().to_owned();
            let memory = sc["memory"].as_str().unwrap_or("none").to_owned();
            let skills = sc["skills"].as_str().unwrap_or("none").to_owned();
            let sensitive = sc["sensitive"].as_bool() == Some(true);
            let (pages_str, pages_mode, pages_read, pages_write) = match (&sc["pages"]["all"], &sc["pages"]["some"]) {
                (serde_json::Value::String(all), _) => (all.clone(), all.clone(), String::new(), String::new()),
                (_, some) if some.is_object() => (
                    format!("scoped (read {}; write {})", list(&some["read"]), list(&some["write"])),
                    "some".into(),
                    csv(&some["read"]),
                    csv(&some["write"]),
                ),
                _ => ("none".into(), "none".into(), String::new(), String::new()),
            };
            let mut extra_web = serde_json::Map::new();
            let (web_str, web_mode, web_ship, web_read, web_write) = if sc["web"].get("all").is_some() {
                ("all ships (read)".into(), "all".into(), String::new(), String::new(), String::new())
            } else if let Some(some) = sc["web"]["some"].as_object() {
                let text = some.iter().map(|(ship, e)| format!("{ship} (read {}; write {})", list(&e["read"]), list(&e["write"]))).collect::<Vec<_>>().join(", ");
                let mut iter = some.iter();
                let (first_ship, first_r, first_w) = if let Some((ship, e)) = iter.next() {
                    (ship.clone(), csv(&e["read"]), csv(&e["write"]))
                } else {
                    (String::new(), String::new(), String::new())
                };
                for (ship, e) in iter {
                    extra_web.insert(ship.clone(), e.clone());
                }
                (text, "some".into(), first_ship, first_r, first_w)
            } else {
                ("none".into(), "off".into(), String::new(), String::new(), String::new())
            };
            let mut detail = format!("memory {memory}, pages {pages_str}, other ships {web_str}, skills {skills}");
            if sensitive {
                detail.push_str(", reads sensitive memories");
            }
            detail.push_str(&format!(". Made {}", day(&k["made"]).unwrap_or_default()));
            detail.push_str(&day(&k["used"]).map_or_else(|| ", never used".into(), |d| format!(", last used {d}")));
            if let Some(until) = day(&k["tainted_until"]) {
                detail.push_str(&format!(". Read sensitive content, so until {until} it writes only sensitive"));
            }
            let title = format!("{name} (writes as {by})");
            let ask = KeyAsk { name, by, memory, pages: pages_mode, pages_read, pages_write, web: web_mode, web_ship, web_read, web_write, skills, sensitive };
            AgentKey { id: k["id"].as_str().unwrap_or_default().to_owned(), title, detail, ask, extra_web }
        })
        .collect())
}

/// What is asked for when a key is made or edited, as the ship's settings form holds it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeyAsk {
    pub name: String,
    /// The name its saves are signed with.
    pub by: String,
    /// `write`, `read` or `none`.
    pub memory: String,
    /// `read`, `write`, `none`, or `some` for the paths given.
    pub pages: String,
    pub pages_read: String,
    pub pages_write: String,
    /// `off`, `all`, or `some` for one ship and its paths.
    pub web: String,
    pub web_ship: String,
    pub web_read: String,
    pub web_write: String,
    /// `none`, `read` or `write`.
    pub skills: String,
    pub sensitive: bool,
}

fn key_scope_json(a: &KeyAsk, extra_web: &serde_json::Map<String, serde_json::Value>) -> Result<serde_json::Value, String> {
    let paths = |v: &str| v.split(',').map(str::trim).filter(|s| !s.is_empty()).map(|s| if s.starts_with('/') { s.to_owned() } else { format!("/{s}") }).collect::<Vec<_>>();
    let ship = a.web_ship.trim();
    let pages = if a.pages == "some" { serde_json::json!({ "some": { "read": paths(&a.pages_read), "write": paths(&a.pages_write) } }) } else { serde_json::json!({ "all": a.pages }) };
    let web = match a.web.as_str() {
        "all" => serde_json::json!({ "all": null }),
        "some" => {
            if !ship.is_empty() && !ship.starts_with('~') {
                return Err("ship name must start with ~ (such as ~sampel-palnet)".into());
            }
            let mut ships = extra_web.clone();
            if !ship.is_empty() {
                ships.insert(ship.to_owned(), serde_json::json!({ "read": paths(&a.web_read), "write": paths(&a.web_write) }));
            }
            if ships.is_empty() {
                return Err("pick a ship for scoped access to other ships, or set Other ships to none".into());
            }
            serde_json::json!({ "some": ships })
        }
        _ => serde_json::json!({ "off": null }),
    };
    Ok(serde_json::json!({ "memory": a.memory, "pages": pages, "web": web, "sensitive": a.sensitive, "skills": a.skills }))
}

/// What is sent to make a key (`POST /key-mint`), or why it is not sent:
/// the checks the ship's form makes before it posts. Paths are parted by
/// commas and each starts with a slash, put there when it was left off.
pub fn key_request(a: &KeyAsk) -> Result<serde_json::Value, String> {
    let (name, by) = (a.name.trim(), a.by.trim());
    if name.is_empty() || name.len() > 200 {
        return Err("a key needs a name, 200 bytes at most".into());
    }
    if by.is_empty() || by.len() > 64 || !by.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)) {
        return Err("the name it writes as is letters, digits, dots, dashes and underscores, 64 at most".into());
    }
    let scope = key_scope_json(a, &serde_json::Map::new())?;
    Ok(serde_json::json!({ "name": name, "by": by, "scope": scope }))
}

/// What is sent to update an existing key's name and permissions (`POST /key-update`),
/// keeping the same bearer token and `by` identity.
pub fn key_update_request(a: &KeyAsk, extra_web: &serde_json::Map<String, serde_json::Value>) -> Result<serde_json::Value, String> {
    let name = a.name.trim();
    if name.is_empty() || name.len() > 200 {
        return Err("a key needs a name, 200 bytes at most".into());
    }
    let scope = key_scope_json(a, extra_web)?;
    Ok(serde_json::json!({ "name": name, "scope": scope }))
}

/// Maximum consecutive per-save transient failures before a waiting save is
/// paused so it stops blocking or retrying every half minute (matching the web client).
pub const MAX_RETRIES: u8 = 3;

/// A page's save that could not reach the ship, waiting to be sent: the
/// text, and the revision it was written over, by which the ship can
/// tell whether the page changed meanwhile.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(from = "QueuedFile", into = "QueuedFile")]
pub struct Queued {
    pub kind: String,
    pub body: String,
    /// None claims no revision, and the ship checks nothing. Some(0) claims rev 0, a page's first.
    pub base: Option<u64>,
    /// The page was made here and the ship has not seen it: sent as a new page, which a page of that name made elsewhere meanwhile refuses.
    #[serde(default)]
    pub is_new: bool,
    /// When it was put by, in seconds.
    #[serde(default)]
    pub at: u64,
    /// Consecutive per-save transient failure count; paused once it reaches `MAX_RETRIES`.
    #[serde(default)]
    pub tries: u8,
    /// Display name for a newly created page, sent on `&new=1` replay.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub dname: String,
    /// JSON map of parent folder display names for a newly created page.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub dnames: String,
}

/// A waiting save as the file keeps it. A file written before `claims`
/// used a base of 0 for no claim, so there 0 reads as None.
#[derive(Clone, Deserialize, Serialize)]
struct QueuedFile {
    kind: String,
    body: String,
    #[serde(default)]
    base: Option<u64>,
    #[serde(default)]
    claims: bool,
    #[serde(default)]
    is_new: bool,
    #[serde(default)]
    at: u64,
    #[serde(default)]
    tries: u8,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    dname: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    dnames: String,
}

impl From<QueuedFile> for Queued {
    fn from(f: QueuedFile) -> Self {
        let base = if f.claims { f.base } else { f.base.filter(|&b| b != 0) };
        Queued { kind: f.kind, body: f.body, base, is_new: f.is_new, at: f.at, tries: f.tries, dname: f.dname, dnames: f.dnames }
    }
}

impl From<Queued> for QueuedFile {
    fn from(q: Queued) -> Self {
        QueuedFile { kind: q.kind, body: q.body, base: q.base, claims: true, is_new: q.is_new, at: q.at, tries: q.tries, dname: q.dname, dnames: q.dnames }
    }
}

/// The saves that wait, one for each page by its name (`docs/offline-edits.md`).
pub type Queue = std::collections::BTreeMap<String, Queued>;

/// Puts a save by. A page saved again while one waits takes its place,
/// and keeps what the first one knew: the revision the ship last gave,
/// and that the page is new. Once new, new until it is sent.
pub fn enqueue(q: &mut Queue, p: &Page, base: Option<u64>, is_new: bool, at: u64) {
    enqueue_named(q, p, base, is_new, at, String::new(), String::new());
}

/// Like `enqueue`, also keeping typed display names for a newly created page
/// so replaying `&new=1` preserves them on the ship.
pub fn enqueue_named(q: &mut Queue, p: &Page, base: Option<u64>, is_new: bool, at: u64, dname: String, dnames: String) {
    let prev = q.get(&p.name);
    let (base, is_new) = (prev.map_or(base, |o| o.base), is_new || prev.is_some_and(|o| o.is_new));
    let dname = if !dname.is_empty() { dname } else { prev.map_or_else(String::new, |o| o.dname.clone()) };
    let dnames = if !dnames.is_empty() { dnames } else { prev.map_or_else(String::new, |o| o.dnames.clone()) };
    q.insert(p.name.clone(), Queued { kind: p.kind.clone(), body: p.body.clone(), base, is_new, at, tries: 0, dname, dnames });
}

/// How sending one waiting save came out.
#[derive(Clone, Debug, PartialEq)]
pub enum Sent {
    /// The ship has it, at this revision. When the ship's page had changed since the save was written, the text it replaced is kept under the name given.
    Done { rev: u64, kept: Option<String> },
    /// The ship refused it in a way sending again would not mend, and the text is kept as a page of its own under this name. Why it was refused.
    Aside(String, String),
    /// Not sent, or refused with nowhere to keep the text: it stays waiting. Why.
    Stop(String),
}

/// Whether the ship refused a waiting save in a way sending it again
/// cannot mend: a bad request, a missing target, a conflict, a text too
/// large. Anything else (no answer, a 5xx, a session that lapsed, a rate
/// limit) leaves it waiting. The web client's `REPLAY_DROP`.
pub fn replay_drop(error: &str) -> bool {
    error.split_once(':').and_then(|(code, _)| code.parse::<u16>().ok()).is_some_and(|c| [400, 404, 409, 410, 413, 422].contains(&c))
}

/// The name a refused save's text is kept under: `conflicts/offline-`,
/// what it was (`create` or `edit`), the page's name made one segment
/// as the ship makes it for its own kept copies (`/` to `-`, with `-`
/// and `~` marked so no two names share one), and when.
pub fn aside_name(tag: &str, name: &str, stamp: &str) -> String {
    let flat = name.replace('~', "~~").replace('-', "~d").replace('/', "-");
    format!("conflicts/offline-{tag}-{flat}-{stamp}")
}

/// The name a memory waits under: its key after `know:`, so a memory
/// and a page of the same name never share a place in the list.
pub fn know_queue_name(name: &str) -> String {
    format!("know:{}", name.trim_start_matches('/'))
}

/// The memory a waiting save is of, by its key without the slash. `None` for a page's.
pub fn queued_know(name: &str) -> Option<&str> {
    name.strip_prefix("know:")
}

/// The memories as read, with those that wait put over them: a waiting
/// text is the memory's text, and a memory written away that the ship
/// has not seen is listed.
pub fn knows_with(mut knows: Vec<Know>, q: &Queue) -> Vec<Know> {
    for (name, w) in q {
        let Some(key) = queued_know(name).map(|k| format!("/{k}")) else { continue };
        match knows.iter_mut().find(|k| k.key == key) {
            Some(k) => k.body = w.body.clone(),
            None => knows.push(Know { key, body: w.body.clone(), ..Know::default() }),
        }
    }
    knows
}

/// A delete or a move made with the ship away, waiting to be sent in
/// the order it was made: "rename A to B" then "delete B" is not its
/// reverse. Pages and folders only.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub enum QueuedOp {
    /// A folder, with everything in it. Also any delete put by before a page was deleted alone.
    Del(String),
    /// A page alone: the pages under it stay, as the ship keeps them (`+page-del-run` in app.hoon,
    /// a page-del with no `tree`). Both are sent as the one request the window sends at once.
    DelPage(String),
    /// From a path to a path, with the names to show for it (`RealName`).
    Move { from: String, to: String, dname: String, dnames: String },
    /// An empty folder made while offline.
    NewFolder { path: String, dname: String, dnames: String },
}

/// A path at `at` or under it, as it is called once `at` is `to`. `None` for a path elsewhere.
fn moved(path: &str, at: &str, to: &str) -> Option<String> {
    let rest = path.strip_prefix(at).filter(|r| r.is_empty() || r.starts_with('/'))?;
    Some(format!("{to}{rest}"))
}

/// Puts a delete or a move by, and settles now what it means for the
/// saves that wait, so that when the ship answers every one of these can
/// go before every save and still be right. A folder's delete drops the
/// saves under its path, and a page's delete the page's own save. A move carries them to their new names, and they then
/// name no revision: the page they go over is the moved one, whatever
/// the ship numbers it. Memories are not under any page's path.
pub fn enqueue_op(ops: &mut Vec<QueuedOp>, saves: &mut Queue, op: QueuedOp) {
    match &op {
        // a page made away and deleted away was never the ship's: its save goes, and there is nothing to send
        QueuedOp::DelPage(name) if saves.get(name).is_some_and(|q| q.is_new) => {
            saves.remove(name);
            return;
        }
        // a subtree delete drops queued saves at or under `name` and still enqueues `Del(name)` in case the ship holds children under it
        QueuedOp::Del(name) => saves.retain(|k, _| queued_know(k).is_some() || moved(k, name, "").is_none()),
        // the page's own save goes with it, and those of the pages under it stay: so do those pages
        QueuedOp::DelPage(name) => drop(saves.remove(name)),
        QueuedOp::Move { from, to, .. } => {
            let carried: Vec<(String, String)> = saves.keys().filter(|k| queued_know(k).is_none()).filter_map(|k| Some((k.clone(), moved(k, from, to)?))).collect();
            for (old, new) in carried {
                if let Some(mut q) = saves.remove(&old) {
                    q.base = None;
                    q.tries = 0;
                    saves.insert(new, q);
                }
            }
        }
        QueuedOp::NewFolder { .. } => {}
    }
    ops.push(op);
}

/// The tree as read, as it is once the deletes, moves and new folders that wait are
/// done to it: what shows while they wait.
pub fn ops_over(mut nodes: Vec<Node>, ops: &[QueuedOp]) -> Vec<Node> {
    for op in ops {
        match op {
            QueuedOp::Del(name) => nodes.retain(|n| moved(&n.path, name, "").is_none()),
            QueuedOp::DelPage(name) => nodes.retain(|n| !(n.page && n.path == *name)),
            QueuedOp::Move { from, to, dname, .. } => {
                for n in &mut nodes {
                    if let Some(new) = moved(&n.path, from, to) {
                        // the moved thing itself is shown under the name typed for it, or its plain path
                        if n.path == *from {
                            n.dname = dname.clone();
                        }
                        n.path = new;
                    }
                }
            }
            QueuedOp::NewFolder { path, dname, .. } => {
                let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
                for k in 1..=parts.len() {
                    let sub = parts[..k].join("/");
                    let is_leaf = k == parts.len();
                    if let Some(existing) = nodes.iter_mut().find(|n| !n.page && n.path == sub) {
                        if is_leaf && !dname.is_empty() {
                            existing.dname = dname.clone();
                        }
                    } else {
                        nodes.push(Node {
                            path: sub,
                            page: false,
                            dname: if is_leaf { dname.clone() } else { String::new() },
                            ..Node::default()
                        });
                    }
                }
            }
        }
    }
    nodes
}

/// What a save sent straight from the editor, once the ship has it at `rev`, means for the save of
/// that page that waits. The same text is done with. One put by since that save was sent (`at` no
/// earlier than `sent_at`) is newer: it stays, and claims `rev`, so it goes over the one that landed
/// and is not taken for a change made elsewhere. One put by before it is another window's, which
/// this window never held (its own would have sent the save behind it): it stays as it is, and when
/// it is sent the ship keeps whichever text it replaces as a page of its own.
pub fn landed_over(q: &mut Queue, name: &str, body: &str, sent_at: u64, rev: u64) {
    let Some(w) = q.get_mut(name) else { return };
    if w.body == body {
        q.remove(name);
    } else if w.at >= sent_at {
        // a memory has no revision to claim
        if queued_know(name).is_none() {
            w.base = Some(rev);
        }
        w.is_new = false;
    }
}

/// Whether a waiting save must go after the deletes and moves that wait: it is at or under a path
/// one of them changes. Sent before it, it would be written to a page the delete then takes, or
/// where the move then finds a page in its way. Any other save does not depend on them, and goes
/// while one the ship refuses for now waits.
pub fn held_by(ops: &[QueuedOp], name: &str) -> bool {
    queued_know(name).is_none()
        && ops.iter().any(|op| match op {
            QueuedOp::Del(at) => moved(name, at, "").is_some(),
            QueuedOp::DelPage(at) => name == at,
            QueuedOp::Move { from, to, .. } => moved(name, from, "").is_some() || moved(name, to, "").is_some(),
            QueuedOp::NewFolder { path, .. } => moved(name, path, "").is_some(),
        })
}

/// Takes a delete or move out of the front of those that wait, if it is still the first there.
pub fn drop_first(ops: &mut Vec<QueuedOp>, op: &QueuedOp) {
    if ops.first() == Some(op) {
        ops.remove(0);
    }
}

/// Takes a save that was sent out of those that wait, unless the page was saved again meanwhile: that newer save still waits.
pub fn drop_sent(q: &mut Queue, name: &str, sent: &Queued) {
    if q.get(name) == Some(sent) {
        q.remove(name);
    }
}

/// Whether a waiting save that was not taken means none of the rest will be either: the ship did
/// not answer, or it has ended the session. Any other refusal is of that one save.
#[cfg(not(target_arch = "wasm32"))]
fn stops_all(why: &str) -> bool {
    gone(why) || lapsed(why)
}

/// A file locked until it is dropped, made if it is not there: whoever else asks for it, in this
/// program or in another window's, waits until then. `None` where
/// it cannot be made or locked (a folder that cannot be written, a file system with no locks): the
/// caller goes on without it, as it did before there was one.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub(crate) fn file_lock(p: &std::path::Path) -> Option<std::fs::File> {
    std::fs::create_dir_all(p.parent()?).ok()?;
    let f = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(p).ok()?;
    f.lock().ok()?;
    Some(f)
}

/// The lock a change to what waits is made under: this process's own, and a file's beside the
/// list for the other windows on this computer.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn waiting_lock(queue: &std::path::Path) -> (std::sync::MutexGuard<'static, ()>, Option<std::fs::File>) {
    static HERE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let here = HERE.lock().unwrap_or_else(|e| e.into_inner());
    (here, file_lock(&queue.with_extension("lock")))
}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn ops_path(url: &str, ship: &str) -> Option<std::path::PathBuf> {
    ship_file("ops", url, ship)
}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn queue_path(url: &str, ship: &str) -> Option<std::path::PathBuf> {
    ship_file("waiting", url, ship)
}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn queue_at(p: &std::path::Path) -> Queue {
    std::fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Whether a call failed because the ship did not answer, as against the
/// ship answering no: no status at all, or the 502 or 504 of something
/// in between that could not reach it. Only then is what was kept read.
pub fn gone(error: &str) -> bool {
    match error.split_once(':').and_then(|(code, _)| code.parse::<u16>().ok()) {
        Some(code) => code == 502 || code == 504,
        None => true,
    }
}

/// Whether an error is a client-side read timeout after the request reached the ship
/// (as opposed to an HTTP status, refused connection, or connect/TLS handshake timeout).
pub fn timed_out(error: &str) -> bool {
    let has_status = error.split_once(':').and_then(|(code, _)| code.parse::<u16>().ok()).is_some();
    if has_status {
        return false;
    }
    let lower = error.to_ascii_lowercase();
    if lower.contains("connection failed") || lower.contains("connecting") || lower.contains("handshake") {
        return false;
    }
    lower.contains("timed out") || lower.contains("timeout")
}

/// How long ago, in words: the age of what was kept.
pub fn ago(secs: u64) -> String {
    let (n, unit) = match secs {
        0..60 => return "just now".into(),
        60..3600 => (secs / 60, "minute"),
        3600..86_400 => (secs / 3600, "hour"),
        _ => (secs / 86_400, "day"),
    };
    format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" })
}

fn default_true() -> bool {
    true
}

/// Persisted representation of one tab (page, memory, browser, or explorer) for multi-split session restore.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct SavedTab {
    /// `page`, `know`, `web`, or `explore`.
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub target: String,
    #[serde(default)]
    pub pinned: bool,
}

/// Persisted representation of one split pane group (its tabs and active index).
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct SavedPane {
    #[serde(default)]
    pub tabs: Vec<SavedTab>,
    #[serde(default)]
    pub active: usize,
}

/// Where a page was left: when in seconds, and the heading the reader was at, with its place among the page's headings.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct Stop {
    #[serde(default)]
    pub at: u64,
    #[serde(default)]
    pub head: String,
    #[serde(default)]
    pub nth: usize,
}

/// What the window remembers between runs, beside the session.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Prefs {
    /// `dark`, `light`, or anything else for the system's.
    #[serde(default)]
    pub theme: String,
    /// The page that was open, to open again.
    #[serde(default)]
    pub last: String,
    /// The pages opened last on this device, newest first, ten at most.
    #[serde(default)]
    pub recent: Vec<String>,
    /// When each of those pages, and the last, was left on this device, and at which heading.
    #[serde(default)]
    pub stops: std::collections::BTreeMap<String, Stop>,
    /// The palette's commands run on this device, the last one first.
    #[serde(default)]
    pub used: Vec<String>,
    /// The page in each tab (empty for a tab with none) and the tab in
    /// front, to open again.
    #[serde(default)]
    pub tabs: Vec<String>,
    #[serde(default)]
    pub tab: usize,
    /// The page held beside in the split, or empty.
    #[serde(default)]
    pub split: String,
    /// Full multi-split layout (1 to 4 panes, including pinned, memory, browser, and explorer tabs).
    #[serde(default)]
    pub panes: Vec<SavedPane>,
    /// Active split pane index across restarts.
    #[serde(default)]
    pub active_pane: usize,
    /// The pages whose images from other sites may load, newest first.
    #[serde(default)]
    pub outside: Vec<String>,
    /// The core rules written by agent keys that the notice was dismissed for: it shows again when there is one not here.
    #[serde(default)]
    pub core_seen: Vec<String>,
    /// Autosave is on unless this says otherwise.
    #[serde(default)]
    pub no_autosave: bool,
    /// Markdown was last edited as rich text, so Edit opens it that way again.
    #[serde(default)]
    pub edit_rich: bool,
    /// The source editor's font: `mono`, `serif` or `coding`, and anything else for the app's own.
    #[serde(default)]
    pub font: String,
    /// Markdown reading font: empty for proportional (`Inter`), `serif`, or `talon` (match Talon/app font).
    #[serde(default)]
    pub read_font: String,
    /// Vim keys in the source editor.
    #[serde(default)]
    pub vim: bool,
    /// Automatically merge non-conflicting remote changes while editing (defaults to true, matching commit 199ab92f).
    #[serde(default = "default_true")]
    pub auto_merge: bool,
    /// The window's zoom in hundredths, set from the menu bar on a Mac. Nought is not set: full size.
    #[serde(default)]
    pub zoom: u32,
    /// Making a page public does not ask first: "do not ask again" was ticked on a publish that went ahead.
    #[serde(default)]
    pub pub_ok: bool,
    /// The tree is sorted by name from the end: the web client's `name-desc`.
    #[serde(default)]
    pub sort_desc: bool,
    /// The page held beside is held below, not to the right.
    #[serde(default)]
    pub split_down: bool,
    /// Relative split group shares kept across restarts.
    #[serde(default)]
    pub split_shares: Vec<f32>,
    /// Whether the right pane was open across restarts (`None` = default open).
    #[serde(default)]
    pub right_open: Option<bool>,
    /// Active tab of the right pane across restarts (`page`, `out`, `back`, `outline`, `comments`, `hist`).
    #[serde(default)]
    pub right_tab: String,
    /// The AI model picked for the chat, or nothing for the ship's own.
    #[serde(default)]
    pub ai_model: String,
    /// The chat leaves the open document out of what it sends.
    #[serde(default)]
    pub ai_no_doc: bool,
    /// Whether the desktop navigation rail is expanded to show text labels.
    #[serde(default)]
    pub rail_expanded: bool,
    /// The bookmark folders folded away in the left pane.
    #[serde(default)]
    pub marks_folded: Vec<String>,
    /// The folders of the pages' tree that stand other than they start: a folder of pages folded, or a shared folder opened.
    #[serde(default)]
    pub pages_turned: std::collections::BTreeSet<String>,
    /// The same for the memories' tree, whose folders start folded.
    #[serde(default)]
    pub know_turned: std::collections::BTreeSet<String>,
    /// What the ship last said of themes, so the first frame is drawn in them.
    #[serde(default)]
    pub worn: crate::theme::Worn,
    /// An HTML page is read as a document, not shown as a web page.
    #[serde(default)]
    pub html_plain: bool,
    /// The pin chosen here for a feature of a map that is not written to, as orrery's: by the body it names.
    #[serde(default)]
    pub pins: std::collections::BTreeMap<String, String>,
    /// The size of the text in the editor, in points. Nothing, or a size out of range, is the usual size.
    #[serde(default)]
    pub edit_size: f32,
    /// Long lines in the editor run on, to be scrolled sideways, where they would be broken at the room's edge.
    #[serde(default)]
    pub no_wrap: bool,
    /// Misspelled words are not marked, where the platform has a checker (macOS and Windows).
    #[serde(default)]
    pub no_spell: bool,
    /// Timestamp token of the last dropped `/tree-job` warning already shown to the user.
    #[serde(default)]
    pub last_dropped_job: String,
    /// Whether the one-time legacy `%lattice` migration prompt has been permanently resolved on this ship.
    #[serde(default)]
    pub legacy_done: bool,
    /// Whether the Knowledge sidebar tag chips cloud is expanded (expanded by default).
    #[serde(default = "default_true")]
    pub know_tags_open: bool,
    /// Whether the Knowledge (agent memory) tab is shown in the sidebar even when empty.
    #[serde(default)]
    pub show_know: bool,
    /// Whether the experimental Forum button is shown in the ribbon.
    #[serde(default)]
    pub show_forum: bool,
    /// Whether Orrery integration is shown when `/apps/orrery` is installed but not yet used.
    #[serde(default)]
    pub show_orrery: bool,
    /// Optional local or custom Mapbox tile proxy URL (for example `http://127.0.0.1:8090/tile`
    /// or a template containing `{style}`, `{z}`, `{x}`, `{y}`). Kept on this computer.
    #[serde(default)]
    pub tile_proxy: String,
    /// The address of the ship these are kept for. Empty with no ship: the computer's own alone.
    #[serde(skip)]
    pub of: String,
    /// The name of that ship. Another ship that answers at the address later has its own.
    #[serde(skip)]
    pub ship: String,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            theme: String::new(),
            last: String::new(),
            recent: Vec::new(),
            stops: std::collections::BTreeMap::new(),
            used: Vec::new(),
            tabs: Vec::new(),
            tab: 0,
            split: String::new(),
            panes: Vec::new(),
            active_pane: 0,
            outside: Vec::new(),
            core_seen: Vec::new(),
            no_autosave: false,
            edit_rich: false,
            font: String::new(),
            read_font: String::new(),
            vim: false,
            auto_merge: true,
            zoom: 0,
            pub_ok: false,
            sort_desc: false,
            split_down: false,
            split_shares: Vec::new(),
            right_open: None,
            right_tab: String::new(),
            ai_model: String::new(),
            ai_no_doc: false,
            rail_expanded: false,
            marks_folded: Vec::new(),
            pages_turned: std::collections::BTreeSet::new(),
            know_turned: std::collections::BTreeSet::new(),
            worn: crate::theme::Worn::default(),
            html_plain: false,
            pins: std::collections::BTreeMap::new(),
            edit_size: 0.0,
            no_wrap: false,
            no_spell: false,
            last_dropped_job: String::new(),
            legacy_done: false,
            know_tags_open: true,
            show_know: false,
            show_forum: false,
            show_orrery: false,
            tile_proxy: String::new(),
            of: String::new(),
            ship: String::new(),
        }
    }
}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
impl Prefs {
    /// Where they are kept: a file for each ship at each address, and `prefs.json` for what is the
    /// computer's whichever ship is in front.
    fn path_for(of: &str, ship: &str) -> Option<std::path::PathBuf> {
        if of.is_empty() {
            return Some(session_path()?.with_file_name("prefs.json"));
        }
        ship_file("prefs", of, ship)
    }

    /// What is the computer's, not a ship's, taken from `from`: light or dark, the editor's font,
    /// vim keys, autosave, how HTML is shown, and how the tree and a split are laid out.
    pub fn take_device(&mut self, from: &Prefs) {
        (self.theme, self.font, self.vim, self.no_autosave) = (from.theme.clone(), from.font.clone(), from.vim, from.no_autosave);
        self.read_font = from.read_font.clone();
        self.edit_rich = from.edit_rich;
        (self.html_plain, self.sort_desc, self.split_down, self.rail_expanded) = (from.html_plain, from.sort_desc, from.split_down, from.rail_expanded);
        (self.edit_size, self.no_wrap, self.no_spell) = (from.edit_size, from.no_wrap, from.no_spell);
        (self.zoom, self.auto_merge, self.pub_ok) = (from.zoom, from.auto_merge, from.pub_ok);
        self.tile_proxy = from.tile_proxy.clone();
    }

    /// The kept preferences with no ship in front.
    pub fn load() -> Prefs {
        Prefs::load_for("", "")
    }

    /// The preferences for the ship named `ship` at `of`: its own (the last page, tabs, pins, the theme it wears),
    /// with the computer's laid over them. A ship with none of its own yet starts from what was
    /// kept before ships had their own, so the first ship keeps its tabs through the change.
    pub fn load_for(of: &str, ship: &str) -> Prefs {
        #[cfg(target_arch = "wasm32")]
        {
            let kept = web::storage().and_then(|st| st.get_item(web::PREFS).ok().flatten());
            let mut p: Prefs = kept.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
            (p.of, p.ship) = (of.to_owned(), ship.to_owned());
            p
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let read = |of: &str| Prefs::path_for(of, ship).and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str::<Prefs>(&t).ok());
            let device = read("");
            let mut p = if of.is_empty() { device.clone().unwrap_or_default() } else { read(of).or_else(|| device.clone()).unwrap_or_default() };
            if let (false, Some(d)) = (of.is_empty(), &device) {
                p.take_device(d);
            }
            (p.of, p.ship) = (of.to_owned(), ship.to_owned());
            p
        }
    }

    /// Keeps them. A failure is not worth a message: they are a convenience.
    pub fn save(&self) {
        // in a browser they are kept in its storage for this ship's address, under one name
        #[cfg(target_arch = "wasm32")]
        if let (Some(st), Ok(t)) = (web::storage(), serde_json::to_string(self)) {
            let _ = st.set_item(web::PREFS, &t);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let put = |of: &str, p: &Prefs| {
                if let (Some(path), Ok(t)) = (Prefs::path_for(of, &self.ship), serde_json::to_string(p)) {
                    // whole or not at all, and the owner's alone: they hold the names of pages lately read
                    let _ = write_private(&path, t.as_bytes());
                }
            };
            put(&self.of, self);
            // and the computer's part where every ship reads it: that alone, so a ship added later
            // does not start with another ship's tabs
            if !self.of.is_empty() {
                let mut device = Prefs::default();
                device.take_device(self);
                put("", &device);
            }
        }
    }

    /// Whether to draw dark, given what the system says.
    pub fn dark(&self, system: bool) -> bool {
        match self.theme.as_str() {
            "dark" => true,
            "light" => false,
            _ => system,
        }
    }

    /// Lets a page load what it has from other sites, from now on.
    pub fn allow_outside(&mut self, name: &str) {
        self.outside.retain(|n| n != name);
        self.outside.insert(0, name.to_owned());
        self.outside.truncate(500);
    }

    /// Notes a page as the newest of the recent ones, had open at `at`.
    pub fn opened(&mut self, name: &str, at: u64) {
        self.recent.retain(|n| n != name);
        self.recent.insert(0, name.to_owned());
        self.recent.truncate(10);
        self.stops.entry(name.to_owned()).or_default().at = at;
        self.stops.retain(|n, _| *n == self.last || self.recent.contains(n));
    }

    /// Notes where a page was left. Only one of the recent ones, and `false` when that says nothing new.
    pub fn stopped(&mut self, name: &str, stop: Stop) -> bool {
        if name != self.last && !self.recent.iter().any(|n| n == name) {
            return false;
        }
        let was = self.stops.entry(name.to_owned()).or_default();
        // a page is left many times over in a minute: each press of a tab is one
        let news = (&was.head, was.nth) != (&stop.head, stop.nth) || stop.at >= was.at + 30;
        if news {
            *was = stop;
        }
        news
    }

    /// The next theme in the round: system, dark, light.
    pub fn next_theme(&self) -> &'static str {
        match self.theme.as_str() {
            "dark" => "light",
            "light" => "system",
            _ => "dark",
        }
    }
}

/// Whether `name` is a path the ship takes as it is: parts of lowercase
/// letters, digits and `. _ ~ -`, none empty, `.` or `..`.
pub fn valid_name(name: &str) -> bool {
    name.split('/').all(|s| !s.is_empty() && s != "." && s != ".." && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._~-".contains(&b)))
}

/// What a typed name becomes: the path, and the names to show for the
/// parts of it that could not be kept as typed.
#[derive(Clone, Debug, PartialEq)]
pub struct RealName {
    pub name: String,
    /// The last part as typed, empty when the path keeps it.
    pub dname: String,
    /// Every part as typed, `/`-joined, with an empty entry for a part the
    /// path keeps. Empty when no part needs one.
    pub dnames: String,
}

/// Strips outer whitespace and slashes from a typed page or template path.
pub fn trim_name_path(typed: &str) -> &str {
    typed.trim_matches(|c: char| c.is_whitespace() || c == '/')
}

/// The web client's rule (`realName`): a valid path is used as it is and
/// gets no display name. Anything else is made lowercase, with each run of
/// other characters a hyphen, and the typed text is kept to show.
pub fn real_name(typed: &str) -> Option<RealName> {
    let t = trim_name_path(typed);
    if t.is_empty() {
        return None;
    }
    if valid_name(t) {
        return Some(RealName { name: t.to_owned(), dname: String::new(), dnames: String::new() });
    }
    // as the web client's slugSeg: each run of other characters is one hyphen
    // (a hyphen typed beside it stays), and hyphens and dots go from the ends
    let slug = |s: &str| {
        let (mut out, mut other) = (String::new(), false);
        for ch in s.to_lowercase().chars() {
            if ch.is_ascii_lowercase() || ch.is_ascii_digit() || "._~-".contains(ch) {
                out.push(ch);
                other = false;
            } else if !other {
                out.push('-');
                other = true;
            }
        }
        out.trim_matches(|c| c == '-' || c == '.').to_owned()
    };
    let segs: Vec<&str> = t.split('/').map(str::trim).filter(|s| !s.is_empty()).collect();
    if segs.is_empty() {
        return None;
    }
    let slugs: Vec<String> = segs.iter().map(|s| if valid_name(s) { (*s).to_owned() } else { slug(s) }).collect();
    let name = slugs.join("/");
    if !valid_name(&name) {
        return None;
    }
    let per: Vec<&str> = segs.iter().zip(&slugs).map(|(s, g)| if *s == g { "" } else { *s }).collect();
    let dnames = if per.iter().any(|p| !p.is_empty()) { per.join("/") } else { String::new() };
    Some(RealName { name, dname: per.last().copied().unwrap_or("").to_owned(), dnames })
}

/// Resolves a wikilink target string to its canonical `RealName`, or `None`
/// when it is not a page path (empty, leading/trailing slash, URL scheme, or
/// empty segment).
pub fn wiki_target(raw: &str) -> Option<RealName> {
    let t = raw.trim();
    if t.is_empty() || t.starts_with('/') || t.ends_with('/') || t.contains("://") {
        return None;
    }
    if valid_name(t) {
        return Some(RealName { name: t.to_owned(), dname: String::new(), dnames: String::new() });
    }
    if t.split('/').any(|s| s.trim().is_empty()) {
        return None;
    }
    real_name(t)
}

impl RealName {
    /// The query for the display names, as the web client sends them.
    fn query(&self) -> String {
        let mut q = String::new();
        if !self.dname.is_empty() {
            q.push_str(&format!("&dname={}", enc(&self.dname)));
        }
        if !self.dnames.is_empty() {
            q.push_str(&format!("&dnames={}", enc(&self.dnames)));
        }
        q
    }

    /// The names to show, by path: one for each part that needs one.
    pub fn shown(&self) -> Vec<(String, String)> {
        let parts: Vec<&str> = self.name.split('/').collect();
        self.dnames
            .split('/')
            .enumerate()
            .filter(|(i, d)| !d.is_empty() && *i < parts.len())
            .map(|(i, d)| (parts[..=i].join("/"), d.to_owned()))
            .collect()
    }
}

/// A ship address as typed, made into a base URL: a scheme added when
/// missing (http for localhost, https otherwise) and trailing slashes cut.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub fn base_url(typed: &str) -> String {
    let t = typed.trim().trim_end_matches('/');
    if t.contains("://") {
        return t.to_owned();
    }
    // this computer by its name or a 127 address, and nothing that only begins like one: `localhost.example.com` is another's, and gets no plain http
    let host = t.split(['/', ':']).next().unwrap_or(t);
    let local = host == "localhost" || (host.starts_with("127.") && host.split('.').count() == 4 && host.split('.').all(|p| p.parse::<u8>().is_ok()));
    format!("{}://{t}", if local { "http" } else { "https" })
}

/// A thread on a forum board, as the ship lists it. Its text comes only with the thread itself.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct ForumPost {
    pub id: u64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub created: String,
    #[serde(default)]
    pub link: Option<String>,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub up: u64,
    #[serde(default)]
    pub down: u64,
    #[serde(default)]
    pub comments: u64,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub tags: Vec<String>,
    /// When it was last posted to or commented on.
    #[serde(default)]
    pub active: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct ForumComment {
    pub id: u64,
    #[serde(default)]
    pub parent: Option<u64>,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub created: String,
    #[serde(default)]
    pub body: String,
    /// The points it was given and those taken from it. None from a ship that does not send them (before desk 140).
    #[serde(default)]
    pub up: Option<u64>,
    #[serde(default)]
    pub down: Option<u64>,
}

/// A board: what it is called, and its threads, newest first, a hundred to a page.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Board {
    pub board: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub public: bool,
    #[serde(default)]
    pub count: u64,
    #[serde(default)]
    pub posts: Vec<ForumPost>,
    /// The text the board keeps beside its threads. A ship that does not send it (before desk 140) has it
    /// on the moderation page of its own boards, where `forum_board` then reads it.
    #[serde(default)]
    pub sidebar: String,
    /// This ship's own role on the board, as the board's ship works it out: `mod`, `poster` or `reader`.
    /// None from a ship that does not send it.
    #[serde(default)]
    pub role: Option<String>,
    /// Which hundred of the threads this is, from 1. None from a ship that sends only the newest hundred.
    #[serde(default)]
    pub page: Option<u64>,
}

/// One thread with its text and its comments, oldest first.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Thread {
    pub board: String,
    #[serde(default)]
    pub title: String,
    pub post: ForumPost,
    #[serde(default)]
    pub comments: Vec<ForumComment>,
    /// This ship's own role on the thread's board, when the ship sends it.
    #[serde(default)]
    pub role: Option<String>,
}

/// The names of the boards the forum's own index page links to, in its
/// order. The ship has no list of boards but that page: each is a link
/// to `/apps/lattice/forum/<name>`, and a name is a term.
pub fn board_names(index_html: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in index_html.split("href=\"/apps/lattice/forum/").skip(1) {
        let name = &part[..part.find('"').unwrap_or(0)];
        let term = name.starts_with(|c: char| c.is_ascii_lowercase()) && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if term && !out.iter().any(|n| n == name) {
            out.push(name.to_owned());
        }
    }
    out
}

/// A thread's comments in the order they are read, each with how deep
/// it sits: a reply under what it answers, oldest first at every level.
/// One whose parent is not there, or that would nest without end, is
/// read at the top.
pub fn comment_order(comments: &[ForumComment]) -> Vec<(usize, &ForumComment)> {
    // each comment's answers, found once: looked for through the whole thread for each comment, a long thread held the window at every key
    let ids: std::collections::HashSet<u64> = comments.iter().map(|c| c.id).collect();
    let mut under: std::collections::HashMap<u64, Vec<&ForumComment>> = std::collections::HashMap::new();
    for c in comments {
        if let Some(p) = c.parent.filter(|p| *p != c.id) {
            under.entry(p).or_default().push(c);
        }
    }
    let mut out = Vec::with_capacity(comments.len());
    let mut visited: std::collections::HashSet<u64> = std::collections::HashSet::with_capacity(comments.len());
    let mut stack: Vec<(usize, &ForumComment)> = comments.iter().filter(|c| c.parent.is_none_or(|p| !ids.contains(&p) || p == c.id)).rev().map(|c| (0, c)).collect();
    while let Some((depth, c)) = stack.pop() {
        if !visited.insert(c.id) {
            continue;
        }
        out.push((depth, c));
        if let Some(kids) = under.get(&c.id) {
            stack.extend(kids.iter().rev().filter(|k| !visited.contains(&k.id)).map(|k| (depth + 1, *k)));
        }
    }
    // what a loop of parents left out is still read
    for c in comments {
        if visited.insert(c.id) {
            out.push((0, c));
        }
    }
    out
}

/// The refusals on the ship's page of them: for each, why a post was
/// refused, and the board and how long ago, as the page words them.
/// The ship gives these only as that page, each a row holding a `ti`
/// span and a `me` span (`render-notes` in `lattice-forum-render.hoon`).
pub fn refusal_notes(page: &str) -> Vec<(String, String)> {
    // the text of the first span of a class in a row, with its marks let go and its characters read
    let span = |row: &str, class: &str| {
        let open = format!("<span class=\"{class}\">");
        let from = row.find(&open)? + open.len();
        let inner = &row[from..from + row[from..].find("</span>")?];
        let mut text = String::new();
        let mut rest = inner;
        while let Some(lt) = rest.find('<') {
            text.push_str(&rest[..lt]);
            rest = rest[lt..].find('>').map_or("", |gt| &rest[lt + gt + 1..]);
        }
        text.push_str(rest);
        Some(crate::html::decode(&text))
    };
    page.split("<div class=\"rw\">").skip(1).filter_map(|row| Some((span(row, "ti")?, span(row, "me")?))).collect()
}

/// What the ship's moderation page says of a board. The ship gives
/// these nowhere else: the roles ships hold, the board's sidebar text,
/// its pruning and whether comets may post are read from the forms of
/// `render-mod` in `lattice-forum-render.hoon`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BoardMod {
    /// What a ship with no role of its own may do, as the page words it: `reader`, `poster` or `moderator`.
    pub default_role: String,
    pub public: bool,
    /// Whether comets may post. `None` on a private board, where they never may.
    pub comets: Option<bool>,
    pub sidebar: String,
    /// Whether old threads with a low score are deleted, and the score and the days the form holds.
    pub prune: bool,
    pub min_score: u64,
    pub after_days: u64,
    /// Each ship with a role of its own, and the role as the page words it.
    pub roles: Vec<(String, String)>,
}

/// Reads the moderation page. `None` for a page that is not one.
pub fn board_mod(page: &str) -> Option<BoardMod> {
    fn between<'a>(s: &'a str, a: &str, b: &str) -> Option<&'a str> {
        let from = s.find(a)? + a.len();
        Some(&s[from..from + s[from..].find(b)?])
    }
    let text = |s: &str| crate::html::decode(s);
    let default_role = text(between(page, "Default role: ", "<")?);
    let num = |name: &str| between(page, &format!("name=\"{name}\" value=\""), "\"").and_then(|n| n.parse().ok());
    let roles = between(page, "<table class=\"mod\">", "</table>").map_or_else(Vec::new, |t| t.split("<tr><td>").skip(1).filter_map(|row| Some((text(&row[..row.find("</td>")?]), text(between(row, "</td><td>", "</td>")?)))).collect());
    Some(BoardMod {
        default_role,
        public: page.contains("This board is currently public."),
        comets: if page.contains("Comets may post on this board.") { Some(true) } else if page.contains("Comets may not post on this board.") { Some(false) } else { None },
        sidebar: between(page, "<textarea name=\"sidebar\"", "</textarea>").and_then(|t| t.split_once('>')).map(|(_, t)| text(t)).unwrap_or_default(),
        prune: between(page, "name=\"prune-enabled\"", ">").is_some_and(|t| t.contains("checked")),
        min_score: num("min-score").unwrap_or(2),
        after_days: num("after-days").unwrap_or(7),
        roles,
    })
}

/// The pruning typed, as the ship takes it: a least score, and a count of days that is one or more.
pub fn prune_rule(score: &str, days: &str) -> Result<(u64, u64), String> {
    let score = score.trim().parse::<u64>().map_err(|_| "the least score is a whole number, 0 or more".to_owned())?;
    match days.trim().parse::<u64>() {
        Ok(d) if d >= 1 => Ok((score, d)),
        _ => Err("the days are a whole number, 1 or more".into()),
    }
}

/// A board as typed by its address, and the thread when the address
/// names one: `urb://~ship/forum/board`, with or without `urb://` and
/// `forum/`, and a thread's number after. A board on another ship is
/// kept as `~ship/board`, and one on `own` as its bare name, which is
/// how every forum call here tells whose board it is.
pub fn board_key(typed: &str, own: &str) -> Result<(String, Option<u64>), String> {
    let why = || "a board's address is urb://~ship/forum/board".to_owned();
    let t = typed.trim().trim_start_matches("urb://").trim_end_matches('/');
    let mut parts: Vec<&str> = t.split('/').collect();
    if parts.len() >= 2 && parts[1] == "forum" {
        parts.remove(1);
    }
    let parse_post = |post: &str| -> Option<u64> {
        if post.is_empty() || !post.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
            return None;
        }
        if post.starts_with('.') || post.ends_with('.') || post.contains("..") {
            return None;
        }
        let digits: String = post.chars().filter(|c| c.is_ascii_digit()).collect();
        if digits.is_empty() {
            return None;
        }
        digits.parse::<u64>().ok()
    };
    let (ship, name, post) = match parts[..] {
        [ship, name] => (ship, name, None),
        [ship, name, post] => (ship, name, Some(parse_post(post).ok_or_else(why)?)),
        _ => return Err(why()),
    };
    let ship = ship_name(ship).filter(|_| ship.starts_with('~')).ok_or_else(why)?;
    let term = name.starts_with(|c: char| c.is_ascii_lowercase()) && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if !term {
        return Err(why());
    }
    Ok((if ship == own { name.to_owned() } else { format!("{ship}/{name}") }, post))
}

/// The tags typed for a thread, as the ship takes them: five at most,
/// each lowercase letters, digits and dashes, starting with a letter,
/// twenty-four characters at most. Commas or spaces part them, and a
/// leading `#` is let go. What is not a tag is said, as the web
/// client's form says it before posting.
pub fn forum_tags(typed: &str) -> Result<Vec<String>, String> {
    let mut out: Vec<String> = Vec::new();
    for t in typed.split(|c: char| c == ',' || c.is_whitespace()).map(|t| t.trim_start_matches('#')).filter(|t| !t.is_empty()) {
        let ok = t.len() <= 24 && t.starts_with(|c: char| c.is_ascii_lowercase()) && t.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if !ok {
            return Err(format!("{t} is not a tag: lowercase letters, digits and dashes, starting with a letter, 24 characters at most"));
        }
        if !out.iter().any(|x| x == t) {
            out.push(t.to_owned());
        }
    }
    if out.len() > 5 {
        return Err("a thread carries five tags at most".into());
    }
    Ok(out)
}

/// Appends `param` to `path` after stripping any `#fragment`, using `&` if a query already exists.
fn append_query_param(path: &str, param: &str) -> String {
    let base = path.split('#').next().unwrap_or(path);
    let sep = if base.contains('?') { '&' } else { '?' };
    format!("{base}{sep}{param}")
}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
impl Conn {
    /// The ship's name, from its session cookie (`urbauth-~zod=..`).
    pub fn ship(&self) -> &str {
        self.cookie.split('=').next().and_then(|n| n.strip_prefix("urbauth-")).unwrap_or("ship")
    }

    /// The session to open with: the environment's, else the one saved by
    /// the last login.
    pub fn load() -> Option<Conn> {
        #[cfg(target_arch = "wasm32")]
        return web::session();
        #[cfg(not(target_arch = "wasm32"))]
        Conn::load_kept()
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn load_kept() -> Option<Conn> {
        if let Some(c) = Conn::from_env() {
            return Some(c);
        }
        // the ship in front among those signed in, unless its session has ended
        let all = crate::accounts::load_at(session_path()?.parent()?, now_secs());
        all.front().filter(|a| !a.expired).map(|a| Conn { url: a.url.clone(), cookie: a.cookie.clone() })
    }

    /// Keeps the tree with every page's text, to read when the ship does not answer. In a file only its owner reads, written whole or not at all.
    pub fn keep_tree(&self, nodes: Vec<Node>) -> Result<(), String> {
        #[cfg(target_arch = "wasm32")]
        {
            let now = since_epoch().map_or(0, |d| d.as_secs());
            let encoded = encode_web_kept(nodes, now)?;
            web::kv_set(&web_storage_key("kept", &self.url, ""), &encoded)
        }
        #[cfg(not(target_arch = "wasm32"))]
        keep_at(&kept_path(&self.url, self.ship()).ok_or("no home directory")?, nodes)
    }

    /// Sends one save that waited (`docs/offline-edits.md`). A page made here
    /// goes as a new page, which the ship refuses when the name was taken
    /// meanwhile: taken by this same text, it is done. An edit goes with the
    /// revision it was written over and is applied either way, the ship
    /// keeping what it replaced when that had changed. A text refused for
    /// good is kept as a page of its own before it leaves the queue.
    pub fn send_queued(&self, name: &str, q: &Queued) -> Sent {
        let body = if q.body.is_empty() { "\n" } else { q.body.as_str() };
        let know = queued_know(name);
        let kind = if know.is_some() { "md" } else { q.kind.as_str() };
        let save = |name: &str, how: &str| self.call("POST", &format!("page-save?name={}&type={}&by=rune{how}", enc(name), enc(kind)), Some(body));
        // a memory is written as any save of one is: the last write wins, and there is nothing to flag
        let tried = match know {
            Some(key) => self.know_save(&format!("/{key}"), body).map(|()| "{}".to_owned()),
            None if q.is_new => {
                let dq = if q.dname.is_empty() && q.dnames.is_empty() {
                    String::new()
                } else {
                    RealName { name: name.to_owned(), dname: q.dname.clone(), dnames: q.dnames.clone() }.query()
                };
                save(name, &format!("&new=1{dq}"))
            }
            None => save(name, &q.base.map_or(String::new(), |b| format!("&base={b}"))),
        };
        let why = match tried {
            Ok(_) if know.is_some() => return Sent::Done { rev: 0, kept: None },
            Ok(text) => {
                return match serde_json::from_str::<Saved>(&text) {
                    Ok(a) => Sent::Done { rev: self.rev_after(name, body, a.rev), kept: (a.conflicted && !a.kept.is_empty()).then_some(a.kept) },
                    Err(e) => Sent::Stop(format!("200: the ship's answer was not read: {e}")),
                }
            }
            // a 403 is the ship refusing this page for good (a link shared to read) unless the session itself is turned away. The two are told apart below: the text is kept aside only if the ship takes that save, and a session turned away is refused that too, so the save stays waiting
            Err(e) if !replay_drop(&e) && !e.starts_with("403") => return Sent::Stop(e),
            Err(e) => e,
        };
        // the name taken by this very text is an earlier try of this save that landed after all
        if q.is_new && why.starts_with("409") {
            match self.page(name) {
                Ok(there) if there.body == body => return Sent::Done { rev: there.rev, kept: None },
                Err(e) if gone(&e) => return Sent::Stop(e),
                _ => {}
            }
        }
        let stamp = std::process::Command::new("date").arg("+%Y%m%d-%H%M%S").output().ok().and_then(|o| String::from_utf8(o.stdout).ok()).map(|s| s.trim().to_owned()).filter(|s| s.len() == 15);
        let stamp = stamp.unwrap_or_else(|| crate::api::since_epoch().map_or(0, |d| d.as_secs()).to_string());
        let base = aside_name(if know.is_some() { "memory" } else if q.is_new { "create" } else { "edit" }, know.unwrap_or(name), &stamp);
        // never over a kept copy: the first of the name, -2, -3 that is free
        for i in 1..30 {
            let alt = if i > 1 { format!("{base}-{i}") } else { base.clone() };
            match save(&alt, "&new=1") {
                Ok(_) => return Sent::Aside(alt, why),
                Err(e) if e.starts_with("409") => {}
                Err(e) => return Sent::Stop(format!("{why}, and its text could not be kept aside: {e}")),
            }
        }
        Sent::Stop(why)
    }

    /// The deletes and moves that wait for this ship, in the order they were made.
    pub fn ops(&self) -> Vec<QueuedOp> {
        #[cfg(target_arch = "wasm32")]
        {
            web::kv_get(&web_storage_key("ops", &self.url, ""))
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default()
        }
        #[cfg(not(target_arch = "wasm32"))]
        ops_path(&self.url, self.ship()).and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn store_ops(&self, ops: &[QueuedOp]) -> Result<(), String> {
        #[cfg(target_arch = "wasm32")]
        {
            let json = serde_json::to_string(ops).map_err(|e| e.to_string())?;
            web::kv_set(&web_storage_key("ops", &self.url, ""), &json)
        }
        #[cfg(not(target_arch = "wasm32"))]
        write_private(&ops_path(&self.url, self.ship()).ok_or("no home directory")?, &serde_json::to_vec(ops).map_err(|e| e.to_string())?)
    }

    /// Sends one delete, move or new folder that waited, as it would have gone at the time.
    pub fn send_op(&self, op: &QueuedOp) -> Result<(), String> {
        match op {
            QueuedOp::Del(name) => self.delete_tree(name),
            QueuedOp::DelPage(name) => self.delete(name),
            QueuedOp::Move { from, to, dname, dnames } => self.rename_as(from, &RealName { name: to.clone(), dname: dname.clone(), dnames: dnames.clone() }).map(drop),
            QueuedOp::NewFolder { path, dname, dnames } => self.folder_new(&RealName { name: path.clone(), dname: dname.clone(), dnames: dnames.clone() }),
        }
    }

    /// The OpenSCAD runtime the ship keeps for browsers.
    pub fn scad_status(&self) -> Result<ScadStatus, String> {
        serde_json::from_str(&self.call("GET", "scad-status", None)?).map_err(|e| e.to_string())
    }

    /// Starts the ship fetching the runtime (`install`), or drops it. The install runs on: its state is read with `scad_status`.
    pub fn scad_runtime(&self, install: bool) -> Result<(), String> {
        self.call("POST", if install { "scad-install" } else { "scad-uninstall" }, Some("")).map(drop)
    }

    /// URL of one installed OpenSCAD runtime asset on this ship (`/apps/lattice/scad/<name>?h=<hash>`).
    pub fn scad_file_url(&self, name: &str, hash: Option<&str>) -> String {
        let base = format!("{}/apps/lattice/scad/{}", self.url.trim_end_matches('/'), enc(name));
        match hash.filter(|h| !h.is_empty()) {
            Some(h) => format!("{base}?h={}", enc(h)),
            None => base,
        }
    }

    /// Fetches one installed OpenSCAD runtime file from `/apps/lattice/scad/<name>`,
    /// verifies its SHA-256 against `expected_sha` when provided, and gunzips it
    /// when served with gzip encoding or gzip magic bytes.
    pub fn scad_file(&self, name: &str, expected_sha: Option<&str>) -> Result<Vec<u8>, String> {
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (name, expected_sha);
            Err("browser build loads OpenSCAD runtime via Web Worker".into())
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            const MAX_WIRE: u64 = 16 * 1024 * 1024;
            const MAX_RAW: u64 = 32 * 1024 * 1024;
            let url = self.scad_file_url(name, expected_sha);
            let res = ship_agent()
                .get(&url)
                .timeout(Duration::from_secs(60))
                .set("cookie", &self.cookie)
                .call()
                .map_err(|e| match e {
                    ureq::Error::Status(code, _) => format!("{name}: HTTP {code}"),
                    e => format!("{name}: {e}"),
                })?;
            if (300..400).contains(&res.status()) {
                return Err(format!("{name}: HTTP {}", res.status()));
            }
            let gzipped = res.header("content-encoding").is_some_and(|v| v.eq_ignore_ascii_case("gzip"));
            let mut wire = Vec::new();
            std::io::Read::read_to_end(&mut std::io::Read::take(res.into_reader(), MAX_WIRE + 1), &mut wire).map_err(|e| format!("{name}: {e}"))?;
            if wire.len() as u64 > MAX_WIRE {
                return Err(format!("{name}: exceeds 16 MB download limit"));
            }
            if let Some(want) = expected_sha {
                if want.is_empty() {
                    return Err(format!("{name}: missing SHA-256 pin"));
                }
                let got = sha256_hex(&wire);
                if got != want {
                    return Err(format!("{name}: SHA-256 mismatch (expected {want}, got {got})"));
                }
            }
            if gzipped || wire.starts_with(&[0x1f, 0x8b]) {
                let mut dec = flate2::read::GzDecoder::new(wire.as_slice());
                let mut out = Vec::new();
                std::io::Read::read_to_end(&mut std::io::Read::take(&mut dec, MAX_RAW + 1), &mut out).map_err(|e| format!("{name}: gunzip failed: {e}"))?;
                if out.len() as u64 > MAX_RAW {
                    return Err(format!("{name}: exceeds 32 MB uncompressed limit"));
                }
                Ok(out)
            } else {
                Ok(wire)
            }
        }
    }

    /// Whether %obelisk is installed and the Commons mirror on.
    pub fn obelisk(&self) -> Result<Obelisk, String> {
        serde_json::from_str(&self.call("GET", "obelisk-status", None)?).map_err(|e| e.to_string())
    }

    /// Turns the Commons mirror on or off. Off deletes the copy it made.
    pub fn mirror(&self, on: bool) -> Result<(), String> {
        self.call("POST", &format!("mirror-config?enabled={on}"), Some("")).map(drop)
    }

    /// Asks the ship to install %obelisk from the ship that publishes it. It answers at once: `obelisk` says when it is there.
    pub fn obelisk_install(&self) -> Result<(), String> {
        self.call("POST", "obelisk-install", Some("")).map(drop)
    }

    /// Rebuilds the search index from the pages and memories as they are. The ship answers when it is done.
    pub fn reindex(&self) -> Result<(), String> {
        self.call_in(120, "POST", "search-reindex", Some("")).map(drop)
    }

    /// One request to the ship's %mcp, answering its result. It answers as a stream of one event even for one reply, and refuses a request that does not say it accepts one.
    fn mcp_rpc(&self, method: &str, params: serde_json::Value) -> Result<serde_json::Value, String> {
        let body = serde_json::json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }).to_string();
        #[cfg(not(target_arch = "wasm32"))]
        let text = {
            match ship_agent().post(&format!("{}/mcp", self.url)).timeout(Duration::from_secs(120)).set("cookie", &self.cookie).set("content-type", "application/json").set("accept", "application/json, text/event-stream").send_string(&body) {
                Ok(r) if r.status() == 200 => r.into_string().map_err(|e| e.to_string())?,
                Ok(r) => return Err(format!("{}: this ship has no %mcp", r.status())),
                Err(ureq::Error::Status(code, _)) => return Err(format!("{code}: %mcp did not take that")),
                Err(e) => return Err(e.to_string()),
            }
        };
        #[cfg(target_arch = "wasm32")]
        let text = match web::request("POST", &format!("{}/mcp", self.url), Some("application/json"), Some("application/json, text/event-stream"), Some(&body))? {
            (200, t) => t,
            (code, _) => return Err(format!("{code}: this ship has no %mcp")),
        };
        let frame = text.lines().find_map(|l| l.strip_prefix("data: ")).unwrap_or(text.trim());
        let v: serde_json::Value = serde_json::from_str(frame).map_err(|e| format!("bad reply from %mcp: {e}"))?;
        match v.get("error") {
            Some(e) => Err(format!("%mcp: {e}")),
            None => Ok(v.get("result").cloned().unwrap_or(serde_json::Value::Null)),
        }
    }

    /// What of lattice's software the ship has. An error when the ship could not be asked at all, which is not the same as having nothing.
    pub fn stack(&self) -> Result<Stack, String> {
        #[cfg(not(target_arch = "wasm32"))]
        let status = |path: &str| match ship_agent().get(&format!("{}{path}", self.url)).timeout(Duration::from_secs(20)).set("cookie", &self.cookie).call() {
            Ok(r) => Ok(r.status()),
            Err(ureq::Error::Status(code, _)) => Ok(code),
            Err(e) => Err(e.to_string()),
        };
        #[cfg(target_arch = "wasm32")]
        let status = |path: &str| web::request("GET", &format!("{}{path}", self.url), None, None, None).map(|(code, _)| code);
        let grubbery = bound(status("/grubbery/api/tree")?);
        let lattice = status("/apps/lattice").is_ok_and(bound);
        // a real handshake, not only an answer: a refusal would otherwise read as %mcp being there
        let hello = serde_json::json!({ "protocolVersion": "2024-11-05", "capabilities": {}, "clientInfo": { "name": "lattice-rune", "version": env!("CARGO_PKG_VERSION") } });
        let mcp = self.mcp_rpc("initialize", hello).ok().and_then(|r| r["serverInfo"]["name"].as_str().map(str::to_owned));
        Ok(Stack { mcp, grubbery, lattice })
    }

    /// Asks the ship, through its %mcp, to install %grubbery from the ship that publishes it.
    /// Returns any dojo output lines reported by the MCP call. The desk arrives over minutes.
    pub fn install_grubbery(&self, from: &str) -> Result<Vec<String>, String> {
        let r = self.mcp_rpc("tools/call", serde_json::json!({ "name": "mcp/install-app", "arguments": { "ship": from, "desk": "grubbery" } }))?;
        if r["isError"].as_bool() == Some(true) {
            return Err(format!("%mcp could not install it: {}", r["content"]));
        }
        let lines = r
            .get("structuredContent")
            .and_then(|s| s.get("dojo-output"))
            .and_then(|s| s.as_str())
            .map(|out| out.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_owned).collect())
            .unwrap_or_default();
        Ok(lines)
    }

    /// Where this ship's lattice lives in its tree, which the change stream's address is under.
    pub fn lat_base(&self) -> Result<String, String> {
        let v: serde_json::Value = serde_json::from_str(&self.call("GET", "streams", None)?).map_err(|e| e.to_string())?;
        v["base"].as_str().filter(|b| !b.is_empty()).map(str::to_owned).ok_or_else(|| "the ship named no base".into())
    }

    /// Says where this window is on a page: reading, or editing in a
    /// block, or gone (`mode`). Sent when that changes, never on a timer. `client` tells this window from another
    /// of the ship's. Nothing is written on the ship for it.
    pub fn here_say(&self, page: &str, client: &str, block: &str, mode: &str) -> Result<(), String> {
        self.call_in(15, "POST", &format!("presence?page={}&client={}&block={}&mode={}", enc(page), enc(client), enc(block), enc(mode)), Some("")).map(drop)
    }

    /// Holds an SSE stream of the ship's open and gives each event's
    /// name and data to `on`, until the stream ends or `on` answers
    /// false. `on` is also given an event with no name after every read
    /// that brought none, so a listener that has been told to stop need
    /// not wait for news to hear it. A read that hears nothing for
    /// `quiet` seconds is a dead stream. An error starts with the status
    /// the ship refused with.
    #[cfg(not(target_arch = "wasm32"))]
    fn sse(&self, url: &str, quiet: u64, mut on: impl FnMut(&str, &str) -> bool) -> Result<(), String> {
        use std::io::Read;
        // no limit on the whole request: the stream is held open. Redirects are never followed so expired 307 redirects to /~/login are caught
        let resp = match sse_agent(quiet).get(url).set("cookie", &self.cookie).set("accept", "text/event-stream").call() {
            Ok(r) if (300..400).contains(&r.status()) => {
                let loc = r.header("location").unwrap_or("");
                return Err(format!("{}: redirect{}", r.status(), if loc.is_empty() { String::new() } else { format!(" to {loc}") }));
            }
            Ok(r) => r,
            Err(ureq::Error::Status(code, _)) => return Err(format!("{code}: no stream")),
            Err(e) => return Err(e.to_string()),
        };
        let (mut rd, mut buf, mut chunk) = (resp.into_reader(), Vec::<u8>::new(), [0u8; 4096]);
        loop {
            let n = match rd.read(&mut chunk) {
                Ok(0) => return Ok(()),
                Err(e) => return Err(e.to_string()),
                Ok(n) => n,
            };
            push_sse_bytes(&mut buf, &chunk[..n]);
            let events = sse_events_bytes(&mut buf);
            // an event that never ends is not kept for ever
            if buf.len() > SSE_MOST {
                return Err("the stream sent an event too long to keep".into());
            }
            if events.is_empty() && !on("", "") {
                return Ok(());
            }
            for (name, data) in events {
                if !on(&name, &data) {
                    return Ok(());
                }
            }
        }
    }

    /// Listens to who is on a page until the stream ends, giving each
    /// table to `on`. Holding the stream open is what puts this window,
    /// `client`, on the page. The ship drops one that does not say where
    /// it is (`here_say`) for two and a half minutes.
    /// `on` is given None when the ship wrote and there was no table, so
    /// it can stop the listening without waiting for one. An error that
    /// starts with 404 is a ship with no such stream.
    // ponytail: no presence in the browser build, as with the change stream. A stream read as the page runs is the step up
    pub fn here_stream(&self, page: &str, client: &str, mut on: impl FnMut(Option<crate::here::Table>) -> bool) -> Result<(), String> {
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (page, client, &mut on);
            Err("no stream in the browser build".into())
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            // the ship writes a comment every 30 seconds: a minute with nothing is a dead stream
            let url = format!("{}/apps/lattice/presence-stream?page={}&client={}", self.url, enc(page), enc(client));
            self.sse(&url, 60, |name, data| on(if name == "here" { crate::here::table(data) } else { None }))
        }
    }

    /// Listens to the ship's change stream until it ends, giving each event to `on`. Answers whether the stream was registered, and whether a change came after that. `on` answering false stops the listening.
    #[cfg(test)]
    pub fn beacon_stream(&self, base: &str, on: impl FnMut(Beacon) -> bool) -> Result<(bool, bool), String> {
        self.beacon_stream_while(base, || true, on)
    }

    /// As `beacon_stream`, asked at every word from the ship whether to go on: a listener told to stop need not wait for news, or for the stream's end, to hear it.
    pub fn beacon_stream_while(&self, base: &str, keep: impl Fn() -> bool, mut on: impl FnMut(Beacon) -> bool) -> Result<(bool, bool), String> {
        #[cfg(target_arch = "wasm32")]
        {
            // ponytail: a stream cannot be waited for on the page's one thread. The tree is read again on a timer, as it is without a stream
            let _ = (base, &keep, &mut on);
            Err("no stream in the browser build".into())
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            // a read that hears nothing for two minutes is a dead one, since the ship ends each stream itself after about eighty seconds
            let (mut registered, mut bumped) = (false, false);
            let res = self.sse(&format!("{}/grubbery/api/keep{base}/beacon/rev", self.url), 120, |name, data| {
                let Some(ev) = beacon_of(name, data) else { return keep() };
                match &ev {
                    Beacon::Rev { old: true, .. } => registered = true,
                    Beacon::Rev { old: false, .. } => bumped = true,
                    _ => {}
                }
                on(ev)
            });
            match res {
                Ok(()) => Ok((registered, bumped)),
                Err(_) if registered => Ok((registered, bumped)),
                Err(e) => Err(e),
            }
        }
    }

    /// What stands at a `urb://` address: a page, a folder, a board, a file. The ship waits on another ship for one of its.
    pub fn urb_read(&self, url: &str) -> Result<Urb, String> {
        urb_parse(&self.call_in(90, "GET", &format!("urb-read?url={}", enc(url)), None)?)
    }

    /// Followed peer folders (`GET /apps/lattice/folder-follows`).
    pub fn folder_follows(&self) -> Result<Vec<crate::follow::Fold>, String> {
        let text = self.call("GET", "folder-follows", None)?;
        serde_json::from_str(&text).map_err(|e| e.to_string())
    }

    /// Follow a peer's shared folder (`POST /apps/lattice/folder-follow`).
    pub fn folder_follow(&self, host: &str, path: &str) -> Result<(), String> {
        self.call_in(60, "POST", &format!("folder-follow?host={}&path={}", enc(host), enc(path)), Some("")).map(drop)
    }

    /// Unfollow a peer's shared folder (`POST /apps/lattice/folder-unfollow`).
    pub fn folder_unfollow(&self, host: &str, path: &str) -> Result<(), String> {
        self.call("POST", &format!("folder-unfollow?host={}&path={}", enc(host), enc(path)), Some("")).map(drop)
    }

    /// Re-read one followed folder or all followed folders (`POST /apps/lattice/folder-check`).
    pub fn folder_check(&self, host: Option<&str>, path: Option<&str>) -> Result<(), String> {
        let route = match (host, path) {
            (Some(h), Some(p)) => format!("folder-check?host={}&path={}", enc(h), enc(p)),
            _ => "folder-check".to_owned(),
        };
        self.call_in(60, "POST", &route, Some("")).map(drop)
    }

    /// Mark a page inside a followed folder as seen (`POST /apps/lattice/folder-seen`).
    pub fn folder_seen(&self, host: &str, path: &str, key: &str) -> Result<(), String> {
        self.call("POST", &format!("folder-seen?host={}&path={}&key={}", enc(host), enc(path), enc(key)), Some("")).map(drop)
    }

    /// Whether `/apps/orrery` is installed and enabled on this ship.
    /// Checks `/apps/lattice/orrery-status` first so an uninstalled or unused
    /// orrery stays hidden for new users without probing `/apps/orrery`, unless
    /// `show_orrery` opts in for an installed but unused instance. On older
    /// desks without `orrery-status`, falls back to `/apps/orrery/api/version`
    /// and requires a 200 JSON object (never an HTML fallback or login redirect).
    pub fn orrery_present(&self, show_orrery: bool) -> bool {
        let status_url = format!("{}/apps/lattice/orrery-status", self.url);
        if let Some((installed, used)) = self.get_orrery_status(&status_url)
            && !orrery_status_allows(installed, used, show_orrery)
        {
            return false;
        }
        let full = format!("{}/apps/orrery/api/version", self.url);
        #[cfg(target_arch = "wasm32")]
        {
            web::request("GET", &full, None, None, None).is_ok_and(|(code, body)| code == 200 && is_json_object(&body))
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            ship_agent()
                .get(&full)
                .timeout(Duration::from_secs(10))
                .set("cookie", &self.cookie)
                .call()
                .is_ok_and(|r| r.status() == 200 && read_text(r, ANSWER_LIMIT).is_ok_and(|b| is_json_object(&b)))
        }
    }

    fn get_orrery_status(&self, full: &str) -> Option<(bool, bool)> {
        #[cfg(target_arch = "wasm32")]
        let body = web::request("GET", full, None, None, None).ok().and_then(|(code, b)| (code == 200).then_some(b))?;
        #[cfg(not(target_arch = "wasm32"))]
        let body = ship_agent()
            .get(full)
            .timeout(Duration::from_secs(10))
            .set("cookie", &self.cookie)
            .call()
            .ok()
            .and_then(|r| (r.status() == 200).then(|| read_text(r, ANSWER_LIMIT).ok()).flatten())?;
        parse_orrery_status(&body)
    }

    /// A page's status in orrery (`GET /apps/orrery/api/follow?path=...`).
    /// Returns `Err` on transport, non-200 HTTP, or JSON parse failures so callers
    /// do not cache transient errors as `Status::None` or abort active polling.
    pub fn orrery_status(&self, path: &str) -> Result<crate::orrery::Status, String> {
        let full = format!("{}/apps/orrery/api/follow?path={}", self.url, enc(path));
        #[cfg(target_arch = "wasm32")]
        let text = match web::request("GET", &full, None, None, None) {
            Ok((200, t)) => t,
            Ok((code, _)) => return Err(format!("orrery status returned HTTP {code}")),
            Err(e) => return Err(e),
        };
        #[cfg(not(target_arch = "wasm32"))]
        let text = match ship_agent().get(&full).timeout(Duration::from_secs(15)).set("cookie", &self.cookie).call() {
            Ok(r) if r.status() == 200 => read_text(r, ANSWER_LIMIT)?,
            Ok(r) => return Err(format!("orrery status returned HTTP {}", r.status())),
            Err(ureq::Error::Status(code, _)) => return Err(format!("orrery status returned HTTP {code}")),
            Err(e) => return Err(e.to_string()),
        };
        let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("invalid orrery status JSON: {e}"))?;
        Ok(crate::orrery::parse_status(&v))
    }

    /// Sends a page to orrery (`POST /apps/orrery/api/follow`), then reads back its status.
    pub fn orrery_send(&self, path: &str, title: &str, text: &str) -> crate::orrery::Status {
        let full = format!("{}/apps/orrery/api/follow", self.url);
        let payload = serde_json::json!({
            "path": path,
            "title": title,
            "text": text,
            "links": crate::orrery::links(text, path),
        })
        .to_string();
        #[cfg(target_arch = "wasm32")]
        let res = web::request("POST", &full, Some("application/json"), None, Some(&payload));
        #[cfg(not(target_arch = "wasm32"))]
        let res: Result<(u16, String), String> = match ship_agent()
            .post(&full)
            .timeout(Duration::from_secs(30))
            .set("cookie", &self.cookie)
            .set("content-type", "application/json")
            .send_string(&payload)
        {
            Ok(r) => {
                let code = r.status();
                Ok((code, read_text(r, ANSWER_LIMIT).unwrap_or_default()))
            }
            Err(ureq::Error::Status(code, r)) => Ok((code, r.into_string().unwrap_or_default())),
            Err(e) => Err(e.to_string()),
        };
        match res {
            Err(_) => crate::orrery::Status::Failed { note: "orrery did not answer".into() },
            Ok((code, body)) if (200..300).contains(&code) => {
                let _ = body;
                self.orrery_status(path).unwrap_or(crate::orrery::Status::Queued)
            }
            Ok((code, body)) => {
                let note = serde_json::from_str::<serde_json::Value>(&body)
                    .ok()
                    .and_then(|v| v.get("error").and_then(|e| e.as_str()).map(str::to_owned))
                    .unwrap_or_else(|| format!("orrery refused it ({code})"));
                crate::orrery::Status::Failed { note }
            }
        }
    }

    /// Live body facts for a `<kind>/<slug>` page (`GET /apps/orrery/api/body/<kind>/<slug>`).
    pub fn orrery_facts(&self, path: &str) -> Option<crate::orrery::BodyFacts> {
        if !crate::orrery::is_body_path(path) {
            return None;
        }
        let encoded = path.split('/').map(enc).collect::<Vec<_>>().join("/");
        let full = format!("{}/apps/orrery/api/body/{encoded}", self.url);
        #[cfg(target_arch = "wasm32")]
        let text = match web::request("GET", &full, None, None, None) {
            Ok((200, t)) => t,
            _ => return None,
        };
        #[cfg(not(target_arch = "wasm32"))]
        let text = match ship_agent().get(&full).timeout(Duration::from_secs(15)).set("cookie", &self.cookie).call() {
            Ok(r) if r.status() == 200 => read_text(r, ANSWER_LIMIT).ok()?,
            _ => return None,
        };
        let v: serde_json::Value = serde_json::from_str(&text).ok()?;
        crate::orrery::parse_facts(&v)
    }

    /// Reads an explorer path (`/apps/lattice/x...`), following up to 3 redirects within `/apps/lattice/x`.
    pub fn explore(&self, x_path: &str, raw: bool) -> Result<(String, crate::explorer::View), String> {
        #[cfg(target_arch = "wasm32")]
        {
            let cur = crate::explorer::normalize_path(x_path)?;
            let path_only = cur.split(['?', '#']).next().unwrap_or(&cur);
            let req_path = if raw && path_only.ends_with('/') {
                append_query_param(&cur, "raw=1")
            } else {
                cur.split('#').next().unwrap_or(&cur).to_owned()
            };
            let full = format!("{}{req_path}", self.url);
            let (code, body, final_url, redirected) = web::request_with_url("GET", &full, None, None, None)?;
            if code == 0 {
                return Err("the ship could not be reached".into());
            }
            if is_login_redirect(&full, &final_url, redirected, code, &body) {
                return Err("401: session expired (redirected to /~/login)".into());
            }
            if code >= 400 && code != 403 {
                return Err(format!("{code}: {body}"));
            }
            let final_path = if !final_url.is_empty() {
                let tail = final_url.strip_prefix(self.url.as_str()).unwrap_or(&final_url);
                let without_q = tail.split(['?', '#']).next().unwrap_or(tail);
                if without_q.starts_with("/apps/lattice/x") {
                    crate::explorer::normalize_path(without_q).unwrap_or_else(|_| cur.clone())
                } else {
                    cur.clone()
                }
            } else {
                cur.clone()
            };
            let view = crate::explorer::parse_response(&final_path, code, &body);
            Ok((final_path, view))
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut cur = crate::explorer::normalize_path(x_path)?;
            for _ in 0..4 {
                let path_only = cur.split(['?', '#']).next().unwrap_or(&cur);
                let req_path = if raw && path_only.ends_with('/') {
                    append_query_param(&cur, "raw=1")
                } else {
                    cur.split('#').next().unwrap_or(&cur).to_owned()
                };
                let full = format!("{}{req_path}", self.url);
                match ship_agent().get(&full).timeout(Duration::from_secs(60)).set("cookie", &self.cookie).call() {
                    Ok(r) if (300..400).contains(&r.status()) => {
                        let Some(loc) = r.header("location").map(str::to_owned) else {
                            return Err(format!("{}: redirect with no location", r.status()));
                        };
                        if !loc.starts_with("/apps/lattice/x") {
                            return Err(format!("{}: unexpected explorer redirect to {loc}", r.status()));
                        }
                        cur = crate::explorer::normalize_path(loc.split(['?', '#']).next().unwrap_or(&loc))?;
                        continue;
                    }
                    Ok(r) => {
                        let code = r.status();
                        let body = read_text(r, ANSWER_LIMIT)?;
                        let view = crate::explorer::parse_response(&cur, code, &body);
                        return Ok((cur, view));
                    }
                    Err(ureq::Error::Status(403, r)) => {
                        let body = read_text(r, ANSWER_LIMIT).unwrap_or_default();
                        let view = crate::explorer::parse_response(&cur, 403, &body);
                        return Ok((cur, view));
                    }
                    Err(ureq::Error::Status(code, r)) => return Err(format!("{code}: {}", r.into_string().unwrap_or_default())),
                    Err(e) => return Err(e.to_string()),
                }
            }
            Err("too many explorer redirects".into())
        }
    }

    /// Fetches the raw `?data` bytes of a file in the explorer.
    pub fn explore_raw(&self, x_path: &str) -> Result<Vec<u8>, String> {
        let clean = crate::explorer::normalize_path(x_path)?;
        let full = format!("{}{}", self.url, append_query_param(&clean, "data"));
        #[cfg(target_arch = "wasm32")]
        {
            web::fetch_bytes_fiber(&full, true)
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut out = Vec::new();
            match ship_agent().get(&full).timeout(Duration::from_secs(60)).set("cookie", &self.cookie).call() {
                Ok(r) if (300..400).contains(&r.status()) => {
                    let loc = r.header("location").unwrap_or("");
                    let to = if loc.is_empty() { String::new() } else { format!(" to {loc}") };
                    Err(format!("{}: redirect{to}", r.status()))
                }
                Ok(r) => {
                    use std::io::Read;
                    r.into_reader().take(ANSWER_LIMIT.saturating_add(1)).read_to_end(&mut out).map_err(|e| e.to_string())?;
                    if out.len() as u64 > ANSWER_LIMIT {
                        return Err(format!("the answer is too large to read: over {} MB", ANSWER_LIMIT.div_ceil(1024 * 1024)));
                    }
                    Ok(out)
                }
                Err(ureq::Error::Status(code, r)) => Err(format!("{code}: {}", r.into_string().unwrap_or_default())),
                Err(e) => Err(e.to_string()),
            }
        }
    }

    /// The agent keys, newest first.
    pub fn keys(&self) -> Result<Vec<AgentKey>, String> {
        agent_keys(&self.call("GET", "keys", None)?)
    }

    fn post_json(&self, route: &str, body: &serde_json::Value) -> Result<String, String> {
        self.post_json_at(&format!("{}/apps/lattice/{route}", self.url), body)
    }

    /// One write of JSON to the ship, at any of its addresses.
    fn post_json_at(&self, url: &str, body: &serde_json::Value) -> Result<String, String> {
        #[cfg(target_arch = "wasm32")]
        {
            web::text(web::request("POST", url, Some("application/json"), None, Some(&body.to_string())))
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let req = ship_agent().post(url).timeout(Duration::from_secs(30)).set("cookie", &self.cookie).set("content-type", "application/json");
            match req.send_string(&body.to_string()) {
                Ok(r) if (300..400).contains(&r.status()) => {
                    let loc = r.header("location").unwrap_or("");
                    let to = if loc.is_empty() { String::new() } else { format!(" to {loc}") };
                    Err(format!("{}: redirect{to}", r.status()))
                }
                Ok(r) => read_text(r, ANSWER_LIMIT),
                Err(ureq::Error::Status(code, r)) => Err(format!("{code}: {}", r.into_string().unwrap_or_default())),
                Err(e) => Err(e.to_string()),
            }
        }
    }

    /// Makes a key from what `key_request` built, and answers its secret: the ship gives it this once and keeps only a hash.
    pub fn key_mint(&self, ask: &serde_json::Value) -> Result<String, String> {
        let text = self.post_json("key-mint", ask)?;
        let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        v["token"].as_str().map(str::to_owned).ok_or_else(|| "the ship made no key".into())
    }

    /// Updates an existing key's name and scope (`POST /key-update?id=`), keeping its secret and `by`.
    pub fn key_update(&self, id: &str, body: &serde_json::Value) -> Result<(), String> {
        self.post_json(&format!("key-update?id={}", enc(id)), body).map(drop)
    }

    /// Revokes a key by its id: it stops working at once.
    pub fn key_revoke(&self, id: &str) -> Result<(), String> {
        self.call("POST", &format!("key-revoke?id={}", enc(id)), Some("")).map(drop)
    }

    /// The saves that wait for this ship, from the file or browser storage they are kept in.
    pub fn queue(&self) -> Queue {
        #[cfg(target_arch = "wasm32")]
        {
            web::kv_get(&web_storage_key("queue", &self.url, ""))
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default()
        }
        #[cfg(not(target_arch = "wasm32"))]
        queue_path(&self.url, self.ship()).map(|p| queue_at(&p)).unwrap_or_default()
    }

    /// Sends what waits for this ship while it is not in front, as the window sends it for the ship
    /// in front: the deletes and moves first in the order made, then the saves, the new pages
    /// before the edits. A ship that does not answer, or a session it has ended, stops it. A
    /// delete or move refused for now waits with those after it, and so do the saves it changes. Each
    /// one is sent under the senders' lock and taken out of the kept list as soon as the ship has
    /// it, and is noted for the window, so going to the ship mid-way sends nothing twice. `stop`
    /// ends it between two sends. The number the ship refused for good and kept as pages of their own.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn send_waiting(&self, stop: &std::sync::atomic::AtomicBool) -> usize {
        self.send_waiting_inner(stop, true)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn send_waiting_inner(&self, stop: &std::sync::atomic::AtomicBool, note_bg: bool) -> usize {
        use std::sync::atomic::Ordering;
        let note = |x: BgSent| {
            if note_bg {
                BG_SENT.lock().unwrap_or_else(|e| e.into_inner()).push((self.url.clone(), self.ship().to_owned(), x));
            }
        };
        loop {
            if stop.load(Ordering::Relaxed) {
                return 0;
            }
            let _held = send_lock();
            let _file = self.sending_lock();
            let ops = self.ops();
            let Some(op) = ops.first().cloned() else { break };
            match self.send_op(&op) {
                // the ship away, or the session ended: nothing else goes either
                Err(e) if !replay_drop(&e) && stops_all(&e) => return 0,
                // refused for now: it and the deletes and moves after it wait, in their order, and so do the saves they change
                Err(e) if !replay_drop(&e) => break,
                _ => {}
            }
            if self.change_waiting(|ops, _| drop_first(ops, &op)).is_err() {
                return 0;
            }
            note(BgSent::Op(op));
        }
        let ops = self.ops();
        let mut names: Vec<(String, bool)> = self.queue().iter().filter(|(n, q)| q.tries < MAX_RETRIES && !held_by(&ops, n)).map(|(n, q)| (n.clone(), q.is_new)).collect();
        names.sort_by_key(|(_, new)| !new);
        let mut aside = 0;
        for (name, _) in names {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            let _held = send_lock();
            let _file = self.sending_lock();
            if held_by(&self.ops(), &name) {
                continue;
            }
            let Some(item) = self.queue().get(&name).cloned() else { continue };
            if item.tries >= MAX_RETRIES {
                continue;
            }
            match self.send_queued(&name, &item) {
                // a ship that is away, or a session it has ended, takes none of the rest either. Any other refusal is of this one save, and the rest go. A 504 for a link is the ship saying the link's host did not answer (`+link-write` in app.hoon): the ship itself is here
                Sent::Stop(why) if stops_all(&why) && !(why.starts_with("504") && self.kept_link(&name)) => break,
                Sent::Stop(why) => {
                    if !gone(&why) && !lapsed(&why) {
                        let _ = self.change_waiting(|_, q| {
                            if let Some(cur) = q.get_mut(&name).filter(|cur| *cur == &item) {
                                cur.tries = cur.tries.saturating_add(1);
                            }
                        });
                    }
                }
                sent => {
                    if self.change_waiting(|_, q| drop_sent(q, &name, &item)).is_err() {
                        break;
                    }
                    if matches!(sent, Sent::Aside(..)) {
                        aside += 1;
                    }
                    note(BgSent::Save(name, item));
                }
            }
        }
        aside
    }

    /// Changes what waits for this ship in the files that keep it: the lists are read as they stand,
    /// changed, and written back, with a lock held from the read to the write. Two windows on one
    /// ship keep their waiting saves in the same files, so a list written whole from one window's
    /// memory would drop what the other put by. Every change is one entry put in or taken out of
    /// what is there now. Answers the lists as the files then hold them. A failure is one to say:
    /// a save that waits is nowhere else.
    pub fn change_waiting(&self, change: impl FnOnce(&mut Vec<QueuedOp>, &mut Queue)) -> Result<(Vec<QueuedOp>, Queue), String> {
        #[cfg(target_arch = "wasm32")]
        {
            let lock_name = format!("lattice-rune-wait-{}", web_storage_key("queue", &self.url, ""));
            let _lock = web::acquire_web_lock(&lock_name);
            let ops_key = web_storage_key("ops", &self.url, "");
            let q_key = web_storage_key("queue", &self.url, "");
            // Read, mutate, and write both keys in memory/localStorage/BroadcastChannel with
            // zero suspension points in between so a main-thread `queue_save` during an in-flight
            // drain cannot interleave and be overwritten by a racing `drop_sent`.
            let was_ops: Vec<QueuedOp> = web::kv_get(&ops_key)
                .and_then(|raw| serde_json::from_str(&raw).ok())
                .unwrap_or_default();
            let was: Queue = web::kv_get(&q_key)
                .and_then(|raw| serde_json::from_str(&raw).ok())
                .unwrap_or_default();
            let (mut ops, mut q) = (was_ops.clone(), was.clone());
            change(&mut ops, &mut q);
            let ops_changed = ops != was_ops;
            let q_changed = q != was;
            let ops_json = if ops_changed {
                Some(serde_json::to_string(&ops).map_err(|e| e.to_string())?)
            } else {
                None
            };
            let q_json = if q_changed {
                Some(serde_json::to_string(&q).map_err(|e| e.to_string())?)
            } else {
                None
            };
            if let Some(ref raw) = ops_json {
                web::kv_set_sync(&ops_key, raw);
            }
            if let Some(ref raw) = q_json {
                web::kv_set_sync(&q_key, raw);
            }
            // Persist to IndexedDB afterward, always flushing the latest in-memory value so
            // any concurrent main-thread update made while awaiting IDB is preserved.
            if ops_changed
                && let Some(cur) = web::kv_get(&ops_key) {
                    web::kv_flush_idb(&ops_key, &cur)?;
                }
            if q_changed
                && let Some(cur) = web::kv_get(&q_key) {
                    web::kv_flush_idb(&q_key, &cur)?;
                }
            Ok((ops, q))
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let path = queue_path(&self.url, self.ship()).ok_or("no home directory")?;
            let ops_file = ops_path(&self.url, self.ship()).ok_or("no home directory")?;
            let _held = waiting_lock(&path);
            fn load_strict<T: serde::de::DeserializeOwned + Default>(p: &std::path::Path) -> Result<T, String> {
                match std::fs::read(p) {
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(T::default()),
                    Err(e) => Err(format!("{}: {e}", p.display())),
                    Ok(b) => serde_json::from_slice(&b).map_err(|e| format!("{}: {e}", p.display())),
                }
            }
            let was_ops: Vec<QueuedOp> = load_strict(&ops_file)?;
            let was: Queue = load_strict(&path)?;
            let (mut ops, mut q) = (was_ops.clone(), was.clone());
            change(&mut ops, &mut q);
            let ops_changed = ops != was_ops;
            if ops_changed {
                self.store_ops(&ops)?;
            }
            if q != was
                && let Err(e) = self.store_queue(&q)
            {
                if ops_changed {
                    let _ = self.store_ops(&was_ops);
                }
                return Err(e);
            }
            Ok((ops, q))
        }
    }

    /// Held by a sender of what waits for this ship from before it reads the first to after it has
    /// sent the last, across windows/tabs: two that sent at once would each send every save.
    #[cfg(target_arch = "wasm32")]
    pub fn sending_lock(&self) -> Option<web::WebLockGuard> {
        let lock_name = format!("lattice-rune-send-{}", web_storage_key("queue", &self.url, ""));
        web::acquire_web_lock(&lock_name)
    }

    /// Held by a sender of what waits for this ship from before it reads the first to after it has
    /// sent the last, across windows: two that sent at once would each send every save.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn sending_lock(&self) -> Option<std::fs::File> {
        file_lock(&queue_path(&self.url, self.ship())?.with_extension("sending"))
    }

    /// Whether the tree last kept for this ship has a link to another ship's page at `name`.
    #[cfg(not(target_arch = "wasm32"))]
    fn kept_link(&self, name: &str) -> bool {
        self.kept_tree().is_some_and(|(d, _)| d.nodes.iter().any(|n| n.path == name && n.link.is_some()))
    }

    /// Keeps the saves that wait. They are nowhere else, so a failure here is one to say.
    pub fn store_queue(&self, q: &Queue) -> Result<(), String> {
        #[cfg(target_arch = "wasm32")]
        {
            let json = serde_json::to_string(q).map_err(|e| e.to_string())?;
            web::kv_set(&web_storage_key("queue", &self.url, ""), &json)
        }
        #[cfg(not(target_arch = "wasm32"))]
        write_private(&queue_path(&self.url, self.ship()).ok_or("no home directory")?, &serde_json::to_vec(q).map_err(|e| e.to_string())?)
    }

    /// The tree as it was last kept for this ship, and how many seconds ago. Its `since` is empty, so the next read of the ship is a whole one.
    pub fn kept_tree(&self) -> Option<(Dump, u64)> {
        #[cfg(target_arch = "wasm32")]
        {
            let raw = web::kv_get(&web_storage_key("kept", &self.url, ""))?;
            let now = since_epoch().map_or(0, |d| d.as_secs());
            decode_web_kept(&raw, now)
        }
        #[cfg(not(target_arch = "wasm32"))]
        kept_at(&kept_path(&self.url, self.ship())?)
    }

    /// Reads the cached tree (with any queued offline ops and saves overlaid) for another signed-in ship.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn kept_nodes_for(url: &str, ship: &str) -> Vec<Node> {
        let base = kept_path(url, ship).and_then(|p| kept_at(&p)).map_or_else(Vec::new, |(d, _)| d.nodes);
        let ops: Vec<QueuedOp> = ops_path(url, ship)
            .and_then(|p| std::fs::read(&p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let queue: Queue = queue_path(url, ship)
            .and_then(|p| std::fs::read(&p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let mut nodes = ops_over(base, &ops);
        for (name, q) in queue.into_iter().filter(|(n, _)| queued_know(n).is_none()) {
            match nodes.iter_mut().find(|n| n.page && n.path == name) {
                Some(n) => (n.body, n.kind, n.rev) = (Some(q.body), q.kind, q.base.unwrap_or(n.rev)),
                None => nodes.push(Node { path: name, page: true, kind: q.kind, rev: q.base.unwrap_or(0), body: Some(q.body), ..Node::default() }),
            }
        }
        nodes
    }

    /// Returns a `Conn` for any non-expired signed-in ship at `url`.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn conn_for(url: &str) -> Option<Conn> {
        let dir = session_path()?.parent()?.to_path_buf();
        let all = crate::accounts::load_at(&dir, now_secs());
        all.list.into_iter().find(|a| a.url == url && !a.expired).map(|a| Conn { url: a.url, cookie: a.cookie })
    }

    /// Keeps this session for the next run, among the ships signed in, and brings its ship to the front.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn remember(&self) -> Result<(), String> {
        // a test never writes the sessions of whoever runs it
        if cfg!(test) {
            return Ok(());
        }
        let p = session_path().ok_or("no home directory")?;
        let dir = p.parent().ok_or("no parent")?;
        crate::accounts::update_at(dir, now_secs(), |all| {
            all.put(&self.url, &self.cookie, now_secs());
            (true, ())
        })
    }

    /// In a browser the session is the browser's own.
    #[cfg(target_arch = "wasm32")]
    pub fn remember(&self) -> Result<(), String> {
        Ok(())
    }

    /// Signs out of the ship at `url`, whichever is in front in the file: another window may have brought another there.
    pub fn forget_of(url: &str) {
        bg_clear_url(url);
        #[cfg(all(not(target_arch = "wasm32"), not(test)))]
        if let Some(dir) = session_path().as_deref().and_then(std::path::Path::parent)
            && let Ok(Some(gone)) = crate::accounts::update_at(dir, now_secs(), |all| {
                let gone = all.remove(url);
                (gone.is_some(), gone)
            })
        {
            end_session(gone.url, gone.cookie);
        }
    }

    /// Signs out of the ship in front: its session is let go, and the others signed in stay.
    pub fn forget() {
        #[cfg(all(not(target_arch = "wasm32"), not(test)))]
        if let Some(dir) = session_path().as_deref().and_then(std::path::Path::parent)
            && let Ok(Some(gone)) = crate::accounts::update_at(dir, now_secs(), |all| {
                let gone = all.front.clone().and_then(|front| all.remove(&front));
                (gone.is_some(), gone)
            })
        {
            end_session(gone.url, gone.cookie);
        }
    }

    /// Signs in with the ship's access code and returns the session.
    pub fn login(typed_url: &str, code: &str) -> Result<Conn, String> {
        #[cfg(target_arch = "wasm32")]
        {
            // the page is served by the ship, which signed the browser in before it served it
            let _ = (typed_url, code);
            Err("sign in on the ship's own page".into())
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let url = base_url(typed_url);
            // the cookie comes on the redirect itself, so it is not followed
            let res = ship_agent()
                .post(&format!("{url}/~/login"))
                .timeout(Duration::from_secs(20))
                .set("content-type", "application/x-www-form-urlencoded")
                .send_string(&format!("password={}", enc(code.trim())));
            let res = match res {
                Ok(r) => r,
                Err(ureq::Error::Status(code, _)) => return Err(login_refused(&url, code)),
                Err(e) => return Err(format!("{url} does not answer: {e}")),
            };
            // the ship's own among the cookies set: something in front of it may set one of its own, before or after
            let cookie = res.all("set-cookie").into_iter().filter_map(|c| c.split(';').next()).map(str::trim).find(|c| cookie_ship(c).is_some());
            let Some(cookie) = cookie.map(str::to_owned) else { return Err("the ship gave no session".into()) };
            let c = Conn { url, cookie };
            // the ship is there and took the code: is lattice on it? Where that cannot be told, it is let through
            if let Some(why) = lattice_missing(c.ship(), &c.call("GET", "streams", None)) {
                return Err(why);
            }
            Ok(c)
        }
    }

    /// From `LATTICE_URL` and `LATTICE_COOKIE` (a file holding the cookie
    /// header's value), `None` when either is unset or unreadable.
    pub fn from_env() -> Option<Conn> {
        let url = std::env::var("LATTICE_URL").ok()?.trim_end_matches('/').to_owned();
        let cookie = std::fs::read_to_string(std::env::var("LATTICE_COOKIE").ok()?).ok()?.trim().to_owned();
        Some(Conn { url, cookie })
    }

    fn call(&self, method: &str, path: &str, body: Option<&str>) -> Result<String, String> {
        self.call_in(30, method, path, body)
    }

    /// `call` with its own time limit, for the few routes the ship is slow to answer.
    fn call_in(&self, secs: u64, method: &str, path: &str, body: Option<&str>) -> Result<String, String> {
        self.call_url(secs, method, &format!("{}/apps/lattice/{path}", self.url), body)
    }

    /// One request of the ship, at any of its addresses, as the owner.
    fn call_url(&self, secs: u64, method: &str, url: &str, body: Option<&str>) -> Result<String, String> {
        #[cfg(target_arch = "wasm32")]
        {
            let _ = secs;
            let (code, text, final_url, redirected) = web::request_with_url(method, url, None, None, body)?;
            check_web_response(url, &final_url, redirected, code, text)
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            // a redirect is not followed. The ship answers one for an address nothing is bound to, as while lattice is being put in or started: followed, a write would be taken as done and a read would be the sign-in page
            // a native client sends neither Sec-Fetch-Site nor Origin. Sending Origin without Sec-Fetch-Site makes +cross-site compare it to Host, which fails behind a reverse proxy that rewrites Host
            let req = ship_agent()
                .request(method, url)
                .timeout(Duration::from_secs(secs))
                .set("cookie", &self.cookie);
            let res = match body {
                Some(b) => req.send_string(b),
                None => req.call(),
            };
            match res {
                Ok(r) if (300..400).contains(&r.status()) => {
                    let loc = r.header("location").unwrap_or("");
                    let to = if loc.is_empty() { String::new() } else { format!(" ({loc})") };
                    Err(format!("{}: the ship sent this elsewhere{to}. Lattice may be starting", r.status()))
                }
                // the ship answered, so it is not away: an answer cut short is said as one, with its status
                Ok(r) => read_text(r, ANSWER_LIMIT),
                Err(ureq::Error::Status(code, r)) => Err(format!("{code}: {}", r.into_string().unwrap_or_default())),
                Err(e) => Err(e.to_string()),
            }
        }
    }

    /// One scry through eyre, as the web client's theme script asks: nothing when the ship has nothing there.
    fn scry(&self, path: &str) -> Result<Option<serde_json::Value>, String> {
        match self.call_url(30, "GET", &format!("{}/~/scry/{path}.json", self.url), None) {
            Ok(t) => serde_json::from_str(&t).map(Some).map_err(|e| e.to_string()),
            Err(e) if e.starts_with("404") => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// The S3 bucket the ship's `%storage` names, or nothing when it has none set up.
    pub fn bucket(&self) -> Result<Option<crate::s3::Bucket>, String> {
        Ok(match (self.scry("storage/credentials")?, self.scry("storage/configuration")?) {
            (Some(creds), Some(config)) => crate::s3::bucket(&creds, &config),
            _ => None,
        })
    }

    /// Writes one entry of lattice's %settings bucket, as the web client's
    /// theme script and Talon write one: a poke on a channel of its own,
    /// the value as text that holds JSON. The channel is let go once the
    /// poke's answer is on it.
    pub fn settings_put(&self, put: &crate::theme::Put) -> Result<(), String> {
        let stamp = since_epoch().map_or(0, |d| d.as_nanos());
        let url = format!("{}/~/channel/lattice-rune-theme-{stamp:x}", self.url);
        let poke = serde_json::json!([{ "id": 1, "action": "poke", "ship": self.ship().trim_start_matches('~'), "app": "settings", "mark": "settings-event",
            "json": { "put-entry": { "desk": "lattice", "bucket-key": "ui-prefs", "entry-key": put.entry, "value": put.value.to_string() } } }]);
        self.call_url(30, "PUT", &url, Some(&poke.to_string()))?;
        // let go at once, the answer would find no channel and the ship would print an error for it, on every change
        self.channel_answer(&url);
        let _ = self.call_url(10, "PUT", &url, Some(r#"[{"id":2,"action":"delete"}]"#));
        Ok(())
    }

    /// Waits for the first thing a channel says, five seconds at most.
    // ponytail: a browser's fetch cannot read part of an answer through this client's one call, so there the channel is let go without the wait
    fn channel_answer(&self, url: &str) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            use std::io::Read;
            let req = ship_agent().get(url).timeout(Duration::from_secs(5)).set("cookie", &self.cookie).set("accept", "text/event-stream");
            if let Ok(r) = req.call()
                && !(300..400).contains(&r.status())
            {
                let _ = r.into_reader().read(&mut [0u8; 64]);
            }
        }
        #[cfg(target_arch = "wasm32")]
        let _ = url;
    }

    /// What the ship says of themes now, over what it said before: lattice's
    /// own from its %settings bucket, Talon's when it is followed, and the
    /// profile's colour when an accent asks for it. Talon's bucket or the
    /// profile not answering leaves what was had.
    /// Fetches the faces of the font Talon installed that this computer
    /// has neither installed nor kept, from grubbery's store on the ship
    /// (`talon/fonts/<id>.font`), and keeps each that is the file its
    /// name says. How many were kept. Run off the window's thread: it
    /// asks fontconfig and the ship.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn fetch_fonts(&self, family: &str, ids: &[String]) -> Result<usize, String> {
        let dir = crate::fonts::kept_dir().ok_or("nowhere to keep a font")?;
        let missing = crate::fonts::missing_at(&dir, ids);
        if missing.is_empty() || !crate::fonts::of_family(family).is_empty() {
            return Ok(0);
        }
        let mut kept = 0;
        // ponytail: faces are fetched one after another, and one over 8 MB, the most a fetch takes, is left out. Side by side and a larger limit if a family is slow or large
        for id in missing {
            // a face that cannot be had does not cost the others
            let Ok(bytes) = fetch_bytes(&format!("{}/grubbery/api/file/talon/fonts/{id}.font", self.url), Some(self.cookie())) else { continue };
            if crate::fonts::keep_at(&dir, &id, &bytes).is_ok() {
                kept += 1;
            }
        }
        Ok(kept)
    }

    pub fn worn(&self, mut w: crate::theme::Worn) -> Result<crate::theme::Worn, String> {
        w.lattice(self.scry("settings/bucket/lattice/ui-prefs")?.as_ref());
        if w.reads_talon()
            && let Ok(b) = self.scry("settings/bucket/talon/ui-prefs") {
                w.talon(b.as_ref());
            }
        if w.wants_profile()
            && let Ok(c) = self.scry("contacts/v1/self") {
                w.contacts(c.as_ref());
            }
        Ok(w)
    }

    /// Reads the joined Tlon groups and channels from `%groups` (`v3` first, falling back to `v2`)
    /// so Tlon group/channel references on lattice pages show human titles and link into web Groups.
    pub fn tlon_groups(&self) -> Result<crate::tlon::GroupsIndex, String> {
        let got = match self.scry("groups/v3/groups") {
            Ok(Some(v)) => Some(v),
            Ok(None) => self.scry("groups/v2/groups")?,
            Err(v3_err) => match self.scry("groups/v2/groups") {
                Ok(Some(v)) => Some(v),
                Ok(None) | Err(_) => return Err(v3_err),
            },
        };
        Ok(got.as_ref().map_or_else(crate::tlon::GroupsIndex::default, crate::tlon::GroupsIndex::from_json))
    }

    /// Every node, with the bodies written since `since` (all of them when
    /// it is empty). One deep read on the ship, as the web client makes.
    pub fn dump(&self, since: &str) -> Result<Dump, String> {
        let q = if since.is_empty() { "page-dump".to_owned() } else { format!("page-dump?since={}", enc(since)) };
        serde_json::from_str(&self.call("GET", &q, None)?).map_err(|e| e.to_string())
    }

    /// The whole store as one vault archive, and what it holds and lacks.
    /// Read as the web client reads it: the dump, then the memories and the
    /// share modes, with a page the dump gave no body for read on its own.
    pub fn vault(&self, now: u64) -> Result<crate::vault::Built, String> {
        let raw_dump = self.call_in(120, "GET", "page-dump", None).map_err(|e| format!("export failed: could not read the page tree: {e}"))?;
        let dump: serde_json::Value = serde_json::from_str(&raw_dump).map_err(|e| format!("export failed: could not read the page tree: {e}"))?;
        let json = |path: &str| self.call_in(120, "GET", path, None).ok().and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok());
        let source = |name: &str| self.page(name).ok().map(|p| p.body);
        Ok(crate::vault::build(&dump, json("know-all").as_ref(), json("page-scopes").as_ref(), &source, now, self.ship()))
    }

    /// Puts an archive back, as the web client does: the folders, the pages
    /// fifty at a time (one by one when the ship refuses a batch, so only
    /// the page at fault is lost), then the sensitive marks, share modes and
    /// display names of what was saved, then the memories. Answers what to
    /// say and whether all of it went well.
    pub fn vault_restore(&self, a: &crate::vault::Archive) -> (String, bool) {
        let post = |q: String, body: &str| self.call_in(120, "POST", &q, Some(body));
        let (mut said, mut well) = (a.warnings.clone(), true);
        let mut aborted: Option<String> = None;
        let stop_on = |e: &str| lapsed(e) || gone(e);
        let mut saved = std::collections::BTreeSet::new();
        if a.page_files > 0 {
            for d in crate::vault::folders(&a.pages) {
                if let Err(e) = post(format!("folder-new?name={}", enc(&d)), "")
                    && stop_on(&e)
                {
                    aborted = Some(e);
                    break;
                }
            }
            let mut failed = Vec::new();
            if aborted.is_none() {
                'chunks: for part in a.pages.chunks(50) {
                    // the ship refuses an empty body
                    let body = |p: &crate::vault::PageIn| if p.body.is_empty() { "\n".to_owned() } else { p.body.clone() };
                    let items: Vec<(String, &str, String)> = part.iter().map(|p| (p.name.clone(), p.kind, body(p))).collect();
                    match self.save_batch(&items) {
                        Ok(_) => {
                            saved.extend(part.iter().map(|p| p.name.clone()));
                            continue;
                        }
                        Err(e) if stop_on(&e) => {
                            aborted = Some(e);
                            break 'chunks;
                        }
                        Err(_) => {}
                    }
                    for p in part {
                        match post(format!("page-save?name={}&type={}", enc(&p.name), p.kind), &body(p)) {
                            Ok(_) => drop(saved.insert(p.name.clone())),
                            Err(e) if stop_on(&e) => {
                                failed.push(p.name.clone());
                                aborted = Some(e);
                                break 'chunks;
                            }
                            Err(_) => failed.push(p.name.clone()),
                        }
                    }
                }
            }
            let mut bits = vec![format!("pages: {} restored", saved.len())];
            if a.skip_ext > 0 {
                bits.push(format!("{} skipped (unknown extension)", a.skip_ext));
            }
            if a.skip_name > 0 {
                bits.push(format!("{} skipped (bad name)", a.skip_name));
            }
            if !failed.is_empty() {
                well = false;
                let more = if failed.len() > 5 { format!(" and {} more", failed.len() - 5) } else { String::new() };
                bits.push(format!("{} failed: {}{more}", failed.len(), failed.iter().take(5).cloned().collect::<Vec<_>>().join(", ")));
            }
            let plan = crate::vault::plan(a, &saved);
            if plan.dropped > 0 {
                bits.push(format!("{} share mode or name entries ignored (no restored page)", plan.dropped));
            }
            said.push(bits.join(", "));
            if aborted.is_none() {
                // the ship answers a batch before every page of it is there to
                // be marked, so what it says is not there is asked for again
                let post_retry = |q: String, body: &str| {
                    let mut tries = 0;
                    loop {
                        match post(q.clone(), body) {
                            Err(e) if e.starts_with("404") && tries < 5 => {
                                tries += 1;
                                pause(Duration::from_secs(1));
                            }
                            r => return r,
                        }
                    }
                };
                // the marks first: a page must not be shared a moment before it is marked
                let mut run_meta = |what: &str, reqs: Vec<String>, aborted: &mut Option<String>| {
                    if aborted.is_some() {
                        return;
                    }
                    let mut bad = 0usize;
                    for q in reqs {
                        if let Err(e) = post_retry(q, "") {
                            bad += 1;
                            if stop_on(&e) {
                                *aborted = Some(e);
                                break;
                            }
                        }
                    }
                    if bad > 0 {
                        well = false;
                        said.push(format!("{what}: {bad} failed"));
                    }
                };
                run_meta("sensitive marks", plan.sensitive.iter().map(|p| format!("page-sensitive?name={}&on=1", enc(p))).collect(), &mut aborted);
                run_meta("share modes", plan.share.iter().map(|(n, m)| format!("page-share?name={}&mode={}", enc(n), enc(m))).collect(), &mut aborted);
                // a move to the same path is how the ship sets a display name
                run_meta("display names", plan.names.iter().map(|(p, d)| format!("page-move?from={}&to={}&dname={}", enc(p), enc(p), enc(d))).collect(), &mut aborted);
            }
        }
        if let Some(know) = &a.know
            && aborted.is_none()
        {
            match post("know-import".into(), know) {
                Ok(_) => said.push("memories restored".into()),
                Err(e) => {
                    well = false;
                    if stop_on(&e) {
                        aborted = Some(e);
                    } else {
                        said.push(format!("the memories were not restored: {e}"));
                    }
                }
            }
        }
        if let Some(e) = aborted {
            well = false;
            said.push(format!("restore stopped: {e}"));
        }
        (said.join(". "), well)
    }

    #[cfg(test)]
    pub fn tree(&self) -> Result<Vec<Node>, String> {
        Ok(self.dump("")?.nodes)
    }

    pub fn page(&self, name: &str) -> Result<Page, String> {
        let raw = self.call("GET", &format!("page-source?name={}", enc(name)), None)?;
        let mut p: Page = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
        p.name = name.to_owned();
        Ok(p)
    }

    /// Saves over `base`, the rev the text was read at. The ship answers 409
    /// when the page has moved past it. None claims nothing: the save makes
    /// the page or writes over it.
    pub fn save(&self, p: &Page, base: Option<u64>) -> Result<u64, String> {
        self.save_as(p, base, false)
    }

    /// Saves a page, and when it is `fresh`, one this window has never
    /// seen on the ship, only if the ship has none of that name: the
    /// ship answers 409 otherwise. Without it, a page begun by name before
    /// the tree was read would be written over one that was there all along.
    pub fn save_as(&self, p: &Page, base: Option<u64>, fresh: bool) -> Result<u64, String> {
        self.save_with_dnames(p, base, fresh, None)
    }

    pub fn save_with_dnames(&self, p: &Page, base: Option<u64>, fresh: bool, rn: Option<&RealName>) -> Result<u64, String> {
        let claim = base.map_or(String::new(), |b| format!("&base={b}&cas=1"));
        let new = if fresh { "&new=1" } else { "" };
        let dn = if fresh { rn.map(RealName::query).unwrap_or_default() } else { String::new() };
        let q = format!("page-save?name={}&type={}&by=rune{claim}{new}{dn}", enc(&p.name), enc(&p.kind));
        let body = if p.body.is_empty() { "\n" } else { p.body.as_str() };
        // an answer that cannot be read is still an answer: the ship took the save or refused it, and is not away. Said with a status, so the save is not kept to be sent a second time
        let s: Saved = serde_json::from_str(&self.call("POST", &q, Some(body))?).map_err(|e| format!("200: the ship's answer to the save could not be read: {e}"))?;
        Ok(self.rev_after(&p.name, body, s.rev))
    }

    /// The rev a save landed at. The ship answers none for a page that was
    /// not there and does not show the write yet, so read the page: our
    /// text there is its rev. Anything else is 0, a page's first rev, and a
    /// save claiming it is refused if the page is past it, never written over.
    fn rev_after(&self, name: &str, body: &str, rev: Option<u64>) -> u64 {
        rev.unwrap_or_else(|| self.page(name).ok().filter(|t| t.body == body).map_or(0, |t| t.rev))
    }

    /// Every stored revision of a page, newest first.
    pub fn history(&self, name: &str) -> Result<Vec<Rev>, String> {
        let h: History = serde_json::from_str(&self.call("GET", &format!("page-history?name={}", enc(name)), None)?).map_err(|e| e.to_string())?;
        Ok(h.revisions)
    }

    /// The page as it was at `rev`.
    pub fn page_at(&self, name: &str, rev: u64) -> Result<Page, String> {
        let raw = self.call("GET", &format!("page-source-at?name={}&rev={rev}", enc(name)), None)?;
        let mut p: Page = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
        p.name = name.to_owned();
        p.rev = rev;
        Ok(p)
    }

    /// Every memory with its text, in one request.
    pub fn know_all(&self) -> Result<Vec<Know>, String> {
        let k: Knows = serde_json::from_str(&self.call("GET", "know-all", None)?).map_err(|e| e.to_string())?;
        Ok(k.items)
    }

    /// The bookmarks the reader keeps, newest first.
    pub fn bookmarks(&self) -> Result<Vec<Bookmark>, String> {
        serde_json::from_str(&self.call("GET", "bookmarks-json", None)?).map_err(|e| e.to_string())
    }

    /// Keeps a bookmark, in a folder or, with none named, in no folder.
    pub fn bookmark(&self, url: &str, title: &str, folder: &str) -> Result<(), String> {
        self.call("POST", &format!("bookmark?url={}&title={}&folder={}", enc(url), enc(title), enc(folder)), Some("")).map(drop)
    }

    /// Moves a bookmark to a folder, or out of one with none named. Its place in the list stays.
    pub fn bookmark_move(&self, url: &str, folder: &str) -> Result<(), String> {
        self.call("POST", &format!("bookmark-move?url={}&folder={}", enc(url), enc(folder)), Some("")).map(drop)
    }

    /// Drops a bookmark.
    pub fn unbookmark(&self, url: &str) -> Result<(), String> {
        self.call("POST", &format!("unbookmark?url={}", enc(url)), Some("")).map(drop)
    }

    /// Writes a memory, new or not. `key` starts with a slash.
    pub fn know_save(&self, key: &str, body: &str) -> Result<(), String> {
        // the ship refuses an empty body
        self.call("POST", &format!("know-save?key={}", enc(key)), Some(if body.is_empty() { "\n" } else { body })).map(drop)
    }

    /// Renames or moves a memory. Both keys start with a slash. The ship
    /// refuses a key that is not there (404) and one already taken (409).
    /// Only the text goes with it: the new key's history starts again.
    pub fn know_move(&self, from: &str, to: &str) -> Result<(), String> {
        self.call("POST", &format!("know-move?from={}&to={}", enc(from), enc(to)), Some("")).map(drop)
    }

    /// What a form's answer says of it. The ship answers a form it took by sending the browser on
    /// to one of its own pages, which is not followed. Sent anywhere else, the form was not taken:
    /// to the sign-in page while lattice is being put in or started, or by something in front of
    /// the ship whose own session ended. A refusal is the ship's own word for it.
    #[cfg(not(target_arch = "wasm32"))]
    fn form_answer(&self, res: Result<ureq::Response, ureq::Error>) -> Result<ureq::Response, String> {
        match res {
            Ok(r) if (300..400).contains(&r.status()) => {
                let to = r.header("location").unwrap_or("");
                let path = to.strip_prefix(self.url.as_str()).unwrap_or(to);
                match path.strip_prefix("/apps/lattice") {
                    Some(rest) if rest.is_empty() || rest.starts_with(['/', '?', '#']) => Ok(r),
                    _ => {
                        let dest = if to.is_empty() { String::new() } else { format!(" ({to})") };
                        Err(format!("{}: the ship sent this elsewhere{dest}. Lattice may be starting", r.status()))
                    }
                }
            }
            Ok(r) => Ok(r),
            Err(ureq::Error::Status(code, r)) => Err(format!("{code}: {}", r.into_string().unwrap_or_default())),
            Err(e) => Err(e.to_string()),
        }
    }

    /// Sends one of the forum's own forms, as the ship's forum pages do: `path` under `/forum/`, and the
    /// fields. The ship answers by sending the browser on to a page, which is not followed, and it
    /// answers the same when its rules refuse what was sent: the board is read again to see.
    fn forum_form(&self, path: &str, fields: &[(&str, &str)]) -> Result<(), String> {
        #[cfg(target_arch = "wasm32")]
        {
            let body = fields.iter().map(|(k, v)| format!("{k}={}", enc(v))).collect::<Vec<_>>().join("&");
            let root = if path.starts_with('~') { "forum-remote" } else { "forum" };
            // the browser follows the ship's redirect itself, and the page it lands on is not used
            web::text(web::request("POST", &format!("{}/apps/lattice/{root}/{path}", self.url), Some(web::FORM), None, Some(&body))).map(drop)
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let body = fields.iter().map(|(k, v)| format!("{k}={}", enc(v))).collect::<Vec<_>>().join("&");
            // the ship waits on another ship before it answers for a board there: about 30 s when that ship is not reachable
            // a board on another ship (`~ship/board`) has the same forms under its own route, which the ship sends on to that ship
            let root = if path.starts_with('~') { "forum-remote" } else { "forum" };
            let res = ship_agent().post(&format!("{}/apps/lattice/{root}/{path}", self.url)).timeout(Duration::from_secs(90)).set("cookie", &self.cookie).set("content-type", "application/x-www-form-urlencoded").send_string(&body);
            self.form_answer(res).map(drop)
        }
    }

    /// Starts a thread on one of this ship's boards: a title, and a link, a text or both. Tags as `forum_tags` gives them.
    pub fn forum_submit(&self, board: &str, title: &str, link: &str, body: &str, tags: &[String]) -> Result<(), String> {
        let mut fields = vec![("title", title)];
        if !link.is_empty() {
            fields.push(("url", link));
        }
        if !body.is_empty() {
            fields.push(("body", body));
        }
        let names = ["t1", "t2", "t3", "t4", "t5"];
        fields.extend(names.iter().zip(tags).map(|(n, t)| (*n, t.as_str())));
        self.forum_form(&format!("{board}/submit"), &fields)
    }

    /// Comments on a thread, or with `parent` answers a comment of it.
    pub fn forum_comment(&self, board: &str, post: u64, parent: Option<u64>, body: &str) -> Result<(), String> {
        let parent = parent.map(|p| p.to_string());
        let mut fields = vec![("body", body)];
        if let Some(p) = &parent {
            fields.push(("parent", p));
        }
        self.forum_form(&format!("{board}/{post}/comment"), &fields)
    }

    /// The posts other ships refused, newest as the ship lists them: why, and where and when.
    pub fn forum_notes(&self) -> Result<Vec<(String, String)>, String> {
        let page = self.call("GET", "forum-notes", None)?;
        // a page that is not the refusals page is not read as an empty list
        if !page.contains("Refused posts") {
            return Err("the ship did not give its page of refusals".into());
        }
        Ok(refusal_notes(&page))
    }

    /// Clears every refusal note.
    pub fn forum_notes_clear(&self) -> Result<(), String> {
        #[cfg(target_arch = "wasm32")]
        {
            web::text(web::request("POST", &format!("{}/apps/lattice/forum-notes/clear", self.url), None, None, Some(""))).map(drop)
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.form_answer(ship_agent().post(&format!("{}/apps/lattice/forum-notes/clear", self.url)).timeout(Duration::from_secs(30)).set("cookie", &self.cookie).send_string("")).map(drop)
        }
    }

    /// Makes a board: a name (a term), a title, a description, and what those with no role of their own may do: `poster`, `reader` or `mod`.
    pub fn forum_new(&self, name: &str, title: &str, description: &str, role: &str) -> Result<(), String> {
        self.forum_form("_new", &[("name", name), ("title", title), ("description", description), ("role", role)])
    }

    /// Sets a board's title and description.
    pub fn forum_edit(&self, board: &str, title: &str, description: &str) -> Result<(), String> {
        self.forum_form(&format!("{board}/mod/edit-info"), &[("title", title), ("description", description)])
    }

    /// Flips a board between public and private. The form has no other way: it says neither which.
    pub fn forum_flip_public(&self, board: &str) -> Result<(), String> {
        self.forum_form(&format!("{board}/mod/public"), &[("x", "1")])
    }

    /// Deletes a board with every thread on it.
    pub fn forum_board_delete(&self, board: &str) -> Result<(), String> {
        self.forum_form(&format!("{board}/mod/delete"), &[("x", "1")])
    }

    /// What the moderation page says of a board: roles, sidebar, pruning, comets.
    pub fn forum_mod(&self, board: &str) -> Result<BoardMod, String> {
        board_mod(&self.call("GET", &format!("forum/{board}/mod"), None)?).ok_or_else(|| "the ship did not give the board's moderation page".into())
    }

    /// Gives a ship a role on a board (`reader`, `poster` or `mod`), or with none sets it to the board's default, which the ship still lists by name.
    pub fn forum_role(&self, board: &str, who: &str, role: Option<&str>) -> Result<(), String> {
        match role {
            Some(r) => self.forum_form(&format!("{board}/mod/role"), &[("who", who), ("role", r)]),
            None => self.forum_form(&format!("{board}/mod/remove-role"), &[("who", who)]),
        }
    }

    /// Sets the text beside a board's threads. Empty hides it.
    pub fn forum_sidebar(&self, board: &str, text: &str) -> Result<(), String> {
        self.forum_form(&format!("{board}/sidebar"), &[("sidebar", text)])
    }

    /// Sets a board's pruning: threads scoring under the least score are deleted once so many days old. `None` turns it off.
    pub fn forum_prune(&self, board: &str, rule: Option<(u64, u64)>) -> Result<(), String> {
        match rule {
            Some((score, days)) => self.forum_form(&format!("{board}/mod/prune"), &[("prune-enabled", "on"), ("min-score", &score.to_string()), ("after-days", &days.to_string())]),
            None => self.forum_form(&format!("{board}/mod/prune"), &[("x", "1")]),
        }
    }

    /// Flips whether comets may post on a board. As with public, the form says neither which.
    pub fn forum_comets(&self, board: &str) -> Result<(), String> {
        self.forum_form(&format!("{board}/mod/comets"), &[("x", "1")])
    }

    /// Invites a ship to a private board, or takes the invitation back. Answers whether the ship was told of an invitation: it holds either way.
    pub fn forum_invite(&self, board: &str, ship: &str, add: bool) -> Result<bool, String> {
        let q = format!("forum-{}?board={}&ship={}", if add { "invite" } else { "revoke" }, enc(board), enc(ship));
        // the ship waits a few seconds on the other ship before it answers
        let g: Granted = serde_json::from_str(&self.call_in(120, "POST", &q, Some(""))?).map_err(|e| e.to_string())?;
        Ok(g.notified)
    }

    /// Gives a thread this ship's point. Once given it stays: the forms have no way to take it back.
    pub fn forum_vote(&self, board: &str, post: u64) -> Result<(), String> {
        self.forum_form(&format!("{board}/vote"), &[("target", &format!("post-{post}"))])
    }

    /// Pins a thread to the top of its board, or lets it go.
    pub fn forum_pin(&self, board: &str, post: u64, on: bool) -> Result<(), String> {
        self.forum_form(&format!("{board}/{post}/pin"), &[("pinned", if on { "true" } else { "false" })])
    }

    /// Deletes a thread, or with `comment` one comment of it. Its author or a mod of the board may.
    pub fn forum_delete(&self, board: &str, post: u64, comment: Option<u64>) -> Result<(), String> {
        match comment {
            Some(id) => self.forum_form(&format!("{board}/{post}/delete-comment"), &[("comment-id", &id.to_string())]),
            None => self.forum_form(&format!("{board}/{post}/delete"), &[("x", "1")]),
        }
    }

    /// Sets a thread's tags to these, five at most. None clears them.
    pub fn forum_set_tags(&self, board: &str, post: u64, tags: &[String]) -> Result<(), String> {
        let names = ["t1", "t2", "t3", "t4", "t5"];
        let mut fields: Vec<(&str, &str)> = names.iter().zip(tags).map(|(n, t)| (*n, t.as_str())).collect();
        // a form with no field at all is not one the ship reads
        fields.push(("x", "1"));
        self.forum_form(&format!("{board}/{post}/tags"), &fields)
    }

    /// The boards on this ship, each with its threads. The names come from the forum's index page, fifty at most.
    pub fn forum_boards(&self) -> Result<Vec<Board>, String> {
        let names = board_names(&self.call("GET", "forum", None)?);
        names.iter().take(50).map(|n| self.board_bare(n)).collect()
    }

    /// One of this ship's boards, with its threads and the text beside them.
    pub fn forum_board(&self, board: &str) -> Result<Board, String> {
        let mut b = self.board_bare(board)?;
        // the moderation page is the only place the ship gives that text, and only of its own boards. A board read without it is still read
        if !board.contains('/') && b.role.is_none() {
            b.sidebar = self.forum_mod(board).map(|m| m.sidebar).unwrap_or_default();
        }
        Ok(b)
    }

    /// The next hundred of a board's threads: page 2 is the hundred after the newest.
    pub fn forum_board_page(&self, board: &str, page: u64) -> Result<Board, String> {
        let mut b: Board = serde_json::from_str(&self.call_in(60, "GET", &format!("urb-read?url={}&page={page}", enc(&self.board_url(board))), None)?).map_err(|e| e.to_string())?;
        b.board = board.to_owned();
        Ok(b)
    }

    /// Gives a comment this ship's point, by the form a thread's page has beside each.
    pub fn forum_vote_comment(&self, board: &str, post: u64, comment: u64) -> Result<(), String> {
        self.forum_form(&format!("{board}/vote"), &[("target", &format!("comment-{post}-{comment}"))])
    }

    /// The address of a board: this ship's by its name, another ship's as `~ship/board`.
    fn board_url(&self, board: &str) -> String {
        match board.split_once('/') {
            Some((ship, name)) => format!("urb://{ship}/forum/{name}"),
            None => format!("urb://{}/forum/{board}", self.ship()),
        }
    }

    fn board_bare(&self, board: &str) -> Result<Board, String> {
        let mut b: Board = serde_json::from_str(&self.call_in(60, "GET", &format!("urb-read?url={}", enc(&self.board_url(board))), None)?).map_err(|e| e.to_string())?;
        // what is done to it next goes by the same name it was read by
        b.board = board.to_owned();
        Ok(b)
    }

    /// A thread of one of this ship's boards, with its text and comments.
    pub fn forum_thread(&self, board: &str, post: u64) -> Result<Thread, String> {
        let url = format!("{}/{post}", self.board_url(board));
        let mut th: Thread = serde_json::from_str(&self.call_in(60, "GET", &format!("urb-read?url={}", enc(&url)), None)?).map_err(|e| e.to_string())?;
        th.board = board.to_owned();
        Ok(th)
    }

    /// The core memories an agent key wrote, which every session loads as rules until the owner keeps or untags each. Keys with their slashes, in order.
    pub fn know_core_agents(&self) -> Result<Vec<String>, String> {
        serde_json::from_str(&self.call("GET", "know-core-agents", None)?).map_err(|e| e.to_string())
    }

    /// The owner vouches for a core memory an agent key wrote: it is the owner's from now on.
    pub fn know_core_keep(&self, key: &str) -> Result<(), String> {
        self.call("POST", &format!("know-core-keep?key={}", enc(key)), Some("")).map(drop)
    }

    /// A memory's revisions, oldest first. The key starts with a slash.
    pub fn know_history(&self, key: &str) -> Result<Vec<Rev>, String> {
        let h: History = serde_json::from_str(&self.call("GET", &format!("know-history?key={}", enc(key)), None)?).map_err(|e| e.to_string())?;
        Ok(h.revisions)
    }

    /// A memory's current text. The key starts with a slash.
    pub fn know_read(&self, key: &str) -> Result<String, String> {
        let k: Know = serde_json::from_str(&self.call("GET", &format!("know-read?key={}", enc(key)), None)?).map_err(|e| e.to_string())?;
        Ok(k.body)
    }

    /// A memory's text as it was at `rev`.
    pub fn know_at(&self, key: &str, rev: u64) -> Result<String, String> {
        let k: Know = serde_json::from_str(&self.call("GET", &format!("know-read-at?key={}&rev={rev}", enc(key)), None)?).map_err(|e| e.to_string())?;
        Ok(k.body)
    }

    /// Makes an old revision of a memory its newest. What it replaces stays in the history.
    pub fn know_restore_rev(&self, key: &str, rev: u64) -> Result<(), String> {
        self.call("POST", &format!("know-restore-rev?key={}&rev={rev}", enc(key)), Some("")).map(drop)
    }

    /// The keys of the deleted memories still in the trash, each with its slash, in order.
    pub fn know_trash(&self) -> Result<Vec<String>, String> {
        let v: serde_json::Value = serde_json::from_str(&self.call("GET", "know-trash", None)?).map_err(|e| e.to_string())?;
        let mut keys: Vec<String> = v["keys"].as_array().map_or(Vec::new(), |a| a.iter().filter_map(|k| k["key"].as_str().map(str::to_owned)).collect());
        keys.sort();
        Ok(keys)
    }

    /// Brings a deleted memory back from the trash. The key starts with a slash.
    pub fn know_restore(&self, key: &str) -> Result<(), String> {
        self.call("POST", &format!("know-restore?key={}", enc(key)), Some("")).map(drop)
    }

    /// Puts a tag on a memory, or takes one off. The key starts with a slash. The ship folds a tag to lower case.
    pub fn know_tag(&self, key: &str, tag: &str, on: bool) -> Result<(), String> {
        self.call("POST", &format!("know-{}?key={}&tag={}", if on { "tag" } else { "untag" }, enc(key), enc(tag)), Some("")).map(drop)
    }

    pub fn know_delete(&self, key: &str) -> Result<(), String> {
        self.call("POST", &format!("know-delete?key={}", enc(key)), Some("")).map(drop)
    }

    /// Runs the memory store linter (`GET /know-lint`), returning proposed tidy findings.
    pub fn know_lint(&self) -> Result<KnowLint, String> {
        let raw = self.call_in(60, "GET", "know-lint", None)?;
        serde_json::from_str(&raw).map_err(|e| e.to_string())
    }

    /// Confirms a memory still holds (`POST /know-verify`), stamping `verified` in its front matter.
    pub fn know_verify(&self, key: &str, author: Option<&str>) -> Result<(), String> {
        let mut q = format!("know-verify?key={}", enc(key));
        if let Some(by) = author.map(str::trim).filter(|s| !s.is_empty()) {
            q.push_str("&author=");
            q.push_str(&enc(by));
        }
        self.call("POST", &q, Some("")).map(drop)
    }

    /// Marks `old` memory as superseded by `new_key` (`POST /know-supersede`). Empty `new_key` clears it.
    pub fn know_supersede(&self, old: &str, new_key: &str) -> Result<(), String> {
        self.call("POST", &format!("know-supersede?old={}&new={}", enc(old), enc(new_key)), Some("")).map(drop)
    }

    /// Prunes old history revisions of a memory (`POST /know-prune`), keeping at least `keep` newest revisions.
    pub fn know_prune(&self, key: &str, keep: u64) -> Result<KnowPruneRes, String> {
        let raw = self.call("POST", &format!("know-prune?key={}&keep={}", enc(key), keep.max(1)), Some(""))?;
        serde_json::from_str(&raw).map_err(|e| e.to_string())
    }

    /// Checks whether a pre-grubbery legacy `%lattice` gall agent is still present (`GET /legacy-status`).
    pub fn legacy_status(&self) -> Result<LegacyStatus, String> {
        let raw = self.call_in(15, "GET", "legacy-status", None)?;
        serde_json::from_str(&raw).map_err(|e| e.to_string())
    }

    /// Imports memories and pages from the retired `%lattice` gall agent (`POST /legacy-migrate`).
    pub fn legacy_migrate(&self) -> Result<LegacyMigrate, String> {
        let raw = self.call_in(300, "POST", "legacy-migrate", Some(""))?;
        serde_json::from_str(&raw).map_err(|e| e.to_string())
    }

    /// Permanently dismisses the legacy `%lattice` migration offer (`POST /legacy-dismiss`).
    pub fn legacy_dismiss(&self) -> Result<(), String> {
        self.call("POST", "legacy-dismiss", Some("")).map(drop)
    }

    /// Sets who may read a page: `private`, `shared` (any ship over Urbit) or
    /// `clearweb` (anyone with the link). Always uses `page-share`, never
    /// `page-share-clear`, so setting a page inside a shared folder to `private`
    /// keeps it private instead of re-inheriting its folder's public share.
    pub fn share(&self, name: &str, mode: &str) -> Result<(), String> {
        self.call("POST", &format!("page-share?name={}&mode={}", enc(name), enc(mode)), Some("")).map(drop)
    }

    /// Clears a page's own share override so it inherits its ancestor folder's share setting (`POST /page-share-clear`).
    pub fn share_clear(&self, name: &str) -> Result<(), String> {
        self.call("POST", &format!("page-share-clear?name={}", enc(name)), Some("")).map(drop)
    }

    /// Sets a folder's share setting. Every page in it with none of its own
    /// takes it, and so do pages made or moved in later. `private` clears it.
    pub fn share_dir(&self, name: &str, mode: &str) -> Result<(), String> {
        self.call_in(120, "POST", &format!("page-share-dir?name={}&mode={}", enc(name), enc(mode)), Some("")).map(drop)
    }

    /// The `urb://` address for a page or folder (including private pages, which answer to granted ships).
    pub fn urb_address(&self, name: &str, folder: bool) -> Option<String> {
        let ship = self.ship();
        if ship.is_empty() || name.is_empty() {
            return None;
        }
        Some(format!("urb://{ship}/{name}{}", if folder { "/" } else { "" }))
    }

    /// The HTTPS clearweb URL for a clearweb-published page or folder.
    pub fn clearweb_url(&self, name: &str, folder: bool) -> Option<String> {
        if self.url.is_empty() || name.is_empty() {
            return None;
        }
        Some(format!("{}/apps/lattice/c/{name}{}", self.url, if folder { "/" } else { "" }))
    }

    /// Where a folder shared in `mode` is read from, `None` for a private one.
    /// Both `clearweb` and `shared` (`urb://`) folder addresses end with `/`.
    #[cfg(test)]
    pub fn dir_address(&self, name: &str, mode: &str) -> Option<String> {
        self.address(name, mode).map(|a| if a.ends_with('/') { a } else { format!("{a}/") })
    }

    /// Where a page shared in `mode` is read from, `None` for a private one.
    pub fn address(&self, name: &str, mode: &str) -> Option<String> {
        match mode {
            "clearweb" => Some(format!("{}/apps/lattice/c/{name}", self.url)),
            "shared" => Some(format!("urb://{}/{name}", self.ship())),
            _ => None,
        }
    }

    /// The ship's access list: every group with its ships and paths.
    /// The sharing groups from before lattice kept its own. None from a
    /// ship older than 141, or one that refused lattice the read: the
    /// list is an extra, and its absence is not said.
    pub fn legacy_groups(&self) -> Vec<OldGroup> {
        self.call("GET", "legacy-groups", None).ok().and_then(|raw| old_groups(&raw)).unwrap_or_default()
    }

    pub fn groups(&self) -> Result<Vec<Group>, String> {
        parse_groups(&self.call("GET", "share-groups", None)?)
    }

    /// Where this lattice lives on the ship: the start of every grant path.
    pub fn base(&self) -> Result<String, String> {
        let s: Streams = serde_json::from_str(&self.call("GET", "streams", None)?).map_err(|e| e.to_string())?;
        Ok(s.base)
    }

    /// Writes a group: its ships and the paths it may read and write
    /// replace what it had. The ship keeps anything else the group holds.
    pub fn group_save(&self, g: &Group) -> Result<(), String> {
        let mut body = serde_json::json!({ "ships": g.ships, "peek": g.peek, "make": g.make });
        // a ship that said its list is authoritative is told that this one is: what is not sent back is removed
        if g.v >= 2 {
            body["v"] = g.v.into();
        }
        let body = body.to_string();
        self.call_in(120, "POST", &format!("share-group-save?name={}", enc(&g.name)), Some(&body)).map(drop)
    }

    pub fn group_delete(&self, name: &str) -> Result<(), String> {
        self.call_in(120, "POST", &format!("share-group-del?name={}", enc(name)), Some("")).map(drop)
    }

    /// The pages other ships said they shared with this one.
    pub fn shared(&self) -> Result<Vec<Shared>, String> {
        serde_json::from_str(&self.call("GET", "shared-with-me", None)?).map_err(|e| e.to_string())
    }

    /// Moves a page shared with this ship into its own tree, as a link at
    /// `to`. The entry leaves shared with me, and the host's grant is not
    /// touched. The host is asked for the page's kind, so it is refused while the host is away.
    pub fn link_make(&self, sh: &Shared, to: &str) -> Result<(), String> {
        self.call_in(60, "POST", &format!("link-make?host={}&path={}&to={}", enc(&sh.host), enc(&sh.path), enc(to)), Some("")).map(drop)
    }

    /// What the address field offers for what is typed: bookmarks first, then visits, twelve at most.
    pub fn omni_suggest(&self, q: &str) -> Result<Vec<Suggest>, String> {
        serde_json::from_str::<Items<Suggest>>(&self.call("GET", &format!("omni-suggest?q={}", enc(q)), None)?).map(|i| i.items).map_err(|e| e.to_string())
    }

    /// The addresses visited, newest first.
    pub fn visits(&self) -> Result<Vec<Visit>, String> {
        serde_json::from_str::<Items<Visit>>(&self.call("GET", "history", None)?).map(|i| i.items).map_err(|e| e.to_string())
    }

    /// Takes one address out of the visits, or all of them.
    pub fn history_forget(&self, url: Option<&str>) -> Result<(), String> {
        match url {
            Some(u) => self.call("POST", &format!("history-forget?url={}", enc(u)), Some("")).map(drop),
            None => self.call("POST", "history-clear", Some("")).map(drop),
        }
    }

    /// Notes a visit to an address. The ship has no call that only notes
    /// one: it notes a visit when its own reader shows the address, so the
    /// reader's page is asked for and thrown away.
    // ponytail: a second read of the address for each page browsed. A route that only records is the fix, in the ship's code
    pub fn visit(&self, url: &str) -> Result<(), String> {
        self.call_url(90, "GET", &format!("{}/apps/lattice?url={}", self.url, enc(url)), None).map(drop)
    }

    /// The pages of a folder another ship shared whole, read from that ship now.
    /// A folder of memories is asked for with `know`, by its key.
    pub fn folder_pages(&self, host: &str, folder: &str, know: bool) -> Result<Vec<FoldPage>, String> {
        let kind = if know { "&kind=know" } else { "" };
        serde_json::from_str(&self.call_in(60, "GET", &format!("folder-pages?host={}&path={}{kind}", enc(host), enc(folder)), None)?).map_err(|e| e.to_string())
    }

    /// Moves a link back to shared with me, and drops it from the tree.
    pub fn link_unmake(&self, name: &str) -> Result<(), String> {
        self.call("POST", &format!("link-unmake?name={}", enc(name)), Some("")).map(drop)
    }

    /// Drops a notice from the list. It changes nothing on the host.
    pub fn shared_forget(&self, sh: &Shared) -> Result<(), String> {
        self.call("POST", &format!("shared-with-me-del?host={}&path={}", enc(&sh.host), enc(&sh.path)), Some("")).map(drop)
    }

    /// Reads a shared page from its host, through this ship. The page's
    /// name is `~host/name`, and its kind is the host's, or text when the
    /// host's file is not a lattice page. It comes with `sh` as the ship
    /// has the share now: read only when the ship says it cannot be edited.
    pub fn browse(&self, sh: &Shared) -> Result<(Shared, Page), String> {
        // the ship waits on the host, and asks it once more where its lattice lives when the first try fails
        let raw = self.call_in(90, "GET", &format!("browse-file?ship={}&path={}", enc(&sh.host), enc(&sh.path)), None)?;
        let b: Browsed = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
        // A memory whose share no longer says edit (`+know-editable`) is made read-only;
        // live Read -> Edit upgrades flow through `s.shared` / `sync_remote_mode`.
        let mode = if b.editable == Some(false) { "read".into() } else { sh.mode.clone() };
        Ok((Shared { mode, ..sh.clone() }, Page { name: format!("{}/{}", sh.host, sh.name()), body: b.body, kind: b.builder.unwrap_or_else(|| "text".into()), rev: b.rev }))
    }

    /// Writes a shared page back to its host over `base`, and answers the new rev. A write the host
    /// took and did not confirm (a 202, `+know-remote-save`) may have been dropped: it is an error
    /// that starts `202: `, as the web client does not call it saved either (`saveGrub`).
    pub fn remote_save(&self, sh: &Shared, body: &str, base: u64) -> Result<u64, String> {
        let q = format!("remote-save?ship={}&path={}&base={base}", enc(&sh.host), enc(&sh.path));
        let r: RemoteSaved = serde_json::from_str(&self.call_in(120, "POST", &q, Some(body))?).map_err(|e| e.to_string())?;
        match r.outcome.as_str() {
            "landed" => Ok(r.rev),
            _ => Err(format!("202: sent, but {} took it and did not confirm it. Open it again to check", sh.host)),
        }
    }

    /// The state of the ship's AI helper, none where it has none, and the models it offers. With `count` the credit is
    /// counted again first.
    pub fn ai_status(&self, count: bool) -> (Option<serde_json::Map<String, serde_json::Value>>, serde_json::Value) {
        if count {
            // the state is read whether or not the count could be
            let _ = self.post_json_at(&format!("{}/apps/armillary/api/balance/refresh", self.url), &serde_json::json!({}));
        }
        let get = |what: &str| self.call_url(30, "GET", &format!("{}/apps/grubbery/helper/{what}", self.url), None).ok().and_then(|b| serde_json::from_str::<serde_json::Value>(&b).ok());
        match get("status") {
            Some(serde_json::Value::Object(mut st)) => {
                st.entry("unavailable").or_insert(false.into());
                (Some(st), get("models").unwrap_or_default())
            }
            _ => (None, serde_json::Value::Null),
        }
    }

    /// Asks the ship's AI helper, and hears the answer as it is written. On its own thread: an answer can take minutes, and
    /// the threads that serve requests are few.
    pub fn ai_ask(&self, payload: String, waker: Option<rune::Waker>) -> AiStream {
        let out = AiStream { heard: Default::default(), stop: Default::default() };
        let (heard, stop) = (out.heard.clone(), out.stop.clone());
        let say = move |h: AiHeard| {
            heard.lock().unwrap_or_else(|e| e.into_inner()).push(h);
            if let Some(w) = &waker {
                w();
            }
        };
        #[cfg(target_arch = "wasm32")]
        web::start_ai_stream(self.url.clone(), payload, stop, say);
        #[cfg(not(target_arch = "wasm32"))]
        {
            use std::sync::atomic::Ordering;
            let c = self.clone();
            std::thread::spawn(move || {
                let ask = |what: &str| {
                    let req = sse_agent(300).request("POST", &format!("{}/apps/grubbery/helper/{what}", c.url));
                    match req.set("cookie", &c.cookie).set("content-type", "application/json").set("accept", AI_ACCEPT).send_string(&payload) {
                        Ok(r) | Err(ureq::Error::Status(_, r)) => Some(r),
                        Err(_) => None,
                    }
                };
                let mut got = ask("stream");
                // a helper from before streaming
                if got.as_ref().is_some_and(|r| r.status() == 404) && !stop.load(Ordering::Relaxed) {
                    got = ask("ask");
                }
                let Some(r) = got else { return say(AiHeard::Away) };
                if r.status() == 200 && r.content_type() == "text/event-stream" {
                    let mut from = r.into_reader();
                    let read = || {
                        let mut b = [0u8; 8192];
                        std::io::Read::read(&mut from, &mut b).map(|n| b[..n].to_vec()).map_err(|_| ())
                    };
                    return ai_events(read, || stop.load(Ordering::Relaxed), say);
                }
                let code = r.status();
                say(read_text(r, SSE_MOST as u64).map_or(AiHeard::Broke, |b| AiHeard::Answer(code, b)));
            });
        }
        out
    }

    /// Whether a page is marked sensitive, or a folder it is in. The ship's own rule lets a page clear its folder's mark.
    /// The ship does not say when one has, so such a page counts as marked here.
    pub fn sensitive_above(&self, name: &str) -> Result<bool, String> {
        let mut at = name;
        loop {
            if self.sensitive(at)? {
                return Ok(true);
            }
            match at.rsplit_once('/') {
                Some((up, _)) => at = up,
                None => return Ok(false),
            }
        }
    }

    /// Whether a page or folder is marked sensitive itself. A page under a
    /// sensitive folder is sensitive too, and this does not say so.
    pub fn sensitive(&self, name: &str) -> Result<bool, String> {
        let f: Flag = serde_json::from_str(&self.call("GET", &format!("page-sensitive?name={}", enc(name)), None)?).map_err(|e| e.to_string())?;
        Ok(f.on)
    }

    /// Marks a page or folder sensitive, or clears the mark. Marking takes
    /// back what folders and groups granted. Answers whether the page is
    /// still shared by its own setting, which the mark leaves alone.
    pub fn set_sensitive(&self, name: &str, on: bool) -> Result<bool, String> {
        let q = format!("page-sensitive?name={}&on={}", enc(name), if on { 1 } else { 0 });
        let f: Flag = serde_json::from_str(&self.call_in(120, "POST", &q, Some(""))?).map_err(|e| e.to_string())?;
        Ok(f.shared)
    }

    /// The address an image on this ship is fetched at: a path from the
    /// ship's root as it is, and any other path from the app's own
    /// folder, which is where the web client's page resolves it.
    pub fn image_url(&self, src: &str) -> String {
        if src.starts_with('/') {
            format!("{}{src}", self.url)
        } else {
            format!("{}/apps/lattice/{src}", self.url)
        }
    }

    pub fn cookie(&self) -> &str {
        &self.cookie
    }

    /// The newest comments across every page (the ship gives 200 at most).
    pub fn comments(&self) -> Result<(Vec<Comment>, u64), String> {
        let i: Inbox = serde_json::from_str(&self.call_in(60, "GET", "comments-inbox", None)?).map_err(|e| e.to_string())?;
        let total = i.total.max(i.items.len() as u64);
        Ok((i.items, total))
    }

    /// Sends a comment to a page another ship publishes, as this ship. The
    /// host decides whether it lands (comments on, its bans, its caps) and
    /// names the author from the transport. `true` when the host took the
    /// poke within the ship's five seconds: the ship says so by naming the
    /// text in where it sends the reader back to (`&sent=`). `false` is not
    /// a refusal, only no word yet.
    pub fn comment_remote(&self, ship: &str, page: &str, body: &str) -> Result<bool, String> {
        let url = format!("{}/apps/lattice/comment-remote?ship={}&page={}", self.url, enc(ship), enc(page));
        let form = format!("body={}", enc(body));
        #[cfg(target_arch = "wasm32")]
        {
            // a browser follows the answer to the reader's page, and where it went is not shown to this code
            web::text(web::request("POST", &url, Some(web::FORM), None, Some(&form))).map(|_| true)
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let res = self.form_answer(ship_agent().post(&url).timeout(Duration::from_secs(40)).set("cookie", &self.cookie).set("content-type", "application/x-www-form-urlencoded").send_string(&form))?;
            Ok(res.header("location").is_some_and(|l| l.contains("&sent=")))
        }
    }

    /// Whether comments are on for a page, by the nearest setting at or above it.
    pub fn comments_on(&self, name: &str) -> Result<bool, String> {
        let r: Rendered = serde_json::from_str(&self.call("GET", &format!("page-source?name={}&render=1", enc(name)), None)?).map_err(|e| e.to_string())?;
        Ok(r.comments)
    }

    /// Whether orrery keeps a page, so that the ship refuses its saves.
    /// `None` where the ship does not say, which is every page but `orrery/map`.
    pub fn kept(&self, name: &str) -> Result<Option<bool>, String> {
        let r: Rendered = serde_json::from_str(&self.call("GET", &format!("page-source?name={}&render=1", enc(name)), None)?).map_err(|e| e.to_string())?;
        Ok(r.kept)
    }

    /// The page as the ship renders it to HTML: what its preview shows.
    /// Empty for a kind the ship does not render.
    pub fn rendered(&self, name: &str) -> Result<String, String> {
        let r: Rendered = serde_json::from_str(&self.call_in(60, "GET", &format!("page-source?name={}&render=1", enc(name)), None)?).map_err(|e| e.to_string())?;
        Ok(r.html)
    }

    /// Turns comments on or off at a page or folder.
    pub fn set_comments(&self, name: &str, on: bool) -> Result<(), String> {
        self.call("POST", &format!("page-comments?name={}&on={}", enc(name), if on { 1 } else { 0 }), Some("")).map(drop)
    }

    /// Posts the owner's comment on a page. The ship answers a form post
    /// with a redirect to the reader, which is not followed: that it
    /// answered so is the success (`form_answer`).
    pub fn comment(&self, page: &str, body: &str) -> Result<(), String> {
        #[cfg(target_arch = "wasm32")]
        {
            web::text(web::request("POST", &format!("{}/apps/lattice/comment?page={}", self.url, enc(page)), Some(web::FORM), None, Some(&format!("body={}", enc(body))))).map(drop)
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let res = ship_agent()
                .post(&format!("{}/apps/lattice/comment?page={}", self.url, enc(page)))
                .timeout(Duration::from_secs(30))
                .set("cookie", &self.cookie)
                .set("content-type", "application/x-www-form-urlencoded")
                .send_string(&format!("body={}", enc(body)));
            self.form_answer(res).map(drop)
        }
    }

    /// Comet comments held for the owner's yes, across every page, newest first.
    pub fn held(&self) -> Result<Vec<Comment>, String> {
        let i: Inbox = serde_json::from_str(&self.call_in(60, "GET", "held-comments", None)?).map_err(|e| e.to_string())?;
        Ok(i.items)
    }

    /// Approves or rejects one held comment.
    pub fn held_answer(&self, page: &str, id: &str, approve: bool) -> Result<(), String> {
        self.call("POST", &format!("comet-pending?page={}&id={}&do={}", enc(page), enc(id), if approve { "approve" } else { "reject" }), Some("")).map(drop)
    }

    /// What a page does with comets' comments: `open`, `held` or `off`.
    pub fn comets(&self, name: &str) -> Result<(String, Vec<Comment>), String> {
        let c: Comets = serde_json::from_str(&self.call("GET", &format!("page-comets?name={}", enc(name)), None)?).map_err(|e| e.to_string())?;
        // the held ones are this page's: the ship does not say so in each, since it was asked by page
        let pending = c.pending.into_iter().map(|m| Comment { page: name.to_owned(), ..m }).collect();
        Ok((if c.mode.is_empty() { "open".into() } else { c.mode }, pending))
    }

    pub fn set_comets(&self, name: &str, mode: &str) -> Result<(), String> {
        self.call("POST", &format!("page-comets?name={}&mode={}", enc(name), enc(mode)), Some("")).map(drop)
    }

    /// Fast combined inbox payload: held comments, activity notices, and edit
    /// access requests in a single round-trip (`/inbox`). Returns `Ok(None)`
    /// when an older ship answers 404 or a non-matching body so the caller can
    /// fall back to the independent split endpoints without retrying timeouts.
    pub fn inbox_fast(&self) -> Result<Option<InboxFast>, String> {
        match self.call_in(60, "GET", "inbox", None) {
            Ok(raw) => match serde_json::from_str::<InboxFast>(&raw) {
                Ok(v) => Ok(Some(v)),
                Err(_) => Ok(None),
            },
            Err(e) if e.starts_with("404") => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// The activity notices, newest first, each with whether it is read.
    pub fn notices(&self) -> Result<Vec<Notice>, String> {
        let n: Notices = serde_json::from_str(&self.call_in(60, "GET", "notify", None)?).map_err(|e| e.to_string())?;
        Ok(n.items)
    }

    /// Marks one notice read, or all of them with no id.
    pub fn notice_read(&self, id: Option<&str>) -> Result<(), String> {
        let q = id.map_or("all=1".to_owned(), |i| format!("id={}", enc(i)));
        self.call("POST", &format!("notify-read?{q}"), Some("")).map(drop)
    }

    /// How much waits in the inbox. Two directory reads on the ship, no bodies.
    pub fn waiting(&self) -> Result<Waiting, String> {
        serde_json::from_str(&self.call("GET", "notify-count", None)?).map_err(|e| e.to_string())
    }

    /// The asks for edit waiting here, and the ones this ship sent.
    pub fn asks(&self) -> Result<Asks, String> {
        serde_json::from_str(&self.call("GET", "access-requests", None)?).map_err(|e| e.to_string())
    }

    /// Approves an ask (that ship may then edit) or denies it.
    /// `sens` is the count of sensitive items confirmed by the owner; if the ship
    /// responds 409 with a sensitive count, returns `Ok(KnowGrant::Sens(n))`.
    pub fn ask_answer(&self, ship: &str, path: &str, approve: bool, sens: u32) -> Result<KnowGrant, String> {
        let q = format!(
            "access-answer?ship={}&path={}&do={}{}",
            enc(ship),
            enc(path),
            if approve { "approve" } else { "deny" },
            if sens > 0 { format!("&sens={sens}") } else { String::new() }
        );
        match self.call("POST", &q, Some("")) {
            Ok(body) => Ok(KnowGrant::Done(parse_granted_opt(&body))),
            Err(e) if e.starts_with("409") => match e.split_once(' ').and_then(|(_, b)| serde_json::from_str::<Conflict>(b).ok()).and_then(|c| c.sensitive) {
                Some(n) => Ok(KnowGrant::Sens(n)),
                None => Err(e),
            },
            Err(e) => Err(e),
        }
    }

    /// Asks a host for edit on what it shares read-only, with a note.
    pub fn ask_edit(&self, host: &str, path: &str, note: &str) -> Result<(), String> {
        self.call("POST", &format!("access-request?host={}&path={}", enc(host), enc(path)), Some(clip_note(note.trim()))).map(drop).map_err(|e| {
            if e.contains("too-old") {
                "this host's lattice is too old to take requests".into()
            } else if e.starts_with("504") {
                format!("{host} did not answer, so nothing was asked")
            } else {
                e
            }
        })
    }

    /// The pages and memories that link to a page, as the ship's link cache has them.
    pub fn backlinks(&self, name: &str) -> Result<BacklinkSet, String> {
        let b: Backlinks = serde_json::from_str(&self.call_in(60, "GET", &format!("page-backlinks?name={}", enc(name)), None)?).map_err(|e| e.to_string())?;
        Ok(BacklinkSet {
            pages: b.links.into_iter().filter(|l| l != name).collect(),
            memories: b.memories.into_iter().map(|m| m.trim_start_matches('/').to_owned()).filter(|m| !m.is_empty()).collect(),
        })
    }

    /// The pages and memories that link to a memory, as the ship's link cache has them.
    pub fn know_backlinks(&self, key: &str) -> Result<BacklinkSet, String> {
        let want = key.trim_start_matches('/');
        let b: Backlinks = serde_json::from_str(&self.call_in(60, "GET", &format!("know-backlinks?key={}", enc(want)), None)?).map_err(|e| e.to_string())?;
        Ok(BacklinkSet {
            pages: b.links,
            memories: b.memories.into_iter().map(|m| m.trim_start_matches('/').to_owned()).filter(|m| !m.is_empty() && m != want).collect(),
        })
    }

    /// Saves many pages in one request: name, kind and text for each. All
    /// of them or none, 200 at most. A page that exists is written over.
    pub fn save_batch(&self, items: &[(String, &str, String)]) -> Result<(), String> {
        let body: Vec<serde_json::Value> = items.iter().map(|(name, kind, body)| serde_json::json!({ "name": name, "type": kind, "body": body })).collect();
        self.call_in(120, "POST", "page-save-batch", Some(&serde_json::Value::Array(body).to_string())).map(drop)
    }

    /// Whether the ship can give map tiles, and how deep.
    pub fn tile_status(&self) -> Result<TileStatus, String> {
        serde_json::from_str(&self.call("GET", "tile-status", None)?).map_err(|e| e.to_string())
    }

    /// Sets the ship's Mapbox token, or clears it with an empty one. The
    /// ship never gives it back: it only says whether one is set.
    pub fn map_token(&self, token: &str) -> Result<(), String> {
        self.call("POST", "map-token", Some(token.trim())).map(drop).map_err(|e| if e.starts_with("400") { "that does not look like a Mapbox token".into() } else { e })
    }

    /// The address of a map tile on the ship, which fetches it from
    /// Mapbox with the owner's token and keeps nothing.
    pub fn tile_url(&self, style: &str, z: u32, x: u32, y: u32) -> String {
        format!("{}/apps/lattice/tile/{}/{z}/{x}/{y}", self.url, enc(style))
    }

    /// The templates the ship has, by name.
    pub fn templates(&self) -> Result<Vec<String>, String> {
        let t: Templates = serde_json::from_str(&self.call("GET", "template-list", None)?).map_err(|e| e.to_string())?;
        Ok(t.templates)
    }

    /// Makes a page, or a folder of pages, from a template. One save per
    /// page on the ship, so it is given time.
    pub fn template_new(&self, template: &str, rn: &RealName) -> Result<(), String> {
        self.call_in(120, "POST", &format!("template-new?template={}&name={}{}", enc(template), enc(&rn.name), rn.query()), Some("")).map(drop).map_err(|e| if e.starts_with("409") { "a page or folder by that name exists".into() } else { e })
    }

    /// Removes one comment.
    pub fn comment_delete(&self, page: &str, id: &str) -> Result<(), String> {
        self.call("POST", &format!("comment-del?page={}&id={}", enc(page), enc(id)), Some("")).map(drop)
    }

    /// The ships that are banned, in the ship's order.
    pub fn bans(&self) -> Result<Vec<String>, String> {
        serde_json::from_str(&self.call("GET", "banlist", None)?).map_err(|e| e.to_string())
    }

    /// Bans a ship (or `comets`): it is taken out of every group it is in
    /// and cannot be granted anything until it is unbanned.
    pub fn ban(&self, who: &str) -> Result<(), String> {
        self.call_in(120, "POST", &format!("ban?ship={}", enc(who)), Some("")).map(drop)
    }

    /// Lifts a ban. It gives back nothing the ban took.
    pub fn unban(&self, who: &str) -> Result<(), String> {
        self.call_in(120, "POST", &format!("unban?ship={}", enc(who)), Some("")).map(drop)
    }

    /// Lets `ship` read (`edit` false) or edit a page or folder. Answers
    /// whether the ship was told and whether the target is a folder: the grant
    /// holds either way.
    pub fn grant(&self, name: &str, ship: &str, edit: bool) -> Result<Granted, String> {
        let q = format!("share-file?name={}&ship={}&mode={}", enc(name), enc(ship), if edit { "edit" } else { "read" });
        // the ship tries to tell the other ship before it answers: about 30 s when that ship is not reachable
        serde_json::from_str(&self.call_in(120, "POST", &q, Some(""))?).map_err(|e| e.to_string())
    }

    /// Who holds a memory or a folder of memories, and how many sensitive
    /// memories a grant of it would carry. `key` has its leading slash.
    pub fn know_shares(&self, key: &str, dir: bool) -> Result<KnowShares, String> {
        serde_json::from_str(&self.call("GET", &format!("know-shares?key={}&dir={}", enc(key), u8::from(dir)), None)?).map_err(|e| e.to_string())
    }

    /// Lets a ship or a group read or edit a memory or a folder of them.
    /// `sens` is the count of sensitive memories the owner was shown: a
    /// ship that finds another answers 409 with the count, and that is `Ok(KnowGrant::Sens)`.
    pub fn know_grant(&self, key: &str, dir: bool, who: &Holder, edit: bool, sens: u32) -> Result<KnowGrant, String> {
        let q = format!("share-file?kind=know&name={}&dir={}&mode={}&{}{}", enc(key), u8::from(dir), if edit { "edit" } else { "read" }, who.query(), if sens > 0 { format!("&sens={sens}") } else { String::new() });
        match self.call_in(120, "POST", &q, Some("")) {
            Ok(body) => Ok(KnowGrant::Done(parse_granted_opt(&body))),
            Err(e) if e.starts_with("409") => match e.split_once(' ').and_then(|(_, b)| serde_json::from_str::<Conflict>(b).ok()).and_then(|c| c.sensitive) {
                Some(n) => Ok(KnowGrant::Sens(n)),
                None => Err(e),
            },
            Err(e) => Err(e),
        }
    }

    /// Takes back what `know_grant` gave.
    pub fn know_ungrant(&self, key: &str, dir: bool, who: &Holder) -> Result<(), String> {
        self.call_in(120, "POST", &format!("unshare-file?kind=know&name={}&dir={}&{}", enc(key), u8::from(dir), who.query()), Some("")).map(drop)
    }

    /// Takes back what `grant` gave.
    pub fn ungrant(&self, name: &str, ship: &str) -> Result<(), String> {
        self.call_in(120, "POST", &format!("unshare-file?name={}&ship={}", enc(name), enc(ship)), Some("")).map(drop)
    }

    /// Makes a new Markdown page. The ship answers 409 when the name is taken.
    #[cfg(test)]
    pub fn create(&self, name: &str) -> Result<(), String> {
        self.create_as(&RealName { name: name.to_owned(), dname: String::new(), dnames: String::new() })
    }

    /// Makes a new Markdown page at `rn.name`, shown under the names typed.
    pub fn create_as(&self, rn: &RealName) -> Result<(), String> {
        let title = if rn.dname.is_empty() { rn.name.rsplit('/').next().unwrap_or(&rn.name) } else { &rn.dname };
        self.call("POST", &format!("page-save?name={}&type=md&new=1&by=rune{}", enc(&rn.name), rn.query()), Some(&format!("# {title}\n"))).map(drop)
    }

    /// Makes an empty folder, shown under the names typed. Nested is fine, and one that is there already is no error.
    pub fn folder_new(&self, rn: &RealName) -> Result<(), String> {
        self.call("POST", &format!("folder-new?name={}{}", enc(&rn.name), rn.query()), Some("")).map(drop)
    }

    #[cfg(test)]
    pub fn rename(&self, from: &str, to: &str) -> Result<(), String> {
        self.rename_as(from, &RealName { name: to.to_owned(), dname: String::new(), dnames: String::new() }).map(drop)
    }

    /// Moves a page or folder to `rn.name`, shown under the names typed. A
    /// plain path clears the name the old one was shown under.
    /// Moving a large folder takes minutes on the ship (matching `move-job-ttl`),
    /// so this waits up to 10 minutes instead of the 30-second default.
    /// Returns any empty source folders the ship pruned (`pruned` in `/page-move`'s JSON).
    pub fn rename_as(&self, from: &str, rn: &RealName) -> Result<Vec<String>, String> {
        self.rename_as_rev(from, rn).map(|(pruned, _)| pruned)
    }

    /// Moves a page or folder to `rn.name` and returns `(pruned, rev)` from `/page-move`'s JSON.
    pub fn rename_as_rev(&self, from: &str, rn: &RealName) -> Result<(Vec<String>, Option<u64>), String> {
        let q = if rn.dname.is_empty() { format!("&dname={}", rn.query()) } else { rn.query() };
        self.call_in(600, "POST", &format!("page-move?from={}&to={}{q}", enc(from), enc(&rn.name)), Some("")).map(|raw| parse_move_result(&raw))
    }

    /// Deletes a page alone: the pages under it stay (`+page-del-run`, a page-del with no `tree`).
    pub fn delete(&self, name: &str) -> Result<(), String> {
        self.call("POST", &format!("page-del?name={}", enc(name)), Some("")).map(drop)
    }

    /// Deletes a folder with all in it. A page-only delete of a name whose page is gone is refused
    /// (409), so a folder left by one is only deleted with `tree=1`.
    pub fn delete_tree(&self, name: &str) -> Result<(), String> {
        self.call_in(300, "POST", &format!("page-del?name={}&tree=1", enc(name)), Some("")).map(drop)
    }

    /// Reads an arbitrary local ball grub (`/grub-source?path=...`).
    pub fn grub_source(&self, path: &str) -> Result<GrubSource, String> {
        let raw = self.call("GET", &format!("grub-source?path={}", enc(path)), None)?;
        serde_json::from_str(&raw).map_err(|e| e.to_string())
    }

    /// Saves an arbitrary editable ball grub (`/grub-save?path=...`).
    pub fn grub_save(&self, path: &str, body: &str) -> Result<(), String> {
        self.call("POST", &format!("grub-save?path={}", enc(path)), Some(body)).map(drop)
    }

    /// Reads ship-side page compilation/evaluation errors (`GET /page-errors?name=...`).
    /// Returns an empty string when the page has no errors or when the route is absent.
    pub fn page_errors(&self, name: &str) -> Result<String, String> {
        match self.call("GET", &format!("page-errors?name={}", enc(name)), None) {
            Ok(t) => Ok(t.trim().to_owned()),
            Err(e) if e.starts_with("404") => Ok(String::new()),
            Err(e) => Err(e),
        }
    }

    /// Polls `/tree-job` for an active ship-side folder job or a recently dropped job.
    pub fn tree_job(&self) -> Result<TreeJob, String> {
        let raw = self.call_in(10, "GET", "tree-job", None)?;
        serde_json::from_str(&raw).map_err(|e| e.to_string())
    }

    /// Lists all skills on the ship (`GET /skills`).
    pub fn skills_list(&self) -> Result<Vec<crate::skills::SkillRow>, String> {
        #[derive(Deserialize)]
        struct Row {
            #[serde(default)]
            name: String,
            #[serde(default)]
            description: String,
            #[serde(default)]
            tags: Vec<String>,
            #[serde(default)]
            updated: String,
            #[serde(default)]
            author: String,
            #[serde(default)]
            sensitive: bool,
            #[serde(default)]
            superseded_by: Option<String>,
            #[serde(default)]
            files: usize,
        }
        #[derive(Deserialize)]
        struct Wrap {
            #[serde(default)]
            skills: Vec<Row>,
        }
        let raw = self.call("GET", "skills", None)?;
        let w: Wrap = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
        Ok(w.skills
            .into_iter()
            .map(|r| crate::skills::SkillRow {
                name: r.name,
                description: r.description,
                tags: r.tags,
                updated: r.updated,
                author: r.author,
                sensitive: r.sensitive,
                superseded_by: r.superseded_by,
                files: r.files,
            })
            .collect())
    }

    /// Reads one skill (`GET /skill?name=...`).
    pub fn skill_read(&self, name: &str) -> Result<crate::skills::SkillDetail, String> {
        #[derive(Deserialize)]
        struct FileRow {
            #[serde(default)]
            path: String,
            #[serde(default)]
            bytes: usize,
        }
        #[derive(Deserialize)]
        struct Detail {
            #[serde(default)]
            name: String,
            #[serde(default)]
            description: String,
            #[serde(default)]
            body: String,
            #[serde(default)]
            tags: Vec<String>,
            #[serde(default)]
            updated: String,
            #[serde(default)]
            author: String,
            #[serde(default)]
            sensitive: bool,
            #[serde(default)]
            superseded_by: Option<String>,
            #[serde(default)]
            files: Vec<FileRow>,
        }
        let raw = self.call("GET", &format!("skill?name={}", enc(name)), None)?;
        let d: Detail = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
        Ok(crate::skills::SkillDetail {
            name: if d.name.is_empty() { name.to_owned() } else { d.name },
            description: d.description,
            body: d.body,
            tags: d.tags,
            updated: d.updated,
            author: d.author,
            sensitive: d.sensitive,
            superseded_by: d.superseded_by,
            files: d.files.into_iter().map(|f| crate::skills::SkillFile { path: f.path, bytes: f.bytes }).collect(),
        })
    }

    /// Reads an auxiliary file attached to a skill (`GET /skill-file?name=...&path=...`).
    pub fn skill_file(&self, name: &str, path: &str) -> Result<(String, String), String> {
        #[derive(Deserialize)]
        struct Resp {
            #[serde(default)]
            body: String,
            #[serde(default)]
            updated: String,
        }
        let raw = self.call("GET", &format!("skill-file?name={}&path={}", enc(name), enc(path)), None)?;
        let r: Resp = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
        Ok((r.body, r.updated))
    }

    /// Saves `SKILL.md` or an attached file (`POST /skill-save?...`). Returns `true` if conflicted.
    pub fn skill_save(&self, name: &str, path: &str, body: &str, expected_updated: Option<&str>, sensitive: Option<bool>) -> Result<bool, String> {
        #[derive(Deserialize, Default)]
        struct Resp {
            #[serde(default)]
            conflicted: bool,
        }
        let mut q = format!("skill-save?name={}&path={}", enc(name), enc(path));
        if let Some(exp) = expected_updated.filter(|s| !s.is_empty()) {
            q.push_str("&expected_updated=");
            q.push_str(&enc(exp));
        }
        if let Some(sens) = sensitive {
            q.push_str(if sens { "&sensitive=1" } else { "&sensitive=0" });
        }
        let raw = self.call("POST", &q, Some(if body.is_empty() { "\n" } else { body }))?;
        let r: Resp = serde_json::from_str(&raw).unwrap_or_default();
        Ok(r.conflicted)
    }

    /// Adds (`on == true`) or removes (`on == false`) a tag on a skill.
    pub fn skill_tag(&self, name: &str, tag: &str, on: bool) -> Result<(), String> {
        let route = if on { "skill-tag" } else { "skill-untag" };
        self.call("POST", &format!("{route}?name={}&tag={}", enc(name), enc(tag)), Some("")).map(drop)
    }

    /// Soft-deletes a skill to the trash (`POST /skill-delete?name=...`).
    pub fn skill_delete(&self, name: &str) -> Result<(), String> {
        self.call("POST", &format!("skill-delete?name={}", enc(name)), Some("")).map(drop)
    }

    /// Lists deleted skills in the trash (`GET /skill-trash`).
    pub fn skill_trash(&self) -> Result<Vec<crate::skills::SkillTrashRow>, String> {
        #[derive(Deserialize)]
        struct Row {
            #[serde(default)]
            name: String,
            #[serde(default)]
            updated: String,
        }
        #[derive(Deserialize)]
        struct Wrap {
            #[serde(default)]
            skills: Vec<Row>,
        }
        let raw = self.call("GET", "skill-trash", None)?;
        let w: Wrap = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
        Ok(w.skills.into_iter().map(|r| crate::skills::SkillTrashRow { name: r.name, updated: r.updated }).collect())
    }

    /// Restores a deleted skill from the trash (`POST /skill-restore?name=...`).
    pub fn skill_restore(&self, name: &str) -> Result<(), String> {
        self.call("POST", &format!("skill-restore?name={}", enc(name)), Some("")).map(drop)
    }

    /// Deletes an attached file from a skill (`POST /skill-file-delete?name=...&path=...`).
    pub fn skill_file_delete(&self, name: &str, path: &str) -> Result<(), String> {
        self.call("POST", &format!("skill-file-delete?name={}&path={}", enc(name), enc(path)), Some("")).map(drop)
    }

    /// Lists revisions of a skill (`GET /skill-history?name=...`).
    pub fn skill_history(&self, name: &str) -> Result<Vec<crate::skills::SkillRev>, String> {
        #[derive(Deserialize)]
        struct Row {
            #[serde(default)]
            rev: u64,
            #[serde(default)]
            updated: String,
        }
        #[derive(Deserialize)]
        struct Wrap {
            #[serde(default)]
            revisions: Vec<Row>,
        }
        let raw = self.call("GET", &format!("skill-history?name={}", enc(name)), None)?;
        let w: Wrap = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
        let mut revs: Vec<crate::skills::SkillRev> = w.revisions.into_iter().map(|r| crate::skills::SkillRev { rev: r.rev, updated: r.updated }).collect();
        // app.hoon returns revisions oldest first; sort newest first so recent revisions appear first
        revs.sort_by_key(|r| std::cmp::Reverse(r.rev));
        Ok(revs)
    }

    /// Reads one historical revision of a skill (`GET /skill-read-at?name=...&rev=...`).
    pub fn skill_read_at(&self, name: &str, rev: u64) -> Result<(String, String, String), String> {
        #[derive(Deserialize)]
        struct Resp {
            #[serde(default)]
            body: String,
            #[serde(default)]
            description: String,
            #[serde(default)]
            updated: String,
        }
        let raw = self.call("GET", &format!("skill-read-at?name={}&rev={rev}", enc(name)), None)?;
        let r: Resp = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
        Ok((r.body, r.description, r.updated))
    }
}

/// Payload from `GET /grub-source?path=...`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct GrubSource {
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub blot: String,
    #[serde(default)]
    pub editable: bool,
    #[serde(default)]
    pub text: String,
}

/// Deserializes either a JSON string or JSON integer as a string token.
fn string_or_num<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(match serde_json::Value::deserialize(d)? {
        serde_json::Value::String(s) => s,
        serde_json::Value::Number(n) => n.to_string(),
        _ => String::new(),
    })
}

/// Dropped async folder job descriptor reported by `GET /tree-job`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct DroppedJob {
    #[serde(default)]
    pub job: String,
    #[serde(default)]
    pub path: String,
    #[serde(default, deserialize_with = "string_or_num")]
    pub at: String,
}

/// Status payload from `GET /tree-job`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct TreeJob {
    #[serde(default)]
    pub job: Option<String>,
    #[serde(default)]
    pub dropped: Option<DroppedJob>,
}

/// Percent-encodes a query value: everything but unreserved characters.
pub fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Parses `GET /apps/lattice/orrery-status` JSON (`{"installed":bool,"used":bool}`).
pub(crate) fn parse_orrery_status(text: &str) -> Option<(bool, bool)> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    let obj = v.as_object()?;
    let installed = obj.get("installed")?.as_bool()?;
    let used = obj.get("used")?.as_bool()?;
    Some((installed, used))
}

/// Whether a parsed `/apps/lattice/orrery-status` response allows Orrery UI.
pub(crate) fn orrery_status_allows(installed: bool, used: bool, show_orrery: bool) -> bool {
    installed && (used || show_orrery)
}

/// Whether `text` parses as a JSON object (rejects HTML fallbacks and login redirects).
pub(crate) fn is_json_object(text: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(text).is_ok_and(|v| v.is_object())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_upload_sends_a_file_to_the_bucket_and_makes_the_page_that_shows_it() {
        use crate::upload::{Item, Media, Plan, Source};
        let (s3, sent) = serve(|r| if r.body == "refuse me" { answer("403 Forbidden", "", b"<Error>AccessDenied</Error>") } else { ok("") });
        let creds = serde_json::json!({ "storage-update": { "credentials": { "endpoint": s3, "access-key-id": "KEYID", "secret-access-key": "HUSH" } } }).to_string();
        let config = r#"{"storage-update":{"configuration":{"current-bucket":"bkt","region":"us-east-1"}}}"#;
        let (url, asked) = serve(move |r| match r.path.as_str() {
            "/~/scry/storage/credentials.json" => ok(&creds),
            "/~/scry/storage/configuration.json" => ok(config),
            p if p.contains("name=there") => answer("409 Conflict", "", b"exists"),
            p if p.contains("page-save?") => ok(r#"{"rev":4}"#),
            _ => ok("{}"),
        });
        let c = Conn { url, cookie: "urbauth-~zod=mine".into() };
        let dir = std::env::temp_dir().join(format!("lattice-rune-s3-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = |rel: &str, name: &str, body: &str| {
            std::fs::write(dir.join(rel), body).unwrap();
            Media { rel: rel.into(), name: name.into(), size: body.len() as u64, src: Source::Path(dir.join(rel)) }
        };
        let plan = |media| Plan { items: vec![Item { name: "day".into(), kind: "md", body: "hi".into() }], media, skipped: vec![] };
        let news = std::cell::RefCell::new(Vec::new());
        let media = vec![file("song.mp3", "song", "la la"), file("no.png", "no", "refuse me"), file("old.png", "there", "x"), file("a.zip", "a", "zip"), Media { size: 1, ..file("grew.log", "grew", "more") }];
        let (op, pics) = crate::upload_all(&c, plan(media), |t| news.borrow_mut().push(t)).unwrap();
        let crate::Op::Uploaded { made, skipped, failed: 0, err: None } = op else { panic!("it was uploaded") };
        assert_eq!(made.iter().map(|p| (p.name.as_str(), p.rev)).collect::<Vec<_>>(), [("day", 1), ("song", 4), ("a", 4)]);
        assert_eq!(pics, ["song"], "a page with only a link in it loads nothing from outside");
        assert_eq!((skipped.len(), skipped[0].as_str(), skipped[2].as_str()), (3, "no.png (the S3 bucket refused it, HTTP 403)", "grew.log (it changed after it was picked)"));
        assert!(skipped[1].starts_with(&format!("old.png (it is in the S3 bucket at {s3}/bkt/lattice/")) && skipped[1].ends_with(".png, but its page was not saved: there is a page there already)"), "{}", skipped[1]);
        assert_eq!(news.borrow()[0], "uploading to S3 1/5: song.mp3");
        let put = sent.lock().unwrap()[0].clone();
        assert!(put.head.starts_with("PUT /bkt/lattice/") && put.path.contains(".mp3?X-Amz-Algorithm="), "{}", put.head);
        assert_eq!((put.body.as_str(), put.cookie()), ("la la", ""), "the bucket is not given the ship's session");
        assert!(put.head.to_lowercase().contains("content-type: audio/mpeg") && !put.head.contains("HUSH"));
        assert!(made[1].body.starts_with(&format!("# song.mp3\n\n![song.mp3]({s3}/bkt/lattice/")) && !made[1].body.contains("X-Amz"), "{}", made[1].body);
        assert!(asked.lock().unwrap().iter().any(|a| a.path.contains("name=song") && a.path.contains("new=1")), "it never writes over a page");

        // no storage set up: the pages still go
        let (url, _) = serve(|r| if r.path.contains("/storage/") { answer("404 Not Found", "", b"") } else { ok("{}") });
        let (op, pics) = crate::upload_all(&Conn { url, cookie: String::new() }, plan(vec![file("song.mp3", "song", "la la")]), |_| {}).unwrap();
        let crate::Op::Uploaded { made, skipped, .. } = op else { panic!("it was uploaded") };
        assert_eq!((made.len(), pics.len()), (1, 0));
        assert_eq!(skipped, ["song.mp3 (S3 storage is not configured on this ship)"]);

        // the second fifty pages fail: the file is not sent, and is named
        let (url, asked) = serve(|r| if r.body.contains("p60") { answer("500 Internal Server Error", "", b"boom") } else { ok("{}") });
        let items = (0..61).map(|i| Item { name: format!("p{i}"), kind: "md", body: "x".into() }).collect();
        let (op, _) = crate::upload_all(&Conn { url, cookie: String::new() }, Plan { items, media: vec![file("song.mp3", "song", "la la")], skipped: vec![] }, |_| {}).unwrap();
        let crate::Op::Uploaded { made, skipped, failed: 11, err: Some(_) } = op else { panic!("eleven pages failed") };
        assert_eq!((made.len(), skipped), (50, vec!["song.mp3 (not sent)".to_owned()]));
        assert!(!asked.lock().unwrap().iter().any(|a| a.path.contains("/storage/")));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// One request a stand-in ship was sent.
    #[derive(Clone, Debug)]
    struct Asked {
        path: String,
        head: String,
        body: String,
    }

    impl Asked {
        fn cookie(&self) -> &str {
            self.head.lines().find_map(|h| h.strip_prefix("cookie: ").or_else(|| h.strip_prefix("Cookie: "))).unwrap_or("")
        }
    }

    /// A stand-in ship on this computer alone, answering each request with what `h` gives, raw. Its address, and what it was asked.
    fn serve(h: impl Fn(&Asked) -> Vec<u8> + Send + Sync + 'static) -> (String, std::sync::Arc<std::sync::Mutex<Vec<Asked>>>) {
        use std::io::{Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}", l.local_addr().unwrap().port());
        let log = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let (log2, h) = (log.clone(), std::sync::Arc::new(h));
        std::thread::spawn(move || {
            for s in l.incoming() {
                let Ok(mut s) = s else { continue };
                let (h, log) = (h.clone(), log2.clone());
                std::thread::spawn(move || {
                    let (mut buf, mut b) = (Vec::new(), [0u8; 4096]);
                    let end = loop {
                        match s.read(&mut b) {
                            Ok(0) | Err(_) => return,
                            Ok(n) => buf.extend_from_slice(&b[..n]),
                        }
                        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                            break i;
                        }
                    };
                    let head = String::from_utf8_lossy(&buf[..end]).into_owned();
                    let len = head.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0))).unwrap_or(0);
                    while buf.len() < end + 4 + len {
                        match s.read(&mut b) {
                            Ok(0) | Err(_) => break,
                            Ok(n) => buf.extend_from_slice(&b[..n]),
                        }
                    }
                    let mut first = head.lines().next().unwrap_or("").split(' ');
                    let asked = Asked { path: first.nth(1).unwrap_or("").to_owned(), head: head.clone(), body: String::from_utf8_lossy(&buf[(end + 4).min(buf.len())..]).into_owned() };
                    let out = h(&asked);
                    log.lock().unwrap().push(asked);
                    let _ = s.write_all(&out);
                    let _ = s.flush();
                });
            }
        });
        (url, log)
    }

    fn answer(code: &str, extra: &str, body: &[u8]) -> Vec<u8> {
        let mut out = format!("HTTP/1.1 {code}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n{extra}\r\n", body.len()).into_bytes();
        out.extend_from_slice(body);
        out
    }

    fn ok(body: &str) -> Vec<u8> {
        answer("200 OK", "", body.as_bytes())
    }

    /// All a chat request heard, waited for to its end.
    fn heard_all(st: &AiStream) -> Vec<AiHeard> {
        let mut out = Vec::new();
        for _ in 0..500 {
            out.extend(st.take());
            if matches!(out.last(), Some(AiHeard::Answer(..) | AiHeard::End | AiHeard::Broke | AiHeard::Away)) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        out
    }

    fn streamed(body: &str) -> Vec<u8> {
        format!("HTTP/1.1 200 OK\r\ncontent-type: text/event-stream; charset=utf-8\r\nconnection: close\r\n\r\n{body}").into_bytes()
    }

    #[test]
    fn an_ai_answer_is_heard_as_it_is_streamed_with_its_last_event_whole() {
        let (url, log) = serve(|_| streamed("event: delta\r\ndata: {\"text\":\"caf\u{e9}\"}\r\n\r\n: beat\n\nevent: done\ndata: {}"));
        let st = conn(&url, "~zod").ai_ask(r#"{"prompt":"hi"}"#.into(), None);
        let ev = |n: &str, d: &str| AiHeard::Event(n.into(), d.into());
        assert_eq!(heard_all(&st), [ev("delta", "{\"text\":\"caf\u{e9}\"}"), ev("done", "{}"), AiHeard::End]);
        let asked = &log.lock().unwrap()[0];
        assert_eq!((asked.path.as_str(), asked.body.as_str()), ("/apps/grubbery/helper/stream", r#"{"prompt":"hi"}"#));
        assert!(asked.head.to_lowercase().contains("content-type: application/json") && asked.head.contains("urbauth-~zod"), "{}", asked.head);
        // a character cut between two reads is not lost, and a read that fails is said
        let parts = std::cell::RefCell::new(vec![Err(()), Ok(b"\xa9\n\n".to_vec()), Ok(b"event: delta\ndata: \xc3".to_vec())]);
        let out = std::cell::RefCell::new(Vec::new());
        ai_events(|| parts.borrow_mut().pop().unwrap(), || false, |h| out.borrow_mut().push(h));
        assert_eq!(out.into_inner(), [ev("delta", "\u{e9}"), AiHeard::Broke]);
    }

    #[test]
    fn an_ai_helper_that_does_not_stream_is_asked_for_the_whole_answer() {
        let (url, _) = serve(|a| if a.path.ends_with("/stream") { answer("404 Not Found", "", b"") } else { ok(r#"{"answer":"yes"}"#) });
        assert_eq!(heard_all(&conn(&url, "~zod").ai_ask("{}".into(), None)), [AiHeard::Answer(200, r#"{"answer":"yes"}"#.into())]);
        let (url, _) = serve(|_| answer("402 Payment Required", "", br#"{"error":"no credit"}"#));
        assert_eq!(heard_all(&conn(&url, "~zod").ai_ask("{}".into(), None)), [AiHeard::Answer(402, r#"{"error":"no credit"}"#.into())]);
        assert_eq!(heard_all(&conn("http://127.0.0.1:1", "~zod").ai_ask("{}".into(), None)), [AiHeard::Away]);
    }

    #[test]
    fn a_page_in_a_sensitive_folder_counts_as_sensitive_and_a_failed_look_is_no_answer() {
        let (url, log) = serve(|a| match a.path.rsplit('=').next().unwrap_or("") {
            "keep" => ok(r#"{"on":true}"#),
            "gone" => answer("500 Oops", "", b""),
            _ => ok(r#"{"on":false}"#),
        });
        let c = conn(&url, "~zod");
        assert_eq!(c.sensitive_above("keep/a/b"), Ok(true));
        assert_eq!(log.lock().unwrap().len(), 3);
        assert_eq!(c.sensitive_above("open/a"), Ok(false));
        assert!(c.sensitive_above("gone/a").is_err());
    }

    fn conn(url: &str, ship: &str) -> Conn {
        Conn { url: url.to_owned(), cookie: format!("urbauth-{ship}=0v7.of{}", &ship[1..]) }
    }

    /// The app's own folder for one test, on that test's thread, until it is dropped.
    struct Home(std::path::PathBuf);

    impl Home {
        fn new(tag: &str) -> Home {
            let dir = std::env::temp_dir().join(format!("lr-home-{tag}-{}", std::process::id())).join("lattice-rune");
            let _ = std::fs::remove_dir_all(dir.parent().unwrap());
            std::fs::create_dir_all(&dir).unwrap();
            TEST_CONFIG.with(|t| *t.borrow_mut() = Some(dir.clone()));
            Home(dir)
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            TEST_CONFIG.with(|t| *t.borrow_mut() = None);
            let _ = std::fs::remove_dir_all(self.0.parent().unwrap());
        }
    }

    #[test]
    fn what_is_kept_for_a_ship_is_never_read_or_sent_for_another_that_answers_at_its_address() {
        let _home = Home::new("same-address");
        let (url, log) = serve(|r| if r.path.contains("page-save") { ok(r#"{"rev":9,"conflicted":false,"kept":""}"#) } else { ok("{}") });
        let (zod, bus) = (conn(&url, "~zod"), conn(&url, "~bus"));
        // ~zod wrote and deleted with the ship away, and was signed out of: what waits is left
        let mut q = Queue::new();
        enqueue(&mut q, &Page { name: "diary".into(), body: "what ~zod wrote with the ship away".into(), kind: "md".into(), rev: 3 }, Some(3), false, 1);
        zod.store_queue(&q).unwrap();
        zod.store_ops(&[QueuedOp::Del("drafts".into())]).unwrap();
        zod.keep_tree(vec![Node { path: "diary".into(), page: true, kind: "md".into(), rev: 3, body: Some("~zod's diary".into()), ..Node::default() }]).unwrap();
        let mut p = Prefs::load_for(&url, "~zod");
        p.last = "diary".into();
        p.save();
        // another ship answers at the address and is signed in to: none of it is that ship's
        assert!(bus.queue().is_empty() && bus.ops().is_empty() && bus.kept_tree().is_none());
        assert_eq!(Prefs::load_for(&url, "~bus").last, "");
        assert_eq!(bus.send_waiting(&std::sync::atomic::AtomicBool::new(false)), 0);
        assert!(log.lock().unwrap().is_empty(), "nothing of ~zod's is sent under ~bus's session: {:?}", log.lock().unwrap());
        // and what ~bus keeps does not go over ~zod's
        bus.keep_tree(vec![Node { path: "home".into(), page: true, ..Node::default() }]).unwrap();
        bus.store_queue(&Queue::new()).unwrap();
        bus.store_ops(&[]).unwrap();
        // it all still waits for ~zod, and goes to ~zod under its own session
        assert_eq!((zod.queue(), zod.ops()), (q, vec![QueuedOp::Del("drafts".into())]));
        assert_eq!(zod.kept_tree().unwrap().0.nodes[0].body.as_deref(), Some("~zod's diary"));
        assert_eq!(Prefs::load_for(&url, "~zod").last, "diary");
        zod.send_waiting(&std::sync::atomic::AtomicBool::new(false));
        let sent = log.lock().unwrap().clone();
        assert!(sent.iter().any(|r| r.path.contains("page-del?name=drafts")) && sent.iter().any(|r| r.path.contains("page-save?name=diary") && r.body == "what ~zod wrote with the ship away"), "{sent:?}");
        assert!(sent.iter().all(|r| r.cookie() == zod.cookie), "{sent:?}");
        assert!(zod.queue().is_empty() && zod.ops().is_empty());
        let _ = bg_sent(&url, zod.ship(), true);
    }

    #[test]
    fn files_kept_under_an_address_alone_go_to_the_ship_signed_in_there_and_to_no_other() {
        let home = Home::new("old-names");
        let dir = home.0.clone();
        // as the version before left them: each file named for an address, with nothing in it to say whose it is
        let waiting = |body: &str| format!(r#"{{"diary":{{"kind":"md","body":"{body}","base":3,"is_new":false,"at":1}}}}"#);
        let old = |what: &str, key: &str, text: &str| std::fs::write(dir.join(format!("{what}-{key}.json")), text).unwrap();
        old("waiting", "http---ship-example-8080", &waiting("zod's edit"));
        old("ops", "http---ship-example-8080", r#"[{"Del":"drafts"}]"#);
        old("kept", "http---ship-example-8080", r#"{"nodes":[{"path":"diary","page":true,"kind":"md","rev":3,"body":"zod's diary"}],"since":""}"#);
        old("prefs", "http---ship-example-8080", r#"{"last":"diary","theme":"dark"}"#);
        // a ship signed out of before the change, whose edit still waits
        old("waiting", "http---gone-example", &waiting("of a ship signed out of"));
        // two addresses signed in that made one name
        old("waiting", "https---my-ship-example", &waiting("of one of the two"));
        let mut all = crate::accounts::Accounts::default();
        all.put("https://my.ship.example", "urbauth-~nec=0v1", 1);
        all.put("https://my-ship.example", "urbauth-~bud=0v1", 1);
        all.put("http://ship.example:8080", "urbauth-~zod=0v1", 1);
        crate::accounts::store_at(&dir, &all).unwrap();

        let zod = conn("http://ship.example:8080", "~zod");
        assert_eq!(zod.queue()["diary"].body, "zod's edit");
        assert_eq!(zod.ops(), [QueuedOp::Del("drafts".into())]);
        assert_eq!(zod.kept_tree().unwrap().0.nodes[0].body.as_deref(), Some("zod's diary"));
        assert_eq!(Prefs::load_for(&zod.url, "~zod").last, "diary");
        assert!(!dir.join("waiting-http---ship-example-8080.json").exists(), "it was moved, not copied");
        // another ship at that address is given none of it
        assert!(conn("http://ship.example:8080", "~bus").queue().is_empty());
        // the two that shared a name: which one wrote it cannot be told, so neither is given it
        assert!(conn("https://my.ship.example", "~nec").queue().is_empty() && conn("https://my-ship.example", "~bud").queue().is_empty());
        assert_eq!(std::fs::read_to_string(dir.join("waiting-https---my-ship-example.json")).unwrap(), waiting("of one of the two"));
        // a ship signed in later at the address of the one signed out of is not given what was left, and the file stays as it was
        all.put("http://gone.example", "urbauth-~bus=0v1", 2);
        crate::accounts::store_at(&dir, &all).unwrap();
        assert!(conn("http://gone.example", "~bus").queue().is_empty() && conn("http://gone.example", "~bus").ops().is_empty());
        assert_eq!(std::fs::read_to_string(dir.join("waiting-http---gone-example.json")).unwrap(), waiting("of a ship signed out of"));
    }

    #[test]
    fn a_fresh_folder_gives_nothing_away_to_the_first_ship_signed_in() {
        // the first run of this version with nobody signed in, and files left from before
        let home = Home::new("old-names-signed-out");
        std::fs::write(home.0.join("waiting-http---ship-example-8080.json"), r#"{"diary":{"kind":"md","body":"x","base":3}}"#).unwrap();
        assert_eq!(Prefs::load().last, "", "the first thing a window with no ship reads");
        let mut all = crate::accounts::Accounts::default();
        all.put("http://ship.example:8080", "urbauth-~bus=0v1", 1);
        crate::accounts::store_at(&home.0, &all).unwrap();
        assert!(conn("http://ship.example:8080", "~bus").queue().is_empty());
        assert!(home.0.join("waiting-http---ship-example-8080.json").exists());
    }

    #[test]
    fn a_save_an_older_version_keeps_after_the_names_changed_is_taken_in_or_said() {
        let home = Home::new("older-after");
        let dir = home.0.clone();
        let mut all = crate::accounts::Accounts::default();
        all.put("http://ship.example:8080", "urbauth-~zod=0v1", 1);
        all.put("https://my.ship.example", "urbauth-~nec=0v1", 1);
        all.put("https://my-ship.example", "urbauth-~bud=0v1", 1);
        crate::accounts::store_at(&dir, &all).unwrap();
        let zod = conn("http://ship.example:8080", "~zod");
        // the new version's first look: the names change, and the mark is written
        assert!(zod.queue().is_empty() && dir.join(NAMED_BY_SHIP).exists());
        // an older version's window, still open or run again, keeps saves with the ship away as it always did: after the mark
        let after = std::fs::metadata(dir.join(NAMED_BY_SHIP)).unwrap().modified().unwrap() + Duration::from_secs(2);
        let old = |what: &str, key: &str, text: &str| {
            let p = dir.join(format!("{what}-{key}.json"));
            std::fs::write(&p, text).unwrap();
            std::fs::File::options().write(true).open(&p).unwrap().set_modified(after).unwrap();
        };
        old("waiting", "http---ship-example-8080", r#"{"diary":{"kind":"md","body":"typed in the old window","base":3,"is_new":false,"at":1}}"#);
        old("ops", "http---ship-example-8080", r#"[{"Del":"drafts"}]"#);
        // and one for an address two signed-in ships make: whose it is cannot be told
        old("waiting", "https---my-ship-example", r#"{"plan":{"kind":"md","body":"of one of the two","base":1,"is_new":false,"at":1}}"#);
        // the next start takes in the one it can tell, and says the one it cannot
        let left = adopt_late();
        assert_eq!(zod.queue()["diary"].body, "typed in the old window", "a save the older version kept after the change is read");
        assert_eq!(zod.ops(), [QueuedOp::Del("drafts".into())]);
        assert!(!dir.join("waiting-http---ship-example-8080.json").exists() && !dir.join("ops-http---ship-example-8080.json").exists());
        assert_eq!(left, [dir.join("waiting-https---my-ship-example.json")], "the one whose ship cannot be told is said, not left unseen");
        assert!(conn("https://my.ship.example", "~nec").queue().is_empty() && conn("https://my-ship.example", "~bud").queue().is_empty(), "and given to neither");
        // one kept again while this ship has saves of its own waiting is not merged in over them: it is said
        old("waiting", "http---ship-example-8080", r#"{"diary":{"kind":"md","body":"typed in the old window again","base":3,"is_new":false,"at":2}}"#);
        assert_eq!(adopt_late().len(), 2);
        assert_eq!(zod.queue()["diary"].body, "typed in the old window");
        // one left from before the change (older than the mark) is never given to a ship signed in since
        let before = std::fs::metadata(dir.join(NAMED_BY_SHIP)).unwrap().modified().unwrap() - Duration::from_secs(60);
        let p = dir.join("waiting-http---gone-example.json");
        std::fs::write(&p, r#"{"x":{"kind":"md","body":"of a ship signed out of","base":1}}"#).unwrap();
        std::fs::File::options().write(true).open(&p).unwrap().set_modified(before).unwrap();
        all.put("http://gone.example", "urbauth-~bus=0v1", 2);
        crate::accounts::store_at(&dir, &all).unwrap();
        assert!(adopt_late().contains(&p));
        assert!(conn("http://gone.example", "~bus").queue().is_empty() && p.exists());
    }

    #[test]
    fn two_addresses_or_two_ships_never_make_one_file_name() {
        let differ = |a: (&str, &str), b: (&str, &str)| assert_ne!(ship_key(a.0, a.1), ship_key(b.0, b.1), "{a:?} {b:?}");
        differ(("https://my.ship.example", "~zod"), ("https://my-ship.example", "~zod"));
        differ(("https://\u{65e5}\u{672c}.example", "~zod"), ("https://\u{4e2d}\u{56fd}.example", "~zod"));
        differ(("https://ship.example", "~zod"), ("https://ship.example", "~bus"));
        differ(("http://ship.example:80", "~zod"), ("http://ship.example/80", "~zod"));
        // the mark between the two parts cannot be made by either part
        differ(("b", "~zod+a"), ("a+b", "~zod"));
        differ(("http://a%2Fb", "~zod"), ("http://a/b", "~zod"));
        assert_eq!(ship_key("http://ship.example:8080", "~zod"), "~zod+http%3A%2F%2Fship.example%3A8080");
        // a long address still makes a name a file can have, and its own
        let long = |end: &str| format!("https://{}.example/{end}", "\u{65e5}".repeat(60));
        differ((&long("a"), "~zod"), (&long("b"), "~zod"));
        assert!(format!("waiting-{}.json", ship_key(&long("a"), "~sampel-palnet-sampel-palnet")).len() < 255);
        // and no name made now is one made before
        assert!(!ship_key("http://x", "~zod").chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));
    }

    #[test]
    fn a_form_the_ship_sends_to_its_sign_in_page_is_not_taken_as_posted() {
        // as a ship answers while lattice is being put in or started, and as whatever stands in front of it answers when its own session ends
        for to in ["/~/login?redirect=/apps/lattice/comment", "https://elsewhere.example/apps/lattice/x", "/apps/latticework", ""] {
            let to = to.to_owned();
            let (url, _) = serve(move |_| answer("307 Temporary Redirect", &if to.is_empty() { String::new() } else { format!("location: {to}\r\n") }, b""));
            let c = conn(&url, "~zod");
            for r in [c.comment("p", "my long comment"), c.forum_comment("chat", 1, None, "a reply"), c.forum_submit("chat", "T", "", "body", &[]), c.forum_board_delete("chat"), c.forum_notes_clear(), c.forum_comment("~bus/chat", 1, None, "x"), c.comment_remote("~bus", "p", "x").map(drop)] {
                assert!(r.as_ref().is_err_and(|e| e.starts_with("307")), "{r:?}");
            }
        }
        // the ship's own answer to a form it took: on to one of its own pages
        let (url, _) = serve(|r| {
            let host = r.head.lines().find_map(|h| h.strip_prefix("Host: ")).unwrap_or("");
            // one of them with the whole address, as something in front of the ship may write it
            let to = if r.path.contains("forum-notes") { format!("http://{host}/apps/lattice/forum-notes?u=1") } else if r.path.contains("comment-remote") { "/apps/lattice?url=urb%3A%2F%2F~bus%2Fp&sent=x&u=1".into() } else { "/apps/lattice/forum/chat?u=7".into() };
            answer("303 See Other", &format!("location: {to}\r\n"), b"")
        });
        let c = conn(&url, "~zod");
        assert_eq!((c.comment("p", "x"), c.forum_comment("chat", 1, None, "a reply"), c.forum_notes_clear(), c.comment_remote("~bus", "p", "x")), (Ok(()), Ok(()), Ok(()), Ok(true)));
        // and a refusal is still one
        let (url, _) = serve(|_| answer("403 Forbidden", "", b"no"));
        assert_eq!(conn(&url, "~zod").comment("p", "x"), Err("403: no".into()));
    }

    #[test]
    fn an_answer_far_over_ten_megabytes_is_read_and_one_over_the_limit_is_said_to_be_too_large() {
        let (url, _) = serve(|r| {
            let big = "x".repeat(11 * 1024 * 1024);
            if r.path.contains("page-dump") { ok(&format!(r#"{{"nodes":[{{"path":"big","page":true,"kind":"md","rev":1,"body":"{big}"}}],"since":"s1"}}"#)) } else if r.path.contains("page-source") { ok(&format!(r#"{{"body":"{big}","kind":"md","rev":1}}"#)) } else { ok(r#"{"items":[]}"#) }
        });
        let c = conn(&url, "~zod");
        assert_eq!(c.dump("").map(|d| d.nodes[0].body.as_ref().map(String::len)), Ok(Some(11 * 1024 * 1024)));
        assert_eq!(c.page("big").map(|p| p.body.len()), Ok(11 * 1024 * 1024));
        assert_eq!(c.vault(1).map(|b| b.pages), Ok(1));
        // the limit is a limit: one byte over is refused by name, and at it is read
        let get = || ureq::get(&format!("{url}/apps/lattice/know-all")).call().unwrap();
        assert_eq!(read_text(get(), 12), Ok(r#"{"items":[]}"#.to_owned()));
        let over = read_text(get(), 11).unwrap_err();
        assert!(over.starts_with("200: ") && over.contains("too large"), "{over}");
        assert!(!gone(&over), "the ship answered: what was kept is not read in its place");
    }

    #[test]
    fn a_session_is_taken_only_when_it_names_a_ship_and_wherever_it_stands_among_the_cookies() {
        let ship = |cookies: &'static str| serve(move |r| if r.path == "/~/login" { answer("204 No Content", cookies, b"") } else { ok(r#"{"base":"/b","streams":{}}"#) }).0;
        // a name that is no ship's would name a folder to mount at, outside the home directory
        for bad in ["set-cookie: urbauth-~zod/../../../../../tmp/elsewhere=0v1; Path=/\r\n", "set-cookie: urbauth-~Zod=0v1\r\n", "set-cookie: urbauth-~zod.x=0v1\r\n", "set-cookie: urbauth-~=0v1\r\n", "set-cookie: urbauth-~zod bus=0v1\r\n", "set-cookie: lb=sticky1; Path=/\r\n"] {
            assert_eq!(Conn::login(&ship(bad), "code").map(|c| c.cookie), Err("the ship gave no session".into()), "{bad}");
        }
        assert_eq!(Conn::login(&ship("set-cookie: urbauth-~sampel-palnet=0v1.x; Path=/; Max-Age=604800\r\n"), "code").map(|c| c.ship().to_owned()), Ok("~sampel-palnet".into()));
        // something in front of the ship set a cookie of its own first, or after
        assert_eq!(Conn::login(&ship("set-cookie: lb=sticky1; Path=/\r\nset-cookie: urbauth-~zod=0v1.x; Path=/; Max-Age=604800\r\nset-cookie: later=1\r\n"), "code").map(|c| c.cookie), Ok("urbauth-~zod=0v1.x".into()));
        // and one already kept under such a name is not read back as a ship signed in
        let kept = crate::accounts::Accounts::parse(r#"{"list":[{"url":"http://a","cookie":"urbauth-~zod/../x=0v1"},{"url":"http://b","cookie":"urbauth-~zod=0v1"}],"front":"http://a"}"#);
        assert_eq!((kept.list.len(), kept.list[0].url.as_str(), kept.front), (1, "http://b", None));
        assert!(crate::accounts::Accounts::from_session(r#"{"url":"http://a","cookie":"urbauth-~zod/../x=0v1"}"#, 1).is_none());
    }

    #[test]
    fn signing_out_takes_back_the_session_handed_to_the_mounter() {
        let home = Home::new("fs-cookie");
        // nothing answers at either: the ship is away at sign-out, so the session is never ended there
        let (url, other) = ("http://127.0.0.1:1", "http://127.0.0.1:2");
        let file = |u: &str| home.0.join("fs-home/.config/lattice-fs").join(crate::mounts::cookie_file_name(u).unwrap());
        for u in [url, other] {
            crate::mounts::hand_session(u, "urbauth-~zod=0v7.secret").unwrap();
            assert_eq!(std::fs::read_to_string(file(u)).unwrap(), "urbauth-~zod=0v7.secret");
        }
        end_session(url.into(), "urbauth-~zod=0v7.secret".into());
        assert!(!file(url).exists(), "the session is not left where the mounter reads it");
        assert!(file(other).exists(), "another ship's is not touched");
        // signing out of a ship never mounted is not an error
        end_session("http://127.0.0.1:3".into(), "urbauth-~zod=0v7.secret".into());
    }

    #[test]
    #[cfg(unix)]
    fn a_file_is_never_written_through_a_link_planted_where_it_is_first_written() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("lr-plant-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("shared")).unwrap();
        let theirs = dir.join("theirs.txt");
        std::fs::write(&theirs, "").unwrap();
        std::fs::set_permissions(&theirs, std::fs::Permissions::from_mode(0o644)).unwrap();
        let file = dir.join("shared/lattice-daily-20261122-140304.tar");
        // whoever else writes to the folder plants links at the names the file is first written under: this program and a count. Other tests write files too, so a wide run of counts
        for turn in 0..20_000 {
            let _ = std::os::unix::fs::symlink(&theirs, file.with_extension(format!("{}-{turn}.part", std::process::id())));
        }
        // the name itself a link too: the file takes its place, and is not written through it
        std::os::unix::fs::symlink(&theirs, &file).unwrap();
        write_private(&file, b"every page of the store").unwrap();
        assert_eq!(std::fs::read_to_string(&theirs).unwrap(), "", "nothing reached the other's file");
        let m = std::fs::symlink_metadata(&file).unwrap();
        assert!(m.file_type().is_file() && m.permissions().mode() & 0o777 == 0o600);
        assert_eq!(std::fs::read(&file).unwrap(), b"every page of the store");
        // written again over itself, as every kept file is
        write_private(&file, b"again").unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"again");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_sign_in_that_fails_says_which_of_three_things_it_was() {
        assert_eq!(login_refused("https://zod.test", 400), "that access code was refused");
        assert!(login_refused("https://zod.test", 404).contains("no sign-in page"));
        assert!(login_refused("https://zod.test", 502).contains("error of its own"));
        // the code was taken and lattice is not there
        let missing = lattice_missing("~zod", &Err("404: missing".into())).unwrap();
        assert!(missing.contains("grubbery"), "{missing}");
        let unbound = lattice_missing("~zod", &Err("307: the ship sent this elsewhere. Lattice may be starting".into())).unwrap();
        assert!(unbound.contains("grubbery"), "{unbound}");
        assert!(lattice_missing("~zod", &Err("307: /~/login".into())).is_none());
        assert!(lattice_missing("~zod", &Err("500: boom".into())).is_none());
        assert!(missing.contains("~zod took the code") && missing.contains("grubbery"));
        // there, or not to be told: let through
        assert_eq!(lattice_missing("~zod", &Ok("{}".into())), None);
        assert_eq!(lattice_missing("~zod", &Err("could not reach".into())), None);
        assert_eq!(lattice_missing("~zod", &Err("500: oops".into())), None);
    }

    #[test]
    fn a_look_at_a_ship_says_whether_it_answers_what_is_unread_and_whether_its_session_stands() {
        let note = |read: bool| Notice { read, ..Notice::default() };
        assert_eq!(ship_seen(Ok(vec![note(false), note(true), note(false)]), 1), ShipSeen { up: true, unread: 2, waiting: 1, expired: false, aside: 0 });
        assert_eq!(ship_seen(Err("403: missing".into()), 0), ShipSeen { up: true, unread: 0, waiting: 0, expired: true, aside: 0 });
        assert_eq!(ship_seen(Err("could not reach https://zod.test: timed out".into()), 3), ShipSeen { up: false, unread: 0, waiting: 3, expired: false, aside: 0 });
    }

    /// A `prefs.json` as version 1.0.73 wrote it, every key of it.
    const PREFS_1_0_73: &str = r#"{"theme":"dark","last":"projects/garden/plan","recent":["projects/garden/plan","journal/2026-12-22"],"used":["edit"],"tabs":["projects/garden/plan",""],"tab":1,"split":"notes","panes":[{"tabs":[{"kind":"page","target":"projects/garden/plan","pinned":true}],"active":0}],"active_pane":0,"outside":["a/b"],"core_seen":["core/a"],"no_autosave":true,"font":"serif","read_font":"talon","vim":true,"auto_merge":false,"zoom":125,"pub_ok":true,"sort_desc":true,"split_down":true,"split_shares":[0.5,0.5],"right_open":false,"right_tab":"hist","rail_expanded":true,"marks_folded":["web"],"pages_turned":["projects"],"know_turned":["feedback"],"worn":{},"html_plain":true,"pins":{"place/home":"home"},"edit_size":18.0,"no_wrap":true,"last_dropped_job":"x","legacy_done":true,"know_tags_open":false,"show_know":true,"show_forum":true,"show_orrery":true,"tile_proxy":"http://127.0.0.1:8090/tile"}"#;

    #[test]
    fn prefs_of_1_0_73_load_with_nothing_lost() {
        let was: serde_json::Value = serde_json::from_str(PREFS_1_0_73).unwrap();
        let p: Prefs = serde_json::from_str(PREFS_1_0_73).unwrap();
        assert!(p.stops.is_empty());
        let now = serde_json::to_value(&p).unwrap();
        for (key, v) in was.as_object().unwrap() {
            if key == "worn" {
                assert!(now.get(key).is_some(), "{key}");
            } else {
                assert_eq!(now.get(key), Some(v), "{key}");
            }
        }
        // no key of that version is left out of the test, and only the new ones are new
        let mut new: Vec<&String> = now.as_object().unwrap().keys().filter(|k| was.get(k.as_str()).is_none()).collect();
        new.sort();
        assert_eq!(new, ["ai_model", "ai_no_doc", "edit_rich", "no_spell", "stops"]);
        assert_eq!(p.panes[0].tabs[0].target, "projects/garden/plan");
    }

    #[test]
    fn a_stop_is_kept_for_the_recent_pages_and_the_last_alone() {
        let mut p = Prefs { last: "first".into(), ..Prefs::default() };
        p.opened("first", 100);
        for i in 0..12 {
            p.opened(&format!("inbox/{i}"), 200 + i);
        }
        assert_eq!((p.recent.len(), p.stops.len()), (10, 11));
        assert_eq!(p.stops["first"].at, 100, "the page to carry on with outlives ten captures");
        assert!(!p.stopped("other", Stop::default()));
        assert!(p.stopped("first", Stop { at: 101, head: "Beds".into(), nth: 1 }));
        assert!(!p.stopped("first", Stop { at: 110, head: "Beds".into(), nth: 1 }), "the same place a moment later");
        assert!(p.stopped("first", Stop { at: 140, head: "Beds".into(), nth: 1 }));
    }

    #[test]
    fn what_is_the_computers_goes_with_every_ship_and_what_is_a_ships_stays_with_it() {
        let on = Prefs { theme: "dark".into(), font: "serif".into(), vim: true, no_autosave: true, html_plain: true, sort_desc: true, split_down: true, last: "notes/today".into(), tabs: vec!["a".into()], ..Prefs::default() };
        let mut other = Prefs { last: "elsewhere".into(), of: "https://bus.test".into(), ..Prefs::default() };
        other.take_device(&on);
        assert_eq!((other.theme.as_str(), other.font.as_str(), other.vim, other.no_autosave, other.html_plain, other.sort_desc, other.split_down), ("dark", "serif", true, true, true, true, true));
        assert_eq!((other.last.as_str(), other.tabs.len(), other.of.as_str()), ("elsewhere", 0, "https://bus.test"), "the page it was on and its tabs are its own");
        // the ship a set belongs to is not written into the file: the file's own name says it
        assert!(!serde_json::to_string(&other).unwrap().contains("bus.test"));
    }

    #[test]
    fn the_pictures_a_post_names_are_found_once_each() {
        let text = "See ![a cat](https://x.test/cat.png) and [this](https://x.test/dog.JPG), or https://x.test/bird.webp.\n\
            Again https://x.test/cat.png and a page https://x.test/page.html and urb://~zod/pic.png.\n\
            ```\nhttps://x.test/in-code.png\n```\n<https://x.test/last.gif>";
        assert_eq!(text_images(text), ["https://x.test/cat.png", "https://x.test/dog.JPG", "https://x.test/bird.webp", "https://x.test/last.gif"]);
        assert!(text_images("no pictures here, only words").is_empty());
        let many: String = (0..12).map(|i| format!("https://x.test/{i}.png ")).collect();
        assert_eq!(text_images(&many).len(), 8);
    }

    #[test]
    fn enc_keeps_unreserved_and_escapes_the_rest() {
        assert_eq!(enc("notes/a b&c.md"), "notes%2Fa%20b%26c.md");
        assert_eq!(enc("é"), "%C3%A9");
    }

    #[test]
    fn a_typed_address_becomes_a_base_url() {
        assert_eq!(base_url(" ship.example.com/ "), "https://ship.example.com");
        assert_eq!(base_url("localhost:8080"), "http://localhost:8080");
        assert_eq!(base_url("http://10.0.0.2:8080/"), "http://10.0.0.2:8080");
        assert_eq!(Conn { url: String::new(), cookie: "urbauth-~zod=0v1.abc".into() }.ship(), "~zod");
    }

    #[test]
    fn preferences_pick_the_theme_and_survive_text_that_is_not_theirs() {
        let p = Prefs::default();
        assert!(p.dark(true) && !p.dark(false), "no choice follows the system");
        let dark = Prefs { theme: "dark".into(), ..p.clone() };
        assert!(dark.dark(false));
        assert_eq!((p.next_theme(), dark.next_theme(), Prefs { theme: "light".into(), ..p.clone() }.next_theme()), ("dark", "light", "system"));
        let back: Prefs = serde_json::from_str(&serde_json::to_string(&Prefs { theme: "light".into(), last: "a/b".into(), no_autosave: true, recent: vec!["a/b".into()], used: vec!["edit".into()], tabs: vec!["a/b".into(), String::new()], tab: 1, split: "c".into(), outside: vec!["a/b".into()], core_seen: vec!["a".into()], pub_ok: true, font: "serif".into(), vim: true, auto_merge: true, zoom: 125, sort_desc: true, marks_folded: vec!["web".into()], split_down: true, split_shares: vec![0.6, 0.4], right_open: Some(false), right_tab: "page".into(), worn: crate::theme::Worn { own: true, ..Default::default() }, pins: [("place/home".to_owned(), "home".to_owned())].into(), html_plain: true, ..Prefs::default() }).unwrap()).unwrap();
        assert_eq!((back.theme.as_str(), back.last.as_str()), ("light", "a/b"));
        assert!(back.sort_desc && back.auto_merge);
        assert_eq!(serde_json::from_str::<Prefs>(r#"{"other":1}"#).unwrap(), Prefs::default(), "unknown fields and missing ones are fine");
    }

    #[test]
    fn the_access_list_says_who_reads_a_page_and_how() {
        let base = "/apps/shell/desks/lattice.desk/desk/data/lattice.lattice_app/page/";
        let g = |name: &str, ships: &[&str], peek: &[&str], make: &[&str]| Group {
            name: name.into(),
            ships: ships.iter().map(|s| (*s).to_owned()).collect(),
            peek: peek.iter().map(|p| format!("{base}{p}")).collect(),
            make: make.iter().map(|p| format!("{base}{p}")).collect(),
            ..Group::default()
        };
        let groups = [
            g("nec", &["~nec"], &["notes/today/code"], &[]),
            g("bud", &["~bud"], &["notes/today/code"], &["notes/today/code"]),
            g("team", &["~nec", "~wes"], &["notes"], &[]),
            g("other", &["~zod"], &["notes/todayish/code", "note"], &[]),
            g("public", &[], &[], &[]),
        ];
        assert_eq!(
            readers(&groups, "notes/today"),
            vec![
                Reader { ship: "~bud".into(), edit: true, via: None },
                Reader { ship: "~nec".into(), edit: false, via: None },
                Reader { ship: "~wes".into(), edit: false, via: Some("notes".into()) },
            ],
            "the page's own grant wins over a folder's, and a name that only starts the same grants nothing"
        );
        assert!(readers(&groups, "elsewhere").is_empty());
        assert_eq!((ship_name(" nec "), ship_name("~sampel-palnet"), ship_name("Not A Ship"), ship_name("~")), (Some("~nec".into()), Some("~sampel-palnet".into()), None, None));
        let parsed: Vec<Group> = serde_json::from_str(r#"[{"name":"nec","ships":["~nec"],"peek":["/x/page/a/code"],"poke":[],"opaque":0,"make":[]}]"#).unwrap();
        assert_eq!(readers(&parsed, "a"), vec![Reader { ship: "~nec".into(), edit: false, via: None }]);
    }

    #[test]
    fn a_page_grant_as_the_ship_lists_it_is_found_and_taken_back() {
        // the ship's access list names a page's own grant by the page's path,
        // not its text path; unsharing must take that out, and an old
        // text-path grant too
        let base = "/apps/x/lattice";
        let page = format!("{base}/page/a/b");
        let g = Group { name: "nec".into(), ships: vec!["~nec".into()], peek: vec![page.clone()], make: vec![page.clone()], ..Group::default() };
        assert_eq!(g.level(base, "a/b"), Level::Edit);
        let gone = g.with_level(base, "a/b", Level::None);
        assert!(gone.peek.is_empty() && gone.make.is_empty(), "unsharing takes the ship's own form out");
        let old = Group { peek: vec![format!("{page}/code")], make: vec![], ..g.clone() };
        assert!(old.with_level(base, "a/b", Level::None).peek.is_empty(), "and the old text-path form");
        assert_eq!(g.with_level(base, "a/b", Level::Read).peek, vec![page.clone()], "a grant is sent as the page's path");
        assert_eq!(readers(std::slice::from_ref(&g), "a/b"), vec![Reader { ship: "~nec".into(), edit: true, via: None }]);
    }

    #[test]
    fn a_page_at_a_shared_folders_own_path_is_granted_by_its_text_path_and_the_index_line_goes_back() {
        // the ship lists a folder shared whole as `<folder>` and `<folder>/dir-index`, and a save that
        // leaves the first out and keeps the second unshares the folder. The page at the folder's own
        // path is granted by `<folder>/code` only
        let base = "/apps/x/lattice";
        let (folder, index, code) = (format!("{base}/page/trip"), format!("{base}/page/trip/dir-index"), format!("{base}/page/trip/code"));
        let g = Group { name: "nec".into(), ships: vec!["~nec".into()], peek: vec![folder.clone(), index.clone()], make: vec![], ..Group::default() };
        assert_eq!(g.level(base, "trip"), Level::None, "the folder's line is not the page's grant");
        let read = g.with_level(base, "trip", Level::Read);
        assert_eq!(read.peek, vec![folder.clone(), index.clone(), code.clone()]);
        assert_eq!(read.level(base, "trip"), Level::Read);
        let edit = read.with_level(base, "trip", Level::Edit);
        assert_eq!((edit.peek.clone(), edit.make.clone()), (vec![folder.clone(), index.clone(), code.clone()], vec![code.clone()]));
        // toggled off: the folder's line and its index line are as the ship gave them
        assert_eq!(edit.with_level(base, "trip", Level::None), g);
        assert_eq!(g.with_level(base, "trip", Level::None), g);
        // a page under the folder, and another folder's page, leave both lines alone too
        assert_eq!(g.with_level(base, "trip/day", Level::Read).peek, vec![folder.clone(), index.clone(), format!("{base}/page/trip/day")]);
        assert_eq!(g.with_level(base, "trip/day", Level::Read).with_level(base, "trip/day", Level::None), g);
        // a group that does not hold the folder takes the page as the page's path, as before
        let other = Group { name: "bud".into(), ships: vec![], peek: vec![], make: vec![], ..Group::default() };
        assert_eq!(other.with_level(base, "trip", Level::Read).peek, vec![folder.clone()]);
        // index lines are not counted as paths the group reads
        assert_eq!(g.visible_peek().len(), 1);
    }

    #[test]
    fn a_groups_grant_on_a_page_is_set_without_touching_its_others() {
        let base = "/apps/x/lattice";
        let g = Group { name: "team".into(), ships: vec!["~nec".into()], peek: vec![format!("{base}/page/other/code"), format!("{base}/page/dir")], make: vec![], ..Group::default() };
        assert_eq!(g.level(base, "a/b"), Level::None);
        let read = g.with_level(base, "a/b", Level::Read);
        assert_eq!((read.level(base, "a/b"), read.peek.len(), read.make.len()), (Level::Read, 3, 0));
        let edit = read.with_level(base, "a/b", Level::Edit);
        assert_eq!((edit.level(base, "a/b"), edit.peek.len(), edit.make.len()), (Level::Edit, 3, 1), "an edit grant reads too, and is not listed twice");
        assert_eq!(edit.with_level(base, "a/b", Level::None), g, "taking it back leaves the group as it was");
        assert_eq!(ship_list(" nec, ~bud\n~wes ").unwrap(), ["~nec", "~bud", "~wes"]);
        assert_eq!(ship_list(" NEC, ~BUD ").unwrap(), ["~nec", "~bud"]);
        let swapped = edit.with_ships("wes ~nec wes").unwrap();
        assert_eq!((swapped.ships.clone(), swapped.peek.len(), swapped.make.len()), (vec!["~nec".to_owned(), "~wes".to_owned()], 3, 1), "new ships, once each, and the same paths");
        assert!(edit.with_ships("").unwrap().ships.is_empty() && edit.with_ships("bad_name").is_err());
        assert_eq!(ship_list("nec bad!").unwrap_err(), "bad! is not a ship's name");
        assert!(ship_list("").unwrap().is_empty());
        assert_eq!(
            (ban_target(" comets "), ban_target("wes"), ban_target("Comets"), ban_target("~WES"), ban_target("bad!"), ban_target("")),
            (Some("comets".into()), Some("~wes".into()), Some("comets".into()), Some("~wes".into()), None, None)
        );
        assert!(group_name_ok("team-2") && !group_name_ok("Team") && !group_name_ok("2team") && !group_name_ok("") && !group_name_ok("a b"));
    }

    #[test]
    fn a_shared_notice_names_its_page_and_the_answers_parse() {
        let list: Vec<Shared> = serde_json::from_str(r#"[{"host":"~nec","path":"/apps/shell/desks/lattice.desk/desk/data/lattice.lattice_app/page/notes/plan/code","mode":"edit","when":"~2026.11.17..9.0.0"},{"host":"~bud","path":"/apps/other/thing","mode":"read","when":""}]"#).unwrap();
        assert_eq!((list[0].name(), list[0].editable()), ("notes/plan", true));
        assert_eq!((list[1].name(), list[1].editable()), ("/apps/other/thing", false), "a path that is not a lattice page is shown whole");
        let b: Browsed = serde_json::from_str(r#"{"body":"hi","mark":"page","builder":"md","editable":true,"rev":7}"#).unwrap();
        assert_eq!((b.body.as_str(), b.builder.as_deref(), b.rev), ("hi", Some("md"), 7));
        let plain: Browsed = serde_json::from_str(r#"{"body":"x","mark":"txt","builder":null,"editable":true,"rev":1}"#).unwrap();
        assert_eq!(plain.builder, None);
        let ok: RemoteSaved = serde_json::from_str(r#"{"ok":true,"outcome":"landed","rev":8,"prev-rev":7}"#).unwrap();
        assert_eq!((ok.outcome.as_str(), ok.rev), ("landed", 8));
        let unsure: RemoteSaved = serde_json::from_str(r#"{"ok":true,"outcome":"unverified","error":"~nec did not acknowledge"}"#).unwrap();
        assert_eq!((unsure.outcome.as_str(), unsure.rev), ("unverified", 0));
    }

    #[test]
    fn a_remote_save_the_host_took_and_did_not_confirm_is_not_a_save() {
        let (url, _) = serve(|a| {
            if a.path.contains("unsure") {
                answer("202 Accepted", "", br#"{"ok":true,"outcome":"unverified","error":"~nec did not acknowledge"}"#)
            } else {
                ok(r#"{"ok":true,"outcome":"landed","rev":8,"prev-rev":7}"#)
            }
        });
        let c = conn(&url, "~zod");
        let sh = |path: &str| Shared { host: "~nec".into(), path: path.into(), mode: "edit".into(), ..Shared::default() };
        assert_eq!(c.remote_save(&sh("/x/know/vault/a/entry"), "text", 7), Ok(8));
        let e = c.remote_save(&sh("/x/know/vault/unsure/entry"), "text", 7).unwrap_err();
        assert!(e.starts_with("202: ") && e.contains("~nec") && e.contains("did not confirm"), "{e}");
        assert!(!gone(&e), "the host answered: nothing waits to be sent again");
    }

    #[test]
    fn a_typed_name_becomes_a_path_and_the_names_to_show() {
        let rn = |t: &str| real_name(t).map(|r| (r.name, r.dname, r.dnames));
        let own = |a: &str, b: &str, c: &str| Some((a.to_owned(), b.to_owned(), c.to_owned()));
        assert_eq!(rn("notes/today"), own("notes/today", "", ""), "a valid path is used as it is, with no name to show");
        assert_eq!(rn(" /notes/My Page/ "), own("notes/my-page", "My Page", "/My Page"));
        assert_eq!(rn("Trips/2026/Barcelona & Back!"), own("trips/2026/barcelona-back", "Barcelona & Back!", "Trips//Barcelona & Back!"));
        assert_eq!(rn("Crème brûlée"), own("cr-me-br-l-e", "Crème brûlée", "Crème brûlée"));
        assert_eq!(rn("Folder/plain"), own("folder/plain", "", "Folder/"));
        assert_eq!(rn("A - B"), own("a---b", "A - B", "A - B"), "as the web client slugs it, hyphen for hyphen");
        assert_eq!(rn("..Hidden.."), own("hidden", "..Hidden..", "..Hidden.."));
        assert_eq!(rn("a//b"), own("a/b", "", ""), "stray slashes collapse cleanly");
        assert_eq!(rn("a/ /My Site"), own("a/my-site", "My Site", "/My Site"));
        assert_eq!(rn("/ /site/ /"), own("site", "", ""));
        assert_eq!((rn(""), rn("///"), rn(" / / "), rn("!!!"), rn("a/../b")), (None, None, None, None, None), "nothing a path can keep");
        assert!(wiki_target("a//b").is_none() && wiki_target("a/ /b").is_none(), "wikilinks still reject empty segments");
        assert!(valid_name("a.b_c~d-1/x") && !valid_name("A") && !valid_name("a/") && !valid_name("a b") && !valid_name("."));
        let r = real_name("Trips/2026/Barcelona & Back!").unwrap();
        assert_eq!(r.shown(), vec![("trips".to_owned(), "Trips".to_owned()), ("trips/2026/barcelona-back".to_owned(), "Barcelona & Back!".to_owned())]);
        assert_eq!(r.query(), "&dname=Barcelona%20%26%20Back%21&dnames=Trips%2F%2FBarcelona%20%26%20Back%21");
        assert!(timed_out("https://ship.example/apps/lattice/page-move: Network Error: timed out reading response"));
        assert!(timed_out("request Timeout"));
        assert!(!timed_out("https://ship.example/apps/lattice/page-move: Connection Failed: Connect error: connection timed out"));
        assert!(!timed_out("https://ship.example/apps/lattice/page-move: Connection Failed: native_tls handshake timed out"));
        assert!(!timed_out("SOCKS proxy: timed out connecting after 5000ms"));
        assert!(!timed_out("504: gateway timeout"));
        assert!(!timed_out("connection refused"));
        assert_eq!(parse_move_result(r#"{"moved":1,"rev":4,"unchanged":true,"pruned":["/old/sub","old"]}"#), (vec!["old/sub".to_owned(), "old".to_owned()], Some(4)));
        assert_eq!(parse_move_result(r#"{"moved":1,"rev":4,"unchanged":false,"pruned":[]}"#), (Vec::new(), None));
        assert_eq!(parse_move_result(r#"{"moved":1,"rev":4}"#), (Vec::new(), None));
        assert_eq!(parse_move_result(r#"{"moved":3,"rev":0,"unchanged":true,"pruned":[]}"#), (Vec::new(), None));
        assert_eq!(parse_move_result("not json"), (Vec::new(), None));
    }

    #[test]
    fn a_ship_date_reads_as_a_date() {
        let r = |u: &str| Rev::format_when(u);
        assert_eq!(r("~2026.11.7..9.5.11..b165"), "2026-11-07 09:05");
        assert_eq!(r("~2026.11.17"), "2026-11-17");
        assert_eq!(r("soon"), "soon");
    }

    #[test]
    fn a_tree_and_a_page_parse_as_the_ship_writes_them() {
        let t: Dump = serde_json::from_str(r#"{"nodes":[{"path":"a/b","page":true,"kind":"md","rev":3,"size":9,"body":"hi"},{"path":"a","page":false}],"since":"x"}"#).unwrap();
        assert_eq!((t.nodes.len(), t.nodes[0].rev, t.nodes[1].page, t.since.as_str()), (2, 3, false, "x"));
        assert_eq!((t.nodes[0].body.as_deref(), t.nodes[1].body.as_deref()), (Some("hi"), None));
        let p: Page = serde_json::from_str(r#"{"body":"hi","kind":"md","rev":2,"mtime":"~2026"}"#).unwrap();
        assert_eq!((p.body.as_str(), p.rev), ("hi", 2));
    }

    #[test]
    fn a_held_comments_date_in_milliseconds_reads_as_the_ships_text() {
        assert_eq!(da_of_ms(0), "~1970.1.1..0.0.0");
        assert_eq!(da_of_ms(1_794_947_795_000), "~2026.11.17..20.36.35");
        assert_eq!(da_of_ms(951_782_400_000), "~2000.2.29..0.0.0");
        let held: Inbox = serde_json::from_str(r#"{"items":[{"page":"a/b","id":"0v1","author":"~zod","when":1794947795000,"body":"hi"}]}"#).unwrap();
        assert_eq!(Rev::format_when(&held.items[0].when), "2026-11-17 20:36");
        let inbox: Inbox = serde_json::from_str(r#"{"items":[{"page":"a","id":"0v1","when":"~2026.11.17..20.36.35..0722"}]}"#).unwrap();
        assert_eq!(inbox.items[0].when, "~2026.11.17..20.36.35..0722");
    }

    #[test]
    fn a_pictures_address_is_known_by_its_end() {
        assert!(is_image_url("https://example.com/a/cat.PNG") && is_image_url("http://x.org/p.jpeg") && is_image_url(" https://x.org/p.webp "));
        for no in ["https://example.com/cat.png?x=1", "https://example.com/page", "urb://~nec/cat.png", "/cat.png", "ftp://x/cat.png", ""] {
            assert!(!is_image_url(no), "{no}");
        }
    }

    #[test]
    fn a_ships_date_is_read_as_a_moment() {
        assert_eq!(da_secs("~1970.1.1"), Some(0));
        assert_eq!(da_secs("~1970.1.2..0.0.1"), Some(86_401));
        assert_eq!(da_secs("~2026.11.17..17.25.11..b165"), Some(1_794_936_311));
        assert_eq!(da_secs("~2024.2.29..12.0.0"), Some(1_709_208_000), "a leap day");
        assert!(da_secs("~2026.11.9..9.0.0") < da_secs("~2026.11.10..8.0.0"), "the 9th is before the 10th, which as text it is not");
        for bad in ["", "2026.11.17", "~2026.13.1", "~2026.11", "~x.y.z", "~2026.11.17..25.0.0"] {
            assert_eq!(da_secs(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_notice_says_what_it_is_about_and_where_it_opens() {
        let n: Notices = serde_json::from_str(
            r#"{"unread":2,"items":[
            {"id":"0v1","kind":"comment","when":1794947795000,"who":"~bus","host":"~zod","where":"notes/today","post":0,"title":"","body":"nice","read":false},
            {"id":"0v2","kind":"share","when":1,"who":"~bus","host":"~bus","where":"/apps/x/data/lattice.lattice_app/page/plans/trip/code","post":0,"title":"","body":"","read":true},
            {"id":"0v3","kind":"ask","when":1,"who":"~bus","host":"~zod","where":"/x/page/plans","post":0,"title":"plans","body":"please","read":false},
            {"id":"0v4","kind":"remote","when":1,"who":"~bus","host":"~bus","where":"tech","post":7,"title":"Rune","body":"","read":false},
            {"id":"0v5","kind":"unshare","when":1,"who":"~bus","host":"~bus","where":"/x/page/plans/trip/code","post":0,"title":"","body":"","read":false},
            {"id":"0v6","kind":"folder","when":1,"who":"~bus","host":"~bus","where":"/notes","post":0,"title":"2 new pages in notes from ~bus","body":"","read":false},
            {"id":"0v7","kind":"new-kind","where":"somewhere"}]}"#,
        )
        .unwrap();
        let labels: Vec<String> = n.items.iter().map(Notice::label).collect();
        assert_eq!(labels, ["comment on notes/today", "shared plans/trip", "asks to edit plans", "reply on ~bus/tech: Rune", "stopped sharing plans/trip", "2 new pages in notes from ~bus", "somewhere"]);
        assert_eq!(n.items[0].opens(), Opens::Page("notes/today".into()));
        assert!(matches!(n.items[1].opens(), Opens::Shared(s) if s.host == "~bus" && s.name() == "plans/trip"));
        assert_eq!(n.items[2].opens(), Opens::Access);
        let folder = Notice { kind: "share".into(), host: "~bus".into(), place: "/apps/x/data/lattice.lattice_app/page/plans/dir-index".into(), ..n.items[1].clone() };
        assert_eq!(folder.opens(), Opens::Address("urb://~bus/plans/".into()), "a shared folder is read at its address");
        assert_eq!(n.items[3].opens(), Opens::Thread("~bus/tech".into(), Some(7)), "a reply on another ship's board");
        assert_eq!(n.items[4].opens(), Opens::Nothing, "what is no longer shared has nothing to open");
        assert_eq!(n.items[5].opens(), Opens::Address("urb://~bus/notes/".into()));
        assert_eq!(n.items[6].opens(), Opens::Nothing);
        let reply = |place: &str, post: u64| Notice { kind: "reply".into(), host: "~zod".into(), place: place.into(), post, ..Notice::default() }.opens();
        assert_eq!((reply("chat", 3), reply("chat", 0)), (Opens::Thread("chat".into(), Some(3)), Opens::Thread("chat".into(), None)));
        assert_eq!(reply("../x", 3), Opens::Nothing, "a board's name is a term, whatever a notice says");
        assert_eq!(Rev::format_when(&n.items[0].when), "2026-11-17 20:36");
        let w: Waiting = serde_json::from_str(r#"{"held":1,"unread":2}"#).unwrap();
        assert_eq!((w.held, w.unread), (1, 2));
    }

    #[test]
    fn asks_read_from_both_sides_and_a_note_is_cut_on_a_character() {
        let a: Asks = serde_json::from_str(
            r#"{"pending":[{"ship":"~bus","path":"/a/page/plans/code","name":"plans","note":"may I?","when":1794947795000}],
                "sent":[{"host":"~nec","path":"/b/page/notes/dir-index","name":"notes","note":"","when":1}]}"#,
        )
        .unwrap();
        assert_eq!((a.pending[0].ship.as_str(), a.pending[0].name.as_str(), a.sent[0].ship.as_str()), ("~bus", "plans", "~nec"));
        assert_eq!(clip_note("short"), "short");
        let long = "é".repeat(200);
        assert_eq!(clip_note(&long).len(), 280);
        let odd = format!("a{long}");
        assert_eq!(clip_note(&odd).len(), 279, "never half a character");
    }

    #[test]
    fn a_days_journal_page_is_looked_for_under_three_names() {
        assert_eq!(journal_forms("2026-03-07"), ["journal/2026-03-07", "journal/2026.3.7", "journal/2026.03.07"]);
        assert_eq!(journal_forms("2026-11-17")[1], "journal/2026.11.17");
        assert_eq!(journal_forms("odd"), ["journal/odd"]);
    }

    #[test]
    fn a_captured_page_is_named_by_the_date_and_four_digits_not_in_use() {
        assert_eq!(capture_name("2026-11-17", 42, &|_| false), "inbox/2026-11-17-0042");
        assert_eq!(capture_name("2026-11-17", 123_456, &|_| false), "inbox/2026-11-17-3456");
        // a name in use is passed over
        assert_eq!(capture_name("2026-11-17", 42, &|n| n.ends_with("-0042")), "inbox/2026-11-17-7961");
        let d = today();
        assert!(d.len() == 10 && d.as_bytes()[4] == b'-' && d.as_bytes()[7] == b'-' && d.starts_with("20"), "{d}");
    }

    #[test]
    fn an_image_on_the_ship_is_asked_for_at_the_ship() {
        let c = Conn { url: "http://ship.example".into(), cookie: "k=v".into() };
        assert_eq!(c.image_url("/apps/lattice/icon.svg"), "http://ship.example/apps/lattice/icon.svg");
        assert_eq!(c.image_url("icon.svg"), "http://ship.example/apps/lattice/icon.svg");
        assert_eq!(c.image_url("pics/a.png"), "http://ship.example/apps/lattice/pics/a.png");
    }

    /// The forum against a ship, read: it needs a board named `general` with a pinned thread 1 that has
    /// tags, a link thread 2, and three comments on thread 1, one a reply. `scripts/forum-seed.sh` makes them.
    #[test]
    #[ignore]
    fn live_forum_read() {
        let c = Conn::from_env().expect("LATTICE_URL and LATTICE_COOKIE");
        let boards = c.forum_boards().unwrap();
        let names: Vec<&str> = boards.iter().map(|b| b.board.as_str()).collect();
        assert!(names.contains(&"general") && names.contains(&"quiet"), "{names:?}");
        let b = c.forum_board("general").unwrap();
        assert_eq!((b.title.as_str(), b.description.as_str(), b.public), ("General talk", "Anything goes", true));
        // newest first, and a listed thread comes without its text. The posting test may have added threads above these
        assert!(b.count >= 2 && b.posts.windows(2).all(|w| w[0].id > w[1].id), "{:?}", b.posts.iter().map(|p| p.id).collect::<Vec<_>>());
        let (link, first) = (b.posts.iter().find(|p| p.id == 2).unwrap(), b.posts.iter().find(|p| p.id == 1).unwrap());
        assert_eq!((link.title.as_str(), link.link.as_deref(), link.body.as_deref()), ("A link", Some("https://urbit.org"), None));
        assert_eq!((first.pinned, first.up, first.comments, first.tags.clone(), first.body.as_deref()), (true, 1, 3, vec!["intro".to_owned(), "meta".to_owned()], None));
        let t = c.forum_thread("general", 1).unwrap();
        assert!(t.post.body.as_deref().is_some_and(|b| b.starts_with("The **body**")), "{:?}", t.post);
        let order: Vec<(usize, &str)> = comment_order(&t.comments).into_iter().map(|(d, c)| (d, c.body.as_str())).collect();
        assert_eq!(order, [(0, "A first comment."), (1, "A reply to it."), (0, "Another top comment.")]);
        assert!(c.forum_board("no-such-board").unwrap_err().contains("404"));
        assert!(c.forum_thread("general", 99).unwrap_err().contains("404"));
    }

    #[test]
    fn refusals_are_read_from_the_ships_page_of_them() {
        // rows as +render-notes writes them, in the page's shell
        let page = r#"<html><body><form class="bar"></form><div class="ct"><h3>Refused posts</h3><form method="post" action="/apps/lattice/forum-notes/clear"><button type="submit">Clear</button></form><div class="rw"><div><span class="ti">your role on this board cannot post</span><span class="me">~nec/general, 2 minutes ago</span></div></div><div class="rw"><div><span class="ti">a post needs a title (300 bytes at most), a url of 2,048 &amp; a body of 40,000 &lt;b&gt;</span><span class="me">~sampel-palnet/a-b, 3 days ago</span></div></div></div></body></html>"#;
        assert_eq!(
            refusal_notes(page),
            [("your role on this board cannot post".to_owned(), "~nec/general, 2 minutes ago".to_owned()), ("a post needs a title (300 bytes at most), a url of 2,048 & a body of 40,000 <b>".to_owned(), "~sampel-palnet/a-b, 3 days ago".to_owned())]
        );
        // none, as the page says it, and a row cut short is left out
        assert!(refusal_notes(r#"<h3>Refused posts</h3><span></span><p class="me">No refusals.</p>"#).is_empty());
        assert!(refusal_notes(r#"<div class="rw"><div><span class="ti">cut"#).is_empty());
        assert!(refusal_notes("").is_empty());
    }

    #[test]
    fn tags_are_taken_as_the_ship_takes_them_or_said_not_to_be() {
        assert_eq!(forum_tags(" bug, #idea  c2-d bug ").unwrap(), ["bug", "idea", "c2-d"]);
        assert!(forum_tags("").unwrap().is_empty());
        for bad in ["Bug", "c++", "2fast", "-x", "a_b", &"a".repeat(25)] {
            assert!(forum_tags(bad).unwrap_err().contains("is not a tag"), "{bad}");
        }
        assert!(forum_tags(&"a".repeat(24)).is_ok());
        assert_eq!(forum_tags("a b c d e f").unwrap_err(), "a thread carries five tags at most");
        assert!(forum_tags("a b c d e a").is_ok(), "one typed twice is one");
    }

    #[test]
    fn boards_are_named_by_the_index_page_and_comments_nest_under_what_they_answer() {
        let page = r#"<a href="/apps/lattice/forum">forum</a><a href="/apps/lattice/forum/_new">create a board</a><span class="ti"><a href="/apps/lattice/forum/general">General talk</a></span><a href="/apps/lattice/forum/quiet-room2">Q</a><a href="/apps/lattice/forum/general">again</a><a href="/apps/lattice/forum/general/3">a thread</a><a href="/apps/lattice/forum/Bad">B</a><a href="/apps/lattice/forum/"#;
        assert_eq!(board_names(page), ["general", "quiet-room2"]);
        assert!(board_names("").is_empty());
        let c = |id: u64, parent: Option<u64>| ForumComment { id, parent, ..ForumComment::default() };
        let all = [c(0, None), c(1, Some(0)), c(2, None), c(3, Some(1)), c(4, Some(0)), c(5, Some(99)), c(6, Some(6))];
        let got: Vec<(usize, u64)> = comment_order(&all).into_iter().map(|(d, c)| (d, c.id)).collect();
        assert_eq!(got, [(0, 0), (1, 1), (2, 3), (1, 4), (0, 2), (0, 5), (0, 6)]);
        // two that answer each other are both read, once each
        let ring = [c(1, Some(2)), c(2, Some(1))];
        let mut ids: Vec<u64> = comment_order(&ring).into_iter().map(|(_, c)| c.id).collect();
        ids.sort_unstable();
        assert_eq!(ids, [1, 2]);
        // the ship's own shapes read, with what may be absent left out
        let b: Board = serde_json::from_str(r#"{"posts":[{"tags":[],"comments":0,"link":"https://urbit.org","author":"~zod","body":null,"title":"A link","id":2,"pinned":false,"up":0,"down":0}],"public":true,"title":"General talk","count":1,"board":"general","description":"d","kind":"board"}"#).unwrap();
        assert_eq!((b.posts[0].link.as_deref(), b.posts[0].body.as_deref(), b.count), (Some("https://urbit.org"), None, 1));
    }

    /// Posting to the forum against a ship: it needs the board `general` that `scripts/forum-seed.sh` makes, and can run again.
    #[test]
    #[ignore]
    fn live_forum_post() {
        let c = Conn::from_env().expect("LATTICE_URL and LATTICE_COOKIE");
        let before = c.forum_board("general").unwrap();
        let stamp = crate::api::since_epoch().unwrap().as_secs();
        let title = format!("Posted natively {stamp}");
        c.forum_submit("general", &title, "", "Text with *marks*, an & and a = sign.\n\nSecond paragraph: é.", &forum_tags("native second").unwrap()).unwrap();
        let after = c.forum_board("general").unwrap();
        assert_eq!(after.count, before.count + 1);
        let made = after.posts.iter().find(|p| p.title == title).expect("the thread is listed");
        assert_eq!(made.tags, ["native", "second"]);
        let read = |c: &Conn| c.forum_thread("general", made.id).unwrap();
        assert_eq!(read(&c).post.body.as_deref(), Some("Text with *marks*, an & and a = sign.\n\nSecond paragraph: é."));
        // a comment, and an answer to it, sit where they were put
        c.forum_comment("general", made.id, None, "A comment, with a + and a % in it.").unwrap();
        let first = read(&c).comments[0].clone();
        assert_eq!((first.body.as_str(), first.parent), ("A comment, with a + and a % in it.", None));
        c.forum_comment("general", made.id, Some(first.id), "An answer.").unwrap();
        let t = read(&c);
        assert_eq!(comment_order(&t.comments).into_iter().map(|(d, c)| (d, c.body.as_str())).collect::<Vec<_>>(), [(0, "A comment, with a + and a % in it."), (1, "An answer.")]);
        // a link thread with no text
        c.forum_submit("general", &format!("A link {stamp}"), "https://example.org/a?b=c&d=e", "", &[]).unwrap();
        let linked = c.forum_board("general").unwrap();
        assert_eq!(linked.posts.iter().find(|p| p.title == format!("A link {stamp}")).and_then(|p| p.link.clone()).as_deref(), Some("https://example.org/a?b=c&d=e"));
        // a point is given once, a pin goes on and comes off, tags are set and cleared
        c.forum_vote("general", made.id).unwrap();
        c.forum_vote("general", made.id).unwrap();
        c.forum_pin("general", made.id, true).unwrap();
        c.forum_set_tags("general", made.id, &forum_tags("changed").unwrap()).unwrap();
        let p = read(&c).post;
        assert_eq!((p.up, p.pinned, p.tags.clone()), (1, true, vec!["changed".to_owned()]));
        c.forum_pin("general", made.id, false).unwrap();
        c.forum_set_tags("general", made.id, &[]).unwrap();
        let p = read(&c).post;
        assert!(!p.pinned && p.tags.is_empty(), "{p:?}");
        // the answer is deleted and the comment stays, then the link thread goes whole
        let answer = read(&c).comments.iter().find(|k| k.parent.is_some()).unwrap().id;
        c.forum_delete("general", made.id, Some(answer)).unwrap();
        assert_eq!(read(&c).comments.iter().map(|k| k.body.as_str()).collect::<Vec<_>>(), ["A comment, with a + and a % in it."]);
        let gone = linked.posts.iter().find(|p| p.title == format!("A link {stamp}")).unwrap().id;
        c.forum_delete("general", gone, None).unwrap();
        assert!(!c.forum_board("general").unwrap().posts.iter().any(|p| p.id == gone));
        assert!(c.forum_thread("general", gone).unwrap_err().starts_with("404"));
        // this ship was refused nothing, the page of refusals says so, and clearing none is taken
        assert!(c.forum_notes().unwrap().is_empty());
        c.forum_notes_clear().unwrap();
        assert!(c.forum_notes().unwrap().is_empty());
        // a thread with no title is refused by the form, and a board that is not there says so
        assert!(c.forum_submit("general", "", "", "no title", &[]).unwrap_err().starts_with("400"));
        assert!(c.forum_submit("no-such-board", "x", "", "", &[]).unwrap_err().starts_with("404"));
    }

    /// Boards against a ship: made, changed, flipped and deleted. It needs nothing first and can run again.
    #[test]
    #[ignore]
    fn live_forum_boards() {
        let c = Conn::from_env().expect("LATTICE_URL and LATTICE_COOKIE");
        let name = format!("made-{}", crate::api::since_epoch().unwrap().as_secs());
        c.forum_new(&name, "Made & named", "A board, with a \"description\".", "reader").unwrap();
        assert!(c.forum_boards().unwrap().iter().any(|b| b.board == name), "the board is on the index");
        let b = c.forum_board(&name).unwrap();
        assert_eq!((b.title.as_str(), b.description.as_str(), b.public, b.count), ("Made & named", "A board, with a \"description\".", true, 0));
        c.forum_edit(&name, "Renamed", "").unwrap();
        c.forum_flip_public(&name).unwrap();
        let b = c.forum_board(&name).unwrap();
        assert_eq!((b.title.as_str(), b.description.as_str(), b.public), ("Renamed", "", false));
        c.forum_flip_public(&name).unwrap();
        assert!(c.forum_board(&name).unwrap().public);
        // a board made again under a name taken does not take the first one's place
        c.forum_submit(&name, "Kept", "", "text", &[]).unwrap();
        c.forum_new(&name, "Second", "", "poster").unwrap();
        let b = c.forum_board(&name).unwrap();
        eprintln!("made again under the same name, the board is titled {:?} with {} thread(s)", b.title, b.count);
        assert!(c.forum_new("Bad Name", "x", "", "poster").unwrap_err().starts_with("400"));
        assert!(c.forum_new(&format!("{name}-x"), "", "", "poster").unwrap_err().starts_with("400"));
        assert!(c.forum_new(&format!("{name}-y"), "t", "", "king").unwrap_err().starts_with("400"));
        c.forum_board_delete(&name).unwrap();
        assert!(!c.forum_boards().unwrap().iter().any(|b| b.board == name));
        assert!(c.forum_board(&name).unwrap_err().starts_with("404"));
    }

    #[test]
    fn a_moderation_page_reads_as_the_ship_writes_it() {
        let m = board_mod(include_str!("forum_mod_public.html")).unwrap();
        assert_eq!(m.default_role, "poster");
        assert!(m.public && m.prune);
        assert_eq!(m.comets, Some(false));
        assert_eq!(m.sidebar, "Rules & <b>such</b>\nsee https://example.com \"q\"");
        assert_eq!((m.min_score, m.after_days), (3, 9));
        assert_eq!(m.roles, [("~bud".to_owned(), "reader".to_owned()), ("~nec".to_owned(), "moderator".to_owned())]);
        let m = board_mod(include_str!("forum_mod_private.html")).unwrap();
        assert!(!m.public);
        assert_eq!(m.comets, None, "a private board takes no comets either way");
        // a page with no roles, no sidebar and pruning off, as a new board's is
        let bare = "<p class=\"me\">Default role: reader</p><textarea name=\"sidebar\" rows=\"6\" cols=\"60\"></textarea><input type=\"checkbox\" name=\"prune-enabled\" value=\"on\" /><input type=\"number\" name=\"min-score\" value=\"2\" min=\"0\" /><input type=\"number\" name=\"after-days\" value=\"7\" min=\"1\" /><p class=\"me\">No explicit roles set. Everyone gets the default role.</p>";
        assert_eq!(board_mod(bare).unwrap(), BoardMod { default_role: "reader".into(), min_score: 2, after_days: 7, ..BoardMod::default() });
        assert_eq!(board_mod("<html>some other page</html>"), None);
    }

    #[test]
    fn a_boards_address_reads_as_whose_board_it_is() {
        let key = |t: &str| board_key(t, "~zod");
        assert_eq!(key("urb://~nec/forum/chat"), Ok(("~nec/chat".into(), None)));
        assert_eq!(key(" ~sampel-palnet/forum/b2/14/ "), Ok(("~sampel-palnet/b2".into(), Some(14))));
        assert_eq!(key("~nec/chat/3"), Ok(("~nec/chat".into(), Some(3))));
        // this ship's own board is read the plain way
        assert_eq!(key("urb://~zod/forum/chat"), Ok(("chat".into(), None)));
        for bad in ["", "chat", "~nec", "nec/chat", "~nec/Chat", "~nec/forum", "~nec/chat/x", "~nec/a/1/2", "urb://~nec/pages/chat/1/2"] {
            assert!(key(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_ship_that_did_not_answer_is_told_from_one_that_said_no() {
        for e in ["http://localhost:1/apps/lattice/page-dump: Connection Failed: Connect error: Connection refused (os error 111)", "timed out reading response", "502: bad gateway", "504: "] {
            assert!(gone(e), "{e}");
        }
        for e in ["403: sign in", "404: {\"error\":\"no such page\"}", "500: crashed", "409: taken"] {
            assert!(!gone(e), "{e}");
        }
        assert_eq!([ago(5), ago(60), ago(150), ago(3600), ago(90_000), ago(200_000)], ["just now", "1 minute ago", "2 minutes ago", "1 hour ago", "1 day ago", "2 days ago"]);
    }

    #[test]
    fn a_tree_kept_is_read_back_with_every_text_for_its_own_ship() {
        let dir = std::env::temp_dir().join(format!("lr-kept-{}", std::process::id()));
        let file = dir.join("deep").join("kept.json");
        assert!(kept_at(&file).is_none(), "nothing is kept before anything is read");
        let nodes = vec![Node { path: "notes".into(), dname: "Notes".into(), ..Node::default() }, Node { path: "notes/a".into(), page: true, kind: "md".into(), rev: 7, body: Some("# A\n\ntext \u{e9}\n".into()), ..Node::default() }];
        keep_at(&file, nodes).unwrap();
        let (d, age) = kept_at(&file).unwrap();
        assert!(age < 60 && d.since.is_empty());
        assert_eq!((d.nodes.len(), d.nodes[0].dname.as_str(), d.nodes[1].rev, d.nodes[1].body.as_deref()), (2, "Notes", 7, Some("# A\n\ntext \u{e9}\n")));
        // each ship's address has its own file
        assert_ne!(kept_path("http://ship.example:8080", "~zod"), kept_path("http://other.example", "~zod"));
        assert!(kept_path("http://ship.example:8080", "~zod").unwrap().ends_with("lattice-rune/kept-~zod+http%3A%2F%2Fship.example%3A8080.json"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_save_that_waits_is_one_for_each_page_and_keeps_what_the_first_knew() {
        let page = |name: &str, body: &str| Page { name: name.into(), body: body.into(), kind: "md".into(), rev: 0 };
        let mut q = Queue::new();
        enqueue(&mut q, &page("a", "one"), Some(4), false, 10);
        enqueue(&mut q, &page("made", "new"), None, true, 11);
        // saved again: the newer text, over the revision the ship last gave, not one this device made up
        enqueue(&mut q, &page("a", "two"), Some(9), false, 12);
        enqueue(&mut q, &page("made", "newer"), None, false, 13);
        enqueue(&mut q, &page("first", "on rev 0"), Some(0), false, 14);
        assert_eq!(q.len(), 3);
        assert_eq!(q["a"], Queued { kind: "md".into(), body: "two".into(), base: Some(4), is_new: false, at: 12, tries: 0, ..Queued::default() });
        assert_eq!((q["made"].body.as_str(), q["made"].is_new), ("newer", true));
        // kept in a file and read back the same. A file that is not there, or not a queue, is an empty one
        let file = std::env::temp_dir().join(format!("lr-queue-{}", std::process::id())).join("waiting.json");
        assert!(queue_at(&file).is_empty());
        write_private(&file, &serde_json::to_vec(&q).unwrap()).unwrap();
        assert_eq!(queue_at(&file), q);
        // a claim of rev 0 is kept as one, and a file from before claims were marked reads its 0 as no claim
        assert_eq!(queue_at(&file)["first"].base, Some(0));
        write_private(&file, br#"{"old":{"kind":"md","body":"x","base":0},"older":{"kind":"md","body":"y","base":3}}"#).unwrap();
        let old = queue_at(&file);
        assert_eq!((old["old"].base, old["older"].base), (None, Some(3)));
        std::fs::write(&file, "not json").unwrap();
        assert!(queue_at(&file).is_empty());
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
        assert!(queue_path("http://ship.example:8080", "~zod").unwrap().ends_with("lattice-rune/waiting-~zod+http%3A%2F%2Fship.example%3A8080.json"));
    }

    #[test]
    fn a_waiting_save_leaves_only_when_sending_again_would_not_mend_it() {
        for e in ["400: bad", "404: no such folder", "409: page exists", "410: gone", "413: too large", "422: x"] {
            assert!(replay_drop(e), "{e}");
        }
        for e in ["http://ship/apps/lattice/page-save: Connection refused", "500: crash", "502: bad gateway", "401: sign in", "403: no", "408: slow", "429: wait"] {
            assert!(!replay_drop(e), "{e}");
        }
        // as the ship flattens a name for its own kept copies: a/b and a-b do not share one
        assert_eq!(aside_name("edit", "notes/a-b", "20261118-012233"), "conflicts/offline-edit-notes-a~db-20261118-012233");
        assert_ne!(aside_name("create", "a/b", "s"), aside_name("create", "a-b", "s"));
        assert_eq!(aside_name("create", "~x", "s"), "conflicts/offline-create-~~x-s");
    }

    /// Saves that waited, sent to a ship: an edit over the revision it knew, one over a page since changed, a page made here, and one whose name was taken meanwhile.
    #[test]
    #[ignore]
    fn live_send_queued() {
        let c = Conn::from_env().expect("LATTICE_URL and LATTICE_COOKIE");
        let name = format!("waited/a-{}", crate::api::since_epoch().unwrap().as_secs());
        let q = |body: &str, base: u64, is_new: bool| Queued { kind: "md".into(), body: body.into(), base: Some(base), is_new, at: 0, tries: 0, ..Queued::default() };
        // made here: it goes as a new page
        let Sent::Done { rev: r1, kept: None } = c.send_queued(&name, &q("first\n", 0, true)) else { panic!("a new page is taken") };
        assert_eq!(c.page(&name).unwrap().body, "first\n");
        // sent again, as after a try that landed unseen: the same text there is not a collision
        assert_eq!(c.send_queued(&name, &q("first\n", 0, true)), Sent::Done { rev: r1, kept: None });
        // a page starts at revision 0, and a save that names 0 claims it: the ship is there, so it is plain
        let Sent::Done { rev: r2, kept: None } = c.send_queued(&name, &q("second\n", r1, false)) else { panic!("an edit over a new page is plain") };
        assert!((r1, r2) == (0, 1), "{r1} {r2}");
        // an edit over the revision the ship has: applied, nothing kept
        let Sent::Done { rev: r2b, kept: None } = c.send_queued(&name, &q("second, again\n", r2, false)) else { panic!("an edit over the ship's own revision is plain") };
        // an edit written over a revision the ship has moved past: applied all the same, and what it replaced is kept
        let Sent::Done { rev: r3, kept: Some(kept) } = c.send_queued(&name, &q("third, written away\n", r2, false)) else { panic!("a conflict is flagged") };
        assert!(r3 > r2b && kept.starts_with("conflicts/"), "{kept}");
        assert_eq!(c.page(&name).unwrap().body, "third, written away\n");
        assert_eq!(c.page(&kept).unwrap().body, "second, again\n", "the text replaced is kept");
        // a page made here under a name taken meanwhile by another text: kept aside, the ship's page untouched
        let Sent::Aside(alt, why) = c.send_queued(&name, &q("made away under the same name\n", 0, true)) else { panic!("a taken name keeps the text aside") };
        assert!(why.starts_with("409") && alt.starts_with("conflicts/offline-create-waited-a~d"), "{alt} {why}");
        assert_eq!(c.page(&alt).unwrap().body, "made away under the same name\n");
        assert_eq!(c.page(&name).unwrap().body, "third, written away\n");
        // a memory that waited: written, and written again over itself, the last one winning
        let key = format!("rune/waited-{}", name.rsplit('-').next().unwrap());
        assert_eq!(c.send_queued(&know_queue_name(&key), &q("a fact kept away\n", 0, false)), Sent::Done { rev: 0, kept: None });
        assert_eq!(c.send_queued(&know_queue_name(&key), &q("the fact, changed\n", 0, false)), Sent::Done { rev: 0, kept: None });
        assert_eq!(c.know_all().unwrap().iter().find(|k| k.key == format!("/{key}")).map(|k| k.body.trim().to_owned()), Some("the fact, changed".into()));
        c.know_delete(&format!("/{key}")).unwrap();
        // a ship that is not there: it stays waiting
        let away = Conn { url: "http://127.0.0.1:9".into(), cookie: String::new() };
        assert!(matches!(away.send_queued(&name, &q("x", 1, false)), Sent::Stop(_)));
        for n in [name, kept, alt] {
            c.delete(&n).unwrap();
        }
    }

    #[test]
    fn a_memory_that_waits_is_put_over_what_was_read() {
        let mut q = Queue::new();
        let page = |name: &str, body: &str| Page { name: name.into(), body: body.into(), kind: "md".into(), rev: 0 };
        enqueue(&mut q, &Page { name: know_queue_name("/project/a"), ..page("", "changed away") }, None, false, 1);
        enqueue(&mut q, &Page { name: know_queue_name("made/away"), ..page("", "new") }, None, false, 2);
        // a page of the same name waits beside it, and is no memory
        enqueue(&mut q, &page("project/a", "a page"), Some(3), false, 3);
        assert_eq!(q.len(), 3);
        assert_eq!((queued_know("know:project/a"), queued_know("project/a")), (Some("project/a"), None));
        let read = vec![Know { key: "/project/a".into(), body: "as read".into(), tags: vec!["core".into()], updated: "~2026.1.1".into() }, Know { key: "/other".into(), body: "untouched".into(), ..Know::default() }];
        let got = knows_with(read, &q);
        assert_eq!(got.iter().map(|k| (k.key.as_str(), k.body.as_str())).collect::<Vec<_>>(), [("/project/a", "changed away"), ("/other", "untouched"), ("/made/away", "new")]);
        assert_eq!(got[0].tags, ["core"], "what else the ship said of it stays");
    }

    #[test]
    fn a_delete_or_a_move_that_waits_settles_the_saves_that_wait() {
        let page = |name: &str, body: &str| Page { name: name.into(), body: body.into(), kind: "md".into(), rev: 0 };
        let mv = |from: &str, to: &str| QueuedOp::Move { from: from.into(), to: to.into(), dname: String::new(), dnames: String::new() };
        let (mut ops, mut q) = (Vec::new(), Queue::new());
        enqueue(&mut q, &page("notes/a", "A"), Some(4), false, 1);
        enqueue(&mut q, &page("notes/sub/b", "B"), None, true, 2);
        enqueue(&mut q, &page("notes-other", "O"), Some(2), false, 3);
        enqueue(&mut q, &Page { name: know_queue_name("notes/a"), ..page("", "a memory") }, None, false, 4);
        // a folder moved: the saves under it go with it, and name no revision. One beside it, and a memory of the same name, stay
        enqueue_op(&mut ops, &mut q, mv("notes", "kept"));
        assert_eq!(q.keys().map(String::as_str).collect::<Vec<_>>(), ["kept/a", "kept/sub/b", "know:notes/a", "notes-other"]);
        assert_eq!((q["kept/a"].base, q["kept/sub/b"].is_new, q["notes-other"].base), (None, true, Some(2)));
        // a page deleted under its new name: its save is dropped, the others wait
        enqueue_op(&mut ops, &mut q, QueuedOp::Del("kept/a".into()));
        assert_eq!(q.keys().map(String::as_str).collect::<Vec<_>>(), ["kept/sub/b", "know:notes/a", "notes-other"]);
        assert_eq!(ops, [mv("notes", "kept"), QueuedOp::Del("kept/a".into())], "in the order made");
        // a page made away and deleted away leaves nothing to send
        let (mut ops2, mut q2) = (Vec::new(), Queue::new());
        enqueue(&mut q2, &page("scratch", "s"), None, true, 1);
        enqueue_op(&mut ops2, &mut q2, QueuedOp::DelPage("scratch".into()));
        assert!(ops2.is_empty() && q2.is_empty());
        // a subtree delete drops is_new saves under it and still enqueues Del in case the ship holds children
        let (mut ops3, mut q3) = (Vec::new(), Queue::new());
        enqueue(&mut q3, &page("scratch", "s"), None, true, 1);
        enqueue(&mut q3, &page("scratch/child", "c"), None, true, 2);
        enqueue_op(&mut ops3, &mut q3, QueuedOp::Del("scratch".into()));
        assert!(q3.is_empty());
        assert_eq!(ops3, [QueuedOp::Del("scratch".into())]);
        // the tree as read shows as it is once they are done
        let node = |path: &str, page: bool| Node { path: path.into(), page, ..Node::default() };
        let shown = ops_over(vec![node("notes", false), node("notes/a", true), node("notes/sub/b", true), node("notes-other", true), node("x", true)], &ops);
        assert_eq!(shown.iter().map(|n| n.path.as_str()).collect::<Vec<_>>(), ["kept", "kept/sub/b", "notes-other", "x"]);
        // a move with a name to show
        let shown = ops_over(vec![node("x", true)], &[QueuedOp::Move { from: "x".into(), to: "my-page".into(), dname: "My Page".into(), dnames: String::new() }]);
        assert_eq!((shown[0].path.as_str(), shown[0].dname.as_str()), ("my-page", "My Page"));
        // offline NewFolder adds missing folder and ancestor nodes and holds pages under it
        let with_dir = ops_over(Vec::new(), &[QueuedOp::NewFolder { path: "notes/sub".into(), dname: "Sub".into(), dnames: String::new() }]);
        assert_eq!(with_dir.len(), 2);
        assert!(with_dir.iter().any(|n| !n.page && n.path == "notes"));
        assert!(with_dir.iter().any(|n| !n.page && n.path == "notes/sub" && n.dname == "Sub"));
        assert!(held_by(&[QueuedOp::NewFolder { path: "notes/sub".into(), dname: String::new(), dnames: String::new() }], "notes/sub/page"));
        // Queued.tries round-trips and resets to 0 on fresh enqueue
        let mut tq = Queue::new();
        tq.insert("p".into(), Queued { kind: "md".into(), body: "old".into(), base: Some(2), is_new: false, at: 1, tries: 3, ..Queued::default() });
        let rt: Queue = serde_json::from_str(&serde_json::to_string(&tq).unwrap()).unwrap();
        assert_eq!(rt["p"].tries, 3);
        enqueue(&mut tq, &Page { name: "p".into(), body: "new".into(), kind: "md".into(), rev: 2 }, Some(2), false, 2);
        assert_eq!(tq["p"].tries, 0);
        assert!(ops_path("http://ship.example:8080", "~zod").unwrap().ends_with("lattice-rune/ops-~zod+http%3A%2F%2Fship.example%3A8080.json"));
    }

    /// Deletes and moves that waited, sent to a ship in order, and a save carried by a move.
    #[test]
    #[ignore]
    fn live_send_ops() {
        let c = Conn::from_env().expect("LATTICE_URL and LATTICE_COOKIE");
        let t = crate::api::since_epoch().unwrap().as_secs();
        let (a, b, to) = (format!("ops{t}/a"), format!("ops{t}/b"), format!("ops{t}/moved"));
        let q = |body: &str, base: u64, is_new: bool| Queued { kind: "md".into(), body: body.into(), base: Some(base), is_new, at: 0, tries: 0, ..Queued::default() };
        for n in [&a, &b] {
            assert!(matches!(c.send_queued(n, &q("as made\n", 0, true)), Sent::Done { .. }));
        }
        // made away: a moved to a new name with an edit waiting on it, then b deleted
        let (mut ops, mut saves) = (Vec::new(), Queue::new());
        enqueue(&mut saves, &Page { name: a.clone(), body: "edited before the move\n".into(), kind: "md".into(), rev: 0 }, Some(0), false, 1);
        enqueue_op(&mut ops, &mut saves, QueuedOp::Move { from: a.clone(), to: to.clone(), dname: String::new(), dnames: String::new() });
        enqueue_op(&mut ops, &mut saves, QueuedOp::Del(b.clone()));
        for op in &ops {
            c.send_op(op).unwrap();
        }
        for (name, w) in &saves {
            assert!(matches!(c.send_queued(name, w), Sent::Done { kept: None, .. }), "{name}");
        }
        assert_eq!(c.page(&to).unwrap().body, "edited before the move\n");
        // the tree is what says a page is gone: the ship still answers a read of a moved or deleted page by name
        let names: Vec<String> = c.dump("").unwrap().nodes.into_iter().filter(|n| n.page).map(|n| n.path).collect();
        assert!(names.contains(&to) && !names.contains(&a) && !names.contains(&b), "{names:?}");
        // a delete of nothing is answered as done, and a move of nothing is refused for good, which is what lets it be dropped
        c.send_op(&QueuedOp::Del(b.clone())).unwrap();
        let gone_from = c.send_op(&QueuedOp::Move { from: a.clone(), to: format!("ops{t}/x"), dname: String::new(), dnames: String::new() }).unwrap_err();
        assert!(gone_from.starts_with("404") && replay_drop(&gone_from), "{gone_from}");
        c.delete(&to).unwrap();
    }

    #[test]
    fn an_agent_key_is_asked_for_and_read_as_the_ships_page_does() {
        let ask = KeyAsk { name: " laptop Claude ".into(), by: "claude-laptop".into(), memory: "write".into(), pages: "read".into(), web: "off".into(), skills: "none".into(), ..KeyAsk::default() };
        assert_eq!(key_request(&ask).unwrap(), serde_json::json!({"name": "laptop Claude", "by": "claude-laptop", "scope": {"memory": "write", "pages": {"all": "read"}, "web": {"off": null}, "sensitive": false, "skills": "none"}}));
        let scoped = KeyAsk { pages: "some".into(), pages_read: "/notes, projects ,".into(), pages_write: "notes/agent".into(), web: "some".into(), web_ship: " ~nec ".into(), web_read: "/x".into(), sensitive: true, ..ask.clone() };
        let v = key_request(&scoped).unwrap();
        assert_eq!(v["scope"]["pages"], serde_json::json!({"some": {"read": ["/notes", "/projects"], "write": ["/notes/agent"]}}));
        assert_eq!(v["scope"]["web"], serde_json::json!({"some": {"~nec": {"read": ["/x"], "write": []}}}));
        assert_eq!(v["scope"]["sensitive"], true);
        assert_eq!(key_request(&KeyAsk { web: "all".into(), ..ask.clone() }).unwrap()["scope"]["web"], serde_json::json!({"all": null}));
        for bad in [KeyAsk { name: " ".into(), ..ask.clone() }, KeyAsk { by: "has space".into(), ..ask.clone() }, KeyAsk { by: String::new(), ..ask.clone() }, KeyAsk { by: "x".repeat(65), ..ask.clone() }, KeyAsk { web: "some".into(), ..ask.clone() }] {
            assert!(key_request(&bad).is_err(), "{bad:?}");
        }
        let listed = r#"[{"id":"k1","name":"laptop","by":"claude","scope":{"memory":"write","pages":{"some":{"read":["/notes"],"write":["/notes/agent"]}},"web":{"some":{"~nec":{"read":["/x"],"write":[]},"~bus":{"read":["/y"],"write":["/y/out"]}}},"sensitive":true,"skills":"read"},"made":"~2026.11.17..17.25.11..b165","used":"~2026.11.18..6.5.0..0000","tainted_until":"~2026.11.18..18.5.0..0000"},{"id":"k2","name":"old","by":"hermes","scope":{"memory":"read","pages":{"all":"none"},"web":{"off":null},"sensitive":false},"made":"~2026.1.2..3.4.5..0000","used":null}]"#;
        let keys = agent_keys(listed).unwrap();
        assert_eq!(keys[0].id, "k1");
        assert_eq!(keys[0].title, "laptop (writes as claude)");
        assert_eq!(keys[0].detail, "memory write, pages scoped (read /notes; write /notes/agent), other ships ~nec (read /x; write ), ~bus (read /y; write /y/out), skills read, reads sensitive memories. Made 2026-11-17 17:25 UTC, last used 2026-11-18 06:05 UTC. Read sensitive content, so until 2026-11-18 18:05 UTC it writes only sensitive");
        assert_eq!(keys[0].ask, KeyAsk { name: "laptop".into(), by: "claude".into(), memory: "write".into(), pages: "some".into(), pages_read: "/notes".into(), pages_write: "/notes/agent".into(), web: "some".into(), web_ship: "~nec".into(), web_read: "/x".into(), web_write: String::new(), skills: "read".into(), sensitive: true });
        assert_eq!(keys[0].extra_web.len(), 1);
        assert!(keys[0].extra_web.contains_key("~bus"));
        // editing k1 keeps extra_web ships intact and drops `by` from the update body
        let mut edited = keys[0].ask.clone();
        edited.name = " laptop 2 ".into();
        edited.skills = "write".into();
        let upd = key_update_request(&edited, &keys[0].extra_web).unwrap();
        assert_eq!(upd["name"], "laptop 2");
        assert!(upd.get("by").is_none());
        assert_eq!(upd["scope"]["skills"], "write");
        assert_eq!(upd["scope"]["web"]["some"]["~nec"], serde_json::json!({"read": ["/x"], "write": []}));
        assert_eq!(upd["scope"]["web"]["some"]["~bus"], serde_json::json!({"read": ["/y"], "write": ["/y/out"]}));
        assert!(key_update_request(&KeyAsk { name: " ".into(), ..edited.clone() }, &serde_json::Map::new()).is_err());
        assert!(key_update_request(&KeyAsk { name: "\u{1f600}".repeat(51), ..edited.clone() }, &serde_json::Map::new()).is_err());
        assert!(key_update_request(&KeyAsk { web: "some".into(), web_ship: " ".into(), ..edited.clone() }, &serde_json::Map::new()).is_err());
        assert!(key_update_request(&KeyAsk { web: "some".into(), web_ship: "nec".into(), ..edited.clone() }, &serde_json::Map::new()).is_err());
        // empty first ship with extra_web still keeps extra_web
        let kept_only = key_update_request(&KeyAsk { web: "some".into(), web_ship: String::new(), ..edited }, &keys[0].extra_web).unwrap();
        assert_eq!(kept_only["scope"]["web"]["some"], serde_json::json!({"~bus": {"read": ["/y"], "write": ["/y/out"]}}));
        assert_eq!(keys[1].detail, "memory read, pages none, other ships none, skills none. Made 2026-01-02 03:04 UTC, never used");
        assert!(agent_keys("{}").is_err());
    }

    /// Agent keys against a ship: made, listed, edited, refused, revoked.
    #[test]
    #[ignore]
    fn live_agent_keys() {
        let c = Conn::from_env().expect("LATTICE_URL and LATTICE_COOKIE");
        let by = format!("rune-{}", crate::api::since_epoch().unwrap().as_secs());
        let ask = KeyAsk { name: "Rune's test key".into(), by: by.clone(), memory: "read".into(), pages: "some".into(), pages_read: "notes".into(), web: "off".into(), skills: "none".into(), ..KeyAsk::default() };
        let token = c.key_mint(&key_request(&ask).unwrap()).unwrap();
        assert!(token.len() > 20, "a secret is given once");
        let keys = c.keys().unwrap();
        let k = keys.iter().find(|k| k.title == format!("Rune's test key (writes as {by})")).expect("the key is listed");
        assert!(k.detail.starts_with("memory read, pages scoped (read /notes; write ), other ships none, skills none. Made 20") && k.detail.ends_with("never used"), "{}", k.detail);
        // edit permissions and name in place, keeping the same id and bearer token
        let mut edited = k.ask.clone();
        edited.name = "Rune's edited key".into();
        edited.memory = "write".into();
        edited.skills = "read".into();
        edited.sensitive = true;
        c.key_update(&k.id, &key_update_request(&edited, &k.extra_web).unwrap()).unwrap();
        let after = c.keys().unwrap();
        let k2 = after.iter().find(|x| x.id == k.id).expect("updated key still listed under same id");
        assert_eq!(k2.title, format!("Rune's edited key (writes as {by})"));
        assert!(k2.detail.starts_with("memory write, pages scoped (read /notes; write ), other ships none, skills read, reads sensitive memories. Made 20"), "{}", k2.detail);
        // the same name to write as is refused, with the ship's reason
        let again = c.key_mint(&key_request(&ask).unwrap()).unwrap_err();
        eprintln!("a second key writing as the same name: {again}");
        assert!(again.starts_with("409") || again.starts_with("400"), "{again}");
        c.key_revoke(&k.id).unwrap();
        assert!(!c.keys().unwrap().iter().any(|x| x.id == k.id));
    }

    #[test]
    fn the_runtime_and_the_token_are_said_as_the_ships_page_says_them() {
        let st = |have: Option<&str>, busy, source, error: Option<&str>| ScadStatus { pin: "2026.05".into(), size: 4_260_000, have: have.map(str::to_owned), files: None, error: error.map(str::to_owned), busy, source };
        assert_eq!(st(None, false, true, None).says(), ("Not installed.".into(), Some("Install (4.3 MB)".into()), false));
        assert_eq!(st(None, false, true, Some("fetch failed")).says().0, "Not installed: fetch failed");
        assert_eq!(st(None, false, false, None).says(), ("This build of lattice names no address to install from.".into(), None, false));
        assert_eq!(st(Some("2026.05"), false, true, None).says(), ("OpenSCAD 2026.05 is installed.".into(), None, true));
        assert_eq!(st(Some("2025.01"), false, true, Some("x")).says(), ("OpenSCAD 2025.01 is installed. This lattice offers 2026.05. The last update failed: x".into(), Some("Update to 2026.05 (4.3 MB)".into()), true));
        assert_eq!(st(Some("2025.01"), true, true, None).says(), ("installing, this takes a little while...".into(), None, false));
        // as the ship writes it, with nothing installed
        let read: ScadStatus = serde_json::from_str(r#"{"pin":"2026.05","size":4260000,"have":null,"error":null,"busy":false,"source":true}"#).unwrap();
        assert_eq!(read, st(None, false, true, None));
        let t = |token, orrery| TileStatus { token, orrery, ..TileStatus::default() };
        assert_eq!([tiles_say(&t(false, false)), tiles_say(&t(true, false)), tiles_say(&t(true, true))], ["No token is set.", "A token is set. It is never shown again.", "Using the Mapbox token set in orrery. A token saved here is used instead."]);
    }

    /// The ship's OpenSCAD runtime: its state read, installed from the address the ship names, and dropped. The install fetches about 4 MB.
    #[test]
    #[ignore]
    fn live_scad_runtime() {
        let c = Conn::from_env().expect("LATTICE_URL and LATTICE_COOKIE");
        let st = c.scad_status().unwrap();
        eprintln!("before: {st:?}");
        assert!(!st.pin.is_empty() && st.size > 1_000_000);
        if !st.source {
            eprintln!("this build names no address to install from: the install is not tried");
            return;
        }
        c.scad_runtime(true).unwrap();
        let mut now = c.scad_status().unwrap();
        for _ in 0..150 {
            if !now.busy {
                break;
            }
            std::thread::sleep(Duration::from_secs(2));
            now = c.scad_status().unwrap();
        }
        eprintln!("after the install: {now:?}");
        assert!(!now.busy, "the install ends");
        assert!(now.have.as_deref() == Some(now.pin.as_str()) || now.error.is_some(), "it is installed, or the ship says why not");
        c.scad_runtime(false).unwrap();
        assert_eq!(c.scad_status().unwrap().have, None);
    }

    /// The Commons mirror against a ship: its state read, turned on and off. A fake ship cannot reach the ship that publishes %obelisk, so it is not installed here.
    #[test]
    #[ignore]
    fn live_mirror() {
        let c = Conn::from_env().expect("LATTICE_URL and LATTICE_COOKIE");
        let was = c.obelisk().unwrap();
        eprintln!("before: {was:?}");
        c.mirror(true).unwrap();
        let on = c.obelisk().unwrap();
        c.mirror(false).unwrap();
        let off = c.obelisk().unwrap();
        eprintln!("turned on: {on:?}, turned off: {off:?}");
        assert!(!off.enabled);
        // with %obelisk there the switch is what the ship then says. Without it, the ship's answer is printed, not assumed
        if was.installed {
            assert!(on.enabled);
        }
        c.obelisk_install().unwrap();
    }

    #[test]
    fn going_public_is_what_asks_first() {
        for (was, mode, asks) in [("private", "shared", true), ("", "clearweb", true), ("mixed", "shared", true), ("shared", "clearweb", false), ("clearweb", "shared", false), ("shared", "private", false), ("private", "private", false)] {
            assert_eq!(goes_public(was, mode), asks, "{was} to {mode}");
        }
    }

    /// The search index rebuilt on a ship, and a page then found by a word in it.
    #[test]
    #[ignore]
    fn live_reindex() {
        let c = Conn::from_env().expect("LATTICE_URL and LATTICE_COOKIE");
        c.reindex().unwrap();
    }

    #[test]
    fn an_address_is_made_whole_and_what_stands_there_is_read() {
        assert_eq!(urb_address(" ~nec/notes/a "), Some("urb://~nec/notes/a".into()));
        assert_eq!(urb_address("urb://~sampel-palnet"), Some("urb://~sampel-palnet".into()));
        for bad in ["", "notes/a", "nec/a", "https://example.com", "urb://Notes"] {
            assert_eq!(urb_address(bad), None, "{bad}");
        }
        assert!(urb_is_forum("urb://~nec/forum/chat/3") && urb_is_forum("urb://~nec/forum") && !urb_is_forum("urb://~nec/notes/forum"));
        let page = r##"{"url":"urb://~nec/notes/a","ship":"~nec","own":false,"kind":"page","shared":false,"path":"/notes/a","mode":"md","body":"# A\n","size":4,"comments":[{"author":"~bud","when":"~2026.1.1","body":"hi"}]}"##;
        assert_eq!(
            urb_parse(page),
            Ok(Urb::Page {
                ship: "~nec".into(),
                path: "notes/a".into(),
                kind: "md".into(),
                body: "# A\n".into(),
                comments: vec![Comment { page: String::new(), id: String::new(), author: "~bud".into(), when: "~2026.1.1".into(), body: "hi".into() }],
                comments_open: None,
                comet: None,
            })
        );
        let with_policy = r##"{"url":"urb://~nec/notes/p","ship":"~nec","own":false,"kind":"page","shared":false,"path":"/notes/p","mode":"md","body":"hi","size":2,"comments-open":false,"comet":{"mode":"held","until":1900000000},"comments":[]}"##;
        assert_eq!(
            urb_parse(with_policy),
            Ok(Urb::Page {
                ship: "~nec".into(),
                path: "notes/p".into(),
                kind: "md".into(),
                body: "hi".into(),
                comments: Vec::new(),
                comments_open: Some(false),
                comet: Some(CometPolicy { mode: "held".into(), until: Some(1_900_000_000) }),
            })
        );
        let null_policy = r##"{"url":"urb://~nec/notes/q","ship":"~nec","own":false,"kind":"page","shared":false,"path":"/notes/q","mode":"md","body":"ok","size":2,"comments-open":null,"comet":null,"comments":[]}"##;
        assert_eq!(
            urb_parse(null_policy),
            Ok(Urb::Page {
                ship: "~nec".into(),
                path: "notes/q".into(),
                kind: "md".into(),
                body: "ok".into(),
                comments: Vec::new(),
                comments_open: None,
                comet: None,
            })
        );
        let own = r##"{"url":"urb://~zod/a","ship":"~zod","own":true,"kind":"page","mode":"gmi","name":"a","body":"x","rev":2,"comments":[]}"##;
        assert_eq!(urb_parse(own), Ok(Urb::Page { ship: "~zod".into(), path: "a".into(), kind: "gmi".into(), body: "x".into(), comments: Vec::new(), comments_open: None, comet: None }));
        let folder = r#"{"url":"urb://~nec/notes/","ship":"~nec","own":false,"kind":"folder","path":"/notes","entries":[{"name":"sub","url":"urb://~nec/notes/sub/","folder":true},{"name":"a","url":"urb://~nec/notes/a","folder":false}]}"#;
        assert_eq!(urb_parse(folder), Ok(Urb::Folder { path: "/notes".into(), entries: vec![("sub".into(), "urb://~nec/notes/sub/".into(), true), ("a".into(), "urb://~nec/notes/a".into(), false)] }));
        assert_eq!(urb_parse(r#"{"kind":"binary","mark":"mime","type":"image/png","size":1234}"#), Ok(Urb::Binary { kind: "image/png".into(), size: 1234 }));
        assert_eq!(urb_parse(r#"{"kind":"thread"}"#), Ok(Urb::Forum));
        assert!(urb_parse("{}").is_err() && urb_parse("not json").is_err());
    }

    /// An address read through a ship: its own published page, its own folder, and a ship that is not there.
    #[test]
    #[ignore]
    fn live_urb_read() {
        let c = Conn::from_env().expect("LATTICE_URL and LATTICE_COOKIE");
        let dir = format!("urbt{}", crate::api::since_epoch().unwrap().as_secs());
        let name = format!("{dir}/page");
        let q = Queued { kind: "md".into(), body: "# Read by address\n".into(), base: None, is_new: true, at: 0, tries: 0, ..Queued::default() };
        assert!(matches!(c.send_queued(&name, &q), Sent::Done { .. }));
        c.share(&name, "shared").unwrap();
        let got = c.urb_read(&format!("urb://{}/{name}", c.ship())).unwrap();
        match &got {
            Urb::Page { ship, path, kind, body, comments, .. } => {
                assert_eq!((ship.as_str(), path.as_str(), kind.as_str(), body.as_str()), (c.ship(), name.as_str(), "md", "# Read by address\n"));
                assert!(comments.is_empty());
            }
            other => panic!("expected Urb::Page, got {other:?}"),
        }
        let folder = c.urb_read(&format!("urb://{}/{dir}/", c.ship()));
        eprintln!("the folder's address: {folder:?}");
        let away = c.urb_read("urb://~nec/notes/a").unwrap_err();
        eprintln!("a ship that is not there: {away}");
        assert!(away.starts_with("504") || away.starts_with("404"), "{away}");
        c.delete(&name).unwrap();
    }

    #[test]
    #[ignore = "needs a ship: LATTICE_URL and LATTICE_COOKIE"]
    fn live_wave2_and_3_routes() {
        let c = Conn::from_env().expect("LATTICE_URL and LATTICE_COOKIE");
        let stamp = crate::api::since_epoch().unwrap().as_secs();

        // 1. Remote comment policy on /urb-read (comments-open + comet mode)
        let dir = format!("w3pol{stamp}");
        let page = format!("{dir}/note");
        let q = Queued { kind: "md".into(), body: "# Policy test\n".into(), base: None, is_new: true, at: 0, tries: 0, ..Queued::default() };
        assert!(matches!(c.send_queued(&page, &q), Sent::Done { .. }));
        c.share(&page, "shared").unwrap();
        c.set_comments(&page, false).unwrap();
        c.set_comets(&page, "off").unwrap();
        match c.urb_read(&format!("urb://{}/{page}", c.ship())).unwrap() {
            Urb::Page { comments_open, comet, .. } => {
                assert_eq!(comments_open, Some(false), "comments_open should reflect disabled comments");
                assert_eq!(comet.as_ref().map(|p| p.mode.as_str()), Some("off"), "comet policy should reflect off");
            }
            other => panic!("expected Urb::Page, got {other:?}"),
        }
        c.set_comments(&page, true).unwrap();
        c.set_comets(&page, "held").unwrap();
        match c.urb_read(&format!("urb://{}/{page}", c.ship())).unwrap() {
            Urb::Page { comments_open, comet, .. } => {
                assert_eq!(comments_open, Some(true), "comments_open should reflect enabled comments");
                assert_eq!(comet.as_ref().map(|p| p.mode.as_str()), Some("held"), "comet policy should reflect held");
            }
            other => panic!("expected Urb::Page, got {other:?}"),
        }

        // 2. Page errors & tree job routes
        let errs = c.page_errors(&page).unwrap();
        assert!(errs.is_empty(), "markdown page should have no compile errors, got: {errs}");
        let job = c.tree_job().unwrap();
        assert!(job.job.is_none(), "idle ship should have no active tree job, got: {:?}", job.job);

        // 3. Pruned folder list on rename_as (wrapping a path under a new prefix triggers +prune-husks)
        let moved = format!("w3wrap{stamp}/{page}");
        let rn = real_name(&moved).unwrap();
        let pruned = c.rename_as(&page, &rn).unwrap();
        assert!(pruned.iter().any(|p| p == &dir), "wrapping {page} under w3wrap{stamp}/ should prune {dir}, got {pruned:?}");
        c.delete(&moved).unwrap();

        // 4. Grub editor routes: read an owned page's code grub and read/write a /mime grub
        let gpage = format!("w3grub{stamp}");
        let qg = Queued { kind: "md".into(), body: "grub initial\n".into(), base: None, is_new: true, at: 0, tries: 0, ..Queued::default() };
        assert!(matches!(c.send_queued(&gpage, &qg), Sent::Done { .. }));
        let base = c.base().unwrap();
        let grub_path = format!("{base}/page/{gpage}/code");
        let gs = c.grub_source(&grub_path).unwrap();
        assert!(gs.editable, "markdown code grub should be editable");
        assert_eq!(gs.blot, "/lattice/page");
        assert!(gs.text.contains("grub initial"));
        c.delete(&gpage).unwrap();

        // 5. Skills CRUD + attached file + grub_save on /mime grub + tags + history + trash + restore
        let sname = format!("w2-smoke-{stamp}");
        let sbody = format!("---\nname: {sname}\ndescription: Live smoke skill\n---\n\n# Smoke\n");
        assert!(!c.skill_save(&sname, "SKILL.md", &sbody, None, Some(false)).unwrap(), "SKILL.md save should not conflict");
        assert!(!c.skill_save(&sname, "notes.txt", "attached v1\n", None, None).unwrap(), "attached file save should not conflict");
        let list = c.skills_list().unwrap();
        assert!(list.iter().any(|r| r.name == sname), "created skill should appear in skills_list");
        c.skill_tag(&sname, "smoke", true).unwrap();
        let detail = c.skill_read(&sname).unwrap();
        assert!(detail.tags.iter().any(|t| t == "smoke"));
        assert!(detail.body.contains("Live smoke skill"));
        let (ftext, _) = c.skill_file(&sname, "notes.txt").unwrap();
        assert_eq!(ftext, "attached v1\n");
        let revs = c.skill_history(&sname).unwrap();
        assert!(!revs.is_empty());
        c.skill_file_delete(&sname, "notes.txt").unwrap();
        c.skill_delete(&sname).unwrap();
        let trash = c.skill_trash().unwrap();
        assert!(trash.iter().any(|r| r.name == sname));
        c.skill_restore(&sname).unwrap();
        assert!(c.skills_list().unwrap().iter().any(|r| r.name == sname));
        c.skill_delete(&sname).unwrap();
    }

    #[test]
    fn the_change_stream_is_read_and_says_what_to_read_again() {
        // events come in pieces: only whole ones are taken, and the rest waits
        let mut buf = Vec::new();
        push_sse_bytes(&mut buf, b"event: old /rev\ndata: 41\n\nevent: old /know\ndata: 7\n\nevent: upd /re");
        assert_eq!(sse_events_bytes(&mut buf), [("old /rev".to_owned(), "41".to_owned()), ("old /know".to_owned(), "7".to_owned())]);
        assert_eq!(buf, b"event: upd /re");
        push_sse_bytes(&mut buf, b"v\ndata: 42\n\n: a comment line\n\n");
        assert_eq!(sse_events_bytes(&mut buf), [("upd /rev".to_owned(), "42".to_owned())]);
        assert_eq!(beacon_of("upd /rev", "42"), Some(Beacon::Rev { old: false, stamp: "42".into() }));
        assert_eq!(beacon_of("old /comments", "x"), None, "a comment stamp as it stood is not news");
        assert_eq!(beacon_of("upd /comments", "x"), Some(Beacon::Comments));
        assert_eq!(beacon_of("upd /folds", "x"), Some(Beacon::Folds { old: false, data: "x".into() }));
        let rev = |old, n: &str| Beacon::Rev { old, stamp: n.into() };
        let mut st = BeaconState::default();
        // the first registration is no news: nothing was seen before it
        assert_eq!(st.take(rev(true, "41")), Wants::default());
        assert!(st.live);
        // a change on the live stream is
        assert!(st.take(rev(false, "42")).tree);
        // the stream ends and comes back at the same stamp: nothing was missed
        st.take(Beacon::Down);
        assert!(!st.live);
        assert_eq!(st.take(rev(true, "42")), Wants::default());
        // it comes back at another: something changed while nobody listened
        st.take(Beacon::Down);
        assert!(st.take(rev(true, "45")).tree && st.live);
        // memories have their own stamp
        assert_eq!(st.take(Beacon::Know { old: true, stamp: "7".into() }), Wants::default());
        assert!(st.take(Beacon::Know { old: false, stamp: "8".into() }).know);
        // shares and the inbox say the same stamp again when nothing moved; a "0" stamp at first registration is empty
        assert_eq!(st.take(Beacon::Shares { old: true, stamp: "0".into() }), Wants::default());
        assert_eq!(st.take(Beacon::Shares { old: false, stamp: "0".into() }), Wants::default());
        assert!(st.take(Beacon::Shares { old: false, stamp: "b".into() }).shared);
        assert!(st.take(Beacon::Shares { old: true, stamp: "c".into() }).shared, "moved while the stream was down");
        assert_eq!(st.take(Beacon::Notify { old: true, stamp: "0".into() }), Wants::default());
        assert!(st.take(Beacon::Notify { old: false, stamp: "n2".into() }).inbox && st.take(Beacon::Comments).inbox);
        // listening again: at once in effect after a stream that lived, slower after each that did not, thirty seconds at most
        assert_eq!((beacon_fail(3, true, 80_000, false), beacon_fail(3, true, 2_000, true), beacon_fail(0, true, 2_000, false), beacon_fail(5, false, 0, false)), (0, 0, 1, 5));
        assert_eq!([beacon_wait(0, 0.5), beacon_wait(1, 0.5), beacon_wait(2, 0.5), beacon_wait(3, 0.0), beacon_wait(5, 1.0), beacon_wait(9, 0.5)], [3000, 3000, 6000, 6000, 30_000, 30_000]);
    }

    #[test]
    fn beacon_fresh_install_boot_race_refreshes_shares_and_inbox() {
        let mut st = BeaconState::default();
        // Empty or zero stamps at first registration mean no arrivals yet.
        assert_eq!(st.take(Beacon::Shares { old: true, stamp: String::new() }), Wants::default());
        assert_eq!(st.take(Beacon::Notify { old: true, stamp: String::new() }), Wants::default());
        assert_eq!(st.take(Beacon::Shares { old: true, stamp: "0".into() }), Wants::default());
        assert_eq!(st.take(Beacon::Notify { old: true, stamp: "0".into() }), Wants::default());

        // On a fresh boot where a share and notification already landed before SSE registered,
        // the initial `old` events carry non-zero stamps and must trigger refreshes.
        let mut race = BeaconState::default();
        assert_eq!(race.take(Beacon::Shares { old: true, stamp: "1700000001".into() }), Wants { shared: true, ..Wants::default() });
        assert_eq!(race.take(Beacon::Notify { old: true, stamp: "1700000002".into() }), Wants { inbox: true, ..Wants::default() });
        // Repeating the same stamp on a live update or reconnect is not news.
        assert_eq!(race.take(Beacon::Shares { old: false, stamp: "1700000001".into() }), Wants::default());
        assert_eq!(race.take(Beacon::Notify { old: false, stamp: "1700000002".into() }), Wants::default());
        race.take(Beacon::Down);
        assert_eq!(race.take(Beacon::Shares { old: true, stamp: "1700000001".into() }), Wants::default());
        assert_eq!(race.take(Beacon::Notify { old: true, stamp: "1700000002".into() }), Wants::default());
    }

    #[test]
    fn grant_and_know_grant_parse_notified_and_folder_status() {
        let (url, _) = serve(|a| {
            if a.path.contains("name=folder") || a.path.contains("dir=1") {
                ok(r#"{"ok":true,"notified":false,"folder":true}"#)
            } else if a.path.contains("name=reached") || a.path.contains("name=%2Freached") {
                ok(r#"{"ok":true,"notified":true}"#)
            } else if a.path.contains("name=%2Fminimal") {
                ok(r#"{"ok":true}"#)
            } else if a.path.contains("name=%2Fempty") {
                ok("")
            } else {
                ok(r#"{"ok":true,"notified":false}"#)
            }
        });
        let c = conn(&url, "~zod");
        assert_eq!(c.grant("folder", "~nec", false).unwrap(), Granted { notified: false, folder: true });
        assert_eq!(c.grant("reached", "~nec", true).unwrap(), Granted { notified: true, folder: false });
        assert_eq!(c.grant("offline", "~nec", false).unwrap(), Granted { notified: false, folder: false });

        let ship = Holder::Ship("~nec".into());
        assert_eq!(c.know_grant("/dir", true, &ship, false, 0).unwrap(), KnowGrant::Done(Some(Granted { notified: false, folder: true })));
        assert_eq!(c.know_grant("/reached", false, &ship, true, 0).unwrap(), KnowGrant::Done(Some(Granted { notified: true, folder: false })));
        assert_eq!(c.know_grant("/offline", false, &ship, false, 0).unwrap(), KnowGrant::Done(Some(Granted { notified: false, folder: false })));
        assert_eq!(c.know_grant("/minimal", false, &ship, false, 0).unwrap(), KnowGrant::Done(None));
        assert_eq!(c.know_grant("/empty", false, &ship, false, 0).unwrap(), KnowGrant::Done(None));
    }

    /// The change stream of a ship: registered, and a page saved while it is listened to comes down it.
    #[test]
    #[ignore]
    fn live_beacon() {
        let c = Conn::from_env().expect("LATTICE_URL and LATTICE_COOKIE");
        let base = c.lat_base().unwrap();
        eprintln!("the base: {base}");
        let name = format!("beacon/p{}", crate::api::since_epoch().unwrap().as_secs());
        let (c2, name2) = (c.clone(), name.clone());
        let mut seen = Vec::new();
        let mut saver = None;
        let (registered, bumped) = c
            .beacon_stream(&base, |ev| {
                eprintln!("{ev:?}");
                // once it is registered, a page is saved from elsewhere
                if matches!(ev, Beacon::Rev { old: true, .. }) && saver.is_none() {
                    let (c3, n3) = (c2.clone(), name2.clone());
                    saver = Some(std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_secs(1));
                        c3.send_queued(&n3, &Queued { kind: "md".into(), body: "seen\n".into(), base: None, is_new: true, at: 0, tries: 0, ..Queued::default() })
                    }));
                }
                let done = matches!(ev, Beacon::Rev { old: false, .. });
                seen.push(ev);
                !done
            })
            .unwrap();
        assert!(registered && bumped, "{seen:?}");
        assert!(matches!(saver.unwrap().join().unwrap(), Sent::Done { .. }));
        c.delete(&name).unwrap();
    }

    #[test]
    fn the_connection_is_said_as_it_stands() {
        assert_eq!([link(false, false), link(true, false), link(false, true), link(true, true)], [Link::Connected, Link::Unreachable, Link::SignedOut, Link::Unreachable]);
        assert!(lapsed("403: sign in") && lapsed("401: ") && !lapsed("404: no such page") && !lapsed("http://ship: Connection refused"));
    }

    #[test]
    fn the_ships_software_is_listed_as_the_desktop_lists_it() {
        assert!(bound(200) && bound(403) && bound(406) && !bound(307) && !bound(404));
        let all = Stack { mcp: Some("~zod urbit mcp server".into()), grubbery: true, lattice: true };
        assert!(!all.missing());
        assert_eq!(all.lines()[0], (true, "%mcp", "~zod urbit mcp server".to_owned()));
        let none = Stack::default();
        assert!(none.missing());
        assert_eq!(none.lines().map(|(on, name, word)| (on, name, word)), [(false, "%mcp", "not installed".to_owned()), (false, "%grubbery", "not installed".to_owned()), (false, "lattice", "not installed".to_owned())]);
        assert!(Stack { mcp: Some("x".into()), grubbery: true, lattice: false }.missing());
        assert!(!Stack { mcp: None, grubbery: true, lattice: true }.missing(), "lattice runs: the bootstrap is not asked after");
    }

    /// What a ship has of lattice's software, asked of a fake ship that has lattice.
    #[test]
    #[ignore]
    fn live_stack() {
        let c = Conn::from_env().expect("LATTICE_URL and LATTICE_COOKIE");
        let st = c.stack().unwrap();
        eprintln!("{st:?}");
        assert!(st.grubbery && st.lattice, "the ship this is run against has both");
        assert!(Conn { url: "http://127.0.0.1:9".into(), cookie: String::new() }.stack().is_err(), "a ship that cannot be asked is an error, not an empty list");
    }

    #[test]
    fn pruning_is_checked_before_it_is_sent() {
        assert_eq!(prune_rule(" 0 ", "1"), Ok((0, 1)));
        assert!(prune_rule("-1", "3").is_err() && prune_rule("2", "0").is_err() && prune_rule("2", "").is_err() && prune_rule("x", "3").is_err());
    }

    /// A board's moderation against a ship: roles, sidebar, pruning, comets and invitations.
    #[test]
    #[ignore]
    fn live_forum_mod() {
        let c = Conn::from_env().expect("LATTICE_URL and LATTICE_COOKIE");
        let name = format!("mod-{}", crate::api::since_epoch().unwrap().as_secs());
        c.forum_new(&name, "Moderated", "", "reader").unwrap();
        let m = c.forum_mod(&name).unwrap();
        assert_eq!((m.default_role.as_str(), m.public, m.prune, m.sidebar.as_str(), m.roles.len()), ("reader", true, false, "", 0));
        let comets = m.comets.expect("a public board says whether comets post");
        c.forum_role(&name, "~nec", Some("mod")).unwrap();
        c.forum_role(&name, "~bud", Some("poster")).unwrap();
        c.forum_sidebar(&name, "Be kind & <brief>\nhttps://example.com").unwrap();
        c.forum_prune(&name, Some((4, 12))).unwrap();
        c.forum_comets(&name).unwrap();
        let m = c.forum_mod(&name).unwrap();
        assert_eq!(m.roles, [("~bud".to_owned(), "poster".to_owned()), ("~nec".to_owned(), "moderator".to_owned())]);
        assert_eq!((m.sidebar.as_str(), m.prune, m.min_score, m.after_days, m.comets), ("Be kind & <brief>\nhttps://example.com", true, 4, 12, Some(!comets)));
        c.forum_role(&name, "~nec", None).unwrap();
        c.forum_sidebar(&name, "").unwrap();
        c.forum_prune(&name, None).unwrap();
        let m = c.forum_mod(&name).unwrap();
        // a role taken away is the board's default given by name: the ship still lists the ship
        assert_eq!(m.roles, [("~bud".to_owned(), "poster".to_owned()), ("~nec".to_owned(), "reader".to_owned())]);
        assert_eq!((m.sidebar.as_str(), m.prune), ("", false));
        // a bad ship or role is refused outright
        assert!(c.forum_role(&name, "nec", Some("mod")).unwrap_err().starts_with("400"));
        assert!(c.forum_role(&name, "~nec", Some("king")).unwrap_err().starts_with("400"));
        // only a private board has members: an invitation holds though the other ship is not there to be told
        assert!(c.forum_invite(&name, "~nec", true).unwrap_err().starts_with("400"));
        c.forum_flip_public(&name).unwrap();
        assert_eq!(c.forum_mod(&name).unwrap().comets, None);
        assert_eq!(c.forum_invite(&name, "~nec", true), Ok(false));
        c.forum_invite(&name, "~nec", false).unwrap();
        assert!(c.forum_invite(&name, c.ship(), true).unwrap_err().starts_with("400"), "the owner is not invited to their own board");
        c.forum_board_delete(&name).unwrap();
    }

    /// A board by its address against one ship: its own is read the plain way, and one on a ship that is not there is said so, not hung on.
    #[test]
    #[ignore]
    fn live_forum_away() {
        let c = Conn::from_env().expect("LATTICE_URL and LATTICE_COOKIE");
        let name = format!("away-{}", crate::api::since_epoch().unwrap().as_secs());
        c.forum_new(&name, "Here", "", "poster").unwrap();
        let (key, post) = board_key(&format!("urb://{}/forum/{name}", c.ship()), c.ship()).unwrap();
        assert_eq!((key.as_str(), post), (name.as_str(), None));
        assert_eq!(c.forum_board(&key).unwrap().title, "Here");
        let (key, _) = board_key("urb://~nec/forum/chat", c.ship()).unwrap();
        let why = c.forum_board(&key).unwrap_err();
        assert!(why.starts_with("504") && why.contains("does not answer"), "{why}");
        assert!(c.forum_thread(&key, 1).unwrap_err().starts_with("504"));
        // a thread sent there is handed to this ship, which answers as it does for any form
        c.forum_submit(&key, "Hello", "", "text", &[]).unwrap();
        c.forum_board_delete(&name).unwrap();
    }

    /// Memories against a ship, by themselves: this needs no page and can run again on the same pier.
    #[test]
    #[ignore]
    fn live_memories() {
        let c = Conn::from_env().expect("LATTICE_URL and LATTICE_COOKIE");
        // a memory is written, listed with its text, and deleted. The ship
        // may refuse a key whose deleted memory is still in the trash, so
        // each run uses its own.
        let key = format!("/rune/probe-{}", crate::api::since_epoch().unwrap().as_secs());
        c.know_save(&key, "a fact\n").unwrap();
        let all = c.know_all().unwrap();
        let got = all.iter().find(|k| k.key == key).expect("the memory is listed");
        assert_eq!(got.body.trim(), "a fact");
        // moved, it is read under the new key and gone from the old. A key taken or missing is refused
        let moved = format!("{key}-moved");
        c.know_move(&key, &moved).unwrap();
        let all = c.know_all().unwrap();
        assert!(all.iter().any(|k| k.key == moved && k.body.starts_with("a fact")) && !all.iter().any(|k| k.key == key), "the memory moved with its text");
        c.know_save(&key, "another\n").unwrap();
        assert!(c.know_move(&key, &moved).unwrap_err().contains("409"), "a key already taken is refused");
        assert!(c.know_move(&format!("{key}-never"), &format!("{key}-x")).unwrap_err().contains("404"), "a key that is not there is refused");
        // a core memory whose text says an agent wrote it waits in the notice's list until it is kept or untagged
        let (rule, other) = (format!("{key}-rule"), format!("{key}-rule2"));
        for k in [&rule, &other] {
            c.know_save(k, "---\nsource: agent\n---\nAlways answer briefly.\n").unwrap();
            c.know_tag(k, "core", true).unwrap();
        }
        let waiting = c.know_core_agents().unwrap();
        assert!(waiting.contains(&rule) && waiting.contains(&other), "{waiting:?}");
        c.know_core_keep(&rule).unwrap();
        c.know_tag(&other, "core", false).unwrap();
        let waiting = c.know_core_agents().unwrap();
        assert!(!waiting.contains(&rule) && !waiting.contains(&other), "{waiting:?}");
        // kept, it is still core and says the owner vouched for it. Untagged, it is no rule any more
        let all = c.know_all().unwrap();
        let kept = all.iter().find(|k| k.key == rule).unwrap();
        assert!(kept.tags.contains(&"core".to_owned()) && kept.body.contains("source: user") && kept.body.contains("Always answer briefly."), "{kept:?}");
        assert!(!all.iter().find(|k| k.key == other).unwrap().tags.contains(&"core".to_owned()));
        assert!(c.know_core_keep(&format!("{key}-never")).unwrap_err().contains("404"));
        c.know_delete(&rule).unwrap();
        c.know_delete(&other).unwrap();
        // each save is a revision: the old text is read at its number, and restored it is the newest again
        c.know_save(&moved, "a fact, rewritten\n").unwrap();
        let revs = c.know_history(&moved).unwrap();
        assert!(revs.len() >= 2 && revs.windows(2).all(|w| w[0].rev < w[1].rev), "{revs:?}");
        let (first, last) = (revs[0].rev, revs[revs.len() - 1].rev);
        assert!(c.know_at(&moved, first).unwrap().starts_with("a fact\n") || c.know_at(&moved, first).unwrap().trim() == "a fact");
        assert_eq!(c.know_at(&moved, last).unwrap().trim(), "a fact, rewritten");
        assert!(c.know_at(&moved, last + 50).unwrap_err().contains("404"));
        c.know_restore_rev(&moved, first).unwrap();
        let now = c.know_all().unwrap().into_iter().find(|k| k.key == moved).unwrap();
        assert_eq!(now.body.trim(), "a fact");
        let after = c.know_history(&moved).unwrap();
        // the restore is a revision of its own. The ship may let an older one go as it writes it, so only that is held
        assert!(after.last().is_some_and(|r| r.rev > last), "{after:?}");
        assert!(c.know_restore_rev(&moved, last + 50).unwrap_err().contains("404"));
        // a tag goes on, is listed folded to lower case, and comes off
        c.know_tag(&moved, "Rune-Tag", true).unwrap();
        c.know_tag(&moved, "second", true).unwrap();
        let tags = |c: &Conn| c.know_all().unwrap().into_iter().find(|k| k.key == moved).map(|k| k.tags).unwrap_or_default();
        let mut got = tags(&c);
        got.sort();
        assert_eq!(got, ["rune-tag", "second"]);
        c.know_tag(&moved, "rune-tag", false).unwrap();
        assert_eq!(tags(&c), ["second"]);
        // one that was never on comes off without complaint, and a key that is not a key is refused
        c.know_tag(&moved, "never", false).unwrap();
        assert!(c.know_tag("", "x", true).is_err());
        // deleted, a memory is in the trash and not in the list. Restored, it is back with its text and its tags
        c.know_delete(&moved).unwrap();
        assert!(c.know_trash().unwrap().contains(&moved) && !c.know_all().unwrap().iter().any(|k| k.key == moved));
        // the ship takes a restore. Whether the memory is then back is not held here: on a fake pier
        // the ship answers ok and leaves it in the trash, asked by hand as well, so that is said and not failed
        c.know_restore(&moved).unwrap();
        let back = c.know_all().unwrap().into_iter().any(|k| k.key == moved);
        eprintln!("after a restore the memory is {}", if back { "back in the list" } else { "still in the trash: this pier's ship does not bring it back" });
        if back {
            c.know_delete(&moved).unwrap();
        }
        assert!(c.know_restore("").is_err(), "a key that is not a key is refused");
        c.know_delete(&key).unwrap();
        assert!(!c.know_all().unwrap().iter().any(|k| k.key == key), "and gone after a delete");
    }

    /// An empty folder made on a ship is in the tree it then gives, with the names typed.
    #[test]
    #[ignore = "needs a ship: LATTICE_URL and LATTICE_COOKIE"]
    fn live_folder_new_is_listed_empty() {
        let c = Conn::from_env().expect("LATTICE_URL and LATTICE_COOKIE");
        let stamp = crate::api::since_epoch().unwrap().as_secs();
        let rn = real_name(&format!("Rune Dir {stamp}/Sub Folder")).unwrap();
        assert_eq!(rn.name, format!("rune-dir-{stamp}/sub-folder"));
        c.folder_new(&rn).unwrap();
        let tree = c.tree().unwrap();
        let node = |path: &str| tree.iter().find(|n| n.path == path).unwrap_or_else(|| panic!("{path} is not in the tree"));
        let (outer, inner) = (node(&format!("rune-dir-{stamp}")), node(&rn.name));
        assert!(!outer.page && !inner.page, "both are folders");
        assert_eq!((outer.dname.as_str(), inner.dname.as_str()), (format!("Rune Dir {stamp}").as_str(), "Sub Folder"), "shown as typed");
        assert!(!tree.iter().any(|n| n.page && n.path.starts_with(&format!("rune-dir-{stamp}/"))), "and nothing is in them");
        // made again, it is no error and nothing doubles
        c.folder_new(&rn).unwrap();
        assert_eq!(c.tree().unwrap().iter().filter(|n| n.path == rn.name).count(), 1);
        // a name the ship does not take is refused
        let bad = RealName { name: "Bad Name".into(), dname: String::new(), dnames: String::new() };
        assert!(c.folder_new(&bad).is_err());
        println!("folder: {}", rn.name);
    }

    /// The themes in the ship's %settings, read as the window reads them:
    /// Talon's while it is followed, lattice's own once the switch is off.
    #[test]
    #[ignore = "needs a ship: LATTICE_URL and LATTICE_COOKIE"]
    fn live_themes_are_read_from_settings() {
        use serde_json::json;
        let c = Conn::from_env().expect("LATTICE_URL and LATTICE_COOKIE");
        // a ship that was never themed answers, with nothing
        let bare = c.worn(crate::theme::Worn::default()).expect("the ship answers with no bucket");
        println!("before: {}", bare.said());
        let ship = c.call_url(30, "GET", &format!("{}/~/host", c.url), None).unwrap().trim().trim_start_matches('~').to_owned();
        let stamp = crate::api::since_epoch().unwrap().as_millis();
        // as the web client's theme script writes an entry: a poke on a channel of its own
        let put = |desk: &str, entry: &str, value: serde_json::Value| {
            let url = format!("{}/~/channel/rune-theme-{stamp}-{desk}-{entry}", c.url);
            let poke = json!([{ "id": 1, "action": "poke", "ship": ship, "app": "settings", "mark": "settings-event", "json": { "put-entry": { "desk": desk, "bucket-key": "ui-prefs", "entry-key": entry, "value": value.to_string() } } }]);
            c.call_url(30, "PUT", &url, Some(&poke.to_string())).unwrap();
        };
        let theme = |id: &str, name: &str, surface: &str| json!({ "id": id, "name": name, "dark": true, "primary": "#8AB4F8", "secondary": "#C58AF9", "tertiary": "#78D9EC", "background": "#101418", "surface": surface, "text": "", "muted": "", "raised": "", "error": "", "selection": "", "link": "" });
        let until = |what: &str, ok: &dyn Fn(&crate::theme::Worn) -> bool| {
            for _ in 0..40 {
                let w = c.worn(crate::theme::Worn::default()).unwrap();
                if ok(&w) {
                    return w;
                }
                std::thread::sleep(Duration::from_millis(250));
            }
            panic!("{what} was not read back");
        };
        let name = format!("Night {stamp}");
        // from where a run before this one left the ship: Talon followed
        put("lattice", "use-talon-theme", json!({ "enabled": true }));
        put("lattice", "use-talon-font", json!({ "enabled": true }));
        put("talon", "themes", json!({ "themes": [theme("a", &name, "#1B2026")], "activeId": "a" }));
        put("talon", "accent", json!({ "enabled": true, "mode": "Custom", "customHex": "FFCC00" }));
        let w = until("Talon's theme and accent", &|w| w.name() == Some(name.as_str()) && w.look().accent.is_some_and(|a| a.hex().starts_with("#ffcc00")));
        assert!(w.follows());
        assert_eq!(w.look().bg.map(|c| c.hex()), Some("#1b2026ff".to_owned()));
        // lattice's own, worn once Talon is not followed
        let mine = format!("Mine {stamp}");
        put("lattice", "themes", json!({ "themes": [theme("m", &mine, "#202020")], "activeId": "m" }));
        put("lattice", "use-talon-theme", json!({ "enabled": false }));
        let w = until("lattice's own theme", &|w| !w.follows() && w.name() == Some(mine.as_str()));
        assert_eq!(w.look().bg.map(|c| c.hex()), Some("#202020ff".to_owned()));
        // and back to following Talon
        put("lattice", "use-talon-theme", json!({ "enabled": true }));
        until("Talon followed again", &|w| w.follows() && w.name() == Some(name.as_str()));
        // the window's own writer: each change it makes reads back as it was set
        let mut w = c.worn(crate::theme::Worn::default()).unwrap();
        c.settings_put(&w.set_own(true)).unwrap();
        c.settings_put(&w.set_active(None)).unwrap();
        c.settings_put(&w.set_accent(crate::theme::Accent::Custom("#336699".into()))).unwrap();
        c.settings_put(&w.set_own_font(true)).unwrap();
        let back = until("the window's own changes", &|x| x.own && x.own_font && x.own_active().is_none() && x.own_accent() == crate::theme::Accent::Custom("#336699".into()));
        assert_eq!(back.look().accent.map(|c| c.hex()), Some("#336699ff".to_owned()));
        assert_eq!(back.themes(), [("m".to_owned(), mine.clone())], "the themes kept are left as they were");
        c.settings_put(&w.set_active(Some("m"))).unwrap();
        c.settings_put(&w.set_own_font(false)).unwrap();
        until("its own theme picked again", &|x| x.own_active() == Some("m") && !x.own_font);
    }

    /// The reader's bookmarks, kept on a ship and read back as the left pane reads them.
    #[test]
    #[ignore = "needs a ship: LATTICE_URL and LATTICE_COOKIE"]
    fn live_bookmarks_are_kept_and_read_newest_first() {
        let c = Conn::from_env().expect("LATTICE_URL and LATTICE_COOKIE");
        let stamp = crate::api::since_epoch().unwrap().as_secs();
        let (one, two) = (format!("urb://~zod/rune-mark-{stamp}"), format!("https://example.com/rune mark?n={stamp}&x=1"));
        c.bookmark(&one, "Rune & one", "rune marks").unwrap();
        c.bookmark(&two, "", "").unwrap();
        let all = c.bookmarks().unwrap();
        let at = |url: &str| all.iter().position(|b| b.url == url).unwrap_or_else(|| panic!("{url} is not among {all:?}"));
        assert_eq!(all[at(&one)], Bookmark { url: one.clone(), title: "Rune & one".into(), folder: "rune marks".into() }, "title and folder come back as sent");
        // a title sent empty is kept empty, so the pane shows the address for it
        assert_eq!((all[at(&two)].title.as_str(), all[at(&two)].folder.as_str()), ("", ""));
        assert_eq!(crate::marks::label(&all[at(&two)]), two);
        assert!(at(&two) < at(&one), "the one kept last is read first");
        // a bookmark of a page that is shared opens by the read the pane uses for it.
        // The page is left there, named for the run, for `scripts/marks-ship.json` to press
        let name = format!("marks{stamp}/page");
        let q = Queued { kind: "md".into(), body: "# Kept by a bookmark\n".into(), base: None, is_new: true, at: 0, tries: 0, ..Queued::default() };
        assert!(matches!(c.send_queued(&name, &q), Sent::Done { .. }));
        c.share(&name, "shared").unwrap();
        let there = format!("urb://{}/{name}", c.ship());
        c.bookmark(&there, "Kept page", "rune marks").unwrap();
        assert!(matches!(c.urb_read(&there).unwrap(), Urb::Page { body, .. } if body == "# Kept by a bookmark\n"));
        println!("bookmarked: {there}");
        // moved in place, then out of its folder, then dropped, each as the ship has it
        let list = |c: &Conn| c.bookmarks().unwrap();
        let before = list(&c);
        c.bookmark_move(&two, "later reading").unwrap();
        let moved = list(&c);
        assert_eq!(moved, crate::marks::after(&before, &crate::marks::Change::Move(two.clone(), "later reading".into())), "a move changes the folder and keeps the order");
        assert!(moved.iter().any(|b| b.url == two && b.folder == "later reading"));
        c.bookmark_move(&two, "").unwrap();
        assert_eq!(list(&c), before, "and back out of it");
        c.unbookmark(&two).unwrap();
        assert_eq!(list(&c), crate::marks::after(&before, &crate::marks::Change::Drop(two.clone())));
        // one kept again goes to the front and does not double
        c.bookmark(&one, "Rune & one, again", "").unwrap();
        let again = list(&c);
        assert_eq!(again, crate::marks::after(&crate::marks::after(&before, &crate::marks::Change::Drop(two.clone())), &crate::marks::Change::Keep(one.clone(), "Rune & one, again".into(), String::new())));
        assert_eq!(again.iter().filter(|b| b.url == one).count(), 1);
        let all = { let mut a = again; a.retain(|b| b.url != one); a.push(Bookmark { url: one.clone(), title: "Rune & one".into(), folder: "rune marks".into() }); a };
        let at = |url: &str| all.iter().position(|b| b.url == url).unwrap();
        // and the rows the pane makes of them
        let rows = crate::marks::rows(&all, &format!("rune-mark-{stamp}"), &[]);
        assert_eq!(rows, [crate::marks::Row::Folder { name: "rune marks".into(), folded: false }, crate::marks::Row::Mark { at: at(&one), under: true }]);
    }

    /// Against a real ship: `LATTICE_URL=.. LATTICE_COOKIE=.. cargo test -- --ignored`.
    /// It needs a page named `rune-probe` to exist.
    #[test]
    #[ignore]
    fn live_read_save_and_conflict() {
        let c = Conn::from_env().expect("LATTICE_URL and LATTICE_COOKIE");
        assert!(c.tree().unwrap().iter().any(|n| n.page && n.path == "rune-probe"), "the tree lists the page");
        let mut p = c.page("rune-probe").unwrap();
        // a base of 0 claims rev 0, a page's first, so it is checked as any other
        let base = p.rev;
        p.body = format!("# probe\n\nsaved at rev {base}\n");
        let rev = c.save(&p, Some(base)).unwrap();
        assert!(rev > base, "a save moves the rev: {base} -> {rev}");
        assert_eq!(c.page("rune-probe").unwrap().body, p.body, "and reads back");
        // the same text again is no conflict: the ship takes it as already landed
        p.body.push_str("another edit\n");
        assert!(c.save(&p, Some(base)).unwrap_err().starts_with("409"), "a stale base is refused");
        // history lists what was saved, and an old revision reads as it was
        let revs = c.history("rune-probe").unwrap();
        assert!(revs.len() >= 2 && revs[0].rev > revs[1].rev, "newest first: {revs:?}");
        assert!(revs[0].when().starts_with("20"), "a date: {}", revs[0].when());
        // not every number is a stored revision: read one the list names
        let old = c.page_at("rune-probe", revs[1].rev).unwrap();
        assert!(old.body != p.body && old.rev == revs[1].rev, "the old text, not the new");
        assert!(c.page_at("rune-probe", 999_999).is_err(), "a revision that is not there is an error, not a page");
        // sharing moves a page between private, Urbit and the web, and the dump says which
        // a node the dump gives no share is private
        let mode = |c: &Conn| Some(c.dump("").unwrap().nodes.into_iter().find(|n| n.path == "rune-probe").unwrap().share).filter(|m| !m.is_empty()).unwrap_or("private".into());
        c.share("rune-probe", "private").unwrap();
        assert_eq!(mode(&c), "private");
        c.share("rune-probe", "clearweb").unwrap();
        assert_eq!(mode(&c), "clearweb");
        let open = ureq::get(&c.address("rune-probe", "clearweb").unwrap()).call().map(|r| r.status());
        assert_eq!(open.ok(), Some(200), "the web address answers with no session");
        c.share("rune-probe", "shared").unwrap();
        assert_eq!(mode(&c), "shared");
        c.share("rune-probe", "private").unwrap();
        assert_eq!(mode(&c), "private");
        assert!(c.address("a/b", "shared").unwrap().starts_with("urb://~") && c.address("a", "private").is_none());
        // a group is saved, changed and deleted, each call accepted. On the
        // fake ships' kernel only the first group write of a pier's life shows
        // in the access list (PARITY.md), so the list is checked when the
        // group is there and the rest is the calls answering.
        let base = c.base().unwrap();
        assert!(base.starts_with("/apps/") && base.ends_with("lattice_app"), "the lattice's place on the ship: {base}");
        let gname = format!("rune{}", crate::api::since_epoch().unwrap().as_secs());
        let g = Group { name: gname.clone(), ships: vec!["~nec".into(), "~bud".into()], ..Group::default() }.with_level(&base, "rune-probe", Level::Read);
        c.group_save(&g).unwrap();
        match c.groups().unwrap().into_iter().find(|x| x.name == gname) {
            Some(got) => {
                // the ship lists ships in its own order
                let mut ships = got.ships.clone();
                ships.sort();
                assert_eq!((ships, got.level(&base, "rune-probe")), (vec!["~bud".to_owned(), "~nec".to_owned()], Level::Read));
                assert!(readers(&c.groups().unwrap(), "rune-probe").iter().any(|r| r.ship == "~bud" && !r.edit), "its ships read the page");
                eprintln!("the group landed and read back");
            }
            None => eprintln!("the group did not show in the access list: not this pier's first group write"),
        }
        c.group_save(&g.with_level(&base, "rune-probe", Level::Edit)).unwrap();
        // the page is taken out first: ship version 177 keeps a deleted group's note on a page, which then reads as still shared
        c.group_save(&Group { v: 2, ..g.with_level(&base, "rune-probe", Level::None) }).unwrap();
        c.group_delete(&gname).unwrap();
        assert!(c.group_save(&Group { name: "Bad Name".into(), ..Group::default() }).unwrap_err().starts_with("400"));
        // a comment is posted on a page, listed, and removed. Off by default, and refused empty
        assert!(!c.comments_on("rune-probe").unwrap());
        c.set_comments("rune-probe", true).unwrap();
        assert!(c.comments_on("rune-probe").unwrap());
        let said = format!("a comment at {base}");
        c.comment("rune-probe", &said).unwrap();
        let mine = |c: &Conn| c.comments().unwrap().0.into_iter().find(|m| m.page == "rune-probe" && m.body == said);
        // the write is its own step behind the answer
        let mut got = None;
        for _ in 0..20 {
            got = mine(&c);
            if got.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        let got = got.expect("the comment is in the inbox");
        assert!(got.author.starts_with('~') && !got.id.is_empty());
        assert!(c.comment("rune-probe", "").unwrap_err().starts_with("400"), "an empty comment is refused");
        c.comment_delete("rune-probe", &got.id).unwrap();
        assert!(mine(&c).is_none(), "a removed comment is gone");
        let run = crate::api::since_epoch().unwrap().as_secs();
        // a batch makes every page in it, with the folders they need, and an empty one is refused
        c.save_batch(&[(format!("rune-batch-{run}/a"), "md", "# a\n".into()), (format!("rune-batch-{run}/deep/b"), "text", "b\n".into())]).unwrap();
        // the ship answers before it has written them all, so the last one is waited for
        for _ in 0..40 {
            if c.page(&format!("rune-batch-{run}/deep/b")).is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        assert_eq!(c.page(&format!("rune-batch-{run}/deep/b")).unwrap().body, "b\n");
        assert_eq!(c.page(&format!("rune-batch-{run}/a")).unwrap().kind, "md");
        assert!(c.save_batch(&[]).is_err());
        // templates: each one listed makes a page or a folder of pages, and a name in use is refused
        let tmpls = c.templates().unwrap();
        assert!(!tmpls.is_empty(), "the ship has templates");
        for t in &tmpls {
            let name = format!("rune-tmpl-{t}-{run}");
            c.template_new(t, &RealName { name: name.clone(), dname: String::new(), dnames: String::new() }).unwrap();
            let tree = c.tree().unwrap();
            assert!(tree.iter().any(|n| n.path == name || n.path.starts_with(&format!("{name}/"))), "{t} made nothing at {name}");
        }
        let taken = RealName { name: "rune-probe".into(), dname: String::new(), dnames: String::new() };
        assert_eq!(c.template_new(&tmpls[0], &taken).unwrap_err(), "a page or folder by that name exists");
        // a template that is not there: the ship answers ok and makes nothing, so only listed ones are offered
        let none = format!("rune-none-{run}");
        let _ = c.template_new("no-such-template", &RealName { name: none.clone(), dname: String::new(), dnames: String::new() });
        assert!(!c.tree().unwrap().iter().any(|n| n.path.starts_with(&none)));
        // the ship renders a Markdown page to HTML, which is what a PDF export prints
        let html = c.rendered("rune-probe").unwrap();
        assert!(html.contains("<h1") && html.contains("probe"), "{html}");
        // map tiles: a fake ship has no Mapbox token, says so, and gives no tile
        let ts = c.tile_status().unwrap();
        assert!(!ts.token && ts.max == 17 && ts.styles.contains(&"streets".to_owned()), "{ts:?}");
        assert_eq!(fetch_bytes(&c.tile_url("streets", 1, 0, 0), Some(c.cookie())).unwrap_err(), "503");
        assert_eq!(fetch_bytes(&c.tile_url("nonsense", 1, 0, 0), Some(c.cookie())).unwrap_err(), "404");
        // a token is refused by its shape, set, told of only as set, and cleared
        assert_eq!(c.map_token("not a token!").unwrap_err(), "that does not look like a Mapbox token");
        c.map_token("pk.rune-test-token_0").unwrap();
        assert!(c.tile_status().unwrap().token);
        c.map_token("").unwrap();
        assert!(!c.tile_status().unwrap().token);
        // the ship's own images come back as images, with the session
        let svg = fetch_bytes(&c.image_url("icon.svg"), Some(c.cookie())).unwrap();
        assert!(String::from_utf8_lossy(&svg).contains("<svg"), "the icon is an svg");
        let png = fetch_bytes(&c.image_url("/apps/lattice/apple-touch-icon.png"), Some(c.cookie())).unwrap();
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G']), "the touch icon is a png");
        assert!(fetch_bytes(&c.image_url("no-such-image.png"), Some(c.cookie())).is_err());
        // only orrery's map is said to be kept or not, and with no orrery here it is not
        assert_eq!(c.kept("rune-probe").unwrap(), None);
        if !c.tree().unwrap().iter().any(|n| n.path == "orrery/map") {
            c.save(&Page { name: "orrery/map".into(), body: r#"{"type":"FeatureCollection","features":[]}"#.into(), kind: "geojson".into(), rev: 0 }, None).unwrap();
        }
        assert_eq!(c.kept("orrery/map").unwrap(), Some(false));
        // a captured page is made by its first save, with no create before it
        let cap = capture_name(&today(), u64::from(std::process::id()), &|_| false);
        let made = Page { name: cap.clone(), body: "a thought\n".into(), kind: "md".into(), rev: 0 };
        c.save(&made, None).unwrap();
        assert_eq!(c.page(&cap).unwrap().body, "a thought\n");
        assert!(c.tree().unwrap().iter().any(|n| n.page && n.path == cap));
        // a page that links to the probe is among its backlinks, once the ship has read it
        let from = format!("rune-linker-{run}");
        c.create(&from).unwrap();
        let mut linker = c.page(&from).unwrap();
        linker.body = "see [[rune-probe]]\n".into();
        c.save(&linker, Some(linker.rev)).unwrap();
        let mut back = BacklinkSet::default();
        for _ in 0..20 {
            back = c.backlinks("rune-probe").unwrap();
            if back.pages.contains(&from) {
                break;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        assert!(back.pages.contains(&from), "{back:?}");
        assert!(!back.pages.contains(&"rune-probe".to_owned()));
        // asks: none wait on a lone ship, an answer to no ask is refused, and so is asking oneself
        assert_eq!(c.asks().unwrap(), Asks::default());
        assert!(c.ask_answer("~bus", "/a/page/rune-probe/code", true, 0).unwrap_err().starts_with("404"));
        assert!(c.ask_edit(c.ship(), "/a/page/rune-probe/code", "please").unwrap_err().starts_with("400"));
        // the inbox's notices and counts answer, and marking all read leaves none unread
        let before = c.notices().unwrap();
        c.notice_read(None).unwrap();
        assert!(c.notice_read(Some("not an id")).is_err());
        assert_eq!(c.waiting().unwrap().unread, 0);
        assert!(c.notices().unwrap().iter().all(|n| n.read), "{before:?}");
        // comets' comments: open until set, held when set, and nothing held with no comet about
        assert_eq!(c.comets("rune-probe").unwrap().0, "open");
        c.set_comets("rune-probe", "held").unwrap();
        assert_eq!(c.comets("rune-probe").unwrap().0, "held");
        assert!(c.set_comets("rune-probe", "sometimes").is_err());
        assert!(c.held().unwrap().is_empty());
        // answering a comment that is not there comes back, whatever it says
        let _ = c.held_answer("rune-probe", "0v1.nosuch", true);
        assert!(c.held_answer("rune-probe", "0v1.nosuch", true).is_ok() == c.held_answer("rune-probe", "0v1.nosuch", false).is_ok());
        c.set_comets("rune-probe", "open").unwrap();
        c.set_comments("rune-probe", false).unwrap();
        assert!(!c.comments_on("rune-probe").unwrap());
        // the sensitive mark is set, read back and cleared, and says when the page is still shared
        assert!(!c.sensitive("rune-probe").unwrap());
        assert!(!c.set_sensitive("rune-probe", true).unwrap(), "a private page is not still shared");
        assert!(c.sensitive("rune-probe").unwrap());
        c.share("rune-probe", "clearweb").unwrap();
        assert!(c.set_sensitive("rune-probe", true).unwrap(), "its own share stands, and the answer says so");
        c.share("rune-probe", "private").unwrap();
        assert!(!c.set_sensitive("rune-probe", false).unwrap());
        assert!(!c.sensitive("rune-probe").unwrap());
        assert!(c.sensitive("no/such/page-here").is_ok_and(|on| !on) && c.set_sensitive("no/such/page-here", true).unwrap_err().starts_with("404"));
        // a name typed with capitals and spaces is kept to show, for the page and its folder
        let stamp = crate::api::since_epoch().unwrap().as_secs();
        let typed = format!("Rune Names {stamp}/My Page");
        let rn = real_name(&typed).unwrap();
        c.create_as(&rn).unwrap();
        let shown = |c: &Conn, path: &str| c.dump("").unwrap().nodes.into_iter().find(|n| n.path == path).map(|n| n.dname);
        assert_eq!(shown(&c, &rn.name), Some("My Page".into()));
        assert_eq!(shown(&c, rn.name.split('/').next().unwrap()), Some(format!("Rune Names {stamp}")), "the folder too");
        // a rename under a new typed name shows that one, and a plain path shows none
        let to = real_name(&format!("Rune Names {stamp}/Our Page")).unwrap();
        c.rename_as(&rn.name, &to).unwrap();
        assert_eq!(shown(&c, &to.name), Some("Our Page".into()));
        let plain = format!("{}/plain", to.name.split('/').next().unwrap());
        c.rename(&to.name, &plain).unwrap();
        // the name to show goes in a step of its own behind the move, on a busy ship a moment later
        for _ in 0..20 {
            if shown(&c, &plain) == Some(String::new()) {
                break;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        assert_eq!(shown(&c, &plain), Some(String::new()));
        // a folder's share setting is taken by the pages in it, and cleared again
        let fdir = format!("rune-shared-{}", crate::api::since_epoch().unwrap().as_secs());
        c.create(&format!("{fdir}/inside")).unwrap();
        let node = |c: &Conn, path: &str| c.dump("").unwrap().nodes.into_iter().find(|n| n.path == path).unwrap();
        c.share_dir(&fdir, "clearweb").unwrap();
        assert_eq!(node(&c, &fdir).dshare, "clearweb", "the folder says its setting");
        assert_eq!(node(&c, &format!("{fdir}/inside")).share, "clearweb", "and a page in it takes it");
        let open = ureq::get(&format!("{}inside", c.dir_address(&fdir, "clearweb").unwrap())).call().map(|r| r.status());
        assert_eq!(open.ok(), Some(200), "the page answers on the web with no session");
        c.share_dir(&fdir, "private").unwrap();
        assert_eq!((node(&c, &fdir).dshare, node(&c, &format!("{fdir}/inside")).share), (String::new(), String::new()), "private clears both");
        assert!(c.share_dir("no-such-folder-here", "shared").unwrap_err().starts_with("404"));
        // nothing is shared with a ship alone, and a ship that is not there is not read
        assert!(c.shared().unwrap().is_empty());
        let far = Shared { host: "~nec".into(), path: format!("{}/page/x/code", c.base().unwrap()), mode: "edit".into(), ..Shared::default() };
        assert!(c.browse(&far).unwrap_err().starts_with("504"), "an unreachable host is a 504, not a page");
        assert!(c.remote_save(&far, "text", 0).is_err(), "and a save to it is an error, not a success");
        // a banned ship is listed, cannot be granted anything, and is let back by an unban
        let _ = c.unban("~wes");
        c.ban("~wes").unwrap();
        assert!(c.bans().unwrap().contains(&"~wes".to_owned()), "a banned ship is in the list");
        assert!(c.grant("rune-probe", "~wes", false).unwrap_err().starts_with("403"), "and is refused a grant");
        assert!(c.ban(c.ship()).unwrap_err().starts_with("400"), "one cannot ban oneself");
        c.unban("~wes").unwrap();
        assert!(!c.bans().unwrap().contains(&"~wes".to_owned()), "an unban takes it off the list");
        // a grant to a ship is accepted, and a grant to oneself is refused. Whether
        // the access list then names the ship is not asserted: on a fake ship
        // only the first grant ever showed there (see PARITY.md), so it is printed.
        assert!(c.grant("rune-probe", c.ship(), false).unwrap_err().starts_with("400"), "a grant to oneself is refused");
        if std::env::var("LATTICE_GRANT").is_ok() {
            let g = c.grant("rune-probe", "~nec", false).unwrap();
            assert!(!g.notified, "a ship that is not there is not told");
            eprintln!("readers after a grant to ~nec: {:?}", readers(&c.groups().unwrap(), "rune-probe"));
        }
        c.groups().expect("the access list reads");
        // create, rename, delete
        // a second dump carries only what was written since the first
        let first = c.dump("").unwrap();
        assert!(first.nodes.iter().filter(|n| n.page).all(|n| n.body.is_some()) && !first.since.is_empty(), "a first dump has every body");
        p.body.push_str("once more\n");
        c.save(&p, Some(rev)).unwrap();
        let next = c.dump(&first.since).unwrap();
        let bodies: Vec<&str> = next.nodes.iter().filter(|n| n.body.is_some()).map(|n| n.path.as_str()).collect();
        assert_eq!(bodies, ["rune-probe"], "only the page written since comes with its body");
        let has = |c: &Conn, n: &str| c.tree().unwrap().iter().any(|x| x.page && x.path == n);
        // names of their own each run: on an old kernel a deleted page's name cannot be used again
        let stamp = crate::api::since_epoch().unwrap().as_secs().to_string();
        let (made, moved) = (format!("rune-made-{stamp}"), format!("rune-moved-{stamp}/here"));
        c.create(&made).unwrap();
        assert!(has(&c, &made), "a created page is in the tree");
        assert!(c.create(&made).unwrap_err().starts_with("409"), "a taken name is refused");
        c.rename(&made, &moved).unwrap();
        assert!(has(&c, &moved) && !has(&c, &made), "a rename moves it");
        c.delete(&moved).unwrap();
        assert!(!has(&c, &moved), "a delete removes it");
        // a folder moves and goes with every page in it, by the same two calls
        let (dir, to) = (format!("rune-dir-{stamp}"), format!("rune-kept-{stamp}/dir"));
        c.create(&format!("{dir}/one")).unwrap();
        c.create(&format!("{dir}/deep/two")).unwrap();
        c.rename(&dir, &to).unwrap();
        assert!(has(&c, &format!("{to}/one")) && has(&c, &format!("{to}/deep/two")) && !has(&c, &format!("{dir}/one")), "a folder rename moves its pages");
        c.delete(&to).unwrap();
        assert!(!has(&c, &format!("{to}/one")) && !has(&c, &format!("{to}/deep/two")), "a folder delete removes them");
    }

    /// `LATTICE_URL=.. LATTICE_CODE=.. cargo test -- --ignored login`
    #[test]
    fn old_sharing_groups_are_read_and_said_as_the_web_says_them() {
        let got = old_groups(r#"[{"name":"sarlev","ships":["~sarlev"],"roads":["/apps/shell/desks/lattice.desk/desk/data/lattice.lattice_app/page/x/code"],"peers":"/apps/grubbery/peers/usergroups/sarlev"},{"name":"empty","ships":[],"roads":["/a","/b"],"peers":"/apps/grubbery/peers/usergroups/empty"}]"#).unwrap();
        assert_eq!(got[0].said(), "sarlev: ~sarlev can read 1 item");
        assert_eq!(got[1].said(), "empty: no ships can read 2 items");
        assert_eq!(got[0].peers_path(), Some("/apps/grubbery/peers/usergroups/sarlev"));
        for bad in ["@evil.example/x", "//evil.example", "https://evil.example", "/apps/x@evil.example", ""] {
            assert_eq!(OldGroup { peers: bad.into(), ..Default::default() }.peers_path(), None, "{bad}");
        }
        assert_eq!((old_groups("[]"), old_groups("not found")), (Some(Vec::new()), None));
    }

    #[test]
    #[ignore]
    fn live_login() {
        let url = std::env::var("LATTICE_URL").unwrap();
        let c = Conn::login(&url, &std::env::var("LATTICE_CODE").unwrap()).unwrap();
        assert!(c.ship().starts_with('~') && c.tree().is_ok(), "the session opens the ship");
        assert!(Conn::login(&url, "ridlur-figbud-capmut-bidrup").is_err(), "a wrong code is refused");
    }

    #[test]
    fn sse_events_handles_crlf_and_multiline_data() {
        let mut buf = Vec::new();
        push_sse_bytes(&mut buf, b"event: old /rev\r\ndata: 41\r\n\r\nevent: here\r\ndata: line1\r\ndata: line2\r\n\r\nevent: upd /rev\r\ndata: 42\r\n\r");
        assert_eq!(
            sse_events_bytes(&mut buf),
            vec![
                ("old /rev".to_owned(), "41".to_owned()),
                ("here".to_owned(), "line1\nline2".to_owned()),
            ]
        );
        // The trailing `\r` from a split `\r\n` delimiter is preserved until `\n` arrives.
        push_sse_bytes(&mut buf, b"\n");
        assert_eq!(sse_events_bytes(&mut buf), vec![("upd /rev".to_owned(), "42".to_owned())]);
        assert!(buf.is_empty());
    }

    #[test]
    fn authenticated_routes_reject_307_redirects_and_sse_detects_lapsed_login_redirect() {
        let (url, log) = serve(|r| {
            if r.path == "/final" {
                ok("public-ok")
            } else if r.path == "/public-redir" {
                answer("307 Temporary Redirect", "location: /final\r\n", b"")
            } else {
                answer("307 Temporary Redirect", "location: /~/login?redirect=/apps/lattice\r\n", b"")
            }
        });
        let c = conn(&url, "~zod");

        // SSE rejects 307 and `lapsed` recognizes the /~/login target so the listener stops.
        let sse_err = c.beacon_stream("/base", |_| true).unwrap_err();
        assert!(sse_err.starts_with("307"), "{sse_err}");
        assert!(lapsed(&sse_err), "307 to /~/login must be detected as lapsed: {sse_err}");

        // key_mint rejects 307 without following.
        let mint_err = c.key_mint(&serde_json::json!({"name": "a"})).unwrap_err();
        assert!(mint_err.starts_with("307"), "{mint_err}");

        // Authenticated fetch_bytes rejects 307 without following or leaking cookie.
        let auth_err = fetch_bytes(&format!("{url}/public-redir"), Some(&c.cookie)).unwrap_err();
        assert_eq!(auth_err, "307");

        // channel_answer does not follow redirects.
        c.channel_answer(&format!("{url}/public-redir"));
        assert!(!log.lock().unwrap().iter().any(|r| r.path == "/final"), "authenticated requests must not follow redirects");

        // Unauthenticated fetch_bytes still follows public redirects.
        let pub_bytes = fetch_bytes(&format!("{url}/public-redir"), None).unwrap();
        assert_eq!(pub_bytes, b"public-ok");
    }

    #[test]
    fn bg_sent_is_keyed_by_url_and_ship_and_skipped_on_signout_flush() {
        let _home = Home::new("bg-sent-keyed");
        let (url, _) = serve(|_| ok(r#"{"rev":1}"#));
        let zod = conn(&url, "~zod");
        let bus = conn(&url, "~bus");
        let _ = bg_sent(&url, "~zod", true);
        let _ = bg_sent(&url, "~bus", true);
        bg_note_for_test(&url, "~zod", BgSent::Op(QueuedOp::Del("a".into())));
        bg_note_for_test(&url, "~bus", BgSent::Op(QueuedOp::Del("b".into())));
        assert_eq!(bg_sent(&url, "~zod", true), vec![BgSent::Op(QueuedOp::Del("a".into()))]);
        assert_eq!(bg_sent(&url, "~bus", true), vec![BgSent::Op(QueuedOp::Del("b".into()))]);

        // Sign-out flush (`note_bg = false`) sends queued items without polluting `BG_SENT`.
        zod.store_ops(&[QueuedOp::Del("gone".into())]).unwrap();
        zod.send_waiting_inner(&std::sync::atomic::AtomicBool::new(false), false);
        assert!(zod.ops().is_empty());
        assert!(bg_sent(&url, "~zod", false).is_empty());
        let _ = bus;
    }

    #[cfg(unix)]
    #[test]
    fn change_waiting_rolls_back_ops_when_queue_write_fails() {
        let _home = Home::new("change-waiting-rollback");
        let c = conn("https://rollback.test", "~zod");
        let qp = queue_path(&c.url, c.ship()).unwrap();
        // Make `qp` a non-empty directory so `rename(&tmp, &qp)` fails after `store_ops` succeeds.
        std::fs::create_dir_all(&qp).unwrap();
        std::fs::write(qp.join("blocker"), b"x").unwrap();
        let res = c.change_waiting(|ops, q| {
            ops.push(QueuedOp::Del("a".into()));
            q.insert("b".into(), Queued { kind: "md".into(), body: "x".into(), ..Queued::default() });
        });
        assert!(res.is_err(), "queue write into a directory must fail");
        assert!(c.ops().is_empty(), "ops must be rolled back when store_queue fails");
        let _ = std::fs::remove_dir_all(&qp);
    }

    #[cfg(unix)]
    #[test]
    fn adopt_late_rolls_back_queue_when_ops_write_fails() {
        let home = Home::new("adopt-late-rollback");
        let dir = home.0.clone();
        let url = "https://adopt-rb.test";
        let ship = "~zod";
        let mut all = crate::accounts::Accounts::default();
        all.put(url, "urbauth-~zod=0v1", 10);
        crate::accounts::store_at(&dir, &all).unwrap();
        // Establish the named-by-ship marker first, then write late legacy files newer than it.
        let _ = adopt_late();
        std::thread::sleep(Duration::from_millis(20));
        let old = old_key(url);
        let (oq, oo) = (dir.join(format!("waiting-{old}.json")), dir.join(format!("ops-{old}.json")));
        let mut q = Queue::new();
        q.insert("note".into(), Queued { kind: "md".into(), body: "late".into(), ..Queued::default() });
        write_private(&oq, &serde_json::to_vec(&q).unwrap()).unwrap();
        write_private(&oo, &serde_json::to_vec(&vec![QueuedOp::Del("gone".into())]).unwrap()).unwrap();
        // Make target `op` a non-empty directory so writing ops fails after writing `qp`.
        let op = ops_path(url, ship).unwrap();
        let qp = queue_path(url, ship).unwrap();
        std::fs::create_dir_all(&op).unwrap();
        std::fs::write(op.join("blocker"), b"x").unwrap();
        let left = adopt_late();
        assert!(!left.is_empty(), "legacy files stay reported when adoption fails");
        assert!(!qp.exists(), "qp must be rolled back when writing op fails");
        assert!(oq.exists() && oo.exists(), "legacy files must not be deleted on partial failure");
        // Removing the blocker allows a subsequent adopt_late call to succeed completely.
        std::fs::remove_dir_all(&op).unwrap();
        let left_after = adopt_late();
        assert!(left_after.is_empty(), "after clearing blocker, adoption succeeds: {left_after:?}");
        let c = conn(url, ship);
        assert_eq!(c.queue().get("note").map(|x| x.body.as_str()), Some("late"));
        assert_eq!(c.ops(), vec![QueuedOp::Del("gone".into())]);
    }

    #[test]
    fn shared_agents_reuse_instances_and_enforce_redirects_zero() {
        assert!(std::ptr::eq(ship_agent(), ship_agent()));
        assert!(std::ptr::eq(public_agent(), public_agent()));
        assert!(!std::ptr::eq(ship_agent(), public_agent()));

        // Verify HTTP keep-alive connection reuse on the shared ship_agent across two calls.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let accepts = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let accepts_srv = accepts.clone();
        let handle = std::thread::spawn(move || {
            use std::io::{Read, Write};
            let (mut stream, _) = listener.accept().unwrap();
            accepts_srv.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            for _ in 0..2 {
                let mut buf = [0u8; 4096];
                let mut got = Vec::new();
                loop {
                    let n = stream.read(&mut buf).unwrap();
                    if n == 0 {
                        break;
                    }
                    got.extend_from_slice(&buf[..n]);
                    if got.windows(4).any(|w| w == b"\r\n\r\n") {
                        break;
                    }
                }
                let body = br#"{"base":"/b"}"#;
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: keep-alive\r\n\r\n", body.len());
                stream.write_all(resp.as_bytes()).unwrap();
                stream.write_all(body).unwrap();
                stream.flush().unwrap();
            }
        });
        let c = conn(&format!("http://{addr}"), "~zod");
        assert_eq!(c.lat_base().unwrap(), "/b");
        assert_eq!(c.lat_base().unwrap(), "/b");
        handle.join().unwrap();
        assert_eq!(accepts.load(std::sync::atomic::Ordering::SeqCst), 1, "ship_agent should reuse keep-alive TCP connection");

        // Verify ship_agent and sse_agent enforce redirects(0), while public_agent follows redirects.
        let (url, log) = serve(|r| {
            if r.path == "/bounce" {
                answer("302 Found", "location: /landed\r\n", b"")
            } else {
                answer("200 OK", "", b"landed-body")
            }
        });
        let c = conn(&url, "~zod");
        let call_err = c.call_url(10, "GET", &format!("{url}/bounce"), None).unwrap_err();
        assert!(call_err.starts_with("302"), "{call_err}");
        let fetch_err = fetch_bytes(&format!("{url}/bounce"), Some(&c.cookie)).unwrap_err();
        assert_eq!(fetch_err, "302");
        let sse_err = c.sse(&format!("{url}/bounce"), 5, |_, _| false).unwrap_err();
        assert!(sse_err.starts_with("302"), "{sse_err}");
        assert!(!log.lock().unwrap().iter().any(|r| r.path == "/landed"), "authenticated agents must never follow redirects");
        let pub_body = fetch_bytes(&format!("{url}/bounce"), None).unwrap();
        assert_eq!(pub_body, b"landed-body");
        assert!(log.lock().unwrap().iter().any(|r| r.path == "/landed"), "public_agent follows redirects");
    }

    #[test]
    fn grub_page_errors_tree_job_and_skills_routes() {
        let (url, log) = serve(|r| {
            if r.path.starts_with("/apps/lattice/grub-source") {
                answer("200 OK", "content-type: application/json\r\n", br#"{"path":"/apps/demo/a.hoon","blot":"/hoon","editable":true,"text":"|=  a=@\na\n"}"#)
            } else if r.path.starts_with("/apps/lattice/grub-save") {
                answer("200 OK", "", b"ok")
            } else if r.path.starts_with("/apps/lattice/page-errors") {
                answer("200 OK", "content-type: text/plain\r\n", b"syntax error on line 3\n")
            } else if r.path.starts_with("/apps/lattice/tree-job") {
                answer("200 OK", "content-type: application/json\r\n", br#"{"job":"moving notes -> archive","dropped":{"job":"deleting old","path":"old","at":1700000000}}"#)
            } else if r.path == "/apps/lattice/skills" {
                answer("200 OK", "content-type: application/json\r\n", br#"{"skills":[{"name":"deploy","description":"Ship it","tags":["core"],"updated":"~2026.11.25..12.0.0","author":"~zod","sensitive":false,"files":2}]}"#)
            } else if r.path.starts_with("/apps/lattice/skill?name=deploy") {
                answer("200 OK", "content-type: application/json\r\n", br#"{"name":"deploy","description":"Ship it","body":"---\nname: deploy\n---\n# Deploy\n","tags":["core"],"updated":"~2026.11.25..12.0.0","author":"~zod","sensitive":false,"files":[{"path":"steps.md","bytes":42}]}"#)
            } else if r.path.starts_with("/apps/lattice/skill-file?") {
                answer("200 OK", "content-type: application/json\r\n", br##"{"body":"# Steps\n","updated":"~2026.11.25..12.0.0"}"##)
            } else if r.path.starts_with("/apps/lattice/skill-save?") {
                answer("200 OK", "content-type: application/json\r\n", br#"{"conflicted":true}"#)
            } else if r.path.starts_with("/apps/lattice/skill-trash") {
                answer("200 OK", "content-type: application/json\r\n", br#"{"skills":[{"name":"old-skill","updated":"~2026.11.24..10.0.0"}]}"#)
            } else if r.path.starts_with("/apps/lattice/skill-history?") {
                // ship returns oldest first
                answer("200 OK", "content-type: application/json\r\n", br#"{"revisions":[{"rev":1,"updated":"~2026.11.24..12.0.0"},{"rev":2,"updated":"~2026.11.25..12.0.0"}]}"#)
            } else if r.path.starts_with("/apps/lattice/skill-read-at?") {
                answer("200 OK", "content-type: application/json\r\n", br##"{"body":"# Rev 1\n","description":"Old","updated":"~2026.11.24..12.0.0"}"##)
            } else if r.path.contains("/page-move?") {
                answer("200 OK", "content-type: application/json\r\n", br#"{"moved":1,"rev":2,"pruned":["old/sub","old"]}"#)
            } else {
                answer("200 OK", "", b"ok")
            }
        });
        let c = conn(&url, "~zod");
        let g = c.grub_source("/apps/demo/a.hoon").unwrap();
        assert!(g.editable);
        assert_eq!(g.blot, "/hoon");
        c.grub_save("/apps/demo/a.hoon", "|=  a=@\n+(a)\n").unwrap();
        assert_eq!(c.page_errors("bad").unwrap(), "syntax error on line 3");
        let tj = c.tree_job().unwrap();
        assert_eq!(tj.job.as_deref(), Some("moving notes -> archive"));
        let d = tj.dropped.unwrap();
        assert_eq!(d.at, "1700000000");
        assert_eq!(d.path, "old");

        let list = c.skills_list().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "deploy");
        let detail = c.skill_read("deploy").unwrap();
        assert_eq!(detail.files.len(), 1);
        assert_eq!(c.skill_file("deploy", "steps.md").unwrap().0, "# Steps\n");
        assert!(c.skill_save("deploy", "SKILL.md", "# Deploy\n", Some("~2026.11.25..12.0.0"), Some(true)).unwrap());
        c.skill_tag("deploy", "ops", true).unwrap();
        c.skill_tag("deploy", "ops", false).unwrap();
        assert_eq!(c.skill_trash().unwrap()[0].name, "old-skill");
        c.skill_restore("old-skill").unwrap();
        c.skill_file_delete("deploy", "steps.md").unwrap();
        c.skill_delete("deploy").unwrap();
        let hist = c.skill_history("deploy").unwrap();
        assert_eq!(hist.len(), 2);
        assert_eq!(hist[0].rev, 2, "skill_history must sort newest first");
        assert_eq!(hist[1].rev, 1);
        assert_eq!(c.skill_read_at("deploy", 1).unwrap().0, "# Rev 1\n");

        let paths: Vec<String> = log.lock().unwrap().iter().map(|r| r.path.clone()).collect();
        assert!(paths.iter().any(|p| p.contains("skill-save?name=deploy&path=SKILL.md&expected_updated=") && p.contains("&sensitive=1")));
        assert!(paths.iter().any(|p| p.contains("skill-tag?name=deploy&tag=ops")));
        assert!(paths.iter().any(|p| p.contains("skill-untag?name=deploy&tag=ops")));

        let moved_pruned = c
            .rename_as("old/sub/a", &RealName { name: "dest/a".into(), dname: String::new(), dnames: String::new() })
            .unwrap();
        assert_eq!(moved_pruned, vec!["old/sub", "old"]);
    }

    #[test]
    fn parse_move_result_reads_page_move_json_and_tolerates_older_ships() {
        assert_eq!(parse_move_result(r#"{"moved":1,"rev":2,"pruned":["old","old/sub","/extra"]}"#).0, vec!["old", "old/sub", "extra"]);
        assert!(parse_move_result(r#"{"moved":1,"rev":2}"#).0.is_empty());
        assert!(parse_move_result("ok").0.is_empty());
        assert!(parse_move_result("").0.is_empty());
    }

    #[test]
    fn save_as_sends_newline_for_empty_body_and_know_save_skips_rev_after() {
        let (url, log) = serve(|r| {
            if r.path.contains("page-save?") {
                assert_eq!(r.body, "\n", "empty page body must be sent as newline");
                ok(r#"{"rev":1}"#)
            } else if r.path.contains("know-save?") {
                ok("ok")
            } else {
                answer("500 Internal Server Error", "", b"unexpected")
            }
        });
        let c = conn(&url, "~zod");
        let rev = c.save_as(&Page { name: "empty".into(), body: String::new(), kind: "md".into(), rev: 0 }, None, false).unwrap();
        assert_eq!(rev, 1);

        let sent = c.send_queued(&know_queue_name("project/a"), &Queued { kind: "md".into(), body: "fact".into(), ..Queued::default() });
        assert_eq!(sent, Sent::Done { rev: 0, kept: None });
        assert!(!log.lock().unwrap().iter().any(|r| r.path.contains("page-source")), "know save must not query page-source");
    }

    #[test]
    fn redirect_location_lapsed_detection_and_queue_stop_without_burning_retries() {
        let _home = Home::new("redirect-lapsed");
        let (url, _) = serve(|_| answer("307 Temporary Redirect", "location: /~/login?redirect=/apps/lattice\r\n", b""));
        let c = conn(&url, "~zod");

        let call_err = c.call("GET", "streams", None).unwrap_err();
        assert!(lapsed(&call_err), "call_url must include Location: {call_err}");
        assert!(ship_seen(Err(call_err.clone()), 2).expired);
        assert!(stops_all(&call_err));

        let mint_err = c.key_mint(&serde_json::json!({"name": "a"})).unwrap_err();
        assert!(lapsed(&mint_err), "key_mint must include Location: {mint_err}");

        let exp_err = c.explore("/apps/lattice/x/~zod/", false).unwrap_err();
        assert!(lapsed(&exp_err), "explore must include status and Location: {exp_err}");

        let raw_err = c.explore_raw("/apps/lattice/x/~zod/file").unwrap_err();
        assert!(lapsed(&raw_err), "explore_raw must include Location: {raw_err}");

        let vault_err = match c.vault(10) {
            Err(e) => e,
            Ok(_) => panic!("expected vault error"),
        };
        assert!(vault_err.contains("/~/login"), "vault must preserve page-dump error: {vault_err}");

        let mut q = Queue::new();
        q.insert("note".into(), Queued { kind: "md".into(), body: "hi".into(), ..Queued::default() });
        c.store_queue(&q).unwrap();
        c.send_waiting(&std::sync::atomic::AtomicBool::new(false));
        assert_eq!(c.queue()["note"].tries, 0, "lapsed 307 must stop queue draining without incrementing tries");
    }

    #[test]
    fn change_waiting_refuses_corrupt_files_and_sse_byte_frames_preserve_split_utf8() {
        let _home = Home::new("corrupt-waiting");
        let c = conn("https://corrupt-q.test", "~zod");
        let qp = queue_path(&c.url, c.ship()).unwrap();
        write_private(&qp, b"{corrupt").unwrap();
        let res = c.change_waiting(|_, q| {
            q.insert("a".into(), Queued { kind: "md".into(), body: "x".into(), ..Queued::default() });
        });
        assert!(res.is_err(), "corrupt waiting file must fail change_waiting");
        assert_eq!(std::fs::read(&qp).unwrap(), b"{corrupt", "corrupt file must not be overwritten");

        // Split multibyte UTF-8 ("café" = 0xC3 0xA9) across two raw chunks.
        let mut buf = Vec::new();
        push_sse_bytes(&mut buf, b"event: here\r\ndata: caf\xc3");
        assert!(sse_events_bytes(&mut buf).is_empty());
        push_sse_bytes(&mut buf, b"\xa9\r\n\r\n");
        assert_eq!(sse_events_bytes(&mut buf), vec![("here".to_owned(), "caf\u{e9}".to_owned())]);
        assert!(buf.is_empty());
    }

    #[test]
    fn misc_api_guards_readers_ship_name_da_secs_board_key_comment_order_and_query_append() {
        // Direct page grant preferred over folder grant in the same group.
        let g = Group {
            name: "team".into(),
            ships: vec!["~nec".into()],
            peek: vec!["/b/page/notes".into(), "/b/page/notes/today".into()],
            make: vec![],
            ship: None,
            v: 2,
            ..Group::default()
        };
        assert_eq!(readers(&[g], "notes/today"), vec![Reader { ship: "~nec".into(), edit: false, via: None }]);

        // Reject hyphen-only and leading/trailing hyphen ship names.
        for bad in ["~---", "---", "~-zod", "~zod-"] {
            assert_eq!(ship_name(bad), None, "{bad}");
        }

        // Groundwire 128-bit comet names work with or without ~, whitespace, or uppercase (via ship_name_input, ship_list, ban_target).
        let comet = "~foppel-fitdyn-doznux-fithut--somdur-famdev-forpet-daplyd";
        let comet_upper = comet.to_ascii_uppercase();
        assert_eq!(ship_name(comet), Some(comet.into()));
        assert_eq!(ship_name(&comet[1..]), Some(comet.into()));
        assert_eq!(ship_name_input(&format!("  {comet_upper}  ")), Some(comet.into()));
        assert_eq!(ship_list(&format!("  {comet_upper}, ~NEC  ")).unwrap(), vec![comet.to_owned(), "~nec".to_owned()]);
        assert_eq!(ban_target(&format!("  {comet_upper}  ")), Some(comet.into()));
        assert_eq!(ban_target(&comet_upper[1..]), Some(comet.into()));
        assert!(is_comet(comet));
        let cg = Group {
            name: comet[1..].into(),
            ships: vec![comet.into()],
            peek: vec!["/b/page/notes/today/code".into()],
            make: vec!["/b/page/notes/today/code".into()],
            ship: Some(comet.into()),
            v: 2,
            ..Group::default()
        };
        assert_eq!(readers(&[cg], "notes/today"), vec![Reader { ship: comet.into(), edit: true, via: None }]);

        // da_secs rejects out-of-range / overflowing years safely.
        assert_eq!(da_secs("~9223372036854775807.1.1..0.0.0"), None);
        assert_eq!(da_secs("~-9223372036854775808.1.1..0.0.0"), None);

        // board_key accepts dotted @ud post IDs and rejects malformed ones.
        assert_eq!(board_key("urb://~nec/forum/general/1.000", "~zod").unwrap(), ("~nec/general".into(), Some(1000)));
        assert_eq!(board_key("urb://~zod/forum/general/1.234.567", "~zod").unwrap(), ("general".into(), Some(1_234_567)));
        assert!(board_key("urb://~nec/forum/general/1..0", "~zod").is_err());
        assert!(board_key("urb://~nec/forum/general/.1", "~zod").is_err());

        // comment_order handles cycle reachable from root without duplicates or breaking subsequent roots.
        let c = |id: u64, parent: Option<u64>| ForumComment { id, parent, ..ForumComment::default() };
        let cyc = [c(1, None), c(2, Some(1)), c(1, Some(2)), c(3, None), c(4, Some(3))];
        let got: Vec<(usize, u64)> = comment_order(&cyc).into_iter().map(|(d, x)| (d, x.id)).collect();
        assert_eq!(got, vec![(0, 1), (1, 2), (0, 3), (1, 4)]);

        // append_query_param strips fragment and chooses '?' vs '&'.
        assert_eq!(append_query_param("/apps/lattice/x/~zod/#top", "raw=1"), "/apps/lattice/x/~zod/?raw=1");
        assert_eq!(append_query_param("/apps/lattice/x/~zod/?a=1#top", "raw=1"), "/apps/lattice/x/~zod/?a=1&raw=1");
        assert_eq!(append_query_param("/apps/lattice/x/~zod/file?v=2#frag", "data"), "/apps/lattice/x/~zod/file?v=2&data");
    }

    #[test]
    fn vault_restore_stops_early_on_lapsed_and_end_session_keeps_readded_cache() {
        let (url, log) = serve(|_| answer("401 Unauthorized", "", b"no"));
        let c = conn(&url, "~zod");
        let a = crate::vault::Archive {
            pages: (0..10)
                .map(|i| crate::vault::PageIn { name: format!("p{i}"), kind: "md", body: "x\n".into() })
                .collect(),
            page_files: 10,
            know: Some("{\"items\":[]}".into()),
            ..Default::default()
        };
        let (msg, ok_flag) = c.vault_restore(&a);
        assert!(!ok_flag);
        assert!(msg.contains("restore stopped"), "{msg}");
        assert_eq!(log.lock().unwrap().len(), 1, "must stop after first 401 without hitting remaining pages or know-import");

        // remove_kept_if_inactive preserves kept cache if ship was re-added in accounts.json.
        let home = Home::new("kept-readded");
        let dir = home.0.clone();
        let u = "https://readded.test";
        let kept = kept_path(u, "~zod").unwrap();
        write_private(&kept, b"{}").unwrap();
        let mut all = crate::accounts::Accounts::default();
        all.put(u, "urbauth-~zod=0v2", 20);
        crate::accounts::store_at(&dir, &all).unwrap();
        remove_kept_if_inactive(Some(&dir), u, "~zod", Some(kept.clone()));
        assert!(kept.exists(), "active re-added account cache must not be deleted");
        all.remove(u);
        crate::accounts::store_at(&dir, &all).unwrap();
        remove_kept_if_inactive(Some(&dir), u, "~zod", Some(kept.clone()));
        assert!(!kept.exists(), "inactive account cache should be deleted");
    }

    #[test]
    fn native_writes_omit_origin_and_sec_fetch_site_headers() {
        let (url, log) = serve(|r| {
            if r.path.contains("page-save") {
                ok(r#"{"rev":1,"conflicted":false,"kept":""}"#)
            } else if r.path.contains("key-mint") {
                ok(r#"{"token":"tok"}"#)
            } else if r.path.contains("/comment") || r.path.contains("/forum") {
                answer("303 See Other", "location: /apps/lattice/forum\r\n", b"")
            } else {
                ok("{}")
            }
        });
        let c = conn(&url, "~zod");
        c.save(&Page { name: "notes".into(), body: "hi\n".into(), kind: "md".into(), rev: 0 }, None).unwrap();
        c.know_save("/feedback/test", "body\n").unwrap();
        c.key_mint(&serde_json::json!({"label": "t"})).unwrap();
        c.comment("notes", "hello").unwrap();
        c.comment_remote("~nec", "notes", "hello").unwrap();
        c.forum_notes_clear().unwrap();
        c.forum_vote("general", 1).unwrap();
        let _ = c.orrery_send("notes", "Notes", "hi\n");
        let sent = log.lock().unwrap();
        assert!(sent.len() >= 8, "expected every write path to hit the stub, got {}", sent.len());
        for r in sent.iter() {
            for line in r.head.lines().skip(1) {
                let lower = line.to_ascii_lowercase();
                assert!(!lower.starts_with("origin:"), "{} must not send Origin header: {}", r.path, r.head);
                assert!(!lower.starts_with("sec-fetch-site:"), "{} must not send Sec-Fetch-Site header: {}", r.path, r.head);
            }
        }
    }

    #[test]
    fn phase1_share_private_is_comet_and_queued_display_names() {
        // is_comet distinguishes 128-bit comets (`--`) from galaxies/stars/planets/moons.
        assert!(!is_comet("~zod"));
        assert!(!is_comet("~marzod"));
        assert!(!is_comet("~ricsul-bilwyt"));
        assert!(!is_comet("~mister-botter-dozzod-nisfeb"));
        assert!(is_comet("~dabben-labsev-misfen-hidsut--pindur-racbyx-fodlun-misfen"));

        // Conn::share("private") sends page-share?mode=private, never page-share-clear.
        let (url, log) = serve(|r| {
            if r.path.contains("page-save") {
                ok(r#"{"rev":1,"conflicted":false,"kept":""}"#)
            } else {
                ok("{}")
            }
        });
        let c = conn(&url, "~zod");
        c.share("pubdir/secret", "private").unwrap();
        let mut q = Queue::new();
        let rn = real_name("My Folder/My Note").unwrap();
        let p = Page { name: rn.name.clone(), body: "# My Note\n".into(), kind: "md".into(), rev: 0 };
        enqueue_named(&mut q, &p, None, true, 10, rn.dname.clone(), rn.dnames.clone());
        // A follow-up edit before replay keeps the original display names.
        enqueue(&mut q, &Page { body: "edited\n".into(), ..p.clone() }, None, false, 20);
        let item = q.get(&rn.name).unwrap();
        assert_eq!(item.dname, "My Note");
        assert!(item.dnames.contains("My Folder"));
        // Serde round-trip keeps dname/dnames and stays compatible with legacy files lacking them.
        let raw = serde_json::to_string(&q).unwrap();
        let back: Queue = serde_json::from_str(&raw).unwrap();
        assert_eq!(back[&rn.name].dname, "My Note");
        let legacy: Queue = serde_json::from_str(r#"{"a":{"kind":"md","body":"hi","base":1,"claims":true}}"#).unwrap();
        assert_eq!(legacy["a"].dname, "");
        assert!(matches!(c.send_queued(&rn.name, item), Sent::Done { rev: 1, .. }));

        let sent = log.lock().unwrap();
        assert!(sent[0].path.contains("page-share?name=pubdir%2Fsecret&mode=private"), "unexpected share route: {}", sent[0].path);
        assert!(!sent[0].path.contains("page-share-clear"), "must not call page-share-clear for private: {}", sent[0].path);
        assert!(sent[1].path.contains("new=1") && sent[1].path.contains("dname=My%20Note") && sent[1].path.contains("dnames="), "queued save dropped display names: {}", sent[1].path);

        // cookie_image_url_ok enforces both /apps/lattice/ prefix and query guard
        assert!(cookie_image_url_ok("http://ship.local/apps/lattice/f/pic.png"));
        assert!(cookie_image_url_ok("https://ship.local/apps/lattice/pic.png?data"));
        assert!(!cookie_image_url_ok("https://ship.local/apps/lattice/clip?url=https://evil.example/"));
        assert!(!cookie_image_url_ok("https://ship.local/apps/other-app/action"));
        assert!(!cookie_image_url_ok("https://ship.local/~/logout"));
        assert!(!cookie_image_url_ok("https://ship.local/apps/lattice/../other/x"));
        assert!(!cookie_image_url_ok("https://ship.local/apps/lattice/%2e%2e/other/x"));
        assert!(!cookie_image_url_ok("https://ship.local/apps/lattice/%2E./other/x"));
        assert!(!cookie_image_url_ok("https://ship.local/apps/lattice/.\t./other/x"));
        assert!(!cookie_image_url_ok("https://ship.local/apps/lattice/foo%2f..%2fbar"));
        assert!(!crate::md::ship_image_ok("%2e%2e/other-app/route"));
        assert!(!crate::md::ship_image_ok(".\t./other-app/route"));
        assert!(fetch_page_image("https://ship.local/apps/lattice/clip?url=https://evil.example/", Some("urbauth-~zod=abc")).is_err());
        assert!(fetch_page_image("https://ship.local/apps/other-app/x", Some("urbauth-~zod=abc")).is_err());
        assert!(!crate::md::ship_image_ok("/apps/other-app/secret"));
        assert!(!crate::md::ship_image_ok("/~/logout"));
        assert!(crate::md::ship_image_ok("/apps/lattice/icon.png"));
    }

    #[test]
    fn phase2_folder_grants_dir_readers_dir_address_and_take_device() {
        let base = "/apps/lattice";
        let g = Group {
            name: "team".into(),
            ships: vec!["~nec".into()],
            peek: vec!["/apps/lattice/page/docs".into(), "/apps/lattice/page/docs/dir-index".into(), "/apps/lattice/page/other/code".into()],
            make: vec!["/apps/lattice/page/docs".into()],
            ..Group::default()
        };
        assert_eq!(g.level_dir(base, "docs"), Level::Edit);
        assert_eq!(g.level_dir(base, "other"), Level::None, "/code grants are page-only, not folder grants");
        let r = dir_readers(std::slice::from_ref(&g), "docs");
        assert_eq!(r, vec![Reader { ship: "~nec".into(), edit: true, via: None }]);
        let sub = dir_readers(std::slice::from_ref(&g), "docs/sub");
        assert_eq!(sub, vec![Reader { ship: "~nec".into(), edit: true, via: Some("docs".into()) }]);
        assert!(dir_readers(std::slice::from_ref(&g), "other").is_empty());

        // Removing folder read drops both road and road/dir-index.
        let cleared = g.with_dir_level(base, "docs", Level::None);
        assert_eq!(cleared.level_dir(base, "docs"), Level::None);
        assert!(!cleared.peek.iter().any(|p| p.contains("/page/docs")));
        assert!(!cleared.make.iter().any(|p| p.contains("/page/docs")));

        // Setting folder edit adds plain road to both peek and make.
        let edited = cleared.with_dir_level(base, "docs", Level::Edit);
        assert_eq!(edited.level_dir(base, "docs"), Level::Edit);
        assert!(edited.peek.contains(&"/apps/lattice/page/docs".to_owned()));
        assert!(edited.make.contains(&"/apps/lattice/page/docs".to_owned()));

        // Shared folder urb:// address carries trailing slash.
        let c = conn("https://example.test", "~zod");
        assert_eq!(c.dir_address("docs", "shared").as_deref(), Some("urb://~zod/docs/"));
        assert_eq!(c.dir_address("docs", "clearweb").as_deref(), Some("https://example.test/apps/lattice/c/docs/"));

        // take_device preserves zoom, auto_merge, and pub_ok.
        let src = Prefs { zoom: 125, auto_merge: true, pub_ok: true, ..Prefs::default() };
        let mut dst = Prefs::default();
        dst.take_device(&src);
        assert_eq!((dst.zoom, dst.auto_merge, dst.pub_ok), (125, true, true));
    }

    #[test]
    fn phase3d_acl_weir_via_know_lint_legacy_and_prefs_defaults() {
        // A.1 & A.2: Group deserializes poke & opaque weir rules and supports path-level read/edit ACL mutations.
        let raw = r#"{"name":"team","ships":["~nec"],"peek":["/x/page/docs/code","/x/page/notes/dir-index"],"make":["/x/page/docs/code"],"poke":["/x/comment"],"opaque":2}"#;
        let g: Group = serde_json::from_str(raw).unwrap();
        assert_eq!(g.poke, vec!["/x/comment"]);
        assert_eq!(g.opaque, 2);
        assert_eq!(g.visible_peek(), vec!["/x/page/docs/code"]);
        let added = g.with_path_grant("/x/page/plan/code", true);
        assert!(added.peek.contains(&"/x/page/plan/code".to_owned()));
        assert!(added.make.contains(&"/x/page/plan/code".to_owned()));
        let no_edit = added.downgrade_to_read("/x/page/plan/code");
        assert!(no_edit.peek.contains(&"/x/page/plan/code".to_owned()));
        assert!(!no_edit.make.contains(&"/x/page/plan/code".to_owned()));
        let no_read = no_edit.without_read_path("/x/page/plan/code");
        assert!(!no_read.peek.contains(&"/x/page/plan/code".to_owned()));

        // A.3: Node deserializes `via` for folder-inherited shares.
        let node: Node = serde_json::from_str(r#"{"path":"docs/a","page":true,"via":"docs"}"#).unwrap();
        assert_eq!(node.via, "docs");

        // A.5: urb:// address works on private pages, and clearweb URL works on pages & folders.
        let c = conn("https://example.test", "~zod");
        assert_eq!(c.urb_address("notes/plan", false).as_deref(), Some("urb://~zod/notes/plan"));
        assert_eq!(c.urb_address("notes", true).as_deref(), Some("urb://~zod/notes/"));
        assert_eq!(c.clearweb_url("notes/plan", false).as_deref(), Some("https://example.test/apps/lattice/c/notes/plan"));
        assert_eq!(c.clearweb_url("notes", true).as_deref(), Some("https://example.test/apps/lattice/c/notes/"));

        // B.1: KnowLint & KnowPruneRes deserialize exact ship JSON schema (`+lint-json` in lattice-know.hoon).
        let lint: KnowLint = serde_json::from_str(
            r#"{"counts":{"duplicates":1,"broken_links":1,"bad_supersede":1,"untagged":1,"oversized":1,"stale":1,"orphans":1},"duplicates":[{"a":"/k/a","b":"/k/b","overlap":85}],"broken_links":[{"from":"/k/a","to":"missing"}],"bad_supersede":[{"key":"/k/old","to":"/k/gone"}],"untagged":["/k/u"],"oversized":[{"key":"/k/big","bytes":9000}],"stale":[{"key":"/k/s","days":120}],"orphans":["/k/o"]}"#,
        )
        .unwrap();
        assert_eq!(lint.counts.duplicates, 1);
        assert_eq!(lint.duplicates[0].overlap, 85);
        assert_eq!(lint.broken_links[0].to, "missing");
        assert_eq!(lint.bad_supersede[0].to, "/k/gone");
        let pruned: KnowPruneRes = serde_json::from_str(r#"{"ok":true,"dropped":4,"kept":10}"#).unwrap();
        assert_eq!((pruned.dropped, pruned.kept), (4, 10));

        // C.5: LegacyStatus & LegacyMigrate deserialize cleanly.
        let st: LegacyStatus = serde_json::from_str(r#"{"prompt":true,"reason":"pending","source":"~zod"}"#).unwrap();
        assert!(st.prompt);
        let mig: LegacyMigrate = serde_json::from_str(r#"{"imported":12,"skipped":1,"complete":true,"pagesImported":3,"pages":3,"pagesKnown":true,"pagesCollided":0}"#).unwrap();
        assert_eq!((mig.imported, mig.skipped, mig.complete, mig.pages_imported), (12, 1, true, 3));

        // C.1 & B.3: Prefs default auto_merge = true and know_tags_open = true even from partial JSON.
        let p_def = Prefs::default();
        assert!(p_def.auto_merge);
        assert!(p_def.know_tags_open);
        let p_partial: Prefs = serde_json::from_str(r#"{"zoom":110}"#).unwrap();
        assert!(p_partial.auto_merge);
        assert!(p_partial.know_tags_open);
    }

    #[test]
    fn phase4_home_dir_random_hex_tile_proxy_and_bookmarklets() {
        use std::ffi::OsString;
        let os = |s: &str| Some(OsString::from(s));
        // HOME takes precedence, then USERPROFILE, then HOMEDRIVE+HOMEPATH.
        assert_eq!(home_dir_from(os("/home/a"), os("C:\\Users\\b"), os("C:"), os("\\Users\\c")), Some(std::path::PathBuf::from("/home/a")));
        assert_eq!(home_dir_from(None, os("C:\\Users\\b"), os("C:"), os("\\Users\\c")), Some(std::path::PathBuf::from("C:\\Users\\b")));
        assert_eq!(home_dir_from(os(""), os(""), os("D:"), os("\\Users\\c")), Some(std::path::PathBuf::from("D:\\Users\\c")));
        assert_eq!(home_dir_from(None, None, os("C:"), None), None);
        assert_eq!(home_dir_from(None, None, None, None), None);

        // CSPRNG random_hex returns exact byte length * 2 hex chars and produces distinct outputs.
        let a = random_hex(16).unwrap();
        let b = random_hex(16).unwrap();
        assert_eq!(a.len(), 32);
        assert_eq!(b.len(), 32);
        assert!(a.bytes().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a, b);
        assert_eq!(random_hex(0).unwrap(), "");

        // Tile proxy URL validation and rewriting never leaks the ship cookie.
        assert!(tile_proxy_ok("http://127.0.0.1:8090/tile"));
        assert!(tile_proxy_ok("https://tiles.example.com/{style}/{z}/{x}/{y}?key=abc"));
        assert!(!tile_proxy_ok(""));
        assert!(!tile_proxy_ok("ftp://127.0.0.1/tile"));
        assert!(!tile_proxy_ok("http://user:pass@127.0.0.1/tile"));
        assert!(!tile_proxy_ok("http://127.0.0.1/tile with space"));
        let ship_u = "https://ship.example.com/apps/lattice/tile/streets/10/123/456";
        assert_eq!(tile_fetch_url(ship_u, "", "streets", 10, 123, 456), (ship_u.to_owned(), true));
        assert_eq!(
            tile_fetch_url(ship_u, "http://127.0.0.1:8090/tile/", "streets", 10, 123, 456),
            ("http://127.0.0.1:8090/tile/streets/10/123/456".to_owned(), false)
        );
        assert_eq!(
            tile_fetch_url(ship_u, "https://proxy.example/m/{style}/{z}/{x}/{y}.png", "dark", 5, 1, 2),
            ("https://proxy.example/m/dark/5/1/2.png".to_owned(), false)
        );
        // Invalid proxy falls back to the ship URL with cookie.
        assert_eq!(tile_fetch_url(ship_u, "javascript:alert(1)", "streets", 1, 0, 0), (ship_u.to_owned(), true));

        // Prefs::take_device preserves tile_proxy across ships.
        let src = Prefs { tile_proxy: "http://127.0.0.1:8090/tile".into(), ..Prefs::default() };
        let mut dst = Prefs::default();
        dst.take_device(&src);
        assert_eq!(dst.tile_proxy, "http://127.0.0.1:8090/tile");

        // Bookmarklets match app.hoon origin format and reject invalid/unsafe URLs.
        let (clip, send) = bookmarklets("https://urbit.example.com:8443/apps/lattice").unwrap();
        assert!(clip.starts_with("javascript:") && clip.contains("'https://urbit.example.com:8443/apps/lattice/clip?url='"), "{clip}");
        assert!(send.starts_with("javascript:") && send.contains("var o=\"https://urbit.example.com:8443\";"), "{send}");
        assert!(send.contains("/apps/lattice/clip-paste?url="));
        assert_eq!(bookmarklets("javascript:alert(1)"), None);
        assert_eq!(bookmarklets("https://evil'quote.example"), None);
        assert_eq!(bookmarklets("https://user@example.com"), None);
    }

    #[test]
    fn phase5_web_login_redirect_detection_and_storage_encoding() {
        // Direct final_url to /~/login triggers session expiry.
        assert!(is_login_redirect(
            "https://ship.example/apps/lattice/dump",
            "https://ship.example/~/login?redirect=%2Fapps%2Flattice%2Fdump",
            true,
            200,
            "<html>login</html>",
        ));
        let err = check_web_response(
            "https://ship.example/apps/lattice/dump",
            "https://ship.example/~/login",
            true,
            200,
            "<html></html>".into(),
        )
        .unwrap_err();
        assert!(lapsed(&err), "redirect error must trigger api::lapsed: {err}");

        // HTML login form served with 200 (even if final_url is obscured by proxy) is detected.
        assert!(is_login_redirect(
            "https://ship.example/apps/lattice/streams",
            "https://ship.example/apps/lattice/streams",
            false,
            200,
            "<!doctype html><html><body><form action=\"/~/login\" method=\"post\"><input name=\"password\"></form></body></html>",
        ));

        // Explicit request to /~/login or normal HTML page / JSON response does not false-positive.
        assert!(!is_login_redirect(
            "https://ship.example/~/login",
            "https://ship.example/~/login",
            false,
            200,
            "<!doctype html><form action=\"/~/login\"><input name=\"password\"></form>",
        ));
        assert!(!is_login_redirect(
            "https://ship.example/apps/lattice/page?name=index",
            "https://ship.example/apps/lattice/page?name=index",
            false,
            200,
            "<!doctype html><html><body><h1>My HTML Page</h1></body></html>",
        ));
        assert_eq!(
            check_web_response(
                "https://ship.example/apps/lattice/streams",
                "https://ship.example/apps/lattice/streams",
                false,
                200,
                r#"{"base":"/x"}"#.into(),
            )
            .unwrap(),
            r#"{"base":"/x"}"#
        );
        assert!(check_web_response("https://ship.example/a", "", false, 0, String::new()).unwrap_err().contains("could not be reached"));
        assert!(check_web_response("https://ship.example/a", "", false, 409, "stale".into()).unwrap_err().starts_with("409:"));

        // Origin-scoped browser storage keys isolate ships and kinds cleanly.
        let k1 = web_storage_key("queue", "https://a.example", "~zod");
        let k2 = web_storage_key("queue", "https://b.example", "~zod");
        let k3 = web_storage_key("ops", "https://a.example", "~zod");
        assert!(k1.starts_with("lattice-rune.queue."));
        assert_ne!(k1, k2);
        assert_ne!(k1, k3);

        // Cached tree serialization round-trips with age computation and clears `since`.
        let nodes = vec![Node { path: "notes/a".into(), page: true, kind: "md".into(), rev: 4, body: Some("hello".into()), ..Node::default() }];
        let encoded = encode_web_kept(nodes, 1000).unwrap();
        let (dump, age) = decode_web_kept(&encoded, 1125).unwrap();
        assert_eq!(age, 125);
        assert!(dump.since.is_empty());
        assert_eq!(dump.nodes.len(), 1);
        assert_eq!(dump.nodes[0].path, "notes/a");
        assert_eq!(dump.nodes[0].body.as_deref(), Some("hello"));
        assert!(now_millis() > 0);
    }

    #[test]
    fn orrery_status_and_json_object_validation() {
        assert_eq!(parse_orrery_status(r#"{"installed":false,"used":false}"#), Some((false, false)));
        assert_eq!(parse_orrery_status(r#"{"installed":true,"used":false}"#), Some((true, false)));
        assert_eq!(parse_orrery_status(r#"{"installed":true,"used":true}"#), Some((true, true)));
        assert_eq!(parse_orrery_status("<html>login</html>"), None);
        assert_eq!(parse_orrery_status("{}"), None);

        assert!(!orrery_status_allows(false, false, false));
        assert!(!orrery_status_allows(false, false, true));
        assert!(!orrery_status_allows(true, false, false));
        assert!(orrery_status_allows(true, false, true));
        assert!(orrery_status_allows(true, true, false));
        assert!(orrery_status_allows(true, true, true));

        assert!(is_json_object(r#"{"version":151}"#));
        assert!(is_json_object("{}"));
        assert!(!is_json_object("<!doctype html><html>login</html>"));
        assert!(!is_json_object("[1,2,3]"));
        assert!(!is_json_object(""));

        // Prefs defaults show_orrery to false.
        let p: Prefs = serde_json::from_str("{}").unwrap();
        assert!(!p.show_orrery);
    }

    #[test]
    fn orrery_present_respects_status_and_show_orrery_opt_in() {
        // Installed but unused: hidden by default, enabled when show_orrery is true.
        let (url_unused, hits_unused) = serve(|r| {
            if r.path == "/apps/lattice/orrery-status" {
                ok(r#"{"installed":true,"used":false}"#)
            } else if r.path == "/apps/orrery/api/version" {
                ok(r#"{"version":151}"#)
            } else {
                answer("404 Not Found", "", b"")
            }
        });
        let c = conn(&url_unused, "~zod");
        assert!(!c.orrery_present(false), "unused orrery must stay hidden by default");
        assert!(c.orrery_present(true), "unused installed orrery must show when show_orrery is set");
        let log = hits_unused.lock().unwrap();
        assert_eq!(log.iter().filter(|r| r.path == "/apps/orrery/api/version").count(), 1);

        // Uninstalled: stays hidden even with show_orrery = true, without probing /apps/orrery.
        let (url_absent, hits_absent) = serve(|r| {
            if r.path == "/apps/lattice/orrery-status" {
                ok(r#"{"installed":false,"used":false}"#)
            } else {
                ok(r#"{"version":151}"#)
            }
        });
        let c2 = conn(&url_absent, "~zod");
        assert!(!c2.orrery_present(false));
        assert!(!c2.orrery_present(true));
        let log2 = hits_absent.lock().unwrap();
        assert_eq!(log2.iter().filter(|r| r.path == "/apps/orrery/api/version").count(), 0);

        // Installed and used: shown without opt-in.
        let (url_used, _) = serve(|r| {
            if r.path == "/apps/lattice/orrery-status" {
                ok(r#"{"installed":true,"used":true}"#)
            } else if r.path == "/apps/orrery/api/version" {
                ok(r#"{"version":151}"#)
            } else {
                answer("404 Not Found", "", b"")
            }
        });
        assert!(conn(&url_used, "~zod").orrery_present(false));
    }

    #[test]
    fn effective_readers_group_inheritance_history_attribution_and_know_asks() {
        // Feature #13: effective_readers distinguishes direct Read + inherited folder Edit.
        let g = Group {
            name: "team".into(),
            ships: vec!["~nec".into()],
            peek: vec!["/base/page/notes/doc".into(), "/base/page/notes".into(), "/base/page/notes/dir-index".into()],
            make: vec!["/base/page/notes".into()],
            poke: Vec::new(),
            opaque: 0,
            ship: None,
            v: 2,
        };
        let eff = effective_readers(std::slice::from_ref(&g), "notes/doc", false, false);
        assert_eq!(eff.len(), 1);
        assert_eq!(eff[0].effective, Level::Edit);
        assert_eq!(eff[0].direct, Level::Read);
        assert_eq!(eff[0].inherited, vec![(Level::Edit, "notes".into())]);
        assert_eq!(eff[0].summary(), "Can edit through folder notes (direct: read)");
        assert_eq!(g.inherited_level("/base", "notes/doc", false), Some((Level::Edit, "notes".into())));

        // Sensitive page suppresses inherited folder grants while keeping direct grant.
        let eff_sens = effective_readers(std::slice::from_ref(&g), "notes/doc", false, true);
        assert_eq!(eff_sens.len(), 1);
        assert_eq!(eff_sens[0].effective, Level::Read);
        assert!(eff_sens[0].inherited.is_empty());
        assert_eq!(eff_sens[0].summary(), "Can read");

        // Whole-tree root page grant (`/base/page`) shows as inherited across all pages,
        // and folder inheritance works for subfolders too.
        let root_g = Group {
            name: "admins".into(),
            ships: vec!["~bus".into()],
            peek: vec!["/base/page".into()],
            make: vec!["/base/page".into()],
            poke: Vec::new(),
            opaque: 0,
            ship: None,
            v: 2,
        };
        let eff_root = effective_readers(std::slice::from_ref(&root_g), "notes/doc", false, false);
        assert_eq!(eff_root.len(), 1);
        assert_eq!(eff_root[0].effective, Level::Edit);
        assert_eq!(eff_root[0].summary(), "Can edit through all pages");
        assert!(effective_readers(std::slice::from_ref(&root_g), "notes/doc", false, true).is_empty());
        let eff_sub = effective_readers(std::slice::from_ref(&g), "notes/sub", true, false);
        assert_eq!(eff_sub.len(), 1);
        assert_eq!(eff_sub[0].summary(), "Can edit through folder notes");

        // Knowledge shares deserialize optional inherited folder grants.
        let ks: KnowShares = serde_json::from_str(
            r#"{"ships":[{"ship":"~nec","mode":"read"}],"groups":[],"sensitive":0,"inherited":{"ships":[{"ship":"~nec","mode":"edit","from":"/team"},{"ship":"~bus","mode":"read","from":"/team"}],"groups":[{"name":"editors","mode":"edit","from":"/team"}]}}"#,
        )
        .unwrap();
        assert_eq!(ks.ships.len(), 1);
        assert_eq!(ks.inherited.ships.len(), 2);
        assert_eq!(ks.inherited.ships[0].from, "/team");
        assert_eq!(ks.inherited.groups[0].name, "editors");

        // History Rev parses writer/writer_kind/op and stays backwards-compatible with legacy revisions.
        let legacy: Rev = serde_json::from_str(r#"{"rev":1,"updated":"~2026.11.17..17.25.11"}"#).unwrap();
        assert_eq!(legacy.attribution(), None);
        let agent: Rev = serde_json::from_str(
            r#"{"rev":2,"updated":"~2026.11.17..17.26.00","writer":"claude-laptop","writer_kind":"agent","op":"conflict-save"}"#,
        )
        .unwrap();
        assert_eq!(agent.attribution().as_deref(), Some("claude-laptop (agent) \u{b7} conflict save"));
        let peer: Rev = serde_json::from_str(
            r#"{"rev":3,"updated":"~2026.11.17..17.27.00","writer":"~nec","writer_kind":"peer","op":"remote-save"}"#,
        )
        .unwrap();
        assert_eq!(peer.attribution().as_deref(), Some("~nec \u{b7} remote save"));
        let owner: Rev = serde_json::from_str(
            r#"{"rev":4,"updated":"~2026.11.17..17.28.00","writer":"owner","writer_kind":"owner","op":"link-rewrite"}"#,
        )
        .unwrap();
        assert_eq!(owner.attribution().as_deref(), Some("owner \u{b7} links updated"));

        // Ask deserializes optional kind ("know" | "page").
        let asks: Asks = serde_json::from_str(
            r#"{"pending":[{"ship":"~nec","path":"/x/know/vault/team/note/entry","name":"team/note","note":"please","when":"~2026.11.17..17.28.00","kind":"know"}],"sent":[]}"#,
        )
        .unwrap();
        assert_eq!(asks.pending.len(), 1);
        assert_eq!(asks.pending[0].kind, "know");
        assert_eq!(asks.pending[0].name, "team/note");
    }
}

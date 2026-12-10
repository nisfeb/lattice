//! Anonymous (shipless) desktop reader state:
//! - Bundled or user-customized start directory (`start.gmi`), matching `desktop/ui-reader/start.gmi`.
//! - Shipless folder following (`anon-follows.json`), matching `desktop/src/follows.rs`.
//! - Comet reply notifications (`anon-posts.json`), matching `desktop/src/notify.rs`.

#![cfg_attr(target_arch = "wasm32", allow(dead_code))]

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

/// Bundled start directory shown as the anonymous-mode landing page.
pub const DEFAULT_START_GMI: &str = include_str!("../../desktop/ui-reader/start.gmi");

/// Maximum followed folders kept in anonymous mode.
pub const MAX_FOLLOWS: usize = 200;

/// Maximum tracked comet posts/comments kept for reply polling.
pub const MAX_POSTS: usize = 200;

/// One parsed line of a Gemtext (`start.gmi`) document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GmiLine {
    Heading(u8, String),
    Link { url: String, label: String },
    Bullet(String),
    Quote(String),
    Text(String),
}

/// Loads the user's custom `start.gmi` from `config_dir` if present and non-empty,
/// falling back to the bundled `DEFAULT_START_GMI`.
pub fn load_start_gmi_in(config_dir: Option<&Path>) -> String {
    if let Some(dir) = config_dir {
        let custom = dir.join("start.gmi");
        if let Ok(text) = std::fs::read_to_string(custom)
            && !text.trim().is_empty() {
                return text;
            }
    }
    DEFAULT_START_GMI.to_owned()
}

/// Loads `start.gmi` from the active app config dir or the bundled default.
pub fn load_start_gmi() -> String {
    load_start_gmi_in(crate::api::config_dir().as_deref())
}

/// Parses a Gemtext document into structured renderable lines (headings, links,
/// bullets, quotes, and paragraphs, ignoring preformatted fence delimiters).
pub fn parse_gmi(src: &str) -> Vec<GmiLine> {
    let mut out = Vec::new();
    let mut pre = false;
    for raw in src.lines() {
        if raw.starts_with("```") {
            pre = !pre;
            continue;
        }
        if pre {
            out.push(GmiLine::Text(raw.to_owned()));
            continue;
        }
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("###") {
            out.push(GmiLine::Heading(3, rest.trim().to_owned()));
        } else if let Some(rest) = line.strip_prefix("##") {
            out.push(GmiLine::Heading(2, rest.trim().to_owned()));
        } else if let Some(rest) = line.strip_prefix('#') {
            out.push(GmiLine::Heading(1, rest.trim().to_owned()));
        } else if let Some(rest) = line.strip_prefix("=>") {
            let rest = rest.trim();
            if rest.is_empty() {
                continue;
            }
            let (url, label) = match rest.find(char::is_whitespace) {
                Some(i) => (rest[..i].trim(), rest[i..].trim()),
                None => (rest, ""),
            };
            let label = if label.is_empty() { url } else { label };
            out.push(GmiLine::Link { url: url.to_owned(), label: label.to_owned() });
        } else if let Some(rest) = line.strip_prefix("* ") {
            out.push(GmiLine::Bullet(rest.trim().to_owned()));
        } else if let Some(rest) = line.strip_prefix('>') {
            out.push(GmiLine::Quote(rest.trim().to_owned()));
        } else {
            out.push(GmiLine::Text(line.to_owned()));
        }
    }
    out
}

/// One page snapshot inside an anonymous followed folder.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FollowSnap {
    pub secs: i64,
    #[serde(default)]
    pub title: String,
}

/// One peer folder followed in shipless/anonymous mode (`anon-follows.json`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnonFollow {
    pub ship: String,
    /// Leading-slash path, e.g. `/site/lattice`.
    pub folder: String,
    #[serde(default)]
    pub latest: BTreeMap<String, FollowSnap>,
    #[serde(default)]
    pub seen: BTreeMap<String, i64>,
    #[serde(default = "default_true")]
    pub ok: bool,
    #[serde(default)]
    pub checked: u64,
    #[serde(default)]
    pub primed: bool,
}

fn default_true() -> bool {
    true
}

impl AnonFollow {
    pub fn new(ship: &str, folder: &str) -> Self {
        let norm = format!("/{}", folder.trim_matches('/'));
        Self {
            ship: ship.to_owned(),
            folder: norm,
            latest: BTreeMap::new(),
            seen: BTreeMap::new(),
            ok: true,
            checked: 0,
            primed: false,
        }
    }

    /// Whether page `key` lies strictly under `self.folder`.
    pub fn holds(&self, key: &str) -> bool {
        let f_segs: Vec<&str> = self.folder.split('/').filter(|s| !s.is_empty()).collect();
        let k_segs: Vec<&str> = key.split('/').filter(|s| !s.is_empty()).collect();
        k_segs.len() > f_segs.len() && k_segs.starts_with(&f_segs)
    }

    /// Merges discovered `(key, secs, title)` pages into this followed folder.
    /// The very first non-empty check primes `seen` so existing pages are not flagged as new.
    /// Returns the number of newly unseen pages after the merge.
    pub fn merge_pages(&mut self, pages: &[(String, i64, String)], now: u64) -> usize {
        self.latest = pages
            .iter()
            .filter(|(k, _, _)| self.holds(k))
            .map(|(k, secs, title)| {
                let norm_k = if k.starts_with('/') { k.clone() } else { format!("/{k}") };
                (norm_k, FollowSnap { secs: *secs, title: title.clone() })
            })
            .collect();
        if !self.primed && !self.latest.is_empty() {
            self.seen = self.latest.iter().map(|(k, v)| (k.clone(), v.secs)).collect();
            self.primed = true;
        }
        let latest = &self.latest;
        self.seen.retain(|k, _| latest.contains_key(k));
        self.ok = true;
        self.checked = now;
        self.new_count()
    }

    /// Marks the folder unavailable (unshared or refused), keeping its last known list.
    pub fn mark_gone(&mut self, now: u64) {
        self.ok = false;
        self.checked = now;
    }

    /// Marks `key` seen at its latest known timestamp. Returns true if it changed.
    pub fn mark_seen(&mut self, key: &str) -> bool {
        let norm_k = if key.starts_with('/') { key.to_owned() } else { format!("/{key}") };
        match self.latest.get(&norm_k) {
            Some(l) if self.seen.get(&norm_k) != Some(&l.secs) => {
                self.seen.insert(norm_k, l.secs);
                true
            }
            _ => false,
        }
    }

    pub fn new_count(&self) -> usize {
        self.latest.iter().filter(|(k, l)| self.seen.get(*k).is_none_or(|s| l.secs > *s)).count()
    }

    /// Converts into the shared `follow::Fold` representation used by the sidebar tree.
    pub fn to_fold(&self) -> crate::follow::Fold {
        let mut pages: Vec<crate::follow::FoldPage> = self
            .latest
            .iter()
            .map(|(k, l)| {
                let is_new = self.seen.get(k).is_none_or(|s| l.secs > *s);
                crate::follow::FoldPage { key: k.clone(), title: l.title.clone(), new: is_new }
            })
            .collect();
        pages.sort_by(|a, b| a.key.cmp(&b.key));
        crate::follow::Fold {
            host: self.ship.clone(),
            path: self.folder.clone(),
            ok: self.ok,
            new: self.new_count() as u64,
            pages,
        }
    }
}

pub fn follows_path() -> Option<PathBuf> {
    Some(crate::api::config_dir()?.join("anon-follows.json"))
}

pub fn load_follows_at(path: &Path) -> Vec<AnonFollow> {
    std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub fn save_follows_at(path: &Path, list: &[AnonFollow]) -> Result<(), String> {
    let bytes = serde_json::to_vec(list).map_err(|e| e.to_string())?;
    crate::api::write_private(path, &bytes)
}

pub fn load_follows() -> Vec<AnonFollow> {
    follows_path().map(|p| load_follows_at(&p)).unwrap_or_default()
}

pub fn save_follows(list: &[AnonFollow]) {
    if cfg!(test) {
        return;
    }
    if let Some(p) = follows_path() {
        let _ = save_follows_at(&p, list);
    }
}

/// Kind of anonymous comet post/comment tracked for reply polling.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AnonPostKind {
    ForumPost,
    ForumComment,
    PageComment,
}

/// One thread or page the anonymous comet posted in (`anon-posts.json`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnonPost {
    pub kind: AnonPostKind,
    pub host: String,
    pub url: String,
    #[serde(default)]
    pub board: Option<String>,
    #[serde(default)]
    pub post: Option<u64>,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub title: String,
    /// When the comet posted (ms since epoch).
    pub at: i64,
    /// Newest reply timestamp (ms since epoch) already seen.
    #[serde(default)]
    pub seen: i64,
}

/// A single reply detected on a tracked thread or page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnonReply {
    pub id: String,
    pub author: String,
    pub at: i64,
}

/// Summary of unseen replies on one tracked URL, surfaced on the anonymous home screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnseenReply {
    pub url: String,
    pub title: String,
    pub count: usize,
    pub latest_at: i64,
}

fn created_ms(raw: &str) -> i64 {
    raw.trim()
        .parse::<i64>()
        .ok()
        .or_else(|| crate::api::da_secs(raw).map(|s| s * 1000))
        .unwrap_or(0)
}

/// Finds replies to `our` comet in a forum thread: comments by other ships whose
/// parent is one of `our`'s comments, or top-level comments when `our` authored the post.
pub fn forum_replies(our: &str, post_author: &str, comments: &[crate::api::ForumComment]) -> Vec<AnonReply> {
    let ours: HashSet<u64> = comments.iter().filter(|c| c.author == our).map(|c| c.id).collect();
    let started = post_author == our;
    comments
        .iter()
        .filter(|c| c.author != our)
        .filter(|c| match c.parent {
            Some(pid) => ours.contains(&pid),
            None => started,
        })
        .map(|c| AnonReply { id: c.id.to_string(), author: c.author.clone(), at: created_ms(&c.created) })
        .collect()
}

/// Finds replies to `our` comet under a published page: comments by others made after
/// `our`'s earliest comment on that page (`(id, author, when_ms)`).
pub fn page_replies(our: &str, comments: &[(String, String, i64)]) -> Vec<AnonReply> {
    let Some(first) = comments.iter().filter(|(_, a, _)| a == our).map(|(_, _, w)| *w).min() else {
        return Vec::new();
    };
    comments
        .iter()
        .filter(|(_, a, w)| a != our && *w > first)
        .map(|(id, a, w)| AnonReply { id: id.clone(), author: a.clone(), at: *w })
        .collect()
}

/// Replies newer than the `seen` watermark.
pub fn unseen_replies(replies: &[AnonReply], seen: i64) -> Vec<&AnonReply> {
    replies.iter().filter(|r| r.at > seen).collect()
}

/// New `seen` watermark after viewing `replies`.
pub fn seen_after(replies: &[AnonReply], seen: i64) -> i64 {
    replies.iter().map(|r| r.at).max().map_or(seen, |m| m.max(seen))
}

/// Records or updates a tracked comet post, preserving its existing `seen` watermark.
pub fn record_post(list: &mut Vec<AnonPost>, entry: AnonPost) {
    if let Some(pos) = list.iter().position(|p| p.url == entry.url && p.kind == entry.kind) {
        let old = list.remove(pos);
        let merged = AnonPost {
            at: old.at.min(entry.at),
            seen: old.seen.max(entry.seen),
            title: if entry.title.is_empty() { old.title } else { entry.title },
            ..entry
        };
        list.insert(0, merged);
    } else {
        list.insert(0, entry);
    }
    list.truncate(MAX_POSTS);
}

/// Advances the `seen` watermark for `url` in `list` to at least `watermark`.
/// Returns true if the watermark changed.
pub fn mark_post_seen(list: &mut [AnonPost], url: &str, watermark: i64) -> bool {
    let mut changed = false;
    for p in list.iter_mut().filter(|p| p.url == url) {
        if watermark > p.seen {
            p.seen = watermark;
            changed = true;
        }
    }
    changed
}

pub fn posts_path() -> Option<PathBuf> {
    Some(crate::api::config_dir()?.join("anon-posts.json"))
}

pub fn load_posts_at(path: &Path) -> Vec<AnonPost> {
    std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub fn save_posts_at(path: &Path, list: &[AnonPost]) -> Result<(), String> {
    let bytes = serde_json::to_vec(list).map_err(|e| e.to_string())?;
    crate::api::write_private(path, &bytes)
}

pub fn load_posts() -> Vec<AnonPost> {
    posts_path().map(|p| load_posts_at(&p)).unwrap_or_default()
}

pub fn save_posts(list: &[AnonPost]) {
    if cfg!(test) {
        return;
    }
    if let Some(p) = posts_path() {
        let _ = save_posts_at(&p, list);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_gmi_loads_bundled_default_and_user_override() {
        let bundled = load_start_gmi_in(None);
        assert!(bundled.contains("# lattice"));
        let lines = parse_gmi(&bundled);
        assert!(lines.iter().any(|l| matches!(l, GmiLine::Heading(1, t) if t == "lattice")));
        assert!(lines.iter().any(|l| matches!(l, GmiLine::Link { url, .. } if url.starts_with("urb://~nisfeb/"))));
        assert!(lines.iter().any(|l| matches!(l, GmiLine::Bullet(b) if b.contains("Azimuth"))));

        // Custom start.gmi in config_dir overrides the bundled file.
        let dir = std::env::temp_dir().join(format!("lr-anon-start-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("start.gmi"), "# Custom Home\n=> urb://~zod/notes My Notes\n").unwrap();
        let custom = load_start_gmi_in(Some(&dir));
        let parsed = parse_gmi(&custom);
        assert_eq!(
            parsed,
            vec![
                GmiLine::Heading(1, "Custom Home".into()),
                GmiLine::Link { url: "urb://~zod/notes".into(), label: "My Notes".into() },
            ]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn anon_follows_prime_detect_new_pages_mark_seen_and_round_trip() {
        let mut f = AnonFollow::new("~nisfeb", "/site/lattice/");
        assert_eq!(f.folder, "/site/lattice");
        assert!(f.holds("/site/lattice/intro") && !f.holds("/site/lattice") && !f.holds("/site/lattice2/a"));

        // First check primes existing pages so they start as seen.
        let n1 = f.merge_pages(&[("/site/lattice/intro".into(), 100, "Intro".into()), ("/other/x".into(), 50, "Other".into())], 1000);
        assert_eq!(n1, 0);
        assert!(f.primed && f.latest.len() == 1);

        // New page and updated page show up as unseen.
        let n2 = f.merge_pages(
            &[
                ("/site/lattice/intro".into(), 200, "Intro".into()),
                ("/site/lattice/guide".into(), 150, "Guide".into()),
            ],
            2000,
        );
        assert_eq!(n2, 2);
        let fold = f.to_fold();
        assert_eq!((fold.host.as_str(), fold.path.as_str(), fold.new), ("~nisfeb", "/site/lattice", 2));

        // Marking seen drops the unread count.
        assert!(f.mark_seen("/site/lattice/guide"));
        assert!(!f.mark_seen("/site/lattice/guide"));
        assert_eq!(f.new_count(), 1);

        // Persistence round-trip.
        let dir = std::env::temp_dir().join(format!("lr-anon-follows-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("anon-follows.json");
        save_follows_at(&path, std::slice::from_ref(&f)).unwrap();
        assert_eq!(load_follows_at(&path), vec![f]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn comet_reply_detection_watermarks_and_persistence() {
        let our = "~doznec-sampel-palnet";
        let fc = |id: u64, parent: Option<u64>, author: &str, created: i64| crate::api::ForumComment {
            id,
            parent,
            author: author.into(),
            body: "hi".into(),
            created: created.to_string(),
            up: None,
            down: None,
        };
        let thread_comments = vec![
            fc(1, None, "~zod", 10),
            fc(2, None, our, 20),
            fc(3, Some(2), "~nec", 30),
            fc(4, Some(1), "~bus", 40),
            fc(5, Some(2), our, 50),
        ];
        // On someone else's post, only direct replies to our comment count.
        let r = forum_replies(our, "~zod", &thread_comments);
        assert_eq!(r.len(), 1);
        assert_eq!((r[0].id.as_str(), r[0].author.as_str(), r[0].at), ("3", "~nec", 30));

        // On our own post, top-level comments by others also count.
        let r_own = forum_replies(our, our, &thread_comments);
        assert_eq!(r_own.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), vec!["1", "3"]);

        // Page comments after our first comment by other authors count as replies.
        let p_comments = vec![
            ("1".into(), "~bus".into(), 5),
            ("2".into(), our.into(), 10),
            ("3".into(), "~nec".into(), 15),
            ("4".into(), our.into(), 20),
            ("5".into(), "~wes".into(), 25),
        ];
        let pr = page_replies(our, &p_comments);
        assert_eq!(pr.iter().map(|x| x.at).collect::<Vec<_>>(), vec![15, 25]);
        assert_eq!(unseen_replies(&pr, 15).len(), 1);
        assert_eq!(seen_after(&pr, 15), 25);

        // Recording and updating posts preserves seen watermark and round-trips to disk.
        let mut posts = Vec::new();
        record_post(
            &mut posts,
            AnonPost {
                kind: AnonPostKind::PageComment,
                host: "~zod".into(),
                url: "urb://~zod/notes/a".into(),
                board: None,
                post: None,
                page: Some("/notes/a".into()),
                title: "A".into(),
                at: 100,
                seen: 0,
            },
        );
        assert!(mark_post_seen(&mut posts, "urb://~zod/notes/a", 25));
        assert!(!mark_post_seen(&mut posts, "urb://~zod/notes/a", 20));
        record_post(
            &mut posts,
            AnonPost {
                kind: AnonPostKind::PageComment,
                host: "~zod".into(),
                url: "urb://~zod/notes/a".into(),
                board: None,
                post: None,
                page: Some("/notes/a".into()),
                title: String::new(),
                at: 300,
                seen: 0,
            },
        );
        assert_eq!((posts.len(), posts[0].at, posts[0].seen, posts[0].title.as_str()), (1, 100, 25, "A"));

        let dir = std::env::temp_dir().join(format!("lr-anon-posts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("anon-posts.json");
        save_posts_at(&path, &posts).unwrap();
        assert_eq!(load_posts_at(&path), posts);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

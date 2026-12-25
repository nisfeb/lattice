//! GrubberyFs: the generic FUSE filesystem, driven entirely by a Projection.
//!
//! fuser is inode-based, so we keep an ino<->path table on top of a virtual
//! tree (vpath -> entry) built once per 5s from projection.list(). Writes buffer
//! in a per-fh handle and POST once on flush (one :w = one page-save). All state
//! is behind one Mutex (fuser calls methods on &self, possibly concurrently).
//! HTTP calls happen OUTSIDE the lock so a slow save never blocks the mutex.

use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

// std in every build that ships. Only a `--cfg shuttle` lib test swaps these
// for shuttle's, so its scheduler can permute the three threads below. See
// src/sync.rs.
use crate::sync::{thread, Arc, Condvar, Mutex};

use fuser::{
    BsdFileFlags, Errno, FileAttr, FileHandle, FileType, Filesystem, FopenFlags, Generation,
    INodeNo, LockOwner, OpenAccMode, OpenFlags, RenameFlags, ReplyAttr, ReplyCreate, ReplyData,
    ReplyDirectory, ReplyEmpty, ReplyEntry, ReplyOpen, ReplyWrite, Request, TimeOrNow, WriteFlags,
};

use crate::projection::{Node, PErr, Projection};

const TTL: Duration = Duration::from_secs(1); // kernel entry/dir-attr cache
// Files get a zero attr cache so the kernel re-stats before it computes an
// O_APPEND offset from the size. Otherwise an append within TTL of a prior write
// seeks to a stale EOF and corrupts the file. Cheap: getattr is served from RAM
// and the read hot-path uses the body cache, not stat.
const FILE_TTL: Duration = Duration::from_secs(0);
const TREE_TTL: Duration = Duration::from_secs(5);
const RECENT_TTL: Duration = Duration::from_secs(10); // grace window for the recent-mutation ledger // our vtree refresh floor (watch() is a no-op, so this is the only floor)
const READ_CACHE_MAX: usize = 256 * 1024 * 1024; // body-cache ceiling. Past it, degrade to lazy read
// The largest file a handle will hold. A page body sits whole in RAM here and
// goes to the ship in one POST, so nothing real comes near it. Without a cap,
// one pwrite at a huge offset makes resize abort the daemon, and every open
// handle's unsaved buffer goes with it. Past the cap, write and truncate
// answer EFBIG.
const MAX_FILE: u64 = 64 * 1024 * 1024;
// How long a body() miss waits for the dump already in flight before it gives
// up and asks for the one page itself. A wedge-breaker, not a latency budget:
// the dump is normally back in a second or two, and the page-source it would
// otherwise send queues behind that dump anyway (lick holds its one
// connection for the whole dump, and the ship's event loop is serial on
// either transport). Waiting is what turns a `grep -r` over a refreshing tree
// into one round trip instead of one per file on the only FUSE thread.
const DUMP_WAIT: Duration = Duration::from_secs(10);
// A RELEASE whose save fails for a reason that may pass (the ship down or
// busy) tries this many times in all, waiting RELEASE_WAIT, then twice
// that, between tries. RELEASE is the last chance to save the buffer, and
// a body still unsaved after that goes to the recovery dir, never away.
const RELEASE_TRIES: u32 = 3;
const RELEASE_WAIT: Duration = Duration::from_millis(100);

#[derive(Clone, Copy, PartialEq)]
enum VKind {
    Dir,
    File,
}

#[derive(Clone)]
struct VEntry {
    kind: VKind,
    node: Option<Node>, // None for synthesized dirs / root
}

struct Handle {
    rel: String, // page rel, OR the vpath for a scratch handle
    kind: String,
    buf: Vec<u8>,
    dirty: bool,
    // Bumped by every write and truncate. commit clears dirty only if gen did
    // not move while its IO ran, so a write in that window is never dropped.
    gen: u64,
    new: bool,
    // Recreating a held page whose ship entry was kept alive while children
    // existed. The page is overwritten (not created with ?new=1), and an empty
    // body seeds "\n" so page-save accepts it.
    recreate: bool,
    scratch: bool, // an editor temp file: commit to the scratch map, never the ship
    // Opened for writing. Only such a handle may take a handle-less truncate:
    // a reader's buffer made empty and dirty would be committed by its RELEASE.
    writable: bool,
    // FLUSHed with no write since. FLUSH is sent by close(2), so this is a
    // handle whose fd has most likely been closed with its async RELEASE still
    // to come, and it must not take a handle-less truncate either.
    flushed: bool,
    // The revision of the body this handle's buffer was read from, and
    // after each save the revision that save made. The save claims it, so
    // a page that moved on since is never silently written over. None when
    // nothing says which revision it is (a lazy read, a new file).
    base: Option<u64>,
}

struct State {
    to_path: HashMap<u64, String>, // ino -> vpath ("/demo/hello.md"); 1 = "/"
    to_ino: HashMap<String, u64>,
    next_ino: u64,
    vt: HashMap<String, VEntry>, // vpath -> entry
    vt_ts: Option<Instant>,
    read_cache: HashMap<String, Vec<u8>>, // rel -> bytes
    read_cache_bytes: usize,              // running total, for the READ_CACHE_MAX ceiling
    warm: bool,                           // a dump has landed at least once
    refresh_pending: bool,                // a background refresh is already in flight
    // the beacon watch stream is currently open. While it is, "TREE_TTL
    // elapsed" is not evidence of change — the stream would have said so —
    // and the elapsed-time dump is skipped. The moment it drops, the clock
    // is the floor again, exactly as when there is no stream at all.
    watch_live: bool,
    write_gen: u64,                       // bumped on every mutation. Guards stale dump swaps
    // The page-dump token of the snapshot now installed, sent back as
    // `?since=` so the next dump only carries the bodies that changed. Moves
    // only in apply_swap, i.e. only when that snapshot really landed: a token
    // for a discarded swap would vouch for bodies this cache never got.
    since: Option<String>,
    // The change token (beacon-rev) read just BEFORE the installed
    // snapshot's dump. A clock-driven refresh compares against it and skips
    // the dump when nothing has moved. Read before, not after: a change in
    // between then costs one redundant dump, where reading after would mark
    // a change the snapshot never saw as already seen.
    beacon_seen: Option<String>,
    // rel -> the rev of the cached body, for exactly the bodies that arrived
    // in a dump answer. Anything cached any other way (a save, a lazy read, a
    // rename) is untagged, and an untagged body is never kept across a swap,
    // because nothing says which revision it is.
    body_rev: HashMap<String, u64>,
    // Cached bodies an external change may have outdated. A read treats one
    // as a miss. It stays in the cache only so the next swap can keep it if
    // the server says its page did not change, instead of re-downloading it.
    stale: HashSet<String>,
    handles: HashMap<u64, Handle>,        // fh -> handle
    next_fh: u64,
    // rel -> the rev of a cached body that did not come from a dump: the
    // rev the ship answered for the mount's own save, or the one a lazy
    // read was served at. Cleared with that body. Only a claim for the
    // next writer: unlike body_rev, it never decides what a swap keeps.
    claim_rev: HashMap<String, u64>,
    scratch: HashMap<String, Vec<u8>>, // vpath -> bytes for ephemeral editor temp files
    // vpath -> (when, alive). The ship acks a save before a BRAND-NEW page is
    // visible to page-dump, so a snapshot taken in that window lacks it (and,
    // symmetrically, may still carry a just-deleted one). Swaps consult this
    // ledger. Within RECENT_TTL a snapshot can't evict a created entry or
    // resurrect a deleted one. Entries age out. Steady state is empty.
    recent: HashMap<String, (Instant, bool)>,
    // Pages whose own file was unlinked while pages were under them, by rel.
    // An older ship's delete of a page takes everything under it, so it is
    // not sent then: the file leaves the listing, and the page's delete goes
    // once nothing is under it (`release_held`), or with its folder's rmdir.
    // `rm -r` of the folder so works in whatever order it meets the files.
    held: HashSet<String>,
    // vpath -> (when, prior base rev) for a page just backed up by rename
    // (page -> page~). The editor creates `vpath` immediately after while the
    // page still exists on the ship, so create() uses new=false with this base.
    backed_up: HashMap<String, (Instant, Option<u64>)>,
    // Page-backed directories whose ship entry already vanished with their last
    // file (in unlink or release_held). Hidden from readdir immediately, but
    // kept lookup-able briefly so a slow `rm -r` past the 1s dentry TTL can
    // still rmdir them without ENOENT.
    ghost_dirs: HashMap<String, Instant>,
}

pub struct GrubberyFs {
    proj: Arc<dyn Projection>,
    st: Arc<Mutex<State>>,
    // Signalled every time a background refresh ends (swapped, discarded,
    // failed or skipped), which is when refresh_pending goes false. body()
    // waits on it rather than racing that dump with a page-source of its own.
    swapped: Arc<Condvar>,
    // Held while deletes of held pages, or a write over one, are on the wire.
    // The FUSE thread and a background refresh both send those deletes: two
    // at once sent one twice, and one sent beside a save of the same page
    // took what was just saved. Always taken before `st`, never under it.
    releasing: Arc<Mutex<()>>,
    uid: u32,
    gid: u32,
    // where a buffer the ship would not take goes on RELEASE (see recover)
    recovery: PathBuf,
    // the first wait between RELEASE tries (RELEASE_WAIT; tests use zero)
    retry_wait: Duration,
}

/// The default recovery dir: $LATTICE_FS_RECOVERY, else
/// $XDG_DATA_HOME/lattice-fs/recovery, else ~/.local/share/lattice-fs/recovery.
pub fn default_recovery_dir() -> PathBuf {
    let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    if let Some(d) = env("LATTICE_FS_RECOVERY") {
        return d;
    }
    let data = env("XDG_DATA_HOME")
        .or_else(|| env("HOME").map(|h| h.join(".local/share")))
        .unwrap_or_else(std::env::temp_dir);
    data.join("lattice-fs").join("recovery")
}

impl GrubberyFs {
    pub fn new(proj: Arc<dyn Projection>) -> Self {
        let mut to_path = HashMap::new();
        let mut to_ino = HashMap::new();
        to_path.insert(1u64, "/".to_string());
        to_ino.insert("/".to_string(), 1u64);
        let st = Arc::new(Mutex::new(State {
            to_path,
            to_ino,
            next_ino: 2,
            vt: HashMap::new(),
            vt_ts: None,
            read_cache: HashMap::new(),
            read_cache_bytes: 0,
            warm: false,
            refresh_pending: false,
            watch_live: false,
            write_gen: 0,
            since: None,
            beacon_seen: None,
            body_rev: HashMap::new(),
            stale: HashSet::new(),
            handles: HashMap::new(),
            next_fh: 1,
            claim_rev: HashMap::new(),
            scratch: HashMap::new(),
            recent: HashMap::new(),
            held: HashSet::new(),
            backed_up: HashMap::new(),
            ghost_dirs: HashMap::new(),
        }));
        // watch thread: invalidate on external change, and track the stream's
        // own health. While it is up the core trusts it over the TTL clock
        // (see ensure_fresh), so Up/Down are as load-bearing as Changed.
        // Up ALSO invalidates: bumps during the gap before the stream opened
        // are unseen, and one extra dump per (re)connect is the price of
        // never serving a gap-stale tree. Hold a Weak ref so dropping the mount
        // frees State and its body cache immediately even if watch is idle.
        let wst = Arc::downgrade(&st);
        let wproj = proj.clone();
        thread::spawn(move || {
            let on_event = move |ev: crate::transport::WatchEvent| {
                use crate::transport::WatchEvent as W;
                let Some(st) = wst.upgrade() else {
                    return;
                };
                if let Ok(mut s) = st.lock() {
                    match ev {
                        W::Down => s.watch_live = false,
                        W::Up | W::Changed => {
                            if ev == W::Up {
                                s.watch_live = true;
                            }
                            invalidate(&mut s);
                        }
                    }
                };
            };
            wproj.watch(&on_event);
        });
        // warm thread: one page-dump seeds the whole vtree + every body up front,
        // so grep/cat run from RAM. Async. new() returns immediately. If a FUSE op
        // beats it, ensure_fresh() cold-blocks on the same one dump (not N reads).
        // Generation-guarded: if that cold path won AND a write already landed, this
        // (older) snapshot must not swap in and resurrect the pre-write body.
        let west = st.clone();
        let wproj2 = proj.clone();
        thread::spawn(move || {
            let (start_gen, since) = {
                let s = west.lock().unwrap();
                (s.write_gen, s.since.clone())
            };
            // probed here too, so the first clock-driven refresh after mount
            // has a token to compare against instead of one redundant dump
            let beacon = wproj2.change_token();
            if let Ok(snap) = snapshot(&*wproj2, since.as_deref(), beacon) {
                let mut s = west.lock().unwrap();
                if s.write_gen == start_gen {
                    apply_swap(&mut s, snap);
                }
            }
        });
        GrubberyFs {
            proj,
            st,
            swapped: Arc::new(Condvar::new()),
            releasing: Arc::new(Mutex::new(())),
            uid: unsafe { libc::getuid() },
            gid: unsafe { libc::getgid() },
            recovery: default_recovery_dir(),
            retry_wait: RELEASE_WAIT,
        }
    }

    /// Put buffers the ship would not take somewhere other than
    /// default_recovery_dir().
    pub fn with_recovery_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.recovery = dir.into();
        self
    }

    /// Freshness on the FUSE path WITHOUT blocking it. Cold start (nothing warm
    /// yet) blocks once on a single dump so the first op isn't empty. Steady state
    /// serves the current (possibly stale) vtree and kicks a background dump when
    /// past TREE_TTL, coalesced by refresh_pending. The background swap is
    /// discarded if a write moved write_gen while the dump was in flight. Else a
    /// stale snapshot would resurrect an edited body or a just-deleted entry.
    ///
    /// A refresh only the clock asked for asks the server's change token
    /// first, and skips the dump when it still matches the one read before
    /// the installed snapshot. That is the lick case all the time (it has no
    /// change stream) and Eyre's whenever its stream is down: either way the
    /// steady state is one tiny request per TREE_TTL, not a page-dump holding
    /// lick's only connection while a save waits behind it.
    fn ensure_fresh(&self) {
        if !self.st.lock().unwrap().warm {
            return self.refresh_blocking();
        }
        let go = {
            let mut s = self.st.lock().unwrap();
            // vt_ts = None is a KNOWN change (a write landed or the watch
            // said so) — always refresh. Mere age only counts while no live
            // stream is standing guard; with one up, silence means nothing
            // changed, and re-dumping on a clock costs the ship ~2.5s of
            // serial event-loop time per anything-touches-the-mount.
            let stale = match s.vt_ts {
                None => true,
                Some(t) => !s.watch_live && t.elapsed() > TREE_TTL,
            };
            if stale && !s.refresh_pending {
                s.refresh_pending = true;
                // Some(true): only the clock asked. Some(false): a known change
                Some(s.vt_ts.is_some())
            } else {
                None
            }
        };
        let Some(by_clock) = go else {
            return; // serve the current vtree, zero network on the FUSE path
        };
        let st = self.st.clone();
        let proj = self.proj.clone();
        let swapped = self.swapped.clone();
        let releasing = self.releasing.clone();
        struct RefreshGuard {
            st: Arc<Mutex<State>>,
            swapped: Arc<Condvar>,
            armed: bool,
        }
        impl Drop for RefreshGuard {
            fn drop(&mut self) {
                if self.armed {
                    if let Ok(mut s) = self.st.lock() {
                        s.refresh_pending = false;
                    }
                    self.swapped.notify_all();
                }
            }
        }
        thread::spawn(move || {
            let mut guard = RefreshGuard {
                st: st.clone(),
                swapped: swapped.clone(),
                armed: true,
            };
            let (start_gen, since, seen) = {
                let s = st.lock().unwrap();
                (s.write_gen, s.since.clone(), s.beacon_seen.clone())
            };
            let beacon = proj.change_token();
            let built = if by_clock && beacon.is_some() && beacon == seen {
                None // nothing has moved since the installed snapshot
            } else {
                Some(snapshot(&*proj, since.as_deref(), beacon))
            };
            let mut s = st.lock().unwrap();
            s.refresh_pending = false;
            guard.armed = false;
            let mut release_after = false;
            match built {
                // The tree is current: restart the clock instead of
                // re-dumping, unless something invalidated it meanwhile. A
                // write or a watch event sets vt_ts = None, and so does the
                // backup rename WITHOUT moving write_gen, so vt_ts itself is
                // the test, not the generation.
                None => {
                    if s.vt_ts.is_some() {
                        s.vt_ts = Some(Instant::now());
                    }
                }
                Some(Ok(snap)) => {
                    if s.write_gen == start_gen {
                        apply_swap(&mut s, snap);
                        release_after = !free_held(&s).is_empty();
                    }
                }
                Some(Err(_)) => {}
            }
            drop(s);
            // every way out of here has cleared refresh_pending, so every way
            // out wakes a body() that is waiting on this refresh
            swapped.notify_all();
            if release_after {
                release_held_with(&releasing, &st, &*proj);
            }
        });
    }

    /// Cold path only: block until the first dump lands (mount just came up). No-op
    /// if the warm thread already won the race.
    ///
    /// Generation-guarded exactly like the background swap. This path can have
    /// two callers inside it at once (nothing is warm yet, so every FUSE op
    /// takes it), and a write needs no warm tree to succeed, so the snapshot
    /// this dump is carrying can be older than the state it is about to
    /// replace. Swapping it in unguarded silently rolls a completed save back
    /// to its pre-write body. Retry rather than give up on a mismatch: this is
    /// the path that makes the first `ls` after mount non-empty, and returning
    /// still-cold serves an empty tree. Bounded, so a save storm can't spin.
    fn refresh_blocking(&self) {
        for _ in 0..3 {
            let (start_gen, since) = {
                let s = self.st.lock().unwrap();
                if s.warm {
                    return;
                }
                (s.write_gen, s.since.clone())
            };
            let beacon = self.proj.change_token();
            let Ok(snap) = snapshot(&*self.proj, since.as_deref(), beacon) else { return };
            let mut s = self.st.lock().unwrap();
            // another cold dump landed while ours was on the wire. It passed
            // this same guard, so it is at least as new as ours: leave it.
            if s.warm {
                return;
            }
            if s.write_gen == start_gen {
                apply_swap(&mut s, snap);
                return;
            }
        }
    }

    /// Read-through body cache. Fetches OUTSIDE the lock. After a warm dump every
    /// rel is already present, so this fetch only fires for a page created since
    /// the last dump. Skip-past-cap: always serve the bytes, but stop caching once
    /// past READ_CACHE_MAX so an oversized tree degrades to lazy read, never OOMs.
    ///
    /// A body marked stale (an external change since it was cached) is a miss.
    /// A miss while a background dump is in flight waits for that dump, bounded
    /// by DUMP_WAIT, because the dump is about to install this very body (or
    /// confirm the cached one) and asking for it separately only queues one
    /// more round trip behind it. Only what the dump didn't bring is fetched.
    #[cfg(test)]
    fn body(&self, rel: &str) -> Result<Vec<u8>, PErr> {
        self.body_at(rel).map(|(b, _)| b)
    }

    /// body(), with the revision of the bytes served when the cache knows
    /// it (read under the same lock as the bytes, so the two always agree).
    fn body_at(&self, rel: &str) -> Result<(Vec<u8>, Option<u64>), PErr> {
        let start_gen = {
            let deadline = Instant::now() + DUMP_WAIT;
            let mut s = self.st.lock().unwrap();
            loop {
                if !s.stale.contains(rel) {
                    if let Some(b) = s.read_cache.get(rel) {
                        let rev = s.body_rev.get(rel).or_else(|| s.claim_rev.get(rel)).copied();
                        return Ok((b.clone(), rev));
                    }
                }
                let left = deadline.saturating_duration_since(Instant::now());
                if !s.refresh_pending || left.is_zero() {
                    break s.write_gen;
                }
                s = self.swapped.wait_timeout(s, left).unwrap().0;
            }
        };
        self.fetch_body_at_gen(rel, start_gen)
    }

    /// Fetch `rel` directly from the projection, caching only if no write or
    /// invalidation moved `write_gen` while the read was in flight.
    fn fetch_body_at_gen(&self, rel: &str, start_gen: u64) -> Result<(Vec<u8>, Option<u64>), PErr> {
        let (data, rev) = self.proj.read_at(rel)?;
        let mut s = self.st.lock().unwrap();
        if s.write_gen == start_gen {
            // what just came off the wire supersedes a stale copy, unless a swap
            // already settled that copy while we were out
            if s.stale.contains(rel) {
                s.cache_take(rel);
            }
            // re-check under the lock. A concurrent body() for the same rel may have
            // fetched and inserted while we were on the wire. Inserting again would
            // double-count the bytes and slowly rot the cap accounting.
            if !s.read_cache.contains_key(rel)
                && s.read_cache_bytes + rel.len() + data.len() <= READ_CACHE_MAX
            {
                s.cache_put(rel, data.clone());
                if let Some(r) = rev {
                    s.claim_rev.insert(rel.to_string(), r);
                }
            }
        }
        Ok((data, rev))
    }

    /// body_at() for a writable open or write-prep path: bypasses the dump
    /// cache when the projection requires a fresh `read_at` (for example a
    /// link page whose owner revision comes only from `page-source`).
    fn body_for_write(&self, rel: &str) -> Result<(Vec<u8>, Option<u64>), PErr> {
        if self.proj.needs_read_for_write(rel) {
            let start_gen = self.st.lock().unwrap().write_gen;
            return self.fetch_body_at_gen(rel, start_gen);
        }
        self.body_at(rel)
    }

    /// SETATTR's size: truncate (or extend) ino to `sz`.
    fn truncate(&self, ino: u64, sz: u64, fh: Option<u64>) -> Result<(), i32> {
        if sz > MAX_FILE {
            return Err(libc::EFBIG);
        }
        let mut s = self.st.lock().unwrap();
        let path = path_of(&s, ino).ok_or(libc::ENOENT)?;
        let scratch = is_scratch(leaf_of(&path), |ext| self.proj.kind_for_ext(ext));
        // 1) explicit fh -> truncate that buffer, if it was opened for
        //    writing. A read-only handle never takes a truncate: its RELEASE
        //    would save it.
        let mut target = fh.filter(|f| s.handles.get(f).is_some_and(|h| h.writable));
        // 2) an open WRITABLE handle for this file's rel: the kernel's
        //    SETATTR for O_TRUNC never carries the fh, and an editor may
        //    truncate by path. Never a read-only handle: RELEASE is async,
        //    so a reader that already closed can still be in the table,
        //    and its buffer made empty and dirty would be committed over
        //    the save that follows. The same goes for a writer already
        //    flushed by its close(2). The newest writer is the O_TRUNC opener.
        //
        //    A scratch file is matched by its own vpath, the rel its
        //    handles carry. rel_kind_of strips `foo.md~` to the page `foo`,
        //    so asking it here made truncating a backup empty the page
        //    open beside it, and the page's close then saved the emptiness.
        if target.is_none() {
            let rel = if scratch { path.clone() } else { self.rel_kind_of(&s, &path).0 };
            target = s
                .handles
                .iter()
                .filter(|(_, h)| h.scratch == scratch && h.rel == rel && h.writable && !h.flushed)
                .map(|(&fh, _)| fh)
                .max();
        }
        if let Some(h) = target.and_then(|f| s.handles.get_mut(&f)) {
            h.buf.resize(sz as usize, 0);
            h.dirty = true;
            h.gen += 1;
            return Ok(());
        }
        // 3) no writer: truncate(2) on a path. A scratch file's bytes are
        //    the scratch map itself. A page's truncated body goes to the
        //    ship now, so truncate(2) returns only once it has landed (or
        //    with the ship's refusal). It used to wait for the next open of
        //    the file, any open, so a backup tool reading the file days
        //    later was what saved it empty, over whatever was there by then.
        if scratch {
            if let Some(b) = s.scratch.get_mut(&path) {
                b.resize(sz as usize, 0);
            }
            return Ok(());
        }
        match s.vt.get(&path) {
            Some(VEntry { kind: VKind::File, node: Some(n) }) if n.readonly => {
                return Err(libc::EACCES)
            }
            Some(VEntry { kind: VKind::File, .. }) => {}
            Some(_) => return Err(libc::EISDIR),
            None => return Err(libc::ENOENT),
        }
        let (rel, kind) = self.rel_kind_of(&s, &path);
        drop(s);
        let (mut buf, base) = self.body_for_write(&rel).map_err(|e| e.errno)?;
        if buf.len() as u64 == sz {
            return Ok(());
        }
        buf.resize(sz as usize, 0);
        self.save(&rel, &kind, &buf, false, base).map(|_| ()).map_err(|e| e.errno)
    }

    /// OPEN: a handle on ino, its buffer the page's current body.
    fn open_fh(&self, ino: u64, writable: bool) -> Result<u64, i32> {
        // scratch file: serve its bytes from the in-memory map, never the ship.
        {
            let mut s = self.st.lock().unwrap();
            let path = path_of(&s, ino).ok_or(libc::ENOENT)?;
            if is_scratch(leaf_of(&path), |ext| self.proj.kind_for_ext(ext)) {
                let buf = s.scratch.get(&path).cloned().unwrap_or_default();
                let fh = s.next_fh;
                s.next_fh += 1;
                s.handles.insert(
                    fh,
                    Handle {
                        rel: path,
                        kind: String::new(),
                        buf,
                        dirty: false,
                        gen: 0,
                        new: false,
                        recreate: false,
                        scratch: true,
                        writable,
                        flushed: false,
                        base: None,
                    },
                );
                return Ok(fh);
            }
        }
        let (rel, kind) = {
            let s = self.st.lock().unwrap();
            let path = path_of(&s, ino).ok_or(libc::ENOENT)?;
            match s.vt.get(&path) {
                Some(VEntry { kind: VKind::File, .. }) => {}
                Some(_) => return Err(libc::EISDIR),
                None => return Err(libc::ENOENT),
            }
            self.rel_kind_of(&s, &path)
        };
        let (buf, base) = if writable {
            self.body_for_write(&rel).map_err(|e| e.errno)?
        } else {
            self.body_at(&rel).map_err(|e| e.errno)?
        };
        let mut s = self.st.lock().unwrap();
        let fh = s.next_fh;
        s.next_fh += 1;
        let h = Handle {
            rel,
            kind,
            buf,
            dirty: false,
            gen: 0,
            new: false,
            recreate: false,
            scratch: false,
            writable,
            flushed: false,
            base,
        };
        s.handles.insert(fh, h);
        Ok(fh)
    }

    /// Whether the page behind the file at `path` has anything under it
    /// besides that file. A ship before the page-only delete takes every page
    /// and folder under a name it deletes, and the mount cannot tell such a
    /// ship from a newer one (both report version 146, and no route says
    /// which delete it has), so a file's unlink, or a rename that would carry
    /// the pages under it, is never sent for such a page. Editor temp files
    /// are the mount's own and are not counted.
    fn holds_others(&self, s: &State, path: &str) -> bool {
        let (rel, _) = self.rel_kind_of(s, path);
        let under = format!("/{rel}/");
        s.vt.keys().any(|k| k.starts_with(&under) && k != path && !s.scratch.contains_key(k))
    }

    /// Ask the ship directly whether any node exists under `rel/`, matching
    /// `release_held`'s invariant before sending a destructive delete or move
    /// of a file.
    fn ship_holds_others(&self, rel: &str) -> Result<bool, PErr> {
        let on_ship = self.proj.list()?;
        let under = format!("{rel}/");
        Ok(on_ship.iter().any(|n| n.rel.starts_with(&under)))
    }

    /// Sends the delete of each held page with nothing under it now.
    fn release_held(&self) {
        release_held_with(&self.releasing, &self.st, &*self.proj);
    }

    /// FS vpath -> (projection rel, kind). Strips the extension; maps a
    /// page-with-children body file (<dir>/<leaf>.<ext>) back to the parent rel.
    fn rel_kind_of(&self, s: &State, path: &str) -> (String, String) {
        let p = path.trim_start_matches('/');
        let (parent, leaf) = match p.rfind('/') {
            Some(i) => (&p[..i], &p[i + 1..]),
            None => ("", p),
        };
        let (stem, ext) = match leaf.rfind('.') {
            Some(i) => (&leaf[..i], &leaf[i + 1..]),
            None => (leaf, ""),
        };
        let kind = if ext.is_empty() {
            "hoon".to_string()
        } else {
            self.proj.kind_for_ext(ext)
        };
        // An existing file in the vtree already knows its exact projection rel
        // (for example a child page `a/a` inside a pure folder `a` keeps rel
        // `a/a`, while page `a` with children keeps rel `a`).
        if let Some(VEntry { kind: VKind::File, node: Some(n) }) = s.vt.get(path) {
            return (n.rel.clone(), kind);
        }
        if !parent.is_empty() {
            let parent_leaf = parent.rsplit('/').next().unwrap();
            if stem == parent_leaf {
                let parent_vpath = format!("/{parent}");
                if let Some(VEntry { kind: VKind::Dir, node }) = s.vt.get(&parent_vpath) {
                    let is_page = node.as_ref().is_some_and(|n| n.is_page);
                    let under = format!("{parent_vpath}/");
                    let has_children =
                        s.vt.keys().any(|k| k.starts_with(&under) && !s.scratch.contains_key(k));
                    if is_page || has_children {
                        return (parent.to_string(), kind);
                    }
                }
            }
        }
        let rel = if parent.is_empty() {
            stem.to_string()
        } else {
            format!("{}/{}", parent, stem)
        };
        (rel, kind)
    }

    fn mk_attr(&self, ino: u64, e: &VEntry, size_override: Option<u64>) -> FileAttr {
        let now = SystemTime::now();
        match e.kind {
            VKind::Dir => {
                let mtime = e.node.as_ref().map(|n| to_systime(n.mtime)).unwrap_or(now);
                dir_attr(ino, mtime, self.uid, self.gid)
            }
            VKind::File => {
                let n = e.node.as_ref().unwrap();
                let size = size_override.unwrap_or(n.size);
                file_attr(ino, size, to_systime(n.mtime), n.readonly, self.uid, self.gid)
            }
        }
    }

    /// The attr and TTL for one vpath, or the errno to reply with. The one place
    /// lookup and getattr agree on scratch shadowing, on the live-buffer size
    /// override, and on the zero FILE_TTL that keeps an O_APPEND offset off a
    /// stale size. `ino` comes from the caller: getattr answers about the inode
    /// the kernel asked for, lookup passes None and mints one for the name it
    /// resolved, which happens only once that name is known to exist so a miss
    /// never grows the ino tables.
    fn attr_for(
        &self,
        s: &mut State,
        path: &str,
        ino: Option<u64>,
    ) -> Result<(FileAttr, Duration), i32> {
        // scratch file: it lives in the map, not the vtree.
        if is_scratch(leaf_of(path), |ext| self.proj.kind_for_ext(ext)) {
            let sz = s.scratch.get(path).ok_or(libc::ENOENT)?.len() as u64;
            let ino = ino.unwrap_or_else(|| ino_for(s, path));
            return Ok((
                file_attr(ino, sz, SystemTime::now(), false, self.uid, self.gid),
                FILE_TTL,
            ));
        }
        let Some(e) = s.vt.get(path).cloned() else {
            // A page-backed directory whose ship entry already vanished with
            // its last file stays lookup-able briefly with zero TTL so a slow
            // `rm -r` past the 1s dentry TTL can still rmdir it without ENOENT.
            if s.ghost_dirs.get(path).is_some_and(|t| t.elapsed() < RECENT_TTL) {
                let ino = ino.unwrap_or_else(|| ino_for(s, path));
                return Ok((dir_attr(ino, SystemTime::now(), self.uid, self.gid), FILE_TTL));
            }
            return Err(libc::ENOENT);
        };
        let ino = ino.unwrap_or_else(|| ino_for(s, path));
        let (ov, ttl) = if e.kind == VKind::File {
            let (rel, _) = self.rel_kind_of(s, path);
            (open_size(s, &rel), FILE_TTL)
        } else {
            (None, TTL)
        };
        Ok((self.mk_attr(ino, &e, ov), ttl))
    }

    /// Commit an fh's buffer through the projection (one POST), then invalidate.
    ///
    /// The save claims the revision the buffer was read from. A store that
    /// refuses it as a conflict (EEXIST: a link whose owner moved on, or a
    /// create onto a name that now exists) gets the buffer as a sibling
    /// conflict copy instead, and the handle is clean once that copy is
    /// saved. The writer is still told EEXIST: the page itself is not what
    /// it wrote.
    fn commit(&self, fh: u64) -> Result<(), PErr> {
        let (rel, kind, buf, new, recreate, scratch, gen, base) = {
            let s = self.st.lock().unwrap();
            match s.handles.get(&fh) {
                Some(h) if h.dirty => (
                    h.rel.clone(),
                    h.kind.clone(),
                    h.buf.clone(),
                    h.new,
                    h.recreate,
                    h.scratch,
                    h.gen,
                    h.base,
                ),
                _ => return Ok(()),
            }
        };
        // scratch handle: persist to the in-memory map, never the ship. rel is
        // the vpath for a scratch handle.
        if scratch {
            let mut s = self.st.lock().unwrap();
            // Only into an entry that is still there. An unlink while the file
            // was open removed it, and inserting here brought the file back
            // at the close, listed again for the life of the mount.
            if let Some(v) = s.scratch.get_mut(&rel) {
                *v = buf;
            }
            if let Some(h) = s.handles.get_mut(&fh) {
                h.dirty = h.gen != gen;
                h.new = false;
            }
            return Ok(());
        }
        // Recreating a held page as empty overwrites the existing ship page
        // (create=false), so seed "\n" here just like page-save create does.
        let payload: &[u8] = if recreate && buf.is_empty() { b"\n" } else { &buf };
        // a delete of the held page already on the wire lands first, and then
        // there is no page to write over: this save makes it
        let _pass = recreate.then(|| self.releasing.lock().unwrap());
        let new = new || (recreate && !self.st.lock().unwrap().held.contains(&rel));
        match self.save(&rel, &kind, payload, new, base) {
            Ok(rev) => {
                let mut s = self.st.lock().unwrap();
                if let Some(h) = s.handles.get_mut(&fh) {
                    h.dirty = h.gen != gen;
                    h.new = false;
                    h.recreate = false;
                    h.base = rev;
                }
                Ok(())
            }
            Err(e) if e.errno == libc::EEXIST => {
                let copy = conflict_name(&rel);
                if self.proj.write_based(&copy, &kind, &buf, true, None).is_ok() {
                    crate::say!(
                        "lattice-fs: the ship refused the save of {rel} as a conflict ({}). \
                         Your text is kept as the page {copy}",
                        e.msg
                    );
                    let mut s = self.st.lock().unwrap();
                    if let Some(h) = s.handles.get_mut(&fh) {
                        h.dirty = h.gen != gen;
                    }
                    s.vt_ts = None;
                    s.write_gen += 1;
                }
                Err(e)
            }
            Err(e) => Err(e),
        }
    }

    /// One save of a page through the projection, claiming `base`, and its
    /// bytes republished as the page's content. Answers the rev it made.
    fn save(
        &self,
        rel: &str,
        kind: &str,
        buf: &[u8],
        create: bool,
        base: Option<u64>,
    ) -> Result<Option<u64>, PErr> {
        let rev = self
            .proj
            .write_based(rel, kind, buf, create, base)
            .map_err(|e| self.moved_away(e))?;
        let mut s = self.st.lock().unwrap();
        // A landed save over a held page un-holds it.
        s.held.remove(rel);
        publish(&mut s, rel, buf);
        if let Some(r) = rev {
            s.claim_rev.insert(rel.to_string(), r);
        }
        Ok(rev)
    }

    /// RELEASE: the last chance to save fh's buffer. A failure that may
    /// pass (the ship down or busy) is tried again with a short backoff.
    /// A buffer still unsaved after that is written to the recovery dir and
    /// logged, never dropped with the handle.
    fn release_fh(&self, fh: u64) -> Result<(), PErr> {
        let mut r = self.commit(fh);
        let mut wait = self.retry_wait;
        for _ in 1..RELEASE_TRIES {
            match &r {
                Err(e) if transient(e.errno) && self.dirty(fh) => {
                    thread::sleep(wait);
                    wait *= 2;
                    r = self.commit(fh);
                }
                _ => break,
            }
        }
        let h = {
            let mut s = self.st.lock().unwrap();
            let h = s.handles.remove(&fh);
            // If recreating a held page never landed on the ship, remove the
            // optimistic file entry so the page stays cleanly hidden and held.
            if let (Err(_), Some(ref h)) = (&r, &h) {
                if h.recreate && s.held.contains(&h.rel) {
                    let rel = h.rel.clone();
                    s.vt.retain(|_, e| {
                        !(e.kind == VKind::File && e.node.as_ref().is_some_and(|n| n.rel == rel))
                    });
                }
            }
            h
        };
        if let (Err(e), Some(h)) = (&r, h) {
            if h.dirty {
                self.recover(&h, e);
            }
        }
        r
    }

    fn dirty(&self, fh: u64) -> bool {
        self.st.lock().unwrap().handles.get(&fh).is_some_and(|h| h.dirty)
    }

    /// A buffer the ship would not take, written to the recovery dir as
    /// `<rel with / as %2F>.<unix ms>-<n>.<ext>`, owner-only, and logged.
    fn recover(&self, h: &Handle, why: &PErr) {
        let leaf = format!(
            "{}.{}.{}",
            h.rel.trim_start_matches('/').replace('%', "%25").replace('/', "%2F"),
            unique_stamp(),
            if h.scratch { "scratch" } else { self.proj.ext_for_kind(&h.kind) }
        );
        let path = self.recovery.join(leaf);
        let r = (|| -> std::io::Result<()> {
            use std::io::Write;
            use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
            std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&self.recovery)?;
            let mut f = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&path)?;
            f.write_all(&h.buf)?;
            f.sync_all()
        })();
        match r {
            Ok(()) => crate::say!(
                "lattice-fs: could not save {} ({}). Your text is kept at {}",
                h.rel,
                why.msg,
                path.display()
            ),
            Err(io) => crate::say!(
                "lattice-fs: could not save {} ({}), and could not keep it at {} ({io}). \
                 {} bytes are lost",
                h.rel,
                why.msg,
                path.display(),
                h.buf.len()
            ),
        }
    }

    /// A write the ship refused because its page moved (the projection
    /// answers ENOENT, or EBUSY while the move runs): the listing that
    /// offered the old path is stale, so it is listed again now, and a
    /// sync client looking next sees where the page went.
    fn moved_away(&self, e: PErr) -> PErr {
        if e.errno == libc::ENOENT || e.errno == libc::EBUSY {
            invalidate(&mut self.st.lock().unwrap());
        }
        e
    }

    /// Atomic save: temp -> real page. Promote the scratch bytes. Create
    /// only when the destination doesn't exist. An atomic save ONTO an
    /// existing page is an overwrite (create=true would 409 on lattice /
    /// EROFS on generic, failing every VS Code-style save).
    ///
    /// The temp stays in the scratch map until the ship accepts the write.
    /// A failed write leaves the editor's bytes where they were, so the save
    /// can be retried instead of lost.
    fn promote(
        &self,
        src_path: &str,
        dst_path: &str,
        dst_rel: &str,
        dst_kind: &str,
    ) -> Result<(), PErr> {
        // a delete of a held page already on the wire lands before this
        let _pass = self.releasing.lock().unwrap();
        let (v, open_fh, was_held, base, dst_exists) = {
            let s = self.st.lock().unwrap();
            // a held page's file is hidden from the listing, but the page is on the ship
            let dst_exists = s.vt.contains_key(dst_path) || s.held.contains(dst_rel);
            match s.vt.get(dst_path) {
                Some(VEntry { kind: VKind::File, node: Some(n) }) if n.readonly => {
                    return Err(PErr::new(libc::EACCES, "rename: destination is read-only"));
                }
                Some(VEntry { kind: VKind::Dir, .. }) => {
                    return Err(PErr::new(libc::EISDIR, "rename: destination is a directory"));
                }
                _ => {}
            }
            // If the editor renamed the temp before closing its fd, take the
            // open handle's latest dirty buffer instead of the stale scratch map.
            let open = s
                .handles
                .iter()
                .filter(|(_, h)| h.scratch && h.rel == src_path && h.dirty)
                .max_by_key(|(&fh, _)| fh)
                .map(|(&fh, h)| (fh, h.gen, h.buf.clone()));
            let (v, open_fh) = match open {
                Some((fh, gen, buf)) => (buf, Some((fh, gen))),
                None => {
                    let buf = s
                        .scratch
                        .get(src_path)
                        .cloned()
                        .ok_or_else(|| PErr::new(libc::ENOENT, "rename: no such temp"))?;
                    (buf, None)
                }
            };
            let was_held = s.held.contains(dst_rel);
            let base = if dst_exists && !was_held {
                s.claim_rev
                    .get(dst_rel)
                    .or_else(|| s.body_rev.get(dst_rel))
                    .or_else(|| {
                        s.vt.get(dst_path)
                            .and_then(|e| e.node.as_ref())
                            .and_then(|n| n.rev.as_ref())
                    })
                    .copied()
            } else {
                None
            };
            (v, open_fh, was_held, base, dst_exists)
        };
        let payload: &[u8] = if was_held && v.is_empty() { b"\n" } else { &v };
        let rev = self
            .proj
            .write_based(dst_rel, dst_kind, payload, !dst_exists, base)
            .map_err(|e| self.moved_away(e))?;
        let mut s = self.st.lock().unwrap();
        // written over a held page, it is no longer held
        s.held.remove(dst_rel);
        // the temp no longer exists under its old name
        s.scratch.remove(src_path);
        s.vt.remove(src_path);
        s.ghost_dirs.remove(dst_path);
        if let Some((fh, gen)) = open_fh {
            if let Some(h) = s.handles.get_mut(&fh) {
                h.dirty = h.gen != gen;
                h.new = false;
                h.recreate = false;
                h.scratch = false;
                h.rel = dst_rel.to_string();
                h.kind = dst_kind.to_string();
                h.base = rev;
            }
        }
        s.recent.insert(dst_path.to_string(), (Instant::now(), true));
        // an atomic save may CREATE the page. Seed an optimistic
        // entry, as create() does, so the file the editor just
        // wrote is stat-able before the re-dump lands.
        s.vt.entry(dst_path.to_string()).or_insert_with(|| VEntry {
            kind: VKind::File,
            node: Some(Node {
                rel: dst_rel.to_string(),
                is_dir: false,
                is_page: true,
                kind: dst_kind.to_string(),
                size: 0,
                mtime: now_secs(),
                readonly: false,
                rev: None,
            }),
        });
        // and the promoted bytes ARE that page now
        publish(&mut s, dst_rel, payload);
        if let Some(r) = rev {
            s.claim_rev.insert(dst_rel.to_string(), r);
        }
        remap_ino(&mut s, src_path, dst_path);
        Ok(())
    }

    /// Backup-by-rename: page -> temp name. Snapshot the page's current body
    /// into the scratch map and KEEP the page (the editor rewrites it next).
    /// Never delete it, so there is no data-loss window. A body we cannot
    /// read fails the rename. An empty backup would look like a good one.
    fn backup(&self, src_path: &str, dst_path: &str, src_rel: &str) -> Result<(), PErr> {
        let (v, rev) = self.body_for_write(src_rel)?;
        let mut s = self.st.lock().unwrap();
        let base = rev.or_else(|| {
            s.claim_rev
                .get(src_rel)
                .or_else(|| s.body_rev.get(src_rel))
                .copied()
        });
        s.backed_up.retain(|_, (t, _)| t.elapsed() < RECENT_TTL);
        s.backed_up.insert(src_path.to_string(), (Instant::now(), base));
        s.scratch.insert(dst_path.to_string(), v);
        // the page stays. Refresh so the new content lands
        s.vt_ts = None;
        remap_ino(&mut s, src_path, dst_path);
        Ok(())
    }
}

impl Drop for GrubberyFs {
    fn drop(&mut self) {
        self.proj.quiesce(Duration::from_secs(2));
    }
}

/// Whether a held page has nothing left under it and no active writer.
fn is_free_held(s: &State, rel: &str) -> bool {
    let under = format!("/{rel}/");
    s.held.contains(rel)
        && !s.vt.keys().any(|k| k.starts_with(&under) && !s.scratch.contains_key(k))
        && !s.handles.values().any(|h| !h.scratch && h.rel == rel && h.writable)
}

fn free_held(s: &State) -> Vec<String> {
    s.held.iter().filter(|rel| is_free_held(s, rel)).cloned().collect()
}

/// Sends the delete of each held page with nothing under it now: on any
/// ship that takes the page alone. One the ship refuses stays held, and is
/// tried again at the next change. The folder of its name goes with it.
/// A delete that frees the page above it is followed by that page's, so
/// the pass repeats until it releases nothing.
///
/// The delete is sent later than the unlink that held it, and a ship before
/// the page-only delete takes everything under a name it deletes. So
/// the ship is asked what is under the page just before, not the mount's
/// last listing, and a page with anything under it stays held.
fn release_held_with(releasing: &Mutex<()>, st: &Mutex<State>, proj: &dyn Projection) {
    let _pass = releasing.lock().unwrap();
    loop {
        let free = free_held(&st.lock().unwrap());
        if free.is_empty() {
            return;
        }
        // a ship that cannot be asked is not sent a delete that could take a page
        let Ok(on_ship) = proj.list() else { return };
        let mut released = false;
        for rel in free {
            let under = format!("{rel}/");
            if on_ship.iter().any(|n| n.rel.starts_with(&under)) {
                continue;
            }
            // it may have been written again while the ship was asked
            if !is_free_held(&st.lock().unwrap(), &rel) {
                continue;
            }
            if proj.delete(&rel).is_ok() {
                let mut s = st.lock().unwrap();
                s.held.remove(&rel);
                s.cache_take(&rel);
                let dir = format!("/{rel}");
                let under = format!("{dir}/");
                // its folder went with it, and the page above may be free now.
                // Not when the page is being made again: that file is in it.
                if !s.vt.keys().any(|k| k.starts_with(&under) && !s.scratch.contains_key(k)) {
                    s.mutated(&dir, false);
                    s.vt.remove(&dir);
                    s.ghost_dirs.insert(dir, Instant::now());
                }
                released = true;
            }
        }
        if !released {
            return;
        }
    }
}

/// The bytes just accepted by the ship ARE the page's content now. Republish
/// them locally instead of waiting for the async re-dump:
///
///  - the vt node's size, because stat would otherwise report the pre-write
///    size (create() seeds 0) and the kernel computes an O_APPEND offset from
///    it. An append right after a write would land at the wrong offset and
///    overwrite instead of append;
///  - write_gen, so an in-flight dump swap can't undo this write;
///  - the body cache, installed rather than evicted, so a read inside the
///    ship's brief post-save window never sees stale bytes (and a post-write
///    read skips the round trip entirely).
///
/// Every path that persists bytes has to do this. Doing it on the ordinary
/// flush but not on an editor's atomic-save rename left that save one refresh
/// behind: the file read back as its PREVIOUS content.
fn publish(s: &mut State, rel: &str, buf: &[u8]) {
    let n = buf.len() as u64;
    let mt = now_secs();
    for e in s.vt.values_mut() {
        if e.kind == VKind::File {
            if let Some(node) = e.node.as_mut() {
                if node.rel == rel {
                    node.size = n;
                    node.mtime = mt;
                }
            }
        }
    }
    s.vt_ts = None;
    s.write_gen += 1;
    s.cache_put(rel, buf.to_vec());
}

/// The one place a cached body and its byte total move together. The map and
/// the total are separate args so apply_swap can use it on its local pair too.
/// Getting this arithmetic wrong anywhere rots the READ_CACHE_MAX accounting
/// silently: an over-count stops the cache filling, an under-count uncaps it.
fn cache_put(cache: &mut HashMap<String, Vec<u8>>, total: &mut usize, rel: &str, bytes: Vec<u8>) {
    let new_len = bytes.len();
    match cache.insert(rel.to_string(), bytes) {
        // the key is already counted. Only the body's bytes move
        Some(old) => *total = total.saturating_sub(old.len()) + new_len,
        None => *total += rel.len() + new_len,
    }
}

/// Take a cached body out, discounting its bytes. Counterpart to cache_put.
fn cache_take(cache: &mut HashMap<String, Vec<u8>>, total: &mut usize, rel: &str) -> Option<Vec<u8>> {
    let b = cache.remove(rel)?;
    *total = total.saturating_sub(rel.len() + b.len());
    Some(b)
}

impl State {
    /// A mutation the ship accepted: note it in the recent-mutation ledger
    /// (`live`: the path exists now) so a stale dump can't undo it, and mark
    /// the tree stale and any in-flight dump swap outdated.
    fn mutated(&mut self, path: &str, live: bool) {
        self.recent.insert(path.to_string(), (Instant::now(), live));
        self.vt_ts = None;
        self.write_gen += 1;
    }

    /// Cache a body, keeping read_cache_bytes exact. Callers hold the state
    /// behind a mutex guard, which cannot be split into two field borrows.
    ///
    /// The bytes are current (a save, a fresh read), so not stale, and of no
    /// revision a dump vouched for, so untagged: only apply_swap tags a body.
    fn cache_put(&mut self, rel: &str, bytes: Vec<u8>) {
        cache_put(&mut self.read_cache, &mut self.read_cache_bytes, rel, bytes);
        self.stale.remove(rel);
        self.body_rev.remove(rel);
        self.claim_rev.remove(rel);
    }

    /// Take a body back out, keeping read_cache_bytes exact.
    fn cache_take(&mut self, rel: &str) -> Option<Vec<u8>> {
        self.stale.remove(rel);
        self.body_rev.remove(rel);
        self.claim_rev.remove(rel);
        cache_take(&mut self.read_cache, &mut self.read_cache_bytes, rel)
    }

    /// A rename the ship accepted: the source's cached body now belongs to
    /// the destination. Only a fresh one is carried. A stale body (an
    /// external edit since it was cached) put back as fresh served the
    /// pre-edit bytes under the new name, and a save through it overwrote
    /// the edit. Whatever the destination had cached goes either way: it is
    /// the page that used to have that name, not the one that has it now.
    fn carry_body(&mut self, src_rel: &str, dst_rel: &str) {
        let fresh = !self.stale.contains(src_rel);
        let rev = self.claim_rev.get(src_rel).or_else(|| self.body_rev.get(src_rel)).copied();
        let body = self.cache_take(src_rel);
        self.cache_take(dst_rel);
        if let (true, Some(b)) = (fresh, body) {
            self.cache_put(dst_rel, b);
            if let Some(r) = rev {
                self.claim_rev.insert(dst_rel.to_string(), r);
            }
        }
    }
}

/// An external change happened (the watch stream said so, or reconnected
/// after a gap it could not see into). Invalidate the tree, and any dump
/// already IN FLIGHT: its snapshot may predate the edit, and the swap guard
/// only checks write_gen. Without the bump that stale swap lands, resets
/// vt_ts, and (watch_live silencing the TTL clock) the mount serves the
/// pre-edit tree until the next bump, potentially hours on a quiet ship.
///
/// Cached bodies are marked stale, not dropped. A read already treats a
/// stale body as a miss, so nothing pre-edit is served, but the next swap
/// can keep every one whose page the server says did not change, rather
/// than downloading the whole tree again because one page moved.
fn invalidate(s: &mut State) {
    s.write_gen += 1;
    s.vt_ts = None;
    let State { read_cache, stale, .. } = s;
    stale.extend(read_cache.keys().cloned());
}

// ---------- free helpers ----------

/// Editor scratch/temp files that must NEVER map onto a page. A backup like
/// `foo.md~` otherwise resolves (last-dot strip) to page `foo`, so removing the
/// backup deletes the page, the sidecar data-loss bug. Rule: a known page
/// extension, or no extension (a bare hoon page), is a real file. Anything
/// else (an unknown extension, or a trailing `~`) is an editor temp, handled
/// ephemerally in the FUSE layer and never sent to the ship. Covers vim/emacs
/// backups (`foo.md~`), swap files (`.foo.md.swp`), and atomic-save temps.
///
/// "Known" is asked of the projection's own kind_for_ext, not hand-copied
/// here: this file used to carry a third copy of the extension list (the
/// vault KMAP and the projection's tables were the first two to drift), and
/// it went stale silently when tex support landed in kind_for_ext, so every
/// .tex open through the mount hit the empty scratch map and every .tex save
/// through it was accepted and never reached the ship. kind_for_ext answers
/// "hoon" for any extension it doesn't recognize, on purpose, so a brand-new
/// file dropped into the mount still lands somewhere. That's also the
/// real answer for a literal `.hoon` page, so a bare "hoon" extension is
/// checked directly rather than through the closure, which has no way to
/// tell "recognized as hoon" apart from "fell through to hoon".
///
/// The extension is matched without case. `Notes.MD` is a real md page, not
/// scratch, so its bytes reach the ship instead of being lost on unmount.
///
/// Two names with no extension are scratch too: vim's probe file `4913` (any
/// all-digit name), and an emacs autosave like `#notes#`. Without this rule
/// both became bare hoon pages on the ship.
fn is_scratch(name: &str, kind_for: impl Fn(&str) -> String) -> bool {
    // macOS AppleDouble sidecars (`._*`) and Finder metadata (`.DS_Store`)
    // carry binary bytes and must never become pages even when their names
    // end in a recognized page extension like `._test.md`.
    if name.starts_with("._")
        || name == ".DS_Store"
        || name.ends_with('~')
        || is_probe_or_autosave(name)
    {
        return true;
    }
    match name.rsplit_once('.') {
        Some((_, ext)) if ext.eq_ignore_ascii_case("hoon") => false,
        Some((_, ext)) => kind_for(&ext.to_ascii_lowercase()) == "hoon",
        None => false,
    }
}

/// vim's write probe (`4913`, any all-digit name) and an emacs autosave
/// (`#name#`). Both are names an editor makes and then throws away.
fn is_probe_or_autosave(name: &str) -> bool {
    let digits = !name.is_empty() && name.bytes().all(|b| b.is_ascii_digit());
    let autosave = name.len() >= 2 && name.starts_with('#') && name.ends_with('#');
    digits || autosave
}

/// Whether a name looks like a file an editor or a download tool makes for
/// itself and throws away. Only these may live in the scratch map.
///
/// is_scratch says a name will not reach the ship. That is right for an
/// editor temp. It is wrong for a real file with an extension we do not know,
/// like `data.xyz`: that one would sit in RAM and be gone on unmount, with no
/// error. So create and rename refuse a scratch name that is not on this
/// list, and the user sees the failure at once.
///
/// The list: a trailing `~` (vim, emacs, VS Code backups); a leading `.`
/// (vim swap files, emacs `.#lock`, gedit `.goutputstream-*`, VS Code
/// `.name.ext.tmp`); `#name#` (emacs autosave); an all-digit name (vim's
/// `4913` probe); a `.tmp.` anywhere in the name; and the temp extensions
/// below.
fn is_editor_temp(name: &str) -> bool {
    const TEMP_EXTS: [&str; 8] = ["swp", "swx", "swo", "tmp", "bak", "orig", "part", "crdownload"];
    let lower = name.to_ascii_lowercase();
    if lower.ends_with('~') || lower.starts_with('.') || is_probe_or_autosave(&lower) {
        return true;
    }
    if lower.contains(".tmp.") {
        return true;
    }
    match lower.rsplit_once('.') {
        Some((_, ext)) => TEMP_EXTS.contains(&ext),
        None => false,
    }
}

/// A name create or rename must refuse: it would be scratch, so it never
/// reaches the ship, but it is not an editor temp, so nobody expects it to
/// vanish. EINVAL tells the caller now, instead of losing the file later.
fn refuse_as_scratch(name: &str, kind_for: impl Fn(&str) -> String) -> bool {
    is_scratch(name, kind_for) && !is_editor_temp(name)
}

/// One editor-save pattern, named once, so the three cases a rename involving a
/// scratch name can take are classified in a single place. A rename between two
/// real page names is not an editor pattern and is not one of these.
enum EditorMove {
    WithinScratch, // temp -> temp
    Promote,       // temp -> page (atomic save)
    Backup,        // page -> temp (backup by rename)
}

impl EditorMove {
    fn of(src_scratch: bool, dst_scratch: bool) -> Option<EditorMove> {
        match (src_scratch, dst_scratch) {
            (true, true) => Some(EditorMove::WithinScratch),
            (true, false) => Some(EditorMove::Promote),
            (false, true) => Some(EditorMove::Backup),
            (false, false) => None,
        }
    }
}

/// The leaf (filename) of a vpath.
fn leaf_of(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The parent vpath of a vpath: "/a/b" -> "/a", "/a" -> "/". Counterpart to
/// leaf_of. readdir needs it for "..", for the vtree scan and for the scratch
/// scan, which all have to apply the same rule.
fn parent_of(vpath: &str) -> &str {
    match vpath.rfind('/') {
        Some(0) | None => "/",
        Some(i) => &vpath[..i],
    }
}

fn err(e: i32) -> Errno {
    Errno::from_i32(e)
}

/// A save failure that may pass by itself: the ship unreachable or slow
/// (EIO, ETIMEDOUT, EAGAIN), or a folder move under way (EBUSY). A refusal
/// (EEXIST, ENOENT, EACCES, EINVAL...) answers the same on every try.
fn transient(errno: i32) -> bool {
    matches!(errno, libc::EIO | libc::ETIMEDOUT | libc::EAGAIN | libc::EBUSY)
}

/// The sibling page a conflicting save is kept as: `<rel>.conflict-<stamp>`.
fn conflict_name(rel: &str) -> String {
    format!("{rel}.conflict-{}", unique_stamp())
}

/// `<unix ms>-<n>`, with n counting up for the life of the process, so two
/// copies kept in the same millisecond never share a name.
fn unique_stamp() -> String {
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!("{}-{n}", now_millis())
}

fn now_millis() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)
}

/// A name from the kernel as a page name segment. Names are UTF-8: one that
/// is not is refused (EILSEQ), never turned into U+FFFD, which would make
/// two different names the same page. And NFC: macOS and some input methods
/// hand over `é` decomposed (e + U+0301), which otherwise names a second
/// page that looks exactly like the first.
fn fs_name(name: &OsStr) -> Result<String, i32> {
    let s = name.to_str().ok_or(libc::EILSEQ)?;
    Ok(icu_normalizer::ComposingNormalizerBorrowed::new_nfc().normalize(s).into_owned())
}

fn join(parent: &str, name: &str) -> String {
    if parent == "/" {
        format!("/{}", name)
    } else {
        format!("{}/{}", parent, name)
    }
}

fn ino_for(s: &mut State, path: &str) -> u64 {
    if let Some(&i) = s.to_ino.get(path) {
        return i;
    }
    let i = s.next_ino;
    s.next_ino += 1;
    s.to_ino.insert(path.to_string(), i);
    s.to_path.insert(i, path.to_string());
    i
}

/// The vpath an inode names, or None when the kernel handed back an ino we
/// never minted. Every FUSE entry point starts here, and a miss is always
/// ENOENT: a stale dentry the kernel still remembers, or a remap that lost it.
/// The minting counterpart is ino_for.
fn path_of(s: &State, ino: u64) -> Option<String> {
    s.to_path.get(&ino).cloned()
}

fn to_systime(secs: i64) -> SystemTime {
    if secs <= 0 {
        SystemTime::now()
    } else {
        UNIX_EPOCH + Duration::from_secs(secs as u64)
    }
}

pub(crate) fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

// An open handle's buffer is the authoritative current content (loaded fresh via
// body() at open, or truncated/written since). Report its length regardless of
// the dirty flag. The vtree node's size can lag a write (the re-dump is async), so
// an append that opened right after a write would otherwise seek to a stale offset
// and corrupt the file.
//
// With several handles open, the one that answers is the one whose buffer is
// going to the ship: a dirty one first, then a live writer, then the newest.
// `find` over the HashMap picked one at random, so a reader left open beside
// a writer made stat flip between the two lengths, and an append could seek
// to the reader's.
//
// A handle that is closed (flushed) with nothing unsaved does not answer.
// Its RELEASE can come late, after a newer writer's, and its buffer is from
// before that save, whose size `publish` has put on the node.
fn open_size(s: &State, rel: &str) -> Option<u64> {
    s.handles
        .iter()
        .filter(|(_, h)| h.rel == rel && (h.dirty || !h.flushed))
        .max_by_key(|(&fh, h)| (h.dirty, h.writable && !h.flushed, fh))
        .map(|(_, h)| h.buf.len() as u64)
}

fn dir_attr(ino: u64, mtime: SystemTime, uid: u32, gid: u32) -> FileAttr {
    let now = SystemTime::now();
    FileAttr {
        ino: INodeNo(ino),
        size: 0,
        blocks: 0,
        atime: now,
        mtime,
        ctime: mtime,
        crtime: mtime,
        kind: FileType::Directory,
        perm: 0o755,
        nlink: 2,
        uid,
        gid,
        rdev: 0,
        blksize: 4096,
        flags: 0,
    }
}

fn file_attr(ino: u64, size: u64, mtime: SystemTime, readonly: bool, uid: u32, gid: u32) -> FileAttr {
    let now = SystemTime::now();
    FileAttr {
        ino: INodeNo(ino),
        size,
        blocks: size.div_ceil(512),
        atime: now,
        mtime,
        ctime: mtime,
        crtime: mtime,
        kind: FileType::RegularFile,
        perm: if readonly { 0o444 } else { 0o644 },
        nlink: 1,
        uid,
        gid,
        rdev: 0,
        blksize: 4096,
        flags: 0,
    }
}

/// Cap a warm dump's bodies at `limit` bytes so a large tree can't OOM the
/// client. Keep bodies until the running total would exceed the cap, drop the
/// rest (body() lazily fetches those on demand). Deterministic across runs by
/// caching smallest-first, so the cache holds as many whole files as fit.
fn cap_bodies(bodies: HashMap<String, Vec<u8>>, limit: usize) -> (HashMap<String, Vec<u8>>, usize) {
    let mut entries: Vec<(String, Vec<u8>)> = bodies.into_iter().collect();
    entries.sort_by_key(|(k, b)| (k.len() + b.len(), k.clone()));
    let mut out = HashMap::new();
    let mut bytes = 0usize;
    for (k, b) in entries {
        let add = k.len() + b.len();
        if bytes + add > limit {
            continue;
        }
        bytes += add;
        out.insert(k, b);
    }
    (out, bytes)
}

/// One refresh's network half, built OUTSIDE the lock: the new tree, the
/// bodies the answer inlined (already capped), and the two tokens it came with.
struct Snapshot {
    vt: HashMap<String, VEntry>,
    cache: HashMap<String, Vec<u8>>,
    bytes: usize,
    since: Option<String>,  // the dump's own token. None from an old ship
    beacon: Option<String>, // the change token read just before the dump
}

/// Dump (incrementally when `since` is set and the server can) and build the
/// snapshot. The one copy of this for all three swappers: the warm thread,
/// the cold path and the background refresh.
fn snapshot(
    proj: &dyn Projection,
    since: Option<&str>,
    beacon: Option<String>,
) -> Result<Snapshot, PErr> {
    let ((nodes, bodies), since) = proj.dump_since(since)?;
    let vt = build_vt(&nodes, |k| proj.ext_for_kind(k));
    let (cache, bytes) = cap_bodies(bodies, READ_CACHE_MAX);
    Ok(Snapshot { vt, cache, bytes, since, beacon })
}

/// Install a freshly-dumped snapshot, as a MERGE, not a blind replace.
///
/// Bodies first. Every body the answer inlined is tagged with its node's rev.
/// When the answer carried a `since` token, a page it listed WITHOUT a body
/// is one the server says has not changed since the last dump, so the body
/// cached for it is kept, but only if that body is tagged with exactly the
/// rev the node carries now. Anything else (a different rev, an untagged
/// body from a save or a lazy read, nothing cached) is dropped and read on
/// demand, the same as an oversized page the server never inlines. An answer
/// with no token (an old ship) keeps nothing, which is exactly the old
/// whole-replace behaviour. The old cache is consumed, not copied: a kept
/// body moves across, so a refresh never holds the tree's bodies twice.
///
/// Then the recent-mutation ledger overrides the snapshot both ways. A
/// just-created entry the (lagging) snapshot lacks is carried forward from
/// the old vt, with its cached body. A just-deleted one it still carries is
/// stripped.
fn apply_swap(s: &mut State, snap: Snapshot) {
    let Snapshot { mut vt, mut cache, mut bytes, since, beacon } = snap;
    let mut old = std::mem::take(&mut s.read_cache);
    let old_rev = std::mem::take(&mut s.body_rev);
    let mut old_claim = std::mem::take(&mut s.claim_rev);
    let mut body_rev = HashMap::new();
    let mut claim_rev = HashMap::new();
    for e in vt.values_mut() {
        if e.kind != VKind::File {
            continue;
        }
        let Some(n) = e.node.as_mut() else { continue };
        let Some(r) = n.rev else { continue };
        if cache.contains_key(&n.rel) {
            body_rev.insert(n.rel.clone(), r);
        } else if since.is_some() && old_rev.get(&n.rel) == Some(&r) {
            if let Some(b) = old.remove(&n.rel) {
                if bytes + n.rel.len() + b.len() <= READ_CACHE_MAX {
                    // the same rev is the same bytes, but st_size is derived
                    // from the bytes served wherever we have them (see
                    // parse_dump), so a read can never short-read
                    n.size = b.len() as u64;
                    cache_put(&mut cache, &mut bytes, &n.rel, b);
                    body_rev.insert(n.rel.clone(), r);
                }
            }
        }
    }
    s.recent.retain(|_, (t, _)| t.elapsed() < RECENT_TTL);
    for (path, (_, alive)) in &s.recent {
        if *alive {
            if !vt.contains_key(path) {
                if let Some(e) = s.vt.get(path) {
                    vt.insert(path.clone(), e.clone());
                }
            }
            // carry the cached body when the snapshot has none for this rel.
            // The old cache holds the exact bytes of the recent write.
            if let Some(rel) = vt.get(path).and_then(|e| e.node.as_ref()).map(|n| n.rel.clone()) {
                if !cache.contains_key(&rel) {
                    if let Some(b) = old.remove(&rel) {
                        cache_put(&mut cache, &mut bytes, &rel, b);
                        if let Some(r) = old_claim.remove(&rel) {
                            claim_rev.insert(rel, r);
                        }
                    }
                }
            }
        } else if let Some(gone) = vt.remove(path) {
            if let Some(n) = gone.node {
                cache_take(&mut cache, &mut bytes, &n.rel);
                body_rev.remove(&n.rel);
                claim_rev.remove(&n.rel);
                // If a lagging snapshot still listed a page-only-deleted file
                // `<dir>/<leaf>.<ext>`, keep its parent dir as a pure folder.
                if gone.kind == VKind::File {
                    let dir = format!("/{}", n.rel);
                    if path.rsplit_once('/').is_some_and(|(d, _)| d == dir) {
                        if let Some(VEntry { kind: VKind::Dir, node: Some(dn) }) = vt.get_mut(&dir)
                        {
                            if dn.rel == n.rel && dn.is_page {
                                demote_to_pure_dir(dn);
                            }
                        }
                    }
                }
            }
        }
    }
    // a held page's file stays out of the listing until its delete is sent.
    // Only a real page (VKind::File) keeps an entry in s.held; a pure folder
    // with the same rel needs no page delete.
    s.held.retain(|rel| {
        vt.values().any(|e| e.kind == VKind::File && e.node.as_ref().is_some_and(|n| n.rel == *rel))
    });
    let active_writers: HashSet<String> = s
        .handles
        .values()
        .filter(|h| !h.scratch && h.writable)
        .map(|h| h.rel.clone())
        .collect();
    vt.retain(|_, e| {
        !(e.kind == VKind::File
            && e.node
                .as_ref()
                .is_some_and(|n| s.held.contains(&n.rel) && !active_writers.contains(&n.rel)))
    });
    s.backed_up.retain(|_, (t, _)| t.elapsed() < RECENT_TTL);
    let mut expired_ghosts = Vec::new();
    s.ghost_dirs.retain(|p, t| {
        if vt.contains_key(p) {
            return false;
        }
        if t.elapsed() < RECENT_TTL {
            true
        } else {
            expired_ghosts.push(p.clone());
            false
        }
    });
    for p in expired_ghosts {
        s.to_ino.remove(&p);
    }
    s.vt = vt;
    s.vt_ts = Some(Instant::now());
    s.read_cache = cache;
    s.read_cache_bytes = bytes;
    s.body_rev = body_rev;
    s.claim_rev = claim_rev;
    // every body cached now is as of this snapshot (or is our own recent write)
    s.stale.clear();
    s.since = since;
    s.beacon_seen = beacon;
    s.warm = true;
}

/// Turn a page-with-children directory node into a pure folder node once its
/// own page body has been removed via page-only delete.
fn demote_to_pure_dir(n: &mut Node) {
    n.is_dir = true;
    n.is_page = false;
    n.kind.clear();
    n.size = 0;
    n.readonly = false;
    n.rev = None;
}

/// Build the virtual tree from a node list (port of the Python _build). A rel
/// that is also some other rel's parent becomes a DIRECTORY whose own body is
/// exposed as <dir>/<leaf>.<ext>; that is why "demo" shows up as a directory
/// holding "demo.md". Every other page is <rel>.<ext>, and missing intermediate
/// segments are synthesized as node-less dirs. rel_kind_of inverts this.
fn build_vt(nodes: &[Node], ext_for: impl Fn(&str) -> &'static str) -> HashMap<String, VEntry> {
    let parents: HashSet<&str> = nodes
        .iter()
        .filter_map(|n| n.rel.rfind('/').map(|i| &n.rel[..i]))
        .collect();
    let mut vt: HashMap<String, VEntry> = HashMap::new();
    vt.insert("/".to_string(), VEntry { kind: VKind::Dir, node: None });
    for n in nodes {
        if n.rel.is_empty() {
            continue;
        }
        let segs: Vec<&str> = n.rel.split('/').collect();
        for i in 1..segs.len() {
            let d = format!("/{}", segs[..i].join("/"));
            vt.entry(d).or_insert(VEntry { kind: VKind::Dir, node: None });
        }
        if n.is_dir {
            vt.insert(format!("/{}", n.rel), VEntry { kind: VKind::Dir, node: Some(n.clone()) });
        } else if parents.contains(n.rel.as_str()) {
            // page-with-children: a dir whose own body is <dir>/<leaf>.<ext>
            vt.insert(format!("/{}", n.rel), VEntry { kind: VKind::Dir, node: Some(n.clone()) });
            let leaf = n.rel.rsplit('/').next().unwrap();
            vt.insert(
                format!("/{}/{}.{}", n.rel, leaf, ext_for(&n.kind)),
                VEntry { kind: VKind::File, node: Some(n.clone()) },
            );
        } else {
            vt.insert(
                format!("/{}.{}", n.rel, ext_for(&n.kind)),
                VEntry { kind: VKind::File, node: Some(n.clone()) },
            );
        }
    }
    vt
}

impl GrubberyFs {
    fn create_in(
        &self,
        parent: u64,
        name: &str,
    ) -> Result<(FileAttr, Duration, u64), i32> {
        self.ensure_fresh();
        let mut s = self.st.lock().unwrap();
        let parent_path = path_of(&s, parent).ok_or(libc::ENOENT)?;
        let path = join(&parent_path, name);
        // an unknown extension that is not an editor temp would live only in
        // RAM and be lost on unmount. Refuse it here instead.
        if refuse_as_scratch(name, |ext| self.proj.kind_for_ext(ext)) {
            return Err(libc::EINVAL);
        }
        // editor temp file: keep it entirely in the FUSE layer (never a page).
        if is_scratch(name, |ext| self.proj.kind_for_ext(ext)) {
            let ino = ino_for(&mut s, &path);
            s.scratch.entry(path.clone()).or_default();
            let fh = s.next_fh;
            s.next_fh += 1;
            s.handles.insert(
                fh,
                Handle {
                    rel: path,
                    kind: String::new(),
                    buf: Vec::new(),
                    dirty: true,
                    gen: 0,
                    new: true,
                    recreate: false,
                    scratch: true,
                    writable: true,
                    flushed: false,
                    base: None,
                },
            );
            let attr = file_attr(ino, 0, SystemTime::now(), false, self.uid, self.gid);
            return Ok((attr, FILE_TTL, fh));
        }
        match s.vt.get(&path) {
            Some(VEntry { kind: VKind::File, node: Some(n) }) if n.readonly => {
                return Err(libc::EACCES);
            }
            Some(VEntry { kind: VKind::Dir, .. }) => return Err(libc::EISDIR),
            _ => {}
        }
        s.backed_up.retain(|_, (t, _)| t.elapsed() < RECENT_TTL);
        let backed = s.backed_up.remove(&path);
        let exists = s.vt.contains_key(&path);
        let (rel, kind) = self.rel_kind_of(&s, &path);
        // Keep a held page in s.held until its save actually lands on the ship,
        // so a failed create or early refresh never resurrects the old body.
        let held = s.held.contains(&rel);
        // A page that still exists in s.vt (for example right after backup())
        // is overwritten rather than created with ?new=1, preserving its base.
        let new = !held && !exists && backed.is_none();
        let base = if !new && !held {
            backed
                .and_then(|(_, r)| r)
                .or_else(|| s.claim_rev.get(&rel).or_else(|| s.body_rev.get(&rel)).copied())
        } else {
            None
        };
        s.ghost_dirs.remove(&path);
        let ino = ino_for(&mut s, &path);
        let fh = s.next_fh;
        s.next_fh += 1;
        s.handles.insert(
            fh,
            Handle {
                rel: rel.clone(),
                kind: kind.clone(),
                buf: Vec::new(),
                dirty: true,
                gen: 0,
                new,
                recreate: held,
                scratch: false,
                writable: true,
                flushed: false,
                base,
            },
        );
        s.recent.insert(path.clone(), (Instant::now(), true));
        // optimistic vt entry so getattr/lookup work before the flush
        s.vt.entry(path).or_insert_with(|| VEntry {
            kind: VKind::File,
            node: Some(Node {
                rel,
                is_dir: false,
                is_page: true,
                kind,
                size: 0,
                mtime: now_secs(),
                readonly: false,
                rev: None,
            }),
        });
        let attr = file_attr(ino, 0, SystemTime::now(), false, self.uid, self.gid);
        Ok((attr, FILE_TTL, fh))
    }

    fn mkdir_in(&self, parent: u64, name: &str) -> Result<FileAttr, i32> {
        let parent_path = path_of(&self.st.lock().unwrap(), parent).ok_or(libc::ENOENT)?;
        let path = join(&parent_path, name);
        let rel = path.trim_start_matches('/').to_string();
        self.proj.mkdir(&rel).map_err(|e| e.errno)?;
        let mut s = self.st.lock().unwrap();
        s.ghost_dirs.remove(&path);
        let ino = ino_for(&mut s, &path);
        s.mutated(&path, true);
        s.vt.insert(path, VEntry { kind: VKind::Dir, node: None });
        Ok(dir_attr(ino, SystemTime::now(), self.uid, self.gid))
    }

    fn unlink_in(&self, parent: u64, name: &str) -> Result<(), i32> {
        let page_only = self.proj.page_only_delete();
        let (path, rel, had_others) = {
            let mut s = self.st.lock().unwrap();
            let parent_path = path_of(&s, parent).ok_or(libc::ENOENT)?;
            let path = join(&parent_path, name);
            // scratch file: drop it from the FUSE layer only. NEVER proj.delete,
            // which (via the last-dot strip) would delete the page it shadows.
            if is_scratch(name, |ext| self.proj.kind_for_ext(ext)) {
                s.scratch.remove(&path);
                s.vt.remove(&path);
                s.to_ino.remove(&path);
                return Ok(());
            }
            let (rel, _) = self.rel_kind_of(&s, &path);
            let had_others = self.holds_others(&s, &path);
            // rm of one file must never take other pages with it. On a ship
            // without page-only delete, the page is held: its file leaves the
            // listing now, and its delete goes once nothing is under it. So
            // `rm -r` of its folder works whichever side of its own file the
            // pages under it sort. On a ship with page-only delete, send the
            // delete right away since descendant pages stay intact.
            if had_others && !page_only {
                s.held.insert(rel.clone());
                s.vt.remove(&path);
                s.to_ino.remove(&path);
                s.cache_take(&rel);
                return Ok(());
            }
            (path, rel, had_others)
        };
        // Match release_held's invariant on legacy ships: ask the ship before a
        // destructive delete so a child created remotely cannot be wiped silently.
        if !page_only && self.ship_holds_others(&rel).map_err(|e| e.errno)? {
            let mut s = self.st.lock().unwrap();
            s.held.insert(rel.clone());
            s.vt.remove(&path);
            s.to_ino.remove(&path);
            s.cache_take(&rel);
            s.vt_ts = None;
            return Ok(());
        }
        self.proj.delete(&rel).map_err(|e| e.errno)?;
        {
            let mut s = self.st.lock().unwrap();
            s.mutated(&path, false);
            s.vt.remove(&path);
            s.to_ino.remove(&path);
            // a page made again under this name must not read as this one
            s.cache_take(&rel);
            // Check whether `path` was the page's own file inside the folder of
            // its name (`/<rel>/<leaf>.<ext>`).
            let own_dir = path
                .rsplit_once('/')
                .map(|(d, _)| d.to_string())
                .filter(|d| *d == format!("/{rel}"));
            if let Some(dir) = own_dir {
                let under = format!("/{rel}/");
                let still_has_others = s
                    .vt
                    .keys()
                    .any(|k| k.starts_with(&under) && !s.scratch.contains_key(k));
                if had_others || still_has_others {
                    // Page-only delete kept descendant pages intact, leaving
                    // this directory as a pure folder.
                    if let Some(VEntry { kind: VKind::Dir, node: Some(n) }) = s.vt.get_mut(&dir) {
                        demote_to_pure_dir(n);
                    }
                } else {
                    // Nothing was under it, so the folder went with the page
                    // and its rmdir has nothing left to send.
                    s.mutated(&dir, false);
                    s.vt.remove(&dir);
                    s.ghost_dirs.insert(dir, Instant::now());
                }
            }
        }
        self.release_held();
        Ok(())
    }

    fn rmdir_in(&self, parent: u64, name: &str) -> Result<(), i32> {
        let path = {
            let s = self.st.lock().unwrap();
            let parent_path = path_of(&s, parent).ok_or(libc::ENOENT)?;
            join(&parent_path, name)
        };
        // POSIX: a non-empty directory is ENOTEMPTY. Without this, rmdir of a
        // populated lattice folder would pass straight to page-del and take the
        // whole subtree with it (rm -r still works because it empties, then rmdirs).
        //
        // A background pass may be sending the delete of this folder's page.
        // Wait for it, and the check below finds the folder gone.
        let pass = self.releasing.lock().unwrap();
        {
            let mut s = self.st.lock().unwrap();
            let prefix = format!("{path}/");
            if s.vt.keys().any(|k| k.starts_with(&prefix))
                || s.scratch.keys().any(|k| k.starts_with(&prefix))
            {
                return Err(libc::ENOTEMPTY);
            }
            // a folder whose page this mount deleted a moment ago, with the
            // last thing under it: it is gone already. A second delete could
            // take a page another client has made at that name since.
            let gone_recently = s.ghost_dirs.remove(&path).is_some()
                || s.recent.get(&path).is_some_and(|(t, alive)| !alive && t.elapsed() < RECENT_TTL);
            if gone_recently {
                s.vt.remove(&path);
                s.to_ino.remove(&path);
                drop(s);
                drop(pass);
                self.release_held();
                return Ok(());
            }
        }
        let rel = path.trim_start_matches('/').to_string();
        self.proj.delete(&rel).map_err(|e| e.errno)?;
        {
            let mut s = self.st.lock().unwrap();
            s.mutated(&path, false);
            s.vt.remove(&path);
            s.to_ino.remove(&path);
            // a page held for this folder went with it
            s.held.remove(&rel);
            s.ghost_dirs.remove(&path);
        }
        drop(pass);
        self.release_held();
        Ok(())
    }

    fn rename_in(
        &self,
        parent: u64,
        name: &str,
        newparent: u64,
        newname: &str,
        flags: RenameFlags,
    ) -> Result<(), i32> {
        #[cfg(target_os = "linux")]
        if flags.intersects(RenameFlags::RENAME_EXCHANGE | RenameFlags::RENAME_WHITEOUT) {
            return Err(libc::EINVAL);
        }
        #[cfg(target_os = "linux")]
        let noreplace = flags.contains(RenameFlags::RENAME_NOREPLACE);
        #[cfg(not(target_os = "linux"))]
        let noreplace = {
            let _ = flags;
            false
        };
        let (src_path, dst_path, src_is_dir) = {
            let s = self.st.lock().unwrap();
            let pp = path_of(&s, parent).ok_or(libc::ENOENT)?;
            let npp = path_of(&s, newparent).ok_or(libc::ENOENT)?;
            let src_path = join(&pp, name);
            let dst_path = join(&npp, newname);
            if noreplace && (s.vt.contains_key(&dst_path) || s.scratch.contains_key(&dst_path)) {
                return Err(libc::EEXIST);
            }
            let src_is_dir = s.vt.get(&src_path).is_some_and(|e| e.kind == VKind::Dir);
            (src_path, dst_path, src_is_dir)
        };
        if src_path == dst_path {
            return Ok(());
        }
        // Directory rename: bypass scratch classification and EditorMove,
        // derive rels via trim_start_matches('/') matching mkdir/rmdir, and
        // rewrite all descendant entries and open handles.
        if src_is_dir {
            let src_rel = src_path.trim_start_matches('/').to_string();
            let dst_rel = dst_path.trim_start_matches('/').to_string();
            self.proj.mv(&src_rel, &dst_rel).map_err(|e| e.errno)?;
            {
                let mut s = self.st.lock().unwrap();
                self.rewrite_renamed_dir(&mut s, &src_path, &dst_path, &src_rel, &dst_rel);
            }
            self.release_held();
            return Ok(());
        }
        let src_scratch = is_scratch(name, |ext| self.proj.kind_for_ext(ext));
        let dst_scratch = is_scratch(newname, |ext| self.proj.kind_for_ext(ext));
        // same rule as create: a rename may not land a file in RAM under a
        // name nobody expects to vanish
        if refuse_as_scratch(newname, |ext| self.proj.kind_for_ext(ext)) {
            return Err(libc::EINVAL);
        }
        let (src_rel, dst_rel, dst_kind) = {
            let s = self.st.lock().unwrap();
            let (src_rel, _) = self.rel_kind_of(&s, &src_path);
            let (dst_rel, dst_kind) = self.rel_kind_of(&s, &dst_path);
            (src_rel, dst_rel, dst_kind)
        };
        // Any rename touching a scratch name must never delete/clobber the page it
        // shadows. Handle the editor patterns explicitly: each arm owns both its
        // wire call and the state fixup that pattern needs, so a fix to one
        // pattern cannot silently mis-target another.
        if let Some(mv) = EditorMove::of(src_scratch, dst_scratch) {
            let res: Result<(), PErr> = match mv {
                EditorMove::WithinScratch => {
                    // temp -> temp: move within the scratch map. This arm makes no
                    // wire call, so it holds the lock for the whole move and a
                    // concurrent readdir never sees the temp under neither name.
                    let mut s = self.st.lock().unwrap();
                    let v = s.scratch.remove(&src_path).unwrap_or_default();
                    s.scratch.insert(dst_path.clone(), v);
                    s.vt.remove(&src_path);
                    // a handle still open on the temp follows it, so its close
                    // lands under the new name rather than nowhere
                    for h in s.handles.values_mut() {
                        if h.scratch && h.rel == src_path {
                            h.rel = dst_path.clone();
                        }
                    }
                    remap_ino(&mut s, &src_path, &dst_path);
                    Ok(())
                }
                EditorMove::Promote => {
                    self.promote(&src_path, &dst_path, &dst_rel, &dst_kind)
                }
                EditorMove::Backup => self.backup(&src_path, &dst_path, &src_rel),
            };
            return res.map_err(|e| e.errno);
        }
        // a page's own file, with pages under the page: the ship's move of a
        // page carries every page under it (`+move-pages`), and a rename of
        // one file must not move others. Refused, as its unlink is held.
        let is_file = {
            let s = self.st.lock().unwrap();
            let file = s.vt.get(&src_path).is_some_and(|e| e.kind == VKind::File);
            if file && self.holds_others(&s, &src_path) {
                return Err(libc::ENOTEMPTY);
            }
            file
        };
        if is_file && self.ship_holds_others(&src_rel).map_err(|e| e.errno)? {
            self.st.lock().unwrap().vt_ts = None;
            return Err(libc::ENOTEMPTY);
        }
        self.proj.mv(&src_rel, &dst_rel).map_err(|e| e.errno)?;
        {
            let mut s = self.st.lock().unwrap();
            // a held page moved with its folder is held under its new name
            let under = format!("{src_rel}/");
            let moved: Vec<String> =
                s.held.iter().filter(|r| **r == src_rel || r.starts_with(&under)).cloned().collect();
            for r in moved {
                s.held.remove(&r);
                s.held.insert(format!("{dst_rel}{}", &r[src_rel.len()..]));
            }
            // The entry moves in the vtree too. The ship holds it under the
            // new name now, and leaving the destination to the async
            // re-dump makes `mv a b && cat b` fail with ENOENT for up to a
            // whole refresh interval. Carry the cached body across with it
            // so the read after the rename also skips the round trip.
            let moved = s.vt.remove(&src_path);
            if let Some(mut e) = moved {
                if let Some(n) = e.node.as_mut() {
                    n.rel = dst_rel.clone();
                }
                s.vt.insert(dst_path.clone(), e);
            }
            s.carry_body(&src_rel, &dst_rel);
            for h in s.handles.values_mut() {
                if !h.scratch && h.rel == src_rel {
                    h.rel = dst_rel.clone();
                    h.kind = dst_kind.clone();
                }
            }
            s.ghost_dirs.remove(&dst_path);
            s.recent.insert(src_path.clone(), (Instant::now(), false));
            s.mutated(&dst_path, true);
            remap_ino(&mut s, &src_path, &dst_path);
        }
        // a page moved out of a held page's folder may have been the last under it
        self.release_held();
        Ok(())
    }

    /// Rewrite all local state for a directory rename `src_path -> dst_path`
    /// (`src_rel -> dst_rel`), including every descendant under `{src_path}/`,
    /// any page-with-children body file `<dir>/<old_leaf>.<ext>`, cached
    /// bodies/revs, inode mappings, scratch files, recent entries, and handles.
    fn rewrite_renamed_dir(
        &self,
        s: &mut State,
        src_path: &str,
        dst_path: &str,
        src_rel: &str,
        dst_rel: &str,
    ) {
        let src_prefix = format!("{src_path}/");
        let rel_prefix = format!("{src_rel}/");
        let new_leaf = leaf_of(dst_path);
        let now = Instant::now();

        // 1. s.held
        let moved_held: Vec<String> = s
            .held
            .iter()
            .filter(|r| **r == src_rel || r.starts_with(&rel_prefix))
            .cloned()
            .collect();
        for r in moved_held {
            s.held.remove(&r);
            s.held.insert(format!("{dst_rel}{}", &r[src_rel.len()..]));
        }

        // 2. s.vt (root dir + all descendants, renaming page-with-children own file)
        let vt_keys: Vec<String> = s
            .vt
            .keys()
            .filter(|k| **k == src_path || k.starts_with(&src_prefix))
            .cloned()
            .collect();
        let mut path_map: HashMap<String, String> = HashMap::new();
        let mut new_vt: Vec<(String, VEntry)> = Vec::with_capacity(vt_keys.len());
        for old_p in vt_keys {
            if let Some(mut e) = s.vt.remove(&old_p) {
                let new_p = if old_p == src_path {
                    dst_path.to_string()
                } else if e.kind == VKind::File
                    && e.node.as_ref().is_some_and(|n| n.rel == src_rel)
                {
                    let ext = self.proj.ext_for_kind(&e.node.as_ref().unwrap().kind);
                    format!("{dst_path}/{new_leaf}.{ext}")
                } else {
                    format!("{dst_path}{}", &old_p[src_path.len()..])
                };
                if let Some(n) = e.node.as_mut() {
                    if n.rel == src_rel {
                        n.rel = dst_rel.to_string();
                    } else if n.rel.starts_with(&rel_prefix) {
                        n.rel = format!("{dst_rel}{}", &n.rel[src_rel.len()..]);
                    }
                }
                path_map.insert(old_p, new_p.clone());
                new_vt.push((new_p, e));
            }
        }
        for (new_p, e) in new_vt {
            s.vt.insert(new_p, e);
        }

        // 3. s.scratch under the moved dir
        let scratch_keys: Vec<String> =
            s.scratch.keys().filter(|k| k.starts_with(&src_prefix)).cloned().collect();
        let mut new_scratch = Vec::with_capacity(scratch_keys.len());
        for old_p in scratch_keys {
            if let Some(v) = s.scratch.remove(&old_p) {
                let new_p = format!("{dst_path}{}", &old_p[src_path.len()..]);
                path_map.insert(old_p, new_p.clone());
                new_scratch.push((new_p, v));
            }
        }
        for (new_p, v) in new_scratch {
            s.scratch.insert(new_p, v);
        }

        // 4. s.to_ino and s.to_path (all moved paths + any remaining prefix paths)
        let ino_keys: Vec<String> = s
            .to_ino
            .keys()
            .filter(|k| **k == src_path || k.starts_with(&src_prefix))
            .cloned()
            .collect();
        let mut remapped_inos: Vec<(String, u64)> = Vec::with_capacity(ino_keys.len());
        for old_p in ino_keys {
            if let Some(ino) = s.to_ino.remove(&old_p) {
                let new_p = path_map
                    .get(&old_p)
                    .cloned()
                    .unwrap_or_else(|| format!("{dst_path}{}", &old_p[src_path.len()..]));
                remapped_inos.push((new_p, ino));
            }
        }
        for (new_p, ino) in remapped_inos {
            if let Some(prev_ino) = s.to_ino.insert(new_p.clone(), ino) {
                if prev_ino != ino {
                    s.to_path.remove(&prev_ino);
                }
            }
            s.to_path.insert(ino, new_p);
        }

        // 5. Cached bodies and revs (order-independent)
        let moved_rels: Vec<String> = s
            .read_cache
            .keys()
            .chain(s.body_rev.keys())
            .chain(s.claim_rev.keys())
            .filter(|r| **r == src_rel || r.starts_with(&rel_prefix))
            .cloned()
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        struct Carried {
            rel: String,
            fresh: bool,
            body: Option<Vec<u8>>,
            rev: Option<u64>,
        }
        let mut carried: Vec<Carried> = Vec::with_capacity(moved_rels.len());
        for old_r in moved_rels {
            let new_r = format!("{dst_rel}{}", &old_r[src_rel.len()..]);
            let fresh = !s.stale.contains(&old_r);
            let rev = s.claim_rev.get(&old_r).or_else(|| s.body_rev.get(&old_r)).copied();
            let body = s.cache_take(&old_r);
            carried.push(Carried { rel: new_r, fresh, body, rev });
        }
        for c in carried {
            s.cache_take(&c.rel);
            if let (true, Some(b)) = (c.fresh, c.body) {
                s.cache_put(&c.rel, b);
                if let Some(r) = c.rev {
                    s.claim_rev.insert(c.rel, r);
                }
            }
        }

        // 6. s.recent, s.backed_up, s.ghost_dirs
        let recent_keys: Vec<String> =
            s.recent.keys().filter(|k| k.starts_with(&src_prefix)).cloned().collect();
        let mut moved_recent = Vec::new();
        for old_p in recent_keys {
            if !path_map.contains_key(&old_p) {
                if let Some(entry) = s.recent.remove(&old_p) {
                    moved_recent.push((format!("{dst_path}{}", &old_p[src_path.len()..]), entry));
                }
            }
        }
        for (new_p, entry) in moved_recent {
            s.recent.insert(new_p, entry);
        }
        for (old_p, new_p) in path_map {
            s.recent.insert(old_p, (now, false));
            s.recent.insert(new_p, (now, true));
        }
        let backed_keys: Vec<String> =
            s.backed_up.keys().filter(|k| k.starts_with(&src_prefix)).cloned().collect();
        let mut moved_backed = Vec::new();
        for old_p in backed_keys {
            if let Some(entry) = s.backed_up.remove(&old_p) {
                moved_backed.push((format!("{dst_path}{}", &old_p[src_path.len()..]), entry));
            }
        }
        for (new_p, entry) in moved_backed {
            s.backed_up.insert(new_p, entry);
        }
        s.ghost_dirs.remove(dst_path);
        s.mutated(dst_path, true);

        // 7. Open handles (both page handles and scratch handles under the dir)
        for h in s.handles.values_mut() {
            if !h.scratch {
                if h.rel == src_rel {
                    h.rel = dst_rel.to_string();
                } else if h.rel.starts_with(&rel_prefix) {
                    h.rel = format!("{dst_rel}{}", &h.rel[src_rel.len()..]);
                }
            } else if h.rel.starts_with(&src_prefix) {
                h.rel = format!("{dst_path}{}", &h.rel[src_path.len()..]);
            }
        }
    }
}

// ---------- the FUSE surface ----------

impl Filesystem for GrubberyFs {
    fn destroy(&mut self) {
        self.proj.quiesce(Duration::from_secs(2));
    }
    fn lookup(&self, _req: &Request, parent: INodeNo, name: &OsStr, reply: ReplyEntry) {
        self.ensure_fresh();
        let name = match fs_name(name) {
            Ok(n) => n,
            Err(e) => return reply.error(err(e)),
        };
        let mut s = self.st.lock().unwrap();
        let Some(parent_path) = path_of(&s, parent.0) else {
            reply.error(err(libc::ENOENT));
            return;
        };
        let child = join(&parent_path, &name);
        match self.attr_for(&mut s, &child, None) {
            Ok((attr, ttl)) => {
                drop(s);
                reply.entry(&ttl, &attr, Generation(0));
            }
            Err(e) => reply.error(err(e)),
        }
    }

    fn getattr(&self, _req: &Request, ino: INodeNo, _fh: Option<FileHandle>, reply: ReplyAttr) {
        self.ensure_fresh();
        let mut s = self.st.lock().unwrap();
        let Some(path) = path_of(&s, ino.0) else {
            reply.error(err(libc::ENOENT));
            return;
        };
        // the kernel asked about this inode, so answer about it, whatever the
        // vpath's own ino would be.
        match self.attr_for(&mut s, &path, Some(ino.0)) {
            Ok((attr, ttl)) => {
                drop(s);
                reply.attr(&ttl, &attr);
            }
            Err(e) => reply.error(err(e)),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn setattr(
        &self,
        _req: &Request,
        ino: INodeNo,
        _mode: Option<u32>,
        _uid: Option<u32>,
        _gid: Option<u32>,
        size: Option<u64>,
        _atime: Option<TimeOrNow>,
        _mtime: Option<TimeOrNow>,
        _ctime: Option<SystemTime>,
        fh: Option<FileHandle>,
        _crtime: Option<SystemTime>,
        _chgtime: Option<SystemTime>,
        _bkuptime: Option<SystemTime>,
        _flags: Option<BsdFileFlags>,
        reply: ReplyAttr,
    ) {
        self.ensure_fresh();
        if let Some(sz) = size {
            if let Err(e) = self.truncate(ino.0, sz, fh.map(|f| f.0)) {
                reply.error(err(e));
                return;
            }
        }
        let mut s = self.st.lock().unwrap();
        let Some(path) = path_of(&s, ino.0) else {
            reply.error(err(libc::ENOENT));
            return;
        };
        // The same answer getattr gives, scratch files included (they are not
        // in the vtree, so a vtree lookup here failed every chmod or utimensat
        // on one with ENOENT), with the file TTL of zero rather than a second
        // of a size the next write may change.
        match self.attr_for(&mut s, &path, Some(ino.0)) {
            Ok((mut attr, ttl)) => {
                drop(s);
                if let (Some(sz), FileType::RegularFile) = (size, attr.kind) {
                    attr.size = sz;
                    attr.blocks = sz.div_ceil(512);
                }
                reply.attr(&ttl, &attr);
            }
            Err(e) => reply.error(err(e)),
        }
    }

    fn readdir(
        &self,
        _req: &Request,
        ino: INodeNo,
        _fh: FileHandle,
        offset: u64,
        mut reply: ReplyDirectory,
    ) {
        // Page a dir stream over ONE snapshot: refresh only on the first page
        // (offset 0). The kernel always starts a stream at offset 0, so this
        // still refreshes at stream start. A background vt refresh landing
        // between offset 0 and a later page would reshape the sorted list
        // under the offset index and drop or duplicate entries in a large
        // directory.
        if offset == 0 {
            self.ensure_fresh();
        }
        let mut s = self.st.lock().unwrap();
        let Some(base) = path_of(&s, ino.0) else {
            reply.error(err(libc::ENOENT));
            return;
        };
        let parent_ino = if base == "/" {
            1
        } else {
            *s.to_ino.get(parent_of(&base)).unwrap_or(&1)
        };
        let mut kids: Vec<(String, FileType)> = s
            .vt
            .iter()
            .filter_map(|(vp, e)| {
                if vp == "/" {
                    return None;
                }
                if parent_of(vp) == base {
                    let ft = match e.kind {
                        VKind::Dir => FileType::Directory,
                        VKind::File => FileType::RegularFile,
                    };
                    Some((vp.clone(), ft))
                } else {
                    None
                }
            })
            .collect();
        // editor temp files live in the scratch map, not the vtree. List them too
        // so an editor sees its own backup/swap while it's working.
        for vp in s.scratch.keys() {
            if parent_of(vp) == base {
                kids.push((vp.clone(), FileType::RegularFile));
            }
        }
        kids.sort_by(|a, b| a.0.cmp(&b.0));
        let mut list: Vec<(u64, FileType, String)> = vec![
            (ino.0, FileType::Directory, ".".to_string()),
            (parent_ino, FileType::Directory, "..".to_string()),
        ];
        for (vp, ft) in kids {
            let cino = ino_for(&mut s, &vp);
            let leaf = leaf_of(&vp).to_string();
            list.push((cino, ft, leaf));
        }
        drop(s);
        for (i, (cino, ft, name)) in list.into_iter().enumerate().skip(offset as usize) {
            if reply.add(INodeNo(cino), (i + 1) as u64, ft, &name) {
                break;
            }
        }
        reply.ok();
    }

    fn open(&self, _req: &Request, ino: INodeNo, flags: OpenFlags, reply: ReplyOpen) {
        self.ensure_fresh();
        let writable = flags.acc_mode() != OpenAccMode::O_RDONLY;
        match self.open_fh(ino.0, writable) {
            Ok(fh) => reply.opened(FileHandle(fh), FopenFlags::empty()),
            Err(e) => reply.error(err(e)),
        }
    }

    fn read(
        &self,
        _req: &Request,
        _ino: INodeNo,
        fh: FileHandle,
        offset: u64,
        size: u32,
        _flags: OpenFlags,
        _lock: Option<LockOwner>,
        reply: ReplyData,
    ) {
        let s = self.st.lock().unwrap();
        match s.handles.get(&fh.0) {
            Some(h) => {
                let start = (offset as usize).min(h.buf.len());
                let end = (start + size as usize).min(h.buf.len());
                reply.data(&h.buf[start..end]);
            }
            None => reply.error(err(libc::EBADF)),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn write(
        &self,
        _req: &Request,
        _ino: INodeNo,
        fh: FileHandle,
        offset: u64,
        data: &[u8],
        _write_flags: WriteFlags,
        flags: OpenFlags,
        _lock: Option<LockOwner>,
        reply: ReplyWrite,
    ) {
        let mut s = self.st.lock().unwrap();
        match s.handles.get_mut(&fh.0) {
            Some(h) => {
                // The kernel works an append's offset out from the size it
                // last saw, which a save or an edit elsewhere can outdate.
                // The end of the buffer is what O_APPEND means.
                let append = flags.0 & libc::O_APPEND != 0;
                let at = if append { h.buf.len() as u64 } else { offset };
                match write_buf(h, at, data) {
                    Ok(()) => reply.written(data.len() as u32),
                    Err(e) => reply.error(err(e)),
                }
            }
            None => reply.error(err(libc::EBADF)),
        }
    }

    fn flush(
        &self,
        _req: &Request,
        _ino: INodeNo,
        fh: FileHandle,
        _lock: LockOwner,
        reply: ReplyEmpty,
    ) {
        let r = self.commit(fh.0);
        if let Some(h) = self.st.lock().unwrap().handles.get_mut(&fh.0) {
            h.flushed = true;
        }
        match r {
            Ok(()) => reply.ok(),
            Err(e) => reply.error(err(e.errno)),
        }
    }

    fn release(
        &self,
        _req: &Request,
        _ino: INodeNo,
        fh: FileHandle,
        _flags: OpenFlags,
        _lock: Option<LockOwner>,
        _flush: bool,
        reply: ReplyEmpty,
    ) {
        match self.release_fh(fh.0) {
            Ok(()) => reply.ok(),
            Err(e) => reply.error(err(e.errno)),
        }
    }

    fn create(
        &self,
        _req: &Request,
        parent: INodeNo,
        name: &OsStr,
        _mode: u32,
        _umask: u32,
        _flags: i32,
        reply: ReplyCreate,
    ) {
        let name = match fs_name(name) {
            Ok(n) => n,
            Err(e) => return reply.error(err(e)),
        };
        match self.create_in(parent.0, &name) {
            Ok((attr, ttl, fh)) => {
                reply.created(&ttl, &attr, Generation(0), FileHandle(fh), FopenFlags::empty());
            }
            Err(e) => reply.error(err(e)),
        }
    }

    fn mkdir(
        &self,
        _req: &Request,
        parent: INodeNo,
        name: &OsStr,
        _mode: u32,
        _umask: u32,
        reply: ReplyEntry,
    ) {
        let name = match fs_name(name) {
            Ok(n) => n,
            Err(e) => return reply.error(err(e)),
        };
        match self.mkdir_in(parent.0, &name) {
            Ok(attr) => reply.entry(&TTL, &attr, Generation(0)),
            Err(e) => reply.error(err(e)),
        }
    }

    fn unlink(&self, _req: &Request, parent: INodeNo, name: &OsStr, reply: ReplyEmpty) {
        let name = match fs_name(name) {
            Ok(n) => n,
            Err(e) => return reply.error(err(e)),
        };
        match self.unlink_in(parent.0, &name) {
            Ok(()) => reply.ok(),
            Err(e) => reply.error(err(e)),
        }
    }

    fn rmdir(&self, _req: &Request, parent: INodeNo, name: &OsStr, reply: ReplyEmpty) {
        let name = match fs_name(name) {
            Ok(n) => n,
            Err(e) => return reply.error(err(e)),
        };
        match self.rmdir_in(parent.0, &name) {
            Ok(()) => reply.ok(),
            Err(e) => reply.error(err(e)),
        }
    }

    fn rename(
        &self,
        _req: &Request,
        parent: INodeNo,
        name: &OsStr,
        newparent: INodeNo,
        newname: &OsStr,
        flags: RenameFlags,
        reply: ReplyEmpty,
    ) {
        let name = match fs_name(name) {
            Ok(n) => n,
            Err(e) => return reply.error(err(e)),
        };
        let newname = match fs_name(newname) {
            Ok(n) => n,
            Err(e) => return reply.error(err(e)),
        };
        match self.rename_in(parent.0, &name, newparent.0, &newname, flags) {
            Ok(()) => reply.ok(),
            Err(e) => reply.error(err(e)),
        }
    }
}

/// After a rename the kernel keeps the SOURCE inode under the destination
/// name, so the ino<->path tables have to move with it. Without this the next
/// stat of the destination resolves through the source inode to the old vpath
/// (which the rename just removed) and returns ENOENT. An editor that saves
/// by writing a temp and renaming it into place (VS Code, `:w` with
/// `backupcopy=no`) then sees the file it just wrote disappear.
/// Apply one write to a handle's buffer. EFBIG past MAX_FILE, checked before
/// the buffer grows, with the offset sum checked for overflow too.
fn write_buf(h: &mut Handle, offset: u64, data: &[u8]) -> Result<(), i32> {
    let end = match offset.checked_add(data.len() as u64) {
        Some(end) if end <= MAX_FILE => end as usize,
        _ => return Err(libc::EFBIG),
    };
    if end > h.buf.len() {
        h.buf.resize(end, 0);
    }
    h.buf[offset as usize..end].copy_from_slice(data);
    h.dirty = true;
    h.gen += 1;
    h.flushed = false; // still in use, whatever an earlier close flushed
    Ok(())
}

fn remap_ino(s: &mut State, src: &str, dst: &str) {
    if src == dst {
        return;
    }
    if let Some(ino) = s.to_ino.remove(src) {
        if let Some(old_dst_ino) = s.to_ino.insert(dst.to_string(), ino) {
            if old_dst_ino != ino {
                s.to_path.remove(&old_dst_ino);
            }
        }
        s.to_path.insert(ino, dst.to_string());
    }
}

/// Truncate/extend a buffer to exactly `sz` bytes (zero-fill on grow).
// The ordinary unit tests run on std primitives and real sleeps, so they are
// compiled out of a `--cfg shuttle` build: shuttle's Mutex panics if it is
// touched outside a shuttle execution. `cargo test` (no cfg) runs these and
// skips the shuttle module; `--cfg shuttle` does the reverse.
#[cfg(all(test, not(shuttle)))]
mod tests {
    use super::{cap_bodies, is_editor_temp, is_scratch, refuse_as_scratch};
    use std::collections::HashMap;

    /// The real kind_for_ext, driven off `Fake` (defined further down in this
    /// module) rather than a fourth hand-copied list. The whole point of
    /// deriving is_scratch from the projection is that its own tests run
    /// against the one table that also drives real mount writes.
    fn t_kind(ext: &str) -> String {
        Fake::default().kind_for_ext(ext)
    }

    #[test]
    fn scratch_classifies_editor_temp_files() {
        // real pages: must NOT be scratch (they map to a page and persist)
        for real in ["foo.md", "foo.gmi", "foo.html", "foo.txt", "foo.js", "foo.css", "foo.hoon", "notes"] {
            assert!(!is_scratch(real, t_kind), "{real} should be a real page file");
        }
        // editor temp files: MUST be scratch (never map onto a page)
        for tmp in [
            "foo.md~",       // vim/emacs backup, the reported data-loss case
            "foo.gmi~",
            ".foo.md.swp",   // vim swap
            ".foo.md.swo",
            "foo.swp",
            "foo.tmp",
            "foo.bak",
            "4913.tmp",
        ] {
            assert!(is_scratch(tmp, t_kind), "{tmp} should be an ephemeral scratch file");
        }
    }

    #[test]
    fn an_upper_case_extension_is_still_a_real_page() {
        // Notes.MD used to miss the case-sensitive table, fall through to
        // hoon, count as scratch, and be lost on unmount
        for real in ["Notes.MD", "X.TXT", "a.Md", "page.HTML", "x.TeX", "Main.HOON"] {
            assert!(!is_scratch(real, t_kind), "{real} should be a real page file");
            assert!(!refuse_as_scratch(real, t_kind), "{real} must be creatable");
        }
    }

    #[test]
    fn an_unknown_extension_that_is_no_editor_temp_is_refused() {
        // it would only ever live in RAM, so create must fail now rather
        // than drop the file on unmount
        for name in ["data.xyz", "photo.PNG", "archive.tar.gz"] {
            assert!(is_scratch(name, t_kind), "{name} never reaches the ship");
            assert!(!is_editor_temp(name), "{name} is no editor temp");
            assert!(refuse_as_scratch(name, t_kind), "{name} must be refused at create");
        }
    }

    #[test]
    fn every_editor_temp_pattern_stays_scratch() {
        for tmp in [
            "foo.md~",                  // vim/emacs backup
            "name.ext~",                // VS Code backup
            ".foo.md.swp",              // vim swap
            ".foo.md.swx",
            ".foo.md.swo",
            ".foo.swp",
            ".goutputstream-AB12CD",    // gedit
            ".name.ext.tmp",            // VS Code atomic write
            "#notes.md#",               // emacs autosave
            "#notes#",
            "4913",                     // vim write probe
            "12345",
            "foo.tmp",
            "foo.TMP",
            "foo.bak",
            "foo.orig",
            "foo.part",
            "foo.crdownload",
            "foo.tmp.1234",             // atomic writers with a suffix
            "foo.md.swp",
        ] {
            assert!(is_scratch(tmp, t_kind), "{tmp} should be scratch");
            assert!(is_editor_temp(tmp), "{tmp} should be an editor temp");
            assert!(!refuse_as_scratch(tmp, t_kind), "{tmp} must still be creatable");
        }
    }

    #[test]
    fn is_scratch_derives_from_kind_for_ext_so_tex_stops_losing_edits() {
        // is_scratch used to hand-copy its own extension list, a third
        // drifted copy of the same table (the vault KMAP and projection's own
        // tables were the first two to fall out of sync). tex support landed
        // in kind_for_ext and never got mirrored here, so a real .tex node
        // opened against the empty scratch map and a save through the mount
        // was accepted and quietly never reached the ship. Pin both halves:
        // a real tex page stays out of scratch, its backup still isn't one.
        assert!(!is_scratch("x.tex", t_kind), "a real tex page must not be scratch");
        assert!(is_scratch("x.tex~", t_kind), "a tex backup must still be scratch");
    }

    #[test]
    fn macos_sidecars_stay_scratch_even_with_page_extensions() {
        for sidecar in ["._test.md", "._note.txt", "._code.hoon", "._page.gmi", ".DS_Store"] {
            assert!(is_scratch(sidecar, t_kind), "{sidecar} must be scratch");
            assert!(
                !refuse_as_scratch(sidecar, t_kind),
                "{sidecar} must stay silently in scratch without failing macOS callers"
            );
        }
        assert!(!is_scratch("note.md", t_kind), "ordinary pages are unaffected");
        assert!(!is_scratch("_underscore.md", t_kind), "leading underscore without dot is a page");
    }

    #[test]
    fn libreoffice_document_is_a_page_and_its_lock_and_temp_are_scratch() {
        // LibreOffice keeps a lock file beside the document while it is
        // open and saves through a temp it renames over the document.
        // Neither may reach the ship; the document itself must.
        assert!(!is_scratch("report.fodt", t_kind), "a Writer document is a page");
        assert!(!is_scratch("Report.FODT", t_kind), "in any case");
        for tmp in [".~lock.report.fodt#", "lu12345abcd.tmp"] {
            assert!(is_scratch(tmp, t_kind), "{tmp} should be scratch");
            assert!(is_editor_temp(tmp), "{tmp} should be an editor temp");
        }
    }

    #[test]
    fn spreadsheet_mounts_as_fods_and_calc_lock_and_temp_are_scratch() {
        // a fods page is the file LibreOffice Calc opens: it mounts under
        // its own extension and a write to it is a page write. Calc's lock
        // file and its save temp never reach the ship, as for Writer.
        let nodes = vec![Node {
            rel: "budget".into(),
            is_dir: false,
            is_page: true,
            kind: "fods".into(),
            size: 0,
            mtime: 0,
            readonly: false,
            rev: None,
        }];
        let vt = build_vt(&nodes, |k| Fake::default().ext_for_kind(k));
        assert!(vt.contains_key("/budget.fods"), "a fods page mounts as name.fods");
        assert_eq!(t_kind("fods"), "fods", "and saves as its own kind");
        assert!(!is_scratch("budget.fods", t_kind), "a spreadsheet is a page");
        assert!(!is_scratch("Budget.FODS", t_kind), "in any case");
        for tmp in [".~lock.budget.fods#", "lu12345abcd.tmp"] {
            assert!(is_scratch(tmp, t_kind), "{tmp} should be scratch");
            assert!(is_editor_temp(tmp), "{tmp} should be an editor temp");
        }
        // a zipped .ods is not text: it stays scratch, as a .odt does
        assert!(is_scratch("budget.ods", t_kind), "a .ods never reaches the ship as text");
    }

    #[test]
    fn map_mounts_as_geojson_for_gis_tools() {
        // a geojson page is the file QGIS opens: it mounts under its own
        // extension and a write to it is a page write of the same kind.
        let nodes = vec![Node {
            rel: "trips/alps".into(),
            is_dir: false,
            is_page: true,
            kind: "geojson".into(),
            size: 0,
            mtime: 0,
            readonly: false,
            rev: None,
        }];
        let vt = build_vt(&nodes, |k| Fake::default().ext_for_kind(k));
        assert!(vt.contains_key("/trips/alps.geojson"), "a geojson page mounts as name.geojson");
        assert_eq!(t_kind("geojson"), "geojson", "and saves as its own kind");
        assert!(!is_scratch("alps.geojson", t_kind), "a map is a page");
        assert!(!is_scratch("Alps.GeoJSON", t_kind), "in any case");
        // a plain .json is not a map: it stays hoon, as before
        assert_eq!(t_kind("json"), "hoon");
    }

    #[test]
    fn openscad_model_mounts_as_scad() {
        // a scad page is the file the OpenSCAD app opens: it mounts under
        // its own extension and a write to it is a page write, not hoon
        let nodes = vec![Node {
            rel: "bracket".into(),
            is_dir: false,
            is_page: true,
            kind: "scad".into(),
            size: 0,
            mtime: 0,
            readonly: false,
            rev: None,
        }];
        let vt = build_vt(&nodes, |k| Fake::default().ext_for_kind(k));
        assert!(vt.contains_key("/bracket.scad"), "a scad page mounts as name.scad");
        assert_eq!(t_kind("scad"), "scad", "and saves as its own kind");
        assert!(!is_scratch("bracket.scad", t_kind), "a model is a page");
        assert!(!is_scratch("Bracket.SCAD", t_kind), "in any case");
    }

    // ---------- property tests ----------

    use super::{build_vt, join, leaf_of};
    use crate::projection::Node;
    use proptest::prelude::*;

    proptest! {
        // total over any name (unicode, dots anywhere, empty), and the two
        // hard rules: a trailing '~' is ALWAYS scratch (the vim-backup
        // data-loss case), a known page extension NEVER is
        #[test]
        fn is_scratch_is_total(name in ".*") {
            let s = is_scratch(&name, t_kind);
            if name.ends_with('~') {
                prop_assert!(s, "{} must be scratch (backup suffix)", name);
            }
        }

        #[test]
        fn known_extensions_are_never_scratch(
            stem in "[a-zA-Z0-9 ._-]*",
            ext in proptest::sample::select(vec!["md", "gmi", "html", "txt", "js", "css", "hoon", "tex", "latex", "scad"]),
        ) {
            prop_assume!(!stem.starts_with("._"));
            let name = format!("{stem}.{ext}");
            prop_assert!(!is_scratch(&name, t_kind), "{} is a real page file", name);
        }

        // the cache never exceeds its cap, holds only whole bodies, accounts
        // its bytes exactly, and is deterministic across runs
        #[test]
        fn cap_bodies_respects_the_cap(
            bodies in proptest::collection::hash_map(
                "[a-z/]{0,8}",
                proptest::collection::vec(any::<u8>(), 0..64),
                0..16,
            ),
            limit in 0usize..600,
        ) {
            let input = bodies.clone();
            let (cache, bytes) = cap_bodies(bodies, limit);
            prop_assert!(bytes <= limit);
            let sum: usize = cache.iter().map(|(k, v)| k.len() + v.len()).sum();
            prop_assert_eq!(bytes, sum, "accounting must match contents");
            for (k, v) in &cache {
                prop_assert_eq!(&input[k], v, "a cached body is never truncated");
            }
            let (cache2, bytes2) = cap_bodies(input, limit);
            prop_assert_eq!(cache, cache2, "deterministic across runs");
            prop_assert_eq!(bytes, bytes2);
        }

        // every entry build_vt makes must have its parent directory present,
        // whatever the projection's rels look like (empty segments, dots,
        // unicode, dirs shadowing files). An orphan would be unreachable
        // via readdir yet still occupy an inode
        #[test]
        fn build_vt_never_orphans_an_entry(
            rels in proptest::collection::vec(("[a-zA-Z0-9/._~ ]{0,16}", any::<bool>()), 0..12),
        ) {
            let nodes: Vec<Node> = rels
                .into_iter()
                .map(|(rel, is_dir)| Node {
                    rel,
                    is_dir,
                    is_page: !is_dir,
                    kind: "md".into(),
                    size: 0,
                    mtime: 0,
                    readonly: false,
                    rev: None,
                })
                .collect();
            let vt = build_vt(&nodes, |_| "md");
            prop_assert!(vt.contains_key("/"));
            for k in vt.keys() {
                if k == "/" {
                    continue;
                }
                prop_assert!(k.starts_with('/'), "vpath {} must be absolute", k);
                let parent = match k.rfind('/') {
                    Some(0) => "/".to_string(),
                    Some(i) => k[..i].to_string(),
                    None => "/".to_string(),
                };
                prop_assert!(vt.contains_key(&parent), "{} orphaned: no {}", k, parent);
            }
        }

        // join/leaf_of roundtrip: the leaf of a joined path is the name
        #[test]
        fn join_leaf_roundtrip(
            parent in proptest::sample::select(vec!["/", "/a", "/a/b", "/deep/er/tree"]),
            name in "[a-zA-Z0-9. _~-]{1,12}",
        ) {
            let joined = join(parent, &name);
            prop_assert_eq!(leaf_of(&joined), name.as_str());
            prop_assert!(joined.starts_with(parent));
        }
    }

    // ---------- the core, driven by a fake projection ----------
    //
    // The FUSE trait methods themselves can't be called in-process (fuser's
    // Reply types have no public constructor), but everything they decide with
    // lives in these methods and helpers, which the test module can reach.

    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

    #[derive(Default)]
    struct Fake {
        nodes: Mutex<Vec<Node>>,
        bodies: Mutex<HashMap<String, Vec<u8>>>,
        log: Mutex<Vec<String>>,
        dumps: AtomicUsize,
        reads: AtomicUsize,
        entered: AtomicBool, // dump() has been entered (start_gen is already read)
        hold: AtomicBool,    // stall dump() mid-flight
        delay_ms: AtomicU64, // make dump() slow, so "blocking" is observable
        no_inline: AtomicBool, // dump carries nodes but no bodies (oversized pages)
        // the `since` token every answer carries. None is a ship that predates it
        token: Mutex<Option<String>>,
        sent: Mutex<Vec<Option<String>>>, // the `since` each dump was asked with
        changed: Mutex<HashSet<String>>,  // rels written since the last answer
        beacon: Mutex<Option<String>>,    // what change_token() answers
        probes: AtomicUsize,
        hold_probe: AtomicBool, // stall change_token() mid-flight
        fail_write: AtomicBool, // write() refuses, as an unreachable ship would
        fail_next: AtomicUsize, // the next N writes refuse (EIO), then they land
        writes_tried: AtomicUsize, // every write() call, landed or refused
        // a save whose base is not the page's rev is refused (EEXIST), as a
        // link's host refuses it. No base is no claim, and always lands.
        strict_base: AtomicBool,
        bases: Mutex<Vec<Option<u64>>>, // the base each write claimed
        moved_write: AtomicBool, // write() refuses: the page moved (ENOENT)
        // runs once inside the next write(), while commit holds no lock. That
        // is where a second FUSE thread could land a write.
        during_write: Mutex<Option<Box<dyn FnOnce() + Send>>>,
        // runs once inside the next read_at(), while body_at holds no lock.
        during_read: Mutex<Option<Box<dyn FnOnce() + Send>>>,
        // the same inside the next list(), and inside the next delete()
        // before it takes effect.
        during_list: Mutex<Option<Box<dyn FnOnce() + Send>>>,
        during_delete: Mutex<Option<Box<dyn FnOnce() + Send>>>,
        // make dump() panic once (to test the refresh_pending Drop guard).
        panic_dump: AtomicBool,
        // rels for which needs_read_for_write() returns true (simulating links).
        needs_read_rels: Mutex<HashSet<String>>,
        // Whether this fake ship advertises page-only delete.
        page_only_del: AtomicBool,
        // Folders left behind after a page-only delete (`page-gone` marker).
        page_gone: Mutex<HashSet<String>>,
    }

    impl Fake {
        fn new(nodes: Vec<Node>, bodies: &[(&str, &str)]) -> Arc<Self> {
            Arc::new(Fake {
                nodes: Mutex::new(nodes),
                bodies: Mutex::new(
                    bodies.iter().map(|(k, v)| (k.to_string(), v.as_bytes().to_vec())).collect(),
                ),
                ..Default::default()
            })
        }
        fn log(&self) -> Vec<String> {
            self.log.lock().unwrap().clone()
        }
        fn sent(&self) -> Vec<Option<String>> {
            self.sent.lock().unwrap().clone()
        }
        /// An edit from somewhere else: the ship's copy and rev move, and it
        /// is one of the bodies the next incremental answer has to carry.
        fn edit(&self, rel: &str, body: &str) {
            let mut nodes = self.nodes.lock().unwrap();
            let n = nodes.iter_mut().find(|n| n.rel == rel).unwrap();
            n.size = body.len() as u64;
            n.rev = n.rev.map(|r| r + 1);
            drop(nodes);
            self.bodies.lock().unwrap().insert(rel.into(), body.as_bytes().to_vec());
            self.changed.lock().unwrap().insert(rel.into());
        }
    }

    impl Projection for Fake {
        fn ship(&self) -> String {
            "~test".into()
        }
        fn list(&self) -> Result<Vec<Node>, PErr> {
            let nodes = self.nodes.lock().unwrap().clone();
            let hook = self.during_list.lock().unwrap().take();
            if let Some(f) = hook {
                f();
            }
            Ok(nodes)
        }
        fn read(&self, rel: &str) -> Result<Vec<u8>, PErr> {
            self.reads.fetch_add(1, Ordering::SeqCst);
            self.bodies
                .lock()
                .unwrap()
                .get(rel)
                .cloned()
                .ok_or_else(|| PErr::new(libc::ENOENT, "fake: no such rel"))
        }
        fn read_at(&self, rel: &str) -> Result<(Vec<u8>, Option<u64>), PErr> {
            let rev = self.nodes.lock().unwrap().iter().find(|n| n.rel == rel).and_then(|n| n.rev);
            let data = self.read(rel)?;
            let hook = self.during_read.lock().unwrap().take();
            if let Some(f) = hook {
                f();
            }
            Ok((data, rev))
        }
        fn needs_read_for_write(&self, rel: &str) -> bool {
            self.needs_read_rels.lock().unwrap().contains(rel)
        }
        fn dump(&self) -> Result<crate::projection::Dump, PErr> {
            if self.panic_dump.swap(false, Ordering::SeqCst) {
                panic!("fake: simulated refresh panic");
            }
            // Snapshot FIRST, then stall. A dump held up on the wire carries
            // the state the ship held when it answered, not the state it holds
            // when the bytes finally arrive, and the stale-swap guard exists
            // for exactly that gap. `entered` therefore means "the snapshot is
            // taken", which is the moment a racing test wants to write after.
            let nodes = self.nodes.lock().unwrap().clone();
            let bodies = if self.no_inline.load(Ordering::SeqCst) {
                HashMap::new()
            } else {
                self.bodies.lock().unwrap().clone()
            };
            self.entered.store(true, Ordering::SeqCst);
            while self.hold.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(1));
            }
            let d = self.delay_ms.load(Ordering::SeqCst);
            if d > 0 {
                std::thread::sleep(Duration::from_millis(d));
            }
            self.dumps.fetch_add(1, Ordering::SeqCst);
            Ok((nodes, bodies))
        }
        fn dump_since(
            &self,
            since: Option<&str>,
        ) -> Result<(crate::projection::Dump, Option<String>), PErr> {
            self.sent.lock().unwrap().push(since.map(str::to_string));
            let token = self.token.lock().unwrap().clone();
            let (nodes, mut bodies) = self.dump()?;
            // a ship that speaks `since` leaves out every body that has not
            // changed since the answer that token came from
            let changed = std::mem::take(&mut *self.changed.lock().unwrap());
            if since.is_some() && token.is_some() {
                bodies.retain(|rel, _| changed.contains(rel));
            }
            Ok(((nodes, bodies), token))
        }
        fn change_token(&self) -> Option<String> {
            self.probes.fetch_add(1, Ordering::SeqCst);
            let t = self.beacon.lock().unwrap().clone();
            while self.hold_probe.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(1));
            }
            t
        }
        fn errors(&self, _rel: &str) -> Result<String, PErr> {
            Ok(String::new())
        }
        fn write(&self, rel: &str, kind: &str, data: &[u8], create: bool) -> Result<(), PErr> {
            self.write_based(rel, kind, data, create, None).map(|_| ())
        }
        fn write_based(
            &self,
            rel: &str,
            kind: &str,
            data: &[u8],
            create: bool,
            base: Option<u64>,
        ) -> Result<Option<u64>, PErr> {
            self.writes_tried.fetch_add(1, Ordering::SeqCst);
            self.bases.lock().unwrap().push(base);
            if self.fail_next.load(Ordering::SeqCst) > 0 {
                self.fail_next.fetch_sub(1, Ordering::SeqCst);
                return Err(PErr::new(libc::EIO, "fake: ship down"));
            }
            if self.strict_base.load(Ordering::SeqCst) {
                let rev = self.nodes.lock().unwrap().iter().find(|n| n.rel == rel).and_then(|n| n.rev);
                if base.is_some() && base != rev {
                    return Err(PErr::new(libc::EEXIST, "fake: stale base"));
                }
            }
            if self.fail_write.load(Ordering::SeqCst) {
                return Err(PErr::new(libc::EIO, "fake: write refused"));
            }
            if self.moved_write.load(Ordering::SeqCst) {
                return Err(PErr::new(libc::ENOENT, "a/note moved to b/note: save it there"));
            }
            let hook = self.during_write.lock().unwrap().take();
            if let Some(f) = hook {
                f();
            }
            self.log.lock().unwrap().push(format!(
                "write {rel} {kind} {} new={create}",
                String::from_utf8_lossy(data)
            ));
            // The ship KEEPS what it accepted, so a dump taken after this one
            // returns the new body. A fake that dropped writes on the floor
            // would make every "did the swap undo the save?" test pass by
            // accident. One lock at a time, in dump()'s order, so the two can
            // never deadlock against each other.
            let mut nodes = self.nodes.lock().unwrap();
            let rev = match nodes.iter_mut().find(|n| n.rel == rel) {
                Some(n) if n.is_dir => {
                    // Creating a page at a pure folder's path turns it back into a page.
                    *n = page(rel, kind, data.len() as u64);
                    n.rev
                }
                Some(n) => {
                    n.size = data.len() as u64;
                    n.rev = n.rev.map(|r| r + 1);
                    n.rev
                }
                None => {
                    nodes.push(page(rel, kind, data.len() as u64));
                    Some(1)
                }
            };
            drop(nodes);
            self.page_gone.lock().unwrap().remove(rel);
            self.bodies.lock().unwrap().insert(rel.to_string(), data.to_vec());
            self.changed.lock().unwrap().insert(rel.to_string());
            Ok(rev)
        }
        fn mkdir(&self, rel: &str) -> Result<(), PErr> {
            self.log.lock().unwrap().push(format!("mkdir {rel}"));
            Ok(())
        }
        fn delete(&self, rel: &str) -> Result<(), PErr> {
            self.log.lock().unwrap().push(format!("delete {rel}"));
            let hook = self.during_delete.lock().unwrap().take();
            if let Some(f) = hook {
                f();
            }
            if self.page_only_del.load(Ordering::SeqCst) {
                let under = format!("{rel}/");
                let mut nodes = self.nodes.lock().unwrap();
                let has_kids = nodes.iter().any(|n| n.rel.starts_with(&under));
                let mut gone = self.page_gone.lock().unwrap();
                if has_kids && gone.contains(rel) {
                    return Err(PErr::new(libc::EEXIST, "fake: page-gone-kept"));
                }
                if has_kids {
                    // Page-only delete removes the page and leaves a pure folder.
                    if let Some(n) = nodes.iter_mut().find(|n| n.rel == rel) {
                        *n = vdir(rel);
                    }
                    gone.insert(rel.to_string());
                } else {
                    nodes.retain(|n| n.rel != rel);
                    gone.remove(rel);
                }
                drop(gone);
                drop(nodes);
                self.bodies.lock().unwrap().remove(rel);
                return Ok(());
            }
            self.nodes.lock().unwrap().retain(|n| n.rel != rel);
            self.bodies.lock().unwrap().remove(rel);
            Ok(())
        }
        fn page_only_delete(&self) -> bool {
            self.page_only_del.load(Ordering::SeqCst)
        }
        fn mv(&self, s: &str, d: &str) -> Result<(), PErr> {
            self.log.lock().unwrap().push(format!("mv {s} {d}"));
            Ok(())
        }
        fn watch(&self, _on_event: &(dyn Fn(crate::transport::WatchEvent) + Send + Sync)) {}
    }

    fn page(rel: &str, kind: &str, size: u64) -> Node {
        Node {
            rel: rel.into(),
            is_dir: false,
            is_page: true,
            kind: kind.into(),
            size,
            mtime: 100,
            readonly: false,
            rev: Some(1),
        }
    }

    fn vdir(rel: &str) -> Node {
        Node {
            rel: rel.into(),
            is_dir: true,
            is_page: false,
            kind: String::new(),
            size: 0,
            mtime: 100,
            readonly: false,
            rev: None,
        }
    }

    fn bare_state() -> State {
        State {
            to_path: HashMap::new(),
            to_ino: HashMap::new(),
            next_ino: 2,
            vt: HashMap::new(),
            vt_ts: None,
            read_cache: HashMap::new(),
            read_cache_bytes: 0,
            warm: false,
            refresh_pending: false,
            watch_live: false,
            write_gen: 0,
            since: None,
            beacon_seen: None,
            body_rev: HashMap::new(),
            stale: HashSet::new(),
            handles: HashMap::new(),
            next_fh: 1,
            claim_rev: HashMap::new(),
            scratch: HashMap::new(),
            recent: HashMap::new(),
            held: HashSet::new(),
            backed_up: HashMap::new(),
            ghost_dirs: HashMap::new(),
        }
    }

    #[test]
    fn the_size_of_an_open_file_is_the_writers_not_a_readers() {
        // HashMap order differs per map, so a fresh map each round: a pick
        // by iteration order loses one of these 32 times in 2^32
        for _ in 0..32 {
            let mut s = bare_state();
            let mut reader = handle("a", "md", b"0123456789", false, false);
            reader.writable = false;
            s.handles.insert(1, reader);
            s.handles.insert(2, handle("a", "md", b"abc", true, false));
            assert_eq!(open_size(&s, "a"), Some(3));
        }
    }

    #[test]
    fn a_rename_carries_only_a_fresh_body_and_drops_the_destinations_own() {
        let mut s = bare_state();
        s.cache_put("a", b"pre-edit".to_vec());
        s.stale.insert("a".into());
        s.cache_put("b", b"the old b".to_vec());
        s.carry_body("a", "b");
        assert!(!s.read_cache.contains_key("a"));
        assert!(
            !s.read_cache.contains_key("b"),
            "a stale body came back fresh under the new name, or the old b survived"
        );
        assert_eq!(s.read_cache_bytes, 0, "the byte total drifted");

        s.cache_put("a", b"fresh".to_vec());
        s.carry_body("a", "b");
        assert_eq!(s.read_cache.get("b").map(Vec::as_slice), Some(&b"fresh"[..]));
        assert!(!s.stale.contains("b"));
        assert_eq!(s.read_cache_bytes, "b".len() + 5);
    }

    fn handle(rel: &str, kind: &str, buf: &[u8], dirty: bool, scratch: bool) -> Handle {
        Handle {
            rel: rel.into(),
            kind: kind.into(),
            buf: buf.to_vec(),
            dirty,
            gen: 0,
            new: false,
            recreate: false,
            scratch,
            writable: true,
            flushed: false,
            base: None,
        }
    }

    /// Spin (bounded) until `f` holds. Panics rather than hanging, so a mutant
    /// that stops a background refresh from ever completing fails the test.
    fn wait_until(what: &str, mut f: impl FnMut() -> bool) {
        for _ in 0..3000 {
            if f() {
                return;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("timed out waiting for {what}");
    }

    fn warm_fs(f: Arc<Fake>) -> GrubberyFs {
        let fs = GrubberyFs::new(f as Arc<dyn Projection>);
        wait_until("the warm dump", || fs.st.lock().unwrap().warm);
        fs
    }

    #[test]
    fn body_fetches_once_and_accounts_its_bytes_exactly() {
        // a page the warm dump omitted (oversized): body() must fetch it, serve
        // it, cache it once, and account it exactly. Double-counting slowly rots
        // the cap accounting until the cache stops admitting anything.
        let big = "x".repeat(3000);
        let f = Fake::new(vec![page("note", "md", 3000)], &[("note", &big)]);
        f.no_inline.store(true, Ordering::SeqCst);
        let fs = warm_fs(f.clone());
        assert_eq!(fs.st.lock().unwrap().read_cache_bytes, 0);
        // prime the cache so the ceiling check has a real running total to add
        // to: 100_004 + 3004 fits under READ_CACHE_MAX, 100_004 * 3004 does not
        {
            let mut s = fs.st.lock().unwrap();
            s.read_cache.insert("seed".into(), vec![0u8; 100_000]);
            s.read_cache_bytes = "seed".len() + 100_000;
        }

        assert_eq!(fs.body("note").unwrap(), big.as_bytes());
        assert_eq!(fs.body("note").unwrap(), big.as_bytes());
        assert_eq!(f.reads.load(Ordering::SeqCst), 1, "the second read must come from cache");

        let s = fs.st.lock().unwrap();
        assert_eq!(s.read_cache["note"], big.as_bytes());
        assert_eq!(s.read_cache_bytes, "seed".len() + 100_000 + "note".len() + 3000);
        assert_eq!(
            s.read_cache_bytes,
            s.read_cache.iter().map(|(k, v)| k.len() + v.len()).sum::<usize>()
        );
        // a rel with no page at all is an error, never silently empty bytes
        drop(s);
        assert!(fs.body("nope").is_err());
    }

    #[test]
    fn commit_writes_once_and_republishes_the_new_size_and_body() {
        let f = Fake::new(
            vec![vdir("d"), page("note", "md", 3), page("other", "md", 5)],
            &[("note", "old"), ("other", "hello")],
        );
        let fs = warm_fs(f.clone());
        let base = fs.st.lock().unwrap().read_cache_bytes;
        assert_eq!(base, "note".len() + 3 + "other".len() + 5);

        // a clean handle must not POST: one :w = one page-save, no more
        fs.st.lock().unwrap().handles.insert(7, handle("note", "md", b"ignored", false, false));
        fs.commit(7).unwrap();
        assert!(f.log().is_empty(), "a clean handle must not reach the ship");

        {
            let mut s = fs.st.lock().unwrap();
            let h = s.handles.get_mut(&7).unwrap();
            h.dirty = true;
            h.buf = b"brand new body".to_vec();
        }
        fs.commit(7).unwrap();
        assert_eq!(f.log(), vec!["write note md brand new body new=false"]);

        {
            let s = fs.st.lock().unwrap();
            assert!(!s.handles[&7].dirty, "a committed handle must go clean");
            let sz = |vp: &str| s.vt[vp].node.as_ref().unwrap().size;
            // the vtree size must be republished NOW: the kernel derives an
            // O_APPEND offset from it, and the re-dump is async. A stale size
            // makes the next append land at the wrong offset and overwrite.
            assert_eq!(sz("/note.md"), 14);
            assert_eq!(sz("/other.md"), 5, "an unrelated page must not be resized");
            assert!(s.vt["/note.md"].node.as_ref().unwrap().mtime > 1_700_000_000);
            // the buffer IS the page now: installed, not evicted
            assert_eq!(s.read_cache["note"], b"brand new body");
            assert_eq!(s.read_cache_bytes, base - 3 + 14);
            assert_eq!(s.write_gen, 1, "a write must supersede an in-flight dump swap");
            assert!(s.vt_ts.is_none(), "a write must invalidate the vtree");
        }

        // a page with nothing cached yet takes the other accounting branch
        fs.st.lock().unwrap().handles.insert(8, handle("fresh", "md", b"xy", true, false));
        fs.commit(8).unwrap();
        let s = fs.st.lock().unwrap();
        assert_eq!(s.read_cache_bytes, base - 3 + 14 + "fresh".len() + 2);
        assert_eq!(
            s.read_cache_bytes,
            s.read_cache.iter().map(|(k, v)| k.len() + v.len()).sum::<usize>(),
            "accounting must match contents"
        );
        assert_eq!(s.write_gen, 2);
    }

    #[test]
    fn a_write_during_commit_io_keeps_the_handle_dirty() {
        // commit snapshots the buffer, drops the lock for the POST, then marks
        // the handle clean. A write landing during that POST is not in the
        // snapshot. Marking clean anyway would drop it on release.
        let f = Fake::new(vec![page("note", "md", 3)], &[("note", "old")]);
        let fs = warm_fs(f.clone());
        fs.st.lock().unwrap().handles.insert(7, handle("note", "md", b"first", true, false));
        let st = fs.st.clone();
        *f.during_write.lock().unwrap() = Some(Box::new(move || {
            let mut s = st.lock().unwrap();
            write_buf(s.handles.get_mut(&7).unwrap(), 5, b" second").unwrap();
        }));
        fs.commit(7).unwrap();
        assert_eq!(f.log(), vec!["write note md first new=false"]);
        assert!(fs.st.lock().unwrap().handles[&7].dirty, "the late write was dropped");

        // the next commit sends it, and with nothing new the handle goes clean
        fs.commit(7).unwrap();
        assert_eq!(f.log()[1], "write note md first second new=false");
        assert!(!fs.st.lock().unwrap().handles[&7].dirty);
    }

    #[test]
    fn write_buf_refuses_past_max_file_before_growing() {
        let mut h = handle("note", "md", b"abc", false, false);
        // a sparse write zero-fills the gap and bumps gen
        write_buf(&mut h, 5, b"z").unwrap();
        assert_eq!(h.buf, b"abc\0\0z");
        assert!(h.dirty);
        assert_eq!(h.gen, 1);
        // past the cap, and an offset whose sum overflows: EFBIG, buffer untouched
        for (off, data) in [(MAX_FILE, &b"x"[..]), (MAX_FILE - 1, &b"xy"[..]), (u64::MAX, &b"x"[..])] {
            assert_eq!(write_buf(&mut h, off, data), Err(libc::EFBIG), "offset {off}");
        }
        assert_eq!(h.buf.len(), 6, "a refused write must not grow the buffer");
        assert_eq!(h.gen, 1, "a refused write is not a change");
        // a write that ends exactly at the cap is allowed
        write_buf(&mut h, MAX_FILE - 1, b"x").unwrap();
        assert_eq!(h.buf.len() as u64, MAX_FILE);
    }

    #[test]
    fn a_write_refused_as_moved_lists_the_tree_again() {
        // a sync client writes its copy back to a path whose folder moved
        // on the ship. The mount's listing still offered the old path, so
        // the refusal also throws that listing away: the next readdir is
        // the ship's, and shows where the page went.
        let f = Fake::new(vec![page("note", "md", 3)], &[("note", "old")]);
        let fs = warm_fs(f.clone());
        assert!(fs.st.lock().unwrap().vt_ts.is_some(), "warm");
        fs.st.lock().unwrap().scratch.insert("/.note.md.swp".into(), b"stale".to_vec());
        f.moved_write.store(true, Ordering::SeqCst);
        let e = fs.promote("/.note.md.swp", "/note.md", "note", "md").unwrap_err();
        assert_eq!(e.errno, libc::ENOENT, "the writer is told the file is gone");
        let s = fs.st.lock().unwrap();
        assert!(s.vt_ts.is_none(), "the stale listing must go");
        assert_eq!(s.scratch["/.note.md.swp"], b"stale", "the bytes stay, as any failed save");
    }

    #[test]
    fn a_failed_promote_keeps_the_editors_bytes() {
        // An atomic save writes the temp, then renames it onto the page. The
        // temp's bytes used to leave the scratch map BEFORE the ship write, so
        // a failed write threw away the only copy of the user's save.
        let f = Fake::new(vec![page("note", "md", 3)], &[("note", "old")]);
        let fs = warm_fs(f.clone());
        fs.st.lock().unwrap().scratch.insert("/.note.md.swp".into(), b"new body".to_vec());

        f.fail_write.store(true, Ordering::SeqCst);
        let e = fs.promote("/.note.md.swp", "/note.md", "note", "md").unwrap_err();
        assert_eq!(e.errno, libc::EIO, "the ship's error reaches the editor");
        {
            let s = fs.st.lock().unwrap();
            assert_eq!(s.scratch["/.note.md.swp"], b"new body", "the save was lost");
            assert_eq!(s.read_cache["note"], b"old", "nothing was published");
        }

        // the editor retries, the ship takes it, and only now the temp goes
        f.fail_write.store(false, Ordering::SeqCst);
        fs.promote("/.note.md.swp", "/note.md", "note", "md").unwrap();
        assert_eq!(f.log(), vec!["write note md new body new=false"]);
        let s = fs.st.lock().unwrap();
        assert!(!s.scratch.contains_key("/.note.md.swp"));
        assert_eq!(s.read_cache["note"], b"new body");
        drop(s);

        // a temp that does not exist is ENOENT, not an empty page on the ship
        let e = fs.promote("/.gone.md.swp", "/gone.md", "gone", "md").unwrap_err();
        assert_eq!(e.errno, libc::ENOENT);
        assert_eq!(f.log().len(), 1, "a missing temp must not write anything");
    }

    #[test]
    fn a_backup_of_an_unreadable_page_fails_instead_of_saving_nothing() {
        // backup-by-rename snapshots the page into scratch. If the body
        // cannot be read, an empty "backup" would look like a good one.
        let f = Fake::new(vec![page("note", "md", 3)], &[("note", "old")]);
        let fs = warm_fs(f.clone());
        fs.backup("/note.md", "/note.md~", "note").unwrap();
        assert_eq!(fs.st.lock().unwrap().scratch["/note.md~"], b"old");

        let e = fs.backup("/lost.md", "/lost.md~", "lost").unwrap_err();
        assert_eq!(e.errno, libc::ENOENT);
        assert!(
            !fs.st.lock().unwrap().scratch.contains_key("/lost.md~"),
            "a failed read must not leave an empty backup"
        );
    }

    #[test]
    fn commit_of_a_scratch_handle_never_reaches_the_ship() {
        // the sidecar data-loss guard: an editor backup commits to the in-memory
        // scratch map. If it ever POSTed, it would overwrite the page it shadows.
        let f = Fake::new(vec![page("note", "md", 3)], &[("note", "old")]);
        let fs = warm_fs(f.clone());
        {
            // as create leaves it: an entry in the map, and a handle on it
            let mut s = fs.st.lock().unwrap();
            s.scratch.insert("/note.md~".into(), Vec::new());
            s.handles.insert(3, handle("/note.md~", "", b"backup bytes", true, true));
        }
        fs.commit(3).unwrap();

        assert!(f.log().is_empty(), "a scratch handle must never POST to the ship");
        let s = fs.st.lock().unwrap();
        assert_eq!(s.scratch["/note.md~"], b"backup bytes");
        assert!(!s.handles[&3].dirty);
        assert_eq!(s.write_gen, 0, "a scratch commit is not a ship mutation");
        assert_eq!(s.read_cache["note"], b"old", "the shadowed page is untouched");
    }

    #[test]
    fn a_pages_own_file_is_held_while_anything_is_under_the_page() {
        let f = Fake::new(
            vec![
                page("demo", "md", 1),
                page("demo/hello", "gmi", 1),
                page("top", "md", 1),
                page("topper", "md", 1),
                page("deep", "md", 1),
                page("deep/a/b", "md", 1),
            ],
            &[],
        );
        let fs = warm_fs(f.clone());
        let mut s = fs.st.lock().unwrap();
        assert!(fs.holds_others(&s, "/demo/demo.md"), "a page under it");
        assert!(!fs.holds_others(&s, "/demo/hello.gmi"), "a page with nothing under it");
        assert!(!fs.holds_others(&s, "/top.md"), "a name that only begins the same is not under it");
        // with no page directly under it, the page is a file beside the folder of its name
        assert!(fs.holds_others(&s, "/deep.md"), "a page two levels down is under it too");
        // an editor's temp file is the mount's alone, and the ship's delete takes nothing of it
        s.vt.retain(|k, _| k != "/demo/hello.gmi");
        s.scratch.insert("/demo/demo.md~".into(), b"x".to_vec());
        s.vt.insert("/demo/demo.md~".into(), VEntry { kind: VKind::File, node: None });
        assert!(!fs.holds_others(&s, "/demo/demo.md"));
    }

    #[test]
    fn rel_kind_of_maps_a_vpath_to_the_page_it_actually_writes() {
        // getting this wrong writes the user's bytes into a DIFFERENT page.
        // "demo" is a page WITH children, so its own body file is /demo/demo.md.
        let f = Fake::new(
            vec![
                page("demo", "md", 1),
                page("demo/hello", "gmi", 1),
                page("demo/other", "md", 1),
                page("top", "md", 1),
            ],
            &[],
        );
        let fs = warm_fs(f.clone());
        let s = fs.st.lock().unwrap();
        let rk = |p: &str| fs.rel_kind_of(&s, p);
        assert_eq!(rk("/demo/demo.md"), ("demo".into(), "md".into()), "the parent's own body");
        assert_eq!(rk("/demo/hello.gmi"), ("demo/hello".into(), "gmi".into()));
        assert_eq!(rk("/demo/other.md"), ("demo/other".into(), "md".into()));
        assert_eq!(rk("/top.md"), ("top".into(), "md".into()));
        assert_eq!(rk("/bare"), ("bare".into(), "hoon".into()), "no extension = a hoon page");
    }

    #[test]
    fn apply_swap_lets_the_recent_ledger_override_a_lagging_snapshot() {
        // The ship acks a save before a brand-new page is visible to page-dump.
        // A snapshot taken in that window must not evict the new page nor
        // resurrect a just-deleted one.
        let mut s = bare_state();
        s.vt.insert(
            "/fresh.md".into(),
            VEntry { kind: VKind::File, node: Some(page("fresh", "md", 2)) },
        );
        s.read_cache.insert("fresh".into(), b"hi".to_vec());
        s.read_cache_bytes = "fresh".len() + 2;
        s.recent.insert("/fresh.md".into(), (Instant::now(), true));
        s.recent.insert("/gone.md".into(), (Instant::now(), false));
        s.recent.insert("/stale.md".into(), (Instant::now() - RECENT_TTL * 2, true));

        let mut vt = HashMap::new();
        vt.insert("/".to_string(), VEntry { kind: VKind::Dir, node: None });
        vt.insert(
            "/gone.md".to_string(),
            VEntry { kind: VKind::File, node: Some(page("gone", "md", 4)) },
        );
        vt.insert(
            "/keep.md".to_string(),
            VEntry { kind: VKind::File, node: Some(page("keep", "md", 4)) },
        );
        let mut cache = HashMap::new();
        cache.insert("gone".to_string(), b"dead".to_vec());
        cache.insert("keep".to_string(), b"live".to_vec());
        let bytes = "gone".len() + 4 + "keep".len() + 4;

        apply_swap(&mut s, Snapshot { vt, cache, bytes, since: None, beacon: None });

        assert!(s.vt.contains_key("/fresh.md"), "a just-created page must survive the snapshot");
        assert_eq!(s.read_cache["fresh"], b"hi", "and keep its cached body");
        assert!(!s.vt.contains_key("/gone.md"), "a just-deleted page must not be resurrected");
        assert!(!s.read_cache.contains_key("gone"), "nor its body");
        assert!(s.vt.contains_key("/keep.md"), "the rest of the snapshot lands");
        assert_eq!(s.read_cache_bytes, "keep".len() + 4 + "fresh".len() + 2);
        assert_eq!(
            s.read_cache_bytes,
            s.read_cache.iter().map(|(k, v)| k.len() + v.len()).sum::<usize>()
        );
        assert!(!s.recent.contains_key("/stale.md"), "the ledger must age out");
        assert!(s.warm && s.vt_ts.is_some());
    }

    #[test]
    fn a_held_page_stays_out_of_every_listing_until_its_delete_goes() {
        let mut s = bare_state();
        s.held.insert("demo".into());
        s.held.insert("gone".into());
        let swap = |s: &mut State, nodes: &[Node]| {
            let vt = build_vt(nodes, |_| "md");
            apply_swap(s, Snapshot { vt, cache: HashMap::new(), bytes: 0, since: None, beacon: None });
        };
        swap(&mut s, &[page("demo", "md", 1), page("demo/zeta", "md", 1), page("other", "md", 1)]);
        assert!(!s.vt.contains_key("/demo/demo.md"), "a held page's own file is not listed again");
        assert!(s.vt.contains_key("/demo") && s.vt.contains_key("/demo/zeta.md") && s.vt.contains_key("/other.md"));
        assert!(s.held.contains("demo") && !s.held.contains("gone"), "one the ship no longer has needs no delete");
        // the pages under it went elsewhere: its file would be beside the folder, and is not listed there either
        swap(&mut s, &[page("demo", "md", 1)]);
        assert!(!s.vt.contains_key("/demo.md") && s.held.contains("demo"));
    }

    #[test]
    fn ensure_fresh_blocks_when_cold_and_polls_only_past_the_ttl() {
        let f = Fake::new(vec![page("note", "md", 3)], &[("note", "old")]);
        let fs = warm_fs(f.clone());
        let dumps = || f.dumps.load(Ordering::SeqCst);
        let after_warm = dumps();

        // steady state: a fresh vtree serves with ZERO network on the FUSE path
        for _ in 0..5 {
            fs.ensure_fresh();
        }
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(dumps(), after_warm, "a fresh vtree must not hit the wire");

        // past the TTL: one background refresh, and it must actually complete
        fs.st.lock().unwrap().vt_ts = Some(Instant::now() - TREE_TTL * 2);
        fs.ensure_fresh();
        wait_until("the background refresh", || !fs.st.lock().unwrap().refresh_pending);
        assert!(dumps() > after_warm, "a stale vtree must refresh");

        // cold: ensure_fresh must BLOCK on the first dump, never return an empty
        // tree (the first ls after mount would show nothing).
        f.delay_ms.store(40, Ordering::SeqCst);
        {
            let mut s = fs.st.lock().unwrap();
            s.warm = false;
            s.vt.clear();
            s.vt_ts = None;
        }
        fs.ensure_fresh();
        let s = fs.st.lock().unwrap();
        assert!(s.warm, "a cold ensure_fresh must block until the first dump lands");
        assert!(s.vt.contains_key("/note.md"), "and return with the tree populated");
    }

    #[test]
    fn a_live_watch_stream_silences_the_ttl_clock() {
        // With the beacon stream up, "5 seconds passed" is not evidence of
        // change — re-dumping on the clock cost the ship ~2.5s of serial
        // event-loop time every time anything touched the mountpoint. The
        // clock only counts while no stream is standing guard, and an
        // explicit invalidation (a bump, or Up after a gap) always wins.
        let f = Fake::new(vec![page("note", "md", 3)], &[("note", "old")]);
        let fs = warm_fs(f.clone());
        let dumps = || f.dumps.load(Ordering::SeqCst);

        // stream up + stale-by-clock: no refresh
        {
            let mut s = fs.st.lock().unwrap();
            s.watch_live = true;
            s.vt_ts = Some(Instant::now() - TREE_TTL * 10);
        }
        let before = dumps();
        fs.ensure_fresh();
        std::thread::sleep(Duration::from_millis(30));
        assert_eq!(dumps(), before, "age alone must not dump while the stream is live");

        // a bump (vt_ts = None, what the watch thread does on Changed/Up)
        // refreshes even with the stream live
        fs.st.lock().unwrap().vt_ts = None;
        fs.ensure_fresh();
        wait_until("the bump refresh", || !fs.st.lock().unwrap().refresh_pending);
        assert!(dumps() > before, "an explicit invalidation must still dump");

        // stream down: the clock is the floor again
        let after_bump = dumps();
        {
            let mut s = fs.st.lock().unwrap();
            s.watch_live = false;
            s.vt_ts = Some(Instant::now() - TREE_TTL * 2);
        }
        fs.ensure_fresh();
        wait_until("the clock refresh", || !fs.st.lock().unwrap().refresh_pending);
        assert!(dumps() > after_bump, "with no stream the TTL poll must come back");
    }

    #[test]
    fn a_dump_in_flight_never_overwrites_a_newer_write() {
        // the stale-swap guard. A refresh that started before a save must not
        // land after it and resurrect the pre-write body.
        let f = Fake::new(vec![page("note", "md", 3)], &[("note", "old")]);
        let fs = warm_fs(f.clone());
        f.entered.store(false, Ordering::SeqCst);
        f.hold.store(true, Ordering::SeqCst);
        fs.st.lock().unwrap().vt_ts = Some(Instant::now() - TREE_TTL * 2);
        fs.ensure_fresh();
        wait_until("the refresh to start", || f.entered.load(Ordering::SeqCst));

        // the user saves while that dump is stalled on the wire
        fs.st.lock().unwrap().handles.insert(1, handle("note", "md", b"NEWER!", true, false));
        fs.commit(1).unwrap();

        f.hold.store(false, Ordering::SeqCst);
        wait_until("the stale refresh", || !fs.st.lock().unwrap().refresh_pending);

        let s = fs.st.lock().unwrap();
        assert_eq!(s.read_cache["note"], b"NEWER!", "a stale snapshot must not undo a write");
        assert_eq!(s.vt["/note.md"].node.as_ref().unwrap().size, 6);
    }

    #[test]
    fn an_external_change_discards_an_in_flight_dump() {
        // The third swapper hazard: a dump whose snapshot the pier produced
        // BEFORE an external edit, landing AFTER the watch thread invalidated.
        // Only write_gen guards swaps, so the watch handler must bump it —
        // otherwise the stale swap resets vt_ts, watch_live silences the TTL
        // clock, and the mount serves the pre-edit tree until the next bump.
        let f = Fake::new(vec![page("note", "md", 3)], &[("note", "old")]);
        let fs = warm_fs(f.clone());
        f.entered.store(false, Ordering::SeqCst);
        f.hold.store(true, Ordering::SeqCst);
        {
            let mut s = fs.st.lock().unwrap();
            s.watch_live = true;
            s.vt_ts = None; // a known change: kicks the background dump
        }
        fs.ensure_fresh();
        wait_until("the refresh to start", || f.entered.load(Ordering::SeqCst));

        // the beacon fires mid-flight: the watch handler's own code
        invalidate(&mut fs.st.lock().unwrap());
        {
            // A change used to empty the cache, which made the next refresh
            // download every body again. Now the bodies stay, marked stale:
            // no read serves one, and the next swap keeps the ones the
            // server says are unchanged.
            let s = fs.st.lock().unwrap();
            assert_eq!(s.read_cache["note"], b"old", "a change must not drop the body");
            assert!(s.stale.contains("note"), "but it must mark it stale");
            assert_eq!(
                s.read_cache_bytes,
                s.read_cache.iter().map(|(k, v)| k.len() + v.len()).sum::<usize>()
            );
        }

        f.hold.store(false, Ordering::SeqCst);
        wait_until("the stale dump", || !fs.st.lock().unwrap().refresh_pending);

        let s = fs.st.lock().unwrap();
        assert!(s.vt_ts.is_none(),
            "a dump that raced an external change must not resurrect vt_ts");
        assert!(s.stale.contains("note"), "nor clear the stale mark its snapshot predates");
    }

    /// A cache as one dump left it: three bodies tagged with the revs that
    /// dump reported, one the mount saved itself since (untagged), and an
    /// external change marking all of them stale. Plus the next answer's
    /// tree, which lists every page but inlines only `fresh`.
    fn cache_before_and_answer_after() -> (State, HashMap<String, VEntry>, HashMap<String, Vec<u8>>, usize) {
        let mut s = bare_state();
        for (rel, body, rev) in [("same", "kept", 3), ("moved", "old", 3), ("gone", "bye", 1)] {
            s.cache_put(rel, body.as_bytes().to_vec());
            s.body_rev.insert(rel.into(), rev);
        }
        s.cache_put("saved", b"mine".to_vec());
        invalidate(&mut s);
        let at = |rel: &str, rev, size| Node { rev: Some(rev), ..page(rel, "md", size) };
        let nodes = vec![
            at("same", 3, 999), // a reported size that disagrees with the bytes
            at("moved", 4, 3),
            at("saved", 2, 4),
            at("fresh", 1, 3),
        ];
        let vt = build_vt(&nodes, |_| "md");
        let mut cache = HashMap::new();
        cache.insert("fresh".to_string(), b"new".to_vec());
        (s, vt, cache, "fresh".len() + 3)
    }

    #[test]
    fn a_since_swap_keeps_unchanged_bodies_and_drops_changed_ones() {
        let (mut s, vt, cache, bytes) = cache_before_and_answer_after();
        let snap = Snapshot { vt, cache, bytes, since: Some("T2".into()), beacon: Some("B".into()) };
        apply_swap(&mut s, snap);

        assert_eq!(s.read_cache["same"], b"kept", "same rev: keep it, don't download it again");
        assert!(!s.read_cache.contains_key("moved"), "its rev moved: read it on demand");
        assert!(!s.read_cache.contains_key("saved"), "untagged: nothing vouches for its rev");
        assert!(!s.read_cache.contains_key("gone"), "no longer listed: deleted");
        assert_eq!(s.read_cache["fresh"], b"new", "an inlined body lands as before");
        assert_eq!(s.body_rev, HashMap::from([("same".into(), 3), ("fresh".into(), 1)]));
        assert!(s.stale.is_empty(), "everything left is as of this snapshot");
        assert_eq!(
            s.vt["/same.md"].node.as_ref().unwrap().size,
            4,
            "st_size comes from the bytes a read will serve, never a reported size"
        );
        assert_eq!(
            s.read_cache_bytes,
            s.read_cache.iter().map(|(k, v)| k.len() + v.len()).sum::<usize>()
        );
        assert_eq!(s.since.as_deref(), Some("T2"), "the next dump sends this back");
        assert_eq!(s.beacon_seen.as_deref(), Some("B"));
    }

    #[test]
    fn an_answer_with_no_since_token_is_taken_whole_like_before() {
        // An old ship ignores `since` and sends no token back. Its answer is
        // the whole tree, so a page listed without a body is an oversized
        // one, read on demand: nothing is kept, matching rev or not.
        let (mut s, vt, cache, bytes) = cache_before_and_answer_after();
        apply_swap(&mut s, Snapshot { vt, cache, bytes, since: None, beacon: None });
        assert_eq!(s.read_cache.keys().collect::<Vec<_>>(), vec!["fresh"]);
        assert_eq!(s.read_cache_bytes, "fresh".len() + 3);
        assert!(s.since.is_none(), "so the next dump is a plain one again");
    }

    #[test]
    fn the_next_dump_sends_back_the_last_token_and_only_changes_travel() {
        let tok = "1234567890".repeat(6); // longer than any integer type
        let f = Fake::new(vec![page("a", "md", 2), page("b", "md", 2)], &[("a", "aa"), ("b", "bb")]);
        *f.token.lock().unwrap() = Some(tok.clone());
        let fs = warm_fs(f.clone());
        assert_eq!(f.sent(), vec![None], "the first dump of a mount is a plain one");

        // b is edited elsewhere and the watch stream says so
        f.edit("b", "BB!");
        invalidate(&mut fs.st.lock().unwrap());
        fs.ensure_fresh();
        wait_until("the refresh", || !fs.st.lock().unwrap().refresh_pending);

        assert_eq!(f.sent(), vec![None, Some(tok)]);
        assert_eq!(fs.body("a").unwrap(), b"aa", "unchanged: kept from the last dump");
        assert_eq!(fs.body("b").unwrap(), b"BB!", "changed: the answer carried it");
        assert_eq!(f.reads.load(Ordering::SeqCst), 0, "and neither cost a page-source");
    }

    #[test]
    fn an_old_ship_is_never_sent_a_token() {
        // no token back from the first answer: every later dump is plain,
        // and a stale body is replaced by the whole answer, as before
        let f = Fake::new(vec![page("a", "md", 2)], &[("a", "aa")]);
        let fs = warm_fs(f.clone());
        f.edit("a", "AA!");
        invalidate(&mut fs.st.lock().unwrap());
        fs.ensure_fresh();
        wait_until("the refresh", || !fs.st.lock().unwrap().refresh_pending);
        assert_eq!(f.sent(), vec![None, None]);
        assert_eq!(fs.body("a").unwrap(), b"AA!");
        assert_eq!(f.reads.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn a_stale_body_is_never_served() {
        // marked, not dropped, but a read still treats it as a miss: with no
        // dump in flight to wait for, that is a page-source, and the fresh
        // bytes replace the stale ones
        let f = Fake::new(vec![page("note", "md", 3)], &[("note", "old")]);
        let fs = warm_fs(f.clone());
        f.edit("note", "new!");
        invalidate(&mut fs.st.lock().unwrap());
        assert_eq!(fs.body("note").unwrap(), b"new!");
        assert_eq!(fs.body("note").unwrap(), b"new!");
        assert_eq!(f.reads.load(Ordering::SeqCst), 1, "fetched once, then cached fresh");
        let s = fs.st.lock().unwrap();
        assert!(!s.stale.contains("note"));
        assert_eq!(s.read_cache_bytes, "note".len() + 4);
    }

    #[test]
    fn a_miss_waits_for_the_dump_in_flight_instead_of_reading_alone() {
        // `grep -r` on a tree that is refreshing: every open misses. Each
        // miss used to send its own page-source, one at a time on the only
        // FUSE thread. Now it waits for the dump that is already coming.
        let f = Fake::new(vec![page("note", "md", 3)], &[("note", "old")]);
        let fs = warm_fs(f.clone());
        f.edit("note", "new!");
        f.entered.store(false, Ordering::SeqCst);
        f.hold.store(true, Ordering::SeqCst);
        invalidate(&mut fs.st.lock().unwrap());
        fs.ensure_fresh();
        wait_until("the refresh to start", || f.entered.load(Ordering::SeqCst));

        std::thread::scope(|sc| {
            let r = sc.spawn(|| fs.body("note"));
            std::thread::sleep(Duration::from_millis(30));
            f.hold.store(false, Ordering::SeqCst);
            assert_eq!(r.join().unwrap().unwrap(), b"new!");
        });
        assert_eq!(f.reads.load(Ordering::SeqCst), 0, "the dump brought it: no page-source");
    }

    #[test]
    fn a_miss_the_dump_did_not_bring_is_read_once_it_lands() {
        // an oversized page is never inlined: the waiter wakes when the dump
        // lands without it and reads it itself, exactly once
        let f = Fake::new(vec![page("big", "md", 3)], &[("big", "BIG")]);
        f.no_inline.store(true, Ordering::SeqCst);
        let fs = warm_fs(f.clone());
        f.entered.store(false, Ordering::SeqCst);
        f.hold.store(true, Ordering::SeqCst);
        fs.st.lock().unwrap().vt_ts = None;
        fs.ensure_fresh();
        wait_until("the refresh to start", || f.entered.load(Ordering::SeqCst));

        std::thread::scope(|sc| {
            let r = sc.spawn(|| fs.body("big"));
            std::thread::sleep(Duration::from_millis(30));
            assert_eq!(f.reads.load(Ordering::SeqCst), 0, "parked on the dump, not on the wire");
            f.hold.store(false, Ordering::SeqCst);
            assert_eq!(r.join().unwrap().unwrap(), b"BIG");
        });
        assert_eq!(f.reads.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_clock_refresh_asks_the_change_token_before_dumping() {
        let f = Fake::new(vec![page("note", "md", 3)], &[("note", "old")]);
        *f.beacon.lock().unwrap() = Some("7".into());
        let fs = warm_fs(f.clone());
        assert_eq!(fs.st.lock().unwrap().beacon_seen.as_deref(), Some("7"));
        let dumps = || f.dumps.load(Ordering::SeqCst);
        let aged = || fs.st.lock().unwrap().vt_ts = Some(Instant::now() - TREE_TTL * 2);
        let refresh = || {
            fs.ensure_fresh();
            wait_until("the refresh", || !fs.st.lock().unwrap().refresh_pending);
        };
        let d0 = dumps();

        // nothing moved: one probe, no dump, and the clock starts over
        aged();
        refresh();
        assert_eq!(dumps(), d0, "an unchanged token must not cost a page-dump");
        assert!(fs.st.lock().unwrap().vt_ts.unwrap().elapsed() < TREE_TTL);

        // the token moved: dump, and remember the new one
        *f.beacon.lock().unwrap() = Some("8".into());
        aged();
        refresh();
        assert_eq!(dumps(), d0 + 1);
        assert_eq!(fs.st.lock().unwrap().beacon_seen.as_deref(), Some("8"));

        // a known change (a write through the mount) dumps whatever the token
        fs.st.lock().unwrap().vt_ts = None;
        refresh();
        assert_eq!(dumps(), d0 + 2);

        // no token (an old ship 404s beacon-rev): every clock refresh dumps,
        // and two missing tokens are never "the same"
        *f.beacon.lock().unwrap() = None;
        for n in 3..5 {
            aged();
            refresh();
            assert_eq!(dumps(), d0 + n);
        }
    }

    #[test]
    fn a_skipped_dump_never_revalidates_a_tree_invalidated_meanwhile() {
        // The probe is on the wire, the token will match, and meanwhile the
        // backup rename sets vt_ts = None WITHOUT moving write_gen. Restarting
        // the clock on the probe's word would swallow that invalidation.
        let f = Fake::new(vec![page("note", "md", 3)], &[("note", "old")]);
        *f.beacon.lock().unwrap() = Some("7".into());
        let fs = warm_fs(f.clone());
        let probes = f.probes.load(Ordering::SeqCst);
        f.hold_probe.store(true, Ordering::SeqCst);
        fs.st.lock().unwrap().vt_ts = Some(Instant::now() - TREE_TTL * 2);
        fs.ensure_fresh();
        wait_until("the probe", || f.probes.load(Ordering::SeqCst) > probes);
        fs.st.lock().unwrap().vt_ts = None;
        f.hold_probe.store(false, Ordering::SeqCst);
        wait_until("the skipped refresh", || !fs.st.lock().unwrap().refresh_pending);
        assert!(fs.st.lock().unwrap().vt_ts.is_none(), "the invalidation must survive the skip");
    }

    #[test]
    fn a_cold_blocking_dump_never_undoes_a_write_that_beat_it() {
        // The same stale-swap guard, on the OTHER swapper. Found by the shuttle
        // harness (src/core_shuttle.rs), which permuted a cold refresh_blocking
        // against a concurrent save and caught the pre-write body coming back.
        // Before the fix, refresh_blocking applied its snapshot unconditionally.
        let f = Fake::new(vec![page("note", "md", 3)], &[("note", "old")]);
        let fs = warm_fs(f.clone());
        // back to cold, as if the mount's first dump had failed: nothing is
        // warm, yet a save still works and still moves write_gen
        {
            let mut s = fs.st.lock().unwrap();
            s.warm = false;
            s.vt.clear();
            s.vt_ts = None;
        }
        f.entered.store(false, Ordering::SeqCst);
        f.hold.store(true, Ordering::SeqCst);

        std::thread::scope(|sc| {
            sc.spawn(|| fs.ensure_fresh()); // cold -> refresh_blocking, stalls mid-dump
            wait_until("the cold dump to snapshot the ship", || f.entered.load(Ordering::SeqCst));
            // the user saves while that snapshot sits on the wire
            fs.st.lock().unwrap().handles.insert(1, handle("note", "md", b"NEWER!", true, false));
            fs.commit(1).unwrap();
            f.hold.store(false, Ordering::SeqCst);
        });

        let s = fs.st.lock().unwrap();
        assert_eq!(s.read_cache["note"], b"NEWER!", "a cold dump must not undo a save");
        assert_eq!(s.vt["/note.md"].node.as_ref().unwrap().size, 6);
        // and the cold path still has to end warm: it is the one that makes the
        // first ls after mount non-empty, so a discarded snapshot must retry
        assert!(s.warm, "a discarded cold snapshot must be retried, not given up on");
    }

    #[test]
    fn open_size_reports_the_live_buffer_for_the_right_rel() {
        // an open handle's buffer is the authoritative size. Reporting another
        // file's (or none) makes an append seek to a stale offset.
        let mut s = bare_state();
        s.handles.insert(1, handle("a", "md", &[0; 7], false, false));
        s.handles.insert(2, handle("b", "md", &[0; 3], true, false));
        assert_eq!(open_size(&s, "a"), Some(7));
        assert_eq!(open_size(&s, "b"), Some(3));
        assert_eq!(open_size(&s, "c"), None, "no open handle: fall back to the vtree size");
    }

    #[test]
    fn a_closed_handle_not_yet_released_does_not_answer_for_the_size() {
        // RELEASE is async and can come out of order: the newest handle goes
        // while an older one that is closed too stays a moment longer. Its
        // buffer is from before the save, and an append seeked to its end.
        let mut s = bare_state();
        let mut reader = handle("a", "md", &[0; 8], false, false);
        reader.writable = false;
        reader.flushed = true;
        s.handles.insert(1, reader);
        let mut writer = handle("a", "md", &[0; 12], false, false);
        writer.flushed = true;
        s.handles.insert(2, writer);
        assert_eq!(open_size(&s, "a"), None, "both are closed: the published size is the answer");
        // one whose save failed still holds the only copy
        s.handles.get_mut(&2).unwrap().dirty = true;
        assert_eq!(open_size(&s, "a"), Some(12));
    }

    /// `demo` held with nothing under it: what a release pass acts on.
    fn free_held() -> (Arc<Fake>, Arc<GrubberyFs>) {
        let f = Fake::new(vec![page("demo", "md", 1), page("demo/kid", "md", 1)], &[("demo", "p"), ("demo/kid", "k")]);
        let fs = Arc::new(warm_fs(f.clone()));
        let ino = ino_of(&fs, "/demo");
        fs.unlink_in(ino, "demo.md").unwrap();
        f.nodes.lock().unwrap().retain(|n| n.rel != "demo/kid");
        fs.st.lock().unwrap().vt.remove("/demo/kid.md");
        (f, fs)
    }

    /// Runs `op` on a second thread and gives it time to finish. It must be
    /// able to block: the caller is inside a pass, and `op` may wait for it.
    fn beside(
        fs: &Arc<GrubberyFs>,
        op: impl FnOnce(&GrubberyFs) + Send + 'static,
    ) -> (Box<dyn FnOnce() + Send>, std::sync::mpsc::Receiver<()>) {
        let (tx, rx) = std::sync::mpsc::channel();
        let fs = fs.clone();
        let hook = Box::new(move || {
            std::thread::spawn(move || {
                op(&fs);
                let _ = tx.send(());
            });
            std::thread::sleep(Duration::from_millis(100));
        });
        (hook, rx)
    }

    #[test]
    fn two_passes_at_once_send_a_held_pages_delete_once() {
        // the FUSE thread and a background refresh both release held pages
        let (f, fs) = free_held();
        let (hook, done) = beside(&fs, |fs| fs.release_held());
        *f.during_list.lock().unwrap() = Some(hook);
        fs.release_held();
        done.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(f.log(), ["delete demo"]);
    }

    #[test]
    fn an_rmdir_beside_a_pass_does_not_send_the_delete_again() {
        let (f, fs) = free_held();
        let (hook, done) = beside(&fs, |fs| fs.rmdir_in(1, "demo").unwrap());
        *f.during_delete.lock().unwrap() = Some(hook);
        fs.release_held();
        done.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(f.log(), ["delete demo"]);
    }

    #[test]
    fn a_page_written_again_beside_a_pass_is_not_deleted() {
        for in_delete in [false, true] {
            let (f, fs) = free_held();
            let ino = ino_of(&fs, "/demo");
            let (hook, done) = beside(&fs, move |fs| {
                let (_, _, fh) = fs.create_in(ino, "demo.md").unwrap();
                write_through(fs, fh, b"again");
                fs.release_fh(fh).unwrap();
            });
            *(if in_delete { &f.during_delete } else { &f.during_list }).lock().unwrap() = Some(hook);
            fs.release_held();
            done.recv_timeout(Duration::from_secs(5)).unwrap();
            assert_eq!(
                f.bodies.lock().unwrap().get("demo").map(Vec::as_slice),
                Some(&b"again"[..]),
                "in_delete={in_delete}: {:?}",
                f.log()
            );
        }
    }

    // ---------- truncate, release and the writer's base ----------

    fn ino_of(fs: &GrubberyFs, path: &str) -> u64 {
        ino_for(&mut fs.st.lock().unwrap(), path)
    }

    fn scratch_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "lattice-fs-recovery-{tag}-{}-{}",
            std::process::id(),
            unique_stamp()
        ));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn quick(fs: GrubberyFs, dir: &std::path::Path) -> GrubberyFs {
        let mut fs = fs.with_recovery_dir(dir);
        fs.retry_wait = Duration::ZERO;
        fs
    }

    fn kept(dir: &std::path::Path) -> Vec<(String, Vec<u8>)> {
        let Ok(rd) = std::fs::read_dir(dir) else { return vec![] };
        let mut v: Vec<(String, Vec<u8>)> = rd
            .map(|e| e.unwrap())
            .map(|e| (e.file_name().into_string().unwrap(), std::fs::read(e.path()).unwrap()))
            .collect();
        v.sort();
        v
    }

    fn write_through(fs: &GrubberyFs, fh: u64, data: &[u8]) {
        let mut s = fs.st.lock().unwrap();
        let h = s.handles.get_mut(&fh).unwrap();
        h.buf.clear();
        write_buf(h, 0, data).unwrap();
    }

    fn ship_body(f: &Fake, rel: &str) -> Vec<u8> {
        f.bodies.lock().unwrap()[rel].clone()
    }

    #[test]
    fn a_path_truncate_lands_at_once_and_no_later_open_saves_it() {
        // truncate(2) with no writer open. It used to wait for the next open
        // of the file, ANY open, to apply it and mark that handle dirty. So
        // a backup tool reading the file a day later saved it empty, over
        // whatever the page held by then.
        let f = Fake::new(vec![page("note", "md", 5)], &[("note", "hello")]);
        let fs = warm_fs(f.clone());
        let ino = ino_of(&fs, "/note.md");
        for i in 0..500 {
            let fh = fs.open_fh(ino, true).unwrap();
            write_through(&fs, fh, format!("version {i}").as_bytes());
            fs.release_fh(fh).unwrap();
            // a reader open across the truncate, as a viewer would be
            let reader = fs.open_fh(ino, false).unwrap();

            fs.truncate(ino, 0, None).unwrap();
            assert_eq!(ship_body(&f, "note"), b"", "round {i}: the truncate never reached the ship");
            assert_eq!(fs.body("note").unwrap(), b"", "round {i}: a reader still sees the old bytes");

            // the page moves on elsewhere. Nothing this mount opens to READ
            // may write over it, and the reader's close least of all.
            f.edit("note", &format!("remote {i}"));
            fs.release_fh(reader).unwrap();
            let late = fs.open_fh(ino, false).unwrap();
            fs.release_fh(late).unwrap();
            assert_eq!(
                ship_body(&f, "note"),
                format!("remote {i}").as_bytes(),
                "round {i}: a read-only open saved a truncate over a later edit"
            );
            // the next round reads what the ship holds now
            invalidate(&mut fs.st.lock().unwrap());
        }
    }

    #[test]
    fn a_truncate_goes_to_a_live_writer_never_a_reader() {
        // the O_TRUNC case: the kernel's SETATTR carries no fh, and the
        // writer that just opened takes it. Nothing reaches the ship until
        // that writer saves.
        let f = Fake::new(vec![page("note", "md", 5)], &[("note", "hello")]);
        let fs = warm_fs(f.clone());
        let ino = ino_of(&fs, "/note.md");
        for i in 0..500 {
            let reader = fs.open_fh(ino, false).unwrap();
            let w = fs.open_fh(ino, true).unwrap();
            let writes = f.log().len();
            fs.truncate(ino, 0, None).unwrap();
            // and an explicit fh on the reader is no way round it
            fs.truncate(ino, 0, Some(reader)).unwrap();
            assert_eq!(f.log().len(), writes, "round {i}: a truncate with a writer open was saved");
            {
                let s = fs.st.lock().unwrap();
                assert!(!s.handles[&reader].dirty, "round {i}: the reader took the truncate");
                assert!(s.handles[&w].dirty && s.handles[&w].buf.is_empty());
            }
            {
                let mut s = fs.st.lock().unwrap();
                write_buf(s.handles.get_mut(&w).unwrap(), 0, format!("after {i}").as_bytes()).unwrap();
            }
            fs.release_fh(w).unwrap();
            fs.release_fh(reader).unwrap();
            assert_eq!(ship_body(&f, "note"), format!("after {i}").as_bytes());
        }
    }

    #[test]
    fn release_keeps_a_buffer_the_ship_would_not_take() {
        let dir = scratch_dir("release");
        let f = Fake::new(vec![page("d/note", "md", 3)], &[("d/note", "old")]);
        let fs = quick(warm_fs(f.clone()), &dir);
        let ino = ino_of(&fs, "/d/note.md");

        // the ship down for good: tried RELEASE_TRIES times, then kept
        f.fail_write.store(true, Ordering::SeqCst);
        for i in 0..500 {
            let fh = fs.open_fh(ino, true).unwrap();
            write_through(&fs, fh, format!("precious {i}").as_bytes());
            let tried = f.writes_tried.load(Ordering::SeqCst);
            assert_eq!(fs.release_fh(fh).unwrap_err().errno, libc::EIO);
            assert_eq!(f.writes_tried.load(Ordering::SeqCst) - tried, 3, "tried once and again twice");
            assert!(fs.st.lock().unwrap().handles.is_empty());
        }
        let k = kept(&dir);
        assert_eq!(k.len(), 500, "a buffer was dropped with its handle");
        for (name, _) in &k {
            assert!(name.starts_with("d%2Fnote.") && name.ends_with(".md"), "{name}");
        }
        let mut bodies: Vec<String> = k.iter().map(|(_, b)| String::from_utf8(b.clone()).unwrap()).collect();
        bodies.sort();
        let mut want: Vec<String> = (0..500).map(|i| format!("precious {i}")).collect();
        want.sort();
        assert_eq!(bodies, want);
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(dir.join(&k[0].0)).unwrap().permissions().mode();
        assert_eq!(mode & 0o077, 0, "a kept page is readable by others");
        f.fail_write.store(false, Ordering::SeqCst);

        // a blip: the retry lands it, and nothing is kept
        f.fail_next.store(2, Ordering::SeqCst);
        let fh = fs.open_fh(ino, true).unwrap();
        write_through(&fs, fh, b"landed");
        fs.release_fh(fh).unwrap();
        assert_eq!(ship_body(&f, "d/note"), b"landed");
        assert_eq!(kept(&dir).len(), 500);

        // a refusal is not retried, and is kept too
        f.moved_write.store(true, Ordering::SeqCst);
        let fh = fs.open_fh(ino, true).unwrap();
        write_through(&fs, fh, b"moved");
        let tried = f.writes_tried.load(Ordering::SeqCst);
        assert_eq!(fs.release_fh(fh).unwrap_err().errno, libc::ENOENT);
        assert_eq!(f.writes_tried.load(Ordering::SeqCst) - tried, 1);
        assert_eq!(kept(&dir).len(), 501);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_writer_claims_the_rev_it_opened_and_a_conflict_is_kept_aside() {
        let dir = scratch_dir("conflict");
        let f = Fake::new(vec![page("note", "md", 3)], &[("note", "old")]);
        f.strict_base.store(true, Ordering::SeqCst);
        let fs = quick(warm_fs(f.clone()), &dir);
        let ino = ino_of(&fs, "/note.md");

        // saves claim the rev each one makes: no false conflict on the
        // second save of a handle, nor for the next handle opened
        let fh = fs.open_fh(ino, true).unwrap();
        write_through(&fs, fh, b"a");
        fs.commit(fh).unwrap();
        write_through(&fs, fh, b"b");
        fs.release_fh(fh).unwrap();
        let fh = fs.open_fh(ino, true).unwrap();
        write_through(&fs, fh, b"c");
        fs.release_fh(fh).unwrap();
        assert_eq!(ship_body(&f, "note"), b"c");
        assert_eq!(*f.bases.lock().unwrap(), vec![Some(1), Some(2), Some(3)]);

        // the page moves on while a writer holds it: the writer's text is
        // kept beside it and the newer page is left alone
        for i in 0..500 {
            let fh = fs.open_fh(ino, true).unwrap();
            f.edit("note", &format!("theirs {i}"));
            write_through(&fs, fh, format!("mine {i}").as_bytes());
            assert_eq!(fs.release_fh(fh).unwrap_err().errno, libc::EEXIST);
            assert_eq!(ship_body(&f, "note"), format!("theirs {i}").as_bytes(), "round {i}: overwritten");
            invalidate(&mut fs.st.lock().unwrap());
        }
        let copies: Vec<Vec<u8>> = f
            .bodies
            .lock()
            .unwrap()
            .iter()
            .filter(|(k, _)| k.starts_with("note.conflict-"))
            .map(|(_, v)| v.clone())
            .collect();
        assert_eq!(copies.len(), 500, "a conflict copy was lost or shared a name");
        assert!(copies.contains(&b"mine 499".to_vec()));
        assert!(kept(&dir).is_empty(), "a copy the ship took also went to the recovery dir");

        // the ship refusing the copy too: the recovery dir has it
        let fh = fs.open_fh(ino, true).unwrap();
        f.edit("note", "theirs again");
        write_through(&fs, fh, b"mine, last");
        f.fail_write.store(true, Ordering::SeqCst);
        assert!(fs.release_fh(fh).is_err());
        assert_eq!(kept(&dir).iter().map(|(_, b)| b.clone()).collect::<Vec<_>>(), vec![b"mine, last".to_vec()]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_name_that_is_not_utf8_is_refused() {
        use std::os::unix::ffi::OsStrExt;
        assert_eq!(fs_name(OsStr::from_bytes(b"caf\xe9.md")), Err(libc::EILSEQ));
        assert_eq!(fs_name(OsStr::new("caf\u{e9}.md")), Ok("caf\u{e9}.md".to_string()));
    }

    #[test]
    fn a_decomposed_name_is_the_composed_one() {
        assert_eq!(fs_name(OsStr::new("cafe\u{301}.md")), Ok("caf\u{e9}.md".to_string()));
        assert_eq!(fs_name(OsStr::new("plain.md")), Ok("plain.md".to_string()));
    }

    #[test]
    fn ino_is_stable_per_path_and_never_reused() {
        let mut s = bare_state();
        let a = ino_for(&mut s, "/a.md");
        let b = ino_for(&mut s, "/b.md");
        let c = ino_for(&mut s, "/c.md");
        assert_eq!(ino_for(&mut s, "/a.md"), a, "an inode must not move under a path");
        assert!(a != b && b != c && a != c, "two paths must never share an inode");
        assert!(a >= 2 && b >= 2 && c >= 2, "1 is reserved for the root");
        assert_eq!(s.to_path[&a], "/a.md");
        assert_eq!(s.to_ino["/c.md"], c);
    }

    #[test]
    fn timestamps_are_real_wall_clock() {
        assert_eq!(to_systime(1_000_000), UNIX_EPOCH + Duration::from_secs(1_000_000));
        // a node with no usable mtime gets "now", never the epoch: an epoch
        // mtime makes make/rsync/editors treat every file as decades stale
        let secs = |t: SystemTime| t.duration_since(UNIX_EPOCH).unwrap().as_secs();
        assert!(secs(to_systime(0)) > 1_700_000_000);
        assert!(secs(to_systime(-5)) > 1_700_000_000);
        assert!(now_secs() > 1_700_000_000);
    }

    #[test]
    fn cap_bodies_keeps_the_most_files_and_admits_an_exact_fit() {
        // smallest-first: under a 25-byte cap "bbbb" (4+5) is kept and "a"
        // (1+20) dropped, so the cache holds as many whole files as fit
        let mut b = HashMap::new();
        b.insert("a".to_string(), vec![0u8; 20]);
        b.insert("bbbb".to_string(), vec![0u8; 5]);
        let (cache, bytes) = cap_bodies(b, 25);
        assert_eq!(cache.keys().cloned().collect::<Vec<_>>(), vec!["bbbb".to_string()]);
        assert_eq!(bytes, 9);
        // an entry that fills the cap EXACTLY is kept, not dropped
        let mut b = HashMap::new();
        b.insert("ab".to_string(), vec![0u8; 8]);
        let (cache, bytes) = cap_bodies(b, 10);
        assert_eq!(cache.len(), 1);
        assert_eq!(bytes, 10);
        // and the ceiling itself stays a real bound: small enough that a huge
        // tree can't OOM the client, large enough that the cache still works
        // (a byte-scale ceiling silently turns every read into a round trip)
        assert!(
            (64 << 20..=1 << 30).contains(&READ_CACHE_MAX),
            "READ_CACHE_MAX = {READ_CACHE_MAX} is not a sane memory ceiling"
        );
    }

    // ---------- regression tests for surgical bug fixes ----------

    #[test]
    fn apply_swap_drops_held_entry_when_only_a_pure_folder_remains() {
        let mut s = bare_state();
        s.held.insert("demo".into());
        let vt = build_vt(&[vdir("demo"), page("demo/kid", "md", 1)], |_| "md");
        apply_swap(&mut s, Snapshot { vt, cache: HashMap::new(), bytes: 0, since: None, beacon: None });
        assert!(
            !s.held.contains("demo"),
            "a pure folder with the same rel must not keep a stale entry in s.held"
        );
    }

    #[test]
    fn unlink_and_rename_check_live_ship_before_deleting_or_moving_a_file() {
        let f = Fake::new(vec![page("demo", "md", 3)], &[("demo", "old")]);
        let fs = warm_fs(f.clone());
        // Another client adds a child under demo while our vtree is still fresh.
        f.nodes.lock().unwrap().push(page("demo/late", "md", 4));
        f.bodies.lock().unwrap().insert("demo/late".into(), b"late".to_vec());

        let e = fs.rename_in(1, "demo.md", 1, "moved.md", RenameFlags::empty()).unwrap_err();
        assert_eq!(e, libc::ENOTEMPTY, "rename must refuse when ship has remote children");
        assert!(f.log().is_empty(), "no mv may reach the ship");

        fs.unlink_in(1, "demo.md").unwrap();
        assert!(f.log().is_empty(), "unlink must hold instead of deleting remote children");
        let s = fs.st.lock().unwrap();
        assert!(s.held.contains("demo"));
        assert!(!s.vt.contains_key("/demo.md"));
    }

    #[test]
    fn recreating_a_held_page_as_empty_keeps_it_held_until_commit_and_seeds_newline() {
        let dir = scratch_dir("held-empty");
        let f = Fake::new(
            vec![page("demo", "md", 3), page("demo/kid", "md", 3)],
            &[("demo", "old"), ("demo/kid", "kid")],
        );
        let fs = quick(warm_fs(f.clone()), &dir);
        let demo_ino = ino_of(&fs, "/demo");

        // Unlink demo/demo.md while demo/kid exists -> demo is held.
        fs.unlink_in(demo_ino, "demo.md").unwrap();
        assert!(fs.st.lock().unwrap().held.contains("demo"));

        // Recreating demo/demo.md must keep "demo" in s.held until commit lands.
        let (_, ttl, fh) = fs.create_in(demo_ino, "demo.md").unwrap();
        assert_eq!(ttl, FILE_TTL);
        {
            let s = fs.st.lock().unwrap();
            assert!(s.held.contains("demo"), "must stay held before commit");
            assert!(!s.handles[&fh].new && s.handles[&fh].recreate);
        }

        // Deleting demo/kid while the writer handle is open must not delete demo.
        fs.unlink_in(demo_ino, "kid.md").unwrap();
        assert!(f.bodies.lock().unwrap().contains_key("demo"), "open writer must block release_held");

        // If the recreate fails at release, demo stays held and its optimistic file is removed.
        f.fail_write.store(true, Ordering::SeqCst);
        assert!(fs.release_fh(fh).is_err());
        {
            let s = fs.st.lock().unwrap();
            assert!(s.held.contains("demo"), "failed commit must keep demo held");
            assert!(!s.vt.contains_key("/demo/demo.md"));
        }

        // Now recreate as empty and commit cleanly: must seed "\n" with new=false and clear s.held.
        f.fail_write.store(false, Ordering::SeqCst);
        let (_, _, fh2) = fs.create_in(demo_ino, "demo.md").unwrap();
        fs.release_fh(fh2).unwrap();
        assert!(!fs.st.lock().unwrap().held.contains("demo"));
        assert_eq!(ship_body(&f, "demo"), b"\n");
        assert!(f.log().iter().any(|l| l == "write demo md \n new=false"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rmdir_fast_path_ghost_dir_and_external_swap_release_held_pages() {
        // 1. Ghost dir survives lookup past dentry TTL and swap, while hidden from vt,
        //    and rmdir succeeds without a second delete.
        let f = Fake::new(
            vec![page("demo", "md", 1), page("demo/kid", "md", 1)],
            &[("demo", "p"), ("demo/kid", "k")],
        );
        let fs = warm_fs(f.clone());
        let demo_ino = ino_of(&fs, "/demo");
        fs.unlink_in(demo_ino, "demo.md").unwrap();
        fs.unlink_in(demo_ino, "kid.md").unwrap();
        assert_eq!(f.log(), vec!["delete demo/kid", "delete demo"]);
        // Simulate a background refresh landing before rm -r calls rmdir.
        {
            let mut s = fs.st.lock().unwrap();
            let vt = build_vt(&[], |_| "md");
            apply_swap(&mut s, Snapshot { vt, cache: HashMap::new(), bytes: 0, since: None, beacon: None });
            assert!(!s.vt.contains_key("/demo"), "readdir hides /demo immediately");
            let (attr, ttl) = fs.attr_for(&mut s, "/demo", None).unwrap();
            assert_eq!(attr.kind, FileType::Directory);
            assert_eq!(ttl, FILE_TTL);
        }
        fs.rmdir_in(1, "demo").unwrap();
        assert_eq!(f.log().len(), 2, "rmdir of ghost dir must not send a second delete");
        assert_eq!(fs.attr_for(&mut fs.st.lock().unwrap(), "/demo", None).unwrap_err(), libc::ENOENT);

        // 2. rmdir's s.recent early-return path calls release_held() for nested held parents.
        let f2 = Fake::new(
            vec![page("top", "md", 1), page("top/sub", "md", 1)],
            &[("top", "t"), ("top/sub", "s")],
        );
        let fs2 = warm_fs(f2.clone());
        let top_ino = ino_of(&fs2, "/top");
        fs2.unlink_in(top_ino, "top.md").unwrap();
        // Pretend top/sub was just deleted and left a recent tombstone directory.
        f2.nodes.lock().unwrap().retain(|n| n.rel != "top/sub");
        {
            let mut s = fs2.st.lock().unwrap();
            s.vt.remove("/top/sub.md");
            s.vt.insert("/top/sub".into(), VEntry { kind: VKind::Dir, node: None });
            s.recent.insert("/top/sub".into(), (Instant::now(), false));
        }
        fs2.rmdir_in(top_ino, "sub").unwrap();
        assert_eq!(f2.log(), vec!["delete top"], "rmdir early-return must release parent held page");
        assert!(!fs2.st.lock().unwrap().held.contains("top"));

        // 3. apply_swap in background refresh triggers release_held off-lock when
        //    an external client deleted the last child under a held page.
        let f3 = Fake::new(
            vec![page("ext", "md", 1), page("ext/kid", "md", 1)],
            &[("ext", "e"), ("ext/kid", "k")],
        );
        let fs3 = warm_fs(f3.clone());
        let ext_ino = ino_of(&fs3, "/ext");
        fs3.unlink_in(ext_ino, "ext.md").unwrap();
        assert!(fs3.st.lock().unwrap().held.contains("ext"));
        // External client deletes ext/kid.
        f3.nodes.lock().unwrap().retain(|n| n.rel != "ext/kid");
        f3.bodies.lock().unwrap().remove("ext/kid");
        fs3.st.lock().unwrap().vt_ts = None;
        fs3.ensure_fresh();
        wait_until("external child deletion releases held page", || {
            !fs3.st.lock().unwrap().held.contains("ext")
        });
        assert!(f3.log().contains(&"delete ext".to_string()));
    }

    #[test]
    fn promote_refuses_readonly_uses_open_dirty_handle_and_claims_base_rev() {
        let mut ro = page("idx", "index", 3);
        ro.readonly = true;
        let f = Fake::new(
            vec![ro, vdir("folder"), page("note", "md", 3)],
            &[("idx", "gen"), ("note", "old")],
        );
        f.strict_base.store(true, Ordering::SeqCst);
        let fs = warm_fs(f.clone());

        // Read-only target is refused with EACCES and temp stays intact.
        fs.st.lock().unwrap().scratch.insert("/.idx.tmp".into(), b"hack".to_vec());
        let e = fs.promote("/.idx.tmp", "/idx.md", "idx", "md").unwrap_err();
        assert_eq!(e.errno, libc::EACCES);
        assert_eq!(fs.st.lock().unwrap().scratch["/.idx.tmp"], b"hack");

        // Directory target is refused with EISDIR.
        fs.st.lock().unwrap().scratch.insert("/.dir.tmp".into(), b"x".to_vec());
        let e = fs.promote("/.dir.tmp", "/folder", "folder", "hoon").unwrap_err();
        assert_eq!(e.errno, libc::EISDIR);
        assert!(f.log().is_empty());

        // Open dirty scratch handle renamed before close: promote takes its buffer,
        // sends base=Some(1), stores returned rev=2 in claim_rev, and close does not double-write.
        let (_, _, fh) = fs.create_in(1, ".note.md.tmp").unwrap();
        write_through(&fs, fh, b"from open temp");
        fs.rename_in(1, ".note.md.tmp", 1, "note.md", RenameFlags::empty()).unwrap();
        assert_eq!(ship_body(&f, "note"), b"from open temp");
        assert_eq!(*f.bases.lock().unwrap(), vec![Some(1)]);
        assert_eq!(fs.st.lock().unwrap().claim_rev.get("note"), Some(&2));
        fs.release_fh(fh).unwrap();
        assert_eq!(f.log().len(), 1, "closing the promoted handle must not double-write");

        // If the page moved remotely to rev 3, another atomic save claiming rev 2 conflicts (EEXIST).
        f.edit("note", "remote edit");
        fs.st.lock().unwrap().scratch.insert("/.note.md.tmp".into(), b"stale atomic".to_vec());
        let e = fs.promote("/.note.md.tmp", "/note.md", "note", "md").unwrap_err();
        assert_eq!(e.errno, libc::EEXIST);
        assert_eq!(ship_body(&f, "note"), b"remote edit");
    }

    #[test]
    fn backup_followed_by_create_overwrites_with_base_instead_of_new() {
        let f = Fake::new(vec![page("edited", "md", 3)], &[("edited", "v1!")]);
        f.strict_base.store(true, Ordering::SeqCst);
        let fs = warm_fs(f.clone());

        // Vim backup-by-rename: edited.md -> edited.md~, then create(edited.md) immediately.
        fs.rename_in(1, "edited.md", 1, "edited.md~", RenameFlags::empty()).unwrap();
        let (_, ttl, fh) = fs.create_in(1, "edited.md").unwrap();
        assert_eq!(ttl, FILE_TTL);
        {
            let s = fs.st.lock().unwrap();
            assert!(!s.handles[&fh].new, "create after backup must overwrite, not send new=1");
            assert_eq!(s.handles[&fh].base, Some(1), "prior rev must be preserved as base");
        }
        write_through(&fs, fh, b"v2!");
        fs.release_fh(fh).unwrap();
        assert_eq!(f.log(), vec!["write edited md v2! new=false"]);
        assert_eq!(*f.bases.lock().unwrap(), vec![Some(1)]);
        assert_eq!(ship_body(&f, "edited"), b"v2!");
    }

    #[test]
    fn directory_rename_rewrites_descendants_handles_and_bypasses_scratch_rules() {
        let f = Fake::new(
            vec![
                Node { rev: Some(5), ..page("v1.0", "md", 4) },
                Node { rev: Some(2), ..page("v1.0/child", "md", 5) },
                Node { rev: Some(3), ..page("v1.0/sub/deep", "md", 4) },
            ],
            &[("v1.0", "root"), ("v1.0/child", "child"), ("v1.0/sub/deep", "deep")],
        );
        let fs = warm_fs(f.clone());
        let dir_ino = ino_of(&fs, "/v1.0");
        let own_ino = ino_of(&fs, "/v1.0/v1.0.md");
        let child_ino = ino_of(&fs, "/v1.0/child.md");
        let deep_ino = ino_of(&fs, "/v1.0/sub/deep.md");
        let h_own = fs.open_fh(own_ino, true).unwrap();
        let h_child = fs.open_fh(child_ino, true).unwrap();
        let (_, _, h_scratch) = fs.create_in(dir_ino, ".swap.swp").unwrap();
        fs.st.lock().unwrap().scratch.insert("/v1.0/.swap.swp".into(), b"swp".to_vec());

        // Rename dir v1.0 -> v2.0 (dotted dir names would fail refuse_as_scratch if treated as files).
        fs.rename_in(1, "v1.0", 1, "v2.0", RenameFlags::empty()).unwrap();
        assert_eq!(f.log(), vec!["mv v1.0 v2.0"]);

        let s = fs.st.lock().unwrap();
        assert!(!s.vt.keys().any(|k| k == "/v1.0" || k.starts_with("/v1.0/")));
        assert!(s.vt.contains_key("/v2.0"));
        assert!(s.vt.contains_key("/v2.0/v2.0.md"), "page-with-children leaf file must rename too");
        assert!(s.vt.contains_key("/v2.0/child.md"));
        assert!(s.vt.contains_key("/v2.0/sub/deep.md"));
        assert_eq!(s.vt["/v2.0/v2.0.md"].node.as_ref().unwrap().rel, "v2.0");
        assert_eq!(s.vt["/v2.0/child.md"].node.as_ref().unwrap().rel, "v2.0/child");
        assert_eq!(s.vt["/v2.0/sub/deep.md"].node.as_ref().unwrap().rel, "v2.0/sub/deep");
        assert_eq!(s.to_path[&dir_ino], "/v2.0");
        assert_eq!(s.to_path[&own_ino], "/v2.0/v2.0.md");
        assert_eq!(s.to_path[&child_ino], "/v2.0/child.md");
        assert_eq!(s.to_path[&deep_ino], "/v2.0/sub/deep.md");
        assert_eq!(s.scratch.get("/v2.0/.swap.swp").map(Vec::as_slice), Some(&b"swp"[..]));
        assert_eq!(s.read_cache.get("v2.0").map(Vec::as_slice), Some(&b"root"[..]));
        assert_eq!(s.read_cache.get("v2.0/child").map(Vec::as_slice), Some(&b"child"[..]));
        assert_eq!(s.read_cache.get("v2.0/sub/deep").map(Vec::as_slice), Some(&b"deep"[..]));
        assert_eq!(s.claim_rev.get("v2.0"), Some(&5));
        assert_eq!(s.claim_rev.get("v2.0/child"), Some(&2));
        assert_eq!(s.handles[&h_own].rel, "v2.0");
        assert_eq!(s.handles[&h_child].rel, "v2.0/child");
        assert_eq!(s.handles[&h_scratch].rel, "/v2.0/.swap.swp");
        let actual: usize = s.read_cache.iter().map(|(k, v)| k.len() + v.len()).sum();
        assert_eq!(s.read_cache_bytes, actual);
    }

    #[test]
    fn single_file_rename_updates_open_handles_and_honors_rename_flags() {
        let f = Fake::new(
            vec![page("a", "md", 1), page("b", "md", 1)],
            &[("a", "a"), ("b", "b")],
        );
        let fs = warm_fs(f.clone());
        let a_ino = ino_of(&fs, "/a.md");
        let fh = fs.open_fh(a_ino, true).unwrap();
        fs.st.lock().unwrap().scratch.insert("/s.tmp".into(), b"t".to_vec());

        #[cfg(target_os = "linux")]
        {
            assert_eq!(
                fs.rename_in(1, "a.md", 1, "b.md", RenameFlags::RENAME_EXCHANGE),
                Err(libc::EINVAL)
            );
            assert_eq!(
                fs.rename_in(1, "a.md", 1, "b.md", RenameFlags::RENAME_WHITEOUT),
                Err(libc::EINVAL)
            );
            assert_eq!(
                fs.rename_in(1, "a.md", 1, "b.md", RenameFlags::RENAME_NOREPLACE),
                Err(libc::EEXIST)
            );
            assert_eq!(
                fs.rename_in(1, "a.md", 1, "s.tmp", RenameFlags::RENAME_NOREPLACE),
                Err(libc::EEXIST)
            );
            fs.rename_in(1, "a.md", 1, "c.txt", RenameFlags::RENAME_NOREPLACE).unwrap();
        }
        #[cfg(not(target_os = "linux"))]
        {
            fs.rename_in(1, "a.md", 1, "c.txt", RenameFlags::empty()).unwrap();
        }
        let s = fs.st.lock().unwrap();
        assert_eq!(s.handles[&fh].rel, "c");
        assert_eq!(s.handles[&fh].kind, "text");
    }

    #[test]
    fn remap_ino_cleans_replaced_dst_and_unlink_rmdir_mint_fresh_inodes() {
        let mut s = bare_state();
        let a = ino_for(&mut s, "/a.md");
        let b = ino_for(&mut s, "/b.md");
        remap_ino(&mut s, "/a.md", "/b.md");
        assert_eq!(s.to_ino["/b.md"], a);
        assert_eq!(s.to_path[&a], "/b.md");
        assert!(!s.to_path.contains_key(&b), "replaced dst inode must not remain aliased");

        let f = Fake::new(vec![page("x", "md", 1), vdir("d")], &[("x", "1")]);
        let fs = warm_fs(f.clone());
        let old_x = ino_of(&fs, "/x.md");
        let old_d = ino_of(&fs, "/d");
        fs.unlink_in(1, "x.md").unwrap();
        assert!(!fs.st.lock().unwrap().to_ino.contains_key("/x.md"));
        let new_x = ino_of(&fs, "/x.md");
        assert_ne!(new_x, old_x, "recreating an unlinked path must mint a fresh inode");

        fs.rmdir_in(1, "d").unwrap();
        assert!(!fs.st.lock().unwrap().to_ino.contains_key("/d"));
        let new_d = fs.mkdir_in(1, "d").unwrap().ino.0;
        assert_ne!(new_d, old_d, "recreating an rmdired path must mint a fresh inode");
    }

    #[test]
    fn body_at_write_gen_guard_link_writable_open_claim_rev_scratch_rmdir_and_panic_guard() {
        // 1. body_at does not poison read_cache when write_gen moves while read_at is in flight.
        let f = Fake::new(vec![page("note", "md", 3)], &[("note", "old")]);
        f.no_inline.store(true, Ordering::SeqCst);
        let fs = warm_fs(f.clone());
        let st = fs.st.clone();
        *f.during_read.lock().unwrap() = Some(Box::new(move || {
            invalidate(&mut st.lock().unwrap());
        }));
        assert_eq!(fs.body("note").unwrap(), b"old");
        assert!(
            !fs.st.lock().unwrap().read_cache.contains_key("note"),
            "stale read_at must not insert into read_cache after write_gen moved"
        );

        // 2. Writable open of a link fetches via read_at instead of serving dump cache.
        let f2 = Fake::new(vec![page("lnk", "md", 3)], &[("lnk", "dmp")]);
        f2.needs_read_rels.lock().unwrap().insert("lnk".into());
        let fs2 = warm_fs(f2.clone());
        let lnk_ino = ino_of(&fs2, "/lnk.md");
        let ro = fs2.open_fh(lnk_ino, false).unwrap();
        assert_eq!(f2.reads.load(Ordering::SeqCst), 0, "read-only open uses cache");
        fs2.release_fh(ro).unwrap();
        let rw = fs2.open_fh(lnk_ino, true).unwrap();
        assert_eq!(f2.reads.load(Ordering::SeqCst), 1, "writable open of link must call read_at");
        fs2.release_fh(rw).unwrap();

        // 3. apply_swap clears claim_rev except for carried recent entries.
        let mut s = bare_state();
        s.vt.insert("/keep.md".into(), VEntry { kind: VKind::File, node: Some(page("keep", "md", 1)) });
        s.cache_put("keep", b"k".to_vec());
        s.claim_rev.insert("keep".into(), 9);
        s.claim_rev.insert("stale_claim".into(), 5);
        s.recent.insert("/keep.md".into(), (Instant::now(), true));
        let vt = build_vt(&[], |_| "md");
        apply_swap(&mut s, Snapshot { vt, cache: HashMap::new(), bytes: 0, since: None, beacon: None });
        assert_eq!(s.claim_rev.get("keep"), Some(&9));
        assert!(!s.claim_rev.contains_key("stale_claim"));

        // 4. rmdir returns ENOTEMPTY when scratch files exist under the dir,
        //    and scratch attr_for uses FILE_TTL.
        let f3 = Fake::new(vec![vdir("d")], &[]);
        let fs3 = warm_fs(f3.clone());
        let d_ino = ino_of(&fs3, "/d");
        let (_, ttl, _) = fs3.create_in(d_ino, ".tmp.swp").unwrap();
        assert_eq!(ttl, FILE_TTL);
        let (_, attr_ttl) = fs3.attr_for(&mut fs3.st.lock().unwrap(), "/d/.tmp.swp", None).unwrap();
        assert_eq!(attr_ttl, FILE_TTL);
        assert_eq!(fs3.rmdir_in(1, "d"), Err(libc::ENOTEMPTY));

        // 5. Panic in refresh thread still clears refresh_pending via RefreshGuard.
        let f4 = Fake::new(vec![page("p", "md", 1)], &[("p", "1")]);
        let fs4 = warm_fs(f4.clone());
        f4.panic_dump.store(true, Ordering::SeqCst);
        fs4.st.lock().unwrap().vt_ts = None;
        fs4.ensure_fresh();
        wait_until("refresh_pending cleared after panic", || {
            !fs4.st.lock().unwrap().refresh_pending
        });
    }

    #[test]
    fn page_only_del_unlinks_page_directly_and_keeps_pure_folder_and_children() {
        let f = Fake::new(
            vec![page("a", "md", 3), page("a/child", "md", 3)],
            &[("a", "top"), ("a/child", "kid")],
        );
        f.page_only_del.store(true, Ordering::SeqCst);
        let fs = warm_fs(f.clone());
        let a_ino = ino_of(&fs, "/a");

        // Unlink /a/a.md on a modern ship: sends delete directly, does not hold,
        // demotes /a to a pure folder, keeps /a/child.md intact.
        fs.unlink_in(a_ino, "a.md").unwrap();
        assert_eq!(f.log(), vec!["delete a"]);
        {
            let s = fs.st.lock().unwrap();
            assert!(s.held.is_empty(), "modern ship must not use s.held");
            assert!(!s.vt.contains_key("/a/a.md"), "page file is gone");
            assert!(s.vt.contains_key("/a/child.md"), "child page stays");
            let dir = s.vt.get("/a").expect("/a stays as pure folder");
            assert!(dir.kind == VKind::Dir);
            let dn = dir.node.as_ref().expect("dir node present");
            assert!(dn.is_dir && !dn.is_page, "/a must be demoted to pure folder");
            assert!(
                s.recent.get("/a/a.md").is_some_and(|(_, alive)| !alive),
                "/a/a.md recorded as deleted in s.recent"
            );
            assert!(!s.ghost_dirs.contains_key("/a"), "/a is not a ghost dir");
        }

        // A lagging snapshot that still contains page "a" must not resurrect
        // /a/a.md and must keep /a demoted to a pure folder.
        {
            let mut s = fs.st.lock().unwrap();
            let lagging = build_vt(&[page("a", "md", 3), page("a/child", "md", 3)], |_| "md");
            apply_swap(
                &mut s,
                Snapshot {
                    vt: lagging,
                    cache: HashMap::from([
                        ("a".to_string(), b"top".to_vec()),
                        ("a/child".to_string(), b"kid".to_vec()),
                    ]),
                    bytes: 6,
                    since: None,
                    beacon: None,
                },
            );
            assert!(!s.vt.contains_key("/a/a.md"), "lagging swap must not resurrect /a/a.md");
            assert!(!s.read_cache.contains_key("a"), "deleted body must not stay cached");
            let dn = s.vt.get("/a").unwrap().node.as_ref().unwrap();
            assert!(dn.is_dir && !dn.is_page, "lagging swap must keep /a as a pure folder");
        }

        // Unmount and remount against the same ship: /a is a pure folder with
        // /a/child.md and no resurrected /a/a.md.
        let fs_remount = warm_fs(f.clone());
        {
            let s = fs_remount.st.lock().unwrap();
            assert!(!s.vt.contains_key("/a/a.md"), "remount must not resurrect /a/a.md");
            assert!(s.vt.contains_key("/a/child.md"), "remount keeps /a/child.md");
            let dn = s.vt.get("/a").unwrap().node.as_ref().unwrap();
            assert!(dn.is_dir && !dn.is_page);
        }
    }

    #[test]
    fn page_only_del_rm_r_works_in_both_orders_without_409() {
        // Order 1: parent file first, then child, then rmdir.
        let f1 = Fake::new(
            vec![page("a", "md", 3), page("a/child", "md", 3)],
            &[("a", "top"), ("a/child", "kid")],
        );
        f1.page_only_del.store(true, Ordering::SeqCst);
        let fs1 = warm_fs(f1.clone());
        let a_ino = ino_of(&fs1, "/a");
        fs1.unlink_in(a_ino, "a.md").unwrap();
        // rmdir while child still exists returns ENOTEMPTY (never sends 409 delete).
        assert_eq!(fs1.rmdir_in(1, "a"), Err(libc::ENOTEMPTY));
        fs1.unlink_in(a_ino, "child.md").unwrap();
        fs1.rmdir_in(1, "a").unwrap();
        assert_eq!(f1.log(), vec!["delete a", "delete a/child", "delete a"]);
        assert!(f1.nodes.lock().unwrap().is_empty(), "folder and page-gone marker are gone");
        assert!(fs1.st.lock().unwrap().held.is_empty());

        // Order 2: child first, then parent file, then rmdir.
        let f2 = Fake::new(
            vec![page("a", "md", 3), page("a/child", "md", 3)],
            &[("a", "top"), ("a/child", "kid")],
        );
        f2.page_only_del.store(true, Ordering::SeqCst);
        let fs2 = warm_fs(f2.clone());
        let a_ino2 = ino_of(&fs2, "/a");
        fs2.unlink_in(a_ino2, "child.md").unwrap();
        fs2.unlink_in(a_ino2, "a.md").unwrap();
        fs2.rmdir_in(1, "a").unwrap();
        // When child went first, unlink of a.md took the empty folder too, so
        // rmdir hits ghost_dirs and sends no duplicate delete.
        assert_eq!(f2.log(), vec!["delete a/child", "delete a"]);
        assert!(f2.nodes.lock().unwrap().is_empty());
        assert!(fs2.st.lock().unwrap().held.is_empty());
    }

    #[test]
    fn page_only_del_recreate_and_atomic_save_create_fresh_page_with_new_true() {
        let dir = scratch_dir("pod-recreate");
        let f = Fake::new(
            vec![page("a", "md", 3), page("a/child", "md", 3)],
            &[("a", "old"), ("a/child", "kid")],
        );
        f.page_only_del.store(true, Ordering::SeqCst);
        let fs = quick(warm_fs(f.clone()), &dir);
        let a_ino = ino_of(&fs, "/a");

        // 1. Delete /a/a.md, then create and write /a/a.md -> fresh page "a" with new=true.
        fs.unlink_in(a_ino, "a.md").unwrap();
        assert!(fs.st.lock().unwrap().held.is_empty());
        let (_, _, fh) = fs.create_in(a_ino, "a.md").unwrap();
        assert!(fs.st.lock().unwrap().handles[&fh].new, "recreate must set new=true");
        write_through(&fs, fh, b"hi\n");
        fs.release_fh(fh).unwrap();
        assert_eq!(ship_body(&f, "a"), b"hi\n");
        assert!(f.log().contains(&"write a md hi\n new=true".to_string()), "{:?}", f.log());
        assert!(!f.bodies.lock().unwrap().contains_key("a/a"), "must recreate a, not a/a");

        // 2. Delete /a/a.md again, then touch /a/a.md (empty create) -> new=true cleanly.
        fs.unlink_in(a_ino, "a.md").unwrap();
        let (_, _, efh) = fs.create_in(a_ino, "a.md").unwrap();
        assert!(fs.st.lock().unwrap().handles[&efh].new);
        fs.release_fh(efh).unwrap();
        assert!(f.log().contains(&"write a md  new=true".to_string()), "{:?}", f.log());

        // 3. Delete /a/a.md again, then atomic-save via temp rename -> fresh page "a" with new=true.
        fs.unlink_in(a_ino, "a.md").unwrap();
        let (_, _, tfh) = fs.create_in(a_ino, "a.md~").unwrap();
        write_through(&fs, tfh, b"atomic\n");
        fs.release_fh(tfh).unwrap();
        fs.rename_in(a_ino, "a.md~", a_ino, "a.md", RenameFlags::empty()).unwrap();
        assert_eq!(ship_body(&f, "a"), b"atomic\n");
        assert!(f.log().contains(&"write a md atomic\n new=true".to_string()), "{:?}", f.log());
        assert!(!f.bodies.lock().unwrap().contains_key("a/a"), "atomic save must target a");

        // 4. After remounting a pure folder /a with /a/child, touch /a/a.md still targets "a".
        fs.unlink_in(a_ino, "a.md").unwrap();
        let fs2 = quick(warm_fs(f.clone()), &dir);
        let a_ino2 = ino_of(&fs2, "/a");
        let (_, _, fh2) = fs2.create_in(a_ino2, "a.md").unwrap();
        assert!(fs2.st.lock().unwrap().handles[&fh2].new);
        write_through(&fs2, fh2, b"remounted\n");
        fs2.release_fh(fh2).unwrap();
        assert_eq!(ship_body(&f, "a"), b"remounted\n");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rel_kind_of_distinguishes_existing_child_page_and_empty_pure_folder() {
        // Pure folder "a" holding an existing child page "a/a" and another child "a/kid",
        // plus an empty pure folder "empty".
        let f = Fake::new(
            vec![
                vdir("a"),
                page("a/a", "md", 2),
                page("a/kid", "md", 2),
                vdir("empty"),
            ],
            &[("a/a", "aa"), ("a/kid", "kk")],
        );
        let fs = warm_fs(f.clone());
        let s = fs.st.lock().unwrap();
        assert_eq!(
            fs.rel_kind_of(&s, "/a/a.md"),
            ("a/a".into(), "md".into()),
            "existing child page a/a inside pure folder a keeps its own rel"
        );
        assert_eq!(
            fs.rel_kind_of(&s, "/empty/empty.md"),
            ("empty/empty".into(), "md".into()),
            "empty pure folder does not hijack empty/empty.md to parent rel"
        );
    }

    #[test]
    fn page_only_del_false_keeps_legacy_held_fallback_and_true_deletes_with_remote_child() {
        // Legacy ship (page_only_del = false): holds when remote child exists.
        let f_old = Fake::new(vec![page("demo", "md", 3)], &[("demo", "old")]);
        let fs_old = warm_fs(f_old.clone());
        f_old.nodes.lock().unwrap().push(page("demo/late", "md", 4));
        f_old.bodies.lock().unwrap().insert("demo/late".into(), b"late".to_vec());
        fs_old.unlink_in(1, "demo.md").unwrap();
        assert!(f_old.log().is_empty(), "legacy ship must hold instead of deleting");
        assert!(fs_old.st.lock().unwrap().held.contains("demo"));

        // Modern ship (page_only_del = true): deletes demo directly and keeps demo/late.
        let f_new = Fake::new(vec![page("demo", "md", 3)], &[("demo", "old")]);
        f_new.page_only_del.store(true, Ordering::SeqCst);
        let fs_new = warm_fs(f_new.clone());
        f_new.nodes.lock().unwrap().push(page("demo/late", "md", 4));
        f_new.bodies.lock().unwrap().insert("demo/late".into(), b"late".to_vec());
        fs_new.unlink_in(1, "demo.md").unwrap();
        assert_eq!(f_new.log(), vec!["delete demo"]);
        assert!(fs_new.st.lock().unwrap().held.is_empty());
        assert!(f_new.bodies.lock().unwrap().contains_key("demo/late"), "remote child survives");
        assert!(!f_new.bodies.lock().unwrap().contains_key("demo"), "parent page is deleted");
    }
}

/// Randomized concurrency permutation tests (awslabs/shuttle). Compiled only
/// under `--cfg shuttle`; see the module for how to run it.
#[cfg(all(test, shuttle))]
#[path = "core_shuttle.rs"]
mod shuttle_tests;

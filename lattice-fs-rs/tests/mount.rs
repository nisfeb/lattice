//! The FUSE surface itself, over a real kernel mount.
//!
//! fuser's Reply types have no public constructor, so the `Filesystem` methods
//! cannot be called in-process. The only way to exercise lookup/readdir/open/
//! read/write/setattr/create/unlink/rmdir/rename is to mount and use ordinary
//! file syscalls. That is also the only place the editor-safety rules
//! (vim's backup-by-rename, VS Code's atomic save, `rm` of a `.swp`) are
//! actually enforced, and those are the crate's data-loss guards.
//!
//! Skips cleanly when FUSE is unavailable (no /dev/fuse, no fusermount3, a
//! container without the capability), so a CI box without it stays green.
//! Every op runs on a worker thread behind a deadline: a mutant that wedges
//! the mount fails this test instead of hanging it.

use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::sync::{mpsc, Arc};
use std::time::Duration;

use lattice_fs::projection::Projection;

mod common;
use common::Ship;


fn read_to_string(p: &Path) -> String {
    fs::read_to_string(p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()))
}

fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("readdir {}: {e}", dir.display()))
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    v.sort();
    v
}

#[test]
fn a_real_mount_behaves_like_a_filesystem() {
    let ship = Ship::with(
        &[
            ("hello", "md", "# hello\n"),
            ("demo", "md", "the parent body\n"),
            ("demo/child", "gmi", "child body\n"),
        ],
        &["folder"],
    );

    let mnt = std::env::temp_dir().join(format!("lattice-fs-mnt-{}", std::process::id()));
    let _ = fs::remove_dir_all(&mnt);
    fs::create_dir_all(&mnt).unwrap();

    common::private_recovery();
    let session = match lattice_fs::spawn(ship.clone() as Arc<dyn Projection>, mnt.to_str().unwrap())
    {
        Ok(s) => s,
        Err(e) => {
            eprintln!("skipped: no usable FUSE here ({e})");
            let _ = fs::remove_dir_all(&mnt);
            return;
        }
    };

    // Every syscall runs on a worker. If a mutant wedges the mount, the
    // deadline fires, the unmount below releases the blocked thread, and this
    // test FAILS rather than hanging the suite.
    let (tx, rx) = mpsc::channel();
    let dir = mnt.clone();
    let s = ship.clone();
    std::thread::spawn(move || {
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            exercise(&dir, &s);
            a_path_truncate_lands_at_once(&dir, &s);
            a_reader_never_absorbs_a_truncate(&dir, &s);
            a_backup_truncate_never_reaches_its_page(&dir, &s);
        }));
        let _ = tx.send(r);
    });
    let outcome = rx.recv_timeout(Duration::from_secs(10));

    drop(session); // unmount, releasing anything still blocked
    let _ = fs::remove_dir_all(&mnt);

    match outcome {
        Ok(Ok(())) => {}
        Ok(Err(panic)) => std::panic::resume_unwind(panic),
        Err(_) => panic!("the mount stopped answering: a FUSE op never returned"),
    }
}

/// A handle-less truncate lands on the ship at once.
///
/// truncate(2) on a path with no writer open has no buffer to resize, so the
/// truncated body is saved there and then, and truncate(2) returns once it
/// has landed. It used to be parked for the next open of the file, any open,
/// which marked that handle dirty: a backup tool or viewer reading the file
/// days later was what saved it empty, over whatever the page held by then.
/// O_TRUNC is not this case. The kernel opens first, so its SETATTR finds
/// the writer that just opened and only that writer's save reaches the ship.
fn a_path_truncate_lands_at_once(mnt: &Path, ship: &Ship) {
    use std::ffi::CString;
    //  whatever the earlier steps left in it: this is about the truncate, not
    //  about that content
    assert!(!read_to_string(&mnt.join("demo/child.gmi")).is_empty(), "precondition: non-empty");

    let c = CString::new(mnt.join("demo/child.gmi").to_str().unwrap()).unwrap();
    assert_eq!(unsafe { libc::truncate(c.as_ptr(), 0) }, 0, "truncate(2) must succeed");
    assert_eq!(ship.body("demo/child").unwrap(), b"", "the truncate is on the ship before any open");

    // and the next reader agrees with what the ship holds
    assert_eq!(
        read_to_string(&mnt.join("demo/child.gmi")),
        "",
        "a successful truncate must be visible to the next reader"
    );
    assert_eq!(
        ship.body("demo/child").unwrap(),
        b"",
        "and the store must not still hold the old bytes"
    );

    // stable, not a one-shot that resurrects the body on the second read
    assert_eq!(read_to_string(&mnt.join("demo/child.gmi")), "");
}

/// A read-only handle still open must never take a truncate meant for the file.
///
/// RELEASE is asynchronous in FUSE: close(2) waits for FLUSH but not for
/// RELEASE, so the daemon can see the next OPEN or SETATTR while the handle a
/// reader just closed is still in its table. A handle-less truncate (truncate(2),
/// or the kernel's own SETATTR for O_TRUNC, which never carries the fh) used to
/// land on whichever handle for the page it found first. When that was the
/// reader's, the reader's buffer went empty and dirty, and its late RELEASE then
/// committed the emptiness over whatever had been saved since. That was the CI
/// flake: a read-back after truncate(2) returning the old bytes, and "version
/// two" becoming an empty page after the handle of an earlier read was let go.
///
/// Holding a reader open makes that window as wide as it gets, so this is
/// deterministic where the CI failures needed an unlucky RELEASE.
fn a_reader_never_absorbs_a_truncate(mnt: &Path, ship: &Ship) {
    use std::ffi::CString;
    let p = mnt.join("demo/demo.md");
    fs::write(&p, "reader sees this\n").unwrap();

    // truncate(2) with only a reader open goes to the ship, not the reader
    let reader = fs::File::open(&p).unwrap();
    let c = CString::new(p.to_str().unwrap()).unwrap();
    assert_eq!(unsafe { libc::truncate(c.as_ptr(), 0) }, 0);
    assert_eq!(ship.body("demo").unwrap(), b"", "truncate(2) beside a reader must land at once");
    assert_eq!(read_to_string(&p), "", "truncate(2) beside an open reader must still apply");
    drop(reader);
    assert_eq!(ship.body("demo").unwrap(), b"", "and closing the reader must not undo it");

    // a writer whose close(2) has flushed but whose RELEASE has not arrived
    // yet. A dup'd fd pins that state: closing the dup sends FLUSH only.
    {
        use std::os::fd::AsRawFd;
        fs::write(&p, "written\n").unwrap();
        let w = fs::OpenOptions::new().write(true).open(&p).unwrap();
        let dup = unsafe { libc::dup(w.as_raw_fd()) };
        assert!(dup >= 0);
        assert_eq!(unsafe { libc::close(dup) }, 0);
        assert_eq!(unsafe { libc::truncate(c.as_ptr(), 0) }, 0);
        assert_eq!(ship.body("demo").unwrap(), b"", "a flushed writer must not swallow the truncate");
        assert_eq!(read_to_string(&p), "", "a flushed writer must not swallow the truncate");
        drop(w);
        assert_eq!(ship.body("demo").unwrap(), b"");
    }

    // `>` over a file a reader holds: the O_TRUNC SETATTR has no fh, so it must
    // go to the writer, and the reader's close must not erase the save. Done a
    // few times because which handle a lookup found first was down to HashMap
    // order.
    for i in 0..8 {
        fs::write(&p, format!("before {i}\n")).unwrap();
        let reader = fs::File::open(&p).unwrap();
        fs::write(&p, format!("after {i}\n")).unwrap();
        assert_eq!(ship.body("demo").unwrap(), format!("after {i}\n").as_bytes());
        drop(reader);
        assert_eq!(
            ship.body("demo").unwrap(),
            format!("after {i}\n").as_bytes(),
            "a reader closing after a save must not write its stale buffer back"
        );
        assert_eq!(read_to_string(&p), format!("after {i}\n"));
    }
}

/// `foo.md~` is scratch, but the name rel_kind_of strips it to is the page
/// `foo`. A handle-less truncate of the backup used to land on a writer open
/// on the page, and the page's close then saved it empty. The truncate also
/// failed with ENOENT, because the reply looked the scratch file up in the
/// vtree, where scratch files never are.
fn a_backup_truncate_never_reaches_its_page(mnt: &Path, ship: &Ship) {
    use std::ffi::CString;
    let page = mnt.join("hello.md");
    let backup = mnt.join("hello.md~");
    fs::write(&page, "keep me\n").unwrap();
    fs::write(&backup, "old backup\n").unwrap();
    let w = fs::OpenOptions::new().read(true).write(true).open(&page).unwrap();
    let c = CString::new(backup.to_str().unwrap()).unwrap();
    assert_eq!(
        unsafe { libc::truncate(c.as_ptr(), 0) },
        0,
        "truncate(2) on a backup must succeed: {}",
        std::io::Error::last_os_error()
    );
    assert_eq!(read_to_string(&backup), "", "the backup is what was truncated");
    drop(w);
    assert_eq!(ship.body("hello").unwrap(), b"keep me\n", "the page was emptied");
    assert_eq!(read_to_string(&page), "keep me\n");
    fs::remove_file(&backup).unwrap();

    // a scratch file unlinked while open stays gone when it is closed
    let swp = mnt.join(".hello.md.swp");
    let mut f = fs::OpenOptions::new().read(true).write(true).create_new(true).open(&swp).unwrap();
    f.write_all(b"swap").unwrap();
    fs::remove_file(&swp).unwrap();
    drop(f);
    assert!(
        !names(mnt).contains(&".hello.md.swp".to_string()),
        "closing an unlinked scratch file brought it back"
    );
    assert!(fs::metadata(&swp).is_err());

    // and one renamed while open keeps what is written to it after the move
    let (t1, t2) = (mnt.join(".hello.md.tmp1"), mnt.join(".hello.md.tmp2"));
    let mut f = fs::OpenOptions::new().read(true).write(true).create_new(true).open(&t1).unwrap();
    f.write_all(b"one ").unwrap();
    fs::rename(&t1, &t2).unwrap();
    f.write_all(b"two").unwrap();
    drop(f);
    assert_eq!(read_to_string(&t2), "one two");
    assert!(fs::metadata(&t1).is_err(), "the temp came back under its old name");
    fs::remove_file(&t2).unwrap();
}

fn exercise(mnt: &Path, ship: &Ship) {
    // ---------- the tree is visible, and shaped right ----------

    // "demo" is a page WITH children: it appears as a directory whose own body
    // is demo/demo.md, alongside its child.
    assert_eq!(names(mnt), vec!["demo", "folder", "hello.md"]);
    assert_eq!(names(&mnt.join("demo")), vec!["child.gmi", "demo.md"]);
    assert_eq!(names(&mnt.join("folder")), Vec::<String>::new());

    // ---------- read: the right bytes, and a matching st_size ----------

    assert_eq!(read_to_string(&mnt.join("hello.md")), "# hello\n");
    assert_eq!(read_to_string(&mnt.join("demo/demo.md")), "the parent body\n");
    assert_eq!(read_to_string(&mnt.join("demo/child.gmi")), "child body\n");
    let md = fs::metadata(mnt.join("hello.md")).unwrap();
    assert_eq!(md.len(), 8, "st_size must equal what read() returns");
    assert!(md.is_file());
    assert!(fs::metadata(mnt.join("demo")).unwrap().is_dir());

    // a partial read from an offset must return that slice, not the whole file
    let mut f = fs::File::open(mnt.join("hello.md")).unwrap();
    f.seek(SeekFrom::Start(2)).unwrap();
    let mut buf = [0u8; 5];
    f.read_exact(&mut buf).unwrap();
    assert_eq!(&buf, b"hello");
    drop(f);

    // a path that does not exist is ENOENT, not an empty file
    assert!(fs::metadata(mnt.join("nope.md")).is_err());
    assert!(fs::read(mnt.join("demo/nope.gmi")).is_err());

    // ---------- write: one flush, one save, exact bytes ----------

    fs::write(mnt.join("hello.md"), "# rewritten\n").unwrap();
    assert_eq!(ship.body("hello").unwrap(), b"# rewritten\n");
    assert_eq!(read_to_string(&mnt.join("hello.md")), "# rewritten\n");
    assert_eq!(
        fs::metadata(mnt.join("hello.md")).unwrap().len(),
        12,
        "the new size must be visible immediately; the re-dump is async"
    );

    // append (`>>`): the kernel derives the offset from st_size. A stale size
    // here seeks to the wrong EOF and overwrites instead of appending.
    let mut f = fs::OpenOptions::new().append(true).open(mnt.join("hello.md")).unwrap();
    f.write_all(b"appended\n").unwrap();
    drop(f);
    assert_eq!(ship.body("hello").unwrap(), b"# rewritten\nappended\n");
    // and again, immediately: the second append must not land on a stale EOF
    let mut f = fs::OpenOptions::new().append(true).open(mnt.join("hello.md")).unwrap();
    f.write_all(b"twice\n").unwrap();
    drop(f);
    assert_eq!(ship.body("hello").unwrap(), b"# rewritten\nappended\ntwice\n");

    // nor on the size of a reader still open from before the first of two.
    // It answers for the file's size between them, with the size it read.
    let reader = fs::File::open(mnt.join("hello.md")).unwrap();
    for line in ["three\n", "four\n"] {
        let mut f = fs::OpenOptions::new().append(true).open(mnt.join("hello.md")).unwrap();
        f.write_all(line.as_bytes()).unwrap();
    }
    drop(reader);
    assert_eq!(
        String::from_utf8(ship.body("hello").unwrap()).unwrap(),
        "# rewritten\nappended\ntwice\nthree\nfour\n"
    );

    // a write past EOF zero-fills the gap rather than dropping bytes
    let mut f = fs::OpenOptions::new().write(true).open(mnt.join("demo/child.gmi")).unwrap();
    f.seek(SeekFrom::Start(14)).unwrap();
    f.write_all(b"far").unwrap();
    drop(f);
    let got = ship.body("demo/child").unwrap();
    assert_eq!(&got[..11], b"child body\n");
    assert_eq!(&got[11..14], b"\0\0\0", "the gap must be zero-filled");
    assert_eq!(&got[14..], b"far");

    // truncate (`>`) empties the file, and the emptied content is what's saved
    fs::write(mnt.join("demo/child.gmi"), "short\n").unwrap();
    assert_eq!(ship.body("demo/child").unwrap(), b"short\n");

    // two files open at once must not share a handle
    let a = fs::File::open(mnt.join("hello.md")).unwrap();
    let b = fs::File::open(mnt.join("demo/child.gmi")).unwrap();
    let mut sa = String::new();
    let mut sb = String::new();
    (&a).read_to_string(&mut sa).unwrap();
    (&b).read_to_string(&mut sb).unwrap();
    assert_ne!(sa, sb, "two open files must not resolve to the same handle");
    drop((a, b));

    // ---------- create / mkdir / unlink / rmdir ----------

    fs::write(mnt.join("fresh.md"), "brand new\n").unwrap();
    assert_eq!(ship.body("fresh").unwrap(), b"brand new\n");
    assert!(names(mnt).contains(&"fresh.md".to_string()));
    assert_eq!(read_to_string(&mnt.join("fresh.md")), "brand new\n");

    fs::create_dir(mnt.join("newdir")).unwrap();
    assert!(ship.log().iter().any(|l| l == "mkdir newdir"));
    assert!(names(mnt).contains(&"newdir".to_string()));

    // a populated directory is ENOTEMPTY: without that, rmdir would pass
    // straight to page-del and take the whole subtree with it
    let e = fs::remove_dir(mnt.join("demo")).unwrap_err();
    assert_eq!(e.raw_os_error(), Some(libc::ENOTEMPTY), "rmdir of a populated dir");
    assert!(ship.has("demo/child"), "and nothing may be deleted by the attempt");
    fs::remove_dir(mnt.join("newdir")).unwrap();

    fs::remove_file(mnt.join("fresh.md")).unwrap();
    assert!(!ship.has("fresh"), "unlink must reach the ship");
    assert!(!names(mnt).contains(&"fresh.md".to_string()));

    // ---------- rename ----------

    fs::write(mnt.join("movable.md"), "move me\n").unwrap();
    fs::rename(mnt.join("movable.md"), mnt.join("moved.md")).unwrap();
    assert!(!ship.has("movable"), "the source must be gone");
    assert_eq!(ship.body("moved").unwrap(), b"move me\n");
    assert!(!names(mnt).contains(&"movable.md".to_string()));
    // the destination must be usable IMMEDIATELY. The kernel keeps the source
    // inode under the new name, so the ino->path table has to move with it;
    // otherwise this stat resolves to the old (now removed) vpath and ENOENTs.
    assert_eq!(read_to_string(&mnt.join("moved.md")), "move me\n");
    assert_eq!(fs::metadata(mnt.join("moved.md")).unwrap().len(), 8);
    assert!(names(mnt).contains(&"moved.md".to_string()), "and it is listed at once");
    // a rename ONTO an existing page clobbers it (POSIX), and the destination
    // still reads back correctly afterwards
    fs::write(mnt.join("target.md"), "old target\n").unwrap();
    fs::rename(mnt.join("moved.md"), mnt.join("target.md")).unwrap();
    assert_eq!(read_to_string(&mnt.join("target.md")), "move me\n");
    assert!(!ship.has("moved"));

    // ---------- the editor-safety rules: these are the data-loss guards ----------

    fs::write(mnt.join("edited.md"), "version one\n").unwrap();

    // vim's backup-by-rename: page -> foo.md~. The PAGE MUST SURVIVE. Deleting
    // it here (or letting the temp name resolve onto it) is the reported
    // sidecar data-loss bug.
    fs::rename(mnt.join("edited.md"), mnt.join("edited.md~")).unwrap();
    assert!(ship.has("edited"), "a backup-by-rename must never delete the page");
    assert_eq!(ship.body("edited").unwrap(), b"version one\n");
    assert_eq!(read_to_string(&mnt.join("edited.md~")), "version one\n");
    assert_eq!(read_to_string(&mnt.join("edited.md")), "version one\n", "the page is still there");

    // vim then rewrites the page in place
    fs::write(mnt.join("edited.md"), "version two\n").unwrap();
    assert_eq!(ship.body("edited").unwrap(), b"version two\n");

    // removing the backup must NOT remove the page it shadows
    let before = ship.log().len();
    fs::remove_file(mnt.join("edited.md~")).unwrap();
    assert!(ship.has("edited"), "removing a backup must not delete the page");
    assert_eq!(
        ship.log()[before..].iter().filter(|l| l.starts_with("delete")).count(),
        0,
        "a scratch unlink must never reach the ship at all"
    );

    // a swap file lives entirely in the FUSE layer: visible, readable, and
    // never a page
    fs::write(mnt.join(".edited.md.swp"), "swapdata").unwrap();
    assert_eq!(read_to_string(&mnt.join(".edited.md.swp")), "swapdata");
    assert!(!ship.has(".edited.md"), "a swap file must never become a page");
    assert!(!ship.has("edited.md"));
    assert!(names(mnt).contains(&".edited.md.swp".to_string()), "but it is listed");
    assert_eq!(ship.body("edited").unwrap(), b"version two\n", "the page is untouched");

    // macOS AppleDouble sidecars (._*) carry binary non-UTF-8 bytes even when
    // their name ends in .md. They must stay in scratch and never reach the ship.
    let sidecar_bytes: &[u8] = &[0x00, 0x05, 0x16, 0x07, 0x00, 0x02, 0xff, 0xfe, 0x80];
    let log_before = ship.log().len();
    fs::write(mnt.join("._test.md"), sidecar_bytes).unwrap();
    assert_eq!(fs::read(mnt.join("._test.md")).unwrap(), sidecar_bytes);
    assert!(!ship.has("._test"), "macOS AppleDouble sidecar must never become a page");
    assert!(!ship.has("._test.md"));
    fs::remove_file(mnt.join("._test.md")).unwrap();
    assert_eq!(
        ship.log()[log_before..].len(),
        0,
        "creating, reading, and removing ._test.md must never touch the ship"
    );
    fs::write(mnt.join("after-sidecar.md"), "still saving\n").unwrap();
    assert_eq!(ship.body("after-sidecar").unwrap(), b"still saving\n");

    // VS Code's atomic save: write a temp, then rename it ONTO the existing
    // page. create=true here would 409 and every save of this shape would fail.
    fs::write(mnt.join("edited.md.tmp"), "version three\n").unwrap();
    fs::rename(mnt.join("edited.md.tmp"), mnt.join("edited.md")).unwrap();
    assert_eq!(
        ship.body("edited").unwrap(),
        b"version three\n",
        "an atomic save onto an existing page must overwrite, not fail"
    );
    // and reading it back must give the bytes just saved, not the previous
    // content: the promoted bytes have to be republished locally, because the
    // re-dump that would otherwise carry them is asynchronous
    assert_eq!(read_to_string(&mnt.join("edited.md")), "version three\n");
    assert_eq!(fs::metadata(mnt.join("edited.md")).unwrap().len(), 14);

    // the same dance onto a page that does NOT exist must create it
    fs::write(mnt.join("created.md.tmp"), "made atomically\n").unwrap();
    fs::rename(mnt.join("created.md.tmp"), mnt.join("created.md")).unwrap();
    assert_eq!(ship.body("created").unwrap(), b"made atomically\n");
    assert_eq!(read_to_string(&mnt.join("created.md")), "made atomically\n");
    assert_eq!(fs::metadata(mnt.join("created.md")).unwrap().len(), 16);
    assert!(names(mnt).contains(&"created.md".to_string()), "and it is listed at once");

    // temp -> temp stays in the scratch map, never touching the ship
    fs::write(mnt.join("a.tmp"), "scratch\n").unwrap();
    let before = ship.log().len();
    fs::rename(mnt.join("a.tmp"), mnt.join("b.tmp")).unwrap();
    assert_eq!(read_to_string(&mnt.join("b.tmp")), "scratch\n");
    assert_eq!(ship.log()[before..].len(), 0, "temp -> temp must not reach the ship");

    // an upper-case extension is still a page, and its bytes reach the ship.
    // It used to count as scratch and be lost on unmount.
    fs::write(mnt.join("Shouty.MD"), "loud\n").unwrap();
    assert_eq!(ship.body("Shouty").unwrap(), b"loud\n");

    // an unknown extension that is no editor temp would only live in RAM.
    // Create refuses it, and so does a rename onto such a name.
    let e = fs::write(mnt.join("data.xyz"), "lost?").unwrap_err();
    assert_eq!(e.raw_os_error(), Some(libc::EINVAL), "data.xyz must be refused: {e}");
    assert!(!names(mnt).contains(&"data.xyz".to_string()));
    let e = fs::rename(mnt.join("b.tmp"), mnt.join("data.xyz")).unwrap_err();
    assert_eq!(e.raw_os_error(), Some(libc::EINVAL), "a rename onto data.xyz must be refused");
    assert_eq!(read_to_string(&mnt.join("b.tmp")), "scratch\n", "and the temp is untouched");

    // ---------- permissions ----------

    // a mode we report as read-only is enforced by the kernel (DefaultPermissions)
    let ro = fs::OpenOptions::new().write(true).mode(0o644).open(mnt.join("hello.md"));
    assert!(ro.is_ok(), "an editable page must stay writable");
}


/// A page rel that tries to climb out of the mount can only ever be an
/// unreachable vpath, never a host path. The vtree is a flat map keyed by
/// absolute vpath and `lookup` only ever does `vt.get(join(parent, name))`,
/// so there is no path traversal to exploit. But a ship is untrusted input,
/// so pin the behaviour. (The kernel resolves `..` in a host path before
/// FUSE sees it, so an escape is not observable from here; what this pins
/// is that a hostile rel never becomes a readable file.)
#[test]
fn a_hostile_page_name_never_surfaces_as_a_readable_file() {
    let ship = Ship::with(
        &[("../escape", "md", "nope\n"), ("/abs", "md", "nope\n"), ("ok", "md", "fine\n")],
        &[],
    );
    let mnt = std::env::temp_dir().join(format!("lattice-fs-esc-{}", std::process::id()));
    let _ = fs::remove_dir_all(&mnt);
    fs::create_dir_all(&mnt).unwrap();
    common::private_recovery();
    let session =
        match lattice_fs::spawn(ship.clone() as Arc<dyn Projection>, mnt.to_str().unwrap()) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("skipped: no usable FUSE here ({e})");
                let _ = fs::remove_dir_all(&mnt);
                return;
            }
        };
    let (tx, rx) = mpsc::channel();
    let dir = mnt.clone();
    std::thread::spawn(move || {
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            assert_eq!(read_to_string(&dir.join("ok.md")), "fine\n");
            // a traversal-shaped rel resolves to nothing: `..` and a leading
            // slash are just characters in a vpath key, and no lookup can turn
            // them into a host path
            assert!(fs::metadata(dir.join("escape.md")).is_err());
            assert!(fs::read(dir.join("abs.md")).is_err());
            // and nothing from the host filesystem leaked into the tree
            for n in names(&dir) {
                assert!(n == "ok.md" || n == "abs.md", "unexpected entry {n}");
            }
        }));
        let _ = tx.send(r);
    });
    let outcome = rx.recv_timeout(Duration::from_secs(10));
    drop(session);
    let _ = fs::remove_dir_all(&mnt);
    match outcome {
        Ok(Ok(())) => {}
        Ok(Err(p)) => std::panic::resume_unwind(p),
        Err(_) => panic!("the mount stopped answering"),
    }
}

/// Mount `ship`, run `body` on a worker behind `secs` of deadline, unmount.
fn with_mount(tag: &str, ship: &Arc<Ship>, secs: u64, body: impl FnOnce(&Path) + Send + 'static) {
    let mnt = std::env::temp_dir().join(format!("lattice-fs-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&mnt);
    fs::create_dir_all(&mnt).unwrap();
    common::private_recovery();
    let session = match lattice_fs::spawn(ship.clone() as Arc<dyn Projection>, mnt.to_str().unwrap())
    {
        Ok(s) => s,
        Err(e) => {
            eprintln!("skipped: no usable FUSE here ({e})");
            let _ = fs::remove_dir_all(&mnt);
            return;
        }
    };
    let (tx, rx) = mpsc::channel();
    let dir = mnt.clone();
    std::thread::spawn(move || {
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| body(&dir)));
        let _ = tx.send(r);
    });
    let outcome = rx.recv_timeout(Duration::from_secs(secs));
    drop(session);
    let _ = fs::remove_dir_all(&mnt);
    match outcome {
        Ok(Ok(())) => {}
        Ok(Err(p)) => std::panic::resume_unwind(p),
        Err(_) => panic!("the mount stopped answering"),
    }
}

/// The mounter as an app starts it: its stderr is a pipe whose reading end
/// is let go once the folder is a mount. A word on stderr then fails, and it
/// must not end the mounter: on SIGTERM it says "unmounting" before it
/// drains the lick socket, and a socket dropped mid-write crashes the ship.
#[test]
fn a_mounter_whose_stderr_is_gone_still_stops_cleanly() {
    use std::net::TcpListener;
    use std::process::{Command, Stdio};
    // a ship that answers every read with an empty tree
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { continue };
            std::thread::spawn(move || {
                let mut b = [0u8; 8192];
                let _ = s.read(&mut b);
                let body = r#"{"nodes":[],"since":"s"}"#;
                let _ = write!(s, "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len());
            });
        }
    });
    let dir = std::env::temp_dir().join(format!("lattice-fs-epipe-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let (home, mnt) = (dir.join("home"), dir.join("mnt"));
    fs::create_dir_all(home.join(".config/lattice-fs")).unwrap();
    fs::create_dir_all(&mnt).unwrap();
    fs::write(home.join(format!(".config/lattice-fs/cookie-http-127.0.0.1-{port}")), "urbauth-~zod=0v1.x").unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_lattice-fs"))
        .args(["mount", mnt.to_str().unwrap()])
        .env("HOME", &home)
        .env_remove("XDG_CONFIG_HOME")
        .env("LATTICE_URL", format!("http://127.0.0.1:{port}"))
        .env_remove("LATTICE_SOCK")
        .env_remove("LATTICE_ROOT")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let said = child.stderr.take().unwrap();
    let is_mount = |mnt: &Path| fs::read_to_string("/proc/self/mounts").is_ok_and(|t| t.lines().any(|l| l.split(' ').nth(1) == mnt.to_str()));
    let until = std::time::Instant::now() + Duration::from_secs(15);
    while !is_mount(&mnt) && child.try_wait().unwrap().is_none() && std::time::Instant::now() < until {
        std::thread::sleep(Duration::from_millis(50));
    }
    if !is_mount(&mnt) {
        let _ = child.kill();
        let _ = child.wait();
        let _ = fs::remove_dir_all(&dir);
        eprintln!("skipped: no usable FUSE here");
        return;
    }
    // nobody reads what it says from here on
    drop(said);
    unsafe { libc::kill(child.id() as libc::pid_t, libc::SIGTERM) };
    let status = child.wait().unwrap();
    let left = is_mount(&mnt);
    let _ = fs::remove_dir_all(&dir);
    assert!(status.success(), "the mounter must reach its drain and unmount, and ended with {status}");
    assert!(!left, "and the folder is no longer a mount");
}

fn deletes(s: &Ship) -> Vec<String> {
    s.log().into_iter().filter(|l| l.starts_with("delete")).collect()
}

/// A page with pages under it shows as a folder holding its own file. A ship
/// before the page-only delete takes everything under a name it deletes, and
/// the mount cannot tell it from a newer one, so unlinking that file sends
/// nothing while anything is under the page: the file leaves the listing,
/// and the page's delete goes once nothing is under it. Run against both.
#[test]
fn unlinking_a_pages_own_file_never_takes_the_pages_under_it() {
    for older in [false, true] {
        let ship = Ship::with(
            &[
                ("demo", "md", "the parent body\n"),
                ("demo/child", "gmi", "child body\n"),
                ("demo/keep", "md", "kept body\n"),
                ("demo/sub/deep", "md", "deep body\n"),
                ("solo", "md", "alone\n"),
                ("again", "md", "the page made again\n"),
                ("again/kid", "md", "kid\n"),
            ],
            &[],
        );
        ship.subtree.store(older, std::sync::atomic::Ordering::SeqCst);
        let s = ship.clone();
        with_mount(if older { "unlink-parent-older" } else { "unlink-parent" }, &ship, 30, move |mnt| {
            fs::remove_file(mnt.join("demo/demo.md")).unwrap();
            assert_eq!(deletes(&s), Vec::<String>::new(), "no delete may reach the ship while pages are under it");
            assert!(!names(&mnt.join("demo")).contains(&"demo.md".to_string()), "the file is no longer listed");
            assert!(s.has("demo/child") && s.has("demo/keep") && s.has("demo/sub/deep"));
            // a page with nothing under it goes as before
            fs::remove_file(mnt.join("solo.md")).unwrap();
            assert_eq!(deletes(&s), ["delete solo"]);
            // pages under it go one by one, a deeper one with its folder, and the page waits for the last
            fs::remove_file(mnt.join("demo/child.gmi")).unwrap();
            fs::remove_file(mnt.join("demo/sub/deep.md")).unwrap();
            fs::remove_dir(mnt.join("demo/sub")).unwrap();
            assert!(s.has("demo") && s.has("demo/keep"), "{:?}", deletes(&s));
            fs::remove_file(mnt.join("demo/keep.md")).unwrap();
            assert_eq!(deletes(&s), ["delete solo", "delete demo/child", "delete demo/sub/deep", "delete demo/sub", "delete demo/keep", "delete demo"]);
            assert!(!s.has("demo"));
            // its folder went with it: nothing more is sent for it
            fs::remove_dir(mnt.join("demo")).unwrap();
            assert_eq!(deletes(&s).len(), 6);
            // a held page's file written again is that page, written over and not deleted
            fs::remove_file(mnt.join("again/again.md")).unwrap();
            fs::write(mnt.join("again/again.md"), "written again\n").unwrap();
            assert_eq!(s.body("again").as_deref(), Some(&b"written again\n"[..]));
            fs::remove_file(mnt.join("again/kid.md")).unwrap();
            assert!(s.has("again"), "a page written again is no longer held: {:?}", deletes(&s));
        });
    }
}

/// A held page whose pages under it are held too: the last unlink frees the
/// deepest, whose delete frees the one above it, and so on up. Every page
/// goes, whatever the order the files were removed in.
#[test]
fn held_pages_nested_in_held_pages_are_all_deleted() {
    for older in [false, true] {
        let ship = Ship::with(&[("demo", "md", "p\n"), ("demo/sub", "md", "s\n"), ("demo/sub/x", "md", "x\n"), ("demo/sub/y", "md", "y\n")], &[]);
        ship.subtree.store(older, std::sync::atomic::Ordering::SeqCst);
        let s = ship.clone();
        with_mount(if older { "nested-held-older" } else { "nested-held" }, &ship, 30, move |mnt| {
            fs::remove_file(mnt.join("demo/demo.md")).unwrap();
            fs::remove_file(mnt.join("demo/sub/sub.md")).unwrap();
            fs::remove_file(mnt.join("demo/sub/x.md")).unwrap();
            assert_eq!(deletes(&s), ["delete demo/sub/x"]);
            fs::remove_file(mnt.join("demo/sub/y.md")).unwrap();
            assert_eq!(deletes(&s), ["delete demo/sub/x", "delete demo/sub/y", "delete demo/sub", "delete demo"]);
            assert!(!s.has("demo") && !s.has("demo/sub"));
            assert!(!names(mnt).contains(&"demo".to_string()), "{:?}", names(mnt));
        });
    }
}

/// An editor saves by writing `name~` and renaming it onto the file. When the
/// file is a held page's own, the page is still on the ship: the rename writes
/// over it, and the page is no longer held.
#[test]
fn an_atomic_save_onto_a_held_pages_file_writes_over_the_page() {
    for older in [false, true] {
        let ship = Ship::with(&[("demo", "md", "p\n"), ("demo/kid", "md", "k\n")], &[]);
        ship.subtree.store(older, std::sync::atomic::Ordering::SeqCst);
        let s = ship.clone();
        with_mount(if older { "held-promote-older" } else { "held-promote" }, &ship, 30, move |mnt| {
            fs::remove_file(mnt.join("demo/demo.md")).unwrap();
            fs::write(mnt.join("demo/demo.md~"), "new text\n").unwrap();
            fs::rename(mnt.join("demo/demo.md~"), mnt.join("demo/demo.md")).unwrap();
            assert_eq!(s.body("demo").as_deref(), Some(&b"new text\n"[..]), "{:?}", s.log());
            // the page is written again, so the last page under it going does not delete it
            fs::remove_file(mnt.join("demo/kid.md")).unwrap();
            assert!(s.has("demo") && deletes(&s) == ["delete demo/kid"], "{:?}", s.log());
            assert_eq!(s.body("demo").as_deref(), Some(&b"new text\n"[..]));
        });
    }
}

/// A held page's delete goes at a later change. If another client made a page
/// under it meanwhile, the delete is not sent, whichever kind of ship it is:
/// a ship before the page-only delete would take that page with it.
#[test]
fn a_held_pages_delete_is_not_sent_while_another_client_has_a_page_under_it() {
    for older in [false, true] {
        let ship = Ship::with(&[("demo", "md", "p\n"), ("demo/kid", "md", "k\n")], &[]);
        ship.subtree.store(older, std::sync::atomic::Ordering::SeqCst);
        let s = ship.clone();
        with_mount(if older { "held-late-older" } else { "held-late" }, &ship, 30, move |mnt| {
            fs::remove_file(mnt.join("demo/demo.md")).unwrap();
            // another client makes a page under it, and the mount has not heard
            s.pages.lock().unwrap().insert("demo/late".into(), ("md".into(), b"precious\n".to_vec()));
            fs::remove_file(mnt.join("demo/kid.md")).unwrap();
            assert!(s.has("demo/late") && s.has("demo"), "older={older}: {:?}", s.log());
            assert_eq!(deletes(&s), ["delete demo/kid"]);
        });
    }
}

/// `rm -r` and `remove_dir_all` of a page's folder, with pages under it that
/// sort before its own file and after it: both work, and the page's delete
/// goes only once nothing is under it, on either kind of ship.
#[test]
fn removing_a_page_folder_works_whichever_side_of_its_own_file_its_pages_sort() {
    for (older, rm) in [(false, true), (true, true), (false, false), (true, false)] {
        let ship = Ship::with(
            &[
                ("demo", "md", "the parent body\n"),
                ("demo/alpha", "md", "sorts before the page's own file\n"),
                ("demo/zeta", "md", "sorts after it\n"),
                ("other", "md", "x\n"),
            ],
            &[],
        );
        ship.subtree.store(older, std::sync::atomic::Ordering::SeqCst);
        let s = ship.clone();
        with_mount(&format!("rm-r-{older}-{rm}"), &ship, 30, move |mnt| {
            assert_eq!(names(&mnt.join("demo")), ["alpha.md", "demo.md", "zeta.md"]);
            if rm {
                let out = std::process::Command::new("rm").arg("-r").arg(mnt.join("demo")).output().unwrap();
                assert!(out.status.success(), "rm -r: {}", String::from_utf8_lossy(&out.stderr));
            } else {
                fs::remove_dir_all(mnt.join("demo")).unwrap();
            }
            assert!(!s.has("demo") && !s.has("demo/alpha") && !s.has("demo/zeta") && s.has("other"));
            let log = deletes(&s);
            let at = log.iter().position(|l| l == "delete demo").expect("the page's delete was sent");
            assert!(log[..at].contains(&"delete demo/alpha".to_string()) && log[..at].contains(&"delete demo/zeta".to_string()), "the page's delete went before the pages under it: {log:?}");
            assert_eq!(log.len(), 3, "each once: {log:?}");
            assert!(!names(mnt).contains(&"demo".to_string()));
        });
    }
}

/// The ship's move of a page carries every page under it (`+move-pages`), so
/// a rename of the page's own file is refused while pages are under it, as
/// an unlink of it is held. A folder and a page with nothing under it move as
/// before.
#[test]
fn a_rename_of_a_pages_own_file_never_moves_the_pages_under_it() {
    let ship = Ship::with(&[("demo", "md", "the parent body\n"), ("demo/zeta", "md", "z\n"), ("solo", "md", "s\n")], &[]);
    let s = ship.clone();
    with_mount("mv-parent", &ship, 30, move |mnt| {
        let moves = |s: &Ship| s.log().into_iter().filter(|l| l.starts_with("mv")).collect::<Vec<_>>();
        let e = fs::rename(mnt.join("demo/demo.md"), mnt.join("moved.md")).unwrap_err();
        assert_eq!(e.raw_os_error(), Some(libc::ENOTEMPTY));
        let e = fs::rename(mnt.join("demo/demo.md"), mnt.join("demo/renamed.md")).unwrap_err();
        assert_eq!(e.raw_os_error(), Some(libc::ENOTEMPTY));
        assert_eq!(moves(&s), Vec::<String>::new(), "no move may reach the ship");
        assert!(names(&mnt.join("demo")).contains(&"demo.md".to_string()) && s.has("demo") && s.has("demo/zeta"));
        fs::rename(mnt.join("solo.md"), mnt.join("alone.md")).unwrap();
        fs::rename(mnt.join("demo"), mnt.join("moved")).unwrap();
        assert_eq!(moves(&s), ["mv solo alone", "mv demo moved"]);
    });
}

/// truncate(2), then the page moves on elsewhere, then something opens the
/// file to read it: the read must never save the truncate over the newer
/// page. Looped, because the old failure hung on which handle a lookup met
/// first and on when RELEASE arrived.
#[test]
fn a_later_reader_never_saves_a_truncate() {
    let ship = Ship::with(&[("note", "md", "hello\n")], &[]);
    let s = ship.clone();
    with_mount("trunc-loop", &ship, 120, move |dir| {
        use std::ffi::CString;
        let p = dir.join("note.md");
        let c = CString::new(p.to_str().unwrap()).unwrap();
        for i in 0..500 {
            fs::write(&p, format!("version {i}\n")).unwrap();
            let reader = fs::File::open(&p).unwrap();
            assert_eq!(unsafe { libc::truncate(c.as_ptr(), 0) }, 0, "round {i}");
            assert_eq!(s.body("note").unwrap(), b"", "round {i}: truncate(2) never reached the ship");
            // the page moves on elsewhere
            s.pages
                .lock()
                .unwrap()
                .insert("note".into(), ("md".into(), format!("remote {i}\n").into_bytes()));
            drop(reader);
            let mut buf = String::new();
            fs::File::open(&p).unwrap().read_to_string(&mut buf).unwrap();
            assert_eq!(
                s.body("note").unwrap(),
                format!("remote {i}\n").as_bytes(),
                "round {i}: a read-only open saved the truncate over a later edit"
            );
        }
    });
}

/// A name that is not UTF-8 is refused, never mangled into U+FFFD and made
/// a page.
#[test]
fn a_name_that_is_not_utf8_never_becomes_a_page() {
    use std::os::unix::ffi::OsStrExt;
    let ship = Ship::with(&[("ok", "md", "fine\n")], &[]);
    let s = ship.clone();
    with_mount("names", &ship, 10, move |dir| {
        let bad = dir.join(std::ffi::OsStr::from_bytes(b"caf\xe9.md"));
        let e = fs::File::create(&bad).unwrap_err();
        assert_eq!(e.raw_os_error(), Some(libc::EILSEQ), "{e}");
        let e = fs::create_dir(dir.join(std::ffi::OsStr::from_bytes(b"d\xff"))).unwrap_err();
        assert_eq!(e.raw_os_error(), Some(libc::EILSEQ), "{e}");
        let e = fs::rename(dir.join("ok.md"), &bad).unwrap_err();
        assert_eq!(e.raw_os_error(), Some(libc::EILSEQ), "{e}");
        assert_eq!(s.pages.lock().unwrap().keys().cloned().collect::<Vec<_>>(), vec!["ok".to_string()]);
        assert!(s.dirs.lock().unwrap().is_empty());
        assert_eq!(read_to_string(&dir.join("ok.md")), "fine\n");
    });
}

/// A name typed decomposed (e + U+0301, as macOS spells it) is the same file
/// as the composed one, not a second page that looks identical.
#[test]
fn a_decomposed_name_finds_the_composed_page() {
    let ship = Ship::with(&[("ok", "md", "fine\n")], &[]);
    let s = ship.clone();
    with_mount("nfc", &ship, 10, move |dir| {
        fs::write(dir.join("cafe\u{301}.txt"), "one\n").unwrap();
        assert_eq!(read_to_string(&dir.join("caf\u{e9}.txt")), "one\n");
        fs::write(dir.join("caf\u{e9}.txt"), "two\n").unwrap();
        assert_eq!(read_to_string(&dir.join("cafe\u{301}.txt")), "two\n");
        let mut pages: Vec<String> = s.pages.lock().unwrap().keys().cloned().collect();
        pages.sort();
        assert_eq!(pages, vec!["caf\u{e9}".to_string(), "ok".to_string()]);
    });
}

/// On a ship advertising `page_only_del: true`, unlinking a parent page's own
/// file sends the delete right away, keeps descendants intact, leaves the dir
/// as a pure folder, survives remount without resurrection, supports `rm -r`
/// in any order, and allows recreating the page cleanly.
#[test]
fn page_only_del_ship_deletes_parent_immediately_and_supports_rm_r_and_recreate() {
    // 1. Direct page-only delete, remount without resurrection, and recreate.
    let ship = Ship::with(
        &[
            ("demo", "md", "parent\n"),
            ("demo/child", "md", "child\n"),
            ("again", "md", "old\n"),
            ("again/kid", "md", "kid\n"),
        ],
        &[],
    );
    ship.page_only_del.store(true, std::sync::atomic::Ordering::SeqCst);
    let s = ship.clone();
    with_mount("pod-direct", &ship, 30, move |mnt| {
        fs::remove_file(mnt.join("demo/demo.md")).unwrap();
        assert_eq!(deletes(&s), ["delete demo"]);
        assert!(!s.has("demo") && s.has("demo/child"));
        assert_eq!(names(&mnt.join("demo")), ["child.md"]);

        // Recreating a page-only-deleted file writes a fresh page with new=true.
        fs::remove_file(mnt.join("again/again.md")).unwrap();
        assert!(!s.has("again") && s.has("again/kid"));
        fs::write(mnt.join("again/again.md"), "fresh\n").unwrap();
        assert_eq!(s.body("again").as_deref(), Some(&b"fresh\n"[..]));
        assert!(!s.has("again/again"));
    });
    // Remounting sees demo as a pure folder with child.md and no demo.md.
    let s2 = ship.clone();
    with_mount("pod-remount", &ship, 30, move |mnt| {
        assert_eq!(names(&mnt.join("demo")), ["child.md"]);
        assert!(!s2.has("demo") && s2.has("demo/child"));
    });

    // 2. `rm -r` and `remove_dir_all` clean up the folder and page-gone marker.
    for rm in [true, false] {
        let ship = Ship::with(
            &[
                ("demo", "md", "parent\n"),
                ("demo/alpha", "md", "a\n"),
                ("demo/zeta", "md", "z\n"),
                ("other", "md", "o\n"),
            ],
            &[],
        );
        ship.page_only_del.store(true, std::sync::atomic::Ordering::SeqCst);
        let s = ship.clone();
        with_mount(&format!("pod-rm-r-{rm}"), &ship, 30, move |mnt| {
            if rm {
                let out = std::process::Command::new("rm")
                    .arg("-r")
                    .arg(mnt.join("demo"))
                    .output()
                    .unwrap();
                assert!(out.status.success(), "rm -r: {}", String::from_utf8_lossy(&out.stderr));
            } else {
                fs::remove_dir_all(mnt.join("demo")).unwrap();
            }
            assert!(!s.has("demo") && !s.has("demo/alpha") && !s.has("demo/zeta") && s.has("other"));
            assert!(s.dirs.lock().unwrap().is_empty(), "empty pure folder removed on rmdir");
            assert!(s.page_gone.lock().unwrap().is_empty(), "page-gone marker cleared");
        });
    }
}

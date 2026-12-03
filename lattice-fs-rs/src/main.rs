//! lattice-fs: mount the lattice page tree as a FUSE filesystem.
//!
//!   lattice-fs auth              log in once, store the session cookie
//!   lattice-fs mount <dir>       mount the page tree at <dir> (foreground)
//!   lattice-fs errors <page>     print a page's latest evaluator error
//!
//! Config (env): LATTICE_URL (default http://localhost:8080; https, or
//!               plain http to a loopback/LAN address only),
//!               LATTICE_CODE (+code for unattended auth),
//!               cookie at ~/.config/lattice-fs/cookie-<scheme>-<host>-<port>
//!               (mode 600, one per ship).
//!
//! The projections, transports, and mount helpers live in the lattice_fs
//! library (src/lib.rs). This binary is CLI parsing plus the lick branch.

use std::sync::Arc;

use lattice_fs::eyre::EyreTransport;
use lattice_fs::projection::Projection;
use lattice_fs::transport::Transport;
use lattice_fs::{
    cookie_path_for, eyre::check_ship_url, projection_http, projection_lick, resolve_root, Root,
};

/// LATTICE_URL, held to the ship URL rule before anything is sent to it.
fn base_url() -> Result<String, String> {
    let url = std::env::var("LATTICE_URL").unwrap_or_else(|_| "http://localhost:8080".into());
    check_ship_url(&url)?;
    Ok(url)
}

/// lick when LATTICE_SOCK is set (native local IPC, no cookie), else Eyre
/// HTTP. The generic ball API is HTTP-only, so a generic root takes HTTP
/// whatever LATTICE_SOCK says.
fn make_projection(root: &str) -> Result<Arc<dyn Projection>, String> {
    match (std::env::var("LATTICE_SOCK"), resolve_root(root)) {
        (Ok(sock), Root::Lattice(_)) => {
            let ship = std::env::var("LATTICE_SHIP")
                .map_err(|_| "LATTICE_SOCK set but LATTICE_SHIP missing (e.g. ~tyr)".to_string())?;
            projection_lick(&sock, &ship, root)
        }
        _ => {
            let url = base_url()?;
            projection_http(&url, &cookie_path_for(&url)?, root)
        }
    }
}

fn cmd_auth() -> Result<(), String> {
    let url = base_url()?;
    let t = EyreTransport::new(&url, &cookie_path_for(&url)?);
    t.login(read_code()).map_err(|e| e.msg)?;
    println!("logged in as {}; cookie stored.", t.ship().map_err(|e| e.msg)?);
    Ok(())
}

fn cmd_errors(name: &str, root: &str) -> Result<(), String> {
    let proj = make_projection(root)?;
    let out = proj.errors(name).map_err(|e| e.msg)?;
    if !out.is_empty() {
        println!("{out}");
    }
    Ok(())
}

fn cmd_mount(mnt: &str, root: &str) -> Result<(), String> {
    //  Block SIGINT/SIGTERM before any mount thread is spawned, so they
    //  inherit the block and the signal is ours to wait for. Without this a
    //  Ctrl-C (or a service stop) would drop the lick socket mid-write, which
    //  drives vere's %lick error handler into a stack overflow and segfaults
    //  the ship. We wait for the signal, quiesce the socket, then unmount.
    block_term_signals();
    let proj = make_projection(root)?;
    let ship = proj.ship();
    std::fs::create_dir_all(mnt).ok();
    {
        //  stdout may be a pipe nobody reads: that must not end the mount either
        use std::io::Write as _;
        let _ = writeln!(std::io::stdout(), "mounting lattice ({ship}) at {mnt} — Ctrl-C to unmount");
    }
    let session = lattice_fs::spawn(proj.clone(), mnt).map_err(|e| e.to_string())?;

    wait_for_term_signal();
    //  said with `say!`: a panic here would skip the quiesce below
    lattice_fs::say!("\nunmounting {mnt} …");
    //  drain any reply in flight and half-close the lick socket cleanly
    proj.quiesce(QUIESCE_BOUND);
    //  then unmount, bounded: a wedged FUSE op must not hang the exit. The
    //  quiesce above already wound the socket down (or left a reply still
    //  owed to the drainer), which is what protects the ship;
    //  if the unmount itself stalls we return and let the process exit.
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = session.umount_and_join();
        let _ = tx.send(());
    });
    if rx.recv_timeout(QUIESCE_BOUND + std::time::Duration::from_secs(2)).is_err() {
        lattice_fs::say!("unmount did not finish in time; exiting anyway");
    }
    Ok(())
}

/// How long the lick socket gets to drain and half-close on shutdown. Matches
/// the desktop shell's bound; see Transport::quiesce for why it exists.
const QUIESCE_BOUND: std::time::Duration = std::time::Duration::from_secs(2);

/// Block SIGINT and SIGTERM in the calling thread so that threads spawned
/// afterwards inherit the block and the signal can be waited for with
/// `wait_for_term_signal` instead of killing the process outright.
fn block_term_signals() {
    unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        libc::sigaddset(&mut set, libc::SIGINT);
        libc::sigaddset(&mut set, libc::SIGTERM);
        libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
    }
}

/// Block until SIGINT or SIGTERM is delivered. Pairs with
/// `block_term_signals`, which must have run first.
fn wait_for_term_signal() {
    unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        libc::sigaddset(&mut set, libc::SIGINT);
        libc::sigaddset(&mut set, libc::SIGTERM);
        let mut sig: libc::c_int = 0;
        libc::sigwait(&set, &mut sig);
    }
}

/// Read a +code from the tty without echo. Returns None if LATTICE_CODE is set
/// (login() picks it up) or on read failure.
fn read_code() -> Option<String> {
    use std::io::{BufRead, Write};
    if std::env::var_os("LATTICE_CODE").is_some() {
        return None;
    }
    eprint!("ship +code (hidden): ");
    let _ = std::io::stderr().flush();
    let fd = 0;
    let mut term: libc::termios = unsafe { std::mem::zeroed() };
    let have_tty = unsafe { libc::tcgetattr(fd, &mut term) } == 0;
    let saved = term;
    if have_tty {
        term.c_lflag &= !libc::ECHO;
        unsafe { libc::tcsetattr(fd, libc::TCSANOW, &term) };
    }
    let mut line = String::new();
    let _ = std::io::stdin().lock().read_line(&mut line);
    if have_tty {
        unsafe { libc::tcsetattr(fd, libc::TCSANOW, &saved) };
        eprintln!();
    }
    let line = line.trim().to_string();
    if line.is_empty() {
        None
    } else {
        Some(line)
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    // --root <val> may appear anywhere after the command. LATTICE_ROOT is the
    // env fallback. Everything else is positional (the mountpoint / page name).
    let mut root = std::env::var("LATTICE_ROOT").unwrap_or_default();
    let mut pos: Vec<String> = Vec::new();
    let mut i = 2;
    while i < args.len() {
        if args[i] == "--root" {
            match args.get(i + 1) {
                Some(v) => {
                    root = v.clone();
                    i += 2;
                    continue;
                }
                None => {
                    eprintln!("error: --root needs a value");
                    std::process::exit(2);
                }
            }
        }
        pos.push(args[i].clone());
        i += 1;
    }
    let r = match args.get(1).map(String::as_str) {
        Some("auth") => cmd_auth(),
        Some("mount") => match pos.first() {
            Some(m) => cmd_mount(m, &root),
            None => Err("usage: lattice-fs mount <dir> [--root <path>]".into()),
        },
        Some("errors") => match pos.first() {
            Some(n) => cmd_errors(n, &root),
            None => Err("usage: lattice-fs errors <page> [--root <path>]".into()),
        },
        _ => {
            eprintln!("usage: lattice-fs auth | mount <dir> [--root <path>] | errors <page>");
            std::process::exit(2);
        }
    };
    if let Err(e) = r {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

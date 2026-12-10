//! Single-instance IPC lock and `urb://` deep-link forwarding.
//!
//! Each `config_dir()` (respecting `XDG_CONFIG_HOME`, so isolated tests and
//! multi-ship profiles never collide with a running user instance) owns one
//! local IPC endpoint:
//! - Unix: a `0600` Unix domain socket (`instance.sock`, or a hashed path in
//!   the temp directory when `config_dir` exceeds `sun_path` bounds).
//! - Windows: a loopback `127.0.0.1:0` TCP listener authenticated by a
//!   CSPRNG token written to `instance.lock`.
//!
//! When a second `lattice-rune` process starts (for example, launched by the OS
//! to open a `urb://~ship/path` link), it forwards the URL or focus signal to
//! the running primary instance and exits cleanly.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

/// Maximum accepted `urb://` link length.
const URL_MAX: usize = 2048;

/// Maximum incoming IPC line length.
const LINE_MAX: usize = 4096;

/// An incoming signal forwarded from a secondary launch or OS deep-link handler.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Focus,
    Open(String),
}

/// Result of attempting to claim the single-instance lock for a config directory.
pub enum Acquire {
    /// This process is the primary instance and owns the listener until `Guard` drops.
    Primary(Guard),
    /// A running primary instance accepted the forwarded signal; this process should exit.
    Forwarded,
}

/// Active primary-instance listener guard. Removes the IPC endpoint on drop.
pub struct Guard {
    cleanup_path: PathBuf,
    stop: Arc<AtomicBool>,
}

impl Drop for Guard {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = std::fs::remove_file(&self.cleanup_path);
    }
}

type Inbox = Arc<Mutex<Vec<Event>>>;
type WakeFn = Arc<Mutex<Option<Box<dyn Fn() + Send + Sync>>>>;

fn global_inbox() -> &'static Inbox {
    static INBOX: OnceLock<Inbox> = OnceLock::new();
    INBOX.get_or_init(|| Arc::new(Mutex::new(Vec::new())))
}

fn global_wake() -> &'static WakeFn {
    static WAKE: OnceLock<WakeFn> = OnceLock::new();
    WAKE.get_or_init(|| Arc::new(Mutex::new(None)))
}

/// Registers a callback invoked whenever a forwarded event or OS deep link arrives
/// (typically waking and raising the primary window).
pub fn set_on_event(f: impl Fn() + Send + Sync + 'static) {
    if let Ok(mut g) = global_wake().lock() {
        *g = Some(Box::new(f));
    }
}

/// Drains all queued incoming events for the primary UI loop.
pub fn drain() -> Vec<Event> {
    global_inbox().lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default()
}

/// Strictly validates a `urb://` deep-link URL arriving from CLI args or IPC.
pub fn validate_urb_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > URL_MAX {
        return None;
    }
    let rest = trimmed.strip_prefix("urb://")?;
    if trimmed.chars().any(|c| c.is_control() || c.is_whitespace() || matches!(c, '"' | '\'' | '\\' | '<' | '>')) {
        return None;
    }
    let (ship, path) = match rest.split_once('/') {
        Some((s, p)) => (s, p),
        None => return None,
    };
    if !ship.starts_with('~') || ship.len() < 4 || !ship[1..].bytes().all(|b| b.is_ascii_lowercase() || b == b'-') {
        return None;
    }
    if path.is_empty() {
        return None;
    }
    let clean = path.split(['?', '#']).next().unwrap_or("");
    let segs: Vec<&str> = clean.strip_suffix('/').unwrap_or(clean).split('/').collect();
    if segs.iter().any(|s| s.is_empty() || *s == "." || *s == "..") {
        return None;
    }
    Some(trimmed.to_owned())
}

/// Extracts the first valid `urb://` link from process command-line arguments.
pub fn extract_urb_arg(args: impl IntoIterator<Item = String>) -> Option<String> {
    args.into_iter().skip(1).find_map(|a| validate_urb_url(&a))
}

fn parse_command(line: &str) -> Option<Event> {
    let line = line.trim();
    if line == "FOCUS" {
        return Some(Event::Focus);
    }
    if let Some(url) = line.strip_prefix("OPEN ") {
        return validate_urb_url(url).map(Event::Open);
    }
    None
}

fn format_command(urb_url: Option<&str>) -> String {
    match urb_url.and_then(validate_urb_url) {
        Some(u) => format!("OPEN {u}\n"),
        None => "FOCUS\n".to_owned(),
    }
}

/// Computes the Unix socket path for `config_dir`, falling back to a per-user
/// hashed path in `$XDG_RUNTIME_DIR` (or `temp_dir()` scoped by UID) when
/// `config_dir/instance.sock` would exceed Unix `sun_path` limits.
#[cfg(unix)]
fn unix_socket_path(config_dir: &Path) -> PathBuf {
    let direct = config_dir.join("instance.sock");
    if direct.as_os_str().len() <= 96 {
        return direct;
    }
    let h = config_dir.as_os_str().as_encoded_bytes().iter().fold(0xcbf2_9ce4_8422_2325u64, |acc, &b| {
        (acc ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
    });
    if let Some(rt) = std::env::var_os("XDG_RUNTIME_DIR").filter(|s| !s.is_empty()) {
        let p = PathBuf::from(rt).join(format!("lattice-rune-{h:016x}.sock"));
        if p.as_os_str().len() <= 96 {
            return p;
        }
    }
    unsafe extern "C" {
        fn getuid() -> u32;
    }
    let uid = unsafe { getuid() };
    std::env::temp_dir().join(format!("lattice-rune-{uid}-{h:016x}.sock"))
}

#[cfg(unix)]
struct FlockGuard(std::fs::File);

#[cfg(unix)]
impl Drop for FlockGuard {
    fn drop(&mut self) {
        use std::os::unix::io::AsRawFd;
        const LOCK_UN: i32 = 8;
        unsafe extern "C" {
            fn flock(fd: i32, operation: i32) -> i32;
        }
        unsafe {
            let _ = flock(self.0.as_raw_fd(), LOCK_UN);
        }
    }
}

#[cfg(unix)]
fn acquire_flock(lock_path: &Path) -> Option<FlockGuard> {
    use std::os::unix::fs::OpenOptionsExt;
    use std::os::unix::io::AsRawFd;
    const LOCK_EX: i32 = 2;
    unsafe extern "C" {
        fn flock(fd: i32, operation: i32) -> i32;
    }
    let f = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .mode(0o600)
        .open(lock_path)
        .ok()?;
    let rc = unsafe { flock(f.as_raw_fd(), LOCK_EX) };
    (rc == 0).then_some(FlockGuard(f))
}

#[cfg(unix)]
fn acquire_with(config_dir: &Path, urb_url: Option<&str>, inbox: Inbox, wake: WakeFn) -> Result<Acquire, String> {
    use std::io::ErrorKind;
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::{UnixListener, UnixStream};

    let sock = unix_socket_path(config_dir);
    let cmd = format_command(urb_url);
    if let Some(parent) = sock.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    // Serialize the connect-or-bind transition across simultaneous launches so
    // two cold starts cannot race and unlink each other's socket.
    let _flock = acquire_flock(&sock.with_extension("lock"));

    // Try forwarding to an already-running primary instance first.
    match UnixStream::connect(&sock) {
        Ok(mut stream) => {
            // The primary socket accepted our connection: NEVER unlink it even if
            // the reply is slow while the primary is momentarily busy.
            let _ = stream.set_write_timeout(Some(Duration::from_millis(1500)));
            let _ = stream.set_read_timeout(Some(Duration::from_millis(1500)));
            if stream.write_all(cmd.as_bytes()).is_ok() && stream.flush().is_ok() {
                let mut reply = String::new();
                let mut reader = BufReader::new(stream);
                if reader.read_line(&mut reply).is_ok() && reply.trim() == "OK" {
                    return Ok(Acquire::Forwarded);
                }
            }
            return Err("primary instance is running but did not respond in time".into());
        }
        Err(e) if matches!(e.kind(), ErrorKind::ConnectionRefused | ErrorKind::NotFound) => {
            // Stale socket left by a crashed primary (or no socket yet): safe to remove.
            let _ = std::fs::remove_file(&sock);
        }
        Err(e) => {
            return Err(format!("could not connect to instance socket: {e}"));
        }
    }

    let listener = UnixListener::bind(&sock).map_err(|e| format!("bind instance socket: {e}"))?;
    let _ = std::fs::set_permissions(&sock, std::fs::Permissions::from_mode(0o600));

    let stop = Arc::new(AtomicBool::new(false));
    let stop_bg = stop.clone();
    let _ = std::thread::Builder::new().name("instance-ipc".into()).spawn(move || {
        for stream in listener.incoming() {
            if stop_bg.load(Ordering::SeqCst) {
                break;
            }
            let Ok(mut stream) = stream else { continue };
            let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
            let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));
            let mut buf = Vec::new();
            let mut reader = BufReader::new(&stream);
            let mut limited = reader.by_ref().take(LINE_MAX as u64);
            if limited.read_until(b'\n', &mut buf).is_ok() {
                let line = String::from_utf8_lossy(&buf);
                if let Some(ev) = parse_command(&line) {
                    if let Ok(mut q) = inbox.lock() {
                        q.push(ev);
                        if q.len() > 64 {
                            let over = q.len() - 64;
                            q.drain(..over);
                        }
                    }
                    if let Ok(g) = wake.lock()
                        && let Some(cb) = g.as_ref() {
                            cb();
                        }
                    let _ = stream.write_all(b"OK\n");
                    let _ = stream.flush();
                } else {
                    let _ = stream.write_all(b"ERR\n");
                }
            }
        }
    });

    Ok(Acquire::Primary(Guard { cleanup_path: sock, stop }))
}

#[cfg(not(unix))]
fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

#[cfg(not(unix))]
fn acquire_with(config_dir: &Path, urb_url: Option<&str>, inbox: Inbox, wake: WakeFn) -> Result<Acquire, String> {
    use std::net::{TcpListener, TcpStream};

    let lock_file = config_dir.join("instance.lock");
    let cmd = format_command(urb_url);

    // Try forwarding to an existing primary using the port and token in instance.lock.
    if let Ok(text) = std::fs::read_to_string(&lock_file) {
        let mut parts = text.split_whitespace();
        if let (Some(port_s), Some(tok)) = (parts.next(), parts.next()) {
            if let Ok(port) = port_s.parse::<u16>() {
                if let Ok(mut stream) = TcpStream::connect_timeout(&std::net::SocketAddr::from(([127, 0, 0, 1], port)), Duration::from_millis(500)) {
                    let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));
                    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
                    let payload = format!("{tok} {cmd}");
                    if stream.write_all(payload.as_bytes()).is_ok() && stream.flush().is_ok() {
                        let mut reply = String::new();
                        let mut reader = BufReader::new(stream);
                        if reader.read_line(&mut reply).is_ok() && reply.trim() == "OK" {
                            return Ok(Acquire::Forwarded);
                        }
                    }
                }
            }
        }
    }

    // Bind a loopback listener with an authenticated CSPRNG token.
    std::fs::create_dir_all(config_dir).map_err(|e| e.to_string())?;
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| format!("bind instance tcp: {e}"))?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let token = crate::api::random_hex(16)?;
    crate::api::write_private(&lock_file, format!("{port} {token}\n").as_bytes())?;

    let stop = Arc::new(AtomicBool::new(false));
    let stop_bg = stop.clone();
    let _ = std::thread::Builder::new().name("instance-ipc".into()).spawn(move || {
        for stream in listener.incoming() {
            if stop_bg.load(Ordering::SeqCst) {
                break;
            }
            let Ok(mut stream) = stream else { continue };
            let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
            let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));
            let mut buf = Vec::new();
            let mut reader = BufReader::new(&stream);
            let mut limited = reader.by_ref().take(LINE_MAX as u64);
            if limited.read_until(b'\n', &mut buf).is_ok() {
                let line = String::from_utf8_lossy(&buf);
                if let Some((tok, rest)) = line.trim().split_once(' ') {
                    if ct_eq(tok.as_bytes(), token.as_bytes()) {
                        if let Some(ev) = parse_command(rest) {
                            if let Ok(mut q) = inbox.lock() {
                                q.push(ev);
                                if q.len() > 64 {
                                    let over = q.len() - 64;
                                    q.drain(..over);
                                }
                            }
                            if let Ok(g) = wake.lock() {
                                if let Some(cb) = g.as_ref() {
                                    cb();
                                }
                            }
                            let _ = stream.write_all(b"OK\n");
                            let _ = stream.flush();
                            continue;
                        }
                    }
                }
                let _ = stream.write_all(b"ERR\n");
            }
        }
    });

    Ok(Acquire::Primary(Guard { cleanup_path: lock_file, stop }))
}

/// Acquires the single-instance lock for the current `api::config_dir()` (respecting
/// `XDG_CONFIG_HOME`). Returns `None` if no config directory is available or the lock
/// could not be created (in which case the caller still launches normally).
pub fn acquire(urb_url: Option<&str>) -> Option<Acquire> {
    let dir = crate::api::config_dir()?;
    acquire_with(&dir, urb_url, global_inbox().clone(), global_wake().clone()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_urb_deep_links_strictly() {
        assert_eq!(validate_urb_url("urb://~zod/notes/plan").as_deref(), Some("urb://~zod/notes/plan"));
        assert_eq!(validate_urb_url("urb://~sampel-palnet/docs/").as_deref(), Some("urb://~sampel-palnet/docs/"));
        for bad in [
            "",
            "https://example.com",
            "urb://~zod",
            "urb://~zod/",
            "urb://zod/notes",
            "urb://~ZOD/notes",
            "urb://~zod/a/../b",
            "urb://~zod/a\nb",
            "urb://~zod/a b",
            "urb://~zod/a\"b",
            "javascript:alert(1)",
        ] {
            assert_eq!(validate_urb_url(bad), None, "must reject {bad:?}");
        }
        assert_eq!(
            extract_urb_arg(["lattice-rune".into(), "--flag".into(), "urb://~nec/hi".into()]),
            Some("urb://~nec/hi".into())
        );
    }

    #[test]
    fn single_instance_forwards_urb_links_and_focus_to_primary() {
        let dir = std::env::temp_dir().join(format!("lr-inst-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let inbox: Inbox = Arc::new(Mutex::new(Vec::new()));
        let wakes = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let wakes_cb = wakes.clone();
        let wake: WakeFn = Arc::new(Mutex::new(Some(Box::new(move || {
            wakes_cb.fetch_add(1, Ordering::SeqCst);
        }))));

        // First launch becomes primary.
        let primary = match acquire_with(&dir, None, inbox.clone(), wake.clone()).unwrap() {
            Acquire::Primary(g) => g,
            Acquire::Forwarded => panic!("first instance must become primary"),
        };

        // Second launch with a urb:// URL forwards it and exits.
        assert!(matches!(
            acquire_with(&dir, Some("urb://~sampel-palnet/notes/hello"), inbox.clone(), wake.clone()).unwrap(),
            Acquire::Forwarded
        ));

        // Third launch with no URL sends a Focus signal.
        assert!(matches!(
            acquire_with(&dir, None, inbox.clone(), wake.clone()).unwrap(),
            Acquire::Forwarded
        ));

        // Primary receives both events in order and its wake callback fired.
        let events = inbox.lock().unwrap().clone();
        assert_eq!(
            events,
            vec![
                Event::Open("urb://~sampel-palnet/notes/hello".into()),
                Event::Focus,
            ]
        );
        assert!(wakes.load(Ordering::SeqCst) >= 2);

        // Dropping primary cleans up the lock/socket so a new launch can become primary again.
        drop(primary);
        let dir2 = std::env::temp_dir().join(format!("lr-inst-test2-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir2);
        std::fs::create_dir_all(&dir2).unwrap();
        let p2 = acquire_with(&dir2, None, inbox.clone(), wake.clone()).unwrap();
        assert!(matches!(p2, Acquire::Primary(_)), "separate config dir is an independent instance");
        drop(p2);

        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&dir2);
    }
}

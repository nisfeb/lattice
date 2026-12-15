//! System notifications, raised by the notifier each system already
//! has: `notify-send` on Linux (or the session bus by `gdbus`), the
//! script runner on a Mac, PowerShell on Windows. Rune has no call for
//! one. A notification is a title and a body, and nothing else: no
//! icon of its own, no sound, no action, and a press on it does nothing
//! here. The words reach the notifier as arguments or in the
//! environment, never inside a script's text.

/// A new share, as the ship's `/beacon/shares` stamp tells it.
#[derive(Clone, Debug, PartialEq)]
pub struct Share {
    /// What tells this telling from another: who, what and when.
    pub key: String,
    pub title: String,
    pub body: String,
}

/// How long a notification's title and body may be, in characters, as the desktop app has them.
const TITLE_MAX: usize = 120;
const BODY_MAX: usize = 200;

/// A notification's text: no control characters, none of the marks
/// that turn the direction of the text after them, and `max` characters
/// at most. A page's name comes from another ship.
pub fn text(s: &str, max: usize) -> String {
    // the marks that turn the text, break the line, or take no room
    let turns = |c: char| matches!(c, '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}');
    s.chars().filter(|c| !c.is_control() && !turns(*c)).take(max).collect()
}

/// The notification a share stamp asks for: only an `add`, a page or a
/// folder new to what is shared with this ship. A mode changed, a share
/// told again and one taken back raise none, as in the web client
/// (`ui-src/lattice/73r-access.js`).
pub fn share(stamp: &str) -> Option<Share> {
    let v: serde_json::Value = serde_json::from_str(stamp).ok()?;
    let word = |k: &str| v.get(k).and_then(serde_json::Value::as_str).filter(|s| !s.is_empty());
    let (host, path) = (word("host")?, word("path")?);
    if word("op") != Some("add") {
        return None;
    }
    // a memory is told by its key, and never by the path it is kept at
    let sh = crate::swm::from_path(host, path);
    let body = if sh.know() {
        format!("{} ({}), in shared with me", if sh.dir { "A memory folder" } else { "A memory" }, sh.name())
    } else {
        format!("{}, in shared with me", if crate::swm::is_dir_at(path) { "A folder" } else { "A page" })
    };
    Some(Share {
        key: format!("{host} {path} {}", word("t").unwrap_or_default()),
        title: text(&format!("{host} shared {} with you", if sh.know() { crate::swm::name(&sh) } else { crate::swm::name_at(path) }), TITLE_MAX),
        body: text(&body, BODY_MAX),
    })
}

/// A host-side move of a shared file or folder from `/beacon/shares` (`op: "move"`):
/// returns `(host, old_path, new_path)` so open views remap in place.
pub fn share_move(stamp: &str) -> Option<(String, String, String)> {
    let v: serde_json::Value = serde_json::from_str(stamp).ok()?;
    let word = |k: &str| v.get(k).and_then(serde_json::Value::as_str).filter(|s| !s.is_empty());
    if word("op") != Some("move") {
        return None;
    }
    Some((word("host")?.to_owned(), word("old")?.to_owned(), word("path")?.to_owned()))
}

/// Takes a telling's key, and says whether it is new. The last fifty are held.
// ponytail: held in memory. A share told again after a restart is said again. Kept with the preferences if that annoys
pub fn once(seen: &mut Vec<String>, key: &str) -> bool {
    if seen.iter().any(|k| k == key) {
        return false;
    }
    seen.push(key.to_owned());
    if seen.len() > 50 {
        seen.remove(0);
    }
    true
}

/// A notifier to run: the program, its arguments, and what it reads from its environment.
#[cfg(not(target_arch = "wasm32"))]
type Run = (&'static str, Vec<String>, Vec<(&'static str, String)>);

/// The notifiers of this system, in the order they are tried.
#[cfg(not(target_arch = "wasm32"))]
fn notifiers(title: &str, body: &str) -> Vec<Run> {
    let (title, body) = (text(title, TITLE_MAX), text(body, BODY_MAX));
    // ponytail: the Mac and Windows notifiers are written and were never run. Checked when the app is tried there
    if cfg!(target_os = "macos") {
        // the words are arguments to the script, never part of it, and are given as they are: `system attribute` spoils any letter that is not ASCII. `--` ends osascript's options so a leading dash is never read as a flag.
        let mut args: Vec<String> = ["on run argv", "display notification (item 2 of argv) with title (item 1 of argv)", "end run"].iter().flat_map(|l| ["-e".to_owned(), (*l).to_owned()]).collect();
        args.extend(["--".to_owned(), title, body]);
        vec![("osascript", args, Vec::new())]
    } else if cfg!(windows) {
        // a toast, with the words read from the environment
        let script = "[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null; \
            $x = [Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02); \
            $t = $x.GetElementsByTagName('text'); \
            $t.Item(0).AppendChild($x.CreateTextNode($env:LATTICE_NOTE_TITLE)) | Out-Null; \
            $t.Item(1).AppendChild($x.CreateTextNode($env:LATTICE_NOTE_BODY)) | Out-Null; \
            [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('lattice').Show([Windows.UI.Notifications.ToastNotification]::new($x))";
        vec![("powershell", ["-NoProfile", "-NonInteractive", "-Command", script].map(str::to_owned).to_vec(), vec![("LATTICE_NOTE_TITLE", title), ("LATTICE_NOTE_BODY", body)])]
    } else {
        let escaped_body = escape_pango(&body);
        // a leading dash in the words is not an option: they come after `--`
        let send = ["--app-name=lattice", "--icon=lattice-rune", "--", &title, &escaped_body].map(str::to_owned).to_vec();
        // the same call over the session bus, where there is no notify-send. Its last argument is -1, which is an option unless it follows `--`
        let bus = ["call", "--session", "--dest", "org.freedesktop.Notifications", "--object-path", "/org/freedesktop/Notifications", "--method", "org.freedesktop.Notifications.Notify", "--", "lattice", "0", "lattice-rune"]
            .map(str::to_owned)
            .into_iter()
            .chain([gvariant(&title), gvariant(&escaped_body), "[]".to_owned(), "{}".to_owned(), "-1".to_owned()])
            .collect();
        vec![("notify-send", send, Vec::new()), ("gdbus", bus, Vec::new())]
    }
}

/// Escapes Pango/XML markup characters for FreeDesktop notification bodies.
#[cfg(not(target_arch = "wasm32"))]
fn escape_pango(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(c),
        }
    }
    out
}

/// A text as `gdbus` reads a string argument: quoted, with its quotes and backslashes escaped.
#[cfg(not(target_arch = "wasm32"))]
fn gvariant(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

#[cfg(not(target_arch = "wasm32"))]
struct NotifyJob {
    all: Vec<Run>,
    test: Option<String>,
    said: [String; 2],
}

#[cfg(not(target_arch = "wasm32"))]
fn dispatch(job: NotifyJob) {
    if let Some(p) = job.test {
        let _ = std::process::Command::new(p).args(job.said).status();
        return;
    }
    for (program, args, env) in job.all {
        let mut cmd = std::process::Command::new(program);
        cmd.args(args).envs(env).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        #[cfg(windows)]
        {
            // no console window flashed up for it
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        if cmd.status().is_ok_and(|s| s.success()) {
            return;
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn notify_tx() -> Option<&'static std::sync::mpsc::SyncSender<NotifyJob>> {
    static TX: std::sync::OnceLock<Option<std::sync::mpsc::SyncSender<NotifyJob>>> = std::sync::OnceLock::new();
    TX.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::sync_channel::<NotifyJob>(32);
        std::thread::Builder::new()
            .name("notify".to_owned())
            .spawn(move || {
                while let Ok(job) = rx.recv() {
                    dispatch(job);
                }
            })
            .ok()?;
        Some(tx)
    })
    .as_ref()
}

/// Requests browser notification permission on `wasm32` (intended for user gestures).
#[cfg(target_arch = "wasm32")]
pub fn request_permission() {
    if web_sys::Notification::permission() == web_sys::NotificationPermission::Default {
        let _ = web_sys::Notification::request_permission();
    }
}

#[cfg(target_arch = "wasm32")]
fn show_browser(title: &str, body: &str) {
    let opts = web_sys::NotificationOptions::new();
    opts.set_body(body);
    let _ = web_sys::Notification::new_with_options(title, &opts);
}

/// Raises a system notification on a single background worker: the first of
/// this system's notifiers that runs. One that cannot be raised is not
/// said, since the app's own line says the same thing. A debug build
/// runs the program `LATTICE_NOTIFIER` names in their place, with the
/// title and the body as its two arguments, for a check with no desktop.
/// On `wasm32` this raises a browser Notification when permission is granted
/// (or requests permission when it is still at the default state).
pub fn show(title: &str, body: &str) {
    #[cfg(target_arch = "wasm32")]
    {
        let (title, body) = (text(title, TITLE_MAX), text(body, BODY_MAX));
        match web_sys::Notification::permission() {
            web_sys::NotificationPermission::Granted => show_browser(&title, &body),
            web_sys::NotificationPermission::Default => {
                if let Ok(promise) = web_sys::Notification::request_permission() {
                    wasm_bindgen_futures::spawn_local(async move {
                        if let Ok(val) = wasm_bindgen_futures::JsFuture::from(promise).await
                            && val.as_string().as_deref() == Some("granted")
                        {
                            show_browser(&title, &body);
                        }
                    });
                }
            }
            _ => {}
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let job = NotifyJob {
            all: notifiers(title, body),
            test: if cfg!(debug_assertions) { std::env::var("LATTICE_NOTIFIER").ok().filter(|p| !p.is_empty()) } else { None },
            said: [text(title, TITLE_MAX), text(body, BODY_MAX)],
        };
        if let Some(tx) = notify_tx() {
            let _ = tx.try_send(job);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_new_share_is_a_notification() {
        let stamp = |op: &str, path: &str| format!(r#"{{"t":"~2026.11.19..10.00.00","op":"{op}","host":"~sampel-palnet","path":"{path}","rev":7}}"#);
        let page = share(&stamp("add", "/lattice/page/notes/plan/code")).unwrap();
        assert_eq!((page.title.as_str(), page.body.as_str()), ("~sampel-palnet shared notes/plan with you", "A page, in shared with me"));
        assert_eq!(page.key, "~sampel-palnet /lattice/page/notes/plan/code ~2026.11.19..10.00.00");
        let folder = share(&stamp("add", "/lattice/page/notes/dir-index")).unwrap();
        assert_eq!((folder.title.as_str(), folder.body.as_str()), ("~sampel-palnet shared notes/ with you", "A folder, in shared with me"));
        for op in ["mode", "touch", "del"] {
            assert_eq!(share(&stamp(op, "/lattice/page/notes/plan/code")), None, "{op} raises none");
        }
        assert_eq!((share(""), share("42"), share(r#"{"op":"add","host":"~zod"}"#)), (None, None, None));
    }

    #[test]
    fn a_memory_share_is_told_by_its_key_and_never_by_its_path() {
        let stamp = |path: &str| format!(r#"{{"t":"~2026.11.19..10.00.00","op":"add","host":"~bus","path":"{path}"}}"#);
        let one = share(&stamp("/x/know/vault/a/b/entry")).unwrap();
        assert_eq!((one.title.as_str(), one.body.as_str()), ("~bus shared a/b with you", "A memory (a/b), in shared with me"));
        let dir = share(&stamp("/x/know/vault/a/dir-index")).unwrap();
        assert_eq!((dir.title.as_str(), dir.body.as_str()), ("~bus shared a/ with you", "A memory folder (a), in shared with me"));
        assert!(!one.title.contains("vault") && !one.body.contains("vault") && !dir.body.contains("vault"));
        let page = share(&stamp("/x/page/know/vault/a/entry/code")).unwrap();
        assert_eq!(page.body, "A page, in shared with me");
    }

    #[test]
    fn a_telling_is_taken_once_and_the_words_are_cleaned() {
        let mut seen = Vec::new();
        assert!(once(&mut seen, "a"));
        assert!(!once(&mut seen, "a"));
        for i in 0..60 {
            once(&mut seen, &i.to_string());
        }
        assert_eq!(seen.len(), 50);
        assert_eq!(text("a\u{7}b\nc\u{1b}[31m", 4), "abc[");
        assert_eq!(text("plan\u{202e}txt.exe\u{2066}", 99), "plantxt.exe");
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn the_words_reach_a_notifier_as_words_alone() {
        let all = notifiers("--urgency=critical \"x\"", "$(reboot) `y`\n");
        for (_, args, env) in &all {
            let said: Vec<&String> = args.iter().chain(env.iter().map(|(_, v)| v)).collect();
            assert!(said.iter().any(|a| a.contains("--urgency=critical")), "the title is passed whole");
            assert!(said.iter().all(|a| !a.contains('\n')), "no control characters");
        }
        if cfg!(all(unix, not(target_os = "macos"))) {
            let (program, args, _) = &all[0];
            assert_eq!(*program, "notify-send");
            let dashes = args.iter().position(|a| a == "--").unwrap();
            assert_eq!(args.len(), dashes + 3, "the title and the body follow `--`, so neither is an option");
            assert_eq!(gvariant("a\"b\\c"), "\"a\\\"b\\\\c\"");
            let (program, args, _) = &all[1];
            assert_eq!(*program, "gdbus");
            let dashes = args.iter().position(|a| a == "--").unwrap();
            assert_eq!((args.len(), args.last().map(String::as_str)), (dashes + 9, Some("-1")), "the eight arguments of Notify follow `--`");
        }
    }

    #[test]
    fn share_sanitizes_body_and_linux_escapes_pango() {
        let stamp = r#"{"t":"~2026.11.19..10.00.00","op":"add","host":"~bus","path":"/x/know/vault/a/\u202ebad\nname/entry"}"#;
        let s = share(stamp).unwrap();
        assert!(!s.body.contains('\n') && !s.body.contains('\u{202e}'), "{:?}", s.body);
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            let all = notifiers("title", "<b>hi</b> & <a href='x'>go</a>");
            assert_eq!(all[0].1.last().map(String::as_str), Some("&lt;b&gt;hi&lt;/b&gt; &amp; &lt;a href='x'&gt;go&lt;/a&gt;"));
        }
    }

    #[test]
    fn share_move_parses_move_stamp_and_does_not_raise_add_notification() {
        let stamp = r#"{"t":"~2026.11.19..10.00.00","op":"move","host":"~bus","old":"/apps/l/page/a/code","path":"/apps/l/page/b/code"}"#;
        assert_eq!(share(stamp), None);
        assert_eq!(
            share_move(stamp),
            Some(("~bus".into(), "/apps/l/page/a/code".into(), "/apps/l/page/b/code".into()))
        );
        assert_eq!(share_move(r#"{"op":"add","host":"~bus","path":"/apps/l/page/a/code"}"#), None);
    }
}

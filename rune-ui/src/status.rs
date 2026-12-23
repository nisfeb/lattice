//! The status bar along the bottom of the window, as the web client has
//! it (`<lat-statusbar>` in `ui-src/lattice/13-frame.js`): what was last
//! said, and, for as long as each holds, that the ship is away and how
//! much waits to be sent. What it says is worked out here.

/// Something the bar shows for as long as it holds: a few words, and
/// the whole of it for a hover and a screen reader.
#[derive(Clone, Debug, PartialEq)]
pub struct Badge {
    pub short: String,
    pub long: String,
}

/// What the bar holds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bar {
    /// What was last said, when there is something to say.
    pub said: Option<String>,
    /// The ship does not answer.
    pub offline: Option<Badge>,
    /// Changes kept on this device to send.
    pub waiting: Option<Badge>,
}

/// The bar for the window as it stands. `offline` is when the tree
/// showing was kept, empty when that is not known. `ship` is the ship's
/// address: offline, a read that failed because the ship is away is not
/// said again, and such an error starts with it.
pub fn bar(note: &str, offline: Option<&str>, waiting: usize, ship: Option<&str>) -> Bar {
    let offline_badge = offline.map(|when| {
        let (short, said) = if when.is_empty() { ("Offline".to_owned(), "Offline. The ship does not answer.".to_owned()) } else { (format!("Offline, kept {when}"), format!("Offline. The ship does not answer, so this is what was kept {when}.")) };
        Badge { short, long: format!("{said} A save, a new page, a delete or a move made now waits on this device. Anything else needs the ship.") }
    });
    let waiting_badge = (waiting > 0).then(|| Badge { short: format!("{waiting} waiting"), long: format!("{waiting} change{} saved on this device, waiting to be sent.", if waiting == 1 { "" } else { "s" }) });
    let again = offline.is_some() && ship.is_some_and(|url| note.split_once(": ").is_some_and(|(_, e)| e.starts_with(url)));
    Bar { said: (!note.is_empty() && !again).then(|| note.to_owned()), offline: offline_badge, waiting: waiting_badge }
}

/// Translates raw HTTP/JSON status errors into plain language for the status bar,
/// leaving ordinary messages unchanged. The raw text remains available on hover.
pub fn humanize_note(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    // Parse a trailing JSON object payload when present (e.g. `page: 404: {"error":"no such page"}`).
    let json_err: Option<String> = trimmed.find('{').and_then(|pos| {
        let val: serde_json::Value = serde_json::from_str(&trimmed[pos..]).ok()?;
        val.get("error").and_then(serde_json::Value::as_str).map(str::to_owned)
    });
    let lower = trimmed.to_lowercase();
    let has_http = |code: &str| {
        lower.starts_with(&format!("{code}:"))
            || lower.contains(&format!(": {code}:"))
            || lower.contains(&format!("http {code}"))
    };
    if let Some(said) = no_answer(&lower) {
        return said.to_owned();
    }
    if has_http("409") && lower.contains("exists") {
        return "That name is already taken.".to_owned();
    }
    if has_http("401") {
        return "Session expired. Sign in again.".to_owned();
    }
    if has_http("403") {
        return "Permission denied by your node.".to_owned();
    }
    if json_err.as_deref().is_some_and(|m| m.eq_ignore_ascii_case("no such page"))
        || (lower.starts_with("page:") && has_http("404"))
    {
        return "Could not open that page (not found).".to_owned();
    }
    let body = after_code(trimmed);
    if has_http("404") && (json_err.is_some() || body.is_some()) {
        return "Not found on your node.".to_owned();
    }
    if (has_http("500") || has_http("502") || has_http("503")) && (json_err.is_some() || body.is_some()) {
        return "Your node returned an error. Try again in a moment.".to_owned();
    }
    if let Some(msg) = json_err
        && !msg.is_empty()
    {
        return format!("Error: {msg}");
    }
    // a refusal in the ship's own words is said without its number
    match body {
        Some((_, b)) if b.starts_with('<') => "Your node refused that.".to_owned(),
        Some(("", b)) => b.to_owned(),
        Some((lead, b)) => format!("{lead}: {b}"),
        None => raw.to_owned(),
    }
}

/// What to say when a call never got an answer, from the words of the
/// HTTP client. Only a client's error names an address or a socket.
fn no_answer(lower: &str) -> Option<&'static str> {
    let client = lower.starts_with("http://") || lower.starts_with("https://") || lower.contains(": http://") || lower.contains(": https://");
    if lower.contains("the ship could not be reached") || lower.contains("connection refused") || lower.contains("connection failed") || lower.contains("dns failed") {
        Some("Your node does not answer. Check that it is running and that you are online.")
    } else if client && (lower.contains("timed out") || lower.contains("timeout")) {
        Some("Your node took too long to answer. Try again in a moment.")
    } else if client && (lower.contains("network error") || lower.contains("os error")) {
        Some("Your node does not answer. Check that it is running and that you are online.")
    } else {
        None
    }
}

/// An error's words after its status, and what stands before the status:
/// `not done: 400: bad name` is `not done` and `bad name`.
fn after_code(raw: &str) -> Option<(&str, &str)> {
    let mut at = 0;
    for part in raw.split(": ").take(3) {
        // words follow a status: `pages: 412` is a count
        if part.len() == 3 && part.starts_with(['4', '5']) && part.bytes().all(|b| b.is_ascii_digit()) && raw[at + 3..].starts_with(": ") {
            return Some((raw[..at].trim_end_matches(": "), raw[at + 5..].trim()));
        }
        at += part.len() + 2;
    }
    None
}

/// A compact status-bar badge for a page's compile or parse error.
pub fn issue_badge(issue: Option<&str>) -> Option<Badge> {
    let raw = issue?.trim();
    if raw.is_empty() {
        return None;
    }
    let short = if raw.chars().count() > 36 {
        format!("{}...", raw.chars().take(33).collect::<String>().trim_end())
    } else {
        raw.to_owned()
    };
    Some(Badge { short, long: raw.to_owned() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_to_say_is_an_empty_bar() {
        assert_eq!(bar("", None, 0, Some("http://ship")), Bar::default());
    }

    #[test]
    fn what_was_last_said_is_shown() {
        assert_eq!(bar("saved", None, 0, None).said.as_deref(), Some("saved"));
    }

    #[test]
    fn offline_is_a_badge_that_says_how_old_the_tree_is() {
        let b = bar("", Some("2 hours ago"), 0, Some("http://ship")).offline.unwrap();
        assert_eq!(b.short, "Offline, kept 2 hours ago");
        assert!(b.long.starts_with("Offline. The ship does not answer, so this is what was kept 2 hours ago.") && b.long.contains("waits on this device"), "{}", b.long);
        let b = bar("", Some(""), 0, None).offline.unwrap();
        assert_eq!(b.short, "Offline");
        assert!(b.long.starts_with("Offline. The ship does not answer. "), "{}", b.long);
    }

    #[test]
    fn what_waits_is_counted() {
        let one = bar("", None, 1, None).waiting.unwrap();
        assert_eq!((one.short.as_str(), one.long.as_str()), ("1 waiting", "1 change saved on this device, waiting to be sent."));
        let many = bar("", Some(""), 3, None).waiting.unwrap();
        assert_eq!((many.short.as_str(), many.long.as_str()), ("3 waiting", "3 changes saved on this device, waiting to be sent."));
        assert_eq!(bar("", None, 0, None).waiting, None);
    }

    #[test]
    fn offline_a_failed_read_of_the_ship_is_not_said_again() {
        let err = "tree: http://ship:8080/apps/lattice/page-dump: connection refused";
        assert_eq!(bar(err, Some(""), 0, Some("http://ship:8080")).said, None);
        // online it is the news
        assert_eq!(bar(err, None, 0, Some("http://ship:8080")).said.as_deref(), Some(err));
        // and anything else said offline still shows
        assert_eq!(bar("done on this device, to send when the ship answers", Some(""), 1, Some("http://ship:8080")).said.as_deref(), Some("done on this device, to send when the ship answers"));
    }

    #[test]
    fn issue_badge_truncates_long_errors_and_skips_empty() {
        assert_eq!(issue_badge(None), None);
        assert_eq!(issue_badge(Some("   ")), None);
        let short = issue_badge(Some("OpenSCAD error")).unwrap();
        assert_eq!((short.short.as_str(), short.long.as_str()), ("OpenSCAD error", "OpenSCAD error"));
        let long = issue_badge(Some("LaTeX: pandoc failed with an unexpectedly long diagnostic message")).unwrap();
        assert!(long.short.ends_with("...") && long.short.chars().count() <= 36);
        assert!(long.long.contains("diagnostic message"));
    }

    #[test]
    fn humanize_note_translates_raw_json_and_http_errors() {
        assert_eq!(humanize_note(r#"page: 404: {"error":"no such page"}"#), "Could not open that page (not found).");
        assert_eq!(humanize_note(r#"save: 401: {"error":"unauthorized"}"#), "Session expired. Sign in again.");
        assert_eq!(humanize_note("uploaded 401 pages"), "uploaded 401 pages");
        assert_eq!(humanize_note("replaced 403 occurrences"), "replaced 403 occurrences");
        assert_eq!(humanize_note("saved"), "saved");
        // a socket's own words, with the address in them, are never what is read
        let away = "Your node does not answer. Check that it is running and that you are online.";
        assert_eq!(humanize_note("tree: http://127.0.0.1:1/apps/lattice/page-dump: Connection Failed: Connect error: Connection refused (os error 111)"), away);
        assert_eq!(humanize_note("inbox: the ship could not be reached"), away);
        assert_eq!(humanize_note("page: http://ship/x: Network Error: timed out reading response"), "Your node took too long to answer. Try again in a moment.");
        // a name that is taken, however the ship says so, and a number that is no status
        assert_eq!(humanize_note("not done: 409: page exists"), "That name is already taken.");
        assert_eq!(humanize_note("not done: 409: destination exists"), "That name is already taken.");
        assert_eq!(humanize_note("uploaded 409 pages"), "uploaded 409 pages");
        assert_eq!(humanize_note("pages: 412"), "pages: 412");
        assert_eq!(humanize_note("not done: 400: bad name"), "not done: bad name");
        assert_eq!(humanize_note("not done: 500: no"), "Your node returned an error. Try again in a moment.");
        assert_eq!(humanize_note("comments: 403: <html>no</html>"), "Permission denied by your node.");
        assert_eq!(humanize_note("not done: 422: <html>no</html>"), "Your node refused that.");
        assert_eq!(humanize_note("not done: 409:"), "not done: 409:");
    }
}

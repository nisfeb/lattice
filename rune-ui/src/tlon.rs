//! Tlon / Talon group, channel, and message links inside lattice pages.
//!
//! Recognizes Tlon canonical references (`/1/group/~host/name`,
//! `/1/chan/<kind>/~host/<name>[/msg/<post>[/<reply>]]`), Talon links
//! (`talon://group/...`, `talon://chat/...`), `tlon://`, and
//! `web+urbitgraph://` URLs.
//!
//! When rendered in Markdown, bare references become clickable pill links
//! labeled with the group/channel title from `%groups` (or the raw flag/slug
//! when not joined). Clicking opens Talon if registered, failing over to Tlon
//! if registered, and finally to web Groups on the connected ship.

use std::collections::HashMap;

use serde_json::Value;

/// Internal link scheme written by [`rewrite_markdown`] so `rune-kit::Markdown`
/// styles and routes Tlon/Talon references without confusing them with wiki
/// pages or relative paths.
pub const SCHEME: &str = "lattice-tlon:";

/// A parsed Tlon/Talon group, channel, post, or DM reference.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TlonRef {
    /// A Tlon group (`~host/slug`).
    Group { flag: String },
    /// A Tlon channel (`kind/~host/slug`), optionally pointing at a post or reply.
    Channel {
        nest: String,
        post: Option<String>,
        reply: Option<String>,
    },
    /// A direct-message or group-DM conversation (`~ship` or `0v...`).
    Direct {
        whom: String,
        post: Option<String>,
        reply: Option<String>,
    },
}

/// Which target actually handled a clicked Tlon/Talon link.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenedIn {
    Talon,
    Tlon,
    WebGroups,
}

/// Group and channel titles scried from `%groups` on the connected ship.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GroupsIndex {
    /// `~host/slug` -> display title.
    pub groups: HashMap<String, String>,
    /// `kind/~host/slug` -> `(owning_group_flag, channel_title)`.
    pub channels: HashMap<String, (String, String)>,
}

impl GroupsIndex {
    /// Parses the JSON object returned by `/~/scry/groups/v3/groups.json` or
    /// `/~/scry/groups/v2/groups.json`.
    pub fn from_json(v: &Value) -> GroupsIndex {
        let mut out = GroupsIndex::default();
        let Some(map) = v.as_object() else { return out };
        for (flag, group) in map {
            if !valid_flag(flag) {
                continue;
            }
            let title = group
                .get("meta")
                .and_then(|m| m.get("title"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .unwrap_or("")
                .to_owned();
            out.groups.insert(flag.clone(), title);
            if let Some(chans) = group.get("channels").and_then(Value::as_object) {
                for (nest, ch) in chans {
                    if !valid_nest(nest) {
                        continue;
                    }
                    let ctitle = ch
                        .get("meta")
                        .and_then(|m| m.get("title"))
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|t| !t.is_empty())
                        .unwrap_or("")
                        .to_owned();
                    out.channels.insert(nest.clone(), (flag.clone(), ctitle));
                }
            }
        }
        out
    }

    pub fn group_title(&self, flag: &str) -> Option<&str> {
        self.groups.get(flag).map(String::as_str).filter(|t| !t.is_empty())
    }

    pub fn channel_group(&self, nest: &str) -> Option<&str> {
        self.channels.get(nest).map(|(g, _)| g.as_str())
    }

    pub fn channel_label(&self, nest: &str) -> Option<String> {
        let (group_flag, ctitle) = self.channels.get(nest)?;
        let ch = if ctitle.is_empty() {
            format!("#{}", nest.rsplit('/').next().unwrap_or(nest))
        } else {
            format!("#{ctitle}")
        };
        match self.group_title(group_flag) {
            Some(gt) => Some(format!("{ch} \u{00b7} {gt}")),
            None => Some(ch),
        }
    }
}

/// Whether `s` is a valid Urbit `@p` ship name (`~zod`, `~sampel-palnet`, moons, comets).
pub fn valid_ship(s: &str) -> bool {
    let Some(body) = s.strip_prefix('~') else { return false };
    if body.is_empty() || body.len() > 64 || body.starts_with('-') || body.ends_with('-') || body.contains("---") {
        return false;
    }
    let mut chars = body.bytes().peekable();
    let mut seg = 0usize;
    while let Some(&b) = chars.peek() {
        if b == b'-' {
            if seg != 3 && seg != 6 {
                return false;
            }
            seg = 0;
            chars.next();
            if chars.peek() == Some(&b'-') {
                chars.next();
            }
        } else if b.is_ascii_lowercase() {
            seg += 1;
            chars.next();
        } else {
            return false;
        }
    }
    seg == 3 || seg == 6
}

/// Whether `s` is a valid Tlon group or channel slug (`[a-z0-9][a-z0-9-]*`).
pub fn valid_slug(s: &str) -> bool {
    let mut b = s.bytes();
    let Some(first) = b.next() else { return false };
    if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {
        return false;
    }
    b.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

/// Whether `s` is a valid Tlon group flag (`~host/slug`).
pub fn valid_flag(s: &str) -> bool {
    let Some((host, slug)) = s.split_once('/') else { return false };
    !slug.contains('/') && valid_ship(host) && valid_slug(slug)
}

/// Whether `s` is a valid Tlon channel nest (`(chat|heap|diary)/~host/slug`).
pub fn valid_nest(s: &str) -> bool {
    let Some((kind, rest)) = s.split_once('/') else { return false };
    matches!(kind, "chat" | "heap" | "diary") && valid_flag(rest)
}

/// Whether `s` is a valid Tlon group-DM club ID (`0v...`).
pub fn valid_club(s: &str) -> bool {
    let Some(rest) = s.strip_prefix("0v") else { return false };
    !rest.is_empty()
        && rest.split('.').all(|seg| !seg.is_empty() && seg.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'v').contains(&b)))
}

/// Whether `s` is a valid `@ud` post/reply ID (plain digits or dot-grouped digits).
pub fn valid_ud(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.split('.').all(|seg| !seg.is_empty() && seg.bytes().all(|b| b.is_ascii_digit()))
}

/// Formats digits as a dot-grouped Urbit `@ud` (`1234567` -> `1.234.567`).
pub fn ud_dotted(id: &str) -> String {
    let plain: String = id.chars().filter(|c| c.is_ascii_digit()).collect();
    if plain.len() <= 3 {
        return plain;
    }
    let mut rev = String::with_capacity(plain.len() + plain.len() / 3);
    for (i, ch) in plain.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            rev.push('.');
        }
        rev.push(ch);
    }
    rev.chars().rev().collect()
}

/// Strips dots from an `@ud` string (`1.234.567` -> `1234567`).
pub fn ud_plain(id: &str) -> String {
    id.chars().filter(|c| c.is_ascii_digit()).collect()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn pct_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_owned())
}

fn parse_ref_path(path: &str) -> Option<TlonRef> {
    let trimmed = path.trim_start_matches('/');
    let rest = trimmed.strip_prefix("1/").unwrap_or(trimmed);
    if let Some(flag) = rest.strip_prefix("group/") {
        let flag = pct_decode(flag.trim_end_matches('/'));
        return valid_flag(&flag).then_some(TlonRef::Group { flag });
    }
    if let Some(chan_rest) = rest.strip_prefix("chan/") {
        let decoded = pct_decode(chan_rest.trim_end_matches('/'));
        let parts: Vec<&str> = decoded.split('/').collect();
        if parts.len() < 3 {
            return None;
        }
        let nest = format!("{}/{}/{}", parts[0], parts[1], parts[2]);
        if !valid_nest(&nest) {
            return None;
        }
        match parts.as_slice() {
            [_, _, _] => return Some(TlonRef::Channel { nest, post: None, reply: None }),
            [_, _, _, "msg", post] if valid_ud(post) => {
                return Some(TlonRef::Channel { nest, post: Some(ud_dotted(post)), reply: None });
            }
            [_, _, _, "msg", post, reply] if valid_ud(post) && valid_ud(reply) => {
                return Some(TlonRef::Channel {
                    nest,
                    post: Some(ud_dotted(post)),
                    reply: Some(ud_dotted(reply)),
                });
            }
            _ => return None,
        }
    }
    None
}

fn parse_talon_url(rest: &str) -> Option<TlonRef> {
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    let path = path.trim_start_matches('/').trim_end_matches('/');
    if let Some(flag) = path.strip_prefix("group/") {
        let flag = pct_decode(flag);
        return valid_flag(&flag).then_some(TlonRef::Group { flag });
    }
    if let Some(whom_raw) = path.strip_prefix("chat/") {
        let whom = pct_decode(whom_raw);
        let mut id = None;
        let mut parent = None;
        for pair in query.split('&') {
            if let Some((k, v)) = pair.split_once('=') {
                let v = pct_decode(v);
                if v.is_empty() {
                    continue;
                }
                match k {
                    "id" => id = Some(v),
                    "parent" => parent = Some(v),
                    _ => {}
                }
            }
        }
        let (post, reply) = match (parent, id) {
            (Some(p), Some(r)) => {
                if !valid_ud(&p) || !valid_ud(&r) {
                    return None;
                }
                (Some(ud_dotted(&p)), Some(ud_dotted(&r)))
            }
            (None, Some(p)) => {
                if !valid_ud(&p) {
                    return None;
                }
                (Some(ud_dotted(&p)), None)
            }
            (None, None) => (None, None),
            (Some(_), None) => return None,
        };
        if valid_nest(&whom) {
            return Some(TlonRef::Channel { nest: whom, post, reply });
        }
        if valid_ship(&whom) || valid_club(&whom) {
            return Some(TlonRef::Direct { whom, post, reply });
        }
    }
    None
}

/// Parses any supported Tlon/Talon link or reference into a [`TlonRef`].
pub fn parse_url(url: &str) -> Option<TlonRef> {
    let t = url.trim();
    if let Some(inner) = t.strip_prefix(SCHEME) {
        return parse_url(inner);
    }
    if t.starts_with("/1/group/") || t.starts_with("/1/chan/") {
        return parse_ref_path(t);
    }
    if let Some(rest) = strip_prefix_ci(t, "talon://") {
        return parse_talon_url(rest);
    }
    if let Some(rest) = strip_prefix_ci(t, "tlon://") {
        return parse_ref_path(rest);
    }
    if let Some(rest) = strip_prefix_ci(t, "web+urbitgraph://") {
        return parse_ref_path(rest);
    }
    None
}

fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    if s.get(..prefix.len()).is_some_and(|p| p.eq_ignore_ascii_case(prefix)) {
        s.get(prefix.len()..)
    } else {
        None
    }
}

impl TlonRef {
    /// Canonical Tlon reference string (`/1/group/...` or `/1/chan/...`), or
    /// `talon://...` for DMs (which have no Tlon cite path).
    pub fn canonical(&self) -> String {
        match self {
            TlonRef::Group { flag } => format!("/1/group/{flag}"),
            TlonRef::Channel { nest, post: None, .. } => format!("/1/chan/{nest}"),
            TlonRef::Channel { nest, post: Some(p), reply: None } => format!("/1/chan/{nest}/msg/{}", ud_dotted(p)),
            TlonRef::Channel { nest, post: Some(p), reply: Some(r) } => {
                format!("/1/chan/{nest}/msg/{}/{}", ud_dotted(p), ud_dotted(r))
            }
            TlonRef::Direct { .. } => self.talon_url(),
        }
    }

    /// Internal Markdown link destination (`lattice-tlon:...`).
    pub fn internal_href(&self) -> String {
        format!("{SCHEME}{}", self.canonical())
    }

    /// Deep-link URI for Talon (`talon://...`), matching `TalonLink.kt`.
    pub fn talon_url(&self) -> String {
        match self {
            TlonRef::Group { flag } => format!("talon://group/{flag}"),
            TlonRef::Channel { nest, post, reply } => Self::talon_chat_url(nest, post.as_deref(), reply.as_deref()),
            TlonRef::Direct { whom, post, reply } => Self::talon_chat_url(whom, post.as_deref(), reply.as_deref()),
        }
    }

    fn talon_chat_url(whom: &str, post: Option<&str>, reply: Option<&str>) -> String {
        let encoded = crate::api::enc(whom);
        match (post, reply) {
            (Some(p), Some(r)) => format!("talon://chat/{encoded}?id={}&parent={}", ud_plain(r), ud_plain(p)),
            (Some(p), None) => format!("talon://chat/{encoded}?id={}", ud_plain(p)),
            _ => format!("talon://chat/{encoded}"),
        }
    }

    /// Deep-link URI for Tlon (`tlon://...`), or `None` for DMs that have no Tlon deep link.
    pub fn tlon_url(&self) -> Option<String> {
        match self {
            TlonRef::Group { flag } => Some(format!("tlon://group/{flag}")),
            TlonRef::Channel { .. } => Some(format!("tlon://{}", self.canonical())),
            TlonRef::Direct { .. } => None,
        }
    }

    /// Fallback browser URL into web Groups on `ship_url`.
    pub fn web_groups_url(&self, ship_url: &str, index: &GroupsIndex) -> String {
        let base = ship_url.trim_end_matches('/');
        match self {
            TlonRef::Group { flag } => {
                if index.groups.contains_key(flag) {
                    format!("{base}/apps/groups/groups/{flag}")
                } else {
                    format!("{base}/apps/groups/find/{flag}")
                }
            }
            TlonRef::Channel { nest, post, reply } => {
                if let Some(group_flag) = index.channel_group(nest) {
                    let mut url = format!("{base}/apps/groups/groups/{group_flag}/channels/{nest}");
                    if let Some(p) = post {
                        let kind = nest.split('/').next().unwrap_or("chat");
                        let seg = match kind {
                            "heap" => "curio",
                            "diary" => "note",
                            _ => "msg",
                        };
                        url.push('/');
                        url.push_str(seg);
                        url.push('/');
                        url.push_str(&ud_dotted(p));
                        if kind == "chat"
                            && let Some(r) = reply
                        {
                            url.push('/');
                            url.push_str(&ud_dotted(r));
                        }
                    }
                    url
                } else {
                    // Not a member yet: open the host's directory in web Groups Find.
                    let host = nest.split('/').nth(1).unwrap_or("");
                    if valid_ship(host) {
                        format!("{base}/apps/groups/find/{host}")
                    } else {
                        format!("{base}/apps/groups")
                    }
                }
            }
            TlonRef::Direct { whom, post, .. } => match post {
                Some(p) => format!("{base}/apps/groups/dm/{whom}/msg/{}", ud_dotted(p)),
                None => format!("{base}/apps/groups/dm/{whom}"),
            },
        }
    }

    /// Display label rendered for a bare reference on a page, matching Talon's reference cards.
    pub fn label(&self, index: &GroupsIndex) -> String {
        match self {
            TlonRef::Group { flag } => match index.group_title(flag) {
                Some(title) => format!("Group \u{00b7} {title}"),
                None => format!("Group \u{00b7} {flag}"),
            },
            TlonRef::Channel { nest, post, reply } => {
                let place = index.channel_label(nest).unwrap_or_else(|| {
                    let mut it = nest.split('/');
                    let _kind = it.next();
                    let host = it.next().unwrap_or("");
                    let slug = it.next().unwrap_or(nest);
                    format!("#{slug} ({host})")
                });
                if reply.is_some() {
                    format!("Reply in {place}")
                } else if post.is_some() {
                    format!("Post in {place}")
                } else {
                    place
                }
            }
            TlonRef::Direct { whom, post, .. } => {
                if post.is_some() {
                    format!("Message with {whom}")
                } else {
                    format!("DM with {whom}")
                }
            }
        }
    }

    /// Hover tooltip describing the link target and failover chain.
    pub fn tooltip(&self, index: &GroupsIndex) -> String {
        let extra = match self {
            TlonRef::Channel { nest, .. } => index
                .channel_group(nest)
                .and_then(|g| index.group_title(g).map(|t| format!(" ({t})")))
                .unwrap_or_default(),
            _ => String::new(),
        };
        format!("{}{extra} \u{00b7} Opens in Talon, Tlon, or web Groups", self.canonical())
    }
}

/// Escapes Markdown link-label metacharacters in a resolved group or channel title.
fn escape_label(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        if matches!(ch, '[' | ']' | '\\' | '`' | '*' | '_') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

/// Rewrites Tlon/Talon references in Markdown into clickable `lattice-tlon:` links
/// for display in the reader. Leaves fenced code blocks and inline code untouched.
///
/// - Explicit Markdown links `[text](/1/group/~host/name)` keep their custom `text`
///   and rewrite the destination to `lattice-tlon:...`.
/// - Bare references (`/1/group/...`, `/1/chan/...`, `talon://...`, `tlon://...`,
///   `web+urbitgraph://...`) become styled pill links labeled from `index`.
pub fn rewrite_markdown(src: &str, index: &GroupsIndex) -> String {
    if !might_contain_tlon(src) {
        return src.to_owned();
    }
    let mut out = String::with_capacity(src.len() + 64);
    let mut fence: Option<(char, usize)> = None;
    for line in src.split_inclusive('\n') {
        let trimmed = line.trim_start();
        if let Some((fc, flen)) = fence {
            let run = trimmed.chars().take_while(|&c| c == fc).count();
            if run >= flen && trimmed[run * fc.len_utf8()..].trim().is_empty() {
                fence = None;
            }
            out.push_str(line);
            continue;
        }
        if let Some(fc) = trimmed.chars().next().filter(|&c| c == '`' || c == '~') {
            let run = trimmed.chars().take_while(|&c| c == fc).count();
            if run >= 3 && (fc != '`' || !trimmed[run..].contains('`')) {
                fence = Some((fc, run));
                out.push_str(line);
                continue;
            }
        }
        if !might_contain_tlon(line) {
            out.push_str(line);
            continue;
        }
        // Preserve CommonMark inline code spans (supporting multi-backtick delimiters).
        rewrite_line_preserving_code(line, index, &mut out);
    }
    out
}

fn rewrite_line_preserving_code(mut s: &str, index: &GroupsIndex, out: &mut String) {
    while let Some(bt) = s.find('`') {
        rewrite_prose(&s[..bt], index, out);
        s = &s[bt..];
        let run = s.bytes().take_while(|&b| b == b'`').count();
        let after_open = &s[run..];
        if let Some(close_rel) = find_closing_backticks(after_open, run) {
            let span_end = run + close_rel + run;
            out.push_str(&s[..span_end]);
            s = &s[span_end..];
        } else {
            // Unmatched backtick run: emit verbatim and keep scanning the rest of the line as prose.
            out.push_str(&s[..run]);
            s = after_open;
        }
    }
    rewrite_prose(s, index, out);
}

fn find_closing_backticks(s: &str, want: usize) -> Option<usize> {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'`' {
            let start = i;
            while i < b.len() && b[i] == b'`' {
                i += 1;
            }
            if i - start == want {
                return Some(start);
            }
        } else {
            i += 1;
        }
    }
    None
}

fn might_contain_tlon(s: &str) -> bool {
    s.contains("/1/group/")
        || s.contains("/1/chan/")
        || s.contains("://")
}

fn boundary_before(s: &str, idx: usize) -> bool {
    if idx == 0 {
        return true;
    }
    let prev = s[..idx].chars().next_back().unwrap_or(' ');
    prev.is_whitespace() || matches!(prev, '(' | '[' | '<' | '"' | '\'' | '\u{201c}' | '\u{2018}')
}

fn trim_trailing_punct(token: &str) -> &str {
    token.trim_end_matches(|c: char| matches!(c, '.' | ',' | ';' | ':' | '!' | '?' | ')' | ']' | '>' | '"' | '\''))
}

fn find_next_candidate(s: &str) -> Option<usize> {
    let mut best: Option<usize> = None;
    let mut consider = |pat: &str| {
        if let Some(i) = s.find(pat) {
            best = Some(best.map_or(i, |b| b.min(i)));
        }
    };
    consider("[");
    consider("/1/group/");
    consider("/1/chan/");
    for (colon, _) in s.match_indices("://") {
        for scheme in ["talon", "tlon", "web+urbitgraph"] {
            if let Some(start) = colon.checked_sub(scheme.len())
                && s.get(start..colon).is_some_and(|p| p.eq_ignore_ascii_case(scheme))
            {
                best = Some(best.map_or(start, |b| b.min(start)));
            }
        }
        if best.is_some_and(|b| colon > b + "web+urbitgraph".len()) {
            break;
        }
    }
    best
}

fn rewrite_prose(mut s: &str, index: &GroupsIndex, out: &mut String) {
    while let Some(pos) = find_next_candidate(s) {
        out.push_str(&s[..pos]);
        s = &s[pos..];

        // 1. Explicit Markdown link `[label](dest)` or image `![alt](src)`.
        if s.starts_with('[') {
            let is_image = out.ends_with('!');
            if let Some(close_bracket) = s[1..].find(']') {
                let label_end = 1 + close_bracket;
                let after = &s[label_end + 1..];
                if let Some(inner) = after.strip_prefix('(')
                    && let Some(close_paren) = inner.find(')')
                {
                    let label = &s[1..label_end];
                    let dest = &inner[..close_paren];
                    let consumed = label_end + 1 + 1 + close_paren + 1;
                    if !label.contains('\n') && !dest.contains('\n') {
                        if !is_image && let Some(r) = parse_url(dest) {
                            out.push('[');
                            out.push_str(label);
                            out.push_str("](");
                            out.push_str(&r.internal_href());
                            out.push(')');
                            s = &s[consumed..];
                            continue;
                        }
                        // Leave images and non-Tlon explicit Markdown links intact (don't rewrite URLs inside them).
                        out.push_str(&s[..consumed]);
                        s = &s[consumed..];
                        continue;
                    }
                }
            }
            out.push('[');
            s = &s[1..];
            continue;
        }

        // 2. Bare Tlon/Talon reference token (and `<...>` autolinks).
        let tok_end = s.find(|c: char| c.is_whitespace() || matches!(c, '<' | '>')).unwrap_or(s.len());
        let raw_tok = &s[..tok_end];
        let trimmed = trim_trailing_punct(raw_tok);
        let at_boundary = out.is_empty() || boundary_before(out, out.len());
        if at_boundary && let Some(r) = parse_url(trimmed) {
            let autolink = out.ends_with('<') && s[trimmed.len()..].starts_with('>');
            if autolink {
                out.pop();
            }
            let label = escape_label(&r.label(index));
            // Thin non-breaking spaces inside the pill give breathing room around the rounded background.
            out.push_str("[\u{202f}");
            out.push_str(&label);
            out.push_str("\u{202f}](");
            out.push_str(&r.internal_href());
            out.push(')');
            s = &s[trimmed.len() + usize::from(autolink)..];
            continue;
        }

        // Not a valid reference: advance past the first char so we never loop.
        let ch_len = s.chars().next().map_or(1, char::len_utf8);
        out.push_str(&s[..ch_len]);
        s = &s[ch_len..];
    }
    out.push_str(s);
}

/// Pure failover decision logic, parameterized for deterministic unit testing.
///
/// Tries:
/// 1. Talon (`talon://...`) if `has_scheme("talon")` and `launch` succeeds.
/// 2. Tlon (`tlon://...`) if applicable, `has_scheme("tlon")`, and `launch` succeeds.
/// 3. Web Groups (`{ship_url}/apps/groups/...`) via `launch`.
pub fn open_with<H, L>(
    r: &TlonRef,
    ship_url: Option<&str>,
    index: &GroupsIndex,
    mut has_scheme: H,
    mut launch: L,
) -> Result<OpenedIn, String>
where
    H: FnMut(&str) -> bool,
    L: FnMut(&str) -> Result<(), String>,
{
    if has_scheme("talon") {
        let uri = r.talon_url();
        if launch(&uri).is_ok() {
            return Ok(OpenedIn::Talon);
        }
    }
    if let Some(uri) = r.tlon_url()
        && has_scheme("tlon")
        && launch(&uri).is_ok()
    {
        return Ok(OpenedIn::Tlon);
    }
    let Some(base) = ship_url.filter(|u| !u.trim().is_empty()) else {
        return Err("Sign in to a ship to open this link in web Groups".to_owned());
    };
    let web = r.web_groups_url(base, index);
    launch(&web).map(|()| OpenedIn::WebGroups)
}

/// Checks whether the host OS has a registered handler for `scheme://`.
#[cfg(target_os = "linux")]
fn scheme_registered(scheme: &str) -> bool {
    let mime = format!("x-scheme-handler/{scheme}");
    std::process::Command::new("xdg-mime")
        .args(["query", "default", &mime])
        .output()
        .is_ok_and(|o| o.status.success() && !String::from_utf8_lossy(&o.stdout).trim().is_empty())
}

#[cfg(target_os = "windows")]
fn scheme_registered(scheme: &str) -> bool {
    for root in ["HKCU\\Software\\Classes", "HKCR"] {
        let key = format!("{root}\\{scheme}");
        if std::process::Command::new("reg")
            .args(["query", &key, "/v", "URL Protocol"])
            .output()
            .is_ok_and(|o| o.status.success())
        {
            return true;
        }
    }
    false
}

#[cfg(target_os = "macos")]
fn scheme_registered(_scheme: &str) -> bool {
    // On macOS, `open <uri>` returns non-zero immediately when no app handles the scheme,
    // so `open()` probes directly via `open` and fails over on non-zero exit.
    true
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
fn scheme_registered(_scheme: &str) -> bool {
    false
}

/// Opens a Tlon/Talon reference on desktop off the UI thread (Talon -> Tlon -> web Groups).
#[cfg(not(target_arch = "wasm32"))]
pub fn open_desktop(r: &TlonRef, ship_url: Option<&str>, index: &GroupsIndex) -> Result<OpenedIn, String> {
    open_with(r, ship_url, index, scheme_registered, desktop_launch)
}

#[cfg(target_os = "linux")]
fn desktop_launch(url: &str) -> Result<(), String> {
    let ok = std::process::Command::new("xdg-open")
        .arg(url)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map_err(|e| format!("could not launch xdg-open: {e}"))?
        .success();
    if ok { Ok(()) } else { Err(format!("xdg-open failed for {url}")) }
}

#[cfg(target_os = "macos")]
fn desktop_launch(url: &str) -> Result<(), String> {
    if url.starts_with("http://") || url.starts_with("https://") {
        std::process::Command::new("open")
            .arg(url)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("could not launch open: {e}"))
    } else {
        let ok = std::process::Command::new("open")
            .arg(url)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        if ok { Ok(()) } else { Err(format!("no handler for {url}")) }
    }
}

#[cfg(target_os = "windows")]
fn desktop_launch(url: &str) -> Result<(), String> {
    std::process::Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", url])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("could not launch URL handler: {e}"))
}

#[cfg(all(not(target_arch = "wasm32"), not(any(target_os = "linux", target_os = "macos", target_os = "windows"))))]
fn desktop_launch(url: &str) -> Result<(), String> {
    Err(format!("unsupported platform for opening {url}"))
}

/// Opens a Tlon/Talon reference in the browser (wasm32 fallback to web Groups).
#[cfg(target_arch = "wasm32")]
pub fn open(r: &TlonRef, ship_url: Option<&str>, index: &GroupsIndex, tx: &mut rune::Tx) -> Result<OpenedIn, String> {
    open_with(r, ship_url, index, scheme_registered, |url| tx.open_url(url).map_err(|e| format!("{e:?}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample_index() -> GroupsIndex {
        GroupsIndex::from_json(&json!({
            "~hodler-lorfeb/v769287": {
                "meta": { "title": "Groundwire standup" },
                "channels": {
                    "chat/~hodler-lorfeb/general": { "meta": { "title": "General" } },
                    "diary/~hodler-lorfeb/notes": { "meta": { "title": "Notes" } },
                    "heap/~hodler-lorfeb/links": { "meta": { "title": "Links" } }
                }
            },
            "~bus/garden": {
                "meta": { "title": "The Garden" },
                "channels": {}
            }
        }))
    }

    #[test]
    fn parses_group_channel_post_reply_and_scheme_urls() {
        assert_eq!(
            parse_url("/1/group/~hodler-lorfeb/v769287"),
            Some(TlonRef::Group { flag: "~hodler-lorfeb/v769287".into() })
        );
        assert_eq!(
            parse_url("talon://group/~hodler-lorfeb/v769287"),
            Some(TlonRef::Group { flag: "~hodler-lorfeb/v769287".into() })
        );
        assert_eq!(
            parse_url("tlon://group/~hodler-lorfeb/v769287"),
            Some(TlonRef::Group { flag: "~hodler-lorfeb/v769287".into() })
        );
        assert_eq!(
            parse_url("web+urbitgraph:///1/group/~bus/garden"),
            Some(TlonRef::Group { flag: "~bus/garden".into() })
        );
        assert_eq!(
            parse_url("/1/chan/chat/~hodler-lorfeb/general/msg/170.141.184"),
            Some(TlonRef::Channel {
                nest: "chat/~hodler-lorfeb/general".into(),
                post: Some("170.141.184".into()),
                reply: None,
            })
        );
        assert_eq!(
            parse_url("/1/chan/chat/~hodler-lorfeb/general/msg/170141184/170141199"),
            Some(TlonRef::Channel {
                nest: "chat/~hodler-lorfeb/general".into(),
                post: Some("170.141.184".into()),
                reply: Some("170.141.199".into()),
            })
        );
        // TalonLink.forMessage encodes parent as top-level post and id as reply.
        assert_eq!(
            parse_url("talon://chat/chat%2F~hodler-lorfeb%2Fgeneral?id=170141199&parent=170141184"),
            Some(TlonRef::Channel {
                nest: "chat/~hodler-lorfeb/general".into(),
                post: Some("170.141.184".into()),
                reply: Some("170.141.199".into()),
            })
        );
        assert_eq!(
            parse_url("talon://chat/~sampel-palnet?id=999"),
            Some(TlonRef::Direct {
                whom: "~sampel-palnet".into(),
                post: Some("999".into()),
                reply: None,
            })
        );
        // Comets with `--` are valid ship names.
        assert_eq!(
            parse_url("/1/group/~dozzod-sampel--palnet-zod/my-group"),
            Some(TlonRef::Group { flag: "~dozzod-sampel--palnet-zod/my-group".into() })
        );
        // Reject garbage.
        assert_eq!(parse_url("/1/group/notaship/foo"), None);
        assert_eq!(parse_url("/1/chan/bogus/~zod/foo"), None);
        assert_eq!(parse_url("https://example.com/1/group/~zod/foo"), None);
    }

    #[test]
    fn resolves_titles_and_builds_target_urls() {
        let idx = sample_index();
        let g = parse_url("/1/group/~hodler-lorfeb/v769287").unwrap();
        assert_eq!(g.label(&idx), "Group \u{00b7} Groundwire standup");
        assert_eq!(g.talon_url(), "talon://group/~hodler-lorfeb/v769287");
        assert_eq!(g.tlon_url().as_deref(), Some("tlon://group/~hodler-lorfeb/v769287"));
        assert_eq!(
            g.web_groups_url("https://urbit.example.com/", &idx),
            "https://urbit.example.com/apps/groups/groups/~hodler-lorfeb/v769287"
        );

        let unjoined = parse_url("/1/group/~zod/unknown").unwrap();
        assert_eq!(unjoined.label(&idx), "Group \u{00b7} ~zod/unknown");
        assert_eq!(
            unjoined.web_groups_url("https://urbit.example.com", &idx),
            "https://urbit.example.com/apps/groups/find/~zod/unknown"
        );

        let post = parse_url("/1/chan/chat/~hodler-lorfeb/general/msg/170.141.184").unwrap();
        assert_eq!(post.label(&idx), "Post in #General \u{00b7} Groundwire standup");
        assert_eq!(
            post.talon_url(),
            "talon://chat/chat%2F~hodler-lorfeb%2Fgeneral?id=170141184"
        );
        assert_eq!(
            post.tlon_url().as_deref(),
            Some("tlon:///1/chan/chat/~hodler-lorfeb/general/msg/170.141.184")
        );
        assert_eq!(
            post.web_groups_url("https://urbit.example.com", &idx),
            "https://urbit.example.com/apps/groups/groups/~hodler-lorfeb/v769287/channels/chat/~hodler-lorfeb/general/msg/170.141.184"
        );

        let diary = parse_url("/1/chan/diary/~hodler-lorfeb/notes/msg/123456").unwrap();
        assert_eq!(
            diary.web_groups_url("https://urbit.example.com", &idx),
            "https://urbit.example.com/apps/groups/groups/~hodler-lorfeb/v769287/channels/diary/~hodler-lorfeb/notes/note/123.456"
        );
    }

    #[test]
    fn rewrites_markdown_preserving_code_and_custom_labels() {
        let idx = sample_index();
        let src = concat!(
            "Join /1/group/~hodler-lorfeb/v769287, or see [the thread](/1/chan/chat/~hodler-lorfeb/general/msg/1000).\n",
            "Code `/1/group/~bus/garden` stays code.\n",
            "```\n/1/group/~bus/garden\n```\n",
            "Also talon://group/~bus/garden works.\n"
        );
        let out = rewrite_markdown(src, &idx);
        assert!(out.contains("[\u{202f}Group \u{00b7} Groundwire standup\u{202f}](lattice-tlon:/1/group/~hodler-lorfeb/v769287),"));
        assert!(out.contains("[the thread](lattice-tlon:/1/chan/chat/~hodler-lorfeb/general/msg/1.000)."));
        assert!(out.contains("Code `/1/group/~bus/garden` stays code."));
        assert!(out.contains("```\n/1/group/~bus/garden\n```"));
        assert!(out.contains("[\u{202f}Group \u{00b7} The Garden\u{202f}](lattice-tlon:/1/group/~bus/garden) works."));
    }

    #[test]
    fn rewrites_markdown_handles_multibyte_mixed_case_images_autolinks_and_fences() {
        let idx = sample_index();
        // Multibyte UTF-8 right before `://` must never panic on slicing, and mixed-case schemes
        // after an earlier `https://` URL must still be detected.
        assert_eq!(rewrite_markdown("日本語 https://example.com", &idx), "日本語 https://example.com");
        let mixed = rewrite_markdown("日本語 https://x.com and Talon://group/~bus/garden 🚀", &idx);
        assert!(
            mixed.contains("日本語 https://x.com and [\u{202f}Group \u{00b7} The Garden\u{202f}](lattice-tlon:/1/group/~bus/garden) 🚀"),
            "mixed case after https and multibyte: {mixed}"
        );

        // Markdown image destinations must not be rewritten.
        let img = "![alt](/1/group/~bus/garden) and ![logo](talon://group/~bus/garden)";
        assert_eq!(rewrite_markdown(img, &idx), img);

        // Autolinks `<...>` strip enclosing angle brackets instead of producing `<[pill](...)>`.
        let auto = rewrite_markdown("Visit <talon://group/~bus/garden> now.", &idx);
        assert_eq!(
            auto,
            "Visit [\u{202f}Group \u{00b7} The Garden\u{202f}](lattice-tlon:/1/group/~bus/garden) now."
        );

        // Mismatched fences (`~~~~` containing ```) stay fenced until the matching closing fence.
        let fenced = concat!(
            "~~~~\n",
            "```\n",
            "/1/group/~bus/garden\n",
            "~~~~\n",
            "After /1/group/~bus/garden\n"
        );
        let fenced_out = rewrite_markdown(fenced, &idx);
        assert!(fenced_out.contains("~~~~\n```\n/1/group/~bus/garden\n~~~~\n"), "fenced block stayed intact: {fenced_out}");
        assert!(
            fenced_out.contains("After [\u{202f}Group \u{00b7} The Garden\u{202f}](lattice-tlon:/1/group/~bus/garden)"),
            "prose after fence rewritten: {fenced_out}"
        );

        // Non-ASCII link destinations crossing byte 7/8/17 must not panic in strip_prefix_ci.
        assert_eq!(parse_url("日本語日本語"), None);
        assert_eq!(parse_url("日本語日本語日本語"), None);
        let cjk_link = "[doc](日本語日本語) and https://example.com";
        assert_eq!(rewrite_markdown(cjk_link, &idx), cjk_link);

        // Double-backtick inline code containing a single backtick stays untouched, while an
        // unmatched backtick does not suppress later links on the same line.
        let double_bt = "Use ``a ` /1/group/~bus/garden`` and ` then /1/group/~bus/garden";
        let double_bt_out = rewrite_markdown(double_bt, &idx);
        assert!(double_bt_out.starts_with("Use ``a ` /1/group/~bus/garden`` and ` then "));
        assert!(double_bt_out.contains("[\u{202f}Group \u{00b7} The Garden\u{202f}](lattice-tlon:/1/group/~bus/garden)"));
    }

    #[test]
    fn failover_tries_talon_then_tlon_then_web_groups() {
        let idx = sample_index();
        let g = parse_url("/1/group/~hodler-lorfeb/v769287").unwrap();
        let ship = Some("https://urbit.example.com");

        // 1. Talon present -> opens Talon directly.
        let mut tried = Vec::new();
        let res = open_with(&g, ship, &idx, |s| s == "talon" || s == "tlon", |u| {
            tried.push(u.to_owned());
            Ok(())
        });
        assert_eq!(res, Ok(OpenedIn::Talon));
        assert_eq!(tried, vec!["talon://group/~hodler-lorfeb/v769287"]);

        // 2. Talon absent, Tlon present -> fails over to Tlon.
        let mut tried = Vec::new();
        let res = open_with(&g, ship, &idx, |s| s == "tlon", |u| {
            tried.push(u.to_owned());
            Ok(())
        });
        assert_eq!(res, Ok(OpenedIn::Tlon));
        assert_eq!(tried, vec!["tlon://group/~hodler-lorfeb/v769287"]);

        // 3. Talon registered but launch fails -> fails over to Tlon.
        let mut tried = Vec::new();
        let res = open_with(&g, ship, &idx, |_| true, |u| {
            tried.push(u.to_owned());
            if u.starts_with("talon://") { Err("boom".into()) } else { Ok(()) }
        });
        assert_eq!(res, Ok(OpenedIn::Tlon));
        assert_eq!(tried, vec!["talon://group/~hodler-lorfeb/v769287", "tlon://group/~hodler-lorfeb/v769287"]);

        // 4. Neither Talon nor Tlon present -> fails over to web Groups on the connected ship.
        let mut tried = Vec::new();
        let res = open_with(&g, ship, &idx, |_| false, |u| {
            tried.push(u.to_owned());
            Ok(())
        });
        assert_eq!(res, Ok(OpenedIn::WebGroups));
        assert_eq!(tried, vec!["https://urbit.example.com/apps/groups/groups/~hodler-lorfeb/v769287"]);

        // 5. Neither app present and no connected ship -> clear error.
        let res = open_with(&g, None, &idx, |_| false, |_| Ok(()));
        assert!(res.is_err());
    }
}

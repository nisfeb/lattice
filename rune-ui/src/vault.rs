//! The vault archive: every page and memory as one tar of plain files, the
//! same archive the web client writes (`code/nex/lattice/ui-app/vault.js`).

use serde_json::Value;

const README: &str = include_str!("vault_readme.txt");

/// One file of the archive.
pub struct File {
    pub name: String,
    pub body: Vec<u8>,
    pub mtime: u64,
}

/// A path as a ustar prefix and name, or none when it fits neither.
fn split_name(p: &str) -> Option<(&str, &str)> {
    if p.len() <= 100 {
        return Some(("", p));
    }
    (p.len().saturating_sub(101)..p.len()).find(|&i| p.as_bytes()[i] == b'/' && p.len() - i - 1 <= 100 && i <= 155).map(|i| (&p[..i], &p[i + 1..]))
}

fn header(name: &str, size: usize, mtime: u64, kind: u8) -> [u8; 512] {
    let mut h = [0u8; 512];
    let mut put = |s: &[u8], at: usize, len: usize| h[at..at + s.len().min(len)].copy_from_slice(&s[..s.len().min(len)]);
    let (prefix, short) = split_name(name).unwrap_or(("", name));
    put(short.as_bytes(), 0, 100);
    put(b"0000644\0", 100, 8);
    put(b"0000000\0", 108, 8);
    put(b"0000000\0", 116, 8);
    put(format!("{size:011o}\0").as_bytes(), 124, 12);
    put(format!("{mtime:011o}\0").as_bytes(), 136, 12);
    put(b"        ", 148, 8);
    put(&[kind], 156, 1);
    put(b"ustar\0", 257, 6);
    put(b"00", 263, 2);
    put(prefix.as_bytes(), 345, 155);
    let sum: u32 = h.iter().map(|&b| u32::from(b)).sum();
    h[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
    h
}

fn pad(out: &mut Vec<u8>) {
    out.resize(out.len().div_ceil(512) * 512, 0);
}

/// The files as one tar. A name too long for a header goes in a GNU
/// long-name record before it.
pub fn tar(files: &[File]) -> Vec<u8> {
    let mut out = Vec::new();
    for f in files {
        if split_name(&f.name).is_none() {
            let nb = format!("{}\0", f.name);
            out.extend_from_slice(&header("././@LongLink", nb.len(), f.mtime, b'L'));
            out.extend_from_slice(nb.as_bytes());
            pad(&mut out);
        }
        out.extend_from_slice(&header(&f.name, f.body.len(), f.mtime, b'0'));
        out.extend_from_slice(&f.body);
        pad(&mut out);
    }
    out.resize(out.len() + 1024, 0);
    out
}

/// The files of a tar, each with its text. A header whose checksum is off,
/// an entry cut short, or an archive missing its end marker is refused.
pub fn untar(u: &[u8]) -> Result<Vec<(String, String)>, String> {
    let (files, end) = untar_end(u)?;
    if !end {
        return Err("truncated archive (no end-of-archive marker)".into());
    }
    Ok(files)
}

/// `untar`, with whether the archive's end marker was there: one without
/// was cut short on a file's edge.
pub fn untar_end(u: &[u8]) -> Result<(Vec<(String, String)>, bool), String> {
    let text = |b: &[u8]| String::from_utf8_lossy(&b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())]).into_owned();
    let octal = |b: &[u8]| u64::from_str_radix(&text(b).chars().filter(|c| ('0'..='7').contains(c)).collect::<String>(), 8).ok();
    let (mut out, mut off, mut long, mut end) = (Vec::new(), 0usize, None::<String>, false);
    while let Some(head_end) = off.checked_add(512).filter(|&e| e <= u.len()) {
        let h = &u[off..head_end];
        if h.iter().all(|&b| b == 0) {
            // POSIX tar requires two consecutive 512-byte zero blocks as EOF.
            if u.get(head_end..head_end + 512).is_some_and(|h2| h2.iter().all(|&b| b == 0)) {
                end = true;
            }
            break;
        }
        let sum: u64 = h.iter().enumerate().map(|(i, &b)| if (148..156).contains(&i) { 32 } else { u64::from(b) }).sum();
        if octal(&h[148..156]) != Some(sum) {
            return Err(format!("checksum mismatch at byte {off}"));
        }
        let (kind, name, prefix) = (h[156], text(&h[..100]), text(&h[345..500]));
        let raw_size = octal(&h[124..136]).unwrap_or(0);
        off = head_end;
        let size = usize::try_from(raw_size).map_err(|_| format!("truncated entry \"{name}\" at byte {off}"))?;
        let data_end = off.checked_add(size).filter(|&e| e <= u.len()).ok_or_else(|| format!("truncated entry \"{name}\" at byte {off}"))?;
        let data = &u[off..data_end];
        off = size.div_ceil(512).checked_mul(512).and_then(|p| off.checked_add(p)).ok_or_else(|| format!("truncated entry \"{name}\" at byte {off}"))?;
        match kind {
            b'L' => long = Some(String::from_utf8_lossy(data).trim_end_matches('\0').to_owned()),
            b'0' | 0 => out.push((long.take().unwrap_or(if prefix.is_empty() { name } else { format!("{prefix}/{name}") }), String::from_utf8_lossy(data).into_owned())),
            _ => long = None,
        }
    }
    Ok((out, end))
}

/// The extension a page of this kind is written with.
pub fn kind_ext(kind: &str) -> &str {
    match kind {
        "text" => "txt",
        "index" | "" => "md",
        k => k,
    }
}

/// A ship's date (`~2026.11.17..20.36.35`) as seconds since 1970, or `now`
/// when it is not one.
pub fn da_to_unix(da: &str, now: u64) -> u64 {
    let parse = || -> Option<u64> {
        let mut halves = da.strip_prefix('~')?.split("..");
        let mut n = halves.next()?.split('.').chain(halves.next()?.split('.')).map(|p| p.parse::<i64>().ok());
        let (y, m, d, h, mi, s) = (n.next()??, n.next()??, n.next()??, n.next()??, n.next()??, n.next()??);
        if !(1..=12).contains(&m) || !(1..=31).contains(&d) || !(0..24).contains(&h) || !(0..60).contains(&mi) || !(0..60).contains(&s) {
            return None;
        }
        if !(-1_000_000..=1_000_000).contains(&y) {
            return None;
        }
        let secs = crate::sheet::days_from_civil(y, m, d)
            .checked_mul(86_400)?
            .checked_add(h.checked_mul(3_600)?)?
            .checked_add(mi.checked_mul(60)?)?
            .checked_add(s)?;
        u64::try_from(secs).ok()
    };
    parse().unwrap_or(now)
}

/// Seconds since 1970 as `2026-11-17-20-36-35`, in UTC.
pub fn stamp(secs: u64) -> String {
    let (y, m, d) = crate::sheet::civil_from_days((secs / 86400) as i64);
    let r = secs % 86400;
    format!("{y:04}-{m:02}-{d:02}-{:02}-{:02}-{:02}", r / 3600, r % 3600 / 60, r % 60)
}

pub fn file_name(now: u64) -> String {
    format!("lattice-vault-{}.tar", stamp(now))
}

/// JSON as the web client writes it into the archive: one space a level.
fn pretty(v: &Value) -> Vec<u8> {
    let mut out = Vec::new();
    let mut ser = serde_json::Serializer::with_formatter(&mut out, serde_json::ser::PrettyFormatter::with_indent(b" "));
    serde::Serialize::serialize(v, &mut ser).expect("a JSON value is written to memory");
    out
}

/// An archive, and what it holds and lacks.
pub struct Built {
    pub bytes: Vec<u8>,
    pub pages: usize,
    pub memories: usize,
    /// What could not be read. An archive with any is incomplete.
    pub missing: Vec<String>,
    /// Folder indexes left out on purpose: the ship makes them again.
    pub excluded: usize,
}

impl Built {
    /// What to say of it once it is written to `at`.
    pub fn says(&self, at: &str) -> String {
        if !self.missing.is_empty() {
            let more = if self.missing.len() > 5 { format!(" and {} more", self.missing.len() - 5) } else { String::new() };
            return format!("exported {} page(s) to {at}, but could NOT read: {}{more}", self.pages, self.missing.iter().take(5).cloned().collect::<Vec<_>>().join(", "));
        }
        let skipped = match self.excluded {
            0 => String::new(),
            n => format!(" ({n} generated folder index{} not included, they rebuild themselves)", if n == 1 { "" } else { "es" }),
        };
        format!("exported {} page(s) and {} memories to {at}{skipped}", self.pages, self.memories)
    }
}

/// The archive of a store: `dump` is what `page-dump` answered, `know` what
/// `know-all` did and `scopes` what `page-scopes` did, each none when it
/// could not be read. `source` reads the body of a page the dump left out.
/// `ship` is the name of the ship whose store it is, written into the
/// manifest so the file says whose it is. Empty leaves it out.
pub fn build(dump: &Value, know: Option<&Value>, scopes: Option<&Value>, source: &dyn Fn(&str) -> Option<String>, now: u64, ship: &str) -> Built {
    let empty = Vec::new();
    let nodes = dump["nodes"].as_array().unwrap_or(&empty);
    let s = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let file = |name: String, body: Vec<u8>, mtime: u64| File { name, body, mtime };
    let (mut files, mut missing, mut excluded, mut pages) = (Vec::new(), Vec::new(), 0, 0);
    for n in nodes.iter().filter(|n| n["page"] == true) {
        let path = s(&n["path"]);
        if n["kind"] == "index" {
            excluded += 1;
            continue;
        }
        pages += 1;
        match n["body"].as_str().map(str::to_owned).or_else(|| source(&path)) {
            Some(body) => files.push(file(format!("pages/{path}.{}", kind_ext(n["kind"].as_str().unwrap_or_default())), body.into_bytes(), da_to_unix(n["mtime"].as_str().unwrap_or_default(), now))),
            None => missing.push(path),
        }
    }
    let mut memories = 0;
    match know {
        Some(k) => {
            for it in k["items"].as_array().unwrap_or(&empty) {
                memories += 1;
                files.push(file(format!("know/{}.md", s(&it["key"]).trim_start_matches('/')), s(&it["body"]).into_bytes(), da_to_unix(it["updated"].as_str().unwrap_or_default(), now)));
            }
            files.push(file("know.json".into(), pretty(k), now));
        }
        None => missing.push("the memories".into()),
    }
    match scopes.and_then(|v| v["items"].as_array()) {
        Some(items) => {
            let share: serde_json::Map<String, Value> = items.iter().filter(|it| !matches!(it["scope"].as_str(), None | Some("" | "private"))).map(|it| (s(&it["path"]), it["scope"].clone())).collect();
            files.push(file("share.json".into(), pretty(&Value::Object(share)), now));
        }
        None => missing.push("the share modes".into()),
    }
    let sensitive: Vec<Value> = nodes.iter().filter(|n| n["sensitive"] == true).map(|n| n["path"].clone()).collect();
    files.push(file("sensitive.json".into(), pretty(&Value::Array(sensitive)), now));
    let names: serde_json::Map<String, Value> = nodes.iter().filter(|n| !s(&n["dname"]).is_empty()).map(|n| (s(&n["path"]), n["dname"].clone())).collect();
    if !names.is_empty() {
        files.push(file("names.json".into(), pretty(&Value::Object(names)), now));
    }
    let mut manifest = serde_json::json!({ "pages": pages, "memories": know.map(|_| memories), "missing": missing });
    if !ship.is_empty() {
        manifest["ship"] = Value::String(ship.to_owned());
    }
    files.push(file("manifest.json".into(), pretty(&manifest), now));
    files.push(file("README.txt".into(), README.as_bytes().to_vec(), now));
    Built { bytes: tar(&files), pages, memories, missing, excluded }
}

/// The kind a file's extension puts a page back as, or none for one that
/// is not a page's. One table with an upload's, and the web client's
/// (`KMAP` in `ui-app/vault.js`): every kind an export writes comes back.
pub fn ext_kind(ext: &str) -> Option<&'static str> {
    crate::upload::ext_kind(ext)
}

/// A name the ship takes: parts of lowercase letters, digits and `._~-`,
/// none of them `.` or `..`.
pub fn valid_name(n: &str) -> bool {
    n.split('/').all(|p| !p.is_empty() && p != "." && p != ".." && p.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._~-".contains(&b)))
}

/// A page an archive would put back.
#[derive(Clone, Debug, PartialEq)]
pub struct PageIn {
    pub name: String,
    pub kind: &'static str,
    pub body: String,
}

/// What an archive holds, read for a restore.
#[derive(Clone, Debug, Default)]
pub struct Archive {
    pub pages: Vec<PageIn>,
    /// Files under `pages/`, with those left out below.
    pub page_files: usize,
    /// Left out for an extension that is no page's, and for a name the ship would refuse.
    pub skip_ext: usize,
    pub skip_name: usize,
    /// `know.json` as it is, for the ship to read.
    pub know: Option<String>,
    pub share: Value,
    pub names: Value,
    pub sensitive: Value,
    /// A part that could not be read, said and gone without.
    pub warnings: Vec<String>,
}

/// What an archive lacks of what its export (`manifest.json`) meant to write.
pub fn shortfall(manifest_json: Option<&str>, npages: usize, know_json: Option<&str>) -> Vec<String> {
    let Some(raw) = manifest_json else { return Vec::new() };
    let Ok(m) = serde_json::from_str::<Value>(raw) else {
        return vec!["manifest.json is unreadable, so the archive cannot be checked against its export".into()];
    };
    let Some(obj) = m.as_object() else {
        return vec!["manifest.json is unreadable, so the archive cannot be checked against its export".into()];
    };
    let mut out = Vec::new();
    let missing: Vec<&str> = obj
        .get("missing")
        .and_then(Value::as_array)
        .map(|arr| arr.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let page_missing = missing.iter().filter(|&&x| x != "the memories" && x != "the share modes").count();
    if let Some(pages) = obj.get("pages").and_then(Value::as_u64) {
        let meant = (pages as usize).saturating_sub(page_missing);
        if npages < meant {
            out.push(format!("it holds {npages} of the {meant} pages its export wrote"));
        }
    }
    if let Some(mems) = obj.get("memories").and_then(Value::as_u64) {
        let have = know_json
            .and_then(|kj| serde_json::from_str::<Value>(kj).ok())
            .and_then(|v| v.get("items").and_then(Value::as_array).map(Vec::len))
            .unwrap_or(0);
        if have < mems as usize {
            out.push(format!("it holds {have} of the {mems} memories its export wrote"));
        }
    }
    if !missing.is_empty() {
        let more = if missing.len() > 5 { format!(" and {} more", missing.len() - 5) } else { String::new() };
        out.push(format!("its export could not read: {}{more}", missing.iter().take(5).copied().collect::<Vec<_>>().join(", ")));
    }
    out
}

/// Builds an `Archive` from already-extracted tar `(name, text)` entries.
pub(crate) fn read_entries(entries: Vec<(String, String)>) -> Result<Archive, String> {
    let mut a = Archive::default();
    let mut manifest: Option<String> = None;
    for (name, text) in entries {
        let bare = text.strip_prefix('\u{feff}').unwrap_or(&text);
        let mut json = |what: &str, lost: &str| serde_json::from_str::<Value>(bare).unwrap_or_else(|_| {
            a.warnings.push(format!("{what} is unreadable, so {lost}"));
            Value::Null
        });
        match name.as_str() {
            "know.json" => a.know = Some(bare.to_owned()),
            "manifest.json" => manifest = Some(bare.to_owned()),
            "share.json" => a.share = json("share.json", "pages will come back private"),
            "names.json" => a.names = json("names.json", "display names will not come back"),
            "sensitive.json" => a.sensitive = json("sensitive.json", "sensitive marks will not come back"),
            _ => {
                let Some(rel) = name.strip_prefix("pages/") else { continue };
                a.page_files += 1;
                let (stem, kind) = match rel.rfind('.') {
                    Some(dot) if dot > 0 => (&rel[..dot], ext_kind(&rel[dot + 1..])),
                    _ => (rel, None),
                };
                match kind {
                    None => a.skip_ext += 1,
                    Some(_) if !valid_name(stem) => a.skip_name += 1,
                    Some(kind) => a.pages.push(PageIn { name: stem.to_owned(), kind, body: text }),
                }
            }
        }
    }
    if a.page_files == 0 && a.know.is_none() {
        return Err("that archive has no pages/ and no know.json in it".into());
    }
    a.warnings.extend(shortfall(manifest.as_deref(), a.page_files, a.know.as_deref()));
    Ok(a)
}

/// Reads an archive for a restore. One with no pages and no memories is refused.
pub fn read(bytes: &[u8]) -> Result<Archive, String> {
    let entries = untar(bytes).map_err(|e| format!("not a readable archive: {e}"))?;
    read_entries(entries)
}

type Saved = std::collections::BTreeSet<String>;

/// Whether a path is a saved page, or a folder holding one.
pub fn covers(saved: &Saved, path: &str) -> bool {
    let pre = format!("{path}/");
    saved.contains(path) || saved.iter().any(|n| n.starts_with(&pre))
}

/// What is put back after the pages, held to the pages that were saved: an
/// archive cannot publish, name or mark what it did not bring back.
#[derive(Debug, Default, PartialEq)]
pub struct Plan {
    /// A page and its mode, in the ship's word (`shared`, `clearweb`).
    pub share: Vec<(String, String)>,
    pub names: Vec<(String, String)>,
    pub sensitive: Vec<String>,
    pub dropped: usize,
}

pub fn plan(a: &Archive, saved: &Saved) -> Plan {
    let mut p = Plan::default();
    let pairs = |v: &Value| v.as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), v.as_str().filter(|s| !s.is_empty())?.to_owned()))).collect::<Vec<_>>();
    for (name, mode) in pairs(&a.share) {
        if saved.contains(&name) {
            // `urbit` is how the ship labels a page shared over Urbit. Its route's word is `shared`
            p.share.push((name, if mode == "urbit" { "shared".into() } else { mode }));
        } else {
            p.dropped += 1;
        }
    }
    for (path, dname) in pairs(&a.names) {
        if covers(saved, &path) {
            p.names.push((path, dname));
        } else {
            p.dropped += 1;
        }
    }
    p.sensitive = a.sensitive.as_array().into_iter().flatten().filter_map(Value::as_str).filter(|p| !p.is_empty() && covers(saved, p)).map(str::to_owned).collect();
    p
}

/// Every page a restore of this archive would make shared or public, at
/// the most: named before anything is written.
pub fn would_publish(a: &Archive) -> Vec<(String, String)> {
    plan(a, &a.pages.iter().map(|p| p.name.clone()).collect()).share.into_iter().filter(|(_, m)| m != "private").collect()
}

/// The question a restore asks. Each page it would publish is named with
/// its mode: a count cannot say which page is about to go public.
pub fn question(a: &Archive) -> String {
    let publish = would_publish(a);
    let mut msg = format!("Restore {} page(s){}?", a.page_files, if a.know.is_some() { " and the memories" } else { "" });
    msg += " Anything already there is overwritten, and the version replaced stays in that page's history.";
    if !a.warnings.is_empty() {
        msg += &format!("\n\nArchive warnings:\n{}", a.warnings.iter().map(|w| format!("  - {w}")).collect::<Vec<_>>().join("\n"));
    }
    if !publish.is_empty() {
        msg += &format!("\n\nThis will publish {} page(s):\n{}", publish.len(), publish.iter().map(|(n, m)| format!("  {n} ({m})")).collect::<Vec<_>>().join("\n"));
        msg += "\n\nOnce published, deletion is not assured. Anyone who has read these pages can keep a copy, and the network may go on serving them after you unpublish or delete them.";
    }
    msg
}

/// The folders the pages sit in, outermost first.
pub fn folders(pages: &[PageIn]) -> Vec<String> {
    let mut dirs = Saved::new();
    for p in pages {
        let parts: Vec<&str> = p.name.split('/').collect();
        for i in 1..parts.len() {
            dirs.insert(parts[..i].join("/"));
        }
    }
    dirs.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_tar_reads_back_with_long_names_and_refuses_damage() {
        let long = format!("pages/{}/{}.md", "d".repeat(120), "n".repeat(120));
        let mid = format!("pages/{}/note.md", "d".repeat(110));
        let files = [File { name: "pages/a.md".into(), body: b"# a\n".to_vec(), mtime: 5 }, File { name: mid.clone(), body: vec![b'x'; 600], mtime: 5 }, File { name: long.clone(), body: "caf\u{e9}".into(), mtime: 5 }];
        let t = tar(&files);
        assert_eq!(t.len() % 512, 0);
        // a header as tar(1) reads it: magic, octal size, a checksum that adds up
        assert_eq!(&t[257..263], b"ustar\0");
        assert_eq!(&t[124..136], b"00000000004\0");
        let back = untar(&t).unwrap();
        assert_eq!(back.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), ["pages/a.md", mid.as_str(), long.as_str()]);
        assert_eq!(back[2].1, "caf\u{e9}");
        assert_eq!(back[1].1.len(), 600);
        let mut bent = t.clone();
        bent[3] ^= 1;
        assert!(untar(&bent).unwrap_err().contains("checksum"));
        assert!(untar(&t[..514]).unwrap_err().contains("truncated"));
    }

    #[test]
    fn untar_end_rejects_huge_tar_entry_sizes_without_overflow() {
        // Construct a valid checksummed header claiming an 8 GiB - 1 entry (exceeds 32-bit usize and buffer length).
        let mut h = [0u8; 512];
        h[..9].copy_from_slice(b"pages/a.m");
        h[100..108].copy_from_slice(b"0000644\0");
        h[124..136].copy_from_slice(b"77777777777\0");
        h[148..156].copy_from_slice(b"        ");
        h[156] = b'0';
        h[257..263].copy_from_slice(b"ustar\0");
        h[263..265].copy_from_slice(b"00");
        let sum: u32 = h.iter().map(|&b| u32::from(b)).sum();
        h[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
        assert!(untar_end(&h).unwrap_err().contains("truncated"));

        // Also test 4 GiB (0o40000000000), which would truncate to 0 on 32-bit `as usize`.
        h[124..136].copy_from_slice(b"40000000000\0");
        h[148..156].copy_from_slice(b"        ");
        let sum: u32 = h.iter().map(|&b| u32::from(b)).sum();
        h[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
        assert!(untar_end(&h).unwrap_err().contains("truncated"));
    }

    #[test]
    fn dates_and_names() {
        assert_eq!(da_to_unix("~2026.11.17..20.36.35", 9), 1_794_947_795);
        assert_eq!(da_to_unix("~2026.11.17..20.36.35..a1b2", 9), 1_794_947_795);
        assert_eq!(da_to_unix("soon", 9), 9);
        assert_eq!(file_name(1_794_947_795), "lattice-vault-2026-11-17-20-36-35.tar");
        assert_eq!((kind_ext("text"), kind_ext("index"), kind_ext("tex"), kind_ext("")), ("txt", "md", "tex", "md"));
    }

    #[test]
    fn a_store_becomes_the_archive_the_web_client_writes() {
        let dump = json!({"nodes": [
            {"path": "notes", "page": false, "dname": "Notes", "sensitive": true},
            {"path": "notes", "page": true, "kind": "index", "body": "hoon"},
            {"path": "notes/a", "page": true, "kind": "md", "body": "# a\n", "mtime": "~2026.11.17..20.36.35"},
            {"path": "notes/t", "page": true, "kind": "text"},
            {"path": "gone", "page": true, "kind": "md"},
        ]});
        let know = json!({"items": [{"key": "/project/x", "body": "fact", "tags": ["t"], "updated": "~2026.11.17..20.36.35"}]});
        let scopes = json!({"items": [{"path": "notes/a", "scope": "clearweb"}, {"path": "notes/t", "scope": "private"}]});
        let source = |p: &str| (p == "notes/t").then(|| "plain".to_owned());
        let b = build(&dump, Some(&know), Some(&scopes), &source, 100, "~zod");
        assert_eq!((b.pages, b.memories, b.excluded), (3, 1, 1));
        assert_eq!(b.missing, ["gone"]);
        assert!(b.says("/tmp/v.tar").contains("could NOT read: gone"));
        let files = untar(&b.bytes).unwrap();
        let get = |n: &str| files.iter().find(|(name, _)| name == n).map(|(_, t)| t.as_str());
        assert_eq!(files.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), ["pages/notes/a.md", "pages/notes/t.txt", "know/project/x.md", "know.json", "share.json", "sensitive.json", "names.json", "manifest.json", "README.txt"]);
        assert_eq!(get("pages/notes/t.txt"), Some("plain"));
        assert_eq!(get("share.json"), Some("{\n \"notes/a\": \"clearweb\"\n}"));
        assert_eq!(get("sensitive.json"), Some("[\n \"notes\"\n]"));
        assert_eq!(get("names.json"), Some("{\n \"notes\": \"Notes\"\n}"));
        let know_back: Value = serde_json::from_str(get("know.json").unwrap()).unwrap();
        assert_eq!(know_back, know);
        let man: Value = serde_json::from_str(get("manifest.json").unwrap()).unwrap();
        assert_eq!(man, json!({"pages": 3, "memories": 1, "missing": ["gone"], "ship": "~zod"}), "the archive says whose store it is");
        // the page's date is the file's
        assert_eq!(&b.bytes[136..148], format!("{:011o}\0", 1_794_947_795u64).as_bytes());

        // nothing read of the memories or the share modes is said, not hidden
        let b = build(&json!({"nodes": [{"path": "a", "page": true, "kind": "md", "body": "x"}]}), None, None, &|_| None, 100, "");
        assert_eq!(b.missing, ["the memories", "the share modes"]);
        let man: Value = serde_json::from_str(&untar(&b.bytes).unwrap().into_iter().find(|(n, _)| n == "manifest.json").unwrap().1).unwrap();
        assert_eq!(man["memories"], Value::Null);
        assert_eq!(man.get("ship"), None, "with no ship known none is named");
        let clean = build(&dump, Some(&know), Some(&scopes), &|_| Some("b".into()), 100, "");
        assert_eq!(clean.says("/tmp/v.tar"), "exported 3 page(s) and 1 memories to /tmp/v.tar (1 generated folder index not included, they rebuild themselves)");
    }

    #[test]
    fn an_archive_is_read_for_a_restore_and_held_to_what_it_saves() {
        let f = |name: &str, body: &str| File { name: name.into(), body: body.into(), mtime: 1 };
        let t = tar(&[
            f("pages/notes/a.md", "# a"),
            f("pages/notes/t.txt", "plain"),
            f("pages/top.TEX", "x"),
            f("pages/pic.png", "x"),
            f("pages/Bad Name.md", "x"),
            f("pages/noext", "x"),
            f("know/project/x.md", "fact"),
            f("know.json", "{\"items\":[]}"),
            f("share.json", "{\"notes/a\":\"clearweb\",\"top\":\"urbit\",\"elsewhere\":\"clearweb\",\"notes/t\":7}"),
            f("names.json", "{\"notes\":\"Notes\",\"other\":\"Other\"}"),
            f("sensitive.json", "not json"),
            f("README.txt", "hi"),
        ]);
        let a = read(&t).unwrap();
        assert_eq!(a.pages.iter().map(|p| (p.name.as_str(), p.kind)).collect::<Vec<_>>(), [("notes/a", "md"), ("notes/t", "text"), ("top", "tex")]);
        assert_eq!((a.page_files, a.skip_ext, a.skip_name), (6, 2, 1));
        assert_eq!(a.warnings, ["sensitive.json is unreadable, so sensitive marks will not come back"]);
        assert_eq!(folders(&a.pages), ["notes"]);
        // the question names each page that would go public, with the ship's word for its mode
        assert_eq!(would_publish(&a), [("notes/a".to_owned(), "clearweb".to_owned()), ("top".to_owned(), "shared".to_owned())]);
        let q = question(&a);
        assert!(q.starts_with("Restore 6 page(s) and the memories?"), "{q}");
        assert!(q.contains("This will publish 2 page(s):\n  notes/a (clearweb)\n  top (shared)"), "{q}");
        // only what was saved is shared, named or marked
        let mut a = a;
        a.sensitive = json!(["notes", "top", "elsewhere", 4]);
        let saved: Saved = ["notes/a".to_owned()].into();
        let p = plan(&a, &saved);
        assert_eq!(p, Plan { share: vec![("notes/a".into(), "clearweb".into())], names: vec![("notes".into(), "Notes".into())], sensitive: vec!["notes".into()], dropped: 3 });
        assert!(covers(&saved, "notes") && !covers(&saved, "note") && !covers(&saved, "notes/a/b"));

        assert!(valid_name("a/b-c.d~1") && !valid_name("a//b") && !valid_name("a/../b") && !valid_name("A") && !valid_name(""));
        assert_eq!(read(&tar(&[f("README.txt", "hi")])).unwrap_err(), "that archive has no pages/ and no know.json in it");
        assert!(read(b"nonsense that is long enough to be read as a header, but is not one at all................................................................................................................................................................................................................................................................................................................................................................................................................................................................................................").unwrap_err().starts_with("not a readable archive"));
        let private = read(&tar(&[f("pages/a.md", "x")])).unwrap();
        assert!(!question(&private).contains("publish"));
        // truncated archive missing its end-of-archive zero blocks is refused
        let cut = &t[..t.len() - 1024];
        assert!(read(cut).unwrap_err().contains("truncated"));
        assert!(untar(cut).unwrap_err().contains("truncated"));
        // huge year or time fields do not panic in da_to_unix
        assert_eq!(da_to_unix("~9223372036854775807.1.1..0.0.0", 42), 42);
        assert_eq!(da_to_unix("~2026.1.1..9223372036854775807.0.0", 42), 42);
    }

    #[test]
    fn phase3d_vault_manifest_shortfall_bom_and_double_zero_eof() {
        let f = |name: &str, text: &str| File { name: name.into(), body: text.as_bytes().to_vec(), mtime: 0 };
        // UTF-8 BOM on control JSON files is stripped cleanly, and manifest shortfall is flagged in warnings.
        let t = tar(&[
            f("pages/only.md", "hi"),
            f("manifest.json", "\u{feff}{\"pages\":3,\"memories\":2,\"missing\":[\"lost/a\"]}"),
            f("know.json", "\u{feff}{\"items\":[{\"key\":\"/k/one\",\"body\":\"b\",\"tags\":[\"t\"],\"updated\":\"\"}]}"),
            f("share.json", "\u{feff}{\"only\":\"urbit\"}"),
            f("names.json", "\u{feff}{\"only\":\"Only\"}"),
            f("sensitive.json", "\u{feff}[\"only\"]"),
        ]);
        let a = read(&t).unwrap();
        assert_eq!(a.pages.len(), 1);
        assert!(a.know.is_some());
        assert_eq!(a.share["only"], "urbit");
        assert_eq!(a.names["only"], "Only");
        assert_eq!(a.sensitive, json!(["only"]));
        assert!(!a.warnings.is_empty(), "manifest shortfall must emit warnings");
        let joined = a.warnings.join("\n");
        assert!(joined.contains("1 of the 2 pages"), "{joined}");
        assert!(joined.contains("1 of the 2 memories"), "{joined}");
        assert!(joined.contains("lost/a"), "{joined}");
        assert!(question(&a).contains("1 of the 2 pages"));

        // Single 512-byte zero block EOF (truncated mid-EOF) must be rejected; two 512-byte zero blocks pass.
        let single_zero_eof = &t[..t.len() - 512];
        assert!(untar(single_zero_eof).unwrap_err().contains("truncated"));
        assert!(read(single_zero_eof).unwrap_err().contains("truncated"));
    }

    /// Against a ship seeded with `notes/a` (named Alpha Page), `notes/plain`
    /// (text, sensitive), `top` (shared) and the memory `/project/x`.
    #[test]
    #[ignore]
    fn live_vault() {
        let c = crate::api::Conn::from_env().expect("LATTICE_URL and LATTICE_COOKIE");
        let b = c.vault(100).unwrap();
        assert!(b.missing.is_empty(), "{:?}", b.missing);
        let files = untar(&b.bytes).unwrap();
        let get = |n: &str| files.iter().find(|(name, _)| name == n).map(|(_, t)| t.clone()).unwrap_or_else(|| panic!("no {n}"));
        assert_eq!(get("pages/notes/plain.txt"), "plain text");
        assert_eq!(get("know/project/x.md"), "a fact");
        let json = |n: &str| serde_json::from_str::<Value>(&get(n)).unwrap();
        // the ship's word for a page shared over Urbit
        assert_eq!(json("share.json")["top"], "urbit");
        assert_eq!(json("names.json")["notes/a"], "Alpha Page");
        assert!(json("sensitive.json").as_array().unwrap().contains(&json!("notes/plain")));
        assert_eq!(json("manifest.json"), json!({"pages": b.pages, "memories": b.memories, "missing": [], "ship": c.ship()}));
    }
}

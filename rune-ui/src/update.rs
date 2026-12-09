//! The app updates itself, as the desktop app does (`desktop/src/update.rs`):
//! it asks at startup and every few hours whether a newer release is out,
//! offers it with its notes, fetches it, checks its signature, puts it in
//! the place of the copy that is running, and starts again.
//!
//! What it reads is `latest-rune.json` on the newest published release,
//! which `release.yml` writes. The file it points at is signed with
//! minisign, by the key the desktop app's updates are signed with, and one
//! whose signature does not hold against the public key below is thrown
//! away. A release asset that was changed, or a download that was led
//! elsewhere, cannot install itself.
//!
//! Only an AppImage takes its own place. A deb belongs to the package
//! manager, and a program run from a folder may not be this user's to
//! write, so those are shown the release page.
//!
//! No answer from GitHub is nothing anyone needs to hear: the check is
//! made again next time.

use std::path::{Path, PathBuf};

/// Asked first this long after the window is up, in seconds.
pub const FIRST_CHECK: f64 = 20.0;
/// And then this often: the desktop app's own pace.
pub const PERIOD: f64 = 6.0 * 60.0 * 60.0;
pub const ENDPOINT: &str = "https://github.com/nisfeb/lattice/releases/latest/download/latest-rune.json";
pub const RELEASES_PAGE: &str = "https://github.com/nisfeb/lattice/releases/latest";
/// Where a file to install may come from. The manifest is not signed, only
/// the file is, so this is a second fence and not the first.
const DOWNLOADS: &str = "https://github.com/nisfeb/lattice/releases/download/";
/// The public half of the key the releases are signed with: the one in
/// `desktop/tauri.conf.json`, base64 of a minisign public key file.
pub const PUBKEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDQ5QUNGREJEMDVDMjFBMjIKUldRaUdzSUZ2ZjJzU2NacDZmTEtkTVQzeFFkdXlTaUhQZEVFT3pYTlIya2VZakM2eGwzOVlHU3gK";
/// Notes past this many lines are cut: a banner is no place to read a log.
const NOTE_LINES: usize = 6;
/// No release file is near this size. More is not kept.
const MOST: u64 = 400 << 20;

/// This build's version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// How this copy can take an update.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Flavor {
    /// The AppImage at this path is swapped for the new one.
    AppImage(PathBuf),
    /// The macOS `.app` bundle at this path is atomically replaced and relaunched via `open -n`.
    MacApp(PathBuf),
    /// Put in by a package manager, or run from a folder: the release page is shown.
    ReleasePage,
}

/// Returns the enclosing `.app` bundle path if `exe` sits at `<...>.app/Contents/MacOS/<bin>`.
pub fn mac_app_bundle(exe: &Path) -> Option<PathBuf> {
    let macos_dir = exe.parent()?;
    if macos_dir.file_name().and_then(|n| n.to_str()) != Some("MacOS") {
        return None;
    }
    let contents = macos_dir.parent()?;
    if contents.file_name().and_then(|n| n.to_str()) != Some("Contents") {
        return None;
    }
    let app = contents.parent()?;
    (app.extension().and_then(|e| e.to_str()) == Some("app")).then(|| app.to_path_buf())
}

/// Determines how this copy can self-update given explicit environment inputs and whether it is macOS.
pub fn flavor_for(appimage: Option<&str>, appdir: Option<&str>, exe: Option<&Path>, trusting: bool, is_macos: bool) -> Flavor {
    if let Some(p) = appimage.filter(|p| !p.is_empty()) {
        let ours = match (appdir, exe) {
            (Some(d), Some(exe)) if !d.is_empty() => exe.starts_with(d),
            _ => false,
        };
        if ours || trusting {
            return Flavor::AppImage(PathBuf::from(p));
        }
    }
    if is_macos {
        if let Some(app) = exe.and_then(mac_app_bundle) {
            return Flavor::MacApp(app);
        }
    }
    Flavor::ReleasePage
}

/// From the program's own surroundings: the AppImage runtime sets
/// `APPIMAGE` to the file it was started from and `APPDIR` to where it
/// mounted it. `APPIMAGE` alone is not believed: a program started from
/// another AppImage (a terminal, an editor) is handed that one's, and
/// would write its update over the other program's file. This program
/// must itself be running out of the mount. On macOS, a copy running out
/// of a `.app` bundle replaces that bundle. `trusting` is for a test.
pub fn flavor(appimage: Option<&str>, appdir: Option<&str>, exe: Option<&Path>, trusting: bool) -> Flavor {
    flavor_for(appimage, appdir, exe, trusting, cfg!(target_os = "macos"))
}

/// The name a release's AppImage goes by for `arch`, as `dist.sh` names it.
fn file_name_for(version: &str, arch: &str) -> String {
    format!("lattice-rune-{version}-{arch}.AppImage")
}

/// Accepted macOS `.app` release archive names for `version` and `arch`.
fn mac_archive_names(version: &str, arch: &str) -> [String; 4] {
    [
        format!("lattice-rune-{version}-macos-{arch}.app.tar.gz"),
        format!("lattice-rune-{version}-macos-{arch}.tar.gz"),
        format!("lattice-rune-{version}-macos-{arch}.zip"),
        format!("lattice-rune-{version}-macos-{arch}.dmg"),
    ]
}

/// The name a release's AppImage goes by for this machine, as `dist.sh` names it.
pub fn file_name(version: &str) -> String {
    file_name_for(version, std::env::consts::ARCH)
}

/// The name a release goes by in the manifest for this machine.
pub fn platform() -> String {
    let os = match std::env::consts::OS {
        "macos" => "darwin",
        o => o,
    };
    format!("{os}-{}", std::env::consts::ARCH)
}

/// A version's numbers, then whether it is a pre-release, which comes
/// before the release of the same numbers. What follows a `+` is not read.
fn version_key(v: &str) -> Option<([u64; 3], bool)> {
    let v = v.trim().trim_start_matches('v');
    let v = v.split('+').next()?;
    let (nums, pre) = match v.split_once('-') {
        Some((n, p)) => (n, !p.is_empty()),
        None => (v, false),
    };
    let mut it = nums.split('.').map(|p| p.parse::<u64>().ok());
    let key = [it.next()??, it.next()??, it.next()??];
    if it.next().is_some() {
        return None;
    }
    Some((key, pre))
}

/// Whether `remote` comes after `current`. The manifest's version is not
/// signed, so one that names an older or the same version, or none that
/// can be read, is never offered.
pub fn newer(remote: &str, current: &str) -> bool {
    match (version_key(remote), version_key(current)) {
        (Some((r, rp)), Some((c, cp))) => r > c || (r == c && !rp && cp),
        _ => false,
    }
}

/// A newer release, and the file of it this copy can install, if there is one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub version: String,
    pub notes: String,
    /// Where the file is, its signature, and the name the signature must have been made over (none
    /// in a test). None when this copy cannot take its own place.
    pub file: Option<(String, String, Option<String>)>,
}

/// Reads a manifest. None when what it names is not newer than `current`.
/// `anywhere` lets the file be fetched from any address, for a test.
pub fn offer(manifest: &str, current: &str, flavor: &Flavor, platform: &str, anywhere: bool) -> Result<Option<Offer>, String> {
    let v: serde_json::Value = serde_json::from_str(manifest).map_err(|e| format!("the update list could not be read: {e}"))?;
    let version = v["version"].as_str().unwrap_or_default().trim().trim_start_matches('v').to_owned();
    if !newer(&version, current) {
        return Ok(None);
    }
    let file = match flavor {
        Flavor::AppImage(_) => {
            let p = &v["platforms"][format!("{platform}-appimage")];
            // the file is this version's, by name: the list is not signed, and without this an older
            // release's file, or the desktop app's, signed by the same key, could be named as the new one
            let arch = platform.split_once('-').map(|(_, a)| a).filter(|a| !a.is_empty()).unwrap_or(std::env::consts::ARCH);
            let name = file_name_for(&version, arch);
            match (p["url"].as_str(), p["signature"].as_str()) {
                (Some(url), Some(sig)) if anywhere => Some((url.to_owned(), sig.to_owned(), None)),
                (Some(url), Some(sig)) if from_releases(url) && url.ends_with(&format!("/{name}")) => Some((url.to_owned(), sig.to_owned(), Some(name))),
                _ => None,
            }
        }
        Flavor::MacApp(_) => {
            // Check `darwin-<arch>-app` first, then `darwin-<arch>` (matching Tauri's manifest layout).
            let p = if v["platforms"][format!("{platform}-app")].is_object() {
                &v["platforms"][format!("{platform}-app")]
            } else {
                &v["platforms"][platform]
            };
            let arch = platform.split_once('-').map(|(_, a)| a).filter(|a| !a.is_empty()).unwrap_or(std::env::consts::ARCH);
            let names = mac_archive_names(&version, arch);
            match (p["url"].as_str(), p["signature"].as_str()) {
                (Some(url), Some(sig)) if anywhere => Some((url.to_owned(), sig.to_owned(), None)),
                (Some(url), Some(sig)) if from_releases(url) => {
                    names.into_iter().find(|n| url.ends_with(&format!("/{n}"))).map(|name| (url.to_owned(), sig.to_owned(), Some(name)))
                }
                _ => None,
            }
        }
        Flavor::ReleasePage => None,
    };
    Ok(Some(Offer { version, notes: v["notes"].as_str().unwrap_or_default().trim().to_owned(), file }))
}

/// What the offer says: what is new, what is here, then the notes, cut short.
pub fn offer_text(o: &Offer, current: &str) -> String {
    let mut s = format!("lattice-rune {} is available. You have {current}.", o.version);
    let lines: Vec<&str> = o.notes.lines().filter(|l| !l.trim().is_empty()).collect();
    if !lines.is_empty() {
        s.push('\n');
        s.push_str(&lines[..lines.len().min(NOTE_LINES)].join("\n"));
        if lines.len() > NOTE_LINES {
            s.push_str("\n\u{2026}");
        }
    }
    if o.file.is_none() {
        s.push_str("\nThis copy cannot put the new one in its own place, so it is installed from the release page.");
    }
    s
}

/// Whether an address is a file of this repository's releases, and written plainly: nothing in it
/// that an address is rewritten by on the way (`..`, an escape, a query).
fn from_releases(url: &str) -> bool {
    url.starts_with(DOWNLOADS) && !url.contains("..") && !url.contains(['%', '?', '#', '\\', '@'])
}

fn unbase64(what: &str, s: &str) -> Result<String, String> {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD.decode(s.trim()).map_err(|e| format!("{what} is not base64: {e}"))?;
    String::from_utf8(bytes).map_err(|_| format!("{what} is not text"))
}

/// Whether `bytes` are what `signature` was made over, by the holder of
/// `pubkey`. Both are as Tauri writes them: base64 of minisign's own text.
/// With `named`, the signature must also say it was made over a file of
/// that name: the signer writes the name in the signature's trusted
/// comment, which the signature covers.
pub fn verify(bytes: &[u8], signature: &str, pubkey: &str, named: Option<&str>) -> Result<(), String> {
    let key = minisign_verify::PublicKey::decode(&unbase64("the key", pubkey)?).map_err(|e| format!("the key could not be read: {e}"))?;
    let sig = minisign_verify::Signature::decode(&unbase64("the signature", signature)?).map_err(|e| format!("the signature could not be read: {e}"))?;
    key.verify(bytes, &sig, true).map_err(|e| format!("the signature does not hold: {e}"))?;
    match named {
        Some(name) if signed_name(sig.trusted_comment()) != Some(name) => Err(format!("the signature is of another file than {name}")),
        _ => Ok(()),
    }
}

/// The file name in a signature's trusted comment, as Tauri's signer writes it: `timestamp:N<tab>file:NAME`.
fn signed_name(comment: &str) -> Option<&str> {
    comment.split('\t').find_map(|part| part.trim().strip_prefix("file:"))
}

/// Asks whether a newer release is out.
#[cfg(not(target_arch = "wasm32"))]
pub fn check(endpoint: &str, flavor: &Flavor, anywhere: bool) -> Result<Option<Offer>, String> {
    use std::io::Read;
    let res = crate::api::public_agent().get(endpoint).timeout(std::time::Duration::from_secs(30)).call().map_err(|e| e.to_string())?;
    let mut text = String::new();
    res.into_reader().take(1 << 20).read_to_string(&mut text).map_err(|e| e.to_string())?;
    offer(&text, VERSION, flavor, &platform(), anywhere)
}

/// The whole of a download may take this long, however slowly it comes.
const LONGEST: std::time::Duration = std::time::Duration::from_secs(30 * 60);

/// Fetches the offered file and checks its signature. `seen` is told how
/// far along it is, in hundredths. Nothing is written anywhere.
#[cfg(not(target_arch = "wasm32"))]
pub fn fetch(url: &str, signature: &str, pubkey: &str, named: Option<&str>, seen: &dyn Fn(u8)) -> Result<Vec<u8>, String> {
    use std::io::Read;
    static DOWNLOAD_AGENT: std::sync::OnceLock<ureq::Agent> = std::sync::OnceLock::new();
    let began = std::time::Instant::now();
    let agent = DOWNLOAD_AGENT.get_or_init(|| ureq::AgentBuilder::new().timeout_connect(std::time::Duration::from_secs(30)).timeout_read(std::time::Duration::from_secs(60)).build());
    let res = agent.get(url).call().map_err(|e| e.to_string())?;
    let total = res.header("content-length").and_then(|l| l.parse::<u64>().ok()).filter(|t| *t > 0);
    if total.is_some_and(|t| t > MOST) {
        return Err("the file is larger than any release".into());
    }
    let mut reader = res.into_reader().take(MOST + 1);
    let (mut bytes, mut buf) = (Vec::with_capacity(total.unwrap_or(0).min(4 * 1024 * 1024) as usize), vec![0u8; 1 << 16]);
    loop {
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        bytes.extend_from_slice(&buf[..n]);
        if began.elapsed() > LONGEST {
            return Err("the download took too long".into());
        }
        if let Some(t) = total {
            seen(((bytes.len() as u64 * 100) / t).min(99) as u8);
        }
    }
    if bytes.len() as u64 > MOST {
        return Err("the file is larger than any release".into());
    }
    if total.is_some_and(|t| t != bytes.len() as u64) {
        return Err("the download stopped short".into());
    }
    seen(100);
    verify(&bytes, signature, pubkey, named)?;
    Ok(bytes)
}

/// Puts the new AppImage in the old one's place: written beside it, made
/// runnable, then moved over it in one step, so there is never half a file
/// under the name. The copy that is running keeps running from the old one.
#[cfg(not(target_arch = "wasm32"))]
pub fn install(at: &Path, bytes: &[u8]) -> Result<(), String> {
    let dir = at.parent().ok_or("the AppImage has no folder")?;
    let name = at.file_name().and_then(|n| n.to_str()).ok_or("the AppImage has no name")?;
    let new = dir.join(format!(".{name}.new"));
    let put = || -> std::io::Result<()> {
        use std::io::Write;
        // what an earlier try left, or what someone put there: taken away, never written through
        let _ = std::fs::remove_file(&new);
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&new)?;
        f.write_all(bytes)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            // as runnable as the one it replaces
            let mode = std::fs::metadata(at).map(|m| m.permissions().mode() & 0o777).unwrap_or(0o755) | 0o100;
            f.set_permissions(std::fs::Permissions::from_mode(mode))?;
        }
        // on the disk before it takes the name: a power cut must not leave an empty file under it
        f.sync_all()?;
        drop(f);
        std::fs::rename(&new, at)
    };
    put().map_err(|e| {
        let _ = std::fs::remove_file(&new);
        format!("could not write {}: {e}", at.display())
    })
}

/// Validates a relative path from an update archive, rejecting absolute paths,
/// backslashes, NUL bytes, and parent directory (`..`) components.
#[cfg(not(target_arch = "wasm32"))]
fn safe_archive_rel(raw: &str) -> Result<PathBuf, String> {
    let trimmed = raw.trim_start_matches("./");
    if trimmed.is_empty() || trimmed.starts_with('/') || trimmed.contains('\\') || trimmed.contains('\0') {
        return Err(format!("unsafe archive entry path: {raw}"));
    }
    let mut out = PathBuf::new();
    for seg in trimmed.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            return Err(format!("archive entry climbs out of staging: {raw}"));
        }
        out.push(seg);
    }
    if out.as_os_str().is_empty() {
        return Err(format!("empty archive entry path: {raw}"));
    }
    Ok(out)
}

#[cfg(not(target_arch = "wasm32"))]
fn parse_tar_octal(field: &[u8]) -> Option<u64> {
    let s = std::str::from_utf8(field).ok()?.trim_matches(|c: char| c == '\0' || c.is_ascii_whitespace());
    if s.is_empty() {
        return Some(0);
    }
    u64::from_str_radix(s, 8).ok()
}

/// Safely extracts a `.tar.gz` archive into `dest`, rejecting path traversal and
/// preserving Unix mode bits for regular files and directories.
#[cfg(not(target_arch = "wasm32"))]
fn extract_targz(archive: &[u8], dest: &Path) -> Result<(), String> {
    use std::io::Read;
    let mut gz = flate2::read::GzDecoder::new(archive);
    let mut raw = Vec::new();
    gz.by_ref().take(MOST + 1).read_to_end(&mut raw).map_err(|e| format!("could not decompress update archive: {e}"))?;
    if raw.len() as u64 > MOST {
        return Err("the decompressed update archive is too large".into());
    }
    let mut off = 0usize;
    let mut long_name: Option<String> = None;
    let mut entries = 0usize;
    while off + 512 <= raw.len() {
        let hdr = &raw[off..off + 512];
        off += 512;
        if hdr.iter().all(|&b| b == 0) {
            break;
        }
        entries += 1;
        if entries > 10_000 {
            return Err("the update archive has too many entries".into());
        }
        let size = parse_tar_octal(&hdr[124..136]).ok_or("invalid tar entry size")? as usize;
        let mode = parse_tar_octal(&hdr[100..108]).unwrap_or(0o644) as u32;
        let kind = hdr[156];
        let data_end = off.checked_add(size).ok_or("tar entry overflow")?;
        if data_end > raw.len() {
            return Err("truncated tar entry in update archive".into());
        }
        let data = &raw[off..data_end];
        let padded = (size + 511) & !511;
        off = off.checked_add(padded).ok_or("tar padding overflow")?;
        // GNU long name extension ('L').
        if kind == b'L' {
            let s = String::from_utf8_lossy(data).trim_end_matches('\0').to_owned();
            long_name = Some(s);
            continue;
        }
        // PAX extended header ('x'/'g'): skip metadata blocks.
        if matches!(kind, b'x' | b'g') {
            continue;
        }
        let name = if let Some(ln) = long_name.take() {
            ln
        } else {
            let n = String::from_utf8_lossy(&hdr[..100]).trim_end_matches('\0').to_owned();
            let prefix = String::from_utf8_lossy(&hdr[345..500]).trim_end_matches('\0').to_owned();
            if prefix.is_empty() { n } else { format!("{prefix}/{n}") }
        };
        if name.is_empty() || name == "." || name == "./" {
            continue;
        }
        let rel = safe_archive_rel(&name)?;
        let target = dest.join(&rel);
        match kind {
            b'5' => {
                std::fs::create_dir_all(&target).map_err(|e| format!("could not create {}: {e}", target.display()))?;
            }
            0 | b'0' => {
                if let Some(parent) = target.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| format!("could not create {}: {e}", parent.display()))?;
                }
                std::fs::write(&target, data).map_err(|e| format!("could not write {}: {e}", target.display()))?;
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let perm = (mode & 0o777) | 0o600;
                    let _ = std::fs::set_permissions(&target, std::fs::Permissions::from_mode(perm));
                }
            }
            b'2' => {
                // Relative symlink inside the bundle, validated not to escape dest.
                let link_raw = String::from_utf8_lossy(&hdr[157..257]).trim_end_matches('\0').to_owned();
                if link_raw.starts_with('/') || link_raw.contains("..") {
                    return Err(format!("unsafe symlink in update archive: {link_raw}"));
                }
                if let Some(parent) = target.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| format!("could not create {}: {e}", parent.display()))?;
                }
                #[cfg(unix)]
                {
                    let _ = std::fs::remove_file(&target);
                    std::os::unix::fs::symlink(&link_raw, &target).map_err(|e| format!("could not link {}: {e}", target.display()))?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// Locates a valid `.app` bundle (`Contents/Info.plist` + `Contents/MacOS/lattice-rune`)
/// inside `stage` (either at the top level or one directory deep).
#[cfg(not(target_arch = "wasm32"))]
fn find_staged_app(stage: &Path) -> Option<PathBuf> {
    let valid = |p: &Path| {
        p.is_dir()
            && p.extension().and_then(|e| e.to_str()) == Some("app")
            && p.join("Contents/Info.plist").is_file()
            && p.join("Contents/MacOS/lattice-rune").is_file()
    };
    let entries = std::fs::read_dir(stage).ok()?;
    for e in entries.flatten() {
        let p = e.path();
        if valid(&p) {
            return Some(p);
        }
        if p.is_dir() {
            if let Ok(sub) = std::fs::read_dir(&p) {
                for se in sub.flatten() {
                    let sp = se.path();
                    if valid(&sp) {
                        return Some(sp);
                    }
                }
            }
        }
    }
    None
}

/// Extracts a verified macOS `.app` update archive (`.tar.gz`, `.zip`, or `.dmg`)
/// beside `app_path` and atomically swaps the replacement bundle into place,
/// rolling back if the swap fails.
#[cfg(not(target_arch = "wasm32"))]
pub fn install_mac_app(app_path: &Path, archive_bytes: &[u8]) -> Result<(), String> {
    let parent = app_path.parent().ok_or("the app bundle has no parent folder")?;
    let name = app_path.file_name().and_then(|n| n.to_str()).ok_or("the app bundle has no name")?;
    let suffix = crate::api::random_hex(6)?;
    let stage = parent.join(format!(".{name}.stage-{suffix}"));
    let backup = parent.join(format!(".{name}.old-{suffix}"));
    std::fs::create_dir_all(&stage).map_err(|e| format!("could not stage update beside {}: {e}", app_path.display()))?;
    let work = (|| -> Result<(), String> {
        if archive_bytes.starts_with(&[0x1f, 0x8b]) {
            extract_targz(archive_bytes, &stage)?;
        } else if archive_bytes.starts_with(b"PK\x03\x04") {
            let zip_file = stage.join("update.zip");
            std::fs::write(&zip_file, archive_bytes).map_err(|e| e.to_string())?;
            let out_dir = stage.join("unpacked");
            std::fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
            let st = std::process::Command::new("/usr/bin/ditto")
                .args(["-x", "-k"])
                .arg(&zip_file)
                .arg(&out_dir)
                .status()
                .map_err(|e| format!("could not unpack zip archive: {e}"))?;
            if !st.success() {
                return Err("could not unpack zip archive".into());
            }
        } else {
            // Treat as macOS disk image (.dmg): attach read-only, copy `.app` into stage, detach.
            let dmg_file = stage.join("update.dmg");
            let vol = stage.join("vol");
            std::fs::write(&dmg_file, archive_bytes).map_err(|e| e.to_string())?;
            std::fs::create_dir_all(&vol).map_err(|e| e.to_string())?;
            let attach = std::process::Command::new("/usr/bin/hdiutil")
                .args(["attach", "-nobrowse", "-readonly", "-mountpoint"])
                .arg(&vol)
                .arg(&dmg_file)
                .status()
                .map_err(|e| format!("could not mount dmg: {e}"))?;
            if !attach.success() {
                return Err("could not mount dmg update image".into());
            }
            let copied = (|| -> Result<(), String> {
                let src_app = find_staged_app(&vol).ok_or("no lattice-rune.app found inside dmg")?;
                let dst_app = stage.join(name);
                let cp = std::process::Command::new("/bin/cp")
                    .arg("-R")
                    .arg(&src_app)
                    .arg(&dst_app)
                    .status()
                    .map_err(|e| format!("could not copy app from dmg: {e}"))?;
                if !cp.success() {
                    return Err("could not copy app from dmg".into());
                }
                Ok(())
            })();
            let _ = std::process::Command::new("/usr/bin/hdiutil").args(["detach", "-force"]).arg(&vol).status();
            copied?;
        }
        let staged_app = find_staged_app(&stage).ok_or("the update archive did not contain a valid lattice-rune.app bundle")?;
        let had_old = app_path.exists();
        if had_old {
            std::fs::rename(app_path, &backup).map_err(|e| format!("could not move old bundle aside: {e}"))?;
        }
        if let Err(e) = std::fs::rename(&staged_app, app_path) {
            if had_old {
                let _ = std::fs::rename(&backup, app_path);
            }
            return Err(format!("could not move new bundle into place: {e}"));
        }
        if had_old {
            let _ = std::fs::remove_dir_all(&backup);
        }
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&stage);
    work
}

/// Installs verified update bytes for `flavor` (`AppImage` or `MacApp`).
#[cfg(not(target_arch = "wasm32"))]
pub fn install_flavor(flavor: &Flavor, bytes: &[u8]) -> Result<(), String> {
    match flavor {
        Flavor::AppImage(at) => install(at, bytes),
        Flavor::MacApp(app) => install_mac_app(app, bytes),
        Flavor::ReleasePage => Err("this copy cannot self-update".into()),
    }
}

#[cfg(unix)]
unsafe extern "C" {
    // the C library std already links, declared here to save a dependency
    fn close(fd: i32) -> i32;
}

/// Starts `target` once this process is gone, and answers at once. The
/// waiter does not stand in this process's folder or hold what it has
/// open: inside an AppImage both belong to the old image's mount, and a
/// waiter that kept them would keep the old image mounted under the new app.
#[cfg(unix)]
fn restart_with_script(script: &str, target: &Path) -> std::io::Result<()> {
    use std::os::unix::process::CommandExt;
    let cwd = std::env::var_os("OWD").map(PathBuf::from).filter(|d| d.is_dir()).unwrap_or_else(|| PathBuf::from("/"));
    let mut cmd = std::process::Command::new("sh");
    // SAFETY: only close(2) runs between fork and exec, and close is async-signal-safe.
    unsafe {
        cmd.pre_exec(|| {
            for fd in 3..1024 {
                close(fd);
            }
            Ok(())
        });
    }
    cmd.current_dir(cwd)
        .arg("-c")
        .arg(script)
        .arg("lattice-rune-update-waiter")
        .arg(std::process::id().to_string())
        .arg(target)
        // the new copy is the real one: the old one's marks of being an AppImage would mislead it
        .env_remove("APPIMAGE")
        .env_remove("APPDIR")
        .env_remove("ARGV0")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
}

#[cfg(unix)]
pub fn restart_after_exit(target: &Path) -> std::io::Result<()> {
    restart_with_script("while kill -0 \"$1\" 2>/dev/null; do sleep 0.2; done; exec \"$2\"", target)
}

/// Restarts the updated copy for `flavor` (`exec "$2"` for AppImage, `exec open -n "$2"` for macOS `.app`).
#[cfg(unix)]
pub fn restart_after_exit_flavor(flavor: &Flavor) -> std::io::Result<()> {
    match flavor {
        Flavor::AppImage(at) => restart_after_exit(at),
        Flavor::MacApp(app) => restart_with_script("while kill -0 \"$1\" 2>/dev/null; do sleep 0.2; done; exec open -n \"$2\"", app),
        Flavor::ReleasePage => Err(std::io::Error::other("this copy cannot restart itself")),
    }
}

#[cfg(not(unix))]
pub fn restart_after_exit(_: &Path) -> std::io::Result<()> {
    Err(std::io::Error::other("no AppImage here"))
}

#[cfg(not(unix))]
pub fn restart_after_exit_flavor(_: &Flavor) -> std::io::Result<()> {
    Err(std::io::Error::other("no self-update restart here"))
}

#[cfg(test)]
mod tests {
    use super::*;

    // a key made for this test alone, and a file signed with it by `tauri signer sign`
    const TEST_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEM3NEVDOTQyRkM2RkJCQkYKUldTL3UyLzhRc2xPeCtQOEpycjBmT1ZuVHFsdjY5T254NUk0WTg4cTIrUUtOTnovQ05xMkt4dkcK";
    const TEST_FILE: &[u8] = b"a small file that stands for an AppImage\n";
    const TEST_SIG: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVTL3UyLzhRc2xPeDBlSG5zdUNndzJRVWZMcVlrZEF1VnE2d2VOUFBEYWNIRHV0T2s4eHhXdjl2dEFEWkpHRXZRclZTc3dkM1k5UEhDMGZEM1kzUG1uZElrM1RLUGVhS3c4PQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk1MDUyNDE2CWZpbGU6YXBwLmJpbgozQW9VNFZxejdtbWVWT0hvS3RmcTN2Vy9XbUswUS9WOU1KbFlJWlVpSHBrSW1HS2M5Q0EvdWMvVUpMNFRRVkVXbDgraEZ1clNSazBDS0ZiVXVLclNEQT09Cg==";

    #[test]
    fn a_file_is_taken_only_with_its_own_signature_by_the_right_key() {
        assert_eq!(verify(TEST_FILE, TEST_SIG, TEST_KEY, None), Ok(()));
        let mut changed = TEST_FILE.to_vec();
        changed[3] ^= 1;
        assert!(verify(&changed, TEST_SIG, TEST_KEY, None).unwrap_err().contains("does not hold"));
        assert!(verify(TEST_FILE, TEST_SIG, PUBKEY, None).is_err(), "signed by another key than the releases'");
        assert!(verify(TEST_FILE, "not base64 !", TEST_KEY, None).is_err());
        assert!(verify(TEST_FILE, "", TEST_KEY, None).is_err());
        assert!(verify(TEST_FILE, TEST_KEY, TEST_KEY, None).is_err(), "a key is no signature");
        // the signature says which file it was made over: a good file under another's name is not taken
        assert_eq!(verify(TEST_FILE, TEST_SIG, TEST_KEY, Some("app.bin")), Ok(()));
        assert!(verify(TEST_FILE, TEST_SIG, TEST_KEY, Some("lattice-rune-9.9.9-x86_64.AppImage")).unwrap_err().contains("another file"));
        assert_eq!((signed_name("timestamp:1\tfile:a.AppImage"), signed_name("timestamp:1")), (Some("a.AppImage"), None));
    }

    #[test]
    fn the_releases_key_is_one_that_can_be_read() {
        assert!(minisign_verify::PublicKey::decode(&unbase64("the key", PUBKEY).unwrap()).is_ok());
    }

    #[test]
    fn only_a_later_version_is_newer() {
        assert!(newer("1.0.35", "1.0.34") && newer("v1.1.0", "1.0.99") && newer("2.0.0", "1.9.9"));
        assert!(!newer("1.0.34", "1.0.34") && !newer("1.0.33", "1.0.34"));
        assert!(newer("1.0.35", "1.0.35-rc.1") && !newer("1.0.35-rc.1", "1.0.35") && newer("1.0.36-rc.1", "1.0.35"));
        assert!(newer("1.0.35+build", "1.0.34"));
        assert!(!newer("", "1.0.34") && !newer("latest", "1.0.34") && !newer("1.0", "1.0.34") && !newer("1.0.0.1", "1.0.0"));
        assert!(!newer("1.0.35", "unknown"));
    }

    fn manifest(version: &str) -> String {
        format!(r#"{{"version":"{version}","notes":"- one\n- two","platforms":{{"linux-x86_64-appimage":{{"url":"https://github.com/nisfeb/lattice/releases/download/v{version}/{}","signature":"sig"}},"linux-x86_64":{{"url":"x","signature":"y"}}}}}}"#, file_name(version))
    }

    #[test]
    fn an_appimage_is_offered_its_file_and_another_copy_the_release_page() {
        let image = Flavor::AppImage("/a/lattice-rune.AppImage".into());
        let o = offer(&manifest("1.0.35"), "1.0.34", &image, "linux-x86_64", false).unwrap().unwrap();
        assert_eq!(o.version, "1.0.35");
        assert_eq!(o.file, Some((format!("https://github.com/nisfeb/lattice/releases/download/v1.0.35/{}", file_name("1.0.35")), "sig".to_owned(), Some(file_name("1.0.35")))));
        assert_eq!(offer_text(&o, "1.0.34"), "lattice-rune 1.0.35 is available. You have 1.0.34.\n- one\n- two");
        // a deb, or the program in a folder
        let o = offer(&manifest("1.0.35"), "1.0.34", &Flavor::ReleasePage, "linux-x86_64", false).unwrap().unwrap();
        assert_eq!(o.file, None);
        assert!(offer_text(&o, "1.0.34").ends_with("installed from the release page."));
        // a machine the release has no AppImage for
        assert_eq!(offer(&manifest("1.0.35"), "1.0.34", &image, "linux-aarch64", false).unwrap().unwrap().file, None);
        // an AppImage only when this program runs out of the mount the variables name
        let (inside, outside) = (Path::new("/tmp/.mount_x/usr/bin/lattice-rune"), Path::new("/usr/bin/lattice-rune"));
        assert_eq!(flavor(Some("/x/a.AppImage"), Some("/tmp/.mount_x"), Some(inside), false), Flavor::AppImage("/x/a.AppImage".into()));
        assert_eq!(flavor(Some("/x/term.AppImage"), Some("/tmp/.mount_term"), Some(outside), false), Flavor::ReleasePage, "started from another program's AppImage: that file is not this one's to replace");
        assert_eq!(flavor(Some("/x/a.AppImage"), None, Some(inside), false), Flavor::ReleasePage);
        assert_eq!((flavor(Some(""), Some("/m"), Some(inside), false), flavor(None, None, None, true)), (Flavor::ReleasePage, Flavor::ReleasePage));
        assert_eq!(flavor(Some("/x/a.AppImage"), None, None, true), Flavor::AppImage("/x/a.AppImage".into()));
    }

    #[test]
    fn what_is_not_newer_or_not_from_the_releases_is_not_offered() {
        let image = Flavor::AppImage("/a".into());
        assert_eq!(offer(&manifest("1.0.34"), "1.0.34", &image, "linux-x86_64", false), Ok(None));
        assert_eq!(offer(&manifest("1.0.3"), "1.0.34", &image, "linux-x86_64", false), Ok(None));
        assert_eq!(offer("{}", "1.0.34", &image, "linux-x86_64", false), Ok(None));
        assert!(offer("<html>", "1.0.34", &image, "linux-x86_64", false).is_err());
        // a file named somewhere else is not fetched: the release page is shown
        let elsewhere = manifest("1.0.35").replace("https://github.com/nisfeb/lattice/releases/download/", "https://example.com/");
        assert_eq!(offer(&elsewhere, "1.0.34", &image, "linux-x86_64", false).unwrap().unwrap().file, None);
        assert!(offer(&elsewhere, "1.0.34", &image, "linux-x86_64", true).unwrap().unwrap().file.is_some());
        // nor one whose address climbs out of the releases, or that is another version's file or another program's
        let good = format!("https://github.com/nisfeb/lattice/releases/download/v1.0.35/{}", file_name("1.0.35"));
        for bad in [format!("https://github.com/nisfeb/lattice/releases/download/../../../other/repo/releases/download/v1/{}", file_name("1.0.35")), format!("https://github.com/nisfeb/lattice/releases/download/v1.0.2/{}", file_name("1.0.2")), "https://github.com/nisfeb/lattice/releases/download/v1.0.35/lattice_1.0.35_amd64.AppImage".to_owned(), format!("{good}?x=1")] {
            assert_eq!(offer(&manifest("1.0.35").replace(&good, &bad), "1.0.34", &image, "linux-x86_64", false).unwrap().unwrap().file, None, "{bad}");
        }
    }

    #[test]
    fn long_notes_are_cut() {
        let o = Offer { version: "2.0.0".into(), notes: (1..=9).map(|i| format!("- {i}")).collect::<Vec<_>>().join("\n"), file: Some((String::new(), String::new(), None)) };
        let said = offer_text(&o, "1.0.0");
        assert!(said.contains("- 6\n\u{2026}") && !said.contains("- 7"));
    }

    #[cfg(unix)]
    #[test]
    fn the_new_file_takes_the_old_ones_place_whole_and_runnable() {
        use std::os::unix::fs::PermissionsExt;
        let d = std::env::temp_dir().join(format!("lattice-rune-update-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let at = d.join("lattice-rune.AppImage");
        std::fs::write(&at, b"old").unwrap();
        std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o700)).unwrap();
        install(&at, b"new and longer").unwrap();
        assert_eq!(std::fs::read(&at).unwrap(), b"new and longer");
        assert_eq!(std::fs::metadata(&at).unwrap().permissions().mode() & 0o777, 0o700);
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1, "nothing is left beside it");
        // a link left where the new file is written first is taken away, not written through
        let (elsewhere, planted) = (d.join("elsewhere"), d.join(".lattice-rune.AppImage.new"));
        std::fs::write(&elsewhere, b"not to be touched").unwrap();
        std::os::unix::fs::symlink(&elsewhere, &planted).unwrap();
        install(&at, b"newer").unwrap();
        assert_eq!((std::fs::read(&at).unwrap(), std::fs::read(&elsewhere).unwrap()), (b"newer".to_vec(), b"not to be touched".to_vec()));
        std::fs::remove_file(&elsewhere).unwrap();
        // a folder that is gone: said, and nothing left behind
        assert!(install(&d.join("no/such/place.AppImage"), b"x").is_err());
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// A file of a published release and its `.sig`, named by `LATTICE_RUNE_SIGNED_FILE` and
    /// `LATTICE_RUNE_SIGNED_SIG`, against the key built in: `cargo test -- --ignored live_a_published`.
    #[test]
    #[ignore]
    fn live_a_published_file_holds_against_the_releases_key() {
        let file = std::fs::read(std::env::var("LATTICE_RUNE_SIGNED_FILE").unwrap()).unwrap();
        let sig = std::fs::read_to_string(std::env::var("LATTICE_RUNE_SIGNED_SIG").unwrap()).unwrap();
        assert_eq!(verify(&file, &sig, PUBKEY, None), Ok(()));
        assert!(verify(&file[1..], &sig, PUBKEY, None).is_err());
    }

    #[test]
    fn this_machine_has_a_name() {
        let p = platform();
        assert!(p.starts_with("linux-") || p.starts_with("darwin-") || p.starts_with("windows-"), "{p}");
    }

    #[test]
    fn offer_derives_expected_filename_from_platform_arch() {
        let image = Flavor::AppImage("/a/lattice-rune.AppImage".into());
        let arm_manifest = r#"{"version":"2.0.0","notes":"","platforms":{"linux-aarch64-appimage":{"url":"https://github.com/nisfeb/lattice/releases/download/v2.0.0/lattice-rune-2.0.0-aarch64.AppImage","signature":"sig"}}}"#;
        let o = offer(arm_manifest, "1.0.0", &image, "linux-aarch64", false).unwrap().unwrap();
        assert_eq!(
            o.file,
            Some((
                "https://github.com/nisfeb/lattice/releases/download/v2.0.0/lattice-rune-2.0.0-aarch64.AppImage".to_owned(),
                "sig".to_owned(),
                Some("lattice-rune-2.0.0-aarch64.AppImage".to_owned()),
            ))
        );
        // Mismatched arch filename is rejected even when platform key matches.
        let wrong_arch = arm_manifest.replace("aarch64.AppImage", "x86_64.AppImage");
        assert_eq!(offer(&wrong_arch, "1.0.0", &image, "linux-aarch64", false).unwrap().unwrap().file, None);
    }

    /// Writes a minimal POSIX tar entry (regular file) into `tar`.
    fn tar_push_file(tar: &mut Vec<u8>, name: &str, mode: u32, body: &[u8]) {
        let mut hdr = [0u8; 512];
        hdr[..name.len()].copy_from_slice(name.as_bytes());
        let mode_s = format!("{mode:07o}\0");
        hdr[100..108].copy_from_slice(mode_s.as_bytes());
        hdr[108..116].copy_from_slice(b"0000000\0");
        hdr[116..124].copy_from_slice(b"0000000\0");
        let size_s = format!("{:011o}\0", body.len());
        hdr[124..136].copy_from_slice(size_s.as_bytes());
        hdr[136..148].copy_from_slice(b"00000000000\0");
        hdr[148..156].copy_from_slice(b"        ");
        hdr[156] = b'0';
        hdr[257..263].copy_from_slice(b"ustar\0");
        hdr[263..265].copy_from_slice(b"00");
        let csum: u32 = hdr.iter().map(|&b| b as u32).sum();
        let csum_s = format!("{csum:06o}\0 ");
        hdr[148..156].copy_from_slice(csum_s.as_bytes());
        tar.extend_from_slice(&hdr);
        tar.extend_from_slice(body);
        let pad = (512 - (body.len() % 512)) % 512;
        tar.resize(tar.len() + pad, 0);
    }

    fn make_targz(files: &[(&str, u32, &[u8])]) -> Vec<u8> {
        use std::io::Write;
        let mut tar = Vec::new();
        for &(name, mode, body) in files {
            tar_push_file(&mut tar, name, mode, body);
        }
        tar.resize(tar.len() + 1024, 0);
        let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        enc.write_all(&tar).unwrap();
        enc.finish().unwrap()
    }

    #[test]
    fn macos_app_bundle_detection_offer_and_atomic_install() {
        let exe = Path::new("/Applications/lattice-rune.app/Contents/MacOS/lattice-rune");
        assert_eq!(mac_app_bundle(exe), Some(PathBuf::from("/Applications/lattice-rune.app")));
        assert_eq!(mac_app_bundle(Path::new("/usr/local/bin/lattice-rune")), None);
        assert_eq!(flavor_for(None, None, Some(exe), false, true), Flavor::MacApp(PathBuf::from("/Applications/lattice-rune.app")));
        assert_eq!(flavor_for(None, None, Some(exe), false, false), Flavor::ReleasePage);

        let mac_flavor = Flavor::MacApp(PathBuf::from("/Applications/lattice-rune.app"));
        let mac_manifest = r#"{"version":"2.1.0","notes":"- mac fix","platforms":{"darwin-aarch64":{"url":"https://github.com/nisfeb/lattice/releases/download/v2.1.0/lattice-rune-2.1.0-macos-aarch64.app.tar.gz","signature":"sig"}}}"#;
        let o = offer(mac_manifest, "2.0.0", &mac_flavor, "darwin-aarch64", false).unwrap().unwrap();
        assert_eq!(
            o.file,
            Some((
                "https://github.com/nisfeb/lattice/releases/download/v2.1.0/lattice-rune-2.1.0-macos-aarch64.app.tar.gz".to_owned(),
                "sig".to_owned(),
                Some("lattice-rune-2.1.0-macos-aarch64.app.tar.gz".to_owned()),
            ))
        );

        // End-to-end atomic replacement of a staged `.app` bundle from a `.tar.gz` archive.
        let dir = std::env::temp_dir().join(format!("lattice-rune-mac-upd-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let app = dir.join("lattice-rune.app");
        std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        std::fs::write(app.join("Contents/Info.plist"), b"old-plist").unwrap();
        std::fs::write(app.join("Contents/MacOS/lattice-rune"), b"old-bin").unwrap();

        let archive = make_targz(&[
            ("lattice-rune.app/Contents/Info.plist", 0o644, b"new-plist-2.1.0"),
            ("lattice-rune.app/Contents/MacOS/lattice-rune", 0o755, b"new-bin-2.1.0"),
        ]);
        install_mac_app(&app, &archive).unwrap();
        assert_eq!(std::fs::read(app.join("Contents/Info.plist")).unwrap(), b"new-plist-2.1.0");
        assert_eq!(std::fs::read(app.join("Contents/MacOS/lattice-rune")).unwrap(), b"new-bin-2.1.0");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "staging and old backup dirs cleaned up");

        // Path traversal archive is refused and leaves the existing bundle untouched.
        let evil = make_targz(&[("../escape.txt", 0o644, b"bad")]);
        assert!(install_mac_app(&app, &evil).is_err());
        assert!(!dir.join("escape.txt").exists());
        assert_eq!(std::fs::read(app.join("Contents/MacOS/lattice-rune")).unwrap(), b"new-bin-2.1.0");

        let _ = std::fs::remove_dir_all(&dir);
    }
}

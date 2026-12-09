//! The theme's font, read from this computer's own files and handed to
//! Rune at launch, with one fault in a font's own tables put right on
//! the way. Some families ship slanted faces whose tables say "regular"
//! (Berkeley Mono's obliques do). fontconfig tells them apart by the
//! slant angle, so other apps draw the family rightly. Rune's font
//! library goes by the style flags alone, takes the upright and the
//! slanted face for the same face, and may draw everything slanted.

/// Where a table of a font file is: its `(offset, length)`, validated to lie within `font`.
fn table(font: &[u8], tag: &[u8; 4]) -> Option<(usize, usize)> {
    table_at(font, 0, tag)
}

/// Where a table of a font face starting at `face_off` is: its `(offset, length)`, validated to lie within `font`.
fn table_at(font: &[u8], face_off: usize, tag: &[u8; 4]) -> Option<(usize, usize)> {
    let n = u16::from_be_bytes(font.get(face_off.checked_add(4)?..face_off.checked_add(6)?)?.try_into().ok()?) as usize;
    let dir_base = face_off.checked_add(12)?;
    (0..n).find_map(|i| {
        let start = dir_base.checked_add(16usize.checked_mul(i)?)?;
        let end = start.checked_add(16)?;
        let rec = font.get(start..end)?;
        if &rec[..4] != tag {
            return None;
        }
        let off = u32::from_be_bytes(rec[8..12].try_into().ok()?) as usize;
        let len = u32::from_be_bytes(rec[12..16].try_into().ok()?) as usize;
        let table_end = off.checked_add(len)?;
        (table_end <= font.len()).then_some((off, len))
    })
}

/// Normalizes a family name for case- and spacing-insensitive comparison.
#[cfg_attr(not(any(target_os = "macos", target_os = "windows", test)), allow(dead_code))]
fn norm_family(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Parses family names (nameID 1 and 16) from a standalone `name` table slice.
#[cfg_attr(not(any(target_os = "macos", target_os = "windows", test)), allow(dead_code))]
fn parse_name_table_slice(name_tbl: &[u8], out: &mut Vec<String>) {
    if name_tbl.len() < 6 {
        return;
    }
    let count = u16::from_be_bytes([name_tbl[2], name_tbl[3]]) as usize;
    let storage_base = u16::from_be_bytes([name_tbl[4], name_tbl[5]]) as usize;
    let max_records = count.min(256);
    for i in 0..max_records {
        let Some(rec_start) = 6usize.checked_add(i * 12) else {
            break;
        };
        let Some(rec) = name_tbl.get(rec_start..rec_start + 12) else {
            break;
        };
        let platform_id = u16::from_be_bytes([rec[0], rec[1]]);
        let name_id = u16::from_be_bytes([rec[6], rec[7]]);
        // nameID 1 = Font Family, nameID 16 = Typographic (Preferred) Family.
        if !matches!(name_id, 1 | 16) {
            continue;
        }
        let str_len = u16::from_be_bytes([rec[8], rec[9]]) as usize;
        let str_off = u16::from_be_bytes([rec[10], rec[11]]) as usize;
        let Some(s_start) = storage_base.checked_add(str_off) else {
            continue;
        };
        let Some(s_end) = s_start.checked_add(str_len) else {
            continue;
        };
        let Some(raw) = name_tbl.get(s_start..s_end) else {
            continue;
        };
        let decoded = match platform_id {
            // Unicode (0) and Windows (3) store UTF-16BE.
            0 | 3 if raw.len() % 2 == 0 => {
                let units: Vec<u16> = raw.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
                String::from_utf16(&units).ok()
            }
            // Macintosh (1) stores single-byte MacRoman (ASCII subset matches UTF-8).
            1 => Some(raw.iter().map(|&b| b as char).collect()),
            _ => None,
        };
        if let Some(name) = decoded.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()) {
            out.push(name);
        }
    }
}

/// Extracts family names (nameID 1 and 16) from an OpenType/TrueType `name` table.
#[cfg(test)]
fn name_table_families(font: &[u8], face_off: usize, out: &mut Vec<String>) {
    let Some((off, len)) = table_at(font, face_off, b"name") else {
        return;
    };
    if let Some(slice) = font.get(off..off + len) {
        parse_name_table_slice(slice, out);
    }
}

/// Reads only the SFNT/TTC header, table directory, and `name` table (capped at 256 KiB)
/// from disk via `Seek`, avoiding reading multi-MB glyph tables for non-matching system fonts.
#[cfg(not(target_arch = "wasm32"))]
#[cfg_attr(not(any(target_os = "macos", target_os = "windows", test)), allow(dead_code))]
fn font_file_families(path: &std::path::Path) -> Vec<String> {
    use std::io::{Read, Seek, SeekFrom};
    const MAX_NAME_TABLE: usize = 256 * 1024;
    let Ok(mut f) = std::fs::File::open(path) else {
        return Vec::new();
    };
    let Ok(file_len) = f.metadata().map(|m| m.len()) else {
        return Vec::new();
    };
    let mut head = [0u8; 12];
    if f.read_exact(&mut head).is_err() {
        return Vec::new();
    }
    let mut face_offs: Vec<u64> = Vec::new();
    if &head[..4] == b"ttcf" {
        let count = (u32::from_be_bytes([head[8], head[9], head[10], head[11]]) as usize).min(64);
        let mut offs_buf = vec![0u8; count * 4];
        if f.read_exact(&mut offs_buf).is_ok() {
            for chunk in offs_buf.chunks_exact(4) {
                face_offs.push(u64::from(u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]])));
            }
        }
    } else if matches!(&head[..4], b"\x00\x01\x00\x00" | b"OTTO" | b"true") {
        face_offs.push(0);
    }
    let mut out = Vec::new();
    for face_off in face_offs {
        if f.seek(SeekFrom::Start(face_off)).is_err() {
            continue;
        }
        let mut sfnt = [0u8; 12];
        if f.read_exact(&mut sfnt).is_err() {
            continue;
        }
        let num_tables = (u16::from_be_bytes([sfnt[4], sfnt[5]]) as usize).min(512);
        let mut dir = vec![0u8; num_tables * 16];
        if f.read_exact(&mut dir).is_err() {
            continue;
        }
        for rec in dir.chunks_exact(16) {
            if &rec[..4] != b"name" {
                continue;
            }
            let off = u64::from(u32::from_be_bytes([rec[8], rec[9], rec[10], rec[11]]));
            let len = u32::from_be_bytes([rec[12], rec[13], rec[14], rec[15]]) as usize;
            if len < 6 || len > MAX_NAME_TABLE || off.saturating_add(len as u64) > file_len {
                break;
            }
            if f.seek(SeekFrom::Start(off)).is_ok() {
                let mut tbl = vec![0u8; len];
                if f.read_exact(&mut tbl).is_ok() {
                    parse_name_table_slice(&tbl, &mut out);
                }
            }
            break;
        }
    }
    out
}

/// Checks whether a font file on disk matches `family` by reading only its `name` table
/// (or filename stem as fallback when no `name` table is readable).
#[cfg(not(target_arch = "wasm32"))]
#[cfg_attr(not(any(target_os = "macos", target_os = "windows", test)), allow(dead_code))]
fn font_file_matches_family(path: &std::path::Path, family: &str) -> bool {
    let want_norm = norm_family(family);
    if want_norm.is_empty() {
        return false;
    }
    let names = font_file_families(path);
    if !names.is_empty() {
        return names.iter().any(|n| n.eq_ignore_ascii_case(family) || norm_family(n) == want_norm);
    }
    let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
        return false;
    };
    let stem_norm = norm_family(stem);
    stem_norm == want_norm || stem_norm.starts_with(&want_norm)
}

/// Extracts all family names declared inside a font file (single SFNT face or TTC collection).
#[cfg(test)]
pub fn font_families(font: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    if font.get(..4) == Some(b"ttcf") {
        let Some(hdr) = font.get(8..12) else {
            return out;
        };
        let count = (u32::from_be_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]) as usize).min(64);
        for i in 0..count {
            let Some(off_bytes) = font.get(12 + i * 4..16 + i * 4) else {
                break;
            };
            let face_off = u32::from_be_bytes([off_bytes[0], off_bytes[1], off_bytes[2], off_bytes[3]]) as usize;
            name_table_families(font, face_off, &mut out);
        }
    } else if matches!(font.get(..4), Some(b"\x00\x01\x00\x00" | b"OTTO" | b"true")) {
        name_table_families(font, 0, &mut out);
    }
    out
}

#[cfg(not(target_arch = "wasm32"))]
#[cfg_attr(not(any(target_os = "macos", target_os = "windows", test)), allow(dead_code))]
fn collect_font_files(dir: &std::path::Path, depth: usize, out: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_dir() {
            if depth > 0 {
                collect_font_files(&p, depth - 1, out);
            }
            continue;
        }
        if !ft.is_file() {
            continue;
        }
        let is_font_ext = p
            .extension()
            .and_then(|x| x.to_str())
            .is_some_and(|x| matches!(x.to_ascii_lowercase().as_str(), "ttf" | "otf" | "ttc" | "otc"));
        if is_font_ext {
            out.push(p);
        }
    }
}

/// Scans `dirs` (up to depth 2) for TrueType/OpenType font faces matching `family`,
/// reading up to 24 faces under 16 MiB and mending each one. Used directly on macOS
/// and Windows (where `fc-list` is absent) and tested on all platforms.
#[cfg(not(target_arch = "wasm32"))]
#[cfg_attr(not(any(target_os = "macos", target_os = "windows", test)), allow(dead_code))]
pub fn find_family_in_dirs(family: &str, dirs: &[std::path::PathBuf]) -> Vec<Vec<u8>> {
    if family.is_empty() || family.contains([':', ',', '\\', '\0']) {
        return Vec::new();
    }
    let mut files = Vec::new();
    for dir in dirs {
        if dir.is_dir() {
            collect_font_files(dir, 2, &mut files);
        }
    }
    files.sort();
    files.dedup();
    let mut out = Vec::new();
    for p in files {
        if out.len() >= 24 {
            break;
        }
        if !std::fs::metadata(&p).is_ok_and(|m| m.is_file() && m.len() < (16 << 20)) {
            continue;
        }
        // Inspect only the SFNT header + `name` table before reading the full file.
        if !font_file_matches_family(&p, family) {
            continue;
        }
        let Ok(mut bytes) = std::fs::read(&p) else {
            continue;
        };
        if bytes.len() >= (16 << 20) {
            continue;
        }
        mend(&mut bytes);
        out.push(bytes);
    }
    out
}

/// Marks a slanted face as slanted, when its tables do not: a face with a
/// slant angle whose style flags say neither italic nor oblique is given
/// the italic flag and loses the regular one. `true` when the file was
/// changed. A collection of faces in one file is left alone.
pub fn mend(font: &mut [u8]) -> bool {
    if font.get(..4) == Some(b"ttcf") {
        return false;
    }
    let (Some((os2, os2_len)), Some((post, post_len))) = (table(font, b"OS/2"), table(font, b"post")) else {
        return false;
    };
    if os2_len < 64 || post_len < 8 {
        return false;
    }
    let (Some(angle_start), Some(angle_end)) = (post.checked_add(4), post.checked_add(8)) else {
        return false;
    };
    let (Some(flags_start), Some(flags_end)) = (os2.checked_add(62), os2.checked_add(64)) else {
        return false;
    };
    let (Some(angle), Some(flags)) = (font.get(angle_start..angle_end), font.get(flags_start..flags_end)) else {
        return false;
    };
    let slanted = angle != [0, 0, 0, 0];
    let flags = u16::from_be_bytes([flags[0], flags[1]]);
    // bit 0 is italic, bit 9 oblique, bit 6 regular
    if !slanted || flags & 0x201 != 0 {
        return false;
    }
    font[flags_start..flags_end].copy_from_slice(&((flags | 1) & !0x40).to_be_bytes());
    // and the older flag beside it, in the head table
    if let Some((head, head_len)) = table(font, b"head")
        && head_len >= 46
        && let (Some(mac_start), Some(mac_end)) = (head.checked_add(44), head.checked_add(46))
        && mac_end <= font.len()
    {
        let was = u16::from_be_bytes([font[mac_start], font[mac_start + 1]]);
        font[mac_start..mac_end].copy_from_slice(&(was | 2).to_be_bytes());
    }
    true
}

/// The files of a family installed on this computer, each read and mended.
/// On Linux this asks `fc-list`; on macOS and Windows it scans the OS font
/// directories directly and matches TrueType/OpenType `name` tables.
#[cfg(not(target_arch = "wasm32"))]
pub fn of_family(family: &str) -> Vec<Vec<u8>> {
    // Reject fontconfig pattern syntax marks while allowing hyphens in family names.
    if family.is_empty() || family.contains([':', ',', '\\', '\0']) {
        return Vec::new();
    }
    #[cfg(target_os = "macos")]
    {
        let mut dirs = vec![
            std::path::PathBuf::from("/System/Library/Fonts"),
            std::path::PathBuf::from("/Library/Fonts"),
        ];
        if let Some(home) = crate::api::home_dir() {
            dirs.push(home.join("Library/Fonts"));
        }
        return find_family_in_dirs(family, &dirs);
    }
    #[cfg(target_os = "windows")]
    {
        let mut dirs = Vec::new();
        if let Some(win) = std::env::var_os("WINDIR").or_else(|| std::env::var_os("SystemRoot")) {
            dirs.push(std::path::PathBuf::from(win).join("Fonts"));
        } else {
            dirs.push(std::path::PathBuf::from("C:\\Windows\\Fonts"));
        }
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            dirs.push(std::path::PathBuf::from(local).join("Microsoft\\Windows\\Fonts"));
        }
        return find_family_in_dirs(family, &dirs);
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let Ok(out) = std::process::Command::new("fc-list")
            .arg("--format=%{file}\n")
            .arg(format!(":family={family}"))
            .output()
        else {
            return Vec::new();
        };
        let mut paths: Vec<String> = String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(str::to_owned)
            .collect();
        paths.sort();
        paths.dedup();
        // a family is a handful of faces: more than that, or a very large file, is not a text family to load whole
        paths
            .into_iter()
            .take(24)
            .filter(|p| std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() < (16 << 20)))
            .filter_map(|p| std::fs::read(p).ok())
            .filter(|b| b.len() < (16 << 20))
            .map(|mut b| {
                mend(&mut b);
                b
            })
            .collect()
    }
}

/// Lowercase hex SHA-256 digest of `data`, delegating to `api::sha256_hex`.
pub fn sha256_hex(data: &[u8]) -> String {
    crate::api::sha256_hex(data)
}

/// Where the fonts fetched from a ship are kept: beside the app's own
/// files, one for each face, named by its id. A face is the same file on
/// every ship, so they are not kept apart by ship.
#[cfg(not(target_arch = "wasm32"))]
pub fn kept_dir() -> Option<std::path::PathBuf> {
    Some(crate::api::config_dir()?.join("fonts"))
}

/// Whether these bytes are the face of this id: Talon names a font's
/// file by its sha256, and a file that is not its name is not taken.
/// Verified identically on every platform using pure-Rust SHA-256.
pub fn is_face(id: &str, bytes: &[u8]) -> bool {
    if id.len() != 64 || bytes.len() < 12 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return false;
    }
    sha256_hex(bytes).eq_ignore_ascii_case(id)
}

#[cfg(not(target_arch = "wasm32"))]
fn face_path(dir: &std::path::Path, id: &str) -> std::path::PathBuf {
    dir.join(format!("{id}.font"))
}

/// The faces kept in `dir` among these ids, each checked against its
/// id and mended, for Rune at launch.
#[cfg(not(target_arch = "wasm32"))]
pub fn kept_at(dir: &std::path::Path, ids: &[String]) -> Vec<Vec<u8>> {
    ids.iter()
        .filter_map(|id| std::fs::read(face_path(dir, id)).ok().filter(|b| is_face(id, b)))
        .map(|mut b| {
            mend(&mut b);
            b
        })
        .collect()
}

/// The ids among these with no file kept in `dir`.
#[cfg(not(target_arch = "wasm32"))]
pub fn missing_at(dir: &std::path::Path, ids: &[String]) -> Vec<String> {
    ids.iter().filter(|id| !face_path(dir, id).is_file()).cloned().collect()
}

/// Keeps a face fetched from a ship, when it is the file its id says.
#[cfg(not(target_arch = "wasm32"))]
pub fn keep_at(dir: &std::path::Path, id: &str, bytes: &[u8]) -> Result<(), String> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    if !is_face(id, bytes) {
        return Err("not the file its name says".into());
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let (tmp, to) = (dir.join(format!("{id}.{}.{n}.part", std::process::id())), face_path(dir, id));
    if let Err(e) = std::fs::write(&tmp, bytes) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.to_string());
    }
    if let Err(e) = std::fs::rename(&tmp, &to) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A font file with only the three tables the mending reads, with these flags and this slant.
    fn font(flags: u16, mac: u16, angle: i32) -> Vec<u8> {
        let mut f = vec![0u8; 12 + 3 * 16];
        f[..4].copy_from_slice(b"OTTO");
        f[4..6].copy_from_slice(&3u16.to_be_bytes());
        for (i, (tag, len)) in [(b"OS/2", 96usize), (b"head", 54), (b"post", 32)].into_iter().enumerate() {
            let at = f.len();
            f[12 + 16 * i..16 + 16 * i].copy_from_slice(tag);
            f[20 + 16 * i..24 + 16 * i].copy_from_slice(&(at as u32).to_be_bytes());
            f[24 + 16 * i..28 + 16 * i].copy_from_slice(&(len as u32).to_be_bytes());
            f.resize(at + len, 0);
            match &tag[..] {
                b"OS/2" => f[at + 62..at + 64].copy_from_slice(&flags.to_be_bytes()),
                b"head" => f[at + 44..at + 46].copy_from_slice(&mac.to_be_bytes()),
                _ => f[at + 4..at + 8].copy_from_slice(&angle.to_be_bytes()),
            }
        }
        f
    }

    fn flags(f: &[u8]) -> (u16, u16) {
        let ((o, _), (h, _)) = (table(f, b"OS/2").unwrap(), table(f, b"head").unwrap());
        (u16::from_be_bytes([f[o + 62], f[o + 63]]), u16::from_be_bytes([f[h + 44], f[h + 45]]))
    }

    #[test]
    fn a_slanted_face_that_says_regular_is_marked_italic() {
        // as Berkeley Mono's oblique is: regular and "use typo metrics" set, a slant of 16 degrees
        let mut f = font(0b1100_0000, 0, -16 << 16);
        assert!(mend(&mut f));
        assert_eq!(flags(&f), (0b1000_0001, 2), "italic on, regular off, the rest kept");
        assert!(!mend(&mut f), "once");
    }

    #[test]
    fn a_face_that_is_right_is_left_alone() {
        for (fl, angle) in [(0b1100_0000u16, 0), (0b1010_0000, 0), (0b1000_0001, -12 << 16), (0b10_1000_0000, -12 << 16)] {
            let mut f = font(fl, 0, angle);
            let was = f.clone();
            assert!(!mend(&mut f) && f == was, "{fl:b} {angle}");
        }
        // a collection of faces, and what is no font at all
        let mut ttc = font(0b1100_0000, 0, -16 << 16);
        ttc[..4].copy_from_slice(b"ttcf");
        assert!(!mend(&mut ttc));
        assert!(!mend(&mut [0u8; 3]) && !mend(&mut []));
        let mut short = font(0b1100_0000, 0, -16 << 16);
        short.truncate(70);
        assert!(!mend(&mut short), "a file cut short is not read past its end");
        // A table directory claiming an OS/2 length shorter than 64 bytes must not patch adjacent bytes.
        let mut short_os2 = font(0b1100_0000, 0, -16 << 16);
        short_os2[24..28].copy_from_slice(&32u32.to_be_bytes());
        let before = short_os2.clone();
        assert!(!mend(&mut short_os2) && short_os2 == before);
        // Overflowing table offset near u32::MAX must not panic or patch.
        let mut huge_off = font(0b1100_0000, 0, -16 << 16);
        huge_off[20..24].copy_from_slice(&(u32::MAX - 4).to_be_bytes());
        assert!(!mend(&mut huge_off));
    }

    #[test]
    fn a_fetched_face_is_kept_only_when_it_is_its_name() {
        let dir = std::env::temp_dir().join(format!("lattice-rune-fonts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let bytes = font(0x40, 0, 0);
        let id = sha256_hex(&bytes);
        #[cfg(unix)]
        {
            let ring_id: String = ring::digest::digest(&ring::digest::SHA256, &bytes).as_ref().iter().map(|b| format!("{b:02x}")).collect();
            assert_eq!(id, ring_id);
        }
        let other = "0".repeat(64);
        assert_eq!(missing_at(&dir, &[id.clone(), other.clone()]), [id.clone(), other.clone()]);
        assert!(keep_at(&dir, &other, &bytes).is_err(), "bytes under another name are refused");
        keep_at(&dir, &id, &bytes).unwrap();
        assert_eq!(missing_at(&dir, &[id.clone(), other.clone()]), [other.clone()]);
        assert_eq!(kept_at(&dir, &[id.clone(), other.clone()]), [bytes.clone()]);
        // a kept file changed on disk is not handed to Rune
        std::fs::write(dir.join(format!("{id}.font")), b"something else entirely").unwrap();
        assert!(kept_at(&dir, &[id]).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pure_rust_sha256_matches_nist_vectors() {
        assert_eq!(sha256_hex(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        // 56-byte boundary triggers the two-block padding path.
        assert_eq!(
            sha256_hex(&[b'a'; 56]),
            "b35439a4ac6f0948b6d6f9e3c6af0f5f590ce20f1bde7090ef7970686ec6738a"
        );
        assert!(!is_face(&sha256_hex(b"short"), b"short"), "rejects buffers shorter than 12 bytes");
        assert!(is_face(&sha256_hex(b"twelve bytes!"), b"twelve bytes!"));
        assert!(!is_face(&"a".repeat(64), b"twelve bytes!"));
    }

    /// Builds a minimal SFNT font with a `name` table containing one family record
    /// (`platform_id = 3` for UTF-16BE Windows, `platform_id = 1` for MacRoman).
    fn font_with_name(family: &str, platform_id: u16, name_id: u16) -> Vec<u8> {
        let string_bytes: Vec<u8> = if platform_id == 3 {
            family.encode_utf16().flat_map(u16::to_be_bytes).collect()
        } else {
            family.as_bytes().to_vec()
        };
        let mut name_tbl = Vec::new();
        name_tbl.extend_from_slice(&0u16.to_be_bytes()); // format
        name_tbl.extend_from_slice(&1u16.to_be_bytes()); // count
        name_tbl.extend_from_slice(&18u16.to_be_bytes()); // stringOffset (6 + 12)
        name_tbl.extend_from_slice(&platform_id.to_be_bytes());
        name_tbl.extend_from_slice(&1u16.to_be_bytes()); // encodingID
        name_tbl.extend_from_slice(&0x0409u16.to_be_bytes()); // languageID
        name_tbl.extend_from_slice(&name_id.to_be_bytes());
        name_tbl.extend_from_slice(&(string_bytes.len() as u16).to_be_bytes());
        name_tbl.extend_from_slice(&0u16.to_be_bytes()); // offset in storage
        name_tbl.extend_from_slice(&string_bytes);

        let mut f = vec![0u8; 12 + 16];
        f[..4].copy_from_slice(b"\x00\x01\x00\x00");
        f[4..6].copy_from_slice(&1u16.to_be_bytes());
        let off = f.len() as u32;
        f[12..16].copy_from_slice(b"name");
        f[20..24].copy_from_slice(&off.to_be_bytes());
        f[24..28].copy_from_slice(&(name_tbl.len() as u32).to_be_bytes());
        f.extend_from_slice(&name_tbl);
        f
    }

    #[test]
    fn find_family_in_dirs_matches_name_tables_and_filename_fallback() {
        let dir = std::env::temp_dir().join(format!("lattice-rune-fontscan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        let f_win = font_with_name("Berkeley Mono", 3, 1);
        let f_mac = font_with_name("Berkeley Mono", 1, 16);
        let f_other = font_with_name("Inter", 3, 1);
        let f_fallback = font(0b1100_0000, 0, -16 << 16); // no `name` table, oblique flag needs mend
        std::fs::write(dir.join("a.otf"), &f_win).unwrap();
        std::fs::write(dir.join("sub/b.ttf"), &f_mac).unwrap();
        std::fs::write(dir.join("c.ttf"), &f_other).unwrap();
        std::fs::write(dir.join("BerkeleyMono-Oblique.otf"), &f_fallback).unwrap();
        std::fs::write(dir.join("readme.txt"), b"Berkeley Mono").unwrap();

        let found = find_family_in_dirs("Berkeley Mono", std::slice::from_ref(&dir));
        assert_eq!(found.len(), 3, "matched UTF-16BE name, MacRoman preferred name, and filename fallback, excluding Inter and txt");
        assert!(found.iter().any(|b| b == &f_win));
        assert!(found.iter().any(|b| b == &f_mac));
        // The oblique fallback face should have been mended.
        let mut expected_mended = f_fallback.clone();
        assert!(mend(&mut expected_mended));
        assert!(found.iter().any(|b| b == &expected_mended));

        let inter = find_family_in_dirs("Inter", std::slice::from_ref(&dir));
        assert_eq!(inter.len(), 1);
        assert!(find_family_in_dirs("Nonexistent Font", std::slice::from_ref(&dir)).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

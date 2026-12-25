//! Files from this machine turned into pages: which kind an extension
//! is, the name a path becomes, and reading a file or a folder of them.
//! The web client's rules (`ui-src/lattice/30-tree.js`, `70-upload.js`).

use std::path::Path;

/// One page to make: its name, its kind and its text.
#[derive(Debug, PartialEq)]
pub struct Item {
    pub name: String,
    pub kind: &'static str,
    pub body: String,
}

/// Where a file's bytes are: a path, or in a browser the number of a file `api::web` holds.
#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    #[cfg(not(target_arch = "wasm32"))]
    Path(std::path::PathBuf),
    #[cfg(target_arch = "wasm32")]
    Held(usize),
}

/// A file no page kind holds, which goes to the ship's S3 bucket. It is
/// never read whole. `name` is the page that will show it.
#[derive(Debug, Clone, PartialEq)]
pub struct Media {
    pub rel: String,
    pub name: String,
    pub size: u64,
    pub src: Source,
}

impl Media {
    pub fn leaf(&self) -> &str {
        self.rel.rsplit('/').next().unwrap_or(&self.rel)
    }
}

/// What a pick came to: the pages to make, the files for the S3 bucket, and the files left out with why.
#[derive(Debug, Default, PartialEq)]
pub struct Plan {
    pub items: Vec<Item>,
    pub media: Vec<Media>,
    pub skipped: Vec<String>,
}

/// The most files taken from one folder, and the largest file read.
const MAX_FILES: usize = 2000;
const MAX_BYTES: u64 = 4 * 1024 * 1024;

/// The page kind a file's extension makes. `None` is a file that is not
/// uploaded: never guessed.
pub fn ext_kind(ext: &str) -> Option<&'static str> {
    Some(match ext.to_ascii_lowercase().as_str() {
        "md" => "md",
        "gmi" => "gmi",
        "html" | "htm" => "html",
        "txt" | "text" => "text",
        "js" => "js",
        "css" => "css",
        "hoon" => "hoon",
        "tex" | "latex" => "tex",
        "fodt" => "fodt",
        "fods" => "fods",
        "geojson" => "geojson",
        "scad" => "scad",
        _ => return None,
    })
}

/// The page kind a file comes in as, by its name: a .csv and an .ods as a
/// spreadsheet page, an .odt as a document.
pub fn file_kind(rel: &str) -> Option<&'static str> {
    let (_, ext) = rel.rsplit_once('.')?;
    match ext.to_ascii_lowercase().as_str() {
        "csv" | "ods" => Some("fods"),
        "odt" => Some("fodt"),
        e => ext_kind(e),
    }
}

/// The page a file becomes: its path without the extension, each part
/// made a name a page can have, under `dir` when there is one.
pub fn page_name(rel: &str, dir: &str) -> Option<(String, &'static str)> {
    let kind = file_kind(rel)?;
    let (stem, _) = rel.rsplit_once('.')?;
    let under = if dir.is_empty() { stem.to_owned() } else { format!("{}/{stem}", dir.trim_matches('/')) };
    Some((crate::api::real_name(&under)?.name, kind))
}

fn why_not(rel: &str) -> String {
    format!("{rel} (not a name a page can have)")
}

/// Gives each file for the bucket the page it will have, under `dir`: its
/// path without the extension, and with the extension put back where
/// another file or a page the ship has (`names`) took that name. These
/// pages never write over one. Hidden files are passed over.
pub fn name_media(plan: &mut Plan, dir: &str, names: &[String]) {
    let mut used: std::collections::HashSet<String> = names.iter().cloned().chain(plan.items.iter().map(|i| i.name.clone())).collect();
    let mut found = std::mem::take(&mut plan.media);
    found.retain(|m| !m.rel.split('/').any(|p| p.starts_with('.')));
    if found.len() > MAX_FILES {
        found.truncate(MAX_FILES);
        plan.skipped.push(format!("everything after the first {MAX_FILES} files"));
    }
    for mut m in found {
        if m.size > crate::s3::MAX_BYTES {
            plan.skipped.push(format!("{} (larger than 500 MB)", m.rel));
            continue;
        }
        let ext = m.leaf().rsplit_once('.').map_or("", |p| p.1);
        let stem = m.rel.strip_suffix(ext).map_or(m.rel.as_str(), |s| s.trim_end_matches('.'));
        let under = if dir.is_empty() { stem.to_owned() } else { format!("{}/{stem}", dir.trim_matches('/')) };
        let Some(base) = crate::api::real_name(&under).map(|r| r.name) else {
            plan.skipped.push(why_not(&m.rel));
            continue;
        };
        let more = crate::api::real_name(ext).map_or("file".to_owned(), |r| r.name);
        m.name = std::iter::once(base.clone())
            .chain(std::iter::once(format!("{base}-{more}")))
            .chain((2..).map(|n| format!("{base}-{more}-{n}")))
            .find(|n| !used.contains(n))
            .expect("the numbers do not run out");
        used.insert(m.name.clone());
        plan.media.push(m);
    }
}

enum ReadFail {
    TooLarge,
    NotFile,
    Io(std::io::Error),
}

fn read_bounded(path: &Path) -> Result<Vec<u8>, ReadFail> {
    use std::io::Read;
    // Check metadata before opening so a FIFO or device node is never opened.
    let m = std::fs::metadata(path).map_err(ReadFail::Io)?;
    if !m.is_file() {
        return Err(ReadFail::NotFile);
    }
    if m.len() > MAX_BYTES {
        return Err(ReadFail::TooLarge);
    }
    let f = std::fs::File::open(path).map_err(ReadFail::Io)?;
    let fm = f.metadata().map_err(ReadFail::Io)?;
    if !fm.is_file() {
        return Err(ReadFail::NotFile);
    }
    let mut out = Vec::with_capacity(fm.len().min(MAX_BYTES) as usize);
    f.take(MAX_BYTES + 1).read_to_end(&mut out).map_err(ReadFail::Io)?;
    if out.len() as u64 > MAX_BYTES {
        return Err(ReadFail::TooLarge);
    }
    Ok(out)
}

fn take_bytes(plan: &mut Plan, rel: &str, dir: &str, bytes: Vec<u8>) {
    let Some((name, kind)) = page_name(rel, dir) else {
        plan.skipped.push(why_not(rel));
        return;
    };
    if bytes.len() as u64 > MAX_BYTES {
        plan.skipped.push(format!("{rel} (larger than 4 MB)"));
        return;
    }
    let ext = rel.rsplit_once('.').map_or("", |p| p.1).to_ascii_lowercase();
    // a package is unpacked into the one flat document a page holds
    if ext == "odt" || ext == "ods" {
        match crate::odf::import(&bytes, &ext) {
            Ok(flat) => {
                if !flat.note.is_empty() {
                    plan.skipped.push(format!("{rel} came in, but {}", flat.note));
                }
                plan.items.push(Item { name, kind, body: flat.text });
            }
            Err(e) => plan.skipped.push(format!("{rel} ({e})")),
        }
        return;
    }
    let csv = ext == "csv";
    match String::from_utf8(bytes) {
        Ok(text) if csv => match crate::sheet::from_csv(&text) {
            Ok(body) => plan.items.push(Item { name, kind, body }),
            Err(e) => plan.skipped.push(format!("{rel} ({e})")),
        },
        Ok(body) => plan.items.push(Item { name, kind, body: if body.is_empty() { "\n".into() } else { body } }),
        Err(_) => plan.skipped.push(format!("{rel} (not text)")),
    }
}

/// Converts in-memory `(relative_name, bytes)` pairs (such as files picked via
/// `<input type="file">` in the browser) into an upload plan under `dir`.
#[cfg(any(target_arch = "wasm32", test))]
pub fn read_bytes_all(files: &[(String, Vec<u8>)], dir: &str) -> Plan {
    let mut plan = Plan::default();
    let mut hit = false;
    for (rel, bytes) in files {
        let leaf = rel.rsplit('/').next().unwrap_or(rel);
        if leaf.starts_with('.') {
            continue;
        }
        if plan.items.len() + plan.skipped.len() >= MAX_FILES {
            hit = true;
            break;
        }
        take_bytes(&mut plan, rel, dir, bytes.clone());
    }
    plan.items.sort_by(|a, b| a.name.cmp(&b.name));
    if hit {
        plan.skipped.push(format!("stopped at {MAX_FILES} files"));
    }
    plan
}

/// Reads one file into the plan. A file too large, or not text, is left out.
fn take(plan: &mut Plan, path: &Path, rel: &str, dir: &str) {
    #[cfg(not(target_arch = "wasm32"))]
    if file_kind(rel).is_none() {
        match std::fs::metadata(path) {
            Ok(m) if m.is_file() => plan.media.push(Media { rel: rel.to_owned(), name: String::new(), size: m.len(), src: Source::Path(path.to_owned()) }),
            Ok(_) => plan.skipped.push(format!("{rel} (not a regular file)")),
            Err(e) => plan.skipped.push(format!("{rel} ({e})")),
        }
        return;
    }
    if page_name(rel, dir).is_none() {
        plan.skipped.push(why_not(rel));
        return;
    }
    let bytes = match read_bounded(path) {
        Ok(b) => b,
        Err(ReadFail::TooLarge) => return plan.skipped.push(format!("{rel} (larger than 4 MB)")),
        Err(ReadFail::NotFile) => return plan.skipped.push(format!("{rel} (not a regular file)")),
        Err(ReadFail::Io(e)) if e.kind() == std::io::ErrorKind::InvalidData => return plan.skipped.push(format!("{rel} (not text)")),
        Err(ReadFail::Io(e)) => return plan.skipped.push(format!("{rel} ({e})")),
    };
    take_bytes(plan, rel, dir, bytes);
}

fn read_limited(path: &Path, dir: &str, limit: usize) -> (Plan, bool) {
    let mut plan = Plan::default();
    let mut hit = false;
    let top = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if !path.is_dir() {
        if limit == 0 {
            return (plan, true);
        }
        take(&mut plan, path, &top, dir);
        return (plan, false);
    }
    let mut stack = vec![(path.to_path_buf(), top)];
    'walk: while let Some((at, rel)) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&at) else { continue };
        let mut entries: Vec<_> = entries.flatten().collect();
        entries.sort_by_key(std::fs::DirEntry::file_name);
        for e in entries {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let rel = format!("{rel}/{name}");
            // a link is not followed: a loop would never end
            match e.file_type() {
                Ok(t) if t.is_dir() => stack.push((e.path(), rel)),
                Ok(t) if t.is_file() => {
                    if plan.items.len() + plan.media.len() + plan.skipped.len() >= limit {
                        hit = true;
                        break 'walk;
                    }
                    take(&mut plan, &e.path(), &rel, dir);
                }
                _ => {}
            }
        }
    }
    plan.items.sort_by(|a, b| a.name.cmp(&b.name));
    (plan, hit)
}

/// The pages a picked file or folder makes, under `dir`. A folder keeps
/// its own name as the first part, as a dropped folder does on the web.
/// Hidden files and folders are passed over.
#[cfg(test)]
pub fn read(path: &Path, dir: &str) -> Plan {
    let (mut plan, hit) = read_limited(path, dir, MAX_FILES);
    if hit {
        plan.skipped.push(format!("everything after the first {MAX_FILES} files"));
    }
    plan
}

/// The file name a page is downloaded under: its last name and its
/// kind as an extension, as the web client names it. A memory is Markdown.
pub fn download_name(page: &str, kind: &str, memory: bool) -> String {
    let trimmed = page.trim().trim_matches('/');
    let leaf = trimmed.rsplit('/').next().filter(|s| !s.is_empty()).unwrap_or("page");
    let ext = match (memory, kind) {
        (true, _) => "md",
        (_, "text") => "txt",
        (_, "") => "md",
        (_, k) => k,
    };
    format!("{leaf}.{ext}")
}

/// `read` for several picks at once, as a drop brings them.
pub fn read_all(paths: &[std::path::PathBuf], dir: &str) -> Plan {
    let mut all = Plan::default();
    for p in paths {
        let used = all.items.len() + all.media.len() + all.skipped.len();
        if used >= MAX_FILES {
            all.skipped.push(format!("everything after the first {MAX_FILES} files"));
            break;
        }
        let (Plan { items, media, skipped }, hit) = read_limited(p, dir, MAX_FILES - used);
        // two files that come to one name: the first is the page, the second is said
        for i in items {
            if all.items.iter().any(|x| x.name == i.name) {
                all.skipped.push(format!("{} (a second file for that page)", i.name));
            } else {
                all.items.push(i);
            }
        }
        all.media.extend(media);
        all.skipped.extend(skipped);
        if hit {
            all.skipped.push(format!("everything after the first {MAX_FILES} files"));
            break;
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_files_extension_says_its_kind_and_its_path_its_name() {
        assert_eq!(ext_kind("MD"), Some("md"));
        assert_eq!(ext_kind("htm"), Some("html"));
        assert_eq!(ext_kind("png"), None);
        assert_eq!(page_name("Trip Notes/Day 1.md", ""), crate::api::real_name("Trip Notes/Day 1").map(|r| (r.name, "md")));
        assert_eq!(page_name("a.b.txt", "notes").map(|p| p.1), Some("text"));
        assert!(page_name("day.md", "notes/").unwrap().0.starts_with("notes/"));
        assert_eq!(page_name("no-extension", ""), None);
        assert_eq!(page_name("photo.png", ""), None);
        assert_eq!(download_name("notes/ideas/maps", "md", false), "maps.md");
        assert_eq!(download_name("readme", "text", false), "readme.txt");
        assert_eq!(download_name("places", "geojson", false), "places.geojson");
        assert_eq!(download_name("feedback/short-answers", "md", true), "short-answers.md");
        assert_eq!(download_name("odd", "", false), "odd.md");
        assert_eq!(page_name("Report.ODT", "").map(|p| p.1), Some("fodt"));
        assert_eq!(page_name("costs.ods", "").map(|p| p.1), Some("fods"));
        assert_eq!(page_name(".md", ""), None, "nothing left for a name");
    }

    #[test]
    fn a_folder_reads_as_its_text_files_and_says_what_it_left_out() {
        let root = std::env::temp_dir().join(format!("lattice-rune-upload-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let top = root.join("Trip");
        std::fs::create_dir_all(top.join("days")).unwrap();
        std::fs::create_dir_all(top.join(".git")).unwrap();
        std::fs::write(top.join("plan.md"), "# plan\n").unwrap();
        std::fs::write(top.join("days/one.txt"), "").unwrap();
        std::fs::write(top.join("days/map.geojson"), "{}").unwrap();
        std::fs::write(top.join("photo.png"), [0x89, 0x50, 0xff, 0xfe]).unwrap();
        std::fs::write(top.join("costs.csv"), "a,b\n").unwrap();
        std::fs::write(top.join("bad.md"), [0xff, 0xfe, 0x00]).unwrap();
        std::fs::write(top.join(".git/config.md"), "hidden\n").unwrap();
        let plan = read(&top, "inbox");
        let names: Vec<(&str, &str, &str)> = plan.items.iter().map(|i| (i.name.as_str(), i.kind, i.body.as_str())).collect();
        assert_eq!(names[1..], [("inbox/trip/days/map", "geojson", "{}"), ("inbox/trip/days/one", "text", "\n"), ("inbox/trip/plan", "md", "# plan\n")]);
        // the csv came in as a spreadsheet page
        assert_eq!((names[0].0, names[0].1), ("inbox/trip/costs", "fods"));
        assert_eq!(crate::sheet::parse(names[0].2)[0].rows, vec![vec!["a", "b"]]);
        let mut skipped = plan.skipped.clone();
        skipped.sort();
        assert_eq!(skipped, ["Trip/bad.md (not text)"]);
        assert_eq!(plan.media, [Media { rel: "Trip/photo.png".into(), name: String::new(), size: 4, src: Source::Path(top.join("photo.png")) }]);
        // a file called .odt that is no package says why and makes nothing
        std::fs::write(top.join("fake.odt"), "not a zip").unwrap();
        let fake = read(&top.join("fake.odt"), "");
        assert!(fake.items.is_empty());
        assert_eq!(fake.skipped, ["fake.odt (this is not a zip file)"]);
        // one file, with no folder to go under
        let one = read(&top.join("plan.md"), "");
        assert_eq!(one.items, [Item { name: "plan".into(), kind: "md", body: "# plan\n".into() }]);
        // several at once, and two that come to the same page
        let many = read_all(&[top.join("plan.md"), top.join("days"), top.join("plan.md")], "");
        let names: Vec<&str> = many.items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["plan", "days/map", "days/one"]);
        assert_eq!(many.skipped, ["plan (a second file for that page)"]);
        // a path that is not there says so and makes nothing
        let none = read(&top.join("gone.md"), "");
        assert!(none.items.is_empty() && none.skipped.len() == 1);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn download_name_guards_empty_and_trailing_slash_and_read_preserves_io_errors() {
        assert_eq!(download_name("", "md", false), "page.md");
        assert_eq!(download_name("/", "text", false), "page.txt");
        assert_eq!(download_name("notes/", "md", false), "notes.md");

        let root = std::env::temp_dir().join(format!("lattice-rune-upload-err-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let missing = read(&root.join("missing.md"), "");
        assert!(missing.items.is_empty());
        assert_eq!(missing.skipped.len(), 1);
        assert!(!missing.skipped[0].contains("(not text)"), "missing file should report I/O error, not (not text): {:?}", missing.skipped);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_file_for_the_bucket_never_takes_the_name_of_another_page() {
        let media = |rel: &str, size: u64| Media { rel: rel.into(), name: String::new(), size, src: Source::Path(rel.into()) };
        let mut plan = Plan {
            items: vec![Item { name: "in/day".into(), kind: "md", body: "x".into() }],
            media: vec![
                media("day.png", 1),
                media("My Song.MP3", 1),
                media("My Song.wav", 1),
                media("My Song.mp3", 1),
                media("day.png", 1),
                media("README", 1),
                media(".DS_Store", 1),
                media("Trip/.git/x.png", 1),
                media("film.mov", crate::s3::MAX_BYTES + 1),
                media("\u{65e5}.png", 1),
            ],
            skipped: Vec::new(),
        };
        name_media(&mut plan, "in", &["in/my-song".into()]);
        let names: Vec<&str> = plan.media.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names[..6], ["in/day-png", "in/my-song-mp3", "in/my-song-wav", "in/my-song-mp3-2", "in/day-png-2", "in/readme"]);
        assert_eq!(plan.skipped[0], "film.mov (larger than 500 MB)");
    }

    #[test]
    fn phase5_read_bytes_all_handles_browser_picked_files() {
        let files = vec![
            ("note.md".to_owned(), b"# Hello\n".to_vec()),
            ("data.csv".to_owned(), b"a,b\n1,2\n".to_vec()),
            (".hidden.md".to_owned(), b"skip me".to_vec()),
            ("huge.md".to_owned(), vec![b'x'; (MAX_BYTES as usize) + 1]),
        ];
        let plan = read_bytes_all(&files, "inbox");
        let got: Vec<(&str, &str)> = plan.items.iter().map(|i| (i.name.as_str(), i.kind)).collect();
        assert_eq!(got, [("inbox/data", "fods"), ("inbox/note", "md")]);
        assert_eq!(plan.skipped.len(), 1);
        assert!(plan.skipped.iter().any(|s| s.contains("huge.md") && s.contains("larger than 4 MB")));
    }
}

//! A page as a PDF. Rune neither prints nor writes PDF, so the page as
//! the ship renders it is made into one sealed document and printed to a
//! file by a headless Chromium or Chrome, when one is installed.

#![cfg_attr(target_arch = "wasm32", allow(dead_code))]

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The largest document printed: past this it is not a page anyone prints.
const MAX_HTML: usize = 64 << 20;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Removes `<meta ...>` tags from `html` so embedded pages cannot inject refresh redirects or extra policies.
fn strip_meta(html: &str) -> String {
    let b = html.as_bytes();
    let mut out = String::with_capacity(html.len());
    let mut i = 0;
    while let Some(rel) = html[i..].find('<') {
        let lt = i + rel;
        let is_meta = b.get(lt + 1..lt + 5).is_some_and(|n| n.eq_ignore_ascii_case(b"meta"))
            && b.get(lt + 5).is_none_or(|c| c.is_ascii_whitespace() || *c == b'/' || *c == b'>');
        if !is_meta {
            out.push_str(&html[i..lt + 1]);
            i = lt + 1;
            continue;
        }
        out.push_str(&html[i..lt]);
        let mut j = lt + 5;
        let mut quote = 0u8;
        while j < b.len() {
            match (quote, b[j]) {
                (0, b'>') => {
                    j += 1;
                    break;
                }
                (0, b'"' | b'\'') => quote = b[j],
                (q, c) if q == c => quote = 0,
                _ => {}
            }
            j += 1;
        }
        i = j;
    }
    out.push_str(&html[i..]);
    out
}

/// Converts a filesystem path into a `file://` URL with `%`, `#`, `?`, and spaces percent-encoded.
fn file_url(path: &Path) -> String {
    let raw = path.to_string_lossy();
    let mut out = String::with_capacity(raw.len() + 16);
    out.push_str("file://");
    #[cfg(windows)]
    let raw = {
        let s = raw.replace('\\', "/");
        if !s.starts_with('/') {
            out.push('/');
        }
        s
    };
    for ch in raw.chars() {
        match ch {
            '%' => out.push_str("%25"),
            '#' => out.push_str("%23"),
            '?' => out.push_str("%3F"),
            ' ' => out.push_str("%20"),
            _ => out.push(ch),
        }
    }
    out
}

fn kill_and_reap(child: &mut std::process::Child) {
    #[cfg(unix)]
    {
        let pid = child.id() as i32;
        if pid > 0 {
            unsafe extern "C" {
                fn kill(pid: i32, sig: i32) -> i32;
            }
            unsafe {
                kill(-pid, 9);
            }
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}

const PDF_CSP: &str = "<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; img-src data:; style-src 'unsafe-inline'; font-src data:\">";
const PDF_CSS: &str = "<style>\n@page { margin: 18mm 16mm; }\nbody { font: 11pt/1.5 system-ui, sans-serif; color: #111; max-width: 46em; margin: 0 auto; }\nh1, h2, h3 { line-height: 1.2; break-after: avoid; }\npre, code { font: 9.5pt/1.4 ui-monospace, monospace; }\npre { background: #f4f4f4; padding: 8pt; border-radius: 4pt; white-space: pre-wrap; overflow-wrap: anywhere; break-inside: avoid; }\ntable { border-collapse: collapse; }\nth, td { border: 0.5pt solid #999; padding: 3pt 6pt; text-align: left; }\nimg { max-width: 100%; }\na { color: inherit; }\nblockquote { margin-left: 0; padding-left: 10pt; border-left: 2pt solid #bbb; color: #444; }\n</style>";

/// The document that is printed. A policy comes first in it, so nothing
/// but the document is loaded: no script runs, and an image on another
/// site (which would learn the reader's address) or in the reader's own
/// files (which would be printed into a PDF they may share) is not
/// fetched. Only images carried in the page as `data:` show.
pub fn document(title: &str, html: &str) -> String {
    let body = strip_meta(html);
    format!(
        "<!doctype html>\n<html><head>{PDF_CSP}\n<meta charset=\"utf-8\"><title>{}</title>\n{PDF_CSS}</head>\n<body>\n{body}\n</body></html>\n",
        esc(title)
    )
}

/// Strips any leading `<!doctype ...>` declaration so `seal_or_document` can prepend
/// one canonical `<!doctype html>` followed immediately by `PDF_CSP` before any HTML
/// content, ensuring browsers always place the CSP `<meta>` inside `<head>` even when
/// the input contains `<header>`, `<!-- <head> -->`, or markup before `<head>`.
fn strip_leading_doctype(html: &str) -> &str {
    let trimmed = html.trim_start();
    if trimmed.as_bytes().get(..9).is_some_and(|h| h.eq_ignore_ascii_case(b"<!doctype"))
        && let Some(gt) = trimmed.find('>') {
            return trimmed[gt + 1..].trim_start();
        }
    trimmed
}

/// Seals a fragment or an already-complete HTML document (such as the ship's
/// `/apps/lattice/f/<name>` output) without nesting a second `<!doctype html>`.
pub fn seal_or_document(title: &str, html: &str) -> String {
    let clean = strip_meta(html);
    let low = clean.to_ascii_lowercase();
    if low.contains("<!doctype") || low.contains("<html") || low.contains("<head") || low.contains("<body") {
        let rest = strip_leading_doctype(&clean);
        return format!("<!doctype html>\n{PDF_CSP}\n<meta charset=\"utf-8\">\n<style>@page {{ margin: 18mm 16mm; }}</style>\n{rest}");
    }
    document(title, &clean)
}

/// Case-insensitively escapes `</style` inside inlined CSS so stylesheets cannot break
/// out of `<style>` blocks regardless of casing (`</Style`, `</sTyLe`, etc.).
fn escape_style_close(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut i = 0;
    let bytes = css.as_bytes();
    while i < bytes.len() {
        if i + 7 <= bytes.len() && bytes[i..i + 7].eq_ignore_ascii_case(b"</style") {
            out.push_str("<\\/");
            out.push_str(&css[i + 2..i + 7]);
            i += 7;
        } else {
            let ch = css[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

/// Sniffs a safe image MIME type from raw bytes for `data:` URI inlining.
fn sniff_image_mime(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        "image/png"
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "image/jpeg"
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        "image/gif"
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "image/webp"
    } else if bytes.starts_with(b"BM") {
        "image/bmp"
    } else if std::str::from_utf8(bytes).is_ok_and(|s| s.trim_start().starts_with("<svg") || s.contains("<svg")) {
        "image/svg+xml"
    } else {
        "application/octet-stream"
    }
}

/// Extracts the value of an HTML attribute `want` inside a single start tag.
fn attr_val(tag: &str, want: &str) -> Option<(usize, usize, String)> {
    let bytes = tag.as_bytes();
    let mut i = 1;
    while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'>' && bytes[i] != b'/' {
        i += 1;
    }
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b'/') {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] == b'>' {
            break;
        }
        let ns = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() && !matches!(bytes[i], b'=' | b'>' | b'/') {
            i += 1;
        }
        let name = &tag[ns..i];
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i < bytes.len() && bytes[i] == b'=' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            let (vs, ve) = if i < bytes.len() && matches!(bytes[i], b'"' | b'\'') {
                let q = bytes[i];
                i += 1;
                let s = i;
                while i < bytes.len() && bytes[i] != q {
                    i += 1;
                }
                let e = i;
                if i < bytes.len() {
                    i += 1;
                }
                (s, e)
            } else {
                let s = i;
                while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'>' {
                    i += 1;
                }
                (s, i)
            };
            if name.eq_ignore_ascii_case(want) {
                let val = tag[vs..ve].replace("&amp;", "&").replace("&quot;", "\"");
                return Some((vs, ve, val));
            }
        }
    }
    None
}

fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(n & 63) as usize] as char } else { '=' });
    }
    out
}

/// Inlines same-origin ship `<img>` sources as `data:` URIs and same-origin
/// `<link rel="stylesheet">` tags as `<style>` blocks so headless Chromium can
/// render them under `default-src 'none'; img-src data:; style-src 'unsafe-inline'`.
pub fn inline_assets(html: &str, mut fetch: impl FnMut(&str) -> Option<Vec<u8>>) -> String {
    const MAX_ASSET: usize = 4 << 20;
    const MAX_COUNT: usize = 24;
    let mut out = String::with_capacity(html.len());
    let mut i = 0;
    let mut fetched = 0usize;
    while let Some(rel) = html[i..].find('<') {
        let lt = i + rel;
        out.push_str(&html[i..lt]);
        let Some(end) = crate::odf::tag_end(html, lt) else {
            out.push_str(&html[lt..]);
            return out;
        };
        let tag = &html[lt..end];
        let tag_name = tag[1..].split(|c: char| c.is_ascii_whitespace() || c == '/' || c == '>').next().unwrap_or("");
        if fetched < MAX_COUNT && tag_name.eq_ignore_ascii_case("img") {
            if let Some((vs, ve, src)) = attr_val(tag, "src")
                && crate::md::ship_image_ok(&src)
            {
                fetched += 1;
                if let Some(bytes) = fetch(&src).filter(|b| !b.is_empty() && b.len() <= MAX_ASSET) {
                    let mime = sniff_image_mime(&bytes);
                    let b64 = encode_base64(&bytes);
                    out.push_str(&tag[..vs]);
                    out.push_str("data:");
                    out.push_str(mime);
                    out.push_str(";base64,");
                    out.push_str(&b64);
                    out.push_str(&tag[ve..]);
                    i = end;
                    continue;
                }
            }
        } else if fetched < MAX_COUNT && tag_name.eq_ignore_ascii_case("link") {
            let is_css = attr_val(tag, "rel").is_some_and(|(_, _, r)| r.split_ascii_whitespace().any(|t| t.eq_ignore_ascii_case("stylesheet")));
            if is_css
                && let Some((_, _, href)) = attr_val(tag, "href")
                && crate::md::ship_image_ok(&href)
            {
                fetched += 1;
                if let Some(bytes) = fetch(&href).filter(|b| !b.is_empty() && b.len() <= MAX_ASSET)
                    && let Ok(css) = String::from_utf8(bytes)
                {
                    let safe_css = escape_style_close(&css);
                    out.push_str("<style>\n");
                    out.push_str(&safe_css);
                    out.push_str("\n</style>");
                    i = end;
                    continue;
                }
            }
        }
        out.push_str(tag);
        i = end;
    }
    out.push_str(&html[i..]);
    out
}

/// Renders Markdown text into safe HTML for local PDF export (memories, remote pages,
/// or offline exports where the ship's `/apps/lattice/f/<name>` route does not apply).
pub fn markdown_html(src: &str) -> String {
    use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};
    let mut opts = Options::empty();
    opts.insert(Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS);
    let mut out = String::with_capacity(src.len() + 64);
    let mut in_head = false;
    for ev in Parser::new_ext(src, opts) {
        match ev {
            Event::Start(Tag::Paragraph) => out.push_str("<p>"),
            Event::End(TagEnd::Paragraph) => out.push_str("</p>\n"),
            Event::Start(Tag::Heading { level, .. }) => out.push_str(&format!("<h{}>", level as u8)),
            Event::End(TagEnd::Heading(level)) => out.push_str(&format!("</h{}>\n", level as u8)),
            Event::Start(Tag::BlockQuote(_)) => out.push_str("<blockquote>\n"),
            Event::End(TagEnd::BlockQuote(_)) => out.push_str("</blockquote>\n"),
            Event::Start(Tag::CodeBlock(kind)) => {
                let lang = match kind {
                    CodeBlockKind::Fenced(l) => l.split_whitespace().next().unwrap_or("").to_owned(),
                    CodeBlockKind::Indented => String::new(),
                };
                if lang.is_empty() {
                    out.push_str("<pre><code>");
                } else {
                    out.push_str(&format!("<pre><code class=\"language-{}\">", esc(&lang)));
                }
            }
            Event::End(TagEnd::CodeBlock) => out.push_str("</code></pre>\n"),
            Event::Start(Tag::List(None)) => out.push_str("<ul>\n"),
            Event::End(TagEnd::List(false)) => out.push_str("</ul>\n"),
            Event::Start(Tag::List(Some(start))) => {
                if start == 1 {
                    out.push_str("<ol>\n");
                } else {
                    out.push_str(&format!("<ol start=\"{start}\">\n"));
                }
            }
            Event::End(TagEnd::List(true)) => out.push_str("</ol>\n"),
            Event::Start(Tag::Item) => out.push_str("<li>"),
            Event::End(TagEnd::Item) => out.push_str("</li>\n"),
            Event::Start(Tag::Table(_)) => out.push_str("<table>\n"),
            Event::End(TagEnd::Table) => out.push_str("</table>\n"),
            Event::Start(Tag::TableHead) => {
                in_head = true;
                out.push_str("<thead><tr>");
            }
            Event::End(TagEnd::TableHead) => {
                in_head = false;
                out.push_str("</tr></thead>\n<tbody>\n");
            }
            Event::Start(Tag::TableRow) => out.push_str("<tr>"),
            Event::End(TagEnd::TableRow) => out.push_str("</tr>\n"),
            Event::Start(Tag::TableCell) => out.push_str(if in_head { "<th>" } else { "<td>" }),
            Event::End(TagEnd::TableCell) => out.push_str(if in_head { "</th>" } else { "</td>" }),
            Event::Start(Tag::Emphasis) => out.push_str("<em>"),
            Event::End(TagEnd::Emphasis) => out.push_str("</em>"),
            Event::Start(Tag::Strong) => out.push_str("<strong>"),
            Event::End(TagEnd::Strong) => out.push_str("</strong>"),
            Event::Start(Tag::Strikethrough) => out.push_str("<del>"),
            Event::End(TagEnd::Strikethrough) => out.push_str("</del>"),
            Event::Start(Tag::Link { dest_url, .. }) => out.push_str(&format!("<a href=\"{}\">", esc(&dest_url))),
            Event::End(TagEnd::Link) => out.push_str("</a>"),
            Event::Start(Tag::Image { dest_url, .. }) => out.push_str(&format!("<img src=\"{}\" alt=\"", esc(&dest_url))),
            Event::End(TagEnd::Image) => out.push_str("\">"),
            Event::Text(t) => out.push_str(&esc(&t)),
            Event::Code(t) => out.push_str(&format!("<code>{}</code>", esc(&t))),
            Event::SoftBreak => out.push('\n'),
            Event::HardBreak => out.push_str("<br>\n"),
            Event::Rule => out.push_str("<hr>\n"),
            Event::TaskListMarker(done) => out.push_str(if done { "<input type=\"checkbox\" checked disabled> " } else { "<input type=\"checkbox\" disabled> " }),
            _ => {}
        }
    }
    if out.contains("<tbody>\n") && !out.ends_with("</tbody>\n</table>\n") {
        out = out.replace("</table>\n", "</tbody>\n</table>\n");
    }
    out
}

/// A page with no rendering of its own, as its source.
pub fn source(body: &str) -> String {
    format!("<pre>{}</pre>", esc(body))
}

/// Standard relative paths for Chromium-based browsers under Windows install roots
/// (`ProgramFiles`, `ProgramFiles(x86)`, `LOCALAPPDATA`).
#[cfg_attr(not(any(target_os = "windows", test)), allow(dead_code))]
const WIN_BROWSER_RELS: &[&str] = &[
    "Google/Chrome/Application/chrome.exe",
    "Chromium/Application/chrome.exe",
    "BraveSoftware/Brave-Browser/Application/brave.exe",
    "Microsoft/Edge/Application/msedge.exe",
];

/// Searches Windows install base directories for a Chromium-based PDF-capable browser.
#[cfg_attr(not(any(target_os = "windows", test)), allow(dead_code))]
pub fn browser_in_windows_dirs(bases: &[PathBuf]) -> Option<PathBuf> {
    for base in bases {
        for rel in WIN_BROWSER_RELS {
            let mut cand = base.clone();
            for seg in rel.split('/') {
                cand.push(seg);
            }
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}

/// A browser that prints to PDF, found on the path or in standard macOS/Windows install locations.
pub fn browser() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("PATH") {
        let names: &[&str] = if cfg!(target_os = "windows") {
            &["chrome.exe", "chromium.exe", "msedge.exe", "brave.exe", "chrome", "chromium", "brave"]
        } else {
            &[
                "chromium",
                "chromium-browser",
                "google-chrome",
                "google-chrome-stable",
                "chrome",
                "brave",
                "brave-browser",
                "microsoft-edge",
                "microsoft-edge-stable",
            ]
        };
        if let Some(found) = names
            .iter()
            .find_map(|name| std::env::split_paths(&path).map(|d| d.join(name)).find(|p| p.is_file()))
        {
            return Some(found);
        }
    }
    #[cfg(target_os = "macos")]
    {
        const MAC_APPS: &[&str] = &[
            "Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
            "Applications/Chromium.app/Contents/MacOS/Chromium",
            "Applications/Brave Browser.app/Contents/MacOS/Brave Browser",
            "Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
        ];
        let home = crate::api::home_dir();
        for rel in MAC_APPS {
            let sys = PathBuf::from("/").join(rel);
            if sys.is_file() {
                return Some(sys);
            }
            if let Some(user) = home.as_ref().map(|h| h.join(rel))
                && user.is_file()
            {
                return Some(user);
            }
        }
    }
    #[cfg(target_os = "windows")]
    {
        let bases: Vec<PathBuf> = ["ProgramFiles", "PROGRAMFILES", "ProgramFiles(x86)", "PROGRAMFILES(X86)", "LOCALAPPDATA"]
            .into_iter()
            .filter_map(|k| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from))
            .collect();
        if let Some(found) = browser_in_windows_dirs(&bases) {
            return Some(found);
        }
    }
    None
}

/// Prints `html` to `out`. The document and the browser's profile go in a
/// folder of their own that is removed after, and the browser is given a
/// minute.
pub fn print(browser: &Path, html: &str, out: &Path) -> Result<(), String> {
    if html.len() > MAX_HTML {
        return Err("the page is too large to print".into());
    }
    let dir = crate::api::make_temp_dir("lattice-rune-pdf")?;
    let res = (|| {
        let page = dir.join("page.html");
        std::fs::write(&page, html).map_err(|e| e.to_string())?;
        let made = dir.join("page.pdf");
        let mut cmd = Command::new(browser);
        cmd.args([
            "--headless=new",
            "--disable-gpu",
            "--no-pdf-header-footer",
            "--no-first-run",
            "--disable-extensions",
            "--host-resolver-rules=MAP * ~NOTFOUND",
        ])
        .arg(format!("--user-data-dir={}", dir.join("profile").display()))
        .arg(format!("--print-to-pdf={}", made.display()))
        .arg(file_url(&page))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            cmd.process_group(0);
        }
        let mut child = cmd.spawn().map_err(|e| format!("the browser did not start: {e}"))?;
        let (err_tx, err_rx) = std::sync::mpsc::channel();
        if let Some(mut cerr) = child.stderr.take() {
            std::thread::spawn(move || {
                use std::io::Read;
                let mut v = Vec::new();
                let _ = cerr.by_ref().take(64 * 1024).read_to_end(&mut v);
                let _ = std::io::copy(&mut cerr, &mut std::io::sink());
                let _ = err_tx.send(v);
            });
        }
        let until = Instant::now() + Duration::from_secs(60);
        loop {
            match child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) if Instant::now() > until => {
                    kill_and_reap(&mut child);
                    return Err("the browser took more than a minute".into());
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(100)),
                Err(e) => {
                    kill_and_reap(&mut child);
                    return Err(e.to_string());
                }
            }
        }
        let stderr_note = || -> String {
            let bytes = err_rx.recv_timeout(Duration::from_millis(200)).unwrap_or_default();
            let msg = String::from_utf8_lossy(&bytes).trim().to_owned();
            if msg.is_empty() {
                String::new()
            } else {
                let clipped: String = msg.chars().take(400).collect();
                format!(": {clipped}")
            }
        };
        let pdf = std::fs::read(&made).map_err(|_| format!("the browser wrote no PDF{}", stderr_note()))?;
        if !pdf.starts_with(b"%PDF") {
            return Err(format!("the browser wrote no PDF{}", stderr_note()));
        }
        std::fs::write(out, pdf).map_err(|e| e.to_string())
    })();
    let _ = std::fs::remove_dir_all(&dir);
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_document_is_sealed_before_anything_in_it_is_read() {
        let d = document("A <b>title</b> & \"more\"", "<p>hello</p><img src=\"https://x.org/a.png\"><script>alert(1)</script>");
        let policy = d.find("Content-Security-Policy").unwrap();
        // the policy is ahead of the title, the style and the page: nothing is read before it
        assert!(policy < d.find("<title>").unwrap() && policy < d.find("<style>").unwrap() && policy < d.find("<p>hello</p>").unwrap());
        assert!(d.contains("default-src 'none'; img-src data:;"));
        assert!(d.contains("<title>A &lt;b&gt;title&lt;/b&gt; &amp; &quot;more&quot;</title>"));
        assert_eq!(source("a < b && c > \"d\""), "<pre>a &lt; b &amp;&amp; c &gt; &quot;d&quot;</pre>");
    }

    #[test]
    fn document_strips_body_meta_and_file_url_encodes_special_chars() {
        let d = document(
            "T",
            "<meta http-equiv=\"refresh\" content=\"0;url=https://evil.example\"><META name=\"x\" content=\"a>b\"><p>ok</p><meta-tag>keep</meta-tag>",
        );
        let body_start = d.find("<body>").unwrap();
        let body = &d[body_start..];
        assert!(!body.contains("refresh") && !body.contains("<META"), "{body}");
        assert!(body.contains("<p>ok</p><meta-tag>keep</meta-tag>"), "{body}");
        assert_eq!(file_url(Path::new("/tmp/a #1? 100%/page.html")), "file:///tmp/a%20%231%3F%20100%25/page.html");
    }

    #[cfg(unix)]
    #[test]
    fn print_surfaces_browser_stderr_and_passes_host_resolver_rules() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::current_exe().unwrap().parent().unwrap().join(format!("lattice-pdf-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let fake = dir.join("fake-chrome");
        std::fs::write(
            &fake,
            "#!/bin/sh\nfor a in \"$@\"; do\n  case \"$a\" in --host-resolver-rules=*) found=1 ;; esac\ndone\necho \"missing-pdf-reason found=${found:-0}\" >&2\nexit 1\n",
        )
        .unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        let out = dir.join("out.pdf");
        let err = print(&fake, "<p>x</p>", &out).unwrap_err();
        assert!(err.contains("missing-pdf-reason found=1"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn seal_or_document_and_inline_assets_handle_full_docs_and_ship_images() {
        let full = "<!doctype html><html><head><meta http-equiv=\"refresh\" content=\"0;url=https://x.org\"><title>T</title></head><body><img src=\"/apps/lattice/f/pic?data\"><img src=\"/apps/lattice/clip?url=https://evil.example\"><link rel=\"stylesheet\" href=\"/apps/lattice/style.css\"></body></html>";
        let inlined = inline_assets(full, |src| match src {
            "/apps/lattice/f/pic?data" => Some(b"\x89PNG\r\n\x1a\nPNGDATA".to_vec()),
            "/apps/lattice/style.css" => Some(b"body { color: #222; }".to_vec()),
            other => panic!("must not fetch unsafe URL: {other}"),
        });
        assert!(inlined.contains("data:image/png;base64,"), "{inlined}");
        assert!(inlined.contains("<style>\nbody { color: #222; }\n</style>"), "{inlined}");
        assert!(!inlined.contains("data:application/octet-stream"), "{inlined}");

        let sealed = seal_or_document("T", &inlined);
        assert_eq!(sealed.matches("<!doctype html>").count(), 1, "must not double-wrap full HTML docs: {sealed}");
        assert!(sealed.starts_with(&format!("<!doctype html>\n{PDF_CSP}")), "CSP must precede all document markup: {sealed}");
        assert!(!sealed.contains("refresh"));

        // Hostile markup trying to push CSP into <body> or a comment must still get CSP first.
        for hostile in [
            "<header>hi</header><script>alert(1)</script>",
            "<!-- <head> --><script>alert(1)</script>",
            "<img src=\"http://1.2.3.4/x\"><head></head>",
            "<!DOCTYPE HTML><header></header><script>x()</script>",
        ] {
            let s = seal_or_document("Hostile", hostile);
            let csp_pos = s.find(PDF_CSP).expect("CSP present");
            let body_pos = s.find("<header").or_else(|| s.find("<!--")).or_else(|| s.find("<img")).unwrap();
            assert!(csp_pos < body_pos, "CSP must come before hostile markup in: {s}");
        }
        // Multi-byte UTF-8 straddling byte 9 must never panic in strip_leading_doctype.
        let utf8_doc = seal_or_document("UTF-8", "<i>x\u{65e5}\u{672c}</i><body>hi</body>");
        assert!(utf8_doc.starts_with(&format!("<!doctype html>\n{PDF_CSP}")));
        assert!(utf8_doc.contains("<i>x\u{65e5}\u{672c}</i>"));

        // Case-insensitive </Style escaping and attempt-based MAX_COUNT cap.
        let mixed_css = inline_assets("<link rel=\"stylesheet\" href=\"/apps/lattice/a.css\">", |_| Some(b"</Style><script>x</script>".to_vec()));
        assert!(!mixed_css.contains("</Style>"), "mixed-case </Style must be escaped: {mixed_css}");
        let mut attempts = 0usize;
        let many_imgs: String = (0..40).map(|i| format!("<img src=\"/apps/lattice/miss{i}.png\">")).collect();
        let _ = inline_assets(&many_imgs, |_| {
            attempts += 1;
            None
        });
        assert_eq!(attempts, 24, "failed fetch attempts must count toward MAX_COUNT");

        let md = markdown_html("# Hi\n\n- [x] done\n");
        assert!(md.contains("<h1>Hi</h1>") && md.contains("checkbox"), "{md}");
    }

    #[test]
    fn windows_browser_install_path_discovery_finds_chrome_edge_brave_and_chromium() {
        let dir = std::env::temp_dir().join(format!("lattice-pdf-win-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let pf = dir.join("ProgramFiles");
        let pf86 = dir.join("ProgramFilesX86");
        let local = dir.join("LocalAppData");
        std::fs::create_dir_all(&pf).unwrap();
        std::fs::create_dir_all(&pf86).unwrap();
        std::fs::create_dir_all(&local).unwrap();

        assert_eq!(browser_in_windows_dirs(&[pf.clone(), pf86.clone(), local.clone()]), None);

        // Edge in ProgramFiles(x86) is discovered when Chrome is absent.
        let edge = pf86.join("Microsoft/Edge/Application/msedge.exe");
        std::fs::create_dir_all(edge.parent().unwrap()).unwrap();
        std::fs::write(&edge, b"").unwrap();
        assert_eq!(browser_in_windows_dirs(&[pf.clone(), pf86.clone(), local.clone()]), Some(edge.clone()));

        // Chrome in ProgramFiles takes precedence over Edge in ProgramFiles(x86).
        let chrome = pf.join("Google/Chrome/Application/chrome.exe");
        std::fs::create_dir_all(chrome.parent().unwrap()).unwrap();
        std::fs::write(&chrome, b"").unwrap();
        assert_eq!(browser_in_windows_dirs(&[pf.clone(), pf86.clone(), local.clone()]), Some(chrome));

        // User-local Brave in LOCALAPPDATA is found when system dirs are empty.
        let brave = local.join("BraveSoftware/Brave-Browser/Application/brave.exe");
        std::fs::create_dir_all(brave.parent().unwrap()).unwrap();
        std::fs::write(&brave, b"").unwrap();
        assert_eq!(browser_in_windows_dirs(std::slice::from_ref(&local)), Some(brave));

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// With a browser installed: a document prints, and what it points at outside is not fetched.
    #[test]
    #[ignore]
    fn real_print() {
        let b = browser().expect("a Chromium or Chrome on the path");
        let out = std::env::temp_dir().join(format!("lattice-rune-print-{}.pdf", std::process::id()));
        // LATTICE_PDF_PROBE=http://127.0.0.1:port: a server to point at, whose log must stay empty
        let probe = std::env::var("LATTICE_PDF_PROBE").unwrap_or_else(|_| "http://127.0.0.1:9".into());
        let body = format!("<h1>Print test</h1><p>One paragraph, with <code>code</code>.</p><table><tr><th>a</th><th>b</th></tr><tr><td>1</td><td>2</td></tr></table><img src=\"{probe}/image.png\"><link rel=\"stylesheet\" href=\"{probe}/style.css\"><script>fetch('{probe}/script')</script><script src=\"{probe}/script.js\"></script><iframe src=\"{probe}/frame\"></iframe><img src=\"file:///etc/hostname\">");
        let html = document("Print test", &body);
        print(&b, &html, &out).unwrap();
        let pdf = std::fs::read(&out).unwrap();
        println!("{} wrote {} bytes to {}", b.display(), pdf.len(), out.display());
        assert!(pdf.starts_with(b"%PDF") && pdf.len() > 1000);
        if std::env::var_os("LATTICE_KEEP_PDF").is_none() {
            std::fs::remove_file(&out).unwrap();
        }
    }
}

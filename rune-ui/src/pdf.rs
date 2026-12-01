//! A page as a PDF. Rune neither prints nor writes PDF, so the page as
//! the ship renders it is made into one sealed document and printed to a
//! file by a headless Chromium or Chrome, when one is installed.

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

/// The document that is printed. A policy comes first in it, so nothing
/// but the document is loaded: no script runs, and an image on another
/// site (which would learn the reader's address) or in the reader's own
/// files (which would be printed into a PDF they may share) is not
/// fetched. Only images carried in the page as `data:` show.
pub fn document(title: &str, html: &str) -> String {
    let body = strip_meta(html);
    format!(
        "<!doctype html>\n<html><head><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; img-src data:; style-src 'unsafe-inline'; font-src data:\">\n<meta charset=\"utf-8\"><title>{}</title>\n<style>\n@page {{ margin: 18mm 16mm; }}\nbody {{ font: 11pt/1.5 system-ui, sans-serif; color: #111; max-width: 46em; margin: 0 auto; }}\nh1, h2, h3 {{ line-height: 1.2; break-after: avoid; }}\npre, code {{ font: 9.5pt/1.4 ui-monospace, monospace; }}\npre {{ background: #f4f4f4; padding: 8pt; border-radius: 4pt; white-space: pre-wrap; overflow-wrap: anywhere; break-inside: avoid; }}\ntable {{ border-collapse: collapse; }}\nth, td {{ border: 0.5pt solid #999; padding: 3pt 6pt; text-align: left; }}\nimg {{ max-width: 100%; }}\na {{ color: inherit; }}\nblockquote {{ margin-left: 0; padding-left: 10pt; border-left: 2pt solid #bbb; color: #444; }}\n</style></head>\n<body>\n{body}\n</body></html>\n",
        esc(title)
    )
}

/// A page with no rendering of its own, as its source.
pub fn source(body: &str) -> String {
    format!("<pre>{}</pre>", esc(body))
}

/// A browser that prints to PDF, found on the path or in standard macOS app bundles.
pub fn browser() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("PATH") {
        if let Some(found) = ["chromium", "chromium-browser", "google-chrome", "google-chrome-stable", "chrome"]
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
        let home = std::env::var_os("HOME").map(PathBuf::from);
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

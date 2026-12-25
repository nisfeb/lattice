//! Files no page kind holds, sent to the ship's own S3 bucket (`%storage`)
//! and kept in lattice as a Markdown page that shows the file and links to
//! it. A port of `ui-src/lattice/69z-s3.js`: the same keys, the same
//! presigned PUT (AWS SigV4) and the same page. The bucket's secret stays in
//! this module: it is never shown, logged or put in an error.

use crate::upload::{Media, Source};
use serde_json::Value;

/// The largest file sent.
pub const MAX_BYTES: u64 = 500 * 1024 * 1024;

/// Where files go. It holds the secret, so it has no `Debug`.
#[derive(Clone)]
pub struct Bucket {
    endpoint: String,
    key_id: String,
    secret: String,
    name: String,
    region: String,
    public_base: String,
}

/// The bucket `%storage` names, from its credentials and its configuration
/// as eyre answers a scry of each. Nothing when any part is missing.
pub fn bucket(creds: &Value, config: &Value) -> Option<Bucket> {
    let inner = |v: &Value, part: &str| -> Value {
        v.get("storage-update").and_then(|u| u.get(part)).or_else(|| v.get(part)).unwrap_or(v).clone()
    };
    let (creds, config) = (inner(creds, "credentials"), inner(config, "configuration"));
    let at = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().trim().to_owned();
    let mut endpoint = at(&creds, "endpoint").trim_end_matches('/').to_owned();
    if endpoint.is_empty() {
        return None;
    }
    let low = endpoint.to_ascii_lowercase();
    if !(low.starts_with("http://") || low.starts_with("https://")) {
        endpoint = format!("https://{endpoint}");
    }
    let region = at(&config, "region");
    let b = Bucket {
        endpoint,
        key_id: at(&creds, "access-key-id"),
        secret: at(&creds, "secret-access-key"),
        name: at(&config, "current-bucket"),
        region: if region.is_empty() { "us-east-1".into() } else { region },
        public_base: at(&config, "public-url-base").trim_end_matches('/').to_owned(),
    };
    (!b.key_id.is_empty() && !b.secret.is_empty() && !b.name.is_empty()).then_some(b)
}

fn ext(rel: &str) -> String {
    let leaf = rel.rsplit('/').next().unwrap_or(rel);
    leaf.rsplit_once('.').filter(|(stem, _)| !stem.is_empty()).map_or(String::new(), |(_, e)| e.to_ascii_lowercase())
}

/// Whether a page can show the file itself, and not only a link to it.
pub fn shows(rel: &str) -> bool {
    matches!(
        ext(rel).as_str(),
        "mp3" | "wav" | "ogg" | "oga" | "opus" | "flac" | "m4a" | "aac" | "weba"
            | "mp4" | "m4v" | "webm" | "ogv" | "mov"
            | "png" | "jpg" | "jpeg" | "gif" | "webp" | "avif" | "bmp" | "ico" | "svg"
    )
}

fn mime(rel: &str) -> &'static str {
    match ext(rel).as_str() {
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" | "oga" => "audio/ogg",
        "opus" => "audio/opus",
        "flac" => "audio/flac",
        "m4a" => "audio/mp4",
        "aac" => "audio/aac",
        "weba" => "audio/webm",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "ogv" => "video/ogg",
        "mov" => "video/quicktime",
        "mkv" => "video/x-matroska",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        "svg" => "image/svg+xml",
        "pdf" => "application/pdf",
        "zip" => "application/zip",
        "gz" => "application/gzip",
        "tar" => "application/x-tar",
        "json" => "application/json",
        "xml" => "application/xml",
        _ => "application/octet-stream",
    }
}

fn hmac(key: &[u8], data: &[u8]) -> [u8; 32] {
    use crate::api::sha256;
    let mut pad = [0u8; 64];
    if key.len() > 64 {
        pad[..32].copy_from_slice(&sha256(key));
    } else {
        pad[..key.len()].copy_from_slice(key);
    }
    let inner = sha256(&[&pad.map(|b| b ^ 0x36)[..], data].concat());
    sha256(&[&pad.map(|b| b ^ 0x5c)[..], &inner].concat())
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

/// A request ready to send: its address holds the signature, so it is never shown.
struct Put {
    url: String,
    headers: Vec<(&'static str, &'static str)>,
    public_url: String,
}

/// A PUT of `key` signed for an hour from `now` (seconds since 1970).
fn presign(b: &Bucket, key: &str, mime: &'static str, now: u64) -> Put {
    use crate::api::enc;
    let key = key.split('/').map(enc).collect::<Vec<_>>().join("/");
    let base = format!("{}/{}/{key}", b.endpoint, enc(&b.name));
    // the host as every HTTP client sends it: lower case, with no port where it is the usual one
    let (scheme, rest) = base.split_once("://").unwrap_or(("https", &base));
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let host = host.to_ascii_lowercase();
    let host = host.strip_suffix(if scheme.eq_ignore_ascii_case("http") { ":80" } else { ":443" }).unwrap_or(&host);

    let secs = now % 86_400;
    let (y, m, d) = crate::sheet::civil_from_days((now / 86_400) as i64);
    let day = format!("{y:04}{m:02}{d:02}");
    let stamp = format!("{day}T{:02}{:02}{:02}Z", secs / 3600, secs / 60 % 60, secs % 60);

    let mut headers = vec![("content-type", mime)];
    // DigitalOcean Spaces has a file public only when it is asked for, and wants what is asked signed
    let spaces = host.contains("digitaloceanspaces.com");
    if spaces {
        headers.insert(0, ("cache-control", "public, max-age=3600"));
        headers.push(("x-amz-acl", "public-read"));
    }
    let mut signed: Vec<(&str, &str)> = vec![("host", host)];
    if spaces {
        signed.extend(headers.iter().copied());
    }
    signed.sort_unstable();
    let names = signed.iter().map(|h| h.0).collect::<Vec<_>>().join(";");
    let lines: String = signed.iter().map(|(n, v)| format!("{n}:{v}\n")).collect();
    let scope = format!("{day}/{}/s3/aws4_request", b.region);
    let query = format!(
        "X-Amz-Algorithm=AWS4-HMAC-SHA256&X-Amz-Credential={}&X-Amz-Date={stamp}&X-Amz-Expires=3600&X-Amz-SignedHeaders={}",
        enc(&format!("{}/{scope}", b.key_id)),
        enc(&names)
    );
    let asked = format!("PUT\n/{path}\n{query}\n{lines}\n{names}\nUNSIGNED-PAYLOAD");
    let to_sign = format!("AWS4-HMAC-SHA256\n{stamp}\n{scope}\n{}", hex(&crate::api::sha256(asked.as_bytes())));
    let mut k = hmac(format!("AWS4{}", b.secret).as_bytes(), day.as_bytes());
    for part in [b.region.as_str(), "s3", "aws4_request", &to_sign] {
        k = hmac(&k, part.as_bytes());
    }
    Put {
        public_url: if b.public_base.is_empty() { base.clone() } else { format!("{}/{key}", b.public_base) },
        url: format!("{base}?{query}&X-Amz-Signature={}", hex(&k)),
        headers,
    }
}

/// How long a file of this size may take: 100 KB a second at the slowest, two minutes at least, and always inside the signature's hour.
fn timeout_secs(size: u64) -> u64 {
    size.div_ceil(100 * 1024).clamp(120, 3500)
}

/// What an answer that is not a yes means. The bucket's own words are not repeated.
fn refusal(status: u16, said: &str) -> String {
    let said = said.to_ascii_lowercase();
    if status == 413 || ["quota", "limit", "too large"].iter().any(|w| said.contains(w)) {
        format!("the S3 bucket is full or the file is too large for it, HTTP {status}")
    } else if status == 401 || status == 403 {
        format!("the S3 bucket refused it, HTTP {status}")
    } else {
        format!("the S3 bucket answered HTTP {status}")
    }
}

/// Sends one file to the bucket and gives the page that shows it, and the file's public address.
pub fn send(b: &Bucket, m: &Media) -> Result<(String, String), String> {
    let e = ext(&m.rel);
    let safe = !e.is_empty() && e.len() <= 8 && e.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    let key = format!("lattice/{}{}", crate::api::random_hex(16)?, if safe { format!(".{e}") } else { String::new() });
    let mime = mime(&m.rel);
    let put = presign(b, &key, mime, crate::api::since_epoch().map_or(0, |d| d.as_secs()));
    let (status, said) = send_file(&put, &m.src, m.size)?;
    if !(200..300).contains(&status) {
        return Err(refusal(status, &said));
    }
    Ok((page(m.leaf(), &put.public_url, mime, m.size, shows(&m.rel))?, put.public_url))
}

#[cfg(target_arch = "wasm32")]
fn send_file(put: &Put, src: &Source, size: u64) -> Result<(u16, String), String> {
    let Source::Held(id) = src;
    crate::api::web::put_file(&put.url, &put.headers, *id, timeout_secs(size))
}

#[cfg(not(target_arch = "wasm32"))]
fn send_file(put: &Put, src: &Source, size: u64) -> Result<(u16, String), String> {
    use std::io::Read;
    let Source::Path(path) = src;
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    // a file still being written would be sent cut short
    if file.metadata().map_err(|e| e.to_string())?.len() != size {
        return Err("it changed after it was picked".into());
    }
    // a signed request is for one host: it does not follow the bucket anywhere else
    let mut req = ureq::AgentBuilder::new().redirects(0).build().put(&put.url).timeout(std::time::Duration::from_secs(timeout_secs(size)));
    for (k, v) in &put.headers {
        req = req.set(k, v);
    }
    let res = match req.set("content-length", &size.to_string()).send(file.take(size)) {
        Ok(r) | Err(ureq::Error::Status(_, r)) => r,
        // its own words hold the signed address
        Err(ureq::Error::Transport(t)) => {
            return Err(if t.kind() == ureq::ErrorKind::Io { "the S3 upload was cut off or took too long" } else { "the S3 bucket could not be reached" }.into());
        }
    };
    let status = res.status();
    let mut said = Vec::new();
    let _ = res.into_reader().take(2048).read_to_end(&mut said);
    Ok((status, String::from_utf8_lossy(&said).into_owned()))
}

/// A size for reading: `1.5 MB`.
pub fn size_text(n: u64) -> String {
    let (x, unit) = match n {
        0..1024 => return format!("{n} B"),
        1024..1_048_576 => (n as f64 / 1024.0, "KB"),
        1_048_576..1_073_741_824 => (n as f64 / 1_048_576.0, "MB"),
        _ => (n as f64 / 1_073_741_824.0, "GB"),
    };
    let t = format!("{x:.1}");
    format!("{} {unit}", t.trim_end_matches(".0"))
}

/// The page for a file in the bucket. A name cannot break out of the link it is in.
fn page(leaf: &str, url: &str, mime: &str, size: u64, shown: bool) -> Result<String, String> {
    let low = url.to_ascii_lowercase();
    if !(low.starts_with("https://") || low.starts_with("http://")) {
        return Err("the bucket's public address is not a web address".into());
    }
    let label = leaf.replace(['\r', '\n'], " ").replace('[', "(").replace(']', ")").replace('\\', "/");
    let label = match label.trim() {
        "" => "file",
        l => l,
    };
    let head: String = label.chars().flat_map(|c| if "*_`".contains(c) { vec!['\\', c] } else { vec![c] }).collect();
    let url: String = url.trim().chars().map(|c| if "()<>'\"".contains(c) || c.is_whitespace() { crate::api::enc(&c.to_string()) } else { c.to_string() }).collect();
    let about = format!("{mime} \u{b7} {}", size_text(size));
    Ok(if shown {
        format!("# {head}\n\n![{label}]({url})\n\n[Download {label}]({url}) \u{b7} {about}\n")
    } else {
        format!("# {head}\n\n[Download {label}]({url})\n\n*{about}*\n")
    })
}

/// What to ask before these are sent, or nothing when they can just go: a
/// few pictures, songs or films picked one by one. A whole folder, a file
/// that is not media, and a great many are asked about, since what is in
/// the bucket may be read by anyone with its address.
pub fn question(media: &[Media]) -> Option<String> {
    let total: u64 = media.iter().map(|m| m.size).sum();
    let ask = media.len() > 25
        || (media.len() > 1 && total > 100 * 1024 * 1024)
        || media.iter().any(|m| m.rel.contains('/') || !shows(&m.rel));
    if !ask {
        return None;
    }
    let what = match media {
        [one] => format!("Upload \"{}\" ({})", one.leaf(), size_text(total)),
        many => {
            let names = many.iter().take(4).map(Media::leaf).collect::<Vec<_>>().join(", ");
            let more = if many.len() > 4 { format!(", and {} more", many.len() - 4) } else { String::new() };
            format!("Upload {} files that are not pages ({}: {names}{more})", many.len(), size_text(total))
        }
    };
    Some(format!("{what} to your S3 bucket? Files uploaded to S3 may be readable by anyone with the link."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Made by the web client's own `s3PresignPut`: endpoint, public base, the signed address and the public one.
    const SIGNED: &[(&str, &str, &str, &str)] = &[
        ("https://S3.example.com:443/s3", "", "https://S3.example.com:443/s3/my%20bucket/lattice/ab%20cd.mp3?X-Amz-Algorithm=AWS4-HMAC-SHA256&X-Amz-Credential=AKIAIOSFODNN7EXAMPLE%2F20261218%2Fus-east-1%2Fs3%2Faws4_request&X-Amz-Date=20261218T120405Z&X-Amz-Expires=3600&X-Amz-SignedHeaders=host&X-Amz-Signature=9560d0ebc5c469505c4e835af85c21b6e3ce090293cccfc0d04d2a78b6683301", "https://S3.example.com:443/s3/my%20bucket/lattice/ab%20cd.mp3"),
        ("http://localhost:9000", "https://cdn.example/x/", "http://localhost:9000/my%20bucket/lattice/ab%20cd.mp3?X-Amz-Algorithm=AWS4-HMAC-SHA256&X-Amz-Credential=AKIAIOSFODNN7EXAMPLE%2F20261218%2Fus-east-1%2Fs3%2Faws4_request&X-Amz-Date=20261218T120405Z&X-Amz-Expires=3600&X-Amz-SignedHeaders=host&X-Amz-Signature=edccf084873cf1b47ad2ef9ea5a31d7eb265481d9f6bac4cc5b81a072c31cc81", "https://cdn.example/x/lattice/ab%20cd.mp3"),
        ("nyc3.digitaloceanspaces.com", "", "https://nyc3.digitaloceanspaces.com/my%20bucket/lattice/ab%20cd.mp3?X-Amz-Algorithm=AWS4-HMAC-SHA256&X-Amz-Credential=AKIAIOSFODNN7EXAMPLE%2F20261218%2Fus-east-1%2Fs3%2Faws4_request&X-Amz-Date=20261218T120405Z&X-Amz-Expires=3600&X-Amz-SignedHeaders=cache-control%3Bcontent-type%3Bhost%3Bx-amz-acl&X-Amz-Signature=c96a4d7be4ed8021ea14c06da43686b5e9e0264ae12e854495443db9db64af09", "https://nyc3.digitaloceanspaces.com/my%20bucket/lattice/ab%20cd.mp3"),
    ];

    fn at(endpoint: &str, base: &str) -> Bucket {
        let creds = json!({ "storage-update": { "credentials": { "endpoint": endpoint, "access-key-id": "AKIAIOSFODNN7EXAMPLE", "secret-access-key": "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY" } } });
        let config = json!({ "storage-update": { "configuration": { "current-bucket": "my bucket", "region": "", "public-url-base": base, "service": "presigned-url" } } });
        bucket(&creds, &config).unwrap()
    }

    fn media(rel: &str, size: u64) -> Media {
        Media { rel: rel.into(), name: String::new(), size, src: Source::Path("/none".into()) }
    }

    #[test]
    fn a_put_is_signed_as_the_web_client_signs_it() {
        // RFC 4231, cases 2 and 6
        assert_eq!(hex(&hmac(b"Jefe", b"what do ya want for nothing?")), "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843");
        assert_eq!(hex(&hmac(&[0xaa; 131], b"Test Using Larger Than Block-Size Key - Hash Key First")), "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54");
        for (endpoint, base, url, public) in SIGNED {
            let p = presign(&at(endpoint, base), "lattice/ab cd.mp3", "audio/mpeg", 1_797_595_445);
            assert_eq!((p.url.as_str(), p.public_url.as_str()), (*url, *public));
        }
    }

    #[test]
    fn a_bucket_is_ready_only_when_every_part_is_there() {
        let creds = json!({ "endpoint": "s3.example/", "access-key-id": "k", "secret-access-key": "s" });
        let b = bucket(&creds, &json!({ "current-bucket": "b" })).unwrap();
        assert_eq!((b.endpoint.as_str(), b.region.as_str()), ("https://s3.example", "us-east-1"));
        assert!(bucket(&creds, &json!({ "current-bucket": "" })).is_none());
        assert!(bucket(&json!({ "endpoint": "s3.example", "access-key-id": "k" }), &json!({ "current-bucket": "b" })).is_none());
    }

    #[test]
    fn a_hostile_name_stays_inside_its_link_and_a_page_is_made_only_for_a_web_address() {
        let p = page("a](javascript:x)\n[*b*.mp3", "https://x.example/a (1).mp3", "audio/mpeg", 1_572_864, true).unwrap();
        assert_eq!(p, "# a)(javascript:x) (\\*b\\*.mp3\n\n![a)(javascript:x) (*b*.mp3](https://x.example/a%20%281%29.mp3)\n\n[Download a)(javascript:x) (*b*.mp3](https://x.example/a%20%281%29.mp3) \u{b7} audio/mpeg \u{b7} 1.5 MB\n");
        assert!(page("a.zip", "https://x.example/a.zip", "application/zip", 9, false).unwrap().ends_with("[Download a.zip](https://x.example/a.zip)\n\n*application/zip \u{b7} 9 B*\n"));
        assert!(page("a", "javascript:x", "", 0, false).is_err());
    }

    #[test]
    fn a_folder_a_document_and_a_great_many_are_asked_about_first() {
        assert_eq!(question(&[media("song.mp3", 5)]), None);
        assert!(question(&[media("Trip/song.mp3", 5)]).unwrap().starts_with("Upload \"song.mp3\" (5 B) to your S3 bucket?"));
        assert!(question(&[media("taxes.pdf", 5)]).is_some());
        assert!(question(&vec![media("a.png", 1); 26]).is_some());
        assert!(question(&vec![media("a.mov", 60 << 20); 2]).is_some());
        assert!(refusal(403, "QuotaExceeded").contains("full"));
        assert_eq!((timeout_secs(0), timeout_secs(500 << 20)), (120, 3500));
    }
}

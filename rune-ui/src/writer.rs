//! Native Writer (`.fodt` / `.odt`) parser, style resolver, minimal-diff
//! serializer, HTML/PDF renderer, and `.odt` package exporter.
//!
//! A native Rust port of `ui-src/writer/` (`xml.js`, `styles.js`, `parse.js`,
//! `serialize.js`, `odt.js`, `print.js`, `view.js`). Untouched blocks copy
//! verbatim from their original source byte spans, automatic styles are
//! deduplicated by canonical key with the exact same `L<F><hash8>` FNV-1a
//! names as the web client, and paired LibreOffice markers (bookmarks,
//! reference marks, tracked changes, annotations) are guarded against
//! half-deletion.

use std::collections::{BTreeMap, HashMap, HashSet};

/// The blank LibreOffice Writer flat ODT template used when creating a new Writer document.
pub const BLANK_FODT: &str = include_str!("../../ui-src/writer/blank.fodt");

/// Tokenizer safety limits, matching `ui-src/writer/xml.js`.
pub const LIMIT_SIZE: usize = 8 * 1024 * 1024;
pub const LIMIT_DEPTH: usize = 256;
pub const LIMIT_ELEMENTS: usize = 200_000;
/// Maximum spaces `<text:s>` may expand to in one document (`parse.js::SPACES`).
pub const LIMIT_SPACES: usize = 1_000_000;

// ---------------------------------------------------------------- xml.js

#[derive(Clone, Debug)]
pub struct XmlEl {
    pub name: String,
    /// `(name, raw_double_quoted_value)` in source order.
    pub attrs: Vec<(String, String)>,
    pub start: usize,
    pub end: usize,
    pub open_end: usize,
    pub close_start: usize,
    pub kids: Vec<XmlNode>,
    pub empty: bool,
}

#[derive(Clone, Debug)]
pub enum XmlNode {
    El(XmlEl),
    Text { start: usize, end: usize, cdata: bool },
    Pi { start: usize, end: usize },
    Comment { start: usize, end: usize },
    Doctype { start: usize, end: usize },
}

impl XmlEl {
    pub fn attr(&self, name: &str) -> Option<String> {
        self.attrs.iter().find(|(k, _)| k == name).map(|(_, v)| decode(v))
    }

    pub fn elements(&self) -> impl Iterator<Item = &XmlEl> {
        self.kids.iter().filter_map(|k| match k {
            XmlNode::El(e) => Some(e),
            _ => None,
        })
    }

    pub fn child(&self, name: &str) -> Option<&XmlEl> {
        self.elements().find(|e| e.name == name)
    }
}

/// Decode the five XML entities and decimal/hex character references.
/// Unknown named entities stay untouched (no DTD expansion).
pub fn decode(s: &str) -> String {
    if !s.contains('&') {
        return s.to_owned();
    }
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    let mut next_semi: Option<usize> = None;
    let mut no_more_semi = false;
    while i < bytes.len() {
        if bytes[i] == b'&' {
            if !no_more_semi && next_semi.is_none_or(|p| p <= i) {
                match s[i + 1..].find(';') {
                    Some(rel) => next_semi = Some(i + 1 + rel),
                    None => {
                        no_more_semi = true;
                        next_semi = None;
                    }
                }
            }
            if let Some(semi) = next_semi {
                let ent = &s[i + 1..semi];
                let decoded = if let Some(rest) = ent.strip_prefix("#x") {
                    if !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_hexdigit()) {
                        u32::from_str_radix(rest, 16).ok().filter(|&n| n > 0 && n <= 0x10_ffff && !(0xd800..=0xdfff).contains(&n)).and_then(char::from_u32)
                    } else {
                        None
                    }
                } else if let Some(rest) = ent.strip_prefix('#') {
                    if !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()) {
                        rest.parse::<u32>().ok().filter(|&n| n > 0 && n <= 0x10_ffff && !(0xd800..=0xdfff).contains(&n)).and_then(char::from_u32)
                    } else {
                        None
                    }
                } else {
                    match ent {
                        "lt" => Some('<'),
                        "gt" => Some('>'),
                        "amp" => Some('&'),
                        "quot" => Some('"'),
                        "apos" => Some('\''),
                        _ => None,
                    }
                };
                if let Some(ch) = decoded {
                    out.push(ch);
                    i = semi + 1;
                    continue;
                }
            }
        }
        let ch = s[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn strip_not_xml(s: &str) -> String {
    s.chars()
        .filter(|&c| {
            let n = c as u32;
            !matches!(n, 0x00..=0x08 | 0x0b | 0x0c | 0x0e..=0x1f | 0xfffe | 0xffff)
        })
        .collect()
}

/// Escape XML text content (`&`, `<`, `>`), stripping characters illegal in XML 1.0.
pub fn esc_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        let n = c as u32;
        if matches!(n, 0x00..=0x08 | 0x0b | 0x0c | 0x0e..=0x1f | 0xfffe | 0xffff) {
            continue;
        }
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(c),
        }
    }
    out
}

/// Escape an XML double-quoted attribute value (`&`, `<`, `>`, `"`, `'`).
pub fn esc_attr(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        let n = c as u32;
        if matches!(n, 0x00..=0x08 | 0x0b | 0x0c | 0x0e..=0x1f | 0xfffe | 0xffff) {
            continue;
        }
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }
    }
    out
}

fn is_name_byte(b: u8) -> bool {
    b > 32 && !matches!(b, b'=' | b'>' | b'/' | b'"' | b'\'')
}

fn is_ws_byte(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r')
}

/// Non-validating span-preserving XML tokenizer matching `ui-src/writer/xml.js`.
pub fn parse_xml(s: &str) -> Result<XmlEl, String> {
    if s.len() > LIMIT_SIZE {
        return Err("too large".into());
    }
    let bytes = s.as_bytes();
    let len = bytes.len();
    let mut stack: Vec<XmlEl> = vec![XmlEl {
        name: "#root".into(),
        attrs: Vec::new(),
        start: 0,
        end: len,
        open_end: 0,
        close_start: len,
        kids: Vec::new(),
        empty: false,
    }];
    let mut elem_count = 0usize;
    let mut i = 0usize;
    while i < len {
        let Some(rel_lt) = s[i..].find('<') else {
            stack.last_mut().unwrap().kids.push(XmlNode::Text { start: i, end: len, cdata: false });
            break;
        };
        let lt = i + rel_lt;
        if lt > i {
            stack.last_mut().unwrap().kids.push(XmlNode::Text { start: i, end: lt, cdata: false });
        }
        if lt + 1 >= len {
            return Err("not well-formed".into());
        }
        match bytes[lt + 1] {
            b'?' => {
                let Some(rel_end) = s[lt + 2..].find("?>") else { return Err("not well-formed".into()) };
                let e = lt + 2 + rel_end;
                stack.last_mut().unwrap().kids.push(XmlNode::Pi { start: lt, end: e + 2 });
                i = e + 2;
            }
            b'!' => {
                let after = &s[lt + 2..];
                if after.starts_with("--") {
                    let Some(rel_end) = s[lt + 4..].find("-->") else { return Err("not well-formed".into()) };
                    let e = lt + 4 + rel_end;
                    stack.last_mut().unwrap().kids.push(XmlNode::Comment { start: lt, end: e + 3 });
                    i = e + 3;
                } else if after.starts_with("[CDATA[") {
                    let Some(rel_end) = s[lt + 9..].find("]]>") else { return Err("not well-formed".into()) };
                    let e = lt + 9 + rel_end;
                    stack.last_mut().unwrap().kids.push(XmlNode::Text { start: lt, end: e + 3, cdata: true });
                    i = e + 3;
                } else if after.starts_with("DOCTYPE") {
                    let Some(rel_end) = s[lt + 9..].find('>') else { return Err("not well-formed".into()) };
                    let e = lt + 9 + rel_end;
                    if s[lt..e].contains('[') {
                        return Err("a DOCTYPE with an internal subset".into());
                    }
                    stack.last_mut().unwrap().kids.push(XmlNode::Doctype { start: lt, end: e + 1 });
                    i = e + 1;
                } else if after.starts_with("ENTITY") {
                    return Err("an entity declaration".into());
                } else {
                    return Err("a markup declaration".into());
                }
            }
            b'/' => {
                let Some(rel_end) = s[lt + 2..].find('>') else { return Err("not well-formed".into()) };
                let e = lt + 2 + rel_end;
                let name = s[lt + 2..e].trim();
                if stack.len() < 2 || stack.last().unwrap().name != name {
                    return Err("mismatched end tag".into());
                }
                let mut closed = stack.pop().unwrap();
                closed.close_start = lt;
                closed.end = e + 1;
                stack.last_mut().unwrap().kids.push(XmlNode::El(closed));
                i = e + 1;
            }
            _ => {
                let mut j = lt + 1;
                while j < len && is_name_byte(bytes[j]) {
                    j += 1;
                }
                let name = s[lt + 1..j].to_owned();
                if name.is_empty() {
                    return Err("not well-formed".into());
                }
                let mut attrs = Vec::new();
                loop {
                    while j < len && is_ws_byte(bytes[j]) {
                        j += 1;
                    }
                    if j >= len {
                        return Err("not well-formed".into());
                    }
                    if bytes[j] == b'>' || bytes[j] == b'/' {
                        break;
                    }
                    let a0 = j;
                    while j < len && is_name_byte(bytes[j]) {
                        j += 1;
                    }
                    let an = s[a0..j].to_owned();
                    if an.is_empty() {
                        return Err("not well-formed".into());
                    }
                    while j < len && is_ws_byte(bytes[j]) {
                        j += 1;
                    }
                    if j >= len || bytes[j] != b'=' {
                        return Err("not well-formed".into());
                    }
                    j += 1;
                    while j < len && is_ws_byte(bytes[j]) {
                        j += 1;
                    }
                    if j >= len || (bytes[j] != b'"' && bytes[j] != b'\'') {
                        return Err("not well-formed".into());
                    }
                    let q = bytes[j];
                    let qch = if q == b'"' { '"' } else { '\'' };
                    let Some(rel_q) = s[j + 1..].find(qch) else { return Err("not well-formed".into()) };
                    let e = j + 1 + rel_q;
                    let raw_slice = &s[j + 1..e];
                    if raw_slice.contains('<') {
                        return Err("not well-formed".into());
                    }
                    let raw = if q == b'\'' { raw_slice.replace('"', "&quot;") } else { raw_slice.to_owned() };
                    attrs.push((an, raw));
                    j = e + 1;
                }
                elem_count += 1;
                if elem_count > LIMIT_ELEMENTS {
                    return Err("too many elements".into());
                }
                let empty = bytes[j] == b'/';
                if empty && (j + 1 >= len || bytes[j + 1] != b'>') {
                    return Err("not well-formed".into());
                }
                let open_end = if empty { j + 2 } else { j + 1 };
                let el = XmlEl {
                    name,
                    attrs,
                    start: lt,
                    end: open_end,
                    open_end,
                    close_start: open_end,
                    kids: Vec::new(),
                    empty,
                };
                if empty {
                    stack.last_mut().unwrap().kids.push(XmlNode::El(el));
                } else {
                    if stack.len() > LIMIT_DEPTH {
                        return Err("nested too deep".into());
                    }
                    stack.push(el);
                }
                i = open_end;
            }
        }
    }
    if stack.len() > 1 {
        return Err("not well-formed".into());
    }
    Ok(stack.pop().unwrap())
}

pub fn text_of(src: &str, el: &XmlEl) -> String {
    fn walk(src: &str, el: &XmlEl, out: &mut String) {
        for k in &el.kids {
            match k {
                XmlNode::El(e) => walk(src, e, out),
                XmlNode::Text { start, end, cdata } => {
                    if *cdata {
                        out.push_str(&src[*start + 9..*end - 3]);
                    } else {
                        out.push_str(&decode(&src[*start..*end]));
                    }
                }
                _ => {}
            }
        }
    }
    let mut out = String::new();
    walk(src, el, &mut out);
    out
}

// ---------------------------------------------------------------- styles.js

#[derive(Clone, Debug, Default)]
pub struct FontDecl {
    pub family: Option<String>,
    pub generic: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct StyleRaw {
    pub inner: BTreeMap<String, String>,
    pub other: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct StyleEntry {
    pub name: String,
    pub family: String,
    pub parent: Option<String>,
    pub auto: bool,
    pub display: String,
    pub extra: Vec<(String, String)>,
    pub props: BTreeMap<String, BTreeMap<String, String>>,
    pub opaque: String,
    pub raw: StyleRaw,
    pub key: String,
}

#[derive(Clone, Debug, Default)]
pub struct PageLayout {
    pub width: Option<String>,
    pub height: Option<String>,
    pub orientation: Option<String>,
    pub margin_top: Option<String>,
    pub margin_bottom: Option<String>,
    pub margin_left: Option<String>,
    pub margin_right: Option<String>,
}

/// Resolved CSS-pixel page dimensions for the Writer sheet, matching
/// `ui-src/writer/view.js` `pageBox` (US Letter portrait with 76px margins
/// when unspecified).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageBox {
    pub width: f32,
    pub height: f32,
    pub top: f32,
    pub bottom: f32,
    pub left: f32,
    pub right: f32,
}

impl PageBox {
    /// Scales width, height, and margins proportionally when the available
    /// container width is narrower than `self.width` (mirrors `view.js` `fit`).
    pub fn scaled(self, avail_w: f32) -> Self {
        if !(avail_w > 0.0 && self.width > 0.0) {
            return self;
        }
        let k = (avail_w / self.width).min(1.0);
        if k >= 1.0 {
            return self;
        }
        Self {
            width: (self.width * k).round(),
            height: (self.height * k).round(),
            top: (self.top * k).round(),
            bottom: (self.bottom * k).round(),
            left: (self.left * k).round(),
            right: (self.right * k).round(),
        }
    }
}

/// Resolved visual typography and spacing for a Writer block, derived from ODF styles.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BlockLook {
    pub font_size: Option<f32>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub mono: bool,
    pub color: Option<String>,
    pub bg: Option<String>,
    pub align: Option<String>,
    pub margin_top: Option<f32>,
    pub margin_bottom: Option<f32>,
    pub margin_left: Option<f32>,
    pub margin_right: Option<f32>,
    pub line_height: Option<f32>,
}

pub fn len_px(v: Option<&str>) -> Option<f32> {
    let s = v?.trim();
    let (num, unit) = s
        .find(|c: char| !c.is_ascii_digit() && c != '.' && c != '-' && c != '+')
        .map(|i| (&s[..i], s[i..].trim()))?;
    let n: f32 = num.parse().ok()?;
    let px = match unit.to_ascii_lowercase().as_str() {
        "in" => n * 96.0,
        "cm" => n * (96.0 / 2.54),
        "mm" => n * (96.0 / 25.4),
        "pt" => n * (96.0 / 72.0),
        "pc" => n * 16.0,
        "px" => n,
        _ => return None,
    };
    px.is_finite().then_some(px)
}

pub fn page_box(l: &PageLayout) -> PageBox {
    let mut w = len_px(l.width.as_deref()).filter(|&v| v > 0.0).unwrap_or(816.0);
    let mut h = len_px(l.height.as_deref()).filter(|&v| v > 0.0).unwrap_or(1056.0);
    match l.orientation.as_deref() {
        Some("portrait") if w > h => std::mem::swap(&mut w, &mut h),
        Some("landscape") if h > w => std::mem::swap(&mut w, &mut h),
        _ => {}
    }
    let m = |v: Option<&str>| len_px(v).filter(|&p| p >= 0.0 && p < w * 0.5).unwrap_or(76.0);
    PageBox {
        width: w,
        height: h,
        top: m(l.margin_top.as_deref()),
        bottom: m(l.margin_bottom.as_deref()),
        left: m(l.margin_left.as_deref()),
        right: m(l.margin_right.as_deref()),
    }
}

#[derive(Clone, Debug, Default)]
pub struct StyleTable {
    pub styles: HashMap<(String, String), StyleEntry>,
    pub defaults: HashMap<String, StyleEntry>,
    pub fonts: HashMap<String, FontDecl>,
    pub lists: HashMap<String, &'static str>, // name -> "bullet" | "number"
    pub layouts: HashMap<String, BTreeMap<String, String>>,
    pub masters: Vec<(String, Option<String>)>,
    pub auto_keys: HashMap<String, String>,
    pub auto_names: HashSet<(String, String)>,
    pub auto_close: Option<usize>,
    pub auto_empty: Option<(usize, usize)>,
    pub auto_missing: bool,
    pub opaque_raw: HashMap<(String, String), StyleRaw>,
    /// Synthesized `<text:list-style>` definitions added during editing (e.g. numbered list fallback).
    pub added_lists: Vec<String>,
}

fn is_id_attr(k: &str) -> bool {
    matches!(k, "style:name" | "style:family" | "style:parent-style-name" | "style:display-name")
}

fn is_props_el(name: &str) -> bool {
    name.starts_with("style:")
        && name.ends_with("-properties")
        && name.len() > "style:-properties".len()
        && name["style:".len()..name.len() - "-properties".len()].bytes().all(|b| b.is_ascii_lowercase() || b == b'-')
}

fn props_map(el: &XmlEl) -> BTreeMap<String, String> {
    let mut m = BTreeMap::new();
    for (k, v) in &el.attrs {
        m.insert(k.clone(), decode(v));
    }
    m
}

fn collapse_ws(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_ws = false;
    for c in s.chars() {
        if c.is_whitespace() {
            if !in_ws {
                out.push(' ');
                in_ws = true;
            }
        } else {
            out.push(c);
            in_ws = false;
        }
    }
    out
}

pub fn canonical_key(
    family: &str,
    parent: Option<&str>,
    extra: &[(String, String)],
    props: &BTreeMap<String, BTreeMap<String, String>>,
    opaque: &str,
) -> String {
    let mut ex: Vec<(&str, &str)> = extra.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    ex.sort_by(|a, b| a.0.cmp(b.0));
    let pe: Vec<(&str, Vec<(&str, &str)>)> = props
        .iter()
        .filter(|(_, m)| !m.is_empty())
        .map(|(k, m)| (k.as_str(), m.iter().map(|(ak, av)| (ak.as_str(), av.as_str())).collect()))
        .collect();
    serde_json::to_string(&(family, parent.unwrap_or(""), ex, pe, opaque)).unwrap_or_default()
}

/// FNV-1a 32-bit hash over UTF-16 code units, matching `ui-src/writer/styles.js::hash8`.
pub fn hash8(s: &str) -> String {
    let mut h: u32 = 0x811c_9dc5;
    for cu in s.encode_utf16() {
        h ^= u32::from(cu);
        h = h.wrapping_mul(0x0100_0193);
    }
    format!("{h:08x}")
}

fn read_style_entry(src: &str, e: &XmlEl, auto: bool) -> StyleEntry {
    let family = e.attr("style:family").unwrap_or_default();
    let name = e.attr("style:name").unwrap_or_default();
    let parent = e.attr("style:parent-style-name").filter(|s| !s.is_empty());
    let display = e.attr("style:display-name").filter(|s| !s.is_empty()).unwrap_or_else(|| name.clone());
    let mut extra = Vec::new();
    for (k, v) in &e.attrs {
        if !is_id_attr(k) {
            extra.push((k.clone(), decode(v)));
        }
    }
    let mut pr = BTreeMap::new();
    let mut opaque = String::new();
    let mut raw = StyleRaw::default();
    for k in e.elements() {
        if is_props_el(&k.name) {
            pr.insert(k.name.clone(), props_map(k));
            if k.elements().next().is_some() {
                let inner = &src[k.open_end..k.close_start];
                opaque.push_str(&collapse_ws(inner));
                raw.inner.insert(k.name.clone(), inner.to_owned());
            }
        } else {
            let slice = &src[k.start..k.end];
            opaque.push_str(&collapse_ws(slice));
            raw.other.push(slice.to_owned());
        }
    }
    let key = canonical_key(&family, parent.as_deref(), &extra, &pr, &opaque);
    StyleEntry { name, family, parent, auto, display, extra, props: pr, opaque, raw, key }
}

pub fn read_styles(src: &str, doc: &XmlEl) -> StyleTable {
    let mut st = StyleTable { auto_missing: true, ..Default::default() };
    for sec in doc.elements() {
        match sec.name.as_str() {
            "office:font-face-decls" => {
                for f in sec.elements() {
                    if f.name == "style:font-face"
                        && let Some(name) = f.attr("style:name") {
                            st.fonts.insert(name, FontDecl { family: f.attr("svg:font-family"), generic: f.attr("style:font-family-generic") });
                        }
                }
            }
            "office:styles" | "office:automatic-styles" => {
                let auto = sec.name == "office:automatic-styles";
                if auto {
                    st.auto_missing = false;
                    if sec.empty {
                        st.auto_empty = Some((sec.start, sec.end));
                    } else {
                        st.auto_close = Some(sec.close_start);
                    }
                }
                for e in sec.elements() {
                    match e.name.as_str() {
                        "style:style" => {
                            let entry = read_style_entry(src, e, auto);
                            if !entry.opaque.is_empty() {
                                st.opaque_raw.entry((entry.family.clone(), entry.opaque.clone())).or_insert_with(|| entry.raw.clone());
                            }
                            if auto {
                                st.auto_names.insert((entry.family.clone(), entry.name.clone()));
                                st.auto_keys.entry(entry.key.clone()).or_insert_with(|| entry.name.clone());
                            }
                            st.styles.insert((entry.family.clone(), entry.name.clone()), entry);
                        }
                        "style:default-style" => {
                            let entry = read_style_entry(src, e, false);
                            st.defaults.insert(entry.family.clone(), entry);
                        }
                        "text:list-style" => {
                            if let Some(name) = e.attr("style:name")
                                && let Some(first) = e.elements().next() {
                                    if first.name == "text:list-level-style-number" {
                                        st.lists.insert(name, "number");
                                    } else if first.name == "text:list-level-style-bullet" {
                                        st.lists.insert(name, "bullet");
                                    }
                                }
                        }
                        "style:page-layout" => {
                            if let Some(name) = e.attr("style:name") {
                                let pr = e.child("style:page-layout-properties").map(props_map).unwrap_or_default();
                                st.layouts.insert(name, pr);
                            }
                        }
                        _ => {}
                    }
                }
            }
            "office:master-styles" => {
                for m in sec.elements() {
                    if m.name == "style:master-page" {
                        st.masters.push((m.attr("style:name").unwrap_or_default(), m.attr("style:page-layout-name")));
                    }
                }
            }
            _ => {}
        }
    }
    st
}

/// Returns true when a font-family string names a monospace typeface, avoiding
/// false positives like "Arial Unicode MS" or "Monotype Corsiva".
pub fn is_mono_family(fam: &str) -> bool {
    let low = fam.to_ascii_lowercase();
    for part in low.split(',') {
        let f = part.trim().trim_matches(|c| c == '\'' || c == '"');
        if f.is_empty() || f.contains("monotype") {
            continue;
        }
        if f == "monospace"
            || f.ends_with(" mono")
            || f.ends_with("-mono")
            || f.contains("courier")
            || f.contains("consolas")
            || f.contains("menlo")
            || f.contains("monaco")
            || f.contains("inconsolata")
            || f.contains("cascadia")
            || f.contains("iosevka")
            || f.contains("fira code")
            || f.contains("source code")
            || f.contains("jetbrains")
            || f.contains("lucida console")
            || f == "hack"
            || f == "fixedsys"
        {
            return true;
        }
    }
    false
}

impl StyleTable {
    pub fn lookup(&self, family: &str, name: &str) -> Option<&StyleEntry> {
        self.styles.get(&(family.to_owned(), name.to_owned()))
    }

    #[allow(dead_code)]
    pub fn is_auto(&self, family: &str, name: &str) -> bool {
        self.auto_names.contains(&(family.to_owned(), name.to_owned()))
    }

    pub fn resolve(&self, family: &str, name: Option<&str>, prop_el: &str) -> BTreeMap<String, String> {
        let mut chain = Vec::new();
        let mut seen = HashSet::new();
        let mut cur = name.and_then(|n| self.lookup(family, n));
        while let Some(s) = cur {
            if !seen.insert(s.name.as_str()) || chain.len() >= 64 {
                break;
            }
            chain.push(s);
            cur = s.parent.as_deref().and_then(|p| self.lookup(family, p));
        }
        let mut out = BTreeMap::new();
        if let Some(d) = self.defaults.get(family)
            && let Some(m) = d.props.get(prop_el) {
                for (k, v) in m {
                    out.insert(k.clone(), v.clone());
                }
            }
        for s in chain.into_iter().rev() {
            if let Some(m) = s.props.get(prop_el) {
                for (k, v) in m {
                    out.insert(k.clone(), v.clone());
                }
            }
        }
        out
    }

    pub fn is_quote(&self, name: Option<&str>) -> bool {
        let Some(name) = name else { return false };
        let mut seen = HashSet::new();
        let mut cur = self.lookup("paragraph", name);
        while let Some(s) = cur {
            if s.name == "Quotations" {
                return true;
            }
            if !seen.insert(s.name.as_str()) {
                break;
            }
            cur = s.parent.as_deref().and_then(|p| self.lookup("paragraph", p));
        }
        name == "Quotations"
    }

    pub fn breaks_page(&self, name: Option<&str>) -> bool {
        name.is_some_and(|n| self.resolve("paragraph", Some(n), "style:paragraph-properties").get("fo:break-before").map(String::as_str) == Some("page"))
    }

    pub fn list_kind(&self, name: &str) -> Option<&'static str> {
        self.lists.get(name).copied()
    }

    pub fn named_styles(&self, family: &str) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = self
            .styles
            .values()
            .filter(|s| !s.auto && s.family == family)
            .map(|s| (s.name.clone(), s.display.clone()))
            .collect();
        out.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()).then(a.0.cmp(&b.0)));
        out
    }

    pub fn body_style(&self) -> Option<String> {
        if self.lookup("paragraph", "Text_20_body").is_some() {
            Some("Text_20_body".into())
        } else if self.lookup("paragraph", "Standard").is_some() {
            Some("Standard".into())
        } else {
            None
        }
    }

    pub fn heading_style(&self, level: u8) -> Option<String> {
        let n = format!("Heading_20_{level}");
        self.lookup("paragraph", &n).map(|_| n)
    }

    pub fn first_list_style(&self, kind: &str) -> Option<String> {
        let mut matches: Vec<&String> = self.lists.iter().filter(|(_, k)| **k == kind).map(|(n, _)| n).collect();
        matches.sort();
        matches.first().map(|s| (*s).clone())
    }

    /// Returns an existing list style of `kind` (`"bullet"` or `"number"`), or
    /// synthesizes and registers a real ODF `<text:list-style>` definition so
    /// toggling a numbered list never falls back to a bullet list.
    pub fn ensure_list_style(&mut self, kind: &str) -> String {
        if let Some(have) = self.first_list_style(kind) {
            return have;
        }
        let is_num = kind == "number";
        let prefix = if is_num { "LNum" } else { "LBul" };
        let mut idx = 1usize;
        let mut name = format!("{prefix}{idx}");
        while self.lists.contains_key(&name) {
            idx += 1;
            name = format!("{prefix}{idx}");
        }
        let stored_kind: &'static str = if is_num { "number" } else { "bullet" };
        self.lists.insert(name.clone(), stored_kind);
        let mut xml = format!("  <text:list-style style:name=\"{}\">\n", esc_attr(&name));
        for lv in 1..=10usize {
            let indent = format!("{:.2}cm", 0.635 * lv as f64);
            if is_num {
                xml.push_str(&format!(
                    "   <text:list-level-style-number text:level=\"{lv}\" style:num-suffix=\".\" style:num-format=\"1\">\n\
                     \x20   <style:list-level-properties text:list-level-position-and-space-mode=\"label-alignment\">\n\
                     \x20    <style:list-level-label-alignment text:label-followed-by=\"listtab\" text:list-tab-stop-position=\"{indent}\" fo:text-indent=\"-0.635cm\" fo:margin-left=\"{indent}\"/>\n\
                     \x20   </style:list-level-properties>\n\
                     \x20  </text:list-level-style-number>\n"
                ));
            } else {
                let bullet = match (lv - 1) % 3 {
                    0 => "\u{2022}",
                    1 => "\u{25e6}",
                    _ => "\u{25aa}",
                };
                xml.push_str(&format!(
                    "   <text:list-level-style-bullet text:level=\"{lv}\" text:bullet-char=\"{bullet}\">\n\
                     \x20   <style:list-level-properties text:list-level-position-and-space-mode=\"label-alignment\">\n\
                     \x20    <style:list-level-label-alignment text:label-followed-by=\"listtab\" text:list-tab-stop-position=\"{indent}\" fo:text-indent=\"-0.635cm\" fo:margin-left=\"{indent}\"/>\n\
                     \x20   </style:list-level-properties>\n\
                     \x20  </text:list-level-style-bullet>\n"
                ));
            }
        }
        xml.push_str("  </text:list-style>\n");
        self.added_lists.push(xml);
        name
    }

    /// Default outline level (1..=6) declared on a named paragraph style, if any.
    pub fn outline_level(&self, name: &str) -> Option<u8> {
        self.lookup("paragraph", name)
            .and_then(|s| s.extra.iter().find(|(k, _)| k == "style:default-outline-level"))
            .and_then(|(_, v)| v.parse::<u8>().ok())
            .filter(|&lv| (1..=6).contains(&lv))
    }

    fn is_mono_font(&self, props: &BTreeMap<String, String>) -> bool {
        if let Some(name) = props.get("style:font-name")
            && let Some(decl) = self.fonts.get(name)
        {
            if decl.generic.as_deref() == Some("fixed") {
                return true;
            }
            if let Some(fam) = &decl.family
                && is_mono_family(fam)
            {
                return true;
            }
        }
        props.get("fo:font-family").is_some_and(|fam| is_mono_family(fam))
    }

    /// Resolves paragraph and text properties for live WYSIWYG rendering in Rune.
    pub fn block_look(&self, style: Option<&str>, base_px: f32) -> BlockLook {
        let p = self.resolve("paragraph", style, "style:paragraph-properties");
        let t = self.resolve("paragraph", style, "style:text-properties");
        let parse_size = |raw: &str| -> Option<f32> {
            let s = raw.trim();
            if let Some(pct) = s.strip_suffix('%') {
                let n: f32 = pct.trim().parse().ok()?;
                return (n > 0.0 && n.is_finite()).then_some((base_px * n / 100.0).clamp(10.0, 48.0));
            }
            len_px(Some(s)).map(|px| px.clamp(10.0, 48.0))
        };
        let font_size = t.get("fo:font-size").and_then(|v| parse_size(v));
        let eff_size = font_size.unwrap_or(base_px);
        let bold = t
            .get("fo:font-weight")
            .is_some_and(|w| matches!(w.as_str(), "bold" | "600" | "700" | "800" | "900"));
        let italic = t.get("fo:font-style").is_some_and(|s| matches!(s.as_str(), "italic" | "oblique"));
        let underline = t.get("style:text-underline-style").is_some_and(|u| u != "none" && !u.is_empty());
        let strike = t.get("style:text-line-through-style").is_some_and(|s| s != "none" && !s.is_empty());
        let mono = self.is_mono_font(&t);
        let color = t.get("fo:color").and_then(|v| css_color(v)).filter(|c| c != "transparent");
        let bg = p
            .get("fo:background-color")
            .or_else(|| t.get("fo:background-color"))
            .and_then(|v| css_color(v))
            .filter(|c| c != "transparent");
        let align = p.get("fo:text-align").and_then(|v| match v.as_str() {
            "center" => Some("center".into()),
            "right" | "end" => Some("right".into()),
            "justify" => Some("justify".into()),
            "left" | "start" => Some("left".into()),
            _ => None,
        });
        let margin = |k: &str| p.get(k).and_then(|v| len_px(Some(v))).map(|px| px.clamp(0.0, 120.0));
        let line_height = p.get("fo:line-height").and_then(|raw| {
            let s = raw.trim();
            if let Some(pct) = s.strip_suffix('%') {
                let n: f32 = pct.trim().parse().ok()?;
                return (n > 50.0 && n.is_finite()).then_some((eff_size * n / 100.0).clamp(eff_size * 1.05, eff_size * 3.0));
            }
            len_px(Some(s)).map(|px| px.clamp(eff_size * 1.05, eff_size * 3.0))
        });
        BlockLook {
            font_size,
            bold,
            italic,
            underline,
            strike,
            mono,
            color,
            bg,
            align,
            margin_top: margin("fo:margin-top"),
            margin_bottom: margin("fo:margin-bottom"),
            margin_left: margin("fo:margin-left"),
            margin_right: margin("fo:margin-right"),
            line_height,
        }
    }

    pub fn page_layout(&self) -> PageLayout {
        let p = self
            .masters
            .first()
            .and_then(|(_, lay)| lay.as_deref())
            .and_then(|n| self.layouts.get(n));
        let len = |k: &str| p.and_then(|m| m.get(k)).and_then(|v| css_length(v, false, false));
        PageLayout {
            width: len("fo:page-width"),
            height: len("fo:page-height"),
            orientation: p.and_then(|m| m.get("style:print-orientation")).filter(|v| matches!(v.as_str(), "portrait" | "landscape")).cloned(),
            margin_top: len("fo:margin-top"),
            margin_bottom: len("fo:margin-bottom"),
            margin_left: len("fo:margin-left"),
            margin_right: len("fo:margin-right"),
        }
    }
}

struct StyleSpec<'a> {
    family: &'a str,
    parent: Option<&'a str>,
    extra: &'a [(String, String)],
    props: &'a BTreeMap<String, BTreeMap<String, String>>,
    opaque: &'a str,
}

struct AutoRegistry<'a> {
    st: &'a StyleTable,
    added: Vec<String>,
    added_keys: HashMap<String, String>,
    taken: HashSet<(String, String)>,
}

impl<'a> AutoRegistry<'a> {
    fn new(st: &'a StyleTable) -> Self {
        let taken = st.styles.keys().cloned().collect();
        AutoRegistry { st, added: Vec::new(), added_keys: HashMap::new(), taken }
    }

    fn ensure(&mut self, want: &StyleSpec<'_>, hint: Option<&str>) -> String {
        let key = canonical_key(want.family, want.parent, want.extra, want.props, want.opaque);
        if let Some(hname) = hint
            && let Some(h) = self.st.lookup(want.family, hname)
                && h.auto && h.key == key {
                    return hname.to_owned();
                }
        if let Some(have) = self.st.auto_keys.get(&key).or_else(|| self.added_keys.get(&key)) {
            return have.clone();
        }
        let letter = want.family.chars().next().unwrap_or('X').to_ascii_uppercase();
        let h8 = hash8(&key);
        let mut name = format!("L{letter}{h8}");
        let mut n = 2usize;
        while self.taken.contains(&(want.family.to_owned(), name.clone())) {
            name = format!("L{letter}{h8}-{n}");
            n += 1;
        }
        self.taken.insert((want.family.to_owned(), name.clone()));
        self.added_keys.insert(key, name.clone());
        let raw = if !want.opaque.is_empty() {
            self.st.opaque_raw.get(&(want.family.to_owned(), want.opaque.to_owned()))
        } else {
            None
        };
        self.added.push(auto_style_xml(&name, want, raw));
        name
    }
}

fn auto_style_xml(name: &str, want: &StyleSpec<'_>, raw: Option<&StyleRaw>) -> String {
    let mut at: Vec<(String, String)> = vec![("style:name".into(), name.into()), ("style:family".into(), want.family.into())];
    if let Some(p) = want.parent
        && !p.is_empty() {
            at.push(("style:parent-style-name".into(), p.into()));
        }
    let mut extra: Vec<(String, String)> = want.extra.to_vec();
    extra.sort_by(|a, b| a.0.cmp(&b.0));
    at.extend(extra);
    let mut open = String::from("<style:style");
    for (k, v) in &at {
        open.push(' ');
        open.push_str(k);
        open.push_str("=\"");
        open.push_str(&esc_attr(v));
        open.push('"');
    }
    let mut all_prop_keys: Vec<String> = want.props.keys().cloned().collect();
    if let Some(r) = raw {
        for k in r.inner.keys() {
            if !all_prop_keys.contains(k) {
                all_prop_keys.push(k.clone());
            }
        }
    }
    all_prop_keys.sort();
    let mut kids = Vec::new();
    for k in &all_prop_keys {
        let map = want.props.get(k);
        let inner = raw.and_then(|r| r.inner.get(k));
        if map.is_none_or(BTreeMap::is_empty) && inner.is_none() {
            continue;
        }
        let mut tag = format!("   <{k}");
        if let Some(m) = map {
            for (ak, av) in m {
                tag.push(' ');
                tag.push_str(ak);
                tag.push_str("=\"");
                tag.push_str(&esc_attr(av));
                tag.push('"');
            }
        }
        if let Some(inn) = inner {
            tag.push('>');
            tag.push_str(inn);
            tag.push_str("</");
            tag.push_str(k);
            tag.push('>');
        } else {
            tag.push_str("/>");
        }
        kids.push(tag);
    }
    if let Some(r) = raw {
        for o in &r.other {
            kids.push(format!("   {o}"));
        }
    }
    if kids.is_empty() {
        format!("  {open}/>\n")
    } else {
        format!("  {open}>\n{}\n  </style:style>\n", kids.join("\n"))
    }
}

// ---------------------------------------------------------------- whitelisted CSS

pub fn css_length(v: &str, pct: bool, neg: bool) -> Option<String> {
    let s = v.trim();
    let (sign, rest) = if let Some(r) = s.strip_prefix('-') {
        if !neg {
            return None;
        }
        ("-", r)
    } else {
        ("", s)
    };
    let unit = ["cm", "mm", "in", "pt", "pc", "px", "%"].iter().copied().find(|u| rest.ends_with(u))?;
    if unit == "%" && !pct {
        return None;
    }
    let num = &rest[..rest.len() - unit.len()];
    if num.is_empty() {
        return None;
    }
    let valid_num = if let Some((a, b)) = num.split_once('.') {
        !b.is_empty() && a.len() <= 6 && b.len() <= 6 && a.bytes().all(|x| x.is_ascii_digit()) && b.bytes().all(|x| x.is_ascii_digit())
    } else {
        num.len() <= 6 && num.bytes().all(|x| x.is_ascii_digit())
    };
    valid_num.then(|| format!("{sign}{num}{unit}"))
}

pub fn css_color(v: &str) -> Option<String> {
    let s = v.trim();
    if s == "transparent" {
        return Some("transparent".into());
    }
    if s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit()) {
        return Some(s.to_ascii_lowercase());
    }
    None
}

fn font_name_safe(v: &str) -> Option<String> {
    let mut s = v.trim();
    if (s.starts_with('\'') && s.ends_with('\'') || s.starts_with('"') && s.ends_with('"')) && s.len() >= 2 {
        s = &s[1..s.len() - 1];
    }
    (!s.is_empty() && s.len() <= 64 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b' ' || b == b'-')).then(|| s.to_owned())
}

fn font_stack(st: &StyleTable, p: &BTreeMap<String, String>) -> Option<String> {
    let mut fam: Option<String> = None;
    let mut generic: Option<&'static str> = None;
    if let Some(fn_name) = p.get("style:font-name") {
        if let Some(f) = st.fonts.get(fn_name) {
            fam = f.family.as_deref().and_then(font_name_safe).or_else(|| font_name_safe(fn_name));
            generic = f.generic.as_deref().and_then(|g| match g {
                "roman" => Some("serif"),
                "swiss" | "system" => Some("sans-serif"),
                "modern" => Some("monospace"),
                "script" => Some("cursive"),
                "decorative" => Some("fantasy"),
                _ => None,
            });
        } else {
            fam = font_name_safe(fn_name);
        }
    }
    if fam.is_none() {
        fam = p.get("fo:font-family").and_then(|s| font_name_safe(s));
    }
    let fam = fam?;
    match fam.as_str() {
        "Liberation Serif" => Some("\"Liberation Serif\", \"Times New Roman\", Times, serif".into()),
        "Liberation Sans" => Some("\"Liberation Sans\", Arial, Helvetica, sans-serif".into()),
        "Liberation Mono" => Some("\"Liberation Mono\", \"Courier New\", Courier, monospace".into()),
        _ => Some(format!("\"{fam}\", {}", generic.unwrap_or("serif"))),
    }
}

pub fn css_from_props(st: &StyleTable, p: &BTreeMap<String, String>) -> String {
    let mut out = Vec::new();
    let mut put = |k: &str, v: Option<String>| {
        if let Some(val) = v {
            out.push(format!("{k}:{val}"));
        }
    };
    put("font-family", font_stack(st, p));
    put("font-size", p.get("fo:font-size").and_then(|v| css_length(v, true, false)));
    put("font-weight", p.get("fo:font-weight").filter(|v| matches!(v.as_str(), "normal" | "bold" | "100" | "200" | "300" | "400" | "500" | "600" | "700" | "800" | "900")).cloned());
    put("font-style", p.get("fo:font-style").filter(|v| matches!(v.as_str(), "normal" | "italic" | "oblique")).cloned());
    put("color", p.get("fo:color").and_then(|v| css_color(v)));
    put("background-color", p.get("fo:background-color").and_then(|v| css_color(v)));
    for side in ["top", "bottom", "left", "right"] {
        let key = format!("fo:margin-{side}");
        put(&format!("margin-{side}"), p.get(&key).and_then(|v| css_length(v, true, true)));
    }
    put("text-indent", p.get("fo:text-indent").and_then(|v| css_length(v, true, true)));
    if let Some(lh) = p.get("fo:line-height") {
        put("line-height", if lh == "normal" { Some("normal".into()) } else { css_length(lh, true, false) });
    }
    if let Some(ta) = p.get("fo:text-align") {
        let mapped = match ta.as_str() {
            "start" => Some("left"),
            "end" => Some("right"),
            "left" | "right" | "center" | "justify" => Some(ta.as_str()),
            _ => None,
        };
        put("text-align", mapped.map(String::from));
    }
    let mut deco = Vec::new();
    if let Some(ul) = p.get("style:text-underline-style")
        && !ul.is_empty() && ul != "none" && ul.bytes().all(|b| b.is_ascii_lowercase() || b == b'-') {
            deco.push("underline");
        }
    if let Some(lt) = p.get("style:text-line-through-style")
        && !lt.is_empty() && lt != "none" && lt.bytes().all(|b| b.is_ascii_lowercase() || b == b'-') {
            deco.push("line-through");
        }
    if !deco.is_empty() {
        put("text-decoration", Some(deco.join(" ")));
    }
    put("text-transform", p.get("fo:text-transform").filter(|v| matches!(v.as_str(), "none" | "uppercase" | "lowercase" | "capitalize")).cloned());
    put("font-variant", p.get("fo:font-variant").filter(|v| matches!(v.as_str(), "normal" | "small-caps")).cloned());
    if let Some(ls) = p.get("fo:letter-spacing") {
        put("letter-spacing", if ls == "normal" { Some("normal".into()) } else { css_length(ls, false, true) });
    }
    out.join(";")
}

pub fn style_css(st: &StyleTable, family: &str, name: &str) -> String {
    let mut p = st.resolve(family, Some(name), "style:text-properties");
    if family == "paragraph" {
        for (k, v) in st.resolve(family, Some(name), "style:paragraph-properties") {
            p.insert(k, v);
        }
    }
    css_from_props(st, &p)
}

pub fn print_css(l: &PageLayout) -> String {
    fn m(v: &Option<String>) -> &str {
        v.as_deref().unwrap_or("2cm")
    }
    let size = match (&l.width, &l.height) {
        (Some(w), Some(h)) => format!("{w} {h}"),
        _ => "letter".into(),
    };
    format!(
        "@page{{size:{size};margin:{} {} {} {}}}\
         @media print{{html,body{{background:none}}.lw-sheet{{max-width:none!important;padding:0!important;box-shadow:none}}\
         .lw-doc .lw-pb{{break-before:page;border:0;margin:0;padding:0}}.lw-doc .lw-pb::before,.lw-doc .fodt-op::before{{display:none}}\
         .lw-doc .fodt-op{{border:0;background:none;padding:0}}}}",
        m(&l.margin_top),
        m(&l.margin_right),
        m(&l.margin_bottom),
        m(&l.margin_left),
    )
}

// ---------------------------------------------------------------- AST & parse.js

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkMark {
    pub href: String,
    pub xattrs: Vec<(String, String)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpanStyleMark {
    pub name: Option<String>,
    pub rest: Vec<(String, String)>,
    pub xattrs: Vec<(String, String)>,
    pub extra: Vec<(String, String)>,
    pub other: BTreeMap<String, BTreeMap<String, String>>,
    pub opaque: String,
    pub unknown: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Marks {
    pub link: Option<LinkMark>,
    pub char_style: Option<String>,
    pub span_style: Option<SpanStyleMark>,
    pub strong: Option<Vec<(String, String)>>,
    pub em: Option<Vec<(String, String)>>,
    pub underline: Option<Vec<(String, String)>>,
    pub strike: Option<Vec<(String, String)>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[allow(clippy::enum_variant_names)]
pub enum Inline {
    Text { text: String, marks: Marks },
    HardBreak { src: Option<(usize, usize)>, marks: Marks },
    OpaqueInline { src: Option<(usize, usize)>, raw: String, name: String, label: String, marks: Marks },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListItem {
    pub src: Option<(usize, usize)>,
    pub xattrs: Vec<(String, String)>,
    pub header: bool,
    pub blocks: Vec<Block>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TablePre {
    pub text: String,
    pub end: usize,
    pub cols: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableHdr {
    pub start: usize,
    pub end: usize,
    pub open_end: usize,
    pub tag: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableCell {
    pub src: Option<(usize, usize)>,
    pub xattrs: Vec<(String, String)>,
    pub blocks: Vec<Block>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableRow {
    pub src: Option<(usize, usize)>,
    pub xattrs: Vec<(String, String)>,
    pub header: bool,
    pub cells: Vec<TableCell>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[allow(clippy::enum_variant_names)]
pub enum Block {
    Paragraph {
        src: Option<(usize, usize)>,
        xattrs: Vec<(String, String)>,
        style: Option<String>,
        page_break: bool,
        quote: bool,
        placeholder: bool,
        inlines: Vec<Inline>,
    },
    Heading {
        src: Option<(usize, usize)>,
        xattrs: Vec<(String, String)>,
        style: Option<String>,
        page_break: bool,
        quote: bool,
        level: u8,
        inlines: Vec<Inline>,
    },
    List {
        src: Option<(usize, usize)>,
        xattrs: Vec<(String, String)>,
        items: Vec<ListItem>,
    },
    Table {
        src: Option<(usize, usize)>,
        xattrs: Vec<(String, String)>,
        pre: Option<TablePre>,
        hdr: Option<TableHdr>,
        rows: Vec<TableRow>,
    },
    Section {
        src: Option<(usize, usize)>,
        xattrs: Vec<(String, String)>,
        blocks: Vec<Block>,
    },
    OpaqueBlock {
        src: Option<(usize, usize)>,
        raw: String,
        name: String,
        label: String,
    },
}

#[derive(Clone, Debug)]
struct Gap {
    gap: String,
    prev_end: usize,
}

#[derive(Clone, Debug)]
pub struct BaseDoc {
    pub src: String,
    pub head: String,
    pub tail: String,
    pub styles: StyleTable,
    pub text_start: usize,
    pub text_open_end: usize,
    orig_blocks: HashMap<usize, Block>,
    orig_items: HashMap<usize, ListItem>,
    orig_rows: HashMap<usize, TableRow>,
    orig_cells: HashMap<usize, TableCell>,
    gaps: HashMap<usize, Gap>,
    tails: HashMap<usize, Gap>,
    opens: HashMap<usize, usize>,
    orig_unbalanced: HashSet<String>,
}

#[derive(Clone, Debug)]
pub struct Doc {
    pub blocks: Vec<Block>,
    pub styles: StyleTable,
    pub layout: PageLayout,
    pub tracking: bool,
    pub macros: bool,
    pub base: std::sync::Arc<BaseDoc>,
}

fn is_zero_width(name: &str) -> bool {
    name == "#"
        || name.starts_with("text:bookmark")
        || name.starts_with("text:reference-mark")
        || name.starts_with("text:change")
        || name.starts_with("office:annotation")
        || name == "text:soft-page-break"
}

fn is_ws_only(s: &str) -> bool {
    s.bytes().all(|b| matches!(b, b' ' | b'\t' | b'\r' | b'\n'))
}

fn has_macros(el: Option<&XmlEl>) -> bool {
    fn walk(e: &XmlEl) -> bool {
        for k in e.elements() {
            if k.name.starts_with("ooo:library-")
                || k.name.starts_with("ooo:module")
                || k.name.starts_with("script:event-listener")
                || k.name.starts_with("office:event-listener")
                || k.name.starts_with("presentation:event-listener")
            {
                return true;
            }
            if walk(k) {
                return true;
            }
        }
        false
    }
    el.is_some_and(walk)
}

fn opaque_label(src: &str, el: &XmlEl) -> String {
    let n = el.name.as_str();
    if n == "text:note" {
        return el.child("text:note-citation").map(|c| text_of(src, c)).unwrap_or_default();
    }
    if n.starts_with("office:annotation")
        || n.starts_with("text:bookmark")
        || n.starts_with("text:reference-mark")
        || n.starts_with("text:change")
        || n.starts_with("text:soft-page-break")
        || n.starts_with("draw:")
        || n.starts_with("office:")
        || matches!(n, "text:tracked-changes" | "text:sequence-decls" | "text:user-field-decls" | "text:variable-decls" | "text:dde-connection-decls")
    {
        return String::new();
    }
    let t = collapse_ws(&text_of(src, el)).trim().to_owned();
    if t.chars().count() > 4000 {
        let mut s: String = t.chars().take(4000).collect();
        s.push('\u{2026}');
        s
    } else {
        t
    }
}

struct Parser<'a> {
    src: &'a str,
    st: &'a StyleTable,
    orig_blocks: HashMap<usize, Block>,
    orig_items: HashMap<usize, ListItem>,
    orig_rows: HashMap<usize, TableRow>,
    orig_cells: HashMap<usize, TableCell>,
    gaps: HashMap<usize, Gap>,
    tails: HashMap<usize, Gap>,
    opens: HashMap<usize, usize>,
    spaces: usize,
}

impl<'a> Parser<'a> {
    fn new(src: &'a str, st: &'a StyleTable) -> Self {
        Self {
            src,
            st,
            orig_blocks: HashMap::new(),
            orig_items: HashMap::new(),
            orig_rows: HashMap::new(),
            orig_cells: HashMap::new(),
            gaps: HashMap::new(),
            tails: HashMap::new(),
            opens: HashMap::new(),
            spaces: 0,
        }
    }

    fn mixed(&self, el: &XmlEl) -> bool {
        el.kids.iter().any(|k| match k {
            XmlNode::Text { start, end, .. } => !is_ws_only(&self.src[*start..*end]),
            XmlNode::Pi { .. } | XmlNode::Comment { .. } => true,
            _ => false,
        })
    }

    fn blocks(&mut self, el: &XmlEl) -> Result<Vec<Block>, String> {
        self.opens.insert(el.start, el.open_end);
        let mut out = Vec::new();
        let mut prev_end = el.open_end;
        for k in &el.kids {
            let XmlNode::El(e) = k else { continue };
            let b = self.block(e)?;
            self.gaps.insert(e.start, Gap { gap: self.src[prev_end..e.start].to_owned(), prev_end });
            out.push(b);
            prev_end = e.end;
        }
        self.tails.insert(el.start, Gap { gap: self.src[prev_end..el.close_start].to_owned(), prev_end });
        Ok(out)
    }

    fn opaque_block(&mut self, el: &XmlEl) -> Block {
        let b = Block::OpaqueBlock {
            src: Some((el.start, el.end)),
            raw: self.src[el.start..el.end].to_owned(),
            name: el.name.clone(),
            label: opaque_label(self.src, el),
        };
        self.orig_blocks.insert(el.start, b.clone());
        b
    }

    fn block(&mut self, el: &XmlEl) -> Result<Block, String> {
        match el.name.as_str() {
            "text:p" | "text:h" => self.text_block(el),
            "text:list" => match self.list(el)? {
                Some(b) => Ok(b),
                None => Ok(self.opaque_block(el)),
            },
            "table:table" => match self.table(el)? {
                Some(b) => Ok(b),
                None => Ok(self.opaque_block(el)),
            },
            "text:section" => match self.section(el)? {
                Some(b) => Ok(b),
                None => Ok(self.opaque_block(el)),
            },
            _ => Ok(self.opaque_block(el)),
        }
    }

    fn text_block(&mut self, el: &XmlEl) -> Result<Block, String> {
        let style = el.attr("text:style-name");
        let page_break = self.st.breaks_page(style.as_deref());
        let quote = self.st.is_quote(style.as_deref());
        let inlines = self.inlines(el)?;
        let b = if el.name == "text:h" {
            let lv = el.attr("text:outline-level").and_then(|s| s.parse::<u8>().ok()).filter(|&n| n > 0).unwrap_or(1).min(6);
            Block::Heading { src: Some((el.start, el.end)), xattrs: el.attrs.clone(), style, page_break, quote, level: lv, inlines }
        } else {
            Block::Paragraph { src: Some((el.start, el.end)), xattrs: el.attrs.clone(), style, page_break, quote, placeholder: false, inlines }
        };
        self.orig_blocks.insert(el.start, b.clone());
        Ok(b)
    }

    fn list(&mut self, el: &XmlEl) -> Result<Option<Block>, String> {
        if self.mixed(el) {
            return Ok(None);
        }
        self.opens.insert(el.start, el.open_end);
        let mut items = Vec::new();
        let mut prev_end = el.open_end;
        for k in &el.kids {
            let XmlNode::El(e) = k else { continue };
            if e.name != "text:list-item" && e.name != "text:list-header" {
                return Ok(None);
            }
            if self.mixed(e) {
                return Ok(None);
            }
            let kids = self.blocks(e)?;
            if kids.is_empty() {
                return Ok(None);
            }
            self.gaps.insert(e.start, Gap { gap: self.src[prev_end..e.start].to_owned(), prev_end });
            let item = ListItem { src: Some((e.start, e.end)), xattrs: e.attrs.clone(), header: e.name == "text:list-header", blocks: kids };
            self.orig_items.insert(e.start, item.clone());
            items.push(item);
            prev_end = e.end;
        }
        if items.is_empty() {
            return Ok(None);
        }
        self.tails.insert(el.start, Gap { gap: self.src[prev_end..el.close_start].to_owned(), prev_end });
        let b = Block::List { src: Some((el.start, el.end)), xattrs: el.attrs.clone(), items };
        self.orig_blocks.insert(el.start, b.clone());
        Ok(Some(b))
    }

    fn section(&mut self, el: &XmlEl) -> Result<Option<Block>, String> {
        if self.mixed(el) {
            return Ok(None);
        }
        if el.elements().any(|k| k.name == "text:section-source" || k.name == "office:dde-source") {
            return Ok(None);
        }
        let kids = self.blocks(el)?;
        if kids.is_empty() {
            return Ok(None);
        }
        let b = Block::Section { src: Some((el.start, el.end)), xattrs: el.attrs.clone(), blocks: kids };
        self.orig_blocks.insert(el.start, b.clone());
        Ok(Some(b))
    }

    fn table_row(&mut self, r: &XmlEl, header: bool, prev: usize) -> Result<Option<TableRow>, String> {
        if r.name != "table:table-row" || self.mixed(r) || r.attr("table:number-rows-repeated").is_some() {
            return Ok(None);
        }
        self.opens.insert(r.start, r.open_end);
        let mut cells = Vec::new();
        let mut pe = r.open_end;
        for k in &r.kids {
            let XmlNode::El(c) = k else { continue };
            if c.name != "table:table-cell" || self.mixed(c) {
                return Ok(None);
            }
            if ["table:number-columns-spanned", "table:number-rows-spanned", "table:number-columns-repeated"].iter().any(|a| c.attr(a).is_some()) {
                return Ok(None);
            }
            let kids = self.blocks(c)?;
            if kids.is_empty() {
                return Ok(None);
            }
            self.gaps.insert(c.start, Gap { gap: self.src[pe..c.start].to_owned(), prev_end: pe });
            let cell = TableCell { src: Some((c.start, c.end)), xattrs: c.attrs.clone(), blocks: kids };
            self.orig_cells.insert(c.start, cell.clone());
            cells.push(cell);
            pe = c.end;
        }
        if cells.is_empty() {
            return Ok(None);
        }
        self.tails.insert(r.start, Gap { gap: self.src[pe..r.close_start].to_owned(), prev_end: pe });
        self.gaps.insert(r.start, Gap { gap: self.src[prev..r.start].to_owned(), prev_end: prev });
        let row = TableRow { src: Some((r.start, r.end)), xattrs: r.attrs.clone(), header, cells };
        self.orig_rows.insert(r.start, row.clone());
        Ok(Some(row))
    }

    fn table(&mut self, el: &XmlEl) -> Result<Option<Block>, String> {
        if self.mixed(el) {
            return Ok(None);
        }
        let ks: Vec<&XmlEl> = el.elements().collect();
        let mut idx = 0;
        while idx < ks.len() && ks[idx].name == "table:table-column" {
            idx += 1;
        }
        let pre_end = if idx > 0 { ks[idx - 1].end } else { el.open_end };
        let mut hdr = None;
        let mut rows = Vec::new();
        let mut prev_end = pre_end;
        while idx < ks.len() {
            let k = ks[idx];
            idx += 1;
            if k.name == "table:table-header-rows" {
                if hdr.is_some() || !rows.is_empty() || self.mixed(k) {
                    return Ok(None);
                }
                let mut pe = k.open_end;
                for r in k.elements() {
                    let Some(row) = self.table_row(r, true, pe)? else { return Ok(None) };
                    rows.push(row);
                    pe = r.end;
                }
                if rows.is_empty() {
                    return Ok(None);
                }
                self.tails.insert(k.start, Gap { gap: self.src[pe..k.close_start].to_owned(), prev_end: pe });
                self.gaps.insert(k.start, Gap { gap: self.src[prev_end..k.start].to_owned(), prev_end });
                hdr = Some(TableHdr { start: k.start, end: k.end, open_end: k.open_end, tag: self.src[k.start..k.open_end].to_owned() });
                prev_end = k.end;
                continue;
            }
            let Some(row) = self.table_row(k, false, prev_end)? else { return Ok(None) };
            rows.push(row);
            prev_end = k.end;
        }
        if rows.is_empty() {
            return Ok(None);
        }
        self.tails.insert(el.start, Gap { gap: self.src[prev_end..el.close_start].to_owned(), prev_end });
        let width = rows[0].cells.len();
        if rows.iter().any(|r| r.cells.len() != width) {
            return Ok(None);
        }
        let b = Block::Table {
            src: Some((el.start, el.end)),
            xattrs: el.attrs.clone(),
            pre: Some(TablePre { text: self.src[el.open_end..pre_end].to_owned(), end: pre_end, cols: width }),
            hdr,
            rows,
        };
        self.orig_blocks.insert(el.start, b.clone());
        Ok(Some(b))
    }

    fn inlines(&mut self, el: &XmlEl) -> Result<Vec<Inline>, String> {
        let mut out = Vec::new();
        let mut prev_space = false;
        let mut at_start = true;
        self.inlines_into(el, &Marks::default(), &mut out, &mut prev_space, &mut at_start)?;
        Ok(out)
    }

    fn push_text(out: &mut Vec<Inline>, text: String, marks: &Marks) {
        if text.is_empty() {
            return;
        }
        if let Some(Inline::Text { text: prev, marks: pm }) = out.last_mut()
            && pm == marks {
                prev.push_str(&text);
                return;
            }
        out.push(Inline::Text { text, marks: marks.clone() });
    }

    fn inlines_into(&mut self, el: &XmlEl, marks: &Marks, out: &mut Vec<Inline>, prev_space: &mut bool, at_start: &mut bool) -> Result<(), String> {
        for k in &el.kids {
            match k {
                XmlNode::Text { start, end, cdata } => {
                    let raw = if *cdata { self.src[*start + 9..*end - 3].to_owned() } else { decode(&self.src[*start..*end]) };
                    let mut collapsed = String::with_capacity(raw.len());
                    let mut in_ws = false;
                    for c in raw.chars() {
                        if matches!(c, ' ' | '\t' | '\r' | '\n') {
                            if !in_ws {
                                collapsed.push(' ');
                                in_ws = true;
                            }
                        } else {
                            collapsed.push(c);
                            in_ws = false;
                        }
                    }
                    let slice = if collapsed.starts_with(' ') && (*prev_space || *at_start) { &collapsed[1..] } else { &collapsed[..] };
                    if slice.is_empty() {
                        continue;
                    }
                    *prev_space = slice.ends_with(' ');
                    *at_start = false;
                    Self::push_text(out, slice.to_owned(), marks);
                }
                XmlNode::Pi { start, end } | XmlNode::Comment { start, end } | XmlNode::Doctype { start, end } => {
                    out.push(Inline::OpaqueInline {
                        src: Some((*start, *end)),
                        raw: self.src[*start..*end].to_owned(),
                        name: "#".into(),
                        label: String::new(),
                        marks: marks.clone(),
                    });
                }
                XmlNode::El(e) => {
                    let plain = e.attrs.is_empty();
                    if e.name == "text:s" && (plain || (e.attrs.len() == 1 && e.attrs[0].0 == "text:c")) {
                        let c = e.attr("text:c").and_then(|v| v.parse::<usize>().ok()).unwrap_or(1).clamp(1, 100_000);
                        self.spaces += c;
                        if self.spaces > LIMIT_SPACES {
                            return Err("it spells out more than a million spaces".into());
                        }
                        Self::push_text(out, " ".repeat(c), marks);
                        *prev_space = false;
                        *at_start = false;
                    } else if e.name == "text:tab" && plain {
                        Self::push_text(out, "\t".into(), marks);
                        *prev_space = false;
                        *at_start = false;
                    } else if e.name == "text:line-break" && plain {
                        out.push(Inline::HardBreak { src: Some((e.start, e.end)), marks: marks.clone() });
                        *prev_space = false;
                        *at_start = false;
                    } else if e.name == "text:span" && !Self::mixed_block(e) {
                        let next_marks = self.span_marks(e, marks);
                        self.inlines_into(e, &next_marks, out, prev_space, at_start)?;
                    } else if e.name == "text:a" && !Self::mixed_block(e) {
                        let mut next_marks = marks.clone();
                        next_marks.link = Some(LinkMark { href: e.attr("xlink:href").unwrap_or_default(), xattrs: e.attrs.clone() });
                        self.inlines_into(e, &next_marks, out, prev_space, at_start)?;
                    } else {
                        out.push(Inline::OpaqueInline {
                            src: Some((e.start, e.end)),
                            raw: self.src[e.start..e.end].to_owned(),
                            name: e.name.clone(),
                            label: opaque_label(self.src, e),
                            marks: marks.clone(),
                        });
                        if !is_zero_width(&e.name) {
                            *prev_space = false;
                            *at_start = false;
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn mixed_block(el: &XmlEl) -> bool {
        el.elements().any(|k| matches!(k.name.as_str(), "text:p" | "text:h" | "text:list"))
    }

    fn span_marks(&self, el: &XmlEl, outer: &Marks) -> Marks {
        let name = el.attr("text:style-name");
        let xattrs: Vec<(String, String)> = el.attrs.iter().filter(|(k, _)| k != "text:style-name").cloned().collect();
        let merge_pairs = |base: &[(String, String)], over: &[(String, String)]| -> Vec<(String, String)> {
            let mut out = base.to_vec();
            for (k, v) in over {
                if let Some(slot) = out.iter_mut().find(|(ek, _)| ek == k) {
                    slot.1 = v.clone();
                } else {
                    out.push((k.clone(), v.clone()));
                }
            }
            out
        };
        let outer_ss = outer.span_style.as_ref();
        let merged_xattrs = outer_ss.map_or_else(|| xattrs.clone(), |ss| merge_pairs(&ss.xattrs, &xattrs));
        let mut marks = outer.clone();
        let s = name.as_deref().and_then(|n| self.st.lookup("text", n));
        let Some(s) = s else {
            let mut ss = outer_ss.cloned().unwrap_or_default();
            ss.name = name;
            ss.xattrs = merged_xattrs;
            ss.unknown = true;
            marks.span_style = Some(ss);
            return marks;
        };
        if !s.auto {
            marks.char_style = Some(s.name.clone());
            if !merged_xattrs.is_empty() || outer_ss.is_some() {
                let mut ss = outer_ss.cloned().unwrap_or_default();
                ss.name = None;
                ss.xattrs = merged_xattrs;
                marks.span_style = Some(ss);
            }
            return marks;
        }
        if let Some(p) = &s.parent {
            marks.char_style = Some(p.clone());
        }
        let tp = s.props.get("style:text-properties");
        let mut rest: BTreeMap<String, String> = outer_ss.map(|ss| ss.rest.iter().cloned().collect()).unwrap_or_default();
        let on_strong = tp.and_then(|m| m.get("fo:font-weight")).is_some_and(|v| matches!(v.as_str(), "bold" | "600" | "700" | "800" | "900"));
        let on_em = tp.and_then(|m| m.get("fo:font-style")).is_some_and(|v| matches!(v.as_str(), "italic" | "oblique"));
        let on_ul = tp.and_then(|m| m.get("style:text-underline-style")).is_some_and(|v| v != "none");
        let on_st = tp.and_then(|m| m.get("style:text-line-through-style")).is_some_and(|v| v != "none");
        let (mut g_strong, mut g_em, mut g_ul, mut g_st) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let (mut has_strong_k, mut has_em_k, mut has_ul_k, mut has_st_k) = (false, false, false, false);
        if let Some(m) = tp {
            for (k, v) in m {
                if k.contains("font-weight") {
                    has_strong_k = true;
                    if on_strong { g_strong.push((k.clone(), v.clone())); } else { rest.insert(k.clone(), v.clone()); }
                } else if k.contains("font-style") {
                    has_em_k = true;
                    if on_em { g_em.push((k.clone(), v.clone())); } else { rest.insert(k.clone(), v.clone()); }
                } else if k.starts_with("style:text-underline-") {
                    has_ul_k = true;
                    if on_ul { g_ul.push((k.clone(), v.clone())); } else { rest.insert(k.clone(), v.clone()); }
                } else if k.starts_with("style:text-line-through-") {
                    has_st_k = true;
                    if on_st { g_st.push((k.clone(), v.clone())); } else { rest.insert(k.clone(), v.clone()); }
                } else {
                    rest.insert(k.clone(), v.clone());
                }
            }
        }
        if on_strong { marks.strong = Some(g_strong); } else if has_strong_k { marks.strong = None; }
        if on_em { marks.em = Some(g_em); } else if has_em_k { marks.em = None; }
        if on_ul { marks.underline = Some(g_ul); } else if has_ul_k { marks.underline = None; }
        if on_st { marks.strike = Some(g_st); } else if has_st_k { marks.strike = None; }
        let mut other = outer_ss.map(|ss| ss.other.clone()).unwrap_or_default();
        for (k, v) in &s.props {
            if k != "style:text-properties" {
                let entry = other.entry(k.clone()).or_default();
                for (pk, pv) in v {
                    entry.insert(pk.clone(), pv.clone());
                }
            }
        }
        let extra = outer_ss.map_or_else(|| s.extra.clone(), |ss| merge_pairs(&ss.extra, &s.extra));
        let opaque = match outer_ss.map(|ss| ss.opaque.as_str()).filter(|o| !o.is_empty()) {
            Some(o) if s.opaque.is_empty() => o.to_owned(),
            Some(o) => format!("{o}{}", s.opaque),
            None => s.opaque.clone(),
        };
        marks.span_style = Some(SpanStyleMark {
            name: Some(s.name.clone()),
            rest: rest.into_iter().collect(),
            xattrs: merged_xattrs,
            extra,
            other,
            opaque,
            unknown: false,
        });
        marks
    }
}

/// Parse flat ODT XML into an editable `Doc`.
pub fn parse_fodt(text: &str) -> Result<Doc, String> {
    let root = parse_xml(text)?;
    let doc = root.elements().find(|e| e.name == "office:document").ok_or_else(|| "not a flat ODT document (no office:document)".to_owned())?;
    let body = doc.child("office:body");
    let otext = body.and_then(|b| b.child("office:text")).filter(|t| !t.empty).ok_or_else(|| "not a text document (no office:text)".to_owned())?;
    let mut st = read_styles(text, doc);
    // Ignore <office:automatic-styles> placed after <office:text> so head() never slices past head.len().
    if st.auto_close.is_some_and(|c| c > otext.start) {
        st.auto_close = None;
    }
    if st.auto_empty.is_some_and(|(s, e)| s >= otext.start || e > otext.start) {
        st.auto_empty = None;
    }
    let mut parser = Parser::new(text, &st);
    let mut blocks = parser.blocks(otext)?;
    if blocks.is_empty() {
        blocks.push(Block::Paragraph {
            src: None,
            xattrs: Vec::new(),
            style: None,
            page_break: false,
            quote: false,
            placeholder: true,
            inlines: Vec::new(),
        });
    }
    let tracking = otext.child("text:tracked-changes").is_some_and(|tc| tc.attr("text:track-changes").as_deref() != Some("false"));
    let macros = has_macros(doc.child("office:scripts"));
    let head = text[..otext.open_end].to_owned();
    let tail = text[otext.close_start..].to_owned();
    let layout = st.page_layout();
    let orig_unbalanced = unbalanced(&blocks);
    let base = std::sync::Arc::new(BaseDoc {
        src: text.to_owned(),
        head,
        tail,
        styles: st.clone(),
        text_start: otext.start,
        text_open_end: otext.open_end,
        orig_blocks: parser.orig_blocks,
        orig_items: parser.orig_items,
        orig_rows: parser.orig_rows,
        orig_cells: parser.orig_cells,
        gaps: parser.gaps,
        tails: parser.tails,
        opens: parser.opens,
        orig_unbalanced,
    });
    Ok(Doc { blocks, styles: st, layout, tracking, macros, base })
}

// ---------------------------------------------------------------- paired markers & serialize.js

const PAIR_TAGS: &[&str] = &[
    "text:bookmark-start",
    "text:bookmark-end",
    "text:reference-mark-start",
    "text:reference-mark-end",
    "text:change-start",
    "text:change-end",
    "office:annotation-end",
    "office:annotation",
];

fn scan_pairs(raw: &str, count: &mut HashMap<String, i64>) {
    let mut i = 0;
    while let Some(rel) = raw[i..].find('<') {
        let lt = i + rel;
        let after_lt = &raw[lt..];
        if let Some(after) = after_lt.strip_prefix("<!--") {
            let Some(end) = after.find("-->") else { break };
            i = lt + 4 + end + 3;
            continue;
        }
        if let Some(after) = after_lt.strip_prefix("<![CDATA[") {
            let Some(end) = after.find("]]>") else { break };
            i = lt + 9 + end + 3;
            continue;
        }
        if let Some(after) = after_lt.strip_prefix("<?") {
            let Some(end) = after.find("?>") else { break };
            i = lt + 2 + end + 2;
            continue;
        }
        let Some(end) = crate::odf::tag_end(raw, lt) else { break };
        let rest = &raw[lt + 1..end - 1];
        let matched = PAIR_TAGS.iter().copied().find(|tag| {
            rest.starts_with(tag)
                && rest.as_bytes().get(tag.len()).is_none_or(|&b| is_ws_byte(b) || b == b'/')
        });
        if let Some(el) = matched {
            let attrs_part = &rest[el.len()..];
            let an = match el {
                "text:change-start" | "text:change-end" => "text:change-id",
                "office:annotation" | "office:annotation-end" => "office:name",
                _ => "text:name",
            };
            if let Some(val) = extract_attr_from_tag(attrs_part, an) {
                let kind = el.strip_suffix("-start").or_else(|| el.strip_suffix("-end")).unwrap_or(el);
                let key = format!("{kind} \"{val}\"");
                let delta = if el.ends_with("-end") { -1 } else { 1 };
                *count.entry(key).or_insert(0) += delta;
            }
        }
        i = end;
    }
}

fn extract_attr_from_tag(tag_rest: &str, attr_name: &str) -> Option<String> {
    let bytes = tag_rest.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && is_ws_byte(bytes[i]) {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] == b'/' || bytes[i] == b'>' {
            break;
        }
        let a0 = i;
        while i < bytes.len() && is_name_byte(bytes[i]) {
            i += 1;
        }
        let name = &tag_rest[a0..i];
        while i < bytes.len() && is_ws_byte(bytes[i]) {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'=' {
            break;
        }
        i += 1;
        while i < bytes.len() && is_ws_byte(bytes[i]) {
            i += 1;
        }
        if i >= bytes.len() || (bytes[i] != b'"' && bytes[i] != b'\'') {
            break;
        }
        let q = bytes[i] as char;
        let v0 = i + 1;
        let rel = tag_rest[v0..].find(q)?;
        let val = &tag_rest[v0..v0 + rel];
        if name == attr_name {
            return Some(decode(val));
        }
        i = v0 + rel + 1;
    }
    None
}

fn walk_pairs(blocks: &[Block], count: &mut HashMap<String, i64>) {
    for b in blocks {
        match b {
            Block::OpaqueBlock { raw, .. } => scan_pairs(raw, count),
            Block::Paragraph { inlines, .. } | Block::Heading { inlines, .. } => {
                for inl in inlines {
                    if let Inline::OpaqueInline { raw, .. } = inl {
                        scan_pairs(raw, count);
                    }
                }
            }
            Block::List { items, .. } => {
                for it in items {
                    walk_pairs(&it.blocks, count);
                }
            }
            Block::Table { rows, .. } => {
                for r in rows {
                    for c in &r.cells {
                        walk_pairs(&c.blocks, count);
                    }
                }
            }
            Block::Section { blocks, .. } => walk_pairs(blocks, count),
        }
    }
}

pub fn unbalanced(blocks: &[Block]) -> HashSet<String> {
    let mut count = HashMap::new();
    walk_pairs(blocks, &mut count);
    count.into_iter().filter(|(_, c)| *c != 0).map(|(k, _)| k).collect()
}

/// Minimal-diff serializer: copies untouched spans verbatim, appends new automatic
/// styles to `<office:automatic-styles>`, and refuses newly unbalanced paired markers.
pub fn serialize_fodt(doc: &Doc) -> Result<String, String> {
    for k in unbalanced(&doc.blocks) {
        if !doc.base.orig_unbalanced.contains(&k) {
            let short = k.strip_prefix("text:").or_else(|| k.strip_prefix("office:")).unwrap_or(&k);
            return Err(format!("refused: it would leave {short} without its other half"));
        }
    }
    let mut w = FodtWriter { o: &doc.base, added_lists: &doc.styles.added_lists, reg: AutoRegistry::new(&doc.base.styles) };
    let indent = w.indent_of(doc.base.text_start) + 1;
    let body = w.children_blocks(&doc.blocks, Some(doc.base.text_start), indent, Some(doc.base.text_open_end));
    Ok(format!("{}{}{}", w.head(), body, doc.base.tail))
}

struct FodtWriter<'a> {
    o: &'a BaseDoc,
    added_lists: &'a [String],
    reg: AutoRegistry<'a>,
}

impl<'a> FodtWriter<'a> {
    fn indent_of(&self, start: usize) -> usize {
        let before = &self.o.src[..start];
        let nl = before.rfind('\n').map_or(0, |p| p + 1);
        let lead = &self.o.src[nl..start];
        if lead.bytes().all(|b| b == b' ') { lead.len() } else { 0 }
    }

    fn head(&self) -> String {
        let h = &self.o.head;
        if self.reg.added.is_empty() && self.added_lists.is_empty() {
            return h.clone();
        }
        let mut add = self.added_lists.concat();
        add.push_str(&self.reg.added.concat());
        let st = &self.o.styles;
        if let Some(close) = st.auto_close.filter(|&c| c <= h.len() && h.is_char_boundary(c)) {
            let ls = h[..close].rfind('\n').map_or(0, |p| p + 1);
            let at = if h[ls..close].bytes().all(|b| b == b' ' || b == b'\t') { ls } else { close };
            return format!("{}{}{}{}", &h[..at], if at == ls { "" } else { "\n" }, add, &h[at..]);
        }
        if let Some((start, end)) = st.auto_empty.filter(|&(s, e)| s <= e && e <= h.len() && h.is_char_boundary(s) && h.is_char_boundary(e)) {
            return format!("{}<office:automatic-styles>\n{} </office:automatic-styles>{}", &h[..start], add, &h[end..]);
        }
        let insert_at = h.find("<office:master-styles").or_else(|| h.find("<office:body")).map(|p| {
            let ls = h[..p].rfind('\n').unwrap_or(p);
            if h[ls..p].bytes().all(|b| matches!(b, b'\n' | b' ' | b'\t')) { ls } else { p }
        }).unwrap_or(h.len());
        format!("{}\n <office:automatic-styles>\n{} </office:automatic-styles>{}", &h[..insert_at], add, &h[insert_at..])
    }

    fn sep(&self, src: Option<(usize, usize)>, prev: Option<usize>, indent: usize) -> String {
        if let (Some((s, _)), Some(p)) = (src, prev)
            && let Some(g) = self.o.gaps.get(&s)
                && g.prev_end == p {
                    return g.gap.clone();
                }
        format!("\n{}", " ".repeat(indent))
    }

    fn tail(&self, start: Option<usize>, prev: Option<usize>, indent: usize) -> String {
        if let (Some(s), Some(p)) = (start, prev)
            && let Some(t) = self.o.tails.get(&s)
                && t.prev_end == p {
                    return t.gap.clone();
                }
        format!("\n{}", " ".repeat(indent.saturating_sub(1)))
    }

    fn open_end(&self, src: Option<(usize, usize)>) -> Option<usize> {
        src.and_then(|(s, _)| self.o.opens.get(&s).copied())
    }

    fn block_src(b: &Block) -> Option<(usize, usize)> {
        match b {
            Block::Paragraph { src, .. }
            | Block::Heading { src, .. }
            | Block::List { src, .. }
            | Block::Table { src, .. }
            | Block::Section { src, .. }
            | Block::OpaqueBlock { src, .. } => *src,
        }
    }

    fn same_block(&self, b: &Block) -> bool {
        let Some((s, _)) = Self::block_src(b) else { return false };
        self.o.orig_blocks.get(&s) == Some(b)
    }

    fn children_blocks(&mut self, blocks: &[Block], cont_start: Option<usize>, indent: usize, mut prev: Option<usize>) -> String {
        let mut out = String::new();
        for b in blocks {
            if matches!(b, Block::Paragraph { placeholder: true, page_break: false, inlines, .. } if inlines.is_empty()) {
                continue;
            }
            let src = Self::block_src(b);
            out.push_str(&self.sep(src, prev, indent));
            out.push_str(&self.write_block(b, indent));
            prev = src.map(|(_, e)| e);
        }
        out.push_str(&self.tail(cont_start, prev, indent));
        out
    }

    fn write_block(&mut self, b: &Block, indent: usize) -> String {
        if let Block::OpaqueBlock { raw, .. } = b {
            return raw.clone();
        }
        if self.same_block(b) {
            let (s, e) = Self::block_src(b).unwrap();
            return self.o.src[s..e].to_owned();
        }
        match b {
            Block::Paragraph { xattrs, style, page_break, inlines, .. } => self.write_text_block("text:p", xattrs, style.as_deref(), *page_break, None, inlines),
            Block::Heading { xattrs, style, page_break, level, inlines, .. } => self.write_text_block("text:h", xattrs, style.as_deref(), *page_break, Some(*level), inlines),
            Block::List { src, xattrs, items } => {
                let mut out = open_tag("text:list", xattrs, false);
                let mut prev = self.open_end(*src);
                for it in items {
                    out.push_str(&self.sep(it.src, prev, indent + 1));
                    if it.src.and_then(|(s, _)| self.o.orig_items.get(&s)) == Some(it) {
                        let (s, e) = it.src.unwrap();
                        out.push_str(&self.o.src[s..e]);
                    } else {
                        let tag = if it.header { "text:list-header" } else { "text:list-item" };
                        out.push_str(&open_tag(tag, &it.xattrs, false));
                        out.push_str(&self.children_blocks(&it.blocks, it.src.map(|(s, _)| s), indent + 2, self.open_end(it.src)));
                        out.push_str(&format!("</{tag}>"));
                    }
                    prev = it.src.map(|(_, e)| e);
                }
                out.push_str(&self.tail(src.map(|(s, _)| s), prev, indent + 1));
                out.push_str("</text:list>");
                out
            }
            Block::Section { src, xattrs, blocks } => {
                let mut out = open_tag("text:section", xattrs, false);
                out.push_str(&self.children_blocks(blocks, src.map(|(s, _)| s), indent + 1, self.open_end(*src)));
                out.push_str("</text:section>");
                out
            }
            Block::Table { src, xattrs, pre, hdr, rows } => self.write_table(*src, xattrs, pre.as_ref(), hdr.as_ref(), rows, indent),
            Block::OpaqueBlock { raw, .. } => raw.clone(),
        }
    }

    fn write_table(&mut self, src: Option<(usize, usize)>, xattrs: &[(String, String)], pre: Option<&TablePre>, hdr: Option<&TableHdr>, rows: &[TableRow], indent: usize) -> String {
        let start = src.map(|(s, _)| s);
        let mut out = open_tag("table:table", xattrs, false);
        let w = rows.first().map_or(1, |r| r.cells.len().max(1));
        let mut prev = if let Some(p) = pre.filter(|p| p.cols == w) {
            out.push_str(&p.text);
            Some(p.end)
        } else {
            out.push('\n');
            out.push_str(&" ".repeat(indent + 1));
            if w > 1 {
                out.push_str(&format!("<table:table-column table:number-columns-repeated=\"{w}\"/>"));
            } else {
                out.push_str("<table:table-column/>");
            }
            None
        };
        let has_hdr = rows.first().is_some_and(|r| r.header);
        let mut body_start_idx = 0usize;
        if has_hdr {
            out.push_str(&self.sep(hdr.map(|h| (h.start, h.end)), prev, indent + 1));
            out.push_str(hdr.map_or("<table:table-header-rows>", |h| h.tag.as_str()));
            let mut hp = hdr.map(|h| h.open_end);
            for r in rows {
                if !r.header {
                    break;
                }
                body_start_idx += 1;
                out.push_str(&self.sep(r.src, hp, indent + 2));
                out.push_str(&self.write_table_row(r, indent + 2));
                hp = r.src.map(|(_, e)| e);
            }
            out.push_str(&self.tail(hdr.map(|h| h.start), hp, indent + 2));
            out.push_str("</table:table-header-rows>");
            prev = hdr.map(|h| h.end);
            if let Some(h) = hdr
                && self.o.tails.get(&h.start).map(|t| t.prev_end) != hp {
                    prev = None;
                }
        }
        for r in &rows[body_start_idx..] {
            out.push_str(&self.sep(r.src, prev, indent + 1));
            out.push_str(&self.write_table_row(r, indent + 1));
            prev = r.src.map(|(_, e)| e);
        }
        out.push_str(&self.tail(start, prev, indent + 1));
        out.push_str("</table:table>");
        out
    }

    fn write_table_row(&mut self, r: &TableRow, indent: usize) -> String {
        if r.src.and_then(|(s, _)| self.o.orig_rows.get(&s)) == Some(r) {
            let (s, e) = r.src.unwrap();
            return self.o.src[s..e].to_owned();
        }
        let mut out = open_tag("table:table-row", &r.xattrs, false);
        let mut prev = self.open_end(r.src);
        for c in &r.cells {
            out.push_str(&self.sep(c.src, prev, indent + 1));
            if c.src.and_then(|(s, _)| self.o.orig_cells.get(&s)) == Some(c) {
                let (s, e) = c.src.unwrap();
                out.push_str(&self.o.src[s..e]);
            } else {
                let xa: Vec<(String, String)> = if c.src.is_some() || !c.xattrs.is_empty() {
                    c.xattrs.clone()
                } else {
                    vec![("office:value-type".into(), "string".into())]
                };
                out.push_str(&open_tag("table:table-cell", &xa, false));
                out.push_str(&self.children_blocks(&c.blocks, c.src.map(|(s, _)| s), indent + 2, self.open_end(c.src)));
                out.push_str("</table:table-cell>");
            }
            prev = c.src.map(|(_, e)| e);
        }
        out.push_str(&self.tail(r.src.map(|(s, _)| s), prev, indent + 1));
        out.push_str("</table:table-row>");
        out
    }

    fn write_text_block(&mut self, tag: &str, xattrs: &[(String, String)], style: Option<&str>, page_break: bool, level: Option<u8>, inlines: &[Inline]) -> String {
        let mut xa: Vec<(String, String)> = xattrs.iter().filter(|(k, _)| tag == "text:h" || k != "text:outline-level").cloned().collect();
        let mut st_name = style.map(String::from);
        if let Some(sn) = style {
            if page_break != self.o.styles.breaks_page(Some(sn)) {
                st_name = Some(self.break_style(Some(sn), page_break));
            }
        } else if page_break {
            st_name = Some(self.break_style(None, true));
        }
        set_attr(&mut xa, "text:style-name", st_name.as_deref(), 0);
        if let Some(lv) = level {
            let s = lv.to_string();
            set_attr(&mut xa, "text:outline-level", Some(&s), 1);
        }
        let body = self.write_inlines(inlines);
        if body.is_empty() {
            open_tag(tag, &xa, true)
        } else {
            format!("{}{body}</{tag}>", open_tag(tag, &xa, false))
        }
    }

    fn break_style(&mut self, style: Option<&str>, on: bool) -> String {
        let base = style.and_then(|s| self.o.styles.lookup("paragraph", s));
        let auto = base.is_some_and(|b| b.auto);
        let parent = if auto { base.and_then(|b| b.parent.as_deref()) } else { style };
        let mut props: BTreeMap<String, BTreeMap<String, String>> = if auto { base.unwrap().props.clone() } else { BTreeMap::new() };
        let pp = props.entry("style:paragraph-properties".into()).or_default();
        if on {
            pp.insert("fo:break-before".into(), "page".into());
        } else if parent.is_some_and(|p| self.o.styles.breaks_page(Some(p))) {
            pp.insert("fo:break-before".into(), "auto".into());
        } else {
            pp.remove("fo:break-before");
        }
        let extra = if auto { base.unwrap().extra.as_slice() } else { &[] };
        let opaque = if auto { base.unwrap().opaque.as_str() } else { "" };
        if !props.values().any(|m| !m.is_empty()) && extra.is_empty()
            && let Some(p) = parent {
                return p.to_owned();
            }
        self.reg.ensure(&StyleSpec { family: "paragraph", parent, extra, props: &props, opaque }, None)
    }

    fn write_inlines(&mut self, inlines: &[Inline]) -> String {
        let mut out = String::new();
        let mut prev_space = false;
        let mut at_start = true;
        let mut open_link: Option<LinkMark> = None;
        let mut open_span: Option<String> = None;
        let close_span = |out: &mut String, open_span: &mut Option<String>| {
            if open_span.take().is_some() {
                out.push_str("</text:span>");
            }
        };
        let close_link = |out: &mut String, open_span: &mut Option<String>, open_link: &mut Option<LinkMark>| {
            close_span(out, open_span);
            if open_link.take().is_some() {
                out.push_str("</text:a>");
            }
        };
        for c in inlines {
            let marks = match c {
                Inline::Text { marks, .. } | Inline::HardBreak { marks, .. } | Inline::OpaqueInline { marks, .. } => marks,
            };
            if marks.link != open_link {
                close_link(&mut out, &mut open_span, &mut open_link);
                if let Some(lm) = &marks.link {
                    out.push_str(&link_tag(lm));
                    open_link = Some(lm.clone());
                }
            }
            let st = self.span_tag(marks);
            if st != open_span {
                close_span(&mut out, &mut open_span);
                if let Some(tag) = st {
                    out.push_str(&tag);
                    open_span = Some(tag);
                }
            }
            match c {
                Inline::Text { text, .. } => write_odf_text(text, &mut prev_space, &mut at_start, &mut out),
                Inline::HardBreak { .. } => {
                    out.push_str("<text:line-break/>");
                    prev_space = false;
                    at_start = false;
                }
                Inline::OpaqueInline { raw, name, .. } => {
                    out.push_str(raw);
                    if !is_zero_width(name) {
                        prev_space = false;
                        at_start = false;
                    }
                }
            }
        }
        close_link(&mut out, &mut open_span, &mut open_link);
        out
    }

    fn span_tag(&mut self, marks: &Marks) -> Option<String> {
        let cs = marks.char_style.as_deref();
        let ss = marks.span_style.as_ref();
        let mut tp: BTreeMap<String, String> = BTreeMap::new();
        let mut fmt = false;
        for pairs in [&marks.strong, &marks.em, &marks.underline, &marks.strike].into_iter().flatten() {
            fmt = true;
            for (k, v) in pairs {
                tp.insert(k.clone(), v.clone());
            }
        }
        if let Some(ss) = ss {
            for (k, v) in &ss.rest {
                tp.entry(k.clone()).or_insert_with(|| v.clone());
            }
        }
        let has_other = ss.is_some_and(|s| !s.other.is_empty());
        let has_extra = ss.is_some_and(|s| !s.extra.is_empty());
        let has_opaque = ss.is_some_and(|s| !s.opaque.is_empty());
        let plain = !fmt && !ss.is_some_and(|s| !s.rest.is_empty()) && !has_other && !has_extra && !has_opaque;
        let name: Option<String> = if ss.is_some_and(|s| s.unknown) && !fmt && cs.is_none() {
            ss.and_then(|s| s.name.clone())
        } else if plain && cs.is_some() {
            let cs_name = cs.unwrap();
            let h = ss.and_then(|s| s.name.as_deref()).and_then(|n| self.o.styles.lookup("text", n));
            if h.is_some_and(|h| h.auto && h.parent.as_deref() == Some(cs_name) && h.props.is_empty() && h.extra.is_empty()) {
                ss.and_then(|s| s.name.clone())
            } else {
                Some(cs_name.to_owned())
            }
        } else if !plain {
            let mut props = ss.map(|s| s.other.clone()).unwrap_or_default();
            props.insert("style:text-properties".into(), tp);
            let extra = ss.map(|s| s.extra.as_slice()).unwrap_or(&[]);
            let opaque = ss.map(|s| s.opaque.as_str()).unwrap_or("");
            let hint = ss.and_then(|s| s.name.as_deref());
            Some(self.reg.ensure(&StyleSpec { family: "text", parent: cs, extra, props: &props, opaque }, hint))
        } else {
            None
        };
        let mut xa = ss.map(|s| s.xattrs.clone()).unwrap_or_default();
        if name.is_none() && xa.is_empty() {
            return None;
        }
        if let Some(n) = name {
            xa.insert(0, ("text:style-name".into(), esc_attr(&n)));
        }
        Some(open_tag("text:span", &xa, false))
    }
}

fn open_tag(tag: &str, xa: &[(String, String)], empty: bool) -> String {
    let mut out = format!("<{tag}");
    for (k, v) in xa {
        out.push(' ');
        out.push_str(k);
        out.push_str("=\"");
        out.push_str(v);
        out.push('"');
    }
    if empty { out.push_str("/>"); } else { out.push('>'); }
    out
}

fn set_attr(xa: &mut Vec<(String, String)>, name: &str, value: Option<&str>, at: usize) {
    let pos = xa.iter().position(|(k, _)| k == name);
    let Some(val) = value else {
        if let Some(i) = pos {
            xa.remove(i);
        }
        return;
    };
    let raw = esc_attr(val);
    if let Some(i) = pos {
        if decode(&xa[i].1) != val {
            xa[i] = (name.to_owned(), raw);
        }
    } else {
        xa.insert(at.min(xa.len()), (name.to_owned(), raw));
    }
}

fn link_tag(m: &LinkMark) -> String {
    let mut xa = m.xattrs.clone();
    match xa.iter().position(|(k, _)| k == "xlink:href") {
        None => {
            if !xa.iter().any(|(k, _)| k == "xlink:type") {
                xa.push(("xlink:type".into(), "simple".into()));
            }
            xa.push(("xlink:href".into(), esc_attr(&m.href)));
        }
        Some(i) => {
            if decode(&xa[i].1) != m.href {
                xa[i] = ("xlink:href".into(), esc_attr(&m.href));
            }
        }
    }
    open_tag("text:a", &xa, false)
}

fn write_odf_text(t: &str, prev_space: &mut bool, at_start: &mut bool, out: &mut String) {
    let bytes = t.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b' ' => {
                let mut j = i;
                while j < bytes.len() && bytes[j] == b' ' {
                    j += 1;
                }
                let mut n = j - i;
                if !(*at_start || *prev_space) {
                    out.push(' ');
                    n -= 1;
                }
                if n == 1 {
                    out.push_str("<text:s/>");
                } else if n > 1 {
                    out.push_str(&format!("<text:s text:c=\"{n}\"/>"));
                }
                *prev_space = true;
                *at_start = false;
                i = j;
            }
            b'\t' => {
                out.push_str("<text:tab/>");
                *prev_space = false;
                *at_start = false;
                i += 1;
            }
            b'\n' | b'\r' | 0x0b => {
                out.push_str("<text:line-break/>");
                *prev_space = false;
                *at_start = false;
                i += 1;
            }
            _ => {
                let mut j = i;
                while j < bytes.len() && !matches!(bytes[j], b' ' | b'\t' | b'\n' | b'\r' | 0x0b) {
                    j += 1;
                }
                let e = esc_text(&t[i..j]);
                if !e.is_empty() {
                    out.push_str(&e);
                    *prev_space = false;
                    *at_start = false;
                }
                i = j;
            }
        }
    }
}

// ---------------------------------------------------------------- extractors (text, outline, links, markdown, HTML/PDF)

/// Plain text of a block's inlines.
pub fn inlines_text(inlines: &[Inline]) -> String {
    let mut out = String::new();
    for inl in inlines {
        match inl {
            Inline::Text { text, .. } => out.push_str(text),
            Inline::HardBreak { .. } => out.push('\n'),
            Inline::OpaqueInline { label, .. } if !label.is_empty() => out.push_str(label),
            _ => {}
        }
    }
    out
}

/// Plain text of a flat ODT document (`parse.js::fodtText`), for search.
pub fn fodt_text(src: &str) -> String {
    let Ok(root) = parse_xml(src) else { return String::new() };
    let Some(doc) = root.elements().find(|e| e.name == "office:document") else { return String::new() };
    let Some(otext) = doc.child("office:body").and_then(|b| b.child("office:text")) else { return String::new() };
    fn walk(src: &str, el: &XmlEl, out: &mut String, spaces: &mut usize) {
        for k in &el.kids {
            match k {
                XmlNode::Text { start, end, cdata } => {
                    let s = if *cdata { src[*start + 9..*end - 3].to_owned() } else { decode(&src[*start..*end]) };
                    out.push_str(&collapse_ws(&s));
                }
                XmlNode::El(e) => {
                    if matches!(e.name.as_str(), "text:tracked-changes" | "office:annotation" | "text:sequence-decls") {
                        continue;
                    }
                    if e.name == "text:s" {
                        let c = e.attr("text:c").and_then(|v| v.parse::<usize>().ok()).unwrap_or(1).min(1000).min(LIMIT_SPACES.saturating_sub(*spaces));
                        if c > 0 {
                            for _ in 0..c {
                                out.push(' ');
                            }
                            *spaces += c;
                        }
                        continue;
                    }
                    if e.name == "text:tab" {
                        out.push('\t');
                        continue;
                    }
                    if e.name == "text:line-break" {
                        out.push('\n');
                        continue;
                    }
                    let blk = matches!(e.name.as_str(), "text:p" | "text:h");
                    walk(src, e, out, spaces);
                    if blk {
                        out.push('\n');
                    }
                }
                _ => {}
            }
        }
    }
    let mut out = String::new();
    let mut spaces = 0;
    walk(src, otext, &mut out, &mut spaces);
    let trimmed: Vec<&str> = out.split('\n').map(|l| l.trim_matches(' ')).collect();
    let joined = trimmed.join("\n");
    let mut clean = String::with_capacity(joined.len());
    let mut nls = 0;
    for c in joined.chars() {
        if c == '\n' {
            nls += 1;
            if nls <= 2 {
                clean.push('\n');
            }
        } else {
            nls = 0;
            clean.push(c);
        }
    }
    clean.trim().to_owned()
}

/// Document headings `(level, text, heading_index)` matching `parse.js::fodtOutline`.
pub fn fodt_outline(src: &str) -> Vec<(usize, String, usize)> {
    let Ok(doc) = parse_fodt(src) else { return Vec::new() };
    doc_outline(&doc)
}

pub fn doc_outline(doc: &Doc) -> Vec<(usize, String, usize)> {
    fn walk(blocks: &[Block], out: &mut Vec<(usize, String, usize)>) {
        for b in blocks {
            match b {
                Block::Heading { level, inlines, .. } => {
                    let idx = out.len();
                    out.push((*level as usize, inlines_text(inlines).trim().to_owned(), idx));
                }
                Block::List { items, .. } => {
                    for it in items {
                        walk(&it.blocks, out);
                    }
                }
                Block::Table { rows, .. } => {
                    for r in rows {
                        for c in &r.cells {
                            walk(&c.blocks, out);
                        }
                    }
                }
                Block::Section { blocks, .. } => walk(blocks, out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(&doc.blocks, &mut out);
    out
}

/// All decoded `xlink:href` link targets from `<text:a>` elements (`parse.js::fodtLinks`).
pub fn fodt_links(src: &str) -> Vec<String> {
    let Ok(root) = parse_xml(src) else { return Vec::new() };
    fn walk(el: &XmlEl, out: &mut Vec<String>) {
        for e in el.elements() {
            if e.name == "text:a"
                && let Some(h) = e.attr("xlink:href") {
                    out.push(h);
                }
            walk(e, out);
        }
    }
    let mut out = Vec::new();
    walk(&root, &mut out);
    out
}

/// Safe link check matching `ui-src/writer/schema.js::safeHref`.
pub fn safe_href(href: &str) -> bool {
    let h = href.trim();
    if h.is_empty() {
        return false;
    }
    if h.starts_with('#') {
        return true;
    }
    let lower = h.to_ascii_lowercase();
    if lower.starts_with("https://") || lower.starts_with("http://") || lower.starts_with("mailto:") || lower.starts_with("urb://") {
        return true;
    }
    // Reject any other scheme (javascript:, data:, file:, vnd.sun.star.script:, macro:, etc.)
    if let Some(colon) = h.find(':') {
        let before = &h[..colon];
        if !before.contains('/') && !before.contains('?') && !before.contains('#') {
            return false;
        }
    }
    !h.starts_with("//")
}

/// Visible placeholder text for preserved ODF opaque elements (embedded images,
/// comments/annotations, and opaque blocks) so they are never silently invisible.
/// Returns `None` for truly invisible metadata and zero-width markers.
pub fn opaque_placeholder(name: &str, label: &str, raw: &str, is_block: bool) -> Option<String> {
    if name == "#"
        || name.starts_with("text:bookmark")
        || name.starts_with("text:reference-mark")
        || name.starts_with("text:change")
        || name.starts_with("text:soft-page-break")
        || name == "office:annotation-end"
        || matches!(
            name,
            "text:tracked-changes"
                | "text:sequence-decls"
                | "text:user-field-decls"
                | "text:variable-decls"
                | "text:dde-connection-decls"
        )
    {
        return None;
    }
    if name.starts_with("draw:") {
        let kind = if raw.contains("draw:image") || name == "draw:image" || name == "draw:frame" {
            "image"
        } else {
            "drawing"
        };
        let extra = label.trim();
        return Some(if extra.is_empty() {
            format!("Kept from LibreOffice ({kind})")
        } else {
            format!("Kept from LibreOffice ({kind}): {extra}")
        });
    }
    if name == "office:annotation" {
        let preview = parse_xml(raw)
            .ok()
            .and_then(|root| root.elements().next().map(|el| collapse_ws(&text_of(raw, el)).trim().to_owned()))
            .unwrap_or_default();
        let short: String = preview.chars().take(120).collect();
        return Some(if short.is_empty() {
            "Kept from LibreOffice (comment)".into()
        } else {
            format!("Kept from LibreOffice (comment): {short}")
        });
    }
    if is_block {
        let extra = label.trim();
        return Some(if extra.is_empty() {
            format!("Kept from LibreOffice ({name})")
        } else {
            format!("Kept from LibreOffice ({name}): {extra}")
        });
    }
    None
}

/// Escapes Markdown and raw HTML syntax characters in inline text runs.
fn esc_md_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' | '*' | '_' | '`' | '[' | ']' | '~' => {
                out.push('\\');
                out.push(ch);
            }
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Percent-encodes spaces, parentheses, and angle brackets in Markdown link URLs.
fn enc_md_url(href: &str) -> String {
    let mut out = String::with_capacity(href.len());
    for ch in href.trim().chars() {
        match ch {
            ' ' => out.push_str("%20"),
            '(' => out.push_str("%28"),
            ')' => out.push_str("%29"),
            '<' => out.push_str("%3C"),
            '>' => out.push_str("%3E"),
            '\t' => out.push_str("%09"),
            '\n' => out.push_str("%0A"),
            '\r' => out.push_str("%0D"),
            _ => out.push(ch),
        }
    }
    out
}

/// Render a flat ODT document as clean Markdown for split-view preview.
pub fn to_markdown(src: &str) -> String {
    let Ok(doc) = parse_fodt(src) else { return fodt_text(src) };
    fn render_inlines(inlines: &[Inline], in_table: bool) -> String {
        let mut s = String::new();
        for inl in inlines {
            match inl {
                Inline::Text { text, marks } => {
                    let has_emph = marks.strong.is_some() || marks.em.is_some() || marks.strike.is_some();
                    let (lead, core, trail) = if has_emph {
                        let l_len = text.len() - text.trim_start_matches(' ').len();
                        let rest = &text[l_len..];
                        let t_len = rest.len() - rest.trim_end_matches(' ').len();
                        (&text[..l_len], &rest[..rest.len() - t_len], &rest[rest.len() - t_len..])
                    } else {
                        ("", text.as_str(), "")
                    };
                    let mut piece = esc_md_text(core);
                    if !core.is_empty() {
                        if marks.strong.is_some() { piece = format!("**{piece}**"); }
                        if marks.em.is_some() { piece = format!("*{piece}*"); }
                        if marks.strike.is_some() { piece = format!("~~{piece}~~"); }
                    }
                    piece = format!("{lead}{piece}{trail}");
                    if let Some(lm) = &marks.link
                        && safe_href(&lm.href) {
                            let href = enc_md_url(&lm.href);
                            piece = format!("[{piece}]({href})");
                        }
                    s.push_str(&piece);
                }
                Inline::HardBreak { .. } => s.push_str(if in_table { "<br>" } else { "  \n" }),
                Inline::OpaqueInline { label, name, raw, .. } => {
                    if !label.is_empty() {
                        s.push_str(&esc_md_text(label));
                    } else if let Some(ph) = opaque_placeholder(name, label, raw, false) {
                        s.push_str(&format!("[{}]", esc_md_text(&ph)));
                    }
                }
            }
        }
        s
    }
    fn render_cell_blocks_raw(doc: &Doc, blocks: &[Block]) -> String {
        let mut parts = Vec::new();
        for cb in blocks {
            match cb {
                Block::Paragraph { inlines, .. } | Block::Heading { inlines, .. } => {
                    let t = render_inlines(inlines, true);
                    if !t.is_empty() {
                        parts.push(t);
                    }
                }
                Block::List { xattrs, items, .. } => {
                    let kind = xattrs.iter().find(|(k, _)| k == "text:style-name").and_then(|(_, v)| doc.styles.list_kind(&decode(v))).unwrap_or("bullet");
                    for (idx, it) in items.iter().enumerate() {
                        let item_txt = render_cell_blocks_raw(doc, &it.blocks);
                        if !item_txt.is_empty() {
                            let marker = if kind == "number" { format!("{}. ", idx + 1) } else { "- ".into() };
                            parts.push(format!("{marker}{item_txt}"));
                        }
                    }
                }
                Block::Section { blocks: sub, .. } => {
                    let t = render_cell_blocks_raw(doc, sub);
                    if !t.is_empty() {
                        parts.push(t);
                    }
                }
                Block::Table { rows, .. } => {
                    for r in rows {
                        let row_txt: Vec<String> = r.cells.iter().map(|c| render_cell_blocks_raw(doc, &c.blocks)).filter(|s| !s.is_empty()).collect();
                        if !row_txt.is_empty() {
                            parts.push(row_txt.join("; "));
                        }
                    }
                }
                Block::OpaqueBlock { label, name, raw, .. } => {
                    if !label.is_empty() {
                        parts.push(esc_md_text(label));
                    } else if let Some(ph) = opaque_placeholder(name, label, raw, true) {
                        parts.push(format!("[{}]", esc_md_text(&ph)));
                    }
                }
            }
        }
        parts.join("<br>")
    }
    fn render_cell_blocks(doc: &Doc, blocks: &[Block]) -> String {
        render_cell_blocks_raw(doc, blocks).replace('|', "\\|").replace('\n', "<br>")
    }
    fn walk(doc: &Doc, blocks: &[Block], depth: usize, out: &mut String) {
        for b in blocks {
            match b {
                Block::Heading { level, inlines, .. } => {
                    out.push_str(&"#".repeat((*level as usize).clamp(1, 6)));
                    out.push(' ');
                    out.push_str(&render_inlines(inlines, false));
                    out.push_str("\n\n");
                }
                Block::Paragraph { quote, page_break, inlines, .. } => {
                    if *page_break {
                        out.push_str("---\n\n");
                    }
                    let txt = render_inlines(inlines, false);
                    if !txt.trim().is_empty() {
                        if *quote {
                            out.push_str("> ");
                        }
                        out.push_str(&txt);
                        out.push_str("\n\n");
                    }
                }
                Block::List { xattrs, items, .. } => {
                    let kind = xattrs.iter().find(|(k, _)| k == "text:style-name").and_then(|(_, v)| doc.styles.list_kind(&decode(v))).unwrap_or("bullet");
                    for (idx, it) in items.iter().enumerate() {
                        let indent = "  ".repeat(depth);
                        let marker = if kind == "number" { format!("{}. ", idx + 1) } else { "- ".into() };
                        if let Some(first) = it.blocks.first() {
                            match first {
                                Block::Paragraph { inlines, .. } | Block::Heading { inlines, .. } => {
                                    out.push_str(&format!("{indent}{marker}{}\n", render_inlines(inlines, false)));
                                }
                                _ => walk(doc, std::slice::from_ref(first), depth + 1, out),
                            }
                            if it.blocks.len() > 1 {
                                walk(doc, &it.blocks[1..], depth + 1, out);
                            }
                        }
                    }
                    if depth == 0 {
                        out.push('\n');
                    }
                }
                Block::Table { rows, .. } => {
                    for (ri, r) in rows.iter().enumerate() {
                        out.push('|');
                        for c in &r.cells {
                            out.push(' ');
                            out.push_str(&render_cell_blocks(doc, &c.blocks));
                            out.push_str(" |");
                        }
                        out.push('\n');
                        if ri == 0 {
                            out.push('|');
                            for _ in &r.cells {
                                out.push_str(" --- |");
                            }
                            out.push('\n');
                        }
                    }
                    out.push('\n');
                }
                Block::Section { blocks, .. } => walk(doc, blocks, depth, out),
                Block::OpaqueBlock { label, name, raw, .. } => {
                    if !label.is_empty() {
                        out.push_str(&esc_md_text(label));
                        out.push_str("\n\n");
                    } else if let Some(ph) = opaque_placeholder(name, label, raw, true) {
                        out.push_str(&format!("[{}]\n\n", esc_md_text(&ph)));
                    }
                }
            }
        }
    }
    let mut out = String::new();
    walk(&doc, &doc.blocks, 0, &mut out);
    out
}

/// Self-contained sealed HTML rendering of a flat ODT document for PDF export
/// (`ui-src/writer/view.js::render` + `print.js::printCss`), using only
/// whitelisted CSS and safe links.
pub fn render_html(src: &str, title: &str, for_print: bool) -> Option<String> {
    let doc = parse_fodt(src).ok()?;
    let mut body = String::new();
    render_blocks_html(&doc, &doc.blocks, &mut body);
    let mut css = String::from(
        "body{margin:0;background:#fff;color:#111;font:12pt/1.45 \"Liberation Serif\",Georgia,serif}\
         .lw-sheet{max-width:816px;margin:0 auto;padding:72px}\
         .lw-doc h1,.lw-doc h2,.lw-doc h3,.lw-doc h4,.lw-doc h5,.lw-doc h6{line-height:1.25;break-after:avoid}\
         .lw-doc blockquote,.lw-doc .lw-quote{margin-left:1.5em;padding-left:0.9em;border-left:2px solid #999;color:#333}\
         .lw-doc table{border-collapse:collapse;width:100%;margin:0.8em 0}\
         .lw-doc th,.lw-doc td{border:0.5pt solid #888;padding:4pt 6pt;vertical-align:top;text-align:left}\
         .lw-doc th{background:#f2f2f2;font-weight:600}\
         .lw-doc .lw-pb{border-top:1px dashed #aaa;margin:1em 0;padding-top:0.5em}\
         .lw-doc .fodt-op{font-size:0.85em;color:#555;background:#f5f5f5;padding:1px 4px;border-radius:3px}\
         .lw-doc a{color:#1a5fb4;text-decoration:underline}\n",
    );
    for s in doc.styles.styles.values() {
        if s.family == "paragraph" || s.family == "text" {
            let decl = style_css(&doc.styles, &s.family, &s.name);
            if !decl.is_empty() {
                let cls = css_style_class(&s.family, &s.name);
                css.push_str(&format!(".lw-doc .{cls}{{{decl}}}\n"));
            }
        }
    }
    if for_print {
        css.push_str(&print_css(&doc.layout));
    }
    Some(format!(
        "<!doctype html>\n<html><head>\
         <meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; img-src data:; style-src 'unsafe-inline'; font-src data:\">\
         <meta charset=\"utf-8\"><title>{}</title>\
         <style>{css}</style></head>\
         <body><div class=\"lw-sheet\"><div class=\"lw-doc\">{body}</div></div></body></html>\n",
        esc_text(title),
    ))
}

fn css_style_class(family: &str, name: &str) -> String {
    format!("s-{}-{}", &family[..1.min(family.len())], hash8(&format!("{family}\0{name}")))
}

fn esc_html_ws(text: &str, prev_space: &mut bool, at_start: &mut bool) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        let n = c as u32;
        if matches!(n, 0x00..=0x08 | 0x0b | 0x0c | 0x0e..=0x1f | 0xfffe | 0xffff) {
            continue;
        }
        match c {
            ' ' => {
                if *at_start || *prev_space {
                    out.push_str("&nbsp;");
                } else {
                    out.push(' ');
                }
                *prev_space = true;
                *at_start = false;
            }
            '\t' => {
                out.push_str("&nbsp;&nbsp;&nbsp;&nbsp;");
                *prev_space = false;
                *at_start = false;
            }
            '&' => {
                out.push_str("&amp;");
                *prev_space = false;
                *at_start = false;
            }
            '<' => {
                out.push_str("&lt;");
                *prev_space = false;
                *at_start = false;
            }
            '>' => {
                out.push_str("&gt;");
                *prev_space = false;
                *at_start = false;
            }
            _ => {
                out.push(c);
                *prev_space = false;
                *at_start = false;
            }
        }
    }
    out
}

fn render_inlines_html(doc: &Doc, inlines: &[Inline], out: &mut String) {
    let (mut prev_space, mut at_start) = (false, true);
    for inl in inlines {
        match inl {
            Inline::Text { text, marks } => {
                let mut piece = esc_html_ws(text, &mut prev_space, &mut at_start);
                if marks.strike.is_some() { piece = format!("<s>{piece}</s>"); }
                if marks.underline.is_some() { piece = format!("<u>{piece}</u>"); }
                if marks.em.is_some() { piece = format!("<em>{piece}</em>"); }
                if marks.strong.is_some() { piece = format!("<strong>{piece}</strong>"); }
                let mut classes = Vec::new();
                if let Some(cs) = &marks.char_style {
                    classes.push(css_style_class("text", cs));
                }
                if let Some(ss) = &marks.span_style
                    && let Some(n) = &ss.name {
                        classes.push(css_style_class("text", n));
                    }
                if !classes.is_empty() {
                    piece = format!("<span class=\"{}\">{piece}</span>", classes.join(" "));
                }
                if let Some(lm) = &marks.link
                    && safe_href(&lm.href) {
                        piece = format!("<a href=\"{}\">{piece}</a>", esc_attr(&lm.href));
                    }
                out.push_str(&piece);
            }
            Inline::HardBreak { .. } => {
                out.push_str("<br>");
                prev_space = false;
                at_start = true;
            }
            Inline::OpaqueInline { label, name, raw, .. } => {
                if !label.is_empty() {
                    out.push_str(&format!("<span class=\"fodt-op\">{}</span>", esc_text(label)));
                } else if let Some(ph) = opaque_placeholder(name, label, raw, false) {
                    out.push_str(&format!("<span class=\"fodt-op\">{}</span>", esc_text(&ph)));
                }
                if !is_zero_width(name) {
                    prev_space = false;
                    at_start = false;
                }
            }
        }
    }
    let _ = doc;
}

fn render_blocks_html(doc: &Doc, blocks: &[Block], out: &mut String) {
    for b in blocks {
        match b {
            Block::Paragraph { style, page_break, quote, inlines, .. } => {
                let mut classes = Vec::new();
                if let Some(s) = style {
                    classes.push(css_style_class("paragraph", s));
                }
                if *quote {
                    classes.push("lw-quote".into());
                }
                if *page_break {
                    classes.push("lw-pb".into());
                }
                let cls = if classes.is_empty() { String::new() } else { format!(" class=\"{}\"", classes.join(" ")) };
                out.push_str(&format!("<p{cls}>"));
                if inlines.is_empty() {
                    out.push_str("<br>");
                } else {
                    render_inlines_html(doc, inlines, out);
                }
                out.push_str("</p>\n");
            }
            Block::Heading { style, page_break, quote, level, inlines, .. } => {
                let lv = (*level).clamp(1, 6);
                let mut classes = Vec::new();
                if let Some(s) = style {
                    classes.push(css_style_class("paragraph", s));
                }
                if *quote {
                    classes.push("lw-quote".into());
                }
                if *page_break {
                    classes.push("lw-pb".into());
                }
                let cls = if classes.is_empty() { String::new() } else { format!(" class=\"{}\"", classes.join(" ")) };
                out.push_str(&format!("<h{lv}{cls}>"));
                render_inlines_html(doc, inlines, out);
                out.push_str(&format!("</h{lv}>\n"));
            }
            Block::List { xattrs, items, .. } => {
                let kind = xattrs.iter().find(|(k, _)| k == "text:style-name").and_then(|(_, v)| doc.styles.list_kind(&decode(v))).unwrap_or("bullet");
                let tag = if kind == "number" { "ol" } else { "ul" };
                out.push_str(&format!("<{tag}>\n"));
                for it in items {
                    out.push_str("<li>");
                    render_blocks_html(doc, &it.blocks, out);
                    out.push_str("</li>\n");
                }
                out.push_str(&format!("</{tag}>\n"));
            }
            Block::Table { rows, .. } => {
                out.push_str("<table>\n");
                for r in rows {
                    out.push_str("<tr>");
                    let ctag = if r.header { "th" } else { "td" };
                    for c in &r.cells {
                        out.push_str(&format!("<{ctag}>"));
                        render_blocks_html(doc, &c.blocks, out);
                        out.push_str(&format!("</{ctag}>"));
                    }
                    out.push_str("</tr>\n");
                }
                out.push_str("</table>\n");
            }
            Block::Section { blocks, .. } => {
                out.push_str("<section>\n");
                render_blocks_html(doc, blocks, out);
                out.push_str("</section>\n");
            }
            Block::OpaqueBlock { name, label, raw, .. } => {
                if let Some(ph) = opaque_placeholder(name, label, raw, true) {
                    out.push_str(&format!("<div class=\"fodt-op\">{}</div>\n", esc_text(&ph)));
                }
            }
        }
    }
}

// ---------------------------------------------------------------- .odt / .ods export (odt.js, ods.js)

const ODT_MIME: &str = "application/vnd.oasis.opendocument.text";
const ODS_MIME: &str = "application/vnd.oasis.opendocument.spreadsheet";

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc: u32 = 0xffff_ffff;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 { 0xedb8_8320 ^ (crc >> 1) } else { crc >> 1 };
        }
    }
    crc ^ 0xffff_ffff
}

fn zip_stored(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut locals = Vec::new();
    let mut cents = Vec::new();
    let (time, date): (u16, u16) = (0, (46 << 9) | (1 << 5) | 1); // 2026-01-01 00:00:00
    for &(name, data) in files {
        let nm = name.as_bytes();
        let off = locals.len() as u32;
        let crc = crc32(data);
        let len = data.len() as u32;
        // Local file header
        locals.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        locals.extend_from_slice(&10u16.to_le_bytes()); // version needed
        locals.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 flag
        locals.extend_from_slice(&0u16.to_le_bytes()); // STORED
        locals.extend_from_slice(&time.to_le_bytes());
        locals.extend_from_slice(&date.to_le_bytes());
        locals.extend_from_slice(&crc.to_le_bytes());
        locals.extend_from_slice(&len.to_le_bytes());
        locals.extend_from_slice(&len.to_le_bytes());
        locals.extend_from_slice(&(nm.len() as u16).to_le_bytes());
        locals.extend_from_slice(&0u16.to_le_bytes()); // extra len
        locals.extend_from_slice(nm);
        locals.extend_from_slice(data);
        // Central directory header
        cents.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        cents.extend_from_slice(&20u16.to_le_bytes());
        cents.extend_from_slice(&10u16.to_le_bytes());
        cents.extend_from_slice(&0x0800u16.to_le_bytes());
        cents.extend_from_slice(&0u16.to_le_bytes());
        cents.extend_from_slice(&time.to_le_bytes());
        cents.extend_from_slice(&date.to_le_bytes());
        cents.extend_from_slice(&crc.to_le_bytes());
        cents.extend_from_slice(&len.to_le_bytes());
        cents.extend_from_slice(&len.to_le_bytes());
        cents.extend_from_slice(&(nm.len() as u16).to_le_bytes());
        cents.extend_from_slice(&0u16.to_le_bytes()); // extra
        cents.extend_from_slice(&0u16.to_le_bytes()); // comment
        cents.extend_from_slice(&0u16.to_le_bytes()); // disk
        cents.extend_from_slice(&0u16.to_le_bytes()); // int attr
        cents.extend_from_slice(&0u32.to_le_bytes()); // ext attr
        cents.extend_from_slice(&off.to_le_bytes());
        cents.extend_from_slice(nm);
    }
    let cd_off = locals.len() as u32;
    let cd_size = cents.len() as u32;
    let mut out = Vec::with_capacity(locals.len() + cents.len() + 22);
    out.extend_from_slice(&locals);
    out.extend_from_slice(&cents);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_off.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

/// Adjust relative `xlink:href` links one `../` deeper when moving from flat `.fodt` into `.odt` (`odt.js::linksOut`).
fn links_out(xml: &str) -> String {
    let mut out = String::with_capacity(xml.len());
    let mut i = 0;
    while let Some(rel_lt) = xml[i..].find('<') {
        let lt = i + rel_lt;
        out.push_str(&xml[i..lt]);
        let rest = &xml[lt..];
        let skip = if rest.starts_with("<!--") {
            Some((4, "-->"))
        } else if rest.starts_with("<![CDATA[") {
            Some((9, "]]>"))
        } else if rest.starts_with("<?") {
            Some((2, "?>"))
        } else {
            None
        };
        if let Some((pre, delim)) = skip {
            let end = rest[pre..].find(delim).map_or(xml.len(), |e| lt + pre + e + delim.len());
            out.push_str(&xml[lt..end]);
            i = end;
            continue;
        }
        let Some(end) = crate::odf::tag_end(xml, lt) else {
            out.push_str(&xml[lt..]);
            return out;
        };
        let tag = &xml[lt..end];
        if !tag.starts_with("</") && !tag.starts_with("<!") {
            out.push_str(&rewrite_tag_links_out(tag));
        } else {
            out.push_str(tag);
        }
        i = end;
    }
    out.push_str(&xml[i..]);
    out
}

fn rewrite_tag_links_out(tag: &str) -> String {
    let mut out = String::with_capacity(tag.len() + 8);
    let mut done = 0usize;
    for (name, range) in crate::odf::each_attr(tag) {
        if name == "xlink:href" {
            let val = &tag[range.clone()];
            let is_relative = !val.is_empty()
                && !val.starts_with('/')
                && !val.starts_with('#')
                && !val.find(':').is_some_and(|c| {
                    c > 0
                        && val.as_bytes()[0].is_ascii_alphabetic()
                        && val[..c].bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
                });
            if is_relative {
                out.push_str(&tag[done..range.start]);
                out.push_str("../");
                out.push_str(val);
                done = range.end;
            }
        }
    }
    if done == 0 {
        return tag.to_owned();
    }
    out.push_str(&tag[done..]);
    out
}

fn collect_style_refs(xml: &str, out: &mut Vec<String>) {
    let bytes = xml.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if is_ws_byte(bytes[i]) {
            let mut j = i + 1;
            while j < bytes.len() && is_name_byte(bytes[j]) {
                j += 1;
            }
            let name = &xml[i + 1..j];
            if (name.contains(':') && name.ends_with("style-name")) || name == "style:page-layout-name" {
                let mut k = j;
                while k < bytes.len() && is_ws_byte(bytes[k]) { k += 1; }
                if k < bytes.len() && bytes[k] == b'=' {
                    k += 1;
                    while k < bytes.len() && is_ws_byte(bytes[k]) { k += 1; }
                    if k < bytes.len() && (bytes[k] == b'"' || bytes[k] == b'\'') {
                        let q = bytes[k] as char;
                        if let Some(rel) = xml[k + 1..].find(q) {
                            out.push(decode(&xml[k + 1..k + 1 + rel]));
                            i = k + 1 + rel + 1;
                            continue;
                        }
                    }
                }
            }
            i = j.max(i + 1);
        } else {
            i += 1;
        }
    }
}

/// Export flat ODF (`fodt` or `fods`) text as a valid `.odt` or `.ods` zip package (`ui-src/writer/odt.js::exportPackage`).
fn export_odf_package(text: &str, mime: &str, what: &str, flat_kind: &str) -> Result<Vec<u8>, String> {
    let root = parse_xml(text).map_err(|e| format!("This {what} cannot be exported: {e}."))?;
    let doc = root.elements().find(|e| e.name == "office:document").ok_or_else(|| format!("This {what} cannot be exported: it is not {flat_kind}."))?;
    let get = |name: &str| -> String { doc.child(name).map(|k| links_out(&text[k.start..k.end])).unwrap_or_default() };
    let ver = esc_attr(doc.attr("office:version").as_deref().unwrap_or("1.3"));
    let mut at = String::new();
    for (k, v) in &doc.attrs {
        if k != "office:mimetype" {
            at.push(' ');
            at.push_str(k);
            at.push_str("=\"");
            at.push_str(&esc_attr(&decode(v)));
            at.push('"');
        }
    }
    let autos: Vec<(Option<String>, String, String)> = doc
        .child("office:automatic-styles")
        .map(|auto_el| auto_el.elements().map(|e| (e.attr("style:name"), e.name.clone(), links_out(&text[e.start..e.end]))).collect())
        .unwrap_or_default();
    let mut want: HashSet<String> = HashSet::new();
    let mut queue = Vec::new();
    collect_style_refs(&get("office:master-styles"), &mut queue);
    collect_style_refs(&get("office:styles"), &mut queue);
    while let Some(n) = queue.pop() {
        if want.insert(n.clone()) {
            for (_, _, raw) in autos.iter().filter(|(nm, _, _)| nm.as_deref() == Some(n.as_str())) {
                collect_style_refs(raw, &mut queue);
            }
        }
    }
    let s_auto: String = format!(
        "<office:automatic-styles>{}</office:automatic-styles>",
        autos.iter().filter(|(nm, el, _)| el == "style:page-layout" || nm.as_deref().is_some_and(|n| want.contains(n))).map(|(_, _, r)| r.as_str()).collect::<String>()
    );
    let c_auto: String = format!(
        "<office:automatic-styles>{}</office:automatic-styles>",
        autos.iter().filter(|(_, el, _)| el != "style:page-layout").map(|(_, _, r)| r.as_str()).collect::<String>()
    );
    let part = |root_tag: &str, names: &[&str]| -> String {
        let mut inner = String::new();
        for &n in names {
            if n == "office:automatic-styles" {
                inner.push_str(if root_tag == "office:document-styles" { &s_auto } else { &c_auto });
            } else {
                inner.push_str(&get(n));
            }
        }
        format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<{root_tag}{at}>{inner}</{root_tag}>")
    };
    let content_xml = part("office:document-content", &["office:scripts", "office:font-face-decls", "office:automatic-styles", "office:body"]);
    let styles_xml = part("office:document-styles", &["office:font-face-decls", "office:styles", "office:automatic-styles", "office:master-styles"]);
    let meta_xml = part("office:document-meta", &["office:meta"]);
    let settings_xml = part("office:document-settings", &["office:settings"]);
    let manifest_xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <manifest:manifest xmlns:manifest=\"urn:oasis:names:tc:opendocument:xmlns:manifest:1.0\" manifest:version=\"{ver}\">\
         <manifest:file-entry manifest:full-path=\"/\" manifest:version=\"{ver}\" manifest:media-type=\"{mime}\"/>\
         <manifest:file-entry manifest:full-path=\"content.xml\" manifest:media-type=\"text/xml\"/>\
         <manifest:file-entry manifest:full-path=\"styles.xml\" manifest:media-type=\"text/xml\"/>\
         <manifest:file-entry manifest:full-path=\"meta.xml\" manifest:media-type=\"text/xml\"/>\
         <manifest:file-entry manifest:full-path=\"settings.xml\" manifest:media-type=\"text/xml\"/>\
         </manifest:manifest>"
    );
    Ok(zip_stored(&[
        ("mimetype", mime.as_bytes()),
        ("content.xml", content_xml.as_bytes()),
        ("styles.xml", styles_xml.as_bytes()),
        ("meta.xml", meta_xml.as_bytes()),
        ("settings.xml", settings_xml.as_bytes()),
        ("META-INF/manifest.xml", manifest_xml.as_bytes()),
    ]))
}

/// Export flat ODT text as a valid `.odt` zip package (`ui-src/writer/odt.js::exportOdt`).
pub fn export_odt(text: &str) -> Result<Vec<u8>, String> {
    export_odf_package(text, ODT_MIME, "document", "flat ODT")
}

/// Export flat ODS text as a valid `.ods` zip package (`ui-src/sheet/ods.js::exportOds`).
pub fn export_ods(text: &str) -> Result<Vec<u8>, String> {
    export_odf_package(text, ODS_MIME, "spreadsheet", "flat ODS")
}

// ---------------------------------------------------------------- Native editor operations on Doc

/// Address of an editable text block anywhere inside `Doc`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum BlockPath {
    Top(usize),
    ListItem { path: Box<BlockPath>, item: usize, block: usize },
    TableCell { path: Box<BlockPath>, row: usize, col: usize, block: usize },
    Section { path: Box<BlockPath>, block: usize },
}

/// Inline format flag toggled by toolbar / keyboard shortcuts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InlineFmt {
    Strong,
    Em,
    Underline,
    Strike,
}

fn default_fmt_props(fmt: InlineFmt) -> Vec<(String, String)> {
    match fmt {
        InlineFmt::Strong => vec![("fo:font-weight".into(), "bold".into()), ("style:font-weight-asian".into(), "bold".into()), ("style:font-weight-complex".into(), "bold".into())],
        InlineFmt::Em => vec![("fo:font-style".into(), "italic".into()), ("style:font-style-asian".into(), "italic".into()), ("style:font-style-complex".into(), "italic".into())],
        InlineFmt::Underline => vec![("style:text-underline-color".into(), "font-color".into()), ("style:text-underline-style".into(), "solid".into()), ("style:text-underline-width".into(), "auto".into())],
        InlineFmt::Strike => vec![("style:text-line-through-style".into(), "solid".into()), ("style:text-line-through-type".into(), "single".into())],
    }
}

/// Active inline formatting summary at a selection or cursor for toolbar state.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ActiveFmt {
    pub strong: bool,
    pub em: bool,
    pub underline: bool,
    pub strike: bool,
}

impl Marks {
    pub fn toggle_fmt(&mut self, fmt: InlineFmt) {
        let slot = match fmt {
            InlineFmt::Strong => &mut self.strong,
            InlineFmt::Em => &mut self.em,
            InlineFmt::Underline => &mut self.underline,
            InlineFmt::Strike => &mut self.strike,
        };
        if slot.is_some() {
            *slot = None;
        } else {
            *slot = Some(default_fmt_props(fmt));
        }
    }
}

/// Apply plain-text edits to an inline run list while preserving marks on
/// unchanged prefix/suffix, keeping zero-width opaque markers intact, and
/// cleanly mapping or removing labeled `OpaqueInline` nodes when edited across
/// so labels are never duplicated or shifted.
#[cfg(test)]
pub fn replace_inlines_text(inlines: &mut Vec<Inline>, new_text: &str) {
    replace_inlines_text_with_marks(inlines, new_text, None);
}

/// Like `replace_inlines_text`, but applies `override_marks` to newly inserted
/// characters when the user toggled inline formatting at a collapsed caret.
pub fn replace_inlines_text_with_marks(inlines: &mut Vec<Inline>, new_text: &str, override_marks: Option<&Marks>) {
    let old_text = inlines_text(inlines);
    if old_text == new_text {
        return;
    }
    // Preserve zero-width opaque markers (bookmarks, images, annotations, comments) when clearing text,
    // while dropping labeled opaque nodes whose visible label text was cleared.
    if new_text.is_empty() {
        inlines.retain(|i| matches!(i, Inline::OpaqueInline { label, .. } if label.is_empty()));
        return;
    }
    let has_opaque = inlines.iter().any(|i| matches!(i, Inline::OpaqueInline { .. }));
    let uniform_marks = inlines
        .iter()
        .find_map(|i| match i {
            Inline::Text { marks, .. } => Some(marks.clone()),
            _ => None,
        })
        .unwrap_or_default();
    let all_same_marks = inlines.iter().all(|i| match i {
        Inline::Text { marks, .. } => *marks == uniform_marks,
        _ => true,
    });
    // Fast path when there are no opaque inlines, no pending mark override, and one uniform mark set.
    if all_same_marks && !has_opaque && (override_marks.is_none() || override_marks == Some(&uniform_marks) || old_text.is_empty()) {
        let m = if old_text.is_empty() { override_marks.unwrap_or(&uniform_marks) } else { &uniform_marks };
        let mut next = Vec::new();
        for (li, line) in new_text.split('\n').enumerate() {
            if li > 0 {
                next.push(Inline::HardBreak { src: None, marks: m.clone() });
            }
            if !line.is_empty() {
                next.push(Inline::Text { text: strip_not_xml(line), marks: m.clone() });
            }
        }
        *inlines = next;
        return;
    }
    let push_inserted = |out: &mut Vec<Inline>, text: &str, marks: &Marks| {
        if text.is_empty() {
            return;
        }
        for (li, line) in text.split('\n').enumerate() {
            if li > 0 {
                out.push(Inline::HardBreak { src: None, marks: marks.clone() });
            }
            if !line.is_empty() {
                Parser::push_text(out, strip_not_xml(line), marks);
            }
        }
    };
    // Diff common prefix and suffix on char boundaries so formatted spans and untouched opaque inlines stay in place.
    let old_bytes = old_text.as_bytes();
    let new_bytes = new_text.as_bytes();
    let mut pre = 0;
    while pre < old_bytes.len() && pre < new_bytes.len() && old_bytes[pre] == new_bytes[pre] {
        pre += 1;
    }
    while pre > 0 && (!old_text.is_char_boundary(pre) || !new_text.is_char_boundary(pre)) {
        pre -= 1;
    }
    let mut old_suf = old_bytes.len();
    let mut new_suf = new_bytes.len();
    while old_suf > pre && new_suf > pre && old_bytes[old_suf - 1] == new_bytes[new_suf - 1] {
        old_suf -= 1;
        new_suf -= 1;
    }
    while old_suf < old_bytes.len() && (!old_text.is_char_boundary(old_suf) || !new_text.is_char_boundary(new_suf)) {
        old_suf += 1;
        new_suf += 1;
    }
    // Record byte spans of labeled opaque inlines in `old_text`.
    let mut labeled_spans: Vec<(usize, usize)> = Vec::new();
    {
        let mut pos = 0usize;
        for inl in inlines.iter() {
            match inl {
                Inline::Text { text, .. } => pos += text.len(),
                Inline::HardBreak { .. } => pos += 1,
                Inline::OpaqueInline { label, .. } => {
                    if !label.is_empty() {
                        labeled_spans.push((pos, pos + label.len()));
                        pos += label.len();
                    }
                }
            }
        }
    }
    // If a pure deletion's greedy diff window overlaps a labeled opaque inline, try sliding it left across
    // identical bytes (e.g. deleting "1" from "2021" right before footnote "1") so the opaque node survives untouched.
    // Never slide on replacements (`new_suf != pre`), which would read the wrong slice of `new_text`.
    let overlaps_labeled = |p: usize, s: usize| labeled_spans.iter().any(|&(a, b)| p < b && s > a);
    if !labeled_spans.is_empty() && new_suf == pre && overlaps_labeled(pre, old_suf) {
        let (mut tp, mut tos, mut tns) = (pre, old_suf, new_suf);
        while tp > 0 && tos > tp && old_bytes[tp - 1] == old_bytes[tos - 1] {
            tp -= 1;
            tos -= 1;
            tns -= 1;
            if old_text.is_char_boundary(tp)
                && old_text.is_char_boundary(tos)
                && new_text.is_char_boundary(tp)
                && new_text.is_char_boundary(tns)
                && !overlaps_labeled(tp, tos)
            {
                (pre, old_suf, new_suf) = (tp, tos, tns);
                break;
            }
        }
    }
    // If an edit still starts or ends strictly inside a labeled opaque span (or replaces across it),
    // expand [pre..old_suf] to encompass the entire overlapped opaque span so it is cleanly replaced
    // rather than duplicated or shifted.
    if !labeled_spans.is_empty() {
        loop {
            let mut grew = false;
            for &(a, b) in &labeled_spans {
                let inside_or_across = (pre > a && pre < b) || (old_suf > a && old_suf < b) || (pre < b && old_suf > a);
                if inside_or_across {
                    if pre > a {
                        pre = a;
                        grew = true;
                    }
                    if old_suf < b {
                        old_suf = b;
                        grew = true;
                    }
                }
            }
            if !grew {
                break;
            }
        }
        let tail_len = old_text.len() - old_suf;
        new_suf = new_text.len().saturating_sub(tail_len).max(pre);
    }
    let inserted = &new_text[pre..new_suf];
    let mut out = Vec::new();
    let mut off = 0usize;
    let mut inserted_done = false;
    let mut carry_marks = uniform_marks;
    for inl in inlines.drain(..) {
        match inl {
            Inline::Text { text, marks } => {
                let end = off + text.len();
                if end <= pre {
                    carry_marks = marks.clone();
                    Parser::push_text(&mut out, text, &marks);
                } else if off >= old_suf {
                    if !inserted_done {
                        push_inserted(&mut out, inserted, override_marks.unwrap_or(&carry_marks));
                        inserted_done = true;
                    }
                    Parser::push_text(&mut out, text, &marks);
                } else {
                    if off < pre {
                        carry_marks = marks.clone();
                        Parser::push_text(&mut out, text[..pre - off].to_owned(), &marks);
                    }
                    if !inserted_done {
                        push_inserted(&mut out, inserted, override_marks.unwrap_or(&carry_marks));
                        inserted_done = true;
                    }
                    if end > old_suf {
                        Parser::push_text(&mut out, text[old_suf - off..].to_owned(), &marks);
                    }
                }
                off = end;
            }
            Inline::HardBreak { src, marks } => {
                let end = off + 1;
                if end <= pre || off >= old_suf {
                    if off >= old_suf && !inserted_done {
                        push_inserted(&mut out, inserted, override_marks.unwrap_or(&carry_marks));
                        inserted_done = true;
                    }
                    out.push(Inline::HardBreak { src, marks });
                } else if !inserted_done {
                    push_inserted(&mut out, inserted, override_marks.unwrap_or(&carry_marks));
                    inserted_done = true;
                }
                off = end;
            }
            Inline::OpaqueInline { src, raw, name, label, marks } => {
                let len = label.len();
                if len == 0 {
                    // Zero-width opaque markers (bookmarks, images, annotations) are always preserved.
                    if off >= old_suf && !inserted_done {
                        push_inserted(&mut out, inserted, override_marks.unwrap_or(&carry_marks));
                        inserted_done = true;
                    }
                    out.push(Inline::OpaqueInline { src, raw, name, label, marks });
                } else {
                    let end = off + len;
                    if end <= pre {
                        out.push(Inline::OpaqueInline { src, raw, name, label, marks });
                    } else if off >= old_suf {
                        if !inserted_done {
                            push_inserted(&mut out, inserted, override_marks.unwrap_or(&carry_marks));
                            inserted_done = true;
                        }
                        out.push(Inline::OpaqueInline { src, raw, name, label, marks });
                    } else if !inserted_done {
                        // Labeled opaque node was edited across or deleted: emit replacement text instead of duplicating it.
                        push_inserted(&mut out, inserted, override_marks.unwrap_or(&carry_marks));
                        inserted_done = true;
                    }
                    off = end;
                }
            }
        }
    }
    if !inserted_done {
        push_inserted(&mut out, inserted, override_marks.unwrap_or(&carry_marks));
    }
    *inlines = out;
}

/// Apply a transform to the marks of every text character in byte range `from..to`
/// (or the entire block if `from >= to`).
pub fn map_range_marks(inlines: &mut Vec<Inline>, from: usize, to: usize, mut f: impl FnMut(&mut Marks)) {
    let total = inlines_text(inlines).len();
    let (a, b) = if from < to && to <= total { (from, to) } else { (0, total) };
    let mut out = Vec::new();
    let mut off = 0usize;
    for inl in inlines.drain(..) {
        match inl {
            Inline::Text { text, marks } => {
                let end = off + text.len();
                if end <= a || off >= b {
                    Parser::push_text(&mut out, text, &marks);
                } else {
                    let s0 = a.saturating_sub(off);
                    let s1 = b.min(end) - off;
                    let s0 = clamp_char_boundary(&text, s0);
                    let s1 = clamp_char_boundary(&text, s1);
                    if s0 > 0 {
                        Parser::push_text(&mut out, text[..s0].to_owned(), &marks);
                    }
                    if s1 > s0 {
                        let mut m = marks.clone();
                        f(&mut m);
                        Parser::push_text(&mut out, text[s0..s1].to_owned(), &m);
                    }
                    if s1 < text.len() {
                        Parser::push_text(&mut out, text[s1..].to_owned(), &marks);
                    }
                }
                off = end;
            }
            Inline::HardBreak { src, mut marks } => {
                if off >= a && off < b {
                    f(&mut marks);
                }
                out.push(Inline::HardBreak { src, marks });
                off += 1;
            }
            Inline::OpaqueInline { src, raw, name, label, marks } => {
                let len = label.len();
                out.push(Inline::OpaqueInline { src, raw, name, label, marks });
                off += len;
            }
        }
    }
    *inlines = out;
}

fn clamp_char_boundary(s: &str, mut i: usize) -> usize {
    i = i.min(s.len());
    while i > 0 && !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

impl Doc {
    /// Lists every editable text block path in document reading order.
    pub fn editable_paths(&self) -> Vec<BlockPath> {
        fn walk(blocks: &[Block], mk: &dyn Fn(usize) -> BlockPath, out: &mut Vec<BlockPath>) {
            for (i, b) in blocks.iter().enumerate() {
                match b {
                    Block::Paragraph { .. } | Block::Heading { .. } => out.push(mk(i)),
                    Block::Section { blocks: sub, .. } => {
                        let p = mk(i);
                        walk(sub, &move |bi| BlockPath::Section { path: Box::new(p.clone()), block: bi }, out);
                    }
                    Block::List { items, .. } => {
                        let p = mk(i);
                        for (ii, it) in items.iter().enumerate() {
                            let p2 = p.clone();
                            walk(&it.blocks, &move |bi| BlockPath::ListItem { path: Box::new(p2.clone()), item: ii, block: bi }, out);
                        }
                    }
                    Block::Table { rows, .. } => {
                        let p = mk(i);
                        for (ri, r) in rows.iter().enumerate() {
                            for (ci, cell) in r.cells.iter().enumerate() {
                                let p2 = p.clone();
                                walk(&cell.blocks, &move |bi| BlockPath::TableCell { path: Box::new(p2.clone()), row: ri, col: ci, block: bi }, out);
                            }
                        }
                    }
                    Block::OpaqueBlock { .. } => {}
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.blocks, &BlockPath::Top, &mut out);
        out
    }

    pub fn first_editable_path(&self) -> Option<BlockPath> {
        self.editable_paths().into_iter().next()
    }

    pub fn last_editable_path(&self) -> Option<BlockPath> {
        self.editable_paths().into_iter().last()
    }

    pub fn prev_editable_path(&self, cur: &BlockPath) -> Option<BlockPath> {
        let all = self.editable_paths();
        let idx = all.iter().position(|p| p == cur)?;
        idx.checked_sub(1).and_then(|i| all.into_iter().nth(i))
    }

    pub fn next_editable_path(&self, cur: &BlockPath) -> Option<BlockPath> {
        let all = self.editable_paths();
        let idx = all.iter().position(|p| p == cur)?;
        all.into_iter().nth(idx + 1)
    }

    /// Returns the first editable path of the next or previous cell in the enclosing table.
    pub fn next_table_cell(&self, cur: &BlockPath, reverse: bool) -> Option<BlockPath> {
        let BlockPath::TableCell { path: tp, row, col, .. } = cur else { return None };
        let Block::Table { rows, .. } = self.block_at(tp)? else { return None };
        let mut cells: Vec<(usize, usize)> = Vec::new();
        for (ri, r) in rows.iter().enumerate() {
            for ci in 0..r.cells.len() {
                cells.push((ri, ci));
            }
        }
        fn first_editable_in(blocks: &[Block], mk: &dyn Fn(usize) -> BlockPath) -> Option<BlockPath> {
            for (i, b) in blocks.iter().enumerate() {
                let p = mk(i);
                match b {
                    Block::Paragraph { .. } | Block::Heading { .. } => return Some(p),
                    Block::List { items, .. } => {
                        for (ii, it) in items.iter().enumerate() {
                            let lp = p.clone();
                            if let Some(found) = first_editable_in(&it.blocks, &move |bi| BlockPath::ListItem { path: Box::new(lp.clone()), item: ii, block: bi }) {
                                return Some(found);
                            }
                        }
                    }
                    Block::Table { rows, .. } => {
                        for (ri, r) in rows.iter().enumerate() {
                            for (ci, c) in r.cells.iter().enumerate() {
                                let lp = p.clone();
                                if let Some(found) = first_editable_in(&c.blocks, &move |bi| BlockPath::TableCell { path: Box::new(lp.clone()), row: ri, col: ci, block: bi }) {
                                    return Some(found);
                                }
                            }
                        }
                    }
                    Block::Section { blocks: sb, .. } => {
                        let lp = p.clone();
                        if let Some(found) = first_editable_in(sb, &move |bi| BlockPath::Section { path: Box::new(lp.clone()), block: bi }) {
                            return Some(found);
                        }
                    }
                    Block::OpaqueBlock { .. } => {}
                }
            }
            None
        }
        let pos = cells.iter().position(|&(r, c)| r == *row && c == *col)?;
        let mut idx = pos;
        loop {
            idx = if reverse { idx.checked_sub(1)? } else { (idx + 1 < cells.len()).then_some(idx + 1)? };
            let (nr, nc) = cells[idx];
            let tp_c = tp.clone();
            if let Some(found) = first_editable_in(&rows[nr].cells[nc].blocks, &move |bi| BlockPath::TableCell {
                path: tp_c.clone(),
                row: nr,
                col: nc,
                block: bi,
            }) {
                return Some(found);
            }
        }
    }

    pub fn block_at(&self, path: &BlockPath) -> Option<&Block> {
        match path {
            BlockPath::Top(i) => self.blocks.get(*i),
            BlockPath::ListItem { path, item, block } => match self.block_at(path)? {
                Block::List { items, .. } => items.get(*item)?.blocks.get(*block),
                _ => None,
            },
            BlockPath::TableCell { path, row, col, block } => match self.block_at(path)? {
                Block::Table { rows, .. } => rows.get(*row)?.cells.get(*col)?.blocks.get(*block),
                _ => None,
            },
            BlockPath::Section { path, block } => match self.block_at(path)? {
                Block::Section { blocks, .. } => blocks.get(*block),
                _ => None,
            },
        }
    }

    /// Mutably borrow the block at `path`, invalidating `src` spans on the path
    /// so `serialize_fodt` rewrites only the modified block and its direct container chain.
    pub fn block_at_mut(&mut self, path: &BlockPath) -> Option<&mut Block> {
        // Validate the full path before clearing any container's `src` span.
        self.block_at(path)?;
        fn clear_src(b: &mut Block) {
            match b {
                Block::Paragraph { src, .. }
                | Block::Heading { src, .. }
                | Block::List { src, .. }
                | Block::Table { src, .. }
                | Block::Section { src, .. }
                | Block::OpaqueBlock { src, .. } => *src = None,
            }
        }
        match path {
            BlockPath::Top(i) => self.blocks.get_mut(*i),
            BlockPath::ListItem { path, item, block } => {
                let parent = self.block_at_mut(path)?;
                clear_src(parent);
                match parent {
                    Block::List { items, .. } => {
                        let it = items.get_mut(*item)?;
                        it.src = None;
                        it.blocks.get_mut(*block)
                    }
                    _ => None,
                }
            }
            BlockPath::TableCell { path, row, col, block } => {
                let parent = self.block_at_mut(path)?;
                clear_src(parent);
                match parent {
                    Block::Table { rows, .. } => {
                        let r = rows.get_mut(*row)?;
                        r.src = None;
                        let c = r.cells.get_mut(*col)?;
                        c.src = None;
                        c.blocks.get_mut(*block)
                    }
                    _ => None,
                }
            }
            BlockPath::Section { path, block } => {
                let parent = self.block_at_mut(path)?;
                clear_src(parent);
                match parent {
                    Block::Section { blocks, .. } => blocks.get_mut(*block),
                    _ => None,
                }
            }
        }
    }

    pub fn set_block_text(&mut self, path: &BlockPath, text: &str) -> bool {
        self.set_block_text_with_marks(path, text, None)
    }

    pub fn set_block_text_with_marks(&mut self, path: &BlockPath, text: &str, override_marks: Option<&Marks>) -> bool {
        match self.block_at(path) {
            Some(Block::Paragraph { inlines, .. } | Block::Heading { inlines, .. }) if inlines_text(inlines) != text => {}
            _ => return false,
        }
        let Some(b) = self.block_at_mut(path) else { return false };
        match b {
            Block::Paragraph { src, inlines, placeholder, .. } => {
                *src = None;
                *placeholder = false;
                replace_inlines_text_with_marks(inlines, text, override_marks);
                true
            }
            Block::Heading { src, inlines, .. } => {
                *src = None;
                replace_inlines_text_with_marks(inlines, text, override_marks);
                true
            }
            _ => false,
        }
    }

    /// Returns the marks of the text run at byte offset `pos` (preferring the character before `pos`).
    pub fn marks_at(&self, path: &BlockPath, pos: usize) -> Marks {
        let Some(Block::Paragraph { inlines, .. } | Block::Heading { inlines, .. }) = self.block_at(path) else {
            return Marks::default();
        };
        let mut off = 0usize;
        let mut fallback: Option<Marks> = None;
        for inl in inlines {
            match inl {
                Inline::Text { text, marks } => {
                    let end = off + text.len();
                    if pos > 0 && off < pos && pos <= end {
                        return marks.clone();
                    }
                    if pos == 0 && off == 0 && !text.is_empty() {
                        return marks.clone();
                    }
                    if off <= pos {
                        fallback = Some(marks.clone());
                    }
                    off = end;
                }
                Inline::HardBreak { marks, .. } => {
                    if off <= pos {
                        fallback = Some(marks.clone());
                    }
                    off += 1;
                }
                Inline::OpaqueInline { label, .. } => off += label.len(),
            }
        }
        fallback.unwrap_or_default()
    }

    /// Returns which inline formats are active across `from..to` (or at caret `from` when collapsed).
    pub fn active_inline_fmt(&self, path: &BlockPath, from: usize, to: usize) -> ActiveFmt {
        let Some(Block::Paragraph { inlines, .. } | Block::Heading { inlines, .. }) = self.block_at(path) else {
            return ActiveFmt::default();
        };
        if from >= to {
            let m = self.marks_at(path, from);
            return ActiveFmt {
                strong: m.strong.is_some(),
                em: m.em.is_some(),
                underline: m.underline.is_some(),
                strike: m.strike.is_some(),
            };
        }
        let mut saw = false;
        let mut out = ActiveFmt { strong: true, em: true, underline: true, strike: true };
        let mut off = 0usize;
        for inl in inlines {
            match inl {
                Inline::Text { text, marks } => {
                    let end = off + text.len();
                    if end > from && off < to {
                        saw = true;
                        out.strong &= marks.strong.is_some();
                        out.em &= marks.em.is_some();
                        out.underline &= marks.underline.is_some();
                        out.strike &= marks.strike.is_some();
                    }
                    off = end;
                }
                Inline::HardBreak { .. } => off += 1,
                Inline::OpaqueInline { label, .. } => off += label.len(),
            }
        }
        if saw { out } else { ActiveFmt::default() }
    }

    pub fn toggle_inline_fmt(&mut self, path: &BlockPath, from: usize, to: usize, fmt: InlineFmt) -> bool {
        if !matches!(self.block_at(path), Some(Block::Paragraph { .. } | Block::Heading { .. })) {
            return false;
        }
        let Some(b) = self.block_at_mut(path) else { return false };
        let (Block::Paragraph { src, inlines, .. } | Block::Heading { src, inlines, .. }) = b else { return false };
        let total = inlines_text(inlines).len();
        let (a, z) = if from < to && to <= total { (from, to) } else { (0, total) };
        let has_on = |m: &Marks| match fmt {
            InlineFmt::Strong => m.strong.is_some(),
            InlineFmt::Em => m.em.is_some(),
            InlineFmt::Underline => m.underline.is_some(),
            InlineFmt::Strike => m.strike.is_some(),
        };
        let mut all_on = false;
        let mut saw_any = false;
        let mut off = 0;
        for inl in inlines.iter() {
            if let Inline::Text { text, marks } = inl {
                let end = off + text.len();
                if end > a && off < z {
                    if !saw_any {
                        all_on = has_on(marks);
                        saw_any = true;
                    } else {
                        all_on &= has_on(marks);
                    }
                }
                off = end;
            } else if let Inline::HardBreak { .. } = inl {
                off += 1;
            } else if let Inline::OpaqueInline { label, .. } = inl {
                off += label.len();
            }
        }
        let turn_on = !all_on;
        *src = None;
        map_range_marks(inlines, a, z, |m| {
            let slot = match fmt {
                InlineFmt::Strong => &mut m.strong,
                InlineFmt::Em => &mut m.em,
                InlineFmt::Underline => &mut m.underline,
                InlineFmt::Strike => &mut m.strike,
            };
            if turn_on {
                *slot = Some(default_fmt_props(fmt));
            } else {
                *slot = None;
            }
        });
        true
    }

    pub fn set_char_style(&mut self, path: &BlockPath, from: usize, to: usize, style: Option<String>) -> bool {
        if !matches!(self.block_at(path), Some(Block::Paragraph { .. } | Block::Heading { .. })) {
            return false;
        }
        let Some(b) = self.block_at_mut(path) else { return false };
        let (Block::Paragraph { src, inlines, .. } | Block::Heading { src, inlines, .. }) = b else { return false };
        *src = None;
        map_range_marks(inlines, from, to, |m| {
            m.char_style = style.clone();
        });
        true
    }

    /// Active character style at the selection or cursor in `path`, if any.
    pub fn char_style_at(&self, path: &BlockPath, from: usize, to: usize) -> Option<String> {
        let inlines = match self.block_at(path)? {
            Block::Paragraph { inlines, .. } | Block::Heading { inlines, .. } => inlines,
            _ => return None,
        };
        let mut off = 0usize;
        for inl in inlines {
            match inl {
                Inline::Text { text, marks } => {
                    let end = off + text.len();
                    let hit = if from < to { end > from && off < to } else { off <= from && from <= end };
                    if hit
                        && let Some(cs) = &marks.char_style {
                            return Some(cs.clone());
                        }
                    off = end;
                }
                Inline::HardBreak { .. } => off += 1,
                Inline::OpaqueInline { label, .. } => off += label.len(),
            }
        }
        None
    }

    /// Returns the existing link URL overlapping `from..to` or at cursor `from`.
    pub fn link_at(&self, path: &BlockPath, from: usize, to: usize) -> Option<String> {
        let inlines = match self.block_at(path)? {
            Block::Paragraph { inlines, .. } | Block::Heading { inlines, .. } => inlines,
            _ => return None,
        };
        let mut off = 0usize;
        for inl in inlines {
            match inl {
                Inline::Text { text, marks } => {
                    let end = off + text.len();
                    let hit = if from < to { end > from && off < to } else { off <= from && from <= end };
                    if hit
                        && let Some(lm) = &marks.link {
                            return Some(lm.href.clone());
                        }
                    off = end;
                }
                Inline::HardBreak { .. } => off += 1,
                Inline::OpaqueInline { label, .. } => off += label.len(),
            }
        }
        None
    }

    /// Returns the contiguous byte range `(start, end)` of the link run containing cursor `pos`.
    pub fn link_range_at(&self, path: &BlockPath, pos: usize) -> Option<(usize, usize)> {
        let inlines = match self.block_at(path)? {
            Block::Paragraph { inlines, .. } | Block::Heading { inlines, .. } => inlines,
            _ => return None,
        };
        let mut off = 0usize;
        let mut run: Option<(usize, usize, String)> = None;
        let mut hit: Option<(usize, usize)> = None;
        for inl in inlines {
            match inl {
                Inline::Text { text, marks } => {
                    let end = off + text.len();
                    if let Some(lm) = &marks.link {
                        match &mut run {
                            Some((_, r_end, href)) if *r_end == off && *href == lm.href => *r_end = end,
                            _ => run = Some((off, end, lm.href.clone())),
                        }
                        if let Some((a, b, _)) = &run
                            && *a <= pos && pos <= *b {
                                hit = Some((*a, *b));
                            }
                    } else {
                        run = None;
                    }
                    off = end;
                }
                Inline::HardBreak { .. } => {
                    run = None;
                    off += 1;
                }
                Inline::OpaqueInline { label, .. } => {
                    if !label.is_empty() {
                        run = None;
                        off += label.len();
                    }
                }
            }
        }
        hit
    }

    /// Sets or removes a link on `from..to`. Rejects unsafe URLs via `safe_href`.
    /// When selection is empty (`from == to`), edits/removes the link at cursor
    /// or inserts the URL as linked text at `from`, never wrapping the whole paragraph.
    pub fn set_link(&mut self, path: &BlockPath, from: usize, to: usize, href: Option<String>) -> bool {
        if !matches!(self.block_at(path), Some(Block::Paragraph { .. } | Block::Heading { .. })) {
            return false;
        }
        let next_href = match href.as_deref().map(str::trim).filter(|h| !h.is_empty()) {
            Some(h) => {
                if !safe_href(h) {
                    return false;
                }
                Some(h.to_owned())
            }
            None => None,
        };
        let existing_range = if from == to { self.link_range_at(path, from) } else { None };
        let Some(b) = self.block_at_mut(path) else { return false };
        let (Block::Paragraph { src, inlines, .. } | Block::Heading { src, inlines, .. }) = b else { return false };
        let total = inlines_text(inlines).len();
        if from < to {
            let a = from.min(total);
            let z = to.min(total);
            if a >= z {
                return false;
            }
            *src = None;
            map_range_marks(inlines, a, z, |m| {
                m.link = next_href.as_ref().map(|h| LinkMark {
                    href: h.clone(),
                    xattrs: m.link.as_ref().map(|old| old.xattrs.clone()).unwrap_or_default(),
                });
            });
            return true;
        }
        if let Some((a, z)) = existing_range.filter(|(a, z)| a < z) {
            *src = None;
            map_range_marks(inlines, a, z, |m| {
                m.link = next_href.as_ref().map(|h| LinkMark {
                    href: h.clone(),
                    xattrs: m.link.as_ref().map(|old| old.xattrs.clone()).unwrap_or_default(),
                });
            });
            return true;
        }
        let Some(h) = next_href else {
            return false;
        };
        *src = None;
        let at = from.min(total);
        let (mut left, right) = split_inlines_at(std::mem::take(inlines), at);
        let mut marks = left
            .iter()
            .rev()
            .find_map(|i| match i {
                Inline::Text { marks, .. } => Some(marks.clone()),
                _ => None,
            })
            .unwrap_or_default();
        marks.link = Some(LinkMark { href: h.clone(), xattrs: vec![("xlink:type".into(), "simple".into())] });
        Parser::push_text(&mut left, strip_not_xml(&h), &marks);
        for r in right {
            match r {
                Inline::Text { text, marks } => Parser::push_text(&mut left, text, &marks),
                other => left.push(other),
            }
        }
        *inlines = left;
        true
    }

    pub fn set_block_kind(&mut self, path: &BlockPath, level: Option<u8>, style: Option<String>) -> bool {
        if !matches!(self.block_at(path), Some(Block::Paragraph { .. } | Block::Heading { .. })) {
            return false;
        }
        let is_quote = self.styles.is_quote(style.as_deref());
        let Some(b) = self.block_at_mut(path) else { return false };
        let (xattrs, page_break, inlines) = match std::mem::replace(
            b,
            Block::OpaqueBlock { src: None, raw: String::new(), name: String::new(), label: String::new() },
        ) {
            Block::Paragraph { xattrs, page_break, inlines, .. } => (xattrs, page_break, inlines),
            Block::Heading { xattrs, page_break, inlines, .. } => (xattrs, page_break, inlines),
            other => {
                *b = other;
                return false;
            }
        };
        *b = match level {
            Some(lv) => Block::Heading { src: None, xattrs, style, page_break, quote: is_quote, level: lv.clamp(1, 6), inlines },
            None => Block::Paragraph { src: None, xattrs, style, page_break, quote: is_quote, placeholder: false, inlines },
        };
        true
    }

    pub fn toggle_page_break(&mut self, path: &BlockPath) -> bool {
        if !matches!(self.block_at(path), Some(Block::Paragraph { .. } | Block::Heading { .. })) {
            return false;
        }
        let Some(b) = self.block_at_mut(path) else { return false };
        match b {
            Block::Paragraph { src, page_break, placeholder, .. } => {
                *src = None;
                *page_break = !*page_break;
                *placeholder = false;
                true
            }
            Block::Heading { src, page_break, .. } => {
                *src = None;
                *page_break = !*page_break;
                true
            }
            _ => false,
        }
    }

    pub fn toggle_quote(&mut self, path: &BlockPath) -> bool {
        let body = self.styles.body_style();
        let Some(b) = self.block_at(path) else { return false };
        let keep_level = match b {
            Block::Heading { level, .. } => Some(*level),
            _ => None,
        };
        let was_quote = matches!(b, Block::Paragraph { quote: true, .. } | Block::Heading { quote: true, .. });
        let next_style = if was_quote {
            body
        } else if self.styles.lookup("paragraph", "Quotations").is_some() {
            Some("Quotations".into())
        } else {
            return false;
        };
        self.set_block_kind(path, keep_level, next_style)
    }

    pub fn insert_paragraph_after(&mut self, top_idx: usize) -> BlockPath {
        let style = self.styles.body_style();
        let at = (top_idx + 1).min(self.blocks.len());
        self.blocks.insert(
            at,
            Block::Paragraph { src: None, xattrs: Vec::new(), style, page_break: false, quote: false, placeholder: false, inlines: Vec::new() },
        );
        BlockPath::Top(at)
    }

    pub fn toggle_top_list(&mut self, top_idx: usize, kind: &str) -> Option<BlockPath> {
        let action = match self.blocks.get(top_idx)? {
            Block::List { xattrs, .. } => {
                let cur_kind = xattrs
                    .iter()
                    .find(|(k, _)| k == "text:style-name")
                    .and_then(|(_, v)| self.styles.list_kind(&decode(v)))
                    .unwrap_or("bullet");
                if cur_kind != kind { 1u8 } else { 2u8 }
            }
            Block::Paragraph { .. } | Block::Heading { .. } => 3u8,
            _ => return None,
        };
        match action {
            1 => {
                let next_style = self.styles.ensure_list_style(kind);
                if let Some(Block::List { src, xattrs, .. }) = self.blocks.get_mut(top_idx) {
                    *src = None;
                    set_attr(xattrs, "text:style-name", Some(next_style.as_str()), 0);
                }
                Some(BlockPath::ListItem { path: Box::new(BlockPath::Top(top_idx)), item: 0, block: 0 })
            }
            2 => {
                let lifted: Vec<Block> = match self.blocks.get(top_idx)? {
                    Block::List { items, .. } => items.iter().flat_map(|it| it.blocks.clone()).collect(),
                    _ => return None,
                };
                if lifted.is_empty() {
                    return None;
                }
                self.blocks.splice(top_idx..=top_idx, lifted);
                Some(BlockPath::Top(top_idx))
            }
            _ => {
                let st = self.styles.ensure_list_style(kind);
                let b = self.blocks.remove(top_idx);
                let xattrs = vec![("text:style-name".into(), esc_attr(&st))];
                self.blocks.insert(
                    top_idx,
                    Block::List { src: None, xattrs, items: vec![ListItem { src: None, xattrs: Vec::new(), header: false, blocks: vec![b] }] },
                );
                Some(BlockPath::ListItem { path: Box::new(BlockPath::Top(top_idx)), item: 0, block: 0 })
            }
        }
    }

    /// Indents (sinks) a list item under the preceding sibling list item.
    pub fn indent_list_item(&mut self, path: &BlockPath) -> Option<BlockPath> {
        let BlockPath::ListItem { path: list_path, item, block } = path else { return None };
        let item = *item;
        let block = *block;
        if item == 0 {
            return None;
        }
        let Block::List { src, xattrs, items } = self.block_at_mut(list_path)? else { return None };
        if item >= items.len() {
            return None;
        }
        *src = None;
        let list_xattrs = xattrs.clone();
        let mut moved = items.remove(item);
        moved.src = None;
        let prev = &mut items[item - 1];
        prev.src = None;
        if let Some(Block::List { src: nsrc, items: nitems, .. }) = prev.blocks.last_mut() {
            *nsrc = None;
            let new_item_idx = nitems.len();
            nitems.push(moved);
            let nested_list_path = BlockPath::ListItem { path: list_path.clone(), item: item - 1, block: prev.blocks.len() - 1 };
            Some(BlockPath::ListItem { path: Box::new(nested_list_path), item: new_item_idx, block })
        } else {
            let nested_block_idx = prev.blocks.len();
            prev.blocks.push(Block::List { src: None, xattrs: list_xattrs, items: vec![moved] });
            let nested_list_path = BlockPath::ListItem { path: list_path.clone(), item: item - 1, block: nested_block_idx };
            Some(BlockPath::ListItem { path: Box::new(nested_list_path), item: 0, block })
        }
    }

    /// Outdents (lifts) a list item up one level into its parent list, or out of
    /// a top-level list into top-level blocks.
    pub fn outdent_list_item(&mut self, path: &BlockPath) -> Option<BlockPath> {
        let BlockPath::ListItem { path: list_path, item, block } = path else { return None };
        let item = *item;
        let block = *block;
        match list_path.as_ref() {
            BlockPath::ListItem { path: outer_list_path, item: outer_item, block: nested_block_idx } => {
                let outer_item = *outer_item;
                let nested_block_idx = *nested_block_idx;
                let Block::List { src: osrc, items: oitems, .. } = self.block_at_mut(outer_list_path)? else { return None };
                *osrc = None;
                let parent_it = oitems.get_mut(outer_item)?;
                parent_it.src = None;
                let (lifted, remove_nested) = match parent_it.blocks.get_mut(nested_block_idx)? {
                    Block::List { src: nsrc, xattrs: nx, items: nitems } => {
                        if item >= nitems.len() {
                            return None;
                        }
                        *nsrc = None;
                        let mut lifted = nitems.remove(item);
                        lifted.src = None;
                        let trailing: Vec<ListItem> = nitems.drain(item..).collect();
                        if !trailing.is_empty() {
                            lifted.blocks.push(Block::List { src: None, xattrs: nx.clone(), items: trailing });
                        }
                        (lifted, nitems.is_empty())
                    }
                    _ => return None,
                };
                if remove_nested {
                    parent_it.blocks.remove(nested_block_idx);
                }
                let insert_at = outer_item + 1;
                oitems.insert(insert_at, lifted);
                Some(BlockPath::ListItem { path: outer_list_path.clone(), item: insert_at, block })
            }
            BlockPath::Top(top_idx) => {
                let top_idx = *top_idx;
                let (xattrs, mut items) = match self.blocks.get(top_idx)? {
                    Block::List { xattrs, items, .. } if item < items.len() => (xattrs.clone(), items.clone()),
                    _ => return None,
                };
                let mut lifted_it = items.remove(item);
                let after: Vec<ListItem> = items.drain(item..).collect();
                let before = items;
                let mut replacement = Vec::new();
                if !before.is_empty() {
                    replacement.push(Block::List { src: None, xattrs: xattrs.clone(), items: before });
                }
                let lifted_start = top_idx + replacement.len();
                for b in &mut lifted_it.blocks {
                    clear_block_src(b);
                }
                let lifted_len = lifted_it.blocks.len();
                replacement.extend(lifted_it.blocks);
                if !after.is_empty() {
                    replacement.push(Block::List { src: None, xattrs, items: after });
                }
                self.blocks.splice(top_idx..=top_idx, replacement);
                Some(BlockPath::Top(lifted_start + block.min(lifted_len.saturating_sub(1))))
            }
            _ => None,
        }
    }

    /// Adds a column after `after_col` across every row of the table at `table_path`.
    pub fn table_add_col(&mut self, table_path: &BlockPath, after_col: usize) -> Option<BlockPath> {
        let style = self.styles.body_style();
        let Block::Table { src, pre, rows, .. } = self.block_at_mut(table_path)? else { return None };
        if rows.is_empty() {
            return None;
        }
        *src = None;
        *pre = None;
        let at = after_col + 1;
        for r in rows.iter_mut() {
            r.src = None;
            let ins = at.min(r.cells.len());
            r.cells.insert(
                ins,
                TableCell {
                    src: None,
                    xattrs: vec![("office:value-type".into(), "string".into())],
                    blocks: vec![Block::Paragraph {
                        src: None,
                        xattrs: Vec::new(),
                        style: style.clone(),
                        page_break: false,
                        quote: false,
                        placeholder: false,
                        inlines: Vec::new(),
                    }],
                },
            );
        }
        let col = at.min(rows[0].cells.len().saturating_sub(1));
        Some(BlockPath::TableCell { path: Box::new(table_path.clone()), row: 0, col, block: 0 })
    }

    /// Deletes column `col_idx` across every row of the table at `table_path`
    /// (refusing if any row has only one column).
    pub fn table_del_col(&mut self, table_path: &BlockPath, col_idx: usize) -> Option<BlockPath> {
        let Block::Table { src, pre, rows, .. } = self.block_at_mut(table_path)? else { return None };
        if rows.is_empty() || rows.iter().any(|r| r.cells.len() <= 1 || col_idx >= r.cells.len()) {
            return None;
        }
        *src = None;
        *pre = None;
        for r in rows.iter_mut() {
            r.src = None;
            r.cells.remove(col_idx);
        }
        let col = col_idx.min(rows[0].cells.len().saturating_sub(1));
        Some(BlockPath::TableCell { path: Box::new(table_path.clone()), row: 0, col, block: 0 })
    }

    /// Splits the text block at `path` at `byte_offset` into two sibling blocks
    /// (or two sibling list items when inside a list item's final block).
    /// Pressing Enter on an empty list item lifts it out of the list.
    pub fn split_block(&mut self, path: &BlockPath, byte_offset: usize) -> Option<BlockPath> {
        if let BlockPath::ListItem { path: lp, item, block: 0 } = path
            && let Some(Block::List { items, .. }) = self.block_at(lp)
            && items.get(*item).is_some_and(|it| it.blocks.len() == 1)
            && let Some(Block::Paragraph { inlines, .. } | Block::Heading { inlines, .. }) = self.block_at(path)
            && inlines_text(inlines).is_empty()
            && let Some(lifted) = self.outdent_list_item(path)
        {
            return Some(lifted);
        }
        let body_style = self.styles.body_style();
        let (is_heading, style, quote, left_inlines, right_inlines) = match self.block_at(path)? {
            Block::Paragraph { style, quote, inlines, .. } => {
                let (l, r) = split_inlines_at(inlines.clone(), byte_offset);
                (false, style.clone(), *quote, l, r)
            }
            Block::Heading { style, quote, inlines, .. } => {
                let (l, r) = split_inlines_at(inlines.clone(), byte_offset);
                (true, style.clone(), *quote, l, r)
            }
            _ => return None,
        };
        let right_block = if is_heading && right_inlines.is_empty() {
            Block::Paragraph { src: None, xattrs: Vec::new(), style: body_style, page_break: false, quote: false, placeholder: false, inlines: Vec::new() }
        } else {
            Block::Paragraph {
                src: None,
                xattrs: Vec::new(),
                style: if is_heading { body_style } else { style },
                page_break: false,
                quote: if is_heading { false } else { quote },
                placeholder: false,
                inlines: right_inlines,
            }
        };
        if let Some(b) = self.block_at_mut(path) {
            match b {
                Block::Paragraph { src, inlines, placeholder, .. } => {
                    *src = None;
                    *placeholder = false;
                    *inlines = left_inlines;
                }
                Block::Heading { src, inlines, .. } => {
                    *src = None;
                    *inlines = left_inlines;
                }
                _ => return None,
            }
        }
        self.insert_sibling_after(path, right_block)
    }

    fn insert_sibling_after(&mut self, path: &BlockPath, next_block: Block) -> Option<BlockPath> {
        match path {
            BlockPath::Top(i) => {
                let at = (*i + 1).min(self.blocks.len());
                self.blocks.insert(at, next_block);
                Some(BlockPath::Top(at))
            }
            BlockPath::ListItem { path: lp, item, block } => {
                let Block::List { src, items, .. } = self.block_at_mut(lp)? else { return None };
                *src = None;
                let it = items.get_mut(*item)?;
                it.src = None;
                if *block + 1 == it.blocks.len() {
                    let at = (*item + 1).min(items.len());
                    items.insert(at, ListItem { src: None, xattrs: Vec::new(), header: false, blocks: vec![next_block] });
                    Some(BlockPath::ListItem { path: lp.clone(), item: at, block: 0 })
                } else {
                    let at = (*block + 1).min(it.blocks.len());
                    it.blocks.insert(at, next_block);
                    Some(BlockPath::ListItem { path: lp.clone(), item: *item, block: at })
                }
            }
            BlockPath::TableCell { path: tp, row, col, block } => {
                let Block::Table { src, rows, .. } = self.block_at_mut(tp)? else { return None };
                *src = None;
                let r = rows.get_mut(*row)?;
                r.src = None;
                let c = r.cells.get_mut(*col)?;
                c.src = None;
                let at = (*block + 1).min(c.blocks.len());
                c.blocks.insert(at, next_block);
                Some(BlockPath::TableCell { path: tp.clone(), row: *row, col: *col, block: at })
            }
            BlockPath::Section { path: sp, block } => {
                let Block::Section { src, blocks, .. } = self.block_at_mut(sp)? else { return None };
                *src = None;
                let at = (*block + 1).min(blocks.len());
                blocks.insert(at, next_block);
                Some(BlockPath::Section { path: sp.clone(), block: at })
            }
        }
    }

    /// Pastes plain multi-line text or rich HTML at `from..to` in the block at `path`,
    /// splitting multi-paragraph content into separate ODF paragraphs/items and
    /// preserving inline formatting (`strong`, `em`, `underline`, `strike`, safe links).
    /// Returns the resulting `(cursor_path, caret_byte_offset)`.
    pub fn paste_rich(&mut self, path: &BlockPath, from: usize, to: usize, raw: &str) -> Option<(BlockPath, usize)> {
        if raw.is_empty() {
            return None;
        }
        let body_style = self.styles.body_style();
        let (style, quote, orig_inlines) = match self.block_at(path)? {
            Block::Paragraph { style, quote, inlines, .. } => (style.clone(), *quote, inlines.clone()),
            Block::Heading { style, quote, inlines, .. } => (style.clone(), *quote, inlines.clone()),
            _ => return None,
        };
        let total = inlines_text(&orig_inlines).len();
        let a = from.min(total);
        let z = to.max(a).min(total);
        let (prefix, rest) = split_inlines_at(orig_inlines, a);
        let (_, suffix) = split_inlines_at(rest, z - a);
        let base_marks = prefix
            .iter()
            .rev()
            .find_map(|i| match i {
                Inline::Text { marks, .. } => Some(marks.clone()),
                _ => None,
            })
            .unwrap_or_default();
        let mut paras = parse_paste_paragraphs(raw, &base_marks);
        if paras.is_empty() {
            return None;
        }
        if paras.len() == 1 {
            let p0 = paras.remove(0);
            let inserted_len = inlines_text(&p0).len();
            let mut merged = prefix;
            append_inlines(&mut merged, p0);
            append_inlines(&mut merged, suffix);
            if let Some(b) = self.block_at_mut(path) {
                match b {
                    Block::Paragraph { src, inlines, placeholder, .. } => {
                        *src = None;
                        *placeholder = false;
                        *inlines = merged;
                    }
                    Block::Heading { src, inlines, .. } => {
                        *src = None;
                        *inlines = merged;
                    }
                    _ => return None,
                }
            }
            return Some((path.clone(), a + inserted_len));
        }
        let first_p = paras.remove(0);
        let last_p = paras.pop().unwrap();
        let last_caret = inlines_text(&last_p).len();
        let mut head_inlines = prefix;
        append_inlines(&mut head_inlines, first_p);
        if let Some(b) = self.block_at_mut(path) {
            match b {
                Block::Paragraph { src, inlines, placeholder, .. } => {
                    *src = None;
                    *placeholder = false;
                    *inlines = head_inlines;
                }
                Block::Heading { src, inlines, .. } => {
                    *src = None;
                    *inlines = head_inlines;
                }
                _ => return None,
            }
        }
        let mut cur_path = path.clone();
        let new_style = style.or(body_style);
        for mid in paras {
            let blk = Block::Paragraph {
                src: None,
                xattrs: Vec::new(),
                style: new_style.clone(),
                page_break: false,
                quote,
                placeholder: false,
                inlines: mid,
            };
            cur_path = self.insert_sibling_after(&cur_path, blk)?;
        }
        let mut tail_inlines = last_p;
        append_inlines(&mut tail_inlines, suffix);
        let last_blk = Block::Paragraph {
            src: None,
            xattrs: Vec::new(),
            style: new_style,
            page_break: false,
            quote,
            placeholder: false,
            inlines: tail_inlines,
        };
        let end_path = self.insert_sibling_after(&cur_path, last_blk)?;
        Some((end_path, last_caret))
    }

    /// Merges the block at `path` backward into its predecessor (Backspace at byte 0).
    /// Inside a list item's first block, lifts the item out of the list. On a leading
    /// heading, converts it to a body paragraph. Returns `(new_cursor_path, caret_byte)`.
    pub fn merge_with_prev(&mut self, path: &BlockPath) -> Option<(BlockPath, usize)> {
        if let BlockPath::ListItem { block: 0, .. } = path
            && let Some(lifted) = self.outdent_list_item(path)
        {
            return Some((lifted, 0));
        }
        if matches!(path, BlockPath::Top(0))
            && matches!(self.block_at(path), Some(Block::Heading { .. }))
        {
            let st = self.styles.body_style();
            self.set_block_kind(path, None, st);
            return Some((path.clone(), 0));
        }
        let (prev_path, cur_inlines, cur_empty) = match self.block_at(path)? {
            Block::Paragraph { inlines, .. } | Block::Heading { inlines, .. } => {
                let prev = match path {
                    BlockPath::Top(i) if *i > 0 => BlockPath::Top(*i - 1),
                    BlockPath::ListItem { path: lp, item, block } if *block > 0 => {
                        BlockPath::ListItem { path: lp.clone(), item: *item, block: *block - 1 }
                    }
                    BlockPath::TableCell { path: tp, row, col, block } if *block > 0 => {
                        BlockPath::TableCell { path: tp.clone(), row: *row, col: *col, block: *block - 1 }
                    }
                    BlockPath::Section { path: sp, block } if *block > 0 => {
                        BlockPath::Section { path: sp.clone(), block: *block - 1 }
                    }
                    _ => return None,
                };
                (prev, inlines.clone(), inlines_text(inlines).is_empty())
            }
            _ => return None,
        };
        if matches!(self.block_at(&prev_path), Some(Block::Paragraph { .. } | Block::Heading { .. })) {
            let join_at = match self.block_at_mut(&prev_path)? {
                Block::Paragraph { src, inlines, placeholder, .. } => {
                    *src = None;
                    *placeholder = false;
                    let off = inlines_text(inlines).len();
                    append_inlines(inlines, cur_inlines);
                    off
                }
                Block::Heading { src, inlines, .. } => {
                    *src = None;
                    let off = inlines_text(inlines).len();
                    append_inlines(inlines, cur_inlines);
                    off
                }
                _ => return None,
            };
            self.delete_block(path)?;
            return Some((prev_path, join_at));
        }
        if cur_empty {
            let pe = self.prev_editable_path(path)?;
            self.delete_block(path)?;
            let end = match self.block_at(&pe) {
                Some(Block::Paragraph { inlines, .. } | Block::Heading { inlines, .. }) => inlines_text(inlines).len(),
                _ => 0,
            };
            return Some((pe, end));
        }
        None
    }

    /// Merges the following sibling text block into `path` (Delete at end of block).
    /// Returns `(path, join_byte_offset)`.
    pub fn merge_with_next(&mut self, path: &BlockPath) -> Option<(BlockPath, usize)> {
        let next_path = match path {
            BlockPath::Top(i) => BlockPath::Top(*i + 1),
            BlockPath::ListItem { path: lp, item, block } => {
                let next_in_item = BlockPath::ListItem { path: lp.clone(), item: *item, block: *block + 1 };
                if self.block_at(&next_in_item).is_some() {
                    next_in_item
                } else {
                    BlockPath::ListItem { path: lp.clone(), item: *item + 1, block: 0 }
                }
            }
            BlockPath::TableCell { path: tp, row, col, block } => {
                BlockPath::TableCell { path: tp.clone(), row: *row, col: *col, block: *block + 1 }
            }
            BlockPath::Section { path: sp, block } => {
                BlockPath::Section { path: sp.clone(), block: *block + 1 }
            }
        };
        let next_inlines = match self.block_at(&next_path)? {
            Block::Paragraph { inlines, .. } | Block::Heading { inlines, .. } => inlines.clone(),
            _ => return None,
        };
        let join_at = match self.block_at_mut(path)? {
            Block::Paragraph { src, inlines, placeholder, .. } => {
                *src = None;
                *placeholder = false;
                let off = inlines_text(inlines).len();
                append_inlines(inlines, next_inlines);
                off
            }
            Block::Heading { src, inlines, .. } => {
                *src = None;
                let off = inlines_text(inlines).len();
                append_inlines(inlines, next_inlines);
                off
            }
            _ => return None,
        };
        // If merging across adjacent list items, pull any trailing blocks of the next item along.
        if let (
            BlockPath::ListItem { path: lp1, item: it1, .. },
            BlockPath::ListItem { path: lp2, item: it2, block: 0 },
        ) = (path, &next_path)
            && lp1 == lp2
            && *it2 == *it1 + 1
            && let Some(Block::List { src, items, .. }) = self.block_at_mut(lp1)
        {
            *src = None;
            let removed = items.remove(*it2);
            let target = &mut items[*it1];
            target.src = None;
            for b in removed.blocks.into_iter().skip(1) {
                target.blocks.push(b);
            }
            return Some((path.clone(), join_at));
        }
        self.delete_block(&next_path)?;
        Some((path.clone(), join_at))
    }

    pub fn add_list_item(&mut self, list_top: usize, after_item: usize) -> Option<BlockPath> {
        let style = self.styles.body_style();
        let Block::List { src, items, .. } = self.blocks.get_mut(list_top)? else { return None };
        *src = None;
        let at = (after_item + 1).min(items.len());
        items.insert(
            at,
            ListItem {
                src: None,
                xattrs: Vec::new(),
                header: false,
                blocks: vec![Block::Paragraph { src: None, xattrs: Vec::new(), style, page_break: false, quote: false, placeholder: false, inlines: Vec::new() }],
            },
        );
        Some(BlockPath::ListItem { path: Box::new(BlockPath::Top(list_top)), item: at, block: 0 })
    }

    pub fn insert_table_after(&mut self, top_idx: usize, cols: usize, rows_count: usize) -> BlockPath {
        let cols = cols.clamp(1, 10);
        let rows_count = rows_count.clamp(1, 20);
        let style = self.styles.body_style();
        let make_cell = || TableCell {
            src: None,
            xattrs: vec![("office:value-type".into(), "string".into())],
            blocks: vec![Block::Paragraph { src: None, xattrs: Vec::new(), style: style.clone(), page_break: false, quote: false, placeholder: false, inlines: Vec::new() }],
        };
        let rows: Vec<TableRow> = (0..rows_count)
            .map(|r| TableRow { src: None, xattrs: Vec::new(), header: r == 0, cells: (0..cols).map(|_| make_cell()).collect() })
            .collect();
        let at = (top_idx + 1).min(self.blocks.len());
        self.blocks.insert(at, Block::Table { src: None, xattrs: Vec::new(), pre: None, hdr: None, rows });
        BlockPath::TableCell { path: Box::new(BlockPath::Top(at)), row: 0, col: 0, block: 0 }
    }

    pub fn table_add_row(&mut self, table_top: usize, after_row: usize) -> Option<BlockPath> {
        let style = self.styles.body_style();
        let Block::Table { src, rows, .. } = self.blocks.get_mut(table_top)? else { return None };
        *src = None;
        let cols = rows.first().map_or(2, |r| r.cells.len().max(1));
        let cells: Vec<TableCell> = (0..cols)
            .map(|_| TableCell {
                src: None,
                xattrs: vec![("office:value-type".into(), "string".into())],
                blocks: vec![Block::Paragraph { src: None, xattrs: Vec::new(), style: style.clone(), page_break: false, quote: false, placeholder: false, inlines: Vec::new() }],
            })
            .collect();
        let at = (after_row + 1).min(rows.len());
        let header = at > 0 && rows.get(at - 1).is_some_and(|r| r.header) && rows.get(at).is_some_and(|r| r.header);
        rows.insert(at, TableRow { src: None, xattrs: Vec::new(), header, cells });
        Some(BlockPath::TableCell { path: Box::new(BlockPath::Top(table_top)), row: at, col: 0, block: 0 })
    }

    pub fn table_del_row(&mut self, table_top: usize, row_idx: usize) -> bool {
        let Some(Block::Table { src, rows, .. }) = self.blocks.get_mut(table_top) else { return false };
        if rows.len() <= 1 || row_idx >= rows.len() {
            return false;
        }
        *src = None;
        rows.remove(row_idx);
        true
    }

    pub fn delete_top_block(&mut self, top_idx: usize) -> bool {
        if self.blocks.len() <= 1 || top_idx >= self.blocks.len() {
            return false;
        }
        self.blocks.remove(top_idx);
        true
    }

    /// Whether the block at `path` can be deleted without leaving an empty document or empty table cell.
    pub fn can_delete_block(&self, path: &BlockPath) -> bool {
        match path {
            BlockPath::Top(_) => self.blocks.len() > 1,
            BlockPath::ListItem { path: lp, item, .. } => match self.block_at(lp) {
                Some(Block::List { items, .. }) => {
                    items.get(*item).is_some_and(|it| it.blocks.len() > 1) || items.len() > 1 || self.can_delete_block(lp)
                }
                _ => false,
            },
            BlockPath::TableCell { path: tp, row, col, .. } => match self.block_at(tp) {
                Some(Block::Table { rows, .. }) => rows.get(*row).and_then(|r| r.cells.get(*col)).is_some_and(|c| c.blocks.len() > 1),
                _ => false,
            },
            BlockPath::Section { path: sp, .. } => match self.block_at(sp) {
                Some(Block::Section { blocks, .. }) => blocks.len() > 1 || self.can_delete_block(sp),
                _ => false,
            },
        }
    }

    /// Deletes the block at `path` (never deleting an enclosing table/list/section when only a child block is selected).
    pub fn delete_block(&mut self, path: &BlockPath) -> Option<BlockPath> {
        match path {
            BlockPath::Top(i) => {
                if !self.delete_top_block(*i) {
                    return None;
                }
                Some(BlockPath::Top((*i).min(self.blocks.len().saturating_sub(1))))
            }
            BlockPath::ListItem { path: lp, item, block } => {
                let (item_blocks_len, list_len) = match self.block_at(lp) {
                    Some(Block::List { items, .. }) => (items.get(*item).map_or(0, |it| it.blocks.len()), items.len()),
                    _ => return None,
                };
                if item_blocks_len > 1 {
                    if *block >= item_blocks_len {
                        return None;
                    }
                    if let Some(Block::List { src, items, .. }) = self.block_at_mut(lp) {
                        *src = None;
                        let it = &mut items[*item];
                        it.src = None;
                        it.blocks.remove(*block);
                        let nb = (*block).min(it.blocks.len() - 1);
                        return Some(BlockPath::ListItem { path: lp.clone(), item: *item, block: nb });
                    }
                    None
                } else if list_len > 1 {
                    if *item >= list_len {
                        return None;
                    }
                    if let Some(Block::List { src, items, .. }) = self.block_at_mut(lp) {
                        *src = None;
                        items.remove(*item);
                        let ni = (*item).min(items.len() - 1);
                        return Some(BlockPath::ListItem { path: lp.clone(), item: ni, block: 0 });
                    }
                    None
                } else {
                    self.delete_block(lp)
                }
            }
            BlockPath::TableCell { path: tp, row, col, block } => {
                let ok = match self.block_at(tp) {
                    Some(Block::Table { rows, .. }) => rows
                        .get(*row)
                        .and_then(|r| r.cells.get(*col))
                        .is_some_and(|c| c.blocks.len() > 1 && *block < c.blocks.len()),
                    _ => false,
                };
                if !ok {
                    return None;
                }
                let Some(Block::Table { src, rows, .. }) = self.block_at_mut(tp) else { return None };
                let r = rows.get_mut(*row)?;
                let c = r.cells.get_mut(*col)?;
                *src = None;
                r.src = None;
                c.src = None;
                c.blocks.remove(*block);
                let nb = (*block).min(c.blocks.len() - 1);
                Some(BlockPath::TableCell { path: tp.clone(), row: *row, col: *col, block: nb })
            }
            BlockPath::Section { path: sp, block } => {
                let sec_len = match self.block_at(sp) {
                    Some(Block::Section { blocks, .. }) => blocks.len(),
                    _ => return None,
                };
                if sec_len > 1 {
                    if *block >= sec_len {
                        return None;
                    }
                    if let Some(Block::Section { src, blocks, .. }) = self.block_at_mut(sp) {
                        *src = None;
                        blocks.remove(*block);
                        let nb = (*block).min(blocks.len() - 1);
                        return Some(BlockPath::Section { path: sp.clone(), block: nb });
                    }
                    None
                } else {
                    self.delete_block(sp)
                }
            }
        }
    }
}

/// Top-level block index for any `BlockPath`.
pub fn top_index(p: &BlockPath) -> usize {
    match p {
        BlockPath::Top(i) => *i,
        BlockPath::ListItem { path, .. } | BlockPath::TableCell { path, .. } | BlockPath::Section { path, .. } => top_index(path),
    }
}

fn clear_block_src(b: &mut Block) {
    match b {
        Block::Paragraph { src, .. }
        | Block::Heading { src, .. }
        | Block::List { src, .. }
        | Block::Table { src, .. }
        | Block::Section { src, .. }
        | Block::OpaqueBlock { src, .. } => *src = None,
    }
}

fn append_inlines(dst: &mut Vec<Inline>, src: Vec<Inline>) {
    for inl in src {
        match inl {
            Inline::Text { text, marks } => Parser::push_text(dst, text, &marks),
            other => dst.push(other),
        }
    }
}

/// Splits an inline run list at UTF-8 byte offset `at` into `(left, right)`.
fn split_inlines_at(inlines: Vec<Inline>, at: usize) -> (Vec<Inline>, Vec<Inline>) {
    let mut left = Vec::new();
    let mut right = Vec::new();
    let mut off = 0usize;
    for inl in inlines {
        match inl {
            Inline::Text { text, marks } => {
                let end = off + text.len();
                if end <= at {
                    Parser::push_text(&mut left, text, &marks);
                } else if off >= at {
                    Parser::push_text(&mut right, text, &marks);
                } else {
                    let cut = clamp_char_boundary(&text, at - off);
                    if cut > 0 {
                        Parser::push_text(&mut left, text[..cut].to_owned(), &marks);
                    }
                    if cut < text.len() {
                        Parser::push_text(&mut right, text[cut..].to_owned(), &marks);
                    }
                }
                off = end;
            }
            Inline::HardBreak { src, marks } => {
                if off < at {
                    left.push(Inline::HardBreak { src, marks });
                } else {
                    right.push(Inline::HardBreak { src, marks });
                }
                off += 1;
            }
            Inline::OpaqueInline { src, raw, name, label, marks } => {
                let len = label.len();
                if off + len <= at {
                    left.push(Inline::OpaqueInline { src, raw, name, label, marks });
                } else {
                    right.push(Inline::OpaqueInline { src, raw, name, label, marks });
                }
                off += len;
            }
        }
    }
    (left, right)
}

fn has_closing_tag(haystack: &str, lower_tag: &str) -> bool {
    let hb = haystack.as_bytes();
    let tb = lower_tag.as_bytes();
    let mut i = 0;
    while i + 2 + tb.len() < hb.len() {
        if hb[i] == b'<' && hb[i + 1] == b'/' {
            let start = i + 2;
            let end = start + tb.len();
            if hb[start..end].eq_ignore_ascii_case(tb) {
                let mut k = end;
                while k < hb.len() && hb[k].is_ascii_whitespace() {
                    k += 1;
                }
                if k < hb.len() && hb[k] == b'>' {
                    return true;
                }
            }
        }
        i += 1;
    }
    false
}

/// Returns true if `s` contains an actual HTML formatting/block tag (`<tag>...</tag>`,
/// `<br>`, `<br/>`) rather than ordinary text or code like `Option<Span>`, `Request<B>`,
/// or `#include <span>`.
fn looks_like_html_fragment(s: &str) -> bool {
    const TAGS: &[&str] = &[
        "p", "div", "br", "li", "ul", "ol", "h1", "h2", "h3", "h4", "h5", "h6",
        "b", "strong", "i", "em", "u", "s", "del", "a", "span", "blockquote",
        "pre", "code", "table", "tr", "td", "th",
    ];
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'<' {
            let mut j = i + 1;
            let closing = j < bytes.len() && bytes[j] == b'/';
            if closing {
                j += 1;
            }
            let name_start = j;
            while j < bytes.len() && bytes[j].is_ascii_alphanumeric() {
                j += 1;
            }
            if !closing && j > name_start && j < bytes.len() {
                let delim = bytes[j];
                if (delim == b'>' || delim == b'/' || delim.is_ascii_whitespace()) && s[j..].contains('>') {
                    let tag = &s[name_start..j];
                    let lower = tag.to_ascii_lowercase();
                    if TAGS.contains(&lower.as_str()) {
                        // Every tag except void `<br>` must have a matching closing tag so
                        // code generics (`Option<Span>`, `Request<B>`) and C++ headers
                        // (`#include <span>`) always paste verbatim as plain text.
                        if lower == "br" && tag == "br" {
                            return true;
                        }
                        if lower != "br" && has_closing_tag(&s[j..], &lower) {
                            return true;
                        }
                    }
                }
            }
        }
        i += 1;
    }
    false
}

/// Parses plain multi-line text or simple HTML paste fragments into paragraph inline lists.
fn parse_paste_paragraphs(raw: &str, base: &Marks) -> Vec<Vec<Inline>> {
    let norm = raw.replace("\r\n", "\n").replace('\r', "\n");
    if !looks_like_html_fragment(&norm) {
        return norm
            .split('\n')
            .map(|line| {
                let mut v = Vec::new();
                if !line.is_empty() {
                    Parser::push_text(&mut v, strip_not_xml(line), base);
                }
                v
            })
            .collect();
    }
    // Lightweight HTML fragment parser for clipboard paste: tracks inline formatting
    // tags and splits block tags into separate paragraphs, discarding scripts/styles.
    let mut paras: Vec<Vec<Inline>> = vec![Vec::new()];
    let mut stack: Vec<(String, Marks)> = vec![(String::new(), base.clone())];
    let mut skip_depth = 0usize;
    let mut i = 0usize;
    let bytes = norm.as_bytes();
    let push_para = |paras: &mut Vec<Vec<Inline>>| {
        if !paras.last().is_some_and(Vec::is_empty) {
            paras.push(Vec::new());
        }
    };
    while i < bytes.len() {
        if bytes[i] == b'<'
            && let Some(gt_rel) = norm[i..].find('>') {
                let tag_raw = &norm[i + 1..i + gt_rel];
                i += gt_rel + 1;
                let trimmed = tag_raw.trim();
                if trimmed.is_empty() || trimmed.starts_with('!') || trimmed.starts_with('?') {
                    continue;
                }
                let closing = trimmed.starts_with('/');
                let body = trimmed.trim_start_matches('/').trim_end_matches('/').trim();
                let name = body.split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or("").to_ascii_lowercase();
                if matches!(name.as_str(), "script" | "style" | "head") {
                    if closing {
                        skip_depth = skip_depth.saturating_sub(1);
                    } else if !trimmed.ends_with('/') {
                        skip_depth += 1;
                    }
                    continue;
                }
                if skip_depth > 0 {
                    continue;
                }
                if name == "br" {
                    let m = stack.last().map(|(_, m)| m.clone()).unwrap_or_default();
                    paras.last_mut().unwrap().push(Inline::HardBreak { src: None, marks: m });
                    continue;
                }
                if matches!(name.as_str(), "p" | "div" | "li" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "blockquote" | "tr") {
                    push_para(&mut paras);
                    continue;
                }
                if closing {
                    if let Some(pos) = stack.iter().rposition(|(n, _)| n == &name)
                        && pos > 0 {
                            stack.truncate(pos);
                        }
                } else if !trimmed.ends_with('/') {
                    let mut m = stack.last().map(|(_, m)| m.clone()).unwrap_or_default();
                    match name.as_str() {
                        "b" | "strong" => m.strong = Some(default_fmt_props(InlineFmt::Strong)),
                        "i" | "em" => m.em = Some(default_fmt_props(InlineFmt::Em)),
                        "u" => m.underline = Some(default_fmt_props(InlineFmt::Underline)),
                        "s" | "del" | "strike" => m.strike = Some(default_fmt_props(InlineFmt::Strike)),
                        "a" => {
                            if let Some(href) = html_attr_href(body).filter(|h| safe_href(h)) {
                                m.link = Some(LinkMark { href, xattrs: vec![("xlink:type".into(), "simple".into())] });
                            }
                        }
                        _ => {}
                    }
                    stack.push((name, m));
                }
                continue;
            }
        let next_lt = if bytes[i] == b'<' {
            // Unclosed '<' with no matching '>': emit '<' as literal text and advance past it.
            norm[i + 1..].find('<').map_or(bytes.len(), |r| i + 1 + r)
        } else {
            norm[i..].find('<').map_or(bytes.len(), |r| i + r)
        };
        if skip_depth == 0 {
            let chunk = decode(&norm[i..next_lt]);
            let cleaned = strip_not_xml(&collapse_ws(&chunk));
            if !cleaned.is_empty() && !(cleaned == " " && paras.last().is_some_and(Vec::is_empty)) {
                let m = stack.last().map(|(_, m)| m.clone()).unwrap_or_default();
                Parser::push_text(paras.last_mut().unwrap(), cleaned, &m);
            }
        }
        i = next_lt;
    }
    if paras.len() > 1 && paras.last().is_some_and(Vec::is_empty) {
        paras.pop();
    }
    paras
}

fn html_attr_href(tag_body: &str) -> Option<String> {
    let lower = tag_body.to_ascii_lowercase();
    let idx = lower.find("href=")?;
    let rest = tag_body[idx + 5..].trim_start();
    if let Some(q) = rest.chars().next().filter(|&c| c == '"' || c == '\'') {
        let after = &rest[1..];
        let end = after.find(q)?;
        Some(decode(&after[..end]))
    } else {
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        Some(decode(&rest[..end]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_fodt_parses_and_round_trips_byte_for_byte() {
        let doc = parse_fodt(BLANK_FODT).expect("blank.fodt parses");
        assert!(!doc.tracking);
        assert!(!doc.macros);
        let out = serialize_fodt(&doc).expect("blank.fodt serializes");
        assert_eq!(out, BLANK_FODT, "no-edit round-trip must be byte-identical");
    }

    #[test]
    fn all_libreoffice_corpus_files_round_trip_byte_for_byte() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/writer/corpus");
        assert!(dir.exists(), "missing corpus dir: {}", dir.display());
        let mut checked = 0usize;
        let mut entries: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("fodt") {
                continue;
            }
            let src = std::fs::read_to_string(&path).unwrap();
            let doc = parse_fodt(&src).unwrap_or_else(|e| panic!("{} failed to parse: {e}", path.display()));
            let out = serialize_fodt(&doc).unwrap_or_else(|e| panic!("{} failed to serialize: {e}", path.display()));
            assert_eq!(out, src, "{} did not round-trip byte-for-byte", path.display());
            checked += 1;
        }
        assert!(checked >= 14, "expected all 14 corpus files, checked {checked}");
    }

    #[test]
    fn hostile_files_are_refused_or_sanitized() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/writer/corpus/hostile");
        assert!(dir.exists(), "missing hostile dir: {}", dir.display());
        for name in ["doctype-entity.fodt", "billion-laughs.fodt", "external-entity.fodt", "deep-nesting.fodt", "space-bomb.fodt"] {
            let src = std::fs::read_to_string(dir.join(name)).unwrap();
            assert!(parse_fodt(&src).is_err(), "{name} must be refused");
        }
        // Style injection and bad links must never produce unsafe CSS or javascript: hrefs in rendered HTML.
        let style_inj = std::fs::read_to_string(dir.join("style-injection.fodt")).unwrap();
        let html = render_html(&style_inj, "test", true).unwrap();
        assert!(
            !html.contains("evil.example")
                && !html.contains("expression(")
                && !html.contains("window.__PWNED")
                && !html.contains("x.htc")
                && !html.contains("javascript:")
                && !html.contains("<script")
                && !html.contains("onerror="),
            "CSS injection leaked: {html}"
        );
        // Verify no inline style attribute contains url( either (body text itself mentions "url(").
        for part in html.split("style=\"").skip(1) {
            let val = part.split('"').next().unwrap_or("");
            assert!(!val.contains("url("), "url( leaked into style attr: {val}");
        }

        let bad_links = std::fs::read_to_string(dir.join("bad-links.fodt")).unwrap();
        let html = render_html(&bad_links, "test", false).unwrap();
        assert!(!html.contains("javascript:") && !html.contains("file:///") && !html.contains("vnd.sun.star.script:"), "unsafe link leaked");

        let script_iframe = std::fs::read_to_string(dir.join("script-iframe.fodt")).unwrap();
        let html = render_html(&script_iframe, "test", false).unwrap();
        assert!(!html.contains("<script") && !html.contains("<iframe"), "raw script/iframe leaked");

        let ext_img = std::fs::read_to_string(dir.join("external-image.fodt")).unwrap();
        let html = render_html(&ext_img, "test", false).unwrap();
        assert!(!html.contains("evil.example") && !html.contains("file:///etc/hostname") && !html.contains("<img"), "external image or section-source leaked: {html}");
    }

    #[test]
    fn minimal_diff_edit_and_bold_auto_style_generation() {
        let mut doc = parse_fodt(BLANK_FODT).unwrap();
        let p0 = doc.first_editable_path().expect("blank.fodt has a paragraph");
        assert!(doc.set_block_text(&p0, "Hello Writer world"));
        assert!(doc.toggle_inline_fmt(&p0, 6, 12, InlineFmt::Strong));
        let saved = serialize_fodt(&doc).unwrap();
        assert!(saved.contains("Hello <text:span text:style-name=\"LT"), "expected LT<hash8> automatic style: {saved}");
        assert!(saved.contains(">Writer</text:span> world"));
        assert!(saved.contains("fo:font-weight=\"bold\""));
        // Re-parsing preserves the bold run and round-trips cleanly.
        let again = parse_fodt(&saved).unwrap();
        assert_eq!(serialize_fodt(&again).unwrap(), saved);
    }

    #[test]
    fn paired_marker_half_deletion_is_refused() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/writer/corpus/10-unknown.fodt");
        assert!(dir.exists(), "missing fixture: {}", dir.display());
        let src = std::fs::read_to_string(dir).unwrap();
        let mut doc = parse_fodt(&src).unwrap();
        assert!(doc.tracking, "10-unknown.fodt has tracked changes");
        assert!(doc.macros, "10-unknown.fodt has embedded macros");
        // Drop a block containing a bookmark-start / change-start without its matching end.
        let i = doc
            .blocks
            .iter()
            .position(|b| match b {
                Block::Paragraph { inlines, .. } => inlines.iter().any(|i| matches!(i, Inline::OpaqueInline { raw, .. } if raw.contains("bookmark-start"))),
                _ => false,
            })
            .expect("10-unknown.fodt must contain a bookmark-start paragraph");
        doc.blocks.remove(i);
        let err = serialize_fodt(&doc).unwrap_err();
        assert!(err.contains("refused"), "{err}");
    }

    #[test]
    fn replace_inlines_text_preserves_opaque_position_and_labels() {
        let mut inlines = vec![
            Inline::Text { text: "Hello".into(), marks: Marks::default() },
            Inline::OpaqueInline { src: None, raw: "<text:note><text:note-citation>1</text:note-citation></text:note>".into(), name: "text:note".into(), label: "1".into(), marks: Marks::default() },
            Inline::Text { text: " world".into(), marks: Marks::default() },
        ];
        replace_inlines_text(&mut inlines, "Hi1 world");
        assert_eq!(inlines.len(), 3, "footnote must stay in middle without duplicating label");
        assert!(matches!(&inlines[0], Inline::Text { text, .. } if text == "Hi"));
        assert!(matches!(&inlines[1], Inline::OpaqueInline { label, .. } if label == "1"));
        assert!(matches!(&inlines[2], Inline::Text { text, .. } if text == " world"));

        // Replacing a labeled opaque inline adjacent to identical characters must not drop user text.
        let mut rep = vec![
            Inline::Text { text: "ab".into(), marks: Marks::default() },
            Inline::OpaqueInline { src: None, raw: "<text:note><text:note-citation>b</text:note-citation></text:note>".into(), name: "text:note".into(), label: "b".into(), marks: Marks::default() },
            Inline::Text { text: "c".into(), marks: Marks::default() },
        ];
        replace_inlines_text(&mut rep, "abZc");
        let joined: String = rep.iter().map(|inl| match inl {
            Inline::Text { text, .. } => text.as_str(),
            Inline::HardBreak { .. } => "\n",
            Inline::OpaqueInline { label, .. } => label.as_str(),
        }).collect();
        assert_eq!(joined, "abZc", "replacing a labeled opaque inline must not drop replacement text");

        // Plain code with angle brackets must not be mistaken for HTML during paste.
        let plain_code = parse_paste_paragraphs("Vec<String> v;\nlet x = 1;", &Marks::default());
        assert_eq!(plain_code.len(), 2, "newlines must be preserved for plain text with generics");
        assert!(matches!(&plain_code[0][0], Inline::Text { text, .. } if text == "Vec<String> v;"));
        assert!(matches!(&plain_code[1][0], Inline::Text { text, .. } if text == "let x = 1;"));
        let c_inc = parse_paste_paragraphs("#include <stdio.h>\nint main() {}", &Marks::default());
        assert_eq!(c_inc.len(), 2);
        assert!(matches!(&c_inc[0][0], Inline::Text { text, .. } if text == "#include <stdio.h>"));
    }

    #[test]
    fn decode_bare_ampersands_is_linear_and_late_auto_styles_do_not_panic() {
        let amps = "&".repeat(200_000);
        assert_eq!(decode(&amps).len(), 200_000);
        assert_eq!(decode("a &amp; & b &lt; c"), "a & & b < c");

        // <office:automatic-styles> placed after <office:body> must not panic on style edit.
        let weird = r#"<?xml version="1.0" encoding="UTF-8"?>
<office:document xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0" office:version="1.4" office:mimetype="application/vnd.oasis.opendocument.text">
 <office:body><office:text><text:p>Hi</text:p></office:text></office:body>
 <office:automatic-styles/>
</office:document>"#;
        let mut doc = parse_fodt(weird).unwrap();
        let p0 = doc.first_editable_path().unwrap();
        assert!(doc.toggle_inline_fmt(&p0, 0, 2, InlineFmt::Strong));
        let out = serialize_fodt(&doc).unwrap();
        assert!(out.contains("fo:font-weight=\"bold\""));
    }

    #[test]
    fn page_break_on_placeholder_and_delete_block_inside_table_and_quote_on_heading() {
        // Placeholder paragraph with page break must be serialized.
        let empty = r#"<?xml version="1.0" encoding="UTF-8"?>
<office:document xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0" office:version="1.4" office:mimetype="application/vnd.oasis.opendocument.text">
 <office:body><office:text></office:text></office:body>
</office:document>"#;
        let mut doc = parse_fodt(empty).unwrap();
        let p0 = doc.first_editable_path().unwrap();
        assert!(matches!(doc.block_at(&p0), Some(Block::Paragraph { placeholder: true, .. })));
        assert!(doc.toggle_page_break(&p0));
        let out = serialize_fodt(&doc).unwrap();
        assert!(out.contains("fo:break-before=\"page\""), "page break on placeholder must save: {out}");

        // Delete block inside a table cell must not delete the table.
        let mut doc2 = parse_fodt(BLANK_FODT).unwrap();
        let before = doc2.blocks.len();
        let tp = doc2.insert_table_after(0, 2, 2);
        assert!(!doc2.can_delete_block(&tp));
        assert!(doc2.delete_block(&tp).is_none());
        assert_eq!(doc2.blocks.len(), before + 1, "table must survive delete_block on a single-block cell");

        // toggle_quote on a heading keeps heading level and checks styles.lookup.
        let mut doc3 = parse_fodt(empty).unwrap();
        let h = doc3.first_editable_path().unwrap();
        assert!(doc3.set_block_kind(&h, Some(2), None));
        assert!(!doc3.toggle_quote(&h), "document without Quotations style refuses toggle_quote");
        assert!(matches!(doc3.block_at(&h), Some(Block::Heading { level: 2, .. })));
    }

    #[test]
    fn outline_links_and_odt_export_round_trip() {
        let mut doc = parse_fodt(BLANK_FODT).unwrap();
        let p0 = doc.first_editable_path().expect("blank.fodt has a paragraph");
        assert!(doc.set_block_text(&p0, "Intro"));
        assert!(doc.set_block_kind(&p0, Some(1), doc.styles.heading_style(1)));
        let p2 = doc.insert_paragraph_after(top_index(&p0));
        assert!(doc.set_block_text(&p2, "Visit example"));
        assert!(doc.set_link(&p2, 6, 13, Some("https://example.org".into())));
        let saved = serialize_fodt(&doc).unwrap();
        assert_eq!(fodt_outline(&saved), vec![(1, "Intro".into(), 0)]);
        assert_eq!(fodt_links(&saved), vec!["https://example.org".to_owned()]);
        // Export to .odt zip and re-import through crate::odf::import!
        let odt = export_odt(&saved).unwrap();
        assert!(odt.starts_with(b"PK\x03\x04"));
        let re = crate::odf::import(&odt, "odt").expect("exported .odt re-imports cleanly");
        assert!(fodt_text(&re.text).contains("Intro"));
        assert!(fodt_text(&re.text).contains("Visit example"));
    }

    #[test]
    fn ods_export_round_trip() {
        let fods = crate::sheet::from_csv("Item,Cost\nTea,4.5\n").unwrap();
        let ods = export_ods(&fods).unwrap();
        assert!(ods.starts_with(b"PK\x03\x04"));
        let re = crate::odf::import(&ods, "ods").expect("exported .ods re-imports cleanly");
        let sheets = crate::sheet::parse(&re.text);
        assert_eq!(sheets.len(), 1);
        assert_eq!(sheets[0].rows, vec![vec!["Item", "Cost"], vec!["Tea", "4.5"]]);
        assert!(export_ods("<not-odf/>").unwrap_err().contains("flat ODS"));
        // Single-quoted root attribute containing a double quote must be escaped in exported parts.
        let tricky = fods.replace("office:version=\"1.4\"", "office:version='1.4\"x'");
        let ods2 = export_ods(&tricky).unwrap();
        let re2 = crate::odf::import(&ods2, "ods").expect("escaped root attribute re-imports cleanly");
        assert_eq!(crate::sheet::parse(&re2.text)[0].rows, vec![vec!["Item", "Cost"], vec!["Tea", "4.5"]]);
    }

    #[test]
    fn writer_bugfixes_links_pairs_lists_headers_noop_markdown_and_html() {
        // 1. links_out skips comments/CDATA/PIs, handles > in attrs, and rewrites single-quoted xlink:href.
        let xml = r#"<!-- <text:a xlink:href="stay.odt"/> --><?pi <text:a xlink:href='stay.odt'/> ?><![CDATA[<text:a xlink:href="stay.odt"/>]]><text:a title="a>b" xlink:href='go.odt'>x</text:a>"#;
        let out = links_out(xml);
        assert_eq!(
            out,
            r#"<!-- <text:a xlink:href="stay.odt"/> --><?pi <text:a xlink:href='stay.odt'/> ?><![CDATA[<text:a xlink:href="stay.odt"/>]]><text:a title="a>b" xlink:href='../go.odt'>x</text:a>"#
        );

        // 2. scan_pairs ignores comments/CDATA/PIs and handles > in quoted attributes.
        let mut pairs = HashMap::new();
        scan_pairs(
            r#"<!-- <text:bookmark-start text:name="ghost"/> --><![CDATA[<text:bookmark-start text:name="c"/>]]><?pi <text:bookmark-start text:name="p"/> ?><text:bookmark-start foo="a>b" text:name="real"/>"#,
            &mut pairs,
        );
        assert_eq!(pairs.len(), 1);
        assert_eq!(pairs.get("text:bookmark \"real\""), Some(&1));

        // 3. replace_inlines_text preserves opaque inlines on adjacent edits and cleanly drops
        // labeled opaque nodes when edited across or cleared, while always keeping zero-width markers.
        let mut inlines = vec![
            Inline::Text { text: "in 2021".into(), marks: Marks::default() },
            Inline::OpaqueInline {
                src: None,
                raw: "<text:note><text:note-citation>1</text:note-citation></text:note>".into(),
                name: "text:note".into(),
                label: "1".into(),
                marks: Marks::default(),
            },
            Inline::Text { text: " world".into(), marks: Marks::default() },
            Inline::OpaqueInline {
                src: None,
                raw: "<text:bookmark text:name=\"bm1\"/>".into(),
                name: "text:bookmark".into(),
                label: String::new(),
                marks: Marks::default(),
            },
        ];
        // Deleting the text '1' from "2021" (leaving the footnote '1') keeps the footnote intact.
        replace_inlines_text(&mut inlines, "in 2021 world");
        assert_eq!(inlines_text(&inlines), "in 2021 world");
        assert!(inlines.iter().any(|i| matches!(i, Inline::OpaqueInline { name, .. } if name == "text:note")), "footnote must survive adjacent edit");
        // Deleting across the footnote removes it cleanly without duplicating its label.
        replace_inlines_text(&mut inlines, "in 202 world");
        assert_eq!(inlines_text(&inlines), "in 202 world");
        assert!(!inlines.iter().any(|i| matches!(i, Inline::OpaqueInline { name, .. } if name == "text:note")), "deleted footnote must not be duplicated");
        // Clearing text preserves zero-width opaque markers (bookmarks, images, annotations).
        replace_inlines_text(&mut inlines, "");
        assert_eq!(inlines_text(&inlines), "");
        assert!(inlines.iter().any(|i| matches!(i, Inline::OpaqueInline { name, .. } if name == "text:bookmark")), "clearing text preserves zero-width opaque inlines");

        // 4. toggle_top_list converts between bullet and numbered instead of unwrapping.
        let mut doc = parse_fodt(BLANK_FODT).unwrap();
        let p0 = doc.first_editable_path().unwrap();
        assert!(doc.set_block_text(&p0, "Item"));
        let lp = doc.toggle_top_list(top_index(&p0), "bullet").unwrap();
        assert!(matches!(doc.blocks[top_index(&lp)], Block::List { .. }));
        let lp2 = doc.toggle_top_list(top_index(&lp), "number").unwrap();
        assert!(matches!(doc.blocks[top_index(&lp2)], Block::List { .. }), "switching list kind must convert, not unwrap");
        let saved_num = serialize_fodt(&doc).unwrap();
        assert!(saved_num.contains("Numbering_20_123"), "{saved_num}");
        let unwrapped = doc.toggle_top_list(top_index(&lp2), "number").unwrap();
        assert!(matches!(doc.blocks[top_index(&unwrapped)], Block::Paragraph { .. }), "same kind unwraps");

        // 5. table_add_row inside multi-row header preserves header flag; no-op set_block_text/delete_block preserves src.
        let tbl_src = BLANK_FODT.replace(
            "<text:p text:style-name=\"Text_20_body\"/>",
            r#"<table:table table:name="T1"><table:table-column/><table:table-header-rows><table:table-row><table:table-cell office:value-type="string"><text:p>H1</text:p></table:table-cell></table:table-row><table:table-row><table:table-cell office:value-type="string"><text:p>H2</text:p></table:table-cell></table:table-row></table:table-header-rows><table:table-row><table:table-cell office:value-type="string"><text:p>B1</text:p></table:table-cell></table:table-row></table:table>"#,
        );
        let mut tdoc = parse_fodt(&tbl_src).unwrap();
        let ti = tdoc.blocks.iter().position(|b| matches!(b, Block::Table { .. })).unwrap();
        let cell_p = BlockPath::TableCell { path: Box::new(BlockPath::Top(ti)), row: 0, col: 0, block: 0 };
        assert!(!tdoc.set_block_text(&cell_p, "H1"));
        assert!(tdoc.delete_block(&cell_p).is_none());
        assert!(matches!(tdoc.blocks[ti], Block::Table { src: Some(_), .. }), "no-op edits must not clear table src");
        tdoc.table_add_row(ti, 0).unwrap();
        if let Block::Table { rows, .. } = &tdoc.blocks[ti] {
            assert!(rows[0].header && rows[1].header && rows[2].header && !rows[3].header);
        } else {
            panic!("expected table");
        }

        // 6. set_link preserves existing xattrs, and nested spans merge outer metadata.
        let nested_src = BLANK_FODT
            .replace(
                "</office:automatic-styles>",
                r##"  <style:style style:name="T1" style:family="text" style:class="custom"><style:text-properties fo:color="#112233"/></style:style>
  <style:style style:name="T2" style:family="text"><style:text-properties fo:font-weight="bold"/></style:style>
 </office:automatic-styles>"##,
            )
            .replace(
                "<text:p text:style-name=\"Text_20_body\"/>",
                r#"<text:p><text:a xlink:type="simple" xlink:href="https://old.example" office:target-frame-name="_blank"><text:span text:style-name="T1" xml:id="s1"><text:span text:style-name="T2">link</text:span></text:span></text:a></text:p>"#,
            );
        let mut ndoc = parse_fodt(&nested_src).unwrap();
        let np = ndoc.first_editable_path().unwrap();
        if let Some(Block::Paragraph { inlines, .. }) = ndoc.block_at(&np) {
            if let Some(Inline::Text { marks, .. }) = inlines.first() {
                let ss = marks.span_style.as_ref().expect("merged span_style");
                assert!(ss.xattrs.iter().any(|(k, v)| k == "xml:id" && v == "s1"), "{:?}", ss.xattrs);
                assert!(ss.extra.iter().any(|(k, v)| k == "style:class" && v == "custom"), "{:?}", ss.extra);
            } else {
                panic!("expected text inline");
            }
        }
        assert!(ndoc.set_link(&np, 0, 4, Some("https://new.example/a(b)".into())));
        let saved_link = serialize_fodt(&ndoc).unwrap();
        assert!(saved_link.contains("office:target-frame-name=\"_blank\""), "{saved_link}");
        assert!(saved_link.contains("xlink:href=\"https://new.example/a(b)\""), "{saved_link}");

        // 7. to_markdown trims spaces outside **, escapes ]/), renders HardBreak and lists in table cells.
        let md_src = BLANK_FODT
            .replace(
                "</office:automatic-styles>",
                r#"  <style:style style:name="TB" style:family="text"><style:text-properties fo:font-weight="bold"/></style:style>
 </office:automatic-styles>"#,
            )
            .replace(
                "<text:p text:style-name=\"Text_20_body\"/>",
                r#"<text:h text:style-name="Quotations" text:outline-level="2">a<text:s text:c="2"/>b<text:tab/>c</text:h><text:p>A<text:span text:style-name="TB"> bold </text:span><text:a xlink:href="https://ex.org/a(1)">x]y</text:a></text:p><table:table table:name="T"><table:table-column/><table:table-row><table:table-cell office:value-type="string"><text:p>L1<text:line-break/>L2</text:p><text:list><text:list-item><text:p>a|b</text:p></text:list-item></text:list></table:table-cell></table:table-row></table:table>"#,
            );
        let md = to_markdown(&md_src);
        assert!(md.contains("A **bold** "), "{md}");
        assert!(md.contains("[x\\]y](https://ex.org/a%281%29)"), "{md}");
        assert!(md.contains("| L1<br>L2<br>- a\\|b |"), "{md}");
        // 8. render_html honors quote on Heading and preserves repeated spaces/tabs.
        let html = render_html(&md_src, "T", false).unwrap();
        assert!(html.contains("lw-quote"), "{html}");
        assert!(html.contains("&nbsp;"), "{html}");
    }

    #[test]
    fn phase3c_writer_links_opaques_markdown_lists_tables_split_and_paste() {
        // 1. set_link rejects unsafe URLs, never wraps whole paragraph on empty selection,
        // and edits existing link at cursor; link_at pre-fills existing href.
        let mut doc = parse_fodt(BLANK_FODT).unwrap();
        let p0 = doc.first_editable_path().unwrap();
        assert!(doc.set_block_text(&p0, "Hello world"));
        assert!(!doc.set_link(&p0, 0, 5, Some("javascript:alert(1)".into())));
        assert!(!doc.set_link(&p0, 0, 5, Some("file:///etc/passwd".into())));
        assert!(!doc.set_link(&p0, 0, 5, Some("data:text/html,hi".into())));
        // Empty selection inserts URL at cursor instead of wrapping the entire paragraph.
        assert!(doc.set_link(&p0, 6, 6, Some("https://example.org".into())));
        if let Some(Block::Paragraph { inlines, .. }) = doc.block_at(&p0) {
            assert_eq!(inlines_text(inlines), "Hello https://example.orgworld");
            assert!(inlines[0] == Inline::Text { text: "Hello ".into(), marks: Marks::default() });
        }
        assert_eq!(doc.link_at(&p0, 8, 8).as_deref(), Some("https://example.org"));
        // Updating link at empty cursor inside the link replaces its href without wrapping surrounding text.
        assert!(doc.set_link(&p0, 8, 8, Some("https://urbit.org".into())));
        assert_eq!(doc.link_at(&p0, 8, 8).as_deref(), Some("https://urbit.org"));
        assert_eq!(doc.link_at(&p0, 0, 0), None);

        // 2. replace_inlines_text with multi-char labeled OpaqueInline never duplicates or shifts.
        let mut inlines = vec![
            Inline::Text { text: "See ".into(), marks: Marks::default() },
            Inline::OpaqueInline {
                src: None,
                raw: "<text:sequence>Fig 1</text:sequence>".into(),
                name: "text:sequence".into(),
                label: "Fig 1".into(),
                marks: Marks::default(),
            },
            Inline::Text { text: " now".into(), marks: Marks::default() },
        ];
        replace_inlines_text(&mut inlines, "See Fig 2 now");
        assert_eq!(inlines_text(&inlines), "See Fig 2 now");
        assert!(!inlines.iter().any(|i| matches!(i, Inline::OpaqueInline { .. })));

        // 3. to_markdown escapes Markdown/HTML special characters and percent-encodes URL spaces & parens.
        let md_esc_src = BLANK_FODT.replace(
            "<text:p text:style-name=\"Text_20_body\"/>",
            r#"<text:p>*star* _under_ `code` &lt;script&gt; <text:a xlink:href="https://ex.org/a b(1)">[lbl]</text:a></text:p>"#,
        );
        let md = to_markdown(&md_esc_src);
        assert!(md.contains("\\*star\\* \\_under\\_ \\`code\\` &lt;script&gt;"), "{md}");
        assert!(md.contains("[\\[lbl\\]](https://ex.org/a%20b%281%29)"), "{md}");

        // 4. toggle_top_list synthesizes a real numbered list style when document has no list styles.
        let bare = r#"<?xml version="1.0" encoding="UTF-8"?>
<office:document xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0" office:version="1.4" office:mimetype="application/vnd.oasis.opendocument.text">
 <office:automatic-styles/>
 <office:body><office:text><text:p>One</text:p></office:text></office:body>
</office:document>"#;
        let mut bare_doc = parse_fodt(bare).unwrap();
        assert!(bare_doc.styles.first_list_style("number").is_none());
        let lp = bare_doc.toggle_top_list(0, "number").expect("must synthesize numbered list style");
        assert!(matches!(lp, BlockPath::ListItem { .. }));
        let saved_bare = serialize_fodt(&bare_doc).unwrap();
        assert!(saved_bare.contains("style:num-format=\"1\""), "{saved_bare}");
        let reparsed = parse_fodt(&saved_bare).unwrap();
        assert!(reparsed.styles.first_list_style("number").is_some());

        // 5. Visible "Kept from LibreOffice" placeholders for embedded images and annotations.
        let media_src = BLANK_FODT.replace(
            "<text:p text:style-name=\"Text_20_body\"/>",
            r#"<text:p>Before<draw:frame draw:name="Pic1"><draw:image xlink:href="Pictures/a.png"/></draw:frame><office:annotation><text:p>Review me</text:p></office:annotation> after</text:p>"#,
        );
        let media_doc = parse_fodt(&media_src).unwrap();
        let mp = media_doc.first_editable_path().unwrap();
        if let Some(Block::Paragraph { inlines, .. }) = media_doc.block_at(&mp) {
            assert_eq!(inlines_text(inlines), "Before after", "placeholders must not pollute editable text");
        }
        let media_html = render_html(&media_src, "Media", false).unwrap();
        assert!(media_html.contains("Kept from LibreOffice (image)"), "{media_html}");
        assert!(media_html.contains("Kept from LibreOffice (comment): Review me"), "{media_html}");

        // 6. List indent / outdent.
        let mut ldoc = parse_fodt(BLANK_FODT).unwrap();
        let p0 = ldoc.first_editable_path().unwrap();
        ldoc.set_block_text(&p0, "First");
        let li0 = ldoc.toggle_top_list(top_index(&p0), "bullet").unwrap();
        let li1 = ldoc.add_list_item(top_index(&li0), 0).unwrap();
        ldoc.set_block_text(&li1, "Second");
        let indented = ldoc.indent_list_item(&li1).expect("second item indents under first");
        assert!(matches!(indented, BlockPath::ListItem { ref path, .. } if matches!(path.as_ref(), BlockPath::ListItem { .. })));
        let outdented = ldoc.outdent_list_item(&indented).expect("nested item outdents back to parent list");
        assert!(matches!(outdented, BlockPath::ListItem { ref path, item: 1, .. } if matches!(path.as_ref(), BlockPath::Top(_))));
        let lifted = ldoc.outdent_list_item(&outdented).expect("top-level item outdents out of list");
        assert!(matches!(lifted, BlockPath::Top(_)));

        // 7. Table column add / delete.
        let mut tdoc = parse_fodt(BLANK_FODT).unwrap();
        let tp_cell = tdoc.insert_table_after(0, 2, 2);
        let tbl_path = match &tp_cell {
            BlockPath::TableCell { path, .. } => (**path).clone(),
            _ => panic!("expected table cell"),
        };
        let added_c = tdoc.table_add_col(&tbl_path, 0).expect("add col");
        assert!(matches!(added_c, BlockPath::TableCell { col: 1, .. }));
        if let Some(Block::Table { rows, .. }) = tdoc.block_at(&tbl_path) {
            assert_eq!(rows[0].cells.len(), 3);
            assert_eq!(rows[1].cells.len(), 3);
        }
        assert!(tdoc.table_del_col(&tbl_path, 1).is_some());
        assert!(tdoc.table_del_col(&tbl_path, 0).is_some());
        assert!(tdoc.table_del_col(&tbl_path, 0).is_none(), "cannot delete last column");
        let t_xml = serialize_fodt(&tdoc).unwrap();
        assert!(t_xml.contains("<table:table-column/>"), "{t_xml}");

        // 8. split_block and paste_rich (multi-paragraph plain text and rich HTML).
        let mut sdoc = parse_fodt(BLANK_FODT).unwrap();
        let init_blocks = sdoc.blocks.len();
        let sp0 = sdoc.first_editable_path().unwrap();
        let sp0_idx = top_index(&sp0);
        sdoc.set_block_text(&sp0, "Hello world");
        let sp1 = sdoc.split_block(&sp0, 5).expect("split at offset 5");
        assert_eq!(sdoc.blocks.len(), init_blocks + 1);
        if let (Some(Block::Paragraph { inlines: a, .. }), Some(Block::Paragraph { inlines: b, .. })) = (sdoc.block_at(&sp0), sdoc.block_at(&sp1)) {
            assert_eq!(inlines_text(a), "Hello");
            assert_eq!(inlines_text(b), " world");
        }
        let (pasted_end, caret) = sdoc.paste_rich(&sp0, 5, 5, "<p> <b>one</b></p><p><i>two</i> <a href=\"https://ok.example\">ok</a> <a href=\"javascript:bad\">bad</a></p>").unwrap();
        assert_eq!(sdoc.blocks.len(), init_blocks + 2);
        assert_eq!(pasted_end, BlockPath::Top(sp0_idx + 1));
        assert!(caret > 0);
        let pasted_xml = serialize_fodt(&sdoc).unwrap();
        assert!(pasted_xml.contains("https://ok.example") && !pasted_xml.contains("javascript:bad"), "{pasted_xml}");
        assert!(pasted_xml.contains("fo:font-weight=\"bold\"") && pasted_xml.contains("fo:font-style=\"italic\""), "{pasted_xml}");

        // 9. Stray unclosed '<' in HTML paste must terminate without looping.
        let paras_lt = parse_paste_paragraphs("<strong>a</strong> < b", &Marks::default());
        assert_eq!(paras_lt.len(), 1);
        assert_eq!(inlines_text(&paras_lt[0]), "a < b");

        // 10. Code generics and headers (<B>, <S>, <a>, Option<Span>, Vec<Table>, #include <span>)
        // must not trigger HTML paste mode without a matching closing tag.
        let rust_generics = parse_paste_paragraphs(
            "fn call(req: Request<B>) {\n    serialize::<S>();\n}",
            &Marks::default(),
        );
        assert_eq!(rust_generics.len(), 3);
        assert_eq!(inlines_text(&rust_generics[0]), "fn call(req: Request<B>) {");
        assert_eq!(inlines_text(&rust_generics[1]), "    serialize::<S>();");
        assert_eq!(inlines_text(&rust_generics[2]), "}");
        let lower_generic = parse_paste_paragraphs("fn id<a>(x: a) -> a", &Marks::default());
        assert_eq!(lower_generic.len(), 1);
        assert_eq!(inlines_text(&lower_generic[0]), "fn id<a>(x: a) -> a");
        let span_code = parse_paste_paragraphs(
            "fn span(&self) -> Option<Span> {\n    self.span\n}\n#include <span>\nVec<Table>",
            &Marks::default(),
        );
        assert_eq!(span_code.len(), 5);
        assert_eq!(inlines_text(&span_code[0]), "fn span(&self) -> Option<Span> {");
        assert_eq!(inlines_text(&span_code[3]), "#include <span>");
        assert_eq!(inlines_text(&span_code[4]), "Vec<Table>");
    }
}

//! An HTML page as a browser shows it, drawn inside the app. Blitz lays
//! the page out with its own styles (Stylo, Taffy, Parley) and paints it
//! on the processor, and the app shows the pictures in a scroll view. No
//! system web view and no GTK. Scripts do not run: Blitz has no JavaScript.
//!
//! The page lives on a thread of its own, since laying one out can take a
//! frame or several. The window asks it for the page at a width, tells it
//! what part is in view, and gets back bands of pixels for that part and
//! the parts beside it. A long page is never painted whole.
//!
//! The page has no session with the ship. What it carries in itself as
//! `data:` is read. What it names on the web is fetched, with no cookie,
//! only when the reader has let the page load outside content, since
//! that site then learns the reader's address. Until then it is counted.

use std::collections::BTreeSet;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use anyrender::ImageRenderer;
use anyrender_vello_cpu::VelloCpuImageRenderer;
use blitz_dom::{BaseDocument, DocumentConfig};
use blitz_html::HtmlDocument;
use blitz_traits::net::{Bytes, NetHandler, NetProvider, Request};
use blitz_traits::shell::{ColorScheme, Viewport};

/// How tall a band of the page is, in points.
pub const BAND: f32 = 512.0;
/// The widest and narrowest a page is laid out, in points.
const WIDTHS: (f32, f32) = (240.0, 4000.0);
/// The most a page may fetch, and the most one fetch may bring.
const FETCHES: usize = 96;
const FETCH_BYTES: usize = 12 << 20;

/// Which page, as the window knows it. A new revision is a new page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    pub name: String,
    pub rev: u64,
    /// Which text of that revision: a page of another ship is always revision 0, and a save kept on
    /// this device has new text at the old revision. The window counts up when the text is new.
    pub text: u64,
}

/// How a page is wanted.
#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    pub key: Key,
    /// Width in points.
    pub width: f32,
    /// Pixels to a point.
    pub scale: f32,
    pub dark: bool,
    /// The page may fetch what it names on the web.
    pub outside: bool,
    /// Optional ship `(base_url, cookie)` for authenticated same-origin assets.
    pub ship: Option<(String, String)>,
}

enum Cmd {
    Show(Ask, Option<String>),
    /// The part in view: its top and its height, in points.
    See(f32, f32),
    /// The pointer at a point of the page, and whether it pressed there.
    Point(f32, f32, bool),
    /// Scroll to an in-page `#anchor` target (`id` or `<a name="...">`).
    Anchor(String),
    /// Find text occurrences in the laid-out DOM and report their Y offsets.
    Find(String),
    /// Something the page asked for has come.
    Loaded,
    /// Wake the loop to paint the next band for the current view without overwriting `seen`.
    PaintNext,
    /// The window is done with the thread.
    Quit,
}

/// What the page's thread tells the window.
pub enum Out {
    /// The page is laid out: its height in points. Every band had before is void.
    /// `held` is how many things on the web it named and was not let to fetch.
    Laid { ask: Ask, turn: u64, height: f32, held: usize },
    /// One band's pixels, straight RGBA.
    Band { turn: u64, index: usize, w: u32, h: u32, px: Vec<u8> },
    /// A band far from view is let go.
    Forget { turn: u64, index: usize },
    /// Every band wanted for what is in view has been sent, or, with `false`, there are more to come.
    Rest(bool),
    /// Whether the pointer is over a link.
    Hot(bool),
    /// A link was pressed.
    Link(String),
    /// Scroll the HTML container to this Y offset (in points), e.g. for an `#anchor` link.
    ScrollTo(f32),
    /// Document Y offsets (in points) for each match of the active Find query.
    Found(Vec<f32>),
    /// Laying out or painting the page failed inside the engine. The thread goes on without it, and
    /// the window reads the page another way.
    Failed,
}

/// The window's hold on the page's thread.
pub struct Html {
    tx: Sender<Cmd>,
    out: Arc<Mutex<Vec<Out>>>,
}

impl Html {
    /// Starts the thread. `wake` is called when there is something to take.
    pub fn start(wake: Arc<dyn Fn() + Send + Sync>) -> Html {
        let (tx, rx) = channel();
        let out = Arc::new(Mutex::new(Vec::new()));
        let (o, own) = (out.clone(), tx.clone());
        // style and layout go as deep as the page's markup does: a deep page gets the room
        let _ = std::thread::Builder::new().name("html".to_owned()).stack_size(64 << 20).spawn(move || run(rx, own, o, wake));
        Html { tx, out }
    }

    /// Asks for a page. `html` is given when the page itself is new, not only its width or look.
    pub fn show(&self, ask: Ask, html: Option<String>) {
        let _ = self.tx.send(Cmd::Show(ask, html.map(|h| crate::html::tamed(&h).into_owned())));
    }

    /// A way to say what is in view, for a handler that has no state.
    pub fn seer(&self) -> impl Fn(f32, f32) + 'static {
        let tx = self.tx.clone();
        move |top, height| {
            let _ = tx.send(Cmd::See(top, height));
        }
    }

    /// The pointer at a point of the page.
    pub fn point(&self, x: f32, y: f32, press: bool) {
        let _ = self.tx.send(Cmd::Point(x, y, press));
    }

    /// Asks the page thread to locate an in-page `#anchor` and emit `Out::ScrollTo`.
    pub fn anchor(&self, href: &str) {
        let _ = self.tx.send(Cmd::Anchor(href.to_owned()));
    }

    /// Searches the laid-out DOM for `query` and emits `Out::Found` with match Y offsets.
    pub fn find(&self, query: &str) {
        let _ = self.tx.send(Cmd::Find(query.to_owned()));
    }

    /// What has come since last asked.
    pub fn take(&self) -> Vec<Out> {
        std::mem::take(&mut *self.out.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

impl Drop for Html {
    fn drop(&mut self) {
        // the thread holds a sender of its own, so the channel closing would never end it
        let _ = self.tx.send(Cmd::Quit);
    }
}

/// The bands wanted for a view, nearest first, and the range kept: a
/// screen each side is painted ahead, and four each side are kept.
pub fn wanted(top: f32, view: f32, height: f32) -> (Vec<usize>, std::ops::Range<usize>) {
    let count = bands(height);
    let view = view.max(BAND);
    let span = |pad: f32| {
        let a = ((top - pad).max(0.0) / BAND).floor() as usize;
        let b = (((top + view + pad) / BAND).ceil() as usize).min(count);
        a.min(count)..b
    };
    let mid = (top + view / 2.0) / BAND - 0.5;
    let mut want: Vec<usize> = span(view).collect();
    want.sort_by(|a, b| (*a as f32 - mid).abs().total_cmp(&(*b as f32 - mid).abs()));
    (want, span(view * 4.0))
}

/// How many bands a page of a height has.
pub fn bands(height: f32) -> usize {
    // a page may say it is any height: no more of it is drawn than `TALLEST`, or the bands would be counted through for ever
    (height.clamp(1.0, TALLEST) / BAND).ceil() as usize
}

/// The most of a page's height that is drawn, in points: about 800 screens.
pub const TALLEST: f32 = 800_000.0;

/// The width a page is laid out at for a room of a width.
pub fn width_for(room: f32) -> f32 {
    room.clamp(WIDTHS.0, WIDTHS.1).floor()
}

/// Fetches what a page names: `data:`, same-origin ship assets with cookie, and the web when let.
struct Net {
    tx: Mutex<Sender<Cmd>>,
    outside: bool,
    ship: Option<(String, String)>,
    left: std::sync::atomic::AtomicUsize,
    held: std::sync::atomic::AtomicUsize,
}

fn same_origin(url: &blitz_traits::net::Url, base: &str) -> bool {
    let Ok(b) = blitz_traits::net::Url::parse(base) else { return false };
    url.scheme() == b.scheme()
        && url.host_str().is_some()
        && url.host_str() == b.host_str()
        && url.port_or_known_default() == b.port_or_known_default()
        && url.path().starts_with("/apps/lattice/")
        && url.query().is_none_or(|q| q == "data")
}

impl NetProvider for Net {
    fn fetch(&self, _doc: usize, request: Request, handler: Box<dyn NetHandler>) {
        use std::sync::atomic::Ordering;
        let url = request.url;
        let tx = self.tx.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let done = move |bytes: Vec<u8>, url: String| {
            // a picture that says it is vast, or a drawing that would read a file, is not handed on
            if !crate::html::fetched_ok(&bytes) {
                return;
            }
            handler.bytes(url, Bytes::from(bytes));
            let _ = tx.send(Cmd::Loaded);
        };
        match url.scheme() {
            "data" => {
                if let Some(bytes) = data_url::DataUrl::process(url.as_str()).ok().and_then(|d| d.decode_to_vec().ok()) {
                    done(bytes.0, url.to_string());
                }
            }
            "http" | "https" => {
                let ship_cookie = self.ship.as_ref().filter(|(base, _)| same_origin(&url, base)).map(|(_, c)| c.clone());
                if ship_cookie.is_none() && !self.outside {
                    self.held.fetch_add(1, Ordering::Relaxed);
                    return;
                }
                let mut cur = self.left.load(Ordering::Relaxed);
                loop {
                    let Some(next) = cur.checked_sub(1) else { return };
                    match self.left.compare_exchange_weak(cur, next, Ordering::Relaxed, Ordering::Relaxed) {
                        Ok(_) => break,
                        Err(actual) => cur = actual,
                    }
                }
                let _ = std::thread::Builder::new().name("html-fetch".to_owned()).spawn(move || {
                    if let Some(cookie) = ship_cookie {
                        if let Ok(bytes) = crate::api::fetch_page_image(url.as_str(), Some(&cookie))
                            && bytes.len() <= FETCH_BYTES
                        {
                            done(bytes, url.to_string());
                        }
                        return;
                    }
                    use std::io::Read;
                    let Ok(res) = crate::api::public_agent().get(url.as_str()).timeout(std::time::Duration::from_secs(15)).call() else { return };
                    let mut bytes = Vec::new();
                    if res.into_reader().take(FETCH_BYTES as u64 + 1).read_to_end(&mut bytes).is_ok() && bytes.len() <= FETCH_BYTES {
                        done(bytes, url.to_string());
                    }
                });
            }
            _ => {}
        }
    }
}

struct Page {
    ask: Ask,
    doc: HtmlDocument,
    net: Arc<Net>,
    height: f32,
    /// Scale-to-fit zoom (<= 1.0) when the laid-out content is wider than `ask.width`.
    fit: f32,
    have: BTreeSet<usize>,
    /// The height of the room it was laid out for.
    view: f32,
}

/// The deepest a page's elements may stand one in another, as the parser that draws it reads them, and be
/// drawn. Style, layout and paint go down a level at a time on the thread's own stack (64 MiB), and a table
/// or a list costs several times what a plain element does: 8,000 nested elements end the app in a debug build.
/// No page written by a person nests a tenth of this.
pub const DEEPEST: usize = 1024;

/// What a page nested past `DEEPEST` is drawn as.
const TOO_DEEP: &str = "<html><body><p>This page is nested too deeply to draw.</p></body></html>";

/// How deep the elements of a parsed page stand one in another, counted without recursion.
pub fn tree_depth(doc: &HtmlDocument) -> usize {
    let (mut most, mut left) = (0, vec![(doc.root_node().id, 0usize)]);
    while let Some((id, above)) = left.pop() {
        let Some(node) = doc.get_node(id) else { continue };
        let depth = above + usize::from(node.element_data().is_some());
        most = most.max(depth);
        left.extend(node.children.iter().map(|c| (*c, depth)));
    }
    most
}

/// A page parsed. The depth is that of the tree the parser made, so no spelling of nesting passes (a closing
/// tag that closes nothing, a table inside a cell, a list inside an item). One nested past `DEEPEST` is not
/// laid out: the page that says so is parsed in its place. `config` is asked for once for each parse.
fn document(html: &str, config: impl Fn() -> DocumentConfig) -> HtmlDocument {
    // the parser's cost grows with the square of the depth, so a page measured as too deep by a linear
    // count of its tags is refused before the parser starts, and not after it has spent minutes on it
    if !nests_within(html, 2 * DEEPEST) {
        return HtmlDocument::from_html(TOO_DEEP, config());
    }
    // measured on a parse that has no way to fetch: a page refused for its depth must not have asked for
    // its images and stylesheets on the way. A hierarchical base URL stops Blitz from panicking on root-relative paths.
    let check_cfg = DocumentConfig { base_url: Some("lattice://local/".to_owned()), ..DocumentConfig::default() };
    let deep = tree_depth(&HtmlDocument::from_html(html, check_cfg)) > DEEPEST;
    HtmlDocument::from_html(if deep { TOO_DEEP } else { html }, config())
}

/// Whether the elements of `html`, counted in one pass the way the parser nests them in the common
/// cases, stay within `limit` open at once. It is a guard on the parser's time and no more: an element
/// that closes itself (a paragraph, an item, a cell), a void one, and a text inside a script, a style
/// or a comment are not counted, an end tag closes the nearest open element of its name or nothing, and
/// the tree the parser built is measured again after (`tree_depth`) for what this lets by.
fn nests_within(html: &str, limit: usize) -> bool {
    const SELF_CLOSING: [&str; 38] = [
        "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr", "param", "keygen", "basefont", "bgsound", "frame", "p", "li", "dt", "dd", "option",
        "optgroup", "tr", "td", "th", "thead", "tbody", "tfoot", "colgroup", "caption", "head", "body", "html", "rb", "rt", "rp",
    ];
    const RAW: [&str; 7] = ["script", "style", "textarea", "title", "xmp", "iframe", "noembed"];
    const SCOPE: [&str; 9] = ["table", "td", "th", "caption", "template", "svg", "math", "object", "button"];
    const HTML_INTEGRATION: [&str; 4] = ["foreignobject", "desc", "title", "annotation-xml"];
    let b = html.as_bytes();
    let mut open: Vec<&str> = Vec::new();
    let mut i = 0;
    while let Some(at) = html[i..].find('<') {
        i += at + 1;
        let rest = &html[i..];
        if rest.starts_with("!--") {
            i += rest.find("-->").map_or(rest.len(), |e| e + 3);
            continue;
        }
        let end_tag = rest.starts_with('/');
        let name_from = i + usize::from(end_tag);
        if !b.get(name_from).is_some_and(u8::is_ascii_alphabetic) {
            continue;
        }
        let name_len = b[name_from..].iter().take_while(|c| !c.is_ascii_whitespace() && !matches!(c, b'/' | b'>')).count();
        let name = &html[name_from..name_from + name_len];
        // to the tag's closing bracket, past any quoted value that holds one
        let mut j = name_from + name_len;
        let mut quote = 0u8;
        while let Some(&c) = b.get(j) {
            match (quote, c) {
                (0, b'>') => break,
                (0, b'"' | b'\'') => quote = c,
                (q, c) if q == c => quote = 0,
                _ => {}
            }
            j += 1;
        }
        let selfclosed = j > 0 && b.get(j - 1) == Some(&b'/');
        i = j.min(b.len());
        let lower = name.to_ascii_lowercase();
        let in_foreign = lower == "svg"
            || lower == "math"
            || open
                .iter()
                .rev()
                .find_map(|o| {
                    if o.eq_ignore_ascii_case("svg") || o.eq_ignore_ascii_case("math") {
                        Some(true)
                    } else if HTML_INTEGRATION.iter().any(|h| o.eq_ignore_ascii_case(h)) {
                        Some(false)
                    } else {
                        None
                    }
                })
                .unwrap_or(false);
        if end_tag {
            let found = open
                .iter()
                .enumerate()
                .rev()
                .find_map(|(idx, o)| {
                    if o.eq_ignore_ascii_case(&lower) {
                        Some(Some(idx))
                    } else if SCOPE.iter().any(|s| o.eq_ignore_ascii_case(s)) {
                        Some(None)
                    } else {
                        None
                    }
                })
                .flatten();
            if let Some(at) = found {
                open.truncate(at);
            }
        } else if !in_foreign && RAW.contains(&lower.as_str()) {
            // its text is no markup: on to its end tag
            let mut k = i.min(html.len());
            i = loop {
                let Some(at) = html[k..].find("</") else { break html.len() };
                let tail = &b[k + at + 2..];
                if tail.len() >= lower.len() && tail[..lower.len()].eq_ignore_ascii_case(lower.as_bytes()) {
                    break k + at;
                }
                k += at + 2;
            };
        } else if !(selfclosed && in_foreign) && !SELF_CLOSING.contains(&lower.as_str()) {
            open.push(name);
            if open.len() > limit {
                return false;
            }
        }
    }
    true
}

/// Maximum content width (in CSS px) considered for scale-to-fit zoom so pathological
/// pages cannot collapse the zoom factor toward zero.
const MAX_FIT_WIDTH: f32 = 6000.0;

fn viewport(ask: &Ask, view: f32) -> Viewport {
    viewport_with(ask, view, 1.0)
}

fn viewport_with(ask: &Ask, view: f32, zoom: f32) -> Viewport {
    let px = |v: f32| (v * ask.scale).round().max(1.0) as u32;
    let mut vp = Viewport::new(px(ask.width), px(view.max(BAND)), ask.scale, if ask.dark { ColorScheme::Dark } else { ColorScheme::Light });
    vp.zoom = zoom;
    vp
}

/// Horizontal extent of the laid-out document in CSS pixels, ignoring descendants clipped by an
/// ancestor with `overflow-x` other than `visible`. Includes centered negative-x overflow (such as
/// fixed-width 1920px slides inside a narrower flex column whose script-driven scaling cannot run).
fn content_width(doc: &BaseDocument) -> f32 {
    let Some(root) = doc.try_root_element() else { return 0.0 };
    let root_w = root.final_layout().size.width.max(root.scroll_width());
    let (mut min_x, mut max_x, mut max_w) = (0.0f32, root_w, root_w);
    #[allow(clippy::type_complexity)]
    let mut stack: Vec<(blitz_dom::NodeId, f32, Option<(f32, f32)>)> = vec![(root.id, 0.0, None)];
    let mut visible_ox = None;
    let mut seen = 0usize;
    while let Some((id, parent_x, clip)) = stack.pop() {
        seen += 1;
        if seen > 20_000 {
            break;
        }
        let Some(node) = doc.get_node(id) else { continue };
        let Some(el) = node.element_data() else { continue };
        if matches!(&*el.name.local, "head" | "script" | "style" | "meta" | "link" | "title" | "noscript") {
            continue;
        }
        let layout = node.final_layout();
        let x = parent_x + layout.location.x;
        let w = layout.size.width;
        let h = layout.size.height;
        if w > 0.0 && h > 0.0 {
            let (l, r) = match clip {
                Some((cl, cr)) => (x.max(cl), (x + w).min(cr)),
                None => (x, x + w),
            };
            if r > l {
                min_x = min_x.min(l);
                max_x = max_x.max(r);
                max_w = max_w.max(r - l);
            }
        }
        let next_clip = if id != root.id
            && node.primary_styles().is_some_and(|s| {
                let ox = s.get_box().overflow_x;
                if ox.is_scrollable() {
                    return true;
                }
                if visible_ox.is_some_and(|v| v == ox) {
                    return false;
                }
                let is_clip = doc.resolved_style_value(id, "overflow-x") == "clip";
                if !is_clip {
                    visible_ox = Some(ox);
                }
                is_clip
            })
        {
            let own = (x, x + w.max(0.0));
            Some(match clip {
                Some((cl, cr)) => (own.0.max(cl), own.1.min(cr)),
                None => own,
            })
        } else {
            clip
        };
        for &child in node.children.iter().rev() {
            stack.push((child, x, next_clip));
        }
    }
    (max_x - min_x).max(max_w)
}

fn lay(page: &mut Page) {
    // Measure first at 1:1 zoom so widening the pane relaxes any prior scale-to-fit zoom.
    if (page.fit - 1.0).abs() > f32::EPSILON {
        page.fit = 1.0;
        page.doc.set_viewport(viewport_with(&page.ask, page.view, 1.0));
    }
    page.doc.resolve(0.0);
    let needed = content_width(&page.doc).min(MAX_FIT_WIDTH);
    if needed > page.ask.width + 2.0 {
        let fit = (page.ask.width / needed).clamp(0.15, 1.0);
        page.fit = fit;
        page.doc.set_viewport(viewport_with(&page.ask, page.view, fit));
        page.doc.resolve(0.0);
    }
    let root_h = page.doc.try_root_element().map_or(1.0, |r| r.final_layout().size.height.max(r.scroll_height())).max(1.0);
    page.height = (root_h * page.fit).max(1.0);
    page.have.clear();
}

/// Document Y coordinate (in points) of `id`, summed up its ancestor element layout boxes.
fn node_abs_y(doc: &BaseDocument, mut id: blitz_dom::NodeId) -> f32 {
    let mut y = 0.0f32;
    let mut steps = 0usize;
    while steps < 4096 {
        let Some(node) = doc.get_node(id) else { break };
        if node.element_data().is_some() {
            y += node.final_layout().location.y;
        }
        let Some(parent) = node.parent else { break };
        id = parent;
        steps += 1;
    }
    y.max(0.0)
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn pct_decode(raw: &str) -> String {
    let b = raw.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let (Some(hi), Some(lo)) = (hex_nibble(b[i + 1]), hex_nibble(b[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| raw.to_owned())
}

/// Finds the Y offset of an `#anchor` target (`id` attribute or `<a name="...">`).
fn anchor_y(doc: &BaseDocument, raw: &str) -> Option<f32> {
    let frag = raw.trim().strip_prefix('#').unwrap_or(raw.trim());
    if frag.is_empty() {
        return Some(0.0);
    }
    let decoded = pct_decode(frag);
    let mut stack = vec![doc.root_node().id];
    while let Some(id) = stack.pop() {
        let Some(node) = doc.get_node(id) else { continue };
        if let Some(el) = node.element_data() {
            let is_a = &*el.name.local == "a";
            let hit = el.attrs().iter().any(|a| {
                let k = &*a.name.local;
                (k == "id" || (is_a && k == "name")) && (a.value.trim() == frag || a.value.trim() == decoded)
            });
            if hit {
                return Some(node_abs_y(doc, id));
            }
        }
        for &child in node.children.iter().rev() {
            stack.push(child);
        }
    }
    None
}

/// Finds every text match of `query` in document order and returns each match's exact Y offset.
/// Searches each inline formatting context's laid-out text (`inline_layout_data`), so matches split
/// across inline tags (`hel<b>lo</b>`) are found and each hit gets its own laid-out line Y coordinate.
fn find_y(doc: &BaseDocument, scale: f32, fit: f32, query: &str) -> Vec<f32> {
    let q = query.trim();
    if q.is_empty() {
        return Vec::new();
    }
    let fold = rune_kit::search::Fold::default();
    let inv_scale = 1.0 / (scale.max(1.0) * fit).max(1e-3);
    let mut out = Vec::new();
    let mut stack = vec![doc.root_node().id];
    while let Some(id) = stack.pop() {
        let Some(node) = doc.get_node(id) else { continue };
        if let Some(el) = node.element_data() {
            if matches!(&*el.name.local, "script" | "style" | "head" | "noscript" | "title") {
                continue;
            }
            if node.flags.is_inline_root()
                && let Some(il) = el.inline_layout_data.as_deref()
            {
                let hits = fold.find(&il.text, q);
                if !hits.is_empty() {
                    let base_y = node_abs_y(doc, id) + il.block_offset;
                    let lines: Vec<(std::ops::Range<usize>, f32)> = il
                        .layout
                        .lines()
                        .map(|l| (l.text_range(), l.metrics().block_min_coord * inv_scale))
                        .collect();
                    for r in hits {
                        let line_y = lines
                            .iter()
                            .find(|(lr, _)| r.start >= lr.start && r.start < lr.end)
                            .map_or(0.0, |(_, y)| *y);
                        out.push(((base_y + line_y) * fit).max(0.0));
                        if out.len() >= 2000 {
                            return out;
                        }
                    }
                }
            }
        }
        for &child in node.children.iter().rev() {
            stack.push(child);
        }
    }
    out
}

/// The link at a point of the page, if one is there.
fn link_at(doc: &BaseDocument, x: f32, y: f32) -> Option<String> {
    let mut at = Some(doc.hit(x, y)?.node_id);
    while let Some(id) = at {
        let node = doc.get_node(id)?;
        if let Some(el) = node.element_data()
            && &*el.name.local == "a" {
                let href = el.attrs().iter().find(|a| &*a.name.local == "href")?.value.trim();
                return (!href.is_empty()).then(|| href.to_owned());
            }
        at = node.parent;
    }
    None
}

/// Paints one band. The renderer's pixels have their colour multiplied by
/// their cover, and a page with no ground of its own stands on white in light
/// mode or dark canvas in dark mode.
fn paint(page: &mut Page, r: &mut Option<(u32, u32, VelloCpuImageRenderer)>, index: usize) -> (u32, u32, Vec<u8>) {
    let scale = page.ask.scale;
    let paint_scale = scale * page.fit;
    let w = ((page.ask.width * scale).round() as u32).clamp(1, u16::MAX as u32);
    let full = (BAND * scale).round() as u32;
    let top = index as f32 * BAND;
    let h = (((page.height - top).min(BAND) * scale).ceil() as u32).clamp(1, full);
    if r.as_ref().is_none_or(|(rw, rh, _)| (*rw, *rh) != (w, full)) {
        *r = Some((w, full, VelloCpuImageRenderer::new(w, full)));
    }
    let renderer = &mut r.as_mut().unwrap().2;
    let mut px = vec![0u8; (w * full * 4) as usize];
    page.doc.set_viewport_scroll(blitz_dom::Point { x: 0.0, y: (top / page.fit) as f64 });
    renderer.reset();
    renderer.render(|scene| blitz_paint::paint_scene(scene, &mut page.doc, paint_scale as f64, w, full, 0, 0), &mut px);
    page.doc.set_viewport_scroll(blitz_dom::Point { x: 0.0, y: 0.0 });
    px.truncate((w * h * 4) as usize);
    let bg: [u8; 3] = if page.ask.dark { [0x1a, 0x1a, 0x1a] } else { [255, 255, 255] };
    for p in px.as_chunks_mut::<4>().0 {
        let under = u16::from(255 - p[3]);
        if under != 0 {
            p[0] = p[0].saturating_add(((u16::from(bg[0]) * under + 127) / 255) as u8);
            p[1] = p[1].saturating_add(((u16::from(bg[1]) * under + 127) / 255) as u8);
            p[2] = p[2].saturating_add(((u16::from(bg[2]) * under + 127) / 255) as u8);
            p[3] = 255;
        }
    }
    (w, h, px)
}

/// Runs the page's thread until the window is done with it. The engine is a beta: when it panics on
/// a page, that page is dropped and said to have failed, and the thread starts again for the next.
/// Without this a panic was silent and for good: no later page was ever drawn.
fn run(rx: Receiver<Cmd>, own: Sender<Cmd>, out: Arc<Mutex<Vec<Out>>>, wake: Arc<dyn Fn() + Send + Sync>) {
    loop {
        let turn = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| serve(&rx, &own, &out, &wake)));
        if turn.is_ok() {
            return;
        }
        out.lock().unwrap_or_else(|e| e.into_inner()).push(Out::Failed);
        wake();
    }
}

fn serve(rx: &Receiver<Cmd>, own: &Sender<Cmd>, out: &Arc<Mutex<Vec<Out>>>, wake: &Arc<dyn Fn() + Send + Sync>) {
    let tell = |o: Out| {
        out.lock().unwrap_or_else(|e| e.into_inner()).push(o);
        wake();
    };
    let mut page: Option<Page> = None;
    let mut renderer = None;
    let (mut turn, mut seen, mut hot, mut rest) = (0u64, (0.0f32, 900.0f32), false, true);
    let mut find_q = String::new();
    loop {
        // everything waiting is taken at once, so only the newest of each kind is acted on
        let Ok(first) = rx.recv() else { return };
        let mut cmds = vec![first];
        cmds.extend(rx.try_iter());
        let (mut show, mut loaded, mut point, mut anchor, mut find_new) = (None, false, None, None, None);
        for c in cmds {
            match c {
                Cmd::Show(a, h) => show = Some(match (show.take(), h) {
                    // a width asked for after the page itself keeps the page's text
                    (Some((_, old @ Some(_))), None) => (a, old),
                    (_, h) => (a, h),
                }),
                Cmd::See(top, view) => seen = (top, view),
                Cmd::Loaded => loaded = true,
                Cmd::PaintNext => {}
                Cmd::Quit => return,
                Cmd::Point(x, y, press) => point = Some(match point {
                    Some((_, _, true)) if !press => continue,
                    _ => (x, y, press),
                }),
                Cmd::Anchor(href) => anchor = Some(href),
                Cmd::Find(q) => find_new = Some(q),
            }
        }
        let mut laid = false;
        if let Some((ask, html)) = show {
            match (html, page.as_mut().filter(|p| p.ask.key == ask.key)) {
                (None, Some(p)) => {
                    if p.ask != ask {
                        p.ask = ask;
                        p.view = seen.1;
                        p.fit = 1.0;
                        p.doc.set_viewport(viewport(&p.ask, seen.1));
                        lay(p);
                        laid = true;
                    }
                }
                (Some(html), _) => {
                    // a new page: nothing of it is under the pointer yet
                    (seen.0, hot) = (0.0, false);
                    let net = Arc::new(Net { tx: Mutex::new(own.clone()), outside: ask.outside, ship: ask.ship.clone(), left: FETCHES.into(), held: 0.into() });
                    let doc = document(&html, || DocumentConfig {
                        viewport: Some(viewport(&ask, seen.1)),
                        base_url: Some(ask.ship.as_ref().map(|(u, _)| u.clone()).unwrap_or_else(|| "lattice://local/".to_owned())),
                        net_provider: Some(net.clone()),
                        ..Default::default()
                    });
                    let mut p = Page { ask, doc, net, height: 1.0, fit: 1.0, have: BTreeSet::new(), view: seen.1 };
                    lay(&mut p);
                    page = Some(p);
                    laid = true;
                }
                // a width for a page not had: the window will ask again with its text
                (None, None) => {}
            }
        }
        let Some(p) = page.as_mut() else { continue };
        if loaded && !laid {
            p.doc.handle_messages();
            lay(p);
            laid = true;
        }
        // the room's height changed (the window was sized): what the page measures by it is measured again
        if !laid && (seen.1 - p.view).abs() > 1.0 {
            p.view = seen.1;
            p.fit = 1.0;
            p.doc.set_viewport(viewport(&p.ask, seen.1));
            lay(p);
            laid = true;
        }
        if laid {
            turn += 1;
            tell(Out::Laid { ask: p.ask.clone(), turn, height: p.height, held: p.net.held.load(std::sync::atomic::Ordering::Relaxed) });
        }
        if let Some(q) = find_new {
            find_q = q;
            tell(Out::Found(find_y(&p.doc, p.ask.scale, p.fit, &find_q)));
        } else if laid && !find_q.is_empty() {
            tell(Out::Found(find_y(&p.doc, p.ask.scale, p.fit, &find_q)));
        }
        if let Some(href) = anchor
            && let Some(y) = anchor_y(&p.doc, &href) {
                tell(Out::ScrollTo(y * p.fit));
            }
        if let Some((x, y, press)) = point {
            let link = link_at(&p.doc, x / p.fit, y / p.fit);
            if hot != link.is_some() {
                hot = link.is_some();
                tell(Out::Hot(hot));
            }
            if let (true, Some(href)) = (press, link) {
                tell(Out::Link(href));
            }
        }
        let (want, keep) = wanted(seen.0, seen.1, p.height);
        for gone in p.have.iter().copied().filter(|i| !keep.contains(i)).collect::<Vec<_>>() {
            p.have.remove(&gone);
            tell(Out::Forget { turn, index: gone });
        }
        // one band, then back to see what was asked meanwhile: a newer view or page goes first
        let next = want.into_iter().find(|i| !p.have.contains(i));
        if rest != next.is_none() {
            rest = next.is_none();
            tell(Out::Rest(rest));
        }
        if let Some(index) = next {
            let (w, h, px) = paint(p, &mut renderer, index);
            p.have.insert(index);
            tell(Out::Band { turn, index, w, h, px });
            let _ = own.send(Cmd::PaintNext);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_nested_very_deep_is_laid_out_or_said_to_have_failed_and_the_next_is_drawn() {
        let h = Html::start(Arc::new(|| {}));
        // the page is asked for alone and the next after it is laid out: the worker must not leave out the first (it takes the newest of what is waiting) and parse it
        let deep = format!("{}x{}", "<div>".repeat(20_000), "</div>".repeat(20_000));
        let ask = |name: &str| Ask { key: Key { name: name.into(), rev: 1, text: 0 }, width: 300.0, scale: 1.0, dark: false, outside: false, ship: None };
        let laid = |name: &str| {
            let end = std::time::Instant::now() + std::time::Duration::from_secs(60);
            loop {
                if h.take().into_iter().any(|o| matches!(o, Out::Laid { ask, .. } if ask.key.name == name)) {
                    break;
                }
                assert!(std::time::Instant::now() < end, "{name} is laid out");
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        };
        h.show(ask("deep"), Some(deep));
        laid("deep");
        h.show(ask("next"), Some("<p>after</p>".to_owned()));
        laid("next");
    }

    #[test]
    fn a_page_refused_as_too_deep_has_fetched_nothing() {
        // deep to the parser, shallow to the count that guards its time, and naming a picture and a stylesheet
        let named = "<img src='http://example.invalid/a.png'><link rel=stylesheet href='http://example.invalid/a.css'>";
        let fetched = |page: &str| {
            let (tx, _rx) = channel();
            let net = Arc::new(Net { tx: Mutex::new(tx), outside: false, ship: None, left: FETCHES.into(), held: 0.into() });
            let ask = Ask { key: Key { name: "f".into(), rev: 1, text: 0 }, width: 100.0, scale: 1.0, dark: false, outside: false, ship: None };
            let doc = document(page, || DocumentConfig { viewport: Some(viewport(&ask, 100.0)), net_provider: Some(net.clone()), ..Default::default() });
            (tree_depth(&doc), net.held.load(std::sync::atomic::Ordering::Relaxed))
        };
        let (depth, held) = fetched(&format!("{named}<p>x</p>"));
        assert!(depth > 2 && held > 0, "a page that is let by names what it fetches ({depth}, {held})");
        let deep = format!("{}{named}x", "<div>".repeat(DEEPEST + 50));
        assert!(nests_within(&deep, 2 * DEEPEST), "this page is for the parse to refuse");
        assert_eq!(fetched(&deep), (tree_depth(&HtmlDocument::from_html(TOO_DEEP, DocumentConfig::default())), 0));
    }

    #[test]
    fn a_page_is_measured_in_one_pass_before_the_parser_spends_its_time_on_it() {
        // the parser takes time with the square of the depth: 20,000 nested divs took over a minute in a debug build
        // and 100,000 more than half an hour, so such a page is refused on a count that is linear in its text
        let n = 2 * DEEPEST;
        let deep = |tag: &str, n: usize| format!("{}x", format!("<{tag}>").repeat(n));
        assert!(!nests_within(&deep("div", 20_000), n) && !nests_within(&deep("span", n + 1), n) && !nests_within(&deep("b", 100_000), n));
        assert!(!nests_within(&deep("svg", n + 1), n), "a drawing's elements are counted too");
        assert!(!nests_within(&format!("{}x", "<div class='a>b' >".repeat(n + 1)), n), "a bracket in a quoted value is no end of the tag");
        // a page the limit lets by, whatever its length
        assert!(nests_within(&deep("div", n), n));
        assert!(nests_within(&"<p>a</p>".repeat(100_000), n) && nests_within(&"<li>a".repeat(100_000), n) && nests_within(&"<br>".repeat(100_000), n));
        assert!(nests_within(&"<div><span></span></div>".repeat(100_000), n), "elements that close do not add up");
        assert!(nests_within(&format!("<b>{}</b>", "<i>x</i>".repeat(100_000)), n));
        // text in a script, a style or a comment is no markup, and a stray end tag closes nothing
        assert!(nests_within(&format!("<script>var a={};</script>", "'<div>'+".repeat(5000)), n));
        assert!(nests_within(&format!("<STYLE>{}</Style><p>x", "a<b{".repeat(5000)), n));
        assert!(nests_within(&format!("<!--{}-->", "<div>".repeat(5000)), n));
        assert!(nests_within(&"</x></div>".repeat(5000), n));
        // an end tag closes what it names and what is open inside it
        assert!(nests_within(&"<div><b><i></div>".repeat(5000), n));
        assert!(nests_within("<div>ünï<b>", n) && nests_within("<", n) && nests_within("<div", n) && nests_within("<script>", n));
        // the page that is refused is replaced by the notice, and the parser is not asked for it
        let page = document(&deep("div", 100_000), DocumentConfig::default);
        assert!(tree_depth(&page) <= 8);
    }

    #[test]
    fn a_page_nested_past_the_limit_in_the_trees_own_count_is_not_laid_out() {
        let config = DocumentConfig::default;
        // what the old count of tags let through and overflowed the stack on: tables and lists, closing tags that close
        // nothing, and the plain nesting of elements. Each is measured on the tree, whatever way it is spelt
        let closex = format!("{}x", format!("{}{}", "<div>".repeat(4000), "</x>".repeat(4000)).repeat(2));
        let pages = [
            ("table", format!("{}x", "<table><tr><td>".repeat(2000))),
            ("list", format!("{}x", "<ul><li>".repeat(3000))),
            ("closex", closex),
            ("div", format!("{}x", "<div>".repeat(DEEPEST + 10))),
            ("svg", format!("<svg>{}</svg>", "<g>".repeat(DEEPEST + 10))),
            ("a stray end tag in a drawing", format!("<svg></x></svg><div>{}</div>", "<div>".repeat(DEEPEST))),
        ];
        for (what, page) in &pages {
            let seen = HtmlDocument::from_html(page, config());
            assert!(tree_depth(&seen) > DEEPEST, "{what}: the parser has it {} deep", tree_depth(&seen));
            let drawn = document(page, config);
            assert!(tree_depth(&drawn) <= 8, "{what}: laid out {} deep", tree_depth(&drawn));
        }
        // a page of the depth the limit lets by is drawn as it is
        for page in [format!("{}x", "<div>".repeat(DEEPEST - 10)), format!("{}x", "<ul><li>".repeat(100)), "<p>a</p>".repeat(100_000)] {
            let drawn = document(&page, config);
            assert_eq!(tree_depth(&drawn), tree_depth(&HtmlDocument::from_html(&page, config())));
            assert!(tree_depth(&drawn) > 2);
        }
        // pages that were wrongly refused as deep, harmless to the parser, are drawn: a script and a list of choices after a stray end tag in a drawing
        for page in [
            format!("<svg><path d='M0 0'/></path></svg><script>var e=0;{}</script><p>x</p>", "if(e<t)e++;".repeat(5000)),
            format!("<svg><g></g></g></svg><select>{}</select>", "<option>a".repeat(5000)),
            format!("<form><svg></x></svg>{}", "<input name=a>".repeat(5000)),
            format!("<svg></x></svg><style>{}</style>", "a<b{}".repeat(5000)),
        ] {
            let (drawn, parsed) = (document(&page, config), tree_depth(&HtmlDocument::from_html(&page, config())));
            assert_eq!(tree_depth(&drawn), parsed);
            assert!((3..10).contains(&parsed), "{parsed}");
        }
    }

    #[test]
    fn pages_that_overflowed_the_drawing_threads_stack_are_refused_before_they_are_laid_out() {
        // each was counted as shallow by the count of tags, and ended the app when laid out on this thread
        let h = Html::start(Arc::new(|| {}));
        let pages = [
            format!("{}x", "<table><tr><td>".repeat(2000)),
            format!("{}x", "<ul><li>".repeat(3000)),
            format!("{}x", format!("{}{}", "<div>".repeat(4000), "</x>".repeat(4000)).repeat(2)),
        ];
        for (n, page) in pages.into_iter().enumerate() {
            h.show(Ask { key: Key { name: format!("deep{n}"), rev: 1, text: 0 }, width: 300.0, scale: 1.0, dark: false, outside: false, ship: None }, Some(page));
            let end = std::time::Instant::now() + std::time::Duration::from_secs(60);
            let height = loop {
                if let Some(Out::Laid { height, .. }) = h.take().into_iter().find(|o| matches!(o, Out::Laid { .. })) {
                    break height;
                }
                assert!(std::time::Instant::now() < end, "page {n} was not laid out");
                std::thread::sleep(std::time::Duration::from_millis(5));
            };
            // the line that says it is too deep, and not the page
            assert!(height < 400.0, "page {n} is {height} high");
        }
    }

    #[test]
    fn pages_as_deep_as_the_limit_allows_are_laid_out_and_painted_on_the_thread() {
        // the limit is only as high as the thread's stack lets any shape of element go: each of these is as deep as is
        // let by, and is laid out and painted (the stack is deeper-hungry in a debug build, so passing here holds in a release)
        let h = Html::start(Arc::new(|| {}));
        let room = DEEPEST - 8;
        let pages = [
            format!("{}x", "<div>".repeat(room)),
            format!("{}x", "<table><tr><td>".repeat(room / 4)),
            format!("{}x", "<ul><li>".repeat(room / 2)),
            format!("{}x", "<div style='display:flex'>".repeat(room)),
            format!("{}x", "<p><b><i>".repeat(room / 3)),
        ];
        for (n, page) in pages.into_iter().enumerate() {
            assert!(tree_depth(&HtmlDocument::from_html(&page, DocumentConfig::default())) <= DEEPEST, "shape {n} is let by");
            h.show(Ask { key: Key { name: format!("near{n}"), rev: 1, text: 0 }, width: 300.0, scale: 1.0, dark: false, outside: false, ship: None }, Some(page));
            let end = std::time::Instant::now() + std::time::Duration::from_secs(120);
            let mut got = (false, false);
            while !(got.0 && got.1) {
                for o in h.take() {
                    match o {
                        Out::Laid { .. } => got.0 = true,
                        Out::Band { .. } => got.1 = true,
                        Out::Failed => panic!("shape {n} failed in the engine"),
                        _ => {}
                    }
                }
                assert!(std::time::Instant::now() < end, "shape {n} was not painted");
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }
    }

    /// The pixel in the middle of a 100 by 100 band of a page, laid out and painted as the page's thread does.
    fn middle_of(html: &str) -> [u8; 4] {
        let (tx, _rx) = channel();
        let net = Arc::new(Net { tx: Mutex::new(tx), outside: false, ship: None, left: FETCHES.into(), held: 0.into() });
        let ask = Ask { key: Key { name: "paint".into(), rev: 1, text: 0 }, width: 100.0, scale: 1.0, dark: false, outside: false, ship: None };
        let doc = document(html, || DocumentConfig { viewport: Some(viewport(&ask, 100.0)), net_provider: Some(net.clone()), ..Default::default() });
        let mut p = Page { ask, doc, net, height: 1.0, fit: 1.0, have: BTreeSet::new(), view: 100.0 };
        lay(&mut p);
        // what a page names as `data:` has come, and is laid out again, once for what that names in turn
        for _ in 0..3 {
            p.doc.handle_messages();
            lay(&mut p);
        }
        let (w, h, px) = paint(&mut p, &mut None, 0);
        let at = ((h.min(100) / 2 * w + w / 2) * 4) as usize;
        [px[at], px[at + 1], px[at + 2], px[at + 3]]
    }

    #[test]
    fn a_drawing_in_an_html_page_that_names_a_file_does_not_read_it() {
        use base64::Engine as _;
        const SVG: &str = "http://www.w3.org/2000/svg";
        // a drawing in a file that would paint the page red if it were read
        let red = format!("<svg xmlns='{SVG}' width='100' height='100'><rect width='100' height='100' fill='#ff0000'/></svg>");
        let dir = std::env::temp_dir().join(format!("lattice-page-drawing-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("red.svg");
        std::fs::write(&file, &red).unwrap();
        let b64 = |t: &str| base64::engine::general_purpose::STANDARD.encode(t.as_bytes());
        let gz = |t: &str| {
            use std::io::Write;
            let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
            e.write_all(t.as_bytes()).unwrap();
            e.finish().unwrap()
        };
        // the ways a page puts a drawing in: set in the page, as a picture, as a background, with the address spelt several ways
        let ways = |href: &str| {
            let prefixed = format!("<s:svg xmlns:s='{SVG}' width='100' height='100'><s:image href='{href}' width='100' height='100'/></s:svg>");
            let wrap = |body: &str| format!("<html><body style='margin:0'>{body}</body></html>");
            vec![
                ("set in the page", wrap(&format!("<svg width='100' height='100'><image href='{href}' width='100' height='100'/></svg>"))),
                ("set in the page, xlink", wrap(&format!("<svg width='100' height='100' xmlns:xlink='http://www.w3.org/1999/xlink'><image xlink:href='{href}' width='100' height='100'/></svg>"))),
                ("set in the page, with a prefix", wrap(&format!("<svg xmlns:x=\"{SVG}\" width=\"100\" height=\"100\"><x:image href=\"{href}\" width=\"100\" height=\"100\"></x:image></svg>"))),
                // the guard on what is fetched (`html::fetched_ok`) reads the text as it is plainly written, so a
                // picture is taken in the spellings it misses, and the drawing reader is what holds
                ("a picture, with a prefix", wrap(&format!("<img width='100' height='100' src='data:image/svg+xml;base64,{}'>", b64(&prefixed)))),
                ("a picture, gzip of a prefix", wrap(&format!("<img width='100' height='100' src='data:image/svg+xml;base64,{}'>", base64::engine::general_purpose::STANDARD.encode(gz(&prefixed))))),
                ("a background", wrap(&format!("<div style=\"width:100px;height:100px;background-image:url('data:image/svg+xml;base64,{}')\"></div>", b64(&prefixed)))),
            ]
        };
        let data = format!("data:image/svg+xml;base64,{}", b64(&red));
        let mut read = Vec::new();
        for ((how, named), (_, written)) in ways(file.to_str().unwrap()).into_iter().zip(ways(&data)) {
            // the control: the same page with the drawing written out is drawn, so a read of the file would be seen
            let control = middle_of(&written);
            assert!(control[0] > 200 && control[1] < 50, "{how}: the control paints {control:?}");
            let got = middle_of(&named);
            if got[0] > 200 && got[1] < 100 {
                read.push(format!("{how}: {got:?}"));
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
        assert!(read.is_empty(), "painted from the file: {read:?}");
    }

    #[test]
    fn every_drawing_reader_the_build_links_that_a_page_reaches_reads_no_file() {
        // `[patch.crates-io]` replaces only the version it names. A usvg the build links from the registry is
        // stock, and reads any file a drawing names, so it must be one that no page's drawing reaches: the 0.45 that
        // Rune's picture cache draws icons with, which `html::drawing` keeps every page's drawing from. When
        // blitz-dom or anything else moves to a usvg of another version, the patch drops away and this stops the build
        let lock = include_str!("../Cargo.lock");
        let mut stock = Vec::new();
        for package in lock.split("[[package]]").skip(1) {
            let field = |k: &str| package.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix(" = \"")?.strip_suffix('"'));
            if field("name") == Some("usvg") && field("source").is_some() {
                stock.push(field("version").unwrap_or("?").to_owned());
            }
        }
        assert!(stock.iter().all(|v| v.starts_with("0.45.")), "usvg from the registry, reading any file a drawing names: {stock:?}. Patch it in Cargo.toml (`vendor/usvg`) or draw with options that resolve no file");
        assert!(lock.contains("name = \"usvg\"\nversion = \"0.48.1\"\ndependencies"), "the usvg that Blitz draws with is the vendored copy");
    }

    #[test]
    fn the_bands_in_view_come_first_and_those_far_off_are_let_go() {
        // a page of ten bands, the view over the fourth and fifth
        let (want, keep) = wanted(BAND * 3.0, BAND * 2.0, BAND * 10.0);
        assert_eq!(&want[..2], [3, 4], "what is in view is painted first");
        let mut all = want.clone();
        all.sort_unstable();
        assert_eq!(all, [1, 2, 3, 4, 5, 6], "and a screen each side after it");
        assert_eq!(keep, 0..10);
        let (want, keep) = wanted(BAND * 40.0, BAND, BAND * 100.0);
        assert_eq!(want[0], 40);
        assert_eq!(keep, 36..45);
        assert!(want.iter().all(|i| keep.contains(i)));
    }

    #[test]
    fn a_short_page_is_one_band_and_a_view_past_the_end_wants_none() {
        assert_eq!((bands(0.0), bands(10.0), bands(BAND), bands(BAND + 1.0)), (1, 1, 1, 2));
        assert_eq!(wanted(0.0, 300.0, 10.0), (vec![0], 0..1));
        assert_eq!(wanted(BAND * 50.0, 300.0, BAND * 2.0).0, Vec::<usize>::new());
    }

    #[test]
    fn a_room_gives_a_whole_width_within_bounds() {
        assert_eq!((width_for(812.6), width_for(10.0), width_for(1e6)), (812.0, 240.0, 4000.0));
    }

    #[test]
    fn what_a_page_names_on_the_web_is_counted_and_not_fetched_until_let() {
        let h = Html::start(Arc::new(|| {}));
        // nothing listens there: were it asked, the test would still pass, so the count is what is checked
        let html = "<link rel='stylesheet' href='http://127.0.0.1:9/a.css'><img src='http://127.0.0.1:9/a.png'><img src='data:image/gif;base64,R0lGODlhAQABAAAAACH5BAEKAAEALAAAAAABAAEAAAICTAEAOw=='>";
        h.show(Ask { key: Key { name: "o".into(), rev: 1, text: 0 }, width: 300.0, scale: 1.0, dark: false, outside: false, ship: None }, Some(html.to_owned()));
        let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
        loop {
            if let Some(Out::Laid { held, .. }) = h.take().into_iter().find(|o| matches!(o, Out::Laid { .. })) {
                assert_eq!(held, 2, "the sheet and the picture on the web, not the one the page carries");
                break;
            }
            assert!(std::time::Instant::now() < end);
            std::thread::yield_now();
        }
    }

    fn laid(h: &Html) -> (u64, f32) {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
        loop {
            for o in h.take() {
                if let Out::Laid { turn, height, .. } = o {
                    return (turn, height);
                }
            }
            assert!(std::time::Instant::now() < end, "the page was never laid out");
            std::thread::yield_now();
        }
    }

    #[test]
    fn a_page_is_laid_out_painted_in_bands_and_its_link_found() {
        let h = Html::start(Arc::new(|| {}));
        let html = "<body style='margin:0;background:#102030'><div style='height:700px'><a href='https://example.com/x' style='display:block;width:200px;height:50px;background:#ff0000'>go</a></div></body>";
        let ask = Ask { key: Key { name: "p".into(), rev: 1, text: 0 }, width: 400.0, scale: 1.0, dark: false, outside: false, ship: None };
        h.show(ask.clone(), Some(html.to_owned()));
        let (turn, height) = laid(&h);
        assert_eq!(height, 700.0);
        h.point(20.0, 20.0, true);
        let (mut bands, mut link, mut hot, mut rests) = (Vec::new(), None, Vec::new(), Vec::new());
        let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
        // and it says when it has no more to send for what is in view
        while bands.len() < 2 || link.is_none() || hot.len() < 2 || !rests.contains(&true) {
            for o in h.take() {
                match o {
                    Out::Band { turn: t, index, w, h, px } => {
                        assert_eq!(t, turn);
                        bands.push((index, w, h, px));
                    }
                    Out::Link(l) => {
                        link = Some(l);
                        // off the link again, once the press is heard: a press waiting is not dropped for a move
                        h.point(20.0, 300.0, false);
                    }
                    Out::Hot(on) => hot.push(on),
                    Out::Rest(r) => rests.push(r),
                    _ => {}
                }
            }
            assert!(std::time::Instant::now() < end, "bands {} link {link:?} hot {hot:?} rests {rests:?}", bands.len());
            std::thread::yield_now();
        }
        assert_eq!(link.as_deref(), Some("https://example.com/x"));
        assert_eq!(hot, [true, false]);
        bands.sort_by_key(|b| b.0);
        let (_, w, bh, px) = &bands[0];
        assert_eq!((*w, *bh, px.len()), (400, 512, 400 * 512 * 4));
        assert_eq!(&px[..4], [255, 0, 0, 255], "the link's own ground");
        let below = (100 * 400 + 10) * 4;
        assert_eq!(&px[below..below + 4], [0x10, 0x20, 0x30, 255], "the page's ground");
        assert_eq!((bands[1].0, bands[1].2), (1, 188), "the last band is as tall as what is left");
        // the same page at another width is laid out again without its text
        h.show(Ask { width: 300.0, ..ask }, None);
        assert!(laid(&h).0 > turn);
    }

    #[test]
    fn a_page_with_no_ground_stands_on_white() {
        let h = Html::start(Arc::new(|| {}));
        h.show(Ask { key: Key { name: "w".into(), rev: 1, text: 0 }, width: 300.0, scale: 2.0, dark: false, outside: false, ship: None }, Some("<p>hello</p>".to_owned()));
        laid(&h);
        let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
        loop {
            if let Some(Out::Band { w, px, .. }) = h.take().into_iter().find(|o| matches!(o, Out::Band { .. })) {
                assert_eq!(w, 600, "two pixels to a point");
                assert_eq!(&px[..4], [255, 255, 255, 255]);
                assert!(px.as_chunks::<4>().0.iter().any(|p| p[0] < 80), "and its words are drawn");
                break;
            }
            assert!(std::time::Instant::now() < end);
            std::thread::yield_now();
        }
    }

    #[test]
    fn at_two_pixels_to_a_point_every_band_is_painted_to_its_foot() {
        let h = Html::start(Arc::new(|| {}));
        h.show(Ask { key: Key { name: "t".into(), rev: 1, text: 0 }, width: 300.0, scale: 2.0, dark: false, outside: false, ship: None }, Some("<body style='margin:0'><div style='height:1300px;background:#102030'></div></body>".to_owned()));
        let (mut got, end) = (Vec::new(), std::time::Instant::now() + std::time::Duration::from_secs(20));
        while got.len() < 3 {
            for o in h.take() {
                if let Out::Band { index, w, h, px, .. } = o {
                    let last = px.len() - 4;
                    got.push((index, w, h, [px[0], px[1], px[2]], [px[last], px[last + 1], px[last + 2]]));
                }
            }
            assert!(std::time::Instant::now() < end, "{got:?}");
            std::thread::yield_now();
        }
        got.sort();
        let g = [0x10, 0x20, 0x30];
        assert_eq!(got, [(0, 600, 1024, g, g), (1, 600, 1024, g, g), (2, 600, 552, g, g)]);
    }

    #[test]
    fn nests_within_rejects_html_self_closing_and_scope_boundary_bypasses() {
        let n = 2 * DEEPEST;
        // HTML elements do not self-close on `/>`, so `<div/>` repeated nests deeply.
        assert!(!nests_within(&"<div/>".repeat(5000), n));
        // Foreign content elements inside `<svg>` and `<math>` still self-close.
        assert!(nests_within(&format!("<svg>{}</svg>", "<path d='M0 0'/>".repeat(5000)), n));
        assert!(nests_within(&format!("<math>{}</math>", "<mspace/>".repeat(5000)), n));
        // Inside an HTML integration point like `<foreignObject>`, `<div/>` does not self-close.
        assert!(!nests_within(&format!("<svg><foreignObject>{}</foreignObject></svg>", "<div/>".repeat(5000)), n));
        // End tags cannot cross HTML5 scope boundaries like `table` or `template`.
        assert!(!nests_within(&"<div><table><tr><td></div>".repeat(5000), n));
        assert!(!nests_within(&"<div><template></div>".repeat(5000), n));
        assert!(!nests_within(&"<div><button></div>".repeat(5000), n));
        // Properly closed scope boundaries do not accumulate.
        assert!(nests_within(&"<div><table><tr><td></table></div>".repeat(5000), n));
    }

    #[test]
    fn htmlview_nested_svg_data_uri_enforces_depth_and_gzip_limits() {
        use base64::Engine as _;
        use std::io::Write;
        const SVG: &str = "http://www.w3.org/2000/svg";
        let b64 = |b: &[u8]| base64::engine::general_purpose::STANDARD.encode(b);
        let gz = |b: &[u8]| {
            let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
            e.write_all(b).unwrap();
            e.finish().unwrap()
        };
        let wrap_svg = |data: &[u8]| {
            format!(
                "<svg xmlns='{SVG}' width='100' height='100'><image href='data:image/svg+xml;base64,{}' width='100' height='100'/></svg>",
                b64(data)
            )
            .into_bytes()
        };
        let page_of = |svg: &[u8]| format!("<html><body style='margin:0'><img width='100' height='100' src='data:image/svg+xml;base64,{}'></body></html>", b64(svg));

        // Nested SVGZ gzip bomb (> 32 MiB inflated) is rejected safely by vendored usvg.
        let huge = format!("<svg xmlns='{SVG}' width='100' height='100'><rect width='100' height='100' fill='#ff0000'/>{}</svg>", " ".repeat((32 << 20) + 1));
        let bomb = gz(huge.as_bytes());
        assert!(bomb.len() < 1 << 20);
        let got = middle_of(&page_of(&wrap_svg(&bomb)));
        assert!(got[0] > 200 && got[1] > 200 && got[2] > 200, "gzip bomb must not paint red: {got:?}");

        // Nested SVG with deep XML nesting (> 1024) is rejected safely.
        let deep = format!("<svg xmlns='{SVG}' width='100' height='100'>{}<rect width='100' height='100' fill='#ff0000'/>{}</svg>", "<g>".repeat(1200), "</g>".repeat(1200));
        let got = middle_of(&page_of(&wrap_svg(deep.as_bytes())));
        assert!(got[0] > 200 && got[1] > 200 && got[2] > 200, "deep sub-SVG must not paint red: {got:?}");

        // Sub-SVG nested more than 4 levels deep is rejected safely.
        let mut chain = format!("<svg xmlns='{SVG}' width='100' height='100'><rect width='100' height='100' fill='#ff0000'/></svg>").into_bytes();
        for _ in 0..5 {
            chain = wrap_svg(&chain);
        }
        let got = middle_of(&page_of(&chain));
        assert!(got[0] > 200 && got[1] > 200 && got[2] > 200, "5-deep sub-SVG chain must be stopped: {got:?}");
    }

    #[test]
    fn htmlview_anchor_find_and_same_origin_ship_assets_work() {
        let h = Html::start(Arc::new(|| {}));
        let html = "<body style='margin:0'><div style='height:400px'>Alpha cafe</div><h2 id='sec-2'>Beta café</h2><div style='height:300px'></div><a name='foot'>Gamma</a></body>";
        h.show(
            Ask {
                key: Key { name: "af".into(), rev: 1, text: 0 },
                width: 400.0,
                scale: 1.0,
                dark: false,
                outside: false,
                ship: Some(("http://127.0.0.1:9/apps/lattice/".into(), "urbauth-~zod=abc".into())),
            },
            Some(html.to_owned()),
        );
        laid(&h);
        h.anchor("#sec-2");
        h.find("cafe");
        let (mut y_scroll, mut found) = (None, None);
        let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while y_scroll.is_none() || found.is_none() {
            for o in h.take() {
                match o {
                    Out::ScrollTo(y) => y_scroll = Some(y),
                    Out::Found(ys) => found = Some(ys),
                    _ => {}
                }
            }
            assert!(std::time::Instant::now() < end);
            std::thread::yield_now();
        }
        let y = y_scroll.unwrap();
        assert!((390.0..=460.0).contains(&y), "expected #sec-2 around 400px, got {y}");
        let ys = found.unwrap();
        assert_eq!(ys.len(), 2, "finds both ascii and accented cafe: {ys:?}");
        assert!(ys[1] > ys[0] + 300.0, "{ys:?}");
        // same-origin ship image under /apps/lattice/ is allowed, while other paths (/~/) and foreign origins are held
        let same_and_foreign = "<img src='/apps/lattice/logo.png'><img src='/~/login'><img src='http://example.invalid/ext.png'>";
        h.show(
            Ask {
                key: Key { name: "orig".into(), rev: 1, text: 0 },
                width: 300.0,
                scale: 1.0,
                dark: false,
                outside: false,
                ship: Some(("http://127.0.0.1:9/apps/lattice/".into(), "urbauth-~zod=abc".into())),
            },
            Some(same_and_foreign.to_owned()),
        );
        let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
        loop {
            if let Some(Out::Laid { held, .. }) = h.take().into_iter().find(|o| matches!(o, Out::Laid { .. })) {
                assert_eq!(held, 2, "both /~/login and foreign-origin image are held, only /apps/lattice/ passes");
                break;
            }
            assert!(std::time::Instant::now() < end);
            std::thread::yield_now();
        }
        // pct_decode must not panic on non-ASCII char boundaries after '%'.
        assert_eq!(pct_decode("%a\u{e9}"), "%a\u{e9}");
        assert_eq!(pct_decode("sec%202"), "sec 2");

        // find_y matches across inline tags (hel<b>lo</b>) and gives increasing Y down a long paragraph.
        let filler = "word ".repeat(120);
        let inline_html = format!("<body style='margin:0'><p>hel<b>lo</b> {filler} hel<i>lo</i></p></body>");
        h.find("hello");
        h.show(
            Ask { key: Key { name: "inl".into(), rev: 1, text: 0 }, width: 200.0, scale: 1.0, dark: false, outside: false, ship: None },
            Some(inline_html),
        );
        let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
        let mut saw_laid = false;
        let mut ys = None;
        while !saw_laid || ys.is_none() {
            for o in h.take() {
                match o {
                    Out::Laid { ask, .. } if ask.key.name == "inl" => saw_laid = true,
                    Out::Found(v) if saw_laid => ys = Some(v),
                    _ => {}
                }
            }
            assert!(std::time::Instant::now() < end);
            std::thread::yield_now();
        }
        let ys = ys.unwrap();
        assert_eq!(ys.len(), 2, "matches split across inline tags: {ys:?}");
        assert!(ys[1] > ys[0] + 40.0, "later hit in long paragraph gets larger Y: {ys:?}");
    }

    #[test]
    fn fixed_width_slide_deck_scales_to_fit_narrower_pane() {
        // Matches presentations/reins-pitch: 1920x1080 slides centered inside a flex column
        // whose JS fit() cannot run under Blitz.
        let deck = r#"<!doctype html>
<html><head><style>
html,body{margin:0;background:#080b25;}
*{box-sizing:border-box;margin:0;}
.deck{display:flex;flex-direction:column;align-items:center;gap:24px;padding:24px 0;}
.frame{position:relative;overflow:hidden;}
.slide{position:relative;width:1920px;height:1080px;display:flex;justify-content:space-between;background:#101541;}
.edge-left{width:200px;height:1080px;background:#ff0000;}
.edge-right{width:200px;height:1080px;background:#00ff00;}
</style></head>
<body><div class="deck">
<div class="frame"><section class="slide" id="s1"><div class="edge-left"></div><div class="edge-right"></div></section></div>
<div class="frame"><section class="slide" id="s2"><a href="https://example.com" style="display:block;width:1920px;height:200px">Slide two</a></section></div>
</div></body></html>"#;
        let h = Html::start(Arc::new(|| {}));
        // Pane is 960pt wide (exact 0.5x scale of 1920px slides).
        h.show(
            Ask { key: Key { name: "deck".into(), rev: 1, text: 0 }, width: 960.0, scale: 1.0, dark: false, outside: false, ship: None },
            Some(deck.to_owned()),
        );
        let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
        let mut laid_h = None;
        let mut band0 = None;
        while laid_h.is_none() || band0.is_none() {
            for o in h.take() {
                match o {
                    Out::Laid { height, .. } => laid_h = Some(height),
                    Out::Band { index: 0, w, h: bh, px, .. } => band0 = Some((w, bh, px)),
                    _ => {}
                }
            }
            assert!(std::time::Instant::now() < end, "deck laid out and painted");
            std::thread::yield_now();
        }
        // Unscaled height is 24 + 1080 + 24 + 1080 + 24 = 2232; at 0.5x fit zoom it is ~1116.
        let lh = laid_h.unwrap();
        assert!((lh - 1116.0).abs() < 4.0, "expected scaled height ~1116, got {lh}");

        // Both the red left edge (x=0..100 scaled) and green right edge (x=860..960 scaled)
        // must be visible inside the 960px band — proving neither side of the 1920px slide is cut off.
        let (bw, bh, px) = band0.unwrap();
        assert_eq!(bw, 960);
        let row = 200u32.min(bh - 1) as usize;
        let at = |x: usize| {
            let i = (row * bw as usize + x) * 4;
            (px[i], px[i + 1], px[i + 2])
        };
        let left_rgb = at(40);
        let right_rgb = at(920);
        assert!(left_rgb.0 > 200 && left_rgb.1 < 50, "left edge must be visible red, got {left_rgb:?}");
        assert!(right_rgb.1 > 200 && right_rgb.0 < 50, "right edge must be visible green, got {right_rgb:?}");

        // Anchor #s2 should report scaled Y (~(24 + 1080 + 24) * 0.5 = 564).
        h.anchor("#s2");
        let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let mut anchor_pos = None;
        while anchor_pos.is_none() {
            for o in h.take() {
                if let Out::ScrollTo(y) = o {
                    anchor_pos = Some(y);
                }
            }
            assert!(std::time::Instant::now() < end);
            std::thread::yield_now();
        }
        let ay = anchor_pos.unwrap();
        assert!((ay - 564.0).abs() < 4.0, "expected scaled anchor #s2 around 564, got {ay}");

        // Find-in-page on "Slide two" must also report the scaled Y (~564pt).
        h.find("Slide two");
        let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let mut found_ys = None;
        while found_ys.is_none() {
            for o in h.take() {
                if let Out::Found(ys) = o {
                    found_ys = Some(ys);
                }
            }
            assert!(std::time::Instant::now() < end);
            std::thread::yield_now();
        }
        let ys = found_ys.unwrap();
        assert_eq!(ys.len(), 1, "expected 1 find hit for Slide two, got {ys:?}");
        assert!((ys[0] - 564.0).abs() < 8.0, "expected scaled find Y around 564, got {ys:?}");
    }

    #[test]
    fn nests_within_rejects_svg_title_dos_bypass() {
        let n = 2 * DEEPEST;
        // Inside `<svg>`, `<title>` is an HTML integration point, not HTML raw text.
        assert!(!nests_within(&format!("<svg><title>{}</title></svg>", "<div>".repeat(5000)), n));
        assert!(!nests_within(&format!("<svg><title>{}</title></svg>", "<div/>".repeat(5000)), n));
        // Outside foreign content, HTML `<title>` stays raw text.
        assert!(nests_within(&format!("<head><title>{}</title></head>", "<div>".repeat(5000)), n));
        // Self-closing `<title/>` inside `<svg>` does not leak onto the open stack.
        assert!(nests_within(&format!("<svg>{}</svg>", "<title/>".repeat(5000)), n));
    }

    #[test]
    fn height_100vh_scroll_height_overflow_clip_and_dark_canvas() {
        let make_page = |html: &str, dark: bool| {
            let (tx, _rx) = channel();
            let net = Arc::new(Net { tx: Mutex::new(tx), outside: false, ship: None, left: FETCHES.into(), held: 0.into() });
            let ask = Ask { key: Key { name: "h".into(), rev: 1, text: 0 }, width: 400.0, scale: 1.0, dark, outside: false, ship: None };
            let doc = document(html, || DocumentConfig { viewport: Some(viewport(&ask, 600.0)), net_provider: Some(net.clone()), ..Default::default() });
            let mut p = Page { ask, doc, net, height: 1.0, fit: 1.0, have: BTreeSet::new(), view: 600.0 };
            lay(&mut p);
            p
        };
        // A `height: 100vh` root with overflowing content must not clip `page.height` to the viewport.
        let p = make_page("<html style='height:100vh'><body style='margin:0;height:100%'><div style='height:2000px'></div></body></html>", false);
        assert!(p.height >= 1990.0, "expected scroll height >= 2000, got {}", p.height);
        // `overflow-x: clip` clips wide descendants so content_width does not trigger unnecessary zoom.
        let clipped = make_page("<body style='margin:0'><div style='width:400px;overflow-x:clip'><div style='width:2000px;height:100px'></div></div></body>", false);
        assert!((clipped.fit - 1.0).abs() < 1e-3, "overflow-x: clip should not zoom out: fit={}", clipped.fit);
        // Transparent canvas in dark mode composites over dark ground, not white.
        let mut dark_page = make_page("<p>hello</p>", true);
        let (_, _, px) = paint(&mut dark_page, &mut None, 0);
        assert_eq!(&px[..4], [0x1a, 0x1a, 0x1a, 255]);
    }
}

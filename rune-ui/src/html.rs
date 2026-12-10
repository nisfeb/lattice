//! An HTML page as a document to read: its headings, text, lists,
//! links, tables, pictures and code, written as the Markdown the reader
//! already draws.
//!
//! This is not a browser. The page's own styles and scripts are not
//! run, a form is not a form, and what a script would have drawn is not
//! there. Nothing here loads anything: a picture is named, and the
//! reader's own rule decides whether it is fetched.

/// A piece of a page: text, or an element with its attributes and what it holds.
enum Node {
    Text(String),
    El(String, Vec<(String, String)>, Vec<Node>),
}

/// Elements that hold nothing.
const VOID: [&str; 14] = ["br", "hr", "img", "input", "meta", "link", "wbr", "col", "source", "area", "base", "embed", "param", "track"];
/// Elements whose text is not the page's: it is skipped to their end.
const SKIPPED: [&str; 9] = ["script", "style", "head", "template", "svg", "iframe", "object", "select", "textarea"];
/// Elements that stand as blocks of their own.
const BLOCKS: [&str; 39] = [
    "p", "div", "section", "article", "main", "header", "footer", "nav", "aside", "figure", "figcaption", "address", "details", "summary", "dl", "dt", "dd", "form", "fieldset", "center", "body", "html", "h1", "h2", "h3", "h4", "h5", "h6", "ul",
    "ol", "li", "blockquote", "pre", "table", "hr", "tr", "caption", "thead", "tbody",
];
/// How deep elements nest before the rest is read as flat. A page made to nest without end is not followed down.
const MAX_DEPTH: usize = 128;

/// A named character, or one given by number.
fn entity(name: &str) -> Option<String> {
    let named = match name {
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "apos" => "'",
        "nbsp" => "\u{a0}",
        "mdash" => "\u{2014}",
        "ndash" => "\u{2013}",
        "hellip" => "\u{2026}",
        "copy" => "\u{a9}",
        "reg" => "\u{ae}",
        "trade" => "\u{2122}",
        "lsquo" => "\u{2018}",
        "rsquo" => "\u{2019}",
        "ldquo" => "\u{201c}",
        "rdquo" => "\u{201d}",
        "laquo" => "\u{ab}",
        "raquo" => "\u{bb}",
        "times" => "\u{d7}",
        "middot" => "\u{b7}",
        "bull" => "\u{2022}",
        "deg" => "\u{b0}",
        "rarr" => "\u{2192}",
        "larr" => "\u{2190}",
        "euro" => "\u{20ac}",
        "pound" => "\u{a3}",
        _ => "",
    };
    if !named.is_empty() {
        return Some(named.to_owned());
    }
    let num = name.strip_prefix('#')?;
    let code = match num.strip_prefix(['x', 'X']) {
        Some(hex) => u32::from_str_radix(hex, 16).ok()?,
        None => num.parse().ok()?,
    };
    char::from_u32(code).filter(|c| *c != '\0').map(String::from)
}

/// Text with its character references read.
pub(crate) fn decode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest[1..].find(|c: char| !(c.is_ascii_alphanumeric() || c == '#')).map_or(rest.len(), |e| e + 1);
        match entity(&rest[1..end]) {
            Some(ch) => {
                out.push_str(&ch);
                rest = rest[end..].strip_prefix(';').unwrap_or(&rest[end..]);
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// A tag's name and attributes, from the text between its angle brackets.
fn tag(inner: &str) -> (String, Vec<(String, String)>) {
    let inner = inner.trim_end_matches('/').trim();
    let end = inner.find(|c: char| c.is_whitespace() || c == '/').unwrap_or(inner.len());
    let name = inner[..end].to_ascii_lowercase();
    let mut attrs = Vec::new();
    let mut rest = inner[end..].trim_start();
    while !rest.is_empty() {
        let before = rest.len();
        let k = rest.find(|c: char| c.is_whitespace() || c == '=').unwrap_or(rest.len());
        let key = rest[..k].to_ascii_lowercase();
        rest = rest[k..].trim_start();
        let mut val = String::new();
        if let Some(after) = rest.strip_prefix('=') {
            let after = after.trim_start();
            let (v, tail) = match after.chars().next() {
                Some(q @ ('"' | '\'')) => after[1..].split_once(q).unwrap_or((&after[1..], "")),
                _ => after.split_at(after.find(char::is_whitespace).unwrap_or(after.len())),
            };
            val = decode(v);
            rest = tail.trim_start();
        }
        if key.is_empty() {
            // Only advance past one char if nothing was consumed, so stray characters cannot loop forever
            // while a consumed `=val` does not eat the first byte of the following attribute.
            if rest.len() == before
                && let Some(ch) = rest.chars().next() {
                    rest = rest[ch.len_utf8()..].trim_start();
                }
            continue;
        }
        attrs.push((key, val));
    }
    (name, attrs)
}

/// The end of the tag that starts at `at`, past any `>` inside a quoted value.
fn tag_end(src: &str, at: usize) -> usize {
    let mut quote = None;
    for (i, ch) in src[at..].char_indices() {
        match (quote, ch) {
            (None, '"' | '\'') if i > 0 => quote = Some(ch),
            (Some(q), c) if c == q => quote = None,
            (None, '>') => return at + i,
            _ => {}
        }
    }
    src.len()
}

/// Skips past the matching closing tag of a nestable skipped element (`svg` or `template`),
/// tracking nested opening and closing tags of the same name.
fn skip_nested(src: &str, mut i: usize, name: &str) -> usize {
    let b = src.as_bytes();
    let nb = name.as_bytes();
    let mut depth = 1usize;
    while depth > 0 {
        let Some(at) = src[i..].find('<') else { return src.len() };
        let lt = i + at;
        let rest = &src[lt..];
        if rest.starts_with("<!--") {
            i = rest.find("-->").map_or(src.len(), |e| lt + e + 3);
            continue;
        }
        let closing = rest.starts_with("</");
        let name_at = lt + if closing { 2 } else { 1 };
        let matches_name = b.get(name_at..name_at + nb.len()).is_some_and(|s| s.eq_ignore_ascii_case(nb))
            && b.get(name_at + nb.len()).is_none_or(|c| c.is_ascii_whitespace() || matches!(*c, b'/' | b'>'));
        if matches_name {
            let gt = tag_end(src, lt);
            if closing {
                depth -= 1;
            } else if !src[lt..gt].ends_with('/') {
                depth += 1;
            }
            i = (gt + 1).min(src.len());
            continue;
        }
        let next = rest[1..].chars().next().unwrap_or(' ');
        if next.is_ascii_alphabetic() || next == '/' {
            i = (tag_end(src, lt) + 1).min(src.len());
        } else {
            i = lt + 1;
        }
    }
    i
}

type ParseFrame = (String, Vec<(String, String)>, Vec<Node>);

/// Closes open elements down to and with the nearest `name`, when there is one above `floor`.
fn close(stack: &mut Vec<ParseFrame>, names: &[&str], floors: &[&str]) {
    let Some(at) = stack.iter().rposition(|(n, ..)| names.contains(&n.as_str()) || floors.contains(&n.as_str())) else { return };
    // the root, whose name is empty, is never closed: a bare `</` names it
    if at == 0 || !names.contains(&stack[at].0.as_str()) {
        return;
    }
    while stack.len() > at {
        let (n, a, kids) = stack.pop().expect("the stack is longer than where it is cut");
        stack.last_mut().expect("the root is never closed").2.push(Node::El(n, a, kids));
    }
}

/// The page as a tree. Tags that are never closed, or closed out of order, are closed where a browser would.
fn parse(src: &str) -> Vec<Node> {
    let mut stack: Vec<ParseFrame> = vec![(String::new(), Vec::new(), Vec::new())];
    let mut i = 0;
    while i < src.len() {
        let Some(lt) = src[i..].find('<').map(|k| i + k) else {
            stack.last_mut().expect("root").2.push(Node::Text(decode(&src[i..])));
            break;
        };
        if lt > i {
            stack.last_mut().expect("root").2.push(Node::Text(decode(&src[i..lt])));
        }
        let rest = &src[lt..];
        if rest.starts_with("<!--") {
            i = rest.find("-->").map_or(src.len(), |e| lt + e + 3);
            continue;
        }
        let next = rest[1..].chars().next().unwrap_or(' ');
        if !(next.is_ascii_alphabetic() || next == '/' || next == '!' || next == '?') {
            // a lone angle bracket is text
            stack.last_mut().expect("root").2.push(Node::Text("<".into()));
            i = lt + 1;
            continue;
        }
        let gt = tag_end(src, lt);
        i = (gt + 1).min(src.len());
        if next == '!' || next == '?' {
            continue;
        }
        if next == '/' {
            let name = src[lt + 2..gt].trim().to_ascii_lowercase();
            close(&mut stack, &[name.as_str()], &[]);
            continue;
        }
        let (name, attrs) = tag(&src[lt + 1..gt]);
        if SKIPPED.contains(&name.as_str()) {
            if !src[lt..gt].ends_with('/') {
                if matches!(name.as_str(), "svg" | "template") {
                    i = skip_nested(src, i, &name);
                } else {
                    let lower_end = format!("</{name}");
                    // looked for as it stands, whatever its case: a copy of all the rest in small letters for each such element is the page read through once for each
                    i = find_ci(&src[i..], &lower_end).map_or(src.len(), |e| tag_end(src, i + e) + 1).min(src.len());
                }
            }
            continue;
        }
        // what a browser closes without being told
        match name.as_str() {
            "li" => close(&mut stack, &["li"], &["ul", "ol"]),
            "tr" => close(&mut stack, &["tr"], &["table"]),
            "td" | "th" => close(&mut stack, &["td", "th"], &["tr", "table"]),
            "dt" | "dd" => close(&mut stack, &["dt", "dd"], &["dl"]),
            "thead" | "tbody" | "tfoot" => close(&mut stack, &["thead", "tbody", "tfoot"], &["table"]),
            n if BLOCKS.contains(&n) => close(&mut stack, &["p"], &["li", "td", "th", "blockquote", "div", "table", "ul", "ol"]),
            _ => {}
        }
        if VOID.contains(&name.as_str()) || stack.len() > MAX_DEPTH {
            stack.last_mut().expect("root").2.push(Node::El(name, attrs, Vec::new()));
        } else {
            stack.push((name, attrs, Vec::new()));
        }
    }
    while stack.len() > 1 {
        let (n, a, kids) = stack.pop().expect("more than the root");
        stack.last_mut().expect("root").2.push(Node::El(n, a, kids));
    }
    stack.pop().map(|r| r.2).unwrap_or_default()
}

fn attr<'a>(attrs: &'a [(String, String)], name: &str) -> Option<&'a str> {
    attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
}

/// Text with every mark Markdown would read as its own written as plain.
fn escape(s: &str, out: &mut String) {
    for ch in s.chars() {
        if matches!(ch, '\\' | '*' | '_' | '[' | ']' | '`' | '<' | '>' | '~' | '&' | '|' | '#') {
            out.push('\\');
        }
        out.push(if ch.is_whitespace() && ch != '\u{a0}' { ' ' } else { ch });
    }
}

/// A link's or a picture's target, when it is one that only names a place: nothing that runs, and no file of this machine.
fn target(url: &str) -> Option<String> {
    let scheme: String = url.chars().filter(|c| !c.is_whitespace() && !c.is_control()).collect::<String>().to_ascii_lowercase();
    if url.trim().is_empty() || ["javascript:", "data:", "vbscript:", "file:"].iter().any(|bad| scheme.starts_with(bad)) {
        return None;
    }
    let u = url.trim().replace(' ', "%20").replace('<', "%3C").replace('>', "%3E");
    Some(if u.contains(['(', ')']) { format!("<{u}>") } else { u })
}

/// The plain text under some nodes, as it is, for code.
fn raw(nodes: &[Node], out: &mut String) {
    for n in nodes {
        match n {
            Node::Text(t) => out.push_str(t),
            Node::El(name, _, _) if name == "br" => out.push('\n'),
            Node::El(_, _, kids) => raw(kids, out),
        }
    }
}

/// Text as a span of code: a fence longer than any run of backticks inside, and a space where the text starts or ends with one.
fn code_span(t: &str, out: &mut String) {
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.is_empty() {
        return;
    }
    let longest = t.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat(longest + 1);
    let pad = if t.starts_with('`') || t.ends_with('`') { " " } else { "" };
    out.push_str(&format!("{fence}{pad}{t}{pad}{fence}"));
}

/// TeX between the marks Rune's Markdown sets mathematics by: `\(…\)` in a line, `$$…$$` when displayed. On
/// one line, as both must be. A bare `*` is written `\ast`, the same sign, so Markdown takes none for emphasis.
/// None when the marks could not hold it: nothing to set, a `$` or a backtick inside, or what Markdown would
/// read as a tag.
fn math_span(tex: &str, block: bool) -> Option<String> {
    let t = tex.split_whitespace().collect::<Vec<_>>().join(" ");
    let b = t.as_bytes();
    let tag = b.windows(2).any(|w| w[0] == b'<' && (w[1].is_ascii_alphabetic() || matches!(w[1], b'/' | b'!' | b'?')));
    let slashes_at_end = t.chars().rev().take_while(|&c| c == '\\').count();
    if t.is_empty() || t.contains(['$', '`']) || tag || slashes_at_end % 2 == 1 {
        return None;
    }
    let mut safe = String::with_capacity(t.len());
    let mut slashes = 0;
    for ch in t.chars() {
        if ch == '*' && slashes % 2 == 0 {
            safe.push_str("\\ast ");
        } else {
            safe.push(ch);
        }
        slashes = if ch == '\\' { slashes + 1 } else { 0 };
    }
    Some(if block { format!("$${safe}$$") } else { format!("\\({safe}\\)") })
}

/// The TeX a piece of MathML says it was made from.
fn annotation(nodes: &[Node]) -> Option<&[Node]> {
    nodes.iter().find_map(|n| match n {
        Node::El(name, attrs, kids) if name == "annotation" && attr(attrs, "encoding") == Some("application/x-tex") => Some(kids.as_slice()),
        Node::El(_, _, kids) => annotation(kids),
        Node::Text(_) => None,
    })
}

/// Marks round what some nodes read as, with the spaces at its ends kept outside the marks.
fn wrap(kids: &[Node], mark: &str, out: &mut String) {
    let mut inner = String::new();
    inline(kids, &mut inner);
    let body = inner.trim();
    if body.is_empty() {
        out.push_str(&inner);
        return;
    }
    let lead = &inner[..inner.len() - inner.trim_start().len()];
    let trail = &inner[inner.trim_end().len()..];
    out.push_str(&format!("{lead}{mark}{body}{mark}{trail}"));
}

/// Nodes as one run of Markdown text.
fn inline(nodes: &[Node], out: &mut String) {
    for n in nodes {
        match n {
            Node::Text(t) => escape(t, out),
            Node::El(name, attrs, kids) => match name.as_str() {
                "strong" | "b" => wrap(kids, "**", out),
                "em" | "i" | "cite" | "dfn" | "var" => wrap(kids, "*", out),
                "del" | "s" | "strike" => wrap(kids, "~~", out),
                "code" | "kbd" | "samp" | "tt" => {
                    let mut t = String::new();
                    raw(kids, &mut t);
                    code_span(&t, out);
                }
                // mathematics is handed to Rune's Markdown as the TeX it was written in, when the page carries
                // that beside the MathML as pandoc's does: in a line, or on a line of its own when displayed.
                // MathML with no TeX beside it, and TeX the marks cannot hold, read as they are in the code font
                "math" => {
                    let block = attr(attrs, "display") == Some("block");
                    let mut t = String::new();
                    let set = match annotation(kids) {
                        Some(tex) => {
                            raw(tex, &mut t);
                            math_span(&t, block)
                        }
                        None => {
                            raw(kids, &mut t);
                            None
                        }
                    };
                    if block {
                        out.push_str("\\\n");
                    }
                    match set {
                        Some(m) => out.push_str(&m),
                        None => code_span(&t, out),
                    }
                    if block {
                        out.push_str("\\\n");
                    }
                }
                "a" => {
                    let mut label = String::new();
                    inline(kids, &mut label);
                    match attr(attrs, "href").and_then(target).filter(|_| !label.trim().is_empty()) {
                        Some(href) => out.push_str(&format!("[{}]({href})", label.trim())),
                        None => out.push_str(&label),
                    }
                }
                "img" => {
                    let mut alt = String::new();
                    escape(attr(attrs, "alt").unwrap_or(""), &mut alt);
                    match attr(attrs, "src").and_then(target) {
                        Some(src) => out.push_str(&format!("![{alt}]({src})")),
                        None => out.push_str(&alt),
                    }
                }
                "br" => out.push_str("\\\n"),
                "input" | "button" => {}
                _ => {
                    // a block met inside a line reads as part of it, set off by a space
                    let block = BLOCKS.contains(&name.as_str()) || name == "td" || name == "th";
                    if block {
                        out.push(' ');
                    }
                    inline(kids, out);
                    if block {
                        out.push(' ');
                    }
                }
            },
        }
    }
}

/// A run of text as a paragraph's lines: spaces closed up, and a line that would read as a mark of Markdown's made plain.
fn tidy(run: &str) -> Vec<String> {
    let mut lines = Vec::new();
    for line in run.split("\\\n") {
        let mut line = line.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
        let digits = line.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 && matches!(line.as_bytes().get(digits), Some(b'.' | b')')) {
            line.insert(digits, '\\');
        } else if line.starts_with(['-', '+', '=']) {
            line.insert(0, '\\');
        }
        lines.push(line);
    }
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    while lines.first().is_some_and(String::is_empty) {
        lines.remove(0);
    }
    let n = lines.len();
    lines.into_iter().enumerate().map(|(i, l)| if i + 1 < n { format!("{l}\\") } else { l }).collect()
}

/// The cells among some nodes, each as one line of text.
fn cells(nodes: &[Node]) -> Vec<String> {
    let cell = |c: &Node| match c {
        Node::El(n, _, kids) if n == "td" || n == "th" => {
            let mut t = String::new();
            inline(kids, &mut t);
            Some(t.replace("\\\n", " ").split_whitespace().collect::<Vec<_>>().join(" "))
        }
        _ => None,
    };
    nodes.iter().filter_map(cell).collect()
}

/// A table's rows, each a list of cells' text. Cells with no row of their own make one, as in a browser.
fn rows(nodes: &[Node], out: &mut Vec<Vec<String>>) {
    let loose = cells(nodes);
    if !loose.is_empty() {
        out.push(loose);
    }
    for n in nodes {
        if let Node::El(name, _, kids) = n {
            if name == "tr" {
                out.push(cells(kids));
            } else if matches!(name.as_str(), "thead" | "tbody" | "tfoot") {
                rows(kids, out);
            }
        }
    }
}

/// Nodes as blocks of Markdown: its lines, with an empty line between blocks.
fn blocks(nodes: &[Node], depth: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut run = String::new();
    fn push(out: &mut Vec<String>, block: Vec<String>) {
        if block.is_empty() {
            return;
        }
        if !out.is_empty() {
            out.push(String::new());
        }
        out.extend(block);
    }
    fn flush(out: &mut Vec<String>, run: &mut String) {
        push(out, tidy(run));
        run.clear();
    }
    for n in nodes {
        let Node::El(name, attrs, kids) = n else {
            inline(std::slice::from_ref(n), &mut run);
            continue;
        };
        let name = name.as_str();
        if !BLOCKS.contains(&name) || depth > MAX_DEPTH {
            inline(std::slice::from_ref(n), &mut run);
            continue;
        }
        flush(&mut out, &mut run);
        match name {
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                let mut t = String::new();
                inline(kids, &mut t);
                let t = t.replace("\\\n", " ").split_whitespace().collect::<Vec<_>>().join(" ");
                if !t.is_empty() {
                    push(&mut out, vec![format!("{} {t}", "#".repeat(usize::from(name.as_bytes()[1] - b'0')))]);
                }
            }
            "hr" => push(&mut out, vec!["---".into()]),
            "pre" => {
                let mut t = String::new();
                raw(kids, &mut t);
                let t = t.trim_matches('\n');
                // the language a highlighter was told, when the page says
                let class = kids.iter().find_map(|k| if let Node::El(n, a, _) = k { (n == "code").then(|| attr(a, "class")).flatten() } else { None }).or(attr(attrs, "class")).unwrap_or("");
                let lang = class.split_whitespace().find_map(|c| c.strip_prefix("language-").or(c.strip_prefix("lang-"))).filter(|l| l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '+')).unwrap_or("");
                let longest = t.lines().map(|l| l.trim_start().bytes().take_while(|b| *b == b'`').count()).max().unwrap_or(0);
                let fence = "`".repeat(longest.max(2) + 1);
                let mut block = vec![format!("{fence}{lang}")];
                block.extend(t.lines().map(str::to_owned));
                block.push(fence);
                push(&mut out, block);
            }
            "blockquote" => push(&mut out, blocks(kids, depth + 1).into_iter().map(|l| if l.is_empty() { ">".to_owned() } else { format!("> {l}") }).collect()),
            "ul" | "ol" => {
                let mut list = Vec::new();
                let mut at = attr(attrs, "start").and_then(|s| s.parse::<u32>().ok()).unwrap_or(1);
                for item in kids {
                    let Node::El(n, _, inner) = item else { continue };
                    if n != "li" {
                        continue;
                    }
                    let mark = if name == "ol" { format!("{at}. ") } else { "- ".to_owned() };
                    at += 1;
                    let pad = " ".repeat(mark.len());
                    let lines = blocks(inner, depth + 1);
                    if lines.is_empty() {
                        list.push(mark.trim_end().to_owned());
                    }
                    list.extend(lines.into_iter().enumerate().map(|(i, l)| if i == 0 { format!("{mark}{l}") } else if l.is_empty() { l } else { format!("{pad}{l}") }));
                }
                push(&mut out, list);
            }
            "table" => {
                let mut all = Vec::new();
                rows(kids, &mut all);
                let width = all.iter().map(Vec::len).max().unwrap_or(0);
                if width > 0 {
                    let line = |cells: &[String]| format!("| {} |", (0..width).map(|i| cells.get(i).map_or("", String::as_str)).collect::<Vec<_>>().join(" | "));
                    let mut block = vec![line(&all[0]), format!("| {} |", vec!["---"; width].join(" | "))];
                    block.extend(all[1..].iter().map(|r| line(r)));
                    // what the table is called goes above it
                    for k in kids {
                        if let Node::El(n, _, cap) = k
                            && n == "caption" {
                                let mut t = String::new();
                                wrap(cap, "*", &mut t);
                                push(&mut out, tidy(&t));
                            }
                    }
                    push(&mut out, block);
                }
            }
            // a stray row or caption outside a table reads as text
            "tr" | "caption" | "thead" | "tbody" => {
                inline(kids, &mut run);
                flush(&mut out, &mut run);
            }
            _ => push(&mut out, blocks(kids, depth + 1)),
        }
    }
    flush(&mut out, &mut run);
    out
}

/// Where `needle`, given in small letters, first stands in `hay` in letters of either size.
fn find_ci(hay: &str, needle: &str) -> Option<usize> {
    let (h, n) = (hay.as_bytes(), needle.as_bytes());
    if n.is_empty() || h.len() < n.len() {
        return None;
    }
    let at = (0..=h.len() - n.len()).find(|&i| h[i..i + n.len()].eq_ignore_ascii_case(n));
    #[cfg(test)]
    READ.with(|r| r.set(r.get() + at.map_or(h.len(), |a| a + n.len())));
    at
}

#[cfg(test)]
thread_local! {
    /// How many bytes the searches of a page have passed over, for the tests that hold them to one reading.
    static READ: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The widest and tallest a picture may say it is and still be decoded.
const PICTURE_SIDE: u64 = 8192;
/// The most pixels a raster picture may allocate (16M pixels = 64 MiB RGBA).
const PICTURE_PIXELS: u64 = 16_777_216;

fn raster_dims(b: &[u8]) -> Option<Option<(u64, u64)>> {
    let be = |at: usize, n: usize| b.get(at..at.checked_add(n)?).map(|x| x.iter().fold(0u64, |a, c| a << 8 | u64::from(*c)));
    let le = |at: usize, n: usize| b.get(at..at.checked_add(n)?).map(|x| x.iter().rev().fold(0u64, |a, c| a << 8 | u64::from(*c)));
    let pair = |w: Option<u64>, h: Option<u64>| Some(w.zip(h));
    if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        return pair(be(16, 4), be(20, 4));
    }
    if b.starts_with(b"GIF8") {
        return pair(le(6, 2), le(8, 2));
    }
    if b.starts_with(b"BM") {
        return pair(le(18, 4).map(|w| w.min(u64::from(u32::MAX))), le(22, 4).map(|h| (h as u32 as i32).unsigned_abs().into()));
    }
    if b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WEBP") {
        return match b.get(12..16) {
            Some(b"VP8X") => pair(le(24, 3).map(|w| w + 1), le(27, 3).map(|h| h + 1)),
            Some(b"VP8 ") => pair(le(26, 2).map(|w| w & 0x3fff), le(28, 2).map(|h| h & 0x3fff)),
            Some(b"VP8L") => Some(le(21, 4).map(|v| ((v & 0x3fff) + 1, ((v >> 14) & 0x3fff) + 1))),
            _ => Some(None),
        };
    }
    if b.starts_with(&[0xff, 0xd8]) {
        // the frame header, among the segments before the picture's data
        let mut at = 2usize;
        while let (Some(0xff), Some(kind)) = (b.get(at).copied(), b.get(at + 1).copied()) {
            // a marker may be led by any number of fill bytes
            if kind == 0xff {
                at += 1;
                continue;
            }
            if matches!(kind, 0xc0..=0xcf) && !matches!(kind, 0xc4 | 0xc8 | 0xcc) {
                return pair(be(at + 7, 2), be(at + 5, 2));
            }
            let Some(len) = be(at + 2, 2).and_then(|n| usize::try_from(n).ok()) else { return Some(None) };
            let Some(next) = at.checked_add(2).and_then(|n| n.checked_add(len)) else { return Some(None) };
            at = next;
        }
        return Some(None);
    }
    None
}

fn dims_fit((w, h): (u64, u64)) -> bool {
    w > 0 && h > 0 && w <= PICTURE_SIDE && h <= PICTURE_SIDE && w.checked_mul(h).is_some_and(|p| p <= PICTURE_PIXELS)
}

/// Whether bytes are a supported raster picture whose stated dimensions fit within `PICTURE_SIDE` and `PICTURE_PIXELS`.
pub fn raster_ok(b: &[u8]) -> bool {
    matches!(raster_dims(b), Some(Some(dims)) if dims_fit(dims))
}

/// Whether bytes fetched for a page may be handed on to be decoded. A
/// picture says how large it is in its first bytes, and a few thousand
/// bytes can say gigabytes: one past `PICTURE_SIDE` or `PICTURE_PIXELS` is not
/// decoded. A drawing (SVG) that draws other files in is refused too.
/// That is a second guard, and it reads the text only as it is plainly
/// written: a drawing that is zipped, or spelt with a prefix, passes
/// it. What holds is that nothing that reads drawings resolves an
/// address to a file: `vendor/usvg` for an HTML page's, and `drawing`
/// for the pictures a Markdown page shows.
/// What is not a picture this knows (a style sheet, a font) passes.
pub fn fetched_ok(b: &[u8]) -> bool {
    if let Some(dims) = raster_dims(b) {
        return dims.is_some_and(dims_fit);
    }
    // a drawing: its text is looked through for what would read a file
    let head = &b[..b.len().min(4096)];
    let text = String::from_utf8_lossy(head);
    if find_ci(&text, "<svg").is_some() {
        let all = String::from_utf8_lossy(b);
        return !draws_a_file(&all);
    }
    true
}

/// Whether bytes are a drawing as Rune's picture cache takes them to be: gzip (SVGZ), or markup after an optional
/// byte order mark and white space. No raster format starts with `<`.
pub fn is_drawing(bytes: &[u8]) -> bool {
    if bytes.starts_with(&[0x1f, 0x8b]) {
        return true;
    }
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    bytes.iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'<')
}

/// The longest side, in pixels, a drawing is drawn at.
const DRAWING_SIDE: u32 = 4096;

/// The most text, in bytes, a drawing may be once inflated.
const DRAWING_TEXT: usize = 32 << 20;

/// How many elements a drawing may hold open at once. Native draws on a dedicated
/// thread (`DRAWER_STACK` = 256 MiB); `wasm32` draws on the browser's smaller stack
/// so its nesting cap is lowered to prevent stack overflow on hostile SVGs.
#[cfg(target_arch = "wasm32")]
const DRAWING_DEPTH: usize = 128;
#[cfg(not(target_arch = "wasm32"))]
const DRAWING_DEPTH: usize = 1024;

/// The stack of the thread that draws, in bytes. It is address space that is used only as a drawing needs it.
#[cfg(not(target_arch = "wasm32"))]
const DRAWER_STACK: usize = 256 << 20;

/// The bytes of a drawing as plain text: gzip is inflated, to at most `cap` bytes, and anything else is as it came.
fn inflated(bytes: &[u8], cap: usize) -> Result<std::borrow::Cow<'_, [u8]>, String> {
    use std::io::Read;
    if !bytes.starts_with(&[0x1f, 0x8b]) {
        return Ok(std::borrow::Cow::Borrowed(bytes));
    }
    let mut out = Vec::new();
    flate2::read::GzDecoder::new(bytes).take(cap as u64 + 1).read_to_end(&mut out).map_err(|e| format!("drawing: {e}"))?;
    if out.len() > cap {
        return Err("the drawing is too large once inflated".to_owned());
    }
    Ok(std::borrow::Cow::Owned(out))
}

/// The most elements open at once in XML text, counted in one pass with no recursion: comments, processing
/// instructions, declarations and CDATA are passed over, and a bracket inside a quoted value is no end of a tag.
fn nesting(xml: &[u8]) -> usize {
    let (mut depth, mut deepest, mut i) = (0usize, 0usize, 0usize);
    let find = |from: usize, pat: &[u8]| xml[from.min(xml.len())..].windows(pat.len()).position(|w| w == pat).map_or(xml.len(), |p| from + p + pat.len());
    while let Some(at) = xml[i..].iter().position(|c| *c == b'<') {
        i += at;
        let rest = &xml[i..];
        if rest.starts_with(b"<!--") {
            i = find(i + 4, b"-->");
        } else if rest.starts_with(b"<![CDATA[") {
            i = find(i + 9, b"]]>");
        } else if rest.starts_with(b"<?") {
            i = find(i + 2, b"?>");
        } else if rest.starts_with(b"<!") {
            // a declaration, with an inner subset in brackets when it has one
            let (mut j, mut inner) = (i + 2, false);
            while let Some(&c) = xml.get(j) {
                match c {
                    b'[' => inner = true,
                    b']' => inner = false,
                    b'>' if !inner => break,
                    _ => {}
                }
                j += 1;
            }
            i = j + 1;
        } else {
            let end_tag = rest.get(1) == Some(&b'/');
            let (mut j, mut quote) = (i + 1, 0u8);
            while let Some(&c) = xml.get(j) {
                match (quote, c) {
                    (0, b'>') => break,
                    (0, b'"' | b'\'') => quote = c,
                    (q, c) if q == c => quote = 0,
                    _ => {}
                }
                j += 1;
            }
            // a tag that is not ended opens nothing
            if xml.get(j).is_none() {
                break;
            }
            let selfclosed = j > i + 1 && xml.get(j - 1) == Some(&b'/');
            if end_tag {
                depth = depth.saturating_sub(1);
            } else if !selfclosed {
                depth += 1;
                deepest = deepest.max(depth);
            } else {
                deepest = deepest.max(depth + 1);
            }
            i = j + 1;
        }
        if i >= xml.len() {
            break;
        }
    }
    deepest
}

/// Maximum number of queued SVG drawing jobs waiting behind the active render.
#[cfg(not(target_arch = "wasm32"))]
pub const DRAW_QUEUE_CAP: usize = 64;

/// Active generation for `draw_later`. Bumped when navigating away or switching ships
/// so queued SVGs from earlier pages are skipped before rendering.
static DRAW_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Advances the active drawing generation so queued SVGs from prior pages are skipped.
pub fn draw_cancel() -> u64 {
    DRAW_GEN.fetch_add(1, std::sync::atomic::Ordering::AcqRel) + 1
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone)]
enum DrawGen {
    Global(&'static std::sync::atomic::AtomicU64),
    #[cfg(test)]
    Local(std::sync::Arc<std::sync::atomic::AtomicU64>),
}

#[cfg(not(target_arch = "wasm32"))]
impl DrawGen {
    fn load(&self) -> u64 {
        match self {
            DrawGen::Global(a) => a.load(std::sync::atomic::Ordering::Acquire),
            #[cfg(test)]
            DrawGen::Local(a) => a.load(std::sync::atomic::Ordering::Acquire),
        }
    }

    #[cfg(test)]
    fn cancel(&self) -> u64 {
        match self {
            DrawGen::Global(a) => a.fetch_add(1, std::sync::atomic::Ordering::AcqRel) + 1,
            DrawGen::Local(a) => a.fetch_add(1, std::sync::atomic::Ordering::AcqRel) + 1,
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
type DrawJob = (u64, Box<dyn FnOnce() + Send>);

#[cfg(not(target_arch = "wasm32"))]
struct Drawer {
    tx: std::sync::mpsc::SyncSender<DrawJob>,
    epoch: DrawGen,
}

#[cfg(not(target_arch = "wasm32"))]
impl Drawer {
    fn new_with_gen(cap: usize, stack: usize, epoch: DrawGen) -> Drawer {
        let (tx, rx) = std::sync::mpsc::sync_channel::<DrawJob>(cap);
        let worker_gen = epoch.clone();
        std::thread::Builder::new()
            .name("drawings".into())
            .stack_size(stack)
            .spawn(move || {
                for (job_gen, job) in rx {
                    if worker_gen.load() != job_gen {
                        continue;
                    }
                    job();
                }
            })
            .expect("a thread to draw on");
        Drawer { tx, epoch }
    }

    fn submit(&self, bytes: Vec<u8>, done: impl FnOnce(Result<(u32, u32, Vec<u8>), String>) + Send + 'static) -> bool {
        if !is_drawing(&bytes) {
            return false;
        }
        let job_gen = self.epoch.load();
        let job: Box<dyn FnOnce() + Send> = Box::new(move || {
            // the engine is a beta: a drawing that panics it is a drawing that failed
            let out = std::panic::catch_unwind(|| drawing(&bytes)).ok().flatten().unwrap_or_else(|| Err("the drawing could not be drawn".to_owned()));
            done(out);
        });
        self.tx.try_send((job_gen, job)).is_ok()
    }
}

/// Draws drawings on one thread of its own on native targets (or inline on `wasm32`,
/// where OS threads are unsupported), with a stack made for `DRAWING_DEPTH`, and hands
/// each result to `done`. `done` is not called for bytes that are no drawing
/// (`is_drawing`), or when the bounded queue is full.
pub fn draw_later(bytes: Vec<u8>, done: impl FnOnce(Result<(u32, u32, Vec<u8>), String>) + Send + 'static) -> bool {
    if !is_drawing(&bytes) {
        return false;
    }
    #[cfg(target_arch = "wasm32")]
    {
        let out = drawing(&bytes).unwrap_or_else(|| Err("the drawing could not be drawn".to_owned()));
        done(out);
        true
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::sync::OnceLock;
        static DRAWER: OnceLock<Drawer> = OnceLock::new();
        let drawer = DRAWER.get_or_init(|| Drawer::new_with_gen(DRAW_QUEUE_CAP, DRAWER_STACK, DrawGen::Global(&DRAW_GEN)));
        drawer.submit(bytes, done)
    }
}

/// Maximum nesting depth for sub-SVGs embedded via `data:image/svg+xml`.
const DRAWING_SUB_DEPTH: usize = 4;

fn resolve_drawing_data(mime: &str, data: std::sync::Arc<Vec<u8>>, opts: &resvg::usvg::Options) -> Option<resvg::usvg::ImageKind> {
    use resvg::usvg;
    let load_sub = |bytes: &[u8]| -> Option<usvg::ImageKind> {
        if bytes.len() > DRAWING_TEXT {
            return None;
        }
        let plain = inflated(bytes, DRAWING_TEXT).ok()?;
        if plain.len() > DRAWING_TEXT || nesting(&plain) > DRAWING_DEPTH {
            return None;
        }
        thread_local! {
            static SUB_DEPTH: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
        }
        struct Guard;
        impl Drop for Guard {
            fn drop(&mut self) {
                SUB_DEPTH.with(|d| d.set(d.get().saturating_sub(1)));
            }
        }
        let entered = SUB_DEPTH.with(|d| {
            let cur = d.get();
            if cur >= DRAWING_SUB_DEPTH {
                false
            } else {
                d.set(cur + 1);
                true
            }
        });
        if !entered {
            return None;
        }
        let _guard = Guard;
        usvg::Tree::from_data(&plain, opts).ok().map(usvg::ImageKind::SVG)
    };
    let raster = |data: std::sync::Arc<Vec<u8>>, kind: fn(std::sync::Arc<Vec<u8>>) -> usvg::ImageKind| {
        if data.len() <= DRAWING_TEXT && raster_ok(&data) {
            Some(kind(data))
        } else {
            None
        }
    };
    match mime {
        "image/jpg" | "image/jpeg" => raster(data, usvg::ImageKind::JPEG),
        "image/png" => raster(data, usvg::ImageKind::PNG),
        "image/gif" => raster(data, usvg::ImageKind::GIF),
        "image/webp" => raster(data, usvg::ImageKind::WEBP),
        "image/svg+xml" => load_sub(&data),
        "text/plain" => {
            if data.starts_with(b"\x89PNG\r\n\x1a\n") {
                raster(data, usvg::ImageKind::PNG)
            } else if data.starts_with(&[0xff, 0xd8]) {
                raster(data, usvg::ImageKind::JPEG)
            } else if data.starts_with(b"GIF8") {
                raster(data, usvg::ImageKind::GIF)
            } else if data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP") {
                raster(data, usvg::ImageKind::WEBP)
            } else {
                load_sub(&data)
            }
        }
        _ => None,
    }
}

/// A drawing a page shows, drawn as straight RGBA at twice its own size, as Rune's picture cache draws one but
/// with a reader that resolves no address to a file: a drawing may hold only the pictures written out in it
/// (`data:`). `None` when the bytes are no drawing by `is_drawing`, which are for the cache to decode. Every
/// drawing that comes to the cache is drawn here, since the one it draws with reads any file a drawing names.
#[allow(clippy::type_complexity)]
pub fn drawing(bytes: &[u8]) -> Option<Result<(u32, u32, Vec<u8>), String>> {
    use resvg::{tiny_skia, usvg};
    if !is_drawing(bytes) {
        return None;
    }
    let draw = || {
        if bytes.len() > 32 << 20 {
            return Err("the drawing is too large".to_owned());
        }
        // a gzipped drawing is inflated here, to a bound, and the reader is given the plain text: it inflates without one
        let plain = inflated(bytes, DRAWING_TEXT)?;
        let bytes = &plain[..];
        // the reader and the renderer call themselves once for each level of nesting
        if nesting(bytes) > DRAWING_DEPTH {
            return Err("the drawing is nested too deeply".to_owned());
        }
        let options = usvg::Options {
            image_href_resolver: usvg::ImageHrefResolver {
                resolve_data: Box::new(resolve_drawing_data),
                resolve_string: Box::new(|_, _| None),
            },
            ..Default::default()
        };
        let tree = usvg::Tree::from_data(bytes, &options).map_err(|e| format!("drawing: {e}"))?;
        let size = tree.size();
        let side = size.width().max(size.height());
        let px = if side > 0.0 && side.is_finite() { (side * 2.0).ceil().clamp(1.0, DRAWING_SIDE as f32) as u32 } else { return Err("the drawing is empty".to_owned()) };
        let k = px as f32 / side;
        let (w, h) = (((size.width() * k).round() as u32).clamp(1, px), ((size.height() * k).round() as u32).clamp(1, px));
        let mut pixmap = tiny_skia::Pixmap::new(w, h).ok_or("the drawing is empty")?;
        resvg::render(&tree, tiny_skia::Transform::from_scale(k, k), &mut pixmap.as_mut());
        Ok((
            w,
            h,
            pixmap
                .pixels()
                .iter()
                .flat_map(|p| {
                    let c = p.demultiply();
                    [c.red(), c.green(), c.blue(), c.alpha()]
                })
                .collect(),
        ))
    };
    Some(draw())
}

/// HTML as it is given to what draws it. A drawing set into the page
/// may name a file to draw in: such an element is made one that means
/// nothing. As in `fetched_ok` this is the second guard, and
/// `vendor/usvg`, which reads no file, is the first. How deep a page nests
/// is measured on the tree that draws it (`htmlview::document`).
#[cfg(any(not(target_arch = "wasm32"), test))]
pub fn tamed(html: &str) -> std::borrow::Cow<'_, str> {
    if !draws_a_file(html) {
        return std::borrow::Cow::Borrowed(html);
    }
    let mut out = String::with_capacity(html.len() + 16);
    let mut rest = html;
    while let Some((at, len)) = next_image(rest) {
        // only one that would read a file is unmade: a picture held in the drawing itself is kept
        if reads_a_file(&rest[at..at + len]) {
            out.push_str(&rest[..at + 1]);
            out.push_str("x-");
            rest = &rest[at + 1..];
        } else {
            out.push_str(&rest[..at + len]);
            rest = &rest[at + len..];
        }
    }
    out.push_str(rest);
    std::borrow::Cow::Owned(out)
}

/// The next element that draws a picture in, `image` or `feImage` and no other name that begins so: where its tag starts, and how long the tag is.
fn next_image(s: &str) -> Option<(usize, usize)> {
    // by bytes: the letters after a name may be of more than one byte, and a slice of a set length would cut one in two
    let b = s.as_bytes();
    let mut from = 0;
    loop {
        // the text is passed over once: each `<` is asked whether one of the two names follows it. A search for each name from where the last picture ended would read the rest of the page once for each picture
        let lt = b[from..].iter().position(|c| *c == b'<');
        #[cfg(test)]
        READ.with(|r| r.set(r.get() + lt.map_or(b.len() - from, |l| l + 1)));
        let at = from + lt?;
        let named = |name: &[u8]| b.get(at + 1..at + 1 + name.len()).is_some_and(|n| n.eq_ignore_ascii_case(name));
        let name_end = at + if named(b"feimage") {
            8
        } else if named(b"image") {
            6
        } else {
            from = at + 1;
            continue;
        };
        let whole = b.get(name_end).is_none_or(|c| c.is_ascii_whitespace() || *c == b'/' || *c == b'>');
        if whole {
            // to the `>` that ends the tag: one inside a quoted value does not
            let (mut i, mut quote) = (name_end, None::<u8>);
            while i < b.len() {
                match (quote, b[i]) {
                    (Some(q), c) if c == q => quote = None,
                    (None, b'"' | b'\'') => quote = Some(b[i]),
                    (None, b'>') => break,
                    _ => {}
                }
                i += 1;
            }
            #[cfg(test)]
            READ.with(|r| r.set(r.get() + i - name_end));
            return Some((at, (i + 1).min(b.len()) - at));
        }
        from = name_end;
    }
}

/// Whether a picture element's tag names anything but a picture written out in the tag itself. One with no address draws nothing and is let be.
fn reads_a_file(tag: &str) -> bool {
    let mut rest = tag;
    while let Some(at) = find_ci(rest, "href") {
        let after = rest[at + 4..].trim_start();
        let Some(value) = after.strip_prefix('=') else {
            rest = &rest[at + 4..];
            continue;
        };
        let value = value.trim_start().trim_start_matches(['"', '\'']).trim_start();
        // by bytes: the address may be in letters of more than one byte, and a slice of a prefix's length would cut one in two
        let held = ["data:image/png", "data:image/jpeg", "data:image/jpg", "data:image/gif", "data:image/webp"].iter().any(|p| value.as_bytes().get(..p.len()).is_some_and(|v| v.eq_ignore_ascii_case(p.as_bytes())));
        if !held && !value.starts_with('#') {
            return true;
        }
        rest = &rest[at + 4..];
    }
    false
}

/// Whether a drawing, or a page with drawings in it, has a picture element that would read a file.
fn draws_a_file(s: &str) -> bool {
    let mut rest = s;
    while let Some((at, len)) = next_image(rest) {
        if reads_a_file(&rest[at..at + len]) {
            return true;
        }
        rest = &rest[at + len..];
    }
    false
}

/// An HTML page as Markdown to read. Never fails: what is not understood is read as text or left out.
pub fn to_markdown(html: &str) -> String {
    let mut out = blocks(&parse(html), 0).join("\n");
    out.push('\n');
    out
}

/// A gemtext page as Markdown to read, by the web client's rules
/// (`gmiToHtml`, which mirrors the ship's `render-gmi`): fenced text as
/// it is, `#` to `###` headings, `=>` links, `>` quotes, blank lines
/// dropped and every other line a paragraph. A link goes only to
/// `urb://` or the web. One to anywhere else reads as its words.
pub fn gemtext(src: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut pre: Option<(String, Vec<&str>)> = None;
    let mut list: Vec<String> = Vec::new();
    let flush_list = |list: &mut Vec<String>, out: &mut Vec<String>| {
        if !list.is_empty() {
            out.push(list.join("\n"));
            list.clear();
        }
    };
    let line = |t: &str| {
        let mut e = String::new();
        escape(t, &mut e);
        tidy(&e).join(" ")
    };
    let fence = |lang: &str, lines: &[&str]| {
        let longest = lines.iter().map(|l| l.trim_start().bytes().take_while(|b| *b == b'`').count()).max().unwrap_or(0);
        let f = "`".repeat(longest.max(2) + 1);
        format!("{f}{lang}\n{}{}{f}", lines.join("\n"), if lines.is_empty() { "" } else { "\n" })
    };
    for ln in src.split('\n') {
        let ln = ln.strip_suffix('\r').unwrap_or(ln);
        // Opening fence: ``` with optional alt-text/language tag (not 4+ backticks).
        // Closing fence: ``` (with optional trailing spaces), so 4-backtick lines inside stay content.
        if pre.is_some() {
            if ln.trim_end() == "```" {
                let (lang, lines) = pre.take().expect("checked");
                out.push(fence(&lang, &lines));
            } else if let Some((_, lines)) = &mut pre {
                lines.push(ln);
            }
            continue;
        }
        if let Some(after) = ln.strip_prefix("```").filter(|a| !a.starts_with('`')) {
            flush_list(&mut list, &mut out);
            let raw = after.split_whitespace().next().unwrap_or("");
            let lang = if !raw.is_empty() && raw.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'+')) {
                raw.to_owned()
            } else {
                String::new()
            };
            pre = Some((lang, Vec::new()));
            continue;
        }
        if let Some(item) = ln.strip_prefix("* ") {
            list.push(format!("- {}", line(item)));
            continue;
        }
        flush_list(&mut list, &mut out);
        let level = ln.bytes().take_while(|b| *b == b'#').count();
        if (1..=3).contains(&level) && !ln[level..].trim().is_empty() {
            out.push(format!("{} {}", "#".repeat(level), line(ln[level..].trim_start())));
        } else if let Some(rest) = ln.strip_prefix("=>") {
            let rest = rest.trim_start();
            let (raw, desc) = match rest.find(|c: char| c.is_ascii_whitespace()) {
                Some(at) => {
                    let d = rest[at..].trim_start();
                    (&rest[..at], if d.is_empty() { &rest[..at] } else { d })
                }
                None => (rest, rest),
            };
            let (desc, low) = (line(desc), raw.to_ascii_lowercase());
            let goes = low.starts_with("urb://") || low.starts_with("http://") || low.starts_with("https://");
            match target(raw).filter(|_| goes && !desc.is_empty()) {
                Some(href) => out.push(format!("[{desc}]({href})")),
                None => out.push(desc),
            }
        } else if let Some(said) = ln.strip_prefix('>') {
            let said = said.strip_prefix(' ').unwrap_or(said);
            out.push(format!("> {}", line(said)));
        } else if !ln.trim().is_empty() {
            out.push(line(ln));
        }
    }
    flush_list(&mut list, &mut out);
    if let Some((lang, lines)) = pre {
        out.push(fence(&lang, &lines));
    }
    out.retain(|b| !b.is_empty());
    let mut text = out.join("\n\n");
    text.push('\n');
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gemtext_reads_by_the_web_clients_rules() {
        let page = "# Capsule\n## Two\n### Three\n#### not four\n#NoSpace\n\n\nA line with *stars* and <b>.\n=> https://urbit.org Urbit\n=>   urb://~zod/page   A page\n=> https://bare.example\n=>https://nospace.example Tight\n=> gemini://x.org Elsewhere\n=> javascript:alert(1) Run\n> quoted _text_\n* first item\n* second *item*\n1. numbered\n```hoon\ncode *as is*\n  <kept>\n``` \nafter";
        let want = "# Capsule\n\n## Two\n\n### Three\n\n\\#\\#\\#\\# not four\n\n# NoSpace\n\nA line with \\*stars\\* and \\<b\\>.\n\n[Urbit](https://urbit.org)\n\n[A page](urb://~zod/page)\n\n[https://bare.example](https://bare.example)\n\n[Tight](https://nospace.example)\n\nElsewhere\n\nRun\n\n> quoted \\_text\\_\n\n- first item\n- second \\*item\\*\n\n1\\. numbered\n\n```hoon\ncode *as is*\n  <kept>\n```\n\nafter\n";
        assert_eq!(gemtext(page), want);
        // a fence never closed takes the rest, and one holding a fence gets a longer one
        assert_eq!(gemtext("```\nopen"), "```\nopen\n```\n");
        assert_eq!(gemtext("```\n````\n```"), "`````\n````\n`````\n");
        assert_eq!(gemtext(""), "\n");
        assert_eq!(gemtext("a\r\n\r\nb\r\n"), "a\n\nb\n");
    }

    fn md(html: &str) -> String {
        to_markdown(html).trim_end().to_owned()
    }

    #[test]
    fn a_page_reads_as_its_headings_text_lists_and_links() {
        assert_eq!(md("<!doctype html><html><head><title>T</title><style>p{color:red}</style></head><body><h1>Title</h1><p>One <b>bold</b> and <em>soft</em>.</p><h3>Sub</h3></body></html>"), "# Title\n\nOne **bold** and *soft*.\n\n### Sub");
        assert_eq!(md("<p>a<br>b</p><hr><p>c &amp; d &lt;e&gt; &#233; &#x263A; &nbsp;f &bogus; g</p>"), "a\\\nb\n\n---\n\nc \\& d \\<e\\> é ☺ \u{a0}f \\&bogus; g");
        assert_eq!(md("<ul><li>one<li>two <a href=\"https://x.org/a b\">link</a></li><li><p>three</p><ul><li>deep</li></ul></li></ul>"), "- one\n- two [link](https://x.org/a%20b)\n- three\n\n  - deep");
        assert_eq!(md("<ol start=3><li>c</li><li>d</li></ol>"), "3. c\n4. d");
        assert_eq!(md("<blockquote><p>said</p><p>twice</p></blockquote>"), "> said\n>\n> twice");
        assert_eq!(md("text <code>a*b `c`</code> and <del>gone</del><p>next"), "text `` a*b `c` `` and ~~gone~~\n\nnext");
        assert_eq!(md("<div>one<div>two</div>three</div>"), "one\n\ntwo\n\nthree");
        assert_eq!(md("<b> spaced </b>word <i></i>"), "**spaced** word");
    }

    #[test]
    fn code_tables_and_pictures_are_kept() {
        assert_eq!(md("<pre><code class=\"language-rust\">fn a() {\n    1 &lt; 2\n}\n</code></pre>"), "```rust\nfn a() {\n    1 < 2\n}\n```");
        assert_eq!(md("<pre>a\n```\nb</pre>"), "````\na\n```\nb\n````");
        assert_eq!(md("<table><caption>Costs</caption><thead><tr><th>Item<th>Cost</tr></thead><tbody><tr><td>a|b</td><td><b>3</b></td></tr><tr><td>only</td></tr></tbody></table>"), "*Costs*\n\n| Item | Cost |\n| --- | --- |\n| a\\|b | **3** |\n| only |  |");
        assert_eq!(md("<p><img src=\"fig/a.png\" alt=\"A [fig]\"> <img src=\"https://x.org/t.png\"></p>"), "![A \\[fig\\]](fig/a.png) ![](https://x.org/t.png)");
    }

    #[test]
    fn tex_goes_between_the_marks_markdown_sets_mathematics_by() {
        assert_eq!(math_span(" a\n  + b ", false).as_deref(), Some("\\(a + b\\)"));
        assert_eq!(math_span("\\frac{a}{b}", true).as_deref(), Some("$$\\frac{a}{b}$$"));
        // a bare star is the same sign by its name, and one that is part of a command stays
        assert_eq!(math_span("a*b \\\\* c", false).as_deref(), Some("\\(a\\ast b \\\\\\ast  c\\)"));
        assert_eq!(math_span("x\\*y", false).as_deref(), Some("\\(x\\*y\\)"));
        // what the marks cannot hold is left for the code font
        for tex in ["", "  ", "\\text{$5}", "a `b`", "a<b>c", "x </i>", "a \\"] {
            assert_eq!(math_span(tex, false), None, "{tex}");
        }
        assert!(math_span("a < b", false).is_some() && math_span("a \\\\", true).is_some());
    }

    #[test]
    fn mathematics_is_handed_on_as_the_tex_it_was_written_in() {
        let inline = "<math display=\"inline\"><semantics><mrow><msup><mi>x</mi><mn>2</mn></msup></mrow><annotation encoding=\"application/x-tex\">x^2 + y_1</annotation></semantics></math>";
        assert_eq!(md(&format!("<p>with {inline} inline</p>")), "with \\(x^2 + y_1\\) inline");
        let block = inline.replace("inline", "block");
        assert_eq!(md(&format!("<p>before {block} after</p>")), "before\\\n$$x^2 + y_1$$\\\nafter");
        // MathML with no TeX beside it reads as its symbols
        assert_eq!(md("<math><mi>a</mi><mo>+</mo><mi>b</mi></math>"), "`a+b`");
    }

    #[test]
    fn what_markdown_would_read_as_its_own_is_written_plain() {
        assert_eq!(md("<p>*not soft* _nor_ [[link]] `tick` # no ~~x~~</p>"), "\\*not soft\\* \\_nor\\_ \\[\\[link\\]\\] \\`tick\\` \\# no \\~\\~x\\~\\~");
        assert_eq!(md("<p>1. not a list</p><p>- nor this</p><p>+ nor</p><p>12) nor</p>"), "1\\. not a list\n\n\\- nor this\n\n\\+ nor\n\n12\\) nor");
    }

    #[test]
    fn nothing_that_runs_or_reaches_this_machine_gets_through() {
        assert_eq!(md("a<script>alert('</p>')</script>b<style>x{}</style>c<iframe src=x></iframe>d"), "abcd");
        assert_eq!(md("<a href=\"javascript:alert(1)\">x</a> <a href=\"java\tscript:alert(1)\">y</a> <a href=\" DATA:text/html,x\">z</a> <a href=\"file:///etc/passwd\">f</a>"), "x y z f");
        assert_eq!(md("<img src=\"javascript:x\" alt=\"pic\"><img src=\"file:///a.png\">"), "pic");
        assert_eq!(md("<p onclick=\"x()\">t</p><form><input value=secret><button>Go</button><textarea>typed</textarea></form>"), "t");
        assert_eq!(md("<a href=\"x)](javascript:y\">t</a>"), "[t](<x)](javascript:y>)");
    }

    #[test]
    fn a_picture_that_says_it_is_vast_is_not_decoded() {
        let png = |w: u32, h: u32| [b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".as_slice(), &w.to_be_bytes(), &h.to_be_bytes(), &[1, 0, 0, 0, 0]].concat();
        assert!(fetched_ok(&png(800, 600)));
        assert!(!fetched_ok(&png(22_000, 22_000)));
        assert!(!fetched_ok(b"\x89PNG\r\n\x1a\n"));
        let gif = |w: u16, h: u16| [b"GIF89a".as_slice(), &w.to_le_bytes(), &h.to_le_bytes()].concat();
        assert!(fetched_ok(&gif(100, 100)) && !fetched_ok(&gif(65_535, 65_535)));
        let jpeg = |w: u16, h: u16| [&[0xff, 0xd8, 0xff, 0xe0, 0, 4, 0, 0, 0xff, 0xc0, 0, 11, 8][..], &h.to_be_bytes(), &w.to_be_bytes()].concat();
        assert!(fetched_ok(&jpeg(640, 480)) && !fetched_ok(&jpeg(65_000, 65_000)));
        // a style sheet and a font pass
        assert!(fetched_ok(b"body { color: red }") && fetched_ok(b"wOF2\0\x01\0\0"));
        // a drawing passes unless it draws a file in
        assert!(fetched_ok(b"<svg xmlns='http://www.w3.org/2000/svg'><rect width='1' height='1'/></svg>"));
        assert!(!fetched_ok(b"<svg xmlns='http://www.w3.org/2000/svg'><IMAGE href='/dev/zero'/></svg>"));
        assert!(!fetched_ok(b"<?xml version='1.0'?><svg><filter><feImage href='/etc/passwd'/></filter></svg>"));
    }

    #[test]
    fn a_page_is_tamed_before_it_is_drawn() {
        let plain = "<html><body><p>hi <img src='a.png'></p></body></html>";
        assert!(matches!(tamed(plain), std::borrow::Cow::Borrowed(p) if p == plain));
        assert_eq!(tamed("<svg><image href='/dev/zero'/><FEIMAGE href='x'/></svg>"), "<svg><x-image href='/dev/zero'/><x-FEIMAGE href='x'/></svg>");
        // a picture held in the drawing itself is kept, and so is an element whose name only begins the same
        let kept = "<svg><image href=\"data:image/png;base64,AAAA\"/><image-gallery>x</image-gallery></svg>";
        assert!(matches!(tamed(kept), std::borrow::Cow::Borrowed(_)));
        assert!(fetched_ok(kept.as_bytes()));
        assert_eq!(tamed("<svg><image xlink:href = '/etc/passwd'/></svg>"), "<svg><x-image xlink:href = '/etc/passwd'/></svg>");
        assert!(!fetched_ok(b"<svg><image href='data:image/svg+xml,%3Csvg%3E'/></svg>"), "a drawing inside a drawing may read a file in its turn");
        // letters of more than one byte right after the name do not end the app
        assert!(matches!(tamed("<p>Le tag <image \u{e9}tait l\u{e0}</p>"), std::borrow::Cow::Borrowed(_)));
        assert!(matches!(tamed("<image\u{e9}"), std::borrow::Cow::Borrowed(_)));
        assert!(fetched_ok("<svg><image\u{e9}\u{e9}\u{e9}".as_bytes()));
        assert!(!fetched_ok(b"<svg><image \xff\xfe href='/dev/zero'/></svg>"));
        // a `>` inside a quoted value does not end the tag before its address is read
        assert_eq!(tamed("<svg><image title=\"a>b\" href=\"file:///etc/passwd\"/></svg>"), "<svg><x-image title=\"a>b\" href=\"file:///etc/passwd\"/></svg>");
        assert!(!fetched_ok(b"<svg><feImage result='>' xlink:href='/dev/zero'/></svg>"));
        // many skipped elements are passed over in one reading
        let t = std::time::Instant::now();
        let _ = to_markdown(&"<svg></svg>".repeat(80_000));
        assert!(t.elapsed().as_secs() < 8);
    }

    #[test]
    fn an_address_in_letters_of_many_bytes_does_not_end_the_app() {
        // each prefix a held picture may start with is 14 or 15 bytes long: a letter of two, three or four bytes across that length is not cut in two
        for page in ["<image href=\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}>", "<svg><image xlink:href=\"\u{65e5}\u{672c}\u{8a9e}\u{65e5}\u{672c}\u{8a9e}\"/></svg>", "<feImage href='aaaaaaaaaaaaa\u{1f469}'>", "<image href=data:image/pn\u{e9}>", "<image href=\"data:image/jpe\u{1f469}\">"] {
            assert!(tamed(page).contains("<x-"), "{page}");
            assert!(!fetched_ok(format!("<svg>{page}</svg>").as_bytes()), "{page}");
        }
        // a held picture is still let be, whatever follows its prefix
        assert!(matches!(tamed("<svg><image href=\"data:image/png;base64,\u{e9}\u{e9}\"/></svg>"), std::borrow::Cow::Borrowed(_)));
        assert!(matches!(tamed("<svg><image href='DATA:IMAGE/WEBP\u{1f469}'/></svg>"), std::borrow::Cow::Borrowed(_)));
    }

    /// Every text made from `seed` by putting a letter of two, three or four bytes (or a joining mark) in at each place, by writing one over each byte, and by cutting the seed off there.
    fn with_wide_letters(seed: &str, mut f: impl FnMut(&str)) {
        assert!(seed.is_ascii());
        for at in 0..=seed.len() {
            f(&seed[..at]);
            for wide in ["\u{e9}", "\u{65e5}", "\u{1f469}", "\u{301}", "\u{e9}\u{65e5}\u{1f469}"] {
                f(&format!("{}{wide}{}", &seed[..at], &seed[at..]));
                if at < seed.len() {
                    f(&format!("{}{wide}{}", &seed[..at], &seed[at + 1..]));
                }
            }
        }
    }

    #[test]
    fn letters_of_many_bytes_anywhere_in_a_tag_do_not_end_the_app() {
        let seeds = [
            "<svg><image href=\"data:image/png;base64,AAAA\"/></svg>",
            "<svg><image href=data:image/jpeg;base64,AAAA></svg>",
            "<svg><feImage xlink:href = 'data:image/webp;base64,AA' result='>'/></svg>",
            "<IMAGE HREF=/dev/zero><feimage href='#a'/><image-gallery href=x>",
            "<image href href= href=\"\" href='data:image/gif' />",
            "<svg><circle r=\"1\"/><path d='M0 0'/></svg><math><mi/></math>",
            "<script>if(a<b){}</script><style>p{}</style><div><p>x</p></div>",
            "<SCRIPT src=x></SCRIPT ><style>a</style x><textarea>t</textarea>",
            "<a href=\"x y\" title='a>b' =c d = e>t</a><img src=a.png alt=\"A\">",
            "<!-- note --><!doctype html><?xml version='1.0'?><p/></p></>",
            "a &amp; b &#233; &#x263A; &bogus; &#; &#x; &lt",
            "<pre><code class=\"language-rust lang-x\">a ` b</code></pre>",
            "<ol start=3><li>c<li>d</ol><table><caption>C</caption><tr><th>a<td>b</table>",
            "<math display=\"block\"><semantics><annotation encoding=\"application/x-tex\">x^2</annotation></semantics></math>",
            "<h1>T</h1><blockquote><p>1. said</p></blockquote><hr><b> x </b>",
        ];
        for seed in seeds {
            with_wide_letters(seed, |page| {
                let _ = tamed(page);
                let _ = fetched_ok(page.as_bytes());
                let _ = fetched_ok(format!("<svg>{page}").as_bytes());
                let _ = to_markdown(page);
                let _ = decode(page);
            });
        }
        for seed in ["# One\n## Two\n### Three\n#### four\n#no", "=> https://x.org A page\n=>  urb://~zod/p\n=> gemini://x y\n=>x", "```\ncode\n``` \n> said\n* item"] {
            with_wide_letters(seed, |page| {
                let _ = gemtext(page);
            });
        }
    }

    #[test]
    fn letters_of_many_bytes_anywhere_in_markdown_do_not_end_the_app() {
        let seeds = [
            "# T\n\nsee [[a/b|label]] and [[c]] and [[ | ]] `[[code]]` [[open\n",
            "![alt](a.png) ![b](https://x.org/b.png \"t\") ![c]( ) ![d\n",
            "[t](lattice:a%20b%2Fc#h) [u](/apps/lattice/page/x%zz?q) [v](http://x)\n",
            "**b** *i* ~~s~~ `c` ``d ` e`` ***bi*** \\* [l\\]](u) [a [b](c)\n",
            "- one\n  - two\n1. three\n   1. four\n> quote\n```\ncode\n```\n",
            "> > > > > > > > > > deep\n- - - - - - - - - - - - list\n1. 2. 3. 4. 5. 6. 7. 8. 9. 10. n\n",
            "a<br>b <b>bold</b> <i>soft</i> <kbd>k</kbd> </b>\n\n<div class=\"x\">\n<p>block</p>\n</div>\n\n| a | b |\n| --- | --- |\n| c<br>d | e \\| f |\n",
            "[ref]: http://x\n\n12. item\n12) item\n- [ ] task\n\n---\n",
        ];
        for seed in seeds {
            with_wide_letters(seed, |page| {
                let _ = crate::md::exact(page);
                let _ = crate::md::parse(page);
                let _ = crate::md::html_shown(page);
                let _ = crate::md::html_made(page);
                let _ = crate::md::shallow(page);
                let _ = crate::md::wikilinks(page, &|n| n.len() % 2 == 0);
                let _ = crate::md::images(page);
                let _ = crate::md::links(page);
                let _ = crate::md::page_of(page.trim());
                let _ = crate::md::label_escapes(page);
                // the caret may be handed in anywhere, inside a letter too
                for caret in 0..=page.len() + 1 {
                    let _ = crate::md::link_query(page, caret);
                }
                let _ = crate::scrub::blocks(page);
                let _ = crate::scrub::source_md("rust", page);
            });
        }
        let doc = "<office:body><text:h text:outline-level=\"1\">T</text:h><text:list><text:list-item><text:p>1. a &amp; b</text:p></text:list-item></text:list><text:p text:style-name='x'>p<text:s/>q</text:p><text:p/></office:body>";
        with_wide_letters(doc, |page| {
            let _ = crate::scrub::doc_md(page);
        });
    }

    #[test]
    fn a_page_of_many_pictures_is_read_through_a_set_number_of_times() {
        // the work is counted in bytes passed over, and may be a few readings of the page, never one for each picture
        let read = |f: &dyn Fn()| {
            READ.with(|r| r.set(0));
            f();
            READ.with(|r| r.get())
        };
        for n in [1_000, 20_000] {
            let held = format!("<svg>{}</svg>", "<image href='data:image/png;base64,AA'></image>".repeat(n));
            assert!(read(&|| assert!(matches!(tamed(&held), std::borrow::Cow::Borrowed(_)))) <= 4 * held.len(), "{n} held pictures");
            assert!(read(&|| assert!(fetched_ok(held.as_bytes()))) <= 4 * held.len(), "{n} held pictures, fetched");
            // one that reads a file at the very end: the whole page is written out again
            let last = format!("{held}<svg><image href='/dev/zero'/><feImage href='x'/></svg>");
            assert!(read(&|| assert!(tamed(&last).ends_with("<svg><x-image href='/dev/zero'/><x-feImage href='x'/></svg>"))) <= 6 * last.len(), "{n} and one that reads a file");
            // names that only begin the same, and brackets that open nothing
            let near = format!("<svg>{}</svg>", "<images><imag <feimages> < <fe".repeat(n));
            assert!(read(&|| assert!(matches!(tamed(&near), std::borrow::Cow::Borrowed(_)))) <= 4 * near.len(), "{n} near names");
            let filters = format!("<svg>{}</svg>", "<feImage href='#a'/>".repeat(n));
            assert!(read(&|| assert!(fetched_ok(filters.as_bytes()))) <= 4 * filters.len(), "{n} filters");
        }
    }

    /// Straight RGBA of the middle of a drawing as `drawing` draws it, or what it said.
    fn middle(bytes: &[u8]) -> Result<[u8; 4], String> {
        let (w, h, px) = drawing(bytes).expect("a drawing")?;
        let at = ((h / 2 * w + w / 2) * 4) as usize;
        Ok([px[at], px[at + 1], px[at + 2], px[at + 3]])
    }

    #[test]
    fn a_drawing_a_markdown_page_shows_that_names_a_file_does_not_read_it() {
        use std::io::Write;
        const SVG: &str = "http://www.w3.org/2000/svg";
        // a drawing in a file that would paint the middle red if it were read
        let red = format!("<svg xmlns='{SVG}' width='100' height='100'><rect width='100' height='100' fill='#ff0000'/></svg>");
        let dir = std::env::temp_dir().join(format!("lattice-drawing-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("red.svg");
        std::fs::write(&file, &red).unwrap();
        let gz = |text: &str| {
            let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
            e.write_all(text.as_bytes()).unwrap();
            e.finish().unwrap()
        };
        let enc = |text: &str| text.replace('<', "%3C").replace('>', "%3E").replace('\'', "%27");
        // every spelling by which a drawing may name an address: the same of a file, and of the drawing written out
        let spelt = |href: &str| {
            let plain = format!("<svg xmlns='{SVG}' width='10' height='10'><image href='{href}' width='10' height='10'/></svg>");
            vec![
                ("plain", plain.clone().into_bytes()),
                ("xlink", format!("<svg xmlns='{SVG}' xmlns:xlink='http://www.w3.org/1999/xlink' width='10' height='10'><image xlink:href='{href}' width='10' height='10'/></svg>").into_bytes()),
                ("past the first 4096 bytes", format!("<?xml version='1.0'?><!--{}-->{plain}", "x".repeat(4100)).into_bytes()),
                ("a prefix for the namespace", format!("<s:svg xmlns:s='{SVG}' width='10' height='10'><s:image href='{href}' width='10' height='10'/></s:svg>").into_bytes()),
                ("a byte order mark and white space", format!("\u{feff} \n{plain}").into_bytes()),
                ("gzip", gz(&plain)),
                ("gzip of a prefix", gz(&format!("<s:svg xmlns:s='{SVG}' width='10' height='10'><s:image href='{href}' width='10' height='10'/></s:svg>"))),
                ("an entity for the address", format!("<!DOCTYPE svg [<!ENTITY e \"{href}\">]><svg xmlns='{SVG}' width='10' height='10'><image href='&e;' width='10' height='10'/></svg>").into_bytes()),
                ("a filter", format!("<svg xmlns='{SVG}' width='10' height='10'><filter id='f' x='0' y='0' width='1' height='1'><feImage href='{href}' width='10' height='10'/></filter><rect width='10' height='10' filter='url(#f)'/></svg>").into_bytes()),
                ("a drawing in a drawing", format!("<svg xmlns='{SVG}' width='10' height='10'><image href=\"data:image/svg+xml,{}\" width='10' height='10'/></svg>", enc(&plain)).into_bytes()),
            ]
        };
        let data = format!("data:image/svg+xml;base64,{}", base64::Engine::encode(&base64::engine::general_purpose::STANDARD, red.as_bytes()));
        let mut read = Vec::new();
        for ((how, named), (_, written)) in spelt(file.to_str().unwrap()).into_iter().zip(spelt(&data)) {
            // the control: the drawing written out in the drawing is drawn, so a read of the file would be seen
            if how != "a drawing in a drawing" {
                let control = middle(&written).unwrap();
                assert!(control[0] > 200 && control[1] < 50 && control[3] > 200, "{how}: the control draws {control:?}");
            }
            let got = middle(&named).unwrap();
            if got[3] != 0 {
                read.push(format!("{how}: {got:?}"));
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
        assert!(read.is_empty(), "drawn from the file: {read:?}");
        // what is no drawing is left to the picture cache, and what is one is said when it cannot be drawn
        assert!(drawing(b"\x89PNG\r\n\x1a\n").is_none() && drawing(b"GIF89a").is_none() && drawing(b"").is_none());
        assert!(matches!(drawing(b"<svg"), Some(Err(_))) && matches!(drawing(b"\x1f\x8b\x08"), Some(Err(_))));
        assert!(is_drawing(b"\xef\xbb\xbf\n <svg>") && !is_drawing(b"\xef\xbb\xbf\n x <svg>"));
    }

    #[test]
    fn what_is_no_drawing_here_is_no_drawing_to_the_picture_cache_either() {
        // the cache draws what it takes to be a drawing with a reader that reads files, so every drawing must be
        // one `is_drawing` knows, and so be drawn here. What it does not know is read by the cache as no drawing
        const SVG: &str = "http://www.w3.org/2000/svg";
        let dir = std::env::temp_dir().join(format!("lattice-cache-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("red.svg");
        std::fs::write(&file, format!("<svg xmlns='{SVG}' width='100' height='100'><rect width='100' height='100' fill='#ff0000'/></svg>")).unwrap();
        let named = format!("<svg xmlns='{SVG}' width='10' height='10'><image href='{}' width='10' height='10'/></svg>", file.display());
        let cache = rune::ImageCache::new(std::sync::Arc::new(|| {}));
        for lead in ["\0", "\u{a0}", "x", "\u{b}", "\u{feff}\u{feff}", "\u{2028}"] {
            let bytes = format!("{lead}{named}").into_bytes();
            if is_drawing(&bytes) {
                continue;
            }
            assert!(cache.load(bytes).wait().is_err(), "{lead:?}: the cache drew what is no drawing here");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn broken_pages_do_not_panic_or_hang() {
        for bad in ["", "<", "<<<", "<a", "<a href=", "<a href=\"", "</", "</p>", "<p", "<!--", "<!-- x", "&", "&#", "&#x;", "&#99999999999;", "<p =>", "<p a=b =c>", "<table><td>x", "<li>x", "<ul><ul><ul>", "<pre>", "<script>", "é<é>é", "<a\u{0}b>"] {
            let _ = to_markdown(bad);
        }
        assert_eq!(md("<table><td>x"), "| x |\n| --- |");
        assert_eq!(md("a < b and c > d"), "a \\< b and c \\> d");
        // a page nested without end is read flat past a depth, in bounded time
        let deep = "<div>".repeat(50_000) + "x";
        assert!(to_markdown(&deep).contains('x'));
        let quotes = "<blockquote>".repeat(5_000) + "x";
        let _ = to_markdown(&quotes);
    }

    /// What `draw_later` hands on for these bytes, waited for.
    fn drawn_later(bytes: Vec<u8>) -> Result<(u32, u32, Vec<u8>), String> {
        let (tx, rx) = std::sync::mpsc::channel();
        assert!(draw_later(bytes, move |out| tx.send(out).unwrap()));
        rx.recv().expect("the drawing thread answered")
    }

    fn gzip(text: &[u8]) -> Vec<u8> {
        use std::io::Write;
        let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        e.write_all(text).unwrap();
        e.finish().unwrap()
    }

    const SVG: &str = "http://www.w3.org/2000/svg";

    #[test]
    fn a_drawing_is_drawn_on_a_thread_of_its_own_and_the_caller_is_not_held() {
        let (tx, rx) = std::sync::mpsc::channel();
        let (go_tx, go_rx) = std::sync::mpsc::channel::<()>();
        // the drawing is made to wait for the test, so that it cannot have been drawn before the call returned
        let bytes = format!("<svg xmlns='{SVG}' width='10000' height='5000'><rect width='10000' height='5000' fill='#f00'/></svg>").into_bytes();
        let caller = std::thread::current().id();
        // a first job holds the thread until the caller has been seen to return
        assert!(draw_later(bytes.clone(), move |_| {
            go_rx.recv().unwrap();
        }));
        assert!(draw_later(bytes, move |out| tx.send((std::thread::current().id(), out)).unwrap()));
        assert!(rx.try_recv().is_err(), "nothing was drawn when the call returned");
        go_tx.send(()).unwrap();
        let (on, out) = rx.recv().unwrap();
        assert_ne!(on, caller, "drawn on the caller's thread");
        let (w, h, px) = out.unwrap();
        assert_eq!((w, h, px.len()), (4096, 2048, 4096 * 2048 * 4), "a drawing is drawn up to 4096 on its longer side");
        // bytes that are no drawing are for the cache, and are not taken
        assert!(!draw_later(b"\x89PNG\r\n\x1a\n".to_vec(), |_| panic!("not a drawing")));
    }

    #[test]
    fn a_drawing_nested_at_the_bound_is_drawn_and_one_past_it_or_far_past_it_is_refused_with_no_stack_used() {
        let nest = |tag: &str, n: usize, inner: &str| format!("<svg xmlns='{SVG}' width='10' height='10'>{}{inner}{}</svg>", format!("<{tag}>").repeat(n - 1), format!("</{}>", tag.split(' ').next().unwrap()).repeat(n - 1)).into_bytes();
        // depth counts the root: the bound is of elements open at once
        for tag in ["g", "g opacity='0.9'", "svg"] {
            let name = tag.split(' ').next().unwrap();
            let at = nest(name, DRAWING_DEPTH, "<rect width='10' height='10'/>");
            assert_eq!(nesting(&at), DRAWING_DEPTH + 1, "{tag}");
            let at = nest(tag, DRAWING_DEPTH - 1, "<rect width='10' height='10'/>");
            assert!(drawn_later(at).is_ok(), "{tag} at the bound");
            let past = nest(tag, DRAWING_DEPTH + 1, "<rect width='10' height='10'/>");
            assert!(drawn_later(past).unwrap_err().contains("too deeply"), "{tag} past the bound");
            let far = nest(name, 50_000, "<rect width='10' height='10'/>");
            assert!(drawn_later(far).unwrap_err().contains("too deeply"), "{tag} far past it");
        }
        // gzipped, as an SVGZ the same
        assert!(drawn_later(gzip(&nest("g", 50_000, "<rect width='10' height='10'/>"))).unwrap_err().contains("too deeply"));
        assert!(drawn_later(gzip(&nest("g", 100, "<rect width='10' height='10'/>"))).is_ok());
    }

    #[test]
    fn what_nests_in_a_drawing_is_counted_as_the_reader_nests_it() {
        assert_eq!(nesting(b"<a><b/><b></b></a>"), 2);
        assert_eq!(nesting(b"<?xml version='1.0'?><!DOCTYPE svg [<!ENTITY x '<g><g>'>]><!-- <g><g><g> --><a><![CDATA[<g><g>]]><b a='>' c=\"<d>\"/></a>"), 2);
        assert_eq!(nesting(b"</x></x><a>"), 1);
        assert_eq!(nesting(b"<a><a><a></a></a></a><a/>"), 3);
        assert_eq!(nesting(b""), 0);
        assert_eq!(nesting(b"<a><"), 1);
    }

    #[test]
    fn a_gzipped_drawing_is_inflated_to_a_bound_and_no_more() {
        let svg = |pad: usize| format!("<svg xmlns='{SVG}' width='10' height='10'><rect width='10' height='10'/>{}</svg>", " ".repeat(pad)).into_bytes();
        // the cap is kept on what comes out, whatever the gzip was
        assert_eq!(inflated(&gzip(&svg(100)), 1 << 20).unwrap().len(), svg(100).len());
        assert!(inflated(&gzip(&svg(2 << 20)), 1 << 20).unwrap_err().contains("too large"));
        assert!(inflated(&gzip(&svg(2 << 20)), 4 << 20).is_ok());
        assert_eq!(inflated(b"<svg/>", 1).unwrap().as_ref(), b"<svg/>", "plain text is as it came");
        // through the drawing: a gzip of more than the cap is refused, one under it is drawn
        let bomb = gzip(&svg(DRAWING_TEXT + 1));
        assert!(bomb.len() < 1 << 20);
        assert!(matches!(drawing(&bomb), Some(Err(e)) if e.contains("too large")));
        assert!(matches!(drawing(&gzip(&svg(1 << 20))), Some(Ok(_))));
        // a gzip that is cut short is an error, not a hang
        assert!(matches!(drawing(&bomb[..bomb.len() / 2]), Some(Err(_))));
    }

    #[test]
    fn nested_svg_data_uri_enforces_depth_and_gzip_limits() {
        use base64::Engine as _;
        let b64 = |b: &[u8]| base64::engine::general_purpose::STANDARD.encode(b);
        let wrap = |data: &[u8]| {
            format!(
                "<svg xmlns='{SVG}' width='20' height='20'><image href='data:image/svg+xml;base64,{}' width='20' height='20'/></svg>",
                b64(data)
            )
            .into_bytes()
        };
        // A nested SVG with deep XML nesting is skipped safely (does not crash or paint red).
        let deep_inner = format!(
            "<svg xmlns='{SVG}' width='20' height='20'>{}<rect width='20' height='20' fill='#ff0000'/>{}</svg>",
            "<g>".repeat(DRAWING_DEPTH + 100),
            "</g>".repeat(DRAWING_DEPTH + 100)
        );
        let got = middle(&wrap(deep_inner.as_bytes())).unwrap();
        assert_eq!(got[3], 0, "deeply nested sub-SVG must be rejected: {got:?}");

        // A nested SVGZ gzip bomb over 32 MiB is skipped safely without OOM.
        let huge = format!(
            "<svg xmlns='{SVG}' width='20' height='20'><rect width='20' height='20' fill='#ff0000'/>{}</svg>",
            " ".repeat(DRAWING_TEXT + 1)
        );
        let bomb = gzip(huge.as_bytes());
        assert!(bomb.len() < 1 << 20);
        let got = middle(&wrap(&bomb)).unwrap();
        assert_eq!(got[3], 0, "gzip bomb inside data:image/svg+xml must be rejected: {got:?}");

        // Sub-SVG recursion past DRAWING_SUB_DEPTH is skipped safely.
        let red = format!("<svg xmlns='{SVG}' width='20' height='20'><rect width='20' height='20' fill='#ff0000'/></svg>").into_bytes();
        let mut shallow = red.clone();
        for _ in 0..DRAWING_SUB_DEPTH {
            shallow = wrap(&shallow);
        }
        let got_ok = middle(&shallow).unwrap();
        assert!(got_ok[0] > 200 && got_ok[3] > 200, "sub-SVG at depth {DRAWING_SUB_DEPTH} still draws: {got_ok:?}");
        let too_deep = wrap(&shallow);
        let got_drop = middle(&too_deep).unwrap();
        assert_eq!(got_drop[3], 0, "sub-SVG past depth {DRAWING_SUB_DEPTH} must be dropped: {got_drop:?}");
    }

    #[test]
    fn raster_dimensions_enforce_pixel_cap_and_format_check() {
        let make_png = |w: u32, h: u32| {
            let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\0\0\0\0\0".to_vec();
            b[16..20].copy_from_slice(&w.to_be_bytes());
            b[20..24].copy_from_slice(&h.to_be_bytes());
            b
        };
        assert!(raster_ok(&make_png(4096, 4096)));
        assert!(raster_ok(&make_png(8192, 2048)));
        assert!(!raster_ok(&make_png(8192, 8192)), "67M pixels exceeds 16M pixel cap");
        assert!(!fetched_ok(&make_png(8192, 8192)));
        assert!(!raster_ok(&make_png(0, 100)));
        assert!(!raster_ok(b"II*\0\x08\0\0\0"), "unrecognized raster format (TIFF) is rejected by raster_ok");
    }

    #[test]
    fn stale_generation_drawing_jobs_are_skipped_without_rendering() {
        use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
        use std::sync::{Arc, mpsc};
        let epoch = Arc::new(AtomicU64::new(0));
        let drawer = Drawer::new_with_gen(DRAW_QUEUE_CAP, 8 << 20, DrawGen::Local(epoch));
        let svg_bytes = format!("<svg xmlns='{SVG}' width='10' height='10'><rect width='10' height='10' fill='#0f0'/></svg>").into_bytes();
        let (started_tx, started_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel::<()>();
        // Hold the worker thread inside an active job so subsequent jobs sit queued.
        assert!(drawer.submit(svg_bytes.clone(), move |_| {
            let _ = started_tx.send(());
            let _ = release_rx.recv();
        }));
        started_rx.recv().unwrap();

        let stale_ran = Arc::new(AtomicUsize::new(0));
        for _ in 0..5 {
            let ran = stale_ran.clone();
            assert!(drawer.submit(svg_bytes.clone(), move |_| {
                ran.fetch_add(1, Ordering::SeqCst);
            }));
        }

        // Advance generation while those 5 jobs are still queued.
        assert_eq!(drawer.epoch.cancel(), 1);

        // Queue a fresh current-generation job behind the stale ones.
        let (fresh_tx, fresh_rx) = mpsc::channel();
        assert!(drawer.submit(svg_bytes, move |out| {
            let _ = fresh_tx.send(out);
        }));

        // Release the blocker: stale jobs must be skipped and only the fresh job runs.
        release_tx.send(()).unwrap();
        let res = fresh_rx.recv_timeout(std::time::Duration::from_secs(5)).expect("fresh job completed");
        assert!(res.is_ok());
        assert_eq!(stale_ran.load(Ordering::SeqCst), 0, "stale-generation jobs must be skipped without rendering");
    }

    #[test]
    fn drawing_queue_cap_drops_excess_jobs_without_blocking() {
        use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
        use std::sync::{Arc, mpsc};
        const CAP: usize = 4;
        let epoch = Arc::new(AtomicU64::new(0));
        let drawer = Drawer::new_with_gen(CAP, 8 << 20, DrawGen::Local(epoch));
        let svg_bytes = format!("<svg xmlns='{SVG}' width='10' height='10'><rect width='10' height='10' fill='#00f'/></svg>").into_bytes();
        let (started_tx, started_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel::<()>();
        assert!(drawer.submit(svg_bytes.clone(), move |_| {
            let _ = started_tx.send(());
            let _ = release_rx.recv();
        }));
        started_rx.recv().unwrap();

        let ran = Arc::new(AtomicUsize::new(0));
        for _ in 0..CAP {
            let r = ran.clone();
            assert!(drawer.submit(svg_bytes.clone(), move |_| {
                r.fetch_add(1, Ordering::SeqCst);
            }));
        }

        // Submissions past the queue cap must drop immediately without blocking.
        let began = std::time::Instant::now();
        let dropped_ran = Arc::new(AtomicUsize::new(0));
        for _ in 0..10 {
            let dr = dropped_ran.clone();
            assert!(!drawer.submit(svg_bytes.clone(), move |_| {
                dr.fetch_add(1, Ordering::SeqCst);
            }));
        }
        assert!(began.elapsed() < std::time::Duration::from_millis(200), "queue overflow must not block caller");

        release_tx.send(()).unwrap();
        // Wait for the CAP accepted jobs by draining a sentinel after the queue has space.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while ran.load(Ordering::SeqCst) < CAP {
            assert!(std::time::Instant::now() < deadline, "queued jobs did not finish");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(dropped_ran.load(Ordering::SeqCst), 0, "dropped jobs must never run");
    }

    #[test]
    fn tag_stray_equals_nested_svg_template_and_gemtext_tabs() {
        // A stray `=val` before a real attribute must not drop the first byte of the following attribute.
        assert_eq!(md("<a =bad href=\"https://example.com\">go</a>"), "[go](https://example.com)");
        // Nested `<svg>` and `<template>` elements must not leak inner text after the inner close tag.
        assert_eq!(md("before<svg><svg><text>inner</text></svg><text>outer</text></svg>after"), "beforeafter");
        assert_eq!(md("before<template><template>one</template>two</template>after"), "beforeafter");
        assert_eq!(md("before<svg><svg/>kept-hidden</svg>after"), "beforeafter");
        // Gemtext links split URL and label on tabs as well as spaces.
        assert_eq!(gemtext("=> https://urbit.org\tUrbit\n=>\turb://~zod/p\tPage\n"), "[Urbit](https://urbit.org)\n\n[Page](urb://~zod/p)\n");
    }

}

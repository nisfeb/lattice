//! The right pane's tabs: the page's headings, what links to it and from
//! it, its comments, and the page itself (who can read it, and its history).

/// What a tab of the right pane shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    /// The page's headings.
    Contents,
    /// The pages that link here, then those this one links to.
    Links,
    Comments,
    /// The page itself: who reads it, and its history.
    Page,
    /// The AI chat, about the page or with none open.
    Ai,
}

impl Tab {
    pub fn as_str(self) -> &'static str {
        match self {
            Tab::Contents => "contents",
            Tab::Links => "links",
            Tab::Comments => "comments",
            Tab::Page => "page",
            Tab::Ai => "ai",
        }
    }

    /// The tab kept under `name`, with the names of the six tabs there were before. None until one is picked.
    pub fn from_name(name: &str) -> Option<Tab> {
        Some(match name {
            "contents" | "outline" => Tab::Contents,
            "links" | "out" | "back" => Tab::Links,
            "comments" => Tab::Comments,
            "page" | "hist" => Tab::Page,
            "ai" => Tab::Ai,
            _ => return None,
        })
    }
}

/// The pane's tabs in their order: what each shows, the key scripts press it by, and its name.
pub const TABS: [(Tab, &str, &str); 5] = [
    (Tab::Contents, "tab-contents", "Contents"),
    (Tab::Links, "tab-links", "Links"),
    (Tab::Comments, "tab-comments", "Comments"),
    (Tab::Page, "tab-page", "Page"),
    (Tab::Ai, "tab-ai", "AI"),
];

/// Headings enough that a page is long, and the pane opens on them.
pub const LONG: usize = 3;

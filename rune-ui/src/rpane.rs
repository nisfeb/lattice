//! The right pane's tabs, as the web client has them
//! (`PANES.r` in `ui-src/lattice/13-frame.js`): the page (who reads
//! it), outgoing links, backlinks, the outline, comments and history, each an icon.

use crate::ribbon::BACK;
use crate::tabhead::{COMMENT, HIST, OUT};
use rune::Icon;

crate::ribbon::line!(SLIDERS, "lat-sliders", "M4 7h16M4 17h16M9 4v6M15 14v6");
crate::ribbon::line!(LIST, "lat-list", "M4 6h16M8 11h12M12 16h8M8 20h12");

/// What a tab of the right pane shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    /// The page itself: who reads it.
    Page,
    /// The pages this one links to.
    #[default]
    Out,
    /// The pages that link to this one.
    Back,
    /// The page's headings.
    Outline,
    Comments,
    Hist,
}

impl Tab {
    pub fn as_str(self) -> &'static str {
        match self {
            Tab::Page => "page",
            Tab::Out => "out",
            Tab::Back => "back",
            Tab::Outline => "outline",
            Tab::Comments => "comments",
            Tab::Hist => "hist",
        }
    }

    pub fn from_name(name: &str) -> Tab {
        match name {
            "page" | "sharing" => Tab::Page,
            "back" => Tab::Back,
            "outline" => Tab::Outline,
            "comments" => Tab::Comments,
            "hist" => Tab::Hist,
            _ => Tab::Out,
        }
    }
}

/// The pane's tabs, in the web client's order: what each shows, the key
/// scripts press it by (the one its button in the header had, where it
/// had one), its name and its icon.
pub const TABS: [(Tab, &str, &str, &Icon); 6] = [
    (Tab::Page, "share", "Sharing", &SLIDERS),
    (Tab::Out, "links-toggle", "Outgoing links", &OUT),
    (Tab::Back, "backlinks-toggle", "Backlinks", &BACK),
    (Tab::Outline, "outline-toggle", "Outline", &LIST),
    (Tab::Comments, "comments-toggle-pane", "Comments", &COMMENT),
    (Tab::Hist, "history-toggle", "History", &HIST),
];

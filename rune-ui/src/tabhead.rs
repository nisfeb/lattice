//! The tab header, as the web client has it
//! (`ui-src/lattice/23-tabhead.js`): back and forward, the page's name,
//! an Edit and Read switch, and the page menu. What the switch shows and
//! what the menu holds is worked out here, and `lib.rs` draws it.

use crate::ribbon::{fill, line};
use rune::Icon;

line!(LEFT, "lat-left", "M15 6l-6 6 6 6");
line!(RIGHT, "lat-right", "M9 6l6 6-6 6");
fill!(DOTS, "lat-dots", "M8 2a1.5 1.5 0 1 1 0 3 1.5 1.5 0 0 1 0-3Zm0 4.5a1.5 1.5 0 1 1 0 3 1.5 1.5 0 0 1 0-3Zm0 4.5a1.5 1.5 0 1 1 0 3 1.5 1.5 0 0 1 0-3Z");
line!(SAVE, "lat-save", "M5 3h11l5 5v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zM8 3v5h7V3M7 21v-7h10v7");

/// The page menu's rows, in the web client's order: the command each
/// runs (`COMMANDS` in `lib.rs`) and what it says. Delete is last.
pub const MENU: [(&str, &str); 14] = [("rename", "Rename"), ("copy-link", "Copy link"), ("copy-name", "Copy path"), ("duplicate", "Duplicate"), ("send-ship", "Send to another ship"), ("kind", "Change kind"), ("wrap", "Toggle line wrap"), ("download", "Download"), ("pdf", "Export PDF"), ("tex", "Convert to HTML"), ("open-raw", "Open raw"), ("link-in", "Move into my pages"), ("link-back", "Move back to shared with me"), ("delete", "Delete")];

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
line!(OUT, "lat-out", "M7 17L17 7M8 7h9v9");
fill!(COMMENT, "lat-comment", "M1 2.75C1 1.784 1.784 1 2.75 1h10.5c.966 0 1.75.784 1.75 1.75v7.5A1.75 1.75 0 0 1 13.25 12H9.06l-2.573 2.573A1.458 1.458 0 0 1 4 13.543V12H2.75A1.75 1.75 0 0 1 1 10.25Zm1.75-.25a.25.25 0 0 0-.25.25v7.5c0 .138.112.25.25.25h2a.75.75 0 0 1 .75.75v2.19l2.72-2.72a.749.749 0 0 1 .53-.22h4.5a.25.25 0 0 0 .25-.25v-7.5a.25.25 0 0 0-.25-.25Z");
line!(HIST, "lat-hist", "M3 12a9 9 0 1 0 3-6.7L3 8M3 3v5h5M12 7v5l3 3");

/// The page menu's rows, in the web client's order: the command each
/// runs (`COMMANDS` in `lib.rs`) and what it says. Delete is last.
pub const MENU: [(&str, &str); 13] = [("copy-link", "Copy link"), ("copy-name", "Copy path"), ("duplicate", "Duplicate"), ("send-ship", "Send to another ship"), ("kind", "Change kind"), ("wrap", "Toggle line wrap"), ("download", "Download"), ("pdf", "Export PDF"), ("tex", "Convert to HTML"), ("open-raw", "Open raw"), ("link-in", "Move into my pages"), ("link-back", "Move back to shared with me"), ("delete", "Delete")];

//! Linux PRIMARY selection publishing for keyboard and post-commit `TextEdit` selections.
//!
//! Rune already publishes pointer selections in selectable text views and text inputs on mouse
//! release (`rune-primary`) and handles middle-click paste from `PRIMARY`. This module complements
//! Rune without racing its pointer-release path:
//! - Tracks non-empty selections in focused, non-secure `TextEdit` fields (covering keyboard
//!   `Shift+Arrow` / `Ctrl+A`, Vim Visual mode, and post-commit input selections).
//! - Debounces by 100 ms on the UI thread via `poll()` + `tx.wake_at`, allocating zero `String`s
//!   while a drag or held keyboard selection is in motion.
//! - Flushes any pending selection immediately on window blur without ever clearing `PRIMARY`.
//! - Writes only to `LinuxClipboardKind::Primary` on a background thread, leaving `CLIPBOARD`
//!   untouched.
//!
//! Compiled only on Linux (and under `cfg(test)` for cross-platform unit tests); macOS, Windows,
//! and wasm32 are completely unchanged.

use std::cell::RefCell;
use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};

#[cfg(all(target_os = "linux", not(test)))]
use std::sync::{OnceLock, mpsc};

/// Debounce delay (seconds) for `TextEdit` selection changes (Shift+arrow, Vim visual, mouse drag).
pub(crate) const DEBOUNCE_SECS: f64 = 0.10;

/// A non-empty selection currently active in a focused, non-secure `TextEdit`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct EditSel<'a> {
    pub(crate) field_id: u16,
    pub(crate) anchor: usize,
    pub(crate) focus: usize,
    pub(crate) text_len: usize,
    pub(crate) text: &'a str,
}

impl<'a> EditSel<'a> {
    /// Extracts a non-empty selection from a focused, non-secure `TextEdit`.
    pub(crate) fn from_edit(field_id: u16, edit: &'a rune::TextEdit) -> Option<Self> {
        if !edit.focused || edit.is_secure() || edit.anchor == edit.focus {
            return None;
        }
        let text = edit.selected();
        if text.is_empty() {
            return None;
        }
        Some(Self { field_id, anchor: edit.anchor, focus: edit.focus, text_len: edit.text.len(), text })
    }
}

/// Compact fingerprint of an observed input selection so unchanged frames skip allocation and IPC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct EditSig {
    field_id: u16,
    anchor: usize,
    focus: usize,
    text_len: usize,
    sel_hash: u64,
}

impl EditSig {
    fn of(sel: EditSel<'_>) -> Self {
        Self {
            field_id: sel.field_id,
            anchor: sel.anchor,
            focus: sel.focus,
            text_len: sel.text_len,
            sel_hash: hash_sample(sel.text),
        }
    }
}

/// Hashes up to 4 KiB directly, or length plus head, middle, and tail slices for very large
/// selections, keeping per-frame observation O(1) even for multi-megabyte selections.
fn hash_sample(s: &str) -> u64 {
    let b = s.as_bytes();
    let hasher = BuildHasherDefault::<DefaultHasher>::default();
    if b.len() <= 4096 {
        return hasher.hash_one(b);
    }
    let mid = b.len() / 2;
    let mid_start = mid.saturating_sub(128);
    let mid_end = (mid_start + 256).min(b.len());
    hasher.hash_one((b.len(), &b[..256], &b[mid_start..mid_end], &b[b.len() - 256..]))
}

#[derive(Clone, Copy, Debug)]
struct Pending {
    sig: EditSig,
    /// `None` until `poll()` stamps `clock + DEBOUNCE_SECS` and schedules `tx.wake_at`.
    deadline: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum PollAction {
    None,
    WakeAt(f64),
    PublishNow,
}

/// Pure UI-thread state machine for debouncing `TextEdit` selection changes with zero allocations
/// until a selection actually settles or the window loses focus.
#[derive(Default)]
struct Tracker {
    last_sig: Option<EditSig>,
    pending: Option<Pending>,
}

impl Tracker {
    /// Observes the active selection in `view()`. Returns `true` when a new selection appeared
    /// and a wake should be requested so `poll()` arms the debounce deadline.
    fn observe_in_view(&mut self, sel: Option<EditSel<'_>>) -> bool {
        let Some(sel) = sel.filter(|s| !s.text.is_empty()) else {
            self.last_sig = None;
            self.pending = None;
            return false;
        };
        let sig = EditSig::of(sel);
        if self.last_sig == Some(sig) {
            return false;
        }
        self.last_sig = Some(sig);
        self.pending = Some(Pending { sig, deadline: None });
        true
    }

    /// Advances the UI-thread debounce state in `poll()`.
    fn poll(&mut self, sel: Option<EditSel<'_>>, clock: f64) -> PollAction {
        let Some(sel) = sel.filter(|s| !s.text.is_empty()) else {
            self.last_sig = None;
            self.pending = None;
            return PollAction::None;
        };
        let sig = EditSig::of(sel);
        if self.last_sig != Some(sig) {
            let at = clock + DEBOUNCE_SECS;
            self.last_sig = Some(sig);
            self.pending = Some(Pending { sig, deadline: Some(at) });
            return PollAction::WakeAt(at);
        }
        let Some(p) = self.pending else {
            return PollAction::None;
        };
        if p.sig != sig {
            let at = clock + DEBOUNCE_SECS;
            self.pending = Some(Pending { sig, deadline: Some(at) });
            return PollAction::WakeAt(at);
        }
        match p.deadline {
            None => {
                let at = clock + DEBOUNCE_SECS;
                self.pending = Some(Pending { sig, deadline: Some(at) });
                PollAction::WakeAt(at)
            }
            Some(at) if clock >= at => {
                self.pending = None;
                PollAction::PublishNow
            }
            Some(_) => PollAction::None,
        }
    }

    /// Flushes a pending selection on window blur without clearing `PRIMARY`.
    fn on_blur(&mut self, sel: Option<EditSel<'_>>) -> bool {
        let Some(sel) = sel.filter(|s| !s.text.is_empty()) else {
            self.pending = None;
            return false;
        };
        let sig = EditSig::of(sel);
        if self.pending.take().is_some() || self.last_sig != Some(sig) {
            self.last_sig = Some(sig);
            return true;
        }
        false
    }
}

#[cfg(all(target_os = "linux", not(test)))]
static WORKER: OnceLock<mpsc::Sender<String>> = OnceLock::new();

#[cfg(all(target_os = "linux", not(test)))]
fn dispatch(text: String) {
    if text.is_empty() {
        return;
    }
    let tx = WORKER.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<String>();
        let _ = std::thread::Builder::new()
            .name("lattice-primary".into())
            .spawn(move || {
                let mut board: Option<arboard::Clipboard> = None;
                while let Ok(mut text) = rx.recv() {
                    // Coalesce any queued updates so only the latest selection is written.
                    while let Ok(newer) = rx.try_recv() {
                        text = newer;
                    }
                    write_linux_primary(&mut board, &text);
                }
            });
        tx
    });
    let _ = tx.send(text);
}

#[cfg(all(target_os = "linux", not(test)))]
fn write_linux_primary(board: &mut Option<arboard::Clipboard>, text: &str) {
    use arboard::{LinuxClipboardKind, SetExtLinux};
    if text.is_empty() {
        return;
    }
    if board.is_none() {
        *board = arboard::Clipboard::new().ok();
    }
    let Some(cb) = board.as_mut() else {
        return;
    };
    if cb.set().clipboard(LinuxClipboardKind::Primary).text(text).is_err() {
        // Re-open once in case the compositor or X11 display connection reset.
        *board = arboard::Clipboard::new().ok();
        if let Some(cb) = board.as_mut() {
            let _ = cb.set().clipboard(LinuxClipboardKind::Primary).text(text);
        }
    }
}

/// Per-window tracker stored on `AppGlobal`.
#[derive(Default)]
pub(crate) struct PrimaryPublisher {
    tracker: RefCell<Tracker>,
    #[cfg(test)]
    recorded: RefCell<Vec<String>>,
}

impl PrimaryPublisher {
    /// Observes the focused non-secure `TextEdit` selection from `view()` without allocating.
    /// Wakes the UI loop when a new selection appears so `poll()` arms the 100 ms debounce timer.
    pub(crate) fn observe_edit(&self, sel: Option<EditSel<'_>>, waker: Option<&rune::Waker>) {
        if self.tracker.borrow_mut().observe_in_view(sel)
            && let Some(wake) = waker
        {
            wake();
        }
    }

    /// Advances the UI-thread debounce timer from `poll()` and publishes once the selection settles.
    pub(crate) fn poll(&self, sel: Option<EditSel<'_>>, clock: f64, tx: &mut rune::Tx) {
        match self.tracker.borrow_mut().poll(sel, clock) {
            PollAction::None => {}
            PollAction::WakeAt(at) => tx.wake_at(at),
            PollAction::PublishNow => {
                if let Some(sel) = sel.filter(|s| !s.text.is_empty()) {
                    self.publish(sel.text.to_owned());
                }
            }
        }
    }

    /// Flushes a pending selection when the window loses focus without clearing `PRIMARY`.
    pub(crate) fn on_window_blur(&self, sel: Option<EditSel<'_>>) {
        if self.tracker.borrow_mut().on_blur(sel)
            && let Some(sel) = sel.filter(|s| !s.text.is_empty())
        {
            self.publish(sel.text.to_owned());
        }
    }

    fn publish(&self, text: String) {
        #[cfg(all(target_os = "linux", not(test)))]
        dispatch(text);
        #[cfg(test)]
        self.recorded.borrow_mut().push(text);
    }

    #[cfg(test)]
    pub(crate) fn take_recorded(&self) -> Vec<String> {
        std::mem::take(&mut *self.recorded.borrow_mut())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sel(field_id: u16, anchor: usize, focus: usize, text: &str) -> EditSel<'_> {
        EditSel { field_id, anchor, focus, text_len: text.len().max(anchor.max(focus)), text }
    }

    #[test]
    fn tracker_debounces_burst_and_publishes_once_on_ui_clock() {
        let mut t = Tracker::default();
        assert!(!t.observe_in_view(None));
        assert_eq!(t.poll(None, 1.00), PollAction::None);

        // Rapid Shift+Right burst in view() + poll() slides the 100 ms deadline without publishing.
        assert!(t.observe_in_view(Some(sel(1, 0, 1, "h"))));
        assert_eq!(
            t.poll(Some(sel(1, 0, 1, "h")), 1.00),
            PollAction::WakeAt(1.00 + DEBOUNCE_SECS)
        );
        // Unchanged frame in view() requests no wake and poll() before deadline does nothing.
        assert!(!t.observe_in_view(Some(sel(1, 0, 1, "h"))));
        assert_eq!(t.poll(Some(sel(1, 0, 1, "h")), 1.05), PollAction::None);

        // Extending the selection resets the deadline without publishing the intermediate text.
        assert!(t.observe_in_view(Some(sel(1, 0, 5, "hello"))));
        let deadline = 1.08 + DEBOUNCE_SECS;
        assert_eq!(
            t.poll(Some(sel(1, 0, 5, "hello")), 1.08),
            PollAction::WakeAt(deadline)
        );
        assert_eq!(t.poll(Some(sel(1, 0, 5, "hello")), 1.15), PollAction::None);

        // Once the clock reaches the deadline, it publishes exactly once.
        assert_eq!(t.poll(Some(sel(1, 0, 5, "hello")), deadline), PollAction::PublishNow);
        // Subsequent polls with the same untouched selection stay silent.
        assert_eq!(t.poll(Some(sel(1, 0, 5, "hello")), 1.50), PollAction::None);

        // Clearing the selection cancels without clearing OS PRIMARY; re-selecting publishes again.
        assert_eq!(t.poll(None, 1.60), PollAction::None);
        let second_deadline = 1.70 + DEBOUNCE_SECS;
        assert_eq!(
            t.poll(Some(sel(1, 0, 5, "hello")), 1.70),
            PollAction::WakeAt(second_deadline)
        );
        assert_eq!(t.poll(Some(sel(1, 0, 5, "hello")), second_deadline), PollAction::PublishNow);
    }

    #[test]
    fn tracker_cancels_pending_when_selection_collapses_before_deadline() {
        let mut t = Tracker::default();
        assert_eq!(
            t.poll(Some(sel(1, 0, 4, "word")), 2.00),
            PollAction::WakeAt(2.00 + DEBOUNCE_SECS)
        );
        assert_eq!(t.poll(None, 2.05), PollAction::None);
        assert_eq!(t.poll(None, 2.20), PollAction::None);
    }

    #[test]
    fn tracker_flushes_pending_on_window_blur_without_republishing_after() {
        let mut t = Tracker::default();
        assert!(t.observe_in_view(Some(sel(1, 0, 4, "note"))));
        assert!(t.on_blur(Some(sel(1, 0, 4, "note"))));
        // After flushing on blur, polling the same selection does not publish a duplicate.
        assert_eq!(t.poll(Some(sel(1, 0, 4, "note")), 1.50), PollAction::None);
        // Blurring again with no new selection does not republish.
        assert!(!t.on_blur(Some(sel(1, 0, 4, "note"))));
        // Blurring with no selection never clears PRIMARY.
        assert!(!t.on_blur(None));
    }

    #[test]
    fn edit_sel_skips_unfocused_collapsed_and_secure_fields() {
        let mut plain = rune::TextEdit::new("secret words");
        plain.set_selection(0, 6);
        assert!(EditSel::from_edit(1, &plain).is_none(), "unfocused field must not publish");

        plain.focused = true;
        assert_eq!(EditSel::from_edit(1, &plain).map(|s| s.text), Some("secret"));

        plain.set_caret(3);
        assert!(EditSel::from_edit(1, &plain).is_none(), "collapsed caret must not publish");

        let mut sec = rune::TextEdit::new("password123").secure();
        sec.focused = true;
        sec.set_selection(0, 8);
        assert!(EditSel::from_edit(2, &sec).is_none(), "secure field must never publish");
    }

    #[test]
    fn hash_sample_handles_large_selections_and_detects_middle_changes() {
        let a = "a".repeat(10_000);
        let mut b = a.clone();
        b.replace_range(5000..5001, "Z");
        assert_ne!(hash_sample(&a), hash_sample(&b));
    }
}

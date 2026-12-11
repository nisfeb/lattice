//! Linux PRIMARY selection publishing for committed `TextEdit` selections.
//!
//! Rune publishes selectable-view pointer selections on mouse release (`rune-primary`) and handles
//! middle-click paste from `PRIMARY`, so this module does not touch selectable views and never
//! races that path. For `TextEdit` fields, this module tracks the committed `App` selection:
//! - Covers keyboard selections (`Shift+Arrow`, `Ctrl+A`, Vim Visual mode) as well as mouse
//!   double/triple-click, `Shift+Click`, and fast drags where Rune's pre-commit
//!   `note_primary_selection` reads the previous frame's `InputSpec` before `commit()`.
//! - Debounces by 100 ms on the UI thread via `poll()` + `tx.wake_at`, allocating zero `String`s
//!   while a selection is changing.
//! - Preserves the last-published signature across temporary modal overlays (e.g. `Prompt::Link`,
//!   Find) so closing an overlay does not re-publish an old editor selection over another app's
//!   `PRIMARY`.
//! - Flushes any pending selection immediately on window blur without ever clearing `PRIMARY`, and
//!   never publishes while the window is unfocused.
//! - Writes only to `LinuxClipboardKind::Primary` on a background thread, leaving `CLIPBOARD`
//!   untouched.
//!
//! This module is compiled only on Linux (and under `cfg(test)` for cross-platform unit tests).
//! Companion UI updates in `lib.rs` (`Prompt::Token` masking and `.selectable(true)` on
//! `explorer_view` and `scrub_page` Markdown) apply on all platforms.

use std::cell::RefCell;
use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};

#[cfg(all(target_os = "linux", not(test)))]
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(all(target_os = "linux", not(test)))]
use std::sync::{OnceLock, mpsc};

/// Debounce delay (seconds) for `TextEdit` selection changes (Shift+arrow, Vim visual, mouse drag).
pub(crate) const DEBOUNCE_SECS: f64 = 0.10;

/// Observed selection state of the currently focused `TextEdit`, if any.
#[derive(Clone, Copy, Debug)]
pub(crate) enum FocusedEdit<'a> {
    /// No tracked `TextEdit` currently has focus (e.g. reading mode, modal transition, secret field).
    None,
    /// A tracked `TextEdit` is focused with a collapsed caret (or Vim Normal block cursor).
    /// Only collapsing the same `field_id` clears `last_sig`, so focus moving temporarily to a
    /// modal or another control does not re-publish an unchanged editor selection on return.
    Collapsed(u16),
    /// A tracked, non-secure `TextEdit` is focused with a non-empty selection.
    Selected(EditSel<'a>),
}

impl<'a> FocusedEdit<'a> {
    /// Inspects a tracked `TextEdit`, returning `None` if it is not focused, `Collapsed` if it is
    /// focused without a publishable selection, or `Selected` for a non-empty non-secure selection.
    pub(crate) fn from_edit(field_id: u16, edit: &'a rune::TextEdit) -> Option<Self> {
        if !edit.focused {
            return None;
        }
        if edit.is_secure() || edit.anchor == edit.focus {
            return Some(Self::Collapsed(field_id));
        }
        let text = edit.selected();
        if text.is_empty() {
            return Some(Self::Collapsed(field_id));
        }
        Some(Self::Selected(EditSel {
            field_id,
            anchor: edit.anchor,
            focus: edit.focus,
            text_len: edit.text.len(),
            text,
        }))
    }

    pub(crate) fn selection(self) -> Option<EditSel<'a>> {
        match self {
            Self::Selected(sel) => Some(sel),
            Self::None | Self::Collapsed(_) => None,
        }
    }
}

/// A non-empty selection currently active in a focused, non-secure `TextEdit`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct EditSel<'a> {
    pub(crate) field_id: u16,
    pub(crate) anchor: usize,
    pub(crate) focus: usize,
    pub(crate) text_len: usize,
    pub(crate) text: &'a str,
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
enum Pending {
    /// Observed in `view()`; `poll()` must stamp `clock + DEBOUNCE_SECS` and schedule `tx.wake_at`.
    NeedsDeadline,
    /// Waiting until `clock >= due` before publishing.
    Due(f64),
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
    /// Signature of the last observed/published selection. Kept across temporary modal overlays
    /// (like `Prompt::Link` or Find) so closing the overlay does not re-publish an unchanged editor
    /// selection over another app's `PRIMARY`.
    last_sig: Option<EditSig>,
    pending: Option<Pending>,
}

impl Tracker {
    fn clear_on_no_selection(&mut self, collapsed_field: Option<u16>) {
        // Clear `last_sig` whenever an unpublished pending selection is dropped (so returning to
        // the editor still publishes it) OR when the user actually collapses the selection in the
        // same field. Losing focus temporarily after a selection already published preserves
        // `last_sig` so closing a modal does not re-publish the old selection.
        let unpublished = self.pending.take().is_some();
        if unpublished
            || collapsed_field.is_some_and(|id| self.last_sig.is_some_and(|sig| sig.field_id == id))
        {
            self.last_sig = None;
        }
    }

    /// Marks an auto-seeded selection (e.g. Rename or Edit Link opening with preselected text) as
    /// already seen so it does not overwrite `PRIMARY` before the user can middle-click paste.
    fn mark_seeded(&mut self, state: FocusedEdit<'_>) {
        if let FocusedEdit::Selected(sel) = state
            && !sel.text.is_empty()
        {
            self.last_sig = Some(EditSig::of(sel));
            self.pending = None;
        }
    }

    /// Observes the active selection in `view()`. Returns `true` when a new selection appeared
    /// and a wake should be requested so `poll()` arms the debounce deadline.
    fn observe_in_view(&mut self, state: FocusedEdit<'_>) -> bool {
        let sel = match state {
            FocusedEdit::Selected(sel) if !sel.text.is_empty() => sel,
            FocusedEdit::Collapsed(id) => {
                self.clear_on_no_selection(Some(id));
                return false;
            }
            FocusedEdit::None | FocusedEdit::Selected(_) => {
                self.clear_on_no_selection(None);
                return false;
            }
        };
        let sig = EditSig::of(sel);
        if self.last_sig == Some(sig) {
            return false;
        }
        self.last_sig = Some(sig);
        self.pending = Some(Pending::NeedsDeadline);
        true
    }

    /// Advances the UI-thread debounce state in `poll()`.
    fn poll(&mut self, state: FocusedEdit<'_>, clock: f64) -> PollAction {
        let sel = match state {
            FocusedEdit::Selected(sel) if !sel.text.is_empty() => sel,
            FocusedEdit::Collapsed(id) => {
                self.clear_on_no_selection(Some(id));
                return PollAction::None;
            }
            FocusedEdit::None | FocusedEdit::Selected(_) => {
                self.clear_on_no_selection(None);
                return PollAction::None;
            }
        };
        let sig = EditSig::of(sel);
        if self.last_sig != Some(sig) {
            let at = clock + DEBOUNCE_SECS;
            self.last_sig = Some(sig);
            self.pending = Some(Pending::Due(at));
            return PollAction::WakeAt(at);
        }
        match self.pending {
            None => PollAction::None,
            Some(Pending::NeedsDeadline) => {
                let at = clock + DEBOUNCE_SECS;
                self.pending = Some(Pending::Due(at));
                PollAction::WakeAt(at)
            }
            Some(Pending::Due(at)) if clock >= at => {
                self.pending = None;
                PollAction::PublishNow
            }
            Some(Pending::Due(_)) => PollAction::None,
        }
    }

    /// Flushes a pending selection on window blur without clearing `PRIMARY`.
    fn on_blur(&mut self, state: FocusedEdit<'_>) -> bool {
        let Some(sel) = state.selection().filter(|s| !s.text.is_empty()) else {
            self.clear_on_no_selection(None);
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
static PRIMARY_WARNED: AtomicBool = AtomicBool::new(false);

#[cfg(all(target_os = "linux", not(test)))]
fn warn_once(err: &arboard::Error) {
    if !PRIMARY_WARNED.swap(true, Ordering::Relaxed) {
        eprintln!("lattice-rune: Linux PRIMARY selection write failed: {err}");
    }
}

#[cfg(all(target_os = "linux", not(test)))]
fn write_linux_primary(board: &mut Option<arboard::Clipboard>, text: &str) {
    use arboard::{LinuxClipboardKind, SetExtLinux};
    if text.is_empty() {
        return;
    }
    if board.is_none() {
        match arboard::Clipboard::new() {
            Ok(cb) => *board = Some(cb),
            Err(err) => {
                warn_once(&err);
                return;
            }
        }
    }
    let Some(cb) = board.as_mut() else {
        return;
    };
    if cb.set().clipboard(LinuxClipboardKind::Primary).text(text).is_err() {
        // Re-open once in case the compositor or X11 display connection reset.
        match arboard::Clipboard::new() {
            Ok(mut cb) => {
                if let Err(err) = cb.set().clipboard(LinuxClipboardKind::Primary).text(text) {
                    warn_once(&err);
                }
                *board = Some(cb);
            }
            Err(err) => {
                *board = None;
                warn_once(&err);
            }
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
    pub(crate) fn observe_edit(&self, state: FocusedEdit<'_>, waker: Option<&rune::Waker>) {
        if self.tracker.borrow_mut().observe_in_view(state)
            && let Some(wake) = waker
        {
            wake();
        }
    }

    /// Advances the UI-thread debounce timer from `poll()` and publishes once the selection settles.
    pub(crate) fn poll(&self, state: FocusedEdit<'_>, clock: f64, tx: &mut rune::Tx) {
        match self.tracker.borrow_mut().poll(state, clock) {
            PollAction::None => {}
            PollAction::WakeAt(at) => tx.wake_at(at),
            PollAction::PublishNow => {
                if let Some(sel) = state.selection().filter(|s| !s.text.is_empty()) {
                    self.publish(sel.text.to_owned());
                }
            }
        }
    }

    /// Marks a programmatically preselected prompt field as already seen so opening the prompt
    /// does not overwrite `PRIMARY` before the user can middle-click paste into it.
    pub(crate) fn mark_seeded(&self, state: FocusedEdit<'_>) {
        self.tracker.borrow_mut().mark_seeded(state);
    }

    /// Flushes a pending selection when the window loses focus without clearing `PRIMARY`.
    pub(crate) fn on_window_blur(&self, state: FocusedEdit<'_>) {
        if self.tracker.borrow_mut().on_blur(state)
            && let Some(sel) = state.selection().filter(|s| !s.text.is_empty())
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

    fn sel(field_id: u16, anchor: usize, focus: usize, text: &str) -> FocusedEdit<'_> {
        FocusedEdit::Selected(EditSel {
            field_id,
            anchor,
            focus,
            text_len: text.len().max(anchor.max(focus)),
            text,
        })
    }

    #[test]
    fn tracker_debounces_burst_and_publishes_once_on_ui_clock() {
        let mut t = Tracker::default();
        assert!(!t.observe_in_view(FocusedEdit::None));
        assert_eq!(t.poll(FocusedEdit::None, 1.00), PollAction::None);

        // Rapid Shift+Right burst in view() + poll() slides the 100 ms deadline without publishing.
        assert!(t.observe_in_view(sel(1, 0, 1, "h")));
        assert_eq!(
            t.poll(sel(1, 0, 1, "h"), 1.00),
            PollAction::WakeAt(1.00 + DEBOUNCE_SECS)
        );
        // Unchanged frame in view() requests no wake and poll() before deadline does nothing.
        assert!(!t.observe_in_view(sel(1, 0, 1, "h")));
        assert_eq!(t.poll(sel(1, 0, 1, "h"), 1.05), PollAction::None);

        // Extending the selection resets the deadline without publishing the intermediate text.
        assert!(t.observe_in_view(sel(1, 0, 5, "hello")));
        let deadline = 1.08 + DEBOUNCE_SECS;
        assert_eq!(t.poll(sel(1, 0, 5, "hello"), 1.08), PollAction::WakeAt(deadline));
        assert_eq!(t.poll(sel(1, 0, 5, "hello"), 1.15), PollAction::None);

        // Once the clock reaches the deadline, it publishes exactly once.
        assert_eq!(t.poll(sel(1, 0, 5, "hello"), deadline), PollAction::PublishNow);
        // Subsequent polls with the same untouched selection stay silent.
        assert_eq!(t.poll(sel(1, 0, 5, "hello"), 1.50), PollAction::None);

        // Collapsing the selection in the same field clears last_sig; re-selecting publishes again.
        assert_eq!(t.poll(FocusedEdit::Collapsed(1), 1.60), PollAction::None);
        let second_deadline = 1.70 + DEBOUNCE_SECS;
        assert_eq!(t.poll(sel(1, 0, 5, "hello"), 1.70), PollAction::WakeAt(second_deadline));
        assert_eq!(t.poll(sel(1, 0, 5, "hello"), second_deadline), PollAction::PublishNow);
    }

    #[test]
    fn tracker_does_not_republish_old_selection_after_focus_leaves_and_returns() {
        let mut t = Tracker::default();
        let d = 1.00 + DEBOUNCE_SECS;
        assert_eq!(t.poll(sel(1, 0, 5, "hello"), 1.00), PollAction::WakeAt(d));
        assert_eq!(t.poll(sel(1, 0, 5, "hello"), d), PollAction::PublishNow);

        // Focus moves to a modal prompt (field 2, collapsed), then through an unfocused transition
        // frame (FocusedEdit::None) as the modal closes.
        assert!(!t.observe_in_view(FocusedEdit::Collapsed(2)));
        assert_eq!(t.poll(FocusedEdit::Collapsed(2), 1.50), PollAction::None);
        assert!(!t.observe_in_view(FocusedEdit::None));
        assert_eq!(t.poll(FocusedEdit::None, 1.55), PollAction::None);

        // Focus returns to field 1 with the unchanged selection: must NOT re-publish.
        assert!(!t.observe_in_view(sel(1, 0, 5, "hello")));
        assert_eq!(t.poll(sel(1, 0, 5, "hello"), 1.60), PollAction::None);
        assert_eq!(t.poll(sel(1, 0, 5, "hello"), 2.00), PollAction::None);

        // Selecting something new in field 2 publishes normally.
        let d2 = 2.10 + DEBOUNCE_SECS;
        assert_eq!(t.poll(sel(2, 0, 4, "link"), 2.10), PollAction::WakeAt(d2));
        assert_eq!(t.poll(sel(2, 0, 4, "link"), d2), PollAction::PublishNow);
    }

    #[test]
    fn tracker_republishes_if_interrupted_before_debounce_deadline() {
        let mut t = Tracker::default();
        // Start selecting in field 1, but focus moves to field 2 before the 100 ms deadline fires.
        assert_eq!(t.poll(sel(1, 0, 5, "hello"), 1.00), PollAction::WakeAt(1.00 + DEBOUNCE_SECS));
        assert_eq!(t.poll(FocusedEdit::Collapsed(2), 1.04), PollAction::None);

        // Returning to field 1 with the still-unpublished selection must schedule and publish it.
        let d = 1.20 + DEBOUNCE_SECS;
        assert_eq!(t.poll(sel(1, 0, 5, "hello"), 1.20), PollAction::WakeAt(d));
        assert_eq!(t.poll(sel(1, 0, 5, "hello"), d), PollAction::PublishNow);
    }

    #[test]
    fn tracker_mark_seeded_skips_auto_selected_prompt_text() {
        let mut t = Tracker::default();
        let seeded = sel(1, 0, 5, "today");
        t.mark_seeded(seeded);
        assert!(!t.observe_in_view(seeded));
        assert_eq!(t.poll(seeded, 1.00), PollAction::None);
        assert_eq!(t.poll(seeded, 1.50), PollAction::None);

        // User selecting a different span in the prompt still publishes normally.
        let changed = sel(1, 0, 3, "tod");
        let d = 1.60 + DEBOUNCE_SECS;
        assert_eq!(t.poll(changed, 1.60), PollAction::WakeAt(d));
        assert_eq!(t.poll(changed, d), PollAction::PublishNow);
    }

    #[test]
    fn tracker_cancels_pending_when_selection_collapses_before_deadline() {
        let mut t = Tracker::default();
        assert_eq!(
            t.poll(sel(1, 0, 4, "word"), 2.00),
            PollAction::WakeAt(2.00 + DEBOUNCE_SECS)
        );
        assert_eq!(t.poll(FocusedEdit::Collapsed(1), 2.05), PollAction::None);
        assert_eq!(t.poll(FocusedEdit::Collapsed(1), 2.20), PollAction::None);
    }

    #[test]
    fn tracker_flushes_pending_on_window_blur_without_republishing_after() {
        let mut t = Tracker::default();
        assert!(t.observe_in_view(sel(1, 0, 4, "note")));
        assert!(t.on_blur(sel(1, 0, 4, "note")));
        // After flushing on blur, polling the same selection does not publish a duplicate.
        assert_eq!(t.poll(sel(1, 0, 4, "note"), 1.50), PollAction::None);
        // Blurring again with no new selection does not republish.
        assert!(!t.on_blur(sel(1, 0, 4, "note")));
        // Blurring with no selection never clears PRIMARY.
        assert!(!t.on_blur(FocusedEdit::None));
    }

    #[test]
    fn focused_edit_skips_unfocused_collapsed_and_secure_fields() {
        let mut plain = rune::TextEdit::new("secret words");
        plain.set_selection(0, 6);
        assert!(FocusedEdit::from_edit(1, &plain).is_none(), "unfocused field must not match");

        plain.focused = true;
        assert_eq!(
            FocusedEdit::from_edit(1, &plain).and_then(FocusedEdit::selection).map(|s| s.text),
            Some("secret")
        );

        plain.set_caret(3);
        assert!(matches!(FocusedEdit::from_edit(1, &plain), Some(FocusedEdit::Collapsed(1))));

        let mut sec = rune::TextEdit::new("password123").secure();
        sec.focused = true;
        sec.set_selection(0, 8);
        assert!(
            FocusedEdit::from_edit(2, &sec).and_then(FocusedEdit::selection).is_none(),
            "secure field must never publish"
        );
    }

    #[test]
    fn hash_sample_handles_large_selections_and_detects_middle_changes() {
        let a = "a".repeat(10_000);
        let mut b = a.clone();
        b.replace_range(5000..5001, "Z");
        assert_ne!(hash_sample(&a), hash_sample(&b));
    }
}

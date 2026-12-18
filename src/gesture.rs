//! One-click parameter changes (buttons, switches, presets) that hosts take.
//!
//! nih-plug only writes a value straight into the plugin while the host is not processing
//! audio; while it is, it waits for the host to send the value back in the audio callback.
//! Cubase sent back knob drags (their edit stays open over many frames) but not edits that
//! began and ended in the same moment, so buttons and presets changed nothing there
//! (alias#11, 2026-12-13). Here an edit stays open for a short while like a knob turn, the
//! value is sent once more, and only then is the edit closed.
use nih_plug::prelude::*;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How long a one-click edit stays open.
const HOLD: Duration = Duration::from_millis(50);

struct Open {
    /// Which plugin instance's editor opened it (the GuiContext's address).
    context: usize,
    param: ParamPtr,
    normalized: f32,
    since: Instant,
}

// SAFETY: ParamPtr points into the plugin's parameters, which outlive the editor; it is only
// used on the editor's thread, through that editor's own GuiContext.
unsafe impl Send for Open {}

static OPEN: Mutex<Vec<Open>> = Mutex::new(Vec::new());

fn context_of(setter: &ParamSetter) -> usize {
    setter.raw_context as *const dyn GuiContext as *const () as usize
}

/// Sets `p` to `v` as one edit that closes a little later (see [`finish`]).
pub fn set<P: Param>(setter: &ParamSetter, p: &P, v: P::Plain) {
    set_normalized(setter, p, p.preview_normalized(v));
}

fn set_normalized<P: Param>(setter: &ParamSetter, p: &P, normalized: f32) {
    let context = context_of(setter);
    let param = p.as_ptr();
    let mut open = OPEN.lock().unwrap_or_else(|e| e.into_inner());
    // An edit of this parameter still open: keep it open, only the value changes.
    let already = open.iter().position(|o| o.context == context && o.param == param);
    if already.is_none() {
        setter.begin_set_parameter(p);
    }
    setter.set_parameter_normalized(p, normalized);
    match already {
        Some(i) => {
            open[i].normalized = normalized;
            open[i].since = Instant::now();
        }
        None => open.push(Open { context, param, normalized, since: Instant::now() }),
    }
}

/// Like [`set`], but does nothing when `p` already holds `v` and no edit of it is open, so a
/// preset only sends the host the values that change (a preset touches ~120 parameters, most
/// of them unchanged; each edit costs the host an undo step, automation and a redraw).
pub fn set_if_changed<P: Param>(setter: &ParamSetter, p: &P, v: P::Plain) {
    let normalized = p.preview_normalized(v);
    if p.unmodulated_normalized_value() == normalized {
        let context = context_of(setter);
        let param = p.as_ptr();
        let open = OPEN.lock().unwrap_or_else(|e| e.into_inner());
        // An open edit may still be on its way to the host with another value: send this one.
        if !open.iter().any(|o| o.context == context && o.param == param) {
            return;
        }
    }
    set_normalized(setter, p, normalized);
}

static EDITS: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

/// Tells the host the project changed after an edit that isn't a knob (see `AliasParams::edits`).
pub fn mark_edit(setter: &ParamSetter, p: &crate::AliasParams) {
    use std::sync::atomic::Ordering;
    // Counted here too: while an edit is still open the host may not have sent the last value back.
    let next = (EDITS.load(Ordering::Relaxed).max(p.edits.value()) + 1) % 1_000_000;
    EDITS.store(next, Ordering::Relaxed);
    set(setter, &p.edits, next);
}

/// Call once per editor frame: closes the edits of this editor that have been open long
/// enough, sending their value once more first.
pub fn finish(setter: &ParamSetter) {
    let context = context_of(setter);
    let mut open = OPEN.lock().unwrap_or_else(|e| e.into_inner());
    open.retain(|o| {
        if o.context != context || o.since.elapsed() < HOLD {
            return true;
        }
        // SAFETY: the pointer came from this editor's own parameters (see `Open`).
        unsafe {
            setter.raw_context.raw_set_parameter_normalized(o.param, o.normalized);
            setter.raw_context.raw_end_set_parameter(o.param);
        }
        false
    });
}

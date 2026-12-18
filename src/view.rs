//! What the editor shows, written by the audio thread once a block with relaxed atomics:
//! the newest voice's pitch, its virtual rate and level, how many voices play, and whether
//! an MTS-ESP master is there.

use crate::engine::Shown;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

#[derive(Default)]
pub struct View {
    pitch: AtomicU32,
    rate: AtomicU32,
    level: AtomicU32,
    voices: AtomicUsize,
    mts: AtomicBool,
    /// The MOD sources now (for the cards' playheads).
    sources: [AtomicU32; crate::modulation::SOURCES],
}

impl View {
    /// Audio thread.
    pub fn publish(&self, shown: Shown, voices: usize, mts: bool) {
        self.pitch.store(shown.pitch.to_bits(), Ordering::Relaxed);
        self.rate.store(shown.rate.to_bits(), Ordering::Relaxed);
        self.level.store(shown.level.to_bits(), Ordering::Relaxed);
        self.voices.store(voices, Ordering::Relaxed);
        self.mts.store(mts, Ordering::Relaxed);
    }

    /// Audio thread.
    pub fn publish_mod(&self, now: &[f32; crate::modulation::SOURCES]) {
        for (a, v) in self.sources.iter().zip(now) {
            a.store(v.to_bits(), Ordering::Relaxed);
        }
    }

    /// Editor.
    pub fn sources(&self) -> [f32; crate::modulation::SOURCES] {
        std::array::from_fn(|i| f32::from_bits(self.sources[i].load(Ordering::Relaxed)))
    }

    /// Editor.
    pub fn shown(&self) -> Shown {
        Shown {
            pitch: f32::from_bits(self.pitch.load(Ordering::Relaxed)),
            rate: f32::from_bits(self.rate.load(Ordering::Relaxed)),
            level: f32::from_bits(self.level.load(Ordering::Relaxed)),
        }
    }

    pub fn voices(&self) -> usize {
        self.voices.load(Ordering::Relaxed)
    }

    pub fn mts(&self) -> bool {
        self.mts.load(Ordering::Relaxed)
    }
}

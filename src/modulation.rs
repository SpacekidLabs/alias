//! The MOD tab (NAPKIN "ALIAS · MOD tab" round 1: A Cards, P1 "+ target" menu, sources b):
//! eight sources, any of which can move any knob on the SYNTH tab or in the FX rack.
//!
//! 1 LFO, 2 ENV, 3 STEPS, 4 RANDOM, and what you play: 5 VELOCITY, 6 KEY, 7 WHEEL, 8 PRESSURE.
//! They are shared by all the notes (not per voice): ENV starts again on every new note,
//! RANDOM at NOTE takes a new value on every note, VELOCITY and KEY are the newest note's.
//! LFO, STEPS, RANDOM and KEY go both ways (−1..1); the rest go 0..1. A route adds amount ×
//! source to the knob's own position (as a share of its whole travel), every 32 samples.

use crate::fx::{KNOBS, N as FX_N, SPECS};

pub const SOURCES: usize = 8;
pub const NAMES: [&str; SOURCES] = ["LFO", "ENV", "STEPS", "RANDOM", "VELOCITY", "KEY", "WHEEL", "PRESSURE"];
/// Sources shown as the four big cards; the rest sit in the slim row under them.
pub const CARDS: usize = 4;
pub const STEPS: usize = 16;
/// Routes in all (3 a card, 2 a slim row = 20).
pub const ROUTES: usize = 20;
pub const fn max_targets(src: usize) -> usize {
    if src < CARDS { 3 } else { 2 }
}

/// Note lengths for the timed sources, in beats.
/// Synced rates, slow to fast (beats per cycle).
pub const RATES: [(&str, f64); 8] =
    [("8 BARS", 32.), ("4 BARS", 16.), ("2 BARS", 8.), ("1 BAR", 4.), ("1/2", 2.), ("1/4", 1.), ("1/8", 0.5), ("1/16", 0.25)];
pub const SHAPES: [&str; 4] = ["SINE", "TRI", "SAW", "SQUARE"];
pub const DEFAULT_STEPS: [f32; STEPS] = [0.8, 0.2, 0.55, 0.35, 0.9, 0.1, 0.6, 0.45, 0.7, 0.3, 0.85, 0.15, 0.5, 0.65, 0.25, 0.95];

// ── Targets ─────────────────────────────────────────────────
/// The synth's knobs a route can move, in menu order, with their group.
pub const SYNTH_TARGETS: [(&str, &str); 18] = [
    ("RATE", "RATE Hz"),
    ("RATE", "RATIO"),
    ("RATE", "ENV"),
    ("RATE", "ENV DECAY"),
    ("RATE", "LFO RATE"),
    ("RATE", "LFO DEPTH"),
    ("RATE", "VELOCITY"),
    ("RATE", "WHEEL"),
    ("TONE", "TILT"),
    ("TONE", "SPREAD"),
    ("TONE", "CUTOFF"),
    ("TONE", "RESO"),
    ("PLAY", "ATTACK"),
    ("PLAY", "DECAY"),
    ("PLAY", "SUSTAIN"),
    ("PLAY", "RELEASE"),
    ("PLAY", "GLIDE"),
    ("PLAY", "OUTPUT"),
];
pub const SYNTH_N: usize = SYNTH_TARGETS.len();
pub const OUTPUT_TARGET: usize = SYNTH_N - 1;
/// Per effect: its four knobs and MIX.
pub const FX_PER: usize = KNOBS + 1;
pub const TARGETS: usize = SYNTH_N + FX_N * FX_PER;

/// The target for effect `fx`'s knob `j` (KNOBS = MIX).
pub const fn fx_target(fx: usize, j: usize) -> usize {
    SYNTH_N + fx * FX_PER + j
}

/// The effect and knob behind a target (None for the synth's).
pub fn target_fx(t: usize) -> Option<(usize, usize)> {
    (t >= SYNTH_N && t < TARGETS).then(|| ((t - SYNTH_N) / FX_PER, (t - SYNTH_N) % FX_PER))
}

/// A target's name for lists: "TONE · CUTOFF", "DELAY · TIME".
pub fn target_name(t: usize) -> String {
    match target_fx(t) {
        Some((fx, j)) => format!("{} · {}", SPECS[fx].name, if j < KNOBS { SPECS[fx].knobs[j].name } else { "MIX" }),
        None => {
            let (g, n) = SYNTH_TARGETS[t.min(SYNTH_N - 1)];
            format!("{g} · {n}")
        }
    }
}

// ── Sources ─────────────────────────────────────────────────
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub lfo_rate: usize,
    pub lfo_shape: usize,
    /// Seconds.
    pub env_attack: f32,
    pub env_decay: f32,
    /// 0..1.
    pub env_sustain: f32,
    pub steps_rate: usize,
    pub steps: [f32; STEPS],
    /// 0 = a new value every note, 1.. = RATES[n − 1].
    pub rnd_rate: usize,
    /// 0 = jumps .. 1 = glides all the way.
    pub rnd_smooth: f32,
}

/// One cycle of an LFO shape at phase 0..1, −1..1.
pub fn shape(s: usize, ph: f64) -> f32 {
    let ph = ph.rem_euclid(1.) as f32;
    match s {
        0 => (std::f32::consts::TAU * ph).sin(),
        1 => 1. - 4. * (ph - 0.5).abs(),
        2 => 2. * ph - 1.,
        _ => {
            if ph < 0.5 {
                1.
            } else {
                -1.
            }
        }
    }
}

/// The same random value for the same number everywhere (window and audio agree).
pub fn hashed(n: i64) -> f32 {
    let mut x = (n as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03;
    x ^= x >> 29;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 32;
    (x >> 40) as f32 / (1u64 << 24) as f32 * 2. - 1.
}

/// The sources' state in the audio thread.
pub struct Sources {
    sr: f32,
    /// Each source now.
    pub now: [f32; SOURCES],
    /// Our own beat when the host is not playing.
    own_beat: f64,
    env: f32,
    env_stage: u8, // 0 idle/release, 1 attack, 2 decay/sustain
    held: u32,
    notes: i64,
    rnd: f32,
    rnd_to: f32,
    pub velocity: f32,
    pub key: f32,
    pub wheel: f32,
    pub pressure: f32,
}

impl Sources {
    pub fn new(sr: f32) -> Self {
        Self { sr, now: [0.; SOURCES], own_beat: 0., env: 0., env_stage: 0, held: 0, notes: 0, rnd: 0., rnd_to: 0., velocity: 0., key: 0., wheel: 0., pressure: 0. }
    }

    pub fn reset(&mut self) {
        let sr = self.sr;
        *self = Self::new(sr);
    }

    pub fn note_on(&mut self, note: u8, velocity: f32) {
        self.held += 1;
        self.notes += 1;
        self.env_stage = 1;
        self.velocity = velocity.clamp(0., 1.);
        // C4 in the middle, five octaves each way.
        self.key = ((note as f32 - 60.) / 60.).clamp(-1., 1.);
        self.rnd_to = hashed(self.notes * 7919 + note as i64);
    }

    pub fn note_off(&mut self) {
        self.held = self.held.saturating_sub(1);
        if self.held == 0 {
            self.env_stage = 0;
        }
    }

    pub fn all_off(&mut self) {
        self.held = 0;
        self.env_stage = 0;
    }

    /// The beat the timed sources follow: the host's while it plays, else our own.
    pub fn beat(&mut self, host: Option<f64>, tempo: f64, n: usize) -> f64 {
        let b = host.unwrap_or(self.own_beat);
        self.own_beat = b + n as f64 * tempo / 60. / self.sr as f64;
        b
    }

    /// Moves the sources on by `n` samples at `beat`.
    pub fn update(&mut self, s: &Settings, beat: f64, n: usize) {
        let dt = n as f32 / self.sr;
        // ENV: attack to 1, decay to sustain while a key is held, decay to 0 after.
        match self.env_stage {
            1 => {
                self.env += dt / s.env_attack.max(0.0005);
                if self.env >= 1. {
                    self.env = 1.;
                    self.env_stage = 2;
                }
            }
            2 => self.env += (s.env_sustain - self.env) * (1. - (-dt / (s.env_decay.max(0.001) / 4.)).exp()),
            _ => self.env += (0. - self.env) * (1. - (-dt / (s.env_decay.max(0.001) / 4.)).exp()),
        }
        let lfo = shape(s.lfo_shape, beat / RATES[s.lfo_rate.min(RATES.len() - 1)].1);
        let sb = beat / RATES[s.steps_rate.min(RATES.len() - 1)].1;
        let steps = s.steps[(sb.floor().rem_euclid(STEPS as f64)) as usize] * 2. - 1.;
        if s.rnd_rate > 0 {
            let rb = beat / RATES[(s.rnd_rate - 1).min(RATES.len() - 1)].1;
            self.rnd_to = hashed(rb.floor() as i64);
        }
        // Smooth: how far it glides in one block (0 = jumps).
        let glide = s.rnd_smooth.clamp(0., 1.);
        let k = if glide <= 0.001 { 1. } else { 1. - (-dt / (0.25 * glide * glide + 0.001)).exp() };
        self.rnd += (self.rnd_to - self.rnd) * k;
        self.now = [lfo, self.env, steps, self.rnd, self.velocity, self.key, self.wheel, self.pressure];
    }
}

/// A route as the audio thread reads it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Route {
    /// 0 = empty, 1..=8 = source.
    pub src: u8,
    pub dst: u16,
    /// −100..100.
    pub amt: f32,
}

/// How far each target is moved now (a share of its travel).
pub fn amounts(routes: &[Route], now: &[f32; SOURCES]) -> [f32; TARGETS] {
    let mut m = [0f32; TARGETS];
    for r in routes {
        if r.src == 0 || r.src as usize > SOURCES || r.dst as usize >= TARGETS {
            continue;
        }
        m[r.dst as usize] += r.amt / 100. * now[r.src as usize - 1];
    }
    m
}

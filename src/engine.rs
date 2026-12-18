//! ALIAS's sound: a saw whose harmonics fold back at a virtual sample rate that moves (alias#1).
//!
//! Every voice plays the harmonics k·f of its note (k = 1…40, level 1/k^tilt). A real sampler
//! running at a low rate would fold each one back into 0…rate/2; here that is done on purpose,
//! one harmonic at a time: `x = k·f mod rate`, and `x > rate/2` becomes `rate − x`. So as the
//! rate moves (or the note glides) the harmonics slide, bounce off 0 and rate/2 and cross each
//! other. Each harmonic is its own sine with its own phase, so the folding never clicks, and
//! the virtual rate is kept at or below the real one, so nothing aliases for real on top.
//!
//! The rate is set in Hz (Fixed: every note folds differently) or as a ratio of the note
//! (Tracked: the same colour on every key), then moved in octaves by a per-note envelope, an
//! LFO, velocity and the mod wheel. After the voices: a stereo low-pass and a DC blocker.

use crate::tuning::MtsClient;
use std::f32::consts::PI;

pub const HARMONICS: usize = 40;
pub const VOICES: usize = 8;
/// Control rate: rates and folds are worked out every this many samples, and the
/// harmonics' frequencies glide in straight lines in between.
const BLOCK: usize = 16;
/// Level of one voice at full velocity, before Output.
const VOICE_GAIN: f32 = 0.45;
/// The lowest virtual rate (below it every harmonic sits under 20 Hz).
pub const MIN_RATE: f32 = 40.0;
/// Held keys remembered in Mono and Legato.
const HELD: usize = 16;

/// Harmonics worked on at once (8 = two NEON/SSE registers, one AVX register).
const LANES: usize = 8;
const CHUNKS: usize = HARMONICS.div_ceil(LANES);

/// One voice's sounding harmonics for one block, packed into SIMD lanes.
#[derive(Default)]
struct Lanes {
    k: [[usize; LANES]; CHUNKS],
    ph: [[f32; LANES]; CHUNKS],
    inc: [[f32; LANES]; CHUNKS],
    step: [[f32; LANES]; CHUNKS],
    al: [[f32; LANES]; CHUNKS],
    ar: [[f32; LANES]; CHUNKS],
}

/// A phase moved `n` samples with the same glide the sounding harmonics take (in one step:
/// n·inc + step·n(n+1)/2), so a silent harmonic costs no sine and no loop.
#[inline]
fn advance(ph: f32, inc: f32, step: f32, n: usize) -> f32 {
    let nf = n as f32;
    (ph + nf * inc + step * nf * (nf + 1.0) * 0.5).rem_euclid(1.0)
}

/// Where harmonic frequency `hz` lands at virtual sample rate `rate`: folded into 0…rate/2.
pub fn fold(hz: f32, rate: f32) -> f32 {
    let x = hz.rem_euclid(rate);
    if x > rate * 0.5 {
        rate - x
    } else {
        x
    }
}

/// The osc's waves (NAPKIN "ALIAS · Osc waves" round 1, set c). Each is a recipe of the 40
/// harmonics, so it still folds like ALIAS: fewer harmonics, fewer moving lines.
pub const WAVES: [&str; 8] = ["SAW", "SQUARE", "TRIANGLE", "PULSE", "ORGAN", "OCTAVES", "HOLLOW", "DRAWN"];
pub const DRAWN: usize = 7;
/// The DRAWN wave until you draw your own (relative levels, 0…1).
pub const DEFAULT_DRAWN: [f32; HARMONICS] = {
    let first = [1.0, 0.2, 0.7, 0.1, 0.55, 0.6, 0.05, 0.4, 0.3, 0.15, 0.5, 0.1, 0.35, 0.2, 0.1, 0.3, 0.05, 0.2, 0.25, 0.1];
    let mut d = [0.0; HARMONICS];
    let mut k = 0;
    while k < HARMONICS {
        d[k] = if k < 20 { first[k] } else if k < 30 { 0.08 } else { 0.0 };
        k += 1;
    }
    d
};

/// Harmonic `k`'s (1…40) level in `wave`, before TILT (SAW = 1/k, as ALIAS always was).
pub fn recipe(wave: usize, k: usize, drawn: &[f32; HARMONICS]) -> f32 {
    let kf = k as f32;
    match wave {
        1 => if k % 2 == 1 { 1.0 / kf } else { 0.0 },
        2 => if k % 2 == 1 { 1.0 / (kf * kf) } else { 0.0 },
        3 => (PI * kf * 0.2).sin().abs() / kf,
        4 => match k { 1 => 1.0, 2 => 0.8, 3 => 0.6, 4 => 0.5, 6 => 0.4, 8 => 0.35, 10 => 0.25, 12 => 0.2, 16 => 0.15, _ => 0.0 },
        5 => if k.is_power_of_two() { 1.0 / kf.sqrt() } else { 0.0 },
        6 => if k % 3 != 0 { 1.0 / kf } else { 0.0 },
        DRAWN => drawn[k - 1].clamp(0.0, 1.0),
        _ => 1.0 / kf,
    }
}

/// Every harmonic's level for a wave and TILT: the recipe times k^(1 − tilt), so TILT tilts any
/// wave the way it always tilted the saw (1/k^tilt).
pub fn wave_levels(wave: usize, tilt: f32, drawn: &[f32; HARMONICS]) -> [f32; HARMONICS] {
    let tilt = tilt.clamp(0.1, 3.0);
    std::array::from_fn(|i| recipe(wave, i + 1, drawn) * ((i + 1) as f32).powf(1.0 - tilt))
}

/// A sine of `p` cycles (0…1), within about 0.1 %.
#[inline]
fn sin01(p: f32) -> f32 {
    // sin(2πp) = −sin(π t), t = 2p − 1 in −1…1; a parabola with one correction step.
    let t = 2.0 * p - 1.0;
    let y = 4.0 * t * (1.0 - t.abs());
    -(0.225 * (y * y.abs() - y) + y)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoiceMode {
    Poly,
    Mono,
    Legato,
}

/// The knobs, as the engine needs them (read once per block).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// Tracked: rate = ratio × note. Fixed: rate in Hz.
    pub tracked: bool,
    pub rate_hz: f32,
    pub ratio: f32,
    /// Octaves the rate starts above (or below) on a note, falling back over `env_decay` s.
    pub env_amt: f32,
    pub env_decay: f32,
    /// LFO speed in Hz (synced speeds come in already worked out) and depth in octaves.
    pub lfo_hz: f32,
    pub lfo_depth: f32,
    /// Octaves added at full velocity / full mod wheel.
    pub vel_amt: f32,
    pub wheel_amt: f32,
    /// Harmonic k's level is 1/k^tilt: 0.3 bright … 2.0 dark.
    pub tilt: f32,
    /// 0…1: harmonics panned apart.
    pub spread: f32,
    /// Index into WAVES, and the levels of the DRAWN wave.
    pub wave: usize,
    pub drawn: [f32; HARMONICS],
    pub cutoff: f32,
    /// 0…1
    pub reso: f32,
    pub attack: f32,
    pub decay: f32,
    pub sustain: f32,
    pub release: f32,
    /// Seconds to slide to a new note (0: jump).
    pub glide: f32,
    pub mode: VoiceMode,
    pub mts: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            tracked: true,
            rate_hz: 4400.0,
            ratio: 13.5,
            env_amt: 0.0,
            env_decay: 0.3,
            lfo_hz: 2.0,
            lfo_depth: 0.0,
            vel_amt: 0.0,
            wheel_amt: 1.0,
            tilt: 0.7,
            spread: 0.4,
            wave: 0,
            drawn: DEFAULT_DRAWN,
            cutoff: 12_000.0,
            reso: 0.1,
            attack: 0.005,
            decay: 0.8,
            sustain: 0.7,
            release: 0.4,
            glide: 0.0,
            mode: VoiceMode::Poly,
            mts: true,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stage {
    Idle,
    Attack,
    Decay,
    Release,
}

#[derive(Clone, Copy)]
struct Voice {
    stage: Stage,
    /// The key is still down.
    held: bool,
    note: u8,
    channel: u8,
    velocity: f32,
    /// Pitch now and where it is gliding to, in Hz.
    pitch: f32,
    target: f32,
    amp: f32,
    /// Attack step per sample (from where the level was).
    attack_step: f32,
    /// The rate envelope: 1 at the note's start, falling to 0.
    env: f32,
    phases: [f32; HARMONICS],
    /// Each harmonic's folded frequency (Hz) at the end of the last block.
    folded: [f32; HARMONICS],
    fresh: bool,
    /// The rate (Hz) at the end of the last block.
    rate: f32,
    age: u64,
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            stage: Stage::Idle,
            held: false,
            note: 0,
            channel: 0,
            velocity: 0.0,
            pitch: 440.0,
            target: 440.0,
            amp: 0.0,
            attack_step: 1.0,
            env: 0.0,
            phases: [0.0; HARMONICS],
            folded: [0.0; HARMONICS],
            fresh: true,
            rate: 4400.0,
            age: 0,
        }
    }
}

impl Voice {
    fn active(&self) -> bool {
        self.stage != Stage::Idle
    }
}

/// Topology-preserving state-variable low-pass, one per channel.
#[derive(Clone, Copy, Default)]
struct Svf {
    ic1: f32,
    ic2: f32,
}

impl Svf {
    #[inline]
    fn lowpass(&mut self, x: f32, g: f32, k: f32) -> f32 {
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = x - self.ic2;
        let v1 = a1 * self.ic1 + a2 * v3;
        let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        v2
    }
}

/// What the corridor shows: the newest sounding voice.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shown {
    pub pitch: f32,
    pub rate: f32,
    pub level: f32,
}

pub struct Engine {
    sr: f32,
    s: Settings,
    voices: [Voice; VOICES],
    mts: Option<MtsClient>,
    /// Mod wheel, 0…1.
    pub wheel: f32,
    /// LFO phase in cycles (the plugin sets it from the host's beats when synced).
    pub lfo_phase: f64,
    last_pitch: Option<f32>,
    held: [(u8, u8, f32); HELD],
    held_len: usize,
    mode: VoiceMode,
    clock: u64,
    level: [f32; HARMONICS],
    norm: f32,
    pans: [(f32, f32); HARMONICS],
    filter: [Svf; 2],
    cutoff: f32,
    dc: [(f32, f32); 2],
    /// Scratch for one block of one voice.
    buf: [[f32; BLOCK]; 2],
    /// Per-lane sums for one block of one voice, before they are added up.
    acc: [[[f32; LANES]; BLOCK]; 2],
    pub shown: Shown,
}

impl Engine {
    pub fn new(sample_rate: f32, mts: Option<MtsClient>) -> Self {
        let mut e = Self {
            sr: sample_rate,
            s: Settings::default(),
            voices: [Voice::default(); VOICES],
            mts,
            wheel: 0.0,
            lfo_phase: 0.0,
            last_pitch: None,
            held: [(0, 0, 0.0); HELD],
            held_len: 0,
            mode: VoiceMode::Poly,
            clock: 0,
            level: [0.0; HARMONICS],
            norm: 1.0,
            pans: [(0.7, 0.7); HARMONICS],
            filter: [Svf::default(); 2],
            cutoff: 12_000.0,
            dc: [(0.0, 0.0); 2],
            buf: [[0.0; BLOCK]; 2],
            acc: [[[0.0; LANES]; BLOCK]; 2],
            shown: Shown::default(),
        };
        e.shape();
        e
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr;
        self.reset();
    }

    pub fn reset(&mut self) {
        self.voices = [Voice::default(); VOICES];
        self.held_len = 0;
        self.last_pitch = None;
        self.filter = [Svf::default(); 2];
        self.dc = [(0.0, 0.0); 2];
        self.cutoff = self.s.cutoff;
    }

    pub fn set(&mut self, s: Settings) {
        let reshape = s.tilt != self.s.tilt || s.spread != self.s.spread || s.wave != self.s.wave || (s.wave == DRAWN && s.drawn != self.s.drawn);
        if s.mode != self.mode {
            // A change of play mode lets every note go and forgets the held keys.
            for v in self.voices.iter_mut().filter(|v| v.active()) {
                v.held = false;
                v.stage = Stage::Release;
            }
            self.held_len = 0;
            self.mode = s.mode;
        }
        self.s = s;
        if reshape {
            self.shape();
        }
    }

    /// Harmonic levels, their loudness normalised, and where each sits in the stereo field.
    fn shape(&mut self) {
        self.level = wave_levels(self.s.wave, self.s.tilt, &self.s.drawn);
        let power: f32 = self.level.iter().map(|a| a * a).sum();
        // About as loud as a plain saw whatever the wave and tilt (silent if nothing is drawn).
        self.norm = if power > 1.0e-9 { 1.0 / power.sqrt() } else { 0.0 };
        let spread = self.s.spread.clamp(0.0, 1.0);
        for k in 0..HARMONICS {
            // The fundamental stays in the middle; the rest fan out by the golden angle.
            let pos = if k == 0 { 0.0 } else { spread * ((k as f32) * 2.399_963).sin() };
            let angle = (pos + 1.0) * PI / 4.0;
            self.pans[k] = (angle.cos(), angle.sin());
        }
    }

    pub fn mts_connected(&mut self) -> bool {
        self.mts.as_mut().is_some_and(|m| m.connected())
    }

    pub fn active(&self) -> usize {
        self.voices.iter().filter(|v| v.active()).count()
    }

    fn pitch_of(&mut self, note: u8, channel: u8) -> Option<f32> {
        let mts = self.s.mts;
        match self.mts.as_mut() {
            Some(m) => m.frequency(note, channel, mts),
            None => Some(crate::tuning::equal_tempered(note)),
        }
    }

    pub fn note_on(&mut self, note: u8, channel: u8, velocity: f32) {
        let Some(pitch) = self.pitch_of(note, channel) else { return };
        let velocity = velocity.clamp(0.0, 1.0);
        if self.mode != VoiceMode::Poly {
            // Newest last, no repeats.
            self.forget(note);
            if self.held_len == HELD {
                self.held.copy_within(1.., 0);
                self.held_len -= 1;
            }
            self.held[self.held_len] = (note, channel, velocity);
            self.held_len += 1;
            let was_held = self.voices[0].active() && self.voices[0].held;
            let slide = self.mode == VoiceMode::Legato && was_held;
            self.play(0, note, channel, velocity, pitch, !slide);
            return;
        }
        // Poly: a free voice, else the oldest let-go one, else the oldest.
        let i = (0..VOICES)
            .find(|&i| !self.voices[i].active())
            .or_else(|| (0..VOICES).filter(|&i| !self.voices[i].held).min_by_key(|&i| self.voices[i].age))
            .unwrap_or_else(|| (0..VOICES).min_by_key(|&i| self.voices[i].age).unwrap_or(0));
        self.play(i, note, channel, velocity, pitch, true);
    }

    /// Starts (or, with `strike` false, slides) voice `i` to a note.
    fn play(&mut self, i: usize, note: u8, channel: u8, velocity: f32, pitch: f32, strike: bool) {
        self.clock += 1;
        let glide = self.s.glide > 0.0005;
        let from = if glide { self.last_pitch } else { None };
        let sr = self.sr;
        let attack = self.s.attack;
        let v = &mut self.voices[i];
        let was_active = v.active();
        v.note = note;
        v.channel = channel;
        v.held = true;
        v.target = pitch;
        v.age = self.clock;
        if strike {
            v.velocity = velocity;
            // A sounding voice glides on from where it is; a new one from the last note.
            v.pitch = if was_active && glide { v.pitch } else { from.unwrap_or(pitch) };
            v.env = 1.0;
            v.stage = Stage::Attack;
            if was_active {
                // From the level it is at, so a stolen or retriggered voice never jumps.
                v.attack_step = (1.0 - v.amp).max(0.0) / (attack * sr).max(1.0);
            } else {
                v.amp = 0.0;
                v.attack_step = 1.0 / (attack * sr).max(1.0);
                v.fresh = true;
            }
        } else if !glide {
            v.pitch = pitch;
        }
        self.last_pitch = Some(pitch);
    }

    fn forget(&mut self, note: u8) {
        if let Some(j) = self.held[..self.held_len].iter().position(|h| h.0 == note) {
            self.held.copy_within(j + 1..self.held_len, j);
            self.held_len -= 1;
        }
    }

    pub fn note_off(&mut self, note: u8) {
        if self.mode != VoiceMode::Poly {
            self.forget(note);
            let v = self.voices[0];
            if !(v.active() && v.held && v.note == note) {
                return;
            }
            if self.held_len > 0 {
                // Back to the newest key still held: Legato slides, Mono plays it again.
                let (n, c, vel) = self.held[self.held_len - 1];
                if let Some(pitch) = self.pitch_of(n, c) {
                    let strike = self.mode == VoiceMode::Mono;
                    self.play(0, n, c, vel, pitch, strike);
                    return;
                }
            }
            self.voices[0].held = false;
            self.voices[0].stage = Stage::Release;
            return;
        }
        for v in self.voices.iter_mut().filter(|v| v.active() && v.held && v.note == note) {
            v.held = false;
            v.stage = Stage::Release;
        }
    }

    /// Every note stops at once (or just `note`).
    pub fn choke(&mut self, note: Option<u8>) {
        for v in self.voices.iter_mut() {
            if note.is_none_or(|n| v.note == n) {
                *v = Voice::default();
            }
        }
        if note.is_none() {
            self.held_len = 0;
        }
    }

    /// Adds the voices into `left` / `right` (which should hold silence), then filters them.
    pub fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        let mut pos = 0;
        while pos < left.len() {
            let n = (left.len() - pos).min(BLOCK);
            self.block(&mut left[pos..pos + n], &mut right[pos..pos + n]);
            pos += n;
        }
    }

    fn block(&mut self, left: &mut [f32], right: &mut [f32]) {
        let n = left.len();
        let sr = self.sr;
        let s = self.s;
        let dt = n as f32 / sr;
        let lfo = (self.lfo_phase as f32 * 2.0 * PI).sin();
        self.lfo_phase = (self.lfo_phase + s.lfo_hz as f64 * dt as f64).fract();
        let glide_k = if s.glide > 0.0005 { (-dt * 3.0 / s.glide).exp() } else { 0.0 };
        let env_k = (-dt * 4.6 / s.env_decay.max(0.001)).exp();
        let decay_k = (-1.0 / (s.decay.max(0.001) * sr / 4.6)).exp();
        let release_k = (-1.0 / (s.release.max(0.001) * sr / 4.6)).exp();
        let shared_mod = s.lfo_depth * lfo + s.wheel_amt * self.wheel;
        let inv_sr = 1.0 / sr;
        let mut newest: Option<(u64, Shown)> = None;

        for vi in 0..VOICES {
            if !self.voices[vi].active() {
                continue;
            }
            let v = &mut self.voices[vi];
            // Glide in octaves (equal steps of pitch per time).
            if glide_k > 0.0 {
                v.pitch = v.target * (v.pitch / v.target).powf(glide_k);
            } else {
                v.pitch = v.target;
            }
            let octaves = s.env_amt * v.env + s.vel_amt * v.velocity + shared_mod;
            v.env *= env_k;
            let base = if s.tracked { s.ratio * v.pitch } else { s.rate_hz };
            let rate = (base * octaves.exp2()).clamp(MIN_RATE, sr);
            v.rate = rate;

            // The harmonics that sound are worked on 8 at a time (one SIMD lane each); the
            // silent ones (level 0 in this wave) only move their phase, so a wave change finds
            // them where they would have been.
            let mut lanes = Lanes::default();
            let mut m = 0;
            for k in 0..HARMONICS {
                let to = fold((k + 1) as f32 * v.pitch, rate);
                let from = if v.fresh { to } else { v.folded[k] };
                v.folded[k] = to;
                // The frequency glides in a line across the block; the phase follows it.
                let inc = from * inv_sr;
                let step = (to - from) * inv_sr / n as f32;
                let a = self.level[k];
                if a == 0.0 {
                    v.phases[k] = advance(v.phases[k], inc, step, n);
                    continue;
                }
                let (gl, gr) = self.pans[k];
                let (c, j) = (m / LANES, m % LANES);
                lanes.k[c][j] = k;
                lanes.ph[c][j] = v.phases[k];
                lanes.inc[c][j] = inc;
                lanes.step[c][j] = step;
                lanes.al[c][j] = a * gl;
                lanes.ar[c][j] = a * gr;
                m += 1;
            }
            let chunks = m.div_ceil(LANES);
            let [acc_l, acc_r] = &mut self.acc;
            for i in 0..n {
                acc_l[i] = [0.0; LANES];
                acc_r[i] = [0.0; LANES];
            }
            for c in 0..chunks {
                let (mut ph, mut inc, step, al, ar) = (lanes.ph[c], lanes.inc[c], lanes.step[c], lanes.al[c], lanes.ar[c]);
                for i in 0..n {
                    let (l, r) = (&mut acc_l[i], &mut acc_r[i]);
                    for j in 0..LANES {
                        inc[j] += step[j];
                        ph[j] += inc[j];
                        if ph[j] >= 1.0 {
                            ph[j] -= 1.0;
                        }
                        let x = sin01(ph[j]);
                        l[j] += x * al[j];
                        r[j] += x * ar[j];
                    }
                }
                let end = (m - c * LANES).min(LANES);
                for j in 0..end {
                    v.phases[lanes.k[c][j]] = ph[j];
                }
            }
            let [b0, b1] = &mut self.buf;
            let (bl, br) = (&mut b0[..n], &mut b1[..n]);
            for i in 0..n {
                bl[i] = acc_l[i].iter().sum();
                br[i] = acc_r[i].iter().sum();
            }
            v.fresh = false;

            // Amplitude envelope, per sample.
            let gain = VOICE_GAIN * self.norm * (0.35 + 0.65 * v.velocity);
            for i in 0..n {
                match v.stage {
                    Stage::Attack => {
                        v.amp += v.attack_step;
                        if v.amp >= 1.0 {
                            v.amp = 1.0;
                            v.stage = Stage::Decay;
                        }
                    }
                    Stage::Decay => {
                        if !v.held && s.sustain > 0.0 {
                            v.stage = Stage::Release;
                        }
                        v.amp = s.sustain + (v.amp - s.sustain) * decay_k;
                        if s.sustain <= 0.0 && v.amp < 1.0e-4 {
                            v.amp = 0.0;
                            v.stage = Stage::Idle;
                        }
                    }
                    Stage::Release => {
                        v.amp *= release_k;
                        if v.amp < 1.0e-4 {
                            v.amp = 0.0;
                            v.stage = Stage::Idle;
                        }
                    }
                    Stage::Idle => v.amp = 0.0,
                }
                let g = v.amp * gain;
                left[i] += bl[i] * g;
                right[i] += br[i] * g;
            }
            if v.stage != Stage::Idle && newest.is_none_or(|(age, _)| v.age > age) {
                newest = Some((v.age, Shown { pitch: v.pitch, rate, level: v.amp }));
            }
        }
        match newest {
            Some((_, shown)) => self.shown = shown,
            None => self.shown.level = 0.0,
        }

        // Low-pass (cutoff glides per block), then a DC blocker: folded harmonics can sit
        // right on 0 Hz.
        let target = s.cutoff.clamp(20.0, sr * 0.45);
        self.cutoff += (target - self.cutoff) * (1.0 - (-dt / 0.01).exp());
        let g = (PI * self.cutoff / sr).tan();
        let k = 2.0 - 1.9 * s.reso.clamp(0.0, 1.0);
        let r = (-2.0 * PI * 18.0 / sr).exp();
        for (ch, buf) in [left, right].into_iter().enumerate() {
            let f = &mut self.filter[ch];
            let (mut x1, mut y1) = self.dc[ch];
            for x in buf.iter_mut() {
                let lp = f.lowpass(*x, g, k);
                let y = lp - x1 + r * y1;
                x1 = lp;
                y1 = y;
                *x = y;
            }
            self.dc[ch] = (x1, y1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fold_mirrors_at_the_walls() {
        assert_eq!(fold(100.0, 1000.0), 100.0);
        assert_eq!(fold(600.0, 1000.0), 400.0);
        assert_eq!(fold(1100.0, 1000.0), 100.0);
        assert_eq!(fold(1900.0, 1000.0), 100.0);
        // Never past rate/2.
        for i in 0..2000 {
            let x = fold(i as f32 * 7.3, 1490.0);
            assert!((0.0..=745.0).contains(&x));
        }
    }

    #[test]
    fn saw_is_what_alias_always_played() {
        for tilt in [0.3, 0.7, 1.0, 2.0] {
            let l = wave_levels(0, tilt, &DEFAULT_DRAWN);
            for (k, a) in l.iter().enumerate() {
                assert!((a - 1.0 / ((k + 1) as f32).powf(tilt)).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn every_wave_sounds() {
        for w in 0..WAVES.len() {
            let mut e = Engine::new(48_000.0, None);
            e.set(Settings { wave: w, mts: false, ..Settings::default() });
            e.note_on(48, 0, 1.0);
            let (l, _) = run(&mut e, 0.2);
            let peak = l.iter().fold(0f32, |m, x| m.max(x.abs()));
            assert!(peak > 0.05 && peak < 2.0, "{} peak {peak}", WAVES[w]);
        }
    }

    #[test]
    fn the_sine_is_close() {
        for i in 0..1000 {
            let p = i as f32 / 1000.0;
            assert!((sin01(p) - (2.0 * PI * p).sin()).abs() < 0.002, "{p}");
        }
    }

    fn run(e: &mut Engine, secs: f32) -> (Vec<f32>, Vec<f32>) {
        let n = (secs * 48_000.0) as usize;
        let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
        for c in (0..n).step_by(128) {
            let end = (c + 128).min(n);
            e.render(&mut l[c..end], &mut r[c..end]);
        }
        (l, r)
    }

    #[test]
    fn a_note_sounds_and_ends() {
        let mut e = Engine::new(48_000.0, None);
        e.note_on(48, 0, 0.8);
        let (l, _) = run(&mut e, 0.5);
        let peak = l.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        assert!(peak > 0.05 && peak < 1.5, "peak {peak}");
        e.note_off(48);
        run(&mut e, 3.0);
        assert_eq!(e.active(), 0);
    }

    #[test]
    fn legato_slides_without_restarting() {
        let mut e = Engine::new(48_000.0, None);
        e.set(Settings { mode: VoiceMode::Legato, glide: 0.1, attack: 0.5, ..Settings::default() });
        e.note_on(48, 0, 0.8);
        run(&mut e, 0.1);
        let before = e.voices[0].amp;
        e.note_on(55, 0, 0.8);
        run(&mut e, 0.01);
        assert!(e.voices[0].amp >= before, "no new attack");
        e.note_off(55);
        assert_eq!(e.voices[0].note, 48, "back to the held key");
        e.note_off(48);
        assert_eq!(e.voices[0].stage, Stage::Release);
    }

    #[test]
    fn nothing_folds_above_the_real_nyquist() {
        let mut e = Engine::new(44_100.0, None);
        e.set(Settings { tracked: false, rate_hz: 20_000.0, env_amt: 4.0, ..Settings::default() });
        e.note_on(100, 0, 1.0);
        run(&mut e, 0.05);
        assert!(e.voices.iter().all(|v| !v.active() || v.rate <= 44_100.0));
        assert!(e.voices[0].folded.iter().all(|&f| f <= 22_050.0));
    }

    #[test]
    fn silence_stays_silent() {
        let mut e = Engine::new(48_000.0, None);
        let (l, r) = run(&mut e, 0.2);
        assert!(l.iter().chain(&r).all(|&x| x == 0.0));
    }
}

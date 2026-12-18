//! ALIAS: a synth made by aliasing on purpose. Its harmonics fold back at a virtual sample
//! rate that moves (VST3 / CLAP / AU). See engine.rs for the sound, editor.rs for the window.

use nih_plug::prelude::*;
use nih_plug_egui::EguiState;
use std::sync::{Arc, RwLock};

mod editor;
mod fx_page;
mod mod_page;
#[allow(dead_code)]
pub mod fx;
mod gesture;
pub mod engine;
pub mod modulation;
pub mod presets;
pub mod tuning;
mod update_check;
pub mod view;

use engine::{Engine, Settings, VoiceMode};
use fx::{Chain, Clock, Setting, KNOBS, N, SPECS};
use presets::{DIVISIONS, FACTORY};

/// The bottom of the OUTPUT knob: silence, not just quiet.
const OUTPUT_FLOOR_DB: f32 = -60.0;

/// OUTPUT in dB as a gain; the bottom of the knob is 0 (silence).
fn output_gain(db: f32) -> f32 {
    if db <= OUTPUT_FLOOR_DB + 0.05 {
        0.0
    } else {
        util::db_to_gain(db)
    }
}

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum RateMode {
    /// The rate in Hz: every note folds differently.
    #[id = "fixed"]
    #[name = "Fixed"]
    Fixed,
    /// The rate as a ratio of the note: the same colour on every key.
    #[id = "tracked"]
    #[name = "Tracked"]
    Tracked,
}

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    #[id = "poly"]
    #[name = "Poly"]
    Poly,
    #[id = "mono"]
    #[name = "Mono"]
    Mono,
    #[id = "legato"]
    #[name = "Legato"]
    Legato,
}

#[derive(Params)]
pub struct AliasParams {
    #[id = "ratemode"]
    pub rate_mode: EnumParam<RateMode>,
    #[id = "ratehz"]
    pub rate_hz: FloatParam,
    #[id = "ratio"]
    pub ratio: FloatParam,
    #[id = "envamt"]
    pub env_amt: FloatParam,
    #[id = "envdecay"]
    pub env_decay: FloatParam,
    #[id = "lforate"]
    pub lfo_rate: FloatParam,
    #[id = "lfosync"]
    pub lfo_sync: BoolParam,
    #[id = "lfodiv"]
    pub lfo_div: IntParam,
    #[id = "lfodepth"]
    pub lfo_depth: FloatParam,
    #[id = "velamt"]
    pub vel_amt: FloatParam,
    #[id = "wheelamt"]
    pub wheel_amt: FloatParam,
    #[id = "tilt"]
    pub tilt: FloatParam,
    #[id = "spread"]
    pub spread: FloatParam,
    /// The osc's wave (engine::WAVES); SAW is what ALIAS always played.
    #[id = "wave"]
    pub wave: IntParam,
    #[id = "cutoff"]
    pub cutoff: FloatParam,
    #[id = "reso"]
    pub reso: FloatParam,
    #[id = "attack"]
    pub attack: FloatParam,
    #[id = "decay"]
    pub decay: FloatParam,
    #[id = "sustain"]
    pub sustain: FloatParam,
    #[id = "release"]
    pub release: FloatParam,
    #[id = "glide"]
    pub glide: FloatParam,
    #[id = "mode"]
    pub mode: EnumParam<Mode>,
    #[id = "output"]
    pub output: FloatParam,
    #[id = "mts"]
    pub mts_esp: BoolParam,
    /// Hidden, not automatable: the editor bumps it when something that isn't a knob changes
    /// (FX slots, the drawn wave, STEPS, the locks, a preset's name), so the host marks the
    /// project as changed and saves it (release rule on sessions).
    #[id = "edits"]
    pub edits: IntParam,
    /// The FX tab: each effect's mode, four knobs, Mix and on dot (the five free effects).
    #[nested(array, group = "FX")]
    pub fx: [FxParams; N],
    /// What sits in the FX tab's five slots: 0 = empty, 1..=10 = SPECS index + 1. Empty by
    /// default; an effect is in at most one slot.
    #[persist = "fx-slots"]
    pub fx_slots: Arc<RwLock<[u8; SLOTS]>>,
    /// The MOD tab: its sources' settings and the routes.
    #[nested(group = "MOD")]
    pub m: ModParams,
    #[nested(array, group = "MOD route")]
    pub routes: [RouteParams; modulation::ROUTES],
    /// STEPS' sixteen values (0..1).
    /// The DRAWN wave's 40 harmonic levels (0..1).
    #[persist = "osc-drawn"]
    pub drawn: Arc<RwLock<Drawn>>,
    #[persist = "mod-steps"]
    pub mod_steps: Arc<RwLock<[f32; modulation::STEPS]>>,
    /// Lock: presets and Random leave the MOD tab alone.
    /// Saved with the synced rates in slow-to-fast order (states without it get theirs moved).
    #[persist = "rate-order"]
    pub rate_order: Arc<RwLock<u8>>,
    #[persist = "mod-lock"]
    pub mod_lock: Arc<RwLock<bool>>,
    /// Lock: presets and Random leave the FX tab alone (a setting of this instance, not of presets).
    #[persist = "fx-lock"]
    pub fx_lock: Arc<RwLock<bool>>,
    #[persist = "preset"]
    pub preset: Arc<RwLock<String>>,
    #[persist = "editor-state-2"]
    pub editor_state: Arc<EguiState>,
}

/// Slots in the FX tab (NAPKIN "ALIAS · FX tab" round 1: 5 starred).
pub const SLOTS: usize = 5;
/// Into the FX tab at half level (−6 dB), and back up after it. ALIAS's chords peak around −3..+1
/// dBFS after OUTPUT, while MULTI's effects were levelled on a clip peaking at −4.8 dBFS (RMS
/// −18): the fuzz, compressor and crush were driven too hard. Halving and doubling are exact in
/// floating point, so an empty rack still leaves the sound bit for bit.
const FX_PAD: f32 = 0.5;
/// Samples per FX control block (as MULTI).
const FX_BLOCK: usize = 32;

/// A knob's range from its spec.
pub fn fx_range(k: &fx::Knob) -> FloatRange {
    if k.skew == 0. {
        FloatRange::Linear { min: k.min, max: k.max }
    } else {
        FloatRange::Skewed { min: k.min, max: k.max, factor: FloatRange::skew_factor(k.skew) }
    }
}

/// One effect of the FX tab (MULTI's FxParams).
#[derive(Params)]
pub struct FxParams {
    #[id = "on"]
    pub on: BoolParam,
    #[id = "mode"]
    pub mode: IntParam,
    #[id = "k1"]
    pub k1: FloatParam,
    #[id = "k2"]
    pub k2: FloatParam,
    #[id = "k3"]
    pub k3: FloatParam,
    #[id = "k4"]
    pub k4: FloatParam,
    #[id = "mix"]
    pub mix: FloatParam,
}

impl FxParams {
    fn new(i: usize) -> Self {
        let s = &SPECS[i];
        let knob = |j: usize| {
            let k = s.knobs[j];
            let fmt = k.fmt;
            let mut p = FloatParam::new(format!("{} {}", s.name, title_case(k.name)), k.def, fx_range(&k))
                .with_smoother(SmoothingStyle::Linear(30.))
                .with_value_to_string(Arc::new(move |v| fx::text(fmt, v)));
            if k.step > 0. {
                p = p.with_step_size(k.step);
            }
            p
        };
        let modes = s.modes;
        Self {
            on: BoolParam::new(format!("{} on", s.name), true),
            mode: IntParam::new(format!("{} mode", s.name), s.def_mode as i32, IntRange::Linear { min: 0, max: s.modes.len() as i32 - 1 })
                .with_value_to_string(Arc::new(move |v| modes[(v.max(0) as usize).min(modes.len() - 1)].to_string())),
            k1: knob(0),
            k2: knob(1),
            k3: knob(2),
            k4: knob(3),
            mix: FloatParam::new(format!("{} mix", s.name), s.mix, FloatRange::Linear { min: 0., max: 100. })
                .with_smoother(SmoothingStyle::Linear(30.))
                .with_step_size(0.1)
                .with_unit(" %"),
        }
    }

    pub fn knob(&self, j: usize) -> &FloatParam {
        [&self.k1, &self.k2, &self.k3, &self.k4][j]
    }
}

fn title_case(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_string() + &c.as_str().to_lowercase()).unwrap_or_default()
}

/// The MOD tab's sources.
#[derive(Params)]
pub struct ModParams {
    #[id = "m_lfo_rate"]
    pub lfo_rate: IntParam,
    #[id = "m_lfo_shape"]
    pub lfo_shape: IntParam,
    #[id = "m_env_att"]
    pub env_att: FloatParam,
    #[id = "m_env_dec"]
    pub env_dec: FloatParam,
    #[id = "m_env_sus"]
    pub env_sus: FloatParam,
    #[id = "m_steps_rate"]
    pub steps_rate: IntParam,
    #[id = "m_rnd_rate"]
    pub rnd_rate: IntParam,
    #[id = "m_rnd_smooth"]
    pub rnd_smooth: FloatParam,
}

fn mod_rate(name: &str, def: i32, note: bool) -> IntParam {
    let first = if note { 0 } else { 1 };
    IntParam::new(name, def, IntRange::Linear { min: 0, max: modulation::RATES.len() as i32 - first }).with_value_to_string(Arc::new(move |v| {
        if note && v <= 0 {
            "NOTE".into()
        } else {
            let i = (v - (if note { 1 } else { 0 })).clamp(0, modulation::RATES.len() as i32 - 1) as usize;
            modulation::RATES[i].0.into()
        }
    }))
}

fn ms(name: &str, def: f32, min: f32, max: f32) -> FloatParam {
    FloatParam::new(name, def, FloatRange::Skewed { min, max, factor: FloatRange::skew_factor(-2.) })
        .with_step_size(0.1)
        .with_value_to_string(Arc::new(|v| if v >= 1000. { format!("{:.2} s", v / 1000.) } else { format!("{v:.0} ms") }))
}

impl Default for ModParams {
    fn default() -> Self {
        Self {
            lfo_rate: mod_rate("MOD LFO rate", 5, false),
            lfo_shape: IntParam::new("MOD LFO shape", 0, IntRange::Linear { min: 0, max: 3 })
                .with_value_to_string(Arc::new(|v| modulation::SHAPES[v.clamp(0, 3) as usize].into())),
            env_att: ms("MOD ENV attack", 8., 0.5, 2000.),
            env_dec: ms("MOD ENV decay", 600., 5., 5000.),
            env_sus: FloatParam::new("MOD ENV sustain", 30., FloatRange::Linear { min: 0., max: 100. }).with_step_size(0.1).with_unit("%"),
            steps_rate: mod_rate("MOD STEPS rate", 6, false),
            rnd_rate: mod_rate("MOD RANDOM rate", 0, true),
            rnd_smooth: FloatParam::new("MOD RANDOM smooth", 0., FloatRange::Linear { min: 0., max: 100. }).with_step_size(0.1).with_unit("%"),
        }
    }
}

/// One route: a source, a knob, an amount.
#[derive(Params)]
pub struct RouteParams {
    /// 0 = empty, 1..=8 = source.
    #[id = "src"]
    pub src: IntParam,
    #[id = "dst"]
    pub dst: IntParam,
    #[id = "amt"]
    pub amt: FloatParam,
}

impl RouteParams {
    fn new(n: usize) -> Self {
        // Demo screenshots: ALIAS_DEMO_MOD=1 starts with a few routes.
        let demo: (i32, i32, f32) = if cfg!(feature = "demo") && std::env::var("ALIAS_DEMO_MOD").is_ok() {
            [(1, 10, 40.), (1, modulation::fx_target(2, 0) as i32, -15.), (2, 1, 25.), (4, 9, 55.), (7, 10, 60.), (5, modulation::fx_target(2, 4) as i32, 30.), (6, 15, 30.), (6, modulation::fx_target(3, 0) as i32, 30.)]
                .get(n)
                .copied()
                .unwrap_or((0, 0, 0.))
        } else {
            (0, 0, 0.)
        };
        Self {
            src: IntParam::new(format!("Route {} source", n + 1), demo.0, IntRange::Linear { min: 0, max: modulation::SOURCES as i32 })
                .with_value_to_string(Arc::new(|v| if v <= 0 { "—".into() } else { modulation::NAMES[(v as usize - 1).min(modulation::SOURCES - 1)].into() })),
            dst: IntParam::new(format!("Route {} target", n + 1), demo.1, IntRange::Linear { min: 0, max: modulation::TARGETS as i32 - 1 })
                .with_value_to_string(Arc::new(|v| modulation::target_name(v.max(0) as usize))),
            amt: FloatParam::new(format!("Route {} amount", n + 1), demo.2, FloatRange::Linear { min: -100., max: 100. })
                .with_step_size(1.)
                .with_unit(""),
        }
    }
}

/// The synth knob behind a synth target (modulation::SYNTH_TARGETS order).
pub fn synth_target(p: &AliasParams, t: usize) -> &FloatParam {
    [
        &p.rate_hz, &p.ratio, &p.env_amt, &p.env_decay, &p.lfo_rate, &p.lfo_depth, &p.vel_amt, &p.wheel_amt, &p.tilt, &p.spread,
        &p.cutoff, &p.reso, &p.attack, &p.decay, &p.sustain, &p.release, &p.glide, &p.output,
    ][t.min(modulation::SYNTH_N - 1)]
}

/// Writes a modulated synth target into the engine's settings (OUTPUT is applied per sample).
fn set_synth(s: &mut Settings, t: usize, v: f32, lfo_synced: bool) {
    match t {
        0 => s.rate_hz = v,
        1 => s.ratio = v,
        2 => s.env_amt = v,
        3 => s.env_decay = v,
        4 => {
            // A synced LFO's rate is a note value: the LFO RATE route then does nothing.
            if !lfo_synced {
                s.lfo_hz = v
            }
        }
        5 => s.lfo_depth = v,
        6 => s.vel_amt = v,
        7 => s.wheel_amt = v,
        8 => s.tilt = v,
        9 => s.spread = v,
        10 => s.cutoff = v,
        11 => s.reso = v,
        12 => s.attack = v,
        13 => s.decay = v,
        14 => s.sustain = v,
        15 => s.release = v,
        16 => s.glide = v,
        _ => {}
    }
}

/// How many slots hold an effect.
pub fn fx_count(p: &AliasParams) -> usize {
    p.fx_slots.read().map(|s| s.iter().filter(|&&v| slot_fx(v).is_some()).count()).unwrap_or(0)
}

/// The effect in a slot value (0 = empty).
pub fn slot_fx(v: u8) -> Option<usize> {
    (1..=N as u8).contains(&v).then(|| v as usize - 1)
}

/// Slots as read from a session or preset: unknown values emptied, an effect kept only in its first slot.
pub fn clean_slots(v: [u8; SLOTS]) -> [u8; SLOTS] {
    let mut seen = [false; N];
    v.map(|s| match slot_fx(s) {
        Some(i) if !std::mem::replace(&mut seen[i], true) => s,
        _ => 0,
    })
}

fn percent(name: &str, v: f32) -> FloatParam {
    FloatParam::new(name, v, FloatRange::Linear { min: 0.0, max: 1.0 })
        .with_unit("%")
        .with_value_to_string(formatters::v2s_f32_percentage(0))
        .with_string_to_value(formatters::s2v_f32_percentage())
}

fn skewed(name: &str, v: f32, min: f32, max: f32, factor: f32) -> FloatParam {
    FloatParam::new(name, v, FloatRange::Skewed { min, max, factor: FloatRange::skew_factor(factor) })
}

/// Seconds as "12 ms" or "1.20 s".
fn time(name: &str, v: f32, min: f32, max: f32) -> FloatParam {
    skewed(name, v, min, max, -2.0)
        .with_value_to_string(Arc::new(|s| {
            if s < 0.001 {
                "0 ms".into()
            } else if s < 1.0 {
                format!("{:.0} ms", s * 1000.0)
            } else {
                format!("{s:.2} s")
            }
        }))
        .with_string_to_value(Arc::new(|t| {
            let t = t.trim();
            if let Some(ms) = t.strip_suffix("ms") {
                ms.trim().parse::<f32>().ok().map(|v| v / 1000.0)
            } else {
                t.trim_end_matches('s').trim().parse().ok()
            }
        }))
}

/// Octaves, shown signed: "+1.5 oct".
fn octaves(name: &str, v: f32, range: f32) -> FloatParam {
    FloatParam::new(name, v, FloatRange::Linear { min: -range, max: range })
        .with_value_to_string(Arc::new(|o| {
            if o.abs() < 0.005 {
                "0 oct".into()
            } else {
                format!("{o:+.2} oct")
            }
        }))
        .with_string_to_value(Arc::new(|t| t.trim().trim_end_matches("oct").trim().parse().ok()))
}

fn hertz(name: &str, v: f32, min: f32, max: f32, factor: f32) -> FloatParam {
    skewed(name, v, min, max, factor)
        .with_value_to_string(Arc::new(|hz| {
            if hz >= 1000.0 {
                format!("{:.2} kHz", hz / 1000.0)
            } else if hz >= 10.0 {
                format!("{hz:.0} Hz")
            } else {
                format!("{hz:.2} Hz")
            }
        }))
        .with_string_to_value(Arc::new(|t| {
            let t = t.trim();
            if let Some(k) = t.strip_suffix("kHz") {
                k.trim().parse::<f32>().ok().map(|v| v * 1000.0)
            } else {
                t.trim_end_matches("Hz").trim().parse().ok()
            }
        }))
}

impl Default for AliasParams {
    fn default() -> Self {
        let p = FACTORY[0];
        Self {
            rate_mode: EnumParam::new("Rate mode", if p.tracked { RateMode::Tracked } else { RateMode::Fixed }),
            rate_hz: hertz("Rate", p.rate_hz, 100.0, 20_000.0, -1.6),
            ratio: skewed("Ratio", p.ratio, 1.05, 40.0, -1.4)
                .with_value_to_string(Arc::new(|r| format!("{r:.2}×")))
                .with_string_to_value(Arc::new(|t| t.trim().trim_end_matches('×').trim().parse().ok())),
            env_amt: octaves("Env amount", p.env_amt, 4.0),
            env_decay: time("Env decay", p.env_decay, 0.005, 5.0),
            lfo_rate: hertz("LFO rate", p.lfo_rate, 0.05, 20.0, -1.6),
            lfo_sync: BoolParam::new("LFO sync", p.lfo_sync),
            lfo_div: IntParam::new("LFO division", p.lfo_div, IntRange::Linear { min: 0, max: DIVISIONS.len() as i32 - 1 })
                .with_value_to_string(Arc::new(|i| DIVISIONS[i.clamp(0, DIVISIONS.len() as i32 - 1) as usize].0.into()))
                .with_string_to_value(Arc::new(|t| DIVISIONS.iter().position(|d| d.0 == t.trim()).map(|i| i as i32))),
            lfo_depth: FloatParam::new("LFO depth", p.lfo_depth, FloatRange::Linear { min: 0.0, max: 3.0 })
                .with_value_to_string(Arc::new(|o| format!("{o:.2} oct")))
                .with_string_to_value(Arc::new(|t| t.trim().trim_end_matches("oct").trim().parse().ok())),
            vel_amt: octaves("Velocity", p.vel_amt, 2.0),
            wheel_amt: octaves("Mod wheel", p.wheel_amt, 4.0),
            tilt: FloatParam::new("Tilt", p.tilt, FloatRange::Linear { min: 0.3, max: 2.0 })
                .with_value_to_string(formatters::v2s_f32_rounded(2)),
            spread: percent("Spread", p.spread),
            wave: IntParam::new("Wave", demo_wave(p.wave), IntRange::Linear { min: 0, max: engine::WAVES.len() as i32 - 1 })
                .with_value_to_string(Arc::new(|i| engine::WAVES[i.clamp(0, engine::WAVES.len() as i32 - 1) as usize].into()))
                .with_string_to_value(Arc::new(|t| engine::WAVES.iter().position(|w| w.eq_ignore_ascii_case(t.trim())).map(|i| i as i32))),
            cutoff: hertz("Cutoff", p.cutoff, 100.0, 20_000.0, -2.0).with_smoother(SmoothingStyle::None),
            reso: percent("Resonance", p.reso),
            attack: time("Attack", p.attack, 0.001, 5.0),
            decay: time("Decay", p.decay, 0.01, 10.0),
            sustain: percent("Sustain", p.sustain),
            release: time("Release", p.release, 0.005, 10.0),
            glide: time("Glide", p.glide, 0.0, 2.0),
            mode: EnumParam::new("Voices", Mode::Poly),
            output: FloatParam::new(
                "Output",
                p.output,
                FloatRange::Skewed { min: OUTPUT_FLOOR_DB, max: 12.0, factor: FloatRange::skew_factor(1.0) },
            )
            .with_smoother(SmoothingStyle::Linear(30.0))
            .with_unit(" dB")
            .with_value_to_string(Arc::new(|db| {
                if db <= OUTPUT_FLOOR_DB + 0.05 {
                    "-inf".into()
                } else {
                    format!("{db:.1}")
                }
            })),
            mts_esp: BoolParam::new("MTS-ESP", true),
            edits: IntParam::new("Edits", 0, IntRange::Linear { min: 0, max: 1_000_000 })
                .non_automatable()
                .hide_in_generic_ui(),
            fx: std::array::from_fn(FxParams::new),
            fx_slots: Arc::new(RwLock::new(demo_slots())),
            fx_lock: Arc::new(RwLock::new(false)),
            m: ModParams::default(),
            routes: std::array::from_fn(RouteParams::new),
            drawn: Arc::new(RwLock::new(Drawn(engine::DEFAULT_DRAWN))),
            mod_steps: Arc::new(RwLock::new(modulation::DEFAULT_STEPS)),
            mod_lock: Arc::new(RwLock::new(false)),
            rate_order: Arc::new(RwLock::new(1)),
            preset: Arc::new(RwLock::new(p.name.to_owned())),
            editor_state: EguiState::from_size(editor::WIDTH as u32, editor::HEIGHT as u32),
        }
    }
}

/// The DRAWN wave's levels, saved with the plugin's state as a list (serde stops at 32).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drawn(pub [f32; engine::HARMONICS]);

impl serde::Serialize for Drawn {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.0.as_slice().serialize(s)
    }
}

impl<'de> serde::Deserialize<'de> for Drawn {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = Vec::<f32>::deserialize(d)?;
        Ok(Drawn(std::array::from_fn(|i| v.get(i).copied().unwrap_or(0.0).clamp(0.0, 1.0))))
    }
}

/// SAW (the demo can start on another wave for screenshots: ALIAS_DEMO_WAVE=0..7).
fn demo_wave(w: i32) -> i32 {
    if cfg!(feature = "demo") {
        if let Some(n) = std::env::var("ALIAS_DEMO_WAVE").ok().and_then(|v| v.parse().ok()) {
            return n;
        }
    }
    w
}

/// The FX tab starts empty (the demo can fill it for screenshots: ALIAS_DEMO_FX=3,7,8).
fn demo_slots() -> [u8; SLOTS] {
    #[allow(unused_mut)]
    let mut s = [0u8; SLOTS];
    #[cfg(feature = "demo")]
    if let Ok(v) = std::env::var("ALIAS_DEMO_FX") {
        for (slot, n) in s.iter_mut().zip(v.split(',').filter_map(|n| n.trim().parse::<u8>().ok())) {
            *slot = n;
        }
    }
    clean_slots(s)
}

impl AliasParams {
    /// The knobs for the engine; `tempo` turns a synced LFO's division into Hz.
    pub fn settings(&self, tempo: f64) -> Settings {
        let lfo_hz = if self.lfo_sync.value() {
            let beats = DIVISIONS[self.lfo_div.value().clamp(0, DIVISIONS.len() as i32 - 1) as usize].1;
            (tempo / 60.0) as f32 / beats
        } else {
            self.lfo_rate.value()
        };
        Settings {
            tracked: self.rate_mode.value() == RateMode::Tracked,
            rate_hz: self.rate_hz.value(),
            ratio: self.ratio.value(),
            env_amt: self.env_amt.value(),
            env_decay: self.env_decay.value(),
            lfo_hz,
            lfo_depth: self.lfo_depth.value(),
            vel_amt: self.vel_amt.value(),
            wheel_amt: self.wheel_amt.value(),
            tilt: self.tilt.value(),
            spread: self.spread.value(),
            wave: self.wave.value().clamp(0, engine::WAVES.len() as i32 - 1) as usize,
            drawn: engine::DEFAULT_DRAWN,
            cutoff: self.cutoff.value(),
            reso: self.reso.value(),
            attack: self.attack.value(),
            decay: self.decay.value(),
            sustain: self.sustain.value(),
            release: self.release.value(),
            glide: self.glide.value(),
            mode: match self.mode.value() {
                Mode::Poly => VoiceMode::Poly,
                Mode::Mono => VoiceMode::Mono,
                Mode::Legato => VoiceMode::Legato,
            },
            mts: self.mts_esp.value(),
        }
    }
}

pub struct Alias {
    params: Arc<AliasParams>,
    engine: Engine,
    view: Arc<view::View>,
    /// The FX tab's effects (all ten made at initialize; only those in a slot run).
    chain: Chain,
    /// The order the chain runs in: the slots' effects first, in slot order.
    order: [usize; N],
    /// Which effects sit in a slot now.
    slotted: [bool; N],
    fx_latency: u32,
    sample_rate: f32,
    sources: modulation::Sources,
    mod_settings: modulation::Settings,
    routes: [modulation::Route; modulation::ROUTES],
    /// The DRAWN wave as last read (the editor may be holding it while you draw).
    drawn: [f32; engine::HARMONICS],
    #[cfg(feature = "demo")]
    demo_t: u64,
}

impl Default for Alias {
    fn default() -> Self {
        Self {
            params: Arc::new(AliasParams::default()),
            engine: Engine::new(48_000.0, Some(tuning::MtsClient::new())),
            view: Arc::new(view::View::default()),
            chain: Chain::new(48_000.),
            order: std::array::from_fn(|i| i),
            slotted: [false; N],
            fx_latency: 0,
            sample_rate: 48_000.,
            sources: modulation::Sources::new(48_000.),
            mod_settings: modulation::Settings {
                lfo_rate: 5, lfo_shape: 0, env_attack: 0.008, env_decay: 0.6, env_sustain: 0.3, steps_rate: 6,
                steps: modulation::DEFAULT_STEPS, rnd_rate: 0, rnd_smooth: 0.,
            },
            routes: [modulation::Route::default(); modulation::ROUTES],
            drawn: engine::DEFAULT_DRAWN,
            #[cfg(feature = "demo")]
            demo_t: 0,
        }
    }
}

impl Alias {
    /// Reads the slots into `order` and `slotted`.
    fn read_slots(&mut self) {
        let Ok(slots) = self.params.fx_slots.try_read() else { return };
        let slots = clean_slots(*slots);
        self.slotted = [false; N];
        let mut n = 0;
        for i in slots.iter().filter_map(|&s| slot_fx(s)) {
            self.order[n] = i;
            self.slotted[i] = true;
            n += 1;
        }
        for i in 0..N {
            if !self.slotted[i] {
                self.order[n] = i;
                n += 1;
            }
        }
    }

    /// Every effect's setting now; knobs move `steps` smoothing steps, plus their routes.
    fn fx_settings(&self, steps: u32, m: &[f32; modulation::TARGETS]) -> [Setting; N] {
        let moved = |p: &FloatParam, plain: f32, off: f32| if off == 0. { plain } else { p.preview_plain(p.preview_normalized(plain) + off) };
        std::array::from_fn(|i| {
            let f = &self.params.fx[i];
            let mut k = [0f32; KNOBS];
            for (j, kv) in k.iter_mut().enumerate() {
                let p = f.knob(j);
                *kv = moved(p, p.smoothed.next_step(steps), m[modulation::fx_target(i, j)]);
            }
            let mix = moved(&f.mix, f.mix.smoothed.next_step(steps), m[modulation::fx_target(i, KNOBS)]);
            Setting { on: self.slotted[i] && f.on.value(), mode: f.mode.value().max(0) as usize, k, mix }
        })
    }

    /// Reads the MOD tab's sources and routes.
    fn read_mod(&mut self) {
        let p = &self.params.m;
        let steps = self.params.mod_steps.try_read().map(|s| *s).unwrap_or(self.mod_settings.steps);
        if let Ok(d) = self.params.drawn.try_read() {
            self.drawn = d.0;
        }
        self.mod_settings = modulation::Settings {
            lfo_rate: p.lfo_rate.value().max(0) as usize,
            lfo_shape: p.lfo_shape.value().max(0) as usize,
            env_attack: p.env_att.value() / 1000.,
            env_decay: p.env_dec.value() / 1000.,
            env_sustain: p.env_sus.value() / 100.,
            steps_rate: p.steps_rate.value().max(0) as usize,
            steps,
            rnd_rate: p.rnd_rate.value().max(0) as usize,
            rnd_smooth: p.rnd_smooth.value() / 100.,
        };
        for (r, q) in self.routes.iter_mut().zip(&self.params.routes) {
            *r = modulation::Route { src: q.src.value().clamp(0, modulation::SOURCES as i32) as u8, dst: q.dst.value().max(0) as u16, amt: q.amt.value() };
        }
    }

    /// The synth's settings with the routes added.
    fn modulated_settings(&self, tempo: f64, m: &[f32; modulation::TARGETS]) -> Settings {
        let mut s = self.params.settings(tempo);
        s.drawn = self.drawn;
        let synced = self.params.lfo_sync.value();
        for (t, &off) in m.iter().enumerate().take(modulation::OUTPUT_TARGET) {
            if off != 0. {
                let p = synth_target(&self.params, t);
                set_synth(&mut s, t, p.preview_plain(p.preview_normalized(p.value()) + off), synced);
            }
        }
        s
    }
}

/// Clean up to about −3 dBFS, then a smooth knee to ±1.
pub fn limit(x: f32) -> f32 {
    let t = 0.7;
    if x.abs() <= t {
        x
    } else {
        let over = (x.abs() - t) / (1.0 - t);
        x.signum() * (t + (1.0 - t) * over.tanh())
    }
}

/// A note event for the engine: (sample, note, velocity; 0 = off).
type Demo = [(usize, u8, f32); 8];

impl Plugin for Alias {
    const NAME: &'static str = "ALIAS";
    const VENDOR: &'static str = "SpaceKidLabs";
    const URL: &'static str = "https://spacekidlabs.com";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: None,
        main_output_channels: NonZeroU32::new(2),
        ..AudioIOLayout::const_default()
    }];
    const MIDI_INPUT: MidiConfig = MidiConfig::MidiCCs;

    type SysExMessage = ();
    type BackgroundTask = ();

    /// Sessions saved before the synced rates ran slow to fast: move their picks to the new
    /// places, so they keep the rate they had.
    fn filter_state(state: &mut PluginState) {
        if state.fields.contains_key("rate-order") {
            return;
        }
        let mut remap = |id: &str, f: &dyn Fn(i32) -> i32| {
            use nih_plug::wrapper::state::ParamValue;
            match state.params.get_mut(id) {
                Some(ParamValue::I32(v)) => *v = f(*v),
                Some(ParamValue::F32(v)) => *v = f(v.round() as i32) as f32,
                _ => {}
            }
        };
        remap("lfodiv", &|v| presets::OLD_DIVISION[v.clamp(0, 8) as usize]);
        remap("m_lfo_rate", &presets::old_mod_rate);
        remap("m_steps_rate", &presets::old_mod_rate);
        remap("m_rnd_rate", &presets::old_rnd_rate);
        state.fields.insert("rate-order".into(), "1".into());
    }

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        editor::create(self.params.clone(), self.view.clone())
    }

    fn initialize(&mut self, _layout: &AudioIOLayout, config: &BufferConfig, context: &mut impl InitContext<Self>) -> bool {
        self.engine.set_sample_rate(config.sample_rate);
        self.sample_rate = config.sample_rate;
        self.chain = Chain::new(config.sample_rate);
        self.sources = modulation::Sources::new(config.sample_rate);
        self.read_slots();
        self.read_mod();
        let s = self.fx_settings(1, &[0.; modulation::TARGETS]);
        self.chain.settle(&s, &Clock { tempo: 120., beat: None });
        self.fx_latency = self.chain.latency();
        context.set_latency_samples(self.fx_latency);
        true
    }

    fn reset(&mut self) {
        self.engine.reset();
        self.chain.reset();
        self.sources.reset();
    }

    fn process(&mut self, buffer: &mut Buffer, _aux: &mut AuxiliaryBuffers, context: &mut impl ProcessContext<Self>) -> ProcessStatus {
        let transport = context.transport();
        let tempo = transport.tempo.filter(|t| t.is_finite() && *t > 1.0).unwrap_or(120.0);
        let start = if transport.playing { transport.pos_beats() } else { None };
        // A synced LFO follows the host's beat while it plays.
        if self.params.lfo_sync.value() && transport.playing {
            if let Some(beats) = transport.pos_beats() {
                let div = DIVISIONS[self.params.lfo_div.value().clamp(0, DIVISIONS.len() as i32 - 1) as usize].1 as f64;
                self.engine.lfo_phase = (beats / div).rem_euclid(1.0);
            }
        }

        let len = buffer.samples();
        let out = buffer.as_slice();
        let (left, rest) = out.split_at_mut(1);
        let (left, right) = (&mut *left[0], &mut *rest[0]);
        left.fill(0.0);
        right.fill(0.0);

        #[cfg(feature = "demo")]
        let (demo_events, demo_n) = self.demo_notes(len);
        #[cfg(not(feature = "demo"))]
        let (demo_events, demo_n): (Demo, usize) = ([(0, 0, 0.0); 8], 0);

        // Block by block (32 samples): the MOD sources move, the synth and the FX get their
        // modulated settings, the block is rendered with its notes, then runs through the FX:
        // OUTPUT, the rack (6 dB down inside), the limiter. Nothing in a slot and no route leaves
        // the synth's sound as it was.
        let per_beat = tempo / 60. / self.sample_rate as f64;
        let mut clock = Clock { tempo: tempo as f32, beat: start };
        self.read_slots();
        self.read_mod();
        let mut demo = demo_events[..demo_n].iter().peekable();
        let mut event = context.next_event();
        let mut block = 0;
        while block < len {
            let end = (block + FX_BLOCK).min(len);
            let n = end - block;
            // Sources and routes.
            let host_beat = start.map(|b| b + block as f64 * per_beat);
            let beat = self.sources.beat(host_beat, tempo, n);
            self.sources.update(&self.mod_settings, beat, n);
            let m = modulation::amounts(&self.routes, &self.sources.now);
            self.engine.set(self.modulated_settings(tempo, &m));
            clock.beat = host_beat;
            let s = self.fx_settings(n as u32, &m);
            self.chain.update(&s, &clock);
            let l = self.chain.latency();
            if l != self.fx_latency {
                self.fx_latency = l;
                context.set_latency_samples(l);
            }
            if self.params.editor_state.is_open() {
                self.view.publish_mod(&self.sources.now);
            }

            // The synth, with the notes that fall in this block.
            let mut pos = block;
            loop {
                let host_next = event.as_ref().map(|e| e.timing() as usize);
                let demo_next = demo.peek().map(|(t, _, _)| *t);
                let next = match (host_next, demo_next) {
                    (Some(a), Some(b)) => a.min(b),
                    (a, b) => a.or(b).unwrap_or(len),
                }
                .min(end);
                if next > pos {
                    self.engine.render(&mut left[pos..next], &mut right[pos..next]);
                    pos = next;
                }
                if pos >= end {
                    break;
                }
                if demo_next == Some(pos) {
                    let (_, note, vel) = *demo.next().unwrap();
                    if vel > 0.0 {
                        self.engine.note_on(note, 0, vel);
                        self.sources.note_on(note, vel);
                    } else {
                        self.engine.note_off(note);
                        self.sources.note_off();
                    }
                    continue;
                }
                match event.take() {
                    Some(NoteEvent::NoteOn { note, channel, velocity, .. }) => {
                        if velocity > 0.0 {
                            self.engine.note_on(note, channel, velocity);
                            self.sources.note_on(note, velocity);
                        } else {
                            self.engine.note_off(note);
                            self.sources.note_off();
                        }
                    }
                    Some(NoteEvent::NoteOff { note, .. }) => {
                        self.engine.note_off(note);
                        self.sources.note_off();
                    }
                    Some(NoteEvent::Choke { note, .. }) => self.engine.choke(Some(note)),
                    Some(NoteEvent::MidiCC { cc: 1, value, .. }) => {
                        self.engine.wheel = value;
                        self.sources.wheel = value;
                    }
                    Some(NoteEvent::MidiCC { cc: 120 | 123, .. }) => {
                        self.engine.choke(None);
                        self.sources.all_off();
                    }
                    Some(NoteEvent::MidiChannelPressure { pressure, .. }) => self.sources.pressure = pressure,
                    Some(NoteEvent::PolyPressure { pressure, .. }) => self.sources.pressure = pressure,
                    Some(_) => {}
                    None => {
                        // No more host events: render the rest of the block.
                        self.engine.render(&mut left[pos..end], &mut right[pos..end]);
                        pos = end;
                        break;
                    }
                }
                event = context.next_event();
            }
            let _ = pos;

            // OUTPUT (with its route), the rack, the limiter.
            let out_mod = m[modulation::OUTPUT_TARGET];
            for i in block..end {
                clock.beat = start.map(|b| b + i as f64 * per_beat);
                let db = self.params.output.smoothed.next();
                let db = if out_mod == 0.0 { db } else { self.params.output.preview_plain(self.params.output.preview_normalized(db) + out_mod) };
                let g = output_gain(db);
                let [l, r] = self.chain.process([left[i] * g * FX_PAD, right[i] * g * FX_PAD], &self.order, &clock);
                left[i] = limit(l / FX_PAD);
                right[i] = limit(r / FX_PAD);
            }
            block = end;
        }

        if self.params.editor_state.is_open() {
            let connected = self.params.mts_esp.value() && self.engine.mts_connected();
            self.view.publish(self.engine.shown, self.engine.active(), connected);
        }
        ProcessStatus::Normal
    }
}

#[cfg(feature = "demo")]
impl Alias {
    /// Dev only: a slow phrase that plays itself, so the standalone window has something to show.
    fn demo_notes(&mut self, len: usize) -> (Demo, usize) {
        const PHRASE: [u8; 8] = [45, 52, 57, 60, 55, 50, 48, 43];
        let step = 48_000u64 * 3 / 2;
        let hold = step * 4 / 5;
        let mut out = [(0, 0, 0.0); 8];
        let mut n = 0;
        for i in 0..len {
            let t = self.demo_t + i as u64;
            let note = PHRASE[(t / step) as usize % PHRASE.len()];
            if t % step == 0 && n < out.len() {
                out[n] = (i, note, 0.8);
                n += 1;
            } else if t % step == hold && n < out.len() {
                out[n] = (i, note, 0.0);
                n += 1;
            }
        }
        self.demo_t += len as u64;
        (out, n)
    }
}

impl ClapPlugin for Alias {
    const CLAP_ID: &'static str = "com.spacekidlabs.alias";
    const CLAP_DESCRIPTION: Option<&'static str> =
        Some("A synth made by aliasing on purpose: harmonics fold back at a moving virtual sample rate");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] =
        &[ClapFeature::Instrument, ClapFeature::Synthesizer, ClapFeature::Stereo];
}

impl Vst3Plugin for Alias {
    const VST3_CLASS_ID: [u8; 16] = *b"SpKLAliasFoldSyn";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = &[Vst3SubCategory::Instrument, Vst3SubCategory::Synth];
}

nih_export_clap!(Alias);
nih_export_vst3!(Alias);
// The AU: scripts/bundle-au.py puts this same library in ALIAS.component.
#[cfg(target_os = "macos")]
clap_wrapper::export_auv2!();

#[cfg(test)]
mod output_tests {
    use super::*;

    #[test]
    fn output_knob_bottom_is_silence() {
        let params = AliasParams::default();
        let floor = params.output.preview_plain(0.0);
        assert_eq!(output_gain(floor), 0.0);
        assert_eq!(params.output.normalized_value_to_string(0.0, true), "-inf dB");
        // Every factory preset still sits inside the knob's range.
        for p in FACTORY {
            assert!(p.output > OUTPUT_FLOOR_DB && p.output <= 12.0, "{}", p.name);
        }
    }
}

#[cfg(test)]
mod fx_tests {
    use super::*;

    #[test]
    fn slots_drop_repeats_and_unknown_effects() {
        assert_eq!(clean_slots([3, 3, 0, 6, 4]), [3, 0, 0, 0, 4]);
        assert_eq!(slot_fx(0), None);
        assert_eq!(slot_fx(1), Some(0));
        assert_eq!(slot_fx(5), Some(4), "PHASER");
        assert_eq!(slot_fx(6), None);
    }

    #[test]
    fn an_empty_rack_leaves_the_sound_as_it_was() {
        let mut chain = Chain::new(48_000.);
        let clock = Clock { tempo: 120., beat: None };
        let off = [Setting::default(); N];
        chain.settle(&off, &clock);
        let order: [usize; N] = std::array::from_fn(|i| i);
        for n in 0..48_000 {
            let x = [((n as f32) * 0.013).sin() * 0.8, ((n as f32) * 0.021).cos() * 0.5];
            if n % 32 == 0 {
                chain.update(&off, &clock);
            }
            assert_eq!(chain.process(x, &order, &clock), x);
            let [l, r] = chain.process([x[0] * FX_PAD, x[1] * FX_PAD], &order, &clock);
            assert_eq!([l / FX_PAD, r / FX_PAD], x);
        }
        assert_eq!(chain.latency(), 0);
    }

    #[test]
    fn every_effect_makes_sound_and_settles_to_silence() {
        let clock = Clock { tempo: 120., beat: None };
        for fx in 0..N {
            let mut chain = Chain::new(48_000.);
            let mut s: [Setting; N] = std::array::from_fn(|i| {
                let spec = &SPECS[i];
                Setting { on: false, mode: spec.def_mode, k: spec.knobs.map(|k| k.def), mix: spec.mix }
            });
            s[fx].on = true;
            chain.settle(&s, &clock);
            let order: [usize; N] = std::array::from_fn(|i| (i + fx) % N);
            let (mut loud, mut tail) = (0f32, 0f32);
            for n in 0..48_000 * 12 {
                let x = if n < 48_000 { let v = ((n as f32) * 0.05).sin() * 0.3; [v, v] } else { [0.; 2] };
                if n % 32 == 0 {
                    chain.update(&s, &clock);
                }
                let y = chain.process(x, &order, &clock);
                assert!(y[0].is_finite() && y[1].is_finite(), "{}", SPECS[fx].name);
                if n < 48_000 {
                    loud = loud.max(y[0].abs());
                } else if n > 48_000 * 11 {
                    tail = tail.max(y[0].abs().max(y[1].abs()));
                }
            }
            assert!(loud > 0.01, "{} is silent", SPECS[fx].name);
            assert!(tail < 1e-3, "{} still sounds 10 s after the input stopped: {tail}", SPECS[fx].name);
        }
    }

    #[test]
    fn a_saved_rack_comes_back_from_its_file() {
        let mut p = presets::FACTORY[0];
        let mut set = presets::FxSet {
            slots: [3, 0, 1, 4, 0],
            fx: std::array::from_fn(|i| presets::FxStrip { on: i != 2, mode: SPECS[i].def_mode as i32, k: SPECS[i].knobs.map(|k| k.def), mix: SPECS[i].mix }),
        };
        set.fx[2].k[1] = 33.;
        set.fx[2].mode = 2;
        p.fx = Some(set);
        let back = presets::from_json(&presets::to_json("Mine", &p)).unwrap().values;
        assert_eq!(back.fx, Some(set));
        // A factory preset has no rack, so loading it leaves the tab alone.
        let f = presets::from_json(&presets::to_json("F", &presets::FACTORY[1])).unwrap().values;
        assert_eq!(f.fx, None);
    }
}

#[cfg(test)]
mod rate_order_tests {
    use super::*;

    #[test]
    fn synced_rates_run_slow_to_fast() {
        assert!(DIVISIONS.windows(2).all(|w| w[0].1 > w[1].1));
        assert!(modulation::RATES.windows(2).all(|w| w[0].1 > w[1].1));
    }

    #[test]
    fn old_picks_keep_their_rate() {
        let old_div = ["1/1", "1/2", "1/4", "1/8", "1/16", "1/4T", "1/8T", "1/16T", "2/1"];
        for (i, name) in old_div.iter().enumerate() {
            assert_eq!(DIVISIONS[presets::OLD_DIVISION[i] as usize].0, *name);
        }
        let old_rates = ["1/16", "1/8", "1/4", "1/2", "1 BAR", "2 BARS", "4 BARS", "8 BARS"];
        for (i, name) in old_rates.iter().enumerate() {
            assert_eq!(modulation::RATES[presets::old_mod_rate(i as i32) as usize].0, *name);
            assert_eq!(modulation::RATES[presets::old_rnd_rate(i as i32 + 1) as usize - 1].0, *name);
        }
        assert_eq!(presets::old_rnd_rate(0), 0);
    }

    #[test]
    fn old_sessions_are_moved_once() {
        use nih_plug::wrapper::state::{ParamValue, PluginState};
        let mut st = PluginState { version: "0.2.1".into(), params: Default::default(), fields: Default::default() };
        st.params.insert("lfodiv".into(), ParamValue::I32(4)); // old 1/16
        st.params.insert("m_lfo_rate".into(), ParamValue::I32(0)); // old 1/16
        Alias::filter_state(&mut st);
        assert!(matches!(st.params["lfodiv"], ParamValue::I32(7)));
        assert!(matches!(st.params["m_lfo_rate"], ParamValue::I32(7)));
        Alias::filter_state(&mut st);
        assert!(matches!(st.params["lfodiv"], ParamValue::I32(7)));
    }

    #[test]
    fn preset_files_old_and_new() {
        let old = presets::from_json(r#"{"name":"x","lfo_div":4,"mod":{"lfo_rate":0,"steps_rate":7,"random_rate":1}}"#).unwrap();
        assert_eq!(DIVISIONS[old.values.lfo_div as usize].0, "1/16");
        let m = old.values.modset.unwrap();
        assert_eq!((modulation::RATES[m.lfo_rate as usize].0, modulation::RATES[m.steps_rate as usize].0), ("1/16", "8 BARS"));
        assert_eq!(modulation::RATES[m.rnd_rate as usize - 1].0, "1/16");
        let new = presets::from_json(r#"{"name":"x","lfo_div":"1/8T","mod":{"lfo_rate":"2 BARS","random_rate":"note"}}"#).unwrap();
        assert_eq!(DIVISIONS[new.values.lfo_div as usize].0, "1/8T");
        let m = new.values.modset.unwrap();
        assert_eq!((modulation::RATES[m.lfo_rate as usize].0, m.rnd_rate), ("2 BARS", 0));
    }
}

#[cfg(test)]
mod mod_tests {
    use super::*;
    use modulation::*;

    #[test]
    fn rendering_in_blocks_sounds_the_same_as_in_one_go() {
        let s = presets::settings(&presets::FACTORY[0], 120.0);
        let mut a = Engine::new(48_000., None);
        let mut b = Engine::new(48_000., None);
        a.set(s);
        b.set(s);
        let n = 96_000;
        let (mut al, mut ar, mut bl, mut br) = (vec![0f32; n], vec![0f32; n], vec![0f32; n], vec![0f32; n]);
        a.note_on(45, 0, 0.8);
        b.note_on(45, 0, 0.8);
        a.render(&mut al, &mut ar);
        for k in (0..n).step_by(32) {
            b.set(s);
            b.render(&mut bl[k..k + 32], &mut br[k..k + 32]);
        }
        assert_eq!(al, bl);
        assert_eq!(ar, br);
    }

    #[test]
    fn sources_move_and_routes_add_up() {
        let mut src = Sources::new(48_000.);
        let set = modulation::Settings { lfo_rate: 5, lfo_shape: 0, env_attack: 0.01, env_decay: 0.2, env_sustain: 0.5, steps_rate: 6, steps: DEFAULT_STEPS, rnd_rate: 0, rnd_smooth: 0. };
        src.update(&set, 0.25, 32);
        assert!((src.now[0] - 1.).abs() < 1e-4, "LFO a quarter into a beat-long sine: {}", src.now[0]);
        assert_eq!(src.now[1], 0.);
        src.note_on(72, 0.9);
        let mut top = 0f32;
        for _ in 0..30 {
            src.update(&set, 0., 32);
            top = top.max(src.now[1]);
        }
        assert_eq!(top, 1., "ENV reaches the top");
        assert_eq!(src.now[4], 0.9);
        assert!((src.now[5] - 0.2).abs() < 1e-6, "KEY of C5");
        for _ in 0..3000 {
            src.update(&set, 0., 32);
        }
        assert!((src.now[1] - 0.5).abs() < 0.01, "ENV sits at sustain: {}", src.now[1]);
        src.note_off();
        for _ in 0..3000 {
            src.update(&set, 0., 32);
        }
        assert!(src.now[1] < 0.01);
        let routes = [Route { src: 1, dst: 10, amt: 50. }, Route { src: 5, dst: 10, amt: -20. }, Route::default()];
        let m = amounts(&routes, &[1., 0., 0., 0., 0.5, 0., 0., 0.]);
        assert!((m[10] - 0.4).abs() < 1e-6);
        assert_eq!(m.iter().filter(|&&v| v != 0.).count(), 1);
    }

    #[test]
    fn targets_name_every_knob_once() {
        let names: Vec<String> = (0..TARGETS).map(target_name).collect();
        for (i, a) in names.iter().enumerate() {
            assert!(!names[..i].contains(a), "{a} twice");
        }
        let p = AliasParams::default();
        assert_eq!(synth_target(&p, 10).name(), "Cutoff");
        assert_eq!(synth_target(&p, OUTPUT_TARGET).name(), "Output");
    }

    #[test]
    fn a_saved_mod_tab_comes_back_from_its_file() {
        let mut p = presets::FACTORY[2];
        let mut m = presets::EMPTY_MOD;
        m.lfo_rate = 4;
        m.env_dec = 1234.;
        m.steps[3] = 0.25;
        m.routes[0] = Route { src: 1, dst: 10, amt: 40. };
        m.routes[1] = Route { src: 8, dst: fx_target(3, 4) as u16, amt: -12. };
        p.modset = Some(m);
        let back = presets::from_json(&presets::to_json("Mine", &p)).unwrap().values;
        assert_eq!(back.modset, Some(m));
    }

    #[test]
    fn random_racks_are_playable() {
        let mut seed = 7u32;
        let mut r = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as f32 / u32::MAX as f32
        };
        let mut sizes = [0; 4];
        for _ in 0..500 {
            let f = presets::random_fx(&mut r);
            assert_eq!(clean_slots(f.slots), f.slots);
            let n = f.slots.iter().filter(|&&s| s > 0).count();
            sizes[n] += 1;
            for (i, st) in f.fx.iter().enumerate() {
                let spec = &fx::SPECS[i];
                assert!((0..spec.modes.len() as i32).contains(&st.mode));
                for (j, k) in spec.knobs.iter().enumerate() {
                    assert!(st.k[j] >= k.min && st.k[j] <= k.max, "{} {}", spec.name, k.name);
                }
            }
        }
        assert!(sizes.iter().all(|&c| c > 20), "{sizes:?}");
    }
}

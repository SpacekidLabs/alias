//! ALIAS: a synth made by aliasing on purpose. Its harmonics fold back at a virtual sample
//! rate that moves (VST3 / CLAP / AU). See engine.rs for the sound, editor.rs for the window.

use nih_plug::prelude::*;
use nih_plug_egui::EguiState;
use std::sync::{Arc, RwLock};

mod editor;
mod gesture;
pub mod engine;
pub mod presets;
pub mod tuning;
mod update_check;
pub mod view;

use engine::{Engine, Settings, VoiceMode};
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
    #[persist = "preset"]
    pub preset: Arc<RwLock<String>>,
    #[persist = "editor-state-2"]
    pub editor_state: Arc<EguiState>,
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
            preset: Arc::new(RwLock::new(p.name.to_owned())),
            editor_state: EguiState::from_size(editor::WIDTH as u32, editor::HEIGHT as u32),
        }
    }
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
    #[cfg(feature = "demo")]
    demo_t: u64,
}

impl Default for Alias {
    fn default() -> Self {
        Self {
            params: Arc::new(AliasParams::default()),
            engine: Engine::new(48_000.0, Some(tuning::MtsClient::new())),
            view: Arc::new(view::View::default()),
            #[cfg(feature = "demo")]
            demo_t: 0,
        }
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

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        editor::create(self.params.clone(), self.view.clone())
    }

    fn initialize(&mut self, _layout: &AudioIOLayout, config: &BufferConfig, _context: &mut impl InitContext<Self>) -> bool {
        self.engine.set_sample_rate(config.sample_rate);
        true
    }

    fn reset(&mut self) {
        self.engine.reset();
    }

    fn process(&mut self, buffer: &mut Buffer, _aux: &mut AuxiliaryBuffers, context: &mut impl ProcessContext<Self>) -> ProcessStatus {
        let transport = context.transport();
        let tempo = transport.tempo.unwrap_or(120.0);
        self.engine.set(self.params.settings(tempo));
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

        let mut pos = 0;
        let mut demo = demo_events[..demo_n].iter().peekable();
        let mut event = context.next_event();
        loop {
            let host_next = event.as_ref().map(|e| e.timing() as usize);
            let demo_next = demo.peek().map(|(t, _, _)| *t);
            let next = match (host_next, demo_next) {
                (Some(a), Some(b)) => a.min(b),
                (a, b) => a.or(b).unwrap_or(len),
            }
            .min(len);
            if next > pos {
                self.engine.render(&mut left[pos..next], &mut right[pos..next]);
                pos = next;
            }
            if pos >= len {
                break;
            }
            if demo_next == Some(pos) {
                let (_, note, vel) = *demo.next().unwrap();
                if vel > 0.0 {
                    self.engine.note_on(note, 0, vel);
                } else {
                    self.engine.note_off(note);
                }
                continue;
            }
            match event.take() {
                Some(NoteEvent::NoteOn { note, channel, velocity, .. }) => {
                    if velocity > 0.0 {
                        self.engine.note_on(note, channel, velocity);
                    } else {
                        self.engine.note_off(note);
                    }
                }
                Some(NoteEvent::NoteOff { note, .. }) => self.engine.note_off(note),
                Some(NoteEvent::Choke { note, .. }) => self.engine.choke(Some(note)),
                Some(NoteEvent::MidiCC { cc: 1, value, .. }) => self.engine.wheel = value,
                Some(NoteEvent::MidiCC { cc: 120 | 123, .. }) => self.engine.choke(None),
                Some(_) => {}
                None => break,
            }
            event = context.next_event();
        }

        for i in 0..len {
            let g = output_gain(self.params.output.smoothed.next());
            left[i] = limit(left[i] * g);
            right[i] = limit(right[i] * g);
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

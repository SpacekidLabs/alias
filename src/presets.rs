//! Presets (alias#3): the factory set, built in, and the user's own, saved as JSON in
//! `~/Library/Audio/Presets/SpaceKidLabs/ALIAS` (macOS), `%APPDATA%\Audio\Presets\SpaceKidLabs\ALIAS`
//! (Windows) or `~/.local/share/SpaceKidLabs/ALIAS/Presets` (elsewhere).
//! A preset sets every knob and switch except MTS-ESP, which follows the setup.

use crate::{AliasParams, Mode, RateMode};
use nih_plug::prelude::*;
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Preset {
    pub name: &'static str,
    pub tracked: bool,
    pub rate_hz: f32,
    pub ratio: f32,
    pub env_amt: f32,
    pub env_decay: f32,
    pub lfo_rate: f32,
    pub lfo_sync: bool,
    pub lfo_div: i32,
    pub lfo_depth: f32,
    pub vel_amt: f32,
    pub wheel_amt: f32,
    pub tilt: f32,
    pub spread: f32,
    pub cutoff: f32,
    pub reso: f32,
    pub attack: f32,
    pub decay: f32,
    pub sustain: f32,
    pub release: f32,
    pub glide: f32,
    /// 0 Poly, 1 Mono, 2 Legato.
    pub mode: i32,
    pub output: f32,
}

/// A plain starting point; factory presets change what they need from it.
const BASE: Preset = Preset {
    name: "",
    tracked: false,
    rate_hz: 4400.0,
    ratio: 8.0,
    env_amt: 0.0,
    env_decay: 0.3,
    lfo_rate: 1.0,
    lfo_sync: false,
    lfo_div: 2,
    lfo_depth: 0.0,
    vel_amt: 0.0,
    wheel_amt: 1.0,
    tilt: 0.8,
    spread: 0.4,
    cutoff: 14_000.0,
    reso: 0.1,
    attack: 0.005,
    decay: 0.8,
    sustain: 0.7,
    release: 0.4,
    glide: 0.0,
    mode: 0,
    output: -3.0,
};

pub const FACTORY: [Preset; 21] = [
    // Take A3: the rate follows the note and climbs from 5× to 14× as it rings.
    Preset { name: "Tracked Metal", tracked: true, ratio: 14.0, env_amt: -1.5, env_decay: 2.0, tilt: 0.7,
        attack: 0.01, decay: 1.2, sustain: 0.6, release: 0.5, output: -8.5, ..BASE },
    // Take A1: a slow drift of the rate under a held chord.
    Preset { name: "Slow Fold Pad", rate_hz: 3600.0, lfo_rate: 0.09, lfo_depth: 0.55, tilt: 1.0, spread: 0.7,
        cutoff: 9000.0, attack: 1.5, decay: 2.0, sustain: 0.9, release: 2.2, output: -5.0, ..BASE },
    // Take A2: a broken-chip lead, the rate wobbling at 5 Hz.
    Preset { name: "Wobble Lead", rate_hz: 5200.0, lfo_rate: 5.0, lfo_depth: 0.7, tilt: 0.9, spread: 0.2,
        attack: 0.004, sustain: 0.85, release: 0.15, glide: 0.03, mode: 2, output: 0.0, ..BASE },
    // Take A4: each note's rate drops on the attack; velocity picks the colour.
    Preset { name: "Pluck Bass", rate_hz: 1900.0, env_amt: 0.7, env_decay: 0.08, vel_amt: 1.0, tilt: 0.7,
        spread: 0.15, cutoff: 7000.0, attack: 0.003, decay: 0.25, sustain: 0.0, release: 0.12, mode: 1,
        output: 1.5, ..BASE },
    // Take A5: pitch slides up while the folded harmonics slide down.
    Preset { name: "Up Is Down", rate_hz: 4400.0, tilt: 0.75, attack: 0.2, sustain: 1.0, release: 0.8,
        glide: 1.2, mode: 2, ..BASE },
    Preset { name: "Chip Choir", tracked: true, ratio: 3.1, lfo_rate: 0.3, lfo_depth: 0.08, tilt: 1.1,
        spread: 0.85, attack: 0.4, decay: 1.5, sustain: 0.8, release: 1.4, output: -7.0, ..BASE },
    Preset { name: "Fold Bell", tracked: true, ratio: 7.3, env_amt: -2.0, env_decay: 0.3, tilt: 0.6,
        spread: 0.5, attack: 0.002, decay: 2.5, sustain: 0.0, release: 2.0, output: -12.5, ..BASE },
    Preset { name: "Under Water", rate_hz: 600.0, lfo_rate: 0.2, lfo_depth: 0.3, tilt: 0.6, spread: 0.6,
        cutoff: 2400.0, reso: 0.3, attack: 0.05, sustain: 0.9, release: 0.8, output: -9.5, ..BASE },
    Preset { name: "Zap Lead", rate_hz: 3000.0, env_amt: 3.0, env_decay: 0.06, tilt: 0.8, spread: 0.2,
        attack: 0.002, decay: 0.6, sustain: 0.7, release: 0.2, mode: 1, output: 0.0, ..BASE },
    Preset { name: "Wheel Sweep", rate_hz: 1200.0, wheel_amt: 3.0, tilt: 0.85, attack: 0.02, sustain: 0.9,
        release: 0.5, output: -10.0, ..BASE },
    // Ratio 8: the folds land back on harmonics; a whisper of LFO pulls them off and on.
    Preset { name: "Near Harmonic", tracked: true, ratio: 8.0, lfo_rate: 0.25, lfo_depth: 0.04, tilt: 0.9,
        spread: 0.6, attack: 0.2, sustain: 0.85, release: 1.0, output: -8.5, ..BASE },
    Preset { name: "Synced Stutter", tracked: true, ratio: 5.5, lfo_sync: true, lfo_div: 4, lfo_depth: 1.0,
        tilt: 0.8, spread: 0.5, attack: 0.005, sustain: 0.9, release: 0.3, output: -8.0, ..BASE },
    // Picked by ear 2026-12-14 (NAPKIN "ALIAS · new presets", round 1). OUTPUT puts each one's
    // loudest moment on its test phrase at about −4 dBFS, under the limiter.
    // Keys: rate a little above the harmonics, falls in as each chord rings.
    Preset { name: "Broken Keys", tracked: true, ratio: 6.5, env_amt: -0.8, env_decay: 0.5, tilt: 0.9,
        spread: 0.5, attack: 0.003, decay: 1.4, sustain: 0.35, release: 0.6, output: -7.0, ..BASE },
    // Fixed 400 Hz: low notes stay whole, their upper harmonics fold into grit.
    Preset { name: "Sub Fold", rate_hz: 400.0, tilt: 1.3, spread: 0.0, cutoff: 1800.0, reso: 0.2,
        attack: 0.003, decay: 0.3, sustain: 0.8, release: 0.08, mode: 1, output: 2.0, ..BASE },
    // Starts clean and folds as it opens; harder hits fold more.
    Preset { name: "Tape Brass", rate_hz: 5000.0, env_amt: 1.2, env_decay: 0.25, vel_amt: -0.8, tilt: 0.6,
        spread: 0.35, cutoff: 8000.0, attack: 0.04, decay: 0.6, sustain: 0.75, release: 0.25, output: -8.5,
        ..BASE },
    // A 1/16 synced LFO chops the rate: a sequenced lead from one held note.
    Preset { name: "Sixteenth Lead", rate_hz: 3800.0, lfo_sync: true, lfo_div: 4, lfo_depth: 0.6, tilt: 0.85,
        spread: 0.25, attack: 0.004, sustain: 0.85, release: 0.2, glide: 0.04, mode: 2, output: -1.5, ..BASE },
    // Bass that growls as the mod wheel comes up.
    Preset { name: "Wheel Growl", rate_hz: 900.0, wheel_amt: 2.5, lfo_sync: true, lfo_div: 3, lfo_depth: 0.3,
        tilt: 0.8, spread: 0.1, cutoff: 3500.0, reso: 0.45, attack: 0.003, decay: 0.4, sustain: 0.8,
        release: 0.1, mode: 1, output: 0.0, ..BASE },
    // Soft notes are round, hard ones fold.
    Preset { name: "Touch Bell", rate_hz: 1600.0, vel_amt: 2.0, tilt: 0.7, spread: 0.6, attack: 0.002,
        decay: 1.6, sustain: 0.0, release: 1.2, output: -4.5, ..BASE },
    // A huge, very fast rate drop on every hit, like a chip drum.
    Preset { name: "Chip Kit", rate_hz: 700.0, env_amt: 4.0, env_decay: 0.035, tilt: 0.6, spread: 0.3,
        cutoff: 10000.0, attack: 0.001, decay: 0.14, sustain: 0.0, release: 0.08, output: 0.0, ..BASE },
    // A wide, slow shimmer pad up near ratio 16.
    Preset { name: "Shimmer Fold", tracked: true, ratio: 16.5, lfo_rate: 0.15, lfo_depth: 0.18, tilt: 1.25,
        spread: 1.0, cutoff: 11000.0, attack: 1.0, decay: 2.0, sustain: 0.9, release: 2.5, output: -6.0, ..BASE },
    // The rate climbs slowly through each held chord, so the folds open.
    Preset { name: "Slow Rise", tracked: true, ratio: 18.0, env_amt: -3.0, env_decay: 4.0, tilt: 0.9,
        spread: 0.7, attack: 0.3, decay: 3.0, sustain: 0.9, release: 1.5, output: -8.0, ..BASE },
];

/// LFO divisions when synced: label and beats per cycle.
pub const DIVISIONS: [(&str, f32); 9] = [
    ("1/1", 4.0),
    ("1/2", 2.0),
    ("1/4", 1.0),
    ("1/8", 0.5),
    ("1/16", 0.25),
    ("1/4T", 2.0 / 3.0),
    ("1/8T", 1.0 / 3.0),
    ("1/16T", 1.0 / 6.0),
    ("2/1", 8.0),
];

/// Sets every parameter of `preset`, as one host gesture per parameter.
pub fn apply(setter: &ParamSetter, params: &AliasParams, preset: &Preset) {
    apply_named(setter, params, preset, preset.name);
}

/// A user's preset: a name and the same values.
#[derive(Clone, Debug, PartialEq)]
pub struct Saved {
    pub name: String,
    pub values: Preset,
}

fn set<P: Param>(setter: &ParamSetter, p: &P, v: P::Plain) {
    crate::gesture::set(setter, p, v);
}

fn mode_of(i: i32) -> Mode {
    match i {
        1 => Mode::Mono,
        2 => Mode::Legato,
        _ => Mode::Poly,
    }
}

/// Sets every parameter of `preset` and remembers `name` as the current preset.
pub fn apply_named(setter: &ParamSetter, p: &AliasParams, v: &Preset, name: &str) {
    set(setter, &p.rate_mode, if v.tracked { RateMode::Tracked } else { RateMode::Fixed });
    set(setter, &p.rate_hz, v.rate_hz);
    set(setter, &p.ratio, v.ratio);
    set(setter, &p.env_amt, v.env_amt);
    set(setter, &p.env_decay, v.env_decay);
    set(setter, &p.lfo_rate, v.lfo_rate);
    set(setter, &p.lfo_sync, v.lfo_sync);
    set(setter, &p.lfo_div, v.lfo_div);
    set(setter, &p.lfo_depth, v.lfo_depth);
    set(setter, &p.vel_amt, v.vel_amt);
    set(setter, &p.wheel_amt, v.wheel_amt);
    set(setter, &p.tilt, v.tilt);
    set(setter, &p.spread, v.spread);
    set(setter, &p.cutoff, v.cutoff);
    set(setter, &p.reso, v.reso);
    set(setter, &p.attack, v.attack);
    set(setter, &p.decay, v.decay);
    set(setter, &p.sustain, v.sustain);
    set(setter, &p.release, v.release);
    set(setter, &p.glide, v.glide);
    set(setter, &p.mode, mode_of(v.mode));
    set(setter, &p.output, v.output);
    if let Ok(mut current) = p.preset.write() {
        *current = name.to_owned();
    }
}

/// The knobs as they are now.
pub fn capture(p: &AliasParams) -> Preset {
    Preset {
        name: "",
        tracked: p.rate_mode.value() == RateMode::Tracked,
        rate_hz: p.rate_hz.value(),
        ratio: p.ratio.value(),
        env_amt: p.env_amt.value(),
        env_decay: p.env_decay.value(),
        lfo_rate: p.lfo_rate.value(),
        lfo_sync: p.lfo_sync.value(),
        lfo_div: p.lfo_div.value(),
        lfo_depth: p.lfo_depth.value(),
        vel_amt: p.vel_amt.value(),
        wheel_amt: p.wheel_amt.value(),
        tilt: p.tilt.value(),
        spread: p.spread.value(),
        cutoff: p.cutoff.value(),
        reso: p.reso.value(),
        attack: p.attack.value(),
        decay: p.decay.value(),
        sustain: p.sustain.value(),
        release: p.release.value(),
        glide: p.glide.value(),
        mode: match p.mode.value() {
            Mode::Poly => 0,
            Mode::Mono => 1,
            Mode::Legato => 2,
        },
        output: p.output.value(),
    }
}

const EXTENSION: &str = "json";
const MODES: [&str; 3] = ["poly", "mono", "legato"];
/// Larger files are not presets.
const MAX_FILE: u64 = 64 * 1024;

pub fn to_json(name: &str, p: &Preset) -> String {
    let v = serde_json::json!({
        "plugin": "ALIAS",
        "name": name,
        "rate_mode": if p.tracked { "tracked" } else { "fixed" },
        "rate_hz": p.rate_hz,
        "ratio": p.ratio,
        "env_amt": p.env_amt,
        "env_decay": p.env_decay,
        "lfo_rate": p.lfo_rate,
        "lfo_sync": p.lfo_sync,
        "lfo_div": p.lfo_div,
        "lfo_depth": p.lfo_depth,
        "vel_amt": p.vel_amt,
        "wheel_amt": p.wheel_amt,
        "tilt": p.tilt,
        "spread": p.spread,
        "cutoff": p.cutoff,
        "reso": p.reso,
        "attack": p.attack,
        "decay": p.decay,
        "sustain": p.sustain,
        "release": p.release,
        "glide": p.glide,
        "mode": MODES[p.mode.clamp(0, 2) as usize],
        "output": p.output,
    });
    serde_json::to_string_pretty(&v).unwrap_or_default()
}

/// Reads a preset file; values missing or out of range fall back to the plain base, clamped to the knobs' ranges.
pub fn from_json(text: &str) -> Option<Saved> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    let name = v.get("name")?.as_str()?.trim().to_owned();
    if name.is_empty() {
        return None;
    }
    let b = BASE;
    let num = |key: &str, default: f32, lo: f32, hi: f32| -> f32 {
        v.get(key).and_then(|x| x.as_f64()).map(|x| x as f32).filter(|x| x.is_finite()).unwrap_or(default).clamp(lo, hi)
    };
    let mode = match v.get("mode").and_then(|m| m.as_str()) {
        Some("mono") => 1,
        Some("legato") => 2,
        _ => 0,
    };
    let values = Preset {
        name: "",
        tracked: v.get("rate_mode").and_then(|c| c.as_str()) == Some("tracked"),
        rate_hz: num("rate_hz", b.rate_hz, 100.0, 20_000.0),
        ratio: num("ratio", b.ratio, 1.05, 40.0),
        env_amt: num("env_amt", b.env_amt, -4.0, 4.0),
        env_decay: num("env_decay", b.env_decay, 0.005, 5.0),
        lfo_rate: num("lfo_rate", b.lfo_rate, 0.05, 20.0),
        lfo_sync: v.get("lfo_sync").and_then(|x| x.as_bool()).unwrap_or(false),
        lfo_div: num("lfo_div", b.lfo_div as f32, 0.0, (DIVISIONS.len() - 1) as f32).round() as i32,
        lfo_depth: num("lfo_depth", b.lfo_depth, 0.0, 3.0),
        vel_amt: num("vel_amt", b.vel_amt, -2.0, 2.0),
        wheel_amt: num("wheel_amt", b.wheel_amt, -4.0, 4.0),
        tilt: num("tilt", b.tilt, 0.3, 2.0),
        spread: num("spread", b.spread, 0.0, 1.0),
        cutoff: num("cutoff", b.cutoff, 100.0, 20_000.0),
        reso: num("reso", b.reso, 0.0, 1.0),
        attack: num("attack", b.attack, 0.001, 5.0),
        decay: num("decay", b.decay, 0.01, 10.0),
        sustain: num("sustain", b.sustain, 0.0, 1.0),
        release: num("release", b.release, 0.005, 10.0),
        glide: num("glide", b.glide, 0.0, 2.0),
        mode,
        output: num("output", b.output, -24.0, 12.0),
    };
    Some(Saved { name, values })
}

/// A name with no path characters or control characters, at most 40 characters.
pub fn clean_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .take(40)
        .collect();
    cleaned.trim().trim_matches('.').trim().to_owned()
}

/// An absolute path from the environment.
fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}

/// The home folder other hosts see. A sandboxed Mac host (GarageBand) sets HOME to its
/// container, `~/Library/Containers/<app>/Data`; presets saved there would not show up in any
/// other host, so the real home is used whenever the sandbox lets the plugin see its
/// `Library/Audio`.
fn mac_home(home: PathBuf) -> PathBuf {
    let in_container = home.ends_with("Data")
        && home
            .ancestors()
            .nth(2)
            .is_some_and(|c| c.ends_with("Library/Containers"));
    match home.ancestors().nth(4) {
        Some(real) if in_container && real.join("Library/Audio").is_dir() => real.to_path_buf(),
        _ => home,
    }
}

/// The data folder other hosts see. Inside a Flatpak, XDG_DATA_HOME is the app's own
/// `~/.var/app/<id>/data`; presets saved there would not show up in other hosts, so the
/// host's folder is used whenever the sandbox lets the plugin see it.
fn linux_data_home() -> Option<PathBuf> {
    let home_data = || env_path("HOME").map(|h| h.join(".local/share"));
    if std::env::var_os("FLATPAK_ID").is_some() {
        if let Some(host) = env_path("HOST_XDG_DATA_HOME")
            .or_else(home_data)
            .filter(|d| d.is_dir())
        {
            return Some(host);
        }
    }
    env_path("XDG_DATA_HOME").or_else(home_data)
}

/// Windows can't make a file whose name up to the first dot is CON, PRN, AUX, NUL, COM1–COM9
/// or LPT1–LPT9, whatever follows; such a name gets a `_` in front.
fn windows_safe(stem: &str) -> String {
    let first = stem.split('.').next().unwrap_or_default();
    let first = first.trim_end().to_ascii_uppercase();
    let numbered = first.len() == 4
        && (first.starts_with("COM") || first.starts_with("LPT"))
        && matches!(first.as_bytes()[3], b'1'..=b'9');
    if numbered || matches!(first.as_str(), "CON" | "PRN" | "AUX" | "NUL") {
        format!("_{stem}")
    } else {
        stem.to_owned()
    }
}

fn user_folder() -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        env_path("HOME").map(|h| mac_home(h).join("Library/Audio/Presets/SpaceKidLabs/ALIAS"))
    } else if cfg!(target_os = "windows") {
        env_path("APPDATA")
            .map(|a| a.join("Audio").join("Presets"))
            .or_else(|| env_path("USERPROFILE").map(|u| u.join("AppData").join("Roaming").join("Audio").join("Presets")))
            .map(|p| p.join("SpaceKidLabs").join("ALIAS"))
    } else {
        linux_data_home().map(|d| d.join("SpaceKidLabs/ALIAS/Presets"))
    }
}

/// The user's presets on disk, sorted by name.
pub struct Library {
    dir: Option<PathBuf>,
    pub entries: Vec<(Saved, PathBuf)>,
}

impl Library {
    pub fn user() -> Self {
        Self::at_dir(user_folder())
    }

    pub fn at(dir: impl Into<PathBuf>) -> Self {
        Self::at_dir(Some(dir.into()))
    }

    fn at_dir(dir: Option<PathBuf>) -> Self {
        let mut lib = Self { dir, entries: Vec::new() };
        lib.refresh();
        lib
    }

    pub fn refresh(&mut self) {
        self.entries.clear();
        let Some(files) = self.dir.as_ref().and_then(|d| fs::read_dir(d).ok()) else { return };
        for path in files.flatten().map(|f| f.path()) {
            let ok = path.extension().is_some_and(|e| e == EXTENSION)
                && fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() <= MAX_FILE);
            if let Some(saved) = ok.then(|| fs::read_to_string(&path).ok().and_then(|t| from_json(&t))).flatten() {
                self.entries.push((saved, path));
            }
        }
        self.entries.sort_by_key(|(s, _)| s.name.to_lowercase());
    }

    /// Saves under `name` (replacing a preset of that name) and returns the name used.
    /// Factory names are taken.
    pub fn save(&mut self, name: &str, values: &Preset) -> Option<String> {
        let name = clean_name(name);
        if name.is_empty() || FACTORY.iter().any(|f| f.name.eq_ignore_ascii_case(&name)) {
            return None;
        }
        let dir = self.dir.clone()?;
        let stem = if cfg!(windows) { windows_safe(&name) } else { name.clone() };
        let path = dir.join(format!("{stem}.{EXTENSION}"));
        // Written beside the target first, so a failed save leaves the old preset whole.
        let partial = path.with_extension("partial");
        if fs::create_dir_all(&dir).and_then(|_| fs::write(&partial, to_json(&name, values))).is_err() {
            let _ = fs::remove_file(&partial);
            return None;
        }
        if let Some((_, old)) = self.entries.iter().find(|(s, _)| s.name.eq_ignore_ascii_case(&name)) {
            let _ = fs::remove_file(old);
        }
        if fs::rename(&partial, &path).is_err() {
            let _ = fs::remove_file(&partial);
            return None;
        }
        self.refresh();
        Some(name)
    }

    /// Deletes the preset's file. Returns whether it went.
    pub fn delete(&mut self, name: &str) -> bool {
        let Some((_, path)) = self.entries.iter().find(|(s, _)| s.name == name) else { return false };
        let gone = fs::remove_file(path).is_ok();
        self.refresh();
        gone
    }
}

/// A random but playable setting, from `r` (0..1 values).
pub fn random(mut r: impl FnMut() -> f32, name: &'static str) -> Preset {
    let tracked = r() > 0.5;
    let pluck = r() > 0.6;
    Preset {
        name,
        tracked,
        rate_hz: 500.0 * (12_000.0f32 / 500.0).powf(r()),
        ratio: 1.5 * (24.0f32 / 1.5).powf(r()),
        env_amt: if r() > 0.5 { (r() - 0.5) * 5.0 } else { 0.0 },
        env_decay: 0.03 * (2.0f32 / 0.03).powf(r()),
        lfo_rate: 0.08 * (8.0f32 / 0.08).powf(r()),
        lfo_sync: false,
        lfo_div: 2,
        lfo_depth: if r() > 0.4 { r() * r() * 1.2 } else { 0.0 },
        vel_amt: (r() - 0.5) * 1.5,
        wheel_amt: 1.0 + r() * 2.0,
        tilt: 0.5 + 0.9 * r(),
        spread: r(),
        cutoff: 2500.0 * (16_000.0f32 / 2500.0).powf(r()),
        reso: 0.4 * r(),
        attack: if pluck { 0.003 } else { 0.005 * (1.5f32 / 0.005).powf(r()) },
        decay: 0.15 * (3.0f32 / 0.15).powf(r()),
        sustain: if pluck { 0.0 } else { 0.5 + 0.5 * r() },
        release: 0.1 * (2.0f32 / 0.1).powf(r()),
        glide: if r() > 0.7 { 0.05 + 0.6 * r() } else { 0.0 },
        mode: 0,
        output: -4.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_reserved_names_get_a_prefix() {
        assert_eq!(windows_safe("con"), "_con");
        assert_eq!(windows_safe("Nul.old"), "_Nul.old");
        assert_eq!(windows_safe("COM7"), "_COM7");
        assert_eq!(windows_safe("COM0"), "COM0");
        assert_eq!(windows_safe("Console"), "Console");
        assert_eq!(windows_safe("Ñandú"), "Ñandú");
    }

    #[test]
    fn a_mac_sandbox_container_leads_back_to_the_real_home() {
        let real = std::env::temp_dir().join(format!("skl-home-{}", std::process::id()));
        let container = real.join("Library/Containers/com.apple.garageband10/Data");
        fs::create_dir_all(&container).unwrap();
        assert_eq!(mac_home(container.clone()), container, "no Library/Audio to see");
        fs::create_dir_all(real.join("Library/Audio")).unwrap();
        assert_eq!(mac_home(container), real);
        assert_eq!(mac_home(real.clone()), real);
        let _ = fs::remove_dir_all(&real);
    }

    #[test]
    fn a_preset_survives_json() {
        for p in FACTORY {
            let back = from_json(&to_json("Mine", &p)).unwrap();
            assert_eq!(back.name, "Mine");
            assert_eq!(back.values, Preset { name: "", ..p }, "{}", p.name);
        }
    }

    #[test]
    fn bad_values_are_clamped_and_bad_names_refused() {
        let s = from_json(r#"{"name":"x","ratio":99,"tilt":0,"rate_mode":"tracked","mode":"legato"}"#).unwrap();
        assert_eq!((s.values.ratio, s.values.tilt, s.values.tracked, s.values.mode), (40.0, 0.3, true, 2));
        assert!(from_json(r#"{"name":"  "}"#).is_none());
        assert_eq!(clean_name("../a/b:c "), "abc");
    }

    #[test]
    fn save_list_replace_delete() {
        let dir = std::env::temp_dir().join(format!("alias-presets-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut lib = Library::at(&dir);
        assert!(lib.entries.is_empty());
        assert_eq!(lib.save("Mine", &FACTORY[3]).as_deref(), Some("Mine"));
        assert_eq!(lib.save("Fold Bell", &FACTORY[3]), None, "factory names are taken");
        lib.save("mine", &FACTORY[4]);
        assert_eq!(lib.entries.len(), 1, "same name replaces");
        assert_eq!(lib.entries[0].0.values.glide, FACTORY[4].glide);
        assert!(lib.delete("mine"));
        assert!(lib.entries.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn factory_values_sit_in_range() {
        for p in FACTORY {
            let back = from_json(&to_json(p.name, &p)).unwrap().values;
            assert_eq!(back, Preset { name: "", ..p }, "{} out of range", p.name);
        }
    }
}

/// The engine settings a preset gives (for tests and renders; the plugin reads its params).
pub fn settings(p: &Preset, tempo: f32) -> crate::engine::Settings {
    use crate::engine::{Settings, VoiceMode};
    let lfo_hz = if p.lfo_sync {
        tempo / 60.0 / DIVISIONS[p.lfo_div.clamp(0, DIVISIONS.len() as i32 - 1) as usize].1
    } else {
        p.lfo_rate
    };
    Settings {
        tracked: p.tracked,
        rate_hz: p.rate_hz,
        ratio: p.ratio,
        env_amt: p.env_amt,
        env_decay: p.env_decay,
        lfo_hz,
        lfo_depth: p.lfo_depth,
        vel_amt: p.vel_amt,
        wheel_amt: p.wheel_amt,
        tilt: p.tilt,
        spread: p.spread,
        cutoff: p.cutoff,
        reso: p.reso,
        attack: p.attack,
        decay: p.decay,
        sustain: p.sustain,
        release: p.release,
        glide: p.glide,
        mode: [VoiceMode::Poly, VoiceMode::Mono, VoiceMode::Legato][p.mode.clamp(0, 2) as usize],
        mts: false,
    }
}

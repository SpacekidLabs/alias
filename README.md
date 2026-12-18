# ALIAS

**A synth made by aliasing on purpose: its harmonics fold back at a virtual sample rate that moves.**

A VST3 / CLAP / AU instrument by SpaceKidLabs, written in Rust with nih-plug.

![ALIAS's SYNTH tab](docs/editor.png)

![ALIAS's FX tab](docs/editor-fx.png)

![ALIAS's MOD tab](docs/editor-mod.png)

The manual: [spacekidlabs.com/tools/alias/manual](https://spacekidlabs.com/tools/alias/manual)

## How it works

Every note is a stack of harmonics at 1, 2, 3… times its pitch (a saw, or one of seven other waves). ALIAS plays them as if through a sampler
running at a low **virtual sample rate**. Any harmonic above half that rate folds back down, bouncing
between 0 Hz and rate/2 (`x = k·f mod rate`, and above rate/2 it becomes `rate − x`). Each harmonic
is its own sine with its own phase, so the folding never clicks. The virtual rate never goes above
the real one, so nothing aliases for real on top.

As the rate moves, the harmonics slide, bounce off the walls and cross each other. The strip across
the window shows it: one bar per harmonic, where it lands after folding and as tall as it is loud.
Red bars landed straight, blue ones bounced back off a wall.

- **Fixed**: the rate is set in Hz, so every note folds differently. Glide a note up and the folded
  harmonics slide *down*.
- **Tracked**: the rate is a multiple of the note, so every key has the same colour. Whole-number
  ratios fold back onto harmonics; in-between ratios sound like metal.
- The rate is moved in octaves by a per-note **envelope**, an **LFO** (free or synced to the host),
  **velocity** and the **mod wheel**.
- **Tilt** (bright ↔ dark), **Spread** (harmonics panned apart), a **low-pass** filter, an ADSR,
  **Glide**, and **Poly / Mono / Legato**.
- **MTS-ESP**: notes follow an MTS-ESP master's tuning.
- **Eight waves**: SAW, SQUARE, TRIANGLE, PULSE, ORGAN, OCTAVES, HOLLOW, or DRAWN (draw your own harmonics).
- **FX tab**: five slots for DIODE, PHASER, CHORUS, DELAY and REVERB, empty by default.
- **MOD tab**: LFO, ENV, STEPS, RANDOM, VELOCITY, KEY, WHEEL and PRESSURE on any knob.
- 21 factory presets, your own presets (Save), Random (with locks for the FX and MOD tabs), and a
  fully resizable window (drag the corner).

## Build

```sh
cargo xtask bundle alias --release   # target/bundled/ALIAS.vst3 and ALIAS.clap
scripts/bundle-au.py                 # target/bundled/ALIAS.component (macOS)
scripts/make-pkg.sh                  # universal macOS installer
cargo test --release                 # ALIAS_RENDER_DIR=… also writes every preset as a WAV
```

`cargo run --release --features demo --bin alias-demo` opens the editor as a standalone app that
plays itself.

## License

GPL-3.0-or-later. Third-party parts: see [THIRD_PARTY.md](THIRD_PARTY.md).

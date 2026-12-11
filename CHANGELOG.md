# Changelog

## 0.1.0 (unreleased)

The first public release of ALIAS, a synth made by aliasing on purpose. Every note is a saw whose harmonics fold back down at a virtual sample rate that moves, so they slide, bounce off the walls and cross each other.

- **RATE:** *Fixed* sets the virtual rate in Hz, so every note folds differently. *Tracked* sets it as a multiple of the note, so every key has the same colour: whole numbers fold back onto harmonics, in between sounds like metal.
- The rate moves in octaves with a per-note *Env* (and *Env Decay*), an *LFO* (free or synced to the host), *Velocity* and the mod *Wheel*.
- **TONE:** *Tilt* (bright to dark), *Spread* (harmonics panned apart), and a low-pass *Cutoff* with *Reso*.
- **PLAY:** an ADSR, *Glide* and *Output*, and *Poly*, *Mono* or *Legato*.
- A strip of folded bars shows where every harmonic lands: red landed straight, blue bounced back.
- MTS-ESP: notes follow an MTS-ESP master's tuning.
- 12 factory presets, your own saved with *Save*, and *Random*.
- A resizable window, and a banner when a newer version is out.
- VST3, CLAP and AU (macOS 11 or later, Apple Silicon and Intel).

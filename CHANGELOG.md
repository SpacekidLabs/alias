# Changelog

## 0.1.2 (2026-12-13)

- macOS: clicks reach the buttons in hosts that don't send the plugin mouse moves (Cubase): a click now reads where the mouse is itself.
- The installer removes older ALIAS copies from your own Plug-Ins folder (~/Library/Audio/Plug-Ins), so your DAW can only load the new one.

## 0.1.1 (2026-12-13)

- macOS: buttons work in Cubase. A click counted twice there, so switches went on and straight back off.
- *Output* goes all the way down to silence (it stopped at −24 dB).

## 0.1.0 (2026-12-11)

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

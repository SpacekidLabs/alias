# Changelog

## 0.2.1 (2026-12-15)

Preset fixes.

- The preset menu stays inside the window with many presets of your own: Yours shows as many as fit, and ‹ › (or the mouse wheel) page through the rest. Before, the list ran off the right edge and presets after the 22nd did not show.
- Presets are saved in the same folder in sandboxed hosts (GarageBand) and Flatpak hosts.
- Windows: names like CON or COM1 can be saved.
- Replacing a preset writes the new one first, so a failed save keeps the old one.
- The update banner asks for this system's build.

## 0.2.0 (2026-12-14)

Nine new factory presets, 21 in all.

- Broken Keys, Sub Fold, Tape Brass, Sixteenth Lead, Wheel Growl, Touch Bell, Chip Kit, Shimmer Fold and Slow Rise.
- The preset menu shows the factory presets in two columns, so it still fits the window.

## 0.1.4 (2026-12-13)

Buttons work in Cubase (macOS).

- Every button, switch and preset changes the sound in Cubase. Cubase didn't pass on a change that started and ended in the same instant, so presets only changed their name and switches did nothing. Now every change stays open a moment, like a short knob turn.
- Cubase also kept the mouse release from the plugin, and buttons act on release. ALIAS now notices the button is up and finishes the click itself.
- A click is placed where the mouse is, even if the host sent no mouse moves.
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

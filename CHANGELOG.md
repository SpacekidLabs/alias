# Changelog

## 0.3.3 (2026-12-30)

Fixes only. The sound is the same, and your projects and presets work as before.

- Clicking, scrolling, typing or closing the window at the exact moment a knob moves can no longer crash the DAW.
- In the AU (Logic Pro, GarageBand, Ableton Live), the DAW now shows the right knob values after a project loads. Before, it could show the ones from before. The sound was right all along.
- In the AU, knob moves from the DAW always arrive. Before, some could get lost while sound was playing, one made just before saving could be missing from the project, and one made just before loading could change the loaded project.
- Removing the plugin while it still has work waiting in the background can no longer crash the DAW. This was mostly a risk in the VST3 on Linux.
- The open window uses less CPU when nothing moves.
- On rare occasions, letters or digits in the window could stay invisible. They now come back by themselves.

## 0.3.2 (2026-12-23)

A fix for the preset list. The sound is the same.

- The × beside one of your presets in the preset list deletes it. Before, it loaded that preset and deleted nothing (#21).

## 0.3.1 (2026-12-22)

Fixes for the AU (Logic Pro, GarageBand, Ableton Live). The sound is the same.

- The AU opens its window when the VST3 is loaded in the same session (#20). Before, it stayed without a window.
- The AU no longer crashes when a host asks for a control's current value as text.

## 0.3.0 (2026-12-18)

An FX tab, a MOD tab, eight oscillator waves, and lighter preset changes and CPU.

FX tab: five slots after the synth, empty until you add something.

- SYNTH | FX tabs under the spectrum; the FX tab shows how many effects are in.
- "+ add effect" on an empty slot lists the five free SpaceKidLabs effects: DIODE, PHASER, CHORUS, DELAY, REVERB. Each can be in one slot.
- A strip has its mode, main knob, three small knobs, MIX, an on dot and × (remove). Drag a strip's number onto another slot to swap them.
- The engines are MULTI's own copies (engines/FROM.txt), with its CPU work and level makeup.
- The sound runs slot 1 to 5 after OUTPUT and before the limiter, 6 dB lower inside the rack (ALIAS peaks hotter than the level MULTI's effects were tuned for) and back up after it. With nothing in a slot, ALIAS sounds bit for bit as before.
- Presets carry the FX tab: loading one sets the rack (factory presets: empty), Random makes a new rack (often none, up to three). LOCK FX keeps yours.
- DIODE's auto-gain glides instead of stepping when its knobs or a MOD route move (from ODD DIODE 0.0.3).
- Synced rates run slow to fast: the LFO's Sync divisions (2/1 1/1 1/2 1/4 1/4T 1/8 1/8T 1/16 1/16T, was 1/1 … 1/16 then the triplets then 2/1) and the MOD tab's rates (8 BARS … 1/16, was the other way). Old sessions and preset files keep the rate they had.
- The spectrum strip has no text now (no Hz labels, no rate line, no harmonic numbers); the bars use the whole strip.
- PHASER joins the FX tab (MULTI 0.0.38 made it free): FREE / SYNC / HITS, DEPTH, CENTRE, FEEDBK, DRIFT, MIX, with PHASER 0.0.2's signature sound. Old sessions, presets and MOD routes keep their effects.
- An effect added to a slot opens at its default settings, not where it was last left.
- Lighter preset changes: a preset (and Random) sends the DAW only the controls that change, not all ~120 (each one is an undo step, an automation point and a redraw in the host). Switching between factory presets now sends about 10–24.
- Lighter on CPU, same sound: the synth works on 8 harmonics at once (SIMD), and harmonics a wave leaves silent (SQUARE's even ones, most of ORGAN's and OCTAVES') skip their sine. An 8-note chord costs about a third of what it did (every factory preset within −124 dB of before: float rounding). The window redraws 30 times a second while no note plays (60 while playing).
- Lighter controls: header buttons 30 high, soft grey fills without outlines, a blue pill on the choice; SYNTH, FX and MOD in one joined control.
- Eight waves for the oscillator: SAW (as before), SQUARE, TRIANGLE, PULSE, ORGAN, OCTAVES, HOLLOW and DRAWN. TONE shows the wave's harmonics: step with ‹ ›, click the name for the list, drag across the bars to draw your own. Each wave is a recipe of the 40 harmonics, so it still folds; TILT tilts any wave. Presets and Random carry the wave.
- A MOD tab: LFO, ENV (per note), STEPS (draw them), RANDOM (per note or timed), and what you play: VELOCITY, KEY, WHEEL, PRESSURE. "+ target" lists every knob by RATE, TONE, PLAY and each FX slot; a moved knob shows a dashed ring and the source's number. Shared by all notes, updated every 32 samples.
- Presets carry the MOD tab too (Random keeps your routes). LOCK MOD keeps yours.
- Changes that aren't knobs (FX slots, the drawn wave, STEPS, the locks, a saved preset's name, loading a preset) now tell the DAW the project changed, so it asks to save them.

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

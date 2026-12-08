//! ALIAS's editor (alias#2), look C "Riso" picked from the mockups: cream paper, red and blue
//! inks printed slightly out of register, rounded shapes, Space Grotesk.
//!
//! The big strip is the folding corridor: 0 Hz on the left wall, half the virtual rate on the
//! right. Every row is one harmonic (1st at the top), drawn where it lands after folding, so the
//! line through them zigzags between the walls and you watch the harmonics bounce and cross as
//! the rate moves. Silent, it shows what the knobs would do to an A2; playing, the newest note.
//! Laid out at 1160 × 780 and zoomed to the window.

use crate::engine::{fold, Shown, MIN_RATE};
use crate::presets::{self, Library, FACTORY};
use crate::update_check::{BannerStyle, UpdateCheck};
use crate::view::View;
use crate::{AliasParams, Mode, RateMode};
use nih_plug::prelude::*;
use nih_plug_egui::{create_egui_editor, egui::*, EguiState};
use std::{f32::consts::PI, sync::Arc, time::Duration};

const PAPER: Color32 = Color32::from_rgb(243, 236, 220);
const BLUE: Color32 = Color32::from_rgb(31, 58, 168);
const RED: Color32 = Color32::from_rgb(255, 74, 61);
/// Blue printed over red.
const DARK: Color32 = Color32::from_rgb(52, 30, 78);
/// Paper with a red tint (the corridor) and a blue one (the groups).
const PINK: Color32 = Color32::from_rgb(244, 220, 204);
const GREY: Color32 = Color32::from_rgb(228, 224, 216);
const HOVER: Color32 = Color32::from_rgb(214, 214, 222);

pub const WIDTH: f32 = 1160.;
pub const HEIGHT: f32 = 780.;
const MIN_WIDTH: f32 = 812.;
const MAX_WIDTH: f32 = 2320.;

/// Harmonics drawn in the corridor (the sound uses 40).
const ROWS: usize = 24;
/// The note shown while nothing plays: A2.
const REST_PITCH: f32 = 110.0;
const USER_ROWS: usize = 24;

struct Ui_ {
    menu: bool,
    rng: u32,
    library: Library,
    naming: Option<String>,
    /// The live rate, eased so the dots glide rather than jump between frames.
    rate: f32,
    pitch: f32,
    level: f32,
}

impl Default for Ui_ {
    fn default() -> Self {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(1);
        Self {
            menu: false,
            rng: seed | 1,
            library: Library::user(),
            naming: None,
            rate: 0.0,
            pitch: REST_PITCH,
            level: 0.0,
        }
    }
}

impl Ui_ {
    fn rand(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        x as f32 / u32::MAX as f32
    }
}

pub fn create(p: Arc<AliasParams>, view: Arc<View>) -> Option<Box<dyn Editor>> {
    let window = p.editor_state.clone();
    create_egui_editor(
        p.editor_state.clone(),
        (Ui_::default(), UpdateCheck::new("alias", "ALIAS", env!("CARGO_PKG_VERSION"))),
        |ctx, _| style(ctx),
        move |ctx, setter, (state, update)| {
            ctx.request_repaint_after(Duration::from_millis(16));
            let zoom = zoom_for(window.size().0);
            if (ctx.zoom_factor() - zoom).abs() > f32::EPSILON {
                ctx.set_zoom_factor(zoom);
            }
            let live = view.shown();
            let voices = view.voices();
            let mts = view.mts();
            CentralPanel::default()
                .frame(Frame::NONE.fill(PAPER))
                .show(ctx, |ui| show(ui, setter, &p, state, live, voices, mts));
            resize_corner(ctx, &window);
            update.show(ctx, BannerStyle { fill: PAPER, ink: BLUE, accent: RED, line: BLUE });
        },
    )
}

fn style(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "grotesk".into(),
        Arc::new(FontData::from_static(include_bytes!("../assets/fonts/space-grotesk-latin-700-normal.ttf"))),
    );
    // Everything in Space Grotesk; egui's own fonts stay behind for arrows and the like.
    for fam in [FontFamily::Proportional, FontFamily::Monospace] {
        fonts.families.entry(fam).or_default().insert(0, "grotesk".into());
    }
    ctx.set_fonts(fonts);

    let mut style = (*ctx.style()).clone();
    style.visuals = Visuals::light();
    style.visuals.override_text_color = Some(BLUE);
    style.visuals.panel_fill = PAPER;
    style.visuals.window_fill = PAPER;
    style.visuals.window_stroke = Stroke::new(2., BLUE);
    style.visuals.window_corner_radius = CornerRadius::same(12);
    style.visuals.menu_corner_radius = CornerRadius::same(12);
    for w in [
        &mut style.visuals.widgets.inactive,
        &mut style.visuals.widgets.hovered,
        &mut style.visuals.widgets.active,
        &mut style.visuals.widgets.noninteractive,
    ] {
        w.corner_radius = CornerRadius::same(10);
        w.bg_fill = PAPER;
        w.weak_bg_fill = PAPER;
        w.bg_stroke = Stroke::new(2., BLUE);
        w.fg_stroke = Stroke::new(1.5, BLUE);
    }
    style.visuals.selection.bg_fill = PINK;
    ctx.set_style(style);
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
}

fn font(size: f32) -> FontId {
    FontId::proportional(size)
}

fn text(ui: &Ui, pos: Pos2, align: Align2, s: impl ToString, size: f32, color: Color32) {
    ui.painter().text(pos, align, s, font(size), color);
}

/// A rounded button. `on` fills it with blue.
fn pill(ui: &mut Ui, r: Rect, label: &str, on: bool, id: &str) -> Response {
    let resp = ui.interact(r, ui.id().with(id), Sense::click());
    let radius = (r.height() / 2.) as u8;
    let fill = if on {
        BLUE
    } else if resp.hovered() {
        HOVER
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(r, radius, fill);
    ui.painter().rect_stroke(r, radius, Stroke::new(2.5, BLUE), StrokeKind::Inside);
    text(ui, r.center(), Align2::CENTER_CENTER, label, 15., if on { PAPER } else { BLUE });
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// A row of joined rounded buttons; returns the one clicked.
fn segments(ui: &mut Ui, r: Rect, labels: &[&str], on: usize, id: &str) -> Option<usize> {
    let n = labels.len();
    let w = r.width() / n as f32;
    let radius = (r.height() / 2.) as u8;
    let mut clicked = None;
    for (i, label) in labels.iter().enumerate() {
        let cell = Rect::from_min_size(r.min + vec2(w * i as f32, 0.), vec2(w, r.height()));
        let resp = ui.interact(cell, ui.id().with(id).with(i), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let corners = CornerRadius {
            nw: if i == 0 { radius } else { 0 },
            sw: if i == 0 { radius } else { 0 },
            ne: if i == n - 1 { radius } else { 0 },
            se: if i == n - 1 { radius } else { 0 },
        };
        let fill = if i == on {
            BLUE
        } else if resp.hovered() {
            HOVER
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(cell, corners, fill);
        text(ui, cell.center(), Align2::CENTER_CENTER, label, 15., if i == on { PAPER } else { BLUE });
        if resp.clicked() {
            clicked = Some(i);
        }
    }
    ui.painter().rect_stroke(r, radius, Stroke::new(2.5, BLUE), StrokeKind::Inside);
    for i in 1..n {
        let x = r.min.x + w * i as f32;
        ui.painter().line_segment([pos2(x, r.min.y), pos2(x, r.max.y)], Stroke::new(2.5, BLUE));
    }
    clicked
}

fn set<P: Param>(setter: &ParamSetter, p: &P, v: P::Plain) {
    setter.begin_set_parameter(p);
    setter.set_parameter(p, v);
    setter.end_set_parameter(p);
}

/// A knob: a red disc printed a little off its blue outline, a blue pointer, the name and
/// the value under it. Drag or scroll; Shift for fine; double-click resets.
fn knob<P: Param>(ui: &mut Ui, setter: &ParamSetter, p: &P, center: Pos2, label: &str, hint: &str) {
    let rect = Rect::from_center_size(center + vec2(0., 20.), vec2(92., 96.));
    let response = ui.interact(rect, ui.id().with(p.name()), Sense::click_and_drag());
    let drag_id = response.id.with("drag");
    if response.drag_started() {
        setter.begin_set_parameter(p);
        let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(center);
        ui.data_mut(|d| d.insert_temp(drag_id, (p.unmodulated_normalized_value(), origin)));
    }
    if response.dragged() || response.drag_stopped() {
        let sens = if ui.input(|i| i.modifiers.shift) { 0.0008 } else { 0.005 };
        if let (Some((value, prev)), Some(pos)) =
            (ui.data(|d| d.get_temp::<(f32, Pos2)>(drag_id)), response.interact_pointer_pos())
        {
            let delta = pos - prev;
            let value = (value + (delta.x - delta.y) * sens).clamp(0., 1.);
            setter.set_parameter_normalized(p, value);
            ui.data_mut(|d| d.insert_temp(drag_id, (value, pos)));
        }
    }
    if response.drag_stopped() {
        setter.end_set_parameter(p);
        ui.data_mut(|d| d.remove::<(f32, Pos2)>(drag_id));
    }
    if response.hovered() {
        let scroll = ui.input(|i| i.raw_scroll_delta.y);
        if scroll != 0. {
            let sens = if ui.input(|i| i.modifiers.shift) { 0.0001 } else { 0.001 };
            setter.begin_set_parameter(p);
            setter.set_parameter_normalized(p, (p.unmodulated_normalized_value() + scroll * sens).clamp(0., 1.));
            setter.end_set_parameter(p);
        }
    }
    if response.double_clicked() {
        set(setter, p, p.default_plain_value());
    }

    let v = p.unmodulated_normalized_value();
    let r = 19.;
    let a = PI * 0.75 + PI * 1.5 * v;
    let dir = vec2(a.cos(), a.sin());
    let painter = ui.painter();
    let hot = response.hovered() || response.dragged();
    painter.circle_filled(center + vec2(2., 1.5), r, if hot { RED.gamma_multiply(0.75) } else { RED });
    painter.circle_stroke(center, r, Stroke::new(2.5, BLUE));
    painter.line_segment([center, center + dir * (r - 1.)], Stroke::new(3.5, BLUE));
    painter.circle_filled(center, 2.2, BLUE);
    text(ui, center + vec2(0., 33.), Align2::CENTER_CENTER, label, 12.5, BLUE);
    text(ui, center + vec2(0., 51.), Align2::CENTER_CENTER, p.normalized_value_to_string(v, true), 13.5, BLUE);
    response.on_hover_text(format!("{hint}\nDrag or scroll · Shift for fine control · Double-click resets"));
}

/// A rounded group box with a red title.
fn group(ui: &Ui, r: Rect, title: &str) {
    ui.painter().rect_filled(r, 18, GREY);
    text(ui, r.min + vec2(14., 18.), Align2::LEFT_CENTER, title, 15., RED);
}

/// A tidy grid step for a span of `span` Hz with about `n` lines.
fn grid_step(span: f32, n: f32) -> f32 {
    let raw = span / n;
    let mag = 10f32.powf(raw.log10().floor());
    for m in [1., 2., 5., 10.] {
        if raw <= m * mag {
            return m * mag;
        }
    }
    10. * mag
}

fn hz(v: f32) -> String {
    if v >= 1000. {
        format!("{:.2} kHz", v / 1000.)
    } else {
        format!("{v:.0} Hz")
    }
}

fn show(ui: &mut Ui, setter: &ParamSetter, p: &AliasParams, st: &mut Ui_, live: Shown, voices: usize, mts: bool) {
    let o = ui.max_rect().min;
    let at = |x: f32, y: f32| o + vec2(x, y);
    let rect = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(at(x, y), vec2(w, h));
    let tracked = p.rate_mode.value() == RateMode::Tracked;

    // ── Header ──────────────────────────────────────────────
    let title = at(18., 42.);
    ui.painter().text(title + vec2(3., 2.), Align2::LEFT_CENTER, "ALIAS", font(46.), BLUE);
    ui.painter().text(title, Align2::LEFT_CENTER, "ALIAS", font(46.), RED);

    let current = p.preset.read().map(|s| s.clone()).unwrap_or_default();
    let total = FACTORY.len() + st.library.entries.len();
    let index = FACTORY
        .iter()
        .position(|f| f.name == current)
        .or_else(|| st.library.entries.iter().position(|(u, _)| u.name == current).map(|i| FACTORY.len() + i));
    let load = |st: &Ui_, i: usize| {
        if let Some(f) = FACTORY.get(i) {
            presets::apply(setter, p, f);
        } else if let Some((u, _)) = st.library.entries.get(i - FACTORY.len()) {
            presets::apply_named(setter, p, &u.values, &u.name);
        }
    };
    let step = |d: i32| -> usize { (index.map(|i| i as i32 + d).unwrap_or(0)).rem_euclid(total as i32) as usize };

    let preset_box = rect(184., 21., 230., 42.);
    ui.painter().rect_stroke(preset_box, 21, Stroke::new(2.5, BLUE), StrokeKind::Inside);
    let prev = rect(188., 23., 34., 38.);
    let next = rect(376., 23., 34., 38.);
    for (r, label, id, d) in [(prev, "‹", "prev", -1), (next, "›", "next", 1)] {
        let resp = ui.interact(r, ui.id().with(id), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        if resp.hovered() {
            ui.painter().circle_filled(r.center(), 15., HOVER);
        }
        ui.painter().text(r.center() - vec2(0., 2.), Align2::CENTER_CENTER, label, FontId::proportional(24.), RED);
        if resp.clicked() {
            load(st, step(d));
        }
    }
    let name_rect = rect(224., 23., 150., 38.);
    let mut name_resp = None;
    let mut save_now = false;
    if let Some(name) = st.naming.as_mut() {
        // Typing a name: Enter (or Save) saves, Esc cancels.
        ui.painter().rect_filled(name_rect, 8, PINK);
        let edit = ui.put(
            name_rect.shrink2(vec2(6., 9.)),
            TextEdit::singleline(name)
                .font(font(15.))
                .hint_text("name, then Enter")
                .frame(false)
                .char_limit(40)
                .text_color(BLUE),
        );
        if !edit.has_focus() && !edit.lost_focus() {
            edit.request_focus();
        }
        if edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            save_now = true;
        } else if ui.input(|i| i.key_pressed(Key::Escape)) {
            st.naming = None;
        }
    } else {
        let resp = ui.interact(name_rect, ui.id().with("name"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        if resp.hovered() || st.menu {
            ui.painter().rect_filled(name_rect, 8, HOVER);
        }
        let label = match index {
            Some(i) if i >= FACTORY.len() => format!("★ {current}"),
            _ => current.clone(),
        };
        let galley = ui.painter().layout_no_wrap(label.clone(), font(16.), BLUE);
        let size = if galley.size().x > name_rect.width() - 8. { 13. } else { 16. };
        text(ui, name_rect.center(), Align2::CENTER_CENTER, label, size, BLUE);
        if resp.clicked() {
            st.menu = !st.menu;
        }
        name_resp = Some(resp.on_hover_text("All presets"));
    }

    let saving = st.naming.is_some();
    if pill(ui, rect(426., 21., 70., 42.), "Save", saving, "save")
        .on_hover_text("Save the knobs as your own preset. Type a name, then Enter (Esc cancels).")
        .clicked()
    {
        if saving {
            save_now = true;
        } else {
            let start = if index.is_some_and(|i| i >= FACTORY.len()) { current.clone() } else { String::new() };
            st.naming = Some(start);
            st.menu = false;
        }
    }
    if save_now {
        if let Some(name) = st.naming.take() {
            if let Some(saved) = st.library.save(&name, &presets::capture(p)) {
                if let Ok(mut cur) = p.preset.write() {
                    *cur = saved;
                }
            }
        }
    }
    if pill(ui, rect(506., 21., 94., 42.), "Random", false, "random")
        .on_hover_text("A random but playable setting of every knob.")
        .clicked()
    {
        let preset = presets::random(|| st.rand(), "Random");
        presets::apply(setter, p, &preset);
    }
    pill(ui, rect(610., 21., 42., 42.), "?", false, "help").on_hover_text(
        "ALIAS · a synth made by aliasing on purpose.\n\
         Every note is a saw: harmonics at 1, 2, 3… times its pitch. ALIAS plays them as if through a\n\
         sampler running at a low virtual rate, so each harmonic above half that rate folds back down,\n\
         bouncing between 0 Hz and rate/2. The corridor shows where each one lands.\n\
         FIXED: the rate in Hz, so every note folds differently (glide a note up and the harmonics slide down).\n\
         TRACKED: the rate is a multiple of the note, so every key has the same colour. Whole numbers fold\n\
         back onto harmonics; in between gives metal.\n\
         ENV, LFO, VELOCITY and the MOD WHEEL move the rate, in octaves.\n\
         TILT: bright to dark. SPREAD: harmonics panned apart. CUTOFF / RESO: a low-pass after.",
    );

    let mode = match p.mode.value() {
        Mode::Poly => 0,
        Mode::Mono => 1,
        Mode::Legato => 2,
    };
    if let Some(i) = segments(ui, rect(812., 21., 222., 42.), &["Poly", "Mono", "Legato"], mode, "mode") {
        set(setter, &p.mode, [Mode::Poly, Mode::Mono, Mode::Legato][i]);
    }
    let mts_on = p.mts_esp.value();
    let status = match (mts_on, mts) {
        (false, _) => "Off: notes in 12-TET.",
        (true, true) => "On: following the MTS-ESP master's tuning.",
        (true, false) => "On, but no MTS-ESP master found: notes in 12-TET.",
    };
    let mts_rect = rect(1044., 21., 98., 42.);
    if pill(ui, mts_rect, "MTS-ESP", mts_on, "mts")
        .on_hover_text(format!("Follow an MTS-ESP master's tuning for the notes.\n{status}"))
        .clicked()
    {
        set(setter, &p.mts_esp, !mts_on);
    }
    if mts_on && mts {
        ui.painter().circle_filled(mts_rect.right_top() + vec2(-8., 6.), 5., RED);
    }

    // ── The corridor ───────────────────────────────────────
    let corr = rect(18., 78., 1124., 372.);
    ui.painter().rect_filled(corr, 18, PINK);
    // Resting: what the knobs would do to an A2. Playing: the newest note.
    let rest_rate = if tracked { p.ratio.value() * REST_PITCH } else { p.rate_hz.value() }.max(MIN_RATE);
    let playing = live.level > 0.0005 && live.rate > 0.0 && voices > 0;
    let (want_pitch, want_rate) = if playing { (live.pitch, live.rate) } else { (REST_PITCH, rest_rate) };
    if st.rate <= 0.0 {
        st.rate = want_rate;
        st.pitch = want_pitch;
    }
    st.rate += (want_rate - st.rate) * 0.5;
    st.pitch += (want_pitch - st.pitch) * 0.5;
    st.level += ((if playing { 1.0 } else { 0.0 }) - st.level) * 0.15;
    draw_corridor(ui, corr, st.pitch, st.rate, p.tilt.value(), st.level, tracked, p.ratio.value());

    // ── Rate ───────────────────────────────────────────────
    let rate_box = rect(18., 466., 484., 296.);
    group(ui, rate_box, "RATE");
    let rm = if tracked { 1 } else { 0 };
    if let Some(i) = segments(ui, rect(32., 498., 156., 36.), &["Fixed", "Tracked"], rm, "ratemode") {
        set(setter, &p.rate_mode, if i == 1 { RateMode::Tracked } else { RateMode::Fixed });
    }
    let what = if tracked { "rate = ratio × note" } else { "rate in Hz, same for every note" };
    text(ui, at(198., 516.), Align2::LEFT_CENTER, what, 13., BLUE);
    let sync = p.lfo_sync.value();
    if let Some(i) = segments(ui, rect(386., 498., 104., 36.), &["Free", "Sync"], sync as usize, "sync") {
        set(setter, &p.lfo_sync, i == 1);
    }
    let rx = |i: usize| 18. + 60. + 112. * i as f32;
    if tracked {
        knob(ui, setter, &p.ratio, at(rx(0), 576.), "RATIO",
            "The virtual rate as a multiple of the note. Whole numbers fold back onto harmonics.");
    } else {
        knob(ui, setter, &p.rate_hz, at(rx(0), 576.), "RATE",
            "The virtual sample rate. Harmonics above half of it fold back down.");
    }
    knob(ui, setter, &p.env_amt, at(rx(1), 576.), "ENV",
        "Octaves the rate starts away from its setting on every note, then falls back.");
    knob(ui, setter, &p.env_decay, at(rx(2), 576.), "ENV DECAY", "How fast the rate envelope falls back.");
    if sync {
        knob(ui, setter, &p.lfo_div, at(rx(3), 576.), "LFO RATE", "The LFO's length in notes, locked to the host's tempo.");
    } else {
        knob(ui, setter, &p.lfo_rate, at(rx(3), 576.), "LFO RATE", "How fast the LFO moves the rate.");
    }
    knob(ui, setter, &p.lfo_depth, at(rx(0), 684.), "LFO DEPTH", "How far the LFO moves the rate, in octaves.");
    knob(ui, setter, &p.vel_amt, at(rx(1), 684.), "VELOCITY", "Octaves added to the rate at full velocity.");
    knob(ui, setter, &p.wheel_amt, at(rx(2), 684.), "WHEEL", "Octaves added to the rate with the mod wheel all the way up.");

    // ── Tone ───────────────────────────────────────────────
    let tone_box = rect(516., 466., 250., 296.);
    group(ui, tone_box, "TONE");
    let tx = |i: usize| 516. + 70. + 110. * i as f32;
    knob(ui, setter, &p.tilt, at(tx(0), 534.), "TILT", "Harmonic k at 1/k^tilt: low is bright, high is dark.");
    knob(ui, setter, &p.spread, at(tx(1), 534.), "SPREAD", "Harmonics panned apart across the stereo field.");
    knob(ui, setter, &p.cutoff, at(tx(0), 652.), "CUTOFF", "A low-pass after the folding.");
    knob(ui, setter, &p.reso, at(tx(1), 652.), "RESO", "The low-pass's resonance.");

    // ── Play ───────────────────────────────────────────────
    let play_box = rect(780., 466., 362., 296.);
    group(ui, play_box, "PLAY");
    let px = |i: usize| 780. + 62. + 119. * i as f32;
    knob(ui, setter, &p.attack, at(px(0), 534.), "ATTACK", "Fade-in of each note.");
    knob(ui, setter, &p.decay, at(px(1), 534.), "DECAY", "Fall to the sustain level.");
    knob(ui, setter, &p.sustain, at(px(2), 534.), "SUSTAIN", "Level while the key is held.");
    knob(ui, setter, &p.release, at(px(0), 652.), "RELEASE", "Fade-out after the key is let go.");
    knob(ui, setter, &p.glide, at(px(1), 652.), "GLIDE",
        "Slide from one note to the next. In Fixed mode the folded harmonics slide the other way.");
    knob(ui, setter, &p.output, at(px(2), 652.), "OUTPUT", "Level. A soft limit keeps it under 0 dB.");

    // Preset list, over everything: the factory set, and the user's beside it.
    if st.menu {
        preset_menu(ui, st, name_rect, index, name_resp.as_ref(), &load);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_corridor(ui: &Ui, area: Rect, pitch: f32, rate: f32, tilt: f32, level: f32, tracked: bool, ratio: f32) {
    let painter = ui.painter_at(area);
    let half = rate / 2.;
    let pad = 22.;
    let left = area.min.x + pad;
    let right = area.max.x - pad;
    let top = area.min.y + 46.;
    let bot = area.max.y - 34.;
    let x = |hz: f32| left + (right - left) * (hz / half).clamp(0., 1.);
    let y = |k: usize| top + (bot - top) * (k - 1) as f32 / (ROWS - 1) as f32;

    // Frequency grid: dotted blue lines.
    let step = grid_step(half, 8.);
    let mut g = step;
    while g < half * 0.999 {
        let gx = x(g);
        let mut yy = top - 12.;
        while yy < bot + 12. {
            painter.line_segment([pos2(gx, yy), pos2(gx, (yy + 2.).min(bot + 12.))], Stroke::new(1., BLUE.gamma_multiply(0.45)));
            yy += 8.;
        }
        g += step;
    }
    // The walls: 0 Hz and rate/2.
    for wx in [left - 5., right] {
        painter.rect_filled(Rect::from_min_size(pos2(wx, top - 16.), vec2(5., bot - top + 32.)), 2, RED);
    }
    let ink = |c: Color32| c.gamma_multiply(0.35 + 0.65 * level);

    // The zigzag through the harmonics, then the dots.
    let points: Vec<Pos2> = (1..=ROWS).map(|k| pos2(x(fold(k as f32 * pitch, rate)), y(k))).collect();
    painter.add(Shape::line(points.clone(), Stroke::new(2.5, ink(RED))));
    let tilt = tilt.clamp(0.3, 2.0);
    for (i, c) in points.iter().enumerate() {
        let k = (i + 1) as f32;
        let r = (12.5 / k.powf(0.35 * tilt + 0.2)).max(3.5);
        painter.circle_filled(*c + vec2(2., 1.5), r, ink(RED));
        painter.circle_filled(*c, r, ink(DARK));
    }

    // Labels.
    let small = |pos: Pos2, align: Align2, s: String| painter.text(pos, align, s, font(13.), BLUE);
    small(pos2(left + 12., area.min.y + 18.), Align2::LEFT_CENTER, "0 Hz".into());
    small(pos2(right + 5., area.min.y + 18.), Align2::RIGHT_CENTER, format!("{} = RATE / 2", hz(half)));
    let mid = if tracked {
        format!("rate = {ratio:.2} × {}  =  {}", hz(pitch), hz(rate))
    } else {
        format!("rate {}  ·  note {}", hz(rate), hz(pitch))
    };
    small(pos2(area.center().x, area.min.y + 18.), Align2::CENTER_CENTER, mid);
    small(pos2(left + 12., area.max.y - 16.), Align2::LEFT_CENTER, "1st harmonic at the top … 24th at the bottom".into());
    small(
        pos2(right + 5., area.max.y - 16.),
        Align2::RIGHT_CENTER,
        if level > 0.5 { "playing".into() } else { "at rest: an A2 through the knobs".to_string() },
    );
}

fn preset_menu(
    ui: &mut Ui,
    st: &mut Ui_,
    name_rect: Rect,
    index: Option<usize>,
    name_resp: Option<&Response>,
    load: &dyn Fn(&Ui_, usize),
) {
    let rows = |n: usize| 26. * n as f32 + 12.;
    let users = st.library.entries.len().min(USER_ROWS);
    let w = 210.;
    let list = Rect::from_min_size(name_rect.left_bottom() + vec2(-40., 10.), vec2(w, rows(FACTORY.len())));
    let mine = Rect::from_min_size(list.right_top() + vec2(8., 0.), vec2(w, rows(users.max(1)) + 24.));
    let painter = ui.painter().clone().with_layer_id(LayerId::new(Order::Foreground, Id::new("presets")));
    for r in [list, mine] {
        painter.rect_filled(r.translate(vec2(3., 3.)), 14, RED);
        painter.rect_filled(r, 14, PAPER);
        painter.rect_stroke(r, 14, Stroke::new(2.5, BLUE), StrokeKind::Inside);
    }
    let mut chosen = None;
    let mut delete = None;
    for (i, f) in FACTORY.iter().enumerate() {
        let r = Rect::from_min_size(list.min + vec2(6., 6. + 26. * i as f32), vec2(w - 12., 26.));
        let resp = ui.interact(r, Id::new("preset-row").with(i), Sense::click());
        if resp.hovered() || Some(i) == index {
            painter.rect_filled(r, 8, if Some(i) == index { BLUE } else { HOVER });
        }
        painter.text(r.left_center() + vec2(10., 0.), Align2::LEFT_CENTER, f.name, font(14.),
            if Some(i) == index { PAPER } else { BLUE });
        if resp.clicked() {
            chosen = Some(i);
        }
    }
    painter.text(mine.min + vec2(14., 16.), Align2::LEFT_CENTER, "YOURS", font(12.), RED);
    if users == 0 {
        painter.text(mine.min + vec2(14., 42.), Align2::LEFT_CENTER, "none yet: Save", font(14.), BLUE.gamma_multiply(0.6));
    }
    for (j, (u, _)) in st.library.entries.iter().take(users).enumerate() {
        let i = FACTORY.len() + j;
        let r = Rect::from_min_size(mine.min + vec2(6., 28. + 26. * j as f32), vec2(w - 12., 26.));
        let x = Rect::from_min_size(r.right_top() - vec2(26., 0.), vec2(26., 26.));
        let x_resp = ui.interact(x, Id::new("preset-del").with(j), Sense::click()).on_hover_text("delete this preset");
        let resp = ui.interact(r, Id::new("preset-row").with(i), Sense::click());
        if resp.hovered() || Some(i) == index {
            painter.rect_filled(r, 8, if Some(i) == index { BLUE } else { HOVER });
        }
        painter.text(r.left_center() + vec2(10., 0.), Align2::LEFT_CENTER, &u.name, font(14.),
            if Some(i) == index { PAPER } else { BLUE });
        if resp.hovered() || x_resp.hovered() {
            painter.text(x.center(), Align2::CENTER_CENTER, "×", font(16.), RED);
        }
        if x_resp.clicked() {
            delete = Some(u.name.clone());
        } else if resp.clicked() {
            chosen = Some(i);
        }
    }
    if let Some(name) = delete {
        st.library.delete(&name);
    } else if let Some(i) = chosen {
        load(st, i);
        st.menu = false;
    } else if ui.input(|i| i.pointer.any_click())
        && !name_resp.is_some_and(|r| r.clicked())
        && !ui.input(|i| i.pointer.interact_pos().is_some_and(|p| list.contains(p) || mine.contains(p)))
    {
        st.menu = false;
    }
}

/// How much the editor is zoomed in a window this wide.
pub fn zoom_for(window_width: u32) -> f32 {
    (window_width as f32).clamp(MIN_WIDTH, MAX_WIDTH) / WIDTH
}

/// The window size for a wanted width, in the editor's shape and within the limits.
pub fn window_size_for(width: f32) -> (u32, u32) {
    let width = width.clamp(MIN_WIDTH, MAX_WIDTH);
    (width.round() as u32, (width * HEIGHT / WIDTH).round() as u32)
}

/// A grip in the bottom-right corner (GENDY's): drag shows the new size, letting go asks
/// the host for it, and the zoom follows.
fn resize_corner(ctx: &Context, state: &EguiState) {
    let size = 18.;
    let screen = ctx.screen_rect();
    let corner = Rect::from_min_size(screen.max - vec2(size, size), vec2(size, size));
    let zoom = ctx.pixels_per_point() / ctx.native_pixels_per_point().unwrap_or(1.);
    Area::new(Id::new("resize_corner")).order(Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
        let response = ui.interact(corner, Id::new("resize_grip"), Sense::drag());
        let grab = Id::new("resize_grab");
        let mut wanted = None;
        if let Some(pointer) = response.interact_pointer_pos() {
            let pixels = pointer.x * zoom;
            if response.drag_started() {
                let offset = state.size().0 as f32 - pixels;
                ctx.data_mut(|d| d.insert_temp(grab, offset));
            }
            let offset = ctx.data(|d| d.get_temp::<f32>(grab)).unwrap_or_default();
            wanted = Some(window_size_for(pixels + offset));
        }
        let painter = ui.painter();
        if let Some((w, h)) = wanted.filter(|_| response.dragged()) {
            let outline = Rect::from_min_size(screen.min, vec2(w as f32, h as f32) / zoom);
            painter.rect_stroke(outline.shrink(1.), 0, Stroke::new(2., RED), StrokeKind::Inside);
            let label = format!("{w} × {h}  ·  {:.0}%", zoom_for(w) * 100.);
            let at = outline.max.min(screen.max) - vec2(28., 28.);
            let galley = painter.layout_no_wrap(label, font(13.), BLUE);
            let back = Rect::from_min_size(at - galley.size(), galley.size()).expand(7.);
            painter.rect_filled(back, 10, PAPER);
            painter.rect_stroke(back, 10, Stroke::new(2., BLUE), StrokeKind::Inside);
            painter.galley(back.min + vec2(7., 7.), galley, BLUE);
        }
        if response.drag_stopped() {
            if let Some(wanted) = wanted.filter(|&w| w != state.size()) {
                state.set_requested_size(wanted);
            }
        }
        if response.hovered() || response.dragged() {
            ctx.set_cursor_icon(CursorIcon::ResizeNwSe);
        }
        let color = if response.hovered() || response.dragged() { RED } else { BLUE.gamma_multiply(0.6) };
        for i in 1..=3 {
            let d = i as f32 * 4.;
            painter.line_segment([corner.max - vec2(d + 3., 3.), corner.max - vec2(3., d + 3.)], Stroke::new(1.5, color));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_corner_keeps_the_shape_and_limits() {
        assert_eq!(window_size_for(1160.), (1160, 780));
        assert_eq!(window_size_for(10.), (812, 546));
        assert_eq!(window_size_for(9000.), (2320, 1560));
    }

    #[test]
    fn grid_steps_are_round() {
        assert_eq!(grid_step(745., 8.), 100.);
        assert_eq!(grid_step(2200., 8.), 500.);
        assert_eq!(grid_step(60., 8.), 10.);
    }
}

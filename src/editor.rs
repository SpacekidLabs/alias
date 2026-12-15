//! ALIAS's editor (alias#2), look C "Riso" picked from the mockups: cream paper, red and blue
//! inks printed slightly out of register, rounded shapes, Space Grotesk.
//!
//! The strip under the header is the folded spectrum (round 2, L5 + V2): 0 Hz on the left wall,
//! half the virtual rate on the right, and every harmonic a bar where it lands after folding,
//! as tall as it is loud. Red bars landed straight, blue ones bounced back off a wall an odd
//! number of times. Silent, it shows what the knobs would do to an A2; playing, the newest note.
//! Laid out at 1000 × 400 and zoomed to the window.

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

pub const WIDTH: f32 = 1000.;
pub const HEIGHT: f32 = 400.;
const MIN_WIDTH: f32 = 760.;
const MAX_WIDTH: f32 = 2200.;

/// Harmonics drawn in the strip (the sound uses 40).
const ROWS: usize = 24;
/// The note shown while nothing plays: A2.
const REST_PITCH: f32 = 110.0;
/// Knob centres of the two rows in the groups.
const ROW1: f32 = 228.;
const ROW2: f32 = 318.;

struct Ui_ {
    menu: bool,
    /// The page of your presets shown in the preset menu.
    user_page: usize,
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
            user_page: 0,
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
            crate::gesture::finish(setter);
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
    // Space Mono, only for the SpaceKidLabs logo.
    fonts.font_data.insert(
        "mono".into(),
        Arc::new(FontData::from_static(include_bytes!("../assets/fonts/space-mono-latin-400-normal.ttf"))),
    );
    fonts.families.insert(FontFamily::Name("mono".into()), vec!["mono".into()]);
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

/// A label that fits `width`: 16 px, then 13 px, then cut short with an ellipsis.
fn fit(ui: &Ui, label: &str, width: f32) -> (String, f32) {
    let wide = |s: &str, size: f32| ui.painter().layout_no_wrap(s.to_string(), font(size), BLUE).size().x;
    if wide(label, 16.) <= width {
        return (label.to_string(), 16.);
    }
    if wide(label, 13.) <= width {
        return (label.to_string(), 13.);
    }
    let mut cut: Vec<char> = label.chars().collect();
    while !cut.is_empty() && wide(&format!("{}…", cut.iter().collect::<String>().trim_end()), 13.) > width {
        cut.pop();
    }
    (format!("{}…", cut.iter().collect::<String>().trim_end()), 13.)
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
    crate::gesture::set(setter, p, v);
}

/// A knob: a red disc printed a little off its blue outline, a blue pointer, the name and
/// the value under it. Drag or scroll; Shift for fine; double-click resets.
fn knob<P: Param>(ui: &mut Ui, setter: &ParamSetter, p: &P, center: Pos2, label: &str) {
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
            let value = (p.unmodulated_normalized_value() + scroll * sens).clamp(0., 1.);
            set(setter, p, p.preview_plain(value));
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
}

/// The SpaceKidLabs logo as in brand/logo.svg: the 3:2 Lissajous mark, SPACEKID over a
/// spaced-out LABS in Space Mono. `left` is the mark's left edge, `cy` its centre; the logo's
/// own units (mark 48 high) times `s`. Returns its right edge.
fn spacekidlabs(ui: &Ui, at: Pos2, s: f32, ink: Color32) -> f32 {
    let p = |x: f32, y: f32| pos2(at.x + (x - 16.) * s, at.y + (y - 40.) * s);
    let mark: Vec<Pos2> = (0..=240)
        .map(|i| {
            let t = std::f32::consts::TAU * i as f32 / 240.;
            p(40. + 24. * (3. * t).cos(), 40. + 24. * (2. * t).sin())
        })
        .collect();
    ui.painter().add(Shape::line(mark, Stroke::new(1.25, ink)));
    let mut right = at.x;
    // (text, size, pitch per letter, baseline), in logo units; Space Mono's advance is 0.612 em.
    for (word, size, track, base) in [("SPACEKID", 32., 0.1, 41.92), ("LABS", 16., 1.15, 61.12)] {
        let pitch = size * (0.612 + track);
        for (i, c) in word.chars().enumerate() {
            let g = ui.painter().layout_no_wrap(c.to_string(), FontId::new(size * s, FontFamily::Name("mono".into())), ink);
            let baseline = g.rows.first().and_then(|r| r.glyphs.first()).map_or(0., |gl| gl.pos.y);
            let pos = p(91.2 + pitch * i as f32, base) - vec2(0., baseline);
            right = right.max(pos.x + g.size().x);
            ui.painter().galley(pos, g, ink);
        }
    }
    right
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
    let alias = ui.painter().text(title, Align2::LEFT_CENTER, "ALIAS", font(46.), RED);
    // Logo round pick B2 + C4: a hairline, then the SpaceKidLabs logo in dark ink.
    let rule_x = alias.max.x + 14.;
    ui.painter().line_segment([pos2(rule_x, title.y - 16.), pos2(rule_x, title.y + 16.)], Stroke::new(1., DARK.gamma_multiply(0.45)));
    let logo_end = spacekidlabs(ui, pos2(rule_x + 11., title.y), 0.38, DARK);
    // The preset box starts after the logo and ends before Save.
    let ps = logo_end - o.x + 16.;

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

    let preset_box = rect(ps, 21., 506. - ps, 42.);
    ui.painter().rect_stroke(preset_box, 21, Stroke::new(2.5, BLUE), StrokeKind::Inside);
    let prev = rect(ps + 4., 23., 34., 38.);
    let next = rect(468., 23., 34., 38.);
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
    let name_rect = rect(ps + 40., 23., 466. - ps - 40., 38.);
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
        let (label, size) = fit(ui, &label, name_rect.width() - 8.);
        text(ui, name_rect.center(), Align2::CENTER_CENTER, label, size, BLUE);
        if resp.clicked() {
            st.menu = !st.menu;
        }
        name_resp = Some(resp);
    }

    let saving = st.naming.is_some();
    if pill(ui, rect(516., 21., 66., 42.), "Save", saving, "save")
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
    if pill(ui, rect(592., 21., 90., 42.), "Random", false, "random")
        .clicked()
    {
        let preset = presets::random(|| st.rand(), "Random");
        presets::apply(setter, p, &preset);
    }
    let mode = match p.mode.value() {
        Mode::Poly => 0,
        Mode::Mono => 1,
        Mode::Legato => 2,
    };
    if let Some(i) = segments(ui, rect(692., 21., 182., 42.), &["Poly", "Mono", "Legato"], mode, "mode") {
        set(setter, &p.mode, [Mode::Poly, Mode::Mono, Mode::Legato][i]);
    }
    let mts_on = p.mts_esp.value();
    let mts_rect = rect(884., 21., 98., 42.);
    if pill(ui, mts_rect, "MTS-ESP", mts_on, "mts")
        .clicked()
    {
        set(setter, &p.mts_esp, !mts_on);
    }
    if mts_on && mts {
        ui.painter().circle_filled(mts_rect.right_top() + vec2(-8., 6.), 5., RED);
    }

    // ── The folded spectrum ─────────────────────────────────
    let corr = rect(18., 74., 964., 74.);
    ui.painter().rect_filled(corr, 16, PINK);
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
    draw_bars(ui, corr, st.pitch, st.rate, p.tilt.value(), st.level, tracked, p.ratio.value());

    // ── Rate ───────────────────────────────────────────────
    let rate_box = rect(18., 160., 430., 228.);
    group(ui, rate_box, "RATE");
    let rm = if tracked { 1 } else { 0 };
    if let Some(i) = segments(ui, rect(76., 163., 150., 30.), &["Fixed", "Tracked"], rm, "ratemode") {
        set(setter, &p.rate_mode, if i == 1 { RateMode::Tracked } else { RateMode::Fixed });
    }
    let what = if tracked { "ratio × note" } else { "Hz, every note" };
    text(ui, at(234., 178.), Align2::LEFT_CENTER, what, 12., BLUE);
    let sync = p.lfo_sync.value();
    if let Some(i) = segments(ui, rect(334., 163., 100., 30.), &["Free", "Sync"], sync as usize, "sync") {
        set(setter, &p.lfo_sync, i == 1);
    }
    let rx = |i: usize| 18. + 53.75 * (2 * i + 1) as f32;
    if tracked {
        knob(ui, setter, &p.ratio, at(rx(0), ROW1), "RATIO");
    } else {
        knob(ui, setter, &p.rate_hz, at(rx(0), ROW1), "RATE");
    }
    knob(ui, setter, &p.env_amt, at(rx(1), ROW1), "ENV");
    knob(ui, setter, &p.env_decay, at(rx(2), ROW1), "ENV DECAY");
    if sync {
        knob(ui, setter, &p.lfo_div, at(rx(3), ROW1), "LFO RATE");
    } else {
        knob(ui, setter, &p.lfo_rate, at(rx(3), ROW1), "LFO RATE");
    }
    knob(ui, setter, &p.lfo_depth, at(rx(0), ROW2), "LFO DEPTH");
    knob(ui, setter, &p.vel_amt, at(rx(1), ROW2), "VELOCITY");
    knob(ui, setter, &p.wheel_amt, at(rx(2), ROW2), "WHEEL");

    // ── Tone ───────────────────────────────────────────────
    let tone_box = rect(462., 160., 200., 228.);
    group(ui, tone_box, "TONE");
    let tx = |i: usize| 462. + 50. * (2 * i + 1) as f32;
    knob(ui, setter, &p.tilt, at(tx(0), ROW1), "TILT");
    knob(ui, setter, &p.spread, at(tx(1), ROW1), "SPREAD");
    knob(ui, setter, &p.cutoff, at(tx(0), ROW2), "CUTOFF");
    knob(ui, setter, &p.reso, at(tx(1), ROW2), "RESO");

    // ── Play ───────────────────────────────────────────────
    let play_box = rect(674., 160., 308., 228.);
    group(ui, play_box, "PLAY");
    let px = |i: usize| 674. + 308. / 6. * (2 * i + 1) as f32;
    knob(ui, setter, &p.attack, at(px(0), ROW1), "ATTACK");
    knob(ui, setter, &p.decay, at(px(1), ROW1), "DECAY");
    knob(ui, setter, &p.sustain, at(px(2), ROW1), "SUSTAIN");
    knob(ui, setter, &p.release, at(px(0), ROW2), "RELEASE");
    knob(ui, setter, &p.glide, at(px(1), ROW2), "GLIDE");
    knob(ui, setter, &p.output, at(px(2), ROW2), "OUTPUT");

    // Preset list, over everything: the factory set, and the user's beside it.
    if st.menu {
        preset_menu(ui, st, name_rect, index, name_resp.as_ref(), &load);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_bars(ui: &Ui, area: Rect, pitch: f32, rate: f32, tilt: f32, level: f32, tracked: bool, ratio: f32) {
    let painter = ui.painter_at(area);
    let half = rate / 2.;
    let left = area.min.x + 22.;
    let right = area.max.x - 22.;
    let top = area.min.y + 26.;
    let bot = area.max.y - 10.;
    let x = |hz: f32| left + (right - left) * (hz / half).clamp(0., 1.);

    // Frequency grid: dotted blue lines.
    let step = grid_step(half, 8.);
    let mut g = step;
    while g < half * 0.999 {
        let gx = x(g);
        let mut yy = top;
        while yy < bot {
            painter.line_segment([pos2(gx, yy), pos2(gx, (yy + 2.).min(bot))], Stroke::new(1., BLUE.gamma_multiply(0.45)));
            yy += 7.;
        }
        g += step;
    }
    // The walls (0 Hz and rate/2) and the floor.
    for wx in [left - 5., right] {
        painter.rect_filled(Rect::from_min_size(pos2(wx, top - 4.), vec2(5., bot - top + 4.)), 2, RED);
    }
    painter.line_segment([pos2(left, bot), pos2(right, bot)], Stroke::new(1.5, BLUE));
    let ink = |c: Color32| c.gamma_multiply(0.55 + 0.45 * level);

    // Bars, the quiet high harmonics first so the loud low ones sit on top.
    let tilt = tilt.clamp(0.3, 2.0);
    let mut labels = Vec::new();
    for k in (1..=ROWS).rev() {
        let f = k as f32 * pitch;
        let bx = x(fold(f, rate));
        let h = ((bot - top) * (k as f32).powf(-tilt * 0.5)).max(3.);
        let bounced = half > 0. && (f / half).floor() as u32 % 2 == 1;
        let color = if bounced { BLUE } else { RED };
        painter.rect_filled(Rect::from_min_max(pos2(bx - 3., bot - h), pos2(bx + 3., bot)), 3, ink(color));
        if k <= 4 {
            labels.push((k, bx, bot - h - 7.));
        }
    }
    // Numbers on the first four, skipping any that would sit on top of a lower one.
    labels.sort_by_key(|l| l.0);
    let mut placed: Vec<f32> = Vec::new();
    for (k, lx, ly) in labels {
        if placed.iter().all(|p| (p - lx).abs() > 12.) {
            painter.text(pos2(lx, ly), Align2::CENTER_CENTER, k.to_string(), font(11.), ink(DARK));
            placed.push(lx);
        }
    }

    // Labels.
    let small = |pos: Pos2, align: Align2, s: String| painter.text(pos, align, s, font(13.), BLUE);
    let ly = area.min.y + 13.;
    small(pos2(left + 4., ly), Align2::LEFT_CENTER, "0 Hz".into());
    small(pos2(right + 5., ly), Align2::RIGHT_CENTER, format!("{} = RATE / 2", hz(half)));
    let set = ratio * pitch;
    let mid = if tracked && (rate / set - 1.).abs() < 0.01 {
        format!("rate = {ratio:.2} × {}  =  {}", hz(pitch), hz(rate))
    } else if tracked {
        // ENV, LFO, velocity or the wheel has moved it off ratio × note.
        format!("rate = {ratio:.2} × {}, moved to {}", hz(pitch), hz(rate))
    } else {
        format!("rate {}  ·  note {}", hz(rate), hz(pitch))
    };
    small(pos2(area.center().x, ly), Align2::CENTER_CENTER, mid);
}

/// Factory presets per column in the preset menu (12 fitted one column before there were 21).
const FACTORY_ROWS: usize = 11;

fn preset_menu(
    ui: &mut Ui,
    st: &mut Ui_,
    name_rect: Rect,
    index: Option<usize>,
    name_resp: Option<&Response>,
    load: &dyn Fn(&Ui_, usize),
) {
    let rows = |n: usize| 26. * n as f32 + 12.;
    let w = 210.;
    let screen = ui.ctx().screen_rect();
    // Factory presets in columns of FACTORY_ROWS, and your presets in columns just as tall
    // (under the YOURS label). Your columns are as many as fit beside the factory ones; past
    // that, ‹ › page through them. The whole menu moves left so it stays in the window.
    let fcols = FACTORY.len().div_ceil(FACTORY_ROWS);
    let per_col = FACTORY_ROWS - 1;
    let all = st.library.entries.len();
    let list_w = w * fcols as f32;
    let room = screen.width() - 24. - list_w - 8.;
    let fit_cols = ((room / w).floor() as usize).max(1);
    let cols = all.div_ceil(per_col).clamp(1, fit_cols);
    let per_page = cols * per_col;
    let pages = all.div_ceil(per_page).max(1);
    if st.user_page >= pages {
        st.user_page = pages - 1;
    }
    let first = st.user_page * per_page;
    let users = all.saturating_sub(first).min(per_page);
    let total_w = list_w + 8. + w * cols as f32;
    let x0 = (name_rect.left() - 40.).min(screen.right() - 12. - total_w).max(screen.left() + 12.);
    let list = Rect::from_min_size(pos2(x0, name_rect.bottom() + 10.), vec2(list_w, rows(FACTORY_ROWS)));
    let mine = Rect::from_min_size(
        list.right_top() + vec2(8., 0.),
        vec2(w * cols as f32, rows(if pages > 1 { per_col } else { users.clamp(1, per_col) }) + 24.),
    );
    let painter = ui.painter().clone().with_layer_id(LayerId::new(Order::Foreground, Id::new("presets")));
    for r in [list, mine] {
        painter.rect_filled(r.translate(vec2(3., 3.)), 14, RED);
        painter.rect_filled(r, 14, PAPER);
        painter.rect_stroke(r, 14, Stroke::new(2.5, BLUE), StrokeKind::Inside);
    }
    let mut chosen = None;
    let mut delete = None;
    for (i, f) in FACTORY.iter().enumerate() {
        let (col, row) = (i / FACTORY_ROWS, i % FACTORY_ROWS);
        let r = Rect::from_min_size(list.min + vec2(6. + w * col as f32, 6. + 26. * row as f32), vec2(w - 12., 26.));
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
    if pages > 1 {
        // ‹ 21–40 of 52 › in the header; the wheel over the list turns pages too.
        let next = Rect::from_min_size(pos2(mine.right() - 34., mine.top() + 4.), vec2(26., 24.));
        let prev = next.translate(vec2(-28., 0.));
        let mut turn = 0i32;
        for (r, step, glyph) in [(prev, -1, "‹"), (next, 1, "›")] {
            let can = if step < 0 { st.user_page > 0 } else { st.user_page + 1 < pages };
            let resp = ui.interact(r, Id::new("preset-page").with(step), Sense::click());
            if can && resp.hovered() {
                painter.rect_filled(r, 8, HOVER);
            }
            painter.text(r.center(), Align2::CENTER_CENTER, glyph, font(18.),
                if can { RED } else { BLUE.gamma_multiply(0.3) });
            if can && resp.clicked() {
                turn = step;
            }
        }
        let over = ui.input(|i| i.pointer.hover_pos()).is_some_and(|p| mine.contains(p));
        let wheel = if over { ui.input(|i| i.raw_scroll_delta.y + i.raw_scroll_delta.x) } else { 0. };
        if wheel < 0. && st.user_page + 1 < pages {
            turn = 1;
        } else if wheel > 0. && st.user_page > 0 {
            turn = -1;
        }
        st.user_page = (st.user_page as i32 + turn).clamp(0, pages as i32 - 1) as usize;
        let shown = format!("{}–{} of {all}", first + 1, first + users);
        painter.text(pos2(prev.left() - 6., prev.center().y), Align2::RIGHT_CENTER, shown, font(12.), BLUE.gamma_multiply(0.7));
    }
    if users == 0 {
        painter.text(mine.min + vec2(14., 42.), Align2::LEFT_CENTER, "none yet: Save", font(14.), BLUE.gamma_multiply(0.6));
    }
    for (j, (u, _)) in st.library.entries.iter().skip(first).take(users).enumerate() {
        let i = FACTORY.len() + first + j;
        let (col, row) = (j / per_col, j % per_col);
        let r = Rect::from_min_size(mine.min + vec2(6. + w * col as f32, 28. + 26. * row as f32), vec2(w - 12., 26.));
        let x = Rect::from_min_size(r.right_top() - vec2(26., 0.), vec2(26., 26.));
        let x_resp = ui.interact(x, Id::new("preset-del").with(first + j), Sense::click());
        let resp = ui.interact(r, Id::new("preset-row").with(i), Sense::click());
        if resp.hovered() || Some(i) == index {
            painter.rect_filled(r, 8, if Some(i) == index { BLUE } else { HOVER });
        }
        let (name, _) = fit(ui, &u.name, r.width() - 40.);
        painter.text(r.left_center() + vec2(10., 0.), Align2::LEFT_CENTER, name, font(14.),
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
        assert_eq!(window_size_for(1000.), (1000, 400));
        assert_eq!(window_size_for(10.), (760, 304));
        assert_eq!(window_size_for(9000.), (2200, 880));
    }

    #[test]
    fn grid_steps_are_round() {
        assert_eq!(grid_step(745., 8.), 100.);
        assert_eq!(grid_step(2200., 8.), 500.);
        assert_eq!(grid_step(60., 8.), 10.);
    }
}

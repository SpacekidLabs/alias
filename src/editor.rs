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

pub(crate) const PAPER: Color32 = Color32::from_rgb(243, 236, 220);
pub(crate) const BLUE: Color32 = Color32::from_rgb(31, 58, 168);
pub(crate) const RED: Color32 = Color32::from_rgb(255, 74, 61);
/// Blue printed over red.
pub(crate) const DARK: Color32 = Color32::from_rgb(52, 30, 78);
/// Paper with a red tint (the corridor) and a blue one (the groups).
pub(crate) const PINK: Color32 = Color32::from_rgb(244, 220, 204);
pub(crate) const GREY: Color32 = Color32::from_rgb(228, 224, 216);
pub(crate) const HOVER: Color32 = Color32::from_rgb(214, 214, 222);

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
    /// The tab in front: 0 SYNTH, 1 FX, 2 MOD.
    tab: u8,
    fx: crate::fx_page::State,
    modp: crate::mod_page::State,
    /// The page of your presets shown in the preset menu.
    user_page: usize,
    rng: u32,
    library: Library,
    naming: Option<String>,
    /// The live rate, eased so the dots glide rather than jump between frames.
    rate: f32,
    pitch: f32,
    level: f32,
    /// The wave list under the TONE screen's name is open.
    wave_menu: bool,
}

impl Default for Ui_ {
    fn default() -> Self {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(1);
        Self {
            menu: false,
            // Demo screenshots: ALIAS_DEMO_PAGE=fx opens on the FX tab, ALIAS_DEMO_ADD=n with slot n's list open.
            tab: if cfg!(feature = "demo") {
                match std::env::var("ALIAS_DEMO_PAGE").as_deref() {
                    Ok("fx") => 1,
                    Ok("mod") => 2,
                    _ => 0,
                }
            } else {
                0
            },
            fx: crate::fx_page::State::demo(),
            modp: crate::mod_page::State::demo(),
            wave_menu: cfg!(feature = "demo") && std::env::var("ALIAS_DEMO_WAVEMENU").is_ok(),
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
            // 60 frames a second while notes sound, 30 while quiet (the MOD sources still move;
            // the mouse wakes it at once): the editor costs half the CPU when nothing plays.
            let frame = if view.voices() > 0 { 16 } else { 33 };
            ctx.request_repaint_after(Duration::from_millis(frame));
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
                .show(ctx, |ui| show(ui, setter, &p, state, live, voices, mts, view.sources()));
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

pub(crate) fn font(size: f32) -> FontId {
    FontId::proportional(size)
}

pub(crate) fn text(ui: &Ui, pos: Pos2, align: Align2, s: impl ToString, size: f32, color: Color32) {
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

/// A rounded button (NAPKIN "ALIAS · GUI cleanup" G3, soft fills): no outline, a grey fill on
/// the paper, blue when on.
fn pill(ui: &mut Ui, r: Rect, label: &str, on: bool, id: &str) -> Response {
    let resp = ui.interact(r, ui.id().with(id), Sense::click());
    let radius = (r.height() / 2.) as u8;
    let fill = if on { BLUE } else if resp.hovered() { HOVER } else { GREY };
    ui.painter().rect_filled(r, radius, fill);
    text(ui, r.center(), Align2::CENTER_CENTER, label, 13., if on { PAPER } else { BLUE });
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// The lock of the FX or MOD tab (NAPKIN "ALIAS · MOD tab" round 2, L6): a round button with
/// a padlock, no text. Filled and closed when locked; outlined with the shackle lifted (its left
/// leg out of the body) when not. Drawn from the mockup's 17 × 19 icon.
fn lock_button(ui: &mut Ui, center: Pos2, on: bool, id: &str) -> Response {
    let r = Rect::from_center_size(center, vec2(26., 26.));
    let resp = ui.interact(r, ui.id().with(id), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    let fill = if on { if resp.hovered() { BLUE.gamma_multiply(0.85) } else { BLUE } } else if resp.hovered() { HOVER } else { GREY };
    let ink = if on { PAPER } else { BLUE };
    ui.painter().circle_filled(center, 13., fill);
    // Icon units (17 × 19) to the screen, centred.
    let at = |x: f32, y: f32| center + vec2(x - 8.5, y - 9.5);
    ui.painter().rect_filled(Rect::from_min_size(at(2.5, 8.5), vec2(12., 9.)), 2.2, ink);
    let arc = |cy: f32, from: f32, to: f32| -> Vec<Pos2> {
        (0..=14).map(|i| { let a = from + (to - from) * i as f32 / 14.; at(8.5 + 3.5 * a.cos(), cy + 3.5 * a.sin()) }).collect()
    };
    let mut pts = Vec::new();
    if on {
        pts.push(at(5., 9.));
        pts.extend(arc(6.2, PI, 2. * PI));
        pts.push(at(12., 9.));
    } else {
        pts.push(at(12., 9.));
        pts.extend(arc(4.2, 0., -PI));
        pts.push(at(5., 5.6));
    }
    ui.painter().add(Shape::line(pts, Stroke::new(1.9, ink)));
    resp
}

/// What each wave is, for the list.
const WAVE_ABOUT: [&str; 8] = ["all harmonics", "odd only", "odd, falling fast", "20% pulse", "drawbar harmonics", "1, 2, 4, 8…", "no 3rd, 6th, 9th…", "your own"];

/// A wave drawn from its harmonics (`cycles` cycles across `r`), for the list's icons.
fn wave_line(ui: &Ui, wave: usize, drawn: &[f32; crate::engine::HARMONICS], r: Rect, ink: Color32) {
    const N: usize = 48;
    let amps: Vec<f32> = (1..=crate::engine::HARMONICS).map(|k| crate::engine::recipe(wave, k, drawn)).collect();
    let ys: Vec<f32> = (0..=N)
        .map(|i| {
            let t = i as f32 / N as f32;
            amps.iter().enumerate().map(|(k, a)| a * (2. * PI * (k + 1) as f32 * t).sin()).sum::<f32>()
        })
        .collect();
    let peak = ys.iter().fold(1e-6f32, |m, y| m.max(y.abs()));
    let pts = ys.iter().enumerate().map(|(i, y)| pos2(r.left() + r.width() * i as f32 / N as f32, r.center().y - y / peak * r.height() / 2.)).collect();
    ui.painter().add(Shape::line(pts, Stroke::new(1.6, ink)));
}

/// TONE's harmonics screen (NAPKIN "ALIAS · Osc waves" W3 + W4 + DRAWN): ‹ WAVE › above 40 bars.
/// The arrows step through the waves, the name opens the list, and dragging across the bars
/// draws your own (starting from the wave you were on).
fn wave_screen(ui: &mut Ui, setter: &ParamSetter, p: &AliasParams, st: &mut Ui_, wave: usize, drawn: &[f32; crate::engine::HARMONICS], screen: Rect, pill: Rect) {
    use crate::engine::{recipe, DRAWN, HARMONICS, WAVES};
    let n = WAVES.len();
    // The stepper: ‹ NAME ›
    let left = Rect::from_min_size(pill.min, vec2(28., 24.));
    let right = Rect::from_min_size(pill.right_top() - vec2(28., 0.), vec2(28., 24.));
    let name = Rect::from_min_max(left.right_top(), right.left_bottom());
    let lr = ui.interact(left, ui.id().with("wave-prev"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    let rr = ui.interact(right, ui.id().with("wave-next"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    let nr = ui.interact(name, ui.id().with("wave-name"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    let hover = lr.hovered() || rr.hovered() || nr.hovered();
    ui.painter().rect_filled(pill, 12, if hover || st.wave_menu { HOVER } else { PAPER });
    text(ui, left.center() + vec2(3., 0.), Align2::CENTER_CENTER, "‹", 16., RED);
    text(ui, right.center() - vec2(3., 0.), Align2::CENTER_CENTER, "›", 16., RED);
    text(ui, name.center(), Align2::CENTER_CENTER, WAVES[wave], 12.5, BLUE);
    if lr.clicked() {
        set(setter, &p.wave, ((wave + n - 1) % n) as i32);
    }
    if rr.clicked() {
        set(setter, &p.wave, ((wave + 1) % n) as i32);
    }
    let mut toggled = false;
    if nr.clicked() {
        st.wave_menu = !st.wave_menu;
        toggled = true;
    }

    // The screen: the wave's recipe (before TILT), as a square root so quiet harmonics show.
    ui.painter().rect_filled(screen, 12, PINK);
    let levels: [f32; HARMONICS] = std::array::from_fn(|i| recipe(wave, i + 1, drawn));
    let loudest = levels.iter().fold(0f32, |m, &a| m.max(a));
    let inner = screen.shrink2(vec2(8., 8.));
    let (top, bot) = (inner.top() + 12., inner.bottom());
    let bw = inner.width() / HARMONICS as f32;
    let resp = ui.interact(inner, ui.id().with("wave-draw"), Sense::click_and_drag()).on_hover_cursor(CursorIcon::Crosshair);
    text(ui, pos2(screen.right() - 10., screen.top() + 12.), Align2::RIGHT_CENTER, if wave == DRAWN { "drag the bars" } else { "drag to draw your own" }, 10., BLUE.gamma_multiply(0.55));
    let mut shown = levels;
    if resp.is_pointer_button_down_on() || resp.dragged() {
        if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
            // Start from what you were hearing, scaled 0..1.
            let mut d = if wave == DRAWN { *drawn } else { std::array::from_fn(|i| if loudest > 0. { levels[i] / loudest } else { 0. }) };
            let k = (((pos.x - inner.left()) / bw).floor() as i32).clamp(0, HARMONICS as i32 - 1) as usize;
            let v = ((bot - pos.y) / (bot - top)).clamp(0., 1.).powi(2);
            let last_id = ui.id().with("wave-draw-last");
            let last: Option<(usize, f32)> = if resp.drag_started() || resp.is_pointer_button_down_on() && !resp.dragged() { None } else { ui.data(|m| m.get_temp(last_id)) };
            match last {
                Some((lk, lv)) if lk != k => {
                    let (a, b) = if lk < k { (lk, k) } else { (k, lk) };
                    for j in a..=b {
                        let t = (j as f32 - lk as f32) / (k as f32 - lk as f32);
                        d[j] = lv + (v - lv) * t;
                    }
                }
                _ => d[k] = v,
            }
            ui.data_mut(|m| m.insert_temp(last_id, (k, v)));
            if let Ok(mut w) = p.drawn.write() {
                w.0 = d;
            }
            crate::gesture::mark_edit(setter, p);
            if wave != DRAWN {
                set(setter, &p.wave, DRAWN as i32);
            }
            shown = d;
        }
    }
    let loud = shown.iter().fold(0f32, |m, &a| m.max(a));
    for (i, &a) in shown.iter().enumerate() {
        let a = if loud > 0. { a / loud } else { 0. };
        if a < 1.0e-4 && wave != DRAWN {
            continue;
        }
        let h = ((bot - top) * a.sqrt()).max(2.);
        let x = inner.left() + bw * (i as f32 + 0.5);
        ui.painter().rect_filled(Rect::from_min_max(pos2(x - bw * 0.3, bot - h), pos2(x + bw * 0.3, bot)), 1.5, BLUE);
    }

    // The list of waves, each with a picture of one cycle and what it is.
    if st.wave_menu {
        let r = Rect::from_min_size(pos2(pill.left(), pill.bottom() + 6.), vec2(236., n as f32 * 24. + 12.));
        let mut close = false;
        Area::new(Id::new("wave-menu")).order(Order::Foreground).fixed_pos(r.min).show(ui.ctx(), |ui| {
            let _ = ui.allocate_exact_size(r.size(), Sense::click());
            ui.painter().rect_filled(r.translate(vec2(3., 3.)), 12, RED);
            ui.painter().rect_filled(r, 12, PAPER);
            ui.painter().rect_stroke(r, 12, Stroke::new(2.5, BLUE), StrokeKind::Inside);
            for (i, w) in WAVES.iter().enumerate() {
                let row = Rect::from_min_size(r.min + vec2(6., 6. + 24. * i as f32), vec2(r.width() - 12., 22.));
                let rr = ui.interact(row, Id::new("wave-menu").with(i), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                let on = i == wave;
                if on {
                    ui.painter().rect_filled(row, 7, BLUE);
                } else if rr.hovered() {
                    ui.painter().rect_filled(row, 7, HOVER);
                }
                let ink = if on { PAPER } else { BLUE };
                wave_line(ui, i, drawn, Rect::from_min_size(row.min + vec2(7., 5.), vec2(26., 12.)), ink);
                ui.painter().text(row.left_center() + vec2(42., 0.), Align2::LEFT_CENTER, *w, font(12.5), ink);
                ui.painter().text(row.right_center() - vec2(8., 0.), Align2::RIGHT_CENTER, WAVE_ABOUT[i], font(10.), ink.gamma_multiply(0.7));
                if rr.clicked() {
                    set(setter, &p.wave, i as i32);
                    close = true;
                }
            }
        });
        let clicked_out = ui.input(|i| i.pointer.any_click()) && !toggled && !r.contains(ui.input(|i| i.pointer.interact_pos()).unwrap_or_default());
        if close || clicked_out {
            st.wave_menu = false;
        }
    }
}

/// A row of joined choices (G3): a grey track (none inside a panel) and a blue pill on the
/// chosen one; returns the one clicked.
fn segments(ui: &mut Ui, r: Rect, labels: &[&str], on: usize, id: &str, track: bool, size: f32) -> Option<usize> {
    let n = labels.len();
    let radius = (r.height() / 2.) as u8;
    if track {
        ui.painter().rect_filled(r, radius, GREY);
    }
    let inner = if track { r.shrink(2.) } else { r };
    let w = inner.width() / n as f32;
    let mut clicked = None;
    for (i, label) in labels.iter().enumerate() {
        let cell = Rect::from_min_size(inner.min + vec2(w * i as f32, 0.), vec2(w, inner.height()));
        let resp = ui.interact(cell, ui.id().with(id).with(i), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let r2 = (cell.height() / 2.) as u8;
        if i == on {
            ui.painter().rect_filled(cell, r2, BLUE);
        } else if resp.hovered() {
            ui.painter().rect_filled(cell, r2, HOVER);
        }
        text(ui, cell.center(), Align2::CENTER_CENTER, label, size, if i == on { PAPER } else { BLUE });
        if resp.clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

pub(crate) fn set<P: Param>(setter: &ParamSetter, p: &P, v: P::Plain) {
    crate::gesture::set(setter, p, v);
}

/// A knob: a red disc printed a little off its blue outline, a blue pointer, the name and
/// the value under it. Drag or scroll; Shift for fine; double-click resets.
fn knob<P: Param>(ui: &mut Ui, setter: &ParamSetter, p: &P, center: Pos2, label: &str) {
    knob_sized(ui, setter, p, center, label, KnobSize::SYNTH);
}

/// A knob's radius, its text sizes and how far below the centre they sit.
#[derive(Clone, Copy)]
pub(crate) struct KnobSize {
    pub r: f32,
    pub label: f32,
    pub value: f32,
    pub label_dy: f32,
    pub value_dy: f32,
    /// The area that takes the drag: (width, height) around a point `hit_dy` below the centre.
    pub hit: Vec2,
    pub hit_dy: f32,
}

impl KnobSize {
    pub const SYNTH: Self = Self { r: 19., label: 12.5, value: 13.5, label_dy: 33., value_dy: 51., hit: vec2(92., 96.), hit_dy: 20. };
}

pub(crate) fn knob_sized<P: Param>(ui: &mut Ui, setter: &ParamSetter, p: &P, center: Pos2, label: &str, size: KnobSize) {
    let rect = Rect::from_center_size(center + vec2(0., size.hit_dy), size.hit);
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
    let r = size.r;
    // A route on this knob: a dashed arc from its value by the amount, and the source's number.
    let ring = ui.ctx().data(|d| d.get_temp::<Arc<Vec<(String, f32, u8)>>>(Id::new("mod-rings")));
    if let Some((_, amt, src)) = ring.as_ref().and_then(|rs| rs.iter().find(|x| x.0 == p.name()).cloned()) {
        let rr = r + 6.;
        let a0 = PI * 0.75 + PI * 1.5 * v;
        let a1 = PI * 0.75 + PI * 1.5 * (v + amt).clamp(0., 1.);
        let n = ((a1 - a0).abs() / 0.12).ceil().max(2.) as usize;
        let pts: Vec<Pos2> = (0..=n).map(|i| { let a = a0 + (a1 - a0) * i as f32 / n as f32; center + vec2(a.cos(), a.sin()) * rr }).collect();
        ui.painter().extend(Shape::dashed_line(&pts, Stroke::new(2.5, BLUE), 4., 3.));
        let b = center + vec2(r + 3., -r - 1.);
        let br = if r < 15. { 6. } else { 7.5 };
        ui.painter().circle_filled(b, br, BLUE);
        text(ui, b, Align2::CENTER_CENTER, src.to_string(), br * 1.2, PAPER);
    }
    let a = PI * 0.75 + PI * 1.5 * v;
    let dir = vec2(a.cos(), a.sin());
    let painter = ui.painter();
    let hot = response.hovered() || response.dragged();
    painter.circle_filled(center + vec2(2., 1.5), r, if hot { RED.gamma_multiply(0.75) } else { RED });
    painter.circle_stroke(center, r, Stroke::new(2.5, BLUE));
    let w = if r < 15. { 2.5 } else { 3.5 };
    painter.line_segment([center, center + dir * (r - 1.)], Stroke::new(w, BLUE));
    painter.circle_filled(center, w * 0.63, BLUE);
    text(ui, center + vec2(0., size.label_dy), Align2::CENTER_CENTER, label, size.label, BLUE);
    text(ui, center + vec2(0., size.value_dy), Align2::CENTER_CENTER, p.normalized_value_to_string(v, true), size.value, BLUE);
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

fn show(ui: &mut Ui, setter: &ParamSetter, p: &AliasParams, st: &mut Ui_, live: Shown, voices: usize, mts: bool, view_sources: [f32; crate::modulation::SOURCES]) {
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

    // Header controls (G3): 30 high, soft grey fills, no outlines.
    let preset_box = rect(ps, 27., 520. - ps, 30.);
    ui.painter().rect_filled(preset_box, 15, GREY);
    let prev = rect(ps + 3., 29., 30., 26.);
    let next = rect(487., 29., 30., 26.);
    for (r, label, id, d) in [(prev, "‹", "prev", -1), (next, "›", "next", 1)] {
        let resp = ui.interact(r, ui.id().with(id), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        if resp.hovered() {
            ui.painter().circle_filled(r.center(), 12., HOVER);
        }
        ui.painter().text(r.center() - vec2(0., 1.5), Align2::CENTER_CENTER, label, FontId::proportional(19.), RED);
        if resp.clicked() {
            load(st, step(d));
        }
    }
    let name_rect = rect(ps + 36., 29., 487. - ps - 38., 26.);
    let mut name_resp = None;
    let mut save_now = false;
    if let Some(name) = st.naming.as_mut() {
        // Typing a name: Enter (or Save) saves, Esc cancels.
        ui.painter().rect_filled(name_rect, 8, PINK);
        let edit = ui.put(
            name_rect.shrink2(vec2(6., 5.)),
            TextEdit::singleline(name)
                .font(font(14.))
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
    if pill(ui, rect(530., 27., 58., 30.), "Save", saving, "save")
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
                crate::gesture::mark_edit(setter, p);
            }
        }
    }
    if pill(ui, rect(596., 27., 76., 30.), "Random", false, "random")
        .clicked()
    {
        let mut preset = presets::random(|| st.rand(), "Random");
        // Random makes a new sound and rack, and keeps your routes.
        preset.modset = Some(presets::capture_mod(p));
        presets::apply(setter, p, &preset);
    }
    let mode = match p.mode.value() {
        Mode::Poly => 0,
        Mode::Mono => 1,
        Mode::Legato => 2,
    };
    if let Some(i) = segments(ui, rect(682., 27., 168., 30.), &["Poly", "Mono", "Legato"], mode, "mode", true, 13.) {
        set(setter, &p.mode, [Mode::Poly, Mode::Mono, Mode::Legato][i]);
    }
    let mts_on = p.mts_esp.value();
    let mts_rect = rect(860., 27., 122., 30.);
    if pill(ui, mts_rect, "MTS-ESP", mts_on, "mts")
        .clicked()
    {
        set(setter, &p.mts_esp, !mts_on);
    }
    if mts_on && mts {
        ui.painter().circle_filled(mts_rect.right_center() - vec2(13., 0.), 4., RED);
    }

    // ── The folded spectrum ─────────────────────────────────
    let corr = rect(18., 74., 964., 52.);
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
    let drawn = p.drawn.read().map(|d| d.0).unwrap_or(crate::engine::DEFAULT_DRAWN);
    let wave = (p.wave.value().max(0) as usize).min(crate::engine::WAVES.len() - 1);
    let levels = crate::engine::wave_levels(wave, p.tilt.value(), &drawn);
    draw_bars(ui, corr, st.pitch, st.rate, &levels, st.level);

    // ── SYNTH | FX | MOD tabs (NAPKIN "ALIAS · FX tab" round 1: T2, above the rack) ──
    let count = |n: usize, name: &str| if n > 0 { format!("{name} {n}") } else { name.to_string() };
    let fx_tab = count(crate::fx_count(p), "FX");
    let mod_tab = count(crate::mod_page::count(p), "MOD");
    if let Some(i) = segments(ui, rect(18., 131., 200., 24.), &["SYNTH", &fx_tab, &mod_tab], st.tab as usize, "tabs", true, 12.) {
        st.tab = i as u8;
        st.fx.close();
        st.modp.close();
    }
    // The lock of the tab in front: presets and Random leave it alone.
    let lock = match st.tab {
        1 => Some((&p.fx_lock, "lock-fx")),
        2 => Some((&p.mod_lock, "lock-mod")),
        _ => None,
    };
    if let Some((l, id)) = lock {
        let on = l.read().map(|v| *v).unwrap_or(false);
        if lock_button(ui, at(969., 143.), on, id).clicked() {
            if let Ok(mut v) = l.write() {
                *v = !on;
            }
            crate::gesture::mark_edit(setter, p);
        }
    }

    // Rings on the knobs a route moves.
    let rings = crate::mod_page::rings(p);
    ui.ctx().data_mut(|d| d.insert_temp(Id::new("mod-rings"), Arc::new(rings)));

    if st.tab == 1 {
        crate::fx_page::show(ui, setter, p, &mut st.fx, rect(18., 160., 964., 228.));
    } else if st.tab == 2 {
        crate::mod_page::show(ui, setter, p, &mut st.modp, rect(18., 160., 964., 228.), view_sources);
    } else {
        // ── Rate ───────────────────────────────────────────────
        // (NAPKIN "ALIAS · Osc waves" W3: TONE got wider for the harmonics screen.)
        let rate_box = rect(18., 160., 400., 228.);
        group(ui, rate_box, "RATE");
        let rm = if tracked { 1 } else { 0 };
        if let Some(i) = segments(ui, rect(70., 166., 124., 24.), &["Fixed", "Tracked"], rm, "ratemode", false, 12.5) {
            set(setter, &p.rate_mode, if i == 1 { RateMode::Tracked } else { RateMode::Fixed });
        }
        let what = if tracked { "ratio × note" } else { "Hz, every note" };
        text(ui, at(202., 178.), Align2::LEFT_CENTER, what, 11.5, BLUE.gamma_multiply(0.7));
        let sync = p.lfo_sync.value();
        if let Some(i) = segments(ui, rect(320., 166., 86., 24.), &["Free", "Sync"], sync as usize, "sync", false, 12.5) {
            set(setter, &p.lfo_sync, i == 1);
        }
        let rx = |i: usize| 18. + 50. * (2 * i + 1) as f32;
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

        // ── Tone: the wave, its harmonics, and four knobs in a row ─────
        let tone_box = rect(430., 160., 250., 228.);
        group(ui, tone_box, "TONE");
        let screen = rect(444., 194., 222., 72.);
        wave_screen(ui, setter, p, st, wave, &drawn, screen, rect(500., 167., 150., 22.));
        let tx = |i: usize| 430. + 250. / 8. * (2 * i + 1) as f32;
        let small = KnobSize { r: 17., label: 11.5, value: 12.5, label_dy: 30., value_dy: 47., hit: vec2(60., 90.), hit_dy: 18. };
        knob_sized(ui, setter, &p.tilt, at(tx(0), 302.), "TILT", small);
        knob_sized(ui, setter, &p.spread, at(tx(1), 302.), "SPREAD", small);
        knob_sized(ui, setter, &p.cutoff, at(tx(2), 302.), "CUTOFF", small);
        knob_sized(ui, setter, &p.reso, at(tx(3), 302.), "RESO", small);

        // ── Play ───────────────────────────────────────────────
        let play_box = rect(692., 160., 290., 228.);
        group(ui, play_box, "PLAY");
        let px = |i: usize| 692. + 290. / 6. * (2 * i + 1) as f32;
        knob(ui, setter, &p.attack, at(px(0), ROW1), "ATTACK");
        knob(ui, setter, &p.decay, at(px(1), ROW1), "DECAY");
        knob(ui, setter, &p.sustain, at(px(2), ROW1), "SUSTAIN");
        knob(ui, setter, &p.release, at(px(0), ROW2), "RELEASE");
        knob(ui, setter, &p.glide, at(px(1), ROW2), "GLIDE");
        knob(ui, setter, &p.output, at(px(2), ROW2), "OUTPUT");
    }

    // Preset list, over everything: the factory set, and the user's beside it.
    if st.menu {
        preset_menu(ui, st, name_rect, index, name_resp.as_ref(), &load);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_bars(ui: &Ui, area: Rect, pitch: f32, rate: f32, levels: &[f32; crate::engine::HARMONICS], level: f32) {
    let painter = ui.painter_at(area);
    let half = rate / 2.;
    let left = area.min.x + 22.;
    let right = area.max.x - 22.;
    // No text (2026-12-17): the bars get the whole strip.
    let top = area.min.y + 10.;
    let bot = area.max.y - 8.;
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
    // Heights: the wave's levels (with TILT), as a square root so quiet ones still show.
    let loudest = levels.iter().fold(0f32, |m, &a| m.max(a));
    for k in (1..=ROWS).rev() {
        let a = if loudest > 0. { levels[k - 1] / loudest } else { 0. };
        if a < 1.0e-4 {
            continue;
        }
        let f = k as f32 * pitch;
        let bx = x(fold(f, rate));
        let h = ((bot - top) * a.sqrt()).max(3.);
        let bounced = half > 0. && (f / half).floor() as u32 % 2 == 1;
        let color = if bounced { BLUE } else { RED };
        painter.rect_filled(Rect::from_min_max(pos2(bx - 3., bot - h), pos2(bx + 3., bot)), 3, ink(color));
    }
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
        // The row first: egui gives a click to the later of two that overlap, so the × must be last.
        let resp = ui.interact(r, Id::new("preset-row").with(i), Sense::click());
        let x_resp = ui.interact(x, Id::new("preset-del").with(first + j), Sense::click());
        if resp.hovered() || x_resp.hovered() || Some(i) == index {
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

    /// Counts the edits the host would see.
    #[derive(Default)]
    struct Host(std::sync::atomic::AtomicUsize);
    impl GuiContext for Host {
        fn plugin_api(&self) -> PluginApi {
            PluginApi::Vst3
        }
        fn request_resize(&self) -> bool {
            true
        }
        unsafe fn raw_begin_set_parameter(&self, _: ParamPtr) {}
        unsafe fn raw_set_parameter_normalized(&self, _: ParamPtr, _: f32) {
            self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        unsafe fn raw_end_set_parameter(&self, _: ParamPtr) {}
        fn get_state(&self) -> PluginState {
            unimplemented!()
        }
        fn set_state(&self, _: PluginState) {}
    }

    /// Opens the preset list with two presets of your own, Mine and Other, and clicks `dx` from
    /// the right end of Mine's row. Returns the presets left, the edits the host saw, the loaded
    /// preset's name before and after, and whether the list is still open.
    fn click_in_mine(tag: &str, dx: f32) -> (Vec<String>, usize, [String; 2], bool) {
        let dir = std::env::temp_dir().join(format!("alias-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut library = Library::at(&dir);
        library.save("Mine", &FACTORY[2]).unwrap();
        library.save("Other", &FACTORY[3]).unwrap();
        let (host, p) = (Host::default(), AliasParams::default());
        let mut st = Ui_ { library, menu: true, ..Default::default() };
        let before = p.preset.read().unwrap().clone();
        let ctx = Context::default();
        style(&ctx);
        let name = Rect::from_min_size(pos2(300., 36.), vec2(230., 32.));
        // Yours: right of the factory columns, under its label.
        let list_w = 210. * FACTORY.len().div_ceil(FACTORY_ROWS) as f32;
        let at = name.left_bottom() + vec2(-40. + list_w + 8. + 6. + 198. - dx, 10. + 28. + 13.);
        let press = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        let mut t = 0.;
        for events in [vec![], vec![], vec![Event::PointerMoved(at)], vec![press(true)], vec![press(false)], vec![]] {
            if !st.menu {
                break;
            }
            t += 0.4;
            let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(WIDTH, HEIGHT))), time: Some(t), events, ..Default::default() };
            let _ = ctx.run(input, |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    let setter = ParamSetter::new(&host);
                    let load = |st: &Ui_, i: usize| {
                        let (u, _) = &st.library.entries[i - FACTORY.len()];
                        presets::apply_named(&setter, &p, &u.values, &u.name);
                    };
                    preset_menu(ui, &mut st, name, Some(0), None, &load);
                });
            });
        }
        let left = st.library.entries.iter().map(|(u, _)| u.name.clone()).collect();
        let _ = std::fs::remove_dir_all(&dir);
        let after = p.preset.read().unwrap().clone();
        (left, host.0.load(std::sync::atomic::Ordering::Relaxed), [before, after], st.menu)
    }

    #[test]
    fn the_cross_deletes_and_does_not_load() {
        let (left, edits, [before, after], open) = click_in_mine("cross", 13.);
        assert_eq!(left, ["Other"]);
        assert_eq!(edits, 0, "it loaded a preset");
        assert_eq!(after, before);
        assert!(open, "the list stays open");
    }

    #[test]
    fn the_name_loads_and_does_not_delete() {
        let (left, edits, [_, after], open) = click_in_mine("name", 150.);
        assert_eq!(left, ["Mine", "Other"]);
        assert!(edits > 0, "it loaded nothing");
        assert_eq!(after, "Mine");
        assert!(!open, "the list closes");
    }
}

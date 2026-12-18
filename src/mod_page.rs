//! The MOD tab (NAPKIN "ALIAS · MOD tab" round 1: A Cards, P1 "+ target" menu, sources b).
//! Four cards (LFO, ENV, STEPS, RANDOM): number, name, "+ target", their controls, a picture
//! with where they are now, and up to three targets with a two-way amount bar. Under them a
//! slim row for what you play (VELOCITY, KEY, WHEEL, PRESSURE), two targets each as chips you
//! drag sideways. "+ target" opens every knob by group: RATE, TONE, PLAY, then each FX slot.

use crate::editor::{font, set, text, BLUE, GREY, HOVER, PAPER, RED};
use crate::fx::{KNOBS, SPECS};
use crate::modulation::{self as m, CARDS, NAMES, SHAPES, SOURCES, STEPS, SYNTH_TARGETS};
use crate::{slot_fx, AliasParams};
use nih_plug::prelude::*;
use nih_plug_egui::egui::*;

#[derive(Default)]
pub struct State {
    /// The source whose "+ target" list is open, and where its button is.
    menu: Option<(usize, Rect)>,
}

impl State {
    /// The demo can open LFO's "+ target" list for screenshots (ALIAS_DEMO_MENU=1).
    pub fn demo() -> Self {
        let open = cfg!(feature = "demo") && std::env::var("ALIAS_DEMO_MENU").is_ok();
        Self { menu: open.then(|| (0, Rect::from_min_size(pos2(169., 169.), vec2(70., 21.)))) }
    }

    pub fn close(&mut self) {
        self.menu = None;
    }
}

/// Routes in use for a source, as (route index, target, amount).
fn targets(p: &AliasParams, src: usize) -> Vec<(usize, usize, f32)> {
    p.routes
        .iter()
        .enumerate()
        .filter(|(_, r)| r.src.value() as usize == src + 1)
        .map(|(i, r)| (i, r.dst.value().max(0) as usize, r.amt.value()))
        // A target past the list (a session from a build with more effects) is not drawn; the
        // audio skips it too (modulation::amounts).
        .filter(|&(_, t, _)| t < m::TARGETS)
        .collect()
}

/// How many routes are in use.
pub fn count(p: &AliasParams) -> usize {
    p.routes.iter().filter(|r| r.src.value() > 0).count()
}

/// Every routed knob's total amount and its first source, by the knob's parameter name (for the
/// rings on the SYNTH and FX tabs).
pub fn rings(p: &AliasParams) -> Vec<(String, f32, u8)> {
    let mut out: Vec<(String, f32, u8)> = Vec::new();
    for r in &p.routes {
        let src = r.src.value();
        if src <= 0 {
            continue;
        }
        let t = r.dst.value().max(0) as usize;
        let name = match m::target_fx(t) {
            Some((fx, j)) => if j < KNOBS { p.fx[fx].knob(j).name().to_string() } else { p.fx[fx].mix.name().to_string() },
            None => crate::synth_target(p, t).name().to_string(),
        };
        match out.iter_mut().find(|o| o.0 == name) {
            Some(o) => o.1 += r.amt.value() / 100.,
            None => out.push((name, r.amt.value() / 100., src as u8)),
        }
    }
    out
}

fn shown_name(t: usize) -> String {
    match m::target_fx(t) {
        Some((fx, j)) => format!("{} · {}", SPECS[fx].name, if j < KNOBS { SPECS[fx].knobs[j].name } else { "MIX" }),
        None => {
            let (g, n) = SYNTH_TARGETS[t.min(m::SYNTH_N - 1)];
            format!("{g} · {n}")
        }
    }
}

/// A knob name's short form for the slim row's chips.
fn abbrev(name: &str) -> &str {
    match name {
        "RATE Hz" => "RATE",
        "ENV DECAY" => "E.DEC",
        "LFO RATE" => "L.RATE",
        "LFO DEPTH" => "L.DEP",
        "VELOCITY" => "VEL",
        "WHEEL" => "WHL",
        "SPREAD" => "SPRD",
        "CUTOFF" => "CUT",
        "ATTACK" => "ATK",
        "DECAY" => "DEC",
        "SUSTAIN" => "SUS",
        "RELEASE" => "REL",
        "GLIDE" => "GLD",
        "OUTPUT" => "OUT",
        "FORMANT" => "FMT",
        "PUNCH" => "PNCH",
        "INPUT" => "IN",
        "RATIO" => "RAT",
        "DRIVE" => "DRV",
        "BLEND" => "BLND",
        "FEEDBK" => "FB",
        "CENTRE" => "CNTR",
        "DRIFT" => "DRFT",
        "MANUAL" => "MAN",
        "DEPTH" => "DEP",
        "CROSS" => "CRS",
        "WIDTH" => "WID",
        "SHIFT" => "SHFT",
        "GROWL" => "GRWL",
        "TONE" => "TONE",
        other => other,
    }
}

/// A number in a blue disc.
fn badge(ui: &Ui, c: Pos2, n: usize, r: f32) {
    ui.painter().circle_filled(c, r, BLUE);
    text(ui, c, Align2::CENTER_CENTER, n.to_string(), r * 1.05, PAPER);
}

/// "‹ value ›" that steps an IntParam.
fn stepper(ui: &mut Ui, setter: &ParamSetter, p: &IntParam, r: Rect, id: &str) {
    ui.painter().rect_filled(r, r.height() / 2., PAPER);
    let v = p.value();
    let (lo, hi) = (p.range().unnormalize(0.), p.range().unnormalize(1.));
    for (dx, d, glyph) in [(0., -1, "‹"), (r.width() - 22., 1, "›")] {
        let b = Rect::from_min_size(r.min + vec2(dx, 0.), vec2(22., r.height()));
        let resp = ui.interact(b, ui.id().with(id).with(d), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let can = if d < 0 { v > lo } else { v < hi };
        if resp.hovered() && can {
            ui.painter().circle_filled(b.center(), 8., HOVER);
        }
        text(ui, b.center() - vec2(0., 1.), Align2::CENTER_CENTER, glyph, 16., if can { RED } else { BLUE.gamma_multiply(0.3) });
        if resp.clicked() && can {
            set(setter, p, v + d);
        }
    }
    text(ui, r.center(), Align2::CENTER_CENTER, p.normalized_value_to_string(p.unmodulated_normalized_value(), true), 11.5, BLUE);
}

/// "NAME value" you drag sideways; double-click resets.
fn drag_value<P: Param>(ui: &mut Ui, setter: &ParamSetter, p: &P, at: Pos2, name: &str) -> f32 {
    let val = p.normalized_value_to_string(p.unmodulated_normalized_value(), true);
    let g1 = ui.painter().layout_no_wrap(name.to_string(), font(8.5), BLUE);
    let g2 = ui.painter().layout_no_wrap(val.clone(), font(11.), BLUE);
    let w = g1.size().x + 4. + g2.size().x;
    let r = Rect::from_min_size(at - vec2(0., 9.), vec2(w, 18.));
    let resp = ui.interact(r, ui.id().with(p.name()), Sense::click_and_drag()).on_hover_cursor(CursorIcon::ResizeHorizontal);
    if resp.drag_started() {
        setter.begin_set_parameter(p);
    }
    if resp.dragged() {
        let d = resp.drag_delta().x - resp.drag_delta().y;
        let fine = if ui.input(|i| i.modifiers.shift) { 0.0008 } else { 0.004 };
        setter.set_parameter_normalized(p, (p.unmodulated_normalized_value() + d * fine).clamp(0., 1.));
    }
    if resp.drag_stopped() {
        setter.end_set_parameter(p);
    }
    if resp.double_clicked() {
        set(setter, p, p.default_plain_value());
    }
    if resp.hovered() || resp.dragged() {
        ui.painter().rect_filled(r.expand(2.), 5, HOVER);
    }
    ui.painter().galley(pos2(at.x, at.y - g1.size().y / 2. + 1.), g1, BLUE.gamma_multiply(0.7));
    let x2 = at.x + w - g2.size().x;
    ui.painter().text(pos2(x2, at.y), Align2::LEFT_CENTER, val, font(11.), BLUE);
    w
}

/// A two-way amount bar (−100..100) you drag; double-click sets 0.
fn amount_bar(ui: &mut Ui, setter: &ParamSetter, p: &FloatParam, bar: Rect, id: impl std::hash::Hash) {
    let hit = bar.expand2(vec2(6., 8.));
    let resp = ui.interact(hit, ui.id().with(id), Sense::click_and_drag()).on_hover_cursor(CursorIcon::ResizeHorizontal);
    if resp.drag_started() {
        setter.begin_set_parameter(p);
    }
    if resp.dragged() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let v = ((pos.x - bar.left()) / bar.width()).clamp(0., 1.);
            if resp.clicked() {
                set(setter, p, p.preview_plain(v));
            } else {
                setter.set_parameter_normalized(p, v);
            }
        }
    }
    if resp.drag_stopped() {
        setter.end_set_parameter(p);
    }
    if resp.double_clicked() {
        set(setter, p, 0.);
    }
    let v = p.unmodulated_normalized_value();
    let mid = bar.center().x;
    let x = bar.left() + bar.width() * v;
    ui.painter().rect_filled(bar, 3, PAPER);
    ui.painter().rect_filled(Rect::from_min_max(pos2(mid.min(x), bar.top()), pos2(mid.max(x), bar.bottom())), 3, RED);
    ui.painter().line_segment([pos2(mid, bar.top() - 3.), pos2(mid, bar.bottom() + 3.)], Stroke::new(1.5, BLUE.gamma_multiply(0.5)));
    let thumb = Rect::from_center_size(pos2(x, bar.center().y), vec2(10., 16.));
    ui.painter().rect_filled(thumb, 4, if resp.hovered() || resp.dragged() { BLUE.gamma_multiply(0.8) } else { BLUE });
}

/// The source's picture: its shape with a red line where it is now (STEPS: bars you draw).
fn picture(ui: &mut Ui, setter: &ParamSetter, p: &AliasParams, src: usize, r: Rect, now: f32) {
    ui.painter().rect_filled(r, 10, PAPER);
    let inner = r.shrink2(vec2(6., 5.));
    let y_of = |v: f32| inner.center().y - v * inner.height() / 2.;
    let q = &p.m;
    match src {
        2 => {
            // STEPS: click or drag across the bars to draw them.
            let mut steps = p.mod_steps.read().map(|s| *s).unwrap_or(m::DEFAULT_STEPS);
            let bw = inner.width() / STEPS as f32;
            let resp = ui.interact(r, ui.id().with("steps-draw"), Sense::click_and_drag()).on_hover_cursor(CursorIcon::Crosshair);
            if resp.dragged() || resp.clicked() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    let i = (((pos.x - inner.left()) / bw).floor() as i32).clamp(0, STEPS as i32 - 1) as usize;
                    steps[i] = ((inner.bottom() - pos.y) / inner.height()).clamp(0., 1.);
                    if let Ok(mut s) = p.mod_steps.write() {
                        *s = steps;
                    }
                    crate::gesture::mark_edit(setter, p);
                }
            }
            let at = ((now + 1.) / 2.).clamp(0., 1.);
            for (i, v) in steps.iter().enumerate() {
                let x = inner.left() + bw * i as f32;
                let hh = (v * inner.height()).max(2.);
                let on = (v - at).abs() < 0.001;
                ui.painter().rect_filled(Rect::from_min_max(pos2(x + 1., inner.bottom() - hh), pos2(x + bw - 1., inner.bottom())), 2, if on { RED } else { BLUE });
            }
            let _ = setter;
        }
        _ => {
            let n = 80;
            let pts: Vec<Pos2> = (0..=n)
                .map(|i| {
                    let u = i as f32 / n as f32;
                    let v = match src {
                        0 => m::shape(q.lfo_shape.value().max(0) as usize, (u * 2.) as f64),
                        1 => {
                            let a = (q.env_att.value() / (q.env_att.value() + q.env_dec.value())).clamp(0.04, 0.5) * 0.5;
                            let sus = q.env_sus.value() / 100.;
                            if u < a { u / a } else { sus + (1. - sus) * (-(u - a) * 8.).exp() }
                        }
                        _ => m::hashed((u * 9.) as i64) * 0.8,
                    };
                    let v = if src == 1 { v * 2. - 1. } else { v };
                    pos2(inner.left() + u * inner.width(), y_of(v))
                })
                .collect();
            ui.painter().add(Shape::line(pts, Stroke::new(2., BLUE)));
            // Where the source is now.
            let v = if src == 1 { now * 2. - 1. } else { now };
            ui.painter().circle_filled(pos2(inner.right() - 6., y_of(v.clamp(-1., 1.))), 4.5, RED);
        }
    }
}

pub fn show(ui: &mut Ui, setter: &ParamSetter, p: &AliasParams, st: &mut State, area: Rect, now: [f32; SOURCES]) {
    let gap = 10.;
    let w = (area.width() - gap * 3.) / 4.;
    let card_h = 180.;
    for src in 0..CARDS {
        let r = Rect::from_min_size(area.min + vec2(src as f32 * (w + gap), 0.), vec2(w, card_h));
        card(ui, setter, p, st, r, src, now[src]);
    }
    for k in 0..(SOURCES - CARDS) {
        let src = CARDS + k;
        let r = Rect::from_min_size(area.min + vec2(k as f32 * (w + gap), card_h + 8.), vec2(w, area.height() - card_h - 8.));
        slim(ui, setter, p, st, r, src, now[src]);
    }
    if let Some((src, at)) = st.menu {
        target_menu(ui, setter, p, st, src, at);
    }
}

/// "+ target": opens the menu for `src`.
fn plus(ui: &mut Ui, st: &mut State, r: Rect, src: usize, label: &str) {
    let open = st.menu.is_some_and(|(s, _)| s == src);
    let resp = ui.interact(r, ui.id().with("mod-plus").with(src), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    ui.painter().rect_filled(r, r.height() / 2., if open { BLUE } else if resp.hovered() { HOVER } else { PAPER });
    text(ui, r.center(), Align2::CENTER_CENTER, label, 11., if open { PAPER } else { BLUE });
    if resp.clicked() {
        st.menu = if open { None } else { Some((src, r)) };
    }
}

fn remove(ui: &mut Ui, setter: &ParamSetter, p: &AliasParams, at: Pos2, route: usize) {
    let x = Rect::from_center_size(at, vec2(18., 18.));
    let resp = ui.interact(x, ui.id().with("mod-x").with(route), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    if resp.hovered() {
        ui.painter().circle_filled(x.center(), 8., HOVER);
    }
    text(ui, x.center(), Align2::CENTER_CENTER, "×", 14., if resp.hovered() { RED } else { BLUE });
    if resp.clicked() {
        let r = &p.routes[route];
        set(setter, &r.src, 0);
        set(setter, &r.dst, 0);
        set(setter, &r.amt, 0.);
    }
}

fn card(ui: &mut Ui, setter: &ParamSetter, p: &AliasParams, st: &mut State, r: Rect, src: usize, now: f32) {
    ui.painter().rect_filled(r, 18, GREY);
    badge(ui, r.min + vec2(21., 19.), src + 1, 11.);
    let name = ui.painter().text(r.min + vec2(38., 19.), Align2::LEFT_CENTER, NAMES[src], font(15.), RED);
    let q = &p.m;
    let per_note = src == 1 || (src == 3 && q.rnd_rate.value() == 0);
    if per_note {
        text(ui, pos2(name.right() + 6., r.top() + 20.), Align2::LEFT_CENTER, "per note", 10., BLUE.gamma_multiply(0.6));
    }
    let ts = targets(p, src);
    if ts.len() < m::max_targets(src) {
        plus(ui, st, Rect::from_min_size(pos2(r.right() - 80., r.top() + 9.), vec2(70., 21.)), src, "+ target");
    } else {
        text(ui, pos2(r.right() - 12., r.top() + 19.), Align2::RIGHT_CENTER, "3 TARGETS", 10., BLUE.gamma_multiply(0.7));
    }

    // Controls.
    let y = r.top() + 44.;
    match src {
        0 => {
            stepper(ui, setter, &q.lfo_rate, Rect::from_min_size(pos2(r.left() + 10., y - 10.), vec2(84., 20.)), "lfo-rate");
            let shape = q.lfo_shape.value().max(0) as usize;
            for (i, _) in SHAPES.iter().enumerate() {
                let b = Rect::from_min_size(pos2(r.left() + 102. + i as f32 * 30., y - 10.), vec2(26., 20.));
                let resp = ui.interact(b, ui.id().with("lfo-shape").with(i), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                let on = i == shape;
                ui.painter().rect_filled(b, 6, if on { BLUE } else if resp.hovered() { HOVER } else { PAPER });
                let ink = if on { PAPER } else { BLUE };
                let pts: Vec<Pos2> = (0..=20).map(|k| { let u = k as f32 / 20.; pos2(b.left() + 4. + u * (b.width() - 8.), b.center().y - m::shape(i, u as f64) * 5.5) }).collect();
                ui.painter().add(Shape::line(pts, Stroke::new(1.6, ink)));
                if resp.clicked() {
                    set(setter, &q.lfo_shape, i as i32);
                }
            }
        }
        1 => {
            let mut x = r.left() + 12.;
            x += drag_value(ui, setter, &q.env_att, pos2(x, y), "A") + 12.;
            x += drag_value(ui, setter, &q.env_dec, pos2(x, y), "D") + 12.;
            drag_value(ui, setter, &q.env_sus, pos2(x, y), "S");
        }
        2 => {
            stepper(ui, setter, &q.steps_rate, Rect::from_min_size(pos2(r.left() + 10., y - 10.), vec2(84., 20.)), "steps-rate");
            text(ui, pos2(r.left() + 104., y), Align2::LEFT_CENTER, "draw the bars", 10., BLUE.gamma_multiply(0.6));
        }
        _ => {
            stepper(ui, setter, &q.rnd_rate, Rect::from_min_size(pos2(r.left() + 10., y - 10.), vec2(84., 20.)), "rnd-rate");
            drag_value(ui, setter, &q.rnd_smooth, pos2(r.left() + 104., y), "SMOOTH");
        }
    }
    picture(ui, setter, p, src, Rect::from_min_size(pos2(r.left() + 10., r.top() + 60.), vec2(r.width() - 20., 34.)), now);

    // Targets.
    let mut ty = r.top() + 108.;
    for (route, t, amt) in ts.iter().copied() {
        text(ui, pos2(r.left() + 12., ty), Align2::LEFT_CENTER, shown_name(t), 10.5, BLUE);
        text(ui, pos2(r.right() - 30., ty), Align2::RIGHT_CENTER, format!("{:+.0}", amt), 11.5, BLUE);
        remove(ui, setter, p, pos2(r.right() - 16., ty), route);
        amount_bar(ui, setter, &p.routes[route].amt, Rect::from_min_size(pos2(r.left() + 12., ty + 11.), vec2(r.width() - 24., 6.)), ("mod-amt", route));
        ty += 26.;
    }
    if ts.is_empty() {
        text(ui, pos2(r.left() + 12., ty + 4.), Align2::LEFT_CENTER, "+ target: pick any knob", 10.5, BLUE.gamma_multiply(0.55));
    }
}

/// A slim row: what you play, with up to two targets as chips you drag sideways.
fn slim(ui: &mut Ui, setter: &ParamSetter, p: &AliasParams, st: &mut State, r: Rect, src: usize, now: f32) {
    ui.painter().rect_filled(r, 14, GREY);
    badge(ui, pos2(r.left() + 20., r.center().y), src + 1, 11.);
    let name = ui.painter().text(pos2(r.left() + 37., r.center().y), Align2::LEFT_CENTER, NAMES[src], font(12.5), RED);
    // A small level meter under the name.
    let lv = if src == 5 { (now + 1.) / 2. } else { now }.clamp(0., 1.);
    let meter = Rect::from_min_size(pos2(r.left() + 37., r.center().y + 9.), vec2(name.width(), 3.));
    ui.painter().rect_filled(meter, 1, PAPER);
    ui.painter().rect_filled(Rect::from_min_size(meter.min, vec2(meter.width() * lv, 3.)), 1, BLUE);
    let ts = targets(p, src);
    // The chips share what is left of the row, so two always fit: long names are cut short,
    // the amount always shows.
    let room_plus = ts.len() < m::max_targets(src);
    let left = name.right() + 10.;
    let right = r.right() - if room_plus { 36. } else { 8. };
    let each = if ts.is_empty() { 0. } else { ((right - left) - 6. * (ts.len() as f32 - 1.)) / ts.len() as f32 };
    let mut x = left;
    for (route, t, amt) in ts.iter().copied() {
        let short = match m::target_fx(t) {
            Some((fx, j)) => if j < KNOBS { SPECS[fx].knobs[j].name } else { "MIX" }.to_string(),
            None => SYNTH_TARGETS[t.min(m::SYNTH_N - 1)].1.to_string(),
        };
        let value = format!("{amt:+.0}");
        let vw = ui.painter().layout_no_wrap(value.clone(), font(10.5), BLUE).size().x;
        let natural = ui.painter().layout_no_wrap(format!("{short} "), font(10.5), BLUE).size().x + vw + 30.;
        let cw = natural.min(each);
        let chip = Rect::from_min_size(pos2(x, r.center().y - 10.), vec2(cw, 20.));
        let room = cw - vw - 29.;
        let wide = |t: &str| ui.painter().layout_no_wrap(t.to_string(), font(10.5), BLUE).size().x;
        // The full name, else its short form, else cut.
        let label = if wide(&short) <= room {
            short.clone()
        } else if wide(abbrev(&short)) <= room {
            abbrev(&short).to_string()
        } else {
            let mut cut: Vec<char> = abbrev(&short).chars().collect();
            while cut.len() > 1 && wide(&cut.iter().collect::<String>()) > room {
                cut.pop();
            }
            cut.into_iter().collect()
        };
        let a = &p.routes[route].amt;
        let resp = ui.interact(chip, ui.id().with("mod-chip").with(route), Sense::click_and_drag()).on_hover_cursor(CursorIcon::ResizeHorizontal);
        if resp.drag_started() {
            setter.begin_set_parameter(a);
        }
        if resp.dragged() {
            setter.set_parameter_normalized(a, (a.unmodulated_normalized_value() + resp.drag_delta().x * 0.004).clamp(0., 1.));
        }
        if resp.drag_stopped() {
            setter.end_set_parameter(a);
        }
        if resp.double_clicked() {
            set(setter, a, 0.);
        }
        ui.painter().rect_filled(chip, 10, if resp.hovered() || resp.dragged() { HOVER } else { PAPER });
        text(ui, pos2(chip.left() + 8., chip.center().y), Align2::LEFT_CENTER, label, 10.5, BLUE);
        text(ui, pos2(chip.right() - 20., chip.center().y), Align2::RIGHT_CENTER, value, 10.5, BLUE);
        remove(ui, setter, p, pos2(chip.right() - 10., chip.center().y), route);
        x = chip.right() + 6.;
    }
    if room_plus {
        plus(ui, st, Rect::from_min_size(pos2(r.right() - 30., r.center().y - 10.), vec2(20., 20.)), src, "+");
    }
    if ts.is_empty() {
        text(ui, pos2(r.right() - 38., r.center().y), Align2::RIGHT_CENTER, "no target", 10., BLUE.gamma_multiply(0.55));
    }
}

/// Every knob a route can move, by group: RATE, TONE, PLAY, then each FX slot.
fn target_menu(ui: &Ui, setter: &ParamSetter, p: &AliasParams, st: &mut State, src: usize, at: Rect) {
    let mut cols: Vec<(String, Vec<(usize, String)>)> = Vec::new();
    for g in ["RATE", "TONE", "PLAY"] {
        let ks = SYNTH_TARGETS.iter().enumerate().filter(|(_, (gg, _))| *gg == g).map(|(t, (_, n))| (t, n.to_string())).collect();
        cols.push((g.to_string(), ks));
    }
    let slots = p.fx_slots.read().map(|s| crate::clean_slots(*s)).unwrap_or_default();
    for (i, fx) in slots.iter().enumerate().filter_map(|(i, &s)| slot_fx(s).map(|f| (i, f))) {
        let mut ks: Vec<(usize, String)> = (0..KNOBS).map(|j| (m::fx_target(fx, j), SPECS[fx].knobs[j].name.to_string())).collect();
        ks.push((m::fx_target(fx, KNOBS), "MIX".into()));
        cols.push((format!("FX {} · {}", i + 1, SPECS[fx].name), ks));
    }
    let used: Vec<usize> = targets(p, src).iter().map(|t| t.1).collect();
    let cw = 112.;
    let rows = cols.iter().map(|c| c.1.len()).max().unwrap_or(1);
    let size = vec2(cols.len() as f32 * cw + 12., rows as f32 * 22. + 56.);
    let screen = ui.ctx().screen_rect();
    let x = (at.left() - 10.).min(screen.right() - 10. - size.x).max(screen.left() + 10.);
    let y = (at.bottom() + 6.).min(screen.bottom() - 10. - size.y).max(screen.top() + 10.);
    let r = Rect::from_min_size(pos2(x, y), size);
    let mut picked = None;
    Area::new(Id::new("mod-target-menu")).order(Order::Foreground).fixed_pos(r.min).show(ui.ctx(), |ui| {
        let _ = ui.allocate_exact_size(r.size(), Sense::click());
        let painter = ui.painter();
        painter.rect_filled(r.translate(vec2(3., 3.)), 12, RED);
        painter.rect_filled(r, 12, PAPER);
        painter.rect_stroke(r, 12, Stroke::new(2.5, BLUE), StrokeKind::Inside);
        painter.text(r.min + vec2(14., 16.), Align2::LEFT_CENTER, format!("SEND {} {} TO…", src + 1, NAMES[src]), font(11.), RED);
        if slots.iter().all(|&s| slot_fx(s).is_none()) {
            painter.text(pos2(r.right() - 14., r.top() + 16.), Align2::RIGHT_CENTER, "effects in the FX tab show here", font(10.), BLUE.gamma_multiply(0.55));
        }
        for (c, (g, ks)) in cols.iter().enumerate() {
            let cx = r.left() + 6. + c as f32 * cw;
            painter.text(pos2(cx + 8., r.top() + 36.), Align2::LEFT_CENTER, g, font(10.), BLUE.gamma_multiply(0.6));
            for (i, (t, n)) in ks.iter().enumerate() {
                let row = Rect::from_min_size(pos2(cx, r.top() + 46. + i as f32 * 22.), vec2(cw - 6., 21.));
                let is_used = used.contains(t);
                let resp = ui.interact(row, Id::new("mod-target").with(*t), if is_used { Sense::hover() } else { Sense::click() });
                if resp.hovered() && !is_used {
                    ui.painter().rect_filled(row, 7, HOVER);
                }
                let ink = if is_used { BLUE.gamma_multiply(0.35) } else { BLUE };
                ui.painter().text(row.left_center() + vec2(8., 0.), Align2::LEFT_CENTER, n, font(12.5), ink);
                if is_used {
                    ui.painter().text(row.right_center() - vec2(8., 0.), Align2::RIGHT_CENTER, "in", font(10.), ink);
                }
                if resp.clicked() && !is_used {
                    picked = Some(*t);
                }
            }
        }
    });
    if let Some(t) = picked {
        if let Some(free) = p.routes.iter().position(|r| r.src.value() == 0) {
            let r = &p.routes[free];
            set(setter, &r.dst, t as i32);
            // A fresh route starts at +30: you hear it, then set it.
            set(setter, &r.amt, 30.);
            set(setter, &r.src, src as i32 + 1);
        }
        st.menu = None;
    } else if ui.input(|i| i.pointer.any_click() && i.pointer.interact_pos().is_some_and(|q| !r.contains(q) && !at.contains(q))) {
        st.menu = None;
    }
}

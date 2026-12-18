//! The FX tab (NAPKIN "ALIAS · FX tab" round 1: layout 1 Strips, 5 slots, Riso inks, tabs above
//! the rack). Empty by default: a slot's "+" opens the list of the five free
//! SpaceKidLabs effects (DIODE, PHASER, CHORUS, DELAY, REVERB), each can sit
//! in one slot. A filled slot is a strip: its number (drag it onto another slot to swap them),
//! name, on dot and ×, the mode menu, the main knob, three small knobs and MIX. The sound runs
//! slot 1 to 5, after the synth's OUTPUT and before its limiter.

use crate::editor::{font, knob_sized, set, text, KnobSize, BLUE, GREY, HOVER, PAPER, PINK, RED};
use crate::fx::{N, SPECS};
use crate::{slot_fx, AliasParams, SLOTS};
use nih_plug::prelude::*;
use nih_plug_egui::egui::*;

#[derive(Default)]
pub struct State {
    /// The slot whose "+" list is open.
    add_menu: Option<usize>,
    /// The slot whose mode list is open.
    mode_menu: Option<usize>,
    /// The slot being dragged by its number.
    drag: Option<usize>,
}

impl State {
    /// The demo can open a slot's "+" list for screenshots (ALIAS_DEMO_ADD=1..5).
    pub fn demo() -> Self {
        let add_menu = if cfg!(feature = "demo") {
            std::env::var("ALIAS_DEMO_ADD").ok().and_then(|v| v.parse::<usize>().ok()).filter(|n| (1..=SLOTS).contains(n)).map(|n| n - 1)
        } else {
            None
        };
        Self { add_menu, ..Default::default() }
    }

    pub fn close(&mut self) {
        self.add_menu = None;
        self.mode_menu = None;
    }
}

const BIG: KnobSize = KnobSize { r: 22., label: 12., value: 13., label_dy: 34., value_dy: 49., hit: vec2(90., 96.), hit_dy: 18. };
const SMALL: KnobSize = KnobSize { r: 12., label: 9.5, value: 10.5, label_dy: 20., value_dy: 31., hit: vec2(54., 56.), hit_dy: 12. };

fn slots(p: &AliasParams) -> [u8; SLOTS] {
    p.fx_slots.read().map(|s| crate::clean_slots(*s)).unwrap_or_default()
}

fn write_slots(setter: &ParamSetter, p: &AliasParams, v: [u8; SLOTS]) {
    if let Ok(mut s) = p.fx_slots.write() {
        *s = crate::clean_slots(v);
    }
    crate::gesture::mark_edit(setter, p);
}

/// A dashed rounded rectangle.
fn dashed(ui: &Ui, r: Rect, radius: f32, stroke: Stroke) {
    let mut pts = Vec::new();
    let corners = [
        (pos2(r.right() - radius, r.top() + radius), -0.5),
        (pos2(r.right() - radius, r.bottom() - radius), 0.),
        (pos2(r.left() + radius, r.bottom() - radius), 0.5),
        (pos2(r.left() + radius, r.top() + radius), 1.),
    ];
    for (c, a0) in corners {
        for i in 0..=6 {
            let a = (a0 + i as f32 / 12.) * std::f32::consts::PI;
            pts.push(c + vec2(a.cos(), a.sin()) * radius);
        }
    }
    pts.push(pts[0]);
    ui.painter().extend(Shape::dashed_line(&pts, stroke, 6., 5.));
}

/// A small down-pointing triangle.
fn caret(ui: &Ui, at: Pos2, color: Color32) {
    ui.painter().add(Shape::convex_polygon(vec![at + vec2(-4., -2.), at + vec2(4., -2.), at + vec2(0., 3.)], color, Stroke::NONE));
}

/// Six dots: the strip's drag handle.
fn grip(ui: &Ui, at: Pos2, color: Color32) {
    for (dx, dy) in [(0., -4.), (0., 0.), (0., 4.), (4., -4.), (4., 0.), (4., 4.)] {
        ui.painter().circle_filled(at + vec2(dx, dy), 1.2, color);
    }
}

pub fn show(ui: &mut Ui, setter: &ParamSetter, p: &AliasParams, st: &mut State, area: Rect) {
    let gap = 10.;
    let w = (area.width() - gap * (SLOTS - 1) as f32) / SLOTS as f32;
    let slot_rect = |i: usize| Rect::from_min_size(area.min + vec2(i as f32 * (w + gap), 0.), vec2(w, area.height()));
    let mut s = slots(p);

    for i in 0..SLOTS {
        let r = slot_rect(i);
        if i > 0 {
            text(ui, pos2(r.left() - gap / 2., r.center().y), Align2::CENTER_CENTER, "›", 14., BLUE.gamma_multiply(0.6));
        }
        match slot_fx(s[i]) {
            Some(fx) => {
                if strip(ui, setter, p, st, r, i, fx) {
                    s[i] = 0;
                    write_slots(setter, p, s);
                }
            }
            None => {
                let resp = ui.interact(r, ui.id().with("fx-add").with(i), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                if resp.hovered() || st.add_menu == Some(i) {
                    ui.painter().rect_filled(r, 18, PINK);
                }
                dashed(ui, r.shrink(1.), 18., Stroke::new(2., BLUE.gamma_multiply(0.55)));
                let ink = BLUE.gamma_multiply(0.6);
                text(ui, r.center() - vec2(0., 18.), Align2::CENTER_CENTER, "+", 30., ink);
                text(ui, r.center() + vec2(0., 10.), Align2::CENTER_CENTER, "add effect", 14., ink);
                text(ui, r.center() + vec2(0., 28.), Align2::CENTER_CENTER, format!("slot {}", i + 1), 11., ink);
                if resp.clicked() {
                    st.add_menu = if st.add_menu == Some(i) { None } else { Some(i) };
                    st.mode_menu = None;
                }
            }
        }
    }

    // Dragging a strip by its number: drop it on another slot to swap the two.
    if let Some(from) = st.drag {
        let pointer = ui.input(|i| i.pointer.interact_pos());
        let released = ui.input(|i| i.pointer.any_released());
        if let Some(pos) = pointer {
            if let Some(to) = (0..SLOTS).find(|&j| slot_rect(j).contains(pos)) {
                if to != from {
                    ui.painter().rect_stroke(slot_rect(to), 18, Stroke::new(2.5, RED), StrokeKind::Inside);
                }
                if released && to != from {
                    s.swap(from, to);
                    write_slots(setter, p, s);
                }
            }
            if let Some(fx) = slot_fx(s[from]).filter(|_| !released) {
                let tag = Rect::from_center_size(pos + vec2(0., -14.), vec2(96., 24.));
                let painter = ui.painter().clone().with_layer_id(LayerId::new(Order::Tooltip, Id::new("fx-drag")));
                painter.rect_filled(tag.translate(vec2(3., 3.)), 12, RED);
                painter.rect_filled(tag, 12, PAPER);
                painter.rect_stroke(tag, 12, Stroke::new(2., BLUE), StrokeKind::Inside);
                painter.text(tag.center(), Align2::CENTER_CENTER, SPECS[fx].name, font(13.), BLUE);
            }
        }
        if released || pointer.is_none() {
            st.drag = None;
        }
    }

    if let Some(i) = st.add_menu {
        add_menu(ui, setter, p, st, slot_rect(i), i, s);
    }
    if let Some(i) = st.mode_menu {
        match slot_fx(s[i]) {
            Some(fx) => mode_menu(ui, setter, p, st, slot_rect(i), fx),
            None => st.mode_menu = None,
        }
    }
}

/// One filled slot. Returns true when its × was clicked.
fn strip(ui: &mut Ui, setter: &ParamSetter, p: &AliasParams, st: &mut State, r: Rect, slot: usize, fx: usize) -> bool {
    let spec = &SPECS[fx];
    let f = &p.fx[fx];
    let on = f.on.value();
    let painter = ui.painter();
    painter.rect_filled(r, 18, GREY);
    if st.drag == Some(slot) {
        painter.rect_stroke(r, 18, Stroke::new(2., BLUE.gamma_multiply(0.4)), StrokeKind::Inside);
    }

    // Top row: number + grip (drag), name, on dot, ×.
    let handle = Rect::from_min_size(r.min + vec2(6., 6.), vec2(30., 24.));
    let h = ui.interact(handle, ui.id().with("fx-grip").with(slot), Sense::drag()).on_hover_cursor(CursorIcon::Grab);
    if h.drag_started() {
        st.drag = Some(slot);
        st.close();
    }
    let ink = if h.hovered() || st.drag == Some(slot) { RED } else { BLUE.gamma_multiply(0.7) };
    text(ui, r.min + vec2(14., 18.), Align2::CENTER_CENTER, (slot + 1).to_string(), 12., ink);
    grip(ui, r.min + vec2(22., 18.), ink);
    text(ui, r.min + vec2(36., 18.), Align2::LEFT_CENTER, spec.name, 15., if on { RED } else { RED.gamma_multiply(0.45) });

    let dot = Rect::from_center_size(pos2(r.right() - 42., r.top() + 18.), vec2(22., 22.));
    let d = ui.interact(dot, ui.id().with("fx-on").with(slot), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    if on {
        ui.painter().circle_filled(dot.center(), 6.5, BLUE);
    } else {
        ui.painter().circle_stroke(dot.center(), 5.5, Stroke::new(2., BLUE));
    }
    if d.hovered() {
        ui.painter().circle_stroke(dot.center(), 10., Stroke::new(1., BLUE.gamma_multiply(0.4)));
    }
    if d.clicked() {
        set(setter, &f.on, !on);
    }
    let x = Rect::from_center_size(pos2(r.right() - 18., r.top() + 18.), vec2(22., 22.));
    let xr = ui.interact(x, ui.id().with("fx-x").with(slot), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    if xr.hovered() {
        ui.painter().circle_filled(x.center(), 10., HOVER);
    }
    text(ui, x.center(), Align2::CENTER_CENTER, "×", 17., if xr.hovered() { RED } else { BLUE });

    // Mode menu button.
    let mode = (f.mode.value().max(0) as usize).min(spec.modes.len() - 1);
    let label = spec.modes[mode];
    let tw = ui.painter().layout_no_wrap(label.to_string(), font(11.5), BLUE).size().x;
    let mr = Rect::from_min_size(r.min + vec2(10., 34.), vec2(tw + 30., 22.));
    let m = ui.interact(mr, ui.id().with("fx-mode").with(slot), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    let open = st.mode_menu == Some(slot);
    ui.painter().rect_filled(mr, 11, if open { BLUE } else if m.hovered() { HOVER } else { PAPER });
    let fg = if open { PAPER } else { BLUE };
    text(ui, mr.left_center() + vec2(10., 0.), Align2::LEFT_CENTER, label, 11.5, fg);
    caret(ui, mr.right_center() - vec2(11., 0.), fg);
    if m.clicked() {
        st.mode_menu = if open { None } else { Some(slot) };
        st.add_menu = None;
    }

    // The main knob, then three small ones.
    let cx = r.center().x;
    knob_sized(ui, setter, f.knob(0), pos2(cx, r.top() + 88.), spec.knobs[0].name, BIG);
    let sp = (r.width() - 16.) / 3.;
    for j in 1..4 {
        let kx = r.left() + 8. + sp * (j - 1) as f32 + sp / 2.;
        knob_sized(ui, setter, f.knob(j), pos2(kx, r.top() + 170.), spec.knobs[j].name, SMALL);
    }

    // MIX: a slider.
    let y = r.bottom() - 13.;
    text(ui, pos2(r.left() + 12., y), Align2::LEFT_CENTER, "MIX", 11., BLUE);
    let bar = Rect::from_min_max(pos2(r.left() + 42., y - 3.), pos2(r.right() - 60., y + 3.));
    let hit = bar.expand2(vec2(6., 9.));
    let resp = ui.interact(hit, ui.id().with("fx-mix").with(slot), Sense::click_and_drag()).on_hover_cursor(CursorIcon::ResizeHorizontal);
    if resp.drag_started() {
        setter.begin_set_parameter(&f.mix);
    }
    if resp.dragged() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let v = ((pos.x - bar.left()) / bar.width()).clamp(0., 1.);
            if resp.clicked() {
                set(setter, &f.mix, f.mix.preview_plain(v));
            } else {
                setter.set_parameter_normalized(&f.mix, v);
            }
        }
    }
    if resp.drag_stopped() {
        setter.end_set_parameter(&f.mix);
    }
    if resp.double_clicked() {
        set(setter, &f.mix, f.mix.default_plain_value());
    }
    let v = f.mix.unmodulated_normalized_value();
    ui.painter().rect_filled(bar, 3, PAPER);
    ui.painter().rect_filled(Rect::from_min_max(bar.min, pos2(bar.left() + bar.width() * v, bar.max.y)), 3, RED);
    let thumb = Rect::from_center_size(pos2(bar.left() + bar.width() * v, y), vec2(11., 17.));
    ui.painter().rect_filled(thumb, 4, if resp.hovered() || resp.dragged() { BLUE.gamma_multiply(0.8) } else { BLUE });
    text(ui, pos2(r.right() - 10., y), Align2::RIGHT_CENTER, format!("{:.0}%", f.mix.value()), 12., BLUE);

    xr.clicked()
}

/// A list in its own layer over the page; returns the row clicked. `dim(i)` rows show "in" and
/// can't be picked. Clicking outside it (and outside `owner`) closes it.
fn list(ui: &Ui, id: &str, anchor: Rect, title: Option<&str>, rows: &[&str], on: Option<usize>, dim: &dyn Fn(usize) -> bool) -> (Option<usize>, bool) {
    let row_h = 23.;
    let head = if title.is_some() { 22. } else { 0. };
    let w = 164.;
    let h = head + row_h * rows.len() as f32 + 12.;
    let screen = ui.ctx().screen_rect();
    let x = anchor.left().min(screen.right() - 12. - w).max(screen.left() + 12.);
    let y = anchor.top().min(screen.bottom() - 12. - h).max(screen.top() + 12.);
    let r = Rect::from_min_size(pos2(x, y), vec2(w, h));
    let mut picked = None;
    Area::new(Id::new(id)).order(Order::Foreground).fixed_pos(r.min).show(ui.ctx(), |ui| {
        let (_, resp) = ui.allocate_exact_size(r.size(), Sense::click());
        let painter = ui.painter();
        painter.rect_filled(r.translate(vec2(3., 3.)), 12, RED);
        painter.rect_filled(r, 12, PAPER);
        painter.rect_stroke(r, 12, Stroke::new(2.5, BLUE), StrokeKind::Inside);
        let _ = resp;
        if let Some(t) = title {
            painter.text(r.min + vec2(14., 15.), Align2::LEFT_CENTER, t, font(11.), RED);
        }
        for (i, name) in rows.iter().enumerate() {
            let rr = Rect::from_min_size(r.min + vec2(6., 6. + head + row_h * i as f32), vec2(w - 12., row_h));
            let used = dim(i);
            let resp = ui.interact(rr, Id::new(id).with(i), if used { Sense::hover() } else { Sense::click() });
            let sel = on == Some(i);
            if sel {
                ui.painter().rect_filled(rr, 8, BLUE);
            } else if resp.hovered() && !used {
                ui.painter().rect_filled(rr, 8, HOVER);
            }
            let ink = if sel { PAPER } else if used { BLUE.gamma_multiply(0.35) } else { BLUE };
            ui.painter().text(rr.left_center() + vec2(10., 0.), Align2::LEFT_CENTER, *name, font(13.5), ink);
            if used {
                ui.painter().text(rr.right_center() - vec2(10., 0.), Align2::RIGHT_CENTER, "in", font(11.), ink);
            }
            if !used && resp.clicked() {
                picked = Some(i);
            }
            if !used {
                resp.on_hover_cursor(CursorIcon::PointingHand);
            }
        }
    });
    let outside = ui.input(|i| i.pointer.any_click() && i.pointer.interact_pos().is_some_and(|p| !r.contains(p) && !anchor.contains(p)));
    (picked, outside)
}

fn add_menu(ui: &Ui, setter: &ParamSetter, p: &AliasParams, st: &mut State, at: Rect, slot: usize, mut s: [u8; SLOTS]) {
    let order = crate::fx::DEFAULT_ORDER;
    let names: Vec<&str> = order.iter().map(|&i| SPECS[i].name).collect();
    let used: [bool; N] = std::array::from_fn(|row| s.iter().any(|&v| slot_fx(v) == Some(order[row])));
    let anchor = Rect::from_min_size(at.min + vec2(8., 8.), at.size() - vec2(8., 8.));
    let (picked, outside) = list(ui, "fx-add-menu", anchor, Some("ADD EFFECT"), &names, None, &|i| used[i]);
    if let Some(fx) = picked.map(|row| order[row]) {
        s[slot] = fx as u8 + 1;
        write_slots(setter, p, s);
        // A newly added effect opens at its defaults, not where it was last left.
        let (spec, f) = (&SPECS[fx], &p.fx[fx]);
        set(setter, &f.mode, spec.def_mode as i32);
        for j in 0..crate::fx::KNOBS {
            set(setter, f.knob(j), spec.knobs[j].def);
        }
        set(setter, &f.mix, spec.mix);
        set(setter, &f.on, true);
        st.add_menu = None;
    } else if outside {
        st.add_menu = None;
    }
}

fn mode_menu(ui: &Ui, setter: &ParamSetter, p: &AliasParams, st: &mut State, at: Rect, fx: usize) {
    let spec = &SPECS[fx];
    let f = &p.fx[fx];
    let now = (f.mode.value().max(0) as usize).min(spec.modes.len() - 1);
    let anchor = Rect::from_min_size(at.min + vec2(10., 58.), vec2(120., 1.));
    let (picked, outside) = list(ui, "fx-mode-menu", anchor, None, spec.modes, Some(now), &|_| false);
    if let Some(i) = picked {
        set(setter, &f.mode, i as i32);
        st.mode_menu = None;
    } else if outside && !Rect::from_min_size(at.min + vec2(10., 34.), vec2(at.width() - 20., 22.)).contains(ui.input(|i| i.pointer.interact_pos()).unwrap_or_default()) {
        st.mode_menu = None;
    }
}

//! Buttons, tiles and faders, shared in looks with Taboret and Shekel. Whatever can be pressed has the same small corner.

use crate::draw::{self, Icon};
use crate::theme::{brand, medium, semi, text, Brand, FLOAT, ROUND};
use egui::{pos2, vec2, Align2, Color32, Painter, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo};

/// What floats over the page: a card with a soft shadow.
pub fn floating(p: &Painter, r: Rect, b: &Brand) {
    p.add(egui::Shadow { offset: [0, 3], blur: 14, spread: 0, color: Color32::from_black_alpha(34) }.as_shape(r, FLOAT));
    p.rect(r, FLOAT, b.card, Stroke::new(1.0, b.tile_hover), StrokeKind::Inside);
}

/// One of a few options in view; the chosen one is solid ink.
pub fn tile(ui: &mut Ui, title: &str, on: bool, width: f32) -> Response {
    let b = brand(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(width, 32.0), Sense::click());
    resp.widget_info(|| WidgetInfo::selected(Role::Button, true, on, title));
    ui.painter().rect_filled(r, ROUND, if on { b.ink } else if resp.hovered() { b.tile_hover } else { b.tile });
    ui.painter().text(r.center(), Align2::CENTER_CENTER, title, if on { semi(13.0) } else { text(13.0) }, if on { b.on_ink } else { b.ink });
    focus(ui, r, &resp);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A few options in one track, as wide as each other; the chosen one is raised out of it in ink.
pub fn choice<T: PartialEq + Copy>(ui: &mut Ui, now: &mut T, all: &[(T, &str)]) -> bool {
    let b = brand(ui);
    let before = *now;
    let (track, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
    ui.painter().rect_filled(track, ROUND + 1.0, b.tile);
    let w = (track.width() - 4.0) / all.len() as f32;
    for (i, (v, title)) in all.iter().enumerate() {
        let r = Rect::from_min_size(track.min + vec2(2.0 + i as f32 * w, 2.0), vec2(w, 28.0));
        let resp = ui.interact(r, ui.next_auto_id().with(("choice", all[0].1, *title)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        let on = *now == *v;
        resp.widget_info(|| WidgetInfo::selected(Role::Button, true, on, *title));
        if on { ui.painter().rect_filled(r, ROUND, b.ink); } else if resp.hovered() { ui.painter().rect_filled(r, ROUND, b.tile_hover); }
        ui.painter().text(r.center(), Align2::CENTER_CENTER, *title, if on { semi(12.5) } else { text(12.5) }, if on { b.on_ink } else { b.ink });
        focus(ui, r, &resp);
        if resp.clicked() { *now = *v; }
    }
    before != *now
}

/// Every button with words is a grey tile, so it never reads as a label.
pub fn button(ui: &mut Ui, title: &str, on: bool) -> Response { word_button(ui, title, on, false) }
/// The one thing the panel is for: red.
pub fn primary(ui: &mut Ui, title: &str, on: bool) -> Response { word_button(ui, title, on, true) }

fn word_button(ui: &mut Ui, title: &str, on: bool, main: bool) -> Response {
    let b = brand(ui);
    let g = ui.painter().layout_no_wrap(title.into(), if main { semi(13.5) } else { medium(13.0) }, if main { Color32::WHITE } else { b.ink });
    let size = vec2(g.size().x + if main { 28.0 } else { 22.0 }, 32.0);
    let (r, resp) = ui.allocate_exact_size(size, if on { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, on, title));
    let fade = if on { 1.0 } else { 0.4 };
    let hot = on && resp.hovered();
    let fill = if main { if hot { b.solid_red.lerp_to_gamma(Color32::BLACK, 0.12) } else { b.solid_red } } else if hot { b.tile_hover } else { b.tile };
    ui.painter().rect_filled(r, ROUND, fill.gamma_multiply(fade));
    ui.painter().galley_with_override_text_color(r.center() - g.size() / 2.0, g, if main { Color32::WHITE } else { b.ink.gamma_multiply(fade) });
    focus(ui, r, &resp);
    if on { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp }
}

/// A square button with a symbol in it.
pub fn icon_button(ui: &mut Ui, icon: Icon, title: &str, chosen: bool, on: bool) -> Response {
    let b = brand(ui);
    let side = if ui.input(|i| i.has_touch_screen()) { 36.0 } else { 32.0 };
    let (r, resp) = ui.allocate_exact_size(vec2(side, side), if on { Sense::click() } else { Sense::hover() });
    // Only the name of it, without the key that is written after two spaces.
    resp.widget_info(|| WidgetInfo::selected(Role::Button, on, chosen, title.split("  ").next().unwrap_or(title)));
    ui.painter().rect_filled(r, ROUND, if chosen { b.ink } else if on && resp.hovered() { b.tile_hover } else { Color32::TRANSPARENT });
    draw::icon(ui.painter(), r.center(), 19.0, icon, if chosen { b.on_ink } else { b.ink.gamma_multiply(if on { 1.0 } else { 0.3 }) });
    focus(ui, r, &resp);
    resp.on_hover_text(title)
}

/// A symbol with its name beside it, or alone where there is no room.
pub fn icon_word(ui: &mut Ui, icon: Icon, title: &str, chosen: bool, words: bool) -> bool {
    if !words { return icon_button(ui, icon, title, chosen, true).clicked(); }
    let b = brand(ui);
    let g = ui.painter().layout_no_wrap(title.into(), if chosen { semi(12.5) } else { medium(12.5) }, b.ink);
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 40.0, 32.0), Sense::click());
    resp.widget_info(|| WidgetInfo::selected(Role::Button, true, chosen, title));
    ui.painter().rect_filled(r, ROUND, if chosen { b.ink } else if resp.hovered() { b.tile_hover } else { Color32::TRANSPARENT });
    let ink = if chosen { b.on_ink } else { b.ink };
    draw::icon(ui.painter(), pos2(r.left() + 17.0, r.center().y), 17.0, icon, ink);
    ui.painter().galley_with_override_text_color(pos2(r.left() + 30.0, r.center().y - g.size().y / 2.0), g, ink);
    focus(ui, r, &resp);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// A line between two groups of buttons, across the way they run.
pub fn divide(ui: &mut Ui) {
    let b = brand(ui);
    let down = ui.layout().is_horizontal();
    let (r, _) = ui.allocate_exact_size(if down { vec2(9.0, 32.0) } else { vec2(32.0, 9.0) }, Sense::hover());
    let pen = Stroke::new(1.0, b.tile_hover);
    if down { ui.painter().vline(r.center().x, r.shrink(6.0).y_range(), pen); } else { ui.painter().hline(r.shrink(4.0).x_range(), r.center().y, pen); }
}

/// A slider with its name and value over it. The small mark is where it starts; a double-click goes back there.
pub fn fader(ui: &mut Ui, title: &str, shown: &str, v: &mut f64, range: std::ops::RangeInclusive<f64>, home: f64, height: f32) -> Response {
    let b = brand(ui);
    let (lo, hi) = (*range.start(), *range.end());
    let (r, mut resp) = ui.allocate_exact_size(vec2(ui.available_width(), height.max(38.0)), Sense::click_and_drag());
    let track = Rect::from_min_max(pos2(r.left() + 5.0, r.bottom() - 11.0), pos2(r.right() - 5.0, r.bottom() - 7.0));
    let before = *v;
    if let (true, Some(p)) = (resp.dragged() || resp.clicked(), resp.interact_pointer_pos()) {
        resp.request_focus();
        *v = lo + ((p.x - track.left()) / track.width()).clamp(0.0, 1.0) as f64 * (hi - lo);
        // It holds a little at the start value, or it could never be found again.
        if (*v - home).abs() < (hi - lo) * 0.012 { *v = home; }
    }
    if resp.double_clicked() { *v = home; }
    if resp.has_focus() {
        ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, egui::EventFilter { horizontal_arrows: true, ..Default::default() }));
        let step = ui.input(|i| i.num_presses(egui::Key::ArrowRight) as f64 - i.num_presses(egui::Key::ArrowLeft) as f64);
        *v = (*v + step * (hi - lo) / 100.0).clamp(lo, hi);
    }
    if *v != before { resp.mark_changed(); }
    let x_of = |v: f64| track.left() + ((v - lo) / (hi - lo)).clamp(0.0, 1.0) as f32 * track.width();
    let p = ui.painter();
    let hot = resp.hovered() || resp.dragged() || resp.has_focus();
    p.rect_filled(track, 2.0, b.tile_hover);
    p.vline(x_of(home), (track.top() - 3.0)..=(track.bottom() + 3.0), Stroke::new(1.0, b.quiet.gamma_multiply(0.6)));
    // Filled from where it starts, so that what was changed is what shows.
    p.rect_filled(Rect::from_two_pos(pos2(x_of(home), track.top()), pos2(x_of(*v), track.bottom())), 2.0, b.ink);
    let knob = Rect::from_center_size(pos2(x_of(*v), track.center().y), if hot { vec2(8.0, 16.0) } else { vec2(6.0, 14.0) });
    p.rect(knob, 2.0, b.red, Stroke::new(1.5, b.card), StrokeKind::Outside);
    let y = r.top() + (height.max(38.0) - 18.0) / 2.0;
    p.text(pos2(r.left(), y), Align2::LEFT_CENTER, title, text(13.0), b.ink);
    p.text(pos2(r.right(), y), Align2::RIGHT_CENTER, shown, semi(13.0), if *v == home { b.quiet } else { b.ink });
    resp.widget_info(|| WidgetInfo::slider(true, *v, title));
    resp.on_hover_cursor(egui::CursorIcon::ResizeHorizontal)
}

pub fn field(ui: &mut Ui, title: &str, v: &mut String, hint: &str) -> Response {
    let b = brand(ui);
    let label = ui.label(egui::RichText::new(title).font(medium(12.5)).color(b.quiet));
    ui.add(egui::TextEdit::singleline(v).hint_text(hint).font(text(14.0)).margin(egui::Margin::symmetric(10, 8)).desired_width(f32::INFINITY)).labelled_by(label.id)
}

pub fn heading(ui: &mut Ui, title: &str) {
    let b = brand(ui);
    ui.add_space(6.0);
    ui.label(egui::RichText::new(title).font(semi(13.0)).color(b.ink));
}

/// The name of a group of letters, which needs no more notice than that.
pub fn group_name(ui: &mut Ui, title: &str) {
    let b = brand(ui);
    ui.add_space(6.0);
    ui.label(egui::RichText::new(title).font(medium(12.0)).color(b.quiet));
}

pub fn note(ui: &mut Ui, words: &str) {
    let b = brand(ui);
    ui.add(egui::Label::new(egui::RichText::new(words).font(text(12.5)).color(b.quiet)).wrap());
}

/// A ring for whoever is on the keyboard.
fn focus(ui: &Ui, r: Rect, resp: &Response) {
    if resp.has_focus() && !resp.hovered() && !ui.input(|i| i.has_touch_screen()) {
        ui.painter().rect_stroke(r.expand(1.0), ROUND + 1.0, Stroke::new(2.0, brand(ui).red), StrokeKind::Outside);
    }
}

fn switch(ui: &Ui, right: egui::Pos2, id: egui::Id, on: bool) {
    let b = brand(ui);
    let s = Rect::from_center_size(right - vec2(17.0, 0.0), vec2(34.0, 20.0));
    let t = ui.ctx().animate_bool_with_time(id, on, 0.12);
    ui.painter().rect_filled(s, 10.0, b.tile_hover.lerp_to_gamma(b.solid_red, t));
    ui.painter().circle_filled(pos2(egui::lerp(s.left() + 10.0..=s.right() - 10.0, t), s.center().y), 8.0, Color32::WHITE);
}

/// The head of a part of the inspector: a line, a name, and a switch where the part can be left out.
pub fn section(ui: &mut Ui, title: &str, on: Option<&mut bool>) -> bool {
    let b = brand(ui);
    ui.add_space(4.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::hover());
    ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0, b.tile_hover));
    ui.painter().text(pos2(r.left(), r.center().y + 3.0), Align2::LEFT_CENTER, title, semi(13.0), b.ink);
    let Some(v) = on else { return true };
    let resp = ui.interact(r, egui::Id::unique(("switch", title)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    if resp.clicked() { *v = !*v; }
    resp.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, *v, title));
    switch(ui, pos2(r.right(), r.center().y + 3.0), resp.id, *v);
    focus(ui, r, &resp);
    *v
}

/// A setting that is on or off, and what it does.
pub fn toggle(ui: &mut Ui, title: &str, under: &str, v: &mut bool) -> bool {
    let b = brand(ui);
    let g = ui.painter().layout(under.into(), text(12.5), b.quiet, ui.available_width() - 52.0);
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), if under.is_empty() { 28.0 } else { 24.0 + g.size().y }), Sense::click());
    if resp.clicked() { *v = !*v; }
    resp.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, *v, title));
    ui.painter().text(pos2(r.left(), r.top() + if under.is_empty() { 14.0 } else { 9.0 }), Align2::LEFT_CENTER, title, medium(13.0), b.ink);
    ui.painter().galley(pos2(r.left(), r.top() + 20.0), g, b.quiet);
    switch(ui, pos2(r.right(), r.center().y), resp.id, *v);
    focus(ui, r, &resp);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// A number to type or pull, with its letter beside it, as in a design app's inspector.
pub fn number(ui: &mut Ui, title: &str, v: &mut f64, width: f32) -> bool {
    let b = brand(ui);
    let before = *v;
    let (r, _) = ui.allocate_exact_size(vec2(width, 32.0), Sense::hover());
    ui.painter().rect_filled(r, ROUND, b.tile);
    ui.painter().text(pos2(r.left() + 10.0, r.center().y), Align2::LEFT_CENTER, title, medium(12.0), b.quiet);
    let inner = Rect::from_min_max(pos2(r.left() + 24.0, r.top() + 2.0), pos2(r.right() - 4.0, r.bottom() - 2.0));
    {
        let ui = &mut ui.new_child(egui::UiBuilder::new().id_salt(title).max_rect(inner).layout(egui::Layout::right_to_left(egui::Align::Center)));
        let look = &mut ui.visuals_mut().widgets;
        for w in [&mut look.inactive, &mut look.hovered] { w.weak_bg_fill = Color32::TRANSPARENT; w.bg_fill = Color32::TRANSPARENT; }
        ui.add(egui::DragValue::new(v).speed(1.0).custom_formatter(|v, _| format!("{v:.0}").replace("-0", "0").replace('-', "−")));
    }
    (*v - before).abs() > 1e-9
}

/// The parts of the panels that are folded away, by name.
#[derive(Clone, Default, PartialEq)]
pub struct Shut(pub std::collections::BTreeSet<String>);
impl Shut {
    fn id() -> egui::Id { egui::Id::unique("shut") }
    pub fn get(ctx: &egui::Context) -> Shut { ctx.data(|d| d.get_temp(Shut::id())).unwrap_or_default() }
    pub fn put(self, ctx: &egui::Context) { ctx.data_mut(|d| d.insert_temp(Shut::id(), self)); }
}

/// The head of a part that folds away, with a switch where it can be left out. Says whether to show what is in it.
pub fn fold(ui: &mut Ui, key: &str, title: &str, on: Option<&mut bool>) -> bool {
    let b = brand(ui);
    let mut all = Shut::get(ui.ctx());
    let mut open = !all.0.contains(key);
    let before = open;
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
    ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0, b.tile_hover));
    let y = r.center().y + 1.0;
    let head = Rect::from_min_max(r.min, pos2(r.right() - if on.is_some() { 42.0 } else { 0.0 }, r.bottom()));
    let resp = ui.interact(head, egui::Id::unique(("fold", key)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    resp.widget_info(|| WidgetInfo::selected(Role::Button, true, open, format!("Fold {key}")));
    if resp.clicked() { open = !open; }
    let mut show = open;
    if let Some(v) = on {
        let resp = ui.interact(Rect::from_min_max(pos2(head.right(), r.top()), r.max), egui::Id::unique(("switch", key)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        // What is turned on is there to be seen.
        if resp.clicked() { *v = !*v; if *v { open = true; } }
        resp.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, *v, title));
        switch(ui, pos2(r.right(), y), resp.id, *v);
        focus(ui, r, &resp);
        show = open && *v;
    }
    draw::icon(ui.painter(), pos2(r.left() + 5.0, y), 11.0, if show { Icon::Open } else { Icon::Shut }, b.quiet);
    ui.painter().text(pos2(r.left() + 17.0, y), Align2::LEFT_CENTER, title, semi(13.0), b.ink);
    focus(ui, r, &resp);
    if open != before { if open { all.0.remove(key); } else { all.0.insert(key.into()); } all.put(ui.ctx()); }
    show
}

/// A few options as pictures in a row; says which one the pointer is on.
pub fn pick<T: PartialEq + Copy>(ui: &mut Ui, now: &mut T, all: &[(T, Icon, &str, &str)]) -> Option<T> {
    let mut hot = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let w = (ui.available_width() - 4.0 * (all.len() - 1) as f32) / all.len() as f32;
        for (v, icon, name, what) in all {
            let r = icon_tile(ui, *icon, name, *now == *v, w).on_hover_text(*what);
            if r.hovered() && *now != *v { hot = Some(*v); }
            if r.clicked() { *now = *v; }
        }
    });
    hot
}

/// A symbol alone, in a row that fills the width.
pub fn icon_cell(ui: &mut Ui, icon: Icon, title: &str, on: bool, width: f32) -> Response {
    let b = brand(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(width, 30.0), if on { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, on, title));
    ui.painter().rect_filled(r, ROUND, if on && resp.hovered() { b.tile_hover } else { b.tile });
    draw::icon(ui.painter(), r.center(), 17.0, icon, if on { b.ink } else { b.ink.gamma_multiply(0.3) });
    focus(ui, r, &resp);
    if on { resp.on_hover_text(title).on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp.on_hover_text(title) }
}

/// A symbol over its name, as one of a row.
pub fn icon_tile(ui: &mut Ui, icon: Icon, title: &str, on: bool, width: f32) -> Response {
    named_tile(ui, title, on, width, |ui, r, ink| draw::icon(ui.painter(), r.center(), 18.0, icon, ink))
}
/// The same with the foot of a stem, to show a serif as it is.
pub fn picture_tile(ui: &mut Ui, path: &gutenberg_core::kurbo::BezPath, title: &str, on: bool, width: f32) -> Response {
    named_tile(ui, title, on, width, |ui, r, ink| draw::fill(&ui.painter().with_clip_rect(r), r, &(draw::to_screen(vec2(r.width() / 2.0 - 45.0 * 0.12, r.height() - 1.0), 120.0) * path), ink))
}
fn named_tile(ui: &mut Ui, title: &str, on: bool, width: f32, picture: impl FnOnce(&Ui, Rect, Color32)) -> Response {
    let b = brand(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(width, 48.0), Sense::click());
    resp.widget_info(|| WidgetInfo::selected(Role::Button, true, on, title));
    ui.painter().rect_filled(r, ROUND, if on { b.ink } else if resp.hovered() { b.tile_hover } else { b.tile });
    let ink = if on { b.on_ink } else { b.ink }.gamma_multiply(if ui.is_enabled() { 1.0 } else { 0.35 });
    picture(ui, Rect::from_min_max(pos2(r.left() + 3.0, r.top() + 6.0), pos2(r.right() - 3.0, r.top() + 30.0)), ink);
    ui.painter().text(pos2(r.center().x, r.bottom() - 11.0), Align2::CENTER_CENTER, title, medium(if width < 40.0 { 10.0 } else { 11.0 }), ink);
    focus(ui, r, &resp);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A name in a list, with room for an eye at its end.
pub fn list_row(ui: &mut Ui, icon: Icon, title: &str, on: bool, eye: Option<&mut bool>) -> Response {
    let b = brand(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
    resp.widget_info(|| WidgetInfo::selected(Role::Button, true, on, title));
    let seen = eye.as_ref().is_none_or(|e| **e);
    ui.painter().rect_filled(r, ROUND, if on { b.ink } else if resp.hovered() { b.tile } else { Color32::TRANSPARENT });
    let ink = if on { b.on_ink } else { b.ink }.gamma_multiply(if seen { 1.0 } else { 0.4 });
    draw::icon(ui.painter(), pos2(r.left() + 16.0, r.center().y), 16.0, icon, ink);
    let words = Rect::from_min_max(pos2(r.left() + 31.0, r.top()), pos2(r.right() - 34.0, r.bottom()));
    ui.painter().with_clip_rect(words.intersect(ui.clip_rect())).text(words.left_center(), Align2::LEFT_CENTER, title, if on { semi(13.0) } else { text(13.0) }, ink);
    if let Some(e) = eye {
        let x = Rect::from_min_max(pos2(r.right() - 34.0, r.top()), r.max);
        let c = ui.interact(x, resp.id.with("eye"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        c.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, *e, format!("Show {title}")));
        if *e || resp.hovered() || c.hovered() || !seen || ui.input(|i| i.has_touch_screen()) { draw::icon(ui.painter(), x.center(), 17.0, if *e { Icon::Eye } else { Icon::Hidden }, if on { b.on_ink } else { b.quiet }); }
        if c.clicked() { *e = !*e; }
    }
    focus(ui, r, &resp);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A name in a list with how many there are of it.
pub fn count_row(ui: &mut Ui, title: &str, count: usize, on: bool) -> bool {
    let b = brand(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
    resp.widget_info(|| WidgetInfo::selected(Role::Button, true, on, title));
    ui.painter().rect_filled(r, ROUND, if on { b.ink } else if resp.hovered() { b.tile } else { Color32::TRANSPARENT });
    ui.painter().text(pos2(r.left() + 10.0, r.center().y), Align2::LEFT_CENTER, title, if on { semi(13.0) } else { text(13.0) }, if on { b.on_ink } else { b.ink });
    ui.painter().text(pos2(r.right() - 10.0, r.center().y), Align2::RIGHT_CENTER, count.to_string(), medium(12.0), if on { b.on_ink.gamma_multiply(0.7) } else { b.quiet });
    focus(ui, r, &resp);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// A way to go, as a card: a symbol, its name, and what it means.
pub fn card(ui: &mut Ui, icon: Icon, title: &str, under: &str, on: bool) -> bool {
    let b = brand(ui);
    let g = ui.painter().layout(under.into(), text(12.5), b.quiet, ui.available_width() - 74.0);
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), (g.size().y + 42.0).max(60.0)), Sense::click());
    resp.widget_info(|| WidgetInfo::selected(Role::Button, true, on, title));
    ui.painter().rect(r, FLOAT, if resp.hovered() && !on { b.tile } else { b.card }, Stroke::new(if on { 2.0 } else { 1.0 }, if on { b.red } else { b.tile_hover }), StrokeKind::Inside);
    let s = Rect::from_center_size(pos2(r.left() + 32.0, r.center().y), vec2(36.0, 36.0));
    ui.painter().rect_filled(s, ROUND, if on { b.solid_red } else { b.tile });
    draw::icon(ui.painter(), s.center(), 20.0, icon, if on { Color32::WHITE } else { b.ink });
    let top = r.center().y - (g.size().y + 19.0) / 2.0;
    ui.painter().text(pos2(r.left() + 62.0, top + 8.0), Align2::LEFT_CENTER, title, semi(14.0), b.ink);
    ui.painter().galley(pos2(r.left() + 62.0, top + 19.0), g, b.quiet);
    focus(ui, r, &resp);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// Which weights a family has. With one, another takes its place; with more, each goes in or out.
pub fn weight_picker(ui: &mut Ui, now: &mut Vec<u16>) {
    let mut one = now.len() == 1;
    if choice(ui, &mut one, &[(true, "One weight"), (false, "Several")]) {
        *now = if one { vec![if now.contains(&400) { 400 } else { now[0] }] } else if now[0] == 400 { vec![400, 700] } else { vec![400, now[0]] };
        now.sort();
    }
    let w = (ui.available_width() - 6.0) / 2.0;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for pair in gutenberg_core::WEIGHTS.chunks(2) {
            ui.horizontal(|ui| for (_, n, _) in pair {
                if !tile(ui, &crate::app::weight_name(*n as f64), now.contains(n), w).clicked() { continue; }
                if one { *now = vec![*n]; } else if !now.contains(n) { now.push(*n); now.sort(); } else if now.len() > 1 { now.retain(|k| k != n); }
            });
        }
    });
    if !one { ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if button(ui, "All eight", now.len() < 8).clicked() { *now = gutenberg_core::WEIGHTS.iter().map(|w| w.1).collect(); }
        if button(ui, "The usual four", *now != [300, 400, 500, 700]).clicked() { *now = vec![300, 400, 500, 700]; }
    }); }
    if !now.contains(&400) { note(ui, if one { "You still draw the Regular. This weight is made from it." } else { "You still draw the Regular. These weights are made from it." }); }
}

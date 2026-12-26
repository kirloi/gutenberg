//! Buttons, tiles and faders, shared in looks with Taboret and Shekel.

use crate::draw::{self, Icon};
use crate::theme::{brand, medium, semi, text};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Rect, Response, Sense, Ui, Role, WidgetInfo};

/// One of a few options in view; the chosen one is solid ink.
pub fn tile(ui: &mut Ui, title: &str, on: bool, width: f32) -> Response {
    let b = brand(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(width, 34.0), Sense::click());
    resp.widget_info(|| WidgetInfo::selected(Role::Button, true, on, title));
    ui.painter().rect_filled(r, 8.0, if on { b.ink } else if resp.hovered() { b.tile_hover } else { b.tile });
    ui.painter().text(r.center(), Align2::CENTER_CENTER, title, if on { semi(13.0) } else { text(13.0) }, if on { b.on_ink } else { b.ink });
    focus(ui, r, &resp);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A tile that does something rather than choosing, and may have nothing to do it to.
pub fn act(ui: &mut Ui, title: &str, chosen: bool, on: bool, width: f32) -> bool {
    ui.add_enabled_ui(on, |ui| tile(ui, title, chosen && on, width).clicked()).inner
}

/// Tiles that share a row, as wide as each other.
pub fn choice<T: PartialEq + Copy>(ui: &mut Ui, now: &mut T, all: &[(T, &str)]) -> bool {
    let w = (ui.available_width() - 6.0 * (all.len() - 1) as f32) / all.len() as f32;
    let before = *now;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for (v, title) in all { if tile(ui, title, *now == *v, w).clicked() { *now = *v; } }
    });
    before != *now
}

/// Every button with words is a grey tile, so it never reads as a label.
pub fn button(ui: &mut Ui, title: &str, on: bool) -> Response { word_button(ui, title, on, false) }
/// The one thing the drawer is for: red, and round.
pub fn primary(ui: &mut Ui, title: &str, on: bool) -> Response { word_button(ui, title, on, true) }

fn word_button(ui: &mut Ui, title: &str, on: bool, main: bool) -> Response {
    let b = brand(ui);
    let g = ui.painter().layout_no_wrap(title.into(), if main { semi(15.0) } else { medium(14.0) }, if main { Color32::WHITE } else { b.ink });
    let size = g.size() + if main { vec2(40.0, 22.0) } else { vec2(24.0, 16.0) };
    let (r, resp) = ui.allocate_exact_size(size, if on { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, on, title));
    let fade = if on { 1.0 } else { 0.4 };
    let hot = on && resp.hovered();
    let fill = if main { if hot { b.solid_red.lerp_to_gamma(Color32::BLACK, 0.12) } else { b.solid_red } } else if hot { b.tile_hover } else { b.tile };
    ui.painter().rect_filled(r, if main { r.height() / 2.0 } else { 8.0 }, fill.gamma_multiply(fade));
    ui.painter().galley_with_override_text_color(r.center() - g.size() / 2.0, g, if main { Color32::WHITE } else { b.ink.gamma_multiply(fade) });
    focus(ui, r, &resp);
    if on { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp }
}

/// A round button with a grey disc under the pointer.
pub fn icon_button(ui: &mut Ui, icon: Icon, title: &str, chosen: bool, on: bool) -> Response {
    let b = brand(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(38.0, 38.0), if on { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| WidgetInfo::selected(Role::Button, on, chosen, title));
    let disc = if chosen { b.ink } else if on && resp.hovered() { b.tile_hover } else { Color32::TRANSPARENT };
    ui.painter().circle_filled(r.center(), 17.0, disc);
    draw::icon(ui.painter(), r.center(), 20.0, icon, if chosen { b.on_ink } else { b.ink.gamma_multiply(if on { 1.0 } else { 0.35 }) });
    focus(ui, r, &resp);
    resp.on_hover_text(title)
}

/// A slider as large as its row: the fill is the value, the red line is where it stands.
/// Double-click puts it back to `home`.
pub fn fader(ui: &mut Ui, title: &str, shown: &str, v: &mut f64, range: std::ops::RangeInclusive<f64>, home: f64, height: f32) -> Response {
    let b = brand(ui);
    let (lo, hi) = (*range.start(), *range.end());
    let (r, mut resp) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click_and_drag());
    let before = *v;
    if let (true, Some(p)) = (resp.dragged() || resp.clicked(), resp.interact_pointer_pos()) {
        resp.request_focus();
        *v = lo + ((p.x - r.left()) / r.width()).clamp(0.0, 1.0) as f64 * (hi - lo);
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
    let x = r.left() + ((*v - lo) / (hi - lo)) as f32 * r.width();
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    p.rect_filled(r, 11.0, b.tile);
    p.rect_filled(Rect::from_min_max(r.min, pos2(x, r.max.y)), CornerRadius { nw: 11, sw: 11, ne: 0, se: 0 }, b.tile_hover);
    let line = x.clamp(r.left() + 3.0, r.right() - 6.0);
    p.rect_filled(Rect::from_min_size(pos2(line, r.top()), vec2(3.0, r.height())), 0.0, b.red);
    p.text(pos2(r.left() + 14.0, r.center().y), Align2::LEFT_CENTER, title, medium(14.0), b.ink);
    p.text(pos2(r.right() - 14.0, r.center().y), Align2::RIGHT_CENTER, shown, semi(14.0), b.ink);
    focus(ui, r, &resp);
    resp.widget_info(|| WidgetInfo::slider(true, *v, title));
    resp.on_hover_cursor(egui::CursorIcon::ResizeHorizontal)
}

pub fn field(ui: &mut Ui, title: &str, v: &mut String, hint: &str) -> Response {
    let b = brand(ui);
    let label = ui.label(egui::RichText::new(title).font(text(13.0)).color(b.quiet));
    ui.add(egui::TextEdit::singleline(v).hint_text(hint).font(text(15.0)).margin(egui::Margin::symmetric(12, 9)).desired_width(f32::INFINITY)).labelled_by(label.id)
}

pub fn heading(ui: &mut Ui, title: &str) {
    let b = brand(ui);
    ui.add_space(6.0);
    ui.label(egui::RichText::new(title).font(semi(13.5)).color(b.ink));
}

/// The name of a group of letters, which needs no more notice than that.
pub fn group_name(ui: &mut Ui, title: &str) {
    let b = brand(ui);
    ui.add_space(6.0);
    ui.label(egui::RichText::new(title).font(medium(12.5)).color(b.quiet));
}

pub fn note(ui: &mut Ui, words: &str) {
    let b = brand(ui);
    ui.add(egui::Label::new(egui::RichText::new(words).font(text(13.0)).color(b.quiet)).wrap());
}

/// A ring for whoever is on the keyboard.
fn focus(ui: &Ui, r: Rect, resp: &Response) {
    if resp.has_focus() && !resp.hovered() && !ui.input(|i| i.has_touch_screen()) {
        ui.painter().rect_stroke(r.expand(1.0), 9.0, egui::Stroke::new(2.0, brand(ui).red), egui::StrokeKind::Outside);
    }
}

/// The head of a part of the inspector: a line, a name, and a switch where the part can be left out.
pub fn section(ui: &mut Ui, title: &str, on: Option<&mut bool>) -> bool {
    let b = brand(ui);
    ui.add_space(4.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::hover());
    ui.painter().hline(r.x_range(), r.top(), egui::Stroke::new(1.0, b.tile_hover));
    ui.painter().text(pos2(r.left(), r.center().y + 3.0), Align2::LEFT_CENTER, title, semi(13.5), b.ink);
    let Some(v) = on else { return true };
    let s = Rect::from_center_size(pos2(r.right() - 18.0, r.center().y + 3.0), vec2(36.0, 21.0));
    let resp = ui.interact(r, egui::Id::unique(("switch", title)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    if resp.clicked() { *v = !*v; }
    resp.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, *v, title));
    let t = ui.ctx().animate_bool_with_time(resp.id, *v, 0.12);
    ui.painter().rect_filled(s, 10.5, b.tile_hover.lerp_to_gamma(b.solid_red, t));
    ui.painter().circle_filled(pos2(egui::lerp(s.left() + 10.5..=s.right() - 10.5, t), s.center().y), 8.5, Color32::WHITE);
    focus(ui, r, &resp);
    *v
}

/// A number to type or pull, with its letter beside it, as in a design app's inspector.
pub fn number(ui: &mut Ui, title: &str, v: &mut f64, width: f32) -> bool {
    let b = brand(ui);
    let before = *v;
    let (r, _) = ui.allocate_exact_size(vec2(width, 32.0), Sense::hover());
    ui.painter().rect_filled(r, 8.0, b.tile);
    ui.painter().text(pos2(r.left() + 10.0, r.center().y), Align2::LEFT_CENTER, title, medium(12.0), b.quiet);
    let inner = Rect::from_min_max(pos2(r.left() + 24.0, r.top() + 2.0), pos2(r.right() - 4.0, r.bottom() - 2.0));
    {
        let ui = &mut ui.new_child(egui::UiBuilder::new().id_salt(title).max_rect(inner).layout(egui::Layout::right_to_left(egui::Align::Center)));
        let look = &mut ui.visuals_mut().widgets;
        for w in [&mut look.inactive, &mut look.hovered] { w.weak_bg_fill = Color32::TRANSPARENT; w.bg_fill = Color32::TRANSPARENT; }
        ui.add(egui::DragValue::new(v).speed(1.0).fixed_decimals(0));
    }
    (*v - before).abs() > 1e-9
}

/// A name in a list, with room for an eye at its end.
pub fn list_row(ui: &mut Ui, icon: Icon, title: &str, on: bool, eye: Option<&mut bool>) -> Response {
    let b = brand(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
    resp.widget_info(|| WidgetInfo::selected(Role::Button, true, on, title));
    let seen = eye.as_ref().is_none_or(|e| **e);
    ui.painter().rect_filled(r, 7.0, if on { b.ink } else if resp.hovered() { b.tile } else { Color32::TRANSPARENT });
    let ink = if on { b.on_ink } else { b.ink }.gamma_multiply(if seen { 1.0 } else { 0.4 });
    draw::icon(ui.painter(), pos2(r.left() + 17.0, r.center().y), 16.0, icon, ink);
    let words = Rect::from_min_max(pos2(r.left() + 33.0, r.top()), pos2(r.right() - 34.0, r.bottom()));
    ui.painter().with_clip_rect(words.intersect(ui.clip_rect())).text(words.left_center(), Align2::LEFT_CENTER, title, if on { semi(13.5) } else { text(13.5) }, ink);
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

//! How the window is laid out: files, pages and settings along the top, and while drawing the tools under
//! them; the page in the middle, what it is made of on the left, what is in hand on the right, and the weights under it.
//! On a phone the page is on top, what is in hand under it, then the weights and the pages, all in
//! reach of a thumb.

use crate::app::{signed, App, Show, Tab};
use crate::draw::{self, Icon};
use crate::parts::*;
use crate::platform;
use crate::settings::{Over, Pane};
use crate::theme::{brand, medium, semi, text, ROUND};
use gutenberg_core::kerning::stop;
use gutenberg_core::kurbo::{Affine, BezPath};
use gutenberg_core::{names, outline, Glyph};
use egui::{pos2, vec2, Align2, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder};

/// A part of the window to put something in.
pub fn place<R>(ui: &mut Ui, id: &str, r: Rect, add: impl FnOnce(&mut Ui) -> R) -> R {
    let mut child = ui.new_child(UiBuilder::new().id_salt(id).max_rect(r));
    child.set_clip_rect(r.expand(2.0).intersect(ui.clip_rect()));
    add(&mut child)
}

fn row<R>(ui: &mut Ui, id: &str, r: Rect, right: bool, add: impl FnOnce(&mut Ui) -> R) -> R {
    let layout = if right { egui::Layout::right_to_left(egui::Align::Center) } else { egui::Layout::left_to_right(egui::Align::Center) };
    let mut child = ui.new_child(UiBuilder::new().id_salt(id).max_rect(r).layout(layout));
    child.spacing_mut().item_spacing.x = 2.0;
    add(&mut child)
}

/// Letters in the order of a case: capitals, small letters, figures, accents, signs.
pub fn group(c: char) -> usize { match c { c if names::parts(c).is_some() => 5, c if names::is_form(c) => 6, 'A'..='Z' => 0, 'a'..='z' => 1, '0'..='9' => 2, '´' | '`' | 'ˆ' | '˜' | '¨' | '¸' | '^' | '~' => 3, c if c.is_alphabetic() => 3, _ => 4 } }
pub const GROUPS: [&str; 7] = ["Capitals", "Small letters", "Figures", "Accents", "Signs", "Ligatures", "Alternates"];

impl App {
    pub fn window(&mut self, ui: &mut Ui) {
        let b = brand(ui);
        let mut all = ui.max_rect();
        ui.painter().rect_filled(all.expand(20.0), 0.0, b.card);
        if self.start.is_some() {
            self.message_bar(ui, &mut all);
            self.start_window(ui, all);
            return self.windows_over(ui);
        }
        let phone = all.width() < 660.0;
        let line = Stroke::new(1.0, b.tile_hover);

        // The bar on top: files at one end, the pages in the middle, the family and the app at the other.
        let bar = Rect::from_min_size(all.min + vec2(8.0, 4.0), vec2(all.width() - 16.0, 40.0));
        row(ui, "files", bar, false, |ui| {
            if icon_button(ui, Icon::New, "Start window  Ctrl N", false, true).clicked() { self.begin(); }
            if icon_button(ui, Icon::Folder, "Open  Ctrl O", false, true).clicked() { platform::open(self.files.0.clone(), ui.ctx().clone()); }
            if icon_button(ui, Icon::Save, "Save the project  Ctrl S", false, true).clicked() { self.save_project(ui.ctx()); }
            if !phone { divide(ui); }
            if icon_button(ui, Icon::Undo, "Undo  Ctrl Z", false, !self.past.is_empty()).clicked() { self.undo(); }
            if icon_button(ui, Icon::Redo, "Redo  Ctrl Shift Z", false, !self.future.is_empty()).clicked() { self.redo(); }
        });
        row(ui, "app", bar, true, |ui| {
            if !phone { if primary(ui, "Export", self.family.is_some()).clicked() { self.go(Tab::Export); } divide(ui); }
            let gear = icon_button(ui, Icon::Settings, if self.news() { "Settings: a newer Gutenberg is out  Ctrl ," } else { "Settings  Ctrl ," }, false, true);
            if self.news() { ui.painter().circle_filled(gear.rect.right_top() + vec2(-6.0, 7.0), 3.0, b.red); }
            if gear.clicked() { self.over = Some(Over::Settings(Pane::General)); }
            // Beside the pages the family has its own place, at the top of the list.
            if phone && !self.project.mark && icon_button(ui, Icon::Weight, "Family: name, letters, weights", false, true).clicked() { self.over = Some(Over::Family); }
        });
        if !phone {
            let words = all.width() > 900.0;
            let pages: &[Tab] = if self.project.mark { &Tab::MARK } else { &Tab::ALL[..5] };
            let w = if words { 96.0 } else { 40.0 };
            let r = Rect::from_center_size(bar.center(), vec2(w * pages.len() as f32 + 4.0, 36.0));
            ui.painter().rect_filled(r, ROUND + 2.0, b.tile);
            for (i, &t) in pages.iter().enumerate() {
                let c = Rect::from_min_size(r.min + vec2(2.0 + i as f32 * w, 2.0), vec2(w, 32.0));
                let resp = ui.interact(c, egui::Id::unique(("page", i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                let on = self.tab == t;
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, t.title()));
                ui.painter().rect_filled(c, ROUND, if on { b.ink } else if resp.hovered() { b.tile_hover } else { b.tile });
                let ink = if on { b.on_ink } else { b.ink };
                let g = ui.painter().layout_no_wrap(if words { t.title().into() } else { String::new() }, if on { semi(13.0) } else { medium(13.0) }, ink);
                let from = c.center().x - (g.size().x + if words { 24.0 } else { 18.0 }) / 2.0;
                draw::icon(ui.painter(), pos2(from + 9.0, c.center().y), 17.0, t.icon(), ink);
                ui.painter().galley(pos2(from + 24.0, c.center().y - g.size().y / 2.0), g, ink);
                if resp.clicked() { self.go(t); }
            }
        }
        all.min.y = bar.bottom() + 4.0;
        ui.painter().hline(ui.max_rect().x_range(), all.top(), line);
        self.message_bar(ui, &mut all);

        let ruled = self.photo.is_none() && self.family.is_some() && self.stops().len() > 1 && !matches!(self.tab, Tab::Export) && !(self.tab == Tab::Family && self.project.widths) && self.loose.is_empty();
        if phone {
            let foot = Rect::from_min_max(pos2(all.left(), all.bottom() - 54.0), all.max);
            all.max.y = foot.top();
            self.thumb_bar(ui, foot);
            if ruled {
                let r = Rect::from_min_max(pos2(all.left() + 6.0, all.bottom() - 88.0), pos2(all.right() - 6.0, all.bottom() - 2.0));
                all.max.y = r.top() - 6.0;
                self.ruler(ui, r);
            } else { all.max.y -= 8.0; }
            // Letters needs no second part; the others share the height by what they need.
            let share = match self.tab { Tab::Letters => 1.0, Tab::Draw => 0.6, Tab::Kern if self.all_weights => 0.62, Tab::Kern => 0.44, Tab::Family | Tab::Test => 0.56, Tab::Export if self.project.mark => 0.44, Tab::Export => 0.32 };
            let stage = Rect::from_min_size(all.min, vec2(all.width(), all.height() * share));
            let side = Rect::from_min_max(pos2(all.left() + 10.0, stage.bottom() + 10.0), pos2(all.right() - 10.0, all.bottom()));
            self.stage(ui, stage, side, true);
            return self.windows_over(ui);
        }
        let drawing = self.tab == Tab::Draw && self.loose.is_empty() && self.photo.is_none();
        if drawing {
            let strip = Rect::from_min_size(all.min, vec2(all.width(), 40.0));
            self.tool_strip(ui, strip.shrink2(vec2(8.0, 4.0)), false);
            all.min.y = strip.bottom();
            ui.painter().hline(all.x_range(), all.top(), line);
        }
        let (left, right) = if all.width() > 1000.0 { (212.0, 276.0) } else { (160.0, 256.0) };
        // While drawing, both sides can be put away for a larger page.
        let (left, right) = (if drawing && !self.settings.left { 0.0 } else { left }, if drawing && !self.settings.right { 0.0 } else { right });
        let list = Rect::from_min_max(all.min, pos2(all.left() + left, all.bottom()));
        let side = Rect::from_min_max(pos2(all.right() - right, all.top()), all.max);
        let mut stage = Rect::from_min_max(pos2(list.right(), all.top()), pos2(side.left(), all.bottom()));
        ui.painter().rect_filled(stage, 0.0, b.hero);
        if left > 0.0 { ui.painter().vline(list.right(), all.y_range(), line); place(ui, "sidebar", list.shrink2(vec2(10.0, 10.0)), |ui| self.sidebar(ui)); }
        if right > 0.0 { ui.painter().vline(side.left(), all.y_range(), line); }
        if ruled {
            let r = Rect::from_min_max(pos2(stage.left(), stage.bottom() - 104.0), stage.max);
            ui.painter().rect_filled(r, 0.0, b.card);
            ui.painter().hline(r.x_range(), r.top(), line);
            stage.max.y = r.top();
            self.ruler(ui, r.shrink2(vec2(10.0, 4.0)));
        }
        self.stage(ui, stage, if right > 0.0 { Rect::from_min_max(side.min + vec2(16.0, 10.0), side.max - vec2(16.0, 0.0)) } else { Rect::NOTHING }, false);
        self.windows_over(ui);
    }

    /// A newer version, across the whole window: a dot on the settings button is not seen.
    #[cfg(not(target_arch = "wasm32"))]
    fn update_bar(&mut self, ui: &mut Ui, all: &mut Rect) {
        use crate::update::{show, News, PAGE};
        let (version, here) = match self.updates.news() { News::Ready(v, _) => (v, true), News::Out(v) => (v, false), _ => return };
        if self.updates.later.as_ref() == Some(&version) { return; }
        let asking = here && self.updates.asking;
        let words = match (here, asking) {
            (_, true) => "Gutenberg closes to update, and doesn’t ask about your work. Save it first.".to_string(),
            (true, _) if self.settings.updates => format!("Gutenberg {version} is ready. Update now, or it goes in when you close the window."),
            (true, _) => format!("Gutenberg {version} is ready."),
            (false, _) => format!("Gutenberg {version} is out."),
        };
        let b = brand(ui);
        // Where there is no room beside the words, the buttons go under them.
        let (narrow, wide) = (all.width() < 660.0, if asking { 320.0 } else { 200.0 });
        let g = ui.painter().layout(words, semi(13.5), egui::Color32::WHITE, all.width() - if narrow { 44.0 } else { wide + 50.0 });
        let r = Rect::from_min_size(all.min + vec2(8.0, 6.0), vec2(all.width() - 16.0, if narrow { g.size().y + 60.0 } else { g.size().y.max(32.0) + 14.0 }));
        ui.painter().rect_filled(r, ROUND, b.solid_red);
        let top = if narrow { r.top() + 10.0 } else { r.center().y - g.size().y / 2.0 };
        ui.painter().galley(pos2(r.left() + 14.0, top), g, egui::Color32::WHITE);
        let buttons = if narrow { Rect::from_min_max(pos2(r.left() + 14.0, r.bottom() - 42.0), r.max - vec2(8.0, 10.0)) } else { Rect::from_min_max(pos2(r.right() - wide - 8.0, r.top()), r.max - vec2(8.0, 0.0)) };
        row(ui, "update", buttons, !narrow, |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            // From the right end they come the other way round.
            let mut order = if asking { vec!["Save", "Close and update", "Later"] } else { vec![if here { "Update now" } else { "Download" }, "Later"] };
            if !narrow { order.reverse(); }
            for name in order {
                if !button(ui, name, true).clicked() { continue; }
                match name {
                    "Save" => self.save_project(ui.ctx()),
                    "Download" => show(PAGE),
                    "Later" => { self.updates.later = Some(version.clone()); self.updates.asking = false; }
                    "Update now" if !self.past.is_empty() => self.updates.asking = true,
                    _ => { self.updates.again = true; ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close); }
                }
            }
        });
        all.min.y = r.bottom() + 6.0;
    }

    /// What went well or didn't, until it is read.
    fn message_bar(&mut self, ui: &mut Ui, all: &mut Rect) {
        #[cfg(not(target_arch = "wasm32"))]
        self.update_bar(ui, all);
        let Some(m) = self.message.clone() else { return };
        let b = brand(ui);
        let g = ui.painter().layout(m, text(13.5), b.ink, all.width() - 100.0);
        let r = Rect::from_min_size(all.min + vec2(8.0, 6.0), vec2(all.width() - 16.0, g.size().y.max(24.0) + 22.0));
        ui.painter().rect(r, ROUND, b.card, Stroke::new(1.0, b.red), StrokeKind::Inside);
        ui.painter().galley(r.min + vec2(14.0, (r.height() - g.size().y) / 2.0), g, b.ink);
        if place(ui, "message", Rect::from_min_max(pos2(r.right() - 58.0, r.center().y - 16.0), r.max), |ui| button(ui, "OK", true).clicked()) { self.message = None; }
        all.min.y = r.bottom() + 6.0;
    }

    /// The family, and under it what the page is about: which letters, the layers of one, or the weights.
    fn sidebar(&mut self, ui: &mut Ui) {
        let b = brand(ui);
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, if self.project.mark { "Name the logotype" } else { "Change the family" }));
        ui.painter().rect_filled(r, ROUND, if resp.hovered() { b.tile_hover } else { b.tile });
        let mark = Rect::from_min_size(r.min + vec2(6.0, 6.0), vec2(32.0, 32.0));
        ui.painter().rect_filled(mark, ROUND, b.solid_red);
        let first = self.project.name.trim().chars().next().unwrap_or('U').to_uppercase().next().unwrap_or('U');
        crate::start::letter(ui, self.family.as_ref().filter(|f| f.glyphs.contains_key(&first)).unwrap_or(&self.guide), first, 700.0, mark, 0.66, egui::Color32::WHITE);
        let n = self.project.weights.len();
        let p = ui.painter().with_clip_rect(r.shrink(4.0));
        p.text(pos2(mark.right() + 9.0, r.top() + 14.0), Align2::LEFT_CENTER, &self.project.name, semi(13.5), b.ink);
        p.text(pos2(mark.right() + 9.0, r.top() + 31.0), Align2::LEFT_CENTER, if self.project.mark { "Letter or logotype".into() } else { format!("{}{}", if n == 1 { crate::app::weight_name(self.project.weights[0] as f64) } else { format!("{n} weights") }, if self.project.widths { ", 3 widths" } else { "" }) }, text(12.0), b.quiet);
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { if self.project.mark { self.go(Tab::Export); } else { self.over = Some(Over::Family); } }
        ui.spacing_mut().item_spacing.y = 2.0;
        if !self.loose.is_empty() || self.photo.is_some() { return; }
        ui.add_space(8.0);
        // Its file is chosen on the right, and it has no weights or widths.
        if self.project.mark && self.tab == Tab::Export { return; }
        match self.tab {
            Tab::Letters => {
                ui.add(egui::TextEdit::singleline(&mut self.find).hint_text("Find a letter").margin(egui::Margin { left: 30, right: 8, top: 7, bottom: 7 }).desired_width(f32::INFINITY)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Find a letter"));
                let f = ui.min_rect();
                draw::icon(ui.painter(), pos2(f.left() + 16.0, f.bottom() - 15.0), 16.0, Icon::Search, b.quiet);
                ui.add_space(8.0);
                let have: Vec<char> = self.family.iter().flat_map(|f| f.glyphs.values()).filter(|g| !g.masters[1].outline.is_empty()).map(|g| g.ch).collect();
                let to_draw = self.to_draw();
                let mut to = None;
                if count_row(ui, "All", have.len(), self.show == Show::All) { to = Some(Show::All); }
                for (i, name) in GROUPS.iter().enumerate() {
                    let n = have.iter().filter(|c| group(**c) == i).count();
                    if n == 0 && !to_draw.iter().any(|c| group(*c) == i) { continue; }
                    if count_row(ui, name, n, self.show == Show::Group(i)) { to = Some(Show::Group(i)); }
                }
                if !to_draw.is_empty() { ui.add_space(6.0); if count_row(ui, "Still to draw", to_draw.len(), self.show == Show::ToDraw) { to = Some(Show::ToDraw); } }
                if let Some(s) = to { self.show = s; self.find.clear(); }
            }
            Tab::Family | Tab::Test | Tab::Export => crate::app::scroll(ui, "what is in it", |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                heading(ui, "Weights");
                weight_picker(ui, &mut self.project.weights);
                heading(ui, "Widths");
                faces(ui, &mut self.project.widths, &[(false, one_width(), "One width", ""), (true, three_widths(), "Three widths", "A condensed and an extended family beside it.")]);
            }),
            Tab::Draw | Tab::Kern => {
                if self.tab == Tab::Draw {
                    if fold(ui, "Layers", &format!("Layers of {}", names::label(self.letter)), None) {
                        self.layer_actions(ui);
                        ui.add_space(4.0);
                        // Many layers scroll, and leave the letters their room.
                        let most = ui.available_height() * 0.5;
                        egui::ScrollArea::vertical().id_salt("layers").max_height(most).auto_shrink([false, true]).show(ui, |ui| self.layer_list(ui));
                        ui.add_space(8.0);
                    }
                    if self.project.mark { return self.add_letters(ui); }
                    if !fold(ui, "Letters", "Letters", None) { return; }
                }
                let r = ui.available_rect_before_wrap();
                place(ui, "case", r, |ui| self.case(ui, if r.width() > 170.0 { 4 } else { 3 }));
            }
        }
    }

    /// What the family is to have and doesn't, with the accents that others are built from.
    pub fn to_draw(&self) -> Vec<char> {
        let mut all = self.family.as_ref().map_or_else(|| self.project.wanted.letters(), |f| f.missing());
        if all.iter().any(|c| names::base(*c) != *c) {
            let has = |c: char| self.family.as_ref().is_some_and(|f| f.glyphs.contains_key(&c));
            all.extend("´`ˆ˜¸".chars().filter(|m| names::accent(*m, has).is_none()));
        }
        all
    }

    pub fn go(&mut self, t: Tab) {
        let t = if self.project.mark && !Tab::MARK.contains(&t) { Tab::Draw } else { t };
        self.tab = t;
        if t == Tab::Family { self.seen[0] = true; }
        // The drawing is the Regular, so that is where drawing begins when the family has no Regular to look at.
        if t == Tab::Draw && !self.project.weights.contains(&400) { self.weight = 400.0; }
        self.settle_weight();
    }

    fn stage(&mut self, ui: &mut Ui, stage: Rect, side: Rect, phone: bool) {
        if phone { let b = brand(ui); ui.painter().rect_filled(stage, 0.0, b.hero); }
        let was = if matches!(self.tab, Tab::Family | Tab::Test) { self.lean() } else { None };
        match self.tab {
            _ if self.photo.is_some() => self.tracing(ui, stage, side, phone),
            _ if !self.loose.is_empty() => self.naming(ui, stage, side, phone),
            Tab::Letters => self.letters(ui, stage, side, phone),
            Tab::Draw => self.points(ui, stage, side, phone),
            Tab::Kern => self.kerning(ui, stage, side, phone),
            Tab::Family => self.weights(ui, stage, side),
            Tab::Test => self.testing(ui, stage, side),
            Tab::Export if self.project.mark => self.artwork_page(ui, stage, side),
            Tab::Export => self.export(ui, stage, side, phone),
        }
        self.upright(was);
    }

    fn thumb_bar(&mut self, ui: &mut Ui, r: Rect) {
        let b = brand(ui);
        let pages: &[Tab] = if self.project.mark { &Tab::MARK } else { &Tab::ALL };
        let w = r.width() / pages.len() as f32;
        for (i, &t) in pages.iter().enumerate() {
            let c = Rect::from_min_size(pos2(r.left() + i as f32 * w, r.top()), vec2(w, r.height()));
            let resp = ui.interact(c, egui::Id::unique(("tab", i)), Sense::click());
            let on = self.tab == t;
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, t.title()));
            let ink = if on { b.red } else { b.quiet };
            draw::icon(ui.painter(), pos2(c.center().x, c.top() + 18.0), 22.0, t.icon(), ink);
            ui.painter().text(pos2(c.center().x, c.top() + 40.0), Align2::CENTER_CENTER, t.title(), if on { semi(11.0) } else { medium(11.0) }, ink);
            if resp.clicked() { self.go(t); }
        }
    }

    /// The whole family in one line: what is being worked on, in every weight. Pull the red mark, or tap a weight.
    fn ruler(&mut self, ui: &mut Ui, r: Rect) {
        let b = brand(ui);
        let Some(f) = &self.family else { return };
        let kern = self.tab == Tab::Kern && !self.sides;
        let pair = self.space.pair().filter(|_| kern);
        let stops = self.stops();
        let n = stops.len();
        // The list beside it may have left only one a moment ago, and with one there is nothing to choose.
        if n < 2 { return ui.ctx().request_repaint(); }
        let w = (r.width() / n as f32).min(150.0);
        let r = Rect::from_center_size(r.center(), vec2(w * n as f32, r.height()));
        let x_at = |v: f64| { let i = stops.iter().rposition(|s| *s <= v).unwrap_or(0).min(n - 2); r.left() + (i as f32 + 0.5 + ((v - stops[i]) / (stops[i + 1] - stops[i])) as f32) * w };
        let id = egui::Id::unique("ruler");
        let resp = ui.interact(r, id, Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::PointingHand);
        resp.widget_info(|| egui::WidgetInfo::slider(true, self.weight, "Weight"));
        if let (true, Some(p)) = (resp.dragged() || resp.clicked(), resp.interact_pointer_pos()) {
            resp.request_focus();
            let at = ((p.x - r.left()) / w - 0.5).clamp(0.0, (n - 1) as f32) as f64;
            let i = (at as usize).min(n - 2);
            let v = stops[i] + (stops[i + 1] - stops[i]) * (at - i as f64);
            let near = stops[at.round() as usize];
            // A tap means a weight; pulling goes between them too, holding a little at each.
            self.weight = if self.tab == Tab::Kern || resp.clicked() || (x_at(near) - x_at(v)).abs() < 7.0 { near } else { v.round() };
        }
        if resp.has_focus() {
            ui.memory_mut(|m| m.set_focus_lock_filter(id, egui::EventFilter { horizontal_arrows: true, ..Default::default() }));
            let d = ui.input(|i| i.num_presses(egui::Key::ArrowRight) as i32 - i.num_presses(egui::Key::ArrowLeft) as i32);
            if d != 0 { let i = stops.iter().rposition(|s| *s <= self.weight).unwrap_or(0) as i32; self.weight = stops[(i + d).clamp(0, n as i32 - 1) as usize]; }
        }

        let p = ui.painter().with_clip_rect(r.expand(4.0));
        let track = r.bottom() - 34.0;
        p.hline(r.x_range(), track, Stroke::new(1.0, b.ink.gamma_multiply(0.18)));
        let shown: Vec<char> = match pair { Some((l, z)) => vec![l, z], None => vec![if self.tab == Tab::Family && f.glyphs.contains_key(&'a') { 'a' } else { self.letter }] };
        // One size for all, by the widest of them.
        let wide = |v: f64| shown.iter().filter_map(|c| f.glyphs.get(c)).map(|g| f.advance(g, v)).sum::<f64>();
        let hang = f.metrics.descender.min(0.0) * -0.9;
        let size = ((w as f64 - 10.0) / stops.iter().map(|s| wide(*s)).fold(1.0, f64::max)).min((track - r.top() - 6.0) as f64 / (f.metrics.cap.max(f.metrics.ascender) * 1.06 + hang)) * 1000.0;
        let hover = resp.hover_pos().map(|q| ((q.x - r.left()) / w) as usize);
        for (i, &v) in stops.iter().enumerate() {
            let number = format!("{v:.0}");
            let c = Rect::from_min_max(pos2(r.left() + i as f32 * w, r.top()), pos2(r.left() + (i + 1) as f32 * w, track));
            let on = self.weight == v;
            // Shown to work on, though no font is made of it.
            let extra = !self.project.weights.contains(&(v as u16));
            let kv = pair.map(|(l, z)| f.kern(l, z, v));
            let mut path = BezPath::new();
            let mut x = 0.0;
            for (j, g) in shown.iter().filter_map(|c| f.glyphs.get(c)).enumerate() {
                let s = f.at(g, v);
                path.extend((Affine::translate((x, 0.0)) * outline::path(&s.outline)).elements().iter().copied());
                x += s.advance + if j == 0 { kv.unwrap_or(0.0) } else { 0.0 };
            }
            let left = (w as f64 - x * size / 1000.0) / 2.0;
            let base = (track - r.top()) as f64 - 6.0 - hang * size / 1000.0;
            let ink = if on { b.ink } else { b.ink.gamma_multiply(if hover == Some(i) { 0.75 } else { 0.42 }) };
            draw::fill(&p, c, &(draw::to_screen(vec2(left as f32, base as f32), size as f32) * path), ink);
            p.vline(c.center().x, track..=(track + 5.0), Stroke::new(1.0, b.ink.gamma_multiply(0.3)));
            let words = if on { b.ink } else { b.quiet };
            let y = track + 14.0;
            match kv {
                // Kerning: the value itself, so that all eight can be checked at a glance.
                Some(k) => {
                    p.text(pos2(c.center().x, y), Align2::CENTER_CENTER, signed(k), semi(12.0), words);
                    p.text(pos2(c.center().x, y + 14.0), Align2::CENTER_CENTER, &number, text(10.5), b.quiet);
                }
                None => { p.text(pos2(c.center().x, y + 3.0), Align2::CENTER_CENTER, if w > 84.0 { format!("{}{}", crate::app::weight_name(v), if extra && w > 130.0 { ", to draw on" } else { "" }) } else { number }, if on { semi(12.0) } else { text(12.0) }, words); }
            }
            // A dot where something was set by hand.
            let hand = match pair {
                Some((l, z)) => f.kerning.find(l, z).is_some_and(|k| f.kerning.is_by_hand(&k, stop(v))),
                None if self.tab == Tab::Family => false,
                None => self.is_changed(self.letter, stop(v)),
            };
            if hand { p.circle_filled(pos2((c.center().x + (x * size / 2000.0) as f32 + 6.0).min(c.right() - 3.0), r.top() + 5.0), 3.0, b.red); }
        }
        let x = x_at(self.weight);
        p.rect_filled(Rect::from_min_max(pos2(x - 1.5, track - 5.0), pos2(x + 1.5, track + 7.0)), 1.5, b.red);
        if resp.has_focus() && !resp.hovered() && !ui.input(|i| i.has_touch_screen()) { p.rect_stroke(r, ROUND, Stroke::new(2.0, b.red), StrokeKind::Inside); }
    }

    /// Whether a letter was changed by hand in the weight at this stop.
    pub fn is_changed(&self, c: char, stop: usize) -> bool {
        let p = &self.project;
        match stop {
            0 => p.thin_trims.contains_key(&c) || p.thin_fixes.contains_key(&c),
            2 => p.edits.contains_key(&c) || p.sides.contains_key(&c) || p.layers.contains_key(&c),
            7 => p.heavy_trims.contains_key(&c) || p.heavy_fixes.contains_key(&c),
            _ => false,
        }
    }

    /// A tray of the case: letters to pick, in rows. One still to draw is there as a shadow of what it will be.
    pub fn tray(&self, ui: &mut Ui, all: &[(char, Option<&Glyph>)], across: usize, tall: f32, on_stage: bool) -> Option<(char, bool)> {
        let b = brand(ui);
        let gap = if on_stage { 8.0 } else { 4.0 };
        let w = (ui.available_width() - gap * (across - 1) as f32) / across as f32;
        let size = (tall * 0.6).min(w * 0.78);
        let mut picked = None;
        ui.spacing_mut().item_spacing = vec2(gap, gap);
        for row in all.chunks(across) {
            ui.horizontal(|ui| for &(c, g) in row {
                let (r, resp) = ui.allocate_exact_size(vec2(w, tall), Sense::click());
                if !ui.is_rect_visible(r) { continue; }
                let on = c == self.letter;
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, names::label(c)));
                let hot = resp.hovered() || resp.has_focus();
                // On the page a letter is a white board, framed when it is chosen; in a list, a tile.
                if on_stage {
                    ui.painter().rect_filled(r, ROUND, if g.is_some() || hot { b.card } else { b.card.gamma_multiply(0.45) });
                    if on || hot { ui.painter().rect_stroke(r, ROUND, Stroke::new(if on { 2.0 } else { 1.0 }, b.red), StrokeKind::Outside); }
                } else { ui.painter().rect_filled(r, ROUND, if on { b.ink } else if hot { b.tile_hover } else { b.tile }); }
                match g.map(|g| (g, 1.0)).or_else(|| self.guide.glyphs.get(&c).filter(|_| self.settings.ghosts).map(|g| (g, 0.2))) {
                    Some((g, fade)) => {
                        let s = match &self.family { Some(f) if fade == 1.0 => f.at(g, self.weight), _ => g.at(400.0) };
                        let to = draw::to_screen(vec2((w - s.advance as f32 * size / 1000.0) / 2.0, tall * if on_stage && tall > 80.0 { 0.45 } else { 0.5 } + size * 0.27), size);
                        draw::fill(ui.painter(), r, &(to * outline::path(&s.outline)), if on && !on_stage { b.on_ink } else { b.ink.gamma_multiply(fade) });
                    }
                    None => { ui.painter().text(r.center(), Align2::CENTER_CENTER, c, text(16.0), b.quiet); }
                }
                if on_stage && tall > 80.0 { ui.painter().text(pos2(r.center().x, r.bottom() - 11.0), Align2::CENTER_CENTER, if g.is_none() { "To draw".to_string() } else if c.is_ascii_alphanumeric() || names::is_form(c) { names::label(c) } else { format!("{:04X}", c as u32) }, text(10.5), b.quiet); }
                if (0..8).any(|i| self.is_changed(c, i)) { ui.painter().circle_filled(r.right_top() + vec2(-7.0, 7.0), 2.5, b.red); }
                if resp.clicked() { picked = Some((c, resp.double_clicked())); }
            });
        }
        picked
    }

    fn case(&mut self, ui: &mut Ui, across: usize) {
        // While drawing, the letters still to draw are there too. Type is set only from the ones there are.
        let to_draw = if self.tab == Tab::Draw { self.to_draw() } else { vec![] };
        let mut picked = None;
        crate::app::scroll(ui, "case", |ui| {
            for (i, title) in GROUPS.iter().enumerate() {
                let mut all: Vec<_> = self.family.iter().flat_map(|f| f.glyphs.values()).filter(|g| !g.masters[1].outline.is_empty()).map(|g| (g.ch, Some(g))).chain(to_draw.iter().map(|c| (*c, None))).filter(|k| group(k.0) == i).collect();
                all.sort_by_key(|k| k.0);
                if all.is_empty() { continue; }
                group_name(ui, title);
                if let Some(p) = self.tray(ui, &all, across, 48.0, false) { picked = Some(p.0); }
            }
        });
        if let Some(c) = picked {
            self.turn_to(c);
            // While writing, the case sets type.
            if self.tab == Tab::Kern { if let Some(f) = &self.family { self.space.write(&c.to_string(), f); } }
        }
    }
}

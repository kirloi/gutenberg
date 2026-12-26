//! How the window is laid out: the stage in the middle, the case of letters on its left, what can
//! be changed on its right, and the family along the bottom as a ruler. On a phone the stage is
//! on top, the changes under it, then the ruler and the tabs, all in reach of a thumb.

use crate::app::{signed, App, Tab};
use crate::draw::{self, Icon};
use crate::parts::*;
use crate::platform;
use crate::theme::{brand, medium, semi, text};
use gutenberg_core::kerning::stop;
use gutenberg_core::kurbo::{Affine, BezPath};
use gutenberg_core::{font, outline, Glyph, WEIGHTS};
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
pub fn group(c: char) -> usize { match c { 'A'..='Z' => 0, 'a'..='z' => 1, '0'..='9' => 2, c if c.is_alphabetic() => 3, _ => 4 } }
pub const GROUPS: [&str; 5] = ["Capitals", "Small letters", "Figures", "Accented", "Signs"];

impl App {
    pub fn window(&mut self, ui: &mut Ui) {
        let b = brand(ui);
        let mut all = ui.max_rect();
        ui.painter().rect_filled(all.expand(20.0), 0.0, b.card);
        let phone = all.width() < 660.0;
        let line = Stroke::new(1.0, b.tile_hover);

        // The bar on top: files at one end, tools over the page, what has been done at the other.
        let bar = Rect::from_min_size(all.min + vec2(8.0, 4.0), vec2(all.width() - 16.0, 46.0));
        row(ui, "files", bar, false, |ui| {
            if icon_button(ui, Icon::Folder, "Open a drawing", false, true).clicked() { platform::open(self.files.0.clone(), ui.ctx().clone()); }
            if icon_button(ui, Icon::Save, "Save the project", false, self.family.is_some()).clicked() {
                platform::save(vec![(format!("{}.gutenberg", font::file_name(&self.project.name)), self.project.save().into_bytes())], self.saved.0.clone(), ui.ctx().clone());
            }
            if !phone {
                if icon_button(ui, Icon::Undo, "Undo", false, !self.past.is_empty()).clicked() { self.undo(); }
                if icon_button(ui, Icon::Redo, "Redo", false, !self.future.is_empty()).clicked() { self.redo(); }
            }
        });
        row(ui, "history", bar, true, |ui| {
            if !phone { ui.add_space(4.0); if primary(ui, "Export", self.family.is_some()).clicked() { self.go(Tab::Export); } ui.add_space(6.0); }
            if icon_button(ui, Icon::Sun, "Light or dark", false, true).clicked() { ui.ctx().set_theme(if ui.visuals().dark_mode { egui::Theme::Light } else { egui::Theme::Dark }); }
            if phone {
                if icon_button(ui, Icon::Redo, "Redo", false, !self.future.is_empty()).clicked() { self.redo(); }
                if icon_button(ui, Icon::Undo, "Undo", false, !self.past.is_empty()).clicked() { self.undo(); }
            }
        });
        if !phone && self.tab == Tab::Draw && self.loose.is_empty() {
            let r = Rect::from_center_size(bar.center(), vec2(122.0, 40.0));
            row(ui, "tools", r, false, |ui| { ui.spacing_mut().item_spacing.x = 4.0; self.tools(ui); });
        } else {
            let r = bar.shrink2(vec2(if phone { 120.0 } else { 240.0 }, 0.0));
            ui.painter().with_clip_rect(r).text(r.center(), Align2::CENTER_CENTER, &self.project.name, semi(15.0), b.ink);
        }
        all.min.y = bar.bottom() + 4.0;
        ui.painter().hline(ui.max_rect().x_range(), all.top(), line);

        if let Some(m) = self.message.clone() {
            let g = ui.painter().layout(m, text(14.0), b.ink, all.width() - 100.0);
            let r = Rect::from_min_size(all.min + vec2(8.0, 6.0), vec2(all.width() - 16.0, g.size().y.max(24.0) + 22.0));
            ui.painter().rect(r, 12.0, b.card, Stroke::new(1.0, b.red), StrokeKind::Inside);
            ui.painter().galley(r.min + vec2(14.0, (r.height() - g.size().y) / 2.0), g, b.ink);
            if place(ui, "message", Rect::from_min_max(pos2(r.right() - 58.0, r.top() + 6.0), r.max), |ui| button(ui, "OK", true).clicked()) { self.message = None; }
            all.min.y = r.bottom() + 6.0;
        }

        let ruled = self.family.is_some() && !matches!(self.tab, Tab::Export) && !(self.tab == Tab::Family && self.widths) && self.loose.is_empty();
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
            let share = match self.tab { Tab::Letters => 1.0, Tab::Draw => 0.6, Tab::Kern if self.all_weights => 0.62, Tab::Kern => 0.44, Tab::Family => 0.56, Tab::Export => 0.32 };
            let stage = Rect::from_min_size(all.min, vec2(all.width(), all.height() * share));
            let side = Rect::from_min_max(pos2(all.left() + 10.0, stage.bottom() + 10.0), pos2(all.right() - 10.0, all.bottom()));
            return self.stage(ui, stage, side, true);
        }
        // As in Sketch: pages and layers on the left, the page in the middle, what is chosen on the right.
        let (left, right) = if all.width() > 1000.0 { (212.0, 268.0) } else { (150.0, 236.0) };
        let list = Rect::from_min_max(all.min, pos2(all.left() + left, all.bottom()));
        let side = Rect::from_min_max(pos2(all.right() - right, all.top()), all.max);
        let mut stage = Rect::from_min_max(pos2(list.right(), all.top()), pos2(side.left(), all.bottom()));
        ui.painter().rect_filled(stage, 0.0, b.hero);
        for x in [list.right(), side.left()] { ui.painter().vline(x, all.y_range(), line); }
        place(ui, "sidebar", list.shrink2(vec2(10.0, 8.0)), |ui| self.sidebar(ui));
        if ruled {
            let r = Rect::from_min_max(pos2(stage.left(), stage.bottom() - 104.0), stage.max);
            ui.painter().rect_filled(r, 0.0, b.card);
            ui.painter().hline(r.x_range(), r.top(), line);
            stage.max.y = r.top();
            self.ruler(ui, r.shrink2(vec2(10.0, 4.0)));
        }
        self.stage(ui, stage, Rect::from_min_max(side.min + vec2(14.0, 6.0), side.max - vec2(14.0, 0.0)), false);
    }

    /// Pages, the layers of the letter in hand, and all letters under them.
    fn sidebar(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 2.0;
        group_name(ui, "Pages");
        for t in Tab::ALL.into_iter().filter(|t| *t != Tab::Draw) {
            let on = self.tab == t || (t == Tab::Letters && self.tab == Tab::Draw);
            if list_row(ui, t.icon(), t.title(), on, None).clicked() { self.go(t); }
        }
        if !self.loose.is_empty() { return; }
        ui.add_space(8.0);
        if matches!(self.tab, Tab::Letters | Tab::Draw) {
            group_name(ui, &format!("Layers of {}", self.letter));
            let before = self.layer;
            self.layer_list(ui);
            // Taking a layer in hand opens its letter.
            if self.tab == Tab::Letters && self.layer != before { self.go(Tab::Draw); }
            ui.add_space(8.0);
        }
        if self.tab != Tab::Letters {
            let r = ui.available_rect_before_wrap();
            place(ui, "case", r, |ui| self.case(ui, if r.width() > 170.0 { 4 } else { 3 }));
        }
    }

    pub fn go(&mut self, t: Tab) {
        self.tab = t;
        // Kerning is set at the eight weights, not between them.
        if t == Tab::Kern { self.weight = WEIGHTS[stop(self.weight)].1 as f64; }
    }

    fn stage(&mut self, ui: &mut Ui, stage: Rect, side: Rect, phone: bool) {
        if phone { let b = brand(ui); ui.painter().rect_filled(stage, 0.0, b.hero); }
        match self.tab {
            _ if !self.loose.is_empty() => self.naming(ui, stage, side, phone),
            Tab::Letters => self.letters(ui, stage, side, phone),
            Tab::Draw => self.points(ui, stage, side, phone),
            Tab::Kern => self.kerning(ui, stage, side, phone),
            Tab::Family => self.weights(ui, stage, side),
            Tab::Export => self.export(ui, stage, side),
        }
    }

    fn thumb_bar(&mut self, ui: &mut Ui, r: Rect) {
        let b = brand(ui);
        let w = r.width() / 5.0;
        for (i, t) in Tab::ALL.into_iter().enumerate() {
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
        let w = r.width() / 8.0;
        let x_at = |v: f64| r.left() + ((v - 200.0) / 100.0 + 0.5) as f32 * w;
        let id = egui::Id::unique("ruler");
        let resp = ui.interact(r, id, Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::PointingHand);
        resp.widget_info(|| egui::WidgetInfo::slider(true, self.weight, "Weight"));
        if let (true, Some(p)) = (resp.dragged() || resp.clicked(), resp.interact_pointer_pos()) {
            resp.request_focus();
            let v = (((p.x - r.left()) / w - 0.5) as f64 * 100.0 + 200.0).clamp(200.0, 900.0);
            let near = (v / 100.0).round() * 100.0;
            // A tap means a weight; pulling goes between them too, holding a little at each.
            self.weight = if self.tab == Tab::Kern || resp.clicked() || (x_at(near) - x_at(v)).abs() < 7.0 { near } else { v.round() };
        }
        if resp.has_focus() {
            ui.memory_mut(|m| m.set_focus_lock_filter(id, egui::EventFilter { horizontal_arrows: true, ..Default::default() }));
            let d = ui.input(|i| i.num_presses(egui::Key::ArrowRight) as i32 - i.num_presses(egui::Key::ArrowLeft) as i32);
            if d != 0 { self.weight = WEIGHTS[(stop(self.weight) as i32 + d).clamp(0, 7) as usize].1 as f64; }
        }

        let p = ui.painter().with_clip_rect(r.expand(4.0));
        let track = r.bottom() - 34.0;
        p.hline(r.x_range(), track, Stroke::new(1.0, b.ink.gamma_multiply(0.18)));
        let shown: Vec<char> = match pair { Some((l, z)) => vec![l, z], None => vec![if self.tab == Tab::Family && f.glyphs.contains_key(&'a') { 'a' } else { self.letter }] };
        // One size for all, by the widest of them.
        let wide = |v: f64| shown.iter().filter_map(|c| f.glyphs.get(c)).map(|g| g.at(v).advance).sum::<f64>();
        let hang = f.metrics.descender.min(0.0) * -0.9;
        let size = ((w as f64 - 10.0) / wide(900.0).max(wide(200.0)).max(1.0)).min((track - r.top() - 6.0) as f64 / (f.metrics.cap.max(f.metrics.ascender) + hang)) * 1000.0;
        let hover = resp.hover_pos().map(|q| ((q.x - r.left()) / w) as usize);
        for (i, (_, n, _)) in WEIGHTS.iter().enumerate() {
            let v = *n as f64;
            let c = Rect::from_min_max(pos2(r.left() + i as f32 * w, r.top()), pos2(r.left() + (i + 1) as f32 * w, track));
            let on = stop(self.weight) == i;
            let exact = self.weight == v;
            let kv = pair.map(|(l, z)| f.kern(l, z, v));
            let mut path = BezPath::new();
            let mut x = 0.0;
            for (j, g) in shown.iter().filter_map(|c| f.glyphs.get(c)).enumerate() {
                let s = g.at(v);
                path.extend((Affine::translate((x, 0.0)) * outline::path(&s.outline)).elements().iter().copied());
                x += s.advance + if j == 0 { kv.unwrap_or(0.0) } else { 0.0 };
            }
            let left = (w as f64 - x * size / 1000.0) / 2.0;
            let base = (track - r.top()) as f64 - 6.0 - hang * size / 1000.0;
            let ink = if on && exact { b.ink } else { b.ink.gamma_multiply(if hover == Some(i) { 0.75 } else { 0.42 }) };
            draw::fill(&p, c, &(draw::to_screen(vec2(left as f32, base as f32), size as f32) * path), ink);
            p.vline(c.center().x, track..=(track + 5.0), Stroke::new(1.0, b.ink.gamma_multiply(0.3)));
            let words = if on && exact { b.ink } else { b.quiet };
            let y = track + 14.0;
            match kv {
                // Kerning: the value itself, so that all eight can be checked at a glance.
                Some(k) => {
                    p.text(pos2(c.center().x, y), Align2::CENTER_CENTER, signed(k), semi(12.0), words);
                    p.text(pos2(c.center().x, y + 14.0), Align2::CENTER_CENTER, n, text(10.5), b.quiet);
                }
                None => { p.text(pos2(c.center().x, y + 3.0), Align2::CENTER_CENTER, if w > 84.0 { crate::app::weight_name(v) } else { n.to_string() }, if on && exact { semi(12.0) } else { text(12.0) }, words); }
            }
            // A dot where something was set by hand.
            let hand = match pair {
                Some((l, z)) => f.kerning.find(l, z).is_some_and(|k| f.kerning.is_by_hand(&k, i)),
                None if self.tab == Tab::Family => false,
                None => self.is_changed(self.letter, i),
            };
            if hand { p.circle_filled(pos2((c.center().x + (x * size / 2000.0) as f32 + 6.0).min(c.right() - 3.0), r.top() + 5.0), 3.0, b.red); }
        }
        let x = x_at(self.weight);
        p.rect_filled(Rect::from_min_max(pos2(x - 1.5, track - 5.0), pos2(x + 1.5, track + 7.0)), 1.5, b.red);
        if resp.has_focus() && !resp.hovered() && !ui.input(|i| i.has_touch_screen()) { p.rect_stroke(r, 10.0, Stroke::new(2.0, b.red), StrokeKind::Inside); }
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

    /// A tray of the case: letters to pick, in rows.
    pub fn tray(&self, ui: &mut Ui, all: &[&Glyph], across: usize, tall: f32, on_stage: bool) -> Option<(char, bool)> {
        let b = brand(ui);
        let gap = if on_stage { 7.0 } else { 5.0 };
        let w = (ui.available_width() - gap * (across - 1) as f32) / across as f32;
        let size = (tall * 0.6).min(w * 0.78);
        let mut picked = None;
        ui.spacing_mut().item_spacing = vec2(gap, gap);
        for row in all.chunks(across) {
            ui.horizontal(|ui| for g in row {
                let (r, resp) = ui.allocate_exact_size(vec2(w, tall), Sense::click());
                if !ui.is_rect_visible(r) { continue; }
                let on = g.ch == self.letter;
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, g.ch.to_string()));
                let hot = resp.hovered() || resp.has_focus();
                // On the page a letter is a white board, framed when it is chosen; in a list, a tile.
                if on_stage {
                    ui.painter().rect_filled(r, 3.0, b.card);
                    if on || hot { ui.painter().rect_stroke(r, 3.0, Stroke::new(if on { 2.0 } else { 1.0 }, b.red), StrokeKind::Outside); }
                } else { ui.painter().rect_filled(r, 8.0, if on { b.ink } else if hot { b.tile_hover } else { b.tile }); }
                let s = g.at(self.weight);
                let to = draw::to_screen(vec2((w - s.advance as f32 * size / 1000.0) / 2.0, tall * 0.5 + size * 0.27), size);
                draw::fill(ui.painter(), r, &(to * outline::path(&s.outline)), if on && !on_stage { b.on_ink } else { b.ink });
                if (0..8).any(|i| self.is_changed(g.ch, i)) { ui.painter().circle_filled(r.right_top() + vec2(-7.0, 7.0), 2.5, b.red); }
                if resp.clicked() { picked = Some((g.ch, resp.double_clicked())); }
            });
        }
        picked
    }

    fn case(&mut self, ui: &mut Ui, across: usize) {
        let Some(f) = &self.family else { return };
        let mut picked = None;
        crate::app::scroll(ui, "case", |ui| {
            for (i, title) in GROUPS.iter().enumerate() {
                let all: Vec<&Glyph> = f.glyphs.values().filter(|g| !g.masters[1].outline.is_empty() && group(g.ch) == i).collect();
                if all.is_empty() { continue; }
                group_name(ui, title);
                if let Some(p) = self.tray(ui, &all, across, 48.0, false) { picked = Some(p.0); }
            }
        });
        if let Some(c) = picked {
            if c != self.letter { self.layer = None; self.tool = None; }
            self.letter = c;
            // While writing, the case sets type.
            if self.tab == Tab::Kern { if let Some(f) = &self.family { self.space.write(&c.to_string(), f); } }
        }
    }
}

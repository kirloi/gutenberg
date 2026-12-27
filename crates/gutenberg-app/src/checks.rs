//! What the checks found, by kind: go to it, put it right, or leave it as it was meant.

use crate::app::{App, Tab};
use crate::draw::{self, Icon};
use crate::parts::*;
use crate::theme::{brand, medium, semi, text, ROUND};
use egui::{pos2, vec2, Align2, Color32, Rect, Sense, Ui};
use gutenberg_core::check::{self, Find, KINDS};
use gutenberg_core::{names, outline};

/// What is to be done with what was found, once the letters aren't in use.
pub enum Mend { One(Find), Kind(check::Kind), All, Letter(char) }

/// What was found in the family as it was at one moment.
#[derive(Default)]
pub struct Checks { pub finds: Vec<Find>, seen: Option<u64>, pub mend: Option<Mend>, /// What is marked on the drawing.
    pub looked: String }

impl App {
    /// Looks again after a change, once the hand is off the mouse.
    pub fn check(&mut self, ctx: &egui::Context) {
        if let (Some(m), Some(f)) = (self.checks.mend.take(), &self.family) {
            let n = check::mend_all(&mut self.project, f, |k| match &m { Mend::All => true, Mend::Kind(kind) => k.kind == *kind, Mend::Letter(c) => k.letter == *c, Mend::One(o) => k.is_like(o) });
            if matches!(m, Mend::All | Mend::Kind(_)) { self.message = Some(if n == 1 { "One thing was put right. Undo brings it back.".into() } else { format!("{n} things were put right. Undo brings them back.") }); }
        }
        if self.checks.seen == Some(self.round) || ctx.input(|i| i.pointer.any_down()) || self.project != self.built { return; }
        self.checks.seen = Some(self.round);
        self.checks.finds = self.family.as_ref().filter(|_| !self.project.mark).map(|f| check::look(&self.project, f)).unwrap_or_default();
    }

    /// Every letter's.
    pub fn check_panel(&mut self, ui: &mut Ui) {
        let b = brand(ui);
        let n = self.checks.finds.len();
        ui.add_space(6.0);
        ui.label(egui::RichText::new(match n { 0 => "Nothing to put right".into(), 1 => "One thing to look at".into(), n => format!("{n} things to look at") }).font(crate::theme::bold(17.0)).color(b.ink));
        note(ui, if n == 0 { "Strokes, lines, curves and room agree with each other." } else { "Click one to see it. What you meant that way, leave." });
        if n > 1 { ui.add_space(2.0); if primary(ui, "Fix everything", true).clicked() { self.checks.mend = Some(Mend::All); } }
        for (kind, title, good) in KINDS {
            let some: Vec<Find> = self.checks.finds.iter().filter(|k| k.kind == kind).cloned().collect();
            if some.is_empty() {
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
                draw::icon(ui.painter(), pos2(r.left() + 9.0, r.center().y), 15.0, Icon::Check, b.quiet);
                let at = ui.painter().text(pos2(r.left() + 24.0, r.center().y), Align2::LEFT_CENTER, title, semi(13.0), b.ink);
                ui.painter().text(pos2(at.right() + 8.0, r.center().y), Align2::LEFT_CENTER, good, text(12.0), b.quiet);
                continue;
            }
            if fold(ui, title, &format!("{title}  {}", some.len()), None) {
                if some.len() > 1 && button(ui, &format!("Fix these {}", some.len()), true).clicked() { self.checks.mend = Some(Mend::Kind(kind)); }
                // As many as anyone reads. The next come up as these go.
                for k in some.iter().take(40) { self.find_row(ui, k, true); }
                if some.len() > 40 { note(ui, &format!("And {} more.", some.len() - 40)); }
            }
        }
        let left = self.project.leave.len();
        if left > 0 {
            ui.add_space(6.0);
            note(ui, &if left == 1 { "One was left as it is.".into() } else { format!("{left} were left as they are.") });
            if button(ui, "Look at them again", true).clicked() { self.project.leave.clear(); }
        }
    }

    /// This letter's, beside its drawing.
    pub fn check_letter(&mut self, ui: &mut Ui) {
        let c = self.letter;
        let mine: Vec<Find> = self.checks.finds.iter().filter(|k| k.letter == c && k.with.is_none()).cloned().collect();
        if mine.is_empty() || !fold(ui, "To look at", &format!("To look at  {}", mine.len()), None) { return; }
        if mine.len() > 1 && button(ui, &format!("Fix these {}", mine.len()), true).clicked() { self.checks.mend = Some(Mend::Letter(c)); }
        for k in &mine { self.find_row(ui, k, false); }
    }

    fn find_row(&mut self, ui: &mut Ui, k: &Find, picture: bool) {
        let b = brand(ui);
        let from = if picture { 48.0 } else { 10.0 };
        let end = 84.0;
        let g = ui.painter().layout(k.says.clone(), text(12.5), b.ink, ui.available_width() - from - end);
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), (g.size().y + 14.0).max(if picture { 44.0 } else { 36.0 })), Sense::click());
        let (of, says) = (names::label(k.letter) + &k.with.map_or(String::new(), names::label), k.says.clone());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{of}: {says}")));
        let on = self.checks.looked == k.key();
        ui.painter().rect_filled(r, ROUND, if on || resp.hovered() { b.tile_hover } else { b.tile });
        if let (true, Some(f)) = (picture, &self.family) {
            let pic = Rect::from_min_size(r.min, vec2(44.0, r.height()));
            let size = if k.with.is_some() { 21.0 } else { 27.0 };
            let mut x = 0.0;
            let mut all = vec![];
            for c in [Some(k.letter), k.with].into_iter().flatten() { if let Some(g) = f.glyphs.get(&c) { let s = f.at(g, k.weight); all.push((x, outline::path(&s.outline))); x += f.advance(g, k.weight) + k.with.map_or(0.0, |w| f.kern(k.letter, w, k.weight)); } }
            let left = (44.0 - (x * size as f64 / 1000.0) as f32) / 2.0;
            for (at, p) in all { draw::fill(&ui.painter().with_clip_rect(pic.intersect(ui.clip_rect())), pic, &(draw::to_screen(vec2(left + (at * size as f64 / 1000.0) as f32, r.height() / 2.0 + size * 0.34), size) * p), b.ink); }
        }
        ui.painter().galley(pos2(r.left() + from, r.center().y - g.size().y / 2.0), g, b.ink);
        let word = Rect::from_center_size(pos2(r.right() - 57.0, r.center().y), vec2(42.0, 28.0));
        let fix = ui.interact(word, resp.id.with("fix"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        fix.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Fix {of}")));
        ui.painter().rect_filled(word, ROUND, if fix.hovered() { b.solid_red } else { b.card });
        ui.painter().text(word.center(), Align2::CENTER_CENTER, "Fix", medium(12.5), if fix.hovered() { Color32::WHITE } else { b.ink });
        let cross = Rect::from_center_size(pos2(r.right() - 18.0, r.center().y), vec2(28.0, 28.0));
        let leave = ui.interact(cross, resp.id.with("leave"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        leave.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Leave {of} as it is")));
        draw::icon(ui.painter(), cross.center(), 15.0, Icon::Close, if leave.hovered() { b.ink } else { b.quiet });
        if fix.clicked() { self.checks.mend = Some(Mend::One(k.clone())); }
        else if leave.on_hover_text("Leave it as it is").clicked() { self.project.leave.insert(k.key()); }
        else if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { self.see(k); }
    }

    /// Goes where it can be seen, and marks it there.
    fn see(&mut self, k: &Find) {
        self.checks.looked = k.key();
        self.letter = k.letter;
        self.chosen = k.layer.into_iter().collect();
        self.weight = k.weight;
        if let Some(w) = k.with { self.space = crate::kern::Space::new(&format!("{}{w}", k.letter)); self.go(Tab::Kern); } else { self.styling = false; self.go(Tab::Draw); }
    }
}

//! The Test page: the font on a sheet of paper, as it will be read, and that sheet as a file.

use crate::app::{percent, scroll, App};
use crate::draw::{self, Icon};
use crate::parts::*;
use crate::platform;
use crate::window::place;
use egui::{pos2, vec2, Color32, Rect, Sense, Ui};
use gutenberg_core::kurbo::{Affine, Shape as _};
use gutenberg_core::proof::{self, Look, Page, Row, PAGES, PAPER};
use gutenberg_core::{font, Family};

#[derive(Clone, Copy, PartialEq)]
pub enum Words { English, Portuguese, Spacing, Own }

/// What is on the sheet.
pub struct Test { pub page: Page, pub words: Words, pub own: String, pub size: f64, pub leading: f64, /// White on black.
    pub night: bool, /// Every page goes in the file, and not only the one seen.
    pub all: bool, /// Other forms of letters to set it in.
    pub forms: std::collections::BTreeSet<u8> }
impl Default for Test { fn default() -> Test { Test { page: Page::Text, words: Words::English, own: String::new(), size: 11.0, leading: 1.4, night: false, all: true, forms: Default::default() } } }

impl App {
    fn rows(&self, f: &Family, page: Page) -> Vec<Row> {
        let t = &self.test;
        let spaced;
        let words = match t.words { Words::English => proof::ENGLISH, Words::Portuguese => proof::PORTUGUESE, Words::Spacing => { spaced = proof::spacing(f); &spaced } Words::Own => if t.own.trim().is_empty() { &self.words } else { &t.own } };
        proof::page(f, &self.guide, &Look { name: &self.project.name, words, weight: self.weight, size: t.size, leading: t.leading, forms: &t.forms }, page)
    }

    /// What was asked for, as a PDF or as pictures.
    pub fn sheets(&self, pdf: bool) -> Result<Vec<(String, Vec<u8>)>, String> {
        let f = self.family.as_ref().ok_or("There are no letters yet.")?;
        let name = font::file_name(&self.project.name);
        let pages: Vec<(Page, &str)> = PAGES.into_iter().filter(|p| self.test.all || p.0 == self.test.page).collect();
        if pdf { return Ok(vec![(format!("{name}-Test.pdf"), proof::pdf(f, &self.guide, &pages.iter().map(|p| self.rows(f, p.0)).collect::<Vec<_>>()))]); }
        pages.into_iter().map(|(p, title)| {
            // 200 dots in an inch, enough to print.
            let k = 200.0 / 72.0;
            let (paper, ink) = if self.test.night { (tiny_skia::Color::BLACK, tiny_skia::Color::WHITE) } else { (tiny_skia::Color::WHITE, tiny_skia::Color::BLACK) };
            let mut to = tiny_skia::Pixmap::new((PAPER.0 * k).round() as u32, (PAPER.1 * k).round() as u32).ok_or("The picture couldn’t be made.")?;
            to.fill(paper);
            let mut paint = tiny_skia::Paint::default();
            paint.set_color(ink);
            for r in self.rows(f, p) { if let Some(s) = draw::to_skia(&proof::shape(f, &self.guide, &r), k as f32) { to.fill_path(&s, &paint, tiny_skia::FillRule::Winding, tiny_skia::Transform::identity(), None); } }
            Ok((format!("{name}-{title}.png"), to.encode_png().map_err(|e| format!("The picture couldn’t be made: {e}"))?))
        }).collect()
    }

    pub fn testing(&mut self, ui: &mut Ui, stage: Rect, side: Rect) {
        let Some(f) = &self.family else { return self.nothing(ui, stage) };
        let rows = self.rows(f, self.test.page);
        let night = self.test.night;
        place(ui, "sheet", stage, |ui| scroll(ui, "sheet", |ui| {
            let wide = (stage.width() - 48.0).min(980.0);
            let k = wide as f64 / PAPER.0;
            ui.add_space(20.0);
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), (PAPER.1 * k) as f32), Sense::hover());
            let paper = Rect::from_min_size(pos2(stage.center().x - wide / 2.0, r.top()), vec2(wide, r.height()));
            let p = ui.painter().with_clip_rect(paper.intersect(ui.clip_rect()));
            p.rect_filled(paper, 0.0, if night { Color32::BLACK } else { Color32::WHITE });
            for row in &rows {
                // Only as much as there is to see, in a box no larger than its letters.
                let y = paper.top() + (row.y * k) as f32;
                let tall = (row.size * k) as f32 * 1.4;
                if y + tall < p.clip_rect().top() || y - tall > p.clip_rect().bottom() { continue; }
                let s = Affine::scale(k) * proof::shape(f, &self.guide, row);
                let b = s.bounding_box();
                let area = Rect::from_min_max(paper.min + vec2(b.x0 as f32 - 1.0, b.y0 as f32 - 1.0).floor(), paper.min + vec2(b.x1 as f32 + 1.0, b.y1 as f32 + 1.0).ceil());
                let from = area.min - paper.min;
                draw::fill(&p, area, &(Affine::translate((-from.x as f64, -from.y as f64)) * s), if night { Color32::WHITE } else { Color32::BLACK }.gamma_multiply(if row.label { 0.55 } else { 1.0 }));
            }
            ui.add_space(16.0);
        }));
        let mut save = None;
        place(ui, "test", side, |ui| scroll(ui, "test", |ui| {
            let t = &mut self.test;
            heading(ui, "Page");
            faces(ui, &mut t.page, &[(Page::Text, Face::Icon(Icon::Lines), "Text", "A page to read, in three sizes."), (Page::Sizes, sizes(), "Sizes", "From a title down to small print."), (Page::Weights, weights(), "Weights", "Each weight, large and as text."), (Page::Letters, Face::Icon(Icon::Letters), "Letters", "All of them on one page.")]);
            if t.page != Page::Letters {
                heading(ui, "Words");
                faces(ui, &mut t.words, &[(Words::English, Face::Word("EN"), "English", ""), (Words::Portuguese, Face::Word("PT"), "Português", ""), (Words::Spacing, Face::Word("nono"), "Spacing", "Every letter between straight and round ones."), (Words::Own, Face::Icon(Icon::Pencil), "Your own", "Write or paste any text.")]);
                if t.words == Words::Own { ui.add(egui::TextEdit::multiline(&mut t.own).hint_text("Write or paste any text").desired_rows(4).margin(egui::Margin::symmetric(12, 8)).desired_width(f32::INFINITY)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Your own words")); }
                if t.words == Words::Spacing { note(ui, "Every letter between straight and round ones. Where one looks loose or tight, change its room."); }
                ui.add_space(2.0);
                if t.page != Page::Sizes { fader(ui, "Size", &format!("{:.1} pt", t.size), &mut t.size, 6.0..=24.0, 11.0, 34.0); t.size = (t.size * 2.0).round() / 2.0; }
                fader(ui, "Line height", &percent(t.leading), &mut t.leading, 1.0..=2.0, 1.4, 34.0);
            }
            if self.project.italic.on { faces(ui, &mut self.leaning, &[(false, upright(), "Upright", ""), (true, leaning(), "Italic", "")]); }
            let there = self.family.as_ref().map(|f| f.forms()).unwrap_or_default();
            if !there.is_empty() {
                heading(ui, "Alternates");
                for row in there.into_iter().collect::<Vec<_>>().chunks(3) { ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 4.0; let w = (ui.available_width() - 8.0) / 3.0; for n in row { let on = t.forms.contains(n); if tile(ui, &crate::forms::set(*n), on, w).clicked() { if on { t.forms.remove(n); } else { t.forms.insert(*n); } } } }); }
                ui.add_space(2.0);
            }
            faces(ui, &mut t.night, &[(false, Face::Paper(false), "Black on white", ""), (true, Face::Paper(true), "White on black", "")]);
            heading(ui, "Save");
            faces(ui, &mut t.all, &[(true, Face::Icon(Icon::Copy), "All pages", "In one file, or a picture of each."), (false, Face::Icon(Icon::Page), "This page", "Only the one you see.")]);
            ui.horizontal(|ui| {
                if button(ui, "As a PDF", true).on_hover_text("A4, sharp at any size, to print or send.").clicked() { save = Some(true); }
                if button(ui, "As a picture", true).on_hover_text("A PNG for each page.").clicked() { save = Some(false); }
            });
            if t.night { note(ui, "A PDF is always black on white, to print."); }
        }));
        if let Some(pdf) = save { match self.sheets(pdf) { Ok(files) => platform::save(files, self.saved.0.clone(), ui.ctx().clone()), Err(e) => self.message = Some(e) } }
    }
}

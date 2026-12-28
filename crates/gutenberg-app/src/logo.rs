//! One letter or a logotype on its own: the same page, tools and layers as a letter of a font, with patterns, and
//! saved as artwork. It has no weights, no room at its sides and no other letters.

use crate::app::{percent, scroll, signed, App, Tab};
use crate::draw;
use crate::inspect::{version_controls, version_pictures, Part};
use crate::parts::*;
use crate::platform;
use crate::theme::brand;
use crate::window::place;
use egui::{vec2, Color32, Rect, Ui};
use gutenberg_core::effect::KINDS;
use gutenberg_core::kurbo::{Affine, BezPath, Point, Rect as KRect, Shape as _};
use gutenberg_core::names::{self, MARK};
use gutenberg_core::{font, mark, outline, Drawings, Family, Layer, Kind, Mode, Motif, Pattern, Project, Wanted};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum File { Svg, Pdf, Png }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Paper { None, White, Black }

/// How it is saved.
pub struct Art { pub file: File, /// Around it, as a share of its height or its width, whichever is less.
    pub margin: f64, /// The longer side of a picture, in pixels.
    pub size: u32, pub paper: Paper, /// The pattern taken last, for the next layer that gets one.
    pub last: Pattern }
impl Default for Art { fn default() -> Art { Art { file: File::Svg, margin: 0.0, size: 2048, paper: Paper::None, last: Pattern::default() } } }

const MOTIFS: [(Motif, &str); 14] = [(Motif::Stripes, "Stripes"), (Motif::Waves, "Waves"), (Motif::Grid, "Grid"), (Motif::Checks, "Checks"), (Motif::Dots, "Dots"), (Motif::Rings, "Rings"), (Motif::Rays, "Rays"),
    (Motif::Zigzag, "Zigzag"), (Motif::Weave, "Weave"), (Motif::Honeycomb, "Honeycomb"), (Motif::Crosses, "Crosses"), (Motif::Scales, "Scales"), (Motif::Mosaic, "Mosaic"), (Motif::Swirl, "Swirl")];
/// More shapes than this come in as one layer.
const APART: usize = 40;

/// Each pattern in a small square.
fn motif_pictures() -> &'static [BezPath] {
    static ALL: std::sync::OnceLock<Vec<BezPath>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let square = outline::from_path(&KRect::new(-40.0, 0.0, 130.0, 170.0).to_path(0.1));
        MOTIFS.iter().map(|(of, _)| outline::path(&Pattern { of: *of, step: match of { Motif::Rays | Motif::Swirl => 60.0, Motif::Weave => 40.0, Motif::Honeycomb | Motif::Crosses | Motif::Scales | Motif::Mosaic => 56.0, _ => 42.0 }, ink: match of { Motif::Grid => 0.3, Motif::Honeycomb | Motif::Crosses | Motif::Scales | Motif::Mosaic => 0.7, _ => 0.5 }, ..Pattern::default() }.on(&square))).collect()
    })
}

impl App {
    /// A logotype has its own drawing and its own two pages, and a font has neither, whichever of them undo or a file brings.
    pub fn keep_to_mark(&mut self) {
        if self.project.mark {
            if self.letter != MARK { self.letter = MARK; self.chosen.clear(); self.editor = None; }
            if !Tab::MARK.contains(&self.tab) && self.loose.is_empty() { self.tab = Tab::Draw; }
            (self.weight, self.checking, self.leaning) = (400.0, false, false);
        } else if self.letter == MARK {
            self.letter = if self.project.wanted == Wanted::Capitals { 'H' } else { 'n' };
            self.chosen.clear();
            self.editor = None;
        }
    }

    /// The font that is open, if it is more than the sample: its letters can go into a logotype.
    pub fn own_font(&self) -> Option<&Family> { if self.project.mark { self.cast.as_ref() } else { self.family.as_ref().filter(|_| !self.is_sample()) } }

    /// Puts a new logotype in the place of what is open. Undo brings that back.
    pub fn make_mark(&mut self, name: &str, words: &str, weight: f64, own: bool) {
        self.cast = self.own_font().filter(|_| own).cloned();
        let name = [name.trim(), words.trim(), "Logotype"].into_iter().find(|n| !n.is_empty()).unwrap_or_default().to_string();
        self.project = Project { name, mark: true, weights: vec![400], ..self.new_project() };
        self.fresh();
        self.keep_to_mark();
        self.go(Tab::Draw);
        self.write(words, weight);
        self.chosen.clear();
    }

    fn write(&mut self, words: &str, weight: f64) {
        let from = self.project.layers.get(&MARK).map_or(0, Vec::len);
        let lost = self.project.write_mark(self.cast.as_ref().unwrap_or(&self.guide), words, weight);
        self.chosen = (from..self.project.layers.get(&MARK).map_or(0, Vec::len)).collect();
        if !lost.is_empty() { self.message = Some(format!("The font has no {}. Draw it, or paste it as an SVG.", lost.iter().map(char::to_string).collect::<Vec<_>>().join(" "))); }
    }

    /// Under the layers: more letters.
    pub fn add_letters(&mut self, ui: &mut Ui) {
        if !fold(ui, "Add letters", "Add letters", None) { return; }
        ui.spacing_mut().item_spacing.y = 8.0;
        ui.add(egui::TextEdit::singleline(&mut self.more.0).hint_text("G, or a whole name").margin(egui::Margin::symmetric(12, 8)).desired_width(f32::INFINITY)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Letters to add"));
        fader(ui, "Weight", &format!("{:.0}", self.more.1), &mut self.more.1, 200.0..=900.0, 700.0, 34.0);
        self.more.1 = self.more.1.round();
        if button(ui, "Add them", !self.more.0.trim().is_empty()).clicked() { let words = std::mem::take(&mut self.more.0); let w = self.more.1; self.write(&words, w); }
        note(ui, if self.cast.is_some() { "In the font you had open. Each letter is a layer." } else { "In Inter, the sample. Each letter is a layer." });
    }

    /// A drawing from another app beside what is there, a layer for each shape, all by one scale.
    pub fn bring_into_mark(&mut self, d: Drawings) -> Result<(), String> {
        let mut all: Vec<(String, outline::Outline)> = d.letters.iter().map(|l| (names::label(l.ch), outline::from_path(&l.path))).chain(d.loose.iter().map(|p| ("Shape".to_string(), outline::from_path(p)))).filter(|k| !k.1.is_empty()).collect();
        let b = all.iter().filter_map(|k| outline::bounds(&k.1)).reduce(|a, b| a.union(b)).filter(|b| b.height() > 0.0).ok_or("There is no filled shape in it. Convert lines and text to outlines first.")?;
        if all.len() > APART { all = vec![("Drawing".into(), all.into_iter().flat_map(|k| k.1).collect())]; }
        let k = if (150.0..=1500.0).contains(&b.height()) { 1.0 } else { 700.0 / b.height() };
        let there = self.project.layers.get(&MARK).map_or(0, Vec::len);
        let x = self.family.as_ref().and_then(|f| outline::bounds(&f.glyphs.get(&MARK)?.masters[1].outline)).map_or(0.0, |b| b.x1 + 60.0);
        self.keep_to_mark();
        self.go(Tab::Draw);
        for (name, o) in all { self.add_layer(Layer::new(name, &outline::map(&o, |p| Point::new((p.x - b.x0) * k + x, (p.y - b.y0) * k)), Mode::Add)); }
        self.chosen = (there..self.project.layers[&MARK].len()).collect();
        Ok(())
    }

    /// What the layers in hand are filled with.
    pub fn pattern_part(&mut self, ui: &mut Ui) {
        let Some(all) = self.project.layers.get_mut(&MARK) else { return };
        let Some(first) = self.chosen.first().and_then(|&i| all.get(i)) else { return };
        let (was, bounds) = (first.pattern, outline::bounds(&first.solid()));
        let mut now = was;
        let mut on = was.is_some();
        let open = switched(ui, "Pattern", &mut on);
        if on != was.is_some() { now = on.then_some(self.art.last); }
        if let Some(p) = now.as_mut().filter(|_| open) {
            for (row, pictures) in MOTIFS.chunks(7).zip(motif_pictures().chunks(7)) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let w = (ui.available_width() - 24.0) / 7.0;
                    for ((of, name), path) in row.iter().zip(pictures) { if picture_tile(ui, path, name, p.of == *of, w).clicked() { p.of = *of; } }
                });
            }
            let h = 34.0;
            fader(ui, "Size", &format!("{:.0}", p.step), &mut p.step, 8.0..=200.0, 50.0, h).on_hover_text("From one to the next.");
            fader(ui, "Ink", &percent(p.ink), &mut p.ink, 0.05..=0.95, 0.5, h).on_hover_text("How much of it is black.");
            if p.of != Motif::Rings { fader(ui, "Angle", &format!("{:.0}°", p.angle).replace('-', "−"), &mut p.angle, -90.0..=90.0, 0.0, h); }
            if p.of.fades() { fader(ui, "Fade", &signed(p.fade * 100.0), &mut p.fade, -1.0..=1.0, 0.0, h).on_hover_text("From light to dark across the shape. All the way, the dark end is solid."); }
            if p.of.fades() && p.fade != 0.0 { fader(ui, "Position", &signed(p.position * 100.0), &mut p.position, -0.9..=0.9, 0.0, h).on_hover_text("Where the fade is. At 50 half of the shape is at the dark end, at −50 half is at the light one."); }
            fader(ui, "Edge", &format!("{:.0}", p.edge), &mut p.edge, 0.0..=60.0, 0.0, h).on_hover_text("A solid line inside the edge of the shape.");
            for (v, by) in [(&mut p.step, 1.0), (&mut p.ink, 100.0), (&mut p.angle, 1.0), (&mut p.fade, 100.0), (&mut p.position, 100.0), (&mut p.edge, 1.0)] { *v = (*v * by).round() / by; }
            if bounds.is_some_and(|b| p.step_in(b) > p.step + 0.5) { note(ui, "As fine as it gets on a shape this large."); }
        }
        if now != was { for &i in &self.chosen { all[i].pattern = now; } }
        if let Some(p) = now { self.art.last = p; }
    }

    /// What is done to the whole of it.
    pub fn whole_mark(&mut self, ui: &mut Ui, phone: bool) {
        let (s, t, e) = (self.project.serifs_of(MARK).on, self.project.traps_of(MARK).on, self.project.edges_of(MARK).on);
        let part = tabs(ui, &mut self.open[1], &[(Part::Version, "Version", self.project.seen != Kind::Plain), (Part::Corners, "Corners", e), (Part::Serifs, "Serifs", s), (Part::Traps, "Ink traps", t)]).unwrap_or(Part::Version);
        if part == Part::Version {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let w = (ui.available_width() - 20.0) / 6.0;
                for (k, path) in KINDS.iter().zip(version_pictures()) { if picture_tile(ui, path, k.name(), self.project.seen == *k, w).clicked() { self.project.seen = *k; } }
            });
            version_controls(ui, self.project.seen, &mut self.project.effects);
            if self.family.as_ref().is_some_and(|f| !f.takes(self.project.seen)) { note(ui, "Too many small shapes for this version. Make the patterns larger, or use fewer."); }
        }
        self.details(ui, MARK, part);
        if !phone { ui.add_space(4.0); note(ui, "Shift click picks one more. Two or more layers can add, cut or cross into one. Hold Space to see it as it will be."); }
    }

    /// The finished thing, where it stands on the page.
    pub fn artwork(&self) -> Option<outline::Outline> {
        let f = self.family.as_ref()?;
        let o = f.at(f.glyphs.get(&MARK)?, 400.0).outline;
        // A version makes room at its left, which only letters beside each other need.
        let room = if f.takes(f.kind) { f.effects.room(f.kind).0 } else { 0.0 };
        Some(if room == 0.0 { o } else { outline::map(&o, |p| Point::new(p.x - room, p.y)) })
    }

    pub fn artwork_file(&self) -> Result<(String, Vec<u8>), String> {
        let p = self.artwork().filter(|o| !o.is_empty()).map(|o| outline::path(&o)).ok_or("There is nothing drawn yet.")?;
        let name = font::file_name(&self.project.name);
        let a = &self.art;
        Ok(match a.file {
            File::Svg => (format!("{name}.svg"), mark::svg(&p, a.margin).into_bytes()),
            File::Pdf => (format!("{name}.pdf"), mark::pdf(&p, a.margin)),
            File::Png => {
                let no = "The picture couldn’t be made.";
                let (p, w, h) = mark::placed(&p, a.margin);
                let k = a.size as f64 / w.max(h);
                let mut to = tiny_skia::Pixmap::new(((w * k).round() as u32).max(1), ((h * k).round() as u32).max(1)).ok_or(no)?;
                let mut ink = tiny_skia::Paint::default();
                ink.set_color(if a.paper == Paper::Black { tiny_skia::Color::WHITE } else { tiny_skia::Color::BLACK });
                match a.paper { Paper::None => {} Paper::White => to.fill(tiny_skia::Color::WHITE), Paper::Black => to.fill(tiny_skia::Color::BLACK) }
                to.fill_path(&draw::to_skia(&p, k as f32).ok_or(no)?, &ink, tiny_skia::FillRule::Winding, tiny_skia::Transform::identity(), None);
                (format!("{name}.png"), to.encode_png().map_err(|e| format!("{no} {e}"))?)
            }
        })
    }

    pub fn artwork_page(&mut self, ui: &mut Ui, stage: Rect, side: Rect) {
        let b = brand(ui);
        let Some(o) = self.artwork() else { return self.nothing(ui, stage) };
        let (p, w, h) = mark::placed(&outline::path(&o), self.art.margin);
        let room = stage.shrink2(vec2(stage.width() * 0.08, stage.height() * 0.1));
        let k = (room.width() as f64 / w).min(room.height() as f64 / h);
        let at = Rect::from_center_size(room.center(), vec2((w * k) as f32, (h * k) as f32));
        let (paper, ink) = match self.art.paper { Paper::White if self.art.file == File::Png => (Color32::WHITE, Color32::BLACK), Paper::Black if self.art.file == File::Png => (Color32::BLACK, Color32::WHITE), _ => (b.card, b.ink) };
        ui.painter().rect_filled(at, 0.0, paper);
        draw::fill(ui.painter(), at, &(Affine::scale(k) * p), ink);
        let (mut go, mut copy) = (false, false);
        place(ui, "artwork", side, |ui| scroll(ui, "artwork", |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            field(ui, "Name", &mut self.project.name, "Logotype");
            heading(ui, "File");
            let a = &mut self.art;
            faces(ui, &mut a.file, &[(File::Svg, Face::Word("SVG"), "SVG", "For sites, and for Sketch, Figma and Illustrator."), (File::Pdf, Face::Word("PDF"), "PDF", "To print or to send, sharp at any size."), (File::Png, Face::Word("PNG"), "PNG", "A picture, for everything else.")]);
            fader(ui, "Room around", &percent(a.margin), &mut a.margin, 0.0..=0.5, 0.0, 34.0);
            if a.file == File::Png {
                heading(ui, "Longer side, in pixels");
                choice(ui, &mut a.size, &[(512, "512"), (1024, "1024"), (2048, "2048"), (4096, "4096")]);
                heading(ui, "Behind it");
                choice(ui, &mut a.paper, &[(Paper::None, "Nothing"), (Paper::White, "White"), (Paper::Black, "Black")]);
                if a.paper == Paper::Black { note(ui, "The drawing is white then."); }
            } else { note(ui, "Black, as one shape. Its colour is up to the app it goes to."); }
            ui.add_space(6.0);
            ui.horizontal(|ui| { go = primary(ui, "Save the file", true).clicked(); copy = button(ui, "Copy as SVG", true).on_hover_text("To paste in another app.").clicked(); });
            if self.cast.is_none() { note(ui, "Letters from the sample are Inter, whose licence allows them in a logo."); }
        }));
        if copy { ui.ctx().copy_text(mark::svg(&outline::path(&o), self.art.margin)); self.message = Some("Copied. Paste it in another app.".into()); }
        if go { match self.artwork_file() { Ok(f) => platform::save(vec![f], self.saved.0.clone(), ui.ctx().clone()), Err(e) => self.message = Some(e) } }
    }
}

//! The first window: begin a family in three steps, open one, or look around.

use crate::app::{line, App};
use crate::draw::{self, Icon};
use crate::parts::*;
use crate::platform;
use crate::settings::{wanted_choice, Over, Pane};
use crate::theme::{bold, brand, semi, text, Brand, FLOAT, ROUND};
use crate::window::place;
use egui::{pos2, vec2, Align2, Color32, Rect, RichText, Stroke, StrokeKind, Ui};
use gutenberg_core::kurbo::{Affine, BezPath, Shape as _};
use gutenberg_core::{names, outline, Blocks, Family, Motif, Pattern, Project, Wanted};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Begin { Draw, File, Blocks }

/// What a logotype begins with.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum From { Letters, Draw, File }
pub struct Logo { pub from: From, pub words: String, pub weight: f64, /// In the letters of the font that is open.
    pub own: bool }
/// The one page of questions about a logotype, apart from the three about a family.
pub const LOGO: usize = 10;

pub struct Start {
    /// 0 is the choice of what to do; the three steps of a new family follow.
    pub step: usize,
    pub draft: Project,
    pub begin: Begin,
    pub logo: Logo,
    /// Letters from numbers, to show what they are.
    blocks: Option<Family>,
    pictures: Option<Pictures>,
    /// How much room the first page took when it was last drawn.
    tall: f32,
}

/// Letters as they come out of here, made once: cutting a pattern for every frame would be a waste.
#[derive(Clone)]
struct Pictures { family: BezPath, logo: BezPath, u: BezPath, e: BezPath, other_e: BezPath, r: BezPath }

impl Start { pub fn new() -> Start { Start { step: 0, draft: Project::default(), begin: Begin::Draw, logo: Logo { from: From::Letters, words: String::new(), weight: 700.0, own: true }, blocks: None, pictures: None, tall: 440.0 } }

    fn pictures(&mut self, f: &Family) -> Pictures {
        self.pictures.get_or_insert_with(|| {
            let shape = |c: char, w: f64| f.glyphs.get(&c).map(|g| g.at(w)).unwrap_or_default();
            let filled = |c: char, p: Pattern| outline::path(&p.on(&shape(c, 900.0).outline));
            let first = shape('A', 700.0);
            let mut family = outline::path(&first.outline);
            family.extend((Affine::translate((first.advance, 0.0)) * outline::path(&shape('a', 700.0).outline)).elements().iter().copied());
            Pictures {
                family,
                logo: filled('R', Pattern { step: 95.0, angle: 45.0, ..Pattern::default() }),
                u: filled('u', Pattern { of: Motif::Waves, step: 62.0, ..Pattern::default() }),
                e: filled('e', Pattern { of: Motif::Dots, step: 44.0, fade: 1.0, position: 0.3, ..Pattern::default() }),
                other_e: filled('e', Pattern { of: Motif::Mosaic, step: 80.0, ink: 0.75, ..Pattern::default() }),
                r: filled('r', Pattern { step: 62.0, angle: 45.0, ..Pattern::default() }),
            }
        }).clone()
    }
}

fn blocks(p: &mut Project) {
    let b = Blocks { unicase: p.wanted == Wanted::Capitals, ..Blocks::default() };
    p.mono = Some(b.width + b.slit);
    p.blocks = Some(b);
}

impl App {
    pub fn begin(&mut self) {
        let mut s = Start::new();
        s.draft = self.new_project();
        s.draft.name.clear();
        self.start = Some(s);
        self.over = None;
    }

    pub fn start_window(&mut self, ui: &mut Ui, all: Rect) {
        let Some(mut s) = self.start.take() else { return };
        let b = brand(ui);
        let art = all.width() > 860.0;
        let split = all.left() + if art { (all.width() * 0.46).min(720.0) } else { 0.0 };
        if art {
            let r = Rect::from_min_max(all.min, pos2(split, all.bottom()));
            ui.painter().rect_filled(r, 0.0, b.hero);
            self.start_art(ui, r, &mut s);
        }
        let room = Rect::from_min_max(pos2(split, all.top()), all.max);
        let wide = (room.width() - 40.0).min(420.0);
        let form = Rect::from_min_max(pos2(room.center().x - wide / 2.0, room.top() + (room.height() * 0.09).clamp(16.0, 80.0)), pos2(room.center().x + wide / 2.0, room.bottom() - 16.0));
        let mut stay = true;
        let shut = Rect::from_min_size(pos2(room.right() - 46.0, room.top() + 10.0), vec2(36.0, 36.0));
        place(ui, "shut", shut, |ui| if icon_button(ui, Icon::Close, "Close the start window", false, true).clicked() { stay = false; });
        if s.step == 0 { stay &= self.start_home(ui, form, &mut s); } else if s.step == LOGO { stay &= self.start_logo(ui, form, &mut s); } else { stay &= self.start_steps(ui, form, &mut s); }
        if stay && ui.input(|i| i.key_pressed(egui::Key::Escape)) && self.over.is_none() { if s.step == LOGO { s.step = 0; } else if s.step > 0 { s.step -= 1; } else { stay = false; } }
        // A file that was opened meanwhile has closed it.
        if stay { self.start = Some(s); }
    }

    fn start_home(&mut self, ui: &mut Ui, form: Rect, s: &mut Start) -> bool {
        let b = brand(ui);
        let mut stay = true;
        let foot = Rect::from_min_max(pos2(form.left(), form.bottom() - 34.0), form.max);
        // In the middle of the height there is, or a little above it, where the eye looks for it.
        let room = foot.top() - 8.0 - form.top();
        let top = form.top() + ((room - s.tall) * 0.42).max(0.0);
        place(ui, "start", Rect::from_min_max(pos2(form.left(), top), pos2(form.right(), foot.top() - 8.0)), |ui| crate::app::scroll(ui, "start", |ui| {
            let begins = ui.cursor().top();
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.label(RichText::new("Gutenberg").font(bold(40.0)).color(b.ink));
            ui.label(RichText::new("What do you want to make?").font(text(16.0)).color(b.quiet));
            ui.add_space(22.0);
            ui.spacing_mut().item_spacing.y = 10.0;
            let pictures = s.pictures(&self.guide);
            if way(ui, &pictures.family, "Font family", "Draw the Regular, get every weight. Three short questions, and you can start.") { s.step = 1; }
            if way(ui, &pictures.logo, "Letter or logotype", "One drawing, with patterns and shapes that cut and cross. Saved as SVG, PDF or PNG.") { s.step = LOGO; }
            ui.add_space(14.0);
            group_name(ui, "Or open");
            ui.spacing_mut().item_spacing.y = 2.0;
            if list_row(ui, Icon::Folder, "A project, a drawing or a photo", false, None).on_hover_text("A Gutenberg project, a Sketch, SVG or PDF drawing, or a photo of letters.").clicked() { platform::open(self.files.0.clone(), ui.ctx().clone()); }
            if list_row(ui, Icon::Search, "The sample, to look around", false, None).on_hover_text("A finished alphabet to try everything on.").clicked() { self.sample(); stay = false; }
            for path in self.settings.recent.clone() {
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                if list_row(ui, Icon::Page, &name, false, None).on_hover_text(path.display().to_string()).clicked() { self.read_again(&path); }
            }
            let tall = ui.cursor().top() - begins;
            if (tall - s.tall).abs() > 1.0 { s.tall = tall; ui.ctx().request_repaint(); }
        }));
        place(ui, "start foot", foot, |ui| ui.horizontal(|ui| {
            if icon_word(ui, Icon::Settings, if self.news() { "Settings: a newer Gutenberg is out" } else { "Settings" }, false, true) { self.over = Some(Over::Settings(Pane::General)); }
        }));
        ui.painter().text(foot.right_center(), Align2::RIGHT_CENTER, env!("CARGO_PKG_VERSION"), text(12.5), b.quiet);
        stay
    }

    fn start_logo(&mut self, ui: &mut Ui, form: Rect, s: &mut Start) -> bool {
        let b = brand(ui);
        let mut stay = true;
        let own = self.own_font().is_some();
        let name = if self.project.mark { "Your font".to_string() } else { self.project.name.clone() };
        let foot = Rect::from_min_max(pos2(form.left(), form.bottom() - 40.0), form.max);
        let l = &mut s.logo;
        place(ui, "logo", Rect::from_min_max(form.min, pos2(form.right(), foot.top() - 8.0)), |ui| crate::app::scroll(ui, "logo", |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.add(egui::Label::new(RichText::new("A letter or a logotype").font(bold(26.0)).color(b.ink)).wrap());
            ui.add(egui::Label::new(RichText::new("How do you want to begin?").font(text(14.0)).color(b.quiet)).wrap());
            ui.add_space(14.0);
            ui.spacing_mut().item_spacing.y = 10.0;
            for (from, icon, name, words) in [
                (From::Letters, Icon::Letters, "From letters", "Write one or a few. Each becomes a shape to change."),
                (From::Draw, Icon::Pen, "Draw here", "Start on an empty page with the pen, boxes and ovals."),
                (From::File, Icon::Folder, "Bring a drawing", "From Sketch, an SVG or a PDF, or a photo of a sketch."),
            ] { if card(ui, icon, name, words, l.from == from) { l.from = from; } }
            if l.from == From::Letters {
                ui.add_space(4.0);
                field(ui, "Letters", &mut l.words, "G, or a whole name");
                fader(ui, "Weight", &format!("{:.0}", l.weight), &mut l.weight, 200.0..=900.0, 700.0, 34.0);
                l.weight = l.weight.round();
                if own { heading(ui, "Whose letters?"); choice(ui, &mut l.own, &[(true, &name), (false, "Inter")]); }
            }
        }));
        let (mut back, mut on) = (false, false);
        place(ui, "logo foot", foot, |ui| ui.horizontal(|ui| {
            back = button(ui, "Back", true).clicked();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| on = primary(ui, if l.from == From::File { "Choose the drawing" } else { "Start drawing" }, l.from != From::Letters || !l.words.trim().is_empty()).clicked());
        }));
        if back { s.step = 0; }
        if on {
            let l = &s.logo;
            self.make_mark("", if l.from == From::Letters { &l.words } else { "" }, l.weight, l.own);
            if l.from == From::File { platform::open(self.files.0.clone(), ui.ctx().clone()); }
            stay = false;
        }
        stay
    }

    fn start_steps(&mut self, ui: &mut Ui, form: Rect, s: &mut Start) -> bool {
        let b = brand(ui);
        let mut stay = true;
        // How far along, and what comes next.
        let gap = 6.0;
        let w = (form.width() - gap * 2.0) / 3.0;
        for i in 0..3 { ui.painter().rect_filled(Rect::from_min_size(form.min + vec2(i as f32 * (w + gap), 0.0), vec2(w, 4.0)), 2.0, if i < s.step { b.red } else { b.tile_hover }); }
        let foot = Rect::from_min_max(pos2(form.left(), form.bottom() - 40.0), form.max);
        let (title, under) = [("How do you want to begin?", "Either way you only make the Regular. The weights come from it."), ("What is it called?", "You can change all of this later."), ("How many weights?", "One is a family too. Add more whenever you like: nothing has to be drawn again.")][s.step - 1];
        place(ui, "steps", Rect::from_min_max(form.min + vec2(0.0, 22.0), pos2(form.right(), foot.top() - 8.0)), |ui| crate::app::scroll(ui, &format!("step {}", s.step), |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.add(egui::Label::new(RichText::new(title).font(bold(26.0)).color(b.ink)).wrap());
            ui.add(egui::Label::new(RichText::new(under).font(text(14.0)).color(b.quiet)).wrap());
            ui.add_space(14.0);
            ui.spacing_mut().item_spacing.y = 10.0;
            match s.step {
                1 => for (kind, icon, name, words) in [
                    (Begin::Draw, Icon::Pen, "Draw here", "Start on an empty page with the pen, boxes and ovals."),
                    (Begin::File, Icon::Folder, "Bring a drawing", "From Sketch, an SVG or a PDF. A saved Sketch file is read again each time."),
                    (Begin::Blocks, Icon::Blocks, "Start from blocks", "Square letters made from numbers, ready to use and to change."),
                ] { if card(ui, icon, name, words, s.begin == kind) { s.begin = kind; } },
                2 => {
                    field(ui, "Name", &mut s.draft.name, "Untitled");
                    field(ui, "Designer", &mut s.draft.designer, "Your name");
                    heading(ui, "Which letters?");
                    wanted_choice(ui, &mut s.draft.wanted);
                }
                _ => {
                    weight_picker(ui, &mut s.draft.weights);
                    heading(ui, "Widths");
                    choice(ui, &mut s.draft.widths, &[(false, "One width"), (true, "Narrow and wide too")]);
                }
            }
        }));
        let (mut back, mut on) = (false, false);
        place(ui, "steps foot", foot, |ui| ui.horizontal(|ui| {
            back = button(ui, "Back", true).clicked();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                on = primary(ui, if s.step < 3 { "Next" } else if s.begin == Begin::File { "Choose the drawing" } else { "Start drawing" }, true).clicked();
            });
        }));
        if back { s.step -= 1; }
        if on && s.step < 3 { s.step += 1; } else if on {
            self.make(s.draft.clone(), s.begin);
            if s.begin == Begin::File { platform::open(self.files.0.clone(), ui.ctx().clone()); }
            stay = false;
        }
        stay
    }

    /// Puts a new family in the place of the one that is open. Undo brings that one back.
    pub fn make(&mut self, mut p: Project, begin: Begin) {
        if p.name.trim().is_empty() { p.name = "Untitled".into(); }
        if self.settings.designer.is_empty() { self.settings.designer = p.designer.clone(); }
        if begin == Begin::Blocks { blocks(&mut p); }
        self.letter = if p.wanted == Wanted::Capitals { 'H' } else { 'n' };
        self.project = p;
        self.fresh();
        self.go(if begin == Begin::Draw { crate::app::Tab::Draw } else { crate::app::Tab::Letters });
    }

    /// Beside the questions, what the answers mean.
    fn start_art(&self, ui: &mut Ui, r: Rect, s: &mut Start) {
        let b = brand(ui);
        let f = &self.guide;
        let inner = r.shrink2(vec2(r.width() * 0.1, r.height() * 0.1));
        match s.step {
            0 => {
                // The name, a letter in each tile, as they come out of here: in many weights, with their points, in
                // patterns. The first gets bolder as the pointer goes across.
                let (across, down, gap) = (3.0, 4.0, 10.0);
                let page = r.shrink(16.0);
                let one = vec2((page.width() - gap * (across - 1.0)) / across, (page.height() - gap * (down - 1.0)) / down);
                let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(page.min + vec2(x * (one.x + gap), y * (one.y + gap)), vec2(one.x * w + gap * (w - 1.0), one.y * h + gap * (h - 1.0)));
                let paint = ui.painter().clone();
                let tile = |t: Rect, fill: Color32| { paint.rect_filled(t, FLOAT, fill); };
                let shape = |c: char, w: f64| f.glyphs.get(&c).map(|g| outline::path(&g.at(w).outline)).unwrap_or_default();
                let pictures = s.pictures(f);

                let weight = ui.input(|i| i.pointer.hover_pos()).filter(|p| r.contains(*p)).map_or(900.0, |p| 200.0 + 700.0 * ((p.x - page.left()) / page.width()).clamp(0.0, 1.0) as f64);
                let t = at(0.0, 0.0, 2.0, 2.0);
                tile(t, b.solid_red);
                centred(ui, &shape('G', (weight / 20.0).round() * 20.0), t, 0.66, Color32::WHITE);
                // All in one size, so they read as one word.
                let put = |x: f32, y: f32, dark: bool, path: &BezPath| {
                    let t = at(x, y, 1.0, 1.0);
                    tile(t, if dark { b.ink } else { b.card });
                    centred(ui, path, t, 0.62 * path.bounding_box().height() / f.metrics.cap, if dark { b.on_ink } else { b.ink });
                    t
                };
                put(2.0, 0.0, false, &pictures.u);
                put(2.0, 1.0, false, &shape('t', 200.0));
                put(0.0, 2.0, true, &pictures.e);
                let t = put(1.0, 2.0, false, &BezPath::new());
                drawn(ui, f, t.shrink2(vec2(t.width() * 0.12, t.height() * 0.21)), &b);
                put(2.0, 2.0, false, &shape('b', 900.0));
                put(0.0, 3.0, false, &pictures.other_e);
                put(1.0, 3.0, false, &pictures.r);
                put(2.0, 3.0, true, &shape('g', 300.0));
            }
            1 if s.begin == Begin::Blocks => {
                if s.blocks.is_none() { let mut p = Project::default(); blocks(&mut p); s.blocks = Family::build(&p); }
                if let Some(f) = &s.blocks { rows(ui, inner, &["BLOCK", "abcde", "12345"], |ui, w, i| line(ui, f, w, [900.0, 400.0, 700.0][i], 0.0, b.ink)); }
            }
            1 if s.begin == Begin::File => {
                // An artboard with letters in rows, as they are drawn elsewhere.
                let t = Rect::from_center_size(inner.center(), vec2(inner.width(), inner.width() * 0.78));
                let tab = Rect::from_min_size(t.min - vec2(0.0, 24.0), vec2(t.width(), 20.0));
                ui.painter().text(tab.left_center(), Align2::LEFT_CENTER, "Regular.sketch", semi(12.0), b.quiet);
                floating(ui.painter(), t, &b);
                rows(ui, t.shrink(t.width() * 0.08), &["ABCDEFG", "abcdefg", "1234567"], |ui, w, _| line(ui, f, w, 400.0, 0.0, b.ink));
            }
            LOGO if s.logo.from == From::Letters => {
                let own = self.own_font().filter(|_| s.logo.own).unwrap_or(f);
                let words = if s.logo.words.trim().is_empty() { "G" } else { s.logo.words.trim() };
                let t = Rect::from_center_size(inner.center(), vec2(inner.width(), inner.height().min(inner.width())));
                place(ui, "logo art", t, |ui| line(ui, own, words, s.logo.weight, 1.0, b.ink));
            }
            LOGO if s.logo.from == From::File => { place(ui, "logo art", Rect::from_center_size(inner.center(), vec2(inner.width(), inner.width() * 0.6)), |ui| line(ui, f, "SVG", 800.0, 1.0, b.ink)); }
            1 | LOGO => drawn(ui, f, inner, &b),
            2 => {
                let name = if s.draft.name.trim().is_empty() { "Untitled" } else { s.draft.name.trim() };
                let set = match s.draft.wanted { Wanted::Capitals => ["ABCDEFGHIJ", "KLMNOPQR", "STUVWXYZ", "0123456789"], Wanted::Basic => ["ABCDEFGHIJ", "abcdefghijkl", "mnopqrstuv", "0123456789"], Wanted::Accents => ["ABCDEFGHIJ", "abcdefghijkl", "ãçéíõúàê", "0123456789"] };
                let head = Rect::from_min_size(inner.min, vec2(inner.width(), inner.height() * 0.3));
                place(ui, "name", head, |ui| line(ui, f, name, 700.0, 0.0, b.ink));
                rows(ui, Rect::from_min_max(pos2(inner.left(), head.bottom() + 20.0), inner.max), &set, |ui, w, _| line(ui, f, w, 400.0, 0.0, b.ink.gamma_multiply(0.55)));
            }
            _ => {
                let name: String = Some(s.draft.name.trim()).filter(|n| !n.is_empty() && n.chars().any(|c| f.glyphs.contains_key(&c))).unwrap_or("Hamburgo").chars().take(12).collect();
                let n = s.draft.weights.len() as f32;
                let h = (inner.height() / n).min(150.0);
                let top = inner.center().y - h * n / 2.0;
                for (i, w) in s.draft.weights.iter().enumerate() {
                    let t = Rect::from_min_size(pos2(inner.left(), top + i as f32 * h), vec2(inner.width(), h));
                    ui.painter().text(t.left_top() + vec2(0.0, 10.0), Align2::LEFT_CENTER, crate::app::weight_name(*w as f64), semi(12.0), b.quiet);
                    place(ui, &format!("weight {i}"), Rect::from_min_max(t.min + vec2(0.0, 20.0), t.max - vec2(0.0, 4.0)), |ui| line(ui, f, &name, *w as f64, 0.0, b.ink));
                }
            }
        }
    }
}

fn rows(ui: &mut Ui, r: Rect, words: &[&str], put: impl Fn(&mut Ui, &str, usize)) {
    let h = r.height() / words.len() as f32;
    for (i, w) in words.iter().enumerate() { place(ui, &format!("row {i}"), Rect::from_min_size(r.min + vec2(0.0, i as f32 * h), vec2(r.width(), h)).shrink2(vec2(0.0, h * 0.08)), |ui| put(ui, w, i)); }
}

/// A shape in the middle of a tile by its own ink, as tall as this share of it.
fn centred(ui: &Ui, path: &BezPath, t: Rect, share: f64, ink: Color32) {
    let bx = path.bounding_box();
    if bx.width() <= 0.0 || bx.height() <= 0.0 { return; }
    let k = (t.height() as f64 * share / bx.height()).min(t.width() as f64 * 0.8 / bx.width());
    let to = Affine::translate((t.width() as f64 / 2.0, t.height() as f64 / 2.0)) * Affine::new([k, 0.0, 0.0, -k, 0.0, 0.0]) * Affine::translate(-bx.center().to_vec2());
    draw::fill(ui.painter(), t, &(to * path), ink);
}

/// One of the two things to make here: what comes of it, its name, and what it means. Red under the pointer.
fn way(ui: &mut Ui, picture: &BezPath, title: &str, under: &str) -> bool {
    let b = brand(ui);
    let side = 60.0;
    let g = ui.painter().layout(under.into(), text(13.0), b.quiet, ui.available_width() - side - 72.0);
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), (g.size().y + 46.0).max(side + 28.0)), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
    let hot = resp.hovered() || resp.has_focus();
    ui.painter().rect(r, FLOAT, b.card, Stroke::new(if hot { 2.0 } else { 1.0 }, if hot { b.red } else { b.tile_hover }), StrokeKind::Inside);
    let t = Rect::from_min_size(pos2(r.left() + 14.0, r.center().y - side / 2.0), vec2(side, side));
    ui.painter().rect_filled(t, ROUND, if hot { b.solid_red } else { b.tile });
    centred(ui, picture, t, 0.6, if hot { Color32::WHITE } else { b.ink });
    let top = r.center().y - (g.size().y + 22.0) / 2.0;
    ui.painter().text(pos2(t.right() + 16.0, top + 9.0), Align2::LEFT_CENTER, title, semi(16.0), b.ink);
    ui.painter().galley(pos2(t.right() + 16.0, top + 22.0), g, b.quiet);
    draw::icon(ui.painter(), pos2(r.right() - 22.0, r.center().y), 18.0, Icon::Right, if hot { b.red } else { b.quiet });
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// One letter in the middle of a tile.
pub fn letter(ui: &Ui, f: &Family, c: char, weight: f64, t: Rect, share: f32, ink: Color32) {
    let Some(g) = f.glyphs.get(&c).or_else(|| f.glyphs.get(&names::base(c))) else { return };
    let s = g.at(weight);
    let size = (t.height() * share).min(t.width() * 0.86 * 1000.0 / s.advance as f32);
    let to = draw::to_screen(vec2((t.width() - s.advance as f32 * size / 1000.0) / 2.0, t.height() * 0.5 + size * 0.3), size);
    draw::fill(ui.painter(), t, &(to * outline::path(&s.outline)), ink);
}

/// An n with its points, as it looks while it is being drawn.
fn drawn(ui: &Ui, f: &Family, r: Rect, b: &Brand) {
    let Some(g) = f.glyphs.get(&'n') else { return };
    let path = outline::path(&g.masters[1].outline);
    let bx = path.bounding_box();
    let k = (r.width() as f64 / bx.width()).min(r.height() as f64 / bx.height()) * 0.8;
    let to = Affine::translate((r.width() as f64 / 2.0, r.height() as f64 / 2.0)) * Affine::new([k, 0.0, 0.0, -k, 0.0, 0.0]) * Affine::translate(-bx.center().to_vec2());
    let at = |p: gutenberg_core::kurbo::Point| { let q = to * p; r.min + vec2(q.x as f32, q.y as f32) };
    let p = ui.painter();
    for y in [0.0, f.metrics.x_height] { p.hline(r.x_range(), at(gutenberg_core::kurbo::Point::new(0.0, y)).y, Stroke::new(1.0, b.ink.gamma_multiply(0.2))); }
    draw::fill(p, r, &(to * path), b.ink.gamma_multiply(0.12));
    for c in &g.masters[1].outline {
        for i in 0..c.len() {
            let s = c.seg(i);
            if c.is_line(i) { p.line_segment([at(s.p0), at(s.p3)], Stroke::new(2.0, b.ink)); } else {
                p.add(egui::epaint::CubicBezierShape::from_points_stroke([at(s.p0), at(s.p1), at(s.p2), at(s.p3)], false, Color32::TRANSPARENT, Stroke::new(2.0, b.ink)));
                for (a, h) in [(s.p0, s.p1), (s.p3, s.p2)] { p.line_segment([at(a), at(h)], Stroke::new(1.0, b.red)); p.circle(at(h), 3.5, b.card, Stroke::new(1.5, b.red)); }
            }
        }
        for n in &c.nodes { p.rect(Rect::from_center_size(at(n.p), vec2(9.0, 9.0)), 1.0, b.card, Stroke::new(1.5, b.ink), StrokeKind::Middle); }
    }
}

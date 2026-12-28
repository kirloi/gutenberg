//! The first window: begin a family in three steps, open one, or look around.

use crate::app::{line, App};
use crate::draw::{self, Icon};
use crate::parts::*;
use crate::platform;
use crate::settings::{wanted_choice, Over, Pane};
use crate::theme::{bold, brand, semi, text, Brand, FLOAT};
use crate::window::place;
use egui::{pos2, vec2, Align2, Color32, Rect, RichText, Stroke, StrokeKind, Ui};
use gutenberg_core::kurbo::{Affine, Shape as _};
use gutenberg_core::{names, outline, Blocks, Family, Project, Wanted, WEIGHTS};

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
}

impl Start { pub fn new() -> Start { Start { step: 0, draft: Project::default(), begin: Begin::Draw, logo: Logo { from: From::Letters, words: String::new(), weight: 700.0, own: true }, blocks: None } } }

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
        place(ui, "start", Rect::from_min_max(form.min, pos2(form.right(), foot.top() - 8.0)), |ui| crate::app::scroll(ui, "start", |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.label(RichText::new("Gutenberg").font(bold(38.0)).color(b.ink));
            ui.label(RichText::new("What do you want to make?").font(text(15.0)).color(b.quiet));
            ui.add_space(20.0);
            ui.spacing_mut().item_spacing.y = 10.0;
            if card(ui, Icon::Letters, "Font family", "Draw the Regular, get every weight. Three short questions, and you can start.", false) { s.step = 1; }
            if card(ui, Icon::Star, "Letter or logotype", "One drawing on its own, with shapes that cut and cross, and patterns. Saved as SVG, PDF or PNG.", false) { s.step = LOGO; }
            ui.add_space(4.0);
            if card(ui, Icon::Folder, "Open", "A Gutenberg project, a Sketch, SVG or PDF drawing, or a photo of letters.", false) { platform::open(self.files.0.clone(), ui.ctx().clone()); }
            if card(ui, Icon::Search, "Look around the sample", "A finished alphabet to try everything on.", false) { self.sample(); stay = false; }
            if !self.settings.recent.is_empty() {
                ui.add_space(4.0);
                group_name(ui, "Opened lately");
                ui.spacing_mut().item_spacing.y = 2.0;
                for path in self.settings.recent.clone() {
                    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    if list_row(ui, Icon::Page, &name, false, None).on_hover_text(path.display().to_string()).clicked() { self.read_again(&path); }
                }
            }
        }));
        place(ui, "start foot", foot, |ui| ui.horizontal(|ui| {
            if icon_word(ui, Icon::Settings, if self.news() { "Settings: a newer Gutenberg is out" } else { "Settings" }, false, true) { self.over = Some(Over::Settings(Pane::General)); }
        }));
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
                // A case of type, in every weight there is.
                let (across, down) = (4, 5);
                let gap = 10.0;
                let side = ((inner.width() - gap * (across - 1) as f32) / across as f32).min((inner.height() - gap * (down - 1) as f32) / down as f32);
                let from = inner.center() - vec2(side * across as f32 + gap * (across - 1) as f32, side * down as f32 + gap * (down - 1) as f32) / 2.0;
                for (i, c) in "Gutenbergaq&RfkSy7gQ".chars().take(across * down).enumerate() {
                    let t = Rect::from_min_size(from + vec2((i % across) as f32, (i / across) as f32) * (side + gap), vec2(side, side));
                    let red = i == 0;
                    ui.painter().rect_filled(t, FLOAT, if red { b.solid_red } else if i % 7 == 3 { b.ink } else { b.card });
                    let ink = if red { Color32::WHITE } else if i % 7 == 3 { b.on_ink } else { b.ink };
                    letter(ui, f, c, WEIGHTS[(i * 3 + 7) % 8].1 as f64, t, 0.62, ink);
                }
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

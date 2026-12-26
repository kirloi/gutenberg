use crate::draw::{self, Icon};
use crate::edit::Editor;
use crate::kern::Space;
use crate::platform::{self, Picked};
use crate::theme::{self, bold, brand, text};
use gutenberg_core::kurbo::{Affine, BezPath, Point, Rect as KRect, Shape as _};
use gutenberg_core::{font, names, outline, sheet, sketch, Drawing, Drawings, Family, Project, WEIGHTS};
use egui::{pos2, vec2, Color32, Ui};
use std::sync::mpsc::{channel, Receiver, Sender};

/// The five things there are to do, in the order a font is made.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tab { Letters, Draw, Kern, Family, Export }

impl Tab {
    pub const ALL: [Tab; 5] = [Tab::Letters, Tab::Draw, Tab::Kern, Tab::Family, Tab::Export];
    pub fn title(self) -> &'static str { ["Letters", "Draw", "Kerning", "Family", "Export"][self as usize] }
    pub fn icon(self) -> Icon { [Icon::Letters, Icon::Points, Icon::Kern, Icon::Weight, Icon::Export][self as usize] }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Shape { Box, Oval }

/// How wide the narrow and the wide family are, beside the one that is set.
pub const NARROW: f64 = 0.74;
pub const WIDE: f64 = 1.32;

#[derive(Clone, Copy, PartialEq)]
pub enum What { One, All }
#[derive(Clone, Copy, PartialEq)]
pub enum Format { Ttf, Woff2 }

pub struct App {
    pub project: Project,
    pub family: Option<Family>,
    pub built: Project,
    pub tab: Tab,
    pub weight: f64,
    pub words: String,
    pub letter: char,
    pub editor: Option<Editor>,
    pub space: Space,
    /// Kern only the pair as written, and not its accents too.
    pub only: bool,
    /// Kerning shown in all eight weights at once.
    pub all_weights: bool,
    /// In the kerning tab: the spacing of single letters in place of pairs.
    pub sides: bool,
    pub new_pair: String,
    /// The layer in hand, from the bottom; none is the drawing itself.
    pub layer: Option<usize>,
    /// A shape about to be drawn, and where it was begun.
    pub tool: Option<Shape>,
    pub begun: Option<(Point, Point)>,
    /// Letters to put a layer on.
    pub put_on: String,
    /// The family in three widths, on the stage and in what is exported.
    pub widths: bool,
    pub others: Option<(Project, [Family; 2])>,
    /// Shapes from a PDF or an SVG that don't say which letters they are, and what was typed for them.
    pub loose: Vec<BezPath>,
    pub loose_names: String,
    pub what: What,
    pub format: Format,
    /// Where the drawing came from, and when it was last read.
    pub source: Option<(std::path::PathBuf, std::time::SystemTime)>,
    pub source_name: String,
    pub notes: Vec<String>,
    pub message: Option<String>,
    pub past: Vec<Project>,
    pub future: Vec<Project>,
    pub settled: Project,
    pub files: (Sender<Result<Picked, String>>, Receiver<Result<Picked, String>>),
    pub saved: (Sender<Result<String, String>>, Receiver<Result<String, String>>),
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> App {
        theme::install(&cc.egui_ctx);
        let mut app = App {
            project: Project::default(), family: None, built: Project::default(), tab: Tab::Letters, weight: 400.0, words: "Hamburgo".into(), letter: 'a',
            editor: None, space: Space::new("AVATAR Tejo Vila"), only: false, all_weights: false, sides: false, new_pair: String::new(), layer: None, tool: None, begun: None, put_on: String::new(), widths: false, others: None, loose: vec![], loose_names: String::new(), what: What::One, format: Format::Ttf, source: None, source_name: String::new(), notes: vec![], message: None,
            past: vec![], future: vec![], settled: Project::default(), files: channel(), saved: channel(),
        };
        app.sample();
        app.settled = app.project.clone();
        app
    }

    pub fn sample(&mut self) {
        self.project = Project { name: "Sample Sans".into(), ..Project::default() };
        self.source = None;
        self.take(Picked { name: "sample.sketch".into(), bytes: include_bytes!("../assets/sample.sketch").to_vec(), path: None });
    }

    /// A font from numbers, with nothing drawn yet.
    pub fn start_blocks(&mut self) {
        let b = gutenberg_core::Blocks::default();
        self.project = Project { name: "Blocks".into(), mono: Some(b.width + b.slit), blocks: Some(b), designer: self.project.designer.clone(), ..Project::default() };
        self.fresh();
    }

    pub fn start_empty(&mut self) {
        self.project = Project { designer: self.project.designer.clone(), ..Project::default() };
        self.fresh();
        self.letter = 'n';
        self.tab = Tab::Draw;
    }

    fn fresh(&mut self) { self.editor = None; self.layer = None; self.tool = None; self.weight = 400.0; self.loose.clear(); self.notes.clear(); self.source = None; self.source_name = String::new(); }

    pub fn is_sample(&self) -> bool { self.source_name == "sample.sketch" }

    /// Anything dropped or chosen: a drawing, or a saved project.
    fn take(&mut self, f: Picked) {
        let (stem, kind) = f.name.rsplit_once('.').map(|(a, b)| (a.to_string(), b.to_lowercase())).unwrap_or((f.name.clone(), String::new()));
        let again = self.source_name == f.name;
        let result = match kind.as_str() {
            "sketch" => sketch::read(&f.bytes).map(|d| {
                // A new drawing is a new font; the same file read again keeps every decision.
                if !again && !d.letters.is_empty() {
                    self.project = Project { name: if f.name == "sample.sketch" { "Sample Sans".into() } else { stem }, designer: self.project.designer.clone(), ..Project::default() };
                    self.editor = None; self.layer = None; self.weight = 400.0;
                }
                self.bring(d, &f);
            }),
            "svg" | "pdf" => (if kind == "svg" { sheet::read_svg(&f.bytes) } else { sheet::read_pdf(f.bytes.clone()) }).map(|mut d| {
                // These come in pieces, so they add to the font that is open, unless that is only the sample.
                if self.is_sample() { self.project = Project { name: stem.clone(), ..Project::default() }; self.editor = None; self.layer = None; self.weight = 400.0; }
                // A.svg is an A.
                if let (Some(ch), true) = (names::to_char(&stem), d.letters.is_empty()) {
                    let path = d.loose.drain(..).flat_map(|p| p.elements().to_vec()).collect();
                    d.letters.push(Drawing { ch, path, board: None });
                }
                self.bring(d, &f);
            }),
            "gutenberg" | "burin" => Project::open(&String::from_utf8_lossy(&f.bytes)).map(|p| { self.project = p; self.editor = None; self.layer = None; self.weight = 400.0; self.loose.clear(); self.notes.clear(); self.source = None; self.source_name = f.name.clone(); }),
            _ => Err(format!("{} isn’t a Sketch, SVG, PDF or Gutenberg file.", f.name)),
        };
        if let Err(e) = result { self.message = Some(e); }
    }

    fn bring(&mut self, d: Drawings, f: &Picked) {
        let again = self.source_name == f.name;
        let lost = self.project.take(&d);
        self.notes = d.notes;
        if !lost.is_empty() { self.notes.push(format!("Changed in the drawing, so the points you moved here gave way to it: {}.", sketch::join(&lost))); }
        // The same sheet again, with as many shapes: they are still the same letters.
        let same = again && !self.loose_names.is_empty() && self.loose.is_empty() && self.loose_names.chars().count() == d.loose.len();
        if !same { self.loose_names = names::guess(d.loose.len()); }
        self.loose = d.loose;
        if same { self.name_loose(); }
        if !self.loose.is_empty() { self.tab = Tab::Letters; }
        self.source_name = f.name.clone();
        self.source = f.path.as_ref().and_then(|p| Some((p.clone(), std::fs::metadata(p).ok()?.modified().ok()?)));
    }

    /// Gives the unnamed shapes the letters typed for them. A space leaves one out.
    pub fn name_loose(&mut self) {
        let letters = self.loose_names.chars().zip(std::mem::take(&mut self.loose)).filter(|(c, _)| *c != ' ').map(|(ch, path)| Drawing { ch, path, board: None }).collect();
        self.project.take(&Drawings { letters, ..Default::default() });
    }

    fn upkeep(&mut self, ctx: &egui::Context) {
        while let Ok(f) = self.files.1.try_recv() { match f { Ok(f) => self.take(f), Err(e) => self.message = Some(e) } }
        while let Ok(r) = self.saved.1.try_recv() { self.message = Some(r.unwrap_or_else(|e| format!("It wasn’t saved: {e}"))); }
        for d in ctx.input(|i| i.raw.dropped_files.clone()) {
            platform::dropped(d, self.files.0.clone(), ctx.clone());
        }
        // Saved again in Sketch? Then read it again.
        #[cfg(not(target_arch = "wasm32"))]
        if let Some((path, seen)) = self.source.clone() {
            if let Some(now) = std::fs::metadata(&path).ok().and_then(|m| m.modified().ok()).filter(|t| *t != seen) {
                self.source = Some((path.clone(), now));
                // Halfway through a save the file can't be read yet; the next look will find it.
                if let Ok(f) = platform::read(&path) { if whole_file(&f) { self.take(f); } else { self.source = Some((path, seen)); } }
            }
            ctx.request_repaint_after(std::time::Duration::from_secs(1));
        }
        let (undo, redo) = ctx.input_mut(|i| {
            use egui::{Key, Modifiers};
            let redo = i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || i.consume_key(Modifiers::COMMAND, Key::Y);
            (i.consume_key(Modifiers::COMMAND, Key::Z), redo)
        });
        if undo { self.undo(); }
        if redo { self.redo(); }
        // One step per gesture, not one per pixel of a drag.
        if self.project != self.settled && !ctx.input(|i| i.pointer.any_down()) {
            self.past.push(std::mem::replace(&mut self.settled, self.project.clone()));
            if self.past.len() > 100 { self.past.remove(0); }
            self.future.clear();
        }
        if let (Some(f), true) = (&mut self.family, self.project.kerning != self.built.kerning) {
            // Kerning moves letters and changes none of them.
            f.kerning = self.project.kerning.clone();
            self.built.kerning = f.kerning.clone();
        }
        if self.family.is_none() || self.project != self.built {
            self.family = Family::rebuild(&self.project, self.family.as_ref().map(|f| (&self.built, f)));
            self.built = self.project.clone();
            if let Some(f) = &self.family {
                if !f.glyphs.contains_key(&self.letter) && self.tab != Tab::Draw { self.letter = *f.glyphs.keys().find(|c| !c.is_whitespace()).unwrap_or(&' '); }
            }
        }
    }

    pub fn undo(&mut self) { if let Some(p) = self.past.pop() { self.future.push(std::mem::replace(&mut self.project, p)); self.settled = self.project.clone(); } }
    pub fn redo(&mut self) { if let Some(p) = self.future.pop() { self.past.push(std::mem::replace(&mut self.project, p)); self.settled = self.project.clone(); } }

    pub fn files_out(&self) -> Result<Vec<(String, Vec<u8>)>, String> {
        let f = self.family.as_ref().ok_or("There are no letters yet.")?;
        if self.widths {
            // Each width is a family of its own, as type menus expect.
            let mut all = vec![];
            for (name, k) in [("Condensed", NARROW), ("", 1.0), ("Extended", WIDE)] {
                let name = format!("{} {name}", self.project.name).trim().to_string();
                let p = Project { width: self.project.width * k, name: name.clone(), ..self.project.clone() };
                let f = Family::build(&p).ok_or("There are no letters yet.")?;
                all.extend(self.pack(&f, &name)?);
            }
            return Ok(all);
        }
        self.pack(f, &self.project.name)
    }

    fn pack(&self, f: &Family, name: &str) -> Result<Vec<(String, Vec<u8>)>, String> {
        let info = font::Info { name, designer: &self.project.designer };
        let ps = font::file_name(name);
        let ext = if self.format == Format::Ttf { "ttf" } else { "woff2" };
        let pack = |b: Vec<u8>| if self.format == Format::Ttf { Ok(b) } else { font::woff2(&b) };
        match self.what {
            What::One => Ok(vec![(format!("{ps}-Variable.{ext}"), pack(font::variable(f, &info)?)?)]),
            What::All => WEIGHTS.iter().map(|(style, w, _)| Ok((format!("{ps}-{style}.{ext}"), pack(font::fixed(f, &info, *w)?)?))).collect(),
        }
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) { self.upkeep(ctx); }
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) { self.window(ui); }
    fn clear_color(&self, v: &egui::Visuals) -> [f32; 4] { v.window_fill.to_normalized_gamma_f32() }
    #[cfg(target_arch = "wasm32")]
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> { Some(self) }
}

/// Halfway through a save a file can't be read yet.
#[cfg(not(target_arch = "wasm32"))]
fn whole_file(f: &Picked) -> bool {
    match f.name.rsplit_once('.').map(|n| n.1.to_lowercase()).as_deref() {
        Some("sketch") => sketch::read(&f.bytes).is_ok(),
        Some("svg") => sheet::read_svg(&f.bytes).is_ok(),
        Some("pdf") => sheet::read_pdf(f.bytes.clone()).is_ok(),
        _ => false,
    }
}

pub fn percent(v: f64) -> String { format!("{:.0}%", v * 100.0) }
pub fn signed(v: f64) -> String { if v.round() == 0.0 { "0".into() } else { format!("{:+.0}", v).replace('-', "−") } }

pub fn weight_name(w: f64) -> String {
    match WEIGHTS.iter().find(|k| k.1 as f64 == w) {
        Some(k) => match k.0 { "ExtraLight" => "Extra Light", "SemiBold" => "Semi Bold", "ExtraBold" => "Extra Bold", n => n }.into(),
        None => format!("{w:.0}"),
    }
}

pub fn scroll(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Ui)) {
    egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false]).show(ui, |ui| { add(ui); ui.add_space(8.0); });
}

/// The heroes' large type, with a line under it.
pub fn big(ui: &mut Ui, title: &str, under: &str) {
    let b = brand(ui);
    let r = ui.max_rect();
    let mut size = 34.0;
    let mut g = ui.painter().layout_no_wrap(title.into(), bold(size), b.ink);
    while g.size().x > r.width() && size > 15.0 { size -= 2.0; g = ui.painter().layout_no_wrap(title.into(), bold(size), b.ink); }
    let u = ui.painter().layout(under.into(), text(13.0), b.ink, r.width());
    let y = r.bottom() - u.size().y;
    ui.painter().galley(pos2(r.left(), y - g.size().y + 2.0), g, b.ink);
    ui.painter().galley(pos2(r.left(), y), u, b.ink);
}

/// Words in the font itself, as large as the room allows.
pub fn line(ui: &mut Ui, f: &Family, words: &str, weight: f64, align: f64, ink: Color32) {
    let r = ui.max_rect();
    // As wide at every weight as the widest of them, so that the size holds still while the weight changes.
    let letters: Vec<(char, &gutenberg_core::Glyph)> = words.chars().filter_map(|c| Some((c, f.glyphs.get(&c)?))).collect();
    let after = |i: usize| letters.get(i + 1).map_or(0.0, |n| f.kern(letters[i].0, n.0, weight));
    let width = |w: f64| (0..letters.len()).map(|i| letters[i].1.at(w).advance + after(i)).sum::<f64>();
    let mut path = BezPath::new();
    let mut x = 0.0;
    for (i, (_, g)) in letters.iter().enumerate() {
        let s = g.at(weight);
        path.extend((Affine::translate((x, 0.0)) * outline::path(&s.outline)).elements().iter().copied());
        x += s.advance + after(i);
    }
    if x <= 0.0 { return; }
    let m = &f.metrics;
    let ink_box: KRect = path.bounding_box();
    let (up, down) = (ink_box.y1.max(m.cap), (-ink_box.y0).max(-m.descender));
    let widest = width(900.0).max(width(200.0)).max(x);
    let size = (r.width() as f64 / widest).min(r.height() as f64 / (up + down)) * 1000.0;
    let k = size / 1000.0;
    let left = if align > 0.5 { (r.width() as f64 - x * k) / 2.0 } else { 0.0 };
    let base = (r.height() as f64 + (up - down) * k) / 2.0;
    draw::fill(ui.painter(), r.expand(12.0), &(draw::to_screen(vec2(left as f32 + 12.0, base as f32 + 12.0), size as f32) * path), ink);
}

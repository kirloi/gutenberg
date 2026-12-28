use crate::draw::{self, Icon};
use crate::edit::Editor;
use crate::kern::Space;
use crate::platform::{self, Picked};
use crate::settings::{Over, Pane, Settings};
use crate::start::Start;
use crate::theme;
use crate::tools::{Path, Tool};
use gutenberg_core::kurbo::{Affine, BezPath, Point, Rect as KRect, Shape as _};
use gutenberg_core::effect::KINDS;
use gutenberg_core::family::clean_weights;
use gutenberg_core::{font, names, outline, sheet, sketch, Drawing, Drawings, Family, Kind, Project, WEIGHTS};
use egui::{vec2, Color32, Ui};
use std::sync::mpsc::{channel, Receiver, Sender};

/// The five things there are to do, in the order a font is made.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tab { Letters, Draw, Kern, Family, Test, Export }

impl Tab {
    pub const ALL: [Tab; 6] = [Tab::Letters, Tab::Draw, Tab::Kern, Tab::Family, Tab::Test, Tab::Export];
    /// What there is to do for a logotype.
    pub const MARK: [Tab; 2] = [Tab::Draw, Tab::Export];
    pub fn title(self) -> &'static str { ["Letters", "Draw", "Kerning", "Family", "Test", "Export"][self as usize] }
    pub fn icon(self) -> Icon { [Icon::Letters, Icon::Points, Icon::Kern, Icon::Weight, Icon::Page, Icon::Export][self as usize] }
}

/// Which letters the Letters page shows.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Show { All, Group(usize), ToDraw }

/// How wide the narrow and the wide family are, beside the one that is set.
pub const NARROW: f64 = 0.74;
pub const WIDE: f64 = 1.32;

#[derive(Clone, Copy, PartialEq)]
pub enum What { One, All }
#[derive(Clone, Copy, PartialEq)]
pub enum Format { Ttf, Woff2 }

pub struct App {
    pub settings: Settings,
    /// Open while assistants may work in this window, and where word of it is left when that isn't the usual place.
    #[cfg(not(target_arch = "wasm32"))]
    pub door: Option<crate::mcp::Door>,
    #[cfg(not(target_arch = "wasm32"))]
    pub word: Option<std::path::PathBuf>,
    #[cfg(not(target_arch = "wasm32"))]
    pub updates: crate::update::Updates,
    /// The first window, while it is open.
    pub start: Option<Start>,
    /// A window over the page.
    pub over: Option<Over>,
    /// The sample's letters, to show what goes where and what a choice means.
    pub guide: Family,
    pub show: Show,
    pub find: String,
    /// In the inspector: what goes for every letter, in place of what is in hand.
    /// The italics are looked at, and what they came to with the family of this round.
    pub leaning: bool,
    leant: Option<(u64, Family)>,
    /// Letters to join, as they are written in their field.
    pub join: String,
    /// The photo that is being traced.
    pub photo: Option<crate::tracing::Tracing>,
    pub styling: bool,
    /// Which part of the inspector is open: of what is in hand, of what goes for all of it, and of a letter's own style.
    pub open: [crate::inspect::Part; 3],
    /// Whether a logotype had a layer in hand, to turn the inspector when that changes.
    pub held: Option<bool>,
    pub checking: bool,
    pub checks: crate::checks::Checks,
    /// Goes up with every change to the family.
    pub round: u64,
    /// Whether the Family page was looked at, and a font made.
    pub seen: [bool; 2],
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
    /// The layers in hand, from the bottom up; none of them means the drawing.
    pub chosen: Vec<usize>,
    pub tool: Tool,
    /// A box or an oval being pulled out, a path being drawn, a line being measured.
    pub begun: Option<(Point, Point)>,
    pub pen: Path,
    pub gauge: Option<(Point, Point)>,
    /// What the pencil went over so far.
    pub trace: Vec<Point>,
    /// The letter as a button would make it, while the pointer is on that button.
    pub trial: Option<gutenberg_core::outline::Outline>,
    pub shown_trial: bool,
    /// What a button did last: with the pointer still on it, that isn't shown again.
    pub done: Option<crate::edit::Do>,
    /// How lines are drawn, from the last one that was changed.
    pub nib: Option<gutenberg_core::Line>,
    /// What layers with a thickness cover, for as long as they stay the same.
    pub shapes: std::cell::RefCell<Vec<(gutenberg_core::Layer, gutenberg_core::outline::Outline)>>,
    /// What was copied last, with everything a picture of it on the clipboard can't say.
    pub clip: (String, Vec<gutenberg_core::Layer>),
    /// Letters to put a layer on.
    pub put_on: String,
    /// Whether it then stays one part, or they are copies.
    pub together: bool,
    /// The narrow and the wide family, and what they were made from.
    pub others: Option<(Project, [Family; 2])>,
    /// Shapes from a PDF or an SVG that don't say which letters they are, and what was typed for them.
    pub loose: Vec<BezPath>,
    pub loose_names: String,
    pub test: crate::paper::Test,
    /// How a logotype is saved, and the font its letters come from.
    pub art: crate::logo::Art,
    pub cast: Option<Family>,
    /// Letters to add to it, and how heavy.
    pub more: (String, f64),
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
        #[cfg_attr(target_arch = "wasm32", allow(unused_mut))]
        let mut app = App::with(&cc.egui_ctx, Settings::read(cc.storage));
        #[cfg(not(target_arch = "wasm32"))]
        if app.settings.updates { app.updates.look(&cc.egui_ctx); }
        app
    }

    pub fn with(ctx: &egui::Context, settings: Settings) -> App {
        theme::install(ctx);
        settings.apply(ctx);
        crate::parts::Shut(settings.shut.clone()).put(ctx);
        let mut sample = Project::default();
        sample.take(&sketch::read(SAMPLE).expect("the sample is part of the app"));
        let guide = Family::build(&sample).expect("the sample has letters");
        crate::parts::take_letters(&guide);
        let mut app = App {
            #[cfg(not(target_arch = "wasm32"))]
            door: None,
            #[cfg(not(target_arch = "wasm32"))]
            word: None,
            #[cfg(not(target_arch = "wasm32"))]
            updates: Default::default(),
            start: None, over: None, guide, show: Show::All, find: String::new(), leaning: false, leant: None, join: String::new(), photo: None, styling: false, open: crate::inspect::Part::FIRST, held: None, checking: false, checks: Default::default(), round: 0, seen: [false; 2], pen: Path::default(), gauge: None, trace: vec![], trial: None, shown_trial: false, done: None, nib: None, shapes: Default::default(), clip: Default::default(),
            project: Project::default(), family: None, built: Project::default(), tab: Tab::Letters, weight: 400.0, words: settings.words.clone(), letter: 'a',
            editor: None, space: Space::new("AVATAR Tejo Vila"), only: false, all_weights: false, sides: false, new_pair: String::new(), chosen: vec![], tool: Tool::Select, begun: None, put_on: String::new(), together: true, others: None, loose: vec![], loose_names: String::new(), test: Default::default(), art: Default::default(), cast: None, more: (String::new(), 700.0), what: What::One, format: Format::Ttf, source: None, source_name: String::new(), notes: vec![], message: None,
            past: vec![], future: vec![], settled: Project::default(), files: channel(), saved: channel(), settings,
        };
        app.sample();
        app.settled = app.project.clone();
        if app.settings.start { app.begin(); }
        app
    }

    pub fn sample(&mut self) {
        self.project = Project { name: "Sample Sans".into(), ..Project::default() };
        self.source = None;
        self.take(Picked { name: "sample.sketch".into(), bytes: SAMPLE.to_vec(), path: None });
    }

    /// An empty family, as the settings say a new one should be.
    pub fn new_project(&self) -> Project {
        let s = &self.settings;
        // A family that is only beginning is kerned by itself, until someone does it better.
        Project { designer: s.designer.clone(), weights: clean_weights(&s.weights), wanted: s.wanted, kerning: gutenberg_core::Kerning { auto: true, ..Default::default() }, ..Project::default() }
    }

    /// Nothing of the family before stays in hand.
    pub fn fresh(&mut self) { self.editor = None; self.chosen.clear(); self.take_tool(Tool::Select); self.show = Show::All; self.find.clear(); self.styling = false; self.held = None; self.checking = false; self.seen = [false; 2]; self.weight = 400.0; self.loose.clear(); self.notes.clear(); self.source = None; self.source_name = String::new(); }

    /// Whether a newer version is here or can be fetched.
    pub fn news(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        return self.updates.waiting();
        #[cfg(target_arch = "wasm32")]
        false
    }

    pub fn is_sample(&self) -> bool { self.source_name == "sample.sketch" }

    /// Anything dropped or chosen: a drawing, or a saved project.
    fn take(&mut self, f: Picked) {
        let (stem, kind) = f.name.rsplit_once('.').map(|(a, b)| (a.to_string(), b.to_lowercase())).unwrap_or((f.name.clone(), String::new()));
        let again = self.source_name == f.name;
        let result = match kind.as_str() {
            // Into the logotype that is open, unless something else was asked for in the start window.
            "sketch" | "svg" | "pdf" if self.project.mark && self.start.is_none() => (match kind.as_str() { "sketch" => sketch::read(&f.bytes), "svg" => sheet::read_svg(&f.bytes), _ => sheet::read_pdf(f.bytes.clone()) }).and_then(|d| self.bring_into_mark(d)),
            "sketch" => sketch::read(&f.bytes).map(|d| {
                // A new drawing is a new font; the same file read again keeps every decision.
                if !again && !d.letters.is_empty() {
                    if f.name == "sample.sketch" { self.project = Project { name: "Sample Sans".into(), ..Project::default() }; } else { self.make_room(&stem); }
                    self.fresh();
                }
                self.bring(d, &f);
            }),
            "svg" | "pdf" => (if kind == "svg" { sheet::read_svg(&f.bytes) } else { sheet::read_pdf(f.bytes.clone()) }).map(|mut d| {
                // These come in pieces, so they add to the font that is open, unless that is only the sample.
                if self.is_sample() || self.project.is_blank() || self.project.mark { self.make_room(&stem); self.fresh(); }
                // A.svg is an A.
                if let (Some(ch), true) = (names::to_char(&stem), d.letters.is_empty()) {
                    let path = d.loose.drain(..).flat_map(|p| p.elements().to_vec()).collect();
                    d.letters.push(Drawing { ch, path, board: None });
                }
                self.bring(d, &f);
            }),
            "gutenberg" | "burin" => Project::open(&String::from_utf8_lossy(&f.bytes)).map(|p| { self.project = p; self.fresh(); self.source_name = f.name.clone(); }),
            "jpg" | "jpeg" | "png" => crate::tracing::Tracing::new(&f.name, &f.bytes).map(|t| self.photo = Some(t)),
            "heic" | "heif" | "webp" | "tif" | "tiff" => Err(format!("{} can’t be read here. Save it as a JPG or a PNG and open that.", f.name)),
            _ => Err(format!("{} isn’t a Sketch, SVG, PDF, JPG, PNG or Gutenberg file.", f.name)),
        };
        match result {
            Err(e) => self.message = Some(e),
            Ok(()) => { self.start = None; if let Some(p) = &f.path { self.settings.opened(p); } }
        }
        self.settle_weight();
    }

    /// A drawing goes into the family just begun, with what was decided about it, or else into a new one.
    pub fn make_room(&mut self, name: &str) {
        if !self.project.is_blank() || self.project.mark { self.project = self.new_project(); }
        if matches!(self.project.name.as_str(), "" | "Untitled") { self.project.name = name.into(); }
    }

    /// Opens a file from the list of those opened lately.
    pub fn read_again(&mut self, _path: &std::path::Path) {
        #[cfg(not(target_arch = "wasm32"))]
        { let f = platform::read(_path); if f.is_err() { self.settings.recent.retain(|p| p != _path); } let _ = self.files.0.send(f); }
    }

    /// Puts the italics in the family's place while a page is drawn that shows them, and gives back what was there.
    pub fn lean(&mut self) -> Option<Family> {
        if !self.leaning || !self.project.italic.on { return None; }
        let f = self.family.as_ref()?;
        if self.leant.as_ref().is_none_or(|l| l.0 != self.round) { self.leant = Some((self.round, f.leaning(&self.project.italic))); }
        let (_, l) = self.leant.take()?;
        self.family.replace(l)
    }
    pub fn upright(&mut self, was: Option<Family>) { if let Some(f) = was { if let Some(l) = self.family.replace(f) { self.leant = Some((self.round, l)); } } }

    /// The weights to go through here: those of the family, and the ones that are worked on by hand.
    pub fn stops(&self) -> Vec<f64> {
        let mut all = clean_weights(&self.project.weights);
        if matches!(self.tab, Tab::Letters | Tab::Draw | Tab::Kern) {
            all.push(400);
            if self.tab == Tab::Draw && (self.weight == 200.0 || self.weight == 900.0) { all.push(self.weight as u16); }
        }
        all.sort();
        all.dedup();
        all.into_iter().map(f64::from).collect()
    }

    /// Keeps the weight in hand among those there are. Kerning is set at a weight, never between two.
    pub fn settle_weight(&mut self) {
        let all = self.stops();
        let near = *all.iter().min_by(|a, b| (*a - self.weight).abs().total_cmp(&(*b - self.weight).abs())).unwrap_or(&400.0);
        if self.weight < all[0] || self.weight > all[all.len() - 1] || self.tab == Tab::Kern { self.weight = near; }
    }

    pub fn save_project(&mut self, ctx: &egui::Context) {
        platform::save(vec![(format!("{}.gutenberg", font::file_name(&self.project.name)), self.project.save().into_bytes())], self.saved.0.clone(), ctx.clone());
    }

    fn keys(&mut self, ctx: &egui::Context) {
        use egui::{Key, Modifiers};
        let hit = |k: Key| ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, k));
        if hit(Key::O) { platform::open(self.files.0.clone(), ctx.clone()); }
        if hit(Key::N) { self.begin(); }
        if hit(Key::Comma) { self.over = Some(Over::Settings(Pane::General)); }
        if self.start.is_some() { return; }
        if hit(Key::S) { self.save_project(ctx); }
        if hit(Key::E) { self.go(Tab::Export); }
    }

    pub fn bring(&mut self, d: Drawings, f: &Picked) {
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

    pub fn upkeep(&mut self, ctx: &egui::Context) {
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
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.outside(ctx);
            if self.settings.updates && self.updates.due() { self.updates.look(ctx); }
        }
        self.keys(ctx);
        let shut = crate::parts::Shut::get(ctx).0;
        if shut != self.settings.shut { self.settings.shut = shut; }
        let (undo, redo) = ctx.input_mut(|i| {
            use egui::{Key, Modifiers};
            let redo = i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || i.consume_key(Modifiers::COMMAND, Key::Y);
            (i.consume_key(Modifiers::COMMAND, Key::Z), redo)
        });
        if undo { self.undo(); }
        if redo { self.redo(); }
        self.keep_to_mark();
        self.check(ctx);
        self.project.follow(&self.built);
        // One step per gesture, not one per pixel of a drag.
        if self.project != self.settled && !ctx.input(|i| i.pointer.any_down()) {
            self.past.push(std::mem::replace(&mut self.settled, self.project.clone()));
            if self.past.len() > 100 { self.past.remove(0); }
            self.future.clear();
        }
        if let (Some(f), true) = (&mut self.family, self.project.kerning != self.built.kerning) {
            // Kerning moves letters and changes none of them.
            self.round += 1;
            f.kern_by(&self.project);
            self.built.kerning = self.project.kerning.clone();
        }
        if self.family.is_none() || self.project != self.built {
            self.round += 1;
            self.family = Family::rebuild(&self.project, self.family.as_ref().map(|f| (&self.built, f)));
            self.built = self.project.clone();
            if let Some(f) = &self.family {
                if !f.glyphs.contains_key(&self.letter) && matches!(self.tab, Tab::Kern | Tab::Family) { self.letter = *f.glyphs.keys().find(|c| !c.is_whitespace()).unwrap_or(&' '); }
            }
        }
        self.settle_weight();
    }

    pub fn undo(&mut self) { if let Some(p) = self.past.pop() { self.future.push(std::mem::replace(&mut self.project, p)); self.settled = self.project.clone(); self.keep_to_mark(); } }
    pub fn redo(&mut self) { if let Some(p) = self.future.pop() { self.past.push(std::mem::replace(&mut self.project, p)); self.settled = self.project.clone(); self.keep_to_mark(); } }

    pub fn files_out(&self) -> Result<Vec<(String, Vec<u8>)>, String> {
        let f = self.family.as_ref().ok_or("There are no letters yet.")?;
        if self.project.widths {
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
        // Each version is a family of its own, and the plain one first.
        let mut all = vec![];
        for kind in KINDS.into_iter().filter(|k| self.project.made.contains(k) || self.project.made.is_empty() && *k == Kind::Plain) {
            let name = if kind == Kind::Plain { name.to_string() } else { format!("{name} {}", kind.name()) };
            let f = f.version(kind);
            all.extend(self.pack_one(&f, &name)?);
            if self.project.italic.on { all.extend(self.pack_one(&f.leaning(&self.project.italic), &name)?); }
        }
        Ok(all)
    }

    fn pack_one(&self, f: &Family, name: &str) -> Result<Vec<(String, Vec<u8>)>, String> {
        let info = font::Info { name, designer: &self.project.designer };
        let ps = font::file_name(name);
        let ext = if self.format == Format::Ttf { "ttf" } else { "woff2" };
        let pack = |b: Vec<u8>| if self.format == Format::Ttf { Ok(b) } else { font::woff2(&b) };
        match self.what {
            What::One if f.weights.len() > 1 && f.kind == Kind::Plain => Ok(vec![(format!("{ps}-Variable{}.{ext}", if f.italic.is_some() { "Italic" } else { "" }), pack(font::variable(f, &info)?)?)]),
            _ => WEIGHTS.iter().filter(|w| f.weights.contains(&w.1)).map(|(style, w, _)| Ok((format!("{ps}-{}.{ext}", match (f.italic.is_some(), *style) { (false, s) => s.to_string(), (true, "Regular") => "Italic".into(), (true, s) => format!("{s}Italic") }), pack(font::fixed(f, &info, *w)?)?))).collect(),
        }
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) { self.upkeep(ctx); }
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) { self.window(ui); }
    fn save(&mut self, storage: &mut dyn eframe::Storage) { self.settings.keep(storage); }
    #[cfg(not(target_arch = "wasm32"))]
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) { self.updates.leave(self.settings.updates); }
    fn auto_save_interval(&self) -> std::time::Duration { std::time::Duration::from_secs(5) }
    // Only what is in the settings is kept; where a list was scrolled to is not worth it.
    fn persist_egui_memory(&self) -> bool { false }
    fn clear_color(&self, v: &egui::Visuals) -> [f32; 4] { v.window_fill.to_normalized_gamma_f32() }
    #[cfg(target_arch = "wasm32")]
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> { Some(self) }
}

const SAMPLE: &[u8] = include_bytes!("../assets/sample.sketch");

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
/// Puts a part of the panels away. For tests, which have only so much height.
#[cfg(test)]
pub fn shut(ctx: &egui::Context, parts: &[&str]) { crate::parts::Shut(parts.iter().map(|p| p.to_string()).collect()).put(ctx); }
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

/// Words in the font itself, as large as the room allows.
pub fn line(ui: &mut Ui, f: &Family, words: &str, weight: f64, align: f64, ink: Color32) {
    let r = ui.max_rect();
    // As wide at every weight as the widest of them, so that the size holds still while the weight changes.
    let letters: Vec<(char, &gutenberg_core::Glyph)> = f.write(words, &Default::default()).into_iter().filter_map(|c| Some((c, f.glyphs.get(&c)?))).collect();
    let after = |i: usize| letters.get(i + 1).map_or(0.0, |n| f.kern(letters[i].0, n.0, weight));
    let width = |w: f64| (0..letters.len()).map(|i| f.advance(letters[i].1, w) + after(i)).sum::<f64>();
    let mut path = BezPath::new();
    let mut x = 0.0;
    for (i, (_, g)) in letters.iter().enumerate() {
        let s = f.at(g, weight);
        path.extend((Affine::translate((x, 0.0)) * outline::path(&s.outline)).elements().iter().copied());
        x += s.advance + after(i);
    }
    if x <= 0.0 { return; }
    let m = &f.metrics;
    let ink_box: KRect = path.bounding_box();
    let (up, down) = (ink_box.y1.max(m.cap), (-ink_box.y0).max(-m.descender));
    // What leans hangs out of its own width at both ends.
    let out = if f.italic.is_some() { m.ascender.max(m.cap) * f.italic.unwrap_or(0.0).to_radians().tan() * 0.5 } else { 0.0 };
    let widest = f.weights.iter().map(|w| width(*w as f64)).fold(x, f64::max) + out * 2.0;
    let size = (r.width() as f64 / widest).min(r.height() as f64 / (up + down)) * 1000.0;
    let k = size / 1000.0;
    let left = if align > 0.5 { (r.width() as f64 - x * k) / 2.0 } else { out * k };
    let base = (r.height() as f64 + (up - down) * k) / 2.0;
    draw::fill(ui.painter(), r.expand(12.0), &(draw::to_screen(vec2(left as f32 + 12.0, base as f32 + 12.0), size as f32) * path), ink);
}

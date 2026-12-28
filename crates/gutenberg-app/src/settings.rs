//! What the app remembers between visits, and the two windows over the page: its own settings, and the family's.

use crate::app::App;
use crate::draw::Icon;
use crate::parts::*;
use crate::theme::{brand, medium, semi, text, FLOAT, ROUND};
use crate::window::place;
use egui::{pos2, vec2, Align2, Rect, Sense, Stroke, StrokeKind, Ui};
use gutenberg_core::Wanted;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Look { System, Light, Dark }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub look: Look,
    /// Of everything in the window, 1 being as designed.
    pub size: f32,
    pub start: bool,
    /// Look for a newer version when the app opens, and put it in when it closes.
    pub updates: bool,
    /// Whether an assistant like Claude may work in the window. Only when someone says so.
    pub assistants: bool,
    /// The list of what to do first, beside the letters.
    pub steps: bool,
    pub words: String,
    // What a new family begins with.
    pub designer: String,
    pub weights: Vec<u16>,
    pub wanted: Wanted,
    // While drawing.
    pub snap: bool,
    /// Curves keep their form when a point beside them moves.
    pub keeps: bool,
    pub names: bool,
    pub paper: bool,
    pub ghosts: bool,
    /// How far an arrow key moves with Shift.
    pub leap: f64,
    // The panels beside the page while drawing, and the parts of them that are folded away.
    pub left: bool,
    pub right: bool,
    pub shut: std::collections::BTreeSet<String>,
    /// Files opened lately, the last one first. Not in a browser, which doesn't say where they are.
    pub recent: Vec<std::path::PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { look: Look::System, size: 1.0, start: true, updates: true, assistants: false, steps: true, words: "Hamburgo".into(), designer: String::new(), weights: vec![400], wanted: Wanted::Accents, snap: true, keeps: true, names: true, paper: true, ghosts: true, leap: 10.0, left: true, right: true, shut: Default::default(), recent: vec![] }
    }
}

const KEY: &str = "settings";

impl Settings {
    pub fn read(from: Option<&dyn eframe::Storage>) -> Settings { from.and_then(|s| s.get_string(KEY)).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }
    pub fn keep(&self, to: &mut dyn eframe::Storage) { to.set_string(KEY, serde_json::to_string(self).expect("plain data")); }
    pub fn apply(&self, ctx: &egui::Context) {
        ctx.set_theme(match self.look { Look::System => egui::ThemePreference::System, Look::Light => egui::ThemePreference::Light, Look::Dark => egui::ThemePreference::Dark });
        ctx.set_zoom_factor(self.size.clamp(0.7, 1.6));
    }
    pub fn opened(&mut self, path: &std::path::Path) {
        self.recent.retain(|p| p != path);
        self.recent.insert(0, path.into());
        self.recent.truncate(5);
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pane { General, Families, Drawing, Assistants, Keys }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Over { Settings(Pane), Family }

/// Every key there is, in the order they are looked for.
const KEYS: [(&str, &[(&str, &str)]); 5] = [
    ("Files", &[("New family", "Ctrl N"), ("Open", "Ctrl O"), ("Save the project", "Ctrl S"), ("Export", "Ctrl E"), ("Settings", "Ctrl ,"), ("Undo, redo", "Ctrl Z, Ctrl Shift Z")]),
    ("Tools", &[("Select", "V"), ("Round corners", "C"), ("Hand", "H"), ("Pen", "P"), ("Line", "N"), ("Pencil", "B"), ("Box, oval, triangle, pill", "R, O, T, L"), ("Star, ring, arch", "S, G, A"), ("Knife", "K"), ("Measure", "M")]),
    ("The page", &[("The letter alone, as printed", "Hold Space"), ("See the whole letter", "F"), ("Only the page, or the panels too", "\\"), ("Copy, cut, paste, twice", "Ctrl C, X, V, D")]),
    ("Points", &[("Move by 1, or further", "Arrows, Shift"), ("Level, upright or halfway", "Shift"), ("One handle by itself", "Alt pull it"), ("New handles out of a point", "Alt pull the point"), ("Pick everything, then every layer", "Ctrl A"), ("One more shape", "Shift click"), ("Remove points or whole shapes", "Delete, Backspace"), ("Let go", "Esc")]),
    ("Kerning", &[("From gap to gap", "← →"), ("Through the weights", "↑ ↓"), ("Kern by 10", "Alt ← →"), ("Kern by 1", "Alt Shift ← →")]),
];

/// A window over the page. Says whether to close it.
fn over(ui: &Ui, id: &str, size: egui::Vec2, title: &str, add: impl FnOnce(&mut Ui, Rect)) -> bool {
    let b = brand(ui);
    let size = size.min(ui.ctx().content_rect().size() - vec2(20.0, 20.0));
    let frame = egui::Frame::NONE.fill(b.card).corner_radius(FLOAT).stroke(Stroke::new(1.0, b.tile_hover))
        .shadow(egui::Shadow { offset: [0, 10], blur: 40, spread: 0, color: egui::Color32::from_black_alpha(70) });
    let mut close = false;
    let out = egui::Modal::new(egui::Id::unique(id)).frame(frame).show(ui.ctx(), |ui| {
        let (r, _) = ui.allocate_exact_size(size, Sense::hover());
        ui.painter().text(pos2(r.left() + 20.0, r.top() + 26.0), Align2::LEFT_CENTER, title, semi(16.0), b.ink);
        close = place(ui, "close", Rect::from_min_size(pos2(r.right() - 44.0, r.top() + 10.0), vec2(36.0, 36.0)), |ui| icon_button(ui, Icon::Close, "Close", false, true).clicked());
        ui.painter().hline(r.x_range(), r.top() + 52.0, Stroke::new(1.0, b.tile_hover));
        add(ui, Rect::from_min_max(pos2(r.left(), r.top() + 53.0), r.max));
    });
    close || out.should_close()
}

pub fn wanted_choice(ui: &mut Ui, now: &mut Wanted) {
    choice(ui, now, &[(Wanted::Capitals, "Capitals"), (Wanted::Basic, "Basic"), (Wanted::Accents, "With accents")]);
    note(ui, match now {
        Wanted::Capitals => "A to Z, figures and signs. For titles and logos.",
        Wanted::Basic => "Capitals, small letters, figures and signs. Enough for English.",
        Wanted::Accents => "All that, and what Portuguese needs. Draw six accents once, and á, ç and ã are built.",
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn updates_part(ui: &mut Ui, s: &mut Settings, u: &mut crate::update::Updates) {
    use crate::update::{News, PAGE};
    section(ui, "Updates", None);
    toggle(ui, "Keep Gutenberg up to date", "Asks GitHub for a newer version when it opens. If the Windows installer put Gutenberg here, it is installed when you close it.", &mut s.updates);
    let now = env!("CARGO_PKG_VERSION");
    let news = u.news();
    note(ui, &match &news {
        News::Unasked => format!("This is {now}."),
        News::Looking => "Looking…".into(),
        News::Latest => format!("This is {now}, the latest."),
        News::Getting(v) => format!("Getting {v}…"),
        News::Ready(v, _) if s.updates => format!("{v} is here, and goes in when you close Gutenberg. To have it now, save your work first: closing doesn’t ask."),
        News::Ready(v, _) => format!("{v} is here. Save your work before you update: closing doesn’t ask."),
        News::Out(v) => format!("{v} is out. This is {now}."),
        News::Failed(e) => e.clone(),
    });
    match news {
        News::Ready(..) => if button(ui, "Close, update and open again", true).clicked() { u.again = true; ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close); },
        News::Out(_) => if button(ui, "Go to the download", true).clicked() { crate::update::show(PAGE); },
        n => if button(ui, "Look for a newer version", !matches!(n, News::Looking | News::Getting(_))).clicked() { u.look(ui.ctx()); },
    }
}

impl App {
    pub fn windows_over(&mut self, ui: &mut Ui) {
        let close = match self.over { None => false, Some(Over::Settings(p)) => self.settings_window(ui, p), Some(Over::Family) => self.family_window(ui) };
        if close { self.over = None; }
    }

    fn settings_window(&mut self, ui: &mut Ui, pane: Pane) -> bool {
        let b = brand(ui);
        let before = self.settings.clone();
        let mut to = pane;
        let close = over(ui, "settings", vec2(660.0, 520.0), "Settings", |ui, r| {
            let all = [(Pane::General, "General"), (Pane::Families, if ui.ctx().content_rect().width() < 660.0 { "Families" } else { "New families" }), (Pane::Drawing, "Drawing"), (Pane::Assistants, if ui.ctx().content_rect().width() < 660.0 { "Claude" } else { "Assistants" }), (Pane::Keys, if ui.ctx().content_rect().width() < 660.0 { "Keys" } else { "Shortcuts" })];
            let narrow = r.width() < 520.0;
            let page = if narrow {
                place(ui, "panes", Rect::from_min_size(r.min + vec2(12.0, 10.0), vec2(r.width() - 24.0, 34.0)), |ui| choice(ui, &mut to, &all));
                Rect::from_min_max(r.min + vec2(16.0, 52.0), r.max - vec2(16.0, 8.0))
            } else {
                let list = Rect::from_min_max(r.min, pos2(r.left() + 172.0, r.bottom()));
                ui.painter().vline(list.right(), list.y_range(), Stroke::new(1.0, b.tile_hover));
                place(ui, "panes", list.shrink2(vec2(10.0, 12.0)), |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for ((p, name), icon) in all.into_iter().zip([Icon::Settings, Icon::New, Icon::Points, Icon::Link, Icon::Letters]) { if list_row(ui, icon, name, pane == p, None).clicked() { to = p; } }
                });
                ui.painter().text(list.left_bottom() + vec2(20.0, -18.0), Align2::LEFT_CENTER, format!("Gutenberg {}", env!("CARGO_PKG_VERSION")), text(12.0), b.quiet);
                Rect::from_min_max(pos2(list.right() + 24.0, r.top() + 10.0), r.max - vec2(24.0, 8.0))
            };
            place(ui, "pane", page, |ui| crate::app::scroll(ui, "pane", |ui| {
                let s = &mut self.settings;
                match pane {
                    Pane::General => {
                        heading(ui, "Appearance");
                        choice(ui, &mut s.look, &[(Look::System, "Like the system"), (Look::Light, "Light"), (Look::Dark, "Dark")]);
                        heading(ui, "Size of everything");
                        choice(ui, &mut s.size, &[(0.9, "90%"), (1.0, "100%"), (1.1, "110%"), (1.25, "125%")]);
                        #[cfg(not(target_arch = "wasm32"))]
                        updates_part(ui, s, &mut self.updates);
                        section(ui, "When Gutenberg opens", None);
                        toggle(ui, "Show the start window", "Begin a family, or open one. Off, it opens on the sample.", &mut s.start);
                        toggle(ui, "Show the first steps", "A short list beside the letters, until they are done.", &mut s.steps);
                        section(ui, "Words to look at", None);
                        field(ui, "In the Family page", &mut s.words, "Hamburgo");
                    }
                    Pane::Families => {
                        note(ui, "What a new family begins with. Each one can be changed on its own afterwards.");
                        field(ui, "Designer", &mut s.designer, "Your name");
                        heading(ui, "Letters");
                        wanted_choice(ui, &mut s.wanted);
                        heading(ui, "Weights");
                        weight_picker(ui, &mut s.weights);
                    }
                    Pane::Drawing => {
                        heading(ui, "On the page");
                        toggle(ui, "The letter’s own space in white", "From where it begins to where the next one does.", &mut s.paper);
                        toggle(ui, "Names of the lines", "Baseline, x-height, capitals and the two ends.", &mut s.names);
                        toggle(ui, "Letters still to draw in grey", "Shown in Inter, to see what goes where and to draw over.", &mut s.ghosts);
                        section(ui, "By hand", None);
                        toggle(ui, "Snap", "Points stop at the font’s lines and level with other points.", &mut s.snap);
                        toggle(ui, "Curves keep their form", "When a point moves, the handles of the curves beside it move in proportion.", &mut s.keeps);
                        fader(ui, "Shift and an arrow move by", &format!("{:.0} units", s.leap), &mut s.leap, 2.0..=50.0, 10.0, 38.0);
                        s.leap = s.leap.round();
                    }
                    #[cfg(target_arch = "wasm32")]
                    Pane::Assistants => note(ui, "Only in the app for your computer. A browser lets nobody in."),
                    #[cfg(not(target_arch = "wasm32"))]
                    Pane::Assistants => {
                        toggle(ui, "Let assistants work in this window", "Claude can then look at your letters and change them. You see it as it happens, and Undo takes it back.", &mut s.assistants);
                        let who = self.door.as_ref().map(|d| d.who());
                        note(ui, &match who { _ if !s.assistants => "Off. Nobody gets in.".to_string(), Some(Some(w)) => format!("On. {w} was here last."), _ => "On. Nobody was here yet.".into() });
                        section(ui, "Tell Claude about Gutenberg, once", None);
                        note(ui, "Claude Code: copy this command and run it in a terminal.");
                        if button(ui, "Copy the command", true).clicked() { ui.ctx().copy_text(crate::mcp::command()); self.message = Some("Copied. Run it in a terminal.".into()); }
                        note(ui, "Claude Desktop: copy this into its settings file, under Settings, Developer, Edit Config.");
                        if button(ui, "Copy the settings", true).clicked() { ui.ctx().copy_text(crate::mcp::config()); self.message = Some("Copied. Paste it in Claude’s settings file.".into()); }
                        section(ui, "What it can do", None);
                        note(ui, "Everything stays on this computer until the assistant reads it; what it reads goes to the company that runs it. It can draw, change layers, patterns, style and kerning, and save new files in a folder. It can’t delete a file or write over one.");
                    }
                    Pane::Keys => for (name, keys) in KEYS {
                        heading(ui, name);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        for (what, key) in keys {
                            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
                            ui.painter().text(r.left_center(), Align2::LEFT_CENTER, what, text(13.0), b.ink);
                            let g = ui.painter().layout_no_wrap(key.to_string(), medium(12.0), b.ink);
                            let chip = Rect::from_min_max(pos2(r.right() - g.size().x - 14.0, r.top() + 2.0), pos2(r.right(), r.bottom() - 2.0));
                            ui.painter().rect(chip, ROUND, b.tile, Stroke::new(1.0, b.tile_hover), StrokeKind::Inside);
                            ui.painter().galley(chip.center() - g.size() / 2.0, g, b.ink);
                        }
                        ui.spacing_mut().item_spacing.y = 8.0;
                    },
                }
            }));
        });
        self.over = Some(Over::Settings(to));
        if (before.look, before.size) != (self.settings.look, self.settings.size) { self.settings.apply(ui.ctx()); }
        close
    }

    /// The family as a whole: what goes for all of its letters and all of its fonts.
    fn family_window(&mut self, ui: &mut Ui) -> bool {
        over(ui, "family settings", vec2(440.0, 600.0), "Family", |ui, r| {
            place(ui, "family pane", r.shrink2(vec2(20.0, 10.0)), |ui| crate::app::scroll(ui, "family pane", |ui| {
                let p = &mut self.project;
                field(ui, "Name", &mut p.name, "Untitled");
                field(ui, "Designer", &mut p.designer, "Your name");
                heading(ui, "Letters");
                wanted_choice(ui, &mut p.wanted);
                heading(ui, "Weights");
                weight_picker(ui, &mut p.weights);
                heading(ui, "Widths");
                choice(ui, &mut p.widths, &[(false, "One width"), (true, "Narrow and wide too")]);
            }));
        })
    }
}

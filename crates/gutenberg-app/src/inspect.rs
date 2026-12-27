//! The inspector: what can be done to what is in hand, each part to fold away, and every button a picture
//! of what it does. With the pointer on one, the page shows what it would come to.

use crate::app::{percent, scroll, signed, weight_name, App};
use crate::draw::Icon;
use crate::edit::{Align, Do, Editor};
use crate::layers::{icon_of, Deed};
use crate::parts::*;
use egui::{Rect, Ui};
use gutenberg_core::blocks::Corner;
use gutenberg_core::details::{dress, edge, EDGES, SERIFS};
use gutenberg_core::kurbo::{BezPath, Rect as KRect, Shape as _};
use gutenberg_core::outline::{self, Bend, Outline};
use gutenberg_core::effect::KINDS;
use gutenberg_core::{family, names, Blocks, Cap, Edges, Effects, Kind, Layer, Line, Metrics, Mode, Serifs, Tip, Traps, Trim};
use crate::window::place;

/// What the page knows about the letter on it.
pub struct Here { pub phone: bool, /// Made from a letter and its accent.
    pub built: bool, /// Which of the drawn weights it is seen in, if any.
    pub end: Option<usize>, pub shift: f64, pub top: f64, pub space: (f64, f64), pub stem: f64 }

/// What was decided here.
#[derive(Default)]
pub struct Said { pub changed: bool, /// Whole layers were moved about.
    pub deed: bool, pub letter: Option<char>, pub weight: Option<f64>, pub forget: bool }

/// What shapes can do to each other. The same names for a layer over others and for several made into one.
const OVER: [(Mode, &str, &str); 5] = [(Mode::Add, "Add", "Puts it on what is under it"), (Mode::Cut, "Cut", "Takes it out of what is under it"), (Mode::Cross, "Cross", "Leaves only what both have"), (Mode::Except, "Except", "Leaves out what both have"), (Mode::Guide, "Guide", "Only to draw by")];
const INTO: [&str; 4] = ["Everything in any of them", "The lowest, without the ones over it", "Only what they all have", "Without what two of them share"];

const H: f32 = 34.0;
fn whole(v: f64) -> String { format!("{v:.0}") }
fn degrees(v: f64) -> String { format!("{v:.0}°").replace('-', "−") }

/// The foot of a stem with each kind of serif on it.
fn serif_pictures() -> &'static [BezPath] {
    static ALL: std::sync::OnceLock<Vec<BezPath>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let stem = outline::from_path(&KRect::new(0.0, 0.0, 90.0, 700.0).to_path(0.1));
        let plain = [stem.clone(), stem.clone(), stem];
        SERIFS.iter().map(|(_, k)| outline::path(&dress('l', &plain, &Metrics::default(), [80.0; 3], &Serifs { on: true, ..*k }, &Traps::default())[1])).collect()
    })
}

/// The end of a stem with each kind of corner.
fn edge_pictures() -> &'static [BezPath] {
    static ALL: std::sync::OnceLock<Vec<BezPath>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let stem = outline::from_path(&KRect::new(-25.0, -400.0, 115.0, 160.0).to_path(0.1));
        // Larger than life, or nobody would see it.
        EDGES.iter().map(|(_, k)| outline::path(&edge([stem.clone(), stem.clone(), stem.clone()], 140.0, [80.0; 3], &Edges { on: true, size: k.size * 2.0, ..*k })[1])).collect()
    })
}

const BENDS: [(Bend, Icon, &str, &str); 4] = [(Bend::Round, Icon::BendRound, "Round", "From one side into the other"), (Bend::Straight, Icon::BendStraight, "Bevel", "Straight across"), (Bend::Scoop, Icon::BendScoop, "Scoop", "A round that goes in"), (Bend::Notch, Icon::BendNotch, "Notch", "A square step in")];

fn edge_controls(ui: &mut Ui, e: &mut Edges, family: bool) {
    for (row, pictures) in EDGES.chunks(6).zip(edge_pictures().chunks(6)) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let w = (ui.available_width() - 20.0) / 6.0;
            for ((name, k), path) in row.iter().zip(pictures) {
                let k = Edges { on: true, ..*k };
                if picture_tile(ui, path, name, *e == k, w).clicked() { *e = k; }
            }
        });
    }
    fader(ui, "Size", &whole(e.size), &mut e.size, 0.0..=200.0, 26.0, H).on_hover_text("Two on one stroke share it: pulled all the way, strokes end in half a circle.");
    fader(ui, "In the joins", &whole(e.inside), &mut e.inside, 0.0..=120.0, 0.0, H).on_hover_text("Where two strokes meet and the white has the corner.");
    if family { fader(ui, "Follows weight", &percent(e.grows), &mut e.grows, 0.0..=1.0, 0.5, H); }
}

/// `family`: there are weights for it to follow.
fn serif_controls(ui: &mut Ui, s: &mut Serifs, family: bool) {
    for (row, pictures) in SERIFS.chunks(6).zip(serif_pictures().chunks(6)) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let w = (ui.available_width() - 20.0) / 6.0;
            for ((name, k), path) in row.iter().zip(pictures) {
                let k = Serifs { on: true, ..*k };
                if picture_tile(ui, path, name, *s == k, w).clicked() { *s = k; }
            }
        });
    }
    let home = SERIFS.iter().map(|k| k.1).min_by(|a, b| { let d = |k: &Serifs| (k.thickness - s.thickness).abs() + (k.bracket - s.bracket).abs(); d(a).total_cmp(&d(b)) }).unwrap();
    fader(ui, "Length", &whole(s.length), &mut s.length, 0.0..=150.0, home.length, H);
    if !more(ui, "serifs") { return; }
    fader(ui, "Thickness", &whole(s.thickness), &mut s.thickness, 4.0..=140.0, home.thickness, H);
    fader(ui, "Bracket", &whole(s.bracket), &mut s.bracket, 0.0..=260.0, home.bracket, H);
    fader(ui, "Curve", &percent(s.curve), &mut s.curve, 0.0..=1.0, home.curve, H);
    if family { fader(ui, "Follows weight", &percent(s.grows), &mut s.grows, 0.0..=1.0, home.grows, H); }
}

/// A stem with a foot, in each version.
pub fn version_pictures() -> &'static [BezPath] {
    static ALL: std::sync::OnceLock<Vec<BezPath>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let mut o = KRect::new(-45.0, 0.0, 135.0, 170.0).to_path(0.1);
        o.extend(KRect::new(5.0, 50.0, 85.0, 120.0).to_path(0.1).elements().iter().copied());
        let s = family::Shape { outline: outline::tidy(&outline::from_path(&o), 700.0), advance: 0.0 };
        let e = Effects { line: 12.0, inline: 14.0, far: 48.0, gap: 24.0, bridge: 24.0, ..Effects::default() };
        KINDS.iter().map(|k| { let p = outline::path(&e.on(*k, &s, 50.0).outline); let b = p.bounding_box(); gutenberg_core::kurbo::Affine::translate((45.0 - b.center().x, 85.0 - b.center().y)) * p }).collect()
    })
}

pub fn version_controls(ui: &mut Ui, kind: Kind, e: &mut Effects) {
    let behind = |ui: &mut Ui, e: &mut Effects| {
        fader(ui, "How far", &whole(e.far), &mut e.far, 10.0..=240.0, 60.0, H);
        fader(ui, "Which way", &degrees(e.angle), &mut e.angle, -180.0..=180.0, -45.0, H);
        choice(ui, &mut e.hollow, &[(false, "With the letter"), (true, "Letter left white")]);
        if !e.hollow { fader(ui, "Gap", &whole(e.gap), &mut e.gap, 0.0..=60.0, 14.0, H); }
    };
    match kind {
        Kind::Plain => {}
        Kind::Outline => { fader(ui, "Line", &whole(e.line), &mut e.line, 4.0..=60.0, 20.0, H).on_hover_text("Around the letter, and the same in every weight."); }
        Kind::Inline => { fader(ui, "Line", &whole(e.inline), &mut e.inline, 4.0..=60.0, 16.0, H).on_hover_text("In the middle of the strokes. In thin ones it is never more than a part of them."); }
        Kind::Shadow | Kind::Block => behind(ui, e),
        Kind::Stencil => { fader(ui, "Bridges", &whole(e.bridge), &mut e.bridge, 8.0..=120.0, 34.0, H); fader(ui, "Which way", &degrees(e.tilt), &mut e.tilt, 0.0..=180.0, 90.0, H); }
    }
}

fn trap_controls(ui: &mut Ui, t: &mut Traps) {
    fader(ui, "Width", &whole(t.width), &mut t.width, 6.0..=80.0, 26.0, H).on_hover_text("The same in every weight from Regular up.");
    fader(ui, "Depth", &whole(t.depth), &mut t.depth, 10.0..=200.0, 70.0, H);
    if !more(ui, "traps") { return; }

    heading(ui, "Path");
    let mut bent = t.bend != 0.0;
    pick(ui, &mut bent, &[(false, Icon::Side, "Straight", "Straight in"), (true, Icon::Curve, "Follow curve", "Goes on as the curve beside it does")]);
    if bent != (t.bend != 0.0) { t.bend = if bent { 1.0 } else { 0.0 }; }
    if bent {
        fader(ui, "Bend", &percent(t.bend), &mut t.bend, 0.1..=3.0, 1.0, H);
        note(ui, "The edge of the arch goes on into the stem. Between two straight strokes it stays straight.");
    }

    heading(ui, "End");
    pick(ui, &mut t.tip, &[(Tip::Square, Icon::TipFlat, "Flat", "Cut off"), (Tip::Round, Icon::TipRound, "Round", "Half a circle"), (Tip::Point, Icon::TipPoint, "Point", "Down to nothing")]);
    if t.tip == Tip::Square {
        let mut own = t.angle != 90.0;
        pick(ui, &mut own, &[(false, Icon::TipFlat, "At 90°", "Square to the way it goes"), (true, Icon::Slant, "Own angle", "Cut at a slant")]);
        if own != (t.angle != 90.0) { t.angle = if own { 60.0 } else { 90.0 }; }
        // A hair off 90, or pulling past it would put the slider away.
        if own { fader(ui, "Angle", &degrees(t.angle), &mut t.angle, 30.0..=150.0, 60.0, H); if t.angle == 90.0 { t.angle = 90.01; } }
    }

    heading(ui, "Corners");
    fader(ui, "Up to", &degrees(t.open), &mut t.open, 30.0..=130.0, 68.0, H).on_hover_text("Past 90° the square corners of E and H get one too.");
    choice(ui, &mut t.slanted, &[(true, "All joins"), (false, "Only on curves")]);
}

/// What the inspector shows, one at a time.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Part { Layer, Points, Place, Pattern, Space, Style, Shape, Version, Corners, Serifs, Traps }
impl Part { pub const FIRST: [Part; 3] = [Part::Layer, Part::Shape, Part::Corners]; }

impl App {
    /// What the letter's layers in hand cover, with these points.
    fn covers(&self, e: &Editor) -> Outline {
        let Some(all) = self.project.layers.get(&self.letter).filter(|_| !e.layers.is_empty()) else { return outline::softened(&e.outline) };
        e.parts().into_iter().filter_map(|(i, o)| { let mut l = all.get(i)?.clone(); l.set(&o); Some(l.shape()) }).flatten().collect()
    }

    pub fn inspector(&mut self, ui: &mut Ui, side: Rect, here: &Here, editor: &mut Option<Editor>) -> Said {
        let mut said = Said::default();
        // The bar to scroll by lies in the margin, beside what is there and not over it.
        place(ui, "letter", Rect::from_min_max(side.min, side.max + egui::vec2(13.0, 0.0)), |ui| scroll(ui, "letter", |ui| {
            ui.set_max_width(side.width());
            if self.project.mark {
                // It turns to what was just taken in hand, and to the whole when nothing is.
                let held = !self.chosen.is_empty();
                if self.held != Some(held) { self.held = Some(held); self.styling = !held; }
                choice(ui, &mut self.styling, &[(false, "Layer"), (true, "Logotype")]);
            } else { choice(ui, &mut self.styling, &[(false, "This letter"), (true, "Every letter")]); }
            let all = self.styling;
            if all { self.style(ui, here.phone); } else { self.this_letter(ui, here, editor, &mut said); }
            // On a phone there is no panel at the left for these.
            if here.phone && (self.project.mark || !all) { if !self.project.mark { self.check_letter(ui); } self.phone_layers(ui, &mut said); if self.project.mark { self.add_letters(ui); } }
        }));
        said
    }

    fn phone_layers(&mut self, ui: &mut Ui, said: &mut Said) {
        if !fold(ui, "Layers", "Layers", None) { return; }
        let c = self.letter;
        let was = (self.chosen.clone(), self.project.layers.get(&c).cloned());
        self.layer_actions(ui);
        said.deed |= was.0 != self.chosen || was.1.as_ref() != self.project.layers.get(&c);
        self.layer_list(ui);
    }

    fn this_letter(&mut self, ui: &mut Ui, here: &Here, editor: &mut Option<Editor>, said: &mut Said) {
        let c = self.letter;
        // On a phone it comes last, or it would push the parts off the screen.
        if !here.phone { self.check_letter(ui); }
        if here.built {
            let base = names::under(c);
            note(ui, "Made from its letter and its accent. Change those, or draw it.");
            if button(ui, &format!("Go to {}", names::label(base)), true).clicked() { said.letter = Some(base); }
            return;
        }
        if names::is_form(c) {
            note(ui, &crate::forms::what_it_is(c));
            if button(ui, "Remove it", true).on_hover_text("The letters it came from stay.").clicked() { self.project.forget_form(c); said.letter = Some(names::first(c)); return; }
        }
        // The one thing to do, and the one the pointer is on.
        let (mut go, mut hot): (Option<Do>, Option<Do>) = (None, None);
        let mut trial: Option<Outline> = None;
        // Only what there is something to do with now.
        let mark = self.project.mark;
        let drawn = here.end == Some(1) && editor.as_ref().is_some_and(|e| !e.outline.is_empty());
        let filled = self.chosen.iter().any(|&i| self.project.layers.get(&c).and_then(|l| l.get(i)).is_some_and(|l| l.pattern.is_some()));
        let all: Vec<(Part, &str, bool)> = [
            (!self.chosen.is_empty(), (Part::Layer, "Shape", false)), (drawn, (Part::Points, "Points", false)), (drawn, (Part::Place, "Place", false)),
            (mark && !self.chosen.is_empty(), (Part::Pattern, "Pattern", filled)), (!mark && here.end == Some(1), (Part::Space, "Space", false)),
            (!mark, (Part::Style, "Style", self.project.own.contains_key(&c) || self.project.without.contains_key(&c))),
        ].into_iter().filter(|k| k.0).map(|k| k.1).collect();
        let part = tabs(ui, &mut self.open[0], &all);
        if part.is_none() { note(ui, "Pick a layer first, on the page or in the list."); }
        let mut hit = |r: egui::Response, d: Do| { if r.hovered() { hot = Some(d); } if r.clicked() { go = Some(d); } };
        if part == Some(Part::Layer) { trial = self.layer_part(ui, here, said); }
        if part == Some(Part::Pattern) { self.pattern_part(ui); }
        if let (Some(e), Some(1)) = (editor.as_mut().filter(|e| !e.outline.is_empty()), here.end) {
            if part == Some(Part::Points) {
                let some = e.any_picked();
                let (kind, curves, lines) = (e.kind(), e.all_curves(), e.all_lines());
                let mut every = false;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let w = (ui.available_width() - 16.0) / 5.0;
                    for (icon, name, d, what) in POINTS { let r = ui.add_enabled_ui(some, |ui| icon_tile(ui, icon, name, kind == Some(d), w)).inner.on_hover_text(what); if some { hit(r, d); } }
                });
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let w = (ui.available_width() - 28.0) / 8.0;
                    for (icon, name, d, on, what) in [
                    [(Icon::Side, "Straight", Some(Do::Straight), lines, "The sides between the points"), (Icon::Curve, "Curved", Some(Do::Curved), curves, "The sides between the points"), (Icon::Flow, "One curve", Some(Do::Flow), false, "Smooth through all the points, going on from what is beside them"), (Icon::Balance, "Balance", Some(Do::Balance), false, "Both handles of a curve pull alike")],
                    [(Icon::AddPoint, "Add", Some(Do::Between), false, "One more between the points"), (Icon::LosePoint, "Remove", Some(Do::Remove), false, "The shape closes over it"), (Icon::Clean, "Clean up", Some(Do::Clean), false, "As few points as the shape needs, where a curve turns"), (Icon::Every, "Pick all", None, false, "Ctrl A")],
                    ].into_iter().flatten() {
                            let can = some || matches!(d, None | Some(Do::Clean));
                            let r = ui.add_enabled_ui(can, |ui| icon_tile(ui, icon, name, on && some, w)).inner.on_hover_text(what);
                            if !can { continue; }
                            match d { Some(d) => hit(r, d), None => every |= r.clicked() }
                    }
                });
                if every { e.pick_all(); }
                if let Some(arms) = e.arms() {
                    let half = (ui.available_width() - 6.0) / 2.0;
                    for (out, name, arm) in [(false, "In", arms[0]), (true, "Out", arms[1])] {
                        let Some((mut long, mut way)) = arm else { continue };
                        let new = ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 6.0; number(ui, name, &mut long, half) | number(ui, "Angle", &mut way, half) }).inner;
                        if new { e.set_arm(out, long, way); said.changed = true; }
                    }
                }
                if !some { note(ui, "Pick points on the page first, by a click or with a frame around them."); }
            }
            if e.corners() > 0 && part == Some(Part::Points) {
                heading(ui, "Corners");
                let mut soft = e.soft();
                if fader(ui, "Roundness", &whole(soft), &mut soft, 0.0..=200.0, 0.0, H).on_hover_text("Of the points picked, or of every corner when none is. It follows the curves beside it, and stays as easy to change.").changed() { said.changed |= e.act(Do::Soft(soft.round()), here.top, here.space); }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let w = (ui.available_width() - 12.0) / 4.0;
                    for (bend, icon, name, what) in BENDS { hit(icon_tile(ui, icon, name, soft > 0.0 && e.bend() == bend, w).on_hover_text(what), Do::Bend(bend)); }
                });
            }
            if part == Some(Part::Place) {
                said.changed |= place_numbers(ui, e, here.shift);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let w = (ui.available_width() - 12.0) / 4.0;
                    for (icon, name, d) in [(Icon::FlipAcross, "Flip left to right", Do::FlipAcross), (Icon::FlipDown, "Turn upside down", Do::FlipDown), (Icon::TurnLeft, "A quarter turn left", Do::TurnLeft), (Icon::TurnRight, "A quarter turn right", Do::TurnRight)] { hit(icon_cell(ui, icon, name, true, w), d); }
                });
                let things = e.things();
                if things > 0 { ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let w = (ui.available_width() - 28.0) / 8.0;
                    for (icon, name, how) in [(Icon::AlignLeft, "Align left", Align::Left), (Icon::AlignCentre, "Align centres", Align::Centre), (Icon::AlignRight, "Align right", Align::Right), (Icon::AlignTop, "Align tops", Align::Top), (Icon::AlignMiddle, "Align middles", Align::Middle), (Icon::AlignBottom, "Align bottoms", Align::Bottom)] { hit(icon_cell(ui, icon, name, true, w), Do::Align(how)); }
                    for (icon, name, across) in [(Icon::SpaceAcross, "Space out across", true), (Icon::SpaceDown, "Space out down", false)] { let r = icon_cell(ui, icon, name, things > 2, w); if things > 2 { hit(r, Do::SpaceOut(across)); } }
                }); }
            }
            if let Some(d) = go { said.changed |= e.act(d, here.top, here.space); self.done = Some(d); }
            if hot != self.done { self.done = None; }
            if let Some(d) = hot.filter(|d| self.done != Some(*d) && *d != Do::Remove) { let mut t = e.clone(); if t.act(d, here.top, here.space) && t.outline != e.outline { trial = Some(self.covers(&t)); } }
        }
        if trial.is_some() || self.shown_trial { self.shown_trial = trial.is_some(); ui.ctx().request_repaint(); }
        self.trial = trial;

        if self.chosen.is_empty() { match here.end {
            None => {
                // Correcting is done where it is drawn: in the Regular, or at the end this weight leans to.
                let ends = if self.weight < 400.0 { [200.0, 400.0] } else { [400.0, 900.0] };
                note(ui, &format!("Made from {} and {}. Correct it there.", weight_name(ends[0]), weight_name(ends[1])));
                ui.horizontal_wrapped(|ui| for w in ends { if button(ui, &weight_name(w), true).clicked() { said.weight = Some(w); } });
            }
            Some(1) => {}
            Some(e) => if fold(ui, "Weight", &format!("{} in {}", names::label(c), weight_name(self.weight)), None) {
                let trims = if e == 0 { &mut self.project.thin_trims } else { &mut self.project.heavy_trims };
                let mut t = trims.get(&c).copied().unwrap_or_default();
                let x = fader(ui, "Stroke", &percent(t.stroke), &mut t.stroke, 0.4..=1.6, 1.0, 36.0).changed();
                let y = fader(ui, "Width", &percent(t.width), &mut t.width, 0.7..=1.3, 1.0, 36.0).changed();
                if x || y { if t == Trim::default() { trims.remove(&c); } else { trims.insert(c, t); } }
                note(ui, "Points can move here. Add or remove them in Regular.");
            }
        } }
        if part == Some(Part::Space) {
            heading(ui, "Around this letter");
            self.room(ui, c);
            heading(ui, "Heights of the font");
            self.heights(ui);
        }
        if part == Some(Part::Style) {
            let k = &mut self.open[2];
            choice(ui, k, &[(Part::Corners, "Corners"), (Part::Serifs, "Serifs"), (Part::Traps, "Ink traps")]);
            let k = *k;
            self.details(ui, c, k);
        }
        if part != Some(Part::Points) || mark { return; }
        let touched = self.project.edits.contains_key(&c) || self.project.thin_fixes.contains_key(&c) || self.project.heavy_fixes.contains_key(&c);
        if self.chosen.is_empty() && touched && button(ui, "Back to the drawing", true).clicked() { said.forget = true; }
        if !here.phone { ui.add_space(4.0); note(ui, "Shift click picks one more. Double-click a side to add a point, a point to make it smooth. Shift keeps to 45° and 90°. With Alt a handle moves by itself, and a point gives new ones. Hold Space to see the letter alone."); }
    }

    /// The layer in hand, or the several. Gives back what the button under the pointer would make.
    fn layer_part(&mut self, ui: &mut Ui, here: &Here, said: &mut Said) -> Option<Outline> {
        let c = self.letter;
        let several = self.chosen.len() > 1;
        if several { heading(ui, "Make one shape"); }
        let mut trial = None;
        if several {
            let mut into = None;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let w = (ui.available_width() - 12.0) / 4.0;
                for ((mode, name, _), what) in OVER.into_iter().zip(INTO) {
                    let r = icon_tile(ui, icon_of(mode), name, false, w).on_hover_text(what);
                    if r.clicked() { into = Some(mode); } else if r.hovered() { trial = Some(self.merged(mode)); }
                }
            });
            if let Some(m) = into { self.deed(Deed::Merge(m)); said.deed = true; return None; }
        } else {
            let i = self.chosen[0];
            let start = if self.project.bare.contains(&c) { vec![] } else { self.family.as_ref().and_then(|f| f.drawn.get(&c)).cloned().unwrap_or_default() };
            let Some(all) = self.project.layers.get_mut(&c) else { return None };
            let Some(l) = all.get_mut(i) else { return None };
            ui.add(egui::TextEdit::singleline(&mut l.name).margin(egui::Margin::symmetric(12, 8)).desired_width(f32::INFINITY)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Layer name"));
            let hot = pick(ui, &mut l.mode, &OVER.map(|(m, name, what)| (m, icon_of(m), name, what)));
            let mut line = l.line.is_some();
            if pick(ui, &mut line, &[(false, Icon::Filled, "Filled", "The points are its edge"), (true, Icon::Line, "Line", "The points are its middle, and it has a thickness")]).is_some() { let mut k = l.clone(); k.line = if line { None } else { Some(self.nib.unwrap_or(Line { width: here.stem.round(), ..Line::default() })) }; trial = Some(k.shape()); }
            if line != l.line.is_some() { l.line = line.then(|| self.nib.unwrap_or(Line { width: here.stem.round(), ..Line::default() })); said.deed = true; }
            if let Some(k) = &mut l.line {
                let was = *k;
                fader(ui, "Thickness", &whole(k.width), &mut k.width, 4.0..=300.0, here.stem.round(), H);
                pick(ui, &mut k.cap, &[(Cap::Flat, Icon::CapFlat, "Flat", "Ends where the points do"), (Cap::Round, Icon::CapRound, "Round", "Half a circle past the points"), (Cap::Square, Icon::CapSquare, "Square", "As far past the points, and square")]);
                pick(ui, &mut k.round, &[(false, Icon::Sharp, "Sharp turns", "Corners as drawn"), (true, Icon::BendRound, "Round turns", "Round on the outside")]);
                fader(ui, "Thin strokes", &percent(k.thin), &mut k.thin, 0.05..=1.0, 1.0, H).on_hover_text("As with a broad pen: how thick it is along the nib, beside across it.");
                if k.thin < 0.995 { fader(ui, "Pen angle", &degrees(k.angle), &mut k.angle, -90.0..=90.0, 30.0, H); }
                if *k != was { self.nib = Some(*k); }
            }
            fader(ui, "Grow", &signed(l.grow), &mut l.grow, -80.0..=80.0, 0.0, H).on_hover_text("Larger or smaller all around, by as much everywhere.");
            l.grow = l.grow.round();
            if let Some(mode) = hot { let mut k: Vec<Layer> = all.clone(); k[i].mode = mode; trial = Some(if self.project.mark { family::stack_fine(start, &k, &self.project.serifs_of(c)) } else { family::stack(start, &k, &mut vec![]) }); }
        }
        if let Some(t) = self.project.layers.get(&c).and_then(|l| l.get(self.chosen[0])).and_then(|l| l.tie).filter(|_| !several) {
            let all = self.project.sharing(t.part);
            let mut others: Vec<char> = all.iter().copied().filter(|k| *k != c).collect();
            others.dedup();
            let here = all.iter().filter(|k| **k == c).count();
            note(ui, &match (others.is_empty(), here) { (true, 1) => "A part that no other letter has by now.".into(), (true, n) => format!("A part that is in this letter {n} times. Change one and all change."), _ => format!("Shared with {}. Change one and all change. Where it stands, and which way it is flipped, is its own.", others.iter().map(char::to_string).collect::<Vec<_>>().join(" ")) });
            if button(ui, "Make it its own", true).on_hover_text("It stays as it is, and no longer changes with the others.").clicked() { self.project.layers.get_mut(&c).unwrap()[self.chosen[0]].tie = None; }
        }
        if self.project.mark { return trial; }
        heading(ui, "On other letters");
        faces(ui, &mut self.together, &[(true, Face::Icon(Icon::Link), "Change together", "Change one and all change."), (false, Face::Icon(Icon::Copy), "Copies", "Each is its own from then on.")]);
        let mut put = false;
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.put_on).hint_text("HEFT").margin(egui::Margin::symmetric(12, 8)).desired_width(ui.available_width() - 150.0)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Letters to put it on"));
            put = button(ui, "Put on these", !self.put_on.trim().is_empty()).clicked();
        });
        if put {
            let on: Vec<char> = self.put_on.chars().filter(|k| !k.is_whitespace() && *k != c).collect();
            if self.together { for &i in &self.chosen { self.project.share(c, i, &on); } self.put_on.clear(); }
            let new: Vec<Layer> = self.chosen.iter().filter_map(|&k| self.project.layers.get(&c)?.get(k).cloned()).map(|l| Layer { tie: None, ..l }).collect();
            for k in std::mem::take(&mut self.put_on).chars().filter(|k| !k.is_whitespace() && *k != c) { self.project.layers.entry(k).or_default().extend(new.iter().cloned()); }
        }
        trial
    }

    /// Corners, ink traps and serifs, seen from one letter: whether it has them, and whether they are everyone's or its own.
    pub fn details(&mut self, ui: &mut Ui, c: char, part: Part) {
        let mark = self.project.mark;
        let p = &mut self.project;
        let mut own = p.own.get(&c).copied().unwrap_or_default();
        let mut off = p.without.get(&c).copied().unwrap_or_default();
        let (traps, serifs, edges) = (p.traps_of(c), p.serifs_of(c), p.edges_of(c));
        let words = [(false, "On every letter"), (true, "Only on this")];
        // An o has no end to put one on. Better to say so than to seem broken.
        let all = p.layers.get(&c).map_or(&[][..], |l| l);
        let bare = mark && serifs.on && !all.is_empty() && !all.iter().any(|l| l.on && l.mode == Mode::Add && l.serifed(&serifs) != l.solid());
        let none: &[&str] = if bare { &["Serifs"] } else { &[] };
        macro_rules! detail { ($part:expr, $title:literal, $field:ident, $now:expr, $controls:ident) => { if part == $part {
            let mut on = $now.on;
            let open = switched(ui, $title, &mut on);
            if on != $now.on {
                off.$field = false;
                if on { if !own.$field.unwrap_or(p.$field).on { own.$field = Some({ let mut k = $now; k.on = true; k }); } }
                else if p.$field.on { off.$field = true; } else { own.$field = None; }
            }
            if open {
                let mut only = own.$field.is_some();
                if !mark && choice(ui, &mut only, &words) { if only { own.$field = Some(p.$field); } else if let Some(k) = own.$field.take() { if !p.$field.on { p.$field = k; } } }
                if none.contains(&$title) { note(ui, "No serif has a place here: they go on straight ends, and these shapes have none."); }
                if let Some(k) = &mut own.$field { $controls(ui, k); } else { $controls(ui, &mut p.$field); }
            }
        } } }
        let edge_part = |ui: &mut Ui, e: &mut Edges| edge_controls(ui, e, !mark);
        detail!(Part::Corners, "All corners", edges, edges, edge_part);
        detail!(Part::Traps, "Ink traps", traps, traps, trap_controls);
        let serif_part = |ui: &mut Ui, s: &mut Serifs| serif_controls(ui, s, !mark);
        detail!(Part::Serifs, "Serifs", serifs, serifs, serif_part);
        if own == Default::default() { p.own.remove(&c); } else { p.own.insert(c, own); }
        if off == Default::default() { p.without.remove(&c); } else { p.without.insert(c, off); }
    }

    /// The space at the sides of one letter.
    pub fn room(&mut self, ui: &mut Ui, c: char) {
        self.room_numbers(ui, c);
        if self.project.sides.contains_key(&c) && button(ui, "Back to its own space", true).on_hover_text("As it was worked out from the white at its sides").clicked() { self.project.sides.remove(&c); }
    }

    /// The space at the left of a letter, all it takes, and the space at its right: to pull or to type.
    pub fn room_numbers(&mut self, ui: &mut Ui, c: char) {
        let Some(s) = self.family.as_ref().and_then(|f| f.glyphs.get(&c)).filter(|g| !g.built).map(|g| g.at(self.weight)) else { return };
        let Some(b) = outline::bounds(&s.outline) else { return };
        let was = [b.x0, s.advance, s.advance - b.x1];
        let mut now = was;
        let mono = self.project.mono.is_some();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let w = (ui.available_width() - 8.0) / 3.0;
            // The words where there is room for them.
            let short = w < 88.0;
            for ((name, what), v) in [("Left", "Space before the letter, in every weight"), ("Width", if mono { "What each letter of the font takes" } else { "All the letter takes, with its space. More goes to the right" }), ("Right", "Space after the letter, in every weight")].into_iter().zip(&mut now) {
                ui.scope(|ui| number(ui, if short { &name[..1] } else { name }, v, w)).response.on_hover_text(what);
            }
        });
        let d = [now[0] - was[0], now[1] - was[1], now[2] - was[2]];
        if d[1] != 0.0 { if let Some(w) = &mut self.project.mono { *w = (*w + d[1]).clamp(100.0, 2000.0); } else { self.project.add_room(c, 0.0, d[1].max(b.x1 - s.advance - 400.0)); } }
        if d[0] != 0.0 || d[2] != 0.0 { self.project.add_room(c, d[0], d[2]); }
    }

    /// The font's heights. Whoever changes one wants the letters there too.
    fn heights(&mut self, ui: &mut Ui) {
        let m = self.project.heights.on(self.family.as_ref().map_or(Metrics::default(), |f| f.metrics));
        let mut to = m;
        // The longest word has a minus after it.
        let wide = ui.available_width() - 6.0;
        for (a, b) in [(("Ascender", &mut to.ascender), ("Capitals", &mut to.cap)), (("x-height", &mut to.x_height), ("Descender", &mut to.descender))] {
            ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 6.0; number(ui, a.0, a.1, wide * 0.47); number(ui, b.0, b.1, wide * 0.53); });
        }
        if to != m { self.project.set_heights(&m, &to); }
        note(ui, "For every letter. What is drawn follows, and its strokes stay as thick.");
    }

    /// What goes for every letter: the part of the inspector that is always the same.
    pub fn style(&mut self, ui: &mut Ui, phone: bool) {
        if self.project.mark { return self.whole_mark(ui, phone); }
        let p = &self.project;
        let part = tabs(ui, &mut self.open[1], &[(Part::Shape, "Shape", p.blocks.is_some()), (Part::Version, "Version", p.seen != Kind::Plain), (Part::Corners, "Corners", p.edges.on), (Part::Serifs, "Serifs", p.serifs.on), (Part::Traps, "Ink traps", p.traps.on)]).unwrap_or(Part::Shape);
        if part == Part::Shape { heading(ui, "Heights"); self.heights(ui); }
        let p = &mut self.project;

        if part == Part::Shape {
        heading(ui, "Shape");
        if p.blocks.is_none() || !p.letters.is_empty() {
            fader(ui, "Width", &percent(p.width), &mut p.width, 0.55..=1.6, 1.0, H);
            fader(ui, "Bars", &percent(p.contrast), &mut p.contrast, 0.2..=1.3, 1.0, H);
        }
        let mut mono = p.mono.is_some();
        choice(ui, &mut mono, &[(false, "Own widths"), (true, "Monospaced")]);
        if mono != p.mono.is_some() { p.mono = mono.then_some(p.blocks.map_or(600.0, |b| b.width + b.slit)); }
        if let Some(w) = &mut p.mono { fader(ui, "Each letter takes", &whole(*w), w, 300.0..=1000.0, 600.0, H); }
        }

        if part == Part::Version {
            for (row, pictures) in KINDS.chunks(6).zip(version_pictures().chunks(6)) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let w = (ui.available_width() - 20.0) / 6.0;
                    for (k, path) in row.iter().zip(pictures) { if picture_tile(ui, path, k.name(), p.seen == *k, w).clicked() { p.seen = *k; } }
                });
            }
            version_controls(ui, p.seen, &mut p.effects);
            if p.seen != Kind::Plain {
                let mut made = p.made.contains(&p.seen);
                if choice(ui, &mut made, &[(false, "Only to look at"), (true, "Export it too")]) { if made { p.made.insert(p.seen); } else { p.made.remove(&p.seen); if p.made.is_empty() { p.made.insert(Kind::Plain); } } }
            }
        }

        if part == Part::Corners && switched(ui, "Corners", &mut p.edges.on) {
            edge_controls(ui, &mut p.edges, true);
        }

        if part == Part::Serifs && switched(ui, "Serifs", &mut p.serifs.on) {
            serif_controls(ui, &mut p.serifs, true);
        }

        if part == Part::Traps && switched(ui, "Ink traps", &mut p.traps.on) {
            trap_controls(ui, &mut p.traps);
        }

        if part != Part::Shape { return; }
        let mut on = p.blocks.is_some();
        let open = switched(ui, "Blocks", &mut on);
        if on != p.blocks.is_some() {
            p.blocks = on.then(Blocks::default);
            if p.letters.is_empty() { p.mono = p.blocks.map(|b| b.width + b.slit); }
        }
        if let Some(k) = p.blocks.as_mut().filter(|_| open) {
            let before = *k;
            if !p.letters.is_empty() { note(ui, "They fill in the letters you haven’t drawn."); }
            fader(ui, "Fill", &percent(k.fill), &mut k.fill, 0.0..=1.0, 1.0, H);
            fader(ui, "Slits", &whole(k.slit), &mut k.slit, 8.0..=110.0, 30.0, H);
            fader(ui, "Width", &whole(k.width), &mut k.width, 260.0..=900.0, 520.0, H);
            if k.fill > 0.995 { note(ui, "Solid: only the slits are left, so the weights above Regular look the same."); }
            faces(ui, &mut k.unicase, &[(false, Face::Word("Aa"), "Small letters", ""), (true, Face::Word("AA"), "Only capitals", "")]);
            if !k.unicase { fader(ui, "Their height", &whole(k.x_height), &mut k.x_height, 380.0..=600.0, 520.0, H); }
            pick(ui, &mut k.corner, &[(Corner::Square, Icon::Sharp, "Square", "As sharp as they come"), (Corner::Round, Icon::BendRound, "Round", "A part of a circle"), (Corner::Cut, Icon::BendStraight, "Cut", "Straight across")]);
            if k.corner != Corner::Square { fader(ui, "Corners", &whole(k.radius), &mut k.radius, 4.0..=240.0, 60.0, H); }
            if (before.width, before.slit) != (k.width, k.slit) { if let Some(m) = &mut p.mono { *m += k.width + k.slit - before.width - before.slit; } }
        }
    }
}

/// Where it is and how large, and how far it was turned and slanted since it was taken in hand.
/// How the two handles of a point go together.
const POINTS: [(Icon, &str, Do, &str); 5] = [
    (Icon::Sharp, "Corner", Do::Corner, "Each side goes its own way"), (Icon::Free, "Free handles", Do::Free, "Each handle moves by itself, and the shape stays as it is"),
    (Icon::Smooth, "Smooth", Do::Smooth, "In one line, each as long as you like"), (Icon::Equal, "Even", Do::Even, "In one line and as long as each other"),
    (Icon::Auto, "Automatic", Do::Auto, "Worked out from the points beside it, also when they move"),
];

fn place_numbers(ui: &mut Ui, e: &mut Editor, shift: f64) -> bool {
    let half = (ui.available_width() - 6.0) / 2.0;
    let Some(f) = e.frame() else { return false };
    let (mut x, mut y, mut w, mut h) = (f.x0 + shift, f.y0.round() + 0.0, f.width(), f.height());
    let [mut turn, mut slant] = e.tilt;
    let (mut hit, mut tilted) = (false, false);
    let pair = |ui: &mut Ui, a: (&str, &mut f64), b: (&str, &mut f64)| ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 6.0; number(ui, a.0, a.1, half) | number(ui, b.0, b.1, half) }).inner;
    hit |= pair(ui, ("X", &mut x), ("Y", &mut y));
    hit |= pair(ui, ("W", &mut w), ("H", &mut h));
    tilted |= pair(ui, ("Turn", &mut turn), ("Slant", &mut slant));
    if hit { e.set_frame(f, KRect::new(x - shift, y, x - shift + w.max(0.0), y + h.max(0.0))); }
    if tilted {
        if turn != e.tilt[0] { e.turn(turn - e.tilt[0]); }
        // Slanted by the difference of the two, so that going back to 0 is going back.
        let slant = slant.clamp(-75.0, 75.0);
        if slant != e.tilt[1] { let t = |d: f64| d.to_radians().tan(); e.slant((t(slant) - t(e.tilt[1])).atan().to_degrees()); }
        e.tilt = [turn, slant];
    }
    hit || tilted
}

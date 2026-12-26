//! One letter as a design: its layers, its points, and what the inspector says about them.

use crate::app::{percent, scroll, signed, weight_name, App, Tab};
use crate::draw::{self, Icon};
use crate::edit::{Align, Ask, Editor, Lines};
use crate::parts::*;
use crate::theme::{brand, medium};
use crate::tools::Tool;
use crate::window::{group, place};
use egui::{pos2, vec2, Align2, Rect, Sense, Stroke, Ui};
use gutenberg_core::blocks::Corner;
use gutenberg_core::details::SERIFS;
use gutenberg_core::kurbo::{Point, Rect as KRect};
use gutenberg_core::{family, names, outline, Blocks, Layer, Metrics, Mode, Serifs, Side, Tip, Traps, Trim};

/// What a layer was drawn as, for as long as it keeps the name; or what it does, when it isn't just added.
fn shape_of(l: &Layer) -> Icon {
    if l.mode != Mode::Add { return icon_of(l.mode); }
    match l.name.split(' ').next() { Some("Oval") => Icon::Oval, Some("Triangle") => Icon::Triangle, Some("Pill") => Icon::Pill, Some("Path") => Icon::Pen, Some("Shape") => Icon::Points, _ => Icon::Box }
}
fn icon_of(m: Mode) -> Icon { match m { Mode::Add => Icon::Join, Mode::Cut => Icon::Cut, Mode::Cross => Icon::Cross, Mode::Except => Icon::Except, Mode::Guide => Icon::Guide } }

/// What shapes can do to each other. The same names for a layer over others and for several made into one.
const WAYS: [(Mode, &str); 4] = [(Mode::Add, "Add"), (Mode::Cut, "Cut"), (Mode::Cross, "Cross"), (Mode::Except, "Except")];

const H: f32 = 34.0;
fn whole(v: f64) -> String { format!("{v:.0}") }
fn degrees(v: f64) -> String { format!("{v:.0}°") }

fn serif_controls(ui: &mut Ui, s: &mut Serifs) {
    for row in SERIFS.chunks(3) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let w = (ui.available_width() - 12.0) / 3.0;
            for (name, k) in row {
                let k = Serifs { on: true, ..*k };
                if tile(ui, name, *s == k, w).clicked() { *s = k; }
            }
        });
    }
    let home = SERIFS.iter().map(|k| k.1).min_by(|a, b| { let d = |k: &Serifs| (k.thickness - s.thickness).abs() + (k.bracket - s.bracket).abs(); d(a).total_cmp(&d(b)) }).unwrap();
    fader(ui, "Length", &whole(s.length), &mut s.length, 0.0..=150.0, home.length, H);
    fader(ui, "Thickness", &whole(s.thickness), &mut s.thickness, 4.0..=140.0, home.thickness, H);
    fader(ui, "Bracket", &whole(s.bracket), &mut s.bracket, 0.0..=260.0, home.bracket, H);
    fader(ui, "Curve", &percent(s.curve), &mut s.curve, 0.0..=1.0, home.curve, H);
    fader(ui, "Follows weight", &percent(s.grows), &mut s.grows, 0.0..=1.0, home.grows, H);
}

fn trap_controls(ui: &mut Ui, t: &mut Traps) {
    fader(ui, "Width", &whole(t.width), &mut t.width, 6.0..=80.0, 26.0, H).on_hover_text("The same in every weight from Regular up.");
    fader(ui, "Depth", &whole(t.depth), &mut t.depth, 10.0..=200.0, 70.0, H);

    heading(ui, "Path");
    let mut bent = t.bend != 0.0;
    if choice(ui, &mut bent, &[(false, "Straight"), (true, "Follow curve")]) { t.bend = if bent { 1.0 } else { 0.0 }; }
    if bent {
        fader(ui, "Bend", &percent(t.bend), &mut t.bend, 0.1..=3.0, 1.0, H);
        note(ui, "The edge of the arch goes on into the stem. Between two straight strokes it stays straight.");
    }

    heading(ui, "End");
    choice(ui, &mut t.tip, &[(Tip::Square, "Flat"), (Tip::Round, "Round"), (Tip::Point, "Point")]);
    if t.tip == Tip::Square {
        let mut own = t.angle != 90.0;
        if choice(ui, &mut own, &[(false, "At 90°"), (true, "Own angle")]) { t.angle = if own { 60.0 } else { 90.0 }; }
        // A hair off 90, or pulling past it would put the slider away.
        if own { fader(ui, "Angle", &degrees(t.angle), &mut t.angle, 30.0..=150.0, 60.0, H); if t.angle == 90.0 { t.angle = 90.01; } }
    }

    heading(ui, "Corners");
    fader(ui, "Up to", &degrees(t.open), &mut t.open, 30.0..=130.0, 68.0, H).on_hover_text("Past 90° the square corners of E and H get one too.");
    choice(ui, &mut t.slanted, &[(true, "All joins"), (false, "Only on curves")]);
}

/// Lining up what is picked, and giving three or more as much room between them.
fn align_row(ui: &mut Ui, e: &mut Editor, top: f64, space: (f64, f64)) -> bool {
    let things = e.things();
    if things == 0 { return false; }
    let mut hit = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let w = (ui.available_width() - 28.0) / 8.0;
        for (icon, name, how) in [(Icon::AlignLeft, "Align left", Align::Left), (Icon::AlignCentre, "Align centres", Align::Centre), (Icon::AlignRight, "Align right", Align::Right), (Icon::AlignTop, "Align tops", Align::Top), (Icon::AlignMiddle, "Align middles", Align::Middle), (Icon::AlignBottom, "Align bottoms", Align::Bottom)] {
            if icon_cell(ui, icon, name, true, w) { hit |= e.align(how, top, space); }
        }
        for (icon, name, across) in [(Icon::SpaceAcross, "Space out across", true), (Icon::SpaceDown, "Space out down", false)] {
            if icon_cell(ui, icon, name, things > 2, w) { hit |= e.space_out(across); }
        }
    });
    hit
}

impl App {
    /// The layers of the letter, the top one first: what is put on the finished letter, then shapes, then the drawing.
    pub fn layer_list(&mut self, ui: &mut Ui) {
        let c = self.letter;
        ui.spacing_mut().item_spacing.y = 2.0;
        let mut off = self.project.without.get(&c).copied().unwrap_or_default();
        let own = self.project.own.get(&c).copied().unwrap_or_default();
        for (on, icon, name, out) in [(own.traps.unwrap_or(self.project.traps).on, Icon::Trap, "Ink traps", &mut off.traps), (own.serifs.unwrap_or(self.project.serifs).on, Icon::Serif, "Serifs", &mut off.serifs)] {
            if !on { continue; }
            let mut seen = !*out;
            list_row(ui, icon, name, false, Some(&mut seen)).on_hover_text("The eye leaves it out of this letter.");
            *out = !seen;
        }
        if off == Default::default() { self.project.without.remove(&c); } else { self.project.without.insert(c, off); }
        let mut ask = None;
        let mut order = None;
        let (more, touch) = ui.input(|i| (i.modifiers.shift || i.modifiers.command, i.has_touch_screen()));
        if let Some(all) = self.project.layers.get_mut(&c) {
            let (n, top, tall) = (all.len(), ui.cursor().top(), 32.0);
            for (i, l) in all.iter_mut().enumerate().rev() {
                let on = self.chosen.contains(&i);
                let mut row = list_row(ui, shape_of(l), &l.name, on, Some(&mut l.on));
                // A finger that stays on it does what Shift does.
                let more = more || row.long_touched();
                if row.clicked() || row.long_touched() { ask = Some(if !more { Ask::Only(Some(i)) } else if on { Ask::Several(self.chosen.iter().copied().filter(|k| *k != i).collect()) } else { Ask::Also(i) }); }
                // Pulled up or down it takes another place. With a finger the list scrolls instead.
                if touch { continue; }
                row = row.interact(Sense::click_and_drag());
                let Some(p) = row.interact_pointer_pos().filter(|_| row.dragged() || row.drag_stopped()) else { continue };
                let slot = ((p.y - top) / tall).round().clamp(0.0, n as f32);
                ui.painter().hline(row.rect.x_range(), top + slot * tall - 1.0, Stroke::new(2.0, brand(ui).red));
                if row.drag_stopped() { let to = n - slot as usize; order = Some((i, if to > i { to - 1 } else { to })); }
            }
            if let Some((from, to)) = order { let l = all.remove(from); all.insert(to, l); self.chosen = vec![to]; }
        }
        let has = self.project.letters.contains_key(&c) || self.project.edits.contains_key(&c);
        if has || self.family.as_ref().is_some_and(|f| f.drawn.contains_key(&c)) {
            let mut seen = !self.project.bare.contains(&c);
            let was = seen;
            if list_row(ui, if has { Icon::Points } else { Icon::Blocks }, if has { "Drawing" } else { "Blocks" }, self.chosen.is_empty() && seen, Some(&mut seen)).clicked() { ask = Some(Ask::Only(None)); seen = true; }
            if seen != was { if seen { self.project.bare.remove(&c); } else { self.project.bare.insert(c); } }
        } else if self.project.layers.get(&c).is_none_or(Vec::is_empty) { note(ui, "Nothing here yet. Take the pen, a box or an oval."); }
        if let Some(a) = ask { self.answer(a); self.take_tool(Tool::Select); self.weight = 400.0; }
        ui.spacing_mut().item_spacing.y = 8.0;
    }

    /// Takes the layers in hand that were asked for.
    fn answer(&mut self, a: Ask) {
        match a {
            Ask::Only(l) => self.chosen = l.into_iter().collect(),
            Ask::Take(l) => self.chosen = vec![l],
            Ask::Also(l) => self.chosen.push(l),
            Ask::Several(all) => self.chosen = all,
        }
        self.chosen.sort_unstable();
        self.chosen.dedup();
    }

    /// Makes the layers in hand one, in the place and with the name of the lowest.
    fn combine(&mut self, mode: Mode) {
        let Some(all) = self.project.layers.get_mut(&self.letter) else { return };
        let made = family::merge(&self.chosen.iter().map(|&i| outline::tidy(&all[i].outline(), 1000.0)).collect::<Vec<_>>(), mode);
        if made.is_empty() { self.message = Some("Nothing would be left of these. Lay them over each other first.".into()); return; }
        all[self.chosen[0]].path = outline::path(&made).to_svg();
        for &i in self.chosen[1..].iter().rev() { all.remove(i); }
        self.chosen.truncate(1);
        self.editor = None;
    }

    pub fn add_layer(&mut self, path: String, name: &str) {
        let all = self.project.layers.entry(self.letter).or_default();
        let n = all.iter().filter(|l| l.name.starts_with(name)).count();
        all.push(Layer { name: if n == 0 { name.into() } else { format!("{name} {}", n + 1) }, path, mode: Mode::Add, on: true });
        self.chosen = vec![all.len() - 1];
        self.take_tool(Tool::Select);
        self.editor = None;
    }

    pub fn points(&mut self, ui: &mut Ui, stage: Rect, side: Rect, phone: bool) {
        let b = brand(ui);
        let c = self.letter;
        let g = self.family.as_ref().and_then(|f| f.glyphs.get(&c)).cloned();
        let m = self.family.as_ref().map_or(Metrics::default(), |f| f.metrics);
        let layers = self.project.layers.get(&c).map_or(0, Vec::len);
        // Layers belong to the Regular. In another weight there is only the result.
        if g.is_none() { self.weight = 400.0; }
        if self.weight != 400.0 { self.chosen.clear(); }
        self.chosen.retain(|&i| i < layers);
        let built = g.as_ref().is_some_and(|g| g.built);
        let end = [200.0, 400.0, 900.0].iter().position(|w| *w == self.weight).filter(|_| !built);
        let (mut changed, mut weight, mut letter, mut forget) = (false, None, None, false);
        let shift = g.as_ref().map_or([0.0; 3], |g| g.shift);
        // A letter still to draw is there as a shadow, on a page of its width, to draw over.
        let ghost = self.guide.glyphs.get(&c).filter(|_| g.is_none() && layers == 0 && self.settings.ghosts).map(|g| g.at(400.0));
        let advance = |i: usize| g.as_ref().map_or((0.0, ghost.as_ref().map_or(600.0, |s| s.advance)), |g| (-g.shift[i], g.masters[i].advance - g.shift[i]));
        // Shown under the points when the finished letter is more than what is being edited.
        let same_size = self.project.width == 1.0 && self.project.contrast == 1.0;
        let dressed = layers > 0 || self.project.serifs_of(c).on || self.project.traps_of(c).on;
        let under = match (&g, end) {
            (Some(g), Some(e)) if dressed && (e != 1 || same_size) => outline::map(&g.masters[e].outline, |p| Point::new(p.x - g.shift[e], p.y)),
            _ => ghost.as_ref().map(|s| s.outline.clone()).unwrap_or_default(),
        };
        let mode = self.chosen.first().and_then(|&i| self.project.layers.get(&c)?.get(i)).map(|l| l.mode);
        // Keys are for what is being drawn until it is done, and Escape is for the tool.
        let free = self.over.is_none() && self.pen.is_empty() && self.begun.is_none() && (self.tool == Tool::Select || !ui.input(|i| i.key_pressed(egui::Key::Escape)));
        // One shape alone goes up to where letters like this one end.
        let top = if !c.is_lowercase() { m.cap } else if "bdfhklþß".contains(c) { m.ascender } else { m.x_height };
        let mut ask = None;
        let lines = Lines { keys: free, at: vec![m.descender.round(), 0.0, m.x_height, m.cap, m.ascender], under, cuts: mode == Some(Mode::Cut),
            names: if self.settings.names && !phone { &["Descender", "Baseline", "x-height", "Capitals", "Ascender"] } else { &[] }, snap: self.settings.snap, paper: self.settings.paper, leap: self.settings.leap };

        let mut now = vec![];
        if let Some(end) = end {
            let old = self.editor.take();
            // The Regular is edited as it was left; the ends as the engine and earlier moves made them.
            let drawing = if end != 1 { g.as_ref().map(|g| g.plain[end].clone()).unwrap_or_default() } else if self.project.bare.contains(&c) { vec![] } else {
                let kept = self.project.edits.get(&c).and_then(|p| gutenberg_core::kurbo::BezPath::from_svg(p).ok()).map(|p| outline::from_path(&p));
                kept.or_else(|| self.family.as_ref()?.drawn.get(&c).cloned()).unwrap_or_default()
            };
            let all: &[Layer] = if end == 1 { self.project.layers.get(&c).map_or(&[], |l| l) } else { &[] };
            // What is in hand, and beside it everything else there is to see.
            let hold = |chosen: &[usize], old: Option<Editor>| {
                let (mut o, mut owner) = (vec![], vec![]);
                for &i in chosen { let l = all[i].outline(); owner.extend(vec![i; l.len()]); o.extend(l); }
                if chosen.is_empty() { o = drawing.clone(); owner = vec![0; o.len()]; }
                let (mut e, new) = match old { Some(e) if e.ch == c && e.end == end && e.layers == chosen => (e, false), old => (Editor::new(c, end, chosen.to_vec()).see_as(old), true) };
                e.load(o.clone(), owner);
                if new && !chosen.is_empty() { e.pick_all(); }
                e.rest = if chosen.is_empty() || drawing.is_empty() { vec![] } else { vec![(None, drawing.clone(), Mode::Add)] };
                e.rest.extend(all.iter().enumerate().filter(|(i, l)| l.on && !chosen.contains(i)).map(|(i, l)| (Some(i), l.outline(), l.mode)));
                (e, o)
            };
            let mut e;
            (e, now) = hold(&self.chosen, old);
            changed = place(ui, "canvas", stage, |ui| e.show(ui, stage, &lines, advance(end)));
            if let Some(Ask::Take(l)) = e.ask {
                // Nothing was drawn yet: the same press goes to the layer it was meant for.
                self.chosen = vec![l];
                (e, now) = hold(&self.chosen, Some(e));
                changed = place(ui, "canvas", stage, |ui| e.show(ui, stage, &lines, advance(end)));
            }
            ask = e.ask.take();

            // Space takes the page in hand, whatever the tool.
            let tool = if ui.input(|i| i.key_down(egui::Key::Space)) && !ui.ctx().text_edit_focused() { Tool::Hand } else { self.tool };
            if tool != Tool::Select { if self.use_tool(ui, stage, tool, &mut e, &lines, m.stem) { return; } }
            else if end == 1 && e.any_picked() {
                // What can be done to the points in hand, on the page beside them.
                let words = stage.width() > 700.0;
                let bar = Rect::from_center_size(pos2(stage.center().x, stage.bottom() - 30.0), vec2(if words { 497.0 } else { 212.0 }, 42.0));
                floating(ui.painter(), bar, &b);
                let _ = ui.interact(bar, egui::Id::unique("point bar"), Sense::click_and_drag());
                place(ui, "point actions", bar.shrink(5.0), |ui| ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 1.0;
                    if icon_word(ui, Icon::Smooth, "Smooth", e.all_smooth(), words) { changed |= e.toggle_smooth(); }
                    if icon_word(ui, Icon::Curve, "Curve", e.all_curves(), words) { changed |= e.toggle_curve(); }
                    if icon_word(ui, Icon::AddPoint, "Add", false, words) { changed |= e.add_points(); }
                    if icon_word(ui, Icon::LosePoint, "Remove", false, words) { changed |= e.remove(); }
                    divide(ui);
                    if icon_word(ui, Icon::FlipAcross, if words { "Flip" } else { "Flip left to right" }, false, words) { changed |= e.flip(true); }
                    if icon_word(ui, Icon::FlipDown, if words { "Turn over" } else { "Turn upside down" }, false, words) { changed |= e.flip(false); }
                }));
            }
            self.editor = Some(e);
        } else if let Some(g) = &g {
            // Between the drawn weights, and for letters made of others, there is only something to look at.
            self.editor = None;
            let s = g.at(self.weight);
            let k = (stage.width() as f64 * 0.8 / s.advance).min(stage.height() as f64 * 0.72 / (m.ascender.max(outline::bounds(&s.outline).map_or(0.0, |b| b.y1)) - m.descender));
            let base = stage.center().y + ((m.cap + m.descender) / 2.0 * k) as f32;
            let left = stage.center().x - (s.advance * k / 2.0) as f32;
            let p = ui.painter().with_clip_rect(stage);
            for &y in &lines.at { p.hline(stage.x_range(), base - (y * k) as f32, Stroke::new(1.0, b.ink.gamma_multiply(0.16))); }
            draw::fill(&p, stage, &(draw::to_screen(vec2(left - stage.left(), base - stage.top()), (k * 1000.0) as f32) * outline::path(&s.outline)), b.ink);
        }

        // From letter to letter without leaving the stage.
        let mut order: Vec<char> = self.family.iter().flat_map(|f| f.glyphs.values()).filter(|g| !g.masters[1].outline.is_empty()).map(|g| g.ch).collect();
        if !order.contains(&c) { order.push(c); }
        order.sort_by_key(|c| (group(*c), *c));
        let i = order.iter().position(|k| *k == c).unwrap_or(0);
        let go = |by: usize| order[(i + by) % order.len()];
        if phone {
            for (by, x, word, icon) in [(order.len() - 1, stage.left() + 26.0, "Previous letter", Icon::Left), (1, stage.right() - 26.0, "Next letter", Icon::Right)] {
                let r = Rect::from_center_size(pos2(x, stage.top() + 74.0), vec2(36.0, 36.0));
                if place(ui, word, r, |ui| icon_button(ui, icon, word, false, true).clicked()) { letter = Some(go(by)); }
            }
        } else {
            let r = Rect::from_center_size(pos2(stage.center().x, stage.top() + 32.0), vec2(212.0, 40.0));
            let _ = ui.interact(r, egui::Id::unique("which letter"), Sense::click_and_drag());
            floating(ui.painter(), r, &b);
            if place(ui, "before", Rect::from_min_size(r.min + vec2(4.0, 4.0), vec2(32.0, 32.0)), |ui| icon_button(ui, Icon::Left, "Previous letter", false, true).clicked()) { letter = Some(go(order.len() - 1)); }
            if place(ui, "after", Rect::from_min_size(pos2(r.right() - 36.0, r.top() + 4.0), vec2(32.0, 32.0)), |ui| icon_button(ui, Icon::Right, "Next letter", false, true).clicked()) { letter = Some(go(1)); }
            let name = names::of(c);
            ui.painter().text(r.center(), Align2::CENTER_CENTER, if name.chars().count() > 1 && !name.starts_with("uni") { format!("{c}   {name}") } else { format!("{c}   U+{:04X}", c as u32) }, medium(13.0), b.ink);
        }
        self.tool_panel(ui, stage, phone);

        let mut editor = self.editor.take();
        place(ui, "letter", side, |ui| scroll(ui, "letter", |ui| {
            choice(ui, &mut self.styling, &[(false, "This letter"), (true, "Every letter")]);
            if self.styling { return self.style(ui); }
            if phone { self.layer_list(ui); }
            if built {
                let base = names::base(c);
                section(ui, &c.to_string(), None);
                note(ui, "Made from its letter and its accent. Change those, or draw it.");
                if button(ui, &format!("Go to {base}"), true).clicked() { letter = Some(base); }
                return;
            }
            let half = (ui.available_width() - 6.0) / 2.0;
            let mut numbers = |ui: &mut Ui, left: f64| {
                let Some(e) = &mut editor else { return };
                let Some(f) = e.frame() else { return };
                let (mut x, mut y, mut w, mut h) = (f.x0 - left, f.y0.round() + 0.0, f.width(), f.height());
                let mut hit = false;
                ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 6.0; hit |= number(ui, "X", &mut x, half); hit |= number(ui, "Y", &mut y, half); });
                ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 6.0; hit |= number(ui, "W", &mut w, half); hit |= number(ui, "H", &mut h, half); });
                if hit && e.end == 1 { e.set_frame(f, KRect::new(x + left, y, x + left + w.max(0.0), y + h.max(0.0))); changed = true; }
            };
            let drawing = self.family.as_ref().and_then(|f| f.drawn.get(&c));
            let one = self.project.layers.get(&c).is_some_and(|l| l.iter().any(|l| l.on && l.mode != Mode::Guide));
            let mut whole_letter: Option<&str> = None;
            if let Some(&i) = self.chosen.first() {
                let several = self.chosen.len() > 1;
                section(ui, if several { "Layers" } else { "Layer" }, None);
                numbers(ui, -shift[1]);
                if let Some(e) = &mut editor { changed |= align_row(ui, e, top, advance(1)); }
                let mut act_on: Option<&str> = None;
                let mut into = None;
                if several {
                    section(ui, "Make one shape", None);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let w = (ui.available_width() - 18.0) / 4.0;
                        for ((mode, name), what) in WAYS.into_iter().zip(["Everything in any of them", "The lowest, without the ones over it", "Only what they all have", "Without what two of them share"]) { if icon_tile(ui, icon_of(mode), name, false, w).on_hover_text(what).clicked() { into = Some(mode); } }
                    });
                } else if let Some(l) = self.project.layers.get_mut(&c).and_then(|l| l.get_mut(i)) {
                    ui.add(egui::TextEdit::singleline(&mut l.name).margin(egui::Margin::symmetric(12, 8)).desired_width(f32::INFINITY)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Layer name"));
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        let w = (ui.available_width() - 16.0) / 5.0;
                        for ((mode, name), what) in WAYS.into_iter().chain([(Mode::Guide, "Guide")]).zip(["Puts it on what is under it", "Takes it out of what is under it", "Leaves only what both have", "Leaves out what both have", "Only to draw by"]) { if icon_tile(ui, icon_of(mode), name, l.mode == mode, w).on_hover_text(what).clicked() { l.mode = mode; } }
                    });
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let w = (ui.available_width() - 18.0) / 4.0;
                    for (t, ok) in [("Up", self.chosen.last().unwrap() + 1 < layers), ("Down", i > 0), ("Copy", true), ("Delete", true)] { if act(ui, t, false, ok, w) { act_on = Some(t); } }
                });
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.put_on).hint_text("HEFT").margin(egui::Margin::symmetric(12, 8)).desired_width(ui.available_width() - 150.0)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Letters to put it on"));
                    if button(ui, "Put on these", !self.put_on.trim().is_empty()).clicked() { act_on = Some("put"); }
                });
                if one && button(ui, "Make the letter one drawing", true).on_hover_text("The drawing and every layer seen on it, put together").clicked() { whole_letter = Some("one"); }
                if let Some(m) = into { self.combine(m); (changed, editor) = (false, None); }
                if let (Some(t), Some(all)) = (act_on, self.project.layers.get_mut(&c)) {
                    match t {
                        "Up" => for k in self.chosen.iter_mut().rev() { all.swap(*k, *k + 1); *k += 1; },
                        "Down" => for k in &mut self.chosen { all.swap(*k, *k - 1); *k -= 1; },
                        // Over the highest of them, in the same order.
                        "Copy" => {
                            let new: Vec<Layer> = self.chosen.iter().map(|&k| Layer { name: format!("{} copy", all[k].name), ..all[k].clone() }).collect();
                            let at = self.chosen.last().unwrap() + 1;
                            self.chosen = (at..at + new.len()).collect();
                            all.splice(at..at, new);
                        }
                        "Delete" => { for k in std::mem::take(&mut self.chosen).into_iter().rev() { all.remove(k); } if all.is_empty() { self.project.layers.remove(&c); } }
                        _ => {
                            let new: Vec<Layer> = self.chosen.iter().map(|&k| all[k].clone()).collect();
                            for k in self.put_on.chars().filter(|k| !k.is_whitespace() && *k != c) { self.project.layers.entry(k).or_default().extend(new.iter().cloned()); }
                            self.put_on.clear();
                        }
                    }
                    changed = false;
                    editor = None;
                }
            } else {
                section(ui, &format!("{c} in {}", weight_name(self.weight)), None);
                match end {
                    None => { 
                        // Correcting is done where it is drawn: in the Regular, or at the end this weight leans to.
                        let ends = if self.weight < 400.0 { [200.0, 400.0] } else { [400.0, 900.0] };
                        note(ui, &format!("Made from {} and {}. Correct it there.", weight_name(ends[0]), weight_name(ends[1])));
                        ui.horizontal_wrapped(|ui| for w in ends { if button(ui, &weight_name(w), true).clicked() { weight = Some(w); } });
                    }
                    Some(1) => {
                        numbers(ui, -shift[1]);
                        if let Some(e) = &mut editor { changed |= align_row(ui, e, top, advance(1)); }
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            if drawing.is_some() && !self.project.bare.contains(&c) && button(ui, "Take apart", true).on_hover_text("Each shape a layer, and each hole one that cuts").clicked() { whole_letter = Some("apart"); }
                            if one && button(ui, "Make one drawing", true).on_hover_text("The drawing and every layer seen on it, put together").clicked() { whole_letter = Some("one"); }
                        });
                        self.room(ui, c);
                    }
                    Some(e) => {
                        let trims = if e == 0 { &mut self.project.thin_trims } else { &mut self.project.heavy_trims };
                        let mut t = trims.get(&c).copied().unwrap_or_default();
                        let x = fader(ui, "Stroke", &percent(t.stroke), &mut t.stroke, 0.4..=1.6, 1.0, 36.0).changed();
                        let y = fader(ui, "Width", &percent(t.width), &mut t.width, 0.7..=1.3, 1.0, 36.0).changed();
                        if x || y { if t == Trim::default() { trims.remove(&c); } else { trims.insert(c, t); } }
                        note(ui, "Points can move here. Add or remove them in Regular.");
                    }
                }
                let touched = self.project.edits.contains_key(&c) || self.project.thin_fixes.contains_key(&c) || self.project.heavy_fixes.contains_key(&c);
                if touched && button(ui, "Back to the drawing", true).clicked() { forget = true; }
            }
            if let Some(w) = whole_letter {
                let d = self.family.as_ref().and_then(|f| f.drawn.get(&c)).cloned().unwrap_or_default();
                if w == "one" { self.project.flatten(c, &d); } else { self.project.split(c, &d); }
                self.chosen.clear();
                (changed, editor) = (false, None);
            }
            if let Some(e) = editor.as_mut().filter(|e| e.end == 1 && !e.outline.is_empty()) {
                section(ui, "Points", None);
                if e.any_picked() {
                    let mut smooth = e.all_smooth();
                    if choice(ui, &mut smooth, &[(false, "Corner"), (true, "Smooth")]) { changed |= e.toggle_smooth(); }
                    let mut curves = e.all_curves();
                    if choice(ui, &mut curves, &[(false, "Straight side"), (true, "Curved side")]) { changed |= e.toggle_curve(); }
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let w = (ui.available_width() - 6.0) / 2.0;
                        if act(ui, "Add between", false, true, w) { changed |= e.add_points(); }
                        if act(ui, "Remove", false, true, w) { changed |= e.remove(); }
                    });
                } else {
                    note(ui, "Pick points to make them smooth or sharp, and their sides straight or curved.");
                    if button(ui, "Pick all", true).clicked() { e.pick_all(); }
                }
            }
            self.details(ui, c);
            if !phone { ui.add_space(4.0); note(ui, "Click a shape to pick its layer, Shift click for one more. Delete takes away what is picked. Double-click a side to add a point, a point to round it. Shift keeps a move straight, Alt breaks a smooth point, arrows nudge."); }
        }));
        self.editor = editor;

        if let (true, Some(e), false) = (changed, &self.editor, forget) {
            let path = outline::path(&e.outline).to_svg();
            if !e.layers.is_empty() {
                // A layer goes with the last of its points.
                let mut left: Vec<usize> = vec![];
                if let Some(all) = self.project.layers.get_mut(&c) {
                    for (i, o) in e.parts().into_iter().rev() {
                        if !o.is_empty() { all[i].path = outline::path(&o).to_svg(); left.push(i); continue; }
                        all.remove(i);
                        for k in &mut left { *k -= 1; }
                    }
                    if all.is_empty() { self.project.layers.remove(&c); }
                }
                left.reverse();
                self.chosen = left;
            } else if e.outline.is_empty() { if e.end == 1 { self.project.drop_drawing(c); } }
            else {
                if e.end == 1 { self.project.edits.insert(c, path); } else {
                    let fixes = if e.end == 0 { &mut self.project.thin_fixes } else { &mut self.project.heavy_fixes };
                    let mut fix = family::fix_between(&now, &e.outline);
                    // On top of what was moved before, where that still fits.
                    if let Some(old) = fixes.get(&c).filter(|o| o.len() == fix.len() && o.iter().zip(&fix).all(|(a, b)| a.len() == b.len())) {
                        for (a, b) in fix.iter_mut().flatten().zip(old.iter().flatten()) { for k in 0..6 { a[k] += b[k]; } }
                    }
                    fixes.insert(c, fix);
                }
            }
        }
        if let Some(a) = ask { self.answer(a); }
        if forget { self.project.forget_points(c); self.editor = None; }
        if let Some(w) = weight { self.weight = w; }
        if let Some(l) = letter { self.letter = l; self.chosen.clear(); self.take_tool(Tool::Select); }
        if self.tab != Tab::Draw { self.take_tool(Tool::Select); }
    }

    /// Ink traps and serifs, seen from one letter: whether it has them, and whether they are everyone's or its own.
    fn details(&mut self, ui: &mut Ui, c: char) {
        let p = &mut self.project;
        let mut own = p.own.get(&c).copied().unwrap_or_default();
        let mut off = p.without.get(&c).copied().unwrap_or_default();
        let (traps, serifs) = (p.traps_of(c), p.serifs_of(c));
        let words = [(false, "On every letter"), (true, "Only on this")];
        macro_rules! detail { ($title:literal, $field:ident, $now:expr, $controls:ident) => {
            let mut on = $now.on;
            section(ui, $title, Some(&mut on));
            if on != $now.on {
                off.$field = false;
                if on { if !own.$field.unwrap_or(p.$field).on { own.$field = Some({ let mut k = $now; k.on = true; k }); } }
                else if p.$field.on { off.$field = true; } else { own.$field = None; }
            }
            if on {
                let mut only = own.$field.is_some();
                if choice(ui, &mut only, &words) { if only { own.$field = Some(p.$field); } else if let Some(k) = own.$field.take() { if !p.$field.on { p.$field = k; } } }
                if let Some(k) = &mut own.$field { $controls(ui, k); } else { $controls(ui, &mut p.$field); }
            }
        } }
        detail!("Ink traps", traps, traps, trap_controls);
        detail!("Serifs", serifs, serifs, serif_controls);
        if own == Default::default() { p.own.remove(&c); } else { p.own.insert(c, own); }
        if off == Default::default() { p.without.remove(&c); } else { p.without.insert(c, off); }
    }

    /// The space at the sides of one letter.
    pub fn room(&mut self, ui: &mut Ui, c: char) {
        let mut s = self.project.sides.get(&c).copied().unwrap_or_default();
        let l = fader(ui, "Room at left", &signed(s.left), &mut s.left, -80.0..=80.0, 0.0, 36.0).changed();
        let r = fader(ui, "Room at right", &signed(s.right), &mut s.right, -80.0..=80.0, 0.0, 36.0).changed();
        if l || r { s = Side { left: s.left.round(), right: s.right.round() }; if s == Side::default() { self.project.sides.remove(&c); } else { self.project.sides.insert(c, s); } }
    }

    /// What goes for every letter: the part of the inspector that is always the same.
    pub fn style(&mut self, ui: &mut Ui) {
        let p = &mut self.project;

        section(ui, "Shape", None);
        if p.blocks.is_none() || !p.letters.is_empty() {
            fader(ui, "Width", &percent(p.width), &mut p.width, 0.55..=1.6, 1.0, H);
            fader(ui, "Bars", &percent(p.contrast), &mut p.contrast, 0.2..=1.3, 1.0, H);
        }
        let mut mono = p.mono.is_some();
        choice(ui, &mut mono, &[(false, "Own widths"), (true, "Monospaced")]);
        if mono != p.mono.is_some() { p.mono = mono.then_some(p.blocks.map_or(600.0, |b| b.width + b.slit)); }
        if let Some(w) = &mut p.mono { fader(ui, "Each letter takes", &whole(*w), w, 300.0..=1000.0, 600.0, H); }

        if section(ui, "Serifs", Some(&mut p.serifs.on)) {
            serif_controls(ui, &mut p.serifs);
        }

        if section(ui, "Ink traps", Some(&mut p.traps.on)) {
            trap_controls(ui, &mut p.traps);
        }

        let mut on = p.blocks.is_some();
        section(ui, "Blocks", Some(&mut on));
        if on != p.blocks.is_some() {
            p.blocks = on.then(Blocks::default);
            if p.letters.is_empty() { p.mono = p.blocks.map(|b| b.width + b.slit); }
        }
        if let Some(k) = &mut p.blocks {
            let before = *k;
            if !p.letters.is_empty() { note(ui, "They fill in the letters you haven’t drawn."); }
            fader(ui, "Fill", &percent(k.fill), &mut k.fill, 0.0..=1.0, 1.0, H);
            fader(ui, "Slits", &whole(k.slit), &mut k.slit, 8.0..=110.0, 30.0, H);
            fader(ui, "Width", &whole(k.width), &mut k.width, 260.0..=900.0, 520.0, H);
            if k.fill > 0.995 { note(ui, "Solid: only the slits are left, so the weights above Regular look the same."); }
            choice(ui, &mut k.unicase, &[(false, "Small letters"), (true, "Only capitals")]);
            if !k.unicase { fader(ui, "Their height", &whole(k.x_height), &mut k.x_height, 380.0..=600.0, 520.0, H); }
            choice(ui, &mut k.corner, &[(Corner::Square, "Square"), (Corner::Round, "Round"), (Corner::Cut, "Cut")]);
            if k.corner != Corner::Square { fader(ui, "Corners", &whole(k.radius), &mut k.radius, 4.0..=240.0, 60.0, H); }
            if (before.width, before.slit) != (k.width, k.slit) { if let Some(m) = &mut p.mono { *m += k.width + k.slit - before.width - before.slit; } }
        }
    }
}

//! One letter as a design: its layers, and the page they are drawn on.

use crate::app::{App, Tab};
use crate::draw::{self, Icon};
use crate::edit::{Ask, Do, Editor, Lines};
use crate::inspect::Here;
use crate::parts::*;
use crate::theme::brand;
use crate::tools::Tool;
use crate::window::{group, place};
use egui::{pos2, vec2, Rect, Sense, Stroke, Ui};
use gutenberg_core::kurbo::{Affine, Point};
use gutenberg_core::curve::Hand;
use gutenberg_core::{family, heights, outline, sheet, Layer, Metrics, Mode};

/// What a layer was drawn as, for as long as it keeps the name; or what it does, when it isn't just added.
fn shape_of(l: &Layer) -> Icon {
    if l.tie.is_some() { return Icon::Link; }
    if l.mode != Mode::Add { return icon_of(l.mode); }
    match l.name.split(' ').next() {
        Some("Oval") => Icon::Oval, Some("Triangle") => Icon::Triangle, Some("Pill") => Icon::Pill, Some("Star") => Icon::Star, Some("Ring") => Icon::Ring, Some("Arch") => Icon::Arch,
        Some("Path") => Icon::Pen, Some("Line") => Icon::Line, Some("Pencil") => Icon::Pencil, Some("Piece") => Icon::Knife, Some("Shape") => Icon::Points, _ => Icon::Box,
    }
}
pub fn icon_of(m: Mode) -> Icon { match m { Mode::Add => Icon::Join, Mode::Cut => Icon::Cut, Mode::Cross => Icon::Cross, Mode::Except => Icon::Except, Mode::Guide => Icon::Guide } }

/// What is done to whole layers.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Deed { Up, Down, Twice, Remove, Apart, One, Merge(Mode) }

impl App {
    fn can(&self, d: Deed) -> bool {
        let c = self.letter;
        let all = self.project.layers.get(&c).map_or(&[][..], |l| l);
        match d {
            Deed::Up => self.chosen.last().is_some_and(|i| i + 1 < all.len()),
            Deed::Down => self.chosen.first().is_some_and(|i| *i > 0),
            Deed::Twice | Deed::Remove => !self.chosen.is_empty(),
            Deed::Apart => !self.project.bare.contains(&c) && self.family.as_ref().is_some_and(|f| f.drawn.contains_key(&c) && !f.glyphs.get(&c).is_some_and(|g| g.built)),
            Deed::One => all.iter().any(|l| l.on && l.mode != Mode::Guide),
            Deed::Merge(_) => self.chosen.len() > 1,
        }
    }

    pub fn deed(&mut self, d: Deed) {
        if !self.can(d) { return; }
        let c = self.letter;
        let drawn = self.family.as_ref().and_then(|f| f.drawn.get(&c)).cloned().unwrap_or_default();
        match d {
            // Its corners stay what they are, to change later.
            Deed::Apart => { let o = self.project.drawing(c).unwrap_or(drawn); self.project.split(c, &o); return self.chosen.clear(); }
            Deed::One => { self.project.flatten(c, &drawn); return self.chosen.clear(); }
            Deed::Merge(mode) => return self.combine(mode),
            _ => {}
        }
        let Some(all) = self.project.layers.get_mut(&c) else { return };
        match d {
            Deed::Up => for k in self.chosen.iter_mut().rev() { all.swap(*k, *k + 1); *k += 1; },
            Deed::Down => for k in &mut self.chosen { all.swap(*k, *k - 1); *k -= 1; },
            // Over the highest of them, in the same order.
            Deed::Twice => {
                let new: Vec<Layer> = self.chosen.iter().map(|&k| Layer { name: format!("{} copy", all[k].name), ..all[k].clone() }).collect();
                let at = self.chosen.last().unwrap() + 1;
                self.chosen = (at..at + new.len()).collect();
                all.splice(at..at, new);
            }
            _ => { for k in std::mem::take(&mut self.chosen).into_iter().rev() { all.remove(k); } if all.is_empty() { self.project.layers.remove(&c); } }
        }
    }

    /// The layers in hand put together, in the place and with the name of the lowest.
    pub fn merged(&self, mode: Mode) -> outline::Outline {
        let Some(all) = self.project.layers.get(&self.letter) else { return vec![] };
        // Of a logotype everything counts, and what fills its layers too.
        if self.project.mark { return family::merge_as(&self.chosen.iter().map(|&i| outline::tidy(&all[i].shape(), family::FINE)).collect::<Vec<_>>(), mode, family::FINE); }
        family::merge(&self.chosen.iter().map(|&i| outline::tidy(&self.finished(&all[i]), 1000.0)).collect::<Vec<_>>(), mode)
    }
    fn combine(&mut self, mode: Mode) {
        let made = self.merged(mode);
        if made.is_empty() { self.message = Some("Nothing would be left of these. Lay them over each other first.".into()); return; }
        let Some(all) = self.project.layers.get_mut(&self.letter) else { return };
        let l = &mut all[self.chosen[0]];
        (l.line, l.grow, l.pattern, l.tie, l.letter) = (None, 0.0, None, None, None);
        l.set(&made);
        for &i in self.chosen[1..].iter().rev() { all.remove(i); }
        self.chosen.truncate(1);
    }

    /// What a layer covers, before any pattern: it is taken by the gaps in it too. A line's edge takes work to
    /// find, so it is found once and kept.
    pub fn finished(&self, l: &Layer) -> outline::Outline {
        if l.line.is_none() && l.grow == 0.0 { return l.solid(); }
        let mut kept = self.shapes.borrow_mut();
        if let Some(i) = kept.iter().position(|k| k.0.path == l.path && k.0.corners == l.corners && k.0.line == l.line && k.0.grow == l.grow) { return kept[i].1.clone(); }
        let o = l.solid();
        if kept.len() > 40 { kept.remove(0); }
        kept.push((l.clone(), o.clone()));
        o
    }

    /// The buttons for whole layers, over the list of them.
    pub fn layer_actions(&mut self, ui: &mut Ui) {
        let mut hit = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            let w = (ui.available_width() - 15.0) / 6.0;
            for (d, icon, name) in [(Deed::Up, Icon::Up, "Move up"), (Deed::Down, Icon::Down, "Move down"), (Deed::Twice, Icon::Copy, "Twice  Ctrl D"), (Deed::Apart, Icon::Apart, "Take the drawing apart"), (Deed::One, Icon::One, "Make the letter one drawing"), (Deed::Remove, Icon::Bin, "Remove the layer")] {
                if icon_cell(ui, icon, name, self.can(d), w).clicked() { hit = Some(d); }
            }
        });
        if let Some(d) = hit { self.deed(d); }
    }

    /// The layers of the letter, the top one first: what is put on the finished letter, then shapes, then the drawing.
    pub fn layer_list(&mut self, ui: &mut Ui) {
        let c = self.letter;
        ui.spacing_mut().item_spacing.y = 2.0;
        let mut off = self.project.without.get(&c).copied().unwrap_or_default();
        let own = self.project.own.get(&c).copied().unwrap_or_default();
        for (on, icon, name, out) in [(own.edges.unwrap_or(self.project.edges).on, Icon::BendRound, "All corners", &mut off.edges), (own.traps.unwrap_or(self.project.traps).on, Icon::Trap, "Ink traps", &mut off.traps), (own.serifs.unwrap_or(self.project.serifs).on, Icon::Serif, "Serifs", &mut off.serifs)] {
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
        } else if self.project.layers.get(&c).is_none_or(Vec::is_empty) { note(ui, "Nothing here yet. Take the pen, a line or a shape."); }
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

    /// On top of the others, by a name none of them has, and in hand.
    pub fn add_layer(&mut self, mut l: Layer) {
        let all = self.project.layers.entry(self.letter).or_default();
        let n = all.iter().filter(|k| k.name.starts_with(&l.name)).count();
        if n > 0 { l.name = format!("{} {}", l.name, n + 1); }
        all.push(l);
        self.chosen = vec![all.len() - 1];
        self.take_tool(Tool::Select);
    }

    /// Copy, cut, paste and twice, while the page has the keys. What is copied is a picture for other apps too.
    fn clipboard(&mut self, ui: &Ui, m: &Metrics) {
        let (mut copy, mut cut, mut paste) = (false, false, None);
        ui.input(|i| for e in &i.events { match e { egui::Event::Copy => copy = true, egui::Event::Cut => { copy = true; cut = true; } egui::Event::Paste(t) => paste = Some(t.clone()), _ => {} } });
        if copy {
            let c = self.letter;
            let all: Vec<Layer> = if self.chosen.is_empty() { self.editor.as_ref().filter(|e| e.end == 1 && !e.outline.is_empty()).map(|e| Layer::new("Shape", &e.outline, Mode::Add)).into_iter().collect() } else { self.chosen.iter().filter_map(|&i| self.project.layers.get(&c)?.get(i).cloned()).collect() };
            if all.is_empty() { return; }
            let svg = picture(&all.iter().map(|l| if l.pattern.is_some() { l.shape() } else { self.finished(l) }).collect::<Vec<_>>());
            ui.ctx().copy_text(svg.clone());
            self.clip = (svg, all);
            if cut { if self.chosen.is_empty() { self.project.drop_drawing(c); } else { self.deed(Deed::Remove); } }
        }
        if let Some(t) = paste {
            // What came from here comes back as it was, with its corners and its thickness.
            let new = if t.trim() == self.clip.0.trim() { self.clip.1.clone() } else if t.contains("<svg") {
                match pasted(&t, m.cap) { Ok(l) => vec![l], Err(e) => { self.message = Some(e); return; } }
            } else { return };
            self.weight = 400.0;
            let from = self.project.layers.get(&self.letter).map_or(0, Vec::len);
            let n = new.len();
            // A pattern has no other weights, so a font has none.
            if !self.project.mark && new.iter().any(|l| l.pattern.is_some()) { self.message = Some("Pasted without its pattern: those are only for logotypes.".into()); }
            for l in new { self.add_layer(if self.project.mark { l } else { Layer { pattern: None, ..l } }); }
            self.chosen = (from..from + n).collect();
        }
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::D)) { self.deed(Deed::Twice); }
    }

    /// The letters there are to go through, and the one so many places on.
    pub fn next_letter(&self, by: isize) -> char {
        let c = self.letter;
        let mut order: Vec<char> = self.family.iter().flat_map(|f| f.glyphs.values()).filter(|g| !g.masters[1].outline.is_empty()).map(|g| g.ch).collect();
        if !order.contains(&c) { order.push(c); }
        order.sort_by_key(|c| (group(*c), *c));
        let i = order.iter().position(|k| *k == c).unwrap_or(0) as isize;
        order[(i + by).rem_euclid(order.len() as isize) as usize]
    }
    pub fn turn_to(&mut self, c: char) { if c != self.letter { self.letter = c; self.chosen.clear(); self.take_tool(Tool::Select); } }

    /// The page with the letter on it, and the inspector beside it unless that is put away.
    pub fn points(&mut self, ui: &mut Ui, stage: Rect, side: Rect, phone: bool) {
        let b = brand(ui);
        let c = self.letter;
        let m = self.project.heights.on(self.family.as_ref().map_or(Metrics::default(), |f| f.metrics));
        let typing = ui.ctx().text_edit_focused();
        if self.over.is_none() && !typing { self.clipboard(ui, &m); }
        let g = self.family.as_ref().and_then(|f| f.glyphs.get(&c)).cloned();
        let layers = self.project.layers.get(&c).map_or(0, Vec::len);
        // Layers belong to the Regular. In another weight there is only the result.
        if g.is_none() { self.weight = 400.0; }
        if self.weight != 400.0 { self.chosen.clear(); }
        self.chosen.retain(|&i| i < layers);
        let built = g.as_ref().is_some_and(|g| g.built);
        let end = [200.0, 400.0, 900.0].iter().position(|w| *w == self.weight).filter(|_| !built);
        let mut changed = false;
        let shift = g.as_ref().map_or([0.0; 3], |g| g.shift);
        // A letter still to draw is there as a shadow, on a page of its width, to draw over.
        let ghost = self.guide.glyphs.get(&c).filter(|_| g.is_none() && layers == 0 && self.settings.ghosts).map(|g| { let s = g.at(400.0); if self.project.heights == Default::default() { s } else { family::Shape { outline: heights::refit(c, &s.outline, &self.guide.metrics, &m), ..s } } });
        let advance = |i: usize| g.as_ref().map_or((0.0, ghost.as_ref().map_or(600.0, |s| s.advance)), |g| (-g.shift[i], g.masters[i].advance - g.shift[i]));
        // Shown under the points when the finished letter is more than what is being edited.
        let same_size = self.project.width == 1.0 && self.project.contrast == 1.0;
        let dressed = layers > 0 || self.project.serifs_of(c).on || self.project.traps_of(c).on || self.project.edges_of(c).on;
        let logo = self.project.mark;
        // A version that takes long to make waits until what is pulled on the page is let go.
        let pulls = ui.input(|i| i.pointer.primary_down() && i.pointer.press_origin().is_some_and(|p| stage.contains(p)));
        let waits = pulls && self.family.as_ref().is_some_and(|f| !f.quick(f.kind));
        let art = if !logo { vec![] } else if waits { g.as_ref().map(|g| g.masters[1].outline.clone()).unwrap_or_default() } else { self.artwork().unwrap_or_default() };
        let whole = |e: usize| if logo { art.clone() } else { g.as_ref().map(|g| outline::map(&g.masters[e].outline, |p| Point::new(p.x - g.shift[e], p.y))).unwrap_or_default() };
        let under = match end { Some(e) if g.is_some() && dressed && (e != 1 || same_size) || logo && e == 1 && g.is_some() => whole(e), _ => ghost.as_ref().map(|s| s.outline.clone()).unwrap_or_default() };
        let mode = self.chosen.first().and_then(|&i| self.project.layers.get(&c)?.get(i)).map(|l| l.mode);
        // Keys are for what is being drawn until it is done, and Escape is for the tool.
        let picks = matches!(self.tool, Tool::Select | Tool::Corner);
        let free = self.over.is_none() && self.pen.is_empty() && self.begun.is_none() && (self.tool == Tool::Select || !ui.input(|i| i.key_pressed(egui::Key::Escape)));
        // One shape alone goes up to where letters like this one end.
        let top = if !c.is_lowercase() { m.cap } else if "bdfhklþß".contains(c) { m.ascender } else { m.x_height };
        let lines = Lines { dark: if logo { 0.62 } else { 0.18 }, keys: free, at: vec![m.descender.round(), 0.0, m.x_height, m.cap, m.ascender], under, cuts: mode == Some(Mode::Cut), soften: self.tool == Tool::Corner, boxes: self.tool == Tool::Select, peek: self.trial.take().filter(|_| end == Some(1)),
            names: if self.settings.names && !phone { &["Descender", "Baseline", "x-height", "Capitals", "Ascender"] } else { &[] }, snap: self.settings.snap, keeps: self.settings.keeps, paper: self.settings.paper, leap: self.settings.leap };
        // Space shows the letter alone, as it will be printed. A button gone to with Tab keeps the key to itself.
        let focus = ui.memory(|m| m.focused());
        let alone = !typing && self.over.is_none() && focus.is_none_or(|f| ["points", "tool", "alone"].iter().any(|k| f == egui::Id::unique(*k))) && ui.input(|i| i.key_down(egui::Key::Space));

        let mut ask = None;
        let mut now = vec![];
        if let Some(end) = end {
            let old = self.editor.take();
            // The Regular is edited as it was left; the ends as the engine and earlier moves made them.
            let drawing = if end != 1 {
                let mut o = g.as_ref().map(|g| g.plain[end].clone()).unwrap_or_default();
                // Handles go together as in the Regular, but for ones worked out: here they are where the weight put them.
                if let Some(r) = self.project.drawing(c).filter(|r| r.len() == o.len() && r.iter().zip(&o).all(|(a, b)| a.len() == b.len())) { outline::set_hands(&mut o, &outline::hands(&r).into_iter().filter(|h| h.2 != Hand::Auto).collect()); }
                o
            } else if self.project.bare.contains(&c) { vec![] } else {
                self.project.drawing(c).or_else(|| self.family.as_ref()?.drawn.get(&c).cloned()).unwrap_or_default()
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
                e.rest = if chosen.is_empty() || drawing.is_empty() { vec![] } else { vec![(None, outline::softened(&drawing), Mode::Add)] };
                e.rest.extend(all.iter().enumerate().filter(|(i, l)| l.on && !chosen.contains(i)).map(|(i, l)| (Some(i), self.finished(l), l.mode)));
                e.body = chosen.iter().filter(|&&i| all[i].line.is_some() || all[i].grow != 0.0).map(|&i| (i, self.finished(&all[i]))).collect();
                (e, o)
            };
            let mut e;
            (e, now) = hold(&self.chosen, old);
            if alone {
                let o = e.shown(Point::ZERO, stage) - stage.min;
                let size = (e.shown(Point::new(1000.0, 0.0), stage).x - e.shown(Point::ZERO, stage).x).abs();
                let letter = if g.is_some() { whole(end) } else { vec![] };
                if let Some(d) = print(ui, stage, &(draw::to_screen(o, size) * outline::path(&letter))) { e.pan(d); }
            } else {
                changed = place(ui, "canvas", stage, |ui| e.show(ui, stage, &lines, advance(end)));
                if let Some(Ask::Take(l)) = e.ask {
                    // Nothing was drawn yet: the same press goes to the layer it was meant for.
                    let (n, o) = hold(&[l], Some(e));
                    (e, now, self.chosen) = (n, o, vec![l]);
                    changed = place(ui, "canvas", stage, |ui| e.show(ui, stage, &lines, advance(end)));
                }
                ask = e.ask.take();
                if !picks { if self.use_tool(ui, stage, self.tool, &mut e, &lines, m.stem) { return; } }
                // On the page beside them where there is no inspector in reach.
                else if end == 1 && e.any_picked() && (phone || !side.is_positive()) { changed |= point_bar(ui, stage, &mut e); }
            }
            // Round what the checks found, where it was gone to see.
            if end == 1 && !alone { for k in self.checks.finds.iter().filter(|k| k.letter == c && k.key() == self.checks.looked) { for p in &k.at { ui.painter().with_clip_rect(stage).circle_stroke(e.shown(*p, stage), 13.0, egui::Stroke::new(2.0, b.red)); } } }
            self.editor = Some(e);
        } else if let Some(g) = &g {
            // Between the drawn weights, and for letters made of others, there is only something to look at.
            self.editor = None;
            let s = g.at(self.weight);
            let k = (stage.width() as f64 * 0.8 / s.advance).min(stage.height() as f64 * 0.72 / (m.ascender.max(outline::bounds(&s.outline).map_or(0.0, |b| b.y1)) - m.descender));
            let base = stage.center().y + ((m.cap + m.descender) / 2.0 * k) as f32;
            let left = stage.center().x - (s.advance * k / 2.0) as f32;
            let path = draw::to_screen(vec2(left - stage.left(), base - stage.top()), (k * 1000.0) as f32) * outline::path(&s.outline);
            if alone { print(ui, stage, &path); } else {
                let p = ui.painter().with_clip_rect(stage);
                for &y in &lines.at { p.hline(stage.x_range(), base - (y * k) as f32, Stroke::new(1.0, b.ink.gamma_multiply(0.16))); }
                draw::fill(&p, stage, &path, b.ink);
            }
        }
        // At the foot of the page: the space the letter has at each side, and its width.
        if !alone && !logo && picks && g.as_ref().is_some_and(|g| !g.built) {
            // Always in the same place: under a pointer that pulls a number, nothing should move.
            let bar = Rect::from_center_size(pos2(stage.center().x, stage.bottom() - 30.0), vec2(300f32.min(stage.width() - 16.0), 42.0));
            let _ = ui.interact(bar, egui::Id::unique("room bar"), Sense::click_and_drag());
            floating(ui.painter(), bar, &b);
            place(ui, "room", bar.shrink(5.0), |ui| self.room_numbers(ui, c));
        }
        if phone && !alone {
            if !logo { for (by, x, word, icon) in [(-1, stage.left() + 26.0, "Previous letter", Icon::Left), (1, stage.right() - 26.0, "Next letter", Icon::Right)] {
                let r = Rect::from_center_size(pos2(x, stage.top() + 74.0), vec2(36.0, 36.0));
                if place(ui, word, r, |ui| icon_button(ui, icon, word, false, true).clicked()) { self.turn_to(self.next_letter(by)); }
            } }
            let r = Rect::from_min_size(stage.min + vec2(8.0, 6.0), vec2(stage.width() - 16.0, 44.0));
            let _ = ui.interact(r, egui::Id::unique("tool panel"), Sense::click_and_drag());
            floating(ui.painter(), r, &b);
            self.tool_strip(ui, r.shrink(4.0), true);
        }

        let mut forget = false;
        if side.is_positive() {
            let mut editor = self.editor.take();
            let said = self.inspector(ui, side, &Here { phone, built, end, shift: shift[1], top, space: advance(1), stem: m.stem }, &mut editor);
            self.editor = editor;
            // Layers put in another order are the project's already; the points in hand are from before.
            changed = (changed || said.changed) && !said.deed;
            forget = said.forget;
            if let Some(w) = said.weight { self.weight = w; }
            if let Some(l) = said.letter { self.turn_to(l); }
        }

        if let (true, Some(e), false) = (changed, &self.editor, forget) {
            if !e.layers.is_empty() {
                // A layer goes with the last of its points.
                let mut left: Vec<usize> = vec![];
                if let Some(all) = self.project.layers.get_mut(&c) {
                    for (i, o) in e.parts().into_iter().rev() {
                        if !o.is_empty() { all[i].set(&o); left.push(i); continue; }
                        all.remove(i);
                        for k in &mut left { *k -= 1; }
                    }
                    if all.is_empty() { self.project.layers.remove(&c); }
                }
                left.reverse();
                self.chosen = left;
            } else if e.outline.is_empty() { if e.end == 1 { self.project.drop_drawing(c); } }
            else if e.end == 1 { self.project.draw(c, &e.outline); } else {
                let fixes = if e.end == 0 { &mut self.project.thin_fixes } else { &mut self.project.heavy_fixes };
                let mut fix = family::fix_between(&now, &e.outline);
                // On top of what was moved before, where that still fits.
                if let Some(old) = fixes.get(&c).filter(|o| o.len() == fix.len() && o.iter().zip(&fix).all(|(a, b)| a.len() == b.len())) {
                    for (a, b) in fix.iter_mut().flatten().zip(old.iter().flatten()) { for k in 0..6 { a[k] += b[k]; } }
                }
                fixes.insert(c, fix);
            }
        }
        if let Some(a) = ask { self.answer(a); }
        if forget { self.project.forget_points(c); }
        if self.tab != Tab::Draw { self.take_tool(Tool::Select); }
    }
}

/// The letter and nothing else: black on white, or white on black where the window is dark. Says how far it was pulled.
fn print(ui: &mut Ui, stage: Rect, path: &gutenberg_core::kurbo::BezPath) -> Option<egui::Vec2> {
    let (paper, ink) = if ui.visuals().dark_mode { (egui::Color32::BLACK, egui::Color32::WHITE) } else { (egui::Color32::WHITE, egui::Color32::BLACK) };
    let r = ui.interact(stage, egui::Id::unique("alone"), Sense::drag()).on_hover_cursor(egui::CursorIcon::Grab);
    let p = ui.painter().with_clip_rect(stage);
    p.rect_filled(stage, 0.0, paper);
    draw::fill(&p, stage, path, ink);
    r.dragged().then(|| r.drag_delta())
}

fn point_bar(ui: &mut Ui, stage: Rect, e: &mut Editor) -> bool {
    let bar = Rect::from_center_size(pos2(stage.center().x, stage.bottom() - 82.0), vec2(294.0, 42.0));
    floating(ui.painter(), bar, &brand(ui));
    let _ = ui.interact(bar, egui::Id::unique("point bar"), Sense::click_and_drag());
    let mut hit = None;
    place(ui, "point actions", bar.shrink(5.0), |ui| ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 1.0;
        let (smooth, curves) = (e.all_smooth(), e.all_curves());
        for (icon, name, d, on) in [(Icon::Smooth, "Smooth", if smooth { Do::Corner } else { Do::Smooth }, smooth), (Icon::Auto, "Automatic", Do::Auto, e.kind() == Some(Do::Auto)), (Icon::Flow, "One curve through them", Do::Flow, false), (Icon::Curve, "Curve", if curves { Do::Straight } else { Do::Curved }, curves), (Icon::AddPoint, "Add", Do::Between, false), (Icon::LosePoint, "Remove", Do::Remove, false)] { if icon_word(ui, icon, name, on, false) { hit = Some(d); } }
        divide(ui);
        for (icon, name, d) in [(Icon::FlipAcross, "Flip left to right", Do::FlipAcross), (Icon::FlipDown, "Turn upside down", Do::FlipDown)] { if icon_word(ui, icon, name, false, false) { hit = Some(d); } }
    }));
    hit.is_some_and(|d| e.act(d, 0.0, (0.0, 0.0)))
}

/// Shapes as an SVG, the way up other apps have it.
fn picture(all: &[outline::Outline]) -> String {
    let b = all.iter().filter_map(|o| outline::bounds(o)).reduce(|a, b| a.union(b)).unwrap_or_default();
    let to = Affine::translate((-b.x0, b.y1)) * Affine::FLIP_Y;
    let paths: String = all.iter().map(|o| format!("<path fill-rule=\"evenodd\" d=\"{}\"/>", (to * outline::path(o)).to_svg())).collect();
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{0:.2}\" height=\"{1:.2}\" viewBox=\"0 0 {0:.2} {1:.2}\">{paths}</svg>", b.width().max(1.0), b.height().max(1.0))
}

/// Shapes copied in another app, standing on the baseline. An icon, or a poster, comes in as tall as a capital.
fn pasted(svg: &str, cap: f64) -> Result<Layer, String> {
    let d = sheet::read_svg(svg.as_bytes())?;
    let o: outline::Outline = d.letters.iter().map(|l| &l.path).chain(&d.loose).flat_map(outline::from_path).collect();
    let b = outline::bounds(&o).filter(|b| b.height() > 0.0).ok_or("There is no filled shape in what was copied. Convert lines and text to outlines first.")?;
    let k = if (150.0..=1500.0).contains(&b.height()) { 1.0 } else { cap / b.height() };
    Ok(Layer::new("Shape", &outline::map(&o, |p| Point::new((p.x - b.x0) * k, (p.y - b.y0) * k).round()), Mode::Add))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_copied_comes_back_from_another_app() {
        let o = outline::from_path(&gutenberg_core::kurbo::BezPath::from_svg("M100 0 H300 V700 H100 Z M150 100 V600 H250 V100 Z").unwrap());
        let l = pasted(&picture(&[o]), 700.0).unwrap();
        let b = outline::bounds(&l.outline()).unwrap();
        assert_eq!((b.x0, b.y0, b.x1, b.y1), (0.0, 0.0, 200.0, 700.0));
        assert_eq!(l.outline().len(), 2);
        // A small icon grows, and what isn't a picture says so.
        let small = pasted(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24"><path d="M4 4H20V20H4Z"/></svg>"#, 700.0).unwrap();
        assert_eq!(outline::bounds(&small.outline()).unwrap().height(), 700.0);
        assert!(pasted("<svg xmlns='http://www.w3.org/2000/svg' width='9' height='9'/>", 700.0).is_err());
    }
}

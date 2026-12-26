//! One letter as a design: its layers, its points, and what the inspector says about them.

use crate::app::{percent, scroll, signed, weight_name, App, Shape, Tab};
use crate::draw::{self, Icon};
use crate::edit::{Editor, Lines};
use crate::parts::*;
use crate::theme::{brand, medium};
use crate::window::{group, place};
use egui::{pos2, vec2, Align2, Rect, Sense, Stroke, Ui};
use gutenberg_core::blocks::Corner;
use gutenberg_core::details::SERIFS;
use gutenberg_core::kurbo::{Ellipse, Point, Rect as KRect, Shape as _};
use gutenberg_core::{family, names, outline, Blocks, Layer, Metrics, Mode, Side, Tip, Trim};

fn icon_of(m: Mode) -> Icon { match m { Mode::Add => Icon::Box, Mode::Cut => Icon::Cut, Mode::Cross => Icon::Cross, Mode::Guide => Icon::Guide } }

impl App {
    /// The layers of the letter, the top one first: what is put on the finished letter, then shapes, then the drawing.
    pub fn layer_list(&mut self, ui: &mut Ui) {
        let c = self.letter;
        ui.spacing_mut().item_spacing.y = 2.0;
        let mut off = self.project.without.get(&c).copied().unwrap_or_default();
        for (on, icon, name, out) in [(self.project.traps.on, Icon::Trap, "Ink traps", &mut off.traps), (self.project.serifs.on, Icon::Serif, "Serifs", &mut off.serifs)] {
            if !on { continue; }
            let mut seen = !*out;
            list_row(ui, icon, name, false, Some(&mut seen)).on_hover_text("On every letter. The eye leaves it out of this one.");
            *out = !seen;
        }
        if off == Default::default() { self.project.without.remove(&c); } else { self.project.without.insert(c, off); }
        let mut pick = None;
        if let Some(all) = self.project.layers.get_mut(&c) {
            for (i, l) in all.iter_mut().enumerate().rev() {
                if list_row(ui, if l.mode == Mode::Add && l.name.starts_with("Oval") { Icon::Oval } else { icon_of(l.mode) }, &l.name, self.layer == Some(i), Some(&mut l.on)).clicked() { pick = Some(Some(i)); }
            }
        }
        let title = match (&self.family, self.project.blocks) { (Some(f), Some(_)) if !self.project.letters.contains_key(&c) && !self.project.edits.contains_key(&c) && f.drawn.contains_key(&c) => "Blocks", (Some(f), _) if f.drawn.contains_key(&c) => "Drawing", _ => "" };
        if title.is_empty() { note(ui, "Nothing here yet. Draw a box or an oval."); }
        else if list_row(ui, if title == "Blocks" { Icon::Blocks } else { Icon::Points }, title, self.layer.is_none(), None).clicked() { pick = Some(None); }
        if let Some(p) = pick { self.layer = p; self.tool = None; self.weight = 400.0; }
        ui.spacing_mut().item_spacing.y = 8.0;
    }

    /// Point, box, oval.
    pub fn tools(&mut self, ui: &mut Ui) {
        let can = self.family.as_ref().and_then(|f| f.glyphs.get(&self.letter)).is_none_or(|g| !g.built);
        for (tool, icon, name) in [(None, Icon::Arrow, "Select"), (Some(Shape::Box), Icon::Box, "Box. Pull it out on the letter."), (Some(Shape::Oval), Icon::Oval, "Oval. Pull it out on the letter.")] {
            if icon_button(ui, icon, name, self.tool == tool, can || tool.is_none()).clicked() { self.tool = tool; if tool.is_some() { self.weight = 400.0; } }
        }
    }

    fn add_layer(&mut self, path: String, name: &str) {
        let all = self.project.layers.entry(self.letter).or_default();
        let n = all.iter().filter(|l| l.name.starts_with(name)).count();
        all.push(Layer { name: if n == 0 { name.into() } else { format!("{name} {}", n + 1) }, path, mode: Mode::Add, on: true });
        self.layer = Some(all.len() - 1);
        self.tool = None;
        self.editor = None;
    }

    pub fn points(&mut self, ui: &mut Ui, stage: Rect, side: Rect, phone: bool) {
        let b = brand(ui);
        let c = self.letter;
        let g = self.family.as_ref().and_then(|f| f.glyphs.get(&c)).cloned();
        let m = self.family.as_ref().map_or(Metrics::default(), |f| f.metrics);
        let layers = self.project.layers.get(&c).map_or(0, Vec::len);
        // Layers belong to the Regular. In another weight there is only the result.
        if self.layer.is_some_and(|i| i >= layers || self.weight != 400.0) { self.layer = None; }
        if g.is_none() { self.weight = 400.0; if self.layer.is_none() && layers > 0 { self.layer = Some(layers - 1); } }
        let built = g.as_ref().is_some_and(|g| g.built);
        let end = [200.0, 400.0, 900.0].iter().position(|w| *w == self.weight).filter(|_| !built);
        let (mut changed, mut weight, mut letter, mut forget) = (false, None, None, false);
        let shift = g.as_ref().map_or([0.0; 3], |g| g.shift);
        let advance = |i: usize| g.as_ref().map_or((0.0, 0.0), |g| (-g.shift[i], g.masters[i].advance - g.shift[i]));
        // Shown under the points when the finished letter is more than what is being edited.
        let same_size = self.project.width == 1.0 && self.project.contrast == 1.0;
        let dressed = layers > 0 || self.project.serifs.on || self.project.traps.on;
        let under = match (&g, end) {
            (Some(g), Some(e)) if dressed && (e != 1 || same_size) => outline::map(&g.masters[e].outline, |p| Point::new(p.x - g.shift[e], p.y)),
            _ => vec![],
        };
        let mode = self.layer.and_then(|i| self.project.layers.get(&c)?.get(i)).map(|l| l.mode);
        let lines = Lines { at: vec![m.descender.round(), 0.0, m.x_height, m.cap, m.ascender], under, cuts: mode == Some(Mode::Cut) };

        let mut now = vec![];
        if let Some(end) = end {
            let layer = self.layer;
            let old = self.editor.take();
            let mut e = match old { Some(e) if e.ch == c && e.end == end && e.layer == layer => e, old => { let mut e = Editor::new(c, end, layer).see_as(old); if layer.is_some() { e.load(self.project.layers[&c][layer.unwrap()].outline()); e.pick_all(); } e } };
            now = match layer {
                Some(i) => self.project.layers[&c][i].outline(),
                // The Regular is edited as it was left; the ends as the engine and earlier moves made them.
                None if end == 1 => {
                    let kept = self.project.edits.get(&c).and_then(|p| gutenberg_core::kurbo::BezPath::from_svg(p).ok()).map(|p| outline::from_path(&p));
                    kept.or_else(|| self.family.as_ref()?.drawn.get(&c).cloned()).unwrap_or_default()
                }
                None => g.as_ref().map(|g| g.plain[end].clone()).unwrap_or_default(),
            };
            e.load(now.clone());
            changed = place(ui, "canvas", stage, |ui| e.show(ui, stage, &lines, advance(end)));

            // Drawing a new shape: a frame pulled over the page.
            if let Some(tool) = self.tool {
                let resp = ui.interact(stage, egui::Id::unique("new shape"), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::Crosshair);
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Pull out the new shape"));
                let snap = |p: Point| {
                    let near = 9.0 / (e.shown(Point::new(1.0, 0.0), stage).x - e.shown(Point::ZERO, stage).x) as f64;
                    let xs = outline::bounds(&lines.under).into_iter().chain(outline::bounds(&e.outline)).flat_map(|b| [b.x0, b.x1]);
                    let x = xs.min_by(|a, b| (a - p.x).abs().total_cmp(&(b - p.x).abs())).filter(|x| (x - p.x).abs() < near).unwrap_or(p.x);
                    let y = lines.at.iter().copied().min_by(|a, b| (a - p.y).abs().total_cmp(&(b - p.y).abs())).filter(|y| (y - p.y).abs() < near).unwrap_or(p.y);
                    Point::new(x, y).round()
                };
                if resp.drag_started() { if let Some(o) = ui.input(|i| i.pointer.press_origin()) { let o = snap(e.at(o, stage)); self.begun = Some((o, o)); } }
                if let (true, Some(s), Some(n)) = (resp.dragged(), self.begun, ui.input(|i| i.pointer.latest_pos())) {
                    let mut to = snap(e.at(n, stage));
                    if ui.input(|i| i.modifiers.shift) { let d = to - s.0; let l = d.x.abs().max(d.y.abs()); to = s.0 + gutenberg_core::kurbo::Vec2::new(l * d.x.signum(), l * d.y.signum()); }
                    self.begun = Some((s.0, to));
                }
                let mut done = None;
                if let Some((p, q)) = self.begun {
                    let r = Rect::from_two_pos(e.shown(p, stage), e.shown(q, stage));
                    let paint = ui.painter().with_clip_rect(stage);
                    let (fill, pen) = (b.red.gamma_multiply(0.16), Stroke::new(1.5, b.red));
                    if tool == Shape::Box { paint.rect(r, 0.0, fill, pen, egui::StrokeKind::Middle); } else { paint.add(egui::epaint::EllipseShape { center: r.center(), radius: r.size() / 2.0, fill, stroke: pen, angle: 0.0 }); }
                    let k = KRect::from_points(p, q);
                    paint.text(r.right_bottom() + vec2(8.0, 4.0), Align2::LEFT_TOP, format!("{:.0} × {:.0}", k.width(), k.height()), medium(12.0), b.ink);
                    if resp.drag_stopped() || !ui.input(|i| i.pointer.any_down()) { done = Some(k); }
                }
                if resp.clicked() { if let Some(p) = resp.interact_pointer_pos() { let p = e.at(p, stage).round(); done = Some(KRect::from_center_size(p, (m.stem.round() * 2.0, m.stem.round() * 2.0))); } }
                if let Some(r) = done {
                    self.begun = None;
                    if r.width() > 2.0 && r.height() > 2.0 {
                        let path = if tool == Shape::Box { r.to_path(0.1) } else { Ellipse::from_rect(r).to_path(0.1) };
                        self.editor = Some(e);
                        let keep = self.editor.take();
                        self.add_layer(path.to_svg(), if tool == Shape::Box { "Box" } else { "Oval" });
                        let mut n = Editor::new(c, 1, self.layer).see_as(keep);
                        n.load(outline::from_path(&path));
                        n.pick_all();
                        self.editor = Some(n);
                        return;
                    }
                }
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) { self.tool = None; self.begun = None; }
            } else {
                // What can be done to the points, on the stage beside them.
                let (own, any) = (end == 1, e.any_picked());
                let w = ((stage.width() - 24.0 - 16.0) / 5.0).min(76.0);
                let bar = Rect::from_center_size(pos2(stage.center().x, stage.bottom() - 28.0), vec2(w * 5.0 + 16.0 + 12.0, 44.0));
                ui.painter().rect_filled(bar, 12.0, b.card);
                let _ = ui.interact(bar, egui::Id::unique("point bar"), Sense::click_and_drag());
                place(ui, "point actions", bar.shrink2(vec2(6.0, 5.0)), |ui| ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if act(ui, "Smooth", e.all_smooth(), own && any, w) { changed |= e.toggle_smooth(); }
                    if act(ui, "Curve", e.all_curves(), own && any, w) { changed |= e.toggle_curve(); }
                    if act(ui, "Add", false, own && any, w) { changed |= e.add_points(); }
                    if act(ui, "Remove", false, own && any, w) { changed |= e.remove(); }
                    if act(ui, "Fit", false, true, w) { e.fit(); }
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
        for (go, x, word, sign) in [(order.len() - 1, stage.left() + 28.0, "Previous letter", "←"), (1, stage.right() - 28.0, "Next letter", "→")] {
            let r = Rect::from_center_size(pos2(x, stage.top() + 26.0), vec2(36.0, 34.0));
            if place(ui, word, r, |ui| tile(ui, sign, false, 36.0).on_hover_text(word).clicked()) { letter = Some(order[(i + go) % order.len()]); }
        }
        if phone {
            let r = Rect::from_center_size(pos2(stage.center().x, stage.top() + 28.0), vec2(128.0, 44.0));
            ui.painter().rect_filled(r, 12.0, b.card);
            place(ui, "tools", r.shrink2(vec2(3.0, 3.0)), |ui| ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 4.0; self.tools(ui); }));
        }

        let mut editor = self.editor.take();
        place(ui, "letter", side, |ui| scroll(ui, "letter", |ui| {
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
            if let Some(i) = self.layer {
                section(ui, "Layer", None);
                numbers(ui, -shift[1]);
                let mut act_on: Option<&str> = None;
                if let Some(l) = self.project.layers.get_mut(&c).and_then(|l| l.get_mut(i)) {
                    ui.add(egui::TextEdit::singleline(&mut l.name).margin(egui::Margin::symmetric(12, 8)).desired_width(f32::INFINITY)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Layer name"));
                    choice(ui, &mut l.mode, &[(Mode::Add, "Add"), (Mode::Cut, "Cut"), (Mode::Cross, "Cross"), (Mode::Guide, "Guide")]);
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let w = (ui.available_width() - 18.0) / 4.0;
                    for (t, ok) in [("Up", i + 1 < layers), ("Down", i > 0), ("Copy", true), ("Delete", true)] { if act(ui, t, false, ok, w) { act_on = Some(t); } }
                });
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.put_on).hint_text("HEFT").margin(egui::Margin::symmetric(12, 8)).desired_width(ui.available_width() - 150.0)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Letters to put this layer on"));
                    if button(ui, "Put on these", !self.put_on.trim().is_empty()).clicked() { act_on = Some("put"); }
                });
                if let (Some(t), Some(all)) = (act_on, self.project.layers.get_mut(&c)) {
                    match t {
                        "Up" => { all.swap(i, i + 1); self.layer = Some(i + 1); }
                        "Down" => { all.swap(i, i - 1); self.layer = Some(i - 1); }
                        "Copy" => { let mut l = all[i].clone(); l.name += " copy"; all.insert(i + 1, l); self.layer = Some(i + 1); }
                        "Delete" => { all.remove(i); self.layer = None; if all.is_empty() { self.project.layers.remove(&c); } }
                        _ => {
                            let l = all[i].clone();
                            for k in self.put_on.chars().filter(|k| !k.is_whitespace() && *k != c) { self.project.layers.entry(k).or_default().push(l.clone()); }
                            self.put_on.clear();
                        }
                    }
                    changed = false;
                }
            } else {
                section(ui, &format!("{c} in {}", weight_name(self.weight)), None);
                match end {
                    None => { note(ui, "This weight comes from its neighbours."); ui.horizontal_wrapped(|ui| for w in [200.0, 400.0, 900.0] { if button(ui, &weight_name(w), true).clicked() { weight = Some(w); } }); }
                    Some(1) => {
                        numbers(ui, -shift[1]);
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
            self.style(ui);
            if !phone { note(ui, "Double-click a side to add a point, a point to round it. Shift keeps a move straight. Alt breaks a smooth point. Arrows nudge."); }
        }));
        self.editor = editor;

        if let (true, Some(e), false) = (changed, &self.editor, forget) {
            let path = outline::path(&e.outline).to_svg();
            if let Some(i) = e.layer { if let Some(l) = self.project.layers.get_mut(&c).and_then(|l| l.get_mut(i)) { l.path = path; } }
            else if !e.outline.is_empty() {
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
        if forget { self.project.forget_points(c); self.editor = None; }
        if let Some(w) = weight { self.weight = w; }
        if let Some(l) = letter { self.letter = l; self.layer = None; self.tool = None; }
        if self.tab != Tab::Draw { self.tool = None; }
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
        let whole = |v: f64| format!("{v:.0}");
        const H: f32 = 34.0;

        section(ui, "Shape of all letters", None);
        if p.blocks.is_none() || !p.letters.is_empty() {
            fader(ui, "Width", &percent(p.width), &mut p.width, 0.55..=1.6, 1.0, H);
            fader(ui, "Bars", &percent(p.contrast), &mut p.contrast, 0.2..=1.3, 1.0, H);
        }
        let mut mono = p.mono.is_some();
        choice(ui, &mut mono, &[(false, "Own widths"), (true, "Monospaced")]);
        if mono != p.mono.is_some() { p.mono = mono.then_some(p.blocks.map_or(600.0, |b| b.width + b.slit)); }
        if let Some(w) = &mut p.mono { fader(ui, "Each letter takes", &whole(*w), w, 300.0..=1000.0, 600.0, H); }

        if section(ui, "Serifs", Some(&mut p.serifs.on)) {
            let s = &mut p.serifs;
            for row in SERIFS.chunks(3) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let w = (ui.available_width() - 12.0) / 3.0;
                    for (name, k) in row {
                        let k = gutenberg_core::Serifs { on: true, ..*k };
                        if tile(ui, name, *s == k, w).clicked() { *s = k; }
                    }
                });
            }
            let home = SERIFS.iter().map(|k| k.1).min_by(|a, b| { let d = |k: &gutenberg_core::Serifs| (k.thickness - s.thickness).abs() + (k.bracket - s.bracket).abs(); d(a).total_cmp(&d(b)) }).unwrap();
            fader(ui, "Length", &whole(s.length), &mut s.length, 0.0..=150.0, home.length, H);
            fader(ui, "Thickness", &whole(s.thickness), &mut s.thickness, 4.0..=140.0, home.thickness, H);
            fader(ui, "Bracket", &whole(s.bracket), &mut s.bracket, 0.0..=260.0, home.bracket, H);
            fader(ui, "Curve", &percent(s.curve), &mut s.curve, 0.0..=1.0, home.curve, H);
            fader(ui, "Follows weight", &percent(s.grows), &mut s.grows, 0.0..=1.0, home.grows, H);
        }

        if section(ui, "Ink traps", Some(&mut p.traps.on)) {
            let t = &mut p.traps;
            fader(ui, "Width", &whole(t.width), &mut t.width, 6.0..=80.0, 26.0, H).on_hover_text("The same in every weight from Regular up.");
            fader(ui, "Depth", &whole(t.depth), &mut t.depth, 10.0..=200.0, 70.0, H);
            choice(ui, &mut t.tip, &[(Tip::Square, "Square"), (Tip::Round, "Round"), (Tip::Point, "Point")]);
            choice(ui, &mut t.slanted, &[(true, "All joins"), (false, "Not v, M, x")]);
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

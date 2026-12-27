//! The tools over the page, and what each does on it.

use crate::app::App;
use crate::draw::Icon;
use crate::edit::{eight, Editor, Lines};
use crate::parts::*;
use crate::theme::{brand, medium};
use crate::window::place;
use egui::{pos2, vec2, Align2, Key, Rect, Sense, Stroke, StrokeKind, Ui};
use gutenberg_core::kurbo::{BezPath, Ellipse, Line as Between, PathSeg, Point, Rect as KRect, Shape as _, Vec2 as KVec};
use gutenberg_core::{names, outline, shape as knife, Cap, Layer, Line, Mode};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tool { Select, Corner, Hand, Pen, Line, Pencil, Box, Oval, Triangle, Pill, Star, Ring, Arch, Knife, Measure }

/// In groups: getting around, making, checking.
const ALL: [(Tool, Icon, &str, Key); 15] = [
    (Tool::Select, Icon::Arrow, "Select  V", Key::V), (Tool::Corner, Icon::Round, "Round corners  C", Key::C), (Tool::Hand, Icon::Hand, "Hand  H", Key::H),
    (Tool::Pen, Icon::Pen, "Pen  P", Key::P), (Tool::Line, Icon::Line, "Line  N", Key::N), (Tool::Pencil, Icon::Pencil, "Pencil  B", Key::B),
    (Tool::Box, Icon::Box, "Box  R", Key::R), (Tool::Oval, Icon::Oval, "Oval  O", Key::O), (Tool::Triangle, Icon::Triangle, "Triangle  T", Key::T), (Tool::Pill, Icon::Pill, "Pill  L", Key::L),
    (Tool::Star, Icon::Star, "Star  S", Key::S), (Tool::Ring, Icon::Ring, "Ring  G", Key::G), (Tool::Arch, Icon::Arch, "Arch  A", Key::A),
    (Tool::Knife, Icon::Knife, "Knife  K", Key::K), (Tool::Measure, Icon::Measure, "Measure  M", Key::M),
];

impl Tool {
    fn draws(self) -> bool { !matches!(self, Tool::Select | Tool::Corner | Tool::Hand | Tool::Measure) }
    /// How to use it, for as long as it hasn't been used.
    fn hint(self) -> &'static str {
        match self {
            Tool::Select | Tool::Corner => "", Tool::Hand => "Pull the page",
            Tool::Pen => "Click for a corner, pull for a curve. Click the first point to close it, Enter to leave it a line",
            Tool::Line => "Pull out a line. It has a thickness, to change later. Shift keeps it to 45° and 90°",
            Tool::Pencil => "Draw by hand. Back at the start it is a filled shape, otherwise a line",
            Tool::Star => "Pull out a star. Shift makes it even", Tool::Ring => "Pull out a ring. Shift makes it round", Tool::Arch => "Pull out an arch, as in n and h",
            Tool::Knife => "Pull a line across what is to be in two. Shift keeps it to 45° and 90°",
            Tool::Box => "Pull out a box. Shift makes it square", Tool::Oval => "Pull out an oval. Shift makes it a circle",
            Tool::Triangle => "Pull out a triangle. Shift makes its sides equal", Tool::Pill => "Pull out a pill, lying or standing",
            Tool::Measure => "Pull a line across the letter",
        }
    }
}

/// How far the handles of a quarter of a circle go, as a share of its radius.
const QUARTER: f64 = 0.5522847498;

/// The layer a tool makes in a box. Rings and arches are lines, as thick as a stem, so that they stay easy to change.
fn shape(tool: Tool, r: KRect, stem: f64) -> Layer {
    let mut p = BezPath::new();
    let mut thick = None;
    // A small one is still a ring, and not a blot.
    let s = stem.min(r.width() / 3.0).min(r.height() / 3.0).max(1.0).round();
    let name = match tool {
        Tool::Oval => { p = Ellipse::from_rect(r).to_path(0.1); "Oval" }
        Tool::Ring => { p = Ellipse::from_rect(r.inset(-s / 2.0)).to_path(0.1); thick = Some(s); "Ring" }
        Tool::Triangle => { p.move_to((r.x0, r.y0)); p.line_to((r.x1, r.y0)); p.line_to((r.center().x, r.y1)); p.close_path(); "Triangle" }
        Tool::Star => {
            let at = |i: usize| { let a = std::f64::consts::PI * (0.5 + i as f64 / 5.0); (KVec::from_angle(a) * if i % 2 == 0 { 1.0 } else { 0.42 }).to_point() };
            let all: Vec<Point> = (0..10).map(at).collect();
            let b = all.iter().fold(KRect::from_points(all[0], all[1]), |b, p| b.union_pt(*p));
            for (i, q) in all.iter().enumerate() { let q = Point::new(r.x0 + (q.x - b.x0) / b.width() * r.width(), r.y0 + (q.y - b.y0) / b.height() * r.height()); if i == 0 { p.move_to(q) } else { p.line_to(q) } }
            p.close_path();
            "Star"
        }
        Tool::Arch => {
            let (a, b, top) = (r.x0 + s / 2.0, r.x1 - s / 2.0, r.y1 - s / 2.0);
            let (x, y) = ((b - a) / 2.0, ((b - a) / 2.0).min(top - r.y0));
            let (mid, turn) = ((a + b) / 2.0, top - y);
            p.move_to((a, r.y0));
            if turn - r.y0 > 0.01 { p.line_to((a, turn)); }
            p.curve_to((a, turn + y * QUARTER), (mid - x * QUARTER, top), (mid, top));
            p.curve_to((mid + x * QUARTER, top), (b, turn + y * QUARTER), (b, turn));
            if turn - r.y0 > 0.01 { p.line_to((b, r.y0)); }
            thick = Some(s);
            "Arch"
        }
        Tool::Pill => {
            // Two half rounds, and the sides between them where it is longer than wide.
            let d = r.width().min(r.height()) / 2.0;
            let k = d * QUARTER;
            let (a, b) = (r.x0 + d, r.x1 - d);
            let (c, e) = (r.y0 + d, r.y1 - d);
            p.move_to((a, r.y0));
            if b - a > 0.01 { p.line_to((b, r.y0)); }
            p.curve_to((b + k, r.y0), (r.x1, c - k), (r.x1, c));
            if e - c > 0.01 { p.line_to((r.x1, e)); }
            p.curve_to((r.x1, e + k), (b + k, r.y1), (b, r.y1));
            if b - a > 0.01 { p.line_to((a, r.y1)); }
            p.curve_to((a - k, r.y1), (r.x0, e + k), (r.x0, e));
            if e - c > 0.01 { p.line_to((r.x0, c)); }
            p.curve_to((r.x0, c - k), (a - k, r.y0), (a, r.y0));
            p.close_path();
            "Pill"
        }
        _ => { p = r.to_path(0.1); "Box" }
    };
    Layer { line: thick.map(|width| Line { width, ..Line::default() }), ..Layer::new(name, &outline::read(&p, tool == Tool::Arch), Mode::Add) }
}

/// A path being drawn with the pen: each point, and the handle that leaves it. The one that arrives mirrors it.
#[derive(Default)]
pub struct Path { nodes: Vec<(Point, Option<Point>)>, held: bool }

impl Path {
    pub fn is_empty(&self) -> bool { self.nodes.is_empty() }
    fn sides(&self, closed: bool) -> BezPath {
        let mut p = BezPath::new();
        let Some(first) = self.nodes.first() else { return p };
        p.move_to(first.0);
        let last = self.nodes.last().unwrap();
        let mut side = |a: &(Point, Option<Point>), z: &(Point, Option<Point>)| match (a.1, z.1) {
            (None, None) => p.line_to(z.0),
            (a1, z1) => p.curve_to(a1.unwrap_or(a.0.lerp(z.0, 1.0 / 3.0)), z1.map_or(a.0.lerp(z.0, 2.0 / 3.0), |h| z.0 + (z.0 - h)), z.0),
        };
        for w in self.nodes.windows(2) { side(&w[0], &w[1]); }
        if closed { side(last, first); p.close_path(); }
        p
    }
}

impl App {
    pub fn take_tool(&mut self, t: Tool) {
        if t != self.tool { self.pen = Path::default(); self.begun = None; self.gauge = None; self.trace.clear(); }
        self.tool = t;
        // Shapes are drawn on the Regular.
        if t.draws() { self.weight = 400.0; }
    }

    /// The tools in a row over the page, with the letter and how it is seen after them.
    pub fn tool_strip(&mut self, ui: &mut Ui, r: Rect, phone: bool) {
        let b = brand(ui);
        let built = self.family.as_ref().and_then(|f| f.glyphs.get(&self.letter)).is_some_and(|g| g.built);
        let mut take = None;
        let mut look = None;
        // The end of the row keeps its room; the tools scroll when there is too little for all.
        let (views, tools) = (7.0 * 32.0 + 15.0, ALL.len() as f32 * 32.0 + 45.0);
        let step = if r.width() > tools + views + 214.0 { 200.0 } else { 104.0 };
        let left = if phone { r } else { Rect::from_min_max(r.min, pos2(r.right() - views - step - 14.0, r.bottom())) };
        place(ui, "tools", left, |ui| egui::ScrollArea::horizontal().id_salt("tools").scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            for (t, icon, name, _) in ALL {
                if matches!(t, Tool::Pen | Tool::Box | Tool::Knife) { divide(ui); }
                if icon_button(ui, icon, name, self.tool == t, !built || !t.draws()).clicked() { take = Some(t); }
            }
        })));
        if !phone {
            // From letter to letter without leaving the page.
            let c = self.letter;
            if !self.project.mark {
            let mid = Rect::from_min_size(pos2((left.left() + tools + 10.0).min(left.right() + 6.0).max(r.center().x - step / 2.0).min(left.right() + 6.0), r.top()), vec2(step, r.height()));
            for (by, x, word, icon) in [(-1, mid.left(), "Previous letter", Icon::Left), (1, mid.right() - 32.0, "Next letter", Icon::Right)] { if place(ui, word, Rect::from_min_size(pos2(x, mid.top()), vec2(32.0, 32.0)), |ui| icon_button(ui, icon, word, false, true).clicked()) { self.turn_to(self.next_letter(by)); } }
            let name = names::of(c);
            let words = if step < 200.0 || names::is_form(c) { names::label(c) } else if name.chars().count() > 1 && !name.starts_with("uni") { format!("{c}   {name}") } else { format!("{c}   U+{:04X}", c as u32) };
            ui.painter().text(mid.center(), Align2::CENTER_CENTER, words, medium(13.0), b.ink);
            }
            place(ui, "view", Rect::from_min_max(pos2(r.right() - views, r.top()), r.max), |ui| ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                let some = self.editor.is_some();
                let toggle = |ui: &mut Ui, icon, name, on: bool| { if on { ui.painter().rect_filled(Rect::from_min_size(ui.cursor().min, vec2(32.0, 32.0)).shrink(1.0), crate::theme::ROUND, b.tile_hover); } icon_button(ui, icon, name, false, true).clicked() };
                if toggle(ui, Icon::Snap, "Snap to lines and points", self.settings.snap) { self.settings.snap = !self.settings.snap; }
                if toggle(ui, Icon::Balance, "Curves keep their form when a point moves", self.settings.keeps) { self.settings.keeps = !self.settings.keeps; }
                for (icon, name, by) in [(Icon::Minus, "Further away", 0.8), (Icon::Fit, "The whole letter  F", 0.0), (Icon::Plus, "Closer", 1.25)] { if icon_button(ui, icon, name, false, some).clicked() { look = Some(by); } }
                divide(ui);
                if toggle(ui, Icon::PanelLeft, "Layers and letters", self.settings.left) { self.settings.left = !self.settings.left; }
                if toggle(ui, Icon::PanelRight, "What is in hand", self.settings.right) { self.settings.right = !self.settings.right; }
            }));
        }
        if self.over.is_none() && !ui.ctx().text_edit_focused() {
            let key = |k: Key| ui.input(|i| i.key_pressed(k) && i.modifiers.is_none());
            for (t, _, _, k) in ALL { if key(k) && (!built || !t.draws()) { take = Some(t); } }
            if key(Key::F) { look = Some(0.0); }
            if key(Key::Backslash) { let some = self.settings.left || self.settings.right; (self.settings.left, self.settings.right) = (!some, !some); }
        }
        if let (Some(by), Some(e)) = (look, &mut self.editor) { if by == 0.0 { e.fit(); } else { e.zoom(by); } }
        if let Some(t) = take { self.take_tool(t); }
    }

    /// The shape in two along a line, and one half in hand to be pulled away. With no layer in hand it goes
    /// through all it crosses, and the drawing becomes layers.
    fn slice(&mut self, a: Point, b: Point) -> bool {
        let c = self.letter;
        let halves = |o: &outline::Outline| if crossings(o, a, b).is_empty() { None } else { knife::cut(o, a, b) };
        let (mut new, mut half) = (vec![], vec![]);
        let drawing = self.family.as_ref().and_then(|f| f.drawn.get(&c)).filter(|_| self.chosen.is_empty() && !self.project.bare.contains(&c));
        if let Some([x, y]) = drawing.and_then(halves) {
            half.push(1);
            new.extend([Layer::new("Piece", &x, Mode::Add), Layer::new("Piece 2", &y, Mode::Add)]);
        }
        let bare = !new.is_empty();
        for (i, l) in self.project.layers.get(&c).into_iter().flatten().enumerate() {
            let hit = if self.chosen.is_empty() { l.on && l.mode != Mode::Guide } else { self.chosen.contains(&i) };
            let Some([x, y]) = hit.then(|| self.finished(l)).as_ref().and_then(halves) else { new.push(l.clone()); continue };
            half.push(new.len() + 1);
            for (o, name) in [(x, l.name.clone()), (y, format!("{} half", l.name))] { new.push(Layer { on: true, pattern: l.pattern, ..Layer::new(name, &o, l.mode) }); }
        }
        if half.is_empty() { return false; }
        if bare { self.project.bare.insert(c); }
        self.project.layers.insert(c, new);
        self.chosen = half;
        self.take_tool(Tool::Select);
        true
    }

    /// Any tool but Select, on the page. Says whether a layer was made of what it drew.
    pub fn use_tool(&mut self, ui: &mut Ui, stage: Rect, tool: Tool, e: &mut Editor, lines: &Lines, stem: f64) -> bool {
        let b = brand(ui);
        let resp = ui.interact(stage, egui::Id::unique("tool"), Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "The page, for the tool in hand"));
        // Asked before the memory is held: a response looks at the same context, and would wait for itself.
        if resp.clicked() { ui.ctx().memory_mut(|m| if let Some(f) = m.focused() { m.surrender_focus(f); }); }
        if resp.hovered() { ui.ctx().set_cursor_icon(match tool { Tool::Hand if resp.dragged() => egui::CursorIcon::Grabbing, Tool::Hand => egui::CursorIcon::Grab, _ => egui::CursorIcon::Crosshair }); }
        let paint = ui.painter().with_clip_rect(stage);
        let (press, now, shift) = ui.input(|i| (i.pointer.press_origin(), i.pointer.latest_pos(), i.modifiers.shift));
        let near = 9.0 / (e.shown(Point::new(1.0, 0.0), stage).x - e.shown(Point::ZERO, stage).x) as f64;
        let snaps = lines.snap;
        let others: Vec<f64> = outline::bounds(&lines.under).into_iter().chain(outline::bounds(&e.outline)).flat_map(|b| [b.x0, b.x1]).collect();
        let snap = |p: Point| {
            if !snaps { return p.round(); }
            let to = |all: &[f64], v: f64| all.iter().copied().min_by(|a, b| (a - v).abs().total_cmp(&(b - v).abs())).filter(|a| (a - v).abs() < near).unwrap_or(v);
            Point::new(to(&others, p.x), to(&lines.at, p.y)).round()
        };
        // With Shift it goes level, upright or halfway between, and snapping doesn't pull it off that.
        let straight = |from: Point, to: Point| if shift { from + eight(to - from) } else { to };
        let show = |paint: &egui::Painter, o: &outline::Outline| {
            let at = e.shown(Point::ZERO, stage) - stage.min;
            let size = e.shown(Point::new(1000.0, 0.0), stage).x - e.shown(Point::ZERO, stage).x;
            let sides = outline::path(o);
            crate::draw::fill(paint, stage, &(crate::draw::to_screen(at, size) * &sides), b.red.gamma_multiply(0.16));
            for s in sides.segments() { let c = s.to_cubic(); paint.add(egui::epaint::CubicBezierShape::from_points_stroke([c.p0, c.p1, c.p2, c.p3].map(|p| e.shown(p, stage)), false, egui::Color32::TRANSPARENT, Stroke::new(1.5, b.red))); }
        };
        let nib = self.nib.unwrap_or(Line { width: stem.round(), ..Line::default() });
        let mut made: Option<Layer> = None;
        let mut cut = None;
        let mut idle = self.pen.is_empty() && self.gauge.is_none();
        match tool {
            Tool::Select | Tool::Corner => {}
            Tool::Line | Tool::Knife => {
                let from = |p: Point| if tool == Tool::Line { snap(p) } else { p };
                if resp.drag_started() { self.begun = press.map(|o| { let o = from(e.at(o, stage)); (o, o) }); }
                if let (true, Some(s), Some(n)) = (resp.dragged(), self.begun, now) { let q = e.at(n, stage); self.begun = Some((s.0, if shift { straight(s.0, q).round() } else { from(q) })); }
                if let Some((p, q)) = self.begun {
                    idle = false;
                    let (a, z) = (e.shown(p, stage), e.shown(q, stage));
                    let l = Layer { line: Some(nib), ..Layer::new("Line", &[outline::Contour { nodes: vec![outline::Node::new(p, None), outline::Node::new(q, None)], open: true }], Mode::Add) };
                    let long = p.distance(q);
                    if tool == Tool::Line && long > 1.0 { show(&paint, &l.shape()); }
                    paint.line_segment([a, z], Stroke::new(1.5, b.red));
                    if long > 1.0 { paint.text(z + vec2(14.0, 14.0), Align2::LEFT_TOP, format!("{long:.0}   {:.0}°", (q - p).atan2().to_degrees() + 0.0).replace('-', "−"), medium(12.0), b.ink); }
                    if resp.drag_stopped() || !ui.input(|i| i.pointer.any_down()) { self.begun = None; if long > 2.0 { if tool == Tool::Line { made = Some(l); } else { cut = Some((p, q)); } } }
                }
            }
            Tool::Pencil => {
                if resp.drag_started() { self.trace = press.map(|p| e.at(p, stage)).into_iter().collect(); }
                if let (true, Some(n)) = (resp.dragged(), now) { let q = e.at(n, stage); if self.trace.last() != Some(&q) { self.trace.push(q); } }
                if !self.trace.is_empty() {
                    idle = false;
                    paint.add(egui::Shape::line(self.trace.iter().map(|p| e.shown(*p, stage)).collect(), Stroke::new(2.0, b.red)));
                    if resp.drag_stopped() || !ui.input(|i| i.pointer.any_down()) {
                        // As close to the hand as the eye can tell at this size.
                        let c = knife::fit(&std::mem::take(&mut self.trace), (near * 0.5).clamp(1.5, 12.0));
                        made = c.filter(|c| c.bounds().width().max(c.bounds().height()) > 4.0).map(|mut c| {
                            for n in &mut c.nodes { n.p = n.p.round(); n.out = n.out.map(|(a, b)| (a.round(), b.round())); }
                            Layer { line: c.open.then_some(Line { cap: Cap::Round, round: true, ..nib }), ..Layer::new("Pencil", &[c], Mode::Add) }
                        });
                    }
                }
            }
            Tool::Hand => if resp.dragged() { e.pan(resp.drag_delta()); idle = false; },
            Tool::Measure => {
                if resp.drag_started() { self.gauge = press.map(|p| (e.at(p, stage), e.at(p, stage))); }
                if let (true, Some(g), Some(n)) = (resp.dragged(), &mut self.gauge, now) { g.1 = straight(g.0, e.at(n, stage)); }
                if resp.clicked() { self.gauge = None; }
                if let Some((p, q)) = self.gauge { gauge(ui, &paint, stage, e, lines, p, q); }
            }
            Tool::Box | Tool::Oval | Tool::Triangle | Tool::Pill | Tool::Star | Tool::Ring | Tool::Arch => {
                if resp.drag_started() { self.begun = press.map(|o| { let o = snap(e.at(o, stage)); (o, o) }); }
                if let (true, Some(s), Some(n)) = (resp.dragged(), self.begun, now) {
                    let mut to = snap(e.at(n, stage));
                    if shift && !matches!(tool, Tool::Pill | Tool::Arch) { let d = to - s.0; let l = d.x.abs().max(d.y.abs()); to = s.0 + KVec::new(l * d.x.signum(), l * d.y.signum() * if tool == Tool::Triangle { 0.75f64.sqrt() } else { 1.0 }); }
                    self.begun = Some((s.0, to));
                }
                let mut done = None;
                if let Some((p, q)) = self.begun {
                    idle = false;
                    let r = Rect::from_two_pos(e.shown(p, stage), e.shown(q, stage));
                    let k = KRect::from_points(p, q);
                    if k.width() > 1.0 && k.height() > 1.0 { show(&paint, &shape(tool, k, stem).shape()); }
                    paint.text(r.right_bottom() + vec2(8.0, 4.0), Align2::LEFT_TOP, format!("{:.0} × {:.0}", k.width(), k.height()), medium(12.0), b.ink);
                    if resp.drag_stopped() || !ui.input(|i| i.pointer.any_down()) { done = Some(k); self.begun = None; }
                }
                if resp.clicked() { if let Some(p) = resp.interact_pointer_pos() { done = Some(KRect::from_center_size(e.at(p, stage).round(), (stem.round() * if matches!(tool, Tool::Ring | Tool::Arch) { 4.0 } else { 2.0 }, stem.round() * if matches!(tool, Tool::Pill | Tool::Ring | Tool::Arch) { 4.0 } else { 2.0 }))); } }
                if let Some(r) = done.filter(|r| r.width() > 2.0 && r.height() > 2.0) { made = Some(shape(tool, r, stem)); }
            }
            Tool::Pen => made = self.draw_path(ui, stage, e, &resp, &paint, snap, straight).map(|(p, open)| Layer { line: open.then_some(nib), ..Layer::new(if open { "Line" } else { "Path" }, &outline::read(&p, open), Mode::Add) }),
        }
        if idle && !resp.is_pointer_button_down_on() {
            let g = paint.layout(tool.hint().into(), medium(12.5), b.ink, stage.width() - 40.0);
            let r = Rect::from_center_size(pos2(stage.center().x, stage.bottom() - 26.0), g.size() + vec2(24.0, 14.0));
            floating(&paint, r, &b);
            paint.galley(r.center() - g.size() / 2.0, g, b.ink);
        }
        if ui.input(|i| i.key_pressed(Key::Escape)) { if self.pen.is_empty() && self.begun.is_none() && self.gauge.is_none() { self.tool = Tool::Select; } self.pen = Path::default(); self.begun = None; self.gauge = None; self.trace.clear(); }
        if let Some((p, q)) = cut { if self.slice(p, q) { self.editor = Some(std::mem::replace(e, Editor::new(self.letter, 1, vec![]))); return true; } }
        let Some(l) = made else { return false };
        let view = std::mem::replace(e, Editor::new(self.letter, 1, vec![]));
        let o = l.outline();
        self.add_layer(l);
        let mut n = Editor::new(self.letter, 1, self.chosen.clone()).see_as(Some(view));
        let owner = vec![self.chosen[0]; o.len()];
        n.load(o, owner);
        n.pick_all();
        self.editor = Some(n);
        true
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_path(&mut self, ui: &Ui, stage: Rect, e: &Editor, resp: &egui::Response, paint: &egui::Painter, snap: impl Fn(Point) -> Point, straight: impl Fn(Point, Point) -> Point) -> Option<(BezPath, bool)> {
        let b = brand(ui);
        let (press, now) = ui.input(|i| (i.pointer.press_origin(), i.pointer.latest_pos()));
        let first = self.pen.nodes.first().map(|n| e.shown(n.0, stage));
        let enough = self.pen.nodes.len() > 1;
        let closes = |p: egui::Pos2| enough && first.is_some_and(|f| f.distance(p) < 11.0);
        let shift = ui.input(|i| i.modifiers.shift);
        let lands = |last: Option<&(Point, Option<Point>)>, p: egui::Pos2| { let q = e.at(p, stage); match last { Some(l) if shift => straight(l.0, q).round(), _ => snap(q) } };
        let done = |pen: &mut Path| { let p = std::mem::take(pen).sides(true); (outline::from_path(&p).iter().map(|c| c.area().abs()).sum::<f64>() > 4.0).then_some((p, false)) };
        if ui.input(|i| i.key_pressed(Key::Enter)) && self.pen.nodes.len() > 1 { return Some((std::mem::take(&mut self.pen).sides(false), true)); }
        if ui.input(|i| i.key_pressed(Key::Backspace)) { self.pen.nodes.pop(); }
        if resp.clicked() || resp.drag_started() {
            if let Some(p) = press.or(resp.interact_pointer_pos()) {
                if closes(p) { return done(&mut self.pen); }
                let at = lands(self.pen.nodes.last(), p);
                if self.pen.nodes.last().is_none_or(|l| l.0 != at) { self.pen.nodes.push((at, None)); }
                self.pen.held = resp.drag_started();
            }
        }
        if let (true, true, Some(n), Some(last)) = (resp.dragged(), self.pen.held, now, self.pen.nodes.last_mut()) {
            let h = straight(last.0, e.at(n, stage)).round();
            last.1 = ((h - last.0).hypot() > 2.0).then_some(h);
        }
        if resp.drag_stopped() { self.pen.held = false; }
        // What there is so far, and where the next side would go.
        let show = |p: &BezPath, pen: Stroke| for s in p.segments() {
            let c = s.to_cubic();
            paint.add(egui::epaint::CubicBezierShape::from_points_stroke([c.p0, c.p1, c.p2, c.p3].map(|p| e.shown(p, stage)), false, egui::Color32::TRANSPARENT, pen));
        };
        show(&self.pen.sides(false), Stroke::new(2.0, b.ink));
        if let (Some(last), Some(p), false) = (self.pen.nodes.last(), resp.hover_pos(), self.pen.held) {
            let to = if closes(p) { self.pen.nodes[0] } else { (lands(Some(last), p), None) };
            show(&Path { nodes: vec![*last, to], held: false }.sides(false), Stroke::new(1.5, b.red.gamma_multiply(0.7)));
        }
        for (i, (p, h)) in self.pen.nodes.iter().enumerate() {
            let at = e.shown(*p, stage);
            if let Some(h) = h { for q in [*h, *p + (*p - *h)] { let q = e.shown(q, stage); paint.line_segment([at, q], Stroke::new(1.0, b.red)); paint.circle(q, 4.0, b.card, Stroke::new(1.5, b.red)); } }
            let hot = i == 0 && resp.hover_pos().is_some_and(closes);
            paint.rect(Rect::from_center_size(at, egui::Vec2::splat(if hot { 12.0 } else { 8.0 })), 1.0, if hot { b.red } else { b.card }, Stroke::new(1.5, b.red), StrokeKind::Middle);
        }
        None
    }
}

/// Where a line crosses the letter, in order along it, as shares of the line.
pub fn crossings(o: &outline::Outline, p: Point, q: Point) -> Vec<f64> {
    let line = Between::new(p, q);
    let mut all: Vec<f64> = o.iter().flat_map(|c| (0..c.sides()).map(|i| (c.is_line(i), c.seg(i))))
        .flat_map(|(straight, s)| (if straight { PathSeg::Line(Between::new(s.p0, s.p3)) } else { PathSeg::Cubic(s) }).intersect_line(line).into_iter().map(|h| h.line_t).collect::<Vec<_>>()).collect();
    all.sort_by(f64::total_cmp);
    let least = 0.5 / line.p0.distance(line.p1).max(1.0);
    all.dedup_by(|a, b| (*a - *b).abs() < least);
    all
}

fn gauge(ui: &Ui, paint: &egui::Painter, stage: Rect, e: &Editor, lines: &Lines, p: Point, q: Point) {
    let b = brand(ui);
    let (a, z) = (e.shown(p, stage), e.shown(q, stage));
    paint.line_segment([a, z], Stroke::new(1.5, b.red));
    let long = p.distance(q);
    if long < 1.0 { return; }
    let label = |at: egui::Pos2, words: String, fill: egui::Color32, ink: egui::Color32| {
        let g = paint.layout_no_wrap(words, medium(12.0), ink);
        let r = Rect::from_center_size(at, g.size() + vec2(12.0, 6.0));
        paint.rect_filled(r, crate::theme::ROUND, fill);
        paint.galley(r.center() - g.size() / 2.0, g, ink);
    };
    let mut at = vec![0.0];
    at.extend(crossings(if lines.under.is_empty() { &e.outline } else { &lines.under }, p, q));
    at.push(1.0);
    for t in &at[1..at.len() - 1] { paint.circle(a.lerp(z, *t as f32), 4.0, b.card, Stroke::new(1.5, b.red)); }
    // Each stretch between two edges: a stroke, or the white beside it.
    let off = { let d = (z - a).normalized(); vec2(-d.y, d.x) * if d.x.abs() > d.y.abs() { 16.0 } else { 24.0 } };
    if at.len() > 2 { for w in at.windows(2) { let d = (w[1] - w[0]) * long; if d >= 1.0 && (z - a).length() * (w[1] - w[0]) as f32 > 22.0 { label(a.lerp(z, ((w[0] + w[1]) / 2.0) as f32) + off, format!("{d:.0}"), b.ink, b.on_ink); } } }
    label(z + vec2(0.0, 20.0), format!("{long:.0}"), b.solid_red, egui::Color32::WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_closes_with_the_points_it_was_given() {
        let p = Path { nodes: vec![(Point::new(0.0, 0.0), None), (Point::new(100.0, 0.0), None), (Point::new(100.0, 100.0), Some(Point::new(60.0, 140.0)))], held: false };
        let o = outline::from_path(&p.sides(true));
        assert_eq!((o.len(), o[0].len()), (1, 3));
        assert!(o[0].is_line(0) && !o[0].is_line(1) && !o[0].is_line(2));
    }

    #[test]
    fn shapes_have_the_points_they_need() {
        let nodes = |t: Tool, w: f64, h: f64| { let r = KRect::new(10.0, 0.0, 10.0 + w, h); let o = shape(t, r, 80.0).outline(); let b = outline::bounds(&o).unwrap(); assert!((b.width() - w).abs() < 0.01 && (b.height() - h).abs() < 0.01); (o[0].len(), o[0].area().abs()) };
        assert_eq!(nodes(Tool::Triangle, 200.0, 100.0), (3, 10000.0));
        for (w, h) in [(100.0, 300.0), (300.0, 100.0)] { let (n, area) = nodes(Tool::Pill, w, h); assert_eq!(n, 6); assert!((area - 20000.0 - std::f64::consts::PI * 2500.0).abs() < 20.0); }
        assert_eq!(nodes(Tool::Pill, 100.0, 100.0).0, 4);
        assert_eq!(nodes(Tool::Star, 300.0, 200.0).0, 10);
        // Lines fill the box with their edge, whatever its size.
        for t in [Tool::Ring, Tool::Arch] { for (w, h) in [(400.0, 500.0), (500.0, 200.0), (60.0, 60.0)] {
            let l = shape(t, KRect::new(10.0, 0.0, 10.0 + w, h), 80.0);
            assert!(l.outline()[0].open == (t == Tool::Arch) && l.line.is_some());
            let b = outline::bounds(&l.shape()).unwrap();
            assert!((b.x0 - 10.0).abs() < 0.5 && b.y0.abs() < 0.5 && (b.width() - w).abs() < 0.7 && (b.height() - h).abs() < 0.7, "{t:?} {w} {h} {b:?}");
        } }
    }

    #[test]
    fn a_line_finds_both_sides_of_a_stem() {
        let o = outline::from_path(&KRect::new(20.0, 0.0, 100.0, 700.0).to_path(0.1));
        let at = crossings(&o, Point::new(0.0, 300.0), Point::new(200.0, 300.0));
        assert_eq!(at.len(), 2);
        assert!(((at[1] - at[0]) * 200.0 - 80.0).abs() < 1e-6);
    }
}

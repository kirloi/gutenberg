//! The tools beside the page, and what each does on it.

use crate::app::App;
use crate::draw::Icon;
use crate::edit::{Editor, Lines};
use crate::parts::*;
use crate::theme::{brand, medium};
use crate::window::place;
use egui::{pos2, vec2, Align2, Key, Rect, Sense, Stroke, StrokeKind, Ui};
use gutenberg_core::kurbo::{BezPath, Ellipse, Line, PathSeg, Point, Rect as KRect, Shape as _, Vec2 as KVec};
use gutenberg_core::outline;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tool { Select, Hand, Pen, Box, Oval, Triangle, Pill, Measure }

/// In groups: getting around, making, checking.
const ALL: [(Tool, Icon, &str, Key); 8] = [
    (Tool::Select, Icon::Arrow, "Select  V", Key::V), (Tool::Hand, Icon::Hand, "Hand  H", Key::H),
    (Tool::Pen, Icon::Pen, "Pen  P", Key::P), (Tool::Box, Icon::Box, "Box  R", Key::R), (Tool::Oval, Icon::Oval, "Oval  O", Key::O),
    (Tool::Triangle, Icon::Triangle, "Triangle  T", Key::T), (Tool::Pill, Icon::Pill, "Pill  L", Key::L),
    (Tool::Measure, Icon::Measure, "Measure  M", Key::M),
];

impl Tool {
    fn draws(self) -> bool { !matches!(self, Tool::Select | Tool::Hand | Tool::Measure) }
    /// How to use it, for as long as it hasn't been used.
    fn hint(self) -> &'static str {
        match self {
            Tool::Select => "", Tool::Hand => "Pull the page",
            Tool::Pen => "Click for a corner, pull for a curve. Click the first point to close it",
            Tool::Box => "Pull out a box. Shift makes it square", Tool::Oval => "Pull out an oval. Shift makes it a circle",
            Tool::Triangle => "Pull out a triangle. Shift makes its sides equal", Tool::Pill => "Pull out a pill, lying or standing",
            Tool::Measure => "Pull a line across the letter",
        }
    }
}

/// The shape a tool makes in a box, and its name.
fn shape(tool: Tool, r: KRect) -> (BezPath, &'static str) {
    match tool {
        Tool::Oval => (Ellipse::from_rect(r).to_path(0.1), "Oval"),
        Tool::Triangle => { let mut p = BezPath::new(); p.move_to((r.x0, r.y0)); p.line_to((r.x1, r.y0)); p.line_to((r.center().x, r.y1)); p.close_path(); (p, "Triangle") }
        Tool::Pill => {
            // Two half rounds, and the sides between them where it is longer than wide.
            let d = r.width().min(r.height()) / 2.0;
            let k = d * 0.5522847498;
            let (a, b) = (r.x0 + d, r.x1 - d);
            let (c, e) = (r.y0 + d, r.y1 - d);
            let mut p = BezPath::new();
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
            (p, "Pill")
        }
        _ => (r.to_path(0.1), "Box"),
    }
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
        if t != self.tool { self.pen = Path::default(); self.begun = None; self.gauge = None; }
        self.tool = t;
        // Shapes are drawn on the Regular.
        if t.draws() { self.weight = 400.0; }
    }

    /// The tools in a column on the page, or in a row on a phone.
    pub fn tool_panel(&mut self, ui: &mut Ui, stage: Rect, phone: bool) {
        let b = brand(ui);
        let built = self.family.as_ref().and_then(|f| f.glyphs.get(&self.letter)).is_some_and(|g| g.built);
        let side = if ui.input(|i| i.has_touch_screen()) { 36.0 } else { 32.0 };
        let r = if phone { Rect::from_center_size(pos2(stage.center().x, stage.top() + 28.0), vec2(side * ALL.len() as f32 + 8.0, side + 8.0)) } else { Rect::from_min_size(stage.min + vec2(12.0, 12.0), vec2(side + 8.0, side * (ALL.len() + 3) as f32 + 27.0 + 8.0)) };
        // So that a press between two tools isn't one on the page.
        let _ = ui.interact(r, egui::Id::unique("tool panel"), Sense::click_and_drag());
        floating(ui.painter(), r, &b);
        let mut take = None;
        let mut look = None;
        place(ui, "tools", r.shrink(4.0), |ui| {
            let layout = if phone { egui::Layout::left_to_right(egui::Align::Min) } else { egui::Layout::top_down(egui::Align::Min) };
            ui.with_layout(layout, |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                for (t, icon, name, _) in ALL {
                    if !phone && matches!(t, Tool::Pen | Tool::Measure) { divide(ui); }
                    if icon_button(ui, icon, name, self.tool == t, !built || !t.draws()).clicked() { take = Some(t); }
                }
                if phone { return; }
                divide(ui);
                for (icon, name, by) in [(Icon::Plus, "Closer", 1.25), (Icon::Fit, "The whole letter  F", 0.0), (Icon::Minus, "Further away", 0.8)] { if icon_button(ui, icon, name, false, self.editor.is_some()).clicked() { look = Some(by); } }
            });
        });
        if self.over.is_none() && !ui.ctx().text_edit_focused() {
            let key = |k: Key| ui.input(|i| i.key_pressed(k) && i.modifiers.is_none());
            for (t, _, _, k) in ALL { if key(k) && (!built || !t.draws()) { take = Some(t); } }
            if key(Key::F) { look = Some(0.0); }
        }
        if let (Some(by), Some(e)) = (look, &mut self.editor) { if by == 0.0 { e.fit(); } else { e.zoom(by); } }
        if let Some(t) = take { self.take_tool(t); }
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
        let straight = |from: Point, to: Point| { let d = to - from; if !shift { to } else if d.x.abs() > d.y.abs() { Point::new(to.x, from.y) } else { Point::new(from.x, to.y) } };
        let mut made: Option<(BezPath, &str)> = None;
        let mut idle = self.pen.is_empty() && self.gauge.is_none();
        match tool {
            Tool::Select => {}
            Tool::Hand => if resp.dragged() { e.pan(resp.drag_delta()); idle = false; },
            Tool::Measure => {
                if resp.drag_started() { self.gauge = press.map(|p| (e.at(p, stage), e.at(p, stage))); }
                if let (true, Some(g), Some(n)) = (resp.dragged(), &mut self.gauge, now) { g.1 = straight(g.0, e.at(n, stage)); }
                if resp.clicked() { self.gauge = None; }
                if let Some((p, q)) = self.gauge { gauge(ui, &paint, stage, e, lines, p, q); }
            }
            Tool::Box | Tool::Oval | Tool::Triangle | Tool::Pill => {
                if resp.drag_started() { self.begun = press.map(|o| { let o = snap(e.at(o, stage)); (o, o) }); }
                if let (true, Some(s), Some(n)) = (resp.dragged(), self.begun, now) {
                    let mut to = snap(e.at(n, stage));
                    if shift && tool != Tool::Pill { let d = to - s.0; let l = d.x.abs().max(d.y.abs()); to = s.0 + KVec::new(l * d.x.signum(), l * d.y.signum() * if tool == Tool::Triangle { 0.75f64.sqrt() } else { 1.0 }); }
                    self.begun = Some((s.0, to));
                }
                let mut done = None;
                if let Some((p, q)) = self.begun {
                    idle = false;
                    let r = Rect::from_two_pos(e.shown(p, stage), e.shown(q, stage));
                    let (fill, pen) = (b.red.gamma_multiply(0.16), Stroke::new(1.5, b.red));
                    let k = KRect::from_points(p, q);
                    if k.area() > 0.0 {
                        let sides = shape(tool, k).0;
                        let o = e.shown(Point::ZERO, stage) - stage.min;
                        let size = (e.shown(Point::new(1.0, 0.0), stage).x - e.shown(Point::ZERO, stage).x) * 1000.0;
                        crate::draw::fill(&paint, stage, &(crate::draw::to_screen(o, size) * &sides), fill);
                        for s in sides.segments() { let c = s.to_cubic(); paint.add(egui::epaint::CubicBezierShape::from_points_stroke([c.p0, c.p1, c.p2, c.p3].map(|p| e.shown(p, stage)), false, egui::Color32::TRANSPARENT, pen)); }
                    }
                    paint.text(r.right_bottom() + vec2(8.0, 4.0), Align2::LEFT_TOP, format!("{:.0} × {:.0}", k.width(), k.height()), medium(12.0), b.ink);
                    if resp.drag_stopped() || !ui.input(|i| i.pointer.any_down()) { done = Some(k); self.begun = None; }
                }
                if resp.clicked() { if let Some(p) = resp.interact_pointer_pos() { done = Some(KRect::from_center_size(e.at(p, stage).round(), (stem.round() * 2.0, stem.round() * if tool == Tool::Pill { 4.0 } else { 2.0 }))); } }
                if let Some(r) = done.filter(|r| r.width() > 2.0 && r.height() > 2.0) { made = Some(shape(tool, r)); }
            }
            Tool::Pen => made = self.draw_path(ui, stage, e, &resp, &paint, snap, straight).map(|p| (p, "Path")),
        }
        if idle && !resp.is_pointer_button_down_on() {
            let g = paint.layout(tool.hint().into(), medium(12.5), b.ink, stage.width() - 40.0);
            let r = Rect::from_center_size(pos2(stage.center().x, stage.bottom() - 26.0), g.size() + vec2(24.0, 14.0));
            floating(&paint, r, &b);
            paint.galley(r.center() - g.size() / 2.0, g, b.ink);
        }
        if ui.input(|i| i.key_pressed(Key::Escape)) { if self.pen.is_empty() && self.begun.is_none() && self.gauge.is_none() { self.tool = Tool::Select; } self.pen = Path::default(); self.begun = None; self.gauge = None; }
        let Some((path, name)) = made else { return false };
        let view = std::mem::replace(e, Editor::new(self.letter, 1, vec![]));
        self.add_layer(path.to_svg(), name);
        let mut n = Editor::new(self.letter, 1, self.chosen.clone()).see_as(Some(view));
        let o = outline::from_path(&path);
        let owner = vec![self.chosen[0]; o.len()];
        n.load(o, owner);
        n.pick_all();
        self.editor = Some(n);
        true
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_path(&mut self, ui: &Ui, stage: Rect, e: &Editor, resp: &egui::Response, paint: &egui::Painter, snap: impl Fn(Point) -> Point, straight: impl Fn(Point, Point) -> Point) -> Option<BezPath> {
        let b = brand(ui);
        let (press, now) = ui.input(|i| (i.pointer.press_origin(), i.pointer.latest_pos()));
        let first = self.pen.nodes.first().map(|n| e.shown(n.0, stage));
        let enough = self.pen.nodes.len() > 1;
        let closes = |p: egui::Pos2| enough && first.is_some_and(|f| f.distance(p) < 11.0);
        let lands = |last: Option<&(Point, Option<Point>)>, p: egui::Pos2| { let q = e.at(p, stage); snap(last.map_or(q, |l| straight(l.0, q))) };
        let done = |pen: &mut Path| { let p = std::mem::take(pen).sides(true); (outline::from_path(&p).iter().map(|c| c.area().abs()).sum::<f64>() > 4.0).then_some(p) };
        if ui.input(|i| i.key_pressed(Key::Enter)) && self.pen.nodes.len() > 1 { return done(&mut self.pen); }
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
    let line = Line::new(p, q);
    let mut all: Vec<f64> = o.iter().flat_map(|c| (0..c.len()).map(|i| (c.is_line(i), c.seg(i))))
        .flat_map(|(straight, s)| (if straight { PathSeg::Line(Line::new(s.p0, s.p3)) } else { PathSeg::Cubic(s) }).intersect_line(line).into_iter().map(|h| h.line_t).collect::<Vec<_>>()).collect();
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
        let nodes = |t: Tool, w: f64, h: f64| { let r = KRect::new(10.0, 0.0, 10.0 + w, h); let o = outline::from_path(&shape(t, r).0); let b = outline::bounds(&o).unwrap(); assert!((b.width() - w).abs() < 0.01 && (b.height() - h).abs() < 0.01); (o[0].len(), o[0].area().abs()) };
        assert_eq!(nodes(Tool::Triangle, 200.0, 100.0), (3, 10000.0));
        for (w, h) in [(100.0, 300.0), (300.0, 100.0)] { let (n, area) = nodes(Tool::Pill, w, h); assert_eq!(n, 6); assert!((area - 20000.0 - std::f64::consts::PI * 2500.0).abs() < 20.0); }
        assert_eq!(nodes(Tool::Pill, 100.0, 100.0).0, 4);
    }

    #[test]
    fn a_line_finds_both_sides_of_a_stem() {
        let o = outline::from_path(&KRect::new(20.0, 0.0, 100.0, 700.0).to_path(0.1));
        let at = crossings(&o, Point::new(0.0, 300.0), Point::new(200.0, 300.0));
        assert_eq!(at.len(), 2);
        assert!(((at[1] - at[0]) * 200.0 - 80.0).abs() < 1e-6);
    }
}

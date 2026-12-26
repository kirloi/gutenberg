//! Moving points and curves by hand. Everything can be taken hold of directly: a point, a handle,
//! the curve itself, a straight side. What was smooth stays smooth.

use crate::draw;
use crate::theme::{brand, medium};
use gutenberg_core::kurbo::{CubicBez, ParamCurve, ParamCurveNearest, Point, Vec2 as KVec};
use gutenberg_core::outline::{self, tangent, Outline};
use egui::{pos2, vec2, Align2, Color32, Key, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2};
use std::collections::BTreeSet;

type At = (usize, usize);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hold { Node(At), Handle(At, bool), Side(At, f64), /// A whole contour, taken by its inside.
    Body(usize), Frame, Page }

struct Drag { hold: Hold, from: Point, screen: Pos2, before: Outline }

pub struct Editor {
    pub ch: char,
    /// 0 Extra Light, 1 Regular, 2 Black. Only the Regular can gain or lose points.
    pub end: usize,
    /// Which layer over the drawing, or the drawing itself.
    pub layer: Option<usize>,
    pub outline: Outline,
    picked: BTreeSet<At>,
    drag: Option<Drag>,
    /// The page point in the middle, and pixels per unit; none until first shown.
    view: Option<(Point, f64)>,
}

/// Lines across the page to work to, and what else there is to see under the points.
pub struct Lines {
    pub at: Vec<f64>,
    /// What each line is called, or nothing where names are left out.
    pub names: &'static [&'static str],
    pub under: Outline,
    pub cuts: bool,
    pub snap: bool,
    /// The letter's own space in white.
    pub paper: bool,
    /// How far an arrow goes with Shift.
    pub leap: f64,
}

impl Editor {
    pub fn new(ch: char, end: usize, layer: Option<usize>) -> Editor { Editor { ch, end, layer, outline: vec![], picked: BTreeSet::new(), drag: None, view: None } }
    /// The same place on the page, for another layer or weight of the letter.
    pub fn see_as(mut self, other: Option<Editor>) -> Editor { self.view = other.filter(|o| o.ch == self.ch).and_then(|o| o.view); self }

    /// Where a place on the screen is on the page.
    pub fn at(&self, s: Pos2, area: Rect) -> Point { let (c, k) = self.view.unwrap_or((Point::new(300.0, 350.0), 0.4)); from_screen(s, area, c, k) }
    pub fn shown(&self, p: Point, area: Rect) -> Pos2 { let (c, k) = self.view.unwrap_or((Point::new(300.0, 350.0), 0.4)); to_screen(p, area, c, k) }

    pub fn pick_all(&mut self) { self.picked = self.outline.iter().enumerate().flat_map(|(c, o)| (0..o.len()).map(move |i| (c, i))).collect(); }

    /// The box around what is picked, or around everything.
    pub fn frame(&self) -> Option<gutenberg_core::kurbo::Rect> {
        let whole = !self.any_picked() || self.outline.iter().enumerate().all(|(c, o)| (0..o.len()).all(|i| self.picked.contains(&(c, i))));
        if whole { return outline::bounds(&self.outline); }
        let mut p = self.picked.iter().map(|&a| self.node(a));
        let first = p.next()?;
        Some(p.fold(gutenberg_core::kurbo::Rect::from_points(first, first), |r, q| r.union_pt(q)))
    }

    /// Moves and stretches the same into another box.
    pub fn set_frame(&mut self, from: gutenberg_core::kurbo::Rect, to: gutenberg_core::kurbo::Rect) {
        let k = |a: f64, b: f64| if a.abs() < 1e-6 { 1.0 } else { b / a };
        let (kx, ky) = (k(from.width(), to.width()), k(from.height(), to.height()));
        let f = |p: Point| Point::new(to.x0 + (p.x - from.x0) * kx, to.y0 + (p.y - from.y0) * ky);
        let all = !self.any_picked();
        let which: Vec<At> = self.outline.iter().enumerate().flat_map(|(c, o)| (0..o.len()).map(move |i| (c, i))).filter(|a| all || self.picked.contains(a)).collect();
        let old = self.outline.clone();
        for &a in &which { for out in [false, true] { if let Some(h) = handle(&old, a, out) { self.set_handle(a, out, f(h)); } } self.outline[a.0].nodes[a.1].p = f(old[a.0].nodes[a.1].p); }
    }

    pub fn any_picked(&self) -> bool { !self.picked.is_empty() }
    pub fn fit(&mut self) { self.view = None; }
    pub fn pan(&mut self, d: Vec2) { if let Some((c, k)) = &mut self.view { *c += KVec::new(-d.x as f64 / *k, d.y as f64 / *k); } }
    pub fn zoom(&mut self, by: f64) { if let Some((_, k)) = &mut self.view { *k = (*k * by).clamp(0.05, 40.0); } }

    /// Turns what is picked over, or everything when nothing is: whole contours, inside their own box.
    pub fn flip(&mut self, across: bool) -> bool {
        let which: BTreeSet<usize> = if self.any_picked() { self.picked.iter().map(|a| a.0).collect() } else { (0..self.outline.len()).collect() };
        let some: Outline = which.iter().map(|&c| self.outline[c].clone()).collect();
        let Some(b) = outline::bounds(&some) else { return false };
        for c in which {
            // Turned over it runs the other way round, and a hole would fill.
            self.outline[c] = self.outline[c].map(|p| if across { Point::new(b.x0 + b.x1 - p.x, p.y) } else { Point::new(p.x, b.y0 + b.y1 - p.y) }).reversed();
            if self.any_picked() { self.picked.extend((0..self.outline[c].len()).map(|i| (c, i))); }
        }
        true
    }

    /// The outline as it is now, unless a hand is on it.
    pub fn load(&mut self, o: Outline) {
        if self.drag.is_some() { return; }
        self.picked.retain(|&(c, i)| o.get(c).is_some_and(|c| i < c.len()));
        self.outline = o;
    }

    fn neighbours(&self, (c, i): At) -> (At, At) { let n = self.outline[c].len(); ((c, (i + n - 1) % n), (c, (i + 1) % n)) }

    // What the buttons do. Each says whether anything changed.

    pub fn all_smooth(&self) -> bool { self.any_picked() && self.picked.iter().all(|&a| is_smooth(&self.outline, a)) }
    pub fn all_curves(&self) -> bool { let s = self.sides(); !s.is_empty() && s.iter().all(|&(c, i)| self.outline[c].nodes[i].out.is_some()) }

    /// The sides between picked points; with a single point, the one after it.
    fn sides(&self) -> Vec<At> {
        let between: Vec<At> = self.picked.iter().copied().filter(|&a| self.picked.contains(&self.neighbours(a).1)).collect();
        if between.is_empty() { self.picked.iter().copied().collect() } else { between }
    }

    pub fn toggle_smooth(&mut self) -> bool {
        let smooth = !self.all_smooth();
        for a in self.picked.clone() { if smooth { self.make_smooth(a) } else { self.make_corner(a) } }
        self.any_picked()
    }

    fn make_smooth(&mut self, a: At) {
        let (prev, next) = self.neighbours(a);
        let p = self.node(a);
        let (q, r) = (self.node(prev), self.node(next));
        let third = |o: &mut Outline, s: At, e: Point| { let n = &mut o[s.0].nodes[s.1]; if n.out.is_none() { n.out = Some((n.p.lerp(e, 1.0 / 3.0), n.p.lerp(e, 2.0 / 3.0))); } };
        // Between two straight sides there is nothing to be smooth with yet.
        if self.outline[a.0].nodes[a.1].out.is_none() && self.outline[prev.0].nodes[prev.1].out.is_none() { third(&mut self.outline, a, r); third(&mut self.outline, prev, p); }
        let line_in = self.outline[prev.0].nodes[prev.1].out.is_none();
        let line_out = self.outline[a.0].nodes[a.1].out.is_none();
        let (i, o) = (self.handle(a, false), self.handle(a, true));
        let along = if line_in { p - q } else if line_out { r - p } else {
            let u = o.unwrap_or(r) - i.unwrap_or(q);
            // Nearly level or upright means level or upright.
            if u.x.abs() < u.y.abs() * 0.15 { KVec::new(0.0, u.y) } else if u.y.abs() < u.x.abs() * 0.15 { KVec::new(u.x, 0.0) } else { u }
        };
        if along.hypot() < 1e-6 { return; }
        let d = along.normalize();
        if let Some(h) = i { let l = (p - h).hypot().max((p - q).hypot() * 0.15); self.set_handle(a, false, p - d * l); }
        if let Some(h) = o { let l = (h - p).hypot().max((r - p).hypot() * 0.15); self.set_handle(a, true, p + d * l); }
    }

    fn make_corner(&mut self, a: At) {
        let (prev, next) = self.neighbours(a);
        let p = self.node(a);
        let (q, r) = (self.node(prev), self.node(next));
        if let Some(h) = self.handle(a, false) { let l = (p - h).hypot(); self.set_handle(a, false, p + (q - p).normalize() * l.min((q - p).hypot() * 0.5)); }
        if let Some(h) = self.handle(a, true) { let l = (h - p).hypot(); self.set_handle(a, true, p + (r - p).normalize() * l.min((r - p).hypot() * 0.5)); }
    }

    pub fn toggle_curve(&mut self) -> bool {
        let curve = !self.all_curves();
        let sides = self.sides();
        for &(c, i) in &sides {
            let e = self.node(self.neighbours((c, i)).1);
            let n = &mut self.outline[c].nodes[i];
            n.out = if !curve { None } else { n.out.or(Some((n.p.lerp(e, 1.0 / 3.0), n.p.lerp(e, 2.0 / 3.0)))) };
        }
        !sides.is_empty()
    }

    pub fn add_points(&mut self) -> bool {
        let mut sides = self.sides();
        sides.sort_by(|a, b| b.cmp(a));
        let mut new = BTreeSet::new();
        for &s in &sides { let at = self.split(s, 0.5); new = new.into_iter().map(|(c, i): At| if c == at.0 && i >= at.1 { (c, i + 1) } else { (c, i) }).collect(); new.insert(at); }
        if !new.is_empty() { self.picked = new; }
        !sides.is_empty()
    }

    fn split(&mut self, (c, i): At, t: f64) -> At {
        let line = self.outline[c].is_line(i);
        let s = self.outline[c].seg(i);
        let nodes = &mut self.outline[c].nodes;
        if line { nodes.insert(i + 1, outline::Node { p: s.p0.lerp(s.p3, t), out: None }); } else {
            let (a, b) = (s.subsegment(0.0..t), s.subsegment(t..1.0));
            nodes[i].out = Some((a.p1, a.p2));
            nodes.insert(i + 1, outline::Node { p: b.p0, out: Some((b.p1, b.p2)) });
        }
        (c, i + 1)
    }

    pub fn remove(&mut self) -> bool {
        let mut any = false;
        for (c, i) in std::mem::take(&mut self.picked).into_iter().rev() {
            if self.outline[c].len() <= 2 {
                if self.outline.len() > 1 { self.outline.remove(c); any = true; }
                continue;
            }
            let n = self.outline[c].len();
            let prev = (i + n - 1) % n;
            let (a, b) = (self.outline[c].seg(prev), self.outline[c].seg(i));
            if !(self.outline[c].is_line(prev) && self.outline[c].is_line(i)) {
                // The two outer handles reach over what the two pieces covered.
                let (la, lb) = ((a.p3 - a.p0).hypot().max(1e-6), (b.p3 - b.p0).hypot().max(1e-6));
                self.outline[c].nodes[prev].out = Some((a.p0 + (a.p1 - a.p0) * ((la + lb) / la), b.p3 + (b.p2 - b.p3) * ((la + lb) / lb)));
            }
            self.outline[c].nodes.remove(i);
            any = true;
        }
        any
    }

    fn node(&self, (c, i): At) -> Point { self.outline[c].nodes[i].p }

    fn handle(&self, a: At, out: bool) -> Option<Point> { handle(&self.outline, a, out) }

    fn set_handle(&mut self, a: At, out: bool, to: Point) {
        let at = if out { a } else { self.neighbours(a).0 };
        if let Some(h) = &mut self.outline[at.0].nodes[at.1].out { if out { h.0 = to } else { h.1 = to } }
    }

    /// Moves a handle, and swings the one across a smooth point with it. Beside a straight side it can only slide.
    fn pull(&mut self, before: &Outline, a: At, out: bool, to: Point, free: bool) {
        let p = self.node(a);
        let mut to = to;
        if !free && is_smooth(before, a) {
            match handle(before, a, !out) {
                Some(other) => {
                    let d = p - to;
                    let long = (other - before[a.0].nodes[a.1].p).hypot();
                    if d.hypot() > 1e-6 { self.set_handle(a, !out, p + d.normalize() * long); }
                }
                None => {
                    let (prev, next) = self.neighbours(a);
                    let d = if out { p - self.node(prev) } else { p - self.node(next) };
                    if d.hypot() > 1e-6 { let d = d.normalize(); to = p + d * (to - p).dot(d).max(1.0); }
                }
            }
        }
        self.set_handle(a, out, to);
    }

    fn move_nodes(&mut self, which: &BTreeSet<At>, d: KVec) {
        for &a in which {
            // Its handles go with it.
            for out in [false, true] { if let Some(h) = self.handle(a, out) { self.set_handle(a, out, h + d); } }
            self.outline[a.0].nodes[a.1].p += d;
        }
    }

    /// The canvas. Says whether the outline changed.
    pub fn show(&mut self, ui: &mut Ui, area: Rect, lines: &Lines, advance: (f64, f64)) -> bool {
        let b = brand(ui);
        let resp = ui.interact(area, egui::Id::unique("points"), Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("The points of {}", self.ch)));
        if self.view.is_none() {
            if let Some(bx) = outline::bounds(&self.outline).into_iter().chain(outline::bounds(&lines.under)).reduce(|a, b| a.union(b)).or(Some(gutenberg_core::kurbo::Rect::new(0.0, 0.0, 560.0, 700.0))) {
                let tall = lines.at.iter().fold(bx, |r, &y| r.union_pt(Point::new(r.x0, y)));
                let k = (area.width() as f64 * 0.8 / tall.width()).min(area.height() as f64 * 0.82 / tall.height());
                self.view = Some((tall.center(), k));
            }
        }
        let (mut centre, mut k) = self.view.unwrap_or((Point::new(300.0, 350.0), 0.4));
        let touch = ui.input(|i| i.has_touch_screen());
        let fingers = ui.input(|i| i.multi_touch());

        // Looking around: two fingers, the wheel, or the middle button.
        if ui.rect_contains_pointer(area) || fingers.is_some() {
            let (zoom, scroll, pointer) = ui.input(|i| (i.zoom_delta() as f64, i.smooth_scroll_delta(), i.pointer.hover_pos()));
            let mut pan = scroll;
            let mut about = pointer.unwrap_or(area.center());
            if let Some(f) = fingers { pan = f.translation_delta; about = f.center_pos; }
            if ui.input(|i| i.pointer.middle_down()) { pan = ui.input(|i| i.pointer.delta()); }
            let under = from_screen(about, area, centre, k);
            k = (k * zoom).clamp(0.05, 40.0);
            let now = from_screen(about, area, centre, k);
            centre += under - now;
            centre += KVec::new(-pan.x as f64 / k, pan.y as f64 / k);
        }
        if fingers.is_some() { if let Some(d) = self.drag.take() { self.outline = d.before; } }

        let to = { let c = centre; move |p: Point| to_screen(p, area, c, k) };
        let reach = if touch { 24.0 } else { 9.0 };
        let mut changed = false;

        // Taking hold.
        let press = ui.input(|i| i.pointer.press_origin());
        let shift = ui.input(|i| i.modifiers.shift);
        let alt = ui.input(|i| i.modifiers.alt);
        if resp.drag_started_by(egui::PointerButton::Primary) && fingers.is_none() {
            if let Some(at) = press {
                let body = || self.inside(from_screen(at, area, centre, k)).filter(|&c| self.layer.is_some() || self.is_whole(c)).map(Hold::Body);
                let hold = self.find(at, reach, &to).or_else(body).unwrap_or(if touch { Hold::Page } else { Hold::Frame });
                match hold {
                    Hold::Node(a) if !self.picked.contains(&a) => { if !shift { self.picked.clear(); } self.picked.insert(a); }
                    Hold::Side(a, _) if !(self.picked.contains(&a) && self.picked.contains(&self.neighbours(a).1)) => {
                        if !shift { self.picked.clear(); }
                        let n = self.neighbours(a).1;
                        self.picked.extend([a, n]);
                    }
                    Hold::Body(c) if !self.is_whole(c) => { if !shift { self.picked.clear(); } self.picked.extend((0..self.outline[c].len()).map(|i| (c, i))); }
                    Hold::Frame if !shift => self.picked.clear(),
                    _ => {}
                }
                self.drag = Some(Drag { hold, from: from_screen(at, area, centre, k), screen: at, before: self.outline.clone() });
            }
        }
        let mut guides: Vec<(Point, Point)> = vec![];
        let mut frame = None;
        if let (Some(d), Some(now)) = (self.drag.take(), ui.input(|i| i.pointer.latest_pos())) {
            let mut delta = from_screen(now, area, centre, k) - d.from;
            match d.hold {
                Hold::Page => { let m = ui.input(|i| i.pointer.delta()); centre += KVec::new(-m.x as f64 / k, m.y as f64 / k); }
                Hold::Frame => {
                    let r = Rect::from_two_pos(d.screen, now);
                    frame = Some(r);
                    if !shift { self.picked.clear(); }
                    for (c, o) in self.outline.iter().enumerate() { for (i, n) in o.nodes.iter().enumerate() { if r.contains(to(n.p)) { self.picked.insert((c, i)); } } }
                }
                Hold::Node(a) => {
                    if shift { if delta.x.abs() > delta.y.abs() { delta.y = 0.0 } else { delta.x = 0.0 } }
                    let p = d.before[a.0].nodes[a.1].p;
                    let (dd, g) = self.snap(&d.before, p + delta, 7.0 / k, lines);
                    guides = g;
                    delta += dd;
                    self.outline = d.before.clone();
                    let which = self.picked.clone();
                    self.move_nodes(&which, whole(p + delta) - p);
                    changed = true;
                }
                Hold::Body(c) => {
                    if shift { if delta.x.abs() > delta.y.abs() { delta.y = 0.0 } else { delta.x = 0.0 } }
                    // Its box stops at the font's lines and at points standing still.
                    let bx = d.before[c].bounds();
                    let near = |p: Point| self.snap(&d.before, p + delta, 7.0 / k, lines);
                    let (a, b) = (near(Point::new(bx.x0, bx.y0)), near(Point::new(bx.x1, bx.y1)));
                    let pick = |x: f64, y: f64| if x == 0.0 || (y != 0.0 && y.abs() < x.abs()) { y } else { x };
                    let dd = KVec::new(pick(a.0.x, b.0.x), pick(a.0.y, b.0.y));
                    guides = a.1.into_iter().chain(b.1).collect();
                    let p = d.before[c].nodes[0].p;
                    delta = whole(p + delta + dd) - p;
                    self.outline = d.before.clone();
                    let which = self.picked.clone();
                    self.move_nodes(&which, delta);
                    changed = true;
                }
                Hold::Handle(a, out) => {
                    self.outline = d.before.clone();
                    let start = handle(&d.before, a, out).unwrap_or(d.from);
                    let p = self.node(a);
                    let mut goal = start + delta;
                    // Level and upright handles are what most curves want.
                    let v = goal - p;
                    if shift || v.x.abs().min(v.y.abs()) < 4.0 / k { if v.x.abs() > v.y.abs() { goal.y = p.y } else { goal.x = p.x } }
                    self.pull(&d.before, a, out, whole(goal), alt);
                    changed = true;
                }
                Hold::Side(a, t) => {
                    self.outline = d.before.clone();
                    let e = self.neighbours(a).1;
                    if d.before[a.0].is_line(a.1) {
                        let v = d.before[e.0].nodes[e.1].p - d.before[a.0].nodes[a.1].p;
                        // A level or upright side only moves across itself.
                        if v.x.abs() < 0.5 { delta.y = 0.0 } else if v.y.abs() < 0.5 { delta.x = 0.0 }
                        let p = d.before[a.0].nodes[a.1].p;
                        let (dd, g) = self.snap(&d.before, p + delta, 7.0 / k, lines);
                        if v.x.abs() < 0.5 { delta.x += dd.x } else if v.y.abs() < 0.5 { delta.y += dd.y }
                        guides = g;
                        let which = self.picked.clone();
                        self.move_nodes(&which, whole(p + delta) - p);
                    } else if let Some((h1, h2)) = d.before[a.0].nodes[a.1].out {
                        // The curve follows the finger: each handle takes as much as it weighs there.
                        let t = t.clamp(0.15, 0.85);
                        let (w1, w2) = (3.0 * (1.0 - t).powi(2) * t, 3.0 * (1.0 - t) * t * t);
                        let sum = w1 * w1 + w2 * w2;
                        self.pull(&d.before, a, true, h1 + delta * (w1 / sum), alt);
                        self.pull(&d.before, e, false, h2 + delta * (w2 / sum), alt);
                    }
                    changed = true;
                }
            }
            if ui.input(|i| i.pointer.primary_down()) { self.drag = Some(d); }
            ui.ctx().request_repaint();
        } else { self.drag = None; }

        // Taps.
        if let (true, Some(at)) = (resp.clicked() || resp.double_clicked(), resp.interact_pointer_pos()) {
            resp.request_focus();
            let hit = self.find(at, reach, &to);
            match hit {
                Some(Hold::Node(a)) if resp.double_clicked() && self.end == 1 => { self.picked = [a].into(); changed |= self.toggle_smooth(); }
                Some(Hold::Side(a, t)) if resp.double_clicked() && self.end == 1 => { let n = self.split(a, t); self.picked = [n].into(); changed = true; }
                Some(Hold::Node(a)) => {
                    if shift { if !self.picked.remove(&a) { self.picked.insert(a); } } else { self.picked = [a].into(); }
                }
                Some(Hold::Side(a, _)) if !resp.double_clicked() => { if !shift { self.picked.clear(); } let n = self.neighbours(a).1; self.picked.extend([a, n]); }
                None => {
                    let c = self.inside(from_screen(at, area, centre, k));
                    if !shift { self.picked.clear(); }
                    if let Some(c) = c.filter(|_| self.layer.is_some() || resp.double_clicked()) { self.picked.extend((0..self.outline[c].len()).map(|i| (c, i))); }
                }
                _ => {}
            }
        }
        if resp.drag_started() { resp.request_focus(); }

        // Keys.
        if resp.has_focus() {
            ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, escape: true, ..Default::default() }));
            let (d, del, all, esc) = ui.input_mut(|i| {
                let n = |k| i.num_presses(k) as f64;
                let d = KVec::new(n(Key::ArrowRight) - n(Key::ArrowLeft), n(Key::ArrowUp) - n(Key::ArrowDown)) * if i.modifiers.shift { lines.leap } else { 1.0 };
                (d, i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace), i.consume_key(egui::Modifiers::COMMAND, Key::A), i.key_pressed(Key::Escape))
            });
            if d != KVec::ZERO && self.any_picked() { let which = self.picked.clone(); self.move_nodes(&which, d); changed = true; }
            if del && self.end == 1 { changed |= self.remove(); }
            if all { self.pick_all(); }
            if esc { self.picked.clear(); }
        }
        self.view = self.view.map(|_| (centre, k));

        // Drawing.
        let to = |p: Point| to_screen(p, area, centre, k);
        let p = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
        let quiet = Stroke::new(1.0, b.ink.gamma_multiply(0.16));
        if lines.paper { p.rect_filled(Rect::from_x_y_ranges(to(Point::new(advance.0, 0.0)).x..=to(Point::new(advance.1, 0.0)).x, area.y_range()), 0.0, b.card); }
        for &y in &lines.at { p.hline(area.x_range(), to(Point::new(0.0, y)).y, quiet); }
        // Named from the baseline out; one too near another goes without.
        let mut named: Vec<f32> = vec![];
        let mut order: Vec<(f64, &str)> = lines.at.iter().copied().zip(lines.names.iter().copied()).collect();
        order.sort_by_key(|l| match l.1 { "Baseline" => 0, "x-height" => 1, "Capitals" => 2, _ => 3 });
        for (y, name) in order {
            let at = to(Point::new(0.0, y)).y;
            if named.iter().any(|o| (o - at).abs() < 15.0) { continue; }
            named.push(at);
            p.text(pos2(area.right() - 10.0, at - 2.0), Align2::RIGHT_BOTTOM, format!("{name}  {y:.0}").replace('-', if name == "x-height" { "-" } else { "−" }), medium(11.0), b.quiet);
        }
        for x in [advance.0, advance.1] { p.vline(to(Point::new(x, 0.0)).x, area.y_range(), quiet); }
        let o = to(Point::ZERO) - area.min;
        let page = gutenberg_core::kurbo::Affine::new([k, 0.0, 0.0, -k, o.x as f64, o.y as f64]);
        draw::fill(&p, area, &(page * outline::path(&lines.under)), b.ink.gamma_multiply(0.18));
        draw::fill(&p, area, &(page * outline::path(&self.outline)), if lines.cuts { b.red.gamma_multiply(0.16) } else { b.ink.gamma_multiply(if lines.under.is_empty() { 0.2 } else { 0.07 }) });
        let hover = resp.hover_pos().filter(|_| !touch && self.drag.is_none()).and_then(|h| self.find(h, reach, &to));
        for (c, con) in self.outline.iter().enumerate() {
            for i in 0..con.len() {
                let s = con.seg(i);
                let hot = matches!(hover, Some(Hold::Side(a, _)) if a == (c, i)) || (self.picked.contains(&(c, i)) && self.picked.contains(&(c, (i + 1) % con.len())));
                let pen = Stroke::new(if hot { 2.5 } else { 1.5 }, b.ink);
                if con.is_line(i) { p.line_segment([to(s.p0), to(s.p3)], pen); } else {
                    p.add(egui::epaint::CubicBezierShape::from_points_stroke([to(s.p0), to(s.p1), to(s.p2), to(s.p3)], false, Color32::TRANSPARENT, pen));
                }
            }
        }
        for (g, h) in guides { p.line_segment([to(g), to(h)], Stroke::new(1.0, b.red)); }
        for a in self.shown_handles() {
            let at = self.node(a);
            for out in [false, true] {
                if let Some(h) = self.handle(a, out) {
                    p.line_segment([to(at), to(h)], Stroke::new(1.0, b.red));
                    let hot = hover == Some(Hold::Handle(a, out));
                    p.circle(to(h), if hot { 5.5 } else if touch { 5.5 } else { 4.0 }, b.card, Stroke::new(1.5, b.red));
                }
            }
        }
        let crowded = self.outline.iter().map(|c| c.len()).sum::<usize>() > 60 && k < 0.5;
        for (c, con) in self.outline.iter().enumerate() {
            for i in 0..con.len() {
                let a = (c, i);
                let on = self.picked.contains(&a);
                let r = if on || hover == Some(Hold::Node(a)) { 5.0 } else if crowded { 2.5 } else { 3.5 };
                let (fill, line) = if on { (b.red, b.red) } else { (b.card, b.ink) };
                let at = to(con.nodes[i].p);
                // Round where it is smooth, square at a corner.
                if is_smooth(&self.outline, a) { p.circle(at, r, fill, Stroke::new(1.5, line)); } else { p.rect(Rect::from_center_size(at, Vec2::splat(r * 2.0)), 0.0, fill, Stroke::new(1.5, line), egui::StrokeKind::Middle); }
            }
        }
        if let Some(r) = frame { p.rect(r, 0.0, b.red.gamma_multiply(0.08), Stroke::new(1.0, b.red), egui::StrokeKind::Inside); }
        if let (1, Some(&a)) = (self.picked.len(), self.picked.first()) {
            let n = self.node(a);
            p.text(area.left_bottom() + vec2(14.0, -12.0), Align2::LEFT_BOTTOM, format!("x {:.0}   y {:.0}", n.x - advance.0, n.y).replace('-', "−"), medium(12.0), b.ink);
        }
        cursor(ui, &resp, hover);
        changed
    }

    /// Handles are shown for picked points and the ones beside them, or the letter would be hidden under them.
    fn shown_handles(&self) -> BTreeSet<At> {
        if self.picked.len() > 12 { return self.picked.clone(); }
        self.picked.iter().flat_map(|&a| { let (p, n) = self.neighbours(a); [p, a, n] }).collect()
    }

    fn is_whole(&self, c: usize) -> bool { (0..self.outline[c].len()).all(|i| self.picked.contains(&(c, i))) }

    /// The smallest contour around a place.
    fn inside(&self, p: Point) -> Option<usize> {
        use gutenberg_core::kurbo::Shape;
        (0..self.outline.len()).filter(|&c| self.outline[c].path().winding(p) != 0).min_by(|&a, &b| self.outline[a].area().abs().total_cmp(&self.outline[b].area().abs()))
    }

    fn find(&self, at: Pos2, reach: f32, to: &impl Fn(Point) -> Pos2) -> Option<Hold> {
        let mut best: Option<(f32, Hold)> = None;
        let mut offer = |d: f32, h: Hold| if d < reach && best.is_none_or(|b| d < b.0) { best = Some((d, h)); };
        // A point wins over its own handle where they meet, a handle over the points farther off.
        for (c, o) in self.outline.iter().enumerate() { for (i, n) in o.nodes.iter().enumerate() { offer(to(n.p).distance(at) * 0.9, Hold::Node((c, i))); } }
        for a in self.shown_handles() { for out in [false, true] { if let Some(h) = self.handle(a, out) { offer(to(h).distance(at), Hold::Handle(a, out)); } } }
        if let Some(b) = best { return Some(b.1); }
        let q = |p: Point| { let s = to(p); Point::new(s.x.into(), s.y.into()) };
        let mut near: Option<(f64, Hold)> = None;
        for (c, o) in self.outline.iter().enumerate() {
            for i in 0..o.len() {
                let s = o.seg(i);
                let s = CubicBez::new(q(s.p0), q(s.p1), q(s.p2), q(s.p3));
                let n = s.nearest(Point::new(at.x.into(), at.y.into()), 0.2);
                if n.distance_sq < (reach as f64 * 0.8).powi(2) && near.is_none_or(|b| n.distance_sq < b.0) { near = Some((n.distance_sq, Hold::Side((c, i), n.t))); }
            }
        }
        near.map(|n| n.1)
    }

    /// To the font's lines, and to points standing still.
    fn snap(&self, before: &Outline, p: Point, near: f64, lines: &Lines) -> (KVec, Vec<(Point, Point)>) {
        if !lines.snap { return (KVec::ZERO, vec![]); }
        let still = before.iter().enumerate().flat_map(|(c, o)| o.nodes.iter().enumerate().map(move |(i, n)| ((c, i), n.p))).filter(|(a, _)| !self.picked.contains(a)).map(|(_, p)| p);
        let (mut dx, mut dy): (Option<(f64, Point)>, Option<(f64, Point)>) = (None, None);
        let closer = |old: Option<(f64, Point)>, d: f64| d.abs() < near && old.is_none_or(|o| d.abs() < o.0.abs());
        for s in still {
            if closer(dx, s.x - p.x) { dx = Some((s.x - p.x, s)); }
            if closer(dy, s.y - p.y) { dy = Some((s.y - p.y, s)); }
        }
        for &y in &lines.at { if closer(dy, y - p.y) { dy = Some((y - p.y, Point::new(p.x - 60.0, y))); } }
        let d = KVec::new(dx.map_or(0.0, |d| d.0), dy.map_or(0.0, |d| d.0));
        (d, [dx, dy].into_iter().flatten().map(|(_, s)| (s, p + d)).collect())
    }
}

fn cursor(ui: &Ui, resp: &Response, hover: Option<Hold>) {
    if resp.hovered() {
        ui.ctx().set_cursor_icon(match hover { Some(Hold::Side(..)) => egui::CursorIcon::Grab, Some(_) => egui::CursorIcon::Move, None => egui::CursorIcon::Default });
    }
}

fn handle(o: &Outline, (c, i): At, out: bool) -> Option<Point> {
    let n = o[c].len();
    if out { o[c].nodes[i].out.map(|h| h.0) } else { o[c].nodes[(i + n - 1) % n].out.map(|h| h.1) }
}

fn is_smooth(o: &Outline, (c, i): At) -> bool {
    let n = o[c].len();
    let before = (i + n - 1) % n;
    if o[c].is_line(i) && o[c].is_line(before) { return false; }
    tangent(&o[c].seg(before), true).dot(tangent(&o[c].seg(i), false)) > 0.9985
}

fn whole(p: Point) -> Point { p.round() }
fn to_screen(p: Point, area: Rect, centre: Point, k: f64) -> Pos2 { area.center() + vec2(((p.x - centre.x) * k) as f32, (-(p.y - centre.y) * k) as f32) }
fn from_screen(s: Pos2, area: Rect, centre: Point, k: f64) -> Point { let d = s - pos2(area.center().x, area.center().y); Point::new(centre.x + d.x as f64 / k, centre.y - d.y as f64 / k) }

#[cfg(test)]
mod tests {
    use super::*;
    use gutenberg_core::kurbo::{Circle, Shape};

    fn round() -> Editor {
        let mut e = Editor::new('o', 1, None);
        e.load(outline::from_path(&Circle::new((0.0, 0.0), 100.0).to_path(0.1)));
        e
    }
    fn area(e: &Editor) -> f64 { e.outline.iter().map(|c| c.area()).sum() }

    #[test]
    fn a_point_added_changes_nothing_and_removed_changes_little() {
        let mut e = round();
        let (n, before) = (e.outline[0].len(), area(&e));
        e.picked = [(0, 0)].into();
        assert!(e.add_points());
        assert_eq!(e.outline[0].len(), n + 1);
        assert!((area(&e) - before).abs() < 1e-6);
        assert!(e.remove());
        assert_eq!(e.outline[0].len(), n);
        assert!((area(&e) / before - 1.0).abs() < 0.03, "{}", area(&e) / before);
    }

    #[test]
    fn smooth_points_stay_smooth() {
        let mut e = round();
        let before = e.outline.clone();
        assert!(is_smooth(&before, (0, 1)));
        let h = e.handle((0, 1), true).unwrap();
        e.pull(&before, (0, 1), true, h + KVec::new(20.0, 15.0), false);
        assert!(is_smooth(&e.outline, (0, 1)));
        e.outline = before.clone();
        e.pull(&before, (0, 1), true, h + KVec::new(20.0, 15.0), true);
        assert!(!is_smooth(&e.outline, (0, 1)));
        e.picked = [(0, 1)].into();
        assert!(e.toggle_smooth() && e.all_smooth());
        assert!(e.toggle_smooth() && !e.all_smooth());
    }

    #[test]
    fn sides_turn_into_lines_and_back() {
        let mut e = round();
        e.picked = [(0, 0)].into();
        assert!(e.toggle_curve() && !e.all_curves());
        assert!(e.toggle_curve() && e.all_curves());
    }

    #[test]
    fn turned_over_twice_is_the_same() {
        let mut e = round();
        e.outline[0].nodes[0].p.x += 40.0;
        let (old, before, size) = (e.outline.clone(), outline::path(&e.outline).to_svg(), area(&e));
        assert!(e.flip(true));
        assert_ne!(outline::path(&e.outline).to_svg(), before);
        assert!((area(&e) - size).abs() < 1e-6);
        assert!(e.flip(true));
        assert!(e.outline[0].nodes.iter().zip(&old[0].nodes).all(|(a, b)| a.p.distance(b.p) < 1e-6));
    }

    #[test]
    fn removing_everything_leaves_something() {
        let mut e = round();
        e.picked = (0..e.outline[0].len()).map(|i| (0, i)).collect();
        e.remove();
        assert_eq!(e.outline.len(), 1);
        assert!(e.outline[0].len() >= 2);
    }
}

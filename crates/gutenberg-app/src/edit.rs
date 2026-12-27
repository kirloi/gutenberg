//! Moving points and curves by hand. Everything can be taken hold of directly: a point, a handle,
//! the curve itself, a straight side. What was smooth stays smooth.

use crate::draw;
use crate::theme::{brand, medium};
use gutenberg_core::kurbo::{CubicBez, ParamCurve, ParamCurveNearest, Point, Rect as KRect, Vec2 as KVec};
use gutenberg_core::curve::{self, Hand};
use gutenberg_core::outline::{self, tangent, Bend, Outline};
use gutenberg_core::Mode;
use egui::{pos2, vec2, Align2, Color32, Key, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2};
use std::collections::BTreeSet;

type At = (usize, usize);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hold { Node(At), /// Both handles, drawn out of a point anew.
    Out(At), Handle(At, bool), Side(At, f64), /// A whole contour, taken by its inside.
    Body(usize), /// The box around whole shapes: which side or corner, as -1, 0 or 1 across and up.
    Grip(i8, i8), Turn, Frame, Page }

#[derive(Clone)]
pub enum Ask { /// This layer, or the drawing, instead.
    Only(Option<usize>), /// This one too.
    Also(usize), Several(Vec<usize>), /// This one, and it is already being pulled.
    Take(usize) }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Align { Left, Centre, Right, Top, Middle, Bottom }

/// Everything a button can do to what is picked. In one list, so that any of it can be tried on first.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Do { Corner, Free, Smooth, Even, Auto, Straight, Curved, /// One curve through the points, going on from what is beside them.
    Flow, /// Both handles of a curve with the same pull.
    Balance, Between, Clean, Remove, FlipAcross, FlipDown, TurnLeft, TurnRight, Align(Align), SpaceOut(bool), Soft(f64), Bend(Bend) }

#[derive(Clone)]
struct Drag { hold: Hold, from: Point, screen: Pos2, before: Outline, turned: f64 }

#[derive(Clone)]
pub struct Editor {
    pub ch: char,
    /// 0 Extra Light, 1 Regular, 2 Black. Only the Regular can gain or lose points.
    pub end: usize,
    /// Which layers over the drawing, or none for the drawing itself.
    pub layers: Vec<usize>,
    pub outline: Outline,
    /// The layer each contour is from.
    owner: Vec<usize>,
    /// What else the letter is made of, from the bottom up: to see, to line up with, and to pick instead.
    pub rest: Vec<(Option<usize>, Outline, Mode)>,
    /// What layers in hand cover, where that is more than their points say: lines with a thickness, and grown shapes.
    pub body: Vec<(usize, Outline)>,
    /// How far what is in hand was turned and slanted since it was taken, in degrees.
    pub tilt: [f64; 2],
    boxed: bool,
    /// Whether curves keep their form when a point beside them moves.
    pub keeps: bool,
    /// Another choice of layers than the one there is, made on the page.
    pub ask: Option<Ask>,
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
    /// How dark that is: in a logotype it is the thing itself, and not only a shade.
    pub dark: f32,
    pub cuts: bool,
    /// Whether keys are for the page: not while a window is over it or a path is being drawn.
    pub keys: bool,
    pub snap: bool,
    /// Curves keep their form when a point beside them moves.
    pub keeps: bool,
    /// Pulling a point makes its corner round instead of moving it.
    pub soften: bool,
    /// Whole shapes get a box to stretch and turn them by.
    pub boxes: bool,
    /// What a button would make of the letter.
    pub peek: Option<Outline>,
    /// The letter's own space in white.
    pub paper: bool,
    /// How far an arrow goes with Shift.
    pub leap: f64,
}

impl Editor {
    pub fn new(ch: char, end: usize, layers: Vec<usize>) -> Editor { Editor { ch, end, layers, outline: vec![], owner: vec![], rest: vec![], body: vec![], tilt: [0.0; 2], boxed: false, keeps: true, ask: None, picked: BTreeSet::new(), drag: None, view: None } }
    /// The same place on the page, for another layer or weight of the letter.
    pub fn see_as(mut self, other: Option<Editor>) -> Editor { self.view = other.filter(|o| o.ch == self.ch).and_then(|o| o.view); self }

    /// Where a place on the screen is on the page.
    pub fn at(&self, s: Pos2, area: Rect) -> Point { let (c, k) = self.view.unwrap_or((Point::new(300.0, 350.0), 0.4)); from_screen(s, area, c, k) }
    pub fn shown(&self, p: Point, area: Rect) -> Pos2 { let (c, k) = self.view.unwrap_or((Point::new(300.0, 350.0), 0.4)); to_screen(p, area, c, k) }

    pub fn pick_all(&mut self) { self.picked = self.outline.iter().enumerate().flat_map(|(c, o)| (0..o.len()).map(move |i| (c, i))).collect(); }

    /// The box around what is picked, or around everything.
    pub fn frame(&self) -> Option<KRect> {
        let whole = !self.any_picked() || self.outline.iter().enumerate().all(|(c, o)| (0..o.len()).all(|i| self.picked.contains(&(c, i))));
        if whole { return outline::bounds(&self.outline); }
        let mut p = self.picked.iter().map(|&a| self.node(a));
        let first = p.next()?;
        Some(p.fold(KRect::from_points(first, first), |r, q| r.union_pt(q)))
    }

    /// Moves and stretches the same into another box.
    pub fn set_frame(&mut self, from: KRect, to: KRect) {
        // Only moved, it goes like a point that is pulled.
        if (from.width() - to.width()).abs().max((from.height() - to.height()).abs()) < 1e-9 && self.any_picked() { let which = self.picked.clone(); return self.move_nodes(&which, to.origin() - from.origin()); }
        let k = |a: f64, b: f64| if a.abs() < 1e-6 { 1.0 } else { b / a };
        let (kx, ky) = (k(from.width(), to.width()), k(from.height(), to.height()));
        self.change(|p| Point::new(to.x0 + (p.x - from.x0) * kx, to.y0 + (p.y - from.y0) * ky));
    }

    /// Puts what is picked, or everything when nothing is, somewhere else, handles and all.
    fn change(&mut self, f: impl Fn(Point) -> Point) {
        let all = !self.any_picked();
        let which: Vec<At> = self.outline.iter().enumerate().flat_map(|(c, o)| (0..o.len()).map(move |i| (c, i))).filter(|a| all || self.picked.contains(a)).collect();
        let old = self.outline.clone();
        for &a in &which { for out in [false, true] { if let Some(h) = handle(&old, a, out) { self.set_handle(a, out, f(h)); } } self.outline[a.0].nodes[a.1].p = f(old[a.0].nodes[a.1].p); }
        // A curve all inside goes along as it is; one half inside is worked out again.
        let edge: Vec<At> = which.iter().flat_map(|&a| { let (p, n) = self.neighbours(a); [p, a, n] }).filter(|&a| { let (p, n) = self.neighbours(a); ![p, a, n].iter().all(|k| all || self.picked.contains(k)) }).collect();
        self.relax(edge);
    }

    fn relax(&mut self, which: impl IntoIterator<Item = At>) { for (c, i) in which { self.outline[c].relax([i]); } }

    /// Turns or slants, in degrees: about the middle, and from the baseline up.
    pub fn turn(&mut self, by: f64) { if let Some(b) = self.frame() { let a = gutenberg_core::kurbo::Affine::rotate_about(by.to_radians(), b.center()); self.change(|p| a * p); } }
    pub fn slant(&mut self, by: f64) { let t = by.to_radians().tan(); self.change(|p| Point::new(p.x + p.y * t, p.y)); }

    /// The box around whole shapes, with none of anything picked in part.
    fn whole_box(&self) -> Option<KRect> {
        if !self.boxed || !self.any_picked() || self.end != 1 { return None; }
        let which: BTreeSet<usize> = self.picked.iter().map(|a| a.0).collect();
        which.iter().all(|&c| self.is_whole(c)).then(|| outline::bounds(&which.iter().map(|&c| self.outline[c].clone()).collect::<Outline>()))?
    }
    /// Where the box is taken hold of, a little outside it, so that points stay in reach.
    fn grips(&self, to: &impl Fn(Point) -> Pos2) -> Vec<(Hold, Pos2)> {
        let Some(b) = self.whole_box() else { return vec![] };
        let r = Rect::from_two_pos(to(Point::new(b.x0, b.y0)), to(Point::new(b.x1, b.y1))).expand(GRIP);
        let mut all = vec![(Hold::Turn, r.center_top() - vec2(0.0, 20.0))];
        for x in [-1i8, 0, 1] { for y in [-1i8, 0, 1] { if (x, y) != (0, 0) {
            // A line has no width to pull at.
            if (x != 0 && b.width() < 1.0) || (y != 0 && b.height() < 1.0) { continue; }
            all.push((Hold::Grip(x, y), pos2(r.center().x + x as f32 * r.width() / 2.0, r.center().y - y as f32 * r.height() / 2.0)));
        } } }
        all
    }

    /// The corners a roundness goes to: the picked ones, or all there are.
    fn sharp(&self) -> Vec<At> {
        let every = self.outline.iter().enumerate().flat_map(|(c, o)| (0..o.len()).map(move |i| (c, i)));
        every.filter(|a| (!self.any_picked() || self.picked.contains(a)) && self.can_soften(*a)).collect()
    }
    fn can_soften(&self, a: At) -> bool { let o = &self.outline[a.0]; !(o.open && (a.1 == 0 || a.1 + 1 == o.len())) && (o.nodes[a.1].soft > 0.0 || !is_smooth(&self.outline, a)) }
    pub fn corners(&self) -> usize { self.sharp().len() }
    pub fn soft(&self) -> f64 { self.sharp().iter().map(|a| self.outline[a.0].nodes[a.1].soft).fold(0.0, f64::max) }
    pub fn bend(&self) -> Bend { self.sharp().iter().map(|a| self.outline[a.0].nodes[a.1]).find(|n| n.soft > 0.0).map_or(Bend::Round, |n| n.bend) }

    /// Does one of the things a button is for. `top` and `space` are what a single shape lines up with.
    pub fn act(&mut self, d: Do, top: f64, space: (f64, f64)) -> bool {
        match d {
            Do::Corner | Do::Free | Do::Smooth | Do::Even | Do::Auto => {
                if matches!(d, Do::Smooth | Do::Even | Do::Auto) { self.bend_corners(); }
                for a in self.picked.clone() { self.make(a, d); } if d == Do::Auto { self.relax(self.picked.clone()); }
                self.any_picked()
            }
            Do::Flow => self.make_flow(),
            Do::Balance => self.balance(),
            Do::Straight | Do::Curved => self.set_curve(d == Do::Curved),
            Do::Between => self.add_points(),
            Do::Clean => self.clean(),
            Do::Remove => self.remove(),
            Do::FlipAcross | Do::FlipDown => self.flip(d == Do::FlipAcross),
            Do::TurnLeft | Do::TurnRight => { self.turn(if d == Do::TurnLeft { 90.0 } else { -90.0 }); true }
            Do::Align(how) => self.align(how, top, space),
            Do::SpaceOut(across) => self.space_out(across),
            Do::Soft(v) => { let bend = self.bend(); let all = self.sharp(); for a in &all { let n = &mut self.outline[a.0].nodes[a.1]; n.soft = v; n.bend = bend; } !all.is_empty() }
            Do::Bend(bend) => { let all = self.sharp(); let soft = self.soft(); for a in &all { let n = &mut self.outline[a.0].nodes[a.1]; n.bend = bend; if soft <= 0.0 { n.soft = 40.0; } } !all.is_empty() }
        }
    }

    /// No points where none are needed, and one wherever a curve turns.
    fn clean(&mut self) -> bool {
        let before = self.outline.clone();
        let mut any = false;
        for c in 0..self.outline.len() {
            // Corners would lose their place, and an open line isn't an edge.
            if self.outline[c].open || self.outline[c].nodes.iter().any(|n| n.soft > 0.0) { continue; }
            let around = before[c].area() > 0.0;
            if let Some(new) = outline::tidy(&before[c..=c], 700.0).pop() { self.outline[c] = if (new.area() > 0.0) == around { new } else { new.reversed() }; any |= self.outline[c] != before[c]; }
        }
        if any { self.picked.clear(); }
        any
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

    /// What each layer has come to. One with nothing left is there too, empty.
    pub fn parts(&self) -> Vec<(usize, Outline)> {
        self.layers.iter().map(|&l| (l, self.outline.iter().zip(&self.owner).filter(|k| *k.1 == l).map(|k| k.0.clone()).collect())).collect()
    }

    /// What moves as one: all of a layer, or a contour of the drawing.
    fn together(&self, c: usize) -> Vec<usize> {
        if self.layers.is_empty() { vec![c] } else { (0..self.outline.len()).filter(|&k| self.owner[k] == self.owner[c]).collect() }
    }
    fn nodes_of(&self, contours: &[usize]) -> Vec<At> { contours.iter().flat_map(|&c| (0..self.outline[c].len()).map(move |i| (c, i))).collect() }

    /// The things picked, each with its box: whole shapes, and points of shapes that aren't picked whole.
    fn units(&self) -> Vec<(BTreeSet<At>, KRect)> {
        let mut all = vec![];
        let mut seen = BTreeSet::new();
        for c in 0..self.outline.len() {
            if !seen.insert(c) { continue; }
            let group = self.together(c);
            seen.extend(group.iter().copied());
            if group.iter().all(|&c| self.is_whole(c)) {
                let o: Outline = group.iter().map(|&c| self.outline[c].clone()).collect();
                if let Some(b) = outline::bounds(&o) { all.push((self.nodes_of(&group).into_iter().collect(), b)); }
            } else {
                all.extend(self.nodes_of(&group).into_iter().filter(|a| self.picked.contains(a)).map(|a| { let p = self.node(a); (BTreeSet::from([a]), KRect::from_points(p, p)) }));
            }
        }
        all
    }
    pub fn things(&self) -> usize { self.units().len() }

    /// Several line up with each other. One point goes by the shape it is of. One shape alone goes by the rest of the letter from side to side, or by its
    /// own space when there is none, and by the baseline and `top` up and down.
    pub fn align(&mut self, how: Align, top: f64, space: (f64, f64)) -> bool {
        let units = self.units();
        let to = match &units[..] {
            [] => return false,
            [(one, _)] if one.len() == 1 => self.outline[one.first().unwrap().0].bounds(),
            [_] => {
                let others: Outline = self.rest.iter().filter(|r| r.2 != Mode::Guide).flat_map(|r| r.1.clone()).chain(self.outline.iter().enumerate().filter(|(c, k)| !(0..k.len()).any(|i| self.picked.contains(&(*c, i)))).map(|k| k.1.clone())).collect();
                let (x0, x1) = outline::bounds(&others).map_or(space, |b| (b.x0, b.x1));
                KRect::new(x0, 0.0, x1, top)
            }
            all => all.iter().map(|u| u.1).reduce(|a, b| a.union(b)).unwrap(),
        };
        for (which, b) in units {
            let d = match how {
                Align::Left => KVec::new(to.x0 - b.x0, 0.0), Align::Centre => KVec::new(to.center().x - b.center().x, 0.0), Align::Right => KVec::new(to.x1 - b.x1, 0.0),
                Align::Top => KVec::new(0.0, to.y1 - b.y1), Align::Middle => KVec::new(0.0, to.center().y - b.center().y), Align::Bottom => KVec::new(0.0, to.y0 - b.y0),
            };
            self.move_nodes(&which, d);
        }
        true
    }

    /// As much room between each and the next, the outer two staying where they are.
    pub fn space_out(&mut self, across: bool) -> bool {
        let side = |b: &KRect| if across { (b.x0, b.x1) } else { (b.y0, b.y1) };
        let mut units = self.units();
        if units.len() < 3 { return false; }
        units.sort_by(|a, b| { let (a, b) = (side(&a.1), side(&b.1)); (a.0 + a.1).total_cmp(&(b.0 + b.1)) });
        let (from, to) = (side(&units[0].1).0, side(&units[units.len() - 1].1).1);
        let filled: f64 = units.iter().map(|u| side(&u.1).1 - side(&u.1).0).sum();
        let gap = (to - from - filled) / (units.len() - 1) as f64;
        let mut at = from;
        for (which, b) in units {
            let (a, z) = side(&b);
            self.move_nodes(&which, if across { KVec::new(at - a, 0.0) } else { KVec::new(0.0, at - a) });
            at += z - a + gap;
        }
        true
    }

    /// The outline as it is now, and the layer each contour is from, unless a hand is on it.
    pub fn load(&mut self, o: Outline, owner: Vec<usize>) {
        if self.drag.is_some() { return; }
        self.owner = owner;
        self.picked.retain(|&(c, i)| o.get(c).is_some_and(|c| i < c.len()));
        self.outline = o;
    }

    fn neighbours(&self, (c, i): At) -> (At, At) { let n = self.outline[c].len(); ((c, (i + n - 1) % n), (c, (i + 1) % n)) }

    // What the buttons do. Each says whether anything changed.

    pub fn all_smooth(&self) -> bool { self.any_picked() && self.picked.iter().all(|&a| is_smooth(&self.outline, a)) }
    /// What kind of point the picked ones are, when they are all the same.
    pub fn kind(&self) -> Option<Do> {
        let mut all = self.picked.iter().map(|&a| match self.outline[a.0].nodes[a.1].hand { Hand::Free => Do::Free, Hand::Even => Do::Even, Hand::Auto => Do::Auto, Hand::Drawn => if is_smooth(&self.outline, a) { Do::Smooth } else { Do::Corner } });
        let first = all.next()?;
        all.all(|k| k == first).then_some(first)
    }
    pub fn all_lines(&self) -> bool { let s = self.sides(); !s.is_empty() && s.iter().all(|&(c, i)| self.outline[c].is_line(i)) }
    pub fn all_curves(&self) -> bool { let s = self.sides(); !s.is_empty() && s.iter().all(|&(c, i)| self.outline[c].nodes[i].out.is_some()) }

    /// The sides between picked points; with a single point, the one after it.
    fn sides(&self) -> Vec<At> {
        let between: Vec<At> = self.picked.iter().copied().filter(|&a| self.picked.contains(&self.neighbours(a).1)).collect();
        let mut all: Vec<At> = if between.is_empty() { self.picked.iter().copied().collect() } else { between };
        all.retain(|a| a.1 < self.outline[a.0].sides());
        all
    }

    fn at_end(&self, a: At) -> bool { self.outline[a.0].open && (a.1 == 0 || a.1 + 1 == self.outline[a.0].len()) }

    /// Between two straight sides there is nothing to be smooth with yet, so both become curves. All at once, or it
    /// would depend on which of several points comes first.
    fn bend_corners(&mut self) {
        let was = self.outline.clone();
        for (c, i) in self.picked.clone() {
            if self.at_end((c, i)) { continue; }
            let before = (i + was[c].len() - 1) % was[c].len();
            if !was[c].is_line(i) || !was[c].is_line(before) { continue; }
            for k in [before, i] { let s = was[c].seg(k); self.outline[c].nodes[k].out = Some((s.p1, s.p2)); }
        }
    }

    fn make(&mut self, a: At, kind: Do) {
        let hand = match kind { Do::Free => Hand::Free, Do::Even => Hand::Even, Do::Auto => Hand::Auto, _ => Hand::Drawn };
        match kind { Do::Free => {} Do::Corner => self.make_corner(a), _ => self.make_smooth(a) }
        self.outline[a.0].nodes[a.1].hand = hand;
        if kind == Do::Even { if let (Some(h), Some(g)) = (self.handle(a, false), self.handle(a, true)) {
            let p = self.node(a);
            let long = (p.distance(h) + p.distance(g)) / 2.0;
            for (out, h) in [(false, h), (true, g)] { if p.distance(h) > 1e-3 { self.set_handle(a, out, p + (h - p).normalize() * long); } }
        } }
    }

    /// One curve through the picked points. What is beside the first and the last stays, and the curve goes on from it.
    fn make_flow(&mut self) -> bool {
        if self.picked.len() == 1 { return self.act(Do::Auto, 0.0, (0.0, 0.0)); }
        let sides: BTreeSet<At> = self.sides().into_iter().filter(|&a| self.picked.contains(&self.neighbours(a).1)).collect();
        if sides.is_empty() { return false; }
        for &(c, i) in &sides { let e = self.node(self.neighbours((c, i)).1); let n = &mut self.outline[c].nodes[i]; n.out = n.out.or(Some((n.p.lerp(e, 1.0 / 3.0), n.p.lerp(e, 2.0 / 3.0)))); }
        let ends: BTreeSet<At> = sides.iter().flat_map(|&a| [a, self.neighbours(a).1]).collect();
        // First the ways they go at the two ends, then the lengths, which go by both.
        for &a in &ends {
            let (before, after) = (self.neighbours(a).0, a);
            let (inn, out) = (sides.contains(&before), sides.contains(&after));
            let own = inn == out || self.at_end(a);
            let n = &mut self.outline[a.0].nodes[a.1];
            (n.soft, n.hand) = (0.0, if own { Hand::Auto } else { Hand::Drawn });
            if own { continue; }
            let p = self.node(a);
            let way = if out { tangent(&self.outline[a.0].seg(before.1), true) } else { -tangent(&self.outline[a.0].seg(a.1), false) };
            let long = self.handle(a, out).map_or(1.0, |h| p.distance(h)).max(1.0);
            self.set_handle(a, out, p + way * long);
        }
        for &(c, i) in &sides {
            let s = self.outline[c].seg(i);
            self.outline[c].nodes[i].out = Some(curve::flow(s.p0, tangent(&s, false), s.p3, tangent(&s, true)));
        }
        self.relax(ends);
        // The outer ends again, now that the ways of the points between them are known.
        for &(c, i) in &sides {
            let s = self.outline[c].seg(i);
            self.outline[c].nodes[i].out = Some(curve::flow(s.p0, tangent(&s, false), s.p3, tangent(&s, true)));
        }
        true
    }

    /// Of the curves between the picked points, or on both sides of a point that is picked alone.
    fn balance(&mut self) -> bool {
        let mut sides: BTreeSet<At> = self.sides().into_iter().collect();
        if !sides.iter().any(|&a| self.picked.contains(&self.neighbours(a).1)) { sides.extend(self.picked.iter().map(|&a| self.neighbours(a).0).filter(|a| a.1 < self.outline[a.0].sides())); }
        sides.retain(|a| self.outline[a.0].nodes[a.1].out.is_some());
        for &(c, i) in &sides {
            let new = curve::balance(&self.outline[c].seg(i));
            let next = self.neighbours((c, i)).1.1;
            let nodes = &mut self.outline[c].nodes;
            if nodes[i].out == Some(new) { continue; }
            nodes[i].out = Some(new);
            // They are no longer as long as the ones across, nor where they were worked out to be.
            for k in [i, next] { if nodes[k].hand != Hand::Free { nodes[k].hand = Hand::Drawn; } }
        }
        !sides.is_empty()
    }

    fn make_smooth(&mut self, a: At) {
        // The end of a line has nothing to go on into, and what is smooth has no corner.
        if self.at_end(a) { return; }
        self.outline[a.0].nodes[a.1].soft = 0.0;
        let (prev, next) = self.neighbours(a);
        let p = self.node(a);
        let (q, r) = (self.node(prev), self.node(next));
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
        if self.at_end(a) { return; }
        let (prev, next) = self.neighbours(a);
        let p = self.node(a);
        let (q, r) = (self.node(prev), self.node(next));
        if let Some(h) = self.handle(a, false) { let l = (p - h).hypot(); self.set_handle(a, false, p + (q - p).normalize() * l.min((q - p).hypot() * 0.5)); }
        if let Some(h) = self.handle(a, true) { let l = (h - p).hypot(); self.set_handle(a, true, p + (r - p).normalize() * l.min((r - p).hypot() * 0.5)); }
    }

    fn set_curve(&mut self, curve: bool) -> bool {
        let sides = self.sides();
        for &(c, i) in &sides {
            let e = self.node(self.neighbours((c, i)).1);
            let n = &mut self.outline[c].nodes[i];
            n.out = if !curve { None } else { n.out.or(Some((n.p.lerp(e, 1.0 / 3.0), n.p.lerp(e, 2.0 / 3.0)))) };
        }
        for &a in &sides { let b = self.neighbours(a).1; self.relax([a, b]); }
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
        if line { nodes.insert(i + 1, outline::Node::new(s.p0.lerp(s.p3, t), None)); } else {
            let (a, b) = (s.subsegment(0.0..t), s.subsegment(t..1.0));
            nodes[i].out = Some((a.p1, a.p2));
            nodes.insert(i + 1, outline::Node::new(b.p0, Some((b.p1, b.p2))));
            // The curve stays what it was, so the handles beside it are now what they are and not what they were worked out to be.
            let n = nodes.len();
            for k in [i, (i + 2) % n] { if nodes[k].hand != Hand::Free { nodes[k].hand = Hand::Drawn; } }
        }
        (c, i + 1)
    }

    pub fn remove(&mut self) -> bool {
        let any = self.any_picked();
        let picked = std::mem::take(&mut self.picked);
        // Downwards, so that what is still to come keeps its place.
        for c in (0..self.outline.len()).rev() {
            let gone = picked.iter().filter(|a| a.0 == c).count();
            if gone == 0 { continue; }
            let left = self.outline[c].len() - gone;
            for a in picked.iter().rev().filter(|a| a.0 == c && left > 0) { self.remove_point(*a); }
            // Two points hold a shape only with a curve between them.
            let k = &self.outline[c];
            if left < 2 || (left == 2 && !k.open && k.is_line(0) && k.is_line(1)) { self.outline.remove(c); self.owner.remove(c); }
        }
        any
    }

    fn remove_point(&mut self, (c, i): At) {
        let n = self.outline[c].len();
        let prev = (i + n - 1) % n;
        // An end takes its side with it.
        if self.at_end((c, i)) { if i > 0 { self.outline[c].nodes[prev].out = None; } self.outline[c].nodes.remove(i); return; }
        let (a, b) = (self.outline[c].seg(prev), self.outline[c].seg(i));
        if !(self.outline[c].is_line(prev) && self.outline[c].is_line(i)) {
            // The two outer handles reach over what the two pieces covered.
            let (la, lb) = ((a.p3 - a.p0).hypot().max(1e-6), (b.p3 - b.p0).hypot().max(1e-6));
            self.outline[c].nodes[prev].out = Some((a.p0 + (a.p1 - a.p0) * ((la + lb) / la), b.p3 + (b.p2 - b.p3) * ((la + lb) / lb)));
        }
        self.outline[c].nodes.remove(i);
        let i = if prev > i { prev - 1 } else { prev };
        let next = self.neighbours((c, i)).1;
        for (c, k) in [(c, i), next] { let n = &mut self.outline[c].nodes[k]; if n.hand == Hand::Even { n.hand = Hand::Drawn; } }
        self.relax([(c, i), next]);
    }

    fn node(&self, (c, i): At) -> Point { self.outline[c].nodes[i].p }

    fn handle(&self, a: At, out: bool) -> Option<Point> { handle(&self.outline, a, out) }

    fn set_handle(&mut self, a: At, out: bool, to: Point) {
        let at = if out { a } else { self.neighbours(a).0 };
        if let Some(h) = &mut self.outline[at.0].nodes[at.1].out { if out { h.0 = to } else { h.1 = to } }
    }

    /// Moves a handle, and what goes together with it at that point. Beside a straight side it can only slide.
    fn pull(&mut self, before: &Outline, a: At, out: bool, to: Point, free: bool) {
        let p = self.node(a);
        let mut to = to;
        let hand = before[a.0].nodes[a.1].hand;
        // Broken once it stays so. What was worked out is from now on what it was pulled to.
        if free { self.outline[a.0].nodes[a.1].hand = Hand::Free; } else if hand == Hand::Auto { self.outline[a.0].nodes[a.1].hand = Hand::Drawn; }
        if !free && hand != Hand::Free && (hand == Hand::Even || is_smooth(before, a)) {
            match handle(before, a, !out) {
                Some(other) => {
                    let d = p - to;
                    let long = if hand == Hand::Even { d.hypot() } else { (other - before[a.0].nodes[a.1].p).hypot() };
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
        // The curve is another one now, also for a point at its far end that goes by it.
        let (q, r) = self.neighbours(a);
        self.relax([q, r]);
    }

    /// How long the handles of a point are and which way they go, in degrees. Only of one that is picked alone.
    pub fn arms(&self) -> Option<[Option<(f64, f64)>; 2]> {
        let (1, Some(&a)) = (self.picked.len(), self.picked.first()) else { return None };
        let p = self.node(a);
        Some([false, true].map(|out| self.handle(a, out).map(|h| { let v = h - p; (v.hypot(), if v.hypot() < 1e-3 { 0.0 } else { v.y.atan2(v.x).to_degrees() }) })))
    }
    pub fn set_arm(&mut self, out: bool, long: f64, way: f64) {
        let Some(&a) = self.picked.first() else { return };
        let before = self.outline.clone();
        let t = way.to_radians();
        self.pull(&before, a, out, self.node(a) + KVec::new(t.cos(), t.sin()) * long.max(0.0), false);
    }

    /// Draws both handles out of a point, to `v` and as far the other way.
    fn draw_out(&mut self, a: At, v: KVec) {
        let (q, r) = self.neighbours(a);
        let c = &mut self.outline[a.0];
        for (i, e) in [(q.1, a.1), (a.1, r.1)] { if i < c.sides() { let e = c.nodes[e].p; let n = &mut c.nodes[i]; n.out = n.out.or(Some((n.p.lerp(e, 1.0 / 3.0), n.p.lerp(e, 2.0 / 3.0)))); } }
        let n = &mut c.nodes[a.1];
        (n.soft, n.hand) = (0.0, Hand::Drawn);
        let p = n.p;
        // The one pulled is the one on that side, or the curve would cross itself.
        let on = if c.open && a.1 == 0 { r.1 } else { q.1 };
        let along = if c.open && a.1 == 0 { c.nodes[on].p - p } else if c.open && a.1 + 1 == c.len() { p - c.nodes[on].p } else { c.nodes[r.1].p - c.nodes[q.1].p };
        let v = if along.dot(v) < 0.0 { -v } else { v };
        self.set_handle(a, true, p + v);
        self.set_handle(a, false, p - v);
        self.relax([q, r]);
    }

    fn move_nodes(&mut self, which: &BTreeSet<At>, d: KVec) {
        let hit: BTreeSet<usize> = which.iter().map(|a| a.0).collect();
        let was: Vec<(usize, outline::Contour)> = hit.into_iter().map(|c| (c, self.outline[c].clone())).collect();
        for &a in which {
            // Its handles go with it.
            for out in [false, true] { if let Some(h) = self.handle(a, out) { self.set_handle(a, out, h + d); } }
            self.outline[a.0].nodes[a.1].p += d;
        }
        for (c, was) in was {
            let n = was.len();
            let moved = |i: usize| which.contains(&(c, i));
            // All of it moved is nothing to work out.
            if (0..n).all(moved) { continue; }
            if self.keeps { self.outline[c].follow(&was); }
            self.outline[c].relax((0..n).filter(|&i| { let m = [moved((i + n - 1) % n), moved(i), moved((i + 1) % n)]; m.contains(&true) && m.contains(&false) }));
        }
    }

    /// The canvas. Says whether the outline changed.
    pub fn show(&mut self, ui: &mut Ui, area: Rect, lines: &Lines, advance: (f64, f64)) -> bool {
        let b = brand(ui);
        self.boxed = lines.boxes;
        self.keeps = lines.keeps;
        let resp = ui.interact(area, egui::Id::unique("points"), Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("The points of {}", gutenberg_core::names::label(self.ch))));
        if self.view.is_none() {
            if let Some(bx) = outline::bounds(&self.outline).into_iter().chain(outline::bounds(&lines.under)).reduce(|a, b| a.union(b)).or(Some(KRect::new(0.0, 0.0, 560.0, 700.0))) {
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
                let p = from_screen(at, area, centre, k);
                let near = self.find(at, reach, &to);
                // A layer over the one in hand is taken straight away, without a click first.
                if let (None, Some(Some(l)), false) = (near, self.over(p, reach as f64 / k), touch) { self.ask = Some(Ask::Take(l)); return false; }
                let body = || self.inside(p).filter(|&c| !self.layers.is_empty() || self.is_whole(c)).map(Hold::Body);
                // The ends can't gain curves, so there a point only moves.
                let near = match near { Some(Hold::Node(a)) if alt && !lines.soften && self.end == 1 => Some(Hold::Out(a)), n => n };
                let hold = near.or_else(body).unwrap_or(if touch { Hold::Page } else { Hold::Frame });
                match hold {
                    // A whole shape in hand is every corner of it. Pulling one means that one, and Shift all of them.
                    Hold::Node(a) if lines.soften && !shift && self.is_whole(a.0) => self.picked = [a].into(),
                    Hold::Node(a) if !self.picked.contains(&a) => { if !shift { self.picked.clear(); } self.picked.insert(a); }
                    Hold::Out(a) => self.picked = [a].into(),
                    Hold::Side(a, _) if !(self.picked.contains(&a) && self.picked.contains(&self.neighbours(a).1)) => {
                        if !shift { self.picked.clear(); }
                        let n = self.neighbours(a).1;
                        self.picked.extend([a, n]);
                    }
                    Hold::Body(c) if !self.is_whole(c) => { if !shift { self.picked.clear(); } let all = self.nodes_of(&self.together(c)); self.picked.extend(all); }
                    Hold::Frame if !shift => self.picked.clear(),
                    _ => {}
                }
                self.drag = Some(Drag { hold, from: from_screen(at, area, centre, k), screen: at, before: self.outline.clone(), turned: self.tilt[0] });
            }
        }
        let mut guides: Vec<(Point, Point)> = vec![];
        let mut frame = None;
        let mut said = None;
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
                Hold::Node(a) if lines.soften => {
                    self.outline = d.before.clone();
                    if self.can_soften(a) {
                        let v = from_screen(now, area, centre, k).distance(d.before[a.0].nodes[a.1].p);
                        let v = if v * k < 5.0 { 0.0 } else { v.round() };
                        self.act(Do::Soft(v), 0.0, (0.0, 0.0));
                        said = Some(format!("{v:.0}"));
                        changed = true;
                    }
                }
                Hold::Grip(x, y) => {
                    self.outline = d.before.clone();
                    if let Some(f) = self.whole_box() {
                        let (x, y) = (x as f64, y as f64);
                        let corner = |b: &KRect| Point::new(if x < 0.0 { b.x0 } else { b.x1 }, if y < 0.0 { b.y0 } else { b.y1 });
                        let (dd, g) = self.snap(&d.before, corner(&f) + delta, 7.0 / k, lines);
                        let (dx, dy) = (if x == 0.0 { 0.0 } else { delta.x + dd.x }, if y == 0.0 { 0.0 } else { delta.y + dd.y });
                        guides = g.into_iter().filter(|(a, b)| (x != 0.0 && a.x == b.x) || (y != 0.0 && a.y == b.y)).collect();
                        let (mut w, mut h) = ((f.width() + dx * x).max(1.0), (f.height() + dy * y).max(1.0));
                        if alt { (w, h) = ((f.width() + dx * x * 2.0).max(1.0), (f.height() + dy * y * 2.0).max(1.0)); }
                        // Shift keeps its proportions.
                        if shift && f.width() > 1.0 && f.height() > 1.0 { let m = if y == 0.0 { w / f.width() } else if x == 0.0 { h / f.height() } else { (w / f.width()).max(h / f.height()) }; (w, h) = (f.width() * m, f.height() * m); }
                        if f.width() < 1.0 { w = f.width(); }
                        if f.height() < 1.0 { h = f.height(); }
                        let x0 = if alt || x == 0.0 { f.center().x - w / 2.0 } else if x > 0.0 { f.x0 } else { f.x1 - w };
                        let y0 = if alt || y == 0.0 { f.center().y - h / 2.0 } else if y > 0.0 { f.y0 } else { f.y1 - h };
                        self.set_frame(f, KRect::new(x0, y0, x0 + w, y0 + h));
                        said = Some(format!("{w:.0} × {h:.0}"));
                        changed = true;
                    }
                }
                Hold::Turn => {
                    self.outline = d.before.clone();
                    if let Some(f) = self.whole_box() {
                        let from = |p: Point| { let v = p - f.center(); v.y.atan2(v.x) };
                        let mut by = (from(from_screen(now, area, centre, k)) - from(d.from)).to_degrees();
                        by = if shift { (by / 45.0).round() * 45.0 } else { by.round() };
                        self.turn(by);
                        let by = (by + 540.0).rem_euclid(360.0) - 180.0;
                        self.tilt[0] = d.turned + by;
                        said = Some(format!("{by:.0}°").replace('-', "−"));
                        changed = true;
                    }
                }
                Hold::Node(a) => {
                    let way = shift.then(|| eight(delta));
                    if let Some(w) = way { delta = w; }
                    let p = d.before[a.0].nodes[a.1].p;
                    let (mut dd, mut g) = self.snap(&d.before, p + delta, 7.0 / k, lines);
                    // Held to a direction, it stops only at what lies on it.
                    if let Some(w) = way { if w.x != 0.0 && w.y != 0.0 { dd = KVec::ZERO; g.clear(); } else if w.x == 0.0 { dd.x = 0.0; } else { dd.y = 0.0; } }
                    guides = g;
                    delta += dd;
                    self.outline = d.before.clone();
                    let which = self.picked.clone();
                    self.move_nodes(&which, whole(p + delta) - p);
                    changed = true;
                }
                Hold::Body(c) => {
                    let way = shift.then(|| eight(delta));
                    if let Some(w) = way { delta = w; }
                    // Its box stops at the font's lines and at points standing still.
                    let bx = outline::bounds(&self.together(c).iter().map(|&c| d.before[c].clone()).collect::<Outline>()).unwrap_or_default();
                    let near = |p: Point| self.snap(&d.before, p + delta, 7.0 / k, lines);
                    let all = [Point::new(bx.x0, bx.y0), Point::new(bx.x1, bx.y1), bx.center()].map(near);
                    let least = |f: fn(&KVec) -> f64| all.iter().map(|a| f(&a.0)).filter(|v| *v != 0.0).min_by(|a, b| a.abs().total_cmp(&b.abs())).unwrap_or(0.0);
                    let mut dd = KVec::new(least(|v| v.x), least(|v| v.y));
                    if let Some(w) = way { if w.x != 0.0 && w.y != 0.0 { dd = KVec::ZERO; } else if w.x == 0.0 { dd.x = 0.0; } else { dd.y = 0.0; } }
                    guides = all.into_iter().filter(|a| (dd.x != 0.0 && a.0.x == dd.x) || (dd.y != 0.0 && a.0.y == dd.y)).flat_map(|a| a.1).collect();
                    let p = d.before[c].nodes[0].p;
                    delta = whole(p + delta + dd) - p;
                    self.outline = d.before.clone();
                    let which = self.picked.clone();
                    self.move_nodes(&which, delta);
                    changed = true;
                }
                Hold::Handle(..) | Hold::Out(_) => {
                    self.outline = d.before.clone();
                    let (a, start) = match d.hold { Hold::Handle(a, out) => (a, handle(&d.before, a, out).unwrap_or(d.from)), Hold::Out(a) => (a, d.before[a.0].nodes[a.1].p), _ => unreachable!() };
                    let p = self.node(a);
                    let mut goal = start + delta;
                    // Level and upright handles are what most curves want. One let go on its point is put away in it.
                    let v = goal - p;
                    if v.hypot() < 5.0 / k { goal = p; } else if shift { goal = p + eight(v); } else if v.x.abs().min(v.y.abs()) < 4.0 / k { if v.x.abs() > v.y.abs() { goal.y = p.y } else { goal.x = p.x } }
                    let goal = whole(goal);
                    if let Hold::Handle(a, out) = d.hold { self.pull(&d.before, a, out, goal, alt); changed = true; } else if goal != p { self.draw_out(a, goal - p); changed = true; }
                    let v = match d.hold { Hold::Handle(a, out) => self.handle(a, out).unwrap_or(goal), _ => goal } - p;
                    if v.hypot() > 0.5 { said = Some(format!("{:.0}   {:.0}°", v.hypot(), v.y.atan2(v.x).to_degrees()).replace("-0°", "0°").replace('-', "−")); }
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
            else if let (Hold::Frame, Some(r)) = (d.hold, frame) {
                // Layers all inside the frame come along with what was picked of the ones in hand.
                let mut all: Vec<usize> = self.rest.iter().filter(|(_, o, _)| outline::bounds(o).is_some_and(|b| r.contains(to(Point::new(b.x0, b.y0))) && r.contains(to(Point::new(b.x1, b.y1))))).filter_map(|l| l.0).collect();
                if !all.is_empty() && (self.picked.is_empty() || !self.layers.is_empty()) {
                    if self.any_picked() { all.extend(&self.layers); }
                    self.ask = Some(Ask::Several(all));
                }
            }
            ui.ctx().request_repaint();
        } else { self.drag = None; }

        // Taps.
        if let (true, Some(at)) = (resp.clicked() || resp.double_clicked(), resp.interact_pointer_pos()) {
            resp.request_focus();
            let hit = self.find(at, reach, &to);
            match hit {
                Some(Hold::Node(a)) if resp.double_clicked() && self.end == 1 => { self.picked = [a].into(); let d = if self.all_smooth() { Do::Corner } else { Do::Smooth }; changed |= self.act(d, 0.0, (0.0, 0.0)); }
                Some(Hold::Side(a, t)) if resp.double_clicked() && self.end == 1 => { let n = self.split(a, t); self.picked = [n].into(); changed = true; }
                Some(Hold::Node(a)) => {
                    if shift { if !self.picked.remove(&a) { self.picked.insert(a); } } else { self.picked = [a].into(); }
                }
                Some(Hold::Side(a, _)) if !resp.double_clicked() => { if !shift { self.picked.clear(); } let n = self.neighbours(a).1; self.picked.extend([a, n]); }
                None => {
                    let p = from_screen(at, area, centre, k);
                    let c = self.inside(p);
                    // Letting go of a few points comes before letting go of the layer.
                    let some = self.any_picked() && self.picked.len() < self.outline.iter().map(|c| c.len()).sum::<usize>();
                    if !shift { self.picked.clear(); }
                    match (self.over(p, reach as f64 / k), c) {
                        (Some(Some(l)), _) if shift => self.ask = Some(Ask::Also(l)),
                        (Some(l), _) => self.ask = Some(Ask::Only(l)),
                        (None, Some(c)) if shift && self.layers.len() > 1 && self.is_whole(c) => self.ask = Some(Ask::Several(self.layers.iter().copied().filter(|l| *l != self.owner[c]).collect())),
                        (None, Some(c)) => {
                            let all = self.nodes_of(&self.together(c));
                            self.picked.extend(all);
                            if self.layers.len() > 1 && !shift { self.ask = Some(Ask::Only(Some(self.owner[c]))); }
                        }
                        (None, None) if !self.layers.is_empty() && !shift && !some => self.ask = Some(Ask::Only(None)),
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        if resp.drag_started() { resp.request_focus(); }

        // Keys.
        let (focus, typing) = (ui.memory(|m| m.focused()), ui.ctx().text_edit_focused());
        if lines.keys && !typing {
            if resp.has_focus() { ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, escape: true, ..Default::default() })); }
            let (d, del, all, esc) = ui.input_mut(|i| {
                let n = |k| i.num_presses(k) as f64;
                let d = KVec::new(n(Key::ArrowRight) - n(Key::ArrowLeft), n(Key::ArrowUp) - n(Key::ArrowDown)) * if i.modifiers.shift { lines.leap } else { 1.0 };
                (d, i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace), i.consume_key(egui::Modifiers::COMMAND, Key::A), i.key_pressed(Key::Escape))
            });
            // A control that was tabbed to keeps the arrows and Escape.
            let (d, esc) = if resp.has_focus() || focus.is_none() { (d, esc) } else { (KVec::ZERO, false) };
            if d != KVec::ZERO && self.any_picked() { let which = self.picked.clone(); self.move_nodes(&which, d); changed = true; }
            // A layer chosen with none of its points picked goes as a whole.
            if del && self.end == 1 { if !self.any_picked() && !self.layers.is_empty() { self.pick_all(); } changed |= self.remove(); }
            if all {
                let every: Vec<usize> = self.rest.iter().filter_map(|r| r.0).chain(self.layers.iter().copied()).collect();
                let full = self.picked.len() == self.outline.iter().map(|c| c.len()).sum::<usize>();
                if full && !every.is_empty() { self.ask = Some(Ask::Several(every)); } else { self.pick_all(); }
            }
            if esc { if !self.any_picked() && !self.layers.is_empty() { self.ask = Some(Ask::Only(None)); } self.picked.clear(); }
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
        draw::fill(&p, area, &(page * outline::path(&lines.under)), b.ink.gamma_multiply(lines.dark));
        let mut covers = outline::softened(&self.outline.iter().zip(self.owner.iter().copied().chain(std::iter::repeat(0))).filter(|c| self.layers.is_empty() || !self.body.iter().any(|b| b.0 == c.1)).map(|c| c.0.clone()).collect::<Outline>());
        covers.extend(self.body.iter().flat_map(|b| b.1.clone()));
        draw::fill(&p, area, &(page * outline::path(&covers)), if lines.cuts { b.red.gamma_multiply(0.16) } else { b.ink.gamma_multiply(if lines.under.is_empty() { 0.2 } else { 0.07 }) });
        // The other shapes, quieter; the one a click would take, less so.
        let hot = resp.hover_pos().filter(|h| !touch && self.drag.is_none() && self.find(*h, reach, &to).is_none()).and_then(|h| self.over(from_screen(h, area, centre, k), reach as f64 / k));
        for (l, o, mode) in &self.rest {
            let ink = if matches!(mode, Mode::Add | Mode::Guide) { b.ink } else { b.red };
            let pen = if hot == Some(*l) { Stroke::new(2.0, b.red) } else { Stroke::new(1.0, ink.gamma_multiply(0.5)) };
            sides_of(&p, o, &to, pen);
        }
        // Where a corner is no longer sharp, or a line has a thickness, the edge itself; the points are then only what it is made from.
        let bent = self.outline.iter().flat_map(|c| &c.nodes).any(|n| n.soft > 0.0);
        if bent || !self.body.is_empty() { sides_of(&p, &covers, &to, Stroke::new(1.5, b.ink)); }
        let hover = resp.hover_pos().filter(|_| !touch && self.drag.is_none()).and_then(|h| self.find(h, reach, &to));
        for (c, con) in self.outline.iter().enumerate() {
            // Not the edge, only where it comes from.
            let faint = bent || self.body.iter().any(|b| self.owner.get(c) == Some(&b.0));
            for i in 0..con.sides() {
                let s = con.seg(i);
                let hot = matches!(hover, Some(Hold::Side(a, _)) if a == (c, i)) || (self.picked.contains(&(c, i)) && self.picked.contains(&(c, (i + 1) % con.len())));
                let pen = Stroke::new(if hot && !faint { 2.5 } else { 1.5 }, if faint { b.ink.gamma_multiply(if hot { 0.5 } else { 0.3 }) } else { b.ink });
                if con.is_line(i) { p.line_segment([to(s.p0), to(s.p3)], pen); } else {
                    p.add(egui::epaint::CubicBezierShape::from_points_stroke([to(s.p0), to(s.p1), to(s.p2), to(s.p3)], false, Color32::TRANSPARENT, pen));
                }
            }
        }
        for (g, h) in guides { p.line_segment([to(g), to(h)], Stroke::new(1.0, b.red)); }
        for a in self.shown_handles() {
            let at = self.node(a);
            // What is worked out is quieter than what was pulled.
            let red = if self.outline[a.0].nodes[a.1].hand == Hand::Auto { b.red.gamma_multiply(0.55) } else { b.red };
            for out in [false, true] {
                if let Some(h) = self.handle(a, out) {
                    p.line_segment([to(at), to(h)], Stroke::new(1.0, red));
                    let hot = hover == Some(Hold::Handle(a, out));
                    p.circle(to(h), if hot { 5.5 } else if touch { 5.5 } else { 4.0 }, b.card, Stroke::new(1.5, red));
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
                // Round where it is smooth, with a dot in it when its handles are as long as each other, square where
                // each side goes its own way, and on its tip where the handles are worked out.
                let hand = con.nodes[i].hand;
                if hand == Hand::Auto { let r = r * 1.35; p.add(egui::Shape::convex_polygon([(0.0, -r), (r, 0.0), (0.0, r), (-r, 0.0)].map(|d| at + vec2(d.0, d.1)).to_vec(), fill, Stroke::new(1.5, line))); }
                else if hand == Hand::Even || (hand == Hand::Drawn && is_smooth(&self.outline, a)) {
                    p.circle(at, r, fill, Stroke::new(1.5, line));
                    if hand == Hand::Even && !crowded { p.circle_filled(at, r * 0.36, if on { b.card } else { line }); }
                } else { p.rect(Rect::from_center_size(at, Vec2::splat(r * 2.0)), 0.0, fill, Stroke::new(1.5, line), egui::StrokeKind::Middle); }
            }
        }
        if self.drag.is_none() || matches!(self.drag, Some(Drag { hold: Hold::Grip(..) | Hold::Turn, .. })) {
            let grips = self.grips(&to);
            if let (Some(a), Some(z)) = (grips.iter().find(|g| g.0 == Hold::Grip(-1, 1)), grips.iter().find(|g| g.0 == Hold::Grip(1, -1))) { p.rect_stroke(Rect::from_two_pos(a.1, z.1), 0.0, Stroke::new(1.0, b.red.gamma_multiply(0.5)), egui::StrokeKind::Middle); }
            for (h, at) in grips {
                let r = if hover == Some(h) { 5.0 } else { 3.5 };
                if h == Hold::Turn { p.line_segment([at, at + vec2(0.0, 20.0)], Stroke::new(1.0, b.red.gamma_multiply(0.5))); p.circle(at, r + 1.0, b.card, Stroke::new(1.5, b.red)); } else { p.rect(Rect::from_center_size(at, Vec2::splat(r * 2.0)), 1.5, b.card, Stroke::new(1.5, b.red), egui::StrokeKind::Middle); }
            }
        }
        if let Some(o) = &lines.peek {
            draw::fill(&p, area, &(page * outline::path(o)), b.red.gamma_multiply(0.14));
            sides_of(&p, o, &to, Stroke::new(2.0, b.red));
        }
        if let (Some(words), Some(at)) = (said, ui.input(|i| i.pointer.latest_pos())) {
            let g = p.layout_no_wrap(words, medium(12.0), b.on_ink);
            let r = Rect::from_min_size(at + vec2(14.0, 14.0), g.size() + vec2(12.0, 6.0));
            p.rect_filled(r, crate::theme::ROUND, b.ink);
            p.galley(r.center() - g.size() / 2.0, g, b.on_ink);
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

    /// The layer, or the drawing, that is over what is in hand here. A guide is only its line.
    fn over(&self, p: Point, reach: f64) -> Option<Option<usize>> {
        use gutenberg_core::kurbo::Shape;
        let mine = self.inside(p).map(|c| if self.layers.is_empty() { None } else { Some(self.owner[c]) });
        self.rest.iter().rev().find(|(l, o, mode)| {
            // None sorts before every layer, as the drawing is under them all.
            if mine.is_some_and(|m| m > *l) { return false; }
            if *mode == Mode::Guide { return o.iter().any(|c| (0..c.sides()).any(|i| c.seg(i).nearest(p, 0.1).distance_sq < reach * reach)); }
            outline::path(o).winding(p) != 0
        }).map(|l| l.0)
    }

    fn is_whole(&self, c: usize) -> bool { (0..self.outline[c].len()).all(|i| self.picked.contains(&(c, i))) }

    /// The smallest contour around a place.
    fn inside(&self, p: Point) -> Option<usize> {
        use gutenberg_core::kurbo::Shape;
        // A line is taken by what it covers.
        if let Some((l, _)) = self.body.iter().rev().find(|b| outline::path(&b.1).winding(p) != 0) { if let Some(c) = self.owner.iter().position(|o| o == l) { return Some(c); } }
        (0..self.outline.len()).filter(|&c| !self.outline[c].open && self.outline[c].path().winding(p) != 0).min_by(|&a, &b| self.outline[a].area().abs().total_cmp(&self.outline[b].area().abs()))
    }

    fn find(&self, at: Pos2, reach: f32, to: &impl Fn(Point) -> Pos2) -> Option<Hold> {
        let mut best: Option<(f32, Hold)> = None;
        let mut offer = |d: f32, h: Hold| if d < reach && best.is_none_or(|b| d < b.0) { best = Some((d, h)); };
        // A point wins over its own handle where they meet, a handle over the points farther off.
        for (c, o) in self.outline.iter().enumerate() { for (i, n) in o.nodes.iter().enumerate() { offer(to(n.p).distance(at) * 0.9, Hold::Node((c, i))); } }
        for a in self.shown_handles() { for out in [false, true] { if let Some(h) = self.handle(a, out) { offer(to(h).distance(at), Hold::Handle(a, out)); } } }
        if let Some(b) = best { return Some(b.1); }
        if let Some(g) = self.grips(to).into_iter().find(|g| g.1.distance(at) < reach) { return Some(g.0); }
        let q = |p: Point| { let s = to(p); Point::new(s.x.into(), s.y.into()) };
        let mut near: Option<(f64, Hold)> = None;
        for (c, o) in self.outline.iter().enumerate() {
            for i in 0..o.sides() {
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
        let still = before.iter().enumerate().flat_map(|(c, o)| o.nodes.iter().enumerate().map(move |(i, n)| ((c, i), n.p))).filter(|(a, _)| !self.picked.contains(a)).map(|(_, p)| p)
            .chain(self.rest.iter().flat_map(|r| r.1.iter().flat_map(|c| c.nodes.iter().map(|n| n.p)).chain(outline::bounds(&r.1).map(|b| b.center()))));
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

const GRIP: f32 = 14.0;

/// The nearest of eight directions: level, upright, or halfway between.
pub fn eight(v: KVec) -> KVec {
    let step = std::f64::consts::FRAC_PI_4;
    let i = (v.y.atan2(v.x) / step).round() as i32;
    let u = [(1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (-1.0, 1.0), (-1.0, 0.0), (-1.0, -1.0), (0.0, -1.0), (1.0, -1.0)][i.rem_euclid(8) as usize];
    let u = KVec::new(u.0, u.1);
    u * (v.dot(u) / u.hypot2())
}

fn sides_of(p: &egui::Painter, o: &[outline::Contour], to: &impl Fn(Point) -> Pos2, pen: Stroke) {
    for c in o { for i in 0..c.sides() {
        let s = c.seg(i);
        if c.is_line(i) { p.line_segment([to(s.p0), to(s.p3)], pen); } else { p.add(egui::epaint::CubicBezierShape::from_points_stroke([to(s.p0), to(s.p1), to(s.p2), to(s.p3)], false, Color32::TRANSPARENT, pen)); }
    } }
}

fn cursor(ui: &Ui, resp: &Response, hover: Option<Hold>) {
    if resp.hovered() {
        ui.ctx().set_cursor_icon(match hover { Some(Hold::Side(..)) => egui::CursorIcon::Grab, Some(Hold::Turn) => egui::CursorIcon::Alias,
            Some(Hold::Grip(0, _)) => egui::CursorIcon::ResizeVertical, Some(Hold::Grip(_, 0)) => egui::CursorIcon::ResizeHorizontal,
            Some(Hold::Grip(x, y)) => if x == y { egui::CursorIcon::ResizeNeSw } else { egui::CursorIcon::ResizeNwSe }, Some(_) => egui::CursorIcon::Move, None => egui::CursorIcon::Default });
    }
}

fn handle(o: &Outline, (c, i): At, out: bool) -> Option<Point> {
    let n = o[c].len();
    if o[c].open && if out { i + 1 == n } else { i == 0 } { return None; }
    if out { o[c].nodes[i].out.map(|h| h.0) } else { o[c].nodes[(i + n - 1) % n].out.map(|h| h.1) }
}

fn is_smooth(o: &Outline, (c, i): At) -> bool {
    let n = o[c].len();
    let before = (i + n - 1) % n;
    if o[c].open && (i == 0 || i + 1 == n) { return false; }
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
        let mut e = Editor::new('o', 1, vec![]);
        e.load(outline::from_path(&Circle::new((0.0, 0.0), 100.0).to_path(0.1)), vec![0]);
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
        let mut go = |d| { assert!(e.act(d, 0.0, (0.0, 0.0))); e.all_smooth() };
        assert!(go(Do::Smooth) && !go(Do::Corner));
    }

    fn go(e: &mut Editor, d: Do) { assert!(e.act(d, 0.0, (0.0, 0.0)), "{d:?}"); }
    fn arms(e: &Editor, a: At) -> (KVec, KVec) { let p = e.node(a); (e.handle(a, false).unwrap() - p, e.handle(a, true).unwrap() - p) }

    #[test]
    fn handles_go_together_as_they_are_told() {
        let mut e = round();
        let a = (0, 1);
        let h = e.handle(a, true).unwrap();
        let to = h + KVec::new(-40.0, 15.0);
        let try_it = |e: &mut Editor, kind: Do| {
            e.picked = [a].into();
            go(e, kind);
            assert_eq!(e.kind(), Some(kind));
            let before = e.outline.clone();
            let was = arms(e, a);
            e.pull(&before, a, true, to, false);
            (was, arms(e, a))
        };
        // By itself: the other doesn't move, and nothing did when it was chosen.
        let old = e.outline[0].path();
        let (was, now) = try_it(&mut e, Do::Free);
        assert_eq!(was.0, now.0);
        assert_eq!(round().outline[0].path().to_svg(), old.to_svg());
        // Smooth: in line, as long as it was. Even: as long as the one pulled.
        e = round();
        let (was, now) = try_it(&mut e, Do::Smooth);
        assert!((was.0.hypot() - now.0.hypot()).abs() < 1e-6 && now.0.cross(now.1).abs() < 1e-6 && (now.0.hypot() - now.1.hypot()).abs() > 5.0);
        e = round();
        let (_, now) = try_it(&mut e, Do::Even);
        assert!((now.0 + now.1).hypot() < 1e-6);
        assert_eq!(e.kind(), Some(Do::Even));
        // One that was worked out is from now on what it was pulled to.
        e = round();
        try_it(&mut e, Do::Auto);
        assert_eq!(e.kind(), Some(Do::Smooth));
        // Broken with Alt it stays broken, also when it happens to be in line.
        let before = e.outline.clone();
        e.pull(&before, a, true, to, true);
        assert_eq!(e.kind(), Some(Do::Free));
    }

    #[test]
    fn worked_out_points_follow_the_ones_beside_them() {
        let mut e = round();
        e.pick_all();
        go(&mut e, Do::Auto);
        assert!((area(&e) / area(&round()) - 1.0).abs() < 1e-3);
        let was = arms(&e, (0, 1));
        e.move_nodes(&[(0, 0)].into(), KVec::new(60.0, 0.0));
        let now = arms(&e, (0, 1));
        assert!(now.1 != was.1 && now.0.cross(now.1).abs() < 1e-6);
        assert!(e.outline[0].nodes.iter().all(|n| n.hand == Hand::Auto));
        // The one across isn't beside it, and has nothing to follow.
        assert_eq!(arms(&e, (0, 2)), arms(&{ let mut e = round(); e.pick_all(); go(&mut e, Do::Auto); e }, (0, 2)));
        // A point more changes nothing, so its neighbours are as they were pulled.
        let before = area(&e);
        e.split((0, 0), 0.4);
        assert!((area(&e) - before).abs() < 1e-6);
        assert_eq!([e.outline[0].nodes[0].hand, e.outline[0].nodes[2].hand, e.outline[0].nodes[3].hand], [Hand::Drawn, Hand::Drawn, Hand::Auto]);
    }

    #[test]
    fn a_curve_keeps_its_form_when_a_point_moves() {
        // The right of a circle pulled out: an oval on that side, with handles as full as before.
        let mut e = round();
        let right = (0..4).find(|&i| e.node((0, i)).x > 99.0).unwrap();
        let share = |e: &Editor| { let s = e.outline[0].seg(right); ((s.p1 - s.p0).y / (s.p3 - s.p0).y, (s.p2 - s.p3).x / (s.p0 - s.p3).x) };
        let was = share(&e);
        e.move_nodes(&[(0, right)].into(), KVec::new(100.0, 0.0));
        let now = share(&e);
        assert!((was.0 - now.0).abs() < 1e-6 && (was.1 - now.1).abs() < 1e-6, "{was:?} {now:?}");
        assert!((0..4).all(|i| is_smooth(&e.outline, (0, i))));
        // Unless that is put away.
        let mut e = round();
        e.keeps = false;
        let far = e.outline[0].nodes[right].out.unwrap().1;
        e.move_nodes(&[(0, right)].into(), KVec::new(100.0, 0.0));
        assert_eq!(e.outline[0].nodes[right].out.unwrap().1, far);
        // Moved as a whole nothing is worked out.
        let mut e = round();
        e.pick_all();
        let all = e.picked.clone();
        e.move_nodes(&all, KVec::new(7.0, 3.0));
        assert!(e.outline[0].nodes.iter().zip(&round().outline[0].nodes).all(|(a, b)| (a.out.unwrap().1 - b.out.unwrap().1 - KVec::new(7.0, 3.0)).hypot() < 1e-9));
    }

    #[test]
    fn several_points_are_smoothed_at_once() {
        // All four corners of a square alike, whichever comes first.
        for d in [Do::Smooth, Do::Even, Do::Auto] {
            let mut e = boxes(&[(0.0, 0.0, 200.0, 200.0)]);
            e.pick_all();
            go(&mut e, d);
            assert_eq!(e.kind(), Some(d));
            let long: Vec<f64> = (0..4).flat_map(|i| { let (a, b) = arms(&e, (0, i)); [a.hypot(), b.hypot()] }).collect();
            assert!(long.iter().all(|l| (l - long[0]).abs() < 1e-6), "{d:?} {long:?}");
        }
    }

    #[test]
    fn one_curve_through_the_points() {
        // Over the top of a box: a half circle that goes on from both sides.
        let mut e = boxes(&[(0.0, 0.0, 100.0, 300.0)]);
        let top: Vec<At> = (0..4).map(|i| (0, i)).filter(|&a| e.node(a).y > 200.0).collect();
        e.picked = top.iter().copied().collect();
        go(&mut e, Do::Flow);
        let b = e.outline[0].bounds();
        assert!((b.y1 - 350.0).abs() < 0.5, "{b:?}");
        assert!(top.iter().all(|&a| is_smooth(&e.outline, a)));
        assert_eq!(e.outline[0].nodes.iter().filter(|n| n.out.is_some()).count(), 1);
        // Through all four: the circle they are on, for a square.
        let mut e = boxes(&[(0.0, 0.0, 200.0, 200.0)]);
        e.pick_all();
        go(&mut e, Do::Flow);
        assert!((area(&e).abs() - std::f64::consts::PI * 2e4).abs() < 100.0, "{}", area(&e));
        assert_eq!(e.kind(), Some(Do::Auto));
        // And through a line with two ends.
        let mut e = Editor::new('o', 1, vec![0]);
        e.load(outline::read(&gutenberg_core::kurbo::BezPath::from_svg("M0 0 L100 100 L200 0").unwrap(), true), vec![0]);
        e.pick_all();
        go(&mut e, Do::Flow);
        assert!((e.outline[0].bounds().y1 - 100.0).abs() < 0.5 && is_smooth(&e.outline, (0, 1)));
        // Two that aren't beside each other have nothing between them.
        let mut e = boxes(&[(0.0, 0.0, 100.0, 300.0)]);
        e.picked = [(0, 0), (0, 2)].into();
        assert!(!e.act(Do::Flow, 0.0, (0.0, 0.0)));
    }

    #[test]
    fn handles_come_out_of_a_corner_and_go_back() {
        let mut e = boxes(&[(0.0, 0.0, 100.0, 300.0)]);
        e.picked = [(0, 1)].into();
        let p = e.node((0, 1));
        e.draw_out((0, 1), KVec::new(0.0, 50.0));
        let (inn, out) = arms(&e, (0, 1));
        assert!((inn + out).hypot() < 1e-9 && is_smooth(&e.outline, (0, 1)) && e.node((0, 1)) == p);
        // By numbers, the other going along.
        e.set_arm(true, 80.0, 180.0);
        let [a, b] = e.arms().unwrap().map(|a| a.unwrap());
        assert!((b.0 - 80.0).abs() < 1e-6 && (b.1.abs() - 180.0).abs() < 1e-6 && (a.0 - 50.0).abs() < 1e-6 && a.1.abs() < 1e-6);
        // Balanced they are alike for each curve.
        e.set_arm(true, 20.0, 180.0);
        go(&mut e, Do::Balance);
        let before = e.outline.clone();
        go(&mut e, Do::Balance);
        assert!(before[0].nodes.iter().zip(&e.outline[0].nodes).filter_map(|(a, b)| a.out.zip(b.out)).all(|(a, b)| a.0.distance(b.0) < 1e-6 && a.1.distance(b.1) < 1e-6));
    }

    #[test]
    fn sides_turn_into_lines_and_back() {
        let mut e = round();
        e.picked = [(0, 0)].into();
        let mut go = |d| { assert!(e.act(d, 0.0, (0.0, 0.0))); e.all_curves() };
        assert!(!go(Do::Straight) && go(Do::Curved));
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
    fn a_shape_goes_with_its_last_points() {
        let mut e = round();
        e.pick_all();
        assert!(e.remove() && e.outline.is_empty());
        assert!(!e.remove());
        // A box can lose one corner; with two gone there is nothing left between the others.
        for (gone, left) in [(1, 1), (2, 0)] {
            let mut e = boxes(&[(0.0, 0.0, 100.0, 100.0)]);
            e.picked = (0..gone).map(|i| (0, i)).collect();
            assert!(e.remove());
            assert_eq!(e.outline.len(), left);
        }
        // One of two layers goes, and the other stays the other.
        let mut e = boxes(&[(0.0, 0.0, 100.0, 100.0), (200.0, 0.0, 300.0, 100.0)]);
        e.picked = (0..4).map(|i| (0, i)).collect();
        assert!(e.remove());
        assert_eq!(e.parts().iter().map(|p| (p.0, p.1.len())).collect::<Vec<_>>(), [(0, 0), (1, 1)]);
    }

    fn boxes(all: &[(f64, f64, f64, f64)]) -> Editor {
        let mut e = Editor::new('o', 1, (0..all.len()).collect());
        e.load(all.iter().flat_map(|b| outline::from_path(&KRect::new(b.0, b.1, b.2, b.3).to_path(0.1))).collect(), (0..all.len()).collect());
        e
    }
    #[test]
    fn corners_turn_round_and_curves_dont() {
        let mut e = boxes(&[(0.0, 0.0, 100.0, 100.0)]);
        assert_eq!((e.corners(), e.soft()), (4, 0.0));
        e.picked = [(0, 1)].into();
        assert!(e.act(Do::Bend(Bend::Scoop), 0.0, (0.0, 0.0)) && e.act(Do::Soft(25.0), 0.0, (0.0, 0.0)));
        assert_eq!((e.soft(), e.bend(), e.outline[0].nodes[0].soft), (25.0, Bend::Scoop, 0.0));
        // Points added and taken away leave the others their corners, and so does turning the shape over.
        e.picked = [(0, 0)].into();
        assert!(e.add_points());
        assert_eq!(e.outline[0].nodes[2].soft, 25.0);
        e.pick_all();
        assert!(e.flip(true));
        assert_eq!(e.outline[0].nodes.iter().filter(|n| n.soft == 25.0).count(), 1);
        assert_eq!(round().corners(), 0);
    }

    #[test]
    fn shift_knows_eight_directions() {
        assert_eq!(eight(KVec::new(10.0, 1.0)), KVec::new(10.0, 0.0));
        assert_eq!(eight(KVec::new(-1.0, -9.0)), KVec::new(0.0, -9.0));
        assert_eq!(eight(KVec::new(10.0, 8.0)), KVec::new(9.0, 9.0));
        assert_eq!(eight(KVec::new(-10.0, 8.0)), KVec::new(-9.0, 9.0));
    }

    #[test]
    fn turned_and_slanted() {
        let mut e = boxes(&[(0.0, 0.0, 200.0, 100.0)]);
        e.pick_all();
        assert!(e.act(Do::TurnLeft, 0.0, (0.0, 0.0)));
        let b = box_of(&e, 0);
        assert!((b.0 - 50.0).abs() < 1e-6 && (b.3 - 150.0).abs() < 1e-6, "{b:?}");
        let mut e = boxes(&[(0.0, 0.0, 200.0, 100.0)]);
        e.slant(45.0);
        assert!((box_of(&e, 0).2 - 300.0).abs() < 1e-6);
    }

    #[test]
    fn a_line_keeps_its_two_ends() {
        let mut e = Editor::new('o', 1, vec![0]);
        e.load(outline::read(&gutenberg_core::kurbo::BezPath::from_svg("M0 0 L0 100 L100 100").unwrap(), true), vec![0]);
        assert_eq!(e.corners(), 1);
        e.pick_all();
        for d in [Do::Smooth, Do::Corner, Do::Curved, Do::Auto, Do::Even, Do::Free, Do::Balance, Do::Flow, Do::Straight, Do::Between, Do::FlipAcross] { assert!(e.act(d, 0.0, (0.0, 0.0))); assert!(e.outline[0].open); }
        assert_eq!(e.outline[0].len(), 5);
        e.picked = [(0, 0)].into();
        assert!(e.remove() && e.outline[0].len() == 4);
        e.picked = [(0, 0), (0, 1), (0, 2)].into();
        assert!(e.remove() && e.outline.is_empty());
    }

    fn box_of(e: &Editor, c: usize) -> (f64, f64, f64, f64) { let b = e.outline[c].bounds(); (b.x0, b.y0, b.x1, b.y1) }

    #[test]
    fn shapes_line_up_with_each_other_or_with_the_letter() {
        let two = || { let mut e = boxes(&[(0.0, 0.0, 100.0, 100.0), (200.0, 40.0, 260.0, 300.0)]); e.pick_all(); e };
        for (how, first, second) in [(Align::Left, 0.0, 0.0), (Align::Centre, 80.0, 100.0), (Align::Right, 160.0, 200.0)] {
            let mut e = two();
            assert!(e.align(how, 700.0, (0.0, 600.0)));
            assert_eq!((box_of(&e, 0).0, box_of(&e, 1).0), (first, second), "{how:?}");
        }
        for (how, first, second) in [(Align::Bottom, 0.0, 0.0), (Align::Middle, 100.0, 20.0), (Align::Top, 200.0, 40.0)] {
            let mut e = two();
            assert!(e.align(how, 700.0, (0.0, 600.0)));
            assert_eq!((box_of(&e, 0).1, box_of(&e, 1).1), (first, second), "{how:?}");
        }
        // Alone: by its space, or by the other shapes, and by the font's lines.
        let mut e = boxes(&[(10.0, 10.0, 110.0, 110.0)]);
        e.pick_all();
        assert!(e.align(Align::Centre, 700.0, (0.0, 600.0)) && e.align(Align::Top, 700.0, (0.0, 600.0)));
        assert_eq!(box_of(&e, 0), (250.0, 600.0, 350.0, 700.0));
        e.rest = vec![(None, outline::from_path(&KRect::new(300.0, 0.0, 500.0, 50.0).to_path(0.1)), Mode::Add)];
        assert!(e.align(Align::Right, 700.0, (0.0, 600.0)));
        assert_eq!(box_of(&e, 0).2, 500.0);
        // Points of one shape line up as points.
        let mut e = boxes(&[(0.0, 0.0, 100.0, 100.0)]);
        e.picked = [(0, 0), (0, 2)].into();
        assert!(e.align(Align::Left, 700.0, (0.0, 600.0)));
        assert_eq!(e.node((0, 0)).x, e.node((0, 2)).x);
    }

    #[test]
    fn three_get_as_much_room_between_them() {
        let mut e = boxes(&[(0.0, 0.0, 100.0, 50.0), (110.0, 0.0, 130.0, 50.0), (270.0, 0.0, 300.0, 50.0)]);
        e.pick_all();
        assert!(e.space_out(true));
        assert_eq!((box_of(&e, 0).0, box_of(&e, 1).0, box_of(&e, 2).0), (0.0, 175.0, 270.0));
        let mut e = boxes(&[(0.0, 0.0, 100.0, 50.0), (110.0, 0.0, 130.0, 50.0)]);
        e.pick_all();
        assert!(!e.space_out(true));
    }
}

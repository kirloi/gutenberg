//! Handles that are worked out: a curve that flows through its points, one that keeps its form while a point
//! moves, and one whose two handles pull alike.

use crate::outline::{tangent, Contour};
use kurbo::{CubicBez, Point, Vec2};
use serde::{Deserialize, Serialize};

/// How the two handles of a point go together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Hand { /// Together while they are in one line, each with its own length.
    #[default] Drawn, /// Each by itself, in one line or not.
    Free, /// In one line and as long as each other.
    Even, /// Worked out from the points beside it, and again whenever one of those moves.
    Auto }

fn unit(v: Vec2) -> Option<Vec2> { (v.hypot() > 1e-3).then(|| v.normalize()) }
fn turned(v: Vec2, by: Vec2) -> Vec2 { Vec2::new(v.x * by.x - v.y * by.y, v.x * by.y + v.y * by.x) }

/// The way through `p` on the circle that `q`, `p` and `r` are on: nearer to the shorter side's own.
pub fn through(q: Point, p: Point, r: Point) -> Option<Vec2> {
    let (a, b) = (p - q, r - p);
    if a.hypot() < 1e-3 || b.hypot() < 1e-3 { return unit(r - q); }
    // Back the way it came there is no such circle, and it goes round the tip.
    unit(a / a.hypot2() + b / b.hypot2()).or_else(|| unit(Vec2::new(-a.y, a.x)))
}

/// The handles of a curve that leaves `a` one way and arrives at `b` another, both ways along the curve.
/// Their lengths are Hobby's (1986): a quarter of a circle comes out as one, and everything between is even.
pub fn flow(a: Point, leaves: Vec2, b: Point, arrives: Vec2) -> (Point, Point) {
    let chord = b - a;
    let long = chord.hypot();
    let (Some(u), Some(d), Some(e)) = (unit(chord), unit(leaves), unit(arrives)) else { return (a, b) };
    let (s, c) = (u.cross(d), u.dot(d));
    let (t, k) = (e.cross(u), e.dot(u));
    let share = |s: f64, c: f64, t: f64, k: f64| {
        let over = 2.0 + 2f64.sqrt() * (s - t / 16.0) * (t - s / 16.0) * (c - k);
        let under = 3.0 * (1.0 + 0.5 * (5f64.sqrt() - 1.0) * c + 0.5 * (3.0 - 5f64.sqrt()) * k);
        // Two that point away from where they go would grow without end.
        if under < 0.5 { 1.5 } else { (over / under).clamp(0.1, 1.5) }
    };
    (a + d * long * share(s, c, t, k), b - e * long * share(t, k, s, c))
}

/// How far along each handle's line the two lines meet, where that is in front of both and not next to one of the points.
fn meet(s: &CubicBez) -> Option<(f64, f64)> {
    let (d, e, c) = (unit(s.p1 - s.p0)?, unit(s.p2 - s.p3)?, s.p3 - s.p0);
    let x = d.cross(e);
    if x.abs() < 0.05 { return None; }
    let (a, b) = (c.cross(e) / x, c.cross(d) / x);
    (a > 0.0 && b > 0.0 && c.cross(e).abs() > c.hypot() * 0.15 && c.cross(d).abs() > c.hypot() * 0.15).then_some((a, b))
}

/// The handles of `s` with its ends at `a` and `b` instead. They keep their directions, and each its share of
/// the way to where their lines meet, which is what makes a curve as full or as flat as it is.
pub fn keep(s: &CubicBez, a: Point, b: Point) -> (Point, Point) {
    let (old, new) = (s.p3 - s.p0, b - a);
    let (h, g) = (s.p1 - s.p0, s.p2 - s.p3);
    let long = old.hypot();
    if long < 1e-3 { return (a + h, b + g); }
    let met = meet(s).is_some();
    let by = |h: Vec2, other: Vec2| {
        let k = if met { new.cross(other) / old.cross(other) }
            // In an S, or when they only just meet, it goes by how far the curve runs their way.
            else if let Some(d) = unit(h).filter(|d| d.dot(old).abs() > long * 0.3) { d.dot(new) / d.dot(old) }
            else { new.hypot() / long };
        k.abs().max(0.1)
    };
    (a + h * by(h, g), b + g * by(g, h))
}

/// Both handles with the same share of the way to where their lines meet; in an S, both as long as each other.
pub fn balance(s: &CubicBez) -> (Point, Point) {
    let (h, g) = (s.p1 - s.p0, s.p2 - s.p3);
    let (Some(d), Some(e)) = (unit(h), unit(g)) else { return (s.p1, s.p2) };
    if let Some((a, b)) = meet(s) {
        // Past the meeting point there would be a dent.
        let share = ((h.hypot() / a + g.hypot() / b) / 2.0).min(1.0);
        return (s.p0 + d * a * share, s.p3 + e * b * share);
    }
    let l = (h.hypot() + g.hypot()) / 2.0;
    (s.p0 + d * l, s.p3 + e * l)
}

impl Contour {
    /// The point before, unless there is none.
    pub fn before(&self, i: usize) -> Option<usize> { if i > 0 { Some(i - 1) } else { (!self.open).then(|| self.len() - 1) } }
    pub fn after(&self, i: usize) -> Option<usize> { if i + 1 < self.len() { Some(i + 1) } else { (!self.open).then_some(0) } }

    /// The way the outline goes on through a point: a straight side's own beside one, and otherwise the circle's.
    fn way(&self, i: usize) -> Option<Vec2> {
        let p = self.nodes[i].p;
        match (self.before(i), self.after(i)) {
            (Some(q), Some(r)) => {
                let (q_, r_) = (self.nodes[q].p, self.nodes[r].p);
                match (self.is_line(q), self.is_line(i)) { (true, false) => unit(p - q_), (false, true) => unit(r_ - p), _ => through(q_, p, r_) }
            }
            // An end goes on as round as the other side of the curve is.
            (None, Some(r)) => { let u = unit(self.nodes[r].p - p)?; let e = if self.nodes[r].hand == Hand::Auto && self.after(r).is_some() { self.way(r)? } else { tangent(&self.seg(i), true) }; Some(turned(u, Vec2::new(u.dot(e), -u.cross(e)))) }
            (Some(q), None) => { let u = unit(p - self.nodes[q].p)?; let e = if self.nodes[q].hand == Hand::Auto && self.before(q).is_some() { self.way(q)? } else { tangent(&self.seg(q), false) }; Some(turned(u, Vec2::new(u.dot(e), -u.cross(e)))) }
            _ => None,
        }
    }

    /// Works out the handles of these points again, where they are the kind that is worked out.
    pub fn relax(&mut self, which: impl IntoIterator<Item = usize>) {
        let all: std::collections::BTreeSet<usize> = which.into_iter().filter(|&i| i < self.len() && self.nodes[i].hand == Hand::Auto).collect();
        let sides: std::collections::BTreeSet<usize> = all.iter().flat_map(|&i| [self.before(i), (i < self.sides()).then_some(i)]).flatten().collect();
        // All from the points as they are, before any handle moves.
        let new: Vec<(usize, (Point, Point))> = sides.into_iter().filter_map(|i| {
            let j = (i + 1) % self.len();
            let (h, g) = self.nodes[i].out?;
            let s = self.seg(i);
            let (a, b) = (all.contains(&i), all.contains(&j));
            let d = if a { self.way(i) } else { None }.unwrap_or_else(|| tangent(&s, false));
            let e = if b { self.way(j) } else { None }.unwrap_or_else(|| tangent(&s, true));
            let (x, y) = flow(s.p0, d, s.p3, e);
            Some((i, (if a { x } else { h }, if b { y } else { g })))
        }).collect();
        for (i, out) in new { self.nodes[i].out = Some(out); }
    }

    /// After points moved, each with its own handles: the curves beside them take up their form again, and
    /// what went on smoothly from a straight side still does. `was` is the same contour before.
    pub fn follow(&mut self, was: &Contour) {
        if was.len() != self.len() || self.len() < 2 { return; }
        let chord = |c: &Contour, i: usize| c.nodes[(i + 1) % c.len()].p - c.nodes[i].p;
        let other: Vec<bool> = (0..self.len()).map(|i| i < self.sides() && (chord(self, i) - chord(was, i)).hypot() > 1e-6).collect();
        for i in 0..self.sides() {
            if other[i] && was.nodes[i].out.is_some() && self.nodes[i].out.is_some() { self.nodes[i].out = Some(keep(&was.seg(i), self.nodes[i].p, self.nodes[(i + 1) % self.len()].p)); }
        }
        for i in 0..self.len() {
            let (Some(q), Some(r)) = (self.before(i), self.after(i)) else { continue };
            let (p, hand) = (self.nodes[i].p, self.nodes[i].hand);
            if hand == Hand::Free || !(other[q] || other[i]) { continue; }
            let went_on = tangent(&was.seg(q), true).dot(tangent(&was.seg(i), false)) > 0.9985;
            match (self.nodes[q].out, self.nodes[i].out) {
                (None, Some((h, g))) if went_on && other[q] => if let Some(d) = unit(p - self.nodes[q].p) { self.nodes[i].out = Some((p + d * p.distance(h), g)); },
                (Some((h, g)), None) if went_on && other[i] => if let Some(d) = unit(p - self.nodes[r].p) { self.nodes[q].out = Some((h, p + d * p.distance(g))); },
                (Some((h, g)), Some((k, l))) if hand == Hand::Even => if let (Some(d), Some(e)) = (unit(g - p), unit(k - p)) {
                    let long = (p.distance(g) + p.distance(k)) / 2.0;
                    self.nodes[q].out = Some((h, p + d * long));
                    self.nodes[i].out = Some((p + e * long, l));
                },
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::outline::{from_path, read, Node};
    use kurbo::{BezPath, Circle, ParamCurve, Shape};

    fn circle() -> Contour { from_path(&Circle::new((0.0, 0.0), 100.0).to_path(0.1)).remove(0) }
    fn near(a: Point, b: Point, by: f64) { assert!(a.distance(b) < by, "{a:?} {b:?}"); }

    #[test]
    fn points_on_a_circle_give_a_circle() {
        for n in [3usize, 4, 5, 8] {
            let mut c = Contour::of((0..n).map(|i| { let a = i as f64 / n as f64 * std::f64::consts::TAU; Node { hand: Hand::Auto, ..Node::new((100.0 * a.cos(), 100.0 * a.sin()).into(), Some(Default::default())) } }).collect());
            c.relax(0..n);
            for i in 0..n { for t in [0.2, 0.5, 0.8] { let r = c.seg(i).eval(t).to_vec2().hypot(); assert!((r - 100.0).abs() < if n == 3 { 1.5 } else { 0.1 }, "{n} points: {r}"); } }
        }
    }

    #[test]
    fn a_curve_keeps_its_form_when_an_end_moves() {
        // A quarter of a circle becomes a quarter of an oval, exactly, and its handles stay level and upright.
        let s = circle().seg(0);
        let (a, b) = (Point::new(300.0, 0.0), Point::new(0.0, 50.0));
        let (h, g) = keep(&CubicBez::new((100.0, 0.0), (100.0, 55.0), (55.0, 100.0), (0.0, 100.0)), a, b);
        near(h, Point::new(300.0, 27.5), 1e-9);
        near(g, Point::new(165.0, 50.0), 1e-9);
        // Moved as a whole it is the same, and there and back again too.
        let v = Vec2::new(30.0, -20.0);
        let (h, g) = keep(&s, s.p0 + v, s.p3 + v);
        near(h, s.p1 + v, 1e-9);
        near(g, s.p2 + v, 1e-9);
        let (h, g) = keep(&s, a, s.p3);
        let (h, g) = keep(&CubicBez::new(a, h, g, s.p3), s.p0, s.p3);
        near(h, s.p1, 1e-6);
        near(g, s.p2, 1e-6);
        // An S that is pulled wider stays as steep at its ends.
        let (h, g) = keep(&CubicBez::new((0.0, 0.0), (0.0, 60.0), (100.0, 40.0), (100.0, 100.0)), Point::ZERO, Point::new(200.0, 100.0));
        near(h, Point::new(0.0, 60.0), 1e-9);
        near(g, Point::new(200.0, 40.0), 1e-9);
        // Past each other, onto each other, or with a handle in its point, nothing runs off.
        for b in [Point::new(-300.0, -40.0), s.p0, Point::new(1e5, 1.0)] { let (h, g) = keep(&s, s.p0, b); assert!(h.is_finite() && g.is_finite()); }
        let (h, _) = keep(&CubicBez::new((0.0, 0.0), (0.0, 0.0), (50.0, 100.0), (100.0, 100.0)), Point::ZERO, Point::new(200.0, 100.0));
        near(h, Point::ZERO, 1e-9);
    }

    #[test]
    fn both_handles_pull_alike() {
        let (h, g) = balance(&CubicBez::new((200.0, 0.0), (200.0, 90.0), (60.0, 100.0), (0.0, 100.0)));
        near(h, Point::new(200.0, 60.0), 1e-9);
        near(g, Point::new(120.0, 100.0), 1e-9);
        let (h, g) = balance(&CubicBez::new((0.0, 0.0), (0.0, 80.0), (100.0, 60.0), (100.0, 100.0)));
        near(h, Point::new(0.0, 60.0), 1e-9);
        near(g, Point::new(100.0, 40.0), 1e-9);
    }

    #[test]
    fn what_goes_on_from_a_stem_still_does() {
        // An arch: a stem, then a round.
        let was = read(&BezPath::from_svg("M0 0 V100 C0 155 45 200 100 200").unwrap(), true).remove(0);
        let mut now = was.clone();
        now.nodes[0].p.x = -50.0;
        now.follow(&was);
        let (h, _) = now.nodes[1].out.unwrap();
        assert!(tangent(&now.seg(0), true).dot(tangent(&now.seg(1), false)) > 0.99999);
        assert!((h.distance(now.nodes[1].p) - 55.0).abs() < 1e-6);
        // Unless each side is to go its own way.
        let mut now = was.clone();
        now.nodes[1].hand = Hand::Free;
        now.nodes[0].p.x = -50.0;
        now.follow(&was);
        near(now.nodes[1].out.unwrap().0, Point::new(0.0, 155.0), 1e-9);
    }

    #[test]
    fn an_open_end_goes_on_as_round_as_it_came() {
        let mut c = read(&BezPath::from_svg("M100 0 C100 10 80 60 70.71 70.71 C60 80 10 100 0 100").unwrap(), true).remove(0);
        for n in &mut c.nodes { n.hand = Hand::Auto; }
        c.relax(0..3);
        for i in 0..2 { for t in [0.3, 0.7] { let r = c.seg(i).eval(t).to_vec2().hypot(); assert!((r - 100.0).abs() < 0.1, "{r}"); } }
    }
}

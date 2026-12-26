//! What can be done to a shape without touching its points: a thickness along it, more or less of it all
//! around. And what makes points: a hand that draws, and a knife.

use crate::outline::{self, Contour, Node, Outline};
use crate::sketch::{combine, whole};
use kurbo::{Affine, BezPath, CubicBez, Join, ParamCurve, ParamCurveDeriv, Point, Stroke, StrokeOpts, Vec2};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cap { #[default] Flat, Round, Square }

/// A stroke along a path, as a pen makes it: `width` one way and a share of it the other, held at an angle.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Line { pub width: f64, /// How thick the pen is across, 1 being round.
    pub thin: f64, pub angle: f64, pub cap: Cap, /// Its corners, sharp or round.
    pub round: bool }

impl Default for Line { fn default() -> Line { Line { width: 80.0, thin: 1.0, angle: 30.0, cap: Cap::Flat, round: false } } }

impl Line {
    fn along(&self, o: &[Contour]) -> BezPath {
        // Seen from the pen it is round. So the path is turned and stretched until it is, and back afterwards.
        let to = if self.thin < 0.999 { Affine::scale_non_uniform(1.0, 1.0 / self.thin.max(0.05)) * Affine::rotate(-self.angle.to_radians()) } else { Affine::IDENTITY };
        let style = Stroke::new(self.width.max(1.0)).with_miter_limit(4.0).with_join(if self.round { Join::Round } else { Join::Miter })
            .with_caps(match self.cap { Cap::Flat => kurbo::Cap::Butt, Cap::Round => kurbo::Cap::Round, Cap::Square => kurbo::Cap::Square });
        o.iter().map(|c| to.inverse() * kurbo::stroke(to * c.path(), &style, &StrokeOpts::default(), 0.1)).map(|p| whole(&p)).reduce(|a, b| combine(&a, &b, 0, &mut vec![])).unwrap_or_default()
    }
}

/// The shape the points and everything done to them come to.
pub fn finish(o: &[Contour], line: Option<&Line>, grow: f64) -> Outline {
    let soft = outline::softened(o);
    if line.is_none() && grow == 0.0 { return soft; }
    let mut p = line.map_or_else(|| outline::path(&soft), |l| l.along(&soft));
    if grow != 0.0 {
        let edge = whole(&kurbo::stroke(p.clone(), &Stroke::new(grow.abs() * 2.0).with_miter_limit(4.0).with_join(Join::Miter), &StrokeOpts::default(), 0.1));
        p = combine(&p, &edge, if grow > 0.0 { 0 } else { 1 }, &mut vec![]);
    }
    outline::from_path(&p)
}

/// A shape in two, along a line that is taken to go on at both ends. Nothing when the line misses it.
pub fn cut(o: &[Contour], a: Point, b: Point) -> Option<[Outline; 2]> {
    let d = b - a;
    if d.hypot() < 1e-6 || o.is_empty() { return None; }
    let (u, far) = (d.normalize(), 20000.0);
    let v = Vec2::new(-u.y, u.x);
    let half = |side: Vec2| { let mut p = BezPath::new(); p.move_to(a - u * far); p.line_to(a + u * far); p.line_to(a + u * far + side * far); p.line_to(a - u * far + side * far); p.close_path(); p };
    let whole = outline::path(o);
    let [x, y] = [v, -v].map(|s| outline::from_path(&combine(&whole, &half(s), 2, &mut vec![])).into_iter().filter(|c| c.area().abs() > 4.0).collect::<Outline>());
    (!x.is_empty() && !y.is_empty()).then_some([x, y])
}

/// What a hand drew, as few curves as stay within `near` of it. Comes back to its start when that was close.
pub fn fit(points: &[Point], near: f64) -> Option<Contour> {
    let mut p: Vec<Point> = vec![];
    for q in points { if p.last().is_none_or(|l| l.distance(*q) > near * 0.4) { p.push(*q); } }
    if p.len() < 2 { return None; }
    let long: f64 = p.windows(2).map(|w| w[0].distance(w[1])).sum();
    let open = p.len() < 6 || p[0].distance(p[p.len() - 1]) > (long * 0.06).min(near * 12.0);
    // A hand shakes: every point goes some of the way to the middle of the ones beside it.
    for _ in 0..3 { let q = p.clone(); for i in 1..p.len() - 1 { p[i] = q[i].lerp(q[i - 1].midpoint(q[i + 1]), 0.5); } }
    if !open { let first = p[0]; p.push(first); }
    // Corners stay corners: where it turns sharply over a short way.
    let n = p.len();
    let reach = |i: usize, back: bool| { let mut k = i; let mut d = 0.0; while d < near * 3.0 && if back { k > 0 } else { k + 1 < n } { let j = if back { k - 1 } else { k + 1 }; d += p[k].distance(p[j]); k = j; } p[k] };
    let turn = |i: usize| { let (a, b) = (p[i] - reach(i, true), reach(i, false) - p[i]); a.cross(b).atan2(a.dot(b)).abs() };
    let mut stops = vec![0];
    for i in 1..n - 1 { let t = turn(i); if t > 1.0 && (i.saturating_sub(4)..(i + 5).min(n - 1)).all(|k| k == 0 || turn(k) <= t) && i - stops[stops.len() - 1] > 2 { stops.push(i); } }
    stops.push(n - 1);
    let mut nodes = vec![];
    for w in stops.windows(2) {
        let run = &p[w[0]..=w[1]];
        let way = |a: Point, b: Point| if a.distance(b) > 1e-9 { (b - a).normalize() } else { Vec2::new(1.0, 0.0) };
        let k = run.len().min(4) - 1;
        curves(run, way(run[0], run[k]), way(run[run.len() - 1], run[run.len() - 1 - k]), near, 0, &mut nodes);
    }
    if open { nodes.push(Node::new(p[n - 1], None)); }
    Some(Contour { nodes, open })
}

/// Least squares, and in two where it is farthest off when that isn't near enough (Schneider, 1990).
pub(crate) fn curves(p: &[Point], u: Vec2, v: Vec2, near: f64, deep: usize, out: &mut Vec<Node>) {
    let (a, b) = (p[0], p[p.len() - 1]);
    let third = a.distance(b) / 3.0;
    if p.iter().all(|q| ((b - a).cross(*q - a) / (third * 3.0).max(1e-9)).abs() < near * 0.35) { out.push(Node::new(a, None)); return; }
    let mut ts = vec![0.0];
    for w in p.windows(2) { ts.push(ts[ts.len() - 1] + w[0].distance(w[1])); }
    let long = ts[ts.len() - 1];
    for t in &mut ts { *t /= long; }
    let mut c = CubicBez::new(a, a + u * third, b + v * third, b);
    let (mut worst, mut at) = (f64::MAX, p.len() / 2);
    for _ in 0..8 {
        let (mut aa, mut ab, mut bb, mut ya, mut yb) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for (q, &t) in p.iter().zip(&ts) {
            let w = 1.0 - t;
            let (b1, b2) = (3.0 * w * w * t, 3.0 * w * t * t);
            let rest = q.to_vec2() - a.to_vec2() * (w * w * w + b1) - b.to_vec2() * (b2 + t * t * t);
            let (ca, cb) = (u * b1, v * b2);
            aa += ca.dot(ca); ab += ca.dot(cb); bb += cb.dot(cb); ya += ca.dot(rest); yb += cb.dot(rest);
        }
        let k = aa * bb - ab * ab;
        let (mut la, mut lb) = if k.abs() > 1e-12 { ((ya * bb - yb * ab) / k, (yb * aa - ya * ab) / k) } else { (third, third) };
        if la < third * 0.05 || lb < third * 0.05 { (la, lb) = (third, third); }
        c = CubicBez::new(a, a + u * la, b + v * lb, b);
        let d = c.deriv();
        for (q, t) in p.iter().zip(ts.iter_mut()) { let g = d.eval(*t).to_vec2(); *t = (*t + (*q - c.eval(*t)).dot(g) / g.hypot2().max(1e-9)).clamp(0.0, 1.0); }
        (worst, at) = p.iter().zip(&ts).enumerate().map(|(i, (q, &t))| (q.distance(c.eval(t)), i)).fold((0.0, at), |m, x| if x.0 > m.0 { x } else { m });
        if worst < near { break; }
    }
    if worst < near || p.len() < 5 || deep > 12 { out.push(Node::new(a, Some((c.p1, c.p2)))); return; }
    let at = at.clamp(2, p.len() - 3);
    let way = p[at + 1] - p[at - 1];
    let way = if way.hypot() > 1e-9 { way.normalize() } else { u };
    curves(&p[..=at], u, -way, near, deep + 1, out);
    curves(&p[at..], way, v, near, deep + 1, out);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::outline::{bounds, corners, from_path, read, softened, Bend};
    use std::f64::consts::PI;

    fn square(s: f64) -> Outline { from_path(&BezPath::from_svg(&format!("M0 0 H{s} V{s} H0 Z")).unwrap()) }
    fn area(o: &[Contour]) -> f64 { o.iter().map(Contour::area).sum() }
    fn all(mut o: Outline, soft: f64, bend: Bend) -> Outline { for n in o.iter_mut().flat_map(|c| &mut c.nodes) { n.soft = soft; n.bend = bend; } o }

    #[test]
    fn corners_of_every_kind_take_what_they_should() {
        let r = 20.0;
        for (bend, gone) in [(Bend::Round, r * r * (4.0 - PI)), (Bend::Straight, 2.0 * r * r), (Bend::Scoop, PI * r * r), (Bend::Notch, 4.0 * r * r)] {
            let o = softened(&all(square(100.0), r, bend));
            assert!((10000.0 - area(&o) - gone).abs() < 3.0, "{bend:?} {}", 10000.0 - area(&o));
            assert!((bounds(&o).unwrap().width() - 100.0).abs() < 1e-6);
        }
        // Too large for the side, two corners share it: a square turns into a circle, and no further.
        let o = softened(&all(square(100.0), 500.0, Bend::Round));
        assert!((area(&o) - PI * 2500.0).abs() < 60.0, "{}", area(&o));
        assert_eq!(softened(&square(100.0)), square(100.0));
    }

    #[test]
    fn a_corner_between_curves_is_smooth_too() {
        // Half a round on a flat side.
        let mut o = from_path(&BezPath::from_svg("M0 0 H200 C200 110 0 110 0 0 Z").unwrap());
        o[0].nodes[0].soft = 15.0;
        o[0].nodes[1].soft = 15.0;
        let s = softened(&o);
        let c = &s[0];
        for i in 0..c.len() {
            let turn = outline::tangent(&c.seg((i + c.len() - 1) % c.len()), true).cross(outline::tangent(&c.seg(i), false));
            assert!(turn.abs() < 0.03, "{i} {turn}");
        }
        assert!(area(&s) < area(&o) && area(&s) > area(&o) * 0.93);
    }

    #[test]
    fn corners_are_kept_beside_the_path() {
        let mut l = crate::Layer::new("Box", &all(square(100.0), 12.0, Bend::Scoop), crate::Mode::Add);
        assert_eq!(corners(&l.outline()).len(), 4);
        let again: crate::Layer = serde_json::from_str(&serde_json::to_string(&l).unwrap()).unwrap();
        assert_eq!(again, l);
        l.grow = 10.0;
        assert_eq!(bounds(&l.shape()).unwrap().width().round(), 120.0);
        l.grow = -10.0;
        assert_eq!(bounds(&l.shape()).unwrap().width().round(), 80.0);
    }

    #[test]
    fn a_line_has_a_thickness_and_a_pen_an_angle() {
        let up = read(&BezPath::from_svg("M0 0 V500").unwrap(), true);
        assert!(up[0].open && up[0].len() == 2);
        let l = Line { width: 80.0, ..Line::default() };
        let o = finish(&up, Some(&l), 0.0);
        assert!((area(&o).abs() - 40000.0).abs() < 1.0);
        // A pen held level: full width going up, next to nothing going across.
        let pen = Line { thin: 0.2, angle: 0.0, ..l };
        let across = read(&BezPath::from_svg("M0 0 H500").unwrap(), true);
        assert!((bounds(&finish(&up, Some(&pen), 0.0)).unwrap().width() - 80.0).abs() < 0.5);
        assert!((bounds(&finish(&across, Some(&pen), 0.0)).unwrap().height() - 16.0).abs() < 0.5);
        // One that crosses itself has no hole where it does.
        let x = read(&BezPath::from_svg("M0 0 L300 300 L300 0 L0 300").unwrap(), true);
        assert!(area(&finish(&x, Some(&l), 0.0)).abs() > 60000.0);
        // Round and closed: a ring.
        let ring = finish(&from_path(&kurbo::Shape::to_path(&kurbo::Circle::new((0.0, 0.0), 200.0), 0.1)), Some(&l), 0.0);
        assert_eq!(ring.len(), 2);
        let ring = outline::tidy(&ring, 700.0);
        assert!((area(&ring) - PI * 2.0 * 200.0 * 80.0).abs() < 200.0);
        assert!(ring.iter().all(|c| c.len() <= 8), "{:?}", ring.iter().map(Contour::len).collect::<Vec<_>>());
    }

    #[test]
    fn a_knife_loses_nothing() {
        let [a, b] = cut(&square(100.0), Point::new(-10.0, 0.0), Point::new(110.0, 100.0)).unwrap();
        assert!((area(&a).abs() + area(&b).abs() - 10000.0).abs() < 1.0 && area(&a).abs() > 3000.0);
        assert!(cut(&square(100.0), Point::new(0.0, 200.0), Point::new(100.0, 200.0)).is_none());
    }

    #[test]
    fn a_hand_gets_few_points() {
        let shaky = |i: usize| ((i * 7919) % 13) as f64 / 13.0 * 2.0 - 1.0;
        let arc: Vec<Point> = (0..120).map(|i| { let a = PI * i as f64 / 119.0; Point::new(200.0 * a.cos() + shaky(i), 200.0 * a.sin() + shaky(i + 5)) }).collect();
        let c = fit(&arc, 4.0).unwrap();
        assert!(c.open && c.len() <= 5, "{}", c.len());
        for i in 0..c.sides() { for k in 0..=10 { let q = c.seg(i).eval(k as f64 / 10.0); assert!((q.to_vec2().hypot() - 200.0).abs() < 7.0, "{q:?}"); } }
        // Back to where it began, it closes. A corner stays one.
        let ring: Vec<Point> = (0..200).map(|i| { let a = 2.0 * PI * i as f64 / 199.0; Point::new(200.0 * a.cos(), 200.0 * a.sin()) }).collect();
        assert!(!fit(&ring, 4.0).unwrap().open);
        let corner: Vec<Point> = (0..60).map(|i| if i < 30 { Point::new(0.0, i as f64 * 10.0) } else { Point::new((i - 30) as f64 * 10.0, 300.0) }).collect();
        let c = fit(&corner, 4.0).unwrap();
        assert!(c.nodes.iter().any(|n| n.p.distance(Point::new(0.0, 295.0)) < 14.0), "{c:?}");
    }
}

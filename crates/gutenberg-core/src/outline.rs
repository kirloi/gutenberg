//! Outlines as nodes joined by lines or cubics. Ink is always on the left of the direction of
//! travel (y up): outsides run anticlockwise, holes clockwise.

use kurbo::{BezPath, CubicBez, ParamCurve, ParamCurveDeriv, ParamCurveExtrema, PathEl, Point, Rect, Shape, Vec2};

/// A point on the outline, and how it is joined to the next: `None` is a straight line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Node {
    pub p: Point,
    pub out: Option<(Point, Point)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Contour {
    pub nodes: Vec<Node>,
}

pub type Outline = Vec<Contour>;

impl Contour {
    pub fn len(&self) -> usize { self.nodes.len() }
    pub fn is_empty(&self) -> bool { self.nodes.is_empty() }

    /// The piece from node `i` to the next. A line is a cubic with its handles at the thirds.
    pub fn seg(&self, i: usize) -> CubicBez {
        let a = self.nodes[i];
        let b = self.nodes[(i + 1) % self.len()].p;
        match a.out {
            Some((c1, c2)) => CubicBez::new(a.p, c1, c2, b),
            None => CubicBez::new(a.p, a.p.lerp(b, 1.0 / 3.0), a.p.lerp(b, 2.0 / 3.0), b),
        }
    }

    pub fn is_line(&self, i: usize) -> bool { self.nodes[i].out.is_none() }

    pub fn path(&self) -> BezPath {
        let mut path = BezPath::new();
        if self.is_empty() { return path; }
        path.move_to(self.nodes[0].p);
        for (i, node) in self.nodes.iter().enumerate() {
            let next = self.nodes[(i + 1) % self.len()].p;
            match node.out {
                Some((a, b)) => path.curve_to(a, b, next),
                None if i + 1 < self.len() => path.line_to(next),
                None => {}
            }
        }
        path.close_path();
        path
    }

    /// Positive for an outside.
    pub fn area(&self) -> f64 { self.path().area() }
    pub fn bounds(&self) -> Rect { self.path().bounding_box() }

    pub fn map(&self, f: impl Fn(Point) -> Point) -> Contour {
        Contour { nodes: self.nodes.iter().map(|n| Node { p: f(n.p), out: n.out.map(|(a, b)| (f(a), f(b))) }).collect() }
    }

    pub fn reversed(&self) -> Contour {
        let n = self.len();
        Contour {
            nodes: (0..n).map(|k| {
                let i = (n - k) % n;
                let before = (i + n - 1) % n;
                Node { p: self.nodes[i].p, out: self.nodes[before].out.map(|(a, b)| (b, a)) }
            }).collect(),
        }
    }

    /// The outline as short straight pieces, for measuring.
    pub fn flat(&self, steps: usize) -> Vec<Point> {
        let mut points = vec![];
        for i in 0..self.len() {
            if self.is_line(i) { points.push(self.nodes[i].p); continue; }
            let s = self.seg(i);
            points.extend((0..steps).map(|k| s.eval(k as f64 / steps as f64)));
        }
        points
    }
}

pub fn path(outline: &[Contour]) -> BezPath {
    outline.iter().flat_map(|c| c.path().elements().to_vec()).collect()
}

pub fn bounds(outline: &[Contour]) -> Option<Rect> {
    outline.iter().filter(|c| !c.is_empty()).map(Contour::bounds).reduce(|a, b| a.union(b))
}

pub fn map(outline: &[Contour], f: impl Fn(Point) -> Point + Copy) -> Outline {
    outline.iter().map(|c| c.map(f)).collect()
}

pub fn from_path(path: &BezPath) -> Outline {
    let mut all: Outline = vec![];
    let mut now = Contour::default();
    let mut end = Point::ZERO;
    let mut finish = |c: &mut Contour| {
        let mut c = std::mem::take(c);
        // The last node repeats the first when the path came back by itself.
        if c.len() > 1 && c.nodes[0].p.distance(c.nodes[c.len() - 1].p) < 1e-6 && c.nodes[c.len() - 1].out.is_none() { c.nodes.pop(); }
        if c.len() > 1 { all.push(c); }
    };
    for el in path.elements() {
        match *el {
            PathEl::MoveTo(p) => { finish(&mut now); now.nodes.push(Node { p, out: None }); end = p; }
            PathEl::LineTo(p) => { now.nodes.push(Node { p, out: None }); end = p; }
            PathEl::QuadTo(q, p) => {
                now.nodes.last_mut().unwrap().out = Some((end.lerp(q, 2.0 / 3.0), p.lerp(q, 2.0 / 3.0)));
                now.nodes.push(Node { p, out: None }); end = p;
            }
            PathEl::CurveTo(a, b, p) => {
                now.nodes.last_mut().unwrap().out = Some((a, b));
                now.nodes.push(Node { p, out: None }); end = p;
            }
            PathEl::ClosePath => finish(&mut now),
        }
    }
    finish(&mut now);
    all
}

/// Makes a drawing ready for the weights: no doubled or needless points, curves split at their
/// extremes, and the right direction. `size` is the height of a capital, which sets what is small.
pub fn tidy(outline: &[Contour], size: f64) -> Outline {
    let small = size * 0.002;
    let mut clean: Outline = outline.iter().map(|c| fuse(&split_extremes(&weld(c, small)), size * 0.0025)).filter(|c| c.len() >= 2 && c.area().abs() > small * size).collect();
    // How many others a contour sits in tells whether it is a hole.
    let flats: Vec<_> = clean.iter().map(|c| c.flat(8)).collect();
    let depth: Vec<usize> = (0..clean.len()).map(|i| {
        let p = clean[i].seg(0).eval(0.5);
        (0..clean.len()).filter(|&j| j != i && clean[j].area().abs() > clean[i].area().abs() && inside(&flats[j], p)).count()
    }).collect();
    for (c, d) in clean.iter_mut().zip(depth) {
        if (c.area() > 0.0) != (d % 2 == 0) { *c = c.reversed(); }
    }
    clean
}

fn inside(flat: &[Point], p: Point) -> bool {
    let mut odd = false;
    for i in 0..flat.len() {
        let (a, b) = (flat[i], flat[(i + 1) % flat.len()]);
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) { odd = !odd; }
    }
    odd
}

fn weld(c: &Contour, small: f64) -> Contour {
    let mut nodes: Vec<Node> = vec![];
    for i in 0..c.len() {
        let mut n = c.nodes[i];
        let next = c.nodes[(i + 1) % c.len()].p;
        if n.p.distance(next) < small && c.len() > 2 { continue; }
        if let Some((a, b)) = n.out {
            // A curve that is really a line.
            let d = next - n.p;
            let off = |q: Point| (d.cross(q - n.p) / d.hypot().max(1e-9)).abs();
            let along = |q: Point| (q - n.p).dot(d) / d.hypot2().max(1e-9);
            if off(a) < small * 0.25 && off(b) < small * 0.25 && (-0.01..=1.01).contains(&along(a)) && (-0.01..=1.01).contains(&along(b)) { n.out = None; }
        }
        nodes.push(n);
    }
    // Points in the middle of a straight line.
    loop {
        let n = nodes.len();
        if n < 4 { break; }
        let Some(i) = (0..n).find(|&i| {
            let (a, b, d) = (nodes[(i + n - 1) % n], nodes[i], nodes[(i + 1) % n].p);
            a.out.is_none() && b.out.is_none() && {
                let (u, v) = (b.p - a.p, d - b.p);
                u.dot(v) > 0.0 && u.cross(v).abs() / (d - a.p).hypot().max(1e-9) < small * 0.25
            }
        }) else { break };
        nodes.remove(i);
    }
    Contour { nodes }
}

fn split_extremes(c: &Contour) -> Contour {
    let mut nodes = vec![];
    for i in 0..c.len() {
        if c.is_line(i) { nodes.push(c.nodes[i]); continue; }
        let s = c.seg(i);
        let mut cuts = vec![0.0];
        for t in s.extrema() {
            if t > 0.04 && t < 0.96 && t - cuts.last().unwrap() > 0.04 { cuts.push(t); }
        }
        cuts.push(1.0);
        for w in cuts.windows(2) {
            let part = s.subsegment(w[0]..w[1]);
            nodes.push(Node { p: part.p0, out: Some((part.p1, part.p2)) });
        }
    }
    Contour { nodes }
}

/// Joins pieces of one round back into one curve, where that changes nothing visible. Fonts and PDFs often
/// come with a round cut in many pieces, which are hard to edit and go lumpy in other weights.
fn fuse(c: &Contour, near: f64) -> Contour {
    let n = c.len();
    let stop = |i: usize| {
        let h = (i + n - 1) % n;
        if c.is_line(i) || c.is_line(h) { return true; }
        let (a, b) = (tangent(&c.seg(h), true), tangent(&c.seg(i), false));
        a.dot(b) < 0.0 || a.cross(b).abs() > 0.06 || b.x.abs() < 0.03 || b.y.abs() < 0.03
    };
    let Some(first) = (0..n).find(|&i| stop(i)) else { return c.clone() };
    let mut nodes = vec![];
    let mut i = 0;
    while i < n {
        let at = (first + i) % n;
        let mut many = 1;
        while i + many < n && !stop((at + many) % n) { many += 1; }
        // The longest runs first.
        let mut k = 0;
        while k < many {
            let mut take = many - k;
            loop {
                let from = (at + k) % n;
                if take == 1 { nodes.push(c.nodes[from]); break; }
                if let Some(h) = one_curve(c, from, take, near) { nodes.push(Node { p: c.nodes[from].p, out: Some(h) }); break; }
                take -= 1;
            }
            k += take;
        }
        i += many;
    }
    Contour { nodes }
}

/// One curve in place of `take` pieces, if it stays `near` them. Least squares for the two handle lengths.
fn one_curve(c: &Contour, from: usize, take: usize, near: f64) -> Option<(Point, Point)> {
    let n = c.len();
    let segs: Vec<CubicBez> = (0..take).map(|k| c.seg((from + k) % n)).collect();
    let (a, b) = (segs[0].p0, segs[take - 1].p3);
    let (u, v) = (tangent(&segs[0], false), tangent(&segs[take - 1], true));
    if u.dot(v) < -0.2 { return None; }
    let points: Vec<Point> = segs.iter().flat_map(|s| (0..8).map(|k| s.eval(k as f64 / 8.0))).chain([b]).collect();
    let mut at = vec![0.0];
    for w in points.windows(2) { at.push(at.last().unwrap() + w[0].distance(w[1])); }
    let long = *at.last().unwrap();
    if long < 1e-9 { return None; }
    let mut ts: Vec<f64> = at.iter().map(|d| d / long).collect();
    let mut curve = CubicBez::new(a, a, b, b);
    for _ in 0..12 {
        let (mut aa, mut ab, mut bb, mut ya, mut yb) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for (p, &t) in points.iter().zip(&ts) {
            let w = 1.0 - t;
            let (b1, b2) = (3.0 * w * w * t, 3.0 * w * t * t);
            let base = a.to_vec2() * (w * w * w + b1) + b.to_vec2() * (b2 + t * t * t);
            let rest = p.to_vec2() - base;
            let (ca, cb) = (u * b1, -v * b2);
            aa += ca.dot(ca); ab += ca.dot(cb); bb += cb.dot(cb);
            ya += ca.dot(rest); yb += cb.dot(rest);
        }
        let k = aa * bb - ab * ab;
        if k.abs() < 1e-12 { return None; }
        let (la, lb) = ((ya * bb - yb * ab) / k, (yb * aa - ya * ab) / k);
        if la < long * 0.02 || lb < long * 0.02 { return None; }
        curve = CubicBez::new(a, a + u * la, b - v * lb, b);
        // Each point moves to the nearest place on the curve.
        let d = curve.deriv();
        for (p, t) in points.iter().zip(ts.iter_mut()) {
            let g = d.eval(*t).to_vec2();
            *t = (*t + (*p - curve.eval(*t)).dot(g) / g.hypot2().max(1e-9)).clamp(0.0, 1.0);
        }
    }
    points.iter().zip(&ts).all(|(p, &t)| p.distance(curve.eval(t)) < near).then_some((curve.p1, curve.p2))
}

/// Direction of a piece at its start or end, even when a handle sits on its point.
pub fn tangent(s: &CubicBez, at_end: bool) -> Vec2 {
    let t = if at_end { s.p3 - s.p2 } else { s.p1 - s.p0 };
    let v = if t.hypot() > 1e-3 { t } else {
        let t = if at_end { s.p3 - s.p1 } else { s.p2 - s.p0 };
        if t.hypot() > 1e-3 { t } else { s.p3 - s.p0 }
    };
    if v.hypot() > 1e-9 { v.normalize() } else { Vec2::new(1.0, 0.0) }
}

pub fn direction(s: &CubicBez, t: f64) -> Vec2 {
    let d = s.deriv().eval(t).to_vec2();
    if d.hypot() > 1e-6 { d.normalize() } else { tangent(s, t > 0.5) }
}

/// Straight pieces of a whole glyph, for casting rays and slicing.
pub struct Ink(Vec<(Point, Point)>);

impl Ink {
    pub fn new(outline: &[Contour]) -> Ink {
        Ink(outline.iter().flat_map(|c| {
            let f = c.flat(12);
            (0..f.len()).map(|i| (f[i], f[(i + 1) % f.len()])).collect::<Vec<_>>()
        }).collect())
    }

    /// How far from `p` towards `d` until the outline is met again.
    pub fn ray(&self, p: Point, d: Vec2) -> Option<f64> {
        let mut best: Option<f64> = None;
        for &(a, b) in &self.0 {
            let e = b - a;
            let k = d.cross(e);
            if k.abs() < 1e-9 { continue; }
            let w = a - p;
            let (t, u) = (w.cross(e) / k, w.cross(d) / k);
            if t > 1.0 && (-1e-9..=1.0 + 1e-9).contains(&u) && best.is_none_or(|x| t < x) { best = Some(t); }
        }
        best
    }

    /// Where the ink starts and stops along a horizontal (`across`) or vertical line.
    pub fn runs(&self, at: f64, across: bool) -> Vec<(f64, f64)> {
        let (get, other): (fn(Point) -> f64, fn(Point) -> f64) = if across { (|p| p.y, |p| p.x) } else { (|p| p.x, |p| p.y) };
        let mut hits: Vec<(f64, i32)> = self.0.iter().filter_map(|&(a, b)| {
            let (u, v) = (get(a), get(b));
            ((u <= at) != (v <= at)).then(|| (other(a) + (at - u) / (v - u) * (other(b) - other(a)), if v > u { 1 } else { -1 }))
        }).collect();
        hits.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut wind, mut start, mut runs) = (0, 0.0, vec![]);
        for (x, d) in hits {
            if wind == 0 { start = x; }
            wind += d;
            if wind == 0 && x - start > 0.5 { runs.push((start, x)); }
        }
        runs
    }
}

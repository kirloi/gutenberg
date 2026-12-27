//! Versions of a family: outlined, with a line inside, with a shadow, as blocks, as a stencil. Made from the
//! finished letters, each weight by itself, because what is left after cutting has other points in each.

use crate::family::Shape;
use crate::outline::{self, Contour, Ink, Outline};
use crate::sketch::{combine, whole};
use kurbo::{Affine, BezPath, CubicBez, Join, ParamCurve, ParamCurveExtrema, Point, Stroke, StrokeOpts, Vec2};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Kind { #[default] Plain, Outline, Inline, Shadow, Block, Stencil }
pub const KINDS: [Kind; 6] = [Kind::Plain, Kind::Outline, Kind::Inline, Kind::Shadow, Kind::Block, Kind::Stencil];

impl Kind {
    pub fn name(self) -> &'static str { match self { Kind::Plain => "Plain", Kind::Outline => "Outline", Kind::Inline => "Inline", Kind::Shadow => "Shadow", Kind::Block => "3D", Kind::Stencil => "Stencil" } }
}

/// What every version is made with. Each looks only at its own numbers.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Effects {
    /// How thick the line around a letter is.
    pub line: f64,
    /// How wide the line inside its strokes is.
    pub inline: f64,
    /// How far shadows and blocks go, and which way, in degrees.
    pub far: f64,
    pub angle: f64,
    /// The white between a letter and what is behind it.
    pub gap: f64,
    /// The letter itself is left white.
    pub hollow: bool,
    /// How wide the bridges of a stencil are, and which way they run: 90 is up and down.
    pub bridge: f64,
    pub tilt: f64,
}
impl Default for Effects { fn default() -> Self { Effects { line: 20.0, inline: 16.0, far: 60.0, angle: -45.0, gap: 14.0, hollow: false, bridge: 34.0, tilt: 90.0 } } }

/// A shape that covers `by` more all around, or less.
fn grow(p: &BezPath, by: f64) -> BezPath {
    if by.abs() < 0.05 { return p.clone(); }
    let edge = whole(&kurbo::stroke(p.clone(), &Stroke::new(by.abs() * 2.0).with_miter_limit(3.0).with_join(Join::Miter), &StrokeOpts::default(), 0.2));
    combine(p, &edge, if by > 0.0 { 0 } else { 1 }, &mut vec![])
}

/// Everywhere the shape passes on its way along `v`.
fn sweep(o: &[Contour], v: Vec2) -> BezPath {
    let turn = Affine::rotate(-v.atan2());
    let mut all = outline::path(o);
    all.extend((Affine::translate(v) * outline::path(o)).elements().iter().copied());
    for c in o {
        for i in 0..c.len() {
            let s = c.seg(i);
            // In pieces that don't turn back on the way, so that none crosses itself.
            let mut at = vec![0.0];
            if !c.is_line(i) { at.extend(CubicBez::extrema(&(turn * s))); }
            at.push(1.0);
            for w in at.windows(2) {
                if w[1] - w[0] < 1e-6 { continue; }
                let k = s.subsegment(w[0]..w[1]);
                let mut p = BezPath::new();
                p.move_to(k.p0);
                if c.is_line(i) { p.line_to(k.p3); } else { p.curve_to(k.p1, k.p2, k.p3); }
                p.line_to(k.p3 + v);
                if c.is_line(i) { p.line_to(k.p0 + v); } else { p.curve_to(k.p2 + v, k.p1 + v, k.p0 + v); }
                p.close_path();
                let a = kurbo::Shape::area(&p);
                if a.abs() < 0.5 { continue; }
                all.extend(if a > 0.0 { p } else { p.reverse_subpaths() }.elements().iter().copied());
            }
        }
    }
    whole(&all)
}

/// Bridges to what is inside each hole: a cut on both sides of it, as far as the ink there goes.
fn bridges(o: &[Contour], wide: f64, tilt: f64) -> BezPath {
    let ink = Ink::new(o);
    let d = Vec2::from_angle(tilt.to_radians());
    let n = Vec2::new(-d.y, d.x) * (wide / 2.0);
    let mut all = BezPath::new();
    for hole in o.iter().filter(|c| c.area() < 0.0) {
        let mid = hole.bounds().center();
        for d in [d, -d] {
            // Where the ink ends is not the same on both sides of a cut through a curve.
            let end = [n, Vec2::ZERO, -n].into_iter().filter_map(|n| { let a = ink.ray(mid + n, d)?; Some(a + ink.ray(mid + n + d * (a + 0.01), d)?) }).fold(0.0, f64::max);
            if end <= 0.0 { continue; }
            let mut p = BezPath::new();
            let far = mid + d * (end + 1.0);
            for (i, q) in [mid - n, far - n, far + n, mid + n].into_iter().enumerate() { if i == 0 { p.move_to(q); } else { p.line_to(q); } }
            p.close_path();
            all.extend(if kurbo::Shape::area(&p) > 0.0 { p } else { p.reverse_subpaths() }.elements().iter().copied());
        }
    }
    whole(&all)
}

impl Effects {
    fn way(&self) -> Vec2 { Vec2::from_angle(self.angle.to_radians()) * self.far }

    /// The room a version needs beside every letter, at the left and at the right, so that the white between
    /// letters stays what it was.
    pub fn room(&self, kind: Kind) -> (f64, f64) {
        match kind {
            Kind::Outline => (self.line, self.line),
            Kind::Shadow | Kind::Block => { let x = self.way().x; ((-x).max(0.0), x.max(0.0)) }
            _ => (0.0, 0.0),
        }
    }

    /// `stroke` is how thick the thinner strokes of this weight are.
    pub fn on(&self, kind: Kind, s: &Shape, stroke: f64) -> Shape { self.on_as(kind, s, stroke, 700.0) }
    /// `size` says what is small enough to leave out, as for `outline::tidy`.
    pub fn on_as(&self, kind: Kind, s: &Shape, stroke: f64, size: f64) -> Shape {
        let (left, right) = self.room(kind);
        let advance = s.advance + left + right;
        if s.outline.is_empty() || kind == Kind::Plain { return Shape { outline: s.outline.clone(), advance }; }
        // A letter with its accent, and one that lies over itself, is one shape.
        let p = whole(&outline::path(&s.outline));
        let none = &mut vec![];
        let made = match kind {
            Kind::Plain => p,
            Kind::Outline => combine(&grow(&p, self.line), &p, 1, none),
            Kind::Inline => {
                // What is left of the thinner strokes when that much is taken off all around.
                let w = self.inline.min(stroke * 0.42);
                combine(&p, &grow(&p, (w - stroke) / 2.0), 1, none)
            }
            Kind::Shadow | Kind::Block => {
                let behind = if kind == Kind::Block { sweep(&outline::from_path(&p), self.way()) } else { Affine::translate(self.way()) * p.clone() };
                if self.hollow { combine(&behind, &p, 1, none) } else { let cut = combine(&behind, &grow(&p, self.gap), 1, none); combine(&cut, &p, 0, none) }
            }
            Kind::Stencil => { let b = bridges(&outline::from_path(&p), self.bridge, self.tilt); if b.elements().is_empty() { p } else { combine(&p, &b, 1, none) } }
        };
        let o: Outline = outline::tidy(&outline::from_path(&made), size);
        Shape { outline: outline::map(&o, |p: Point| p + Vec2::new(left, 0.0)), advance }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kurbo::{Rect, Shape as _};

    fn frame() -> Shape { Shape { outline: outline::tidy(&outline::from_path(&{ let mut p = Rect::new(50.0, 0.0, 450.0, 700.0).to_path(0.1); p.extend(Rect::new(150.0, 100.0, 350.0, 600.0).to_path(0.1).elements().iter().copied()); p }), 700.0), advance: 500.0 } }
    fn area(s: &Shape) -> f64 { s.outline.iter().map(|c| c.area()).sum() }

    #[test]
    fn each_version_covers_what_it_says() {
        let (e, s) = (Effects { angle: 0.0, far: 40.0, gap: 0.0, line: 10.0, inline: 20.0, bridge: 30.0, ..Effects::default() }, frame());
        let near = |k: Kind, e: &Effects, want: f64| { let a = area(&e.on(k, &s, 100.0)); assert!((a - want).abs() < want * 0.01, "{k:?}: {a} and not {want}"); };
        let ink = 400.0 * 700.0 - 200.0 * 500.0;
        near(Kind::Plain, &e, ink);
        near(Kind::Outline, &e, 420.0 * 720.0 - 400.0 * 700.0 + 200.0 * 500.0 - 180.0 * 480.0);
        // A line 20 wide in the middle of strokes 100 wide.
        near(Kind::Inline, &e, ink - (320.0 * 620.0 - 280.0 * 580.0));
        near(Kind::Shadow, &e, ink + 40.0 * 700.0 + 40.0 * 500.0);
        near(Kind::Block, &e, ink + 40.0 * 700.0 + 40.0 * 500.0);
        near(Kind::Block, &Effects { hollow: true, ..e }, 40.0 * 700.0 + 40.0 * 500.0);
        near(Kind::Stencil, &e, ink - 30.0 * 100.0 * 2.0);
        assert_eq!(e.on(Kind::Stencil, &s, 100.0).outline.len(), 2);
        // The white between two letters is what it was.
        for k in KINDS { let o = e.on(k, &s, 100.0); let b = outline::bounds(&o.outline).unwrap(); assert!((b.x0 - 50.0).abs() < 0.3 && (o.advance - b.x1 - 50.0).abs() < 0.3, "{k:?} {b:?} {}", o.advance); }
    }
}

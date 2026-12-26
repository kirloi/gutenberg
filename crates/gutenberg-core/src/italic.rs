//! Italics from the upright letters. Slanting alone makes a round letter fat on one diagonal and thin on the
//! other, as if it was pushed over. So every edge goes back by what the slant did to the stroke at that place.

use crate::family::{Family, Shape};
use crate::outline::{tangent, Contour, Ink, Node, Outline};
use kurbo::{ParamCurve, Point, Vec2};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Italic {
    /// Whether the family has them.
    pub on: bool,
    /// In degrees, to the right.
    pub angle: f64,
    /// How much of what the slant does to strokes is put right.
    pub curves: f64,
}
impl Default for Italic { fn default() -> Italic { Italic { on: false, angle: 9.0, curves: 1.0 } } }

/// A letter slanted about half the height of the small ones, so that it stays in the middle of its room.
fn lean(o: &[Contour], t: f64, middle: f64, stem: f64, curves: f64) -> Outline {
    let ink = Ink::new(o);
    let to = |p: Point| Point::new(p.x + (p.y - middle) * t, p.y);
    let turned = |v: Vec2| Vec2::new(v.x + v.y * t, v.y);
    let left = |v: Vec2| Vec2::new(-v.y, v.x) / v.hypot().max(1e-9);
    // How far an edge goes into the ink, where it runs along `way`: half of what the stroke there gained.
    let back = |p: Point, way: Vec2| {
        let way = way / way.hypot().max(1e-9);
        let thick = ink.ray(p + left(way) * 0.5, left(way)).map_or(stem, |d| d + 0.5).min(stem * 1.6);
        thick / 2.0 * (1.0 / turned(way).hypot() - 1.0) * curves
    };
    o.iter().map(|c| {
        let n = c.len();
        let sides = c.sides();
        // At both ends of every side, and in its middle.
        let by: Vec<[f64; 3]> = (0..sides).map(|i| { let s = c.seg(i); let line = c.is_line(i); [0.06, 0.5, 0.94].map(|k| { let k = if line { 0.5 } else { k }; let a = s.eval((k - 0.03f64).max(0.0)); let b = s.eval((k + 0.03f64).min(1.0)); back(s.eval(k), b - a) }) }).collect();
        let moved: Vec<Vec2> = (0..n).map(|i| {
            let before = if i > 0 { Some(i - 1) } else if c.open { None } else { Some(n - 1) };
            let a = before.filter(|b| *b < sides).map(|b| (left(turned(tangent(&c.seg(b), true))), by[b][2]));
            let b = (i < sides).then(|| (left(turned(tangent(&c.seg(i), false))), by[i][0]));
            let v = match (a, b) {
                (Some((u, d)), Some((v, e))) => { let x = u.cross(v); if x.abs() < 0.2 { (u + v) / 2.0 * (d + e) / 2.0 } else { Vec2::new(d * v.y - e * u.y, e * u.x - d * v.x) / x } }
                (Some((u, d)), None) | (None, Some((u, d))) => u * d,
                _ => Vec2::ZERO,
            };
            // In a sharp corner a little goes a long way.
            if v.hypot() > stem * 0.2 { v / v.hypot() * stem * 0.2 } else { v }
        }).collect();
        let nodes = (0..n).map(|i| {
            let node = &c.nodes[i];
            let z = (i + 1) % n;
            let out = node.out.filter(|_| i < sides).map(|(a, b)| {
                let (p, q) = (to(node.p) + moved[i], to(c.nodes[z].p) + moved[z]);
                let (a, b) = (to(a) + moved[i], to(b) + moved[z]);
                // The middle has further to go than its ends. Longer or shorter handles take it there.
                let s = c.seg(i);
                let m = left(turned(s.eval(0.53) - s.eval(0.47)));
                let rest = by[i][1] - ((moved[i] + moved[z]) / 2.0).dot(m);
                let pull = 0.375 * ((a - p) + (b - q)).dot(m);
                let k = if pull.abs() > 1.0 { 1.0 + (rest / pull).clamp(-0.35, 0.35) } else { 1.0 };
                (p + (a - p) * k, q + (b - q) * k)
            });
            Node { p: to(node.p) + moved[i], out, ..*node }
        }).collect();
        Contour { nodes, open: c.open }
    }).collect()
}

impl Family {
    /// The same family in italics, with the same points, room and kerning.
    pub fn leaning(&self, i: &Italic) -> Family {
        let mut f = self.version(self.kind);
        f.italic = Some(i.angle);
        let t = i.angle.to_radians().tan();
        for g in f.glyphs.values_mut() { for (k, s) in g.masters.iter_mut().enumerate() { *s = Shape { outline: lean(&s.outline, t, self.metrics.x_height / 2.0, self.strokes[k], i.curves), advance: s.advance }; } }
        f
    }
}

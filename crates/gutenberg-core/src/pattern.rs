//! Patterns: what a shape is filled with in place of solid ink. Like a line's thickness it is kept beside the
//! points, so it can always be another one, or none.

use crate::family::FINE;
use crate::outline::{self, Contour, Outline};
use crate::sketch::{combine, on_grid, whole};
use kurbo::{Affine, BezPath, Circle, Join, Point, Rect, Shape as _, Stroke, StrokeOpts, Vec2};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Motif { #[default] Stripes, Waves, Grid, Checks, Dots, Rings, Rays }

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pattern {
    pub of: Motif,
    /// From one to the next, in units.
    pub step: f64,
    /// How much of it is ink, from 0 to 1.
    pub ink: f64,
    pub angle: f64,
    /// More ink towards one end and less towards the other, from -1 to 1.
    pub fade: f64,
    /// A solid line this thick along the inside of the edge, or none.
    pub edge: f64,
}
impl Default for Pattern { fn default() -> Pattern { Pattern { of: Motif::Stripes, step: 50.0, ink: 0.5, angle: 0.0, fade: 0.0, edge: 0.0 } } }

/// More than this many in one shape takes too long to cut while something is pulled.
const MOST: f64 = 3000.0;

fn polygon(points: &[Point]) -> BezPath {
    let mut p = BezPath::new();
    for (i, q) in points.iter().enumerate() { if i == 0 { p.move_to(*q); } else { p.line_to(*q); } }
    p.close_path();
    p
}

impl Pattern {
    /// The step it is made with: the one asked for, unless that is too fine for a shape this large.
    pub fn step_in(&self, b: Rect) -> f64 { self.step.max(4.0).max((b.width() * b.height() / MOST).sqrt()) }

    /// Shapes that cover `b` and never each other. For a grid they are the white between its lines.
    fn pieces(&self, b: Rect) -> Vec<BezPath> {
        let step = self.step_in(b);
        let far = b.width().hypot(b.height()) / 2.0 + step;
        let n = (far / step).ceil() as i64;
        // How far it goes along its own direction, so that a fade ends where the shape does.
        let turn = self.angle.to_radians();
        let reach = ((b.width() * turn.sin()).abs() + (b.height() * turn.cos()).abs()) / 2.0;
        let share = |at: f64| (self.ink * (1.0 + self.fade * at.clamp(-1.0, 1.0))).clamp(0.02, 0.96);
        let mut all: Vec<BezPath> = vec![];
        match self.of {
            Motif::Stripes => for k in -n..=n {
                let y = k as f64 * step;
                let t = step * share(y / reach) / 2.0;
                all.push(Rect::new(-far, y - t, far, y + t).to_path(0.1));
            },
            Motif::Waves => {
                let (half, high) = (step * 1.5, step * 0.45);
                let m = (far / half).ceil() as i64;
                for k in -n - 1..=n + 1 {
                    let y = k as f64 * step;
                    let t = step * share(y / reach) / 2.0;
                    let at = |i: i64| Point::new(i as f64 * half, y + if i.rem_euclid(2) == 0 { high } else { -high });
                    // From crest to trough is one curve, as near to a sine as a cubic comes.
                    let bend = |p: &mut BezPath, a: Point, b: Point| { let d = (b.x - a.x) * 0.3642; p.curve_to(Point::new(a.x + d, a.y), Point::new(b.x - d, b.y), b); };
                    let (up, down) = (Vec2::new(0.0, t), Vec2::new(0.0, -t));
                    let mut p = BezPath::new();
                    p.move_to(at(-m) + down);
                    for i in -m..m { bend(&mut p, at(i) + down, at(i + 1) + down); }
                    p.line_to(at(m) + up);
                    for i in (-m..m).rev() { bend(&mut p, at(i + 1) + up, at(i) + up); }
                    p.close_path();
                    all.push(p);
                }
            }
            Motif::Grid | Motif::Checks => for i in -n..=n { for k in -n..=n {
                if self.of == Motif::Checks && (i + k) % 2 != 0 { continue; }
                let c = Point::new(i as f64 * step, k as f64 * step);
                let s = share(c.y / reach);
                // Half of it ink is a chessboard, corner to corner.
                let side = step * if self.of == Motif::Grid { 1.0 - s } else { (2.0 * s).sqrt().min(1.0) };
                all.push(Rect::from_center_size(c, (side, side)).to_path(0.1));
            } },
            Motif::Dots => {
                let row = step * 3f64.sqrt() / 2.0;
                let m = (far / row).ceil() as i64;
                for k in -m..=m { for i in -n - 1..=n {
                    let c = Point::new((i as f64 + if k % 2 != 0 { 0.5 } else { 0.0 }) * step, k as f64 * row);
                    let r = (share(c.y / reach) * step * row / PI).sqrt().min(step * 0.485);
                    all.push(Circle::new(c, r).to_path(0.05));
                } }
            }
            Motif::Rings => for k in 0..=n {
                let r = k as f64 * step;
                let t = step * share(2.0 * r / far - 1.0) / 2.0;
                let mut p = Circle::new((0.0, 0.0), r + t).to_path(0.05);
                if r > t { p.extend(Circle::new((0.0, 0.0), r - t).to_path(0.05).reverse_subpaths().elements().iter().copied()); }
                all.push(p);
            },
            Motif::Rays => {
                let n = (PI * far / step).round().clamp(3.0, 180.0);
                let half = PI / n * share(0.0);
                // They stop short of the middle, where they would all be one point.
                let (near, out) = (step * 0.2, far * 1.0f64.max(1.0 / half.cos()));
                for i in 0..n as usize {
                    let a = i as f64 * 2.0 * PI / n;
                    let at = |r: f64, a: f64| Point::ZERO + Vec2::from_angle(a) * r;
                    all.push(polygon(&[at(near, a - half), at(out, a - half), at(out, a + half), at(near, a + half)]));
                }
            }
        }
        let to = Affine::translate(b.center().to_vec2()) * Affine::rotate(self.angle.to_radians());
        all.into_iter().map(|p| on_grid(&(to * p))).collect()
    }

    /// The part of a shape that the pattern leaves.
    pub fn on(&self, o: &[Contour]) -> Outline {
        let o = outline::tidy(o, FINE);
        let Some(b) = outline::bounds(&o).filter(|b| b.width() > 0.5 && b.height() > 0.5) else { return o };
        let shape = outline::path(&o);
        // What lies wholly inside or outside needs no cutting. That is nearly all of it, and cutting is slow.
        let sides: Vec<Rect> = o.iter().flat_map(|c| { let p = c.flat(12); (0..p.len()).map(|i| Rect::from_points(p[i], p[(i + 1) % p.len()]).inflate(1.0, 1.0)).collect::<Vec<_>>() }).collect();
        let (mut cut, mut kept) = (BezPath::new(), BezPath::new());
        for p in self.pieces(b) {
            let r = p.bounding_box();
            if r.x1 < b.x0 || r.x0 > b.x1 || r.y1 < b.y0 || r.y0 > b.y1 { continue; }
            if sides.iter().any(|s| s.x0 <= r.x1 && s.x1 >= r.x0 && s.y0 <= r.y1 && s.y1 >= r.y0) { cut.extend(p.elements().iter().copied()); }
            else if shape.winding(r.center()) % 2 != 0 { kept.extend(p.elements().iter().copied()); }
        }
        let none = &mut vec![];
        let mut made = if self.of == Motif::Grid { combine(&shape, &cut, 1, none) } else { combine(&shape, &cut, 2, none) };
        // Holes, in a grid: a second time over the same place is white again.
        made.extend(kept.elements().iter().copied());
        if self.edge > 0.0 {
            let line = whole(&kurbo::stroke(shape.clone(), &Stroke::new(self.edge * 2.0).with_miter_limit(4.0).with_join(Join::Miter), &StrokeOpts::default(), 0.1));
            made = combine(&made, &combine(&shape, &line, 2, none), 0, none);
        }
        if !none.is_empty() { return o; }
        outline::tidy(&outline::from_path(&made), FINE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub const ALL: [Motif; 7] = [Motif::Stripes, Motif::Waves, Motif::Grid, Motif::Checks, Motif::Dots, Motif::Rings, Motif::Rays];
    fn area(o: &[Contour]) -> f64 { o.iter().map(Contour::area).sum() }
    fn square(s: f64) -> Outline { outline::from_path(&Rect::new(0.0, 0.0, s, s).to_path(0.1)) }

    #[test]
    fn each_leaves_as_much_ink_as_it_says() {
        for of in ALL {
            for ink in [0.25, 0.5] {
                let a = area(&Pattern { of, ink, step: 30.0, ..Pattern::default() }.on(&square(600.0))) / 360000.0;
                let want = if of == Motif::Grid { 1.0 - (1.0 - ink) * (1.0 - ink) } else { ink };
                assert!((a - want).abs() < 0.035, "{of:?} at {ink}: {a}, not {want}");
            }
        }
    }

    #[test]
    fn it_stays_inside_the_shape_and_out_of_its_holes() {
        let mut ring = square(600.0);
        ring.push(outline::from_path(&Rect::new(200.0, 200.0, 400.0, 400.0).to_path(0.1))[0].reversed());
        for of in ALL {
            for angle in [0.0, 33.0] {
                let o = Pattern { of, angle, step: 40.0, fade: 0.6, ..Pattern::default() }.on(&ring);
                let b = outline::bounds(&o).unwrap();
                assert!(b.x0 > -0.5 && b.y0 > -0.5 && b.x1 < 600.5 && b.y1 < 600.5, "{of:?} {b:?}");
                let p = outline::path(&o);
                for x in [205.0, 300.0, 395.0] { for y in [205.0, 300.0, 395.0] { assert_eq!(p.winding(Point::new(x, y)), 0, "{of:?} {x} {y}"); } }
            }
        }
    }

    #[test]
    fn an_edge_goes_all_the_way_round_and_a_fade_one_way() {
        let edged = Pattern { of: Motif::Dots, edge: 20.0, ..Pattern::default() }.on(&square(600.0));
        let p = outline::path(&edged);
        for i in 0..60 { let t = i as f64 * 10.0 + 5.0; for q in [(t, 10.0), (10.0, t), (t, 590.0), (590.0, t)] { assert!(p.winding(q.into()) != 0, "{q:?}"); } }
        let faded = Pattern { fade: 0.9, step: 30.0, ..Pattern::default() }.on(&square(600.0));
        let half = |up: bool| area(&faded.iter().filter(|c| (c.bounds().center().y > 300.0) == up).cloned().collect::<Vec<_>>());
        assert!(half(true) > half(false) * 1.8, "{} {}", half(true), half(false));
    }

    #[test]
    fn a_fine_one_on_a_large_shape_is_quick_enough() {
        let wide = outline::from_path(&Rect::new(0.0, 0.0, 4000.0, 700.0).to_path(0.1));
        let p = Pattern { of: Motif::Dots, step: 4.0, ..Pattern::default() };
        assert!(p.step_in(outline::bounds(&wide).unwrap()) > 25.0);
        assert!(p.on(&wide).len() < 5000);
    }
}

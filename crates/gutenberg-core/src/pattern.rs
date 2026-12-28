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
/// From this much ink on there is no white at all.
const SOLID: f64 = 0.96;
/// The radius of a dot, in steps: as large as it gets without touching the next, and when no white is left between three.
const APART: f64 = 0.485;
const CLOSED: f64 = 0.58;

fn polygon(points: &[Point]) -> BezPath {
    let mut p = BezPath::new();
    for (i, q) in points.iter().enumerate() { if i == 0 { p.move_to(*q); } else { p.line_to(*q); } }
    p.close_path();
    p
}

impl Pattern {
    /// The step it is made with: the one asked for, unless that is too fine for a shape this large.
    pub fn step_in(&self, b: Rect) -> f64 { self.step.max(4.0).max((b.width() * b.height() / MOST).sqrt()) }

    /// How much is ink at a place, from -1 where the shape begins to 1 where it ends. A whole fade ends in solid ink,
    /// whatever it began with. The last bit before that is solid too, or it would be hairlines of white.
    fn share(&self, at: f64) -> f64 {
        let v = self.fade * at.clamp(-1.0, 1.0);
        let s = if v > 0.0 { self.ink + v * self.ink.max(1.0 - self.ink) } else { self.ink * (1.0 + v) };
        if s >= SOLID { 1.0 } else { s.max(0.02) }
    }

    /// Shapes that cover `b`: those that never touch each other, and those that may run into one another. For a grid
    /// they are the white between its lines.
    fn pieces(&self, b: Rect) -> [Vec<BezPath>; 2] {
        let step = self.step_in(b);
        let far = b.width().hypot(b.height()) / 2.0 + step;
        let n = (far / step).ceil() as i64;
        // How far it goes along its own direction. A fade ends one row before the shape does, so that the last one in it is whole.
        let turn = self.angle.to_radians();
        let reach = ((b.width() * turn.sin()).abs() + (b.height() * turn.cos()).abs()) / 2.0;
        let reach = (reach - step * if self.of == Motif::Waves { 0.95 } else { 0.5 }).max(reach / 2.0);
        let share = |at: f64| self.share(at);
        // Rows get darker one way. From the first that has this much ink on, all of them do.
        let way = if self.fade < 0.0 { -1 } else { 1 };
        let first = |row: f64, n: i64, enough: &dyn Fn(f64) -> bool| (-n..=n).map(|k| k * way).find(|k| enough(share(*k as f64 * row / reach)));
        let end = way as f64 * (far + 3.0 * step);
        let (mut all, mut joined): (Vec<BezPath>, Vec<BezPath>) = (vec![], vec![]);
        match self.of {
            Motif::Stripes => {
                for k in -n..=n {
                    let (y, s) = (k as f64 * step, share(k as f64 * step / reach));
                    if s < 1.0 { all.push(Rect::new(-far, y - step * s / 2.0, far, y + step * s / 2.0).to_path(0.1)); }
                }
                if let Some(k) = first(step, n, &|s| s == 1.0) { all.push(Rect::from_points((-far, (k as f64 - way as f64 / 2.0) * step), (far, end)).to_path(0.1)); }
            }
            Motif::Waves => {
                let (half, high) = (step * 1.5, step * 0.45);
                let m = (far / half).ceil() as i64;
                let on = |y: f64, i: i64| Point::new(i as f64 * half, y + if i.rem_euclid(2) == 0 { high } else { -high });
                // From crest to trough is one curve, as near to a sine as a cubic comes.
                let bend = |p: &mut BezPath, a: Point, b: Point| { let d = (b.x - a.x) * 0.3642; p.curve_to(Point::new(a.x + d, a.y), Point::new(b.x - d, b.y), b); };
                for k in -n - 1..=n + 1 {
                    let (y, s) = (k as f64 * step, share(k as f64 * step / reach));
                    if s == 1.0 { continue; }
                    let (low, top) = (y - step * s / 2.0, y + step * s / 2.0);
                    let mut p = BezPath::new();
                    p.move_to(on(low, -m));
                    for i in -m..m { bend(&mut p, on(low, i), on(low, i + 1)); }
                    p.line_to(on(top, m));
                    for i in (-m..m).rev() { bend(&mut p, on(top, i + 1), on(top, i)); }
                    p.close_path();
                    all.push(p);
                }
                if let Some(k) = first(step, n + 1, &|s| s == 1.0) {
                    let y = (k as f64 - way as f64 / 2.0) * step;
                    let mut p = BezPath::new();
                    p.move_to(on(y, -m));
                    for i in -m..m { bend(&mut p, on(y, i), on(y, i + 1)); }
                    p.line_to((m as f64 * half, end));
                    p.line_to((-m as f64 * half, end));
                    p.close_path();
                    all.push(p);
                }
            }
            Motif::Grid => for i in -n..=n { for k in -n..=n {
                let c = Point::new(i as f64 * step, k as f64 * step);
                let side = step * (1.0 - share(c.y / reach));
                if side > 0.0 { all.push(Rect::from_center_size(c, (side, side)).to_path(0.1)); }
            } },
            Motif::Checks => {
                // Half of it ink is a chessboard, corner to corner. With more, it is the white squares that get smaller.
                let dark = first(step, n, &|s| s > 0.5);
                let mut rest = dark.map(|k| Rect::from_points((-far - step, (k as f64 - way as f64 / 2.0) * step), (far + step, end)).to_path(0.1));
                for i in -n..=n { for k in -n..=n {
                    let c = Point::new(i as f64 * step, k as f64 * step);
                    let s = share(c.y / reach);
                    let square = |s: f64| { let side = step * (2.0 * s).sqrt(); Rect::from_center_size(c, (side, side)).to_path(0.1) };
                    match ((i + k) % 2 == 0, &mut rest) {
                        (true, _) if s <= 0.5 => all.push(square(s)),
                        // A hole is a second time over the same place.
                        (false, Some(rest)) if s > 0.5 && s < 1.0 => rest.extend(square(1.0 - s).elements().iter().copied()),
                        _ => {}
                    }
                } }
                all.extend(rest);
            }
            Motif::Dots => {
                let row = step * 3f64.sqrt() / 2.0;
                let m = (far / row).ceil() as i64;
                // They grow until they nearly touch, and from there into each other until no white is left between them.
                let radius = |s: f64| {
                    let r = (s * step * row / PI).sqrt() / step;
                    if r <= APART { return r * step; }
                    // Only just touching, they would hang together by a thread. So they wait, then overlap at once, which is 0.93 ink.
                    step * if s < 0.89 { APART } else { 0.51 + (CLOSED - 0.51) * ((s - 0.93) / (SOLID - 0.93)).clamp(0.0, 1.0) }
                };
                let full = first(row, m, &|s| s == 1.0);
                if let Some(k) = full { joined.push(Rect::from_points((-far - step, k as f64 * row), (far + step, end)).to_path(0.1)); }
                let meet = radius(share(1.0)).max(radius(share(-1.0))) > step * APART;
                for k in -m..=m {
                    // Of the solid part only its first row shows, where it bulges out.
                    if full.is_some_and(|f| (k - f) * way > 0) { continue; }
                    let r = radius(share(k as f64 * row / reach));
                    let to = if meet && r > step * (0.999 - CLOSED) { &mut joined } else { &mut all };
                    for i in -n - 1..=n {
                        let c = Point::new((i as f64 + if k % 2 != 0 { 0.5 } else { 0.0 }) * step, k as f64 * row);
                        to.push(Circle::new(c, r).to_path(0.05));
                    }
                }
            }
            Motif::Rings => {
                let ring = |inner: f64, outer: f64| {
                    let mut p = Circle::new((0.0, 0.0), outer).to_path(0.05);
                    if inner > 0.0 { p.extend(Circle::new((0.0, 0.0), inner).to_path(0.05).reverse_subpaths().elements().iter().copied()); }
                    p
                };
                let share = |k: i64| share(2.0 * k as f64 * step / (far - step) - 1.0);
                for k in 0..=n {
                    let (r, s) = (k as f64 * step, share(k));
                    if s < 1.0 { all.push(ring(r - step * s / 2.0, r + step * s / 2.0)); }
                }
                let mut full = (0..=n).filter(|k| share(*k) == 1.0);
                if let Some(k) = full.next() {
                    let last = full.last().unwrap_or(k);
                    all.push(ring((k as f64 - 0.5) * step, if last == n { far + 2.0 * step } else { (last as f64 + 0.5) * step }));
                }
            }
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
        [all, joined].map(|v| v.into_iter().map(|p| on_grid(&(to * p))).collect())
    }

    /// The part of a shape that the pattern leaves.
    pub fn on(&self, o: &[Contour]) -> Outline {
        let o = outline::tidy(o, FINE);
        let Some(b) = outline::bounds(&o).filter(|b| b.width() > 0.5 && b.height() > 0.5) else { return o };
        let shape = outline::path(&o);
        // What lies wholly inside or outside needs no cutting. That is nearly all of it, and cutting is slow.
        let sides: Vec<Rect> = o.iter().flat_map(|c| { let p = c.flat(12); (0..p.len()).map(|i| Rect::from_points(p[i], p[(i + 1) % p.len()]).inflate(1.0, 1.0)).collect::<Vec<_>>() }).collect();
        let (mut cut, mut kept) = (BezPath::new(), BezPath::new());
        let [apart, joined] = self.pieces(b);
        let away = |r: Rect| r.x1 < b.x0 || r.x0 > b.x1 || r.y1 < b.y0 || r.y0 > b.y1;
        // Those that overlap become one first: cutting takes a second time over the same place for a hole.
        let joined: BezPath = joined.iter().filter(|p| !away(p.bounding_box())).flat_map(|p| p.elements().iter().copied()).collect();
        if !joined.elements().is_empty() { cut.extend(whole(&joined).elements().iter().copied()); }
        for p in apart {
            let r = p.bounding_box();
            if away(r) { continue; }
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
    fn a_whole_fade_ends_in_solid_ink() {
        for of in ALL {
            if of == Motif::Rays { continue; }
            for (ink, fade, angle) in [(0.2, 1.0, 0.0), (0.5, 1.0, 0.0), (0.75, 1.0, 4.0), (0.75, -1.0, 4.0), (0.5, -1.0, 0.0), (0.95, 0.5, 33.0)] {
                let o = Pattern { of, ink, fade, angle, step: 30.0, ..Pattern::default() }.on(&square(600.0));
                let p = outline::path(&o);
                // The dark end is a side when it goes straight up, a corner when it is turned; for rings the corners, or the middle.
                let y = if fade > 0.0 { 598.0 } else { 2.0 };
                let dark: Vec<Point> = match of {
                    Motif::Rings if fade > 0.0 => vec![(2.0, 2.0).into(), (598.0, 2.0).into(), (2.0, 598.0).into(), (598.0, 598.0).into()],
                    Motif::Rings => (0..100).map(|i| Point::new(295.5 + (i % 10) as f64, 295.5 + (i / 10) as f64)).collect(),
                    _ if angle == 0.0 => (0..590).map(|i| Point::new(5.0 + i as f64, y)).collect(),
                    _ => vec![(if fade > 0.0 { 2.0 } else { 598.0 }, y).into()],
                };
                for q in dark { assert!(p.winding(q) != 0, "{of:?} ink {ink} fade {fade} angle {angle}: white at {q:?}"); }
                assert!(area(&o) < 359000.0, "{of:?} ink {ink} fade {fade} angle {angle} is all black");
            }
        }
    }

    #[test]
    fn a_dark_one_is_as_dark_as_it_says() {
        for of in [Motif::Stripes, Motif::Waves, Motif::Checks, Motif::Dots] {
            for ink in [0.6, 0.75, 0.9] {
                // Large enough that the white between dots is more than a speck, which is left out.
                let a = area(&Pattern { of, ink, step: 60.0, ..Pattern::default() }.on(&square(600.0))) / 360000.0;
                assert!((a - ink).abs() < 0.05, "{of:?} at {ink}: {a}");
            }
        }
    }

    #[test]
    #[ignore = "measures, and says how long"]
    fn speed_of_dark_ones() {
        let wide = outline::from_path(&Rect::new(0.0, 0.0, 4000.0, 700.0).to_path(0.1));
        for of in ALL { for (ink, fade) in [(0.5, 0.0), (0.9, 0.0), (0.5, 1.0), (0.75, 1.0)] {
            let t = std::time::Instant::now();
            let n = Pattern { of, ink, fade, step: 4.0, angle: 4.0, ..Pattern::default() }.on(&wide).len();
            println!("{of:?} ink {ink} fade {fade}: {:.0} ms, {n} shapes", t.elapsed().as_secs_f64() * 1000.0);
        } }
    }

    #[test]
    fn a_fine_one_on_a_large_shape_is_quick_enough() {
        let wide = outline::from_path(&Rect::new(0.0, 0.0, 4000.0, 700.0).to_path(0.1));
        let p = Pattern { of: Motif::Dots, step: 4.0, ..Pattern::default() };
        assert!(p.step_in(outline::bounds(&wide).unwrap()) > 25.0);
        assert!(p.on(&wide).len() < 5000);
    }
}

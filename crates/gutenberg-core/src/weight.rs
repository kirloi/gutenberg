//! From a Regular to a lighter or heavier drawing with the same points.
//!
//! Each letter is solved as one system. Its points may move anywhere, and these pull on them:
//!
//! 1. every stroke wants its new thickness, measured across it from side to side;
//! 2. white inside and between strokes wants to stay open;
//! 3. straight sides keep their direction, and small details, like ink traps, their size;
//! 4. baseline, x-height and capitals hold still, and the width becomes what real families give it.
//!
//! The least squares of all of them is one linear system, so where strokes meet they agree.
//! The numbers in `HEAVY` and `THIN` are medians measured on nine open sans-serif families.

use crate::outline::{self, direction, tangent, Contour, Ink, Node, Outline};
use kurbo::{CubicBez, ParamCurve, ParamCurveArclen, Point, Vec2};

/// Heights and strokes of the Regular, in font units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    pub x_height: f64,
    pub cap: f64,
    pub ascender: f64,
    pub descender: f64,
    /// Strokes that stand, and strokes that lie down.
    pub stem: f64,
    pub bar: f64,
}

/// What an end of the family does to the Regular. All are proportions, 1 being no change.
#[derive(Clone, Copy, Debug)]
pub struct Recipe {
    pub stem: f64,
    /// Strokes lying down, when there are one, two or three in the height.
    pub bars: [f64; 3],
    pub diagonal: f64,
    pub side: f64,
}

pub const HEAVY: Recipe = Recipe { stem: 2.12, bars: [2.03, 1.92, 1.75], diagonal: 1.98, side: 0.62 };
/// The Regular itself, for when only its width or its contrast changes.
pub const SAME: Recipe = Recipe { stem: 1.0, bars: [1.0; 3], diagonal: 1.0, side: 1.0 };
pub const THIN: Recipe = Recipe { stem: 0.49, bars: [0.52, 0.52, 0.53], diagonal: 0.50, side: 1.13 };

/// Before anything is drawn.
impl Default for Metrics { fn default() -> Self { Metrics { x_height: 525.0, cap: 700.0, ascender: 720.0, descender: -200.0, stem: 86.0, bar: 76.0 } } }

impl Recipe {
    /// The same recipe taken only part of the way, or beyond.
    pub fn to_stem(self, stem: f64) -> Recipe {
        let f = (stem - 1.0) / (self.stem - 1.0);
        let k = |v: f64| 1.0 + (v - 1.0) * f;
        Recipe {
            stem, bars: self.bars.map(k), diagonal: k(self.diagonal),
            side: k(self.side).max(0.2),
        }
    }
}

/// How much wider each letter's drawing gets for every unit its stem gains, or narrower for every one it loses.
/// The median of seven families, which agree on this more than on anything else.
const GROWTH: &[(char, f64)] = &[
    ('A', 0.9), ('B', 0.77), ('C', 0.52), ('D', 0.58), ('E', 0.55), ('F', 0.56), ('G', 0.55), ('H', 0.73), ('I', 1.02), ('J', 0.87), ('K', 1.0), ('L', 0.59),
    ('M', 0.95), ('N', 0.73), ('O', 0.5), ('P', 0.81), ('Q', 0.62), ('R', 0.95), ('S', 0.55), ('T', 0.57), ('U', 0.69), ('V', 0.85), ('W', 0.94), ('X', 1.02),
    ('Y', 0.95), ('Z', 0.48), ('a', 0.81), ('b', 0.65), ('c', 0.61), ('d', 0.64), ('e', 0.59), ('f', 0.65), ('g', 0.64), ('h', 0.82), ('i', 0.99), ('j', 0.85),
    ('k', 1.14), ('l', 1.0), ('m', 0.86), ('n', 0.82), ('o', 0.6), ('p', 0.64), ('q', 0.64), ('r', 0.84), ('s', 0.68), ('t', 0.71), ('u', 0.81), ('v', 0.89),
    ('w', 0.92), ('x', 1.06), ('y', 0.96), ('z', 0.61), ('0', 0.56), ('1', 0.8), ('2', 0.56), ('3', 0.58), ('4', 0.52), ('5', 0.57), ('6', 0.63), ('7', 0.48),
    ('8', 0.57), ('9', 0.63), ('?', 0.76), ('&', 0.86), ('€', 0.45), ('(', 0.79), (')', 0.79), ('/', 0.83),
];

fn growth(c: char, standing: f64) -> f64 {
    GROWTH.iter().find(|g| g.0 == c).map_or(if standing > 1.5 { 0.72 } else { 0.68 }, |g| g.1)
}

/// What a person changes by hand for one glyph. 1 is what the engine chose.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Trim {
    pub stroke: f64,
    pub width: f64,
}

impl Default for Trim {
    fn default() -> Self { Trim { stroke: 1.0, width: 1.0 } }
}

/// Median of the strokes that stand (or lie down) in these glyphs.
pub fn stroke(glyphs: &[&Outline], standing: bool) -> Option<f64> {
    let mut found = vec![];
    for g in glyphs {
        let Some(b) = outline::bounds(g) else { continue };
        let ink = Ink::new(g);
        for k in 3..=7 {
            let f = k as f64 / 10.0;
            let runs = if standing { ink.runs(b.y0 + f * b.height(), true) } else { ink.runs(b.x0 + f * b.width(), false) };
            let whole = if standing { b.width() } else { b.height() };
            found.extend(runs.iter().map(|r| r.1 - r.0).filter(|t| *t < whole * 0.45));
        }
    }
    median(&mut found)
}

pub fn median(v: &mut [f64]) -> Option<f64> {
    if v.is_empty() { return None; }
    v.sort_by(f64::total_cmp);
    Some(v[v.len() / 2])
}

pub fn weigh(ch: char, glyph: &[Contour], m: &Metrics, r: &Recipe, trim: Trim) -> Outline {
    let ch = crate::names::plain(ch);
    let Some(b) = outline::bounds(glyph) else { return vec![] };
    let ink = Ink::new(glyph);

    // How many strokes stand side by side, and how many are stacked.
    let mut across: Vec<f64> = (2..=8).map(|k| ink.runs(b.y0 + k as f64 / 10.0 * b.height(), true).len() as f64).collect();
    let standing = median(&mut across).unwrap_or(1.0);
    // W and M: four strokes in one width have to be finer.
    let crowded = standing >= 3.5;
    let standing = if crowded { 3.0 } else { standing.max(1.0) };
    let r = &if crowded && r.stem > 1.0 { Recipe { diagonal: 1.0 + (r.diagonal - 1.0) * 0.82, stem: 1.0 + (r.stem - 1.0) * 0.92, ..*r } } else { *r };
    let stacked = (3..=7).map(|k| ink.runs(b.x0 + k as f64 / 10.0 * b.width(), false).len()).max().unwrap_or(1).clamp(1, 3);
    // A capital has more room for three.
    let bars = if stacked == 3 && b.height() > (m.x_height + m.cap) / 2.0 { (r.bars[1] * 2.0 + r.bars[2]) / 3.0 } else { r.bars[stacked - 1] };

    let goal = b.width() + growth(ch, standing) * m.stem * (r.stem - 1.0) + b.width() * (trim.width - 1.0);
    // However narrow the letter, some of its white has to be left between the strokes.
    let goal = if r.stem > 1.0 && trim.width >= 1.0 { goal.max(standing * m.stem * r.stem + (b.width() - standing * m.stem).max(0.0) * LEAST) } else { goal };
    let part = parts(glyph);
    let heavy = r.stem > 1.0;

    // Where each node's two unknowns are.
    let mut first = vec![0usize];
    for c in glyph { first.push(first.last().unwrap() + c.len()); }
    let n = *first.last().unwrap();
    let id = |c: usize, i: usize| first[c] + i % glyph[c].len();
    let mut fixed = System::new(n * 2);

    // A weak wish for everything: go along with the letter as it widens.
    let spread = goal / b.width().max(1.0) - 1.0;
    for (ci, c) in glyph.iter().enumerate() {
        let small = part[ci].1.height() < m.x_height * 0.42;
        let mid = part[ci].1.center().x;
        for (i, node) in c.nodes.iter().enumerate() {
            let k = id(ci, i) * 2;
            let x = if small && glyph.len() > 1 { mid } else { node.p.x };
            fixed.add(&[(k, 1.0)], (x - b.x0) * spread, 0.03);
            fixed.add(&[(k + 1, 1.0)], 0.0, 0.01);
        }
    }

    // Sides, points of v and A, and small details.
    for (ci, c) in glyph.iter().enumerate() {
        for i in 0..c.len() {
            let s = c.seg(i);
            let (p, q) = (id(ci, i) * 2, id(ci, i + 1) * 2);
            let d = s.p3 - s.p0;
            let long = d.hypot();
            let u = d / long.max(1e-9);
            let (before, after) = (tangent(&c.seg((i + c.len() - 1) % c.len()), true), tangent(&c.seg((i + 1) % c.len()), false));
            if long < m.stem * 0.36 && c.len() > 4 {
                // A detail: it moves whole.
                for k in 0..2 { fixed.add(&[(p + k, -1.0), (q + k, 1.0)], 0.0, if long < m.stem * 0.2 { 3.0 } else { 0.35 }); }
                if long < m.stem * 0.2 { continue; }
            }
            // The cut end of a curved stroke, as on a, c, s: it may turn, but its outer corner stays where it stood.
            let cut = c.is_line(i) && c.area() > 0.0 && long < m.stem * 1.6 && c.len() > 5 && before.cross(u) > 0.5 && u.cross(after) > 0.5
                && !c.is_line((i + c.len() - 1) % c.len()) && !c.is_line((i + 1) % c.len());
            if cut && heavy {
                let mid = part[ci].1.center().x;
                let (k, x) = if (s.p0.x - mid).abs() > (s.p3.x - mid).abs() { (p, s.p0.x) } else { (q, s.p3.x) };
                fixed.add(&[(k, 1.0)], (x - b.x0) * spread, 2.0);
                fixed.add(&[(p, u.y), (p + 1, -u.x), (q, -u.y), (q + 1, u.x)], 0.0, if u.x.abs() < 0.01 || u.y.abs() < 0.01 { 8.0 } else { 0.3 });
                continue;
            }
            if c.is_line(i) {
                let level = u.x.abs() < 0.01 || u.y.abs() < 0.01;
                fixed.add(&[(p, u.y), (p + 1, -u.x), (q, -u.y), (q + 1, u.x)], -u.y * d.x * spread * if r.stem == 1.0 { 1.0 } else { TURN }, if level { 30.0 } else if long < m.stem * 0.6 { 4.0 } else { 1.2 * (long / m.stem).min(3.0) });
                // The flat end where two slanted strokes meet: it follows the strokes, or it would vanish or swell.
                let leans = |t: Vec2| t.x.abs() > 0.12 && t.y.abs() > 0.3;
                if u.y.abs() < 0.05 && leans(before) && leans(after) && before.y * after.y < 0.0 && long < m.stem * 2.2 {
                    // Less steep strokes are cut longer.
                    let slope = (before.x / before.y).abs().max((after.x / after.y).abs());
                    let cut = ((1.0 + (slope * (1.0 + spread)).powi(2)) / (1.0 + slope * slope)).sqrt();
                    fixed.add(&[(p, -u.x), (q, u.x)], if r.stem == 1.0 { long * (cut - 1.0) } else { 0.0 } + long * (r.diagonal.powf(if heavy { 0.75 } else { 0.6 }) - 1.0), 2.0);
                    for k in [p, q] { fixed.add(&[(k + 1, 1.0)], 0.0, 6.0); }
                }
            } else {
                // Curves have no direction to keep; near ones move much alike.
                for k in 0..2 { fixed.add(&[(p + k, -1.0), (q + k, 1.0)], if k == 0 { d.x * spread } else { 0.0 }, 0.05 + 1.5 * (1.0 - long / (m.stem * 0.9)).max(0.0)); }
            }
        }
    }

    // Where the outline runs on nearly straight through a node, both sides turn together, or it would wobble.
    for (ci, c) in glyph.iter().enumerate() {
        for i in 0..c.len() {
            let h = (i + c.len() - 1) % c.len();
            let (a, b) = (c.nodes[i].p - c.nodes[h].p, c.nodes[(i + 1) % c.len()].p - c.nodes[i].p);
            let (la, lb) = (a.hypot(), b.hypot());
            if c.len() < 4 || la < m.stem * 0.3 || lb < m.stem * 0.3 { continue; }
            let turn = a.cross(b) / (la * lb);
            if a.dot(b) < 0.0 || turn.abs() > 0.3 { continue; }
            if tangent(&c.seg(h), true).cross(tangent(&c.seg(i), false)).abs() > 0.3 { continue; }
            let w = normal((a / la + b / lb) / ((a / la + b / lb).hypot()));
            let l = la.min(lb);
            let (p, q, r) = (id(ci, h) * 2, id(ci, i) * 2, id(ci, i + 1) * 2);
            let (fa, fb) = (l / la, l / lb);
            fixed.add(&[(p, w.x * fa), (p + 1, w.y * fa), (q, -w.x * (fa + fb)), (q + 1, -w.y * (fa + fb)), (r, w.x * fb), (r + 1, w.y * fb)], 0.0, 4.0 * (1.0 - turn.abs() / 0.3));
        }
    }

    // The top of a bowl stays in the same place between its sides, or the round goes lopsided.
    for (ci, c) in glyph.iter().enumerate() {
        for i in 0..c.len() {
            let h = (i + c.len() - 1) % c.len();
            if c.is_line(h) || c.is_line(i) || c.len() < 4 { continue; }
            let t = tangent(&c.seg(i), false);
            let k = if t.y.abs() < 0.05 { 0 } else if t.x.abs() < 0.05 { 1 } else { continue };
            let at = |j: usize| { let p = c.nodes[j % c.len()].p; if k == 0 { p.x } else { p.y } };
            let f = (at(i) - at(h)) / (at(i + 1) - at(h));
            if !(0.15..0.85).contains(&f) { continue; }
            fixed.add(&[(id(ci, i) * 2 + k, 1.0), (id(ci, h) * 2 + k, f - 1.0), (id(ci, i + 1) * 2 + k, -f)], 0.0, 1.0);
        }
    }

    // Pieces drawn apart that touch, like the arms of a K on its stem, go on touching.
    for (ci, c) in glyph.iter().enumerate() {
        for i in 0..c.len() {
            let p = c.nodes[i].p;
            for (cj, d) in glyph.iter().enumerate().filter(|(cj, d)| *cj != ci && c.area() > 0.0 && d.area() > 0.0) {
                for j in 0..d.len() {
                    let s = d.seg(j);
                    let e = s.p3 - s.p0;
                    if !d.is_line(j) || e.hypot() < m.stem * 0.3 { continue; }
                    let t = (p - s.p0).dot(e) / e.hypot2();
                    let n = normal(e / e.hypot());
                    let deep = (p - s.p0).dot(n) / m.stem;
                    if !(0.0..=1.0).contains(&t) || !(-1.0..0.12).contains(&deep) { continue; }
                    let (k, a, b) = (id(ci, i) * 2, id(cj, j) * 2, id(cj, j + 1) * 2);
                    fixed.add(&[(k, n.x), (k + 1, n.y), (a, -n.x * (1.0 - t)), (a + 1, -n.y * (1.0 - t)), (b, -n.x * t), (b + 1, -n.y * t)], if heavy { 0.0 } else { deep.min(0.0) * m.stem * (r.stem - 1.0) }, 20.0);
                }
            }
        }
    }

    // The heights.
    for (ci, i) in pinned(glyph, &part, m) { fixed.add(&[(id(ci, i) * 2 + 1, 1.0)], 0.0, 60.0); }
    // The width, and where it starts.
    let edge = |right: bool| -> Vec<usize> {
        glyph.iter().enumerate().flat_map(|(ci, c)| c.nodes.iter().enumerate().map(move |(i, n)| (ci, i, n.p.x))).filter(|e| if right { e.2 > b.x1 - 1.5 } else { e.2 < b.x0 + 1.5 }).map(|e| id(e.0, e.1) * 2).collect()
    };
    for k in edge(false) { fixed.add(&[(k, 1.0)], 0.0, 8.0); }
    for k in edge(true) { fixed.add(&[(k, 1.0)], goal - b.width(), 8.0); }

    // Across every stroke and every opening, from side to side.
    let trace = Trace::new(glyph);
    let mut spans = vec![];
    for (ci, c) in glyph.iter().enumerate() {
        let small = part[ci].1.height() < m.x_height * 0.42;
        for i in 0..c.len() {
            let s = c.seg(i);
            let long = if c.is_line(i) { s.p0.distance(s.p3) } else { s.arclen(0.5) };
            if long < m.stem * 0.12 && c.len() > 4 { continue; }
            let steps = ((long / (m.stem * 0.25)) as usize).clamp(3, 16);
            for k in 0..steps {
                let t = (k as f64 + 0.5) / steps as f64;
                let (p, n) = (s.eval(t), normal(direction(&s, t)));
                let (nx, ny) = (n.x * n.x, n.y * n.y);
                let usual = m.stem * nx + m.bar * ny;
                let here = reach(c, (ci, i), t, &id);
                for inward in [true, false] {
                    let Some((far, at, u)) = trace.ray(p, if inward { -n } else { n }) else { continue };
                    let other = &glyph[at.0];
                    let face = -n.dot(normal(direction(&other.seg(at.1), u)));
                    let there = reach(other, at, u, &id);
                    let mut terms = vec![];
                    let sign = if inward { 1.0 } else { -1.0 };
                    for (list, way) in [(&here, sign), (&there, -sign)] { for &(k, dx, dy) in list { terms.push((k, way * (n.x * dx + n.y * dy))); } }
                    let share = long / steps as f64 / m.stem;
                    if inward {
                        // Only between sides that face each other is there a stroke to measure.
                        if face < 0.72 || (far > usual * 1.75 && !small) { continue; }
                        let slant = 4.0 * nx * ny;
                        let leaning = if stacked == 3 { r.diagonal.min(bars * 1.04).max(r.diagonal.min(1.0)) } else { r.diagonal };
                        let ratio = (r.stem * nx + bars * ny) * (1.0 - slant) + leaning * slant;
                        let ratio = 1.0 + (ratio - 1.0) * trim.stroke;
                        let thin = (far / usual).min(1.25);
                        let want = if small { far * (1.0 + ((r.stem + bars) / 2.0 - 1.0) * 0.75 * trim.stroke) }
                            // Thin parts, where an arch leaves its stem, gain less in Black and lose less in Extra Light.
                            else if r.stem == 1.0 { far * ratio }
                            else if heavy { far * (1.0 + (ratio - 1.0) * thin.min(1.0).powf(0.35)) }
                            else { usual * ratio * thin.powf(if thin < 1.0 { 0.4 } else { 1.0 }) };
                        spans.push(Span { terms, change: want - far, weight: (face - 0.6) * 2.5 * share, least: None });
                    } else {
                        if face < 0.8 || far < m.stem * 0.3 || far > m.cap { continue; }
                        // White: loosely what the width leaves for it, and never less than a part of what it was.
                        let shrink = if nx > 0.5 { ((goal - standing * m.stem * r.stem) / (b.width() - standing * m.stem).max(1.0)).clamp(0.4, 1.4) }
                            else { let h = part[ci].1.height(); ((h - stacked as f64 * m.bar * bars) / (h - stacked as f64 * m.bar).max(1.0)).clamp(0.4, 1.3) };
                        let least = far * if heavy { 0.4 } else { 0.8 };
                        spans.push(Span { terms, change: far * (shrink - 1.0), weight: 0.06 * share, least: Some((far, least, share)) });
                    }
                }
            }
        }
    }

    let mut moves = vec![0.0; n * 2];
    for _ in 0..4 {
        let mut sys = fixed.clone();
        for s in &spans { sys.add(&s.terms, s.change, s.weight); }
        moves = sys.solve();
        // White that closed too far pushes back harder in the next round.
        let mut calm = true;
        for s in &mut spans {
            let Some((far, least, share)) = s.least else { continue };
            let now = far + s.terms.iter().map(|&(k, v)| v * moves[k]).sum::<f64>();
            if now < least * 0.97 { s.change = least - far; s.weight = s.weight.max(0.8 * share) * 1.8; calm = false; }
        }
        if calm { break; }
    }

    // Where strokes meet inside a letter, the corner never comes through its top or bottom.
    let inside = |was: f64, y: f64| {
        let keep = |d: f64| d.min(m.bar * bars.min(1.0) * 0.55);
        if was > b.y0 + 2.0 && was < b.y1 - 2.0 { y.clamp(b.y0 + keep(was - b.y0), b.y1 - keep(b.y1 - was)) } else { y }
    };
    let mut out: Outline = glyph.iter().enumerate().map(|(ci, c)| {
        let mut nodes: Vec<Node> = c.nodes.iter().enumerate().map(|(i, node)| { let k = id(ci, i) * 2; let p = node.p + Vec2::new(moves[k], moves[k + 1]); Node::new(Point::new(p.x, inside(node.p.y, p.y)), None) }).collect();
        // The direction through a smooth node, turned as its neighbours turned.
        let count = c.len();
        let turned = |i: usize, end: bool| -> Vec2 {
            let seg = c.seg(i);
            let was = tangent(&seg, end);
            let across = if end { (i + 1) % count } else { (i + count - 1) % count };
            let level = was.x.abs() < 0.02 || was.y.abs() < 0.02;
            if level || was.cross(tangent(&c.seg(across), !end)).abs() > 0.06 { return was; }
            if !c.is_line(across) {
                // Between two curves: turned as the line from the point before to the point after.
                let at = if end { (i + 1) % count } else { i };
                let (h, j) = ((at + count - 1) % count, (at + 1) % count);
                let (o, w) = (c.nodes[j].p - c.nodes[h].p, nodes[j].p - nodes[h].p);
                if o.hypot() < 1.0 || w.hypot() < 1.0 || o.dot(w) <= 0.0 { return was; }
                return (kurbo::Affine::rotate(o.cross(w).atan2(o.dot(w))) * was.to_point()).to_vec2();
            }
            let to = nodes[(across + 1) % count].p - nodes[across].p;
            if to.hypot() < 1.0 || to.dot(was) <= 0.0 { was } else { to.normalize() }
        };
        let curves: Vec<_> = (0..count).filter(|&i| !c.is_line(i)).map(|i| (i, handles(&c.seg(i), nodes[i].p, nodes[(i + 1) % count].p, turned(i, false), turned(i, true)))).collect();
        for (i, h) in curves { nodes[i].out = Some(h); }
        Contour::of(nodes)
    }).collect();
    keep_apart(glyph, &mut out, &part);
    out
}

/// Two sides that face each other, as a sum of the moves of their nodes.
struct Span { terms: Vec<(usize, f64)>, change: f64, weight: f64, least: Option<(f64, f64, f64)> }

/// Normal equations of a least squares problem.
#[derive(Clone)]
struct System { n: usize, a: Vec<f64>, b: Vec<f64> }

impl System {
    fn new(n: usize) -> System { System { n, a: vec![0.0; n * n], b: vec![0.0; n] } }

    fn add(&mut self, terms: &[(usize, f64)], goal: f64, weight: f64) {
        for &(i, u) in terms {
            self.b[i] += weight * u * goal;
            for &(j, v) in terms { self.a[i * self.n + j] += weight * u * v; }
        }
    }

    /// Cholesky. The weak wish on every unknown keeps it solvable.
    fn solve(mut self) -> Vec<f64> {
        let n = self.n;
        for j in 0..n {
            for k in 0..j {
                let f = self.a[j * n + k];
                if f == 0.0 { continue; }
                for i in j..n { self.a[i * n + j] -= f * self.a[i * n + k]; }
            }
            let d = self.a[j * n + j].max(1e-12).sqrt();
            for i in j..n { self.a[i * n + j] /= d; }
        }
        for i in 0..n {
            for k in 0..i { self.b[i] -= self.a[i * n + k] * self.b[k]; }
            self.b[i] /= self.a[i * n + i];
        }
        for i in (0..n).rev() {
            for k in i + 1..n { self.b[i] -= self.a[k * n + i] * self.b[k]; }
            self.b[i] /= self.a[i * n + i];
        }
        self.b
    }
}

/// How a place on a side moves with the nodes at its ends: for each unknown, its share in x and y.
fn reach(c: &Contour, (ci, i): (usize, usize), t: f64, id: &impl Fn(usize, usize) -> usize) -> [(usize, f64, f64); 4] {
    let (p, q) = (id(ci, i) * 2, id(ci, i + 1) * 2);
    // Rows for x and y, columns for the two ends' x and y.
    let mut m = [[0.0f64; 4]; 2];
    if c.is_line(i) {
        for r in 0..2 { m[r][r] = 1.0 - t; m[r][r + 2] = t; }
    } else {
        let s = c.seg(i);
        let w = 1.0 - t;
        let (b0, b1, b2, b3) = (w * w * w, 3.0 * w * w * t, 3.0 * w * t * t, t * t * t);
        for r in 0..2 { m[r][r] = b0 + b1; m[r][r + 2] = b2 + b3; }
        let (u, v) = (tangent(&s, false), tangent(&s, true));
        let k = u.cross(v);
        let d = s.p3 - s.p0;
        let (oa, ob) = (d.cross(v) / k, u.cross(d) / k);
        let (la, lb) = ((s.p1 - s.p0).hypot(), (s.p3 - s.p2).hypot());
        if k.abs() > 0.2 && oa > 1.0 && ob > 1.0 {
            // As in `handles`, which is linear while the directions hold.
            let (fa, fb) = (la / oa / k * b1, lb / ob / k * b2);
            let (ux, uy) = (u.x, u.y);
            for (r, (hu, hv)) in [(ux, v.x), (uy, v.y)].into_iter().enumerate() {
                for (j, sign) in [(0, -1.0), (2, 1.0)] {
                    m[r][j] += sign * (hu * fa * v.y + hv * fb * uy);
                    m[r][j + 1] -= sign * (hu * fa * v.x + hv * fb * ux);
                }
            }
        } else {
            let g = d / d.hypot2().max(1e-9);
            for (r, (hu, hv)) in [(u.x, v.x), (u.y, v.y)].into_iter().enumerate() {
                for (j, sign) in [(0, -1.0), (2, 1.0)] {
                    let f = sign * (hu * la * b1 - hv * lb * b2);
                    m[r][j] += f * g.x;
                    m[r][j + 1] += f * g.y;
                }
            }
        }
    }
    [(p, m[0][0], m[1][0]), (p + 1, m[0][1], m[1][1]), (q, m[0][2], m[1][2]), (q + 1, m[0][3], m[1][3])]
}

/// The outline in short pieces that remember where they came from.
struct Trace(Vec<(Point, Point, (usize, usize), f64, f64)>);

impl Trace {
    fn new(o: &[Contour]) -> Trace {
        let mut all = vec![];
        for (ci, c) in o.iter().enumerate() {
            for i in 0..c.len() {
                let s = c.seg(i);
                let steps = if c.is_line(i) { 1 } else { 10 };
                for k in 0..steps { let (t, u) = (k as f64 / steps as f64, (k + 1) as f64 / steps as f64); all.push((s.eval(t), s.eval(u), (ci, i), t, u)); }
            }
        }
        Trace(all)
    }

    /// The nearest side in a direction: how far, which, and where along it.
    fn ray(&self, p: Point, d: Vec2) -> Option<(f64, (usize, usize), f64)> {
        let mut best: Option<(f64, (usize, usize), f64)> = None;
        for &(a, b, at, t0, t1) in &self.0 {
            let e = b - a;
            let k = d.cross(e);
            if k.abs() < 1e-9 { continue; }
            let w = a - p;
            let (t, u) = (w.cross(e) / k, w.cross(d) / k);
            if t > 1.0 && (-1e-9..=1.0 + 1e-9).contains(&u) && best.is_none_or(|x| t < x.0) { best = Some((t, at, t0 + (t1 - t0) * u)); }
        }
        best
    }
}

fn normal(t: Vec2) -> Vec2 { Vec2::new(t.y, -t.x) }

const LEAST: f64 = 0.38;
/// Slanted strokes turn when only the width changes: how much of that is asked for in other weights.
const TURN: f64 = 0.0;

/// Handles for a curve whose ends moved: new directions `nu` and `nv`, same fullness.
pub(crate) fn handles(old: &CubicBez, a: Point, b: Point, nu: Vec2, nv: Vec2) -> (Point, Point) {
    let (u, v) = (tangent(old, false), tangent(old, true));
    let (la, lb) = ((old.p1 - old.p0).hypot(), (old.p3 - old.p2).hypot());
    // Both handles point to where the end directions cross; how far towards it is the curve's fullness.
    let reach = |w: Vec2, u: Vec2, v: Vec2| (w.cross(v) / u.cross(v), u.cross(w) / u.cross(v));
    if u.cross(v).abs() > 0.2 && nu.cross(nv).abs() > 0.1 {
        let (oa, ob) = reach(old.p3 - old.p0, u, v);
        let (na, nb) = reach(b - a, nu, nv);
        if oa > 1.0 && ob > 1.0 && na > 0.5 && nb > 0.5 {
            return (a + nu * (la * na / oa), b - nv * (lb * nb / ob));
        }
    }
    let f = (b - a).hypot() / (old.p3 - old.p0).hypot().max(1e-6);
    (a + nu * (la * f), b - nv * (lb * f))
}

/// For each contour, the piece of the glyph it belongs to (the stem of an i, its dot) and that piece's box.
pub(crate) fn parts(g: &[Contour]) -> Vec<(usize, kurbo::Rect)> {
    let boxes: Vec<_> = g.iter().map(Contour::bounds).collect();
    (0..g.len()).map(|i| {
        let home = (0..g.len()).filter(|&j| g[j].area() > 0.0 && holds(boxes[j].inflate(0.5, 0.5), boxes[i]))
            .max_by(|&a, &b| boxes[a].area().total_cmp(&boxes[b].area())).unwrap_or(i);
        (home, boxes[home])
    }).collect()
}

/// The nodes that face out at one of the font's heights, or at the top or bottom of the letter. They stay at their height.
fn pinned(g: &[Contour], part: &[(usize, kurbo::Rect)], m: &Metrics) -> Vec<(usize, usize)> {
    let near = m.cap * 0.035;
    let homes: std::collections::BTreeSet<usize> = part.iter().map(|p| p.0).collect();
    let grounded = part.iter().any(|p| p.1.y0 < near);
    let mut pins = vec![];
    for (ci, c) in g.iter().enumerate() {
        let bx = part[ci].1;
        let small = bx.height() < m.x_height * 0.42;
        for k in 0..c.len() {
            let flat = |t: Vec2| t.y.abs() < 0.12;
            let (ta, tb) = (tangent(&c.seg((k + c.len() - 1) % c.len()), true), tangent(&c.seg(k), false));
            let y = c.nodes[k].p.y;
            let (yh, yj) = (c.nodes[(k + c.len() - 1) % c.len()].p.y, c.nodes[(k + 1) % c.len()].p.y);
            let facing = if flat(tb) { normal(tb).y } else if flat(ta) { normal(ta).y }
                // A corner that is the highest or lowest point around, like the tail of an a.
                else if y > yh && y > yj { 1.0 } else if y < yh && y < yj { -1.0 } else { continue };
            let zones: &[f64] = if facing > 0.0 { &[m.x_height, m.cap, m.ascender] } else { &[0.0, m.descender] };
            let zone = zones.iter().any(|z| (y - z).abs() < near);
            let edge = (facing > 0.0 && (y - bx.y1).abs() < 1.0) || (facing < 0.0 && (y - bx.y0).abs() < 1.0);
            // Dots and accents only when they are the whole sign: a period stands, a quote hangs.
            let kept = if small { zone && edge && ((homes.len() == 1 && facing < 0.0 && y < near) || (facing > 0.0 && !grounded && bx.y0 > m.x_height * 0.55 && homes.len() <= 2)) } else { zone || edge };
            if kept { pins.push((ci, k)); }
        }
    }
    pins
}

/// Dots and accents keep most of the gap to what is under them.
fn keep_apart(before: &[Contour], after: &mut Outline, part: &[(usize, kurbo::Rect)]) {
    let mut homes: Vec<usize> = part.iter().map(|p| p.0).collect();
    homes.sort_unstable();
    homes.dedup();
    let body = |h: usize| part.iter().find(|p| p.0 == h).unwrap().1;
    homes.sort_by(|&a, &b| body(a).y0.total_cmp(&body(b).y0));
    for w in 1..homes.len() {
        let (low, high) = (homes[w - 1], homes[w]);
        let (bl, bh) = (body(low), body(high));
        let gap = bh.y0 - bl.y1;
        if gap <= 0.0 || bh.x0 > bl.x1 || bl.x0 > bh.x1 { continue; }
        let now = after[high].bounds().y0 - after[low].bounds().y1;
        let up = (gap * 0.62 - now).max(0.0);
        if up > 0.0 {
            for i in (0..before.len()).filter(|&i| part[i].0 == high) { after[i] = after[i].map(|p| p + Vec2::new(0.0, up)); }
        }
    }
}

fn holds(a: kurbo::Rect, b: kurbo::Rect) -> bool { a.x0 <= b.x0 && a.y0 <= b.y0 && a.x1 >= b.x1 && a.y1 >= b.y1 }

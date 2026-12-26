//! What is put on finished letters: serifs, and ink traps. Neither touches the drawing. Where they go is
//! decided once, on the Regular, and each master then gets the same points at its own places, so the
//! weights in between still work.

use crate::outline::{tangent, Contour, Ink, Node, Outline};
use crate::weight::Metrics;
use kurbo::{ParamCurve, Point, Vec2};
use serde::{Deserialize, Serialize};

/// How a stroke ends in a serif. Every kind is the same shape with other numbers.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Serifs {
    pub on: bool,
    /// How far it stands out from the stem.
    pub length: f64,
    /// Its height at the tip.
    pub thickness: f64,
    /// How far up the stem it starts.
    pub bracket: f64,
    /// 0 is a straight wedge, 1 a deep round.
    pub curve: f64,
    /// How much of the weight it takes: at 0 it is as thick in Black as in Extra Light.
    pub grows: f64,
}

impl Default for Serifs { fn default() -> Self { SLAB } }
const SLAB: Serifs = Serifs { on: false, length: 62.0, thickness: 66.0, bracket: 0.0, curve: 0.0, grows: 0.8 };
pub const SERIFS: [(&str, Serifs); 6] = [
    ("Slab", SLAB),
    ("Book", Serifs { on: false, length: 58.0, thickness: 26.0, bracket: 72.0, curve: 0.85, grows: 0.5 }),
    ("Hairline", Serifs { on: false, length: 66.0, thickness: 18.0, bracket: 0.0, curve: 0.0, grows: 0.0 }),
    ("Wedge", Serifs { on: false, length: 58.0, thickness: 6.0, bracket: 84.0, curve: 0.0, grows: 0.3 }),
    ("Flare", Serifs { on: false, length: 26.0, thickness: 6.0, bracket: 190.0, curve: 0.7, grows: 0.2 }),
    ("Typewriter", Serifs { on: false, length: 74.0, thickness: 44.0, bracket: 26.0, curve: 1.0, grows: 0.5 }),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tip { Square, Round, Point }

/// A notch where two strokes meet. Its width is the same in every weight.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Traps { pub on: bool, pub width: f64, pub depth: f64, pub tip: Tip, /// Also where slanted strokes meet, as in v and M.
    pub slanted: bool }
impl Default for Traps { fn default() -> Self { Traps { on: false, width: 26.0, depth: 70.0, tip: Tip::Square, slanted: true } } }

/// A letter that goes without.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Without { pub serifs: bool, pub traps: bool }

/// The three masters with their details on.
pub fn dress(ch: char, plain: &[Outline; 3], m: &Metrics, bars: [f64; 3], serifs: &Serifs, traps: &Traps) -> [Outline; 3] {
    let plan = plan(ch, &plain[1], m, serifs.on, traps);
    if plan.iter().all(Vec::is_empty) { return plain.clone(); }
    std::array::from_fn(|k| {
        let ink = Ink::new(&plain[k]);
        let ratio = bars[k] / bars[1].max(1.0);
        // The same notch from Regular up. Below it there is less ink to cut, and enough white already.
        let slim = ratio.min(1.0);
        let light = Traps { width: traps.width * slim.powf(0.5), depth: traps.depth * slim.powf(1.6), ..*traps };
        plain[k].iter().zip(&plan).map(|(c, p)| if p.is_empty() { c.clone() } else { cut(c, p, &ink, m, serifs, &light, ratio) }).collect()
    })
}

/// Something in place of a node, or of two nodes close together.
#[derive(Clone, Copy, Debug)]
struct Place { at: usize, span: usize, what: What }
#[derive(Clone, Copy, Debug)]
enum What {
    Trap,
    /// `after`: the side of the stem follows the corner, rather than leading to it. `out` is where the serif points.
    Serif { after: bool, out: Vec2, share: f64 },
}

fn plan(ch: char, o: &Outline, m: &Metrics, serifs: bool, traps: &Traps) -> Vec<Vec<Place>> {
    o.iter().map(|c| {
        let mut all: Vec<Place> = vec![];
        if serifs && c.area() > 0.0 { all.extend((0..c.len()).filter_map(|i| serif_at(ch, o, c, i, m))); }
        if traps.on {
            let n = c.len();
            let mut i = 0;
            while i < n {
                if all.iter().any(|p| p.at == i) { i += 1; continue; }
                let short = n > 4 && c.seg(i).p0.distance(c.seg(i).p3) < m.stem * 0.22;
                for span in if short { vec![2, 1] } else { vec![1] } {
                    if crotch(c, i, span, m, traps.slanted) && !all.iter().any(|p| (0..span).any(|k| p.at == (i + k) % n)) {
                        all.push(Place { at: i, span, what: What::Trap });
                        i += span - 1;
                        break;
                    }
                }
                i += 1;
            }
        }
        all.sort_by_key(|p| p.at);
        // The first may not begin before the start of the list and end after it.
        if let Some(l) = all.last() { if l.at + l.span > c.len() && all[0].at < (l.at + l.span) % c.len() { all.pop(); } }
        all
    }).collect()
}

/// Whether two strokes close in on each other here, with a narrow white between them.
fn crotch(c: &Contour, i: usize, span: usize, m: &Metrics, slanted: bool) -> bool {
    let n = c.len();
    let (h, j) = ((i + n - 1) % n, (i + span - 1) % n);
    let (a, b) = (c.seg(h), c.seg(j));
    if span == 2 && !(tangent(&a, true).cross(tangent(&c.seg(i), false)) < 0.1 && tangent(&c.seg(i), true).cross(tangent(&b, false)) < 0.1) { return false; }
    let (u, v) = (tangent(&a, true), tangent(&b, false));
    // Ink is on the left, so a turn to the right closes in on white.
    if u.cross(v) > -0.05 && u.dot(v) > -0.98 { return false; }
    let turn = u.dot(v).clamp(-1.0, 1.0).acos().to_degrees();
    if !(112.0..179.0).contains(&turn) { return false; }
    let room = |s: &kurbo::CubicBez| s.p0.distance(s.p3) > m.stem * 0.5;
    let straight = c.is_line(h) && c.is_line(j);
    let upright = u.x.abs() < 0.1 || v.x.abs() < 0.1;
    // Inside a bowl there is no room for one.
    (c.area() > 0.0 || straight) && room(&a) && room(&b) && (slanted || !(straight && !upright)) && (slanted || !straight)
}

/// Whether a serif goes on this corner, by where it is and by what the letter is.
fn serif_at(ch: char, o: &Outline, c: &Contour, i: usize, m: &Metrics) -> Option<Place> {
    let n = c.len();
    let h = (i + n - 1) % n;
    if !c.is_line(h) || !c.is_line(i) { return None; }
    let p = c.nodes[i].p;
    let (a, b) = (c.seg(h), c.seg(i));
    let (u, v) = (a.p3 - a.p0, b.p3 - b.p0);
    let (lu, lv) = (u.hypot(), v.hypot());
    if lu < 2.0 || lv < 2.0 || u.cross(v) <= 0.0 { return None; }
    let (u, v) = (u / lu, v / lv);
    let box_ = crate::outline::bounds(o)?;
    let place = |after, out, share| Some(Place { at: i, span: 1, what: What::Serif { after, out, share } });

    // Feet and heads: a level edge, and a side that rises from it.
    let lines = [0.0, m.x_height, m.cap, m.ascender, m.descender];
    let on_line = lines.iter().any(|y| (p.y - y).abs() < m.cap * 0.02);
    for (after, side, edge, long) in [(false, u, v, lu), (true, v, u, lv)] {
        if edge.y.abs() > 0.09 || side.y.abs() < 0.5 || long < m.x_height * 0.3 || !on_line { continue; }
        let foot = edge.x > 0.0;
        // At a foot the edge runs right; the left corner comes before it.
        let left = foot != after;
        let share = wanted(ch, foot, left, (p.x - box_.x0) / box_.width().max(1.0), (p.y - m.x_height).abs() < m.cap * 0.02 && ch.is_lowercase())?;
        // Where two strokes run together, as at the foot of a v, there is no end to put it on.
        let far = if after { &a } else { &b };
        let other = if after { c.seg((h + n - 1) % n) } else { c.seg((i + 1) % n) };
        let next_side = { let d = if after { other.p0 - other.p3 } else { other.p3 - other.p0 }; d / d.hypot().max(1e-9) };
        let away = if after { side } else { -side };
        let narrow = far.p0.distance(far.p3) < m.stem * 2.0;
        if narrow && next_side.y * away.y > 0.0 && next_side.cross(away).abs() > 0.28 && !("NM".contains(ch) && !foot && side.x.abs() < 0.08) { return None; }
        return place(after, Vec2::new(if left { -1.0 } else { 1.0 }, 0.0), share);
    }

    // The ends of arms, as on E and T: an upright edge about as long as a bar is thick.
    if !"EFLTZz27ÉÊ".contains(ch) { return None; }
    for (after, side, edge, long, end) in [(false, u, v, lu, lv), (true, v, u, lv, lu)] {
        if edge.x.abs() > 0.2 || side.y.abs() > 0.05 || long < m.cap * 0.12 || end > m.bar * 2.0 { continue; }
        if (p.y - box_.y0).abs() < m.cap * 0.03 || (p.y - box_.y1).abs() < m.cap * 0.03 { continue; }
        let middle = p.y > box_.y0 + box_.height() * 0.3 && p.y < box_.y1 - box_.height() * 0.3;
        // Upwards or downwards, away from the arm.
        let out = Vec2::new(0.0, if after { edge.y.signum() } else { -edge.y.signum() });
        return place(after, out, if middle { 0.55 } else { 1.05 });
    }
    None
}

/// Which corners get one, as in most families with serifs. `at` is how far across the letter the corner is.
fn wanted(ch: char, foot: bool, left: bool, at: f64, x_line: bool) -> Option<f64> {
    let base = crate::names::base(ch);
    let yes = |b: bool| b.then_some(1.0);
    match base {
        'A'..='Z' => match base {
            'J' if foot => None,
            'G' | 'Q' | 'S' | 'C' | 'O' | 'Z' => None,
            'N' if foot => yes(at < 0.5),
            'E' | 'F' | 'L' | 'T' if !foot && !left && base != 'L' => None,
            'E' | 'L' if foot && !left => None,
            'T' if !foot => None,
            'B' | 'D' | 'P' | 'R' if !left && !foot => None,
            _ => Some(1.0),
        },
        'a' | 'd' | 'u' if foot => yes(!left && at > 0.6),
        'b' | 'g' | 'j' | 't' | 'y' | 'z' if foot => None,
        'a' | 'g' | 'q' | 't' | 'z' | 'e' | 'c' | 's' | 'f' if !foot => None,
        'v' | 'w' | 'x' | 'y' if !foot => Some(0.9),
        'k' if !foot => if x_line { Some(0.9) } else { yes(left) },
        'a'..='z' if !foot => yes(left),
        'k' | 'x' | 'v' | 'w' if foot => Some(0.9),
        'a'..='z' => Some(1.0),
        '1' | '4' if foot => Some(1.0),
        _ => None,
    }
}

/// One contour with its places cut and filled.
fn cut(c: &Contour, plan: &[Place], ink: &Ink, m: &Metrics, serifs: &Serifs, traps: &Traps, ratio: f64) -> Contour {
    let n = c.len();
    // Where each piece is cut short, at its start and its end.
    let mut from = vec![0.0; n];
    let mut to = vec![1.0; n];
    let mut fill: Vec<Option<Vec<Node>>> = vec![None; n];
    let mut gone = vec![false; n];
    let mut begin: Vec<Option<Point>> = vec![None; n];
    for p in plan {
        let (h, j) = ((p.at + n - 1) % n, (p.at + p.span - 1) % n);
        for k in 0..p.span { gone[(p.at + k) % n] = true; }
        let (t0, t1, mut nodes) = match p.what {
            What::Trap => trap(c, h, j, p, ink, m, traps),
            What::Serif { after, out, share } => serif(c, h, j, after, out, share, ink, m, serifs, ratio),
        };
        to[h] = t0;
        from[j] = t1;
        // The edge under a serif starts at the serif's own end.
        if let What::Serif { after: false, .. } = p.what { begin[j] = nodes.pop().map(|n| n.p); }
        fill[p.at] = Some(nodes);
    }
    // A piece cut from both ends must have something left.
    for i in 0..n { if to[i] - from[i] < 0.06 { let mid = ((from[i] + to[i]) / 2.0f64).clamp(0.03, 0.97); from[i] = mid - 0.03; to[i] = mid + 0.03; } }
    let mut nodes = vec![];
    for i in 0..n {
        let piece = |nodes: &mut Vec<Node>, k: usize| {
            let s = c.seg(k).subsegment(from[k]..to[k]);
            nodes.push(Node { p: begin[k].unwrap_or(s.p0), out: (!c.is_line(k)).then_some((s.p1, s.p2)) });
        };
        if let Some(f) = fill[i].take() {
            let span = plan.iter().find(|p| p.at == i).map_or(1, |p| p.span);
            nodes.extend(f);
            piece(&mut nodes, (i + span - 1) % n);
        } else if !gone[i] { piece(&mut nodes, i); }
    }
    Contour { nodes }
}

fn trap(c: &Contour, h: usize, j: usize, p: &Place, ink: &Ink, m: &Metrics, t: &Traps) -> (f64, f64, Vec<Node>) {
    let (a, b) = (c.seg(h), c.seg(j));
    let v = if p.span == 1 { c.nodes[p.at].p } else { a.p3.midpoint(b.p0) };
    // The way in halves the white, looked at a little away from the corner, where curves have opened.
    let look = |s: &kurbo::CubicBez, end: bool| { let q = s.eval(if end { 0.8 } else { 0.2 }) - if end { s.p3 } else { s.p0 }; q / q.hypot().max(1e-9) };
    let (u, w) = (look(&a, true), look(&b, false));
    let way = -(u + w);
    let way = if way.hypot() < 0.2 { Vec2::new(-u.y, u.x) } else { way / way.hypot() };
    let half = t.width / 2.0;
    // Beside a stem the notch follows it, and takes only from the other stroke.
    let stem = |s: &kurbo::CubicBez, k: usize, end: bool| { let d = tangent(s, end); c.is_line(k) && d.x.abs() < 0.12 && s.p0.distance(s.p3) > t.width };
    let beside = match (stem(&a, h, true), stem(&b, j, false)) { (true, false) => Some(true), (false, true) => Some(false), _ => None };
    if let Some(first) = beside {
        let way = if first { tangent(&a, true) } else { -tangent(&b, false) };
        let v = if first { a.p3 } else { b.p0 };
        let aside = Vec2::new(way.y, -way.x);
        let aside = if aside.dot(if first { b.eval(0.2) - v } else { a.eval(0.8) - v }) < 0.0 { -aside } else { aside };
        let s = if first { &b } else { &a };
        let at = |k: f64| if first { k } else { 1.0 - k };
        let far = |k: f64| (s.eval(at(k)) - v).dot(aside) >= t.width;
        let mut cut = (1..=40).map(|i| i as f64 / 50.0).find(|&k| far(k)).unwrap_or(0.8);
        let mut lo = (cut - 0.02).max(0.0);
        for _ in 0..14 { let mid = (lo + cut) / 2.0; if far(mid) { cut = mid } else { lo = mid } }
        let q = s.eval(at(cut));
        let room = ink.ray(v + way + aside * half, way).unwrap_or(m.stem * 2.0);
        let deep = t.depth.min(room * 0.6);
        let wide = (q - v).dot(aside);
        let (n0, n1) = (v + way * deep, v + way * deep + aside * wide);
        let (f0, f1) = match t.tip { Tip::Point => (n0, n0 + aside * (wide * 0.2)), _ => (n0, n1) };
        let mut nodes = vec![Node { p: v, out: None }, Node { p: f0, out: None }, Node { p: f1, out: None }];
        if t.tip == Tip::Round {
            let r = (wide / 2.0).min(deep * 0.7);
            let (g0, g1) = (n0 - way * r, n1 - way * r);
            let up = way * (r * 4.0 / 3.0);
            nodes = vec![Node { p: v, out: None }, Node { p: g0, out: Some((g0 + up, g1 + up)) }, Node { p: g1, out: None }];
        }
        if first { return (1.0, cut, nodes); }
        // The other way round.
        let turned = if t.tip == Tip::Round { let r = nodes[1].out.unwrap(); vec![Node { p: q, out: None }, Node { p: nodes[2].p, out: Some((r.1, r.0)) }, Node { p: nodes[1].p, out: None }] }
            else { vec![Node { p: q, out: None }, Node { p: nodes[2].p, out: None }, Node { p: nodes[1].p, out: None }] };
        return (1.0 - cut, 0.0, turned);
    }
    let across = |q: Point| (q - v).cross(way).abs();
    let find = |s: &kurbo::CubicBez, end: bool| {
        let at = |k: f64| if end { 1.0 - k } else { k };
        let mut last = 0.0;
        for i in 1..=30 {
            let k = i as f64 / 30.0 * 0.7;
            if across(s.eval(at(k))) >= half {
                let (mut lo, mut hi) = (last, k);
                for _ in 0..14 { let mid = (lo + hi) / 2.0; if across(s.eval(at(mid))) >= half { hi = mid } else { lo = mid } }
                return at(hi);
            }
            last = k;
        }
        at(0.7)
    };
    let (t0, t1) = (find(&a, true), find(&b, false));
    // Never more than about half of the ink it goes into.
    let room = ink.ray(v + way, way).unwrap_or(m.stem * 2.0);
    let deep = t.depth.min(room * 0.5);
    let (p0, p1) = (a.eval(t0), b.eval(t1));
    let side = |q: Point, half: f64, deep: f64| { let s = (q - v).cross(way).signum(); v + way * deep + Vec2::new(way.y, -way.x) * (s * half) };
    let nodes = match t.tip {
        Tip::Square => vec![Node { p: p0, out: None }, Node { p: side(p0, half, deep), out: None }, Node { p: side(p1, half, deep), out: None }],
        Tip::Point => vec![Node { p: p0, out: None }, Node { p: side(p0, half * 0.16, deep), out: None }, Node { p: side(p1, half * 0.16, deep), out: None }],
        Tip::Round => {
            let start = (deep - half).max(deep * 0.3);
            let (q, r) = (side(p0, half, start), side(p1, half, start));
            let up = way * ((deep - start) * 4.0 / 3.0);
            vec![Node { p: p0, out: None }, Node { p: q, out: Some((q + up, r + up)) }, Node { p: r, out: None }]
        }
    };
    (t0, t1, nodes)
}

#[allow(clippy::too_many_arguments)]
fn serif(c: &Contour, h: usize, j: usize, after: bool, out: Vec2, share: f64, ink: &Ink, m: &Metrics, f: &Serifs, ratio: f64) -> (f64, f64, Vec<Node>) {
    let corner = c.nodes[j].p;
    let side = if after { c.seg(j) } else { c.seg(h) };
    let along = if after { side.p3 - side.p0 } else { side.p0 - side.p3 };
    let long = along.hypot().max(1e-6);
    let s = along / long;
    // Into the letter, square to the edge the serif stands on.
    let level = out.y == 0.0;
    let n = if level { Vec2::new(0.0, s.y.signum()) } else { Vec2::new(s.x.signum(), 0.0) };
    let rise = s.dot(n).max(0.3);
    let tall = long * rise;
    let grown = 1.0 + (ratio - 1.0) * f.grows;
    let mut thick = (f.thickness * grown).max(4.0);
    let mut bracket = f.bracket * if level { 1.0 } else { 0.7 };
    if !level { thick = thick.min(m.stem * 1.2); }
    let k = (tall * 0.46 / (thick + bracket)).min(1.0);
    thick *= k; bracket *= k;
    let on_side = |up: f64| corner + s * (up / rise);
    // Neighbours inside the letter share the white between them.
    let look = on_side(thick * 0.5) + out * 0.5;
    let room = ink.ray(look, out).unwrap_or(f64::MAX);
    let length = (f.length * share * (1.0 + (ratio - 1.0) * f.grows * 0.12)).min(room * 0.38);
    let start = on_side(thick + bracket);
    // Under a slanted stroke the stem itself comes over the serif.
    let length = length.max(((start - corner).dot(out) + length * 0.3).min(room * 0.45));
    let turn = on_side(thick);
    let tip = corner + n * thick + out * length;
    let end = corner + out * length;
    let c1 = start.lerp(tip, 1.0 / 3.0).lerp(start.lerp(turn, 0.86), f.curve);
    let c2 = start.lerp(tip, 2.0 / 3.0).lerp(tip.lerp(turn, 0.8), f.curve);
    let t = (start - corner).hypot() / long;
    if after {
        // Edge, tip, up to the stem.
        (1.0, t, vec![Node { p: end, out: None }, Node { p: tip, out: Some((c2, c1)) }])
    } else {
        (1.0 - t, 0.0, vec![Node { p: start, out: Some((c1, c2)) }, Node { p: tip, out: None }, Node { p: end, out: None }])
    }
}

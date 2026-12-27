//! What is put on finished letters: serifs, ink traps, and corners that aren't sharp. None of them touches the drawing. Where they go is
//! decided once, on the Regular, and each master then gets the same points at its own places, so the
//! weights in between still work.

use crate::outline::{self, tangent, Bend, Contour, Ink, Node, Outline};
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
pub struct Traps {
    pub on: bool,
    pub width: f64,
    pub depth: f64,
    pub tip: Tip,
    /// Also where slanted strokes meet, as in v and M.
    pub slanted: bool,
    /// How much of the curve beside it the notch takes on: at 0 it goes straight in, at 1 it bends as the curve would.
    pub bend: f64,
    /// Between the way it goes and its flat end, in degrees. 90 is square.
    pub angle: f64,
    /// The widest corner that gets one, in degrees of white.
    pub open: f64,
}
impl Default for Traps { fn default() -> Self { Traps { on: false, width: 26.0, depth: 70.0, tip: Tip::Square, slanted: true, bend: 0.0, angle: 90.0, open: 68.0 } } }

/// What becomes of every corner there is.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Edges {
    pub on: bool,
    pub bend: Bend,
    /// How large, where the ink has a corner. Two on one stroke share it, so a large one makes round ends.
    pub size: f64,
    /// How large where the white has one, in the joins.
    pub inside: f64,
    /// How much of the weight it takes: at 0 it is as large in Black as in Extra Light.
    pub grows: f64,
}
impl Default for Edges { fn default() -> Self { EDGES[1].1 } }
pub const EDGES: [(&str, Edges); 6] = [
    ("Soft", Edges { on: false, bend: Bend::Round, size: 10.0, inside: 0.0, grows: 0.5 }),
    ("Rounded", Edges { on: false, bend: Bend::Round, size: 26.0, inside: 8.0, grows: 0.5 }),
    ("Pill", Edges { on: false, bend: Bend::Round, size: 200.0, inside: 0.0, grows: 0.5 }),
    ("Bevel", Edges { on: false, bend: Bend::Straight, size: 24.0, inside: 0.0, grows: 0.5 }),
    ("Scoop", Edges { on: false, bend: Bend::Scoop, size: 26.0, inside: 0.0, grows: 0.5 }),
    ("Notch", Edges { on: false, bend: Bend::Notch, size: 18.0, inside: 0.0, grows: 0.5 }),
];

/// Changes the corners of all three masters alike: which ones there are is seen on the Regular.
pub fn edge(all: [Outline; 3], stem: f64, bars: [f64; 3], e: &Edges) -> [Outline; 3] {
    if !e.on || (e.size <= 0.0 && e.inside <= 0.0) { return all; }
    let sizes: Vec<Vec<f64>> = all[1].iter().map(|c| (0..c.len()).map(|i| {
        let (u, v) = (tangent(&c.seg((i + c.len() - 1) % c.len()), true), tangent(&c.seg(i), false));
        let turn = u.cross(v).atan2(u.dot(v));
        // Less than 20 degrees is a curve in two pieces, not a corner.
        if turn.abs() < 0.35 { 0.0 } else if turn > 0.0 { e.size } else { e.inside }
    }).collect()).collect();
    // The end of a stroke may go as round as it can. Where a stroke turns, as in L, a corner larger than the
    // stroke is thick would leave it thin there.
    let ends: Vec<Vec<bool>> = all[1].iter().zip(&sizes).map(|(c, s)| {
        let n = c.len();
        let short: Vec<bool> = (0..n).map(|i| c.is_line(i) && s[i] > 0.0 && s[(i + 1) % n] > 0.0 && c.nodes[i].p.distance(c.nodes[(i + 1) % n].p) < stem * 1.7).collect();
        (0..n).map(|i| short[i] || short[(i + n - 1) % n]).collect()
    }).collect();
    let mut k = 0;
    all.map(|o| {
        let grown = (bars[k] / bars[1].max(1.0)).powf(e.grows);
        let most = bars[k];
        k += 1;
        o.into_iter().zip(sizes.iter().zip(&ends)).map(|(mut c, (s, ends))| {
            for (n, (s, end)) in c.nodes.iter_mut().zip(s.iter().zip(ends)) { n.soft = if *end { s * grown } else { (s * grown).min(most) }; n.bend = e.bend; }
            outline::soften(&c, true)
        }).collect()
    })
}

/// A letter that goes without.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Without { pub serifs: bool, pub traps: bool, pub edges: bool }

/// Details that are one letter's own, instead of the ones every letter has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Own { pub serifs: Option<Serifs>, pub traps: Option<Traps>, pub edges: Option<Edges> }

/// The three masters with their details on.
pub fn dress(ch: char, plain: &[Outline; 3], m: &Metrics, bars: [f64; 3], serifs: &Serifs, traps: &Traps) -> [Outline; 3] {
    let plan = plan(Some(crate::names::plain(ch)), false, &plain[1], m, serifs.on, traps);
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

/// One shape of a logotype with its serifs. It can stand anywhere and in any size, so its own height is the measure and
/// not the lines of a font. A shape that isn't a letter gets one at every straight end, and so does a letter that has
/// none in most families, like G: whoever turns them on wants to see some.
pub fn serifed(letter: Option<char>, o: &Outline, serifs: &Serifs) -> Outline {
    let Some(b) = outline::bounds(o).filter(|_| serifs.on) else { return o.clone() };
    let stem = crate::weight::stroke(&[o], true).unwrap_or(b.width()).min(b.width());
    let bar = crate::weight::stroke(&[o], false).unwrap_or(stem).min(stem * 1.3);
    let m = Metrics { stem, bar, cap: b.height(), x_height: b.height() * 0.75, ..Metrics::default() };
    let none = Traps::default();
    let mut places = plan(letter.map(crate::names::plain), true, o, &m, true, &none);
    if places.iter().all(Vec::is_empty) { places = plan(None, true, o, &m, true, &none); }
    let ink = Ink::new(o);
    o.iter().zip(&places).map(|(c, p)| if p.is_empty() { c.clone() } else { cut(c, p, &ink, &m, serifs, &none, 1.0) }).collect()
}

/// Something in place of a node, or of two nodes close together.
#[derive(Clone, Copy, Debug)]
struct Place { at: usize, span: usize, what: What }
#[derive(Clone, Copy, Debug)]
enum What {
    /// `wide`: a corner with room in it, where the notch goes in halfway between the strokes even beside a stem.
    Trap { wide: bool },
    /// `after`: the side of the stem follows the corner, rather than leading to it. `out` is where the serif points.
    Serif { after: bool, out: Vec2, share: f64 },
}

/// Without a letter, every straight end is as good as another. `free`: it doesn't stand on the lines of a font.
fn plan(ch: Option<char>, free: bool, o: &Outline, m: &Metrics, serifs: bool, traps: &Traps) -> Vec<Vec<Place>> {
    o.iter().map(|c| {
        let mut all: Vec<Place> = vec![];
        if serifs && c.area() > 0.0 { all.extend((0..c.len()).filter_map(|i| serif_at(ch, free, o, c, i, m))); }
        if traps.on {
            let n = c.len();
            let mut i = 0;
            while i < n {
                if all.iter().any(|p| p.at == i) { i += 1; continue; }
                let short = n > 4 && c.seg(i).p0.distance(c.seg(i).p3) < m.stem * 0.22;
                for span in if short { vec![2, 1] } else { vec![1] } {
                    let Some(turn) = crotch(c, i, span, m, traps) else { continue };
                    if !all.iter().any(|p| (0..span).any(|k| p.at == (i + k) % n)) {
                        all.push(Place { at: i, span, what: What::Trap { wide: turn < 105.0 } });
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

/// How far the outline turns where two strokes close in on each other with little white between them.
fn crotch(c: &Contour, i: usize, span: usize, m: &Metrics, t: &Traps) -> Option<f64> {
    let slanted = t.slanted;
    let n = c.len();
    let (h, j) = ((i + n - 1) % n, (i + span - 1) % n);
    let (a, b) = (c.seg(h), c.seg(j));
    if span == 2 && !(tangent(&a, true).cross(tangent(&c.seg(i), false)) < 0.1 && tangent(&c.seg(i), true).cross(tangent(&b, false)) < 0.1) { return None; }
    let (u, v) = (tangent(&a, true), tangent(&b, false));
    // Ink is on the left, so a turn to the right closes in on white.
    if u.cross(v) > -0.05 && u.dot(v) > -0.98 { return None; }
    let turn = u.dot(v).clamp(-1.0, 1.0).acos().to_degrees();
    if !(180.0 - t.open..179.0).contains(&turn) { return None; }
    let room = |s: &kurbo::CubicBez| s.p0.distance(s.p3) > m.stem * 0.5;
    let straight = c.is_line(h) && c.is_line(j);
    let upright = u.x.abs() < 0.1 || v.x.abs() < 0.1;
    // Inside a bowl there is no room for one.
    ((c.area() > 0.0 || straight) && room(&a) && room(&b) && (slanted || !(straight && !upright)) && (slanted || !straight)).then_some(turn)
}

/// Whether a serif goes on this corner, by where it is and by what the letter is.
fn serif_at(letter: Option<char>, free: bool, o: &Outline, c: &Contour, i: usize, m: &Metrics) -> Option<Place> {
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
    let ch = letter.unwrap_or(' ');
    let place = |after, out, share| Some(Place { at: i, span: 1, what: What::Serif { after, out, share } });

    // Feet and heads: a level edge, and a side that rises from it.
    let lines = [0.0, m.x_height, m.cap, m.ascender, m.descender];
    let on_line = free || lines.iter().any(|y| (p.y - y).abs() < m.cap * 0.02);
    for (after, side, edge, long) in [(false, u, v, lu), (true, v, u, lv)] {
        if edge.y.abs() > 0.09 || side.y.abs() < 0.5 || long < m.x_height * 0.3 || !on_line { continue; }
        let foot = edge.x > 0.0;
        // At a foot the edge runs right; the left corner comes before it.
        let left = foot != after;
        // The arms of a k end lower than its stem.
        let low = if free { p.y < box_.y1 - box_.height() * 0.1 } else { (p.y - m.x_height).abs() < m.cap * 0.02 };
        let share = if letter.is_none() { 1.0 } else { wanted(ch, foot, left, (p.x - box_.x0) / box_.width().max(1.0), low && ch.is_lowercase())? };
        // Where two strokes run together, as at the foot of a v, there is no end to put it on.
        let far = if after { &a } else { &b };
        let other = if after { c.seg((h + n - 1) % n) } else { c.seg((i + 1) % n) };
        // In a heavy B the bowl begins soon after the stem. It leaves level, unlike the leg of a v, and only its start says so.
        let next_side = if free { if after { -tangent(&other, true) } else { tangent(&other, false) } } else { let d = if after { other.p0 - other.p3 } else { other.p3 - other.p0 }; d / d.hypot().max(1e-9) };
        let away = if after { side } else { -side };
        let narrow = far.p0.distance(far.p3) < m.stem * 2.0;
        if narrow && next_side.y * away.y > 0.0 && next_side.cross(away).abs() > 0.28 && !("NM".contains(ch) && !foot && side.x.abs() < 0.08) { return None; }
        return place(after, Vec2::new(if left { -1.0 } else { 1.0 }, 0.0), share);
    }

    // The ends of arms, as on E and T: an upright edge about as long as a bar is thick.
    if letter.is_some() && !"EFLTZz27ÉÊ".contains(ch) { return None; }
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
            What::Trap { wide } => trap(c, h, j, p, wide, ink, m, traps),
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
            nodes.push(Node::new(begin[k].unwrap_or(s.p0), (!c.is_line(k)).then_some((s.p1, s.p2))));
        };
        if let Some(f) = fill[i].take() {
            let span = plan.iter().find(|p| p.at == i).map_or(1, |p| p.span);
            nodes.extend(f);
            piece(&mut nodes, (i + span - 1) % n);
        } else if !gone[i] { piece(&mut nodes, i); }
    }
    Contour::of(nodes)
}

/// The way a notch goes: straight in from `v`, or round on an arc.
struct Way { v: Point, dir: Vec2, turn: f64 }

impl Way {
    fn dir(&self, s: f64) -> Vec2 { Vec2::from_angle(self.dir.atan2() + self.turn * s) }
    /// `s` along the way in, and `off` to the left of it.
    fn at(&self, s: f64, off: f64) -> Point {
        let (d, l) = (self.dir, left(self.dir));
        let q = if self.turn.abs() < 1e-7 { self.v + d * s } else { let a = self.turn * s; self.v + d * (a.sin() / self.turn) + l * ((1.0 - a.cos()) / self.turn) };
        q + left(self.dir(s)) * off
    }
    /// The handles between two points of a side, leaving `from` along the way at `s` and reaching `to` along it at `t`.
    fn side(&self, from: Point, s: f64, to: Point, t: f64) -> (Point, Point) {
        let turn = (self.turn * (t - s)).abs();
        let k = from.distance(to) * if turn < 1e-4 { 1.0 / 3.0 } else { 4.0 / 3.0 * (turn / 4.0).tan() / (2.0 * (turn / 2.0).sin()) };
        let back = if t < s { -1.0 } else { 1.0 };
        (from + self.dir(s) * (k * back), to - self.dir(t) * (k * back))
    }
}
fn left(d: Vec2) -> Vec2 { Vec2::new(-d.y, d.x) }

/// How sharply a side curves near one of its ends, to the left as a plus.
fn curving(s: &kurbo::CubicBez, at_end: bool) -> f64 {
    let half = if at_end { s.subsegment(0.5..1.0) } else { s.subsegment(0.0..0.5) };
    let (u, v) = (tangent(&half, false), tangent(&half, true));
    let long = (half.p0.distance(half.p3) + half.p0.distance(half.p1) + half.p1.distance(half.p2) + half.p2.distance(half.p3)) / 2.0;
    u.cross(v).atan2(u.dot(v)) / long.max(1.0)
}

#[allow(clippy::too_many_arguments)]
fn trap(c: &Contour, h: usize, j: usize, p: &Place, wide: bool, ink: &Ink, m: &Metrics, t: &Traps) -> (f64, f64, Vec<Node>) {
    let (a, b) = (c.seg(h), c.seg(j));
    let mut v = if p.span == 1 { c.nodes[p.at].p } else { a.p3.midpoint(b.p0) };
    // The way in halves the white, looked at a little away from the corner, where curves have opened.
    let look = |s: &kurbo::CubicBez, end: bool| { let q = s.eval(if end { 0.8 } else { 0.2 }) - if end { s.p3 } else { s.p0 }; q / q.hypot().max(1e-9) };
    let (u, w) = (look(&a, true), look(&b, false));
    let way = -(u + w);
    let mut way = if way.hypot() < 0.2 { Vec2::new(-u.y, u.x) } else { way / way.hypot() };
    let half = t.width / 2.0;
    // Beside a stem the notch follows it, and takes only from the other stroke.
    let stem = |s: &kurbo::CubicBez, k: usize, end: bool| { let d = tangent(s, end); !wide && c.is_line(k) && d.x.abs() < 0.12 && s.p0.distance(s.p3) > t.width };
    let beside = match (stem(&a, h, true), stem(&b, j, false)) { (true, false) => Some(true), (false, true) => Some(false), _ => None };
    // Following a curve, it is the curve it runs beside: the edge of an arch goes on into the stem.
    let (round_a, round_b) = (!c.is_line(h), !c.is_line(j));
    let bends = t.bend != 0.0 && (round_a || round_b);
    let beside = if bends && round_a != round_b { Some(round_a) } else { beside };
    // Where each side starts on its stroke, how far to the left of the way in it runs, and how much ink there is to go into.
    let (t0, t1, p0, p1, o0, o1, room);
    if let Some(first) = beside {
        way = if first { tangent(&a, true) } else { -tangent(&b, false) };
        v = if first { a.p3 } else { b.p0 };
        let aside = left(way);
        let sign = if aside.dot(if first { b.eval(0.2) - v } else { a.eval(0.8) - v }) < 0.0 { -1.0 } else { 1.0 };
        let aside = aside * sign;
        let s = if first { &b } else { &a };
        let at = |k: f64| if first { k } else { 1.0 - k };
        let far = |k: f64| (s.eval(at(k)) - v).dot(aside) >= t.width;
        let mut cut = (1..=40).map(|i| i as f64 / 50.0).find(|&k| far(k)).unwrap_or(0.8);
        let mut lo = (cut - 0.02).max(0.0);
        for _ in 0..14 { let mid = (lo + cut) / 2.0; if far(mid) { cut = mid } else { lo = mid } }
        let q = s.eval(at(cut));
        let off = (q - v).dot(aside) * sign;
        // Bending, what stops it is looked for along the way.
        room = if bends { t.depth * 2.0 } else { ink.ray(v + way + aside * half, way).unwrap_or(m.stem * 2.0) * 0.6 };
        if first { (t0, t1, p0, p1, o0, o1) = (1.0, cut, v, q, 0.0, off); } else { (t0, t1, p0, p1, o0, o1) = (1.0 - cut, 0.0, q, v, off, 0.0); }
    } else {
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
        (t0, t1) = (find(&a, true), find(&b, false));
        (p0, p1) = (a.eval(t0), b.eval(t1));
        let off = |q: Point| (q - v).dot(left(way)).signum() * half;
        (o0, o1) = (off(p0), off(p1));
        // Never more than about half of the ink it goes into.
        room = ink.ray(v + way, way).unwrap_or(m.stem * 2.0) * 0.5;
    }
    let mut deep = t.depth.min(room);

    // Between two curves it takes the middle of them.
    let curved = [(h, &a, true), (j, &b, false)].into_iter().filter(|(k, ..)| !c.is_line(*k)).map(|(_, s, end)| curving(s, end) * if end { 1.0 } else { -1.0 }).collect::<Vec<_>>();
    let turn = if bends { (curved.iter().sum::<f64>() / curved.len() as f64 * t.bend).clamp(-0.5 / t.width, 0.5 / t.width).clamp(-1.2 / deep, 1.2 / deep) } else { 0.0 };
    let line = Way { v, dir: way, turn };
    let (inner, outer) = (o0.min(o1), o0.max(o1));
    if bends {
        // It stops before it would come out at the other side of the stroke.
        for i in 5..=16 {
            let s = deep * i as f64 / 16.0;
            let out = left(line.dir(s));
            let thin = |edge: f64, d: Vec2| ink.ray(line.at(s, edge), d).is_some_and(|r| r < m.stem * 0.22);
            if thin(outer, out) || thin(inner, -out) || thin((inner + outer) / 2.0, line.dir(s)) { deep = deep * (i - 1) as f64 / 16.0; break; }
        }
    }
    // A side is a line, unless it bends.
    let join = |from: Point, s: f64, to: Point, t: f64| bends.then(|| line.side(from, s, to, t));
    let nodes = match t.tip {
        Tip::Round => {
            let r = ((o0 - o1).abs() / 2.0).min(deep * 0.7);
            let s = deep - r;
            let (e0, e1) = (line.at(s, o0), line.at(s, o1));
            let up = line.dir(s) * (r * 4.0 / 3.0);
            vec![Node::new(p0, join(p0, 0.0, e0, s)), Node::new(e0, Some((e0 + up, e1 + up))), Node::new(e1, join(e1, s, p1, 0.0))]
        }
        Tip::Point => {
            // Beside a stem the point stays on the stem's side.
            let (n0, n1) = match beside { Some(true) => (0.0, o1 * 0.2), Some(false) => (o0 * 0.2, 0.0), None => (o0 * 0.16, o1 * 0.16) };
            let (e0, e1) = (line.at(deep, n0), line.at(deep, n1));
            vec![Node::new(p0, join(p0, 0.0, e0, deep)), Node::new(e0, None), Node::new(e1, join(e1, deep, p1, 0.0))]
        }
        Tip::Square => {
            // One side goes further in than the other when the end is cut at an angle; beside a stem, the stem's side.
            let slope = 1.0 / t.angle.clamp(20.0, 160.0).to_radians().tan();
            let more = (o0 - o1).abs() / 2.0 * slope * if beside == Some(false) { -1.0 } else { 1.0 };
            // Where the ink is short the whole notch is, so that the angle stays what was asked for.
            let deep = deep.min((room - more.abs()).max(room * 0.4));
            let to = |s: f64| s.clamp(deep * 0.1, room.max(deep));
            let (s0, s1) = (to(deep + more), to(deep - more));
            let (e0, e1) = (line.at(s0, o0), line.at(s1, o1));
            vec![Node::new(p0, join(p0, 0.0, e0, s0)), Node::new(e0, None), Node::new(e1, join(e1, s1, p1, 0.0))]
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
        (1.0, t, vec![Node::new(end, None), Node::new(tip, Some((c2, c1)))])
    } else {
        (1.0 - t, 0.0, vec![Node::new(start, Some((c1, c2))), Node::new(tip, None), Node::new(end, None)])
    }
}

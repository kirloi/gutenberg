//! Looks for what an eye trips over and a hand can miss: a stem of 82 where the others have 80, a foot just
//! off the line, a curve with a kink in it, letters that touch. Everything found can be put right, or left.

use crate::family::{Family, Mode, Project};
use crate::kerning::stop;
use crate::outline::{self, tangent, Contour, Ink, Outline};
use kurbo::{ParamCurveArclen, Point, Vec2};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind { Strokes, Lines, Curves, Points, Room, Touching, Weights }
pub const KINDS: [(Kind, &str, &str); 7] = [
    (Kind::Strokes, "Strokes", "As thick as the others"), (Kind::Lines, "Lines", "On the lines, level and upright"), (Kind::Curves, "Curves", "Smooth all along"),
    (Kind::Points, "Points", "None on top of another"), (Kind::Room, "Room", "Alike beside alike sides"), (Kind::Touching, "Touching", "Letters stay apart"), (Kind::Weights, "Weights", "Holes stay open"),
];

#[derive(Clone, Debug, PartialEq)]
enum Repair { /// These points, each by so much.
    Move(Vec<(usize, usize, Vec2)>), Smooth(Vec<(usize, usize)>), Tidy, /// Room on the left and on the right.
    Room(f64, f64), Kern { with: char, stop: usize, by: f64 }, Finer { heavy: bool } }

#[derive(Clone, Debug, PartialEq)]
pub struct Find {
    pub kind: Kind,
    pub letter: char,
    /// The one after it, where it is about two.
    pub with: Option<char>,
    /// Which of the letter's shapes, or its drawing.
    pub layer: Option<usize>,
    pub says: String,
    /// Where to look, as points of the drawing.
    pub at: Vec<Point>,
    pub weight: f64,
    repair: Repair,
}

impl Find {
    /// The same thing found again has the same key, so that it can be left alone.
    pub fn key(&self) -> String { format!("{} {}", self.letter, self.says) }
    /// Two letters that touch are one thing to put right, in whatever weight.
    pub fn is_like(&self, o: &Find) -> bool { (self.kind, self.letter, self.with, self.layer) == (o.kind, o.letter, o.with, o.layer) && (self.with.is_some() || self.says == o.says) }
}

/// One set of points: a letter's drawing, or a layer of it.
struct Source { letter: char, layer: Option<usize>, outline: Outline }

fn sources(p: &Project, f: &Family) -> Vec<Source> {
    let mut all = vec![];
    for (c, o) in &f.drawn { if !p.bare.contains(c) && (p.letters.contains_key(c) || p.edits.contains_key(c)) { all.push(Source { letter: *c, layer: None, outline: p.drawing(*c).unwrap_or_else(|| o.clone()) }); } }
    for (c, l) in &p.layers { for (i, l) in l.iter().enumerate() { if l.on && l.mode != Mode::Guide && l.line.is_none() { all.push(Source { letter: *c, layer: Some(i), outline: l.outline() }); } } }
    all
}

/// 0 capitals, 1 small letters, 2 figures.
fn class(c: char) -> Option<usize> { if c.is_uppercase() { Some(0) } else if c.is_lowercase() { Some(1) } else if c.is_ascii_digit() { Some(2) } else { None } }

/// The value most of them have, when most of them have one.
fn usual(all: &[f64], near: f64) -> Option<f64> {
    let count = |v: f64| all.iter().filter(|k| (*k - v).abs() <= near).count();
    let best = all.iter().copied().max_by_key(|v| (count(*v), -(v * 10.0) as i64))?;
    let n = count(best);
    (n >= 3 && n * 2 > all.len()).then_some(best)
}

fn number(v: f64) -> String { if (v - v.round()).abs() < 0.05 { format!("{v:.0}") } else { format!("{v:.1}") } }

/// The two sides of every straight stroke: contour and side each, and how thick it is.
fn strokes(o: &[Contour], standing: bool) -> Vec<((usize, usize), (usize, usize), f64)> {
    // Turned so that a stroke always stands: ink is on the left of the way the outline runs.
    let at = |p: Point| if standing { p } else { Point::new(-p.y, p.x) };
    let mut sides = vec![];
    for (c, k) in o.iter().enumerate() { for i in 0..k.sides() { if k.is_line(i) {
        let s = k.seg(i);
        let (a, b) = (at(s.p0), at(s.p3));
        if (a.x - b.x).abs() < 0.6 && (a.y - b.y).abs() > 90.0 { sides.push(((c, i), a, b)); }
    } } }
    let mut all = vec![];
    for (r, a, b) in sides.iter().filter(|s| s.2.y > s.1.y) {
        let other = sides.iter().filter(|s| s.2.y < s.1.y && s.1.x < a.x - 8.0).filter(|s| { let shared = b.y.min(s.1.y) - a.y.max(s.2.y); shared > 60.0_f64.max(0.55 * (b.y - a.y).min(s.1.y - s.2.y)) }).max_by(|p, q| p.1.x.total_cmp(&q.1.x));
        if let Some((l, p, _)) = other { all.push((*l, *r, a.x - p.x)); }
    }
    all
}

pub fn look(p: &Project, f: &Family) -> Vec<Find> {
    let all = sources(p, f);
    let mut found = vec![];
    let m = &f.metrics;
    let find = |kind, s: &Source, says: String, at: Vec<Point>, repair| Find { kind, letter: s.letter, with: None, layer: s.layer, says, at, weight: 400.0, repair };
    let ends = |s: &Source, (c, i): (usize, usize)| { let k = s.outline[c].seg(i); [k.p0, k.p3] };
    let both = |s: &Source, (c, i): (usize, usize), by: Vec2| vec![(c, i, by), (c, (i + 1) % s.outline[c].len(), by)];

    // Strokes: what most letters of a kind have. Letters with many strokes have finer ones on purpose.
    for standing in [true, false] {
        let mut group: BTreeMap<usize, Vec<_>> = BTreeMap::new();
        for s in all.iter().filter(|s| !"MNWmwæœ".contains(s.letter)) { if let Some(k) = class(s.letter) { for t in strokes(&s.outline, standing) { group.entry(k).or_default().push((s, t)); } } }
        for all in group.values() {
            let Some(want) = usual(&all.iter().map(|a| a.1 .2).collect::<Vec<_>>(), 0.6) else { continue };
            for (s, (l, r, t)) in all {
                let off = t - want;
                if off.abs() < 0.9 || off.abs() > want * 0.14 { continue; }
                // The side in the letter gives way, and the one on its edge stays.
                let b = outline::bounds(&s.outline).unwrap();
                let (first, last) = (ends(s, *l)[0], ends(s, *r)[0]);
                let left = if standing { (first.x - b.x0).abs() > (last.x - b.x1).abs() } else { (first.y - b.y1).abs() > (last.y - b.y0).abs() };
                // Turned a quarter, left is above.
                let by = |v: f64| if standing { Vec2::new(v, 0.0) } else { Vec2::new(0.0, -v) };
                let moves = if left { both(s, *l, by(off)) } else { both(s, *r, by(-off)) };
                let at = [ends(s, *l), ends(s, *r)].map(|e| e[0].midpoint(e[1])).to_vec();
                found.push(find(Kind::Strokes, s, format!("A {} of {} where most have {}", if standing { "stem" } else { "bar" }, number(*t), number(want)), at, Repair::Move(moves)));
            }
        }
    }

    // Lines: flat tops and feet on the line they are nearly on, and curves as far past it as the others.
    for (k, (name, line)) in [("baseline", 0.0), ("x-height", m.x_height), ("height of the capitals", m.cap), ("ascender", m.ascender)].into_iter().enumerate() {
        if k == 3 && (m.ascender - m.cap).abs() < 14.0 { continue; }
        let below = k == 0;
        let (mut flat, mut round) = (vec![], vec![]);
        for s in &all {
            if class(s.letter).is_none() || (k == 1 && !s.letter.is_lowercase()) { continue; }
            let b = outline::bounds(&s.outline).unwrap();
            for (c, o) in s.outline.iter().enumerate() { if o.area() < 0.0 { continue; } for i in 0..o.len() {
                let (n, before) = (&o.nodes[i], (i + o.len() - 1) % o.len());
                // What isn't at the end of the shape is a join, and may be anywhere.
                let edge = (n.p.y - if below { b.y0 } else { b.y1 }).abs() < 10.0;
                if !edge || (n.p.y - line).abs() > 22.0 { continue; }
                if i < o.sides() && o.is_line(i) { let z = o.nodes[(i + 1) % o.len()].p; if (z.y - n.p.y).abs() < 0.6 && (z.x - n.p.x).abs() > 12.0 && (n.p.y - line).abs() < 9.0 { flat.push((s, (c, i), n.p.y)); } }
                else if n.out.is_some() && o.nodes[before].out.is_some() && n.soft <= 0.0 {
                    let (u, v) = (tangent(&o.seg(before), true), tangent(&o.seg(i), false));
                    if u.y.abs() < 0.05 && v.y.abs() < 0.05 { round.push((s, (c, i), n.p.y)); }
                }
            } }
        }
        if let Some(want) = usual(&flat.iter().map(|k| k.2).collect::<Vec<_>>(), 0.3) {
            for (s, side, y) in &flat { if (y - want).abs() > 0.45 { let e = ends(s, *side); found.push(find(Kind::Lines, s, format!("{} {} the {name}", number((y - want).abs()), if *y > want { "over" } else { "under" }), e.to_vec(), Repair::Move(both(s, *side, Vec2::new(0.0, want - y))))); } }
        }
        if let Some(want) = usual(&round.iter().map(|k| k.2).collect::<Vec<_>>(), 1.2) {
            for (s, (c, i), y) in &round { if (y - want).abs() > 2.6 { found.push(find(Kind::Lines, s, format!("Its curve goes {} past the {name}, and most go {}", number((y - line) * if below { -1.0 } else { 1.0 }), number((want - line) * if below { -1.0 } else { 1.0 })), vec![s.outline[*c].nodes[*i].p], Repair::Move(vec![(*c, *i, Vec2::new(0.0, want - y))]))); } }
        }
    }
    for s in &all { for (c, o) in s.outline.iter().enumerate() { for i in 0..o.sides() {
        let z = (i + 1) % o.len();
        let (a, b) = (o.nodes[i].p, o.nodes[z].p);
        let d = b - a;
        // Straight sides that are nearly level or upright.
        if o.is_line(i) && d.hypot() > 40.0 {
            let up = d.x.abs() < d.y.abs();
            let off = if up { d.x } else { d.y };
            if off.abs() > 0.3 && off.abs() <= (d.hypot() * 0.02).clamp(1.0, 3.0) {
                let half = if up { Vec2::new(off / 2.0, 0.0) } else { Vec2::new(0.0, off / 2.0) };
                found.push(find(Kind::Lines, s, format!("A side that is {} short of {}", number(off.abs()), if up { "upright" } else { "level" }), vec![a, b], Repair::Move(vec![(c, i, half), (c, z, -half)])));
            }
        }
        // Points on top of each other.
        if o.len() > 3 && a.distance(b) < 1.5 && o.nodes.iter().all(|n| n.soft <= 0.0) { found.push(find(Kind::Points, s, "Two points in one place".into(), vec![a], Repair::Tidy)); }
        // Where a curve goes on, but not quite the same way.
        let before = (i + o.len() - 1) % o.len();
        if (o.open && i == 0) || o.nodes[i].soft > 0.0 || (o.is_line(i) && o.is_line(before)) { continue; }
        let (p, q) = (o.seg(before), o.seg(i));
        if p.arclen(0.5) < 10.0 || q.arclen(0.5) < 10.0 { continue; }
        let (u, v) = (tangent(&p, true), tangent(&q, false));
        let turn = u.cross(v).atan2(u.dot(v)).to_degrees().abs();
        if turn > 1.2 && turn < 9.0 { found.push(find(Kind::Curves, s, format!("A kink of {}° in a curve", number(turn)), vec![a], Repair::Smooth(vec![(c, i)]))); }
    } } }

    rooms(p, f, &mut found);
    touching(f, &mut found);
    // Holes that close at the ends of the family.
    for (heavy, k, name, w) in [(true, 2, "Black", 900.0), (false, 0, "Extra Light", 200.0)] {
        if !f.weights.iter().any(|w| if heavy { *w > 400 } else { *w < 400 }) { continue; }
        for g in f.glyphs.values().filter(|g| !g.built) {
            for (a, b) in g.plain[1].iter().zip(&g.plain[k]) {
                if a.is_empty() || a.area() >= 0.0 { continue; }
                let small = |c: &Contour| c.bounds().width().min(c.bounds().height());
                if small(a) > 24.0 && (small(b) < 14.0 || b.area() >= 0.0) {
                    found.push(Find { kind: Kind::Weights, letter: g.ch, with: None, layer: None, says: format!("Its hole nearly closes in {name}"), at: vec![], weight: w, repair: Repair::Finer { heavy } });
                    break;
                }
            }
        }
    }
    found.sort_by(|a, b| (a.kind, a.letter, a.layer, &a.says).cmp(&(b.kind, b.letter, b.layer, &b.says)));
    // The same thing in a few places of a letter is one thing to put right. A point can be in two of them, and moves once.
    found.dedup_by(|b, a| {
        if a.key() != b.key() || a.layer != b.layer { return false; }
        a.at.append(&mut b.at);
        match (&mut a.repair, &mut b.repair) {
            (Repair::Move(a), Repair::Move(b)) => for m in b.drain(..) { if !a.iter().any(|k| (k.0, k.1) == (m.0, m.1)) { a.push(m); } },
            (Repair::Smooth(a), Repair::Smooth(b)) => a.append(b),
            _ => {}
        }
        true
    });
    found.retain(|k| !p.leave.contains(&k.key()));
    found
}

/// Sides that look alike and don't have the same room. Only room given by hand can be wrong like that.
fn rooms(p: &Project, f: &Family, found: &mut Vec<Find>) {
    for (left, set) in [(true, "bhklmnpr"), (true, "cdeoq"), (true, "BDEFHKLMNPR"), (true, "CGOQ"), (false, "adhmnqu"), (false, "bop"), (false, "HMN"), (false, "DOQ")] {
        let all: Vec<(char, f64)> = set.chars().filter_map(|c| { let g = f.glyphs.get(&c)?; let (s, b) = (g.at(400.0), outline::bounds(&g.at(400.0).outline)?); Some((c, if left { b.x0 } else { s.advance - b.x1 })) }).collect();
        let Some(want) = usual(&all.iter().map(|a| a.1).collect::<Vec<_>>(), 2.5) else { continue };
        for (c, v) in &all {
            let off = v - want;
            if off.abs() < 3.5 || !p.sides.contains_key(c) { continue; }
            let like: Vec<String> = all.iter().filter(|a| (a.1 - want).abs() <= 2.5).take(3).map(|a| a.0.to_string()).collect();
            found.push(Find { kind: Kind::Room, letter: *c, with: None, layer: None, says: format!("{} {} room on the {} than {}", number(off.abs().round()), if off > 0.0 { "more" } else { "less" }, if left { "left" } else { "right" }, like.join(", ")), at: vec![], weight: 400.0, repair: if left { Repair::Room(-off, 0.0) } else { Repair::Room(0.0, -off) } });
        }
    }
}

/// Letters that run into the next one, at the ends of the family and in the Regular.
fn touching(f: &Family, found: &mut Vec<Find>) {
    let set: Vec<char> = f.glyphs.keys().copied().filter(|c| c.is_ascii_alphabetic()).collect();
    let heights: Vec<f64> = (0..64).map(|i| m_low(f) + i as f64 * 20.0 + 3.0).collect();
    // The Regular first: what is put right there is right in the others too.
    let mut ends: Vec<u16> = [f.weights.iter().find(|w| **w == 400), f.weights.first(), f.weights.last()].into_iter().flatten().copied().collect();
    ends.dedup();
    let mut seen = std::collections::BTreeSet::new();
    for w in ends {
        let sides: BTreeMap<char, (Vec<Option<(f64, f64)>>, f64)> = set.iter().map(|c| {
            let s = f.glyphs[c].at(w as f64);
            let ink = Ink::new(&s.outline);
            (*c, (heights.iter().map(|y| { let r = ink.runs(*y, true); Some((r.first()?.0, r.last()?.1)) }).collect(), s.advance))
        }).collect();
        for (a, (left, advance)) in &sides { for (b, (right, _)) in &sides {
            // A capital after a small letter is hardly ever written.
            if a.is_lowercase() && b.is_uppercase() || seen.contains(&(*a, *b)) { continue; }
            let room = left.iter().zip(right).filter_map(|(l, r)| Some(advance - l.as_ref()?.1 + r.as_ref()?.0)).fold(f64::MAX, f64::min) + f.kern(*a, *b, w as f64);
            if room < 2.0 {
                seen.insert((*a, *b));
                let name = crate::family::WEIGHTS.iter().find(|k| k.1 == w).map_or(String::new(), |k| k.0.replace("Extra", "Extra "));
                found.push(Find { kind: Kind::Touching, letter: *a, with: Some(*b), layer: None, says: format!("{a} and {b} touch in {name}"), at: vec![], weight: w as f64, repair: Repair::Kern { with: *b, stop: stop(w as f64), by: (14.0 - room).ceil() } });
            }
        } }
    }
}
fn m_low(f: &Family) -> f64 { f.metrics.descender - 60.0 }

/// Puts one of them right.
fn mend(p: &mut Project, f: &Family, find: &Find) {
    let c = find.letter;
    match &find.repair {
        Repair::Kern { with, stop, by } => {
            let key = p.kerning.target(c, *with, false);
            f.keep_pair(&mut p.kerning, &key);
            let now = p.kerning.value(&key, *stop);
            p.kerning.set(&key, *stop, (now + by).round());
            return;
        }
        Repair::Room(l, r) => { let s = p.sides.entry(c).or_default(); s.left = (s.left + l).round(); s.right = (s.right + r).round(); return; }
        Repair::Finer { heavy } => { let t = if *heavy { &mut p.heavy_trims } else { &mut p.thin_trims }.entry(c).or_default(); t.stroke = (t.stroke - 0.05).max(0.6); return; }
        _ => {}
    }
    let Some(mut o) = (match find.layer { Some(i) => p.layers.get(&c).and_then(|l| l.get(i)).map(|l| l.outline()), None => p.drawing(c).or_else(|| f.drawn.get(&c).cloned()) }) else { return };
    match &find.repair {
        Repair::Move(all) => for &(k, i, by) in all { if o.get(k).is_some_and(|c| i < c.len()) { shift(&mut o[k], i, by); } },
        Repair::Smooth(all) => for &(k, i) in all { if o.get(k).is_some_and(|c| i < c.len()) { smooth(&mut o[k], i); } },
        _ => o = outline::tidy(&o, 700.0),
    }
    match find.layer { Some(i) => if let Some(l) = p.layers.get_mut(&c).and_then(|l| l.get_mut(i)) { l.set(&o); }, None => p.draw(c, &o) }
}

/// Moves a point with the handles at it.
fn shift(c: &mut Contour, i: usize, by: Vec2) {
    let before = (i + c.len() - 1) % c.len();
    c.nodes[i].p += by;
    if let Some(h) = &mut c.nodes[i].out { h.0 += by; }
    if !(c.open && i == 0) { if let Some(h) = &mut c.nodes[before].out { h.1 += by; } }
}

/// Turns the handles at a point into one line. Beside a straight side it is that side's.
fn smooth(c: &mut Contour, i: usize) {
    let before = (i + c.len() - 1) % c.len();
    let (u, v) = (tangent(&c.seg(before), true), tangent(&c.seg(i), false));
    let way = if c.is_line(before) { u } else if c.is_line(i) { v } else {
        let d = (u + v).normalize();
        // Nearly level or upright is meant to be.
        if d.x.abs() < 0.035 { Vec2::new(0.0, d.y.signum()) } else if d.y.abs() < 0.035 { Vec2::new(d.x.signum(), 0.0) } else { d }
    };
    let p = c.nodes[i].p;
    if let Some(h) = &mut c.nodes[i].out { h.0 = p + way * p.distance(h.0); }
    if let Some(h) = &mut c.nodes[before].out { h.1 = p - way * p.distance(h.1); }
}

/// Everything `which` says yes to, until nothing of it is left or it doesn't get less. Gives back how many were put right.
pub fn mend_all(p: &mut Project, f: &Family, which: impl Fn(&Find) -> bool) -> usize {
    let mut family = f.clone();
    let mut built = p.clone();
    let mut done = 0;
    let mut opened = std::collections::BTreeSet::new();
    let mut tried = std::collections::BTreeSet::new();
    for _ in 0..24 {
        // One in each set of points at a time: what is put right first can change the others.
        let mut hands = std::collections::BTreeSet::new();
        let now: Vec<Find> = look(p, &family).into_iter().filter(|k| which(k) && !tried.contains(&(k.key(), k.layer, format!("{:?}", k.at)))).filter(|k| hands.insert((k.letter, k.layer, k.with))).collect();
        if now.is_empty() { break; }
        for k in &now {
            mend(p, &family, k);
            // A hole opens a little at a time, and what is put right in a letter can move it into the next. The rest is right at once or never.
            let again = matches!(k.repair, Repair::Finer { .. } | Repair::Kern { .. });
            if !again { tried.insert((k.key(), k.layer, format!("{:?}", k.at))); }
            if !again || opened.insert(k.key()) { done += 1; }
        }
        p.follow(&built);
        let Some(next) = Family::rebuild(p, Some((&built, &family))) else { break };
        family = next;
        built = p.clone();
    }
    done
}

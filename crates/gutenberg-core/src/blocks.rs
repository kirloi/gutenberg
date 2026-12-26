//! Letters made from numbers: solid blocks with slits, all of one width. At full strength only the slits
//! are left white, as wide as each other and the same in every weight; with less, the same letters turn
//! into a square monospaced font. Every measure is a straight line between the two, so the weights fit
//! each other exactly.

use crate::outline::{Contour, Node, Outline};
use kurbo::{Point, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Corner { Square, Round, Cut }

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Blocks {
    /// Of the block, and of the space each letter takes with the gap beside it.
    pub width: f64,
    /// 0 is a thin line, 1 is solid.
    pub fill: f64,
    /// The slits, and the least white there ever is.
    pub slit: f64,
    pub x_height: f64,
    pub corner: Corner,
    pub radius: f64,
    /// Small letters as capitals.
    pub unicase: bool,
}
impl Default for Blocks {
    fn default() -> Self { Blocks { width: 520.0, fill: 1.0, slit: 30.0, x_height: 520.0, corner: Corner::Square, radius: 60.0, unicase: false } }
}

const H: f64 = 700.0;
const D: f64 = 190.0;
const THIN: f64 = 26.0;

/// The measures of one weight.
struct Set { w: f64, g: f64, f: f64, x: f64 }

impl Set {
    fn mix(&self, thin: f64, full: f64) -> f64 { thin + (full - thin) * self.f }
    fn columns(&self, kind: char) -> Vec<f64> {
        let w = self.w;
        match kind {
            'T' => { let t = self.mix(THIN, w * 0.44); vec![(w - t) / 2.0, t, (w - t) / 2.0] }
            'M' => { let s = self.mix(THIN, (w - 2.0 * self.g) / 3.0); let c = (w - 3.0 * s) / 2.0; vec![s, c, s, c, s] }
            _ => { let s = self.stem(); vec![s, w - 2.0 * s, s] }
        }
    }
    fn stem(&self) -> f64 { self.mix(THIN, (self.w - self.g) / 2.0) }
    fn bar(&self, h: f64, bars: usize) -> f64 { let n = bars as f64; self.mix(THIN * 0.92, (h - (n - 1.0) * self.g) / n) }
    /// Heights from the top: with two bars there are three rows, with three there are five.
    fn rows(&self, h: f64, bars: usize) -> Vec<f64> {
        let b = self.bar(h, bars);
        let c = (h - bars as f64 * b) / (bars - 1) as f64;
        (0..bars * 2 - 1).map(|i| if i % 2 == 0 { b } else { c }).collect()
    }
}

#[derive(Clone, Copy)]
enum Extra {
    /// A small triangle out of the left or right side, at a share of the height.
    Notch { right: bool, at: f64 },
    /// Corners cut off: top left, top right, bottom left, bottom right.
    Chop([bool; 4]),
}
use Extra::{Chop, Notch};

/// Rows of cells, top first. The first letter says which columns.
struct Plan { columns: char, rows: Vec<(f64, &'static str)>, top: f64, extra: Vec<Extra>, height: (f64, f64) }

fn plan(c: char, s: &Set) -> Option<Plan> {
    let grid = |columns: char, bars: usize, cells: &[&'static str], extra: Vec<Extra>| Plan { columns, rows: s.rows(H, bars).into_iter().zip(cells.iter().copied()).collect(), top: H, extra, height: (0.0, H) };
    // On the x-height, with something above it or under it.
    let small = |columns: char, bars: usize, up: &'static str, cells: &[&'static str], down: [&'static str; 2], extra: Vec<Extra>| {
        let mut rows = vec![];
        let mut top = s.x;
        if !up.is_empty() { rows.push((H - s.x, up)); top = H; }
        rows.extend(s.rows(s.x, bars).into_iter().zip(cells.iter().copied()));
        if !down[0].is_empty() { let b = s.mix(THIN * 0.92, D - s.g); rows.push((D - b, down[0])); rows.push((b, down[1])); }
        Plan { columns, rows, top, extra, height: (0.0, s.x) }
    };
    let none = ["", ""];
    let dot = |columns: char, cell: &'static str, gap: &'static str, rest: Vec<(f64, &'static str)>| {
        let t = s.mix(THIN, H - s.x - s.g);
        let mut rows = vec![(t, cell), (H - s.x - t, gap)];
        rows.extend(rest);
        Plan { columns, rows, top: H, extra: vec![], height: (0.0, s.x) }
    };
    Some(match c {
        'A' => grid('H', 3, &["###", "#.#", "###", "#.#", "#.#"], vec![Chop([true, true, false, false])]),
        'B' => grid('H', 3, &["###", "#.#", "###", "#.#", "###"], vec![Notch { right: true, at: 0.5 }]),
        'C' => grid('H', 2, &["###", "#..", "###"], vec![]),
        'D' => grid('H', 2, &["###", "#.#", "###"], vec![Chop([false, true, false, true])]),
        'E' => grid('H', 3, &["###", "#..", "###", "#..", "###"], vec![]),
        'F' => grid('H', 3, &["###", "#..", "###", "#..", "#.."], vec![]),
        'G' => grid('H', 3, &["###", "#..", "#.#", "#.#", "###"], vec![]),
        'H' => grid('H', 2, &["#.#", "#.#", "#.#"], vec![]).with_bar(s, H),
        'I' => grid('T', 2, &["###", ".#.", "###"], vec![]),
        'J' => grid('H', 2, &["..#", "#.#", "###"], vec![]).with_rows(vec![(H * 0.55, "..#"), (H * 0.45 - s.bar(H, 2).min(H * 0.4), "#.#"), (s.bar(H, 2).min(H * 0.4), "###")]),
        'L' => grid('H', 2, &["#..", "#..", "###"], vec![]),
        'M' => grid('M', 2, &["#####", "#.#.#", "#.#.#"], vec![]),
        'N' => grid('M', 2, &["###.#", "#.#.#", "#.###"], vec![]),
        'O' => grid('H', 2, &["###", "#.#", "###"], vec![]),
        'P' => grid('H', 3, &["###", "#.#", "###", "#..", "#.."], vec![]),
        'Q' => { let mut p = grid('H', 2, &["###", "#.#", "###"], vec![]); p.rows.push((D * 0.6, "..#")); p }
        'R' => grid('H', 3, &["###", "#.#", "###", "#.#", "#.#"], vec![Notch { right: true, at: 0.5 }]),
        'S' => grid('H', 3, &["###", "#..", "###", "..#", "###"], vec![Chop([true, false, false, true])]),
        'T' => grid('T', 2, &["###", ".#.", ".#."], vec![]),
        'U' => grid('H', 2, &["#.#", "#.#", "###"], vec![]),
        'V' => grid('H', 2, &["#.#", "#.#", "###"], vec![Chop([false, false, true, true])]),
        'W' => grid('M', 2, &["#.#.#", "#.#.#", "#####"], vec![]),
        '0' => grid('H', 2, &["###", "#.#", "###"], vec![Chop([true, true, true, true])]),
        '1' => grid('T', 2, &["##.", ".#.", "###"], vec![]),
        '2' => grid('H', 3, &["###", "..#", "###", "#..", "###"], vec![]),
        '3' => grid('H', 3, &["###", "..#", "###", "..#", "###"], vec![]),
        '4' => grid('H', 3, &["#.#", "#.#", "###", "..#", "..#"], vec![]),
        '5' => grid('H', 3, &["###", "#..", "###", "..#", "###"], vec![]),
        '6' => grid('H', 3, &["###", "#..", "###", "#.#", "###"], vec![]),
        '7' => grid('H', 2, &["###", "..#", "..#"], vec![]),
        '8' => grid('H', 3, &["###", "#.#", "###", "#.#", "###"], vec![Notch { right: true, at: 0.5 }, Notch { right: false, at: 0.5 }]),
        '9' => grid('H', 3, &["###", "#.#", "###", "..#", "###"], vec![]),
        'a' => small('H', 3, "", &["###", "..#", "###", "#.#", "###"], none, vec![]),
        'b' => small('H', 2, "#..", &["###", "#.#", "###"], none, vec![]),
        'c' => small('H', 2, "", &["###", "#..", "###"], none, vec![]),
        'd' => small('H', 2, "..#", &["###", "#.#", "###"], none, vec![]),
        'e' => small('H', 3, "", &["###", "#.#", "###", "#..", "###"], none, vec![]),
        'f' => { let b = s.mix(THIN * 0.92, H - s.x - s.g); let c = s.mix(THIN * 0.92, s.x * 0.46); grid('T', 2, &[], vec![]).with_rows(vec![(b, ".##"), (H - s.x - b, ".#."), (c, "###"), (s.x - c, ".#.")]) }
        'g' => small('H', 2, "", &["###", "#.#", "###"], ["..#", "###"], vec![]),
        'h' => small('H', 2, "#..", &["###", "#.#", "#.#"], none, vec![]),
        'i' => dot('T', ".#.", "...", vec![(s.x, ".#.")]),
        'j' => { let b = s.mix(THIN * 0.92, D - s.g); dot('H', "..#", "...", vec![(s.x + D - b, "..#"), (b, "###")]) }
        'l' => grid('T', 2, &["##.", ".#.", ".##"], vec![]),
        'm' => small('M', 2, "", &["#####", "#.#.#", "#.#.#"], none, vec![]),
        'n' => small('H', 2, "", &["###", "#.#", "#.#"], none, vec![]),
        'o' => small('H', 2, "", &["###", "#.#", "###"], none, vec![]),
        'p' => small('H', 2, "", &["###", "#.#", "###"], ["#..", "#.."], vec![]),
        'q' => small('H', 2, "", &["###", "#.#", "###"], ["..#", "..#"], vec![]),
        'r' => small('H', 2, "", &["###", "#..", "#.."], none, vec![]),
        's' => small('H', 3, "", &["###", "#..", "###", "..#", "###"], none, vec![]),
        't' => { let b = s.mix(THIN * 0.92, s.x * 0.46); grid('T', 2, &[], vec![]).with_rows(vec![(H - s.x, ".#."), (b, "###"), (s.x - 2.0 * b, ".#."), (b, ".##")]) }
        'u' => small('H', 2, "", &["#.#", "#.#", "###"], none, vec![]),
        'v' => small('H', 2, "", &["#.#", "#.#", "###"], none, vec![Chop([false, false, true, true])]),
        'w' => small('M', 2, "", &["#.#.#", "#.#.#", "#####"], none, vec![]),
        'y' => small('H', 2, "", &["#.#", "#.#", "###"], ["..#", "###"], vec![]),
        _ => return None,
    })
}

impl Plan {
    fn with_rows(mut self, rows: Vec<(f64, &'static str)>) -> Plan { self.rows = rows; self }
    /// H, K, X: open above and below a bar in the middle.
    fn with_bar(mut self, s: &Set, h: f64) -> Plan {
        let b = s.mix(THIN * 0.92, h * 0.34);
        let c = (h - b) / 2.0;
        let up = self.rows.len() - 3;
        self.rows.truncate(up);
        self.rows.extend([(c, "#.#"), (b, "###"), (c, "#.#")]);
        self
    }
}

/// Follows the edge of the filled cells, ink on the left.
fn trace(cells: &[Vec<bool>], xs: &[f64], ys: &[f64]) -> Vec<Vec<Point>> {
    let full = |r: i32, c: i32| r >= 0 && c >= 0 && cells.get(r as usize).and_then(|l| l.get(c as usize)).copied().unwrap_or(false);
    // Edges from corner to corner of the grid: (row line, column line). Rows count down from the top.
    let mut edges: BTreeMap<(i32, i32), (i32, i32)> = BTreeMap::new();
    for r in 0..cells.len() as i32 {
        for c in 0..cells[0].len() as i32 {
            if !full(r, c) { continue; }
            if !full(r + 1, c) { edges.insert((r + 1, c), (r + 1, c + 1)); }
            if !full(r, c + 1) { edges.insert((r + 1, c + 1), (r, c + 1)); }
            if !full(r - 1, c) { edges.insert((r, c + 1), (r, c)); }
            if !full(r, c - 1) { edges.insert((r, c), (r + 1, c)); }
        }
    }
    let mut all = vec![];
    while let Some((&start, _)) = edges.iter().next() {
        let mut ring = vec![];
        let mut at = start;
        while let Some(next) = edges.remove(&at) { ring.push(at); at = next; }
        let n = ring.len();
        let turns: Vec<(i32, i32)> = (0..n).filter(|&i| {
            let (a, b, c) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
            (b.0 - a.0, b.1 - a.1) != (c.0 - b.0, c.1 - b.1)
        }).map(|i| ring[i]).collect();
        all.push(turns.into_iter().map(|(r, c)| Point::new(xs[c as usize], ys[r as usize])).collect());
    }
    all
}

impl Blocks {
    /// Every letter in Extra Light, Regular and Black.
    pub fn make(&self, thin: f64, heavy: f64) -> BTreeMap<char, [Outline; 3]> {
        let f = self.fill.clamp(0.0, 1.0);
        let slit = self.slit.clamp(6.0, 120.0);
        // Lighter by the same share as other fonts; heavier up to solid.
        let fills = [f * thin.clamp(0.2, 1.0), f, (f * heavy).min(1.0).max(f)];
        let sets = fills.map(|f| Set { w: self.width.max(180.0), g: slit, f, x: self.x_height.clamp(320.0, H - 90.0) });
        let mut all = BTreeMap::new();
        for c in ('A'..='Z').chain('a'..='z').chain('0'..='9') {
            let c0 = if self.unicase { c.to_ascii_uppercase() } else { c };
            if let Some(m) = self.masters(|b, s| b.letter(c0, s), &sets) { all.insert(c, m); }
        }
        for c in ".,:;!?-–—_'\"()[]/+=*´`ˆ˜¨¸".chars() { if let Some(m) = self.masters(|b, s| b.sign(c, s), &sets) { all.insert(c, m); } }
        all
    }

    /// Where a corner turns the other way in one weight, the letter keeps its corners square.
    fn masters(&self, make: impl Fn(&Blocks, &Set) -> Option<Outline>, sets: &[Set; 3]) -> Option<[Outline; 3]> {
        let fits = |p: &Outline, q: &Outline| p.len() == q.len() && p.iter().zip(q).all(|(p, q)| p.len() == q.len());
        [*self, Blocks { corner: Corner::Square, ..*self }].iter().find_map(|k| {
            let [a, b, c] = [make(k, &sets[0])?, make(k, &sets[1])?, make(k, &sets[2])?];
            (fits(&a, &b) && fits(&b, &c)).then_some([a, b, c])
        })
    }

    fn letter(&self, c: char, s: &Set) -> Option<Outline> {
        let (w, st) = (s.w, s.stem());
        if "YZzKkXx".contains(c) {
            let h = if c.is_lowercase() { s.x } else { H };
            let d = s.mix(THIN * 1.3, (w - s.g) / 2.0);
            let (low, m) = (s.mix(h / 2.0 - THIN * 1.4, h * 0.33), w / 2.0);
            let points = if c == 'Y' {
                let t = s.mix(THIN, w * 0.44);
                let (top, low) = (h * 0.5 + s.mix(THIN * 0.46, h * 0.10), h * 0.5 - s.mix(THIN * 0.46, h * 0.10));
                vec![(0.0, h), (0.0, low), ((w - t) / 2.0, low), ((w - t) / 2.0, 0.0), ((w + t) / 2.0, 0.0), ((w + t) / 2.0, low), (w, low), (w, h), (w - st, h), (w - st, top), (st, top), (st, h)]
            } else if "Kk".contains(c) {
                vec![(0.0, H), (0.0, 0.0), (st, 0.0), (st, low), (w - d, 0.0), (w, 0.0), (s.mix(THIN * 2.6, w - 60.0), h / 2.0), (w, h), (w - d, h), (st, h - low), (st, H)]
            } else if "Xx".contains(c) {
                let n = s.mix(m - THIN * 0.9, 60.0);
                vec![(0.0, h), (n, h / 2.0), (0.0, 0.0), (d, 0.0), (m, low), (w - d, 0.0), (w, 0.0), (w - n, h / 2.0), (w, h), (w - d, h), (m, h - low), (d, h)]
            } else {
                let b = s.bar(h, 3);
                let d = s.mix(THIN * 1.35, w * 0.66);
                vec![(0.0, h), (0.0, h - b), (w - d, h - b), (0.0, b), (0.0, 0.0), (w, 0.0), (w, b), (d, b), (w, h - b), (w, h)]
            };
            return Some(vec![self.shape(&points.into_iter().map(|(x, y)| Point::new(x, y)).collect::<Vec<_>>(), s, &[])]);
        }
        let p = plan(c, s)?;
        let mut xs = vec![0.0];
        for c in s.columns(p.columns) { xs.push(xs.last().unwrap() + c); }
        let mut ys = vec![p.top];
        for r in &p.rows { ys.push(ys.last().unwrap() - r.0); }
        let cells: Vec<Vec<bool>> = p.rows.iter().map(|r| r.1.chars().map(|c| c == '#').collect()).collect();
        let mut o: Outline = vec![];
        for mut ring in trace(&cells, &xs, &ys) {
            let mut cut = vec![];
            let outer = area(&ring) > 0.0;
            if outer {
                for e in &p.extra {
                    match *e {
                        Notch { right, at } => {
                            let x = if right { w } else { 0.0 };
                            let y = p.height.0 + (p.height.1 - p.height.0) * at;
                            let deep = s.mix(THIN * 0.5, (s.g * 1.5).max(44.0));
                            let half = deep * 0.95;
                            let n = ring.len();
                            // Down the left side, up the right.
                            let Some(i) = (0..n).find(|&i| { let (a, b) = (ring[i], ring[(i + 1) % n]); (a.x - x).abs() < 0.01 && (b.x - x).abs() < 0.01 && (a.y - y) * (b.y - y) < 0.0 }) else { continue };
                            let up = if right { 1.0 } else { -1.0 };
                            let new = [Point::new(x, y - half * up), Point::new(x - deep * up, y), Point::new(x, y + half * up)];
                            ring.splice(i + 1..i + 1, new);
                        }
                        Chop(which) => {
                            let (y0, y1) = p.height;
                            for (on, x, y) in [(which[0], 0.0, y1), (which[1], w, y1), (which[2], 0.0, y0), (which[3], w, y0)] { if on { cut.push(Point::new(x, y)); } }
                        }
                    }
                }
            }
            o.push(self.shape(&ring, s, &cut));
        }
        Some(o)
    }

    fn sign(&self, c: char, s: &Set) -> Option<Outline> {
        let w = s.w;
        let t = s.mix(THIN * 1.3, w * 0.42);
        let m = w / 2.0;
        let bar = s.mix(THIN, H * 0.22);
        let thin = s.mix(THIN, w * 0.2);
        let mid = s.x / 2.0;
        let rect = |x0: f64, y0: f64, x1: f64, y1: f64| vec![(x0, y1), (x0, y0), (x1, y0), (x1, y1)];
        let dot = |y: f64| rect(m - t / 2.0, y, m + t / 2.0, y + t);
        let comma = |y: f64| vec![(m - t / 2.0, y + t), (m - t / 2.0, y), (m, y), (m - t * 0.42, y - t * 0.55), (m, y - t * 0.55), (m + t / 2.0, y), (m + t / 2.0, y + t)];
        let high = (s.x - t).max(t + s.g);
        let deep = (w * 0.36).max(thin);
        let bracket = |k: f64| {
            let (l, r) = (m - k * deep / 2.0, m + k * deep / 2.0);
            let b = thin.min(150.0);
            let v = vec![(r, H), (l, H), (l, -60.0), (r, -60.0), (r, b - 60.0), (l + k * thin, b - 60.0), (l + k * thin, H - b), (r, H - b)];
            if k > 0.0 { v } else { v.into_iter().rev().collect() }
        };
        let all: Vec<Vec<(f64, f64)>> = match c {
            '.' => vec![dot(0.0)],
            ',' => vec![comma(0.0)],
            ':' => vec![dot(high), dot(0.0)],
            ';' => vec![dot(high), comma(0.0)],
            '!' => vec![rect(m - t / 2.0, t + s.g.max(30.0), m + t / 2.0, H), dot(0.0)],
            '?' => {
                let b = s.mix(THIN, H * 0.24);
                let low = t + s.g.max(30.0);
                let st = s.stem();
                vec![vec![(0.0, H), (0.0, H - b), (w - st, H - b), (w - st, low + b + s.g), (m - t / 2.0, low + b + s.g), (m - t / 2.0, low), (m + t / 2.0, low), (m + t / 2.0, low + s.g), (w, low + s.g), (w, H)], dot(0.0)]
            }
            '-' => vec![rect(w * 0.16, mid - bar / 2.0, w * 0.84, mid + bar / 2.0)],
            '–' | '—' => vec![rect(0.0, mid - bar / 2.0, w, mid + bar / 2.0)],
            '_' => vec![rect(0.0, -D, w, -D + bar)],
            '\'' => vec![rect(m - thin / 2.0, H * 0.62, m + thin / 2.0, H)],
            '"' => { let o = (thin + s.g.max(w * 0.1)) / 2.0; vec![rect(m - o - thin / 2.0, H * 0.62, m - o + thin / 2.0, H), rect(m + o - thin / 2.0, H * 0.62, m + o + thin / 2.0, H)] }
            '(' | '[' => vec![bracket(1.0)],
            ')' | ']' => vec![bracket(-1.0)],
            '/' => { let d = s.mix(THIN * 1.3, w * 0.42); vec![vec![(w - d, H), (0.0, 0.0), (d, 0.0), (w, H)]] }
            '+' => { let (a, r) = (s.mix(THIN, w * 0.3) / 2.0, w * 0.4); vec![vec![(m - a, mid + r), (m - a, mid + a), (m - r, mid + a), (m - r, mid - a), (m - a, mid - a), (m - a, mid - r), (m + a, mid - r), (m + a, mid - a), (m + r, mid - a), (m + r, mid + a), (m + a, mid + a), (m + a, mid + r)]] }
            '=' => { let g = s.g.max(40.0) / 2.0 + (1.0 - s.f) * 50.0; vec![rect(w * 0.1, mid + g, w * 0.9, mid + g + bar), rect(w * 0.1, mid - g - bar, w * 0.9, mid - g)] }
            '*' => { let a = s.mix(THIN, w * 0.3); vec![vec![(m, H), (m - a, H - a), (m, H - 2.0 * a), (m + a, H - a)]] }
            '´' => { let a = s.mix(THIN * 1.4, 150.0); vec![vec![(m, H + 60.0 + 120.0), (m - a * 0.7, H + 60.0), (m + a * 0.3, H + 60.0), (m + a, H + 180.0)]] }
            '`' => { let a = s.mix(THIN * 1.4, 150.0); vec![vec![(m - a, H + 180.0), (m - a * 0.3, H + 60.0), (m + a * 0.7, H + 60.0), (m, H + 180.0)]] }
            'ˆ' => { let a = s.mix(THIN * 1.4, 130.0); let r = a * 0.5 + 90.0; vec![vec![(m - a / 2.0, H + 180.0), (m - r, H + 60.0), (m - r + a, H + 60.0), (m, H + 60.0 + (120.0 * (r - a) / (r - a / 2.0)).max(4.0)), (m + r - a, H + 60.0), (m + r, H + 60.0), (m + a / 2.0, H + 180.0)]] }
            '˜' => { let b = s.mix(THIN, 90.0); let k = 45.0; let r = 140.0; vec![vec![(m - r, H + 60.0 + b), (m - r, H + 60.0), (m, H + 60.0), (m, H + 60.0 + k), (m + r, H + 60.0 + k), (m + r, H + 60.0 + k + b), (m - 1.0, H + 60.0 + k + b), (m - 1.0, H + 60.0 + b)]] }
            '¨' => { let a = s.mix(THIN * 1.2, 130.0); let o = a / 2.0 + s.g.max(40.0) / 2.0; vec![rect(m - o - a / 2.0, H + 60.0, m - o + a / 2.0, H + 60.0 + a), rect(m + o - a / 2.0, H + 60.0, m + o + a / 2.0, H + 60.0 + a)] }
            '¸' => { let a = s.mix(THIN, 90.0); vec![vec![(m - a / 2.0, 0.0), (m - a / 2.0, -60.0), (m - a, -60.0), (m - a, -60.0 - a), (m + a / 2.0, -60.0 - a), (m + a / 2.0, 0.0)]] }
            _ => return None,
        };
        Some(all.into_iter().map(|p| self.shape(&p.into_iter().map(|(x, y)| Point::new(x, y)).collect::<Vec<_>>(), s, &[])).collect())
    }

    /// Corners made round or cut. Which ones is the same in every weight, so the points always match.
    fn shape(&self, ring: &[Point], s: &Set, chop: &[Point]) -> Contour {
        let n = ring.len();
        let mut nodes = vec![];
        for i in 0..n {
            let (a, p, b) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
            let (u, v) = (p - a, b - p);
            let (lu, lv) = (u.hypot(), v.hypot());
            let turn = u.cross(v);
                        let chopped = chop.iter().any(|c| c.distance(p) < 0.01);
            let style = if chopped { Corner::Cut } else if turn > 1e-6 { self.corner } else { Corner::Square };
            if style == Corner::Square || (!chopped && self.radius < 1.0) { nodes.push(Node { p, out: None }); continue; }
            // Sharp points lose less.
            let sharp = if chopped { 1.0 } else { (1.0 + u.dot(v) / (lu * lv).max(1e-9)).clamp(0.25, 1.0) };
            let want = sharp * if chopped { (s.stem() * 0.62 + 40.0).max(self.radius * (self.corner == Corner::Cut) as i32 as f64) } else { self.radius };
            let r = want.min(lu * 0.49).min(lv * 0.49);
            let (u, v): (Vec2, Vec2) = (u / lu.max(1e-9), v / lv.max(1e-9));
            let (q, t) = (p - u * r, p + v * r);
            let round = style == Corner::Round;
            nodes.push(Node { p: q, out: round.then(|| (q + u * (r * 0.5523), t - v * (r * 0.5523))) });
            nodes.push(Node { p: t, out: None });
        }
        Contour { nodes }
    }
}

fn area(p: &[Point]) -> f64 { (0..p.len()).map(|i| p[i].to_vec2().cross(p[(i + 1) % p.len()].to_vec2())).sum::<f64>() / 2.0 }

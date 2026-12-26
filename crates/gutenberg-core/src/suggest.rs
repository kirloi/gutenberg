//! Kerning by itself: the white between two letters is made the same as between straight and round ones.
//! How much white counts, and how far a pair goes towards it, was measured on fourteen open families: on the
//! pairs that matter this is off by 14 units from what their designers chose, who are 10 off from each other.

use crate::family::{Glyph, Shape};
use crate::kerning::{pair, Kerning};
use crate::outline::Ink;
use crate::weight::Metrics;
use std::collections::BTreeMap;

/// The letters are looked at in this many rows, this far apart.
const ROWS: usize = 52;
const STEP: f64 = 20.0;
const LOW: f64 = -237.0;
/// Nothing there: as far away as anything counts.
const FAR: f32 = 9999.0;

/// White farther off than this counts no more, in rooms between two n.
const DEEP: f64 = 1.11;
/// White close by counts for more than white farther off.
const BEND: f64 = 0.68;
/// What hangs under the line counts for little.
const UNDER: f32 = 0.16;
/// How far to go towards the same white for all, rather than what the letters have beside a straight one.
const SAME: f64 = 0.36;
/// How much of what would be right in theory a designer does.
const SHARE: f64 = 0.4;
/// Two letters come no nearer than this, in rooms between two n.
const CLOSE: f64 = 0.77;
/// What is less than this no one sees.
pub const LEAST: f64 = 8.0;

type Side = [f32; ROWS];

#[derive(Clone, Debug)]
struct Sides { of: Shape, left: Side, right: Side }

/// What was measured, kept for the next time, when most letters are as they were.
#[derive(Clone, Debug, Default)]
pub struct Suggested { sides: BTreeMap<char, Sides>, base: Option<Base>, pub pairs: BTreeMap<(char, char), f64> }

/// What all pairs are compared with.
#[derive(Clone, Debug, PartialEq)]
struct Base { x: f64, cap: f64, unit: f32, big: [(Side, Side); 2], small: [(Side, Side); 2] }

fn height(i: usize) -> f64 { LOW + i as f64 * STEP }

fn sides(s: &Shape) -> Sides {
    let ink = Ink::new(&s.outline);
    let mut all = Sides { of: s.clone(), left: [FAR; ROWS], right: [FAR; ROWS] };
    for i in 0..ROWS { let r = ink.runs(height(i), true); if let (Some(a), Some(z)) = (r.first(), r.last()) { all.left[i] = a.0 as f32; all.right[i] = (s.advance - z.1) as f32; } }
    all
}

/// Measured one by one: hyphens and colons came out worse than without, so they are left to a hand.
fn takes_part(g: &Glyph) -> bool { !g.built && (g.ch.is_ascii_alphabetic() || ".,".contains(g.ch)) && !g.masters[1].outline.is_empty() }

/// Rows that count, and how much.
type Weights = Vec<(usize, f32)>;

struct Measure { deep: f32, bent: Vec<f32> }
impl Measure {
    fn new(unit: f32) -> Measure { let deep = (DEEP as f32 * unit).max(20.0); Measure { deep, bent: (0..=512).map(|i| (i as f32 / 512.0).powf(BEND as f32)).collect() } }
    /// How much white there is between two sides that are moved by `k`, from none to 1.
    fn white(&self, l: &Side, r: &Side, w: &Weights, k: f32) -> f32 {
        let (mut sum, mut all) = (0.0, 0.0);
        for &(i, w) in w { let g = (l[i] + r[i] + k).max(1.0) / self.deep; sum += w * if g >= 1.0 { 1.0 } else { self.bent[(g * 512.0) as usize] }; all += w; }
        sum / all
    }
}

impl Suggested {
    pub fn update(&mut self, glyphs: &BTreeMap<char, Glyph>, m: &Metrics) {
        let mut changed = vec![];
        self.sides.retain(|c, _| glyphs.get(c).is_some_and(takes_part));
        for g in glyphs.values().filter(|g| takes_part(g)) { if self.sides.get(&g.ch).is_none_or(|s| s.of != g.masters[1]) { self.sides.insert(g.ch, sides(&g.masters[1])); changed.push(g.ch); } }
        self.pairs.retain(|k, _| self.sides.contains_key(&k.0) && self.sides.contains_key(&k.1));
        let find = |set: &str| set.chars().find_map(|c| self.sides.get(&c)).map(|s| (s.left, s.right));
        let (h, n) = (find("HINMEL"), find("nhmiul"));
        let (Some(big), Some(small)) = (h.or(n), n.or(h)) else { self.pairs.clear(); self.base = None; return };
        let mut room: Vec<f32> = (0..ROWS).filter(|&i| height(i) > 0.0 && height(i) < m.x_height).map(|i| small.1[i] + small.0[i]).collect();
        room.sort_by(f32::total_cmp);
        let unit = room.get(room.len() / 2).copied().unwrap_or(150.0).clamp(30.0, 600.0) * if n.is_none() { 0.8 } else { 1.0 };
        let base = Base { x: m.x_height, cap: m.cap, unit, big: [big, find("OCGQD").unwrap_or(big)], small: [small, find("oecdbpq").unwrap_or(small)] };
        let all = self.base.as_ref() != Some(&base);
        if !all && changed.is_empty() { return; }
        let measure = Measure::new(unit);
        let rows = |capitals: bool| -> Weights { (0..ROWS).filter_map(|i| { let y = height(i); if y <= 0.0 { (y > -200.0).then_some((i, UNDER)) } else if y < base.x || (capitals && y < base.cap) { Some((i, 1.0)) } else { None } }).collect() };
        let bands = [rows(false), rows(true)];
        // What straight and round letters have between them, in either band.
        let usual = |w: &Weights, k: &[(Side, Side); 2]| k.iter().flat_map(|a| k.iter().map(move |b| (a, b))).map(|(a, b)| measure.white(&a.1, &b.0, w, 0.0) as f64).sum::<f64>() / 4.0;
        let common = [usual(&bands[0], &base.small), usual(&bands[0], &base.big), usual(&bands[1], &base.big)];
        for (&a, l) in &self.sides { for (&b, r) in &self.sides {
            // A capital after a small letter is hardly ever written, and signs beside each other stay as they are.
            if (a.is_lowercase() && b.is_uppercase()) || !(a.is_alphabetic() || b.is_alphabetic()) || !(all || changed.contains(&a) || changed.contains(&b)) { continue; }
            let (ua, ub) = (a.is_uppercase(), b.is_uppercase());
            let w = &bands[(ua && ub) as usize];
            let fixed = if ua && ub { common[2] } else if ua || ub { (common[0] + common[1]) / 2.0 } else { common[0] };
            let (sa, sb) = (if ua { &base.big[0] } else { &base.small[0] }, if ub { &base.big[0] } else { &base.small[0] });
            let own = (measure.white(&l.right, &sb.0, w, 0.0) + measure.white(&sa.1, &r.left, w, 0.0) - measure.white(&sa.1, &sb.0, w, 0.0)) as f64;
            let want = (SAME * fixed + (1.0 - SAME) * own) as f32;
            let reach = |want: f32| {
                // Far apart already, there is no white to tell one place from another.
                if (measure.white(&l.right, &r.left, w, 0.0) - want).abs() < 1e-3 { return 0.0; }
                let (mut low, mut high) = (-260.0f32, 160.0);
                for _ in 0..12 { let k = (low + high) / 2.0; if measure.white(&l.right, &r.left, w, k) > want { high = k; } else { low = k; } }
                (low + high) as f64 / 2.0 * SHARE
            };
            let k = reach(want);
            // How near they are, looking a little up and down as well.
            let gap = |i: usize| l.right[i] + r.left[i];
            let near = (0..ROWS).map(|i| gap(i).min(if i > 0 { gap(i - 1) + 14.0 } else { FAR }).min(if i + 1 < ROWS { gap(i + 1) + 14.0 } else { FAR })).fold(FAR, f32::min);
            let v = if near >= FAR { 0.0 } else { k.max((CLOSE * unit as f64 - near as f64).min(0.0)) };
            // After a comma designers go about half as far as before one. Small letters between them hardly need any.
            let v = if a.is_alphabetic() { v } else { v / 2.0 }.round();
            let least = if a.is_lowercase() && b.is_lowercase() { LEAST * 1.5 } else { LEAST };
            // Two that only have more or less room than others, on any side, are for the spacing and not for kerning.
            if v.abs() < least || reach(own as f32).abs() < LEAST * 0.6 { self.pairs.remove(&(a, b)); } else { self.pairs.insert((a, b), v); }
        } }
        self.base = Some(base);
    }

    /// These, wherever nothing was set by hand.
    pub fn beside(&self, k: &Kerning) -> Kerning {
        let mut all = k.clone();
        for (&(a, b), v) in &self.pairs {
            let key = pair(a, b);
            if k.regular.contains_key(&key) || k.by_hand.contains_key(&key) { continue; }
            let v = (v * k.strength).round();
            if v != 0.0 { all.regular.insert(key, v); }
        }
        all
    }
}

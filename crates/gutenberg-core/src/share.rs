//! Parts that several letters share: a stem, an arch, a bowl. Every layer keeps a whole copy, so nothing else
//! has to know about it. When one is changed the others are too, except for where each stands and which way
//! it is turned over: that is its own.

use crate::family::{Layer, Project};
use crate::outline::{self, Contour, Outline};
use kurbo::{Point, Vec2};
use serde::{Deserialize, Serialize};

/// What ties a layer to its part: which one, how far it was moved, and whether it was flipped across or down first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Tie { pub part: u64, pub x: f64, pub y: f64, pub flip: [bool; 2] }

fn flipped(o: &[Contour], [across, down]: [bool; 2]) -> Outline {
    let (a, b) = (if across { -1.0 } else { 1.0 }, if down { -1.0 } else { 1.0 });
    // Turned over once it runs the other way round.
    o.iter().map(|c| { let c = c.map(|p| Point::new(p.x * a, p.y * b)); if across != down { c.reversed() } else { c } }).collect()
}

impl Tie {
    fn put(&self, part: &[Contour]) -> Outline { let v = Vec2::new(self.x, self.y); outline::map(&flipped(part, self.flip), |p| p + v) }
    fn take(&self, o: &[Contour]) -> Outline { let v = Vec2::new(self.x, self.y); flipped(&outline::map(o, |p| p - v), self.flip) }
}

/// The same shape, wherever its contours begin and whichever way they run.
fn same(a: &[Contour], b: &[Contour]) -> bool {
    if a.len() != b.len() || a.iter().zip(b).any(|(a, b)| a.len() != b.len() || a.open != b.open) { return false; }
    a.iter().zip(b).all(|(a, b)| {
        let n = b.len();
        let near = |a: &Contour, from: usize| (0..n).all(|i| {
            let (p, q) = (&a.nodes[i], &b.nodes[(i + from) % n]);
            p.p.distance(q.p) < 0.02 && (p.soft - q.soft).abs() < 0.02 && (p.soft <= 0.0 || p.bend == q.bend) && p.hand == q.hand
                && match (p.out, q.out) { (None, None) => true, (Some(p), Some(q)) => p.0.distance(q.0) < 0.02 && p.1.distance(q.1) < 0.02, _ => false }
        });
        let back = a.reversed();
        (0..if a.open { 1 } else { n }).any(|k| near(a, k) || near(&back, k))
    })
}

impl Project {
    /// Makes a layer a part that these letters have too, where it stands now. In the ones it was in already
    /// there is one more.
    pub fn share(&mut self, c: char, i: usize, with: &[char]) {
        let Some(l) = self.layers.get_mut(&c).and_then(|l| l.get_mut(i)) else { return };
        if l.tie.is_none() {
            // Any number does that no other part has, also in a file this is pasted into.
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (c, i, &l.path, self.parts.len()).hash(&mut h);
            let mut id = h.finish() >> 12;
            while self.parts.contains_key(&id) { id += 1; }
            l.tie = Some(Tie { part: id, ..Tie::default() });
            self.parts.insert(id, Layer { tie: None, on: true, ..l.clone() });
        }
        let new = l.clone();
        for k in with { self.layers.entry(*k).or_default().push(new.clone()); }
    }

    /// The letters a part is in, each as often as it is there.
    pub fn sharing(&self, part: u64) -> Vec<char> { self.layers.iter().flat_map(|(c, l)| l.iter().filter(move |l| l.tie.is_some_and(|t| t.part == part)).map(|_| *c)).collect() }

    /// Hands on what was done to a part in one letter to all the others. `before` tells which one that was.
    pub fn follow(&mut self, before: &Project) {
        if self.parts.is_empty() && !self.layers.values().flatten().any(|l| l.tie.is_some()) { return; }
        if self.layers == before.layers && self.parts == before.parts { return; }
        let mut touched = std::collections::BTreeSet::new();
        for (c, all) in &mut self.layers {
            for l in all {
                let Some(tie) = l.tie else { continue };
                if before.layers.get(c).is_some_and(|b| b.contains(l)) { continue; }
                let o = l.outline();
                let bare = |o: &[Contour]| { let mut p = Layer { tie: None, on: true, ..l.clone() }; p.set(o); p };
                let Some(part) = self.parts.get(&tie.part) else { let p = bare(&tie.take(&o)); self.parts.insert(tie.part, p); continue };
                if part.line == l.line && part.grow == l.grow {
                    let p = part.outline();
                    if same(&tie.put(&p), &o) { continue; }
                    // Only moved, or turned over: that is this one's own. The way it was already goes first, since
                    // a shape that is the same both ways would have several.
                    let [a, b] = tie.flip;
                    let moved = [[a, b], [!a, b], [a, !b], [!a, !b]].into_iter().find_map(|flip| {
                        let t = Tie { part: tie.part, x: 0.0, y: 0.0, flip };
                        let (now, was) = (outline::bounds(&o)?, outline::bounds(&t.put(&p))?);
                        let t = Tie { x: now.x0 - was.x0, y: now.y0 - was.y0, ..t };
                        same(&t.put(&p), &o).then_some(t)
                    });
                    if moved.is_some() { l.tie = moved; continue; }
                }
                self.parts.insert(tie.part, bare(&tie.take(&o)));
                touched.insert(tie.part);
            }
        }
        for l in self.layers.values_mut().flatten() {
            let Some((tie, part)) = l.tie.filter(|t| touched.contains(&t.part)).and_then(|t| Some((t, self.parts.get(&t.part)?))) else { continue };
            let o = tie.put(&part.outline());
            // The one it was done to keeps its points in their order, or the ones picked would be others.
            if !same(&o, &l.outline()) { l.set(&o); }
            (l.line, l.grow) = (part.line, part.grow);
        }
        let used: std::collections::BTreeSet<u64> = self.layers.values().flatten().filter_map(|l| l.tie.map(|t| t.part)).collect();
        self.parts.retain(|k, _| used.contains(k));
    }
}

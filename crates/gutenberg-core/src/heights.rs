//! The heights of the font, when they are to be others than the ones drawn. The letters follow: what is at a line
//! stays at it, strokes there keep their thickness, and only what is between two lines stretches.

use crate::family::Project;
use crate::names;
use crate::outline::{tangent, Contour, Node, Outline};
use crate::weight::{handles, parts, Metrics};
use kurbo::{Point, Vec2};
use serde::{Deserialize, Serialize};

/// Those decided by hand. The others are measured from the letters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Heights { pub ascender: Option<f64>, pub cap: Option<f64>, pub x_height: Option<f64>, pub descender: Option<f64> }

impl Heights {
    pub fn on(&self, m: Metrics) -> Metrics {
        Metrics { ascender: self.ascender.unwrap_or(m.ascender), cap: self.cap.unwrap_or(m.cap), x_height: self.x_height.unwrap_or(m.x_height), descender: self.descender.unwrap_or(m.descender), ..m }
    }
}

/// Where each height goes, by straight pieces: level with a line it only shifts.
struct Map(Vec<(f64, f64)>);

impl Map {
    fn new(c: char, a: &Metrics, b: &Metrics) -> Map {
        // Accents stand over small letters, and go up with them.
        let small = c.is_lowercase() || "ªº´`ˆ˜¨¯˘˙˚¸˛˝ˇ".contains(c);
        let mut lines = vec![(a.descender, b.descender), (0.0, 0.0)];
        if small { lines.extend([(a.x_height, b.x_height), (a.ascender, b.ascender)]); } else { lines.push((a.cap, b.cap)); }
        let mut knots = vec![];
        for w in lines.windows(2) {
            // As much as a stroke lying at the line, with what it goes over; less where there is no room for two.
            let t = (a.bar.min(b.bar) * 1.3).min((w[1].0 - w[0].0).min(w[1].1 - w[0].1) * 0.35).max(0.0);
            knots.extend([(w[0].0 + t, w[0].1 + t), (w[1].0 - t, w[1].1 - t)]);
        }
        Map(knots)
    }

    fn at(&self, y: f64) -> f64 {
        let k = &self.0;
        if y <= k[0].0 { return y + k[0].1 - k[0].0; }
        for w in k.windows(2) { if y <= w[1].0 { let d = w[1].0 - w[0].0; return if d < 1e-9 { w[1].1 } else { w[0].1 + (y - w[0].0) / d * (w[1].1 - w[0].1) }; } }
        let z = k[k.len() - 1];
        y + z.1 - z.0
    }
    fn slope(&self, y: f64) -> f64 { (self.at(y + 0.5) - self.at(y - 0.5)).max(0.05) }
}

/// A letter drawn for the heights `a`, for the heights `b`. The same points, in the same order.
pub fn refit(c: char, o: &[Contour], a: &Metrics, b: &Metrics) -> Outline {
    if (a.ascender, a.cap, a.x_height, a.descender) == (b.ascender, b.cap, b.x_height, b.descender) { return o.to_vec(); }
    let map = Map::new(names::plain(c), a, b);
    parts(o).into_iter().zip(o).map(|((_, home), k)| {
        // Dots, commas and dashes keep their shape: they go with their middle, and quotes with the line they hang from.
        if home.height() < a.cap * 0.28 {
            let y = if !names::plain(c).is_lowercase() && (home.y1 - a.cap).abs() < a.cap * 0.05 { home.y1 } else { home.center().y };
            let up = map.at(y) - y;
            return k.map(|p| Point::new(p.x, p.y + up));
        }
        let to = |p: Point| Point::new(p.x, map.at(p.y));
        // Both sides of a point turn alike, so what was smooth is.
        let way = |p: Point, d: Vec2| { let v = Vec2::new(d.x, d.y * map.slope(p.y)); if v.hypot() > 1e-9 { v.normalize() } else { d } };
        Contour {
            open: k.open,
            nodes: (0..k.len()).map(|i| {
                let s = k.seg(i);
                let out = k.nodes[i].out.map(|_| handles(&s, to(s.p0), to(s.p3), way(s.p0, tangent(&s, false)), way(s.p3, tangent(&s, true))));
                Node { p: to(s.p0), out, ..k.nodes[i] }
            }).collect(),
        }
    }).collect()
}

impl Project {
    /// Gives the font other heights. `now` are the ones it has. What was drawn or moved here is moved along; what
    /// comes from a file is, each time it is read.
    pub fn set_heights(&mut self, now: &Metrics, to: &Metrics) {
        // In their order, with room between them.
        let cap = to.cap.clamp(300.0, 1200.0);
        let ascender = to.ascender.clamp(300.0, 1400.0);
        let x_height = to.x_height.clamp(200.0, cap.min(ascender) - 10.0);
        let to = Metrics { cap, ascender, x_height, descender: to.descender.clamp(-700.0, -20.0), ..*now };
        let h = &mut self.heights;
        for (own, a, b) in [(&mut h.ascender, now.ascender, to.ascender), (&mut h.cap, now.cap, to.cap), (&mut h.x_height, now.x_height, to.x_height), (&mut h.descender, now.descender, to.descender)] { if a != b { *own = Some(b); } }
        if let (Some(k), true) = (&mut self.blocks, now.x_height != to.x_height) { k.x_height = to.x_height; }
        for c in self.edits.keys().copied().collect::<Vec<_>>() { if let Some(o) = self.drawing(c) { self.draw(c, &refit(c, &o, now, &to)); } }
        for (c, all) in &mut self.layers { for l in all { let o = refit(*c, &l.outline(), now, &to); l.set(&o); } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::family::{Family, Letter};
    use crate::outline::{bounds, from_path};
    use kurbo::BezPath;

    const N: &str = "M60 0 L60 500 L140 500 L140 420 C160 480 210 510 270 510 C370 510 420 440 420 340 L420 0 L340 0 L340 330 C340 400 310 435 255 435 C190 435 140 390 140 310 L140 0 Z";
    const H: &str = "M80 0 L80 700 L170 700 L170 390 L430 390 L430 700 L520 700 L520 0 L430 0 L430 310 L170 310 L170 0 Z";
    const I: &str = "M60 0 L60 500 L140 500 L140 0 Z M55 600 L55 690 L145 690 L145 600 Z";
    fn read(d: &str) -> Outline { from_path(&BezPath::from_svg(d).unwrap()) }
    fn project() -> Project {
        let mut p = Project::default();
        for (c, d) in [('n', N), ('H', H), ('i', I)] { p.letters.insert(c, Letter { path: d.into(), board: Some((0.0, 1000.0)) }); }
        p
    }
    fn top(f: &Family, c: char) -> f64 { bounds(&f.drawn[&c]).unwrap().y1 }

    #[test]
    fn letters_follow_a_height_and_their_strokes_stay() {
        let mut p = project();
        let f = Family::build(&p).unwrap();
        let m = f.metrics;
        // One of them is moved by hand first, and one has a layer.
        p.draw('i', &f.drawn[&'i']);
        p.layers.insert('H', vec![crate::Layer::new("Box", &read("M600 0 H700 V700 H600 Z"), crate::Mode::Add)]);
        p.set_heights(&m, &Metrics { x_height: m.x_height + 60.0, ..m });
        assert_eq!((p.heights.x_height, p.heights.cap), (Some(m.x_height + 60.0), None));
        let g = Family::build(&p).unwrap();
        assert!((g.metrics.x_height - m.x_height - 60.0).abs() < 1e-6 && (g.metrics.cap - m.cap).abs() < 1e-6);
        assert!((top(&g, 'n') - top(&f, 'n') - 60.0).abs() < 1.0, "{} {}", top(&g, 'n'), top(&f, 'n'));
        assert_eq!(top(&g, 'H'), top(&f, 'H'));
        // As thick at the top of the arch as it was.
        let arch = |f: &Family| { let r = crate::outline::Ink::new(&f.drawn[&'n']).runs(205.0, false); let z = r[r.len() - 1]; z.1 - z.0 };
        assert!((arch(&g) - arch(&f)).abs() < 1.5, "{} {}", arch(&g), arch(&f));
        // The dot keeps its shape, and its stem goes along.
        let dot = |f: &Family| f.drawn[&'i'].iter().map(|c| c.bounds().height()).fold(f64::MAX, f64::min);
        assert!((dot(&g) - dot(&f)).abs() < 1e-6);
        // Capitals by themselves, with what lies on them.
        p.set_heights(&g.metrics, &Metrics { cap: 760.0, ..g.metrics });
        let k = Family::build(&p).unwrap();
        assert!((k.metrics.cap - 760.0).abs() < 1e-6 && (top(&k, 'H') - 760.0).abs() < 1.0 && (top(&k, 'n') - top(&g, 'n')).abs() < 1e-6);
        assert!((bounds(&p.layers[&'H'][0].outline()).unwrap().y1 - 760.0).abs() < 1e-6);
    }

    #[test]
    fn there_and_back_is_where_it_was() {
        let m = Metrics::default();
        let to = Metrics { x_height: 600.0, ascender: 780.0, descender: -260.0, cap: 650.0, ..m };
        for (c, d) in [('n', N), ('H', H), ('i', I)] {
            let o = read(d);
            let back = refit(c, &refit(c, &o, &m, &to), &to, &m);
            for (a, b) in o.iter().flat_map(|c| &c.nodes).zip(back.iter().flat_map(|c| &c.nodes)) {
                assert!(a.p.distance(b.p) < 1e-6);
                if let Some((a, b)) = a.out.zip(b.out) { assert!(a.0.distance(b.0) < 6.0 && a.1.distance(b.1) < 6.0, "{c} {a:?} {b:?}"); }
            }
        }
    }

    #[test]
    fn heights_keep_their_order_and_need_no_letters() {
        let mut p = Project::default();
        let m = Metrics::default();
        p.set_heights(&m, &Metrics { x_height: 5000.0, descender: 40.0, ..m });
        let n = p.heights.on(m);
        assert!(n.x_height < n.cap && n.descender < 0.0 && n.cap == m.cap);
        // An older file has none, and reads as before.
        let old: Project = serde_json::from_str("{}").unwrap();
        assert_eq!(old.heights, Heights::default());
    }
}

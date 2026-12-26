use gutenberg_core::blocks::Corner;
use gutenberg_core::details::SERIFS;
use gutenberg_core::{font, outline, sketch, Blocks, Family, Layer, Mode, Project, Serifs, Tip, Traps, Without};

fn sample() -> Project {
    let mut p = Project::default();
    p.take(&sketch::read(include_bytes!("../../gutenberg-app/assets/sample.sketch")).unwrap());
    p
}

/// The same points everywhere, in the same direction, and nothing lost.
fn fits(f: &Family, what: &str) {
    for g in f.glyphs.values() {
        for m in &g.masters {
            assert_eq!(m.outline.len(), g.masters[1].outline.len(), "{what}: {}", g.ch);
            for (a, b) in m.outline.iter().zip(&g.masters[1].outline) {
                assert_eq!(a.len(), b.len(), "{what}: {}", g.ch);
                assert!((0..a.len()).all(|i| a.is_line(i) == b.is_line(i)), "{what}: {}", g.ch);
                assert!(a.nodes.iter().all(|n| n.p.is_finite() && n.p.x.abs() < 4000.0 && n.p.y.abs() < 2000.0), "{what}: {}", g.ch);
            }
        }
    }
    font::variable(f, &font::Info { name: "T", designer: "" }).unwrap();
}
fn ink(f: &Family, c: char, k: usize) -> f64 { f.glyphs[&c].masters[k].outline.iter().map(|c| c.area()).sum() }

#[test]
fn every_serif_fits_every_weight() {
    let plain = Family::build(&sample()).unwrap();
    for (name, s) in SERIFS {
        let p = Project { serifs: Serifs { on: true, ..s }, ..sample() };
        let f = Family::build(&p).unwrap();
        fits(&f, name);
        for c in "HnTi1".chars() { for k in 0..3 { assert!(ink(&f, c, k) > ink(&plain, c, k) + 50.0, "{name} on {c}"); } }
        // Rounds have nowhere to put one.
        for c in "oO8".chars() { assert_eq!(f.glyphs[&c].plain, plain.glyphs[&c].plain); assert!((ink(&f, c, 1) - ink(&plain, c, 1)).abs() < 1.0, "{name} on {c}"); }
    }
}

#[test]
fn ink_traps_are_as_wide_in_every_weight() {
    for tip in [Tip::Square, Tip::Round, Tip::Point] {
        let f = Family::build(&Project { traps: Traps { on: true, tip, ..Traps::default() }, ..sample() }).unwrap();
        fits(&f, "traps");
    }
    let f = Family::build(&Project { traps: Traps { on: true, ..Traps::default() }, ..sample() }).unwrap();
    // Across the n, just inside its notch: stem, notch, arch.
    for w in [400.0, 700.0, 900.0] {
        let s = f.glyphs[&'n'].at(w);
        let i = outline::Ink::new(&s.outline);
        let widths: Vec<f64> = (0..60).filter_map(|k| { let r = i.runs(f.metrics.x_height * (0.70 + k as f64 * 0.005), true); (r.len() == 2).then(|| r[1].0 - r[0].1) }).filter(|w| *w < 40.0).collect();
        assert!(widths.iter().any(|v| (v - 26.0).abs() < 1.5), "{w}: {widths:?}");
    }
}

#[test]
fn a_letter_can_go_without() {
    let mut p = Project { serifs: Serifs { on: true, ..Serifs::default() }, ..sample() };
    p.without.insert('H', Without { serifs: true, traps: false });
    let (f, plain) = (Family::build(&p).unwrap(), Family::build(&sample()).unwrap());
    assert!((ink(&f, 'H', 1) - ink(&plain, 'H', 1)).abs() < 1.0);
    assert!(ink(&f, 'I', 1) > ink(&plain, 'I', 1));
}

#[test]
fn layers_add_and_cut_in_every_weight() {
    let b = |y0: f64, y1: f64| format!("M-50 {y0} L900 {y0} L900 {y1} L-50 {y1} Z");
    let l = |path: String, mode| Layer { name: "x".into(), path, mode, on: true };
    let plain = Family::build(&sample()).unwrap();
    let mut p = sample();
    p.layers.insert('I', vec![l(b(300.0, 340.0), Mode::Cut)]);
    p.layers.insert('H', vec![l(b(-90.0, -40.0), Mode::Add)]);
    p.layers.insert('E', vec![l(b(0.0, 700.0), Mode::Guide)]);
    p.layers.insert('Ω', vec![l(b(0.0, 700.0), Mode::Add)]);
    let f = Family::build(&p).unwrap();
    fits(&f, "layers");
    for k in 0..3 { assert_eq!(f.glyphs[&'I'].masters[k].outline.len(), 2); assert_eq!(f.glyphs[&'H'].masters[k].outline.len(), 2); }
    assert_eq!(f.glyphs[&'E'].plain, plain.glyphs[&'E'].plain);
    // A letter made of nothing but a layer.
    assert!(f.glyphs.contains_key(&'Ω'));
    // And back.
    p.layers.clear();
    assert_eq!(Family::build(&p).unwrap().glyphs[&'I'].plain, plain.glyphs[&'I'].plain);
}

#[test]
fn width_changes_letters_and_not_stems() {
    let base = Family::build(&sample()).unwrap();
    for width in [0.6, 0.8, 1.3, 1.6] {
        let f = Family::build(&Project { width, ..sample() }).unwrap();
        fits(&f, "width");
        assert!((f.metrics.stem / base.metrics.stem - 1.0).abs() < 0.06, "{width}: {} {}", f.metrics.stem, base.metrics.stem);
        assert!((f.metrics.x_height - base.metrics.x_height).abs() < 2.0);
        let wide = |f: &Family| outline::bounds(&f.glyphs[&'O'].masters[1].outline).unwrap().width();
        assert!((wide(&f) / wide(&base) / width - 1.0).abs() < 0.03, "{width}");
        // No spikes: nothing above the capitals or under the line on letters that stand between them.
        for c in "MNVWAXZvwxz".chars() { for k in 0..3 {
            let b = outline::bounds(&f.glyphs[&c].masters[k].outline).unwrap();
            assert!(b.y0 > -12.0 && b.y1 < f.metrics.cap + 12.0, "{c} at {width}: {b:?}");
        } }
    }
    let f = Family::build(&Project { contrast: 0.4, ..sample() }).unwrap();
    fits(&f, "contrast");
    assert!(f.metrics.bar < base.metrics.bar * 0.5 && (f.metrics.stem / base.metrics.stem - 1.0).abs() < 0.06);
}

#[test]
fn monospaced_is() {
    for p in [Project { mono: Some(600.0), ..sample() }, Project { mono: Some(600.0), serifs: Serifs { on: true, ..Serifs::default() }, ..sample() }, Project { mono: Some(550.0), blocks: Some(Blocks::default()), ..Project::default() }] {
        let f = Family::build(&p).unwrap();
        fits(&f, "mono");
        for g in f.glyphs.values() { for m in &g.masters { assert!((m.advance - p.mono.unwrap()).abs() < 0.01, "{} {}", g.ch, m.advance); } }
        let m = outline::bounds(&f.glyphs[&'m'].masters[2].outline).unwrap();
        assert!(m.x0 > -1.0 && m.x1 < p.mono.unwrap() + 1.0, "{m:?}");
    }
}

#[test]
fn blocks_make_every_letter() {
    for corner in [Corner::Square, Corner::Round, Corner::Cut] { for fill in [0.0, 0.3, 0.7, 1.0] { for width in [260.0, 520.0, 900.0] { for slit in [8.0, 30.0, 110.0] {
        let p = Project { blocks: Some(Blocks { corner, fill, width, slit, radius: 120.0, ..Blocks::default() }), ..Project::default() };
        let f = Family::build(&p).unwrap();
        assert!(f.missing().iter().all(|c| "&€".contains(*c)), "{corner:?} {fill} {width} {slit}: {:?}", f.missing());
        fits(&f, "blocks");
    } } } }
    // Solid, the slits of an E are as wide as asked.
    let f = Family::build(&Project { blocks: Some(Blocks::default()), ..Project::default() }).unwrap();
    let r = outline::Ink::new(&f.glyphs[&'E'].masters[1].outline).runs(500.0, false);
    assert_eq!(r.len(), 3);
    assert!((r[1].0 - r[0].1 - 30.0).abs() < 0.5);
}

#[test]
fn style_changes_are_quick_and_the_same() {
    let p = sample();
    let f = Family::build(&p).unwrap();
    let mut q = p.clone();
    q.serifs.on = true;
    q.traps.on = true;
    let (quick, slow) = (Family::rebuild(&q, Some((&p, &f))).unwrap(), Family::build(&q).unwrap());
    for (c, g) in &slow.glyphs { for k in 0..3 { assert_eq!(g.masters[k].outline, quick.glyphs[c].masters[k].outline, "{c}"); assert_eq!(g.masters[k].advance, quick.glyphs[c].masters[k].advance); } }
    assert_eq!(Project::open(&q.save()).unwrap(), q);
}

#[test]
fn a_round_in_many_pieces_becomes_four() {
    use gutenberg_core::kurbo::{Arc, Shape};
    let cut: gutenberg_core::kurbo::BezPath = {
        let mut p = gutenberg_core::kurbo::BezPath::new();
        p.move_to((300.0, 0.0));
        for k in 0..12 { for e in Arc::new((0.0, 0.0), (300.0, 300.0), k as f64 * std::f64::consts::TAU / 12.0, std::f64::consts::TAU / 12.0, 0.0).append_iter(0.01) { p.push(e); } }
        p.close_path();
        p
    };
    let o = outline::tidy(&outline::from_path(&cut), 700.0);
    assert_eq!(o[0].len(), 4);
    assert!((o[0].area() / cut.area().abs() - 1.0).abs() < 0.002);
}

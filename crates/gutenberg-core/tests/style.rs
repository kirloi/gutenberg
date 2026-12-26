use gutenberg_core::blocks::Corner;
use gutenberg_core::effect::KINDS;
use gutenberg_core::details::{EDGES, SERIFS};
use gutenberg_core::proof::{self, Look, PAGES, PAPER};
use gutenberg_core::{font, sheet, Edges, outline, sketch, Blocks, Effects, Family, Kind, Layer, Mode, Own, Project, Serifs, Tip, Traps, Without};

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
    p.without.insert('H', Without { serifs: true, traps: false, ..Default::default() });
    let (f, plain) = (Family::build(&p).unwrap(), Family::build(&sample()).unwrap());
    assert!((ink(&f, 'H', 1) - ink(&plain, 'H', 1)).abs() < 1.0);
    assert!(ink(&f, 'I', 1) > ink(&plain, 'I', 1));
}

#[test]
fn layers_add_and_cut_in_every_weight() {
    let b = |y0: f64, y1: f64| format!("M-50 {y0} L900 {y0} L900 {y1} L-50 {y1} Z");
    let l = |path: String, mode| Layer { name: "x".into(), path, mode, ..Layer::default() };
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

#[test]
fn a_trap_bends_with_the_arch_and_keeps_its_width() {
    let mut drawn = sample();
    drawn.layers.insert('Ω', vec![Layer { name: "Wedge".into(), path: "M0 700 L250 0 L350 0 L600 700 L500 700 L300 140 L100 700 Z".into(), mode: Mode::Add, ..Layer::default() }]);
    let with = |t: Traps| { let f = Family::build(&Project { traps: Traps { on: true, ..t }, ..drawn.clone() }).unwrap(); fits(&f, "bent"); f };
    let straight = with(Traps::default());
    for tip in [Tip::Square, Tip::Round, Tip::Point] { for bend in [0.5, 1.0, 2.0] { with(Traps { tip, bend, depth: 160.0, ..Traps::default() }); } }
    let bent = with(Traps { bend: 1.0, ..Traps::default() });
    // Between straight strokes there is no curve to follow.
    assert_ne!(straight.glyphs[&'n'].masters[1].outline, bent.glyphs[&'n'].masters[1].outline);
    assert!(straight.glyphs[&'Ω'].masters[1].outline[0].len() > 7);
    assert_eq!(straight.glyphs[&'Ω'].masters[1].outline, bent.glyphs[&'Ω'].masters[1].outline);
    // In n the arch goes on into the stem: the edge it had is still whole, and the notch leaves it without a corner.
    let o = &bent.glyphs[&'n'].masters[1].outline[0];
    let smooth = (0..o.len()).filter(|&i| !o.is_line(i) && !o.is_line((i + 1) % o.len())).any(|i| { let (a, b) = (o.seg(i), o.seg((i + 1) % o.len())); let (u, v) = (a.p3 - a.p2, b.p1 - b.p0);
        a.p3.y > 300.0 && a.p3.y < 480.0 && u.y.abs() > 1.0 && u.cross(v).abs() < 0.01 * u.hypot() * v.hypot() && u.dot(v) > 0.0 });
    assert!(smooth);
    let gone = |f: &Family| ink(f, 'n', 1);
    let plain = ink(&Family::build(&sample()).unwrap(), 'n', 1);
    let (s, b) = (plain - gone(&straight), plain - gone(&bent));
    assert!(s > 500.0 && b > 500.0, "{s} {b}");
}

#[test]
fn a_trap_ends_at_the_angle_it_is_given() {
    let build = |angle: f64| { let f = Family::build(&Project { traps: Traps { on: true, angle, ..Traps::default() }, ..sample() }).unwrap(); fits(&f, "angle"); f };
    let square = build(90.0);
    assert_eq!(square.glyphs[&'n'].masters[1].outline, Family::build(&Project { traps: Traps { on: true, ..Traps::default() }, ..sample() }).unwrap().glyphs[&'n'].masters[1].outline);
    // The end of the notch in n: the one short side whose ends are 26 apart across the stem.
    let slope = |f: &Family| { let o = &f.glyphs[&'n'].masters[1].outline[0]; (0..o.len()).map(|i| o.seg(i)).map(|s| s.p3 - s.p0).filter(|d| (d.x.abs() - 26.0).abs() < 0.6 && d.y.abs() < 60.0).map(|d| d.y.abs()).next() };
    assert!(slope(&square).unwrap() < 0.5);
    for angle in [60.0, 120.0] { assert!((slope(&build(angle)).unwrap() - 26.0 / 60f64.to_radians().tan()).abs() < 1.0, "{angle}"); }
    for angle in [30.0, 45.0, 150.0] { build(angle); }
}

#[test]
fn open_corners_and_letters_of_their_own() {
    let base = Family::build(&sample()).unwrap();
    // The square corners of H and E get one only when asked for.
    let few = Family::build(&Project { traps: Traps { on: true, ..Traps::default() }, ..sample() }).unwrap();
    let many = Family::build(&Project { traps: Traps { on: true, open: 120.0, depth: 40.0, ..Traps::default() }, ..sample() }).unwrap();
    fits(&many, "open");
    assert!((ink(&few, 'H', 1) - ink(&base, 'H', 1)).abs() < 1.0);
    assert!(ink(&many, 'H', 1) < ink(&base, 'H', 1) - 400.0);
    // One letter with traps in a family without.
    let mut p = sample();
    p.own.insert('n', Own { traps: Some(Traps { on: true, ..Traps::default() }), ..Default::default() });
    let f = Family::build(&p).unwrap();
    assert!(ink(&f, 'n', 1) < ink(&base, 'n', 1) - 100.0);
    assert!((ink(&f, 'h', 1) - ink(&base, 'h', 1)).abs() < 1.0);
    assert_eq!(Project::open(&p.save()).unwrap(), p);
}

#[test]
fn shapes_become_one_in_four_ways() {
    use gutenberg_core::family::merge;
    let b = |x: f64, y: f64| outline::from_path(&gutenberg_core::kurbo::BezPath::from_svg(&format!("M{x} {y} h200 v200 h-200 Z")).unwrap());
    let area = |o: &outline::Outline| o.iter().map(|c| c.area()).sum::<f64>();
    let two = [b(0.0, 0.0), b(100.0, 100.0)];
    for (mode, want) in [(Mode::Add, 70000.0), (Mode::Cut, 30000.0), (Mode::Cross, 10000.0), (Mode::Except, 60000.0)] {
        assert!((area(&merge(&two, mode)) - want).abs() < 1.0, "{mode:?} {}", area(&merge(&two, mode)));
    }
    // Nothing in common leaves nothing; and three are taken in turn.
    assert!(merge(&[b(0.0, 0.0), b(500.0, 0.0)], Mode::Cross).is_empty());
    assert!((area(&merge(&[b(0.0, 0.0), b(100.0, 100.0), b(-100.0, -100.0)], Mode::Cut)) - 20000.0).abs() < 1.0);
}

#[test]
fn a_drawing_comes_apart_and_goes_back_together() {
    let mut p = sample();
    let f = Family::build(&p).unwrap();
    for c in "ae8B%iR".chars().filter(|c| f.drawn.contains_key(c)) {
        p.split(c, &f.drawn[&c]);
        assert_eq!(p.layers[&c].len(), f.drawn[&c].len());
        let g = Family::build(&p).unwrap();
        assert!((ink(&g, c, 1) / ink(&f, c, 1) - 1.0).abs() < 0.002, "{c} apart");
        assert_eq!(g.drawn[&c], f.drawn[&c]);
        p.flatten(c, &g.drawn[&c]);
        assert!(!p.layers.contains_key(&c) && !p.bare.contains(&c));
        assert!((ink(&Family::build(&p).unwrap(), c, 1) / ink(&f, c, 1) - 1.0).abs() < 0.002, "{c} together");
    }
    // Put away without layers there is no letter, and dropped there is no drawing either.
    p.bare.insert('n');
    assert!(!Family::build(&p).unwrap().glyphs.contains_key(&'n'));
    p.drop_drawing('n');
    assert!(!p.letters.contains_key(&'n') && !p.bare.contains(&'n'));
    // A quick rebuild notices a drawing put away.
    let mut q = sample();
    q.layers.insert('o', vec![Layer { name: "Box".into(), path: "M0 0 H100 V500 H0 Z".into(), mode: Mode::Add, ..Layer::default() }]);
    let was = Family::build(&q).unwrap();
    let mut r = q.clone();
    r.bare.insert('o');
    assert!(ink(&Family::rebuild(&r, Some((&q, &was))).unwrap(), 'o', 1) < 51000.0);
}

#[test]
fn files_from_before_still_open() {
    let mut all: serde_json::Value = serde_json::from_str(&sample().save()).unwrap();
    assert!(all.as_object_mut().unwrap().remove("bare").is_some());
    assert!(Project::open(&all.to_string()).unwrap() == sample());
}

#[test]
fn every_corner_of_every_letter() {
    let plain = Family::build(&sample()).unwrap();
    for (name, e) in EDGES {
        for more in [0.0, 60.0] {
            let p = Project { edges: Edges { on: true, inside: e.inside + more, ..e }, ..sample() };
            let f = Family::build(&p).unwrap();
            fits(&f, name);
            for k in 0..3 {
                // Nothing moves: the room is what it was, and so is the page.
                for c in "HAvn7".chars() { assert!((f.glyphs[&c].masters[k].advance - plain.glyphs[&c].masters[k].advance).abs() < 0.01, "{name} {c}"); assert!((f.glyphs[&c].shift[k] - plain.glyphs[&c].shift[k]).abs() < 0.01, "{name} {c}"); }
                if more == 0.0 { for c in "HAvn7".chars() { assert!(ink(&f, c, k) < ink(&plain, c, k), "{name} {c}"); } }
                // An o has no corners.
                assert!((ink(&f, 'o', k) - ink(&plain, 'o', k)).abs() < 1.0, "{name}");
            }
        }
    }
    // With traps and serifs on as well, in a letter of its own, and without.
    let on = Edges { on: true, ..EDGES[2].1 };
    let mut p = Project { edges: on, serifs: Serifs { on: true, ..SERIFS[1].1 }, traps: Traps { on: true, ..Traps::default() }, ..sample() };
    fits(&Family::build(&p).unwrap(), "all three");
    p = Project { edges: on, ..sample() };
    p.without.insert('H', Without { edges: true, ..Without::default() });
    p.own.insert('n', Own { edges: Some(Edges { on: true, ..EDGES[0].1 }), ..Own::default() });
    let f = Family::rebuild(&p, Some((&sample(), &plain))).unwrap();
    assert_eq!(f.glyphs[&'H'].masters[1].outline, plain.glyphs[&'H'].masters[1].outline);
    assert!(ink(&f, 'n', 1) > ink(&Family::build(&Project { edges: on, ..sample() }).unwrap(), 'n', 1));
    assert_eq!(Project::open(&p.save()).unwrap(), p);
}

#[test]
fn every_version_of_every_letter() {
    let p = Project { weights: vec![200, 400, 900], ..sample() };
    let plain = Family::build(&p).unwrap();
    let all = |f: &Family, c: char, w: f64| f.at(&f.glyphs[&c], w).outline.iter().map(|c| c.area()).sum::<f64>();
    std::thread::scope(|s| for kind in KINDS { for hollow in [false, true] {
        if hollow && !matches!(kind, Kind::Shadow | Kind::Block) { continue; }
        let (p, plain) = (&p, &plain);
        s.spawn(move || {
            let f = Family::rebuild(&Project { seen: kind, effects: Effects { hollow, ..Effects::default() }, ..p.clone() }, Some((p, plain))).unwrap();
            for (c, g) in &f.glyphs {
                for w in [200.0, 400.0, 900.0] {
                    let s = f.at(g, w);
                    assert!((s.advance - f.advance(g, w)).abs() < 0.01);
                    let had = !g.masters[1].outline.is_empty();
                    assert!(s.outline.is_empty() != had, "{kind:?} {c} {w}");
                    let (now, before) = (all(&f, *c, w), all(plain, *c, w));
                    let fits = match kind { Kind::Plain => now == before, Kind::Outline => now > 100.0, // A mark thinner than the strokes of letters has no room for a line, and stays whole.
                    Kind::Inline => now <= before + 0.01 && now > before * 0.4 && (now < before - 100.0 || !c.is_ascii_alphanumeric()), Kind::Shadow | Kind::Block => hollow || now > before, Kind::Stencil => now <= before + 1.0 && now > before * 0.5 };
                    assert!(!had || fits, "{kind:?} {c} {w}: {before} became {now}");
                }
            }
            // No hole is left in a stencil: all of it can be cut from one sheet.
            if kind == Kind::Stencil { for c in "ABDOPQRabdegopq0689".chars() { for w in [200.0, 400.0, 900.0] { assert!(f.at(&f.glyphs[&c], w).outline.iter().all(|k| k.area() > 0.0), "{c} {w}"); } } }
            for w in [200, 900] { font::fixed(&f, &font::Info { name: "T", designer: "" }, w).unwrap(); }
            assert_eq!(font::variable(&f, &font::Info { name: "T", designer: "" }).is_ok(), kind == Kind::Plain);
        });
    } });
}

#[test]
fn pages_to_test_a_font_by() {
    let p = sample();
    let f = Family::build(&p).unwrap();
    let words = proof::spacing(&f);
    assert!(words.starts_with("nnanoaoo nnbnoboo"), "{words}");
    let mut pages = vec![];
    for (page, name) in PAGES { for (words, size) in [(proof::ENGLISH, 11.0), (proof::PORTUGUESE, 24.0), (words.as_str(), 6.0), ("", 11.0), ("Immeasurablylongwordwithoutanyspaceinitatall", 24.0)] {
        let rows = proof::page(&f, &f, &Look { name: "Sample Sans", words, weight: 400.0, size, leading: 1.4, forms: &Default::default() }, page);
        for r in &rows {
            assert!(r.y > 0.0 && r.y < PAPER.1 - 20.0, "{name}: a row at {}", r.y);
            assert!(r.letters.iter().all(|l| l.1 >= 20.0 && (l.1 < PAPER.0 || words.starts_with("Imm"))), "{name}");
        }
        if words == proof::ENGLISH { assert!(rows.iter().map(|r| r.letters.len()).sum::<usize>() > 100, "{name}"); pages.push(rows); }
    } }
    // It can be read again, with a shape for every letter.
    let letters: usize = pages[3].iter().filter(|r| !r.label).map(|r| r.letters.len()).sum();
    let back = sheet::read_pdf(proof::pdf(&f, &f, &pages[3..])).unwrap();
    assert!(back.loose.len() + back.letters.len() >= letters, "{} of {letters}", back.loose.len());
    let pdf = proof::pdf(&f, &f, &pages);
    let text = String::from_utf8(pdf.clone()).unwrap();
    assert!(text.starts_with("%PDF-1.4") && text.contains("/Count 4") && pdf.len() < 900_000, "{}", pdf.len());
    // Every object is where the table says.
    let table = &text[text.rfind("xref\n0 ").unwrap()..];
    for (i, l) in table.lines().skip(3).take_while(|l| l.ends_with("n ")).enumerate() { let at: usize = l[..10].parse().unwrap(); assert!(text[at..].starts_with(&format!("{} 0 obj", i + 1))); }
}

#[test]
fn italics_lean_without_looking_pushed_over() {
    use gutenberg_core::italic::Italic;
    use gutenberg_core::kurbo::Vec2;
    use gutenberg_core::outline::Ink;
    let mut p = sample();
    p.kerning.set("AV", 2, -80.0);
    let f = Family::build(&p).unwrap();
    // How thick a round letter is up on the right and up on the left, from its middle outwards.
    let thick = |f: &Family, c: char, w: f64| {
        let s = f.glyphs[&c].at(w);
        let b = outline::bounds(&s.outline).unwrap();
        let ink = Ink::new(&s.outline);
        [45.0f64, 135.0].map(|a| { let d = Vec2::from_angle(a.to_radians()); let a = ink.ray(b.center(), d).unwrap(); ink.ray(b.center() + d * (a + 1.0), d).unwrap() + 1.0 })
    };
    let t = std::time::Instant::now();
    let good = f.leaning(&Italic { on: true, angle: 12.0, curves: 1.0 });
    println!("leaned in {:?}", t.elapsed());
    let plain = f.leaning(&Italic { on: true, angle: 12.0, curves: 0.0 });
    for w in [200.0, 400.0, 900.0] { for c in ['o', 'O'] {
        let [up, [a, b], [x, y]] = [&f, &plain, &good].map(|f| thick(f, c, w));
        println!("{c} {w}: upright {up:.1?}, slanted {a:.1} {b:.1}, corrected {x:.1} {y:.1}");
        assert!((a / b - 1.0).abs() > 0.12, "slanted {a} {b}");
        assert!((x / y - 1.0).abs() < (a / b - 1.0).abs() * 0.45, "{c} {w}: {x} {y}");
    } }
    // As many points in every weight, the same room, and stems as thick as they were.
    for (c, g) in &good.glyphs {
        for k in 0..3 { let (a, b) = (&g.masters[k], &f.glyphs[c].masters[k]); assert_eq!(a.advance, b.advance); assert!(a.outline.iter().zip(&b.outline).all(|(a, b)| a.len() == b.len())); assert!(a.outline.iter().flat_map(|c| &c.nodes).all(|n| n.p.is_finite())); }
        assert!((0.8..1.25).contains(&(g.masters[1].outline.iter().map(|c| c.area()).sum::<f64>() / f.glyphs[c].masters[1].outline.iter().map(|c| c.area()).sum::<f64>().max(1.0)).max(if g.masters[1].outline.is_empty() { 1.0 } else { 0.0 })), "{c}");
    }
    assert_eq!(good.kern('A', 'V', 400.0), -80.0);
    // In the file: what it is called, and that it leans.
    use write_fonts::read::{FontRef, TableProvider};
    let info = font::Info { name: "Lean", designer: "" };
    for (w, one, two, whole) in [(400, "Lean", "Italic", "Lean Italic"), (700, "Lean", "Bold Italic", "Lean Bold Italic"), (300, "Lean Light", "Italic", "Lean Light Italic")] {
        let b = font::fixed(&good, &info, w).unwrap();
        let r = FontRef::new(&b).unwrap();
        let name = r.name().unwrap();
        let text = |id: u16| name.name_record().iter().find(|n| n.name_id().to_u16() == id).map(|n| n.string(name.string_data()).unwrap().chars().collect::<String>()).unwrap();
        assert_eq!([text(1), text(2), text(4)], [one, two, whole]);
        assert_eq!(r.post().unwrap().italic_angle().to_f64(), -12.0);
        let (sel, mac) = (r.os2().unwrap().fs_selection().bits(), r.head().unwrap().mac_style().bits());
        assert_eq!((sel & 1, sel >> 6 & 1, mac & 3), (1, 0, if w == 700 { 3 } else { 2 }));
    }
    let v = font::variable(&good, &info).unwrap();
    let r = FontRef::new(&v).unwrap();
    assert_eq!(r.stat().unwrap().design_axes().unwrap().len(), 2);
}

#[test]
fn letters_join_and_have_other_forms() {
    use gutenberg_core::names::{self, another, joined, label, of, other, parts, SWASH};
    // A character says what it is, there and back, and none is taken for another.
    let mut seen = std::collections::HashSet::new();
    for s in ["fi", "ffi", "Th", "->", "===", "___", "!!", "~~", "zz", "aaa"] { let c = joined(s).unwrap(); assert_eq!(parts(c).unwrap().iter().collect::<String>(), s); assert!(seen.insert(c) && other(c).is_none()); }
    for c in ['a', 'ã', 'Z', '~', '&'] { for n in 1..=SWASH { let k = another(c, n).unwrap(); assert_eq!(other(k), Some((c, n))); assert!(seen.insert(k) && parts(k).is_none()); } }
    assert!(joined("fãi").is_none() && joined("f").is_none() && joined("ABC").is_none() && joined("four").is_none() && another('€', 1).is_none() && another('a', 22).is_none() && another(' ', 1).is_none());
    assert_eq!([of(joined("ffi").unwrap()), of(another('a', 1).unwrap()), of(another('Q', SWASH).unwrap()), label(another('a', 1).unwrap())], ["f_f_i", "a.ss01", "Q.swsh", "a form 2"]);
    for (name, c) in [("f_i", joined("fi")), ("fi", joined("fi")), ("T_h", joined("Th")), ("a.alt", another('a', 1)), ("a.ss03", another('a', 3)), ("Q.swsh", another('Q', SWASH)), ("to", None), ("logo_left", None), ("a.ss99", None), (".", Some('.')), ("_", Some('_')), ("period.ss01", another('.', 1))] { assert_eq!(names::to_char(name), c, "{name}"); }

    let mut p = sample();
    p.kerning.set("oV", 2, -40.0);
    p.kerning.set("iV", 2, -30.0);
    p.kerning.set("Vf", 2, -20.0);
    let f = Family::build(&p).unwrap();
    let (fi, ffi, a2, qs) = (joined("fi").unwrap(), joined("ffi").unwrap(), another('a', 1).unwrap(), another('Q', SWASH).unwrap());
    for c in [fi, ffi, a2, qs] { p.begin_form(&f, c).unwrap(); }
    p.begin_form(&f, another('o', 1).unwrap()).unwrap();
    assert!(p.begin_form(&f, joined("f~").unwrap()).is_err() || f.glyphs.contains_key(&'~'));
    let g = Family::build(&p).unwrap();
    // It starts out as wide as its letters were side by side, in every weight nearly, and looks like them.
    for (c, s) in [(fi, "fi"), (ffi, "ffi"), (a2, "a"), (qs, "Q")] {
        for w in [200.0, 400.0, 900.0] {
            let was = s.chars().map(|c| f.glyphs[&c].at(w).advance).sum::<f64>();
            let now = g.glyphs[&c].at(w).advance;
            println!("{s} {w}: {was:.1} {now:.1}");
            assert!((was - now).abs() < if s.len() == 1 { 1.0 } else if w == 400.0 { 4.0 } else { was * 0.035 }, "{s} {w}: {was} {now}");
        }
    }
    for k in 0..3 { let (a, b) = (&g.glyphs[&a2].masters[k].outline, &f.glyphs[&'a'].masters[k].outline); let (a, b) = (outline::bounds(a).unwrap(), outline::bounds(b).unwrap()); assert!((a.width() - b.width()).abs() < 1.0 && (a.y1 - b.y1).abs() < 1.0); }
    // The second a is in ã too, and it all still is there after saving.
    assert!(g.glyphs[&another('ã', 1).unwrap()].built);
    assert_eq!(Project::open(&p.save()).unwrap(), p);
    // It is kerned as its letters are at that side.
    assert_eq!([g.kern(fi, 'V', 400.0), g.kern('V', ffi, 400.0), g.kern(another('o', 1).unwrap(), 'V', 400.0)], [-30.0, -20.0, -40.0]);
    // In words: the longest first, and other forms only when asked.
    let say = |s: &str, n: &[u8]| g.write(s, &n.iter().copied().collect()).into_iter().map(label).collect::<Vec<_>>();
    assert_eq!(say("office", &[]), ["o", "ffi", "c", "e"]);
    assert_eq!(say("fia ãQ", &[1, SWASH]), ["fi", "a form 2", " ", "ã form 2", "Q swash"]);
    assert_eq!(g.forms().into_iter().collect::<Vec<_>>(), [1, SWASH]);

    // In the file: rules, and none of the characters that are only ours.
    use write_fonts::read::{FontRef, TableProvider};
    let info = font::Info { name: "Forms", designer: "" };
    for b in [font::fixed(&g, &info, 400).unwrap(), font::variable(&g, &info).unwrap()] {
        let r = FontRef::new(&b).unwrap();
        let gsub = r.gsub().unwrap();
        let tags: Vec<String> = gsub.feature_list().unwrap().feature_records().iter().map(|r| r.feature_tag().to_string()).collect();
        assert_eq!(tags, ["liga", "salt", "ss01", "swsh"]);
        let map = r.cmap().unwrap();
        assert!(map.map_codepoint(0xFB01u32).is_some() && map.map_codepoint(0xFB03u32).is_some() && map.map_codepoint(0xFB02u32).is_none());
        assert!(map.map_codepoint(fi as u32).is_none() && map.map_codepoint(a2 as u32).is_none());
        assert_eq!(r.os2().unwrap().us_max_context(), Some(3));
    }
    assert!(FontRef::new(&font::fixed(&f, &info, 400).unwrap()).unwrap().gsub().is_err());

    // A letter that a joined one is made of changes its room, and the joined one follows.
    let mut q = p.clone();
    q.width = 1.1;
    assert_eq!(Family::rebuild(&q, Some((&p, &g))).unwrap().glyphs[&fi].masters, Family::build(&q).unwrap().glyphs[&fi].masters);
    p.kerning.set(&[a2, 'V'].iter().collect::<String>(), 2, -9.0);
    for c in [fi, ffi, a2, qs, another('o', 1).unwrap()] { p.forget_form(c); }
    let h = Family::build(&p).unwrap();
    assert!(h.glyphs.keys().all(|c| !names::is_form(*c)) && h.kerning.pairs().iter().all(|k| k.chars().all(|c| !names::is_form(c))));
}

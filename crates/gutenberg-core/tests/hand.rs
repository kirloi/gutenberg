//! What a person does by hand: kerning, moving points, and naming the shapes of a sheet.
use gutenberg_core::kurbo::Vec2;
use gutenberg_core::outline::Outline;
use gutenberg_core::family::Side;
use gutenberg_core::{family, font, names, outline, sheet, sketch, Drawing, Family, Project, WEIGHTS};

fn sample() -> Project {
    let mut p = Project::default();
    p.take(&sketch::read(include_bytes!("../../gutenberg-app/assets/sample.sketch")).unwrap());
    p
}

#[test]
fn accents_follow_their_letters_unless_told_otherwise() {
    let mut p = sample();
    p.kerning.set("Va", 2, -40.0);
    p.kerning.set("Vã", 2, -10.0);
    let f = Family::build(&p).unwrap();
    assert_eq!([f.kern('V', 'a', 400.0), f.kern('V', 'á', 400.0), f.kern('V', 'ã', 400.0), f.kern('a', 'V', 400.0)], [-40.0, -40.0, -10.0, 0.0]);
    // Zero is kept where it says something: that á isn't like a.
    p.kerning.set("Vá", 2, 0.0);
    assert_eq!(p.kerning.at('V', 'á', 400.0), 0.0);
    p.kerning.set("Lo", 2, 0.0);
    assert!(!p.kerning.regular.contains_key("Lo"));
    assert_eq!(names::base('Ç'), 'C');
}

#[test]
fn weights_follow_the_regular_until_set_by_hand() {
    let mut k = gutenberg_core::Kerning { thin: 0.9, heavy: 1.2, ..Default::default() };
    k.set("AV", 2, -100.0);
    let all = |k: &gutenberg_core::Kerning| WEIGHTS.map(|w| k.at('A', 'V', w.1 as f64));
    assert_eq!(all(&k), [-90.0, -94.0, -100.0, -104.0, -108.0, -113.0, -117.0, -120.0]);
    k.set("AV", 5, -140.0);
    assert_eq!(all(&k)[5], -140.0);
    // A change to the Regular reaches the others and leaves that one alone.
    k.set("AV", 2, -50.0);
    assert_eq!(all(&k), [-45.0, -47.0, -50.0, -52.0, -54.0, -140.0, -58.0, -60.0]);
    assert_eq!(k.at('A', 'V', 650.0), -97.0);
    k.follow("AV", Some(5));
    assert_eq!(all(&k)[5], -56.0);
    k.progressive = false;
    assert_eq!(all(&k), [-50.0; 8]);
    // A pair can be kerned in one weight alone.
    k.set("To", 7, -30.0);
    assert_eq!([k.at('T', 'o', 400.0), k.at('T', 'o', 800.0), k.at('T', 'o', 900.0)], [0.0, 0.0, -30.0]);
    k.follow("To", None);
    assert!(!k.pairs().contains(&"To".to_string()));
    // A pair that gets its own entry keeps what it had elsewhere.
    k.set("Va", 2, -40.0);
    k.set("Va", 7, -70.0);
    k.set("Vã", 2, -20.0);
    assert_eq!([k.at('V', 'ã', 400.0), k.at('V', 'ã', 900.0), k.at('V', 'a', 400.0)], [-20.0, -70.0, -40.0]);
}

#[test]
fn kerning_is_in_the_font_only_when_there_is_any() {
    let mut p = sample();
    let write = |p: &Project| font::variable(&Family::build(p).unwrap(), &font::Info { name: "K", designer: "" }).unwrap();
    let has = |b: &[u8], t: &[u8]| b.windows(4).any(|w| w == t);
    assert!(!has(&write(&p), b"GPOS"));
    p.kerning.set("AV", 2, -80.0);
    assert!(has(&write(&p), b"GPOS") && has(&write(&p), b"GDEF"));
    p.kerning.progressive = false;
    assert!(!has(&write(&p), b"GDEF"));
    p.kerning.set("AV", 2, 0.0);
    assert!(!has(&write(&p), b"GPOS"));
}

#[test]
fn kerning_from_older_files() {
    let p = Project::open(r#"{"name":"Old","letters":{},"kerning":{"AV":-80.0}}"#).unwrap();
    assert_eq!((p.kerning.at('A', 'V', 900.0), p.kerning.progressive), (-80.0, false));
    let mut p = sample();
    p.kerning.set("AV", 2, -80.0);
    p.kerning.set("AV", 6, -99.0);
    assert_eq!(Project::open(&p.save()).unwrap(), p);
}

#[test]
fn moved_points_reach_every_weight_and_moved_ends_only_theirs() {
    let mut p = sample();
    let before = Family::build(&p).unwrap();
    let wide = |f: &Family, w| outline::bounds(&f.glyphs[&'l'].at(w).outline).unwrap().width();
    // The right side of l, 20 units out.
    let mut o = before.glyphs[&'l'].masters[1].outline.clone();
    let x1 = outline::bounds(&o).unwrap().x1;
    for n in &mut o[0].nodes { if n.p.x > x1 - 1.0 { n.p.x += 20.0; } }
    p.edits.insert('l', outline::path(&o).to_svg());
    let after = Family::build(&p).unwrap();
    assert!((wide(&after, 400.0) - wide(&before, 400.0) - 20.0).abs() < 0.01);
    assert!(wide(&after, 900.0) > wide(&before, 900.0) + 20.0 && wide(&after, 200.0) > wide(&before, 200.0) + 5.0);

    let raw = after.glyphs[&'l'].masters[2].outline.clone();
    let mut to = raw.clone();
    to[0].nodes[0].p.y += 30.0;
    p.heavy_fixes.insert('l', family::fix_between(&raw, &to));
    let fixed = Family::build(&p).unwrap();
    assert_ne!(fixed.glyphs[&'l'].masters[2].outline, after.glyphs[&'l'].masters[2].outline);
    assert_eq!(fixed.glyphs[&'l'].masters[1].outline, after.glyphs[&'l'].masters[1].outline);
    assert_eq!(Project::open(&p.save()).unwrap(), p);

    assert!(p.forget_points('l') && !p.forget_points('l'));
    assert_eq!(Family::build(&p).unwrap().glyphs[&'l'].masters[2].outline, before.glyphs[&'l'].masters[2].outline);
}

#[test]
fn a_quick_rebuild_gives_the_same_family() {
    let old = sample();
    let f = Family::build(&old).unwrap();
    let mut p = old.clone();
    p.edits.insert('a', p.edits.get(&'a').cloned().unwrap_or_else(|| outline::path(&f.glyphs[&'e'].masters[1].outline).to_svg()));
    p.sides.insert('n', gutenberg_core::Side { left: 12.0, right: 0.0 });
    p.heavy_trims.insert('g', gutenberg_core::Trim { stroke: 0.8, width: 1.0 });
    let (quick, slow) = (Family::rebuild(&p, Some((&old, &f))).unwrap(), Family::build(&p).unwrap());
    for (c, g) in &slow.glyphs { for k in 0..3 { assert_eq!(g.masters[k].outline, quick.glyphs[c].masters[k].outline, "{c}"); assert_eq!(g.masters[k].advance, quick.glyphs[c].masters[k].advance, "{c}"); } }
}

#[test]
fn a_changed_drawing_wins_over_moved_points() {
    let mut p = sample();
    let path = p.letters[&'l'].path.clone();
    p.edits.insert('l', path.clone());
    let same = Drawing { ch: 'l', path: gutenberg_core::kurbo::BezPath::from_svg(&path).unwrap(), board: None };
    assert!(!p.add(&same));
    assert!(p.edits.contains_key(&'l'));
    let other = Drawing { path: gutenberg_core::kurbo::Affine::scale(2.0) * same.path, ..same };
    assert!(p.add(&other));
    assert!(!p.edits.contains_key(&'l'));
}

#[test]
fn old_projects_still_open() {
    let p = Project::open(r#"{"name":"Old","letters":{},"thin":0.5,"heavy":2.0,"spacing":1.0}"#).unwrap();
    assert!(p.kerning.is_empty() && p.kerning.progressive && p.edits.is_empty());
}

#[test]
fn a_named_svg_needs_no_help() {
    let d = sheet::read_svg(br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><rect id="Background" width="100" height="100" fill="#fff"/>
        <g id="A" transform="translate(10 10)"><rect width="10" height="30"/><rect x="5" width="20" height="10"/></g>
        <path id="_x42_" d="M50 10h10v30h-10z"/><path id="period" d="M70 30h10v10h-10z"/></svg>"##).unwrap();
    let mut c: Vec<char> = d.letters.iter().map(|l| l.ch).collect();
    c.sort();
    assert_eq!(c, ['.', 'A', 'B']);
    // Two shapes that overlap count once.
    let a: f64 = outline::tidy(&outline::from_path(&d.letters[0].path), 30.0).iter().map(|c| c.area()).sum();
    assert!((a - 450.0).abs() < 0.1, "{a}");
}

#[test]
fn holes_made_by_direction_and_solid_overlaps() {
    // Two squares the same way round are one solid under the usual rule, and a frame when they turn against each other.
    let area = |d: &str| {
        let s = sheet::read_svg(format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><path id="o" d="{d}"/></svg>"#).as_bytes()).unwrap();
        outline::tidy(&outline::from_path(&s.letters[0].path), 100.0).iter().map(|c| c.area()).sum::<f64>()
    };
    assert!((area("M0 0H100V100H0Z M20 20H80V80H20Z") - 10000.0).abs() < 1.0);
    assert!((area("M0 0H100V100H0Z M20 20V80H80V20Z") - 6400.0).abs() < 1.0);
}

#[test]
fn a_line_in_one_path_of_a_pdf_comes_apart_into_letters() {
    // "Hamburg i!" as a design app writes it: a single filled path.
    let d = sheet::read_pdf(include_bytes!("files/line.pdf").to_vec()).unwrap();
    assert_eq!(d.loose.len(), 9);
    let holes: Vec<usize> = d.loose.iter().map(|p| outline::from_path(p).len()).collect();
    assert_eq!(holes, [1, 2, 1, 2, 1, 1, 2, 2, 2]);
    assert!(sheet::read_pdf(b"%PDF-nothing".to_vec()).is_err());
    assert!(sheet::read_svg(b"nothing").is_err());
}

/// What is kept from one family to the next is never out of date: one change after another, each of another
/// kind, and every time the same as if it had been made from nothing.
#[test]
fn nothing_kept_is_out_of_date() {
    use gutenberg_core::{blocks::Blocks, kurbo::BezPath, outline::Bend, Layer, Line, Mode, Side, Trim};
    let layer = |d: &str, mode: Mode| Layer::new("Box", &outline::from_path(&BezPath::from_svg(d).unwrap()), mode);
    let bar = "M100 200 H700 V300 H100 Z";
    let steps: Vec<Box<dyn Fn(&mut Project)>> = vec![
        Box::new(|p| { let d = p.letters[&'l'].path.clone(); p.edits.insert('l', d); }),
        Box::new(|p| { p.corners.insert('l', vec![(0, 0, 20.0, Bend::Round)]); }),
        Box::new(|p| { p.corners.insert('l', vec![(0, 0, 20.0, Bend::Notch)]); }),
        Box::new(|p| { p.layers.insert('o', vec![layer(bar, Mode::Cut)]); }),
        Box::new(|p| { p.layers.get_mut(&'o').unwrap()[0].grow = 14.0; }),
        Box::new(|p| { p.layers.get_mut(&'o').unwrap()[0].line = Some(Line { width: 30.0, ..Line::default() }); }),
        Box::new(|p| { p.layers.get_mut(&'o').unwrap()[0].on = false; }),
        Box::new(|p| { p.layers.get_mut(&'o').unwrap()[0].on = true; }),
        // The drawing under a layer that stays as it was.
        Box::new(|p| { let d = p.letters[&'e'].path.clone(); p.edits.insert('o', d); }),
        Box::new(|p| { p.bare.insert('o'); p.layers.get_mut(&'o').unwrap()[0].mode = Mode::Add; }),
        Box::new(|p| { p.bare.remove(&'o'); }),
        Box::new(|p| { p.serifs.on = true; }),
        Box::new(|p| { p.traps.on = true; }),
        Box::new(|p| { p.without.insert('n', gutenberg_core::Without { serifs: true, traps: false, ..Default::default() }); }),
        Box::new(|p| { p.sides.insert('n', Side { left: 9.0, right: -4.0 }); }),
        Box::new(|p| { p.spacing = 1.2; }),
        Box::new(|p| { p.heavy_trims.insert('g', Trim { stroke: 0.8, width: 1.0 }); }),
        Box::new(|p| { p.width = 0.8; }),
        Box::new(|p| { p.width = 1.0; }),
        Box::new(|p| { p.mono = Some(600.0); }),
        Box::new(|p| { p.mono = None; }),
        // The letters that say how much room all the others get.
        Box::new(|p| { let d = p.letters[&'o'].path.clone(); p.edits.insert('n', d); }),
        Box::new(|p| { p.edits.clear(); p.corners.clear(); }),
        Box::new(|p| { p.blocks = Some(Blocks::default()); p.letters.remove(&'k'); }),
        Box::new(|p| { p.layers.insert('k', vec![layer(bar, Mode::Add)]); }),
        Box::new(|p| { p.blocks = None; }),
        Box::new(|p| { p.layers.clear(); }),
    ];
    let mut p = sample();
    let mut f = Family::build(&p).unwrap();
    for (i, step) in steps.iter().enumerate() {
        let old = p.clone();
        step(&mut p);
        assert!(p != old, "step {i} changes nothing");
        f = Family::rebuild(&p, Some((&old, &f))).unwrap();
        let slow = Family::build(&p).unwrap();
        assert_eq!(f.notes, slow.notes, "step {i}");
        assert!(f.drawn == slow.drawn, "step {i}");
        assert!(f.glyphs.keys().eq(slow.glyphs.keys()), "step {i}");
        for (c, g) in &slow.glyphs { for k in 0..3 { let (a, b) = (&g.masters[k], &f.glyphs[c].masters[k]); assert!(a.outline == b.outline && a.advance == b.advance && g.shift == f.glyphs[c].shift, "step {i}: {c}"); } }
    }
}

#[test]
fn letters_share_their_parts() {
    use gutenberg_core::{kurbo::BezPath, Layer, Line, Mode};
    let part = |d: &str| Layer::new("Part", &outline::from_path(&BezPath::from_svg(d).unwrap()), Mode::Add);
    let wide = |p: &Project, c: char, i: usize| { let b = outline::bounds(&p.layers[&c][i].outline()).unwrap(); (b.x0, b.x1) };
    let mut p = Project::default();
    p.layers.insert('n', vec![part("M50 0 H130 V500 H50 Z"), part("M130 400 C130 500 300 500 300 300 V0 H220 V300 C220 420 130 420 130 300 Z")]);
    p.share('n', 0, &['h', 'm']);
    p.share('n', 1, &['h', 'm', 'm', 'u']);
    assert_eq!(p.parts.len(), 2);
    let t = p.layers[&'n'][1].tie.unwrap().part;
    assert_eq!(p.sharing(t), vec!['h', 'm', 'm', 'n', 'u']);

    // Moving one, or turning it over, is only its own.
    let step = |p: &mut Project, f: &dyn Fn(&mut Project)| { let was = p.clone(); f(p); p.follow(&was); };
    let set = |p: &mut Project, c: char, i: usize, f: &dyn Fn(gutenberg_core::kurbo::Point) -> gutenberg_core::kurbo::Point, back: bool| { let l = &mut p.layers.get_mut(&c).unwrap()[i]; let o: Vec<_> = l.outline().iter().map(|k| { let k = k.map(f); if back { k.reversed() } else { k } }).collect(); l.set(&o); };
    step(&mut p, &|p| set(p, 'm', 2, &|q| (q.x + 170.0, q.y).into(), false));
    step(&mut p, &|p| set(p, 'u', 0, &|q| (430.0 - q.x, 500.0 - q.y).into(), false));
    step(&mut p, &|p| set(p, 'h', 1, &|q| (430.0 - q.x, q.y).into(), true));
    assert_eq!(p.layers[&'u'][0].tie.unwrap().flip, [true, true]);
    assert_eq!(p.layers[&'h'][1].tie.unwrap().flip, [true, false]);
    assert_eq!((wide(&p, 'm', 1), wide(&p, 'm', 2), wide(&p, 'n', 1)), ((130.0, 300.0), (300.0, 470.0), (130.0, 300.0)));

    // A point pulled in one goes with all of them, each its own way round.
    step(&mut p, &|p| set(p, 'n', 1, &|q| if q.x > 290.0 { (q.x + 20.0, q.y).into() } else { q }, false));
    assert_eq!((wide(&p, 'm', 1), wide(&p, 'm', 2)), ((130.0, 320.0), (300.0, 490.0)));
    assert_eq!((wide(&p, 'u', 0), wide(&p, 'h', 1)), ((110.0, 300.0), (110.0, 300.0)));
    // And from one that was turned over.
    step(&mut p, &|p| set(p, 'u', 0, &|q| if q.x < 115.0 { (q.x - 10.0, q.y).into() } else { q }, false));
    assert_eq!((wide(&p, 'n', 1), wide(&p, 'm', 2), wide(&p, 'h', 1)), ((130.0, 330.0), (300.0, 500.0), (100.0, 300.0)));
    // Both of m's stretched at once: they stay in their places, and the others follow the shape.
    step(&mut p, &|p| for i in [1, 2] { set(p, 'm', i, &|q| (q.x * 1.1, q.y).into(), false) });
    let (a, b, n) = (wide(&p, 'm', 1), wide(&p, 'm', 2), wide(&p, 'n', 1));
    assert!((a.0 - 143.0).abs() < 0.1 && (b.0 - 330.0).abs() < 0.1 && (n.1 - n.0 - 220.0).abs() < 0.1, "{a:?} {b:?} {n:?}");
    // What is done to a layer goes along as well, and a corner.
    step(&mut p, &|p| p.layers.get_mut(&'h').unwrap()[0].grow = 6.0);
    assert!("nhm".chars().all(|c| p.layers[&c][0].grow == 6.0));
    step(&mut p, &|p| { let l = &mut p.layers.get_mut(&'n').unwrap()[0]; let mut o = l.outline(); o[0].nodes[0].soft = 20.0; l.set(&o); });
    assert!("nhm".chars().all(|c| p.layers[&c][0].corners.len() == 1));
    step(&mut p, &|p| p.layers.get_mut(&'m').unwrap()[0].line = Some(Line::default()));
    assert!("nhm".chars().all(|c| p.layers[&c][0].line.is_some()));

    // One that was let go stays as it is, and a file keeps all of it.
    step(&mut p, &|p| p.layers.get_mut(&'u').unwrap()[0].tie = None);
    let u = p.layers[&'u'].clone();
    step(&mut p, &|p| set(p, 'n', 1, &|q| (q.x, q.y * 1.2).into(), false));
    assert_eq!(p.layers[&'u'], u);
    let mut again = Project::open(&p.save()).unwrap();
    assert_eq!(again, p);
    again.follow(&Project::default());
    assert_eq!(again, p);
    // With the last of its layers a part is gone too.
    step(&mut p, &|p| for c in "nhm".chars() { p.layers.get_mut(&c).unwrap().truncate(1); });
    assert_eq!(p.parts.len(), 1);
}

#[test]
fn shapes_that_only_touch_are_both_there() {
    use gutenberg_core::{family::stack, kurbo::BezPath, Layer, Mode};
    let part = |d: &str| Layer::new("Part", &outline::from_path(&BezPath::from_svg(d).unwrap()), Mode::Add);
    let (stem, arch) = (part("M80 0 H165 V520 H80 Z"), part("M165 330 C165 410 215 448 285 448 C355 448 395 405 395 325 V0 H480 V340 C480 460 410 532 305 532 C235 532 190 500 165 455 Z"));
    let one = |l: &Layer| { let o = stack(vec![], &[l.clone()], &mut vec![]); println!("one {:?}", outline::path(&o).to_svg()); o.iter().map(|c| c.area()).sum::<f64>() };
    let both = stack(vec![], &[stem.clone(), arch.clone()], &mut vec![]);
    println!("both {:?}", outline::path(&both).to_svg());
    let area: f64 = both.iter().map(|c| c.area()).sum();
    assert!((area - one(&stem) - one(&arch)).abs() < 5.0, "{area}");
}

#[test]
fn mistakes_are_found_and_put_right() {
    use gutenberg_core::check::{look, mend_all, Kind};
    let mut p = sample();
    let f = Family::build(&p).unwrap();
    assert!(look(&p, &f).len() < 10, "{:?}", look(&p, &f));
    let n = mend_all(&mut p, &f, |_| true);
    assert!(n > 0);
    let f = Family::build(&p).unwrap();
    assert!(look(&p, &f).is_empty(), "{:?}", look(&p, &f));
    let good = p.clone();
    let looks = |p: &Project| look(p, &Family::build(p).unwrap());
    // One mistake of each kind, found where it was made, and gone once put right.
    let drawn = |c: char| good.drawing(c).unwrap_or_else(|| f.drawn[&c].clone());
    let near = |o: &Outline, x: Option<f64>, y: Option<f64>| -> Vec<(usize, usize)> { o.iter().enumerate().flat_map(|(c, k)| k.nodes.iter().enumerate().filter(|(_, n)| x.is_none_or(|x| (n.p.x - x).abs() < 1.0) && y.is_none_or(|y| (n.p.y - y).abs() < 1.0)).map(move |(i, _)| (c, i)).collect::<Vec<_>>()).collect() };
    let cases: Vec<(Kind, char, Box<dyn Fn(&mut Project)>)> = vec![
        (Kind::Strokes, 'h', Box::new(|p| { let mut o = drawn('h'); let x = outline::bounds(&o).unwrap().x0; for (c, i) in near(&o, Some(x), None) { o[c].nodes[i].p.x -= 4.0; } p.draw('h', &o); })),
        (Kind::Lines, 'H', Box::new(|p| { let mut o = drawn('H'); for (c, i) in near(&o, None, Some(0.0)) { o[c].nodes[i].p.y = 3.0; } p.draw('H', &o); })),
        (Kind::Curves, 'o', Box::new(|p| { let mut o = drawn('o'); o[0].nodes[0].out.as_mut().unwrap().0 += Vec2::new(6.0, 6.0); p.draw('o', &o); })),
        (Kind::Points, 'E', Box::new(|p| { let mut o = drawn('E'); let mut n = o[0].nodes[0]; n.p.x += 0.5; o[0].nodes.insert(1, n); p.draw('E', &o); })),
        (Kind::Room, 'n', Box::new(|p| { p.sides.insert('n', Side { left: 12.0, right: 0.0 }); })),
        (Kind::Touching, 'r', Box::new(|p| { p.kerning.set("rn", 2, -200.0); })),
    ];
    for (kind, c, wrong) in &cases {
        let mut p = good.clone();
        wrong(&mut p);
        let found = looks(&p);
        let k = found.iter().find(|k| k.kind == *kind && k.letter == *c).unwrap_or_else(|| panic!("{kind:?} in {c}: {found:?}")).clone();
        assert!(found.iter().all(|k| k.letter == *c), "{kind:?}: {found:?}");
        let mut left = p.clone();
        left.leave.insert(k.key());
        assert!(!looks(&left).iter().any(|f| f.key() == k.key()));
        let f = Family::build(&p).unwrap();
        mend_all(&mut p, &f, |o| o.is_like(&k));
        let after = looks(&p);
        assert!(!after.iter().any(|f| f.kind == *kind), "{kind:?} in {c}: {after:?}");
        let mut p = good.clone();
        wrong(&mut p);
        let f = Family::build(&p).unwrap();
        mend_all(&mut p, &f, |_| true);
        assert!(looks(&p).is_empty(), "{kind:?}: {:?}", looks(&p));
    }
}

#[test]
fn pairs_are_kerned_by_themselves_and_give_way_to_a_hand() {
    let mut p = sample();
    p.kerning.auto = true;
    let t = std::time::Instant::now();
    let f = Family::build(&p).unwrap();
    println!("all built in {:?}", t.elapsed());
    let k = |f: &Family, s: &str, w: f64| { let c: Vec<char> = s.chars().collect(); f.kern(c[0], c[1], w) };
    for s in ["AV", "To", "Ty", "LT", "r.", "Vo", "TA", "PA", "AT", "LY", "Ya", "HH", "nn", "oo", "no", "OO", "HO", "ii", "rn", "f."] { print!("{s} {} ", k(&f, s, 400.0)); }
    println!("\n{} pairs", f.suggested.pairs.len());
    for s in ["AV", "To", "Ty", "LT", "r.", "TA", "PA", "AT", "LY", "Ya", "P."] { assert!((-140.0..=-15.0).contains(&k(&f, s, 400.0)), "{s} {}", k(&f, s, 400.0)); }
    for s in ["HH", "nn", "oo", "no", "on", "HO", "OH", "nh", "II", "il"] { assert_eq!(k(&f, s, 400.0), 0.0, "{s}"); }
    // Accents go with their letters, other weights with the Regular.
    assert_eq!(k(&f, "Tó", 400.0), k(&f, "To", 400.0));
    assert!(k(&f, "AV", 900.0) < k(&f, "AV", 400.0));
    // A letter that changes takes its pairs along, and comes to the same as from the start.
    let mut q = p.clone();
    let wide: Vec<_> = f.drawn[&'V'].iter().map(|c| c.map(|p| gutenberg_core::kurbo::Point::new(p.x * 1.2, p.y))).collect();
    q.draw('V', &wide);
    let next = Family::rebuild(&q, Some((&p, &f))).unwrap();
    assert_eq!(next.kerning, Family::build(&q).unwrap().kerning);
    assert_ne!(k(&next, "AV", 400.0), k(&f, "AV", 400.0));
    // Set by hand it stays, zero too, and the other weights go on from what there was.
    p.kerning.set("AV", 2, 0.0);
    let mut heavy = p.kerning.clone();
    f.keep_pair(&mut heavy, "To");
    heavy.set("To", 7, -12.0);
    p.kerning = heavy;
    let g = Family::build(&p).unwrap();
    assert_eq!([k(&g, "AV", 400.0), k(&g, "To", 900.0), k(&g, "To", 400.0)], [0.0, -12.0, k(&f, "To", 400.0)]);
    p.kerning.remove("AV");
    assert_eq!(k(&Family::build(&p).unwrap(), "AV", 400.0), k(&f, "AV", 400.0));
    // In the file as well, and gone when nobody wants it.
    p.kerning.auto = false;
    assert_eq!(k(&Family::build(&p).unwrap(), "AV", 400.0), 0.0);
    p.kerning.auto = true;
    p.mono = Some(600.0);
    assert!(Family::build(&p).unwrap().kerning.find('T', 'a').is_none());
}

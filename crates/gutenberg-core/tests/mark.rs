use gutenberg_core::kurbo::{BezPath, Shape};
use gutenberg_core::names::MARK;
use gutenberg_core::{mark, outline, sheet, sketch, Edges, Family, Kind, Layer, Mode, Motif, Pattern, Project};

fn sample() -> Family {
    let mut p = Project::default();
    p.take(&sketch::read(include_bytes!("../../gutenberg-app/assets/sample.sketch")).unwrap());
    Family::build(&p).unwrap()
}
fn begun(words: &str) -> Project { let mut p = Project { mark: true, weights: vec![400], ..Project::default() }; assert!(p.write_mark(&sample(), words, 700.0).is_empty()); p }
fn made(p: &Project) -> outline::Outline { let f = Family::build(p).unwrap(); f.at(&f.glyphs[&MARK], 400.0).outline }
fn area(o: &outline::Outline) -> f64 { o.iter().map(|c| c.area()).sum() }
fn circle() -> Layer { Layer::new("Oval", &outline::from_path(&gutenberg_core::kurbo::Circle::new((300.0, 350.0), 200.0).to_path(0.1)), Mode::Add) }

#[test]
fn words_become_layers_and_stay_as_wide_as_they_are_set() {
    let p = begun("Ola mar");
    let names: Vec<&str> = p.layers[&MARK].iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names, ["O", "l", "a", "m", "a", "r"]);
    let f = sample();
    let wide: f64 = "Ola mar".chars().map(|c| f.advance(&f.glyphs[&c], 700.0)).sum();
    let b = outline::bounds(&made(&p)).unwrap();
    assert!(b.x0.abs() < 1.0 && b.x1 < wide && b.x1 > wide * 0.93, "{b:?} {wide}");
    // More words stand beside them, and what the font doesn't have is said.
    let mut q = p.clone();
    assert_eq!(q.write_mark(&f, "o漢", 400.0), ['漢']);
    assert_eq!(q.layers[&MARK].len(), 7);
    assert!(outline::bounds(&q.layers[&MARK][6].solid()).unwrap().x0 > b.x1 + 50.0);
}

#[test]
fn a_mark_is_saved_and_a_font_file_says_nothing_of_it() {
    let mut p = begun("G");
    p.layers.get_mut(&MARK).unwrap()[0].pattern = Some(Pattern { of: Motif::Dots, ..Pattern::default() });
    assert_eq!(Project::open(&p.save()).unwrap(), p);
    let plain = Project::default().save();
    assert!(!plain.contains("\"mark\"") && !plain.contains("pattern"));
}

#[test]
fn small_dots_are_kept_through_everything() {
    let mut p = Project { mark: true, ..Project::default() };
    p.layers.insert(MARK, vec![Layer { pattern: Some(Pattern { of: Motif::Dots, step: 16.0, ink: 0.3, ..Pattern::default() }), ..circle() }]);
    let whole = std::f64::consts::PI * 200.0 * 200.0;
    let near = |o: &outline::Outline, share: f64, what: &str| { let a = area(o) / whole; assert!((a - share).abs() < 0.03, "{what}: {a}"); };
    let o = made(&p);
    assert!(o.len() > 300, "{}", o.len());
    near(&o, 0.3, "layer");
    near(&made(&Project { seen: Kind::Shadow, effects: gutenberg_core::Effects { gap: 0.0, far: 8.0, ..Default::default() }, ..p.clone() }), 0.55, "shadow");
    // Made one drawing it is the same shapes.
    let f = Family::build(&p).unwrap();
    let mut q = p.clone();
    q.flatten(MARK, &f.drawn.get(&MARK).cloned().unwrap_or_default());
    assert!(!q.layers.contains_key(&MARK));
    near(&made(&q), 0.3, "one drawing");
}

#[test]
fn a_pattern_cuts_and_crosses_like_any_shape() {
    let box_ = Layer::new("Box", &outline::from_path(&gutenberg_core::kurbo::Rect::new(0.0, 0.0, 600.0, 700.0).to_path(0.1)), Mode::Add);
    let stripes = Pattern { step: 40.0, ..Pattern::default() };
    let round = std::f64::consts::PI * 200.0 * 200.0;
    for (mode, want) in [(Mode::Cut, 420000.0 - round / 2.0), (Mode::Cross, round / 2.0), (Mode::Add, 420000.0)] {
        let mut p = Project { mark: true, ..Project::default() };
        p.layers.insert(MARK, vec![box_.clone(), Layer { mode, pattern: Some(stripes), ..circle() }]);
        let a = area(&made(&p));
        assert!((a - want).abs() < 4000.0, "{mode:?} {a} {want}");
    }
}

#[test]
fn nothing_kept_of_a_mark_is_out_of_date() {
    let mut p = begun("Ga");
    let mut f = Family::build(&p).unwrap();
    let steps: [fn(&mut Project); 7] = [
        |p| p.layers.get_mut(&MARK).unwrap()[0].pattern = Some(Pattern::default()),
        |p| p.layers.get_mut(&MARK).unwrap()[0].pattern.as_mut().unwrap().step = 30.0,
        |p| p.layers.get_mut(&MARK).unwrap()[1].mode = Mode::Except,
        |p| p.edges = Edges { on: true, size: 20.0, ..Edges::default() },
        |p| p.seen = Kind::Outline,
        |p| { p.layers.get_mut(&MARK).unwrap().remove(0); }, |p| p.seen = Kind::Plain,
    ];
    for (i, s) in steps.into_iter().enumerate() {
        let was = p.clone();
        s(&mut p);
        f = Family::rebuild(&p, Some((&was, &f))).unwrap();
        assert_eq!(f.at(&f.glyphs[&MARK], 400.0), { let n = Family::build(&p).unwrap(); n.at(&n.glyphs[&MARK], 400.0) }, "step {i}");
    }
    // A font after it, and one before, take nothing from it.
    let font = { let mut p = Project::default(); p.take(&sketch::read(include_bytes!("../../gutenberg-app/assets/sample.sketch")).unwrap()); p };
    let g = Family::rebuild(&font, Some((&p, &f))).unwrap();
    assert!(!g.glyphs.contains_key(&MARK) && g.glyphs.len() > 60);
    assert_eq!(Family::rebuild(&p, Some((&font, &g))).unwrap().glyphs.len(), 1);
}

#[test]
fn artwork_comes_back_as_it_left() {
    let o = made(&begun("Rg"));
    let p: BezPath = outline::path(&o);
    let b = p.bounding_box();
    let s = mark::svg(&p, 0.1);
    let d = sheet::read_svg(s.as_bytes()).unwrap();
    let back = d.letters.iter().map(|l| &l.path).chain(&d.loose).map(|p| p.bounding_box()).reduce(|a, b| a.union(b)).unwrap();
    assert!((back.width() - b.width()).abs() < 0.1 && (back.height() - b.height()).abs() < 0.1);
    assert!((mark::frame(&p, 0.1).height() - b.height() - b.height().min(b.width()) * 0.2).abs() < 0.01);
    let file = mark::pdf(&p, 0.0);
    assert!(file.starts_with(b"%PDF") && String::from_utf8_lossy(&file).contains("/MediaBox [0 0 595.000"));
    let d = sheet::read_pdf(file).unwrap();
    assert!(!d.loose.is_empty());
}

/// Many combinations, as a person playing with the sliders goes through them: none may lose the drawing.
#[test]
fn every_pattern_in_every_version_leaves_something_sensible() {
    let base = begun("Rg&");
    let solid = area(&made(&base));
    let motifs = [Motif::Stripes, Motif::Waves, Motif::Grid, Motif::Checks, Motif::Dots, Motif::Rings, Motif::Rays];
    std::thread::scope(|s| for of in motifs { let base = &base; s.spawn(move || {
        let mut bad = vec![];
        for (step, ink, angle, fade, edge) in [(50.0, 0.5, 0.0, 0.0, 0.0), (23.0, 0.35, 45.0, 0.8, 0.0), (80.0, 0.6, -30.0, -0.5, 14.0), (35.0, 0.5, 90.0, 0.0, 8.0)] {
            let mut p = base.clone();
            for l in p.layers.get_mut(&MARK).unwrap() { l.pattern = Some(Pattern { of, step, ink, angle, fade, edge }); }
            let a = area(&made(&p)) / solid;
            if !(a > 0.15 && a < 0.97) { bad.push(format!("{of:?} {step} {angle}: {a}")); }
            for seen in [Kind::Outline, Kind::Shadow, Kind::Block] { p.seen = seen; let k = area(&made(&p)) / solid; if !(k > 0.05 && k < 2.5) { bad.push(format!("{of:?} {seen:?} {step} {angle}: {k}")); } }
        }
        assert!(bad.is_empty(), "{bad:?}");
    }); });
}

/// A whole name in the pattern as it comes, with every version but 3D of the busiest ones.
#[test]
fn an_ordinary_pattern_takes_versions() {
    for of in [Motif::Stripes, Motif::Waves, Motif::Grid, Motif::Checks, Motif::Dots, Motif::Rings, Motif::Rays] {
        let mut p = begun("Gutenberg");
        for l in p.layers.get_mut(&MARK).unwrap() { l.pattern = Some(Pattern { of, ..Pattern::default() }); }
        let f = Family::build(&p).unwrap();
        assert!(f.takes(Kind::Outline) && f.takes(Kind::Shadow), "{of:?}");
        assert!(f.takes(Kind::Block) || matches!(of, Motif::Dots | Motif::Grid), "{of:?}");
    }
}

/// How long a change takes. Only says so; how fast is fast enough depends on the computer.
#[test]
#[ignore = "measures, and says how long"]
fn speed() {
    let ms = |f: &mut dyn FnMut()| { let t = std::time::Instant::now(); f(); t.elapsed().as_secs_f64() * 1000.0 };
    let word = begun("Gutenberg");
    println!("plain word: {:.0} ms", ms(&mut || { made(&word); }));
    for of in [Motif::Stripes, Motif::Waves, Motif::Grid, Motif::Checks, Motif::Dots, Motif::Rings, Motif::Rays] {
        for step in [50.0, 20.0] {
            let pattern = Some(Pattern { of, step, ..Pattern::default() });
            let mut one = word.clone();
            one.layers.get_mut(&MARK).unwrap()[0].pattern = pattern;
            let mut all = word.clone();
            for l in all.layers.get_mut(&MARK).unwrap() { l.pattern = pattern; }
            let f = Family::build(&all).unwrap();
            let mut pulled = all.clone();
            pulled.layers.get_mut(&MARK).unwrap()[0].grow = 3.0;
            let l = &one.layers[&MARK][0];
            let t = [ms(&mut || { l.shape(); }), ms(&mut || { made(&one); }), ms(&mut || { made(&all); }), ms(&mut || { Family::rebuild(&pulled, Some((&all, &f))); })];
            let v = [Kind::Outline, Kind::Shadow, Kind::Block].map(|seen| { let p = Project { seen, ..all.clone() }; let f = Family::rebuild(&p, Some((&all, &f))).unwrap(); ms(&mut || { f.at(&f.glyphs[&MARK], 400.0); }) });
            println!("{of:?} {step}, {} points: one layer {:.0}, word with one {:.0}, with nine {:.0}, one of nine pulled {:.0}; outline {:.0}, shadow {:.0}, 3D {:.0} ms, 0 where it is refused", f.glyphs[&MARK].masters[1].outline.iter().map(|c| c.len()).sum::<usize>(), t[0], t[1], t[2], t[3], v[0], v[1], v[2]);
        }
    }
}

/// The first logotypes were saved without the letter of each layer. Opened now, an n has the serifs of an n: at the
/// head only on the left, where any other shape would have two.
#[test]
fn serifs_on_a_logotype_from_before() {
    let mut p = begun("n");
    p.serifs.on = true;
    let as_n = made(&p);
    for l in p.layers.get_mut(&MARK).unwrap() { l.letter = None; }
    let text = p.save();
    assert!(!text.contains("\"letter\""));
    assert_eq!(made(&Project::open(&text).unwrap()), as_n);
    p.serifs.on = false;
    assert!(made(&p) != as_n);
}

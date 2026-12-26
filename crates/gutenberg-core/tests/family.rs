use gutenberg_core::kurbo::{Affine, BezPath, Rect, Shape};
use gutenberg_core::{family, font, outline, sheet, sketch, weight, Drawing, Family, Project, Trim, WEIGHTS};
use serde_json::{json, Value};
use std::io::Write;

const SAMPLE: &[u8] = include_bytes!("../../gutenberg-app/assets/sample.sketch");

fn sample() -> Project { let mut p = Project::default(); p.take(&sketch::read(SAMPLE).unwrap()); p }

fn file(layers: Value) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    z.start_file("pages/1.json", zip::write::SimpleFileOptions::default()).unwrap();
    z.write_all(json!({"_class": "page", "layers": layers}).to_string().as_bytes()).unwrap();
    z.finish().unwrap().into_inner()
}
fn layer(class: &str, name: &str, [x, y, w, h]: [f64; 4], more: Value) -> Value {
    let mut v = json!({"_class": class, "name": name, "isVisible": true, "rotation": 0, "booleanOperation": -1, "frame": {"x": x, "y": y, "width": w, "height": h}});
    v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    v
}
fn square(radius: f64) -> Value {
    let p = |s: &str| json!({"_class": "curvePoint", "point": s, "curveFrom": s, "curveTo": s, "hasCurveFrom": false, "hasCurveTo": false, "cornerRadius": radius});
    json!([p("{0, 0}"), p("{1, 0}"), p("{1, 1}"), p("{0, 1}")])
}
fn rect(name: &str, at: [f64; 4], op: i64) -> Value { let mut v = layer("rectangle", name, at, json!({"points": square(0.0)})); v["booleanOperation"] = op.into(); v }
fn area(p: &BezPath) -> f64 { outline::tidy(&outline::from_path(p), 100.0).iter().map(|c| c.area()).sum() }

#[test]
fn weights_share_their_points() {
    let f = Family::build(&sample()).unwrap();
    assert!(f.missing().is_empty(), "{:?}", f.missing());
    for g in f.glyphs.values() {
        for m in &g.masters {
            assert_eq!(m.outline.len(), g.masters[1].outline.len(), "{}", g.ch);
            for (a, b) in m.outline.iter().zip(&g.masters[1].outline) {
                assert_eq!(a.len(), b.len(), "{}", g.ch);
                assert!((0..a.len()).all(|i| a.is_line(i) == b.is_line(i)), "{}", g.ch);
                assert!(a.area() * b.area() > 0.0, "{} turned inside out", g.ch);
                assert!(a.nodes.iter().all(|n| n.p.is_finite()), "{}", g.ch);
            }
        }
    }
}

#[test]
fn heights_stay_and_strokes_change() {
    let f = Family::build(&sample()).unwrap();
    for c in "HEzxnoIlbpT".chars() {
        let b = |w| outline::bounds(&f.glyphs[&c].at(w).outline).unwrap();
        for w in [200.0, 700.0, 900.0] {
            assert!((b(w).y0 - b(400.0).y0).abs() < 3.0, "{c} at {w}: foot {} for {}", b(w).y0, b(400.0).y0);
            assert!((b(w).y1 - b(400.0).y1).abs() < 3.0, "{c} at {w}: head {} for {}", b(w).y1, b(400.0).y1);
        }
    }
    let stem = |w| weight::stroke(&[&f.glyphs[&'H'].at(w).outline], true).unwrap();
    assert!((stem(900.0) / stem(400.0) - weight::HEAVY.stem).abs() < 0.08, "{}", stem(900.0) / stem(400.0));
    assert!((stem(200.0) / stem(400.0) - weight::THIN.stem).abs() < 0.04, "{}", stem(200.0) / stem(400.0));
    assert!(WEIGHTS.windows(2).all(|w| stem(w[0].1 as f64) < stem(w[1].1 as f64)));
}

#[test]
fn regular_is_left_as_drawn() {
    let p = sample();
    let f = Family::build(&p).unwrap();
    for (c, l) in &p.letters {
        let drawn = BezPath::from_svg(&l.path).unwrap();
        let k = f.glyphs[c].masters[1].outline.iter().map(|c| c.area()).sum::<f64>() / area(&drawn);
        let h = f.glyphs[&'H'].masters[1].outline.iter().map(|c| c.area()).sum::<f64>() / area(&BezPath::from_svg(&p.letters[&'H'].path).unwrap());
        assert!((k / h - 1.0).abs() < 0.005, "{c}: {k} for {h}");
    }
}

#[test]
fn trims_touch_one_end_of_one_letter() {
    let mut p = sample();
    let before = Family::build(&p).unwrap();
    p.heavy_trims.insert('a', Trim { stroke: 0.8, width: 1.05 });
    let after = Family::build(&p).unwrap();
    assert_eq!(before.glyphs[&'a'].masters[0].outline, after.glyphs[&'a'].masters[0].outline);
    assert_ne!(before.glyphs[&'a'].masters[2].outline, after.glyphs[&'a'].masters[2].outline);
    assert_eq!(before.glyphs[&'b'].masters[2].outline, after.glyphs[&'b'].masters[2].outline);
    // ã follows a.
    assert_ne!(before.glyphs[&'ã'].masters[2].outline, after.glyphs[&'ã'].masters[2].outline);
}

#[test]
fn projects_come_back_the_same() {
    let mut p = sample();
    p.heavy_trims.insert('ç', Trim::default());
    assert_eq!(Project::open(&p.save()).unwrap(), p);
    assert!(Project::open("{").is_err());
}

#[test]
fn fonts_are_written() {
    let f = Family::build(&sample()).unwrap();
    let info = font::Info { name: "Ação & Reação", designer: "João" };
    let v = font::variable(&f, &info).unwrap();
    assert!(v.len() > 10_000);
    assert_eq!(&font::woff2(&v).unwrap()[..4], b"wOF2");
    for w in WEIGHTS { font::fixed(&f, &info, w.1).unwrap(); }
    assert_eq!(font::file_name("Ação & Reação"), "AoReao");
}

#[test]
fn sketch_shapes_are_joined_as_drawn() {
    // A frame made by subtraction, a cross by union, an L from an overlap, and a rounded corner.
    let group = |name: &str, layers: Value| layer("shapeGroup", name, [10.0, 20.0, 100.0, 100.0], json!({"layers": layers}));
    let d = sketch::read(&file(json!([
        group("O", json!([rect("a", [0.0, 0.0, 100.0, 100.0], -1), rect("b", [20.0, 20.0, 60.0, 60.0], 1)])),
        group("t", json!([rect("a", [40.0, 0.0, 20.0, 100.0], -1), rect("b", [0.0, 40.0, 100.0, 20.0], 0)])),
        group("x", json!([rect("a", [0.0, 0.0, 60.0, 60.0], -1), rect("b", [40.0, 40.0, 60.0, 60.0], 2)])),
        layer("rectangle", "period", [0.0, 0.0, 20.0, 20.0], json!({"points": square(10.0)})),
        layer("text", "q", [0.0, 0.0, 20.0, 20.0], json!({})),
        layer("rectangle", "Background", [0.0, 0.0, 900.0, 900.0], json!({"points": square(0.0)})),
    ]))).unwrap();
    let get = |c| area(&d.letters.iter().find(|l| l.ch == c).unwrap().path);
    assert!((get('O') - 6400.0).abs() < 1.0, "{}", get('O'));
    assert!((get('t') - 3600.0).abs() < 1.0, "{}", get('t'));
    assert!((get('x') - 400.0).abs() < 1.0, "{}", get('x'));
    assert!((get('.') - std::f64::consts::PI * 100.0).abs() < 1.0, "{}", get('.'));
    assert_eq!(d.letters.len(), 4);
    assert!(d.notes.iter().any(|n| n.starts_with("q:")));
}

#[test]
fn turned_and_flipped_layers_stay_in_place() {
    // An L-shaped triangle, turned a quarter and flipped inside a moved group.
    let mut v = layer("shapePath", "L", [10.0, 0.0, 40.0, 20.0], json!({"points": [
        {"point": "{0, 0}", "hasCurveFrom": false, "hasCurveTo": false}, {"point": "{1, 1}", "hasCurveFrom": false, "hasCurveTo": false}, {"point": "{0, 1}", "hasCurveFrom": false, "hasCurveTo": false}]}));
    v["rotation"] = 90.into();
    let d = sketch::read(&file(json!([layer("group", "row", [100.0, 50.0, 10.0, 10.0], json!({"layers": [v]}))]))).unwrap();
    let b = d.letters[0].path.bounding_box();
    assert!((b.x0 - 120.0).abs() < 1e-6 && (b.x1 - 140.0).abs() < 1e-6 && (b.y0 + 80.0).abs() < 1e-6 && (b.y1 + 40.0).abs() < 1e-6, "{b:?}");
}

#[test]
fn rows_find_their_own_baseline() {
    // Two rows, each with a letter that hangs below the line.
    let mut p = Project::default();
    let mut add = |ch, x: f64, y: f64, w: f64, h: f64| p.add(&Drawing { ch, path: Affine::FLIP_Y * Rect::new(x, y - h, x + w, y).to_path(0.1), board: None });
    add('H', 0.0, 500.0, 60.0, 100.0);
    add('p', 100.0, 530.0, 50.0, 100.0);
    add('n', 200.0, 500.0, 50.0, 70.0);
    add('x', 0.0, 900.0, 50.0, 70.0);
    add('g', 100.0, 930.0, 50.0, 100.0);
    let f = Family::build(&p).unwrap();
    let foot = |c| outline::bounds(&f.glyphs[&c].masters[1].outline).unwrap().y0;
    for (c, y) in [('H', 0.0), ('n', 0.0), ('x', 0.0), ('p', -210.0), ('g', -210.0)] { assert!((foot(c) - y).abs() < 1.0, "{c}: {}", foot(c)); }
    assert_eq!(f.metrics.cap.round(), 700.0);
}

#[test]
fn nothing_lands_far_from_the_line() {
    // The sample has its accents in a row of their own.
    let f = Family::build(&sample()).unwrap();
    for g in f.glyphs.values().filter(|g| g.ch != ' ') {
        let b = outline::bounds(&g.masters[1].outline).unwrap();
        assert!(b.y0 > -320.0 && b.y1 < 1000.0, "{}: {b:?}", g.ch);
    }
}

#[test]
fn one_letter_is_enough_and_none_is_no_crash() {
    assert!(Family::build(&Project::default()).is_none());
    let mut p = Project::default();
    p.add(&Drawing { ch: 'o', path: gutenberg_core::kurbo::Circle::new((0.0, 0.0), 50.0).to_path(0.01), board: None });
    let f = Family::build(&p).unwrap();
    font::variable(&f, &font::Info { name: "", designer: "" }).unwrap();
    assert_eq!(family::position(400.0), 0.0);
}

#[test]
fn svg_with_a_transform() {
    let d = sheet::read_svg(br#"<svg xmlns="http://www.w3.org/2000/svg"><defs><path d="M0 0H9V9Z"/></defs><g transform="translate(10,5) scale(2)"><rect width="10" height="10"/></g></svg>"#).unwrap();
    let b = d.loose[0].bounding_box();
    assert_eq!((b.x0, b.y0, b.x1, b.y1), (10.0, -25.0, 30.0, -5.0));
    assert!(sheet::read_svg(b"<svg/>").is_err());
    assert!(sketch::read(b"nonsense").is_err());
}

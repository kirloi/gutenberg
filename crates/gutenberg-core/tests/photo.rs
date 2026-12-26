//! Letters printed, photographed badly, and traced back.
use gutenberg_core::kurbo::{Affine, BezPath, ParamCurveNearest, PathEl, Point, Shape};
use gutenberg_core::photo::{self, How};
use gutenberg_core::{outline, sheet, sketch, Family, Project};
use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, Transform};

const WORDS: &str = "HOnRBaegsxkS258&";

fn sample() -> Family {
    let mut p = Project::default();
    p.take(&sketch::read(include_bytes!("../../gutenberg-app/assets/sample.sketch")).unwrap());
    Family::build(&p).unwrap()
}

/// The letters in rows of eight, y down, `size` pixels to the em.
fn printed(f: &Family, size: f64) -> Vec<BezPath> {
    let mut at = Point::new(size * 0.5, size * 1.1);
    WORDS.chars().enumerate().map(|(i, c)| {
        if i % 8 == 0 && i > 0 { at = Point::new(size * 0.5, at.y + size * 1.2); }
        let s = f.glyphs[&c].at(400.0);
        let k = size / 1000.0;
        let p = Affine::new([k, 0.0, 0.0, -k, at.x, at.y]) * outline::path(&s.outline);
        at.x += (s.advance + 90.0) * k;
        p
    }).collect()
}

/// Turned, lit from one side, a little out of focus, with grain, as a JPG.
fn photographed(all: &[BezPath], w: u32, h: u32, turn: f64, night: bool) -> Vec<u8> {
    let mut to = Pixmap::new(w, h).unwrap();
    to.fill(Color::WHITE);
    let mut b = PathBuilder::new();
    let m = Point::new(w as f64 / 2.0, h as f64 / 2.0).to_vec2();
    let around = Affine::translate(m) * Affine::rotate(-turn.to_radians()) * Affine::translate(-m);
    for e in all.iter().flat_map(|p| (around * p.clone()).elements().to_vec()) { let f = |p: Point| (p.x as f32, p.y as f32); match e {
        PathEl::MoveTo(p) => { let p = f(p); b.move_to(p.0, p.1) } PathEl::LineTo(p) => { let p = f(p); b.line_to(p.0, p.1) }
        PathEl::CurveTo(x, y, z) => { let (x, y, z) = (f(x), f(y), f(z)); b.cubic_to(x.0, x.1, y.0, y.1, z.0, z.1) } PathEl::ClosePath => b.close(), _ => {}
    } }
    let mut ink = Paint::default();
    ink.set_color(Color::BLACK);
    to.fill_path(&b.finish().unwrap(), &ink, FillRule::Winding, Transform::identity(), None);
    let v: Vec<f32> = to.pixels().iter().map(|p| p.red() as f32).collect();
    let at = |x: i64, y: i64| v[(y.clamp(0, h as i64 - 1) * w as i64 + x.clamp(0, w as i64 - 1)) as usize];
    let mut grain = 12345u32;
    let light: Vec<u8> = (0..(w * h) as i64).map(|i| {
        let (x, y) = (i % w as i64, i / w as i64);
        let mut s = 0.0;
        for dy in -1..=1 { for dx in -1..=1 { s += at(x + dx, y + dy) * [0.25, 0.5, 0.25][(dx + 1) as usize] * [0.25, 0.5, 0.25][(dy + 1) as usize]; } }
        grain = grain.wrapping_mul(1664525).wrapping_add(1013904223);
        let v = 45.0 + s * 0.72;
        let v = if night { 250.0 - v } else { v };
        // Half as bright in one corner as in the other.
        ((v * (1.0 - 0.5 * (x as f32 / w as f32 + y as f32 / h as f32) / 2.0)) + ((grain >> 24) as f32 / 255.0 - 0.5) * 14.0).clamp(0.0, 255.0) as u8
    }).collect();
    let mut out = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 82).encode(&light, w, h, image::ExtendedColorType::L8).unwrap();
    out
}

/// How far the edge of one is from the other, at worst and on the whole.
fn apart(a: &BezPath, b: &BezPath) -> (f64, f64) {
    let near = |p: Point| b.segments().map(|s| s.nearest(p, 0.01).distance_sq).fold(f64::MAX, f64::min).sqrt();
    let all: Vec<f64> = a.segments().flat_map(|s| (0..6).map(move |i| gutenberg_core::kurbo::ParamCurve::eval(&s, i as f64 / 6.0))).map(near).collect();
    (all.iter().copied().fold(0.0, f64::max), all.iter().sum::<f64>() / all.len() as f64)
}

/// What was found, with its points, to look at.
fn drawn(shapes: &[BezPath], to: &str) {
    let mut pic = Pixmap::new(1840, 960).unwrap();
    pic.fill(Color::WHITE);
    let tall = shapes.iter().map(|s| s.bounding_box().height()).fold(1.0, f64::max);
    for (i, s) in shapes.iter().enumerate() {
        let b = s.bounding_box();
        let k = 380.0 / tall;
        let p = Affine::translate(((i % 8) as f64 * 228.0 + 114.0, (i / 8) as f64 * 470.0 + 235.0)) * Affine::new([k, 0.0, 0.0, -k, 0.0, 0.0]) * Affine::translate(-b.center().to_vec2()) * s.clone();
        let mut line = PathBuilder::new();
        let mut dots = PathBuilder::new();
        let f = |p: Point| (p.x as f32, p.y as f32);
        for e in p.elements() { match *e {
            PathEl::MoveTo(p) => { let p = f(p); line.move_to(p.0, p.1); dots.push_circle(p.0, p.1, 3.5) } PathEl::LineTo(p) => { let p = f(p); line.line_to(p.0, p.1); dots.push_circle(p.0, p.1, 3.5) }
            PathEl::CurveTo(x, y, z) => { let (x, y, z) = (f(x), f(y), f(z)); line.cubic_to(x.0, x.1, y.0, y.1, z.0, z.1); dots.push_circle(z.0, z.1, 3.5) } PathEl::ClosePath => line.close(), _ => {}
        } }
        let mut c = Paint::default();
        c.set_color_rgba8(190, 190, 190, 255);
        pic.fill_path(&line.finish().unwrap(), &c, FillRule::EvenOdd, Transform::identity(), None);
        c.set_color_rgba8(220, 30, 20, 255);
        pic.fill_path(&dots.finish().unwrap(), &c, FillRule::Winding, Transform::identity(), None);
    }
    std::fs::write(to, pic.encode_png().unwrap()).unwrap();
}

#[test]
fn a_bad_photo_gives_good_letters() {
    let f = sample();
    for (size, turn, night) in [(300.0, 3.5, false), (180.0, -2.0, true)] {
        let (w, h) = ((size * 6.6) as u32, (size * 2.9) as u32);
        let all = printed(&f, size);
        let bytes = photographed(&all, w, h, turn, night);
        if let Ok(to) = std::env::var("GUTENBERG_PHOTO") { std::fs::write(format!("{to}/{size}.jpg"), &bytes).unwrap(); }
        let t = std::time::Instant::now();
        let photo = photo::read(&bytes).unwrap();
        let read = t.elapsed();
        let how = How { turn: photo.straighten(&How::default()), ..How::default() };
        let t = std::time::Instant::now();
        let traced = photo.trace(&how);
        println!("{size}: read {read:?}, traced {:?}, turned {}", t.elapsed(), how.turn);
        assert!((how.turn - turn).abs() < 0.3, "{} for {turn}", how.turn);
        assert_eq!(traced.shapes.len(), WORDS.len());
        let shapes = sheet::in_order(traced.shapes);
        let k = 1000.0 / size;
        if let Ok(to) = std::env::var("GUTENBERG_PHOTO") { drawn(&shapes, &format!("{to}/{size}-points.png")); }
        for ((c, a), b) in WORDS.chars().zip(&all).zip(&shapes) {
            // In units of the font, one laid on the other.
            let own = Affine::scale_non_uniform(k, -k) * a.clone();
            let got = Affine::scale(k) * b.clone();
            let (p, q) = (own.bounding_box(), got.bounding_box());
            let got = Affine::translate(p.center() - q.center()) * got;
            let (x, y) = (apart(&got, &own), apart(&own, &got));
            let (n, m) = (outline::from_path(&got).iter().map(|c| c.len()).sum::<usize>(), outline::from_path(&own).iter().map(|c| c.len()).sum::<usize>());
            println!("{c}: worst {:.1}, mean {:.2}, {n} points for {m}", x.0.max(y.0), x.1.max(y.1));
            let pixel = k;
            assert!(x.0.max(y.0) < pixel * 5.5 && x.1.max(y.1) < pixel * 0.8, "{c} at {size}: {x:?} {y:?}");
            assert!(n <= m + 10, "{c} at {size}: {n} points for {m}");
        }
    }
}

#[test]
fn a_picture_without_letters_says_so() {
    let blank = photographed(&[Affine::translate((300.0, 300.0)) * BezPath::from_svg("M0 0 H1 V1 Z").unwrap()], 600, 400, 0.0, false);
    // Grain on plain paper is no ink, or at least no letter.
    if let Ok(p) = photo::read(&blank) { assert!(p.trace(&How::default()).shapes.len() < 3); }
    assert!(photo::read(b"not a picture").is_err());
}

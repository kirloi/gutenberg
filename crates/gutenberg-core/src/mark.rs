//! A logotype as artwork: the files other apps and printers take.

use crate::proof;
use kurbo::{Affine, BezPath, Rect, Shape as _};

/// What it covers with an even margin around, as a share of its height.
pub fn frame(p: &BezPath, margin: f64) -> Rect {
    let b = p.bounding_box();
    let m = b.height().min(b.width()) * margin.max(0.0);
    b.inflate(m, m)
}

/// The path the right way up for a picture, from the top left of its frame.
pub fn placed(p: &BezPath, margin: f64) -> (BezPath, f64, f64) {
    let f = frame(p, margin);
    (Affine::new([1.0, 0.0, 0.0, -1.0, -f.x0, f.y1]) * p.clone(), f.width().max(1.0), f.height().max(1.0))
}

pub fn svg(p: &BezPath, margin: f64) -> String {
    let (p, w, h) = placed(p, margin);
    // Two places after the point are a fifth of what any printer can show.
    let mut near = BezPath::new();
    let r = |q: kurbo::Point| kurbo::Point::new((q.x * 100.0).round() / 100.0, (q.y * 100.0).round() / 100.0);
    use kurbo::PathEl::*;
    for e in p.elements() { near.push(match *e { MoveTo(a) => MoveTo(r(a)), LineTo(a) => LineTo(r(a)), QuadTo(a, b) => QuadTo(r(a), r(b)), CurveTo(a, b, c) => CurveTo(r(a), r(b), r(c)), ClosePath => ClosePath }); }
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w:.2}\" height=\"{h:.2}\" viewBox=\"0 0 {w:.2} {h:.2}\"><path d=\"{}\"/></svg>\n", near.to_svg())
}

/// One page as large as the artwork, its longer side as long as an A4 is wide.
pub fn pdf(p: &BezPath, margin: f64) -> Vec<u8> {
    let f = frame(p, margin);
    let k = proof::PAPER.0 / f.width().max(f.height()).max(1.0);
    let s = format!("0 g\n{k:.6} 0 0 {k:.6} {:.3} {:.3} cm\n{}", -f.x0 * k, -f.y0 * k, proof::ink(p));
    proof::file(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".into(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.3} {:.3}] /Resources << >> /Contents 4 0 R >>", f.width() * k, f.height() * k),
        format!("<< /Length {} >>\nstream\n{s}\nendstream", s.len()),
    ])
}

//! Reads letters out of a .sketch file, which is a zip of JSON.
//!
//! A letter is any layer, group or artboard named after it: `A`, `ç`, `period`. The result is in
//! font directions, y up, but still in the size and place it had on the page.

use crate::names;
use kurbo::{Affine, BezPath, Point, Rect, Shape, Vec2};
use linesweeper::{binary_op, BinaryOp, FillRule};
use serde_json::Value;
use std::io::{Cursor, Read};

#[derive(Clone, Debug)]
pub struct Drawing {
    pub ch: char,
    pub path: BezPath,
    /// The artboard it is in, top left first: letters with one each are lined up by their artboards.
    pub board: Option<Rect>,
}

#[derive(Clone, Debug, Default)]
pub struct Drawings {
    pub letters: Vec<Drawing>,
    /// Shapes that no name says the letter of, in reading order. Whoever drew them has to say.
    pub loose: Vec<BezPath>,
    /// In words, for whoever drew it.
    pub notes: Vec<String>,
}

const LIMIT: u64 = 200 << 20;

pub fn read(bytes: &[u8]) -> Result<Drawings, String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| "This isn’t a Sketch file.".to_string())?;
    let mut pages: Vec<String> = zip.file_names().flatten().map(|n| n.to_string()).filter(|n| n.starts_with("pages/") && n.ends_with(".json")).collect();
    if pages.is_empty() { return Err("There are no pages in this Sketch file. Files older than Sketch 43 can’t be read.".into()); }
    pages.sort();
    let mut all = Drawings::default();
    for name in pages {
        let mut text = String::new();
        zip.by_name(&name).map_err(|e| e.to_string())?.take(LIMIT).read_to_string(&mut text).map_err(|_| "This Sketch file is damaged.".to_string())?;
        let page: Value = serde_json::from_str(&text).map_err(|_| "This Sketch file is damaged.".to_string())?;
        for layer in list(&page, "layers") { visit(layer, Affine::IDENTITY, None, &mut all, 0); }
    }
    let mut seen = std::collections::HashSet::new();
    let mut twice = vec![];
    all.letters.retain(|d| seen.insert(d.ch) || { twice.push(d.ch); false });
    if !twice.is_empty() { all.notes.push(format!("Drawn more than once, so only the first is used: {}.", join(&twice))); }
    if all.letters.is_empty() { all.notes.push("No layer is named after a letter. Name each one A, B, C…".into()); }
    Ok(all)
}

pub fn join(chars: &[char]) -> String { chars.iter().map(char::to_string).collect::<Vec<_>>().join(" ") }

fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] { v[key].as_array().map(Vec::as_slice).unwrap_or(&[]) }
fn num(v: &Value) -> f64 { v.as_f64().filter(|n| n.is_finite()).unwrap_or(0.0) }
fn class(v: &Value) -> &str { v["_class"].as_str().unwrap_or("") }

fn place(layer: &Value) -> Affine {
    let f = &layer["frame"];
    let (x, y, w, h) = (num(&f["x"]), num(&f["y"]), num(&f["width"]), num(&f["height"]));
    let flag = |k: &str| if layer[k].as_bool() == Some(true) { -1.0 } else { 1.0 };
    let middle = Vec2::new(w / 2.0, h / 2.0);
    // Sketch turns anticlockwise on a page whose y goes down.
    Affine::translate(Vec2::new(x, y) + middle)
        * Affine::rotate(-num(&layer["rotation"]).to_radians())
        * Affine::scale_non_uniform(flag("isFlippedHorizontal"), flag("isFlippedVertical"))
        * Affine::translate(-middle)
}

fn visit(layer: &Value, to_page: Affine, board: Option<Rect>, all: &mut Drawings, depth: usize) {
    if layer["isVisible"].as_bool() == Some(false) || depth > 60 { return; }
    let here = to_page * place(layer);
    let kind = class(layer);
    // Newer files call a frame a group with a behaviour of its own.
    let is_board = matches!(kind, "artboard" | "symbolMaster" | "frame" | "graphic") || layer["groupBehavior"].as_i64().unwrap_or(0) > 0;
    let board = if is_board {
        let f = &layer["frame"];
        Some(here.transform_rect_bbox(Rect::new(0.0, 0.0, num(&f["width"]), num(&f["height"]))))
    } else { board };
    let name = layer["name"].as_str().unwrap_or("").trim();
    if let Some(ch) = names::to_char(name) {
        let mut notes = vec![];
        let path = ink(layer, to_page, &mut notes, depth);
        for n in notes { all.notes.push(format!("{ch}: {n}")); }
        if path.elements().is_empty() {
            all.notes.push(format!("{ch}: nothing to use. Convert text and borders to outlines first."));
        } else {
            all.letters.push(Drawing { ch, path: Affine::FLIP_Y * path, board });
        }
        return;
    }
    for child in list(layer, "layers") { visit(child, here, board, all, depth + 1); }
}

/// Everything filled in a layer, as one path.
fn ink(layer: &Value, to_page: Affine, notes: &mut Vec<String>, depth: usize) -> BezPath {
    let none = BezPath::new();
    if layer["isVisible"].as_bool() == Some(false) || depth > 60 { return none; }
    let here = to_page * place(layer);
    match class(layer) {
        "text" => { notes.push("text is skipped. Convert it to outlines.".into()); none }
        "symbolInstance" => { notes.push("a symbol is skipped. Detach it first.".into()); none }
        "bitmap" => { notes.push("a picture is skipped.".into()); none }
        "shapeGroup" => {
            let mut sum = BezPath::new();
            for child in list(layer, "layers") {
                if child["isVisible"].as_bool() == Some(false) { continue; }
                let next = ink(child, here, notes, depth + 1);
                if next.elements().is_empty() { continue; }
                let op = child["booleanOperation"].as_i64().unwrap_or(-1);
                sum = if sum.elements().is_empty() { next } else { combine(&sum, &next, op, notes) };
            }
            border(layer, notes);
            sum
        }
        "shapePath" | "rectangle" | "oval" | "triangle" | "polygon" | "star" => { border(layer, notes); shape(layer, here) }
        _ => {
            let mut sum = BezPath::new();
            for child in list(layer, "layers") {
                let next = ink(child, here, notes, depth + 1);
                if next.elements().is_empty() { continue; }
                sum = if sum.elements().is_empty() { next } else { combine(&sum, &next, 0, notes) };
            }
            sum
        }
    }
}

fn border(layer: &Value, notes: &mut Vec<String>) {
    let on = |k: &str| list(&layer["style"], k).iter().any(|b| b["isEnabled"].as_bool() == Some(true));
    if on("borders") && !on("fills") { notes.push("it is a line with a border. Use Layer, Convert to Outlines, so its thickness counts.".into()); }
}

/// Sketch's own numbers: -1 none (holes by overlapping), 0 union, 1 subtract, 2 intersect, 3 difference.
pub(crate) fn combine(a: &BezPath, b: &BezPath, op: i64, notes: &mut Vec<String>) -> BezPath {
    let both = || { let mut s = a.clone(); s.extend(b.elements().iter().copied()); s };
    let (ra, rb) = (a.bounding_box(), b.bounding_box());
    let apart = ra.x1 < rb.x0 || rb.x1 < ra.x0 || ra.y1 < rb.y0 || rb.y1 < ra.y0;
    if apart { return match op { 1 => a.clone(), 2 => BezPath::new(), _ => both() }; }
    let op = match op { 0 => BinaryOp::Union, 1 => BinaryOp::Difference, 2 => BinaryOp::Intersection, _ => BinaryOp::Xor };
    match cross(a, b, FillRule::EvenOdd, op) {
        Some(c) => c,
        None => { notes.push("two shapes couldn’t be combined. Flatten them in Sketch.".into()); both() }
    }
}

/// What a path covers, without the lines inside it where it lies over itself.
pub(crate) fn whole(path: &BezPath) -> BezPath {
    cross(path, &BezPath::new(), FillRule::NonZero, BinaryOp::Union).unwrap_or_else(|| path.clone())
}

/// Linesweeper gives up on some shapes, now and then with a panic, which would take the app and everything not
/// saved with it. It goes through them from top to bottom, and trips over edges that nearly run along: so then on
/// a clean grid, and after that turned, it works.
fn cross(a: &BezPath, b: &BezPath, rule: FillRule, op: BinaryOp) -> Option<BezPath> {
    [(0.0, 0.0, false), (0.0, 0.0, true), (0.37, 0.0, true), (1.13, 0.011, true)].into_iter().find_map(|(turn, off, clean)| {
        let to = Affine::rotate(turn);
        let (a, b) = if !clean { (a.clone(), b.clone()) } else { (to * on_grid(a), to * Affine::translate((off, off * 0.7)) * on_grid(b)) };
        let c = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| binary_op(&a, &b, rule, op).ok())).ok()??;
        let c = c.contours().fold(BezPath::new(), |mut s, c| { s.extend(c.path.elements().iter().copied()); s });
        Some(if turn == 0.0 { c } else { on_grid(&(to.inverse() * c)) })
    })
}

/// Points on whole 512ths of a unit, which is finer than anyone sees and leaves no line that is almost level.
pub(crate) fn on_grid(p: &BezPath) -> BezPath {
    let r = |q: Point| Point::new((q.x * 512.0).round() / 512.0, (q.y * 512.0).round() / 512.0);
    p.elements().iter().map(|e| match *e {
        kurbo::PathEl::MoveTo(a) => kurbo::PathEl::MoveTo(r(a)), kurbo::PathEl::LineTo(a) => kurbo::PathEl::LineTo(r(a)), kurbo::PathEl::QuadTo(a, b) => kurbo::PathEl::QuadTo(r(a), r(b)),
        kurbo::PathEl::CurveTo(a, b, c) => kurbo::PathEl::CurveTo(r(a), r(b), r(c)), kurbo::PathEl::ClosePath => kurbo::PathEl::ClosePath,
    }).collect()
}

/// "{0.5, 1}"
fn pair(v: &Value) -> Option<Point> {
    let s = v.as_str()?.trim_matches(|c| c == '{' || c == '}');
    let (x, y) = s.split_once(',')?;
    let p = Point::new(x.trim().parse().ok()?, y.trim().parse().ok()?);
    p.is_finite().then_some(p)
}

fn shape(layer: &Value, here: Affine) -> BezPath {
    let f = &layer["frame"];
    let size = Affine::scale_non_uniform(num(&f["width"]), num(&f["height"]));
    struct P { p: Point, from: Option<Point>, to: Option<Point>, radius: f64 }
    let fixed = num(&layer["fixedRadius"]);
    let points: Vec<P> = list(layer, "points").iter().filter_map(|v| {
        let get = |k: &str, has: &str| (v[has].as_bool() == Some(true)).then(|| pair(&v[k]).map(|p| size * p)).flatten();
        Some(P { p: size * pair(&v["point"])?, from: get("curveFrom", "hasCurveFrom"), to: get("curveTo", "hasCurveTo"),
                 radius: num(&v["cornerRadius"]).max(fixed) })
    }).collect();
    let n = points.len();
    let mut path = BezPath::new();
    if n < 2 { return path; }
    // Where each corner starts and ends once rounded.
    let corner = |i: usize| -> Option<(Point, Point, Point, Point)> {
        let (a, b, c) = (&points[(i + n - 1) % n], &points[i], &points[(i + 1) % n]);
        if b.radius <= 0.0 || b.from.is_some() || b.to.is_some() || a.from.is_some() || c.to.is_some() || n < 3 { return None; }
        let (u, v) = (a.p - b.p, c.p - b.p);
        let (lu, lv) = (u.hypot(), v.hypot());
        if lu < 1e-6 || lv < 1e-6 { return None; }
        let angle = (u.dot(v) / (lu * lv)).clamp(-1.0, 1.0).acos();
        if !(0.02..std::f64::consts::PI - 0.02).contains(&angle) { return None; }
        let cut = (b.radius / (angle / 2.0).tan()).min(lu / 2.0).min(lv / 2.0);
        let radius = cut * (angle / 2.0).tan();
        let k = 4.0 / 3.0 * ((std::f64::consts::PI - angle) / 4.0).tan() * radius;
        let (u, v) = (u / lu, v / lv);
        Some((b.p + u * cut, b.p + u * (cut - k), b.p + v * (cut - k), b.p + v * cut))
    };
    let corners: Vec<_> = (0..n).map(corner).collect();
    path.move_to(corners[0].map_or(points[0].p, |c| c.3));
    for i in 1..=n {
        let (a, b) = (&points[i - 1], &points[i % n]);
        let end = corners[i % n].map_or(b.p, |c| c.0);
        if a.from.is_none() && b.to.is_none() { path.line_to(end); } else { path.curve_to(a.from.unwrap_or(a.p), b.to.unwrap_or(b.p), end); }
        if let Some(c) = corners[i % n] { path.curve_to(c.1, c.2, c.3); }
    }
    path.close_path();
    here * path
}

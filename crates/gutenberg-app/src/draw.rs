//! Letters on screen. Drawn as a mask at the screen's own resolution and kept while nothing changes.

use gutenberg_core::kurbo::{Affine, BezPath, Cap, Join, ParamCurve, PathEl, PathSeg, Stroke, StrokeOpts};
use egui::{Color32, ColorImage, Id, Painter, Pos2, Rect, TextureHandle, TextureOptions, Vec2};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
struct Kept(Arc<Mutex<HashMap<u64, (TextureHandle, u64)>>>);

/// Fills `path`, already in screen points from the top left of `area`.
pub fn fill(painter: &Painter, area: Rect, path: &BezPath, colour: Color32) {
    if !painter.clip_rect().intersects(area) || path.elements().is_empty() { return; }
    let ctx = painter.ctx().clone();
    let scale = ctx.pixels_per_point();
    let (w, h) = ((area.width() * scale).round() as u32, (area.height() * scale).round() as u32);
    if w == 0 || h == 0 || w > 4096 || h > 4096 { return; }
    let mut hash = std::hash::DefaultHasher::new();
    (w, h).hash(&mut hash);
    for e in path.elements() {
        std::mem::discriminant(e).hash(&mut hash);
        let mut put = |p: gutenberg_core::kurbo::Point| ((p.x * 64.0) as i64, (p.y * 64.0) as i64).hash(&mut hash);
        match *e { PathEl::MoveTo(p) | PathEl::LineTo(p) => put(p), PathEl::QuadTo(a, p) => { put(a); put(p) } PathEl::CurveTo(a, b, p) => { put(a); put(b); put(p) } PathEl::ClosePath => {} }
    }
    let key = hash.finish();
    let now = ctx.cumulative_frame_nr();
    let kept: Kept = ctx.data_mut(|d| d.get_temp_mut_or_default::<Kept>(Id::NULL).clone());
    let mut kept = kept.0.lock().unwrap();
    if !kept.contains_key(&key) {
        if kept.len() > 400 { kept.retain(|_, (_, seen)| now - *seen < 30); }
        let Some(image) = mask(path, scale, w, h) else { return };
        kept.insert(key, (ctx.load_texture("letter", image, TextureOptions::LINEAR), now));
    }
    let entry = kept.get_mut(&key).unwrap();
    entry.1 = now;
    painter.image(entry.0.id(), area, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), colour);
}

fn mask(path: &BezPath, scale: f32, w: u32, h: u32) -> Option<ColorImage> {
    let mut b = tiny_skia::PathBuilder::new();
    let f = |v: f64| v as f32 * scale;
    for e in path.elements() {
        match *e {
            PathEl::MoveTo(p) => b.move_to(f(p.x), f(p.y)),
            PathEl::LineTo(p) => b.line_to(f(p.x), f(p.y)),
            PathEl::QuadTo(a, p) => b.quad_to(f(a.x), f(a.y), f(p.x), f(p.y)),
            PathEl::CurveTo(a, c, p) => b.cubic_to(f(a.x), f(a.y), f(c.x), f(c.y), f(p.x), f(p.y)),
            PathEl::ClosePath => b.close(),
        }
    }
    let mut m = tiny_skia::Mask::new(w, h)?;
    m.fill_path(&b.finish()?, tiny_skia::FillRule::Winding, true, tiny_skia::Transform::identity());
    let pixels = m.data().iter().map(|&a| Color32::from_rgba_premultiplied(a, a, a, a)).collect();
    Some(ColorImage::new([w as usize, h as usize], pixels))
}

/// From font units to points: `size` points per em, `origin` being the start of the baseline.
pub fn to_screen(origin: Vec2, size: f32) -> Affine {
    let k = size as f64 / gutenberg_core::family::UPM;
    Affine::new([k, 0.0, 0.0, -k, origin.x as f64, origin.y as f64])
}

/// The app's own symbols, on a 24 by 24 grid, drawn as lines.
#[derive(Clone, Copy, PartialEq)]
pub enum Icon { Letters, Weight, Export, Folder, Undo, Redo, Save, Points, Kern, Arrow, Box, Oval, Triangle, Pill, Eye, Hidden, Cut, Cross, Guide, Serif, Trap, Blocks, Pen, Hand, Measure, Plus, Minus, Fit, Settings, Left, Right, Smooth, Curve, AddPoint, LosePoint, FlipAcross, FlipDown, Search, Close, Page, Check, New, Join, Except, AlignLeft, AlignCentre, AlignRight, AlignTop, AlignMiddle, AlignBottom, SpaceAcross, SpaceDown }

impl Icon {
    #[cfg(test)]
    pub const ALL: [Icon; 52] = [Icon::Letters, Icon::Weight, Icon::Export, Icon::Folder, Icon::Undo, Icon::Redo, Icon::Save, Icon::Points, Icon::Kern, Icon::Arrow, Icon::Box, Icon::Oval, Icon::Triangle, Icon::Pill, Icon::Eye, Icon::Hidden, Icon::Cut, Icon::Cross, Icon::Guide, Icon::Serif, Icon::Trap, Icon::Blocks, Icon::Pen, Icon::Hand, Icon::Measure, Icon::Plus, Icon::Minus, Icon::Fit, Icon::Settings, Icon::Left, Icon::Right, Icon::Smooth, Icon::Curve, Icon::AddPoint, Icon::LosePoint, Icon::FlipAcross, Icon::FlipDown, Icon::Search, Icon::Close, Icon::Page, Icon::Check, Icon::New, Icon::Join, Icon::Except, Icon::AlignLeft, Icon::AlignCentre, Icon::AlignRight, Icon::AlignTop, Icon::AlignMiddle, Icon::AlignBottom, Icon::SpaceAcross, Icon::SpaceDown];

    /// How round its corners are. Points of arrows and letters stay points, with only the line's own round end.
    fn round(self) -> f64 {
        match self {
            Icon::Kern | Icon::Export | Icon::Save | Icon::Undo | Icon::Redo | Icon::Left | Icon::Right | Icon::Check | Icon::Close | Icon::Plus | Icon::Minus => 0.0,
            Icon::Arrow | Icon::Serif | Icon::Trap | Icon::Points | Icon::AddPoint | Icon::LosePoint | Icon::FlipAcross | Icon::FlipDown | Icon::Pen => 1.6,
            Icon::AlignLeft | Icon::AlignCentre | Icon::AlignRight | Icon::AlignTop | Icon::AlignMiddle | Icon::AlignBottom | Icon::SpaceAcross | Icon::SpaceDown => 1.6,
            _ => 2.4,
        }
    }

    fn path(self) -> &'static str {
        match self {
            Icon::Letters => "M4 4 H10 V10 H4 Z M14 4 H20 V10 H14 Z M4 14 H10 V20 H4 Z M14 14 H20 V20 H14 Z",
            Icon::Weight => "M4.5 20 L7 9.5 H17 L19.5 20 Z M9 9.5 A3.2 3.2 0 1 1 15 9.5",
            Icon::Export => "M12 15 V4 M7.5 8.5 L12 4 L16.5 8.5 M4 14.5 V17.4 Q4 20 6.6 20 H17.4 Q20 20 20 17.4 V14.5",
            Icon::Folder => "M3 5 H9.5 L12 8 H21 V19.5 H3 Z",
            Icon::Undo => "M8.5 5 L4 9.5 L8.5 14 M4 9.5 H15 A5 5 0 0 1 15 19.5 H9",
            Icon::Redo => "M15.5 5 L20 9.5 L15.5 14 M20 9.5 H9 A5 5 0 0 0 9 19.5 H15",
            Icon::Save => "M12 4 V15 M7.5 10.5 L12 15 L16.5 10.5 M4 14.5 V17.4 Q4 20 6.6 20 H17.4 Q20 20 20 17.4 V14.5",
            Icon::Kern => "M3 6 L7 18 L11 6 M13 18 L17 6 L21 18 M14.6 14 H19.4",
            Icon::Arrow => "M4.5 4.5 L19.5 10 L13 13 L10 19.5 Z",
            Icon::Box => "M4 4.5 H20 V19.5 H4 Z",
            Icon::Oval => "M3.5 12 A8.5 8.5 0 1 0 20.5 12 A8.5 8.5 0 1 0 3.5 12",
            Icon::Triangle => "M12 3.5 L21 19.5 H3 Z",
            Icon::Pill => "M8.5 6.5 H15.5 A5.5 5.5 0 0 1 15.5 17.5 H8.5 A5.5 5.5 0 0 1 8.5 6.5",
            Icon::Eye => "M2.5 12 C6 5.5 18 5.5 21.5 12 C18 18.5 6 18.5 2.5 12 Z M9.3 12 A2.7 2.7 0 1 0 14.7 12 A2.7 2.7 0 1 0 9.3 12",
            Icon::Hidden => "M2.5 10 C6 16.5 18 16.5 21.5 10 M6 14 L4 17 M12 15 V18.5 M18 14 L20 17",
            Icon::Cut => "M4 4 H15 V9 H9 V15 H4 Z M9 9 H20 V20 H9 V15",
            Icon::Cross => "M9 9 H15 V15 H9 Z M4 12.5 V4 H12.5 M20 11.5 V20 H11.5",
            Icon::Join => "M4 4 H15 V9 H20 V20 H9 V15 H4 Z",
            Icon::Except => "M4 4 H15 V15 H4 Z M9 9 H20 V20 H9 Z",
            Icon::AlignLeft => "M4 3 V21 M8 5.5 H20 V10 H8 Z M8 14 H15 V18.5 H8 Z",
            Icon::AlignCentre => "M12 3 V5.5 M12 10 V14 M12 18.5 V21 M4 5.5 H20 V10 H4 Z M7.5 14 H16.5 V18.5 H7.5 Z",
            Icon::AlignRight => "M20 3 V21 M4 5.5 H16 V10 H4 Z M9 14 H16 V18.5 H9 Z",
            Icon::AlignTop => "M3 4 H21 M5.5 8 V20 H10 V8 Z M14 8 V15 H18.5 V8 Z",
            Icon::AlignMiddle => "M3 12 H5.5 M10 12 H14 M18.5 12 H21 M5.5 4 V20 H10 V4 Z M14 7.5 V16.5 H18.5 V7.5 Z",
            Icon::AlignBottom => "M3 20 H21 M5.5 4 V16 H10 V4 Z M14 9 V16 H18.5 V9 Z",
            Icon::SpaceAcross => "M4 4 V20 M20 4 V20 M9.5 7.5 H14.5 V16.5 H9.5 Z",
            Icon::SpaceDown => "M4 4 H20 M4 20 H20 M7.5 9.5 V14.5 H16.5 V9.5 Z",
            Icon::Guide => "M4 4 H8 M12 4 H16 M20 4 V8 M20 12 V16 M20 20 H16 M12 20 H8 M4 20 V16 M4 12 V8",
            Icon::Serif => "M5 4 H19 V7 H14 V17 H19 V20 H5 V17 H10 V7 H5 Z",
            Icon::Trap => "M3.5 20 V4 H8.5 V12 L11 12 C11 8 12.5 5 15.5 5 C19 5 20.5 7.5 20.5 11 V20 H15.5 V12.5 C15.5 9.5 13 10.5 12.5 13 L11.5 16 H8.5 V20 Z",
            Icon::Blocks => "M4 4 H20 V20 H14 V12 H10 V20 H4 Z",
            Icon::Pen => "M12 3 L18 12.5 L15 17.5 H9 L6 12.5 Z M12 3.5 V10.6 M10.4 12.2 A1.6 1.6 0 1 0 13.6 12.2 A1.6 1.6 0 1 0 10.4 12.2 M8.5 21 H15.5",
            Icon::Hand => "M8 12.5 V6.5 A1.4 1.4 0 0 1 10.8 6.5 V11 M10.8 10.5 V4.9 A1.4 1.4 0 0 1 13.6 4.9 V11 M13.6 10.5 V6.2 A1.4 1.4 0 0 1 16.4 6.2 V11.5 M16.4 11 V8.6 A1.4 1.4 0 0 1 19.2 8.6 V14 C19.2 18 17 20.5 13.5 20.5 C10.5 20.5 9.2 19 7.8 16.8 L5 12.8 C4.2 11.4 6 10.2 7 11.4 L8 12.5",
            Icon::Measure => "M2.8 15.8 L15.8 2.8 L21.2 8.2 L8.2 21.2 Z M7 11.6 L9.2 13.8 M10 8.6 L12.8 11.4 M13 5.6 L15.2 7.8",
            Icon::Plus => "M12 5 V19 M5 12 H19",
            Icon::Minus => "M5 12 H19",
            Icon::Fit => "M4 9 V4 H9 M15 4 H20 V9 M20 15 V20 H15 M9 20 H4 V15",
            Icon::Settings => "M3.5 7 H12 M17 7 H20.5 M12 7 A2.5 2.5 0 1 0 17 7 A2.5 2.5 0 1 0 12 7 M3.5 17 H7 M12 17 H20.5 M7 17 A2.5 2.5 0 1 0 12 17 A2.5 2.5 0 1 0 7 17",
            Icon::Left => "M14.5 5.5 L8 12 L14.5 18.5",
            Icon::Right => "M9.5 5.5 L16 12 L9.5 18.5",
            Icon::Smooth => "M3 18 C5 10 8 7 12 7 C16 7 19 10 21 18 M9.8 7 A2.2 2.2 0 1 0 14.2 7 A2.2 2.2 0 1 0 9.8 7",
            Icon::Curve => "M4.5 19.5 C4.5 10 10 4.5 19.5 4.5 M2.8 19.5 A1.7 1.7 0 1 0 6.2 19.5 A1.7 1.7 0 1 0 2.8 19.5 M17.8 4.5 A1.7 1.7 0 1 0 21.2 4.5 A1.7 1.7 0 1 0 17.8 4.5",
            Icon::AddPoint => "M3 17 H9 M15 17 H21 M9.5 14.5 H14.5 V19.5 H9.5 Z M12 4 V11 M8.5 7.5 H15.5",
            Icon::LosePoint => "M3 17 H9 M15 17 H21 M9.5 14.5 H14.5 V19.5 H9.5 Z M8.5 7.5 H15.5",
            Icon::FlipAcross => "M12 3 V21 M9 7 V17 H3 Z M15 7 V17 H21 Z",
            Icon::FlipDown => "M3 12 H21 M7 9 H17 V3 Z M7 15 H17 V21 Z",
            Icon::Search => "M4.5 10.5 A6 6 0 1 0 16.5 10.5 A6 6 0 1 0 4.5 10.5 M15 15 L20 20",
            Icon::Close => "M6 6 L18 18 M18 6 L6 18",
            Icon::Page => "M5.5 3 H14 L19 8 V21 H5.5 Z M14 3.5 V8 H18.5",
            Icon::Check => "M5 12.5 L10 17.5 L19 7",
            Icon::New => "M5.5 3 H14 L19 8 V21 H5.5 Z M12.2 10.5 V17 M9 13.75 H15.4",
            Icon::Points => "M5 17 C6 9 9.5 6 17 6 M2.5 16.5 H7 V21 H2.5 Z M17 3.5 H21.5 V8 H17 Z",
        }
    }
}

/// Corners between lines, made round. The symbols are written with sharp ones, so they all get the same.
fn soften(path: &BezPath, most: f64) -> BezPath {
    let mut out = BezPath::new();
    for sub in path.subpaths() {
        let closed = matches!(sub.last(), Some(PathEl::ClosePath));
        let segs: Vec<PathSeg> = gutenberg_core::kurbo::segments(sub.iter().copied()).filter(|s| s.start().distance(s.end()) > 1e-6).collect();
        let n = segs.len();
        // How much of each line goes to the corner at its end.
        let corner = |i: usize| match (segs[i], segs[(i + 1) % n]) {
            (PathSeg::Line(a), PathSeg::Line(b)) if closed || i + 1 < n => most.min(a.p0.distance(a.p1) * 0.45).min(b.p0.distance(b.p1) * 0.45),
            _ => 0.0,
        };
        let along = |s: &PathSeg, d: f64| s.start().lerp(s.end(), d / s.start().distance(s.end()));
        for (i, s) in segs.iter().enumerate() {
            let before = corner((i + n - 1) % n);
            if i == 0 { out.move_to(if before > 0.0 { along(s, before) } else { s.start() }); }
            let d = corner(i);
            if d == 0.0 { out.push(s.as_path_el()); continue; }
            out.line_to(along(s, s.start().distance(s.end()) - d));
            out.quad_to(s.end(), along(&segs[(i + 1) % n], d));
        }
        if closed { out.close_path(); }
    }
    out
}

pub fn icon(painter: &Painter, centre: Pos2, size: f32, icon: Icon, colour: Color32) {
    // On whole pixels, or the lines would be grey on both sides.
    let snap = |v: f32| (v * painter.ctx().pixels_per_point()).round() / painter.ctx().pixels_per_point();
    let side = size.ceil() + 2.0;
    let area = Rect::from_min_size(Pos2::new(snap(centre.x - side / 2.0), snap(centre.y - side / 2.0)), Vec2::splat(side));
    let k = size as f64 / 24.0;
    let path = soften(&BezPath::from_svg(icon.path()).expect("checked by a test"), icon.round());
    let pen = Stroke::new((1.75 * k).max(1.3)).with_caps(Cap::Round).with_join(Join::Round);
    let path = Affine::translate((side as f64 / 2.0, side as f64 / 2.0)) * Affine::scale(k) * Affine::translate((-12.0, -12.0)) * path;
    fill(painter, area, &gutenberg_core::kurbo::stroke(path, &pen, &StrokeOpts::default(), 0.02), colour);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_icon_can_be_read() {
        for i in Icon::ALL {
            assert!(!BezPath::from_svg(i.path()).unwrap().elements().is_empty());
        }
    }
}

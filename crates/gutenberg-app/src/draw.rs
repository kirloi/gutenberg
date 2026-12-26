//! Letters on screen. Drawn as a mask at the screen's own resolution and kept while nothing changes.

use gutenberg_core::kurbo::{Affine, BezPath, PathEl};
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
pub enum Icon { Letters, Weight, Export, Sun, Folder, Undo, Redo, Save, Points, Kern, Arrow, Box, Oval, Eye, Hidden, Cut, Cross, Guide, Serif, Trap, Blocks }

impl Icon {
    fn path(self) -> &'static str {
        match self {
            Icon::Letters => "M4 4 H10 V10 H4 Z M14 4 H20 V10 H14 Z M4 14 H10 V20 H4 Z M14 14 H20 V20 H14 Z",
            Icon::Weight => "M5 20 L7 9 H17 L19 20 Z M9 9 A3 3 0 1 1 15 9",
            Icon::Export => "M12 15 V4 M8 8 L12 4 L16 8 M7 11 H5 V20 H19 V11 H17",
            Icon::Sun => "M8 12 A4 4 0 1 0 16 12 A4 4 0 1 0 8 12 M12 2.5 V5 M12 19 V21.5 M2.5 12 H5 M19 12 H21.5 M5.3 5.3 L7 7 M17 17 L18.7 18.7 M18.7 5.3 L17 7 M7 17 L5.3 18.7",
            Icon::Folder => "M3 6 H9.5 L11.5 8.5 H21 V19 H3 Z",
            Icon::Undo => "M8.5 5 L4 9.5 L8.5 14 M4 9.5 H15 A5 5 0 0 1 15 19.5 H9",
            Icon::Redo => "M15.5 5 L20 9.5 L15.5 14 M20 9.5 H9 A5 5 0 0 0 9 19.5 H15",
            Icon::Save => "M12 4 V15 M8 11 L12 15 L16 11 M5 16 V20 H19 V16",
            Icon::Kern => "M3 6 L7 18 L11 6 M13 18 L17 6 L21 18 M14.4 14 H19.6",
            Icon::Arrow => "M6 3.5 L18.5 12 L12.6 13.2 L9.6 19 Z",
            Icon::Box => "M4.5 5.5 H19.5 V18.5 H4.5 Z",
            Icon::Oval => "M4 12 A8 8 0 1 0 20 12 A8 8 0 1 0 4 12",
            Icon::Eye => "M2.5 12 C6 5.5 18 5.5 21.5 12 C18 18.5 6 18.5 2.5 12 Z M9.3 12 A2.7 2.7 0 1 0 14.7 12 A2.7 2.7 0 1 0 9.3 12",
            Icon::Hidden => "M2.5 10 C6 16.5 18 16.5 21.5 10 M6 14 L4 17 M12 15 V18.5 M18 14 L20 17",
            Icon::Cut => "M4 4 H15 V9 H9 V15 H4 Z M9 9 H20 V20 H9 V15",
            Icon::Cross => "M4 4 H15 V9 M4 4 V15 H9 M9 9 H15 V15 H9 Z M15 9 H20 V20 H9 V15",
            Icon::Guide => "M4 4 H8 M12 4 H16 M20 4 V8 M20 12 V16 M20 20 H16 M12 20 H8 M4 20 V16 M4 12 V8",
            Icon::Serif => "M5 4 H19 V7 H14 V17 H19 V20 H5 V17 H10 V7 H5 Z",
            Icon::Trap => "M4 20 V4 H10 V12 H12.5 V6 C18 4 20 7 20 11 V20",
            Icon::Blocks => "M4 4 H20 V20 H4 Z M11.3 20 V13 M12.7 20 V13 M11.3 13 H12.7",
            Icon::Points => "M4 18 C6 8 12 6 18 6 M2.5 16.5 H5.5 V19.5 H2.5 Z M16.5 4.5 H19.5 V7.5 H16.5 Z",
        }
    }
}

pub fn icon(painter: &Painter, centre: Pos2, size: f32, icon: Icon, colour: Color32) {
    let k = size / 24.0;
    let path = BezPath::from_svg(icon.path()).expect("checked by a test");
    let mut line: Vec<Pos2> = vec![];
    let stroke = egui::Stroke::new((1.6 * k).max(1.2), colour);
    let flush = |line: &mut Vec<Pos2>| if line.len() > 1 { painter.add(egui::Shape::line(std::mem::take(line), stroke)); } else { line.clear(); };
    gutenberg_core::kurbo::flatten(path.elements().iter().copied(), 0.05, |e| {
        let at = |p: gutenberg_core::kurbo::Point| centre + egui::vec2(p.x as f32 - 12.0, p.y as f32 - 12.0) * k;
        match e {
            PathEl::MoveTo(p) => { flush(&mut line); line.push(at(p)); }
            PathEl::LineTo(p) => line.push(at(p)),
            PathEl::ClosePath => { if let Some(&f) = line.first() { line.push(f); } }
            _ => {}
        }
    });
    flush(&mut line);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_icon_can_be_read() {
        for i in [Icon::Letters, Icon::Weight, Icon::Export, Icon::Sun, Icon::Folder, Icon::Undo, Icon::Redo, Icon::Save, Icon::Points, Icon::Kern, Icon::Arrow, Icon::Box, Icon::Oval, Icon::Eye, Icon::Hidden, Icon::Cut, Icon::Cross, Icon::Guide, Icon::Serif, Icon::Trap, Icon::Blocks] {
            assert!(!BezPath::from_svg(i.path()).unwrap().elements().is_empty());
        }
    }
}

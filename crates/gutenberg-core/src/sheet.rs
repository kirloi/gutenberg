//! Reads letters out of an SVG or a PDF. In an SVG the shapes can carry their letters' names;
//! in a PDF names are lost, so there the shapes come out in reading order for a person to name.

use crate::names;
use crate::outline::{self, Contour};
use crate::sketch::{combine, join, Drawing, Drawings};
use hayro_interpret::font::GlyphRun;
use hayro_interpret::hayro_syntax::{object::dict::Dict, Pdf};
use hayro_interpret::{
    interpret_page, BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, FillRule, Image, ImageDrawProps, InterpreterCache, InterpreterSettings, SoftMask, TransformExt,
};
use kurbo::{Affine, BezPath, Rect, Shape};
use linesweeper::{binary_op, BinaryOp};
use usvg::tiny_skia_path::PathSegment;

pub fn read_svg(bytes: &[u8]) -> Result<Drawings, String> {
    let tree = usvg::Tree::from_data(bytes, &usvg::Options::default(), &Default::default()).map_err(|_| "This isn’t an SVG file, or it is damaged.".to_string())?;
    let mut all = Drawings::default();
    let mut loose = vec![];
    let mut lines = false;
    svg_group(tree.root(), &mut all, &mut loose, &mut lines);
    if lines { all.notes.push("Lines with only a border are skipped. Convert them to outlines, so their thickness counts.".into()); }
    if bytes.windows(5).any(|w| w == b"<text") { all.notes.push("Text is skipped. Convert it to outlines.".into()); }
    let mut seen = std::collections::HashSet::new();
    let mut twice = vec![];
    all.letters.retain(|d| seen.insert(d.ch) || { twice.push(d.ch); false });
    if !twice.is_empty() { all.notes.push(format!("Drawn more than once, so only the first is used: {}.", join(&twice))); }
    finish(all, loose, "SVG")
}

fn svg_group(g: &usvg::Group, all: &mut Drawings, loose: &mut Vec<BezPath>, lines: &mut bool) {
    for node in g.children() {
        let named = names::to_char(node.id());
        match node {
            usvg::Node::Group(g) => match named {
                Some(ch) => {
                    let mut own = vec![];
                    svg_group(g, &mut Drawings::default(), &mut own, lines);
                    let path = own.into_iter().reduce(|a, b| combine(&a, &b, 0, &mut all.notes));
                    if let Some(path) = path { all.letters.push(Drawing { ch, path, board: None }); }
                }
                None => svg_group(g, all, loose, lines),
            },
            usvg::Node::Path(p) => {
                let Some(fill) = p.fill().filter(|_| p.is_visible()) else { *lines |= p.stroke().is_some() && p.is_visible(); continue };
                let t = p.abs_transform();
                let to = Affine::FLIP_Y * Affine::new([t.sx, t.ky, t.kx, t.sy, t.tx, t.ty].map(f64::from));
                let mut path = BezPath::new();
                let at = |p: usvg::tiny_skia_path::Point| kurbo::Point::new(p.x.into(), p.y.into());
                for s in p.data().segments() {
                    match s {
                        PathSegment::MoveTo(p) => path.move_to(at(p)),
                        PathSegment::LineTo(p) => path.line_to(at(p)),
                        PathSegment::QuadTo(a, p) => path.quad_to(at(a), at(p)),
                        PathSegment::CubicTo(a, b, p) => path.curve_to(at(a), at(b), at(p)),
                        PathSegment::Close => path.close_path(),
                    }
                }
                let path = solid(to * path, fill.rule() == usvg::FillRule::NonZero);
                match named { Some(ch) => all.letters.push(Drawing { ch, path, board: None }), None => loose.push(path) }
            }
            _ => {}
        }
    }
}

/// Holes here are told by overlapping, so shapes that rely on direction instead are joined first.
fn solid(path: BezPath, by_direction: bool) -> BezPath {
    if !by_direction { return path; }
    let o = outline::from_path(&path);
    let meets = |a: &Contour, b: &Contour| { let i = a.bounds().intersect(b.bounds()); i.width() > 0.0 && i.height() > 0.0 };
    let same = (0..o.len()).any(|i| (0..i).any(|j| (o[i].area() > 0.0) == (o[j].area() > 0.0) && meets(&o[i], &o[j])));
    if !same { return path; }
    match binary_op(&path, &BezPath::new(), linesweeper::FillRule::NonZero, BinaryOp::Union) {
        Ok(c) => c.contours().fold(BezPath::new(), |mut s, c| { s.extend(c.path.elements().iter().copied()); s }),
        Err(_) => path,
    }
}

pub fn read_pdf(bytes: Vec<u8>) -> Result<Drawings, String> {
    let pdf = Pdf::new(bytes).map_err(|_| "This PDF can’t be read. It may be damaged or have a password.".to_string())?;
    let cache = InterpreterCache::new();
    let mut found = Found::default();
    let mut below = 0.0;
    for page in pdf.pages().iter().take(50) {
        let (w, h) = page.render_dimensions();
        // Pages under each other, the first on top, y up.
        found.to = Affine::translate((0.0, -below)) * Affine::FLIP_Y;
        let start = page.initial_transform(true).to_kurbo();
        let mut context = Context::new(start, Rect::new(0.0, 0.0, w.into(), h.into()), &cache, page.xref(), InterpreterSettings::default());
        interpret_page(page, &mut context, &mut found);
        below += h as f64 * 1.5;
    }
    let mut all = Drawings::default();
    if found.text { all.notes.push("Text in the PDF is skipped. Convert it to outlines.".into()); }
    if found.lines { all.notes.push("Lines with only a border are skipped. Convert them to outlines, so their thickness counts.".into()); }
    if found.image { all.notes.push("Pictures are skipped.".into()); }
    finish(all, found.paths, "PDF")
}

#[derive(Default)]
struct Found { to: Affine, paths: Vec<BezPath>, text: bool, lines: bool, image: bool }

impl<'a> Device<'a> for Found {
    fn draw_path(&mut self, path: &BezPath, props: DrawProps<'a>, mode: &DrawMode) {
        match mode {
            DrawMode::Fill(rule) | DrawMode::FillAndStroke(rule, _) => self.paths.push(solid(self.to * props.transform * path.clone(), *rule == FillRule::NonZero)),
            DrawMode::Stroke(_) => self.lines = true,
            DrawMode::Invisible => {}
        }
    }
    fn draw_glyph_run(&mut self, _: &GlyphRun<'_, 'a>, _: DrawProps<'a>, _: &DrawMode) { self.text = true; }
    fn draw_image(&mut self, _: Image<'a, '_>, _: ImageDrawProps<'a>) { self.image = true; }
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(&mut self, _: f32, _: Option<SoftMask<'a>>, _: BlendMode, _: bool, _: bool) {}
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}
    fn begin_marked_content(&mut self, _: &[u8], _: Option<&Dict<'_>>) {}
}

fn finish(mut all: Drawings, loose: Vec<BezPath>, kind: &str) -> Result<Drawings, String> {
    all.loose = in_order(loose);
    if all.letters.is_empty() && all.loose.is_empty() {
        return Err(match all.notes.first() { Some(n) => format!("There are no letters to use in this {kind}. {n}"), None => format!("There are no shapes in this {kind}.") });
    }
    Ok(all)
}

/// Shapes put together into letters (an i and its dot), then left to right in rows from the top.
fn in_order(paths: Vec<BezPath>) -> Vec<BezPath> {
    let boxes: Vec<Rect> = paths.iter().map(Shape::bounding_box).collect();
    // A plain rectangle with several others on it is a background.
    let is_back = |i: usize| {
        let o = outline::from_path(&paths[i]);
        o.len() == 1 && o[0].len() == 4 && (0..4).all(|k| o[0].is_line(k)) && (0..paths.len()).filter(|&j| j != i && boxes[i].contains(boxes[j].center()) && boxes[j].area() < boxes[i].area()).count() >= 3
    };
    let kept: Vec<usize> = (0..paths.len()).filter(|&i| boxes[i].area() > 0.0 && !is_back(i)).collect();
    // Each path split into outsides with their holes.
    let pieces = |p: &BezPath| -> Vec<BezPath> {
        let o = outline::from_path(p);
        let bx: Vec<Rect> = o.iter().map(Contour::bounds).collect();
        let host = |i: usize| (0..o.len()).filter(|&j| j != i && bx[j].contains(bx[i].center()) && bx[j].width() > bx[i].width() && bx[j].height() > bx[i].height())
            .max_by(|&a, &b| bx[a].area().total_cmp(&bx[b].area())).unwrap_or(i);
        (0..o.len()).filter(|&i| host(i) == i).map(|h| (0..o.len()).filter(|&i| host(i) == h).flat_map(|i| o[i].path().elements().to_vec()).collect()).collect()
    };
    let mut heights: Vec<f64> = kept.iter().flat_map(|&i| pieces(&paths[i])).map(|p| p.bounding_box().height()).collect();
    if heights.is_empty() { return vec![]; }
    heights.sort_by(f64::total_cmp);
    let tall = heights[heights.len() * 4 / 5];
    // What was drawn as one stays one, unless it is a whole line.
    let mut units: Vec<BezPath> = kept.iter().flat_map(|&i| if boxes[i].width() < tall * 1.7 && boxes[i].height() < tall * 1.6 { vec![paths[i].clone()] } else { pieces(&paths[i]) }).collect();
    // Dots, accents and parts that touch.
    loop {
        let b: Vec<Rect> = units.iter().map(Shape::bounding_box).collect();
        let joined = (0..b.len()).flat_map(|i| (0..i).map(move |j| (j, i))).find(|&(j, i)| {
            let (p, q) = (b[i], b[j]);
            let over = p.x1.min(q.x1) - p.x0.max(q.x0);
            let gap = p.y0.max(q.y0) - p.y1.min(q.y1);
            let whole = p.union(q).height();
            let small = p.height().min(q.height());
            over > 0.5 * p.width().min(q.width()) && whole < tall * 1.6 && (gap < 0.0 || (gap < tall * 0.3 && small < tall * 0.35))
        });
        let Some((j, i)) = joined else { break };
        let b = units.remove(i);
        let a = units[j].clone();
        units[j] = combine(&a, &b, 0, &mut vec![]);
    }
    let mut rows: Vec<(f64, f64, Vec<(f64, BezPath)>)> = vec![];
    units.sort_by(|a, b| b.bounding_box().y1.total_cmp(&a.bounding_box().y1));
    for u in units {
        let b = u.bounding_box();
        let c = b.center().y;
        match rows.iter_mut().find(|r| c < r.1 && c > r.0) {
            Some(r) => { r.0 = r.0.min(b.y0.max(r.1 - tall * 1.4)); r.2.push((b.x0, u)); }
            None => rows.push((b.y0.min(b.y1 - tall * 0.7), b.y1, vec![(b.x0, u)])),
        }
    }
    rows.into_iter().flat_map(|mut r| { r.2.sort_by(|a, b| a.0.total_cmp(&b.0)); r.2.into_iter().map(|u| u.1) }).collect()
}

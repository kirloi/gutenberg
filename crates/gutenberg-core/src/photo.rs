//! Letters on paper, from a photo or a scan: the light evened out, the edge of the ink followed between the
//! pixels, and points where a hand would put them: in corners, where straight sides end, and where curves turn.

use crate::outline::{self, Contour, Node};
use crate::shape::curves;
use kurbo::{Affine, BezPath, Point, Shape, Vec2};
use std::collections::HashMap;

/// The longest side that is worked on. More than this shows the paper and not the letters, and some screens can’t show it.
const LARGEST: u32 = 2048;
/// How tall a letter is while its points are found, as in the font it goes to.
const TALL: f64 = 700.0;

pub struct Photo {
    pub width: usize,
    pub height: usize,
    /// How light each pixel is, with paper near 1 wherever the light fell.
    level: Vec<f32>,
    ink: f32,
    paper: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct How {
    /// How light something can be and still be ink: a half is halfway between ink and paper.
    pub ink: f64,
    pub smooth: f64,
    /// What is smaller than this share of a letter is left out.
    pub specks: f64,
    /// Degrees the paper is turned back by, when its lines go up to the right.
    pub turn: f64,
    /// Sides that are nearly level or upright become so.
    pub neat: bool,
}
impl Default for How { fn default() -> How { How { ink: 0.5, smooth: 0.35, specks: 0.06, turn: 0.0, neat: true } } }

pub struct Traced {
    /// Each with its holes, in pixels with y up from the top of the photo, and turned.
    pub shapes: Vec<BezPath>,
    /// How far its level sides are from level, when it has any.
    pub tilt: Option<f64>,
}

pub fn read(bytes: &[u8]) -> Result<Photo, String> {
    use image::{DynamicImage, ImageDecoder, ImageReader};
    let bad = "This picture can’t be read. Save it as a JPG or a PNG and open that.".to_string();
    let mut decoder = ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().map_err(|_| bad.clone())?.into_decoder().map_err(|_| bad.clone())?;
    // A phone writes down which way up it was held.
    let way = decoder.orientation().ok();
    let mut all = DynamicImage::from_decoder(decoder).map_err(|_| bad.clone())?;
    if let Some(w) = way { all.apply_orientation(w); }
    if all.width().max(all.height()) > LARGEST { all = all.resize(LARGEST, LARGEST, image::imageops::FilterType::Triangle); }
    let all = all.to_rgba8();
    let (w, h) = (all.width() as usize, all.height() as usize);
    if w < 24 || h < 24 { return Err("This picture is too small to find letters in.".into()); }
    // Where there is nothing there is paper.
    let light: Vec<f32> = all.pixels().map(|p| { let [r, g, b, a] = p.0.map(|v| v as f32 / 255.0); (0.3 * r + 0.59 * g + 0.11 * b) * a + 1.0 - a }).collect();
    Photo::new(w, h, light)
}

fn part(v: &mut [f32], share: f64) -> f32 { let i = ((v.len() - 1) as f64 * share) as usize; *v.select_nth_unstable_by(i, f32::total_cmp).1 }

impl Photo {
    fn new(width: usize, height: usize, mut light: Vec<f32>) -> Result<Photo, String> {
        let mut some: Vec<f32> = light.iter().step_by((light.len() / 40000).max(1)).copied().collect();
        let (dark, mid, bright) = (part(&mut some, 0.02), part(&mut some, 0.5), part(&mut some, 0.98));
        // Chalk on a board, or a screen at night: there is more of the ground than of the letters.
        if mid < (dark + bright) / 2.0 { for v in &mut light { *v = 1.0 - *v; } }
        // How bright the paper is, block by block: the light end of what is there, and of its neighbours where a block is all ink.
        let size = (width.max(height) / 24).max(8);
        let (nx, ny) = (width.div_ceil(size), height.div_ceil(size));
        let mut blocks = vec![0.0f32; nx * ny];
        let mut own = vec![];
        for by in 0..ny { for bx in 0..nx {
            own.clear();
            for y in (by * size..((by + 1) * size).min(height)).step_by(2) { for x in (bx * size..((bx + 1) * size).min(width)).step_by(2) { own.push(light[y * width + x]); } }
            blocks[by * nx + bx] = part(&mut own, 0.85);
        } }
        let around = |b: &[f32], f: &dyn Fn(&mut Vec<f32>) -> f32| -> Vec<f32> { (0..nx * ny).map(|i| { let (x, y) = (i % nx, i / nx); let mut v = vec![]; for j in y.saturating_sub(1)..(y + 2).min(ny) { for k in x.saturating_sub(1)..(x + 2).min(nx) { v.push(b[j * nx + k]); } } f(&mut v) }).collect() };
        let least = part(&mut blocks.clone(), 0.9) * 0.35;
        let blocks = around(&around(&blocks, &|v| v.iter().copied().fold(0.0, f32::max)), &|v| v.iter().sum::<f32>() / v.len() as f32);
        for y in 0..height { for x in 0..width {
            let (fx, fy) = (((x as f32 + 0.5) / size as f32 - 0.5).clamp(0.0, nx as f32 - 1.0), ((y as f32 + 0.5) / size as f32 - 0.5).clamp(0.0, ny as f32 - 1.0));
            let (x0, y0) = (fx as usize, fy as usize);
            let (x1, y1, tx, ty) = ((x0 + 1).min(nx - 1), (y0 + 1).min(ny - 1), fx.fract(), fy.fract());
            let b = |x: usize, y: usize| blocks[y * nx + x];
            let p = (b(x0, y0) * (1.0 - tx) + b(x1, y0) * tx) * (1.0 - ty) + (b(x0, y1) * (1.0 - tx) + b(x1, y1) * tx) * ty;
            let v = &mut light[y * width + x];
            *v = (*v / p.max(least).max(0.02)).min(1.1);
        } }
        // Where ink and paper part best (Otsu, 1979), and then what each of them is.
        let mut bars = [0.0f64; 128];
        for v in &light { bars[(v * 115.0).clamp(0.0, 127.0) as usize] += 1.0; }
        let (n, sum) = (light.len() as f64, bars.iter().enumerate().map(|(i, c)| i as f64 * c).sum::<f64>());
        let (mut n0, mut s0, mut best) = (0.0, 0.0, (0.0, 0));
        for (i, c) in bars.iter().enumerate() { n0 += c; s0 += i as f64 * c; if n0 > 0.0 && n0 < n { let d = s0 / n0 - (sum - s0) / (n - n0); let v = n0 * (n - n0) * d * d; if v > best.0 { best = (v, i); } } }
        let cut = (best.1 as f32 + 1.0) / 115.0;
        let (mut under, mut over): (Vec<f32>, Vec<f32>) = light.iter().step_by((light.len() / 200_000).max(1)).partition(|v| **v < cut);
        let none = "There are no letters to see in this picture. Dark ink on plain paper works best.".to_string();
        if under.is_empty() || over.is_empty() { return Err(none); }
        let (ink, paper) = (part(&mut under, 0.35), part(&mut over, 0.5));
        if paper - ink < 0.15 { return Err(none); }
        Ok(Photo { width, height, level: light, ink, paper })
    }

    /// As a picture, with the light evened out.
    pub fn picture(&self) -> Vec<u8> { self.level.iter().map(|v| ((v - self.ink * 0.5) / (self.paper - self.ink * 0.5) * 255.0).clamp(0.0, 255.0) as u8).collect() }

    pub fn trace(&self, how: &How) -> Traced {
        let soft = blurred(&self.level, self.width, self.height, 0.7 + how.smooth * 2.2);
        let mut loops = follow(&soft, self.width, self.height, self.paper + (self.ink - self.paper) * (1.0 - how.ink as f32).clamp(0.1, 0.9));
        let area = |l: &[Point]| (0..l.len()).map(|i| l[i].to_vec2().cross(l[(i + 1) % l.len()].to_vec2())).sum::<f64>() / 2.0;
        let bounds = |l: &[Point]| l.iter().fold(kurbo::Rect::from_points(l[0], l[0]), |b, p| b.union_pt(*p));
        let mut heights: Vec<f64> = loops.iter().map(|l| bounds(l).height()).filter(|h| *h > 9.0).collect();
        if heights.is_empty() { return Traced { shapes: vec![], tilt: None }; }
        // How tall the letters are, whatever dirt there is: half of all that is written is in the tall ones.
        heights.sort_by(|a, b| b.total_cmp(a));
        let whole: f64 = heights.iter().map(|h| h * h).sum();
        let mut sum = 0.0;
        let tall = heights.iter().copied().find(|h| { sum += h * h; sum > whole * 0.5 }).unwrap_or(heights[0]);
        loops.retain(|l| { let b = bounds(l); b.width().max(b.height()) > tall * how.specks.max(0.01) && b.width().max(b.height()) > 4.0 });
        let k = TALL / tall;
        let middle = Vec2::new(self.width as f64 / 2.0, -(self.height as f64) / 2.0);
        // Up is up, and the middle is where it was.
        let to = Affine::scale(k) * Affine::translate(middle) * Affine::rotate(-how.turn.to_radians()) * Affine::translate(-middle) * Affine::FLIP_Y;
        let mut tilts = vec![];
        let all: Vec<(Contour, f64)> = loops.iter().filter_map(|l| { let p: Vec<Point> = l.iter().map(|p| to * *p).collect(); let a = area(&p); Some((contour(&p, k, how, &mut tilts)?, a)) }).collect();
        // Ink is on one side of every edge, so the way an edge runs says whether it is an outside or a hole.
        let boxes: Vec<kurbo::Rect> = all.iter().map(|c| c.0.bounds()).collect();
        let mut shapes: Vec<(usize, BezPath)> = all.iter().enumerate().filter(|c| c.1 .1 > 0.0).map(|(i, c)| (i, c.0.path())).collect();
        for (i, c) in all.iter().enumerate().filter(|c| c.1 .1 < 0.0) {
            // A hole of something that ran off the picture is just paper.
            let inside = shapes.iter_mut().filter(|s| boxes[s.0].contains(boxes[i].center()) && boxes[s.0].area() > boxes[i].area() && s.1.winding(c.0.nodes[0].p) != 0).min_by(|a, b| boxes[a.0].area().total_cmp(&boxes[b.0].area()));
            if let Some(s) = inside { s.1.extend(c.0.path().elements().iter().copied()); }
        }
        tilts.sort_by(|a: &(f64, f64), b| a.0.total_cmp(&b.0));
        let long: f64 = tilts.iter().map(|t| t.1).sum();
        let mut sum = 0.0;
        let tilt = (tilts.len() >= 2).then(|| tilts.iter().find(|t| { sum += t.1; sum >= long / 2.0 }).map(|t| t.0)).flatten();
        Traced { shapes: shapes.into_iter().map(|s| Affine::scale(1.0 / k) * s.1).collect(), tilt }
    }

    /// The turn that makes level sides level, when they agree on one.
    pub fn straighten(&self, how: &How) -> f64 { let t = self.trace(&How { turn: 0.0, neat: false, ..*how }).tilt.unwrap_or(0.0); if t.abs() < 0.15 { 0.0 } else { (t * 10.0).round() / 10.0 } }

    /// From where the shapes are back to the pixels, y down.
    pub fn back(&self, turn: f64) -> Affine { let m = Vec2::new(self.width as f64 / 2.0, -(self.height as f64) / 2.0); Affine::FLIP_Y * Affine::translate(m) * Affine::rotate(turn.to_radians()) * Affine::translate(-m) }
}

/// Three boxes one after another are as good as a bell.
fn blurred(v: &[f32], w: usize, h: usize, sigma: f64) -> Vec<f32> {
    let r = ((sigma * sigma * 4.0 + 1.0).sqrt() - 1.0) / 2.0;
    let (whole, rest) = (r as usize, r.fract() as f32);
    let total = 1.0 / (2.0 * r as f32 + 1.0);
    let mut a = v.to_vec();
    let mut line = vec![0.0f32; w.max(h)];
    let mut pass = |a: &mut [f32], start: usize, step: usize, n: usize| {
        for i in 0..n { line[i] = a[start + i * step]; }
        let at = |i: isize| line[i.clamp(0, n as isize - 1) as usize];
        let mut sum: f32 = (-(whole as isize)..=whole as isize).map(at).sum();
        for i in 0..n as isize {
            let k = whole as isize;
            a[start + i as usize * step] = (sum + rest * (at(i - k - 1) + at(i + k + 1))) * total;
            sum += at(i + k + 1) - at(i - k);
        }
    };
    for _ in 0..3 { for y in 0..h { pass(&mut a, y * w, 1, w); } for x in 0..w { pass(&mut a, x, w, h); } }
    a
}

/// Every closed edge between lighter and darker than `cut`, to a part of a pixel. What runs off the picture is left out.
fn follow(v: &[f32], w: usize, h: usize, cut: f32) -> Vec<Vec<Point>> {
    let mut next: HashMap<u32, u32> = HashMap::new();
    let ink = |x: usize, y: usize| v[y * w + x] < cut;
    for y in 0..h - 1 { for x in 0..w - 1 {
        let c = [ink(x, y), ink(x + 1, y), ink(x + 1, y + 1), ink(x, y + 1)];
        if c[0] == c[1] && c[1] == c[2] && c[2] == c[3] { continue; }
        // An edge of the grid: the pixel it begins at, and whether it goes across or down.
        let edge = [(y * w + x) * 2, (y * w + x + 1) * 2 + 1, ((y + 1) * w + x) * 2, (y * w + x) * 2 + 1];
        // Round the four pixels: from where ink begins to where it ends.
        for i in 0..4 { if !c[i] && c[(i + 1) % 4] { let mut j = (i + 1) % 4; while c[(j + 1) % 4] { j = (j + 1) % 4; } next.insert(edge[i] as u32, edge[j] as u32); } }
    } }
    let place = |e: u32| {
        let i = e as usize / 2;
        let (x, y) = (i % w, i / w);
        let (a, b) = (v[i], if e % 2 == 0 { v[i + 1] } else { v[i + w] });
        let t = ((cut - a) / (b - a)).clamp(0.0, 1.0) as f64;
        if e % 2 == 0 { Point::new(x as f64 + t + 0.5, y as f64 + 0.5) } else { Point::new(x as f64 + 0.5, y as f64 + t + 0.5) }
    };
    let mut starts: Vec<u32> = next.keys().copied().collect();
    starts.sort_unstable();
    let mut all = vec![];
    for s in starts {
        let mut l = vec![];
        let mut e = s;
        while let Some(n) = next.remove(&e) { l.push(place(e)); e = n; }
        if e == s && l.len() > 7 { all.push(l); }
    }
    all
}

/// The way from the first to the last, as well as all between them say.
fn slope(p: &[Point]) -> (Point, Vec2) {
    let n = p.len() as f64;
    let m = (p.iter().fold(Vec2::ZERO, |s, q| s + q.to_vec2()) / n).to_point();
    let (mut xx, mut xy, mut yy) = (0.0, 0.0, 0.0);
    for q in p { let d = *q - m; xx += d.x * d.x; xy += d.x * d.y; yy += d.y * d.y; }
    let v = Vec2::from_angle(0.5 * (2.0 * xy).atan2(xx - yy));
    (m, if v.dot(p[p.len() - 1] - p[0]) < 0.0 { -v } else { v })
}

/// The longest straight side in a run, and the ones on both sides of it.
fn sides(p: &[Point], from: usize, to: usize, off: f64, least: f64, out: &mut Vec<(usize, usize)>) {
    let mut best = (0.0, 0, 0);
    let mut i = from;
    while i < to {
        // Steps get longer while it holds, and shorter when it doesn't.
        let holds = |j: usize| { let d = p[j] - p[i]; let l = d.hypot(); l > 1e-9 && (i + 1..j).all(|k| (d.cross(p[k] - p[i]) / l).abs() < off) };
        let (mut j, mut step) = (i + 1, 1);
        while step > 0 { if j + step <= to && holds(j + step) { j += step; step *= 2; } else { step /= 2; } }
        let l = p[i].distance(p[j]);
        if l > best.0 { best = (l, i, j); }
        i += ((j - i) / 6).max(1);
    }
    if best.0 < least { return; }
    if best.1 > from { sides(p, from, best.1, off, least, out); }
    out.push((best.1, best.2));
    if best.2 < to { sides(p, best.2, to, off, least, out); }
}

/// Where a run turns back, across or up and down, by more than a tremble.
fn turns(p: &[Point], from: usize, to: usize, least: f64) -> Vec<(usize, Vec2)> {
    let mut all = vec![];
    for across in [true, false] {
        let at = |i: usize| if across { p[i].x } else { p[i].y };
        let (mut low, mut high, mut way) = (from, from, 0);
        for i in from..=to {
            if at(i) < at(low) { low = i; }
            if at(i) > at(high) { high = i; }
            if way >= 0 && at(high) - at(i) > least { if way > 0 || high > from { all.push((high, across)); } way = -1; low = i; }
            else if way <= 0 && at(i) - at(low) > least { if way < 0 || low > from { all.push((low, across)); } way = 1; high = i; }
        }
    }
    all.retain(|t| p[t.0].distance(p[from]) > least * 4.0 && p[t.0].distance(p[to]) > least * 4.0);
    all.sort_unstable();
    all.dedup_by_key(|t| t.0);
    all.into_iter().map(|(i, across)| { let d = p[(i + 2).min(to)] - p[i.saturating_sub(2).max(from)]; (i, if across { Vec2::new(0.0, if d.y < 0.0 { -1.0 } else { 1.0 }) } else { Vec2::new(if d.x < 0.0 { -1.0 } else { 1.0 }, 0.0) }) }).collect()
}

/// One edge as a contour. `pixel` is how large a pixel is in these units.
fn contour(edge: &[Point], pixel: f64, how: &How, tilts: &mut Vec<(f64, f64)>) -> Option<Contour> {
    let every = pixel.max(3.0);
    let mut p: Vec<Point> = vec![];
    for q in edge { if p.last().is_none_or(|l| l.distance(*q) > every * 0.8) { p.push(*q); } }
    while p.len() > 3 && p[0].distance(p[p.len() - 1]) < every * 0.5 { p.pop(); }
    let n = p.len();
    if n < 6 { return None; }
    let near = (1.6 + how.smooth * 5.0).max(pixel * 0.45);
    // The ink and the lens round a corner off, so its sides are looked at a little away from it.
    let gap = (5.0f64).max(pixel * (1.6 + how.smooth * 2.4));
    let reach = 26.0f64.max(pixel * 5.0);
    let along = |i: usize, back: bool, far: f64| { let (mut k, mut d) = (i, 0.0); for _ in 0..n / 3 { if d >= far { break; } let j = if back { (k + n - 1) % n } else { (k + 1) % n }; d += p[k].distance(p[j]); k = j; } p[k] };
    let angle = |a: Vec2, b: Vec2| a.cross(b).atan2(a.dot(b));
    let turn: Vec<f64> = (0..n).map(|i| {
        let [a0, a1, a2] = [0.0, 0.5, 1.0].map(|f| along(i, true, gap + reach * f));
        let [b0, b1, b2] = [0.0, 0.5, 1.0].map(|f| along(i, false, gap + reach * f));
        let whole = angle(a0 - a2, b2 - b0);
        // In a tight curve the sides bend as well, and then it isn't a corner.
        let bent = angle(a1 - a2, a0 - a1) + angle(b1 - b0, b2 - b1);
        whole.abs() - (bent * whole.signum()).max(0.0) * 1.1
    }).collect();
    let mut corners: Vec<usize> = vec![];
    for i in 0..n {
        if turn[i] < 0.62 { continue; }
        let wide = gap + reach * 0.5;
        let most = |back: bool| { let (mut k, mut d) = (i, 0.0); loop { let j = if back { (k + n - 1) % n } else { (k + 1) % n }; d += p[k].distance(p[j]); k = j; if d > wide || k == i { return true; } if turn[k] > turn[i] || (turn[k] == turn[i] && back) { return false; } } };
        if most(true) && most(false) { corners.push(i); }
    }
    // Begins in a corner, or at the bottom when there is none.
    let first = corners.first().copied().unwrap_or_else(|| (0..n).min_by(|&a, &b| p[a].y.total_cmp(&p[b].y)).unwrap());
    p.rotate_left(first);
    p.push(p[0]);
    let round = corners.is_empty();
    let mut stops: Vec<usize> = corners.iter().map(|c| c - first).collect();
    if round { stops.push(0); }
    stops.push(n);

    // Straight sides between corners, and what is between those.
    let off = 0.9 + pixel * 0.28 + how.smooth;
    let least = 62.0f64.max((8.0 * 380.0 * off).sqrt());
    struct Side { from: usize, to: usize, line: Option<(Point, Vec2)> }
    let mut all: Vec<Side> = vec![];
    for w in stops.windows(2) {
        let mut lines = vec![];
        let long: f64 = p[w[0]..=w[1]].windows(2).map(|q| q[0].distance(q[1])).sum();
        sides(&p, w[0], w[1], off, if long < least * 1.3 { 24.0f64.max(pixel * 5.0) } else { least }, &mut lines);
        let mut at = w[0];
        for (a, b) in lines {
            // What is left beside a corner is the corner itself, rounded.
            let a = if p[a].distance(p[w[0]]) < gap * 2.0 + every { w[0] } else { a };
            let b = if p[b].distance(p[w[1]]) < gap * 2.0 + every { w[1] } else { b };
            let a = if p[a].distance(p[at]) < gap * 2.0 { at } else { a };
            if b <= a { continue; }
            // The side of a large curve is nearly straight for a while. Between two curves only a long one counts.
            if a != w[0] && b != w[1] && p[a].distance(p[b]) < least * 1.9 { continue; }
            if round && p[a].distance(p[b]) < least * 1.9 { continue; }
            if a > at { all.push(Side { from: at, to: a, line: None }); }
            // Only its middle says where it goes.
            let inner: Vec<Point> = (a..=b).filter(|&k| p[k].distance(p[a]) > gap && p[k].distance(p[b]) > gap).map(|k| p[k]).collect();
            let (m, mut d) = slope(if inner.len() > 3 { &inner } else { &p[a..=b] });
            if d.dot(p[b] - p[a]) < 0.0 { d = -d; }
            let lean = |v: Vec2| (v.y / v.x).atan().to_degrees();
            if d.x.abs() > d.y.abs() * 5.0 && p[a].distance(p[b]) > 90.0 { tilts.push((lean(d), p[a].distance(p[b]))); }
            if how.neat { if d.y.abs() < 0.045 { d = Vec2::new(d.x.signum(), 0.0); } else if d.x.abs() < 0.045 { d = Vec2::new(0.0, d.y.signum()); } }
            all.push(Side { from: a, to: b, line: Some((m, d)) });
            at = b;
        }
        if at < w[1] { all.push(Side { from: at, to: w[1], line: None }); }
    }
    // Where the sides meet: two lines cross, and a curve begins on the line before it.
    let count = all.len();
    let on = |l: (Point, Vec2), q: Point| l.0 + l.1 * (q - l.0).dot(l.1);
    let ends: Vec<Point> = (0..count).map(|i| {
        let q = p[all[i].from];
        match (all[(i + count - 1) % count].line, all[i].line) {
            (Some(a), Some(b)) if count > 1 => { let x = a.1.cross(b.1); if x.abs() < 0.15 { q } else { let c = a.0 + a.1 * ((b.0 - a.0).cross(b.1) / x); if c.distance(q) < gap * 3.0 + every * 2.0 { c } else { q } } }
            (Some(a), None) => on(a, q),
            (None, Some(b)) => on(b, q),
            _ => q,
        }
    }).collect();
    let corner = |i: usize| corners.iter().any(|c| c - first == i % n);
    let mut nodes = vec![];
    for i in 0..count {
        let s = &all[i];
        if s.line.is_some() { nodes.push(Node::new(ends[i], None)); continue; }
        let mut run: Vec<Point> = p[s.from..=s.to].to_vec();
        let last = run.len() - 1;
        (run[0], run[last]) = (ends[i], ends[(i + 1) % count]);
        // Beside a corner between curves the edge is already on its way round.
        let one = |a: Point, b: Point| if a.distance(b) > 1e-9 { (b - a).normalize() } else { Vec2::new(1.0, 0.0) };
        let k = ((gap * 2.0 / every) as usize).clamp(2, 6).min(last);
        let begin = match all[(i + count - 1) % count].line { Some(l) if !corner(s.from) => l.1, _ if round && s.from == 0 => Vec2::new(if run[k].x < run[0].x { -1.0 } else { 1.0 }, 0.0), _ => one(run[0], run[k]) };
        let end = match all[(i + 1) % count].line { Some(l) if !corner(s.to) => -l.1, _ if round && s.to == n => Vec2::new(if run[last - k].x < run[last].x { -1.0 } else { 1.0 }, 0.0), _ => one(run[last], run[last - k]) };
        let (mut at, mut u) = (0, begin);
        for (t, way) in turns(&run, 0, last, 2.0f64.max(pixel * 0.6) + how.smooth * 3.0) {
            if t <= at + 1 || t + 1 >= last { continue; }
            curves(&run[at..=t], u, -way, near, 0, &mut nodes);
            (at, u) = (t, way);
        }
        curves(&run[at..], u, end, near, 0, &mut nodes);
    }
    let mut c = Contour { nodes, open: false };
    // A short side between two curves is where one went over into the other.
    let m = c.len();
    for i in 0..m {
        let (b, z) = ((i + m - 1) % m, (i + 1) % m);
        if m > 4 && c.is_line(i) && !c.is_line(b) && !c.is_line(z) && c.nodes[i].p.distance(c.nodes[z].p) < gap { let q = c.nodes[i].p.midpoint(c.nodes[z].p); c.nodes[i].p = q; c.nodes[z].p = q; }
    }
    c.nodes.dedup_by(|a, b| a.p.distance(b.p) < 1e-6 && { b.out = b.out.or(a.out); true });
    (c.len() > 1 && outline::bounds(std::slice::from_ref(&c)).is_some()).then_some(c)
}

//! A family on paper: sheets of real text to judge it by, and the PDF of them.

use crate::family::{Family, WEIGHTS};
use crate::outline;
use kurbo::{Affine, BezPath, PathEl, Shape as _};
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// A4, in points.
pub const PAPER: (f64, f64) = (595.0, 842.0);
const EDGE: f64 = 42.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page { Text, Sizes, Weights, Letters }
pub const PAGES: [(Page, &str); 4] = [(Page::Text, "Text"), (Page::Sizes, "Sizes"), (Page::Weights, "Weights"), (Page::Letters, "Letters")];

pub struct Look<'a> {
    pub name: &'a str,
    pub words: &'a str,
    pub weight: f64,
    /// Of the text, in points, and from line to line as a share of it.
    pub size: f64,
    pub leading: f64,
    /// Which other forms of letters to use, by number.
    pub forms: &'a std::collections::BTreeSet<u8>,
}

/// Letters in a row, each at its own place from the left of the paper; `y` is the baseline, from the top.
#[derive(Clone, Debug)]
pub struct Row { /// Set in another font, to say what is beside it.
    pub label: bool, pub weight: f64, pub size: f64, pub y: f64, pub letters: Vec<(char, f64)> }

pub const ENGLISH: &str = "Before there were printers there were copyists, and a book took as long as a hand needed to write it. Around 1450, in the town of Mainz, Johannes Gutenberg cast letters in metal, one by one, so that the same A could stand in a hundred words and then be taken out and used again. He mixed an ink that would hold on to metal, and built a press like the ones that crushed grapes. What came off it was made to look like the best handwriting of its day. Every page needed about 2500 pieces of type, set backwards, line by line. The Bible he printed has 1286 pages. Fewer than 50 copies are left, and people still travel far to see how black the ink is.";
pub const PORTUGUESE: &str = "Antes de haver impressores havia copistas, e um livro demorava o tempo que a mão levasse a escrevê-lo. Por volta de 1450, na cidade de Mainz, Johannes Gutenberg fundiu letras em metal, uma a uma, para que o mesmo A pudesse estar em cem palavras e depois ser tirado e usado outra vez. Preparou uma tinta que se agarrava ao metal e construiu uma prensa como as que esmagavam uvas. O que de lá saía era feito para se parecer com a melhor caligrafia do seu tempo. Cada página pedia cerca de 2500 peças, compostas ao contrário, linha a linha. A Bíblia que imprimiu tem 1286 páginas. Restam menos de 50 exemplares, e ainda há quem vá longe só para ver como a tinta é preta.";

/// Every letter between straight ones and round ones, where wrong spacing shows.
pub fn spacing(f: &Family) -> String {
    let has = |c: char| f.glyphs.contains_key(&c);
    let mut s = String::new();
    for (all, a, b) in [('a'..='z', 'n', 'o'), ('A'..='Z', 'H', 'O'), ('0'..='9', '0', '1')] { if has(a) && has(b) { for c in all.filter(|c| has(*c)) { let _ = write!(s, "{a}{a}{c}{a}{b}{c}{b}{b} "); } } }
    s.trim().into()
}

/// The letter to set: itself, or in a font of capitals only, its capital.
fn cast(f: &Family, c: char) -> Option<char> {
    let other = || c.to_uppercase().next().filter(|u| *u != c).or_else(|| c.to_lowercase().next());
    [Some(c), other(), Some(crate::names::base(c))].into_iter().flatten().find(|k| f.glyphs.contains_key(k))
}

/// One line without breaks, and how wide it came to.
fn line(f: &Family, words: &str, weight: f64, size: f64) -> (Vec<(char, f64)>, f64) {
    let all: Vec<char> = f.write(&words.chars().filter_map(|c| cast(f, c)).collect::<String>(), &Default::default());
    let mut x = 0.0;
    let row = all.iter().enumerate().map(|(i, &c)| {
        let at = x;
        x += (f.advance(&f.glyphs[&c], weight) + all.get(i + 1).map_or(0.0, |n| f.kern(c, *n, weight))) * size / 1000.0;
        (c, at)
    }).collect();
    (row, x)
}

/// Text broken into lines at its spaces. A word wider than the column stands alone and sticks out.
fn broken(f: &Family, words: &str, weight: f64, size: f64, width: f64) -> Vec<Vec<(char, f64)>> {
    let mut rows = vec![];
    for part in words.lines() {
        let mut now = String::new();
        for w in part.split_whitespace() {
            let longer = if now.is_empty() { w.to_string() } else { format!("{now} {w}") };
            if !now.is_empty() && line(f, &longer, weight, size).1 > width { rows.push(line(f, &now, weight, size).0); now = w.into(); } else { now = longer; }
        }
        rows.push(line(f, &now, weight, size).0);
    }
    rows
}

struct Sheet<'a> { f: &'a Family, labels: &'a Family, look: &'a Look<'a>, rows: Vec<Row> }

impl Sheet<'_> {
    fn put(&mut self, words: Vec<(char, f64)>, weight: f64, size: f64, x: f64, y: f64) { if !words.is_empty() { self.rows.push(Row { label: false, weight, size, y, letters: words.into_iter().map(|(c, k)| (c, k + x)).collect() }); } }
    fn label(&mut self, words: &str, x: f64, y: f64) { let l = line(self.labels, words, 400.0, 7.0).0; self.rows.push(Row { label: true, weight: 400.0, size: 7.0, y, letters: l.into_iter().map(|(c, k)| (c, k + x)).collect() }); }
    /// A column of text from the top down, as much of it as there is room for, beginning again when it runs out.
    fn column(&mut self, weight: f64, size: f64, x: f64, y: f64, width: f64, height: f64, again: bool) -> f64 {
        let step = size * self.look.leading;
        let rows = broken(self.f, self.look.words, weight, size, width);
        let most = (height / step).floor().max(0.0) as usize;
        let n = if again && !rows.is_empty() { most } else { rows.len().min(most) };
        for i in 0..n { self.put(rows[i % rows.len()].clone(), weight, size, x, y + size + i as f64 * step); }
        y + n as f64 * step
    }
}

/// What is on a page. `labels` is the font its notes are set in.
pub fn page(f: &Family, labels: &Family, look: &Look, page: Page) -> Vec<Row> {
    // The words are written in the forms asked for once, and set from there.
    let words: String = f.write(look.words, look.forms).into_iter().collect();
    let look = &Look { words: &words, ..*look };
    let mut s = Sheet { f, labels, look, rows: vec![] };
    let (w, bottom) = (PAPER.0 - EDGE * 2.0, PAPER.1 - EDGE);
    let weight = WEIGHTS.iter().find(|k| k.1 as f64 == look.weight).map_or(format!("{:.0}", look.weight), |k| k.0.replace("Extra", "Extra ").replace("Semi", "Semi "));
    let weight = match (f.italic.is_some(), weight.as_str()) { (true, "Regular") => "Italic".into(), (true, w) => format!("{w} Italic"), _ => weight };
    s.label(&format!("{}, {}", look.name, if page == Page::Weights { "every weight".into() } else { weight }), EDGE, EDGE - 12.0);
    let point = |v: f64| if (v - v.round()).abs() < 0.05 { format!("{v:.0}") } else { format!("{v:.1}") };
    match page {
        Page::Text => {
            // The name as large as the page is wide, within reason; then the same text in three sizes.
            let (title, wide) = line(f, look.name, look.weight, 100.0);
            let k = (w / wide.max(1.0)).min(0.72);
            s.put(title.into_iter().map(|(c, x)| (c, x * k)).collect(), look.weight, 100.0 * k, EDGE, EDGE + 74.0 * k + 6.0);
            let mut y = EDGE + 100.0 * k + 22.0;
            let gap = 18.0;
            for (columns, size, share) in [(1, look.size * 1.6, 0.3), (2, look.size, 0.52), (3, look.size * 0.76, 1.0)] {
                let height = (bottom - y) * share - 12.0;
                let one = (w - gap * (columns - 1) as f64) / columns as f64;
                s.label(&point(size), EDGE, y);
                let words = s.look.words;
                if columns == 1 { y = s.column(look.weight, size, EDGE, y + 5.0, w, height, false) + 24.0; continue; }
                // From one column on into the next.
                let rows = broken(f, words, look.weight, size, one);
                let step = size * look.leading;
                let n = (height / step).floor().max(0.0) as usize;
                for i in 0..n * columns { if rows.is_empty() { break; } s.put(rows[i % rows.len()].clone(), look.weight, size, EDGE + (i / n) as f64 * (one + gap), y + 5.0 + size + (i % n) as f64 * step); }
                y += 5.0 + n as f64 * step + 24.0;
            }
        }
        Page::Sizes => {
            let mut y = EDGE + 4.0;
            for size in [72.0, 60.0, 48.0, 36.0, 30.0, 24.0, 18.0, 14.0, 12.0, 10.0, 9.0, 8.0, 7.0, 6.0] {
                s.label(&point(size), EDGE, y + size * 0.8);
                // Large ones in a line as far as it goes, small ones in a few.
                let rows = broken(f, look.words, look.weight, size, w - 30.0);
                for r in rows.into_iter().take(if size > 20.0 { 1 } else { 3 }) { y += size * if size > 20.0 { 1.0 } else { look.leading }; if y > bottom { break; } s.put(r, look.weight, size, EDGE + 30.0, y - size * 0.2); }
                y += 9.0;
            }
        }
        Page::Weights => {
            let all = f.weights.clone();
            let each = (bottom - EDGE) / all.len().max(1) as f64;
            for (i, v) in all.iter().enumerate() {
                let y = EDGE + 6.0 + i as f64 * each;
                let v = *v as f64;
                s.label(&WEIGHTS.iter().find(|k| k.1 as f64 == v).map_or(String::new(), |k| k.0.replace("Extra", "Extra ").replace("Semi", "Semi ")), EDGE, y);
                let large = 30.0f64.min(each * 0.34);
                if let Some(r) = broken(f, look.words, v, large, w).into_iter().next() { s.put(r, v, large, EDGE, y + large + 2.0); }
                let top = y + large * 1.3 + 4.0;
                s.column(v, look.size, EDGE, top, w, y + each - 14.0 - top, true);
            }
        }
        Page::Letters => {
            let all: Vec<char> = f.glyphs.values().filter(|g| !g.masters[1].outline.is_empty()).map(|g| g.ch).collect();
            // As large as lets all of them on the page.
            let across = (5..40).find(|n| (all.len() as f64 / *n as f64).ceil() * (w / *n as f64) * 1.25 <= bottom - EDGE).unwrap_or(40);
            let cell = w / across as f64;
            for (i, c) in all.into_iter().enumerate() {
                let size = cell * 0.62;
                let (x, y) = (EDGE + (i % across) as f64 * cell, EDGE + (i / across) as f64 * cell * 1.25);
                let (l, wide) = line(f, &c.to_string(), look.weight, size);
                s.put(l, look.weight, size, x + (cell - wide) / 2.0, y + cell * 0.8);
            }
        }
    }
    s.rows
}

/// A row as one shape, in points from the top left of the paper.
pub fn shape(f: &Family, labels: &Family, r: &Row) -> BezPath {
    let f = if r.label { labels } else { f };
    let k = r.size / 1000.0;
    r.letters.iter().flat_map(|(c, x)| (Affine::new([k, 0.0, 0.0, -k, *x, r.y]) * outline::path(&f.at(&f.glyphs[c], r.weight).outline)).elements().to_vec()).collect()
}

/// A path as a PDF fills it.
pub(crate) fn ink(p: &BezPath) -> String {
    let mut d = String::new();
    for e in p.elements() { let _ = match *e {
        PathEl::MoveTo(p) => writeln!(d, "{:.1} {:.1} m", p.x, p.y),
        PathEl::LineTo(p) => writeln!(d, "{:.1} {:.1} l", p.x, p.y),
        PathEl::CurveTo(a, b, p) => writeln!(d, "{:.1} {:.1} {:.1} {:.1} {:.1} {:.1} c", a.x, a.y, b.x, b.y, p.x, p.y),
        PathEl::QuadTo(..) => Ok(()),
        PathEl::ClosePath => writeln!(d, "h"),
    }; }
    if !p.elements().is_empty() { d.push('f'); }
    d
}

/// The pages as a PDF. Letters are shapes in it, each written once and used wherever it stands.
pub fn pdf(f: &Family, labels: &Family, pages: &[Vec<Row>]) -> Vec<u8> {
    let mut kinds: BTreeMap<(bool, u64, char), usize> = BTreeMap::new();
    let mut forms: Vec<String> = vec![];
    let mut sheets: Vec<String> = vec![];
    for rows in pages {
        let mut s = String::from("0 g\n");
        for r in rows {
            for (c, x) in &r.letters {
                let n = *kinds.entry((r.label, r.weight.to_bits(), *c)).or_insert_with(|| {
                    let f = if r.label { labels } else { f };
                    let p = outline::path(&f.at(&f.glyphs[c], r.weight).outline);
                    let b = p.bounding_box().expand();
                    let d = ink(&p);
                    forms.push(format!("<< /Type /XObject /Subtype /Form /BBox [{:.0} {:.0} {:.0} {:.0}] /Length {} >>\nstream\n{d}\nendstream", b.x0 - 1.0, b.y0 - 1.0, b.x1 + 1.0, b.y1 + 1.0, d.len()));
                    forms.len() - 1
                });
                if *c != ' ' { let k = r.size / 1000.0; let _ = writeln!(s, "q {k:.5} 0 0 {k:.5} {x:.3} {:.3} cm /G{n} Do Q", PAPER.1 - r.y); }
            }
        }
        sheets.push(s);
    }
    // 1 the catalogue, 2 the pages, 3 the letters by name, then letters, then each page with what is on it.
    let first = 4 + forms.len();
    let mut objects = vec!["<< /Type /Catalog /Pages 2 0 R >>".to_string()];
    objects.push(format!("<< /Type /Pages /Count {} /Kids [{}] >>", sheets.len(), (0..sheets.len()).map(|i| format!("{} 0 R", first + i * 2)).collect::<Vec<_>>().join(" ")));
    objects.push(format!("<< /XObject << {} >> >>", (0..forms.len()).map(|i| format!("/G{i} {} 0 R", 4 + i)).collect::<Vec<_>>().join(" ")));
    objects.extend(forms);
    for (i, s) in sheets.into_iter().enumerate() {
        objects.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Resources 3 0 R /Contents {} 0 R >>", PAPER.0, PAPER.1, first + i * 2 + 1));
        objects.push(format!("<< /Length {} >>\nstream\n{s}\nendstream", s.len()));
    }
    file(&objects)
}

/// Numbered from 1, the catalogue being the first.
pub(crate) fn file(objects: &[String]) -> Vec<u8> {
    let mut out = String::from("%PDF-1.4\n");
    let mut at = vec![];
    for (i, o) in objects.iter().enumerate() { at.push(out.len()); let _ = writeln!(out, "{} 0 obj\n{o}\nendobj", i + 1); }
    let table = out.len();
    let _ = write!(out, "xref\n0 {}\n0000000000 65535 f \n", at.len() + 1);
    for a in &at { let _ = writeln!(out, "{a:010} 00000 n "); }
    let _ = write!(out, "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n", at.len() + 1);
    out.into_bytes()
}

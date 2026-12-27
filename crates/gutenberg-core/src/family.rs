//! From drawings to a family: heights, spacing, accents, and the three masters every weight comes from.

use crate::blocks::Blocks;
use crate::share::Tie;
use crate::effect::{Effects, Kind};
use crate::details::{self, dress, edge, Edges, Own, Serifs, Traps, Without};
use crate::heights::refit;
use crate::kerning::Kerning;
use crate::names;
use crate::outline::{self, Contour, Corners, Hands, Ink, Outline};
use crate::pattern::Pattern;
use crate::shape::{self, Line};
use crate::sketch::{Drawing, Drawings};
use crate::weight::{self, median, weigh, Metrics, Recipe, Trim, HEAVY, SAME, THIN};
use kurbo::{Affine, BezPath, Point, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const UPM: f64 = 1000.0;
const CAP: f64 = 700.0;
/// In place of a capital's height where dots of a few units count, as in the patterns of a logotype.
pub const FINE: f64 = 100.0;

/// Name, number, and how much of a full stem change it takes (0 at Regular, 1 at either end).
pub const WEIGHTS: [(&str, u16, f64); 8] = [
    ("ExtraLight", 200, -1.0), ("Light", 300, -0.59), ("Regular", 400, 0.0), ("Medium", 500, 0.21),
    ("SemiBold", 600, 0.39), ("Bold", 700, 0.65), ("ExtraBold", 800, 0.83), ("Black", 900, 1.0),
];

/// Where a weight from 200 to 900 falls between the masters, from -1 to 1.
pub fn position(weight: f64) -> f64 {
    let w = weight.clamp(200.0, 900.0);
    let i = (((w - 200.0) / 100.0) as usize).min(6);
    let (a, b) = (WEIGHTS[i], WEIGHTS[i + 1]);
    a.2 + (w - a.1 as f64) / 100.0 * (b.2 - a.2)
}

/// Space added by hand, in units.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Side { pub left: f64, pub right: f64 }

/// What is saved in a .gutenberg file: the drawings, and every decision made about them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Project {
    pub name: String,
    pub designer: String,
    /// One letter or logotype on its own, drawn under `names::MARK`, and no font at all.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub mark: bool,
    /// The drawings, as SVG paths in page units with y up, and the artboard's bottom and height.
    pub letters: BTreeMap<char, Letter>,
    /// The stem at each end, as a share of the Regular's.
    pub thin: f64,
    pub heavy: f64,
    /// Heights decided by hand, for every letter.
    pub heights: crate::heights::Heights,
    /// Space between letters, 1 being what the drawing asks for.
    pub spacing: f64,
    pub thin_trims: BTreeMap<char, Trim>,
    pub heavy_trims: BTreeMap<char, Trim>,
    pub sides: BTreeMap<char, Side>,
    #[serde(deserialize_with = "crate::kerning::read")]
    pub kerning: Kerning,
    /// Letters whose points were moved here, as SVG paths in font units.
    pub edits: BTreeMap<char, String>,
    /// Their corners that aren't sharp.
    pub corners: BTreeMap<char, Corners>,
    /// Their points whose handles go together in a way of their own.
    pub hands: BTreeMap<char, Hands>,
    /// Points moved at the ends only: how far each went from where the engine put it.
    pub thin_fixes: BTreeMap<char, Fix>,
    pub heavy_fixes: BTreeMap<char, Fix>,
    /// Shapes on top of a letter's drawing, from the bottom up.
    pub layers: BTreeMap<char, Vec<Layer>>,
    /// The parts letters share, as they are before a letter moves them.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub parts: BTreeMap<u64, Layer>,
    /// Letters whose drawing is put away, so that only their layers count.
    pub bare: BTreeSet<char>,
    pub serifs: Serifs,
    pub traps: Traps,
    pub edges: Edges,
    /// What the checks found and was meant to be so.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub leave: BTreeSet<String>,
    pub italic: crate::italic::Italic,
    /// Letters that leave a detail out.
    pub without: BTreeMap<char, Without>,
    /// Letters with a detail of their own.
    pub own: BTreeMap<char, Own>,
    /// How wide all letters are, with the stems as they were drawn.
    pub width: f64,
    /// How thick bars are, as a share of what was drawn.
    pub contrast: f64,
    /// Every letter as wide as this, if they all have to be.
    pub mono: Option<f64>,
    /// Letters made from numbers, wherever none was drawn.
    pub blocks: Option<Blocks>,
    /// The weights this family is made of, by number. The drawing is the Regular even when that isn't one of them.
    pub weights: Vec<u16>,
    /// Also a narrow and a wide family.
    pub widths: bool,
    pub wanted: Wanted,
    pub effects: Effects,
    /// The version it is seen in.
    pub seen: Kind,
    /// The versions to make fonts of.
    pub made: BTreeSet<Kind>,
}

/// Which letters the family is to have.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Wanted { Capitals, Basic, #[default] Accents }

/// Only weights there are, each once, in order, and never none.
pub fn clean_weights(w: &[u16]) -> Vec<u16> {
    let all: Vec<u16> = WEIGHTS.iter().map(|k| k.1).filter(|k| w.contains(k)).collect();
    if all.is_empty() { vec![400] } else { all }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode { #[default] Add, Cut, Cross, /// What is in one or the other, and not in both.
    Except, /// Only to look at: a guide to draw by.
    Guide }

/// One shape of a letter, in font units, over the Regular.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layer {
    pub name: String,
    /// The points as drawn. What is done to them is kept beside them, so it can always be done otherwise.
    pub path: String,
    pub mode: Mode,
    pub on: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub corners: Corners,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hands: Hands,
    /// A thickness for the path, which is then the middle of a stroke and not the edge of a shape.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<Line>,
    /// Larger all around by this much, or smaller.
    #[serde(skip_serializing_if = "is_zero")]
    pub grow: f64,
    /// What it is filled with, when that isn't solid ink. Only in logotypes: a pattern has no other weights.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pattern: Option<Pattern>,
    /// What it shares with layers of other letters.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tie: Option<Tie>,
    /// The letter it was written as, in a logotype: serifs go where that letter has them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub letter: Option<char>,
}
fn is_zero(v: &f64) -> bool { *v == 0.0 }

impl Default for Layer { fn default() -> Layer { Layer { name: String::new(), path: String::new(), mode: Mode::Add, on: true, corners: vec![], hands: vec![], line: None, grow: 0.0, letter: None, pattern: None, tie: None } } }

impl Layer {
    pub fn new(name: impl Into<String>, o: &[Contour], mode: Mode) -> Layer { let mut l = Layer { name: name.into(), mode, ..Layer::default() }; l.set(o); l }
    /// Its points, with the corners each has.
    pub fn outline(&self) -> Outline {
        let mut o = BezPath::from_svg(&self.path).map(|p| outline::read(&p, self.line.is_some())).unwrap_or_default();
        outline::set_corners(&mut o, &self.corners);
        outline::set_hands(&mut o, &self.hands);
        o
    }
    pub fn set(&mut self, o: &[Contour]) { self.path = outline::path(o).to_svg(); self.corners = outline::corners(o); self.hands = outline::hands(o); }
    /// What it covers, with everything done to it.
    pub fn shape(&self) -> Outline { self.filled(self.solid()) }
    fn filled(&self, o: Outline) -> Outline { match self.pattern { Some(p) => p.on(&o), None => o } }
    /// With the serifs of a logotype, which its pattern then fills as well.
    pub fn serifed(&self, s: &Serifs) -> Outline { details::serifed(self.letter, &self.solid(), s) }
    /// The same before its pattern: where it is, to pick it by.
    pub fn solid(&self) -> Outline { shape::finish(&self.outline(), self.line.as_ref(), self.grow) }
}

/// For every node of every contour: the point, the handle after it, the handle before the next.
pub type Fix = Vec<Vec<[f64; 6]>>;

pub fn fix_between(from: &[Contour], to: &[Contour]) -> Fix {
    from.iter().zip(to).map(|(a, b)| a.nodes.iter().zip(&b.nodes).map(|(a, b)| {
        let d = b.p - a.p;
        let (e, f) = a.out.zip(b.out).map_or((Vec2::ZERO, Vec2::ZERO), |(a, b)| (b.0 - a.0, b.1 - a.1));
        [d.x, d.y, e.x, e.y, f.x, f.y]
    }).collect()).collect()
}

/// Nothing happens when the letter has other points by now.
fn apply(o: Outline, fix: Option<&Fix>) -> Outline {
    let Some(fix) = fix.filter(|f| f.len() == o.len() && f.iter().zip(&o).all(|(f, c)| f.len() == c.len())) else { return o };
    o.iter().zip(fix).map(|(c, f)| Contour::of(c.nodes.iter().zip(f).map(|(n, d)| outline::Node::new(
        n.p + Vec2::new(d[0], d[1]),
        n.out.map(|(a, b)| (a + Vec2::new(d[2], d[3]), b + Vec2::new(d[4], d[5]))),
    )).collect())).collect()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Letter { pub path: String, pub board: Option<(f64, f64)> }

impl Default for Project {
    fn default() -> Self {
        Project {
            name: "Untitled".into(), designer: String::new(), mark: false, letters: BTreeMap::new(), thin: THIN.stem, heavy: HEAVY.stem, heights: Default::default(), spacing: 1.0,
            leave: BTreeSet::new(), italic: Default::default(), thin_trims: BTreeMap::new(), heavy_trims: BTreeMap::new(), sides: BTreeMap::new(),
            kerning: Kerning::default(), edits: BTreeMap::new(), thin_fixes: BTreeMap::new(), heavy_fixes: BTreeMap::new(),
            layers: BTreeMap::new(), parts: BTreeMap::new(), bare: BTreeSet::new(), corners: BTreeMap::new(), hands: BTreeMap::new(), serifs: Serifs::default(), traps: Traps::default(), edges: Edges::default(), without: BTreeMap::new(), own: BTreeMap::new(), width: 1.0, contrast: 1.0, mono: None, blocks: None,
            weights: WEIGHTS.iter().map(|w| w.1).collect(), widths: false, wanted: Wanted::default(), effects: Effects::default(), seen: Kind::Plain, made: [Kind::Plain].into(),
        }
    }
}

impl Project {
    /// Takes in new drawings. Letters already there are replaced, and what was decided about them stays,
    /// except points moved by hand on a drawing that is no longer the same. Those letters are returned.
    pub fn take(&mut self, d: &Drawings) -> Vec<char> { d.letters.iter().filter(|l| self.add(l)).map(|l| l.ch).collect() }

    pub fn add(&mut self, l: &Drawing) -> bool {
        let new = Letter { path: l.path.to_svg(), board: l.board.map(|b| (-b.y1, b.height())) };
        let changed = self.letters.get(&l.ch).is_some_and(|old| old.path != new.path);
        self.letters.insert(l.ch, new);
        changed && self.forget_points(l.ch)
    }

    /// The serifs a letter ends up with: its own, or everyone's, unless it goes without.
    pub fn serifs_of(&self, c: char) -> Serifs {
        let s = self.own.get(&c).and_then(|o| o.serifs).unwrap_or(self.serifs);
        Serifs { on: s.on && !self.without.get(&c).is_some_and(|w| w.serifs), ..s }
    }

    pub fn traps_of(&self, c: char) -> Traps {
        let t = self.own.get(&c).and_then(|o| o.traps).unwrap_or(self.traps);
        Traps { on: t.on && !self.without.get(&c).is_some_and(|w| w.traps), ..t }
    }

    pub fn edges_of(&self, c: char) -> Edges {
        let e = self.own.get(&c).and_then(|o| o.edges).unwrap_or(self.edges);
        Edges { on: e.on && !self.without.get(&c).is_some_and(|w| w.edges), ..e }
    }

    /// More room beside a letter, or less, in every weight. Where all are as wide it moves in its width instead.
    pub fn add_room(&mut self, c: char, left: f64, right: f64) {
        let s = self.sides.entry(c).or_default();
        if self.mono.is_some() { let d = left - right; s.left += d; s.right -= d; } else { s.left += left; s.right += right; }
        for v in [&mut s.left, &mut s.right] { *v = (*v * 100.0).round() / 100.0; }
        if *s == Side::default() { self.sides.remove(&c); }
    }

    /// Back to the drawing. Says whether there was anything to forget.
    pub fn forget_points(&mut self, c: char) -> bool {
        self.corners.remove(&c);
        self.hands.remove(&c);
        let edited = self.edits.remove(&c).is_some();
        let (a, b) = (self.thin_fixes.remove(&c).is_some(), self.heavy_fixes.remove(&c).is_some());
        edited || a || b
    }
    /// The points of a letter moved here, with their corners.
    pub fn drawing(&self, c: char) -> Option<Outline> {
        let mut o = outline::from_path(&BezPath::from_svg(self.edits.get(&c)?).ok()?);
        if let Some(k) = self.corners.get(&c) { outline::set_corners(&mut o, k); }
        if let Some(k) = self.hands.get(&c) { outline::set_hands(&mut o, k); }
        Some(o)
    }
    pub fn draw(&mut self, c: char, o: &[Contour]) {
        self.edits.insert(c, outline::path(o).to_svg());
        let k = outline::corners(o);
        if k.is_empty() { self.corners.remove(&c); } else { self.corners.insert(c, k); }
        let k = outline::hands(o);
        if k.is_empty() { self.hands.remove(&c); } else { self.hands.insert(c, k); }
    }

    /// Takes a letter's drawing away for good. One made from numbers can only be put away.
    pub fn drop_drawing(&mut self, c: char) {
        self.letters.remove(&c);
        self.forget_points(c);
        if self.blocks.is_some() { self.bare.insert(c); } else { self.bare.remove(&c); }
    }

    /// Begins several letters joined into one, or another form of one, from the letters there are.
    pub fn begin_form(&mut self, f: &Family, c: char) -> Result<(), String> {
        let from = names::parts(c).unwrap_or_else(|| vec![names::plain(c)]);
        if let Some(k) = from.iter().find(|k| f.glyphs.get(k).is_none_or(|g| g.masters[1].outline.is_empty())) { return Err(format!("Draw {k} first.")); }
        self.forget_form(c);
        let mut x = 0.0;
        let mut layers = vec![];
        for (i, k) in from.iter().enumerate() {
            let g = &f.glyphs[k];
            // A built one has no drawing of its own.
            let o = if g.built { &g.masters[1].outline } else { &g.plain[1] };
            layers.push(Layer::new(names::label(*k), &outline::map(o, |p| p + Vec2::new(x + g.shift[1], 0.0)), Mode::Add));
            x += g.masters[1].advance + from.get(i + 1).map_or(0.0, |n| f.kern(*k, *n, 400.0));
        }
        let start = outline::bounds(&layers[0].outline()).map_or(0.0, |b| b.x0);
        for l in &mut layers { let o = outline::map(&l.outline(), |p| p - Vec2::new(start, 0.0)); l.set(&o); }
        self.layers.insert(c, layers);
        let (a, b) = (from[0], from[from.len() - 1]);
        let (l, r) = (self.sides.get(&a).map_or(0.0, |s| s.left), self.sides.get(&b).map_or(0.0, |s| s.right));
        if l != 0.0 || r != 0.0 { self.sides.insert(c, Side { left: l, right: r }); }
        if from.len() == 1 {
            if let Some(t) = self.thin_trims.get(&a).copied() { self.thin_trims.insert(c, t); }
            if let Some(t) = self.heavy_trims.get(&a).copied() { self.heavy_trims.insert(c, t); }
            if let Some(o) = self.own.get(&a).cloned() { self.own.insert(c, o); }
            if let Some(w) = self.without.get(&a).cloned() { self.without.insert(c, w); }
        }
        Ok(())
    }

    /// Takes a joined letter or another form away, with all that was decided about it.
    pub fn forget_form(&mut self, c: char) {
        self.letters.remove(&c); self.layers.remove(&c); self.bare.remove(&c); self.forget_points(c);
        self.thin_trims.remove(&c); self.heavy_trims.remove(&c); self.sides.remove(&c); self.own.remove(&c); self.without.remove(&c);
        let gone: Vec<String> = self.kerning.pairs().into_iter().filter(|k| k.contains(c)).cloned().collect();
        for k in gone { self.kerning.remove(&k); }
    }

    /// Takes the drawing apart: each outside a layer, and each hole one that cuts, under the layers there were.
    pub fn split(&mut self, c: char, drawing: &[Contour]) {
        let mut all: Vec<&Contour> = drawing.iter().collect();
        // A hole is smaller than what it is in, and an island smaller than its hole.
        all.sort_by(|a, b| b.area().abs().total_cmp(&a.area().abs()));
        let (mut shapes, mut holes) = (0, 0);
        let new: Vec<Layer> = all.into_iter().map(|k| {
            let hole = k.area() < 0.0;
            let n = if hole { &mut holes } else { &mut shapes };
            *n += 1;
            let name = if hole { "Hole" } else { "Shape" };
            Layer::new(if *n == 1 { name.into() } else { format!("{name} {n}") }, &[if hole { k.reversed() } else { k.clone() }], if hole { Mode::Cut } else { Mode::Add })
        }).collect();
        self.layers.entry(c).or_default().splice(0..0, new);
        self.bare.insert(c);
    }

    /// Makes the drawing and the layers seen on it one drawing. Guides and hidden layers stay as they are.
    pub fn flatten(&mut self, c: char, drawing: &[Contour]) {
        let Some(layers) = self.layers.get_mut(&c) else { return };
        let start = if self.bare.contains(&c) { vec![] } else { drawing.to_vec() };
        let size = if self.mark { FINE } else { CAP };
        let o = stack_as(start, layers, size, &Serifs::default(), &mut vec![], &mut vec![]);
        if o.is_empty() { return; }
        layers.retain(|l| !l.on || l.mode == Mode::Guide);
        if layers.is_empty() { self.layers.remove(&c); }
        self.bare.remove(&c);
        self.draw(c, &o);
    }

    /// These words as layers, a letter each, to go on from as a drawing. Gives back what the font doesn't have.
    pub fn write_mark(&mut self, f: &Family, words: &str, weight: f64) -> Vec<char> {
        let (there, lost): (Vec<char>, Vec<char>) = words.chars().filter(|c| !c.is_control()).partition(|c| f.glyphs.contains_key(c));
        let all = f.write(&there.into_iter().collect::<String>(), &Default::default());
        let layers = self.layers.entry(names::MARK).or_default();
        // Beside what is there already, with some room.
        let mut x = layers.iter().filter_map(|l| outline::bounds(&l.solid())).map(|b| b.x1 + 60.0).fold(0.0, f64::max);
        for (i, &c) in all.iter().enumerate() {
            let s = f.at(&f.glyphs[&c], weight);
            if x == 0.0 && i == 0 { x = -outline::bounds(&s.outline).map_or(0.0, |b| b.x0); }
            if !s.outline.is_empty() { layers.push(Layer { letter: Some(c), ..Layer::new(names::label(c), &outline::map(&s.outline, |p| p + Vec2::new(x, 0.0)), Mode::Add) }); }
            x += s.advance + all.get(i + 1).map_or(0.0, |n| f.kern(c, *n, weight));
        }
        if layers.is_empty() { self.layers.remove(&names::MARK); }
        lost.into_iter().filter(|c| !c.is_whitespace()).collect()
    }

    /// Nothing drawn and nothing to make letters from: only what was decided about the family.
    pub fn is_blank(&self) -> bool { self.letters.is_empty() && self.edits.is_empty() && self.layers.is_empty() && self.blocks.is_none() }
    pub fn save(&self) -> String { serde_json::to_string_pretty(self).expect("plain data") }
    pub fn open(text: &str) -> Result<Project, String> {
        let mut p: Project = serde_json::from_str(text).map_err(|_| "This isn’t a Gutenberg file, or it is damaged.")?;
        // The first logotypes kept a layer's letter only as its name.
        if p.mark { for l in p.layers.values_mut().flatten().filter(|l| l.letter.is_none()) { let mut c = l.name.chars(); l.letter = c.next().filter(|k| c.next().is_none() && k.is_alphanumeric()); } }
        Ok(p)
    }
}

/// One letter in one weight. The origin is on the baseline, at the left of its space.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shape { pub outline: Outline, pub advance: f64 }

#[derive(Clone, Debug)]
pub struct Glyph {
    pub ch: char,
    /// Extra Light, Regular, Black: the same points in all three.
    pub masters: [Shape; 3],
    /// Made from two others.
    pub built: bool,
    /// How far spacing moved each master sideways from where it was drawn.
    pub shift: [f64; 3],
    /// The masters before serifs, ink traps and spacing.
    pub plain: [Outline; 3],
}

impl Glyph {
    pub fn at(&self, weight: f64) -> Shape {
        let k = position(weight);
        let (other, f) = if k < 0.0 { (&self.masters[0], -k) } else { (&self.masters[2], k) };
        let base = &self.masters[1];
        let mix = |a: Point, b: Point| a.lerp(b, f);
        Shape {
            advance: base.advance + (other.advance - base.advance) * f,
            outline: base.outline.iter().zip(&other.outline).map(|(a, b)| Contour::of(a.nodes.iter().zip(&b.nodes).map(|(a, b)| outline::Node::new(
                mix(a.p, b.p),
                a.out.zip(b.out).map(|((a1, a2), (b1, b2))| (mix(a1, b1), mix(a2, b2))),
            )).collect())).collect(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Family { pub metrics: Metrics, pub glyphs: BTreeMap<char, Glyph>, /// What was set by hand, and what is suggested for the rest.
    pub kerning: Kerning, pub suggested: crate::suggest::Suggested, /// How far it leans, in degrees, when these are the italics.
    pub italic: Option<f64>, pub notes: Vec<String>, /// The Regular as it was drawn and edited, before layers and width.
    pub drawn: BTreeMap<char, Outline>,
    /// Only a logotype: small things in it count.
    mark: bool,
    /// The weights to make fonts of, by number.
    pub weights: Vec<u16>, pub wanted: Wanted, work: Work,
    /// The version its letters are shown and made in.
    pub kind: Kind, pub effects: Effects, /// How thick the thinner strokes are in the three masters.
    pub(crate) strokes: [f64; 3], versions: Versions }

/// Letters of a version, by letter and weight, each beside the plain one it was made from. Cutting shapes takes
/// too long to do again in every frame.
type Versions = std::sync::Arc<std::sync::Mutex<BTreeMap<(char, u64), (Outline, Shape)>>>;

/// What was found out on the way to a family, for the next one, which is mostly the same: while a point is
/// pulled there is a new family in every frame.
#[derive(Clone, Debug)]
struct Work { /// The drawings, lined up, and what there was to say about them.
    lined: (BTreeMap<char, Outline>, Vec<String>), /// Letters with layers, put together.
    stacked: BTreeMap<char, (Outline, Vec<String>)>, spacer: Spacer, /// What the layers of a logotype cover, each beside the layer.
    covers: Covers }
type Covers = Vec<(Layer, BezPath)>;

const FLAT_FEET: &str = "AFHIKLMNPRTXYhiklmnrxfv147EBDZz";
const FLAT_CAPS: &str = "HEFIKLTZXNMDBPR";
const LOWER_FLAT: &str = "xzvwuy";

impl Family {
    pub fn build(project: &Project) -> Option<Family> { Family::rebuild(project, None) }

    /// The same, taking letters over from an earlier family wherever nothing about them changed.
    pub fn rebuild(project: &Project, before: Option<(&Project, &Family)>) -> Option<Family> {
        if project.mark { return Family::rebuild_mark(project, before); }
        let before = before.filter(|b| !b.0.mark);
        let older = before.map(|b| b.1);
        let same_drawings = before.filter(|(p, _)| p.letters == project.letters);
        let lined = same_drawings.map_or_else(|| { let mut n = vec![]; (line_up(project, &mut n).unwrap_or_default(), n) }, |(_, f)| f.work.lined.clone());
        let (mut regular, mut notes) = lined.clone();
        // As drawn they have their own heights, and the font may have others.
        if project.heights != Default::default() && !regular.is_empty() { let (a, b) = { let m = measure(&regular); (m, project.heights.on(m)) }; for (c, o) in &mut regular { *o = refit(*c, o, &a, &b); } }
        for c in project.edits.keys() {
            if let Some(o) = same_drawings.filter(|(p, _)| p.edits.get(c) == project.edits.get(c) && p.corners.get(c) == project.corners.get(c)).and_then(|(_, f)| f.drawn.get(c)) { regular.insert(*c, o.clone()); continue; }
            let Some(o) = project.drawing(*c) else { continue };
            let o = outline::tidy(&outline::softened(&o), CAP);
            if !o.is_empty() { regular.insert(*c, o); }
        }
        // Letters from numbers fill the places where nothing was drawn, and bring their own weights.
        let made = project.blocks.as_ref().map(|b| b.make(project.thin, project.heavy)).unwrap_or_default();
        let mut own: BTreeMap<char, [Outline; 3]> = BTreeMap::new();
        // Of these the small ones have their height already.
        let (a, b) = { let m = Metrics { x_height: project.blocks.map_or(0.0, |b| b.x_height), ascender: CAP, cap: CAP, ..Metrics::default() }; (m, Metrics { x_height: m.x_height, descender: m.descender, ..project.heights.on(m) }) };
        for (c, all) in made {
            let all = all.map(|o| refit(c, &o, &a, &b));
            if regular.contains_key(&c) { continue; }
            regular.insert(c, all[1].clone());
            if !project.layers.get(&c).is_some_and(|l| l.iter().any(|l| l.on && l.mode != Mode::Guide)) { own.insert(c, all); }
        }
        let drawn = regular.clone();
        for c in &project.bare { regular.remove(c); own.remove(c); }
        let mut stacked = BTreeMap::new();
        for (c, layers) in &project.layers {
            let start = regular.remove(c).unwrap_or_default();
            let kept = before.filter(|(p, f)| p.layers.get(c) == Some(layers) && p.bare.contains(c) == project.bare.contains(c) && f.drawn.get(c) == drawn.get(c)).and_then(|(_, f)| f.work.stacked.get(c).cloned());
            let (o, said) = kept.unwrap_or_else(|| { let mut n = vec![]; (stack(start, layers, &mut n), n) });
            notes.extend(said.iter().cloned());
            if !o.is_empty() { regular.insert(*c, o.clone()); }
            stacked.insert(*c, (o, said));
        }
        if regular.is_empty() { return None; }
        let mut metrics = project.heights.on(measure(&regular));
        let (width, contrast) = (project.width.clamp(0.4, 2.0), project.contrast.clamp(0.15, 1.5));
        if width != 1.0 || contrast != 1.0 {
            for (c, o) in &mut regular { if !own.contains_key(c) { *o = resize(*c, o, &metrics, width, contrast); } }
            metrics = project.heights.on(measure(&regular));
        }
        let thin = THIN.to_stem(project.thin.clamp(0.3, 0.95));
        let heavy = HEAVY.to_stem(project.heavy.clamp(1.05, 3.0));
        let spacer = Spacer::new(&regular, &metrics);
        // With one width for all, wide letters are made to fit it.
        let most = project.mono.map(|w| w * 0.95 - if project.serifs.on { project.serifs.length * 2.0 } else { 0.0 });
        let fit = |o: &Outline| most.zip(outline::bounds(o)).map_or(1.0, |(m, b)| (m / b.width()).min(1.0));
        for (c, o) in &mut regular { let f = fit(o); if f < 0.995 && !own.contains_key(c) { *o = resize(*c, o, &metrics, f, 1.0); } }
        let mut glyphs = BTreeMap::new();
        // Outlines stay good while what shapes them is the same; details and spacing are quick to put on again.
        let before = before.filter(|(p, f)| {
            f.metrics == metrics && p.thin == project.thin && p.heavy == project.heavy && p.width == project.width && p.contrast == project.contrast && p.mono == project.mono && (p.mono.is_none() || p.serifs == project.serifs) && p.letters == project.letters && p.blocks == project.blocks
        });
        let bars = [thin.bars[1], 1.0, heavy.bars[1]].map(|b| b * metrics.bar);
        for (&ch, o) in &regular {
            let kept = before.and_then(|(p, f)| {
                let q = project;
                let same = p.bare.contains(&ch) == q.bare.contains(&ch) && p.edits.get(&ch) == q.edits.get(&ch) && p.corners.get(&ch) == q.corners.get(&ch) && p.layers.get(&ch) == q.layers.get(&ch) && p.thin_trims.get(&ch) == q.thin_trims.get(&ch) && p.heavy_trims.get(&ch) == q.heavy_trims.get(&ch)
                    && p.thin_fixes.get(&ch) == q.thin_fixes.get(&ch) && p.heavy_fixes.get(&ch) == q.heavy_fixes.get(&ch);
                // Letters with a note are built again, so that the note is too.
                let quiet = !q.thin_fixes.contains_key(&ch) && !q.heavy_fixes.contains_key(&ch);
                // What is joined takes its room from its letters, which may have changed.
                f.glyphs.get(&ch).filter(|g| same && quiet && !g.built && names::parts(ch).is_none())
            });
            if let (Some(g), Some((p, f))) = (kept, before) {
                // Not even its details or its room changed.
                if f.work.spacer == spacer && p.spacing == project.spacing && p.sides.get(&ch) == project.sides.get(&ch) && p.serifs_of(ch) == project.serifs_of(ch) && p.traps_of(ch) == project.traps_of(ch) && p.edges_of(ch) == project.edges_of(ch) { own.remove(&ch); glyphs.insert(ch, g.clone()); continue; }
            }
            let plain = match (kept, own.remove(&ch)) {
                (Some(g), _) => g.plain.clone(),
                (None, Some(all)) => all,
                (None, None) => {
                    let trim = |t: &BTreeMap<char, Trim>| t.get(&ch).copied().unwrap_or_default();
                    for (end, fix) in [("Extra Light", project.thin_fixes.get(&ch)), ("Black", project.heavy_fixes.get(&ch))] {
                        if fix.is_some_and(|f| f.len() != o.len() || f.iter().zip(o).any(|(f, c)| f.len() != c.len())) {
                            notes.push(format!("{}: its Regular has other points now, so the ones you moved in {end} no longer count.", names::label(ch)));
                        }
                    }
                    // Joined letters widen with weight as much as their letters do side by side, or they'd stand closer.
                    let beside = |k: usize| {
                        let g: Vec<&Glyph> = names::parts(ch)?.iter().map(|c| glyphs.get(c)).collect::<Option<_>>()?;
                        let wide = |k: usize| Some(g.iter().map(|g| g.masters[k].advance).sum::<f64>() - outline::bounds(&g[0].masters[k].outline)?.x0 - g[g.len() - 1].masters[k].advance + outline::bounds(&g[g.len() - 1].masters[k].outline)?.x1);
                        Some(wide(k)? - wide(1)?)
                    };
                    let end = |recipe: &Recipe, t: Trim, k: usize| {
                        let mut t = t;
                        let mut r = weigh(ch, o, &metrics, recipe, t);
                        if let (Some(d), Some(a), Some(b)) = (beside(k), outline::bounds(&r), outline::bounds(o)) { t.width += (b.width() + d - a.width()) / b.width(); r = weigh(ch, o, &metrics, recipe, t); }
                        let (Some(m), Some(a), Some(b)) = (most, outline::bounds(&r), outline::bounds(o)) else { return r };
                        if a.width() <= m + 1.0 { return r; }
                        weigh(ch, o, &metrics, recipe, Trim { width: t.width - (a.width() - m) / b.width(), ..t })
                    };
                    [apply(end(&thin, trim(&project.thin_trims), 0), project.thin_fixes.get(&ch)), o.clone(), apply(end(&heavy, trim(&project.heavy_trims), 2), project.heavy_fixes.get(&ch))]
                }
            };
            let raw = dress(ch, &plain, &metrics, bars, &project.serifs_of(ch), &project.traps_of(ch));
            let side = project.sides.get(&ch).copied().unwrap_or_default();
            // Joined letters begin and end like the ones they are made of.
            let (left, right) = match names::parts(ch).and_then(|p| Some((p[0], *p.last()?))).and_then(|(a, b)| Some((a, regular.get(&a)?, b, regular.get(&b)?))) {
                Some((a, p, b, q)) => (spacer.sides(a, p).0, spacer.sides(b, q).1),
                None => spacer.sides(ch, o),
            };
            let own = |k: f64, i: usize| {
                let f = project.spacing;
                // Room narrows with weight, but letters that overlap their neighbours keep doing so.
                let s = |v: f64| if v > 0.0 { v * k * f } else { v };
                // A serif takes most of its length out of the room beside the letter.
                let out = outline::bounds(&plain[i]).zip(outline::bounds(&raw[i])).map_or((0.0, 0.0), |(a, b)| (a.x0 - b.x0, b.x1 - a.x1));
                let give = |v: f64, out: f64| if out > 0.5 { (v - out * 0.72).max(v * 0.3).max(8.0 * f) } else { v };
                (give(s(left), out.0) + side.left, give(s(right), out.1) + side.right)
            };
            let mut sides = [own(thin.side, 0), own(1.0, 1), own(heavy.side, 2)];
            if let Some(w) = project.mono {
                // One width for all: each stands in its middle, moved by what was added by hand.
                for (s, o) in sides.iter_mut().zip(&raw) { let r = (w - outline::bounds(o).map_or(0.0, |b| b.width())) / 2.0; let d = (side.left - side.right) / 2.0; *s = (r + d, r - d); }
            }
            // A corner that is taken off leaves the letter where it was: its room is measured from before that.
            let sharp = std::array::from_fn::<_, 3, _>(|i| outline::bounds(&raw[i]));
            let raw = edge(raw, metrics.stem, bars, &project.edges_of(ch));
            for ((s, a), o) in sides.iter_mut().zip(sharp).zip(&raw) { if let Some((a, b)) = a.zip(outline::bounds(o)) { s.0 += b.x0 - a.x0; s.1 += a.x1 - b.x1; } }
            let shift = std::array::from_fn(|i| sides[i].0 - outline::bounds(&raw[i]).map_or(0.0, |b| b.x0));
            let mut sides = sides.into_iter();
            let masters = raw.map(|o| space(o, sides.next().unwrap()));
            glyphs.insert(ch, Glyph { ch, masters, built: false, shift, plain });
        }
        let gap = project.mono.map_or(spacer.counter * 0.95, |w| w / project.spacing);
        glyphs.entry(' ').or_insert_with(|| Glyph {
            ch: ' ', built: true, shift: [0.0; 3], plain: Default::default(), masters: (if project.mono.is_some() { [gap; 3] } else { [gap * 1.02, gap, gap * 0.96] }).map(|advance| Shape { outline: vec![], advance: advance * project.spacing }),
        });
        accents(&mut glyphs, &metrics);
        let strokes = [(thin.stem, bars[0]), (1.0, bars[1]), (heavy.stem, bars[2])].map(|(s, b)| (metrics.stem * s).min(b));
        // Those of the family before still count for every letter that is as it was.
        let versions = older.filter(|f| f.kind == project.seen && f.effects == project.effects && f.strokes == strokes).map(|f| f.versions.clone()).unwrap_or_default();
        let mut family = Family { mark: false, italic: None, kind: project.seen, effects: project.effects, strokes, versions, metrics, glyphs, kerning: Kerning::default(), suggested: older.map(|f| f.suggested.clone()).unwrap_or_default(), notes, drawn, weights: clean_weights(&project.weights), wanted: project.wanted, work: Work { lined, stacked, spacer, covers: vec![] } };
        family.kern_by(project);
        Some(family)
    }

    /// A logotype: its layers and what is done to every corner, with no weights, no room and no other letters.
    fn rebuild_mark(project: &Project, before: Option<(&Project, &Family)>) -> Option<Family> {
        let c = names::MARK;
        let before = before.filter(|b| b.0.mark);
        let drawn = project.drawing(c).map(|o| outline::tidy(&outline::softened(&o), FINE)).filter(|o| !o.is_empty());
        let layers = project.layers.get(&c).map_or(&[][..], |l| l);
        let kept = before.filter(|(p, f)| p.layers.get(&c) == project.layers.get(&c) && p.serifs_of(c) == project.serifs_of(c) && p.bare.contains(&c) == project.bare.contains(&c) && f.drawn.get(&c) == drawn.as_ref()).and_then(|(_, f)| Some((f.work.stacked.get(&c)?.clone(), f.work.covers.clone(), f.metrics)));
        let ((o, notes), covers, metrics) = kept.unwrap_or_else(|| {
            let serifs = project.serifs_of(c);
            let mut covers = before.filter(|b| b.0.serifs_of(c) == serifs).map(|b| b.1.work.covers.clone()).unwrap_or_default();
            let mut notes = vec![];
            let start = drawn.clone().filter(|_| !project.bare.contains(&c)).map(|o| details::serifed(None, &o, &serifs)).unwrap_or_default();
            let o = stack_as(start, layers, FINE, &serifs, &mut notes, &mut covers);
            covers.retain(|k| layers.contains(&k.0));
            let mut m = Metrics::default();
            // Stripes say nothing about how thick a stroke is.
            let solid: Vec<Outline> = layers.iter().filter(|l| l.on && l.mode == Mode::Add).map(Layer::solid).chain(drawn.clone()).collect();
            let solid: Vec<&Outline> = solid.iter().filter(|o| o.iter().map(Contour::len).sum::<usize>() < 200).collect();
            if let Some(s) = weight::stroke(&solid, true) { m.stem = s; }
            m.bar = weight::stroke(&solid, false).unwrap_or(m.stem).min(m.stem * 1.3);
            ((o, notes), covers, m)
        });
        if o.is_empty() { return None; }
        let plain = [o.clone(), o.clone(), o.clone()];
        let bars = [metrics.bar; 3];
        // Serifs are on the layers by now, where the letters are known and before anything is cut or filled.
        let traps = project.traps_of(c);
        let raw = if traps.on { dress(c, &plain, &metrics, bars, &Serifs::default(), &traps) } else { plain.clone() };
        let masters = edge(raw, metrics.stem, bars, &project.edges_of(c)).map(|outline| Shape { advance: outline::bounds(&outline).map_or(1.0, |b| b.x1.max(1.0)), outline });
        let strokes = [metrics.stem.min(metrics.bar); 3];
        let versions = before.map(|b| b.1).filter(|f| f.kind == project.seen && f.effects == project.effects && f.strokes == strokes).map(|f| f.versions.clone()).unwrap_or_default();
        Some(Family {
            mark: true, italic: None, kind: project.seen, effects: project.effects, strokes, versions, metrics,
            glyphs: [(c, Glyph { ch: c, masters, built: false, shift: [0.0; 3], plain })].into(),
            kerning: Kerning::default(), suggested: Default::default(), notes: notes.clone(), drawn: drawn.map(|o| (c, o)).into_iter().collect(), weights: vec![400], wanted: project.wanted,
            work: Work { lined: Default::default(), stacked: [(c, (o, notes))].into(), spacer: Spacer::new(&BTreeMap::new(), &metrics), covers },
        })
    }

    /// Takes the project's kerning, with suggestions beside it when it asks for them. Letters of one width have none.
    pub fn kern_by(&mut self, p: &Project) {
        if p.mark { return; }
        if p.kerning.auto && p.mono.is_none() { self.suggested.update(&self.glyphs, &self.metrics); self.kerning = self.suggested.beside(&p.kerning); } else { self.kerning = p.kerning.clone(); }
    }

    /// Before a pair is changed: what it had, so that every weight goes on from there.
    pub fn keep_pair(&self, k: &mut Kerning, key: &str) {
        if !k.auto || k.regular.contains_key(key) || k.by_hand.contains_key(key) { return; }
        if let Some((l, r)) = crate::kerning::letters(key) { k.regular.insert(key.into(), self.kern(l, r, 400.0)); }
    }

    /// The same family in another version.
    pub fn version(&self, kind: Kind) -> Family { Family { kind, versions: Default::default(), ..self.clone() } }

    /// Whether a version can be made. Around the many small shapes of a fine pattern it would take from seconds to
    /// a minute, and up to here it is a second at most.
    pub fn takes(&self, kind: Kind) -> bool { self.within(kind, 2500, 5000) }
    /// Whether it can be made again for every frame while something is pulled.
    pub fn quick(&self, kind: Kind) -> bool { self.within(kind, 400, 800) }
    fn within(&self, kind: Kind, block: usize, other: usize) -> bool {
        let most = match kind { Kind::Plain => return true, Kind::Block => block, _ => other };
        !self.mark || self.glyphs.values().map(|g| g.masters[1].outline.iter().map(Contour::len).sum::<usize>()).sum::<usize>() <= most
    }

    /// A letter as the font has it: in the version chosen.
    pub fn at(&self, g: &Glyph, weight: f64) -> Shape {
        let plain = g.at(weight);
        if self.kind == Kind::Plain || !self.takes(self.kind) { return plain; }
        let key = (g.ch, weight.to_bits());
        let known = |v: &BTreeMap<_, (Outline, Shape)>| v.get(&key).filter(|k| k.0 == plain.outline).map(|k| k.1.clone());
        // Its room can change without its shape.
        let room = self.effects.room(self.kind);
        let with = |s: Shape| Shape { advance: plain.advance + room.0 + room.1, ..s };
        if let Some(s) = self.versions.lock().ok().and_then(|v| known(&v)) { return with(s); }
        let k = position(weight);
        let stroke = self.strokes[1] + (self.strokes[if k < 0.0 { 0 } else { 2 }] - self.strokes[1]) * k.abs();
        let s = self.effects.on_as(self.kind, &plain, stroke, if self.mark { FINE } else { CAP });
        if let Ok(mut v) = self.versions.lock() { if v.len() > 4000 { v.clear(); } v.insert(key, (plain.outline.clone(), s.clone())); }
        with(s)
    }
    pub fn advance(&self, g: &Glyph, weight: f64) -> f64 {
        let (l, r) = self.effects.room(self.kind);
        let k = position(weight);
        g.masters[1].advance + (g.masters[if k < 0.0 { 0 } else { 2 }].advance - g.masters[1].advance) * k.abs() + if self.kind == Kind::Plain { 0.0 } else { l + r }
    }

    pub fn kern(&self, l: char, r: char, weight: f64) -> f64 { self.kerning.at(l, r, weight) }

    /// The letters to set for these words: joined where they are drawn joined, and in the forms that are asked for.
    pub fn write(&self, words: &str, forms: &BTreeSet<u8>) -> Vec<char> {
        let c: Vec<char> = words.chars().collect();
        let there = |c: &char| self.glyphs.get(c).is_some_and(|g| !g.masters[1].outline.is_empty());
        let mut out = vec![];
        let mut i = 0;
        while i < c.len() {
            // The longest first: ffi is not ff and an i.
            let (k, n) = [3, 2].into_iter().filter(|n| i + n <= c.len()).find_map(|n| names::joined(&c[i..i + n].iter().collect::<String>()).filter(there).map(|k| (k, n))).unwrap_or((c[i], 1));
            out.push(forms.iter().find_map(|f| names::another(k, *f).filter(there)).unwrap_or(k));
            i += n;
        }
        out
    }
    /// The forms that some letter has.
    pub fn forms(&self) -> BTreeSet<u8> { self.glyphs.values().filter(|g| !g.masters[1].outline.is_empty()).filter_map(|g| names::other(g.ch)).map(|o| o.1).collect() }

    /// What the family is to have and doesn't yet.
    pub fn missing(&self) -> Vec<char> { self.wanted.letters().into_iter().filter(|c| !self.glyphs.contains_key(c)).collect() }
}

impl Wanted {
    /// With accents it is what Portuguese and English text needs.
    pub fn letters(self) -> Vec<char> {
        let small = ('a'..='z').filter(|_| self != Wanted::Capitals);
        let accents = "ÁÂÃÀÇÉÊÍÓÔÕÚáâãàçéêíóôõú".chars().filter(|_| self == Wanted::Accents);
        ('A'..='Z').chain(small).chain('0'..='9').chain(".,:;!?-–'\"()/&".chars()).chain(accents).chain("€".chars()).collect()
    }
}

/// Wider or narrower, or with other bars, the stems staying as they are. In small steps, because slanted
/// strokes turn as they widen.
fn resize(ch: char, o: &Outline, m: &Metrics, width: f64, contrast: f64) -> Outline {
    let steps = ((width.ln().abs() / 0.09).max(contrast.ln().abs() / 0.35)).ceil().max(1.0);
    let (w, k) = (width.powf(1.0 / steps), contrast.powf(1.0 / steps));
    let same = Recipe { bars: [k; 3], diagonal: (1.0 + k) / 2.0, ..SAME };
    let mut m = *m;
    let mut o = o.clone();
    for _ in 0..steps as usize { o = weigh(ch, &o, &m, &same, Trim { stroke: 1.0, width: w }); m.bar *= k; }
    o
}

/// The number Sketch has for it.
fn number(m: Mode) -> i64 { match m { Mode::Add | Mode::Guide => 0, Mode::Cut => 1, Mode::Cross => 2, Mode::Except => 3 } }

/// Several shapes made into one, each put on what the ones before it came to.
pub fn merge(shapes: &[Outline], mode: Mode) -> Outline { merge_as(shapes, mode, CAP) }
/// The same, where `size` says what is too small to keep.
pub fn merge_as(shapes: &[Outline], mode: Mode, size: f64) -> Outline {
    let Some((first, rest)) = shapes.split_first() else { return vec![] };
    let all = rest.iter().fold(outline::path(first), |now, s| {
        let s = outline::path(s);
        // Nothing with something: there is nothing to work out.
        if now.elements().is_empty() { if matches!(mode, Mode::Cut | Mode::Cross) { now } else { s } } else if s.elements().is_empty() { if mode == Mode::Cross { s } else { now } } else { crate::sketch::combine(&now, &s, number(mode), &mut vec![]) }
    });
    outline::tidy(&outline::from_path(&all), size)
}

/// A letter's shapes, one over the other.
pub fn stack(start: Outline, layers: &[Layer], notes: &mut Vec<String>) -> Outline { stack_as(start, layers, CAP, &Serifs::default(), notes, &mut vec![]) }
/// The same for a logotype, where small things count.
pub fn stack_fine(start: Outline, layers: &[Layer], serifs: &Serifs) -> Outline { stack_as(start, layers, FINE, serifs, &mut vec![], &mut vec![]) }
/// The same, where `size` says what is too small to keep, and `covers` has what layers cover that was found before.
fn stack_as(start: Outline, layers: &[Layer], size: f64, serifs: &Serifs, notes: &mut Vec<String>, covers: &mut Covers) -> Outline {
    let mut now = outline::path(&start);
    let mut any = false;
    for l in layers.iter().filter(|l| l.on && l.mode != Mode::Guide) {
        let p = covers.iter().find(|k| k.0 == *l).map(|k| k.1.clone()).unwrap_or_else(|| { let o = if serifs.on && l.mode == Mode::Add { l.filled(l.serifed(serifs)) } else { l.shape() }; let p = outline::path(&outline::tidy(&o, size)); if size == FINE { covers.push((l.clone(), p.clone())); } p });
        if p.elements().is_empty() { continue; }
        now = if now.elements().is_empty() { if matches!(l.mode, Mode::Add | Mode::Except) { p } else { now } } else { crate::sketch::combine(&now, &p, number(l.mode), notes) };
        any = true;
    }
    if any { outline::tidy(&outline::from_path(&now), size) } else { start }
}

fn space(o: Outline, (left, right): (f64, f64)) -> Shape {
    let Some(b) = outline::bounds(&o) else { return Shape::default() };
    let shift = Vec2::new(left - b.x0, 0.0);
    Shape { outline: outline::map(&o, |p| p + shift), advance: (b.width() + left + right).max(1.0) }
}

/// Finds the baseline of every row, scales capitals to size and cleans the drawings.
fn line_up(project: &Project, notes: &mut Vec<String>) -> Option<BTreeMap<char, Outline>> {
    let mut raw: Vec<(char, Outline, Option<(f64, f64)>)> = project.letters.iter().filter_map(|(&c, l)| {
        let o = outline::from_path(&BezPath::from_svg(&l.path).ok()?);
        outline::bounds(&o)?;
        Some((c, o, l.board))
    }).collect();
    if raw.is_empty() { return None; }
    let tall = |c: char, o: &Outline| Some(names::plain(c)).filter(|c| c.is_uppercase() || c.is_ascii_digit() || "bdfhklt".contains(*c)).map(|_| outline::bounds(o).unwrap().height());
    let size = median(&mut raw.iter().filter_map(|(c, o, _)| tall(*c, o)).collect::<Vec<_>>())
        .or_else(|| median(&mut raw.iter().map(|r| outline::bounds(&r.1).unwrap().height() * 1.35).collect::<Vec<_>>()))?;

    // Letters with an artboard each share its bottom. Loose ones are sorted into rows by where they stand.
    let mut rows: Vec<Vec<usize>> = vec![];
    let mut boards = std::collections::HashMap::<(i64, i64), usize>::new();
    for r in &raw { if let Some(b) = r.2 { *boards.entry(key(b)).or_default() += 1; } }
    let own_board = |b: Option<(f64, f64)>| b.is_some_and(|b| boards[&key(b)] == 1) && boards.len() > 1;
    let single: Vec<usize> = (0..raw.len()).filter(|&i| own_board(raw[i].2)).collect();
    for &i in &single { let (bottom, _) = raw[i].2.unwrap(); raw[i].1 = outline::map(&raw[i].1, |p| Point::new(p.x, p.y - bottom)); }
    if !single.is_empty() { rows.push(single.clone()); }
    let mut loose: Vec<usize> = (0..raw.len()).filter(|i| !single.contains(i)).collect();
    let feet: Vec<f64> = raw.iter().map(|r| outline::bounds(&r.1).unwrap().y0).collect();
    let foot = |i: usize| feet[i];
    loose.sort_by(|&a, &b| foot(b).total_cmp(&foot(a)));
    // Sort by the feet of letters that stand on the line, then hand each of the others to the nearest line.
    let stands = |c: char| !"gjpqyQ,;ç´`ˆ˜¨^~'\"-–—*ªº“”‘’+=<>_@()[]{}|/\\¸".contains(names::plain(c));
    let mut lines: Vec<(f64, Vec<usize>)> = vec![];
    for &i in loose.iter().filter(|&&i| stands(raw[i].0)) {
        let y = foot(i);
        match lines.last_mut() { Some(l) if (l.0 - y).abs() < size * 0.25 => l.1.push(i), _ => lines.push((y, vec![i])) }
    }
    for &i in loose.iter().filter(|&&i| !stands(raw[i].0)) {
        let b = outline::bounds(&raw[i].1).unwrap();
        // How far a line is above the foot or below the head of this letter; zero when it runs through it.
        let away = |y: f64| if y > b.y1 { (y - b.y1) * 3.0 } else if y < b.y0 { b.y0 - y } else { 0.0 };
        match (0..lines.len()).min_by(|&p, &q| away(lines[p].0).total_cmp(&away(lines[q].0))) {
            Some(l) => lines[l].1.push(i),
            None => lines.push((b.y0, vec![i])),
        }
    }
    rows.extend(lines.into_iter().map(|l| l.1));

    for row in &rows {
        let level = |flat: bool| median(&mut row.iter().filter(|&&i| stands(raw[i].0) && (!flat || FLAT_FEET.contains(raw[i].0))).map(|&i| foot(i)).collect::<Vec<_>>());
        let base = level(true).or_else(|| level(false).map(|y| y + size * 0.012)).unwrap_or(0.0);
        for &i in row { raw[i].1 = outline::map(&raw[i].1, |p| Point::new(p.x, p.y - base)); }
    }
    // Signs in a row of their own have no letter to stand beside: they go where type puts them.
    for (c, o, _) in raw.iter_mut().filter(|r| !stands(r.0)) {
        let b = outline::bounds(o).unwrap();
        if b.center().y > -0.4 * size && b.center().y < 1.35 * size { continue; }
        let up = match names::plain(*c) {
            '¸' => -b.y1,
            ',' | ';' | '_' => 0.13 * size - b.y1,
            '\'' | '"' | '‘' | '’' | '“' | '”' | '*' | 'ª' | 'º' => size - b.y1,
            '´' | '`' | 'ˆ' | '˜' | '¨' | '^' | '~' => 0.84 * size - b.y0,
            '-' | '–' | '—' | '+' | '=' | '<' | '>' => 0.37 * size - b.center().y,
            'g' | 'p' | 'q' | 'y' | 'ç' => 0.75 * size - b.y1,
            _ => size * 0.45 - b.center().y,
        };
        *o = outline::map(o, |p| Point::new(p.x, p.y + up));
    }
    let head = |set: &str| median(&mut raw.iter().filter(|r| set.contains(r.0)).map(|r| outline::bounds(&r.1).unwrap().y1).collect::<Vec<_>>());
    let cap = head(FLAT_CAPS).or_else(|| head("ACGJOQSUVWY0123456789")).or_else(|| head("bdhkl").map(|v| v / 1.03)).or_else(|| head(LOWER_FLAT).map(|v| v / 0.73))
        .or_else(|| head("acemnorsu").map(|v| v / 0.74)).unwrap_or(size);
    if cap < 1.0 { notes.push("The letters are too small to read.".into()); return None; }
    let scale = Affine::scale(CAP / cap);
    Some(raw.into_iter().filter_map(|(c, o, _)| {
        let o = outline::tidy(&outline::map(&o, |p| scale * p), CAP);
        // Each letter starts at zero, so that shapes laid over it have something to go by.
        let x = outline::bounds(&o)?.x0;
        Some((c, outline::map(&o, |p| Point::new(p.x - x, p.y))))
    }).collect())
}

fn key(b: (f64, f64)) -> (i64, i64) { ((b.0 * 10.0) as i64, (b.1 * 10.0) as i64) }

fn measure(g: &BTreeMap<char, Outline>) -> Metrics {
    let edge = |set: &str, top: bool| median(&mut set.chars().filter_map(|c| g.get(&c)).filter_map(|o| outline::bounds(o)).map(|b| if top { b.y1 } else { b.y0 }).collect::<Vec<_>>());
    let cap = edge(FLAT_CAPS, true).unwrap_or(CAP);
    let pick = |set: &str| set.chars().filter_map(|c| g.get(&c)).collect::<Vec<_>>();
    let all = || g.values().collect::<Vec<_>>();
    let stem = weight::stroke(&pick("nmhurHNILEFidlo"), true).or_else(|| weight::stroke(&all(), true)).unwrap_or(85.0);
    let bar = weight::stroke(&pick("oeozHETFLAcD"), false).or_else(|| weight::stroke(&all(), false)).unwrap_or(stem * 0.87);
    Metrics {
        x_height: edge(LOWER_FLAT, true).or_else(|| edge("nmrpaeocs", true)).unwrap_or(cap * 0.73),
        cap, ascender: edge("bdhkl", true).unwrap_or(cap * 1.03), descender: edge("pqgy", false).unwrap_or(-cap * 0.28),
        stem, bar: bar.min(stem * 1.3),
    }
}

/// Spacing by eye, in numbers: a straight side gets a share of the room inside n (or H), and a side
/// that leaves white beside it, like o or T, gives part of that white back.
#[derive(Clone, Debug, PartialEq)]
struct Spacer { counter: f64, capital: f64, x: f64, cap: f64 }

impl Spacer {
    fn new(g: &BTreeMap<char, Outline>, m: &Metrics) -> Spacer {
        let inner = |set: &str, h: f64| set.chars().filter_map(|c| g.get(&c)).find_map(|o| {
            let r = Ink::new(o).runs(h, true);
            (r.len() == 2).then(|| r[1].0 - r[0].1)
        });
        let counter = inner("nhuo", m.x_height * 0.4).unwrap_or(m.x_height * 0.5);
        Spacer { counter, capital: inner("HNUDO", m.cap * 0.3).unwrap_or(counter * 1.38), x: m.x_height, cap: m.cap }
    }

    fn sides(&self, c: char, o: &Outline) -> (f64, f64) {
        let c = names::plain(c);
        let Some(b) = outline::bounds(o) else { return (0.0, 0.0) };
        if b.y1 < self.x * 0.5 || b.y0 > self.x * 0.5 || c == '-' { let s = (self.counter * 0.24).round(); return (s, s); }
        let big = c.is_uppercase() || c.is_ascii_digit() || "&?!/()€$%#@".contains(c);
        // Fitted on both sides of every letter in eight open families: off by 3% of the counter on average.
        let (room, top, deep, full, back) = if big { (self.capital, self.cap, 0.10, 0.257, 0.215) } else { (self.counter, self.x, 0.18, 0.301, 0.296) };
        let deep = deep * top;
        let ink = Ink::new(o);
        let n = 24;
        let (mut l, mut r) = (0.0, 0.0);
        for k in 0..n {
            let runs = ink.runs((k as f64 + 0.5) / n as f64 * top, true);
            let (a, z) = match (runs.first(), runs.last()) { (Some(a), Some(z)) => (a.0 - b.x0, b.x1 - z.1), _ => (deep, deep) };
            l += a.min(deep) / deep / n as f64;
            r += z.min(deep) / deep / n as f64;
        }
        let more = if c.is_ascii_digit() { 0.035 } else if "AVYKW".contains(c) { -0.03 } else { 0.0 };
        let give = |white: f64| (room * (full + more - back * white)).round();
        (give(l), give(r))
    }
}

/// Builds ç, ã, é and the others from the letter and the accent, where they weren't drawn. In its other forms too:
/// who asks for a second a means the one in ã as well.
fn accents(glyphs: &mut BTreeMap<char, Glyph>, m: &Metrics) {
    let forms: Vec<u8> = (1..=names::SWASH).filter(|n| glyphs.keys().any(|c| names::other(*c).is_some_and(|o| o.1 == *n))).collect();
    let all = names::BUILT.iter().copied().chain(forms.iter().flat_map(|n| names::BUILT.iter().filter_map(|&(ch, base, mark)| Some((names::another(ch, *n)?, names::another(base, *n)?, mark)))));
    for (ch, base, mark) in all {
        if glyphs.contains_key(&ch) { continue; }
        let Some(mark) = names::accent(mark, |c| glyphs.contains_key(&c)) else { continue };
        let Some(base) = glyphs.get(&base) else { continue };
        let mark = &glyphs[&mark];
        // An i loses its dot: the contours above the x-height, decided once so that all weights agree.
        let kept: Vec<usize> = (0..base.masters[1].outline.len()).filter(|&i| names::plain(base.ch) != 'i' || base.masters[1].outline[i].bounds().y0 < m.x_height * 0.9).collect();
        let masters = std::array::from_fn(|k| {
            let (b, a) = (&base.masters[k], &mark.masters[k]);
            let mut o: Outline = kept.iter().map(|&i| b.outline[i].clone()).collect();
            let (Some(bb), Some(ab)) = (outline::bounds(&o), outline::bounds(&a.outline)) else { return b.clone() };
            let x = bb.center().x - ab.center().x;
            let y = if matches!(names::plain(ch), 'ç' | 'Ç') { bb.y0 - ab.y1 + 2.0 } else {
                let room = m.x_height * if names::plain(base.ch).is_uppercase() { 0.10 } else { 0.16 } * [1.05, 1.0, 0.66][k];
                bb.y1 + room - ab.y0
            };
            o.extend(a.outline.iter().map(|c| c.map(|p| p + Vec2::new(x, y))));
            Shape { outline: o, advance: b.advance }
        });
        glyphs.insert(ch, Glyph { ch, masters, built: true, shift: [0.0; 3], plain: Default::default() });
    }
}

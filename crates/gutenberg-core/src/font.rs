//! Font files: one TTF per weight, and one variable TTF with all of them.

use crate::family::{position, Family, Glyph, Shape, UPM, WEIGHTS};
use crate::kerning::letters;
use crate::names;
use kurbo::{cubics_to_quadratic_splines, BezPath, Point};
use write_fonts::tables::{
    avar::{Avar, AxisValueMap, SegmentMaps}, cmap::Cmap, fvar::{AxisInstanceArrays, Fvar, InstanceRecord, VariationAxisRecord},
    glyf::{GlyfLocaBuilder, Glyph as Glyf, SimpleGlyph}, gvar::{GlyphDelta, GlyphDeltas, GlyphVariations, Gvar, Tent}, gpos::{builders::{PairPosBuilder, ValueRecordBuilder}, Gpos, PositionLookup}, head::Head, hhea::Hhea, hmtx::{Hmtx, LongMetric},
    gdef::Gdef,
    gsub::{builders::{AlternateSubBuilder, LigatureSubBuilder, SingleSubBuilder}, Gsub, SubstitutionLookup},
    layout::{builders::{Builder, DeviceOrDeltas, LookupBuilder}, Feature, FeatureList, FeatureRecord, LangSys, Lookup, LookupFlag, LookupList, Script, ScriptList, ScriptRecord},
    maxp::Maxp, name::{Name, NameRecord}, os2::Os2, post::Post,
    variations::{common_builder::RemapVarStore, ivs_builder::VariationStoreBuilder, RegionAxisCoordinates, VariationRegion},
    stat::{AxisRecord, AxisValue, AxisValueTableFlags, Stat},
};
use write_fonts::types::{F2Dot14, FWord, Fixed, GlyphId, GlyphId16, NameId, Tag, UfWord};
use write_fonts::{FontBuilder, OffsetMarker};

type Error = String;
fn bad(e: impl std::fmt::Display) -> Error { format!("The font couldn’t be written: {e}") }

/// The same quadratic points for every shape given, or the weights couldn't be mixed.
fn quads(shapes: &[&Shape]) -> Result<Vec<BezPath>, Error> {
    let mut paths = vec![BezPath::new(); shapes.len()];
    for ci in 0..shapes[0].outline.len() {
        let cs: Vec<_> = shapes.iter().map(|s| &s.outline[ci]).collect();
        // TrueType wants its outsides clockwise.
        let cs: Vec<_> = cs.iter().map(|c| c.reversed()).collect();
        for (p, c) in paths.iter_mut().zip(&cs) { p.move_to(c.nodes[0].p.round()); }
        for i in 0..cs[0].len() {
            if cs[0].is_line(i) {
                for (p, c) in paths.iter_mut().zip(&cs) { p.line_to(c.seg(i).p3.round()); }
                continue;
            }
            let segs: Vec<_> = cs.iter().map(|c| c.seg(i)).collect();
            let splines = cubics_to_quadratic_splines(&segs, 0.6).ok_or_else(|| bad("a curve is too complex"))?;
            for ((p, s), seg) in paths.iter_mut().zip(&splines).zip(&segs) {
                let q: Vec<Point> = s.points().iter().map(|p| p.round()).collect();
                for k in 1..q.len() - 1 {
                    let end = if k == q.len() - 2 { seg.p3.round() } else { q[k].midpoint(q[k + 1]) };
                    p.quad_to(q[k], end);
                }
            }
        }
        for p in paths.iter_mut() { p.close_path(); }
    }
    Ok(paths)
}

struct Cut { glyphs: Vec<SimpleGlyph>, advance: f64 }

fn cut(shapes: &[&Shape]) -> Result<Vec<Cut>, Error> {
    let advances = shapes.iter().map(|s| s.advance.round());
    if shapes[0].outline.is_empty() { return Ok(advances.map(|advance| Cut { glyphs: vec![], advance }).collect()); }
    let paths = quads(shapes)?;
    let glyphs = SimpleGlyph::interpolatable_glyphs_from_bezpaths(&paths).map_err(|e| bad(format!("{e:?}")))?;
    Ok(glyphs.into_iter().zip(advances).map(|(g, advance)| Cut { glyphs: vec![g], advance }).collect())
}

/// A box with a hole, for what the font doesn't have.
fn notdef(f: &Family) -> Shape {
    let (h, s) = (f.metrics.cap, 50.0);
    let mut p = BezPath::new();
    for (x0, y0, x1, y1) in [(60.0, 0.0, 460.0, h), (60.0 + s, s, 460.0 - s, h - s)] {
        p.move_to((x0, y0)); p.line_to((x1, y0)); p.line_to((x1, y1)); p.line_to((x0, y1)); p.close_path();
    }
    Shape { outline: crate::outline::tidy(&crate::outline::from_path(&p), h), advance: 520.0 }
}

pub struct Info<'a> { pub name: &'a str, pub designer: &'a str }

/// One weight, 200 to 900, as a TTF.
pub fn fixed(f: &Family, info: &Info, weight: u16) -> Result<Vec<u8>, Error> { write(f, info, Some(weight)) }
/// Every weight of the family in one TTF. With a single weight there is nothing to vary, so it is a plain font.
/// Only the plain version can be: the others have other points in each weight.
pub fn variable(f: &Family, info: &Info) -> Result<Vec<u8>, Error> { write(f, info, if let [one] = f.weights[..] { Some(one) } else { None }) }

/// From the lightest to the heaviest weight of a family. A variable font starts at the Regular, or as near to it as it goes.
struct Range { low: u16, home: u16, high: u16 }

impl Range {
    fn of(f: &Family) -> Range {
        let (low, high) = (f.weights.first().copied().unwrap_or(400), f.weights.last().copied().unwrap_or(400));
        Range { low, home: 400.clamp(low, high), high }
    }
    /// The eight weights that fall inside, chosen or not: between them the mix changes pace.
    fn stops(&self) -> Vec<u16> { WEIGHTS.iter().map(|w| w.1).filter(|w| (self.low..=self.high).contains(w)).collect() }
    /// From -1 to 1, evenly by number.
    fn even(&self, w: u16) -> f64 { self.share(w, |w| w as f64) }
    /// The same by how much of the change a weight takes.
    fn mixed(&self, w: u16) -> f64 { self.share(w, |w| position(w as f64)) }
    fn share(&self, w: u16, at: impl Fn(u16) -> f64) -> f64 {
        let d = at(w) - at(self.home);
        match w.cmp(&self.home) { std::cmp::Ordering::Less => d / (at(self.home) - at(self.low)), std::cmp::Ordering::Equal => 0.0, std::cmp::Ordering::Greater => d / (at(self.high) - at(self.home)) }
    }
}
pub fn woff2(ttf: &[u8]) -> Result<Vec<u8>, Error> { ttf2woff2::encode(ttf, ttf2woff2::BrotliQuality::default()).map_err(bad) }

/// Letters, digits and spaces; a font's PostScript name takes nothing else.
pub fn file_name(name: &str) -> String {
    let s: String = name.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    if s.is_empty() { "Untitled".into() } else { s }
}

fn spaced(style: &str) -> String {
    match style { "ExtraLight" => "Extra Light".into(), "SemiBold" => "Semi Bold".into(), "ExtraBold" => "Extra Bold".into(), s => s.into() }
}

fn write(f: &Family, info: &Info, weight: Option<u16>) -> Result<Vec<u8>, Error> {
    if weight.is_none() && f.kind != crate::effect::Kind::Plain { return Err(bad("only the plain version can be variable")); }
    let range = Range::of(f);
    let number = weight.unwrap_or(range.home);
    let style = WEIGHTS.iter().find(|w| w.1 == number).map_or("Regular", |w| w.0);
    let italic = f.italic.is_some();
    let slope = f.italic.unwrap_or(0.0);
    let blank = notdef(f);
    // .notdef first, then by code point.
    let glyphs: Vec<(Option<char>, &Glyph)> = f.glyphs.iter().map(|(c, g)| (Some(*c), g)).collect();
    let mut cuts: Vec<Vec<Cut>> = vec![];
    if weight.is_some() {
        cuts.push(cut(&[&blank])?);
        for (_, g) in &glyphs { cuts.push(cut(&[&f.at(g, number as f64)])?); }
    } else {
        cuts.push(cut(&[&blank, &blank, &blank])?);
        for (_, g) in &glyphs { cuts.push(cut(&[&g.at(range.home as f64), &g.at(range.low as f64), &g.at(range.high as f64)])?); }
    }

    let mut builder = GlyfLocaBuilder::new();
    let mut metrics = vec![];
    let (mut points, mut contours) = (0, 0);
    let mut all = kurbo::Rect::new(0.0, 0.0, 0.0, 0.0);
    let (mut min_l, mut min_r, mut wide) = (i16::MAX, i16::MAX, 0);
    let mut unused = vec![];
    for c in &cuts {
        let c = &c[0];
        let advance = c.advance as u16;
        wide = wide.max(advance);
        let left = match c.glyphs.first() {
            Some(g) => {
                builder.add_glyph(g).map_err(bad)?;
                let b = g.bbox;
                all = all.union(kurbo::Rect::new(b.x_min.into(), b.y_min.into(), b.x_max.into(), b.y_max.into()));
                points = points.max(g.contours.iter().map(|c| c.len()).sum::<usize>());
                contours = contours.max(g.contours.len());
                min_l = min_l.min(b.x_min);
                min_r = min_r.min(advance as i16 - b.x_max);
                b.x_min
            }
            None => { builder.add_glyph(&Glyf::Empty).map_err(bad)?; 0 }
        };
        unused.push(left);
        metrics.push(LongMetric::new(advance, left));
    }
    let (glyf, loca, loca_format) = builder.build();
    let count = cuts.len() as u16;
    let m = &f.metrics;
    let up = (all.y1.max(m.ascender) + 20.0).round().max(900.0) as i16;
    let down = (all.y0.min(m.descender) - 10.0).round().min(-220.0) as i16;

    let head = Head {
        font_revision: Fixed::from_f64(0.1), units_per_em: UPM as u16, flags: write_fonts::tables::head::Flags::from_bits_truncate(0b11),
        x_min: all.x0 as i16, y_min: all.y0 as i16, x_max: all.x1 as i16, y_max: all.y1 as i16,
        mac_style: write_fonts::tables::head::MacStyle::from_bits_truncate((number == 700) as u16 | (italic as u16) << 1),
        lowest_rec_ppem: 6, index_to_loc_format: loca_format as i16, ..Default::default()
    };
    let hhea = Hhea {
        ascender: FWord::new(up), descender: FWord::new(down), line_gap: FWord::new(0), advance_width_max: UfWord::new(wide),
        min_left_side_bearing: FWord::new(min_l), min_right_side_bearing: FWord::new(min_r), x_max_extent: FWord::new(all.x1 as i16),
        caret_slope_rise: if italic { 1000 } else { 1 }, caret_slope_run: (slope.to_radians().tan() * 1000.0).round() as i16, caret_offset: 0, number_of_h_metrics: count,
    };
    let maxp = Maxp {
        num_glyphs: count, max_points: Some(points as u16), max_contours: Some(contours as u16), max_composite_points: Some(0), max_composite_contours: Some(0),
        max_zones: Some(2), max_twilight_points: Some(0), max_storage: Some(0), max_function_defs: Some(0), max_instruction_defs: Some(0), max_stack_elements: Some(0),
        max_size_of_instructions: Some(0), max_component_elements: Some(0), max_component_depth: Some(0),
    };
    let cmap = Cmap::from_mappings(glyphs.iter().enumerate().filter_map(|(i, (c, _))| {
        // Joined letters and other forms are reached by rules. Five of them have a character from older days as well.
        let c = c.unwrap();
        if !names::is_form(c) { return Some((i, c)); }
        let old = ["ff", "fi", "fl", "ffi", "ffl"].iter().position(|s| names::joined(s) == Some(c))?;
        char::from_u32(0xFB00 + old as u32).filter(|c| !f.glyphs.contains_key(c)).map(|c| (i, c))
    }).flat_map(|(i, c)| {
        let also = match c { ' ' => Some('\u{a0}'), '-' => Some('\u{ad}'), _ => None };
        std::iter::once(c).chain(also.filter(|a| !f.glyphs.contains_key(a))).map(move |c| (c, GlyphId::new(i as u32 + 1)))
    })).map_err(bad)?;
    let codes = || f.glyphs.keys().filter(|c| !names::is_form(**c)).map(|c| *c as u32);
    let average = metrics.iter().map(|m| m.advance as u32).sum::<u32>() / count as u32;
    let selection = match weight { Some(700) => 0b10_0000, _ if number == 400 && !italic => 0b100_0000, _ => 0 } | 0b1000_0000 | italic as u16;
    let r = |v: f64| v.round() as i16;
    let os2 = Os2 {
        x_avg_char_width: average as i16, us_weight_class: number, us_width_class: 5, fs_type: 0,
        y_subscript_x_size: 650, y_subscript_y_size: 600, y_subscript_x_offset: 0, y_subscript_y_offset: 75,
        y_superscript_x_size: 650, y_superscript_y_size: 600, y_superscript_x_offset: 0, y_superscript_y_offset: 350,
        y_strikeout_size: r(m.bar), y_strikeout_position: r(m.x_height * 0.6),
        ul_unicode_range_1: 0b11, ul_code_page_range_1: Some(1), ul_code_page_range_2: Some(0), ach_vend_id: Tag::new(b"KRLI"),
        fs_selection: write_fonts::tables::os2::SelectionFlags::from_bits_truncate(selection),
        us_first_char_index: codes().min().unwrap_or(32).min(0xffff) as u16, us_last_char_index: codes().max().unwrap_or(32).max(0xa0).min(0xffff) as u16,
        s_typo_ascender: up, s_typo_descender: down, s_typo_line_gap: 0, us_win_ascent: up as u16, us_win_descent: (-down) as u16,
        sx_height: Some(r(m.x_height)), s_cap_height: Some(r(m.cap)), us_default_char: Some(0), us_break_char: Some(32), us_max_context: Some(f.glyphs.keys().filter_map(|c| names::parts(*c)).map(|p| p.len() as u16).fold(2, u16::max)),
        ..Default::default()
    };
    let order: Vec<String> = std::iter::once(".notdef".to_string()).chain(f.glyphs.keys().map(|c| names::of(*c))).collect();
    let mut post = Post::new_v2(order.iter().map(String::as_str));
    post.italic_angle = Fixed::from_f64(-slope);
    post.underline_position = FWord::new(-120);
    post.underline_thickness = FWord::new(r(m.bar));

    // Names. The old pair (1, 2) allows only Regular and Bold, so the others put their weight in the family.
    let family = if info.name.trim().is_empty() { "Untitled" } else { info.name.trim() };
    let ps = file_name(family);
    let basic = matches!(number, 400 | 700);
    // Beside each weight its italic. The Regular's is only called Italic.
    let called = |w: &str| match (italic, w) { (false, w) => spaced(w), (true, "Regular") => "Italic".into(), (true, w) => format!("{} Italic", spaced(w)) };
    let short: String = called(style).chars().filter(|c| *c != ' ').collect();
    let mut texts: Vec<(u16, String)> = vec![
        (1, if basic { family.into() } else { format!("{family} {}", spaced(style)) }), (2, match (number, italic) { (700, true) => "Bold Italic", (700, false) => "Bold", (_, true) => "Italic", _ => "Regular" }.into()),
        (3, format!("0.1;{ps}-{short}")), (4, if number == 400 && !italic { family.to_string() } else { format!("{family} {}", called(style)) }), (5, "Version 0.100".into()), (6, format!("{ps}-{short}")),
    ];
    if !info.designer.trim().is_empty() { texts.push((9, info.designer.trim().into())); }
    if !basic { texts.push((16, family.into())); texts.push((17, called(style))); }

    let mut font = FontBuilder::new();
    if weight.is_none() {
        texts.push((25, format!("{ps}{}", if italic { "Italic" } else { "" })));
        texts.push((256, "Weight".into()));
        let chosen: Vec<_> = WEIGHTS.iter().filter(|w| f.weights.contains(&w.1)).collect();
        for (i, w) in chosen.iter().enumerate() { texts.push((257 + i as u16, called(w.0))); }
        // In a list of what a family has, the weight and the slant are said apart.
        if italic { texts.push((280, "Italic".into())); for (i, w) in chosen.iter().enumerate() { texts.push((281 + i as u16, spaced(w.0))); } }
        let wght = Tag::new(b"wght");
        let axis = VariationAxisRecord { axis_tag: wght, min_value: Fixed::from_i32(range.low.into()), default_value: Fixed::from_i32(range.home.into()), max_value: Fixed::from_i32(range.high.into()), flags: 0, axis_name_id: NameId::new(256) };
        let instances = chosen.iter().enumerate().map(|(i, w)| InstanceRecord { subfamily_name_id: NameId::new(257 + i as u16), flags: 0, coordinates: vec![Fixed::from_i32(w.1 as i32)], post_script_name_id: None }).collect();
        font.add_table(&Fvar::new(AxisInstanceArrays::new(vec![axis], instances))).map_err(bad)?;
        let mut maps: Vec<(f64, f64)> = range.stops().into_iter().map(|w| (range.even(w), range.mixed(w))).collect();
        // Both ends have to be there, also on a side where the family has no weights.
        if range.low == range.home { maps.insert(0, (-1.0, -1.0)); }
        if range.high == range.home { maps.push((1.0, 1.0)); }
        let maps = maps.into_iter().map(|(a, b)| AxisValueMap::new(F2Dot14::from_f32(a as f32), F2Dot14::from_f32(b as f32))).collect();
        font.add_table(&Avar::new(vec![SegmentMaps::new(maps)])).map_err(bad)?;
        let mut values = chosen.iter().enumerate().map(|(i, w)| {
            let flags = if w.1 == 400 { AxisValueTableFlags::ELIDABLE_AXIS_VALUE_NAME } else { AxisValueTableFlags::empty() };
            OffsetMarker::new(AxisValue::format_1(0, flags, NameId::new(if italic { 281 } else { 257 } + i as u16), Fixed::from_i32(w.1 as i32)))
        }).collect::<Vec<_>>();
        let mut axes = vec![AxisRecord::new(wght, NameId::new(256), 0)];
        if italic { axes.push(AxisRecord::new(Tag::new(b"ital"), NameId::new(280), 1)); values.push(OffsetMarker::new(AxisValue::format_1(1, AxisValueTableFlags::empty(), NameId::new(280), Fixed::from_i32(1)))); }
        let stat = Stat { design_axes: axes.into(), offset_to_axis_values: Some(values).into(), elided_fallback_name_id: Some(NameId::new(if basic { 2 } else { 17 })) };
        font.add_table(&stat).map_err(bad)?;
        let variations = cuts.iter().enumerate().map(|(i, c)| {
            let all = |c: &Cut| -> Vec<(i32, i32)> {
                let mut p: Vec<(i32, i32)> = c.glyphs.iter().flat_map(|g| g.contours.iter().flat_map(|k| k.iter().map(|p| (p.x as i32, p.y as i32)))).collect();
                // The four phantom points: the second is the advance.
                p.extend([(0, 0), (c.advance as i32, 0), (0, 0), (0, 0)]);
                p
            };
            let base = all(&c[0]);
            let deltas = [(1, -1.0), (2, 1.0)].iter().filter_map(|&(k, peak)| {
                let d: Vec<GlyphDelta> = base.iter().zip(all(&c[k])).map(|(a, b)| GlyphDelta::required((b.0 - a.0) as i16, (b.1 - a.1) as i16)).collect();
                d.iter().any(|d| d.x != 0 || d.y != 0).then(|| GlyphDeltas::new(vec![Tent::new(F2Dot14::from_f32(peak), None)], d))
            }).collect();
            GlyphVariations::new(GlyphId::new(i as u32), deltas)
        }).collect();
        font.add_table(&Gvar::new(variations, 1).map_err(|e| bad(format!("{e:?}")))?).map_err(bad)?;
    }
    if let Some(gsub) = forms(f) { font.add_table(&gsub).map_err(bad)?; }
    if let Some((gpos, gdef)) = kerning(f, weight) {
        font.add_table(&gpos).map_err(bad)?;
        if let Some(gdef) = gdef { font.add_table(&gdef).map_err(bad)?; }
    }
    texts.sort();
    let records = texts.into_iter().map(|(id, s)| NameRecord::new(3, 1, 0x409, NameId::new(id), OffsetMarker::new(s))).collect();
    font.add_table(&head).map_err(bad)?.add_table(&hhea).map_err(bad)?.add_table(&maxp).map_err(bad)?.add_table(&Hmtx::new(metrics, vec![])).map_err(bad)?
        .add_table(&cmap).map_err(bad)?.add_table(&os2).map_err(bad)?.add_table(&post).map_err(bad)?.add_table(&Name::new(records)).map_err(bad)?
        .add_table(&glyf).map_err(bad)?.add_table(&loca).map_err(bad)?;
    Ok(font.build())
}

/// The rules that put a joined letter in the place of its letters, and another form in the place of the usual one.
/// Joining needs no asking. A form is a style set in the app's menu, and all of them are in the list for one letter.
fn forms(f: &Family) -> Option<Gsub> {
    let there: std::collections::BTreeMap<char, GlyphId16> = f.glyphs.iter().enumerate().filter(|(_, (_, g))| !g.masters[1].outline.is_empty()).map(|(i, (c, _))| (*c, GlyphId16::new(i as u16 + 1))).collect();
    let mut store = VariationStoreBuilder::new(1);
    let mut rules: Vec<(Tag, SubstitutionLookup)> = vec![];
    let mut join = LigatureSubBuilder::default();
    let mut choose: std::collections::BTreeMap<GlyphId16, Vec<GlyphId16>> = Default::default();
    let mut sets: std::collections::BTreeMap<u8, SingleSubBuilder> = Default::default();
    for (c, id) in &there {
        if let Some(from) = names::parts(*c).and_then(|p| p.iter().map(|k| there.get(k).copied()).collect::<Option<Vec<_>>>()) { join.insert(from, *id); }
        if let Some((from, n)) = names::other(*c).and_then(|(k, n)| Some((*there.get(&k)?, n))) { sets.entry(n).or_default().insert(from, *id); choose.entry(from).or_default().push(*id); }
    }
    if !join.is_empty() { rules.push((Tag::new(b"liga"), SubstitutionLookup::Ligature(Lookup::new(LookupFlag::empty(), join.build(&mut store).into_iter().map(Into::into).collect())))); }
    if !choose.is_empty() {
        let mut all = AlternateSubBuilder::default();
        for (from, to) in choose { all.insert(from, to); }
        rules.push((Tag::new(b"salt"), SubstitutionLookup::Alternate(Lookup::new(LookupFlag::empty(), all.build(&mut store).into_iter().map(Into::into).collect()))));
    }
    for (n, set) in sets {
        let tag = if n == names::SWASH { Tag::new(b"swsh") } else { Tag::new(&[b's', b's', b'0' + n / 10, b'0' + n % 10]) };
        rules.push((tag, SubstitutionLookup::Single(Lookup::new(LookupFlag::empty(), set.build(&mut store)))));
    }
    if rules.is_empty() { return None; }
    let script = |tag: &[u8; 4]| ScriptRecord::new(Tag::new(tag), Script::new(Some(LangSys::new((0..rules.len() as u16).collect())), vec![]));
    let scripts = ScriptList::new(vec![script(b"DFLT"), script(b"latn")]);
    let features = rules.iter().enumerate().map(|(i, (tag, _))| FeatureRecord::new(*tag, Feature::new(None, vec![i as u16]))).collect();
    Some(Gsub::new(scripts, FeatureList::new(features), LookupList::new(rules.into_iter().map(|r| r.1).collect())))
}

/// Every pair written out, accents included. The variable font has the values of every weight it passes through.
fn kerning(f: &Family, weight: Option<u16>) -> Option<(Gpos, Option<Gdef>)> {
    let ids: Vec<char> = f.glyphs.keys().copied().collect();
    let id = |i: usize| GlyphId16::new(i as u16 + 1);
    // Each weight's reach: from the one before to the one after.
    let range = Range::of(f);
    let stops = range.stops();
    let regions: Vec<VariationRegion> = (0..stops.len()).map(|i| {
        let at = |i: usize| F2Dot14::from_f32(range.mixed(stops[i]) as f32);
        VariationRegion::new(vec![RegionAxisCoordinates::new(at(i.saturating_sub(1)), at(i), at((i + 1).min(stops.len() - 1)))])
    }).collect();
    let mut pairs = PairPosBuilder::default();
    for key in f.kerning.pairs() {
        let Some((a, b)) = letters(key) else { continue };
        let like = |k: char, side: fn(char) -> char| ids.iter().enumerate().filter(move |(_, &c)| c == k || side(c) == k).map(|(i, &c)| (i, c)).collect::<Vec<_>>();
        for &(i, l) in &like(a, names::last) {
            for &(j, r) in &like(b, names::first) {
                let at = |w: u16| f.kern(l, r, w as f64).round() as i16;
                let base = at(weight.unwrap_or(range.home));
                let deltas: Vec<_> = if weight.is_some() { vec![] } else { (0..stops.len()).filter(|&i| stops[i] != range.home).map(|i| (regions[i].clone(), at(stops[i]) - base)).collect() };
                let varies = deltas.iter().any(|d| d.1 != 0);
                if base == 0 && !varies { continue; }
                let mut value = ValueRecordBuilder::new().with_x_advance(base);
                if varies { value = value.with_x_advance_device(DeviceOrDeltas::Deltas(deltas)); }
                pairs.insert_pair(id(i), value, id(j), ValueRecordBuilder::new());
            }
        }
    }
    if pairs.is_empty() { return None; }
    let mut store = VariationStoreBuilder::new(1);
    let lookup = LookupBuilder::new_with_lookups(LookupFlag::empty(), None, vec![pairs]).build(&mut store);
    let script = |tag: &[u8; 4]| ScriptRecord::new(Tag::new(tag), Script::new(Some(LangSys::new(vec![0])), vec![]));
    let mut gpos = Gpos::new(
        ScriptList::new(vec![script(b"DFLT"), script(b"latn")]),
        FeatureList::new(vec![FeatureRecord::new(Tag::new(b"kern"), Feature::new(None, vec![0]))]),
        LookupList::new(vec![PositionLookup::Pair(lookup)]),
    );
    if store.is_empty() { return Some((gpos, None)); }
    let (store, moved) = store.build();
    gpos.remap_variation_indices(&moved);
    Some((gpos, Some(Gdef { item_var_store: Some(store).into(), ..Default::default() })))
}

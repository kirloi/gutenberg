//! What an assistant can do in the open window: each tool of `tools.json`, done to the project as a person would, so
//! that the page shows it and Undo takes it back. How the asking gets here is in `mcp.rs`.

use crate::app::{App, Format, Tab, What};
use crate::layers::Deed;
use crate::logo::{File, Paper};
use crate::mcp::{self, Door};
use crate::start::Begin;
use gutenberg_core::details::Own;
use gutenberg_core::kurbo::{Affine, BezPath, Point, Shape as _, Vec2};
use gutenberg_core::names::{self, MARK};
use gutenberg_core::outline::{self, Outline};
use gutenberg_core::{family, kerning, mark, Family, Layer, Line, Mode, Pattern, Project};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::{json, Map, Value};

/// Points in one path. More is a picture and not a shape.
const POINTS: usize = 6000;
/// How far from the origin anything may be.
const FAR: f64 = 50_000.0;
/// A finished outline longer than this says nothing that `see` doesn't.
const LONG: usize = 200_000;

/// Whether what came is what the list of tools asks for, in as much of JSON Schema as that list uses.
fn check(ask: &Value, v: &Value, what: &str) -> Result<(), String> {
    if let Some(any) = ask["anyOf"].as_array() {
        if v.is_null() && any.iter().any(|a| a["type"] == "null") { return Ok(()); }
        return check(&any[0], v, what);
    }
    let kind = ask["type"].as_str().unwrap_or_default();
    let right = match kind { "object" => v.is_object(), "array" => v.is_array(), "string" => v.is_string(), "boolean" => v.is_boolean(), "integer" => v.is_i64() || v.is_u64(), "number" => v.is_number(), _ => true };
    if !right { return Err(format!("{what} should be of the type {kind}.")); }
    if let Some(all) = ask["enum"].as_array() { if !all.contains(v) { return Err(format!("{what} should be one of {}.", all.iter().map(Value::to_string).collect::<Vec<_>>().join(", "))); } }
    if let Some(n) = v.as_f64() {
        let (min, max) = (ask["minimum"].as_f64().unwrap_or(-FAR), ask["maximum"].as_f64().unwrap_or(FAR));
        if !(min..=max).contains(&n) { return Err(format!("{what} should be from {min} to {max}.")); }
    }
    if let Some(o) = v.as_object() {
        for k in ask["required"].as_array().into_iter().flatten().filter_map(Value::as_str) { if !o.contains_key(k) { return Err(format!("{k} is missing.")); } }
        for (k, v) in o {
            let Some(ask) = ask["properties"].get(k) else { return Err(format!("{what} has no {k:?}. It has {}.", ask["properties"].as_object().map(|p| p.keys().cloned().collect::<Vec<_>>().join(", ")).unwrap_or_default())) };
            check(ask, v, k)?;
        }
    }
    if let Some(a) = v.as_array() {
        if a.len() < ask["minItems"].as_u64().unwrap_or(0) as usize || a.len() > ask["maxItems"].as_u64().unwrap_or(1000) as usize { return Err(format!("{what} has {} entries, and that isn’t how many it takes.", a.len())); }
        for v in a { check(&ask["items"], v, what)?; }
    }
    Ok(())
}

/// The same with what was given in place of what was there.
fn with<T: Serialize + DeserializeOwned>(now: &T, new: &Value) -> Result<T, String> {
    let mut all = serde_json::to_value(now).map_err(|e| e.to_string())?;
    if let (Some(all), Some(new)) = (all.as_object_mut(), new.as_object()) { for (k, v) in new { all.insert(k.clone(), v.clone()); } }
    serde_json::from_value(all).map_err(|e| e.to_string())
}

fn path_of(text: &str, open: bool) -> Result<Outline, String> {
    let p = BezPath::from_svg(text).map_err(|e| format!("The path can’t be read: {e}. It should be an SVG path like \"M0 0H80V700H0Z\"."))?;
    if p.elements().len() > POINTS { return Err(format!("The path has more than {POINTS} points.")); }
    let b = p.bounding_box();
    if ![b.x0, b.y0, b.x1, b.y1].iter().all(|v| v.is_finite() && v.abs() <= FAR) { return Err("The path goes too far out. Capitals are about 700 units high.".into()); }
    let o = outline::read(&p, open);
    if o.is_empty() { return Err("The path has no shape in it.".into()); }
    Ok(o)
}

fn round(v: f64) -> f64 { (v * 100.0).round() / 100.0 }
fn size(o: &Outline) -> Value { outline::bounds(o).map_or(Value::Null, |b| json!({ "left": round(b.x0), "bottom": round(b.y0), "right": round(b.x1), "top": round(b.y1) })) }

fn describe(i: usize, l: &Layer) -> Value {
    let mut v = json!({ "layer": i, "name": l.name, "mode": l.mode, "on": l.on, "path": l.path, "size": size(&l.solid()) });
    let o = v.as_object_mut().unwrap();
    if let Some(k) = l.line { o.insert("line".into(), json!(k)); }
    if let Some(k) = l.pattern { o.insert("pattern".into(), json!(k)); }
    if l.grow != 0.0 { o.insert("grow".into(), json!(l.grow)); }
    if l.tie.is_some() { o.insert("shared".into(), json!("Other letters have this part too, and change with it.")); }
    if !l.corners.is_empty() { o.insert("rounded_corners".into(), json!(l.corners.len())); }
    v
}

fn picture(p: &BezPath, wide: u32) -> Result<Vec<u8>, String> {
    let no = "The picture couldn’t be made.";
    let (p, w, h) = mark::placed(p, 0.12);
    // Neither a thin line of words nor a tall letter becomes huge.
    let k = (wide as f64 / w).min(2000.0 / h);
    let mut to = tiny_skia::Pixmap::new(((w * k).round() as u32).max(1), ((h * k).round() as u32).max(1)).ok_or(no)?;
    to.fill(tiny_skia::Color::WHITE);
    to.fill_path(&crate::draw::to_skia(&p, k as f32).ok_or(no)?, &tiny_skia::Paint::default(), tiny_skia::FillRule::Winding, tiny_skia::Transform::identity(), None);
    to.encode_png().map_err(|e| format!("{no} {e}"))
}

impl App {
    /// Opens or shuts the door as the settings say, and does the one thing that was asked for longest ago. One for each
    /// frame, so that each is a step of its own to undo, and the next one finds the letters as this one left them.
    pub fn outside(&mut self, ctx: &egui::Context) {
        if !self.settings.assistants { self.door = None; return; }
        if self.door.is_none() {
            let Some(at) = self.word.clone().or_else(mcp::word) else { self.settings.assistants = false; return };
            match Door::open(&at, ctx.clone()) { Ok(d) => self.door = Some(d), Err(e) => { self.message = Some(e); self.settings.assistants = false; return; } }
        }
        // Never under the hand of someone who is pulling something.
        if ctx.input(|i| i.pointer.any_down()) { return; }
        let Some(ask) = self.door.as_ref().and_then(|d| std::iter::from_fn(|| d.asks.try_recv().ok()).find(|a| a.take())) else { return };
        ctx.request_repaint();
        let a = self.hand(&ask.tool, &ask.with);
        ask.answer(a);
    }

    /// Does one thing, or nothing at all when it can't be done whole.
    pub fn hand(&mut self, tool: &str, w: &Value) -> Result<Value, String> {
        let tools = mcp::tools();
        let ask = tools.as_array().into_iter().flatten().find(|t| t["name"] == tool).ok_or_else(|| format!("There is no tool called {tool:?}."))?;
        let w = if w.is_null() { &json!({}) } else { w };
        check(&ask["inputSchema"], w, "It")?;
        let before = (self.project.clone(), self.letter, self.chosen.clone(), self.cast.clone());
        let a = self.do_it(tool, w);
        if a.is_err() { (self.project, self.letter, self.chosen, self.cast) = before; } else if self.project != before.0 {
            // What was on the page is of before, and so is a window over it.
            self.start = None;
            self.editor = None;
            if self.project.mark != before.0.mark || self.project.layers.get(&self.letter).map(Vec::len) != before.0.layers.get(&self.letter).map(Vec::len) { self.chosen.clear(); }
            self.keep_to_mark();
        }
        a
    }

    fn letter_of(&self, v: &Value) -> Result<char, String> {
        if self.project.mark { return Ok(MARK); }
        let s = v.as_str().ok_or("Say which letter.")?;
        names::to_char(s).ok_or_else(|| format!("{s:?} isn’t one letter."))
    }
    fn layer_of(&mut self, c: char, i: &Value) -> Result<(usize, &mut Layer), String> {
        let i = i.as_u64().unwrap_or(0) as usize;
        let all = self.project.layers.get_mut(&c).ok_or("It has no layers. A drawing comes apart into layers with take_apart.")?;
        let n = all.len();
        all.get_mut(i).map(|l| (i, l)).ok_or_else(|| format!("There is no layer {i}. They go from 0 to {}.", n.saturating_sub(1)))
    }
    fn only_font(&self) -> Result<(), String> { if self.project.mark { Err("A logotype is open, and this is only for fonts.".into()) } else { Ok(()) } }
    fn only_mark(&self) -> Result<(), String> { if self.project.mark { Ok(()) } else { Err("A font is open, and this is only for a logotype.".into()) } }

    fn do_it(&mut self, tool: &str, w: &Value) -> Result<Value, String> {
        let words = |k: &str| w[k].as_str().map(str::to_string);
        let done = |v: Value| Ok(v);
        match tool {
            "get_project" => Ok(self.told()),
            "get_letter" => {
                let c = self.letter_of(&w["letter"])?;
                let weight = w["weight"].as_f64().unwrap_or(400.0);
                let all: Vec<Value> = self.project.layers.get(&c).into_iter().flatten().enumerate().map(|(i, l)| describe(i, l)).collect();
                let g = self.family.as_ref().and_then(|f| Some((f, f.glyphs.get(&c)?)));
                if all.is_empty() && g.is_none() { return Err(format!("There is no {} yet.", names::label(c))); }
                let mut v = json!({ "letter": names::label(c), "layers": all });
                let o = v.as_object_mut().unwrap();
                if !self.project.bare.contains(&c) { if let Some(d) = self.family.as_ref().and_then(|f| f.drawn.get(&c)) { o.insert("drawing".into(), json!(outline::path(d).to_svg())); } }
                if let Some((f, g)) = g {
                    let s = f.at(g, weight);
                    o.insert("size".into(), size(&s.outline));
                    if g.built { o.insert("built".into(), json!("From its letter and its accent. Change those, or draw it.")); }
                    if !self.project.mark { if let Some(b) = outline::bounds(&s.outline) { o.insert("space".into(), json!({ "left": round(b.x0), "width": round(s.advance), "right": round(s.advance - b.x1) })); } }
                    if w["outline"] == true { let t = outline::path(&s.outline).to_svg(); if t.len() > LONG { return Err("Its outline is too long to read. Use see.".into()); } o.insert("outline".into(), json!(t)); }
                }
                done(v)
            }
            "see" => {
                let f = self.family.as_ref().ok_or("There is nothing drawn yet.")?;
                let weight = w["weight"].as_f64().unwrap_or(400.0);
                let p = if self.project.mark { outline::path(&self.artwork().ok_or("There is nothing drawn yet.")?) } else {
                    let letters: Vec<char> = match (w["text"].as_str(), w["letter"].is_null()) {
                        (None, false) => vec![self.letter_of(&w["letter"])?],
                        (t, _) => f.write(&t.unwrap_or(&self.settings.words).chars().take(200).collect::<String>(), &Default::default()),
                    };
                    let (mut x, mut p) = (0.0, BezPath::new());
                    for (i, c) in letters.iter().enumerate() {
                        let Some(g) = f.glyphs.get(c) else { continue };
                        let s = f.at(g, weight);
                        p.extend((Affine::translate((x, 0.0)) * outline::path(&s.outline)).iter());
                        x += s.advance + letters.get(i + 1).map_or(0.0, |n| f.kern(*c, *n, weight));
                    }
                    let lost: String = letters.iter().filter(|c| !c.is_whitespace() && !f.glyphs.contains_key(c)).collect();
                    if p.elements().is_empty() { return Err(format!("The font has none of these yet: {lost}")); }
                    p
                };
                if p.elements().is_empty() { return Err("There is nothing drawn yet.".into()); }
                let missing: Vec<String> = if self.project.mark { vec![] } else { w["text"].as_str().unwrap_or("").chars().filter(|c| !c.is_whitespace() && !f.glyphs.contains_key(c)).map(|c| c.to_string()).collect() };
                done(json!({ "png": mcp::base64(&picture(&p, w["width"].as_u64().unwrap_or(1000) as u32)?), "not_in_the_font": missing }))
            }
            "show" => {
                if let Some(p) = w["page"].as_str() {
                    let t = match p { "Letters" => Tab::Letters, "Draw" => Tab::Draw, "Kerning" => Tab::Kern, "Family" => Tab::Family, "Test" => Tab::Test, _ => Tab::Export };
                    if self.project.mark && !Tab::MARK.contains(&t) { return Err("A logotype has only Draw and Export.".into()); }
                    self.start = None;
                    self.go(t);
                }
                if !w["letter"].is_null() { let c = self.letter_of(&w["letter"])?; self.turn_to(c); }
                done(json!({ "page": self.tab.title(), "letter": names::label(self.letter) }))
            }
            "new_project" => {
                let name = words("name").unwrap_or_default();
                if w["kind"] == "logotype" {
                    self.make_mark(&name, &words("words").unwrap_or_default(), w["weight"].as_f64().unwrap_or(700.0), true);
                    // Said in the window as well, but there it would be missed.
                    let lost = self.message.take();
                    let n = self.project.layers.get(&MARK).map_or(0, Vec::len);
                    return done(json!({ "name": self.project.name, "layers": n, "note": lost }));
                }
                if !w["words"].is_null() || !w["weight"].is_null() { return Err("words and weight are for a logotype.".into()); }
                let p = self.new_project();
                self.source = None;
                self.source_name.clear();
                self.make(Project { name, designer: words("designer").unwrap_or(p.designer.clone()), ..p }, Begin::Draw);
                done(json!({ "name": self.project.name, "note": "It has no letters yet. Draw them with set_drawing or add_layer." }))
            }
            "change_family" => {
                let new = w.as_object().cloned().unwrap_or_default();
                if self.project.mark && new.keys().any(|k| k != "name") { return Err("A logotype has only its name.".into()); }
                let italic = new.get("italic").map(|i| with(&self.project.italic, i)).transpose()?;
                self.project = with(&self.project, &Value::Object(new.into_iter().filter(|k| k.0 != "italic").collect::<Map<_, _>>()))?;
                if let Some(i) = italic { self.project.italic = i; }
                self.project.weights = family::clean_weights(&self.project.weights);
                done(self.told())
            }
            "set_style" => {
                if w["letter"].is_null() || self.project.mark {
                    // A logotype may still have details of its own from the window.
                    let c = self.project.mark.then_some(MARK);
                    let own = c.and_then(|c| self.project.own.remove(&c)).unwrap_or_default();
                    if let Some(c) = c { self.project.without.remove(&c); }
                    let p = &mut self.project;
                    (p.serifs, p.traps, p.edges) = (with(&own.serifs.unwrap_or(p.serifs), &w["serifs"])?, with(&own.traps.unwrap_or(p.traps), &w["ink_traps"])?, with(&own.edges.unwrap_or(p.edges), &w["corners"])?);
                    p.effects = with(&p.effects, &w["effects"])?;
                    if !w["version"].is_null() { p.seen = serde_json::from_value(w["version"].clone()).map_err(|e| e.to_string())?; }
                } else {
                    if !w["version"].is_null() || !w["effects"].is_null() { return Err("A version is for every letter. Leave out letter.".into()); }
                    let c = self.letter_of(&w["letter"])?;
                    let p = &mut self.project;
                    let mut own: Own = p.own.get(&c).copied().unwrap_or_default();
                    if !w["serifs"].is_null() { own.serifs = Some(with(&p.serifs_of(c), &w["serifs"])?); }
                    if !w["ink_traps"].is_null() { own.traps = Some(with(&p.traps_of(c), &w["ink_traps"])?); }
                    if !w["corners"].is_null() { own.edges = Some(with(&p.edges_of(c), &w["corners"])?); }
                    p.without.remove(&c);
                    p.own.insert(c, own);
                }
                let late = self.project.mark && self.family.as_ref().is_some_and(|f| !f.takes(self.project.seen));
                done(json!({ "style": self.style_told(), "note": if late { "There are too many small shapes for this version, so it isn’t shown. Make the patterns larger, or use fewer." } else { "" } }))
            }
            "add_letters" => {
                self.only_mark()?;
                let from = self.project.layers.get(&MARK).map_or(0, Vec::len);
                let lost = self.project.write_mark(self.cast.as_ref().unwrap_or(&self.guide), &words("text").unwrap_or_default(), w["weight"].as_f64().unwrap_or(700.0));
                let all: Vec<Value> = self.project.layers.get(&MARK).into_iter().flatten().enumerate().skip(from).map(|(i, l)| json!({ "layer": i, "name": l.name })).collect();
                done(json!({ "added": all, "not_in_the_font": lost }))
            }
            "set_drawing" => {
                self.only_font()?;
                let c = self.letter_of(&w["letter"])?;
                let o = path_of(w["path"].as_str().unwrap_or_default(), false)?;
                self.project.forget_points(c);
                self.project.draw(c, &o);
                let hidden = self.project.layers.contains_key(&c) && self.project.bare.contains(&c);
                self.project.bare.remove(&c);
                done(json!({ "letter": names::label(c), "size": size(&o), "note": if hidden { "It has layers too, which lie over the drawing." } else { "" } }))
            }
            "take_apart" => {
                self.only_font()?;
                let c = self.letter_of(&w["letter"])?;
                let drawn = self.family.as_ref().and_then(|f| f.drawn.get(&c)).cloned();
                let o = self.project.drawing(c).or(drawn).filter(|o| !o.is_empty() && !self.project.bare.contains(&c)).ok_or("It has no drawing to take apart.")?;
                self.project.split(c, &o);
                done(json!({ "letter": names::label(c), "layers": self.project.layers.get(&c).into_iter().flatten().enumerate().map(|(i, l)| describe(i, l)).collect::<Vec<_>>() }))
            }
            "add_layer" => {
                let c = self.letter_of(&w["letter"])?;
                let mut l = Layer { name: "Shape".into(), ..Layer::default() };
                self.change(&mut l, w)?;
                let all = self.project.layers.entry(c).or_default();
                all.push(l);
                done(describe(all.len() - 1, &all[all.len() - 1]))
            }
            "change_layer" => {
                let c = self.letter_of(&w["letter"])?;
                let (i, l) = self.layer_of(c, &w["layer"])?;
                let mut l = l.clone();
                self.change(&mut l, w)?;
                let all = self.project.layers.get_mut(&c).ok_or("It has no layers.")?;
                let to = w["to"].as_u64().map_or(i, |t| t as usize);
                if to >= all.len() { return Err(format!("There are only places 0 to {}.", all.len() - 1)); }
                all.remove(i);
                all.insert(to, l);
                done(describe(to, &all[to]))
            }
            "remove_layer" => {
                let c = self.letter_of(&w["letter"])?;
                let (i, l) = self.layer_of(c, &w["layer"])?;
                let name = l.name.clone();
                if let Some(all) = self.project.layers.get_mut(&c) { all.remove(i); if all.is_empty() { self.project.layers.remove(&c); } }
                done(json!({ "removed": name }))
            }
            "combine_layers" => {
                let c = self.letter_of(&w["letter"])?;
                let mut all: Vec<usize> = vec![];
                for i in w["layers"].as_array().into_iter().flatten() { all.push(self.layer_of(c, i)?.0); }
                all.sort();
                all.dedup();
                if all.len() < 2 { return Err("It takes two layers or more.".into()); }
                let mode: Mode = serde_json::from_value(w["mode"].clone()).map_err(|e| e.to_string())?;
                let at = all[0];
                let was = (self.letter, std::mem::replace(&mut self.chosen, all), self.message.take());
                let n = self.project.layers.get(&c).map_or(0, Vec::len);
                self.letter = c;
                self.deed(Deed::Merge(mode));
                let said = std::mem::replace(&mut self.message, was.2);
                (self.letter, self.chosen) = (was.0, was.1);
                if self.project.layers.get(&c).map_or(0, Vec::len) == n { return Err(said.unwrap_or("They couldn’t be made into one.".into())); }
                done(describe(at, &self.project.layers[&c][at]))
            }
            "set_kerning" => {
                self.only_font()?;
                let (l, r) = (self.letter_of(&w["left"])?, self.letter_of(&w["right"])?);
                let k = &mut self.project.kerning;
                let key = k.target(l, r, false);
                match w["value"].as_f64() {
                    None => k.remove(&key),
                    Some(v) => {
                        if let Some(f) = &self.family { f.keep_pair(k, &key); }
                        k.set(&key, w["weight"].as_f64().map_or(kerning::REGULAR, kerning::stop), v);
                    }
                }
                done(json!({ "pair": key, "regular": self.project.kerning.value(&key, kerning::REGULAR) }))
            }
            "undo" | "redo" => {
                let was = self.project.clone();
                // A step someone just made and that isn't kept yet is one to take back too.
                if self.project != self.settled { self.past.push(std::mem::replace(&mut self.settled, self.project.clone())); self.future.clear(); }
                if tool == "undo" { self.undo(); } else { self.redo(); }
                if self.project == was { return Err(format!("There is nothing to {tool}.")); }
                done(self.told())
            }
            "export" => self.save_in(w),
            _ => Err(format!("There is no tool called {tool:?}.")),
        }
    }

    /// Everything about a layer that was given.
    fn change(&self, l: &mut Layer, w: &Value) -> Result<(), String> {
        if let Some(n) = w["name"].as_str() { l.name = n.chars().take(80).collect(); }
        if let Some(on) = w["on"].as_bool() { l.on = on; }
        if let Some(g) = w["grow"].as_f64() { l.grow = g; }
        if !w["mode"].is_null() { l.mode = serde_json::from_value(w["mode"].clone()).map_err(|e| e.to_string())?; }
        if let Some(k) = w.get("line") { l.line = if k.is_null() { None } else { Some(with(&l.line.unwrap_or(Line::default()), k)?) }; }
        if let Some(k) = w.get("pattern") {
            if !k.is_null() { self.only_mark().map_err(|_| "Patterns are only for logotypes, because they have no other weights.")?; }
            l.pattern = if k.is_null() { None } else { Some(with(&l.pattern.unwrap_or(Pattern::default()), k)?) };
        }
        if let Some(p) = w["path"].as_str() { l.set(&path_of(p, l.line.is_some())?); l.letter = None; }
        let (k, turn, by) = (w["scale"].as_f64().unwrap_or(1.0), w["turn"].as_f64().unwrap_or(0.0), w["move"].as_array().map_or(Vec2::ZERO, |m| Vec2::new(m[0].as_f64().unwrap_or(0.0), m[1].as_f64().unwrap_or(0.0))));
        if (k, turn, by) != (1.0, 0.0, Vec2::ZERO) {
            let o = l.outline();
            let c = outline::bounds(&o).ok_or("It has no shape.")?.center();
            let t = Affine::translate(c.to_vec2() + by) * Affine::rotate(turn.to_radians()) * Affine::scale(k) * Affine::translate(-c.to_vec2());
            let o = outline::map(&o, |p: Point| t * p);
            if outline::bounds(&o).is_none_or(|b| [b.x0, b.y0, b.x1, b.y1].iter().any(|v| !v.is_finite() || v.abs() > FAR)) { return Err("That goes too far out.".into()); }
            l.set(&o);
        }
        Ok(())
    }

    fn style_told(&self) -> Value {
        let p = &self.project;
        if p.mark { json!({ "version": p.seen, "serifs": p.serifs_of(MARK), "ink_traps": p.traps_of(MARK), "corners": p.edges_of(MARK), "effects": p.effects }) }
        else { json!({ "version": p.seen, "serifs": p.serifs, "ink_traps": p.traps, "corners": p.edges, "effects": p.effects, "letters_with_their_own": p.own.keys().map(|c| names::label(*c)).collect::<Vec<_>>() }) }
    }

    /// The project in short.
    fn told(&self) -> Value {
        let p = &self.project;
        let mut v = json!({ "kind": if p.mark { "logotype" } else { "font" }, "name": p.name, "style": self.style_told(), "on_screen": { "page": self.tab.title(), "letter": names::label(self.letter), "layers_in_hand": self.chosen }, "steps_to_undo": self.past.len() });
        let o = v.as_object_mut().unwrap();
        if p.mark {
            o.insert("layers".into(), p.layers.get(&MARK).into_iter().flatten().enumerate().map(|(i, l)| json!({ "layer": i, "name": l.name, "mode": l.mode, "on": l.on, "pattern": l.pattern.map(|p| p.of), "size": size(&l.solid()) })).collect());
            o.insert("size".into(), self.artwork().map_or(Value::Null, |a| size(&a)));
            return v;
        }
        let label = |c: &char| names::label(*c);
        let f: Option<&Family> = self.family.as_ref();
        o.insert("designer".into(), json!(p.designer));
        o.insert("sample".into(), json!(self.is_sample()));
        o.insert("weights".into(), json!(p.weights));
        o.insert("family".into(), json!({ "width": p.width, "contrast": p.contrast, "spacing": p.spacing, "mono": p.mono, "italic": p.italic, "widths": p.widths }));
        if let Some(f) = f {
            let m = f.metrics;
            o.insert("letters".into(), json!(f.glyphs.values().filter(|g| !g.masters[1].outline.is_empty()).map(|g| label(&g.ch)).collect::<Vec<_>>()));
            o.insert("still_to_draw".into(), json!(f.missing().iter().map(label).collect::<Vec<_>>()));
            o.insert("heights".into(), json!({ "ascender": round(m.ascender), "capitals": round(m.cap), "x_height": round(m.x_height), "descender": round(m.descender), "stem": round(m.stem), "bar": round(m.bar) }));
        } else { o.insert("letters".into(), json!([])); }
        o.insert("letters_with_layers".into(), json!(p.layers.keys().map(label).collect::<Vec<_>>()));
        o.insert("kerning".into(), json!({ "by_itself": p.kerning.auto, "set": p.kerning.regular }));
        v
    }

    /// New files in a folder, or none.
    fn save_in(&mut self, w: &Value) -> Result<Value, String> {
        let folder = std::path::PathBuf::from(w["folder"].as_str().unwrap_or_default());
        if !folder.is_absolute() { return Err("Give the whole path of the folder.".into()); }
        let format = w["format"].as_str().unwrap_or_default();
        let files = match format {
            "gutenberg" => vec![(format!("{}.gutenberg", gutenberg_core::font::file_name(&self.project.name)), self.project.save().into_bytes())],
            "svg" | "pdf" | "png" => {
                self.only_mark()?;
                let was = (self.art.file, self.art.margin, self.art.size, self.art.paper);
                self.art.file = match format { "svg" => File::Svg, "pdf" => File::Pdf, _ => File::Png };
                (self.art.margin, self.art.size) = (w["margin"].as_f64().unwrap_or(0.0), w["size"].as_u64().unwrap_or(2048) as u32);
                self.art.paper = match w["paper"].as_str() { Some("White") => Paper::White, Some("Black") => Paper::Black, _ => Paper::None };
                let f = self.artwork_file();
                (self.art.file, self.art.margin, self.art.size, self.art.paper) = was;
                vec![f?]
            }
            _ => {
                self.only_font()?;
                let was = (self.format, self.what);
                self.format = if format == "ttf" { Format::Ttf } else { Format::Woff2 };
                self.what = if w["variable"] == false { What::All } else { What::One };
                let f = self.files_out();
                (self.format, self.what) = was;
                f?
            }
        };
        if let Some((n, _)) = files.iter().find(|(n, _)| folder.join(n).exists()) { return Err(format!("There is a {n} in that folder already, and nothing is written over. Choose another folder.")); }
        let no = |e: std::io::Error| format!("It couldn’t be saved: {e}.");
        std::fs::create_dir_all(&folder).map_err(no)?;
        for (n, b) in &files {
            use std::io::Write;
            // Only if it is still not there.
            std::fs::OpenOptions::new().write(true).create_new(true).open(folder.join(n)).and_then(|mut f| f.write_all(b)).map_err(no)?;
        }
        Ok(json!({ "saved": files.iter().map(|(n, b)| json!({ "file": folder.join(n), "bytes": b.len() })).collect::<Vec<_>>() }))
    }
}

/// Kinds of versions are named in the list as they are kept. This holds the two together.
#[cfg(test)]
#[test]
fn versions_are_named_alike() {
    let all: Vec<Value> = gutenberg_core::effect::KINDS.iter().map(|k| json!(k)).collect();
    let tools = mcp::tools();
    let style = tools.as_array().unwrap().iter().find(|t| t["name"] == "set_style").unwrap();
    assert_eq!(style["inputSchema"]["properties"]["version"]["enum"], json!(all));
}

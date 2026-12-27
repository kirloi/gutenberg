//! What each tab puts on the stage and beside it.

use crate::app::{line, percent, scroll, signed, weight_name, App, Format, Show, Tab, What, NARROW, WIDE};
use crate::draw::{self, Icon};
use crate::kern::COMMON;
use crate::parts::*;
use crate::platform;
use crate::theme::{brand, medium, semi, text};
use crate::window::{group, place, GROUPS};
use gutenberg_core::kerning::{letters, pair, stop, REGULAR};
use gutenberg_core::kurbo::{Affine, BezPath, Shape as _};
use gutenberg_core::effect::KINDS;
use gutenberg_core::{names, outline, Family, Glyph, Kind, Project};
use egui::{pos2, vec2, Align2, Rect, RichText, Sense, Stroke, Ui};

fn many(n: usize, one: &str) -> String { if n == 1 { format!("1 {one}") } else { format!("{n} {one}s") } }

/// The name of what is being changed, large, as the panel's title.
fn title(ui: &mut Ui, words: &str, under: &str) {
    let b = brand(ui);
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.add(egui::Label::new(RichText::new(words).font(crate::theme::bold(20.0)).color(b.ink)).wrap());
    if !under.is_empty() { note(ui, under); }
    ui.spacing_mut().item_spacing.y = 8.0;
    ui.add_space(4.0);
}

impl App {
    // Letters: every letter on its own board, and what is still to draw.

    pub fn letters(&mut self, ui: &mut Ui, stage: Rect, side: Rect, phone: bool) {
        let mut picked = None;
        place(ui, "letters", stage.shrink2(vec2(if phone { 12.0 } else { 20.0 }, 0.0)), |ui| {
            crate::app::scroll(ui, "overview", |ui| {
                ui.add_space(8.0);
                if phone { self.font_card(ui); }
                let to_draw = self.to_draw();
                let across = ((ui.available_width() + 8.0) / if phone { 62.0 } else { 96.0 }).floor().max(4.0) as usize;
                let find = self.find.trim();
                let shown = |c: char| if find.is_empty() { match self.show { Show::All => true, Show::Group(i) => group(c) == i, Show::ToDraw => to_draw.contains(&c) } }
                    else { find.chars().any(|k| k == c || k == names::base(c)) || names::label(c) == find || names::of(c).eq_ignore_ascii_case(find) || (find.chars().count() > 2 && names::of(c).to_lowercase().starts_with(&find.to_lowercase())) };
                let mut any = false;
                for (i, name) in GROUPS.iter().enumerate() {
                    let mut all: Vec<(char, Option<&Glyph>)> = self.family.iter().flat_map(|f| f.glyphs.values()).filter(|g| !g.masters[1].outline.is_empty()).map(|g| (g.ch, Some(g))).chain(to_draw.iter().map(|c| (*c, None))).filter(|(c, _)| group(*c) == i && shown(*c)).collect();
                    if all.is_empty() { continue; }
                    any = true;
                    all.sort_by_key(|k| k.0);
                    group_name(ui, name);
                    ui.add_space(2.0);
                    if let Some(p) = self.tray(ui, &all, across, if phone { 66.0 } else { 100.0 }, true) { picked = Some(p); }
                }
                if !any { ui.add_space(30.0); note(ui, "No letter by that name here. Try the letter itself, or a name like comma."); }
            });
        });
        if !phone { place(ui, "font", side, |ui| {
            let mut now = if self.checking { 2 } else { self.styling as u8 };
            if choice(ui, &mut now, &[(0, "Family"), (1, "Every letter"), (2, "Check")]) { self.checking = now == 2; self.styling = now == 1; }
            scroll(ui, "font", |ui| if self.checking { self.check_panel(ui) } else if self.styling { self.style(ui, false) } else { self.font_card(ui); self.how_to(ui); });
        }); }
        if let Some((c, twice)) = picked {
            if c != self.letter { self.chosen.clear(); }
            self.letter = c;
            // On a phone a tap opens the letter; with a mouse the second click does.
            if twice || phone { self.go(Tab::Draw); }
        }
    }

    /// The family as a whole: its name, where it came from, how far along it is, and what to do next.
    fn font_card(&mut self, ui: &mut Ui) {
        let b = brand(ui);
        let drawn = self.project.letters.len().max(self.family.as_ref().map_or(0, |f| f.glyphs.values().filter(|g| !g.built).count()));
        let built = self.family.as_ref().map_or(0, |f| f.glyphs.values().filter(|g| g.built && g.ch != ' ').count());
        let from = if self.is_sample() { "The sample, Inter Regular. Begin your own from the start window.".to_string() }
            else if self.project.blocks.is_some() && self.project.letters.is_empty() { "Made from numbers. Change them under Every letter.".into() }
            else if self.source_name.is_empty() { "Drawn here.".into() }
            else if self.source.is_some() { format!("From {}, read again each time you save it.", self.source_name) } else { format!("From {}.", self.source_name) };
        ui.add_space(4.0);
        let r = ui.add(egui::TextEdit::singleline(&mut self.project.name).font(crate::theme::bold(17.0)).margin(egui::Margin::symmetric(10, 8)).desired_width(f32::INFINITY));
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "The family’s name"));
        note(ui, &from);
        // How much of it there is.
        let want = self.project.wanted.letters();
        let have = want.iter().filter(|c| self.family.as_ref().is_some_and(|f| f.glyphs.contains_key(c))).count();
        let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::hover());
        ui.painter().text(line.left_top() + vec2(0.0, 10.0), Align2::LEFT_CENTER, format!("{have} of {} letters", want.len()), semi(13.0), b.ink);
        ui.painter().text(line.right_top() + vec2(0.0, 10.0), Align2::RIGHT_CENTER, if built > 0 { format!("{drawn} drawn, {built} built") } else { format!("{drawn} drawn") }, text(12.0), b.quiet);
        let track = Rect::from_min_max(pos2(line.left(), line.bottom() - 13.0), pos2(line.right(), line.bottom() - 7.0));
        ui.painter().rect_filled(track, 3.0, b.tile_hover);
        if have > 0 { ui.painter().rect_filled(Rect::from_min_size(track.min, vec2((track.width() * have as f32 / want.len() as f32).max(6.0), 6.0)), 3.0, b.red); }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if primary(ui, "Open a drawing or photo…", true).clicked() { platform::open(self.files.0.clone(), ui.ctx().clone()); }
            if icon_button(ui, Icon::Settings, "Family settings", false, true).clicked() { self.over = Some(crate::settings::Over::Family); }
        });
        self.first_steps(ui);
        self.more_forms(ui);
        let notes: Vec<String> = self.notes.iter().chain(self.family.iter().flat_map(|f| &f.notes)).cloned().collect();
        if !notes.is_empty() {
            section(ui, "To look at", None);
            for n in &notes { ui.add(egui::Label::new(RichText::new(n).font(text(13.0))).wrap()); }
        }
    }

    /// What to do first, in order, ticked off as it gets done.
    fn first_steps(&mut self, ui: &mut Ui) {
        if !self.settings.steps || self.is_sample() { return; }
        let has = |s: &str| s.chars().all(|c| self.family.as_ref().is_some_and(|f| f.glyphs.contains_key(&c)));
        let small = self.project.wanted != gutenberg_core::Wanted::Capitals;
        let first = if small { ("Draw n and o", "Most small letters follow them.", has("no"), 'n') } else { ("Draw N and D", "Their stems and curves come back.", has("ND"), 'N') };
        let all = [(first.0, first.1, first.2, Tab::Draw, Some(first.3)), ("Draw H and O", "The capitals follow these.", has("HO"), Tab::Draw, Some('H')),
            ("Kern a pair", "Write a word and pull the gaps.", !self.project.kerning.is_empty(), Tab::Kern, None), ("Look at the family", "The same words in every weight it has.", self.seen[0] && self.family.is_some(), Tab::Family, None), ("Export a font", "Install it and write with it.", self.seen[1], Tab::Export, None)];
        if all.iter().all(|s| s.2) { return; }
        let b = brand(ui);
        section(ui, "First steps", None);
        let mut to = None;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            let next = all.iter().position(|s| !s.2);
            for (i, (name, why, done, tab, c)) in all.iter().enumerate() {
                let now = next == Some(i);
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), if now { 48.0 } else { 30.0 }), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, *name));
                if now || resp.hovered() { ui.painter().rect_filled(r, crate::theme::ROUND, b.tile); }
                let at = pos2(r.left() + 16.0, r.top() + 15.0);
                if *done { ui.painter().circle_filled(at, 8.0, b.solid_red); draw::icon(ui.painter(), at, 12.0, draw::Icon::Check, egui::Color32::WHITE); } else { ui.painter().circle_stroke(at, 7.5, Stroke::new(1.5, if now { b.red } else { b.quiet })); }
                ui.painter().text(pos2(r.left() + 32.0, at.y), Align2::LEFT_CENTER, *name, if now { semi(13.0) } else { text(13.0) }, if *done { b.quiet } else { b.ink });
                if now { ui.painter().text(pos2(r.left() + 32.0, at.y + 17.0), Align2::LEFT_CENTER, *why, text(11.5), b.quiet); }
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { to = Some((*tab, *c)); }
            }
        });
        if let Some((tab, c)) = to { if let Some(c) = c { self.letter = c; self.chosen.clear(); } self.go(tab); }
    }

    fn how_to(&self, ui: &mut Ui) {
        section(ui, "Drawing it elsewhere", None);
        for n in ["Only the Regular, in rows, in Sketch or an SVG.", "Name each layer after its letter: A, b, 7, ç, period.", "Convert text and borders to outlines.",
                  "In a PDF names are lost, so you type which letters its shapes are.", "Draw ´ ` ^ ~ ¨ ¸ once. Gutenberg builds á, ã, ç and the others."] { note(ui, n); }
    }

    /// The shapes of a sheet, and a line to say which letters they are.
    pub fn naming(&mut self, ui: &mut Ui, stage: Rect, side: Rect, phone: bool) {
        let n = self.loose.len();
        let (mut go, mut leave) = (false, false);
        let (stage, side) = if phone { (Rect::from_min_max(pos2(stage.left(), stage.top() + 170.0), stage.max.max(side.max)), Rect::from_min_size(stage.min + vec2(12.0, 10.0), vec2(stage.width() - 24.0, 158.0))) } else { (stage, side) };
        place(ui, "naming", side, |ui| {
            title(ui, &many(n, "shape"), &format!("In {}. Which letters are they?", self.source_name));
            field(ui, "Type them in order. A space leaves one out.", &mut self.loose_names, "ABCDEF…");
            let named = self.loose_names.chars().take(n).filter(|c| *c != ' ').count();
            ui.horizontal(|ui| { go = primary(ui, &format!("Use {named}"), named > 0).clicked(); leave = button(ui, "Leave them", true).clicked(); });
        });
        place(ui, "shapes", stage.shrink2(vec2(12.0, 0.0)), |ui| scroll(ui, "shapes", |ui| {
            let b = brand(ui);
            ui.add_space(12.0);
            let given: Vec<char> = self.loose_names.chars().collect();
            let tall = self.loose.iter().map(|p| p.bounding_box().height()).fold(1.0, f64::max);
            let gap = 4.0;
            let across = ((ui.available_width() + gap) / 66.0).floor().max(4.0);
            let w = (ui.available_width() - gap * (across - 1.0)) / across;
            ui.spacing_mut().item_spacing = vec2(gap, gap);
            for (at, row) in self.loose.chunks(across as usize).enumerate() {
                ui.horizontal(|ui| for (i, path) in row.iter().enumerate() {
                    let name = given.get(at * across as usize + i).copied().filter(|c| *c != ' ');
                    let (r, _) = ui.allocate_exact_size(vec2(w, 82.0), Sense::hover());
                    if !ui.is_rect_visible(r) { return; }
                    ui.painter().rect_filled(r, crate::theme::ROUND, b.card.gamma_multiply(if name.is_some() { 1.0 } else { 0.45 }));
                    let bx = path.bounding_box();
                    let k = (40.0 / tall).min((w as f64 - 10.0) / bx.width());
                    let to = Affine::translate((r.width() as f64 / 2.0, 30.0)) * Affine::new([k, 0.0, 0.0, -k, 0.0, 0.0]) * Affine::translate(-bx.center().to_vec2());
                    // Holes here are told by overlapping, so they need sorting out before filling.
                    let shape = outline::path(&outline::tidy(&outline::from_path(path), tall));
                    draw::fill(ui.painter(), r, &(to * shape), if name.is_some() { b.ink } else { b.ink.gamma_multiply(0.35) });
                    ui.painter().text(pos2(r.center().x, r.bottom() - 13.0), Align2::CENTER_CENTER, name.map_or("–".into(), |c| c.to_string()), semi(13.0), if name.is_some() { b.red } else { b.quiet });
                });
            }
        }));
        if go { self.name_loose(); }
        if leave { self.loose.clear(); }
    }

    // Kerning: write, pull the gaps, then look down the weights.

    pub fn kerning(&mut self, ui: &mut Ui, stage: Rect, side: Rect, phone: bool) {
        let b = brand(ui);
        let Some(f) = &self.family else { return self.nothing(ui, stage) };
        let stops = self.stops();
        // With one weight there is nothing to compare or to follow.
        let several = stops.len() > 1;
        if !several { self.all_weights = false; }
        let head = Rect::from_min_size(stage.min + vec2(12.0, 8.0), vec2(stage.width() - 24.0, 34.0));
        let w = if phone { 104.0 } else { 116.0 };
        if several { place(ui, "how many", Rect::from_min_max(pos2(head.right() - w * 2.0 - 6.0, head.top()), head.max), |ui| choice(ui, &mut self.all_weights, &[(false, "One weight"), (true, "All weights")])); }
        ui.painter().text(head.left_center() + vec2(4.0, 0.0), Align2::LEFT_CENTER, if phone { weight_name(self.weight) } else if self.all_weights { "Tap or pull a line".into() } else { "Write, and pull the gaps".to_string() }, medium(13.0), b.quiet);
        let sheet = Rect::from_min_max(pos2(stage.left() + 18.0, head.bottom() + 4.0), pos2(stage.right() - 18.0, stage.bottom() - 10.0));
        let out = place(ui, "sheet", sheet, |ui| {
            ui.set_clip_rect(stage.intersect(ui.ctx().content_rect()));
            if self.all_weights { self.space.show_all(ui, f, self.weight, &stops) } else { self.space.show(ui, f, self.weight) }
        });
        if let Some(w) = out.weight { self.weight = w; }
        if out.step != 0 { let i = stops.iter().position(|s| *s == self.weight).unwrap_or(0) as i32; self.weight = stops[(i + out.step).clamp(0, stops.len() as i32 - 1) as usize]; }
        let at = stop(self.weight);
        let here = self.weight;
        let now = self.space.pair();
        if let Some((l, r)) = now { if !r.is_whitespace() { self.letter = r } else if !l.is_whitespace() { self.letter = l } }

        let mut set: Option<f64> = None;
        if let (Some(d), Some((l, r))) = (out.change, now) { if d != 0.0 { set = Some(f.kern(l, r, here) + d); } }
        let mut go = None;
        let mut kerning = self.project.kerning.clone();
        place(ui, "kerning", side, |ui| {
            choice(ui, &mut self.sides, &[(false, "Pairs"), (true, "Spacing")]);
            if self.sides { return; }
            scroll(ui, "pairs", |ui| {
            let word = |c: char| if c == ' ' { "space".to_string() } else { names::label(c) };
            match now {
                Some((l, r)) => {
                    let mut v = f.kern(l, r, here);
                    if fader(ui, &format!("{} {}", word(l), word(r)), &signed(v), &mut v, -200.0..=200.0, 0.0, 48.0).changed() { set = Some(v); }
                    let key = kerning.target(l, r, self.only);
                    let hinted = kerning.auto && f.kerning.regular.get(&key).is_some_and(|v| *v != 0.0) && !kerned_by_hand(&kerning, &key);
                    let hands = kerning.by_hand.get(&key).map_or(0, |h| h.iter().flatten().count());
                    if hinted { note(ui, "Suggested. Pull it, and it is yours."); } else if !several { note(ui, "Pull the gap, or this."); } else if at == REGULAR {
                        note(ui, &if hands == 0 { "In Regular. The other weights follow it.".to_string() } else { format!("In Regular. The others follow it, except {hands} set by hand.") });
                        if hands > 0 && button(ui, "Let all follow", true).clicked() { kerning.follow(&key, None); }
                    } else if kerning.is_by_hand(&key, at) {
                        ui.horizontal_wrapped(|ui| {
                            if button(ui, "Follow Regular", true).clicked() { kerning.follow(&key, Some(at)); }
                            note(ui, "Set by hand here.");
                        });
                    } else { note(ui, &format!("In {}, following Regular’s {}.", weight_name(here), signed(f.kern(l, r, 400.0)))); }
                    let has = |c: char| names::BUILT.iter().any(|k| k.0 == c || k.1 == c);
                    if has(l) || has(r) { choice(ui, &mut self.only, &[(false, "With accents"), (true, "Only this")]); }
                }
                None => note(ui, "Put the line between two letters."),
            }

            if several {
                heading(ui, "Across the weights");
                faces(ui, &mut kerning.progressive, &[(true, Face::Icon(Icon::Rising), "Progressive", "Heavier weights take more of it."), (false, Face::Icon(Icon::Even), "All the same", "As much in every weight.")]);
            }
            if several && kerning.progressive {
                fader(ui, "In Extra Light", &percent(kerning.thin), &mut kerning.thin, 0.5..=1.5, gutenberg_core::kerning::THIN, 36.0);
                fader(ui, "In Black", &percent(kerning.heavy), &mut kerning.heavy, 0.5..=1.5, gutenberg_core::kerning::HEAVY, 36.0);
                note(ui, "Of what Regular has, for every pair. A weight you set yourself stays put.");
            }

            heading(ui, "By itself");
            toggle(ui, "Kern every pair", if f.glyphs.values().any(|g| !g.built) && self.project.mono.is_some() { "Letters of one width have no kerning." } else { "Gutenberg looks at how letters meet. What you set yourself stays put." }, &mut kerning.auto);
            if kerning.auto { fader(ui, "How strongly", &percent(kerning.strength), &mut kerning.strength, 0.3..=1.7, 1.0, 36.0); }

            let kerned: Vec<String> = kerning.pairs().into_iter().cloned().collect();
            heading(ui, &if kerned.is_empty() { "Pairs".to_string() } else { if kerning.auto { format!("Set by you: {}", kerned.len()) } else { format!("Pairs: {}", kerned.len()) } });
            ui.horizontal(|ui| {
                let r = ui.add(egui::TextEdit::singleline(&mut self.new_pair).hint_text("AV").font(semi(16.0)).char_limit(2).margin(egui::Margin::symmetric(12, 8)).desired_width(48.0));
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Pair to kern"));
                let c: Vec<char> = self.new_pair.chars().collect();
                let ok = c.len() == 2 && c.iter().all(|c| f.glyphs.contains_key(c));
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if (button(ui, "Kern this pair", ok).clicked() || enter) && ok { go = Some((c[0], c[1])); }
            });
            // What was suggested most of, first: that is where to look.
            let mut hinted: Vec<String> = if kerning.auto { f.kerning.regular.keys().filter(|k| !kerned.contains(k)).cloned().collect() } else { vec![] };
            hinted.sort_by(|a, b| f.kerning.regular[b].abs().total_cmp(&f.kerning.regular[a].abs()).then(a.cmp(b)));
            let many = hinted.len();
            for (i, key) in kerned.iter().chain(hinted.iter().take(60)).enumerate() {
                let mine = i < kerned.len();
                if i == kerned.len() { heading(ui, &format!("Suggested: {many}")); }
                let Some((l, r)) = letters(key) else { continue };
                let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
                if !ui.is_rect_visible(row) { continue; }
                let v = if mine { kerning.value(key, at) } else { f.kerning.value(key, at) };
                let on = now.is_some_and(|(a, z)| f.kerning.find(a, z).as_ref() == Some(key));
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, format!("{key} {v}")));
                ui.painter().rect_filled(row, crate::theme::ROUND, if on { b.ink } else if resp.hovered() || resp.has_focus() { b.tile_hover } else { b.tile });
                let ink = if on { b.on_ink } else { b.ink };
                let mut path = BezPath::new();
                let mut x = 0.0;
                for c in [l, r] { if let Some(g) = f.glyphs.get(&c) { let s = f.at(g, here); path.extend((Affine::translate((x, 0.0)) * outline::path(&s.outline)).elements().iter().copied()); x += s.advance + v; } }
                draw::fill(ui.painter(), row, &(draw::to_screen(vec2(14.0, 32.0), 30.0) * path), ink);
                ui.painter().text(pos2(row.right() - if mine { 44.0 } else { 14.0 }, row.center().y), Align2::RIGHT_CENTER, signed(v), semi(14.0), if mine || on { ink } else { b.quiet });
                if !mine { if resp.clicked() { go = Some((l, r)); } continue; }
                if kerning.by_hand.contains_key(key) { ui.painter().circle_filled(pos2(row.right() - 38.0, row.center().y - 7.0), 2.5, b.red); }
                let x = Rect::from_min_max(pos2(row.right() - 36.0, row.top()), row.max);
                let away = ui.interact(x, egui::Id::unique(("no kern", key)), Sense::click()).on_hover_text(if kerning.auto { "Back to what is suggested" } else { "Remove this pair" });
                away.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Remove {key}")));
                let (c, s) = (x.center(), 4.0);
                let pen = Stroke::new(1.6, if away.hovered() { b.red } else { ink });
                ui.painter().line_segment([c - vec2(s, s), c + vec2(s, s)], pen);
                ui.painter().line_segment([c + vec2(-s, s), c + vec2(s, -s)], pen);
                if away.clicked() { kerning.remove(key); } else if resp.clicked() { go = Some((l, r)); }
            }
            let rest: Vec<(char, char)> = COMMON.iter().filter_map(|k| letters(k)).filter(|(l, r)| f.glyphs.contains_key(l) && f.glyphs.contains_key(r) && !kerned.contains(&pair(*l, *r))).collect();
            if many > 60 { note(ui, &format!("And {} smaller ones.", many - 60)); }
            if !rest.is_empty() && !kerning.auto {
                heading(ui, "Often need it");
                let across = ((ui.available_width() + 5.0) / 50.0).floor().max(4.0);
                let w = (ui.available_width() - 5.0 * (across - 1.0)) / across;
                for row in rest.chunks(across as usize) { ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 5.0; for &(l, r) in row { if tile(ui, &pair(l, r), false, w).clicked() { go = Some((l, r)); } } }); }
            }
            ui.add_space(4.0);
            if !phone { note(ui, "Arrows go from gap to gap, up and down through the weights. With Alt they move the pair by 10, with Shift too by 1."); }
            });
        });
        if let (Some(v), Some((l, r))) = (set, now) { let key = kerning.target(l, r, self.only); f.keep_pair(&mut kerning, &key); kerning.set(&key, at, v); }
        if self.sides { place(ui, "spacing", Rect::from_min_max(side.min + vec2(0.0, 42.0), side.max), |ui| scroll(ui, "spacing", |ui| self.spacing(ui))); }
        self.project.kerning = kerning;
        if let Some((l, r)) = go { self.space.go_to(l, r); self.new_pair.clear(); }
    }

    fn spacing(&mut self, ui: &mut Ui) {
        fader(ui, "All letters", &percent(self.project.spacing), &mut self.project.spacing, 0.4..=1.8, 1.0, 48.0);
        note(ui, "Gutenberg spaces each letter by the white at its sides. Change it only where your eye disagrees.");
        let c = self.letter;
        heading(ui, &format!("Only {}, after the line", names::label(c)));
        if self.family.as_ref().and_then(|f| f.glyphs.get(&c)).is_none_or(|g| g.built) { return note(ui, "It takes its space from the letter it’s made from."); }
        self.room(ui, c);
        note(ui, "In thousandths of the type size, in every weight.");
    }

    // Family: how far it goes, seen in words.

    pub fn weights(&mut self, ui: &mut Ui, stage: Rect, side: Rect) {
        let b = brand(ui);
        if self.project.widths { self.build_widths(ui); }
        let Some(f) = &self.family else { return self.nothing(ui, stage) };
        let inner = stage.shrink2(vec2(24.0, 18.0));
        if self.project.widths { return self.width_grid(ui, inner, side); }
        let mut weight = None;
        let stops = self.stops();
        if let [only] = stops[..] {
            // One weight, from the size of a title down to the size of a text.
            let mut y = inner.top();
            for (i, share) in [0.36, 0.2, 0.14, 0.1, 0.08, 0.06].into_iter().enumerate() {
                let h = inner.height() * share;
                place(ui, &format!("size {i}"), Rect::from_min_size(pos2(inner.left(), y), vec2(inner.width(), h)), |ui| line(ui, f, &vec![self.words.as_str(); i + 1].join(" "), only, 0.0, b.ink));
                y += h + inner.height() * 0.014;
            }
            return self.family_panel(ui, side);
        }
        let top = Rect::from_min_size(inner.min, vec2(inner.width(), inner.height() * 0.34));
        place(ui, "word", top, |ui| line(ui, f, &self.words, self.weight, 0.0, b.ink));
        let row = ((inner.bottom() - top.bottom() - 8.0) / stops.len() as f32).min(110.0);
        for (i, &n) in stops.iter().enumerate() {
            let r = Rect::from_min_size(pos2(inner.left(), top.bottom() + 8.0 + i as f32 * row), vec2(inner.width(), row));
            let on = self.weight == n;
            let resp = ui.interact(r, egui::Id::unique(("family", i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, weight_name(n)));
            if on || resp.hovered() { ui.painter().rect_filled(r.expand2(vec2(8.0, -1.0)), crate::theme::ROUND, b.card.gamma_multiply(if on { 1.0 } else { 0.5 })); }
            let wide = inner.width() > 420.0;
            ui.painter().text(r.left_center(), Align2::LEFT_CENTER, if wide { weight_name(n) } else { format!("{n:.0}") }, if on { semi(12.0) } else { medium(12.0) }, if on { b.ink } else { b.quiet });
            let words = Rect::from_min_max(pos2(r.left() + if wide { 96.0 } else { 38.0 }, r.top() + 2.0), r.max - vec2(0.0, 2.0));
            place(ui, &format!("family {i}"), words, |ui| line(ui, f, &self.words, n, 0.0, b.ink));
            if resp.clicked() { weight = Some(n); }
        }
        self.family_panel(ui, side);
        if let Some(w) = weight { self.weight = w; }
    }

    /// A page that needs letters, before there are any.
    pub fn nothing(&self, ui: &mut Ui, stage: Rect) {
        let b = brand(ui);
        ui.painter().text(stage.center() - vec2(0.0, 12.0), Align2::CENTER_CENTER, "No letters yet", crate::theme::bold(24.0), b.ink);
        ui.painter().text(stage.center() + vec2(0.0, 14.0), Align2::CENTER_CENTER, "Draw one, or open a drawing.", text(14.0), b.quiet);
    }

    fn family_panel(&mut self, ui: &mut Ui, side: Rect) {
        place(ui, "family", side, |ui| { choice(ui, &mut self.styling, &[(false, "Family"), (true, "Every letter")]); scroll(ui, "family", |ui| {
            if self.styling { return self.style(ui, false); }
            field(ui, "Words to look at", &mut self.words, "Hamburgo");
            self.italics(ui);
            // Only the ends that the chosen weights lean on.
            let (light, heavy) = (self.project.weights.iter().any(|w| *w < 400), self.project.weights.iter().any(|w| *w > 400));
            if !light && !heavy { return note(ui, "Regular is as you drew it. Choose more weights at any time."); }
            section(ui, "How thin, how heavy", None);
            note(ui, "Stems at the ends, beside the Regular’s. The weights between follow.");
            if light { fader(ui, "Extra Light", &percent(self.project.thin), &mut self.project.thin, 0.32..=0.85, gutenberg_core::weight::THIN.stem, 36.0); }
            if heavy { fader(ui, "Black", &percent(self.project.heavy), &mut self.project.heavy, 1.3..=2.8, gutenberg_core::weight::HEAVY.stem, 36.0); }
        }); });
    }

    /// Italics beside the upright letters: whether, how far, and which of both to look at.
    fn italics(&mut self, ui: &mut Ui) {
        let i = &mut self.project.italic;
        let was = i.on;
        if section(ui, "Italics", Some(&mut i.on)) {
            if i.on && !was { self.leaning = true; }
            faces(ui, &mut self.leaning, &[(false, upright(), "Upright", "To look at here."), (true, leaning(), "Italic", "To look at here.")]);
            fader(ui, "Slant", &format!("{:.1}°", i.angle), &mut i.angle, 2.0..=20.0, 9.0, 36.0);
            fader(ui, "Correct the curves", &percent(i.curves), &mut i.curves, 0.0..=1.5, 1.0, 36.0);
            note(ui, "Slanting alone makes an o fat on one side and thin on the other. This puts it right, in every weight. They are exported beside the upright ones.");
        }
    }

    /// The narrow and the wide family, made again when something changed and the hand is off it.
    fn build_widths(&mut self, ui: &Ui) {
        let leaning = self.leaning && self.project.italic.on;
        let p = &Project { italic: gutenberg_core::italic::Italic { on: leaning, ..self.project.italic }, ..self.project.clone() };
        if self.others.as_ref().is_some_and(|o| o.0 == *p) || (self.others.is_some() && ui.input(|i| i.pointer.any_down())) { return; }
        let make = |k: f64| Family::build(&Project { width: p.width * k, ..p.clone() }).map(|f| if leaning { f.leaning(&p.italic) } else { f });
        self.others = make(NARROW).zip(make(WIDE)).map(|(a, b)| (p.clone(), [a, b]));
    }

    /// Weights down, widths across, as families are shown on a specimen.
    fn width_grid(&mut self, ui: &mut Ui, inner: Rect, side: Rect) {
        let b = brand(ui);
        if let (Some(f), Some((_, [narrow, wide]))) = (&self.family, &self.others) {
            let head = 26.0;
            let stops = self.stops();
            let row = ((inner.height() - head) / stops.len() as f32).min(120.0);
            let words = if self.words.chars().count() > 9 { self.words.chars().take(9).collect::<String>() } else { self.words.clone() };
            let gap = 18.0;
            let shares = [NARROW, 1.0, WIDE].map(|k| k as f32 / (NARROW + 1.0 + WIDE) as f32);
            let mut x = inner.left();
            for ((f, name), share) in [(narrow, "Condensed"), (f, "Normal"), (wide, "Extended")].into_iter().zip(shares) {
                let w = (inner.width() - gap * 2.0) * share;
                ui.painter().text(pos2(x, inner.top() + 8.0), Align2::LEFT_CENTER, name, medium(12.0), b.quiet);
                for (i, n) in stops.iter().enumerate() {
                    let r = Rect::from_min_size(pos2(x, inner.top() + head + i as f32 * row), vec2(w, row));
                    place(ui, &format!("{name} {n}"), r.shrink2(vec2(0.0, 3.0)), |ui| line(ui, f, &words, *n, 0.0, b.ink));
                }
                x += w + gap;
            }
        }
        self.family_panel(ui, side);
    }

    // Export: the font as a sheet of type, and what to make of it.

    pub fn export(&mut self, ui: &mut Ui, stage: Rect, side: Rect, phone: bool) {
        let b = brand(ui);
        let Some(f) = &self.family else { return self.nothing(ui, stage) };
        let count = f.glyphs.len();
        let inner = stage.shrink2(vec2(24.0, 20.0));
        let known = |s: &str| s.chars().filter(|c| f.glyphs.contains_key(c)).collect::<String>();
        let weights = f.weights.clone();
        // A few of the weights there are, from one end to the other.
        let some = |k: f64| weights[((weights.len() - 1) as f64 * k).round() as usize] as f64;
        let mut rows = vec![(known(&self.project.name), some(1.0), 1.6)];
        if inner.height() > 260.0 { rows.extend([("ABCDEFGHIJKLMNOPQRSTUVWXYZ", some(0.0)), ("abcdefghijklmnopqrstuvwxyz", some(0.33)), ("0123456789 ãçéõ &?!", some(0.7))].map(|(s, w)| (known(s), w, 1.0))); }
        let all: f32 = rows.iter().map(|r| r.2).sum();
        let mut y = inner.top();
        for (i, (words, w, share)) in rows.iter().enumerate() {
            let h = inner.height() * share / all;
            place(ui, &format!("specimen {i}"), Rect::from_min_size(pos2(inner.left(), y), vec2(inner.width(), h)).shrink2(vec2(0.0, h * 0.12)), |ui| line(ui, f, words, *w, 0.0, b.ink));
            y += h;
        }
        let mut go = false;
        place(ui, "export", side, |ui| scroll(ui, "export", |ui| {
            title(ui, &many(count, "character"), &match weights[..] { [one] => format!("In {}, with your kerning.", weight_name(one as f64)), _ => format!("In {} weights, {} to {}, with your kerning.", weights.len(), weight_name(weights[0] as f64), weight_name(weights[weights.len() - 1] as f64)) });
            field(ui, "Name", &mut self.project.name, "The font’s name");
            field(ui, "Designer", &mut self.project.designer, "Your name");
            ui.add_space(2.0);
            if weights.len() > 1 { choice(ui, &mut self.what, &[(What::One, "One, variable"), (What::All, &format!("{} fonts", weights.len()))]); }
            heading(ui, "Versions");
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let w = (ui.available_width() - 20.0) / 6.0;
                for (k, path) in KINDS.iter().zip(crate::inspect::version_pictures()) { let on = self.project.made.contains(k); if picture_tile(ui, path, k.name(), on, w).clicked() { if !on { self.project.made.insert(*k); } else if self.project.made.len() > 1 { self.project.made.remove(k); } } }
            });
            if self.project.italic.on { note(ui, "With italics, set on the Family page."); }
            if weights.len() > 1 && self.what == What::One && self.project.made.iter().any(|k| *k != Kind::Plain) { note(ui, "Only Plain can be variable. The others come as one font for each weight."); }
            if phone { weight_picker(ui, &mut self.project.weights); faces(ui, &mut self.project.widths, &[(false, one_width(), "One width", ""), (true, three_widths(), "Three widths", "A condensed and an extended family beside it.")]); }
            faces(ui, &mut self.format, &[(Format::Ttf, Face::Word("TTF"), "For apps", "To install on a computer."), (Format::Woff2, Face::Word("WOFF2"), "For sites", "Smaller, for browsers.")]);
            if self.is_sample() { note(ui, "The sample is Inter Regular, by The Inter Project Authors. What you export from it stays under its licence, the SIL Open Font License."); }
            ui.add_space(6.0);
            go = primary(ui, "Export", true).clicked();
        }));
        if go {
            match self.files_out() { Ok(files) => { self.seen[1] = true; platform::save(files, self.saved.0.clone(), ui.ctx().clone()) }, Err(e) => self.message = Some(e) }
        }
    }
}

fn kerned_by_hand(k: &gutenberg_core::Kerning, key: &str) -> bool { k.regular.contains_key(key) || k.by_hand.contains_key(key) }

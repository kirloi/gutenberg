//! The kerning space: write in it, and put the caret between two letters to kern them.

use crate::draw;
use crate::theme::{brand, medium, semi};
use gutenberg_core::kurbo::{Affine, BezPath};
use gutenberg_core::kerning::stop;
use gutenberg_core::{outline, Family};
use egui::{pos2, vec2, Align2, Event, Key, Rect, Sense, Ui};

pub struct Space {
    pub text: Vec<char>,
    /// Between which letters: `caret` letters are before it.
    pub caret: usize,
    held: Option<(f64, f32)>,
}

/// What happened this frame: kern the pair at the caret by this much more, and go so many weights up.
#[derive(Default)]
pub struct Outcome { pub change: Option<f64>, pub step: i32, pub weight: Option<f64> }

struct Row { from: usize, to: usize, x: Vec<f64> }

impl Space {
    pub fn new(text: &str) -> Space { Space { text: text.chars().collect(), caret: 1, held: None } }

    pub fn pair(&self) -> Option<(char, char)> {
        let (l, r) = (*self.text.get(self.caret.checked_sub(1)?)?, *self.text.get(self.caret)?);
        (l != '\n' && r != '\n').then_some((l, r))
    }

    /// Puts the caret on this pair, writing it at the end when it isn't there.
    pub fn go_to(&mut self, l: char, r: char) {
        if let Some(i) = self.text.windows(2).position(|w| w == [l, r]) { self.caret = i + 1; return; }
        if self.text.last().is_some_and(|c| !c.is_whitespace()) { self.text.push(' '); }
        self.text.extend([l, r]);
        self.caret = self.text.len() - 1;
    }

    pub fn write(&mut self, s: &str, f: &Family) {
        for c in s.chars().filter(|c| *c == '\n' || f.glyphs.contains_key(c)) {
            if self.text.len() >= 400 { break; }
            self.text.insert(self.caret, c);
            self.caret += 1;
        }
    }

    /// Rows that fit `width` units, broken at spaces where there are any.
    fn rows(&self, f: &Family, weight: f64, width: f64) -> Vec<Row> {
        let step = |i: usize| -> f64 {
            let c = self.text[i];
            let own = f.glyphs.get(&c).map_or(0.0, |g| f.advance(g, weight));
            own + self.text.get(i + 1).map_or(0.0, |&n| f.kern(c, n, weight))
        };
        let steps: Vec<f64> = (0..self.text.len()).map(step).collect();
        let mut rows = vec![];
        let mut from = 0;
        while from <= self.text.len() {
            let (mut x, mut i, mut space) = (0.0, from, None);
            let mut hard = false;
            while i < self.text.len() {
                if self.text[i] == '\n' { hard = true; break; }
                if self.text[i] == ' ' { space = Some(i + 1); } else if x + steps[i] > width && i > from { break; }
                x += steps[i];
                i += 1;
            }
            let end = if i == self.text.len() || hard { i } else { space.filter(|&s| s > from).unwrap_or(i) };
            let mut at = vec![0.0];
            for s in &steps[from..end] { at.push(at.last().unwrap() + s); }
            rows.push(Row { from, to: end, x: at });
            if end == self.text.len() && !hard { break; }
            from = if hard { end + 1 } else { end };
        }
        rows
    }

    pub fn show(&mut self, ui: &mut Ui, f: &Family, weight: f64) -> Outcome {
        let b = brand(ui);
        let area = ui.max_rect();
        let id = egui::Id::unique("kerning");
        let resp = ui.interact(area, id, Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::Text);
        resp.widget_info(|| egui::WidgetInfo::text_edit(true, "", self.text.iter().collect::<String>(), "Kerning space"));
        self.caret = self.caret.min(self.text.len());
        let mut change = None;
        let mut step = 0;

        // Writing.
        if resp.clicked() || resp.drag_started() { resp.request_focus(); }
        let writing = resp.has_focus();
        if writing {
            ui.memory_mut(|m| m.set_focus_lock_filter(id, egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() }));
            for e in ui.input(|i| i.filtered_events(&egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() })) {
                match e {
                    Event::Text(t) => self.write(&t, f),
                    Event::Paste(t) => self.write(&t, f),
                    Event::Ime(egui::ImeEvent::Commit(t)) => self.write(&t, f),
                    Event::Key { key, pressed: true, modifiers: m, .. } => match key {
                        Key::ArrowLeft | Key::ArrowRight if m.alt => change = Some(if m.shift { 1.0 } else { 10.0 } * if key == Key::ArrowLeft { -1.0 } else { 1.0 }),
                        Key::ArrowUp => step -= 1,
                        Key::ArrowDown => step += 1,
                        Key::ArrowLeft => self.caret = self.caret.saturating_sub(1),
                        Key::ArrowRight => self.caret = (self.caret + 1).min(self.text.len()),
                        Key::Home => self.caret = 0,
                        Key::End => self.caret = self.text.len(),
                        Key::Backspace if self.caret > 0 => { self.caret -= 1; self.text.remove(self.caret); }
                        Key::Delete if self.caret < self.text.len() => { self.text.remove(self.caret); }
                        Key::Enter => self.write("\n", f),
                        _ => {}
                    },
                    _ => {}
                }
            }
        }

        // As large as fits, down to a size still good to judge; past that the text moves up with the caret.
        let m = &f.metrics;
        let (up, down) = (m.ascender.max(m.cap) + 190.0, 240.0 - m.descender.min(0.0) * 0.4);
        let tall = (up + down) / 1000.0;
        let mut size = (area.height() as f64 / tall).min(190.0);
        let mut rows;
        loop {
            rows = self.rows(f, weight, area.width() as f64 / size * 1000.0);
            if rows.len() as f64 * tall * size <= area.height() as f64 + 1.0 || size <= 54.0 { break; }
            size = (size * 0.94).max(54.0);
        }
        let k = size / 1000.0;
        let line = tall * size;
        let on = rows.iter().rposition(|r| self.caret >= r.from).unwrap_or(0);
        let all = rows.len() as f64 * line;
        let room = area.height() as f64;
        let top = if all <= room { (room - all) / 2.0 } else { (room / 2.0 - (on as f64 + 0.5) * line).clamp(room - all, 0.0) };
        let base = |i: usize| area.top() + (top + i as f64 * line + up * k) as f32;
        let x_of = |r: &Row, i: usize| area.left() + (r.x[i - r.from] * k) as f32;

        // The caret goes to the nearest gap. Pulling sideways from there kerns it.
        let at_pointer = |p: egui::Pos2| -> usize {
            let i = (0..rows.len()).min_by(|&a, &b| { let d = |i: usize| (base(i) - (m.x_height * k / 2.0) as f32 - p.y).abs(); d(a).total_cmp(&d(b)) }).unwrap_or(0);
            let r = &rows[i];
            (r.from..=r.to).min_by(|&a, &b| (x_of(r, a) - p.x).abs().total_cmp(&(x_of(r, b) - p.x).abs())).unwrap_or(r.from)
        };
        if resp.clicked() { if let Some(p) = resp.interact_pointer_pos() { self.caret = at_pointer(p); } }
        if resp.drag_started() {
            if let Some(p) = ui.input(|i| i.pointer.press_origin()) {
                self.caret = at_pointer(p);
                self.held = self.pair().map(|(l, r)| (f.kern(l, r, weight), p.x));
            }
        }
        if let (true, Some((start, x)), Some(p), Some((l, r))) = (resp.dragged(), self.held, resp.interact_pointer_pos(), self.pair()) {
            let goal = (start + (p.x - x) as f64 / k).round();
            change = Some(goal - f.kern(l, r, weight));
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        if resp.drag_stopped() { self.held = None; }

        let p = ui.painter().with_clip_rect(ui.clip_rect());
        for (i, r) in rows.iter().enumerate() {
            let y = base(i);
            let box_ = Rect::from_min_max(pos2(area.left() - 12.0, y - (up * k) as f32), pos2(area.right() + 12.0, y + (down * k) as f32));
            if !box_.intersects(p.clip_rect()) { continue; }
            let mut path = BezPath::new();
            for j in r.from..r.to {
                if let Some(g) = f.glyphs.get(&self.text[j]) { path.extend((Affine::translate((r.x[j - r.from], 0.0)) * outline::path(&f.at(g, weight).outline)).elements().iter().copied()); }
            }
            draw::fill(&p, box_, &(draw::to_screen(vec2(12.0, (up * k) as f32), size as f32) * path), b.ink);
            // What is already kerned, under its gap.
            for j in (r.from + 1)..r.to {
                let v = f.kern(self.text[j - 1], self.text[j], weight);
                if v != 0.0 && j != self.caret { p.text(pos2(x_of(r, j), y + (0.09 * size) as f32 + 9.0), Align2::CENTER_CENTER, crate::app::signed(v), medium(10.5), b.quiet); }
            }
        }
        // The caret, and the value it stands for.
        let r = &rows[on];
        let (x, y) = (x_of(r, self.caret.min(r.to)), base(on));
        p.rect_filled(Rect::from_min_max(pos2(x - 1.0, y - ((m.cap + 90.0) * k) as f32), pos2(x + 1.0, y + (0.05 * size) as f32)), 0.0, b.red);
        if let Some((l, r)) = self.pair() {
            let g = p.layout_no_wrap(crate::app::signed(f.kern(l, r, weight)), semi(13.0), egui::Color32::WHITE);
            let chip = Rect::from_center_size(pos2(x, y + (0.05 * size) as f32 + 10.0), g.size() + vec2(14.0, 5.0));
            let chip = chip.translate(vec2((area.left() - chip.left()).max(0.0) - (chip.right() - area.right()).max(0.0), 0.0));
            p.rect_filled(chip, crate::theme::ROUND, b.solid_red);
            p.galley(chip.center() - g.size() / 2.0, g, egui::Color32::WHITE);
        }
        if writing {
            // Brings up the keyboard on a phone.
            let caret = Rect::from_min_max(pos2(x, y - (m.cap * k) as f32), pos2(x + 1.0, y));
            ui.ctx().output_mut(|o| o.ime = Some(egui::output::IMEOutput { purpose: egui::IMEPurpose::Normal, rect: area, cursor_rect: caret, should_interrupt_composition: false }));
        }
        Outcome { change, step, weight: None }
    }
}

impl Space {
    /// The line with the caret in every weight, under each other and lined up at the pair.
    pub fn show_all(&mut self, ui: &mut Ui, f: &Family, weight: f64, stops: &[f64]) -> Outcome {
        let b = brand(ui);
        let area = ui.max_rect();
        let m = &f.metrics;
        self.caret = self.caret.min(self.text.len());
        let (mut from, mut to) = (self.caret, self.caret);
        while from > 0 && self.text[from - 1] != '\n' { from -= 1; }
        while to < self.text.len() && self.text[to] != '\n' { to += 1; }
        let name = if area.width() > 560.0 { 86.0 } else { 34.0 };
        let row = (area.height() / stops.len() as f32).min(130.0);
        let top = area.center().y - row * stops.len() as f32 / 2.0;
        let k = (row as f64 * 0.62 / m.cap.max(m.ascender)).min(0.13);
        // Smaller when that shows the whole line, but never too small to judge.
        let widest = |w: f64| (from..to).map(|j| f.glyphs.get(&self.text[j]).map_or(0.0, |g| f.advance(g, w))).sum::<f64>();
        let fits = (area.width() - name - 56.0) as f64 / widest(900.0).max(widest(200.0)).max(1.0);
        let k = k.min(fits.max(0.027));
        let mut out = Outcome::default();
        for (at, &w) in stops.iter().enumerate() {
            let i = stop(w);
            let r = Rect::from_min_size(pos2(area.left(), top + at as f32 * row), vec2(area.width(), row));
            let on = weight == w;
            let resp = ui.interact(r, egui::Id::unique(("weight row", i)), Sense::click_and_drag());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, crate::app::weight_name(w)));
            if on { ui.painter().rect_filled(r.expand2(vec2(8.0, 0.0)), 4.0, b.card); } else if resp.hovered() { ui.painter().rect_filled(r.expand2(vec2(8.0, 0.0)), 4.0, b.card.gamma_multiply(0.5)); }
            let label = if name > 60.0 { crate::app::weight_name(w) } else { format!("{w:.0}") };
            ui.painter().text(pos2(r.left(), r.center().y), Align2::LEFT_CENTER, label, if on { semi(12.0) } else { medium(12.0) }, if on { b.ink } else { b.quiet });
            let mut x = vec![0.0];
            for j in from..to {
                let own = f.glyphs.get(&self.text[j]).map_or(0.0, |g| f.advance(g, w));
                let next = if j + 1 < to { f.kern(self.text[j], self.text[j + 1], w) } else { 0.0 };
                x.push(x.last().unwrap() + own + next);
            }
            let words = Rect::from_min_max(pos2(r.left() + name, r.top()), pos2(r.right() - 48.0, r.bottom()));
            // From the start while it fits; otherwise the pair stays in the middle.
            let (whole, gap) = (*x.last().unwrap() * k, x[self.caret - from] * k);
            let room = words.width() as f64;
            let slide = if whole <= room { 0.0 } else { (room / 2.0 - gap).clamp(room - whole, 0.0) };
            let base = r.center().y + (m.cap * k / 2.0) as f32;
            let mut path = BezPath::new();
            for j in from..to { if let Some(g) = f.glyphs.get(&self.text[j]) { path.extend((Affine::translate((x[j - from], 0.0)) * outline::path(&f.at(g, w).outline)).elements().iter().copied()); } }
            let p = ui.painter().with_clip_rect(words.expand2(vec2(3.0, 0.0)).intersect(ui.clip_rect()));
            let sheet = Rect::from_min_max(pos2(words.left() - 4.0, r.top() - 10.0), pos2(words.right() + 4.0, r.bottom() + 10.0));
            draw::fill(&p, sheet, &(draw::to_screen(vec2(4.0 + slide as f32, base - sheet.top()), (k * 1000.0) as f32) * path), b.ink);
            if let Some((l, z)) = self.pair() {
                let at = words.left() + (slide + gap) as f32;
                p.rect_filled(Rect::from_min_max(pos2(at - 0.75, base - ((m.cap + 60.0) * k) as f32), pos2(at + 0.75, base + 5.0)), 0.0, b.red.gamma_multiply(if on { 1.0 } else { 0.55 }));
                let v = f.kern(l, z, w);
                let hand = f.kerning.find(l, z).is_some_and(|key| f.kerning.is_by_hand(&key, i));
                ui.painter().text(pos2(r.right(), r.center().y), Align2::RIGHT_CENTER, crate::app::signed(v), semi(13.0), if on || hand { b.ink } else { b.quiet });
                if hand { ui.painter().circle_filled(pos2(r.right() + 4.0, r.center().y - 8.0), 2.5, b.red); }
                if resp.drag_started() { self.held = ui.input(|i| i.pointer.press_origin()).map(|p| (v, p.x)); out.weight = Some(w); }
                if let (true, Some((start, x0)), Some(q)) = (resp.dragged(), self.held, resp.interact_pointer_pos()) {
                    out.weight = Some(w);
                    out.change = Some((start + (q.x - x0) as f64 / k).round() - v);
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                }
                if resp.drag_stopped() { self.held = None; }
            }
            if resp.clicked() {
                out.weight = Some(w);
                if let Some(q) = resp.interact_pointer_pos().filter(|q| words.contains(*q)) {
                    let near = |j: &usize| (words.left() as f64 + slide + x[*j] * k - q.x as f64).abs();
                    self.caret = from + (0..x.len()).min_by(|a, b| near(a).total_cmp(&near(b))).unwrap_or(0);
                }
            }
        }
        out
    }
}

/// Pairs that need kerning in most typefaces, for a start.
pub const COMMON: &[&str] = &["AV", "AT", "AY", "AW", "LT", "LV", "LY", "PA", "TA", "VA", "YA", "FA", "To", "Ta", "Te", "Tr", "Va", "Vo", "Ya", "Yo", "Wa", "Ry", "ry", "ra", "fo", "ka", "r.", "f.", "T.", "V.", "Y.", "P."];

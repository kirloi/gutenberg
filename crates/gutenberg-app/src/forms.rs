//! Joined letters and other forms of a letter: begun from the letters there are, and drawn like any other.

use crate::app::{App, Tab};
use crate::parts::*;
use egui::Ui;
use gutenberg_core::names::{self, SWASH};

/// A form as other apps have it in their menus.
pub fn set(n: u8) -> String { if n == SWASH { "Swashes".into() } else { format!("Set {n}") } }

/// What happens with it in a font.
pub fn what_it_is(c: char) -> String {
    match (names::parts(c), names::other(c)) {
        (Some(p), _) => format!("Takes the place of {} by itself, wherever they are written side by side.", p.into_iter().map(String::from).collect::<Vec<_>>().join(" and ")),
        (_, Some((k, SWASH))) => format!("Takes the place of {k} where someone turns on Swashes in their app."),
        (_, Some((k, n))) => format!("Takes the place of {k} where someone turns on Stylistic Set {n} in their app."),
        _ => String::new(),
    }
}

impl App {
    /// Under the card of the font: letters to join, and more forms of the one that is chosen.
    pub fn more_forms(&mut self, ui: &mut Ui) {
        let Some(f) = &self.family else { return };
        let there = |c: char| f.glyphs.get(&c).is_some_and(|g| !g.masters[1].outline.is_empty());
        let mut new = None;
        let mut wrong = None;
        // Which of the usual ones could be made and aren't.
        let usual: Vec<&str> = names::USUAL.into_iter().filter(|s| s.chars().all(there) && names::joined(s).is_some_and(|c| !there(c))).collect();
        let k = names::plain(self.letter);
        let plain = !names::is_form(k) && names::base(k) == k && there(k);
        section(ui, "Ligatures and alternates", None);
        note(ui, "Joined letters, like fi, go in by themselves. Other forms are turned on in the app you write in.");
        if !usual.is_empty() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let w = (ui.available_width() - 24.0) / 5.0;
                for s in &usual { if tile(ui, s, false, w).on_hover_text(format!("Join {s}")).clicked() { new = names::joined(s); } }
            });
        }
        let r = field(ui, "Other letters to join", &mut self.join, "Th");
        let go = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let word = self.join.trim();
        if button(ui, "Join them", !word.is_empty()).clicked() || (go && !word.is_empty()) {
            match names::joined(word) { Some(c) => new = Some(c), None => wrong = Some("Two letters or signs can be joined, or three small letters. Accents can’t.".to_string()) }
        }
        if plain {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                // The first number that is free.
                let next = (1..SWASH).filter_map(|n| names::another(k, n)).find(|c| !there(*c));
                if let Some(c) = next { if button(ui, &format!("Another {k}"), true).on_hover_text(what_it_is(c)).clicked() { new = Some(c); } }
                if let Some(c) = names::another(k, SWASH).filter(|c| !there(*c)) { if button(ui, &format!("A swash {k}"), true).on_hover_text(what_it_is(c)).clicked() { new = Some(c); } }
            });
        }
        if let Some(c) = new {
            // One that is there already is only opened.
            let done = if there(c) { Ok(()) } else { self.project.begin_form(f, c) };
            match done { Ok(()) => { self.join.clear(); self.turn_to(c); self.go(Tab::Draw); } Err(e) => wrong = Some(e) }
        }
        if wrong.is_some() { self.message = wrong; }
    }
}

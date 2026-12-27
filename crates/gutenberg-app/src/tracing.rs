//! A photo of letters on paper: what was found in it, laid over it, until it is right.

use crate::app::{scroll, App, Tab};
use crate::draw;
use crate::parts::*;
use crate::theme::brand;
use crate::window::place;
use egui::{pos2, vec2, Color32, Rect, Ui};
use gutenberg_core::kurbo::{Affine, BezPath, Shape as _};
use gutenberg_core::photo::{self, How, Photo, Traced};
use gutenberg_core::sketch::Drawings;
use gutenberg_core::{outline, sheet, Layer};

pub struct Tracing {
    pub name: String,
    photo: Photo,
    pub how: How,
    /// What it was traced with, so that it is done again only when something else is asked for.
    done: How,
    pub found: Traced,
    texture: Option<egui::TextureHandle>,
    seen: bool,
}

impl Tracing {
    pub fn new(name: &str, bytes: &[u8]) -> Result<Tracing, String> {
        let photo = photo::read(bytes)?;
        let how = How::default();
        let how = How { turn: photo.straighten(&how), ..how };
        let found = photo.trace(&how);
        Ok(Tracing { name: name.into(), photo, how, done: how, found, texture: None, seen: true })
    }
}

impl App {
    /// The photo with its letters over it, and what to change about them.
    pub fn tracing(&mut self, ui: &mut Ui, stage: Rect, side: Rect, phone: bool) {
        let b = brand(ui);
        let Some(t) = &mut self.photo else { return };
        let (stage, side) = if phone { let cut = stage.top() + (stage.height() + side.height().max(0.0)) * 0.45; (Rect::from_min_max(stage.min, pos2(stage.right(), cut)), Rect::from_min_max(pos2(stage.left() + 14.0, cut + 6.0), stage.max.max(side.max) - vec2(14.0, 0.0))) } else { (stage, side) };
        if t.how != t.done { t.done = t.how; t.found = t.photo.trace(&t.how); }
        let (w, h) = (t.photo.width as f32, t.photo.height as f32);
        let texture = t.texture.get_or_insert_with(|| ui.ctx().load_texture("photo", egui::ColorImage::from_gray([t.photo.width, t.photo.height], &t.photo.picture()), egui::TextureOptions::LINEAR)).id();
        place(ui, "photo", stage, |ui| {
            let room = stage.shrink(20.0);
            let k = (room.width() / w).min(room.height() / h);
            let at = Rect::from_center_size(room.center(), vec2(w, h) * k);
            let p = ui.painter().with_clip_rect(stage);
            p.rect_filled(at, 0.0, Color32::WHITE);
            if t.seen { p.image(texture, at, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::from_white_alpha(120)); }
            let to = Affine::translate(((at.left() - stage.left()) as f64, (at.top() - stage.top()) as f64)) * Affine::scale(k as f64) * t.photo.back(t.how.turn);
            let all: BezPath = t.found.shapes.iter().flat_map(|s| (to * s.clone()).elements().to_vec()).collect();
            // Holes run the other way round here, so they stay open.
            draw::fill(&p, stage, &all, b.solid_red.gamma_multiply(if t.seen { 0.75 } else { 1.0 }));
        });
        let n = t.found.shapes.len();
        let (mut go, mut leave, mut one) = (false, false, false);
        place(ui, "trace", side, |ui| scroll(ui, "trace", |ui| {
            heading(ui, &match n { 0 => "Nothing found".to_string(), 1 => "One shape".into(), n => format!("{n} shapes") });
            note(ui, if n == 0 { "Make the ink darker, or leave out fewer specks." } else { "Red is what will be used. Change it until it covers the ink and nothing else." });
            let percent = |v: f64| format!("{:.0}%", v * 100.0);
            fader(ui, "Ink", &percent(t.how.ink), &mut t.how.ink, 0.15..=0.85, 0.5, 34.0);
            fader(ui, "Smooth", &percent(t.how.smooth), &mut t.how.smooth, 0.0..=1.0, 0.35, 34.0);
            fader(ui, "Leave out specks", &percent(t.how.specks), &mut t.how.specks, 0.0..=0.3, 0.06, 34.0);
            fader(ui, "Turn", &format!("{:.1}°", t.how.turn), &mut t.how.turn, -15.0..=15.0, 0.0, 34.0);
            toggle(ui, "Straighten", "Sides that are nearly level or upright become so.", &mut t.how.neat);
            toggle(ui, "Show the photo", "", &mut t.seen);
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if self.project.mark { one = primary(ui, "Put it in the logotype", n > 0).clicked(); } else { go = primary(ui, "Name the letters", n > 0).clicked(); }
                leave = button(ui, "Leave it", true).clicked();
            });
            ui.add_space(4.0);
            let c = self.letter;
            if !self.project.mark { one = button(ui, &format!("Put it all in {}", gutenberg_core::names::label(c)), n > 0).on_hover_text("As a layer of the letter that is open.").clicked(); }
        }));
        if go {
            let t = self.photo.take().unwrap();
            // It adds to the font that is open, unless that is only the sample.
            let stem = t.name.rsplit_once('.').map_or(t.name.as_str(), |k| k.0).to_string();
            if self.is_sample() || self.project.is_blank() { self.make_room(&stem); self.fresh(); }
            self.source_name = String::new();
            self.source = None;
            let loose = sheet::in_order(t.found.shapes);
            self.bring(Drawings { loose, ..Default::default() }, &crate::platform::Picked { name: t.name, bytes: vec![], path: None });
        } else if one {
            let t = self.photo.take().unwrap();
            self.put_in(t.found.shapes.iter().flat_map(|s| s.elements().to_vec()).collect());
        } else if leave { self.photo = None; }
    }

    /// Shapes of any size as a layer of the letter that is open, on the baseline and as tall as letters like it are.
    fn put_in(&mut self, p: BezPath) {
        let m = self.project.heights.on(self.family.as_ref().map_or(Default::default(), |f| f.metrics));
        let c = self.letter;
        let (low, top) = (if "gpqyj".contains(c) { m.descender } else { 0.0 }, if !c.is_lowercase() { m.cap } else if "bdfhklt".contains(c) { m.ascender } else { m.x_height });
        let b = p.bounding_box();
        let k = (top - low) / b.height().max(1.0);
        let p = Affine::translate((60.0, low)) * Affine::scale(k) * Affine::translate((-b.x0, -b.y0)) * p;
        self.weight = 400.0;
        self.go(Tab::Draw);
        self.add_layer(Layer::new("Photo", &outline::from_path(&p), gutenberg_core::Mode::Add));
    }
}

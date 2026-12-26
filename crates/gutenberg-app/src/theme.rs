//! The look shared with Taboret and Shekel: white drawers on light grey, one red, ink for what is chosen.

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle, Theme, Ui, Visuals};
use std::sync::Arc;

#[derive(Clone, Copy)]
pub struct Brand {
    pub page: Color32,
    pub card: Color32,
    pub tile: Color32,
    pub tile_hover: Color32,
    /// Behind the large type of a drawer. Apart from the page, or the drawer seems cut.
    pub hero: Color32,
    pub ink: Color32,
    pub on_ink: Color32,
    pub quiet: Color32,
    pub red: Color32,
    /// Dark enough for white text on it, light or dark.
    pub solid_red: Color32,
}

/// The corner of everything that can be pressed, and of what floats over the page.
pub const ROUND: f32 = 4.0;
pub const FLOAT: f32 = 8.0;

const fn hex(v: u32) -> Color32 { Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8) }

pub const LIGHT: Brand = Brand {
    page: hex(0xF2F2F5), card: hex(0xFFFFFF), tile: hex(0xF2F2F5), tile_hover: hex(0xE5E5EA), hero: hex(0xE3E3E8),
    ink: hex(0x1D1D1F), on_ink: hex(0xFFFFFF), quiet: hex(0x6B6B70), red: hex(0xE62B21), solid_red: hex(0xE0271D),
};
pub const DARK: Brand = Brand {
    page: hex(0x161617), card: hex(0x242426), tile: hex(0x343437), tile_hover: hex(0x444448), hero: hex(0x343437),
    ink: hex(0xF5F5F7), on_ink: hex(0x1D1D1F), quiet: hex(0xA6A6AB), red: hex(0xFF453A), solid_red: hex(0xE0271D),
};

pub fn brand(ui: &Ui) -> Brand { if ui.visuals().dark_mode { DARK } else { LIGHT } }

pub fn medium(size: f32) -> FontId { FontId::new(size, FontFamily::Name("medium".into())) }
pub fn semi(size: f32) -> FontId { FontId::new(size, FontFamily::Name("semi".into())) }
pub fn bold(size: f32) -> FontId { FontId::new(size, FontFamily::Name("bold".into())) }
pub fn text(size: f32) -> FontId { FontId::proportional(size) }

pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::empty();
    let faces: [(&str, &'static [u8], FontFamily); 4] = [
        ("regular", include_bytes!("../assets/Inter-Regular.otf"), FontFamily::Proportional),
        ("medium", include_bytes!("../assets/Inter-Medium.otf"), FontFamily::Name("medium".into())),
        ("semi", include_bytes!("../assets/Inter-SemiBold.otf"), FontFamily::Name("semi".into())),
        ("bold", include_bytes!("../assets/Inter-Bold.otf"), FontFamily::Name("bold".into())),
    ];
    for (name, bytes, family) in faces {
        fonts.font_data.insert(name.into(), Arc::new(FontData::from_static(bytes)));
        fonts.families.insert(family, vec![name.into()]);
    }
    fonts.families.insert(FontFamily::Monospace, vec!["regular".into()]);
    ctx.set_fonts(fonts);
    for (theme, b, mut v) in [(Theme::Light, LIGHT, Visuals::light()), (Theme::Dark, DARK, Visuals::dark())] {
        v.panel_fill = b.page;
        v.window_fill = b.card;
        v.extreme_bg_color = b.tile;
        v.override_text_color = Some(b.ink);
        v.selection.bg_fill = b.red.gamma_multiply(0.28);
        v.selection.stroke = Stroke::new(1.5, b.red);
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open, &mut v.widgets.noninteractive] {
            w.corner_radius = CornerRadius::same(ROUND as u8);
            w.bg_stroke = Stroke::NONE;
            w.fg_stroke = Stroke::new(1.0, b.ink);
            w.expansion = 0.0;
        }
        v.widgets.inactive.bg_fill = b.tile;
        v.widgets.hovered.bg_fill = b.tile_hover;
        ctx.style_mut_of(theme, |s| {
            s.visuals = v.clone();
            s.text_styles = [(TextStyle::Body, text(14.0)), (TextStyle::Button, medium(14.0)), (TextStyle::Small, text(12.0)), (TextStyle::Heading, bold(16.0)), (TextStyle::Monospace, text(14.0))].into();
            s.spacing.item_spacing = egui::vec2(8.0, 8.0);
            s.interaction.selectable_labels = false;
            s.spacing.scroll = egui::style::ScrollStyle::floating();
        });
    }
}

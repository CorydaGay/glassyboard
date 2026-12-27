use crate::library::storage::{AppSettings, ThemePreset};
use eframe::egui::{self, Color32, Margin, Rounding, Stroke, Visuals};

pub const ACCENT_PRESETS: &[(&str, [u8; 3])] = &[
    ("Electric Indigo", [99, 140, 255]),
    ("Neon Cyan", [45, 212, 191]),
    ("Violet Pulse", [168, 85, 247]),
    ("Coral Flame", [251, 113, 133]),
    ("Emerald Glow", [52, 211, 153]),
    ("Amber Gold", [251, 191, 36]),
];

#[derive(Clone, Copy)]
pub struct ThemeColors {
    pub bg_base: Color32,
    pub bg_glow_top: Color32,
    pub bg_glow_bottom: Color32,
    pub glass_panel: Color32,
    pub glass_card: Color32,
    pub glass_card_hover: Color32,
    pub glass_border: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
}

impl ThemeColors {
    pub fn from_settings(settings: &AppSettings) -> Self {
        let [ar, ag, ab] = settings.accent_rgb;
        let accent = Color32::from_rgb(ar, ag, ab);
        let accent_soft = Color32::from_rgba_unmultiplied(ar, ag, ab, 44);
        let (bg_base, bg_glow_top, bg_glow_bottom, glass_panel, glass_card, glass_card_hover) = match settings.theme {
            ThemePreset::ObsidianGlass => (
                Color32::from_rgb(11, 13, 20), Color32::from_rgba_unmultiplied(ar, ag, ab, 24),
                Color32::from_rgba_unmultiplied(120, 60, 220, 20), Color32::from_rgba_unmultiplied(20, 23, 35, 218),
                Color32::from_rgba_unmultiplied(28, 32, 48, 205), Color32::from_rgba_unmultiplied(38, 44, 66, 228),
            ),
            ThemePreset::MidnightFrost => (
                Color32::from_rgb(13, 18, 28), Color32::from_rgba_unmultiplied(56, 189, 248, 26),
                Color32::from_rgba_unmultiplied(ar, ag, ab, 22), Color32::from_rgba_unmultiplied(22, 30, 46, 215),
                Color32::from_rgba_unmultiplied(30, 41, 62, 205), Color32::from_rgba_unmultiplied(40, 54, 80, 230),
            ),
            ThemePreset::DeepNebula => (
                Color32::from_rgb(16, 11, 24), Color32::from_rgba_unmultiplied(168, 85, 247, 28),
                Color32::from_rgba_unmultiplied(ar, ag, ab, 22), Color32::from_rgba_unmultiplied(28, 20, 42, 215),
                Color32::from_rgba_unmultiplied(38, 28, 56, 205), Color32::from_rgba_unmultiplied(50, 38, 74, 230),
            ),
        };
        Self {
            bg_base, bg_glow_top, bg_glow_bottom, glass_panel, glass_card, glass_card_hover,
            glass_border: Color32::from_rgba_unmultiplied(255, 255, 255, 24),
            text_primary: Color32::from_rgb(241, 245, 255),
            text_muted: Color32::from_rgb(148, 160, 184),
            accent, accent_soft,
            success: Color32::from_rgb(52, 211, 153),
            warning: Color32::from_rgb(251, 191, 36),
            danger: Color32::from_rgb(248, 113, 113),
        }
    }
}

pub fn apply_theme(ctx: &egui::Context, settings: &AppSettings) -> ThemeColors {
    let c = ThemeColors::from_settings(settings);
    let mut v = Visuals::dark();
    v.panel_fill = c.bg_base;
    v.window_fill = c.glass_panel;
    v.window_rounding = Rounding::same(16.0);
    v.window_stroke = Stroke::new(1.0, c.glass_border);
    v.extreme_bg_color = Color32::from_rgba_unmultiplied(10, 12, 18, 220);

    for (w, bg, st, fg) in [
        (&mut v.widgets.noninteractive, c.glass_card, c.glass_border, c.text_primary),
        (&mut v.widgets.inactive, Color32::from_rgba_unmultiplied(34, 40, 58, 190), c.glass_border, c.text_primary),
        (&mut v.widgets.hovered, c.glass_card_hover, c.accent, Color32::WHITE),
        (&mut v.widgets.active, c.accent, Color32::WHITE, Color32::WHITE),
    ] {
        w.bg_fill = bg;
        w.bg_stroke = Stroke::new(1.0, st);
        w.fg_stroke = Stroke::new(1.0, fg);
        w.rounding = Rounding::same(10.0);
    }
    v.selection.bg_fill = c.accent_soft;
    v.selection.stroke = Stroke::new(1.0, c.accent);
    ctx.set_visuals(v);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(10.0, 10.0);
    style.spacing.button_padding = egui::vec2(12.0, 7.0);
    ctx.set_style(style);
    c
}

pub fn paint_ambient_backdrop(ui: &egui::Ui, c: &ThemeColors) {
    let r = ui.max_rect();
    let p = ui.painter();
    p.rect_filled(r, Rounding::ZERO, c.bg_base);
    p.circle_filled(egui::pos2(r.left() + r.width() * 0.18, r.top() + 80.0), 340.0, c.bg_glow_top);
    p.circle_filled(egui::pos2(r.right() - r.width() * 0.15, r.bottom() - 60.0), 360.0, c.bg_glow_bottom);
}

pub fn glass_panel_frame(c: &ThemeColors) -> egui::Frame {
    egui::Frame::none()
        .fill(c.glass_panel)
        .rounding(Rounding::same(16.0))
        .stroke(Stroke::new(1.0, c.glass_border))
        .inner_margin(Margin::same(16.0))
}

pub fn accent_button(text: &str, c: &ThemeColors) -> egui::Button<'static> {
    egui::Button::new(egui::RichText::new(text.to_string()).strong().color(Color32::WHITE))
        .fill(c.accent)
        .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 50)))
        .rounding(Rounding::same(10.0))
}

pub fn status_pill(ui: &mut egui::Ui, dot: Color32, label: &str, c: &ThemeColors) -> egui::Response {
    egui::Frame::none()
        .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 10))
        .stroke(Stroke::new(1.0, c.glass_border))
        .rounding(Rounding::same(20.0))
        .inner_margin(Margin::symmetric(10.0, 5.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (dr, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                ui.painter().circle_filled(dr.center(), 4.0, dot);
                ui.label(egui::RichText::new(label).size(12.0).color(c.text_primary));
            });
        })
        .response
}

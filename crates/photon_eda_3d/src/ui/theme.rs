//! Adaptive White (Precision Light) & Black (Obsidian Dark) Design System & Shared UI Primitives.

use bevy_egui::egui::{
    self, Color32, FontFamily, FontId, Margin, RichText, Rounding, Shadow, Stroke, TextStyle,
    Vec2, Visuals,
};

/// Selectable GUI color theme requested via `--theme` CLI or top toolbar toggle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ThemeMode {
    #[default]
    Black,
    White,
}

impl ThemeMode {
    #[allow(dead_code)]
    pub fn label(&self) -> &'static str {
        match self {
            Self::Black => "Black Theme",
            Self::White => "White Theme",
        }
    }

    pub fn cli_name(&self) -> &'static str {
        match self {
            Self::Black => "black",
            Self::White => "white",
        }
    }
}

pub fn parse_theme_arg(raw: &str) -> ThemeMode {
    match raw.trim().to_ascii_lowercase().as_str() {
        "white" | "light" | "day" => ThemeMode::White,
        _ => ThemeMode::Black,
    }
}

/// Complete calibrated token palette with WCAG-verified contrast on both Dark Obsidian & Clean Lab White.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub struct ThemePalette {
    pub mode: ThemeMode,
    pub is_dark: bool,
    pub bg_canvas: Color32,
    pub bg_panel: Color32,
    pub bg_elevated: Color32,
    pub bg_input: Color32,
    pub bg_hover: Color32,
    pub bg_selected: Color32,
    pub border_subtle: Color32,
    pub border_strong: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub cyan: Color32,
    pub blue: Color32,
    pub emerald: Color32,
    pub amber: Color32,
    pub coral: Color32,
    pub violet: Color32,
    pub hud_fill: Color32,
    pub grid_line: Color32,
    pub ruler_color: Color32,
    pub viewport_clear_rgb: [u8; 3],
}

pub fn palette(mode: ThemeMode) -> ThemePalette {
    match mode {
        ThemeMode::Black => ThemePalette {
            mode,
            is_dark: true,
            bg_canvas: Color32::from_rgb(10, 13, 20),
            bg_panel: Color32::from_rgb(17, 22, 34),
            bg_elevated: Color32::from_rgb(24, 31, 46),
            bg_input: Color32::from_rgb(13, 17, 26),
            bg_hover: Color32::from_rgb(31, 41, 61),
            bg_selected: Color32::from_rgb(22, 50, 79),
            border_subtle: Color32::from_rgb(31, 40, 59),
            border_strong: Color32::from_rgb(52, 67, 98),
            text_primary: Color32::from_rgb(237, 242, 247),
            text_secondary: Color32::from_rgb(156, 172, 194),
            text_muted: Color32::from_rgb(109, 125, 148),
            cyan: Color32::from_rgb(34, 211, 238),
            blue: Color32::from_rgb(59, 130, 246),
            emerald: Color32::from_rgb(52, 211, 153),
            amber: Color32::from_rgb(251, 191, 36),
            coral: Color32::from_rgb(248, 113, 113),
            violet: Color32::from_rgb(167, 139, 250),
            hud_fill: Color32::from_rgba_unmultiplied(17, 22, 34, 230),
            grid_line: Color32::from_rgba_unmultiplied(56, 74, 102, 70),
            ruler_color: Color32::from_rgb(251, 191, 36),
            viewport_clear_rgb: [10, 13, 20],
        },
        ThemeMode::White => ThemePalette {
            mode,
            is_dark: false,
            bg_canvas: Color32::from_rgb(238, 242, 247),   // Soft slate-grey CAD backdrop (prevents #FFF glare)
            bg_panel: Color32::from_rgb(248, 250, 252),    // Clean daylight panel #F8FAFC
            bg_elevated: Color32::from_rgb(255, 255, 255), // Crisp card surface
            bg_input: Color32::from_rgb(229, 235, 243),    // Recessed input well
            bg_hover: Color32::from_rgb(219, 230, 244),    // Clear hover tint
            bg_selected: Color32::from_rgb(209, 228, 255), // Accessible focus/selection fill
            border_subtle: Color32::from_rgb(203, 213, 225),
            border_strong: Color32::from_rgb(148, 163, 184),
            text_primary: Color32::from_rgb(15, 23, 42),   // Deep ink #0F172A (>=14:1 contrast)
            text_secondary: Color32::from_rgb(51, 65, 85),
            text_muted: Color32::from_rgb(90, 104, 124),
            cyan: Color32::from_rgb(3, 105, 161),          // Deep sapphire-cyan (#0369A1, AA-safe on white)
            blue: Color32::from_rgb(29, 78, 216),          // Cobalt #1D4ED8
            emerald: Color32::from_rgb(4, 120, 87),        // Deep emerald #047857
            amber: Color32::from_rgb(180, 83, 9),          // Burnt amber #B45309
            coral: Color32::from_rgb(185, 28, 28),         // Crimson #B91C1C
            violet: Color32::from_rgb(109, 40, 217),       // Deep violet #6D28D9
            hud_fill: Color32::from_rgba_unmultiplied(248, 250, 252, 236),
            grid_line: Color32::from_rgba_unmultiplied(120, 140, 165, 70),
            ruler_color: Color32::from_rgb(180, 83, 9),
            viewport_clear_rgb: [236, 241, 247],
        },
    }
}

// Legacy Dark Constants retained with allow(dead_code) during theme compatibility cleanup
#[allow(dead_code)]
pub const BG_CANVAS: Color32 = Color32::from_rgb(10, 13, 20);
#[allow(dead_code)]
pub const BG_PANEL: Color32 = Color32::from_rgb(17, 22, 34);
#[allow(dead_code)]
pub const BG_ELEVATED: Color32 = Color32::from_rgb(24, 31, 46);
#[allow(dead_code)]
pub const BG_INPUT: Color32 = Color32::from_rgb(13, 17, 26);
#[allow(dead_code)]
pub const BG_HOVER: Color32 = Color32::from_rgb(31, 41, 61);
#[allow(dead_code)]
pub const BG_SELECTED: Color32 = Color32::from_rgb(22, 50, 79);
#[allow(dead_code)]
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(31, 40, 59);
#[allow(dead_code)]
pub const BORDER_STRONG: Color32 = Color32::from_rgb(46, 59, 86);
#[allow(dead_code)]
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(237, 242, 247);
#[allow(dead_code)]
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(148, 163, 184);
#[allow(dead_code)]
pub const TEXT_MUTED: Color32 = Color32::from_rgb(100, 116, 139);
#[allow(dead_code)]
pub const CYAN: Color32 = Color32::from_rgb(34, 211, 238);
#[allow(dead_code)]
pub const BLUE: Color32 = Color32::from_rgb(59, 130, 246);
#[allow(dead_code)]
pub const EMERALD: Color32 = Color32::from_rgb(52, 211, 153);
#[allow(dead_code)]
pub const AMBER: Color32 = Color32::from_rgb(251, 191, 36);
#[allow(dead_code)]
pub const CORAL: Color32 = Color32::from_rgb(248, 113, 113);
#[allow(dead_code)]
pub const VIOLET: Color32 = Color32::from_rgb(167, 139, 250);

/// Applies calibrated egui global visuals for either White Light or Black Dark themes.
pub fn apply_theme(ctx: &egui::Context, mode: ThemeMode) {
    let pal = palette(mode);
    let mut visuals = if pal.is_dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    visuals.dark_mode = pal.is_dark;
    visuals.override_text_color = Some(pal.text_primary);
    visuals.hyperlink_color = pal.cyan;
    visuals.faint_bg_color = pal.bg_canvas;
    visuals.extreme_bg_color = pal.bg_input;
    visuals.code_bg_color = pal.bg_elevated;
    visuals.warn_fg_color = pal.amber;
    visuals.error_fg_color = pal.coral;

    visuals.panel_fill = pal.bg_panel;
    visuals.window_fill = pal.bg_elevated;
    visuals.window_stroke = Stroke::new(1.0_f32, pal.border_strong);
    visuals.window_rounding = Rounding::same(8.0);
    visuals.menu_rounding = Rounding::same(6.0);
    visuals.window_shadow = Shadow {
        offset: egui::vec2(0.0, 6.0),
        blur: 14.0,
        spread: 0.0,
        color: Color32::from_black_alpha(if pal.is_dark { 120 } else { 40 }),
    };

    visuals.selection.bg_fill = pal.bg_selected;
    visuals.selection.stroke = Stroke::new(1.0_f32, pal.cyan);

    visuals.widgets.noninteractive.bg_fill = pal.bg_panel;
    visuals.widgets.noninteractive.weak_bg_fill = pal.bg_panel;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, pal.border_subtle);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, pal.text_secondary);
    visuals.widgets.noninteractive.rounding = Rounding::same(6.0);

    visuals.widgets.inactive.bg_fill = pal.bg_elevated;
    visuals.widgets.inactive.weak_bg_fill = pal.bg_elevated;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, pal.border_subtle);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, pal.text_primary);
    visuals.widgets.inactive.rounding = Rounding::same(6.0);

    visuals.widgets.hovered.bg_fill = pal.bg_hover;
    visuals.widgets.hovered.weak_bg_fill = pal.bg_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, pal.cyan);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, pal.text_primary);
    visuals.widgets.hovered.rounding = Rounding::same(6.0);

    visuals.widgets.active.bg_fill = pal.bg_selected;
    visuals.widgets.active.weak_bg_fill = pal.bg_selected;
    visuals.widgets.active.bg_stroke = Stroke::new(1.2_f32, pal.cyan);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, pal.cyan);
    visuals.widgets.active.rounding = Rounding::same(6.0);

    visuals.widgets.open.bg_fill = pal.bg_elevated;
    visuals.widgets.open.weak_bg_fill = pal.bg_elevated;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, pal.cyan);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, pal.text_primary);
    visuals.widgets.open.rounding = Rounding::same(6.0);

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(6.0, 5.0);
    style.spacing.button_padding = Vec2::new(9.0, 4.0);
    style.spacing.window_margin = Margin::same(8.0);
    style.spacing.menu_margin = Margin::same(6.0);
    style.spacing.indent = 14.0;
    style
        .text_styles
        .insert(TextStyle::Small, FontId::new(10.5, FontFamily::Proportional));
    style
        .text_styles
        .insert(TextStyle::Body, FontId::new(12.0, FontFamily::Proportional));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::new(11.5, FontFamily::Proportional));
    style
        .text_styles
        .insert(TextStyle::Heading, FontId::new(13.5, FontFamily::Proportional));
    style
        .text_styles
        .insert(TextStyle::Monospace, FontId::new(11.5, FontFamily::Monospace));
    ctx.set_style(style);
}

#[allow(dead_code)]
pub fn apply_obsidian_theme(ctx: &egui::Context) {
    apply_theme(ctx, ThemeMode::Black);
}

pub fn section_header_p(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    title: &str,
    badge: Option<(&str, Color32)>,
) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(title)
                .size(10.5)
                .strong()
                .color(pal.text_muted),
        );
        if let Some((text, color)) = badge {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                status_pill(ui, text, color);
            });
        }
    });
}

pub fn section_header(ui: &mut egui::Ui, title: &str, badge: Option<(&str, Color32)>) {
    let p = palette(ThemeMode::Black);
    section_header_p(ui, &p, title, badge);
}

pub fn status_pill(ui: &mut egui::Ui, text: &str, accent: Color32) {
    let fill = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 26);
    let border = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 110);
    egui::Frame::none()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, border))
        .rounding(Rounding::same(4.0))
        .inner_margin(Margin::symmetric(6.0, 2.0))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(10.0).strong().color(accent));
        });
}

pub fn card_frame_p(pal: &ThemePalette) -> egui::Frame {
    egui::Frame::none()
        .fill(pal.bg_elevated)
        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
        .rounding(Rounding::same(6.0))
        .inner_margin(Margin::same(8.0))
}

#[allow(dead_code)]
pub fn card_frame() -> egui::Frame {
    card_frame_p(&palette(ThemeMode::Black))
}

pub fn well_frame_p(pal: &ThemePalette) -> egui::Frame {
    egui::Frame::none()
        .fill(pal.bg_input)
        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
        .rounding(Rounding::same(6.0))
        .inner_margin(Margin::same(6.0))
}

pub fn well_frame() -> egui::Frame {
    well_frame_p(&palette(ThemeMode::Black))
}

pub fn metric_bar_p(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    label: &str,
    pct: f64,
    detail: &str,
    accent: Color32,
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(11.0).color(pal.text_primary));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(format!("{pct:.1}%"))
                    .size(11.0)
                    .monospace()
                    .strong()
                    .color(accent),
            );
            if !detail.is_empty() {
                ui.label(
                    RichText::new(detail)
                        .size(10.0)
                        .monospace()
                        .color(pal.text_muted),
                );
            }
        });
    });
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 5.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, Rounding::same(3.0), pal.bg_input);
    let frac = (pct / 100.0).clamp(0.0, 1.0) as f32;
    if frac > 0.0 {
        let mut fill_rect = rect;
        fill_rect.set_width((rect.width() * frac).max(3.0));
        painter.rect_filled(fill_rect, Rounding::same(3.0), accent);
    }
}

pub fn metric_bar(ui: &mut egui::Ui, label: &str, pct: f64, detail: &str, accent: Color32) {
    metric_bar_p(ui, &palette(ThemeMode::Black), label, pct, detail, accent);
}

/// Theme-adaptive scientific thermal/field ramp (0.0 -> 1.0).
pub fn scientific_colormap(t: f32, dark_bg: bool) -> Color32 {
    let x = t.clamp(0.0, 1.0);
    if dark_bg {
        // High-contrast Plasma-like ramp on dark canvas
        let r = (255.0 * (1.25 * x - 0.15).clamp(0.0, 1.0)) as u8;
        let g = (255.0 * (1.6 * (0.6 - (x - 0.55).abs())).clamp(0.0, 1.0)) as u8;
        let b = (255.0 * (1.0 - x * 0.9).clamp(0.15, 1.0)) as u8;
        Color32::from_rgba_unmultiplied(r, g, b, 175)
    } else {
        // Saturated Viridis/Amber-Red ramp readable on pale backgrounds
        let r = (225.0 * (1.3 * x - 0.1).clamp(0.05, 0.92)) as u8;
        let g = (205.0 * (0.95 - (x - 0.45).abs() * 1.4).clamp(0.05, 0.85)) as u8;
        let b = (220.0 * (0.95 - x).clamp(0.08, 0.9)) as u8;
        Color32::from_rgba_unmultiplied(r, g, b, 165)
    }
}

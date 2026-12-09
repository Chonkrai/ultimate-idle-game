//! Design tokens — dark glass + cyan/teal, tuned to the UX reference.

use std::collections::BTreeMap;

use egui::{Color32, FontFamily, FontId, Frame, Margin, Shadow, Stroke, Style, TextStyle, Visuals};

/// Near-black app background.
pub const BG_DEEP: Color32 = Color32::from_rgb(0x05, 0x06, 0x09);

/// Soft radial-feel secondary fill for content wells.
pub const BG_WELL: Color32 = Color32::from_rgb(0x0A, 0x0C, 0x12);

/// Bright cyan-teal accent (reference glow).
pub const ACCENT: Color32 = Color32::from_rgb(0x00, 0xD2, 0xD2);

/// Hover / lit accent.
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(0x4A, 0xF0, 0xE8);

/// Soft accent wash for selected surfaces (premultiplied).
pub const ACCENT_GLOW: Color32 = Color32::from_rgba_premultiplied(0, 31, 31, 38);

/// Outer glow ring for primary CTAs (premultiplied).
pub const ACCENT_RING: Color32 = Color32::from_rgba_premultiplied(0, 74, 74, 90);

/// Muted slate `#94A3B8`.
pub const MUTED: Color32 = Color32::from_rgb(0x94, 0xA3, 0xB8);

pub const MUTED_DIM: Color32 = Color32::from_rgb(0x5B, 0x6B, 0x82);

/// Primary text.
pub const TEXT: Color32 = Color32::from_rgb(0xF4, 0xF7, 0xFB);

/// Secondary body text (slightly softer than TEXT).
pub const TEXT_DIM: Color32 = Color32::from_rgb(0xC8, 0xD0, 0xDC);

/// Gold for PP / rewards.
pub const GOLD: Color32 = Color32::from_rgb(0xF5, 0xC6, 0x42);

pub const DANGER: Color32 = Color32::from_rgb(0xF4, 0x3F, 0x5E);
pub const DANGER_HOVER: Color32 = Color32::from_rgb(0xFB, 0x71, 0x85);

/// Glass fill — translucent charcoal (premultiplied).
pub const GLASS_FILL: Color32 = Color32::from_rgba_premultiplied(18, 21, 30, 210);

/// Elevated glass (sidebar / modals).
pub const PANEL_FILL: Color32 = Color32::from_rgba_premultiplied(17, 19, 28, 236);

pub const HUD_FILL: Color32 = Color32::from_rgba_premultiplied(7, 10, 16, 190);

/// Hairline edge highlight.
pub const GLASS_EDGE: Color32 = Color32::from_rgba_premultiplied(22, 22, 22, 22);

pub const CARD_RADIUS: f32 = 20.0;
pub const PILL_RADIUS: f32 = 255.0;
pub const MIN_BUTTON_HEIGHT: f32 = 44.0;

/// Dense but clean spacing.
pub const SPACE_XS: f32 = 4.0;
pub const SPACE_SM: f32 = 8.0;
pub const SPACE_MD: f32 = 12.0;

/// Grade / hero numbers — prominent but not a wall of text.
pub const FONT_DISPLAY: f32 = 26.0;
/// Page titles / brand.
pub const FONT_TITLE: f32 = 20.0;
/// Primary readable body copy across hub + results.
pub const FONT_BODY: f32 = 15.5;
/// Secondary labels — still readable (replaces egui `.small()`).
pub const FONT_CAPTION: f32 = 13.5;
/// Chip values / compact metrics.
pub const FONT_METRIC: f32 = 17.0;
/// Play HUD map title / progress (painter text).
pub const FONT_HUD_META: f32 = 14.0;
/// Play HUD accuracy line.
pub const FONT_HUD_ACC: f32 = 15.5;
/// Play HUD score digits.
pub const FONT_HUD_SCORE: f32 = 26.0;
/// Play HUD combo.
pub const FONT_HUD_COMBO: f32 = 32.0;

fn soft_shadow() -> Shadow {
    Shadow {
        offset: [0, 10],
        blur: 28,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(0, 0, 0, 120),
    }
}

fn tight_shadow() -> Shadow {
    Shadow {
        offset: [0, 4],
        blur: 14,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(0, 0, 0, 90),
    }
}

/// Floating glass card with soft shadow + dual-tone edge.
pub fn glass_frame() -> Frame {
    Frame::new()
        .fill(GLASS_FILL)
        .stroke(Stroke::new(1.0_f32, GLASS_EDGE))
        .corner_radius(CARD_RADIUS)
        .inner_margin(Margin::same(16))
        .shadow(soft_shadow())
}

/// Selected glass (teal wash + glow stroke).
#[allow(dead_code)] // Kept for non-library panels; song rows paint BG overlays manually.
pub fn glass_frame_selected() -> Frame {
    Frame::new()
        .fill(Color32::from_rgba_unmultiplied(0x0E, 0x22, 0x28, 230))
        .stroke(Stroke::new(1.5_f32, ACCENT_RING))
        .corner_radius(CARD_RADIUS)
        .inner_margin(Margin::same(16))
        .shadow(Shadow {
            offset: [0, 8],
            blur: 24,
            spread: 0,
            color: Color32::from_rgba_unmultiplied(0x00, 0xD2, 0xD2, 45),
        })
}

/// Sidebar / elevated panel.
pub fn panel_frame() -> Frame {
    Frame::new()
        .fill(PANEL_FILL)
        .stroke(Stroke::new(1.0_f32, GLASS_EDGE))
        .corner_radius(0.0)
        .inner_margin(Margin::symmetric(16, 18))
        .shadow(Shadow {
            offset: [6, 0],
            blur: 22,
            spread: 0,
            color: Color32::from_rgba_unmultiplied(0, 0, 0, 100),
        })
}

/// In-play HUD chrome.
pub fn play_hud_frame() -> Frame {
    Frame::new()
        .fill(HUD_FILL)
        .stroke(Stroke::new(1.0_f32, ACCENT_GLOW))
        .corner_radius(16.0)
        .inner_margin(Margin::symmetric(14, 10))
        .shadow(tight_shadow())
}

/// Compact chip surface.
pub fn chip_frame() -> Frame {
    Frame::new()
        .fill(Color32::from_rgba_unmultiplied(0x14, 0x18, 0x22, 200))
        .stroke(Stroke::new(1.0_f32, GLASS_EDGE))
        .corner_radius(12.0)
        .inner_margin(Margin::symmetric(12, 8))
        .shadow(tight_shadow())
}

/// Override egui defaults so panels/windows don't look stock gray.
pub fn apply_visuals(ctx: &egui::Context) {
    let mut visuals = Visuals::dark();
    visuals.dark_mode = true;
    visuals.override_text_color = Some(TEXT_DIM);
    visuals.widgets.noninteractive.bg_fill = BG_WELL;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, MUTED);
    visuals.widgets.inactive.bg_fill = Color32::from_rgba_unmultiplied(0x18, 0x1C, 0x28, 200);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, GLASS_EDGE);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_DIM);
    visuals.widgets.hovered.bg_fill = Color32::from_rgba_unmultiplied(0x00, 0xD2, 0xD2, 28);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT_RING);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT);
    visuals.widgets.active.bg_fill = Color32::from_rgba_unmultiplied(0x00, 0xD2, 0xD2, 48);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, TEXT);
    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(0x00, 0xD2, 0xD2, 55);
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.window_fill = PANEL_FILL;
    visuals.window_stroke = Stroke::new(1.0_f32, GLASS_EDGE);
    visuals.window_shadow = soft_shadow();
    visuals.panel_fill = BG_DEEP;
    visuals.hyperlink_color = ACCENT;
    visuals.faint_bg_color = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 6);
    visuals.extreme_bg_color = BG_DEEP;
    visuals.window_corner_radius = CARD_RADIUS.into();
    visuals.menu_corner_radius = 12.0.into();
    visuals.widgets.noninteractive.corner_radius = 10.0.into();
    visuals.widgets.inactive.corner_radius = 12.0.into();
    visuals.widgets.hovered.corner_radius = 12.0.into();
    visuals.widgets.active.corner_radius = 12.0.into();

    let mut style = Style {
        visuals,
        ..Style::default()
    };
    style.spacing.item_spacing = egui::vec2(10.0, 8.0);
    style.spacing.button_padding = egui::vec2(16.0, 10.0);
    style.spacing.window_margin = Margin::same(16);
    style.interaction.show_tooltips_only_when_still = true;

    // Consistent readable defaults for unlabeled / widget text (sliders, checkboxes, etc.).
    let mut text_styles = BTreeMap::new();
    text_styles.insert(
        TextStyle::Small,
        FontId::new(FONT_CAPTION, FontFamily::Proportional),
    );
    text_styles.insert(
        TextStyle::Body,
        FontId::new(FONT_BODY, FontFamily::Proportional),
    );
    text_styles.insert(
        TextStyle::Button,
        FontId::new(FONT_BODY, FontFamily::Proportional),
    );
    text_styles.insert(
        TextStyle::Heading,
        FontId::new(FONT_TITLE, FontFamily::Proportional),
    );
    text_styles.insert(
        TextStyle::Monospace,
        FontId::new(FONT_BODY, FontFamily::Monospace),
    );
    style.text_styles = text_styles;

    ctx.set_style(style);
}

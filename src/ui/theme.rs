//! Design tokens for the dark-glass + teal UI.

use egui::{Color32, Frame, Margin, Stroke};

/// Deep app background `#07080C`.
pub const BG_DEEP: Color32 = Color32::from_rgb(0x07, 0x08, 0x0C);

/// Teal accent `#2DD4BF`.
pub const ACCENT: Color32 = Color32::from_rgb(0x2D, 0xD4, 0xBF);

/// Brighter teal for hover / emphasis.
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(0x5E, 0xE9, 0xD5);

/// Muted slate text / strokes `#94A3B8`.
pub const MUTED: Color32 = Color32::from_rgb(0x94, 0xA3, 0xB8);

/// Softer muted for disabled controls.
pub const MUTED_DIM: Color32 = Color32::from_rgb(0x64, 0x74, 0x8B);

/// Primary text on dark surfaces.
pub const TEXT: Color32 = Color32::from_rgb(0xE2, 0xE8, 0xF0);

/// Danger / destructive action.
pub const DANGER: Color32 = Color32::from_rgb(0xF4, 0x3F, 0x5E);

/// Danger hover.
pub const DANGER_HOVER: Color32 = Color32::from_rgb(0xFB, 0x71, 0x85);

/// Semi-opaque glass fill (premultiplied ≈ unmultiplied 18,22,32 @ 210).
pub const GLASS_FILL: Color32 = Color32::from_rgba_premultiplied(14, 18, 26, 210);

/// Slightly stronger panel glass (premultiplied ≈ 14,18,28 @ 230).
pub const PANEL_FILL: Color32 = Color32::from_rgba_premultiplied(12, 16, 25, 230);

/// Play HUD glass (premultiplied ≈ 10,14,22 @ 180).
pub const HUD_FILL: Color32 = Color32::from_rgba_premultiplied(7, 9, 15, 180);

/// Hairline stroke over glass (premultiplied ≈ 148,163,184 @ 48).
pub const GLASS_STROKE: Color32 = Color32::from_rgba_premultiplied(27, 30, 34, 48);

/// Card / surface corner radius (~18).
pub const CARD_RADIUS: f32 = 18.0;

/// Pill / button corner radius (fully rounded; clamps to u8 max).
pub const PILL_RADIUS: f32 = 255.0;

/// Minimum interactive control height.
pub const MIN_BUTTON_HEIGHT: f32 = 44.0;

/// Glass card / modal surface.
pub fn glass_frame() -> Frame {
    Frame::new()
        .fill(GLASS_FILL)
        .stroke(Stroke::new(1.0_f32, GLASS_STROKE))
        .corner_radius(CARD_RADIUS)
        .inner_margin(Margin::same(14))
}

/// Side / content panel chrome.
pub fn panel_frame() -> Frame {
    Frame::new()
        .fill(PANEL_FILL)
        .stroke(Stroke::new(1.0_f32, GLASS_STROKE))
        .corner_radius(CARD_RADIUS)
        .inner_margin(Margin::same(12))
}

/// In-play HUD overlay chrome.
pub fn play_hud_frame() -> Frame {
    Frame::new()
        .fill(HUD_FILL)
        .stroke(Stroke::new(
            1.0_f32,
            Color32::from_rgba_unmultiplied(45, 212, 191, 40),
        ))
        .corner_radius(14.0)
        .inner_margin(Margin::symmetric(12, 8))
}

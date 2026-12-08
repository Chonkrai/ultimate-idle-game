//! Reusable egui widgets matching the dark-glass + teal theme.

use egui::{
    Color32, CornerRadius, FontId, Id, Response, RichText, Sense, Stroke, Ui, Vec2, WidgetText,
};

use super::theme::{
    self, ACCENT, ACCENT_HOVER, DANGER, DANGER_HOVER, MIN_BUTTON_HEIGHT, MUTED, MUTED_DIM,
    PILL_RADIUS, TEXT,
};

/// Result of an upgrade buy-row interaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BuyAction {
    #[default]
    None,
    X1,
    X10,
    Max,
}

fn prev_hovered(ui: &Ui, id: Id) -> bool {
    ui.ctx()
        .read_response(id)
        .map(|r| r.hovered())
        .unwrap_or(false)
}

fn pill_button(
    ui: &mut Ui,
    label: impl Into<WidgetText>,
    fill: Color32,
    stroke: Stroke,
    text_color: Color32,
) -> Response {
    let text: WidgetText = label.into();
    let text = text.color(text_color);
    ui.add(
        egui::Button::new(text)
            .fill(fill)
            .stroke(stroke)
            .corner_radius(PILL_RADIUS)
            .min_size(Vec2::new(0.0, MIN_BUTTON_HEIGHT)),
    )
}

/// Teal-filled primary CTA (≥44px, pill). Hover brightens; disabled mutes.
pub fn primary_button(ui: &mut Ui, label: impl Into<WidgetText>) -> Response {
    let id = ui.next_auto_id();
    let enabled = ui.is_enabled();
    let hovered = prev_hovered(ui, id);

    let (fill, text_color, stroke) = if !enabled {
        (
            Color32::from_rgb(0x1E, 0x29, 0x3B),
            MUTED_DIM,
            Stroke::new(1.0_f32, MUTED_DIM),
        )
    } else if hovered {
        (
            ACCENT_HOVER,
            Color32::from_rgb(0x04, 0x1A, 0x18),
            Stroke::NONE,
        )
    } else {
        (ACCENT, Color32::from_rgb(0x04, 0x1A, 0x18), Stroke::NONE)
    };

    pill_button(ui, label, fill, stroke, text_color)
}

/// Transparent fill with teal stroke.
pub fn ghost_button(ui: &mut Ui, label: impl Into<WidgetText>) -> Response {
    let id = ui.next_auto_id();
    let enabled = ui.is_enabled();
    let hovered = prev_hovered(ui, id);

    let (fill, text_color, stroke) = if !enabled {
        (
            Color32::TRANSPARENT,
            MUTED_DIM,
            Stroke::new(1.0_f32, MUTED_DIM),
        )
    } else if hovered {
        (
            Color32::from_rgba_unmultiplied(45, 212, 191, 28),
            ACCENT_HOVER,
            Stroke::new(1.5_f32, ACCENT_HOVER),
        )
    } else {
        (Color32::TRANSPARENT, ACCENT, Stroke::new(1.25_f32, ACCENT))
    };

    pill_button(ui, label, fill, stroke, text_color)
}

/// Destructive pill button.
pub fn danger_button(ui: &mut Ui, label: impl Into<WidgetText>) -> Response {
    let id = ui.next_auto_id();
    let enabled = ui.is_enabled();
    let hovered = prev_hovered(ui, id);

    let (fill, text_color, stroke) = if !enabled {
        (
            Color32::from_rgb(0x2A, 0x16, 0x1C),
            MUTED_DIM,
            Stroke::new(1.0_f32, MUTED_DIM),
        )
    } else if hovered {
        (DANGER_HOVER, TEXT, Stroke::NONE)
    } else {
        (DANGER, TEXT, Stroke::NONE)
    };

    pill_button(ui, label, fill, stroke, text_color)
}

/// Pill toggle; paints on/off state. Caller flips `on` when clicked.
pub fn pill_toggle(ui: &mut Ui, label: impl Into<WidgetText>, on: bool) -> Response {
    let id = ui.next_auto_id();
    let hovered = prev_hovered(ui, id);

    let (fill, text_color, stroke) = if on {
        let fill = if hovered { ACCENT_HOVER } else { ACCENT };
        (fill, Color32::from_rgb(0x04, 0x1A, 0x18), Stroke::NONE)
    } else if hovered {
        (
            Color32::from_rgba_unmultiplied(45, 212, 191, 22),
            MUTED,
            Stroke::new(1.25_f32, MUTED),
        )
    } else {
        (
            Color32::from_rgba_unmultiplied(15, 20, 30, 160),
            MUTED,
            Stroke::new(1.0_f32, MUTED_DIM),
        )
    };

    pill_button(ui, label, fill, stroke, text_color)
}

/// Nav row (≥44px) with a left teal bar when selected.
pub fn nav_item(ui: &mut Ui, label: impl Into<WidgetText>, selected: bool) -> Response {
    let full_w = ui.available_width().max(1.0);
    let desired = Vec2::new(full_w, MIN_BUTTON_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());

    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let fill = if selected {
            Color32::from_rgba_unmultiplied(45, 212, 191, 28)
        } else if hovered {
            Color32::from_rgba_unmultiplied(148, 163, 184, 18)
        } else {
            Color32::TRANSPARENT
        };

        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, CornerRadius::same(10), fill);

        if selected {
            let bar = egui::Rect::from_min_size(
                rect.left_top() + egui::vec2(0.0, 8.0),
                egui::vec2(3.0, rect.height() - 16.0),
            );
            painter.rect_filled(bar, CornerRadius::same(2), ACCENT);
        }

        let text_color = if selected { TEXT } else { MUTED };
        let text: WidgetText = label.into();
        let galley = text.into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            rect.width() - 24.0,
            FontId::proportional(15.0),
        );
        let text_pos = egui::pos2(
            rect.left() + 16.0,
            rect.center().y - galley.size().y * 0.5,
        );
        painter.galley(text_pos, galley, text_color);
    }

    response
}

/// Section heading with muted underline presence.
pub fn section_title(ui: &mut Ui, text: impl Into<String>) {
    ui.add_space(4.0);
    ui.label(
        RichText::new(text.into())
            .size(13.0)
            .strong()
            .color(MUTED),
    );
    let y = ui.cursor().top();
    let stroke = Stroke::new(
        1.0_f32,
        Color32::from_rgba_unmultiplied(148, 163, 184, 36),
    );
    ui.painter()
        .hline(ui.max_rect().x_range(), y + 2.0, stroke);
    ui.add_space(8.0);
}

/// Compact metric chip; `accent` uses teal value text.
pub fn metric_chip(ui: &mut Ui, label: impl Into<String>, value: impl Into<String>, accent: bool) {
    let label = label.into();
    let value = value.into();
    let value_color = if accent { ACCENT } else { TEXT };

    egui::Frame::new()
        .fill(Color32::from_rgba_unmultiplied(15, 20, 30, 180))
        .stroke(Stroke::new(
            1.0_f32,
            Color32::from_rgba_unmultiplied(148, 163, 184, 40),
        ))
        .corner_radius(theme::CARD_RADIUS * 0.55)
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(RichText::new(label).size(12.0).color(MUTED));
                ui.label(RichText::new(value).size(13.0).strong().color(value_color));
            });
        });
}

/// Buy controls row: ×1 / ×10 / Max with enable flags.
pub fn upgrade_buy_row(ui: &mut Ui, can_x1: bool, can_x10: bool, can_max: bool) -> BuyAction {
    let mut action = BuyAction::None;

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;

        ui.add_enabled_ui(can_x1, |ui| {
            if primary_button(ui, "×1").clicked() {
                action = BuyAction::X1;
            }
        });

        ui.add_enabled_ui(can_x10, |ui| {
            if ghost_button(ui, "×10").clicked() {
                action = BuyAction::X10;
            }
        });

        ui.add_enabled_ui(can_max, |ui| {
            if ghost_button(ui, "Max").clicked() {
                action = BuyAction::Max;
            }
        });
    });

    action
}

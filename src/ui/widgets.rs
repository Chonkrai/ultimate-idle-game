//! Reusable egui widgets — premium glass + teal glow.

use egui::{
    Color32, CornerRadius, FontId, Id, Response, RichText, Sense, Stroke, Ui, Vec2, WidgetText,
};

use super::theme::{
    self, ACCENT, ACCENT_GLOW, ACCENT_HOVER, ACCENT_RING, DANGER, DANGER_HOVER, FONT_BODY,
    FONT_CAPTION, FONT_DISPLAY, FONT_METRIC, FONT_TITLE, GOLD, MIN_BUTTON_HEIGHT, MUTED, MUTED_DIM,
    PILL_RADIUS, TEXT, TEXT_DIM,
};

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

fn prev_pressed(ui: &Ui, id: Id) -> bool {
    ui.ctx()
        .read_response(id)
        .map(|r| r.is_pointer_button_down_on())
        .unwrap_or(false)
}

fn pill_button(
    ui: &mut Ui,
    label: impl Into<WidgetText>,
    fill: Color32,
    stroke: Stroke,
    text_color: Color32,
    glow: bool,
) -> Response {
    let text: WidgetText = label.into();
    let text = text.color(text_color);
    let response = ui.add(
        egui::Button::new(text)
            .fill(fill)
            .stroke(stroke)
            .corner_radius(PILL_RADIUS)
            .min_size(Vec2::new(88.0, MIN_BUTTON_HEIGHT)),
    );

    if glow && ui.is_enabled() && ui.is_rect_visible(response.rect) {
        let expand = if response.hovered() { 5.0 } else { 3.5 };
        let glow_rect = response.rect.expand(expand);
        ui.painter().rect(
            glow_rect,
            CornerRadius::same(255),
            Color32::TRANSPARENT,
            Stroke::new(2.0_f32, ACCENT_RING),
            egui::StrokeKind::Outside,
        );
        // Soft outer bloom
        ui.painter().rect(
            glow_rect.expand(3.0),
            CornerRadius::same(255),
            Color32::TRANSPARENT,
            Stroke::new(4.0_f32, ACCENT_GLOW),
            egui::StrokeKind::Outside,
        );
    }

    response
}

/// Teal primary CTA with soft glow ring.
pub fn primary_button(ui: &mut Ui, label: impl Into<WidgetText>) -> Response {
    let id = ui.next_auto_id();
    let enabled = ui.is_enabled();
    let hovered = prev_hovered(ui, id);
    let pressed = prev_pressed(ui, id);

    let (fill, text_color, stroke, glow) = if !enabled {
        (
            Color32::from_rgb(0x1A, 0x22, 0x30),
            MUTED_DIM,
            Stroke::new(1.0_f32, MUTED_DIM),
            false,
        )
    } else if pressed {
        (
            Color32::from_rgb(0x00, 0xB0, 0xB0),
            Color32::from_rgb(0x02, 0x12, 0x12),
            Stroke::NONE,
            true,
        )
    } else if hovered {
        (
            ACCENT_HOVER,
            Color32::from_rgb(0x02, 0x12, 0x12),
            Stroke::NONE,
            true,
        )
    } else {
        (
            ACCENT,
            Color32::from_rgb(0x02, 0x12, 0x12),
            Stroke::NONE,
            true,
        )
    };

    pill_button(ui, label, fill, stroke, text_color, glow)
}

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
            Color32::from_rgba_unmultiplied(0x00, 0xD2, 0xD2, 32),
            ACCENT_HOVER,
            Stroke::new(1.5_f32, ACCENT_HOVER),
        )
    } else {
        (
            Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 6),
            TEXT_DIM,
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 28)),
        )
    };

    pill_button(ui, label, fill, stroke, text_color, false)
}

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

    pill_button(ui, label, fill, stroke, text_color, false)
}

pub fn pill_toggle(ui: &mut Ui, label: impl Into<WidgetText>, on: bool) -> Response {
    let id = ui.next_auto_id();
    let hovered = prev_hovered(ui, id);

    let (fill, text_color, stroke, glow) = if on {
        let fill = if hovered { ACCENT_HOVER } else { ACCENT };
        (fill, Color32::from_rgb(0x02, 0x12, 0x12), Stroke::NONE, true)
    } else if hovered {
        (
            Color32::from_rgba_unmultiplied(0x00, 0xD2, 0xD2, 22),
            MUTED,
            Stroke::new(1.25_f32, MUTED),
            false,
        )
    } else {
        (
            Color32::from_rgba_unmultiplied(0x12, 0x16, 0x20, 180),
            MUTED,
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 20)),
            false,
        )
    };

    pill_button(ui, label, fill, stroke, text_color, glow)
}

pub fn nav_item(ui: &mut Ui, label: impl Into<WidgetText>, selected: bool) -> Response {
    let full_w = ui.available_width().max(1.0);
    let desired = Vec2::new(full_w, MIN_BUTTON_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());

    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let fill = if selected {
            Color32::from_rgba_unmultiplied(0x00, 0xD2, 0xD2, 32)
        } else if hovered {
            Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 10)
        } else {
            Color32::TRANSPARENT
        };

        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, CornerRadius::same(12), fill);

        if selected {
            let bar = egui::Rect::from_min_size(
                rect.left_top() + egui::vec2(0.0, 10.0),
                egui::vec2(3.5, rect.height() - 20.0),
            );
            painter.rect_filled(bar, CornerRadius::same(3), ACCENT);
            // Soft bar glow
            painter.rect_filled(
                bar.expand(2.0),
                CornerRadius::same(4),
                Color32::from_rgba_unmultiplied(0x00, 0xD2, 0xD2, 40),
            );
        }

        let text_color = if selected { TEXT } else { MUTED };
        let text: WidgetText = label.into();
        let galley = text.into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            rect.width() - 28.0,
            FontId::proportional(if selected { 15.5 } else { 15.0 }),
        );
        let text_pos = egui::pos2(
            rect.left() + 18.0,
            rect.center().y - galley.size().y * 0.5,
        );
        painter.galley(text_pos, galley, text_color);
    }

    response
}

/// Page / tab title with hierarchy.
pub fn page_title(ui: &mut Ui, text: impl Into<String>) {
    ui.label(
        RichText::new(text.into())
            .size(FONT_TITLE)
            .strong()
            .color(TEXT),
    );
}

pub fn page_subtitle(ui: &mut Ui, text: impl Into<String>) {
    ui.label(
        RichText::new(text.into())
            .size(FONT_CAPTION)
            .color(MUTED),
    );
}

pub fn section_title(ui: &mut Ui, text: impl Into<String>) {
    ui.add_space(theme::SPACE_XS);
    ui.label(
        RichText::new(text.into())
            .size(FONT_CAPTION)
            .strong()
            .color(MUTED),
    );
    let y = ui.cursor().top();
    ui.painter().hline(
        ui.max_rect().x_range(),
        y + 1.0,
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 14)),
    );
    ui.add_space(theme::SPACE_SM);
}

pub fn metric_chip(ui: &mut Ui, label: impl Into<String>, value: impl Into<String>, accent: bool) {
    let label = label.into();
    let value = value.into();
    let value_color = if accent { GOLD } else { TEXT };

    theme::chip_frame().show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.label(RichText::new(label).size(FONT_CAPTION).color(MUTED));
            ui.label(
                RichText::new(value)
                    .size(FONT_METRIC)
                    .strong()
                    .color(value_color),
            );
        });
    });
}

/// Large display metric (results / rank).
pub fn display_value(ui: &mut Ui, text: impl Into<String>, color: Color32) {
    ui.label(
        RichText::new(text.into())
            .size(FONT_DISPLAY)
            .strong()
            .color(color),
    );
}

pub fn body_text(ui: &mut Ui, text: impl Into<String>) {
    ui.label(RichText::new(text.into()).size(FONT_BODY).color(TEXT_DIM));
}

pub fn upgrade_buy_row(ui: &mut Ui, can_x1: bool, can_x10: bool, can_max: bool) -> BuyAction {
    let mut action = BuyAction::None;

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;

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

use eframe::egui;
use egui::{Color32, RichText};

use crate::game::engine::format_num;
use crate::game::types::MapResults;
use crate::ui::theme::{self, ACCENT, BG_WELL, MUTED, TEXT};
use crate::ui::widgets::{display_value, ghost_button, primary_button};

use super::util::grade_color;
use super::OsuIdleApp;

impl OsuIdleApp {
    pub(crate) fn draw_results(&mut self, ctx: &egui::Context, results: &MapResults, now: f64) {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG_WELL))
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(48.0);
                    theme::glass_frame().show(ui, |ui| {
                        ui.set_min_width(440.0);
                        ui.vertical_centered(|ui| {
                            display_value(ui, results.grade.as_str(), grade_color(results.grade));
                            ui.add_space(theme::SPACE_SM);
                            ui.label(
                                RichText::new(format!("{} [{}]", results.title, results.version))
                                    .size(theme::FONT_TITLE)
                                    .color(TEXT),
                            );
                            ui.label(
                                RichText::new(format!("{:.2}★", results.stars))
                                    .size(theme::FONT_CAPTION)
                                    .color(MUTED),
                            );
                            ui.add_space(14.0);
                            ui.label(
                                RichText::new(format!("Accuracy  {:.2}%", results.accuracy))
                                    .size(theme::FONT_BODY)
                                    .color(TEXT),
                            );
                            ui.label(
                                RichText::new(format!("Max combo  {}x", results.max_combo))
                                    .size(theme::FONT_BODY)
                                    .color(TEXT),
                            );
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(format!(
                                    "300  {}   ·   100  {}   ·   50  {}   ·   miss  {}",
                                    results.hits300, results.hits100, results.hits50, results.misses
                                ))
                                .size(theme::FONT_CAPTION)
                                .color(MUTED),
                            );
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(format!("+{} PP", format_num(results.pp_earned)))
                                    .size(theme::FONT_TITLE)
                                    .color(Color32::from_rgb(250, 204, 21)),
                            );
                            if results.was_first_clear {
                                ui.label(
                                    RichText::new(format!(
                                        "First clear +{}",
                                        format_num(results.first_clear_bonus)
                                    ))
                                    .size(theme::FONT_CAPTION)
                                    .color(ACCENT),
                                );
                            }
                            if results.grade_bonus_pp > 0.0 {
                                ui.label(
                                    RichText::new(format!(
                                        "Grade bonus +{}",
                                        format_num(results.grade_bonus_pp)
                                    ))
                                    .size(theme::FONT_CAPTION)
                                    .color(Color32::from_rgb(125, 211, 252)),
                                );
                            }
                        });
                    });

                    ui.add_space(22.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        if primary_button(ui, "Song Select").clicked() {
                            let key = results.map_key.clone();
                            self.return_to_hub(now);
                            self.selected_local = self
                                .library
                                .entries
                                .iter()
                                .position(|e| e.map.key() == key);
                        }
                        if ui
                            .add_enabled_ui(self.retry_map.is_some(), |ui| {
                                ghost_button(ui, "Retry")
                            })
                            .inner
                            .clicked()
                        {
                            if let Some(map) = self.retry_map.clone() {
                                self.play_map(ctx, map);
                            }
                        }
                        if ghost_button(ui, "Endless").clicked() {
                            self.start_endless(now);
                        }
                    });
                });
            });
    }
}

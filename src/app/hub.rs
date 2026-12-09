use eframe::egui;
use egui::{Color32, Pos2, Rect, RichText, Sense, Stroke, Vec2};

use crate::beatmap::library::LibrarySort;
use crate::beatmap::mirror::{spawn_download, spawn_search, MirrorJobKind};
use crate::game::balance::visual_radius_osu;
use crate::game::engine::{format_num, Game, PlayMode};
use crate::game::types::UpgradeId;
use crate::ui::theme::{self, ACCENT, BG_WELL, DANGER, GOLD, MUTED, TEXT, TEXT_DIM};
use crate::ui::widgets::{
    ghost_button, metric_chip, nav_item, page_subtitle, page_title, pill_toggle, primary_button,
    section_title, upgrade_buy_row, BuyAction,
};

use super::keybinds::{self, BindAction};
use super::util::{format_length, upgrade_effect_blurb};
use super::{HubTab, OsuIdleApp, Screen};

/// UV rect for cover/crop fit (preserve aspect, center crop) — lazer song-panel style.
fn cover_uv(tex_size: Vec2, dest: Rect) -> Rect {
    let tw = tex_size.x.max(1.0);
    let th = tex_size.y.max(1.0);
    let tex_aspect = tw / th;
    let dest_aspect = dest.width() / dest.height().max(1.0);
    if tex_aspect > dest_aspect {
        // Wider than panel — crop left/right.
        let visible_w = (dest_aspect / tex_aspect).clamp(0.01, 1.0);
        let u0 = (1.0 - visible_w) * 0.5;
        Rect::from_min_max(Pos2::new(u0, 0.0), Pos2::new(u0 + visible_w, 1.0))
    } else {
        // Taller than panel — crop top/bottom.
        let visible_h = (tex_aspect / dest_aspect).clamp(0.01, 1.0);
        let v0 = (1.0 - visible_h) * 0.5;
        Rect::from_min_max(Pos2::new(0.0, v0), Pos2::new(1.0, v0 + visible_h))
    }
}

#[cfg(test)]
mod cover_uv_tests {
    use super::cover_uv;
    use egui::{Pos2, Rect, Vec2};

    #[test]
    fn landscape_into_square_crops_sides() {
        let uv = cover_uv(
            Vec2::new(1920.0, 1080.0),
            Rect::from_min_size(Pos2::ZERO, Vec2::new(200.0, 200.0)),
        );
        assert!(uv.min.x > 0.05 && uv.max.x < 0.95, "should crop sides");
        assert!((uv.min.y - 0.0).abs() < 1e-4 && (uv.max.y - 1.0).abs() < 1e-4);
    }

    #[test]
    fn landscape_into_wide_strip_crops_top_bottom() {
        // Song rows are short+wide → cover by filling width and cropping height.
        let uv = cover_uv(
            Vec2::new(1920.0, 1080.0),
            Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 66.0)),
        );
        assert!((uv.min.x - 0.0).abs() < 1e-4 && (uv.max.x - 1.0).abs() < 1e-4);
        assert!(uv.min.y > 0.05 && uv.max.y < 0.95, "should crop top/bottom");
    }
}

impl OsuIdleApp {
    pub(crate) fn auto_unlocked(&self) -> bool {
        let a = &self.game.save.auto_upgrades;
        self.game.save.auto_enabled
            || a.accuracy > 0
            || a.reliability > 0
            || a.aim > 0
            || a.difficulty_cap > 0
            || a.playlist > 0
            || self.game.save.prestige_rank.index() >= 2
    }

    pub(crate) fn draw_hub(&mut self, ctx: &egui::Context, now: f64) {
        egui::SidePanel::left("hub_sidebar")
            .exact_width(228.0)
            .resizable(false)
            .frame(theme::panel_frame())
            .show(ctx, |ui| {
                ui.label(
                    RichText::new("osu! Idle")
                        .strong()
                        .size(theme::FONT_TITLE)
                        .color(ACCENT),
                );
                ui.label(
                    RichText::new("idle · maps · auto")
                        .size(theme::FONT_CAPTION)
                        .color(MUTED),
                );
                ui.add_space(theme::SPACE_MD);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                    metric_chip(ui, "PP", format_num(self.game.save.pp), true);
                    metric_chip(
                        ui,
                        "PP/s",
                        format_num(self.game.displayed_pps()),
                        false,
                    );
                });
                ui.add_space(12.0);
                ui.separator();
                ui.add_space(8.0);

                for (tab, label) in [
                    (HubTab::Songs, "Songs"),
                    (HubTab::Upgrades, "Upgrades"),
                    (HubTab::Auto, "Auto"),
                    (HubTab::Rank, "Rank"),
                    (HubTab::Settings, "Settings"),
                ] {
                    if nav_item(ui, label, self.hub_tab == tab).clicked() {
                        if self.hub_tab == HubTab::Settings && tab != HubTab::Settings {
                            self.rebind_capture = None;
                        }
                        self.hub_tab = tab;
                    }
                    ui.add_space(2.0);
                }

                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    if self.game.save.auto_enabled {
                        theme::glass_frame().show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let live = &self.game.auto_live;
                            ui.label(
                                RichText::new("Auto live")
                                    .strong()
                                    .size(theme::FONT_CAPTION)
                                    .color(ACCENT),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "{:.1}% · miss {:.1}%",
                                    live.accuracy(),
                                    live.miss_rate()
                                ))
                                .size(theme::FONT_CAPTION)
                                .color(TEXT),
                            );
                            ui.label(
                                RichText::new(format!("{:.1} PP/s", live.pps()))
                                    .size(theme::FONT_CAPTION)
                                    .color(MUTED),
                            );
                        });
                        ui.add_space(8.0);
                    }
                    ui.label(
                        RichText::new(format!(
                            "Rank {} · ×{:.2}",
                            self.game.save.prestige_rank.as_str(),
                            self.game.collection_mult()
                        ))
                        .size(theme::FONT_CAPTION)
                        .color(MUTED),
                    );
                });
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(BG_WELL)
                    .inner_margin(egui::Margin::symmetric(20, 18)),
            )
            .show(ctx, |ui| match self.hub_tab {
                HubTab::Songs => self.draw_songs_tab(ui, ctx),
                HubTab::Upgrades => self.draw_upgrades_tab(ui),
                HubTab::Auto => self.draw_auto_tab(ui),
                HubTab::Rank => self.draw_rank_tab(ui, now),
                HubTab::Settings => self.draw_settings_tab(ui),
            });
    }

    pub(crate) fn draw_songs_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                page_title(ui, "Song Select");
                page_subtitle(ui, "Import, browse, or download maps — then play.");
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                if ghost_button(ui, "Play Endless").clicked() {
                    self.start_endless(ctx.input(|i| i.time) * 1000.0);
                }
                if ghost_button(ui, "Refresh").clicked() {
                    self.library.rescan();
                    self.status = self.library.status.clone();
                }
                if ghost_button(ui, "Link Songs").clicked() {
                    if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                        match self.library.set_songs_folder(&folder) {
                            Ok(()) => self.status = self.library.status.clone(),
                            Err(e) => self.status = format!("Songs link failed: {e}"),
                        }
                    }
                }
                if primary_button(ui, "Import .osz").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("osu beatmap", &["osz"])
                        .pick_file()
                    {
                        match self.library.import_osz_file(&path) {
                            Ok(n) => self.status = format!("Imported {n} difficulties"),
                            Err(e) => self.status = format!("Import failed: {e}"),
                        }
                    }
                }
            });
        });

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Filter")
                    .size(theme::FONT_CAPTION)
                    .color(MUTED),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.library.filter)
                    .desired_width(240.0)
                    .hint_text("artist, title, mapper, stars…"),
            );
            ui.add_space(10.0);
            ui.label(
                RichText::new("Sort")
                    .size(theme::FONT_CAPTION)
                    .color(MUTED),
            );
            let mut sort = self.library.sort;
            egui::ComboBox::from_id_salt("library_sort")
                .selected_text(sort.label())
                .width(128.0)
                .show_ui(ui, |ui| {
                    for option in LibrarySort::ALL {
                        ui.selectable_value(&mut sort, option, option.label());
                    }
                });
            if sort != self.library.sort {
                // Preserve selection across reordering by map key.
                let selected_key = self
                    .selected_local
                    .and_then(|i| self.library.entries.get(i))
                    .map(|e| e.map.key());
                self.library.set_sort(sort);
                self.selected_local =
                    selected_key.and_then(|key| {
                        self.library
                            .entries
                            .iter()
                            .position(|e| e.map.key() == key)
                    });
            }
            ui.add_space(12.0);
            let relax_unlocked = self.game.relax_unlocked();
            if relax_unlocked {
                let relax_on = self.game.relax_enabled;
                if pill_toggle(ui, "Relax", relax_on).clicked() {
                    let first = !self.game.save.seen_hints.relax;
                    self.game.toggle_relax();
                    if first && self.game.relax_enabled {
                        self.show_relax_hint = true;
                    }
                }
            } else {
                let rank = self.game.relax_unlock_rank().as_str();
                ui.add_enabled_ui(false, |ui| {
                    let _ = pill_toggle(ui, "Relax", false);
                });
                ui.label(
                    RichText::new(format!("Unlocks at Rank {rank} + 2.5k lifetime PP"))
                        .size(theme::FONT_CAPTION)
                        .color(MUTED),
                );
            }
        });

        let status = if self.status.is_empty() {
            self.library.status.clone()
        } else {
            self.status.clone()
        };
        ui.label(
            RichText::new(status)
                .size(theme::FONT_CAPTION)
                .color(MUTED),
        );
        ui.add_space(8.0);

        let avail = ui.available_height();
        ui.horizontal(|ui| {
            ui.set_min_height(avail);

            ui.vertical(|ui| {
                ui.set_width(ui.available_width() * 0.58);
                section_title(ui, "Library");

                let indices = self.library.filtered_indices().to_vec();

                let (arrow_up, arrow_down, enter) = ui.input(|i| {
                    (
                        i.key_pressed(egui::Key::ArrowUp),
                        i.key_pressed(egui::Key::ArrowDown),
                        i.key_pressed(egui::Key::Enter),
                    )
                });
                if !indices.is_empty() {
                    let cur_pos = self
                        .selected_local
                        .and_then(|sel| indices.iter().position(|&i| i == sel));
                    if arrow_down {
                        let next = cur_pos.map(|p| (p + 1).min(indices.len() - 1)).unwrap_or(0);
                        self.selected_local = Some(indices[next]);
                    } else if arrow_up {
                        let next = cur_pos.map(|p| p.saturating_sub(1)).unwrap_or(0);
                        self.selected_local = Some(indices[next]);
                    } else if enter {
                        if let Some(pos) = cur_pos {
                            let idx = indices[pos];
                            let entry = &self.library.entries[idx];
                            let gate = self.game.map_gate_info(&entry.key, entry.map.star_rating);
                            if gate.unlocked {
                                let map = entry.map.clone();
                                self.play_map(ctx, map);
                            }
                        }
                    }
                }

                const ROW_HEIGHT: f32 = 72.0;
                if indices.is_empty() {
                    ui.label(
                        RichText::new(
                            "No maps yet — import a .osz, link your Songs folder, or download from the mirror.",
                        )
                        .color(MUTED),
                    );
                } else {
                egui::ScrollArea::vertical()
                    .id_salt("library_scroll")
                    .auto_shrink([false, false])
                    .show_rows(ui, ROW_HEIGHT, indices.len(), |ui, row_range| {
                        for row in row_range {
                            let idx = indices[row];
                            // Pull display fields without cloning the full Beatmap (hit objects).
                            let (
                                artist,
                                title,
                                version,
                                creator,
                                stars,
                                length_ms,
                                key,
                                bg_path,
                            ) = {
                                let e = &self.library.entries[idx];
                                (
                                    e.map.display_artist_str().to_string(),
                                    e.map.display_title_str().to_string(),
                                    e.map.version.clone(),
                                    e.map.creator.clone(),
                                    e.map.star_rating,
                                    e.map.length_ms,
                                    e.key.clone(),
                                    e.map.background_path(),
                                )
                            };
                            if let Some(path) = bg_path {
                                self.request_library_thumb(&key, path);
                            }
                            let selected = self.selected_local == Some(idx);
                            let gate = self.game.map_gate_info(&key, stars);
                            let len = format_length(length_ms);
                            let thumb = self.library_thumbs.get(&key).cloned();

                            let row_h = ROW_HEIGHT - 6.0;
                            let (row_rect, row_resp) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), row_h),
                                Sense::click(),
                            );
                            let painter = ui.painter_at(row_rect);
                            let radius = 12.0;
                            if let Some(tex) = thumb.as_ref() {
                                // Lazer-style cover: center-crop preserve aspect (never stretch).
                                let uv = cover_uv(tex.size_vec2(), row_rect);
                                painter.image(tex.id(), row_rect, uv, Color32::WHITE);
                                painter.rect_filled(
                                    row_rect,
                                    radius,
                                    Color32::from_rgba_unmultiplied(
                                        6,
                                        8,
                                        14,
                                        if selected { 150 } else { 185 },
                                    ),
                                );
                            } else {
                                painter.rect_filled(
                                    row_rect,
                                    radius,
                                    if selected {
                                        Color32::from_rgba_unmultiplied(0x0E, 0x22, 0x28, 230)
                                    } else {
                                        theme::GLASS_FILL
                                    },
                                );
                            }
                            let stroke = if selected {
                                Stroke::new(1.5_f32, theme::ACCENT_RING)
                            } else {
                                Stroke::new(1.0_f32, theme::GLASS_EDGE)
                            };
                            painter.rect_stroke(
                                row_rect,
                                radius,
                                stroke,
                                egui::StrokeKind::Inside,
                            );

                            let mut play_clicked = false;
                            let mut unlock_clicked = false;
                            ui.scope_builder(
                                egui::UiBuilder::new().max_rect(row_rect.shrink2(Vec2::new(12.0, 8.0))),
                                |ui| {
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.label(
                                                RichText::new(format!("{artist} — {title}"))
                                                    .size(theme::FONT_BODY)
                                                    .strong()
                                                    .color(if selected { TEXT } else { TEXT_DIM }),
                                            );
                                            ui.label(
                                                RichText::new(format!(
                                                    "[{version}]  ·  mapped by {creator}  ·  {stars:.2}★  ·  {len}"
                                                ))
                                                .size(theme::FONT_CAPTION)
                                                .color(MUTED),
                                            );
                                            if !gate.unlocked {
                                                ui.label(
                                                    RichText::new(format!(
                                                        "Locked — need rank {} or unlock for {} PP",
                                                        gate.required_rank.as_str(),
                                                        format_num(gate.unlock_cost)
                                                    ))
                                                    .size(theme::FONT_CAPTION)
                                                    .color(Color32::from_rgb(251, 146, 60)),
                                                );
                                            }
                                        });
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                ui.spacing_mut().item_spacing.x = 8.0;
                                                if gate.unlocked {
                                                    if primary_button(ui, "Play").clicked() {
                                                        play_clicked = true;
                                                    }
                                                } else {
                                                    let can = self.game.save.pp >= gate.unlock_cost;
                                                    ui.add_enabled_ui(can, |ui| {
                                                        if ghost_button(
                                                            ui,
                                                            format!(
                                                                "Unlock {} PP",
                                                                format_num(gate.unlock_cost)
                                                            ),
                                                        )
                                                        .clicked()
                                                        {
                                                            unlock_clicked = true;
                                                        }
                                                    });
                                                }
                                            },
                                        );
                                    });
                                },
                            );

                            if play_clicked {
                                let map = self.library.entries[idx].map.clone();
                                self.play_map(ctx, map);
                            } else if unlock_clicked {
                                if self.game.try_unlock_map(&key, stars) {
                                    self.status = format!("Unlocked {title}");
                                } else {
                                    self.status = "Not enough PP to unlock".into();
                                }
                            } else if row_resp.clicked() {
                                self.selected_local = Some(idx);
                            }
                            ui.add_space(4.0);
                        }
                    });
                }
            });

            ui.add_space(12.0);

            ui.vertical(|ui| {
                section_title(ui, "Online mirror");
                let mirror_busy = self.mirror_job_busy();
                let searching = self
                    .mirror_job
                    .as_ref()
                    .is_some_and(|j| j.kind == MirrorJobKind::Search);
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.mirror_query)
                            .desired_width(180.0)
                            .hint_text("search query")
                            .interactive(!mirror_busy),
                    );
                    let search_label = if searching {
                        "Searching…"
                    } else {
                        "Search"
                    };
                    if ghost_button(ui, search_label).clicked() && !mirror_busy {
                        self.mirror_busy_label = "Searching mirror…".into();
                        self.status = self.mirror_busy_label.clone();
                        self.mirror_job = Some(spawn_search(
                            self.mirror_cfg.clone(),
                            self.mirror_query.clone(),
                            20,
                        ));
                    }
                    if mirror_busy && ghost_button(ui, "Cancel").clicked() {
                        self.cancel_mirror_job();
                    }
                });

                if !self.mirror_busy_label.is_empty() {
                    ui.label(
                        RichText::new(&self.mirror_busy_label)
                            .small()
                            .color(ACCENT),
                    );
                }
                if let Some((received, total)) = self.mirror_download_progress {
                    let frac = match total {
                        Some(t) if t > 0 => (received as f32 / t as f32).clamp(0.0, 1.0),
                        _ => ((received as f32 / (8.0 * 1024.0 * 1024.0)) % 1.0).clamp(0.05, 0.95),
                    };
                    let bar = egui::ProgressBar::new(frac)
                        .desired_width(ui.available_width())
                        .animate(total.is_none());
                    ui.add(bar);
                }

                egui::ScrollArea::vertical()
                    .id_salt("mirror_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (i, hit) in self.mirror_hits.clone().into_iter().enumerate() {
                            let selected = self.selected_mirror == Some(i);
                            let diff_summary = hit
                                .difficulties
                                .iter()
                                .map(|d| format!("{} ({:.1}★)", d.version, d.stars))
                                .collect::<Vec<_>>()
                                .join(", ");
                            let stroke = if selected {
                                Stroke::new(1.5_f32, ACCENT)
                            } else {
                                Stroke::new(
                                    1.0_f32,
                                    Color32::from_rgba_unmultiplied(148, 163, 184, 40),
                                )
                            };
                            let downloading_this = self.mirror_job.as_ref().is_some_and(|j| {
                                j.kind == MirrorJobKind::Download && j.set_id == Some(hit.set_id)
                            });
                            theme::glass_frame().stroke(stroke).show(ui, |ui| {
                                ui.label(
                                    RichText::new(format!("{} — {}", hit.artist, hit.title))
                                        .size(theme::FONT_BODY)
                                        .strong()
                                        .color(TEXT),
                                );
                                ui.label(
                                    RichText::new(format!(
                                        "mapped by {}  ·  set {}",
                                        hit.creator, hit.set_id
                                    ))
                                    .size(theme::FONT_CAPTION)
                                    .color(MUTED),
                                );
                                ui.label(RichText::new(&diff_summary).size(theme::FONT_CAPTION).color(MUTED));
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    if ghost_button(ui, "Select").clicked() {
                                        self.selected_mirror = Some(i);
                                    }
                                    let dl_label = if downloading_this {
                                        "Downloading…"
                                    } else {
                                        "Download set"
                                    };
                                    if primary_button(ui, dl_label).clicked()
                                        && !self.mirror_job_busy()
                                    {
                                        let cache = self.library.mirror_cache_dir();
                                        self.mirror_download_progress = Some((0, None));
                                        self.mirror_busy_label =
                                            format!("Downloading set {}…", hit.set_id);
                                        self.status = self.mirror_busy_label.clone();
                                        self.mirror_job = Some(spawn_download(
                                            self.mirror_cfg.clone(),
                                            hit.set_id,
                                            cache,
                                        ));
                                    }
                                });
                            });
                            ui.add_space(6.0);
                        }
                    });
            });
        });
    }

    pub(crate) fn draw_upgrades_tab(&mut self, ui: &mut egui::Ui) {
        page_title(ui, "Upgrades");
        page_subtitle(ui, "Spend PP to grow endless and map performance.");
        ui.add_space(theme::SPACE_MD);

        egui::ScrollArea::vertical()
            .id_salt("upgrades_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for row in self.game.upgrade_rows() {
                    theme::glass_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(row.name)
                                    .strong()
                                    .size(theme::FONT_METRIC)
                                    .color(TEXT),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                metric_chip(ui, "Lv", format!("{}", row.level), true);
                            });
                        });
                        ui.label(
                            RichText::new(row.description)
                                .size(theme::FONT_CAPTION)
                                .color(MUTED),
                        );
                        ui.label(
                            RichText::new(upgrade_effect_blurb(row.id, row.level))
                                .size(theme::FONT_CAPTION)
                                .color(ACCENT),
                        );
                        ui.add_space(theme::SPACE_SM);
                        if row.maxed {
                            ui.label(RichText::new("MAX").strong().color(MUTED));
                        } else {
                            ui.label(
                                RichText::new(format!("Cost {} PP", format_num(row.cost)))
                                    .size(theme::FONT_BODY)
                                    .color(GOLD),
                            );
                            let action = upgrade_buy_row(
                                ui,
                                row.affordable && !row.maxed,
                                row.affordable && !row.maxed,
                                row.affordable && !row.maxed,
                            );
                            self.apply_buy_action(row.id, action, false);
                        }
                    });
                    ui.add_space(theme::SPACE_SM);
                }

                ui.separator();
                section_title(ui, "Collection");
                ui.label(
                    RichText::new(format!(
                        "Multiplier ×{:.2} · {} clears tracked",
                        self.game.collection_mult(),
                        self.game.save.map_records.len()
                    ))
                    .color(TEXT),
                );
                ui.label(
                    RichText::new("Clears and grades persist across prestige.")
                        .size(theme::FONT_CAPTION)
                        .color(MUTED),
                );
                ui.add_space(6.0);

                let mut records: Vec<_> = self.game.save.map_records.iter().collect();
                records.sort_by(|a, b| a.0.cmp(b.0));
                if records.is_empty() {
                    ui.label(
                        RichText::new("No clears yet — finish a map to grow your collection.")
                            .color(MUTED),
                    );
                }
                for (key, rec) in records.into_iter().take(12) {
                    ui.label(
                        RichText::new(format!(
                            "{}  ·  {}  ·  {:.1}%  ·  {}x  ·  {} PP",
                            key,
                            rec.best_grade.as_str(),
                            rec.best_acc,
                            rec.best_combo,
                            format_num(rec.total_pp_from_map)
                        ))
                        .size(theme::FONT_CAPTION)
                        .color(MUTED),
                    );
                }
                if self.game.save.map_records.len() > 12 {
                    ui.label(
                        RichText::new(format!(
                            "…and {} more",
                            self.game.save.map_records.len() - 12
                        ))
                        .size(theme::FONT_CAPTION)
                        .color(MUTED),
                    );
                }
            });
    }

    pub(crate) fn draw_auto_tab(&mut self, ui: &mut egui::Ui) {
        page_title(ui, "Auto");
        page_subtitle(ui, "Idle farming — weaker than a good human clear.");
        ui.add_space(6.0);

        if !self.auto_unlocked() {
            theme::glass_frame().show(ui, |ui| {
                ui.label(
                    RichText::new("Auto is locked")
                        .strong()
                        .size(theme::FONT_METRIC)
                        .color(TEXT),
                );
                ui.label(
                    RichText::new(
                        "Unlock by reaching Rank B, enabling Auto once, or buying any Auto upgrade.",
                    )
                    .color(MUTED),
                );
            });
            return;
        }

        if self.show_auto_hint || !self.game.save.seen_hints.auto {
            theme::glass_frame().show(ui, |ui| {
                ui.label(
                    RichText::new(
                        "Auto plays maps for you (weaker than a good human). Upgrade accuracy, reliability, aim, star cap, and playlist slots.",
                    )
                    .size(theme::FONT_CAPTION)
                    .color(TEXT),
                );
                if ghost_button(ui, "Dismiss tip").clicked() {
                    self.show_auto_hint = false;
                    if !self.game.save.seen_hints.auto {
                        self.game.save.seen_hints.auto = true;
                        self.game.persist();
                    }
                }
            });
            ui.add_space(8.0);
        }

        let mut auto_on = self.game.save.auto_enabled;
        if pill_toggle(ui, if auto_on { "Auto: ON" } else { "Auto: OFF" }, auto_on)
            .clicked()
        {
            auto_on = !auto_on;
            self.game.set_auto_enabled(auto_on);
            if auto_on {
                self.show_auto_hint = false;
            }
        }

        ui.add_space(8.0);
        let live = &self.game.auto_live;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
            metric_chip(ui, "Acc", format!("{:.1}%", live.accuracy()), true);
            metric_chip(ui, "Miss", format!("{:.1}%", live.miss_rate()), false);
            metric_chip(ui, "PP/s", format!("{:.1}", live.pps()), true);
            metric_chip(ui, "Cap", format!("{:.2}★", self.game.auto_cap()), false);
            metric_chip(
                ui,
                "Slots",
                format!("{}", self.game.playlist_slots()),
                false,
            );
        });
        ui.label(
            RichText::new(format!(
                "Playlist: {} / {} maps queued",
                self.game.save.auto_playlist.len(),
                self.game.playlist_slots()
            ))
            .size(theme::FONT_CAPTION)
            .color(MUTED),
        );

        ui.add_space(10.0);
        section_title(ui, "Auto upgrades");
        egui::ScrollArea::vertical()
            .id_salt("auto_upgrades_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for row in self.game.auto_upgrade_rows() {
                    theme::glass_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(row.name)
                                    .strong()
                                    .size(theme::FONT_METRIC)
                                    .color(TEXT),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                metric_chip(ui, "Lv", format!("{}", row.level), true);
                            });
                        });
                        ui.label(
                            RichText::new(row.description)
                                .size(theme::FONT_CAPTION)
                                .color(MUTED),
                        );
                        ui.label(
                            RichText::new(upgrade_effect_blurb(row.id, row.level))
                                .size(theme::FONT_CAPTION)
                                .color(ACCENT),
                        );
                        ui.add_space(theme::SPACE_SM);
                        if row.maxed {
                            ui.label(RichText::new("MAX").strong().color(MUTED));
                        } else {
                            ui.label(
                                RichText::new(format!("Cost {} PP", format_num(row.cost)))
                                    .size(theme::FONT_BODY)
                                    .color(GOLD),
                            );
                            let action = upgrade_buy_row(
                                ui,
                                row.affordable && !row.maxed,
                                row.affordable && !row.maxed,
                                row.affordable && !row.maxed,
                            );
                            self.apply_buy_action(row.id, action, true);
                        }
                    });
                    ui.add_space(theme::SPACE_SM);
                }
            });
    }

    pub(crate) fn draw_rank_tab(&mut self, ui: &mut egui::Ui, now: f64) {
        page_title(ui, "Rank");
        page_subtitle(ui, "Prestige for a permanent PP multiplier.");
        ui.label(
            RichText::new("Prestige resets active upgrades but keeps collection and Auto progress.")
                .size(theme::FONT_CAPTION)
                .color(MUTED),
        );
        ui.add_space(12.0);

        let info = self.game.prestige_info();
        theme::glass_frame().show(ui, |ui| {
            ui.set_min_width(360.0);
            ui.label(
                RichText::new(format!("Current rank {}", info.rank.as_str()))
                    .strong()
                    .size(theme::FONT_TITLE)
                    .color(TEXT),
            );
            ui.label(
                RichText::new(format!("Prestige multiplier ×{:.2}", info.mult)).color(ACCENT),
            );
            ui.label(
                RichText::new(format!("Lifetime PP {}", format_num(info.total_pp)))
                    .size(theme::FONT_CAPTION)
                    .color(MUTED),
            );
            ui.add_space(10.0);
            if let Some(next) = info.next {
                ui.label(format!(
                    "Next {} (×{:.2}) — need {} lifetime PP",
                    next.as_str(),
                    info.next_mult.unwrap_or(1.0),
                    format_num(info.cost)
                ));
                ui.add_space(8.0);
                ui.add_enabled_ui(info.ready, |ui| {
                    if primary_button(ui, "Rank Up (prestige)").clicked() {
                        self.game.try_prestige();
                        self.music.stop();
                        self.bg_texture = None;
                        self.bg_load_rx = None;
                        self.retry_map = None;
                        self.game.start_sequencer(now);
                        self.paused = false;
                        self.screen = Screen::Playing;
                    }
                });
                if !info.ready {
                    ui.label(
                        RichText::new("Keep earning lifetime PP to unlock the next rank.")
                            .size(theme::FONT_CAPTION)
                            .color(MUTED),
                    );
                }
            } else {
                ui.label(RichText::new("Max rank reached.").color(ACCENT));
            }
        });
    }

    pub(crate) fn draw_settings_tab(&mut self, ui: &mut egui::Ui) {
        self.poll_rebind_capture(ui.ctx());

        page_title(ui, "Settings");
        page_subtitle(ui, "Audio, motion, offset, and local preferences.");
        ui.add_space(8.0);

        theme::glass_frame().show(ui, |ui| {
            ui.set_min_width(360.0);
            let mut vol = self.game.save.settings.master_volume;
            if ui
                .add(egui::Slider::new(&mut vol, 0.0..=1.0).text("Hitsound volume"))
                .changed()
            {
                self.game.save.settings.master_volume = vol;
                self.audio.set_volume(vol);
                self.game.persist();
            }
            let mut music_vol = self.game.save.settings.music_volume;
            if ui
                .add(egui::Slider::new(&mut music_vol, 0.0..=1.0).text("Music volume"))
                .changed()
            {
                self.game.save.settings.music_volume = music_vol;
                self.music.set_volume(music_vol);
                self.game.persist();
            }
            let mut hs = self.game.save.settings.hitsounds;
            if ui.checkbox(&mut hs, "Hitsounds").changed() {
                self.game.save.settings.hitsounds = hs;
                self.audio.enabled = hs;
                self.game.persist();
            }
            let mut rm = self.game.save.settings.reduced_motion;
            if ui.checkbox(&mut rm, "Reduced motion").changed() {
                self.game.save.settings.reduced_motion = rm;
                self.game.persist();
            }

            ui.add_space(10.0);
            ui.label(RichText::new("Universal offset").strong());
            let mut offset = self.game.save.settings.audio_offset_ms;
            if ui
                .add(
                    egui::Slider::new(&mut offset, -150..=150)
                        .text("ms")
                        .suffix(" ms"),
                )
                .changed()
            {
                self.game.save.settings.audio_offset_ms = offset;
                self.game.persist();
            }
            ui.label(
                RichText::new("Positive = hit objects later relative to the song (stable-style).")
                    .size(theme::FONT_CAPTION)
                    .color(MUTED),
            );

            let hit_a = keybinds::key_display(self.hit_key_primary());
            let hit_b = keybinds::key_display(self.hit_key_secondary());
            ui.horizontal(|ui| {
                if self.offset_cal.active {
                    if ghost_button(ui, "Stop calibration").clicked() {
                        self.offset_cal.active = false;
                        self.offset_cal.samples.clear();
                    }
                    ui.label(
                        RichText::new(format!(
                            "Tap {hit_a}/{hit_b} with the ticks… ({}/8)",
                            self.offset_cal.samples.len()
                        ))
                        .color(ACCENT),
                    );
                } else if primary_button(ui, "Calibrate offset").clicked() {
                    self.rebind_capture = None;
                    self.offset_cal = super::OffsetCalibrator {
                        active: true,
                        next_tick: std::time::Instant::now(),
                        interval_ms: 500,
                        samples: Vec::new(),
                        last_tick_at: std::time::Instant::now(),
                    };
                    self.status =
                        format!("Metronome on — tap {hit_a}/{hit_b} on each tick.");
                }
            });

            ui.add_space(12.0);
            ui.label(RichText::new("Keybinds").strong());
            ui.label(
                RichText::new("Click a bind, then press a key. Escape cancels. Conflicts swap.")
                    .small()
                    .color(MUTED),
            );
            ui.add_space(4.0);

            for action in BindAction::ALL {
                self.draw_rebind_row(ui, *action);
            }

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ghost_button(ui, "Reset keys to default").clicked() {
                    keybinds::reset_keybinds(&mut self.game.save.settings);
                    self.rebind_capture = None;
                    self.game.persist();
                    self.status = "Keybinds reset to Z / X / Escape.".into();
                }
                if self.rebind_capture.is_some() {
                    ui.label(RichText::new("Listening for key…").color(ACCENT));
                }
            });

            ui.add_space(8.0);
            ui.label(
                RichText::new(format!(
                    "Hit with {hit_a} / {hit_b} (or click) — one hit per keydown"
                ))
                .color(MUTED),
            );
            if let Some(skin) = &self.skin {
                ui.label(
                    RichText::new(format!("Skin: {}", skin.config.name))
                        .size(theme::FONT_CAPTION)
                        .color(MUTED),
                );
            }
            ui.label(
                RichText::new(format!(
                    "CS radius: {:.2} osu!px  ·  scale {:.2}  ·  refresh uncapped",
                    if self.game.mode == PlayMode::Map {
                        self.game.visual_radius_osu_current()
                    } else {
                        visual_radius_osu()
                    },
                    self.game.scale
                ))
                .size(theme::FONT_CAPTION)
                .color(MUTED),
            );
        });
    }

    fn draw_rebind_row(&mut self, ui: &mut egui::Ui, action: BindAction) {
        let capturing = self.rebind_capture == Some(action);
        let key = keybinds::resolve_key(&self.game.save.settings, action);
        let key_label = if capturing {
            "Press a key…".to_string()
        } else {
            keybinds::key_display(key)
        };

        ui.horizontal(|ui| {
            ui.label(RichText::new(action.label()).color(TEXT_DIM));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let btn = if capturing {
                    primary_button(ui, key_label)
                } else {
                    ghost_button(ui, key_label)
                };
                if btn.clicked() {
                    if capturing {
                        self.rebind_capture = None;
                        self.status.clear();
                    } else {
                        self.offset_cal.active = false;
                        self.rebind_capture = Some(action);
                        self.status = format!(
                            "Rebinding {} — press a key (Escape to cancel).",
                            action.label()
                        );
                    }
                }
            });
        });

        if capturing {
            ui.label(
                RichText::new("Waiting for key press…")
                    .small()
                    .color(DANGER),
            );
        }
    }

    /// Capture the next key while a Settings rebind row is armed.
    fn poll_rebind_capture(&mut self, ctx: &egui::Context) {
        let Some(action) = self.rebind_capture else {
            return;
        };

        // Escape always cancels capture (even when rebinding Pause).
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.rebind_capture = None;
            self.status = "Rebind cancelled.".into();
            return;
        }

        let pressed = ctx.input(|i| {
            i.events.iter().find_map(|ev| match ev {
                egui::Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    ..
                } => Some(*key),
                _ => None,
            })
        });

        let Some(key) = pressed else {
            return;
        };
        if key == egui::Key::Escape {
            return;
        }

        let swapped = keybinds::assign_key(&mut self.game.save.settings, action, key);
        self.rebind_capture = None;
        self.game.persist();

        let label = keybinds::key_display(key);
        self.status = if let Some(other) = swapped {
            format!(
                "{} → {label} (swapped with {}).",
                action.label(),
                other.label()
            )
        } else {
            format!("{} → {label}.", action.label())
        };
    }

    pub(crate) fn apply_buy_action(&mut self, id: UpgradeId, action: BuyAction, auto: bool) {
        let buy = |game: &mut Game, id: UpgradeId| -> bool {
            if auto {
                game.try_buy_auto(id)
            } else {
                game.try_buy(id)
            }
        };
        match action {
            BuyAction::None => {}
            BuyAction::X1 => {
                let _ = buy(&mut self.game, id);
            }
            BuyAction::X10 => {
                for _ in 0..10 {
                    if !buy(&mut self.game, id) {
                        break;
                    }
                }
            }
            BuyAction::Max => {
                for _ in 0..10_000 {
                    if !buy(&mut self.game, id) {
                        break;
                    }
                }
            }
        }
    }
}

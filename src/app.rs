use eframe::egui;
use egui::{
    Color32, ColorImage, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle,
    TextureOptions, Vec2,
};

use crate::audio::AudioEngine;
use crate::beatmap::mirror::{download_set_to_cache, search_mirror, MirrorConfig, MirrorSearchHit};
use crate::beatmap::parse::Beatmap;
use crate::beatmap::{BeatmapEntry, MapLibrary};
use crate::game::auto::auto_upgrade_def;
use crate::game::balance::{
    approach_rate, current_bpm, upgrade_def, visual_radius_osu, APPROACH_START_SCALE, PLAYFIELD_H,
    PLAYFIELD_W,
};
use crate::game::engine::{format_num, Game, PlayMode, COMBO_COLORS};
use crate::game::types::{Grade, MapResults, UpgradeId};
use crate::map_clock::MapClock;
use crate::music::MusicPlayer;
use crate::skin::{load_skin, SkinTextures};
use crate::ui::theme::{self, ACCENT, BG_DEEP, BG_WELL, GOLD, MUTED, TEXT, TEXT_DIM};
use crate::ui::widgets::{
    danger_button, display_value, ghost_button, metric_chip, nav_item, page_subtitle, page_title,
    pill_toggle, primary_button, section_title, upgrade_buy_row, BuyAction,
};

#[derive(Clone, Debug)]
enum Screen {
    Hub,
    Playing,
    Results(MapResults),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HubTab {
    Songs,
    Upgrades,
    Auto,
    Rank,
    Settings,
}

pub struct OsuIdleApp {
    game: Game,
    audio: AudioEngine,
    music: MusicPlayer,
    skin: Option<SkinTextures>,
    library: MapLibrary,
    mirror_cfg: MirrorConfig,
    mirror_query: String,
    mirror_hits: Vec<MirrorSearchHit>,
    selected_local: Option<usize>,
    selected_mirror: Option<usize>,
    screen: Screen,
    hub_tab: HubTab,
    paused: bool,
    last_time: f64,
    started: bool,
    bg_texture: Option<TextureHandle>,
    retry_map: Option<Beatmap>,
    status: String,
    show_relax_hint: bool,
    show_auto_hint: bool,
    visuals_applied: bool,
    /// Active only in map play; drives audio-synced gameplay time.
    map_clock: Option<MapClock>,
}

impl Default for OsuIdleApp {
    fn default() -> Self {
        let game = Game::new();
        let mut audio = AudioEngine::new();
        audio.set_volume(game.save.settings.master_volume);
        audio.enabled = game.save.settings.hitsounds;
        let music = {
            let m = MusicPlayer::new();
            m.set_volume(game.save.settings.music_volume);
            m
        };
        let show_auto_hint = !game.save.seen_hints.auto;
        Self {
            game,
            audio,
            music,
            skin: None,
            library: MapLibrary::open(),
            mirror_cfg: MirrorConfig::load(),
            mirror_query: String::new(),
            mirror_hits: Vec::new(),
            selected_local: None,
            selected_mirror: None,
            screen: Screen::Hub,
            hub_tab: HubTab::Songs,
            paused: false,
            last_time: 0.0,
            started: false,
            bg_texture: None,
            retry_map: None,
            status: String::new(),
            show_relax_hint: false,
            show_auto_hint,
            visuals_applied: false,
            map_clock: None,
        }
    }
}

impl eframe::App for OsuIdleApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.visuals_applied {
            theme::apply_visuals(ctx);
            self.visuals_applied = true;
        }
        if self.skin.is_none() {
            self.skin = Some(load_skin(ctx));
        }

        let wall_now = ctx.input(|i| i.time) * 1000.0;
        self.game.window_focused = ctx.input(|i| i.focused);

        // Start delayed audio after AudioLeadIn.
        if matches!(self.screen, Screen::Playing)
            && self.game.mode == PlayMode::Map
            && !self.paused
        {
            if let Some(clock) = self.map_clock.as_mut() {
                if clock.should_start_audio(wall_now) {
                    if let Some(map) = self.retry_map.as_ref() {
                        match self.music.play_file(&map.audio_path()) {
                            Ok(()) => {
                                self.music.set_volume(self.game.save.settings.music_volume);
                                clock.mark_audio_started();
                                self.last_time = 0.0;
                            }
                            Err(e) => {
                                // Fall back: mark started and run on wall timeline.
                                self.status = format!("Audio: {e}");
                                clock.mark_audio_started();
                                self.last_time = 0.0;
                            }
                        }
                    }
                }
            }
        }

        let now = match self.screen {
            Screen::Playing if self.game.mode == PlayMode::Map => {
                if self.paused {
                    self.map_clock
                        .as_ref()
                        .map(|c| c.last_now_ms())
                        .unwrap_or(self.last_time)
                } else if let Some(clock) = self.map_clock.as_mut() {
                    clock.now_ms(wall_now, &self.music)
                } else {
                    self.music.position_ms()
                }
            }
            _ => wall_now,
        };

        if !self.started {
            self.game.start_sequencer(wall_now);
            self.last_time = now;
            self.started = true;
        }

        if matches!(self.screen, Screen::Playing) {
            let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
            if escape {
                self.set_paused(!self.paused);
            }

            if !self.paused {
                // Absolute audio timeline — allow larger catch-up after stalls, still capped.
                let dt = (now - self.last_time).clamp(0.0, 250.0);
                self.last_time = now;
                self.game.update(dt, now);

                if let Some(j) = self.game.take_hit_sound() {
                    self.audio.play(j);
                }

                if let Some(results) = self.game.take_results() {
                    self.music.stop();
                    self.map_clock = None;
                    self.bg_texture = None;
                    self.paused = false;
                    self.screen = Screen::Results(results);
                }
            } else {
                // Keep last_time pinned so resume doesn't jump the clock.
                if self.game.mode != PlayMode::Map {
                    self.last_time = now;
                }
            }
        } else {
            self.last_time = now;
            self.paused = false;
        }

        ctx.request_repaint();

        match self.screen.clone() {
            Screen::Hub => self.draw_hub(ctx, now),
            Screen::Playing => self.draw_playing(ctx, now),
            Screen::Results(results) => self.draw_results(ctx, &results, now),
        }

        if let Some(offline) = self.game.pending_offline.clone() {
            egui::Window::new("Welcome back")
                .collapsible(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    let mins = offline.away_ms as f64 / 60_000.0;
                    ui.label(format!("Away for {:.1} minutes", mins));
                    ui.label(format!(
                        "Idle earned {} PP (~{} hits)",
                        format_num(offline.earned_pp),
                        offline.estimated_hits
                    ));
                    if primary_button(ui, "Nice").clicked() {
                        self.game.clear_offline();
                    }
                });
        }

        if self.show_relax_hint {
            egui::Window::new("Relax")
                .collapsible(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, -40.0])
                .frame(theme::glass_frame())
                .show(ctx, |ui| {
                    ui.label("Relax is on — aim with the cursor; taps are automatic.");
                    ui.label(
                        RichText::new("PP is reduced while Relax is active.")
                            .small()
                            .color(MUTED),
                    );
                    if primary_button(ui, "Got it").clicked() {
                        self.show_relax_hint = false;
                    }
                });
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.music.stop();
        self.game.persist();
    }
}

impl OsuIdleApp {
    fn auto_unlocked(&self) -> bool {
        let a = &self.game.save.auto_upgrades;
        self.game.save.auto_enabled
            || a.accuracy > 0
            || a.reliability > 0
            || a.aim > 0
            || a.difficulty_cap > 0
            || a.playlist > 0
            || self.game.save.prestige_rank.index() >= 2
    }

    fn set_paused(&mut self, paused: bool) {
        if self.paused == paused {
            return;
        }
        self.paused = paused;
        if paused {
            self.music.pause();
        } else {
            self.music.resume();
            if self.game.mode == PlayMode::Map {
                self.last_time = self
                    .map_clock
                    .as_ref()
                    .map(|c| c.last_now_ms())
                    .unwrap_or_else(|| self.music.position_ms());
            }
        }
    }

    fn draw_hub(&mut self, ctx: &egui::Context, now: f64) {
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
                                    .size(13.0)
                                    .color(ACCENT),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "{:.1}% · miss {:.1}%",
                                    live.accuracy(),
                                    live.miss_rate()
                                ))
                                .small()
                                .color(TEXT),
                            );
                            ui.label(
                                RichText::new(format!("{:.1} PP/s", live.pps()))
                                    .small()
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
                        .small()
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

    fn draw_songs_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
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
            ui.label(RichText::new("Filter").color(MUTED));
            ui.add(
                egui::TextEdit::singleline(&mut self.library.filter)
                    .desired_width(280.0)
                    .hint_text("artist, title, mapper, stars…"),
            );
            ui.add_space(12.0);
            let relax_on = self.game.relax_enabled;
            if pill_toggle(ui, "Relax", relax_on).clicked() {
                let first = !self.game.save.seen_hints.relax;
                self.game.toggle_relax();
                if first && self.game.relax_enabled {
                    self.show_relax_hint = true;
                }
            }
        });

        let status = if self.status.is_empty() {
            self.library.status.clone()
        } else {
            self.status.clone()
        };
        ui.label(RichText::new(status).small().color(MUTED));
        ui.add_space(8.0);

        let avail = ui.available_height();
        ui.horizontal(|ui| {
            ui.set_min_height(avail);

            ui.vertical(|ui| {
                ui.set_width(ui.available_width() * 0.58);
                section_title(ui, "Library");

                let q = self.library.filter.trim().to_lowercase();
                let rows: Vec<(usize, BeatmapEntry)> = self
                    .library
                    .entries
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| {
                        if q.is_empty() {
                            return true;
                        }
                        let hay = format!(
                            "{} {} {} {} {}",
                            e.map.display_artist(),
                            e.map.display_title(),
                            e.map.creator,
                            e.map.version,
                            e.map.star_rating
                        )
                        .to_lowercase();
                        hay.contains(&q)
                    })
                    .map(|(i, e)| (i, e.clone()))
                    .collect();

                let arrow_up = ui.input(|i| i.key_pressed(egui::Key::ArrowUp));
                let arrow_down = ui.input(|i| i.key_pressed(egui::Key::ArrowDown));
                let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                if !rows.is_empty() {
                    let cur_pos = self
                        .selected_local
                        .and_then(|sel| rows.iter().position(|(i, _)| *i == sel));
                    if arrow_down {
                        let next = cur_pos.map(|p| (p + 1).min(rows.len() - 1)).unwrap_or(0);
                        self.selected_local = Some(rows[next].0);
                    } else if arrow_up {
                        let next = cur_pos.map(|p| p.saturating_sub(1)).unwrap_or(0);
                        self.selected_local = Some(rows[next].0);
                    } else if enter {
                        if let Some(pos) = cur_pos {
                            let entry = &rows[pos].1;
                            let key = entry.map.key();
                            let gate = self.game.map_gate_info(&key, entry.map.star_rating);
                            if gate.unlocked {
                                self.play_map(ctx, entry.map.clone());
                            }
                        }
                    }
                }

                egui::ScrollArea::vertical()
                    .id_salt("library_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if rows.is_empty() {
                            ui.label(
                                RichText::new(
                                    "No maps yet — import a .osz, link your Songs folder, or download from the mirror.",
                                )
                                .color(MUTED),
                            );
                        }

                        for (idx, entry) in &rows {
                            let selected = self.selected_local == Some(*idx);
                            let key = entry.map.key();
                            let gate = self.game.map_gate_info(&key, entry.map.star_rating);
                            let len = format_length(entry.map.length_ms);

                            let frame = if selected {
                                theme::glass_frame_selected()
                            } else {
                                theme::glass_frame()
                            };

                            let response = frame.show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.label(
                                                RichText::new(format!(
                                                    "{} — {}",
                                                    entry.map.display_artist(),
                                                    entry.map.display_title()
                                                ))
                                                .size(theme::FONT_BODY)
                                                .strong()
                                                .color(if selected { TEXT } else { TEXT_DIM }),
                                            );
                                            ui.label(
                                                RichText::new(format!(
                                                    "[{}]  ·  mapped by {}  ·  {:.2}★  ·  {}",
                                                    entry.map.version,
                                                    entry.map.creator,
                                                    entry.map.star_rating,
                                                    len
                                                ))
                                                .small()
                                                .color(MUTED),
                                            );
                                            if !gate.unlocked {
                                                ui.label(
                                                    RichText::new(format!(
                                                        "Locked — need rank {} or unlock for {} PP",
                                                        gate.required_rank.as_str(),
                                                        format_num(gate.unlock_cost)
                                                    ))
                                                    .small()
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
                                                        self.play_map(ctx, entry.map.clone());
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
                                                            if self.game.try_unlock_map(
                                                                &key,
                                                                entry.map.star_rating,
                                                            ) {
                                                                self.status = format!(
                                                                    "Unlocked {}",
                                                                    entry.map.display_title()
                                                                );
                                                            } else {
                                                                self.status =
                                                                    "Not enough PP to unlock"
                                                                        .into();
                                                            }
                                                        }
                                                    });
                                                }
                                            },
                                        );
                                    });
                                })
                                .response;

                            if response.clicked() {
                                self.selected_local = Some(*idx);
                            }
                            ui.add_space(6.0);
                        }
                    });
            });

            ui.add_space(12.0);

            ui.vertical(|ui| {
                section_title(ui, "Online mirror");
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.mirror_query)
                            .desired_width(180.0)
                            .hint_text("search query"),
                    );
                    if ghost_button(ui, "Search").clicked() {
                        match search_mirror(&self.mirror_cfg, &self.mirror_query, 20) {
                            Ok(hits) => {
                                self.status = format!("Mirror returned {} sets", hits.len());
                                self.mirror_hits = hits;
                                self.selected_mirror = None;
                            }
                            Err(e) => {
                                self.status = format!("Mirror search error: {e}");
                                self.mirror_hits.clear();
                            }
                        }
                    }
                });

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
                            theme::glass_frame().stroke(stroke).show(ui, |ui| {
                                ui.label(
                                    RichText::new(format!("{} — {}", hit.artist, hit.title))
                                        .strong()
                                        .color(TEXT),
                                );
                                ui.label(
                                    RichText::new(format!(
                                        "mapped by {}  ·  set {}",
                                        hit.creator, hit.set_id
                                    ))
                                    .small()
                                    .color(MUTED),
                                );
                                ui.label(RichText::new(&diff_summary).small().color(MUTED));
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    if ghost_button(ui, "Select").clicked() {
                                        self.selected_mirror = Some(i);
                                    }
                                    if primary_button(ui, "Download set").clicked() {
                                        let cache = self.library.mirror_cache_dir();
                                        match download_set_to_cache(
                                            &self.mirror_cfg,
                                            hit.set_id,
                                            &cache,
                                        ) {
                                            Ok(maps) => {
                                                self.library.rescan();
                                                self.status = format!(
                                                    "Cached set {} ({} diffs)",
                                                    hit.set_id,
                                                    maps.len()
                                                );
                                            }
                                            Err(e) => {
                                                self.status = format!("Download failed: {e}");
                                            }
                                        }
                                    }
                                });
                            });
                            ui.add_space(6.0);
                        }
                    });
            });
        });
    }

    fn draw_upgrades_tab(&mut self, ui: &mut egui::Ui) {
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
                        .small()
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
                        .small()
                        .color(MUTED),
                    );
                }
                if self.game.save.map_records.len() > 12 {
                    ui.label(
                        RichText::new(format!(
                            "…and {} more",
                            self.game.save.map_records.len() - 12
                        ))
                        .small()
                        .color(MUTED),
                    );
                }
            });
    }

    fn draw_auto_tab(&mut self, ui: &mut egui::Ui) {
        page_title(ui, "Auto");
        page_subtitle(ui, "Idle farming — weaker than a good human clear.");
        ui.add_space(6.0);

        if !self.auto_unlocked() {
            theme::glass_frame().show(ui, |ui| {
                ui.label(
                    RichText::new("Auto is locked")
                        .strong()
                        .size(16.0)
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
                    .small()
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
            .small()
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

    fn draw_rank_tab(&mut self, ui: &mut egui::Ui, now: f64) {
        page_title(ui, "Rank");
        page_subtitle(ui, "Prestige for a permanent PP multiplier.");
        ui.label(
            RichText::new("Prestige resets active upgrades but keeps collection and Auto progress.")
                .small()
                .color(MUTED),
        );
        ui.add_space(12.0);

        let info = self.game.prestige_info();
        theme::glass_frame().show(ui, |ui| {
            ui.set_min_width(360.0);
            ui.label(
                RichText::new(format!("Current rank {}", info.rank.as_str()))
                    .strong()
                    .size(22.0)
                    .color(TEXT),
            );
            ui.label(
                RichText::new(format!("Prestige multiplier ×{:.2}", info.mult)).color(ACCENT),
            );
            ui.label(
                RichText::new(format!("Lifetime PP {}", format_num(info.total_pp)))
                    .small()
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
                        self.retry_map = None;
                        self.game.start_sequencer(now);
                        self.paused = false;
                        self.screen = Screen::Playing;
                    }
                });
                if !info.ready {
                    ui.label(
                        RichText::new("Keep earning lifetime PP to unlock the next rank.")
                            .small()
                            .color(MUTED),
                    );
                }
            } else {
                ui.label(RichText::new("Max rank reached.").color(ACCENT));
            }
        });
    }

    fn draw_settings_tab(&mut self, ui: &mut egui::Ui) {
        page_title(ui, "Settings");
        page_subtitle(ui, "Audio, motion, and local preferences.");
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
            ui.add_space(8.0);
            ui.label(RichText::new("Keys: Z / X (or click) to hit").color(MUTED));
            ui.label(
                RichText::new(format!(
                    "CS radius: {:.2} osu!px  ·  scale {:.2}",
                    if self.game.mode == PlayMode::Map {
                        self.game.visual_radius_osu_current()
                    } else {
                        visual_radius_osu()
                    },
                    self.game.scale
                ))
                .small()
                .color(MUTED),
            );
        });
    }

    fn apply_buy_action(&mut self, id: UpgradeId, action: BuyAction, auto: bool) {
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

    fn draw_playing(&mut self, ctx: &egui::Context, now: f64) {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG_DEEP))
            .show(ctx, |ui| {
                let full = ui.available_rect_before_wrap();
                self.game.set_playfield_layout(full);
                let pw = PLAYFIELD_W * self.game.scale;
                let ph = PLAYFIELD_H * self.game.scale;
                let play = Rect::from_min_size(
                    Pos2::new(self.game.origin.0, self.game.origin.1),
                    Vec2::new(pw, ph),
                );

                let (response, painter) = ui.allocate_painter(full.size(), Sense::click_and_drag());

                if let Some(tex) = &self.bg_texture {
                    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                    painter.image(
                        tex.id(),
                        full,
                        uv,
                        Color32::from_rgba_unmultiplied(255, 255, 255, 55),
                    );
                    painter.rect_filled(
                        full,
                        0.0,
                        Color32::from_rgba_unmultiplied(8, 10, 18, 160),
                    );
                }

                painter.rect_filled(
                    play,
                    14.0,
                    Color32::from_rgba_unmultiplied(12, 16, 24, 230),
                );
                painter.rect_stroke(
                    play,
                    14.0,
                    Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(0x00, 0xD2, 0xD2, 55)),
                    StrokeKind::Outside,
                );
                painter.rect_stroke(
                    play,
                    14.0,
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 18)),
                    StrokeKind::Inside,
                );

                if !self.paused {
                    if let Some(pos) = response.hover_pos() {
                        if play.contains(pos) {
                            let (ox, oy) = self.game.to_osu(pos);
                            self.game.cursor_x = ox;
                            self.game.cursor_y = oy;
                            self.game.cursor_in_field = true;
                        } else {
                            self.game.cursor_in_field = false;
                        }
                    }

                    if !self.game.save.auto_enabled {
                        if response.clicked() {
                            if let Some(pos) = response.interact_pointer_pos() {
                                let (ox, oy) = self.game.to_osu(pos);
                                self.game.cursor_x = ox;
                                self.game.cursor_y = oy;
                            }
                            self.game.key_pressed = true;
                            self.game.try_hit(now);
                        }
                        if response.drag_stopped() || ctx.input(|i| i.pointer.any_released()) {
                            self.game.key_pressed = false;
                        }

                        let pressed_hit = ctx.input(|i| {
                            i.key_pressed(egui::Key::Z) || i.key_pressed(egui::Key::X)
                        });
                        let released_hit = ctx.input(|i| {
                            i.key_released(egui::Key::Z) || i.key_released(egui::Key::X)
                        });
                        if pressed_hit {
                            self.game.key_pressed = true;
                            self.game.try_hit(now);
                        }
                        if released_hit {
                            self.game.key_pressed = false;
                        }
                    }
                }

                self.draw_playfield(&painter, play, now);
                self.draw_play_hud_overlay(&painter, play, now);
            });

        // Minimal interactive HUD strip (Pause / Exit).
        egui::Area::new(egui::Id::new("play_hud_controls"))
            .fixed_pos(Pos2::new(16.0, 12.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                theme::play_hud_frame().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        let pause_label = if self.paused { "Resume" } else { "Pause" };
                        if ghost_button(ui, pause_label).clicked() {
                            self.set_paused(!self.paused);
                        }
                        if danger_button(ui, "Exit").clicked() {
                            self.return_to_hub(now);
                        }
                        if self.paused {
                            ui.label(
                                RichText::new("PAUSED")
                                    .strong()
                                    .color(Color32::from_rgb(251, 191, 36)),
                            );
                        }
                    });
                });
            });
    }

    fn draw_play_hud_overlay(&self, painter: &egui::Painter, play: Rect, now: f64) {
        let pad = 14.0 * self.game.scale.max(0.75);
        let session_pp = if let Some(s) = &self.game.map_session {
            s.map_pp
        } else {
            self.game.save.pp
        };
        let score = format_score_digits(session_pp);
        let acc = format!("{:.2}%", self.game.accuracy());
        let combo = if let Some(s) = &self.game.map_session {
            s.map_combo
        } else {
            self.game.save.combo
        };

        let (progress_label, progress_frac) = if let Some(s) = &self.game.map_session {
            let total = s.map.hit_objects.len().max(1);
            let done = s
                .object_index
                .min(total)
                .saturating_sub(self.game.circles.iter().filter(|c| !c.hit && !c.missed).count());
            let done = done.min(total);
            let frac = done as f32 / total as f32;
            (format!("{done} / {total}"), frac)
        } else {
            (
                format!(
                    "Endless · Rank {} · {:.0} BPM",
                    self.game.save.prestige_rank.as_str(),
                    current_bpm(self.game.save.upgrades.tempo)
                ),
                0.0,
            )
        };

        painter.text(
            Pos2::new(play.max.x - pad, play.min.y + pad),
            egui::Align2::RIGHT_TOP,
            &score,
            egui::FontId::monospace(28.0 * self.game.scale.max(0.8)),
            Color32::from_rgb(245, 248, 255),
        );
        painter.text(
            Pos2::new(
                play.max.x - pad,
                play.min.y + pad + 32.0 * self.game.scale.max(0.8),
            ),
            egui::Align2::RIGHT_TOP,
            &acc,
            egui::FontId::proportional(16.0 * self.game.scale.max(0.8)),
            Color32::from_rgb(186, 198, 220),
        );

        if combo > 0 {
            painter.text(
                Pos2::new(play.min.x + pad, play.max.y - pad),
                egui::Align2::LEFT_BOTTOM,
                format!("{combo}x"),
                egui::FontId::proportional(36.0 * self.game.scale.max(0.8)),
                Color32::from_rgb(255, 255, 255),
            );
        }

        // Progress bar along bottom of playfield.
        let bar_h = 6.0 * self.game.scale.max(0.75);
        let bar = Rect::from_min_max(
            Pos2::new(play.min.x + pad, play.max.y - pad * 0.45 - bar_h),
            Pos2::new(play.max.x - pad, play.max.y - pad * 0.45),
        );
        painter.rect_filled(
            bar,
            3.0,
            Color32::from_rgba_unmultiplied(148, 163, 184, 40),
        );
        if self.game.map_session.is_some() {
            let filled = Rect::from_min_size(
                bar.min,
                Vec2::new(bar.width() * progress_frac.clamp(0.0, 1.0), bar.height()),
            );
            painter.rect_filled(filled, 3.0, ACCENT);
        }
        painter.text(
            Pos2::new(play.max.x - pad, play.max.y - pad - 18.0 * self.game.scale.max(0.8)),
            egui::Align2::RIGHT_BOTTOM,
            &progress_label,
            egui::FontId::proportional(13.0 * self.game.scale.max(0.8)),
            MUTED,
        );

        if let Some(session) = &self.game.map_session {
            let _ = now;
            painter.text(
                Pos2::new(play.min.x + pad, play.min.y + pad),
                egui::Align2::LEFT_TOP,
                format!(
                    "{} [{}]  ·  {:.2}★",
                    session.map.display_title(),
                    session.map.version,
                    session.map.star_rating
                ),
                egui::FontId::proportional(13.0 * self.game.scale.max(0.8)),
                MUTED,
            );
        } else {
            painter.text(
                Pos2::new(play.min.x + pad, play.min.y + pad),
                egui::Align2::LEFT_TOP,
                format!(
                    "Endless  ·  AR {:.2}",
                    approach_rate(self.game.save.upgrades.approach_rate)
                ),
                egui::FontId::proportional(13.0 * self.game.scale.max(0.8)),
                MUTED,
            );
        }
    }

    fn draw_results(&mut self, ctx: &egui::Context, results: &MapResults, now: f64) {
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
                            ui.label(format!("Accuracy  {:.2}%", results.accuracy));
                            ui.label(format!("Max combo  {}x", results.max_combo));
                            ui.add_space(6.0);
                            ui.label(format!(
                                "300  {}   ·   100  {}   ·   50  {}   ·   miss  {}",
                                results.hits300, results.hits100, results.hits50, results.misses
                            ));
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(format!("+{} PP", format_num(results.pp_earned)))
                                    .size(20.0)
                                    .color(Color32::from_rgb(250, 204, 21)),
                            );
                            if results.was_first_clear {
                                ui.label(
                                    RichText::new(format!(
                                        "First clear +{}",
                                        format_num(results.first_clear_bonus)
                                    ))
                                    .color(ACCENT),
                                );
                            }
                            if results.grade_bonus_pp > 0.0 {
                                ui.label(
                                    RichText::new(format!(
                                        "Grade bonus +{}",
                                        format_num(results.grade_bonus_pp)
                                    ))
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

    fn play_map(&mut self, ctx: &egui::Context, map: Beatmap) {
        self.bg_texture = None;
        if let Some(path) = map.background_path() {
            self.bg_texture = load_background_texture(ctx, &path);
        }
        // Stop any previous track; audio starts after AudioLeadIn via map_clock.
        self.music.stop();
        self.music
            .set_volume(self.game.save.settings.music_volume);

        let wall_now = ctx.input(|i| i.time) * 1000.0;
        let lead_in = map.audio_lead_in_ms.max(0.0);
        self.map_clock = Some(MapClock::start(wall_now, lead_in));
        self.retry_map = Some(map.clone());
        self.game.start_map(map);
        // Timeline starts at -lead_in (0 when lead_in is 0).
        self.last_time = -lead_in;
        self.paused = false;
        self.screen = Screen::Playing;

        // Lead-in 0 → start audio immediately on this frame path.
        if lead_in <= 0.0 {
            if let Some(map) = self.retry_map.as_ref() {
                match self.music.play_file(&map.audio_path()) {
                    Ok(()) => {
                        if let Some(c) = self.map_clock.as_mut() {
                            c.mark_audio_started();
                        }
                        self.last_time = 0.0;
                    }
                    Err(e) => {
                        self.status = format!("Audio: {e}");
                        if let Some(c) = self.map_clock.as_mut() {
                            c.mark_audio_started();
                        }
                        self.last_time = 0.0;
                    }
                }
            }
        }
    }

    fn start_endless(&mut self, now: f64) {
        self.music.stop();
        self.map_clock = None;
        self.bg_texture = None;
        self.retry_map = None;
        self.game.stop_map_to_endless(now);
        self.last_time = now;
        self.paused = false;
        self.screen = Screen::Playing;
    }

    fn return_to_hub(&mut self, now: f64) {
        self.music.stop();
        self.map_clock = None;
        self.bg_texture = None;
        self.game.stop_map_to_endless(now);
        self.paused = false;
        self.screen = Screen::Hub;
        self.hub_tab = HubTab::Songs;
        self.status = self.library.status.clone();
    }

    fn draw_playfield(&self, painter: &egui::Painter, play: Rect, now: f64) {
        let skin = self.skin.as_ref();
        let r = self.game.visual_radius_screen();
        let ap = self.game.approach_preempt_ms();
        let reduced = self.game.save.settings.reduced_motion;

        let mut order: Vec<usize> = (0..self.game.circles.len()).collect();
        order.sort_by(|&a, &b| {
            let ca = &self.game.circles[a];
            let cb = &self.game.circles[b];
            ca.hit_at
                .partial_cmp(&cb.hit_at)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(ca.stack_height.cmp(&cb.stack_height).reverse())
        });

        for idx in order {
            let c = &self.game.circles[idx];
            let center = self.game.to_screen(c.x, c.y);
            let combo = COMBO_COLORS[c.combo_color % COMBO_COLORS.len()];

            if c.hit || c.missed {
                let end = if c.hit { c.hit_at } else { c.expire_at };
                let age = ((now - end) / 280.0).clamp(0.0, 1.0) as f32;
                if age >= 1.0 {
                    continue;
                }
                let alpha = ((1.0 - age) * 200.0) as u8;
                let scale = if c.hit {
                    1.0 + age * 0.25
                } else {
                    1.0 - age * 0.15
                };
                self.draw_circle_layers(painter, skin, center, r * scale, combo, alpha);
                continue;
            }

            let approach_start = c.hit_at - ap;
            let progress = ((now - approach_start) / ap).clamp(0.0, 1.0) as f32;
            let approach_scale = APPROACH_START_SCALE + (1.0 - APPROACH_START_SCALE) * progress;

            if progress < 1.0 {
                let ar = r * approach_scale;
                let tint = Color32::from_rgba_unmultiplied(
                    combo[0],
                    combo[1],
                    combo[2],
                    (160.0 + progress * 70.0) as u8,
                );
                if let Some(tex) = skin.and_then(|s| s.approach.as_ref()) {
                    let rect = Rect::from_center_size(center, Vec2::splat(ar * 2.0));
                    painter.image(
                        tex.id(),
                        rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        tint,
                    );
                } else {
                    painter.circle_stroke(center, ar, Stroke::new(2.5_f32, tint));
                }
            }

            self.draw_circle_layers(painter, skin, center, r, combo, 255);
        }

        for b in &self.game.bursts {
            let age = ((now - b.born) / b.life).clamp(0.0, 1.0) as f32;
            let t = if reduced { age } else { ease_out(age) };
            let center = self.game.to_screen(b.x, b.y);
            let rad = b.radius * self.game.scale * (0.55 + t * 1.15);
            painter.circle_stroke(
                center,
                rad,
                Stroke::new(
                    (3.2 * (1.0 - t)).max(0.5),
                    Color32::from_rgba_unmultiplied(
                        b.color[0],
                        b.color[1],
                        b.color[2],
                        ((1.0 - t) * 230.0) as u8,
                    ),
                ),
            );
        }

        if !reduced {
            for p in &self.game.particles {
                let age = ((now - p.born) / p.life).clamp(0.0, 1.0) as f32;
                let x = p.x + p.vx * age * (p.life as f32 / 1000.0);
                let y = p.y + p.vy * age * (p.life as f32 / 1000.0) + age * age * 40.0;
                let center = self.game.to_screen(x, y);
                painter.circle_filled(
                    center,
                    p.size * (1.0 - age * 0.5) * self.game.scale.max(0.5),
                    Color32::from_rgba_unmultiplied(
                        p.color[0],
                        p.color[1],
                        p.color[2],
                        ((1.0 - age) * 255.0) as u8,
                    ),
                );
            }
        }

        for p in &self.game.popups {
            let age = ((now - p.born) / p.life).clamp(0.0, 1.0) as f32;
            let rise = if reduced {
                age * 14.0
            } else {
                ease_out(age) * 28.0
            };
            let pop = if age < 0.12 {
                1.0 + (1.0 - age / 0.12) * 0.35
            } else {
                1.0
            };
            let alpha = if age < 0.65 {
                255
            } else {
                ((1.0 - (age - 0.65) / 0.35) * 255.0) as u8
            };
            let pos = self.game.to_screen(p.x, p.y - rise);
            painter.text(
                pos,
                egui::Align2::CENTER_CENTER,
                &p.text,
                egui::FontId::proportional(24.0 * p.scale * pop * self.game.scale.max(0.85)),
                Color32::from_rgba_unmultiplied(p.color[0], p.color[1], p.color[2], alpha),
            );
        }

        let show_cursor = self.game.cursor_in_field
            || self.game.save.upgrades.autopilot > 0
            || self.game.save.auto_enabled;
        if show_cursor {
            if !reduced {
                for &(x, y, t) in &self.game.cursor_trail {
                    let age = now - t;
                    if age > 180.0 {
                        continue;
                    }
                    let life = 1.0 - (age / 180.0) as f32;
                    let size = (18.0 + life * 16.0) * self.game.scale / 1.5;
                    let pos = self.game.to_screen(x, y);
                    if let Some(tex) = skin.and_then(|s| s.cursor_trail.as_ref()) {
                        let rect = Rect::from_center_size(pos, Vec2::splat(size));
                        painter.image(
                            tex.id(),
                            rect,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::from_rgba_unmultiplied(
                                255,
                                255,
                                255,
                                (40.0 + life * 100.0) as u8,
                            ),
                        );
                    } else {
                        painter.circle_filled(
                            pos,
                            size * 0.28,
                            Color32::from_rgba_unmultiplied(
                                250,
                                204,
                                21,
                                (40.0 + life * 90.0) as u8,
                            ),
                        );
                    }
                }
            }
            let pos = self.game.to_screen(self.game.cursor_x, self.game.cursor_y);
            let pressed = self.game.key_pressed;
            let auto_tint = if self.game.save.auto_enabled {
                Color32::from_rgb(52, 211, 153)
            } else {
                Color32::WHITE
            };
            if let Some(tex) = skin.and_then(|s| s.cursor.as_ref()) {
                let s = if pressed { 48.0 } else { 58.0 };
                let rect = Rect::from_center_size(pos, Vec2::splat(s));
                painter.image(
                    tex.id(),
                    rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    auto_tint,
                );
            } else {
                let color = if self.game.save.auto_enabled {
                    Color32::from_rgb(52, 211, 153)
                } else {
                    Color32::from_rgb(250, 204, 21)
                };
                let rad = if pressed { 10.0 } else { 14.0 };
                painter.circle_stroke(pos, rad, Stroke::new(2.0_f32, color));
                painter.circle_filled(pos, 3.0, Color32::from_rgb(253, 230, 138));
            }
        }

        let _ = play;
    }

    fn draw_circle_layers(
        &self,
        painter: &egui::Painter,
        skin: Option<&SkinTextures>,
        center: Pos2,
        r: f32,
        combo: [u8; 4],
        alpha: u8,
    ) {
        let tint = Color32::from_rgba_unmultiplied(combo[0], combo[1], combo[2], alpha);
        let white = Color32::from_rgba_unmultiplied(255, 255, 255, alpha);

        if let Some(tex) = skin.and_then(|s| s.hitcircle.as_ref()) {
            let rect = Rect::from_center_size(center, Vec2::splat(r * 2.05));
            painter.image(
                tex.id(),
                rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                tint,
            );
        } else {
            painter.circle_filled(
                center,
                r,
                Color32::from_rgba_unmultiplied(
                    combo[0],
                    combo[1],
                    combo[2],
                    ((alpha as f32) * 0.86) as u8,
                ),
            );
            painter.circle_stroke(
                center,
                r * 0.92,
                Stroke::new(
                    2.0_f32,
                    Color32::from_rgba_unmultiplied(255, 255, 255, alpha / 5),
                ),
            );
        }

        if let Some(tex) = skin.and_then(|s| s.hitcircle_overlay.as_ref()) {
            let rect = Rect::from_center_size(center, Vec2::splat(r * 2.2));
            painter.image(
                tex.id(),
                rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                white,
            );
        } else {
            painter.circle_stroke(
                center,
                r * 0.98,
                Stroke::new(
                    (r * 0.08).max(2.0),
                    Color32::from_rgba_unmultiplied(226, 232, 240, alpha),
                ),
            );
        }
    }
}

fn upgrade_effect_blurb(id: UpgradeId, level: u32) -> String {
    if let Some(def) = upgrade_def(id) {
        let total = def.effect_per_level * level as f64;
        return format!(
            "+{:.2}/lv · now {:.2}",
            def.effect_per_level, total
        );
    }
    if let Some(def) = auto_upgrade_def(id) {
        let total = def.effect_per_level * level as f64;
        return format!(
            "+{:.2}/lv · now {:.2}",
            def.effect_per_level, total
        );
    }
    format!("Lv {level}")
}

fn load_background_texture(ctx: &egui::Context, path: &std::path::Path) -> Option<TextureHandle> {
    let img = image::open(path).ok()?.into_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    if size[0] == 0 || size[1] == 0 {
        return None;
    }
    let color = ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    Some(ctx.load_texture("map_bg", color, TextureOptions::LINEAR))
}

fn format_length(ms: f64) -> String {
    let secs = (ms / 1000.0).max(0.0) as u32;
    let m = secs / 60;
    let s = secs % 60;
    format!("{m}:{s:02}")
}

fn format_score_digits(pp: f64) -> String {
    let n = pp.floor().max(0.0) as u64;
    format!("{n:08}")
}

fn grade_color(g: Grade) -> Color32 {
    match g {
        Grade::Ss => Color32::from_rgb(250, 204, 21),
        Grade::S => Color32::from_rgb(250, 204, 21),
        Grade::A => Color32::from_rgb(52, 211, 153),
        Grade::B => Color32::from_rgb(125, 211, 252),
        Grade::C => Color32::from_rgb(251, 146, 60),
        Grade::D => Color32::from_rgb(251, 113, 133),
    }
}

fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

use eframe::egui;
use egui::{Color32, ColorImage, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, Vec2};

use crate::audio::AudioEngine;
use crate::beatmap::mirror::{download_set_to_cache, search_mirror, MirrorConfig, MirrorSearchHit};
use crate::beatmap::parse::Beatmap;
use crate::beatmap::{BeatmapEntry, MapLibrary};
use crate::game::balance::{
    approach_rate, current_bpm, visual_radius_osu, APPROACH_START_SCALE, PLAYFIELD_H, PLAYFIELD_W,
};
use crate::game::engine::{format_num, Game, PlayMode, COMBO_COLORS};
use crate::game::types::{Grade, MapResults};
use crate::music::MusicPlayer;
use crate::skin::{load_skin, SkinTextures};

#[derive(Clone, Debug)]
enum Screen {
    SongSelect,
    Playing,
    Results(MapResults),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SideTab {
    Upgrades,
    Auto,
    Collection,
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
    side_tab: SideTab,
    show_side: bool,
    show_settings: bool,
    last_time: f64,
    started: bool,
    bg_texture: Option<TextureHandle>,
    retry_map: Option<Beatmap>,
    status: String,
    show_relax_hint: bool,
    show_auto_hint: bool,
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
            screen: Screen::SongSelect,
            side_tab: SideTab::Upgrades,
            show_side: true,
            show_settings: false,
            last_time: 0.0,
            started: false,
            bg_texture: None,
            retry_map: None,
            status: String::new(),
            show_relax_hint: false,
            show_auto_hint,
        }
    }
}

impl eframe::App for OsuIdleApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.skin.is_none() {
            self.skin = Some(load_skin(ctx));
        }

        let wall_now = ctx.input(|i| i.time) * 1000.0;
        let now = match self.screen {
            Screen::Playing if self.game.mode == PlayMode::Map => self.music.position_ms(),
            _ => wall_now,
        };

        if !self.started {
            self.game.start_sequencer(wall_now);
            self.last_time = now;
            self.started = true;
        }

        if matches!(self.screen, Screen::Playing) {
            let dt = (now - self.last_time).clamp(0.0, 100.0);
            self.last_time = now;
            self.game.update(dt, now);

            if let Some(j) = self.game.take_hit_sound() {
                self.audio.play(j);
            }

            if let Some(results) = self.game.take_results() {
                self.music.stop();
                self.bg_texture = None;
                self.screen = Screen::Results(results);
            }
        } else {
            self.last_time = now;
        }

        ctx.request_repaint();

        self.draw_top_chrome(ctx, now);

        match self.screen.clone() {
            Screen::SongSelect => self.draw_song_select(ctx),
            Screen::Playing => {
                if self.show_side {
                    self.draw_side_panel(ctx, now);
                }
                self.draw_playing(ctx, now);
            }
            Screen::Results(results) => self.draw_results(ctx, &results, now),
        }

        if self.show_settings {
            self.draw_settings(ctx);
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
                    if ui.button("Nice").clicked() {
                        self.game.clear_offline();
                    }
                });
        }

        if self.show_relax_hint {
            egui::Window::new("Relax")
                .collapsible(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, -40.0])
                .show(ctx, |ui| {
                    ui.label("Relax is on — aim with the cursor; taps are automatic.");
                    ui.label(
                        RichText::new("PP is reduced while Relax is active.")
                            .small()
                            .color(Color32::from_rgb(148, 163, 184)),
                    );
                    if ui.button("Got it").clicked() {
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
    fn draw_top_chrome(&mut self, ctx: &egui::Context, now: f64) {
        egui::TopBottomPanel::top("idle_chrome")
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(12, 16, 28))
                    .inner_margin(10.0),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("osu! Idle")
                            .strong()
                            .size(22.0)
                            .color(Color32::from_rgb(125, 211, 252)),
                    );
                    ui.separator();
                    ui.label(
                        RichText::new(format!("{} PP", format_num(self.game.save.pp)))
                            .size(16.0)
                            .color(Color32::from_rgb(250, 204, 21)),
                    );
                    ui.label(
                        RichText::new(format!("{}/s", format_num(self.game.displayed_pps())))
                            .size(13.0)
                            .color(Color32::from_rgb(148, 163, 184)),
                    );
                    ui.separator();

                    match &self.screen {
                        Screen::Playing => {
                            if self.game.mode == PlayMode::Map {
                                if let Some(session) = &self.game.map_session {
                                    ui.label(
                                        RichText::new(format!(
                                            "{} [{}]  ·  {:.2}★  ·  CS {:.1} AR {:.1} OD {:.1}",
                                            session.map.display_title(),
                                            session.map.version,
                                            session.map.star_rating,
                                            self.game.map_cs(),
                                            self.game.map_ar(),
                                            self.game.map_od(),
                                        ))
                                        .size(13.0)
                                        .color(Color32::from_rgb(148, 163, 184)),
                                    );
                                }
                            } else {
                                ui.label(
                                    RichText::new(format!(
                                        "Endless  ·  Rank {}  ·  AR {:.2}  ·  {} BPM",
                                        self.game.save.prestige_rank.as_str(),
                                        approach_rate(self.game.save.upgrades.approach_rate),
                                        current_bpm(self.game.save.upgrades.tempo) as i32
                                    ))
                                    .size(13.0)
                                    .color(Color32::from_rgb(148, 163, 184)),
                                );
                            }
                        }
                        Screen::SongSelect => {
                            ui.label(
                                RichText::new(format!(
                                    "Song Select  ·  Rank {}  ·  collection ×{:.2}",
                                    self.game.save.prestige_rank.as_str(),
                                    self.game.collection_mult()
                                ))
                                .size(13.0)
                                .color(Color32::from_rgb(148, 163, 184)),
                            );
                        }
                        Screen::Results(_) => {
                            ui.label(
                                RichText::new("Results")
                                    .size(13.0)
                                    .color(Color32::from_rgb(148, 163, 184)),
                            );
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Settings").clicked() {
                            self.show_settings = !self.show_settings;
                        }

                        if matches!(self.screen, Screen::Playing) {
                            if ui.button("Panel").clicked() {
                                self.show_side = !self.show_side;
                            }

                            if self.game.save.auto_enabled {
                                ui.label(
                                    RichText::new("AUTO")
                                        .strong()
                                        .size(13.0)
                                        .color(Color32::from_rgb(52, 211, 153)),
                                );
                            }

                            let relax_label = if self.game.relax_enabled {
                                "Relax: ON"
                            } else {
                                "Relax: OFF"
                            };
                            if ui
                                .add(
                                    egui::Button::new(relax_label).fill(if self.game.relax_enabled {
                                        Color32::from_rgb(30, 64, 90)
                                    } else {
                                        Color32::from_rgb(30, 36, 52)
                                    }),
                                )
                                .clicked()
                            {
                                let first = !self.game.save.seen_hints.relax;
                                self.game.toggle_relax();
                                if first && self.game.relax_enabled {
                                    self.show_relax_hint = true;
                                }
                            }

                            if ui.button("Songs").clicked() {
                                self.return_to_song_select(now);
                            }
                        }
                    });
                });
            });
    }

    fn draw_settings(&mut self, ctx: &egui::Context) {
        egui::Window::new("Settings")
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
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
                ui.label("Keys: Z / X (or click) to hit");
                ui.label(format!(
                    "CS radius: {:.2} osu!px  ·  scale {:.2}",
                    if self.game.mode == PlayMode::Map {
                        self.game.visual_radius_osu_current()
                    } else {
                        visual_radius_osu()
                    },
                    self.game.scale
                ));
            });
    }

    fn draw_song_select(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(Color32::from_rgb(8, 10, 18)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.heading(
                        RichText::new("Song Select")
                            .color(Color32::from_rgb(125, 211, 252)),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Play Endless (practice)").clicked() {
                            self.start_endless(ctx.input(|i| i.time) * 1000.0);
                        }
                        if ui.button("Refresh").clicked() {
                            self.library.rescan();
                            self.status = self.library.status.clone();
                        }
                        if ui.button("Link Songs folder").clicked() {
                            if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                                match self.library.set_songs_folder(&folder) {
                                    Ok(()) => self.status = self.library.status.clone(),
                                    Err(e) => self.status = format!("Songs link failed: {e}"),
                                }
                            }
                        }
                        if ui.button("Import .osz").clicked() {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter("osu beatmap", &["osz"])
                                .pick_file()
                            {
                                match self.library.import_osz_file(&path) {
                                    Ok(n) => {
                                        self.status = format!("Imported {n} difficulties");
                                    }
                                    Err(e) => self.status = format!("Import failed: {e}"),
                                }
                            }
                        }
                    });
                });

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label("Filter");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.library.filter)
                            .desired_width(280.0)
                            .hint_text("artist, title, mapper, stars…"),
                    );
                });

                let status = if self.status.is_empty() {
                    self.library.status.clone()
                } else {
                    self.status.clone()
                };
                ui.label(
                    RichText::new(status)
                        .small()
                        .color(Color32::from_rgb(148, 163, 184)),
                );
                ui.add_space(8.0);

                let avail = ui.available_height();
                ui.horizontal(|ui| {
                    ui.set_min_height(avail);

                    ui.vertical(|ui| {
                        ui.set_width(ui.available_width() * 0.58);
                        ui.label(RichText::new("Library").strong().size(16.0));
                        egui::ScrollArea::vertical()
                            .id_salt("library_scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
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

                                if rows.is_empty() {
                                    ui.label(
                                        RichText::new(
                                            "No maps yet — import a .osz, link your Songs folder, or download from the mirror.",
                                        )
                                        .color(Color32::from_rgb(100, 116, 139)),
                                    );
                                }

                                for (idx, entry) in &rows {
                                    let selected = self.selected_local == Some(*idx);
                                    let key = entry.map.key();
                                    let gate =
                                        self.game.map_gate_info(&key, entry.map.star_rating);
                                    let len = format_length(entry.map.length_ms);

                                    let fill = if selected {
                                        Color32::from_rgb(24, 40, 64)
                                    } else {
                                        Color32::from_rgb(16, 22, 36)
                                    };

                                    egui::Frame::new()
                                        .fill(fill)
                                        .stroke(Stroke::new(
                                            1.0_f32,
                                            if selected {
                                                Color32::from_rgb(56, 189, 248)
                                            } else {
                                                Color32::from_rgb(36, 48, 72)
                                            },
                                        ))
                                        .inner_margin(8.0)
                                        .corner_radius(6.0)
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.vertical(|ui| {
                                                    ui.label(
                                                        RichText::new(format!(
                                                            "{} — {}",
                                                            entry.map.display_artist(),
                                                            entry.map.display_title()
                                                        ))
                                                        .strong()
                                                        .color(Color32::from_rgb(226, 232, 240)),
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
                                                        .color(Color32::from_rgb(148, 163, 184)),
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
                                                        if gate.unlocked {
                                                            if ui.button("Play").clicked() {
                                                                self.play_map(
                                                                    ctx,
                                                                    entry.map.clone(),
                                                                );
                                                            }
                                                        } else if ui
                                                            .add_enabled(
                                                                self.game.save.pp >= gate.unlock_cost,
                                                                egui::Button::new(format!(
                                                                    "Unlock {} PP",
                                                                    format_num(gate.unlock_cost)
                                                                )),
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
                                                                    "Not enough PP to unlock".into();
                                                            }
                                                        }
                                                        if ui
                                                            .selectable_label(selected, "Select")
                                                            .clicked()
                                                        {
                                                            self.selected_local = Some(*idx);
                                                        }
                                                    },
                                                );
                                            });
                                        });
                                    ui.add_space(4.0);
                                }
                            });
                    });

                    ui.separator();

                    ui.vertical(|ui| {
                        ui.label(RichText::new("Online mirror").strong().size(16.0));
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.mirror_query)
                                    .desired_width(180.0)
                                    .hint_text("search query"),
                            );
                            if ui.button("Search mirror").clicked() {
                                match search_mirror(&self.mirror_cfg, &self.mirror_query, 20) {
                                    Ok(hits) => {
                                        self.status =
                                            format!("Mirror returned {} sets", hits.len());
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
                                    egui::Frame::new()
                                        .fill(if selected {
                                            Color32::from_rgb(24, 40, 64)
                                        } else {
                                            Color32::from_rgb(16, 22, 36)
                                        })
                                        .inner_margin(8.0)
                                        .corner_radius(6.0)
                                        .show(ui, |ui| {
                                            ui.label(
                                                RichText::new(format!(
                                                    "{} — {}",
                                                    hit.artist, hit.title
                                                ))
                                                .strong(),
                                            );
                                            ui.label(
                                                RichText::new(format!(
                                                    "mapped by {}  ·  set {}",
                                                    hit.creator, hit.set_id
                                                ))
                                                .small()
                                                .color(Color32::from_rgb(148, 163, 184)),
                                            );
                                            ui.label(
                                                RichText::new(&diff_summary)
                                                    .small()
                                                    .color(Color32::from_rgb(100, 116, 139)),
                                            );
                                            ui.horizontal(|ui| {
                                                if ui.button("Select").clicked() {
                                                    self.selected_mirror = Some(i);
                                                }
                                                if ui.button("Download set").clicked() {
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
                                                            self.status =
                                                                format!("Download failed: {e}");
                                                        }
                                                    }
                                                }
                                            });
                                        });
                                    ui.add_space(4.0);
                                }
                            });
                    });
                });
            });
    }

    fn draw_side_panel(&mut self, ctx: &egui::Context, now: f64) {
        egui::SidePanel::right("side_panel")
            .default_width(310.0)
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(18, 24, 38, 240))
                    .inner_margin(12.0),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    for (tab, label) in [
                        (SideTab::Upgrades, "Upgrades"),
                        (SideTab::Auto, "Auto"),
                        (SideTab::Collection, "Collection"),
                    ] {
                        let selected = self.side_tab == tab;
                        if ui.selectable_label(selected, label).clicked() {
                            self.side_tab = tab;
                        }
                    }
                });
                ui.separator();

                match self.side_tab {
                    SideTab::Upgrades => self.draw_upgrades_tab(ui, now),
                    SideTab::Auto => self.draw_auto_tab(ui),
                    SideTab::Collection => self.draw_collection_tab(ui),
                }
            });
    }

    fn draw_upgrades_tab(&mut self, ui: &mut egui::Ui, now: f64) {
        ui.heading("Upgrades");
        ui.add_space(6.0);
        egui::ScrollArea::vertical()
            .id_salt("upgrades_scroll")
            .show(ui, |ui| {
                for row in self.game.upgrade_rows() {
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new(row.name).strong());
                                ui.label(
                                    RichText::new(row.description)
                                        .small()
                                        .color(Color32::GRAY),
                                );
                                ui.label(format!("Lv {}", row.level));
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let label = if row.maxed {
                                        "MAX".into()
                                    } else {
                                        format!("{} PP", format_num(row.cost))
                                    };
                                    let enabled = row.affordable && !row.maxed;
                                    if ui
                                        .add_enabled(enabled, egui::Button::new(label))
                                        .clicked()
                                    {
                                        self.game.try_buy(row.id);
                                    }
                                },
                            );
                        });
                    });
                    ui.add_space(4.0);
                }

                ui.separator();
                let info = self.game.prestige_info();
                ui.heading("Rank Up");
                ui.label(format!(
                    "Current {} (×{:.2})",
                    info.rank.as_str(),
                    info.mult
                ));
                if let Some(next) = info.next {
                    ui.label(format!(
                        "Next {} (×{:.2}) — need {} lifetime PP",
                        next.as_str(),
                        info.next_mult.unwrap_or(1.0),
                        format_num(info.cost)
                    ));
                    ui.label(format!("Lifetime: {}", format_num(info.total_pp)));
                    if ui
                        .add_enabled(info.ready, egui::Button::new("Rank Up (prestige)"))
                        .clicked()
                    {
                        self.game.try_prestige();
                        self.music.stop();
                        self.bg_texture = None;
                        self.retry_map = None;
                        self.game.start_sequencer(now);
                        self.screen = Screen::Playing;
                    }
                } else {
                    ui.label("Max rank reached.");
                }
            });
    }

    fn draw_auto_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading("Auto");
        ui.add_space(4.0);

        if self.show_auto_hint || !self.game.save.seen_hints.auto {
            egui::Frame::new()
                .fill(Color32::from_rgb(20, 32, 48))
                .inner_margin(8.0)
                .corner_radius(6.0)
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(
                            "Auto plays maps for you (weaker than a good human). Upgrade accuracy, reliability, aim, star cap, and playlist slots.",
                        )
                        .small()
                        .color(Color32::from_rgb(186, 198, 220)),
                    );
                    if ui.small_button("Dismiss tip").clicked() {
                        self.show_auto_hint = false;
                        if !self.game.save.seen_hints.auto {
                            self.game.save.seen_hints.auto = true;
                            self.game.persist();
                        }
                    }
                });
            ui.add_space(6.0);
        }

        let mut auto_on = self.game.save.auto_enabled;
        if ui.checkbox(&mut auto_on, "Enable Auto").changed() {
            self.game.set_auto_enabled(auto_on);
            if auto_on {
                self.show_auto_hint = false;
            }
        }

        let live = &self.game.auto_live;
        ui.label(
            RichText::new(format!(
                "Live  ·  acc {:.1}%  ·  miss {:.1}%  ·  {:.1} PP/s",
                live.accuracy(),
                live.miss_rate(),
                live.pps()
            ))
            .small()
            .color(Color32::from_rgb(52, 211, 153)),
        );
        ui.label(
            RichText::new(format!(
                "Star cap {:.2}★  ·  playlist slots {}",
                self.game.auto_cap(),
                self.game.playlist_slots()
            ))
            .small()
            .color(Color32::from_rgb(148, 163, 184)),
        );
        ui.label(
            RichText::new(format!(
                "Playlist: {} / {} maps queued (add from Song Select later)",
                self.game.save.auto_playlist.len(),
                self.game.playlist_slots()
            ))
            .small()
            .color(Color32::from_rgb(100, 116, 139)),
        );

        ui.separator();
        ui.label(RichText::new("Auto upgrades").strong());
        egui::ScrollArea::vertical()
            .id_salt("auto_upgrades_scroll")
            .show(ui, |ui| {
                for row in self.game.auto_upgrade_rows() {
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new(row.name).strong());
                                ui.label(
                                    RichText::new(row.description)
                                        .small()
                                        .color(Color32::GRAY),
                                );
                                ui.label(format!("Lv {}", row.level));
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let label = if row.maxed {
                                        "MAX".into()
                                    } else {
                                        format!("{} PP", format_num(row.cost))
                                    };
                                    let enabled = row.affordable && !row.maxed;
                                    if ui
                                        .add_enabled(enabled, egui::Button::new(label))
                                        .clicked()
                                    {
                                        self.game.try_buy_auto(row.id);
                                    }
                                },
                            );
                        });
                    });
                    ui.add_space(4.0);
                }
            });
    }

    fn draw_collection_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading("Collection");
        ui.label(
            RichText::new(format!(
                "Collection multiplier ×{:.2}",
                self.game.collection_mult()
            ))
            .color(Color32::from_rgb(250, 204, 21)),
        );
        ui.label(
            RichText::new("Clears and grades persist across prestige.")
                .small()
                .color(Color32::from_rgb(148, 163, 184)),
        );
        ui.separator();

        egui::ScrollArea::vertical()
            .id_salt("collection_scroll")
            .show(ui, |ui| {
                let mut records: Vec<_> = self.game.save.map_records.iter().collect();
                records.sort_by(|a, b| a.0.cmp(b.0));
                if records.is_empty() {
                    ui.label(
                        RichText::new("No clears yet — finish a map to grow your collection.")
                            .color(Color32::from_rgb(100, 116, 139)),
                    );
                }
                for (key, rec) in records {
                    ui.group(|ui| {
                        ui.label(RichText::new(key.as_str()).strong());
                        ui.label(format!(
                            "Best {}  ·  {:.2}%  ·  {}x  ·  {} clears  ·  {} PP",
                            rec.best_grade.as_str(),
                            rec.best_acc,
                            rec.best_combo,
                            rec.clears,
                            format_num(rec.total_pp_from_map)
                        ));
                    });
                    ui.add_space(4.0);
                }
            });
    }

    fn draw_playing(&mut self, ctx: &egui::Context, now: f64) {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(Color32::from_rgb(8, 10, 18)))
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

                painter.rect_filled(play, 8.0, Color32::from_rgb(16, 22, 36));
                painter.rect_stroke(
                    play,
                    8.0,
                    Stroke::new(1.5_f32, Color32::from_rgb(45, 55, 80)),
                    StrokeKind::Inside,
                );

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

                self.draw_playfield(&painter, play, now);
            });
    }

    fn draw_results(&mut self, ctx: &egui::Context, results: &MapResults, now: f64) {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(Color32::from_rgb(8, 10, 18)))
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(48.0);
                    ui.label(
                        RichText::new(results.grade.as_str())
                            .size(72.0)
                            .strong()
                            .color(grade_color(results.grade)),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(format!("{} [{}]", results.title, results.version))
                            .size(22.0)
                            .color(Color32::from_rgb(226, 232, 240)),
                    );
                    ui.label(
                        RichText::new(format!("{:.2}★", results.stars))
                            .size(14.0)
                            .color(Color32::from_rgb(148, 163, 184)),
                    );
                    ui.add_space(18.0);

                    egui::Frame::new()
                        .fill(Color32::from_rgb(16, 22, 36))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(45, 55, 80)))
                        .inner_margin(18.0)
                        .corner_radius(10.0)
                        .show(ui, |ui| {
                            ui.set_min_width(360.0);
                            ui.label(format!("Accuracy  {:.2}%", results.accuracy));
                            ui.label(format!("Max combo  {}x", results.max_combo));
                            ui.add_space(6.0);
                            ui.label(format!(
                                "300  {}   ·   100  {}   ·   50  {}   ·   miss  {}",
                                results.hits300, results.hits100, results.hits50, results.misses
                            ));
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(format!(
                                    "+{} PP",
                                    format_num(results.pp_earned)
                                ))
                                .size(20.0)
                                .color(Color32::from_rgb(250, 204, 21)),
                            );
                            if results.was_first_clear {
                                ui.label(
                                    RichText::new(format!(
                                        "First clear +{}",
                                        format_num(results.first_clear_bonus)
                                    ))
                                    .color(Color32::from_rgb(52, 211, 153)),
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

                    ui.add_space(22.0);
                    ui.horizontal(|ui| {
                        if ui.button("Song Select").clicked() {
                            self.return_to_song_select(now);
                        }
                        if ui
                            .add_enabled(self.retry_map.is_some(), egui::Button::new("Retry"))
                            .clicked()
                        {
                            if let Some(map) = self.retry_map.clone() {
                                self.play_map(ctx, map);
                            }
                        }
                        if ui.button("Endless").clicked() {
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
        match self.music.play_file(&map.audio_path()) {
            Ok(()) => {}
            Err(e) => {
                self.status = format!("Audio: {e}");
            }
        }
        self.music
            .set_volume(self.game.save.settings.music_volume);
        self.retry_map = Some(map.clone());
        self.game.start_map(map);
        self.last_time = self.music.position_ms();
        self.screen = Screen::Playing;
        self.show_side = true;
    }

    fn start_endless(&mut self, now: f64) {
        self.music.stop();
        self.bg_texture = None;
        self.retry_map = None;
        self.game.stop_map_to_endless(now);
        self.last_time = now;
        self.screen = Screen::Playing;
    }

    fn return_to_song_select(&mut self, now: f64) {
        self.music.stop();
        self.bg_texture = None;
        self.game.stop_map_to_endless(now);
        self.screen = Screen::SongSelect;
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

        self.draw_playfield_hud(painter, play);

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

    fn draw_playfield_hud(&self, painter: &egui::Painter, play: Rect) {
        let pad = 14.0 * self.game.scale.max(0.75);
        let score = if let Some(s) = &self.game.map_session {
            format_score_digits(s.map_pp)
        } else {
            format_score_digits(self.game.save.pp)
        };
        let acc = format!("{:.2}%", self.game.accuracy());
        let combo = if let Some(s) = &self.game.map_session {
            s.map_combo
        } else {
            self.game.save.combo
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
    }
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

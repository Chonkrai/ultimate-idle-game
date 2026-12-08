mod hub;
mod play;
mod playfield;
mod results;
mod util;

use eframe::egui;
use egui::{RichText, TextureHandle};

use crate::audio::AudioEngine;
use crate::beatmap::mirror::{MirrorConfig, MirrorSearchHit};
use crate::beatmap::parse::Beatmap;
use crate::beatmap::MapLibrary;
use crate::game::engine::{format_num, Game, PlayMode};
use crate::game::types::MapResults;
use crate::map_clock::MapClock;
use crate::music::MusicPlayer;
use crate::skin::{load_skin, SkinTextures};
use crate::ui::theme::{self, MUTED};
use crate::ui::widgets::primary_button;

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
                        RichText::new(
                            "PP is reduced while Relax is active (manual play stays best).",
                        )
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

mod hub;
mod keybinds;
mod play;
mod playfield;
mod results;
mod util;

use std::time::Instant;

use eframe::egui;
use egui::{RichText, TextureHandle, ViewportCommand};

use crate::audio::AudioEngine;
use crate::beatmap::mirror::{
    MirrorConfig, MirrorJobEvent, MirrorJobHandle, MirrorJobKind, MirrorSearchHit,
};
use crate::beatmap::parse::Beatmap;
use crate::beatmap::MapLibrary;
use crate::game::engine::{format_num, Game, PlayMode};
use crate::game::types::MapResults;
use crate::map_clock::MapClock;
use crate::music::MusicPlayer;
use crate::skin::{load_skin, SkinTextures};
use crate::ui::theme::{self, MUTED};
use crate::ui::widgets::primary_button;

use keybinds::BindAction;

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

/// Metronome offset calibration (Settings).
pub(crate) struct OffsetCalibrator {
    pub(crate) active: bool,
    /// Expected tick times in Instant.
    pub(crate) next_tick: Instant,
    pub(crate) interval_ms: u64,
    /// Signed errors (tap − tick) in ms.
    pub(crate) samples: Vec<f64>,
    pub(crate) last_tick_at: Instant,
}

impl Default for OffsetCalibrator {
    fn default() -> Self {
        Self {
            active: false,
            next_tick: Instant::now(),
            interval_ms: 500,
            samples: Vec::new(),
            last_tick_at: Instant::now(),
        }
    }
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
    /// Per-key edge tracking so holds never re-fire hits.
    key_z_down: bool,
    key_x_down: bool,
    offset_cal: OffsetCalibrator,
    /// Settings: which bind is waiting for a key press (`None` = idle).
    rebind_capture: Option<BindAction>,
    /// High-res anchor: Instant ↔ egui wall_ms.
    wall_anchor_instant: Instant,
    wall_anchor_ms: f64,
    /// Background mirror search/download (never blocks egui update).
    mirror_job: Option<MirrorJobHandle>,
    /// Live download progress for hub UI.
    mirror_download_progress: Option<(u64, Option<u64>)>,
    mirror_busy_label: String,
}

impl Default for OsuIdleApp {
    fn default() -> Self {
        let mut game = Game::new();
        keybinds::sanitize_settings(&mut game.save.settings);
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
            key_z_down: false,
            key_x_down: false,
            offset_cal: OffsetCalibrator::default(),
            rebind_capture: None,
            wall_anchor_instant: Instant::now(),
            wall_anchor_ms: 0.0,
            mirror_job: None,
            mirror_download_progress: None,
            mirror_busy_label: String::new(),
        }
    }
}

impl OsuIdleApp {
    fn sync_wall_anchor(&mut self, wall_ms: f64) {
        self.wall_anchor_instant = Instant::now();
        self.wall_anchor_ms = wall_ms;
    }

    /// Convert Instant to egui-equivalent wall ms using the frame anchor.
    fn instant_to_wall_ms(&self, t: Instant) -> f64 {
        let delta = t
            .saturating_duration_since(self.wall_anchor_instant)
            .as_secs_f64()
            * 1000.0;
        self.wall_anchor_ms + delta
    }

    fn gameplay_now(&mut self, wall_now: f64) -> f64 {
        let offset = self.game.audio_offset_ms();
        match self.screen {
            Screen::Playing if self.game.mode == PlayMode::Map => {
                if self.paused {
                    self.map_clock
                        .as_ref()
                        .map(|c| c.last_now_ms())
                        .unwrap_or(self.last_time)
                } else if let Some(clock) = self.map_clock.as_mut() {
                    clock.now_ms(wall_now, &self.music, offset)
                } else {
                    self.music.position_ms() - offset
                }
            }
            _ => wall_now,
        }
    }

    pub(crate) fn hit_key_primary(&self) -> egui::Key {
        keybinds::resolve_key(&self.game.save.settings, BindAction::HitPrimary)
    }

    pub(crate) fn hit_key_secondary(&self) -> egui::Key {
        keybinds::resolve_key(&self.game.save.settings, BindAction::HitSecondary)
    }

    pub(crate) fn pause_key(&self) -> egui::Key {
        keybinds::resolve_key(&self.game.save.settings, BindAction::Pause)
    }

    /// Immediate keydown / click hits using high-res Instant → map clock.
    fn poll_hit_input(&mut self, ctx: &egui::Context, wall_now: f64) {
        if self.paused || self.game.save.auto_enabled {
            return;
        }

        let hit_a = self.hit_key_primary();
        let hit_b = self.hit_key_secondary();
        let z_down = ctx.input(|i| i.key_down(hit_a));
        let x_down = ctx.input(|i| i.key_down(hit_b));
        let z_edge = z_down && !self.key_z_down;
        let x_edge = x_down && !self.key_x_down;
        self.key_z_down = z_down;
        self.key_x_down = x_down;

        let (click, pointer_pos) = ctx.input(|i| (i.pointer.primary_pressed(), i.pointer.latest_pos()));

        if !(z_edge || x_edge || click) {
            if !z_down && !x_down && !ctx.input(|i| i.pointer.primary_down()) {
                self.game.key_pressed = false;
            }
            return;
        }

        // Keep cursor synced on click so the hit uses the press position.
        if let Some(pos) = pointer_pos {
            let (ox, oy) = self.game.to_osu(pos);
            // Only update when roughly over the playfield (margin of error OK).
            if ox >= -32.0 && oy >= -32.0 && ox <= 512.0 + 32.0 && oy <= 384.0 + 32.0 {
                self.game.cursor_x = ox;
                self.game.cursor_y = oy;
                self.game.cursor_in_field = true;
            }
        }

        let press_instant = Instant::now();
        let press_wall = self.instant_to_wall_ms(press_instant);
        let offset = self.game.audio_offset_ms();
        let hit_now = if self.game.mode == PlayMode::Map {
            if let Some(clock) = self.map_clock.as_ref() {
                clock.wall_to_map_ms(press_wall, &self.music, offset)
            } else {
                self.gameplay_now_readonly(wall_now)
            }
        } else {
            press_wall
        };

        self.game.key_pressed = true;
        self.game.try_hit(hit_now);
        if let Some(j) = self.game.take_hit_sound() {
            self.audio.play(j);
        }
    }

    fn gameplay_now_readonly(&self, wall_now: f64) -> f64 {
        let offset = self.game.audio_offset_ms();
        if self.game.mode == PlayMode::Map {
            self.map_clock
                .as_ref()
                .map(|c| c.last_now_ms())
                .unwrap_or_else(|| self.music.position_ms() - offset)
        } else {
            wall_now
        }
    }

    fn poll_mirror_job(&mut self, ctx: &egui::Context) {
        let (events, finished) = {
            let Some(job) = self.mirror_job.as_ref() else {
                return;
            };
            let mut events = Vec::new();
            let mut finished = false;
            while let Ok(ev) = job.rx.try_recv() {
                let done = matches!(
                    ev,
                    MirrorJobEvent::SearchFinished(_) | MirrorJobEvent::DownloadFinished { .. }
                );
                events.push(ev);
                if done {
                    finished = true;
                    break;
                }
            }
            (events, finished)
        };
        for ev in events {
            match ev {
                MirrorJobEvent::SearchFinished(result) => {
                    match result {
                        Ok(hits) => {
                            self.status = format!("Mirror returned {} sets", hits.len());
                            self.mirror_hits = hits;
                            self.selected_mirror = None;
                        }
                        Err(e) if e == "cancelled" => {
                            self.status = "Mirror search cancelled".into();
                        }
                        Err(e) => {
                            self.status = format!("Mirror search error: {e}");
                            self.mirror_hits.clear();
                        }
                    }
                    self.mirror_busy_label.clear();
                }
                MirrorJobEvent::DownloadProgress {
                    received, total, ..
                } => {
                    self.mirror_download_progress = Some((received, total));
                    self.mirror_busy_label = match total {
                        Some(t) if t > 0 => {
                            format!(
                                "Downloading… {:.1} / {:.1} MB",
                                received as f64 / (1024.0 * 1024.0),
                                t as f64 / (1024.0 * 1024.0)
                            )
                        }
                        _ => format!(
                            "Downloading… {:.1} MB",
                            received as f64 / (1024.0 * 1024.0)
                        ),
                    };
                    self.status = self.mirror_busy_label.clone();
                }
                MirrorJobEvent::DownloadImporting { set_id } => {
                    self.mirror_busy_label = format!("Importing set {set_id}…");
                    self.status = self.mirror_busy_label.clone();
                }
                MirrorJobEvent::DownloadFinished { set_id, result } => {
                    self.mirror_download_progress = None;
                    self.mirror_busy_label.clear();
                    match result {
                        Ok(n) => {
                            self.library.rescan();
                            self.status = format!("Cached set {set_id} ({n} diffs)");
                        }
                        Err(e) if e == "cancelled" => {
                            self.status = format!("Download of set {set_id} cancelled");
                        }
                        Err(e) => {
                            self.status = format!("Download failed: {e}");
                        }
                    }
                }
            }
        }
        if finished {
            self.mirror_job = None;
        } else if self.mirror_job.is_some() {
            // Keep UI smooth while a job runs.
            ctx.request_repaint();
        }
    }

    pub(crate) fn mirror_job_busy(&self) -> bool {
        self.mirror_job.is_some()
    }

    pub(crate) fn cancel_mirror_job(&mut self) {
        if let Some(job) = self.mirror_job.take() {
            job.cancel();
            // Drain so the worker can finish without blocking forever on a full channel.
            while job.rx.try_recv().is_ok() {}
            self.mirror_download_progress = None;
            self.mirror_busy_label.clear();
            self.status = match job.kind {
                MirrorJobKind::Search => "Mirror search cancelled".into(),
                MirrorJobKind::Download => "Download cancelled".into(),
            };
        }
    }

    fn tick_offset_calibrator(&mut self, ctx: &egui::Context) {
        if !self.offset_cal.active {
            return;
        }
        let now = Instant::now();
        if now >= self.offset_cal.next_tick {
            self.audio.play_tick();
            self.offset_cal.last_tick_at = now;
            self.offset_cal.next_tick =
                now + std::time::Duration::from_millis(self.offset_cal.interval_ms);
        }

        let hit_a = self.hit_key_primary();
        let hit_b = self.hit_key_secondary();
        let tapped = ctx.input(|i| {
            i.key_pressed(hit_a) || i.key_pressed(hit_b) || i.pointer.primary_pressed()
        });
        if tapped {
            let err = now
                .saturating_duration_since(self.offset_cal.last_tick_at)
                .as_secs_f64()
                * 1000.0;
            // If we're closer to the upcoming tick, treat as early (negative).
            let to_next = self
                .offset_cal
                .next_tick
                .saturating_duration_since(now)
                .as_secs_f64()
                * 1000.0;
            let signed = if to_next < err {
                -to_next
            } else {
                err
            };
            self.offset_cal.samples.push(signed);
            if self.offset_cal.samples.len() >= 8 {
                let mean = self.offset_cal.samples.iter().sum::<f64>()
                    / self.offset_cal.samples.len() as f64;
                // Positive mean = taps late vs audio → increase offset so visuals lag audio less
                // relative to input (stable: offset shifts audio timeline).
                let suggested = mean.round() as i32;
                self.game.save.settings.audio_offset_ms = suggested.clamp(-250, 250);
                self.game.persist();
                self.status = format!(
                    "Calibration applied: {} ms (avg of {} taps)",
                    self.game.save.settings.audio_offset_ms,
                    self.offset_cal.samples.len()
                );
                self.offset_cal.active = false;
                self.offset_cal.samples.clear();
            }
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
        self.sync_wall_anchor(wall_now);
        self.game.window_focused = ctx.input(|i| i.focused);
        self.poll_mirror_job(ctx);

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
                                // wall_now may be stale if play_file blocked; re-sample.
                                let after = ctx.input(|i| i.time) * 1000.0;
                                clock.mark_audio_started(after);
                                self.last_time = 0.0;
                            }
                            Err(e) => {
                                self.status = format!("Audio: {e}");
                                let after = ctx.input(|i| i.time) * 1000.0;
                                clock.mark_audio_started(after);
                                self.last_time = 0.0;
                            }
                        }
                    }
                }
            }
        }

        let now = self.gameplay_now(wall_now);

        if !self.started {
            self.game.start_sequencer(wall_now);
            self.last_time = now;
            self.started = true;
        }

        if matches!(self.screen, Screen::Playing) {
            // Rebindable pause key; toggles again to resume (pause menu also offers Quit to Hub).
            let pause = self.pause_key();
            if ctx.input(|i| i.key_pressed(pause)) {
                self.set_paused(!self.paused, wall_now);
            }

            if !self.paused {
                // Hit input before simulation so presses aren't delayed a frame behind update.
                self.poll_hit_input(ctx, wall_now);

                let dt = (now - self.last_time).clamp(0.0, 250.0);
                self.last_time = now;
                self.game.update(dt, now);

                // Relax / auto / expire hitsounds.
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
                if self.game.mode != PlayMode::Map {
                    self.last_time = now;
                }
            }
        } else {
            self.last_time = now;
            self.paused = false;
            self.key_z_down = false;
            self.key_x_down = false;
            if !matches!(self.screen, Screen::Hub) || self.hub_tab != HubTab::Settings {
                self.rebind_capture = None;
            }
            self.tick_offset_calibrator(ctx);
        }

        // Hide OS cursor for the whole window while playing — only the skin cursor/trail shows.
        if matches!(self.screen, Screen::Playing) {
            ctx.send_viewport_cmd(ViewportCommand::CursorVisible(false));
        } else {
            ctx.send_viewport_cmd(ViewportCommand::CursorVisible(true));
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
                        .size(theme::FONT_CAPTION)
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

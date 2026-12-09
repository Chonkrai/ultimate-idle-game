use eframe::egui;
use egui::{Color32, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};

use crate::beatmap::parse::Beatmap;
use crate::game::balance::{approach_rate, current_bpm, PLAYFIELD_H, PLAYFIELD_W};
use crate::game::engine::PlayMode;
use crate::map_clock::MapClock;
use crate::ui::theme::{self, ACCENT, BG_DEEP, MUTED, TEXT};
use crate::ui::widgets::{danger_button, ghost_button, primary_button};

use super::keybinds;
use super::util::format_score_digits;
use super::{HubTab, OsuIdleApp, Screen};

impl OsuIdleApp {
    pub(crate) fn set_paused(&mut self, paused: bool, wall_now: f64) {
        if self.paused == paused {
            return;
        }
        self.paused = paused;
        if let Some(clock) = self.map_clock.as_mut() {
            clock.set_paused(paused, wall_now);
        }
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
            } else {
                self.last_time = wall_now;
            }
        }
    }

    pub(crate) fn draw_playing(&mut self, ctx: &egui::Context, now: f64) {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG_DEEP))
            .show(ctx, |ui| {
                let full = ui.available_rect_before_wrap();
                // Allocate first, then lay out from the painter's actual rect so origin/scale
                // match the clip space (avoids oversized sprites from mismatched coords).
                let (response, painter) = ui.allocate_painter(full.size(), Sense::click_and_drag());
                self.game.set_playfield_layout(response.rect);
                let pw = PLAYFIELD_W * self.game.scale;
                let ph = PLAYFIELD_H * self.game.scale;
                let play = Rect::from_min_size(
                    Pos2::new(self.game.origin.0, self.game.origin.1),
                    Vec2::new(pw, ph),
                );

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

                // Cursor keeps tracking while paused (menu open); hits stay gated in poll_hit_input.
                if let Some(pos) = ctx.input(|i| i.pointer.latest_pos()) {
                    let (ox, oy) = self.game.to_osu(pos);
                    self.game.cursor_x = ox;
                    self.game.cursor_y = oy;
                    self.game.cursor_in_field = play.contains(pos);
                }
                let _ = response;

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
                            let wall = ctx.input(|i| i.time) * 1000.0;
                            self.set_paused(!self.paused, wall);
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

        // osu!-style intro skip prompt (rebindable; default Space).
        if !self.paused && self.can_skip_intro(now) {
            let skip_label = keybinds::key_display(self.skip_key());
            egui::Area::new(egui::Id::new("skip_intro_hint"))
                .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -48.0])
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    theme::play_hud_frame().show(ui, |ui| {
                        ui.label(
                            RichText::new(format!("Press {skip_label} to skip"))
                                .strong()
                                .size(theme::FONT_BODY)
                                .color(TEXT),
                        );
                    });
                });
        }

        // Centered pause menu: Esc resumes; Quit returns to hub.
        if self.paused {
            egui::Area::new(egui::Id::new("pause_menu"))
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    theme::glass_frame().show(ui, |ui| {
                        ui.set_min_width(220.0);
                        ui.vertical_centered(|ui| {
                            ui.label(
                                RichText::new("Paused")
                                    .strong()
                                    .size(22.0)
                                    .color(Color32::from_rgb(251, 191, 36)),
                            );
                            ui.label(
                                RichText::new("Esc — resume")
                                    .small()
                                    .color(MUTED),
                            );
                            ui.add_space(10.0);
                            if primary_button(ui, "Resume").clicked() {
                                let wall = ctx.input(|i| i.time) * 1000.0;
                                self.set_paused(false, wall);
                            }
                            ui.add_space(6.0);
                            if danger_button(ui, "Quit to Hub").clicked() {
                                self.return_to_hub(now);
                            }
                        });
                    });
                });
        }
    }

    pub(crate) fn draw_play_hud_overlay(&self, painter: &egui::Painter, play: Rect, now: f64) {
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
            let total = s.playable_total().max(1);
            let done = s.judged_count().min(total);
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

        let scale = self.game.scale.max(0.8);
        painter.text(
            Pos2::new(play.max.x - pad, play.min.y + pad),
            egui::Align2::RIGHT_TOP,
            &score,
            egui::FontId::monospace(theme::FONT_HUD_SCORE * scale),
            Color32::from_rgb(245, 248, 255),
        );
        painter.text(
            Pos2::new(
                play.max.x - pad,
                play.min.y + pad + (theme::FONT_HUD_SCORE + 4.0) * scale,
            ),
            egui::Align2::RIGHT_TOP,
            &acc,
            egui::FontId::proportional(theme::FONT_HUD_ACC * scale),
            Color32::from_rgb(186, 198, 220),
        );

        if combo > 0 {
            painter.text(
                Pos2::new(play.min.x + pad, play.max.y - pad),
                egui::Align2::LEFT_BOTTOM,
                format!("{combo}x"),
                egui::FontId::proportional(theme::FONT_HUD_COMBO * scale),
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
            Pos2::new(
                play.max.x - pad,
                play.max.y - pad - (theme::FONT_HUD_META + 4.0) * scale,
            ),
            egui::Align2::RIGHT_BOTTOM,
            &progress_label,
            egui::FontId::proportional(theme::FONT_HUD_META * scale),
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
                egui::FontId::proportional(theme::FONT_HUD_META * scale),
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
                egui::FontId::proportional(theme::FONT_HUD_META * scale),
                MUTED,
            );
        }
    }

    pub(crate) fn play_map(&mut self, ctx: &egui::Context, map: Beatmap) {
        // Decode BG off the UI thread — avoids multi‑MB JPEG hitch on map start.
        self.bg_texture = None;
        self.bg_load_rx = None;
        if let Some(path) = map.background_path() {
            self.start_background_load(path);
        }
        // Stop any previous track; audio starts after AudioLeadIn via map_clock.
        self.music.stop();
        self.music
            .set_volume(self.game.save.settings.music_volume);

        let wall_now = ctx.input(|i| i.time) * 1000.0;
        // Always give a short prep window after Play (osu AudioLeadIn, with a floor).
        const MIN_LEAD_IN_MS: f64 = 1_500.0;
        let lead_in = map.audio_lead_in_ms.max(0.0).max(MIN_LEAD_IN_MS);
        self.map_clock = Some(MapClock::start(wall_now, lead_in));
        self.retry_map = Some(map.clone());
        self.game.start_map(map);
        // Timeline starts at -lead_in.
        self.last_time = -lead_in;
        self.paused = false;
        self.screen = Screen::Playing;

        // Lead-in 0 → start audio immediately on this frame path.
        if lead_in <= 0.0 {
            if let Some(map) = self.retry_map.as_ref() {
                match self.music.play_file(&map.audio_path()) {
                    Ok(()) => {
                        if let Some(c) = self.map_clock.as_mut() {
                            // Re-read wall after play_file (may have blocked on decode).
                            let after = ctx.input(|i| i.time) * 1000.0;
                            c.mark_audio_started(after);
                        }
                        self.last_time = 0.0;
                    }
                    Err(e) => {
                        self.status = format!("Audio: {e}");
                        if let Some(c) = self.map_clock.as_mut() {
                            let after = ctx.input(|i| i.time) * 1000.0;
                            c.mark_audio_started(after);
                        }
                        self.last_time = 0.0;
                    }
                }
            }
        }
    }

    pub(crate) fn start_endless(&mut self, now: f64) {
        self.music.stop();
        self.map_clock = None;
        self.bg_texture = None;
        self.bg_load_rx = None;
        self.retry_map = None;
        self.game.stop_map_to_endless(now);
        self.last_time = now;
        self.paused = false;
        self.screen = Screen::Playing;
    }

    pub(crate) fn return_to_hub(&mut self, now: f64) {
        self.music.stop();
        self.map_clock = None;
        self.bg_texture = None;
        self.bg_load_rx = None;
        self.game.stop_map_to_endless(now);
        self.paused = false;
        self.screen = Screen::Hub;
        self.hub_tab = HubTab::Songs;
        self.status = self.library.status.clone();
    }
}

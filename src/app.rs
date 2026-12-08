use eframe::egui;
use egui::{Color32, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};

use crate::audio::AudioEngine;
use crate::game::balance::{
    approach_ms, approach_rate, current_bpm, visual_radius_osu, PLAYFIELD_H, PLAYFIELD_W,
};
use crate::game::engine::{format_num, Game, COMBO_COLORS};
use crate::skin::{load_skin, SkinTextures};

pub struct OsuIdleApp {
    game: Game,
    audio: AudioEngine,
    skin: Option<SkinTextures>,
    show_upgrades: bool,
    show_settings: bool,
    last_time: f64,
    started: bool,
}

impl Default for OsuIdleApp {
    fn default() -> Self {
        let game = Game::new();
        let mut audio = AudioEngine::new();
        audio.set_volume(game.save.settings.master_volume);
        audio.enabled = game.save.settings.hitsounds;
        Self {
            game,
            audio,
            skin: None,
            show_upgrades: true,
            show_settings: false,
            last_time: 0.0,
            started: false,
        }
    }
}

impl eframe::App for OsuIdleApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.skin.is_none() {
            self.skin = Some(load_skin(ctx));
        }

        let now = ctx.input(|i| i.time) * 1000.0;
        if !self.started {
            self.game.start_sequencer(now);
            self.last_time = now;
            self.started = true;
        }
        let dt = (now - self.last_time).clamp(0.0, 100.0);
        self.last_time = now;
        self.game.update(dt, now);

        if let Some(j) = self.game.take_hit_sound() {
            self.audio.play(j);
        }

        // Continuous repaint for 60fps+ playfield
        ctx.request_repaint();

        egui::TopBottomPanel::top("hud")
            .frame(egui::Frame::new().fill(Color32::from_rgb(12, 16, 28)).inner_margin(10.0))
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
                            .size(18.0)
                            .color(Color32::from_rgb(250, 204, 21)),
                    );
                    ui.label(
                        RichText::new(format!("{}/s", format_num(self.game.displayed_pps())))
                            .size(14.0)
                            .color(Color32::from_rgb(148, 163, 184)),
                    );
                    ui.separator();
                    ui.label(format!(
                        "x{}  ·  Rank {}  ·  AR {:.2}  ·  {} BPM",
                        self.game.save.combo,
                        self.game.save.prestige_rank.as_str(),
                        approach_rate(self.game.save.upgrades.approach_rate),
                        current_bpm(self.game.save.upgrades.tempo) as i32
                    ));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Settings").clicked() {
                            self.show_settings = !self.show_settings;
                        }
                        if ui.button("Upgrades").clicked() {
                            self.show_upgrades = !self.show_upgrades;
                        }
                    });
                });
            });

        if self.show_upgrades {
            egui::SidePanel::right("upgrades")
                .default_width(300.0)
                .frame(
                    egui::Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(18, 24, 38, 240))
                        .inner_margin(12.0),
                )
                .show(ctx, |ui| {
                    ui.heading("Upgrades");
                    ui.add_space(6.0);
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
                            self.game.start_sequencer(now);
                        }
                    } else {
                        ui.label("Max rank reached.");
                    }
                });
        }

        if self.show_settings {
            egui::Window::new("Settings")
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    let mut vol = self.game.save.settings.master_volume;
                    if ui
                        .add(egui::Slider::new(&mut vol, 0.0..=1.0).text("Volume"))
                        .changed()
                    {
                        self.game.save.settings.master_volume = vol;
                        self.audio.set_volume(vol);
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
                        "CS4 radius: {:.2} osu!px  ·  scale {:.2}",
                        visual_radius_osu(),
                        self.game.scale
                    ));
                });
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

                // Playfield backdrop
                painter.rect_filled(play, 8.0, Color32::from_rgb(16, 22, 36));
                painter.rect_stroke(
                    play,
                    8.0,
                    Stroke::new(1.5_f32, Color32::from_rgb(45, 55, 80)),
                    StrokeKind::Inside,
                );

                // Pointer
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

                // Input: click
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

                // Keys Z/X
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

                self.draw_playfield(&painter, now);
            });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.game.persist();
    }
}

impl OsuIdleApp {
    fn draw_playfield(&self, painter: &egui::Painter, now: f64) {
        let skin = self.skin.as_ref();
        let r = self.game.visual_radius_screen();
        let ap = approach_ms(self.game.save.upgrades.approach_rate);
        let reduced = self.game.save.settings.reduced_motion;

        // Draw earlier notes first so later stack layers sit on top.
        let mut order: Vec<usize> = (0..self.game.circles.len()).collect();
        order.sort_by(|&a, &b| {
            let ca = &self.game.circles[a];
            let cb = &self.game.circles[b];
            // Higher stack_height = earlier note = drawn underneath
            ca.stack_height
                .cmp(&cb.stack_height)
                .reverse()
                .then(ca.hit_at.partial_cmp(&cb.hit_at).unwrap_or(std::cmp::Ordering::Equal))
        });

        for idx in order {
            let c = &self.game.circles[idx];
            if c.hit || c.missed {
                continue;
            }
            let center = self.game.to_screen(c.x, c.y);
            let approach_start = c.hit_at - ap;
            let progress = ((now - approach_start) / ap).clamp(0.0, 1.0) as f32;
            let approach_scale = 3.2 - progress * 2.2;

            if progress < 1.0 {
                let ar = r * approach_scale;
                if let Some(tex) = skin.and_then(|s| s.approach.as_ref()) {
                    let rect = Rect::from_center_size(center, Vec2::splat(ar * 2.0));
                    painter.image(
                        tex.id(),
                        rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::from_rgba_unmultiplied(255, 255, 255, (180.0 + progress * 60.0) as u8),
                    );
                } else {
                    painter.circle_stroke(
                        center,
                        ar,
                        Stroke::new(2.5_f32, Color32::from_rgb(120, 220, 255)),
                    );
                }
            }

            let combo = COMBO_COLORS[c.combo_color % COMBO_COLORS.len()];
            let fill = Color32::from_rgba_unmultiplied(combo[0], combo[1], combo[2], 220);

            if let Some(tex) = skin.and_then(|s| s.hitcircle.as_ref()) {
                let rect = Rect::from_center_size(center, Vec2::splat(r * 2.05));
                painter.image(
                    tex.id(),
                    rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            } else {
                painter.circle_filled(center, r, fill);
                painter.circle_stroke(
                    center,
                    r * 0.92,
                    Stroke::new(2.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 50)),
                );
            }

            if let Some(tex) = skin.and_then(|s| s.hitcircle_overlay.as_ref()) {
                let rect = Rect::from_center_size(center, Vec2::splat(r * 2.2));
                painter.image(
                    tex.id(),
                    rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            } else {
                painter.circle_stroke(
                    center,
                    r * 0.98,
                    Stroke::new((r * 0.08).max(2.0), Color32::from_rgb(226, 232, 240)),
                );
            }
        }

        // Bursts
        for b in &self.game.bursts {
            let age = ((now - b.born) / b.life).clamp(0.0, 1.0) as f32;
            let t = if reduced { age } else { ease_out(age) };
            let center = self.game.to_screen(b.x, b.y);
            let rad = b.radius * self.game.scale * (0.4 + t * 1.4);
            painter.circle_stroke(
                center,
                rad,
                Stroke::new(
                    3.0 * (1.0 - t),
                    Color32::from_rgba_unmultiplied(b.color[0], b.color[1], b.color[2], ((1.0 - t) * 255.0) as u8),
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
            let rise = if reduced { age * 18.0 } else { ease_out(age) * 36.0 };
            let alpha = if age < 0.7 {
                255
            } else {
                ((1.0 - (age - 0.7) / 0.3) * 255.0) as u8
            };
            let pos = self.game.to_screen(p.x, p.y - rise);
            painter.text(
                pos,
                egui::Align2::CENTER_CENTER,
                &p.text,
                egui::FontId::proportional(22.0 * p.scale),
                Color32::from_rgba_unmultiplied(p.color[0], p.color[1], p.color[2], alpha),
            );
        }

        // Cursor trail + cursor
        if self.game.cursor_in_field || self.game.save.upgrades.autopilot > 0 {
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
                            Color32::from_rgba_unmultiplied(255, 255, 255, (40.0 + life * 100.0) as u8),
                        );
                    } else {
                        painter.circle_filled(
                            pos,
                            size * 0.28,
                            Color32::from_rgba_unmultiplied(250, 204, 21, (40.0 + life * 90.0) as u8),
                        );
                    }
                }
            }
            let pos = self.game.to_screen(self.game.cursor_x, self.game.cursor_y);
            let pressed = self.game.key_pressed;
            if let Some(tex) = skin.and_then(|s| s.cursor.as_ref()) {
                let s = if pressed { 48.0 } else { 58.0 };
                let rect = Rect::from_center_size(pos, Vec2::splat(s));
                painter.image(
                    tex.id(),
                    rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            } else {
                let rad = if pressed { 10.0 } else { 14.0 };
                painter.circle_stroke(pos, rad, Stroke::new(2.0_f32, Color32::from_rgb(250, 204, 21)));
                painter.circle_filled(pos, 3.0, Color32::from_rgb(253, 230, 138));
            }
        }
    }
}

fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

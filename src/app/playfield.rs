use eframe::egui;
use egui::{Color32, Pos2, Rect, Stroke, Vec2};

use crate::game::balance::{
    cursor_diameter_screen, cursor_trail_diameter_screen, playfield_scale_from_size,
    APPROACH_START_SCALE,
};
use crate::skin::SkinTextures;

use super::util::{ease_out, format_u32_into};
use super::OsuIdleApp;

impl OsuIdleApp {
    pub(crate) fn combo_colour(&self, index: usize) -> [u8; 4] {
        self.skin
            .as_ref()
            .map(|s| s.combo_colour(index))
            .unwrap_or([56, 189, 248, 255])
    }

    pub(crate) fn draw_playfield(&mut self, painter: &egui::Painter, play: Rect, now: f64) {
        // Earliest objects first → later / higher combo numbers paint on top when overlapping.
        // Reuse scratch buffer to avoid allocating every frame under high AR / many actives.
        self.playfield_order.clear();
        self.playfield_order.extend(0..self.game.circles.len());
        self.playfield_order.sort_by(|&a, &b| {
            let ca = &self.game.circles[a];
            let cb = &self.game.circles[b];
            ca.hit_at
                .partial_cmp(&cb.hit_at)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(ca.stack_height.cmp(&cb.stack_height).reverse())
                .then(ca.id.cmp(&cb.id))
        });

        let skin = self.skin.as_ref();
        let r = self.game.visual_radius_screen();
        // Legacy skin sprites are authored at 128×128 for OBJECT_RADIUS=64.
        // Full texture (incl. 5px padding) maps to diameter = 2r in playfield space.
        let sprite_diam = r * 2.0;
        let ap = self.game.approach_preempt_ms();
        let reduced = self.game.save.settings.reduced_motion;
        let cursor_expand = skin.map(|s| s.config.cursor_expand).unwrap_or(true);
        let overlay_above_number = skin
            .map(|s| s.config.hitcircle_overlay_above_number)
            .unwrap_or(true);

        // Pass 1: approach circles (under hitcircles of later objects, still per-object tint).
        // Indexed loops so we don't hold a borrow of playfield_order across &self draws.
        let order_len = self.playfield_order.len();
        for oi in 0..order_len {
            let idx = self.playfield_order[oi];
            let c = &self.game.circles[idx];
            if c.hit || c.missed {
                continue;
            }
            let center = self.game.to_screen(c.x, c.y);
            let combo = self.combo_colour(c.combo_color);
            let approach_start = c.hit_at - ap;
            let progress = ((now - approach_start) / ap).clamp(0.0, 1.0) as f32;
            let approach_scale = APPROACH_START_SCALE + (1.0 - APPROACH_START_SCALE) * progress;
            let fade_in = self.game.fade_in_ms().max(1.0);
            let since_appear = (now - approach_start).max(0.0);
            let fade_alpha = ((since_appear / fade_in).clamp(0.0, 1.0) * 255.0) as u8;

            if progress < 1.0 && since_appear >= 0.0 {
                let ar = r * approach_scale;
                let tint = Color32::from_rgba_unmultiplied(
                    combo[0],
                    combo[1],
                    combo[2],
                    fade_alpha,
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
        }

        // Pass 2: hitcircle body / overlay / combo number (later objects on top).
        for oi in 0..order_len {
            let idx = self.playfield_order[oi];
            let (center, combo, hit, missed, hit_at, expire_at, combo_number) = {
                let c = &self.game.circles[idx];
                (
                    self.game.to_screen(c.x, c.y),
                    self.combo_colour(c.combo_color),
                    c.hit,
                    c.missed,
                    c.hit_at,
                    c.expire_at,
                    c.combo_number,
                )
            };

            if hit || missed {
                let end = if hit { hit_at } else { expire_at };
                let age = ((now - end) / 240.0).clamp(0.0, 1.0) as f32;
                if age >= 1.0 {
                    continue;
                }
                let alpha = ((1.0 - age) * 255.0) as u8;
                let scale = if hit {
                    1.0 + age * 0.4
                } else {
                    1.0 - age * 0.12
                };
                self.draw_circle_layers(
                    painter,
                    skin,
                    center,
                    sprite_diam * scale,
                    combo,
                    alpha,
                    combo_number,
                    overlay_above_number,
                );
                continue;
            }

            let approach_start = hit_at - ap;
            let fade_in = self.game.fade_in_ms().max(1.0);
            let since_appear = (now - approach_start).max(0.0);
            let fade_alpha = ((since_appear / fade_in).clamp(0.0, 1.0) * 255.0) as u8;

            self.draw_circle_layers(
                painter,
                skin,
                center,
                sprite_diam,
                combo,
                fade_alpha,
                combo_number,
                overlay_above_number,
            );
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

            let judgment_tex = match p.text.as_str() {
                "300" => skin.and_then(|s| s.hit300.as_ref()),
                "100" => skin.and_then(|s| s.hit100.as_ref()),
                "50" => skin.and_then(|s| s.hit50.as_ref()),
                "miss" => skin.and_then(|s| s.hit0.as_ref()),
                _ => None,
            };
            if let Some(tex) = judgment_tex {
                let size = (r * 1.6) * p.scale * pop;
                let rect = Rect::from_center_size(pos, Vec2::splat(size));
                painter.image(
                    tex.id(),
                    rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::from_rgba_unmultiplied(255, 255, 255, alpha),
                );
            } else {
                painter.text(
                    pos,
                    egui::Align2::CENTER_CENTER,
                    &p.text,
                    egui::FontId::proportional(24.0 * p.scale * pop * self.game.scale.max(0.85)),
                    Color32::from_rgba_unmultiplied(p.color[0], p.color[1], p.color[2], alpha),
                );
            }
        }

        // Cursor diameter from the live play rect — never stale Game::scale / texture size.
        let play_scale = playfield_scale_from_size(play.width(), play.height());
        let play_short = play.width().min(play.height());
        let pressed = self.game.key_pressed;
        let cursor_d = cursor_diameter_screen(play_scale, play_short, pressed, cursor_expand);

        if !reduced {
            for &(x, y, t) in &self.game.cursor_trail {
                let age = now - t;
                if age > 180.0 {
                    continue;
                }
                let life = 1.0 - (age / 180.0) as f32;
                let size = cursor_trail_diameter_screen(cursor_d, life);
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
                            (50.0 + life * 120.0) as u8,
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
        let auto_tint = if self.game.save.auto_enabled {
            Color32::from_rgb(52, 211, 153)
        } else {
            Color32::WHITE
        };
        if let Some(tex) = skin.and_then(|s| s.cursor.as_ref()) {
            let rect = Rect::from_center_size(pos, Vec2::splat(cursor_d));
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
            let rad = cursor_d * 0.22;
            painter.circle_stroke(pos, rad, Stroke::new(2.0_f32, color));
            painter.circle_filled(pos, (cursor_d * 0.05).max(2.0), Color32::from_rgb(253, 230, 138));
        }
    }

    pub(crate) fn draw_circle_layers(
        &self,
        painter: &egui::Painter,
        skin: Option<&SkinTextures>,
        center: Pos2,
        diam: f32,
        combo: [u8; 4],
        alpha: u8,
        combo_number: u32,
        overlay_above_number: bool,
    ) {
        // Multiplicative tint on hitcircle body (osu! convention); overlay stays white.
        let tint = Color32::from_rgba_unmultiplied(combo[0], combo[1], combo[2], alpha);
        let white = Color32::from_rgba_unmultiplied(255, 255, 255, alpha);
        let r = diam * 0.5;

        if let Some(tex) = skin.and_then(|s| s.hitcircle.as_ref()) {
            let rect = Rect::from_center_size(center, Vec2::splat(diam));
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

        let draw_overlay = |painter: &egui::Painter| {
            if let Some(tex) = skin.and_then(|s| s.hitcircle_overlay.as_ref()) {
                let rect = Rect::from_center_size(center, Vec2::splat(diam));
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
        };

        let draw_number = |painter: &egui::Painter| {
            if combo_number == 0 || alpha < 8 {
                return;
            }
            let mut num_buf = [0u8; 11];
            let label = format_u32_into(combo_number, &mut num_buf);
            let font = egui::FontId::proportional((diam * 0.42).clamp(12.0, 64.0));
            // Soft outline so numbers stay readable on bright combo tints.
            let outline = Color32::from_rgba_unmultiplied(0, 0, 0, (alpha as u16 * 180 / 255) as u8);
            for (dx, dy) in [(-1.2_f32, 0.0), (1.2, 0.0), (0.0, -1.2), (0.0, 1.2)] {
                painter.text(
                    center + Vec2::new(dx, dy),
                    egui::Align2::CENTER_CENTER,
                    label,
                    font.clone(),
                    outline,
                );
            }
            painter.text(
                center,
                egui::Align2::CENTER_CENTER,
                label,
                font,
                white,
            );
        };

        // skin.ini HitCircleOverlayAboveNumber (BEBY uses 0 → number on top).
        if overlay_above_number {
            draw_number(painter);
            draw_overlay(painter);
        } else {
            draw_overlay(painter);
            draw_number(painter);
        }
    }
}

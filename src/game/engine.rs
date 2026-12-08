use rand::rngs::ThreadRng;
use rand::Rng;

use super::balance::{
    approach_ms, combo_multiplier, current_bpm, estimate_pp_per_sec, hit_radius_osu, hit_windows,
    idle_efficiency, judgment_base_pp, next_prestige, prestige_cost, prestige_mult,
    upgrade_cost, upgrade_effect, visual_radius_osu, FIXED_CS, MAX_ACTIVE_CIRCLES,
    PLAYFIELD_H, PLAYFIELD_W, UPGRADES,
};
use super::patterns::{schedule_next_pattern, ScheduledNote, SequencerState};
use super::save::{
    buy_upgrade, can_buy, can_prestige, compute_offline, do_prestige, load_save, persist_save,
};
use super::stacking::restack_active;
use super::types::{
    Burst, HitCircle, Judgment, OfflineSummary, Particle, Popup, PrestigeRank, SaveData, UpgradeId,
};

pub struct Game {
    pub save: SaveData,
    pub circles: Vec<HitCircle>,
    pub popups: Vec<Popup>,
    pub bursts: Vec<Burst>,
    pub particles: Vec<Particle>,
    pub cursor_x: f32,
    pub cursor_y: f32,
    pub cursor_in_field: bool,
    pub key_pressed: bool,
    pub cursor_trail: Vec<(f32, f32, f64)>,
    pub pending_offline: Option<OfflineSummary>,
    pub scale: f32,
    pub origin: (f32, f32),
    note_queue: Vec<ScheduledNote>,
    seq: SequencerState,
    next_id: u64,
    idle_acc: f64,
    save_acc: f64,
    pp_smooth: f64,
    recent_pp: Vec<(f64, f64)>,
    last_trail: f64,
    rng: ThreadRng,
    pub last_hit_sound: Option<Judgment>,
}

impl Game {
    pub fn new() -> Self {
        let (mut save, offline_ms) = load_save();
        let mut pending = None;
        if offline_ms > 5_000 {
            let rate = estimate_pp_per_sec(
                &save.upgrades,
                save.prestige_rank,
                save.max_combo.max(5).min(30) as f64,
            );
            let bpm = current_bpm(save.upgrades.tempo);
            let notes = (bpm / 60.0) * 0.55 * (1.0 + save.upgrades.patterns as f64 * 0.1);
            let summary = compute_offline(
                offline_ms,
                rate,
                notes,
                idle_efficiency(&save.upgrades),
            );
            if summary.earned_pp > 0.0 {
                save.pp += summary.earned_pp;
                save.total_pp_earned += summary.earned_pp;
            }
            pending = Some(summary);
        }

        Self {
            save,
            circles: Vec::new(),
            popups: Vec::new(),
            bursts: Vec::new(),
            particles: Vec::new(),
            cursor_x: PLAYFIELD_W * 0.5,
            cursor_y: PLAYFIELD_H * 0.5,
            cursor_in_field: false,
            key_pressed: false,
            cursor_trail: Vec::new(),
            pending_offline: pending,
            scale: 1.0,
            origin: (0.0, 0.0),
            note_queue: Vec::new(),
            seq: SequencerState::default(),
            next_id: 1,
            idle_acc: 0.0,
            save_acc: 0.0,
            pp_smooth: 0.0,
            recent_pp: Vec::new(),
            last_trail: 0.0,
            rng: rand::thread_rng(),
            last_hit_sound: None,
        }
    }

    pub fn set_playfield_layout(&mut self, screen_rect: egui::Rect) {
        let sx = screen_rect.width() / PLAYFIELD_W;
        let sy = screen_rect.height() / PLAYFIELD_H;
        self.scale = sx.min(sy);
        let pw = PLAYFIELD_W * self.scale;
        let ph = PLAYFIELD_H * self.scale;
        self.origin = (
            screen_rect.min.x + (screen_rect.width() - pw) * 0.5,
            screen_rect.min.y + (screen_rect.height() - ph) * 0.5,
        );
    }

    pub fn to_screen(&self, x: f32, y: f32) -> egui::Pos2 {
        egui::pos2(
            self.origin.0 + x * self.scale,
            self.origin.1 + y * self.scale,
        )
    }

    pub fn to_osu(&self, screen: egui::Pos2) -> (f32, f32) {
        (
            (screen.x - self.origin.0) / self.scale,
            (screen.y - self.origin.1) / self.scale,
        )
    }

    pub fn visual_radius_screen(&self) -> f32 {
        visual_radius_osu() * self.scale
    }

    pub fn hit_radius_osu(&self) -> f32 {
        hit_radius_osu(self.save.upgrades.circle_size)
    }

    pub fn start_sequencer(&mut self, now: f64) {
        self.seq.next_pattern_at = now;
    }

    pub fn update(&mut self, dt_ms: f64, now: f64) {
        self.cursor_trail.retain(|(_, _, t)| now - t < 200.0);
        if self.cursor_in_field || self.save.upgrades.autopilot > 0 {
            self.sample_trail(now);
        }

        self.advance_sequencer(now);

        let windows = hit_windows();
        let mut missed_ids = Vec::new();
        for c in &mut self.circles {
            if c.hit || c.missed {
                continue;
            }
            if now > c.hit_at + windows.miss {
                c.missed = true;
                missed_ids.push(c.id);
            }
        }
        for id in missed_ids {
            self.apply_judgment_id(id, Judgment::Miss, now, false);
        }
        self.circles.retain(|c| {
            if c.hit || c.missed {
                now - if c.hit { c.hit_at } else { c.expire_at } < 400.0
            } else {
                true
            }
        });

        let eff = idle_efficiency(&self.save.upgrades);
        if eff > 0.0 {
            self.idle_acc += dt_ms;
            while self.idle_acc >= 50.0 {
                self.idle_acc -= 50.0;
                self.idle_hit(now, eff);
            }
        }

        self.popups.retain(|p| now - p.born < p.life);
        self.bursts.retain(|b| now - b.born < b.life);
        self.particles.retain(|p| now - p.born < p.life);

        let cutoff = now - 2000.0;
        self.recent_pp.retain(|(t, _)| *t >= cutoff);
        let sum: f64 = self.recent_pp.iter().map(|(_, p)| *p).sum();
        let active_rate = sum / 2.0;
        self.pp_smooth = self.pp_smooth * 0.9 + active_rate * 0.1;

        self.save_acc += dt_ms;
        if self.save_acc > 5000.0 {
            self.save_acc = 0.0;
            persist_save(&mut self.save);
        }
    }

    fn sample_trail(&mut self, now: f64) {
        if self.save.settings.reduced_motion {
            return;
        }
        if now - self.last_trail < 16.0 {
            return;
        }
        self.last_trail = now;
        self.cursor_trail
            .push((self.cursor_x, self.cursor_y, now));
        if self.cursor_trail.len() > 24 {
            self.cursor_trail.remove(0);
        }
    }

    fn advance_sequencer(&mut self, now: f64) {
        let u = &self.save.upgrades;
        let bpm = current_bpm(u.tempo);
        let ap = approach_ms(u.approach_rate);
        let radius = visual_radius_osu();
        let pad = radius + 8.0;
        let windows = hit_windows();
        let pattern_level = u.patterns;
        let tempo = u.tempo;

        let horizon = now + ap + 800.0;
        let mut guard = 0;
        while self.note_queue.len() < 24 && self.seq.next_pattern_at < horizon && guard < 20 {
            guard += 1;
            schedule_next_pattern(
                &mut self.note_queue,
                &mut self.seq,
                now,
                bpm,
                pattern_level,
                pad,
                radius,
                2.0,
                &mut self.rng,
            );
        }

        let mut spawned = false;
        while !self.note_queue.is_empty()
            && self.active_count() < MAX_ACTIVE_CIRCLES
            && self.note_queue[0].hit_at - ap <= now
        {
            let note = self.note_queue.remove(0);
            if note.hit_at + windows.miss < now {
                continue;
            }
            let id = self.next_id;
            self.next_id += 1;
            let color = self.seq.combo_color;
            self.circles.push(HitCircle {
                id,
                base_x: note.x,
                base_y: note.y,
                x: note.x,
                y: note.y,
                hit_at: note.hit_at,
                expire_at: note.hit_at + windows.miss,
                hit: false,
                missed: false,
                stack_height: 0,
                combo_color: color,
            });
            spawned = true;
        }

        if spawned {
            let _ = tempo; // silence if unused in future
            restack_active(&mut self.circles, ap, FIXED_CS);
        }
    }

    fn active_count(&self) -> usize {
        self.circles.iter().filter(|c| !c.hit && !c.missed).count()
    }

    /// osu-like: hit the earliest active circle under the cursor (not nearest).
    /// One circle per press — no multi-hit through stacks.
    /// Presses outside HitWindow50 do nothing (miss only on expire), matching lazer.
    pub fn try_hit(&mut self, now: f64) {
        let radius = self.hit_radius_osu();
        let windows = hit_windows();
        let (cx, cy) = (self.cursor_x, self.cursor_y);

        let mut best: Option<usize> = None;
        let mut best_time = f64::INFINITY;
        for (i, c) in self.circles.iter().enumerate() {
            if c.hit || c.missed {
                continue;
            }
            let dx = cx - c.x;
            let dy = cy - c.y;
            if dx * dx + dy * dy <= radius * radius && c.hit_at < best_time {
                best_time = c.hit_at;
                best = Some(i);
            }
        }
        let Some(i) = best else { return };
        let hit_at = self.circles[i].hit_at;
        let id = self.circles[i].id;
        let err = (now - hit_at).abs();
        // Outside the 50 window: ignore the press (do not force a miss).
        if err > windows.ok {
            return;
        }
        let judgment = if err <= windows.perfect {
            Judgment::Perfect
        } else if err <= windows.good {
            Judgment::Good
        } else {
            Judgment::Ok
        };

        self.circles[i].hit = true;
        self.circles[i].missed = false;
        self.apply_judgment_id(id, judgment, now, false);
    }

    fn idle_hit(&mut self, now: f64, efficiency: f64) {
        let windows = hit_windows();
        let mut best: Option<usize> = None;
        let mut best_err = f64::INFINITY;
        for (i, c) in self.circles.iter().enumerate() {
            if c.hit || c.missed {
                continue;
            }
            let err = (now - c.hit_at).abs();
            if err <= windows.ok && err < best_err {
                best_err = err;
                best = Some(i);
            }
        }
        let Some(i) = best else { return };
        if self.rng.gen::<f64>() > efficiency {
            return;
        }
        let timing = best_err / windows.ok;
        let mut judgment = if timing <= 0.35 {
            Judgment::Perfect
        } else if timing <= 0.7 {
            Judgment::Good
        } else {
            Judgment::Ok
        };
        if self.rng.gen::<f64>() > 0.85 + efficiency * 0.12 {
            judgment = Judgment::Miss;
        }
        if self.save.upgrades.autopilot > 0 && judgment != Judgment::Miss {
            let (tx, ty) = (self.circles[i].x, self.circles[i].y);
            self.cursor_x += (tx - self.cursor_x) * 0.45;
            self.cursor_y += (ty - self.cursor_y) * 0.45;
        }
        let id = self.circles[i].id;
        self.circles[i].hit = judgment != Judgment::Miss;
        self.circles[i].missed = judgment == Judgment::Miss;
        self.apply_judgment_id(id, judgment, now, true);
    }

    fn apply_judgment_id(&mut self, id: u64, judgment: Judgment, now: f64, from_idle: bool) {
        let Some(circle) = self.circles.iter().find(|c| c.id == id).cloned() else {
            return;
        };
        self.last_hit_sound = Some(judgment);

        if judgment == Judgment::Miss {
            self.save.combo = 0;
            self.save.stats.misses += 1;
            self.spawn_fx(&circle, judgment, 0.0, now);
            return;
        }

        self.save.combo += 1;
        self.save.max_combo = self.save.max_combo.max(self.save.combo);
        self.save.stats.total_hits += 1;
        match judgment {
            Judgment::Perfect => self.save.stats.hits300 += 1,
            Judgment::Good => self.save.stats.hits100 += 1,
            Judgment::Ok => self.save.stats.hits50 += 1,
            Judgment::Miss => {}
        }

        let u = &self.save.upgrades;
        let base = judgment_base_pp(judgment) * (1.0 + upgrade_effect(UpgradeId::PpPerHit, u.pp_per_hit));
        let combo = combo_multiplier(self.save.combo, u.combo_boost);
        let prestige = prestige_mult(self.save.prestige_rank);
        let mut gained = base * combo * prestige;
        if from_idle {
            gained *= 0.85;
        }
        gained = (gained * 100.0).floor() / 100.0;
        gained = gained.max(1.0);

        self.save.pp += gained;
        self.save.total_pp_earned += gained;
        self.recent_pp.push((now, gained));
        self.spawn_fx(&circle, judgment, gained, now);
    }

    fn spawn_fx(&mut self, circle: &HitCircle, judgment: Judgment, gained: f64, now: f64) {
        let color = judgment_color(judgment);
        // Judgment text pops in large then settles (lazer-ish hit result feel).
        let life = if judgment == Judgment::Miss {
            550.0
        } else {
            780.0
        };
        self.popups.push(Popup {
            x: circle.x,
            y: circle.y - 18.0,
            text: judgment.label().into(),
            color,
            born: now,
            life,
            scale: match judgment {
                Judgment::Perfect => 1.35,
                Judgment::Good => 1.15,
                Judgment::Ok => 1.0,
                Judgment::Miss => 1.05,
            },
        });
        if gained > 0.0 {
            self.popups.push(Popup {
                x: circle.x + 40.0,
                y: circle.y + 10.0,
                text: format!("+{}", format_num(gained)),
                color: [165, 243, 252, 220],
                born: now,
                life: 720.0,
                scale: 0.8,
            });
        }
        self.bursts.push(Burst {
            x: circle.x,
            y: circle.y,
            color,
            born: now,
            life: if judgment == Judgment::Miss {
                320.0
            } else {
                420.0
            },
            radius: visual_radius_osu(),
        });
        if !self.save.settings.reduced_motion && judgment != Judgment::Miss {
            let n = match judgment {
                Judgment::Perfect => 12,
                Judgment::Good => 8,
                _ => 5,
            };
            for i in 0..n {
                let ang = std::f32::consts::TAU * i as f32 / n as f32
                    + self.rng.gen_range(-0.2..0.2);
                let spd = self.rng.gen_range(50.0..140.0);
                self.particles.push(Particle {
                    x: circle.x,
                    y: circle.y,
                    vx: ang.cos() * spd,
                    vy: ang.sin() * spd,
                    born: now,
                    life: 480.0,
                    color,
                    size: self.rng.gen_range(2.0..4.5),
                });
            }
        }
    }

    pub fn accuracy(&self) -> f64 {
        use super::balance::accuracy_percent;
        let s = &self.save.stats;
        accuracy_percent(s.hits300, s.hits100, s.hits50, s.misses)
    }

    pub fn persist(&mut self) {
        persist_save(&mut self.save);
    }

    pub fn try_buy(&mut self, id: UpgradeId) -> bool {
        if buy_upgrade(&mut self.save, id) {
            self.persist();
            true
        } else {
            false
        }
    }

    pub fn try_prestige(&mut self) -> bool {
        if do_prestige(&mut self.save).is_some() {
            self.circles.clear();
            self.popups.clear();
            self.bursts.clear();
            self.particles.clear();
            self.note_queue.clear();
            self.seq = SequencerState::default();
            self.persist();
            true
        } else {
            false
        }
    }

    pub fn clear_offline(&mut self) {
        self.pending_offline = None;
    }

    pub fn displayed_pps(&self) -> f64 {
        self.pp_smooth.max(estimate_pp_per_sec(
            &self.save.upgrades,
            self.save.prestige_rank,
            self.save.max_combo.max(5).min(30) as f64,
        ))
    }

    pub fn upgrade_rows(&self) -> Vec<UpgradeRow> {
        UPGRADES
            .iter()
            .map(|def| {
                let level = self.save.upgrades.get(def.id);
                let cost = upgrade_cost(def.id, level);
                let maxed = level >= def.max_level;
                UpgradeRow {
                    id: def.id,
                    name: def.name,
                    description: def.description,
                    level,
                    cost,
                    maxed,
                    affordable: can_buy(&self.save, def.id),
                }
            })
            .collect()
    }

    pub fn prestige_info(&self) -> PrestigeInfo {
        let next = next_prestige(self.save.prestige_rank);
        PrestigeInfo {
            rank: self.save.prestige_rank,
            next,
            cost: prestige_cost(self.save.prestige_rank),
            mult: prestige_mult(self.save.prestige_rank),
            next_mult: next.map(prestige_mult),
            ready: can_prestige(&self.save),
            total_pp: self.save.total_pp_earned,
        }
    }

    pub fn take_hit_sound(&mut self) -> Option<Judgment> {
        self.last_hit_sound.take()
    }
}

pub struct UpgradeRow {
    pub id: UpgradeId,
    pub name: &'static str,
    pub description: &'static str,
    pub level: u32,
    pub cost: f64,
    pub maxed: bool,
    pub affordable: bool,
}

pub struct PrestigeInfo {
    pub rank: PrestigeRank,
    pub next: Option<PrestigeRank>,
    pub cost: f64,
    pub mult: f64,
    pub next_mult: Option<f64>,
    pub ready: bool,
    pub total_pp: f64,
}

fn judgment_color(j: Judgment) -> [u8; 4] {
    match j {
        Judgment::Perfect => [125, 211, 252, 255],
        Judgment::Good => [134, 239, 172, 255],
        Judgment::Ok => [253, 230, 138, 255],
        Judgment::Miss => [251, 113, 133, 255],
    }
}

pub fn format_num(n: f64) -> String {
    if n >= 1_000_000.0 {
        format!("{:.1}M", n / 1_000_000.0)
    } else if n >= 1_000.0 {
        format!("{:.1}K", n / 1_000.0)
    } else if n.fract().abs() < 0.05 {
        format!("{}", n.round() as i64)
    } else {
        format!("{n:.1}")
    }
}

pub const COMBO_COLORS: [[u8; 4]; 5] = [
    [56, 189, 248, 255],
    [232, 121, 249, 255],
    [52, 211, 153, 255],
    [251, 146, 60, 255],
    [129, 140, 248, 255],
];

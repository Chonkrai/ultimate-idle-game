use rand::rngs::ThreadRng;
use rand::Rng;

use crate::beatmap::parse::Beatmap;

use super::auto::{
    auto_aim_lerp, auto_playlist_slots, auto_pp_mult, auto_roll_judgment, auto_star_cap,
    auto_upgrade_cost, AutoLiveStats, AUTO_UPGRADES,
};
use super::balance::{
    approach_ms, collection_multiplier, combo_multiplier, cs_radius_osu, current_bpm,
    estimate_auto_pp_per_sec, estimate_pp_per_sec, first_clear_bonus_pp, grade_clear_bonus_pp,
    hit_windows, hit_windows_for_od, idle_efficiency, is_map_unlocked, is_relax_unlocked,
    judgment_base_pp, map_hit_pp_scale, map_unlock_cost, next_prestige, preempt_ms_from_ar,
    prestige_cost, prestige_mult, relax_effectiveness, required_rank_for_stars, upgrade_cost,
    upgrade_effect, visual_radius_osu, FIXED_CS, MAX_ACTIVE_CIRCLES, PLAYFIELD_H, PLAYFIELD_W,
    RELAX_UNLOCK_RANK, UPGRADES,
};
use super::patterns::{schedule_next_pattern, ScheduledNote, SequencerState};
use super::save::{
    buy_auto_upgrade, buy_upgrade, can_buy, can_buy_auto, can_prestige, compute_offline,
    do_prestige, load_save, persist_save, persist_save_blocking,
};
use super::stacking::{apply_stacking, bake_queue_stacks};
use super::types::{
    Burst, Grade, HitCircle, Judgment, MapRecord, MapResults, OfflineSummary, Popup,
    PrestigeRank, SaveData, UpgradeId,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayMode {
    Endless,
    Map,
}

pub struct MapSession {
    pub map: Beatmap,
    /// Prebuilt playable circles with stacking baked in — never restacked mid-play.
    pending: Vec<HitCircle>,
    /// Next index into `pending` to reveal when its approach window opens.
    next_spawn: usize,
    pub map_hits300: u64,
    pub map_hits100: u64,
    pub map_hits50: u64,
    pub map_misses: u64,
    pub map_combo: u32,
    pub map_max_combo: u32,
    pub map_pp: f64,
    pub finished: bool,
}

impl MapSession {
    pub fn accuracy(&self) -> f64 {
        super::balance::accuracy_percent(
            self.map_hits300,
            self.map_hits100,
            self.map_hits50,
            self.map_misses,
        )
    }

    pub fn playable_total(&self) -> usize {
        self.pending.len()
    }

    pub fn judged_count(&self) -> usize {
        (self.map_hits300 + self.map_hits100 + self.map_hits50 + self.map_misses) as usize
    }

    pub fn first_hit_at(&self) -> Option<f64> {
        self.pending.first().map(|c| c.hit_at)
    }
}

pub struct Game {
    pub save: SaveData,
    pub circles: Vec<HitCircle>,
    pub popups: Vec<Popup>,
    pub bursts: Vec<Burst>,
    pub cursor_x: f32,
    pub cursor_y: f32,
    pub cursor_in_field: bool,
    pub key_pressed: bool,
    pub cursor_trail: std::collections::VecDeque<(f32, f32, f64)>,
    pub pending_offline: Option<OfflineSummary>,
    pub scale: f32,
    pub origin: (f32, f32),
    pub mode: PlayMode,
    pub map_session: Option<MapSession>,
    pub pending_results: Option<MapResults>,
    pub relax_enabled: bool,
    pub auto_live: AutoLiveStats,
    note_queue: std::collections::VecDeque<ScheduledNote>,
    seq: SequencerState,
    next_id: u64,
    idle_acc: f64,
    save_acc: f64,
    pp_smooth: f64,
    recent_pp: Vec<(f64, f64)>,
    last_trail: f64,
    rng: ThreadRng,
    pub last_hit_sound: Option<Judgment>,
    auto_hit_acc: f64,
    /// Set by UI each frame; used to throttle disk autosave when unfocused.
    pub window_focused: bool,
    /// Reused scratch buffer to avoid per-frame alloc in the miss pass.
    miss_scratch: Vec<u64>,
}

impl Game {
    pub fn new() -> Self {
        let (mut save, offline_ms) = load_save();
        let mut pending = None;
        if offline_ms > 5_000 {
            let collection = collection_multiplier(&save.map_records);
            let endless_rate = estimate_pp_per_sec(
                &save.upgrades,
                save.prestige_rank,
                save.max_combo.max(5).min(30) as f64,
            );
            let avg_stars = save
                .map_records
                .values()
                .map(|_| 3.0)
                .sum::<f64>()
                .max(2.0);
            let avg_stars = if save.auto_playlist.is_empty() {
                2.5
            } else {
                avg_stars.min(auto_star_cap(&save.auto_upgrades))
            };
            let auto_rate = if save.auto_enabled {
                estimate_auto_pp_per_sec(
                    &save.auto_upgrades,
                    save.prestige_rank,
                    collection,
                    avg_stars,
                )
            } else {
                0.0
            };
            let rate = endless_rate.max(auto_rate);
            let bpm = current_bpm(save.upgrades.tempo);
            let notes = (bpm / 60.0) * 0.55 * (1.0 + save.upgrades.patterns as f64 * 0.1);
            let summary = compute_offline(
                offline_ms,
                rate,
                notes,
                idle_efficiency(&save.upgrades).max(if save.auto_enabled { 0.5 } else { 0.0 }),
            );
            if summary.earned_pp > 0.0 {
                save.pp += summary.earned_pp;
                save.total_pp_earned += summary.earned_pp;
            }
            pending = Some(summary);
        }

        let relax_ok = is_relax_unlocked(save.prestige_rank, save.total_pp_earned);
        let prefer_relax = save.prefer_relax && relax_ok;
        if save.prefer_relax && !relax_ok {
            save.prefer_relax = false;
        }
        Self {
            save,
            circles: Vec::new(),
            popups: Vec::new(),
            bursts: Vec::new(),
            cursor_x: PLAYFIELD_W * 0.5,
            cursor_y: PLAYFIELD_H * 0.5,
            cursor_in_field: false,
            key_pressed: false,
            cursor_trail: std::collections::VecDeque::new(),
            pending_offline: pending,
            scale: 1.0,
            origin: (0.0, 0.0),
            mode: PlayMode::Endless,
            map_session: None,
            pending_results: None,
            relax_enabled: prefer_relax,
            auto_live: AutoLiveStats::default(),
            note_queue: std::collections::VecDeque::new(),
            seq: SequencerState::default(),
            next_id: 1,
            idle_acc: 0.0,
            save_acc: 0.0,
            pp_smooth: 0.0,
            recent_pp: Vec::new(),
            last_trail: 0.0,
            rng: rand::thread_rng(),
            last_hit_sound: None,
            auto_hit_acc: 0.0,
            window_focused: true,
            miss_scratch: Vec::with_capacity(16),
        }
    }

    pub fn set_playfield_layout(&mut self, screen_rect: egui::Rect) {
        use super::balance::PLAYFIELD_MARGIN_FRAC;
        let margin = screen_rect.width().min(screen_rect.height()) * PLAYFIELD_MARGIN_FRAC;
        let inner = screen_rect.shrink(margin);
        // Guard against degenerate / pre-layout rects that would explode sprite sizes.
        let sx = if inner.width() > 1.0 {
            inner.width() / PLAYFIELD_W
        } else {
            1.0
        };
        let sy = if inner.height() > 1.0 {
            inner.height() / PLAYFIELD_H
        } else {
            1.0
        };
        self.scale = sx.min(sy).clamp(0.05, 8.0);
        let pw = PLAYFIELD_W * self.scale;
        let ph = PLAYFIELD_H * self.scale;
        self.origin = (
            inner.min.x + (inner.width() - pw) * 0.5,
            inner.min.y + (inner.height() - ph) * 0.5,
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

    pub fn map_cs(&self) -> f32 {
        self.map_session
            .as_ref()
            .map(|s| s.map.cs)
            .unwrap_or(FIXED_CS)
    }

    pub fn map_ar(&self) -> f64 {
        self.map_session
            .as_ref()
            .map(|s| s.map.ar as f64)
            .unwrap_or_else(|| {
                super::balance::approach_rate(self.save.upgrades.approach_rate)
            })
    }

    pub fn map_od(&self) -> f64 {
        self.map_session
            .as_ref()
            .map(|s| s.map.od as f64)
            .unwrap_or(super::balance::FIXED_OD)
    }

    pub fn visual_radius_osu_current(&self) -> f32 {
        if self.mode == PlayMode::Map {
            cs_radius_osu(self.map_cs())
        } else {
            visual_radius_osu()
        }
    }

    pub fn visual_radius_screen(&self) -> f32 {
        self.visual_radius_osu_current() * self.scale
    }

    pub fn hit_radius_osu(&self) -> f32 {
        let base = self.visual_radius_osu_current();
        base * (1.0 + upgrade_effect(UpgradeId::CircleSize, self.save.upgrades.circle_size) as f32)
    }

    pub fn approach_preempt_ms(&self) -> f64 {
        if self.mode == PlayMode::Map {
            preempt_ms_from_ar(self.map_ar())
        } else {
            approach_ms(self.save.upgrades.approach_rate)
        }
    }

    pub fn fade_in_ms(&self) -> f64 {
        super::balance::fade_in_ms_from_ar(self.map_ar())
    }

    pub fn windows(&self) -> super::balance::HitWindow {
        hit_windows_for_od(self.map_od())
    }

    /// Audio offset (ms) from settings — positive delays hit timing relative to audio.
    pub fn audio_offset_ms(&self) -> f64 {
        self.save.settings.audio_offset_ms as f64
    }

    pub fn start_sequencer(&mut self, now: f64) {
        self.mode = PlayMode::Endless;
        self.map_session = None;
        self.seq.next_pattern_at = now;
        self.note_queue.clear();
        self.circles.clear();
    }

    pub fn start_map(&mut self, map: Beatmap) {
        self.mode = PlayMode::Map;
        self.note_queue.clear();
        self.circles.clear();
        self.popups.clear();
        self.bursts.clear();
        self.cursor_trail.clear();
        self.save.combo = 0;
        self.auto_live = AutoLiveStats::default();

        // Bake every playable object + stacking once up front so visible notes never move.
        let ap = preempt_ms_from_ar(map.ar as f64);
        let windows = hit_windows_for_od(map.od as f64);
        let cs = map.cs;
        let mut pending = Vec::with_capacity(map.hit_objects.len());
        let mut combo_color = 0usize;
        let mut combo_serial = 0u32;
        let mut next_id = self.next_id;
        for obj in &map.hit_objects {
            if obj.new_combo {
                combo_color = (combo_color + 1) % 5;
                combo_serial = 0;
            }
            let playable = matches!(
                obj.kind,
                crate::beatmap::HitObjectKind::Circle | crate::beatmap::HitObjectKind::SliderHead
            );
            if !playable {
                continue;
            }
            combo_serial = combo_serial.saturating_add(1).max(1);
            let x = obj.x.clamp(0.0, PLAYFIELD_W);
            let y = obj.y.clamp(0.0, PLAYFIELD_H);
            let hit_at = obj.time_ms;
            pending.push(HitCircle {
                id: next_id,
                base_x: x,
                base_y: y,
                x,
                y,
                hit_at,
                expire_at: hit_at + windows.miss,
                hit: false,
                missed: false,
                stack_height: 0,
                combo_color,
                combo_number: combo_serial,
            });
            next_id += 1;
        }
        self.next_id = next_id;
        apply_stacking(&mut pending, ap, cs);

        self.map_session = Some(MapSession {
            map,
            pending,
            next_spawn: 0,
            map_hits300: 0,
            map_hits100: 0,
            map_hits50: 0,
            map_misses: 0,
            map_combo: 0,
            map_max_combo: 0,
            map_pp: 0.0,
            finished: false,
        });
    }

    pub fn stop_map_to_endless(&mut self, now: f64) {
        self.map_session = None;
        self.mode = PlayMode::Endless;
        self.start_sequencer(now);
    }

    /// `now` is audio clock ms in map mode, wall/egui ms in endless.
    pub fn update(&mut self, dt_ms: f64, now: f64) {
        self.cursor_trail.retain(|(_, _, t)| now - t < 200.0);
        // Trail follows the skin cursor anywhere (OS cursor is hidden for the whole window).
        self.sample_trail(now);

        match self.mode {
            PlayMode::Endless => self.advance_sequencer(now),
            PlayMode::Map => self.advance_map(now),
        }

        let windows = self.windows();
        self.miss_scratch.clear();
        for c in &mut self.circles {
            if c.hit || c.missed {
                continue;
            }
            if now > c.hit_at + windows.miss {
                c.missed = true;
                self.miss_scratch.push(c.id);
            }
        }
        // Clone ids out so apply_judgment can borrow self mutably.
        let missed = std::mem::take(&mut self.miss_scratch);
        for id in &missed {
            self.apply_judgment_id(*id, Judgment::Miss, now, HitSource::Expire);
        }
        self.miss_scratch = missed;
        self.miss_scratch.clear();
        self.circles.retain(|c| {
            if c.missed {
                // Miss circle is gone instantly; keep a brief slot only for bookkeeping.
                now - c.expire_at < 50.0
            } else if c.hit {
                now - c.hit_at < 400.0
            } else {
                true
            }
        });

        // Relax: auto-click when cursor is over a circle near perfect timing.
        if self.relax_enabled && self.relax_unlocked() && !self.save.auto_enabled {
            self.relax_tick(now);
        } else if self.relax_enabled && !self.relax_unlocked() {
            self.relax_enabled = false;
            self.save.prefer_relax = false;
        }

        // Full Auto on maps / endless
        if self.save.auto_enabled {
            self.auto_tick(dt_ms, now);
        } else {
            let eff = idle_efficiency(&self.save.upgrades);
            if self.mode == PlayMode::Endless && eff > 0.0 {
                self.idle_acc += dt_ms;
                while self.idle_acc >= 50.0 {
                    self.idle_acc -= 50.0;
                    self.idle_hit(now, eff);
                }
            }
        }

        if let Some(session) = &self.map_session {
            if session.finished && self.pending_results.is_none() {
                self.finalize_map_results();
            }
        }

        self.popups.retain(|p| now - p.born < p.life);
        self.bursts.retain(|b| now - b.born < b.life);

        let cutoff = now - 2000.0;
        self.recent_pp.retain(|(t, _)| *t >= cutoff);
        let sum: f64 = self.recent_pp.iter().map(|(_, p)| *p).sum();
        let active_rate = sum / 2.0;
        self.pp_smooth = self.pp_smooth * 0.9 + active_rate * 0.1;

        // Autosave: 5s while focused, 30s when unfocused (same file format).
        self.save_acc += dt_ms;
        let save_every = if self.window_focused { 5_000.0 } else { 30_000.0 };
        if self.save_acc > save_every {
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
            .push_back((self.cursor_x, self.cursor_y, now));
        while self.cursor_trail.len() > 24 {
            self.cursor_trail.pop_front();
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

        // Stack upcoming queue notes (+ not-yet-visible actives) before anything appears,
        // so later siblings never shove an on-screen circle.
        bake_queue_stacks(&mut self.note_queue, &mut self.circles, ap, FIXED_CS, now);

        while !self.note_queue.is_empty()
            && self.active_count() < MAX_ACTIVE_CIRCLES
            && self.note_queue[0].hit_at - ap <= now
        {
            let note = self.note_queue.pop_front().expect("queue non-empty");
            if note.hit_at + windows.miss < now {
                continue;
            }
            let id = self.next_id;
            self.next_id += 1;
            let color = self.seq.combo_color;
            self.seq.combo_serial = self.seq.combo_serial.saturating_add(1).max(1);
            let combo_number = self.seq.combo_serial;
            // x/y already include stack offset from bake_queue_stacks.
            self.circles.push(HitCircle {
                id,
                base_x: note.base_x,
                base_y: note.base_y,
                x: note.x,
                y: note.y,
                hit_at: note.hit_at,
                expire_at: note.hit_at + windows.miss,
                hit: false,
                missed: false,
                stack_height: note.stack_height,
                combo_color: color,
                combo_number,
            });
        }
    }

    fn advance_map(&mut self, now: f64) {
        let Some(session) = self.map_session.as_mut() else {
            return;
        };
        if session.finished {
            return;
        }

        let ap = preempt_ms_from_ar(session.map.ar as f64);

        // Reveal pre-stacked circles as their approach windows open — positions are frozen.
        while session.next_spawn < session.pending.len() {
            let hit_at = session.pending[session.next_spawn].hit_at;
            if hit_at - ap > now + 50.0 {
                break;
            }
            self.circles.push(session.pending[session.next_spawn].clone());
            session.next_spawn += 1;
        }

        let done_spawning = session.next_spawn >= session.pending.len();
        let none_active = self.circles.iter().all(|c| c.hit || c.missed);
        if done_spawning && none_active {
            session.finished = true;
        }
    }

    fn active_count(&self) -> usize {
        self.circles.iter().filter(|c| !c.hit && !c.missed).count()
    }

    /// Human keydown / click. Targets the earliest unhit circle under the cursor
    /// (no global note-lock — later stacked/nearby circles remain hittable).
    /// Too early (before hit_at − miss) → ignored. Inside miss but outside 50 → Miss.
    pub fn try_hit(&mut self, now: f64) {
        if self.save.auto_enabled {
            return; // human input ignored while full Auto runs
        }
        let radius = self.hit_radius_osu();
        let windows = self.windows();
        let (cx, cy) = (self.cursor_x, self.cursor_y);

        // Earliest-under-cursor (not global earliest-unhit).
        let mut best: Option<usize> = None;
        let mut best_time = f64::INFINITY;
        for (i, c) in self.circles.iter().enumerate() {
            if c.hit || c.missed {
                continue;
            }
            let dx = cx - c.x;
            let dy = cy - c.y;
            if dx * dx + dy * dy > radius * radius {
                continue;
            }
            if c.hit_at < best_time {
                best_time = c.hit_at;
                best = Some(i);
            }
        }
        let Some(i) = best else { return };

        let hit_at = self.circles[i].hit_at;
        let delta = now - hit_at; // negative = early
        let err = delta.abs();

        // Before the miss window opens: press does nothing.
        if delta < -windows.miss {
            return;
        }

        let id = self.circles[i].id;
        let judgment = if err <= windows.perfect {
            Judgment::Perfect
        } else if err <= windows.good {
            Judgment::Good
        } else if err <= windows.ok {
            Judgment::Ok
        } else if err <= windows.miss {
            Judgment::Miss
        } else {
            // Past miss window — already expired via update; ignore stray press.
            return;
        };

        if judgment == Judgment::Miss {
            self.circles[i].hit = false;
            self.circles[i].missed = true;
        } else {
            self.circles[i].hit = true;
            self.circles[i].missed = false;
        }
        self.apply_judgment_id(id, judgment, now, HitSource::Human);
    }

    fn relax_tick(&mut self, now: f64) {
        let radius = self.hit_radius_osu();
        let windows = self.windows();
        let (cx, cy) = (self.cursor_x, self.cursor_y);
        let mut best: Option<usize> = None;
        let mut best_err = f64::INFINITY;
        for (i, c) in self.circles.iter().enumerate() {
            if c.hit || c.missed {
                continue;
            }
            let dx = cx - c.x;
            let dy = cy - c.y;
            if dx * dx + dy * dy > radius * radius {
                continue;
            }
            let err = (now - c.hit_at).abs();
            // Only fire near perfect window so player still aims.
            if err <= windows.perfect * 1.15 && err < best_err {
                best_err = err;
                best = Some(i);
            }
        }
        let Some(i) = best else { return };
        let id = self.circles[i].id;
        self.circles[i].hit = true;
        self.apply_judgment_id(id, Judgment::Perfect, now, HitSource::Relax);
    }

    fn auto_tick(&mut self, dt_ms: f64, now: f64) {
        let stars = self
            .map_session
            .as_ref()
            .map(|s| s.map.star_rating)
            .unwrap_or(2.0);
        let aim = auto_aim_lerp(&self.save.auto_upgrades);
        // Move toward earliest active circle
        if let Some(c) = self
            .circles
            .iter()
            .filter(|c| !c.hit && !c.missed)
            .min_by(|a, b| a.hit_at.partial_cmp(&b.hit_at).unwrap_or(std::cmp::Ordering::Equal))
        {
            self.cursor_x += (c.x - self.cursor_x) * aim;
            self.cursor_y += (c.y - self.cursor_y) * aim;
            self.cursor_in_field = true;
        }

        self.auto_hit_acc += dt_ms;
        if self.auto_hit_acc < 16.0 {
            return;
        }
        self.auto_hit_acc = 0.0;

        let windows = self.windows();
        let radius = self.hit_radius_osu() * (0.85 + self.save.auto_upgrades.aim as f32 * 0.02);
        let mut best: Option<usize> = None;
        let mut best_err = f64::INFINITY;
        for (i, c) in self.circles.iter().enumerate() {
            if c.hit || c.missed {
                continue;
            }
            let err = (now - c.hit_at).abs();
            // Auto tends to hit late/early until upgraded
            let timing_slop = windows.ok * (1.1 - self.save.auto_upgrades.accuracy as f64 * 0.03);
            if err > timing_slop {
                continue;
            }
            let dx = self.cursor_x - c.x;
            let dy = self.cursor_y - c.y;
            let aim_ok = dx * dx + dy * dy <= radius * radius
                || self.save.auto_upgrades.aim >= 8;
            if !aim_ok {
                continue;
            }
            if err < best_err {
                best_err = err;
                best = Some(i);
            }
        }
        let Some(i) = best else { return };
        let judgment = auto_roll_judgment(&self.save.auto_upgrades, stars, &mut self.rng);
        let id = self.circles[i].id;
        self.circles[i].hit = judgment != Judgment::Miss;
        self.circles[i].missed = judgment == Judgment::Miss;
        self.key_pressed = judgment != Judgment::Miss;
        self.apply_judgment_id(id, judgment, now, HitSource::Auto);
    }

    fn idle_hit(&mut self, now: f64, efficiency: f64) {
        let windows = self.windows();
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
        self.apply_judgment_id(id, judgment, now, HitSource::Idle);
    }

    fn apply_judgment_id(&mut self, id: u64, judgment: Judgment, now: f64, source: HitSource) {
        let Some(circle) = self.circles.iter().find(|c| c.id == id).cloned() else {
            return;
        };
        self.last_hit_sound = Some(judgment);

        let collection = collection_multiplier(&self.save.map_records);
        let stars = self
            .map_session
            .as_ref()
            .map(|s| s.map.star_rating)
            .unwrap_or(1.0);
        let running_acc = self
            .map_session
            .as_ref()
            .map(|s| s.accuracy())
            .unwrap_or_else(|| self.accuracy());

        if judgment == Judgment::Miss {
            self.save.combo = 0;
            self.save.stats.misses += 1;
            if let Some(s) = self.map_session.as_mut() {
                s.map_combo = 0;
                s.map_misses += 1;
            }
            if source == HitSource::Auto {
                self.auto_live.record(judgment, 0.0, 16.0);
            }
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

        if let Some(s) = self.map_session.as_mut() {
            s.map_combo += 1;
            s.map_max_combo = s.map_max_combo.max(s.map_combo);
            match judgment {
                Judgment::Perfect => s.map_hits300 += 1,
                Judgment::Good => s.map_hits100 += 1,
                Judgment::Ok => s.map_hits50 += 1,
                Judgment::Miss => {}
            }
        }

        let u = &self.save.upgrades;
        let mut gained = judgment_base_pp(judgment)
            * (1.0 + upgrade_effect(UpgradeId::PpPerHit, u.pp_per_hit))
            * combo_multiplier(self.save.combo, u.combo_boost)
            * prestige_mult(self.save.prestige_rank)
            * collection;

        if self.mode == PlayMode::Map {
            gained *= map_hit_pp_scale(stars, running_acc);
        }

        match source {
            HitSource::Idle => gained *= 0.85,
            HitSource::Relax => gained *= relax_effectiveness(u.relax, stars),
            HitSource::Auto => gained *= auto_pp_mult(&self.save.auto_upgrades),
            HitSource::Human | HitSource::Expire => {}
        }

        gained = ((gained * 100.0).floor() / 100.0).max(1.0);

        self.save.pp += gained;
        self.save.total_pp_earned += gained;
        self.recent_pp.push((now, gained));
        if let Some(s) = self.map_session.as_mut() {
            s.map_pp += gained;
        }
        if source == HitSource::Auto {
            self.auto_live.record(judgment, gained, 16.0);
        }
        self.spawn_fx(&circle, judgment, gained, now);
    }

    fn finalize_map_results(&mut self) {
        let Some(session) = self.map_session.as_ref() else {
            return;
        };
        let key = session.map.key();
        let acc = session.accuracy();
        let has_sub = session.map_hits100 > 0 || session.map_hits50 > 0;
        let grade = Grade::from_accuracy(acc, session.map_misses, has_sub);
        let prev = self.save.map_records.get(&key).cloned();
        let was_first = prev.as_ref().map(|r| !r.first_cleared).unwrap_or(true);
        let first_bonus = if was_first {
            first_clear_bonus_pp(session.map.star_rating)
        } else {
            0.0
        };
        let grade_bonus = grade_clear_bonus_pp(grade, session.map.star_rating, session.map_pp);

        let bonus_total = first_bonus + grade_bonus;
        self.save.pp += bonus_total;
        self.save.total_pp_earned += bonus_total;

        let record = MapRecord {
            best_grade: prev
                .as_ref()
                .map(|r| r.best_grade.max(grade))
                .unwrap_or(grade),
            best_acc: prev
                .as_ref()
                .map(|r| r.best_acc.max(acc))
                .unwrap_or(acc),
            best_combo: prev
                .as_ref()
                .map(|r| r.best_combo.max(session.map_max_combo))
                .unwrap_or(session.map_max_combo),
            clears: prev.as_ref().map(|r| r.clears + 1).unwrap_or(1),
            first_cleared: true,
            total_pp_from_map: prev
                .as_ref()
                .map(|r| r.total_pp_from_map)
                .unwrap_or(0.0)
                + session.map_pp
                + bonus_total,
        };
        self.save.map_records.insert(key.clone(), record);

        self.pending_results = Some(MapResults {
            map_key: key,
            title: session.map.display_title(),
            version: session.map.version.clone(),
            stars: session.map.star_rating,
            accuracy: acc,
            max_combo: session.map_max_combo,
            grade,
            hits300: session.map_hits300,
            hits100: session.map_hits100,
            hits50: session.map_hits50,
            misses: session.map_misses,
            pp_earned: session.map_pp + bonus_total,
            first_clear_bonus: first_bonus,
            grade_bonus_pp: grade_bonus,
            was_first_clear: was_first,
        });
        self.persist();
    }

    fn spawn_fx(&mut self, circle: &HitCircle, judgment: Judgment, gained: f64, now: f64) {
        let color = judgment_color(judgment);
        let life = if judgment == Judgment::Miss {
            550.0
        } else {
            780.0
        };
        // Misses sit on the circle center (hit0 icon); hits float slightly above.
        let (px, py, scale) = if judgment == Judgment::Miss {
            (circle.x, circle.y, 1.35)
        } else {
            (
                circle.x,
                circle.y - 18.0,
                match judgment {
                    Judgment::Perfect => 1.35,
                    Judgment::Good => 1.15,
                    Judgment::Ok => 1.0,
                    Judgment::Miss => 1.05,
                },
            )
        };
        self.popups.push(Popup {
            x: px,
            y: py,
            text: judgment.label().into(),
            color,
            born: now,
            life,
            scale,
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
        // Hit ring only — no particle spray (keeps feel closer to stable/lazer).
        if judgment != Judgment::Miss {
            self.bursts.push(Burst {
                x: circle.x,
                y: circle.y,
                color,
                born: now,
                life: 420.0,
                radius: self.visual_radius_osu_current(),
            });
        }
    }

    pub fn accuracy(&self) -> f64 {
        use super::balance::accuracy_percent;
        if let Some(s) = &self.map_session {
            return s.accuracy();
        }
        let s = &self.save.stats;
        accuracy_percent(s.hits300, s.hits100, s.hits50, s.misses)
    }

    pub fn persist(&mut self) {
        persist_save(&mut self.save);
    }

    /// Blocking disk write — use on process exit only.
    pub fn persist_blocking(&mut self) {
        persist_save_blocking(&mut self.save);
    }

    pub fn try_buy(&mut self, id: UpgradeId) -> bool {
        if buy_upgrade(&mut self.save, id) {
            self.persist();
            true
        } else {
            false
        }
    }

    pub fn try_buy_auto(&mut self, id: UpgradeId) -> bool {
        if buy_auto_upgrade(&mut self.save, id) {
            self.persist();
            true
        } else {
            false
        }
    }

    pub fn try_unlock_map(&mut self, key: &str, stars: f64) -> bool {
        if is_map_unlocked(
            stars,
            key,
            self.save.prestige_rank,
            &self.save.unlocked_map_keys,
        ) {
            return true;
        }
        let cost = map_unlock_cost(stars);
        if self.save.pp < cost {
            return false;
        }
        self.save.pp -= cost;
        self.save.unlocked_map_keys.push(key.to_string());
        self.persist();
        true
    }

    pub fn map_gate_info(&self, key: &str, stars: f64) -> MapGateInfo {
        let unlocked = is_map_unlocked(
            stars,
            key,
            self.save.prestige_rank,
            &self.save.unlocked_map_keys,
        );
        MapGateInfo {
            unlocked,
            required_rank: required_rank_for_stars(stars),
            unlock_cost: map_unlock_cost(stars),
        }
    }

    pub fn try_prestige(&mut self) -> bool {
        if do_prestige(&mut self.save).is_some() {
            self.circles.clear();
            self.popups.clear();
            self.bursts.clear();
            self.note_queue.clear();
            self.seq = SequencerState::default();
            self.map_session = None;
            self.mode = PlayMode::Endless;
            self.persist();
            true
        } else {
            false
        }
    }

    pub fn clear_offline(&mut self) {
        self.pending_offline = None;
    }

    pub fn take_results(&mut self) -> Option<MapResults> {
        self.pending_results.take()
    }

    pub fn displayed_pps(&self) -> f64 {
        self.pp_smooth.max(estimate_pp_per_sec(
            &self.save.upgrades,
            self.save.prestige_rank,
            self.save.max_combo.max(5).min(30) as f64,
        ))
    }

    pub fn collection_mult(&self) -> f64 {
        collection_multiplier(&self.save.map_records)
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

    pub fn auto_upgrade_rows(&self) -> Vec<UpgradeRow> {
        AUTO_UPGRADES
            .iter()
            .map(|def| {
                let level = self.save.auto_upgrades.get(def.id);
                let cost = auto_upgrade_cost(def.id, level);
                let maxed = level >= def.max_level;
                UpgradeRow {
                    id: def.id,
                    name: def.name,
                    description: def.description,
                    level,
                    cost,
                    maxed,
                    affordable: can_buy_auto(&self.save, def.id),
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

    pub fn auto_cap(&self) -> f64 {
        auto_star_cap(&self.save.auto_upgrades)
    }

    pub fn playlist_slots(&self) -> usize {
        auto_playlist_slots(&self.save.auto_upgrades)
    }

    pub fn relax_unlocked(&self) -> bool {
        is_relax_unlocked(self.save.prestige_rank, self.save.total_pp_earned)
    }

    pub fn relax_unlock_rank(&self) -> PrestigeRank {
        RELAX_UNLOCK_RANK
    }

    pub fn toggle_relax(&mut self) {
        if !self.relax_unlocked() {
            self.relax_enabled = false;
            self.save.prefer_relax = false;
            self.persist();
            return;
        }
        self.relax_enabled = !self.relax_enabled;
        self.save.prefer_relax = self.relax_enabled;
        if self.relax_enabled && !self.save.seen_hints.relax {
            self.save.seen_hints.relax = true;
        }
        self.persist();
    }

    pub fn set_auto_enabled(&mut self, on: bool) {
        self.save.auto_enabled = on;
        if on && !self.save.seen_hints.auto {
            self.save.seen_hints.auto = true;
        }
        self.persist();
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HitSource {
    Human,
    Relax,
    Auto,
    Idle,
    Expire,
}

pub struct MapGateInfo {
    pub unlocked: bool,
    pub required_rank: PrestigeRank,
    pub unlock_cost: f64,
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

/// Fallback combo colours when no skin.ini is loaded (skin module owns the live palette).
#[allow(dead_code)]
pub const COMBO_COLORS: [[u8; 4]; 5] = [
    [56, 189, 248, 255],
    [232, 121, 249, 255],
    [52, 211, 153, 255],
    [251, 146, 60, 255],
    [129, 140, 248, 255],
];

#[cfg(test)]
mod hit_feel_tests {
    use super::*;
    use crate::game::types::HitCircle;

    fn push_circle(game: &mut Game, id: u64, x: f32, y: f32, hit_at: f64) {
        let miss = game.windows().miss;
        game.circles.push(HitCircle {
            id,
            base_x: x,
            base_y: y,
            x,
            y,
            hit_at,
            expire_at: hit_at + miss,
            hit: false,
            missed: false,
            stack_height: 0,
            combo_color: 0,
            combo_number: 1,
        });
    }

    #[test]
    fn hits_later_circle_under_cursor_without_global_note_lock() {
        let mut game = Game::new();
        game.relax_enabled = false;
        game.save.auto_enabled = false;
        game.cursor_x = 200.0;
        game.cursor_y = 200.0;
        push_circle(&mut game, 1, 100.0, 100.0, 1000.0); // earlier, not under cursor
        push_circle(&mut game, 2, 200.0, 200.0, 1100.0); // later, under cursor
        game.try_hit(1100.0);
        assert!(!game.circles[0].hit && !game.circles[0].missed);
        assert!(game.circles[1].hit);
    }

    #[test]
    fn prefers_earliest_among_circles_under_cursor() {
        let mut game = Game::new();
        game.relax_enabled = false;
        game.save.auto_enabled = false;
        game.cursor_x = 100.0;
        game.cursor_y = 100.0;
        push_circle(&mut game, 1, 100.0, 100.0, 1000.0);
        push_circle(&mut game, 2, 102.0, 100.0, 1050.0); // also under cursor, later
        game.try_hit(1000.0);
        assert!(game.circles[0].hit);
        assert!(!game.circles[1].hit && !game.circles[1].missed);
    }

    #[test]
    fn early_outside_miss_window_is_ignored() {
        let mut game = Game::new();
        game.relax_enabled = false;
        game.save.auto_enabled = false;
        game.cursor_x = 100.0;
        game.cursor_y = 100.0;
        push_circle(&mut game, 1, 100.0, 100.0, 1000.0);
        let miss = game.windows().miss;
        game.try_hit(1000.0 - miss - 10.0);
        assert!(!game.circles[0].hit && !game.circles[0].missed);
    }

    #[test]
    fn press_inside_miss_outside_50_is_miss() {
        let mut game = Game::new();
        game.relax_enabled = false;
        game.save.auto_enabled = false;
        game.cursor_x = 100.0;
        game.cursor_y = 100.0;
        push_circle(&mut game, 1, 100.0, 100.0, 1000.0);
        let ok = game.windows().ok;
        // Just outside 50 window, still inside miss.
        game.try_hit(1000.0 + ok + 5.0);
        assert!(game.circles[0].missed);
        assert!(!game.circles[0].hit);
    }

    #[test]
    fn perfect_window_registers_hit() {
        let mut game = Game::new();
        game.relax_enabled = false;
        game.save.auto_enabled = false;
        game.cursor_x = 100.0;
        game.cursor_y = 100.0;
        push_circle(&mut game, 1, 100.0, 100.0, 1000.0);
        game.try_hit(1000.0);
        assert!(game.circles[0].hit);
        assert!(!game.circles[0].missed);
    }

    #[test]
    fn map_mode_spawns_only_playable_osu_objects_with_combo_numbers() {
        use crate::beatmap::parse::parse_osu_str;
        use std::path::Path;

        const SAMPLE: &str = r#"osu file format v14
[General]
AudioFilename: song.mp3
AudioLeadIn: 0

[Metadata]
Title: Test
Artist: Artist
Creator: Mapper
Version: Easy
BeatmapID: 1
BeatmapSetID: 10

[Difficulty]
HPDrainRate:5
CircleSize:3
OverallDifficulty:4
ApproachRate:5
SliderMultiplier:1.4

[TimingPoints]
0,500,4,2,0,100,1,0

[HitObjects]
256,192,1000,1,0,0:0:0:0:
100,100,1500,2,0,B|200:100|300:150,1,150
256,192,3000,12,0,4000
"#;
        let map = parse_osu_str(SAMPLE, Path::new("test.osu")).unwrap();
        // Parser keeps tails/spinners for stars; gameplay must not spawn them.
        assert!(map.hit_objects.len() > 2);

        let mut game = Game::new();
        game.start_map(map);
        // Inside AR5 preempt of circle (t=1000) and slider head (t=1500); before expire.
        game.update(16.0, 400.0);

        assert_eq!(game.circles.len(), 2, "only circle + slider head");
        assert_eq!(game.circles[0].combo_number, 1);
        assert_eq!(game.circles[1].combo_number, 2);
        assert!(
            game.circles.iter().all(|c| !c.hit && !c.missed),
            "approach-window objects should still be live"
        );
        assert_eq!(game.mode, PlayMode::Map);
        assert!(game.note_queue.is_empty(), "endless patterns must not mix in");
    }

    #[test]
    fn map_stack_positions_frozen_after_first_appear() {
        use crate::beatmap::parse::parse_osu_str;
        use std::path::Path;

        const SAMPLE: &str = r#"
osu file format v14
[General]
AudioFilename: x.mp3
AudioLeadIn: 0
[Metadata]
Title:Stack
Artist:A
Creator:t
Version:x
[Difficulty]
HPDrainRate:5
CircleSize:4
OverallDifficulty:5
ApproachRate:5
SliderMultiplier:1.4
[TimingPoints]
0,500,4,2,0,100,1,0
[HitObjects]
100,100,1000,1,0,0:0:0:0:
100,100,1100,1,0,0:0:0:0:
100,100,1200,1,0,0:0:0:0:
"#;
        let map = parse_osu_str(SAMPLE, Path::new("stack.osu")).unwrap();
        let mut game = Game::new();
        game.start_map(map);
        // AR5 preempt 1200: note@1000 appears at -200. Stay before note@1100 (-100).
        game.update(16.0, -160.0);
        assert_eq!(game.circles.len(), 1);
        let first_pos = (game.circles[0].x, game.circles[0].y);
        // Later stack siblings enter approach — first note must not jump.
        game.update(16.0, 0.0);
        assert!(game.circles.len() >= 2);
        assert!(
            (game.circles[0].x - first_pos.0).abs() < 0.01
                && (game.circles[0].y - first_pos.1).abs() < 0.01,
            "visible note moved after siblings spawned"
        );
        // Stacked earliest note should already be offset from base at first appear.
        assert!(
            (first_pos.0 - 100.0).abs() > 0.5 || (first_pos.1 - 100.0).abs() > 0.5,
            "earliest stack note should be pre-offset before appear"
        );
    }
}

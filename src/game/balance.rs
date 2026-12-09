//! Playfeel / timing helpers. Economy numbers live in [super::economy].

use super::economy;
use super::types::{PrestigeRank, UpgradeId, Upgrades};

#[allow(unused_imports)] // Re-exports for callers / sibling agents.
pub use super::economy::{
    AUTO_UPGRADES, COMBO_MULT_PER_STACK, COMBO_SOFT_CAP, JUDGMENT_PP_100, JUDGMENT_PP_300,
    JUDGMENT_PP_50, PRESTIGE_ORDER, RELAX_PP_CAP, RELAX_PP_MULT_CAP, RELAX_UNLOCK_LIFETIME_PP,
    RELAX_UNLOCK_MIN_RANK_INDEX, RELAX_UNLOCK_RANK, UPGRADES, auto_pp_mult, auto_star_cap,
    auto_upgrade_cost, auto_upgrade_def, collection_multiplier, combo_multiplier,
    estimate_auto_pp_per_sec, first_clear_bonus_pp, grade_clear_bonus_pp, idle_efficiency,
    is_map_unlocked, is_relax_unlocked, judgment_base_pp, map_hit_pp_scale, map_unlock_cost,
    next_prestige, prestige_cost, prestige_mult, projected_active_pp_per_sec, relax_effectiveness,
    relax_pp_mult, relax_star_cap, required_rank_for_stars, upgrade_cost, upgrade_def,
    upgrade_effect,
};

pub const SAVE_VERSION: u32 = 4;
pub const PLAYFIELD_W: f32 = 512.0;
pub const PLAYFIELD_H: f32 = 384.0;

/// Fixed CS for hit circles (osu! Circle Size 4).
pub const FIXED_CS: f32 = 4.0;

/// Inset fraction when fitting the 512×384 playfield into the window.
pub const PLAYFIELD_MARGIN_FRAC: f32 = 0.08;

/// Skin cursor diameter in osu!pixels (stable-style; independent of CS).
pub const CURSOR_DIAMETER_OSU: f32 = 64.0;

/// CursorExpand press pulse (only when skin.ini allows it).
pub const CURSOR_EXPAND_FACTOR: f32 = 1.15;

/// Hard cap: cursor may never exceed this fraction of the playfield's short side.
/// Prevents a yellow-skin cursor from washing the whole window if scale units go wrong.
pub const CURSOR_MAX_PLAYFIELD_FRAC: f32 = 0.22;

/// Absolute screen-pixel ceiling (points) — belt-and-suspenders vs degenerate layouts.
pub const CURSOR_ABS_MAX_PX: f32 = 160.0;

/// osu! stable: r = 54.4 − 4.48 × CS (osu!pixels)
pub fn cs_radius_osu(cs: f32) -> f32 {
    54.4 - 4.48 * cs
}

/// Playfield scale implied by a laid-out play rect size (authoritative for sprite sizing).
pub fn playfield_scale_from_size(play_w: f32, play_h: f32) -> f32 {
    let sx = if play_w > 1.0 {
        play_w / PLAYFIELD_W
    } else {
        1.0
    };
    let sy = if play_h > 1.0 {
        play_h / PLAYFIELD_H
    } else {
        1.0
    };
    sx.min(sy).clamp(0.05, 8.0)
}

/// Screen-pixel diameter for the skin cursor.
///
/// Always CURSOR_DIAMETER_OSU × playfield_scale, with optional CursorExpand pulse,
/// then clamped so a mis-scaled playfield cannot blow the sprite up to window size
/// (BEBY Yellow Cursor's opaque core would otherwise read as a solid neon wash).
///
/// Pass the scale derived from the *same* play rect used for drawing so the first
/// frame cannot use a stale / unsettled `Game::scale`.
pub fn cursor_diameter_screen(
    playfield_scale: f32,
    play_short_side: f32,
    pressed: bool,
    cursor_expand: bool,
) -> f32 {
    let scale = playfield_scale.clamp(0.05, 8.0);
    let mut d = CURSOR_DIAMETER_OSU * scale;
    if pressed && cursor_expand {
        d *= CURSOR_EXPAND_FACTOR;
    }
    let max_d = (play_short_side * CURSOR_MAX_PLAYFIELD_FRAC)
        .max(8.0)
        .min(CURSOR_ABS_MAX_PX);
    d.clamp(8.0, max_d)
}

/// Trail sprite diameter derived from the cursor diameter (osu!-ish soft follow).
pub fn cursor_trail_diameter_screen(cursor_diameter: f32, life: f32) -> f32 {
    let life = life.clamp(0.0, 1.0);
    (cursor_diameter * (0.28 + 0.22 * life)).max(4.0)
}

/// CS4 radius in osu!pixels = 36.48
pub fn base_cs4_radius_osu() -> f32 {
    cs_radius_osu(FIXED_CS)
}

/// Scale factor used by lazer/stable for stack offset:
/// Scale = (1 - 0.7 * (CS - 5) / 5) / 2
pub fn cs_scale(cs: f32) -> f32 {
    (1.0 - 0.7 * (cs - 5.0) / 5.0) / 2.0
}

/// Per-stack visual offset in osu!pixels (up-left).
pub fn stack_offset_osu(stack_height: i32, cs: f32) -> (f32, f32) {
    let o = stack_height as f32 * cs_scale(cs) * -6.4;
    (o, o)
}

#[derive(Clone, Copy)]
pub struct HitWindow {
    /// |Δt| ≤ this → 300
    pub perfect: f64,
    /// |Δt| ≤ this → 100
    pub good: f64,
    /// |Δt| ≤ this → 50
    pub ok: f64,
    /// Stable HitWindowMiss (400 ms). Press inside miss but outside 50 → Miss;
    /// earlier than hit_at − miss → ignored. Object expires at hit_at + miss.
    pub miss: f64,
}

/// Fixed Overall Difficulty for hit windows (idle-friendly; still OD-formula).
pub const FIXED_OD: f64 = 6.0;

/// Approach circle starts at this scale and reaches 1.0 at hit time (lazer/stable).
pub const APPROACH_START_SCALE: f32 = 4.0;

pub const BASE_AR: f64 = 8.5;
pub const MAX_AR: f64 = 11.0;
#[allow(dead_code)] // Kept for feel agents / docs; upgrade table uses economy literals.
pub const AR_PER_LEVEL: f64 = 0.25;
pub const BASE_BPM: f64 = 128.0;
#[allow(dead_code)]
pub const BPM_PER_LEVEL: f64 = 6.0;
pub const MAX_ACTIVE_CIRCLES: usize = 16;
pub const STACK_LENIENCY: f64 = 0.7;
pub const STACK_DISTANCE: f32 = 3.0;

/// Visual radius always CS4; hit forgiveness can grow slightly via Hit Radius upgrade.
pub fn visual_radius_osu() -> f32 {
    base_cs4_radius_osu()
}

pub fn approach_rate(level: u32) -> f64 {
    (BASE_AR + upgrade_effect(UpgradeId::ApproachRate, level)).min(MAX_AR)
}

pub fn preempt_ms_from_ar(ar: f64) -> f64 {
    let a = ar.clamp(0.0, MAX_AR);
    if a < 5.0 {
        1200.0 + 600.0 * (5.0 - a) / 5.0
    } else if (a - 5.0).abs() < f64::EPSILON {
        1200.0
    } else {
        1200.0 - 750.0 * (a - 5.0) / 5.0
    }
}

/// osu! stable fade-in duration from AR (ms).
pub fn fade_in_ms_from_ar(ar: f64) -> f64 {
    let a = ar.clamp(0.0, MAX_AR);
    let ms = if a < 5.0 {
        800.0 + 400.0 * (5.0 - a) / 5.0
    } else {
        800.0 - 500.0 * (a - 5.0) / 5.0
    };
    ms.max(0.0)
}

pub fn approach_ms(level: u32) -> f64 {
    preempt_ms_from_ar(approach_rate(level))
}

pub fn current_bpm(tempo_level: u32) -> f64 {
    BASE_BPM + upgrade_effect(UpgradeId::Tempo, tempo_level)
}

/// Stable HitWindowMiss — fixed 400 ms half-window (osu!standard).
pub const HIT_WINDOW_MISS_MS: f64 = 400.0;

/// osu! stable OD hit windows (ms half-windows from hit time):
/// 300 = 80 − 6·OD, 100 = 140 − 8·OD, 50 = 200 − 10·OD, miss = 400.
pub fn hit_windows_for_od(od: f64) -> HitWindow {
    let od = od.clamp(0.0, 10.0);
    let perfect = 80.0 - 6.0 * od;
    let good = 140.0 - 8.0 * od;
    let ok = 200.0 - 10.0 * od;
    HitWindow {
        perfect,
        good,
        ok,
        miss: HIT_WINDOW_MISS_MS,
    }
}

pub fn hit_windows() -> HitWindow {
    hit_windows_for_od(FIXED_OD)
}

/// Accuracy % from cumulative judgments (osu!-style weighted).
pub fn accuracy_percent(hits300: u64, hits100: u64, hits50: u64, misses: u64) -> f64 {
    let total = hits300 + hits100 + hits50 + misses;
    if total == 0 {
        return 100.0;
    }
    let weighted = hits300 * 300 + hits100 * 100 + hits50 * 50;
    (weighted as f64) / (total as f64 * 300.0) * 100.0
}

pub fn estimate_pp_per_sec(u: &Upgrades, prestige: PrestigeRank, avg_combo: f64) -> f64 {
    let bpm = current_bpm(u.tempo);
    let density = 1.0 + (u.patterns as f64 * 0.12).min(1.4);
    let hits_per_sec = (bpm / 60.0) * 0.55 * density;
    let base = economy::JUDGMENT_PP_300
        * (1.0 + upgrade_effect(UpgradeId::PpPerHit, u.pp_per_hit))
        * prestige_mult(prestige)
        * combo_multiplier(avg_combo as u32, u.combo_boost);
    let ar = approach_rate(u.approach_rate);
    let quality = 0.72
        + (upgrade_effect(UpgradeId::CircleSize, u.circle_size) * 0.3).min(0.12)
        - ((ar - BASE_AR).max(0.0) * 0.02).min(0.06);
    let idle = idle_efficiency(u);
    let engage = (0.55 + idle * 0.5).min(1.0);
    hits_per_sec * base * quality * idle * engage
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::types::{Judgment, MapRecord};

    #[test]
    fn cs4_radius_matches_stable() {
        let r = base_cs4_radius_osu();
        assert!((r - 36.48).abs() < 0.01, "got {r}");
    }

    #[test]
    fn od6_hit_windows_match_stable() {
        let w = hit_windows_for_od(6.0);
        assert!((w.perfect - 44.0).abs() < 0.01);
        assert!((w.good - 92.0).abs() < 0.01);
        assert!((w.ok - 140.0).abs() < 0.01);
        assert!((w.miss - 400.0).abs() < 0.01);
    }

    #[test]
    fn preempt_and_fade_in_ar_breakpoints() {
        assert!((preempt_ms_from_ar(5.0) - 1200.0).abs() < 0.01);
        assert!((preempt_ms_from_ar(0.0) - 1800.0).abs() < 0.01);
        assert!((preempt_ms_from_ar(10.0) - 450.0).abs() < 0.01);
        assert!((fade_in_ms_from_ar(5.0) - 800.0).abs() < 0.01);
        assert!((fade_in_ms_from_ar(0.0) - 1200.0).abs() < 0.01);
        assert!((fade_in_ms_from_ar(10.0) - 300.0).abs() < 0.01);
    }

    #[test]
    fn accuracy_all_300s_is_100() {
        assert!((accuracy_percent(10, 0, 0, 0) - 100.0).abs() < 0.01);
    }

    #[test]
    fn accuracy_mixed_judgments() {
        let a = accuracy_percent(1, 1, 0, 0);
        assert!((a - 66.666).abs() < 0.01);
    }

    #[test]
    fn upgrade_def_covers_legacy_only() {
        assert!(upgrade_def(UpgradeId::PpPerHit).is_some());
        assert!(upgrade_def(UpgradeId::Autopilot).is_some());
        assert!(upgrade_def(UpgradeId::AutoAccuracy).is_none());
        assert!(upgrade_def(UpgradeId::AutoPlaylist).is_none());
        assert_eq!(UPGRADES.len(), 9);
    }

    #[test]
    fn required_rank_gates_by_stars() {
        assert_eq!(required_rank_for_stars(1.5), PrestigeRank::D);
        assert_eq!(required_rank_for_stars(2.5), PrestigeRank::C);
        assert_eq!(required_rank_for_stars(4.0), PrestigeRank::B);
        assert_eq!(required_rank_for_stars(5.0), PrestigeRank::A);
        assert_eq!(required_rank_for_stars(6.0), PrestigeRank::S);
        assert_eq!(required_rank_for_stars(7.0), PrestigeRank::Ss);
    }

    #[test]
    fn map_unlock_honors_rank_or_purchase() {
        assert!(is_map_unlocked(1.0, "a", PrestigeRank::D, &[]));
        assert!(!is_map_unlocked(5.0, "hard", PrestigeRank::D, &[]));
        assert!(is_map_unlocked(
            5.0,
            "hard",
            PrestigeRank::D,
            &["hard".into()]
        ));
        assert!(is_map_unlocked(5.0, "hard", PrestigeRank::A, &[]));
    }

    #[test]
    fn collection_and_relax_progression() {
        let mut records = std::collections::HashMap::new();
        records.insert(
            "m1".into(),
            MapRecord {
                first_cleared: true,
                clears: 1,
                ..Default::default()
            },
        );
        assert!((collection_multiplier(&records) - 1.01).abs() < 1e-9);
        assert!((relax_pp_mult(0) - economy::RELAX_PP_BASE).abs() < 1e-9);
        assert!(relax_pp_mult(20) <= economy::RELAX_PP_CAP + 1e-9);
        assert!(!is_relax_unlocked(PrestigeRank::D, RELAX_UNLOCK_LIFETIME_PP));
        assert!(!is_relax_unlocked(PrestigeRank::C, 0.0));
        assert!(is_relax_unlocked(PrestigeRank::C, RELAX_UNLOCK_LIFETIME_PP));
        assert!(is_relax_unlocked(PrestigeRank::B, RELAX_UNLOCK_LIFETIME_PP));
    }

    #[test]
    fn judgment_base_delegates_to_economy() {
        assert_eq!(judgment_base_pp(Judgment::Miss), 0.0);
        assert_eq!(judgment_base_pp(Judgment::Perfect), JUDGMENT_PP_300);
    }

    #[test]
    fn cursor_diameter_is_64_osu_times_scale() {
        // Typical ~1280×800 window → scale ≈ 1.7–2.1; cursor stays ~hitcircle-sized.
        let play_short = 512.0 * 2.0; // screen px short side of playfield at scale 2
        let d = cursor_diameter_screen(2.0, play_short, false, false);
        assert!((d - 128.0).abs() < 0.01);

        // CursorExpand only pulses on press.
        let idle = cursor_diameter_screen(2.0, play_short, false, true);
        let pressed = cursor_diameter_screen(2.0, play_short, true, true);
        let pressed_locked = cursor_diameter_screen(2.0, play_short, true, false);
        assert!((idle - 128.0).abs() < 0.01);
        assert!((pressed - 128.0 * CURSOR_EXPAND_FACTOR).abs() < 0.01);
        assert!((pressed_locked - 128.0).abs() < 0.01);
    }

    #[test]
    fn cursor_diameter_never_washes_playfield() {
        // Even with an absurd playfield_scale, hard-cap to a fraction of the playfield
        // and an absolute pixel ceiling (BEBY yellow core must never fill the window).
        let play_short = 900.0;
        let d = cursor_diameter_screen(200.0, play_short, true, true);
        assert!(d <= play_short * CURSOR_MAX_PLAYFIELD_FRAC + 0.01);
        assert!(d <= CURSOR_ABS_MAX_PX + 0.01);
        assert!(d >= 8.0);
        let from_rect = playfield_scale_from_size(1024.0, 768.0);
        assert!((from_rect - 2.0).abs() < 0.01);

        let trail = cursor_trail_diameter_screen(d, 1.0);
        assert!(trail < d);
        assert!(trail >= 4.0);
    }
}

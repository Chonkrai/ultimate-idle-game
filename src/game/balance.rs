//! Playfeel / timing helpers. Economy numbers live in [`super::economy`].

use super::economy;
use super::types::{PrestigeRank, UpgradeId, Upgrades};

#[allow(unused_imports)] // Re-exports for callers / sibling agents.
pub use super::economy::{
    AUTO_UPGRADES, COMBO_MULT_PER_STACK, COMBO_SOFT_CAP, JUDGMENT_PP_100, JUDGMENT_PP_300,
    JUDGMENT_PP_50, PRESTIGE_ORDER, RELAX_UNLOCK_LIFETIME_PP, RELAX_UNLOCK_MIN_RANK_INDEX,
    UPGRADES, auto_pp_mult, auto_star_cap, auto_upgrade_cost, auto_upgrade_def,
    collection_multiplier, combo_multiplier, estimate_auto_pp_per_sec, first_clear_bonus_pp,
    grade_clear_bonus_pp, idle_efficiency, is_map_unlocked, judgment_base_pp, map_hit_pp_scale,
    map_unlock_cost, next_prestige, prestige_cost, prestige_mult, projected_active_pp_per_sec,
    relax_effectiveness, relax_pp_mult, relax_star_cap, required_rank_for_stars, upgrade_cost,
    upgrade_def, upgrade_effect,
};

pub const SAVE_VERSION: u32 = 4;
pub const PLAYFIELD_W: f32 = 512.0;
pub const PLAYFIELD_H: f32 = 384.0;

/// Fixed CS for hit circles (osu! Circle Size 4).
pub const FIXED_CS: f32 = 4.0;

/// osu! wiki: r = (54.4 - 4.48 * CS) * 1.00041  (osu!pixels)
pub fn cs_radius_osu(cs: f32) -> f32 {
    (54.4 - 4.48 * cs) * 1.00041
}

/// CS4 radius in osu!pixels ≈ 36.495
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
    /// |Δt| ≤ this → 50; outside this window a press does nothing
    pub ok: f64,
    /// Object expires (miss) past hit_at + ok (same as HitWindow50 in lazer)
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
    } else {
        1200.0 - 750.0 * (a - 5.0) / 5.0
    }
}

pub fn approach_ms(level: u32) -> f64 {
    preempt_ms_from_ar(approach_rate(level))
}

pub fn current_bpm(tempo_level: u32) -> f64 {
    BASE_BPM + upgrade_effect(UpgradeId::Tempo, tempo_level)
}

/// osu! / lazer OD hit windows (ms half-windows from hit time):
/// 300 = 80 − 6·OD, 100 = 140 − 8·OD, 50 = 200 − 10·OD.
pub fn hit_windows_for_od(od: f64) -> HitWindow {
    let od = od.clamp(0.0, 10.0);
    let perfect = 80.0 - 6.0 * od;
    let good = 140.0 - 8.0 * od;
    let ok = 200.0 - 10.0 * od;
    HitWindow {
        perfect,
        good,
        ok,
        miss: ok,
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
    fn cs4_radius_matches_wiki() {
        let r = base_cs4_radius_osu();
        assert!((r - 36.495).abs() < 0.02, "got {r}");
    }

    #[test]
    fn od6_hit_windows_match_wiki() {
        let w = hit_windows_for_od(6.0);
        assert!((w.perfect - 44.0).abs() < 0.01);
        assert!((w.good - 92.0).abs() < 0.01);
        assert!((w.ok - 140.0).abs() < 0.01);
        assert!((w.miss - w.ok).abs() < 0.01);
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
    }

    #[test]
    fn judgment_base_delegates_to_economy() {
        assert_eq!(judgment_base_pp(Judgment::Miss), 0.0);
        assert_eq!(judgment_base_pp(Judgment::Perfect), JUDGMENT_PP_300);
    }
}

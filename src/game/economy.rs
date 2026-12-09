//! Central economy / progression balance.
//!
//! All unlock costs, PP curves, prestige gates, Relax/Auto caps, and upgrade
//! price tables live here so feel/timing code can stay out of balance tuning.
//!
//! Relax UI agents: import the `RELAX_UNLOCK_*` and `relax_star_cap` /
//! `relax_pp_mult` / `relax_effectiveness` symbols — do not hardcode numbers.

use super::types::{
    AutoUpgrades, Grade, Judgment, MapRecord, PrestigeRank, UpgradeDef, UpgradeId, Upgrades,
};

// ---------------------------------------------------------------------------
// Judgment base PP
// ---------------------------------------------------------------------------

pub const JUDGMENT_PP_300: f64 = 10.0;
pub const JUDGMENT_PP_100: f64 = 4.0;
pub const JUDGMENT_PP_50: f64 = 1.25;

// ---------------------------------------------------------------------------
// Prestige
// ---------------------------------------------------------------------------

pub const PRESTIGE_ORDER: [PrestigeRank; 6] = [
    PrestigeRank::D,
    PrestigeRank::C,
    PrestigeRank::B,
    PrestigeRank::A,
    PrestigeRank::S,
    PrestigeRank::Ss,
];

/// Lifetime-PP thresholds to promote *from* each rank (D→C costs PRESTIGE_COST_D, …).
pub const PRESTIGE_COST_D: f64 = 5_000.0;
pub const PRESTIGE_COST_C: f64 = 28_000.0;
pub const PRESTIGE_COST_B: f64 = 140_000.0;
pub const PRESTIGE_COST_A: f64 = 750_000.0;
pub const PRESTIGE_COST_S: f64 = 4_000_000.0;

pub const PRESTIGE_MULT_D: f64 = 1.0;
pub const PRESTIGE_MULT_C: f64 = 1.5;
pub const PRESTIGE_MULT_B: f64 = 2.25;
pub const PRESTIGE_MULT_A: f64 = 3.5;
pub const PRESTIGE_MULT_S: f64 = 5.5;
pub const PRESTIGE_MULT_SS: f64 = 9.0;

pub fn prestige_mult(rank: PrestigeRank) -> f64 {
    match rank {
        PrestigeRank::D => PRESTIGE_MULT_D,
        PrestigeRank::C => PRESTIGE_MULT_C,
        PrestigeRank::B => PRESTIGE_MULT_B,
        PrestigeRank::A => PRESTIGE_MULT_A,
        PrestigeRank::S => PRESTIGE_MULT_S,
        PrestigeRank::Ss => PRESTIGE_MULT_SS,
    }
}

pub fn prestige_cost(rank: PrestigeRank) -> f64 {
    match rank {
        PrestigeRank::D => PRESTIGE_COST_D,
        PrestigeRank::C => PRESTIGE_COST_C,
        PrestigeRank::B => PRESTIGE_COST_B,
        PrestigeRank::A => PRESTIGE_COST_A,
        PrestigeRank::S => PRESTIGE_COST_S,
        PrestigeRank::Ss => f64::INFINITY,
    }
}

pub fn next_prestige(rank: PrestigeRank) -> Option<PrestigeRank> {
    let i = PRESTIGE_ORDER.iter().position(|&r| r == rank)?;
    PRESTIGE_ORDER.get(i + 1).copied()
}

// ---------------------------------------------------------------------------
// Star → free unlock rank gates
// ---------------------------------------------------------------------------

pub const STAR_GATE_D: f64 = 2.0;
pub const STAR_GATE_C: f64 = 3.0;
pub const STAR_GATE_B: f64 = 4.5;
pub const STAR_GATE_A: f64 = 5.5;
pub const STAR_GATE_S: f64 = 6.5;

/// Rank required to play a star rating without buying an unlock.
pub fn required_rank_for_stars(stars: f64) -> PrestigeRank {
    if stars < STAR_GATE_D {
        PrestigeRank::D
    } else if stars < STAR_GATE_C {
        PrestigeRank::C
    } else if stars < STAR_GATE_B {
        PrestigeRank::B
    } else if stars < STAR_GATE_A {
        PrestigeRank::A
    } else if stars < STAR_GATE_S {
        PrestigeRank::S
    } else {
        PrestigeRank::Ss
    }
}

// ---------------------------------------------------------------------------
// Map unlock costs (exponential in ★)
// ---------------------------------------------------------------------------

/// `floor(MAP_UNLOCK_BASE * MAP_UNLOCK_GROWTH.powf(stars))`
pub const MAP_UNLOCK_BASE: f64 = 120.0;
/// ~2.45× per extra star → steep late-game buy-ins.
pub const MAP_UNLOCK_GROWTH: f64 = 2.45;

pub fn map_unlock_cost(stars: f64) -> f64 {
    let s = stars.max(0.5);
    (MAP_UNLOCK_BASE * MAP_UNLOCK_GROWTH.powf(s)).floor()
}

pub fn is_map_unlocked(
    stars: f64,
    key: &str,
    rank: PrestigeRank,
    unlocked_keys: &[String],
) -> bool {
    if unlocked_keys.iter().any(|k| k == key) {
        return true;
    }
    rank.index() >= required_rank_for_stars(stars).index()
}

// ---------------------------------------------------------------------------
// Map PP scaling — stars grow superlinearly; accuracy is heavily weighted
// ---------------------------------------------------------------------------

/// `MAP_PP_STAR_OFFSET + MAP_PP_STAR_COEFF * stars.powf(MAP_PP_STAR_EXP)`
pub const MAP_PP_STAR_OFFSET: f64 = 0.35;
pub const MAP_PP_STAR_COEFF: f64 = 0.22;
pub const MAP_PP_STAR_EXP: f64 = 1.55;

/// Accuracy factor = floor + (1-floor) * acc^power  (acc in 0..1).
pub const MAP_PP_ACC_FLOOR: f64 = 0.12;
pub const MAP_PP_ACC_POWER: f64 = 3.4;

/// Per-hit PP scale from map stars + running accuracy (%).
pub fn map_hit_pp_scale(stars: f64, accuracy_pct: f64) -> f64 {
    let star = (MAP_PP_STAR_OFFSET + MAP_PP_STAR_COEFF * stars.max(0.5).powf(MAP_PP_STAR_EXP)).max(0.4);
    let acc = (accuracy_pct / 100.0).clamp(0.0, 1.0);
    let acc_factor = MAP_PP_ACC_FLOOR + (1.0 - MAP_PP_ACC_FLOOR) * acc.powf(MAP_PP_ACC_POWER);
    star * acc_factor
}

// ---------------------------------------------------------------------------
// Clear bonuses
// ---------------------------------------------------------------------------

pub const FIRST_CLEAR_BASE_PP: f64 = 35.0;
pub const FIRST_CLEAR_PER_STAR_PP: f64 = 42.0;
pub const GRADE_BONUS_STAR_WEIGHT: f64 = 8.0;

pub fn first_clear_bonus_pp(stars: f64) -> f64 {
    (FIRST_CLEAR_BASE_PP + stars * FIRST_CLEAR_PER_STAR_PP).floor()
}

pub fn grade_clear_bonus_pp(grade: Grade, stars: f64, base_pp: f64) -> f64 {
    let mult = grade.bonus_mult();
    ((base_pp * (mult - 1.0)) + stars * GRADE_BONUS_STAR_WEIGHT * (mult - 1.0))
        .max(0.0)
        .floor()
}

// ---------------------------------------------------------------------------
// Collection
// ---------------------------------------------------------------------------

pub const COLLECTION_PP_PER_MAP: f64 = 0.01;
pub const COLLECTION_SOFT_CAP: f64 = 0.5;

pub fn collection_multiplier(records: &std::collections::HashMap<String, MapRecord>) -> f64 {
    let cleared = records
        .values()
        .filter(|r| r.first_cleared || r.clears > 0)
        .count() as f64;
    1.0 + (cleared * COLLECTION_PP_PER_MAP).min(COLLECTION_SOFT_CAP)
}

// ---------------------------------------------------------------------------
// Combo (economy multiplier)
// ---------------------------------------------------------------------------

pub const COMBO_MULT_PER_STACK: f64 = 0.02;
pub const COMBO_SOFT_CAP: f64 = 50.0;

// ---------------------------------------------------------------------------
// Relax — unlock thresholds (for Relax UI agent) + PP / star caps
// ---------------------------------------------------------------------------

/// Lifetime PP required before Relax may be enabled (combined with rank gate).
pub const RELAX_UNLOCK_LIFETIME_PP: f64 = 2_500.0;
/// Minimum prestige rank index (D=0) before Relax unlocks — Rank C (first prestige).
pub const RELAX_UNLOCK_MIN_RANK_INDEX: u8 = 1;
/// Convenience rank constant for UI ("Unlocks at Rank C").
pub const RELAX_UNLOCK_RANK: PrestigeRank = PrestigeRank::C;

/// Base PP retained at Relax mastery 0.
pub const RELAX_PP_BASE: f64 = 0.42;
pub const RELAX_PP_PER_LEVEL: f64 = 0.04;
pub const RELAX_PP_CAP: f64 = 0.78;
/// Alias used by Relax mastery blurbs / older call sites.
pub const RELAX_PP_MULT_CAP: f64 = RELAX_PP_CAP;

/// Rank C + lifetime PP gate (keeps Relax UI agent + economy soft-cap together).
pub fn is_relax_unlocked(rank: PrestigeRank, total_pp_earned: f64) -> bool {
    rank.index() >= u32::from(RELAX_UNLOCK_MIN_RANK_INDEX)
        && total_pp_earned >= RELAX_UNLOCK_LIFETIME_PP
}

/// Star rating Relax can farm efficiently at mastery 0.
pub const RELAX_STAR_BASE_CAP: f64 = 2.0;
pub const RELAX_STAR_PER_LEVEL: f64 = 0.45;
/// Extra PP bleed per ★ over the Relax cap.
pub const RELAX_OVER_CAP_PENALTY_PER_STAR: f64 = 0.18;
pub const RELAX_OVER_CAP_FLOOR: f64 = 0.12;

pub fn relax_star_cap(relax_level: u32) -> f64 {
    RELAX_STAR_BASE_CAP + relax_level as f64 * RELAX_STAR_PER_LEVEL
}

/// Relax: starts at RELAX_PP_BASE; mastery raises toward RELAX_PP_CAP.
pub fn relax_pp_mult(relax_level: u32) -> f64 {
    (RELAX_PP_BASE + RELAX_PP_PER_LEVEL * relax_level as f64).min(RELAX_PP_CAP)
}

/// Combined Relax reward factor for a map (mastery PP × over-cap bleed).
pub fn relax_effectiveness(relax_level: u32, map_stars: f64) -> f64 {
    let base = relax_pp_mult(relax_level);
    let over = (map_stars - relax_star_cap(relax_level)).max(0.0);
    if over <= 0.0 {
        return base;
    }
    let penalty = (1.0 - over * RELAX_OVER_CAP_PENALTY_PER_STAR).max(RELAX_OVER_CAP_FLOOR);
    base * penalty
}

// ---------------------------------------------------------------------------
// Auto — star caps + PP mult + over-cap combat
// ---------------------------------------------------------------------------

pub const AUTO_STAR_BASE_CAP: f64 = 1.25;
pub const AUTO_STAR_PER_DIFF_LEVEL: f64 = 0.28;
pub const AUTO_PP_BASE: f64 = 0.32;
pub const AUTO_PP_PER_ACC: f64 = 0.012;
pub const AUTO_PP_PER_REL: f64 = 0.008;
pub const AUTO_PP_CAP: f64 = 0.68;
pub const AUTO_OVER_CAP_MISS_PER_STAR: f64 = 0.18;
pub const AUTO_OVER_CAP_ACC_PENALTY: f64 = 0.12;
pub const AUTO_OFFLINE_RATE_SCALE: f64 = 0.5;

pub fn auto_star_cap(u: &AutoUpgrades) -> f64 {
    AUTO_STAR_BASE_CAP + u.difficulty_cap as f64 * AUTO_STAR_PER_DIFF_LEVEL
}

pub fn auto_pp_mult(u: &AutoUpgrades) -> f64 {
    (AUTO_PP_BASE + u.accuracy as f64 * AUTO_PP_PER_ACC + u.reliability as f64 * AUTO_PP_PER_REL)
        .min(AUTO_PP_CAP)
}

// ---------------------------------------------------------------------------
// Legacy + Auto upgrade tables (all prices / growth here)
// ---------------------------------------------------------------------------

pub const UPGRADES: [UpgradeDef; 9] = [
    UpgradeDef {
        id: UpgradeId::PpPerHit,
        name: "PP Gain",
        description: "+15% PP per hit",
        base_cost: 25.0,
        cost_growth: 1.45,
        max_level: 50,
        effect_per_level: 0.15,
    },
    UpgradeDef {
        id: UpgradeId::CircleSize,
        name: "Hit Radius",
        description: "+6% effective hit radius (visual stays CS4)",
        base_cost: 40.0,
        cost_growth: 1.5,
        max_level: 25,
        effect_per_level: 0.06,
    },
    UpgradeDef {
        id: UpgradeId::ApproachRate,
        name: "Approach Rate",
        description: "+0.25 AR (faster approach)",
        base_cost: 60.0,
        cost_growth: 1.55,
        max_level: 10,
        effect_per_level: 0.25,
    },
    UpgradeDef {
        id: UpgradeId::Tempo,
        name: "Tempo",
        description: "+6 BPM",
        base_cost: 80.0,
        cost_growth: 1.5,
        max_level: 30,
        effect_per_level: 6.0,
    },
    UpgradeDef {
        id: UpgradeId::Patterns,
        name: "Patterns",
        description: "Unlock bursts, triples, streams",
        base_cost: 120.0,
        cost_growth: 1.65,
        max_level: 12,
        effect_per_level: 1.0,
    },
    UpgradeDef {
        id: UpgradeId::ComboBoost,
        name: "Combo Power",
        description: "+20% combo multiplier strength",
        base_cost: 100.0,
        cost_growth: 1.6,
        max_level: 20,
        effect_per_level: 0.2,
    },
    UpgradeDef {
        id: UpgradeId::Auto,
        name: "Auto",
        description: "Idle auto-hitter at 35% efficiency",
        base_cost: 500.0,
        cost_growth: 2.2,
        max_level: 10,
        effect_per_level: 0.35,
    },
    UpgradeDef {
        id: UpgradeId::Relax,
        name: "Relax Mastery",
        description: "Reduce Relax PP penalty (−4% penalty / lv) + ★ cap",
        base_cost: 200.0,
        cost_growth: 1.6,
        max_level: 10,
        effect_per_level: RELAX_PP_PER_LEVEL,
    },
    UpgradeDef {
        id: UpgradeId::Autopilot,
        name: "Autopilot",
        description: "Idle cursor assist at 20% efficiency",
        base_cost: 8_000.0,
        cost_growth: 2.6,
        max_level: 6,
        effect_per_level: 0.2,
    },
];

pub const AUTO_UPGRADES: [UpgradeDef; 5] = [
    UpgradeDef {
        id: UpgradeId::AutoAccuracy,
        name: "Auto Accuracy",
        description: "Tighter timing → more 300s",
        base_cost: 400.0,
        cost_growth: 1.55,
        max_level: 20,
        effect_per_level: 0.04,
    },
    UpgradeDef {
        id: UpgradeId::AutoReliability,
        name: "Auto Reliability",
        description: "Lower miss chance",
        base_cost: 500.0,
        cost_growth: 1.6,
        max_level: 20,
        effect_per_level: 0.035,
    },
    UpgradeDef {
        id: UpgradeId::AutoAim,
        name: "Auto Aim",
        description: "Smoother, more precise cursor",
        base_cost: 450.0,
        cost_growth: 1.55,
        max_level: 20,
        effect_per_level: 0.05,
    },
    UpgradeDef {
        id: UpgradeId::AutoDiffCap,
        name: "Auto Diff Cap",
        description: "+0.28★ Auto can handle",
        base_cost: 900.0,
        cost_growth: 1.75,
        max_level: 25,
        effect_per_level: AUTO_STAR_PER_DIFF_LEVEL,
    },
    UpgradeDef {
        id: UpgradeId::AutoPlaylist,
        name: "Auto Playlist",
        description: "+1 map in Auto queue",
        base_cost: 1_200.0,
        cost_growth: 1.85,
        max_level: 10,
        effect_per_level: 1.0,
    },
];

pub fn upgrade_def(id: UpgradeId) -> Option<&'static UpgradeDef> {
    UPGRADES.iter().find(|u| u.id == id)
}

pub fn upgrade_cost(id: UpgradeId, level: u32) -> f64 {
    let def = upgrade_def(id).expect("legacy upgrade");
    (def.base_cost * def.cost_growth.powi(level as i32)).floor()
}

pub fn upgrade_effect(id: UpgradeId, level: u32) -> f64 {
    if level == 0 {
        0.0
    } else {
        upgrade_def(id).expect("legacy upgrade").effect_per_level * level as f64
    }
}

pub fn auto_upgrade_def(id: UpgradeId) -> Option<&'static UpgradeDef> {
    AUTO_UPGRADES.iter().find(|u| u.id == id)
}

pub fn auto_upgrade_cost(id: UpgradeId, level: u32) -> f64 {
    let def = auto_upgrade_def(id).expect("auto upgrade");
    (def.base_cost * def.cost_growth.powi(level as i32)).floor()
}

pub fn judgment_base_pp(j: Judgment) -> f64 {
    match j {
        Judgment::Perfect => JUDGMENT_PP_300,
        Judgment::Good => JUDGMENT_PP_100,
        Judgment::Ok => JUDGMENT_PP_50,
        Judgment::Miss => 0.0,
    }
}

pub fn combo_multiplier(combo: u32, combo_boost_level: u32) -> f64 {
    let strength =
        COMBO_MULT_PER_STACK * (1.0 + upgrade_effect(UpgradeId::ComboBoost, combo_boost_level));
    let c = combo as f64;
    let soft = c.min(COMBO_SOFT_CAP) + (1.0 + (c - COMBO_SOFT_CAP).max(0.0)).log2();
    1.0 + soft * strength
}

pub fn idle_efficiency(u: &Upgrades) -> f64 {
    let a = if u.auto > 0 {
        upgrade_effect(UpgradeId::Auto, u.auto).min(0.95)
    } else {
        0.0
    };
    let r = if u.relax > 0 {
        upgrade_effect(UpgradeId::Relax, u.relax).min(0.9)
    } else {
        0.0
    };
    let p = if u.autopilot > 0 {
        upgrade_effect(UpgradeId::Autopilot, u.autopilot).min(0.85)
    } else {
        0.0
    };
    let stacked = 1.0 - (1.0 - a) * (1.0 - r) * (1.0 - p);
    stacked.min(0.92)
}

/// Offline Auto rate: simulated Auto farming on average playlist difficulty.
pub fn estimate_auto_pp_per_sec(
    auto: &AutoUpgrades,
    prestige: PrestigeRank,
    collection: f64,
    avg_stars: f64,
) -> f64 {
    let cap = auto_star_cap(auto);
    let playable = avg_stars.min(cap).max(1.0);
    let over = (avg_stars - cap).max(0.0);
    let over_mult = (1.0 - over * 0.22).clamp(0.15, 1.0);
    let hit_rate = 2.2 + auto.aim as f64 * 0.08;
    let quality = 0.45 + auto.accuracy as f64 * 0.02;
    let reliability = 1.0 - (0.28 - auto.reliability as f64 * 0.03).clamp(0.05, 0.6);
    let farm_acc = (80.0 + auto.accuracy as f64 - over * 8.0).clamp(40.0, 98.0);
    JUDGMENT_PP_300
        * map_hit_pp_scale(playable, farm_acc)
        * auto_pp_mult(auto)
        * prestige_mult(prestige)
        * collection
        * hit_rate
        * quality
        * reliability
        * AUTO_OFFLINE_RATE_SCALE
        * over_mult
}

/// Rough active PP/s used for progression projections (balance table).
#[allow(dead_code)]
pub fn projected_active_pp_per_sec(
    prestige: PrestigeRank,
    stars: f64,
    accuracy_pct: f64,
    upgrades_pp_level: u32,
    avg_combo: u32,
) -> f64 {
    // ~2.4 hits/s on a typical map density.
    let hits = 2.4;
    hits
        * JUDGMENT_PP_300
        * (1.0 + upgrade_effect(UpgradeId::PpPerHit, upgrades_pp_level))
        * combo_multiplier(avg_combo, 0)
        * prestige_mult(prestige)
        * map_hit_pp_scale(stars, accuracy_pct)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unlock_costs_grow_steeply() {
        let c2 = map_unlock_cost(2.0);
        let c4 = map_unlock_cost(4.0);
        let c6 = map_unlock_cost(6.0);
        let c8 = map_unlock_cost(8.0);
        assert!(c4 > c2 * 4.0, "4★ should be >> 2★ ({c4} vs {c2})");
        assert!(c6 > c4 * 4.0, "6★ should be >> 4★ ({c6} vs {c4})");
        assert!(c8 > c6 * 4.0, "8★ should be >> 6★ ({c8} vs {c6})");
        // Old curve was 250*s^1.6 → 7★ ≈ 5.6k; new must be much higher.
        assert!(map_unlock_cost(7.0) > 50_000.0);
    }

    #[test]
    fn clean_mid_beats_sloppy_hard() {
        let clean4 = map_hit_pp_scale(4.0, 98.0);
        let sloppy6 = map_hit_pp_scale(6.0, 72.0);
        assert!(
            clean4 > sloppy6,
            "clean 4★ ({clean4}) should beat sloppy 6★ ({sloppy6})"
        );
    }

    #[test]
    fn accuracy_heavily_weighted() {
        let high = map_hit_pp_scale(5.0, 99.0);
        let mid = map_hit_pp_scale(5.0, 90.0);
        let low = map_hit_pp_scale(5.0, 75.0);
        assert!(high / mid > 1.25);
        assert!(mid / low > 1.4);
    }

    #[test]
    fn relax_cannot_efficiently_farm_over_cap() {
        let lv0 = relax_effectiveness(0, 6.0);
        let lv0_ok = relax_effectiveness(0, 2.0);
        assert!(lv0 < lv0_ok * 0.45);
        let lv10 = relax_effectiveness(10, 6.5);
        assert!(lv10 > relax_pp_mult(10) * 0.9); // at/under cap
        assert!(relax_star_cap(10) >= 6.0);
    }

    #[test]
    fn auto_star_cap_scales_with_diff_upgrade() {
        let low = AutoUpgrades {
            difficulty_cap: 0,
            ..Default::default()
        };
        let mid = AutoUpgrades {
            difficulty_cap: 10,
            ..Default::default()
        };
        assert!((auto_star_cap(&low) - AUTO_STAR_BASE_CAP).abs() < 1e-9);
        assert!(auto_star_cap(&mid) < 5.0);
        assert!(auto_star_cap(&AutoUpgrades {
            difficulty_cap: 25,
            ..Default::default()
        }) < 9.0);
    }

    #[test]
    fn judgment_miss_is_zero_and_300_top() {
        assert_eq!(judgment_base_pp(Judgment::Miss), 0.0);
        assert!(judgment_base_pp(Judgment::Perfect) > judgment_base_pp(Judgment::Good));
        assert!(judgment_base_pp(Judgment::Good) > judgment_base_pp(Judgment::Ok));
    }

    #[test]
    fn projected_pp_grows_with_stars_and_rank() {
        let low = projected_active_pp_per_sec(PrestigeRank::D, 2.0, 95.0, 0, 20);
        let high = projected_active_pp_per_sec(PrestigeRank::A, 5.0, 95.0, 10, 40);
        assert!(high > low * 3.0, "high {high} vs low {low}");
    }
}

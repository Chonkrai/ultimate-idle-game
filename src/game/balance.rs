use super::types::{Judgment, PrestigeRank, UpgradeDef, UpgradeId, Upgrades};

pub const SAVE_VERSION: u32 = 3;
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

pub const JUDGMENT_PP_300: f64 = 10.0;
pub const JUDGMENT_PP_100: f64 = 5.0;
pub const JUDGMENT_PP_50: f64 = 2.0;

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
pub const AR_PER_LEVEL: f64 = 0.25;
pub const BASE_BPM: f64 = 128.0;
pub const BPM_PER_LEVEL: f64 = 6.0;
pub const MAX_ACTIVE_CIRCLES: usize = 16;
pub const COMBO_MULT_PER_STACK: f64 = 0.02;
pub const COMBO_SOFT_CAP: f64 = 50.0;
pub const STACK_LENIENCY: f64 = 0.7;
pub const STACK_DISTANCE: f32 = 3.0;

pub const PRESTIGE_ORDER: [PrestigeRank; 6] = [
    PrestigeRank::D,
    PrestigeRank::C,
    PrestigeRank::B,
    PrestigeRank::A,
    PrestigeRank::S,
    PrestigeRank::Ss,
];

pub fn prestige_mult(rank: PrestigeRank) -> f64 {
    match rank {
        PrestigeRank::D => 1.0,
        PrestigeRank::C => 1.5,
        PrestigeRank::B => 2.25,
        PrestigeRank::A => 3.5,
        PrestigeRank::S => 5.5,
        PrestigeRank::Ss => 9.0,
    }
}

pub fn prestige_cost(rank: PrestigeRank) -> f64 {
    match rank {
        PrestigeRank::D => 5_000.0,
        PrestigeRank::C => 25_000.0,
        PrestigeRank::B => 120_000.0,
        PrestigeRank::A => 600_000.0,
        PrestigeRank::S => 3_000_000.0,
        PrestigeRank::Ss => f64::INFINITY,
    }
}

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
        effect_per_level: AR_PER_LEVEL,
    },
    UpgradeDef {
        id: UpgradeId::Tempo,
        name: "Tempo",
        description: "+6 BPM",
        base_cost: 80.0,
        cost_growth: 1.5,
        max_level: 30,
        effect_per_level: BPM_PER_LEVEL,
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
        name: "Relax",
        description: "Idle helper at 25% efficiency",
        base_cost: 2_000.0,
        cost_growth: 2.4,
        max_level: 8,
        effect_per_level: 0.25,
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

pub fn upgrade_def(id: UpgradeId) -> &'static UpgradeDef {
    UPGRADES.iter().find(|u| u.id == id).expect("upgrade")
}

pub fn upgrade_cost(id: UpgradeId, level: u32) -> f64 {
    let def = upgrade_def(id);
    (def.base_cost * def.cost_growth.powi(level as i32)).floor()
}

pub fn upgrade_effect(id: UpgradeId, level: u32) -> f64 {
    if level == 0 {
        0.0
    } else {
        upgrade_def(id).effect_per_level * level as f64
    }
}

pub fn next_prestige(rank: PrestigeRank) -> Option<PrestigeRank> {
    let i = PRESTIGE_ORDER.iter().position(|&r| r == rank)?;
    PRESTIGE_ORDER.get(i + 1).copied()
}

pub fn combo_multiplier(combo: u32, combo_boost_level: u32) -> f64 {
    let strength = COMBO_MULT_PER_STACK * (1.0 + upgrade_effect(UpgradeId::ComboBoost, combo_boost_level));
    let c = combo as f64;
    let soft = c.min(COMBO_SOFT_CAP) + (1.0 + (c - COMBO_SOFT_CAP).max(0.0)).log2();
    1.0 + soft * strength
}

/// Visual radius always CS4; hit forgiveness can grow slightly via Hit Radius upgrade.
pub fn visual_radius_osu() -> f32 {
    base_cs4_radius_osu()
}

pub fn hit_radius_osu(circle_size_level: u32) -> f32 {
    visual_radius_osu() * (1.0 + upgrade_effect(UpgradeId::CircleSize, circle_size_level) as f32)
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

pub fn judgment_base_pp(j: Judgment) -> f64 {
    match j {
        Judgment::Perfect => JUDGMENT_PP_300,
        Judgment::Good => JUDGMENT_PP_100,
        Judgment::Ok => JUDGMENT_PP_50,
        Judgment::Miss => 0.0,
    }
}

pub fn estimate_pp_per_sec(
    u: &Upgrades,
    prestige: PrestigeRank,
    avg_combo: f64,
) -> f64 {
    let bpm = current_bpm(u.tempo);
    let density = 1.0 + (u.patterns as f64 * 0.12).min(1.4);
    let hits_per_sec = (bpm / 60.0) * 0.55 * density;
    let base = JUDGMENT_PP_300
        * (1.0 + upgrade_effect(UpgradeId::PpPerHit, u.pp_per_hit))
        * prestige_mult(prestige)
        * combo_multiplier(avg_combo as u32, u.combo_boost);
    let ar = approach_rate(u.approach_rate);
    let quality = 0.72 + (upgrade_effect(UpgradeId::CircleSize, u.circle_size) * 0.3).min(0.12)
        - ((ar - BASE_AR).max(0.0) * 0.02).min(0.06);
    let idle = idle_efficiency(u);
    let engage = (0.55 + idle * 0.5).min(1.0);
    hits_per_sec * base * quality * idle * engage
}

#[cfg(test)]
mod tests {
    use super::*;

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
        // 1×300 + 1×100 → (300+100)/(2*300) = 66.666...
        let a = accuracy_percent(1, 1, 0, 0);
        assert!((a - 66.666).abs() < 0.01);
    }
}

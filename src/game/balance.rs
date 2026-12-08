use super::types::{
    Grade, Judgment, MapRecord, PrestigeRank, UpgradeDef, UpgradeId, Upgrades,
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

/// osu! stable: r = 54.4 − 4.48 × CS (osu!pixels)
pub fn cs_radius_osu(cs: f32) -> f32 {
    54.4 - 4.48 * cs
}

/// Screen-pixel diameter for the skin cursor.
///
/// Always `CURSOR_DIAMETER_OSU × playfield_scale`, with optional CursorExpand pulse,
/// then clamped so a mis-scaled playfield cannot blow the sprite up to window size
/// (BEBY Yellow Cursor's opaque core would otherwise read as a solid neon wash).
pub fn cursor_diameter_screen(
    playfield_scale: f32,
    play_short_side: f32,
    pressed: bool,
    cursor_expand: bool,
) -> f32 {
    let scale = playfield_scale.max(0.0);
    let mut d = CURSOR_DIAMETER_OSU * scale;
    if pressed && cursor_expand {
        d *= CURSOR_EXPAND_FACTOR;
    }
    let max_d = (play_short_side * CURSOR_MAX_PLAYFIELD_FRAC).max(8.0);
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

pub const JUDGMENT_PP_300: f64 = 10.0;
pub const JUDGMENT_PP_100: f64 = 5.0;
pub const JUDGMENT_PP_50: f64 = 2.0;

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
        name: "Relax Mastery",
        description: "Reduce Relax PP penalty (−5% / lv, soft-capped)",
        base_cost: 150.0,
        cost_growth: 1.55,
        max_level: 10,
        effect_per_level: 0.05,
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

/// Legacy endless-upgrade table only (not Auto* tree — use `auto_upgrade_def`).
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

/// Collection: +1% permanent PP per distinct map cleared, soft-capped.
pub fn collection_multiplier(records: &std::collections::HashMap<String, MapRecord>) -> f64 {
    let cleared = records.values().filter(|r| r.first_cleared || r.clears > 0).count() as f64;
    1.0 + (cleared * 0.01).min(0.5)
}

/// Rank required to play a star rating without buying an unlock.
pub fn required_rank_for_stars(stars: f64) -> PrestigeRank {
    if stars < 2.0 {
        PrestigeRank::D
    } else if stars < 3.0 {
        PrestigeRank::C
    } else if stars < 4.5 {
        PrestigeRank::B
    } else if stars < 5.5 {
        PrestigeRank::A
    } else if stars < 6.5 {
        PrestigeRank::S
    } else {
        PrestigeRank::Ss
    }
}

pub fn map_unlock_cost(stars: f64) -> f64 {
    (250.0 * stars.powf(1.6)).floor()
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

/// Per-hit PP scale from map stars + running accuracy (0..1).
pub fn map_hit_pp_scale(stars: f64, accuracy_pct: f64) -> f64 {
    let star = (0.65 + stars * 0.35).max(0.5);
    let acc = (accuracy_pct / 100.0).clamp(0.0, 1.0);
    let acc_factor = 0.55 + acc * 0.55;
    star * acc_factor
}

/// Mid-game gate: Relax unlocks after first prestige (Rank C).
/// Economy agent: fold into a central unlock table if one appears.
pub const RELAX_UNLOCK_RANK: PrestigeRank = PrestigeRank::C;

pub fn is_relax_unlocked(rank: PrestigeRank) -> bool {
    rank.index() >= RELAX_UNLOCK_RANK.index()
}

/// Relax PP share vs manual: base 50%, mastery soft-caps well below 100% so
/// aiming yourself stays the best PP source even at max Relax Mastery.
pub const RELAX_PP_MULT_BASE: f64 = 0.50;
pub const RELAX_PP_MULT_CAP: f64 = 0.65;

pub fn relax_pp_mult(relax_level: u32) -> f64 {
    (RELAX_PP_MULT_BASE + upgrade_effect(UpgradeId::Relax, relax_level)).min(RELAX_PP_MULT_CAP)
}

pub fn first_clear_bonus_pp(stars: f64) -> f64 {
    (40.0 + stars * 35.0).floor()
}

pub fn grade_clear_bonus_pp(grade: Grade, stars: f64, base_pp: f64) -> f64 {
    let mult = grade.bonus_mult();
    ((base_pp * (mult - 1.0)) + stars * 5.0 * (mult - 1.0)).max(0.0).floor()
}

/// Offline Auto rate: simulated Auto farming on average playlist difficulty.
pub fn estimate_auto_pp_per_sec(
    auto: &super::types::AutoUpgrades,
    prestige: PrestigeRank,
    collection: f64,
    avg_stars: f64,
) -> f64 {
    let cap = super::auto::auto_star_cap(auto);
    let playable = avg_stars.min(cap).max(1.0);
    let hit_rate = 2.2 + auto.aim as f64 * 0.08;
    let quality = 0.45 + auto.accuracy as f64 * 0.02;
    let reliability = 1.0 - (0.28 - auto.reliability as f64 * 0.03).clamp(0.05, 0.6);
    JUDGMENT_PP_300
        * map_hit_pp_scale(playable, 80.0 + auto.accuracy as f64)
        * super::auto::auto_pp_mult(auto)
        * prestige_mult(prestige)
        * collection
        * hit_rate
        * quality
        * reliability
        * 0.55
}

#[cfg(test)]
mod tests {
    use super::*;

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
        // 1×300 + 1×100 → (300+100)/(2*300) = 66.666...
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
        assert!((relax_pp_mult(0) - RELAX_PP_MULT_BASE).abs() < 1e-9);
        assert!(relax_pp_mult(20) <= RELAX_PP_MULT_CAP + 1e-9);
        assert!(relax_pp_mult(10) < 1.0);
        assert!(!is_relax_unlocked(PrestigeRank::D));
        assert!(is_relax_unlocked(PrestigeRank::C));
        assert!(is_relax_unlocked(PrestigeRank::B));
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
        // Even with an absurd playfield_scale, hard-cap to a fraction of the playfield.
        let play_short = 900.0;
        let d = cursor_diameter_screen(200.0, play_short, true, true);
        assert!(d <= play_short * CURSOR_MAX_PLAYFIELD_FRAC + 0.01);
        assert!(d >= 8.0);

        let trail = cursor_trail_diameter_screen(d, 1.0);
        assert!(trail < d);
        assert!(trail >= 4.0);
    }
}

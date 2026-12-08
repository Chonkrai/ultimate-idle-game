use rand::Rng;

use super::balance::upgrade_cost;
use super::types::{AutoUpgrades, Judgment, UpgradeDef};

pub const AUTO_UPGRADES: [UpgradeDef; 5] = [
    UpgradeDef {
        id: super::types::UpgradeId::AutoAccuracy,
        name: "Auto Accuracy",
        description: "Tighter timing → more 300s",
        base_cost: 400.0,
        cost_growth: 1.55,
        max_level: 20,
        effect_per_level: 0.04,
    },
    UpgradeDef {
        id: super::types::UpgradeId::AutoReliability,
        name: "Auto Reliability",
        description: "Lower miss chance",
        base_cost: 500.0,
        cost_growth: 1.6,
        max_level: 20,
        effect_per_level: 0.035,
    },
    UpgradeDef {
        id: super::types::UpgradeId::AutoAim,
        name: "Auto Aim",
        description: "Smoother, more precise cursor",
        base_cost: 450.0,
        cost_growth: 1.55,
        max_level: 20,
        effect_per_level: 0.05,
    },
    UpgradeDef {
        id: super::types::UpgradeId::AutoDiffCap,
        name: "Auto Diff Cap",
        description: "+0.35★ Auto can handle",
        base_cost: 800.0,
        cost_growth: 1.7,
        max_level: 25,
        effect_per_level: 0.35,
    },
    UpgradeDef {
        id: super::types::UpgradeId::AutoPlaylist,
        name: "Auto Playlist",
        description: "+1 map in Auto queue",
        base_cost: 1_200.0,
        cost_growth: 1.85,
        max_level: 10,
        effect_per_level: 1.0,
    },
];

pub fn auto_upgrade_def(id: super::types::UpgradeId) -> Option<&'static UpgradeDef> {
    AUTO_UPGRADES.iter().find(|u| u.id == id)
}

pub fn auto_upgrade_cost(id: super::types::UpgradeId, level: u32) -> f64 {
    let def = auto_upgrade_def(id).expect("auto upgrade");
    (def.base_cost * def.cost_growth.powi(level as i32)).floor()
}

pub fn auto_star_cap(u: &AutoUpgrades) -> f64 {
    1.5 + u.difficulty_cap as f64 * 0.35
}

pub fn auto_playlist_slots(u: &AutoUpgrades) -> usize {
    1 + u.playlist as usize
}

/// Live Auto performance snapshot for the UI.
#[derive(Clone, Debug, Default)]
pub struct AutoLiveStats {
    pub hits300: u64,
    pub hits100: u64,
    pub hits50: u64,
    pub misses: u64,
    pub pp_earned: f64,
    pub window_ms: f64,
}

impl AutoLiveStats {
    pub fn accuracy(&self) -> f64 {
        super::balance::accuracy_percent(self.hits300, self.hits100, self.hits50, self.misses)
    }

    pub fn miss_rate(&self) -> f64 {
        let t = self.hits300 + self.hits100 + self.hits50 + self.misses;
        if t == 0 {
            0.0
        } else {
            self.misses as f64 / t as f64 * 100.0
        }
    }

    pub fn pps(&self) -> f64 {
        if self.window_ms <= 1.0 {
            0.0
        } else {
            self.pp_earned / (self.window_ms / 1000.0)
        }
    }

    pub fn record(&mut self, j: Judgment, pp: f64, dt_ms: f64) {
        match j {
            Judgment::Perfect => self.hits300 += 1,
            Judgment::Good => self.hits100 += 1,
            Judgment::Ok => self.hits50 += 1,
            Judgment::Miss => self.misses += 1,
        }
        self.pp_earned += pp;
        self.window_ms += dt_ms;
    }
}

/// Decide Auto judgment given upgrades and whether the map is over its star cap.
pub fn auto_roll_judgment(
    u: &AutoUpgrades,
    map_stars: f64,
    rng: &mut impl Rng,
) -> Judgment {
    let cap = auto_star_cap(u);
    let over = (map_stars - cap).max(0.0);
    let miss_chance = (0.28 - u.reliability as f64 * 0.035 + over * 0.12).clamp(0.02, 0.75);
    if rng.gen::<f64>() < miss_chance {
        return Judgment::Miss;
    }
    let acc = (0.35 + u.accuracy as f64 * 0.04 - over * 0.08).clamp(0.05, 0.92);
    let roll = rng.gen::<f64>();
    if roll < acc {
        Judgment::Perfect
    } else if roll < acc + (1.0 - acc) * 0.55 {
        Judgment::Good
    } else {
        Judgment::Ok
    }
}

/// Cursor lerp speed (0..1 per hit opportunity). Higher aim → snappier.
pub fn auto_aim_lerp(u: &AutoUpgrades) -> f32 {
    (0.12 + u.aim as f32 * 0.05).clamp(0.08, 0.95)
}

pub fn auto_pp_mult(u: &AutoUpgrades) -> f64 {
    // Always below a solid human SS on the same map.
    (0.35 + u.accuracy as f64 * 0.015 + u.reliability as f64 * 0.01).min(0.72)
}

#[allow(dead_code)]
pub fn legacy_auto_cost_compat(level: u32) -> f64 {
    upgrade_cost(super::types::UpgradeId::Auto, level)
}

use rand::Rng;

use super::economy::{
    AUTO_OVER_CAP_ACC_PENALTY, AUTO_OVER_CAP_MISS_PER_STAR, upgrade_cost,
};
use super::types::{AutoUpgrades, Judgment};

pub use super::economy::{
    AUTO_UPGRADES, auto_pp_mult, auto_star_cap, auto_upgrade_cost, auto_upgrade_def,
};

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

pub fn auto_playlist_slots(u: &AutoUpgrades) -> usize {
    1 + u.playlist as usize
}

/// Decide Auto judgment given upgrades and whether the map is over its star cap.
pub fn auto_roll_judgment(u: &AutoUpgrades, map_stars: f64, rng: &mut impl Rng) -> Judgment {
    let cap = auto_star_cap(u);
    let over = (map_stars - cap).max(0.0);
    let miss_chance =
        (0.30 - u.reliability as f64 * 0.035 + over * AUTO_OVER_CAP_MISS_PER_STAR).clamp(0.03, 0.88);
    if rng.gen::<f64>() < miss_chance {
        return Judgment::Miss;
    }
    let acc = (0.32 + u.accuracy as f64 * 0.04 - over * AUTO_OVER_CAP_ACC_PENALTY).clamp(0.04, 0.9);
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

#[allow(dead_code)]
pub fn legacy_auto_cost_compat(level: u32) -> f64 {
    upgrade_cost(super::types::UpgradeId::Auto, level)
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::economy;

    #[test]
    fn over_cap_maps_miss_more() {
        let weak = AutoUpgrades::default();
        let mut rng = rand::thread_rng();
        let mut misses_easy = 0;
        let mut misses_hard = 0;
        for _ in 0..400 {
            if auto_roll_judgment(&weak, 1.2, &mut rng) == Judgment::Miss {
                misses_easy += 1;
            }
            if auto_roll_judgment(&weak, 7.0, &mut rng) == Judgment::Miss {
                misses_hard += 1;
            }
        }
        assert!(
            misses_hard > misses_easy * 2,
            "hard misses {misses_hard} vs easy {misses_easy}"
        );
    }

    #[test]
    fn caps_come_from_economy() {
        let u = AutoUpgrades {
            difficulty_cap: 5,
            accuracy: 10,
            reliability: 10,
            ..Default::default()
        };
        assert!((auto_star_cap(&u) - economy::auto_star_cap(&u)).abs() < 1e-12);
        assert!(auto_pp_mult(&u) <= economy::AUTO_PP_CAP + 1e-9);
        assert_eq!(AUTO_UPGRADES.len(), 5);
    }
}

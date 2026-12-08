use std::fs;
use std::path::PathBuf;

use super::auto::{auto_upgrade_cost, auto_upgrade_def};
use super::balance::{SAVE_VERSION, next_prestige, prestige_cost, upgrade_cost, upgrade_def};
use super::types::{
    AutoUpgrades, OfflineSummary, PrestigeRank, SaveData, SeenHints, Settings, Stats, UpgradeId,
    Upgrades,
};

pub fn default_save() -> SaveData {
    SaveData {
        version: SAVE_VERSION,
        pp: 0.0,
        total_pp_earned: 0.0,
        combo: 0,
        max_combo: 0,
        upgrades: Upgrades::default(),
        prestige_rank: PrestigeRank::D,
        prestige_count: 0,
        settings: Settings::default(),
        stats: Stats::default(),
        last_save_at: now_ms(),
        map_records: Default::default(),
        auto_upgrades: AutoUpgrades::default(),
        unlocked_map_keys: Vec::new(),
        auto_playlist: Vec::new(),
        seen_hints: SeenHints::default(),
        prefer_relax: false,
        auto_enabled: false,
    }
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn save_path() -> PathBuf {
    let base = dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("osu-idle");
    let _ = fs::create_dir_all(&base);
    // Keep filename so existing installs migrate via serde defaults.
    base.join("save-v3.json")
}

pub fn load_save() -> (SaveData, u64) {
    let path = save_path();
    match fs::read_to_string(&path) {
        Ok(raw) => match serde_json::from_str::<SaveData>(&raw) {
            Ok(mut save) => {
                save.version = SAVE_VERSION;
                // Older saves lack music_volume (0.0); bump to a sensible default once.
                if save.settings.music_volume <= 0.001 {
                    save.settings.music_volume = 0.45;
                }
                // key_pause defaults via serde; hit keys may be legacy lowercase — left as-is
                // (egui Key::from_name accepts both). Invalid strings repaired in app startup.
                let offline = now_ms().saturating_sub(save.last_save_at);
                (save, offline)
            }
            Err(_) => (default_save(), 0),
        },
        Err(_) => (default_save(), 0),
    }
}

pub fn persist_save(save: &mut SaveData) {
    save.last_save_at = now_ms();
    let path = save_path();
    if let Ok(json) = serde_json::to_string_pretty(save) {
        let _ = fs::write(path, json);
    }
}

pub fn can_buy(save: &SaveData, id: UpgradeId) -> bool {
    let Some(def) = upgrade_def(id) else {
        // Auto* ids use `can_buy_auto` / `auto_upgrade_def` — never panic here.
        return false;
    };
    let level = save.upgrades.get(id);
    if level >= def.max_level {
        return false;
    }
    save.pp >= upgrade_cost(id, level)
}

pub fn buy_upgrade(save: &mut SaveData, id: UpgradeId) -> bool {
    if !can_buy(save, id) {
        return false;
    }
    let level = save.upgrades.get(id);
    save.pp -= upgrade_cost(id, level);
    save.upgrades.set(id, level + 1);
    true
}

pub fn can_buy_auto(save: &SaveData, id: UpgradeId) -> bool {
    let Some(def) = auto_upgrade_def(id) else {
        return false;
    };
    let level = save.auto_upgrades.get(id);
    if level >= def.max_level {
        return false;
    }
    save.pp >= auto_upgrade_cost(id, level)
}

pub fn buy_auto_upgrade(save: &mut SaveData, id: UpgradeId) -> bool {
    if !can_buy_auto(save, id) {
        return false;
    }
    let level = save.auto_upgrades.get(id);
    save.pp -= auto_upgrade_cost(id, level);
    save.auto_upgrades.set(id, level + 1);
    true
}

pub fn can_prestige(save: &SaveData) -> bool {
    next_prestige(save.prestige_rank).is_some()
        && save.total_pp_earned >= prestige_cost(save.prestige_rank)
}

pub fn do_prestige(save: &mut SaveData) -> Option<PrestigeRank> {
    let next = next_prestige(save.prestige_rank)?;
    if !can_prestige(save) {
        return None;
    }
    let settings = save.settings.clone();
    let prestige_count = save.prestige_count + 1;
    let map_records = save.map_records.clone();
    let auto_upgrades = save.auto_upgrades.clone();
    let unlocked_map_keys = save.unlocked_map_keys.clone();
    let auto_playlist = save.auto_playlist.clone();
    let seen_hints = save.seen_hints.clone();
    let prefer_relax = save.prefer_relax;
    let auto_enabled = save.auto_enabled;

    *save = default_save();
    save.settings = settings;
    save.prestige_rank = next;
    save.prestige_count = prestige_count;
    save.map_records = map_records;
    save.auto_upgrades = auto_upgrades;
    save.unlocked_map_keys = unlocked_map_keys;
    save.auto_playlist = auto_playlist;
    save.seen_hints = seen_hints;
    save.prefer_relax = prefer_relax;
    save.auto_enabled = auto_enabled;
    Some(next)
}

pub fn compute_offline(
    away_ms: u64,
    rate: f64,
    hits_per_sec: f64,
    idle_eff: f64,
) -> OfflineSummary {
    let capped = away_ms.min(1000 * 60 * 60 * 12);
    let earned = rate * (capped as f64 / 1000.0);
    OfflineSummary {
        away_ms: capped,
        earned_pp: earned.floor(),
        estimated_hits: ((capped as f64 / 1000.0) * hits_per_sec * idle_eff).floor() as u64,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn can_buy_ignores_auto_ids() {
        let save = default_save();
        assert!(!can_buy(&save, UpgradeId::AutoAccuracy));
        assert!(!can_buy(&save, UpgradeId::AutoPlaylist));
        assert!(!can_buy_auto(&save, UpgradeId::PpPerHit));
    }
}

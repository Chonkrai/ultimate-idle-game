use std::collections::HashMap;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Judgment {
    Perfect,
    Good,
    Ok,
    Miss,
}

impl Judgment {
    pub fn label(self) -> &'static str {
        match self {
            Self::Perfect => "300",
            Self::Good => "100",
            Self::Ok => "50",
            Self::Miss => "miss",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PrestigeRank {
    D,
    C,
    B,
    A,
    S,
    Ss,
}

impl PrestigeRank {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::D => "D",
            Self::C => "C",
            Self::B => "B",
            Self::A => "A",
            Self::S => "S",
            Self::Ss => "SS",
        }
    }

    pub fn index(self) -> u32 {
        match self {
            Self::D => 0,
            Self::C => 1,
            Self::B => 2,
            Self::A => 3,
            Self::S => 4,
            Self::Ss => 5,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Grade {
    D,
    C,
    B,
    A,
    S,
    Ss,
}

impl Grade {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::D => "D",
            Self::C => "C",
            Self::B => "B",
            Self::A => "A",
            Self::S => "S",
            Self::Ss => "SS",
        }
    }

    pub fn from_accuracy(acc: f64, misses: u64, has_100_or_50: bool) -> Self {
        if misses == 0 && acc >= 100.0 {
            Self::Ss
        } else if misses == 0 && acc >= 95.0 && !has_100_or_50 {
            Self::Ss
        } else if misses == 0 && acc >= 95.0 {
            Self::S
        } else if acc >= 90.0 {
            Self::A
        } else if acc >= 80.0 {
            Self::B
        } else if acc >= 70.0 {
            Self::C
        } else {
            Self::D
        }
    }

    pub fn bonus_mult(self) -> f64 {
        match self {
            Self::Ss => 1.35,
            Self::S => 1.2,
            Self::A => 1.1,
            Self::B => 1.05,
            Self::C => 1.0,
            Self::D => 0.9,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum UpgradeId {
    PpPerHit,
    CircleSize,
    ApproachRate,
    Tempo,
    Patterns,
    ComboBoost,
    Auto,
    Relax,
    Autopilot,
    // Auto tab tree (serialized only inside AutoUpgrades levels, not legacy Upgrades)
    AutoAccuracy,
    AutoReliability,
    AutoAim,
    AutoDiffCap,
    AutoPlaylist,
}

#[derive(Clone, Debug)]
pub struct HitCircle {
    pub id: u64,
    pub base_x: f32,
    pub base_y: f32,
    pub x: f32,
    pub y: f32,
    pub hit_at: f64,
    pub expire_at: f64,
    pub hit: bool,
    pub missed: bool,
    pub stack_height: i32,
    pub combo_color: usize,
    /// 1-based combo index drawn on the hitcircle (resets on new combo).
    pub combo_number: u32,
}

#[derive(Clone, Debug)]
pub struct Popup {
    pub x: f32,
    pub y: f32,
    pub text: String,
    pub color: [u8; 4],
    pub born: f64,
    pub life: f64,
    pub scale: f32,
}

#[derive(Clone, Debug)]
pub struct Burst {
    pub x: f32,
    pub y: f32,
    pub color: [u8; 4],
    pub born: f64,
    pub life: f64,
    pub radius: f32,
}

#[derive(Clone, Debug)]
pub struct UpgradeDef {
    pub id: UpgradeId,
    pub name: &'static str,
    pub description: &'static str,
    pub base_cost: f64,
    pub cost_growth: f64,
    pub max_level: u32,
    pub effect_per_level: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    pub master_volume: f32,
    pub hitsounds: bool,
    /// Hit key 1 (legacy field name; default Z). Stored as egui `Key::name`.
    pub key_z: String,
    /// Hit key 2 (legacy field name; default X).
    pub key_x: String,
    /// Pause / resume during play (default Escape).
    #[serde(default = "default_key_pause")]
    pub key_pause: String,
    /// Skip long intro (default Space).
    #[serde(default = "default_key_skip")]
    pub key_skip: String,
    pub reduced_motion: bool,
    #[serde(default)]
    pub music_volume: f32,
    /// Global audio/visual offset in ms. Positive = hit later relative to song.
    #[serde(default)]
    pub audio_offset_ms: i32,
    /// Prefer uncapped / non-vsync refresh when the backend allows it.
    #[serde(default = "default_true")]
    pub uncapped_refresh: bool,
}

fn default_true() -> bool {
    true
}

fn default_key_pause() -> String {
    "Escape".into()
}

fn default_key_skip() -> String {
    "Space".into()
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            master_volume: 0.55,
            hitsounds: true,
            key_z: "Z".into(),
            key_x: "X".into(),
            key_pause: default_key_pause(),
            key_skip: default_key_skip(),
            reduced_motion: false,
            music_volume: 0.45,
            audio_offset_ms: 0,
            uncapped_refresh: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Stats {
    pub hits300: u64,
    pub hits100: u64,
    pub hits50: u64,
    pub misses: u64,
    pub total_hits: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Upgrades {
    pub pp_per_hit: u32,
    pub circle_size: u32,
    pub approach_rate: u32,
    pub tempo: u32,
    pub patterns: u32,
    pub combo_boost: u32,
    pub auto: u32,
    pub relax: u32,
    pub autopilot: u32,
}

impl Default for Upgrades {
    fn default() -> Self {
        Self {
            pp_per_hit: 0,
            circle_size: 0,
            approach_rate: 0,
            tempo: 0,
            patterns: 0,
            combo_boost: 0,
            auto: 0,
            relax: 0,
            autopilot: 0,
        }
    }
}

impl Upgrades {
    pub fn get(&self, id: UpgradeId) -> u32 {
        match id {
            UpgradeId::PpPerHit => self.pp_per_hit,
            UpgradeId::CircleSize => self.circle_size,
            UpgradeId::ApproachRate => self.approach_rate,
            UpgradeId::Tempo => self.tempo,
            UpgradeId::Patterns => self.patterns,
            UpgradeId::ComboBoost => self.combo_boost,
            UpgradeId::Auto => self.auto,
            UpgradeId::Relax => self.relax,
            UpgradeId::Autopilot => self.autopilot,
            _ => 0,
        }
    }

    pub fn set(&mut self, id: UpgradeId, v: u32) {
        match id {
            UpgradeId::PpPerHit => self.pp_per_hit = v,
            UpgradeId::CircleSize => self.circle_size = v,
            UpgradeId::ApproachRate => self.approach_rate = v,
            UpgradeId::Tempo => self.tempo = v,
            UpgradeId::Patterns => self.patterns = v,
            UpgradeId::ComboBoost => self.combo_boost = v,
            UpgradeId::Auto => self.auto = v,
            UpgradeId::Relax => self.relax = v,
            UpgradeId::Autopilot => self.autopilot = v,
            _ => {}
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct AutoUpgrades {
    pub accuracy: u32,
    pub reliability: u32,
    pub aim: u32,
    pub difficulty_cap: u32,
    pub playlist: u32,
}

impl AutoUpgrades {
    pub fn get(&self, id: UpgradeId) -> u32 {
        match id {
            UpgradeId::AutoAccuracy => self.accuracy,
            UpgradeId::AutoReliability => self.reliability,
            UpgradeId::AutoAim => self.aim,
            UpgradeId::AutoDiffCap => self.difficulty_cap,
            UpgradeId::AutoPlaylist => self.playlist,
            _ => 0,
        }
    }

    pub fn set(&mut self, id: UpgradeId, v: u32) {
        match id {
            UpgradeId::AutoAccuracy => self.accuracy = v,
            UpgradeId::AutoReliability => self.reliability = v,
            UpgradeId::AutoAim => self.aim = v,
            UpgradeId::AutoDiffCap => self.difficulty_cap = v,
            UpgradeId::AutoPlaylist => self.playlist = v,
            _ => {}
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MapRecord {
    pub best_grade: Grade,
    pub best_acc: f64,
    pub best_combo: u32,
    pub clears: u32,
    pub first_cleared: bool,
    pub total_pp_from_map: f64,
}

impl Default for MapRecord {
    fn default() -> Self {
        Self {
            best_grade: Grade::D,
            best_acc: 0.0,
            best_combo: 0,
            clears: 0,
            first_cleared: false,
            total_pp_from_map: 0.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct SeenHints {
    pub relax: bool,
    pub auto: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SaveData {
    pub version: u32,
    pub pp: f64,
    pub total_pp_earned: f64,
    pub combo: u32,
    pub max_combo: u32,
    pub upgrades: Upgrades,
    pub prestige_rank: PrestigeRank,
    pub prestige_count: u32,
    pub settings: Settings,
    pub stats: Stats,
    pub last_save_at: u64,
    /// Per-map grades / clears — permanent across prestige.
    #[serde(default)]
    pub map_records: HashMap<String, MapRecord>,
    /// Auto tab upgrades — kept across prestige.
    #[serde(default)]
    pub auto_upgrades: AutoUpgrades,
    /// Map keys unlocked by spending PP (bypass rank gate).
    #[serde(default)]
    pub unlocked_map_keys: Vec<String>,
    /// Ordered Auto playlist of map keys.
    #[serde(default)]
    pub auto_playlist: Vec<String>,
    #[serde(default)]
    pub seen_hints: SeenHints,
    /// Session preference persisted lightly.
    #[serde(default)]
    pub prefer_relax: bool,
    #[serde(default)]
    pub auto_enabled: bool,
}

#[derive(Clone, Debug)]
pub struct OfflineSummary {
    pub away_ms: u64,
    pub earned_pp: f64,
    pub estimated_hits: u64,
}

#[derive(Clone, Debug)]
pub struct MapResults {
    pub map_key: String,
    pub title: String,
    pub version: String,
    pub stars: f64,
    pub accuracy: f64,
    pub max_combo: u32,
    pub grade: Grade,
    pub hits300: u64,
    pub hits100: u64,
    pub hits50: u64,
    pub misses: u64,
    pub pp_earned: f64,
    pub first_clear_bonus: f64,
    pub grade_bonus_pp: f64,
    pub was_first_clear: bool,
}

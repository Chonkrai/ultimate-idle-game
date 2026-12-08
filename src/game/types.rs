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
}

#[derive(Clone, Debug)]
pub struct HitCircle {
    pub id: u64,
    /// Original pattern position in osu!pixels (before stack offset).
    pub base_x: f32,
    pub base_y: f32,
    /// Display / hit position after stacking (osu!pixels).
    pub x: f32,
    pub y: f32,
    pub hit_at: f64,
    pub expire_at: f64,
    pub hit: bool,
    pub missed: bool,
    pub stack_height: i32,
    pub combo_color: usize,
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
pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub born: f64,
    pub life: f64,
    pub color: [u8; 4],
    pub size: f32,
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
    pub key_z: String,
    pub key_x: String,
    pub reduced_motion: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            master_volume: 0.55,
            hitsounds: true,
            key_z: "z".into(),
            key_x: "x".into(),
            reduced_motion: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Stats {
    pub hits300: u64,
    pub hits100: u64,
    pub hits50: u64,
    pub misses: u64,
    pub total_hits: u64,
}

impl Default for Stats {
    fn default() -> Self {
        Self {
            hits300: 0,
            hits100: 0,
            hits50: 0,
            misses: 0,
            total_hits: 0,
        }
    }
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
        }
    }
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
}

#[derive(Clone, Debug)]
pub struct OfflineSummary {
    pub away_ms: u64,
    pub earned_pp: f64,
    pub estimated_hits: u64,
}

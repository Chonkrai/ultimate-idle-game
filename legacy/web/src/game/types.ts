export type Judgment = '300' | '100' | '50' | 'miss';

export type PrestigeRank = 'D' | 'C' | 'B' | 'A' | 'S' | 'SS';

export type UpgradeId =
  | 'ppPerHit'
  | 'circleSize'
  | 'approachRate'
  | 'tempo'
  | 'patterns'
  | 'comboBoost'
  | 'auto'
  | 'relax'
  | 'autopilot';

export interface HitCircle {
  id: number;
  x: number;
  y: number;
  /** Spawn time (performance.now) */
  spawnAt: number;
  /** Perfect hit time */
  hitAt: number;
  /** Lifetime end (miss after this) */
  expireAt: number;
  hit: boolean;
  missed: boolean;
}

export interface Popup {
  id: number;
  x: number;
  y: number;
  text: string;
  color: string;
  born: number;
  life: number;
  scale: number;
}

export interface Burst {
  id: number;
  x: number;
  y: number;
  color: string;
  born: number;
  life: number;
  radius: number;
}

export interface Particle {
  id: number;
  x: number;
  y: number;
  vx: number;
  vy: number;
  born: number;
  life: number;
  color: string;
  size: number;
}

export interface UpgradeDef {
  id: UpgradeId;
  name: string;
  description: string;
  baseCost: number;
  costGrowth: number;
  maxLevel: number;
  /** Effect applied at level L (0-based after purchase count) */
  effectPerLevel: number;
}

export interface Settings {
  masterVolume: number;
  hitsounds: boolean;
  keyZ: string;
  keyX: string;
  reducedMotion: boolean;
}

export interface SaveData {
  version: number;
  pp: number;
  totalPpEarned: number;
  combo: number;
  maxCombo: number;
  upgrades: Record<UpgradeId, number>;
  prestigeRank: PrestigeRank;
  prestigeCount: number;
  settings: Settings;
  stats: {
    hits300: number;
    hits100: number;
    hits50: number;
    misses: number;
    totalHits: number;
  };
  lastSaveAt: number;
}

export interface OfflineSummary {
  awayMs: number;
  earnedPp: number;
  estimatedHits: number;
}

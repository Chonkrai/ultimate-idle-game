import type { PrestigeRank, UpgradeDef, UpgradeId } from './types';

export const SAVE_VERSION = 1;
export const SAVE_KEY = 'osu-idle-save-v1';

/** Base PP awarded for each judgment before multipliers */
export const JUDGMENT_PP: Record<'300' | '100' | '50' | 'miss', number> = {
  '300': 10,
  '100': 5,
  '50': 2,
  miss: 0,
};

/** Approach / hit window timing (ms) at baseline */
export const BASE_APPROACH_MS = 900;
export const BASE_HIT_WINDOW = { perfect: 50, good: 100, ok: 150, miss: 200 };

export const BASE_CIRCLE_RADIUS = 36;
export const BASE_SPAWN_INTERVAL_MS = 1100;
export const MAX_ACTIVE_CIRCLES = 8;
export const COMBO_MULT_PER_STACK = 0.02; // +2% per combo, soft-capped via diminishing
export const COMBO_SOFT_CAP = 50;

export const PRESTIGE_ORDER: PrestigeRank[] = ['D', 'C', 'B', 'A', 'S', 'SS'];

/** Permanent multiplier per prestige rank after D */
export const PRESTIGE_MULT: Record<PrestigeRank, number> = {
  D: 1,
  C: 1.5,
  B: 2.25,
  A: 3.5,
  S: 5.5,
  SS: 9,
};

/** PP required to rank up FROM this rank */
export const PRESTIGE_COST: Record<PrestigeRank, number> = {
  D: 5_000,
  C: 25_000,
  B: 120_000,
  A: 600_000,
  S: 3_000_000,
  SS: Infinity,
};

export const UPGRADES: UpgradeDef[] = [
  {
    id: 'ppPerHit',
    name: 'PP Gain',
    description: '+15% PP per hit',
    baseCost: 25,
    costGrowth: 1.45,
    maxLevel: 50,
    effectPerLevel: 0.15,
  },
  {
    id: 'circleSize',
    name: 'Circle Size',
    description: '+8% hit circle radius',
    baseCost: 40,
    costGrowth: 1.5,
    maxLevel: 25,
    effectPerLevel: 0.08,
  },
  {
    id: 'hitWindow',
    name: 'Timing Window',
    description: '+10% judgment windows',
    baseCost: 60,
    costGrowth: 1.55,
    maxLevel: 20,
    effectPerLevel: 0.1,
  },
  {
    id: 'spawnRate',
    name: 'Spawn Rate',
    description: '+12% circle spawn speed',
    baseCost: 80,
    costGrowth: 1.5,
    maxLevel: 30,
    effectPerLevel: 0.12,
  },
  {
    id: 'comboBoost',
    name: 'Combo Power',
    description: '+20% combo multiplier strength',
    baseCost: 100,
    costGrowth: 1.6,
    maxLevel: 20,
    effectPerLevel: 0.2,
  },
  {
    id: 'auto',
    name: 'Auto',
    description: 'Idle auto-hitter at 35% efficiency',
    baseCost: 500,
    costGrowth: 2.2,
    maxLevel: 10,
    effectPerLevel: 0.35,
  },
  {
    id: 'relax',
    name: 'Relax',
    description: 'Idle helper at 25% efficiency (stacks)',
    baseCost: 2_000,
    costGrowth: 2.4,
    maxLevel: 8,
    effectPerLevel: 0.25,
  },
  {
    id: 'autopilot',
    name: 'Autopilot',
    description: 'Idle cursor assist at 20% efficiency',
    baseCost: 8_000,
    costGrowth: 2.6,
    maxLevel: 6,
    effectPerLevel: 0.2,
  },
];

export const UPGRADE_MAP: Record<UpgradeId, UpgradeDef> = Object.fromEntries(
  UPGRADES.map((u) => [u.id, u]),
) as Record<UpgradeId, UpgradeDef>;

export function upgradeCost(id: UpgradeId, level: number): number {
  const def = UPGRADE_MAP[id];
  return Math.floor(def.baseCost * Math.pow(def.costGrowth, level));
}

export function upgradeEffect(id: UpgradeId, level: number): number {
  if (level <= 0) return 0;
  return UPGRADE_MAP[id].effectPerLevel * level;
}

export function nextPrestige(rank: PrestigeRank): PrestigeRank | null {
  const i = PRESTIGE_ORDER.indexOf(rank);
  if (i < 0 || i >= PRESTIGE_ORDER.length - 1) return null;
  return PRESTIGE_ORDER[i + 1]!;
}

/** Soft-capped combo multiplier */
export function comboMultiplier(combo: number, comboBoostLevel: number): number {
  const strength = COMBO_MULT_PER_STACK * (1 + upgradeEffect('comboBoost', comboBoostLevel));
  const soft = Math.min(combo, COMBO_SOFT_CAP) + Math.log2(1 + Math.max(0, combo - COMBO_SOFT_CAP));
  return 1 + soft * strength;
}

export function circleRadius(circleSizeLevel: number): number {
  return BASE_CIRCLE_RADIUS * (1 + upgradeEffect('circleSize', circleSizeLevel));
}

export function spawnInterval(spawnRateLevel: number): number {
  const speed = 1 + upgradeEffect('spawnRate', spawnRateLevel);
  return Math.max(280, BASE_SPAWN_INTERVAL_MS / speed);
}

export function hitWindows(hitWindowLevel: number) {
  const scale = 1 + upgradeEffect('hitWindow', hitWindowLevel);
  return {
    perfect: BASE_HIT_WINDOW.perfect * scale,
    good: BASE_HIT_WINDOW.good * scale,
    ok: BASE_HIT_WINDOW.ok * scale,
    miss: BASE_HIT_WINDOW.miss * scale,
  };
}

export function approachMs(hitWindowLevel: number): number {
  // Slightly longer approach when windows are wider so players can still see it
  return BASE_APPROACH_MS * (1 + upgradeEffect('hitWindow', hitWindowLevel) * 0.35);
}

/** Combined idle efficiency from Auto / Relax / Autopilot (capped) */
export function idleEfficiency(levels: {
  auto: number;
  relax: number;
  autopilot: number;
}): number {
  const a = levels.auto > 0 ? upgradeEffect('auto', levels.auto) : 0;
  const r = levels.relax > 0 ? upgradeEffect('relax', levels.relax) : 0;
  const p = levels.autopilot > 0 ? upgradeEffect('autopilot', levels.autopilot) : 0;
  // Diminishing stack: 1 - product(1 - e_i)
  const stacked = 1 - (1 - Math.min(a, 0.95)) * (1 - Math.min(r, 0.9)) * (1 - Math.min(p, 0.85));
  return Math.min(0.92, stacked);
}

export function ppPerHitBase(ppPerHitLevel: number, prestige: PrestigeRank): number {
  return JUDGMENT_PP['300'] * (1 + upgradeEffect('ppPerHit', ppPerHitLevel)) * PRESTIGE_MULT[prestige];
}

/** Estimate sustained PP/sec for idle/offline (assumes mostly 300s at current spawn) */
export function estimatePpPerSec(params: {
  ppPerHitLevel: number;
  spawnRateLevel: number;
  comboBoostLevel: number;
  circleSizeLevel: number;
  hitWindowLevel: number;
  auto: number;
  relax: number;
  autopilot: number;
  prestige: PrestigeRank;
  avgCombo: number;
}): number {
  const interval = spawnInterval(params.spawnRateLevel);
  const hitsPerSec = 1000 / interval;
  const base =
    JUDGMENT_PP['300'] *
    (1 + upgradeEffect('ppPerHit', params.ppPerHitLevel)) *
    PRESTIGE_MULT[params.prestige] *
    comboMultiplier(params.avgCombo, params.comboBoostLevel);
  // Larger circles / windows slightly raise average judgment quality for idle
  // Idle quality is a bit lower than perfect play (timing + occasional idle misses)
  const quality =
    0.72 +
    Math.min(0.12, upgradeEffect('circleSize', params.circleSizeLevel) * 0.3) +
    Math.min(0.08, upgradeEffect('hitWindow', params.hitWindowLevel) * 0.25);
  const idle = idleEfficiency({
    auto: params.auto,
    relax: params.relax,
    autopilot: params.autopilot,
  });
  // Engagement factor: not every circle is taken at low efficiency (see idleHit)
  const engage = Math.min(1, 0.55 + idle * 0.5);
  return hitsPerSec * base * quality * idle * engage;
}

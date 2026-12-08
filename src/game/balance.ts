import type { PrestigeRank, UpgradeDef, UpgradeId } from './types';

export const SAVE_VERSION = 2;
export const SAVE_KEY = 'osu-idle-save-v1';

/** Base PP awarded for each judgment before multipliers */
export const JUDGMENT_PP: Record<'300' | '100' | '50' | 'miss', number> = {
  '300': 10,
  '100': 5,
  '50': 2,
  miss: 0,
};

/**
 * Fixed OD-style judgment windows (ms). Not upgraded — AR is separate.
 * Roughly comfortable mid OD feel.
 */
export const BASE_HIT_WINDOW = { perfect: 50, good: 100, ok: 150, miss: 200 };

/**
 * Default circle radius in playfield px — noticeably larger CS feel (~CS 1–2 vs old ~CS4).
 */
export const BASE_CIRCLE_RADIUS = 52;

/** Starting Approach Rate (osu! 0–11). Mid-high, not AR 0. */
export const BASE_AR = 8.5;
/** Hard cap matching osu! extended AR */
export const MAX_AR = 11;
/** AR gained per Approach Rate upgrade level */
export const AR_PER_LEVEL = 0.25;

/** Base tempo for the pattern sequencer */
export const BASE_BPM = 128;
/** BPM added per Tempo upgrade level */
export const BPM_PER_LEVEL = 6;

export const MAX_ACTIVE_CIRCLES = 14;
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
    id: 'approachRate',
    name: 'Approach Rate',
    description: `+${AR_PER_LEVEL} AR (faster approach; osu! 0–11)`,
    baseCost: 60,
    costGrowth: 1.55,
    maxLevel: 10, // 8.5 → 11.0
    effectPerLevel: AR_PER_LEVEL,
  },
  {
    id: 'tempo',
    name: 'Tempo',
    description: `+${BPM_PER_LEVEL} BPM (faster beat grid)`,
    baseCost: 80,
    costGrowth: 1.5,
    maxLevel: 30,
    effectPerLevel: BPM_PER_LEVEL,
  },
  {
    id: 'patterns',
    name: 'Patterns',
    description: 'Unlock bursts, triples, then streams',
    baseCost: 120,
    costGrowth: 1.65,
    maxLevel: 12,
    effectPerLevel: 1,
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

/** Current Approach Rate from upgrades (clamped). */
export function approachRate(approachRateLevel: number): number {
  return Math.min(MAX_AR, BASE_AR + upgradeEffect('approachRate', approachRateLevel));
}

/**
 * Standard osu! AR → preempt (ms):
 *   AR < 5:  1200 + 600 * (5 - AR) / 5
 *   AR ≥ 5:  1200 - 750 * (AR - 5) / 5
 * Examples: AR5=1200, AR9=600, AR10=450, AR11=300.
 */
export function preemptMsFromAr(ar: number): number {
  const a = Math.max(0, Math.min(MAX_AR, ar));
  if (a < 5) return 1200 + (600 * (5 - a)) / 5;
  return 1200 - (750 * (a - 5)) / 5;
}

export function approachMs(approachRateLevel: number): number {
  return preemptMsFromAr(approachRate(approachRateLevel));
}

export function currentBpm(tempoLevel: number): number {
  return BASE_BPM + upgradeEffect('tempo', tempoLevel);
}

/** Fixed judgment windows — independent of AR. */
export function hitWindows() {
  return { ...BASE_HIT_WINDOW };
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

/** Estimate sustained PP/sec for idle/offline from BPM + pattern density. */
export function estimatePpPerSec(params: {
  ppPerHitLevel: number;
  tempoLevel: number;
  patternLevel: number;
  comboBoostLevel: number;
  circleSizeLevel: number;
  approachRateLevel: number;
  auto: number;
  relax: number;
  autopilot: number;
  prestige: PrestigeRank;
  avgCombo: number;
}): number {
  const bpm = currentBpm(params.tempoLevel);
  // Rough notes/sec: singles ~ every 2 beats; patterns raise density
  const density = 1 + Math.min(1.4, params.patternLevel * 0.12);
  const hitsPerSec = ((bpm / 60) * 0.55 * density);
  const base =
    JUDGMENT_PP['300'] *
    (1 + upgradeEffect('ppPerHit', params.ppPerHitLevel)) *
    PRESTIGE_MULT[params.prestige] *
    comboMultiplier(params.avgCombo, params.comboBoostLevel);
  // Larger circles help idle quality; higher AR slightly hurts (harder timing reads)
  const ar = approachRate(params.approachRateLevel);
  const quality =
    0.72 +
    Math.min(0.12, upgradeEffect('circleSize', params.circleSizeLevel) * 0.3) -
    Math.min(0.06, Math.max(0, ar - BASE_AR) * 0.02);
  const idle = idleEfficiency({
    auto: params.auto,
    relax: params.relax,
    autopilot: params.autopilot,
  });
  const engage = Math.min(1, 0.55 + idle * 0.5);
  return hitsPerSec * base * quality * idle * engage;
}

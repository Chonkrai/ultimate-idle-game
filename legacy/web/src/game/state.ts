import {
  PRESTIGE_COST,
  SAVE_KEY,
  SAVE_VERSION,
  UPGRADE_MAP,
  nextPrestige,
  upgradeCost,
} from './balance';
import type {
  OfflineSummary,
  PrestigeRank,
  SaveData,
  Settings,
  UpgradeId,
} from './types';

export function defaultSettings(): Settings {
  return {
    masterVolume: 0.55,
    hitsounds: true,
    keyZ: 'z',
    keyX: 'x',
    reducedMotion: false,
  };
}

export function defaultSave(): SaveData {
  return {
    version: SAVE_VERSION,
    pp: 0,
    totalPpEarned: 0,
    combo: 0,
    maxCombo: 0,
    upgrades: {
      ppPerHit: 0,
      circleSize: 0,
      approachRate: 0,
      tempo: 0,
      patterns: 0,
      comboBoost: 0,
      auto: 0,
      relax: 0,
      autopilot: 0,
    },
    prestigeRank: 'D',
    prestigeCount: 0,
    settings: defaultSettings(),
    stats: {
      hits300: 0,
      hits100: 0,
      hits50: 0,
      misses: 0,
      totalHits: 0,
    },
    lastSaveAt: Date.now(),
  };
}

/** Migrate v1 saves: hitWindow→approachRate, spawnRate→tempo; add patterns. */
function migrateUpgrades(
  raw: Record<string, number> | undefined,
): SaveData['upgrades'] {
  const base = defaultSave().upgrades;
  const src = raw ?? {};
  const next = { ...base, ...Object.fromEntries(
    Object.keys(base).map((k) => [k, (src as Record<string, number>)[k] ?? base[k as UpgradeId]]),
  ) } as SaveData['upgrades'];

  // Legacy keys
  if (typeof (src as { hitWindow?: number }).hitWindow === 'number' && !src.approachRate) {
    next.approachRate = (src as { hitWindow: number }).hitWindow;
  }
  if (typeof (src as { spawnRate?: number }).spawnRate === 'number' && !src.tempo) {
    next.tempo = (src as { spawnRate: number }).spawnRate;
  }
  if (typeof next.patterns !== 'number') next.patterns = 0;
  return next;
}

export function loadSave(): { save: SaveData; offlineMs: number } {
  try {
    const raw = localStorage.getItem(SAVE_KEY);
    if (!raw) return { save: defaultSave(), offlineMs: 0 };
    const parsed = JSON.parse(raw) as Partial<SaveData> & {
      upgrades?: Record<string, number>;
    };
    const base = defaultSave();
    const save: SaveData = {
      ...base,
      ...parsed,
      upgrades: migrateUpgrades(parsed.upgrades),
      settings: { ...base.settings, ...(parsed.settings ?? {}) },
      stats: { ...base.stats, ...(parsed.stats ?? {}) },
      version: SAVE_VERSION,
    };
    const offlineMs = Math.max(0, Date.now() - (save.lastSaveAt || Date.now()));
    return { save, offlineMs };
  } catch {
    return { save: defaultSave(), offlineMs: 0 };
  }
}

export function persistSave(save: SaveData): void {
  save.lastSaveAt = Date.now();
  try {
    localStorage.setItem(SAVE_KEY, JSON.stringify(save));
  } catch {
    // Quota / private mode — ignore
  }
}

export function canBuy(save: SaveData, id: UpgradeId): boolean {
  const level = save.upgrades[id];
  const def = UPGRADE_MAP[id];
  if (level >= def.maxLevel) return false;
  return save.pp >= upgradeCost(id, level);
}

export function buyUpgrade(save: SaveData, id: UpgradeId): boolean {
  if (!canBuy(save, id)) return false;
  const level = save.upgrades[id];
  save.pp -= upgradeCost(id, level);
  save.upgrades[id] = level + 1;
  return true;
}

export function canPrestige(save: SaveData): boolean {
  const next = nextPrestige(save.prestigeRank);
  if (!next) return false;
  return save.totalPpEarned >= PRESTIGE_COST[save.prestigeRank];
}

export function doPrestige(save: SaveData): PrestigeRank | null {
  const next = nextPrestige(save.prestigeRank);
  if (!next || !canPrestige(save)) return null;
  const settings = { ...save.settings };
  const prestigeCount = save.prestigeCount + 1;
  const fresh = defaultSave();
  fresh.settings = settings;
  fresh.prestigeRank = next;
  fresh.prestigeCount = prestigeCount;
  fresh.totalPpEarned = 0;
  Object.assign(save, fresh);
  return next;
}

export type OfflineCompute = (awayMs: number) => OfflineSummary;

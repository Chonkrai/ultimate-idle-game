import { AudioEngine } from '../audio/hitsounds';
import { EMPTY_SKIN, loadSkin, type SkinAssets } from '../skin/loader';
import { formatNumber, formatRate } from '../util/format';
import { dist, randRange } from '../util/math';
import {
  JUDGMENT_PP,
  MAX_ACTIVE_CIRCLES,
  PRESTIGE_COST,
  PRESTIGE_MULT,
  UPGRADES,
  approachMs,
  approachRate,
  circleRadius,
  comboMultiplier,
  currentBpm,
  estimatePpPerSec,
  hitWindows,
  idleEfficiency,
  nextPrestige,
  upgradeCost,
  upgradeEffect,
} from './balance';
import {
  scheduleNextPattern,
  type ScheduledNote,
  type SequencerState,
} from './patterns';
import { JUDGMENT_COLORS, PlayfieldRenderer } from './renderer';
import {
  buyUpgrade,
  canBuy,
  canPrestige,
  doPrestige,
  loadSave,
  persistSave,
} from './state';
import type {
  Burst,
  HitCircle,
  Judgment,
  OfflineSummary,
  Particle,
  Popup,
  SaveData,
  UpgradeId,
} from './types';

export class Game {
  save: SaveData;
  skin: SkinAssets = EMPTY_SKIN;
  audio = new AudioEngine();
  renderer: PlayfieldRenderer;

  circles: HitCircle[] = [];
  popups: Popup[] = [];
  bursts: Burst[] = [];
  particles: Particle[] = [];

  cursorX = 0;
  cursorY = 0;
  cursorInField = false;
  keyPressed = false;
  cursorTrail: { x: number; y: number; t: number }[] = [];

  width = 800;
  height = 600;

  private nextCircleId = 1;
  private nextFxId = 1;
  private idleAcc = 0;
  private lastTs = 0;
  private running = false;
  private saveAcc = 0;
  private lastTrailSample = 0;
  private ppPerSecSmooth = 0;
  private recentPpWindow: { t: number; pp: number }[] = [];
  private pendingOffline: OfflineSummary | null = null;
  private onUi: (() => void) | null = null;
  private fieldEl: HTMLElement;

  /** Upcoming notes from the BPM pattern sequencer */
  private noteQueue: ScheduledNote[] = [];
  private seqState: SequencerState = { nextPatternAt: 0, lastX: 0, lastY: 0 };

  constructor(
    private canvas: HTMLCanvasElement,
    fieldEl: HTMLElement,
  ) {
    const ctx = canvas.getContext('2d');
    if (!ctx) throw new Error('Canvas 2D unavailable');
    this.renderer = new PlayfieldRenderer(canvas, ctx);
    this.fieldEl = fieldEl;

    const { save, offlineMs } = loadSave();
    this.save = save;
    this.audio.setVolume(save.settings.masterVolume);
    this.audio.hitsoundsEnabled = save.settings.hitsounds;

    if (offlineMs > 5_000) {
      this.pendingOffline = this.computeOffline(offlineMs);
      if (this.pendingOffline.earnedPp > 0) {
        this.save.pp += this.pendingOffline.earnedPp;
        this.save.totalPpEarned += this.pendingOffline.earnedPp;
      }
    }
  }

  setUiCallback(cb: () => void): void {
    this.onUi = cb;
  }

  get offlineSummary(): OfflineSummary | null {
    return this.pendingOffline;
  }

  clearOfflineSummary(): void {
    this.pendingOffline = null;
    this.onUi?.();
  }

  async init(): Promise<void> {
    this.skin = await loadSkin('./skin');
    await this.audio.loadDefaultSkinSamples('./skin');
    this.resize();
    this.bindInput();
    window.addEventListener('resize', () => this.resize());
    document.addEventListener('visibilitychange', () => {
      if (document.hidden) this.persist();
    });
    window.addEventListener('beforeunload', () => this.persist());
  }

  private lastRafTs = 0;

  start(): void {
    if (this.running) return;
    this.running = true;
    this.lastTs = performance.now();
    this.lastRafTs = this.lastTs;
    this.seqState.nextPatternAt = this.lastTs;
    const frame = (ts: number) => {
      if (!this.running) return;
      this.lastRafTs = ts;
      const dt = Math.min(100, ts - this.lastTs);
      this.lastTs = ts;
      this.update(dt, ts);
      this.draw(ts);
      requestAnimationFrame(frame);
    };
    requestAnimationFrame(frame);

    // Background / headless tabs often throttle rAF — keep idle progression alive.
    window.setInterval(() => {
      if (!this.running) return;
      const ts = performance.now();
      if (ts - this.lastRafTs < 180) return;
      const dt = Math.min(200, ts - this.lastTs);
      if (dt < 16) return;
      this.lastTs = ts;
      this.update(dt, ts);
      if (!document.hidden) this.draw(ts);
    }, 100);
  }

  resize(): void {
    const rect = this.fieldEl.getBoundingClientRect();
    this.width = Math.max(320, rect.width);
    this.height = Math.max(240, rect.height);
    this.renderer.resize(this.width, this.height);
  }

  private bindInput(): void {
    const canvas = this.canvas;

    canvas.addEventListener('pointermove', (e) => {
      const r = canvas.getBoundingClientRect();
      this.cursorX = ((e.clientX - r.left) / r.width) * this.width;
      this.cursorY = ((e.clientY - r.top) / r.height) * this.height;
      this.cursorInField = true;
      this.sampleTrail(performance.now());
    });
    canvas.addEventListener('pointerenter', () => {
      this.cursorInField = true;
    });
    canvas.addEventListener('pointerleave', () => {
      this.cursorInField = false;
      this.keyPressed = false;
    });
    canvas.addEventListener('pointerdown', (e) => {
      void this.audio.unlock();
      const r = canvas.getBoundingClientRect();
      this.cursorX = ((e.clientX - r.left) / r.width) * this.width;
      this.cursorY = ((e.clientY - r.top) / r.height) * this.height;
      this.keyPressed = true;
      this.tryHit();
    });
    canvas.addEventListener('pointerup', () => {
      this.keyPressed = false;
    });

    window.addEventListener('keydown', (e) => {
      if (e.repeat) return;
      const key = e.key.toLowerCase();
      const { keyZ, keyX } = this.save.settings;
      if (key === keyZ.toLowerCase() || key === keyX.toLowerCase()) {
        e.preventDefault();
        void this.audio.unlock();
        this.keyPressed = true;
        this.tryHit();
      }
    });
    window.addEventListener('keyup', (e) => {
      const key = e.key.toLowerCase();
      const { keyZ, keyX } = this.save.settings;
      if (key === keyZ.toLowerCase() || key === keyX.toLowerCase()) {
        this.keyPressed = false;
      }
    });
  }

  private computeOffline(awayMs: number): OfflineSummary {
    const capped = Math.min(awayMs, 1000 * 60 * 60 * 12); // 12h cap
    const rate = this.currentIdlePpPerSec();
    const earned = rate * (capped / 1000);
    const bpm = currentBpm(this.save.upgrades.tempo);
    const notesPerSec = (bpm / 60) * 0.55 * (1 + this.save.upgrades.patterns * 0.1);
    return {
      awayMs: capped,
      earnedPp: Math.floor(earned),
      estimatedHits: Math.floor(
        (capped / 1000) * notesPerSec * idleEfficiency(this.save.upgrades),
      ),
    };
  }

  currentIdlePpPerSec(): number {
    const u = this.save.upgrades;
    return estimatePpPerSec({
      ppPerHitLevel: u.ppPerHit,
      tempoLevel: u.tempo,
      patternLevel: u.patterns,
      comboBoostLevel: u.comboBoost,
      circleSizeLevel: u.circleSize,
      approachRateLevel: u.approachRate,
      auto: u.auto,
      relax: u.relax,
      autopilot: u.autopilot,
      prestige: this.save.prestigeRank,
      avgCombo: Math.max(5, Math.min(this.save.maxCombo, 30)),
    });
  }

  displayedPpPerSec(): number {
    return Math.max(this.ppPerSecSmooth, this.currentIdlePpPerSec());
  }

  private sampleTrail(now: number): void {
    if (this.save.settings.reducedMotion) return;
    if (now - this.lastTrailSample < 16) return;
    this.lastTrailSample = now;
    this.cursorTrail.push({ x: this.cursorX, y: this.cursorY, t: now });
    if (this.cursorTrail.length > 24) this.cursorTrail.shift();
  }

  private update(dt: number, now: number): void {
    this.cursorTrail = this.cursorTrail.filter((s) => now - s.t < 200);
    if (this.cursorInField || this.save.upgrades.autopilot > 0) {
      this.sampleTrail(now);
    }

    this.advanceSequencer(now);

    // Expire misses
    const windows = hitWindows();
    for (const c of this.circles) {
      if (c.hit || c.missed) continue;
      if (now > c.hitAt + windows.miss) {
        c.missed = true;
        this.applyJudgment(c, 'miss', now);
      }
    }
    this.circles = this.circles.filter((c) => {
      if (c.hit || c.missed) return now - (c.hit ? c.hitAt : c.expireAt) < 400;
      return true;
    });

    const eff = idleEfficiency(this.save.upgrades);
    if (eff > 0) {
      this.idleAcc += dt;
      const idlePollMs = 50;
      while (this.idleAcc >= idlePollMs) {
        this.idleAcc -= idlePollMs;
        this.idleHit(now, eff);
      }
    }

    this.popups = this.popups.filter((p) => now - p.born < p.life);
    this.bursts = this.bursts.filter((b) => now - b.born < b.life);
    this.particles = this.particles.filter((p) => now - p.born < p.life);

    const cutoff = now - 2000;
    this.recentPpWindow = this.recentPpWindow.filter((e) => e.t >= cutoff);
    const sum = this.recentPpWindow.reduce((a, e) => a + e.pp, 0);
    const activeRate = sum / 2;
    this.ppPerSecSmooth = this.ppPerSecSmooth * 0.9 + activeRate * 0.1;

    this.saveAcc += dt;
    if (this.saveAcc > 5000) {
      this.saveAcc = 0;
      this.persist();
    }
  }

  /**
   * Keep a short queue of beat-aligned notes and materialize circles
   * when their approach preempt begins.
   */
  private advanceSequencer(now: number): void {
    const u = this.save.upgrades;
    const bpm = currentBpm(u.tempo);
    const ap = approachMs(u.approachRate);
    const radius = circleRadius(u.circleSize);
    const pad = radius + 24;
    const windows = hitWindows();

    // Schedule ahead so approach rings have time to appear
    const horizon = now + ap + 800;
    let guard = 0;
    while (this.noteQueue.length < 24 && this.seqState.nextPatternAt < horizon && guard++ < 20) {
      scheduleNextPattern(
        this.noteQueue,
        this.seqState,
        now,
        bpm,
        u.patterns,
        pad,
        this.width,
        this.height,
        2,
      );
    }

    // Spawn when approach should start (hitAt - preempt)
    while (
      this.noteQueue.length > 0 &&
      this.activeCircleCount() < MAX_ACTIVE_CIRCLES &&
      this.noteQueue[0]!.hitAt - ap <= now
    ) {
      const note = this.noteQueue.shift()!;
      // Drop notes that are already past the miss window (tab throttle catch-up)
      if (note.hitAt + windows.miss < now) continue;
      this.circles.push({
        id: this.nextCircleId++,
        x: note.x,
        y: note.y,
        spawnAt: now,
        hitAt: note.hitAt,
        expireAt: note.hitAt + windows.miss,
        hit: false,
        missed: false,
      });
    }
  }

  private activeCircleCount(): number {
    return this.circles.filter((c) => !c.hit && !c.missed).length;
  }

  /** Public for smoke tests / autopilot helpers */
  tryHit(): void {
    const now = performance.now();
    const radius = circleRadius(this.save.upgrades.circleSize);
    const windows = hitWindows();

    let best: HitCircle | null = null;
    let bestDist = Infinity;
    for (const c of this.circles) {
      if (c.hit || c.missed) continue;
      const d = dist(this.cursorX, this.cursorY, c.x, c.y);
      if (d <= radius && d < bestDist) {
        best = c;
        bestDist = d;
      }
    }
    if (!best) return;

    const err = Math.abs(now - best.hitAt);
    let judgment: Judgment;
    if (err <= windows.perfect) judgment = '300';
    else if (err <= windows.good) judgment = '100';
    else if (err <= windows.ok) judgment = '50';
    else if (now < best.hitAt - windows.ok) {
      return;
    } else judgment = 'miss';

    best.hit = judgment !== 'miss';
    best.missed = judgment === 'miss';
    this.applyJudgment(best, judgment, now);
  }

  private idleHit(now: number, efficiency: number): void {
    const windows = hitWindows();
    let best: HitCircle | null = null;
    let bestErr = Infinity;
    for (const c of this.circles) {
      if (c.hit || c.missed) continue;
      const err = Math.abs(now - c.hitAt);
      if (err <= windows.ok && err < bestErr) {
        bestErr = err;
        best = c;
      }
    }
    if (!best) return;

    if (Math.random() > efficiency) return;

    const timing = bestErr / windows.ok;
    let judgment: Judgment;
    if (timing <= 0.35) judgment = '300';
    else if (timing <= 0.7) judgment = '100';
    else judgment = '50';
    if (Math.random() > 0.85 + efficiency * 0.12) judgment = 'miss';

    if (this.save.upgrades.autopilot > 0 && judgment !== 'miss') {
      this.cursorX += (best.x - this.cursorX) * 0.45;
      this.cursorY += (best.y - this.cursorY) * 0.45;
    }

    best.hit = judgment !== 'miss';
    best.missed = judgment === 'miss';
    this.applyJudgment(best, judgment, now, true);
  }

  private applyJudgment(
    circle: HitCircle,
    judgment: Judgment,
    now: number,
    fromIdle = false,
  ): void {
    const u = this.save.upgrades;
    if (judgment === 'miss') {
      this.save.combo = 0;
      this.save.stats.misses++;
      this.audio.playHit('miss');
      this.spawnFx(circle, 'miss', 0, now);
      this.onUi?.();
      return;
    }

    this.save.combo++;
    this.save.maxCombo = Math.max(this.save.maxCombo, this.save.combo);
    this.save.stats.totalHits++;
    if (judgment === '300') this.save.stats.hits300++;
    else if (judgment === '100') this.save.stats.hits100++;
    else this.save.stats.hits50++;

    const base = JUDGMENT_PP[judgment] * (1 + upgradeEffect('ppPerHit', u.ppPerHit));
    const combo = comboMultiplier(this.save.combo, u.comboBoost);
    const prestige = PRESTIGE_MULT[this.save.prestigeRank];
    let gained = base * combo * prestige;
    if (fromIdle) gained *= 0.85;
    gained = Math.max(1, Math.floor(gained * 100) / 100);

    this.save.pp += gained;
    this.save.totalPpEarned += gained;
    this.recentPpWindow.push({ t: now, pp: gained });

    this.audio.playHit(judgment);
    this.spawnFx(circle, judgment, gained, now);
    this.onUi?.();
  }

  private spawnFx(circle: HitCircle, judgment: Judgment, gained: number, now: number): void {
    const color = JUDGMENT_COLORS[judgment]!;
    this.popups.push({
      id: this.nextFxId++,
      x: circle.x,
      y: circle.y - 28,
      text: judgment,
      color,
      born: now,
      life: 700,
      scale: judgment === '300' ? 1.15 : 1,
    });
    if (gained > 0) {
      this.popups.push({
        id: this.nextFxId++,
        x: circle.x + 36,
        y: circle.y + 8,
        text: `+${formatNumber(gained)}`,
        color: '#a5f3fc',
        born: now,
        life: 800,
        scale: 0.85,
      });
    }
    this.bursts.push({
      id: this.nextFxId++,
      x: circle.x,
      y: circle.y,
      color,
      born: now,
      life: 450,
      radius: circleRadius(this.save.upgrades.circleSize),
    });
    if (!this.save.settings.reducedMotion && judgment !== 'miss') {
      for (let i = 0; i < 10; i++) {
        const ang = (Math.PI * 2 * i) / 10 + randRange(-0.2, 0.2);
        const spd = randRange(40, 120);
        this.particles.push({
          id: this.nextFxId++,
          x: circle.x,
          y: circle.y,
          vx: Math.cos(ang) * spd,
          vy: Math.sin(ang) * spd,
          born: now,
          life: 500,
          color,
          size: randRange(2, 4),
        });
      }
    }
  }

  private draw(now: number): void {
    const r = circleRadius(this.save.upgrades.circleSize);
    const ap = approachMs(this.save.upgrades.approachRate);
    const reduced = this.save.settings.reducedMotion;
    this.renderer.clear(this.width, this.height);

    for (const c of this.circles) {
      this.renderer.drawCircle(c, now, r, ap, this.skin, reduced);
    }
    this.renderer.drawBursts(this.bursts, now, reduced);
    this.renderer.drawParticles(this.particles, now, reduced);
    this.renderer.drawPopups(this.popups, now, reduced);

    if (this.cursorInField || this.save.upgrades.autopilot > 0) {
      this.renderer.drawCursorTrail(this.cursorTrail, now, this.skin, reduced);
      this.renderer.drawCursor(
        this.cursorX,
        this.cursorY,
        this.skin,
        this.keyPressed,
        reduced,
      );
    }
  }

  persist(): void {
    persistSave(this.save);
  }

  tryBuy(id: UpgradeId): boolean {
    const ok = buyUpgrade(this.save, id);
    if (ok) {
      this.persist();
      this.onUi?.();
    }
    return ok;
  }

  tryPrestige(): boolean {
    const next = doPrestige(this.save);
    if (!next) return false;
    this.circles = [];
    this.popups = [];
    this.bursts = [];
    this.particles = [];
    this.noteQueue = [];
    this.seqState = {
      nextPatternAt: performance.now(),
      lastX: 0,
      lastY: 0,
    };
    this.persist();
    this.onUi?.();
    return true;
  }

  updateSettings(partial: Partial<SaveData['settings']>): void {
    Object.assign(this.save.settings, partial);
    this.audio.setVolume(this.save.settings.masterVolume);
    this.audio.hitsoundsEnabled = this.save.settings.hitsounds;
    this.persist();
    this.onUi?.();
  }

  upgradeRows() {
    return UPGRADES.map((def) => {
      const level = this.save.upgrades[def.id];
      const cost = upgradeCost(def.id, level);
      const maxed = level >= def.maxLevel;
      return {
        ...def,
        level,
        cost,
        maxed,
        affordable: canBuy(this.save, def.id),
      };
    });
  }

  prestigeInfo() {
    const next = nextPrestige(this.save.prestigeRank);
    return {
      rank: this.save.prestigeRank,
      next,
      cost: PRESTIGE_COST[this.save.prestigeRank],
      mult: PRESTIGE_MULT[this.save.prestigeRank],
      nextMult: next ? PRESTIGE_MULT[next] : null,
      ready: canPrestige(this.save),
      totalPp: this.save.totalPpEarned,
    };
  }

  hud() {
    const ar = approachRate(this.save.upgrades.approachRate);
    const bpm = currentBpm(this.save.upgrades.tempo);
    return {
      pp: formatNumber(this.save.pp),
      pps: formatRate(this.displayedPpPerSec()),
      combo: this.save.combo,
      maxCombo: this.save.maxCombo,
      rank: this.save.prestigeRank,
      idleEff: idleEfficiency(this.save.upgrades),
      ar: Math.round(ar * 100) / 100,
      bpm,
    };
  }
}

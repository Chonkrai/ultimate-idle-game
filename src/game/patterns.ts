import { randRange } from '../util/math';

/** Pattern kinds unlocked by the Patterns upgrade. */
export type PatternKind = 'single' | 'burst' | 'triple' | 'stream';

export interface ScheduledNote {
  /** Absolute performance.now() when the note should be hit */
  hitAt: number;
  x: number;
  y: number;
  kind: PatternKind;
}

export interface SequencerState {
  /** Next pattern may start at/after this absolute time */
  nextPatternAt: number;
  /** Anchor for stream snakes */
  lastX: number;
  lastY: number;
}

export function beatMs(bpm: number): number {
  return 60_000 / Math.max(60, bpm);
}

/** Which pattern kinds are available at a given Patterns upgrade level. */
export function unlockedKinds(patternLevel: number): PatternKind[] {
  const kinds: PatternKind[] = ['single'];
  if (patternLevel >= 1) kinds.push('burst');
  if (patternLevel >= 3) kinds.push('triple');
  if (patternLevel >= 5) kinds.push('stream');
  return kinds;
}

function pickKind(level: number): PatternKind {
  const kinds = unlockedKinds(level);
  // Bias toward harder patterns as level rises, but keep singles common early.
  const weights = kinds.map((k) => {
    if (k === 'single') return Math.max(1, 6 - level);
    if (k === 'burst') return 2 + Math.min(4, level);
    if (k === 'triple') return 1 + Math.min(4, level - 2);
    return 1 + Math.min(5, level - 4); // stream
  });
  const total = weights.reduce((a, b) => a + b, 0);
  let r = Math.random() * total;
  for (let i = 0; i < kinds.length; i++) {
    r -= weights[i]!;
    if (r <= 0) return kinds[i]!;
  }
  return kinds[kinds.length - 1]!;
}

/** Beat offsets within a pattern (0 = downbeat). */
function offsetsFor(kind: PatternKind, patternLevel: number): number[] {
  switch (kind) {
    case 'single':
      return [0];
    case 'burst':
      // 2 notes at 1/2 beat (stamina snap)
      return [0, 0.5];
    case 'triple':
      // 3 notes at 1/2 beat
      return [0, 0.5, 1];
    case 'stream': {
      // Longer 1/2-beat streams as Patterns level rises (6 → 12 notes)
      const n = Math.min(12, 6 + Math.max(0, patternLevel - 5));
      return Array.from({ length: n }, (_, i) => i * 0.5);
    }
  }
}

function clampPos(
  x: number,
  y: number,
  pad: number,
  width: number,
  height: number,
): { x: number; y: number } {
  return {
    x: Math.min(width - pad, Math.max(pad, x)),
    y: Math.min(height - pad, Math.max(pad, y)),
  };
}

/**
 * Place notes for one pattern. Singles/bursts/triples stay clustered;
 * streams snake with small steps for speed practice.
 */
function placeNotes(
  kind: PatternKind,
  offsets: number[],
  pad: number,
  width: number,
  height: number,
  state: SequencerState,
): { x: number; y: number }[] {
  if (kind === 'single' || kind === 'burst' || kind === 'triple') {
    const ax = randRange(pad, width - pad);
    const ay = randRange(pad, height - pad);
    state.lastX = ax;
    state.lastY = ay;
    const spacing = kind === 'single' ? 0 : randRange(36, 72);
    const ang = randRange(0, Math.PI * 2);
    return offsets.map((_, i) => {
      if (i === 0) return { x: ax, y: ay };
      const p = clampPos(
        ax + Math.cos(ang) * spacing * i,
        ay + Math.sin(ang) * spacing * i,
        pad,
        width,
        height,
      );
      state.lastX = p.x;
      state.lastY = p.y;
      return p;
    });
  }

  // Stream: continuous snake from last anchor (or random start)
  let x = state.lastX || randRange(pad, width - pad);
  let y = state.lastY || randRange(pad, height - pad);
  if (x < pad || x > width - pad) x = randRange(pad, width - pad);
  if (y < pad || y > height - pad) y = randRange(pad, height - pad);
  let ang = randRange(0, Math.PI * 2);
  const step = randRange(48, 88);
  return offsets.map((_, i) => {
    if (i > 0) {
      ang += randRange(-0.7, 0.7);
      x += Math.cos(ang) * step;
      y += Math.sin(ang) * step;
      const c = clampPos(x, y, pad, width, height);
      x = c.x;
      y = c.y;
      // Bounce angle if we hit a wall
      if (x <= pad + 1 || x >= width - pad - 1) ang = Math.PI - ang;
      if (y <= pad + 1 || y >= height - pad - 1) ang = -ang;
    }
    state.lastX = x;
    state.lastY = y;
    return { x, y };
  });
}

/**
 * Schedule the next pattern onto `out`, starting at max(now-aligned beat, nextPatternAt).
 * Returns how many notes were added.
 */
export function scheduleNextPattern(
  out: ScheduledNote[],
  state: SequencerState,
  now: number,
  bpm: number,
  patternLevel: number,
  pad: number,
  width: number,
  height: number,
  /** Bars of rest between patterns (fraction of a beat used as gap after last note) */
  gapBeats = 2,
): number {
  const beat = beatMs(bpm);
  const startAt = Math.max(now, state.nextPatternAt);
  // Snap start to the next beat grid for a stable pulse feel
  const grid = Math.ceil(startAt / beat) * beat;
  const kind = pickKind(patternLevel);
  const offsets = offsetsFor(kind, patternLevel);
  const positions = placeNotes(kind, offsets, pad, width, height, state);

  for (let i = 0; i < offsets.length; i++) {
    out.push({
      hitAt: grid + offsets[i]! * beat,
      x: positions[i]!.x,
      y: positions[i]!.y,
      kind,
    });
  }

  const lastOffset = offsets[offsets.length - 1] ?? 0;
  state.nextPatternAt = grid + (lastOffset + gapBeats) * beat;
  return offsets.length;
}

# osu! Idle — Architecture & Balance

## Goals

Ship a polished desktop browser idle game with an osu!-like hit loop, meaningful upgrades, idle autos, offline earnings, prestige, and skin drop-in — targeting ≥60fps on common desktop resolutions.

## Stack choice

**TypeScript + Vite + Canvas 2D + DOM HUD**

Chosen for fast iteration with equal polish versus a Rust/WASM first pass: canvas handles the playfield at 60fps; glassmorphism UI stays in CSS; Web Audio covers hitsounds. Skin PNGs/WAVs load from `public/skin/` with procedural/synth fallbacks.

## Module map

```
src/
  main.ts              Boot + expose window.__osuIdle
  game/
    engine.ts          Simulation: sequencer, hit, idle, prestige, save hooks
    patterns.ts        BPM grid + pattern kinds (single/burst/triple/stream)
    balance.ts         AR→preempt, BPM, costs, fixed OD windows, idle PP/sec
    renderer.ts        Canvas draw: circles, approach, cursor/trail, FX
    state.ts           Save schema, load/persist, buy/prestige helpers
    types.ts           Shared types
  skin/loader.ts       Asset discovery (@2x preferred), trail-mislabel guard
  audio/hitsounds.ts   Skin WAV + synth fallback
  ui/shell.ts + styles.css   Glass HUD / upgrades / settings / offline modal
  util/format.ts       1.2K / 3.4M formatting
public/skin/           Drop-in skin + README
```

## Runtime loop

1. `requestAnimationFrame` → `update(dt)` → `draw(now)`.
2. `PatternSequencer` schedules notes on a BPM beat grid (offsets in beats); circles spawn when `hitAt - preempt` is reached. Cap active circles.
3. Approach preempt from osu! AR formula drives ring scale; expire past fixed miss window (OD-style, not upgraded).
4. Input: pointer position on canvas; Z/X (settings) or click attempts a hit on the nearest overlapping circle.
5. Judgment from `|now - hitAt|` vs fixed windows → PP, combo, FX, hitsound.
6. Idle systems attempt near-window hits at stacked efficiency (Auto / Relax / Autopilot).
7. Autosave every ~5s + on hide/unload.

### Pattern model

- **Tempo** upgrade raises BPM (base 128 + 6/level).
- **Patterns** unlock: singles → bursts (2×½-beat) → triples → streams (½-beat snakes, length scales).
- Notes snap to the beat grid; gaps of ~2 beats between patterns.

## Rendering / skins

| Layer | Asset | Notes |
|-------|-------|-------|
| Approach | `approachcircle.png` | Additive blend; procedural cyan ring fallback |
| Hit base | `hitcircle.png` or procedural combo tint | Soft yellow glow disks ≤180px ignored (trail mislabel) |
| Overlay | `hitcircleoverlay.png` | Silver ring |
| Trail | `cursortrail.png` | Additive samples behind cursor |
| Cursor | `cursor.png` | Additive large glow |
| Sound | `normal-hitclap.wav` | Else `normal-hitnormal.wav`, else synth |

## Persistence

`localStorage` key `osu-idle-save-v1`: PP, upgrades, prestige, settings, stats, `lastSaveAt`. Offline grant = estimated idle PP/sec × away time (12h cap), shown in welcome-back modal.

## Progression balance

### Judgments

| Judgment | Base PP |
|----------|---------|
| 300 | 10 |
| 100 | 5 |
| 50 | 2 |
| miss | 0 (combo reset) |

Final hit PP ≈ base × (1 + 0.15×PP Gain lv) × comboMult × prestigeMult.

Combo mult: +2%/combo (boosted by Combo Power), soft-capped after 50 with log growth.

### Upgrades

| Id | Effect / level | Base cost | Growth | Max |
|----|----------------|-----------|--------|-----|
| ppPerHit | +15% PP | 25 | 1.45 | 50 |
| circleSize | +8% radius (base radius 52px) | 40 | 1.5 | 25 |
| approachRate | +0.25 AR (base 8.5 → 11) | 60 | 1.55 | 10 |
| tempo | +6 BPM (base 128) | 80 | 1.5 | 30 |
| patterns | Unlock bursts/triples/streams | 120 | 1.65 | 12 |
| comboBoost | +20% combo strength | 100 | 1.6 | 20 |
| auto | 35% idle eff / lv | 500 | 2.2 | 10 |
| relax | 25% idle eff / lv | 2K | 2.4 | 8 |
| autopilot | 20% idle eff / lv | 8K | 2.6 | 6 |

**AR → preempt (osu!):** `AR < 5 → 1200 + 600×(5−AR)/5`; `AR ≥ 5 → 1200 − 750×(AR−5)/5` (AR5=1200, AR9=600, AR10=450, AR11=300). Judgment windows stay fixed (not OD-upgraded).

Idle efficiency stacks as `1 − Π(1 − eᵢ)`, capped at 0.92. Offline/idle PP/sec uses BPM × pattern density × quality × efficiency.

### Prestige (Rank Up)

| Rank | Mult | Cost to leave (lifetime PP) |
|------|------|------------------------------|
| D | ×1 | 5,000 |
| C | ×1.5 | 25,000 |
| B | ×2.25 | 120,000 |
| A | ×3.5 | 600,000 |
| S | ×5.5 | 3,000,000 |
| SS | ×9 | — |

Rank up resets upgrades/current PP/combo stats progress; keeps settings and permanent mult.

## UX

- Playfield-first layout; collapsible upgrades; PP & PP/sec top pill.
- Settings: volume, hitsounds, rebindable keys, reduced motion (cuts trail/particles).
- Tasteful feedback: clap/synth, burst ring, judgment + PP popups.

## Verification checklist

- [ ] Hit circle under cursor with Z/X/click
- [ ] Approach shrink + judgment popups + sound
- [ ] Buy upgrade, see effect
- [ ] Auto idle earns without input
- [ ] Prestige resets & raises mult
- [ ] Reload restores save; offline modal after gap

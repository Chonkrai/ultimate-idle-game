# osu! Idle — Native Architecture

## Goals

Ship a polished **Windows native** idle / stamina practice game with an osu!-like hit loop, upgrades, idle autos, offline earnings, prestige, and skin drop-in — targeting ≥60fps with a small release binary.

## Stack

**Rust + egui/eframe (glow) + rodio + PNG skins**

Chosen for a single `.exe`, low overhead vs Electron/browser, and deterministic playfield timing. The previous TypeScript + Vite client remains under `legacy/web/` for reference.

## Module map

```
src/
  main.rs           eframe boot (windows_subsystem in release)
  app.rs            HUD, upgrades, settings, playfield draw + input
  audio.rs          Skin WAV hitsounds + synth fallback
  skin.rs           PNG discovery beside exe / assets/skin
  game/
    engine.rs       Spawn, hit, idle, FX, prestige hooks
    balance.rs      CS4 radius, AR preempt, BPM, costs, idle efficiency
    patterns.rs     Flow-oriented singles / bursts / triples / streams / jump→stream
    stacking.rs     osu!-like stack heights + display offsets
    save.rs         JSON under %AppData%/osu-idle/
    types.rs        Shared types
assets/skin/        Drop-in skin + README
scripts/package-release.ps1   Portable zip: exe + skin/
```

## Runtime loop

1. egui `update` each frame → `Game::update(dt)` → draw playfield.
2. BPM sequencer schedules patterns on a beat grid; notes spawn when approach preempt begins.
3. Approach ring scales into the hitcircle; expire past miss window.
4. Input: pointer on playfield; **Z** / **X** or click hits the **earliest** overlapping circle (one per press).
5. Judgment from `|now - hitAt|` vs fixed windows → PP, combo, FX, hitsound.
6. Idle Auto / Relax / Autopilot stack efficiency and auto-hit near-window notes.
7. Autosave every ~5s + on exit.

## Circle size & stacking

| Item | Value |
|------|-------|
| Visual CS | Fixed **CS 4** via wiki `r = (54.4 − 4.48·CS)·1.00041` ≈ **36.495** osu!px |
| Hit radius | Same base; **Hit Radius** upgrade widens forgiveness only |
| Stacking | Lazer-style heights within `preempt × 0.7`; offset `height × scale × −6.4` |

## Progression

Balance mirrors the legacy web build: PP judgments, upgrade table (PP Gain, Hit Radius, Approach Rate, Tempo, Patterns, Combo Power, Auto, Relax, Autopilot), idle efficiency `1 − Π(1 − eᵢ)` cap 0.92, prestige ranks D→SS.

## Packaging

```powershell
.\scripts\package-release.ps1
```

Produces `release-dist/osu-idle-windows.zip` (`osu-idle.exe` + `skin/`). GitHub Release for mates comes after a playable smoke on darkrai.

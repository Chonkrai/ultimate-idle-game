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
  app.rs            HUD, Song Select, upgrades, settings, playfield draw + input
  audio.rs          Skin WAV hitsounds + synth fallback
  music.rs          Map audio Sink (rodio); clock source in Map mode
  beatmap/          .osu parse, .osz import, library, mirror, star estimate
  game/
    engine.rs       Endless + Map modes, Auto play, FX, prestige hooks
    auto.rs         Auto upgrade tree + judgment / aim helpers
    balance.rs      CS/AR/OD, costs, map unlocks, collection, Relax mult
    patterns.rs     Endless flow patterns
    stacking.rs     osu!-like stack heights + display offsets
    save.rs         JSON under %AppData%/osu-idle/ (v4+ map/auto fields)
    types.rs        Shared types
config/maps-mirror.json   Optional beatmap mirror base URL
assets/skin/        Drop-in skin + README
scripts/package-release.ps1   Portable zip: exe + skin/
```

## Runtime loop

1. egui `update` each frame → `Game::update(dt)` → draw playfield.
2. **Endless:** BPM sequencer schedules patterns; notes spawn when approach preempt begins.
3. **Map:** Song Select → load beatmap (+ audio) → spawn hitobjects by map clock → Results (grade / first-clear bonuses).
4. Approach ring scales into the hitcircle; expire past miss window.
5. Input: pointer on playfield; **Z** / **X** or click hits the **earliest** overlapping circle (one per press). Relax can auto-press under cursor.
6. Judgment from `|now - hitAt|` vs OD windows → PP, combo, FX, hitsound.
7. Idle Auto (separate upgrade tree + playlist) / Relax / Autopilot stack efficiency; Auto feeds offline at simulated rate.
8. Autosave every ~5s + on exit.

## Circle size & stacking

| Item | Value |
|------|-------|
| Visual CS | Fixed **CS 4** via wiki `r = (54.4 − 4.48·CS)·1.00041` ≈ **36.495** osu!px |
| Hit radius | Same base; **Hit Radius** upgrade widens forgiveness only |
| Stacking | Lazer-style heights within `preempt × 0.7`; offset `height × scale × −6.4` |

## Progression

- **Legacy upgrades:** PP Gain, Hit Radius, Approach Rate, Tempo, Patterns, Combo Power, Auto, Relax, Autopilot (`upgrade_def` / `UPGRADES` only).
- **Auto tree:** Accuracy / Reliability / Aim / Diff Cap / Playlist (`auto_upgrade_def`) — prestige keeps Auto levels + map collection.
- **Maps:** star-gated by prestige (or PP unlock); per-hit PP × stars × accuracy × collection (+1%/clear, soft-capped) × prestige; Relax 50%→85% PP; first-clear + grade bonuses on results.
- Idle efficiency `1 − Π(1 − eᵢ)` cap 0.92; prestige ranks D→SS.

## Packaging

```powershell
.\scripts\package-release.ps1
```

Produces `release-dist/osu-idle-windows.zip` (`osu-idle.exe` + `skin/`). GitHub Release for mates comes after a playable smoke on darkrai.

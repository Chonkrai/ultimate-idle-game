# osu! Idle

An osu!-inspired idle / incremental web game for **Joshua Bugg**.

Hover hit circles and press **Z** / **X** (or click) as approach circles shrink in. Better judgments earn more PP. Buy upgrades, unlock idle auto-players, and Rank Up (prestige) for permanent multipliers.

## Run

```bash
npm install
npm run dev
```

Open the printed local URL (default `http://localhost:5173`).

Production build:

```bash
npm run build
npm run preview
```

## Stack

- **TypeScript + Vite + Canvas 2D** — 60fps playfield, glassmorphism DOM HUD
- **Web Audio** — skin WAV hitsounds with synthesized fallback
- **localStorage** — autosave + offline earnings summary

## Architecture (short)

| Layer | Role |
|-------|------|
| `src/game/engine.ts` | Spawn / hit / idle / prestige loop |
| `src/game/balance.ts` | Costs, multipliers, windows, idle efficiency |
| `src/game/renderer.ts` | Circles, approach, cursor/trail, FX |
| `src/skin/loader.ts` | Drop-in skin assets + procedural fallbacks |
| `src/audio/hitsounds.ts` | Clap / synth hitsounds |
| `src/ui/shell.ts` | HUD, upgrades, settings, welcome-back |

Full write-up: see project docs `architecture.md` (also mirrored in-repo concepts below).

### Gameplay loop

1. Circles spawn on the playfield with approach rings.
2. Cursor over circle + key/click → judgment `300` / `100` / `50` / `miss` from timing error.
3. PP = judgment base × PP-upgrade × combo mult × prestige mult.
4. Miss resets combo.
5. Auto / Relax / Autopilot grant stacked idle efficiency while circles keep spawning.
6. Away time (capped 12h) converts idle PP/sec into a welcome-back grant.

### Progression balance (notes)

- Base 300 = **10 PP**; 100 = 5; 50 = 2.
- Upgrades: PP Gain, Circle Size, Timing Window, Spawn Rate, Combo Power, then Auto → Relax → Autopilot.
- Idle efficiency stacks with diminishing returns, capped ~92%.
- Prestige ranks **D → C → B → A → S → SS** with permanent mults **1 → 1.5 → 2.25 → 3.5 → 5.5 → 9**.
- Rank-up costs lifetime PP (5K / 25K / 120K / 600K / 3M); resets upgrades & current PP, keeps settings.

### Skin drop-in (`public/skin/`)

| Asset | Use |
|-------|-----|
| `hitcircle.png` | Optional colored base (procedural tint if missing / trail-like) |
| `hitcircleoverlay.png` | Silver ring |
| `approachcircle.png` | White approach (additive) |
| `cursor.png` | Large yellow glow cursor |
| `cursortrail.png` | Smaller yellow glow trail |
| `normal-hitclap.wav` | Hitsound |

## Controls

- **Z** / **X** — hit (rebindable in Settings)
- **Click** — hit under cursor
- Top **Upgrades** toggles the side panel; **Settings** for volume, hitsounds, keys, reduced motion

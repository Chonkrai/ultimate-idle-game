# osu! Idle (native)

osu!-inspired idle / stamina practice game for **Windows** — Rust + egui desktop exe.

Hover hit circles and press **Z** / **X** (or click) as approach circles shrink. Earn PP, buy upgrades, idle with Auto/Relax/Autopilot, and Rank Up (prestige).

## Run (dev)

```bash
cargo run --release
```

## Run (release package)

1. Download the latest **Windows** release zip from GitHub Releases.
2. Unzip anywhere.
3. Double-click `osu-idle.exe` (keep the `skin/` folder next to the exe).

Build a local package:

```powershell
.\scripts\package-release.ps1
```

Output lands in `release-dist/osu-idle-windows.zip`.

## What’s in this build

| Feature | Detail |
|---------|--------|
| Circle size | Fixed **CS 4** (`r ≈ 36.495` osu!px via wiki formula), scaled to the 512×384 playfield |
| Timing | Fixed **OD 6** hit windows (lazer formula); presses outside the 50 window do nothing |
| Approach | Approach circle scales **4× → 1×** into hit time |
| Patterns | Flow-oriented singles / bursts / triples / streams / jump→stream |
| Stacking | osu!-like stack offset + earliest-under-cursor hit (no multi-hit glitches) |
| HUD | Playfield score / accuracy / combo; upgrades stay in the idle side panel |
| Idle | PP, upgrades, AR, autos, prestige, JSON save under `%AppData%/osu-idle/` |
| Skin | Drop-in PNGs/WAV in `assets/skin/` (copied beside the exe on package) |

Gameplay timing, stacking, approach, and skin layering are **ported in Rust** from osu!lazer algorithms/feel ([ppy/osu](https://github.com/ppy/osu), MIT) — not an embedded C# Framework UI.

## Legacy web build

The previous TypeScript + Vite client lives under `legacy/web/` for reference. Prefer the native exe.

## Controls

- **Z** / **X** — hit
- **Click** — hit under cursor
- **Upgrades** / **Settings** — side panel / window

# osu! Idle (native)

osu!-inspired idle / stamina practice game for **Windows** — Rust + egui desktop exe.

Hover hit circles and press **Z** / **X** (or click) as approach circles shrink. Earn PP, buy upgrades, idle with Auto/Relax/Autopilot, and Rank Up (prestige). Play **imported beatmaps** from Song Select (`.osu` / `.osz`), or farm Endless practice patterns.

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
| Circle size | Endless: fixed **CS 4**; maps use beatmap CS |
| Timing | Endless: fixed **OD 6**; maps use beatmap OD (lazer windows) |
| Approach | Approach circle scales **4× → 1×** into hit time |
| Song Select | Browse library, import `.osu` / `.osz`, optional mirror (`config/maps-mirror.json`) |
| Patterns | Endless flow singles / bursts / triples / streams / jump→stream |
| Stacking | osu!-like stack offset + earliest-under-cursor hit (no multi-hit glitches) |
| Relax | Auto-press under cursor; starts at 50% PP, mastery toward ~85% |
| Auto | Separate upgrade tree + playlist; farms maps offline at a weaker-than-human rate |
| HUD | Playfield score / accuracy / combo; upgrades / Auto tab in the side panel |
| Idle | PP, upgrades, prestige, map collection, JSON save under `%AppData%/osu-idle/` |
| Skin | Drop-in PNGs/WAV in `assets/skin/` (copied beside the exe on package) |

Gameplay timing, stacking, approach, and skin layering are **ported in Rust** from osu!lazer algorithms/feel ([ppy/osu](https://github.com/ppy/osu), MIT) — not an embedded C# Framework UI.

## Legacy web build

The previous TypeScript + Vite client lives under `legacy/web/` for reference. Prefer the native exe.

## Controls

- **Z** / **X** — hit (Relax can auto-press)
- **Click** — hit under cursor
- **Song Select** — pick / import maps; Results after a clear
- **Upgrades** / **Auto** / **Settings** — side panel / window

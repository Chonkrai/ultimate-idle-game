# osu! Idle

Native Windows idle / stamina practice game: Rust + egui, real osu! beatmaps, upgrades, Relax, Auto.

Repo: [Chonkrai/ultimate-idle-game](https://github.com/Chonkrai/ultimate-idle-game)  
Local: `C:\Users\joshu\ultimate-idle-game`

## Run

```powershell
cargo run --release
.\scripts\package-release.ps1   # → release-dist\osu-idle\osu-idle.exe
```

Saves: `%AppData%\osu-idle\save-v3.json` (schema version field may be 4+; serde-compatible).

## Layout

```
src/
  app/           Hub UI, play HUD, results, playfield draw
  beatmap/       .osu/.osz parse, library, mirror download
  game/          Engine, balance, save, Auto, patterns
  ui/            Theme tokens + widgets
  audio.rs       Hitsounds
  music.rs       Song playback (audio clock in map mode)
  skin.rs        PNG/WAV skin load
assets/skin/     Default skin
config/          maps-mirror.json (swap mirror URLs here)
```

## Screens

- **Hub** — Songs / Upgrades / Auto / Rank / Settings  
- **Playing** — gameplay + minimal HUD (audio clock for maps)  
- **Results** — grade / PP → back to Songs  

## Notes

- Do not vendor osu!lazer; algorithms ported in Rust (MIT credit in README).  
- Prefer small local commits; push only when asked.  
- Ignore `target/` and `release-dist/` in editor index (see `.cursorignore`).
- Map play clock: `map_clock.rs` — AudioLeadIn then audio sink position (wall fallback).

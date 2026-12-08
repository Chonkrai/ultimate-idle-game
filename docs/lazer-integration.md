# osu!lazer integration recommendation

**Verdict: port algorithms and feel in Rust — do not vendor osu.Framework / the C# UI.**

## Why not embed lazer as-is

| Factor | Embed / ship C# lazer UI | Port feel in Rust (current stack) |
|--------|--------------------------|-----------------------------------|
| Efficiency | Heavy runtime (osu.Framework + deps); poor fit beside a tiny idle loop | Single native `.exe`, egui already at ≥60fps |
| Idle-game scope | Full client, menus, rulesets, beatmap IO — mostly unused | Only CS/AR/OD, stacking, approach, skin layers, HUD cues matter |
| Licensing | MIT — attribution OK either path | Same: credit [ppy/osu](https://github.com/ppy/osu) in README |
| Windows shipping | Extra framework deploy / larger footprint | `package-release.ps1` zip already matches the goal |

Embedding lazer would optimize for a clone of the full game. This project is an **idle stamina practice loop** with upgrades and offline PP — gameplay *feel* matters; Framework *chrome* does not.

## What to take from lazer

Port (already partially done, keep tightening):

- **CS / AR / OD** formulas (radius, preempt, hit windows)
- **Stacking** (heights, stack leniency, −6.4×scale offsets)
- **Approach** (4× → 1× scale into hit time)
- **Skin draw order** (approach → tinted hitcircle → overlay; later stacks on top)
- **Playfield HUD** (score / combo / accuracy layout) with idle panels kept separate

Optional later: slider/spinner rules, skin.ini parsing, audio lead-in — only if the idle loop still benefits.

## Attribution

osu!lazer is MIT. Keep a short NOTICE/README credit to ppy/osu; do not copy assets that are not clearly redistributable with the skin drop-in model.

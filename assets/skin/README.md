# Skin drop-in

Active skin: **BEBYYYYYYY[Yellow Cursor]** (That ft. Retire) — imported from `.osk`.

Place osu!-style skin assets here to override procedural graphics and synthesized hitsounds.
The loader prefers `@2x` then 1x for each slot.

| File | Purpose |
|------|---------|
| `hitcircle.png` / `@2x` | Colored hit circle body |
| `hitcircleoverlay.png` / `@2x` | Ring overlay |
| `approachcircle.png` / `@2x` | Approach ring |
| `cursor.png` / `@2x` | Cursor |
| `cursortrail.png` / `@2x` | Cursor trail |
| `normal-hitclap.wav` | Primary hitsound |
| `normal-hitnormal.wav` | Alternate hitsound |

Missing files keep the built-in vector / synth fallbacks. Soft yellow glow disks named `hitcircle(.png|@2x.png)` that are tiny are ignored (treated as trail mislabels).

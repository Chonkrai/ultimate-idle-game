# Skin drop-in

Active skin: **BEBYYYYYYY[Yellow Cursor]** (That ft. Retire) — imported from `.osk`.

Place osu!-style skin assets here to override procedural graphics and synthesized hitsounds.
The loader prefers `@2x` then 1x for each slot, parses `skin.ini` for combo colours / cursor flags,
and sizes hitcircle + overlay to **diameter = 2 × CS radius** (legacy 128px sprite space).

| File | Purpose |
|------|---------|
| `skin.ini` | Combo colours, CursorCentre / Expand / Rotate |
| `hitcircle.png` / `@2x` | Colored hit circle body (multiplicative tint) |
| `hitcircleoverlay.png` / `@2x` | Ring overlay (untinted) |
| `approachcircle.png` / `@2x` | Approach ring (combo-tinted) |
| `cursor.png` / `@2x` | Cursor — drawn at **64 osu!px × playfield scale** (centred; `CursorExpand` pulses on press) |
| `cursortrail.png` / `@2x` | Cursor trail (sized from the cursor diameter) |
| `hit300/100/50/0.png` | Optional judgment sprites |
| `normal-hitnormal.wav` | Primary hitsound (preferred) |
| `normal-hitclap.wav` | Fallback hitsound |

Missing files keep the built-in vector / synth fallbacks. Soft yellow glow disks named `hitcircle(.png|@2x.png)` that are tiny are ignored (treated as trail mislabels).

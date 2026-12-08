# Skin drop-in

Place osu!-style skin assets here to override procedural graphics and synthesized hitsounds:

| File | Purpose |
|------|---------|
| `hitcircle.png` / `@2x` | Colored hit circle body (optional — procedural tint if missing) |
| `hitcircleoverlay.png` / `@2x` | Silver ring overlay |
| `approachcircle.png` / `@2x` | White approach ring (additive) |
| `cursor.png` / `@2x` | Large yellow glow cursor (additive) |
| `cursortrail.png` / `@2x` | Smaller yellow glow trail (additive) |
| `normal-hitclap.wav` | Primary hitsound |
| `normal-hitnormal.wav` | Alternate hitsound |

Missing files keep the built-in vector / synth fallbacks. Soft yellow glow disks named `hitcircle.png` are ignored (treated as trail mislabels).

/**
 * Skin drop-in structure (osu!-style):
 *   public/skin/hitcircle.png           (optional colored base — procedural tint if missing)
 *   public/skin/hitcircleoverlay.png    (silver ring)
 *   public/skin/approachcircle.png      (white ring, additive)
 *   public/skin/cursor.png              (large yellow glow cursor, additive)
 *   public/skin/cursortrail.png         (smaller yellow glow trail, additive)
 *   public/skin/normal-hitclap.wav
 *   public/skin/normal-hitnormal.wav    (optional)
 *   public/skin/*@2x.png                (preferred when present)
 *
 * Missing assets fall back to procedural vector drawing / synth audio.
 */

export interface SkinAssets {
  /** True colored hitcircle body; null → procedural tint under overlay */
  hitcircle: HTMLImageElement | null;
  hitcircleOverlay: HTMLImageElement | null;
  approachCircle: HTMLImageElement | null;
  cursor: HTMLImageElement | null;
  cursorTrail: HTMLImageElement | null;
  loaded: boolean;
}

async function tryLoadImage(url: string): Promise<HTMLImageElement | null> {
  return new Promise((resolve) => {
    const img = new Image();
    img.onload = () => resolve(img);
    img.onerror = () => resolve(null);
    img.src = url;
  });
}

async function prefer2x(base: string): Promise<HTMLImageElement | null> {
  const hi = await tryLoadImage(`${base}@2x.png`);
  if (hi) return hi;
  return tryLoadImage(`${base}.png`);
}

/** Soft yellow glow disks (cursortrail family) are not valid hitcircle bases. */
function looksLikeTrailGlow(img: HTMLImageElement): boolean {
  return img.naturalWidth > 0 && img.naturalWidth <= 180 && img.naturalHeight <= 180;
}

export async function loadSkin(basePath = './skin'): Promise<SkinAssets> {
  const [hitcircleRaw, hitcircleOverlay, approachCircle, cursor, cursorTrail] =
    await Promise.all([
      prefer2x(`${basePath}/hitcircle`),
      prefer2x(`${basePath}/hitcircleoverlay`),
      prefer2x(`${basePath}/approachcircle`),
      prefer2x(`${basePath}/cursor`),
      prefer2x(`${basePath}/cursortrail`),
    ]);

  let hitcircle = hitcircleRaw;
  if (hitcircle && looksLikeTrailGlow(hitcircle)) {
    // Same size class as cursortrail / mislabeled glow → use procedural tint instead
    hitcircle = null;
  }

  return {
    hitcircle,
    hitcircleOverlay,
    approachCircle,
    cursor,
    cursorTrail,
    loaded: !!(
      hitcircle ||
      hitcircleOverlay ||
      approachCircle ||
      cursor ||
      cursorTrail
    ),
  };
}

export const EMPTY_SKIN: SkinAssets = {
  hitcircle: null,
  hitcircleOverlay: null,
  approachCircle: null,
  cursor: null,
  cursorTrail: null,
  loaded: false,
};

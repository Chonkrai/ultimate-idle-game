import { clamp, easeOutCubic } from '../util/math';
import type { SkinAssets } from '../skin/loader';
import type { Burst, HitCircle, Particle, Popup } from './types';

const APPROACH_COLOR = 'rgba(120, 220, 255, 0.95)';

/** Combo-tinted procedural hitcircle fills (osu!-style combo colours) */
const COMBO_COLORS = [
  { inner: '#fef9c3', mid: '#38bdf8', outer: 'rgba(56, 189, 248, 0.2)' },
  { inner: '#fce7f3', mid: '#e879f9', outer: 'rgba(232, 121, 249, 0.2)' },
  { inner: '#d1fae5', mid: '#34d399', outer: 'rgba(52, 211, 153, 0.2)' },
  { inner: '#ffedd5', mid: '#fb923c', outer: 'rgba(251, 146, 60, 0.2)' },
  { inner: '#e0e7ff', mid: '#818cf8', outer: 'rgba(129, 140, 248, 0.2)' },
];

export interface CursorSample {
  x: number;
  y: number;
  t: number;
}

export class PlayfieldRenderer {
  private dpr = 1;

  constructor(
    private canvas: HTMLCanvasElement,
    private ctx: CanvasRenderingContext2D,
  ) {}

  resize(cssWidth: number, cssHeight: number): void {
    this.dpr = Math.min(window.devicePixelRatio || 1, 2);
    this.canvas.width = Math.floor(cssWidth * this.dpr);
    this.canvas.height = Math.floor(cssHeight * this.dpr);
    this.canvas.style.width = `${cssWidth}px`;
    this.canvas.style.height = `${cssHeight}px`;
    this.ctx.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
  }

  clear(w: number, h: number): void {
    this.ctx.clearRect(0, 0, w, h);
  }

  drawCircle(
    circle: HitCircle,
    now: number,
    radius: number,
    approachMs: number,
    skin: SkinAssets,
    reducedMotion: boolean,
  ): void {
    if (circle.hit || circle.missed) return;
    const { ctx } = this;
    const approachStart = circle.hitAt - approachMs;
    const approachProgress = clamp((now - approachStart) / approachMs, 0, 1);
    const approachScale = 3.2 - approachProgress * 2.2;

    // Approach circle
    if (approachProgress < 1) {
      ctx.save();
      ctx.translate(circle.x, circle.y);
      const ar = radius * approachScale;
      if (skin.approachCircle) {
        ctx.globalCompositeOperation = 'lighter';
        ctx.globalAlpha = 0.75 + approachProgress * 0.25;
        ctx.drawImage(skin.approachCircle, -ar, -ar, ar * 2, ar * 2);
        ctx.globalCompositeOperation = 'source-over';
      } else {
        ctx.beginPath();
        ctx.arc(0, 0, ar, 0, Math.PI * 2);
        ctx.strokeStyle = APPROACH_COLOR;
        ctx.lineWidth = 3;
        ctx.globalAlpha = 0.55 + approachProgress * 0.4;
        ctx.stroke();
        ctx.beginPath();
        ctx.arc(0, 0, ar + 2, 0, Math.PI * 2);
        ctx.strokeStyle = 'rgba(56, 189, 248, 0.25)';
        ctx.lineWidth = 6;
        ctx.stroke();
      }
      ctx.restore();
    }

    // Hit circle: colored base (skin or procedural tint) → silver overlay
    ctx.save();
    ctx.translate(circle.x, circle.y);
    const pulse = reducedMotion ? 1 : 1 + Math.sin(now * 0.008 + circle.id) * 0.015;
    const r = radius * pulse;
    const combo = COMBO_COLORS[circle.id % COMBO_COLORS.length]!;

    if (skin.hitcircle) {
      const baseSize = r * 2.05;
      ctx.globalAlpha = 1;
      ctx.drawImage(skin.hitcircle, -baseSize / 2, -baseSize / 2, baseSize, baseSize);
    } else {
      // Procedural tinted disc under overlay
      const grad = ctx.createRadialGradient(0, 0, r * 0.1, 0, 0, r);
      grad.addColorStop(0, combo.inner);
      grad.addColorStop(0.55, combo.mid);
      grad.addColorStop(1, combo.outer);
      ctx.beginPath();
      ctx.arc(0, 0, r, 0, Math.PI * 2);
      ctx.fillStyle = grad;
      ctx.fill();
      // subtle rim light
      ctx.beginPath();
      ctx.arc(0, 0, r * 0.92, 0, Math.PI * 2);
      ctx.strokeStyle = 'rgba(255,255,255,0.22)';
      ctx.lineWidth = 2;
      ctx.stroke();
    }

    if (skin.hitcircleOverlay) {
      const overSize = r * 2.2;
      ctx.globalAlpha = 1;
      ctx.drawImage(skin.hitcircleOverlay, -overSize / 2, -overSize / 2, overSize, overSize);
    } else {
      ctx.beginPath();
      ctx.arc(0, 0, r * 0.98, 0, Math.PI * 2);
      ctx.strokeStyle = 'rgba(226, 232, 240, 0.9)';
      ctx.lineWidth = Math.max(2, r * 0.08);
      ctx.stroke();
      ctx.beginPath();
      ctx.arc(0, 0, r * 0.78, 0, Math.PI * 2);
      ctx.strokeStyle = 'rgba(148, 163, 184, 0.55)';
      ctx.lineWidth = Math.max(1.5, r * 0.04);
      ctx.stroke();
    }

    ctx.restore();
  }

  drawBursts(bursts: Burst[], now: number, reducedMotion: boolean): void {
    const { ctx } = this;
    for (const b of bursts) {
      const age = (now - b.born) / b.life;
      if (age < 0 || age > 1) continue;
      const t = reducedMotion ? age : easeOutCubic(age);
      ctx.save();
      ctx.globalAlpha = 1 - t;
      ctx.beginPath();
      ctx.arc(b.x, b.y, b.radius * (0.4 + t * 1.4), 0, Math.PI * 2);
      ctx.strokeStyle = b.color;
      ctx.lineWidth = 3 * (1 - t);
      ctx.stroke();
      ctx.restore();
    }
  }

  drawParticles(particles: Particle[], now: number, reducedMotion: boolean): void {
    if (reducedMotion) return;
    const { ctx } = this;
    for (const p of particles) {
      const age = (now - p.born) / p.life;
      if (age < 0 || age > 1) continue;
      const x = p.x + p.vx * age * (p.life / 1000);
      const y = p.y + p.vy * age * (p.life / 1000) + age * age * 40;
      ctx.save();
      ctx.globalAlpha = 1 - age;
      ctx.fillStyle = p.color;
      ctx.beginPath();
      ctx.arc(x, y, p.size * (1 - age * 0.5), 0, Math.PI * 2);
      ctx.fill();
      ctx.restore();
    }
  }

  drawPopups(popups: Popup[], now: number, reducedMotion: boolean): void {
    const { ctx } = this;
    for (const p of popups) {
      const age = (now - p.born) / p.life;
      if (age < 0 || age > 1) continue;
      const rise = reducedMotion ? age * 18 : easeOutCubic(age) * 36;
      const scale = reducedMotion ? 1 : 1 + (1 - age) * 0.25 * p.scale;
      ctx.save();
      ctx.translate(p.x, p.y - rise);
      ctx.scale(scale, scale);
      ctx.globalAlpha = age < 0.7 ? 1 : 1 - (age - 0.7) / 0.3;
      ctx.font = `700 ${p.text === 'miss' ? 22 : 28}px "Outfit", system-ui, sans-serif`;
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.strokeStyle = 'rgba(0,0,0,0.55)';
      ctx.lineWidth = 4;
      ctx.strokeText(p.text, 0, 0);
      ctx.fillStyle = p.color;
      ctx.fillText(p.text, 0, 0);
      ctx.restore();
    }
  }

  drawCursorTrail(
    trail: CursorSample[],
    now: number,
    skin: SkinAssets,
    reducedMotion: boolean,
  ): void {
    if (reducedMotion || trail.length < 2) return;
    const { ctx } = this;
    const maxAge = 180;
    ctx.save();
    ctx.globalCompositeOperation = 'lighter';
    for (let i = 0; i < trail.length; i++) {
      const s = trail[i]!;
      const age = now - s.t;
      if (age > maxAge) continue;
      const life = 1 - age / maxAge;
      const size = 18 + life * 16;
      if (skin.cursorTrail) {
        ctx.globalAlpha = 0.15 + life * 0.45;
        ctx.drawImage(skin.cursorTrail, s.x - size / 2, s.y - size / 2, size, size);
      } else {
        ctx.globalAlpha = 0.12 + life * 0.35;
        ctx.beginPath();
        ctx.arc(s.x, s.y, size * 0.28, 0, Math.PI * 2);
        ctx.fillStyle = '#facc15';
        ctx.fill();
      }
    }
    ctx.restore();
  }

  drawCursor(
    x: number,
    y: number,
    skin: SkinAssets,
    pressed: boolean,
    reducedMotion: boolean,
  ): void {
    const { ctx } = this;
    ctx.save();
    if (skin.cursor) {
      const s = pressed ? 48 : 58;
      ctx.globalCompositeOperation = 'lighter';
      ctx.globalAlpha = pressed ? 1 : 0.92;
      ctx.drawImage(skin.cursor, x - s / 2, y - s / 2, s, s);
      if (!reducedMotion && pressed) {
        ctx.globalAlpha = 0.4;
        ctx.drawImage(skin.cursor, x - s * 0.72, y - s * 0.72, s * 1.44, s * 1.44);
      }
      ctx.globalCompositeOperation = 'source-over';
    } else {
      const r = pressed ? 10 : 14;
      ctx.beginPath();
      ctx.arc(x, y, r, 0, Math.PI * 2);
      ctx.strokeStyle = 'rgba(250, 204, 21, 0.95)';
      ctx.lineWidth = 2;
      ctx.stroke();
      ctx.beginPath();
      ctx.arc(x, y, 3, 0, Math.PI * 2);
      ctx.fillStyle = '#fde68a';
      ctx.fill();
    }
    ctx.restore();
  }
}

export const JUDGMENT_COLORS: Record<string, string> = {
  '300': '#7dd3fc',
  '100': '#86efac',
  '50': '#fde68a',
  miss: '#fb7185',
};

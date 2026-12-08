/** Hitsounds: prefer skin WAVs, else Web Audio synth. */

export class AudioEngine {
  private ctx: AudioContext | null = null;
  private master: GainNode | null = null;
  private skinBuffers = new Map<string, AudioBuffer>();
  private unlocked = false;

  masterVolume = 0.55;
  hitsoundsEnabled = true;

  async unlock(): Promise<void> {
    if (!this.ctx) {
      this.ctx = new AudioContext();
      this.master = this.ctx.createGain();
      this.master.gain.value = this.masterVolume;
      this.master.connect(this.ctx.destination);
    }
    if (this.ctx.state === 'suspended') {
      await this.ctx.resume();
    }
    this.unlocked = true;
    await this.flushPendingDecodes();
  }

  setVolume(v: number): void {
    this.masterVolume = Math.max(0, Math.min(1, v));
    if (this.master) this.master.gain.value = this.masterVolume;
  }

  private pendingDecodes: { name: string; data: ArrayBuffer }[] = [];

  async loadSkinSample(name: string, url: string): Promise<void> {
    try {
      const res = await fetch(url);
      if (!res.ok) return;
      const buf = await res.arrayBuffer();
      // Defer AudioContext until a user gesture; keep raw bytes for later decode.
      if (!this.ctx) {
        this.pendingDecodes.push({ name, data: buf.slice(0) });
        return;
      }
      const decoded = await this.ctx.decodeAudioData(buf.slice(0));
      this.skinBuffers.set(name, decoded);
    } catch {
      // Procedural fallback remains
    }
  }

  /** Load standard skin hitsounds from public/skin (skip missing optionals to avoid 404 noise) */
  async loadDefaultSkinSamples(basePath = './skin'): Promise<void> {
    await this.loadSkinSample('normal-hitclap', `${basePath}/normal-hitclap.wav`);
    // Optional alternate — only fetch if present
    try {
      const probe = await fetch(`${basePath}/normal-hitnormal.wav`, { method: 'HEAD' });
      if (probe.ok) {
        await this.loadSkinSample('normal-hitnormal', `${basePath}/normal-hitnormal.wav`);
      }
    } catch {
      // synth / clap only
    }
  }

  private async flushPendingDecodes(): Promise<void> {
    if (!this.ctx || this.pendingDecodes.length === 0) return;
    const pending = this.pendingDecodes.splice(0);
    await Promise.all(
      pending.map(async ({ name, data }) => {
        try {
          const decoded = await this.ctx!.decodeAudioData(data.slice(0));
          this.skinBuffers.set(name, decoded);
        } catch {
          // synth fallback
        }
      }),
    );
  }

  playHit(judgment: '300' | '100' | '50' | 'miss'): void {
    if (!this.hitsoundsEnabled || this.masterVolume <= 0) return;
    void this.unlock().then(() => {
      if (!this.ctx || !this.master) return;
      if (judgment === 'miss') {
        this.synthMiss();
        return;
      }
      const clap = this.skinBuffers.get('normal-hitclap');
      const normal = this.skinBuffers.get('normal-hitnormal');
      const sample = clap ?? normal;
      if (sample) {
        const gain = judgment === '300' ? 1 : judgment === '100' ? 0.82 : 0.6;
        this.playBuffer(sample, gain);
        return;
      }
      this.synthHit(judgment);
    });
  }

  private playBuffer(buffer: AudioBuffer, gain = 1): void {
    if (!this.ctx || !this.master) return;
    const src = this.ctx.createBufferSource();
    src.buffer = buffer;
    const g = this.ctx.createGain();
    g.gain.value = gain;
    src.connect(g);
    g.connect(this.master);
    src.start();
  }

  private synthHit(judgment: '300' | '100' | '50'): void {
    if (!this.ctx || !this.master) return;
    const t = this.ctx.currentTime;
    const freqs =
      judgment === '300'
        ? [880, 1320, 1760]
        : judgment === '100'
          ? [660, 990]
          : [440, 660];

    for (let i = 0; i < freqs.length; i++) {
      const osc = this.ctx.createOscillator();
      const g = this.ctx.createGain();
      osc.type = i === 0 ? 'triangle' : 'sine';
      osc.frequency.setValueAtTime(freqs[i]!, t);
      g.gain.setValueAtTime(0.0001, t);
      g.gain.exponentialRampToValueAtTime(0.18 / (i + 1), t + 0.008);
      g.gain.exponentialRampToValueAtTime(0.0001, t + 0.12 + i * 0.02);
      osc.connect(g);
      g.connect(this.master);
      osc.start(t);
      osc.stop(t + 0.2);
    }

    const noiseDur = 0.04;
    const noiseBuf = this.ctx.createBuffer(
      1,
      Math.floor(this.ctx.sampleRate * noiseDur),
      this.ctx.sampleRate,
    );
    const data = noiseBuf.getChannelData(0);
    for (let i = 0; i < data.length; i++) data[i] = (Math.random() * 2 - 1) * (1 - i / data.length);
    const noise = this.ctx.createBufferSource();
    noise.buffer = noiseBuf;
    const ng = this.ctx.createGain();
    ng.gain.value = judgment === '300' ? 0.12 : 0.07;
    const filter = this.ctx.createBiquadFilter();
    filter.type = 'highpass';
    filter.frequency.value = 1800;
    noise.connect(filter);
    filter.connect(ng);
    ng.connect(this.master);
    noise.start(t);
  }

  private synthMiss(): void {
    if (!this.ctx || !this.master) return;
    const t = this.ctx.currentTime;
    const osc = this.ctx.createOscillator();
    const g = this.ctx.createGain();
    osc.type = 'sawtooth';
    osc.frequency.setValueAtTime(220, t);
    osc.frequency.exponentialRampToValueAtTime(80, t + 0.18);
    g.gain.setValueAtTime(0.12, t);
    g.gain.exponentialRampToValueAtTime(0.0001, t + 0.2);
    osc.connect(g);
    g.connect(this.master);
    osc.start(t);
    osc.stop(t + 0.22);
  }

  get isUnlocked(): boolean {
    return this.unlocked;
  }
}

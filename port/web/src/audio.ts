import { IzmirAudio } from "./wasm/izmir_web.js";

export type SynthModeStr = "gm" | "adlib";

export const MRV_FILES = [
  "IZBEAM1.MRV",
  "IZBOMB2.MRV",
  "IZ01.MRV",
  "IZ02.MRV",
  "IZ03.MRV",
  "IZ04.MRV",
  "IZ05.MRV",
  "IZ06.MRV",
  "IZ07.MRV",
  "IZ08.MRV",
  "IZ09.MRV",
  "IZ10.MRV",
  "IZ11.MRV",
];

type FetchBytesFn = (name: string) => Promise<Uint8Array>;

export class WebAudioController {
  private ctx: AudioContext | null = null;
  private masterGain: GainNode | null = null;
  private bgmGain: GainNode | null = null;
  private sfxGain: GainNode | null = null;
  private workletNode: AudioWorkletNode | null = null;
  private scriptNode: ScriptProcessorNode | null = null;

  private engine: IzmirAudio | null = null;
  private bnkBytes: Uint8Array | null = null;
  private sf2Bytes: Uint8Array | null = null;
  private mrvPcm: Float32Array[] = [];
  private sfxBuffers: AudioBuffer[] = [];
  private lastSfxTime = new Map<number, number>();

  private synthMode: SynthModeStr = "gm";
  private muted = false;
  private bgmVolume = 0.75;
  private sfxVolume = 0.85;

  private pendingTrack: { stem: string; looping: boolean } | null = null;
  private loadedStem: string | null = null;
  private trackPlaying = false;
  private bufferedFrames = 0;
  private feedTimer: number | null = null;
  private unlocking = false;

  constructor(private readonly fetchBytes: FetchBytesFn) {}

  async preloadAssets(): Promise<void> {
    const [bnk, ...mrvs] = await Promise.all([
      this.fetchBytes("MIRINAE.BNK"),
      ...MRV_FILES.map((f) => this.fetchBytes(f)),
    ]);
    this.bnkBytes = bnk;
    this.mrvPcm = mrvs.map((raw) => IzmirAudio.decode_mrv(raw));
  }

  async unlock(): Promise<void> {
    if (this.ctx) {
      if (this.ctx.state === "suspended") {
        await this.ctx.resume();
      }
      return;
    }
    if (this.unlocking) return;
    this.unlocking = true;
    try {
      const ctx = new AudioContext();
      if (ctx.state === "suspended") {
        await ctx.resume();
      }

      const comp = ctx.createDynamicsCompressor();
      comp.threshold.value = -8;
      comp.ratio.value = 4;

      const master = ctx.createGain();
      master.gain.value = this.muted ? 0 : 1;

      const bgmGain = ctx.createGain();
      bgmGain.gain.value = this.bgmVolume;

      const sfxGain = ctx.createGain();
      sfxGain.gain.value = this.sfxVolume;

      // Gentle 3.6kHz anti-aliasing filter for 8kHz 8-bit MRV playback
      const sfxFilter = ctx.createBiquadFilter();
      sfxFilter.type = "lowpass";
      sfxFilter.frequency.value = 3600;
      sfxFilter.Q.value = 0.707;

      bgmGain.connect(comp);
      sfxGain.connect(sfxFilter);
      sfxFilter.connect(comp);
      comp.connect(master);
      master.connect(ctx.destination);

      const engine = new IzmirAudio(ctx.sampleRate);
      if (this.bnkBytes) {
        engine.load_bnk(this.bnkBytes);
      }
      if (this.sf2Bytes) {
        engine.load_soundfont(this.sf2Bytes);
      }
      engine.set_mode(this.synthMode);

      this.sfxBuffers = this.mrvPcm.map((pcm) => {
        const buf = ctx.createBuffer(1, pcm.length, 8000);
        buf.copyToChannel(new Float32Array(pcm), 0);
        return buf;
      });

      this.ctx = ctx;
      this.masterGain = master;
      this.bgmGain = bgmGain;
      this.sfxGain = sfxGain;
      this.engine = engine;

      if (ctx.audioWorklet) {
        try {
          await ctx.audioWorklet.addModule(
            new URL("bgm-worklet.js", document.baseURI).toString()
          );
          const node = new AudioWorkletNode(ctx, "izmir-bgm-processor", {
            numberOfInputs: 0,
            numberOfOutputs: 1,
            outputChannelCount: [2],
          });
          node.port.onmessage = (ev) => {
            if (ev.data?.type === "level") {
              this.bufferedFrames = ev.data.buffered as number;
              this.pumpWorklet();
            }
          };
          node.connect(bgmGain);
          this.workletNode = node;
          this.feedTimer = window.setInterval(() => this.pumpWorklet(), 25);
        } catch (err) {
          console.warn("[izmir-audio] AudioWorklet fallback to ScriptProcessor:", err);
          this.setupScriptFallback(ctx, bgmGain, engine);
        }
      } else {
        this.setupScriptFallback(ctx, bgmGain, engine);
      }

      if (this.pendingTrack) {
        const { stem, looping } = this.pendingTrack;
        await this.playTrack(stem, looping);
      }
    } finally {
      this.unlocking = false;
    }
  }

  private setupScriptFallback(ctx: AudioContext, bgmGain: GainNode, engine: IzmirAudio) {
    const sp = ctx.createScriptProcessor(2048, 0, 2);
    sp.onaudioprocess = (ev) => {
      const outL = ev.outputBuffer.getChannelData(0);
      const outR = ev.outputBuffer.getChannelData(1);
      const frames = outL.length;
      const interleaved = engine.render_stereo(frames);
      for (let i = 0; i < frames; i++) {
        outL[i] = interleaved[i * 2];
        outR[i] = interleaved[i * 2 + 1];
      }
    };
    sp.connect(bgmGain);
    this.scriptNode = sp;
  }

  private pumpWorklet() {
    if (!this.workletNode || !this.engine || !this.trackPlaying) return;
    while (this.bufferedFrames < 6144) {
      const chunkFrames = 1024;
      const samples = this.engine.render_stereo(chunkFrames);
      this.workletNode.port.postMessage({ type: "chunk", samples }, [samples.buffer]);
      this.bufferedFrames += chunkFrames;
    }
  }

  isUnlocked(): boolean {
    return this.ctx !== null && this.ctx.state === "running";
  }

  hasSoundFont(): boolean {
    return this.engine?.has_soundfont() ?? this.sf2Bytes !== null;
  }

  getSynthMode(): SynthModeStr {
    return this.synthMode;
  }

  setSynthMode(mode: SynthModeStr) {
    this.synthMode = mode;
    if (this.engine) {
      this.engine.set_mode(mode);
      this.clearRing();
      this.pumpWorklet();
    }
  }

  async loadSoundFont(bytes: Uint8Array): Promise<void> {
    this.sf2Bytes = bytes;
    if (this.engine) {
      this.engine.load_soundfont(bytes);
      this.clearRing();
      this.pumpWorklet();
    }
  }

  setMuted(muted: boolean) {
    this.muted = muted;
    if (this.masterGain && this.ctx) {
      this.masterGain.gain.setValueAtTime(muted ? 0 : 1, this.ctx.currentTime);
    }
  }

  isMuted(): boolean {
    return this.muted;
  }

  setBgmVolume(vol: number) {
    this.bgmVolume = Math.max(0, Math.min(1.5, vol));
    if (this.bgmGain && this.ctx) {
      this.bgmGain.gain.setValueAtTime(this.bgmVolume, this.ctx.currentTime);
    }
  }

  setSfxVolume(vol: number) {
    this.sfxVolume = Math.max(0, Math.min(1.5, vol));
    if (this.sfxGain && this.ctx) {
      this.sfxGain.gain.setValueAtTime(this.sfxVolume, this.ctx.currentTime);
    }
  }

  async playTrack(stem: string, looping: boolean): Promise<void> {
    this.pendingTrack = { stem, looping };
    if (!this.engine) return;
    if (this.loadedStem === stem && this.trackPlaying) return;

    const [adlib, gm] = await Promise.all([
      this.fetchBytes(`A-I-${stem}.MUE`),
      this.fetchBytes(`S-I-${stem}.MUE`),
    ]);
    // Re-check pendingTrack in case screen switched while fetching
    if (this.pendingTrack?.stem !== stem) return;

    this.engine.load_track_pair(adlib, gm, looping);
    this.loadedStem = stem;
    this.trackPlaying = true;
    this.clearRing();
    this.engine.play();
    this.pumpWorklet();
  }

  stopTrack() {
    this.pendingTrack = null;
    this.loadedStem = null;
    this.trackPlaying = false;
    if (this.engine) {
      this.engine.stop();
      this.clearRing();
    }
  }

  playSfx(id: number, pan = 0, gain = 1) {
    if (!this.ctx || !this.sfxGain || this.muted) return;
    if (this.ctx.state !== "running") return;
    const buf = this.sfxBuffers[id];
    if (!buf) return;

    const nowMs = performance.now();
    const lastMs = this.lastSfxTime.get(id) ?? 0;
    if (nowMs - lastMs < 28) return;
    this.lastSfxTime.set(id, nowMs);

    const src = this.ctx.createBufferSource();
    src.buffer = buf;

    let tail: AudioNode = src;
    const clampedGain = Math.max(0.15, Math.min(1.25, gain));
    if (Math.abs(clampedGain - 1) > 0.02) {
      const voiceGain = this.ctx.createGain();
      voiceGain.gain.value = clampedGain;
      tail.connect(voiceGain);
      tail = voiceGain;
    }

    if (typeof this.ctx.createStereoPanner === "function" && Math.abs(pan) > 0.02) {
      const panner = this.ctx.createStereoPanner();
      panner.pan.value = Math.max(-0.85, Math.min(0.85, pan));
      tail.connect(panner);
      tail = panner;
    }

    tail.connect(this.sfxGain);
    src.start();
  }

  dispose() {
    if (this.feedTimer !== null) {
      clearInterval(this.feedTimer);
    }
    this.scriptNode?.disconnect();
    this.workletNode?.disconnect();
    void this.ctx?.close();
  }

  private clearRing() {
    this.bufferedFrames = 0;
    this.workletNode?.port.postMessage({ type: "clear" });
  }
}

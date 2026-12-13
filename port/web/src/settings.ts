export type SynthMode = "gm" | "adlib";

export interface SavedSettings {
  floorDetail: number;
  gamma: number;
  aspect43: boolean;
  aspectMode: number; // 0: 4:3 CRT, 1: 1:1 Pixel, 2: 16:9 Wide
  scanlines: boolean;
  crtMode: number; // 0: Off, 1: Scanlines, 2: Full CRT
  bloom: boolean;
  speedMode: number;
  synthMode: SynthMode;
  bgmVolume: number;
  sfxVolume: number;
  muted: boolean;
  helpKorean: boolean;
  showTouchPad: boolean;
  highScore: number;
  remaster: boolean;
  arrangeMode: boolean;
  mouseControl: boolean;
}

const STORAGE_KEY = "izmir_web_settings_v1";

function isCoarsePointer(): boolean {
  try {
    return window.matchMedia?.("(pointer: coarse)").matches ?? false;
  } catch {
    return false;
  }
}

export function defaultSettings(): SavedSettings {
  return {
    floorDetail: 0,
    gamma: 0,
    aspect43: true,
    aspectMode: 2,
    scanlines: false,
    crtMode: 0,
    bloom: true,
    speedMode: 0,
    synthMode: "gm",
    bgmVolume: 0.75,
    sfxVolume: 0.9,
    muted: false,
    helpKorean: false,
    showTouchPad: isCoarsePointer(),
    highScore: 0,
    remaster: true,
    arrangeMode: false,
    mouseControl: false,
  };
}

function clampNumber(val: unknown, fallback: number, min: number, max: number): number {
  if (typeof val !== "number" || !Number.isFinite(val)) return fallback;
  return Math.max(min, Math.min(max, val));
}

export function loadSettings(): SavedSettings {
  const defaults = defaultSettings();
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) return defaults;
    const parsed = JSON.parse(raw) as Partial<SavedSettings> | null;
    if (!parsed || typeof parsed !== "object") return defaults;

    const legacyAspect43 = typeof parsed.aspect43 === "boolean" ? parsed.aspect43 : defaults.aspect43;
    const legacyScanlines = typeof parsed.scanlines === "boolean" ? parsed.scanlines : defaults.scanlines;
    const aspectMode =
      typeof parsed.aspectMode === "number"
        ? Math.round(clampNumber(parsed.aspectMode, defaults.aspectMode, 0, 2))
        : typeof parsed.aspect43 === "boolean"
        ? legacyAspect43
          ? 0
          : 1
        : defaults.aspectMode;
    const crtMode =
      typeof parsed.crtMode === "number"
        ? Math.round(clampNumber(parsed.crtMode, defaults.crtMode, 0, 2))
        : typeof parsed.scanlines === "boolean"
        ? legacyScanlines
          ? 1
          : 0
        : defaults.crtMode;

    return {
      floorDetail: Math.round(clampNumber(parsed.floorDetail, defaults.floorDetail, 0, 2)),
      gamma: Math.round(clampNumber(parsed.gamma, defaults.gamma, 0, 5)),
      aspect43: aspectMode === 0,
      aspectMode,
      scanlines: crtMode > 0,
      crtMode,
      bloom: typeof parsed.bloom === "boolean" ? parsed.bloom : defaults.bloom,
      speedMode: Math.round(clampNumber(parsed.speedMode, defaults.speedMode, 0, 2)),
      synthMode: parsed.synthMode === "adlib" || parsed.synthMode === "gm" ? parsed.synthMode : defaults.synthMode,
      bgmVolume: clampNumber(parsed.bgmVolume, defaults.bgmVolume, 0, 1.5),
      sfxVolume: clampNumber(parsed.sfxVolume, defaults.sfxVolume, 0, 1.5),
      muted: typeof parsed.muted === "boolean" ? parsed.muted : defaults.muted,
      helpKorean: typeof parsed.helpKorean === "boolean" ? parsed.helpKorean : defaults.helpKorean,
      showTouchPad: typeof parsed.showTouchPad === "boolean" ? parsed.showTouchPad : defaults.showTouchPad,
      highScore: Math.max(0, Math.floor(clampNumber(parsed.highScore, defaults.highScore, 0, 999_999_999))),
      remaster: typeof parsed.remaster === "boolean" ? parsed.remaster : defaults.remaster,
      arrangeMode: typeof parsed.arrangeMode === "boolean" ? parsed.arrangeMode : defaults.arrangeMode,
      mouseControl: typeof parsed.mouseControl === "boolean" ? parsed.mouseControl : defaults.mouseControl,
    };
  } catch {
    return defaults;
  }
}

export function saveSettings(settings: SavedSettings): void {
  try {
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(settings));
  } catch {
    // Ignore storage quota or private browsing errors.
  }
}

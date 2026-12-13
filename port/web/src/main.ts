import init, { IzmirApp } from "./wasm/izmir_web.js";
import { WebAudioController } from "./audio.js";
import { bindTouchPad, GamepadPoller } from "./input.js";
import { loadSettings, saveSettings, type SavedSettings } from "./settings.js";

const OPENING_SEQUENCE: Array<{ file: string; delayTicks: number }> = [
  { file: "MIRE.GRP", delayTicks: 0x72 },
  { file: "A1.GRP", delayTicks: 0x50 },
  { file: "A2.GRP", delayTicks: 0x50 },
  { file: "C01.GRP", delayTicks: 0xa0 },
  { file: "A3.GRP", delayTicks: 0x72 },
  { file: "A4.GRP", delayTicks: 0x72 },
  { file: "A5.GRP", delayTicks: 0x72 },
  { file: "A6.GRP", delayTicks: 0x72 },
  { file: "A7.GRP", delayTicks: 0x72 },
  { file: "A8.GRP", delayTicks: 0x72 },
];

const STAGE_FLIS = [
  "NEW2.GRP",
  "NEW3.GRP",
  "NEW1.GRP",
  "NEW4.GRP",
  "NEW5.GRP",
  "NEW6.GRP",
  "E1.GRP",
];

const OVER_FLI = "EXIT.GRP";

const assetCache = new Map<string, Uint8Array>();

async function fetchBytes(name: string): Promise<Uint8Array> {
  const cached = assetCache.get(name);
  if (cached) return cached;
  const url = new URL(`assets/${name}`, document.baseURI);
  const resp = await fetch(url);
  if (!resp.ok) {
    throw new Error(`Failed to fetch ${url.pathname}: ${resp.status}`);
  }
  const buf = new Uint8Array(await resp.arrayBuffer());
  assetCache.set(name, buf);
  return buf;
}

async function fetchText(name: string): Promise<string> {
  const bytes = await fetchBytes(name);
  return new TextDecoder("latin1").decode(bytes);
}

interface StageInfo {
  stage: number;
  active: number;
  boss: boolean;
  bossHp: number;
  bossMaxHp: number;
  energy: number;
  shield: number;
  lives: number;
  score: number;
  paused: boolean;
  tickMs: number;
  godmode: boolean;
  remaster: boolean;
  widescreen: boolean;
  bloom: boolean;
  crtMode: number;
  particles: number;
  playStyle: "classic" | "arrange";
  bossRush: boolean;
  replaying: boolean;
  replayFrame: number;
  replayTotal: number;
  recordedFrames: number;
}

async function main() {
  if ("serviceWorker" in navigator) {
    void navigator.serviceWorker
      .register(new URL("sw.js", document.baseURI))
      .catch(() => {});
  }

  const canvas = document.getElementById("game-canvas") as HTMLCanvasElement;
  const viewportWrap = document.querySelector(".viewport-wrap") as HTMLElement;
  const badge = document.getElementById("backend-badge") as HTMLSpanElement;
  const gamepadBadge = document.getElementById("gamepad-badge") as HTMLSpanElement;
  const screenLabel = document.getElementById("screen-label") as HTMLSpanElement;
  const hiScoreLabel = document.getElementById("hi-score-label") as HTMLSpanElement;
  const fpsLabel = document.getElementById("fps-label") as HTMLSpanElement;

  const btnOpening = document.getElementById("btn-opening") as HTMLButtonElement;
  const btnMenu = document.getElementById("btn-menu") as HTMLButtonElement;
  const btnHelpEn = document.getElementById("btn-help-en") as HTMLButtonElement;
  const btnHelpKr = document.getElementById("btn-help-kr") as HTMLButtonElement;
  const stageBtns = Array.from(document.querySelectorAll<HTMLButtonElement>(".stage-btn"));

  const btnRemaster = document.getElementById("btn-remaster") as HTMLButtonElement;
  const btnDetail = document.getElementById("btn-detail") as HTMLButtonElement;
  const btnGamma = document.getElementById("btn-gamma") as HTMLButtonElement;
  const btnTint = document.getElementById("btn-tint") as HTMLButtonElement;
  const btnAspect = document.getElementById("btn-aspect") as HTMLButtonElement;
  const btnBloom = document.getElementById("btn-bloom") as HTMLButtonElement;
  const btnScanlines = document.getElementById("btn-scanlines") as HTMLButtonElement;
  const btnFullscreen = document.getElementById("btn-fullscreen") as HTMLButtonElement;
  const btnTouch = document.getElementById("btn-touch") as HTMLButtonElement;
  const btnBackendSwitch = document.getElementById("btn-backend-switch") as HTMLButtonElement;
  const touchControls = document.getElementById("touch-controls") as HTMLElement;
  const btnBossRush = document.getElementById("btn-boss-rush") as HTMLButtonElement;
  const btnPlaystyle = document.getElementById("btn-playstyle") as HTMLButtonElement;
  const btnBoss = document.getElementById("btn-boss") as HTMLButtonElement;
  const btnPause = document.getElementById("btn-pause") as HTMLButtonElement;
  const btnSpeed = document.getElementById("btn-speed") as HTMLButtonElement;
  const btnGodmode = document.getElementById("btn-godmode") as HTMLButtonElement;
  const btnMouse = document.getElementById("btn-mouse") as HTMLButtonElement;
  const btnReplayPlay = document.getElementById("btn-replay-play") as HTMLButtonElement;
  const btnReplaySave = document.getElementById("btn-replay-save") as HTMLButtonElement;
  const btnReplayLoad = document.getElementById("btn-replay-load") as HTMLButtonElement;
  const inputReplay = document.getElementById("input-replay") as HTMLInputElement;
  const btnMute = document.getElementById("btn-mute") as HTMLButtonElement;
  const btnSynth = document.getElementById("btn-synth") as HTMLButtonElement;
  const btnSf2 = document.getElementById("btn-sf2") as HTMLButtonElement;
  const inputSf2 = document.getElementById("input-sf2") as HTMLInputElement;
  const volBgm = document.getElementById("vol-bgm") as HTMLInputElement;
  const volSfx = document.getElementById("vol-sfx") as HTMLInputElement;

  const params = new URLSearchParams(window.location.search);
  const preferWebgl = params.get("backend") === "webgl";

  await init();
  const app = await IzmirApp.create(canvas, preferWebgl);
  const backend = app.backend_name();
  badge.textContent = backend;
  badge.classList.toggle("webgl", backend === "WebGL2");
  btnBackendSwitch.textContent = preferWebgl ? "Try WebGPU" : "Test WebGL2";

  const audio = new WebAudioController(fetchBytes);

  screenLabel.textContent = "Loading common assets...";
  const [
    izmirBin,
    syspal,
    pannel,
    sintable,
    enbar,
    enbar0,
    sldbar,
    sldbar0,
    g1,
    g2,
    g3,
    g4,
    g5,
    menuPcx,
    menuItemPcx,
    helpePcx,
    helpPcx,
  ] = await Promise.all([
    fetchBytes("IZMIR.BIN"),
    fetchText("SYSPAL.INC"),
    fetchText("PANNEL.INC"),
    fetchText("SINTABLE.INC"),
    fetchText("ENBAR.SPR"),
    fetchText("ENBAR0.SPR"),
    fetchText("SLDBAR.SPR"),
    fetchText("SLDBAR0.SPR"),
    fetchText("GAMMA11.DAT"),
    fetchText("GAMMA12.DAT"),
    fetchText("GAMMA13.DAT"),
    fetchText("GAMMA14.DAT"),
    fetchText("GAMMA15.DAT"),
    fetchBytes("MENU.PCX"),
    fetchBytes("MENUITEM.PCX"),
    fetchBytes("HELPE.PCX"),
    fetchBytes("HELP.PCX"),
    audio.preloadAssets(),
  ]);

  app.load_common_assets(
    izmirBin,
    syspal,
    pannel,
    sintable,
    enbar,
    enbar0,
    sldbar,
    sldbar0,
    [g1, g2, g3, g4, g5],
    menuPcx,
    menuItemPcx,
    helpePcx,
    helpPcx
  );

  type FliKind = "opening" | "interviz" | "gameover";
  let fliKind: FliKind = "opening";
  let openingIdx = 0;
  let pendingStageNo = 1;
  let gameoverLoopsLeft = 0;

  const settings: SavedSettings = loadSettings();
  let currentUiState = "opening";
  let detail = settings.floorDetail;
  let gamma = settings.gamma;
  let tint = 0;
  let aspectMode = settings.aspectMode; // 0: 4:3 CRT, 1: 1:1 Pixel, 2: 16:9 Wide
  let crtMode = settings.crtMode; // 0: Off, 1: Scanlines, 2: Full CRT
  let bloom = settings.bloom;
  let paused = false;
  let speedMode = settings.speedMode; // 0: Normal 40ms, 1: Fast 28ms, 2: Slow 60ms
  let godmode = false;
  let helpKorean = settings.helpKorean;
  let showTouchPad = settings.showTouchPad;
  let highScore = settings.highScore;
  let remaster = settings.remaster;
  let arrangeMode = settings.arrangeMode;
  let mouseControl = settings.mouseControl;
  let replaying = false;
  let bossRushActive = false;
  let lastReplayBytes: Uint8Array | null = null;
  let transitionBusy = false;

  const DETAIL_NAMES = ["1px", "2px", "4px"];
  const TINT_NAMES = ["Normal", "RedOut", "BlueOut"];
  const SPEED_MODES: Array<{ label: string; ms: number }> = [
    { label: "Normal", ms: 40 },
    { label: "Fast", ms: 28 },
    { label: "Slow", ms: 60 },
  ];

  function persistSettings() {
    settings.floorDetail = detail;
    settings.gamma = gamma;
    settings.aspect43 = aspectMode === 0;
    settings.aspectMode = aspectMode;
    settings.scanlines = crtMode > 0;
    settings.crtMode = crtMode;
    settings.bloom = bloom;
    settings.speedMode = speedMode;
    settings.synthMode = audio.getSynthMode();
    settings.bgmVolume = Number(volBgm.value) / 100;
    settings.sfxVolume = Number(volSfx.value) / 100;
    settings.muted = audio.isMuted();
    settings.helpKorean = helpKorean;
    settings.showTouchPad = showTouchPad;
    settings.highScore = highScore;
    settings.remaster = remaster;
    settings.arrangeMode = arrangeMode;
    settings.mouseControl = mouseControl;
    saveSettings(settings);
  }

  function cacheLatestReplay() {
    const bytes = app.export_replay_bytes();
    if (bytes.length > 0) {
      lastReplayBytes = bytes;
    }
  }

  app.set_remaster_mode(remaster);
  app.set_play_style(arrangeMode);
  app.set_floor_detail(detail);
  app.set_gamma(gamma);
  app.set_aspect_mode(aspectMode);
  app.set_crt_mode(crtMode);
  app.set_bloom(bloom);
  app.set_tick_ms(SPEED_MODES[speedMode].ms);
  app.set_help_korean(helpKorean);
  audio.setSynthMode(settings.synthMode);
  audio.setBgmVolume(settings.bgmVolume);
  audio.setSfxVolume(settings.sfxVolume);
  audio.setMuted(settings.muted);
  volBgm.value = String(Math.round(settings.bgmVolume * 100));
  volSfx.value = String(Math.round(settings.sfxVolume * 100));

  function syncToolbar() {
    btnOpening.classList.toggle("active", currentUiState === "opening");
    btnMenu.classList.toggle("active", currentUiState === "menu");
    btnHelpEn.classList.toggle("active", currentUiState === "help-en");
    btnHelpKr.classList.toggle("active", currentUiState === "help-kr");
    for (const b of stageBtns) {
      b.classList.toggle("active", currentUiState === `stage-${b.dataset.stage}`);
    }
    btnRemaster.textContent = remaster ? "Mode: Remaster" : "Mode: Classic (1995)";
    btnRemaster.classList.toggle("active", remaster);
    btnDetail.textContent = `Floor: ${DETAIL_NAMES[detail]} (F5)`;
    btnGamma.textContent = `Gamma: ${gamma} (F11)`;
    btnTint.textContent = `Tint: ${TINT_NAMES[tint]}`;
    const ASPECT_NAMES = ["4:3 CRT", "1:1 Pixel", "16:9 Wide"];
    const CRT_NAMES = ["Off", "Scanlines", "Full CRT"];
    const isWide = remaster && aspectMode === 2 && currentUiState.startsWith("stage-");
    canvas.classList.toggle("wide", isWide);
    const effAspect = !remaster && aspectMode === 2 ? 0 : aspectMode;
    btnAspect.textContent = `Aspect: ${ASPECT_NAMES[effAspect]}`;
    btnAspect.classList.toggle("active", isWide);
    btnBloom.textContent = bloom ? "Bloom: On" : "Bloom: Off";
    btnBloom.classList.toggle("active", remaster && bloom);
    btnScanlines.textContent = `CRT: ${CRT_NAMES[crtMode]}`;
    btnScanlines.classList.toggle("active", crtMode > 0);
    const isFull = document.fullscreenElement === viewportWrap;
    btnFullscreen.textContent = isFull ? "Exit Full" : "Fullscreen";
    btnFullscreen.classList.toggle("active", isFull);
    btnTouch.textContent = showTouchPad ? "Touch Pad: On" : "Touch Pad: Off";
    btnTouch.classList.toggle("active", showTouchPad);
    touchControls.classList.toggle("visible", showTouchPad);
    btnPause.textContent = paused ? "Resume (P)" : "Pause (P)";
    btnPause.classList.toggle("active", paused);
    btnSpeed.textContent = `Speed: ${SPEED_MODES[speedMode].label}`;
    btnGodmode.textContent = godmode ? "God: On" : "God: Off";
    btnGodmode.classList.toggle("active", godmode);
    btnPlaystyle.textContent = arrangeMode ? "Rules: Arrange" : "Rules: Classic";
    btnPlaystyle.classList.toggle("active", arrangeMode);
    btnBossRush.classList.toggle("active", bossRushActive);
    btnMouse.textContent = mouseControl ? "Mouse: On" : "Mouse: Off";
    btnMouse.classList.toggle("active", mouseControl);
    btnReplayPlay.textContent = replaying ? "Stop Replay" : "Replay Last";
    btnReplayPlay.classList.toggle("active", replaying);
    hiScoreLabel.textContent = `HI: ${String(highScore).padStart(8, "0")}`;

    if (!audio.isUnlocked()) {
      btnMute.textContent = "Audio: Click to Enable";
      btnMute.classList.remove("active");
    } else if (audio.isMuted()) {
      btnMute.textContent = "Audio: Muted";
      btnMute.classList.remove("active");
    } else {
      btnMute.textContent = "Audio: On";
      btnMute.classList.add("active");
    }
    const mode = audio.getSynthMode();
    btnSynth.textContent =
      mode === "adlib"
        ? "Music: AdLib FM"
        : audio.hasSoundFont()
        ? "Music: GM/GS (SF2)"
        : "Music: GM/GS";
  }

  function unlockAudioNow() {
    if (!audio.isUnlocked()) {
      void audio.unlock().then(() => syncToolbar());
    }
  }

  async function startOpening(idx = 0) {
    transitionBusy = true;
    try {
      fliKind = "opening";
      openingIdx = idx;
      currentUiState = "opening";
      const item = OPENING_SEQUENCE[openingIdx];
      screenLabel.textContent = `Opening FLI (${item.file})`;
      syncToolbar();
      const bytes = await fetchBytes(item.file);
      app.load_fli(bytes, item.delayTicks);
      if (openingIdx === 0) {
        audio.stopTrack();
      } else if (openingIdx === 1) {
        void audio.playTrack("PROL", false);
      }
    } finally {
      transitionBusy = false;
    }
  }

  async function startInterviz(stageNo: number) {
    transitionBusy = true;
    try {
      fliKind = "interviz";
      pendingStageNo = stageNo;
      currentUiState = "interviz";
      audio.stopTrack();
      const file = STAGE_FLIS[stageNo - 1];
      screenLabel.textContent = `Stage ${stageNo} Intro (${file})`;
      syncToolbar();
      const bytes = await fetchBytes(file);
      app.load_fli(bytes, 0x72);
    } finally {
      transitionBusy = false;
    }
  }

  async function startGameOver(loops = 5) {
    transitionBusy = true;
    try {
      fliKind = "gameover";
      gameoverLoopsLeft = loops;
      currentUiState = "gameover";
      const file = OVER_FLI;
      screenLabel.textContent = `Player Down (${file})`;
      syncToolbar();
      const bytes = await fetchBytes(file);
      app.load_fli(bytes, 0x72);
      if (loops === 5) {
        void audio.playTrack("OVER", false);
      }
    } finally {
      transitionBusy = false;
    }
  }

  function showMenu() {
    currentUiState = "menu";
    paused = false;
    app.set_paused(false);
    app.set_mode("menu");
    screenLabel.textContent = "Main Menu";
    void audio.playTrack("MENU", true);
    syncToolbar();
  }

  function showHelp(korean: boolean) {
    helpKorean = korean;
    currentUiState = korean ? "help-kr" : "help-en";
    app.set_help_korean(korean);
    app.set_mode("help");
    screenLabel.textContent = korean ? "Help (Korean)" : "Help (English)";
    persistSettings();
    syncToolbar();
  }

  async function enterStage(stageNo: number) {
    transitionBusy = true;
    try {
      currentUiState = `stage-${stageNo}`;
      paused = false;
      screenLabel.textContent = `Loading Stage ${stageNo}...`;
      syncToolbar();
      const texName = stageNo < 7 ? `TEXMAP${stageNo}.BOD` : "ENDMAP.BOD";
      const backName = `BACK${stageNo}.BOD`;
      const palName = stageNo < 7 ? `ST${stageNo}.PAL` : "END.PAL";
      const objName = stageNo < 7 ? `OBJECT${stageNo}.BOD` : "NAMEOBJ.BOD";
      const enName = `ENMAP${stageNo}.BOD`;
      const [tex, back, pal, obj, en] = await Promise.all([
        fetchBytes(texName),
        fetchBytes(backName),
        fetchBytes(palName),
        fetchBytes(objName),
        fetchBytes(enName),
      ]);
      app.load_stage(stageNo, tex, back, pal, obj, en);
      screenLabel.textContent = stageNo < 7 ? `Stage ${stageNo}` : "Stage 7 (Staff Roll)";
      const stem = stageNo < 7 ? `S${stageNo}` : "STAF";
      void audio.playTrack(stem, true);
      syncToolbar();
      canvas.focus();
    } finally {
      transitionBusy = false;
    }
  }

  btnOpening.addEventListener("click", () => void startOpening(0));
  btnMenu.addEventListener("click", () => showMenu());
  btnHelpEn.addEventListener("click", () => showHelp(false));
  btnHelpKr.addEventListener("click", () => showHelp(true));
  for (const b of stageBtns) {
    b.addEventListener("click", () => {
      cacheLatestReplay();
      bossRushActive = false;
      replaying = false;
      app.reset_run();
      void enterStage(Number(b.dataset.stage));
    });
  }
  btnBossRush.addEventListener("click", () => {
    unlockAudioNow();
    cacheLatestReplay();
    bossRushActive = true;
    replaying = false;
    app.start_boss_rush();
    void enterStage(1);
  });
  btnPlaystyle.addEventListener("click", () => {
    arrangeMode = !arrangeMode;
    app.set_play_style(arrangeMode);
    persistSettings();
    syncToolbar();
    canvas.focus();
  });

  btnRemaster.addEventListener("click", () => {
    remaster = !remaster;
    app.set_remaster_mode(remaster);
    persistSettings();
    syncToolbar();
    canvas.focus();
  });
  btnDetail.addEventListener("click", () => {
    detail = (detail + 1) % 3;
    app.set_floor_detail(detail);
    persistSettings();
    syncToolbar();
  });
  btnGamma.addEventListener("click", () => {
    gamma = (gamma + 1) % 6;
    app.set_gamma(gamma);
    persistSettings();
    syncToolbar();
  });
  btnTint.addEventListener("click", () => {
    tint = (tint + 1) % 3;
    app.set_tint(tint);
    syncToolbar();
  });
  btnAspect.addEventListener("click", () => {
    const count = remaster ? 3 : 2;
    aspectMode = (aspectMode + 1) % count;
    app.set_aspect_mode(aspectMode);
    persistSettings();
    syncToolbar();
    canvas.focus();
  });
  btnBloom.addEventListener("click", () => {
    bloom = !bloom;
    app.set_bloom(bloom);
    persistSettings();
    syncToolbar();
    canvas.focus();
  });
  btnScanlines.addEventListener("click", () => {
    crtMode = (crtMode + 1) % 3;
    app.set_crt_mode(crtMode);
    persistSettings();
    syncToolbar();
    canvas.focus();
  });
  btnFullscreen.addEventListener("click", () => {
    unlockAudioNow();
    if (document.fullscreenElement) {
      void document.exitFullscreen();
    } else {
      void viewportWrap.requestFullscreen().catch(() => {});
    }
    canvas.focus();
  });
  document.addEventListener("fullscreenchange", () => {
    syncToolbar();
    canvas.focus();
  });
  btnTouch.addEventListener("click", () => {
    showTouchPad = !showTouchPad;
    persistSettings();
    syncToolbar();
    canvas.focus();
  });
  btnBackendSwitch.addEventListener("click", () => {
    const next = new URL(window.location.href);
    if (preferWebgl) {
      next.searchParams.delete("backend");
    } else {
      next.searchParams.set("backend", "webgl");
    }
    window.location.href = next.toString();
  });
  btnBoss.addEventListener("click", () => {
    app.spawn_boss();
    canvas.focus();
  });
  btnPause.addEventListener("click", () => {
    paused = !paused;
    app.set_paused(paused);
    syncToolbar();
    canvas.focus();
  });
  btnSpeed.addEventListener("click", () => {
    speedMode = (speedMode + 1) % SPEED_MODES.length;
    app.set_tick_ms(SPEED_MODES[speedMode].ms);
    persistSettings();
    syncToolbar();
    canvas.focus();
  });
  btnGodmode.addEventListener("click", () => {
    godmode = !godmode;
    app.set_godmode(godmode);
    syncToolbar();
    canvas.focus();
  });
  btnMouse.addEventListener("click", () => {
    mouseControl = !mouseControl;
    if (!mouseControl) {
      app.set_pointer_target(false, 0, 0);
    }
    persistSettings();
    syncToolbar();
    canvas.focus();
  });
  btnReplayPlay.addEventListener("click", () => {
    if (replaying) {
      app.stop_replay();
      replaying = false;
      screenLabel.textContent = "Replay Stopped";
      syncToolbar();
      canvas.focus();
      return;
    }
    cacheLatestReplay();
    if (!lastReplayBytes || lastReplayBytes.length === 0) {
      screenLabel.textContent = "No replay recorded yet";
      return;
    }
    try {
      const stageNo = app.arm_replay(lastReplayBytes);
      replaying = true;
      bossRushActive = false;
      void enterStage(stageNo);
    } catch (err) {
      console.error(err);
      screenLabel.textContent = "Invalid replay";
    }
  });
  btnReplaySave.addEventListener("click", () => {
    cacheLatestReplay();
    if (!lastReplayBytes || lastReplayBytes.length === 0) {
      screenLabel.textContent = "No replay recorded yet";
      return;
    }
    const blob = new Blob([lastReplayBytes.slice().buffer], { type: "application/octet-stream" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `izmir-stage-${app.current_stage_no()}.izrp`;
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
    canvas.focus();
  });
  btnReplayLoad.addEventListener("click", () => {
    inputReplay.click();
  });
  inputReplay.addEventListener("change", () => {
    const file = inputReplay.files?.[0];
    if (!file) return;
    void file.arrayBuffer().then(async (ab) => {
      const bytes = new Uint8Array(ab);
      try {
        const stageNo = app.arm_replay(bytes);
        lastReplayBytes = bytes;
        replaying = true;
        bossRushActive = false;
        await enterStage(stageNo);
      } catch (err) {
        console.error(err);
        screenLabel.textContent = "Invalid .izrp replay file";
      } finally {
        inputReplay.value = "";
      }
    });
  });

  btnMute.addEventListener("click", () => {
    if (!audio.isUnlocked()) {
      void audio.unlock().then(() => {
        persistSettings();
        syncToolbar();
      });
    } else {
      audio.setMuted(!audio.isMuted());
      persistSettings();
      syncToolbar();
    }
    canvas.focus();
  });
  btnSynth.addEventListener("click", () => {
    unlockAudioNow();
    const next = audio.getSynthMode() === "gm" ? "adlib" : "gm";
    audio.setSynthMode(next);
    persistSettings();
    syncToolbar();
    canvas.focus();
  });
  btnSf2.addEventListener("click", () => {
    unlockAudioNow();
    inputSf2.click();
  });
  inputSf2.addEventListener("change", () => {
    const file = inputSf2.files?.[0];
    if (!file) return;
    void file.arrayBuffer().then(async (ab) => {
      await audio.unlock();
      await audio.loadSoundFont(new Uint8Array(ab));
      audio.setSynthMode("gm");
      persistSettings();
      syncToolbar();
    });
  });
  volBgm.addEventListener("input", () => {
    unlockAudioNow();
    audio.setBgmVolume(Number(volBgm.value) / 100);
    persistSettings();
  });
  volSfx.addEventListener("input", () => {
    unlockAudioNow();
    audio.setSfxVolume(Number(volSfx.value) / 100);
    persistSettings();
  });

  window.addEventListener(
    "pointerdown",
    (ev) => {
      if (ev.target !== btnMute) {
        unlockAudioNow();
      }
    },
    { passive: true }
  );

  window.addEventListener("keydown", (ev) => {
    unlockAudioNow();
    if (
      [
        "ArrowUp",
        "ArrowDown",
        "ArrowLeft",
        "ArrowRight",
        "Space",
        "AltLeft",
        "AltRight",
        "F5",
        "F7",
        "F8",
        "F11",
      ].includes(ev.code)
    ) {
      ev.preventDefault();
    }
    if (ev.code === "F5") {
      detail = (detail + 1) % 3;
      persistSettings();
      syncToolbar();
    } else if (ev.code === "F11") {
      gamma = (gamma + 1) % 6;
      persistSettings();
      syncToolbar();
    } else if (ev.code === "KeyP" && currentUiState.startsWith("stage-")) {
      paused = !paused;
      syncToolbar();
    }
    app.set_key(ev.code, true);
  });

  window.addEventListener("keyup", (ev) => {
    app.set_key(ev.code, false);
  });

  let startMappedKey: string | null = null;
  function handleVirtualKey(code: string, pressed: boolean) {
    if (pressed) {
      unlockAudioNow();
    }
    if (code === "GamepadStart") {
      if (pressed) {
        startMappedKey = currentUiState.startsWith("stage-") ? "KeyP" : "Enter";
        if (startMappedKey === "KeyP") {
          paused = !paused;
          syncToolbar();
        }
        app.set_key(startMappedKey, true);
      } else if (startMappedKey) {
        app.set_key(startMappedKey, false);
        startMappedKey = null;
      }
      return;
    }
    if (code === "KeyP" && pressed && currentUiState.startsWith("stage-")) {
      paused = !paused;
      syncToolbar();
    }
    app.set_key(code, pressed);
  }

  bindTouchPad(touchControls, (code, pressed) => {
    handleVirtualKey(code, pressed);
  });
  const gamepadPoller = new GamepadPoller();
  let lastGamepadConnected = false;

  const PREFETCH_ASSETS = [
    "NEW2.GRP",
    "TEXMAP1.BOD",
    "BACK1.BOD",
    "ST1.PAL",
    "OBJECT1.BOD",
    "ENMAP1.BOD",
    "A-I-MENU.MUE",
    "S-I-MENU.MUE",
    "A-I-S1.MUE",
    "S-I-S1.MUE",
  ];
  const scheduleIdle =
    (window as Window & { requestIdleCallback?: (cb: () => void) => number }).requestIdleCallback ??
    ((cb: () => void) => window.setTimeout(cb, 1200));
  scheduleIdle(() => {
    void (async () => {
      for (const name of PREFETCH_ASSETS) {
        try {
          await fetchBytes(name);
        } catch {
          // Ignore prefetch errors.
        }
      }
    })();
  });

  canvas.addEventListener("pointermove", (ev) => {
    if (!mouseControl || !currentUiState.startsWith("stage-") || replaying || ev.pointerType === "touch") {
      return;
    }
    const rect = canvas.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return;
    const nx = Math.max(0, Math.min(1, (ev.clientX - rect.left) / rect.width));
    const ny = Math.max(0, Math.min(1, (ev.clientY - rect.top) / rect.height));
    const isWide = remaster && aspectMode === 2;
    const minX = isWide ? -53 : 0;
    const spanW = isWide ? 426 : 320;
    const vx = minX + nx * spanW - 21;
    const vy = (ny / 0.75) * 104 - 20;
    app.set_pointer_target(true, vx, vy);
  });
  canvas.addEventListener("pointerleave", () => {
    app.set_pointer_target(false, 0, 0);
  });
  canvas.addEventListener("pointerdown", (ev) => {
    if (!mouseControl || !currentUiState.startsWith("stage-") || replaying || ev.pointerType === "touch") {
      return;
    }
    unlockAudioNow();
    canvas.focus();
    if (ev.button === 0) {
      app.set_key("ControlLeft", true);
    } else if (ev.button === 2) {
      app.set_key("AltLeft", true);
    }
  });
  canvas.addEventListener("pointerup", (ev) => {
    if (!mouseControl || ev.pointerType === "touch") return;
    if (ev.button === 0) {
      app.set_key("ControlLeft", false);
    } else if (ev.button === 2) {
      app.set_key("AltLeft", false);
    }
  });
  canvas.addEventListener("contextmenu", (ev) => {
    if (mouseControl && currentUiState.startsWith("stage-")) {
      ev.preventDefault();
    }
  });

  canvas.addEventListener("click", () => {
    canvas.focus();
    if (transitionBusy) return;
    if (currentUiState === "opening") {
      showMenu();
    } else if (currentUiState === "interviz") {
      void enterStage(pendingStageNo);
    } else if (currentUiState === "gameover") {
      const remaining = app.consume_life_on_gameover();
      if (remaining > 0) {
        void enterStage(app.current_stage_no());
      } else {
        showMenu();
      }
    }
  });

  const ro = new ResizeObserver(() => {
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const w = Math.max(320, Math.floor(canvas.clientWidth * dpr));
    const h = Math.max(200, Math.floor(canvas.clientHeight * dpr));
    canvas.width = w;
    canvas.height = h;
    app.resize(w, h);
  });
  ro.observe(canvas);

  await startOpening(0);

  let lastTime = performance.now();
  let fpsCount = 0;
  let fpsTimer = 0;

  function frame(now: number) {
    const dt = now - lastTime;
    lastTime = now;
    const padConnected = gamepadPoller.poll(
      handleVirtualKey,
      (ax, ay) => app.set_analog_move(ax, ay),
      currentUiState.startsWith("stage-") && !replaying
    );
    if (padConnected !== lastGamepadConnected) {
      lastGamepadConnected = padConnected;
      gamepadBadge.hidden = !padConnected;
    }
    fpsCount += 1;
    fpsTimer += dt;
    if (fpsTimer >= 500) {
      const fps = Math.round((fpsCount * 1000) / fpsTimer);
      if (currentUiState.startsWith("stage-")) {
        const info = JSON.parse(app.stage_info_json()) as StageInfo | null;
        if (info) {
          if (info.score > highScore) {
            highScore = info.score;
            hiScoreLabel.textContent = `HI: ${String(highScore).padStart(8, "0")}`;
            persistSettings();
          }
          if (info.paused !== paused || info.replaying !== replaying || info.bossRush !== bossRushActive) {
            paused = info.paused;
            replaying = info.replaying;
            bossRushActive = info.bossRush;
            syncToolbar();
          }
          const bossText = info.boss
            ? info.bossMaxHp > 0
              ? ` · BOSS ${info.bossHp}/${info.bossMaxHp}`
              : " · BOSS"
            : "";
          const replayText = info.replaying
            ? ` · REPLAY ${info.replayFrame}/${info.replayTotal}`
            : info.bossRush
            ? " · RUSH"
            : "";
          fpsLabel.textContent = `${fps} FPS · HP:${info.energy} · Lives:${info.lives} · obj:${info.active}${bossText}${replayText}${
            info.paused ? " · PAUSED" : ""
          }`;
        } else {
          fpsLabel.textContent = `${fps} FPS`;
        }
      } else {
        fpsLabel.textContent = `${fps} FPS`;
      }
      fpsCount = 0;
      fpsTimer = 0;
    }

    const evt = app.tick_and_render(dt);
    const sfxList = app.drain_sfx_events();
    for (let i = 0; i + 2 < sfxList.length; i += 3) {
      audio.playSfx(sfxList[i], sfxList[i + 1], sfxList[i + 2]);
    }
    if (!transitionBusy && evt !== "ok") {
      if (evt === "fli_done") {
        if (fliKind === "opening") {
          if (openingIdx + 1 < OPENING_SEQUENCE.length) {
            void startOpening(openingIdx + 1);
          } else {
            showMenu();
          }
        } else if (fliKind === "interviz") {
          void enterStage(pendingStageNo);
        } else if (fliKind === "gameover") {
          if (gameoverLoopsLeft > 1) {
            void startGameOver(gameoverLoopsLeft - 1);
          } else {
            const remaining = app.consume_life_on_gameover();
            if (remaining > 0) {
              void enterStage(app.current_stage_no());
            } else {
              showMenu();
            }
          }
        }
      } else if (evt === "menu_start") {
        app.reset_run();
        void startInterviz(1);
      } else if (evt === "menu_help") {
        showHelp(false);
      } else if (evt === "menu_quit" || evt === "menu_idle") {
        void startOpening(0);
      } else if (evt === "help_back" || evt === "stage_escape") {
        if (evt === "stage_escape") {
          cacheLatestReplay();
          replaying = false;
          bossRushActive = false;
          app.stop_replay();
        }
        showMenu();
      } else if (evt === "replay_done") {
        replaying = false;
        screenLabel.textContent = "Replay Complete";
        syncToolbar();
      } else if (evt === "stage_clear") {
        cacheLatestReplay();
        const nextStage = app.current_stage_no();
        if (nextStage <= 7) {
          if (bossRushActive) {
            void enterStage(nextStage);
          } else {
            void startInterviz(nextStage);
          }
        } else {
          bossRushActive = false;
          showMenu();
        }
      } else if (evt === "stage_dead") {
        cacheLatestReplay();
        bossRushActive = false;
        void startGameOver(5);
      }
    }

    requestAnimationFrame(frame);
  }

  requestAnimationFrame(frame);
}

main().catch((err) => {
  console.error(err);
  const label = document.getElementById("screen-label");
  if (label) label.textContent = `Error: ${err instanceof Error ? err.message : String(err)}`;
});

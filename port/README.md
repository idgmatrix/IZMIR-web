# IZMIR (1995) — WebGPU / WASM Port & Remaster

Modern browser port & optional multi-stage Remaster of **IZMIR** (1995, Mirinae Software, DOS4GW + 32-bit TASM Mode X + Watcom C/C++) using **Rust/WASM + `wgpu` (WebGPU primary with automatic WebGL2 fallback) + Web Audio (GM/GS + AdLib OPL2 FM + `.MRV` SFX)**.

All original DOS source and data files in the repository root remain untouched; the entire port lives under `port/`.

## Workspace Crates

- `port/crates/izmir-assets` — Parsers for original DOS assets: headerless/headered PCX, `.BOD`/`.PAL` stage maps, `IZMIR.BIN` LE object sprite extractor (`cops_dat`), Autodesk `.GRP` FLI animations, `LZEXE`-compressed `.MUE` music to SMF MIDI, `MIRINAE.BNK` OPL2 instruments, `.MRV` digitized SFX, and text data tables (`.INC`/`.SPR`/`.DAT`). Also includes `izmir-verify`.
- `port/crates/izmir-core` — Fixed-timestep 25Hz deterministic gameplay engine: 40-slot object pool, Stage 1–7 course bytecode VM, `ENMAP` placement, sprite & beam collision, `RedOut`/`BlueOut` flashes, pause/speed/godmode, campaign loop (`STAGE 1..7` + `EXIT.GRP`), **Classic vs Arrange** rules, **Boss Rush**, proportional analog movement, and **`.izrp` deterministic input replays**.
- `port/crates/izmir-audio` — Real-time synthesizers: custom OPL2 FM synthesizer (`A-I-*.MUE` + `MIRINAE.BNK`), built-in GM/GS PCM/FM synthesizer + `rustysynth` custom SoundFont2 (`.sf2`) playback (`S-I-*.MUE`), and `.MRV` 8-bit unsigned SFX resampler/DC-remover.
- `port/crates/izmir-web` — `wasm-bindgen` + `wgpu 24` renderer (`960×600` bilinear Remaster + `320×200` Classic paths, 16:9 widescreen, 240×150 bloom extract/blur, dynamic floor lighting, 256-particle system, drop shadows, reticle, boss HP bar, Full CRT shader) and WASM audio/engine bindings.
- `port/web` — TypeScript + Vite PWA web frontend (`manifest.webmanifest`, `sw.js`, `localStorage` settings & high-score persistence, Gamepad analog/button polling, Mouse follow aim/fire, multi-touch virtual pad, `.izrp` replay save/load, fullscreen, and standalone `dist/assets` staging).

## Development & Build Commands

### 1. Rust tests (native host crates)
```powershell
cargo test --offline --manifest-path D:\IZMIR\port\Cargo.toml -p izmir-assets -p izmir-core -p izmir-audio
```

### 2. Rebuild WASM & JS bindings (after editing `port/crates/*`)
```powershell
cargo build --offline --manifest-path D:\IZMIR\port\Cargo.toml --package izmir-web --target wasm32-unknown-unknown --release
wasm-bindgen --target web --out-dir D:\IZMIR\port\web\src\wasm D:\IZMIR\port\target\wasm32-unknown-unknown\release\izmir_web.wasm
```

### 3. Vite dev server (serves root assets directly at `/assets/*`)
```powershell
cd D:\IZMIR\port\web
npm run dev
```

### 4. Standalone production bundle & preview (PWA-ready)
```powershell
cd D:\IZMIR\port\web
npm run build:prod
npm run preview
```
`build:prod` type-checks, builds `dist/`, and runs `scripts/stage-assets.mjs` to copy all 107 required DOS game assets into `dist/assets/`.

## Controls

| Input | Action |
|---|---|
| `Arrow Keys` / `WASD` / Touch D-Pad / Gamepad Analog Stick / Mouse (`Mouse: On`) | Move ship / Menu cursor |
| `Ctrl` / `Z` / `Space` / Left Click (`Mouse: On`) / `FIRE` / Gamepad `A`/`X`/`RT` | Fire primary beam |
| `Alt` / `X` / Right Click (`Mouse: On`) / `WEAPON` / Gamepad `B`/`Y`/`LB`/`RB` | Fire secondary weapon |
| `Enter` / Gamepad `Start` (Menu/FLI) | Confirm / Skip |
| `P` / `PAUSE` / Gamepad `Start` (Stage) | Pause / Resume |
| `Esc` / `MENU` / Gamepad `Select` | Return to Main Menu |
| `F5` | Cycle floor detail in Classic mode (`1px` / `2px` / `4px`) |
| `F7` / `F8` | Speed adjustment |
| `F11` | Cycle gamma (`0..5`) |

## Graphics, Gameplay & Audio Modes

- **Remaster vs Classic (1995)**: Live toggle between 60+ FPS interpolated high-res (`960×600`) bilinear floor + fog + shadows + reticle + boss HP bar + dynamic floor lights + bloom + particles + optional `16:9 Wide` / `Full CRT` and 100% original `320×200` `Classic (1995)` mode.
- **Rules (`Classic` vs `Arrange`) & `Boss Rush`**: `Arrange` grants full 21 energy, starting shield, +1 beam damage, tighter hurtbox, and hit invulnerability frames. `Boss Rush` jumps directly into Stage 1–6 boss battles -> Stage 7 ending.
- **Deterministic Replays (`.izrp`)**: Live gameplay is recorded per tick; click `Replay Last` to watch instantly or `Save .izrp` / `Load .izrp` to export/import deterministic replay files.
- **WebGPU & WebGL2**: Automatically selects WebGPU when available and falls back to WebGL2 (`downlevel_webgl2_defaults`). Append `?backend=webgl` or click `Test WebGL2` to force WebGL2.
- **Music (`GM/GS` vs `AdLib FM`)**: Defaults to GM/GS (`S-I-*.MUE`); toggle `Music: GM/GS` / `Music: AdLib FM` live on the same measure/tick via `A-I-*.MUE` + `MIRINAE.BNK`, or load any local `.sf2` SoundFont file.

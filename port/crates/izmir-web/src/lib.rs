mod atlas;
mod audio;
mod particles;
mod renderer;

pub use audio::IzmirAudio;

use std::collections::{HashMap, HashSet};
use std::f32::consts::TAU;

use izmir_assets::bod::{BackPic, EnMap, ObjectBank, TexMap, STAGE_MAX_OBJ};
use izmir_assets::cops_bin::CopsDat;
use izmir_assets::fli::{FliAnimation, FliDecoder};
use izmir_assets::palette::{Palette, PaletteTint};
use izmir_assets::pcx::PcxImage;
use izmir_assets::sprite::Sprite;
use izmir_assets::text_data::{parse_gamma_lut, parse_sintable, parse_syspal, parse_tasm_sprite};
use izmir_core::types::{
    DamageTint, InputState, PlayStyle, RunState, SfxEvent, SpriteBankId, SpriteDimLookup,
    StageFlag, BEAMNO, BEAM_START, BULLETNO, BULLET_START, FLAMENO, FLAME_START, PERS,
};
use izmir_core::{ReplayData, ReplayFrame, StageSim};
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

use crate::atlas::{AtlasRegion, SpriteAtlasBuilder};
use crate::particles::ParticleSystem;
use crate::renderer::{FloorUniforms, OverlayInstance, Renderer, SpriteInstance};

#[derive(Clone, Copy, PartialEq, Eq)]
enum AppMode {
    Fli,
    Menu,
    Help,
    Stage,
}

struct CommonRegions {
    pannel: AtlasRegion,
    enbar: AtlasRegion,
    enbar0: AtlasRegion,
    sldbar: AtlasRegion,
    sldbar0: AtlasRegion,
    player_no: AtlasRegion,
    panback: AtlasRegion,
    wnumback: AtlasRegion,
    snumback: AtlasRegion,
    wnumber: Vec<AtlasRegion>,
    snumber: Vec<AtlasRegion>,
    cops: Vec<AtlasRegion>,
    ship: Vec<AtlasRegion>,
    beam2: Vec<AtlasRegion>,
    beam3: Vec<AtlasRegion>,
    flm1: Vec<AtlasRegion>,
    flm2: Vec<AtlasRegion>,
    flm3: Vec<AtlasRegion>,
    bullet1: Vec<AtlasRegion>,
    bullet2: Vec<AtlasRegion>,
    gcl: Vec<AtlasRegion>,
    valk: Vec<AtlasRegion>,
    bigf: Vec<AtlasRegion>,
    items: [Vec<AtlasRegion>; 8],
    menu_start: [AtlasRegion; 2],
    menu_help: [AtlasRegion; 2],
    menu_quit: [AtlasRegion; 2],
}

impl CommonRegions {
    fn region(&self, bank: SpriteBankId, frame: usize) -> Option<AtlasRegion> {
        let slice = match bank {
            SpriteBankId::StageTable(_) => return None,
            SpriteBankId::Cops => &self.cops,
            SpriteBankId::Ship => &self.ship,
            SpriteBankId::Beam2 => &self.beam2,
            SpriteBankId::Beam3 => &self.beam3,
            SpriteBankId::Flm1 => &self.flm1,
            SpriteBankId::Flm2 => &self.flm2,
            SpriteBankId::Flm3 => &self.flm3,
            SpriteBankId::Bullet1 => &self.bullet1,
            SpriteBankId::Bullet2 => &self.bullet2,
            SpriteBankId::Gcl => &self.gcl,
            SpriteBankId::Valk => &self.valk,
            SpriteBankId::BigF => &self.bigf,
            SpriteBankId::Item1 => &self.items[0],
            SpriteBankId::Item2 => &self.items[1],
            SpriteBankId::Item3 => &self.items[2],
            SpriteBankId::Item4 => &self.items[3],
            SpriteBankId::Item5 => &self.items[4],
            SpriteBankId::Item6 => &self.items[5],
            SpriteBankId::Ien => &self.items[6],
            SpriteBankId::Isld => &self.items[7],
        };
        slice.get(frame).copied()
    }
}

struct CommonAssets {
    syspal: [[u8; 3]; 76],
    sintable: [i16; 256],
    gammas: [[u8; 64]; 5],
    menu_pcx: PcxImage,
    helpe_pcx: PcxImage,
    help_pcx: PcxImage,
    base_atlas: SpriteAtlasBuilder,
    regions: CommonRegions,
}

struct StageAtlasLookup<'a> {
    common: &'a CommonRegions,
    stage_tables: &'a HashMap<u32, Vec<AtlasRegion>>,
}

impl<'a> StageAtlasLookup<'a> {
    fn get_region(&self, bank: SpriteBankId, frame: usize) -> Option<AtlasRegion> {
        match bank {
            SpriteBankId::StageTable(off) => self.stage_tables.get(&off)?.get(frame).copied(),
            other => self.common.region(other, frame),
        }
    }
}

impl<'a> SpriteDimLookup for StageAtlasLookup<'a> {
    fn sprite_dims(&self, bank: SpriteBankId, frame: usize) -> Option<(u16, u16)> {
        let r = self.get_region(bank, frame)?;
        Some((r.width, r.height))
    }
}

struct StageState {
    sim: StageSim,
    palette: Palette,
    back_region: AtlasRegion,
    horizon_row_indices: Vec<u8>,
    horizon_rgb: [f32; 3],
    stage_tables: HashMap<u32, Vec<AtlasRegion>>,
    tick_acc_ms: f64,
}

struct ActiveFli {
    anim: FliAnimation,
    frame_delay_ms: f64,
    elapsed_ms: f64,
    framebuffer: Vec<u8>,
    palette: Palette,
    frame_index: u16,
    finished: bool,
}

impl ActiveFli {
    fn new(anim: FliAnimation, delay_ticks: u32) -> Result<Self, String> {
        let mut dec = anim.decoder();
        let has_first = dec.next_frame().map_err(|e| e.to_string())?;
        let fb = dec.framebuffer.clone();
        let pal = dec.palette.clone();
        let frame_delay_ms = (f64::from(delay_ticks.max(1)) * 1000.0) / 1164.0;
        Ok(Self {
            anim,
            frame_delay_ms,
            elapsed_ms: 0.0,
            framebuffer: fb,
            palette: pal,
            frame_index: u16::from(has_first),
            finished: !has_first,
        })
    }

    fn advance(&mut self, dt_ms: f64) -> Result<bool, String> {
        if self.finished {
            return Ok(true);
        }
        self.elapsed_ms += dt_ms;
        if self.elapsed_ms < self.frame_delay_ms {
            return Ok(false);
        }
        self.elapsed_ms -= self.frame_delay_ms;

        let target = self.frame_index + 1;
        if target > self.anim.header.frames {
            self.finished = true;
            return Ok(true);
        }
        let mut dec: FliDecoder<'_> = self.anim.decoder();
        for _ in 0..target {
            if !dec.next_frame().map_err(|e| e.to_string())? {
                self.finished = true;
                return Ok(true);
            }
        }
        self.framebuffer = dec.framebuffer;
        self.palette = dec.palette;
        self.frame_index = target;
        Ok(false)
    }
}

#[wasm_bindgen]
pub struct IzmirApp {
    renderer: Renderer,
    mode: AppMode,
    common: Option<CommonAssets>,
    stage: Option<StageState>,
    fli: Option<ActiveFli>,
    run_state: RunState,

    menu_idx: usize,
    menu_idle_ms: f64,
    help_korean: bool,

    gamma_no: u8,
    manual_tint: PaletteTint,
    last_applied_tint: PaletteTint,
    floor_detail: u8,
    aspect_mode: u8,
    crt_mode: u8,
    bloom_enabled: bool,
    remaster_mode: bool,
    shake_trauma: f32,
    shake_phase: f32,
    particles: ParticleSystem,
    prev_flame_active: [bool; FLAMENO],
    prev_red_tint: bool,

    paused: bool,
    tick_ms: f64,
    godmode_cheat: bool,
    play_style: PlayStyle,
    boss_rush: bool,
    analog_x: i8,
    analog_y: i8,
    pointer_active: bool,
    pointer_target_x: f32,
    pointer_target_y: f32,
    recorder: Option<ReplayData>,
    last_replay: Option<ReplayData>,
    pending_replay: Option<ReplayData>,
    playback: Option<(ReplayData, usize)>,
    pending_sfx: Vec<SfxEvent>,

    keys_down: HashSet<String>,
    keys_edge: HashSet<String>,
    palette_dirty: bool,
    screen_dirty: bool,
}

#[wasm_bindgen]
impl IzmirApp {
    pub async fn create(canvas: HtmlCanvasElement, prefer_webgl: bool) -> Result<IzmirApp, JsValue> {
        console_error_panic_hook::set_once();
        let renderer = Renderer::new(canvas, prefer_webgl)
            .await
            .map_err(|e| JsValue::from_str(&e))?;

        Ok(Self {
            renderer,
            mode: AppMode::Menu,
            common: None,
            stage: None,
            fli: None,
            run_state: RunState::default(),
            menu_idx: 0,
            menu_idle_ms: 0.0,
            help_korean: false,
            gamma_no: 0,
            manual_tint: PaletteTint::Normal,
            last_applied_tint: PaletteTint::Normal,
            floor_detail: 0,
            aspect_mode: 2,
            crt_mode: 0,
            bloom_enabled: true,
            remaster_mode: true,
            shake_trauma: 0.0,
            shake_phase: 0.0,
            particles: ParticleSystem::new(),
            prev_flame_active: [false; FLAMENO],
            prev_red_tint: false,
            paused: false,
            tick_ms: 40.0,
            godmode_cheat: false,
            play_style: PlayStyle::Classic,
            boss_rush: false,
            analog_x: 0,
            analog_y: 0,
            pointer_active: false,
            pointer_target_x: 140.0,
            pointer_target_y: 104.0,
            recorder: None,
            last_replay: None,
            pending_replay: None,
            playback: None,
            pending_sfx: Vec::new(),
            keys_down: HashSet::new(),
            keys_edge: HashSet::new(),
            palette_dirty: true,
            screen_dirty: true,
        })
    }

    pub fn backend_name(&self) -> String {
        self.renderer.backend_name().to_string()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn load_common_assets(
        &mut self,
        izmir_bin: &[u8],
        syspal_txt: &str,
        pannel_txt: &str,
        sintable_txt: &str,
        enbar_txt: &str,
        enbar0_txt: &str,
        sldbar_txt: &str,
        sldbar0_txt: &str,
        gamma_txts: js_sys::Array,
        menu_pcx_bytes: &[u8],
        menuitem_pcx_bytes: &[u8],
        helpe_pcx_bytes: &[u8],
        help_pcx_bytes: &[u8],
    ) -> Result<(), JsValue> {
        let cops_dat = CopsDat::extract_from_izmir_bin(izmir_bin).map_err(js_err)?;
        let syspal = parse_syspal(syspal_txt).map_err(js_err)?;
        let pannel = parse_tasm_sprite(pannel_txt).map_err(js_err)?;
        let sintable = parse_sintable(sintable_txt).map_err(js_err)?;
        let enbar = parse_tasm_sprite(enbar_txt).map_err(js_err)?;
        let enbar0 = parse_tasm_sprite(enbar0_txt).map_err(js_err)?;
        let sldbar = parse_tasm_sprite(sldbar_txt).map_err(js_err)?;
        let sldbar0 = parse_tasm_sprite(sldbar0_txt).map_err(js_err)?;

        let mut gammas = [[0u8; 64]; 5];
        for (i, slot) in gammas.iter_mut().enumerate() {
            let txt = gamma_txts
                .get(i as u32)
                .as_string()
                .ok_or_else(|| JsValue::from_str("missing gamma LUT string"))?;
            *slot = parse_gamma_lut(&txt).map_err(js_err)?;
        }

        let menu_pcx = PcxImage::parse(menu_pcx_bytes).map_err(js_err)?;
        let menuitem_pcx = PcxImage::parse(menuitem_pcx_bytes).map_err(js_err)?;
        let helpe_pcx = PcxImage::parse(helpe_pcx_bytes).map_err(js_err)?;
        let help_pcx = PcxImage::parse(help_pcx_bytes).map_err(js_err)?;

        let mut atlas = SpriteAtlasBuilder::new(2048, 1024);
        let pannel_reg = atlas.insert_sprite(&pannel);
        let enbar_reg = atlas.insert_sprite(&enbar);
        let enbar0_reg = atlas.insert_sprite(&enbar0);
        let sldbar_reg = atlas.insert_sprite(&sldbar);
        let sldbar0_reg = atlas.insert_sprite(&sldbar0);
        let player_no_reg = atlas.insert_sprite(&cops_dat.player_no);
        let panback_reg = atlas.insert_sprite(&cops_dat.panback);
        let wnumback_reg = atlas.insert_sprite(&cops_dat.wnumback);
        let snumback_reg = atlas.insert_sprite(&cops_dat.snumback);

        let pack_list = |a: &mut SpriteAtlasBuilder, list: &[Sprite]| -> Vec<AtlasRegion> {
            list.iter().map(|s| a.insert_sprite(s)).collect()
        };

        let wnumber = pack_list(&mut atlas, &cops_dat.wnumber);
        let snumber = pack_list(&mut atlas, &cops_dat.snumber);
        let cops = pack_list(&mut atlas, &cops_dat.cops);
        let ship = pack_list(&mut atlas, &cops_dat.ship);
        let beam2 = pack_list(&mut atlas, &cops_dat.beam2);
        let beam3 = pack_list(&mut atlas, &cops_dat.beam3);
        let flm1 = pack_list(&mut atlas, &cops_dat.flm1);
        let flm2 = pack_list(&mut atlas, &cops_dat.flm2);
        let flm3 = pack_list(&mut atlas, &cops_dat.flm3);
        let bullet1 = pack_list(&mut atlas, &cops_dat.bullet1);
        let bullet2 = pack_list(&mut atlas, &cops_dat.bullet2);
        let gcl = pack_list(&mut atlas, &cops_dat.gcl);
        let valk = pack_list(&mut atlas, &cops_dat.valk);
        let bigf = pack_list(&mut atlas, &cops_dat.bigf);
        let items = [
            pack_list(&mut atlas, &cops_dat.item1),
            pack_list(&mut atlas, &cops_dat.item2),
            pack_list(&mut atlas, &cops_dat.item3),
            pack_list(&mut atlas, &cops_dat.item4),
            pack_list(&mut atlas, &cops_dat.item5),
            pack_list(&mut atlas, &cops_dat.item6),
            pack_list(&mut atlas, &cops_dat.ien),
            pack_list(&mut atlas, &cops_dat.isld),
        ];

        let start1 = slice_pcx_sprite(&menuitem_pcx, 0, 0, 88, 24);
        let start0 = slice_pcx_sprite(&menuitem_pcx, 88, 0, 88, 24);
        let help1 = slice_pcx_sprite(&menuitem_pcx, 0, 24, 88, 24);
        let help0 = slice_pcx_sprite(&menuitem_pcx, 88, 24, 88, 24);
        let quit1 = slice_pcx_sprite(&menuitem_pcx, 0, 48, 88, 24);
        let quit0 = slice_pcx_sprite(&menuitem_pcx, 88, 48, 88, 24);

        let menu_start = [atlas.insert_sprite(&start0), atlas.insert_sprite(&start1)];
        let menu_help = [atlas.insert_sprite(&help0), atlas.insert_sprite(&help1)];
        let menu_quit = [atlas.insert_sprite(&quit0), atlas.insert_sprite(&quit1)];

        self.renderer
            .upload_atlas(atlas.width, atlas.height, &atlas.pixels);

        self.common = Some(CommonAssets {
            syspal,
            sintable,
            gammas,
            menu_pcx,
            helpe_pcx,
            help_pcx,
            base_atlas: atlas,
            regions: CommonRegions {
                pannel: pannel_reg,
                enbar: enbar_reg,
                enbar0: enbar0_reg,
                sldbar: sldbar_reg,
                sldbar0: sldbar0_reg,
                player_no: player_no_reg,
                panback: panback_reg,
                wnumback: wnumback_reg,
                snumback: snumback_reg,
                wnumber,
                snumber,
                cops,
                ship,
                beam2,
                beam3,
                flm1,
                flm2,
                flm3,
                bullet1,
                bullet2,
                gcl,
                valk,
                bigf,
                items,
                menu_start,
                menu_help,
                menu_quit,
            },
        });
        self.palette_dirty = true;
        self.screen_dirty = true;
        Ok(())
    }

    pub fn load_fli(&mut self, bytes: &[u8], delay_ticks: u32) -> Result<(), JsValue> {
        let anim = FliAnimation::parse(bytes.to_vec()).map_err(js_err)?;
        let active = ActiveFli::new(anim, delay_ticks).map_err(|e| JsValue::from_str(&e))?;
        self.renderer.upload_indexed_frame(&active.framebuffer);
        self.renderer
            .upload_palette(&active.palette, None, PaletteTint::Normal);
        self.fli = Some(active);
        self.mode = AppMode::Fli;
        self.palette_dirty = false;
        self.screen_dirty = false;
        Ok(())
    }

    pub fn reset_run(&mut self) {
        self.boss_rush = false;
        self.run_state = RunState {
            play_style: self.play_style,
            boss_rush: false,
            ..RunState::default()
        };
        self.playback = None;
        self.pending_replay = None;
        self.paused = false;
    }

    pub fn start_boss_rush(&mut self) {
        self.boss_rush = true;
        self.run_state = RunState {
            stage_no: 1,
            play_style: self.play_style,
            boss_rush: true,
            ..RunState::default()
        };
        self.playback = None;
        self.pending_replay = None;
        self.paused = false;
    }

    pub fn set_play_style(&mut self, arrange: bool) {
        self.play_style = if arrange {
            PlayStyle::Arrange
        } else {
            PlayStyle::Classic
        };
        self.run_state.play_style = self.play_style;
        if let Some(st) = &mut self.stage {
            st.sim.play_style = self.play_style;
        }
    }

    pub fn set_analog_move(&mut self, x: f32, y: f32) {
        self.analog_x = (x.clamp(-1.0, 1.0) * 100.0).round() as i8;
        self.analog_y = (y.clamp(-1.0, 1.0) * 100.0).round() as i8;
    }

    pub fn set_pointer_target(&mut self, active: bool, vx: f32, vy: f32) {
        self.pointer_active = active;
        self.pointer_target_x = vx.clamp(1.0, 277.0);
        self.pointer_target_y = vy.clamp(0.0, 104.0);
    }

    pub fn parse_replay_stage(bytes: &[u8]) -> Result<u8, JsValue> {
        ReplayData::from_bytes(bytes)
            .map(|r| r.stage_no)
            .map_err(js_err)
    }

    pub fn arm_replay(&mut self, bytes: &[u8]) -> Result<u8, JsValue> {
        let data = ReplayData::from_bytes(bytes).map_err(js_err)?;
        let stage_no = data.stage_no;
        self.run_state = data.initial_run;
        self.play_style = data.play_style;
        self.boss_rush = data.boss_rush;
        self.pending_replay = Some(data);
        Ok(stage_no)
    }

    pub fn stop_replay(&mut self) {
        self.playback = None;
        self.pending_replay = None;
    }

    pub fn export_replay_bytes(&self) -> Vec<u8> {
        if let Some(rec) = &self.recorder {
            if !rec.frames.is_empty() {
                return rec.to_bytes();
            }
        }
        if let Some(last) = &self.last_replay {
            if !last.frames.is_empty() {
                return last.to_bytes();
            }
        }
        Vec::new()
    }

    pub fn current_stage_no(&self) -> u8 {
        self.run_state.stage_no
    }

    pub fn consume_life_on_gameover(&mut self) -> u8 {
        if self.run_state.lives > 1 {
            self.run_state.lives -= 1;
            self.run_state.lives
        } else {
            self.boss_rush = false;
            self.run_state = RunState {
                play_style: self.play_style,
                boss_rush: false,
                ..RunState::default()
            };
            0
        }
    }

    pub fn load_stage(
        &mut self,
        stage_no: u8,
        texmap_bod: &[u8],
        back_bod: &[u8],
        pal_bytes: &[u8],
        object_bod: &[u8],
        enmap_bod: &[u8],
    ) -> Result<(), JsValue> {
        let common = self
            .common
            .as_ref()
            .ok_or_else(|| JsValue::from_str("common assets not loaded"))?;

        let clamped_stage = stage_no.clamp(1, 7);
        self.run_state.stage_no = clamped_stage;

        let idx = usize::from(clamped_stage - 1);
        let tex_map = TexMap::parse(texmap_bod).map_err(js_err)?;
        let back = BackPic::parse(back_bod).map_err(js_err)?;
        let mut pal = Palette::parse_vga6(pal_bytes).map_err(js_err)?;
        pal.apply_syspal(&common.syspal);

        let object_bank =
            ObjectBank::parse(object_bod.to_vec(), STAGE_MAX_OBJ[idx]).map_err(js_err)?;
        let enmap = EnMap::parse(enmap_bod).map_err(js_err)?;

        self.renderer.upload_stage_floor(&tex_map);

        let mut atlas = common.base_atlas.clone();
        let back_region = atlas.insert(back.width, back.height, &back.pixels);
        let mut stage_tables = HashMap::new();
        for (tbl_off, sprites) in &object_bank.sprite_tables {
            let regs: Vec<_> = sprites.iter().map(|s| atlas.insert_sprite(s)).collect();
            stage_tables.insert(*tbl_off, regs);
        }
        self.renderer
            .upload_atlas(atlas.width, atlas.height, &atlas.pixels);

        let horizon_row_indices = if back.height >= 54 && back.width >= 320 {
            let row_start = 53 * usize::from(back.width);
            back.pixels[row_start..row_start + 320].to_vec()
        } else {
            vec![0; 320]
        };
        let horizon_rgb = compute_horizon_rgb(&pal, None, PaletteTint::Normal, &horizon_row_indices);

        if let Some(prev_rec) = self.recorder.take() {
            if !prev_rec.frames.is_empty() {
                self.last_replay = Some(prev_rec);
            }
        }

        let sim = if let Some(rep) = self.pending_replay.take() {
            let mut s = StageSim::from_run_state(
                &rep.initial_run,
                object_bank,
                enmap,
                common.sintable,
            );
            s.godmode = false;
            self.playback = Some((rep, 0));
            s
        } else {
            self.run_state.play_style = self.play_style;
            self.run_state.boss_rush = self.boss_rush;
            self.playback = None;
            self.recorder = Some(ReplayData {
                stage_no: clamped_stage,
                play_style: self.play_style,
                boss_rush: self.boss_rush,
                initial_run: self.run_state,
                frames: Vec::with_capacity(2048),
            });
            let mut s = StageSim::from_run_state(
                &self.run_state,
                object_bank,
                enmap,
                common.sintable,
            );
            s.godmode = self.godmode_cheat;
            s
        };

        let mut sim = sim;
        self.pending_sfx.extend(sim.drain_sfx_events());
        self.shake_trauma = 0.0;
        self.particles.clear();
        self.prev_flame_active = [false; FLAMENO];
        self.prev_red_tint = false;

        self.stage = Some(StageState {
            sim,
            palette: pal,
            back_region,
            horizon_row_indices,
            horizon_rgb,
            stage_tables,
            tick_acc_ms: 0.0,
        });
        self.mode = AppMode::Stage;
        self.paused = false;
        self.palette_dirty = true;
        Ok(())
    }

    pub fn spawn_boss(&mut self) {
        if let Some(st) = &mut self.stage {
            st.sim.spawn_boss_now();
        }
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
    }

    pub fn set_godmode(&mut self, enabled: bool) {
        self.godmode_cheat = enabled;
        if let Some(st) = &mut self.stage {
            st.sim.godmode = enabled;
        }
    }

    pub fn set_tick_ms(&mut self, ms: f64) {
        self.tick_ms = ms.clamp(25.0, 80.0);
    }

    pub fn set_mode(&mut self, mode: &str) {
        self.mode = match mode {
            "fli" => AppMode::Fli,
            "menu" => {
                self.menu_idle_ms = 0.0;
                AppMode::Menu
            }
            "help" => AppMode::Help,
            "stage" => AppMode::Stage,
            _ => self.mode,
        };
        self.palette_dirty = true;
        self.screen_dirty = true;
    }

    pub fn set_help_korean(&mut self, korean: bool) {
        self.help_korean = korean;
        self.palette_dirty = true;
        self.screen_dirty = true;
    }

    pub fn set_gamma(&mut self, gamma_no: u8) {
        self.gamma_no = gamma_no.min(5);
        self.palette_dirty = true;
    }

    pub fn set_tint(&mut self, tint: u8) {
        self.manual_tint = match tint {
            1 => PaletteTint::RedOnly,
            2 => PaletteTint::BlueOnly,
            _ => PaletteTint::Normal,
        };
        self.palette_dirty = true;
    }

    pub fn set_floor_detail(&mut self, detail: u8) {
        self.floor_detail = detail % 3;
    }

    pub fn set_aspect_4_3(&mut self, enabled: bool) {
        self.aspect_mode = if enabled { 0 } else { 1 };
    }

    pub fn set_aspect_mode(&mut self, mode: u8) {
        self.aspect_mode = mode.min(2);
    }

    pub fn set_scanlines(&mut self, amount: f32) {
        self.crt_mode = if amount > 0.0 { 1 } else { 0 };
    }

    pub fn set_crt_mode(&mut self, mode: u8) {
        self.crt_mode = mode.min(2);
    }

    pub fn set_bloom(&mut self, enabled: bool) {
        self.bloom_enabled = enabled;
    }

    pub fn set_remaster_mode(&mut self, enabled: bool) {
        self.remaster_mode = enabled;
        if !enabled {
            self.shake_trauma = 0.0;
            self.particles.clear();
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.renderer.resize(width, height);
    }

    pub fn set_key(&mut self, code: &str, pressed: bool) {
        if pressed {
            if !self.keys_down.contains(code) {
                self.keys_edge.insert(code.to_string());
            }
            self.keys_down.insert(code.to_string());
        } else {
            self.keys_down.remove(code);
        }
    }

    pub fn tick_and_render(&mut self, dt_ms: f64) -> String {
        let clamped_dt = dt_ms.clamp(0.0, 100.0);

        if self.take_edge("F5") {
            self.floor_detail = (self.floor_detail + 1) % 3;
        }
        if self.take_edge("F11") {
            self.gamma_no = (self.gamma_no + 1) % 6;
            self.palette_dirty = true;
        }
        if self.take_edge("F7") {
            self.tick_ms = (self.tick_ms - 5.0).max(25.0);
        }
        if self.take_edge("F8") {
            self.tick_ms = (self.tick_ms + 5.0).min(80.0);
        }

        let mut event = String::from("ok");
        match self.mode {
            AppMode::Fli => {
                if self.take_edge("Space")
                    || self.take_edge("Enter")
                    || self.take_edge("Escape")
                {
                    event = String::from("fli_done");
                } else if let Some(fli) = &mut self.fli {
                    match fli.advance(clamped_dt) {
                        Ok(true) => event = String::from("fli_done"),
                        Ok(false) => {
                            self.renderer.upload_indexed_frame(&fli.framebuffer);
                            self.renderer.upload_palette(
                                &fli.palette,
                                None,
                                PaletteTint::Normal,
                            );
                        }
                        Err(_) => event = String::from("fli_done"),
                    }
                }
                self.renderer
                    .render_indexed_screen(&[], self.aspect_mode, self.crt_mode);
            }
            AppMode::Menu => {
                self.menu_idle_ms += clamped_dt;
                if self.take_edge("ArrowUp") {
                    self.menu_idx = if self.menu_idx == 0 { 2 } else { self.menu_idx - 1 };
                    self.menu_idle_ms = 0.0;
                }
                if self.take_edge("ArrowDown") {
                    self.menu_idx = (self.menu_idx + 1) % 3;
                    self.menu_idle_ms = 0.0;
                }
                if self.take_edge("Enter") || self.take_edge("Space") {
                    event = match self.menu_idx {
                        0 => String::from("menu_start"),
                        1 => String::from("menu_help"),
                        _ => String::from("menu_quit"),
                    };
                } else if self.menu_idle_ms >= 11_000.0 {
                    self.menu_idle_ms = 0.0;
                    event = String::from("menu_idle");
                }

                if let Some(common) = &self.common {
                    if self.screen_dirty {
                        self.renderer.upload_indexed_frame(&common.menu_pcx.pixels);
                        self.screen_dirty = false;
                    }
                    if self.palette_dirty {
                        let gamma = self.active_gamma(common);
                        self.renderer.upload_palette(
                            &common.menu_pcx.palette,
                            gamma,
                            self.manual_tint,
                        );
                        self.palette_dirty = false;
                    }
                    let buttons = [
                        SpriteInstance::from_region(
                            common.regions.menu_start[usize::from(self.menu_idx == 0)],
                            187.0,
                            37.0,
                            88.0,
                            24.0,
                            false,
                            true,
                        ),
                        SpriteInstance::from_region(
                            common.regions.menu_help[usize::from(self.menu_idx == 1)],
                            187.0,
                            67.0,
                            88.0,
                            24.0,
                            false,
                            true,
                        ),
                        SpriteInstance::from_region(
                            common.regions.menu_quit[usize::from(self.menu_idx == 2)],
                            187.0,
                            97.0,
                            88.0,
                            24.0,
                            false,
                            true,
                        ),
                    ];
                    self.renderer
                        .render_indexed_screen(&buttons, self.aspect_mode, self.crt_mode);
                }
            }
            AppMode::Help => {
                if self.take_edge("Escape") || self.take_edge("Enter") {
                    event = String::from("help_back");
                }
                if let Some(common) = &self.common {
                    let pcx = if self.help_korean {
                        &common.help_pcx
                    } else {
                        &common.helpe_pcx
                    };
                    if self.screen_dirty {
                        self.renderer.upload_indexed_frame(&pcx.pixels);
                        self.screen_dirty = false;
                    }
                    if self.palette_dirty {
                        let gamma = self.active_gamma(common);
                        self.renderer
                            .upload_palette(&pcx.palette, gamma, self.manual_tint);
                        self.palette_dirty = false;
                    }
                    self.renderer
                        .render_indexed_screen(&[], self.aspect_mode, self.crt_mode);
                }
            }
            AppMode::Stage => {
                if self.take_edge("Escape") {
                    event = String::from("stage_escape");
                }
                if self.take_edge("KeyP") {
                    self.paused = !self.paused;
                }
                let mut weapon_edge = self.take_edge("AltLeft")
                    || self.take_edge("AltRight")
                    || self.take_edge("KeyX");

                if let (Some(common), Some(st)) = (&self.common, &mut self.stage) {
                    if !self.paused {
                        let up = self.keys_down.contains("ArrowUp")
                            || self.keys_down.contains("KeyW");
                        let down = self.keys_down.contains("ArrowDown")
                            || self.keys_down.contains("KeyS");
                        let left = self.keys_down.contains("ArrowLeft")
                            || self.keys_down.contains("KeyA");
                        let right = self.keys_down.contains("ArrowRight")
                            || self.keys_down.contains("KeyD");
                        let fire = self.keys_down.contains("ControlLeft")
                            || self.keys_down.contains("ControlRight")
                            || self.keys_down.contains("KeyZ")
                            || self.keys_down.contains("Space");

                        let lookup = StageAtlasLookup {
                            common: &common.regions,
                            stage_tables: &st.stage_tables,
                        };

                        st.tick_acc_ms += clamped_dt;
                        while st.tick_acc_ms >= self.tick_ms {
                            st.tick_acc_ms -= self.tick_ms;
                            let step_in = if let Some((ref rep, ref mut cursor)) = self.playback {
                                if *cursor < rep.frames.len() {
                                    let f = rep.frames[*cursor].to_input();
                                    *cursor += 1;
                                    f
                                } else {
                                    self.playback = None;
                                    event = String::from("replay_done");
                                    break;
                                }
                            } else {
                                let mut move_x: i8 = if left {
                                    -100
                                } else if right {
                                    100
                                } else {
                                    self.analog_x
                                };
                                let mut move_y: i8 = if up {
                                    -100
                                } else if down {
                                    100
                                } else {
                                    self.analog_y
                                };
                                if move_x == 0 && move_y == 0 && self.pointer_active {
                                    let dx = self.pointer_target_x - f32::from(st.sim.cops_x);
                                    let dy = self.pointer_target_y - f32::from(st.sim.cops_y);
                                    if dx.abs() > 2.5 {
                                        move_x = (dx * 5.0).clamp(-100.0, 100.0).round() as i8;
                                    }
                                    if dy.abs() > 2.5 {
                                        move_y = (dy * 5.0).clamp(-100.0, 100.0).round() as i8;
                                    }
                                }
                                let s = InputState {
                                    up,
                                    down,
                                    left,
                                    right,
                                    fire,
                                    weapon_next_edge: weapon_edge,
                                    move_x,
                                    move_y,
                                };
                                weapon_edge = false;
                                if let Some(rec) = &mut self.recorder {
                                    if rec.frames.len() < 36_000 {
                                        rec.frames.push(ReplayFrame::from_input(&s));
                                    }
                                }
                                s
                            };
                            st.sim.step(&step_in, &lookup);
                            let step_sfx = st.sim.drain_sfx_events();
                            if self.remaster_mode && step_sfx.iter().any(|e| e.id == 0) {
                                let wcol = weapon_color(st.sim.weapon);
                                let (_, cy) = st.sim.interpolated_cops(1.0);
                                let cx = f32::from(st.sim.cops_x);
                                self.particles.emit_muzzle_flash(cx + 25.0, cy + 16.0, wcol);
                            }
                            self.pending_sfx.extend(step_sfx);
                            let imp = st.sim.take_shake_impulse();
                            if self.remaster_mode && imp > 0.0 {
                                self.shake_trauma = (self.shake_trauma + imp).min(8.0);
                            }

                            if self.remaster_mode {
                                for fi in 0..FLAMENO {
                                    let obj = &st.sim.objects[FLAME_START + fi];
                                    let active = obj.stat > 0;
                                    if active && !self.prev_flame_active[fi] && obj.z > 40 {
                                        let ez = f32::from(obj.z.max(64));
                                        let sx = (f32::from(obj.x - st.sim.eye_x) * f32::from(PERS)) / ez + 160.0;
                                        let sy = (f32::from(obj.y - st.sim.eye_y) * f32::from(PERS)) / ez + 49.0;
                                        let scale = (260.0 / ez).clamp(0.45, 2.0);
                                        self.particles.emit_explosion(sx, sy, scale, obj.obj_no == 201);
                                    }
                                    self.prev_flame_active[fi] = active;
                                }
                                let is_red = st.sim.active_tint() == DamageTint::Red;
                                if is_red && !self.prev_red_tint {
                                    self.particles.emit_player_hit(
                                        f32::from(st.sim.cops_x) + 21.0,
                                        f32::from(st.sim.cops_y) + 22.0,
                                    );
                                }
                                self.prev_red_tint = is_red;
                            }
                        }

                        if self.remaster_mode {
                            self.particles.step((clamped_dt as f32) * 0.001);
                            let airborne = st.sim.cops_y < 100;
                            self.particles.emit_thruster(
                                f32::from(st.sim.cops_x) + 21.0,
                                f32::from(st.sim.cops_y) + 39.0,
                                clamped_dt as f32,
                                airborne,
                            );
                        }

                        if st.sim.is_stage_finished() && event == "ok" {
                            if let Some(rec) = self.recorder.take() {
                                if !rec.frames.is_empty() {
                                    self.last_replay = Some(rec);
                                }
                            }
                            if self.playback.is_some() {
                                self.playback = None;
                                event = String::from("replay_done");
                            } else {
                                match st.sim.stage_flag {
                                    StageFlag::Clear => {
                                        self.run_state = st.sim.export_run_state();
                                        self.run_state.stage_no = self.run_state.stage_no.saturating_add(1);
                                        event = String::from("stage_clear");
                                    }
                                    StageFlag::Dead => {
                                        self.run_state = st.sim.export_run_state();
                                        event = String::from("stage_dead");
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }

                    let (shake_x, shake_y) = if self.remaster_mode && !self.paused && self.shake_trauma > 0.02 {
                        self.shake_trauma *= (-(clamped_dt as f32) * 0.012).exp();
                        self.shake_phase += (clamped_dt as f32) * 0.065;
                        let sx = (self.shake_phase * 1.7).sin() * self.shake_trauma * 0.45;
                        let sy = (self.shake_phase * 2.3 + 1.1).cos() * self.shake_trauma * 0.35;
                        (sx, sy)
                    } else {
                        if !self.remaster_mode || self.shake_trauma <= 0.02 {
                            self.shake_trauma = 0.0;
                        }
                        (0.0, 0.0)
                    };

                    let auto_tint = match st.sim.active_tint() {
                        DamageTint::Red => PaletteTint::RedOnly,
                        DamageTint::Blue => PaletteTint::BlueOnly,
                        DamageTint::Normal => PaletteTint::Normal,
                    };
                    let effective_tint = if self.manual_tint != PaletteTint::Normal {
                        self.manual_tint
                    } else {
                        auto_tint
                    };

                    if self.palette_dirty || effective_tint != self.last_applied_tint {
                        let gamma = self
                            .gamma_no
                            .checked_sub(1)
                            .map(|i| &common.gammas[usize::from(i)]);
                        self.renderer
                            .upload_palette(&st.palette, gamma, effective_tint);
                        st.horizon_rgb = compute_horizon_rgb(
                            &st.palette,
                            gamma,
                            effective_tint,
                            &st.horizon_row_indices,
                        );
                        self.last_applied_tint = effective_tint;
                        self.palette_dirty = false;
                    }

                    let alpha = if self.remaster_mode {
                        (st.tick_acc_ms / self.tick_ms).clamp(0.0, 1.0) as f32
                    } else {
                        1.0
                    };
                    let (eye_x, eye_y, eye_z, eye_th) = st.sim.interpolated_eye(alpha);
                    let (sin_th, cos_th) = if self.remaster_mode {
                        (eye_th * TAU / 256.0).sin_cos()
                    } else {
                        let th = (st.sim.eye_th & 255) as usize;
                        (
                            f32::from(common.sintable[th]) / 32768.0,
                            f32::from(common.sintable[(th + 64) & 255]) / 32768.0,
                        )
                    };
                    let detail_step = match self.floor_detail {
                        1 => 2.0,
                        2 => 4.0,
                        _ => 1.0,
                    };
                    let widescreen = self.remaster_mode && self.aspect_mode == 2;
                    let view_half_w = if widescreen { 213.0 } else { 160.0 };
                    let (light_count, lights_pos, lights_col) = if self.remaster_mode && self.bloom_enabled {
                        collect_floor_lights(&st.sim, eye_x, sin_th, cos_th, alpha)
                    } else {
                        (0.0, [[0.0; 4]; 6], [[0.0; 4]; 6])
                    };

                    let floor_u = FloorUniforms {
                        eye_x,
                        eye_y,
                        eye_z,
                        pers: f32::from(PERS),
                        sin_th,
                        cos_th,
                        detail_step,
                        remaster: if self.remaster_mode { 1.0 } else { 0.0 },
                        fog_rgb: st.horizon_rgb,
                        fog_strength: if self.remaster_mode { 0.88 } else { 0.0 },
                        shake_x,
                        shake_y,
                        view_half_w,
                        light_count,
                        lights_pos,
                        lights_col,
                    };

                    let batches = build_stage_batches(
                        common,
                        st,
                        &self.particles,
                        self.remaster_mode,
                        widescreen,
                        self.bloom_enabled,
                        alpha,
                        shake_x,
                        shake_y,
                    );
                    self.renderer.render_stage(
                        floor_u,
                        &batches.sky,
                        &batches.shadows,
                        &batches.world,
                        &batches.alpha_overlays,
                        &batches.add_overlays,
                        &batches.hud_wings,
                        &batches.bloom_glows,
                        &batches.hud,
                        self.remaster_mode,
                        widescreen,
                        self.bloom_enabled,
                        self.aspect_mode,
                        self.crt_mode,
                    );
                }
            }
        }

        self.keys_edge.clear();
        event
    }

    pub fn drain_sfx_events(&mut self) -> Vec<f32> {
        let remaster = self.remaster_mode;
        let mut out = Vec::with_capacity(self.pending_sfx.len() * 3);
        for ev in self.pending_sfx.drain(..) {
            out.push(f32::from(ev.id));
            if remaster {
                out.push(ev.pan);
                out.push(ev.gain);
            } else {
                out.push(0.0);
                out.push(1.0);
            }
        }
        out
    }

    pub fn stage_info_json(&self) -> String {
        match &self.stage {
            Some(st) => {
                let (boss_hp, boss_max_hp) = st.sim.boss_hp().unwrap_or((0, 0));
                let play_style_str = match st.sim.play_style {
                    PlayStyle::Arrange => "arrange",
                    PlayStyle::Classic => "classic",
                };
                let (replaying, replay_frame, replay_total) = match &self.playback {
                    Some((rep, cursor)) => (true, *cursor, rep.frames.len()),
                    None => (false, 0, 0),
                };
                let recorded_frames = self
                    .recorder
                    .as_ref()
                    .map_or(0, |r| r.frames.len());
                format!(
                    "{{\"stage\":{},\"active\":{},\"boss\":{},\"bossHp\":{},\"bossMaxHp\":{},\"energy\":{},\"shield\":{},\"lives\":{},\"score\":{},\"paused\":{},\"tickMs\":{},\"godmode\":{},\"remaster\":{},\"widescreen\":{},\"bloom\":{},\"crtMode\":{},\"particles\":{},\"playStyle\":\"{}\",\"bossRush\":{},\"replaying\":{},\"replayFrame\":{},\"replayTotal\":{},\"recordedFrames\":{}}}",
                    st.sim.stage_no,
                    st.sim.active_object_count(),
                    st.sim.boss_on,
                    boss_hp,
                    boss_max_hp,
                    st.sim.cops_energy,
                    st.sim.shield,
                    st.sim.lives,
                    st.sim.score,
                    self.paused,
                    self.tick_ms as i32,
                    self.godmode_cheat,
                    self.remaster_mode,
                    self.remaster_mode && self.aspect_mode == 2,
                    self.bloom_enabled,
                    self.crt_mode,
                    self.particles.len(),
                    play_style_str,
                    st.sim.boss_rush,
                    replaying,
                    replay_frame,
                    replay_total,
                    recorded_frames
                )
            }
            None => String::from("null"),
        }
    }

    fn take_edge(&mut self, code: &str) -> bool {
        self.keys_edge.remove(code)
    }

    fn active_gamma<'a>(&self, common: &'a CommonAssets) -> Option<&'a [u8; 64]> {
        self.gamma_no
            .checked_sub(1)
            .map(|i| &common.gammas[usize::from(i)])
    }
}

fn compute_horizon_rgb(
    palette: &Palette,
    gamma: Option<&[u8; 64]>,
    tint: PaletteTint,
    row_indices: &[u8],
) -> [f32; 3] {
    if row_indices.is_empty() {
        return [0.25, 0.25, 0.35];
    }
    let rgba = palette.to_rgba8(gamma, tint);
    let mut sum_r = 0u32;
    let mut sum_g = 0u32;
    let mut sum_b = 0u32;
    for &idx in row_indices {
        let c = rgba[usize::from(idx)];
        sum_r += u32::from(c[0]);
        sum_g += u32::from(c[1]);
        sum_b += u32::from(c[2]);
    }
    let denom = (row_indices.len() as f32) * 255.0;
    [
        (sum_r as f32) / denom,
        (sum_g as f32) / denom,
        (sum_b as f32) / denom,
    ]
}

fn weapon_color(weapon: usize) -> [f32; 3] {
    match weapon {
        1 => [0.35, 1.0, 0.55],
        2 => [1.0, 0.85, 0.25],
        3 => [1.0, 0.40, 0.95],
        4 => [1.0, 0.38, 0.20],
        _ => [0.35, 0.88, 1.0],
    }
}

fn collect_floor_lights(
    sim: &StageSim,
    eye_x: f32,
    sin_th: f32,
    cos_th: f32,
    alpha: f32,
) -> (f32, [[f32; 4]; 6], [[f32; 4]; 6]) {
    let mut pos = [[0.0; 4]; 6];
    let mut col = [[0.0; 4]; 6];
    let mut n = 0usize;

    let mut push_obj_light = |wx: i16, wz: i16, radius: f32, intensity: f32, rgb: [f32; 3]| {
        if n >= 6 || wz <= 16 {
            return;
        }
        let rx = f32::from(wx) - eye_x;
        let rz = f32::from(wz);
        let ex = rx * cos_th - rz * sin_th;
        let ez = rz * cos_th + rx * sin_th;
        if ez <= 20.0 {
            return;
        }
        pos[n] = [ex, ez, radius, intensity];
        col[n] = [rgb[0], rgb[1], rgb[2], 0.0];
        n += 1;
    };

    // 1. Flames (warm explosion light on terrain)
    for idx in FLAME_START..FLAME_START + FLAMENO {
        let obj = &sim.objects[idx];
        if obj.stat > 0 {
            let big = obj.obj_no == 201;
            push_obj_light(
                obj.x,
                obj.z,
                if big { 190.0 } else { 145.0 },
                if big { 0.95 } else { 0.75 },
                [1.0, 0.62, 0.16],
            );
        }
    }

    // 2. Player beams (cap to 2 lights so rapid fire doesn't saturate the floor)
    let bcol = weapon_color(sim.weapon);
    let mut beam_lights = 0usize;
    for idx in BEAM_START..BEAM_START + BEAMNO {
        let obj = &sim.objects[idx];
        if obj.stat > 0 {
            push_obj_light(obj.x, obj.z, 90.0, 0.36, bcol);
            beam_lights += 1;
            if beam_lights >= 2 {
                break;
            }
        }
    }

    // 3. Enemy bullets
    for idx in BULLET_START..BULLET_START + BULLETNO {
        let obj = &sim.objects[idx];
        if obj.stat > 0 {
            push_obj_light(obj.x, obj.z, 95.0, 0.48, [1.0, 0.25, 0.20]);
        }
    }

    // 4. COPS thruster underglow on floor beneath ship
    if n < 6 {
        let (cops_x, cops_y) = sim.interpolated_cops(alpha);
        let alt_fade = (1.0 - (104.0 - cops_y).max(0.0) / 180.0).clamp(0.25, 1.0);
        pos[n] = [cops_x + 21.0 - 160.0, 150.0, 70.0, 0.22 * alt_fade];
        col[n] = [0.28, 0.78, 1.0, 0.0];
        n += 1;
    }

    (n as f32, pos, col)
}

struct StageBatches {
    sky: Vec<SpriteInstance>,
    shadows: Vec<OverlayInstance>,
    world: Vec<SpriteInstance>,
    alpha_overlays: Vec<OverlayInstance>,
    add_overlays: Vec<OverlayInstance>,
    hud_wings: Vec<OverlayInstance>,
    bloom_glows: Vec<OverlayInstance>,
    hud: Vec<SpriteInstance>,
}

fn build_stage_batches(
    common: &CommonAssets,
    st: &mut StageState,
    particles: &ParticleSystem,
    remaster: bool,
    widescreen: bool,
    bloom_enabled: bool,
    alpha: f32,
    shake_x: f32,
    shake_y: f32,
) -> StageBatches {
    let mut sky = Vec::with_capacity(4);
    let mut shadows = Vec::with_capacity(32);
    let mut world = Vec::with_capacity(64);
    let mut alpha_overlays = Vec::with_capacity(64);
    let mut add_overlays = Vec::with_capacity(256);
    let mut hud_wings = Vec::with_capacity(6);
    let mut bloom_glows = Vec::with_capacity(256);
    let mut hud = Vec::with_capacity(64);
    let r = &common.regions;

    // 1. Skybox (Y = 0..54, expanded seamlessly across 16:9 widescreen)
    let mut sky_reg = st.back_region;
    sky_reg.v1 = sky_reg.v0 + (sky_reg.v1 - sky_reg.v0) * (54.0 / 55.0);
    let sky_pad = if shake_x.abs() > 0.01 || shake_y.abs() > 0.01 {
        4.0
    } else {
        0.0
    };
    if widescreen {
        sky.push(SpriteInstance::from_region(
            sky_reg,
            -320.0 + shake_x - sky_pad,
            shake_y - sky_pad,
            320.0 + sky_pad,
            54.0 + sky_pad * 2.0,
            true,
            false,
        ));
        sky.push(SpriteInstance::from_region(
            sky_reg,
            shake_x,
            shake_y - sky_pad,
            320.0,
            54.0 + sky_pad * 2.0,
            false,
            false,
        ));
        sky.push(SpriteInstance::from_region(
            sky_reg,
            320.0 + shake_x,
            shake_y - sky_pad,
            320.0 + sky_pad,
            54.0 + sky_pad * 2.0,
            true,
            false,
        ));
    } else {
        sky.push(SpriteInstance::from_region(
            sky_reg,
            shake_x - sky_pad,
            shake_y - sky_pad,
            320.0 + sky_pad * 2.0,
            54.0 + sky_pad * 2.0,
            false,
            false,
        ));
    }

    // 2. Depth-sorted 3D scaled billboards & ground drop shadows
    let lookup = StageAtlasLookup {
        common: r,
        stage_tables: &st.stage_tables,
    };
    let (_, eye_y, _, _) = st.sim.interpolated_eye(alpha);
    let billboards = st.sim.collect_billboards_interpolated(&lookup, alpha);
    let wcol = weapon_color(st.sim.weapon);
    for bb in billboards {
        if remaster && bb.casts_shadow && bb.world_z > 8.0 {
            let ground_sy = ((-eye_y) * f32::from(PERS)) / bb.world_z + 49.0;
            if (53.0..=156.0).contains(&ground_sy) {
                let alt = (-bb.world_y).max(0.0);
                let alt_fade = (1.0 - alt / 160.0).clamp(0.18, 0.9);
                let sh_w = (bb.w * 0.72).clamp(4.0, 96.0);
                let sh_h = (sh_w * 0.24).clamp(2.0, 18.0);
                shadows.push(OverlayInstance::shadow(
                    bb.x + bb.w * 0.5 + shake_x,
                    ground_sy.clamp(55.0, 148.0) + shake_y,
                    sh_w,
                    sh_h,
                    0.46 * alt_fade,
                ));
            }
        }
        if let Some(reg) = lookup.get_region(bb.bank, bb.frame) {
            world.push(SpriteInstance::from_region(
                reg,
                bb.x + shake_x,
                bb.y + shake_y,
                bb.w,
                bb.h,
                bb.mirror_x,
                true,
            ));

            if remaster && bloom_enabled {
                let gx = bb.x + bb.w * 0.5 + shake_x;
                let gy = bb.y + bb.h * 0.5 + shake_y;
                let gs = (bb.w.max(bb.h) * 1.55).clamp(8.0, 44.0);
                match bb.bank {
                    SpriteBankId::Beam2 | SpriteBankId::Beam3 => {
                        add_overlays.push(OverlayInstance::glow(
                            gx,
                            gy,
                            gs * 0.65,
                            [wcol[0], wcol[1], wcol[2], 0.16],
                        ));
                        bloom_glows.push(OverlayInstance::glow(
                            gx,
                            gy,
                            gs * 0.78,
                            [wcol[0], wcol[1], wcol[2], 0.34],
                        ));
                    }
                    SpriteBankId::Flm1 | SpriteBankId::Flm2 | SpriteBankId::Flm3 => {
                        add_overlays.push(OverlayInstance::glow(
                            gx,
                            gy,
                            gs * 0.85,
                            [1.0, 0.58, 0.16, 0.28],
                        ));
                        bloom_glows.push(OverlayInstance::glow(
                            gx,
                            gy,
                            gs * 1.1,
                            [1.0, 0.62, 0.18, 0.52],
                        ));
                    }
                    SpriteBankId::Bullet1 | SpriteBankId::Bullet2 => {
                        add_overlays.push(OverlayInstance::glow(
                            gx,
                            gy,
                            gs * 0.65,
                            [1.0, 0.28, 0.20, 0.20],
                        ));
                        bloom_glows.push(OverlayInstance::glow(
                            gx,
                            gy,
                            gs * 0.85,
                            [1.0, 0.30, 0.22, 0.42],
                        ));
                    }
                    _ => {}
                }
            }
        }
    }

    // 3. Player COPS ground shadow + sprite (with respawn blinking) + shield overlay
    let (cops_x, cops_y) = st.sim.interpolated_cops(alpha);
    let cops_reg = r.cops[st.sim.cops_spr_no];
    if remaster {
        let alt_factor = (1.0 - (104.0 - cops_y).max(0.0) / 140.0).clamp(0.35, 1.0);
        let sh_w = f32::from(cops_reg.width) * (0.62 + 0.25 * alt_factor);
        let sh_h = 8.5 * alt_factor;
        shadows.push(OverlayInstance::shadow(
            cops_x + f32::from(cops_reg.width) * 0.5 + shake_x,
            143.5 + shake_y,
            sh_w,
            sh_h,
            0.48 * alt_factor,
        ));
    }

    if st.sim.is_cops_visible() {
        world.push(SpriteInstance::from_region(
            cops_reg,
            cops_x + shake_x,
            cops_y + shake_y,
            f32::from(cops_reg.width),
            f32::from(cops_reg.height),
            false,
            true,
        ));
    }
    if st.sim.shield > 0 {
        let sh_reg = r.cops[31 + ((st.sim.frames as usize) & 1)];
        world.push(SpriteInstance::from_region(
            sh_reg,
            cops_x - 1.0 + shake_x,
            cops_y + shake_y,
            f32::from(sh_reg.width),
            f32::from(sh_reg.height),
            false,
            true,
        ));
    }

    // 3b. Decorative particles + Dynamic Aiming Reticle + Boss HP Bar (Remaster overlays)
    if remaster {
        let add_start = add_overlays.len();
        particles.append_overlays(shake_x, shake_y, &mut alpha_overlays, &mut add_overlays);
        if bloom_enabled {
            bloom_glows.extend_from_slice(&add_overlays[add_start..]);
        }

        let (rx, ry, locked) = st.sim.reticle_target(&lookup, alpha);
        let (size, color) = if locked {
            (13.0, [1.0, 0.34, 0.18, 0.92])
        } else {
            (16.0, [0.28, 0.90, 1.0, 0.58])
        };
        let min_x = if widescreen { -44.0 } else { 8.0 };
        let max_x = if widescreen { 364.0 } else { 312.0 };
        alpha_overlays.push(OverlayInstance::reticle(
            rx.clamp(min_x, max_x) + shake_x,
            ry.clamp(12.0, 142.0) + shake_y,
            size,
            color,
        ));

        if let Some((hp, max_hp)) = st.sim.boss_hp() {
            let ratio = (hp as f32 / max_hp as f32).clamp(0.0, 1.0);
            let bar_x = 74.0;
            let bar_y = 6.0;
            let bar_w = 172.0;
            let bar_h = 7.0;
            alpha_overlays.push(OverlayInstance::rect(
                bar_x - 1.5,
                bar_y - 1.5,
                bar_w + 3.0,
                bar_h + 3.0,
                [0.05, 0.06, 0.10, 0.85],
            ));
            alpha_overlays.push(OverlayInstance::rect(
                bar_x,
                bar_y,
                bar_w,
                bar_h,
                [0.22, 0.06, 0.08, 0.85],
            ));
            if ratio > 0.0 {
                let fill_w = (bar_w * ratio).max(2.0);
                alpha_overlays.push(OverlayInstance::rect(
                    bar_x,
                    bar_y,
                    fill_w,
                    bar_h,
                    [0.95, 0.22, 0.24, 0.95],
                ));
                alpha_overlays.push(OverlayInstance::rect(
                    bar_x,
                    bar_y,
                    fill_w,
                    2.0,
                    [1.0, 0.65, 0.55, 0.75],
                ));
            }
        }
    }

    if widescreen {
        hud_wings.push(OverlayInstance::rect(-60.0, 150.0, 60.0, 50.0, [0.06, 0.08, 0.12, 1.0]));
        hud_wings.push(OverlayInstance::rect(320.0, 150.0, 60.0, 50.0, [0.06, 0.08, 0.12, 1.0]));
        hud_wings.push(OverlayInstance::rect(-60.0, 150.0, 440.0, 1.5, [0.22, 0.28, 0.38, 1.0]));
    }

    // 4. Bottom HUD Panel (Y = 150..200)
    hud.push(SpriteInstance::from_region(
        r.pannel, 0.0, 150.0, 320.0, 50.0, false, false,
    ));

    let energy = st.sim.cops_energy.max(0) as usize;
    for i in 0..21usize {
        let reg = if i < energy { r.enbar } else { r.enbar0 };
        hud.push(SpriteInstance::from_region(
            reg,
            118.0 + (i as f32) * 4.0,
            162.0,
            f32::from(reg.width),
            f32::from(reg.height),
            false,
            true,
        ));
    }

    let shield = st.sim.shield.max(0) as usize;
    for i in 0..3usize {
        let reg = if i < shield { r.sldbar } else { r.sldbar0 };
        hud.push(SpriteInstance::from_region(
            reg,
            118.0 + (i as f32) * 28.0,
            174.0,
            f32::from(reg.width),
            f32::from(reg.height),
            false,
            true,
        ));
    }

    for i in 0..usize::from(st.sim.lives).min(8) {
        hud.push(SpriteInstance::from_region(
            r.player_no,
            252.0 + (i as f32) * 6.0,
            182.0,
            f32::from(r.player_no.width),
            f32::from(r.player_no.height),
            false,
            true,
        ));
    }

    hud.push(SpriteInstance::from_region(
        r.panback,
        230.0,
        159.0,
        f32::from(r.panback.width),
        f32::from(r.panback.height),
        false,
        true,
    ));
    let icon = r.items[st.sim.weapon][0];
    hud.push(SpriteInstance::from_region(
        icon,
        230.0,
        160.0,
        f32::from(icon.width),
        f32::from(icon.height),
        false,
        true,
    ));
    hud.push(SpriteInstance::from_region(
        r.wnumback,
        272.0,
        162.0,
        f32::from(r.wnumback.width),
        f32::from(r.wnumback.height),
        false,
        true,
    ));
    let ammo_val = st.sim.weapon_ammo[st.sim.weapon].min(999);
    for (i, d) in [(ammo_val / 100) % 10, (ammo_val / 10) % 10, ammo_val % 10]
        .into_iter()
        .enumerate()
    {
        let reg = r.wnumber[d as usize];
        hud.push(SpriteInstance::from_region(
            reg,
            272.0 + (i as f32) * 7.0,
            162.0,
            f32::from(reg.width),
            f32::from(reg.height),
            false,
            true,
        ));
    }

    hud.push(SpriteInstance::from_region(
        r.snumback,
        162.0,
        192.0,
        f32::from(r.snumback.width),
        f32::from(r.snumback.height),
        false,
        true,
    ));
    let mut tmp = st.sim.score;
    let mut score_digits = [0usize; 8];
    for i in (0..8).rev() {
        score_digits[i] = (tmp % 10) as usize;
        tmp /= 10;
    }
    for (i, d) in score_digits.into_iter().enumerate() {
        let reg = r.snumber[d];
        hud.push(SpriteInstance::from_region(
            reg,
            162.0 + (i as f32) * 6.0,
            192.0,
            f32::from(reg.width),
            f32::from(reg.height),
            false,
            true,
        ));
    }

    StageBatches {
        sky,
        shadows,
        world,
        alpha_overlays,
        add_overlays,
        hud_wings,
        bloom_glows,
        hud,
    }
}

fn slice_pcx_sprite(pcx: &PcxImage, sx: u16, sy: u16, w: u16, h: u16) -> Sprite {
    let mut pixels = Vec::with_capacity(usize::from(w) * usize::from(h));
    let stride = usize::from(pcx.width);
    for row in 0..usize::from(h) {
        let src_start = (usize::from(sy) + row) * stride + usize::from(sx);
        pixels.extend_from_slice(&pcx.pixels[src_start..src_start + usize::from(w)]);
    }
    Sprite {
        width: w,
        height: h,
        pixels,
    }
}

fn js_err(err: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&err.to_string())
}

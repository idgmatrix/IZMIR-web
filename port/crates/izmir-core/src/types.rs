pub const COPX: i16 = 1024;
pub const PERS: i16 = 128;
pub const SCROL: i16 = 16;
pub const BSPEED: i32 = 35;
pub const BOSSCREA: u32 = 250;
pub const COPSON: u32 = 30;
pub const CLEAR_DELAY: u32 = 50;
pub const ENERGY_ADD: [u32; 5] = [999, 200, 150, 100, 30];

pub const BEAMNO: usize = 10;
pub const ENEMYNO: usize = 20;
pub const BULLETNO: usize = 5;
pub const FLAMENO: usize = 5;
pub const OBJNO: usize = BEAMNO + ENEMYNO + BULLETNO + FLAMENO; // 40

pub const BEAM_START: usize = 0;
pub const ENEMY_START: usize = BEAMNO; // 10
pub const BULLET_START: usize = BEAMNO + ENEMYNO; // 30
pub const FLAME_START: usize = BEAMNO + ENEMYNO + BULLETNO; // 35

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpriteBankId {
    StageTable(u32),
    Cops,
    Ship,
    Beam2,
    Beam3,
    Flm1,
    Flm2,
    Flm3,
    Bullet1,
    Bullet2,
    Gcl,
    Valk,
    BigF,
    Item1,
    Item2,
    Item3,
    Item4,
    Item5,
    Item6,
    Ien,
    Isld,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CourseSpace {
    None,
    StageBod,
    Builtin,
}

#[derive(Debug, Clone)]
pub struct GameObject {
    pub obj_no: u32,
    pub x: i16,
    pub y: i16,
    pub z: i16,
    pub dlx: i16,
    pub dly: i16,
    pub dlz: i16,
    pub interaction: i16,
    pub z_clip: i16,
    pub sco: i16,
    pub stat: i32,
    pub spr_no: u32,
    pub sfactor: i32,
    pub spr_bank: SpriteBankId,
    pub course_space: CourseSpace,
    pub course_pc: u32,
    pub spr_rt: u32,
}

impl Default for GameObject {
    fn default() -> Self {
        Self {
            obj_no: 0,
            x: 0,
            y: 0,
            z: 0,
            dlx: 0,
            dly: 0,
            dlz: 0,
            interaction: 0,
            z_clip: 0,
            sco: 0,
            stat: 0,
            spr_no: 0,
            sfactor: 0,
            spr_bank: SpriteBankId::Cops,
            course_space: CourseSpace::None,
            course_pc: 0,
            spr_rt: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SfxEvent {
    pub id: u16,
    pub pan: f32,
    pub gain: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct BillboardCmd {
    pub bank: SpriteBankId,
    pub frame: usize,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub mirror_x: bool,
    pub z: i16,
    pub world_x: f32,
    pub world_y: f32,
    pub world_z: f32,
    pub casts_shadow: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageFlag {
    Playing,
    Dead,
    Clear,
    Escape,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DamageTint {
    Normal,
    Red,
    Blue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlayStyle {
    #[default]
    Classic,
    Arrange,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunState {
    pub stage_no: u8,
    pub lives: u8,
    pub score: u32,
    pub weapon: usize,
    pub weapon_ammo: [u32; 5],
    pub play_style: PlayStyle,
    pub boss_rush: bool,
}

impl Default for RunState {
    fn default() -> Self {
        Self {
            stage_no: 1,
            lives: 5,
            score: 0,
            weapon: 0,
            weapon_ammo: [999, 200, 0, 0, 0],
            play_style: PlayStyle::Classic,
            boss_rush: false,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct InputState {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub fire: bool,
    pub weapon_next_edge: bool,
    pub move_x: i8,
    pub move_y: i8,
}

pub trait SpriteDimLookup {
    fn sprite_dims(&self, bank: SpriteBankId, frame: usize) -> Option<(u16, u16)>;
}

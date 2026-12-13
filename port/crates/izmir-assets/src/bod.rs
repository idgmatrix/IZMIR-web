use crate::sprite::{parse_sprite_table, Sprite};
use crate::{read_i16_le, read_i32_le, read_u16_le, read_u32_le, AssetError, Result};

/// Maximum enemy/object type count per stage (`maxobjdata` in `IZIZ.ASM`, stages 1..=7).
pub const STAGE_MAX_OBJ: [usize; 7] = [10, 10, 9, 12, 10, 7, 10];

const TEXTBL_LEN: usize = 23;
const TEXMAP_WIDTH: usize = 16;
const TEXMAP_DEPTH: usize = 128;
const TEXMAP_HEADER_BYTES: usize = (TEXTBL_LEN + TEXMAP_WIDTH * TEXMAP_DEPTH) * 4; // 0x205C = 8284
const TILE_BYTES: usize = 64 * 64;

/// Parsed `TEXMAP1..6.BOD` / `ENDMAP.BOD` ground texture atlas and 16x128 tile map.
#[derive(Debug, Clone)]
pub struct TexMap {
    /// 16 x 128 grid of tile indices into `tiles`.
    pub tile_map: Vec<u8>,
    /// 64 x 64 8-bit indexed ground texture tiles.
    pub tiles: Vec<[u8; TILE_BYTES]>,
}

impl TexMap {
    pub fn parse(data: &[u8]) -> Result<Self> {
        if data.len() < TEXMAP_HEADER_BYTES + TILE_BYTES {
            return Err(AssetError::UnexpectedEof("TEXMAP header + at least 1 tile"));
        }
        let tile_data_len = data.len() - TEXMAP_HEADER_BYTES;
        if tile_data_len % TILE_BYTES != 0 {
            return Err(AssetError::InvalidFormat(format!(
                "TEXMAP tile data length {tile_data_len} is not a multiple of {TILE_BYTES}"
            )));
        }
        let tile_count = tile_data_len / TILE_BYTES;
        let mut tiles = Vec::with_capacity(tile_count);
        for t in 0..tile_count {
            let mut tile = [0u8; TILE_BYTES];
            let start = TEXMAP_HEADER_BYTES + t * TILE_BYTES;
            tile.copy_from_slice(&data[start..start + TILE_BYTES]);
            tiles.push(tile);
        }

        let mut textbl = [0usize; TEXTBL_LEN];
        for (i, slot) in textbl.iter_mut().enumerate() {
            let off = read_u32_le(data, i * 4)? as usize;
            if off < TEXMAP_HEADER_BYTES || (off - TEXMAP_HEADER_BYTES) % TILE_BYTES != 0 {
                return Err(AssetError::InvalidFormat(format!(
                    "TEXTBL[{i}] offset 0x{off:x} is not aligned to a 64x64 tile"
                )));
            }
            let tile_idx = (off - TEXMAP_HEADER_BYTES) / TILE_BYTES;
            if tile_idx >= tile_count {
                return Err(AssetError::OutOfBounds(format!(
                    "TEXTBL[{i}] tile index {tile_idx} >= tile_count {tile_count}"
                )));
            }
            *slot = tile_idx;
        }

        let map_base = TEXTBL_LEN * 4;
        let mut tile_map = Vec::with_capacity(TEXMAP_WIDTH * TEXMAP_DEPTH);
        for i in 0..(TEXMAP_WIDTH * TEXMAP_DEPTH) {
            let tbl_idx = read_u32_le(data, map_base + i * 4)? as usize;
            if tbl_idx >= TEXTBL_LEN {
                return Err(AssetError::OutOfBounds(format!(
                    "TEXMAP[{i}] TEXTBL index {tbl_idx} >= {TEXTBL_LEN}"
                )));
            }
            tile_map.push(textbl[tbl_idx] as u8);
        }

        Ok(Self { tile_map, tiles })
    }
}

/// Parsed `BACK1..7.BOD` skybox backdrop (`320 x 55`).
#[derive(Debug, Clone)]
pub struct BackPic {
    pub width: u16,
    pub height: u16,
    pub pixels: Vec<u8>,
}

impl BackPic {
    pub fn parse(data: &[u8]) -> Result<Self> {
        let width = read_u16_le(data, 0)?;
        let height = read_u16_le(data, 2)?;
        if width != 320 || height != 55 {
            return Err(AssetError::InvalidFormat(format!(
                "BACK*.BOD expected 320x55, got {width}x{height}"
            )));
        }
        let len = usize::from(width) * usize::from(height);
        let pixels = data
            .get(4..4 + len)
            .ok_or(AssetError::UnexpectedEof("BACK*.BOD pixel data"))?
            .to_vec();
        Ok(Self {
            width,
            height,
            pixels,
        })
    }
}

/// Parsed `ENMAP1..7.BOD` enemy spawn grid (`16 lanes x 128 depth rows`).
#[derive(Debug, Clone)]
pub struct EnMap {
    pub grid: [u32; TEXMAP_WIDTH * TEXMAP_DEPTH],
}

impl EnMap {
    pub fn parse(data: &[u8]) -> Result<Self> {
        const EXPECTED_BYTES: usize = TEXMAP_WIDTH * TEXMAP_DEPTH * 4; // 8192
        if data.len() < EXPECTED_BYTES {
            return Err(AssetError::UnexpectedEof("ENMAP*.BOD (8192 bytes)"));
        }
        let mut grid = [0u32; TEXMAP_WIDTH * TEXMAP_DEPTH];
        for (i, slot) in grid.iter_mut().enumerate() {
            *slot = read_u32_le(data, i * 4)?;
        }
        Ok(Self { grid })
    }
}

/// 64-byte `object` structure matching `IZIZ.ASM` (`object struc`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObjectDef {
    pub obj_no: u32,
    pub x: i16,
    pub y: i16,
    pub z: i16,
    pub dlx: i16,
    pub dly: i16,
    pub dlz: i16,
    pub ix: i16,
    pub iy: i16,
    pub iz: i16,
    pub interaction: i16,
    pub z_clip: i16,
    pub sco: i16,
    pub stat: i32,
    pub spr_no: u32,
    pub sfactor: i32,
    pub spr_data_offset: u32,
    pub course_offset: u32,
    pub crea_rt: u32,
    pub spr_rt: u32,
    pub course_rt: u32,
    pub course_off: u32,
}

impl ObjectDef {
    pub const BYTE_SIZE: usize = 64;

    pub fn parse_at(data: &[u8], offset: usize) -> Result<Self> {
        if offset + Self::BYTE_SIZE > data.len() {
            return Err(AssetError::UnexpectedEof("64-byte ObjectDef"));
        }
        Ok(Self {
            obj_no: read_u32_le(data, offset)?,
            x: read_i16_le(data, offset + 4)?,
            y: read_i16_le(data, offset + 6)?,
            z: read_i16_le(data, offset + 8)?,
            dlx: read_i16_le(data, offset + 10)?,
            dly: read_i16_le(data, offset + 12)?,
            dlz: read_i16_le(data, offset + 14)?,
            ix: read_i16_le(data, offset + 16)?,
            iy: read_i16_le(data, offset + 18)?,
            iz: read_i16_le(data, offset + 20)?,
            interaction: read_i16_le(data, offset + 22)?,
            z_clip: read_i16_le(data, offset + 24)?,
            sco: read_i16_le(data, offset + 26)?,
            stat: read_i32_le(data, offset + 28)?,
            spr_no: read_u32_le(data, offset + 32)?,
            sfactor: read_i32_le(data, offset + 36)?,
            spr_data_offset: read_u32_le(data, offset + 40)?,
            course_offset: read_u32_le(data, offset + 44)?,
            crea_rt: read_u32_le(data, offset + 48)?,
            spr_rt: read_u32_le(data, offset + 52)?,
            course_rt: read_u32_le(data, offset + 56)?,
            course_off: read_u32_le(data, offset + 60)?,
        })
    }
}

/// Parsed `OBJECT1..6.BOD` or `NAMEOBJ.BOD` containing enemy templates,
/// sprite animation tables, and raw course bytecode data.
#[derive(Debug, Clone)]
pub struct ObjectBank {
    pub objects: Vec<ObjectDef>,
    pub sprite_tables: Vec<(u32, Vec<Sprite>)>,
    pub raw_data: Vec<u8>,
}

impl ObjectBank {
    pub fn parse(data: Vec<u8>, max_obj: usize) -> Result<Self> {
        let mut objects = Vec::with_capacity(max_obj);
        let mut unique_tables = Vec::new();

        for i in 0..max_obj {
            let def = ObjectDef::parse_at(&data, i * ObjectDef::BYTE_SIZE)?;
            if !unique_tables.contains(&def.spr_data_offset) {
                unique_tables.push(def.spr_data_offset);
            }
            objects.push(def);
        }

        unique_tables.sort_unstable();
        let mut sprite_tables = Vec::with_capacity(unique_tables.len());
        for tbl_off in unique_tables {
            let sprites = parse_sprite_table(&data, tbl_off as usize, None)?;
            sprite_tables.push((tbl_off, sprites));
        }

        Ok(Self {
            objects,
            sprite_tables,
            raw_data: data,
        })
    }
}

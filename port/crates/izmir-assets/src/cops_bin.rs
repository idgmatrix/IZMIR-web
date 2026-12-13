use crate::sprite::{parse_sprite_table, Sprite};
use crate::{read_i16_le, read_i32_le, read_u32_le, AssetError, Result};

const LE_SIG: &[u8; 4] = b"LE\0\0";
const PACK_MAGIC: &[u8; 4] = b"IZCP";

// Exact Obj2 offsets verified against IZMIR.BIN (Watcom LE Object 2)
const OFF_BEAM_TYPE: usize = 0x07eb8;
const OFF_COPS_SPR_DATA: usize = 0x08bd8;
const OFF_SHIP_SPR_DATA: usize = 0x1afb0;
const OFF_BEAM2_SPR_DATA: usize = 0x1f3bc;
const OFF_BEAM3_SPR_DATA: usize = 0x1ffed;
const OFF_FLM1_SPR_DATA: usize = 0x21fba;
const OFF_FLM2_SPR_DATA: usize = 0x24fa1;
const OFF_FLM3_SPR_DATA: usize = 0x2bafb;
const OFF_BULLET1_SPR_DATA: usize = 0x2c11d;
const OFF_BULLET2_SPR_DATA: usize = 0x2c129;
const OFF_GCL_SPR_DATA: usize = 0x2cd90;
const OFF_VALK_SPR_DATA: usize = 0x2dc7b;
const OFF_BIGF_SPR_DATA: usize = 0x2dd9b;
const OFF_ITEM1_SPR_DATA: usize = 0x34931;
const OFF_ITEM2_SPR_DATA: usize = 0x34f85;
const OFF_ITEM3_SPR_DATA: usize = 0x354ad;
const OFF_ITEM4_SPR_DATA: usize = 0x3586d;
const OFF_ITEM5_SPR_DATA: usize = 0x35e01;
const OFF_ITEM6_SPR_DATA: usize = 0x36275;
const OFF_IEN_SPR_DATA: usize = 0x3643d;
const OFF_ISLD_SPR_DATA: usize = 0x36851;
const OFF_PANBACK: usize = 0x36b0c;
const OFF_WNUMBACK: usize = 0x36d70;
const OFF_WNUMBER_SPR: usize = 0x36e14;
const OFF_SNUMBACK: usize = 0x37044;
const OFF_SNUMBER_SPR: usize = 0x37133;
const OFF_PLAYER_NO_SPR: usize = 0x3731d;

/// All sprites belonging to the missing `cops_dat.obj`, extracted from `IZMIR.BIN`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopsDat {
    pub cops: Vec<Sprite>,
    pub ship: Vec<Sprite>,
    pub beam2: Vec<Sprite>,
    pub beam3: Vec<Sprite>,
    pub flm1: Vec<Sprite>,
    pub flm2: Vec<Sprite>,
    pub flm3: Vec<Sprite>,
    pub bullet1: Vec<Sprite>,
    pub bullet2: Vec<Sprite>,
    pub gcl: Vec<Sprite>,
    pub valk: Vec<Sprite>,
    pub bigf: Vec<Sprite>,
    pub item1: Vec<Sprite>,
    pub item2: Vec<Sprite>,
    pub item3: Vec<Sprite>,
    pub item4: Vec<Sprite>,
    pub item5: Vec<Sprite>,
    pub item6: Vec<Sprite>,
    pub ien: Vec<Sprite>,
    pub isld: Vec<Sprite>,
    pub panback: Sprite,
    pub wnumback: Sprite,
    pub wnumber: Vec<Sprite>,
    pub snumback: Sprite,
    pub snumber: Vec<Sprite>,
    pub player_no: Sprite,
}

impl CopsDat {
    /// Extracts all 26 `cops_dat` sprite groups/entries from the original `IZMIR.BIN` LE binary.
    pub fn extract_from_izmir_bin(bin: &[u8]) -> Result<Self> {
        let obj2 = extract_le_object2(bin)?;

        // Guard against wrong binary inputs by verifying `beam_type[0]` in `IZIZ.ASM` data.
        let obj_no = read_u32_le(obj2, OFF_BEAM_TYPE)?;
        let z_clip = read_i16_le(obj2, OFF_BEAM_TYPE + 24)?;
        let stat = read_i32_le(obj2, OFF_BEAM_TYPE + 28)?;
        if obj_no != 100 || z_clip != 800 || stat != 1 {
            return Err(AssetError::InvalidFormat(format!(
                "unexpected beam_type signature in LE Obj2: obj_no={obj_no}, z_clip={z_clip}, stat={stat}"
            )));
        }

        Ok(Self {
            cops: parse_sprite_table(obj2, OFF_COPS_SPR_DATA, Some(33))?,
            ship: parse_sprite_table(obj2, OFF_SHIP_SPR_DATA, Some(3))?,
            beam2: parse_sprite_table(obj2, OFF_BEAM2_SPR_DATA, Some(7))?,
            beam3: parse_sprite_table(obj2, OFF_BEAM3_SPR_DATA, Some(7))?,
            flm1: parse_sprite_table(obj2, OFF_FLM1_SPR_DATA, Some(10))?,
            flm2: parse_sprite_table(obj2, OFF_FLM2_SPR_DATA, Some(13))?,
            flm3: parse_sprite_table(obj2, OFF_FLM3_SPR_DATA, Some(5))?,
            bullet1: parse_sprite_table(obj2, OFF_BULLET1_SPR_DATA, Some(3))?,
            bullet2: parse_sprite_table(obj2, OFF_BULLET2_SPR_DATA, Some(2))?,
            gcl: parse_sprite_table(obj2, OFF_GCL_SPR_DATA, Some(9))?,
            valk: parse_sprite_table(obj2, OFF_VALK_SPR_DATA, Some(4))?,
            bigf: parse_sprite_table(obj2, OFF_BIGF_SPR_DATA, Some(17))?,
            item1: parse_sprite_table(obj2, OFF_ITEM1_SPR_DATA, Some(3))?,
            item2: parse_sprite_table(obj2, OFF_ITEM2_SPR_DATA, Some(3))?,
            item3: parse_sprite_table(obj2, OFF_ITEM3_SPR_DATA, Some(3))?,
            item4: parse_sprite_table(obj2, OFF_ITEM4_SPR_DATA, Some(3))?,
            item5: parse_sprite_table(obj2, OFF_ITEM5_SPR_DATA, Some(3))?,
            item6: parse_sprite_table(obj2, OFF_ITEM6_SPR_DATA, Some(3))?,
            ien: parse_sprite_table(obj2, OFF_IEN_SPR_DATA, Some(3))?,
            isld: parse_sprite_table(obj2, OFF_ISLD_SPR_DATA, Some(3))?,
            panback: Sprite::parse_at(obj2, OFF_PANBACK)?,
            wnumback: Sprite::parse_at(obj2, OFF_WNUMBACK)?,
            wnumber: parse_sprite_table(obj2, OFF_WNUMBER_SPR, Some(10))?,
            snumback: Sprite::parse_at(obj2, OFF_SNUMBACK)?,
            snumber: parse_sprite_table(obj2, OFF_SNUMBER_SPR, Some(10))?,
            player_no: Sprite::parse_at(obj2, OFF_PLAYER_NO_SPR)?,
        })
    }

    pub fn total_sprite_count(&self) -> usize {
        self.cops.len()
            + self.ship.len()
            + self.beam2.len()
            + self.beam3.len()
            + self.flm1.len()
            + self.flm2.len()
            + self.flm3.len()
            + self.bullet1.len()
            + self.bullet2.len()
            + self.gcl.len()
            + self.valk.len()
            + self.bigf.len()
            + self.item1.len()
            + self.item2.len()
            + self.item3.len()
            + self.item4.len()
            + self.item5.len()
            + self.item6.len()
            + self.ien.len()
            + self.isld.len()
            + self.wnumber.len()
            + self.snumber.len()
            + 4
    }

    /// Serializes `CopsDat` into a compact standalone `"IZCP"` pack for web deployment.
    pub fn to_pack_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(PACK_MAGIC);

        let groups: [&[Sprite]; 22] = [
            &self.cops,
            &self.ship,
            &self.beam2,
            &self.beam3,
            &self.flm1,
            &self.flm2,
            &self.flm3,
            &self.bullet1,
            &self.bullet2,
            &self.gcl,
            &self.valk,
            &self.bigf,
            &self.item1,
            &self.item2,
            &self.item3,
            &self.item4,
            &self.item5,
            &self.item6,
            &self.ien,
            &self.isld,
            &self.wnumber,
            &self.snumber,
        ];
        for g in groups {
            out.extend_from_slice(&(g.len() as u16).to_le_bytes());
            for s in g {
                write_sprite(&mut out, s);
            }
        }
        for s in [&self.panback, &self.wnumback, &self.snumback, &self.player_no] {
            write_sprite(&mut out, s);
        }
        out
    }

    /// Deserializes a standalone `"IZCP"` pack created by `to_pack_bytes`.
    pub fn from_pack_bytes(data: &[u8]) -> Result<Self> {
        if data.get(0..4) != Some(PACK_MAGIC) {
            return Err(AssetError::InvalidMagic("IZCP cops_dat pack"));
        }
        let mut pos = 4usize;

        let mut read_group = || -> Result<Vec<Sprite>> {
            let count = crate::read_u16_le(data, pos)? as usize;
            pos += 2;
            let mut list = Vec::with_capacity(count);
            for _ in 0..count {
                let s = Sprite::parse_at(data, pos)?;
                pos += 4 + s.pixels.len();
                list.push(s);
            }
            Ok(list)
        };

        let cops = read_group()?;
        let ship = read_group()?;
        let beam2 = read_group()?;
        let beam3 = read_group()?;
        let flm1 = read_group()?;
        let flm2 = read_group()?;
        let flm3 = read_group()?;
        let bullet1 = read_group()?;
        let bullet2 = read_group()?;
        let gcl = read_group()?;
        let valk = read_group()?;
        let bigf = read_group()?;
        let item1 = read_group()?;
        let item2 = read_group()?;
        let item3 = read_group()?;
        let item4 = read_group()?;
        let item5 = read_group()?;
        let item6 = read_group()?;
        let ien = read_group()?;
        let isld = read_group()?;
        let wnumber = read_group()?;
        let snumber = read_group()?;

        let mut read_single = || -> Result<Sprite> {
            let s = Sprite::parse_at(data, pos)?;
            pos += 4 + s.pixels.len();
            Ok(s)
        };

        let panback = read_single()?;
        let wnumback = read_single()?;
        let snumback = read_single()?;
        let player_no = read_single()?;

        Ok(Self {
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
            item1,
            item2,
            item3,
            item4,
            item5,
            item6,
            ien,
            isld,
            panback,
            wnumback,
            wnumber,
            snumback,
            snumber,
            player_no,
        })
    }
}

fn write_sprite(out: &mut Vec<u8>, s: &Sprite) {
    out.extend_from_slice(&s.width.to_le_bytes());
    out.extend_from_slice(&s.height.to_le_bytes());
    out.extend_from_slice(&s.pixels);
}

fn extract_le_object2(bin: &[u8]) -> Result<&[u8]> {
    let le_off = read_u32_le(bin, 0x3C)? as usize;
    if bin.get(le_off..le_off + 4) != Some(LE_SIG) {
        return Err(AssetError::InvalidMagic("Watcom LE header in IZMIR.BIN"));
    }
    let page_size = read_u32_le(bin, le_off + 0x28)? as usize;
    let obj_tbl_off = read_u32_le(bin, le_off + 0x40)? as usize;
    let obj_cnt = read_u32_le(bin, le_off + 0x44)? as usize;
    let data_pages_off = read_u32_le(bin, le_off + 0x80)? as usize;

    if obj_cnt < 2 {
        return Err(AssetError::InvalidFormat(format!(
            "expected at least 2 LE objects, found {obj_cnt}"
        )));
    }

    let obj2_hdr = le_off + obj_tbl_off + 24;
    let pmap_idx = read_u32_le(bin, obj2_hdr + 12)? as usize;
    let pmap_cnt = read_u32_le(bin, obj2_hdr + 16)? as usize;
    if pmap_idx == 0 {
        return Err(AssetError::InvalidFormat("LE Object 2 page map index is 0".into()));
    }

    let start = data_pages_off + (pmap_idx - 1) * page_size;
    let end = (start + pmap_cnt * page_size).min(bin.len());
    bin.get(start..end)
        .ok_or_else(|| AssetError::OutOfBounds("LE Object 2 data pages".into()))
}

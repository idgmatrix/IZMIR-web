use crate::{read_u16_le, read_u32_le, AssetError, Result};

/// 27-byte `CONFIG.DAT` (`cfgstru` in `IZIZ.ASM`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConfigDat {
    pub sound: u8,
    pub game_speed: u8,
    pub control1: u8,
    pub jax: [u16; 3],
    pub jay: [u16; 3],
    pub jbx: [u16; 3],
    pub jby: [u16; 3],
}

impl ConfigDat {
    pub fn parse(data: &[u8]) -> Result<Self> {
        if data.len() < 27 {
            return Err(AssetError::UnexpectedEof("CONFIG.DAT (27 bytes)"));
        }
        Ok(Self {
            sound: data[0],
            game_speed: data[1],
            control1: data[2],
            jax: [
                read_u16_le(data, 3)?,
                read_u16_le(data, 5)?,
                read_u16_le(data, 7)?,
            ],
            jay: [
                read_u16_le(data, 9)?,
                read_u16_le(data, 11)?,
                read_u16_le(data, 13)?,
            ],
            jbx: [
                read_u16_le(data, 15)?,
                read_u16_le(data, 17)?,
                read_u16_le(data, 19)?,
            ],
            jby: [
                read_u16_le(data, 21)?,
                read_u16_le(data, 23)?,
                read_u16_le(data, 25)?,
            ],
        })
    }
}

/// 8-byte `IZMIR.CFG` (`gammano`, `DelayTime`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IzmirCfg {
    pub gamma_no: u32,
    pub delay_time: u32,
}

impl IzmirCfg {
    pub fn parse(data: &[u8]) -> Result<Self> {
        if data.len() < 8 {
            return Err(AssetError::UnexpectedEof("IZMIR.CFG (8 bytes)"));
        }
        Ok(Self {
            gamma_no: read_u32_le(data, 0)?,
            delay_time: read_u32_le(data, 4)?,
        })
    }
}

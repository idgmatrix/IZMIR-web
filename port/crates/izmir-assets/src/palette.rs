use crate::{AssetError, Result};

/// VGA 256-color palette stored as 6-bit RGB components (`0..=63`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette {
    pub rgb6: [[u8; 3]; 256],
}

/// Palette tint modes matching `turn2red` (damage) and `turn2blue` (item pickup) in `IZIZ.ASM`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PaletteTint {
    #[default]
    Normal,
    RedOnly,
    BlueOnly,
}

impl Default for Palette {
    fn default() -> Self {
        Self {
            rgb6: [[0; 3]; 256],
        }
    }
}

impl Palette {
    /// Parses 768 bytes of 6-bit VGA RGB data (`0..=63`).
    pub fn parse_vga6(data: &[u8]) -> Result<Self> {
        if data.len() < 768 {
            return Err(AssetError::UnexpectedEof("VGA palette (768 bytes)"));
        }
        let mut rgb6 = [[0u8; 3]; 256];
        for (i, entry) in rgb6.iter_mut().enumerate() {
            let base = i * 3;
            entry[0] = data[base].min(63);
            entry[1] = data[base + 1].min(63);
            entry[2] = data[base + 2].min(63);
        }
        Ok(Self { rgb6 })
    }

    /// Parses 768 bytes of 8-bit RGB data (such as PCX palettes), shifting each component `>> 2`.
    pub fn parse_rgb8(data: &[u8]) -> Result<Self> {
        if data.len() < 768 {
            return Err(AssetError::UnexpectedEof("8-bit RGB palette (768 bytes)"));
        }
        let mut rgb6 = [[0u8; 3]; 256];
        for (i, entry) in rgb6.iter_mut().enumerate() {
            let base = i * 3;
            entry[0] = data[base] >> 2;
            entry[1] = data[base + 1] >> 2;
            entry[2] = data[base + 2] >> 2;
        }
        Ok(Self { rgb6 })
    }

    /// Overwrites palette indices `0..76` with `SYSPAL`, matching `load_map` in `IZIZ.ASM`.
    pub fn apply_syspal(&mut self, syspal: &[[u8; 3]; 76]) {
        self.rgb6[..76].copy_from_slice(syspal);
    }

    /// Converts the palette to 8-bit RGBA (`[R, G, B, 255]`) after optional gamma LUT and tint.
    pub fn to_rgba8(&self, gamma: Option<&[u8; 64]>, tint: PaletteTint) -> [[u8; 4]; 256] {
        let mut out = [[0u8; 4]; 256];
        for (i, src) in self.rgb6.iter().enumerate() {
            let map_chan = |v: u8| -> u8 {
                let c = v.min(63);
                let g = match gamma {
                    Some(lut) => lut[usize::from(c)].min(63),
                    None => c,
                };
                (g << 2) | (g >> 4)
            };

            let (r, g, b) = match tint {
                PaletteTint::Normal => (map_chan(src[0]), map_chan(src[1]), map_chan(src[2])),
                PaletteTint::RedOnly => (map_chan(src[0]), 0, 0),
                PaletteTint::BlueOnly => (0, 0, map_chan(src[2])),
            };
            out[i] = [r, g, b, 255];
        }
        out
    }
}

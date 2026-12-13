use crate::{read_u16_le, read_u32_le, AssetError, Result};

/// Indexed 8-bit sprite (`<u16 width, u16 height>` followed by `width * height` palette indices).
/// Palette index `0` is transparent for masked sprite drawing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sprite {
    pub width: u16,
    pub height: u16,
    pub pixels: Vec<u8>,
}

impl Sprite {
    /// Parses a sprite starting at the beginning of `data`.
    pub fn parse_raw(data: &[u8]) -> Result<Self> {
        Self::parse_at(data, 0)
    }

    /// Parses a sprite located at `offset` within `data`.
    pub fn parse_at(data: &[u8], offset: usize) -> Result<Self> {
        let width = read_u16_le(data, offset)?;
        let height = read_u16_le(data, offset + 2)?;
        if width == 0 || height == 0 {
            return Err(AssetError::InvalidFormat(format!(
                "zero sprite dimension ({width}x{height}) at offset 0x{offset:x}"
            )));
        }
        let len = usize::from(width) * usize::from(height);
        let pix_start = offset
            .checked_add(4)
            .ok_or_else(|| AssetError::OutOfBounds("sprite pixel start overflow".into()))?;
        let pix_end = pix_start
            .checked_add(len)
            .ok_or_else(|| AssetError::OutOfBounds("sprite pixel end overflow".into()))?;
        let pixels = data
            .get(pix_start..pix_end)
            .ok_or_else(|| {
                AssetError::OutOfBounds(format!(
                    "sprite {width}x{height} at 0x{offset:x} exceeds buffer len 0x{:x}",
                    data.len()
                ))
            })?
            .to_vec();

        Ok(Self {
            width,
            height,
            pixels,
        })
    }
}

/// Parses a contiguous table of `u32` sprite offsets at `table_offset`.
///
/// When `count_hint` is `None`, the number of entries is derived from
/// `(first_ptr - table_offset) / 4`, which matches how TASM data files pack
/// pointer tables immediately before the first sprite payload.
pub fn parse_sprite_table(
    data: &[u8],
    table_offset: usize,
    count_hint: Option<usize>,
) -> Result<Vec<Sprite>> {
    let count = match count_hint {
        Some(n) => n,
        None => {
            let first_ptr = read_u32_le(data, table_offset)? as usize;
            if first_ptr <= table_offset || (first_ptr - table_offset) % 4 != 0 {
                return Err(AssetError::InvalidFormat(format!(
                    "invalid sprite table at 0x{table_offset:x}: first_ptr=0x{first_ptr:x}"
                )));
            }
            (first_ptr - table_offset) / 4
        }
    };

    if count == 0 || count > 256 {
        return Err(AssetError::InvalidFormat(format!(
            "implausible sprite table count {count} at 0x{table_offset:x}"
        )));
    }

    let mut sprites = Vec::with_capacity(count);
    for i in 0..count {
        let ptr_off = table_offset + i * 4;
        let spr_off = read_u32_le(data, ptr_off)? as usize;
        sprites.push(Sprite::parse_at(data, spr_off)?);
    }
    Ok(sprites)
}

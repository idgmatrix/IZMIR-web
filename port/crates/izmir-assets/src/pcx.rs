use crate::palette::Palette;
use crate::{read_u16_le, AssetError, Result};

/// Decoded 8-bit indexed PCX image and its 256-color 6-bit VGA palette.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PcxImage {
    pub width: u16,
    pub height: u16,
    pub pixels: Vec<u8>,
    pub palette: Palette,
}

impl PcxImage {
    /// Parses both standard 128-byte header PCX files (`*.PCX`) and headerless
    /// `SPLITH`-stripped PCX files (`MENU.GRP`, `HELP.GRP`, `HELPE.GRP`).
    pub fn parse(data: &[u8]) -> Result<Self> {
        let has_header =
            data.len() >= 128 && data[0] == 0x0A && data[2] == 0x01 && data[3] == 0x08;

        let (width, height, rle_start) = if has_header {
            let xmin = read_u16_le(data, 4)?;
            let ymin = read_u16_le(data, 6)?;
            let xmax = read_u16_le(data, 8)?;
            let ymax = read_u16_le(data, 10)?;
            if xmax < xmin || ymax < ymin {
                return Err(AssetError::InvalidFormat(format!(
                    "invalid PCX bounds ({xmin},{ymin})..({xmax},{ymax})"
                )));
            }
            (xmax - xmin + 1, ymax - ymin + 1, 128usize)
        } else {
            (320u16, 200u16, 0usize)
        };

        let target_len = usize::from(width) * usize::from(height);
        let mut pixels = Vec::with_capacity(target_len);
        let mut pos = rle_start;

        while pixels.len() < target_len {
            let b = *data
                .get(pos)
                .ok_or(AssetError::UnexpectedEof("PCX RLE stream"))?;
            pos += 1;
            if b > 0xC0 {
                let count = usize::from(b & 0x3F);
                let val = *data
                    .get(pos)
                    .ok_or(AssetError::UnexpectedEof("PCX RLE repeat value"))?;
                pos += 1;
                let rem = target_len - pixels.len();
                let n = count.min(rem);
                pixels.resize(pixels.len() + n, val);
            } else {
                pixels.push(b);
            }
        }

        let pal_slice = if pos + 1 + 768 <= data.len() && data[pos] == 0x0C {
            &data[pos + 1..pos + 1 + 768]
        } else if data.len() >= 769 && data[data.len() - 769] == 0x0C {
            &data[data.len() - 768..]
        } else {
            return Err(AssetError::InvalidFormat(
                "missing 0x0C VGA palette marker after PCX stream".into(),
            ));
        };

        let palette = Palette::parse_rgb8(pal_slice)?;
        Ok(Self {
            width,
            height,
            pixels,
            palette,
        })
    }
}

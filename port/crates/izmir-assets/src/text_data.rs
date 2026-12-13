use crate::palette::Palette;
use crate::sprite::Sprite;
use crate::{AssetError, Result};

/// Parses TASM `dw` / `db` lines into a raw little-endian byte stream.
fn parse_tasm_bytes(text: &str) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    for (line_idx, raw_line) in text.lines().enumerate() {
        let no_comment = raw_line.split(';').next().unwrap_or("").trim();
        if no_comment.is_empty() {
            continue;
        }
        let lower = no_comment.to_ascii_lowercase();
        let (is_word, rest) = if let Some(r) = lower.strip_prefix("dw") {
            if r.starts_with(char::is_whitespace) {
                (true, &no_comment[2..])
            } else {
                continue;
            }
        } else if let Some(r) = lower.strip_prefix("db") {
            if r.starts_with(char::is_whitespace) {
                (false, &no_comment[2..])
            } else {
                continue;
            }
        } else {
            return Err(AssetError::InvalidFormat(format!(
                "unsupported TASM directive at line {}: {no_comment}",
                line_idx + 1
            )));
        };

        for token in rest.split(',') {
            let t = token.trim();
            if t.is_empty() {
                continue;
            }
            let val = parse_tasm_int(t).ok_or_else(|| {
                AssetError::InvalidFormat(format!(
                    "invalid integer token '{t}' at line {}",
                    line_idx + 1
                ))
            })?;
            if is_word {
                let w = u16::try_from(val).map_err(|_| {
                    AssetError::InvalidFormat(format!("dw value out of u16 range: {val}"))
                })?;
                out.extend_from_slice(&w.to_le_bytes());
            } else {
                let b = u8::try_from(val).map_err(|_| {
                    AssetError::InvalidFormat(format!("db value out of u8 range: {val}"))
                })?;
                out.push(b);
            }
        }
    }
    Ok(out)
}

fn parse_tasm_int(token: &str) -> Option<i64> {
    if let Some(hex) = token
        .strip_suffix('h')
        .or_else(|| token.strip_suffix('H'))
    {
        i64::from_str_radix(hex, 16).ok()
    } else if let Some(hex) = token
        .strip_prefix("0x")
        .or_else(|| token.strip_prefix("0X"))
    {
        i64::from_str_radix(hex, 16).ok()
    } else {
        token.parse::<i64>().ok()
    }
}

/// Parses a TASM `.INC` or `.SPR` sprite file (`PANNEL.INC`, `ENBAR*.SPR`, `SLDBAR*.SPR`, `PLY*.SPR`).
pub fn parse_tasm_sprite(text: &str) -> Result<Sprite> {
    let bytes = parse_tasm_bytes(text)?;
    Sprite::parse_raw(&bytes)
}

/// Parses the first 76 RGB entries (228 bytes) of `SYSPAL.INC` used by `load_map`.
pub fn parse_syspal(text: &str) -> Result<[[u8; 3]; 76]> {
    let bytes = parse_tasm_bytes(text)?;
    if bytes.len() < 76 * 3 {
        return Err(AssetError::UnexpectedEof("SYSPAL.INC (at least 228 bytes)"));
    }
    let mut syspal = [[0u8; 3]; 76];
    for (i, entry) in syspal.iter_mut().enumerate() {
        let base = i * 3;
        entry[0] = bytes[base].min(63);
        entry[1] = bytes[base + 1].min(63);
        entry[2] = bytes[base + 2].min(63);
    }
    Ok(syspal)
}

/// Parses all 256 colors (768 bytes) of `SYSPAL.INC` as a `Palette`.
pub fn parse_syspal_full(text: &str) -> Result<Palette> {
    let bytes = parse_tasm_bytes(text)?;
    Palette::parse_vga6(&bytes)
}

/// Parses `SINTABLE.INC` into 256 signed 16-bit Q15 fixed-point sine values.
pub fn parse_sintable(text: &str) -> Result<[i16; 256]> {
    let bytes = parse_tasm_bytes(text)?;
    if bytes.len() != 512 {
        return Err(AssetError::InvalidFormat(format!(
            "SINTABLE.INC expected 512 bytes, got {}",
            bytes.len()
        )));
    }
    let mut table = [0i16; 256];
    for (i, slot) in table.iter_mut().enumerate() {
        *slot = i16::from_le_bytes([bytes[i * 2], bytes[i * 2 + 1]]);
    }
    Ok(table)
}

/// Parses `GAMMA11.DAT`..`GAMMA15.DAT` into a 64-entry 6-bit gamma lookup table.
pub fn parse_gamma_lut(text: &str) -> Result<[u8; 64]> {
    let bytes = parse_tasm_bytes(text)?;
    if bytes.len() != 64 {
        return Err(AssetError::InvalidFormat(format!(
            "GAMMA LUT expected 64 bytes, got {}",
            bytes.len()
        )));
    }
    let mut lut = [0u8; 64];
    lut.copy_from_slice(&bytes);
    Ok(lut)
}

/// Parses `PASS.INC` into 20 four-byte password entries.
pub fn parse_pass_table(text: &str) -> Result<[[u8; 4]; 20]> {
    let bytes = parse_tasm_bytes(text)?;
    if bytes.len() != 80 {
        return Err(AssetError::InvalidFormat(format!(
            "PASS.INC expected 80 bytes, got {}",
            bytes.len()
        )));
    }
    let mut table = [[0u8; 4]; 20];
    for (i, entry) in table.iter_mut().enumerate() {
        entry.copy_from_slice(&bytes[i * 4..(i + 1) * 4]);
    }
    Ok(table)
}

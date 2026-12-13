use crate::{read_u16_le, AssetError, Result};

/// Metadata extracted from a Standard MIDI File (`MThd` + `MTrk` chunks).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmfInfo {
    pub format: u16,
    pub track_count: u16,
    pub ppqn: u16,
    pub channels: Vec<u8>,
    pub programs: Vec<(u8, u8)>,
}

/// Decompresses an `LZEXE`-compressed buffer (exact port of `LZEXE` in `IZ_DEMO1.ASM`).
pub fn decompress(src: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(src.len() * 4);
    let mut pos = 0usize;

    let mut bp = read_u16_le(src, pos)?;
    pos += 2;
    let mut dl: u8 = 16;

    let mut next_bit = |pos: &mut usize| -> Result<u8> {
        let bit = (bp & 1) as u8;
        bp >>= 1;
        dl -= 1;
        if dl == 0 {
            bp = read_u16_le(src, *pos)?;
            *pos += 2;
            dl = 16;
        }
        Ok(bit)
    };

    loop {
        if next_bit(&mut pos)? != 0 {
            let lit = *src.get(pos).ok_or(AssetError::UnexpectedEof("LZEXE literal"))?;
            pos += 1;
            out.push(lit);
        } else {
            let (count, dist): (usize, usize) = if next_bit(&mut pos)? == 0 {
                let b1 = next_bit(&mut pos)?;
                let b0 = next_bit(&mut pos)?;
                let cx = usize::from((b1 << 1) | b0) + 2;
                let low = *src
                    .get(pos)
                    .ok_or(AssetError::UnexpectedEof("LZEXE short dist"))?;
                pos += 1;
                let dist = 256 - usize::from(low);
                (cx, dist)
            } else {
                let ax = read_u16_le(src, pos)?;
                pos += 2;
                let al = ax & 0xFF;
                let ah = (ax >> 8) & 0xFF;
                let signed_off = ((ah | 0xE0) << 8) | al;
                let dist = 65536 - usize::from(signed_off);
                let cnt = ah >> 5;
                if cnt == 0 {
                    let b = *src
                        .get(pos)
                        .ok_or(AssetError::UnexpectedEof("LZEXE ext count"))?;
                    pos += 1;
                    if b == 0 {
                        continue;
                    } else if b == 1 {
                        break;
                    } else {
                        (usize::from(b) + 1, dist)
                    }
                } else {
                    (usize::from(cnt) + 2, dist)
                }
            };

            if dist == 0 || dist > out.len() {
                return Err(AssetError::OutOfBounds(format!(
                    "LZEXE backreference dist={dist} exceeds output len {}",
                    out.len()
                )));
            }
            for _ in 0..count {
                let byte = out[out.len() - dist];
                out.push(byte);
            }
        }
    }

    Ok(out)
}

/// Validates a Standard MIDI File (`MThd` + all `MTrk` chunks) and collects channels/programs.
pub fn validate_smf(midi: &[u8]) -> Result<SmfInfo> {
    if midi.len() < 14 || &midi[0..4] != b"MThd" {
        return Err(AssetError::InvalidMagic("SMF MThd header"));
    }
    let hdr_len = u32::from_be_bytes([midi[4], midi[5], midi[6], midi[7]]);
    if hdr_len != 6 {
        return Err(AssetError::InvalidFormat(format!(
            "SMF expected MThd len 6, got {hdr_len}"
        )));
    }
    let format = u16::from_be_bytes([midi[8], midi[9]]);
    let track_count = u16::from_be_bytes([midi[10], midi[11]]);
    let ppqn = u16::from_be_bytes([midi[12], midi[13]]);

    let mut pos = 14usize;
    let mut channels = Vec::new();
    let mut programs = Vec::new();

    for t in 0..track_count {
        if midi.get(pos..pos + 4) != Some(b"MTrk") {
            return Err(AssetError::InvalidFormat(format!(
                "SMF track {t} missing MTrk signature at 0x{pos:x}"
            )));
        }
        let len_bytes = midi
            .get(pos + 4..pos + 8)
            .ok_or(AssetError::UnexpectedEof("SMF MTrk length"))?;
        let trk_len =
            u32::from_be_bytes([len_bytes[0], len_bytes[1], len_bytes[2], len_bytes[3]]) as usize;
        let trk_start = pos + 8;
        let trk_end = trk_start + trk_len;
        let trk = midi
            .get(trk_start..trk_end)
            .ok_or(AssetError::UnexpectedEof("SMF MTrk payload"))?;
        scan_track(trk, &mut channels, &mut programs)?;
        pos = trk_end;
    }

    channels.sort_unstable();
    channels.dedup();
    programs.sort_unstable();
    programs.dedup();

    Ok(SmfInfo {
        format,
        track_count,
        ppqn,
        channels,
        programs,
    })
}

fn read_vlq(data: &[u8], pos: &mut usize) -> Result<usize> {
    let mut val = 0usize;
    for _ in 0..4 {
        let b = *data.get(*pos).ok_or(AssetError::UnexpectedEof("MIDI VLQ"))?;
        *pos += 1;
        val = (val << 7) | usize::from(b & 0x7F);
        if b & 0x80 == 0 {
            return Ok(val);
        }
    }
    Err(AssetError::InvalidFormat("MIDI VLQ exceeds 4 bytes".into()))
}

fn scan_track(
    trk: &[u8],
    channels: &mut Vec<u8>,
    programs: &mut Vec<(u8, u8)>,
) -> Result<()> {
    let mut i = 0usize;
    let mut running = 0u8;
    while i < trk.len() {
        let _delta = read_vlq(trk, &mut i)?;
        let first = *trk.get(i).ok_or(AssetError::UnexpectedEof("MIDI status"))?;
        let status = if first & 0x80 != 0 {
            i += 1;
            if first < 0xF0 {
                running = first;
            }
            first
        } else {
            if running == 0 {
                return Err(AssetError::InvalidFormat("MIDI running status unset".into()));
            }
            running
        };

        if status == 0xFF {
            let _meta_type = *trk.get(i).ok_or(AssetError::UnexpectedEof("MIDI meta type"))?;
            i += 1;
            let len = read_vlq(trk, &mut i)?;
            i = i
                .checked_add(len)
                .filter(|&end| end <= trk.len())
                .ok_or(AssetError::UnexpectedEof("MIDI meta payload"))?;
        } else if status == 0xF0 || status == 0xF7 {
            let len = read_vlq(trk, &mut i)?;
            i = i
                .checked_add(len)
                .filter(|&end| end <= trk.len())
                .ok_or(AssetError::UnexpectedEof("MIDI SysEx payload"))?;
        } else {
            let ch = status & 0x0F;
            channels.push(ch);
            match status & 0xF0 {
                0xC0 => {
                    let prog = *trk.get(i).ok_or(AssetError::UnexpectedEof("MIDI program"))?;
                    i += 1;
                    programs.push((ch, prog));
                }
                0xD0 => {
                    i += 1;
                }
                0x80 | 0x90 | 0xA0 | 0xB0 | 0xE0 => {
                    i += 2;
                }
                _ => {
                    return Err(AssetError::InvalidFormat(format!(
                        "unexpected MIDI status 0x{status:02x}"
                    )));
                }
            }
            if i > trk.len() {
                return Err(AssetError::UnexpectedEof("MIDI channel event data"));
            }
        }
    }
    Ok(())
}

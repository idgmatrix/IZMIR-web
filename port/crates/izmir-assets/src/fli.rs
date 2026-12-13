use crate::palette::Palette;
use crate::{read_u16_le, read_u32_le, AssetError, Result};

const FLI_MAGIC: u16 = 0xAF11;
const FLI_FRAME_MAGIC: u16 = 0xF1FA;

/// 128-byte Autodesk FLI header (`*.GRP` movie files).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FliHeader {
    pub file_size: u32,
    pub frames: u16,
    pub width: u16,
    pub height: u16,
    pub depth: u16,
    pub flags: u16,
    pub speed: u16,
}

/// Parsed Autodesk FLI animation container.
#[derive(Debug, Clone)]
pub struct FliAnimation {
    pub header: FliHeader,
    data: Vec<u8>,
}

impl FliAnimation {
    pub fn parse(data: Vec<u8>) -> Result<Self> {
        if data.len() < 128 {
            return Err(AssetError::UnexpectedEof("FLI 128-byte header"));
        }
        let magic = read_u16_le(&data, 4)?;
        if magic != FLI_MAGIC {
            return Err(AssetError::InvalidMagic("FLI 0xAF11 header"));
        }
        let header = FliHeader {
            file_size: read_u32_le(&data, 0)?,
            frames: read_u16_le(&data, 6)?,
            width: read_u16_le(&data, 8)?,
            height: read_u16_le(&data, 10)?,
            depth: read_u16_le(&data, 12)?,
            flags: read_u16_le(&data, 14)?,
            speed: read_u16_le(&data, 16)?,
        };
        if header.width == 0 || header.height == 0 {
            return Err(AssetError::InvalidFormat(format!(
                "invalid FLI dimensions {}x{}",
                header.width, header.height
            )));
        }
        Ok(Self { header, data })
    }

    pub fn decoder(&self) -> FliDecoder<'_> {
        let fb_len = usize::from(self.header.width) * usize::from(self.header.height);
        FliDecoder {
            anim: self,
            cursor: 128,
            frame_index: 0,
            framebuffer: vec![0u8; fb_len],
            palette: Palette::default(),
        }
    }
}

/// Stateful frame-by-frame decoder for an `FliAnimation`.
pub struct FliDecoder<'a> {
    anim: &'a FliAnimation,
    cursor: usize,
    frame_index: u16,
    pub framebuffer: Vec<u8>,
    pub palette: Palette,
}

impl<'a> FliDecoder<'a> {
    pub fn reset(&mut self) {
        self.cursor = 128;
        self.frame_index = 0;
        self.framebuffer.fill(0);
    }

    pub fn current_frame_index(&self) -> u16 {
        self.frame_index
    }

    pub fn total_frames(&self) -> u16 {
        self.anim.header.frames
    }

    /// Decodes the next frame into `self.framebuffer` and `self.palette`.
    /// Returns `Ok(false)` once all `header.frames` frames have been decoded.
    pub fn next_frame(&mut self) -> Result<bool> {
        if self.frame_index >= self.anim.header.frames {
            return Ok(false);
        }
        let data = &self.anim.data;
        if self.cursor + 16 > data.len() {
            return Err(AssetError::UnexpectedEof("FLI frame header"));
        }
        let frame_size = read_u32_le(data, self.cursor)? as usize;
        let frame_magic = read_u16_le(data, self.cursor + 4)?;
        if frame_magic != FLI_FRAME_MAGIC {
            return Err(AssetError::InvalidFormat(format!(
                "FLI frame {} invalid magic 0x{frame_magic:04x} at offset 0x{:x}",
                self.frame_index, self.cursor
            )));
        }
        if frame_size < 16 {
            return Err(AssetError::InvalidFormat(format!(
                "FLI frame {} size {frame_size} < 16",
                self.frame_index
            )));
        }
        let frame_end = self.cursor + frame_size;
        if frame_end > data.len() {
            return Err(AssetError::UnexpectedEof("FLI frame payload"));
        }

        let num_chunks = read_u16_le(data, self.cursor + 6)?;
        let mut chunk_pos = self.cursor + 16;

        for chunk_idx in 0..num_chunks {
            if chunk_pos + 6 > frame_end {
                return Err(AssetError::UnexpectedEof("FLI chunk header"));
            }
            let chunk_size = read_u32_le(data, chunk_pos)? as usize;
            let chunk_type = read_u16_le(data, chunk_pos + 4)?;
            if chunk_size < 6 {
                return Err(AssetError::InvalidFormat(format!(
                    "FLI frame {} chunk {} size {chunk_size} < 6",
                    self.frame_index, chunk_idx
                )));
            }
            let chunk_end = chunk_pos + chunk_size;
            if chunk_end > frame_end + 1 {
                return Err(AssetError::OutOfBounds(format!(
                    "FLI frame {} chunk {} exceeds frame end",
                    self.frame_index, chunk_idx
                )));
            }
            let payload = &data[chunk_pos + 6..chunk_end.min(frame_end)];
            self.apply_chunk(chunk_type, payload)?;
            chunk_pos = chunk_end;
        }

        self.cursor = frame_end;
        self.frame_index += 1;
        Ok(true)
    }

    fn apply_chunk(&mut self, chunk_type: u16, payload: &[u8]) -> Result<()> {
        let width = usize::from(self.anim.header.width);
        let height = usize::from(self.anim.header.height);
        match chunk_type {
            // FLI_COLOR (6-bit VGA RGB packets)
            11 => {
                let packets = read_u16_le(payload, 0)? as usize;
                let mut pos = 2usize;
                let mut color_idx = 0usize;
                for _ in 0..packets {
                    let skip = *payload.get(pos).ok_or(AssetError::UnexpectedEof("FLI_COLOR skip"))?
                        as usize;
                    let raw_count = *payload
                        .get(pos + 1)
                        .ok_or(AssetError::UnexpectedEof("FLI_COLOR count"))?;
                    pos += 2;
                    color_idx = (color_idx + skip) & 0xFF;
                    let count = if raw_count == 0 {
                        256usize
                    } else {
                        usize::from(raw_count)
                    };
                    for _ in 0..count {
                        let rgb = payload
                            .get(pos..pos + 3)
                            .ok_or(AssetError::UnexpectedEof("FLI_COLOR rgb"))?;
                        pos += 3;
                        self.palette.rgb6[color_idx] =
                            [rgb[0].min(63), rgb[1].min(63), rgb[2].min(63)];
                        color_idx = (color_idx + 1) & 0xFF;
                    }
                }
            }
            // FLI_LC (Line Compressed delta)
            12 => {
                let start_line = usize::from(read_u16_le(payload, 0)?);
                let num_lines = usize::from(read_u16_le(payload, 2)?);
                let mut pos = 4usize;
                for line_off in 0..num_lines {
                    let y = start_line + line_off;
                    if y >= height {
                        return Err(AssetError::OutOfBounds(format!(
                            "FLI_LC line {y} >= height {height}"
                        )));
                    }
                    let packets =
                        *payload.get(pos).ok_or(AssetError::UnexpectedEof("FLI_LC packets"))?;
                    pos += 1;
                    let row_base = y * width;
                    let mut x = 0usize;
                    for _ in 0..packets {
                        let skip =
                            *payload.get(pos).ok_or(AssetError::UnexpectedEof("FLI_LC skip"))?
                                as usize;
                        let count = *payload
                            .get(pos + 1)
                            .ok_or(AssetError::UnexpectedEof("FLI_LC count"))?
                            as i8;
                        pos += 2;
                        x += skip;
                        if count >= 0 {
                            let n = count as usize;
                            let src = payload
                                .get(pos..pos + n)
                                .ok_or(AssetError::UnexpectedEof("FLI_LC literals"))?;
                            pos += n;
                            if x + n > width {
                                return Err(AssetError::OutOfBounds("FLI_LC literal overflow".into()));
                            }
                            self.framebuffer[row_base + x..row_base + x + n].copy_from_slice(src);
                            x += n;
                        } else {
                            let n = (-i16::from(count)) as usize;
                            let val = *payload
                                .get(pos)
                                .ok_or(AssetError::UnexpectedEof("FLI_LC repeat byte"))?;
                            pos += 1;
                            if x + n > width {
                                return Err(AssetError::OutOfBounds("FLI_LC repeat overflow".into()));
                            }
                            self.framebuffer[row_base + x..row_base + x + n].fill(val);
                            x += n;
                        }
                    }
                }
            }
            // FLI_BLACK
            13 => {
                self.framebuffer.fill(0);
            }
            // FLI_COPY (chunk 16, and chunk 14 per MIRINAE_0 jump table)
            14 | 16 => {
                let expected = width * height;
                let src = payload
                    .get(..expected)
                    .ok_or(AssetError::UnexpectedEof("FLI_COPY frame"))?;
                self.framebuffer.copy_from_slice(src);
            }
            // FLI_BRUN (Byte Run-Length full frame)
            15 => {
                let mut pos = 0usize;
                for y in 0..height {
                    let packets = *payload
                        .get(pos)
                        .ok_or(AssetError::UnexpectedEof("FLI_BRUN packets"))?;
                    pos += 1;
                    let row_base = y * width;
                    let mut x = 0usize;
                    if packets == 0 {
                        // Guard: if a 320-px line has >= 256 packets or 0-packet marker, decode until x >= width.
                        while x < width {
                            let count = *payload
                                .get(pos)
                                .ok_or(AssetError::UnexpectedEof("FLI_BRUN count"))?
                                as i8;
                            pos += 1;
                            if count < 0 {
                                let n = (-i16::from(count)) as usize;
                                let src = payload
                                    .get(pos..pos + n)
                                    .ok_or(AssetError::UnexpectedEof("FLI_BRUN literals"))?;
                                pos += n;
                                let copy_n = n.min(width - x);
                                self.framebuffer[row_base + x..row_base + x + copy_n]
                                    .copy_from_slice(&src[..copy_n]);
                                x += n;
                            } else {
                                let n = count as usize;
                                let val = *payload
                                    .get(pos)
                                    .ok_or(AssetError::UnexpectedEof("FLI_BRUN repeat"))?;
                                pos += 1;
                                let fill_n = n.min(width - x);
                                self.framebuffer[row_base + x..row_base + x + fill_n].fill(val);
                                x += n;
                            }
                        }
                    } else {
                        for _ in 0..packets {
                            let count = *payload
                                .get(pos)
                                .ok_or(AssetError::UnexpectedEof("FLI_BRUN count"))?
                                as i8;
                            pos += 1;
                            if count < 0 {
                                let n = (-i16::from(count)) as usize;
                                let src = payload
                                    .get(pos..pos + n)
                                    .ok_or(AssetError::UnexpectedEof("FLI_BRUN literals"))?;
                                pos += n;
                                if x + n > width {
                                    return Err(AssetError::OutOfBounds(
                                        "FLI_BRUN literal overflow".into(),
                                    ));
                                }
                                self.framebuffer[row_base + x..row_base + x + n]
                                    .copy_from_slice(src);
                                x += n;
                            } else {
                                let n = count as usize;
                                let val = *payload
                                    .get(pos)
                                    .ok_or(AssetError::UnexpectedEof("FLI_BRUN repeat"))?;
                                pos += 1;
                                if x + n > width {
                                    return Err(AssetError::OutOfBounds(
                                        "FLI_BRUN repeat overflow".into(),
                                    ));
                                }
                                self.framebuffer[row_base + x..row_base + x + n].fill(val);
                                x += n;
                            }
                        }
                    }
                }
            }
            other => {
                return Err(AssetError::InvalidFormat(format!(
                    "unsupported FLI chunk type {other}"
                )));
            }
        }
        Ok(())
    }
}

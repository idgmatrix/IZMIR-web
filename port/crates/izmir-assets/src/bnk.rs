use crate::{read_u16_le, read_u32_le, AssetError, Result};

const BNK_SIG: &[u8; 6] = b"ADLIB-";

/// 13-byte AdLib OPL2 operator timbre parameters inside a `.BNK` instrument record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OplOperator {
    pub ksl: u8,
    pub multiple: u8,
    pub feedback: u8,
    pub attack: u8,
    pub sustain: u8,
    pub eg: u8,
    pub decay: u8,
    pub release: u8,
    pub total_level: u8,
    pub am: u8,
    pub vib: u8,
    pub ksr: u8,
    pub fm_type: u8,
}

impl OplOperator {
    fn parse(data: &[u8]) -> Result<Self> {
        if data.len() < 13 {
            return Err(AssetError::UnexpectedEof("OplOperator (13 bytes)"));
        }
        Ok(Self {
            ksl: data[0],
            multiple: data[1],
            feedback: data[2],
            attack: data[3],
            sustain: data[4],
            eg: data[5],
            decay: data[6],
            release: data[7],
            total_level: data[8],
            am: data[9],
            vib: data[10],
            ksr: data[11],
            fm_type: data[12],
        })
    }
}

/// Complete 30-byte AdLib OPL2 instrument patch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BnkInstrument {
    pub name: String,
    pub mode: u8,
    pub voice_num: u8,
    pub modulator: OplOperator,
    pub carrier: OplOperator,
    pub mod_wave: u8,
    pub car_wave: u8,
}

/// Parsed AdLib `.BNK` v1.0 instrument bank (`MIRINAE.BNK`).
#[derive(Debug, Clone)]
pub struct BnkBank {
    pub version_major: u8,
    pub version_minor: u8,
    pub instruments: Vec<BnkInstrument>,
}

impl BnkBank {
    pub fn parse(data: &[u8]) -> Result<Self> {
        if data.len() < 28 {
            return Err(AssetError::UnexpectedEof("BNK header"));
        }
        if data.get(2..8) != Some(BNK_SIG) {
            return Err(AssetError::InvalidMagic("AdLib BNK signature"));
        }
        let version_major = data[0];
        let version_minor = data[1];
        let num_used = read_u16_le(data, 8)? as usize;
        let num_inst = read_u16_le(data, 10)? as usize;
        let off_names = read_u32_le(data, 12)? as usize;
        let off_data = read_u32_le(data, 16)? as usize;

        let mut instruments = Vec::with_capacity(num_used);
        for i in 0..num_used {
            let name_rec = data
                .get(off_names + i * 12..off_names + (i + 1) * 12)
                .ok_or(AssetError::UnexpectedEof("BNK name record"))?;
            let data_idx = u16::from_le_bytes([name_rec[0], name_rec[1]]) as usize;
            if data_idx >= num_inst {
                return Err(AssetError::OutOfBounds(format!(
                    "BNK name {i} data_idx {data_idx} >= num_inst {num_inst}"
                )));
            }
            let raw_name = &name_rec[3..12];
            let end = raw_name.iter().position(|&b| b == 0).unwrap_or(raw_name.len());
            let name = String::from_utf8_lossy(&raw_name[..end]).into_owned();

            let inst_rec = data
                .get(off_data + data_idx * 30..off_data + (data_idx + 1) * 30)
                .ok_or(AssetError::UnexpectedEof("BNK timbre record"))?;
            instruments.push(BnkInstrument {
                name,
                mode: inst_rec[0],
                voice_num: inst_rec[1],
                modulator: OplOperator::parse(&inst_rec[2..15])?,
                carrier: OplOperator::parse(&inst_rec[15..28])?,
                mod_wave: inst_rec[28],
                car_wave: inst_rec[29],
            });
        }

        Ok(Self {
            version_major,
            version_minor,
            instruments,
        })
    }
}

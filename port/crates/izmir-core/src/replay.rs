use crate::types::{InputState, PlayStyle, RunState};

const REPLAY_MAGIC: &[u8; 4] = b"IZRP";
const REPLAY_VERSION: u8 = 1;
const HEADER_LEN: usize = 38;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReplayFrame {
    pub flags: u8,
    pub move_x: i8,
    pub move_y: i8,
}

impl ReplayFrame {
    pub fn from_input(input: &InputState) -> Self {
        let mut flags = 0u8;
        if input.up {
            flags |= 1 << 0;
        }
        if input.down {
            flags |= 1 << 1;
        }
        if input.left {
            flags |= 1 << 2;
        }
        if input.right {
            flags |= 1 << 3;
        }
        if input.fire {
            flags |= 1 << 4;
        }
        if input.weapon_next_edge {
            flags |= 1 << 5;
        }
        Self {
            flags,
            move_x: input.move_x.clamp(-100, 100),
            move_y: input.move_y.clamp(-100, 100),
        }
    }

    pub fn to_input(self) -> InputState {
        InputState {
            up: (self.flags & (1 << 0)) != 0,
            down: (self.flags & (1 << 1)) != 0,
            left: (self.flags & (1 << 2)) != 0,
            right: (self.flags & (1 << 3)) != 0,
            fire: (self.flags & (1 << 4)) != 0,
            weapon_next_edge: (self.flags & (1 << 5)) != 0,
            move_x: self.move_x.clamp(-100, 100),
            move_y: self.move_y.clamp(-100, 100),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayData {
    pub stage_no: u8,
    pub play_style: PlayStyle,
    pub boss_rush: bool,
    pub initial_run: RunState,
    pub frames: Vec<ReplayFrame>,
}

impl ReplayData {
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(HEADER_LEN + self.frames.len() * 3);
        out.extend_from_slice(REPLAY_MAGIC);
        out.push(REPLAY_VERSION);
        out.push(self.stage_no.clamp(1, 7));
        out.push(match self.play_style {
            PlayStyle::Classic => 0,
            PlayStyle::Arrange => 1,
        });
        out.push(u8::from(self.boss_rush));
        out.push(self.initial_run.lives);
        out.push(self.initial_run.weapon.min(4) as u8);
        out.extend_from_slice(&self.initial_run.score.to_le_bytes());
        for ammo in self.initial_run.weapon_ammo {
            out.extend_from_slice(&ammo.to_le_bytes());
        }
        out.extend_from_slice(&(self.frames.len() as u32).to_le_bytes());
        for f in &self.frames {
            out.push(f.flags);
            out.push(f.move_x as u8);
            out.push(f.move_y as u8);
        }
        out
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < HEADER_LEN {
            return Err("replay file too short".to_string());
        }
        if &bytes[0..4] != REPLAY_MAGIC {
            return Err("invalid replay magic".to_string());
        }
        if bytes[4] != REPLAY_VERSION {
            return Err(format!("unsupported replay version {}", bytes[4]));
        }
        let stage_no = bytes[5].clamp(1, 7);
        let play_style = if bytes[6] == 1 {
            PlayStyle::Arrange
        } else {
            PlayStyle::Classic
        };
        let boss_rush = bytes[7] != 0;
        let lives = bytes[8].max(1);
        let weapon = usize::from(bytes[9]).min(4);
        let score = u32::from_le_bytes(bytes[10..14].try_into().unwrap());
        let mut weapon_ammo = [0u32; 5];
        for (i, slot) in weapon_ammo.iter_mut().enumerate() {
            let off = 14 + i * 4;
            *slot = u32::from_le_bytes(bytes[off..off + 4].try_into().unwrap());
        }
        let frame_count = u32::from_le_bytes(bytes[34..38].try_into().unwrap()) as usize;
        let expected_len = HEADER_LEN + frame_count.saturating_mul(3);
        if bytes.len() != expected_len {
            return Err(format!(
                "replay length mismatch: expected {expected_len}, got {}",
                bytes.len()
            ));
        }

        let mut frames = Vec::with_capacity(frame_count);
        for chunk in bytes[HEADER_LEN..].chunks_exact(3) {
            frames.push(ReplayFrame {
                flags: chunk[0],
                move_x: chunk[1] as i8,
                move_y: chunk[2] as i8,
            });
        }

        Ok(Self {
            stage_no,
            play_style,
            boss_rush,
            initial_run: RunState {
                stage_no,
                lives,
                score,
                weapon,
                weapon_ammo,
                play_style,
                boss_rush,
            },
            frames,
        })
    }
}

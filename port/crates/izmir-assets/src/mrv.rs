use crate::{AssetError, Result};

/// Sound Blaster playback sample rate configured in `IZIZ.ASM` (`setSampleRate_(8000)`).
pub const MRV_SAMPLE_RATE: u32 = 8000;

/// Raw 8-bit unsigned mono PCM sound effect (`*.MRV`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MrvSound {
    pub raw_u8: Vec<u8>,
}

impl MrvSound {
    pub fn parse(data: Vec<u8>) -> Result<Self> {
        if data.is_empty() {
            return Err(AssetError::InvalidFormat("empty MRV sound file".into()));
        }
        Ok(Self { raw_u8: data })
    }

    /// Converts 8-bit unsigned samples (`0..=255`) to centered `f32` (`-1.0..=1.0`)
    /// with DC-offset removal for cleaner Web Audio playback.
    pub fn to_f32_centered(&self) -> Vec<f32> {
        let sum: f64 = self.raw_u8.iter().map(|&b| f64::from(b)).sum();
        let mean = sum / (self.raw_u8.len() as f64);
        self.raw_u8
            .iter()
            .map(|&b| ((f64::from(b) - mean) / 128.0).clamp(-1.0, 1.0) as f32)
            .collect()
    }

    pub fn duration_seconds(&self) -> f32 {
        (self.raw_u8.len() as f32) / (MRV_SAMPLE_RATE as f32)
    }
}

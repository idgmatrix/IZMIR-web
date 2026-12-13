use izmir_assets::mrv::MrvSound;
use izmir_audio::{BgmPlayer, SynthMode};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct IzmirAudio {
    player: BgmPlayer,
}

#[wasm_bindgen]
impl IzmirAudio {
    #[wasm_bindgen(constructor)]
    pub fn new(sample_rate: f32) -> IzmirAudio {
        IzmirAudio {
            player: BgmPlayer::new(sample_rate),
        }
    }

    pub fn load_bnk(&mut self, bytes: &[u8]) -> Result<(), JsValue> {
        self.player.load_bnk(bytes).map_err(|e| JsValue::from_str(&e))
    }

    pub fn load_soundfont(&mut self, bytes: &[u8]) -> Result<(), JsValue> {
        self.player
            .load_soundfont(bytes)
            .map_err(|e| JsValue::from_str(&e))
    }

    pub fn has_soundfont(&self) -> bool {
        self.player.has_soundfont()
    }

    pub fn load_track_pair(
        &mut self,
        adlib_mue: &[u8],
        gm_mue: &[u8],
        looping: bool,
    ) -> Result<(), JsValue> {
        self.player
            .load_track_pair(adlib_mue, gm_mue, looping)
            .map_err(|e| JsValue::from_str(&e))
    }

    pub fn set_mode(&mut self, mode: &str) {
        let m = match mode {
            "adlib" => SynthMode::AdLib,
            _ => SynthMode::GmGs,
        };
        self.player.set_mode(m);
    }

    pub fn mode(&self) -> String {
        match self.player.mode() {
            SynthMode::GmGs => String::from("gm"),
            SynthMode::AdLib => String::from("adlib"),
        }
    }

    pub fn play(&mut self) {
        self.player.play();
    }

    pub fn stop(&mut self) {
        self.player.stop();
    }

    pub fn set_volume(&mut self, vol: f32) {
        self.player.set_volume(vol);
    }

    pub fn render_stereo(&mut self, frames: usize) -> Vec<f32> {
        let mut out = vec![0.0f32; frames * 2];
        self.player.render_interleaved(&mut out);
        out
    }

    pub fn decode_mrv(bytes: &[u8]) -> Result<Vec<f32>, JsValue> {
        let mrv = MrvSound::parse(bytes.to_vec()).map_err(|e| JsValue::from_str(&e.to_string()))?;
        Ok(mrv.to_f32_centered())
    }
}

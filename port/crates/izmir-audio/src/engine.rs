use std::io::Cursor;
use std::sync::Arc;

use izmir_assets::bnk::BnkBank;
use izmir_assets::lzexe::decompress as lzexe_decompress;
use rustysynth::{SoundFont, Synthesizer, SynthesizerSettings};

use crate::gm_synth::GmSynth;
use crate::midi::{MidiEventKind, MidiSequencer, MidiSong};
use crate::opl2::Opl2Synth;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SynthMode {
    GmGs,
    AdLib,
}

pub struct BgmPlayer {
    sample_rate: f32,
    mode: SynthMode,
    opl2: Opl2Synth,
    gm_builtin: GmSynth,
    sf2: Option<(Arc<SoundFont>, Synthesizer)>,
    adlib_seq: Option<MidiSequencer>,
    gm_seq: Option<MidiSequencer>,
    playing: bool,
    volume: f32,
    sf2_left: Vec<f32>,
    sf2_right: Vec<f32>,
}

impl BgmPlayer {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.max(8000.0);
        Self {
            sample_rate: sr,
            mode: SynthMode::GmGs,
            opl2: Opl2Synth::new(sr),
            gm_builtin: GmSynth::new(sr),
            sf2: None,
            adlib_seq: None,
            gm_seq: None,
            playing: false,
            volume: 0.75,
            sf2_left: Vec::new(),
            sf2_right: Vec::new(),
        }
    }

    pub fn load_bnk(&mut self, bytes: &[u8]) -> Result<(), String> {
        let bank = BnkBank::parse(bytes).map_err(|e| e.to_string())?;
        self.opl2.load_bank(bank);
        Ok(())
    }

    pub fn load_soundfont(&mut self, sf2_bytes: &[u8]) -> Result<(), String> {
        let mut cur = Cursor::new(sf2_bytes);
        let sf = Arc::new(SoundFont::new(&mut cur).map_err(|e| format!("SoundFont load error: {e:?}"))?);
        let settings = SynthesizerSettings::new(self.sample_rate as i32);
        let synth = Synthesizer::new(&sf, &settings)
            .map_err(|e| format!("Synthesizer init error: {e:?}"))?;
        self.sf2 = Some((sf, synth));
        if let Some(seq) = &mut self.gm_seq {
            let t = seq.elapsed_seconds();
            if let Some((_, s)) = &mut self.sf2 {
                seq.seek_seconds(t, |ev| forward_to_rustysynth(s, ev));
            }
        }
        Ok(())
    }

    pub fn has_soundfont(&self) -> bool {
        self.sf2.is_some()
    }

    pub fn load_track_pair(
        &mut self,
        adlib_mue: &[u8],
        gm_mue: &[u8],
        looping: bool,
    ) -> Result<(), String> {
        let adlib_mid = lzexe_decompress(adlib_mue).map_err(|e| e.to_string())?;
        let gm_mid = lzexe_decompress(gm_mue).map_err(|e| e.to_string())?;
        let adlib_song = MidiSong::parse_smf(&adlib_mid)?;
        let gm_song = MidiSong::parse_smf(&gm_mid)?;

        self.opl2.reset();
        self.gm_builtin.reset();
        if let Some((_, s)) = &mut self.sf2 {
            s.reset();
        }
        self.adlib_seq = Some(MidiSequencer::new(adlib_song, looping));
        self.gm_seq = Some(MidiSequencer::new(gm_song, looping));
        Ok(())
    }

    pub fn mode(&self) -> SynthMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: SynthMode) {
        if self.mode == mode {
            return;
        }
        let elapsed = match self.mode {
            SynthMode::GmGs => self.gm_seq.as_ref().map(|s| s.elapsed_seconds()).unwrap_or(0.0),
            SynthMode::AdLib => self.adlib_seq.as_ref().map(|s| s.elapsed_seconds()).unwrap_or(0.0),
        };
        self.opl2.all_notes_off();
        self.gm_builtin.all_notes_off();
        if let Some((_, s)) = &mut self.sf2 {
            s.note_off_all(false);
        }
        self.mode = mode;

        match self.mode {
            SynthMode::GmGs => {
                self.gm_builtin.reset();
                if let Some((_, s)) = &mut self.sf2 {
                    s.reset();
                }
                if let Some(seq) = &mut self.gm_seq {
                    let gm_builtin = &mut self.gm_builtin;
                    let sf2 = &mut self.sf2;
                    seq.seek_seconds(elapsed, |ev| {
                        gm_builtin.handle_event(ev);
                        if let Some((_, s)) = sf2 {
                            forward_to_rustysynth(s, ev);
                        }
                    });
                }
            }
            SynthMode::AdLib => {
                self.opl2.reset();
                if let Some(seq) = &mut self.adlib_seq {
                    let opl2 = &mut self.opl2;
                    seq.seek_seconds(elapsed, |ev| opl2.handle_event(ev));
                }
            }
        }
    }

    pub fn play(&mut self) {
        self.playing = true;
    }

    pub fn stop(&mut self) {
        self.playing = false;
        self.opl2.all_notes_off();
        self.gm_builtin.all_notes_off();
        if let Some((_, s)) = &mut self.sf2 {
            s.note_off_all(false);
        }
    }

    pub fn set_volume(&mut self, vol: f32) {
        self.volume = vol.clamp(0.0, 1.5);
    }

    pub fn is_finished(&self) -> bool {
        match self.mode {
            SynthMode::GmGs => self.gm_seq.as_ref().is_none_or(|s| s.is_finished()),
            SynthMode::AdLib => self.adlib_seq.as_ref().is_none_or(|s| s.is_finished()),
        }
    }

    /// Renders stereo interleaved `[L0, R0, L1, R1, ...]` samples into `out`.
    pub fn render_interleaved(&mut self, out: &mut [f32]) {
        let frames = out.len() / 2;
        if frames == 0 {
            return;
        }
        if !self.playing {
            out.fill(0.0);
            return;
        }

        let dt_per_sample = 1.0 / f64::from(self.sample_rate);
        match self.mode {
            SynthMode::AdLib => {
                for frame in 0..frames {
                    if let Some(seq) = &mut self.adlib_seq {
                        let opl2 = &mut self.opl2;
                        seq.advance(dt_per_sample, |ev| opl2.handle_event(ev));
                    }
                    let (l, r) = self.opl2.render_sample();
                    out[frame * 2] = (l * self.volume).clamp(-1.0, 1.0);
                    out[frame * 2 + 1] = (r * self.volume).clamp(-1.0, 1.0);
                }
            }
            SynthMode::GmGs => {
                if let Some((_, sf_synth)) = &mut self.sf2 {
                    if self.sf2_left.len() < frames {
                        self.sf2_left.resize(frames, 0.0);
                        self.sf2_right.resize(frames, 0.0);
                    }
                    // Step MIDI in small 64-sample blocks for tight timing with rustysynth
                    let mut pos = 0usize;
                    while pos < frames {
                        let chunk = (frames - pos).min(64);
                        if let Some(seq) = &mut self.gm_seq {
                            seq.advance(dt_per_sample * (chunk as f64), |ev| {
                                forward_to_rustysynth(sf_synth, ev);
                            });
                        }
                        sf_synth.render(
                            &mut self.sf2_left[pos..pos + chunk],
                            &mut self.sf2_right[pos..pos + chunk],
                        );
                        pos += chunk;
                    }
                    for frame in 0..frames {
                        out[frame * 2] = (self.sf2_left[frame] * self.volume).clamp(-1.0, 1.0);
                        out[frame * 2 + 1] = (self.sf2_right[frame] * self.volume).clamp(-1.0, 1.0);
                    }
                } else {
                    for frame in 0..frames {
                        if let Some(seq) = &mut self.gm_seq {
                            let gm = &mut self.gm_builtin;
                            seq.advance(dt_per_sample, |ev| gm.handle_event(ev));
                        }
                        let (l, r) = self.gm_builtin.render_sample();
                        out[frame * 2] = (l * self.volume).clamp(-1.0, 1.0);
                        out[frame * 2 + 1] = (r * self.volume).clamp(-1.0, 1.0);
                    }
                }
            }
        }
    }
}

fn forward_to_rustysynth(synth: &mut Synthesizer, ev: MidiEventKind) {
    match ev {
        MidiEventKind::NoteOn { ch, note, vel } => {
            synth.process_midi_message(i32::from(ch), 0x90, i32::from(note), i32::from(vel));
        }
        MidiEventKind::NoteOff { ch, note } => {
            synth.process_midi_message(i32::from(ch), 0x80, i32::from(note), 0);
        }
        MidiEventKind::ProgramChange { ch, prog } => {
            synth.process_midi_message(i32::from(ch), 0xC0, i32::from(prog), 0);
        }
        MidiEventKind::ControlChange { ch, cc, val } => {
            synth.process_midi_message(i32::from(ch), 0xB0, i32::from(cc), i32::from(val));
        }
        MidiEventKind::PitchBend { ch, value } => {
            let raw = (value + 8192).clamp(0, 16383);
            let lsb = raw & 0x7F;
            let msb = (raw >> 7) & 0x7F;
            synth.process_midi_message(i32::from(ch), 0xE0, i32::from(lsb), i32::from(msb));
        }
        MidiEventKind::Tempo(_) => {}
    }
}

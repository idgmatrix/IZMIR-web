use std::f32::consts::PI;

use izmir_assets::bnk::{BnkBank, BnkInstrument, OplOperator};

use crate::midi::MidiEventKind;

const OPL_MULT: [f32; 16] = [
    0.5, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 10.0, 12.0, 12.0, 15.0, 15.0,
];

const NUM_VOICES: usize = 18;

#[derive(Clone, Copy, PartialEq, Eq)]
enum EnvStage {
    Off,
    Attack,
    Decay,
    Sustain,
    Release,
}

#[derive(Clone)]
struct OplOpState {
    phase: f32,
    env: f32,
    stage: EnvStage,
    prev1: f32,
    prev2: f32,
}

impl Default for OplOpState {
    fn default() -> Self {
        Self {
            phase: 0.0,
            env: 0.0,
            stage: EnvStage::Off,
            prev1: 0.0,
            prev2: 0.0,
        }
    }
}

#[derive(Clone)]
struct OplVoice {
    active: bool,
    channel: u8,
    note: u8,
    velocity: f32,
    age: u64,
    base_freq: f32,
    patch: usize,
    is_drum: bool,
    noise_amp: f32,
    noise_decay: f32,
    mod_op: OplOpState,
    car_op: OplOpState,
}

impl Default for OplVoice {
    fn default() -> Self {
        Self {
            active: false,
            channel: 0,
            note: 0,
            velocity: 1.0,
            age: 0,
            base_freq: 440.0,
            patch: 0,
            is_drum: false,
            noise_amp: 0.0,
            noise_decay: 0.0,
            mod_op: OplOpState::default(),
            car_op: OplOpState::default(),
        }
    }
}

#[derive(Clone, Copy)]
struct ChannelState {
    program: usize,
    volume: f32,
    pan: f32,
    pitch_bend_semitones: f32,
}

impl Default for ChannelState {
    fn default() -> Self {
        Self {
            program: 0,
            volume: 0.85,
            pan: 0.5,
            pitch_bend_semitones: 0.0,
        }
    }
}

/// Pure-Rust YM3812 OPL2 2-operator FM synthesizer driven by `MIRINAE.BNK`.
pub struct Opl2Synth {
    sample_rate: f32,
    bank: Option<BnkBank>,
    drum_patches: DrumPatchMap,
    channels: [ChannelState; 16],
    voices: Vec<OplVoice>,
    age_counter: u64,
    lfo_phase: f32,
    lfsr: u32,
}

#[derive(Clone, Copy)]
struct DrumPatchMap {
    kick: usize,
    snare: usize,
    closed_hat: usize,
    open_hat: usize,
    tom: usize,
    crash: usize,
    ride: usize,
    perc: usize,
}

impl Default for DrumPatchMap {
    fn default() -> Self {
        Self {
            kick: 0,
            snare: 0,
            closed_hat: 0,
            open_hat: 0,
            tom: 0,
            crash: 0,
            ride: 0,
            perc: 0,
        }
    }
}

impl Opl2Synth {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            bank: None,
            drum_patches: DrumPatchMap::default(),
            channels: [ChannelState::default(); 16],
            voices: vec![OplVoice::default(); NUM_VOICES],
            age_counter: 0,
            lfo_phase: 0.0,
            lfsr: 0x1357_9BDF,
        }
    }

    pub fn load_bank(&mut self, bank: BnkBank) {
        let find = |prefixes: &[&str], fallback: usize| -> usize {
            for p in prefixes {
                if let Some(idx) = bank
                    .instruments
                    .iter()
                    .position(|inst| inst.name.eq_ignore_ascii_case(p))
                {
                    return idx;
                }
            }
            for p in prefixes {
                if let Some(idx) = bank
                    .instruments
                    .iter()
                    .position(|inst| inst.name.to_ascii_uppercase().starts_with(p))
                {
                    return idx;
                }
            }
            fallback.min(bank.instruments.len().saturating_sub(1))
        };

        self.drum_patches = DrumPatchMap {
            kick: find(&["DBKICK00", "BDRUM2M", "BDRUMA"], 0),
            snare: find(&["JSN", "CDRUM-OK"], 0),
            closed_hat: find(&["HIHAT1", "HIHAT3"], 0),
            open_hat: find(&["OPENHAT", "OPENHAT2"], 0),
            tom: find(&["FLORETOM", "BTOM", "BT1"], 0),
            crash: find(&["CYMCRASH", "CYMBAL1"], 0),
            ride: find(&["CYMRIDE", "CYMBAL2"], 0),
            perc: find(&["@TRI", "BTOM2"], 0),
        };
        self.bank = Some(bank);
    }

    pub fn reset(&mut self) {
        self.channels = [ChannelState::default(); 16];
        for v in &mut self.voices {
            *v = OplVoice::default();
        }
    }

    pub fn all_notes_off(&mut self) {
        for v in &mut self.voices {
            if v.active {
                v.mod_op.stage = EnvStage::Release;
                v.car_op.stage = EnvStage::Release;
            }
        }
    }

    pub fn handle_event(&mut self, ev: MidiEventKind) {
        match ev {
            MidiEventKind::ProgramChange { ch, prog } => {
                self.channels[usize::from(ch & 15)].program = usize::from(prog);
            }
            MidiEventKind::ControlChange { ch, cc, val } => {
                let c = &mut self.channels[usize::from(ch & 15)];
                match cc {
                    7 => c.volume = f32::from(val) / 127.0,
                    10 => c.pan = f32::from(val) / 127.0,
                    121 => *c = ChannelState::default(),
                    _ => {}
                }
            }
            MidiEventKind::PitchBend { ch, value } => {
                self.channels[usize::from(ch & 15)].pitch_bend_semitones =
                    (f32::from(value) / 8192.0) * 2.0;
            }
            MidiEventKind::NoteOn { ch, note, vel } => self.note_on(ch & 15, note, vel),
            MidiEventKind::NoteOff { ch, note } => self.note_off(ch & 15, note),
            MidiEventKind::Tempo(_) => {}
        }
    }

    fn note_on(&mut self, ch: u8, note: u8, vel: u8) {
        let Some(bank) = &self.bank else {
            return;
        };
        if bank.instruments.is_empty() {
            return;
        }

        let is_drum = ch == 9;
        let (patch, base_freq, noise_amp, noise_decay) = if is_drum {
            let (p, na, nd) = match note {
                35 | 36 => (self.drum_patches.kick, 0.12, 32.0),
                38..=40 => (self.drum_patches.snare, 0.55, 18.0),
                42 | 44 => (self.drum_patches.closed_hat, 0.45, 36.0),
                46 => (self.drum_patches.open_hat, 0.48, 8.0),
                41 | 43 | 45 | 47 | 48 | 50 => (self.drum_patches.tom, 0.15, 22.0),
                49 | 52 | 55 | 57 => (self.drum_patches.crash, 0.52, 4.5),
                51 | 53 | 59 => (self.drum_patches.ride, 0.35, 9.0),
                _ => (self.drum_patches.perc, 0.25, 20.0),
            };
            let inst = &bank.instruments[p];
            let pitch_note = if inst.voice_num >= 12 {
                f32::from(inst.voice_num)
            } else {
                match note {
                    35 | 36 => 36.0,
                    38..=40 => 48.0,
                    _ => 56.0,
                }
            };
            (p, 440.0 * 2.0f32.powf((pitch_note - 69.0) / 12.0), na, nd)
        } else {
            let p = self.channels[usize::from(ch)]
                .program
                .min(bank.instruments.len() - 1);
            (
                p,
                440.0 * 2.0f32.powf((f32::from(note) - 69.0) / 12.0),
                0.0,
                0.0,
            )
        };

        let slot = self.alloc_voice(ch, note);
        self.age_counter += 1;
        let v = &mut self.voices[slot];
        v.active = true;
        v.channel = ch;
        v.note = note;
        v.velocity = (f32::from(vel) / 127.0).powf(0.7);
        v.age = self.age_counter;
        v.base_freq = base_freq;
        v.patch = patch;
        v.is_drum = is_drum;
        v.noise_amp = noise_amp;
        v.noise_decay = noise_decay;
        v.mod_op = OplOpState {
            phase: 0.0,
            env: 0.0,
            stage: EnvStage::Attack,
            prev1: 0.0,
            prev2: 0.0,
        };
        v.car_op = OplOpState {
            phase: 0.0,
            env: 0.0,
            stage: EnvStage::Attack,
            prev1: 0.0,
            prev2: 0.0,
        };
    }

    fn note_off(&mut self, ch: u8, note: u8) {
        if ch == 9 {
            return;
        }
        for v in &mut self.voices {
            if v.active && v.channel == ch && v.note == note && v.car_op.stage != EnvStage::Release
            {
                v.mod_op.stage = EnvStage::Release;
                v.car_op.stage = EnvStage::Release;
            }
        }
    }

    fn alloc_voice(&self, ch: u8, note: u8) -> usize {
        if let Some(i) = self
            .voices
            .iter()
            .position(|v| v.active && v.channel == ch && v.note == note)
        {
            return i;
        }
        if let Some(i) = self.voices.iter().position(|v| !v.active) {
            return i;
        }
        let mut best_idx = 0;
        let mut best_score = u64::MAX;
        for (i, v) in self.voices.iter().enumerate() {
            let penalty = if v.car_op.stage == EnvStage::Release {
                0
            } else {
                1_000_000_000
            };
            let score = penalty + v.age;
            if score < best_score {
                best_score = score;
                best_idx = i;
            }
        }
        best_idx
    }

    pub fn render_sample(&mut self) -> (f32, f32) {
        let Some(bank) = &self.bank else {
            return (0.0, 0.0);
        };
        let dt = 1.0 / self.sample_rate;
        self.lfo_phase = (self.lfo_phase + dt * 6.1) % 1.0;
        let vib_semitones = (self.lfo_phase * 2.0 * PI).sin() * 0.12;
        let am_depth = 0.5 + 0.5 * (self.lfo_phase * 2.0 * PI * 0.6).sin();

        // LFSR noise step for AdLib percussion
        let bit = ((self.lfsr >> 0) ^ (self.lfsr >> 2) ^ (self.lfsr >> 3) ^ (self.lfsr >> 5)) & 1;
        self.lfsr = (self.lfsr >> 1) | (bit << 31);
        let noise = ((self.lfsr & 0xFFFF) as f32 / 32768.0) - 1.0;

        let mut left = 0.0f32;
        let mut right = 0.0f32;

        for v in &mut self.voices {
            if !v.active {
                continue;
            }
            let inst: &BnkInstrument = &bank.instruments[v.patch];
            let ch_state = self.channels[usize::from(v.channel)];
            let bend = if v.is_drum {
                0.0
            } else {
                ch_state.pitch_bend_semitones
            };

            let mod_env = step_env(&mut v.mod_op, &inst.modulator, dt);
            let car_env = step_env(&mut v.car_op, &inst.carrier, dt);
            if v.car_op.stage == EnvStage::Off && v.noise_amp < 0.002 {
                v.active = false;
                continue;
            }

            let mod_freq = v.base_freq
                * OPL_MULT[usize::from(inst.modulator.multiple & 15)]
                * 2.0f32.powf(
                    (bend + if inst.modulator.vib != 0 { vib_semitones } else { 0.0 }) / 12.0,
                );
            let car_freq = v.base_freq
                * OPL_MULT[usize::from(inst.carrier.multiple & 15)]
                * 2.0f32.powf(
                    (bend + if inst.carrier.vib != 0 { vib_semitones } else { 0.0 }) / 12.0,
                );

            v.mod_op.phase = (v.mod_op.phase + mod_freq * dt) % 1.0;
            v.car_op.phase = (v.car_op.phase + car_freq * dt) % 1.0;

            let fb_amt = if inst.modulator.feedback == 0 {
                0.0
            } else {
                let shift = (inst.modulator.feedback & 7).min(7);
                ((1u32 << shift) as f32 / 256.0) * (v.mod_op.prev1 + v.mod_op.prev2) * 0.5
            };
            let mod_raw = opl_wave(inst.mod_wave, v.mod_op.phase + fb_amt);
            v.mod_op.prev2 = v.mod_op.prev1;
            v.mod_op.prev1 = mod_raw;

            let mod_tl = op_level(inst.modulator.total_level);
            let mod_am = if inst.modulator.am != 0 {
                1.0 - 0.25 * am_depth
            } else {
                1.0
            };
            let mod_out = mod_raw * mod_env * mod_tl * mod_am;

            let car_tl = op_level(inst.carrier.total_level);
            let car_am = if inst.carrier.am != 0 {
                1.0 - 0.25 * am_depth
            } else {
                1.0
            };

            let synth = if inst.modulator.fm_type == 0 {
                // FM synthesis: modulator shifts carrier phase
                let car_wave = opl_wave(inst.car_wave, v.car_op.phase + mod_out * 1.4);
                car_wave * car_env * car_tl * car_am
            } else {
                // Additive synthesis
                let car_wave = opl_wave(inst.car_wave, v.car_op.phase);
                (car_wave * car_env * car_tl * car_am + mod_out) * 0.6
            };

            let drum_noise = if v.is_drum && v.noise_amp > 0.001 {
                v.noise_amp *= (-v.noise_decay * dt).exp();
                noise * v.noise_amp
            } else {
                0.0
            };

            let voice_gain = v.velocity * ch_state.volume * 0.16;
            let mono = (synth + drum_noise) * voice_gain;
            let pan_l = ((1.0 - ch_state.pan) * PI * 0.5).sin();
            let pan_r = (ch_state.pan * PI * 0.5).sin();
            left += mono * pan_l;
            right += mono * pan_r;
        }

        ((left * 1.4).tanh(), (right * 1.4).tanh())
    }
}

fn opl_wave(wave_sel: u8, phase: f32) -> f32 {
    let p = phase.rem_euclid(1.0);
    let s = (p * 2.0 * PI).sin();
    match wave_sel & 3 {
        0 => s,
        1 => s.max(0.0),
        2 => s.abs(),
        _ => {
            if p < 0.25 || (0.5..0.75).contains(&p) {
                s.abs()
            } else {
                0.0
            }
        }
    }
}

fn op_level(tl: u8) -> f32 {
    let db = -0.75 * f32::from(tl.min(63));
    10.0f32.powf(db / 20.0)
}

fn step_env(state: &mut OplOpState, op: &OplOperator, dt: f32) -> f32 {
    let rate_to_sec = |rate: u8, min_s: f32, max_s: f32| -> f32 {
        let r = f32::from(rate.min(15));
        if r <= 0.0 {
            return 100.0;
        }
        max_s * (min_s / max_s).powf(r / 15.0)
    };
    let sustain_lvl = (1.0 - f32::from(op.sustain.min(15)) / 16.0).max(0.03);

    match state.stage {
        EnvStage::Off => 0.0,
        EnvStage::Attack => {
            let atk_s = rate_to_sec(op.attack, 0.002, 1.5);
            state.env += dt / atk_s;
            if state.env >= 1.0 {
                state.env = 1.0;
                state.stage = EnvStage::Decay;
            }
            state.env
        }
        EnvStage::Decay => {
            let dec_s = rate_to_sec(op.decay, 0.015, 2.5);
            state.env -= (1.0 - sustain_lvl) * (dt / dec_s);
            if state.env <= sustain_lvl {
                state.env = sustain_lvl;
                state.stage = if op.eg != 0 {
                    EnvStage::Sustain
                } else {
                    EnvStage::Release
                };
            }
            state.env
        }
        EnvStage::Sustain => sustain_lvl,
        EnvStage::Release => {
            let rel_s = rate_to_sec(op.release.max(2), 0.02, 2.2);
            state.env -= dt / rel_s;
            if state.env <= 0.001 {
                state.env = 0.0;
                state.stage = EnvStage::Off;
            }
            state.env
        }
    }
}

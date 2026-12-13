use std::f32::consts::PI;

use crate::midi::MidiEventKind;

const MAX_VOICES: usize = 48;

#[derive(Clone, Copy)]
struct PatchSpec {
    wave: WaveKind,
    detune_cents: f32,
    attack_s: f32,
    decay_s: f32,
    sustain: f32,
    release_s: f32,
    cutoff_mult: f32,
    drive: f32,
    gain: f32,
}

#[derive(Clone, Copy)]
enum WaveKind {
    Piano,
    Organ,
    Pluck,
    Guitar,
    Bass,
    Strings,
    Brass,
    Lead,
}

fn patch_for_program(prog: u8) -> PatchSpec {
    match prog {
        0..=7 => PatchSpec {
            wave: WaveKind::Piano,
            detune_cents: 4.0,
            attack_s: 0.004,
            decay_s: 0.45,
            sustain: 0.35,
            release_s: 0.25,
            cutoff_mult: 6.0,
            drive: 1.0,
            gain: 0.9,
        },
        8..=15 => PatchSpec {
            wave: WaveKind::Pluck,
            detune_cents: 3.0,
            attack_s: 0.003,
            decay_s: 0.35,
            sustain: 0.15,
            release_s: 0.20,
            cutoff_mult: 8.0,
            drive: 1.0,
            gain: 0.85,
        },
        16..=23 => PatchSpec {
            wave: WaveKind::Organ,
            detune_cents: 6.0,
            attack_s: 0.012,
            decay_s: 0.15,
            sustain: 0.88,
            release_s: 0.14,
            cutoff_mult: 5.5,
            drive: 1.1,
            gain: 0.78,
        },
        24..=28 => PatchSpec {
            wave: WaveKind::Pluck,
            detune_cents: 5.0,
            attack_s: 0.004,
            decay_s: 0.55,
            sustain: 0.22,
            release_s: 0.22,
            cutoff_mult: 6.5,
            drive: 1.0,
            gain: 0.88,
        },
        29..=31 => PatchSpec {
            wave: WaveKind::Guitar,
            detune_cents: 9.0,
            attack_s: 0.006,
            decay_s: 0.35,
            sustain: 0.72,
            release_s: 0.18,
            cutoff_mult: 7.5,
            drive: 2.8,
            gain: 0.75,
        },
        32..=39 => PatchSpec {
            wave: WaveKind::Bass,
            detune_cents: 4.0,
            attack_s: 0.004,
            decay_s: 0.28,
            sustain: 0.60,
            release_s: 0.14,
            cutoff_mult: 4.5,
            drive: 1.4,
            gain: 1.05,
        },
        40..=55 | 88..=95 => PatchSpec {
            wave: WaveKind::Strings,
            detune_cents: 12.0,
            attack_s: 0.055,
            decay_s: 0.30,
            sustain: 0.85,
            release_s: 0.35,
            cutoff_mult: 5.0,
            drive: 1.0,
            gain: 0.72,
        },
        56..=79 => PatchSpec {
            wave: WaveKind::Brass,
            detune_cents: 7.0,
            attack_s: 0.020,
            decay_s: 0.22,
            sustain: 0.78,
            release_s: 0.16,
            cutoff_mult: 6.5,
            drive: 1.25,
            gain: 0.82,
        },
        _ => PatchSpec {
            wave: WaveKind::Lead,
            detune_cents: 8.0,
            attack_s: 0.008,
            decay_s: 0.25,
            sustain: 0.78,
            release_s: 0.18,
            cutoff_mult: 8.0,
            drive: 1.35,
            gain: 0.82,
        },
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Off,
    Attack,
    Decay,
    Sustain,
    Release,
}

#[derive(Clone)]
struct Voice {
    active: bool,
    channel: u8,
    note: u8,
    velocity: f32,
    age: u64,
    phase1: f32,
    phase2: f32,
    lp_state: f32,
    env: f32,
    stage: Stage,
    sustained: bool,
    spec: PatchSpec,
    is_drum: bool,
    drum_timer: f32,
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            active: false,
            channel: 0,
            note: 0,
            velocity: 1.0,
            age: 0,
            phase1: 0.0,
            phase2: 0.0,
            lp_state: 0.0,
            env: 0.0,
            stage: Stage::Off,
            sustained: false,
            spec: patch_for_program(0),
            is_drum: false,
            drum_timer: 0.0,
        }
    }
}

#[derive(Clone, Copy)]
struct ChannelState {
    program: u8,
    volume: f32,
    expression: f32,
    pan: f32,
    vibrato: f32,
    reverb: f32,
    sustain_pedal: bool,
    pitch_bend_semitones: f32,
}

impl Default for ChannelState {
    fn default() -> Self {
        Self {
            program: 0,
            volume: 0.85,
            expression: 1.0,
            pan: 0.5,
            vibrato: 0.0,
            reverb: 0.28,
            sustain_pedal: false,
            pitch_bend_semitones: 0.0,
        }
    }
}

/// Built-in stereo GM/GS synthesizer with hall reverb (`GS-HALL1` ambience).
pub struct GmSynth {
    sample_rate: f32,
    channels: [ChannelState; 16],
    voices: Vec<Voice>,
    age_counter: u64,
    lfo_phase: f32,
    lfsr: u32,
    reverb: StereoHallReverb,
}

impl GmSynth {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            channels: [ChannelState::default(); 16],
            voices: vec![Voice::default(); MAX_VOICES],
            age_counter: 0,
            lfo_phase: 0.0,
            lfsr: 0xACE1_BEEF,
            reverb: StereoHallReverb::new(sample_rate),
        }
    }

    pub fn reset(&mut self) {
        self.channels = [ChannelState::default(); 16];
        for v in &mut self.voices {
            *v = Voice::default();
        }
        self.reverb.clear();
    }

    pub fn all_notes_off(&mut self) {
        for v in &mut self.voices {
            if v.active {
                v.sustained = false;
                v.stage = Stage::Release;
            }
        }
    }

    pub fn handle_event(&mut self, ev: MidiEventKind) {
        match ev {
            MidiEventKind::ProgramChange { ch, prog } => {
                self.channels[usize::from(ch & 15)].program = prog;
            }
            MidiEventKind::ControlChange { ch, cc, val } => {
                let ci = usize::from(ch & 15);
                match cc {
                    1 => self.channels[ci].vibrato = f32::from(val) / 127.0,
                    7 => self.channels[ci].volume = f32::from(val) / 127.0,
                    10 => self.channels[ci].pan = f32::from(val) / 127.0,
                    11 => self.channels[ci].expression = f32::from(val) / 127.0,
                    64 => {
                        let down = val >= 64;
                        self.channels[ci].sustain_pedal = down;
                        if !down {
                            for v in &mut self.voices {
                                if v.active && v.channel == (ch & 15) && v.sustained {
                                    v.sustained = false;
                                    v.stage = Stage::Release;
                                }
                            }
                        }
                    }
                    91 => self.channels[ci].reverb = (f32::from(val) / 127.0).max(0.18),
                    121 => self.channels[ci] = ChannelState::default(),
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
        let slot = self.alloc_voice(ch, note);
        self.age_counter += 1;
        let prog = self.channels[usize::from(ch)].program;
        let v = &mut self.voices[slot];
        v.active = true;
        v.channel = ch;
        v.note = note;
        v.velocity = (f32::from(vel) / 127.0).powf(0.75);
        v.age = self.age_counter;
        v.phase1 = 0.0;
        v.phase2 = 0.25;
        v.lp_state = 0.0;
        v.env = 0.0;
        v.stage = Stage::Attack;
        v.sustained = false;
        v.spec = patch_for_program(prog);
        v.is_drum = ch == 9;
        v.drum_timer = 0.0;
    }

    fn note_off(&mut self, ch: u8, note: u8) {
        if ch == 9 {
            return;
        }
        let sustain = self.channels[usize::from(ch)].sustain_pedal;
        for v in &mut self.voices {
            if v.active && v.channel == ch && v.note == note && v.stage != Stage::Release {
                if sustain {
                    v.sustained = true;
                } else {
                    v.stage = Stage::Release;
                }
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
            let penalty = if v.stage == Stage::Release {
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
        let dt = 1.0 / self.sample_rate;
        self.lfo_phase = (self.lfo_phase + dt * 5.6) % 1.0;
        let lfo = (self.lfo_phase * 2.0 * PI).sin();

        let bit = ((self.lfsr >> 0) ^ (self.lfsr >> 2) ^ (self.lfsr >> 3) ^ (self.lfsr >> 5)) & 1;
        self.lfsr = (self.lfsr >> 1) | (bit << 31);
        let noise = ((self.lfsr & 0xFFFF) as f32 / 32768.0) - 1.0;

        let mut dry_l = 0.0f32;
        let mut dry_r = 0.0f32;
        let mut wet_send = 0.0f32;

        for v in &mut self.voices {
            if !v.active {
                continue;
            }
            let ch = self.channels[usize::from(v.channel)];
            let gain = v.velocity * ch.volume * ch.expression * 0.13;

            let sample = if v.is_drum {
                render_drum(v, dt, noise)
            } else {
                render_melodic(v, &ch, lfo, dt)
            };

            if !v.active {
                continue;
            }

            let mono = sample * gain * v.spec.gain;
            let pan_l = ((1.0 - ch.pan) * PI * 0.5).sin();
            let pan_r = (ch.pan * PI * 0.5).sin();
            dry_l += mono * pan_l;
            dry_r += mono * pan_r;
            wet_send += mono * ch.reverb;
        }

        let (rev_l, rev_r) = self.reverb.process(wet_send);
        let out_l = ((dry_l + rev_l * 0.38) * 1.3).tanh();
        let out_r = ((dry_r + rev_r * 0.38) * 1.3).tanh();
        (out_l, out_r)
    }
}

fn render_melodic(v: &mut Voice, ch: &ChannelState, lfo: f32, dt: f32) -> f32 {
    match v.stage {
        Stage::Off => {
            v.active = false;
            return 0.0;
        }
        Stage::Attack => {
            v.env += dt / v.spec.attack_s.max(0.001);
            if v.env >= 1.0 {
                v.env = 1.0;
                v.stage = Stage::Decay;
            }
        }
        Stage::Decay => {
            v.env -= (1.0 - v.spec.sustain) * (dt / v.spec.decay_s.max(0.01));
            if v.env <= v.spec.sustain {
                v.env = v.spec.sustain;
                v.stage = Stage::Sustain;
            }
        }
        Stage::Sustain => {
            v.env = v.spec.sustain;
        }
        Stage::Release => {
            v.env -= dt / v.spec.release_s.max(0.01);
            if v.env <= 0.001 {
                v.env = 0.0;
                v.stage = Stage::Off;
                v.active = false;
                return 0.0;
            }
        }
    }

    let vib = lfo * ch.vibrato * 0.35;
    let base_semi = f32::from(v.note) + ch.pitch_bend_semitones + vib;
    let f1 = 440.0 * 2.0f32.powf((base_semi - 69.0) / 12.0);
    let f2 = f1 * 2.0f32.powf(v.spec.detune_cents / 1200.0);

    v.phase1 = (v.phase1 + f1 * dt) % 1.0;
    v.phase2 = (v.phase2 + f2 * dt) % 1.0;

    let raw = match v.spec.wave {
        WaveKind::Piano => {
            let s1 = (v.phase1 * 2.0 * PI).sin();
            let s2 = ((v.phase1 * 4.0 * PI).sin() * 0.4) + (saw(v.phase2) * 0.35);
            (s1 * 0.65 + s2 * 0.45) * (0.4 + 0.6 * v.env)
        }
        WaveKind::Organ => {
            let h1 = (v.phase1 * 2.0 * PI).sin();
            let h2 = (v.phase1 * 4.0 * PI).sin() * 0.55;
            let h3 = (v.phase2 * 6.0 * PI).sin() * 0.35;
            (h1 + h2 + h3) * 0.55
        }
        WaveKind::Pluck => {
            let tri = 1.0 - 4.0 * (v.phase1 - 0.5).abs();
            tri * 0.6 + saw(v.phase2) * 0.5
        }
        WaveKind::Guitar => {
            let mix = saw(v.phase1) * 0.6 + pulse(v.phase2, 0.35) * 0.5;
            (mix * v.spec.drive).tanh()
        }
        WaveKind::Bass => {
            let sub = (v.phase1 * 2.0 * PI).sin() * 0.65;
            let harm = saw(v.phase2) * 0.55;
            (sub + harm * v.spec.drive * 0.7).tanh()
        }
        WaveKind::Strings => (saw(v.phase1) + saw(v.phase2)) * 0.5,
        WaveKind::Brass => {
            let s = saw(v.phase1) * 0.65 + pulse(v.phase2, 0.45) * 0.45;
            (s * v.spec.drive).tanh()
        }
        WaveKind::Lead => saw(v.phase1) * 0.55 + pulse(v.phase2, 0.25) * 0.55,
    };

    let cutoff = (f1 * v.spec.cutoff_mult * (0.35 + 0.65 * v.env)).clamp(150.0, 14_000.0);
    let alpha = (2.0 * PI * cutoff * dt) / (1.0 + 2.0 * PI * cutoff * dt);
    v.lp_state += alpha * (raw - v.lp_state);
    v.lp_state * v.env
}

fn render_drum(v: &mut Voice, dt: f32, noise: f32) -> f32 {
    v.drum_timer += dt;
    let t = v.drum_timer;

    match v.note {
        // Kick
        35 | 36 => {
            if t > 0.28 {
                v.active = false;
                return 0.0;
            }
            let freq = 52.0 + 135.0 * (-t * 36.0).exp();
            v.phase1 = (v.phase1 + freq * dt) % 1.0;
            (v.phase1 * 2.0 * PI).sin() * (-t * 14.0).exp() * 1.8
        }
        // Snare / Clap
        38..=40 => {
            if t > 0.24 {
                v.active = false;
                return 0.0;
            }
            v.phase1 = (v.phase1 + 190.0 * dt) % 1.0;
            let body = (v.phase1 * 2.0 * PI).sin() * (-t * 28.0).exp() * 0.75;
            let snap = noise * (-t * 19.0).exp() * 1.1;
            body + snap
        }
        // Closed / Pedal Hi-Hat
        42 | 44 => {
            if t > 0.08 {
                v.active = false;
                return 0.0;
            }
            noise * (-t * 58.0).exp() * 0.85
        }
        // Open Hi-Hat
        46 => {
            if t > 0.35 {
                v.active = false;
                return 0.0;
            }
            noise * (-t * 10.5).exp() * 0.85
        }
        // Toms & Congas
        41 | 43 | 45 | 47 | 48 | 50 | 62 | 63 | 64 => {
            if t > 0.32 {
                v.active = false;
                return 0.0;
            }
            let base = 75.0 + f32::from(v.note.saturating_sub(40)) * 8.5;
            let freq = base + 55.0 * (-t * 25.0).exp();
            v.phase1 = (v.phase1 + freq * dt) % 1.0;
            (v.phase1 * 2.0 * PI).sin() * (-t * 12.0).exp() * 1.35
        }
        // Crash / Ride / Tambourine
        49 | 51 | 52 | 53 | 54 | 55 | 57 | 59 => {
            if t > 0.85 {
                v.active = false;
                return 0.0;
            }
            v.phase1 = (v.phase1 + 830.0 * dt) % 1.0;
            let metal = pulse(v.phase1, 0.3) * 0.25 + noise * 0.9;
            metal * (-t * 4.2).exp() * 0.9
        }
        // Guiro / Cabasa / Whistle / Woodblock
        _ => {
            if t > 0.16 {
                v.active = false;
                return 0.0;
            }
            let freq = 620.0 + f32::from(v.note % 12) * 55.0;
            v.phase1 = (v.phase1 + freq * dt) % 1.0;
            ((v.phase1 * 2.0 * PI).sin() * 0.6 + noise * 0.4) * (-t * 22.0).exp()
        }
    }
}

#[inline]
fn saw(p: f32) -> f32 {
    2.0 * p - 1.0
}

#[inline]
fn pulse(p: f32, width: f32) -> f32 {
    if p < width {
        1.0
    } else {
        -1.0
    }
}

struct Comb {
    buf: Vec<f32>,
    idx: usize,
    lp: f32,
}

impl Comb {
    fn new(len: usize) -> Self {
        Self {
            buf: vec![0.0; len.max(8)],
            idx: 0,
            lp: 0.0,
        }
    }

    fn process(&mut self, input: f32) -> f32 {
        let out = self.buf[self.idx];
        self.lp = out * 0.72 + self.lp * 0.28;
        self.buf[self.idx] = input + self.lp * 0.80;
        self.idx = (self.idx + 1) % self.buf.len();
        out
    }

    fn clear(&mut self) {
        self.buf.fill(0.0);
        self.lp = 0.0;
    }
}

struct Allpass {
    buf: Vec<f32>,
    idx: usize,
}

impl Allpass {
    fn new(len: usize) -> Self {
        Self {
            buf: vec![0.0; len.max(8)],
            idx: 0,
        }
    }

    fn process(&mut self, input: f32) -> f32 {
        let b = self.buf[self.idx];
        let out = -input + b;
        self.buf[self.idx] = input + b * 0.5;
        self.idx = (self.idx + 1) % self.buf.len();
        out
    }

    fn clear(&mut self) {
        self.buf.fill(0.0);
    }
}

struct StereoHallReverb {
    combs_l: [Comb; 4],
    combs_r: [Comb; 4],
    ap_l: [Allpass; 2],
    ap_r: [Allpass; 2],
}

impl StereoHallReverb {
    fn new(sample_rate: f32) -> Self {
        let scale = sample_rate / 44_100.0;
        let len = |n: usize| -> usize { ((n as f32) * scale).round() as usize };
        Self {
            combs_l: [
                Comb::new(len(1116)),
                Comb::new(len(1188)),
                Comb::new(len(1277)),
                Comb::new(len(1356)),
            ],
            combs_r: [
                Comb::new(len(1139)),
                Comb::new(len(1211)),
                Comb::new(len(1300)),
                Comb::new(len(1379)),
            ],
            ap_l: [Allpass::new(len(556)), Allpass::new(len(441))],
            ap_r: [Allpass::new(len(579)), Allpass::new(len(464))],
        }
    }

    fn clear(&mut self) {
        for c in &mut self.combs_l {
            c.clear();
        }
        for c in &mut self.combs_r {
            c.clear();
        }
        for a in &mut self.ap_l {
            a.clear();
        }
        for a in &mut self.ap_r {
            a.clear();
        }
    }

    fn process(&mut self, mono_in: f32) -> (f32, f32) {
        let mut l = 0.0f32;
        let mut r = 0.0f32;
        for c in &mut self.combs_l {
            l += c.process(mono_in * 0.25);
        }
        for c in &mut self.combs_r {
            r += c.process(mono_in * 0.25);
        }
        for a in &mut self.ap_l {
            l = a.process(l);
        }
        for a in &mut self.ap_r {
            r = a.process(r);
        }
        (l * 0.35, r * 0.35)
    }
}

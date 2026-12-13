/// Parsed MIDI event with absolute tick timestamp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiEventKind {
    NoteOn { ch: u8, note: u8, vel: u8 },
    NoteOff { ch: u8, note: u8 },
    ProgramChange { ch: u8, prog: u8 },
    ControlChange { ch: u8, cc: u8, val: u8 },
    PitchBend { ch: u8, value: i16 }, // -8192..=8191
    Tempo(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiEvent {
    pub tick: u64,
    pub order: u32,
    pub kind: MidiEventKind,
}

#[derive(Debug, Clone)]
pub struct MidiSong {
    pub ppqn: u16,
    pub total_ticks: u64,
    pub events: Vec<MidiEvent>,
}

impl MidiSong {
    pub fn parse_smf(data: &[u8]) -> Result<Self, String> {
        if data.len() < 14 || &data[0..4] != b"MThd" {
            return Err("invalid SMF MThd header".into());
        }
        let hdr_len = u32::from_be_bytes([data[4], data[5], data[6], data[7]]) as usize;
        if hdr_len < 6 {
            return Err("invalid MThd header length".into());
        }
        let track_count = u16::from_be_bytes([data[10], data[11]]);
        let ppqn = u16::from_be_bytes([data[12], data[13]]).max(1);

        let mut pos = 8 + hdr_len;
        let mut events = Vec::new();
        let mut total_ticks = 0u64;
        let mut order_seq = 0u32;

        for _ in 0..track_count {
            if data.get(pos..pos + 4) != Some(b"MTrk") {
                return Err(format!("missing MTrk at offset 0x{pos:x}"));
            }
            let len_bytes = data
                .get(pos + 4..pos + 8)
                .ok_or_else(|| "truncated MTrk length".to_string())?;
            let trk_len =
                u32::from_be_bytes([len_bytes[0], len_bytes[1], len_bytes[2], len_bytes[3]])
                    as usize;
            let trk_start = pos + 8;
            let trk_end = trk_start + trk_len;
            let trk = data
                .get(trk_start..trk_end)
                .ok_or_else(|| "truncated MTrk payload".to_string())?;
            pos = trk_end;

            let mut i = 0usize;
            let mut tick = 0u64;
            let mut running = 0u8;

            while i < trk.len() {
                let delta = read_vlq(trk, &mut i)?;
                tick += delta as u64;

                let first = *trk.get(i).ok_or_else(|| "unexpected EOF in MIDI".to_string())?;
                let status = if first & 0x80 != 0 {
                    i += 1;
                    if first < 0xF0 {
                        running = first;
                    }
                    first
                } else {
                    if running == 0 {
                        return Err("MIDI running status unset".into());
                    }
                    running
                };

                if status == 0xFF {
                    let meta = *trk.get(i).ok_or_else(|| "EOF in meta type".to_string())?;
                    i += 1;
                    let len = read_vlq(trk, &mut i)?;
                    let payload = trk
                        .get(i..i + len)
                        .ok_or_else(|| "EOF in meta payload".to_string())?;
                    i += len;
                    if meta == 0x51 && payload.len() == 3 {
                        let us = (u32::from(payload[0]) << 16)
                            | (u32::from(payload[1]) << 8)
                            | u32::from(payload[2]);
                        events.push(MidiEvent {
                            tick,
                            order: order_seq,
                            kind: MidiEventKind::Tempo(us.max(1000)),
                        });
                        order_seq += 1;
                    }
                } else if status == 0xF0 || status == 0xF7 {
                    let len = read_vlq(trk, &mut i)?;
                    if i + len > trk.len() {
                        return Err("EOF in SysEx".into());
                    }
                    i += len;
                } else {
                    let ch = status & 0x0F;
                    let kind = match status & 0xF0 {
                        0x80 => {
                            let d = trk.get(i..i + 2).ok_or_else(|| "EOF in NoteOff".to_string())?;
                            i += 2;
                            MidiEventKind::NoteOff {
                                ch,
                                note: d[0] & 0x7F,
                            }
                        }
                        0x90 => {
                            let d = trk.get(i..i + 2).ok_or_else(|| "EOF in NoteOn".to_string())?;
                            i += 2;
                            let note = d[0] & 0x7F;
                            let vel = d[1] & 0x7F;
                            if vel == 0 {
                                MidiEventKind::NoteOff { ch, note }
                            } else {
                                MidiEventKind::NoteOn { ch, note, vel }
                            }
                        }
                        0xA0 => {
                            i += 2;
                            continue;
                        }
                        0xB0 => {
                            let d = trk.get(i..i + 2).ok_or_else(|| "EOF in CC".to_string())?;
                            i += 2;
                            MidiEventKind::ControlChange {
                                ch,
                                cc: d[0] & 0x7F,
                                val: d[1] & 0x7F,
                            }
                        }
                        0xC0 => {
                            let d = *trk.get(i).ok_or_else(|| "EOF in Prog".to_string())?;
                            i += 1;
                            MidiEventKind::ProgramChange { ch, prog: d & 0x7F }
                        }
                        0xD0 => {
                            i += 1;
                            continue;
                        }
                        0xE0 => {
                            let d = trk.get(i..i + 2).ok_or_else(|| "EOF in Pitch".to_string())?;
                            i += 2;
                            let raw = (i16::from(d[1] & 0x7F) << 7) | i16::from(d[0] & 0x7F);
                            MidiEventKind::PitchBend {
                                ch,
                                value: raw - 8192,
                            }
                        }
                        _ => return Err(format!("unknown MIDI status 0x{status:02x}")),
                    };
                    events.push(MidiEvent {
                        tick,
                        order: order_seq,
                        kind,
                    });
                    order_seq += 1;
                }
            }
            if tick > total_ticks {
                total_ticks = tick;
            }
        }

        events.sort_by_key(|e| (e.tick, e.order));
        Ok(Self {
            ppqn,
            total_ticks,
            events,
        })
    }
}

fn read_vlq(data: &[u8], pos: &mut usize) -> Result<usize, String> {
    let mut val = 0usize;
    for _ in 0..4 {
        let b = *data.get(*pos).ok_or_else(|| "EOF in VLQ".to_string())?;
        *pos += 1;
        val = (val << 7) | usize::from(b & 0x7F);
        if b & 0x80 == 0 {
            return Ok(val);
        }
    }
    Err("MIDI VLQ > 4 bytes".into())
}

/// Real-time sample-accurate SMF sequencer.
pub struct MidiSequencer {
    song: MidiSong,
    cursor: usize,
    tick_acc: f64,
    tempo_us: u32,
    looping: bool,
    finished: bool,
    elapsed_seconds: f64,
}

impl MidiSequencer {
    pub fn new(song: MidiSong, looping: bool) -> Self {
        Self {
            song,
            cursor: 0,
            tick_acc: 0.0,
            tempo_us: 500_000,
            looping,
            finished: false,
            elapsed_seconds: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.cursor = 0;
        self.tick_acc = 0.0;
        self.tempo_us = 500_000;
        self.finished = false;
        self.elapsed_seconds = 0.0;
    }

    pub fn is_finished(&self) -> bool {
        self.finished
    }

    pub fn elapsed_seconds(&self) -> f64 {
        self.elapsed_seconds
    }

    /// Fast-forwards from start to `target_sec` (used when switching synths live).
    pub fn seek_seconds(&mut self, target_sec: f64, mut on_event: impl FnMut(MidiEventKind)) {
        self.reset();
        let step = 0.02;
        while self.elapsed_seconds + step < target_sec && !self.finished {
            self.advance(step, &mut on_event);
        }
    }

    pub fn advance(&mut self, dt_sec: f64, mut on_event: impl FnMut(MidiEventKind)) {
        if self.finished || self.song.events.is_empty() {
            return;
        }
        self.elapsed_seconds += dt_sec;
        let ticks_per_sec = (f64::from(self.song.ppqn) * 1_000_000.0) / f64::from(self.tempo_us);
        self.tick_acc += dt_sec * ticks_per_sec;

        loop {
            if self.cursor >= self.song.events.len() {
                if self.looping {
                    let overflow = (self.tick_acc - (self.song.total_ticks as f64)).max(0.0);
                    self.cursor = 0;
                    self.tick_acc = overflow;
                    self.tempo_us = 500_000;
                    if self.song.total_ticks == 0 {
                        break;
                    }
                } else {
                    self.finished = true;
                    break;
                }
            }

            let ev = self.song.events[self.cursor];
            if (ev.tick as f64) > self.tick_acc {
                break;
            }
            self.cursor += 1;
            if let MidiEventKind::Tempo(us) = ev.kind {
                self.tempo_us = us;
            }
            on_event(ev.kind);
        }
    }
}

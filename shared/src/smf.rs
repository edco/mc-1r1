//! `#![no_std]` Standard MIDI File (`.mid` Type 0/1) parser and exporter.
//!
//! Vendor oracle: `SongHdrParseSvc` (`0x6004_5450`) — validates `"MThd"`, rejects SMPTE
//! `division >= 0x8000`, defaults to 120 BPM (`500_000` µs/quarter).

use crate::sequencer::{Clip, NoteSlot, StepScale, MAX_STEPS};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SmfError {
    Truncated,
    BadHeader,
    UnsupportedFormat(u16),
    SmpteUnsupported,
    BadVlq,
    BufferTooSmall,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SmfHeader {
    pub format: u16,
    pub num_tracks: u16,
    pub division: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SmfEventKind {
    NoteOn { ch: u8, note: u8, vel: u8 },
    NoteOff { ch: u8, note: u8, vel: u8 },
    ControlChange { ch: u8, cc: u8, val: u8 },
    SetTempo { us_per_quarter: u32 },
    EndOfTrack,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SmfEvent {
    pub abs_tick: u32,
    pub kind: SmfEventKind,
}

#[inline]
fn be_u16(b: &[u8], o: usize) -> u16 {
    u16::from_be_bytes([b[o], b[o + 1]])
}

#[inline]
fn be_u32(b: &[u8], o: usize) -> u32 {
    u32::from_be_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

pub fn parse_smf_header(buf: &[u8]) -> Result<(SmfHeader, usize), SmfError> {
    if buf.len() < 14 {
        return Err(SmfError::Truncated);
    }
    if &buf[0..4] != b"MThd" {
        return Err(SmfError::BadHeader);
    }
    let hdr_len = be_u32(buf, 4) as usize;
    if hdr_len < 6 || buf.len() < 8 + hdr_len {
        return Err(SmfError::BadHeader);
    }
    let format = be_u16(buf, 8);
    if format > 1 {
        return Err(SmfError::UnsupportedFormat(format));
    }
    let num_tracks = be_u16(buf, 10);
    let division = be_u16(buf, 12);
    if division == 0 || (division & 0x8000) != 0 {
        return Err(SmfError::SmpteUnsupported);
    }
    Ok((
        SmfHeader {
            format,
            num_tracks,
            division,
        },
        8 + hdr_len,
    ))
}

fn read_vlq(buf: &[u8], pos: &mut usize) -> Result<u32, SmfError> {
    let mut val = 0u32;
    for _ in 0..4 {
        if *pos >= buf.len() {
            return Err(SmfError::Truncated);
        }
        let b = buf[*pos];
        *pos += 1;
        val = (val << 7) | ((b & 0x7F) as u32);
        if (b & 0x80) == 0 {
            return Ok(val);
        }
    }
    Err(SmfError::BadVlq)
}

pub struct SmfTrackIter<'a> {
    data: &'a [u8],
    pos: usize,
    abs_tick: u32,
    running_status: u8,
    done: bool,
}

impl<'a> SmfTrackIter<'a> {
    pub fn new(track_payload: &'a [u8]) -> Self {
        Self {
            data: track_payload,
            pos: 0,
            abs_tick: 0,
            running_status: 0,
            done: false,
        }
    }
}

impl<'a> Iterator for SmfTrackIter<'a> {
    type Item = Result<SmfEvent, SmfError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done || self.pos >= self.data.len() {
            return None;
        }
        let delta = match read_vlq(self.data, &mut self.pos) {
            Ok(d) => d,
            Err(e) => {
                self.done = true;
                return Some(Err(e));
            }
        };
        self.abs_tick = self.abs_tick.saturating_add(delta);
        if self.pos >= self.data.len() {
            self.done = true;
            return Some(Err(SmfError::Truncated));
        }
        let mut status = self.data[self.pos];
        if (status & 0x80) != 0 {
            self.pos += 1;
            if status < 0xF0 {
                self.running_status = status;
            } else {
                self.running_status = 0;
            }
        } else {
            if self.running_status == 0 {
                self.done = true;
                return Some(Err(SmfError::BadHeader));
            }
            status = self.running_status;
        }

        if status == 0xFF {
            if self.pos >= self.data.len() {
                self.done = true;
                return Some(Err(SmfError::Truncated));
            }
            let meta_type = self.data[self.pos];
            self.pos += 1;
            let mlen = match read_vlq(self.data, &mut self.pos) {
                Ok(l) => l as usize,
                Err(e) => {
                    self.done = true;
                    return Some(Err(e));
                }
            };
            if self.pos + mlen > self.data.len() {
                self.done = true;
                return Some(Err(SmfError::Truncated));
            }
            let payload = &self.data[self.pos..self.pos + mlen];
            self.pos += mlen;
            let kind = match meta_type {
                0x2F => {
                    self.done = true;
                    SmfEventKind::EndOfTrack
                }
                0x51 if mlen == 3 => {
                    let us = ((payload[0] as u32) << 16)
                        | ((payload[1] as u32) << 8)
                        | (payload[2] as u32);
                    SmfEventKind::SetTempo { us_per_quarter: us }
                }
                _ => SmfEventKind::Other,
            };
            return Some(Ok(SmfEvent {
                abs_tick: self.abs_tick,
                kind,
            }));
        }

        if status == 0xF0 || status == 0xF7 {
            let slen = match read_vlq(self.data, &mut self.pos) {
                Ok(l) => l as usize,
                Err(e) => {
                    self.done = true;
                    return Some(Err(e));
                }
            };
            if self.pos + slen > self.data.len() {
                self.done = true;
                return Some(Err(SmfError::Truncated));
            }
            self.pos += slen;
            return Some(Ok(SmfEvent {
                abs_tick: self.abs_tick,
                kind: SmfEventKind::Other,
            }));
        }

        let need = match status & 0xF0 {
            0xC0 | 0xD0 => 1,
            _ => 2,
        };
        if self.pos + need > self.data.len() {
            self.done = true;
            return Some(Err(SmfError::Truncated));
        }
        let d1 = self.data[self.pos] & 0x7F;
        let d2 = if need == 2 {
            self.data[self.pos + 1] & 0x7F
        } else {
            0
        };
        self.pos += need;
        let ch = status & 0x0F;
        let kind = match status & 0xF0 {
            0x80 => SmfEventKind::NoteOff {
                ch,
                note: d1,
                vel: d2,
            },
            0x90 => {
                if d2 == 0 {
                    SmfEventKind::NoteOff {
                        ch,
                        note: d1,
                        vel: 0,
                    }
                } else {
                    SmfEventKind::NoteOn {
                        ch,
                        note: d1,
                        vel: d2,
                    }
                }
            }
            0xB0 => SmfEventKind::ControlChange { ch, cc: d1, val: d2 },
            _ => SmfEventKind::Other,
        };
        Some(Ok(SmfEvent {
            abs_tick: self.abs_tick,
            kind,
        }))
    }
}

/// Import all tracks of a Type 0/1 SMF into `clip`, returning `bpm_x100` (default `12000`).
pub fn import_smf_to_clip(smf: &[u8], clip: &mut Clip, scale: StepScale) -> Result<u16, SmfError> {
    let (hdr, mut pos) = parse_smf_header(smf)?;
    clip.init_in_place();
    clip.cfg.scale = scale;

    let mut bpm_x100: u16 = 12000;
    let step_ticks_96 = scale.ticks_96ppqn() as u64;
    let div = hdr.division as u64;
    let mut max_step = 0usize;

    #[derive(Clone, Copy)]
    struct OpenNote {
        active: bool,
        note: u8,
        vel: u8,
        start_tick96: u64,
    }
    let mut open = [OpenNote {
        active: false,
        note: 0,
        vel: 0,
        start_tick96: 0,
    }; 32];

    for _ in 0..hdr.num_tracks {
        if pos + 8 > smf.len() {
            return Err(SmfError::Truncated);
        }
        if &smf[pos..pos + 4] != b"MTrk" {
            return Err(SmfError::BadHeader);
        }
        let trk_len = be_u32(smf, pos + 4) as usize;
        pos += 8;
        if pos + trk_len > smf.len() {
            return Err(SmfError::Truncated);
        }
        for o in &mut open {
            o.active = false;
        }
        for ev_res in SmfTrackIter::new(&smf[pos..pos + trk_len]) {
            let ev = ev_res?;
            let tick96 = (ev.abs_tick as u64 * 96) / div;
            match ev.kind {
                SmfEventKind::SetTempo { us_per_quarter } if us_per_quarter > 0 => {
                    bpm_x100 = (6_000_000_000u64 / us_per_quarter as u64).clamp(4000, 30000) as u16;
                }
                SmfEventKind::NoteOn { note, vel, .. } => {
                    if let Some(slot) = open.iter_mut().find(|o| !o.active) {
                        *slot = OpenNote {
                            active: true,
                            note,
                            vel,
                            start_tick96: tick96,
                        };
                    }
                }
                SmfEventKind::NoteOff { note, .. } => {
                    if let Some(o) = open.iter_mut().find(|o| o.active && o.note == note) {
                        o.active = false;
                        let s0 = (o.start_tick96 / step_ticks_96) as usize;
                        let s1 = (tick96.max(o.start_tick96 + 1) / step_ticks_96) as usize;
                        if s0 < MAX_STEPS {
                            let start_hun = (((o.start_tick96 % step_ticks_96) * 100)
                                / step_ticks_96) as i8;
                            if s1 <= s0 {
                                let end_hun = ((((tick96 % step_ticks_96) * 100) / step_ticks_96)
                                    .max(10))
                                .min(99) as u8;
                                let _ = clip.steps[s0].upsert_note(NoteSlot {
                                    note,
                                    vel: o.vel,
                                    start: start_hun,
                                    end: end_hun,
                                    substep: 0,
                                    mute_prob: 0,
                                });
                                max_step = max_step.max(s0);
                            } else {
                                let last_s = s1.min(MAX_STEPS - 1);
                                for s in s0..=last_s {
                                    let is_last = s == last_s;
                                    let end_hun = if is_last {
                                        ((((tick96 % step_ticks_96) * 100) / step_ticks_96).max(25))
                                            .min(99) as u8
                                    } else {
                                        100
                                    };
                                    let _ = clip.steps[s].upsert_note(NoteSlot {
                                        note,
                                        vel: o.vel,
                                        start: if s == s0 { start_hun } else { 0 },
                                        end: end_hun,
                                        substep: 0,
                                        mute_prob: 0,
                                    });
                                    max_step = max_step.max(s);
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        pos += trk_len;
    }

    let bars = ((max_step / 16) + 1) * 16;
    clip.cfg.step_len = bars.clamp(1, MAX_STEPS) as u8;
    clip.cfg.last_step = clip.cfg.step_len - 1;
    Ok(bpm_x100)
}

fn push_vlq(out: &mut [u8], pos: &mut usize, mut val: u32) -> Result<(), SmfError> {
    let mut buf = [0u8; 4];
    let mut n = 0usize;
    buf[0] = (val & 0x7F) as u8;
    n += 1;
    val >>= 7;
    while val > 0 {
        buf[n] = ((val & 0x7F) as u8) | 0x80;
        n += 1;
        val >>= 7;
    }
    if *pos + n > out.len() {
        return Err(SmfError::BufferTooSmall);
    }
    for i in (0..n).rev() {
        out[*pos] = buf[i];
        *pos += 1;
    }
    Ok(())
}

/// Export `clip` as a canonical Type 0 SMF (`division = 96` PPQN) into `out`.
pub fn export_clip_to_smf(clip: &Clip, bpm_x100: u16, out: &mut [u8]) -> Result<usize, SmfError> {
    if out.len() < 32 {
        return Err(SmfError::BufferTooSmall);
    }
    out[0..4].copy_from_slice(b"MThd");
    out[4..8].copy_from_slice(&6u32.to_be_bytes());
    out[8..10].copy_from_slice(&0u16.to_be_bytes()); // Type 0
    out[10..12].copy_from_slice(&1u16.to_be_bytes()); // 1 track
    out[12..14].copy_from_slice(&96u16.to_be_bytes()); // 96 PPQN
    out[14..18].copy_from_slice(b"MTrk");

    let mut pos = 22usize;
    // Set Tempo meta event
    let us_per_q = (6_000_000_000u64 / (bpm_x100.max(4000) as u64)) as u32;
    push_vlq(out, &mut pos, 0)?;
    if pos + 6 > out.len() {
        return Err(SmfError::BufferTooSmall);
    }
    out[pos..pos + 3].copy_from_slice(&[0xFF, 0x51, 0x03]);
    out[pos + 3] = ((us_per_q >> 16) & 0xFF) as u8;
    out[pos + 4] = ((us_per_q >> 8) & 0xFF) as u8;
    out[pos + 5] = (us_per_q & 0xFF) as u8;
    pos += 6;

    // Collect note on/off events up to a bounded capacity (step_len * 32).
    #[derive(Clone, Copy)]
    struct RawEv {
        tick: u32,
        status: u8,
        note: u8,
        vel: u8,
    }
    let mut evs = [RawEv {
        tick: 0,
        status: 0,
        note: 0,
        vel: 0,
    }; 512];
    let mut ev_cnt = 0usize;
    let step_ticks = clip.cfg.scale.ticks_96ppqn();
    let len = (clip.cfg.step_len as usize).min(MAX_STEPS);

    for s in 0..len {
        for slot in &clip.steps[s].slots {
            if slot.is_empty() || ev_cnt + 2 > evs.len() {
                continue;
            }
            let base = (s as u32) * step_ticks;
            let on_tick = (base as i32 + (slot.start as i32 * step_ticks as i32) / 100).max(0) as u32;
            // Skip NoteOn if tied from previous step.
            let prev_tied = s > 0
                && clip.steps[s - 1]
                    .slots
                    .iter()
                    .any(|p| p.note == slot.note && p.end >= 100);
            if !prev_tied {
                evs[ev_cnt] = RawEv {
                    tick: on_tick,
                    status: 0x90,
                    note: slot.note,
                    vel: slot.vel,
                };
                ev_cnt += 1;
            }
            if slot.end < 100 || s + 1 == len {
                let dur = ((slot.end as u32).clamp(1, 100) * step_ticks / 100).max(1);
                evs[ev_cnt] = RawEv {
                    tick: on_tick + dur,
                    status: 0x80,
                    note: slot.note,
                    vel: 0,
                };
                ev_cnt += 1;
            }
        }
    }

    // Insertion sort chronologically.
    for i in 1..ev_cnt {
        let cur = evs[i];
        let mut j = i;
        while j > 0 && evs[j - 1].tick > cur.tick {
            evs[j] = evs[j - 1];
            j -= 1;
        }
        evs[j] = cur;
    }

    let mut prev_tick = 0u32;
    for ev in &evs[..ev_cnt] {
        let delta = ev.tick.saturating_sub(prev_tick);
        prev_tick = ev.tick;
        push_vlq(out, &mut pos, delta)?;
        if pos + 3 > out.len() {
            return Err(SmfError::BufferTooSmall);
        }
        out[pos] = ev.status;
        out[pos + 1] = ev.note;
        out[pos + 2] = ev.vel;
        pos += 3;
    }

    push_vlq(out, &mut pos, 0)?;
    if pos + 3 > out.len() {
        return Err(SmfError::BufferTooSmall);
    }
    out[pos..pos + 3].copy_from_slice(&[0xFF, 0x2F, 0x00]);
    pos += 3;

    let trk_len = (pos - 22) as u32;
    out[18..22].copy_from_slice(&trk_len.to_be_bytes());
    Ok(pos)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::boxed::Box;

    #[test]
    fn smpte_rejection_and_running_status_merge() {
        // SMPTE division 0xE728 rejected.
        let smpte = [
            b'M', b'T', b'h', b'd', 0, 0, 0, 6, 0, 0, 0, 1, 0xE7, 0x28,
        ];
        assert_eq!(parse_smf_header(&smpte), Err(SmfError::SmpteUnsupported));

        // Type 0 SMF with running status & vel=0 NoteOff.
        let smf = [
            b'M', b'T', b'h', b'd', 0, 0, 0, 6, 0, 0, 0, 1, 0, 96, // 96 PPQN
            b'M', b'T', b'r', b'k', 0, 0, 0, 11,
            0x00, 0x90, 60, 100, // NoteOn 60 @ 0
            0x18, 60, 0,         // Running status NoteOn vel=0 -> NoteOff @ 24
            0x00, 0xFF, 0x2F, 0x00,
        ];
        let mut clip = Box::new(Clip::empty());
        let bpm = import_smf_to_clip(&smf, &mut clip, StepScale::Sixteenth).unwrap();
        assert_eq!(bpm, 12000);
        assert_eq!(clip.steps[0].slots[0].note, 60);
        assert_eq!(clip.steps[0].slots[0].end, 100);
        assert_eq!(clip.steps[1].slots[0].note, 60);

        let mut out = [0u8; 512];
        let n = export_clip_to_smf(&clip, bpm, &mut out).unwrap();
        let mut clip2 = Box::new(Clip::empty());
        let bpm2 = import_smf_to_clip(&out[..n], &mut clip2, StepScale::Sixteenth).unwrap();
        assert_eq!(bpm2, 12000);
        assert_eq!(clip2.steps[0].slots[0].note, 60);
        assert_eq!(clip2.steps[0].slots[0].vel, 100);
    }
}

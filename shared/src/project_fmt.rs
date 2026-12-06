//! Pure-Rust `#![no_std]` deterministic binary project serializer (`/ROLAND/MC1R1/*.m1p`).
//!
//! Layout:
//! - Header (12 bytes): magic `"M1R1"` (4B), version `u16` LE (2B), flags `u16` LE (2B),
//!   payload_len `u32` LE (4B).
//! - Payload: `ProjectState` globals + 4 `TrackState` records + active clip lengths and
//!   sparse list of active `Step` records `(track, clip, step_idx, note, vel, gate, prob, plock)`.
//! - Footer (4 bytes): IEEE CRC-32 (`crate::console::Crc32`) over header + payload.

use crate::console::Crc32;
use crate::sequencer::{Sequencer, CLIPS_PER_TRACK, MAX_STEPS};
use crate::synth_state::{OscWave, ProjectState, TrackKind, NUM_TRACKS};

pub const MAGIC: [u8; 4] = *b"M1R1";
pub const FORMAT_VERSION: u16 = 1;
const HEADER_LEN: usize = 12;
const FOOTER_LEN: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FmtError {
    BufferTooSmall,
    BadMagic,
    UnsupportedVersion(u16),
    Truncated,
    BadCrc,
    InvalidEnum,
}

struct Writer<'a> {
    buf: &'a mut [u8],
    pos: usize,
}

impl<'a> Writer<'a> {
    fn new(buf: &'a mut [u8]) -> Self {
        Self { buf, pos: 0 }
    }
    fn put_u8(&mut self, v: u8) -> Result<(), FmtError> {
        if self.pos >= self.buf.len() {
            return Err(FmtError::BufferTooSmall);
        }
        self.buf[self.pos] = v;
        self.pos += 1;
        Ok(())
    }
    fn put_u16(&mut self, v: u16) -> Result<(), FmtError> {
        self.put_bytes(&v.to_le_bytes())
    }
    fn put_u32(&mut self, v: u32) -> Result<(), FmtError> {
        self.put_bytes(&v.to_le_bytes())
    }
    fn put_f32(&mut self, v: f32) -> Result<(), FmtError> {
        self.put_bytes(&v.to_le_bytes())
    }
    fn put_bytes(&mut self, src: &[u8]) -> Result<(), FmtError> {
        if self.pos + src.len() > self.buf.len() {
            return Err(FmtError::BufferTooSmall);
        }
        self.buf[self.pos..self.pos + src.len()].copy_from_slice(src);
        self.pos += src.len();
        Ok(())
    }
}

struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }
    fn take_u8(&mut self) -> Result<u8, FmtError> {
        if self.pos >= self.buf.len() {
            return Err(FmtError::Truncated);
        }
        let v = self.buf[self.pos];
        self.pos += 1;
        Ok(v)
    }
    fn take_u16(&mut self) -> Result<u16, FmtError> {
        let mut b = [0u8; 2];
        self.take_bytes(&mut b)?;
        Ok(u16::from_le_bytes(b))
    }
    fn take_f32(&mut self) -> Result<f32, FmtError> {
        let mut b = [0u8; 4];
        self.take_bytes(&mut b)?;
        Ok(f32::from_le_bytes(b))
    }
    fn take_bytes(&mut self, dst: &mut [u8]) -> Result<(), FmtError> {
        if self.pos + dst.len() > self.buf.len() {
            return Err(FmtError::Truncated);
        }
        dst.copy_from_slice(&self.buf[self.pos..self.pos + dst.len()]);
        self.pos += dst.len();
        Ok(())
    }
}

/// Serialize `(project, seq)` into `buf` with header + IEEE CRC-32 footer.
pub fn encode_project(
    project: &ProjectState,
    seq: &Sequencer,
    buf: &mut [u8],
) -> Result<usize, FmtError> {
    if buf.len() < HEADER_LEN + FOOTER_LEN {
        return Err(FmtError::BufferTooSmall);
    }
    let mut w = Writer::new(buf);
    w.put_bytes(&MAGIC)?;
    w.put_u16(FORMAT_VERSION)?;
    w.put_u16(0)?; // flags
    w.put_u32(0)?; // payload_len placeholder

    // Globals
    w.put_u16(project.bpm_tenths)?;
    w.put_u8(project.swing_pct)?;
    w.put_u8(project.master_level)?;

    // 4 tracks
    for t in 0..NUM_TRACKS {
        let tr = &project.tracks[t];
        w.put_u8(tr.kind as u8)?;
        w.put_u8(tr.midi_channel)?;
        w.put_u8(tr.mix.level)?;
        w.put_u8(tr.mix.pan as u8)?;
        let flags = u8::from(tr.mix.mute) | (u8::from(tr.mix.solo) << 1);
        w.put_u8(flags)?;
        w.put_u8(tr.mix.reverb_send)?;
        w.put_u8(tr.mix.delay_send)?;
        w.put_u8(tr.patch.wave as u8)?;
        w.put_f32(tr.patch.cutoff)?;
        w.put_f32(tr.patch.resonance)?;
        w.put_f32(tr.patch.attack_ms)?;
        w.put_f32(tr.patch.decay_ms)?;
        w.put_f32(tr.patch.sustain)?;
        w.put_f32(tr.patch.release_ms)?;
        w.put_f32(tr.patch.lfo_rate_hz)?;
        w.put_f32(tr.patch.lfo_depth)?;
        w.put_u8(seq.active_clip[t])?;
        for c in 0..CLIPS_PER_TRACK {
            w.put_u8(seq.clips[t][c].len_steps)?;
        }
    }

    // Sparse active step records
    let mut step_count = 0u16;
    for t in 0..NUM_TRACKS {
        for c in 0..CLIPS_PER_TRACK {
            for s in 0..MAX_STEPS {
                if seq.clips[t][c].steps[s].active {
                    step_count = step_count.saturating_add(1);
                }
            }
        }
    }
    w.put_u16(step_count)?;
    for t in 0..NUM_TRACKS {
        for c in 0..CLIPS_PER_TRACK {
            for s in 0..MAX_STEPS {
                let st = seq.clips[t][c].steps[s];
                if !st.active {
                    continue;
                }
                w.put_u8(t as u8)?;
                w.put_u8(c as u8)?;
                w.put_u8(s as u8)?;
                w.put_u8(st.note)?;
                w.put_u8(st.vel)?;
                w.put_u8(st.gate_ticks)?;
                w.put_u8(st.prob_pct)?;
                match st.plock {
                    Some((pid, val)) => {
                        w.put_u8(1)?;
                        w.put_u16(pid)?;
                        w.put_f32(val)?;
                    }
                    None => {
                        w.put_u8(0)?;
                    }
                }
            }
        }
    }

    let payload_end = w.pos;
    let payload_len = (payload_end - HEADER_LEN) as u32;
    w.buf[8..12].copy_from_slice(&payload_len.to_le_bytes());

    let mut crc = Crc32::new();
    crc.update(&w.buf[..payload_end]);
    let digest = crc.finish();
    w.put_u32(digest)?;
    Ok(w.pos)
}

/// Verify magic/version/CRC-32 and deserialize `(ProjectState, Sequencer)` from `buf`.
pub fn decode_project(buf: &[u8]) -> Result<(ProjectState, Sequencer), FmtError> {
    if buf.len() < HEADER_LEN + FOOTER_LEN {
        return Err(FmtError::Truncated);
    }
    if buf[0..4] != MAGIC {
        return Err(FmtError::BadMagic);
    }
    let ver = u16::from_le_bytes([buf[4], buf[5]]);
    if ver != FORMAT_VERSION {
        return Err(FmtError::UnsupportedVersion(ver));
    }
    let payload_len = u32::from_le_bytes([buf[8], buf[9], buf[10], buf[11]]) as usize;
    let payload_end = HEADER_LEN.checked_add(payload_len).ok_or(FmtError::Truncated)?;
    let total_len = payload_end.checked_add(FOOTER_LEN).ok_or(FmtError::Truncated)?;
    if buf.len() < total_len {
        return Err(FmtError::Truncated);
    }

    let expected_crc = u32::from_le_bytes([
        buf[payload_end],
        buf[payload_end + 1],
        buf[payload_end + 2],
        buf[payload_end + 3],
    ]);
    let mut crc = Crc32::new();
    crc.update(&buf[..payload_end]);
    if crc.finish() != expected_crc {
        return Err(FmtError::BadCrc);
    }

    let mut r = Reader::new(&buf[HEADER_LEN..payload_end]);
    let mut project = ProjectState::new();
    let mut seq = Sequencer::new();

    project.set_bpm_tenths(r.take_u16()?);
    project.swing_pct = r.take_u8()?.clamp(50, 75);
    project.master_level = r.take_u8()?.min(127);

    for t in 0..NUM_TRACKS {
        let tr = &mut project.tracks[t];
        tr.kind = TrackKind::from_u8(r.take_u8()?).ok_or(FmtError::InvalidEnum)?;
        tr.midi_channel = r.take_u8()? & 0x0F;
        tr.mix.level = r.take_u8()?.min(127);
        tr.mix.pan = (r.take_u8()? as i8).clamp(-64, 63);
        let flags = r.take_u8()?;
        tr.mix.mute = (flags & 1) != 0;
        tr.mix.solo = (flags & 2) != 0;
        tr.mix.reverb_send = r.take_u8()?.min(127);
        tr.mix.delay_send = r.take_u8()?.min(127);
        tr.patch.wave = OscWave::from_u8(r.take_u8()?).ok_or(FmtError::InvalidEnum)?;
        tr.patch.cutoff = r.take_f32()?;
        tr.patch.resonance = r.take_f32()?;
        tr.patch.attack_ms = r.take_f32()?;
        tr.patch.decay_ms = r.take_f32()?;
        tr.patch.sustain = r.take_f32()?;
        tr.patch.release_ms = r.take_f32()?;
        tr.patch.lfo_rate_hz = r.take_f32()?;
        tr.patch.lfo_depth = r.take_f32()?;
        seq.active_clip[t] = r.take_u8()?.min((CLIPS_PER_TRACK - 1) as u8);
        for c in 0..CLIPS_PER_TRACK {
            seq.clips[t][c].len_steps = r.take_u8()?.clamp(1, MAX_STEPS as u8);
        }
    }

    let step_count = r.take_u16()? as usize;
    for _ in 0..step_count {
        let t = r.take_u8()? as usize;
        let c = r.take_u8()? as usize;
        let s = r.take_u8()? as usize;
        let note = r.take_u8()? & 0x7F;
        let vel = r.take_u8()?.clamp(1, 127);
        let gate_ticks = r.take_u8()?.max(1);
        let prob_pct = r.take_u8()?.min(100);
        let has_plock = r.take_u8()? != 0;
        let plock = if has_plock {
            let pid = r.take_u16()?;
            let val = r.take_f32()?;
            Some((pid, val))
        } else {
            None
        };
        if t < NUM_TRACKS && c < CLIPS_PER_TRACK && s < MAX_STEPS {
            let st = &mut seq.clips[t][c].steps[s];
            st.active = true;
            st.note = note;
            st.vel = vel;
            st.gate_ticks = gate_ticks;
            st.prob_pct = prob_pct;
            st.plock = plock;
        }
    }

    Ok((project, seq))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth_state::param_id;

    #[test]
    fn encode_decode_roundtrip_and_corruption_checks() {
        let mut proj = ProjectState::new();
        proj.set_bpm_tenths(1345);
        proj.tracks[1].mix.pan = -24;
        proj.tracks[1].mix.mute = true;
        proj.tracks[1].patch.wave = OscWave::Square;
        proj.tracks[1].patch.cutoff = 0.42;

        let mut seq = Sequencer::new();
        seq.toggle_step(1, 0, 60, 115);
        seq.clips[1][0].steps[0].plock = Some((param_id::FILTER_CUTOFF, 0.9));
        seq.toggle_step(0, 4, 36, 127);

        let mut buf = [0u8; 1024];
        let len = encode_project(&proj, &seq, &mut buf).unwrap();
        let (p2, s2) = decode_project(&buf[..len]).unwrap();
        assert_eq!(p2, proj);
        assert_eq!(s2, seq);

        // Corrupt a byte -> BadCrc
        buf[20] ^= 0x55;
        assert_eq!(decode_project(&buf[..len]), Err(FmtError::BadCrc));

        // Corrupt magic -> BadMagic
        buf[0] = b'X';
        assert_eq!(decode_project(&buf[..len]), Err(FmtError::BadMagic));
    }
}

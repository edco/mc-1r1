//! Pure-Rust `#![no_std]` deterministic binary project serializer (`/ROLAND/MC1R1/*.m1p`).
//!
//! Layout:
//! - Header (12 bytes): magic `"M1R1"` (4B), version `u16` LE (2B), flags `u16` LE (2B),
//!   payload_len `u32` LE (4B).
//! - Payload: `ProjectState` globals + 4 `TrackState` records + active clip lengths and
//!   sparse list of active `Step` records `(track, clip, step_idx, note, vel, gate, prob, plock)`.
//! - Footer (4 bytes): IEEE CRC-32 (`crate::console::Crc32`) over header + payload.

use crate::console::Crc32;
use crate::sequencer::{
    Clip, NoteSlot, Sequencer, StepScale, CLIPS_PER_TRACK, MAX_STEPS, MOTION_LANES,
    MOTION_SUBSTEPS, NOTE_SLOTS, NUM_SCENES,
};
use crate::synth_state::{OscWave, ProjectState, SoundSrc, TrackKind, NUM_TRACKS};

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
            w.put_u8(seq.clips[t][c].cfg.step_len)?;
        }
    }

    // Sparse active step records
    let mut step_count = 0u16;
    for t in 0..NUM_TRACKS {
        for c in 0..CLIPS_PER_TRACK {
            for s in 0..MAX_STEPS {
                for slot in &seq.clips[t][c].steps[s].slots {
                    if !slot.is_empty() {
                        step_count = step_count.saturating_add(1);
                    }
                }
            }
        }
    }
    w.put_u16(step_count)?;
    for t in 0..NUM_TRACKS {
        for c in 0..CLIPS_PER_TRACK {
            for s in 0..MAX_STEPS {
                for slot in &seq.clips[t][c].steps[s].slots {
                    if slot.is_empty() {
                        continue;
                    }
                    w.put_u8(t as u8)?;
                    w.put_u8(c as u8)?;
                    w.put_u8(s as u8)?;
                    w.put_u8(slot.note)?;
                    w.put_u8(slot.vel)?;
                    w.put_u8(slot.start as u8)?;
                    w.put_u8(slot.end)?;
                    w.put_u8(slot.substep)?;
                    w.put_u8(slot.mute_prob)?;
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

/// Verify magic/version/CRC-32 and deserialize `(ProjectState, Sequencer)` in-place.
pub fn decode_project_into(
    buf: &[u8],
    project: &mut ProjectState,
    seq: &mut Sequencer,
) -> Result<(), FmtError> {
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
    *project = ProjectState::new();
    seq.init_in_place();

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
            seq.clips[t][c].cfg.step_len = r.take_u8()?.clamp(1, MAX_STEPS as u8);
        }
    }

    let step_count = r.take_u16()? as usize;
    for _ in 0..step_count {
        let t = r.take_u8()? as usize;
        let c = r.take_u8()? as usize;
        let s = r.take_u8()? as usize;
        let note = r.take_u8()? & 0x7F;
        let vel = r.take_u8()?.clamp(1, 127);
        let start = r.take_u8()? as i8;
        let end = r.take_u8()?.min(100);
        let substep = r.take_u8()?.min(4);
        let mute_prob = r.take_u8()?.min(100);
        if t < NUM_TRACKS && c < CLIPS_PER_TRACK && s < MAX_STEPS {
            let _ = seq.clips[t][c].steps[s].upsert_note(NoteSlot {
                note,
                vel,
                start,
                end,
                substep,
                mute_prob,
            });
        }
    }

    Ok(())
}

// ============================================================================
// Native Roland .mpj ("PRJ5") Codec, DIK0 Sign-Magnitude, and RIFF/PCM WAV
// ============================================================================

pub const MPJ_DIR_PROJECT: &str = "/ROLAND/GROOVEBOX/PROJECT";
pub const MPJ_DIR_SAMPLE: &str = "/ROLAND/GROOVEBOX/SAMPLE";
pub const MPJ_DIR_SAMPLE_EXPORT: &str = "/ROLAND/GROOVEBOX/SAMPLE/EXPORT";
pub const MPJ_DIR_CLIP_TONE: &str = "/ROLAND/GROOVEBOX/CLIP/TONE";
pub const MPJ_DIR_CLIP_DRUM: &str = "/ROLAND/GROOVEBOX/CLIP/DRUM";
pub const MPJ_DIR_CLIP_LOOPER: &str = "/ROLAND/GROOVEBOX/CLIP/LOOPER";
pub const MPJ_DIR_MIDI: &str = "/ROLAND/GROOVEBOX/MIDI";

pub const MPJ_MAGIC: [u8; 4] = *b"PRJ5";
pub const MPJ_MODEL_MC77: [u8; 4] = *b"MC77";
pub const MPJ_CLIP_SIZE: usize = 0x5C40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MpjSection {
    pub tag: [u8; 4],
    pub model: [u8; 4],
    pub offset: u32,
    pub size: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MpjToc {
    pub prefix_u16: u16,
    pub sections: [MpjSection; 16],
    pub len: usize,
}

impl MpjToc {
    pub fn parse(hdr: &[u8]) -> Result<Self, FmtError> {
        if hdr.len() < 0x30 {
            return Err(FmtError::Truncated);
        }
        if hdr[2..6] != MPJ_MAGIC {
            return Err(FmtError::BadMagic);
        }
        let prefix_u16 = u16::from_le_bytes([hdr[0], hdr[1]]);
        let mut sections = [MpjSection {
            tag: [0; 4],
            model: [0; 4],
            offset: 0,
            size: 0,
        }; 16];
        let mut len = 0usize;
        let mut off = 0x10usize;
        while off + 16 <= hdr.len() && len < 16 {
            let tag = [hdr[off], hdr[off + 1], hdr[off + 2], hdr[off + 3]];
            if tag == *b"DUMY" || tag == [0, 0, 0, 0] {
                break;
            }
            let model = [hdr[off + 4], hdr[off + 5], hdr[off + 6], hdr[off + 7]];
            if model != MPJ_MODEL_MC77 && &model[0..3] != b"MC1" {
                return Err(FmtError::InvalidEnum);
            }
            sections[len] = MpjSection {
                tag,
                model,
                offset: u32::from_le_bytes([hdr[off + 8], hdr[off + 9], hdr[off + 10], hdr[off + 11]]),
                size: u32::from_le_bytes([hdr[off + 12], hdr[off + 13], hdr[off + 14], hdr[off + 15]]),
            };
            len += 1;
            off += 16;
        }
        Ok(Self {
            prefix_u16,
            sections,
            len,
        })
    }

    pub fn find(&self, tag: &[u8; 4]) -> Option<MpjSection> {
        self.sections[..self.len].iter().copied().find(|s| &s.tag == tag)
    }

    pub fn encode(&self, out: &mut [u8]) -> Result<usize, FmtError> {
        let toc_end = 0x10 + (self.len + 1) * 16;
        if out.len() < toc_end {
            return Err(FmtError::BufferTooSmall);
        }
        out[..toc_end].fill(0);
        let prefix = ((toc_end - 2) as u16).to_le_bytes();
        out[0..2].copy_from_slice(&prefix);
        out[2..6].copy_from_slice(&MPJ_MAGIC);
        for (i, s) in self.sections[..self.len].iter().enumerate() {
            let o = 0x10 + i * 16;
            out[o..o + 4].copy_from_slice(&s.tag);
            out[o + 4..o + 8].copy_from_slice(&MPJ_MODEL_MC77);
            out[o + 8..o + 12].copy_from_slice(&s.offset.to_le_bytes());
            out[o + 12..o + 16].copy_from_slice(&s.size.to_le_bytes());
        }
        let dumy = 0x10 + self.len * 16;
        out[dumy..dumy + 4].copy_from_slice(b"DUMY");
        out[dumy + 4..dumy + 8].copy_from_slice(&MPJ_MODEL_MC77);
        Ok(toc_end)
    }
}

pub const fn prja_track_off(t: usize) -> usize {
    0x200 + t * 0x100
}
pub const fn prja_clip_off(t: usize, k: usize) -> usize {
    0x10F0 + (t * 17 + k) * MPJ_CLIP_SIZE
}
pub const fn prja_tone_off(t: usize, slot: usize) -> usize {
    0x31_12F0 + t * 0x6C60 + slot * 0x660
}
pub const fn prja_kit_off(t: usize, slot: usize) -> usize {
    0x34_75F0 + t * 0xDD00 + slot * 0xD00
}
pub const fn prja_keys_off(t: usize, slot: usize) -> usize {
    0x3B_5DF0 + t * 0x4EE40 + slot * 0x4A40
}

pub fn parse_prja_header(
    prja: &[u8],
    project: &mut ProjectState,
    seq: &mut Sequencer,
) -> Result<(), FmtError> {
    if prja.len() < 0x10F0 {
        return Err(FmtError::Truncated);
    }
    project.name.copy_from_slice(&prja[0x10..0x20]);
    let bpm_x100 = u16::from_le_bytes([prja[0x20], prja[0x21]]);
    project.bpm_tenths = (bpm_x100 / 10).clamp(400, 3000);
    seq.clock.bpm_x100 = bpm_x100.clamp(4000, 30000);
    for s in 0..NUM_SCENES {
        seq.scenes[s].chain_bars = prja[0x50 + s];
    }
    seq.chain_enabled = prja[0x143] != 0;
    for t in 0..NUM_TRACKS {
        let toff = prja_track_off(t);
        project.tracks[t].kind = match prja[toff + 0x14] {
            1 => TrackKind::Drum,
            2 => TrackKind::Looper,
            _ => TrackKind::Tone,
        };
        project.tracks[t].sound_src = if prja[toff + 0x15] == 1 {
            SoundSrc::Clip
        } else {
            SoundSrc::Track
        };
        for s in 0..NUM_SCENES {
            seq.scenes[s].clips[t] = prja[toff + 0x90 + s];
        }
    }
    Ok(())
}

pub fn write_prja_header(
    project: &ProjectState,
    seq: &Sequencer,
    prja: &mut [u8],
) -> Result<(), FmtError> {
    if prja.len() < 0x10F0 {
        return Err(FmtError::BufferTooSmall);
    }
    prja[0x10..0x20].copy_from_slice(&project.name);
    prja[0x20..0x22].copy_from_slice(&seq.clock.bpm_x100.to_le_bytes());
    for s in 0..NUM_SCENES {
        prja[0x50 + s] = seq.scenes[s].chain_bars;
    }
    prja[0x143] = u8::from(seq.chain_enabled);
    for t in 0..NUM_TRACKS {
        let toff = prja_track_off(t);
        prja[toff + 0x14] = project.tracks[t].kind as u8;
        prja[toff + 0x15] = project.tracks[t].sound_src as u8;
        for s in 0..NUM_SCENES {
            prja[toff + 0x90 + s] = seq.scenes[s].clips[t];
        }
    }
    Ok(())
}

pub fn parse_clip_block(buf: &[u8], clip: &mut Clip) -> Result<bool, FmtError> {
    if buf.len() < MPJ_CLIP_SIZE {
        return Err(FmtError::Truncated);
    }
    clip.init_in_place();
    if buf[0x12] == 0xFF {
        return Ok(false);
    }
    if let Some(sc) = StepScale::from_u8(buf[0x300]) {
        clip.cfg.scale = sc;
    }
    clip.cfg.step_len = buf[0x301].clamp(1, MAX_STEPS as u8);
    clip.cfg.last_step = clip.cfg.step_len - 1;

    for s in 0..MAX_STEPS {
        let b = 0x3C0 + s * 0x60;
        for i in 0..NOTE_SLOTS {
            let note = buf[b + 0x10 + i];
            if note < 128 {
                let _ = clip.steps[s].upsert_note(NoteSlot {
                    note,
                    vel: buf[b + 0x20 + i].clamp(1, 127),
                    start: buf[b + 0x30 + i] as i8,
                    end: buf[b + 0x40 + i].min(100),
                    substep: buf[b + 0x50 + i].min(4),
                    mute_prob: buf[b + i].min(100),
                });
            }
        }
    }

    // Motion (+0x33C0..+0x53C0) and Pitch Bend (+0x53C0..+0x5BC0).
    for s in 0..MAX_STEPS {
        for l in 0..MOTION_LANES {
            let moff = 0x33C0 + (s * MOTION_LANES + l) * MOTION_SUBSTEPS;
            clip.motion[l].values[s].copy_from_slice(&buf[moff..moff + MOTION_SUBSTEPS]);
        }
        for sub in 0..MOTION_SUBSTEPS {
            let poff = 0x53C0 + (s * MOTION_SUBSTEPS + sub) * 2;
            clip.pitch_bend[s][sub] = i16::from_le_bytes([buf[poff], buf[poff + 1]]);
        }
    }
    Ok(true)
}

pub fn write_clip_block(
    clip: &Clip,
    is_drum: bool,
    active: bool,
    buf: &mut [u8],
) -> Result<(), FmtError> {
    if buf.len() < MPJ_CLIP_SIZE {
        return Err(FmtError::BufferTooSmall);
    }
    buf[..MPJ_CLIP_SIZE].fill(0);
    buf[0x12] = if !active { 0xFF } else if is_drum { 1 } else { 0 };
    buf[0xAC] = 9;
    buf[0xAD] = 32;
    buf[0xF4] = if is_drum { 12 } else { 160 };
    buf[0xF5] = 32;
    buf[0x13C] = 20;
    buf[0x13D] = 32;
    buf[0x184] = if is_drum { 2 } else { 12 };
    buf[0x185] = 32;
    buf[0x300] = clip.cfg.scale as u8;
    buf[0x301] = clip.cfg.step_len.clamp(1, MAX_STEPS as u8);

    for s in 0..MAX_STEPS {
        let b = 0x3C0 + s * 0x60;
        for i in 0..NOTE_SLOTS {
            let slot = clip.steps[s].slots[i];
            buf[b + i] = slot.mute_prob;
            buf[b + 0x10 + i] = slot.note;
            buf[b + 0x20 + i] = slot.vel;
            buf[b + 0x30 + i] = slot.start as u8;
            buf[b + 0x40 + i] = slot.end;
            buf[b + 0x50 + i] = slot.substep;
        }
    }

    for s in 0..MAX_STEPS {
        for l in 0..MOTION_LANES {
            let moff = 0x33C0 + (s * MOTION_LANES + l) * MOTION_SUBSTEPS;
            buf[moff..moff + MOTION_SUBSTEPS].copy_from_slice(&clip.motion[l].values[s]);
        }
        for sub in 0..MOTION_SUBSTEPS {
            let poff = 0x53C0 + (s * MOTION_SUBSTEPS + sub) * 2;
            buf[poff..poff + 2].copy_from_slice(&clip.pitch_bend[s][sub].to_le_bytes());
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UsdaSampleHdr {
    pub channels: u16,
    pub data_size: u32,
    pub total_samples: u32,
    pub name: [u8; 16],
    pub number: u32,
    pub rate: u32,
    pub header_size: u16,
}

pub fn parse_usda_entry(buf: &[u8]) -> Result<UsdaSampleHdr, FmtError> {
    if buf.len() < 0x30 {
        return Err(FmtError::Truncated);
    }
    if &buf[0..4] != b"SMPd" {
        return Err(FmtError::BadMagic);
    }
    let mut name = [0u8; 16];
    name.copy_from_slice(&buf[0x10..0x20]);
    Ok(UsdaSampleHdr {
        header_size: u16::from_le_bytes([buf[4], buf[5]]),
        channels: u16::from_le_bytes([buf[6], buf[7]]),
        data_size: u32::from_le_bytes([buf[8], buf[9], buf[10], buf[11]]),
        total_samples: u32::from_le_bytes([buf[12], buf[13], buf[14], buf[15]]),
        name,
        number: u32::from_le_bytes([buf[0x20], buf[0x21], buf[0x22], buf[0x23]]),
        rate: u32::from_le_bytes([buf[0x24], buf[0x25], buf[0x26], buf[0x27]]),
    })
}

/// Convert 32-bit LE `DIK0` sign-magnitude sample (`bit 31 = sign`, `bits 30..0 = mag`) to `i16`.
#[inline]
pub const fn dik0_to_i16(word: u32) -> i16 {
    let mag15 = ((word & 0x7FFF_FFFF) >> 16) as i32;
    if (word & 0x8000_0000) != 0 {
        (-mag15) as i16
    } else {
        mag15 as i16
    }
}

/// Convert `i16` sample to 32-bit LE `DIK0` sign-magnitude word.
#[inline]
pub const fn i16_to_dik0(sample: i16) -> u32 {
    if sample < 0 {
        let mag = (-(sample as i32) as u32) << 16;
        0x8000_0000 | (mag & 0x7FFF_FFFF)
    } else {
        ((sample as u32) << 16) & 0x7FFF_FFFF
    }
}

/// Parsed RIFF/PCM WAV descriptor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WavInfo {
    pub channels: u16,
    pub sample_rate: u32,
    pub bits_per_sample: u16,
    pub data_offset: usize,
    pub data_len: usize,
    pub num_frames: u32,
}

pub fn parse_wav_header(buf: &[u8]) -> Result<WavInfo, FmtError> {
    if buf.len() < 12 || &buf[0..4] != b"RIFF" || &buf[8..12] != b"WAVE" {
        return Err(FmtError::BadMagic);
    }
    let mut pos = 12usize;
    let mut channels = 0u16;
    let mut sample_rate = 0u32;
    let mut bits_per_sample = 0u16;
    let mut got_fmt = false;

    while pos + 8 <= buf.len() {
        let id = &buf[pos..pos + 4];
        let sz = u32::from_le_bytes([buf[pos + 4], buf[pos + 5], buf[pos + 6], buf[pos + 7]]) as usize;
        pos += 8;
        if id == b"fmt " {
            if sz < 16 || pos + sz > buf.len() {
                return Err(FmtError::Truncated);
            }
            let fmt_tag = u16::from_le_bytes([buf[pos], buf[pos + 1]]);
            if fmt_tag != 1 && fmt_tag != 0xFFFE {
                return Err(FmtError::InvalidEnum);
            }
            channels = u16::from_le_bytes([buf[pos + 2], buf[pos + 3]]);
            sample_rate = u32::from_le_bytes([buf[pos + 4], buf[pos + 5], buf[pos + 6], buf[pos + 7]]);
            bits_per_sample = u16::from_le_bytes([buf[pos + 14], buf[pos + 15]]);
            if !(1..=2).contains(&channels) || (bits_per_sample != 16 && bits_per_sample != 24) {
                return Err(FmtError::InvalidEnum);
            }
            got_fmt = true;
        } else if id == b"data" {
            if !got_fmt {
                return Err(FmtError::BadMagic);
            }
            let bps = (bits_per_sample as usize / 8) * channels as usize;
            let num_frames = if bps > 0 { (sz / bps) as u32 } else { 0 };
            return Ok(WavInfo {
                channels,
                sample_rate,
                bits_per_sample,
                data_offset: pos,
                data_len: sz,
                num_frames,
            });
        }
        pos = pos.saturating_add((sz + 1) & !1);
    }
    Err(FmtError::Truncated)
}

pub fn write_wav_header(
    channels: u16,
    sample_rate: u32,
    bits_per_sample: u16,
    num_frames: u32,
    out: &mut [u8; 44],
) -> Result<(), FmtError> {
    if !(1..=2).contains(&channels) || (bits_per_sample != 16 && bits_per_sample != 24) {
        return Err(FmtError::InvalidEnum);
    }
    let block_align = channels * (bits_per_sample / 8);
    let byte_rate = sample_rate * block_align as u32;
    let data_len = num_frames * block_align as u32;
    out[0..4].copy_from_slice(b"RIFF");
    out[4..8].copy_from_slice(&(36 + data_len).to_le_bytes());
    out[8..12].copy_from_slice(b"WAVE");
    out[12..16].copy_from_slice(b"fmt ");
    out[16..20].copy_from_slice(&16u32.to_le_bytes());
    out[20..22].copy_from_slice(&1u16.to_le_bytes());
    out[22..24].copy_from_slice(&channels.to_le_bytes());
    out[24..28].copy_from_slice(&sample_rate.to_le_bytes());
    out[28..32].copy_from_slice(&byte_rate.to_le_bytes());
    out[32..34].copy_from_slice(&block_align.to_le_bytes());
    out[34..36].copy_from_slice(&bits_per_sample.to_le_bytes());
    out[36..40].copy_from_slice(b"data");
    out[40..44].copy_from_slice(&data_len.to_le_bytes());
    Ok(())
}

#[inline]
pub const fn read_pcm16_le(b: &[u8]) -> i16 {
    i16::from_le_bytes([b[0], b[1]])
}

#[inline]
pub const fn read_pcm24_le(b: &[u8]) -> i32 {
    let raw = (b[0] as i32) | ((b[1] as i32) << 8) | ((b[2] as i32) << 16);
    (raw << 8) >> 8
}

#[inline]
pub fn write_pcm16_le(b: &mut [u8], s: i16) {
    b[0..2].copy_from_slice(&s.to_le_bytes());
}

#[inline]
pub fn write_pcm24_le(b: &mut [u8], s: i32) {
    let bytes = s.to_le_bytes();
    b[0] = bytes[0];
    b[1] = bytes[1];
    b[2] = bytes[2];
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sequencer::with_test_seq;
    use std::boxed::Box;
    use std::vec;

    #[test]
    fn encode_decode_roundtrip_and_corruption_checks() {
        let mut proj = ProjectState::new();
        proj.set_bpm_tenths(1345);
        proj.tracks[1].mix.pan = -24;
        proj.tracks[1].mix.mute = true;
        proj.tracks[1].patch.wave = OscWave::Square;
        proj.tracks[1].patch.cutoff = 0.42;

        with_test_seq(|seq| {
            seq.toggle_step(1, 0, 60, 115);
            seq.toggle_step(0, 4, 36, 127);

            let mut buf = [0u8; 1024];
            let len = encode_project(&proj, seq, &mut buf).unwrap();
            let mut p2 = ProjectState::new();
            seq.init_in_place();
            decode_project_into(&buf[..len], &mut p2, seq).unwrap();
            assert_eq!(p2, proj);
            assert_eq!(seq.clips[1][0].steps[0].slots[0].note, 60);
            assert_eq!(seq.clips[0][0].steps[4].slots[0].note, 36);

            buf[20] ^= 0x55;
            assert_eq!(
                decode_project_into(&buf[..len], &mut p2, seq),
                Err(FmtError::BadCrc)
            );
            buf[0] = b'X';
            assert_eq!(
                decode_project_into(&buf[..len], &mut p2, seq),
                Err(FmtError::BadMagic)
            );
        });
    }

    #[test]
    fn mpj_toc_clip_dik0_and_wav_junk_chunks() {
        let mut toc_buf = [0u8; 0x50];
        let mut toc = MpjToc {
            prefix_u16: 0,
            sections: [MpjSection {
                tag: [0; 4],
                model: [0; 4],
                offset: 0,
                size: 0,
            }; 16],
            len: 1,
        };
        toc.sections[0] = MpjSection {
            tag: *b"PRJa",
            model: MPJ_MODEL_MC77,
            offset: 0x30,
            size: 0x634090,
        };
        let n = toc.encode(&mut toc_buf).unwrap();
        let parsed = MpjToc::parse(&toc_buf[..n]).unwrap();
        assert_eq!(parsed.prefix_u16, (n - 2) as u16);
        assert_eq!(parsed.find(b"PRJa").unwrap().size, 0x634090);

        let mut clip_buf = vec![0u8; MPJ_CLIP_SIZE];
        let mut clip = Box::new(Clip::empty());
        clip.cfg.step_len = 32;
        let _ = clip.steps[0].upsert_note(NoteSlot {
            note: 36,
            vel: 120,
            start: -10,
            end: 100,
            substep: 1,
            mute_prob: 25,
        });
        clip.motion[2].values[3][4] = 77;
        write_clip_block(&clip, true, true, &mut clip_buf).unwrap();
        let mut clip2 = Box::new(Clip::empty());
        assert!(parse_clip_block(&clip_buf, &mut clip2).unwrap());
        assert_eq!(clip2.cfg.step_len, 32);
        assert_eq!(clip2.steps[0].slots[0].mute_prob, 25);
        assert_eq!(clip2.motion[2].values[3][4], 77);

        // DIK0 sign-magnitude: quiet negative sample must stay -1, not full-scale static!
        let neg1 = i16_to_dik0(-1);
        assert_eq!(neg1, 0x8001_0000);
        assert_eq!(dik0_to_i16(neg1), -1);
        assert_eq!(dik0_to_i16(0x8000_0001), 0);

        // WAV with JUNK odd-length chunk before data
        let mut wav = vec![0u8; 44 + 12];
        let mut hdr44 = [0u8; 44];
        write_wav_header(2, 44100, 16, 1, &mut hdr44).unwrap();
        wav[0..36].copy_from_slice(&hdr44[0..36]);
        wav[36..40].copy_from_slice(b"JUNK");
        wav[40..44].copy_from_slice(&3u32.to_le_bytes()); // odd size 3 -> padded to 4
        wav[44..48].copy_from_slice(&[1, 2, 3, 0]);
        wav[48..52].copy_from_slice(b"data");
        wav[52..56].copy_from_slice(&4u32.to_le_bytes());
        let info = parse_wav_header(&wav).unwrap();
        assert_eq!(info.data_offset, 56);
        assert_eq!(info.num_frames, 1);
    }
}

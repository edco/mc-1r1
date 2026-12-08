//! Task 4.6 — Pure `#![no_std]` Effects Parameters, Tempo-Sync Table & Metronome Math.
//!
//! Zero `unsafe`, zero MMIO.

use crate::mod_engine::{eq3_biquad_coeffs, BiquadCoeffs};
use crate::zencore_fmt::{DelayChorusBlock, MasterComp3Band, MasterEq5, ReverbBlock};

/// 22-entry ZEN-Core tempo-sync note-length ratios relative to 1 quarter note (`1.0`).
pub const NOTE_LEN_RATIOS: [f32; 22] = [
    1.0 / 24.0, // 0: 1/64T
    1.0 / 16.0, // 1: 1/64
    1.0 / 12.0, // 2: 1/32T
    3.0 / 32.0, // 3: 1/64D
    1.0 / 8.0,  // 4: 1/32
    1.0 / 6.0,  // 5: 1/16T
    3.0 / 16.0, // 6: 1/32D
    0.25,       // 7: 1/16
    1.0 / 3.0,  // 8: 1/8T
    0.375,      // 9: 1/16D
    0.5,        // 10: 1/8
    2.0 / 3.0,  // 11: 1/4T
    0.75,       // 12: 1/8D
    1.0,        // 13: 1/4
    4.0 / 3.0,  // 14: 1/2T
    1.5,        // 15: 1/4D
    2.0,        // 16: 1/2
    8.0 / 3.0,  // 17: 1T
    3.0,        // 18: 1/2D
    4.0,        // 19: 1 bar
    6.0,        // 20: 1.5 bars
    8.0,        // 21: 2 bars
];

/// Convert a ZEN-Core note length index (`0..22`) at `bpm_x100` to milliseconds.
pub fn sync_note_to_ms(note_idx: u8, bpm_x100: u16) -> f32 {
    let idx = (note_idx as usize).min(NOTE_LEN_RATIOS.len() - 1);
    let bpm = (bpm_x100.max(2000) as f32) * 0.01;
    let quarter_ms = 60_000.0 / bpm;
    quarter_ms * NOTE_LEN_RATIOS[idx]
}

/// Convert a ZEN-Core note length index (`0..22`) at `bpm_x100` to LFO rate in Hz.
pub fn sync_note_to_hz(note_idx: u8, bpm_x100: u16) -> f32 {
    1000.0 / sync_note_to_ms(note_idx, bpm_x100).max(1.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum MfxType {
    Thru = 0,
    Equalizer = 1,
    Overdrive = 2,
    Distortion = 3,
    Chorus = 4,
    Flanger = 5,
    Phaser = 6,
    Delay = 7,
    Reverb = 8,
    Compressor = 9,
    LoFi = 10,
    Filter = 11,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DelayCoeffs {
    pub delay_samples_l: f32,
    pub delay_samples_r: f32,
    pub feedback: f32,
    pub level: f32,
}

pub fn delay_coeffs(b: &DelayChorusBlock, bpm_x100: u16, sample_rate_hz: f32) -> DelayCoeffs {
    // `params[0]` = sync_sw, `params[1]` = time/note_idx, `params[2]` = feedback
    let sync_sw = b.params[0] != 0;
    let time_val = b.params[1];
    let fb_val = b.params[2];
    let ms = if sync_sw {
        sync_note_to_ms(time_val.max(0) as u8, bpm_x100)
    } else {
        (time_val.max(1) as f32).min(2000.0)
    };
    let samples = (ms * 0.001 * sample_rate_hz).clamp(1.0, sample_rate_hz * 2.0);
    DelayCoeffs {
        delay_samples_l: samples,
        delay_samples_r: samples,
        feedback: ((fb_val as f32) / 127.0).clamp(-0.98, 0.98),
        level: (b.level.min(127) as f32) / 127.0,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReverbCoeffs {
    pub decay: f32,
    pub hf_damp: f32,
    pub pre_delay_samples: f32,
    pub level: f32,
}

pub fn reverb_coeffs(b: &ReverbBlock, sample_rate_hz: f32) -> ReverbCoeffs {
    // `params[0]` = time, `params[1]` = hf_damp, `params[2]` = pre_delay
    let time = (b.params[0].clamp(0, 127) as f32) / 127.0;
    let hf_damp = (b.params[1].clamp(0, 127) as f32) / 127.0;
    let pre_delay = b.params[2].clamp(0, 127) as f32;
    ReverbCoeffs {
        decay: (0.2 + time * 0.76).clamp(0.1, 0.98),
        hf_damp: hf_damp.clamp(0.0, 0.95),
        pre_delay_samples: (pre_delay * 0.001 * sample_rate_hz).max(0.0),
        level: (b.level.min(127) as f32) / 127.0,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MasterEq5Coeffs {
    pub bands: [BiquadCoeffs; 3],
    pub active: bool,
}

pub fn master_eq5_coeffs(eq: &MasterEq5, sample_rate_hz: f32) -> MasterEq5Coeffs {
    let bands = eq3_biquad_coeffs(
        100.0,
        (eq.lo_gain as f32) * 0.5,
        1000.0,
        1.0,
        (eq.m2_gain as f32) * 0.5,
        8000.0,
        (eq.hi_gain as f32) * 0.5,
        sample_rate_hz,
    );
    MasterEq5Coeffs {
        bands,
        active: eq.sw != 0,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Comp3BandCoeffs {
    pub active: bool,
    pub lo_thresh_db: f32,
    pub mid_thresh_db: f32,
    pub hi_thresh_db: f32,
    pub makeup: f32,
}

pub fn comp3band_coeffs(c: &MasterComp3Band) -> Comp3BandCoeffs {
    Comp3BandCoeffs {
        active: c.sw != 0,
        lo_thresh_db: c.bands[0].threshold as f32,
        mid_thresh_db: c.bands[1].threshold as f32,
        hi_thresh_db: c.bands[2].threshold as f32,
        makeup: 1.0 + (c.bands[1].gain as f32) * 0.02,
    }
}

/// Metronome position (`MetPos`) and beat/bar accumulator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MetPos {
    pub bar: u16,
    pub beat: u8,
    pub tick: u16,
    pub is_accent: bool,
}

impl Default for MetPos {
    fn default() -> Self {
        Self {
            bar: 1,
            beat: 0,
            tick: 0,
            is_accent: true,
        }
    }
}

/// Advance `MetPos` by 1 PPQN tick. Returns `Some(is_accent)` whenever a new beat starts.
pub fn advance_metronome(
    pos: &mut MetPos,
    ticks_per_beat: u16,
    beats_per_bar: u8,
) -> Option<bool> {
    let tpb = ticks_per_beat.max(1);
    let bpb = beats_per_bar.max(1);
    if pos.tick == 0 {
        let accent = pos.beat == 0;
        pos.is_accent = accent;
        pos.tick = 1;
        return Some(accent);
    }
    pos.tick += 1;
    if pos.tick >= tpb {
        pos.tick = 0;
        pos.beat += 1;
        if pos.beat >= bpb {
            pos.beat = 0;
            pos.bar = pos.bar.saturating_add(1);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn note_length_sync_22_entries() {
        assert_eq!(NOTE_LEN_RATIOS.len(), 22);
        // 120.00 BPM -> 1 quarter note = 500 ms
        let q = sync_note_to_ms(13, 12_000);
        assert!((q - 500.0).abs() < 1e-3);
        let bar = sync_note_to_ms(19, 12_000);
        assert!((bar - 2000.0).abs() < 1e-3);
    }

    #[test]
    fn fx_coeffs_stability() {
        let rev = reverb_coeffs(&ReverbBlock::default(), 44_100.0);
        assert!(rev.decay > 0.0 && rev.decay < 1.0);
        let dly = delay_coeffs(&DelayChorusBlock::default(), 12_000, 44_100.0);
        assert!(dly.delay_samples_l >= 1.0);
        assert!(dly.feedback.abs() <= 0.98);
    }

    #[test]
    fn metronome_beat_and_accent() {
        let mut pos = MetPos::default();
        assert_eq!(advance_metronome(&mut pos, 24, 4), Some(true));
        for _ in 1..24 {
            assert_eq!(advance_metronome(&mut pos, 24, 4), None);
        }
        assert_eq!(advance_metronome(&mut pos, 24, 4), Some(false));
        assert_eq!(pos.beat, 1);
    }
}

//! Task 4.2 — Pure `#![no_std]` Oscillator & PCM Wave-Generator Math.
//!
//! Zero `unsafe`, zero MMIO. Host-tested for:
//! - Hardware PCM Wave-Bus bounds validation (`ERAM` `0x0000_0000..=0x03FF_FFFF`,
//!   `WROM` `0x1000_0000..=0x1FFF_FFFF`), preventing the `0x4110_00E4` hardware latch.
//! - 4.28 fixed-point pitch rate calculation (`0x1000_0000` = 1.0× at 44.1 kHz).
//! - `WpfRecord` -> `PcmVoiceDesc` conversion.
//! - PolyBLEP anti-aliasing helper for VA / SuperSAW oscillators.

use crate::wave_table::{WpfRecord, ERAM_BUS_END, ERAM_BUS_START, WROM_BUS_END, WROM_BUS_START};

pub const MAX_PCM_LANES: u16 = 128;
pub const DEFAULT_SAMPLE_RATE_HZ: u32 = 44_100;
pub const RATE_UNITY_4_28: u32 = 0x1000_0000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoopMode {
    OneShot = 0,
    Forward = 1,
    PingPong = 2,
    Reverse = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OscError {
    BadLane,
    BadBounds,
    BadAddress,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PcmVoiceDesc {
    pub lane: u16,
    pub start_addr: u32,
    pub loop_start: u32,
    pub end_addr: u32,
    pub pitch_4_28: u32,
    pub gain_l: f32,
    pub gain_r: f32,
    pub loop_mode: LoopMode,
    pub is_eram: bool,
}

/// Validate hardware PCM Wave-Bus bounds before touching `0x4118_4000`..`0x411C_C000`.
pub const fn validate_pcm_desc(desc: &PcmVoiceDesc) -> Result<(), OscError> {
    if desc.lane >= MAX_PCM_LANES {
        return Err(OscError::BadLane);
    }
    if desc.start_addr >= desc.end_addr
        || desc.loop_start < desc.start_addr
        || desc.loop_start > desc.end_addr
    {
        return Err(OscError::BadBounds);
    }
    if desc.is_eram {
        if desc.start_addr < ERAM_BUS_START || desc.end_addr > ERAM_BUS_END {
            return Err(OscError::BadAddress);
        }
    } else if desc.start_addr < WROM_BUS_START || desc.end_addr > WROM_BUS_END {
        return Err(OscError::BadAddress);
    }
    Ok(())
}

/// Pure `#![no_std]` `2^x` using integer/fraction split and 7th-order polynomial on `[-0.5, 0.5]`.
fn exp2_f64(x: f64) -> f64 {
    let k = if x >= 0.0 {
        (x + 0.5) as i32
    } else {
        (x - 0.5) as i32
    };
    let f = x - (k as f64);
    let ln2 = core::f64::consts::LN_2;
    let u = f * ln2;
    let poly = 1.0
        + u * (1.0
            + u * (0.5
                + u * ((1.0 / 6.0)
                    + u * ((1.0 / 24.0)
                        + u * ((1.0 / 120.0) + u * ((1.0 / 720.0) + u * (1.0 / 5040.0)))))));
    if k >= 0 {
        if k >= 31 {
            poly * ((1u64 << 31) as f64)
        } else {
            poly * ((1u32 << (k as u32)) as f64)
        }
    } else {
        let shift = (-k) as u32;
        if shift >= 31 {
            poly / ((1u64 << 31) as f64)
        } else {
            poly / ((1u32 << shift) as f64)
        }
    }
}

/// Convert pitch offset in millicents (`1_200_000` = +1 octave) and sample-rate ratio
/// to a 4.28 fixed-point phase increment (`0x1000_0000` = 1.0×).
pub fn pitch_millicents_to_rate_4_28(
    millicents: i32,
    sample_rate_hz: u32,
    root_rate_hz: u32,
) -> u32 {
    if sample_rate_hz == 0 || root_rate_hz == 0 {
        return RATE_UNITY_4_28;
    }
    let octaves = (millicents as f64) / 1_200_000.0;
    let ratio = ((root_rate_hz as f64) / (sample_rate_hz as f64)) * exp2_f64(octaves);
    let scaled = ratio * (RATE_UNITY_4_28 as f64) + 0.5;
    if scaled <= 1.0 {
        1
    } else if scaled >= (u32::MAX as f64) {
        u32::MAX
    } else {
        scaled as u32
    }
}

/// Build and validate a `PcmVoiceDesc` from a parsed `WpfRecord` + QSPI partition base.
pub fn wpf_to_pcm_desc(
    wpf: &WpfRecord,
    partition_base: u32,
    lane: u16,
    midi_note: u8,
    fine_cents: i16,
    gain_l: f32,
    gain_r: f32,
) -> Result<PcmVoiceDesc, OscError> {
    let base_addr = wpf.wave_bus_addr(partition_base).ok_or(OscError::BadAddress)?;
    let start_addr = base_addr.checked_add(wpf.wave_start).ok_or(OscError::BadBounds)?;
    let loop_start = base_addr.checked_add(wpf.loop_start).ok_or(OscError::BadBounds)?;
    let end_addr = base_addr.checked_add(wpf.wave_end).ok_or(OscError::BadBounds)?;

    let semitones = (midi_note as i32) - (wpf.root_key as i32);
    let millicents = semitones * 100_000 + ((fine_cents as i32) + (wpf.fine_tune_1 as i32)) * 1_000;
    let pitch_4_28 =
        pitch_millicents_to_rate_4_28(millicents, DEFAULT_SAMPLE_RATE_HZ, DEFAULT_SAMPLE_RATE_HZ);

    let loop_mode = match wpf.dsp_ctrl & 0x3 {
        1 => LoopMode::Forward,
        2 => LoopMode::PingPong,
        3 => LoopMode::Reverse,
        _ => LoopMode::OneShot,
    };

    let is_eram = start_addr <= ERAM_BUS_END;
    let desc = PcmVoiceDesc {
        lane,
        start_addr,
        loop_start,
        end_addr,
        pitch_4_28,
        gain_l,
        gain_r,
        loop_mode,
        is_eram,
    };
    validate_pcm_desc(&desc)?;
    Ok(desc)
}

/// PolyBLEP residual for band-limited VA / SuperSAW discontinuity suppression.
#[inline]
pub fn polyblep(t: f32, dt: f32) -> f32 {
    if dt <= 0.0 {
        return 0.0;
    }
    if t < dt {
        let u = t / dt;
        u + u - u * u - 1.0
    } else if t > 1.0 - dt {
        let u = (t - 1.0) / dt;
        u * u + u + u + 1.0
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_wpf() -> WpfRecord {
        WpfRecord {
            dsp_ctrl: 1,
            wave_start: 0x1000,
            loop_start: 0x1400,
            wave_end: 0x2000,
            rom_bank: 0,
            root_key: 60,
            gain: 0x400,
            dsp_param: 0,
            fine_tune_1: 0,
            fine_tune_2: 0,
            reserved_1c: 0,
            reserved_20: 0,
        }
    }

    #[test]
    fn pcm_desc_bounds_validation() {
        let good = PcmVoiceDesc {
            lane: 0,
            start_addr: WROM_BUS_START + 0x1000,
            loop_start: WROM_BUS_START + 0x1400,
            end_addr: WROM_BUS_START + 0x2000,
            pitch_4_28: RATE_UNITY_4_28,
            gain_l: 1.0,
            gain_r: 1.0,
            loop_mode: LoopMode::Forward,
            is_eram: false,
        };
        assert_eq!(validate_pcm_desc(&good), Ok(()));

        let bad_lane = PcmVoiceDesc { lane: 128, ..good };
        assert_eq!(validate_pcm_desc(&bad_lane), Err(OscError::BadLane));

        let bad_bounds = PcmVoiceDesc {
            end_addr: good.start_addr,
            ..good
        };
        assert_eq!(validate_pcm_desc(&bad_bounds), Err(OscError::BadBounds));

        let bad_addr = PcmVoiceDesc {
            start_addr: 0x0500_0000,
            loop_start: 0x0500_0100,
            end_addr: 0x0500_0200,
            is_eram: true,
            ..good
        };
        assert_eq!(validate_pcm_desc(&bad_addr), Err(OscError::BadAddress));
    }

    #[test]
    fn pitch_millicents_4_28_accuracy() {
        assert_eq!(
            pitch_millicents_to_rate_4_28(0, 44_100, 44_100),
            0x1000_0000
        );
        assert_eq!(
            pitch_millicents_to_rate_4_28(1_200_000, 44_100, 44_100),
            0x2000_0000
        );
        assert_eq!(
            pitch_millicents_to_rate_4_28(-1_200_000, 44_100, 44_100),
            0x0800_0000
        );
        let seventh = pitch_millicents_to_rate_4_28(700_000, 44_100, 44_100);
        // 2^(7/12) ~= 1.498307 -> ~0x17F9_1000
        assert!((seventh as i64 - 0x17F9_10D7i64).abs() < 0x100);
    }

    #[test]
    fn wpf_to_pcm_desc_conversion() {
        let wpf = sample_wpf();
        let desc = wpf_to_pcm_desc(&wpf, WROM_BUS_START, 3, 72, 0, 0.8, 0.8).unwrap();
        assert_eq!(desc.lane, 3);
        assert_eq!(desc.start_addr, WROM_BUS_START + 0x1000);
        assert_eq!(desc.loop_start, WROM_BUS_START + 0x1400);
        assert_eq!(desc.end_addr, WROM_BUS_START + 0x2000);
        assert_eq!(desc.pitch_4_28, 0x2000_0000);
        assert_eq!(desc.loop_mode, LoopMode::Forward);
    }

    #[test]
    fn polyblep_bounds() {
        assert!((polyblep(0.0, 0.01) + 1.0).abs() < 1e-5);
        assert_eq!(polyblep(0.5, 0.01), 0.0);
    }
}

//! Task G4.7 — Pure `#![no_std]` Audio Routing Table Builder & Insert-Rule Validator.
//!
//! Zero `unsafe`, zero MMIO. Models:
//! - Track-to-track `Insert` matrix (v1.71 rules: cannot insert into Track 1; cannot insert
//!   from a higher-numbered or same track; `PC IN` L/R/LR insert)
//! - `PC IN` level / pan / delay send / reverb send
//! - `USBMix` (`PreTfx` / `PostTfx`) + per-track stem outputs + `D.USB Mixout` scalar
//! - `MetPos` (`Mixout`, `PreTfx`, `PostTfx`) routing to Mix Out, Phones, and TFX
//! - `PhonesMode` (`Mix`, `Cue`)

use crate::synth_state::{MetPosMode, TrackMix, UsbMixPos, NUM_TRACKS};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InsertSource {
    Off,
    PcInLR,
    PcInL,
    PcInR,
    Track(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InsertError {
    TrackOutOfRange,
    CannotInsertIntoTrack1,
    SourceTrackOutOfRange,
    CannotInsertFromHigherOrSameTrack,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PcInConfig {
    pub level: u8,
    pub pan: i8,
    pub dly_send: u8,
    pub rev_send: u8,
}

impl PcInConfig {
    pub const fn new() -> Self {
        Self {
            level: 100,
            pan: 0,
            dly_send: 0,
            rev_send: 0,
        }
    }
}

impl Default for PcInConfig {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum PhonesMode {
    Mix = 0,
    Cue = 1,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoutingConfig {
    pub track_mix: [TrackMix; NUM_TRACKS],
    pub track_cue: [bool; NUM_TRACKS],
    pub inserts: [InsertSource; NUM_TRACKS],
    pub pc_in: PcInConfig,
    pub usb_mix_pos: UsbMixPos,
    pub d_usb_mixout: u8,
    pub met_pos: MetPosMode,
    pub met_level: u8,
    pub phones_mode: PhonesMode,
    pub master_level: u8,
}

impl RoutingConfig {
    pub const fn new() -> Self {
        Self {
            track_mix: [TrackMix::new(); NUM_TRACKS],
            track_cue: [false; NUM_TRACKS],
            inserts: [InsertSource::Off; NUM_TRACKS],
            pc_in: PcInConfig::new(),
            usb_mix_pos: UsbMixPos::PostTfx,
            d_usb_mixout: 100,
            met_pos: MetPosMode::Mixout,
            met_level: 80,
            phones_mode: PhonesMode::Mix,
            master_level: 100,
        }
    }

    pub fn validate_insert(dst_track: usize, src: InsertSource) -> Result<(), InsertError> {
        if dst_track >= NUM_TRACKS {
            return Err(InsertError::TrackOutOfRange);
        }
        if matches!(src, InsertSource::Off) {
            return Ok(());
        }
        if dst_track == 0 {
            return Err(InsertError::CannotInsertIntoTrack1);
        }
        if let InsertSource::Track(src_track) = src {
            let s = src_track as usize;
            if s >= NUM_TRACKS {
                return Err(InsertError::SourceTrackOutOfRange);
            }
            if s >= dst_track {
                return Err(InsertError::CannotInsertFromHigherOrSameTrack);
            }
        }
        Ok(())
    }

    pub fn set_insert(&mut self, dst_track: usize, src: InsertSource) -> Result<(), InsertError> {
        Self::validate_insert(dst_track, src)?;
        self.inserts[dst_track] = src;
        Ok(())
    }

    pub fn validate_all(&self) -> Result<(), InsertError> {
        let mut t = 0;
        while t < NUM_TRACKS {
            Self::validate_insert(t, self.inserts[t])?;
            t += 1;
        }
        Ok(())
    }

    pub fn build_plan(&self) -> RoutingPlan {
        let mut any_solo = false;
        let mut t = 0;
        while t < NUM_TRACKS {
            if self.track_mix[t].solo {
                any_solo = true;
                break;
            }
            t += 1;
        }

        let master_gain = midi_quad_gain(self.master_level);
        let mut tracks = [TrackRouteGains::ZERO; NUM_TRACKS];

        let mut i = 0;
        while i < NUM_TRACKS {
            let m = &self.track_mix[i];
            let audible = if any_solo { m.solo } else { !m.mute };
            let fader = if audible { midi_quad_gain(m.level) } else { 0.0 };
            let (pan_l, pan_r) = pan_gains(m.pan);

            let (ins_track, ins_pc_l, ins_pc_r) = match self.inserts[i] {
                InsertSource::Off => (None, 0.0, 0.0),
                InsertSource::PcInLR => (None, 1.0, 1.0),
                InsertSource::PcInL => (None, 1.0, 0.0),
                InsertSource::PcInR => (None, 0.0, 1.0),
                InsertSource::Track(s) => (Some(s), 0.0, 0.0),
            };

            let cue_gain = if self.track_cue[i] {
                midi_quad_gain(m.level)
            } else {
                0.0
            };

            tracks[i] = TrackRouteGains {
                dry_l: fader * pan_l,
                dry_r: fader * pan_r,
                dly_send: fader * midi_lin_gain(m.delay_send),
                rev_send: fader * midi_lin_gain(m.reverb_send),
                cue_l: cue_gain * pan_l,
                cue_r: cue_gain * pan_r,
                usb_stem_l: fader * pan_l,
                usb_stem_r: fader * pan_r,
                insert_from_track: ins_track,
                insert_pc_l: ins_pc_l,
                insert_pc_r: ins_pc_r,
            };
            i += 1;
        }

        let pc_fader = midi_quad_gain(self.pc_in.level);
        let (pc_pan_l, pc_pan_r) = pan_gains(self.pc_in.pan);
        let met_g = midi_quad_gain(self.met_level);
        let (met_to_mixout, met_to_phones, met_to_tfx) = match self.met_pos {
            MetPosMode::Mixout => (met_g, met_g, 0.0),
            MetPosMode::PreTfx => (met_g, met_g, met_g),
            MetPosMode::PostTfx => (met_g, met_g, 0.0),
        };

        RoutingPlan {
            tracks,
            pc_in_l: pc_fader * pc_pan_l,
            pc_in_r: pc_fader * pc_pan_r,
            pc_in_dly: pc_fader * midi_lin_gain(self.pc_in.dly_send),
            pc_in_rev: pc_fader * midi_lin_gain(self.pc_in.rev_send),
            usb_mix_pre_tfx: matches!(self.usb_mix_pos, UsbMixPos::PreTfx),
            d_usb_mixout_gain: midi_quad_gain(self.d_usb_mixout),
            met_to_mixout,
            met_to_phones,
            met_to_tfx,
            master_gain,
            phones_cue_only: matches!(self.phones_mode, PhonesMode::Cue),
        }
    }
}

impl Default for RoutingConfig {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrackRouteGains {
    pub dry_l: f32,
    pub dry_r: f32,
    pub dly_send: f32,
    pub rev_send: f32,
    pub cue_l: f32,
    pub cue_r: f32,
    pub usb_stem_l: f32,
    pub usb_stem_r: f32,
    pub insert_from_track: Option<u8>,
    pub insert_pc_l: f32,
    pub insert_pc_r: f32,
}

impl TrackRouteGains {
    pub const ZERO: Self = Self {
        dry_l: 0.0,
        dry_r: 0.0,
        dly_send: 0.0,
        rev_send: 0.0,
        cue_l: 0.0,
        cue_r: 0.0,
        usb_stem_l: 0.0,
        usb_stem_r: 0.0,
        insert_from_track: None,
        insert_pc_l: 0.0,
        insert_pc_r: 0.0,
    };
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoutingPlan {
    pub tracks: [TrackRouteGains; NUM_TRACKS],
    pub pc_in_l: f32,
    pub pc_in_r: f32,
    pub pc_in_dly: f32,
    pub pc_in_rev: f32,
    pub usb_mix_pre_tfx: bool,
    pub d_usb_mixout_gain: f32,
    pub met_to_mixout: f32,
    pub met_to_phones: f32,
    pub met_to_tfx: f32,
    pub master_gain: f32,
    pub phones_cue_only: bool,
}

impl RoutingPlan {
    /// Pack per-track L/R gains + PC IN into `DPC4[0..31]` for `dsp/dsp4_mix.rs`.
    ///
    /// Slot layout (4 tracks):
    /// - `0..=15`: track `t` gains `[dry_l, dry_r, dly_send, rev_send]` at `t * 4`
    /// - `16..=23`: track `t` input samples `[in_l, in_r]` at `16 + t * 2` (filled by audio path)
    /// - `24..=27`: `pc_in` `[pc_in_l, pc_in_r, pc_in_dly, pc_in_rev]`
    pub fn to_dsp4_mix_slots(&self, out: &mut [f32; 32]) {
        *out = [0.0; 32];
        let mut t = 0;
        while t < NUM_TRACKS && t < 4 {
            let base = t * 4;
            out[base] = self.tracks[t].dry_l;
            out[base + 1] = self.tracks[t].dry_r;
            out[base + 2] = self.tracks[t].dly_send;
            out[base + 3] = self.tracks[t].rev_send;
            t += 1;
        }
        out[24] = self.pc_in_l;
        out[25] = self.pc_in_r;
        out[26] = self.pc_in_dly;
        out[27] = self.pc_in_rev;
    }

    /// Pack master bus scalars into `DPC5[0..15]` for `dsp/master_bus.rs`.
    ///
    /// - `3`: `master_gain`
    /// - `4`: `d_usb_mixout_gain`
    /// - `5`: `met_to_mixout`
    /// - `6`: `pc_in_l`
    /// - `7`: `pc_in_r`
    pub fn to_master_bus_slots(&self, out: &mut [f32; 16]) {
        *out = [0.0; 16];
        out[2] = self.master_gain;
        out[3] = self.master_gain;
        out[4] = self.d_usb_mixout_gain;
        out[5] = self.met_to_mixout;
        out[6] = self.pc_in_l;
        out[7] = self.pc_in_r;
    }
}

#[inline]
fn midi_lin_gain(v: u8) -> f32 {
    (v.min(127) as f32) * (1.0 / 127.0)
}

#[inline]
fn midi_quad_gain(v: u8) -> f32 {
    let x = midi_lin_gain(v);
    x * x
}

#[inline]
fn pan_gains(pan: i8) -> (f32, f32) {
    let clamped = if pan < -64 {
        -64
    } else if pan > 63 {
        63
    } else {
        pan
    };
    let norm = (clamped as f32 + 64.0) * (1.0 / 127.0);
    (1.0 - norm, norm)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_rules_match_v171_constraints() {
        let mut cfg = RoutingConfig::new();
        assert_eq!(
            cfg.set_insert(0, InsertSource::PcInLR),
            Err(InsertError::CannotInsertIntoTrack1)
        );
        assert_eq!(
            cfg.set_insert(0, InsertSource::Track(0)),
            Err(InsertError::CannotInsertIntoTrack1)
        );
        assert_eq!(cfg.set_insert(0, InsertSource::Off), Ok(()));

        assert_eq!(cfg.set_insert(1, InsertSource::Track(0)), Ok(()));
        assert_eq!(cfg.set_insert(1, InsertSource::PcInL), Ok(()));
        assert_eq!(
            cfg.set_insert(1, InsertSource::Track(1)),
            Err(InsertError::CannotInsertFromHigherOrSameTrack)
        );
        assert_eq!(
            cfg.set_insert(1, InsertSource::Track(2)),
            Err(InsertError::CannotInsertFromHigherOrSameTrack)
        );
        assert_eq!(
            cfg.set_insert(3, InsertSource::Track(NUM_TRACKS as u8)),
            Err(InsertError::SourceTrackOutOfRange)
        );
        assert_eq!(cfg.set_insert(3, InsertSource::Track(2)), Ok(()));
        assert_eq!(cfg.validate_all(), Ok(()));
    }

    #[test]
    fn solo_mute_and_cue_gains() {
        let mut cfg = RoutingConfig::new();
        cfg.track_mix[0].level = 127;
        cfg.track_mix[1].level = 127;
        cfg.track_mix[1].solo = true;
        cfg.track_cue[0] = true;

        let plan = cfg.build_plan();
        assert_eq!(plan.tracks[0].dry_l, 0.0);
        assert!(plan.tracks[1].dry_l > 0.4);
        assert!(plan.tracks[0].cue_l > 0.4);
    }

    #[test]
    fn met_pos_and_usb_mix_slots() {
        let mut cfg = RoutingConfig::new();
        cfg.met_pos = MetPosMode::PreTfx;
        cfg.met_level = 127;
        cfg.usb_mix_pos = UsbMixPos::PreTfx;
        cfg.d_usb_mixout = 127;

        let plan = cfg.build_plan();
        assert!(plan.usb_mix_pre_tfx);
        assert!((plan.d_usb_mixout_gain - 1.0).abs() < 1e-6);
        assert!((plan.met_to_tfx - 1.0).abs() < 1e-6);
        assert!((plan.met_to_mixout - 1.0).abs() < 1e-6);

        let mut dpc4 = [0.0f32; 32];
        let mut dpc5 = [0.0f32; 16];
        plan.to_dsp4_mix_slots(&mut dpc4);
        plan.to_master_bus_slots(&mut dpc5);
        assert!((dpc5[4] - 1.0).abs() < 1e-6);
        assert!((dpc5[5] - 1.0).abs() < 1e-6);
    }
}

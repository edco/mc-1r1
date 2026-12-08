//! Task G4.7 — Core 1 Audio Routing & Mixer/Master-Bus Coefficient Driver.
//!
//! Consumes pure `RoutingConfig` / `RoutingPlan` from `mc1r1_shared::audio_routing`
//! and pushes ramped `ENV4`/`ENV5` & `DPC4`/`DPC5` coefficients via `DspDriver`.
//! Zero raw MMIO literals (all register accesses go through `DspDriver`).

#![allow(dead_code)]

use crate::dsp_runtime::DspDriver;
use mc1r1_shared::audio_routing::{InsertError, InsertSource, PcInConfig, PhonesMode, RoutingConfig, RoutingPlan};
use mc1r1_shared::synth_state::{MetPosMode, UsbMixPos, NUM_TRACKS};

pub struct RoutingDriver {
    pub config: RoutingConfig,
    pub plan: RoutingPlan,
    dirty: bool,
}

impl RoutingDriver {
    pub const fn new() -> Self {
        let config = RoutingConfig::new();
        // Const-compatible zeroed initial plan; `sync()` builds & pushes the real plan.
        let plan = RoutingPlan {
            tracks: [mc1r1_shared::audio_routing::TrackRouteGains::ZERO; NUM_TRACKS],
            pc_in_l: 0.0,
            pc_in_r: 0.0,
            pc_in_dly: 0.0,
            pc_in_rev: 0.0,
            usb_mix_pre_tfx: false,
            d_usb_mixout_gain: 0.0,
            met_to_mixout: 0.0,
            met_to_phones: 0.0,
            met_to_tfx: 0.0,
            master_gain: 0.0,
            phones_cue_only: false,
        };
        Self {
            config,
            plan,
            dirty: true,
        }
    }

    pub fn set_insert(&mut self, dst_track: usize, src: InsertSource) -> Result<(), InsertError> {
        self.config.set_insert(dst_track, src)?;
        self.dirty = true;
        Ok(())
    }

    pub fn set_pc_in(&mut self, pc_in: PcInConfig) {
        self.config.pc_in = pc_in;
        self.dirty = true;
    }

    pub fn set_usb_mix(&mut self, pos: UsbMixPos, d_usb_mixout: u8) {
        self.config.usb_mix_pos = pos;
        self.config.d_usb_mixout = d_usb_mixout.min(127);
        self.dirty = true;
    }

    pub fn set_met_pos(&mut self, pos: MetPosMode, level: u8) {
        self.config.met_pos = pos;
        self.config.met_level = level.min(127);
        self.dirty = true;
    }

    pub fn set_phones_mode(&mut self, mode: PhonesMode) {
        self.config.phones_mode = mode;
        self.dirty = true;
    }

    pub fn set_track_cue(&mut self, track: usize, cue: bool) {
        if track < NUM_TRACKS {
            self.config.track_cue[track] = cue;
            self.dirty = true;
        }
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// Recompute `RoutingPlan` if dirty and push ramped mixer/master-bus coefficients
    /// to DSP4 (`DPC4`/`ENV4`) and DSP5 (`DPC5`/`ENV5`).
    pub unsafe fn sync(&mut self, dsp: &DspDriver) {
        if !self.dirty {
            return;
        }
        self.plan = self.config.build_plan();
        self.dirty = false;

        let mut dpc4 = [0.0f32; 32];
        self.plan.to_dsp4_mix_slots(&mut dpc4);
        // Push track gains (slots 0..16) and PC IN gains (slots 24..28) via ramped ENV4 + DPC4.
        let mut i = 0usize;
        while i < 16 {
            dsp.write_coef_env(4, 0, i as u8, 0, 2, dpc4[i]);
            dsp.write_dpc(4, i as u16, dpc4[i]);
            i += 1;
        }
        let mut p = 24usize;
        while p < 28 {
            dsp.write_dpc(4, p as u16, dpc4[p]);
            p += 1;
        }

        let mut dpc5 = [0.0f32; 16];
        self.plan.to_master_bus_slots(&mut dpc5);
        let mut m = 2usize;
        while m < 8 {
            dsp.write_coef_env(5, 0, m as u8, 0, 2, dpc5[m]);
            dsp.write_dpc(5, m as u16, dpc5[m]);
            m += 1;
        }
    }
}

//! 16-Pad Scatter State Machine (Ver. 1.80, `#![no_std]`, zero `unsafe`).
//!
//! Vendor oracles (`App1_Main_decrypted.bin`):
//! - `MsgCmdDispatchSvc` (`0x6001_DA18` case `0x25`): external MIDI notes `60..=75` & last-pad-wins release.
//! - `InitScatterPage` (`0x6009_ECC8`), `DrawScatterStatusLine` (`0x6009_EB84`).

use crate::synth_state::NUM_TRACKS;

pub const SCATTER_PADS: usize = 16;
pub const SCATTER_STEPS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScatterPos {
    Pc,
    Track(u8),
    MixOut,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScatterBtnMode {
    Momentary,
    Alternate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScatterGrain {
    Default,
    Fixed(u8),
    Random(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScatterGlobal {
    pub position: ScatterPos,
    pub split: u8,
    pub loop_hold: bool,
    pub scale: u8,
    pub length: u8,
    pub measure: u8,
    pub mode: ScatterBtnMode,
    pub mfx1_on: bool,
    pub mfx2_on: bool,
}

impl Default for ScatterGlobal {
    fn default() -> Self {
        Self {
            position: ScatterPos::MixOut,
            split: 16,
            loop_hold: false,
            scale: 1,
            length: 16,
            measure: 1,
            mode: ScatterBtnMode::Momentary,
            mfx1_on: false,
            mfx2_on: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScatterStepParam {
    pub color: u8,
    pub mask: bool,
    pub size: u8,
    pub mute: bool,
    pub reverse: bool,
    pub retrig: u8,
    pub retrig_glide: i8,
    pub hold: u8,
    pub chromatic: i8,
    pub pitch_fine: i8,
    pub pitch_bend: u16,
    pub pitch_glide: i16,
    pub pan: i16,
    pub pan_glide: i8,
    pub level: u8,
    pub level_glide: i16,
    pub mfx1_send: u8,
    pub mfx2_send: u8,
    pub dry_level: u8,
    pub attack_ms: u16,
    pub decay_ms: u16,
    pub grain: ScatterGrain,
    pub quantize: u8,
    pub pos_override: Option<ScatterPos>,
}

impl Default for ScatterStepParam {
    fn default() -> Self {
        Self::new()
    }
}

impl ScatterStepParam {
    pub const fn new() -> Self {
        Self {
            color: 0,
            mask: false,
            size: 1,
            mute: false,
            reverse: false,
            retrig: 1,
            retrig_glide: 0,
            hold: 0,
            chromatic: 0,
            pitch_fine: 0,
            pitch_bend: 100,
            pitch_glide: 0,
            pan: 0,
            pan_glide: 0,
            level: 255,
            level_glide: 0,
            mfx1_send: 0,
            mfx2_send: 0,
            dry_level: 255,
            attack_ms: 0,
            decay_ms: 0,
            grain: ScatterGrain::Default,
            quantize: 0,
            pos_override: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScatterPad {
    pub steps: [ScatterStepParam; SCATTER_STEPS],
}

impl Default for ScatterPad {
    fn default() -> Self {
        Self::new()
    }
}

impl ScatterPad {
    pub const fn new() -> Self {
        Self {
            steps: [ScatterStepParam::new(); SCATTER_STEPS],
        }
    }
}

/// Per-step slice schedule handed across the Core 0 → Core 1 DSP boundary.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScatterSliceAction {
    pub pad: u8,
    pub step: u8,
    pub bus: ScatterPos,
    pub slice_idx: u8,
    pub mute: bool,
    pub reverse: bool,
    pub retrig: u8,
    pub pitch_semi: f32,
    pub pan: i16,
    pub dry_level: u8,
    pub mfx1_send: u8,
    pub mfx2_send: u8,
    pub attack_ms: u16,
    pub decay_ms: u16,
    pub track_mask: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScatterEngine {
    pub global: ScatterGlobal,
    pub pads: [ScatterPad; SCATTER_PADS],
    pub active_pad: Option<u8>,
    pub queued_pad: Option<u8>,
    pub seq_on: bool,
    pub step: u8,
    pub hold_remaining: u8,
    pub mask_remaining: u8,
    rng: u32,
}

impl Default for ScatterEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl ScatterEngine {
    pub const fn new() -> Self {
        Self {
            global: ScatterGlobal {
                position: ScatterPos::MixOut,
                split: 16,
                loop_hold: false,
                scale: 1,
                length: 16,
                measure: 1,
                mode: ScatterBtnMode::Momentary,
                mfx1_on: false,
                mfx2_on: false,
            },
            pads: [ScatterPad::new(); SCATTER_PADS],
            active_pad: None,
            queued_pad: None,
            seq_on: false,
            step: 0,
            hold_remaining: 0,
            mask_remaining: 0,
            rng: 0xACE1_1337,
        }
    }

    #[inline]
    fn next_rng(&mut self) -> u32 {
        self.rng = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
        self.rng
    }

    pub fn pad_press(&mut self, pad: u8, current_step: u8) {
        if (pad as usize) >= SCATTER_PADS {
            return;
        }
        match self.global.mode {
            ScatterBtnMode::Momentary => {
                let q = self.pads[pad as usize].steps[(current_step as usize) % SCATTER_STEPS].quantize;
                if q > 0 {
                    self.queued_pad = Some(pad);
                } else {
                    self.active_pad = Some(pad);
                    self.queued_pad = None;
                }
            }
            ScatterBtnMode::Alternate => {
                if self.active_pad == Some(pad) {
                    self.active_pad = None;
                } else {
                    self.active_pad = Some(pad);
                }
            }
        }
    }

    pub fn pad_release(&mut self, pad: u8) {
        if self.global.mode == ScatterBtnMode::Momentary {
            if self.active_pad == Some(pad) {
                self.active_pad = None;
            }
            if self.queued_pad == Some(pad) {
                self.queued_pad = None;
            }
        }
    }

    /// External MIDI Scatter (`MsgCmdDispatchSvc` case `0x25`): notes `60..=75`, last-pad-wins release.
    pub fn midi_note(&mut self, note: u8, vel: u8, rx_scatter_on: bool, current_step: u8) {
        if !rx_scatter_on || !(60..=75).contains(&note) {
            return;
        }
        let pad = note - 60;
        if vel > 0 {
            self.active_pad = Some(pad);
            self.queued_pad = None;
            self.step = current_step % SCATTER_STEPS as u8;
        } else if self.active_pad == Some(pad) {
            self.active_pad = None;
        }
    }

    pub fn tick_step(&mut self, step_in_bar: u8) -> Option<ScatterSliceAction> {
        let len = self.global.length.clamp(1, 16);
        let s_idx = step_in_bar % len;
        self.step = s_idx;

        if let Some(qpad) = self.queued_pad {
            let q = self.pads[qpad as usize].steps[s_idx as usize].quantize;
            if q == 0 || (step_in_bar % q) == 0 {
                self.active_pad = Some(qpad);
                self.queued_pad = None;
            }
        }

        let pad = self.active_pad?;
        let param = self.pads[pad as usize].steps[s_idx as usize];

        if param.mask && self.mask_remaining == 0 {
            self.mask_remaining = param.size.max(1);
        }
        let masked = self.mask_remaining > 0;
        if self.mask_remaining > 0 {
            self.mask_remaining -= 1;
        }

        if param.hold > 0 && self.hold_remaining == 0 {
            self.hold_remaining = param.hold;
        }
        if self.hold_remaining > 0 {
            self.hold_remaining -= 1;
        }

        let slice_idx = match param.grain {
            ScatterGrain::Default => s_idx,
            ScatterGrain::Fixed(f) => f.saturating_sub(1) % 16,
            ScatterGrain::Random(r) => {
                let stride = r.clamp(1, 8) as usize;
                let count = (16 + stride - 1) / stride;
                let pick = (self.next_rng() as usize) % count;
                (pick * stride) as u8
            }
        };

        let bus = param.pos_override.unwrap_or(self.global.position);
        let track_mask = match bus {
            ScatterPos::Track(t) if (t as usize) < NUM_TRACKS => 1u32 << t,
            ScatterPos::MixOut => (1u32 << NUM_TRACKS) - 1,
            _ => 0,
        };

        Some(ScatterSliceAction {
            pad,
            step: s_idx,
            bus,
            slice_idx,
            mute: param.mute || masked,
            reverse: param.reverse,
            retrig: param.retrig.max(1),
            pitch_semi: (param.chromatic as f32) + (param.pitch_fine as f32) * 0.01,
            pan: param.pan,
            dry_level: param.dry_level,
            mfx1_send: if self.global.mfx1_on { param.mfx1_send } else { 0 },
            mfx2_send: if self.global.mfx2_on { param.mfx2_send } else { 0 },
            attack_ms: param.attack_ms,
            decay_ms: param.decay_ms,
            track_mask,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn midi_last_pad_wins_release_guard() {
        let mut sc = ScatterEngine::new();
        sc.midi_note(60, 100, true, 0);
        assert_eq!(sc.active_pad, Some(0));
        sc.midi_note(61, 100, true, 1);
        assert_eq!(sc.active_pad, Some(1));
        // Releasing note 60 must NOT cancel pad 1!
        sc.midi_note(60, 0, true, 2);
        assert_eq!(sc.active_pad, Some(1));
        sc.midi_note(61, 0, true, 3);
        assert_eq!(sc.active_pad, None);
    }

    #[test]
    fn quantize_mask_pos_override_and_random_grain() {
        let mut sc = ScatterEngine::new();
        sc.pads[0].steps[1].quantize = 4;
        sc.pads[0].steps[2].quantize = 4;
        sc.pads[0].steps[4].pos_override = Some(ScatterPos::Track(2));
        sc.pads[0].steps[4].grain = ScatterGrain::Random(4); // {0, 4, 8, 12}
        sc.pads[0].steps[4].mask = true;

        sc.pad_press(0, 1);
        assert_eq!(sc.active_pad, None);
        assert_eq!(sc.tick_step(2), None);
        let act = sc.tick_step(4).unwrap();
        assert_eq!(act.bus, ScatterPos::Track(2));
        assert!(act.mute);
        assert_eq!(act.slice_idx % 4, 0);
    }
}

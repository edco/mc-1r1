//! Task 4.4 — Pure `#![no_std]` 88-Key Drum Kit Resolver & 6-Bus `KCMP` Coefficients.
//!
//! Zero `unsafe`, zero MMIO. Host-tested against `KitSlotLoadGate` (`0x0111_0972`),
//! `PatchDspProgLaneWrite` (`0x0110_A106`), and `CFspRCompCOMP2CH1BAND` (`0x612B_F2B3`).

use crate::wave_table::{effective_spf_r, InstRecord};
use crate::zencore_fmt::{
    KitComp, PartialEq3, ZenKit, KIT_FIRST_MIDI_NOTE, KIT_NUM_KEYS,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrumPartialPlan {
    pub partial_idx: u8,
    pub wave_src: u8,
    pub wave_bank: i16,
    pub wave_num_l: i16,
    pub wave_num_r: Option<u16>,
    pub gain: f32,
    pub pitch_millicents: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrumHitPlan {
    pub key_idx: u8,
    pub mute_group: u8,
    pub comp_bus: Option<u8>,
    pub partials: [Option<DrumPartialPlan>; 4],
    pub eq: PartialEq3,
    pub pan: f32,
    pub rev_send: f32,
    pub dly_send: f32,
    pub to_mfx: bool,
}

#[inline]
fn curve127(v: u8) -> f32 {
    let x = (v.min(127) as f32) / 127.0;
    x * x
}

#[inline]
fn vel_xfade_gain(vel: u8, lo: u8, hi: u8, fade_lo: u8, fade_hi: u8) -> f32 {
    if vel < lo {
        if fade_lo == 0 || vel + fade_lo < lo {
            return 0.0;
        }
        let dist = lo - vel;
        return 1.0 - (dist as f32) / (fade_lo as f32);
    }
    if vel > hi {
        if fade_hi == 0 || vel > hi.saturating_add(fade_hi) {
            return 0.0;
        }
        let dist = vel - hi;
        return 1.0 - (dist as f32) / (fade_hi as f32);
    }
    1.0
}

/// Resolve an 88-key Drum Kit hit (`21..=108`) into up to 4 active partial plans.
pub fn resolve_drum_hit(
    kit: &ZenKit,
    inst: &InstRecord,
    note: u8,
    vel: u8,
) -> Option<DrumHitPlan> {
    if note < KIT_FIRST_MIDI_NOTE || note >= KIT_FIRST_MIDI_NOTE + (KIT_NUM_KEYS as u8) {
        return None;
    }
    let key_idx = note - KIT_FIRST_MIDI_NOTE;
    let slot = &kit.keys[key_idx as usize];
    if slot.inst_num == 0 && slot.inst_gtype == 0 {
        return None;
    }

    let kit_gain = curve127(kit.cmn.level);
    let vel_sq = curve127(vel);
    let inst_gain = curve127(inst.inst_level);
    let key_gain = curve127(slot.level);
    let base_gain = kit_gain * vel_sq * inst_gain * key_gain;

    let mut partials: [Option<DrumPartialPlan>; 4] = [None; 4];
    for (idx, p) in inst.partials.iter().enumerate() {
        if p.enable == 0 {
            continue;
        }
        let xfade = if inst.vel_range_sw != 0 {
            vel_xfade_gain(
                vel,
                p.vel_lower,
                p.vel_upper,
                p.vel_fade_lower,
                p.vel_fade_upper,
            )
        } else {
            1.0
        };
        if xfade <= 0.0 {
            continue;
        }
        // `wave_gain` in -3..=+2 (6 dB steps relative to 0 -> 1.0)
        let wg_steps = (p.wave_gain as i32).clamp(-3, 2);
        let wg_scale = match wg_steps {
            -3 => 0.125,
            -2 => 0.25,
            -1 => 0.5,
            0 => 1.0,
            1 => 2.0,
            _ => 4.0,
        };
        let gain = base_gain * xfade * curve127(p.level) * wg_scale;
        let coarse = (slot.key_ofst as i32) + (inst.coarse_tune as i32) + (p.coarse_tune as i32);
        let fine =
            (slot.pit_fine_ofst as i32) + (inst.fine_tune as i32) + (p.fine_tune as i32);
        let pitch_millicents = coarse * 100_000 + fine * 1_000;
        partials[idx] = Some(DrumPartialPlan {
            partial_idx: idx as u8,
            wave_src: p.wave_src,
            wave_bank: p.wave_bank,
            wave_num_l: p.wave_num_l,
            wave_num_r: effective_spf_r(p.wave_bank, p.wave_num_r),
            gain,
            pitch_millicents,
        });
    }

    // `out_asgn`: 0 = DRY, 1 = MFX, 2..=7 = COMP1..6
    let comp_bus = if (2..=7).contains(&slot.out_asgn) {
        Some(slot.out_asgn - 2)
    } else {
        None
    };

    Some(DrumHitPlan {
        key_idx,
        mute_group: slot.mute_grp,
        comp_bus,
        partials,
        eq: kit.eqs[key_idx as usize],
        pan: ((slot.pan as f32) / 64.0).clamp(-1.0, 1.0),
        rev_send: (slot.rev_send.min(127) as f32) / 127.0,
        dly_send: (slot.cho_send.min(127) as f32) / 127.0,
        to_mfx: slot.out_asgn == 1,
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Comp1BandCoeffs {
    pub active: bool,
    pub atk_alpha: f32,
    pub rel_alpha: f32,
    pub thresh_db: f32,
    pub slope: f32,
    pub knee_db: f32,
    pub makeup_lin: f32,
}

/// Compute 1-band compressor DSP coefficients from a `KCMP` block (`44.1 kHz`).
pub fn comp_coeffs_from_kcmp(c: &KitComp) -> Comp1BandCoeffs {
    if c.sw == 0 {
        return Comp1BandCoeffs {
            active: false,
            atk_alpha: 0.0,
            rel_alpha: 0.0,
            thresh_db: 0.0,
            slope: 0.0,
            knee_db: 0.0,
            makeup_lin: 1.0,
        };
    }
    let atk_ms = (c.attack.max(1) as f32) * 0.5;
    let rel_ms = (c.release.max(1) as f32) * 5.0;
    let atk_alpha = 1.0 / (1.0 + atk_ms * 44.1);
    let rel_alpha = 1.0 / (1.0 + rel_ms * 44.1);
    let ratio = match c.ratio {
        0 => 1.0,
        1 => 2.0,
        2 => 3.0,
        3 => 4.0,
        4 => 8.0,
        5 => 16.0,
        6 => 32.0,
        _ => 1000.0,
    };
    let post_db = (c.post_gain as f32) * 0.5;
    // 10^(db/20) ~= 1 + x + x^2/2 for small post_db, clamped
    let x = (post_db * 0.11512925).clamp(-4.0, 4.0);
    let makeup_lin = (1.0 + x * (1.0 + x * (0.5 + x * (1.0 / 6.0)))).max(0.05);
    Comp1BandCoeffs {
        active: true,
        atk_alpha,
        rel_alpha,
        thresh_db: (c.threshold as f32).clamp(-60.0, 0.0),
        slope: 1.0 - 1.0 / ratio,
        knee_db: (c.knee as f32).clamp(0.0, 30.0),
        makeup_lin,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wave_table::InstPartial;

    fn empty_partial() -> InstPartial {
        InstPartial {
            enable: 0,
            wave_src: 0,
            wave_bank: 0,
            wave_num_l: 0,
            wave_num_r: 0,
            wave_gain: 0,
            wave_flags: [0; 3],
            coarse_tune: 0,
            fine_tune: 0,
            tune_pan: [0; 3],
            level: 127,
            env_filter_ofst: [0; 6],
            vel_lower: 1,
            vel_upper: 127,
            vel_fade_lower: 0,
            vel_fade_upper: 0,
        }
    }

    #[test]
    fn drum_kit_mute_group_and_vel_layers() {
        let mut kit = ZenKit::default();
        // Key 42 (closed hi-hat) -> key_idx 21, mute_grp 1, out_asgn 2 (COMP1)
        let idx = (42 - KIT_FIRST_MIDI_NOTE) as usize;
        kit.keys[idx].inst_num = 10;
        kit.keys[idx].mute_grp = 1;
        kit.keys[idx].out_asgn = 2;

        let mut inst = InstRecord {
            name: *b"ClosedHat       ",
            category: 0,
            inst_level: 127,
            coarse_tune: 0,
            fine_tune: 0,
            common_params: [0; 6],
            vel_range_sw: 1,
            pad_1b: 0,
            partials: [empty_partial(); 4],
            synth_params: [0; 76],
        };
        inst.partials[0].enable = 1;
        inst.partials[0].vel_lower = 1;
        inst.partials[0].vel_upper = 90;
        inst.partials[0].vel_fade_upper = 20;
        inst.partials[1].enable = 1;
        inst.partials[1].vel_lower = 80;
        inst.partials[1].vel_upper = 127;
        inst.partials[1].vel_fade_lower = 20;

        // Out-of-range MIDI note ignored.
        assert!(resolve_drum_hit(&kit, &inst, 20, 100).is_none());
        assert!(resolve_drum_hit(&kit, &inst, 109, 100).is_none());

        let hit = resolve_drum_hit(&kit, &inst, 42, 85).unwrap();
        assert_eq!(hit.mute_group, 1);
        assert_eq!(hit.comp_bus, Some(0));
        assert!(hit.partials[0].is_some());
        assert!(hit.partials[1].is_some());
        assert!(hit.partials[2].is_none());
    }
}

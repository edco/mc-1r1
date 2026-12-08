//! Task 4.6 / G4.7 / G9.3 — Master Bus (TFX + USB/PC-IN/MetPos + Soft Limiter) for BMC DSP5.
//!
//! `DPC5` contract:
//! - `0`: dry stereo bus sample
//! - `1`: Total FX (TFX) wet return sample
//! - `2`: `USB IN-MIX` audio sample
//! - `3`: `master_gain`
//! - `4`: `d_usb_mixout_gain`
//! - `5`: `met_to_mixout`
//! - `6`: `pc_in_l` contribution
//! - `7`: `pc_in_r` contribution
//! - `8`: metronome click sample

#![no_std]
#![crate_type = "lib"]

extern "C" {
    static s1_param_desc_dpc: u8;
    fn s1_param_get(desc: *const u8, idx: i32) -> f32;
}

#[inline(always)]
fn dpc(slot: i32) -> f32 {
    unsafe { s1_param_get(&s1_param_desc_dpc, slot) }
}

#[no_mangle]
pub unsafe extern "C" fn s1_dsp_a() -> f32 {
    let dry = dpc(0);
    let tfx = dpc(1);
    let usb_in = dpc(2) * dpc(4);
    let met = dpc(8) * dpc(5);
    let pc = (dpc(6) + dpc(7)) * 0.5;
    let x = (dry + tfx + usb_in + met + pc) * dpc(3);
    if x > 0.99 {
        0.99
    } else if x < -0.99 {
        -0.99
    } else {
        x
    }
}

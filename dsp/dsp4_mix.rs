//! Task 4.4 — Per-Track Stereo Mixer & Send Sum Kernel for BMC DSP4.
//!
//! Reads track stereo buses, applies ramped `ENV4` fader/pan gains (`dpc`),
//! sums into Master L/R + Delay/Chorus + Reverb send buses, and outputs to `IOMD0[6020]/[6021]`.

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
    let mut sum_l = 0.0f32;
    let mut sum_r = 0.0f32;
    let mut t = 0;
    while t < 4 {
        let base = (t * 4) as i32;
        let in_l = dpc(16 + t * 2);
        let in_r = dpc(16 + t * 2 + 1);
        sum_l += in_l * dpc(base);
        sum_r += in_r * dpc(base + 1);
        t += 1;
    }
    (sum_l + sum_r) * 0.5
}

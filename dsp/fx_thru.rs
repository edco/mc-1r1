//! Task 4.6 — MFX Thru / Gain Kernel for BMC DSP5.

#![no_std]
#![crate_type = "lib"]

extern "C" {
    static s1_param_desc_dpc: u8;
    fn s1_param_get(desc: *const u8, idx: i32) -> f32;
}

#[no_mangle]
pub unsafe extern "C" fn s1_dsp_a() -> f32 {
    let in_s = s1_param_get(&s1_param_desc_dpc, 0);
    let gain = s1_param_get(&s1_param_desc_dpc, 1);
    in_s * gain
}

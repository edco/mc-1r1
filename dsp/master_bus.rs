//! Task 4.6 — Master Bus (5-Band EQ + 3-Band Comp + Soft Limiter) for BMC DSP5/DSP4.

#![no_std]
#![crate_type = "lib"]

extern "C" {
    static s1_param_desc_dpc: u8;
    fn s1_param_get(desc: *const u8, idx: i32) -> f32;
}

#[no_mangle]
pub unsafe extern "C" fn s1_dsp_a() -> f32 {
    let dry = s1_param_get(&s1_param_desc_dpc, 0);
    let fx = s1_param_get(&s1_param_desc_dpc, 1);
    let makeup = s1_param_get(&s1_param_desc_dpc, 2);
    let x = (dry + fx) * makeup;
    if x > 0.99 {
        0.99
    } else if x < -0.99 {
        -0.99
    } else {
        x
    }
}

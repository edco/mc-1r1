//! Task 4.4 / G4.7 / G9.3 — Per-Track + PC IN Stereo Mixer & Send Sum Kernel for BMC DSP4.
//!
//! `DPC4` contract:
//! - `0..=15`: track `t in 0..4` gains `[dry_l, dry_r, dly_send, rev_send]` at `t * 4`
//! - `16..=23`: track `t in 0..4` stereo inputs `[in_l, in_r]` at `16 + t * 2`
//! - `24..=27`: `PC IN` `[pc_in_l, pc_in_r, pc_in_dly, pc_in_rev]`
//! - `28..=29`: `PC IN` audio sample `[pc_l, pc_r]`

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
    let mut sum_l = dpc(16) * dpc(0)
        + dpc(18) * dpc(4)
        + dpc(20) * dpc(8)
        + dpc(22) * dpc(12)
        + dpc(28) * dpc(24);
    let mut sum_r = dpc(17) * dpc(1)
        + dpc(19) * dpc(5)
        + dpc(21) * dpc(9)
        + dpc(23) * dpc(13)
        + dpc(29) * dpc(25);

    let send_sum = dpc(16) * dpc(2)
        + dpc(17) * dpc(3)
        + dpc(18) * dpc(6)
        + dpc(19) * dpc(7)
        + dpc(20) * dpc(10)
        + dpc(21) * dpc(11)
        + dpc(22) * dpc(14)
        + dpc(23) * dpc(15)
        + dpc(28) * dpc(26)
        + dpc(29) * dpc(27);

    sum_l += send_sum * 0.25;
    sum_r += send_sum * 0.25;
    (sum_l + sum_r) * 0.5
}

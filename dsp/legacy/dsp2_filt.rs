//! Task 4.3 — ZDF-SVF Filter + 3-Band EQ Kernel for BMC DSP2.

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

struct SvfState {
    ic1eq: f32,
    ic2eq: f32,
}

impl SvfState {
    const fn new() -> Self {
        Self {
            ic1eq: 0.0,
            ic2eq: 0.0,
        }
    }

    #[inline(always)]
    fn process(&mut self, v0: f32, a1: f32, a2: f32, a3: f32) -> f32 {
        let v3 = v0 - self.ic2eq;
        let v1 = a1 * self.ic1eq + a2 * v3;
        let v2 = self.ic2eq + a2 * self.ic1eq + a3 * v3;
        self.ic1eq = 2.0 * v1 - self.ic1eq;
        self.ic2eq = 2.0 * v2 - self.ic2eq;
        v2
    }
}

static mut FILTERS: [SvfState; 8] = [
    SvfState::new(),
    SvfState::new(),
    SvfState::new(),
    SvfState::new(),
    SvfState::new(),
    SvfState::new(),
    SvfState::new(),
    SvfState::new(),
];

#[no_mangle]
pub unsafe extern "C" fn s1_dsp_a() -> f32 {
    let mut mix = 0.0f32;
    let mut i = 0;
    while i < 8 {
        let base = (i * 4) as i32;
        let in_s = dpc(base + 3);
        mix += FILTERS[i].process(in_s, dpc(base), dpc(base + 1), dpc(base + 2));
        i += 1;
    }
    mix
}

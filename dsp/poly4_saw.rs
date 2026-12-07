//! Clean-room 4-voice polyphonic sawtooth oscillator for the MC-101 BMC DSP4.
//!
//! Compiled at build time by `mc-1r1/tools/build_dsp.py` via:
//! `rustc --emit=llvm-ir` -> `s1cc` (LLVM-19 IR lowering) -> `dspsched.py` -> `asm.py`.
//!
//! Live `DPC4` IEEE-754 parameter contract (`0x4112_4000`, ISA `A000..A007`):
//! - `dpc(2 * v)`     = voice `v` phase step (`2.0 * freq_hz / 44_100.0`)
//! - `dpc(2 * v + 1)` = voice `v` gain (`0.0` = muted, `0.0..=0.25`)
//!
//! Outputs stereo sum to `IOMD0[6020]` / `IOMD0[6021]` (`0x4113_C080` / `84`).

#![no_std]
#![crate_type = "lib"]

extern "C" {
    static s1_param_desc_dpc: u8;
    fn s1_wrap(x: f32) -> f32;
    fn s1_param_get(desc: *const u8, idx: i32) -> f32;
}

/// Read a live IEEE-754 float from `DPC4[A000 + slot]` (`0x4112_4000 + 4 * slot`).
#[inline(always)]
fn dpc(slot: i32) -> f32 {
    unsafe { s1_param_get(&s1_param_desc_dpc, slot) }
}

struct SawVoice {
    phase: f32,
}

impl SawVoice {
    #[inline(always)]
    fn tick(&mut self, inc: f32, gain: f32) -> f32 {
        self.phase = unsafe { s1_wrap(self.phase + inc) };
        self.phase * gain
    }
}

static mut VOICES: [SawVoice; 4] = [
    SawVoice { phase: 0.0 },
    SawVoice { phase: 0.0 },
    SawVoice { phase: 0.0 },
    SawVoice { phase: 0.0 },
];

#[no_mangle]
pub unsafe extern "C" fn s1_dsp_a() -> f32 {
    let mut mix = 0.0f32;
    for v in 0..4 {
        let inc = dpc((v * 2) as i32);
        let gain = dpc((v * 2 + 1) as i32);
        mix += VOICES[v].tick(inc, gain);
    }
    mix
}

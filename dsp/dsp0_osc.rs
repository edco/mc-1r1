//! Task 4.2 — Clean-room VA / SuperSAW / Noise Oscillator Kernel for BMC DSP0.
//!
//! `DPC0` parameter contract per voice `v in 0..8` (`slot = v * 4`):
//! - `dpc(v * 4 + 0)`: phase increment (`freq_hz / 44_100.0`)
//! - `dpc(v * 4 + 1)`: waveform (`0 = Saw`, `1 = Pulse/PWM`, `2 = Tri`, `3 = SuperSAW`, `4 = Noise`)
//! - `dpc(v * 4 + 2)`: pulse width / SuperSAW detune (`0.0..=1.0`)
//! - `dpc(v * 4 + 3)`: output gain (`0.0..=1.0`)

#![no_std]
#![crate_type = "lib"]

extern "C" {
    static s1_param_desc_dpc: u8;
    fn s1_wrap(x: f32) -> f32;
    fn s1_param_get(desc: *const u8, idx: i32) -> f32;
}

#[inline(always)]
fn dpc(slot: i32) -> f32 {
    unsafe { s1_param_get(&s1_param_desc_dpc, slot) }
}

struct VaVoice {
    phase: f32,
    supersaw_phases: [f32; 6],
    lfsr: u32,
}

impl VaVoice {
    const fn new() -> Self {
        Self {
            phase: 0.0,
            supersaw_phases: [0.0; 6],
            lfsr: 0xACE1_1337,
        }
    }

    #[inline(always)]
    fn next_noise(&mut self) -> f32 {
        let bit = ((self.lfsr >> 0) ^ (self.lfsr >> 2) ^ (self.lfsr >> 3) ^ (self.lfsr >> 5)) & 1;
        self.lfsr = (self.lfsr >> 1) | (bit << 31);
        ((self.lfsr & 0xFFFF) as f32) * (1.0 / 32768.0) - 1.0
    }

    #[inline(always)]
    fn tick(&mut self, inc: f32, wave_f: f32, shape: f32, gain: f32) -> f32 {
        if gain <= 0.0 {
            return 0.0;
        }
        self.phase = unsafe { s1_wrap(self.phase + inc) };
        let wave = wave_f as i32;
        let sample = if wave == 1 {
            // Pulse / PWM (`shape` in 0.05..=0.95)
            let pw = if shape < 0.05 {
                0.05
            } else if shape > 0.95 {
                0.95
            } else {
                shape
            };
            if self.phase < pw { 1.0 } else { -1.0 }
        } else if wave == 2 {
            // Triangle
            let t = self.phase * 2.0;
            if t < 1.0 { t * 2.0 - 1.0 } else { 3.0 - t * 2.0 }
        } else if wave == 3 {
            // 7-oscillator SuperSAW
            const DETUNE: [f32; 6] = [-0.11, -0.06, -0.02, 0.02, 0.06, 0.11];
            let mut sum = self.phase * 2.0 - 1.0;
            let mut i = 0;
            while i < 6 {
                let d_inc = inc * (1.0 + DETUNE[i] * shape);
                self.supersaw_phases[i] = unsafe { s1_wrap(self.supersaw_phases[i] + d_inc) };
                sum += (self.supersaw_phases[i] * 2.0 - 1.0) * 0.5;
                i += 1;
            }
            sum * 0.25
        } else if wave == 4 {
            self.next_noise()
        } else {
            // Sawtooth
            self.phase * 2.0 - 1.0
        };
        sample * gain
    }
}

static mut VOICES: [VaVoice; 8] = [
    VaVoice::new(),
    VaVoice::new(),
    VaVoice::new(),
    VaVoice::new(),
    VaVoice::new(),
    VaVoice::new(),
    VaVoice::new(),
    VaVoice::new(),
];

#[no_mangle]
pub unsafe extern "C" fn s1_dsp_a() -> f32 {
    let mut mix = 0.0f32;
    let mut v = 0;
    while v < 8 {
        let base = (v * 4) as i32;
        mix += VOICES[v].tick(dpc(base), dpc(base + 1), dpc(base + 2), dpc(base + 3));
        v += 1;
    }
    mix
}

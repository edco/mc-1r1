//! Task 4.2 / G9.3 — Clean-room VA / SuperSAW / Noise Oscillator Kernel for BMC DSP0.
//!
//! `DPC0` parameter contract per voice `v in 0..4` (`slot = v * 4`):
//! - `dpc(v * 4 + 0)`: phase increment (`freq_hz / 44_100.0`)
//! - `dpc(v * 4 + 1)`: waveform (`0.0 = Saw`, `0.3 = Pulse/PWM`, `0.5 = Tri`, `0.7 = SuperSAW`, `0.9 = Noise`)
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
    ss1: f32,
    ss2: f32,
    ss3: f32,
    ss4: f32,
    noise: f32,
}

impl VaVoice {
    const fn zero() -> Self {
        Self {
            phase: 0.0,
            ss1: 0.0,
            ss2: 0.0,
            ss3: 0.0,
            ss4: 0.0,
            noise: 0.0,
        }
    }

    #[inline(always)]
    fn tick(&mut self, inc: f32, wave_f: f32, shape: f32, gain: f32) -> f32 {
        self.phase = unsafe { s1_wrap(self.phase + inc) };
        self.noise = unsafe { s1_wrap((self.noise + 0.137) * 13.37 + 0.419) };

        let saw = self.phase * 2.0 - 1.0;

        let pw = if shape < 0.05 {
            0.05
        } else if shape > 0.95 {
            0.95
        } else {
            shape
        };
        let pulse = if self.phase < pw { 1.0 } else { -1.0 };

        let t = self.phase * 2.0;
        let tri = if t < 1.0 { t * 2.0 - 1.0 } else { 3.0 - t * 2.0 };

        self.ss1 = unsafe { s1_wrap(self.ss1 + inc * (1.0 - 0.11 * shape)) };
        self.ss2 = unsafe { s1_wrap(self.ss2 + inc * (1.0 - 0.04 * shape)) };
        self.ss3 = unsafe { s1_wrap(self.ss3 + inc * (1.0 + 0.04 * shape)) };
        self.ss4 = unsafe { s1_wrap(self.ss4 + inc * (1.0 + 0.11 * shape)) };
        let supersaw = (saw
            + (self.ss1 * 2.0 - 1.0) * 0.5
            + (self.ss2 * 2.0 - 1.0) * 0.5
            + (self.ss3 * 2.0 - 1.0) * 0.5
            + (self.ss4 * 2.0 - 1.0) * 0.5)
            * 0.3333333;

        let noise = self.noise * 2.0 - 1.0;

        let sample = if wave_f < 0.2 {
            saw
        } else if wave_f < 0.4 {
            pulse
        } else if wave_f < 0.6 {
            tri
        } else if wave_f < 0.8 {
            supersaw
        } else {
            noise
        };
        sample * gain
    }
}

static mut VOICES: [VaVoice; 4] = [
    VaVoice::zero(),
    VaVoice::zero(),
    VaVoice::zero(),
    VaVoice::zero(),
];

#[no_mangle]
pub unsafe extern "C" fn s1_dsp_a() -> f32 {
    let v0 = VOICES[0].tick(dpc(0), dpc(1), dpc(2), dpc(3));
    let v1 = VOICES[1].tick(dpc(4), dpc(5), dpc(6), dpc(7));
    let v2 = VOICES[2].tick(dpc(8), dpc(9), dpc(10), dpc(11));
    let v3 = VOICES[3].tick(dpc(12), dpc(13), dpc(14), dpc(15));
    v0 + v1 + v2 + v3
}

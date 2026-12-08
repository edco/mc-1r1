//! Task 6.1 — Core 1 USB Audio Stem Staging (`IOMD0[6080..60A1]`) & Return Mixing.

use crate::dsp_runtime::DspDriver;
use mc1r1_shared::synth_state::{MetPosMode, UsbMixPos};

pub const IOMD0_STUB_BASE: usize = 0x4113_C080;

pub struct UsbAudioDspState {
    pub usb_mix_pos: UsbMixPos,
    pub d_usb_mixout: u8,
    pub met_pos: MetPosMode,
    pub analog_vol_scalar: f32,
}

impl UsbAudioDspState {
    pub const fn new() -> Self {
        Self {
            usb_mix_pos: UsbMixPos::PostTfx,
            d_usb_mixout: 0,
            met_pos: MetPosMode::Mixout,
            analog_vol_scalar: 1.0,
        }
    }

    pub fn usb_in_mix_gain(&self) -> f32 {
        if self.d_usb_mixout == 0 {
            self.analog_vol_scalar
        } else {
            (self.d_usb_mixout.min(127) as f32) / 127.0
        }
    }

    pub unsafe fn push_to_dsp(&self, dsp: &DspDriver) {
        dsp.write_coef_env(4, 1, 0, 0, 3, self.usb_in_mix_gain());
        dsp.write_dpc(4, 24, if self.usb_mix_pos == UsbMixPos::PreTfx { 0.0 } else { 1.0 });
        dsp.write_dpc(4, 25, (self.met_pos as u8) as f32);
    }
}

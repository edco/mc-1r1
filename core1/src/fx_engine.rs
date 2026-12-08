//! Task 4.6 — Core 1 Effects Engine (MFX, Delay/Chorus, Reverb, Master EQ/Comp).

use crate::dsp_runtime::DspDriver;
use crate::fx_swap::FxSwapFsm;
use mc1r1_shared::fx_params::{delay_coeffs, reverb_coeffs};
use mc1r1_shared::zencore_fmt::{DelayChorusBlock, ReverbBlock};

pub struct FxEngine {
    pub swap_fsm: FxSwapFsm,
    pub delay_block: DelayChorusBlock,
    pub reverb_block: ReverbBlock,
    pub bpm_x100: u16,
}

impl FxEngine {
    pub const fn new() -> Self {
        Self {
            swap_fsm: FxSwapFsm::new(),
            delay_block: DelayChorusBlock::new(),
            reverb_block: ReverbBlock::new(),
            bpm_x100: 12_000,
        }
    }

    pub unsafe fn tick_1ms(&mut self, dsp: &DspDriver) {
        if let Some(_new_mfx) = self.swap_fsm.tick_1ms() {
            // Update delay/reverb coefficients on DSP5.
            let dly = delay_coeffs(&self.delay_block, self.bpm_x100, 44_100.0);
            let rev = reverb_coeffs(&self.reverb_block, 44_100.0);
            dsp.write_dpc(5, 0, dly.delay_samples_l);
            dsp.write_dpc(5, 1, dly.feedback);
            dsp.write_dpc(5, 2, dly.level);
            dsp.write_dpc(5, 3, rev.decay);
            dsp.write_dpc(5, 4, rev.hf_damp);
            dsp.write_dpc(5, 5, rev.level);
        }
    }
}

//! Task 4.3 — Core 1 1 kHz Partial Control Engine (PENV/FENV/AENV, LFOs, Filter & EQ3).

use crate::dsp_runtime::DspDriver;
use mc1r1_shared::mod_engine::{
    eq3_biquad_coeffs, eval_mod_matrix, keyfollow_cents, svf_coeffs, Adsr5Env, EnvParams,
    LfoShape, LfoState, ModSlot,
};

pub struct PartialControl {
    pub penv: Adsr5Env,
    pub fenv: Adsr5Env,
    pub aenv: Adsr5Env,
    pub lfo1: LfoState,
    pub lfo2: LfoState,
    pub penv_params: EnvParams,
    pub fenv_params: EnvParams,
    pub aenv_params: EnvParams,
    pub mod_slots: [ModSlot; 4],
}

impl PartialControl {
    pub const fn new() -> Self {
        Self {
            penv: Adsr5Env::new(),
            fenv: Adsr5Env::new(),
            aenv: Adsr5Env::new(),
            lfo1: LfoState::new(1),
            lfo2: LfoState::new(2),
            penv_params: EnvParams {
                t1_ms: 1,
                t2_ms: 10,
                t3_ms: 100,
                t4_ms: 80,
                l0: 0.0,
                l1: 0.0,
                l2: 0.0,
                l3: 0.0,
            },
            fenv_params: EnvParams {
                t1_ms: 5,
                t2_ms: 40,
                t3_ms: 300,
                t4_ms: 150,
                l0: 0.0,
                l1: 1.0,
                l2: 0.7,
                l3: 0.4,
            },
            aenv_params: EnvParams {
                t1_ms: 2,
                t2_ms: 20,
                t3_ms: 250,
                t4_ms: 150,
                l0: 0.0,
                l1: 1.0,
                l2: 0.85,
                l3: 0.7,
            },
            mod_slots: [ModSlot {
                src_idx: 0,
                dst_idx: 0,
                sens: 0.0,
                curve: 0,
            }; 4],
        }
    }

    pub fn note_on(&mut self) {
        self.penv.trigger(&self.penv_params);
        self.fenv.trigger(&self.fenv_params);
        self.aenv.trigger(&self.aenv_params);
    }

    pub fn note_off(&mut self) {
        self.penv.release();
        self.fenv.release();
        self.aenv.release();
    }

    /// Run 1 ms control tick and push ZDF-SVF + AENV gain to DSP2 via `ENVn`.
    pub unsafe fn tick_1ms(
        &mut self,
        dsp: &DspDriver,
        slot: u8,
        note: u8,
        base_cutoff_hz: f32,
        reso_q: f32,
    ) -> f32 {
        let p = self.penv.tick_1ms(&self.penv_params);
        let f = self.fenv.tick_1ms(&self.fenv_params);
        let a = self.aenv.tick_1ms(&self.aenv_params);
        let l1 = self.lfo1.tick_1ms(3.5, LfoShape::Sin, 0);
        let l2 = self.lfo2.tick_1ms(0.8, LfoShape::Tri, 0);
        let kf = keyfollow_cents(note, 50);
        let sources = [p, f, a, l1, l2];
        let m = eval_mod_matrix(&self.mod_slots, &sources);

        let cutoff = (base_cutoff_hz + f * 4000.0 + m.cutoff_cents + kf).clamp(20.0, 18_000.0);
        let svf = svf_coeffs(cutoff, (reso_q + m.reso).clamp(0.5, 16.0), 44_100.0, 0);
        let base_word = (slot as u16) * 4;
        dsp.write_dpc(2, base_word, svf.a1);
        dsp.write_dpc(2, base_word + 1, svf.a2);
        dsp.write_dpc(2, base_word + 2, svf.a3);
        dsp.write_coef_env(2, 0, slot, 0, 3, (a + m.amp).clamp(0.0, 1.0));

        let _eq = eq3_biquad_coeffs(200.0, 0.0, 1000.0, 1.0, 0.0, 4000.0, 0.0, 44_100.0);
        a
    }
}

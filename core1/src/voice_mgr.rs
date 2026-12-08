//! Task 4.4 — Core 1 Polyphonic Voice Manager & Track Mixer Controller.

use crate::dsp_runtime::DspDriver;
use crate::partial_ctl::PartialControl;
use mc1r1_shared::synth_state::{
    compute_track_mix_gains, DynamicVoicePool, ProjectState, VoicePriority, NUM_TRACKS,
};

pub const MAX_VOICES: usize = 32;

pub struct VoiceManager {
    pub pool: DynamicVoicePool<MAX_VOICES>,
    pub partials: [PartialControl; MAX_VOICES],
    pub reserves: [u8; NUM_TRACKS],
}

impl VoiceManager {
    pub const fn new() -> Self {
        Self {
            pool: DynamicVoicePool::new(),
            partials: [const { PartialControl::new() }; MAX_VOICES],
            reserves: [4; NUM_TRACKS],
        }
    }

    pub fn note_on(&mut self, track: u8, note: u8, vel: u8, mute_group: u8) -> Option<usize> {
        if mute_group != 0 {
            self.pool.kill_mute_group(track, mute_group, note);
        }
        let slot = self.pool.alloc_partial(
            track,
            note,
            vel,
            0,
            mute_group,
            1,
            VoicePriority::Last,
            &self.reserves,
        )?;
        self.partials[slot].note_on();
        Some(slot)
    }

    pub fn note_off(&mut self, track: u8, note: u8) {
        self.pool.release_note(track, note, false);
        for (i, v) in self.pool.slots.iter().enumerate() {
            if v.active && !v.gate {
                self.partials[i].note_off();
            }
        }
    }

    pub fn set_sustain(&mut self, track: u8, down: bool) {
        self.pool.set_sustain(track, down);
        if !down {
            for (i, v) in self.pool.slots.iter().enumerate() {
                if v.active && !v.gate {
                    self.partials[i].note_off();
                }
            }
        }
    }

    /// 1 kHz SysTick voice/envelope/mixer update.
    pub unsafe fn tick_1ms(&mut self, dsp: &DspDriver, project: &ProjectState) {
        for i in 0..MAX_VOICES {
            if !self.pool.slots[i].active {
                continue;
            }
            let note = self.pool.slots[i].note;
            let env = self.partials[i].tick_1ms(dsp, i as u8, note, 1200.0, 1.2);
            self.pool.slots[i].env_level = env;
            if !self.pool.slots[i].gate && env <= 0.0005 {
                self.pool.slots[i].active = false;
            }
        }
        for t in 0..NUM_TRACKS {
            let g = compute_track_mix_gains(&project.tracks, t, project.master_level);
            let base = (t as u8) * 4;
            dsp.write_coef_env(4, 0, base, 0, 3, g.main_l);
            dsp.write_coef_env(4, 0, base + 1, 0, 3, g.main_r);
            dsp.write_coef_env(4, 0, base + 2, 0, 3, g.dly_send);
            dsp.write_coef_env(4, 0, base + 3, 0, 3, g.rev_send);
        }
    }
}

//! Task 4.5 — Core 1 Looper Playback (OLA Time-Stretch) & Capture Engine.

use mc1r1_shared::eram_alloc::{EramArena, EramSlot};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LooperState {
    Stopped = 0,
    Recording = 1,
    Overdubbing = 2,
    Playing = 3,
}

pub struct LooperEngine {
    pub arena: EramArena,
    pub slots: [Option<EramSlot>; 16],
    pub state: [LooperState; 4],
    pub stretch_ratio: [f32; 4],
}

impl LooperEngine {
    pub const fn new() -> Self {
        Self {
            arena: EramArena::new(),
            slots: [None; 16],
            state: [LooperState::Stopped; 4],
            stretch_ratio: [1.0; 4],
        }
    }

    pub fn set_state(&mut self, track: usize, st: LooperState) {
        if track < self.state.len() {
            self.state[track] = st;
        }
    }

    /// Compute OLA grain window weight (Hann-like raised cosine on `[0.0, 1.0]`).
    pub fn ola_window(phase: f32) -> f32 {
        let p = phase.clamp(0.0, 1.0);
        // 0.5 * (1 - cos(2*pi*p)) approximated smoothly with 4*p*(1-p)
        4.0 * p * (1.0 - p)
    }
}

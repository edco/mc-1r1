//! Task 4.6 — Core 1 Metronome Click Trigger & Beat Counter (`MetPos`).

use mc1r1_shared::fx_params::{advance_metronome, MetPos};

pub struct Metronome {
    pub enabled: bool,
    pub level: f32,
    pub pos: MetPos,
    pub beats_per_bar: u8,
}

impl Metronome {
    pub const fn new() -> Self {
        Self {
            enabled: false,
            level: 0.5,
            pos: MetPos {
                bar: 1,
                beat: 0,
                tick: 0,
                is_accent: true,
            },
            beats_per_bar: 4,
        }
    }

    /// Advance 1 PPQN tick; returns `Some(is_accent)` when a click should sound.
    pub fn tick_ppqn(&mut self, ticks_per_beat: u16) -> Option<bool> {
        let hit = advance_metronome(&mut self.pos, ticks_per_beat, self.beats_per_bar)?;
        if self.enabled {
            Some(hit)
        } else {
            None
        }
    }
}

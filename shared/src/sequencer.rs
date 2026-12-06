//! Pure-Rust `#![no_std]` 4-track × N-clip step sequencer engine.
//!
//! Runs at **24 PPQN** (`6` ticks per 16th-note step) with zero heap allocation:
//! - Up to `MAX_STEPS` (64) steps per clip, `CLIPS_PER_TRACK` (4) clips per track.
//! - Per-step note, velocity, gate length (in 24 PPQN ticks), probability (`0..=100%`),
//!   and optional parameter lock `(param_id, value)`.
//! - Quantized clip launch at bar boundaries (every 16 steps = 96 PPQN ticks).
//! - Emits [`SeqEvent`]s into a caller-supplied slice for Core 0 to forward to Core 1 Window B.

use crate::synth_state::{ProjectState, NUM_TRACKS};

pub const CLIPS_PER_TRACK: usize = 4;
pub const MAX_STEPS: usize = 64;
pub const TICKS_PER_STEP: u32 = 6; // 24 PPQN / 4 steps per quarter note
pub const STEPS_PER_BAR: u8 = 16;

/// Single step in a clip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    pub active: bool,
    pub note: u8,
    pub vel: u8,
    /// Gate duration in 24 PPQN ticks (`1..=96`; `3` = 50% of a 16th step).
    pub gate_ticks: u8,
    /// Trigger probability (`0..=100`).
    pub prob_pct: u8,
    /// Optional parameter lock `(param_id, value)`.
    pub plock: Option<(u16, f32)>,
}

impl Step {
    pub const fn empty() -> Self {
        Self {
            active: false,
            note: 60,
            vel: 100,
            gate_ticks: 3,
            prob_pct: 100,
            plock: None,
        }
    }
}

/// One pattern clip on a track.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clip {
    pub len_steps: u8,
    pub steps: [Step; MAX_STEPS],
}

impl Clip {
    pub const fn empty() -> Self {
        Self {
            len_steps: 16,
            steps: [Step::empty(); MAX_STEPS],
        }
    }
}

/// Output event emitted by [`Sequencer::tick_24ppqn`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SeqEvent {
    MidiClock,
    NoteOn { track: u8, note: u8, vel: u8 },
    NoteOff { track: u8, note: u8 },
    ParamLock { track: u8, param_id: u16, value: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PendingGate {
    active: bool,
    note: u8,
    remaining_ticks: u8,
}

impl PendingGate {
    const fn empty() -> Self {
        Self {
            active: false,
            note: 0,
            remaining_ticks: 0,
        }
    }
}

/// 4-track step sequencer & clip launcher state.
#[derive(Clone, Debug, PartialEq)]
pub struct Sequencer {
    pub playing: bool,
    pub ppqn_tick: u32,
    pub clips: [[Clip; CLIPS_PER_TRACK]; NUM_TRACKS],
    pub active_clip: [u8; NUM_TRACKS],
    pub queued_clip: [Option<u8>; NUM_TRACKS],
    pub current_step: [u8; NUM_TRACKS],
    gates: [PendingGate; NUM_TRACKS],
    rng_state: u32,
}

impl Default for Sequencer {
    fn default() -> Self {
        Self::new()
    }
}

impl Sequencer {
    pub const fn new() -> Self {
        Self {
            playing: false,
            ppqn_tick: 0,
            clips: [[Clip::empty(); CLIPS_PER_TRACK]; NUM_TRACKS],
            active_clip: [0; NUM_TRACKS],
            queued_clip: [None; NUM_TRACKS],
            current_step: [0; NUM_TRACKS],
            gates: [PendingGate::empty(); NUM_TRACKS],
            rng_state: 0x1234_5678,
        }
    }

    pub fn start(&mut self) {
        self.playing = true;
        self.ppqn_tick = 0;
        self.current_step = [0; NUM_TRACKS];
    }

    /// Stop playback and emit `NoteOff` for any held gates into `out`.
    pub fn stop(&mut self, out: &mut [SeqEvent]) -> usize {
        self.playing = false;
        let mut n = 0;
        for t in 0..NUM_TRACKS {
            if self.gates[t].active && n < out.len() {
                out[n] = SeqEvent::NoteOff {
                    track: t as u8,
                    note: self.gates[t].note,
                };
                n += 1;
            }
            self.gates[t] = PendingGate::empty();
        }
        n
    }

    /// Queue a clip launch on `track` (takes effect on the next bar boundary, or immediately if stopped).
    pub fn queue_clip(&mut self, track: usize, clip: u8) {
        if track >= NUM_TRACKS || (clip as usize) >= CLIPS_PER_TRACK {
            return;
        }
        if !self.playing {
            self.active_clip[track] = clip;
            self.queued_clip[track] = None;
        } else {
            self.queued_clip[track] = Some(clip);
        }
    }

    /// Toggle a step on the currently active clip of `track`.
    pub fn toggle_step(&mut self, track: usize, step: usize, note: u8, vel: u8) {
        if track >= NUM_TRACKS || step >= MAX_STEPS {
            return;
        }
        let c = self.active_clip[track] as usize;
        let s = &mut self.clips[track][c].steps[step];
        s.active = !s.active;
        if s.active {
            s.note = note & 0x7F;
            s.vel = vel.clamp(1, 127);
        }
    }

    /// Advance the sequencer by one 24 PPQN tick, writing emitted events into `out`.
    pub fn tick_24ppqn(&mut self, project: &ProjectState, out: &mut [SeqEvent]) -> usize {
        if !self.playing {
            return 0;
        }
        let mut n = 0;
        let push = |out: &mut [SeqEvent], n: &mut usize, ev: SeqEvent| {
            if *n < out.len() {
                out[*n] = ev;
                *n += 1;
            }
        };

        push(out, &mut n, SeqEvent::MidiClock);

        // 1. Expire active gates first so retriggered notes release cleanly before firing.
        for t in 0..NUM_TRACKS {
            if self.gates[t].active {
                if self.gates[t].remaining_ticks <= 1 {
                    push(
                        out,
                        &mut n,
                        SeqEvent::NoteOff {
                            track: t as u8,
                            note: self.gates[t].note,
                        },
                    );
                    self.gates[t].active = false;
                } else {
                    self.gates[t].remaining_ticks -= 1;
                }
            }
        }

        // 2. On step boundaries (every 6 PPQN ticks), advance steps and trigger active notes.
        if self.ppqn_tick % TICKS_PER_STEP == 0 {
            let step_counter = self.ppqn_tick / TICKS_PER_STEP;
            let bar_boundary = step_counter % (STEPS_PER_BAR as u32) == 0;

            for t in 0..NUM_TRACKS {
                if bar_boundary {
                    if let Some(next_clip) = self.queued_clip[t].take() {
                        self.active_clip[t] = next_clip;
                    }
                }
                let clip_idx = self.active_clip[t] as usize;
                let clip_len = self.clips[t][clip_idx].len_steps.clamp(1, MAX_STEPS as u8) as u32;
                let step_idx = (step_counter % clip_len) as usize;
                self.current_step[t] = step_idx as u8;

                let step = self.clips[t][clip_idx].steps[step_idx];
                if !step.active || !project.is_track_audible(t) {
                    continue;
                }
                if step.prob_pct < 100 && !self.roll_probability(step.prob_pct) {
                    continue;
                }

                // Release any still-ringing previous gate on this track before retriggering.
                if self.gates[t].active {
                    push(
                        out,
                        &mut n,
                        SeqEvent::NoteOff {
                            track: t as u8,
                            note: self.gates[t].note,
                        },
                    );
                }

                if let Some((param_id, value)) = step.plock {
                    push(
                        out,
                        &mut n,
                        SeqEvent::ParamLock {
                            track: t as u8,
                            param_id,
                            value,
                        },
                    );
                }
                push(
                    out,
                    &mut n,
                    SeqEvent::NoteOn {
                        track: t as u8,
                        note: step.note,
                        vel: step.vel,
                    },
                );
                self.gates[t] = PendingGate {
                    active: true,
                    note: step.note,
                    remaining_ticks: step.gate_ticks.max(1),
                };
            }
        }

        self.ppqn_tick = self.ppqn_tick.wrapping_add(1);
        n
    }

    fn roll_probability(&mut self, prob_pct: u8) -> bool {
        // Simple xorshift32 PRNG (deterministic, zero-alloc, no_std).
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng_state = x;
        (x % 100) < (prob_pct as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triggers_step_and_releases_after_gate() {
        let proj = ProjectState::new();
        let mut seq = Sequencer::new();
        seq.toggle_step(1, 0, 69, 110);
        seq.clips[1][0].steps[0].gate_ticks = 3;
        seq.start();

        let mut evs = [SeqEvent::MidiClock; 16];
        // Tick 0 -> Clock + NoteOn(track 1, note 69)
        let n0 = seq.tick_24ppqn(&proj, &mut evs);
        assert_eq!(
            &evs[..n0],
            &[
                SeqEvent::MidiClock,
                SeqEvent::NoteOn {
                    track: 1,
                    note: 69,
                    vel: 110
                }
            ]
        );
        // Tick 1 & 2 -> Clock only
        assert_eq!(seq.tick_24ppqn(&proj, &mut evs), 1);
        assert_eq!(seq.tick_24ppqn(&proj, &mut evs), 1);
        // Tick 3 -> Clock + NoteOff(track 1, note 69)
        let n3 = seq.tick_24ppqn(&proj, &mut evs);
        assert_eq!(
            &evs[..n3],
            &[SeqEvent::MidiClock, SeqEvent::NoteOff { track: 1, note: 69 }]
        );
    }

    #[test]
    fn bar_quantized_clip_launch_and_mute_gating() {
        let mut proj = ProjectState::new();
        let mut seq = Sequencer::new();
        seq.toggle_step(0, 0, 36, 127); // clip 0 step 0
        seq.clips[0][1].steps[0].active = true;
        seq.clips[0][1].steps[0].note = 38; // clip 1 step 0
        seq.start();

        let mut evs = [SeqEvent::MidiClock; 16];
        let _ = seq.tick_24ppqn(&proj, &mut evs); // tick 0 fires clip 0
        seq.queue_clip(0, 1);
        assert_eq!(seq.active_clip[0], 0); // stays on clip 0 mid-bar

        // Advance through remainder of bar 1 (ticks 1..95)
        for _ in 1..96 {
            let _ = seq.tick_24ppqn(&proj, &mut evs);
        }
        assert_eq!(seq.active_clip[0], 0);

        // Tick 96 = bar 2 boundary -> switches to clip 1 and fires note 38!
        let n = seq.tick_24ppqn(&proj, &mut evs);
        assert_eq!(seq.active_clip[0], 1);
        assert!(evs[..n].contains(&SeqEvent::NoteOn {
            track: 0,
            note: 38,
            vel: 100
        }));

        // Mute track 0 -> stop & verify muted track emits no NoteOn.
        proj.tracks[0].mix.mute = true;
        seq.start();
        let n_muted = seq.tick_24ppqn(&proj, &mut evs);
        assert_eq!(&evs[..n_muted], &[SeqEvent::MidiClock]);
    }
}

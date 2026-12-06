//! Pure-Rust `#![no_std]` UI state machine & renderer for MC-1R1's 16×2 LCD and 16 RGB pads.
//!
//! Decouples all front-panel menu logic from Core 0's Channel 4 / Channel 7 hardware drivers
//! (`CORE0_APP_ARCH.md` §2–3) so every screen, pad layout, and navigation transition is
//! unit-testable on the host with zero hardware.

use crate::sequencer::Sequencer;
use crate::synth_state::{ProjectState, TrackKind, NUM_TRACKS};

/// RGB color for one of the 16 MC-101 step pads (`PanelCh4::set_pad_rgb`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const OFF: Self = Self { r: 0, g: 0, b: 0 };
    pub const WHITE: Self = Self {
        r: 255,
        g: 255,
        b: 255,
    };
    pub const RED: Self = Self { r: 255, g: 0, b: 0 };
    pub const GREEN: Self = Self { r: 0, g: 255, b: 0 };
    pub const BLUE: Self = Self { r: 0, g: 80, b: 255 };
    pub const AMBER: Self = Self {
        r: 255,
        g: 160,
        b: 0,
    };
    pub const CYAN: Self = Self {
        r: 0,
        g: 200,
        b: 255,
    };
    pub const MAGENTA: Self = Self {
        r: 220,
        g: 0,
        b: 220,
    };
}

/// Active front-panel screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiScreen {
    StepEdit,
    TrackMix,
    SoundEdit,
    ClipLaunch,
}

/// Normalized front-panel input event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiInput {
    PadPress(u8),
    PadRelease(u8),
    SelectTrack(u8),
    TogglePlay,
    SetScreen(UiScreen),
    EncoderDelta(i8),
}

/// High-level action requested by the UI state machine for Core 0 tasks to execute.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiAction {
    None,
    TogglePlay,
    ToggleStep { track: u8, step: u8 },
    QueueClip { track: u8, clip: u8 },
    SetBpmTenths(u16),
}

/// Pure rendered output frame for the 16×2 LCD and 16 RGB step pads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UiFrame {
    pub lcd: [[u8; 16]; 2],
    pub pads: [Rgb; 16],
}

/// Pure UI state owned by `ui_task`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UiState {
    pub screen: UiScreen,
    pub selected_track: u8,
    pub page: u8,
}

impl Default for UiState {
    fn default() -> Self {
        Self::new()
    }
}

impl UiState {
    pub const fn new() -> Self {
        Self {
            screen: UiScreen::StepEdit,
            selected_track: 0,
            page: 0,
        }
    }

    /// Process one input event and return any state-mutation action to apply.
    pub fn handle_input(&mut self, input: UiInput, project: &ProjectState) -> UiAction {
        match input {
            UiInput::SelectTrack(t) if (t as usize) < NUM_TRACKS => {
                self.selected_track = t;
                UiAction::None
            }
            UiInput::SetScreen(s) => {
                self.screen = s;
                UiAction::None
            }
            UiInput::TogglePlay => UiAction::TogglePlay,
            UiInput::PadPress(pad) if pad < 16 => match self.screen {
                UiScreen::StepEdit => UiAction::ToggleStep {
                    track: self.selected_track,
                    step: self.page * 16 + pad,
                },
                UiScreen::ClipLaunch => UiAction::QueueClip {
                    track: pad / 4,
                    clip: pad % 4,
                },
                _ => UiAction::None,
            },
            UiInput::EncoderDelta(delta) => {
                let next = (project.bpm_tenths as i32 + (delta as i32) * 10).clamp(400, 3000) as u16;
                UiAction::SetBpmTenths(next)
            }
            _ => UiAction::None,
        }
    }

    /// Purely render the 2×16 LCD text and 16 RGB pad colors from current state.
    pub fn render(&self, project: &ProjectState, seq: &Sequencer) -> UiFrame {
        let mut lcd = [*b"                "; 2];
        let mut pads = [Rgb::OFF; 16];

        let t = (self.selected_track as usize).min(NUM_TRACKS - 1);
        let track_color = track_palette(t);

        // Row 0: "T1 DRUM BPM:120 " (track + engine + tempo)
        lcd[0][0] = b'T';
        lcd[0][1] = b'1' + (t as u8);
        let kind_tag: &[u8; 4] = match project.tracks[t].kind {
            TrackKind::Tone => b"TONE",
            TrackKind::Drum => b"DRUM",
            TrackKind::Looper => b"LOOP",
        };
        lcd[0][3..7].copy_from_slice(kind_tag);
        lcd[0][8..12].copy_from_slice(b"BPM:");
        write_u16_3(&mut lcd[0][12..15], project.bpm_tenths / 10);
        lcd[0][15] = if seq.playing { b'>' } else { b' ' };

        // Row 1: screen status summary
        match self.screen {
            UiScreen::StepEdit => {
                lcd[1][0..10].copy_from_slice(b"STEP C1 S:");
                lcd[1][6] = b'1' + seq.active_clip[t];
                write_u8_2(&mut lcd[1][10..12], seq.current_step[t] + 1);
                let clip = &seq.clips[t][seq.active_clip[t] as usize];
                let base = (self.page as usize) * 16;
                for i in 0..16 {
                    let s_idx = base + i;
                    let is_head = seq.playing && (seq.current_step[t] as usize) == s_idx;
                    pads[i] = if is_head {
                        Rgb::WHITE
                    } else if s_idx < clip.steps.len() && clip.steps[s_idx].active {
                        track_color
                    } else {
                        Rgb::OFF
                    };
                }
            }
            UiScreen::ClipLaunch => {
                lcd[1][0..11].copy_from_slice(b"CLIP LAUNCH");
                for tr in 0..NUM_TRACKS {
                    let tc = track_palette(tr);
                    for cl in 0..4usize {
                        let idx = tr * 4 + cl;
                        pads[idx] = if seq.active_clip[tr] as usize == cl {
                            tc
                        } else if seq.queued_clip[tr] == Some(cl as u8) {
                            Rgb::WHITE
                        } else {
                            Rgb::OFF
                        };
                    }
                }
            }
            UiScreen::TrackMix => {
                lcd[1][0..10].copy_from_slice(b"MIX LVL:  ");
                write_u16_3(&mut lcd[1][8..11], project.tracks[t].mix.level as u16);
                if project.tracks[t].mix.mute {
                    lcd[1][12..16].copy_from_slice(b"MUTE");
                }
            }
            UiScreen::SoundEdit => {
                lcd[1][0..10].copy_from_slice(b"SND CUT:  ");
                write_u16_3(
                    &mut lcd[1][8..11],
                    (project.tracks[t].patch.cutoff * 100.0) as u16,
                );
            }
        }

        UiFrame { lcd, pads }
    }
}

const fn track_palette(track: usize) -> Rgb {
    match track {
        0 => Rgb::AMBER,
        1 => Rgb::CYAN,
        2 => Rgb::MAGENTA,
        _ => Rgb::GREEN,
    }
}

fn write_u16_3(dst: &mut [u8], val: u16) {
    let v = val.min(999);
    dst[0] = b'0' + ((v / 100) % 10) as u8;
    dst[1] = b'0' + ((v / 10) % 10) as u8;
    dst[2] = b'0' + (v % 10) as u8;
}

fn write_u8_2(dst: &mut [u8], val: u8) {
    let v = val.min(99);
    dst[0] = b'0' + (v / 10);
    dst[1] = b'0' + (v % 10);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_home_and_step_playhead_leds() {
        let proj = ProjectState::new();
        let mut seq = Sequencer::new();
        seq.toggle_step(0, 4, 36, 120);
        seq.start();

        let ui = UiState::new();
        let frame = ui.render(&proj, &seq);
        assert_eq!(&frame.lcd[0], b"T1 DRUM BPM:120>");
        assert_eq!(&frame.lcd[1][..12], b"STEP C1 S:01");
        assert_eq!(frame.pads[0], Rgb::WHITE); // playhead on step 0
        assert_eq!(frame.pads[4], Rgb::AMBER); // active step on track 0
        assert_eq!(frame.pads[5], Rgb::OFF);
    }

    #[test]
    fn input_transitions_and_actions() {
        let proj = ProjectState::new();
        let mut ui = UiState::new();
        assert_eq!(ui.handle_input(UiInput::SelectTrack(2), &proj), UiAction::None);
        assert_eq!(
            ui.handle_input(UiInput::PadPress(3), &proj),
            UiAction::ToggleStep { track: 2, step: 3 }
        );
        assert_eq!(
            ui.handle_input(UiInput::EncoderDelta(5), &proj),
            UiAction::SetBpmTenths(1250)
        );
        ui.handle_input(UiInput::SetScreen(UiScreen::ClipLaunch), &proj);
        assert_eq!(
            ui.handle_input(UiInput::PadPress(6), &proj),
            UiAction::QueueClip { track: 1, clip: 2 }
        );
    }
}

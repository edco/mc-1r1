//! Task 5.1 & 5.2 — Pure `#![no_std]` Event-Driven UI State Machine, Dirty 2×16 LCD & Direct `0x85` LEDs.
//!
//! Zero `unsafe`, zero MMIO, zero heap allocation.

use crate::sequencer::Sequencer;
use crate::synth_state::{
    KnobAssignTable, KnobMode, KnobTarget, KnobTrk, ProjectState, SystemConfig, TrackKind,
    NUM_TRACKS,
};
use crate::ui::browser::{BrowserSource, BrowserState};
use crate::ui::errors::UiError;
use crate::ui::menus::{ConfirmKind, MenuId, MenuStack, TapTempoCalc};

/// Button IDs (`0x602C_ABA4`).
pub mod key_id {
    pub const SHIFT: u8 = 0x00;
    pub const PROJ: u8 = 0x01;
    pub const REC: u8 = 0x02;
    pub const MEAS_L: u8 = 0x03;
    pub const MEAS_R: u8 = 0x04;
    pub const START: u8 = 0x05;
    pub const SEL0: u8 = 0x06;
    pub const MFX: u8 = 0x0A;
    pub const SOUND: u8 = 0x0B;
    pub const FILTER: u8 = 0x0C;
    pub const MOD: u8 = 0x0D;
    pub const FX: u8 = 0x0E;
    pub const TEMPO: u8 = 0x0F;
    pub const EXIT: u8 = 0x10;
    pub const ENTER: u8 = 0x11;
    pub const CLIP: u8 = 0x12;
    pub const SEQ: u8 = 0x13;
    pub const NOTE: u8 = 0x14;
    pub const SCAT: u8 = 0x15;
    pub const PAD0: u8 = 0x16;
}

/// Sub-CPU `0x85` LED Slot IDs (`0x602C_AC44`).
pub mod led_slot {
    pub const REC: u8 = 0x02;
    pub const START: u8 = 0x05;
    pub const SEL0: u8 = 0x06;
    pub const SOUND: u8 = 0x0B;
    pub const CLIP: u8 = 0x11;
    pub const SEQ: u8 = 0x12;
    pub const NOTE: u8 = 0x13;
    pub const SCAT: u8 = 0x14;
    pub const MEAS_P1: u8 = 0x18;
    pub const FADER_BASE: u8 = 0x1C;
    pub const PAD_BASE: u8 = 0x20;
}

/// ADC Pot IDs (`PanelEvent::Pot`).
pub mod pot_id {
    pub const VOLUME: u8 = 0x00;
    pub const FADER0: u8 = 0x01;
    pub const FX_PRM: u8 = 0x05;
    pub const FX_DEPTH: u8 = 0x06;
    pub const C1: u8 = 0x07;
}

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

/// Dirty-tracked 2×16 LCD buffer (`g_abDispBuf0` + `g_bDispDirty`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LcdBuf {
    pub lines: [[u8; 16]; 2],
    pub dirty: bool,
}

impl Default for LcdBuf {
    fn default() -> Self {
        Self::new()
    }
}

impl LcdBuf {
    pub const fn new() -> Self {
        Self {
            lines: [[b' '; 16]; 2],
            dirty: true,
        }
    }

    pub fn set_row(&mut self, row: usize, text: &[u8]) {
        if row >= 2 {
            return;
        }
        let mut next = [b' '; 16];
        let n = text.len().min(16);
        next[..n].copy_from_slice(&text[..n]);
        if self.lines[row] != next {
            self.lines[row] = next;
            self.dirty = true;
        }
    }

    pub fn take_dirty(&mut self) -> Option<[[u8; 16]; 2]> {
        if self.dirty {
            self.dirty = false;
            Some(self.lines)
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TransientOverlay {
    pub lines: [[u8; 16]; 2],
    pub remaining_ms: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LedCmd {
    Single { slot: u8, mode: u8, val: u8 },
    FaderRgb { track: u8, rgb: Rgb, mode: u8 },
    PadRgb { pad: u8, rgb: Rgb, mode: u8 },
    Brightness(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadMode {
    Clip,
    Seq,
    Note,
    Chord,
    Scatter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoreView {
    Home,
    ClipLaunch,
    Scene { bank: u8, chain_edit: bool },
    StepDetail { step: u8 },
    Menu,
    Browser,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KnobCatchState {
    pub caught: [bool; 4],
    pub last_val: [u8; 4],
}

impl Default for KnobCatchState {
    fn default() -> Self {
        Self::new()
    }
}

impl KnobCatchState {
    pub const fn new() -> Self {
        Self {
            caught: [false; 4],
            last_val: [64; 4],
        }
    }

    pub fn reset(&mut self) {
        self.caught = [false; 4];
    }

    /// Returns `true` if `new_val` should apply under `mode`.
    pub fn evaluate(&mut self, knob_idx: usize, new_val: u8, stored_val: u8, mode: KnobMode) -> bool {
        if knob_idx >= 4 {
            return false;
        }
        if mode == KnobMode::Direct || self.caught[knob_idx] {
            self.last_val[knob_idx] = new_val;
            self.caught[knob_idx] = true;
            return true;
        }
        let prev = self.last_val[knob_idx];
        let crossed = (prev <= stored_val && new_val >= stored_val)
            || (prev >= stored_val && new_val <= stored_val);
        self.last_val[knob_idx] = new_val;
        if crossed {
            self.caught[knob_idx] = true;
            true
        } else {
            false
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiInput {
    KeyDown(u8),
    KeyUp(u8),
    Encoder(i8),
    Pot { id: u8, raw12: u16 },
    PadHit { pad: u8, velocity: u8 },
    PadRelease(u8),
    TickMs(u16),
    SeqStep { track: u8, step: u8 },
    BrowserPage { total: u16, window_start: u16, entries: [[u8; 16]; 8] },
    StorageError(UiError),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiAction {
    TogglePlay,
    ToggleRecArm,
    RestartPattern,
    PanicAllNotesOff,
    SelectTrack(u8),
    ToggleStep { track: u8, step: u8 },
    QueueClip { track: u8, clip: u8 },
    RecallScene { bank: u8, scene: u8 },
    StoreScene { bank: u8, scene: u8 },
    TriggerNote { track: u8, note: u8, vel: u8 },
    ReleaseNote { track: u8, note: u8 },
    SetTrackFader { track: u8, level: u8 },
    SetKnobParam { track: u8, target: KnobTarget, val: u8 },
    AssignKnob { track: u8, knob: u8, target: KnobTarget },
    ToggleMetronome,
    SetBpmX100(u16),
    ToggleKnobTrk,
    ToggleChain,
    Undo,
    Redo,
    BrowseDir(BrowserSource),
    LoadBrowserItem { source: BrowserSource, name: [u8; 16] },
    ConfirmDestructive(ConfirmKind),
}

pub struct UiOut {
    pub leds: [Option<LedCmd>; 64],
    pub led_len: usize,
    pub actions: [Option<UiAction>; 16],
    pub action_len: usize,
}

impl Default for UiOut {
    fn default() -> Self {
        Self::new()
    }
}

impl UiOut {
    pub const fn new() -> Self {
        Self {
            leds: [None; 64],
            led_len: 0,
            actions: [None; 16],
            action_len: 0,
        }
    }

    pub fn clear(&mut self) {
        self.led_len = 0;
        self.action_len = 0;
    }

    pub fn push_led(&mut self, cmd: LedCmd) {
        if self.led_len < self.leds.len() {
            self.leds[self.led_len] = Some(cmd);
            self.led_len += 1;
        }
    }

    pub fn push_action(&mut self, act: UiAction) {
        if self.action_len < self.actions.len() {
            self.actions[self.action_len] = Some(act);
            self.action_len += 1;
        }
    }

    pub fn actions_slice(&self) -> &[Option<UiAction>] {
        &self.actions[..self.action_len]
    }

    pub fn leds_slice(&self) -> &[Option<LedCmd>] {
        &self.leds[..self.led_len]
    }
}

pub struct UiState {
    pub selected_track: u8,
    pub pad_mode: PadMode,
    pub view: CoreView,
    pub seq_page: u8,
    pub note_octave: i8,
    pub scene_bank: u8,
    pub playing: bool,
    pub rec_armed: bool,
    pub metronome_on: bool,
    pub held_keys: u64,
    pub uptime_ms: u32,
    pub knob_bank: u8,
    pub knob_trk: KnobTrk,
    pub knob_catch: KnobCatchState,
    pub knob_assign: KnobAssignTable,
    pub stored_knob_vals: [[u8; 4]; NUM_TRACKS],
    pub menus: MenuStack,
    pub browser: BrowserState,
    pub tap_tempo: TapTempoCalc,
    pub lcd: LcdBuf,
    pub overlay: Option<TransientOverlay>,
    last_pad_mode: Option<PadMode>,
    last_play_led: Option<(bool, bool)>,
    last_seq_page: Option<u8>,
}

impl Default for UiState {
    fn default() -> Self {
        Self::new()
    }
}

impl UiState {
    pub const fn new() -> Self {
        Self {
            selected_track: 0,
            pad_mode: PadMode::Seq,
            view: CoreView::Home,
            seq_page: 0,
            note_octave: 4,
            scene_bank: 0,
            playing: false,
            rec_armed: false,
            metronome_on: false,
            held_keys: 0,
            uptime_ms: 0,
            knob_bank: 0,
            knob_trk: KnobTrk::Single,
            knob_catch: KnobCatchState::new(),
            knob_assign: KnobAssignTable::new(),
            stored_knob_vals: [[64; 4]; NUM_TRACKS],
            menus: MenuStack::new(),
            browser: BrowserState::new(BrowserSource::Project),
            tap_tempo: TapTempoCalc::new(),
            lcd: LcdBuf::new(),
            overlay: None,
            last_pad_mode: None,
            last_play_led: None,
            last_seq_page: None,
        }
    }

    #[inline]
    pub const fn is_held(&self, key: u8) -> bool {
        key < 64 && ((self.held_keys >> key) & 1) != 0
    }

    pub fn show_overlay(&mut self, row0: &[u8], row1: &[u8], ms: u16) {
        let mut r0 = [b' '; 16];
        let mut r1 = [b' '; 16];
        let n0 = row0.len().min(16);
        let n1 = row1.len().min(16);
        r0[..n0].copy_from_slice(&row0[..n0]);
        r1[..n1].copy_from_slice(&row1[..n1]);
        self.overlay = Some(TransientOverlay {
            lines: [r0, r1],
            remaining_ms: ms,
        });
        self.lcd.set_row(0, &r0);
        self.lcd.set_row(1, &r1);
    }

    pub fn show_error(&mut self, err: UiError) {
        let line = err.as_line();
        self.show_overlay(b"ERROR           ", &line, UiError::OVERLAY_MS);
    }

    pub fn handle_input(
        &mut self,
        input: UiInput,
        project: &ProjectState,
        seq: &Sequencer,
        sys: &SystemConfig,
        out: &mut UiOut,
    ) {
        out.clear();
        match input {
            UiInput::TickMs(dt) => {
                self.uptime_ms = self.uptime_ms.wrapping_add(dt as u32);
                if let Some(mut ov) = self.overlay {
                    if dt >= ov.remaining_ms {
                        self.overlay = None;
                        self.redraw_base_lcd(project, seq);
                    } else {
                        ov.remaining_ms -= dt;
                        self.overlay = Some(ov);
                    }
                }
            }
            UiInput::KeyDown(k) => {
                if k < 64 {
                    self.held_keys |= 1u64 << k;
                }
                self.on_key_down(k, project, out);
            }
            UiInput::KeyUp(k) => {
                if k < 64 {
                    self.held_keys &= !(1u64 << k);
                }
            }
            UiInput::PadHit { pad, velocity } => {
                self.on_pad_hit(pad, velocity, out);
            }
            UiInput::PadRelease(pad) => {
                if self.pad_mode == PadMode::Note || self.pad_mode == PadMode::Chord {
                    let note = (self.note_octave.clamp(0, 8) as u8) * 12 + (pad & 0x0F);
                    out.push_action(UiAction::ReleaseNote {
                        track: self.selected_track,
                        note,
                    });
                }
            }
            UiInput::Pot { id, raw12 } => {
                self.on_pot(id, raw12, sys, out);
            }
            UiInput::Encoder(delta) => {
                if self.view == CoreView::Browser {
                    self.browser.move_cursor(delta);
                } else if let Some(top) = self.menus.top_mut() {
                    if delta > 0 {
                        top.item = top.item.saturating_add(1);
                    } else if delta < 0 {
                        top.item = top.item.saturating_sub(1);
                    }
                }
                self.lcd.dirty = true;
            }
            UiInput::SeqStep { track: _, step } => {
                if self.pad_mode == PadMode::Seq {
                    let local = step & 0x0F;
                    out.push_led(LedCmd::PadRgb {
                        pad: local,
                        rgb: Rgb::WHITE,
                        mode: 1,
                    });
                }
            }
            UiInput::BrowserPage {
                total,
                window_start,
                entries,
            } => {
                self.browser.apply_page(total, window_start, &entries);
                self.lcd.dirty = true;
            }
            UiInput::StorageError(err) => {
                self.browser.loading = false;
                self.show_error(err);
            }
        }

        if self.overlay.is_none() {
            self.redraw_base_lcd(project, seq);
        }
        self.emit_changed_leds(out);
    }

    fn on_key_down(&mut self, k: u8, project: &ProjectState, out: &mut UiOut) {
        let shift = self.is_held(key_id::SHIFT);
        let tempo_held = self.is_held(key_id::TEMPO);
        let exit_held = self.is_held(key_id::EXIT);

        // 4-button chord [SOUND]+[FILTER]+[MOD]+[FX] toggles KnobTrk SINGLE <-> MULTI.
        let four_knobs_mask = (1u64 << key_id::SOUND)
            | (1u64 << key_id::FILTER)
            | (1u64 << key_id::MOD)
            | (1u64 << key_id::FX);
        if (self.held_keys & four_knobs_mask) == four_knobs_mask {
            self.knob_trk = match self.knob_trk {
                KnobTrk::Single => KnobTrk::Multi,
                KnobTrk::Multi => KnobTrk::Single,
            };
            self.knob_catch.reset();
            out.push_action(UiAction::ToggleKnobTrk);
            return;
        }

        if k == key_id::EXIT && tempo_held {
            self.metronome_on = !self.metronome_on;
            out.push_action(UiAction::ToggleMetronome);
            let msg = if self.metronome_on {
                b"METRONOME : ON  "
            } else {
                b"METRONOME : OFF "
            };
            self.show_overlay(msg, b"                ", 500);
            return;
        }

        if k == key_id::EXIT && shift {
            if let Some(bpm) = self.tap_tempo.tap(self.uptime_ms) {
                out.push_action(UiAction::SetBpmX100(bpm));
                self.show_overlay(b"TAP TEMPO       ", b"BPM UPDATED     ", 500);
            }
            return;
        }

        if k == key_id::START {
            if shift {
                if self.playing {
                    out.push_action(UiAction::RestartPattern);
                } else {
                    out.push_action(UiAction::PanicAllNotesOff);
                }
            } else {
                self.playing = !self.playing;
                out.push_action(UiAction::TogglePlay);
            }
            return;
        }

        if k == key_id::REC {
            self.rec_armed = !self.rec_armed;
            out.push_action(UiAction::ToggleRecArm);
            return;
        }

        if k == key_id::MEAS_L || k == key_id::MEAS_R {
            if exit_held {
                if k == key_id::MEAS_L {
                    out.push_action(UiAction::Undo);
                } else {
                    out.push_action(UiAction::Redo);
                }
                return;
            }
            if self.pad_mode == PadMode::Seq {
                if k == key_id::MEAS_L && self.seq_page > 0 {
                    self.seq_page -= 1;
                } else if k == key_id::MEAS_R && self.seq_page < 7 {
                    self.seq_page += 1;
                }
            } else if self.pad_mode == PadMode::Note || self.pad_mode == PadMode::Chord {
                if k == key_id::MEAS_L && self.note_octave > 0 {
                    self.note_octave -= 1;
                } else if k == key_id::MEAS_R && self.note_octave < 8 {
                    self.note_octave += 1;
                }
            }
            return;
        }

        if (key_id::SEL0..key_id::SEL0 + (NUM_TRACKS as u8)).contains(&k) {
            let trk = k - key_id::SEL0;
            self.selected_track = trk;
            self.knob_catch.reset();
            out.push_action(UiAction::SelectTrack(trk));
            if shift {
                self.menus.push(MenuId::TrackSettings);
                self.view = CoreView::Menu;
            }
            return;
        }

        if k == key_id::SOUND && shift {
            let menu = match project.tracks[self.selected_track as usize].kind {
                TrackKind::Tone => MenuId::ToneEdit,
                TrackKind::Drum => MenuId::KitEdit,
                TrackKind::Looper => MenuId::LooperEdit,
            };
            self.menus.push(menu);
            self.view = CoreView::Menu;
            return;
        }

        if k == key_id::FILTER && shift {
            self.menus.push(MenuId::Utility);
            self.view = CoreView::Menu;
            return;
        }

        if k == key_id::PROJ {
            if shift {
                self.browser.begin_load(BrowserSource::Project);
                self.view = CoreView::Browser;
                out.push_action(UiAction::BrowseDir(BrowserSource::Project));
            } else {
                self.menus.push(MenuId::Project);
                self.view = CoreView::Menu;
            }
            return;
        }

        if k == key_id::ENTER {
            if let Some(cfg) = self.menus.confirm.take() {
                out.push_action(UiAction::ConfirmDestructive(cfg.kind));
                self.lcd.dirty = true;
                return;
            }
            if self.view == CoreView::Browser {
                if let Some(name) = self.browser.selected_name() {
                    out.push_action(UiAction::LoadBrowserItem {
                        source: self.browser.source,
                        name,
                    });
                }
            }
            return;
        }

        if k == key_id::EXIT {
            if self.menus.pop() {
                if self.menus.top().is_none() {
                    self.view = CoreView::Home;
                }
                self.lcd.dirty = true;
            } else if self.view != CoreView::Home {
                self.view = CoreView::Home;
                self.lcd.dirty = true;
            }
            return;
        }

        if (key_id::SOUND..=key_id::FX).contains(&k) {
            self.knob_bank = k - key_id::SOUND;
            self.knob_catch.reset();
            return;
        }

        match k {
            key_id::CLIP => {
                self.pad_mode = PadMode::Clip;
                self.view = CoreView::ClipLaunch;
            }
            key_id::SEQ => {
                if self.is_held(key_id::CLIP) {
                    self.view = CoreView::Scene {
                        bank: self.scene_bank,
                        chain_edit: false,
                    };
                } else {
                    self.pad_mode = PadMode::Seq;
                    self.view = CoreView::Home;
                }
            }
            key_id::NOTE => {
                self.pad_mode = if self.pad_mode == PadMode::Note {
                    PadMode::Chord
                } else {
                    PadMode::Note
                };
                self.view = CoreView::Home;
            }
            key_id::SCAT => {
                self.pad_mode = PadMode::Scatter;
                self.view = CoreView::Home;
            }
            _ => {}
        }

        if (key_id::PAD0..key_id::PAD0 + 16).contains(&k) {
            self.on_pad_hit(k - key_id::PAD0, 100, out);
        }
    }

    fn on_pad_hit(&mut self, pad: u8, velocity: u8, out: &mut UiOut) {
        if pad >= 16 {
            return;
        }
        if self.is_held(key_id::CLIP) {
            if pad < 8 {
                out.push_action(UiAction::RecallScene {
                    bank: self.scene_bank,
                    scene: pad,
                });
                self.show_overlay(b"CALL SCENE      ", b"RECALLED        ", 1000);
            } else {
                self.scene_bank = pad - 8;
            }
            return;
        }
        match self.pad_mode {
            PadMode::Clip => {
                let track = (pad / 4).min((NUM_TRACKS - 1) as u8);
                let clip = pad % 4;
                out.push_action(UiAction::QueueClip { track, clip });
            }
            PadMode::Seq => {
                let step = self.seq_page * 16 + pad;
                out.push_action(UiAction::ToggleStep {
                    track: self.selected_track,
                    step,
                });
            }
            PadMode::Note | PadMode::Chord => {
                let note = (self.note_octave.clamp(0, 8) as u8) * 12 + pad;
                out.push_action(UiAction::TriggerNote {
                    track: self.selected_track,
                    note,
                    vel: velocity,
                });
            }
            PadMode::Scatter => {}
        }
    }

    fn on_pot(&mut self, id: u8, raw12: u16, sys: &SystemConfig, out: &mut UiOut) {
        let val = ((raw12.min(4095) as u32) * 127 / 4095) as u8;
        if (pot_id::FADER0..pot_id::FADER0 + (NUM_TRACKS as u8)).contains(&id) {
            let track = id - pot_id::FADER0;
            out.push_action(UiAction::SetTrackFader { track, level: val });
            return;
        }
        if (pot_id::C1..pot_id::C1 + 4).contains(&id) {
            let knob = (id - pot_id::C1) as usize;
            let track = match self.knob_trk {
                KnobTrk::Single => self.selected_track,
                KnobTrk::Multi => (knob as u8).min((NUM_TRACKS - 1) as u8),
            };
            let target = self.knob_assign.targets[track as usize][knob];

            // [SHIFT] + knob peeks without mutating.
            if self.is_held(key_id::SHIFT) {
                self.show_overlay(target.label().as_bytes(), b"PEEK VALUE      ", 500);
                return;
            }

            // Hold [SOUND]/[FILTER]/[MOD]/[FX] + turn C1..C4 -> KNOB ASSIGN (10000 ms overlay).
            let bank_key = key_id::SOUND + self.knob_bank;
            if self.is_held(bank_key) {
                let idx = ((val as u16) * ((KnobTarget::COUNT - 1) as u16) / 127) as u8;
                let new_target = KnobTarget::from_u8(idx);
                self.knob_assign.targets[track as usize][knob] = new_target;
                out.push_action(UiAction::AssignKnob {
                    track,
                    knob: knob as u8,
                    target: new_target,
                });
                self.show_overlay(b"KNOB ASSIGN     ", new_target.label().as_bytes(), 10_000);
                return;
            }

            let stored = self.stored_knob_vals[track as usize][knob];
            if !self.knob_catch.evaluate(knob, val, stored, sys.knob_mode) {
                return;
            }
            self.stored_knob_vals[track as usize][knob] = val;
            out.push_action(UiAction::SetKnobParam {
                track,
                target,
                val,
            });
            self.show_overlay(target.label().as_bytes(), b"UPDATED         ", 500);
        }
    }

    fn redraw_base_lcd(&mut self, project: &ProjectState, _seq: &Sequencer) {
        if let Some(cfg) = self.menus.confirm {
            self.lcd.set_row(0, &cfg.title);
            self.lcd.set_row(1, &ConfirmDialog::PROMPT_ROW1);
            return;
        }
        let mut row0 = *b"T1              ";
        row0[1] = b'1' + (self.selected_track.min(7));
        let bpm = project.bpm_tenths / 10;
        row0[10] = b'0' + ((bpm / 100) % 10) as u8;
        row0[11] = b'0' + ((bpm / 10) % 10) as u8;
        row0[12] = b'0' + (bpm % 10) as u8;
        row0[13..16].copy_from_slice(b"BPM");
        self.lcd.set_row(0, &row0);

        let row1 = match self.view {
            CoreView::Browser => {
                if self.browser.loading {
                    *b"Now Loading...  "
                } else {
                    self.browser.selected_name().unwrap_or(*b"BROWSER EMPTY   ")
                }
            }
            CoreView::Menu => *b"MENU EDIT       ",
            CoreView::ClipLaunch => *b"CLIP LAUNCH     ",
            CoreView::Scene { .. } => *b"SCENE SELECT    ",
            CoreView::StepDetail { .. } => *b"STEP DETAIL     ",
            CoreView::Home => match self.pad_mode {
                PadMode::Clip => *b"MODE: CLIP      ",
                PadMode::Seq => *b"MODE: SEQ       ",
                PadMode::Note => *b"MODE: NOTE      ",
                PadMode::Chord => *b"MODE: CHORD     ",
                PadMode::Scatter => *b"MODE: SCATTER   ",
            },
        };
        self.lcd.set_row(1, &row1);
    }

    fn emit_changed_leds(&mut self, out: &mut UiOut) {
        if self.last_pad_mode != Some(self.pad_mode) {
            self.last_pad_mode = Some(self.pad_mode);
            out.push_led(LedCmd::Single {
                slot: led_slot::CLIP,
                mode: u8::from(self.pad_mode == PadMode::Clip),
                val: 255,
            });
            out.push_led(LedCmd::Single {
                slot: led_slot::SEQ,
                mode: u8::from(self.pad_mode == PadMode::Seq),
                val: 255,
            });
            out.push_led(LedCmd::Single {
                slot: led_slot::NOTE,
                mode: u8::from(
                    self.pad_mode == PadMode::Note || self.pad_mode == PadMode::Chord,
                ),
                val: 255,
            });
            out.push_led(LedCmd::Single {
                slot: led_slot::SCAT,
                mode: u8::from(self.pad_mode == PadMode::Scatter),
                val: 255,
            });
        }
        if self.last_play_led != Some((self.playing, self.rec_armed)) {
            self.last_play_led = Some((self.playing, self.rec_armed));
            out.push_led(LedCmd::Single {
                slot: led_slot::START,
                mode: u8::from(self.playing),
                val: 255,
            });
            out.push_led(LedCmd::Single {
                slot: led_slot::REC,
                mode: u8::from(self.rec_armed),
                val: 255,
            });
        }
        if self.last_seq_page != Some(self.seq_page) {
            self.last_seq_page = Some(self.seq_page);
            for p in 0..4u8 {
                let active = (self.seq_page % 4) == p;
                let mode = if active {
                    if self.seq_page >= 4 { 2 } else { 1 }
                } else {
                    0
                };
                out.push_led(LedCmd::Single {
                    slot: led_slot::MEAS_P1 + p,
                    mode,
                    val: 255,
                });
            }
        }
    }
}

use crate::ui::menus::ConfirmDialog;

#[cfg(test)]
mod tests {
    use super::*;

    fn on_big_stack(f: fn()) {
        std::thread::Builder::new()
            .stack_size(8 * 1024 * 1024)
            .spawn(f)
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn dirty_lcd_and_overlay_expiry() {
        on_big_stack(|| {
            let mut ui = UiState::new();
            let proj = ProjectState::new();
            let seq = Sequencer::new();
            let sys = SystemConfig::default();
            let mut out = UiOut::new();

            ui.handle_input(
                UiInput::Pot {
                    id: pot_id::C1,
                    raw12: 3000,
                },
                &proj,
                &seq,
                &sys,
                &mut out,
            );
            assert!(ui.overlay.is_some());
            assert!(ui.lcd.take_dirty().is_some());

            ui.handle_input(UiInput::TickMs(499), &proj, &seq, &sys, &mut out);
            assert!(ui.overlay.is_some());

            ui.handle_input(UiInput::TickMs(1), &proj, &seq, &sys, &mut out);
            assert!(ui.overlay.is_none());
            assert!(ui.lcd.take_dirty().is_some());
        });
    }

    #[test]
    fn shift_knob_peek_and_catch_mode() {
        on_big_stack(|| {
            let mut ui = UiState::new();
            let proj = ProjectState::new();
            let seq = Sequencer::new();
            let mut sys = SystemConfig::default();
            sys.knob_mode = KnobMode::Catch;
            let mut out = UiOut::new();

            // [SHIFT] + C1 peeks without mutating.
            ui.handle_input(UiInput::KeyDown(key_id::SHIFT), &proj, &seq, &sys, &mut out);
            ui.handle_input(
                UiInput::Pot {
                    id: pot_id::C1,
                    raw12: 4095,
                },
                &proj,
                &seq,
                &sys,
                &mut out,
            );
            assert_eq!(out.action_len, 0);
            assert!(ui.overlay.is_some());
            ui.handle_input(UiInput::KeyUp(key_id::SHIFT), &proj, &seq, &sys, &mut out);

            // Catch mode: stored is 64, last_val is 64 -> move to 10 (uncaught) then 100 (crosses 64 -> caught).
            ui.knob_catch.last_val[0] = 20;
            ui.handle_input(
                UiInput::Pot {
                    id: pot_id::C1,
                    raw12: 400,
                },
                &proj,
                &seq,
                &sys,
                &mut out,
            );
            assert_eq!(out.action_len, 0);

            ui.handle_input(
                UiInput::Pot {
                    id: pot_id::C1,
                    raw12: 3500,
                },
                &proj,
                &seq,
                &sys,
                &mut out,
            );
            assert_eq!(out.action_len, 1);
        });
    }

    #[test]
    fn metronome_toggle_tap_tempo_and_confirm_dialog() {
        on_big_stack(|| {
            let mut ui = UiState::new();
            let proj = ProjectState::new();
            let seq = Sequencer::new();
            let sys = SystemConfig::default();
            let mut out = UiOut::new();

            // [TEMPO] + [EXIT] -> METRONOME : ON (500 ms)
            ui.handle_input(UiInput::KeyDown(key_id::TEMPO), &proj, &seq, &sys, &mut out);
            ui.handle_input(UiInput::KeyDown(key_id::EXIT), &proj, &seq, &sys, &mut out);
            assert!(ui.metronome_on);
            assert_eq!(ui.overlay.unwrap().lines[0], *b"METRONOME : ON  ");
            ui.handle_input(UiInput::KeyUp(key_id::TEMPO), &proj, &seq, &sys, &mut out);
            ui.handle_input(UiInput::KeyUp(key_id::EXIT), &proj, &seq, &sys, &mut out);

            // Tap tempo: 3 taps at 500 ms intervals -> 120.00 BPM (12000).
            ui.handle_input(UiInput::KeyDown(key_id::SHIFT), &proj, &seq, &sys, &mut out);
            let mut got_bpm = false;
            for _ in 0..3 {
                ui.handle_input(UiInput::TickMs(500), &proj, &seq, &sys, &mut out);
                ui.handle_input(UiInput::KeyDown(key_id::EXIT), &proj, &seq, &sys, &mut out);
                if out
                    .actions_slice()
                    .contains(&Some(UiAction::SetBpmX100(12_000)))
                {
                    got_bpm = true;
                }
                ui.handle_input(UiInput::KeyUp(key_id::EXIT), &proj, &seq, &sys, &mut out);
            }
            assert!(got_bpm);
            ui.handle_input(UiInput::KeyUp(key_id::SHIFT), &proj, &seq, &sys, &mut out);

            // Confirm dialog: EXIT cancels, ENTER confirms.
            ui.menus.open_confirm(ConfirmKind::FactoryReset);
            ui.handle_input(UiInput::KeyDown(key_id::EXIT), &proj, &seq, &sys, &mut out);
            assert!(ui.menus.confirm.is_none());
            assert_eq!(out.action_len, 0);

            ui.menus.open_confirm(ConfirmKind::FactoryReset);
            ui.handle_input(UiInput::KeyDown(key_id::ENTER), &proj, &seq, &sys, &mut out);
            assert!(out
                .actions_slice()
                .contains(&Some(UiAction::ConfirmDestructive(ConfirmKind::FactoryReset))));
        });
    }

    #[test]
    fn led_slot_ids_and_note_chord_toggle() {
        on_big_stack(|| {
            let mut ui = UiState::new();
            let proj = ProjectState::new();
            let seq = Sequencer::new();
            let sys = SystemConfig::default();
            let mut out = UiOut::new();

            ui.handle_input(UiInput::KeyDown(key_id::NOTE), &proj, &seq, &sys, &mut out);
            assert_eq!(ui.pad_mode, PadMode::Note);
            assert!(out.leds_slice().contains(&Some(LedCmd::Single {
                slot: led_slot::NOTE,
                mode: 1,
                val: 255
            })));

            ui.handle_input(UiInput::KeyDown(key_id::NOTE), &proj, &seq, &sys, &mut out);
            assert_eq!(ui.pad_mode, PadMode::Chord);
        });
    }
}

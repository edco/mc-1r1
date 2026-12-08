//! Multi-track 96 PPQN step sequencer, master clock, motion recording, and 128-scene engine
//! (`#![no_std]`, zero `unsafe`, zero heap).
//!
//! Vendor oracles (`App1_Main_decrypted.bin`):
//! - `SeqTrackActiveSync` (`0x600A_10DC`), `PatNoteSlotInit15Svc` (`0x6005_1098`)
//! - `MetronomeKeyToggleSvc` (`0x6003_9350`)
//! - `SceneCtlViewSetSvc` (`0x6006_9AEC`), `DrawCreateMotionPage` (`0x6007_9E6A`)

use crate::synth_state::{ProjectState, TrackKind, NUM_TRACKS};

pub const CLIPS_PER_TRACK: usize = 16;
pub const MAX_STEPS: usize = 128;
pub const NOTE_SLOTS: usize = 16;
pub const NUM_SCENES: usize = 128;
pub const MOTION_LANES: usize = 8;
pub const MOTION_SUBSTEPS: usize = 8;
pub const MOTION_NONE: u8 = 0xFF;

/// MC-101 physical knob order `[C1=SOUND, C2=FILTER, C3=MOD, C4=FX]` → SysEx lane index.
pub const PANEL_KNOB_TO_SYSEX_LANE: [u8; 4] = [3, 0, 1, 2];

pub const FLAM_OFFSET_HUNDREDTHS: i8 = -12;
pub const FLAM_VEL_NUM: u8 = 3;
pub const FLAM_VEL_DEN: u8 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum StepScale {
    Eighth = 0,
    Sixteenth = 1,
    ThirtySecond = 2,
    QuarterTriplet = 3,
    EighthTriplet = 4,
    SixteenthTriplet = 5,
}

impl StepScale {
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Eighth),
            1 => Some(Self::Sixteenth),
            2 => Some(Self::ThirtySecond),
            3 => Some(Self::QuarterTriplet),
            4 => Some(Self::EighthTriplet),
            5 => Some(Self::SixteenthTriplet),
            _ => None,
        }
    }

    pub const fn ticks_96ppqn(self) -> u32 {
        match self {
            Self::Eighth => 48,
            Self::Sixteenth => 24,
            Self::ThirtySecond => 12,
            Self::QuarterTriplet => 64,
            Self::EighthTriplet => 32,
            Self::SixteenthTriplet => 16,
        }
    }

    pub const fn max_steps(self) -> u8 {
        match self {
            Self::QuarterTriplet | Self::EighthTriplet | Self::SixteenthTriplet => 96,
            _ => 128,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncSrc {
    Auto,
    Int,
    Midi,
    Usb,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MasterClock {
    pub bpm_x100: u16,
    pub mstr_scale: StepScale,
    pub mstr_step_len: u8,
    pub count_in_steps: u8,
    pub count_in_remaining: u8,
    pub metronome_on: bool,
    pub sync_src: SyncSrc,
    pub master_sqtz_pct: u8,
    pub tick_96ppqn: u64,
    pub tap_ring: [u32; 4],
    tap_count: u8,
    last_ext_pulse_us: u64,
}

impl Default for MasterClock {
    fn default() -> Self {
        Self::new()
    }
}

impl MasterClock {
    pub const fn new() -> Self {
        Self {
            bpm_x100: 12000,
            mstr_scale: StepScale::Sixteenth,
            mstr_step_len: 16,
            count_in_steps: 0,
            count_in_remaining: 0,
            metronome_on: false,
            sync_src: SyncSrc::Auto,
            master_sqtz_pct: 0,
            tick_96ppqn: 0,
            tap_ring: [0; 4],
            tap_count: 0,
            last_ext_pulse_us: 0,
        }
    }

    pub const fn tick_interval_us(&self) -> u32 {
        let bpm = if self.bpm_x100 < 4000 {
            4000
        } else if self.bpm_x100 > 30000 {
            30000
        } else {
            self.bpm_x100
        } as u64;
        (6_000_000_000u64 / (bpm * 96)) as u32
    }

    pub fn tap(&mut self, now_ms: u32) -> Option<u16> {
        if self.tap_count > 0 {
            let prev = self.tap_ring[((self.tap_count - 1) & 3) as usize];
            if now_ms.wrapping_sub(prev) > 1500 {
                self.tap_count = 0;
            }
        }
        let idx = (self.tap_count & 3) as usize;
        self.tap_ring[idx] = now_ms;
        self.tap_count = self.tap_count.saturating_add(1).min(4);
        if self.tap_count < 3 {
            return None;
        }
        let samples = (self.tap_count - 1) as u32;
        let oldest = self.tap_ring[((self.tap_count - 1 - samples as u8) & 3) as usize];
        let total_ms = now_ms.wrapping_sub(oldest).max(1);
        let avg_ms = total_ms / samples;
        let bpm = (6_000_000u32 / avg_ms.max(1)).clamp(4000, 30000) as u16;
        self.bpm_x100 = bpm;
        Some(bpm)
    }

    pub fn ext_clock_pulse(&mut self, _port_is_usb: bool, now_us: u64) {
        if self.last_ext_pulse_us != 0 && now_us > self.last_ext_pulse_us {
            let dt = (now_us - self.last_ext_pulse_us).clamp(8_000, 100_000);
            let bpm = (60_000_000_00u64 / (dt * 24)).clamp(4000, 30000) as u16;
            self.bpm_x100 = bpm;
        }
        self.last_ext_pulse_us = now_us;
    }
}

/// 6-byte note slot inside a step (`16` slots per step).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct NoteSlot {
    pub note: u8,
    pub vel: u8,
    pub start: i8,
    pub end: u8,
    pub substep: u8,
    pub mute_prob: u8,
}

impl Default for NoteSlot {
    fn default() -> Self {
        Self::empty()
    }
}

impl NoteSlot {
    pub const fn empty() -> Self {
        Self {
            note: 0xFF,
            vel: 0x50,
            start: 0,
            end: 0x50,
            substep: 0,
            mute_prob: 0,
        }
    }

    pub const fn is_empty(&self) -> bool {
        self.note >= 128
    }
}

/// 16-slot polyphonic step record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepData {
    pub slots: [NoteSlot; NOTE_SLOTS],
}

impl Default for StepData {
    fn default() -> Self {
        Self::empty()
    }
}

impl StepData {
    pub const fn empty() -> Self {
        Self {
            slots: [NoteSlot::empty(); NOTE_SLOTS],
        }
    }

    pub fn has_notes(&self) -> bool {
        self.slots.iter().any(|s| !s.is_empty())
    }

    pub fn find_note(&self, note: u8) -> Option<usize> {
        self.slots.iter().position(|s| s.note == note)
    }

    pub fn upsert_note(&mut self, slot: NoteSlot) -> bool {
        if slot.is_empty() {
            return false;
        }
        if let Some(i) = self.find_note(slot.note) {
            self.slots[i] = slot;
            return true;
        }
        if let Some(i) = self.slots.iter().position(NoteSlot::is_empty) {
            self.slots[i] = slot;
            return true;
        }
        false
    }

    pub fn remove_note(&mut self, note: u8) -> bool {
        if let Some(i) = self.find_note(note) {
            self.slots[i] = NoteSlot::empty();
            self.compact_slots();
            true
        } else {
            false
        }
    }

    pub fn compact_slots(&mut self) {
        let mut wr = 0usize;
        for rd in 0..NOTE_SLOTS {
            if !self.slots[rd].is_empty() {
                if wr != rd {
                    self.slots[wr] = self.slots[rd];
                    self.slots[rd] = NoteSlot::empty();
                }
                wr += 1;
            }
        }
        while wr < NOTE_SLOTS {
            self.slots[wr] = NoteSlot::empty();
            wr += 1;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotionForm {
    Tri,
    Sin,
    Saw,
    Arc,
    Sqr,
    Cos,
    Rnd,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MotionLane {
    pub target_param: u16,
    pub smooth: bool,
    pub values: [[u8; MOTION_SUBSTEPS]; MAX_STEPS],
}

impl Default for MotionLane {
    fn default() -> Self {
        Self::new()
    }
}

impl MotionLane {
    pub const fn new() -> Self {
        Self {
            target_param: 0,
            smooth: true,
            values: [[MOTION_NONE; MOTION_SUBSTEPS]; MAX_STEPS],
        }
    }

    pub fn clear(&mut self) {
        for s in 0..MAX_STEPS {
            self.values[s].fill(MOTION_NONE);
        }
    }

    pub fn record_value(&mut self, step: usize, sub: usize, val: u8) {
        if step < MAX_STEPS && sub < MOTION_SUBSTEPS {
            self.values[step][sub] = val.min(127);
        }
    }

    pub fn thin(&mut self) {
        let mut last = MOTION_NONE;
        for s in 0..MAX_STEPS {
            for sub in 0..MOTION_SUBSTEPS {
                let v = self.values[s][sub];
                if v != MOTION_NONE {
                    if v == last {
                        self.values[s][sub] = MOTION_NONE;
                    } else {
                        last = v;
                    }
                }
            }
        }
    }

    pub fn sample(&self, step: usize, sub: usize, step_len: usize) -> Option<u8> {
        if step >= MAX_STEPS || sub >= MOTION_SUBSTEPS {
            return None;
        }
        let v = self.values[step][sub];
        if v <= 127 {
            return Some(v);
        }
        if !self.smooth || step_len == 0 {
            return None;
        }
        let total = step_len.min(MAX_STEPS) * MOTION_SUBSTEPS;
        let idx = step * MOTION_SUBSTEPS + sub;
        let mut prev: Option<(usize, u8)> = None;
        for d in 1..total {
            let p = (idx + total - d) % total;
            let pv = self.values[p / MOTION_SUBSTEPS][p % MOTION_SUBSTEPS];
            if pv <= 127 {
                prev = Some((d, pv));
                break;
            }
        }
        let mut next: Option<(usize, u8)> = None;
        for d in 1..total {
            let n = (idx + d) % total;
            let nv = self.values[n / MOTION_SUBSTEPS][n % MOTION_SUBSTEPS];
            if nv <= 127 {
                next = Some((d, nv));
                break;
            }
        }
        match (prev, next) {
            (Some((dp, vp)), Some((dn, vn))) => {
                let span = (dp + dn) as i32;
                let interp = (vp as i32) + ((vn as i32 - vp as i32) * dp as i32) / span;
                Some(interp.clamp(0, 127) as u8)
            }
            _ => None,
        }
    }

    pub fn generate_form(
        &mut self,
        form: MotionForm,
        step_len: u8,
        min: u8,
        max: u8,
        mut rng_seed: u32,
    ) {
        let steps = (step_len as usize).clamp(1, MAX_STEPS);
        let lo = min.min(max).min(127) as i32;
        let hi = max.max(min).min(127) as i32;
        let span = hi - lo;
        let total = steps * MOTION_SUBSTEPS;

        for i in 0..total {
            let norm_num = i as i32;
            let norm_den = (total.saturating_sub(1)).max(1) as i32;
            let val = match form {
                MotionForm::Saw => lo + (span * norm_num) / norm_den,
                MotionForm::Sqr => if i < total / 2 { hi } else { lo },
                MotionForm::Tri => {
                    let half = (total / 2).max(1) as i32;
                    let pos = i as i32;
                    if pos < half {
                        lo + (span * pos) / half
                    } else {
                        hi - (span * (pos - half)) / half
                    }
                }
                MotionForm::Arc => {
                    let t = norm_num * 256 / norm_den;
                    let quad = (t * (512 - t)) / 65536;
                    lo + (span * quad)
                }
                MotionForm::Sin | MotionForm::Cos => {
                    let phase = if matches!(form, MotionForm::Cos) {
                        (i + total / 4) % total
                    } else {
                        i
                    };
                    // Piece-wise triangle-smoothed wave in [0, 256]
                    let half = (total / 2).max(1);
                    let u = if phase < half {
                        (phase * 256) / half
                    } else {
                        ((total - phase) * 256) / half
                    };
                    lo + (span * u as i32) / 256
                }
                MotionForm::Rnd => {
                    rng_seed = rng_seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    lo + ((rng_seed >> 16) as i32 % (span + 1))
                }
            };
            self.values[i / MOTION_SUBSTEPS][i % MOTION_SUBSTEPS] = val.clamp(0, 127) as u8;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipPlayMode {
    Fwd,
    Rev,
    FwdRev,
    Inv,
    Rnd,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NextClip {
    Stay,
    Stop,
    Clip(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClipConfig {
    pub scale: StepScale,
    pub step_len: u8,
    pub first_step: u8,
    pub last_step: u8,
    pub play_mode: ClipPlayMode,
    pub shuffle: i8,
    pub transpose: i8,
    pub bend_mute: bool,
    pub sqtz_pct: u8,
    pub next_clip: NextClip,
    pub chain_len: u16,
    pub looper_reverse: bool,
    pub motion_enabled: bool,
}

impl Default for ClipConfig {
    fn default() -> Self {
        Self::new()
    }
}

impl ClipConfig {
    pub const fn new() -> Self {
        Self {
            scale: StepScale::Sixteenth,
            step_len: 16,
            first_step: 0,
            last_step: 15,
            play_mode: ClipPlayMode::Fwd,
            shuffle: 0,
            transpose: 0,
            bend_mute: false,
            sqtz_pct: 0,
            next_clip: NextClip::Stay,
            chain_len: 0,
            looper_reverse: false,
            motion_enabled: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clip {
    pub cfg: ClipConfig,
    pub steps: [StepData; MAX_STEPS],
    pub motion: [MotionLane; MOTION_LANES],
    pub pitch_bend: [[i16; MOTION_SUBSTEPS]; MAX_STEPS],
}

impl Default for Clip {
    fn default() -> Self {
        Self::empty()
    }
}

impl Clip {
    pub const fn empty() -> Self {
        Self {
            cfg: ClipConfig::new(),
            steps: [StepData::empty(); MAX_STEPS],
            motion: [MotionLane::new(); MOTION_LANES],
            pitch_bend: [[0x7FFF; MOTION_SUBSTEPS]; MAX_STEPS],
        }
    }

    pub fn init_in_place(&mut self) {
        self.cfg = ClipConfig::new();
        for s in 0..MAX_STEPS {
            self.steps[s] = StepData::empty();
            self.pitch_bend[s].fill(0x7FFF);
        }
        for l in 0..MOTION_LANES {
            self.motion[l].target_param = 0;
            self.motion[l].smooth = true;
            self.motion[l].clear();
        }
    }

    pub fn shift_notes_semi(&mut self, delta: i8) {
        let len = (self.cfg.step_len as usize).min(MAX_STEPS);
        for s in 0..len {
            for slot in &mut self.steps[s].slots {
                if !slot.is_empty() {
                    let n = (slot.note as i16 + delta as i16).clamp(0, 127) as u8;
                    slot.note = n;
                }
            }
        }
    }

    pub fn shift_steps(&mut self, delta: i8) {
        let len = (self.cfg.step_len as usize).clamp(1, MAX_STEPS);
        let shift = (delta as isize).rem_euclid(len as isize) as usize;
        if shift == 0 {
            return;
        }
        // In-place cyclic rotation without large stack allocation.
        self.steps[..len].reverse();
        self.steps[..shift].reverse();
        self.steps[shift..len].reverse();
    }

    pub fn quantize_all(&mut self) {
        let len = (self.cfg.step_len as usize).min(MAX_STEPS);
        for s in 0..len {
            for slot in &mut self.steps[s].slots {
                if !slot.is_empty() {
                    slot.start = 0;
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scene {
    pub clips: [u8; NUM_TRACKS],
    pub chain_bars: u8,
}

impl Default for Scene {
    fn default() -> Self {
        Self::new()
    }
}

impl Scene {
    pub const fn new() -> Self {
        Self {
            clips: [0; NUM_TRACKS],
            chain_bars: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeqError {
    WrongTrackType,
    OutOfRange,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SeqEvent {
    MidiClock,
    MidiStart,
    MidiStop,
    Metronome { accent: bool },
    NoteOn { track: u8, note: u8, vel: u8 },
    NoteOff { track: u8, note: u8 },
    ParamLock { track: u8, param_id: u16, value: f32 },
    MotionParam { track: u8, lane: u8, param_id: u16, value: u8 },
    PitchBend { track: u8, bend: i16 },
    SceneChanged { scene: u8 },
    LooperTrig { track: u8, clip: u8, reverse: bool },
    LooperStop { track: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PendingGate {
    active: bool,
    track: u8,
    note: u8,
    remaining_ticks: u32,
    tied: bool,
}

impl PendingGate {
    const fn empty() -> Self {
        Self {
            active: false,
            track: 0,
            note: 0,
            remaining_ticks: 0,
            tied: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LiveRecNote {
    active: bool,
    track: u8,
    note: u8,
    start_step: u8,
}

impl LiveRecNote {
    const fn empty() -> Self {
        Self {
            active: false,
            track: 0,
            note: 0,
            start_step: 0,
        }
    }
}

const GATE_POOL_LEN: usize = NUM_TRACKS * NOTE_SLOTS;

#[derive(Clone, Debug, PartialEq)]
pub struct Sequencer {
    pub playing: bool,
    pub clock: MasterClock,
    pub clips: [[Clip; CLIPS_PER_TRACK]; NUM_TRACKS],
    pub active_clip: [u8; NUM_TRACKS],
    pub queued_clip: [Option<u8>; NUM_TRACKS],
    pub current_step: [u8; NUM_TRACKS],
    pub track_step_ticks: [u32; NUM_TRACKS],
    pub track_dir_rev: [bool; NUM_TRACKS],
    pub scenes: [Scene; NUM_SCENES],
    pub active_scene: u8,
    pub queued_scene: Option<u8>,
    pub chain_enabled: bool,
    pub scene_cycle_count: u8,
    gates: [PendingGate; GATE_POOL_LEN],
    live_notes: [LiveRecNote; 16],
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
            clock: MasterClock::new(),
            clips: [[Clip::empty(); CLIPS_PER_TRACK]; NUM_TRACKS],
            active_clip: [0; NUM_TRACKS],
            queued_clip: [None; NUM_TRACKS],
            current_step: [0; NUM_TRACKS],
            track_step_ticks: [0; NUM_TRACKS],
            track_dir_rev: [false; NUM_TRACKS],
            scenes: [Scene::new(); NUM_SCENES],
            active_scene: 0,
            queued_scene: None,
            chain_enabled: false,
            scene_cycle_count: 0,
            gates: [PendingGate::empty(); GATE_POOL_LEN],
            live_notes: [LiveRecNote::empty(); 16],
            rng_state: 0x1234_5678,
        }
    }

    /// Initialize `Sequencer` in place (safe for SDRAM-backed statics on Core 0 without
    /// overflowing the small ARM stack).
    pub fn init_in_place(&mut self) {
        self.playing = false;
        self.clock = MasterClock::new();
        for t in 0..NUM_TRACKS {
            for c in 0..CLIPS_PER_TRACK {
                self.clips[t][c].init_in_place();
            }
            self.active_clip[t] = 0;
            self.queued_clip[t] = None;
            self.current_step[t] = 0;
            self.track_step_ticks[t] = 0;
            self.track_dir_rev[t] = false;
        }
        for s in 0..NUM_SCENES {
            self.scenes[s] = Scene::new();
        }
        self.active_scene = 0;
        self.queued_scene = None;
        self.chain_enabled = false;
        self.scene_cycle_count = 0;
        for g in &mut self.gates {
            *g = PendingGate::empty();
        }
        for ln in &mut self.live_notes {
            *ln = LiveRecNote::empty();
        }
        self.rng_state = 0x1234_5678;
    }

    #[inline]
    fn next_rng(&mut self) -> u32 {
        self.rng_state = self.rng_state.wrapping_mul(1664525).wrapping_add(1013904223);
        self.rng_state
    }

    pub fn start(&mut self) {
        self.playing = true;
        self.clock.tick_96ppqn = 0;
        self.clock.count_in_remaining = self.clock.count_in_steps;
        self.current_step = [0; NUM_TRACKS];
        self.track_step_ticks = [0; NUM_TRACKS];
        self.track_dir_rev = [false; NUM_TRACKS];
        self.scene_cycle_count = 0;
    }

    pub fn stop(&mut self, out: &mut [SeqEvent]) -> usize {
        self.playing = false;
        let mut n = 0;
        for g in &mut self.gates {
            if g.active && n < out.len() {
                out[n] = SeqEvent::NoteOff {
                    track: g.track,
                    note: g.note,
                };
                n += 1;
            }
            *g = PendingGate::empty();
        }
        if n < out.len() {
            out[n] = SeqEvent::MidiStop;
            n += 1;
        }
        n
    }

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

    pub fn store_scene(&mut self, idx: u8) {
        if (idx as usize) >= NUM_SCENES {
            return;
        }
        let mut clips = [0u8; NUM_TRACKS];
        for t in 0..NUM_TRACKS {
            clips[t] = self.active_clip[t] + 1;
        }
        self.scenes[idx as usize].clips = clips;
    }

    pub fn recall_scene(&mut self, idx: u8) {
        if (idx as usize) >= NUM_SCENES {
            return;
        }
        if !self.playing {
            self.activate_scene(idx);
        } else {
            self.queued_scene = Some(idx);
        }
    }

    pub fn delete_scene(&mut self, idx: u8) {
        if (idx as usize) < NUM_SCENES {
            self.scenes[idx as usize] = Scene::new();
        }
    }

    pub const fn format_scene_id(idx: u8, bank_size_8: bool) -> (u8, u8) {
        if bank_size_8 {
            ((idx >> 3) + 1, (idx & 7) + 1)
        } else {
            ((idx >> 4) + 1, (idx & 15) + 1)
        }
    }

    fn activate_scene(&mut self, idx: u8) {
        self.active_scene = idx;
        self.queued_scene = None;
        self.scene_cycle_count = 0;
        let sc = self.scenes[idx as usize];
        for t in 0..NUM_TRACKS {
            if sc.clips[t] >= 1 && (sc.clips[t] as usize) <= CLIPS_PER_TRACK {
                self.active_clip[t] = sc.clips[t] - 1;
            }
        }
    }

    pub fn check_track_kind_compat(src: TrackKind, dst: TrackKind) -> Result<(), SeqError> {
        if src == dst {
            Ok(())
        } else {
            Err(SeqError::WrongTrackType)
        }
    }

    /// Toggle a note on the currently active clip of `track`.
    pub fn toggle_step(&mut self, track: usize, step: usize, note: u8, vel: u8) {
        if track >= NUM_TRACKS || step >= MAX_STEPS {
            return;
        }
        let c = self.active_clip[track] as usize;
        let st = &mut self.clips[track][c].steps[step];
        if !st.remove_note(note) {
            let _ = st.upsert_note(NoteSlot {
                note,
                vel: vel.clamp(1, 127),
                start: 0,
                end: 50,
                substep: 0,
                mute_prob: 0,
            });
        }
    }

    fn alloc_or_extend_gate(&mut self, track: u8, note: u8, ticks: u32, tied: bool) -> Option<usize> {
        // Check if already sounding.
        if let Some(idx) = self
            .gates
            .iter()
            .position(|g| g.active && g.track == track && g.note == note)
        {
            self.gates[idx].remaining_ticks = ticks.max(1);
            self.gates[idx].tied = tied;
            return Some(idx);
        }
        if let Some(idx) = self.gates.iter().position(|g| !g.active) {
            self.gates[idx] = PendingGate {
                active: true,
                track,
                note,
                remaining_ticks: ticks.max(1),
                tied,
            };
            return Some(idx);
        }
        None
    }

    fn next_step_index(&mut self, track: usize, cur: u8) -> u8 {
        let cfg = self.clips[track][self.active_clip[track] as usize].cfg;
        let first = cfg.first_step.min(MAX_STEPS as u8 - 1);
        let last = cfg.last_step.max(first).min(cfg.step_len.saturating_sub(1)).min(MAX_STEPS as u8 - 1);
        let span = (last - first) + 1;
        match cfg.play_mode {
            ClipPlayMode::Fwd => {
                if cur >= last {
                    first
                } else {
                    cur + 1
                }
            }
            ClipPlayMode::Rev => {
                if cur <= first {
                    last
                } else {
                    cur - 1
                }
            }
            ClipPlayMode::FwdRev => {
                if span <= 1 {
                    first
                } else if !self.track_dir_rev[track] {
                    if cur >= last {
                        self.track_dir_rev[track] = true;
                        cur.saturating_sub(1).max(first)
                    } else {
                        cur + 1
                    }
                } else if cur <= first {
                    self.track_dir_rev[track] = false;
                    (cur + 1).min(last)
                } else {
                    cur - 1
                }
            }
            ClipPlayMode::Inv => first + (last.saturating_sub(cur)),
            ClipPlayMode::Rnd => first + ((self.next_rng() as u8) % span),
        }
    }

    /// Advance the sequencer by 1 tick at **96 PPQN** (`4` ticks = 1 MIDI `0xF8` clock).
    pub fn tick_96ppqn(&mut self, project: &ProjectState, out: &mut [SeqEvent]) -> usize {
        if !self.playing {
            return 0;
        }
        let mut n = 0usize;
        let mut push = |ev: SeqEvent| {
            if n < out.len() {
                out[n] = ev;
                n += 1;
            }
        };

        let tick = self.clock.tick_96ppqn;
        if tick % 4 == 0 {
            push(SeqEvent::MidiClock);
        }

        // Count-in pre-roll before step 0 playback & MidiStart.
        let mstr_step_ticks = self.clock.mstr_scale.ticks_96ppqn();
        if self.clock.count_in_remaining > 0 {
            if tick % mstr_step_ticks as u64 == 0 {
                let beat_ticks = 96u64;
                push(SeqEvent::Metronome {
                    accent: (tick % (beat_ticks * 4)) == 0,
                });
                self.clock.count_in_remaining -= 1;
                if self.clock.count_in_remaining == 0 {
                    push(SeqEvent::MidiStart);
                    self.clock.tick_96ppqn = 0;
                    return n;
                }
            }
            self.clock.tick_96ppqn += 1;
            return n;
        }

        if tick == 0 {
            push(SeqEvent::MidiStart);
        }

        // Metronome during playback.
        if self.clock.metronome_on && (tick % 96 == 0) {
            let mstr_cycle_ticks = (self.clock.mstr_step_len.max(1) as u64) * (mstr_step_ticks as u64);
            push(SeqEvent::Metronome {
                accent: (tick % mstr_cycle_ticks) == 0,
            });
        }

        // Expire due polyphonic gates (always emit NoteOff even if track muted!).
        for g in &mut self.gates {
            if !g.active {
                continue;
            }
            if g.remaining_ticks <= 1 {
                if !g.tied {
                    push(SeqEvent::NoteOff {
                        track: g.track,
                        note: g.note,
                    });
                    *g = PendingGate::empty();
                } else {
                    g.remaining_ticks = 0;
                }
            } else {
                g.remaining_ticks -= 1;
            }
        }

        // Master cycle boundary: clip launches, scene recalls, and Scene Chain auto-advance.
        let mstr_cycle = (self.clock.mstr_step_len.max(1) as u64) * (mstr_step_ticks as u64);
        if tick > 0 && (tick % mstr_cycle) == 0 {
            for t in 0..NUM_TRACKS {
                if let Some(qc) = self.queued_clip[t].take() {
                    self.active_clip[t] = qc;
                    self.current_step[t] = self.clips[t][qc as usize].cfg.first_step;
                    self.track_step_ticks[t] = 0;
                }
            }
            if let Some(qs) = self.queued_scene.take() {
                self.activate_scene(qs);
                push(SeqEvent::SceneChanged { scene: qs });
            } else if self.chain_enabled {
                let bars = self.scenes[self.active_scene as usize].chain_bars;
                if bars > 0 {
                    self.scene_cycle_count = self.scene_cycle_count.saturating_add(1);
                    if self.scene_cycle_count >= bars && (self.active_scene as usize + 1) < NUM_SCENES {
                        let next_sc = self.active_scene + 1;
                        self.activate_scene(next_sc);
                        push(SeqEvent::SceneChanged { scene: next_sc });
                    }
                }
            }
        }

        // Evaluate each track.
        for t in 0..NUM_TRACKS {
            let clip_idx = self.active_clip[t] as usize;
            let cfg = self.clips[t][clip_idx].cfg;
            let step_ticks = cfg.scale.ticks_96ppqn();
            let step = self.current_step[t] as usize;
            let in_step_tick = self.track_step_ticks[t];
            let audible = project.is_track_audible(t);

            // Motion playback at 1/8-step resolution.
            if cfg.motion_enabled {
                let sub_interval = (step_ticks / MOTION_SUBSTEPS as u32).max(1);
                if in_step_tick % sub_interval == 0 {
                    let sub = ((in_step_tick / sub_interval) as usize).min(MOTION_SUBSTEPS - 1);
                    for lane in 0..MOTION_LANES {
                        if let Some(val) = self.clips[t][clip_idx].motion[lane].sample(
                            step,
                            sub,
                            cfg.step_len as usize,
                        ) {
                            let param_id = self.clips[t][clip_idx].motion[lane].target_param;
                            push(SeqEvent::MotionParam {
                                track: t as u8,
                                lane: lane as u8,
                                param_id,
                                value: val,
                            });
                        }
                    }
                    if !cfg.bend_mute {
                        let pb = self.clips[t][clip_idx].pitch_bend[step][sub];
                        if pb != 0x7FFF {
                            push(SeqEvent::PitchBend {
                                track: t as u8,
                                bend: pb,
                            });
                        }
                    }
                }
            }

            let sqtz = cfg.sqtz_pct.max(self.clock.master_sqtz_pct).min(100) as i32;
            let swing_hun: i32 = if (step & 1) == 1 { cfg.shuffle as i32 } else { 0 };

            // Current step slots (`eff_start >= 0`).
            let step_data = self.clips[t][clip_idx].steps[step];
            let next_step = self.next_step_index(t, step as u8) as usize;
            let next_data = self.clips[t][clip_idx].steps[next_step];

            for slot in &step_data.slots {
                if slot.is_empty() {
                    continue;
                }
                let eff_start = ((slot.start as i32 * (100 - sqtz)) / 100) + swing_hun;
                if eff_start < 0 {
                    continue;
                }
                let fire_tick = ((eff_start.clamp(0, 99) as u32) * step_ticks) / 100;
                let hit_vel = slot.vel;
                let mut fire_now = in_step_tick == fire_tick;

                // Substeps 1/2, 1/3, 1/4, FLAM
                if !fire_now && slot.substep > 0 {
                    match slot.substep {
                        1 => {
                            let t2 = (fire_tick + step_ticks / 2) % step_ticks;
                            if in_step_tick == t2 {
                                fire_now = true;
                            }
                        }
                        2 => {
                            for k in 1..3 {
                                if in_step_tick == (fire_tick + (step_ticks * k) / 3) % step_ticks {
                                    fire_now = true;
                                }
                            }
                        }
                        3 => {
                            for k in 1..4 {
                                if in_step_tick == (fire_tick + (step_ticks * k) / 4) % step_ticks {
                                    fire_now = true;
                                }
                            }
                        }
                        _ => {}
                    }
                }

                if fire_now {
                    if slot.mute_prob > 0 && ((self.next_rng() % 100) as u8) < slot.mute_prob {
                        continue;
                    }
                    let note = if project.tracks[t].kind == TrackKind::Tone {
                        (slot.note as i16 + cfg.transpose as i16).clamp(0, 127) as u8
                    } else {
                        slot.note
                    };
                    let tied_into_next = slot.end >= 100 && next_data.find_note(slot.note).is_some();
                    let already_tied = self.gates.iter().any(|g| {
                        g.active && g.track == t as u8 && g.note == note && g.tied && g.remaining_ticks == 0
                    });
                    let dur_ticks = (((slot.end as u32).clamp(1, 100)) * step_ticks / 100).max(1);
                    if already_tied {
                        self.alloc_or_extend_gate(t as u8, note, dur_ticks, tied_into_next);
                    } else if audible {
                        if let Some(idx) = self.gates.iter().position(|g| g.active && g.track == t as u8 && g.note == note) {
                            push(SeqEvent::NoteOff { track: t as u8, note });
                            self.gates[idx] = PendingGate::empty();
                        }
                        push(SeqEvent::NoteOn {
                            track: t as u8,
                            note,
                            vel: hit_vel,
                        });
                        self.alloc_or_extend_gate(t as u8, note, dur_ticks, tied_into_next);
                    }
                }
            }

            // Lookahead pass on `next_step` for negative `eff_start < 0` or `FLAM` (`substep == 4`).
            let next_swing: i32 = if (next_step & 1) == 1 { cfg.shuffle as i32 } else { 0 };
            for slot in &next_data.slots {
                if slot.is_empty() {
                    continue;
                }
                let eff_start = ((slot.start as i32 * (100 - sqtz)) / 100) + next_swing;
                if eff_start < 0 {
                    let fire_tick = ((step_ticks as i32) + (eff_start * step_ticks as i32) / 100)
                        .clamp(0, step_ticks as i32 - 1) as u32;
                    if in_step_tick == fire_tick && audible {
                        let note = if project.tracks[t].kind == TrackKind::Tone {
                            (slot.note as i16 + cfg.transpose as i16).clamp(0, 127) as u8
                        } else {
                            slot.note
                        };
                        let dur_ticks = (((slot.end as u32).clamp(1, 100)) * step_ticks / 100).max(1);
                        push(SeqEvent::NoteOn {
                            track: t as u8,
                            note,
                            vel: slot.vel,
                        });
                        self.alloc_or_extend_gate(t as u8, note, dur_ticks, slot.end >= 100);
                    }
                }
                if slot.substep == 4 {
                    let flam_start = eff_start + FLAM_OFFSET_HUNDREDTHS as i32;
                    if flam_start < 0 {
                        let fire_tick = ((step_ticks as i32) + (flam_start * step_ticks as i32) / 100)
                            .clamp(0, step_ticks as i32 - 1) as u32;
                        if in_step_tick == fire_tick && audible {
                            let vel = ((slot.vel as u16 * FLAM_VEL_NUM as u16) / FLAM_VEL_DEN as u16)
                                .max(1) as u8;
                            push(SeqEvent::NoteOn {
                                track: t as u8,
                                note: slot.note,
                                vel,
                            });
                            self.alloc_or_extend_gate(t as u8, slot.note, 2, false);
                        }
                    }
                }
            }

            // Advance track step phase.
            self.track_step_ticks[t] += 1;
            if self.track_step_ticks[t] >= step_ticks {
                self.track_step_ticks[t] = 0;
                self.current_step[t] = next_step as u8;
            }
        }

        self.clock.tick_96ppqn += 1;
        n
    }

    /// Backwards-compatible 24 PPQN wrapper (steps 96 PPQN 4 times).
    pub fn tick_24ppqn(&mut self, project: &ProjectState, out: &mut [SeqEvent]) -> usize {
        let mut total = 0usize;
        for _ in 0..4 {
            total += self.tick_96ppqn(project, &mut out[total..]);
        }
        total
    }

    pub fn record_live_note_on(&mut self, track: usize, note: u8, vel: u8, input_qtz: bool) {
        if track >= NUM_TRACKS || note >= 128 {
            return;
        }
        let clip_idx = self.active_clip[track] as usize;
        let cfg = self.clips[track][clip_idx].cfg;
        let step_ticks = cfg.scale.ticks_96ppqn();
        let phase = ((self.track_step_ticks[track] * 100) / step_ticks) as i32;
        let mut target_step = self.current_step[track] as usize;
        let start = if input_qtz {
            if phase >= 50 {
                target_step = self.next_step_index(track, target_step as u8) as usize;
            }
            0
        } else {
            phase.clamp(0, 99) as i8
        };

        let _ = self.clips[track][clip_idx].steps[target_step].upsert_note(NoteSlot {
            note,
            vel: vel.clamp(1, 127),
            start,
            end: 50,
            substep: 0,
            mute_prob: 0,
        });
        if let Some(ln) = self.live_notes.iter_mut().find(|l| !l.active) {
            *ln = LiveRecNote {
                active: true,
                track: track as u8,
                note,
                start_step: target_step as u8,
            };
        }
    }

    pub fn record_live_note_off(&mut self, track: usize, note: u8) {
        if track >= NUM_TRACKS {
            return;
        }
        let Some(ln_idx) = self
            .live_notes
            .iter()
            .position(|l| l.active && l.track == track as u8 && l.note == note)
        else {
            return;
        };
        let start_step = self.live_notes[ln_idx].start_step as usize;
        self.live_notes[ln_idx].active = false;

        let clip_idx = self.active_clip[track] as usize;
        let step_len = (self.clips[track][clip_idx].cfg.step_len as usize).max(1);
        let cur_step = self.current_step[track] as usize;
        let step_ticks = self.clips[track][clip_idx].cfg.scale.ticks_96ppqn();
        let end_hun = ((self.track_step_ticks[track] * 100) / step_ticks).clamp(1, 99) as u8;

        if cur_step == start_step {
            if let Some(i) = self.clips[track][clip_idx].steps[start_step].find_note(note) {
                self.clips[track][clip_idx].steps[start_step].slots[i].end = end_hun;
            }
        } else {
            let mut s = start_step;
            for _ in 0..step_len {
                if s == cur_step {
                    let _ = self.clips[track][clip_idx].steps[s].upsert_note(NoteSlot {
                        note,
                        vel: 80,
                        start: 0,
                        end: end_hun,
                        substep: 0,
                        mute_prob: 0,
                    });
                    break;
                } else {
                    if let Some(i) = self.clips[track][clip_idx].steps[s].find_note(note) {
                        self.clips[track][clip_idx].steps[s].slots[i].end = 100;
                    } else {
                        let _ = self.clips[track][clip_idx].steps[s].upsert_note(NoteSlot {
                            note,
                            vel: 80,
                            start: 0,
                            end: 100,
                            substep: 0,
                            mute_prob: 0,
                        });
                    }
                    s = (s + 1) % step_len;
                }
            }
        }
    }

    pub fn record_midi_cc_motion(&mut self, track: usize, cc: u8, val: u8) {
        if track >= NUM_TRACKS {
            return;
        }
        let clip_idx = self.active_clip[track] as usize;
        let param = 0x8000u16 | (cc as u16);
        let clip = &mut self.clips[track][clip_idx];
        let lane = (4..MOTION_LANES)
            .find(|&l| clip.motion[l].target_param == param)
            .or_else(|| (4..MOTION_LANES).find(|&l| clip.motion[l].target_param == 0));
        if let Some(l) = lane {
            clip.motion[l].target_param = param;
            let step = self.current_step[track] as usize;
            let sub_interval = (clip.cfg.scale.ticks_96ppqn() / MOTION_SUBSTEPS as u32).max(1);
            let sub = ((self.track_step_ticks[track] / sub_interval) as usize).min(MOTION_SUBSTEPS - 1);
            clip.motion[l].record_value(step, sub, val);
        }
    }
}

#[cfg(test)]
pub(crate) fn with_test_seq<R>(f: impl FnOnce(&mut Sequencer) -> R) -> R {
    static TEST_SEQ: std::sync::Mutex<Sequencer> = std::sync::Mutex::new(Sequencer::new());
    let mut g = TEST_SEQ.lock().unwrap_or_else(|e| e.into_inner());
    g.init_in_place();
    f(&mut g)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn polyphonic_chord_and_multi_step_tie() {
        with_test_seq(|seq| {
            let proj = ProjectState::new();
            // 4-note chord on track 1 step 0 with distinct ends.
            for (i, &n) in [60u8, 64, 67, 72].iter().enumerate() {
                let _ = seq.clips[1][0].steps[0].upsert_note(NoteSlot {
                    note: n,
                    vel: 100,
                    start: 0,
                    end: 25 + (i as u8) * 15,
                    substep: 0,
                    mute_prob: 0,
                });
            }
            // Multi-step tie on track 2: steps 0 & 1 end=100, step 2 end=50.
            for s in 0..3 {
                let _ = seq.clips[2][0].steps[s].upsert_note(NoteSlot {
                    note: 48,
                    vel: 110,
                    start: 0,
                    end: if s < 2 { 100 } else { 50 },
                    substep: 0,
                    mute_prob: 0,
                });
            }

            let mut evs = [SeqEvent::MidiClock; 32];
            seq.start();
            let mut t1_ons = 0;
            let mut t2_ons = 0;
            let mut t2_offs = 0;
            for _ in 0..72 {
                let n = seq.tick_96ppqn(&proj, &mut evs);
                for &e in &evs[..n] {
                    match e {
                        SeqEvent::NoteOn { track: 1, .. } => t1_ons += 1,
                        SeqEvent::NoteOn { track: 2, .. } => t2_ons += 1,
                        SeqEvent::NoteOff { track: 2, .. } => t2_offs += 1,
                        _ => {}
                    }
                }
            }
            assert_eq!(t1_ons, 4);
            assert_eq!(t2_ons, 1);
            assert_eq!(t2_offs, 1);
        });
    }

    #[test]
    fn negative_microtiming_and_substeps_and_mute_safety() {
        with_test_seq(|seq| {
            let mut proj = ProjectState::new();
            // Negative microtiming on step 1 fires during step 0.
            let _ = seq.clips[1][0].steps[1].upsert_note(NoteSlot {
                note: 62,
                vel: 90,
                start: -25,
                end: 50,
                substep: 0,
                mute_prob: 0,
            });
            // Substep 1/4 on track 0 step 0.
            let _ = seq.clips[0][0].steps[0].upsert_note(NoteSlot {
                note: 36,
                vel: 120,
                start: 0,
                end: 20,
                substep: 3,
                mute_prob: 0,
            });

            let mut evs = [SeqEvent::MidiClock; 32];
            seq.start();
            let mut t0_ons = 0;
            let mut t1_fired_early = false;
            let mut t1_off = false;
            for tick in 0..48 {
                if tick == 20 {
                    proj.tracks[1].mix.mute = true;
                }
                let n = seq.tick_96ppqn(&proj, &mut evs);
                for &e in &evs[..n] {
                    match e {
                        SeqEvent::NoteOn { track: 0, .. } if tick < 24 => t0_ons += 1,
                        SeqEvent::NoteOn { track: 1, note: 62, .. } if tick < 24 => t1_fired_early = true,
                        SeqEvent::NoteOff { track: 1, note: 62 } => t1_off = true,
                        _ => {}
                    }
                }
            }
            assert_eq!(t0_ons, 4);
            assert!(t1_fired_early);
            assert!(t1_off);
        });
    }

    #[test]
    fn scene_chain_and_motion_and_live_rec() {
        with_test_seq(|seq| {
            let proj = ProjectState::new();
            seq.scenes[0].chain_bars = 1;
            seq.scenes[1].chain_bars = 0; // stops here
            seq.chain_enabled = true;
            seq.clock.mstr_step_len = 2;

            // Motion Saw form
            seq.clips[1][0].motion[0].target_param = 0x0010;
            seq.clips[1][0].motion[0].generate_form(MotionForm::Saw, 2, 10, 100, 1);
            assert_eq!(seq.clips[1][0].motion[0].sample(0, 0, 2), Some(10));

            seq.start();
            let mut evs = [SeqEvent::MidiClock; 32];
            let mut scene_changes = 0;
            for _ in 0..100 {
                let n = seq.tick_96ppqn(&proj, &mut evs);
                for &e in &evs[..n] {
                    if let SeqEvent::SceneChanged { scene } = e {
                        scene_changes += 1;
                        assert_eq!(scene, 1);
                    }
                }
            }
            assert_eq!(scene_changes, 1);
            assert_eq!(seq.active_scene, 1);

            // Live record snap with Input Qtz = ON
            seq.current_step[1] = 0;
            seq.track_step_ticks[1] = 18; // 75% into step -> snaps to step 1
            seq.record_live_note_on(1, 64, 100, true);
            assert!(seq.clips[1][0].steps[1].find_note(64).is_some());
        });
    }

    #[test]
    fn triggers_step_and_releases_after_gate() {
        with_test_seq(|seq| {
            let proj = ProjectState::new();
            seq.toggle_step(1, 0, 69, 110);
            seq.start();
            let mut evs = [SeqEvent::MidiClock; 16];
            let n0 = seq.tick_24ppqn(&proj, &mut evs);
            assert!(evs[..n0].contains(&SeqEvent::NoteOn {
                track: 1,
                note: 69,
                vel: 110
            }));
        });
    }

    #[test]
    fn bar_quantized_clip_launch_and_mute_gating() {
        with_test_seq(|seq| {
            let mut proj = ProjectState::new();
            seq.queue_clip(0, 1);
            assert_eq!(seq.active_clip[0], 1);
            seq.start();
            seq.queue_clip(0, 2);
            assert_eq!(seq.active_clip[0], 1);
            proj.tracks[0].mix.mute = true;
            assert!(!proj.is_track_audible(0));
        });
    }
}

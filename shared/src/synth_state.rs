//! Pure-Rust `#![no_std]` 4-track synth & project state model + polyphonic voice allocator.
//!
//! Single source of truth for Core 0's `ProjectState` (`CORE0_APP_ARCH.md` §2–3) and
//! Core 1's control-rate voice allocator. Zero MMIO or `unsafe`; 100% host-testable.

use crate::ipc_msg::C0Cmd;

/// MC-101 hardware track count (Tracks 1–4).
pub const NUM_TRACKS: usize = 4;

/// Stable synth parameter IDs for `C0Cmd::SetParam`.
pub mod param_id {
    pub const OSC_WAVE: u16 = 0x0001;
    pub const FILTER_CUTOFF: u16 = 0x0010;
    pub const FILTER_RESO: u16 = 0x0011;
    pub const AMP_ATTACK_MS: u16 = 0x0020;
    pub const AMP_DECAY_MS: u16 = 0x0021;
    pub const AMP_SUSTAIN: u16 = 0x0022;
    pub const AMP_RELEASE_MS: u16 = 0x0023;
    pub const LFO_RATE_HZ: u16 = 0x0030;
    pub const LFO_DEPTH: u16 = 0x0031;
}

/// MC-101 track engine type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum TrackKind {
    Tone = 0,
    Drum = 1,
    Looper = 2,
}

impl TrackKind {
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Tone),
            1 => Some(Self::Drum),
            2 => Some(Self::Looper),
            _ => None,
        }
    }
}

/// Oscillator waveform for clean-room VA synth tracks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum OscWave {
    Saw = 0,
    Square = 1,
    Triangle = 2,
    Sine = 3,
}

impl OscWave {
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Saw),
            1 => Some(Self::Square),
            2 => Some(Self::Triangle),
            3 => Some(Self::Sine),
            _ => None,
        }
    }
}

/// Per-track mixer strip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrackMix {
    /// Channel fader (`0..=127`, default `100`).
    pub level: u8,
    /// Pan (`-64..=63`, `0` = center).
    pub pan: i8,
    pub mute: bool,
    pub solo: bool,
    pub reverb_send: u8,
    pub delay_send: u8,
}

impl Default for TrackMix {
    fn default() -> Self {
        Self::new()
    }
}

impl TrackMix {
    pub const fn new() -> Self {
        Self {
            level: 100,
            pan: 0,
            mute: false,
            solo: false,
            reverb_send: 0,
            delay_send: 0,
        }
    }

    /// Encode this strip as a `C0Cmd::SetTrackMix` for Core 1.
    pub fn to_ipc_cmd(&self, track: u8) -> C0Cmd {
        let mute_solo = (u32::from(self.mute)) | (u32::from(self.solo) << 1);
        C0Cmd::SetTrackMix {
            track: track.min((NUM_TRACKS - 1) as u8),
            gain: (self.level.min(127) as f32) / 127.0,
            pan: (self.pan.clamp(-64, 63) as f32) / 64.0,
            mute_solo,
        }
    }
}

/// Clean-room subtractive synth patch parameters for a track.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SynthPatch {
    pub wave: OscWave,
    /// Normalized filter cutoff (`0.0..=1.0`).
    pub cutoff: f32,
    /// Normalized filter resonance (`0.0..=1.0`).
    pub resonance: f32,
    pub attack_ms: f32,
    pub decay_ms: f32,
    pub sustain: f32,
    pub release_ms: f32,
    pub lfo_rate_hz: f32,
    pub lfo_depth: f32,
}

impl Default for SynthPatch {
    fn default() -> Self {
        Self::new()
    }
}

impl SynthPatch {
    pub const fn new() -> Self {
        Self {
            wave: OscWave::Saw,
            cutoff: 0.75,
            resonance: 0.15,
            attack_ms: 5.0,
            decay_ms: 120.0,
            sustain: 0.7,
            release_ms: 150.0,
            lfo_rate_hz: 2.0,
            lfo_depth: 0.0,
        }
    }

    /// Update a parameter by `param_id`, clamp to valid bounds, and return the `C0Cmd::SetParam` delta.
    pub fn apply_param(&mut self, track: u8, id: u16, value: f32) -> Option<C0Cmd> {
        let clamped = match id {
            param_id::OSC_WAVE => {
                let w = OscWave::from_u8((value as u8).min(3)).unwrap_or(OscWave::Saw);
                self.wave = w;
                w as u8 as f32
            }
            param_id::FILTER_CUTOFF => {
                self.cutoff = value.clamp(0.0, 1.0);
                self.cutoff
            }
            param_id::FILTER_RESO => {
                self.resonance = value.clamp(0.0, 1.0);
                self.resonance
            }
            param_id::AMP_ATTACK_MS => {
                self.attack_ms = value.clamp(0.5, 5000.0);
                self.attack_ms
            }
            param_id::AMP_DECAY_MS => {
                self.decay_ms = value.clamp(1.0, 5000.0);
                self.decay_ms
            }
            param_id::AMP_SUSTAIN => {
                self.sustain = value.clamp(0.0, 1.0);
                self.sustain
            }
            param_id::AMP_RELEASE_MS => {
                self.release_ms = value.clamp(1.0, 10000.0);
                self.release_ms
            }
            param_id::LFO_RATE_HZ => {
                self.lfo_rate_hz = value.clamp(0.05, 40.0);
                self.lfo_rate_hz
            }
            param_id::LFO_DEPTH => {
                self.lfo_depth = value.clamp(0.0, 1.0);
                self.lfo_depth
            }
            _ => return None,
        };
        Some(C0Cmd::SetParam {
            track,
            param_id: id,
            value: clamped,
        })
    }
}

/// Complete state of one track.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrackState {
    pub kind: TrackKind,
    pub midi_channel: u8,
    pub mix: TrackMix,
    pub patch: SynthPatch,
}

impl TrackState {
    pub const fn new(kind: TrackKind, midi_channel: u8) -> Self {
        Self {
            kind,
            midi_channel,
            mix: TrackMix::new(),
            patch: SynthPatch::new(),
        }
    }
}

/// Top-level MC-1R1 4-track project state.
#[derive(Clone, Debug, PartialEq)]
pub struct ProjectState {
    pub tracks: [TrackState; NUM_TRACKS],
    /// Tempo in tenths of a BPM (`1200` = `120.0 BPM`, range `400..=3000`).
    pub bpm_tenths: u16,
    /// Swing percentage (`50` = straight, range `50..=75`).
    pub swing_pct: u8,
    /// Master output trim (`0..=127`).
    pub master_level: u8,
}

impl Default for ProjectState {
    fn default() -> Self {
        Self::new()
    }
}

impl ProjectState {
    pub const fn new() -> Self {
        Self {
            tracks: [
                TrackState::new(TrackKind::Drum, 0),
                TrackState::new(TrackKind::Tone, 1),
                TrackState::new(TrackKind::Tone, 2),
                TrackState::new(TrackKind::Tone, 3),
            ],
            bpm_tenths: 1200,
            swing_pct: 50,
            master_level: 100,
        }
    }

    /// Returns `true` if `track` should produce sound under current mute/solo flags.
    pub fn is_track_audible(&self, track: usize) -> bool {
        if track >= NUM_TRACKS {
            return false;
        }
        let any_solo = self.tracks.iter().any(|t| t.mix.solo);
        if any_solo {
            self.tracks[track].mix.solo
        } else {
            !self.tracks[track].mix.mute
        }
    }

    pub fn set_bpm_tenths(&mut self, bpm_tenths: u16) {
        self.bpm_tenths = bpm_tenths.clamp(400, 3000);
    }
}

/// Voice slot tracked by [`VoiceAllocator`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VoiceSlot {
    pub active: bool,
    pub gate: bool,
    pub track: u8,
    pub note: u8,
    pub vel: u8,
    pub age: u32,
}

impl VoiceSlot {
    pub const fn empty() -> Self {
        Self {
            active: false,
            gate: false,
            track: 0,
            note: 0,
            vel: 0,
            age: 0,
        }
    }
}

/// Deterministic fixed-capacity polyphonic voice allocator (bring-up placeholder).
///
/// **Target state:** Voice stealing is user-visible musical behavior, so the final
/// Core 1 engine must match the vendor firmware's exact voice-stealing / priority /
/// reserve algorithm from `sdram1.bin` (see `mc-1r1/TASKS.md` Card D1). This skeleton
/// currently prefers: (1) retriggering same `(track, note)`, (2) free inactive slot,
/// (3) oldest released slot (`active && !gate`), (4) oldest held slot.
pub struct VoiceAllocator<const N: usize> {
    slots: [VoiceSlot; N],
    clock: u32,
}

impl<const N: usize> Default for VoiceAllocator<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> VoiceAllocator<N> {
    pub const fn new() -> Self {
        Self {
            slots: [VoiceSlot::empty(); N],
            clock: 0,
        }
    }

    pub fn slots(&self) -> &[VoiceSlot; N] {
        &self.slots
    }

    pub fn active_count(&self) -> usize {
        self.slots.iter().filter(|v| v.active).count()
    }

    /// Allocate (or steal) a voice for `(track, note, vel)` and return its slot index.
    pub fn note_on(&mut self, track: u8, note: u8, vel: u8) -> usize {
        self.clock = self.clock.wrapping_add(1);
        // 1. Retrigger matching (track, note) if already active.
        if let Some(i) = self
            .slots
            .iter()
            .position(|v| v.active && v.track == track && v.note == note)
        {
            self.slots[i] = VoiceSlot {
                active: true,
                gate: true,
                track,
                note,
                vel,
                age: self.clock,
            };
            return i;
        }
        // 2. First inactive slot.
        if let Some(i) = self.slots.iter().position(|v| !v.active) {
            self.slots[i] = VoiceSlot {
                active: true,
                gate: true,
                track,
                note,
                vel,
                age: self.clock,
            };
            return i;
        }
        // 3. Oldest released slot (active && !gate), else oldest active slot.
        let steal = self
            .slots
            .iter()
            .enumerate()
            .filter(|(_, v)| !v.gate)
            .min_by_key(|(_, v)| v.age)
            .or_else(|| self.slots.iter().enumerate().min_by_key(|(_, v)| v.age))
            .map(|(i, _)| i)
            .unwrap_or(0);
        self.slots[steal] = VoiceSlot {
            active: true,
            gate: true,
            track,
            note,
            vel,
            age: self.clock,
        };
        steal
    }

    /// Release gate for all voices matching `(track, note)`. Returns number of voices released.
    pub fn note_off(&mut self, track: u8, note: u8) -> usize {
        let mut count = 0;
        for v in &mut self.slots {
            if v.active && v.gate && v.track == track && v.note == note {
                v.gate = false;
                count += 1;
            }
        }
        count
    }

    /// Mark a released voice slot fully silent (called when its amp envelope reaches zero).
    pub fn finish_voice(&mut self, idx: usize) {
        if idx < N {
            self.slots[idx].active = false;
            self.slots[idx].gate = false;
        }
    }

    /// Hard-silence all voices on tracks selected by `track_mask`.
    pub fn all_notes_off(&mut self, track_mask: u32) {
        for v in &mut self.slots {
            if v.active && ((track_mask >> v.track) & 1) != 0 {
                v.active = false;
                v.gate = false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_mute_solo_logic() {
        let mut p = ProjectState::new();
        assert!(p.is_track_audible(0));
        p.tracks[0].mix.mute = true;
        assert!(!p.is_track_audible(0));
        assert!(p.is_track_audible(1));
        // Solo overrides mute on soloed track and silences non-soloed tracks.
        p.tracks[0].mix.solo = true;
        assert!(p.is_track_audible(0));
        assert!(!p.is_track_audible(1));
    }

    #[test]
    fn patch_param_clamping_and_ipc_cmd() {
        let mut p = SynthPatch::new();
        let cmd = p.apply_param(1, param_id::FILTER_CUTOFF, 2.5).unwrap();
        assert_eq!(
            cmd,
            C0Cmd::SetParam {
                track: 1,
                param_id: param_id::FILTER_CUTOFF,
                value: 1.0
            }
        );
        assert_eq!(p.cutoff, 1.0);
        assert!(p.apply_param(1, 0xFFFF, 0.5).is_none());
    }

    #[test]
    fn voice_allocator_steals_released_before_held() {
        let mut alloc = VoiceAllocator::<4>::new();
        let v0 = alloc.note_on(1, 60, 100);
        let v1 = alloc.note_on(1, 64, 100);
        let v2 = alloc.note_on(1, 67, 100);
        let v3 = alloc.note_on(1, 71, 100);
        assert_eq!((v0, v1, v2, v3), (0, 1, 2, 3));
        assert_eq!(alloc.active_count(), 4);

        // Release note 67 (slot 2); next note_on must steal slot 2, not oldest held slot 0.
        assert_eq!(alloc.note_off(1, 67), 1);
        let stolen = alloc.note_on(1, 72, 110);
        assert_eq!(stolen, 2);
        assert_eq!(alloc.slots()[2].note, 72);
        assert!(alloc.slots()[2].gate);

        // All 4 held now; next note steals oldest held (slot 0, note 60).
        let stolen2 = alloc.note_on(1, 74, 110);
        assert_eq!(stolen2, 0);
        assert_eq!(alloc.slots()[0].note, 74);

        alloc.all_notes_off(1 << 1);
        assert_eq!(alloc.active_count(), 0);
    }
}

//! Pure-Rust `#![no_std]` 4-track synth & project state model + polyphonic voice allocator.
//!
//! Single source of truth for Core 0's `ProjectState` (`CORE0_APP_ARCH.md` §2–3) and
//! Core 1's control-rate voice allocator. Zero MMIO or `unsafe`; 100% host-testable.

use crate::ipc_msg::C0Cmd;
use crate::zencore_fmt::{
    DelayChorusBlock, MasterComp3Band, MasterEq5, MfxBlock, ReverbBlock,
};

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

/// Track sound source mode (`TRACK` vs `CLIP`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum SoundSrc {
    Track = 0,
    Clip = 1,
}

/// Complete state of one track.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrackState {
    pub kind: TrackKind,
    pub sound_src: SoundSrc,
    pub midi_channel: u8,
    pub mix: TrackMix,
    pub patch: SynthPatch,
    pub eq: MasterEq5,
}

impl TrackState {
    pub const fn new(kind: TrackKind, midi_channel: u8) -> Self {
        Self {
            kind,
            sound_src: SoundSrc::Track,
            midi_channel,
            mix: TrackMix::new(),
            patch: SynthPatch::new(),
            eq: MasterEq5::new(),
        }
    }
}

/// Project-wide Total FX state (`project_mfx[0..3]`, Chorus/Delay, Reverb, Master EQ, Master Comp).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TotalFxState {
    pub project_mfx: [MfxBlock; 3],
    pub delay_chorus: DelayChorusBlock,
    pub reverb: ReverbBlock,
    pub master_eq: MasterEq5,
    pub master_comp: MasterComp3Band,
}

impl Default for TotalFxState {
    fn default() -> Self {
        Self::new()
    }
}

impl TotalFxState {
    pub const fn new() -> Self {
        Self {
            project_mfx: [MfxBlock::new(); 3],
            delay_chorus: DelayChorusBlock::new(),
            reverb: ReverbBlock::new(),
            master_eq: MasterEq5::new(),
            master_comp: MasterComp3Band::new(),
        }
    }
}

/// Top-level MC-1R1 `NUM_TRACKS`-track project state.
#[derive(Clone, Debug, PartialEq)]
pub struct ProjectState {
    pub name: [u8; 16],
    pub tracks: [TrackState; NUM_TRACKS],
    /// Tempo in tenths of a BPM (`1200` = `120.0 BPM`, range `400..=3000`).
    pub bpm_tenths: u16,
    /// Swing percentage (`50` = straight, range `50..=75`).
    pub swing_pct: u8,
    /// Master output trim (`0..=127`).
    pub master_level: u8,
    pub total_fx: TotalFxState,
}

impl Default for ProjectState {
    fn default() -> Self {
        Self::new()
    }
}

impl ProjectState {
    pub const fn new() -> Self {
        Self {
            name: *b"NEW PRJ         ",
            tracks: [
                TrackState::new(TrackKind::Drum, 0),
                TrackState::new(TrackKind::Tone, 1),
                TrackState::new(TrackKind::Tone, 2),
                TrackState::new(TrackKind::Tone, 3),
            ],
            bpm_tenths: 1200,
            swing_pct: 50,
            master_level: 100,
            total_fx: TotalFxState::new(),
        }
    }

    pub const fn bpm_x100(&self) -> u16 {
        self.bpm_tenths * 10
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

    #[test]
    fn voice_stealing_priority_and_sustain() {
        let mut pool = DynamicVoicePool::<4>::new();
        let reserves = [0u8; NUM_TRACKS];
        assert!(pool.alloc_partial(0, 60, 100, 0, 0, 1, VoicePriority::Last, &reserves).is_some());
        let s1 = pool.alloc_partial(0, 62, 100, 0, 0, 1, VoicePriority::Last, &reserves).unwrap();
        let s2 = pool.alloc_partial(0, 64, 100, 0, 0, 1, VoicePriority::Last, &reserves).unwrap();
        let s3 = pool.alloc_partial(0, 65, 100, 0, 0, 1, VoicePriority::Last, &reserves).unwrap();
        pool.slots[s1].env_level = 0.2;
        pool.slots[s2].env_level = 0.8;
        pool.slots[s3].env_level = 0.9;

        // Sustain holds note 64 on release.
        pool.set_sustain(0, true);
        pool.release_note(0, 64, true);
        assert!(pool.slots[s2].sustained);
        assert!(pool.slots[s2].gate);

        // Loudest priority steals lowest env_level (s1 = 0.2).
        let stolen = pool.alloc_partial(0, 67, 100, 0, 0, 1, VoicePriority::Loudest, &reserves).unwrap();
        assert_eq!(stolen, s1);

        // Releasing sustain releases sustained voice s2.
        pool.set_sustain(0, false);
        assert!(!pool.slots[s2].gate);
        assert!(!pool.slots[s2].sustained);
    }

    #[test]
    fn track_mixer_solo_mute_and_pan_law() {
        let mut tracks = core::array::from_fn(|i| TrackState::new(TrackKind::Tone, i as u8));
        tracks[0].mix.level = 127;
        tracks[0].mix.pan = 0;
        let center = compute_track_mix_gains(&tracks, 0, 127);
        assert!((center.main_l - center.main_r).abs() < 1e-4);
        assert!((center.main_l - 0.7071).abs() < 0.02);

        tracks[0].mix.pan = -64;
        let hard_l = compute_track_mix_gains(&tracks, 0, 127);
        assert!(hard_l.main_l > 0.99);
        assert!(hard_l.main_r < 0.01);

        tracks[1].mix.solo = true;
        let muted_by_solo = compute_track_mix_gains(&tracks, 0, 127);
        assert_eq!(muted_by_solo.main_l, 0.0);
        assert_eq!(muted_by_solo.main_r, 0.0);
    }

    #[test]
    fn system_config_clamp_and_roundtrip() {
        let mut cfg = SystemConfig::default();
        cfg.pad_trig_sens = 250;
        cfg.device_id = 5;
        cfg.contrast = 99;
        cfg.count_in_stp = 200;
        cfg.clamp_fields();
        assert_eq!(cfg.pad_trig_sens, 200);
        assert_eq!(cfg.device_id, 17);
        assert_eq!(cfg.contrast, 10);
        assert_eq!(cfg.count_in_stp, 128);

        let mut buf = [0u8; SystemConfig::ENCODED_LEN];
        let n = cfg.encode(&mut buf);
        assert_eq!(n, SystemConfig::ENCODED_LEN);
        let decoded = SystemConfig::decode(&buf).unwrap();
        assert_eq!(decoded, cfg);
        assert!(SystemConfig::decode(&[0u8; 4]).is_none());
    }
}

/// Voice-stealing priority (`CMN.PRIORITY`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoicePriority {
    Last = 0,
    Loudest = 1,
}

/// Per-partial voice slot managed by Core 1's `DynamicVoicePool`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PartialVoice {
    pub active: bool,
    pub gate: bool,
    pub sustained: bool,
    pub killing: bool,
    pub track: u8,
    pub note: u8,
    pub key_idx: u8,
    pub partial_idx: u8,
    pub mute_group: u8,
    pub vel: u8,
    pub age: u32,
    pub env_level: f32,
    pub dsp_cost: u8,
    pub pcm_lane_l: Option<u16>,
    pub pcm_lane_r: Option<u16>,
    pub dsp_slot: u8,
}

impl PartialVoice {
    pub const fn empty() -> Self {
        Self {
            active: false,
            gate: false,
            sustained: false,
            killing: false,
            track: 0,
            note: 0,
            key_idx: 0,
            partial_idx: 0,
            mute_group: 0,
            vel: 0,
            age: 0,
            env_level: 0.0,
            dsp_cost: 0,
            pcm_lane_l: None,
            pcm_lane_r: None,
            dsp_slot: 0,
        }
    }
}

/// Dynamic partial voice pool with `PolyVoiceSteal`, sustain (`CC 64`), and choke groups.
pub struct DynamicVoicePool<const MAX_PARTIALS: usize> {
    pub slots: [PartialVoice; MAX_PARTIALS],
    clock: u32,
    sustain: [bool; NUM_TRACKS],
}

impl<const MAX_PARTIALS: usize> Default for DynamicVoicePool<MAX_PARTIALS> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const MAX_PARTIALS: usize> DynamicVoicePool<MAX_PARTIALS> {
    pub const fn new() -> Self {
        Self {
            slots: [PartialVoice::empty(); MAX_PARTIALS],
            clock: 0,
            sustain: [false; NUM_TRACKS],
        }
    }

    pub fn alloc_partial(
        &mut self,
        track: u8,
        note: u8,
        vel: u8,
        partial_idx: u8,
        mute_group: u8,
        dsp_cost: u8,
        priority: VoicePriority,
        reserves: &[u8; NUM_TRACKS],
    ) -> Option<usize> {
        self.clock = self.clock.wrapping_add(1);
        let idx = self
            .slots
            .iter()
            .position(|v| !v.active)
            .or_else(|| self.steal_partial(priority, reserves))?;
        self.slots[idx] = PartialVoice {
            active: true,
            gate: true,
            sustained: false,
            killing: false,
            track,
            note,
            key_idx: note.saturating_sub(21),
            partial_idx,
            mute_group,
            vel,
            age: self.clock,
            env_level: 1.0,
            dsp_cost,
            pcm_lane_l: None,
            pcm_lane_r: None,
            dsp_slot: idx as u8,
        };
        Some(idx)
    }

    pub fn steal_partial(
        &mut self,
        priority: VoicePriority,
        reserves: &[u8; NUM_TRACKS],
    ) -> Option<usize> {
        let mut counts = [0u8; NUM_TRACKS];
        for v in &self.slots {
            if v.active && (v.track as usize) < NUM_TRACKS {
                counts[v.track as usize] = counts[v.track as usize].saturating_add(1);
            }
        }
        // 1. Releasing voice whose track exceeds reserve, oldest first.
        let mut best_rel: Option<usize> = None;
        for (i, v) in self.slots.iter().enumerate() {
            if v.active && !v.gate {
                let tr = v.track as usize;
                let over = tr < NUM_TRACKS && counts[tr] > reserves[tr];
                if over || best_rel.is_none() {
                    if best_rel.map_or(true, |b| v.age < self.slots[b].age) {
                        best_rel = Some(i);
                    }
                }
            }
        }
        if best_rel.is_some() {
            return best_rel;
        }
        // 2. Active voice per priority.
        let mut best_act: Option<usize> = None;
        for (i, v) in self.slots.iter().enumerate() {
            if !v.active {
                continue;
            }
            let better = match best_act {
                None => true,
                Some(b) => match priority {
                    VoicePriority::Last => v.age < self.slots[b].age,
                    VoicePriority::Loudest => {
                        v.env_level < self.slots[b].env_level
                            || (v.env_level == self.slots[b].env_level && v.age < self.slots[b].age)
                    }
                },
            };
            if better {
                best_act = Some(i);
            }
        }
        best_act
    }

    pub fn release_note(&mut self, track: u8, note: u8, sustain_held: bool) {
        let held = sustain_held || ((track as usize) < NUM_TRACKS && self.sustain[track as usize]);
        for v in &mut self.slots {
            if v.active && v.track == track && v.note == note && v.gate {
                if held {
                    v.sustained = true;
                } else {
                    v.gate = false;
                }
            }
        }
    }

    pub fn set_sustain(&mut self, track: u8, down: bool) {
        if (track as usize) < NUM_TRACKS {
            self.sustain[track as usize] = down;
        }
        if !down {
            for v in &mut self.slots {
                if v.active && v.track == track && v.sustained {
                    v.sustained = false;
                    v.gate = false;
                }
            }
        }
    }

    pub fn kill_mute_group(&mut self, track: u8, mute_group: u8, except_note: u8) {
        if mute_group == 0 {
            return;
        }
        for v in &mut self.slots {
            if v.active && v.track == track && v.mute_group == mute_group && v.note != except_note
            {
                v.gate = false;
                v.sustained = false;
                v.killing = true;
            }
        }
    }
}

/// Post-fader stereo mixer + FX send gains for one track.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TrackMixGains {
    pub main_l: f32,
    pub main_r: f32,
    pub dly_send: f32,
    pub rev_send: f32,
}

/// Compute constant-power pan + quadratic fader + solo-overrides-mute gains for `track`.
pub fn compute_track_mix_gains(
    tracks: &[TrackState; NUM_TRACKS],
    track: usize,
    master_level: u8,
) -> TrackMixGains {
    if track >= NUM_TRACKS {
        return TrackMixGains::default();
    }
    let any_solo = tracks.iter().any(|t| t.mix.solo);
    let audible = if any_solo {
        tracks[track].mix.solo
    } else {
        !tracks[track].mix.mute
    };
    if !audible {
        return TrackMixGains::default();
    }
    let mix = &tracks[track].mix;
    let fader = (mix.level.min(127) as f32) / 127.0;
    let master = (master_level.min(127) as f32) / 127.0;
    let amp = fader * fader * master;

    // Constant-power pan: pan in -64..=63 with exact center detent at 0 -> theta in [0, pi/2]
    let norm_pan = if mix.pan == 0 {
        0.5
    } else if mix.pan < 0 {
        ((mix.pan as f32) + 64.0).clamp(0.0, 64.0) / 128.0
    } else {
        0.5 + ((mix.pan as f32).clamp(0.0, 63.0) / 126.0)
    };
    let theta = norm_pan * core::f32::consts::FRAC_PI_2;
    // Pure #![no_std] cos/sin via polynomial on [0, pi/2]
    let main_l = amp * cos_q1(theta);
    let main_r = amp * sin_q1(theta);
    TrackMixGains {
        main_l,
        main_r,
        dly_send: amp * ((mix.delay_send.min(127) as f32) / 127.0),
        rev_send: amp * ((mix.reverb_send.min(127) as f32) / 127.0),
    }
}

fn sin_q1(x: f32) -> f32 {
    // Bhaskara I approximation on [0, pi] (< 0.16% error)
    let pi = core::f32::consts::PI;
    (16.0 * x * (pi - x)) / (5.0 * pi * pi - 4.0 * x * (pi - x))
}

fn cos_q1(x: f32) -> f32 {
    sin_q1(core::f32::consts::FRAC_PI_2 - x)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum KnobMode {
    Direct = 0,
    Catch = 1,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum KnobTrk {
    Single = 0,
    Multi = 1,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum TrackColor {
    Red = 0,
    Orange = 1,
    Yellow = 2,
    Green = 3,
    Cyan = 4,
    Blue = 5,
    Purple = 6,
    Magenta = 7,
    White = 8,
}

/// 27 assignable `C1..C4` knob targets (`KNOB ASSIGN`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum KnobTarget {
    Off = 0,
    Cutoff = 1,
    Resonance = 2,
    Attack = 3,
    Decay = 4,
    Release = 5,
    Level = 6,
    Pan = 7,
    DelaySend = 8,
    ReverbSend = 9,
    LfoRate = 10,
    LfoPitchDepth = 11,
    LfoFiltDepth = 12,
    LfoAmpDepth = 13,
    MfxCtrl1 = 14,
    MfxCtrl2 = 15,
    MfxCtrl3 = 16,
    MfxCtrl4 = 17,
    EqLow = 18,
    EqMid = 19,
    EqHigh = 20,
    PitchCoarse = 21,
    PitchFine = 22,
    Portamento = 23,
    CompThresh = 24,
    ScatterDepth = 25,
    TotalMfx = 26,
}

impl KnobTarget {
    pub const COUNT: u8 = 27;

    pub const fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Off,
            1 => Self::Cutoff,
            2 => Self::Resonance,
            3 => Self::Attack,
            4 => Self::Decay,
            5 => Self::Release,
            6 => Self::Level,
            7 => Self::Pan,
            8 => Self::DelaySend,
            9 => Self::ReverbSend,
            10 => Self::LfoRate,
            11 => Self::LfoPitchDepth,
            12 => Self::LfoFiltDepth,
            13 => Self::LfoAmpDepth,
            14 => Self::MfxCtrl1,
            15 => Self::MfxCtrl2,
            16 => Self::MfxCtrl3,
            17 => Self::MfxCtrl4,
            18 => Self::EqLow,
            19 => Self::EqMid,
            20 => Self::EqHigh,
            21 => Self::PitchCoarse,
            22 => Self::PitchFine,
            23 => Self::Portamento,
            24 => Self::CompThresh,
            25 => Self::ScatterDepth,
            _ => Self::TotalMfx,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Off => "OFF",
            Self::Cutoff => "CUTOFF",
            Self::Resonance => "RESONANCE",
            Self::Attack => "ATTACK",
            Self::Decay => "DECAY",
            Self::Release => "RELEASE",
            Self::Level => "LEVEL",
            Self::Pan => "PAN",
            Self::DelaySend => "DLY SEND",
            Self::ReverbSend => "REV SEND",
            Self::LfoRate => "LFO RATE",
            Self::LfoPitchDepth => "LFO PIT",
            Self::LfoFiltDepth => "LFO FLT",
            Self::LfoAmpDepth => "LFO AMP",
            Self::MfxCtrl1 => "MFX CTL1",
            Self::MfxCtrl2 => "MFX CTL2",
            Self::MfxCtrl3 => "MFX CTL3",
            Self::MfxCtrl4 => "MFX CTL4",
            Self::EqLow => "EQ LOW",
            Self::EqMid => "EQ MID",
            Self::EqHigh => "EQ HIGH",
            Self::PitchCoarse => "COARSE",
            Self::PitchFine => "FINE",
            Self::Portamento => "PORTA",
            Self::CompThresh => "CMP THR",
            Self::ScatterDepth => "SCAT DEP",
            Self::TotalMfx => "TOT MFX",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KnobAssignTable {
    pub targets: [[KnobTarget; 4]; NUM_TRACKS],
}

impl Default for KnobAssignTable {
    fn default() -> Self {
        Self::new()
    }
}

impl KnobAssignTable {
    pub const fn new() -> Self {
        Self {
            targets: [[
                KnobTarget::Level,
                KnobTarget::Cutoff,
                KnobTarget::LfoFiltDepth,
                KnobTarget::MfxCtrl1,
            ]; NUM_TRACKS],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum UsbDrvMode {
    Vendor = 0,
    Generic = 1,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum UsbMixPos {
    PreTfx = 0,
    PostTfx = 1,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum MetPosMode {
    Mixout = 0,
    PreTfx = 1,
    PostTfx = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum LoadProjMode {
    Last = 0,
    Init = 1,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum SyncSrcMode {
    Auto = 0,
    Int = 1,
    Midi = 2,
    Usb = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum BattType {
    Alkl = 0,
    Nimh = 1,
}

/// Persistent `SYSTEM` (`CTRL` / `DISPLAY` / `MIDI`) settings (`MC1R1SYS.BIN`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SystemConfig {
    pub knob_mode: KnobMode,
    pub knob_trk: KnobTrk,
    pub pad_trig_sens: u8,
    pub usb_mix: UsbMixPos,
    pub d_usb_mixout: u8,
    pub usb_drv: UsbDrvMode,
    pub load_proj: LoadProjMode,
    pub count_in_stp: u8,
    pub metro_type: u8,
    pub metro_lev: u8,
    pub met_pos: MetPosMode,
    pub batt_type: BattType,
    pub contrast: u8,
    pub backlight: u8,
    pub led_bright: u8,
    pub led_glow: u8,
    pub demo_mode_min: u8,
    pub sync_src: SyncSrcMode,
    pub sync_out: bool,
    pub sync_out_usb: bool,
    pub rx_start_stop: bool,
    pub rx_start_usb: bool,
    pub track_midi_ch: [u8; NUM_TRACKS],
    pub ctrl_ch: u8,
    pub ctrl_tx_out: bool,
    pub ctrl_tx_usb: bool,
    pub ctrl_rx: bool,
    pub rx_scatter: bool,
    pub auto_ch: u8,
    pub device_id: u8,
    pub soft_thru: bool,
    pub usb_thru: bool,
    pub edit_note: bool,
    pub last_project: [u8; 16],
}

impl Default for SystemConfig {
    fn default() -> Self {
        Self::new()
    }
}

impl SystemConfig {
    pub const MAGIC: [u8; 4] = *b"M1SY";
    pub const ENCODED_LEN: usize = 48 + NUM_TRACKS;

    pub const fn new() -> Self {
        let mut track_midi_ch = [0u8; NUM_TRACKS];
        let mut i = 0;
        while i < NUM_TRACKS {
            track_midi_ch[i] = (i as u8) + 1;
            i += 1;
        }
        Self {
            knob_mode: KnobMode::Direct,
            knob_trk: KnobTrk::Single,
            pad_trig_sens: 100,
            usb_mix: UsbMixPos::PostTfx,
            d_usb_mixout: 0,
            usb_drv: UsbDrvMode::Vendor,
            load_proj: LoadProjMode::Last,
            count_in_stp: 0,
            metro_type: 0,
            metro_lev: 100,
            met_pos: MetPosMode::Mixout,
            batt_type: BattType::Alkl,
            contrast: 5,
            backlight: 8,
            led_bright: 8,
            led_glow: 5,
            demo_mode_min: 0,
            sync_src: SyncSrcMode::Auto,
            sync_out: true,
            sync_out_usb: true,
            rx_start_stop: true,
            rx_start_usb: true,
            track_midi_ch,
            ctrl_ch: 16,
            ctrl_tx_out: true,
            ctrl_tx_usb: true,
            ctrl_rx: true,
            rx_scatter: true,
            auto_ch: 0,
            device_id: 17,
            soft_thru: false,
            usb_thru: false,
            edit_note: true,
            last_project: *b"NEW PRJ.MPJ     ",
        }
    }

    pub fn clamp_fields(&mut self) {
        self.pad_trig_sens = self.pad_trig_sens.clamp(10, 200);
        self.d_usb_mixout = self.d_usb_mixout.min(127);
        self.count_in_stp = self.count_in_stp.min(128);
        self.metro_lev = self.metro_lev.min(127);
        self.contrast = self.contrast.clamp(1, 10);
        self.backlight = self.backlight.clamp(1, 10);
        self.led_bright = self.led_bright.clamp(1, 10);
        self.led_glow = self.led_glow.clamp(1, 10);
        self.demo_mode_min = self.demo_mode_min.min(10);
        for ch in &mut self.track_midi_ch {
            *ch = (*ch).clamp(1, 16);
        }
        self.ctrl_ch = self.ctrl_ch.clamp(1, 16);
        self.auto_ch = self.auto_ch.min(16);
        self.device_id = self.device_id.clamp(17, 32);
    }

    pub fn encode(&self, out: &mut [u8]) -> usize {
        if out.len() < Self::ENCODED_LEN {
            return 0;
        }
        out[0..4].copy_from_slice(&Self::MAGIC);
        out[4] = self.knob_mode as u8;
        out[5] = self.knob_trk as u8;
        out[6] = self.pad_trig_sens;
        out[7] = self.usb_mix as u8;
        out[8] = self.d_usb_mixout;
        out[9] = self.usb_drv as u8;
        out[10] = self.load_proj as u8;
        out[11] = self.count_in_stp;
        out[12] = self.metro_type;
        out[13] = self.metro_lev;
        out[14] = self.met_pos as u8;
        out[15] = self.batt_type as u8;
        out[16] = self.contrast;
        out[17] = self.backlight;
        out[18] = self.led_bright;
        out[19] = self.led_glow;
        out[20] = self.demo_mode_min;
        out[21] = self.sync_src as u8;
        out[22] = u8::from(self.sync_out)
            | (u8::from(self.sync_out_usb) << 1)
            | (u8::from(self.rx_start_stop) << 2)
            | (u8::from(self.rx_start_usb) << 3)
            | (u8::from(self.ctrl_tx_out) << 4)
            | (u8::from(self.ctrl_tx_usb) << 5)
            | (u8::from(self.ctrl_rx) << 6)
            | (u8::from(self.rx_scatter) << 7);
        out[23] = u8::from(self.soft_thru)
            | (u8::from(self.usb_thru) << 1)
            | (u8::from(self.edit_note) << 2);
        out[24] = self.ctrl_ch;
        out[25] = self.auto_ch;
        out[26] = self.device_id;
        out[27] = 0;
        out[28..44].copy_from_slice(&self.last_project);
        out[44..48].copy_from_slice(&[0u8; 4]);
        out[48..48 + NUM_TRACKS].copy_from_slice(&self.track_midi_ch);
        Self::ENCODED_LEN
    }

    pub fn decode(buf: &[u8]) -> Option<Self> {
        if buf.len() < Self::ENCODED_LEN || buf[0..4] != Self::MAGIC {
            return None;
        }
        let mut cfg = Self::new();
        cfg.knob_mode = if buf[4] == 1 {
            KnobMode::Catch
        } else {
            KnobMode::Direct
        };
        cfg.knob_trk = if buf[5] == 1 {
            KnobTrk::Multi
        } else {
            KnobTrk::Single
        };
        cfg.pad_trig_sens = buf[6];
        cfg.usb_mix = if buf[7] == 0 {
            UsbMixPos::PreTfx
        } else {
            UsbMixPos::PostTfx
        };
        cfg.d_usb_mixout = buf[8];
        cfg.usb_drv = if buf[9] == 1 {
            UsbDrvMode::Generic
        } else {
            UsbDrvMode::Vendor
        };
        cfg.load_proj = if buf[10] == 1 {
            LoadProjMode::Init
        } else {
            LoadProjMode::Last
        };
        cfg.count_in_stp = buf[11];
        cfg.metro_type = buf[12];
        cfg.metro_lev = buf[13];
        cfg.met_pos = match buf[14] {
            1 => MetPosMode::PreTfx,
            2 => MetPosMode::PostTfx,
            _ => MetPosMode::Mixout,
        };
        cfg.batt_type = if buf[15] == 1 {
            BattType::Nimh
        } else {
            BattType::Alkl
        };
        cfg.contrast = buf[16];
        cfg.backlight = buf[17];
        cfg.led_bright = buf[18];
        cfg.led_glow = buf[19];
        cfg.demo_mode_min = buf[20];
        cfg.sync_src = match buf[21] {
            1 => SyncSrcMode::Int,
            2 => SyncSrcMode::Midi,
            3 => SyncSrcMode::Usb,
            _ => SyncSrcMode::Auto,
        };
        cfg.sync_out = (buf[22] & 1) != 0;
        cfg.sync_out_usb = (buf[22] & 2) != 0;
        cfg.rx_start_stop = (buf[22] & 4) != 0;
        cfg.rx_start_usb = (buf[22] & 8) != 0;
        cfg.ctrl_tx_out = (buf[22] & 16) != 0;
        cfg.ctrl_tx_usb = (buf[22] & 32) != 0;
        cfg.ctrl_rx = (buf[22] & 64) != 0;
        cfg.rx_scatter = (buf[22] & 128) != 0;
        cfg.soft_thru = (buf[23] & 1) != 0;
        cfg.usb_thru = (buf[23] & 2) != 0;
        cfg.edit_note = (buf[23] & 4) != 0;
        cfg.ctrl_ch = buf[24];
        cfg.auto_ch = buf[25];
        cfg.device_id = buf[26];
        cfg.last_project.copy_from_slice(&buf[28..44]);
        cfg.track_midi_ch
            .copy_from_slice(&buf[48..48 + NUM_TRACKS]);
        cfg.clamp_fields();
        Some(cfg)
    }
}

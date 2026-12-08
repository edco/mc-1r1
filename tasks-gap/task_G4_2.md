# Task G4.2 — Oscillator Parity (VA Wave Set) & Hardware PCM Lane Allocation

- **Severity:** P0
- **Relates to:** Task 4.2 (`shared/src/osc_math.rs`, `core1/src/pcm_gen.rs`) — same scope
- **Depends on:** G4.1, G1.2
- **Blocks:** G4.3, G4.4, G3.5 (scatter slices), G4.5 (looper playback)
- **Files:** `dsp/dsp0_osc.rs`, `shared/src/osc_math.rs`, `core1/src/pcm_gen.rs`, `core1/src/voice_mgr.rs`
- **Spec sources:** `mc707-toolbox/docs/ZENCORE-PARAMETERS.md` §PTL (wave type /
  wave group / wave number, `PMT`, pitch fields); PCM lane control semantics are
  **not recovered from the dump** (zero-static-xref law) → resolved by the
  `G8.3` probe; `mc-1r1/docs/AUDIO_AND_DSP.md` (Hardware PCM Wave-Bus)

## Gap in current code

**VA side.** `dsp/dsp0_osc.rs` is a 109-line kernel with a single oscillator
primitive (`dpc(slot)` + one `s1_dsp_a`), and `osc_math.rs` (167 lines) has only:
`LoopMode`, `PcmVoiceDesc`, `pitch_millicents_to_rate_4_28`, `wpf_to_pcm_desc`,
`polyblep`. Missing vs ZEN-Core partial types: the VA waveform set (super-saw,
 PW/PWM variants), per-partial **detune/unison** spread, PCM-sync and noise
 oscillators, FXM carrier/modulator pairing, and the wave-group resolution path
 (`WAV_GTYPE` = `INT/EXP/SAMP/MSAMP`, `WAV_GID`, `WAV_NUM_L/R`). Since
 `poly4_saw` is the only loaded program (G4.1), none of this reaches audio.

**PCM side.** `core1/src/pcm_gen.rs` (70 lines) is a **single-lane** driver:
`PcmGenDriver::{trigger_voice, set_pitch_4_28, release_lane, is_lane_live}` — all
`unsafe`, lane id passed by the caller, **no allocator, no lane table, no
refcounting, no voice-steal integration**. Grep: `pcm_gen` has no callers in the
firmware (bench-verified single-voice piano only), so multi-voice PCM, drum hits,
scatter slices, and looper playback all lack a lane owner. `PcmVoiceDesc`
validation exists (`validate_pcm_desc`) — its ROM-bounds enforcement must be fed
by `wromInfo` (G1.1/G1.2) rather than constants.

## Required behavior

1. **Lane allocator** (`core1/src/pcm_lanes.rs`): fixed table of the hardware PCM
   lanes (count from `PLAN.md §5.7` probe), `alloc(req) -> Lane`, `release`,
   `set_pitch`, `set_loop`, `position`, with an owner tag
   (`Partial | Drum | Scatter | Looper | Preview`) for telemetry, and
   steal-priority consistent with `voice_mgr`'s `DynamicVoicePool`.
   Must encode the Wave-Bus latch minefield: writes to `0x4110_00E4` are
   single-writer, and `C1_ROUTER_WRITES`/`CODEC_INIT_PAIRS` remain off-limits.
2. **Wiring**: `voice_mgr::note_on` → allocate a lane (PCM partials) and program
   `PcmVoiceDesc` from the tone record (`PTL.WAV_*` resolved through `wave_table`),
   `set_pitch_4_28` at note-on and on pitch-bend, `release_lane` on note-off /
   mute-group / all-notes-off.
3. **VA kernel set**: extend `dsp/dsp0_osc.rs` (and the program manifest, G4.1)
   to the partial types the MC-101 uses, each polyblep band-limited, with
   shared math in `osc_math.rs` (no DSP-kernel-local formulas): VA waves (saw,
   square w/ PW, super-saw w/ detune, sync, noise), cross-mod/FXM, and the
   per-partial pitch path (coarse/fine/`pit_rnd`, bend range, key offset).
4. **Polyphony budget accounting**: report lane and partial counts to
   `C1Event` telemetry (G1.4), and define the overload policy (steal oldest /
   priority by velocity) so the looper + drum + scatter + poly-VA worst case fits.
5. Every new register write documented with its census/census-derived address and
   a comment; new MMIO goes through `shared/src/mmio/`, not raw literals.

## Acceptance gates

- [ ] Host: lane allocator tests — N+1 requests steal per policy, owner tags
      correct, no double-alloc, `release` idempotent, all-lanes-busy is graceful.
- [ ] Host: wave resolution: `WAV_GTYPE/GID/NUM_L/R` → validated ROM address;
      out-of-range wave numbers rejected before the latch write (minefield test).
- [ ] Host: osc-math fixtures — each waveform’s DC/peak/zero-crossing stats and
      polyblep stop-band attenuation within budget (golden vectors, G8.1).
- [ ] Device: a 4-partial super-saw patch with detune plays 4 voices with
      audible beating; PW sweep responds to the assigned knob (G4.4).
- [ ] Device: 16 drum pads (PCM lanes) + 4-voice poly VA simultaneously:
      no lane starvation, no stuck lanes over 30 min, telemetry counts match.
- [ ] Device: pitch bend and `pit_fine` verified against a stock unit by
      frequency measurement (G8.2), within 1 cent at C4/A4.

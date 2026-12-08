# Task G4.7 — Signal Routing: Per-Track Chain, Send/Return Buses, PC IN, Insert, USBMix, Phones/CUE, Rec Taps

- **Severity:** P0
- **Relates to:** Phase 4 (routing is not owned by 4.1–4.6) → incremented ID
- **Depends on:** G4.1, G4.6, G1.5
- **Blocks:** G4.8, G6.1, G4.5, G5.4
- **Files:** `dsp/dsp4_mix.rs`, `dsp/master_bus.rs`, `shared/src/mmio/audio_router.rs`, `core1/src/` (new `core1/src/routing.rs`)
- **Spec sources:** manual §Complete System Audio & USB Routing Block Diagram,
  §Track Operations (`Insert` v1.71, `Delay Send`, `Reverb Send`), §Project
  Operations (`PC Level/Pan/Dly Send/Rev Send`), §Total Effects chain,
  §System Settings (`MetPos`, `USB Mixout`/`D.USB`), §Phones

## Gap in current code

The graph is **static and minimal**: `dsp/dsp4_mix.rs` (33 lines) and
`dsp/master_bus.rs` (24 lines) are single-function kernels, the audio crossbar is
initialized once in `dsp_runtime` cold boot, and `SetTrackMix` (`core1/src/main.rs:356`)
carries level/pan only. Nothing implements the manual’s documented chain:

```
Track (voice bus) → [Insert (v1.71: OFF | PC IN L/R | PC IN L | PC IN R | TRACK1–3)]
   → track MFX → track EQ (3-band) → fader/pan → Track mix (T1–4)
        │            ├── Dly Send 0–127 → Chorus/Delay bus ─┐
        │            └── Rev Send 0–127 → Reverb bus ───────┤
        └── PC IN (Level 0–255, Pan, Dly Send, Rev Send) ───┤
                                                            ▼
    Total FX: MULTI FX → SCATTER → 3-BAND COMP → EQ → MIX OUT / PHONES /
              USB IN - MIX (Ch 1–2)
```

Missing: per-track MFX instance assignment (track vs clip `Sound Src: CLIP`),
send/return levels, `PC IN` path with its four project parameters, `Insert`
routing, `USBMix` taps (per-track USB stems → `USB IN - Trk1–4`),
`D.USB Mixout` level, phones-specific routing/CUE, the record taps
(`USB IN - MIX` Ch 1–2 and per-track stems), metronome routing (`MetPos`),
and clip-scene mix changes. Also `TrackState.eq` is the wrong shape (G1.5).

## Required behavior

1. `core1/src/routing.rs`: a **routing table** (one entry per stream node) built
   from project state and pushed to the DSP/crossbar via a dedicated opcode
   (`UsbAudioMap`/`SetTrackMix` extensions, G1.4). One owner for every
   crossbar/MMIO write; `shared/src/mmio/audio_router.rs` stays the only place
   raw addresses appear, and the `C1_ROUTER_WRITES` prohibition (TASKS.md
   minefield) is enforced by a code-level allowlist + census counters.
2. Implement, in this order: track → MFX (track vs clip instance) → track EQ →
   fader/pan → mix; sends (Dly/Rev per track, clip, pad, PC IN); returns into
   total FX; `PC IN` with the four project parameters; `Insert` (v1.71) with
   “cannot insert into Track 1” and dry pass-through rules; phones split
   (mix vs CUE per manual); master bus into MIX OUT / PHONES / USB IN-MIX Ch 1–2.
3. `USBMix` per-track stems (Stem mode): route tracks 1–4 to `USB IN - Trk1–4`
   and mix to Ch 1–2, with the manual’s mode switches (`USB Mixout` / `D.USB`)
   — this is the contract G6.1’s channel map depends on.
4. Metronome routing per `MetPos` (`fx_params::MetPos` exists): phones-only, mix,
   rec taps, and combinations, as the manual documents.
5. Clip/scene mix changes (level, pan, sends) applied at the master-cycle boundary
   (G3.1), and a documented latency/glitch policy for level changes
   (no zipper noise: ramped coefficients, block-synchronized).
6. Kernel work in `dsp/dsp4_mix.rs`: coefficient-driven N×2 mixer with per-input
   level/pan/send taps, reading the DPC map (G4.1), replacing the current
   hard-wired sum.

## Acceptance gates

- [ ] Host: routing-table builder tests — for each documented configuration
      (insert source, sends at 0/64/127, PC IN at 0/127/255, stem mode,
      `MetPos` values) the emitted node/coefficient set is exact and deterministic.
- [ ] Host: “insert into Track 1” and “insert from a higher-numbered track”
      are rejected; all legal insert pairs are accepted (4 tracks: 3 sources).
- [ ] Host: no raw MMIO literal outside `shared/src/mmio/` (grep gate), and the
      router-write allowlist test passes.
- [ ] Device: bench loopback measurement — a 1 kHz injection on each route
      (track dry, MFX, sends/returns, PC IN, MIX OUT, phones, USB Ch 1–2,
      stems 1–4) produces the documented level within 0.5 dB and
      no crosstalk above the documented floor.
- [ ] Device: `Insert: TRACK1` puts Track 1 through Track 2’s MFX (audible
      overdrive only when Track 2’s MFX is on) and the dry path follows
      the manual’s note.
- [ ] Device: stem mode gives 4 isolated USB inputs (recorded in a DAW, verified
      silent on the other stems) and the mix stays on Ch 1–2.
- [ ] Device: metronome audible in phones only, per `MetPos`, with
      `MetPos: PHONES` producing silence in MIX OUT and in the rec tap.

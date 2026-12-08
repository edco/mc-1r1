# Task G4.4 — Part-Parameter Layer, Drum-Kit Runtime, Track EQ/Insert & Core 1 Dispatcher Completion

- **Severity:** P0
- **Relates to:** Task 4.4 (`core1/src/voice_mgr.rs`, `shared/src/drum_kit.rs`) — same scope
- **Depends on:** G4.3, G1.4, G1.5
- **Blocks:** G4.6, G4.7, G5.4, G5.5
- **Files:** `core1/src/voice_mgr.rs`, `core1/src/main.rs`, `shared/src/drum_kit.rs`, `shared/src/ipc_msg.rs`
- **Spec sources:** manual §Part Parameter (KNOB CTRL), §Drum Kit Tone Parameters,
  §Track Operations (GEN/EQ), §Track Operations → MIDI; census `AssignMsgConsume`
  (name cited in `mmio_register_map.md`; subject of the zero-static-xref law)

## Gap in current code

**Core 1 services 8 of 20 declared opcodes.** `core1/src/main.rs:282-395` handles
`Ping`, `SetTestTone`, `NoteOn`, `NoteOff`, `AllNotesOff`, `SetTrackMix`,
`ControlChange` (CC64 only), `LooperCtl` (state only); **every other opcode hits
`_ => CmdAck { status: 1 // unimplemented opcode }` (`main.rs:398-402`)**. The 12
unserviced opcodes are exactly the ones the product needs:
`SetParam`, `PitchBend`, `Aftertouch`, `SetTrackKind`, `SetZenParam`, `LoadTone`,
`LoadKit`, `TriggerPcm`, `LoadDspProg`, `SetTransport`, `MetronomeTrig`,
`ScatterCtl`.

Consequences: no tone/kit loading, no parameter edits reaching the engine,
no pitch bend, no track-kind switching, no DSP program load, no transport,
no metronome, no scatter.

**Drum kits.** `shared/src/drum_kit.rs` resolves a hit to a partial plan
(`resolve_drum_hit`, `DrumHitPlan`, `DrumPartialPlan`, `KitComp` →
`comp_coeffs_from_kcmp`) and is host-tested, but grep shows **no `core1/`
reference**: kits are never loaded (`LoadKit` unimplemented), 88 keys → instrument
mapping never runs, per-instrument level/pan/tune/`KPTL`/`KEQ` are inert, and
`KCMN`/`KCMP` (kit-level comp) coefficients are computed and dropped.

**Part parameters / track EQ / insert.** The part-parameter id set is a 10-entry
invented list (`synth_state.rs:16-24`), the manual’s ~24 assignable parameters have
no table (G1.3), track EQ is a 5-band struct where the manual defines **3-band +
input gain** (`synth_state.rs:209-227`), and there is no audio-insert path at all.

## Required behavior

1. **Dispatcher completion, table-driven**: an exhaustive `match` over `C0Cmd`
   (no `_` arm) with one handler function per opcode; each handler returns an ack
   with a real status. Add a host test that enumerates all opcodes and asserts
   `status == 0` (G1.4 gate).
2. **`LoadTone`/`LoadKit`**: resolve `tone_ref` (QSPI catalog / SD pack / project
   slot) → decode → `tone_map` (G4.3) → program partials; kit → 88-key instrument
   table + per-instrument partial plans + `KCMP` comp coefficients into the DSP
   (G4.1 DPC map). `SetTrackKind` must re-plan the track (tone ↔ drum ↔ looper).
3. **Part-parameter application**: per-voice override table (`param_id → value`)
   applied at note-on and live via `SetParam`/`SetZenParam`, with the manual's
   ranges and the KNOB CTRL mapping (G5.1); `ControlChange` must route the
   assignable CC set (mod wheel, expression, sustain, portamento, CC9/CC18/CC19/
   CC72/CC84/CC91/CC93/CC94/CC95 family, 1.80 Rx list) to parameters, not CC64 alone.
4. **Pitch bend / channel pressure / poly aftertouch**: per-track bend range
   (`Bend Range` part parameter), applied to all sounding voices on the track,
   `Fine Tune`/`Coarse Tune` offsets, `Oct Shift`.
5. **Track EQ (3-band + input gain) and audio insert**: per-track EQ coefficients
   computed in `shared` and written into the mix program (G4.7); insert
   `OFF/TRK1–3` routing (v1.71) wired to the audio router taps.
6. **Polyphony & mute groups**: `DynamicVoicePool` policy documented (steal order,
   partials per voice = 4, kit voice limits), mono/legato/`VoiceAsgn` modes
   (G4.3), and mute-group handling on `LoadTone` retrigger (already keyed in
   `voice_mgr::note_on`).
7. **Track mix**: `SetTrackMix` exists — extend to level/pan/**delay send**/
   **reverb send**/**PC IN level** (G1.5) and per-track EQ, so the routing task
   has one owner.

## Acceptance gates

- [ ] Host: opcode table test — every `C0Cmd` variant encodes, decodes, and the
      dispatcher (enum-exhaustive, no `_`) returns `status: 0`.
- [ ] Host: kit runtime — an 88-key map test (each key → expected instrument,
      zone/`KRANGE` selection, level/pan/tune applied); `KCMP` coefficients
      match `comp_coeffs_from_kcmp` fixtures.
- [ ] Host: part-parameter table parity — all manual parameters with vendor
      ranges; each applied value produces the documented DPC delta (fixture set).
- [ ] Device: load a factory **drum kit** and play pads 1–16 → 16 distinct
      instruments with per-instrument level/pan; `SET` → tune edits apply live.
- [ ] Device: pitch bend with `Bend Range: 24` spans 2 octaves; sustain (CC64)
      and portamento (CC5/`Portament`) behave per manual on a mono lead.
- [ ] Device: track EQ (3-band) audibly changes the track only; `Insert: TRK1`
      routes track 3 into track 1’s insert path (bench loopback).
- [ ] Static: `grep -n "unimplemented opcode" core1/src/main.rs` → 0 hits.

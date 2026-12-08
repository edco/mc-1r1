# Task G2.1 — Roland SysEx Service: RQ1/DT1 Read-Write of Live Memory

- **Severity:** P0
- **Relates to:** Task 2.1 (`midi_parse.rs`, `sysex.rs`) — same scope, unfinished depth
- **Depends on:** 2.1, G1.3, G1.5
- **Blocks:** G8.1 (parity vectors), browser/interop features
- **Files:** new `shared/src/sysex_service.rs`, `core0/src/midi_din.rs`, `core0/src/app.rs`
- **Spec sources:** `mc707-toolbox/docs/MC707-SYSEX.md` §Messages, §Where a clip's sound
  lives, §Values, §The MC-707's quirks (1–7), §Project settings, §Clip notes (sequencer)

## Gap in current code

The **codec** is faithful: `sysex.rs` implements RQ1 (`0x11`) / DT1 (`0x12`), model
`5E` (MC-101) / `5D` fallback, device `0x10` (ID 17), Roland checksum, `nib2`/`nib4`
packing, reply-address relabelling (`relabel_reply_addr`, line 257), and a complete
address map (`decode_sysex_address` at `:495`: project, track settings, track EQ,
project MFX, delay/chorus, reverb, master EQ, master comp, clip/seq, tone slots with
`CMN/MFX/PMT/PTL/PENV/FENV/AENV/LFO/EQ/SCMN/SPMT/SPTL` blocks, kit slots with
`KCMN/MFX/KCMP/KPTL/KEQ`, slot stride `t*17+k`).

The **service does not exist**: `core0/src/midi_din.rs:238-256` handles only
`DebugConsoleCmd` (USB) and `IdentityReq`. **RQ1 is ignored; DT1 writes are ignored.**
So the MC707/101 Toolbox, mc-programmer, and mctools workflows get no answer.

Doc'd behaviors that must be reproduced and are unmodeled:

- **Quirk 1** — only whole parameters answer; a request that starts/ends mid-parameter
  returns nothing.
- **Quirk 2** — replies that cross a block boundary arrive as **two DT1 messages**.
- **Quirk 3** — reply addresses are relabelled plain-byte forms of the requested
  address (top bit dropped); two addresses can share a label → request/reply pairing.
- **Quirk 4** — tone common bytes 17–20 and 44–51 are not parameters → no reply.
- **Quirk 5** — writing `mfxType` zeroes that MFX's 32 params **~150 ms later**.
- **Quirk 6** — sound changes instantly, screen refreshes only on clip select
  (PC `k` on the track channel selects clip `k`).
- **Quirk 7** — CC123 / CC120 / CC64 recognized.

## Required behavior

1. `sysex_service.rs` (pure, host-tested) with a session state machine:
   `on_rq1(addr, size) → Option<ReplyPlan>`, `on_dt1(addr, bytes) → EffectList`,
   `tick_1ms()` (for quirk 5's delayed zeroing and reply pacing).
2. **Reply plan** rules: clamp to whole-parameter spans from the `G1.3` descriptor
   table; refuse requests that straddle a block boundary; split into multiple DT1
   packets at block boundaries; relabel each packet's address per quirk 3; keep a
   request↔reply sequence so relabelled collisions stay ordered; ≥30 ms inter-reply gap
   (the doc's own guidance).
3. **Write path** applies DT1 payloads into the live model: tone/kit slots (respecting
   `Sound Src` TRACK vs CLIP, i.e. slot `k = 16` is the track's own sound), project
   params, track settings, track EQ, project MFX ×3, delay/chorus, reverb, master EQ,
   master comp, master level, tempo, and clip/step data. Every write must mark the
   project dirty and push the change to Core 1 (via `G1.4` opcodes).
4. **Quirk 5 as observable behavior:** on `mfxType` write, schedule `params = 0` at
   t+150 ms; a follow-up parameter write inside that window must win (test it).
5. `SysExTarget::Project { offset }` writes must map onto the vendor's documented
   project layout (name at `+0x00`, BPM×100 at `+0x10`, master level at `+0x14`,
   track blocks `10 00 08 00 + t*0x200`, track EQ `10 00 18 00 + t*0x100`,
   MFX `10 00 20/22/24 00`, delay `10 00 26 00`, reverb `10 00 27 00`,
   master EQ `10 00 39 00`, master comp `10 00 3A 00`), matching what the Toolbox
   confirmed / marked “likely”.
6. Transport/realtime: CC123/CC120/CC64 recognized (quirk 7), device-ID filtering,
   model-byte fallback (`5E` → `5D` behaviour when the host probes the other).

## Acceptance gates

- [ ] Host: golden request/reply pairs (from `G8.1` captures on stock MC-101):
      `RQ1 30 00 00 00 / 00 00 00 40` → byte-exact DT1; mid-parameter request → silence;
      block-crossing request → exactly 2 DT1 packets with correct relabels.
- [ ] Host: `DT1 10 00 00 10 <bpm×100 nibbles>` changes BPM; `10 00 00 14` changes
      master level; `10 00 27 00` reverb level readback matches the doc's confirmed
      Integra fixture (Hall 1: 26, 2.6 s, 127, 127, 50, 50, 127, 64).
- [ ] Host: MFX-type write → params zeroed at t+150 ms, not at t+0.
- [ ] Device: connect `mc707-toolbox` ZenCore editor to the MC-101 running mc-1r1:
      it discovers the device, reads a clip tone fully, writes 3 parameters, and the
      audible sound changes.
- [ ] Device: `mctools_seq`-style clip/step read succeeds for all 4×17 slots.

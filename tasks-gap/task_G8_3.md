# Task G8.3 — Open Reverse-Engineering Items Blocking P0 Work (BMC DSP / PL080 / Codec Init / Panel UART)

- **Severity:** P0
- **New phase:** Phase 8 (parity harness, bench probes, open RE items)
- **Depends on:** — (this task unblocks Phase 4)
- **Blocks:** G4.1, G4.2, G4.6, G4.7, G4.8, G6.1, G9.1, G9.2, G9.3, and the
  depth claims of G4.3/G4.4
- **Files:** `mc-101-re/docs/mmio_register_map.md`, `mc-1r1/docs/AUDIO_AND_DSP.md`,
  `core1/src/dsp_runtime.rs`, `core1/src/pcm_gen.rs`, probe code under
  `core1/src/` (console-gated), `mc-1r1/docs/BENCH.md`
- **Spec sources:** PLAN.md §5.6, §5.7, §5.9 (probe agenda);
  `mc-101-re/docs/cross_core_protocol.md` §13.3; census anchors cited below

## Open item 1 — BMC DSP + PL080 register spec (PLAN §5.7, **OPEN**)

Verbatim status: *“Full `BMC DSP` (`0x4006_0000..0x4007_5000`) & `PL080`
(`0x4003_1000`) Register Spec: **OPEN — the largest documented-thin area**;
gates Phase 5 depth [Phase 4 in this roadmap’s numbering]. Channel/voice slot
layout, sample format, and hardware MFX/filter register programming.”*

What is **not** known and blocks real work:

- the **PCM hardware voice/lane slot layout** (how many lanes, the control-block
  stride, valid/alloc bits — the vendor lane-control semantics are **not
  recovered** (zero-static-xref law), `pcm_gen.rs` drives one lane by hand),
- the **sample format** of Wave-Bus/PCM playback (the `0x4110_00E4` latch hazard
  is characterized empirically, the format fields are not),
- **hardware MFX/filter register programming** (which registers feed DPC blocks,
  how the RAMCLR/MFX swap handshake works — `fx_swap.rs` is modeled from names),
- the **PL080** block (`0x4003_1000`) role in the audio path,
- **per-program instruction-RAM sizing** and the VLIW slot accounting needed by
  G4.1’s manifest and G4.8’s CPU budget.

Deliverable: a register table per block (address, width, fields, verified
writer census address, effect observed on-device), written into
`mmio_register_map.md` and mirrored in `docs/AUDIO_AND_DSP.md`, with each entry
tagged `VERIFIED (census + probe)` / `PROBED` / `INFERRED`.

## Open item 2 — Codec / DAC / ADC init sequence (PLAN §5.6)

PLAN §5.6: the kernel `AudioCodec*` band `0x010242FC..0x01024AE2` is
**Core 0 file-codec objects, not hardware init**, and there is
**no Core 1-side codec MMIO in the boot chain**; the
**I2C/SPI/GPIO codec/DAC/ADC sequence is still open**. Today the DAC path works
because of empirically-derived bring-up in `dsp_runtime`/`audio_poc`, not a
documented sequence — a fragile foundation for G4.7 (routing) and G6.1
(USB audio, which re-powers the audio path on `SET_CONFIGURATION`).

Deliverable: the vendor codec init sequence (register/I2C transaction order,
clock setup, mute/unmute timing, ADC path for the inputs, HP-detected
impedance behavior), reproduced on-device with the existing rails law
(`0x424C_4050/4054/405C/4060` owned by `power.rs`; `C1_ROUTER_WRITES` /
`CODEC_INIT_PAIRS` prohibitions respected — the existing allowlist stays).

## Open item 3 — Panel-MCU DIN-jack UART init (PLAN §5.6)

Core-1 bring-up is decoded (`0x01102404` → `DinLaneInit` `0x01100F48`,
serial channel 10, cell `0x4005_6000`, pinmux `0x4002_6458 := 6`,
`0x4002_645C := 1`, `0x4002_6A78 := 0x803`, NVIC IRQ 22, dual registration
tables `0x4002_1000`/`0x4005_3800` stride `0x100` — documented in
`mmio_register_map.md` §18), **but** the panel-MCU-side DIN-jack UART init
(sub-CPU firmware side, on-device probe) is open. Product impact: the
DIN-MIDI TX/THRU path and clock jitter targets (G2.4) rest on the Core 0
Ch 6 path only.

Deliverable: the panel-MCU role for the DIN jacks (is the jack wired to the
sub-CPU, to Core 1, or both), documented with probe evidence, and a decision
record for where DIN TX/RX belongs (TASKS.md minefield says Core 0 SCI Ch 6 —
confirm it is the vendor-equivalent path).

## Open item 4 — DSP program-table & kernel substrate facts (feeds G9.1/G9.2)

The kernel program (Phase 9) needs four substrate facts from the probe side,
each as a table row in `mmio_register_map.md` / `AUDIO_AND_DSP.md` with the
VERIFIED/PROBED/INFERRED tag:

1. **Program RAM sizing**: per-channel instruction-RAM capacity and the
   instruction/VLIW word format, sufficient to assert “program set X fits in
   channel N” at build time (G4.1/G9.2 build gates).
   *Static progress 2026-12-08 (VERIFIED, KERNELS-SURVEY-1 §9.2): program
   windows for 7 channels at `0x4148_0000 + n·0x100_0000` (7th at
   `0x4126_0000`) read from `g_adDspWinBaseTab @ 0113_8184`; per-slot size
   = 838 halfwords + NOP-pad-to-bound (`0x807FFFFF` NOP word). Remaining
   probe: bind the size rows (`0x800/0x400`) in the table to window classes
   and dump one program-RAM window.*
2. **Vendor program table**: how the stock engine organizes its program set
   (count, ids, sizes, load order) as loaded through the PROG/PAGE boundary —
   the on-device half of the G9.1 catalogue cross-check (load the vendor
   `sdram1` set, trace the loads).
   *Static progress (VERIFIED, KERNELS-SURVEY-1 §7/§9.1): 301 program images
   (all 838 words) in `sdram1 0x6109_0000..0x6138_64B8`, halfword-swapped
   cells; loader `Write(DramIO|Dsp)ProgAllImpl` with `ProgListPkt`
   16×16-byte descriptors `{adrs, size, ?, data}`. Remaining probe: trace
   one load (expect swap law to invert at write time).*
   *Added probe (G9.1 slot binding, 2026-12-08): set one MFX type per
   catalogue family (`tasks-gap/kernels/`), capture the `ProgListPkt`
   writes (chan, `dwBlkAdrs` → slot = `(adrs − 0x4148_0000) mod
   0x100_0000 / 0x68C`), and bind the `docs/KERNELS.md` candidate rows to
   `KPROG_*` — converts the registry table from HYPOTHESIS to VERIFIED.*
3. **Swap handshake**: the RAMCLR / quiesce / enable sequence the vendor uses
   on MFX type change (the G9.2 hot-swap law).
   *Partial static law: busy bytes `g_abDspProgBusyWdBB0` /
   `g_abDramIoProgBusyWdBB1` + `DspListFlush 0x0112_C4F4`; boot group fire
   `KernelIpcBootFireSvc 0x6101_C0DC`. Full sequence needs the probe.*
4. **Control-block fields**: which `0x4110_4000 + chan*0x1000` fields mean
   what (routing taps, param windows, valid/alloc bits) — the G9.2
   control-block manager and the G4.2 lane allocator consume this.
   *Static progress: control-block window bases `0x4110_2600/4700/5700..9700`
   read from the same table (VERIFIED); field semantics remain a probe +
   census item.*

## Method (per item)

1. **Static**: census the vendor writers/readers of each address in
   `App1_Main_decrypted.bin` (and the Core 1 kernel image) — record every
   writer with its function and call path.
2. **Dynamic**: a console-gated probe module on Core 1 (feature flag) that
   reads/sweeps the registers with the standard safety rails: never touch the
   power rails, never write `C1_ROUTER_WRITES`/`CODEC_INIT_PAIRS`-listed
   registers, always re-enable from a known-good program, watch for
   watchdog/latch hazards, capture before/after with the audio loopback.
3. **Record**: each finding = one table row + probe log + the module that
   consumes it, and a matching row in `tasks-gap/task_G8_2.md` §8.
4. **Stop conditions**: any probe that risks the DAC/latch hazards runs only
   with the bench rig attached and a documented recovery (power cycle).
5. **Crash-pause protocol (rig permanently attached)**: each probe step is
   one logged transaction — pre-read census, single write, post-read. If a
   probe hangs/crashes the device: record the last write + expected reset
   step, **pause that task row** (`BLOCKED: awaiting power cycle`), and
   continue with the next safe probe; the user power-cycles at convenience.
   No probe is therefore unschedulable — risky probes are slower, not
   forbidden. Probes that write MMIO always state the recovery address/step
   in the probe log header before the write.

## Open item 5 — DSP reference-model growth batch (added 2026-12-09)

Per the **reference-model law** (`mc-1r1/docs/KERNELS.md` §Port harness):
the C core (`dspcore.{h,c}` / `dspref.Machine`) is a silicon-validated RE
model of the vendor DSP interpreter, scoped to the vendor firmware's ISA
footprint; knowledge enters it only by **probe → fit → check**, and
additions are on equal footing with what's already there. Everything
below is one **batched DspProbe agenda** (execution mode below), not a
set of separate blockers — it is the mechanism by which the model
grows, and it closes the entire G9.3 mass-port tail:

1. **A/B slot semantics for 58 `?`-ambiguous + 17 unprobed classes**
   (multi-seed monomial fitting, `probe_g9_5.py`; records →
   `g9_5_probes.json`, isa.json status → `measured`) → closes the
   **30 probe-bound segments** (49–58, 237–255, 890; shared
   `0.07470703125` store-divergence signature).
2. **newton `rD` at d=7 semantics** — the model currently refuses
   (`dspcore.h:323`); measure the r7/r8 pair behavior, extend
   `dspcore.h` + `dsp-model/src/program.rs` → golden the **19 segments**
   (712–730).
3. **`0x001F` golden-walker split law** (span-walk vs size-bound
   execution, G8.3-adjacent open item 4 sizing rows) → closes the
   **7 deferred segments** (1–4, 25, 28, 42; incl. SEG 3's 4,781-insn
   walk-stop gap).
4. **Kernel slot-binding signatures** for scheduler legality: dspsched
   placement of inferred-class units (feeds generative compilation,
   G9.3 stage 3).
5. Panel P1–P5 substrate rows (open item 4) ride the same session.

Acceptance per batch item: probe record + `dspcore.h`/isa.json diff +
golden regeneration + `make test` green (the 1,511 existing bit-exact
replays are the regression net) + `roundtrip_census.py` re-run.

**End-state goal (pinned 2026-12-09):** every class in the
vendor-firmware ISA footprint reaches the top of the isa.json ladder —
**`measured`** (confirmed by BMC probes, citations in
`g9_5_probes.json`) or **`exact`** (ground truth recovered from
Roland's code; probes can never yield `exact`, only `measured`).
No `raw`, `inferred`, or `fitted` class remains as a terminal state:
a layout fit is an `inferred` way-station, the device probe is what
promotes it. `dsp_check != 0` variants are measured over their probed
input domain (the same evidentiary standard every existing `measured`
class uses — no claim beyond the fit's domain).

**Execution mode (remote bench, 2026-12-09):** the device is
remote-operated. Probing the **known-decoded, single-instruction
agenda** (items 1, 2, 4: slot discrimination, newton-r7, slot-binding
signatures — the classes vendor firmware already executes,
crash-risk ≈ the firmware's own risk) proceeds **now, best-effort,
unattended-friendly**: an accidental crash pauses the session and
resumes when the device returns (human power-cycle). Campaign harness:
**`tools/probe_campaign.py`** — agenda builder (949 probes: 77 pending
slots × 12 seeds + newton d6 controls/d7 vectors + sanity), append-only
JSONL journal (`docs/kernels/probe_journal.jsonl`) making every
completed probe resumable, crash-pause = record + stop (exit 3), crash
lines re-run after power-cycle, `--report` aggregates slot verdicts +
newton raw records. Offline selftest proves agenda, classification,
resume and crash-pause without a device:
`python3 tools/probe_campaign.py --selftest`.
The **crashy agenda** — probing not-yet-decoded encodings, parallel-
form/unit-combination experiments, anything beyond the firmware's
executed footprint — stays **gated** until the crash-recovery
capability below exists, and is NOT part of the current intent.

**Crash-recovery capability (DEFERRED, not scheduled):** the goal is
probe sessions that survive a DSP hang without anyone at the device:
(a) the G9.4 **N-failure recovery latch** (device: auto-latch to
flashed vendor boot after N failed MC-1R1 boots; user gesture
re-arms — a bad self-inflicted image then self-recovers to a bootable
floor); (b) **rig automation** (host: controllable power — PDU/USB
relay — + console-heartbeat watchdog + scripted cycle-and-resume from
the recorded probe position; boot-level recovery is already VERIFIED
clean, BOOT.md §7, so the missing pieces are detection + power +
resume); (c) **DSP slave-reset characterization** (open item 4:
whether Core 0's FCxx services can reset/respawn a hung slave DSP
without full power-cycle — if yes, most probe crashes recover in
software and (b) is only the fallback). Until (a)+(b) land, the
crash-pause protocol means literal pause-until-human for crashy
probes, and best-effort for safe ones.

## Acceptance gates

- [ ] Docs: `mmio_register_map.md` gains a BMC DSP section covering
      `0x4006_0000..0x4007_5000` and `PL080` `0x4003_1000`, every entry
      tagged VERIFIED/PROBED/INFERRED, with census writer addresses.
- [ ] PCM: lane count, control-block layout, valid/alloc handshake, and sample
      format documented; `pcm_gen.rs` and the new allocator (G4.2) rewritten
      against the documented layout (no magic offsets left).
- [ ] MFX: DPC block feeding + RAMCLR/swap handshake documented; `fx_swap.rs`
      matches the documented sequence (G4.6).
- [ ] Codec: a documented init sequence reproduced on-device; audio survives
      `SET_CONFIGURATION`/suspend cycles with the documented sequence
      (feeds G6.1) and the rail/allowlist laws are untouched.
- [ ] Panel UART: the DIN-jack wiring decision is recorded, and the MIDI
      path chosen for G2.4 is justified by probe evidence.
- [ ] Kernel substrate (Open item 4): all four facts (program-RAM sizing,
      vendor program table, swap handshake, control-block fields) documented
      with tags + citations — G9.2’s build-time fit checks and G9.1’s
      catalogue cross-check are blocked until this row passes.
- [ ] Every new claim in `AUDIO_AND_DSP.md` cites a census address or a probe
      log; `INFERRED` entries are explicitly flagged where a `G*` task depends
      on them (no silent assumptions).
- [ ] Reference-model growth batch (open item 5): probe records filed,
      `dspcore.h`/isa.json extended on equal footing, goldens regenerated,
      `make test` + census re-run green — mass-port tail (30 probe-bound +
      19 model-gap + 7 deferred) fully closed.
- **2026-12-09, agenda expansion — lift prerequisites folded into the
  campaign** (`tools/probe_campaign.py`, selftest green, agenda 949 ->
  **1,105**): 156 new probes = 9 vendor-exemplar instructions × 12 seeds
  (Thru E-cell `0x050` [0a02 8ee0]; amp 0x440/0x320/0x0d0 from seg1054;
  Mid-Side Delay true raw classes **0x6f0/0x0e8/0x446/0x58a/0x5c6**
  [labels recomputed from header words — the quick screen's 0x400/0x60f/
  0x005 were last-token artifacts] from seg807) + 48 param-mode-sweep
  probes (AB pattern, mode field bits 4-5 swept). All exemplars are
  single instructions executed by vendor FX segments (safe agenda);
  records land as `lift_raw` in the report for the fit step. One device
  session now covers: slot discrimination (77 slots), newton d7, slot
  binding, E-cell, amp classes, Mid-Side classes, mode law. Known read-
  back gap: E-bank cell effects are not register-visible — `dspprobe`
  bank-readback capability = pending item before that probe is
  meaningful.

## Bench session 2026-12-09 (steps 1–5; raw record `docs/BENCH.md`)

Safe agenda only, per the execution-mode law. fw on bench: `git-bb8ac29`
(user-authorized flash; preflight STOP: bench fw pre-dated the bank-
readback build).

- **Campaign (open item 5):** 1,225/1,225 probes, **0 crashes**, exit 0;
  journal + report committed (`docs/kernels/probe_journal.jsonl`,
  `probe_campaign_report.json`). Verdicts (raw): 1 slot B (`0x450/slot3`),
  18 `?`, 58 `inactive` — the `0x3CC1` probe pattern read inert at the
  r3 window for most pending slots; the transport is proven good by the
  bit-exact backward-compat rows, so this is the fit session's first
  reconciliation item. newton d6+d7 raw × 12 seeds recorded (item 2's
  data); lift exemplars incl. bank windows (item 5 / candidacy data).
  No probe quarantine entries; `--skip` mechanism not needed.
- **G8.2 §9 rig rows:** all three §9 rows VERIFIED (flash +
  backward-compat, first bank reads incl. `ERR dspprobe span`,
  bank-0 alias band HYPOTHESIS → VERIFIED).
- **Panel P1–P5 (open item 4/5.5): NOT RUN — recorded tooling gap.**
  The handoff's "panel-table readout procedure" does not exist in
  this task file, and every P-ticket needs device-side capability
  the flashed build lacks: no counted drop counter (P1/P2 visibility),
  no SysEx collector (P3), no console panel-event trace (P4), no
  boot-gesture instrumentation (P5). Unblocks with the G8.4 panel.rs
  items + a console trace command; no invented bench agenda was run.
- **Open item 4, slave-reset characterization: partial.** FCxx
  services are vendor-App1 services — absent from the flashed
  mc-1r1 image, so the FCxx answer is **N/A on this bench** (vendor
  boot + vendor-service poking = crashy agenda, not attempted).
  VERIFIED at scale: the mc-1r1 probe context's stop → PRG4-restore →
  run cycle re-spawns the DSP4 program slot in software (1,225×, zero
  power-cycles). Recovery of a genuinely *hung* slave stays OPEN and
  gated on the recovery trio (N-failure latch / rig power automation);
  **the crashy agenda therefore stays gated** — the crashy-agenda
  unlock condition (item (c)) was not met this session.
- **Model contradictions observed:** the big one is the 58-slot
  `inactive` result (above). Minor: register-region cell `0x110`
  (via alias `read_off 0x910`) reads the r7 mirror — register-area
  aliasing beyond the documented 0x800 bank law; recorded, no claim.

## Bench session 2026-12-10 (probes v2; raw record `docs/BENCH.md`)

Safe agenda + B0 gate (user-consented); design with pre-registered
expectations committed pre-bench (`docs/kernels/probes_v2_design.md`).
Clean campaign probe2c: **4,969/4,969 probes, 0 crashes** (journals +
reports committed; two rig-poisoned journals kept verbatim as evidence).

- **Open item 5 (reference-model growth) — material delivered, fit
  session owns promotion:** the campaign's dominant structure is a new
  silicon law candidate — **r5/r7 are load-result shadow registers**
  (12/12 on every law probe; ~2/3 of all mismatch words; the model has
  no such registers). This unifies last session's "minor
  contradiction" (the `0x910` → r7-mirror read): same law, now
  VERIFIED systematically. B1 slot-v2 refutes the layout-DB A-write
  predictions (53/77 keep r3, 15/77 write zero); F3 seeded-instance
  write signatures + B2 residue rows + B3 refusal-family reps recorded
  raw as the fitting corpus; `0x1e0/len3` runs where the model refuses
  (device defines). **Fitted `bic` semantics bit-exact 12/12 → the
  first `fitted → measured` promotion candidate.**
- **S1-law scorecard (falsifiable, pre-registered):** LAT2=0
  CONFIRMED; bank-0 0x800-repeat alias CONFIRMED (0x400-wrap N/A);
  fused-`ldidx` second-word law DIVERGES; forbidden-forms-hang law
  DIVERGES (all 17 gate+sweep vectors run, `max|max` inert;
  `mac_c1_any` matches the model 12/12).
- **Rig law (VERIFIED, twice):** `0a02 ff71` (unit-B "no visible
  effect" rep) **poisons the DPC4 preload path for the boot** —
  post-probe observations read zero registers; power-cycle restores;
  console reboot does not. The `ff71` "no visible effect" semantics.
  **CURE (VERIFIED x3+x3, 2026-12-10; consolidated 2026-12-12):** `0a02 ff70` re-arms the slot scheduler remotely (BENCH.md probe3-cure, tools/bench3_cure.py); power-cycle works via the same re-arm, heavier. Auto-applied by `tools/recover.py` / Mc101Probe.recover(); preflight runs it before ever asking for power-cycle. SURVEY-1 18. The `ff71` "no visible effect" semantics
  reading is REFUTED on silicon — evidence for the fit session's
  refusal-census families (measured census: 4,045 refused of 121,002
  catalog insns; handoff's 6,298 = reconciliation item).

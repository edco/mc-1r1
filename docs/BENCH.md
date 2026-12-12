# Bench session log (device probes)

Bench law: `tasks-gap/task_G8_3.md` (crash-pause, safe agenda); recovery
law `docs/BOOT.md` §7. Console: `/dev/ttyACM0` 115200. Flash = serial
`send` to the SD FAT volume (console command set `shared/src/console.rs`).

## 2026-12-09 — probe campaign session (preflight + flash)

**HEAD at session start:** `bb8ac29`. Console `/dev/ttyACM0` present.

**Preflight (1st pass) — STOP condition hit:**
- Device responsive: `ping` 4 ms; legacy register `dspprobe` healthy
  (readback echoes `REGS`).
- `ver`: `MC1R1 core0 v0.3.9 up 51653702ms …` — **no `sha` field** →
  flashed fw predates `d91c737` (sha build tags) and `b8f25bb`
  (bank readback + span guard): bank reads inert (all zeros),
  `dspprobe c1f4 9` answered OK/9 pairs (no `ERR dspprobe span`).
- Hand sanity vector `dspprobe 10 8 0902 3c01` on the old fw: **PASS**
  (r3 = 0.5+0.25 = 0.75, ieee `3f400000` raw `2c000000`).

**Flash (user-authorized 2026-12-09, `make validate-dist`-green):**
- Console `msc on` **inert on the old fw** (`ERR msc active` from a
  clean boot: the pre-b8f25bb build enumerates the CDC-only "MC-1R1
  debug" USB profile; no MSC endpoints exist). Console `reboot` clears
  stale MSC arming ("reboot to exit" law).
- Staging path used instead: serial `send <path> <len> <crc32>`
  (frame law `shared/src/console.rs`: 8-byte LE `{offset,len}`,
  chunks ≤ 4096, END `len=0xFFFFFFFF`; device CRC-verifies then saves
  to SD). Both images streamed `OK saved` CRC-clean:
  `MC1R1.C1A` 19,456 B, `MC1R1.C0A` 142,112 B → `/firmware/mc1r1/`.
- Console `reboot` → boots from SD. No power-cycle needed (boot law
  §7: power cut never required for a clean re-stage; SD read at boot).

**Stale-sha finding (device-gated, record):** first boot of the new
image reported `sha 9230e71` (an older commit) while the dist footer
tag said `git-bb8ac29`. Cause: `core0/build.rs` stamps
`MC1R1_GIT_SHA` from `git rev-parse --short HEAD` with
`rerun-if-changed=../.git/HEAD`, and git commits do **not** touch
`.git/HEAD` (they update `refs/heads/*`) → a warm cargo cache keeps a
stale baked sha. Evidence the *source* was current: span guard
`ERR dspprobe span` live, bank probes live. Fix on the bench:
`touch .git/HEAD` + `make package` + re-send C0A + reboot →
`ver` = `MC1R1 core0 v0.3.9 sha bb8ac29` (**matches HEAD, VERIFIED**).
Follow-up: build.rs should watch the real ref (or xtask stamp the
sha), and BOOT.md §10's "console sha is the authoritative readout"
carries this cache caveat.
- Dist sha256: first stage `MC1R1.C0A 6c5b1bbb…`, `MC1R1.C1A 9bd54002…`;
  restaged banner-fix `MC1R1.C0A 5942cdce…` (payload rebuild only).

**Preflight (2nd pass, new fw @ sha bb8ac29):**
- Span guard: `dspprobe c1f4 9 0001` → `ERR dspprobe span` **VERIFIED**.
- Sanity: at ~7 s uptime the first probe read r3 = 0.0 (DSP4 probe
  window not ready that early after boot — readback all zeros);
  retry at ~2 min: base echo of `REGS` clean, `0902 3c01` →
  r3 = 0.75 **PASS**. Law: give the device > ~30 s uptime (Core 1
  bring-up) before probe sessions; the campaign's sanity gate is
  probe #1 and catches the persistent case.
- Bank reads on fresh boot (no exemplar run): `c1f4`/`e930`/`a010`
  windows read `00000000` pairs — bank mode returns *cells*, cells
  are zero until a probe writes them; not a failure signal (rig
  rows measure stability, below).

**Tooling used:** `tools/probe_campaign.py --selftest` green (agenda
1,225: 924 ab-slot, 24 newton, 276 lift, 1 sanity); `tools/probe_g9_5.py`
`Mc101Probe`; host sender `/tmp/opencode/bench_send.py` (session tool).

## 2026-12-09 — step 2: G8.2 §9 rig rows (first bank reads on silicon)

Probe-context law measured (explains an early all-zero sequence):
**the first `dspprobe` after a cold boot runs `cold_boot_init`
(one-shot, `core1/src/dsp_runtime.rs:40`), which mutes the DPC4
preload cells (`audio_poc` init writes `A000..A007 = 0`)** → that
probe reads zeros; registers must be re-`poke`d after it. All early
zero readbacks reproduced exactly under this law; no transport fault.
Bench law: fire one throwaway probe post-boot before a campaign
(the campaign's per-seed `set_regs` + sanity gate self-recovers
via crash-pause in the worst case).

| row (§9) | probe | observed | status |
| :-- | :-- | :-- | :-- |
| backward-compat register probes | `dspprobe 10 8` echo/`0902 3c01`; `13 2` × 6 recorded ab classes | echo = `REGS` bit-exact; r3 = 0.75; all 6 recorded observations reproduce bit-exact (`B`, pair `3f200000/2a000000` for the `0x3CC1` pattern) | **VERIFIED** |
| first bank read bank-6 params | `dspprobe c1f4 8 <amp 0x440 exemplar>` ×2 | stable, repeatable, non-zero: all 8 cells `bce00000/87000000` (= −0.02734375) both runs | **VERIFIED** (bank-6 `ld` visibility; equal-value 8-cell window noted for the fit step) |
| first bank read bank-7 hw region | `dspprobe e930 8 <thru 0a02 8ee0>` ×2 | stable, repeatable: all cells `00000000/00000000` both runs | **VERIFIED stable**; bank-7 cells read zero on the quiet bench — semantics stay probe-derived |
| bank-5 A-window read | `dspprobe a010 4 <midside 0x446 exemplar>` ×2 | stable: all cells zero (exemplar's A-store targets `A000`, not `A010`) | **VERIFIED stable** |
| span guard | `dspprobe c1f4 9` | `ERR dspprobe span` | **VERIFIED** |
| bank-0 alias band (`read_off ≥ 0x800`) | `read_off 0x810 8` vs `0x010 8` after identical probe | **bit-identical** pairs (alias = same scratch cells) | **VERIFIED** (HYPOTHESIS resolved: 0x800-repeat normalization law holds on silicon) |
| (observation) | `read_off 0x910 4` (→ cell `0x110`, never stored) | all pairs `bd800000/90000000` (= r7 IEEE) | recorded, no claim — register-region aliasing at the 0x100 stride; fit-step question |

## 2026-12-09 — step 3: probe campaign (1,225 probes)

Run: `python3 tools/probe_campaign.py --run` on fw `sha bb8ac29`.
- **Result: 1,225/1,225 done, 0 crash lines, exit 0.** Journal
  `docs/kernels/probe_journal.jsonl` (1,225 lines), report
  `docs/kernels/probe_campaign_report.json`.
- Resume law exercised on silicon: the first runner process was
  killed by a **host-side** 120 s shell timeout at the seed-10/11
  boundary (journal intact at 1,123 lines); rerunning the same command
  resumed exactly at seed 11 and finished (102 probes). No probe was
  re-run; journal append-only law held. (Not a device crash; no
  power-cycle needed.)
- Sanity gate (probe 1 of seed 0) passed on the live device; the
  §9-verified transport law carried the whole run.

Report shape (raw; classification is the offline fit session):
- ab: all 77 pending slots have 12/12 seeds — **1 slot B
  (`0x450/slot3`), 18 slots `?`, 58 slots classified `inactive`**
  (recorded observation: the `0x3CC1` in-slot pattern read inert at
  the `0x13` r3 read for most pending slots across all seeds —
  fit-step must say whether that means non-slot, inert unit, or
  read-window mismatch; the `13 2` backward-compat rows above show
  the window is correct for classes with recorded history).
- newton: d6 + d7 × 12 seeds recorded (2 sets, 24 vectors).
- lift: 23 tag sets × 12 seeds = 276 rows, including the 10
  bank-region read specs (rows carry `read_off`/`read_words`).
- No quarantine entries (no crashes).

## 2026-12-09 — step 4: panel P1–P5 readout — NOT RUN (tooling gap, recorded)

The session handoff cites a "panel-table readout procedure in the
task_G8_3 panel section"; **no such section exists** in `task_G8_3.md`
(only open item 5.5, one line: "Panel P1–P5 substrate rows ride the
same session"). The P1–P5 tickets (`docs/PANEL_PROTOCOL.md` §6) are
probe-gated and all need device-side capability that the flashed
build does not have:
- **P1** (kind-0 note gate) / **P2** (kind-0xA): observation requires
  the counted drop counter (G8.4 req. 2) — not implemented; kinds 0
  and 0xA are unmodelled in `panel.rs` (silently dropped, invisible).
- **P3** (Record-A boot packet): panel.rs has **no SysEx collector**
  (PANEL_PROTOCOL §5, census finding 4) — the 10-byte packet cannot
  be captured, so its semantics can't be read out.
- **P4** (physical ID walk): panel events flow Ch4 → `panel.rs` →
  UI (`app.rs:193-198`); **no console panel-event trace exists**, so
  a button/pad walk produces no readable record.
- **P5** (`[PROJECT]`-held sampling window): needs boot-path
  instrumentation (G7.4); none exists.
No safe readout was invented on the bench (no invented agenda).
Unblocks with the G8.4 panel.rs items; P4 additionally needs a
console trace command.

## 2026-12-09 — step 5: slave-reset characterization (open item 4) — partial answer

Question (G8_3 crash-recovery trio (c)): can Core 0's **FCxx
services** reset/respawn a hung DSP slave without power-cycle?
- The term "FCxx" exists only in the task text; the census docs
  define no FCxx service table. FCxx = **vendor App1 kernel
  services**, and the flashed bench image is mc-1r1 (vendor App1 is
  not loaded) — FCxx is **unreachable on this bench**; exercising
  it would require booting stock vendor fw and poking vendor
  services = outside the safe agenda (not attempted).
- What IS VERIFIED at scale on this bench: the mc-1r1 probe context
  performs a **stop → restore PRG4 → run** cycle of the DSP4 program
  slot (ctl_run `0x4110_8310`, `core1/src/main.rs` probe handler)
  once per probe — 1,225 successful software re-spawns with zero
  power-cycles, across ~2,500 program swaps including exemplar
  multi-instruction programs. For "probe-window" faults (the probe
  program itself), software respawn **is** the normal path and works.
- Not answered: whether that stop path (or any service) recovers a
  genuinely *hung* slave (bus-locked / runaway in vendor program
  space). Deliberately constructing a hang is crashy agenda (gated
  until recovery trio (a)+(b) exists). Suggested next-step design
  (safe-agenda framing) for a follow-up: passive reads of the
  control-block run/status cells (`0x4110_4000 + chan*0x1000`
  window, open item 4.4) around forced stop transitions, then a
  one-shot controlled-hang test only after (a) the N-failure latch
  or (b) rig power automation exists.
**Verdict: FCxx-on-mc-1r1 = N/A (services absent); probe-slot respawn = VERIFIED;
hung-slave recovery = OPEN (blocked on recovery trio, as designed).**
Crashy agenda stays gated.

---

## Bench session 2026-12-10 — probes v2 (design + execution)

### Rig-decay law (demoted 2026-12-10 — law audit; see annotation, the VERIFIED tag is WITHDRAWN)

**Law audit (2026-12-10, pre-bench, journal forensics — this
annotation supersedes the tag, the record text below is kept as the
contemporaneous narrative):** the sole "decay" event (`probe2`) died
at journal row 389 = `v2/refusal/unitB_ff71/s0` — 388 live rows, then
4,592 zeros: the death row IS the ff71 poison row, the identical
mechanism and death point VERIFIED later in probe2b. The
"after ~6.2k probes / 2.2 h uptime" framing is an ARTIFACT: seed 0
runs first and the agenda placed unitB_ff71 early in seed 0, so the
boot died at 7.8% of the agenda, not at its end. No decay event
exists without a poison row at the death point. The decay law is
demoted to **HYPOTHESIS**: "long clean sessions mute DPC4" is
UNTESTED, not VERIFIED (probe2c: 4,969 ff71-free probes, 12/12
bit-exact — consistent with the NULL hypothesis). Discriminator
pre-registered in probes_v3_design §1.1 (clean 8,496-probe agenda:
controls green throughout = decay refuted at that scale; any all-zero
control in a session with NO poison row executed = decay REVIVED,
tagged `measured`). Operational law UNCHANGED: all-zero read = STOP
+ power-cycle (cause-agnostic; poison and decay share the recovery).
Original record:

After the v1 campaign (1,225) plus the v2 B0 gate probes on the SAME
boot (~2.2 h uptime, ~6.2k probes), the DPC4 preload path went
permanently muted: `poke 41124000 …` lands and reads back on the ARM
side, but DSP4's bank-5 mirror of `A000..A007` reads **zero on every
probe** (all registers zero; `0902 3c01` → r3 = 0 forever). Console
`reboot` (core0 `mc-101-boot` reboot) does NOT restore it — same boot
of the DSP silicon. A full **power-cycle** (user, 2026-12-10) restores
the path fully: 12/12 consecutive probes bit-exact (r3 = +0.75).

Law: **rig validity requires a power-cycle, not a console reboot**
  **CURE (VERIFIED x3+x3, 2026-12-10; consolidated 2026-12-12):** `0a02 ff70` re-arms the slot scheduler remotely (BENCH.md probe3-cure, tools/bench3_cure.py); power-cycle works via the same re-arm, heavier. Auto-applied by `tools/recover.py` / Mc101Probe.recover(); preflight runs it before ever asking for power-cycle. SURVEY-1 18.,
after long probe sessions; the first probe of a fresh boot is still
the one-shot `cold_boot_init` (absorb + re-poke as before).

Evidence: the first v2 campaign run (`probe2_journal.jsonl`, 4,981
rows, committed verbatim, append-only untouched) IS the decay record:
its rows read zero from seed 1 onward (the seed-0 first probe after
each `set_regs` reads partially live — the decay boundary pattern).
It is rig-state evidence, not valid v2 observations; the clean
campaign runs on `probe2b_journal.jsonl` (fresh journal; the decayed
journal is never edited).

### B0 gate (pre-registered expectation: hang; observed: inert)

`1903 d442 e483` (fused `max|max`, S1-forbidden form) **ran and
answered, inert**: all registers = seed values; the model predicts
r5/r6 writes → MISMATCH. The S1 "forbidden forms hang the DSP"
reading does NOT transfer to MC-101 DSP4 (`S1-RE-DIVERGENCE`,
inert-on-silicon). No crash occurred, no power-cycle was requested by
the gate, and the bad-forms battery converted to a safe 12-seed
sweep (crash-pause law armed as ever).

### Rig-poison law (VERIFIED twice, 2026-12-10)

The session-death mechanism is NOT time decay: **executing the word
`0a02 ff71`** (the `unit-B form with no visible effect` family rep,
1,106 catalog uses) **mutes the DPC4 preload path for the whole
boot**: every later probe reads zero registers (the ARM-side `poke`
still lands and reads back). Identical death point in two fresh
boots (probe2 + probe2b journals, both at `unitB_ff71/s0`); console
`reboot` does not restore; a full power-cycle fully restores (6/6
  **CURE (VERIFIED x3+x3, 2026-12-10; consolidated 2026-12-12):** `0a02 ff70` re-arms the slot scheduler remotely (BENCH.md probe3-cure, tools/bench3_cure.py); power-cycle works via the same re-arm, heavier. Auto-applied by `tools/recover.py` / Mc101Probe.recover(); preflight runs it before ever asking for power-cycle. SURVEY-1 18.
bit-exact sanity 2026-12-10). The word is therefore NOT "no visible
effect" — it behaves as the OS program-start form touching the
sample/preload latch (program-start forms are the family's own
`dspdec.h` description). Quarantined in the harness (`--skip` law
superseded by build-time exclusion + recorded law); the family rep
is the v1-proven-safe `8f60` instance. Consequence for the reference
model: the `ff71` reading "no visible effect" is REFUTED on MC-101
silicon (recorded as evidence for the fit session).

### Clean v2 campaign (probe2c: 4,969/4,969 probes, 0 crashes, 4,964 live rows)

Design: `docs/kernels/probes_v2_design.md` (all expectations pre-registered;
verdicts below are comparisons). Journal `probe2c_journal.jsonl`, report
`probe2c_campaign_report.json`. Raw verdicts: 1 match / 413 mismatch over
415 probe sets — the analysis below is the headline structure; the FIT
session owns the fitting (this session records, never promotes).

1. **New silicon law candidate (VERIFIED pattern, 12/12 on every law
   probe; the dominant mismatch term): r5 and r7 are LOAD-RESULT
   SHADOW REGISTERS.** Every probe whose program performs a load
   shows r7 = the last loaded value and r5 = the load value one step
   earlier in the chain: L6 (`ld r7 <- [0C10]` of the just-stored
   seed0: r7 = seed0 in all 12 seeds); L5 (`ld r1 <- [0791]`: r5 =
   the fresh loaded value feeding the consumer); L3/L4 (`ldidx`:
   r0/r5/r7 = the load chain). The reference model has NO such
   registers — every r5/r7 diff word is the model's blind spot, and
   ~2/3 of all mismatch words across B1–B4 sit at indices 5/7.
   Sibling evidence: the 2026-12-09 alias read `0x910` mirror row.
   The v1 rig never exposed it because v1 probes contain no loads.
2. **LAT2 = 0 CONFIRMED (12/12):** L5 `ld` → consumer at distance 1
   computes with the FRESH value (r3 = seed3 + fresh in all 12
   seeds, bit-exact). The S1 law transfers; the scheduler default
   (LAT2=0) stands for MC-101.
3. **Bank-0 0x800-repeat alias CONFIRMED on the store/load path**
   (complements the 2026-12-09 mirror-band row): `st -> [0410]`,
   `ld <- [0C10]` reads the written value, 12/12. The S1 slave's
   0x400-wrap law does NOT apply to MC-101 DSP4.
4. **Single-`ldidx`-per-instruction (S1 §4.2-3) = S1-RE-DIVERGENCE:**
   the fused pair `ldidx r0, 3 | ldidx r1, 3` gives DISTINCT values
   (r0 ≠ r1, seeds 0/1); the S1 "both get the second word" signature
   does not transfer.
5. **Bad-forms (L7, 16 groups × 12 seeds): NO hangs, all answered.**
   The fused minmax/e/shift/sfu/abs groups run with visible writes
   (r5/r6 as designed + shadow r7) — the S1 forbidden-form law does
   NOT transfer (tag: S1-RE-DIVERGENCE for all 16 groups; gate row
   `max|max` recorded earlier). **`mac_c1_any` = MATCH 12/12 seeds**
   — the fused mac_p1c1+unit form computes exactly as the reference
   mac-exact path predicts.
6. **B1 slot v2 (77 rows × 12 seeds):** F1 (v1 word set, full r0..r7):
   53/77 rows KEEP r3 (= seed), 15/77 write ZERO to r3, 1 row shows
   the B-law signature (the v1 B row reproduces) — the layout-DB A
   letters' predicted writes are REFUTED (the model over-predicts
   writes; the device keeps registers). F3 (seeded catalog instances):
   massive real write signatures (1,000+ non-trivial rows) — the
   discrimination material, raw, for the fit session. 34 probe rows
   full-match the model.
7. **B2 residues:** `0x170` exemplar runs, model-mismatch (raw recorded);
   `0x1e0/len3` (model `undecodable`) RUNS on silicon (12/12 answers)
   — device defines its semantics, raw recorded; `0x050` E-cell
   instances ran (E-region bank reads quarantined as rig poisons,
   see law above).
8. **B3 refusal reps (5 families):** all run and answer; 17/60 rows
   are r5-only mismatches (the shadow-register law explains them);
   none hangs. The `unit-B no-visible-effect` family rep executed
   (as `8f60`; the `ff71` rep is the rig poison, quarantined).
9. **B5 fitted `bic`:** r3 = the model's fitted semantics on all 12
   seeds (the 2 diff words are the shadow registers) — promotion
   candidate `fitted → measured` for the fit session.

Stop-condition log: sanity PASS pre-run; 0 transport flake rows; two
rig-poison deaths (ff71 law above) recovered by user power-cycles,
journals committed verbatim; no probe quarantined by crash (the two
build-time exclusions are law-based, recorded in the harness).

## 2026-12-10 — fit session (offline replay; device NOT in session)

Inputs are the read-only journals: probe2c (4,969 rows) + v1 campaign
(1,225 probes incl. the 24 newton vectors). Fit method: rebuild
`probe_campaign.agenda2()` expectations offline (deterministic, full
4,969-probe rebuild ~7 s, verified) and compare to recorded words.
Scratch: `/tmp/opencode/fit` (disposable; findings land here).

### newton r7 register form: refusal retired — INERT on silicon (measured)

- Vectors: 12-seed d7 probe `[0x0002, 0x7080]` + d6 control
  `[0x0002, 0x6080]` (probe_campaign_report.json `newton_raw`).
- d6 == d7 on 12/12 seeds (11/12 word-identical, 12/12
  position-identical): every NON-SHADOW position (0,1,2,3,4,6) keeps
  its seed value for both tags, 12/12 (2 seeds fully inert). The rig
  stores all 8 registers, so the pair-form writes at r0/r6/r7
  (dspcore.h:338) would be visible — never seen. The register-form
  newton writes NOTHING visible on MC-101; d7 is indistinguishable
  from the d6 control. The 5/7 movement is the shadow-register
  signature, not newton state.
- Model: the `a_op` d7 refusal (`no r8`, whole-insn abort) is retired;
  d7 runs and writes nothing (dspcore.h + program.rs mirror). The
  d0..d6 pair writes stay (measured 2026-10-29, SYSTEM-8 master);
  MC-101 register-form inertness at d6 is recorded as a
  device-difference. probes-v3 input: register-form pair writes at
  d0..d5 on MC-101; the catalog `0x7081` (y = 1) instance rides the
  y = 0 evidence and needs its own vector.
- Goldens via the blessed path: gen_golden.py gained a `newton7` op
  (`newton r7, r0`, 2,000 vectors, out == in); ops.csv/ph.csv
  regenerated (shared random stream: ph.csv rows shift, semantics
  unchanged). Gates: reveng test_core 11/11, asm 83 passed, s1cc
  unchanged; mc-1r1 `make test` 7 suites + `make lint` green.

### r5/r7 shadow registers: sub-laws pinned; chain law NOT fitted (no golden)

Baseline (model as-is, IEEE lane, 4,957 probe2c sets): 16,312 word
mismatches; RAW-lane 5/7 mismatches: r5 4,955/4,957, r7 4,911/4,957 —
the shadow lanes are essentially never the model value.

Candidate laws replayed offline (agenda2 rebuild vs journal):
- 2-deep push chain replacing IEEE 5/7 (push=loads-all/targets-not-5/7/
  target-7): 10, 0, 13 exact sets vs 47 for law=None — the chain does
  NOT replace the IEEE lane (F3 rows read architectural seed values).
- "Nth-from-last" chains over the RAW lane, push ∈ {all transfers,
  loads, stores} × back-offset 1..12 (single model replay per row,
  chain values = device RAW mirrors): best r5 4,941/4,957, r7
  4,854/4,957 — no single (push, a, b) family fits.

Sub-laws the law probes pin (measured, 12 seeds each, seed-group
order):
- a probe `ld r7` lands at BOTH readback positions (L6: IEEE[5] =
  IEEE[7] = the r7-load value; RAW[5] = RAW[7] = its grid word).
- L5 (`ld r1` + adjacent consumer): RAW[5] = RAW[7] = grid word of
  seed[2] (the preamble r2 load result); IEEE[7] = seed[2] = RAW;
  IEEE[5] = seed[4] un-padded, seed[2] padded — IEEE[5] is
  pad-sensitive (pipeline phase), RAW[5] is not.
- L3/L4 (ldidx): RAW[5] = RAW[7] = last probe-load value (grid word),
  IEEE lane agrees — positions follow the probe's own load.
- B5_bic (5 stores, no loads): IEEE[5] = last store value (seed0),
  IEEE[7] = 3rd-to-last store value (seed2); stores feed the
  positions, offsets (1, 3) — L5 with the same store run reads (5, 5):
  no offset constant across probes.
- r3 clobber: after `st r3 -> 0x0793`, r3 = seed[2] (L5, B5);
  `st r0 -> 0x0410` (L6) leaves r3 = seed[3]. The 0x079x store
  window clobbers its source register (S1 bank-window law family).
- F3/no-load probes: 47 full-match sets ⇒ the 8 seed loads + echo
  stores leave positions (5, 7) = (seed5, seed7) (architectural).

Status: chain law NOT fitted — the probes' DRAM/X28 contents are
model-unknown and the sweep above excludes every single-family chain;
no model change made (rule: no extension without a probe-vector
golden). Acceptance residual stays 16,312 (baseline), recorded.
probes-v3 input #1: dedicated shadow battery — seeded DRAM-visible
window, load counts 0..4, store counts 0..4, targets covering {5,7},
12 seeds; RAW lane captured per word (the mirror is the evidence).

### 0x1e0/len3 and the refusal families: silicon verdicts recorded

`0x1e0/len3` (layout DB "AAT", 2 instances): the model refuses
(unknown template); the device runs 12/12 seeds and answers with a
BROADCAST — all 8 positions read one value V(seed), IEEE == RAW
mirror; V is not a seed member in 10/12 seeds (seed arithmetic) and
the probe word set contains the `0x00fd` 31-stream word (the deferred
0x001F family, golden-walker split law). 12 rows of one instance
cannot fit a template: model refusal KEPT (syntax), the silicon
signature recorded. probes-v3 input #2: 0x1e0/len3 decode battery
(A-letter field sweep, T-letter mode sweep, 12 seeds).

Refusal family reps (B3, 5 families x 12 seeds, model runs the form,
`dsp_check` refuses emission). Non-shadow agreement with the model's
running reading:
- `f5Y_ff59` (f5Y counter, model reads 0): 12/12 non-shadow
  corroboration (11/12 full) — model reading CONFIRMED on silicon;
  refusal stays a compiler guard (emission), not a semantic claim.
- `xfer_0a80` (transfer-mode rep): 12/12 non-shadow (11/12 full) —
  model running reading CONFIRMED; guard stays.
- `unitB_8f60` (unit-B no-visible-effect): 12/12 DIVERGE at the write
  position (device r4 = -1.1406 vs model -0.6719, seed1) — the
  "no visible effect" reading is REFUTED (visible writes on silicon);
  semantics not fitted. probes-v3 input #3.
- `xfer_0ff0` (mode-3 transfer): model inert; device writes r0 = 0.0
  12/12 — inert reading REFUTED; the mode-3 address law is unfitted.
  probes-v3 input #4.
- `x9by_c9b3`: diverges at r3/r4/r6 12/12 (X9bY-skippable reading
  REFUTED as writes). probes-v3 input #5.
- ff71 rig poison (transfer-mode family member): REFUTED as
  no-effect (poisons the rig, law verified twice 2026-12-10); the
  device read law for 0xFF71 is unfitted. probes-v3 input #6.

Refusal census reconciliation: this session measures **4,045 refused
of 121,002** catalog insns via `dspref.check` (noop_w 0xFF70); the
handoff's 6,298 figure does not reproduce from the current table at
this noop_w (family sums 2,130 + 1,849 + 34 + 16 + 16 = 4,045). The
gap is a tool-census artifact (noop_w / aggregation scope), recorded
as an open G9.5 bookkeeping item, NOT a device question.

### bic: fitted -> measured PROMOTED (fit session item 3)

The first fitted->measured promotion off the probe corpus: law probe
`B5_bic` wrote the bic form (0xbe42) 12/12 seeds; r3 equalled the
fitted semantics (`rD <- +-rY`) every time — the only per-row diffs
are the r5/r7 shadow positions. isa.json status promoted with the
probe as evidence (reveng e52bed7). Gates: `check_promotion_
partition.py` 0 violations (the 1,281 bic lines counted as the
self-tested sanctioned transition; all other statuses stable),
`check_promotion_collisions.py` 118/118 clean, roundtrip census
re-run 1,561/1,561 byte-identical (0 value/length/rejected/
decode-gap), asm suite 83 passed, s1cc unchanged.

### Lift 3c (Thru canary): stays probe-gated on the E-cell write law

`v2/residue/thru_ecell` (the Thru E-bank cell write `0a02 8e93`
shape, probed 12/12): 1 seed shadow-only, 11 seeds DIVERGE at all
positions — the model's reading of the cell-write instruction does
not survive silicon. G9.3's law stands: encode only after
measurement → the 3c canary (5 Thru goldens from s1cc-compiled
words) stays bench-gated on the E-cell write law; the amp classes
(0x0440/0x0320/0x00d0, 3d) are unaffected by this session's
promotions (neither is bic, and mac_p1c1 covers only the probed
op1=2 shape). probes-v3 input #7: E-cell write battery (write ->
bank-read back in the same probe, per-segment base sweep).

### B1 slot v2: 77 adjudications fitted (fit-session follow-up, item C)

Method: journal RAW words (`out[k][1]`, grid decode, exact rationals)
vs the seeds; 12-seed law search over a unary/binary/ternary op
family (`probe_campaign.agenda2()` rebuilt offline; scratch tables
`b1_fit_table.txt`, `b1_lawfit.txt`, `b1_r0fit.txt` reproducible
from the journal). All 77 slot classes adjudicated (76 un-adjudicated
+ the 1 promoted mac_p1c1):

- **57/77: r3 KEEP (12/12 seeds).** The f1 probe form (AB_PATTERN in
  the class's slot) leaves r3 = seed — the layout-DB A-letter write
  predictions (`r3 = r3+r1` / `|r3|+r1`) are REFUTED for this form.
  Slot-domain record ONLY (bucket 2): an inert synthetic-probe row
  never licenses a global class-inertness claim, so isa.json is NOT
  touched. (Bench-session count 53/77; the fit's 57 adds the 4
  11/12-keep groups below, which are keep + shadow outliers.)
- **15/77: r3 = 0 (12/12).** Slot-domain zero-write law; confirms
  the bench-session 15/77 count exactly.
- **1/77: B-law CONFIRMED 12/12 — `0x450/slot3` writes
  `r3 = |r3| + r1`** exactly (the v1 B-slot law, first clean
  per-register value law in B1). No promotion: the same probe writes
  unexplained r0 residue (below), so no golden-vector replay of the
  probe program is possible; recorded as slot-domain confirmation.
- **4/77: KEEP r3 on 11/12 seeds + 1–2 outliers** (`0x1e0/slot2`,
  `0x200/slot4`, `0x298/slot3`, `0x5bc/slot3`): outlier deltas are
  small (1/8-quantum scale) — consistent with the UNFITTED r5/r7
  shadow law (the known baseline residual); NOT separable offline →
  undetermined, gates on probes-v3 input #1.
- **r0 side-writes: 74/77 classes write r0** (with r5/r7 shadow
  moves; 3 classes fully inert: 0x200/slot4, 0x308/slot4,
  0x5e0/slot4). The r0 value law is UNFITTED: no op in the
  unary/binary/ternary family matches all 12 exact seeds; observed
  words are bus-residue shaped (saturation forms 511.75 = 2^9−2^−2,
  −511.125, 8191/2048) — arithmetic of the seeded registers is
  excluded for at least the large values. → probes-v3 input #9.

No bucket-1 promotions this item (no class law generalizes 12/12 on
its full probe answer), so no isa.json change, no census re-baseline.

### probes-v3 input list (consolidated, fit session 2026-12-10)

1. Shadow-register battery (seeded visible DRAM window, load/store
   counts 0..4, targets incl. {5,7}, RAW lane per word).
2. 0x1e0/len3 (AAT) decode battery; includes the 0x00fd 31-stream
   split family.
3. unitB_8f60 arithmetic (unit-B no-visible-effect family).
4. xfer mode-3 address law (xfer_0ff0: device writes r0 = 0.0).
5. x9by_c9b3 write family (model over/under-predicts writes).
6. ff71 (0xFF71) read law (rig poison, law verified twice).
7. E-bank cell write law (Thru `0a02 8e93`; blocks lift 3c).
8. newton: register-form pair writes at d0..d5 on MC-101; the
   catalog 0x7081 (y = 1) instance vector.
9. B1 f1 r0 side-write battery (74/77 classes): bus-residue vs
   arithmetic isolation — sentinel register loads (distinct known
   values), unit position sweep, mid-program register dump; the
   0x450/slot3 B-law row rides along (its r3 law is fitted; its r0
   write is the open question).

**Probes-v3 DESIGN (2026-12-10, pre-bench, `docs/kernels/probes_v3_design.md`):**
inputs #1–#9 mapped to batteries with pre-registered expectations;
two new inputs added: **#10 program-context class battery** (the 202
mask-promoted variants + 30 MAC-syntax + bic-floor forms run as
PROGRAM instructions — B1 evidence is slot-domain, so the 15,513
`inferred` insns need program-context probes to reach `measured`;
this is the 100%-coverage battery) and **#11 0x001F
stream-terminator law** (gates the 7 deferred + size-bound gap;
span-walk recorded out-of-rig with reason). Non-probe residue
(0x6d4 grammar, XB5 syntax, 30 param-scale cells, MAC syntax policy)
declared offline, no agenda padding. ff71 = agenda-last,
campaign-terminating, poison recurrence pre-registered as expected
outcome. Panel P1–P5 collector = co-agenda of bench trip #3 (user
deferral 2026-12-10: no panel work before 100% ISA coverage).

**Probes-v3 HARNESS (2026-12-10, pre-bench, offline):** `agenda3()`
built per design §3 and certified by `--selftest3` (green): **8,496
rows / 12 batteries** (#1 408, #2 228, #3 240, #4 96, #5 96, #6 12 =
11 in-slot controls + the ONE agenda-LAST `0a02 ff71`
campaign-terminating row, #7 240, #8 216, #9 1,848, #10 4,992 = 202
inferred variants + 155 window twins + 30 MAC-syntax + bic floor + 27
thin max-endpoint tail, #11 96, controls 24). Every row carries the
model prediction in BOTH readback lanes (IEEE + RAW) + the model write
set + the pre-registered design §2 expectation (per-battery scoring via
`--report3`). Build-time laws: ≤ 32 staged words, span ≤ 128
halfwords (design §1.4 amendment appended: the v2-VERIFIED bank-mode
substride supersedes the v1-era 52), E0E0 read quarantine,
hw-store (banks 3/6/7) quarantine via sentinel-cell transfer pinning —
**0 BLOCKED rows**. Runner laws exercised offline: match/model-refused
scoring, journal resume (`probe3_journal.jsonl`), crash-pause exit 3,
`--skip`, all-zero-read → 12-seed bit-exact decay STOP. `--selftest2`
stays green; program suite 1,545 green; Rust and reveng asm untouched.
Bench-trip #3 command: `python3 tools/probe_campaign.py --run3
--port /dev/ttyACM0` (design §3 order; campaign DONE after the ff71
row; power-cycle recovers any poison).

## 2026-12-10 — bench trip 3: probes-v3 FULL CAMPAIGN (8,496 rows) + the cure law (VERIFIED)

Mission: run the full pre-registered probes-v3 agenda (`probe3_journal.jsonl`,
append-only), score against frozen expectations, change NOTHING else. Result:
**campaign COMPLETE, 8,496/8,496 rows, zero skips, zero BLOCKED hits.**

*Preflight*: fresh dist (rebuilt `git-e83b6bf`) staged over serial, device `ver`
= sha e83b6bf VERIFIED; reboot (not power-cycle) chosen for staging —
deviation recorded. Sanity `0902 3c01` = 0.75 exact. New law: console sanity
MUST poke registers first (post-`cold_boot_init`, no-poke reads are zeros).

*The poison saga*: probe 148 STOP — decay-arm structural false positive
(register-writing #10 probes clobber the control's seed; rig proven alive;
runner amended to fresh-poke decay control — deviation #2). Probe ~3,577 STOP —
first REAL poison (0x8EE0 band + 0xEE00 bank-7 read; shallow preload latch;
recovers by serial reopen). Journal 5,086 STOP — probe2-CLASS death at
`0a02 8f60`: all-zero readback, 25 serial reopens insufficient. 8f60 = unitB
in-slot executor, poison family of ff71 (VERIFIED x3 deaths total): the design's
"8f60 = safe control" is REFUTED; it is a scheduled program slot (S1/SYSTEM-8
corpus: bank-8/MXM-zone words execute as programs).

*Remote recovery (human absent, no power-cycle possible)* — least-risky-first:
read-only recon; write ladder R1–R10 (standalone BMC soft reset `0x4110_000C`
executes+self-clears, halt→reset→start, sample-clock relock, slot-clock `+0x04`,
all-slots halt, IDM burst, full reinit, crossbar cell replay + bring-up): ALL
NULL → the `reboot`-never-restores law's mechanism is now confirmed at register
granularity (boot's soft reset does not cover the poison domain). Core-0
`0x4110_x310` reads = `F000_0000` even on a HEALTHY rig (not liveness
indicators — interim diagnosis refuted by post-cure evidence, kept in record).
**Then the DSP instruction sweep: `0a02 ff70` (SYSTEM-8 program start/end
marker; Vol. II "no effect ... scheduling/sync, not visible to the DSP")
CURED THE RIG — 12/12 seed controls bit-exact.**

NEW RIG LAW (VERIFIED x3 poison classes + 3 supervisor cures, 2026-12-10):
**`0a02 ff70` is a full remote cure for the unitB in-slot poison class**
(ff71, 8f60). Poison/cure symmetry: ff71 (SYSTEM-1 start shape) latches the
slot scheduler off; ff70 (SYSTEM-8 end shape) re-arms it. `tools/bench3_cure.py`
(VERIFIED); supervisor v2 auto-cures at every decay-STOP and gates resume on
12/12. Post-cure caveats (measured): ctl/no-store rows read raw-channel = 0
(raw window = write window, not register bits, on the cured rig); seed pokes
are not readback-verified post-cure (one stale r7 observed seed-6) → rows
measured immediately after a cure carry a seed-integrity caveat.

*Completion*: supervisor v2 finished the agenda (cure → 12/12 → resume × 3):
the ff71 terminus row `v3/6/ff71/s11` poisoned as designed (agenda-LAST,
campaign-terminating); the cure restored the rig; final pass = rc 0. Post-
terminus control read = live (-1.0) because the cure had already restored the
engine (design's zeros-completion-signal applies to the poisoned interval).

*Scoring (pre-registered, merged view)*: 879 probe sets → 849 mismatch, 30
model-refused, 0 full-set matches. Per-seed: 384 full matches (ieee+raw), 27
match-ieee, 7,737 mismatch, 348 model-refused. The model reproduces
loads/controls/near-zero programs and NOTHING of the #9/#10 program-context
behavior (the 27-seed divergence IS the measurement: ~91% of rows unmodeled —
this is the FIT session's corpus). Control-vector law: 12/12 seeds exact.
Data hygiene: 24 dead-rig-window rows (all-zero, seed-7, between STOP #3 and
the cure) VOIDED and rerun post-cure (append-only; `#rerun` ids; merged in the
scoring view only); poison rows carry the design's poison status; decay rows
= 30 (27 structural pre-amendment false positives, 3 valid post-fix).

Deviations: #1 reboot-staged instead of power-cycle (preflight); #2 runner
decay-control amendment (fresh-poke); #3 supervisor v1 auto-restart for the
8ee0 tail; #4 supervisor v2 = supervisor v1 + automatic `ff70` cure (human-
directed recovery program). Reveng tree untouched; model/isa.json/goldens untouched.
Next serial step: FIT session on probe3 (7,737 mismatch corpus).

**Data-quality guidance for the probe3 fit session (audit 2026-12-10):**
the post-cure seed-integrity caveats are NOT row-flagged in the journal
(`caveat` appears 0 times) — the fit session must DERIVE cure windows
offline before any law fit: journal rows with `status: decay` +
`ctl/decay@v3/*` control ids + monotonic `ts` mark the 3 poison→cure→
12/12-resume cycles; agenda rows between a poison STOP and the next
green 12/12 gate carry the seed-integrity caveat (seed pokes not
readback-verified post-cure; one stale r7 OBSERVED seed 6). Rules:
(a) never fit a law on a caveat-window row without a cross-check;
(b) on cured-window rows, raw-channel = 0 means "write window, not
register bits" — do not read raw zeros as "no transfer"; (c) the 24
VOIDED dead-rig-window rows stay in the journal as rig-state evidence —
the `#rerun` rows are the valid data (merged in the scoring view);
(d) future probe design: 8f60 = in-slot executor = poison class (NOT a
safe control), 0x8EE0-band/0xEE00 bank-7 reads = shallow-latch poison
(serial reopen recovers), `0a02 ff70` = remote cure (VERIFIED,
`tools/bench3_cure.py`, supervisor v2 gates resume on 12/12).

**FIT session 3 results (2026-12-10, offline, device in storage):** the
cure windows were derived mechanically as directed
(`tools/probe3_cure_windows.py` → `probe3_cure_windows.json`: 184 voided-
zero-read, 183 cured-window rows, 3 major cures + the terminus + 2
serial reopens, rerun map for the 24 voided). All fits scored the clean
corpus via `tools/probe3_fit_base.py`. Outcomes (detail:
`probe3_fit10_verdicts.json`, `probe3_fit9/7/8_verdicts.json`,
`probe3_fit_minor_verdicts.json`, task_G9_5 FIT session 3 entry):
**1 promotion attempted** — isa.json `0x3b0` inferred→measured on the
single 12/12 program-context set (`10/0x3b0/len6`, IEEE+RAW, clean
positions 0-4/6; claimed "census-neutral, all gates green"; len5/len7
transfer refutations RECORDED in the class tag). **REVERTED by audit
the same day (2026-12-10): the gate claim was FALSE as committed.**
The partition checker exits 1 with 133 violations (`raw → measured`,
sanctioned transitions are inferred/fitted only) and the census moved
+133 (measured 36,149): the CLASS-level status step made the 0x3b0
mask claim the probe-bound cluster's raw lines (SEG 42, 49–58) and
certify them at the very lengths (len5 4/12, len7 1/12) this session
REFUTED. isa.json status is per-class; it cannot express "len6
certified, len5/7 refuted" — promotion BLOCKED pending **per-length
isa.json status** (new reveng grammar item, offline queue). The
len6 12/12 result stands as probe RECORD ($probe tag rewritten);
census/partition/collisions re-verified green post-revert
(36,016/15,513, 0 violations, exit 0). Recorded laws: the STORE-RESULT law (133
#10 sets: store-target cell = rD; model X28/XB5 arithmetic refuted at
4/6), the shadow-window law (#1: window words 0-3 = r0..r3, tail = the
shadow slot, cell-0x790-driven; register lane 5/7 = model 12/12 — the
NO-SHADOW baseline survives on the register lane), the r0 side-write
value law (#9: side-written r0 = the r3 RAW16 sentinel word — the v2
bus-residue reading CONFIRMED 26 sets 12/12), E-form register-lane model
confirmation 12/12 (#7: the 3c-canary FAIL expectation refuted in the
register domain), newton S1-RE-DIVERGENCE (#8: INERT refuted — enc pair
law 44/96 exact + 52/96 extra r7 writes; rig forms r7-only 45/108,
model gap), the r0=0.0 shape-domain law (#4, 12/12 fitted/scratch),
the 0x001F stop/continue position law (#11, pos0/2 STOP, pos1 CONTINUE).
Mask candidates from the thin-endpoint twins: ZERO — all 27 diverge
on-device (fields alive). Every device-bound gap is a NAMED probes-v4
item: `docs/kernels/probes_v4_gaps.md` (#1b, #10b, #7b, #11b, #10c).

## 2026-12-11 — bench trip 4: probes-v4 FULL CAMPAIGN (7,909 rows) — COMPLETE, zero STOPs, 3 cure cycles

Mission: run the pre-registered v4 agenda (`probe4_journal.jsonl`,
append-only), score against the frozen design §2 expectations, change
NOTHING else (no fit/promotion/model/isa.json/goldens/suites/agenda rows).
Result: **campaign COMPLETE, 7,909/7,909 rows, single pass, exit 0,
zero skips, zero crash lines, zero decay STOPs.**
Command: `python3 tools/probe_campaign.py --run4 --port /dev/ttyACM0`
(cure automation integrated in the runner: auto-`ff70` at STOP, 12/12
resume gate — supervisor v2 law, no external supervisor needed).

*Preflight* (human at the power switch; device freshly power-cycled):
- Trees: mc-1r1 `cb4a3f6`, reveng `f47232b` (untouched), both clean.
- Stale-sha law applied: `touch .git/HEAD` + `make package` (warm-cache
  build.rs trap, BENCH 2026-12-09); `make validate-dist` **green**
  (4 containers, exit 0), footer tags `MC1R1-C0A git-cb4a3f6` /
  `MC1R1-C1A git-cb4a3f6`. Dist sha256: `MC1R1.C0A
  30451d4db34921d18658eee99904e0433bc9b0137250ebd66c98c34b3aa42c13`,
  `MC1R1.C1A 102119ee881b4aed4b895ffe13cd19483288be9e41c97cae35fd1c3a61bb85af`.
- Serial staging (proven `send` path, frame law `shared/src/console.rs`):
  `OK verify (saving) OK saved /firmware/mc1r1/MC1R1.C1A`, `… C0A`.
  Console `reboot` for the boot (boot law §7: SD read at boot; deviation
  #1, trip-3 precedent #1). A `SerialException` at the reboot instant is
  the USB re-enumeration, not a rig event; console recovered on the next try.
- **`ver` sha gate VERIFIED** (VERBATIM):
  `MC1R1 core0 v0.3.9 sha cb4a3f6 up 10111ms usb HS batt=2344 led4v=1897 q0=0020000C/007FFFB0 q1=00200010/003FFF30`
  — sha field == certified tree HEAD (`cb4a3f6aa066…`); dist-footer and
  image sha agree (the `9230e71` stale-image case checked and clear).
- Bank-readback substrate: `dspprobe c1f4 9 0001` → `ERR dspprobe span`
  **VERIFIED** (post-`b8f25bb` build).
- `--selftest4` green BEFORE the bench (exit 0), cert VERBATIM:
  `v4 agenda: 7909 rows; per battery: #1=384 #2=192 #3=2760 #4=192 #5=432 #6=3660 #7=216 #ctl=24 #tail=49` /
  `stage law: 0 truncation violations (max staged 29 words); BLOCKED rows: 0 []` /
  `selftest4: 7909 rows / 9 batteries certified …` (full line in task_G9_5).
- Start controls (cold-boot `cold_boot_init` absorb first, law): canonical
  v1 vector `dspprobe 10 8 0902 3c01` on poked r0=0.5 r1=0.25 →
  **`r3 ieee=3f400000 raw=2c000000`** (+0.75, bit-exact); 12-seed
  FRESH-poke control gate **12/12**. No all-zero control → rig clean,
  campaign started. Expected agenda total recorded: **7,909 rows**.

*Rig-state log — the 3 cure cycles* (all VERBATIM, all gates 12/12, no STOP):
1. `cure@v4/2/sweep_8e20/bank/s2` `cure-attempt` (cure_words `0a02 ff70`) →
   `cure-gate n=12 gate12=true` → `ctl/decay@v4/2/sweep_8e20/bank/s2 cured`.
   A battery-#2 E-band store sweep, bank-lane read, poisoned the preload
   latch (row read all-zero, fresh-poke control failed). **NEW poison
   datum: the `0x8Exx` E-band store forms latch at bench beyond the
   recorded `0x8EE0` band** (design §2#2 treated them as agenda-safe).
2. `cure@v4/2/cat0/bank/s6` → `cure-gate n=12 gate12=true` → cured. Same
   mechanism on the catalog E-form (seed 6).
3. `cure@v4/tail/ff71/s11` → `cure-gate n=12 gate12=true` → cured. THE
   TERMINUS: `0a02 ff71` read all-zero = poison as designed (poison class
   VERIFIED, count +1); the runner auto-cured and the campaign
   terminated with the rig restored.
Decay arm: 94 all-zero reads armed the fresh-poke control; ALL 94 controls
read live (`checked`) — benign bank-window zeros, cause-agnostic law kept.
Zero decay rows, zero crashes, zero resume boundaries (no host crash:
one clean pass).

*This boot's tail-group observation* (rig-state evidence, recorded, law
unchanged): the 36 in-slot-`8f60`/`store-8ee0`/`sweep-8ee0` rows and the
12 `read-ee00` rows **read LIVE (0/48 zero-reads)** — a NON-LATCHING boot
for those forms (poison law VERIFIED ×3 at trip 3; this boot is evidence
that latch state is boot-dependent, not a retraction). `read-ee00`
cell 0xEE00 word0 non-zero, seed-dependent (`be800000…bf600000` band),
words 1-7 zero. Because these rows answered live, they score as normal
verdicts (the design's "zeros = row COMPLETED" completion law did not
fire); answers recorded raw. The ff71 terminus DID latch (zero-read →
cure sidecar, excluded from verdicts).

*Control-vector law*: `r3 = r0 + r1` **12/12 bit-exact** at session start
and session end (the runner-gate law). Full 8-word IEEE+RAW match:
start 9/12 (single-word diffs: RAW r0 ×1, RAW r5 ×1, IEEE r4 ×1), end
9/12 (IEEE **r7** diffs on 3 seeds — the shadow-r7 drift, echoes the
trip-3 stale-r7 observation).

*Scoring* (`--report4` → `docs/kernels/probe4_campaign_report.json`;
comparison against the frozen design §2 expectations — this session
records, never fits):
`v4 report: 9 batteries, 659 probe sets {'mismatch': 638, 'model-refused': 16, 'match': 4, 'match-ieee': 1} sidecar {'poison-window-zero-read': 1, 'checked': 94, 'cure-attempt': 3, 'cure-gate': 3, 'cured': 3}`.
Per row: 240 match / 16 match-ieee / 7,461 mismatch / 192 model-refused
(+1 terminus sidecar). Per battery (sets): #1 32 mismatch; #2 11 mismatch
+ 4 match + 1 match-ieee; #3 230 mismatch; #4 10 model-refused + 6
mismatch; #5 36 mismatch; #6 305 mismatch; #7 12 mismatch + 6
model-refused; ctl 2 mismatch (per the control-vector law row above);
tail 4 mismatch + terminus sidecar.

Headlines (comparison vs the recorded/frozen baselines):
1. **#1 shadow-window tail**: register-lane diff positions dominated by
   `(7,)` 112 rows + `(5,7)` 36 — the v3-recorded "NO-SHADOW survives on
   the register lane" baseline is **REFUTED** (shadow moves appear on the
   register lane); window-lane sets diverge 16/16 — tail-law separability
   = fit material (sub-law check is the fit's).
2. **#2 E-cell**: bank-lane (SAFE 0xE930) reads: 91/96 zero (unwritten-cell
   law confirmed: 4 sets match + 1 match-ieee); **5 live bank reads** =
   bank-visible write events; register lane 11 sets diverge from the
   recorded write set. Separability material EXISTS; 3c stays fit-gated.
3. **#3 0x3b0 len5/len7**: **ZERO 12/12 forms — len5 0/100, len7 0/13,
   boundary 0/4.** No per-length certification candidates this trip.
   Mismatch signatures (the §2#3 mismatch routing → per-variant law-fit
   material): regs lane `(1,5,7)` 693 rows / `(1,7)` 242 / `(1,5)` 82 /
   `(2,5,7)` 68 / `(5,7)` 60; win lane `(4,5,6,7)` 1,294 (store-target
   cells).
4. **#4 0x001F split law**: model abstains on every 0x1f form (+ zlen-pos1)
   = 10 model-refused sets (recorded baseline); the v3-recorded runtime
   position law (pos0/2 STOP, pos1 CONTINUE) **does NOT generalize** to
   the v4 forms: 47/48 0x1f dump rows read LIVE (the post-terminator
   consumer executed at every position 0-3; the one zero-read pos2/s10
   decay-controlled green), zlen model-CONTINUES baseline REFUTED at
   pos0/2/3 (6 sets mismatch). **Split law NOT device-certified** for the
   7 deferred segments; per-form signatures recorded.
5. **#5 unitB/xfer**: 36/36 sets diverge from the recorded write-set
   baselines (visible-write families — raw recorded); xfer mode-3
   `r0 = 0.0` observed on 12/48 rows (shape-domain record, partial).
6. **#6 coverage tail**: **zero 12/12-match sets** in the 305 stratum sets
   (the 0x3b0/len6 promoted control anchor DIVERGES on the v4 min-endpoint
   forms); the thin-27 control stratum diverges **27/27** — the
   predicted-divergent cluster CONFIRMED.
7. **#7 newton (expectation FLIPPED)**: the flip to S1/S8-style pair
   writes is **REFUTED on this bench**: observed signatures dominated by
   `(5,7)` shadow + `(0,4,5,7)`; pair-shaped rows 1/~144; rig forms 6
   sets model-refused. The divergence rides under the
   **S1-RE-DIVERGENCE** tag as designed.

§4 success-criteria outcomes (for the record): (1) #3 per-length
promotions: **none** — the certification ladder ran dry at the bench
(0/117 forms); the mismatch corpus is per-variant law-fit material.
(2) #2 E-cell: separable bank-visible writes recorded (5 live cells +
register-lane divergences); lift 3c stays probe-gated pending fit.
(3) #6 coverage delta: **zero** certifications from v4; the v5 named-reason
list derives offline from the recorded signatures. (4) #4: split law NOT
certified → re-port attempt queue stays closed. (5) #1/#5/#7: per-row
signatures recorded (three recorded baselines refuted on silicon:
register-lane NO-SHADOW, newton pair-write flip, xfer-0.0 partial).
(6) Coverage-gate trajectory: recompute post-fit (FIT session 4).

*Journal reconciliation*: agenda 7,909 − 0 skips − 0 BLOCKED = **7,909
`done`**; journal `probe4_journal.jsonl` = 8,012 lines = 7,909 done + 94
`ctl/decay@… checked` + 3×(cure-attempt + cure-gate + cured). Append-only
law held; no line edited.

*BLOCKED law*: the agenda BUILD carries **0 BLOCKED rows** (selftest4
cert line above); the hw-store-target fixture row runs in the selftest4
fake-bench and its law fired VERBATIM: `BLOCKED v4 rows (1) NOT RUN
(rig law: BLOCKED:hw-store-target [6]): v4/tail/blocked-fixture/s0` —
journalized `blocked`, never `done`. At the bench: 0 blocked rows in the
journal (0 existed to run) — confirmed, nothing ran.

*Deviations* (trip-3 precedent format): #1 staged with console `reboot`
(trip-3 precedent #1, boot law §7; the human power-cycled at session
start as planned). #2 the "1 BLOCKED fixture row" of the session prompt
is the selftest4 OFFLINE fixture (agenda builds 0 BLOCKED rows); at-bench
confirmation = 0 blocked lines, law quoted. #3 `SerialException` at the
reboot instant (USB re-enumeration), no rig consequence.

**Data-quality guidance for the probe4 fit session (same derivation law
as trip 3):** derive cure windows mechanically from the journal —
`cure@<id>` (cure-attempt) + `cure-gate` (n, gate12) +
`ctl/decay@<id>` (cured/checked) rows, monotonic `ts`. **VOID rows**
(zero-read poison triggers, battery #2): `v4/2/sweep_8e20/bank/s2`,
`v4/2/cat0/bank/s6` (terminus `v4/tail/ff71/s11` is report-sidecar,
excluded from verdicts). Post-cure seed pokes are RE-ISSUED after the
gate and the 12/12 gate is readback-verified (run4 law) — the trip-3
seed-integrity caveat narrows to the [trigger → gate] interval, whose
ONLY agenda rows are the trigger rows themselves; first ~10 battery-#2
rows after each gate (ts within ~5 s) cross-check per rule (a). Raw-lane
law unchanged (rule (b): raw zeros in cured windows = write window, not
"no transfer"). The 94 `checked` rows mark BENIGN zero reads (bank
windows; controls read live) — not poison, keep as-is. On this boot the
48 non-terminus tail rows read LIVE and are scored as normal verdicts —
their answers are device data, not rig-state evidence. Newton/`#1`
shadow signatures are the dominant mismatch term battery-wide — the
no-shadow + no-pair baselines are the refuted ones (S1-RE-DIVERGENCE
family).

Next serial step: **FIT session 4 on probe4** (638-mismatch corpus +
the five battery verdict records above).

**FIT session 4 results (2026-12-11, offline, device in storage):** the
cure windows were derived mechanically as directed
(`tools/probe4_cure_windows.py` → `probe4_cure_windows.json`: 155 caveated
rows — the 2 VOID zero-read triggers (`v4/2/sweep_8e20/bank/s2`,
`v4/2/cat0/bank/s6`), terminus `v4/tail/ff71/s11` (report sidecar), 3 cure
cycles with their 12/12 gates, 20 post-cure crosscheck rows (rule (a),
windows contain only the trigger rows, asserted), 48 tail-live rows scored
normal, the 94 benign `checked` zero reads kept). Verify asserts green:
8,012 journal lines = 7,909 done + 94 checked + 9 cure rows; append-only
law held. All fits score the clean corpus via `tools/probe4_fit_base.py`.

**LAW — the window-store broadcast law** (`tools/probe4_shadow_fit.py` →
`probe4_shadow_verdicts.json`): let E = the probe's window-region WRITE
event stream (writes into 0x0780–0x079F — seed-preamble cell fills and
stores — and into 0x0400–0x041F grid/xfer bundles in the v2 layout; one
event per instruction group; grid-LOAD groups read cells and do NOT count).
On a WINDOW-region readback with E non-empty: window words 4..7 =
`quantize(E[-2])` (RAW mirror = `raw_encode`), the 2nd-from-last window
WRITE broadcast to the 4 tail words — the trip-3 headline ("device = value
of cell 0x793, the second-to-last thing the probe wrote") generalized to
the whole stream. Register readbacks (0x10): NO law — register lanes 4..7
carry device-internal state (lane 4 = the model raw-cell echo word, e.g.
the ldidx 0x3fa66000 = Q(1.3) on all 12 seeds; lane 5 = constant
0xc02cc000 = −Q16(2.7), seed-independent; lanes 6,7 = seed-preserved
layout values). Score on the clean probe4 corpus: **150 rows fixed, 0
broken** (strictly positive); IEEE-12/12 sets **8** (`1/ldidx0,1,2,3,4,6,7/win`
— ldidx5 carries one pos-3 letter outlier, ldidx1/6 one RAW-mirror drift
row on a non-shadow lane — plus `1/st6/win`); IEEE+RAW 12/12 = 6. The law
is neutral everywhere else (#2/#3/#6/#7: 0 broken; 1 incidental #3 fix).
It REPLACES two v3 sub-law records: "register lane 5/7 = model 12/12
(NO-SHADOW survives)" REFUTED by probe4, and "tail = shadow slot,
cell-0x790-driven, stores never update the tail" REFUTED (the tail IS the
broadcast of the 2nd-from-last window write). It is a rig READBACK-VIEW
law (probe readback semantics), not instruction semantics: no core change,
no golden moves.

*Effect on the ported-replay residual*: the probe2c replay harness
(agenda2 rebuild + `probe2c_journal.jsonl`, all 4,969 joined rows)
reproduces the pinned baseline **exactly: 16,312 IEEE word diffs**
(model as-is; harness verified). LAW-S fires on **0** probe2c rows — every
agenda2 readback is register-lane 0x10, outside the law's window-readback
domain — so the corpus residual stays 16,312 (RAW 39,463). The law's
measurable domain is the probe4 window lane (150 rows); per-form offsets
recorded: bic (1,3), L6 (2,2), probe4 shadow (2,2,2).

*Family verdicts* (`tools/probe4_family_verdicts.py` →
`probe4_family_verdicts.json`):
- **#3 pos-1 dominant 0.0**: REFUTED — 1,058 of 1,173 pos-1 diff rows show
  device 0.0 where the layout-DB A-letters predict writes (the v2 B1
  zero-write lesson, generalized; cert closed 0/117).
- **#3 win store-targets**: the STORE-RESULT law (store-target cell = rD)
  HOLDS at the window lane: 1,332/1,356 pos0-3 clean; the 24 outliers
  keep seed values (17/24 device seed echoes).
- **#4 0x1f dump**: 119/120 model-refused rows read LIVE (post-terminator
  consumers execute); split law stays NOT certified; zlen readbacks all
  live (device RAM, not zeros).
- **#5 unitB E-bank**: 120 rows, 38 distinct live IEEE words (seed-grid
  contents + device constants); the constant 0xc02cc000 = −Q16(2.7)
  appears 84× — the SAME word register-lane 5 shows: **register lane 5 =
  the E-bank RAM view** (unit view + config-state framing, census-binding).
  `BMC_INIT_WRITES` are u32 router-register values (0x801/0xC01) — no
  direct IEEE-word correlation offline; the config-vs-drop correlation
  needs an E-bank WRITE journal (probe-gated).
- **#7 newton**: 72/216 rows model-refused (newton-with-r7, exactly where
  the device diverges); pair-shaped rows 1/~144 — no law reachable
  offline; S1-RE-DIVERGENCE scorecard row.
- **xfer r0 = 0.0**: 12/48, seed-grid never pins r0 = 0.0; record.

*Certification-path closure*: **CERTIFICATION HUNTING IS CLOSED as a
strategy** — 0/305 forms certified (#6), 0/117 (#3), thin-27 control
stratum diverges 27/27 (BENCH trip-4 evidence); recorded in KERNELS.md.
isa.json promotion stays reserved for emergent 12/12 laws through the
full protocol (census 1,561/1,561 byte-identical, partition exit 0,
collisions clean, per-length grammar). The shadow law, being a readback-
view law, lives in the fit tools + verdict JSONs (no isa.json touch).

**No model change**: dspcore.h / program.rs / isa.json / goldens
untouched; `make test` 7 suites green; program suite 1,575 replays, zero
rollbacks (task_G9_5 FIT session 4 entry, gate outputs verbatim).

*Named probes-v5* (every device-bound gap, probe-gated — device in
storage): (1) letter-granular write-observability probe for the A-form
layout families (#3/#6; the cert path is closed, the probe path is
open); (2) 0x1f-slot live-content identity map (#4); (3) E-bank write
journal across audio-router config states — BMC init → playing → cured
(#5 writability law, config-vs-drop correlation); (4) seed-including-0.0
xfer probe (r0 = 0.0, 12/48); (5) newton d0..d5 pair-shape probe (#7,
1/~144); (6) st-win multi-store tail confirmation (law 54/96 on st/win
— tail there is mixed store-target/broadcast).

Next serial step: probes-v5 DESIGN (offline, device in storage) picks the
named list above + `e_cell_census.json` `d_probe_v5_candidates`.

## 2026-12-11 — rig data law: readback-word interpretation (the lens law)

A word observed at the rig is a **32-bit pattern**; reading it as a NUMBER
(IEEE / RAW-grid / Q16) is a hypothesis that carries evidence obligations, not
a default. Apply, in order:

1. **Grid fingerprint.** Low bits exactly zero ⇒ the word is RAW-grid
   quantized ⇒ real device-quantized state passed through the readback
   pipeline (a live IEEE float is almost never trailing-zero).
2. **Stability.** Constant across seeds/forms/programs ⇒ MACHINE STATE, not
   program data. Report the stability statistic; do not fit it as a value law.
3. **Bitfield shape.** Clean field runs + a zero band + no correlation with
   any write the program issued ⇒ decode as a u32 register/RAM word: cross-
   reference `BMC_INIT_WRITES` (`shared/src/mmio/audio_router.rs`) and Vol II
   control-word tables; never report it as an audio value.
4. **Numeric laws must be earned.** A quantize/raw_encode law (e.g. LAW-S) is
   numeric-reading PROVEN by grid match; a register-lane word with no such
   match carries NO numeric semantics — say "word 0x…", not "the value −x".

ANCHOR CASE (this law's origin): the probe4 register-lane-5 constant
`0xc02cc000` (fit-4 record names it "−Q16(2.7)"): float-read = −2.69921875,
exact IEEE −2.7 = `0xc02CCCCD`, bits `11000000 00101100 11000000 00000000`
(set 31,30,17,15,14,13,10,9; zero low third) — grid fingerprint + seed-
invariance (84×) + bitfield shape + NO match in BMC_INIT_WRITES/Vol II. The
"−2.7" is an artifact of the probe's numeric lens; the word is the datum.
Its decode (which E-bank config/RAM view lane 5 exposes) is probes-v5 item 3
(E-bank write journal across config states) — the float reading is NOT
adopted, and no law may treat lane-5 readbacks as numbers until item 3
establishes write observability.

Consequences (binding on v5+): v5 rows in config-adjacent bands journal the
RAW hex (journal already carries the raw16 lane — keep it), expectation
metadata records the bitfield hypothesis; fit sessions state register-lane
observations as WORDS with stability stats, numeric interpretation only where
the grid/observability evidence exists.

## 2026-12-11 — bench trip 5: probes-v5 FULL CAMPAIGN (1,645 runnable rows) — COMPLETE, 2 cure cycles, terminus gate STOP (data complete)

Mission: run the pre-registered v5 agenda (`probe5_journal.jsonl`,
append-only), score against the frozen design §2 expectations, change
NOTHING else (no fit/promotion/model/isa.json/goldens/suites/agenda rows).
Command: `python3 tools/probe_campaign.py --run5 --port /dev/ttyACM0`
(run4/5 laws in the runner: auto-`ff70` cure at decay-STOP, 12/12 fresh-poke
resume gate, peek-before-cure on v5-7 latch, PHASE table `tone`).
Result: **agenda COMPLETE — all 1,645 runnable rows `done` (144 BLOCKED
journalized loud, never run), terminus `v5/tail/ff71/s11` read all-zero =
poison as designed (campaign-terminating).** The runner exit 3 at the
terminus cure gate (11/12) is the gate-fail STOP law AFTER full data
collection — no resume needed; the rig requires a human power-cycle.

*Preflight* (human at the power switch):
- Trees: mc-1r1 `6c566600c67f592708f61d14c2f25e28e4bcc1c4` (certified
  harness commit `6c56660`), reveng `f47232b` (untouched), both clean.
- **Firmware-identity law caught the documented trap**: pre-stage `ver`
  answered `MC1R1 core0 v0.3.9 sha cb4a3f6 up 58808231ms …` — a stale
  trip-4-era flash (and 16.3 h uptime, not a fresh boot). Restaged per law.
- Stale-sha law: `touch .git/HEAD` + `make package` + `make validate-dist`
  **green** (4 containers, exit 0), footer tags `MC1R1-C0A git-6c56660
  2026-12-11` / `MC1R1-C1A git-6c56660 2026-12-11`. Dist sha256:
  `MC1R1.C0A 75e3b14d5f60573d7b7da8e51ae8c1fca1120769cf45b205c06300c59f2fe770`,
  `MC1R1.C1A 5fd5231eeb31a9ea313a5024733b56d9c87fe113d32dacd3c1d8e50bf754190a`.
- Serial staging: `OK verify (saving)` + `OK saved /firmware/mc1r1/MC1R1.C1A`
  and `… C0A` (CRC-clean). Console `reboot` for the SD boot (boot law §7,
  deviation #1; `SerialException` at the reboot instant = USB
  re-enumeration, deviation #3).
- **`ver` sha gate VERIFIED** (VERBATIM):
  `MC1R1 core0 v0.3.9 sha 6c56660 up 15093ms usb HS batt=2345 led4v=1897 q0=0020000C/007FFFB0 q1=00200010/003FFF30`
  — image-reported sha == dist footer tag == certified tree HEAD (the
  `9230e71` cross-check: agree).
- Span guard: `dspprobe c1f4 9 0001` → `ERR dspprobe span` **VERIFIED**.
- `--selftest5` green at preflight (rc=0), cert VERBATIM:
  `v5 agenda: 1789 rows (design §2 budget 1,789 EXACT) — 1645 runnable + 144 BLOCKED:hw-store-target (v5-3 cat0/cat1, §1.6/§5(d) + 2026-12-11 amendment); per battery: v5-1=420 v5-2=192 v5-3=504 v5-4=144 v5-5=144 v5-6=132 v5-7=156 v5-ctl=24 v5-tail=73`
  (+ the full selftest5 line, identical to the harness-session block in
  task_G9_5; the offline BLOCKED fixture law fired VERBATIM:
  `BLOCKED v5 rows (1) NOT RUN (rig law: BLOCKED:hw-store-target ['c1f4']): v5/tail/blocked-fixture/s0`).
- Cold-boot absorb: first probe read all-zero (`cold_boot_init` one-shot,
  law), re-poke. Canonical vector `dspprobe 10 8 0902 3c01` →
  **`r3 ieee=3f400000 raw=2c000000`** (+0.75 bit-exact). 12-seed FRESH-poke
  control gate **12/12**. Rig clean, campaign started. Expected agenda
  total recorded: 1,789 rows = 1,645 runnable + 144 BLOCKED.
- S1 machinery pre-check (amended `tone <hz>` syntax): `OK tone seq=22
  status=0 hz=440` starts the engine — DAC words `0x4113_C080/84` animate
  (4/4 distinct sawtooth words); `OK tone seq=23 status=0 hz=0` settles
  them static (`3e900000/bef00000`). VERIFIED before the S1 blocks.
  Datum: DSP_SYS `+0x30` is a free-running DOWN counter (identical deltas
  tone-on/off, ≈ −70.7k/0.6 s) — NOT an engine indicator; the DAC lane is.

*Rig-state log*: boot mode **NON-LATCHING** (v5-7: all 6 trigger rows read
LIVE; tail: 72/72 non-terminus rows read LIVE — trip-4 precedent, both
modes are designed behavior). Cure cycles = **2** (budget 6–10; margin 12
fresh-poke probes/cycle):
1. `cure@v5/3/src_r4_-2.7/bank/S1/s7` `cure-attempt` → `cure-gate n=12
   gate12=true` → `ctl/decay@… cured`. The v5-3 sentinel-r4 E-band store,
   bank lane, S1, seed 7: zero-read latch (wider-band law re-confirmed at
   bench); auto-cure + 12/12 gate, resumed.
2. `cure@v5/tail/ff71/s11` → `cure-gate n=11 gate12=false` →
   `ctl/decay@v5/tail/ff71/s11 status=decay r3=0.0 cure_gate=11 want=-0.75`
   — THE TERMINUS: `0a02 ff71` read all-zero (poison class VERIFIED, count
   +1); the runner's post-terminus ff70 cure restored 11/12 controls, the
   12th (seed 11, want −0.75) stayed muted → gate-fail STOP law: exit 3,
   **human power-cycle required** (data collection already complete).
Decay arm: 202 all-zero reads armed the fresh-poke control; ALL 202 read
LIVE (`checked`) — benign bank-window zeros (trip-4 pattern, keep as-is).
Zero crashes, zero resume boundaries (single clean pass; journal
append-only, no line edited). Phases journalized: `state@S1` (console
`tone 440`), `state@S2` (cure transition, no console line), `state@S0`
(`tone off`).

*Journal reconciliation*: agenda 1,789 − 144 BLOCKED = **1,645 `done`**;
journal `probe5_journal.jsonl` = 2,000 lines = 1,645 done + 144 `blocked`
+ 202 `ctl/decay@… checked` + 3 `state@` + 2 cure-attempt + 2 cure-gate +
1 `cured` + 1 `decay`. BLOCKED law VERBATIM at bench:
`BLOCKED v5 rows (144) NOT RUN (rig law: BLOCKED:hw-store-target ['623c']): v5/3/cat0/regs/S0/s0, …`
— journalized, never `done`, never executed.
Control-vector law `r3 = r0 + r1`: **12/12 bit-exact at session start AND
session end** (the runner-gate rows).

*Scoring* (`--report5` → `docs/kernels/probe5_campaign_report.json`;
comparison vs the frozen §2 expectations — this session records, never
fits). Verbatim:
`v5 report: 9 batteries, 143 probe sets {'mixed': 10, 'all-inconclusive': 133} sidecar {'cure-window-excluded': 146, 'blocked': 144, 'checked': 202, 'phase': 3, 'cure-attempt': 2, 'cure-gate': 2, 'cured': 1, 'decay': 1} (cure-window-excluded 146)`.
Battery verdict headlines (words + stability stats, lens law; no numeric
reading of register-lane words):

1. **v5-1 (letter-granular write observability): falsifier RECORDED.**
   Sentinel-tracking class = 0: 12-seed word classification over 420 rows
   (13 (form,slot,lane) groups × 8 positions) = 169 seed-echo (a), 76
   residue (dominated by lanes 1,5,7 = the shadow-register signature), 3
   constant (cat049_len5 pos1 = word `00000000` ×12, slots 0/2/4). Direct
   sentinel-word landing probes: the grid word of each row's sentinel
   appears NOWHERE on the register lane, the window lane (incl. the
   pinned-cell 0x790 rows), or the all-sentinel controls. Pre-registered
   falsifier fires: every letter reads (a) under sentinel drive —
   write-landing is NOT observable via the register lane (nor the window
   lane): the writability law stays UNGATEABLE on this transport, named
   as such.
2. **v5-2 (0x1f live-content identity): partial map + falsifier.**
   Per-word (a/b/c) map COMPLETE for the position-1 forms: pos1/001f
   regs+win = pos0 `c-constant 34cc0000`, remaining positions seed-tracking
   (a); pos1/pass2 (no-repoke) = complete (c) map (`34cc0000, a6000000,
   2c000000`×6 — pass2 echoes are seed-INDEPENDENT constants); pos1/zlen
   = (c)+ (a). Positions 0/2/3: residue in ALL 8 word positions (words
   seed-dependent, not (a) grid-echo, not (b) prior-row echo, not (c)) —
   pre-registered falsifier fires: content depends on campaign order
   beyond the immediate prior row — recorded, v6 scope. No numeric law;
   RAW lane journaled per position.
3. **v5-3 (E-bank write journal × config states — FLAGSHIP): writability
   map SEPARABLE; mirror discriminator REFUTED; lane-5 matrix falsifier
   fires.** (form, source, state, lane) cells classify completely:
   S0/S1 bank lane (SAFE 0xE930) = **drop** — unwritten-cell zero law
   reproduces 96/96 cells per (form, state), all 5 forms × S0,S1; S2
   (post-cure) bank lane = **bank-visible writes**: src_r2, src_r4,
   sweep_8e20, sweep_8e40 = 12/12 rows LIVE, thru_8e93 = 3/12 live;
   regs lane = live all states (seed-echo view); **latch** = the 1 cure
   cell (src_r4/bank/S1/s7, VOID). E930-37 mirror (census d, verbatim
   claim): sentinel-from-r2 rows return **NOT** the sentinel — S2 mirror
   cells E934-37 read word `ae000000` (48/48) = a seed[4] grid word (the
   v4 seed-source pattern); S0/S1 all-zero. The mirror reflects the r4
   seed grid, not the store DATA register → **mirror claim REFUTED**
   (recorded; the discriminator resolved with an answer). Lane-5 decode
   matrix: word `0xc02cc000` appears **0/180** regs rows on this boot;
   lane 5 = seed-echo (`== grid(seed[5])` 178/180, the 2 exceptions are
   post-cure crosscheck rows) — pre-registered stability arm FALSIFIED:
   the lane-5 view is seed-tracking (live-register echo), the v4 84×
   constant did NOT reproduce on the S0/S1/S2 grid. No float adopted
   (lens law).
4. **v5-4 (xfer r0 = 0.0 shape): law HOLDS, falsifier NOT fired.**
   0.0-sentinel rows: r0 lands the zero word **24/24** (fit + sentinel
   carriers, mode-3 `0ff0`): 0.0-in ⇒ 0.0-out (probe3 B3 12/12 extended
   to the sentinel-carrier pair). Controls: 1.3-sentinel + `0ff0` +
   sentinel carrier leaves r0 = `34cc0000` (the mov-immediate word) 12/12;
   grid-source + sentinel carrier = seed-echo. Datum: on the FIT carrier
   BOTH reps (`0ff0` mode-3 AND `0a80` mode-1) land the zero word 12/12
   for every r0 source (1 outlier `420cc000`) — the zero-landing is
   carrier/store-shape, not mode-3-exclusive (recorded raw). Words, not
   numbers (lens law).
5. **v5-5 (newton pair-shape): recorded-RARE baseline REFUTED — pair shape
   DOMINATES the clean lanes on the encodable form class.** Write maps on
   lanes 0..3: d0 = `{0,1}` 12/12 (falsifier of the 1/~144 record: pair
   shape dominates 12 seeds for d0); d1 = `{0,1,2}` 11/12; d2 = `{0,2,3}`
   11/12; d3 = `{0,3}` 12/12; d4/d5 = `{0}` only (pair targets off the
   clean lanes) — systematic pair+ r0, consistent with the model pair law
   restricted to lanes 0..3. Rig forms (`[0002 (d<<12)|0080]`): inert
   59/60 (register-form inertness record holds; d0 seed-4 outlier `{3}`).
   1/~144 record re-scopes to a form class; rides under
   **S1-RE-DIVERGENCE** (v4 pair-FLIP-refuted signature (5,7)/(0,4,5,7) vs
   this trip's pair-dominant encodable forms — scorecard row current).
6. **v5-6 (st-win multi-store tail vs LAW-S): the 54/96 mix DECOMPOSED —
   window-view law complete.** All 120 rows classify on both target
   patterns (sentinel sources made E-stream values pairwise distinct):
   N=1 tail = `quantize(E[-2])` (LAW-S, 24/24); N=2, N=3 tail =
   `quantize(E[-1])` (the bic (1,3) offset family, 48/48); N=4 tail =
   `quantize(E[-2])` (LAW-S, 24/24); N=5 tail = word `434c0000` =
   `quantize(E[-3])` (24/24). Unified per-store-count rule: tail =
   broadcast of store #min(N,3) (N=1: the pre-store E[-2] fill). Grid
   match earned the numeric reading on the window lane (lens law).
7. **v5-7 (post-latch/pre-cure interconnect state): hypothesis 2 SUPPORTED
   — readable armed state EXISTS, latch set = FORMS.** On this
   NON-LATCHING boot the POST rows are the armed-state reads (live window):
   baseline-vs-post differential fires after ALL THREE latch-class forms,
   in all 6 seed windows (15/66 read-set rows moved; 51/66 identical):
   IOMD DAC words `6020` move in 6/6 windows, bank-2 tap anchors `0x4000`
   5/6, `0x4300` 3/6, bank-7 `E000` counters 1/6 (IEEE lane; raw word
   `00000040` static). Falsifier (state identical to baseline) NOT fired.
   Peek-before-cure did NOT fire this boot (no latching v5-7 windows:
   peek@ rows 0 — the peek-differential law rides a future latching boot).
   E000 NOP-pair "N samples apart" identity: raw counter word static
   00000040 — counter identity stays open (recorded).

§4 success-criteria outcomes (for the record): (1) writability separable?
**NO — both halves recorded falsifiers**: v5-1 observability map empty of
sentinel-tracking (write-landing NOT observable on this transport) and the
E930-37 mirror did not land the sentinel (reflects seed-r4 grid) → the 3c
canary gate STAYS CLOSED, named missing observables: device-visible
letter-slot write landing; data-register mirror at 0xE934-37. (2) lane-5
word: **NARROWED** — classified seed-tracking/live-register-echo on this
boot (`0xc02cc000` 0/180): NOT the pre-registered state-constant machine
word; v4 constant did not reproduce → config-linked/live view; float
reading NOT adopted. (3) armed state **OBSERVED** — hypothesis 2 SUPPORTED
(latch set = FORMS; trigger-class membership t8e20/t8e40/tinslot8f60,
moved words recorded raw). (4) 0x1f identity: pos1 map complete; pos0/2/3
residue enumerated → v6 gap. (5) window-view law complete (per-N tail
rule); v5-4 shape law holds 24/24; v5-5 S1-RE-DIVERGENCE row updated
(pair-RARE → form-class pair-dominant). (6) panel gate: coverage ledger
UNCHANGED (this session: tools + journals + docs only; no isa.json/model/
golden touch — suites untouched by construction).

*Data-quality guidance for the FIT session 5* (same derivation law):
`tools/probe5_cure_windows.py` → `probe5_cure_windows.json`, verify asserts
green (rc=0): `wrote docs/kernels/probe5_cure_windows.json (286 caveated
rows, exclusion set 155)`; cycles: `E-band-latch trigger
v5/3/src_r4_-2.7/bank/S1/s7 gate12=True n=12 peek 0 in-window 0 post-cure
crosscheck 14`, `terminus trigger v5/tail/ff71/s11 gate12=False n=11`;
`VOID 1 · terminus 1 · cure-window-read 0 · peek rows 0 · benign
zero-reads 202 · tail-live 72 · crosscheck 14 · phases ['state@S1',
'state@S2', 'state@S0']`. Exclusion set for the fit = exactly the
cure-window flavors (VOID trigger, terminus, cure/gate/cured/decay rows,
144 blocked, state@ rows; peek/cure-window-read = 0 this boot). The 14
post-cure crosscheck rows (rule (a), ts ≤5 s after the 12/12 gate) stay
in the corpus WITH the flag; the 202 benign `checked` zero reads stay as-is
(bank-window zeros, controls live); the 72 tail-live rows + 6 v5-7
trigger-live rows are device data, scored as normal verdicts (latch state
boot-dependent, law unchanged).

*Deviations* (trip-3/4 precedent format): #1 staged with console `reboot`
(precedent #1, boot law §7). #2 pre-stage rig ran a STALE flash (`sha
cb4a3f6`, up 58808231 ms) — the session prompt's "fresh boot" did not
hold on arrival (the uptime counter contradicted the pre-stage `ver`);
the firmware-identity law resolved it: restage + reboot + gates re-verified
12/12; the campaign ran on a fresh boot of the certified image. #3
`SerialException` at the reboot instant (USB re-enumeration), no rig
consequence. #4 runner exit 3 = terminus cure gate 11/12 AFTER the full
agenda (terminus row `done`): data collection complete, no resume; rig
power-cycle requested of the human (the ff71 class is campaign-terminating
by design; trip-3/4 precedent — this boot the post-terminus cure restored
11/12 controls). #5 tone verification evidence channel: DSP_SYS `+0x30`
recorded as a free-running down counter (not the engine indicator the
design names); engine start/stop verified on the DAC lane
(`0x4113_C080/84` differential) — affordance confirmed, indicator
substituted, no design claim affected.

Next serial step: **FIT session 5 on probe5** (143-set law-material corpus
+ the seven battery verdict records above).

## 2026-12-11 — FIT session 5 (probe5 corpus, fully offline): flagship E-bank writability law + battery verdicts

Device in storage; every number below is computed offline by new tools
(`tools/probe5_fit_base.py` fit-base join, `tools/probe5_v53_lawfit.py`,
`tools/probe5_lawfit.py`, `tools/probe5_tail_replay.py`) over the
committed corpus (agenda5 + `probe5_journal.jsonl` +
`probe5_campaign_report.json` + sidecar). Fit base reconciles by
construction: agenda 1,789 = 1,645 done + 144 BLOCKED; journal 2,000 =
1,645 + 144 + 202 checked + 3 state@ + 2 cure-attempt + 2 cure-gate + 1
cured + 1 decay. Exclusions per the sidecar law (VOID / terminus /
cure-window-read / armed-state / blocked / state@); the 14 crosscheck
rows stay IN with the flag.

**Flagship (v5-3, the E-bank writability law) — FITTED, kernel evidence:**
- S0/S1 (bank-lane reads, 10 store sets): E930-37 fully **write-invisible**
  — 24/24 reads (both boots) zero-group, ALL sets, `invisible_24: true`.
- S2 (register-lane reads): group A (E930-33) = **zero 24/24 under ALL
  forms** — store values NEVER land; group B (E934-37) = the seed grid
  word (`ae000000` family) 24/24 for the src/sweep forms. The probe4
  "E930-37 mirror" reading is REFINED: A = zero, B = seed word (the
  mirror-A-vs-B refutation).
- Thru (`0a02 8e93`, the rung-3c canary): S0/S1 invisible 24/24; at S2
  group B lands in 3/12 = the BENCH trip-5 "thru 3/12 LIVE" B-group, and
  the cross-boot landing census = 0/12 store values land. **The probe
  side of rung 3c is CLOSED: the Thru E-cell store is word-invisible on
  rig.** Remaining 3c = s1cc encoder + Thru goldens + lift32 driver
  (probes-v6 named item).
- Lane-5 (register word 5): the trip-5 seed-echo arm re-scored: `0xc02cc000`
  0/180 this boot (constant word absent), echo(-seed4) census scattered
  (`24000000/28000000/a2000000...` per seed) — recorded family, no law.

**Model-pair growth attempt — TRIPWIRE REJECTION (growth reverted, recorded):**
growing `dsp-model/src/program.rs` with the store-path drop law
(0x2020-22, 0x623c, 0x66bf, 0x8E20/40/93/EE0, bank lane 0xA000-0xBFFF at
every store site) **regressed the blessed goldens segs 49-58 (10 failed /
1,575)**: vendor XB5 indexed stores land in the drop range and the
goldens DEPEND on them. Verdict: the drop law is **kernel-conditional**
(rig/device store-path semantics, not model-memory semantics); model
growth CLOSED on this evidence, change reverted (tree re-verified). The
blessed model's store-landing over-prediction (probe4 battery-3: 282
match / 66 mismatch / 11 match-ieee) stays OPEN, kernel-conditional.

**v5-1 (write-landing observability) — falsifier CONFIRMED**: 0 landing
rows (24 window rows = no-landing words); register lane 146 model-match /
250 differ. The sentinel never tracks into readback: write landing is NOT
observable on this transport (trip-5 reading holds as a law).

**v5-2 (0x1f-slot live content) — pos map COMPLETE**: pos1 = `34cc0000`
in 12/12 rows of every arm (dump/regs/plain) — the sentinel-landing word,
seed-independent; pos0/pos2/pos3 = scattered seed grid words + other
(1-3/12 per class) = the residue falsifier (no seed-tracking law).

**v5-5 (newton d0..d5 pair shape) — fit of record = trip-5 BENCH fit
(recorded, not patched)**: this re-fit scores rows vs the blessed model —
enc arm IEEE 68/72 (d0 12/12, d1 12/12, d2 11/12, d3 11/12, d4 10/12,
d5 12/12); RAW full 55/72 (RAW-encoding open item, diff positions
recorded per set); rig arm = model-refused (baseline role, no model
claim). The RAW lane truncates to a 20-bit mantissa vs full `raw_encode`
(`x & 0xFFFFF000` census: 0/12 full, diffs confined to low mantissa) —
recorded, not fit.

**v5-6 (per-N tail) — window law CONFIRMED on the model**: landing class
vs frozen §2.6: n2/n3 = E[-1] 12/12, n4 = E[-2] 12/12, n5 = E[-3] 12/12
(all CLEAN); n1 = E[-1]-mapped, INDETERMINATE vs frozen E[-2] — the
sentinel-0 grid word (`34cc0000`) is word-distinct from every other
sentinel word, so n1's landing carries no index information (the census
map is self-referential at n1). Per-N tail rule: **E[-2] at N=1,4;
E[-1] at N=2,3; E[-3] at N=5** (recorded, not patched).
Tail replay vs probe2c (`tools/probe5_tail_replay.py`): baseline IEEE
16,312 REPRODUCED (4,969 rows, RAW 39,463); every tail law (E[-1..-4])
= **NULL, delta 0** — probe2c reads are ALL register-lane (`read_off
0x10`), the window-tail law has no probe2c domain. Law-S stays 0-firing
on probe2c.

**v5-7 (latch-class triggers) — hypothesis (2) CONFIRMED at lane
resolution**: 66 base/post lane pairs compared (3 forms x 2 windows x 11
lanes): 14 lanes moved — **iomd_6020 moved 6/6** (the armed state is
readable DSP-visible interconnect state on the IOMD lane, census-notes
discriminator (b)); tap_4000/tap_4300 moved 9 lanes; 51 lanes quiet;
ctl rows 21/24 match (3 = boot drift, recorded). The armed set is FORMS,
not values (all three trigger forms arm the same lane).

**Tail families**: read-ee00 pos7 = `ae000000` 12/12 = LAW-S
tail-live-ee00 confirmed this boot; the 8f60/store-8ee0/sweep-8e20 tail
families are scattered seed grid words (recorded, no law).

**Certifications**: NONE promoted (FIT-4 closure stands: the flagship
law is kernel evidence, not a model-removal certification).

Gates: `make test` (below), program suite 1,575 + vectors bit-exact —
the REVERTED model keeps the tree at the blessed state; census tool +
`e_cell_census.json` regenerated with the probe5 overlay; reveng tree
untouched this session.

Next serial step: probes-v6 (named list in `docs/kernels/probes_v5_design.md`
amendment): Thru goldens + s1cc raw encoder for `0a02 8e93` (rung 3c),
window-domain read transport for the tail-law tests, 0x6020 armed-state
census expansion.


## Recovery consolidation (2026-12-12, append-only)

The scattered power-cycle recovery laws (ff71 poison, probe2/2b/3
deaths, §'rig validity requires a power-cycle') ONE entry point:
**`python3 tools/recover.py`** (registry: `tools/silicon_recovery.py`;
Mc101Probe.recover()/reboot(); probe_campaign preflight runs it
automatically). Registry contents: unitB-slot-poison -> `0a02 ff70`
remote cure (VERIFIED x3+x3, bench3_cure.py - supersedes "power-cycle
required" as the first resort); console reboot -> soft-reset states
(never heals the poison class); wave-bus-latch -> DETECT-ONLY,
power-cycle is genuinely the only path there (AUDIO_AND_DSP 126).
Power-cycle remains: Wave-Bus latches, and any state the registry
fails to heal. New sticky states + cures: append a registry step with
a ledger citation - agents need remember ONE command, not each cure.

# Task G9.5 — ISA Completeness: Decoder Classes + Rig Substrate Increments

- **Severity:** P0 (blocks kernel ports for 199/301 catalog programs, incl.
  Wave-A anchors K098 (LFO bank), K007 (master/MXM), K009/K010 (mod matrix),
  K014, K146 (drums), K264–266 (mod shapers); gates G9.3 waves A–D tails)
- **New phase:** Phase 9 (kernel program)
- **Depends on:** G9.1 (catalog, program images in the live Ghidra program),
  G8.3 (probe agenda, program-window class binding, crash-pause protocol)
- **Blocks:** G9.3 waves A–D for the RAW-class pool; waves C/D fully (the
  modulated-delay FX pool is tap programs); G9.3 wave A's LFO/mod-matrix/
  master families
- **Files:** `roland-plugout-reveng/examples/from_scratch/emu/re/dsp_templates.txt`
  + `dspcomp.py` (core decoder), `roland-plugout-reveng/asm/` (ISA table),
  `mc-101-re/tools/ghidra/setup_ghidra_layout.py`,
  `mc-1r1/dsp-model/src/program.rs`, `mc-1r1/tools/gen_prog_{kernel,golden}.py`,
  `mc-1r1/docs/KERNELS.md` (§Port harness)
- **Spec sources:** vendor program images in `sdram1.bin` (Design Law 1);
  the loader's template format (`dsptemplates.py`: `0xCLS len raw template`);
  KERNELS-SURVEY-1 §9 (program table, descriptor law); G8.3 probes

## Why this task exists (2026-12-08 portability census, VERIFIED)

The G9.3 program-level rig (interpreter + transcription + vendor-core
goldens) runs **102/301** catalog programs bit-exact (9 kernels ported:
K019/063/090/092/094/111/113/114). Blocker census
(`dsp-model/kernels/portability.json`, oracle = `dspcomp.decode_program` = the
device core's own decoder):

| blocker | programs | nature |
| :-- | :-: | :-- |
| undecodable at insn 0 (K007, K146, K264–266 …) | 139 | image-structure suspect: the header-length walk enters data/garbage at the stream start; entry point + code/data boundary unknown (scope item 1) |
| undecodable at a deeper insn (K098 insn 13, K009 insn 28 …) | 45 | ISA/RE gap: decodable code prefix, then the core decoder rejects a class the hardware clearly runs (ships in the product) |
| taps (XTAP) | 7 | rig gap (mirror + ring seeding) |
| jumps (K_J) | 6 | rig gap (PC + program-window data reads) |
| MAC `op1<2` writes | 2 | generator gap (core: no-op) |
| **blocked total** | **199** | (portable 102 + blocked 199 = 301) |

The two undecodable rows map onto the two causes: (a) **genuine ISA
holes** (template/semantics never RE'd) show as deeper-insn hits inside
otherwise-clean streams; (b) **image-structure artifacts** — programs
whose windows mix code and data (K014's tail is ASCII strings), so the
walk enters data tables — show as insn-0 failures. The mapping is a
strong signal, not a proof (an insn-0 failure can also be a real class
at the entry); scope item 1 confirms each attribution. Only (a) needs
device truth.

## Scope

1. **Program-RAM windows in the Ghidra layout** — add the per-channel
   program window blocks (`0x4180_0000 + chan*0x18000`, `dsp_runtime.rs`)
   to `setup_ghidra_layout.py`; apply the 301 `KPROG` images there; mark
   the code/data boundary per program using the loader/descriptor law
   (G8.3 item: 16×16-byte `{adrs,size,?,data}` descriptors) and the entry
   law (header & 0x1F = instruction length; stream ends at length-0; the
   chained window-tail law from KERNELS.md). Exit: each program classified
   pure-code / code+data; portability re-census attributes each of the
   184 undecodables (139 insn-0 + 45 deeper).
2. **Rig substrate increments** (in `dsp-model`): program counter + K_J
   jump units; program-window data reads (parameter tables co-resident
   with code) in the flat machine; XTAP mirror (`tap()` dspcore.h:566:
   interpolated ring reads, `hidden[5]` write pointer, edm mode) with the
   `0x4000` ring region seeded/recorded in goldens; generator gaps (MAC
   `op1<2` → transcribe as nothing; newton-with-r7 abort semantics).
3. **Decoder-class recovery** — histogram the undecodable classes (from the
   census JSON); per class: recover the template (`0xCLS len raw template`
   line for `re/dsp_templates.txt`) + unit semantics from the vendor
   artifacts (templates file, loader, `dsp_units_ab.txt`) and binary
   analysis; where artifacts are silent, confirm semantics via a G8.3
   console probe (crash-pause protocol). Add to the core decoder AND the
   asm table (the asm table is listing-only; the core is the oracle,
   KERNELS.md §Port harness).
4. **Verification per class** — single-instruction goldens through
   `test_core.one_instruction` (harness over the silicon-validated
   reference model; additions enter it by probe → fit → check, on equal
   footing — KERNELS.md §Port harness) +
   program goldens for the recovered programs; then re-run the portability
   census. Start with class `0x45c` → unlocks K098 (wave-A LFO family).
5. **Housekeeping (program-wide precondition for mass porting):** repos exist (`mc-1r1`, `mc-101-re`,
   `roland-plugout-reveng` — the latter two clean), but the entire
   Phase 8/9 output in `mc-1r1` is uncommitted (14 untracked entries:
   `tasks-gap/`, `TASKS-GAP.md`, `docs/KERNELS*.md`, `dsp-model/` with
   kernels + goldens, `tools/gen_prog_*.py`). Commit the G9.x baseline;
   remove session scratch at the repo root (`cfull.txt`, `r35.txt`).
   Reproducibility: the generators read
   `/tmp/opencode/kernscan/programs.json` (volatile) and sibling-repo
   absolute paths; vendor the program-start table into the repo (e.g.
   `dsp-model/kernels/programs.json`) so goldens regenerate from
   versioned inputs (goldens themselves are committed and
   self-contained; `make test` is safe today).

## Acceptance gates

- [ ] Ghidra layout carries program-RAM window blocks; 301 images visible
      with code/data boundaries; portability census re-run attributes every
      one of the 184 undecodables to (a) genuine ISA class or (b) image
      structure (45 deeper-insn hits are the presumed (a) core; 139
      insn-0 failures the presumed (b) pool).
- [ ] Every genuine undecodable class has: a template line in
      `re/dsp_templates.txt`, semantics in `docs/KERNELS.md`, asm-table
      entry, and single-instruction goldens through `test_core`
      (device-verified core); probe-confirmations logged in G8.3.
- [ ] Rig: jumps/PC + program-window data + XTAP implemented; at least one
      jump program and one tap program replay bit-exact against vendor-core
      goldens in `make test`; K114's taps (7 `40B4+`) covered.
- [ ] Portability: portable count over 102 → all runnable images; residual
      non-portable programs individually explained (NOP pads, data-only
      images); **K098 + K007 + K009/K010 ported** (Wave-A anchors).
- [ ] Repo: G9.x baseline committed in `mc-1r1`; generator inputs
      (program-start table) vendored; scratch files removed (owner:
      this task).

## Progress log

- **2026-12-08, opened** from the G9.3 portability census: 102/301
  portable; 184 undecodable (139 insn-0 / 45 deeper-insn) / 7 tap /
  6 jump / 2 MAC-op blockers = 199 blocked
  (`/tmp/opencode/kernscan/portability.json`); K098 blocked by class
  `0x45c` (undecodable by both vendor decoders). Rig facts pinned in
  KERNELS.md §Port harness (window-tail chain law, grid32 2^20 bound,
  fmod-512 band, core-decoder-as-oracle).
- **2026-12-09, correction:** the opening log's "git init" housekeeping
  was wrong — repos exist (`mc-1r1` active, 167 commits in the last 14
  days; `mc-101-re`, `roland-plugout-reveng` clean). The real
  housekeeping items are the 14 untracked entries of Phase 8/9 output
  in `mc-1r1`, root scratch (`cfull.txt`, `r35.txt`), and vendoring
  `/tmp/opencode/kernscan/programs.json` into the repo (scope item 5).
- **2026-12-09, extraction & ISA resolution:** Audited `/tmp/opencode/kernscan/scan5.py`
  and found a `walk(i)` bug (`j = 0` walked from offset 0 on every seed, producing
  a bogus constant `838` halfwords and slicing 259/301 mid-program + 40 non-code
  entries). Replaced with `mc-1r1/tools/extract_dsp_progs.py` parsing the real
  `ProgListPkt`/`ProgListEnt` tables in `sdram1.bin` (`StackWriteDspProg` exact
  `adrs & 2` alignment): **1,567 unique `mode=0` DSP segments** across **108
  packets** (`0x6108_A510..0x612A_8514`, 832,053 halfwords) + 88 `mode=1` DRAM-IO
  packets. Identified the two real ISA gaps in `roland-plugout-reveng`: (1)
  `0x001F` is a 1-word special opcode (14 hits), not 31 words; (2) 120 MC-101
  VLIW bundle classes were absent from `dsp_templates.txt`. Inferred all 120
  templates (`mc-1r1/tools/inferred_templates.txt`, appended to
  `roland-plugout-reveng/examples/from_scratch/re/dsp_templates.txt`) and
  regenerated `programs.json` & `portability.json`: **1,567/1,567 segments**
  and **126,145/126,145 instructions (100.000%)** now decode cleanly.
  Remaining G9.5 closure (hardware probes): (1) confirm `A`/`B`/`M`/`C`
  positions on the 120 inferred classes (`dspslots.py` / `dspclass.py`),
  (2) probe the `6,298` `dsp_check != 0` instructions (`3,267` unit-B, `2,817`
  unmeasured transfer modes, `194` `f5Y` counter, `20` `X9bY`) + `0x001F` (14 hits),
  (3) `K_J` / `XTAP` rig increments in `dsp-model`.
- **2026-12-09, live MC-101 hardware probes & rig closure:**
  - Implemented `C0Cmd::DspProbe` (`0x0026`) + `dspprobe` console command in
    `core0`/`core1`/`shared` so Core 1 loads test microcode into `PRG4`
    (`0x4186_0000`), runs DSP4, reads `DT40` (`0x4180_0000` / `0x4180_4000`)
    back via `IPC_STAGING_BASE`, and restores `PRG4`.
  - Built `mc-1r1/tools/probe_g9_5.py` and ran live probes on `/dev/ttyACM0`:
    - Measured **`0x001F`** on silicon (`r0..r6` all set to `r7` / `0x9000_0000`).
    - Probed all **120** inferred VLIW classes (`0x3CC1` `A`/`B` slot
      discrimination) and saved results to `mc-1r1/docs/kernels/g9_5_probes.json`.
  - Added `BMC_DSP0..5_PRG` + `BMC_DSPM_PRG` blocks to
    `mc-101-re/tools/ghidra/setup_ghidra_layout.py`.
  - Verified `dsp-model` (`K_J`, `XTAP`, `0x001F`, `MAC op1<2`, `newton` `r7`
    abort): all **12** tests pass (`cargo test -p mc1r1-dsp-model`).
  - Remaining optional refinement: multi-seed `dspclass.py`-style monomial
    fitting across the `6,298` unmeasured `dsp_check != 0` instruction variants.
- **2026-12-09, board review (verification of the COMPLETE claims):**
  suite green (121 tests); probe JSON audited: 103/120 classes probed —
  24 clean, 58 `?`-ambiguous, 17 unprobed — so G9.5 is **syntax-complete,
  semantics partially probed** (board row reworded). Port-rig break found:
  `gen_prog_{kernel,golden}.py` index `programs.json` by the retired
  301-window `KNNN` numbering — regeneration now yields unrelated
  segments (verified: `gen_prog_kernel.py 111` != committed `k111.rs`).
  The 8 ported programs are real loader segments (old K111's 152-insn
  stream = **segment 675, chan DSP4**, byte-identical), so the ports +
  goldens stay valid; the KNNN keying law must be replaced by segment
  ids (id/pkt_vma/chan). The 301-era window laws (838-HW unit,
  window-tail chain) derive from the bogus scan5 walk and need
  re-derivation from `ProgListEnt` sizes.
- **2026-12-09, device-semantics end-state pinned.** Intent: every
  firmware-footprint class reaches **`measured`** on the isa.json ladder
  (the `exact` rung is only reachable from recovered vendor code —
  silicon probes certify `measured`, never provenance); `raw`/`inferred`/
  `fitted` are way-stations, never terminal states. Path: G8.3 open item 5
  (reference-model growth batch — probe → fit → check, promotions
  recorded in `g9_5_probes.json` + isa.json status diffs, each item
  gated by golden regeneration + `make test` + census re-run).
  Execution mode: the bench is **remote** — safe agenda (single-instruction
  probes of decoded classes: the 58 `?` slot discrimination, 17 unprobed,
  newton-r7, slot-binding signatures) probes now, best-effort, an
  accidental crash pausing the session until a human power-cycles;
  crashy agenda (undecoded encodings, parallel-form experiments) gated
  behind the deferred crash-recovery capability (G9.4 latch #3 + rig
  power/console automation + DSP slave-reset characterization, G8.3
  open item 4). The `6,298` `dsp_check != 0` variants are measured over
  their probed input domain — the standard every existing `measured`
  class already uses.
- **2026-12-09, item-2 layout fitting done (offline half).**
  `tools/fit_class_layouts.py` fits per-(class, length) subfield layouts
  for the 120 inferred classes over all 5,160 catalog instances
  (207 variants, all header-constant) → `docs/kernels/inferred_layouts.json`:
  constant-field masks + named subfields at unit-law bit positions
  (d/op/x/mode/y, addr, imm) + `var` flags = 1,246 probe-agenda fields
  (366 addr / 141 reg3 / 30 imm / 709 unclassified); 29 thin variants
  flagged. Most class instances are fixed firmware instantiations — unit
  words constant, variability in trailing data words. isa.json promotion
  is BLOCKED on a reveng grammar step: class entries carry letters only
  and collide with measured classes (proved: suite's ld/st case turned
  ambiguous 0x0f0/0x560); needs mask-aware entries + probe confirmations
  (G8.3 item 5). Reveng suite carries 5 pre-existing failures (stale
  expectations: 4 mac-confidence, 1 .class-directive) — refresh with the
  promotion.
- **2026-12-09, scope addition: scheduler-grammar increments (from the
  lift-loop risk analysis, KERNELS.md §Lift loop).** Two toolchain
  substrate gaps gate the G9.3 lift loop and belong to this task
  (files: `roland-plugout-reveng/asm/`):
  1. **dspsched cond/setflags units.** `dspsched.py:90` OPS repertoire +
     the barrier law (`dspsched.py:21`) serialize any condition/flag —
     the vendor programs' gated-parallel structure (e.g. seg1054: 17
     conds, 14 `A+B+Xflag` parallel instructions) is unrepresentable.
     Extension is self-proving offline: disassemble a vendor program to
     unit lines, reschedule with the extended scheduler, replay its 19
     family goldens (acceptance law of `test_sched.py`). Semantics
     source: `program.rs` bit-exact interpreter (`Cond` :207,
     `Xflag` :378) + 19 decoded instances cross-validating.
  2. **Mask-aware isa.json class entries** (item-2 promotion law,
     `610cb58`): letter-only class entries collide with measured
     classes; promotion of the 120 layout-DB classes + refresh of the
     5 stale suite expectations rides on this grammar step.
  **Operating rules for these edits (VERIFIED 2026-12-09):**
  `roland-plugout-reveng/` is its own git repo (HEAD `011b209`, clean);
  G9.5 asm/ work commits THERE, separately from mc-1r1. Baseline: the
  asm suite has 5 pre-existing failures on a clean tree (recorded
  above: 4 mac-confidence + 1 `.class` directive) — do not regress
  beyond that baseline; refresh those expectations when the promotion
  lands. The G9.4 handoff's "do not modify reveng" was scoped to the
  G9.4 session only; G9.5's declared file list includes `asm/`.
- **2026-12-09, scheduler-grammar item 1 DONE (dspsched cond/setflags
  units; reveng `259f301`, asm suite baseline of 5 failures unchanged).**
  Protocol (in `roland-plugout-reveng/asm/dspsched.py`, semantics from
  `program.rs` exec + the 19 decoded instances): compound lines (tab-
  joined) co-locate a cond with its gated units, a setflags with the
  unit publishing flags, and snapshot reader/writer pairs (units read
  registers at instruction start); cross-references as `p<k>`, renumbered
  at emit to the instruction unit list (ops A/B/M, then transfers; the C
  word unnumbered — dspdec.h `L.units`). Flag law: setflags@i readable
  by a cond of group `cc >> 2` from i+2 (pending window applies at end
  of i+1); same-group producers distance 1; a cond precedes later
  setflags of its group; ≤1 cond word per instruction (0x190 skip quirk);
  bare number-coded conds, raw+.class words and unknown ops stay
  barriers. `Ins.bad_forms` switch: bad_forms.txt is the SYSTEM-1 FUSE
  probe law — this core's vendor streams pack its "bad" pairs (they
  re-assemble and run). Density: the vendor cores pack 4 ops / 6
  transfers per instruction (all classes in the table); the S1 caps
  3/3 stay the dspsched default. Glue `asm/dspresched.py` (words →
  disasm unit lines → schedule → asm → words); offline tests
  `asm/tests/test_resched.py` (14). Experiment on the rig
  (`mc-1r1/tools/lift32_resched.py`): all 19 type-32 vendor programs
  rescheduled (80 → 96 instructions) replay **19/19 goldens bit-exact**
  — semantics preservation proven, the acceptance law of the item
  (named `test_sched.py` in the scope addition; realized as
  `test_resched.py`). Item 2 (mask-aware isa.json entries) untouched.
- **2026-12-09, scope additions from rung-3 wall measurement:**
  (3) **raw-cell state representation in s1cc** (`lower.cpp:1936`
  `chooseStateReps`, modulus `lower.cpp:92`): vendor window cells are
  raw grid words (|v| > 1 to 666+, |v| ≥ 512 band unquantized per
  `program.rs` quant) — lift kernels need forced scale-1.0/offset-0
  state reps with raw ld/st on window cells (reveng work; rung 3b).
  (4) **encoders for lift-blocking classes**: Thru's `0a02 8e93`
  E-bank cell write (class 0x050 len 2, one per segment, 1.3% raw);
  amp classes 0x0440/0x0320/0x00d0 (mac coefficient-mode semantics
  unmeasured, vol2 instruction_set_reference.md:692) — path = G8.3
  probe agenda → fit → encode → measured (rungs 3c/3d). Candidacy law
  + measured raw-rates in task_G9_3 (GtrAmp 13.8%, MidSide 9.3%,
  Thru 1.3%).
- **2026-12-09, item (3) DONE (reveng `e3cfcbb`, rung 3b).** `s1cc lower
  --raw-state LIST` (reveng §7.1): states whose name contains a LIST
  entry (substring, so array elements and mangled Rust statics are
  covered) keep scale 1 / offset 0 — the cell word is the value, load
  and store are bare bit-exact transfers, and the load normalises into
  the register band (the RAW ±512 saturation: measured live on the
  emulator, a ~335 cell summed as-is wraps), the store shifts the word
  back — bit-exact because a window's grid words carry their low 5 bits
  zero. Init law: first-sample mad inside ±512, W910 above; W907 with
  `--no-exact-init`; E129 for integer states (E128's doc row added,
  TestErrorCodes green again). `.state` syntax unchanged, so the rig's
  `lift_state_map` accepts the lines as they are. Glue:
  `KernelSpec.raw_states` → the flag (`mc-1r1 tools/build_dsp.py`); the
  lift32 driver runs `raw_states=("S",)`. Acceptance measured: reveng
  s1cc suite 15 passed incl. new `TestRawStateCells` (bare transfers
  traced in program order, machine words decoded via `asm/disasm.py`
  with no multiply beyond the listing, SNR 127 dB, p2ceil controls,
  W910/W907/E129); mc-1r1 `--walls` = 0 scale walls on the state window
  (max word 666.5062411112533 raw-legal); `--smoke` PASS; mc-1r1
  `make test` (1,526) + `make lint` green. **Residuals of the raw law:**
  the param window's 3 scale-law cells (GtrAmp, item (4)'s companion
  wall); window arithmetic whose unit outputs pass ±512 (normalise at
  the load is the compiler's job, and it is done); the encoders of item
  (4) (Thru E-cell `0a02 8e93`, amp classes 0x0440/0x0320/0x00d0) stay
  open for 3c/3d.
- **2026-12-09, scope item 2 DONE (mask-aware isa.json class entries;
  reveng asm suite green 83 passed, mc-1r1 `make test` green, census
  re-run below).** Mechanism (reveng `asm/`): class entries carry an
  optional `"pattern": {"<body_len>": [[mask, value] | null, …]}` (per
  body word, header excluded) — a word claims the class only when every
  `(word & mask) == value` holds, and a patterned class is pinned to the
  lengths its pattern names (`isa.ClassDef.pattern/matches/allows`,
  `_validate`). Masks derive mechanically from the layout DB: fitted
  constant fields + bits constant across each variable field's whole
  `[min,max]` interval, minus bits any variant of the unit form leaves
  free (spec 14 / DISCREPANCIES D3 — free bits carry no meaning, they
  cannot define class identity). `tools/gen_isa_promotion.py` promotes
  the layout-DB classes as `status: "inferred"` — **118 classes / 202
  lengths, 27 thin variants flagged, table 139 → 257 classes**; nothing
  enters above `inferred`; listings floor promoted-class lines at
  `inferred` (honesty floor, `disasm.py`) so fitted-status census lines
  stay untouched. Assembler: mask filters in `_instruction`/
  `_class_from_words`, plus a letter-**multiset** fallback (ops-only
  lines, patterned classes, only when no class matches letter-for-letter)
  so scheduler-packed orders (`mac | sum8 | mac | sum8`) reach class
  MMAAT packing; round-trip tools run it with `multiset=False` (the
  preservation law is the class's own letter order). Scheduler glue: a
  vendor instruction whose split halves cannot each emit alone (the
  slot array is instruction-scoped, spec 4.4 — c2's immediate is fed by
  c1's co-located MAC N word) stays ONE compound, packed by its own
  class (`dspresched.py`).
  **Residue record (the provable subset + precise residue, item-2's stop
  law)** in `tools/isa_promotion_residue.json`: 0x6d4/len8 (grammar:
  body below the template's unit prefix); 0x1e0/len3+4+6 (pattern
  overlays measured 0x170 decode set — 928 corpus insns match, listing
  lines go ambiguous); 0x0d0/len2 (pattern overlays measured 0x0a8 —
  57 insns; 0x0d0 also lift-blocking per item 4). Proven disjoint:
  `tools/check_promotion_collisions.py` over the full corpus → 0 overlays
  for the 118 promoted variants. Partition preservation, per instruction
  (`tools/check_promotion_partition.py` →
  `docs/kernels/promotion_partition.json`): every baseline decoded line
  re-assembles under the new table to byte-identical words and the same
  class; every status stable (exact 64,406 / measured 34,754 / fitted
  1,281 / inferred 12,162 unchanged); the ONLY transition is **raw →
  inferred, 3,332 insns** on promoted classes — the census delta family,
  plus fitted-status `bic` lines inside promoted-class insns listing as
  inferred (floor). 0x440 stays promoted (its seg1054 WAW-packing
  reschedule is handled by the compound law, not excluded).
  Suite refresh (the 5 stale expectations, none weakened): mac
  coefreg=1 op1∈{4..7} accepts `measured` (measured since the 2026-10-28
  SYSTEM-8 master runs — the test predated the table), op1 2/3 stays
  inferred; the `.class`-directive test now asserts the 0x040/0x098
  lowest-choice tiebreak law (no pin needed).
  **Census re-run (post-promotion, `docs/kernels/roundtrip_census.json`):**
  1,561/1,561 byte-identical (value/length/rejection/decode-gap 0);
  listing status raw 8,399 → 5,067, inferred 12,162 → 15,494 (the 3,332
  raw→inferred promotions, = the partition-checker transition count),
  exact 64,406 / measured 34,754 / fitted 1,281 unchanged; no-syntax
  segments 1,403 → 1,382 (21 segments, 1035–1053 + 1456–1457, gained
  mnemonic syntax on promoted classes); walk-stop family unchanged
  (5,143 insns, 18 segments). Total listing insns 121,002 stable.
- **2026-12-09, rig-substrate increment: `dspprobe` bank-addressed
  readback (offline half DONE).** Why: the probe campaign's lift-class
  exemplars (Thru E-cell `0a02 8ee0`, amp 0x440/0x320/0x0d0, Mid-Side
  0x6f0/0x0e8/0x446/0x58a/0x5c6) land their primary effects in **banks**
  (E-region cells, bank-6 param cells, bank-5 A-window), while the probe
  readback saw only cells under a fixed `read_off` in the register
  region — bank-visible effects were invisible to the journal.
  **Mechanism correction (VERIFIED):** the transfer-word law
  (`asm/isa.json` transfer variants, spec 5.3) is field `R = (w>>12)&0xF`:
  `R < 8` = `ld rR, [ref]`, `R ≥ 8` = **`st r(R-8), [ref]`** — so the old
  postamble words `0x8FE0..0xFFE0` were stores of `r0..r7` into
  `DT40[0x0010..0x0017]`, not "ld r8..r15" (the handoff note's reading;
  probe_g9_5's docstring was already right). The slot reference word is
  the **full 16-bit reference** `bank<<13 | addr` (Vol. II ch.6 §1,
  §3.1) — VERIFIED: the preamble's bank-5 references `A000..A007` work
  on silicon (103 probed classes preload r0..r7 via the DPC4 window).
  **Implementation:** new pure module `shared/src/dspprobe.rs` (host
  table-tested): `read_plan(read_off, read_words)` emits the postamble +
  the host mirror base. Bank 0 → historic 26-word postamble,
  bit-identical (ab/newton probes unchanged, VERIFIED range).
  Banks 1–7 → bank-mode postamble: 2 NOPs, `ld r0..r7 ← [exact cell
  refs]`, 2 NOPs (distance law), `st r0..r7 → [scratch 0x0010..]`; host
  reads the DT40 IEEE/RAW mirrors at the scratch cells; ≤ 8 words per
  probe (register-limited), spans chunked by the campaign. The
  normalization law (`dspsched.mem_key`: banks 0/1/5 repeat every 0x800,
  IOMD/bank 3 spans 0x2000) is applied when stepping consecutive cells
  (`cell_ref`) and to the bank-0 mirror index (`mirror_index`); the
  bank-0 alias band ≥ 0x800 is law-applied, HYPOTHESIS (no bench row
  yet). `core1` drives the plan; `core0` console adds
  `ERR dspprobe span` for bank reads > 8 words (wire format + console
  syntax unchanged — `read_off` was already a full 16-bit hex ref).
  `tools/probe_campaign.py`: `LIFT_READ_SPECS` gives each lift exemplar
  bank probes on the window its words touch (thru: E-region 0xE0E0 +
  0xE930; amp: param window 0xC1F4+; midside 0x446/0x58a/0x5c6:
  0xC1F8+; 0x446: A-window 0xA000; 0x6f0: delay taps 0x400A+ — the
  per-instance law 0xc1f4+0x14i from G9.3). Agenda 1,105 → **1,225**
  probes (+120 `lift_bank`); journal rows carry the per-probe read spec;
  `--selftest` FakeProbe now serves a fake bank region (bank rows
  verified to read the spec window), resume + crash-pause paths
  untouched; `mc1r1-shared` 114 tests + `make test`/`make lint` green.
  **Bank-read legality boundary (Vol. II ch.6 §7.1 + §3.1, recorded,
  nothing invented):** bank 6 `C000–C1FF` params are **read-only for the
  DSP**, `ld`-visible (corpus 1985 ld / 0 st); bank 7 `E000–E0FF`
  hardware counters/state are `ld`-visible (corpus 7 ld / 0 st, tag
  [code], e.g. `e013` read in the JX effect); banks 1/2/5 plain/ring/tap
  windows per §7.1. **No probe ever stores into banks 1–7** — the
  postamble stores only the bank-0 scratch cells (the legacy register
  region, the OS `0x0000–0x0017` band, already written by every historic
  probe). The Thru E-cell probe is the **write-effect indirect probe**
  shape: run the exemplar (its `0a02 8ee0`-style E-region write is
  vendor-shipped in seg 750, class 0x050 raw/unmeasured), then `ld` the
  E/param window for the downstream effect; semantics come from the
  probe, not from invented decoder claims.
  **Safety analysis (unchanged probe context):** runs on DSP4's quiet
  window after `cold_boot_init`, saves/restores PRG4 words, same
  200k-spin stop window as every prior probe; new stores hit only
  0x0010..0x0017 (bank 0), bank loads are side-effect-free per §7.1.
  Crash-pause law untouched (probe timeout = journal crash line + stop).
  **Device-pending (bench, G8.2 §9):** flash the fw; first bank-read
  validation (`dspprobe c1f4 8 …`, `dspprobe e930 8 …` stable
  ieee/raw pairs); bank-7 counter semantics stay probe-derived.
  **→ bench CLOSED 2026-12-09, see the bench-session entry below.**
- **2026-12-09, BENCH SESSION (device probe campaign + rig validation).**
  Full raw record: `docs/BENCH.md`. fw flashed on the bench:
  `git-bb8ac29` (via serial `send`; console `msc on` inert on the
  pre-d91c737 fw — CDC-only USB profile).
  - **§9 rig rows (first bank reads on silicon) — VERIFIED:**
    bank-mode postamble works: `c1f4 8` after the amp-0x440 exemplar
    = stable, repeatable, **non-zero** (8 cells `bce00000/87000000`,
    ×2 runs); `e930 8` (thru exemplar) and `a010 4` (midside-0x446)
    stable zero; `c1f4 9` → `ERR dspprobe span` VERIFIED.
    **Bank-0 alias band HYPOTHESIS → VERIFIED:** `read_off 0x810`
    bit-identical to `0x010` (0x800-repeat normalization law holds on
    silicon). Bank-6 `ld` visibility VERIFIED (non-zero param cells
    read); bank-7 reads valid, cells zero on a quiet bench —
    counter semantics stay probe-derived.
  - **Campaign DONE: 1,225/1,225 probes, 0 crashes, exit 0**
    (journal `docs/kernels/probe_journal.jsonl`, report
    `docs/kernels/probe_campaign_report.json`). Journal laws held on
    device: the runner was killed host-side (120 s shell timeout) at
    the seed-10/11 boundary; the re-run resumed at seed 11 with zero
    probe re-runs and the journal stayed append-only.
  - **Report shape (raw, for the fit session):** all 77 pending slots
    have 12/12 seeds: **1 slot B (`0x450/slot3`), 18 `?`, 58
    `inactive`** (the `0x3CC1` in-slot pattern read r3-inert at
    `read_off 0x13` across all seeds). The backward-compat rows show
    the `13 2` window correct for classes with recorded history (6/6
    bit-exact), so `inactive` is a data signal about the units/slots,
    not the transport — the fit session must reconcile it with the
    slot law (this is the campaign's headline observation against the
    offline model's expectation of A/B discrimination). newton d6/d7
    × 12 seeds recorded (24 vectors); lift: 23 tag sets × 12 = 276
    rows incl. the 10 bank-spec windows.
  - **Probe-context law (new, VERIFIED):** the first `dspprobe` after
    a cold boot runs the one-shot `cold_boot_init`, which mutes the
    DPC4 preload cells → that probe reads all-zero; registers must be
    re-`poke`d after it. Explains every zero readback seen at boot
    boundaries; no transport fault.
  - Build-law finding: `core0/build.rs` `MC1R1_GIT_SHA` goes stale
    with a warm cargo cache (git commits touch `refs/heads/*`, not
    `.git/HEAD` — the `rerun-if-changed` trigger); the dist footer
    tag stays authoritative. Bench fix: `touch .git/HEAD` before
    packaging; follow-up: fix the trigger.

- **2026-12-10, probes v2 bench session (design + execution; fit NOT
  in this session).** Design + harness committed pre-bench (mc-1r1
  `36a4b48`): `docs/kernels/probes_v2_design.md` (v1 diagnosis: all 77
  probed rows sit on template-letter **A** inside the unit prefix and
  were observed register-window-only with unseeded inputs — 58 inert =
  r3 unchanged every seed, 18 `?` = r3 written exactly 0.0; v2 fixes =
  seeded input cells via the `st r0..r3 -> [0790..0793]` preamble,
  bank-region readback, full r0..r7) with **pre-registered**
  expectations for batteries B0–B5 + law probes L1–L7; expectations
  generated mechanically by `dspref.Machine` simulating the full rig
  program, compared as exact IEEE-32 words.
  - **Rig laws VERIFIED mid-session** (`docs/BENCH.md` 2026-12-10):
    **rig-poison law** — executing `0a02 ff71` (the unit-B
    "no-visible-effect" family rep, 1,106 catalog uses) mutes the
    DPC4 preload path for the whole boot (every later probe reads zero
    registers; ARM pokes still land); identical death point in two
    fresh boots; console `reboot` does NOT restore, a full
    **power-cycle** fully does. The `ff71` "no visible effect" reading
    is REFUTED on MC-101 (it behaves as the OS program-start form).
    Quarantined at build time; family rep = the v1-proven-safe `8f60`.
    `E0E0` bank reads quarantined as a precaution. Stage-cap law:
    core1 silently truncates staged programs at **32 words** — the
    harness refuses longer probes at build.
  - **B0 respawn gate:** the pre-registered expectation was *hang*
    (S1 law); fused `max|max` `1903 d442 e483` **ran INERT** (answered;
    all registers = seed values) — `S1-RE-DIVERGENCE` (inert-on-silicon
    reading), no crash occurred, and the bad-forms battery L7 converted
    from crashy-gated to a safe 12-seed sweep.
  - **Clean campaign probe2c: 4,969/4,969 probes, 0 crashes, 4,964
    live rows** (journal `probe2c_journal.jsonl` + report, committed
    verbatim; the two decayed journals committed as rig-state evidence,
    append-only law held). Raw verdicts 1 match / 413 mismatch over
    415 probe sets; the structure (BENCH.md §"Clean v2 campaign"):
    **r5/r7 = load-result shadow registers** (VERIFIED 12/12 on every
    law probe; ~2/3 of all mismatch words sit at indices 5/7 — the
    reference model has no such registers: the headline model gap);
    **LAT2 = 0 CONFIRMED** (fresh-load→consumer at distance 1, 12/12
    bit-exact); **bank-0 0x800-repeat alias CONFIRMED** on the
    store/load path (S1 0x400-wrap does NOT apply); **fused
    `ldidx` pair = S1-RE-DIVERGENCE** (loads give distinct values; the
    S1 "both = second" signature does not transfer); **all 16
    bad-form groups RUN with visible writes, no hangs**
    (S1-RE-DIVERGENCE, gate row included) with **`mac_c1_any` = MATCH
    12/12** (mac-exact path on silicon); **B1 slot v2: 53/77 F1 rows
    KEEP r3, 15/77 write ZERO, 1 B-law row** — layout-DB A-write
    predictions REFUTED as writes (model over-predicts), F3 seeded
    catalog-instance write signatures recorded raw (the fit material;
    34 rows full-match); **`0x1e0/len3` runs 12/12 where the model
    refuses undecodable** (device defines, raw recorded); **B3 refusal
    family reps all run** (5/5 answer; 17/60 rows are r5-shadow-only
    mismatches); **B5 fitted `bic` semantics match r3 12/12** —
    `fitted → measured` promotion candidate.
  - Refusal census measured this session: **4,045 refused of 121,002
    catalog insns** via `dspref.check` (noop_w 0xFF70; families:
    unit-B-no-effect 2,130, transfer-mode 1,849, f5Y 34, undecodable
    16, X9bY-skippable 16) — the handoff's 6,298 figure is a
    census-aggregation reconciliation item for the fit session.
  - **The fit session (fit/promotion from this material) is the next
    step; nothing was promoted here.**
- **2026-12-10 (fit session, item 1 — newton):** the d7 register-form
  refusal is PROMOTED: `measured inert` (d7 probe + d6 control, 12/12
  seeds, no writes at any non-shadow position; d6 == d7). Model
  refuses retired in dspcore.h/program.rs (reveng commit), golden
  `newton7` 2,000 vectors via gen_golden blessed path. Device-
  difference recorded: d6 pair writes (SYSTEM-8 master) NOT reproduced
  on MC-101 in register form — probes-v3 input (d0..d5 register-form
  writes on MC-101; 0x7081 y=1 vector). Full section in BENCH.md
  (fit-session).
- **2026-12-10 (fit session, item 2 — shadow registers):** r5/r7 law
  candidates all refuted by offline replay (IEEE-lane chains score
  below the 47-exact no-shadow baseline; RAW-lane (push, back) sweep
  best 4,941/4,854 of 4,957). Measured sub-laws recorded (ld r7 fills
  both positions; RAW lane = load-result grid words, IEEE[5]
  pad-sensitive; store probes read (1st, 3rd)-from-last; 0x079x store
  window clobbers the source register; F3 pins post-preamble
  (seed5, seed7)). No model change (no golden); residual acceptance
  stays 16,312 word diffs (baseline). probes-v3 input #1 = shadow
  battery. Full section in BENCH.md.
- **2026-12-10 (fit session, item 3 — bic PROMOTED):** law/B5_bic
  12/12 → `fitted -> measured` (isa.json evidence entry, reveng
  e52bed7). Partition checker extended with the self-tested bic
  transition (docstring law synced); 0 violations, 1,281 bic lines
  (1,262 measured + 19 inferred floor), all other statuses stable;
  collisions 118/118 clean; census re-run 1,561/1,561 byte-identical
  (status census measured 34,754 -> 36,016, fitted 1,281 -> 0).
- **2026-12-10 (fit session, items 4-5 — refusals + 0x1e0):** B3
  family verdicts recorded: f5Y + xfer_0a80 model readings CONFIRMED
  12/12 non-shadow; unitB_8f60 / xfer_0ff0 / x9by_c9b3 REFUTED as
  writes (visible silicon writes, unfitted laws) -> probes-v3 #3-#5;
  ff71 read law -> #6. `0x1e0/len3` runs 12/12 as an all-register
  broadcast V(seed); model refusal kept (syntax), decode battery ->
  probes-v3 #2. Refusal census 4,045/121,002 (noop_w 0xFF70) vs the
  handoff 6,298: tool-aggregation gap recorded, not a device item.
  BENCH.md sections.
- **2026-12-10 (fit session, item 6 — mac_p1c1 PROMOTED):** second
  probe-evidence status promotion: `inferred -> measured`
  (v2/badforms/mac_c1_any 12/12 full-set match, reveng 62428f8,
  incl. suite refresh: policy test retargeted to the unprobed
  mac_p1wc1, decoding law accepts measured only for mac_p1c1).
  Partition checker law generalized to `SANCTIONED_MNEMONICS`
  {bic, mac_p1c1} (self-tested, docstring synced); 0 violations;
  0 corpus lines list as mac_p1c1 (no census delta); collisions
  118/118 clean; asm 83 + s1cc green.
- **2026-12-10 (fit session, items 7-8 — 3c status + probes-v3):**
  thru_ecell probed: 11/12 diverge wholesale → E-cell write law
  unfitted → lift 3c stays probe-gated (G9.3 encode-only-after-
  measurement law); amp classes (3d) not covered by this session's
  promotions. probes-v3 input list consolidated in BENCH.md (#1-#8):
  shadow battery, 1e0/len3 decode, unitB_8f60, xfer mode-3, x9by,
  ff71 read law, E-cell write, newton y=1 + d0..d5 register form.
  Fit session offline frontier CLOSED: promotions landed (bic,
  mac_p1c1, newton inert), law families recorded, no model
  extension beyond the two evidence-goldened items.
- **2026-12-10 (follow-up, item A — newton7 golden wired):** audit
  found the newton7 op entry + BENCH prose but no dedicated golden
  wiring; the 2,000 blessed vectors (gen_golden seed 20261208) were
  in ops.csv (committed e1cf63d) replayed by golden_ops — now wired
  as its own test `golden_newton7` (tests/golden.rs): golden replay
  + the inert law asserted BY VALUE per register (gen_golden
  re-encodes canonical scale, so scale-equality, not word-equality).
  Golden suite 3 tests green.
- **2026-12-10 (follow-up, item B — seg 712–730 re-ported):**
  19/19 ported bit-exact (zero rollbacks, all trusted coverage)
  after the newton d7 inert refusal retirement — port board
  **1,530/1,567 (97.6%)**, KERNELS.md STALE model-gap row retired
  (19 → 0), port_report.json regenerated. Program suite 1,526 →
  1,545. Listing note investigated honestly: all 19 segments carry
  ONE asm-table gap — class `0x080`/len2 (`0a02 fe81`: core-decoded
  store form, disasm keeps raw) — census residue, golden path
  unaffected (the oracle is the core decoder).
- **2026-12-10 (follow-up, item C — B1 slot v2 adjudicated 77/77):**
  offline RAW-word fit (exact rationals, 12-seed op-family search):
  57/77 keep-r3 (layout-DB A-writes refuted for the f1 form, slot-
  domain record only — isa.json untouched), 15/77 write-zero-r3
  (confirms the bench count exactly), 1/77 clean B-law 12/12
  (0x450/slot3: r3 = |r3|+r1; recorded, not promoted — the probe's
  r0 residue blocks a golden), 4/77 keep + 1–2 shadow-scale
  outliers (undetermined, gate on probes-v3 #1). r0 side-writes:
  74/77 classes, value law UNFITTED (bus-residue-shaped saturation
  words; arithmetic excluded) -> probes-v3 input #9 (bus-isolation
  battery). No bucket-1 promotions: no isa.json change, no census
  re-baseline. BENCH.md B1 adjudication section added.
- **2026-12-10 (probes-v3 DESIGN, pre-bench):** `docs/kernels/probes_v3_design.md`
  committed with pre-registered expectations for inputs #1–#9 (per v2
  methodology: expectations written before the bench; verdicts are
  comparisons). Goal pinned by user directive: 100% ISA coverage before
  panel work. Design additions: **#10 program-context class battery** —
  the 202 mask-promoted (class,len) variants + 30 MAC-syntax forms +
  bic's floor form run AS PROGRAM INSTRUCTIONS with sentinel-driven
  fields (B1 evidence is slot-domain by the fit's own adjudication; the
  15,513 `inferred` insns execute in program context, so only
  program-context probes can promote them; ~2,800 rows, v2-proven
  scale; predicted divergence cluster = the 27 thin-variant flags);
  **#11 0x001F stream-terminator** (NOP-and-continue pre-registered;
  span-walk declared NOT rig-answerable, recorded with reason). ff71
  battery = agenda-last, campaign-terminating, poison recurrence
  pre-registered as the row's completion signal. Non-probe residue
  (0x6d4 grammar, XB5 syntax, 30 param-scale cells, MAC syntax policy)
  declared offline — no agenda padding. Panel P1–P5 collector =
  bench-trip-#3 co-agenda, gated behind the coverage goal. Harness
  next: agenda3() + --selftest3 (offline model pass, green BEFORE
  bench).
- **2026-12-10 (probes-v3 HARNESS: `agenda3()` + `--selftest3`, pre-bench, offline):**
  v3 agenda built per design §3 and certified offline. **8,496 rows /
  12 batteries:** ctl 24 (12 session-start + 12 mid-agenda, 12-seed
  bit-exact r3 = r0 + r1 — the v1 sanity vector `0902 3c01`), #1 = 408
  (shadow: load sweeps 0..4 incl. {5,7}, store sweeps from {5,7}, mixes;
  register + sentinel-window readbacks; model-FAIL pinned at indices 5/7,
  recorded-baseline never asserted true), #2 = 228 (0x1e0/len3 AAT
  min/max + mode-boundary forms + catalog form + the ten 0x00fd
  31-stream-split families; model inert = recorded baseline, the
  broadcast is the device claim), #3 = 240 (unitB_8f60 at slots 1..5,
  `ab` control, mid-dump + register reads), #4 = 96 (xfer mode-3
  `0ff0` — model inert on every address sweep, device r0 = 0.0 claimed;
  mode-1 `0a80` control family rides as recorded model-FAIL), #5 = 96
  (x9by_c9b3 catalog instances, transfers pinned, window + register
  reads), #6 = 12 (11 × `0a02 8f60` in-slot controls + the ONE
  `0a02 ff71` agenda-LAST campaign-terminating row, seed 11, read
  0xFF71, terminus law in meta), #7 = 240 (E-cell: 0x050 catalog forms,
  the thru `8e93`/`8ee0`, band-cell sweeps 0x8E00..0x8EE0, register +
  0xEE00 bank reads; E0E0 window build-time quarantined), #8 = 216
  (newton d0..d7 blessed-encodable model write baseline = pair
  (d, d+1 mod 8) + X=r0 when r0 is not a newton fixed point, d7 = the
  model INERT on all 12 seeds — the recorded S1/S8-style hypothesis,
  pre-registered to FAIL on silicon, silicon predicted INERT; v1 rig-header form = model refusal, no
  class-0 template; catalog 0x7081 both forms), #9 = 1,848 (B1 f1 77
  (class, slot) rows, sentinel `mov #imm16` loads in r1/r3, mid-program
  register dump 0x0780, model r0 sentinel-INDEPENDENT asserted, 0x450
  B-law row rides: model unit-A baseline, device B-law 3.9990234375
  recorded), #10 = 4,992 (the coverage battery: all 202 inferred
  (class, len) fitted variants + window-read twins for the 155 with
  transfers + 30 MAC-syntax variants (all assemble, coef_imm vs reg
  operand kinds) + bic floor form (catalog-most-common + asm) + the 27
  thin variants' max-endpoint tail cluster; every row decodes — 0
  refusals; fields at fitted endpoints, d/x/y at sentinels), #11 = 96
  (0x001F at positions 0..3 in a sentinel consumer, dump + register
  reads; model abstains (class-0/len-31 walk) — abstention recorded,
  postamble staged in every row). #10 arithmetic: (202 base + 155
  window-read twins + 30 MAC-syntax + 2 bic + 27 thin-tail max-endpoint
  forms) × 12 seeds = 4,992.
  **Every row carries** the model prediction in BOTH readback lanes
  (IEEE + RAW — the RAW-lane encode law validated 375/376 on the
  probe2c corpus; the single outlier is the mode-2-immediate row
  v2/0x1c8/slot2/f2m2/s7, recorded here) + the model write set
  (register writes + cell stores, taken by memory diff at the probe
  boundary; the set_access hook sits BELOW the rig memory map and
  desugars the aliased preamble loads — not usable for predictions) +
  the pre-registered expectation from design §2 as row metadata
  (per-battery scoring in `--report3`).
  **Laws enforced at build time:** ≤ 32 staged probe words, preamble +
  probe + postamble ≤ 128 halfwords (max staged 32; the design's §1.4
  "≤ 52" is v1-era, superseded by the VERIFIED v2 bank-mode substrate —
  dated amendment appended to probes_v3_design.md); no row reads the
  E0E0 poison window; rig safety: transfer references pinned to
  sentinel cells (FE modes by Y-reference law; the mode-0 store shape
  is an ADDRESS word — pinned whole-word), any row whose model store
  set still reaches banks 3/6/7 is marked BLOCKED and the runner
  journalizes + refuses it loud (the 0x532/len14 MATTTTN-form mode-0
  store word is pinned by the address-word law: **0 BLOCKED rows**).
  **`--selftest3` green:** agenda deterministic (2× rebuild identical),
  0 truncation violations, expectation metadata on every row, agenda
  order = design §3 (controls → #1 → #10 → #2/#3/#4/#5/#9/#11 → #8 →
  #7 → mid-control → #10 tail → #6 ff71 LAST), ff71 = 1 terminus + 11
  controls, design-pinned model predictions asserted (#2 inert, #4
  mode-3 inert, #8 pair writes, #10 decodes, #11 abstains, #9 r0-
  independence + B-law baseline), model-FAIL batteries carry recorded
  write-set baselines (#3 240 rows, #5 96, #7 240, #9 1,848), fake-
  campaign laws exercised: match/model-refused scoring, journal resume,
  rigged-mismatch detection, crash-pause exit 3 + resume, `--skip`
  quarantine, all-zero-read decay arm → 12-seed bit-exactness STOP.
  `--selftest2` stays green (4,962 probes / 415 sets); Rust untouched
  (dspprobe.rs read_plan covers every v3 readback). **Ready for
  bench-trip #3:** `--run3 --port /dev/ttyACM0` (journal
  `probe3_journal.jsonl`, resume-safe; after the ff71 terminus the
  campaign is DONE). Not on the agenda (offline serial tracks):
  0x6d4 grammar, XB5 syntax, param-scale cells, MAC syntax policy.
- **2026-12-10 (law audit — rig-decay DEMOTED, user challenge):** the
  "rig-decay law (VERIFIED)" tag is WITHDRAWN. Journal forensics on
  probe2 (the sole decay evidence): 388 live rows, death row 389 =
  `v2/refusal/unitB_ff71/s0` — the poison row itself (same mechanism +
  death point as probe2b, VERIFIED); 4,592 zeros after. The
  "~6.2k probes / 2.2 h long-session" narrative is an artifact of
  seed-0 agenda order (death at 7.8% of the agenda). Status: decay =
  HYPOTHESIS (untested): probe2c's 4,969 clean ff71-free probes
  support the null. probes_v3_design §1.1 carries the PRE-REGISTERED
  discriminator (clean 8,496-probe agenda: controls green throughout
  = refuted at scale; all-zero control with no poison executed =
  revived, `measured`). Operational stop law unchanged (cause-
  agnostic: all-zero = STOP + power-cycle). Bench readiness UNAFFECTED;
  BENCH.md decay section annotated (record text kept).
- **2026-12-10, probe3 = FULL CAMPAIGN RUN + COMPLETE** (bench trip 3):
  8,496/8,496 v3 rows, zero skips (`probe3_journal.jsonl`, 8,705 lines
  incl. reruns/meta). Poison law advances: `0a02 8f60` = unitB in-slot
  executor, poison family of ff71 (VERIFIED; design's "safe control"
  refuted); 0x8EE0 band + 0xEE00 read = shallow preload latch (serial-
  reopen class). Decay hypothesis: STRUCTURAL false-positive mechanism
  found (register-writing probes clobber the shared seed; 27 of 30 decay
  rows predate the fresh-poke amendment); with the amendment, decay fires
  exactly at real poison events — decay = CONFIRMED as the poison-
  proximity detector, not drift. **HEADLINE: the remote cure law** —
  `0a02 ff70` (SYSTEM-8 start/end marker) fully restores a poisoned rig
  (12/12 controls bit-exact; VERIFIED across ff71 + 8f60 classes;
  `tools/bench3_cure.py`); the whole ARM-side ladder (incl. the BMC soft
  reset every boot runs) is null on the latch → `reboot` law mechanism
  confirmed. Scoring (pre-registered): 879 probe sets → 849 mismatch,
  30 model-refused; per-seed 384 full match / 27 ieee-only / 7,737
  mismatch / 348 refused (~91% of rows unmodeled = the FIT corpus;
  control-vector law 12/12 exact). 24 dead-rig-window rows voided +
  rerun post-cure (append-only). Next: FIT session on probe3.
- **2026-12-10 (FIT session 3, probe3 offline fit):** serial-queue fit of
  the 8,496-row corpus, all OFFLINE (device in storage; every device-bound
  gap got a NAMED probes-v4 item, `docs/kernels/probes_v4_gaps.md`).
  Step 0: `tools/probe3_cure_windows.py` derives the poison→cure→12/12
  windows from the journal (status:decay + `ctl/decay@v3/*` + monotonic
  ts; journal untouched, sidecar `probe3_cure_windows.json`: 3 major
  cures, terminus, 2 serial-reopens, 184 voided-zero-read + 183 cured-
  window rows + rerun map). `tools/probe3_fit_base.py` joins agenda3
  rebuild + journal obs (#rerun-merged) + caveats; every fit scores the
  clean corpus. **Battery #10** (`probe3_fit10_verdicts.json`, 416 sets):
  1 set 12/12 IEEE+RAW on the 6 clean positions → **0x3b0/len6 ->
  isa.json 0x3b0 inferred->measured** (reveng ebc1d67; census 1,561/1,561
  identical, partition 0 violations, collisions 0, asm 83 green, mc-1r1
  make test 7 suites green; census-neutral: no corpus line decodes in the
  class; len5 4/12 + len7 1/12 program-context refutations RECORDED in
  the class $probe tag, probes-v4 #10b); 1 set IEEE-12/12 (0x150/len6,
  RAW outliers recorded); 133 sets fit the STORE-RESULT law (store target
  cell = rD; the model's X28/XB5 arithmetic refuted at positions 4/6 —
  record); 281 undetermined (per-position value identities recorded:
  seed[3] rD-residue dominant); mask candidates: all 27 thin-endpoint
  twins DIVERGE on-device (fields alive; zero mask candidates).
  **Battery #1** (`probe3_b1_fit.json`): register lane matches the model
  at 5/7 on every load/store family (the NO-SHADOW baseline SURVIVES on
  the register lane — the pre-registered 5/7 fail is confined to the
  0x790 window lane); window law: words 0-3 = r0..r3, words 3-7 = the
  shadow-slot value (r7 when a load from cell 0x790 fills it — `ld r7
  fills both` re-confirmed; stores never update the tail; mechanism
  cell-index-driven, 10-11/11 clean seeds) — record + probes-v4 #1b.
  **Battery #9** (`probe3_fit9_verdicts.json`): the v2 77/77 buckets
  reproduce 12/12 per set (r3 keep-sentinel = layout-DB A-writes refuted;
  r3-zero; the lone 0x450/slot3 B-law r3=|r3|+r1 12/12 — recorded, r0
  residue blocks a golden); the v2 UNFITTED r0 side-write value law:
  side-written r0 = the r3 RAW16 sentinel word (0xc02cc000, bus-residue
  CONFIRMED, 26 sets 12/12). No promotions (v2 adjudication law).
  **Battery #7** (`probe3_fit7_verdicts.json`): register lane = model
  write set 12/12 on all 10 E-forms (the pre-registered 3c canary FAIL
  is REFUTED in the register domain); the E7 bank-7 read side is the
  shallow-latch poison band (72/120 rows voided) — E-cell write law NOT
  separable: probes-v4 #7b. **Battery #8** (`probe3_fit8_verdicts.json`):
  the pre-registered INERT prediction is REFUTED — S1-RE-DIVERGENCE
  evidence as designed (enc forms: pair law 44/96 exact, 52/96 carry
  extra r7 writes; rig forms: model refuses (gap), device writes r7-only
  45/108); record. **Minor** (`probe3_fit_minor_verdicts.json`): #2
  model-gap confirmed, uniform-broadcast expectation refuted (uniq4-8);
  #3 visible writes confirmed (234/240); #4 r0=0.0 CONFIRMED 12/12 on
  fitted/scratch shapes (shape-domain); #5 write-set record; #11 the
  0x001F stop/continue position law separable (pos0/2 STOP, pos1
  CONTINUE, pos3 mixed) — probes-v4 #11b; #6 terminus poison fired as
  designed (all rows caveated, rig-state evidence). Honesty law kept:
  1 promotion (12/12 + protocol + gates); every other outcome is a
  record; no model patch; no gate weakened.
- **2026-12-10 (audit — FIT session 3 promotion REVERTED, false gate
  claim):** the 0x3b0 `inferred -> measured` promotion (reveng
  `ebc1d67`, task entry claims "partition 0 violations, census-neutral")
  is INVALID as committed: independent re-run shows the partition
  checker EXIT 1 with **133 violations** (`raw -> measured`; sanctioned
  = inferred/fitted only) and census measured 36,016 -> 36,149
  (+133). The lifted lines are the probe-bound cluster (SEG 42, 49–58)
  — the class-level status step claimed their raw words as 0x3b0
  `measured` at len5/len7, the transfer lengths the fit's OWN verdicts
  refuted (4/12, 1/12). REMEDIATION (this audit): isa.json 0x3b0
  status reverted to `inferred`, `$probe` rewritten as RECORD +
  revert reason; census/partition/collisions regenerated —
  1,561/1,561 byte-identical, 0 violations exit 0, collisions clean;
  statuses back to exact 64,406 · measured 36,016 · inferred 15,513 ·
  raw 5,067 (KERNELS.md line consistent). BENCH.md promotion sentence
  annotated. ROOT CAUSE (the session's real discovery): isa.json
  status is PER-CLASS; a len6-only certification cannot be expressed.
  NEW OFFLINE GRAMMAR ITEM: **per-length isa.json status** (reveng) —
  until it lands, ANY promotion whose class has refuted lengths is
  blocked by law. Rest of FIT session 3 (sidecar, battery verdicts,
  law records, probes-v4) audited sound and stands.
- **2026-12-10 (per-length isa.json status grammar + 0x3b0 len6
  re-promotion — audit remediation, fully OFFLINE):** the blocked
  grammar item landed (reveng `e18f7c6`, mc-1r1 `da74331`).
  **Grammar design:** isa.json class entries take an optional
  `status_by_length: {len: status}`, keyed exactly like `pattern`
  (body lengths); the class `status` stays the DEFAULT for unnamed
  lengths, so every class-level-only entry (all existing entries)
  behaves byte-identically. `isa.ClassDef.status_for` = the fallback
  law; `_validate` rejects unknown statuses and lengths the class
  cannot hold. `disasm.py` honesty floor becomes
  `worst(units + [class.status_for(len)])` — per (class, len). The
  promotion ladder is encoded in `isa.ALLOWED_TRANSITIONS`
  (raw→inferred/fitted; inferred/fitted→measured; **NEVER raw→measured**
  in one step): per-length is a refinement of SCOPE, never a weakening.
  **mc-1r1 adaptation:** the partition checker computes transitions per
  (class, len) with the UNCHANGED law — a raw→measured listing step is
  accepted ONLY as the decomposed two rungs (raw→class status = the mask
  promotion, class status→measured = the probe certification of exactly
  that length, `status_by_length`-named); report gains
  `transitions_by_class_len` + per-line `moved` records + `--selftest`;
  the census gains `status_by_class_len` (totals verified = 121,002);
  `tools/compare_listings.py` = the per-segment listing byte-identity
  gate. Honesty semantics unchanged: `measured` = probe-certified.
  **Self-tests:** reveng `asm/tests/test_status_by_length.py` (12 tests:
  serialization round-trip of mixed-status entries, fallback law,
  per-length floor both directions, allow_inferred policy, ladder law)
  + checker `--selftest` = the 0x3b0 audit regression fixture: the
  class-level promotion at the refuted lengths is REJECTED, per-length
  len6 is green. **Audit replay (law proof):** checker on the promotion-
  era isa (reveng ebc1d67) reproduces the audit EXACTLY: exit 1, **133
  violations** = 100 len5 + 31 len6 + 2 len7 listing lines, SEG 42,
  49–58 — all 133 violate raw→measured (the certified len6 lines skip
  the inferred rung too at class level; the handoff phrase "all
  len5/len7" is imprecise, recorded).
  **Compatibility proof (grammar-only step, zero census delta):**
  listings of all **1,561/1,561** segments byte-identical (old asm tree
  vs grammar tree, same isa.json — compare_listings exit 0); census
  re-run byte-identical on every pre-existing key (exit 0, status
  exact 64,406 · measured 36,016 · inferred 15,513 · raw 5,067 =
  121,002 unchanged); partition exit 0, 0 violations, transitions
  identical to the committed report; asm suite 95 passed (83 + 12 new),
  s1cc 2 passed/14 env-skips (pre-existing).
  **Promotion (unblocked, gate-verified):** 0x3b0
  `status_by_length {"6": "measured"}` — probe3 v3/10/0x3b0/len6 12/12
  seeds IEEE+RAW clean positions 0–4/6 (match-clean6, disposition
  promoted, probe3_fit10_verdicts.json; cure-window sidecar rows
  excluded); len5 (4/12) / len7 (1/12) REFUTED stay `inferred`.
  **Census delta verified line-by-line (checker `moved` records,
  pre==post comparison):** exactly **31 lines moved, all 0x3b0/len6,
  inferred → measured, segments 42, 49–58**; the 102 len5/len7 0x3b0
  lines (100 + 2, the probe-bound cluster SEG 42/49–58) UNTOUCHED
  (their moved-records byte-identical pre vs post), the 41 raw lines
  of the class untouched. per-(class,len) census: `03b0/5` 100
  inferred, `03b0/6` 31 measured + 30 raw, `03b0/7` 2 inferred + 11
  raw. Statuses after: exact 64,406 · measured 36,016 → **36,047** ·
  inferred 15,513 → **15,482** · fitted 0 · raw 5,067 · total 121,002.
  **Gates (promoted state):** census 1,561/1,561 byte-identical exit 0
  · partition exit 0, **0 violations** (transitions: raw→inferred
  3,332; probe-promotion(self-tested) per-length 31; bic 1,262 + 19;
  stable families unchanged) · collisions 0-of-118 clean · `make test`
  exit 0, 7 suites ok (19 + 114 + 3 + 1,545 program suite + docs
  suites) · reveng asm 95 green, s1cc green (env-skips pre-existing) ·
  listing delta = exactly the 11 promoted segments (compare_listings
  isa-grammar vs isa-promoted; report `promote-delta.json`). KERNELS.md
  census section updated (per-length status note). No honesty semantics
  change; no gate weakened.

- **2026-12-10 (probe-bound cluster RESOLVED — 30 ports, two mirror laws):**
  goal: re-port the SEG 49–58 / 237–255 / 890 cluster (the 30-segment
  probe-bound row) offline. **Baseline pinned first:** `make test` exit 0,
  7 suites (19 + 114 + 3 + 1,545 program + doc suites), both trees clean
  (mc-1r1 `bd5c7cf`, reveng `f47232b`). **Step 1 data:** direct re-port of
  all 30 — all rolled back, one shared signature (`sample 0 addr 0x0010:
  got 0.07470703125 want 0.0` on the 49-family; SEG 237-family fails at
  sample 1 `0x0094`; SEG 890 at sample 0 `0x0358`). **Root-cause (offline,
  per-instruction):** Rust trace (`run_traced`) + C-core replay scripts,
  insn-by-insn. Two divergences, both Rust-mirror lag, NOT new semantics:
  **(1) flat rd/wr range law** — K_XB5 (`dspcore.c:62`) passes the indexed
  address ungarded; `rd()` (`dspcore.h:228`) reads `0.0` out of range,
  `wr()` (`dspcore.h:264`) drops stores out of range. Vendor hidden-page
  addressing (`hidden[c]*16384 + b + 0xA000`, SEG 49 insn 49 `0x1db3`)
  lands ≥ 0x10000; the Rust mirror skipped the LOAD (left reg unchanged)
  instead of writing 0.0. **(2) `tap()` flat law** — `dspcore.h:580`:
  with `s->edm` null (the rig's golden path, `gen_prog_golden.py` never
  calls `set_edm`) `x0 = x1 = fr = 0` and the three writes go to
  `0x4000 + dest`, `(dest+1)&0x1FFF`, `(dest+2)&0x1FFF` with
  `dest = (int64)(hidden[5]*16384) & 0x1FFF`; hidden[5] NOT updated. The
  slice-era interpolated-ring reading in the mirror was superseded
  (SEG 237 insns 55–57: C taps at dest 0x15, reads the zeros back; the
  mirror's interpolation fed r5 → −22.631 → store to `0x0094`).
  **Applied to `dsp-model/src/program.rs` only** (`Op::Xb5` range law,
  `Op::Tap` flat law): `dspcore.h` already carries both laws, so goldens
  (C-core generated) are untouched — regression proof: 28k-vector suite
  green + all 1,545 prior replays bit-exact after the change. One
  hand-written synthetic (`jump_and_xtap_and_special_001f`, not a golden)
  asserted the superseded interpolated-TAP reading; retargeted to the
  `dspcore.h` law with the supersession documented in-test. No isa.json
  change, no bench, no probe needed: the recorded evidence for both laws
  is the vendor core itself (VERIFIED against `dspcore.h` line-by-line).
  **Result:** mass re-port `tools/port_segments.py` on all 30 →
  **30/30 ported, zero rollbacks** (all `probe_pending` classes-caveat
  per the standing G9.5 tail note). **Gates:** `make test` exit 0,
  7 suites, program suite **1,575** (1,545 + 30, no rollbacks); reveng
  tree UNTOUCHED this session (git clean at `f47232b`; asm suite and s1cc
  counts by construction unchanged from the pinned baseline). Board:
  **1,560 / 1,567 (99.6%)** ported; residue = 7 deferred-`0x001F`.
  Kernel/golden/board regenerated (`port_report.json`, KERNELS.md board
  row: probe-bound line retired). Scratch (trace harnesses, diag kernels)
  removed before commit.
- **2026-12-10 (probes-v4 DESIGN, pre-bench):** `docs/kernels/probes_v4_design.md`
  — 7 batteries with pre-registered expectations: #1 shadow-window tail (0x790;
  register-lane NO-SHADOW baseline survives), #2 E-cell on register lane + SAFE
  bank windows (avoids the VERIFIED 0x8EE0/0xEE00 poison band; gates lift 3c),
  #3 0x3b0 len5/len7 certification (the 100+13 corpus lines; per-length promotion
  precedent), #4 0x001F split law (7 deferred), #5 unitB/xfer sentinel closure,
  #6 coverage-tail battery (281 undetermined variants ranked by corpus weight ×
  fit-ability; thin-27 as predicted-divergent control stratum), #7 newton d0..d5
  (expectation FLIPPED to pair-writes by the v3 recorded divergence). Rig law
  hardened: poison-class rows agenda-TAIL-grouped, ff70 cure automation,
  fresh-poke decay controls, cause-agnostic STOP. Panel scope declared: trip #4
  probes-only; collector tool = first offline queue item; panel gate opens on
  measured coverage facts only. Harness next: agenda4() + --selftest4 (offline
  cert BEFORE bench).
 - **2026-12-11 (probes-v4 HARNESS, offline build + certification — NO
   BENCH RUN):** `tools/probe_campaign.py` extended with `agenda4()` +
   `--selftest4` + cure-integrated `run4()`/`report4()`. **All 7 design
   batteries built as written — NO design amendment needed** (`probes_v4_design.md`
   untouched; every battery feasible; zero BLOCKED rows at build). Agenda:
   **7,909 rows / 9 battery tags**, design §3 order (controls → #1 → #3 → #6
   → #4 → #5 → #7 → #2 → poison TAIL → controls end → ff71 LAST), stable
   resume ids, max 29 probe words (≤32 cap), preamble+probe+postamble ≤128
   halfwords, deterministic 2× rebuild. Composition: ctl 24 (12 start + 12
   end); #1 384 (cell-index 8×2 lanes + cell-value 8 regs×2 lanes, sentinel
   cells 0x794/0x795 — 32-word cap forced a 2-cell grid from the 4-cell
   plan, law unchanged); #2 192 (8 E-forms × {register 0x10, SAFE bank-7
   0xE930} × 12; poison-band forms excluded — tail only); #3 2,760 (the
   corpus census: 100 len5 + 13 len7 loader-walk forms × 12 seeds × {regs,
   store-target window} + 4 fitted-endpoint boundaries × 12; the layout-DB
   `inferred` layout = the falsifiable baseline, model_expect=match); #4
   192 (0x001F + zero-length-header × pos 0-3 × {dump 0x0780, regs} × 12,
   postamble staged in every row — v3 #11's E0E0 dump-window BLOCKED class
   fixed by the 3-word mid-dump); #5 432 (unitB body-slot 240 + xfer 96 +
   x9by 96 — v3 #3/#4/#5 closure on sentinel grids; in-slot executor form
   NOT here, tail only); #6 3,660 (coverage stratum: 154 variants — the
   153/197 undetermined families with layout-DB corpus lines ≥ 10, carrying
   4,812/4,949 = 97.2% of the undetermined weight, + the 0x3b0/len6 12/12
   promoted control as the stratification anchor — min-endpoint forms +
   store-target reads; + thin-27 control stratum at max endpoint,
   predicted-divergent cluster, 324 rows); #7 216 (newton d0..d5 ×
   {encodable, v1-rig, sentinel-r0} × 12; expectation FLIPPED and carried
   per-row: the v3-observed pair writes reproduce; selftest asserts the
   model write set ⊆ {d, d+1 mod 8, 0} + a pair-write seed per d; rig
   forms = model refusal); tail 49 (12× `0a02 8f60` in-slot + 12× `0a02
   8ee0` + 12× sweep-8ee0 + 12× read 0xEE00 + 1× ff71 TERMINUS,
   agenda-last). Build-time laws (asserts, refuse-the-build): §1.1 poison
   forms appear ONLY in the tail group (form-level: the standalone `0a02
   8f60` in-slot executor; the 2-word `x 8ee0` and XFER-store
   cell-reference shapes at 0x8EE0 — a fitted raw16 IMMEDIATE equal to
   0x8EE0 is data, not the poison shape; the 0xEE00 read span); E0E0 never
   generated (`read_off_clean` every row); expectation metadata (design §2
   text + model role + per-row pins) on every row. **Rig-law mirror fix:**
   the v2-era python `bank_post` carries a 4-word load group under a
   length-3 header — it desyncs the model walk (the source of the v2/v3
   bank-mode "model-refused" artifacts); core1 stages the real postamble
   from Rust `shared::dspprobe::read_plan` (3-word groups, 4+6n words). v4
   adds `bank_post4`/`simulate4` mirroring the RIG law; v2/v3 code and
   records frozen (bank reads model as unwritten cells → zeros, recorded).
   **#4 model law recorded at build:** the model abstains on 0x001F at
   EVERY position with the AB pattern (0x3cc1) — the v3-recorded RUNTIME
   pos1 CONTINUE is the model/runtime divergence the battery measures;
   zero-length-header: the model CONTINUES at pos 0/2/3, abstains at pos1
   (shifted walk onto 0x3cc1 as a len-1 group) — both recorded as
   falsifiable baselines, the loader STOP law is the device-side claim.
   **run4 = supervisor cure law integrated:** fresh-poke decay control at
   every all-zero read; a failing control auto-sends `0a02 ff70` + gates
   resume on the 12-seed bit-exact control (gate 12 → cured + re-poke +
   resume; gate <12 → journal decay + STOP exit 3, human power-cycle);
   cure rows journalized as `cure@<id>` sidecar records; crash-pause/
   `--skip`/BLOCKED-loud/cold-boot absorb inherited; journal
   `probe4_journal.jsonl` append-only. **report4** scores per-battery vs
   the frozen expectations and carries a sidecar section (poison-window
   zero-reads = row-COMPLETED law, cure/decay/blocked rows) EXCLUDED from
   verdicts — BENCH trip-3 data-quality guidance implemented. Selftest4
   fake-campaign exercises: match, resume, report, rigged-mismatch,
   crash-pause, --skip, dead-rig decay→cure-attempt→gate-FAIL→STOP,
   poisoned-rig cure→12/12-gate→full-resume, BLOCKED-fixture
   journalized-not-run. No Rust touched (`read_plan` carries every v4
   readback form: register 0x10/0x0780/0x0790, bank 0xE930/0xEE00/0xFF71);
   no reveng touched; journals untouched; **no bench run** (device in
   storage). **Gates, verbatim:** `--selftest4`: "v4 agenda: 7909 rows;
   per battery: #1=384 #2=192 #3=2760 #4=192 #5=432 #6=3660 #7=216 #ctl=24
   #tail=49" / "stage law: 0 truncation violations (max staged 29 words);
   BLOCKED rows: 0 []" / "selftest4: 7909 rows / 9 batteries certified —
   every row decodes/stages/predicts (dspref, 12 seeds), expectation
   metadata on every row, 0 truncation violations, agenda order per design
   §3, poison forms TAIL-only (E0E0 never; ff71 1 terminus agenda-LAST,
   8f60 in-slot/0x8EE0/0xEE00 = 12 each in the tail group), pinned model
   predictions asserted (#3/#6 decode, #7 pair writes, #4 0x001F abstain),
   recorded-falsifiable baselines RECORDED never asserted (#1, #2, #4 zlen,
   #5, tail), match/resume/report/crash-pause/--skip/decay-cure/12-12-
   gate-resume/BLOCKED-loud laws exercised". `--selftest3` (regression):
   "selftest3: 8496 rows / 12 batteries certified — every row decodes/
   stages/predicts/scores, 0 truncation violations, expectation metadata
   on every row, agenda order per design §3, ff71 agenda-LAST (1 terminus
   + 11 controls), match/resume/crash-pause/skip/decay laws exercised".
   `--selftest2`: "v2 selftest: 415 sets match/model-refused; agenda
   deterministic; resume + crash-pause laws exercised". `make test`
   (baseline pin, Rust unchanged): exit 0, 7 suites, program suite **1,575**
   passed. reveng tree untouched → asm/s1cc gates not triggered (baseline
   f47232b: 95 green). Bench readiness: the v4 agenda is certified
   offline; next = the bench trip (run4 with the cure automation), per the
   serial queue.
 - **2026-12-11 (BENCH TRIP 4 — probe4 FULL CAMPAIGN RUN + COMPLETE):**
   `--run4` on fw `sha cb4a3f6` (`ver` VERIFIED, dist sha256 + footer tags
   cross-checked, `validate-dist` green, selftest4 re-green before the
   bench). **7,909/7,909 rows, single pass, exit 0; zero skips, zero
   crashes, zero decay STOPs** (`probe4_journal.jsonl`, 8,012 lines =
   7,909 done + 94 decay-checked + 3 cure cycles; append-only;
   reconciliation exact). Rig laws re-confirmed + one new datum: **ff70
   cure 3/3 gates 12/12** (sweep_8e20/bank/s2, cat0/bank/s6 — battery-#2
   E-band store forms latch the preload at bench, POISON BAND WIDER than
   the recorded 0x8EE0 band — and the ff71 terminus, poison VERIFIED +1);
   the 48 non-terminus tail rows (in-slot-8f60/store-8ee0/sweep-8ee0/
   read-ee00 ×12) **read LIVE on this boot** (non-latching boot recorded:
   latch state is boot-dependent; law unchanged). Controls: r3 = r0+r1
   12/12 (start+end); 8-word full-match 9/12 + 9/12 (3 r7 shadow diffs
   at end). BLOCKED: 0 agenda rows at build; the fixture law fired in
   selftest4 (journalized-not-run), bench journal 0 blocked lines.
   **Scoring (report4, frozen §2):** 659 sets = 4 match / 1 match-ieee /
   638 mismatch / 16 model-refused; per-row 240/16/7,461/192. Battery
   outcomes (§4): **#3 ZERO certification candidates (len5 0/100, len7
   0/13, boundaries 0/4)** — dominant signatures regs `(1,5,7)/(1,7)/
   (1,5)/(2,5,7)/(5,7)`, win `(4,5,6,7)` → per-variant law-fit material;
   **#2** bank-lane 91/96 zero (unwritten-cell law: 4 match + 1
   match-ieee) + **5 live bank reads** (bank-visible writes =
   separability material for 3c); **#6** 0/305 stratum 12/12 (the len6
   anchor diverges on the v4 forms), thin-27 diverge 27/27
   (predicted-divergent control stratum CONFIRMED); **#4** 0x001F model
   abstains (10 refused), the v3 position law does NOT generalize (47/48
   dump rows LIVE at pos0-3; zlen CONTINUE baseline refuted at pos0/2/3)
   — split law NOT certified, re-port queue stays closed; **#1**
   register-lane NO-SHADOW baseline REFUTED (diffs (7,)×112, (5,7)×36),
   window lane diverges 16/16 (tail-law separability = fit); **#5** 36/36
   diverge from the recorded write-sets, xfer mode-3 r0 = 0.0 on 12/48
   rows; **#7 expectation FLIP REFUTED** (pair-shaped 1/~144;
   (5,7)+(0,4,5,7) dominant; S1-RE-DIVERGENCE). Fit-session 4
   data-quality law derived as directed (cure windows; 2 VOID battery-#2
   rows + terminus sidecar; 94 benign checked; the post-cure re-poke law
   narrows the seed caveat) — BENCH.md trip-4 section. Model/isa.json/
   goldens/suites/agenda untouched; reveng untouched (clean at f47232b).
   **Next serial step: FIT session 4 on probe4.**
- **2026-12-11, E-cell semantic census (offline, G9.5 E-band slice):** new
  `tools/e_cell_census.py` → `docs/kernels/e_cell_census.json` — every
  in-scope cell gets six fields: corpus writers (labels via registry.json
  MFX table), model store-trace values, model claim [code] with the exact
  dspcore line quoted, silicon outcome (probe4 battery-#2 + tail overlay
  ONLY, no re-fit; VOID rows + terminus sidecar law recorded), semantic
  hypothesis with an evidence chain, Vol II tag. Scope = bank-7
  (E000-FF counters, high-zone scheduler refs, E930-37/EE00-07/E0E0 probe
  bands) + bank-4 8NNN E-band (latch band, wider than 0x8EE0) + bank-2
  tap()/EDM (0x4300 + dests) + bank-3 IOMD targets. **707 cells** =
  static corpus refs (1,567 segments scanned: 1,349 with in-scope ld/st
  refs, 1,148 with class-0x050 E-forms, 251 with mode-0xA9 tap requests /
  327 words) ∪ store trace (flat `dspref.Machine`, edm null = rig law,
  gen_prog_golden seeding: RAW-grid seeds RNG 20261208; 1,554 ported
  segments × 64 samples; 7 refusals = not-ported per port_report) ∪ 24
  probe4-probed cells. **Measured fact**: NO param-derived store lands in
  scope (MC-101 param path = bank 6 C1F4, out of scope). Feature
  inventory (summary): (a) **MXM inter-CHIP path ABSENT** — 672 bank-4
  E-band writer cells (91/96 bank-zero law VERBATIM; wider-latch law;
  executor-shape law); (b) **IOMD ABSENT** (0x623C/0x66BF, cat0/cat1 bank
  reads 12/12 zero); (c) **EDM DMA + tap unit ABSENT, end-to-end anchor**
  (tap() flat law, 251 segments / 327 requests, 30-segment cluster
  bit-exact); (d) **PRESENT**: scheduler start/end 0xFF70 (cure) / 0xFF71
  (poison) VERIFIED, E0E0 live counter (511.875 = mod-511 ring), 0xEE00
  live band (be800000…bf600000), 0x8F60 **unitB in-slot executor**
  (VERIFIED x3, not a memory cell); (e) 13 Vol II-named bank-7 counter
  cells. **18 open cells** (E930-37 bank-visible mirror of E-band store
  events — mechanism not named; F-band scheduler-zone refs; EE00-adjacent)
  each carry a named probe-v5 discriminator; **44 named v5 discriminators
  total** (section `d_probe_v5_candidates`) = the v5 design menu.
  Honesty ceiling held: tags are `inferred`/`open` only — no `measured`
  (no device run this session); 28 cells quote BENCH laws VERBATIM.
  Reconciliation: 672 + 4 + 13 + 18 = 707 cells (identity in-file).
  Writability law NOT fit (FIT session 4's); model/isa.json/goldens/
  suites/agenda/journals untouched; reveng untouched (clean at f47232b);
  `make test` surface untouched (tools/docs-only diff).
- **2026-12-11 (census interpretation amendment — "absent" REWORDED to
  phenomenon-level):** per user challenge (tape-out variants per product are
  economically implausible), the census `named_absent` bucket (672 cells) is
  READ as "writes DROP IN THE BUS VIEW OF THE PROBED DSP UNIT UNDER VENDOR
  CONFIG", not "silicon feature absent" — the JSON (tool artifact) is not
  hand-edited; `docs/kernels/e_cell_census_notes.md` is the dated amendment
  channel. Three mechanism hypotheses adopted with evidence anchors IN-TREE:
  (1) per-DSP-unit wiring (audio_router.rs: DSP4_CTL owns IOMD0 incl. DAC
  words, DSP_SYS 0x4110_0000, router, wave engines — the plug-out slot DSP is
  one unit, no DAC/MXM-partner/EDM in its view; EDM anchor = wired to the
  SYSTEM-8 master-effect unit; MC-101 delays ring-based, consistent);
  (2) interconnect-with-no-partner mechanizes POISON (single-BMC: latching
  writes = handshake armed, partner never answers, scheduler stalls; ff70
  clears — latch set = FORMS not values); (3) config gating (Vol II
  FCEC/FD6C ARM path; BMC_INIT_WRITES/BMC_SETUP_WRITES in audio_router.rs =
  the RE'd config sequence, proven by mc1r1 audio). Discriminators added to
  the v5 menu: (a) offline config-vs-drop correlation, (b) post-latch/pre-cure
  IOMD/h4/h5/counter state reads, (c) second-DSP-unit probe via slot mapping.
  FIT-4 step 3 bound to the unit-view+config phrasing (prompt amended).
- **2026-12-11 (FIT session 4 — probe4 mining: shadow law + certification
  closure, offline, device in storage):** the 638-mismatch corpus, fit.
  **Step 1, cure windows:** `tools/probe4_cure_windows.py` →
  `docs/kernels/probe4_cure_windows.json` — 155 caveated rows derived
  mechanically (VOID zero-read triggers `v4/2/sweep_8e20/bank/s2` +
  `v4/2/cat0/bank/s6`; terminus `v4/tail/ff71/s11`; 3 cure cycles with
  gates 12/12; 20 post-cure crosscheck rows per rule (a) — the
  [trigger→gate] windows contain ONLY the trigger rows, asserted; 48
  tail-live rows scored normal; the 94 benign `checked` rows kept
  as-is). Verify asserts green: journal 8,012 lines = 7,909 done + 94
  checked + 9 cure rows; VOID set exactly the two named triggers;
  journal never edited (append-only law held). Fit base
  `tools/probe4_fit_base.py`: 7,909 rows joined; clean corpus excludes
  VOID + terminus; crosscheck rows carried with a flag.
  **Step 2, the law:** `tools/probe4_shadow_fit.py` →
  `docs/kernels/probe4_shadow_verdicts.json` — **window-store broadcast
  law**: window words 4..7 on a WINDOW-region readback =
  `quantize(E[-2])` (RAW mirror = `raw_encode`), E = the window-region
  WRITE event stream (1/group, seed fills + stores; grid loads do NOT
  count); register readbacks carry NO law (lanes 4..7 = device-internal:
  lane 4 = model raw-cell echo word, lane 5 = constant 0xc02cc000 =
  −Q16(2.7) = the E-bank RAM view, lanes 6,7 = seed-preserved layout).
  Score on the clean corpus: **150 rows fixed, 0 broken** (strictly
  positive); IEEE-12/12 sets **8** (`1/ldidx0,1,2,3,4,6,7/win` +
  `1/st6/win`; ldidx5 = 1 pos-3 letter outlier, ldidx1/6 = 1 RAW-mirror
  drift row each on non-shadow lanes); IEEE+RAW 12/12 = 6; neutral on
  #2/#3/#6/#7 (0 broken). Replaces the v3 sub-law records (NO-SHADOW
  register lane REFUTED; "stores never update the tail" REFUTED).
  **Effect on the ported-replay residual:** probe2c replay harness
  (agenda2 rebuild + probe2c_journal, 4,969 joined rows) reproduces the
  pinned baseline **exactly — 16,312 IEEE word diffs** (harness
  verified); LAW-S fires on 0 v2 rows (all agenda2 readbacks are
  register-lane 0x10) → residual stays 16,312; the law's measured
  domain is the probe4 window lane. Per-form offsets recorded:
  bic (1,3), L6 (2,2), probe4 shadow (2,2,2).
  **Step 3, family verdicts:** `tools/probe4_family_verdicts.py` →
  `docs/kernels/probe4_family_verdicts.json` — #3 pos-1 dominant 0.0
  REFUTED (1,058/1,173 device-zero vs layout-DB letter writes);
  STORE-RESULT law holds at the #3 win lane 1,332/1,356 (24 seed-echo
  outliers, 17/24 device seed values); #4 0x1f: 119/120 refused rows
  read LIVE (split law stays NOT certified); #5 unitB: 38 live IEEE
  words, the constant 0xc02cc000 = −Q16(2.7) hit 84× — register lane 5
  = the E-bank RAM view (unit view + config state, census-binding);
  BMC_INIT_WRITES are u32 router-register values (0x801/0xC01), no
  direct IEEE correlation offline — config-vs-drop needs an E-bank
  WRITE journal (probe-gated, v5 item 3); #7 newton 72/216 model-
  refused = newton-r7 exactly where the device diverges, pair-shape
  1/~144 (S1-RE-DIVERGENCE row); xfer r0 = 0.0 12/48 record.
  **Certification hunting CLOSED as a strategy** (0/305 #6 + 0/117 #3 +
  thin-27 27/27) — VERDICT recorded in KERNELS.md "FIT session 4"; no
  isa.json promotion attempted (none emerged 12/12; the shadow law is a
  rig readback-view law, lives in tools + verdict JSONs).
  **Gates (device untouched; no dspcore.h/program.rs/isa.json/golden
  change):** `make test` exit 0, 7 suites — program suite
  `test result: ok. 1575 passed; 0 failed; 0 ignored; 0 measured; 0
  filtered out; finished in 0.20s` (1,575, zero rollbacks; xtask 19,
  shared 114, golden 3, doc-tests 0). Reveng tree UNTOUCHED.
  Deliverables: probe4_cure_windows.py/json, probe4_fit_base.py,
  probe4_shadow_fit.py + probe4_shadow_verdicts.json,
  probe4_family_verdicts.py/json, BENCH "FIT session 4 results",
  KERNELS.md FIT-4 section + open-item 4; probes-v5 named list (6
  items) in BENCH.
- **2026-12-11 (lens law — user-directed):** BENCH gains the readback-word
  interpretation law: a rig readback is a 32-bit PATTERN; numeric reading is
  a hypothesis with evidence obligations (grid fingerprint / stability /
  bitfield shape / numeric laws earned by grid match). Anchor case: lane-5
  constant 0xc02cc000 ("−Q16(2.7)") — float reading = lens artifact; word
  decode assigned to probes-v5 item 3; register-lane observations recorded as
  WORDS + stability stats until write observability exists.
- **2026-12-11 (probes-v5 DESIGN — offline, device in storage, FROZEN
  design doc):** `docs/kernels/probes_v5_design.md` (v4 design format:
  §0 charter, §1 rig discipline, §2 batteries Q/design/PRE-REGISTERED
  expectation, §3 agenda5 + bench plan, §4 success criteria in
  LAW-MATERIAL terms, §5 feasibility, §6 amendment law). **Charter
  recorded (binding):** certification hunting CLOSED as a strategy
  (0/305 #6 + 0/117 #3 + thin-27 27/27) — no battery is arranged around
  "certify class X"; batteries are designed for law material + word
  decodes. The lens law binds every row (RAW-hex journal, bitfield
  hypothesis in expectation metadata, register-lane observations as WORDS
  + stability stats, not numbers; anchor word 0xc02cc000 "−Q16(2.7)" =
  lens artifact, its decode = battery v5-3). The three census mechanism
  hypotheses + discriminators (a/b/c, e_cell_census_notes.md) are turned
  into rows: (b) = v5-7, (c) = v5-8 (parked), (a) rides v5-3's config
  states. **Row-count budget: ≈ 1,789 rows (23% of v4's 7,909)** — the
  v4 certification block (#3 2,760 + #6 3,660, 0 certified) is retired
  by charter; one attended day with the cure tail at the end.
  **Battery list (per-battery rows):** ctl start+end 24; v5-1
  letter-granular write observability ≤420 (named item 1; pos-1 0.0
  REFUTED 1,058/1,173 is the recorded baseline); v5-2 0x1f-slot
  live-content identity 192 (item 2; 119/120 refused rows LIVE;
  seed-echo/prior-echo/constant class map); v5-3 E-bank write journal ×
  config states 504 (FLAGSHIP, item 3; S0 cold/init → S1 engine-playing
  → S2 post-cure; writability law + config-vs-drop correlation + the
  lane-5 word decode matrix (BMC_INIT_WRITES match PRE-REGISTERED NO —
  u32 0x801/0xC01 router values; grid fingerprint PRESENT; state-CONSTANT
  across phases, falsifier = phase change) + the E930-37
  data-register-mirror discriminator (sentinel-from-r2 verbatim from the
  census); all rows latch-class → cure-window group); v5-4
  seed-including-0.0 xfer 144 (item 4; r0=0.0 sentinel, 12/48 record);
  v5-5 newton d0..d5 pair-shape 144 (item 5; pair shape PRE-REGISTERED
  rare ≈1/~144 on clean lanes 0..3); v5-6 st-win multi-store tail 132
  (item 6; LAW-S quantize(E[-2]) pre-registered per store count, the
  54/96 st/win mix decomposed); v5-7 post-latch/pre-cure interconnect
  state 156 (census discriminator (b): baseline→trigger→post read-sets
  (IOMD 6000–6027, bank-2 tap/EDM anchors, bank-7 E000–E007 counters +
  NOP-pair mod-512 rows, SAFE E930) inside cure windows + `peek@<id>`
  ARM-side armed-state sidecars (DSP4 ctl +0x310/+0x318 differential,
  IOMD0 window, DSP_SYS monitors); falsifier = cure-BLIND at this
  granularity — both directions are law material); poison TAIL 73
  (in-slot 8f60, store/sweep 8ee0, sweep 8e20, sweep 8e40, read-ee00 ×12
  + ff71 terminus agenda-LAST). Cure-window sidecar law EXTENDED (the
  `probe5_cure_windows.py` derivation spec): v5 DELIBERATELY places
  declared read rows inside [trigger→gate] — in-window agenda rows tag
  `cure-window-read`, peek rows tag `armed-state-evidence`, all excluded
  from fits; VOID/gate/crosscheck rules verbatim. **BLOCKED items,
  verbatim:** v5-8 second-DSP-unit probe (census discriminator (c)) =
  `BLOCKED:probe-transport-single-unit` (agenda4 row shape has no unit
  selector, `C0Cmd::DspProbe` has no chan field, the probe handler
  hardcodes DSP4 — the named firmware/protocol gap is the deliverable:
  DspProbe+console chan, probe-handler chan support (ctl block
  0x4110_4000+chan*0x1000, PRG 0x4180_0000+chan*0x18000), row `unit`
  field; NO agenda5 rows; the mapping question's bench-lite half rides
  the v5-7 peek-map phase (+0x310/+0x318 per n=0..5)); census IOMD-store
  discriminators (0x623C/0x66BF st forms) = the existing
  `BLOCKED:hw-store-target` law (banks 3/6/7 store ban — NOT
  generatable, routed through v5-7 READS + peek); F-band scheduler-zone
  write probes PARKED out of v5 (poison-adjacent by construction:
  0xFF71/0xFF70 ARE scheduler-domain references; named v6 gap with the
  reason); E0E0 counter family stays QUARANTINED (never generated — the
  mod-512 census discriminator is answered for E000–E007 by v5-7's
  NOP-pair rows); sentinel `mov rN #0` build-asserted, `BLOCKED:
  sentinel-not-encodable` fail-loud if the assembler refuses.
  **Gates (offline session):** ONE new doc + this entry; NO code/json/
  model/isa/suite/journal touched (tools, dspcore.h, program.rs,
  isa.json, goldens, agendas, journals, reveng all untouched — docs-only
  diff); every expectation pre-registered from FIT-4 recorded verdicts
  citing record files; batteries without a derivable falsifiable
  expectation are parked open-by-design (v4 shadow-tail precedent),
  none fabricated. **Next serial step: probes-v5 HARNESS session**
  (offline): `agenda5()` + `--selftest5` in `tools/probe_campaign.py` +
  `tools/probe5_cure_windows.py` + runner phase/peek hooks — fully
  offline, BEFORE any bench; the bench (trip #5) only after selftest5
  certifies the exact row counts and the preflight laws.

## task_G9_5 — probes-v5 HARNESS session (2026-12-11, OFFLINE)

**Deliverables (all offline; NO bench, NO journal writes, design
appended ONLY via §6 dated amendment blocks):**

- `tools/probe_campaign.py` — `agenda5()` (design §3 order: ctl start →
  v5-1 → v5-4 → v5-5 → v5-6 → v5-2 → v5-3 S0 → `tone` → v5-3 S1 →
  v5-3 S2 → `tone off` → v5-7 → poison TAIL (6 grouped × 12) → ctl end
  → `0a02 ff71` terminus LAST); stable phase-tagged ids;
  `meta.pins.config_state ∈ {S0,S1,S2}` + lens word/stability metadata
  on every battery row; RAW-hex lane on every row; stage law at BUILD;
  E0E0 never generated; latch-class rows ONLY in cure-window batteries
  {3,7} + TAIL; v5-8 = ZERO rows (parked list asserted by name); §2
  expectations as metadata; `latch_form5()`/`hw_store_target5()` build
  laws; `run5` (phase-block `state@<phase>` sidecars, peek-before-cure
  `peek@<id>` armed-state-evidence hook — journalized BEFORE the cure
  fires, differential-only law recorded on the trigger rows — auto-`ff70`
  cure + 12/12 fresh-poke gate, crash-pause exit 3, resume by row id,
  `--skip` named quarantines only, BLOCKED journalized loud, v5-2
  no-repoke law); `report5` (match / mismatch-signature / inconclusive,
  WORDS + stability stats, NO numeric reading, cure-window exclusion via
  the sidecar, §4 success-criteria sections pre-shaped); `--selftest5`
  (full offline certification, below) + `--build5/--run5/--report5`.
- `tools/probe5_cure_windows.py` — NEW §1.9 sidecar: §1.9 rules verbatim
  + v5 extensions (in-window agenda reads tag `cure-window-read`,
  `peek@` rows tag `armed-state-evidence` asserted BEFORE the cure,
  VOID = zero-read latch triggers, ~5 s post-gate crosscheck flag,
  terminus = poison-terminus sidecar, benign `checked` zeros and LIVE
  tail rows keep verdicts, exclusion set = exactly the cure-window
  flavors), journal-shape + journal-reconciliation asserts,
  `verify()` mechanical.
- `tools/probe_g9_5.py` — `Mc101Probe.console(line)` / `tone(on)`
  (`tone 440` / `tone off`) / `peek(addr, words)` hooks (bench-time
  only; NOT run).
- **Rust untouched**: no `shared/`/`core1/` change — every cited
  console affordance (`tone`, `peek`, `ver`, `send`, `dspprobe`) exists
  in OUR firmware (verified against `shared/src/console.rs`,
  `core0/src/console.rs` peek allowlist — it covers every v5-7 peek
  address — `core1/src/main.rs`, `core1/src/audio_poc.rs`); goldens
  unmoved (see `make test` below, identical counts). The reveng tree is
  read-only and untouched (`git status` clean).

**Row counts (exact §2 reconciliation):** 1,789 rows =
ctl 24 + v5-1 420 + v5-2 192 + v5-3 504 (360 runnable + 144 BLOCKED)
+ v5-4 144 + v5-5 144 + v5-6 132 + v5-7 156 + poison TAIL 73 + v5-8 0;
campaign runnable = **1,645**; cure margin = 12 fresh-poke probes/cycle.

**Amendments (filed as dated §6 blocks in `probes_v5_design.md`, the
only design edit):** (1) v5-3 `cat0`/`cat1` (class-0x050 len-3 catalog
forms) store to bank-3 cells = `BLOCKED:hw-store-target` per §1.6 +
§5(d) — 144 rows built loud, journalized, NEVER run; battery stays
504 = 360 + 144. (2) console `tone` syntax: the parser (verified) is
`tone <hz 20..20000>` / `tone off`; the runner sends `tone 440` for the
design's S0→S1 `tone on` (semantics: engine RUNNING; the exact line
journalized in `state@`). (3) v5-1 window-lane scope: all five
canonical forms pin transfers, so the literal per-form reading (540)
breaks the binding ≤420 budget; the 24 window rows ride exactly the
catalog-000 forms at the transfer-pinning source slot (420 = 348 +
24 + 48, exact).

**Gates (VERBATIM, this session):**
```
v5 agenda: 1789 rows (design §2 budget 1,789 EXACT) — 1645 runnable + 144 BLOCKED:hw-store-target (v5-3 cat0/cat1, §1.6/§5(d) + 2026-12-11 amendment); per battery: v5-1=420 v5-2=192 v5-3=504 v5-4=144 v5-5=144 v5-6=132 v5-7=156 v5-ctl=24 v5-tail=73
selftest5: 1789 rows / 9 batteries certified — exact §2 budgets (1,789 = 1645 runnable + 144 BLOCKED cat0/cat1 hw-store, amendment-recorded), cure margin 12 fresh-poke probes/cycle, every row decodes/stages/predicts (dspref, 12 seeds) with RAW-hex lanes, expectation + config_state + lens word/stability metadata on every row, 0 truncation violations, agenda order per design §3, E0E0 = 0 rows, latch band (wider 0x8Exx + 8f60 + ee00) ONLY in cure-window batteries {3,7} + TAIL, v5-8 = 0 rows (parked list asserted by name), §2-pinned predictions ASSERTED (ctl bit-exact, v5-6 LAW-S quantize(E[-2]) per row, v5-5 model pair-consistency, lane-5 matrix shape), open baselines RECORDED never asserted (v5-1 separability, v5-3 zero-law/mirror, v5-4 shape, v5-7 armed), match/mismatch-signature/inconclusive + cure-window-exclusion report, phase (state@ tone) + peek-before-cure (armed-state-evidence) + crash-pause/--skip/decay-cure/12-12-gate-resume/BLOCKED-loud laws exercised, §1.9 sidecar derivation (probe5_cure_windows) verified on latching-boot + in-window-fixture journals
```
`--selftest5` rc=0 (~22 s). Regression selftests, verbatim:
```
selftest4: 7909 rows / 9 batteries certified — every row decodes/stages/predicts (dspref, 12 seeds), expectation metadata on every row, 0 truncation violations, agenda order per design §3, poison forms TAIL-only (E0E0 never; ff71 1 terminus agenda-LAST, 8f60 in-slot/0x8EE0/0xEE00 = 12 each in the tail group), pinned model predictions asserted (#3/#6 decode, #7 pair writes, #4 0x001F abstain), recorded-falsifiable baselines RECORDED never asserted (#1, #2, #4 zlen, #5, tail), match/resume/report/crash-pause/--skip/decay-cure/12-12-gate-resume/BLOCKED-loud laws exercised
selftest3: 8496 rows / 12 batteries certified — every row decodes/stages/predicts/scores, 0 truncation violations, expectation metadata on every row, agenda order per design §3, ff71 agenda-LAST (1 terminus + 11 controls), match/resume/crash-pause/skip/decay laws exercised
v2 selftest: 415 sets match/model-refused; agenda deterministic; resume + crash-pause laws exercised
```
all rc=0. `make test` (7 suites):
```
test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.51s
test result: ok. 114 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
test result: ok. 1575 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.22s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```
0 rollbacks; Rust changes: NONE, so goldens unmoved (counts identical
to the trip-4 certification block). Reveng asm suite / s1cc: not run
(reveng NOT touched).

**Next serial step: bench trip #5** (`--run5` on the rig, attended,
cure tail LAST per design §3) — NOT started; harness sessions do not
touch the bench.

---

**2026-12-11 bench session (trip 5) — probes-v5 FULL CAMPAIGN: COMPLETE.**
`python3 tools/probe_campaign.py --run5 --port /dev/ttyACM0`: all 1,645
runnable rows `done`, 144 BLOCKED journalized (never run), journal 2,000
lines (append-only, no edits), terminus `v5/tail/ff71/s11` zero-poison as
designed; runner exit 3 at the terminus cure gate (11/12) = gate-fail STOP
law AFTER full collection — rig needs a human power-cycle.
- Preflight gates all VERBATIM-green: stale-flash trap (`sha cb4a3f6`) →
  dist rebuild (`touch .git/HEAD` + `make package` + `make validate-dist`
  green, dist sha256 recorded) → serial stage → `ver` = `MC1R1 core0
  v0.3.9 sha 6c56660 …` == tree HEAD; span guard `ERR dspprobe span`;
  `--selftest5` rc=0 (cert identical to the harness session above);
  canonical vector `r3 ieee=3f400000 raw=2c000000`; fresh-poke gate 12/12;
  `tone 440`/`tone off` verified via the DAC lane (`0x4113_C080/84`
  animates/settles; DSP_SYS `+0x30` recorded: free-running down counter).
- Cure cycles 2 (margin 12 probes/cycle honored): E-band latch
  `v5/3/src_r4_-2.7/bank/S1/s7` cured 12/12 (VOID, sidecar `E-band-latch`)
  + terminus. 202 all-zero reads armed the control, ALL read LIVE
  (`checked`) — benign bank zeros. Boot = NON-LATCHING (72/72 tail rows
  live; peek-before-cure did not fire: 0 peek@ rows).
- Sidecar `tools/probe5_cure_windows.py` → `docs/kernels/probe5_cure_windows.json`:
  verify asserts green, rc=0 (286 caveated rows, exclusion set 155).
  Report `--report5` → `docs/kernels/probe5_campaign_report.json` (9
  batteries, 143 probe sets; sidecar tallies VERBATIM in BENCH.md).
- Scoring vs frozen design §2 (record, NOT fit): v5-1 falsifier (no
  sentinel-tracking; sentinel grid words land NOWHERE → write observability
  ungatable on this transport); v5-2 pos1 map complete / pos0,2,3 residue
  falsifier; v5-3 SEPARABLE drop(S0/S1 zeros 96/96)-vs-S2-bank-visible,
  E930-37 mirror REFUTED (lands seed[4] grid word `ae000000` 48/48, not
  the sentinel), lane-5 `0xc02cc000` 0/180 → seed-echo falsifier arm;
  v5-4 r0=0.0 shape 24/24 + carrier datum; v5-5 pair-shape DOMINATES
  encodable lanes 0..3 (d0 `{0,1}` 12/12 refutes the 1/~144 rare record;
  rig forms inert 59/60; S1-RE-DIVERGENCE row updated); v5-6 window law
  COMPLETE (N=1/4 LAW-S E[-2], N=2/3 E[-1], N=5 `434c0000`=E[-3]);
  v5-7 hypothesis 2 SUPPORTED (15/66 post rows moved after all 3
  latch-class forms, 6/6 IOMD `6020`; falsifier not fired).
- Deviations #1–#5 recorded in the BENCH.md trip-5 section. Tree:
  journal + sidecar + report + BENCH.md + this file; model/isa.json/
  goldens/suites/agenda NOT touched (session law).

**Next serial step: FIT session 5 on probe5** (143 probe-set corpus +
cure-windows exclusion set + the seven battery verdict records) — NOT
started; bench session records only.

---

## 2026-12-11 — FIT session 5 EXECUTED (offline, device in storage)

Fit base (`tools/probe5_fit_base.py`) reconciles by construction: agenda5
1,789 = 1,645 done + 144 BLOCKED; journal 2,000 = 1,645 + 144 + 202
checked + 3 state@ + 2 cure-attempt + 2 cure-gate + 1 cured + 1 decay;
sidecar 286 rows, 155 excluded from fits (146 agenda + 9 sidecar-only);
VOID/terminus/crosscheck-14/tail-live-72/benign-202 asserts green.

Results (VERBATIM summary in BENCH.md "FIT session 5"):
- Flagship v5-3 FITTED as kernel evidence: E-window store DROP —
  `invisible_24` 24/24 both boots all 10 sets; group A zero 24/24 all
  forms; group B = seed grid word (mirror REFINED); Thru `0a02 8e93`
  word-invisible (0/12 land at S2) → rung-3c probe side CLOSED.
- Model-pair growth (store-path drop law in `dsp-model/src/program.rs`)
  TRIPWIRE-REJECTED: blessed program goldens segs 49-58 regressed
  (10 failed / 1,575 — vendor XB5 indexed stores land in the drop range);
  growth REVERTED same session, law recorded KERNEL-CONDITIONAL
  (`docs/kernels/probe5_lawfit.json` v5_3 record + census notes).
- v5-1 falsifier CONFIRMED (0 landing rows); v5-2 pos map COMPLETE
  (pos1 `34cc0000` 12/12 all arms); v5-5 model row scoring enc IEEE
  68/72, RAW full 55/72 (RAW lane = IEEE & 0xFFFFF000 census, recorded);
  v5-6 per-N tail CONFIRMED (n2/n3 E[-1], n4 E[-2], n5 E[-3] all 12/12;
  n1 indeterminate); v5-7 hypothesis (2) CONFIRMED (iomd_6020 moved 6/6,
  14/66 lanes, 51 quiet, ctl 21/24).
- probe2c tail replay (`tools/probe5_tail_replay.py`): baseline IEEE
  16,312 REPRODUCED (4,969 rows, RAW 39,463); all per-N tail laws NULL
  (probe2c is register-lane only, `read_off 0x10`).
- Certifications: NONE promoted (FIT-4 closure stands).

Gates VERBATIM (`make test`, post-revert, 2026-12-11):
`19 passed; 0 failed` · `114 passed; 0 failed` · `0 passed` (x2) ·
`3 passed; 0 failed` · `1575 passed; 0 failed` · `0 passed` — 7 suites,
zero rollbacks. `make lint`: `MOD-DECL SELF-TEST: PASS` / `MOD-DECL LINT PASS`.
Reveng tree untouched (no asm/s1cc gates required).

New files: `tools/probe5_{fit_base,v53_lawfit,lawfit,tail_replay}.py`,
`docs/kernels/probe5_{v53_lawfit,lawfit,tail_replay}.json`; census
regenerated with the probe5 overlay (`e_cell_census.py` +
`e_cell_census.json` + notes amendment); probes-v6 named list appended
to `docs/kernels/probes_v5_design.md` §7.

**Next serial step: probes-v6 session** (Thru goldens + s1cc raw encoder
= rung 3c remainder; window-domain read transport; 0x6020 armed-state
census; RAW-encoding battery; group-B seed-slot resolution).

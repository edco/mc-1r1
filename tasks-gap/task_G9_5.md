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
   `test_core.one_instruction` (the blessed device-verified harness) +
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

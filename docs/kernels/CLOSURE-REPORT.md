# MC-101 ISA Model — Corpus-Adequacy Closure Report (P8-KC2, iteration 14)

Anchors: mc-1r1 (this commit) | roland-plugout-reveng `447ac76` |
isa_sha `a624f33b5c42d382` (UNCHANGED all window — zero isa.json touches)
| journal 10,284 rows (unchanged) | quarantine 40 | lattice 86/1,173,744
(5 locked / 4 open, joint_iter10).

Machine records cited (not re-derived): `p8_kc1_verdict.json`,
`kernel_compile_census.json` (regenerated post-closure),
`structural_segs.json`, `stub_port_report.json`, `p8_lt1_verdict.json`,
`quarantine_triage.json`, `p6_q7_verdict.json`, `p8_kc2_verdict.json`.

## 1. The closure case (Track 1)

P8-KC1 established the kernel-compile baseline: 1,560 / 1,567 loader
segments replayed bit-exact against the device-verified vendor C core
(NSAMPLES=64), modeled-vs-replayed divergent cells = 0, with 7 segments
structurally rejected by the core at the `0x001F` barrier
(segs 1,2,3,4,25,28,42).

Iteration 14 closed the structural residue (Track 3, zero bench):

- The 7 rejects split into **16 dispatch stubs** at the `0x001F`
  sub-program delimiters (loader delimiter law: 1-word barrier; core
  walk desync: reads a 31-word class-0 header there — the recorded
  dispatch boundary in `structural_segs.json`).
- Every stub was adjudicated on the core: **7 of 7 segments
  stub-replayable** (every stub core-decodable + core-runnable).
- Every stub was ported through the rig pipeline (kernel transcription +
  64-sample vendor-core golden + replay test): **13 of 16 stubs ported
  bit-exact green, 0 rolled back, 3 refused** (the seg4/28/42 clearing
  stubs carry immediates 768.0 / 640.0 beyond the RAW-grid maximum
  511.9999990463257 — a recorded model-representation gap, not a law
  gap; the audio programs of all three segments replay green as stub 1).
- Regenerated census: **1,567 / 1,567 segments replay bit-exact,
  0 structural rejects, 0 divergent cells over 93 opcode families
  (sum recomputed = 0)**.
- Golden protocol: 13 NEW goldens at NSAMPLES=64 (the 7 segments had no
  baseline — attribution: new coverage on previously
  structurally-rejected segments); the 1,560 existing goldens are
  untouched; full replay suite (`make test`) green; promote-gate PASS,
  partition full 0 violations.

### Adequacy statement (precise)

**The ISA model + toolchain reproduce the device-verified vendor C core
cell-for-cell across the entire replayable corpus (1,567/1,567
segments, 93 opcode families, NSAMPLES=64) — a model-vs-core
consistency claim, weighted by corpus frequency, over goldens that
derive from that same core.**

This is **not** a claim that MC-101 semantics are fully known. The
goldens are core-derived: the loop certifies that the model, the
assembler, the decode grammar, and the transcription toolchain agree
with the core that was itself device-verified — everywhere the corpus
exercises them. What it does NOT certify: behaviors the corpus never
exercises (the frequency-weighted caveat), and the semantics of the
residual open set below, which replay cannot discriminate.

## 2. The residual open set (with probeability classes)

| residue | size | probeability |
|---|---|---|
| Lattice datapath axes: accumulator, adder_bypass_single_product, round_flag_scope, unrounded_mode | 4 axes, 86 / 1,173,744 survivors (6.43 bits) | **construction-plateau**: the solver menu's last discriminator (`mac_tie_neg_even_nr`, 0.22 bits) is UNBUILDABLE on the probeable templates (staged-I site inert on every `mac_p1p2wp2c3` instance, `sel stg=False` + render responsiveness 0/2); the 2 A-op menu items have no solver-visible arm (the add point is the iter-9 writeback-fork construction, journal-dest non-reproducible 0x00000000 vs 0xAFFF0000, bridge aop-excluded; the mul point is bridge-unrouted). Closing the axes requires new construction domains — mac law grids, FROZEN (§4) |
| Quarantine | 40 (a=2 word-identity: absxi, frexp1 — permanently blocked; b=0; c=38 needs-bench: 36 mac dest-alias twins FROZEN + nop3/tnop template extensions) | class-(c) probeable in principle; the mac portion is frozen by the P6-Q7 stagnation trigger (no replay divergence implicates a mac family) |
| Structural stub cores | 3 refused stub cores (seg4/28/42 stub 0, imm 768.0/640.0 beyond the RAW grid) | model-interpreter representation gap; recorded. The 9 dispatched housekeeping stubs + 4 audio stub 0s replay green; the concatenated-program semantics stay structurally unrunnable by the core (that is the dispatch law, not a gap) |
| Mac law-layer gaps (LSB-leak / alias / fit tiers; P6-MACP10..Q7 records) | recorded grids (e.g. G-LSB2 25/108, G-FIT3 1/54) | **replay-undiscriminated**: 0 divergent cells does NOT clear them — the staging floor (19 of 888 ld-carrier value-NEQ) masks LSB-tier effects; clearing them needs the frozen mac law grids |
| 16 trailing-C classes | recorded | out of scope (iteration brief) |
| wc1 (0x2a0,9) value-level cert | 1 | RECORD-ONLY (manager ruling 2026-12-14): shipping requires a fresh pre-registered cert window |

## 3. Determinism budget (Track 4, recorded)

From the Q7 machine tables (no bench): NO-ld tier value-NEQ **0 of 24**
(wc1 full-dump isolation grid); ld-carrier tier value-NEQ **19 of 888**
(all attributed to staging nondeterminism). This is the per-construction
budget for any future cert window.

## 4. Protocol state at closure

- mac-family law grids FROZEN (P6-Q7 stagnation trigger, ratified at the
  P8-KC1 audit): 0 grids run this window; no unfreeze proposed (no
  replay divergence implicates a mac family).
- Lattice datapath bench-scope grant (manager 2026-12-14) executed as
  P8-LT1: solver-recommended agenda fully adjudicated at the
  construction tier (3/3 refusals recorded, 0 bench rows, gates passed
  at the pre-registration wording — G-LT1-AXIS = RECORDED NOT RUN).
- Value-level G-DET stays PRIMARY (base-row semantics); pair view
  recorded; never retroactive. ALL-ONES recorded, never gated.
- Promote-gate PASS (partition full 0 violations); golden replay suite
  green at 1,567/1,567; journal 10,284 rows, 0 new dups; zero isa.json
  touches (isa_sha unchanged); citation self-check: 21 strings,
  0 phantom tokens (`p8_kc2_verdict.json`).

## 5. Closure position

The loop's stop condition fired on the closure branch at P8-KC1 and the
last substantive bench frontier is now machine-closed: the replay
census is saturated (1,567/1,567, 0 divergences), the structural
residue is cleared to 3 recorded representation gaps, and the lattice
residue is a construction-domain boundary behind the mac freeze. Every
remaining open item is either frozen-by-ruling, structurally blocked
(word-identity collisions, RAW-grid-bounded imm), or outside
certification scope (16 trailing-C classes). **The corpus-adequacy case
is complete at artifact level; the manager rules on closure.**

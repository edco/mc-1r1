# NEXT-OP-6 — iteration 9 handoff (seeded 2026-12-13 from P6-MACP8 + the fresh cohort)

Seeded at mc-1r1 HEAD 64f230c / reveng HEAD a6519a1 (clean trees).

Loop: `docs/OPCODE-TO-EVIDENCE-PLAYBOOK.md` (governing; the 2026-12-13
bench addendum binding: agendas sized by INFORMATION VALUE, probe
count NOT rationed, recovery registry cures). Data:
`docs/kernels/softop_cohort.json` (verify fresh, never inherit),
`docs/kernels/p6_macp8_verdict.json` (the 3-item `next`),
`docs/kernels/p6_macp8_c0ylaw.json` (the fitted c0y law + prediction
record), `traces/joint_iter8.csv` (354 vectors; joint class **8
profiles**, 354/354 bit-exact), `docs/kernels/probe_journal.jsonl`
(4,051 rows).

## 0. State this window left behind (the two big results)

(a) **mac_p1p2c0y is MEASURED** (3,674 ops promoted via the full
protocol, 2026-12-13): dest law **dest = -(r2 + 2^-8) + r1*Y** (RAW
domain, additive -2^-8 atom; G1 11/11 + G2 16/16 + 28/28 determinism,
window record in the verdict JSON). The p7 plane-poke row (P =
1+2^-23 -> dest +8.0 plane-echo rewrite) is the ONE recorded fork —
never fitted, never reproduced on the 2026-12-13 grid.

(b) **The lattice class is 8 profiles** (from 0 after iter-7):
LOCKED accumulator RelativeBase16Align{29, no sticky},
adder_bypass_single_product=true, mul 29x29, WritebackOnly,
WrapMagnitudeMod512, CanonicalPositiveZero. RESIDUAL: rounded_mode
2-way (RoundHalfToEven vs TruncateTowardZero), one_minus_y 4-way,
unrounded_mode UNEXERCISED. The tie split lives ONLY in pure
products: the aligning adder shaves 0.5-LSB tails on ADD-form ties
(103/104 branch projection; sole diverge tie_pure_neg cc4).

## 1. §1 — close the lattice residual (ONE small window)

1. Re-pin from the 8-profile class:
   `cd dsp-model && cargo build --release --target x86_64-unknown-linux-gnu`
   then `./target/x86_64-unknown-linux-gnu/release/dsp-profile-solver
   traces/joint_iter8.csv --probe-dests <points.csv>` — note (2026-12-13,
   manager): the workspace target dir is `mc-1r1/target/`, so run the solver
   binary from the `mc-1r1` root (verified live: 354/354, 8 profiles). The
   banks
   already carry pure-product tie splitters (`mul_pure_tie_odd/even/
   odd_neg`: 2^-19 * 3*2^18/2^32 = 1.5 LSB odd, 5/2^18 -> 2.5 LSB
   even, adder bypass) + wrap 600/512 + adder-bypass LSB splits.
   1.5-LSB odd decides ToEven (-> 2.0) vs Truncate (-> 1.0): ONE
   benched row closes rounded_mode.
2. one_minus_y: pin the omy splitter rows (omy_* bank entries) from
   the class; bench the discriminating subset.
3. unrounded_mode: ONE `round=false` row (flag scope is
   WritebackOnly; the unrounded datapath path is unexercised, not
   exotic — pick the class's top `nr`-tagged recommendation).
4. Pre-register (generator docstring, BEFORE the first bench call),
   validation slice first, preflight `tools/recover.py`, determinism
   repeats on every ld-carrying probe. ONE window.

## 2. §2 — cond family promotion (7,126 ops) — runs AFTER §1

k0 54/54 + k2 24/24 (iter-7) + k1 dest-in-class 26/26 + branch
projection 103/104 (iter-8, vs the surviving class) is the promotion
evidence. **Ordering law: the §1 window closes rounded_mode (2->1)
and collapses the class; the sole projection diverge (tie_pure_neg
cc4) sits exactly on the tie behavior that row adjudicates.
RE-PIN and RE-RUN the k1 dest + branch projections against the
FINAL closed class before the promotion protocol — promotion
evidence must be against the final class, never the seed one.
If the closed class projects 104/104, the diverge is RESOLVED, not
recorded around.** Then: run the FULL protocol (roundtrip census
byte-identical, partition selftest, collisions, asm suite, `make
test`, golden zero-diff quarantine-off, canonical 64 samples - the
macp8 lesson) and register the cond mnemonics in SANCTIONED_MNEMONICS
with the dated probe tag. Record the tie_pure_neg cc4 history in the
isa.json evidence note.

## 3. §3 — p7 row adjudication (one idempotent repeat)

Re-stage the exact p7 construction (P = 1+2^-23) and re-bench: the
id-skip rule keeps the journal append-only (a re-run is a fresh
unique id). Reproduces -> it is a term in the c0y law (refit
required); does not -> recorded bench-noise fork, close it.

## 4. §4 — district harvest via the sequence-store channel (the open door)

The channel (class 0x60 len-5 prefix + NOP, tuple rule, mac decode
invariant) took c0y from opaque to PROMOTED in one iteration. The
remaining fed-cell families of the p1p2 district are the highest
unexploited mass in the program (cohort-fresh counts, verify):
**c3r 773, c1 450, wp2c0y 552** (+ per-variant `store_to_cell`
counts from `docs/kernels/bank_feeds.json` for any other fed-cell
variant the census shows).

Method, per family (the c0y pipeline is the template -
`tools/gen_probe_macp8.py` + `tools/fit_c0y_law.py`):
1. ZERO-BENCH first: fed-cell + constructibility census for the
   variant (does a class-0x60 sequence stage ITS fed cell at the
   exact tuple? mac decode invariant?); non-constructible =
   recorded, zero cost.
2. Stage the plane + the j1-j4-style grids (law grid, plane grid,
   history grid - the r2 store-back term is a CHANNEL property,
   expect it on every fed-cell family); pre-register the c0y law
   family as the prior shape (`-(cell + atom) + X*Y`) with
   discriminating points, fit OFFLINE, then grids.
3. Promotion per the full protocol on a bit-exact fit (family-split
   rule; c3r is the r-suffix family - its law interacts with the
   coefficient-SOURCE finding; keep the round question in the
   lattice, do not re-open it at dest).

## 5. Standing constraints (binding)

- **Commit-per-window:** every campaign ends with a commit in EVERY
  touched repo (mc-1r1 AND roland-plugout-reveng); a promoted
  isa.json / dirty tree at session end is the retro-doc failure
  mode (macp8 precedent: left uncommitted, claimed as convention —
  the convention is the commit).

- Journal `docs/kernels/probe_journal.jsonl` APPEND-ONLY (4,051 rows
  post-macp8); probe ids unique, id-skip = idempotent re-run.
- Pre-register every prediction (generator docstring / agenda `pred`)
  BEFORE the first bench call; predictions for lattice-pinned rows
  come from the SURVIVING CLASS (`--probe-dests`), never shopped
  after the fact; mismatches recorded + fitted offline, never patched.
- Lattice/fit match = law-fit, never understanding; silicon
  assumptions carry VERIFY-ON-SILICON.
- Cohort/census claims recomputed fresh, never quoted from a brief.
- ALL-ONES probes: recorded, never gated. Determinism repeat controls
  mandatory on ld-carrying constructions.
- Acceptance/gate records adjudicate against the (addr,@slot) TUPLE
  of the rendered store; tuple-miss = declared fork, never a re-read
  acceptance.
- Crashes: journal `crash` -> recovery -> continue only if healed;
  preflight `tools/recover.py` before the first live probe.
- Promotion ONLY via the full protocol; family-split promotion is the
  rule; a pre-registered gate's failure is a RESULT.
- Docs append-only with dated addenda (execute-then-append).
- The 3,099 mac_p1wc2r/wc3r partition violations are the 2026-12-12
  class-floor lift, OUT OF SCOPE here — do not treat them as this
  campaign's regression.

---

## 6. Correction 2026-12-13 (append-only, from PROCESS-REVIEW-1 M1/M2 — READ BEFORE EXECUTING §4)

- **§0(a) & §4 motivating clause corrected (M1):** `mac_p1p2c0y`'s `-2^-8`
  term is NOT a silicon offset atom and was NOT unlocked by the sequence-store
  channel — it is `raw_value(0xA010 << 16) = -2^-8`, the template's own 16-bit
  `W` immediate (`#raw.a010@0:16`), which `gen_probe_macp2._imm_val` previously
  decoded without `<< (32 - width)`. Decoding `(Y, W)` from slot-array bytes
  fits **336/337** `c0y` journal rows (including **24/24 `a1` `W`-sweep rows**
  across 6 distinct `W` values) to **`rD = rX*Y + Z + W`** (`Z = -r2`, no
  bank-cell plane; `j3/b` no-prefix == `j3/a` == `0xC7010000`). The `measured`
  status stands; `isa.json` and `ISA-GAPS.md` carry the dated correction.
- **Revised §4 ordering:** Before staging sequence-store prefixes for
  `c3r`/`c1`/`wp2c0y`, **re-fit existing journal rows OFFLINE** using
  `tools/probe_lib/numfmt.py` (`decode_raw_imm` / `extract_slot_imms`). Only
  invoke the class-`0x60` sequence-store channel for variants whose dest
  demonstrably depends on a fed bank cell.
- **New tooling live for iteration 9:** `tools/probe_lib/` (cross-locked
  `raw_encode`, fixed `decode_raw_imm`, cached 64K `Construct` sweep, fixed
  `dmap`), `tools/run_window.py` (`prepare` -> `execute`), `tools/promote_gate.py`
  (~25–30 s full protocol), `tools/refresh_corpus.py`, `tools/validate_journal.py`,
  `tools/render_window_docs.py`.

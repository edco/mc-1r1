# NEXT-OP-6 — iteration 9 handoff (seeded 2026-12-13 from P6-MACP8 + the fresh cohort)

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
   traces/joint_iter8.csv --probe-dests <points.csv>` — the banks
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

## 2. §2 — cond family promotion (7,126 ops)

k0 54/54 + k2 24/24 (iter-7) + k1 dest-in-class 26/26 + branch
projection 103/104 (iter-8, vs the surviving class) is the promotion
evidence. Run the FULL protocol (roundtrip census byte-identical,
partition selftest, collisions, asm suite, `make test`, golden
zero-diff quarantine-off) and register the cond mnemonics in
SANCTIONED_MNEMONICS with the dated probe tag. Record the
tie_pure_neg cc4 diverge in the isa.json evidence note.

## 3. §3 — p7 row adjudication (one idempotent repeat)

Re-stage the exact p7 construction (P = 1+2^-23) and re-bench: the
id-skip rule keeps the journal append-only (a re-run is a fresh
unique id). Reproduces -> it is a term in the c0y law (refit
required); does not -> recorded bench-noise fork, close it.

## 4. Standing constraints (binding, unchanged)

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

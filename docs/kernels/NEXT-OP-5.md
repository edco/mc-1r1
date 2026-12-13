# NEXT-OP-5 — iteration 8 handoff (seeded 2026-12-13 from P6-MACP7 + the fresh cohort)

Loop: `docs/OPCODE-TO-EVIDENCE-PLAYBOOK.md` (governing; the 2026-12-13
bench addendum binding: agendas sized by INFORMATION VALUE, probe
count NOT rationed, recovery registry cures). Data:
`docs/kernels/softop_cohort.json` (verify fresh, never inherit — the
7,126 cond / 3,674 c0y figures below are THIS-cycle claims to
re-derive), `docs/kernels/p6_macp7_verdict.json` (the 3-item `next`),
`docs/kernels/p6_macp7_seqst_search.json` (the constructibility record:
88 valid sequence-store forms, class 0x60 len 5),
`traces/joint_iter8.csv` (328 vectors; joint class **0** — closest
near-miss 4/328), `docs/kernels/probe_journal.jsonl` (3,935 rows).

## 0. State this window left behind (the two big results)

(a) **c0y is CHANNEL-OPEN** (Track A, pre-registered branch (a)): a
constructed `st rV, [addr]@slot` prefix word (class 0x60 measured,
len 5) stages the fed cell at the exact (addr,@slot) tuple; the dest
moves with the staged plane. The j4 12-seed law grid is benched
(staged "f"/"z" imm patterns, plane r3 = 1.0) — the FIT is the next
task. Two known fit subtleties: the dest collapses to 2 unique words
over the 11-plane grid (quantization through the slot path), and the
j2 history grid moved 4/4 (the store-back r2 term is live at the cell;
staged value wins for staged rows — the law must encode both).

(b) **cond family flag law is bit-exact** (k0 54/54, k2 24/24):
conds 4g+0..3 = !Z/!N/!V/(N|Z) of the setflags'd unit result, group
via X = g+8, constants 0111 (0..3) / true (24..31), `!cc` negation.
The family's promotion gate failed ONLY on the k1 dest-bucket arm:
the device WRITEBACK WRAPS at |result| > 511.999 (300x2 -> -88,
256x2 -> 0: magnitude mod 512, sign kept = the measured A-op law,
spec §8) — the swept lattice has no wrap accumulator, so the joint
class is EMPTY (18,018 -> 0). The flag law tracks the WRAPPED result
(sat_edge Z TRUE) — flags are post-wrap.

## 1. §1 — close the datapath axis, then re-pin and re-gate cond

1. Solver (dsp-model): add accumulator writeback **WrapModulo512
   (sign kept)** to the accumulator axis (mirror the A-op wrap:
   magnitude mod 512, sign kept; zero -> +0), and pin the
   lsb_plus writeback ROUNDING DIRECTION (near-miss #1-4 all
   TruncateTowardZero at the accumulator + the writeback grid; the
   device word decides — read the lsb_plus journal row: dest raw
   0x30000000-family = truncation evidence; verify from journal,
   never re-bench what the journal answers).
2. Re-sweep `traces/joint_iter8.csv` (328 vectors incl. the 14 k1
   dest rows). Expect a NONEMPTY class (the wrap arm). Re-pin
   predictions from it via
   `dsp-profile-solver --probe-dests` (host-target binary; build with
   `--target x86_64-unknown-linux-gnu`), then extend
   `tools/gen_probe_macp7.py --k1points` with points that split the
   REMAINING axes (use the recommendation section).
3. Promotion gate for the cond family (pre-registered, family-split
   promotion is the rule): k0/k2 stay 100% (the law is measured); k1
   dest-in-class + branch projection both 100% against the NEW class
   => the cond family's floor (cohort-fresh count, re-derived) joins
   the EXACT tier (measured -> exact). Promotion of ISA-table facts
   ONLY via the full protocol (census 1,561 byte-identical, partition
   selftest, collisions, asm suite, `make test`, golden zero-diff
   quarantine-off). This window added NO isa.json facts (law evidence
   lives in docs + verdict JSONs).
4. ALL-ONES rows recorded, never gated; determinism repeats
   mandatory on ld-carrying constructions.

## 2. §2 — c0y law fit + the family floor (3,674 ops, cohort-fresh)

1. FIT the c0y dest law from the journal OFFLINE (zero bench): the
   j4 rows (12 seeds x {f, z} imm patterns at plane 1.0, staged
   template = 0x60 prefix + NOP + mac word) + the j1 plane grid +
   the j2 history grid + j3/b baseline. Candidate atoms (mac_struct
   ((0,1),(1,1),(2,-1),(0,1)) + co `ld r6,[0012]@2`): r0, r1, -r2,
   the loaded r6 (staged plane), staged (Y, C) imms; law = f32-chain
   vs single-round exact (the macph b4/c3 fit machinery in
   `tools/gen_probe_macph5.py`).
2. PLANE-QUANTIZATION GRID (bench, pre-registered): staged cell value
   over the LSB/tie grid at fixed operands -> the written-word of the
   staged cell vs the dest contribution (models the 2-unique
   collapse; predictions: dest = law(staged value) once the law is
   fitted — pin from the fit, record the quantization quantum).
3. HISTORY/STAGE INTERACTION grid (bench): plane P x r2 H cross over
   the small grid (4x4), predictions from the fitted law (both terms
   enter at specific operand slots — the fit says which); the
   pre-registered discriminator: dest = law(P, H, regs) exactly =>
   staged value occupies the (2,-1)/plane slot deterministically.
4. If the law fits bit-exact over the 12 seeds + grids: c0y joins the
   district census with an EXACT law; the same sequence-store channel
   then applies to the remaining fed-cell families with no in-word
   staging (check `bank_feeds.json` store_to_cell counts per variant
   fresh) — seed iteration 9 from the census.

## 3. §3 — minor carries

- k3 latency rows (obs 2.0/2.0): recorded; distance-0 = OLD flags
  (rig-law consistent); no action unless a cond-floor question needs
  it.
- The i2/seed6 anomaly (NEXT-OP-4 §3): still open, offline-only.
- Sequence-store prefix is cheap (5 words): future probes needing a
  staged cell should use class 0x60 len 5 + NOP, NOT in-word
  co-retargeting (tuple control is the lesson of macp6/macp7).

## 4. Standing constraints (binding, unchanged)

- Journal `docs/kernels/probe_journal.jsonl` APPEND-ONLY (3,935 rows
  post-macp7); probe ids unique, id-skip = idempotent re-run.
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
  of the rendered store (ISA-GAPS 2026-12-13, P6-MACP7 confirmed
  operative: tuple-miss = FORK B, never a re-read acceptance).
- Crashes: journal `crash` -> recovery -> continue only if healed;
  preflight `tools/recover.py` before the first live probe.
- Promotion ONLY via the full protocol; family-split promotion is the
  rule; a pre-registered gate's failure is a RESULT.
- Docs append-only with dated addenda (execute-then-append).

## 5. Results of this window (2026-12-13, executed; full record p6_macp8_verdict.json)

OFFLINE FIRST, as briefed. (1) c0y fit CLOSED: the dest law is
**dest = -(r2 + 2^-8) + r1*Y** (RAW domain; additive -2^-8 offset atom,
NOT multiplicative - the 33 family-floor rows have dest + r2 = -2^-8
exactly, r2=0 -> dest 0x81000000). `tools/fit_c0y_law.py` ->
`p6_macp8_c0ylaw.json`: G1_core 32/33 RAW-exact (sole miss = the
recorded p7 plane-poke row, declared fork), G2 12/12 family-floor
rows, 484-shape core intersection. The 2-unique plane collapse IS the
slot-path quantization (plane slot zero-coupled at dest).
(2) Lattice arms added: **WrapMagnitudeMod512** (300*2 -> 88,
-300*2 -> -88, 512 -> 0 pins) + **adder_bypass_single_product**
(pure products keep the product LSB, lsb_plus/lsb_minus law; addends
lose it through the aligning adder, acc_far law). Re-sweep: 328/328
bit-exact, joint class 0 -> **24 profiles**.

ONE bench window (preflight clean, validation slice first 56/56, 0
crashes, determinism EQ on all 28 c0y repeats): 116 rows benched,
journal 3,935 -> 4,051 (70 k1 rows id-skipped from iter-7). Gates as
pre-registered: **G1 11/11** dest invariant 0xC7010000 over the plane
grid (iter-7 p7 did NOT reproduce; r6 echo carries the poked value
FULL fidelity - the 21-bit Q model is superseded), **G2 16/16** cross
dest == raw_encode(-(H + 2^-8)), **G3 dest-in-class 26/26** +
branch projection 103/104 (sole diverge tie_pure_neg cc4, recorded).
Appending the 26 measured dest rows narrowed the class 24 -> **8**
(354/354 bit-exact); rounded_mode 6 -> 2, one_minus_y 4-way,
unrounded_mode unexercised. The tie split lives ONLY in pure products
(the aligning adder shaves 0.5-LSB tails) - both probe banks gained
pure-product tie + wrap + adder-bypass splitters (closed-loop
identification tests green).

PROMOTION EXECUTED (family-split rule, mac_p1p2c0y 3,674 ops):
isa.json inferred -> measured with the dated window tag;
SANCTIONED_MNEMONICS += mac_p1p2c0y. Full protocol: roundtrip census
**1,561 identical, byte-identical** (measured lines +2,819), partition
**selftest PASS** (full run: 2,819 lines sanctioned, zero NEW
violations; the 3,099 mac_p1wc2r/wc3r lines predate this session),
collisions **41 clean**, asm suite **95 passed**, `make test`
**green** (1,575 golden replays), golden **zero-diff** (ops/ph + 1,560
seg goldens at the canonical 64 samples, quarantine-off).
Cohort refreshed via tools/softop_report.py. Next: NEXT-OP-6.md.

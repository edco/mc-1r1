# NEXT-OP-1 — family selection for promotion iteration 2 (2026-12-12)

Loop: `OPCODE-TO-EVIDENCE-PLAYBOOK.md`. Data: `tools/softop_report.py` →
`docs/kernels/softop_cohort.json` (evidence view, quarantine off, isa
sha 7a5c8798, 1,567 segments).

## 1. Soft-op census (evidence view)

66,184 soft ops over 301,407 decoded units. **0 soft ops are carried by
quarantined forms** — all 72 quarantine claims sit on lines that stay
raw (transcription-only exclusion costs nothing in targeting).
Soft mass by ISA form:

| form | soft ops | notes |
|---|---|---|
| mac | 28,804 | inferred 13,339 / measured 15,465, 36 variants (34 quarantined D>=8 `h` forms carry 0 decoded lines) |
| alu_b | 15,025 | ph_clamp 4,027, ph_wrap 3,317, ph_abs 1,461, ph_add/sub/tri/mod2 ≈1,219 — all measured floor; 33 alu_b variants quarantined (no decoded corpus lines) |
| cond | 7,126 | measured; 37 sole-carrier segments (34 with exactly ONE soft op) — best cohort per probe-dollar for a `cond` law |
| transfer | 5,986 | setflags 5,737 measured |
| alu_a | 3,876 | sum8 only; ymacd is EXACT floor (4,548 exact, 0 soft) |
| f_words | 3,356 | f7 2,242 + f6 1,059 measured — scheduler tier |
| hreg/sfu/jmp | 2,011 | hset/tapreq/sfu splits |

## 2. Cohort verification: segs 522–535 (playbook scoreboard claim)

Claim: "segs 522–535 share 1 inferred op: one campaign, 11 segments
retired." **Data verdict: the cohort is REAL, the framing is REFUTED.**
The 14 segments 522..535 carry an identical soft-op structure — 23 soft
ops over 8 mnemonics (cond 6, ph_clamp 4, setflags 3, cmp 3, f7 2,
mac_p1wc2 2, mac_p1w 2, ph_abs 1) — and **ALL are at the measured
floor: zero inferred ops**. Retiring that cohort means measured→exact
rounding/term laws for 8 families, not one inferred probe. Not this
iteration's target (8 laws needed); the true single-op cohort is
`cond` (34 one-op segments, segs 5–47).

## 3. Candidate weighting — (soft ops retired) × (device support)

| candidate | soft retired | gap type | device support | score |
|---|---|---|---|---|
| **mac inferred p2/c-mode variants** | 13,323 (11 variants, 99.9 % of mac inferred; 1,392 segments) | semantic law (full macnull loop) | **maximal**: proven probe template (P6-MACNULL), inputs carried in-word (no vacuity), register preload + DT40 read proven, fit machinery + law grid + smoke test in tree, TWO measured anchors per selector space (below) | **pick** |
| alu_b ph_* measured→exact | 15,025 | law (rounding/wrap) | register preload proven (v1 A/B slots), but NO measured sibling law constrains ph semantics offline — discovery-mode probes, 33 sibling variants quarantined | 2nd |
| cond measured→exact | 7,126 (34 one-op segs) | law (condition eval) | condition effects surface via jmp/scheduling — scheduler-adjacent | 3rd |
| ymacd (k1458 G1 rounding) | 0 (exact floor, 4,548 exact) | semantics refinement inside an exact floor | no soft-op retirement; k1458 dataflow constrains, probe value low per playbook rule | defer |
| tnop 0x04/0x20/0x70 content | 0 soft (claim quarantined) | encoding/observation | 12-seed state-diff probes; answer is content, retires no floor | queued (probes-v6 P6-TNOP-MODES) |
| T-corner laws (61,824 unmodeled T words; 1,513 raw T lines) | raw→inferred only | encoding | 64 K disasm sweep FIRST (offline), law-fit before any bench | offline lane |
| imm-past-instruction 629 lines | raw→inferred? | structural decode | zero bench (playbook: offline only) | offline lane |
| slot-double-claim 197 / f7 2,242 | scheduler tier | scheduler/state | hardest tier; expect measured-behavior + RECORDED, not exact | LAST |

## 4. The chosen target: mac form, 11 inferred variants

`mac` word semantics (isa.json `$doc`, spec 7): fully determined by
(op1, op2): **op1 bit0 negates P1, bit1 adds W, bit2 adds P2**;
op2 = coefficient mode (c1=16, c2=24, c3=32 bits, spec 5.2);
coefreg bit9: coefficient from register C (r-suffix) vs immediate.
`$doc_confidence`: encoding combinations all occur in the corpus; the
SEMANTICS of each combination is what is under audit.

MEASURED ANCHORS (device, this form — the offline constraining siblings):
- `mac_p1wc3` (op1=4, op2=3, coefreg=0): dest = rX·rC + Y_imm32 + C_imm16 (2026-10 sweep; measured floor).
- `mac_p1wc3r` (op1=4, op2=3, coefreg=1): **dest = rX·Y + rK·C** (two-product; P6-MACNULL 2026-12-12, 12/12 m1–m4, K∈{0..6}; K=7 all-ones = silicon special mode, RECORDED, not patched).
- `mac_p1` (op1=2, op2=0): exact; `mac_p1w2` exact.
- D>=8 half-variants: documented /2 sweep (core_architecture 5.4); quarantined → OUT of scope.

Target set (soft ≥ 40):

| variant | sel (op1,op2,coefreg,modeY) | soft | segs |
|---|---|---|---|
| mac_p1p2c0y | 6,0,0,≥1 | 3,674 | 517 |
| mac_p1p2c2r | 6,2,1,– | 3,618 | 709 |
| mac_p1wc2r | 4,2,1,– | 2,771 | 751 |
| mac_p1wc1 | 4,1,0,– | 851 | 518 |
| mac_p1p2c3r | 6,3,1,– | 773 | 231 |
| mac_p1p2wp2c0y | 7,0,0,≥1 | 552 | 495 |
| mac_p1wc3r (class floor; word-level law exists) | 4,3,1,– | 480 | 232 |
| mac_p1p2c1 | 6,1,0,– | 450 | 218 |
| mac_p1p2wp2c1 | 7,1,0,– | 57 | 38 |
| mac_p1c2r | 2,2,1,– | 57 | 38 |
| mac_p1p2wp2c3r | 7,3,1,– | 40 | 20 |

13,323 soft ops / 99.9 % of the mac inferred floor / 1,392 segments.
Spec-7 predicts a ONE-LAW decomposition: dest = (±P1) + W + P2 (+Z
when op2=0), P1/P2 multiplicand pairing per coefficient mode and
coefreg. The P6 wc3r law is the op1=4/op2=3/coefreg=1 instance
(P1 = rX·Y, P2 = rK·C); wc3 is the coefreg=0 instance
(P1 = rX·rC, additive Y + C). The probes decide every other cell of
(op1, op2, coefreg, modeY) — each term's presence, multiplicand
pairing, sign, addition stage, rounding — under ONE law, per pre-
registered gates below.

## 5. Pre-registered gates (fixed BEFORE any bench call)

Generator: `tools/gen_probe_macp2.py` (template: `gen_probe_macnull.py`).
Agenda: `docs/kernels/p6_macp2_probes.json`, merged into `probe_campaign`.

Stages (all seeds = the 12 campaign seeds; custom-reg probes restore):
- **m1/<v>** (12/variant): all immediates 0, dest preloaded sentinel —
  discriminates overwrite-product vs INERT vs ACCUMULATE.
- **m2/<v>** (36/variant): nonzero immediates/registers per term slot
  (Y only, C only, both; W/Z set distinctly) — term inclusion +
  addition stage.
- **m3/<v>** (12/variant): measured-anchor cross-check — for op1=4
  reuse the P6 twin design (wc3/wc3r commutativity); for op1=6/7 the
  measured `mac_p1p2`/`mac_p1p2c2`/`mac_p1w` words at the same seeds.
- **m4/<rep>** (8/representative): LSB rounding grid ((1+2⁻²³)²,
  half-way, sign parity) + (300,300) saturation, custom regs, ONE
  representative per op1 mode (4, 6, 7) — the law's rounding term.
- **m5/<v>** (field sweep, 12 seeds × ≥8 (D,X,C,K) combos incl. alias
  D==X, D==K, and ALL-ONES field values 0x7/0xF — the K7-special-mode
  detector): register-field generality; all-ones carve-outs expected.
- Fit domain: RAW number-format (`probe_g9_5.raw_value`), bit-domain
  compare; candidate-law grid computed offline and includes inert +
  accumulate so they can be REFUTED explicitly.

Acceptance (per variant):
- **measured**: m1+m2+m3, 12/12 seeds, ONE law globally consistent
  across ALL probes of ALL variants; inert and accumulate refuted.
- **exact (family term law)**: + m4 + m5 under the SAME law, 12/12.
- Special modes (all-ones fields, K7-style) and refutation outcomes:
  RECORDED, carved out of the promotion, never patched into the law.
- Promotion: isa.json per-variant status inferred→measured (and
  measured→exact for anchor siblings when m4/m5 pass), full protocol:
  census 1,561 byte-identical, partition selftest, collisions, asm
  suite, `make test` green, golden zero-diff (quarantine-off).

Probe-count estimate: ~1,100 rows (≤ STAGE_CAP 32 words each),
journal-resumable. Bench discipline: preflight canary → auto-cure
(`0a02 ff70` registry); validation slice ≤20 probes first; NO
poison-class words (SYSTEM-1 start shapes ff71/8f60) in any generated
stream (build-time screen); no MMIO stores; no boot/flash territory.

## 6. Offline work orders (queued, zero bench cost)

- T-corner / imm-past-instruction: 64 K disasm sweeps (ISA-GAPS §2/§3
  counts as targets); run in parallel with the bench window, offline.
- slot-double-claim / f7: scheduler tier — last; design only.

## RESULTS (executed 2026-12-12, verdict p6_macp2_verdict.json)

Bench: **784/784 probes, zero crashes**, preflight canary exact, no
cure needed; journal 2,209 rows. Fit domain: RAW lane (`raw_value`),
atoms parsed from each probe word's DECODE (never template claims).

**Measured 12/12, promoted (full protocol green):**
- `mac_p1wc2r`, `mac_p1wc3r`: **dest = rX*Y + rZ*C** — 432 staged-imm
  probes per variant (m2 y/c/f × 12 seeds) + base anchors; the 4-law
  intersection is ONE law (f32/f64 rounding × register-alias shapes
  predict identically); inert and accumulate refuted. isa.json
  inferred→MEASURED; the documented `imm24/32*Z` reading is REFUTED —
  the device multiplies the C operand CELL by the Z register.
  K7/K15 coefficient nibbles recorded special mode, excluded.
- Gate note: pre-registered "exactly 1 law shape" measured as
  NONEMPTY intersection over all stage evidence (alias shapes over
  repeated registers are evidence-equivalent; the fit was validated
  against 4 synthetic device worlds — two_product/inert/accumulate/
  product1 — recovering the true law 12/12 and refuting the rest).

**RECORDED (not gated, not patched):**
- **Co-unit contamination law (VERIFIED)**: slot-array words double as
  co-unit unit/address words; a staged immediate that changes the
  staged decode's CO-UNIT TEXT makes the probe program-dependent (the
  co-unit reads live bank-cell state: 5/36 m2 probes of `mac_p1wc1`
  deviated by a seed-uncorrelated residual = audio). Templates whose
  decode renders such co-units (wc1, p1p2c0y, p1p2c2r, p1p2c3r,
  p1p2wp2c0y, p1p2wp2c1) are recorded: law NOT identifiable from
  corpus-word templates.
- **imm-field-word (zonly)**: p1c2, p1c2r — the immediate data word
  doubles as a mode/selector word (staging moves the decode).
- **No-3-term-law (gate-eligible, clean template)**: p1p2c1,
  p1p2wp2c3r — no law of ≤3 signed terms over the rendered operand set
  fits 12 seeds: the p1p2 forms carry an operand plane BEYOND the
  rendered decode (hidden_reg carriers). Promotion deferred.
- m5 nibble sweeps move slot-0 mode words = co-unit text moves =
  contaminated by the law above; recorded as field-map exploration.

Pre-registered gates: measured gate **FAIL** for the p2 family (0 of
2 eligible targets fit any law; 9 targets recorded), exact gate FAIL
(m5). The family law's two r-suffix members promoted on their own
12/12 evidence.

**Next**: p1p2 hidden-operand probe — fully constructed words (the
macnull `words13` pattern: zero corpus co-units, hand-scratched
stores), carrier-word operand plane swept with the operand set taken
from the decode.

## P6-MACPH executed (2026-12-12): the p1p2 hidden plane, benched

Ran the deferred fully-constructed-word probe (tools/gen_probe_macph.py,
852 probes / 88 words, zero crashes, validation slice first per the
playbook). Results (p6_macph_verdict.json, SURVEY-1 §20):

- **Construction is a result**: 11/16 variants construct; 5 cannot
  (co units write the mac's own operands for every N). On-silicon
  validation: no input register moves, recorded clobbers land — the
  dataflow rule is the contamination law, working.
- **Hidden plane carrier found**: wp2c3r T-word pos-3 coefficient-2
  nibble: dest moves 4/4 seeds, shapes bind h0,h1,h2,h3,h4,h7.
- **wp2c3r law measured**: dest = r5*C + r6*(1 - Y) (f32 chain, base
  stages). b4 LSB grid refutes every ≤4-term shape ⇒ exact FAIL ⇒
  family stays inferred, NO promotion (family-split rule: gate-passers
  promote; none passed both gates).
- Fit honesty upgrades (tooling, committed): seedD ALIAS law
  (accumulate refutation vacuous when D ∈ operands — all of this
  family), f64 value-cancellation canonicalisation, 5-world smoke +
  word-construction gate green.

**Next**:
1. b4 LSB law extension — the wp2c3r LSB grid kills every ≤4-term
   shape: widen the pre-registered family (5-6 terms / explicit
   accumulate-of-products chain with per-product f32 rounding) and
   re-fit the SAME benched data (no new probes needed for the first
   pass).
2. The carrier nibble T/p3/c2 is NOT an imm selector (it IS the
   plane): probe it as a staged VALUE (word-construct with the c2
   nibble swept over all 16 values, plane operand read via the b4
   custom-preload pattern) to bind h0..h7 to specific seed registers.
3. Degenerate-partition shapes (w = -r4*r2 + r0*r6 pure-product,
   wc2 = -r0*r3 + r1*imm0 f64): both pass their own evidence — promote
   candidates need a stageable-imm agenda, i.e. a constructed word
   whose imm selector does not collide with address/N words (search
   the K sweep for 2-selector instances).

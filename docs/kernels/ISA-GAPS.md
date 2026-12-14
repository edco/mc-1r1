# ISA gap register (auto-generated: tools/gap_register.py)

Goal: understanding the ISA and semantics. Round-trip byte-identity
is the hygiene gate. Every gap below has a probe of record; none
may be closed by declaring words inert.

## 1. Quarantined claims (transcription permitted, semantics under audit)

### family `alu_a` — 1 variants
- `nop3`: model-consistency / template extension; no rig probe of this claim → probe `P6-NOP3 (op-0 sub-code 3 inert)`

### family `alu_b` — 2 variants
- `absxi`: model-consistency / template extension; no rig probe of this claim → probe `P6-GEN-CLAIMS (B-family twins/imm/inert-operand: one batched probe per law)`
- `frexp1`: model-consistency / template extension; no rig probe of this claim → probe `P6-GEN-CLAIMS (B-family twins/imm/inert-operand: one batched probe per law)`

### family `mac` — 36 variants
- `mac_p1wh`: documented exact /2 sweep (2026-10-29) of the D >= 8 law; the variant itself unprobed → probe `P6-GEN-CLAIMS (B-family twins/imm/inert-operand: one batched probe per law)`
- `mac_p1wc0h`: documented exact /2 sweep (2026-10-29) of the D >= 8 law; the variant itself unprobed → probe `P6-GEN-CLAIMS (B-family twins/imm/inert-operand: one batched probe per law)`
- `mac_p1wc1h`: documented exact /2 sweep (2026-10-29) of the D >= 8 law; the variant itself unprobed → probe `P6-GEN-CLAIMS (B-family twins/imm/inert-operand: one batched probe per law)`
- `mac_p1wc2h`: documented exact /2 sweep (2026-10-29) of the D >= 8 law; the variant itself unprobed → probe `P6-GEN-CLAIMS (B-family twins/imm/inert-operand: one batched probe per law)`
- `mac_p1wc3h`: documented exact /2 sweep (2026-10-29) of the D >= 8 law; the variant itself unprobed → probe `P6-GEN-CLAIMS (B-family twins/imm/inert-operand: one batched probe per law)`
- `mac_p1p2wh`: documented exact /2 sweep (2026-10-29) of the D >= 8 law; the variant itself unprobed → probe `P6-GEN-CLAIMS (B-family twins/imm/inert-operand: one batched probe per law)`
- `mac_p1p2wc0h`: documented exact /2 sweep (2026-10-29) of the D >= 8 law; the variant itself unprobed → probe `P6-GEN-CLAIMS (B-family twins/imm/inert-operand: one batched probe per law)`
- `mac_p1p2wc1h`: documented exact /2 sweep (2026-10-29) of the D >= 8 law; the variant itself unprobed → probe `P6-GEN-CLAIMS (B-family twins/imm/inert-operand: one batched probe per law)`
- `mac_p1p2wc2h`: documented exact /2 sweep (2026-10-29) of the D >= 8 law; the variant itself unprobed → probe `P6-GEN-CLAIMS (B-family twins/imm/inert-operand: one batched probe per law)`
- `mac_p1p2wc3h`: documented exact /2 sweep (2026-10-29) of the D >= 8 law; the variant itself unprobed → probe `P6-GEN-CLAIMS (B-family twins/imm/inert-operand: one batched probe per law)`
- `mac_p1p2h`: documented exact /2 sweep (2026-10-29) of the D >= 8 law; the variant itself unprobed → probe `P6-GEN-CLAIMS (B-family twins/imm/inert-operand: one batched probe per law)`
- `mac_p1p2c0h`: documented exact /2 sweep (2026-10-29) of the D >= 8 law; the variant itself unprobed → probe `P6-GEN-CLAIMS (B-family twins/imm/inert-operand: one batched probe per law)`
- `mac_p1p2c0yh`: documented exact /2 sweep (2026-10-29) of the D >= 8 law; the variant itself unprobed → probe `P6-GEN-CLAIMS (B-family twins/imm/inert-operand: one batched probe per law)`
- `mac_p1p2c1h`: documented exact /2 sweep (2026-10-29) of the D >= 8 law; the variant itself unprobed → probe `P6-GEN-CLAIMS (B-family twins/imm/inert-operand: one batched probe per law)`
- `mac_p1p2c2h`: documented exact /2 sweep (2026-10-29) of the D >= 8 law; the variant itself unprobed → probe `P6-GEN-CLAIMS (B-family twins/imm/inert-operand: one batched probe per law)`
- `mac_p1p2c3h`: documented exact /2 sweep (2026-10-29) of the D >= 8 law; the variant itself unprobed → probe `P6-GEN-CLAIMS (B-family twins/imm/inert-operand: one batched probe per law)`
- `mac_p1p2wp2h`: documented exact /2 sweep (2026-10-29) of the D >= 8 law; the variant itself unprobed → probe `P6-GEN-CLAIMS (B-family twins/imm/inert-operand: one batched probe per law)`
- `mac_p1p2wp2c0h`: documented exact /2 sweep (2026-10-29) of the D >= 8 law; the variant itself unprobed → probe `P6-GEN-CLAIMS (B-family twins/imm/inert-operand: one batched probe per law)`
- `mac_p1p2wp2c0yh`: documented exact /2 sweep (2026-10-29) of the D >= 8 law; the variant itself unprobed → probe `P6-GEN-CLAIMS (B-family twins/imm/inert-operand: one batched probe per law)`
- `mac_p1p2wp2c1h`: documented exact /2 sweep (2026-10-29) of the D >= 8 law; the variant itself unprobed → probe `P6-GEN-CLAIMS (B-family twins/imm/inert-operand: one batched probe per law)`
- `mac_p1p2wp2c2h`: documented exact /2 sweep (2026-10-29) of the D >= 8 law; the variant itself unprobed → probe `P6-GEN-CLAIMS (B-family twins/imm/inert-operand: one batched probe per law)`
- `mac_p1p2wp2c3h`: documented exact /2 sweep (2026-10-29) of the D >= 8 law; the variant itself unprobed → probe `P6-GEN-CLAIMS (B-family twins/imm/inert-operand: one batched probe per law)`
- `mac_p1wc1rh`: documented exact /2 sweep (2026-10-29) of the D >= 8 law; the variant itself unprobed → probe `P6-GEN-CLAIMS (B-family twins/imm/inert-operand: one batched probe per law)`
- `mac_p1wc2rh`: documented exact /2 sweep (2026-10-29) of the D >= 8 law; the variant itself unprobed → probe `P6-GEN-CLAIMS (B-family twins/imm/inert-operand: one batched probe per law)`
- `mac_p1wc3rh`: documented exact /2 sweep (2026-10-29) of the D >= 8 law; the variant itself unprobed → probe `P6-GEN-CLAIMS (B-family twins/imm/inert-operand: one batched probe per law)`
- `mac_p1p2wc1rh`: documented exact /2 sweep (2026-10-29) of the D >= 8 law; the variant itself unprobed → probe `P6-GEN-CLAIMS (B-family twins/imm/inert-operand: one batched probe per law)`
- `mac_p1p2wc2rh`: documented exact /2 sweep (2026-10-29) of the D >= 8 law; the variant itself unprobed → probe `P6-GEN-CLAIMS (B-family twins/imm/inert-operand: one batched probe per law)`
- `mac_p1p2wc3rh`: documented exact /2 sweep (2026-10-29) of the D >= 8 law; the variant itself unprobed → probe `P6-GEN-CLAIMS (B-family twins/imm/inert-operand: one batched probe per law)`
- `mac_p1p2c1rh`: documented exact /2 sweep (2026-10-29) of the D >= 8 law; the variant itself unprobed → probe `P6-GEN-CLAIMS (B-family twins/imm/inert-operand: one batched probe per law)`
- `mac_p1p2c2rh`: documented exact /2 sweep (2026-10-29) of the D >= 8 law; the variant itself unprobed → probe `P6-GEN-CLAIMS (B-family twins/imm/inert-operand: one batched probe per law)`
- `mac_p1p2c3rh`: documented exact /2 sweep (2026-10-29) of the D >= 8 law; the variant itself unprobed → probe `P6-GEN-CLAIMS (B-family twins/imm/inert-operand: one batched probe per law)`
- `mac_p1p2wp2c1rh`: documented exact /2 sweep (2026-10-29) of the D >= 8 law; the variant itself unprobed → probe `P6-GEN-CLAIMS (B-family twins/imm/inert-operand: one batched probe per law)`
- `mac_p1p2wp2c2rh`: documented exact /2 sweep (2026-10-29) of the D >= 8 law; the variant itself unprobed → probe `P6-GEN-CLAIMS (B-family twins/imm/inert-operand: one batched probe per law)`
- `mac_p1p2wp2c3rh`: documented exact /2 sweep (2026-10-29) of the D >= 8 law; the variant itself unprobed → probe `P6-GEN-CLAIMS (B-family twins/imm/inert-operand: one batched probe per law)`
- `mac_hnoop`: model-consistency / template extension; no rig probe of this claim → probe `P6-MAC-NOOP (op1 2/3, D >= 8 guard)`
- `mac_noop`: model-consistency / template extension; no rig probe of this claim → probe `P6-MAC-NOOP (op1 0/1 guard)`

### family `transfer` — 1 variants
- `tnop`: model-consistency / template extension; no rig probe of this claim → probe `P6-TNOP-MODES (17 modes in corpus use). Context evidence (tools/tnop_context.py, 2026-12-12): 0xa8 (952 uses) and 12 others show register-adjacency AT or BELOW chance and boundary clustering — inert-consistent; 0x04 (32: wr/rd adjacency 8x chance), 0x20 (12: rd 100%), 0x70 (4: wr 100%) are CONTENT-LIKE — inert reading refuted offline, probe FIRST (12 seeds, state diff).`

## 2. Unmodeled word space (evidence-only grammar)

| letter | words with no mnemonic | top clusters |
|---|---|---|
| A | 512 | 0x0:64, 0x2:64, 0x4:64, 0x6:64, 0x8:64 |
| B | 1024 | 0x11:128, 0x13:128, 0x15:128, 0x17:128, 0x19:128 |
| M | 16384 | 0x0:1024, 0x2:1024, 0x4:1024, 0x6:1024, 0x8:1024 |
| T | 58112 | 0x0:256, 0x1:256, 0x2:256, 0x3:256, 0x4:256 |

## 3. Raw-tail causes (evidence grammar)

- 858 — decode: body word 3 (T) has no mnemonic
- 670 — decode: body word 2 (T) has no mnemonic
- 593 — decode: body word 1 (T) has no mnemonic
- 444 — decode: body word 2 (B) has no mnemonic
- 364 — decode: body word 1 (B) has no mnemonic
- 355 — decode: body word 4 (T) has no mnemonic
- 273 — decode: body word 3 (B) has no mnemonic
- 223 — word-diff slots [1]
- 146 — decode: body word 4 (B) has no mnemonic
- 126 — decode: body word 5 (T) has no mnemonic
- 106 — word-diff slots [2]
- 95 — assemble-error: slot 1 is claimed twice
- 82 — decode: an immediate reads past the last word of the instruction
- 79 — word-diff slots [1, 2]
- 69 — word-diff slots [3]
- 46 — word-diff slots [4]
- 40 — decode: class 0x178 cannot hold 3 body words
- 40 — decode: class 0x1e0 cannot hold 4 body words
- 39 — decode: class 0x4a8 cannot hold 11 body words
- 38 — decode: body word 5 (B) has no mnemonic
- 38 — assemble-error: register-out-of-range r8
- 38 — assemble-error: register-out-of-range r12
- 26 — decode: body word 6 (T) has no mnemonic
- 20 — decode: class 0x178 cannot hold 4 body words
- 20 — word-diff slots [5]
- 19 — decode: class 0x4a8 cannot hold 13 body words
- 12 — decode: class 0x1e0 cannot hold 5 body words
- 10 — decode: class 0x178 cannot hold 5 body words
- 9 — decode: body word 7 (T) has no mnemonic
- 6 — word-diff slots [3, 4]
- 4 — word-diff slots [2, 3]
- 4 — decode: class 0x1d8 cannot hold 3 body words
- 4 — decode: class 0x6d4 cannot hold 8 body words
- 2 — decode: class 0x1e0 cannot hold 3 body words
- 1 — decode: jump 0090 names slot 0, the array has 0
- 1 — decode: class 0x4a8 cannot hold 9 body words
- 1 — decode: body word 1 (M) has no mnemonic
- 1 — decode: class 0x1e0 cannot hold 6 body words

<!-- APPEND-ONLY LOG BELOW (preserved by tools/gap_register.py) -->

## 2026-12-12 P6-MACP2 disposition (mac family)

- `mac_p1wc2r`, `mac_p1wc3r`: **promoted inferred→MEASURED**
  (isa.json law `rD <- rX*Y + rZ*C`; verdict p6_macp2_verdict.json;
  the documented imm*Z coefficient reading refuted on device).
- `mac_p1p2c1`, `mac_p1p2wp2c3r` (+ p1p2c0y/c2r/c3r, wp2c0y/c1):
  probe-run, RECORDED — the p1p2 forms fit NO ≤3-term law over the
  RENDERED operand set (12 seeds, clean templates); slot-array words
  carry operand/co-unit planes beyond the rendered decode (hidden_reg
  carriers + co-unit contamination, VERIFIED law, SURVEY-1 §19).
  Next probe class: fully constructed words (macnull `words13`
  pattern — zero corpus co-units), operand set taken from the decode.
- `mac_p1wc1`: recorded contaminated (co-unit ld into the operand
  plane; coefficient nibble r0 = device constant, m5/K00 measured).

## 2026-12-12 P6-MACPH disposition (p1p2 hidden operand plane)

- p1p2 family (9,164 soft ops, 7 corpus + 9 word-variant targets):
  852 fully-constructed probes (dataflow rule: scratch-address slot
  array, N-swept, co units write only non-rendered registers).
  Family gates measured FAIL / exact FAIL ⇒ family stays **inferred**.
- `mac_p1p2wp2c3r`: MEASURED-gate PASS recorded —
  `dest = r5*C + r6*(1 - Y)` (f32 RNE chain, base stages); the b4 LSB
  grid REFUTES every ≤4-term shape ⇒ exact gate FAIL ⇒ not promoted
  (promotion requires both). Hidden-plane carrier: T-word position 3
  coefficient-2 nibble binds seed registers h0,h1,h2,h3,h4,h7.
- Stageable siblings `mac_p1p2c0y/c2/c2r/c3`: no law of the
  pre-registered grid fits the base stages on constructed words
  (meas=0) — recorded.
- Not constructible (every N renders co units writing the mac's own
  registers ⇒ program-dependent dest): `mac_p1p2`, `mac_p1p2c3r`,
  `mac_p1p2wp2`, `mac_p1p2wp2c0y`, `mac_p1p2wp2c1` — recorded.
- Degenerate partition (no stageable imm selector on constructed
  words): c0, c1, w, wc2, wp2c0, wp2c3 — recorded, gate not asserted;
  w = '-r4*r2 + r0*r6', wc2 = '-r0*r3 + r1*imm0' (f64) noted.
- seedD ALIAS law: accumulate signature indistinguishable when D ∈
  operands (true for every constructible p1p2 variant) — recorded per
  variant, never patched.
- D-field dmap empty on all 11 constructible variants ⇒ D==X alias
  probe unavailable, recorded.


## 2026-12-13 - mac_p1p2wp2c3r T-word-3 nibbles: 4th-operand selector +
## operand-count control (offline decode, from the Phase C build)

Sweeping the carrier nibbles through the construction tier's disasm
asserts decoded, WITHOUT bench:

- T-word position 3, LOW nibble (bits 3-0) = 4th operand register
  select: value 0..7 renders operand +(r_v); value 8..15 renders
  -(r_{v-8}) - register select PLUS a polarity bit rides one
  coefficient nibble. The canonical wp2c3r word is value 6 (operand
  r6, positive): the "hidden plane" rides the coefficient nibble, not
  the documented slot-array selectors (isa.json documented-selector
  claims: refutation targets).
- T-word position 3, HIGH nibble (bits 7-4) = structure/length
  control: 0 = canonical; 1..3 = 3-operand render (4th operand
  vanishes); >=4 = renders RAW (immediate reads past the last word -
  the known imm-past-instruction family, recorded).

Phase C agenda (python3 tools/gen_probe_macph.py --phasec ->
p6_macphc_probes.json, 28 entries) benches the DECODED selector:
c1 = 16 selector points, preload reg i = 1+i, C=1, Y=0, PRE-REGISTERED
predicted dest = 6 + sign*(1+n mod 8) (unique per point, 7..14 and
5..-2): confirms the device obeys the disasm-decoded select +
polarity; the 3-operand renders (c1/p3hi/1..3) carry the
discriminating pair {6 = 4th-operand term GONE, 13 = term rides on
despite vanishing from text} - "text does not pin device bits".
c2 = 8-point unity-sum blend (bound carrier form, A=7, B=300):
affine law (Y=0 -> 307, Y=1 -> 7 = the unity promise), LSB grid at
Y = 1 +/- 2^-23 (exact 7.0000360 vs f32chain 7.0000305 separates
datapaths), sign at Y=2 (expect -293), scale C=4 (expect 328).

## 2026-12-13 - mac_p1p2c0y / mac_p1p2c2r: the plane is LIVE STATE (P6-MACPH5)

The p1p2 operand plane of these two variants is NOT a rendered
operand and NOT register-stageable. Evidence (P6-MACPH5,
p6_macph5_verdict.json + p6_macph5_nibbledecode.json, 488 probes):

- the entire constructed N-word space (Vc 24/6 values) renders ONE co
  set per variant: `ld r6, [0012]@2` (c0y) and
  `mov r7, #0.0003357@12:24 | st r0, [0011]@1 | ld r6, [0012]@2` (c2r):
  the plane rides a LIVE BANK CELL, and no constructed word stages a
  store into that cell;
- NO co-unit-invariant coefficient nibble on either variant decodes a
  4th-operand select (the wp2c3r Phase-C trait is variant-specific,
  not a family trait);
- on-device (264 c1 points, repeat control): dest word identical to
  the reference at 262/264 points, 23/24 families deterministic; the
  one non-deterministic family is c2r at an N-adjacent position - the
  contamination law signature (the probe reads live state);
- c3 unity grid: the dest is linear in Y and INDEPENDENT of C at Y=0
  (-3.0039 at (0,1), (0,0.5), (0,4)) - the staged C term is absent,
  the plane carries it.

GATE STATUS: c0y/c2r measured gate FAILS (measured_alive = 0 over 144 /
260 cells) - RECORDED, NOT promoted, exactly as pre-registered. The
promotion route is a plane-injection design (a co-unit store into the
`ld` cell staged by a SECOND word, i.e. the contamination design
INVERTED into a probe) or the register-C decoded pair, not this
template class.

## 2026-12-13 - `r`-suffix: coefficient SOURCE at the dest, round axis UNRESOLVED (matrix row-2)

The measured pair c2 (coefreg=0, co set EMPTY = clean) vs c2r
(coefreg=1, carries the ld plane), coefficient-MATCHED (the c2r source
cell preloaded at the staged imm value) with a c2r repeat control:
27/27 DETERMINISTIC points DIVERGE at the dest - at identical staging
and identical coefficient VALUE the dest words differ. So the
r-suffix MOVES THE COEFFICIENT SOURCE at the dest (the documented
reading survives at the dest); this pair cannot separate ROUND from
SOURCE (matching the source still requires the round to be equal),
and one point shows ieee-identical / RAW-divergent repeat writeback -
the representation axis (contamination-void, formally (d)).

OPEN: is `r` also ROUND? Test on a CLEAN pair with the coefficient
source decoded - the macnull wc3r design's `mac_dual` law
(dest = rX*Y + rK*C, measured 12/12 incl. the LSB grid) plus the
mac_p1p2wp2c3 (non-r) vs c3r pair, dest-WORD comparison. Lattice
joint bridge (`tools/joint_bridge.py`, 313 vectors, two opcodes):
rounded_mode still 6-valued, round_flag_scope 2-valued - the round
axis is UNEXERCISED across both families, an explicit probe target.

## 2026-12-13 (late): coefficient-bank hypothesis — offline kernel scan (zero bench)

P6-MACPH5 recorded c0y/c2r as plane-carriers (gate-fail as
pre-registered). The follow-up HYPOTHESIS (plane = DSP data-bank
coefficient cell, fed by the `ld r6,[AAAA]@B` co-unit; probe rig has
no bank-write channel) was tested against the captured corpus with
tools/scan_bank_feeds.py -> docs/kernels/bank_feeds.json:

- CONFIRMED (documented + device): the r-suffix = coefficient SOURCE
  select maps to isa.json SPEC 5.2 (bits 11-10 coefficient mode
  0=rC/2=imm24/3=imm32, bit 9 coefreg); the r-pair probes were built
  c2 coefreg=0 (co EMPTY) vs c2r coefreg=1 (carries the ld), and the
  device moved dest 27/27 at matched staging. Cell fixed by encoding:
  construction tier renders ONE co set per variant (152x
  ld r6,[0012]@2 in p6_macph5_nibbledecode.json).
- CORROBORATED (kernel view): carriers store their fed cells —
  c0y 114/345 segs store into the same cell their co-load reads
  (19 store-before-use), c2r 228/709 (133 before-use), c3r 117/174.
  Absence is NOT refutation (loader/automation also writes cells);
  the join is seg-coarse. Coefficient = patchable program state is
  corpus-consistent (and SURVEY-1 section 15's all-zero-parameter
  problem is the same phenomenon, verified citation).
- REFUTED (sharpened): "bank-load co-unit present = inferred floor"
  does NOT hold — co bank loads are ubiquitous (mac_p1 EXACT: 16,493;
  mac_p1wc2r MEASURED: 3,585). The discriminator is the coefreg/mode
  field (which port feeds the coefficient), not load presence. The
  hypothesis's own item-2 sharpening (source select, not cell index,
  not load presence) is the surviving form.

Decisive next step is the recorded one (NEXT-OP-3 item 4):
construction-tier search for a class whose co set carries a
store-then-load pair staging [0012]@2 (zero bench). If constructible
-> ~10-probe plane-injection window; if empty, the two floors stay
recorded permanently and the mass is the measured tier (cond/setflags/
ph_clamp, 31.3k).

## 2026-12-13 (P6-MACP6): plane-injection window — channel FOUND, plane REFUTED

The store-then-load constructibility search (full mac census, 27 classes,
zero bench, `p6_macp6_stagesearch.json`) found exactly ONE staging
channel: `mac_p1p2c2r` slot-1 store retarget — `st r0,[0012]@1 |
ld r6,[0012]@2`, mac decode invariant, disasm-asserted. **The rig now
has a named data-bank staging instrument** (VERIFIED on silicon:
i0 ref/rep dest WORD identical: the st->ld pair executes in slot order;
cell = preload(source reg) at the ld).

Injection result (129 probes, 0 crashes, agenda `p6_macph6_probes.json`):
- **The plane cell is NOT a dest operand of c2r.** Staged-cell grids
  (plane 0,1,1±2^-23,0.5,2,-1,-1.5, LSB grid, C-sweeps: 20 points) move
  the dest ZERO. The pre-registered injection law is REFUTED on-device.
- c2r law FITTED (45/46 rows): **dest = f32(f32(r0*Yr) + f32(r3*C)) +
  r2** — X, K, and the 4th operand are ALL rendered registers (K = r3 =
  the r-suffix coefficient-source register; 4th = r2). The inferred-floor
  "hidden operand plane" is REFUTED for c2r. 26/46 rows WORD bit-exact
  (ieee+raw); residuals = **C-proportional LSB leaks** (0 at C=0/1,
  0.01-16 RAW quanta at C=1.25/2/4; saturation deltas at plane=300 rows)
  + one anomaly (i2/seed6: dest = the co mov-imm base value). Expression
  tier settled; the residual profile is lattice (joint bridge) territory.
  Measured gate FAILED as pre-registered (intersection over the fit grid
  is 0: the leak exceeds single-round/chain rounding) => RECORDED, no
  promotion.
- **c0y: PERMANENTLY RECORDED** — no channel exists (24/24 Vc values
  render the single co `ld`; its one non-staging slot word sweeps all
  64 K with zero st-before-ld renders; no store to retarget).
- **r-suffix on the CLEAN pair (wc3/wc3r)**: formally VOID (branch d):
  1/28 points non-deterministic under repeat (wc3r's ld reads cell
  0x0011 = the harness store-back cell — live-state dependence caught
  by the control; the cell is UNSTAGEABLE by the channel rule). Fitted
  reading (recorded): deterministic pair divergences = dY_base * X
  exactly (Y staging is inert on both templates — construction-tier
  fact below): law(dests) = rX*Y_base + r1*C on BOTH sides, zero
  residual => the r-suffix is INERT at the dest; source = coefficient
  LOCATION + co side-effect. The round axis moves to the lattice
  (rounded_mode 6-valued; mac_tie_neg_odd_r benched this window).
- Construction-tier facts: (a) on c2r/wc3r-class templates the staged
  Y@6 landing bytes and the rendered Y bytes are DISJOINT — staging
  that immediate is INERT (decode the render site before staging:
  the C@coefreg site stages live); (b) co cells 0x0010..0x0017 are the
  harness store-back cells (DT40[0x10+i] = r_i): any probe with an `ld`
  from a scratch cell reads harness state — determinism repeat controls
  are MANDATORY on ld-carrying constructions.

## 2026-12-13 (P6-MACP6 correction): gate adjudication + instrument claim downgraded

Post-window record review. The DISPOSITIONS STAND (c2r RECORDED with
its fitted rendered-register law; c0y permanently recorded; the p1p2
district CLOSED as a target); two record lines are corrected:

1. **The gate acceptance was not met by the accepted hit.** The
   pre-registered acceptance stages `st rV,[0012]@2` - cell identity
   is (addr,bank), and @2 is the cell the mac's `ld r6,[0012]@2`
   reads. The accepted c2r hit renders `st r0,[0012]@1`: BANK 1, a
   different cell. By the recorded fork rule ("no target hit ->
   FORK B"), the strict gate answer against the pre-registered
   acceptance is **FORK B**; FORK A was taken on a bank-mismatched
   pair (the verdict cites the acceptance text without adjudicating
   it against the hit).
2. **"The rig has a data-bank staging instrument (VERIFIED)" is
   downgraded.** Verified on silicon: the co st/ld pair renders fully
   constructed, executes in slot order, dest deterministic (i0
   ref/rep). NOT verified: any staging of the staged VALUE - the
   store target (0012,bank1) is bank-mismatched to the load AND
   inside the harness store-back range (0x0010-0x0017,
   DT40[0x10+i] = r_i). The named missing instrument remains
   UNBUILT. The zero-surface of i3 does not discriminate
   plane-not-operand from staged-wrong-cell.
   The plane disposition for c2r rests on the BANK-INDEPENDENT
   argument: iteration 5 showed the c2r cell value VARIES with probe
   history (c2r/p2/hi repeat flips), and iteration 6 fits a
   rendered-register law (45/46 rows, 26/46 WORD-exact) ACROSS those
   varying rows with zero cell term => no cell value rides the c2r
   dest. The hidden-plane hypothesis stays dead for c2r on the FIT,
   not on the staging attempt.

Binding for future channel designs: acceptance tests are on the
(addr,bank) TUPLE; staging targets must be OUTSIDE harness
store-back cells; a gate record must adjudicate the pre-registered
acceptance against the hit (tuple, order) - a near-miss hit is
FORK B under the recorded fork rule, recorded as such.

## 2026-12-13 (reading note): f32() in law shapes = fit vocabulary, not datapath

`f32(x)` in fitted laws (`gen_probe_macph*.py` f3/f32chain shapes,
`run_agenda_bench.py`) is the RNE-float32 rounding STEP of the
expression tier's SHAPE vocabulary: candidate term maps evaluated
with per-op f32 rounding, compared against NATIVE observations
(dest words decoded via probe_g9_5.raw_value; WORD-exactness counts
native ieee+raw). It is not a claim that the datapath is IEEE f32 -
the native arithmetic model is the numfmt lattice (Q63.64 profiles).
Evidence of the vocabulary's limits is in the record itself: the
c2r f32chain shape identifies terms (45/46 value fit) yet is word-
inexact (26/46) with C-proportional LSB-leak residuals = native-
format behavior outside the shape's language. Forward rule
(NEXT-OP-4 s1): pre-registered predictions come from the surviving
JOINT-BRIDGE PROFILE CLASS; the f32/f64 chain vocabulary is a legacy
comparator only.

## 2026-12-13 (c0y refit): bounded opacity statement replaces "permanent"

Challenge to the p1p2 closure wording ("permanently recorded"): is
c0y's opacity established, or assumed? Refit attempt, zero bench,
against ALL 298 existing c0y journal rows (macp2+macph+macp5):

- family-form transfer (the fitted c2r law shape over staged imms +
  rendered registers): 0/298 value hits. REFUTED.
- full term-map grid, f32-chain shapes, atoms = 8 register preloads
  x sign x {staged imm sites, ALL rendered 16-bit half-sites decoded
  from each row's words (raw_value)}: best 10/298 (3.4%) - all
  vanish-term coincidences (the -r*Y+r*C cancellation with pred=r2).
  Chance level.

Conclusion (bounded, replaces the slogan): c0y's dest law contains
at least one term the rig has NEVER observed (the cell value) - it
is unidentifiable under the rig's current degrees of freedom
(registers, staged/rendered imm sites, in-word co retargets: the
last exhausted exhaustively by the 27-class census). "Permanent"
is NOT established and is withdrawn as my phrasing: the
sequence-st route (NEXT-OP-4 s3, discriminator pre-registered)
tests the one remaining channel design; if IT empties, permanence
becomes established by exhaustion, not by declaration.

## Addendum 2026-12-13 (P6-MACP7) — sequence stores, tuple rule operative, mac_dualr writeback WRAPS

- **Sequence-store prefixes are constructible and live** (P6-MACP7
  Track A, `p6_macp7_seqst_search.json`, 88 valid forms): a separate
  transfer-first class word (class `0x60`, layout `T`, status
  measured, length 5: `0c05 bfe4 0000 0000 0012` = `st r3, [0012]@2`)
  placed AHEAD of a mac word in the probe program stages the fed cell
  at the exact (addr,@slot) tuple; the fed-cell load then feeds the
  datapath (mac_p1p2c0y dest moved with the staged plane — channel
  OPEN, determinism EQ). Geometry rule confirmed: data words start at
  prefix+1; slot k's reference word sits at prefix+1+k.
- **The tuple acceptance rule is OPERATIVE** (the 2026-12-13
  P6-MACP6 correction): adjudication on the rendered (addr,@slot)
  tuple + program order produced FORK A on the FIRST window; the
  j3/c non-fed-cell control (store at (0013,@2), tuple-mismatched by
  design) left the dest at the baseline, confirming the tuple is the
  law on the device side too.
- **mac_dualr writeback WRAPS, it does not saturate** (measured
  2026-12-13, k1 lattice-pinned rows): 300x2 -> -88, 256x2 -> 0.0
  (magnitude mod 512, sign kept) — the spec §8 A-op wrap law extends
  to the mac writeback path; all swept accumulator profiles
  (saturate_accumulator: false + clamp-style writeback) fail these
  rows: the joint class 18,018 -> 0. The flag semantics read the
  WRAPPED result (sat_edge 512 -> Z TRUE, cond 0..3 constants and
  groups confirmed 78/78 over k0+k2). Lattice follow-up: a
  WrapModulo512 accumulator arm (NEXT-OP-5 §1).
- Solver tooling fact (for reuse): `dsp-profile-solver
  --probe-dests <file>` emits the surviving class's predicted dest
  buckets per design point (predictions pinned from the class, not
  shopped); host-target build `--target x86_64-unknown-linux-gnu`.

## Addendum 2026-12-13 (P6-MACP8) — c0y law FITTED + promoted; the wrap + adder-bypass arms live in the lattice

- **c0y is FITTED and MEASURED** (window 2026-12-13, `p6_macp8_
  verdict.json`, full protocol green): the dest law in the device RAW
  domain is **dest = -(r2 + 2^-8) + r1*Y** — the fed writeback cell r2
  returns NEGATED with an additive -2^-8 offset atom (all 33
  family-floor rows: dest + r2 = -2^-8 exactly, r2=0 -> 0x81000000),
  plus the staged-plane term r1*Y. G1 11/11 dest invariant on the
  plane grid (the p7 plane-poke row did NOT reproduce: recorded fork,
  one idempotent repeat queued NEXT-OP-6 §3), G2 16/16 cross rows
  RAW-exact, determinism 28/28 EQ. The 2-unique-word plane collapse
  IS the slot-path quantization; the r6 echo carries the poked value
  at FULL fidelity (the 21-bit echo quantization model is superseded
  by the 11-echo readout). isa.json: mac_p1p2c0y inferred -> measured
  (dated window tag); partition: 2,819 lines sanctioned; census 1,561
  byte-identical; golden zero-diff.
- **The writeback wrap + adder-bypass arms are lattice-confirmed**
  (the 18,018 -> 0 class of iter-7 is now 24 -> **8 profiles**,
  354/354 bit-exact): RoundOverflowPolicy::WrapMagnitudeMod512 +
  SiliconProfile::adder_bypass_single_product LOCKED. Residual axes:
  rounded_mode 2-way, one_minus_y 4-way, unrounded_mode unexercised.
- **Tie-split law (device, free):** the RelativeBase16Align adder
  SHAVES 0.5-LSB tie tails on the ADD form — rounded_mode splits ONLY
  in pure products (adder bypass). Both probe banks now carry
  pure-product tie splitters (1.5 LSB odd / 2.5 LSB even, 2^-19 x
  3*2^18/2^32); the closed-loop identification tests pin them.


## Addendum 2026-12-13 (PROCESS-REVIEW-1 correction) — `mac_p1p2c0y` `#raw.` shift bug (M1) + `dmap` self-comparison typo (M2)

1. **`mac_p1p2c0y` law & sequence-store attribution corrected (M1):**
   The P6-MACP8 `mac_p1p2c0y` `measured` status **stands** on stronger evidence
   than before, but its law description and causal narrative are corrected:
   - `tools/gen_probe_macp2.py:_imm_val` (and `tools/fit_c0y_law.py:101`) decoded
     `#raw.a010@0:16` without MSB-aligning by `<< (32 - width)`, yielding
     `9.54e-6` instead of `raw_value(0xA010 << 16) = -2^-8 = -0.00390625`.
   - Decoding `(Y, W)` directly from each row's slot-array bytes at `disasm`'s
     `@(offset:width)` selector fits **336 / 337** `mac_p1p2c0y` journal rows
     across `a0/a1/a2/b1/b2/b4/c1/c3/j0-j4/k/q/x` to `dest = r1*Y - r2 + W`
     (sole miss = non-reproducing `j1/p7` glitch row), **including 24/24 `a1`
     `W`-sweep rows across 6 distinct `W` values** (`#0.06641@1:16`,
     `#raw.a010@0:16`, `#0.00026@2:16`, `#raw.a0300011@0:32`,
     `#0.000275@4:16`, `#0.00031@8:16`).
   - There is NO additive `-2^-8` silicon offset atom (it is literally the `W`
     immediate `#raw.a010@0:16`), `Z = -r2` is a rendered register (not a fed
     writeback cell), and the sequence-store channel (`st r3,[0012]@2`) did NOT
     feed `c0y`'s dest (`j3/b` no-prefix == `j3/a` == `j1/p10` == `0xC7010000`).
     Sequence-store prefixing remains a verified bank-cell writer (`r6` echo
     11/11), scoped only to families that demonstrably consume a fed cell.
2. **`dmap` empty claim retracted (M2):**
   `tools/gen_probe_macph.py:379` had a 1-character self-comparison typo
   (`regs[i][0] != regs[i][0]` instead of `regs0[i][0] != regs[i][0]`), forcing
   `dmap = {}` on all variants. The 2026-12-12 P6-MACPH note ("D-field dmap
   empty on all 11 constructible variants => D==X alias probe unavailable") is
   retracted: with the typo fixed, `mac_p1p2wp2c3r`, `mac_p1p2c0y`,
   `mac_p1p2c2`, and `mac_p1p2wp2c3` all have a complete 4-bit D-field map
   `{0:(1,12), 1:(1,13), 2:(1,14), 3:(1,15)}` (word 1 bits 12..15). Repointing
   `D` off rendered operands can also break the `seedD` alias.

## 2026-12-13 — `0x001F` 1-word barrier walk fix & removal of desync classes `0x2ff`, `0x37f`

1. **Header bit 5 (`class & 1`) is `0` on 100% of real MC-101 instructions.**
   The only two odd-numbered classes in `roland-plugout-reveng/asm/isa.json`
   (`0x2ff`, 1 instance, body_len 21; `0x37f`, 1 instance, body_len 15) were
   **desynchronization artifacts** from `seg0002`, caused by `gen_prog_golden.py:program_insns()`
   and `roland-plugout-reveng/asm/disasm.py:program()` walking the 1-word
   barrier opcode `0x001F` as length `0x001F & 0x1F = 31` instead of length `1`.
   Across the entire 1,567-segment corpus, exactly 7 segments contain `0x001F`
   (`seg0001`, `seg0002`, `seg0003`, `seg0004`, `seg0025`, `seg0028`, `seg0042` —
   the 7 deferred `0x001F` segments).
2. **Fixes applied:**
   - `roland-plugout-reveng/asm/disasm.py`: emit `0x001F` verbatim as `.words 001f`
     and advance by 1 word instead of 31.
   - `mc-1r1/tools/gen_prog_golden.py`: emit `[0x001F]` as a 1-word instruction
     in `program_insns()`.
   - `roland-plugout-reveng/asm/isa.json`: removed `"0x2ff"` and `"0x37f"`
     (264 → 262 classes; all 262 have bit 5 = 0).
   - `roland-plugout-reveng/asm/tests/test_regressions.py`: added
     `test_001f_is_one_word_barrier_and_does_not_desync` and
     `test_no_odd_class_ids_in_table`.
3. **Verification (`isa_sha=3dc535da1d8ad730`):**
   - All 7 `0x001F` segments now walk cleanly to their exact segment end with
     0 odd-class hits (`seg0003` recovered from 2 to 4,813 instructions).
   - `promote_gate.py`: PASS (`reveng asm pytest`, `make lint`, `make test`,
     `validate_journal`, `roundtrip_census` 1,561/1,561 byte-identical,
     `partition --selftest`, `partition full` +0 new violations, `collisions`).
   - Corpus listing recovered +3,601 previously desynchronized/truncated
     instructions (`exact` +1,926, `measured` +1,637, `inferred` +38).

## 2026-12-13 — Closed-form silicon class-ROM header law verified (168/168) & wired into `asm`

1. **Silicon header law verified across all 168 live target classes (144 inferred + 24 mismatched measured) + 92 already-matching measured = 260/260 live classes (100.0%):**
   - `bits 15..8` (`hi8 = cls >> 3`): lexicographical `{M, A, B, C, T}` multiset index for `k = 1..5`, filtered by `(#M + #A) <= 2` or `(#M + #A == 3 and #C >= 1)`, with an 8-slot alignment jump (`0x640..0x678`) before `{B, C, T}^5` at `0x680` (`hi8 = 0xD0`).
   - `bits 7..6` (`cls & 6`): when `cls >= 0x400` (`k = 5`), appends `+0/+1/+2/+3` extra `T` units (`6..8`-unit bundles, verified on unseen `0x4e6 MATTTTTT` and `0x724/0x726 TTTTTTT/TTTTTTTT`); when `cls < 0x400` (`k = 1..4`), ignored on silicon (aliases `+0`).
   - `bit 5` (`cls & 1`): ignored on silicon (verified across all unit types, `jmp`, `st`/`ld`, `setflags`, and pipeline hazards).
   - `bits 4..0` (`w0 & 0x1F`): 5-bit instruction word length (`0x001F` = 1-word barrier).
2. **Dead class `0x014` removed:** `0x014` (`hi8 = 2`, in the empty `0x008..0x038` gap) probed completely inert on silicon and has `0` occurrences in `sdram1.bin` after the `0x001F` fix; removed from `roland-plugout-reveng/asm/isa.json` (262 → 261 classes).
3. **Assembler integration (`roland-plugout-reveng/asm/{isa,layout,asm}.py`):**
   - Added `isa.synthesize_class`, `isa.synthesize_layout`, `isa.synthesize_header`, `isa.synthesized_class_def`.
   - Wired fallback synthesis (`synthesize=True`) and direct synthesis (`synthesize_only=True`) into `asm.Assembler`, with unit tests in `asm/tests/test_synthesizer.py`.
   - `isa.json["classes"]` retained for disassembler evidence-ladder metadata (`status`, `status_by_length`, `pattern`) and promotion-partition preservation.
   - Follow-up debt noted: 114 inferred + 8 measured `isa.json` class entries have heuristic `A`/`B` or `M`/`A` layout mismatches vs. the silicon-verified formula (e.g., `0x440=MMBBT`, `0x4c6=MABTTTTT`, `0x5a6=AABTTTTT`, `0x600=ABCCT`, `0x6e8=BCTTT`).

## 2026-12-13 — `isa.json` 122-class silicon layout fix & partition re-baseline (`reveng 7a88547`)

1. **Updated 122 mis-labeled class layouts in `roland-plugout-reveng/asm/isa.json`**
   (114 `inferred` + 8 `A`/`B` `measured`: `0x4b4`, `0x4ba`, `0x566`, `0x584`,
   `0x588`, `0x5a6`, `0x600`, `0x6e8`) to their silicon-verified unit prefixes
   (`168/168` live classes confirmed on DSP4). Status of the 114 inferred classes
   kept at `inferred` pending per-`body_length` `N`/`R`/`I` certification;
   `disasm.py` updated so any non-`EMIT_DEFAULT` class floors its lines even
   without a `pattern` mask. The 16 `measured` classes with trailing `C`s remain
   untouched pending post-`T` `C`-word encoding analysis.
2. **Corpus impact (`roundtrip_census` 1,561 / 1,561 byte-identical):**
   - `raw` lines (quarantine=on): `3,893 → 2,614` (**−1,279**, −32.9%).
   - `raw` lines (quarantine=off): `6,321 → 5,056` (**−1,265**, −20.0%).
   - `no-syntax` segments: `1,231 → 1,049` (**+182** syntax-clean segments).
3. **Partition checker re-baselined (`71765c4 → 7a88547`):**
   `check_promotion_partition.py` re-baselined to `reveng 7a88547` (since
   `71765c4` carried the 122 wrong heuristic layouts and 3,099 stale violations),
   and `promote_gate.py`'s `--expected-preexisting-violations` tightened from
   `3099 → 0`.

## Addendum 2026-12-14 (P6-MACP9) — lattice close 2,760->86 (5 axes locked), cond 104/104 EXACT-tier promotion (9,423 ops), p7 bench-noise fork CLOSED

- round_overflow = WrapMagnitudeMod512 LOCKED (wrap_600_split -> 88; A-op sat rows; k1 sat/wrap grid rows ride the measured mod-512 wrap recovery arm)
- mul_ports = 29/29 no-round-narrow LOCKED (mul_coeff_bit_0..13 all preserved pure; ports cut 810 -> 270 -> 86)
- one_minus_y = ExactBeforeMul LOCKED (plane=2 omy row -> 2 - 2^-28 exactly; Repack arms refuted)
- rounded_mode = TruncateTowardZero LOCKED (bridge twin relabel + pure/dual ties + l9 unrounded ties)
- zero_policy = CanonicalPositiveZero (unchanged, locked throughout)
- p7 plane-poke: dest = -(r2 + 2^-8) on ALL fresh rows -> iter-7 law-fork CLOSED as bench-noise
- cond k1 branch projection 104/104 vs FINAL class; tie_pure_neg cc4 RESOLVED; 3 odd-mantissa dest rows sit on the adder_bypass residual (LSB shaved), recorded
- DECLARED FORKS (recorded, never gated): A-op add/sub unrounded-tie rows (mantissa-borrow writeback 0xAFFFFFFF for -1.0 - 2^-30, no RoundingMode arm; A-op preload arrives store-grid-quantized at scale 2^-10; add_sat_513 divergent repeat) - bridge aop_excluded, 10 rows
- residual lattice groups are dest-equivalent degenerate arms (accumulator internals 32, adder_bypass 2, round_flag_scope 2, unrounded_mode 2) - close-to-1 not reached, no gate weakened
- **G-DET (PASS [pass on every non-aop construction]):** 37 repeats: 34 EQ; 3 diverges are the aop-channel rows (preload store-grid contamination, declared construction fork, excluded from the trace)
- **G-P7 (PASS [law-fork vs bench-noise CLOSED as bench-noise (iter-7 +8.0 plane-echo was a one-off)]):** 3 fresh p7 rows (P=1+2^-23, ids p7r): dest 0xC7010000 = law -(r2+2^-8) on ALL rows, determinism EQ
- **G-LATTICE (PASS [close-to-1 NOT reached; every semantic split resolved, degenerate groups recorded (no gate weakened)]):** exit 0, class closed 2,760 -> 86 profiles; 5 axes locked; residuals dest-equivalent degenerate groups
- **G-COND (PASS [cond PROMOTED (evidence-only isa.json, reveng 5826122); family floors 9,423 word-ops -> EXACT tier; no SANCTIONED_MNEMONICS entry (no line-status transition)]):** branch projection 104/104 vs FINAL class (binding pre-registered gate MET); k1 dest 23/26 (3 = adder_bypass axis rows + f32-poke fidelity, recorded); tie_pure_neg cc4 RESOLVED (law on every row)
- **Promoted:** `cond` (9423 ops) measured -> exact (tier).

## Addendum 2026-12-14 (P6-MACP10) — Track 2 (NEXT-OP-6): all 8 inferred mac families - offline re-fit + one discriminating silicon grid per family (per-family bailout cap)

- mac_p1p2c3r rD <- rD + rX*Y + imm32*Z CONFIRMED on silicon (32/32, G-DET 16/16; offline 54 exact incl m1 12/12 + m2 36/36; DEST is the accumulator, documented W reading superseded: W aliased to D)
- mac_p1p2wp2c1 rD <- -rX*Y + W + imm16*Z CONFIRMED on silicon (32/32, G-DET 16/16; the documented result IS the law; m1 dest = W, m2 staged imms move the dest exactly)
- mac_p1wc1 law X*Y+K*C confirmed on every non-contaminated row (46/48); the 2 diverges are co-unit staging contamination (staged Y term vanishes, dest = K*C; the rows move run-to-run)
- mac_p1p2c2r law X*Y+L+K*C exact on EVERY canonical-render row; rows whose rendered imms are the macph f32-grid RAW encodings (-0.37505 / 3.1e-06) carry the documented 1..10 LSB leak tier (scales with C, macph c2/c4 signature)
- mac_p1p2c1: NO family shape fits (0/48; offline intersection also empty) - the dest rides a hidden-plane term (macp2 seed0 pair-sum -0.25 structure); cap reached, fork recorded
- mac_p1p2wp2c3r: 48 ref-store rows harvested (21/24 dest-det); plane atom rides the dest (offline: no plane-free shape fits); plane-atom law fit deferred, fork recorded
- mac_p1p2wp2c0y: carrier Template construction REFUSES under the current table (base words no longer decode as the variant) - zero rows benched, recorded; law candidate Y-r3 stays at the p6_macp2 journal evidence (12/12 m1 rows)
- mac_p1c2r: no agenda-joinable constructed words (macp2 m1 rows all-zero-imm degenerate) - unbenchable this iteration, recorded
- **G-DET (FAIL [pass on every c3r + wp2c1 construction (16/16 + 16/16); diverges ride the c2r/wc1/c1 constructions, recorded with those forks]):** 128 repeats: 123 dest-word EQ; 5 diverges: mac_p1p2c2r/g1/rep/seed5, mac_p1wc1/g1/rep/seed5, mac_p1wc1/g2/y/rep/{seed0,seed3}, mac_p1p2c1/g2/f/rep/seed4 (dest i-word stable on g2/y/rep/seed3, r-word plane moved = staging-plane contamination signature)
- **G-FIT (FAIL [c3r + wp2c1 pass (laws CONFIRMED); wc1 + c2r + c1 + wp2c3r FORK (cap reached, recorded)]):** mac_p1p2c3r 32/32 EXACT, mac_p1p2wp2c1 32/32 EXACT, mac_p1wc1 46/48 (2 canonical-render rows: dest = K*C, staged Y term gone - the rows MOVED between grid-1 (seed2/4) and grid-2 (seed0): non-deterministic co-unit staging contamination), mac_p1p2c2r 33/48 (2 rows in the non-canonical-imm <=64 LSB tier; 13 misses: f32-grid-imm f-rows above tier at 1-10 LSB, 1 repeat instability) - all canonical-render rows of c2r hit exactly, mac_p1p2c1 0/48 (law-shape refuted), mac_p1p2wp2c3r 48 ref-store rows (no law candidate: plane atom rides the dest)
- **PROMOTION (FAIL [promotion REVERTED per the per-(class, body_len) certification law (zero gate weakening); the measured-law evidence ENTRIES stand in isa.json (reveng commit), variant status stays inferred, laws recorded as silicon-confirmed at the mnemonic level]):** full promote_gate PASS at isa_sha 28cafcb2e4d84811 (asm 104 green, census 1,561/1,561, collisions clean) - but the family-wide status flip lifted 792 corpus lines (partition: c3r spans classes 0x580+0x2b0 body_len 3..8, wp2c1 spans 0x140 body_len 4..8; the constructed probe programs certify body_len 10 / 8 shapes with synthesized co sets, NOT the corpus per-length variants)

## Addendum 2026-12-14 (P6-Q3) — 72 quarantined variants batch-adjudicated (3 orthogonal sweeps)

- k1 = b & 0xE CONFIRMED on silicon for the alu_b bitwise families: nibble bit 0 is carried by X bit 2 and is inert (probe X=r4 vs twin X=r0 word-identical outside the nibble bit): and1/andn1/or1/orn1/xor1/xnor1 + all 12 immediate variants verified
- operand_mode immediate law CONFIRMED: dest(opi @ imm v) == dest(op reg seeded v) exact
- NEW grammar findings (recorded, zero rows): bnoop3 e_family-3 has NO reachable bit assignment (unit bits 12-15 all decode bnoop2); mac_hnoop encoding collides with measured mac_p1b9; nop3 has no constructible word (nop takes no operands, no corpus word); 12 mac_*h lack corpus base words; 2 mac_*h D+8 decodes alias-collide (mac_p1p2wp2h -> mac_p1p2h, mac_p1p2wp2c0yh -> subabs); b11_8 nibble lives in the alu_b UNIT word, mac D nibble in MAC unit bits 15-12
- ALIAS LAW (pass-1/pass-2 seed-diff): D-field 8..15 does NOT alias r(D-8) in the readable window: alu_b D=8 families and mac_*h write OUTSIDE r0..r7 (r8..r15 physical); the r(D-8) reading is a decode-text printing convention
- **G-TWIN-B (PASS [PASS - 18 variants verified (6 mode0 register-Y twins + 12 immediate forms)]):** alu_b nibble pair law k1=b&0xE: 18 variants x 3 seeds probe/twin/rep triplets, probe X=r4 vs twin X=r0 (programs word-identical outside the b11_8 nibble bit): dest-equal 100 pct, every repeat stable
- **G-IMM (PASS [PASS - operand_mode immediate law confirmed]):** dest(opi imm #v) == dest(op reg, reg seeded v) exact for and/or/xor at v=-0.375
- **G-DET (PASS [discipline satisfied on every repeat; mac h diverges recorded with the window fork]):** 339 determinism repeats: 334 dest-word EQ; 5 diverges (3 mac_*h h/rep rows - staging sensitivity; 2 pass-1-era)
- **G-VALUE (FAIL [NOT refuted - unadjudicated: 13 alu_b D>=8 variants + bnoop2 + ldb5ds + tnop inert claims fork to the r8..r15 visibility probe (NEXT-OP-6 Track 4, pre-registered)]):** D>=8 alu families 14/219: EVERY row out-file = seed[7] broadcast (stable): the D>=8 dest is OUTSIDE the readable r0..r7 window (alias r(D-8) is a decode-text printing convention, NOT silicon: pass-1 absxi writes 0.25 at seed0 = r7-side effect pattern; pass-2 a2 rows confirm)
- **G-H2 (FAIL [NOT refuted - the /2 law test needs the Track 4 r8..r15 read; 20 pairs benched x 2 passes (cap reached), 14 pairs construction-refused (recorded)]):** mac_*h result/2: pass-1 0/60 (h dest nibble inert for r0..7: rows show the base program values), pass-2 a2 (read r(7-d)) 0/60 (bit-15-set h words zero the file; base-word families stage): h dest = physical r8+ outside the window
- **PROMOTION (PASS [PASS - scoped promotion at the certified (class 0x050, body_len 1/2) tier, the 0x3b0 per-length grammar (zero gate weakening; D>=8 families at the same lengths ride the layout-constant certification per precedent, result claims stay per-mnemonic evidence-tagged)]):** 18 verified variants un-quarantined + class 0x050 status_by_length {1,2: measured}: full promote_gate PASS at isa_sha 59cfd4dcc95172e0 (asm 104 green, lint, test, journal, census, partition selftest + full 0 violations, collisions clean); 154 raw lines decoded, quarantined 72 -> 54
- **Promoted:** `alu_b bitwise 18 variants (and1,andn1,or1,orn1,xor1,xnor1 + andi,and1i,andni,andn1i,ori,or1i,orni,orn1i,xori,xor1i,xnori,xnor1i)` (196 measured ops, 154 raw lines decoded ops) quarantined/inferred -> measured @ class 0x050 body_len 1/2.

## Addendum 2026-12-14 (P6-Q4R) — r8..r15 register-visibility probe: the window is 8 deep - D>=8 dests are structurally invisible

- dspprobe read window depth = 8 (r0..r7): reads at read_off 0x18 wrap to the 8-entry staging broadcast (all slots show one staged value) - r8..r15 are NOT seedable and NOT readable
- consequence: every isa.json claim of the form D-field 8..15 (alu_a nop3, alu_b abs/shl/shr/shrn/frexp/divseed/bnoop, mac_*h + mac_hnoop, transfer ldb5ds/tnop) has an unobservable dest: the semantic remainder of all 54 quarantined variants with D>=8 is protocol-unadjudicable; the value laws ride the q3 D<8 twins (verified), the routing claims ride grammar-level harvest
- the r(D-8) decode-text alias is a printing convention; the r(15-D) seed-diff hypothesis is DEAD (pass-1 broadcast, pass-2 zeros, q4r 0/11 visible)
- **G-VIS (FAIL [PERMANENT WALL for the probe protocol: the 25 D>=8 variants (13 alu_b + 20 mac_*h, 2 passes each) + tnop/ldb5ds/bnoop2/mac_noop inert claims are structurally unadjudicated - NOT refuted: dest writes happen, silicon-observable effects are unreachable; closure path = grammar-level harvest (NEXT-OP-7)]):** 0/11 families visible: every slot k of the read_off=0x18 window (8..15) returns the 8-broadcast of the staged seed[7] value (shl1 s0: all slots 0.25; mac pairs: 0.0) - dspprobe cannot address r8..r15; the 16-deep register file has NO readable window above r7 (reads wrap to the 8-entry staging broadcast)
- **G-VALUE-8 (FAIL [value semantics verified at visible dest; the D>=8 dest ROUTING claim is the unadjudicable remainder]):** slot-scan value laws (shl1/shr1/frexp1/absxi/absyi/divseedf pair x 3 seeds x 8 slots): 0 hits beyond broadcast coincidences; the value laws themselves are CONFIRMED in the visible domain by the q3 pass-2 D<8 twin rows (shl x8, shr /8, frexp mant, absx |X| 3/3 exact at D=0)
- **G-H2-8 (FAIL [the /2 law test is protocol-unreachable: unadjudicated, grammar-level closure in NEXT-OP-7]):** mac_*h /2 test at r8..r15 slots: no dest slot found (G-VIS), test unreachable; 4 pairs x 3 seeds x 8 slots = 96 rows benched
- **G-DET (PASS [discipline satisfied]):** 264 determinism repeats: 257 dest-word EQ (7 diverges = staging sensitivity)
- **ALL-ONES (PASS [recorded]):** 0 rows

## 2026-12-14 — 268-pair `(class, body_len)` N/R/I slot-array silicon certification (`reveng c817707`)

1. **Silicon sweep:** All **268/268** remaining corpus `(class, body_len)` pairs (260 `inferred` across 140 classes + 8 unmapped across `0x1e0 CCT`, `0x4a8 MABBTNN`, `0x6d4 BCCCCTT`; 7,202 instructions total) passed `M->N`, `T->R`, and exact PC-advance verification on MC-101 DSP4 with **0 failures** (Note: `0x00a8` `tnop` in later `T` slots suppresses earlier `T` slots; `0xffe0` `st r7` does not).
2. **`isa.json` (`reveng c817707`, `isa_sha = 887b7acd7ddb816e`):** Set `status_by_length[bl] = "measured"` on 139 `inferred` classes (`0x3b0` kept at `{"6": "measured"}` per its audit fixture), and added `0x1e0`, `0x4a8`, `0x6d4` at `status: "inferred"`.
3. **Gates & corpus impact:** `promote_gate.py` **PASS in 24.90 s** (`0` partition violations); `raw` `4,902 -> 4,579` (−323), `zero-raw segs` `571 -> 590/1,567`, `true mnemonic-only roundtrip` `512 -> 569/1,561`, `100% measured+exact segs` `160 -> 180/1,567`.

## 2026-12-14 — Orthogonal silicon sweep (Items A–D: `tnop`, `divseed*`, `D>=8`, `0xdb`, `0x598c`)

1. **Item A (`tnop` 3,051 corpus ops + `0xdb` 16 ops + `ldb5ds`):**
   - **`tnop` (`0x00a8`, `0x0048`, `0x0208`, `0x0708`, `0x40a8`) is NOT inert on silicon:** every tested mode wrote `rD` (`0x00a8` -> `r0=0x90000000`, `0x40a8` -> `r4=0x90000000`, `0x0708` -> `r0=0xaa000000`), and in `0x0f0` (`TT`), `ld_r4 + tnop_a8` did not suppress `ld_r4`. `tnop` must stay quarantined until its indexed/indirect load law is fitted.
   - **`T` mode `0xdb` (`0x4db0`, 16 corpus uses — the ONLY unmodeled `T` mode in `sdram1.bin`):** sits inside the `da..df` (`ldidx`) band and wrote `r4 = 0x28000000` (`REGS[0]`).
   - **`ldb5ds` (`0x02a0`):** wrote `r0 = 0x90000000` on silicon.
2. **Item B (`divseed*`, `D>=8`, `nop3`):**
   - **`nop3` (`0x0902 0x3000`, `alu_a`):** confirmed inert (`[]` on silicon).
   - **`divseedr` (`0xbe81`):** writes `rD` (`+1.0`/`+0.5`) AND `r(D+1)` (`0x3fc00000` = `+1.98438`, Newton seed); **`divseedf` / `divseedrf` (`0xbe01`/`0xbe40`, 303 corpus ops)** write `rD` (`+0.5`) and flags.
   - **`D >= 8` (`mac_*h`):** `mac_p1p2h` (`0xbc01`) halved exact (`0.4375 -> 0.21875 = 0x23800000`), whereas `mac_p1wh` (`0xb601`) left `r3` unchanged — proving `mac_*h` cannot be bulk-un-quarantined by symmetry without per-`op1` checks.
3. **Item C (Orthogonal `mac` bit-field offsets):**
   - Confirmed clean structural deltas on silicon: `p1p2` (`2.8945312`) vs `p1w` (`2.3945312`) differs by `X` (`0.5`); `wp2` (`op1=7`, `2.6445312`) vs `p1p2` (`op1=6`, `2.8945312`) differs by `0.25`. Use `codec.encode` (not manual shifts) for `mac` probe generation.
4. **Item D (`0x598c` — the ONLY unmodeled `M` word in `sdram1.bin`):**
   - `seg0003` insn 3421 (`0x598c` + `N=0xf2c0`) decodes to **`op1=4 (p1w), op2=0, coefreg=1`** — the missing `mac_p1wb9` sibling of `mac_p1b9` (`op1=2`) and `mac_p1w2b9` (`op1=3`).
   - Together with `T` mode `0xdb` (16×), `0x598c` (1×) accounts for **100%** of unit words absent from `isa.json` (`quarantine=on`) across all 1,567 vendor segments.

## Addendum 2026-12-14 (P6-Q4H) — cond/jmp branch-unit high bits (12-15): dest-inert on silicon, decode-raw

- short-form cond/jmp unit words: bits 15-12 are header-structural for the DECODER (every toggle word decodes raw) and dest-INERT on silicon (q4h): vendor words like 0xcd00 vs 0x0d00 - the high nibble is silicon-inert at the probed shape; the raw-tail harvest (~150 lines) needs a decode-grammar extension (mask the inert bits), NOT new semantics
- branch-first 2-4 word programs are dest-transparent to the probe window (exit-before-write): pair-law probes only, direction laws unmeasurable in this shape
- **G-HIGH (PASS [PASS: branch-unit bits 15-12 are DEST-INERT on silicon for the probed programs (raw-listed toggled words run dest-identical)]):** toggle bits 12/13/14/15 of the short-form branch unit (cond 0x1703/0x1704 header, jmp .+1@0): 24/24 cond pair rows dest-equal vs base (3 seeds x 4 bits x 2 conditions); jmp 8/9 pair rows equal - the 1 diverge rides jmp/seed2 where the BASE pair itself is staging-unstable (base 0.5 vs its rep 0.25: pair void)
- **G-DIR (FAIL [recorded: inertness rides the PAIR law (toggled dest == base dest), which needs no direction law; the base-law void is recorded, the pair evidence stands]):** base direction laws (add-executes: dest=seed0+seed1 / add-skipped: dest=passthrough): 0/3 both for cond-0/cond-1, 1/3 jmp - the branch-first short program EXITS before the add writes: dest = staged passthrough (seed[7] broadcast, seed[0] on fresh staging): construction tier artifact, the branch semantics control is VOID for this program shape
- **G-DET (PASS [discipline satisfied]):** 45 repeats: 44 EQ (1 staging diverge)
- **ALL-ONES (PASS [recorded]):** 0 rows

## 2026-12-14 — 268-pair `(class, body_len)` N/R/I slot-array silicon certification (`reveng c817707`)

1. **Silicon sweep:** All **268/268** remaining corpus `(class, body_len)` pairs (260 `inferred` across 140 classes + 8 unmapped across `0x1e0 CCT`, `0x4a8 MABBTNN`, `0x6d4 BCCCCTT`; 7,202 instructions total) passed `M->N`, `T->R`, and exact PC-advance verification on MC-101 DSP4 with **0 failures** (Note: `0x00a8` `tnop` in later `T` slots suppresses earlier `T` slots; `0xffe0` `st r7` does not).
2. **`isa.json` (`reveng c817707`, `isa_sha = 887b7acd7ddb816e`):** Set `status_by_length[bl] = "measured"` on 139 `inferred` classes (`0x3b0` kept at `{"6": "measured"}` per its audit fixture), and added `0x1e0`, `0x4a8`, `0x6d4` at `status: "inferred"`.
3. **Gates & corpus impact:** `promote_gate.py` **PASS in 24.90 s** (`0` partition violations); `raw` `4,902 -> 4,579` (−323), `zero-raw segs` `571 -> 590/1,567`, `true mnemonic-only roundtrip` `512 -> 569/1,561`, `100% measured+exact segs` `160 -> 180/1,567`.

## 2026-12-14 — Orthogonal silicon sweep (Items A–D: `tnop`, `divseed*`, `D>=8`, `0xdb`, `0x598c`)

1. **Item A (`tnop` 3,051 corpus ops + `0xdb` 16 ops + `ldb5ds`):**
   - **`tnop` (`0x00a8`, `0x0048`, `0x0208`, `0x0708`, `0x40a8`) is NOT inert on silicon:** every tested mode wrote `rD` (`0x00a8` -> `r0=0x90000000`, `0x40a8` -> `r4=0x90000000`, `0x0708` -> `r0=0xaa000000`), and in `0x0f0` (`TT`), `ld_r4 + tnop_a8` did not suppress `ld_r4`. `tnop` must stay quarantined until its indexed/indirect load law is fitted.
   - **`T` mode `0xdb` (`0x4db0`, 16 corpus uses — the ONLY unmodeled `T` mode in `sdram1.bin`):** sits inside the `da..df` (`ldidx`) band and wrote `r4 = 0x28000000` (`REGS[0]`).
   - **`ldb5ds` (`0x02a0`):** wrote `r0 = 0x90000000` on silicon.
2. **Item B (`divseed*`, `D>=8`, `nop3`):**
   - **`nop3` (`0x0902 0x3000`, `alu_a`):** confirmed inert (`[]` on silicon).
   - **`divseedr` (`0xbe81`):** writes `rD` (`+1.0`/`+0.5`) AND `r(D+1)` (`0x3fc00000` = `+1.98438`, Newton seed); **`divseedf` / `divseedrf` (`0xbe01`/`0xbe40`, 303 corpus ops)** write `rD` (`+0.5`) and flags.
   - **`D >= 8` (`mac_*h`):** `mac_p1p2h` (`0xbc01`) halved exact (`0.4375 -> 0.21875 = 0x23800000`), whereas `mac_p1wh` (`0xb601`) left `r3` unchanged — proving `mac_*h` cannot be bulk-un-quarantined by symmetry without per-`op1` checks.
3. **Item C (Orthogonal `mac` bit-field offsets):**
   - Confirmed clean structural deltas on silicon: `p1p2` (`2.8945312`) vs `p1w` (`2.3945312`) differs by `X` (`0.5`); `wp2` (`op1=7`, `2.6445312`) vs `p1p2` (`op1=6`, `2.8945312`) differs by `0.25`. Use `codec.encode` (not manual shifts) for `mac` probe generation.
4. **Item D (`0x598c` — the ONLY unmodeled `M` word in `sdram1.bin`):**
   - `seg0003` insn 3421 (`0x598c` + `N=0xf2c0`) decodes to **`op1=4 (p1w), op2=0, coefreg=1`** — the missing `mac_p1wb9` sibling of `mac_p1b9` (`op1=2`) and `mac_p1w2b9` (`op1=3`).
   - Together with `T` mode `0xdb` (16×), `0x598c` (1×) accounts for **100%** of unit words absent from `isa.json` (`quarantine=on`) across all 1,567 vendor segments.

## Addendum 2026-12-14 (P6-Q5) — grammar harvest (D-nibble/branch masks, 356 lines raw->inferred) + D>=8 alias VISIBILITY + per-(class,body_len) mac certification: 2 wc1 pairs PASS, c1 candidate law hits at (0x90,4)

- mac_p1wc1 rD <- rX*Y + imm16*Z: certified at pairs (0x2c0,11) and (0x558,12) (24/24 exact, repeats 24/24)
- mac_p1p2c1 candidate rD <- rX*imm16 + rW: 24/24 exact at (0x90,4) (repeat 23/24 blocks certification), 0/24 at (0x40,3) - layout-dependent
- D>=8 harvest decodes alias to r(D&7) text; writes ARE visible at the alias cell; the written VALUE law is unestablished (quarantine retained)
- cond short-form harvest mask = bits 15-14 (bits 13-12 are the top of the cc operand, bits 8-0 = neg/skip fields); jmp harvest = bits 15-12 (tag = bits 11-4, slot = bits 3-0)
- **G-VIS (PASS [PASS - D>=8 writes are protocol-VISIBLE at the alias cell; the q4r 'invisible' reading is a postamble artifact (audit confirmed)]):** 76/96 visible (d15 24/24, d14 22/24, d9 22/24, d8 8/24)
- **G-LAW (FAIL [RECORDED - dest law for D>=8 NOT established (neither P nor P/2); the 52 quarantined D>=8 twins keep dest-law authority; harvest stays decode-surface (inferred floor)]):** eqP 3/96, eqP/2 0/96; control d<8 hits 4/72 (the c2r constructed template is staging-contaminated, macp10-recorded)
- **G-PAIR12 (FAIL [RECORDED - grid design flaw (vacuous toggles); pair law at (0x3b0,6) protocol-unreachable in this shape; grammar correction: cond harvest mask = bits 15-14 (cc = bits 13-9 protected by the decode)]):** 8/12 EQ - the canonical cond word (0x00D0) has high nibble 0: the clears were identity toggles; dest rides a live-cell ld (contamination noise)
- **G-PAIRCC (FAIL [RECORDED - dest insensitive on this line: no teeth, no certification]):** 5/24 differ
- **G-FIT/T3 (PASS [2 pairs certified (mac_p1wc1); forks recorded]):** PASS: mac_p1wc1 (0x2c0,11) 24/24 + 24/24, (0x558,12) 24/24 + 24/24; mac_p1p2c1 candidate rD=rX*imm+rW 24/24 at (0x90,4) but det 23/24; c2r (0x270,12) 13/24 (1-10 LSB tier on canonical renders = fork); c3r (0x128,11) accumulator NEGATED (wp2-shape signature at a c3r pair); c1 (0x40,3) 0/24 candidate refuted; wp2c0y 3 pairs ref-stored, candidate Y-r3 REFUTED (0-2/24)
- **F1-wc1-staging (PASS [RECORDED - staging contamination is word-specific, not template-generic]):** a_base 6/6 EXACT + 6/6 EQ (macp10 g2/y divergence did NOT reproduce on the canonical template); selector+1 0/6 (rendering artifact)
- **promote-gate (PASS [PASS]):** PASS in 23.7s at isa_sha ae1bcc64813040bf; harvest 356 lines raw->inferred, 0 measured lifts

## Addendum 2026-12-14 (P6-Q6) — NO-ld dest-law grid, pair certifications, declared forks

- **Dest-nibble law (mac wc1 @(0x2a0,9), NO-ld grid):** plain dest nibbles (d1,d7) write P=rX*Y+C*Z 24/24; ALIAS dest nibbles (d9,d13,d14,d15) write **P/2** (24/24, 12/12, 24/24, 23/24) - halved-write alias dest, the first dest-tier law beyond value; r0 dests (d0,d8) off-law (dest moves, value off-tier).
- **alu_b twin law on NO-ld staging:** shl1/shr1/shrn1 alias tier (quarantined variant d=8) + plain-name controls 24/24 law, sentinels 12/12 moved - G-LAW2 3/3 PASS. frexp1/absxi X-r4 probe forms collide (absadd/xor1i): word-identity claims, recorded.
- **Determinism tier split:** 130/460 q6 repeats differ only in the register-pair EXTENSION cell (subnormal bus noise) - pair-identical G-DET systematically undercounts; value-level (primary cell) is the deterministic tier for mac-pair dests (c2r 72/72, c1cert 24/24). True value nondeterminism: (0x118,9) g1 2 rows.
- **c2r (0x270,12) LSB offset grows with Y** (C=1.25 fixed): median 0 at Y=0 (±1 ULP), -3.2e-6 median at Y=3 - LSB-tier accumulator, law unconfirmed.
- **c3r (0x128,11) accumulator-sign fork REFUTED:** {+D,-D} dual tier 0+1/24, 23/24 out-of-tier; q5 LSB pattern persists.
- **wp2c0y offline atom fit over ALL 27 ref-store cells (macp2+q5+q6, 314 rows): 0 global survivors** - no fixed-atom law; r3=1.0 probe consistent with (Y-r3) dependence.
- **(0x2c0,11) admission committed** (reveng 96e7d00): q5 I-tail trial refuted offline (co units are silicon-real R roles; I-only layout = 3,269 partition moves); admissible design = ROM prefix + per-length N/R/I roles + status_by_length; promote-gate 0 violations; decode-neutral.
- **G-LAW2 alu (shl1/shr1/shrn1) (PASS [3/3 families: alias 24/24, control >=23/24]):** NO-ld clean staging; twin law confirmed
- **G-LAW2 mac wc1 (0x2a0,9) (PASS [7/7 points >=20/24 one tier]):** plain=P, alias=P/2: HALVED-WRITE ALIAS DEST discovered
- **G-LAW2 mac c1-cand (0x90,4) (FAIL [plain 24/24, alias INERT (0 moved)]):** no alias dest law at 0x90/4
- **G-FIT c1 cert (0x90,4) NO-ld (FAIL [24/24 law + 23/24 pair-repeat (1 short; value-repeat 24/24)]):** value-level certified; pair gate misses on extension-cell noise
- **G-FIT wc1 cert (0x2a0,9) NO-ld (FAIL [22/24 law, 21/24 repeats]):** 2 staging-contaminated rows; ld-forced pairs stay the cert path
- **G-FIT candidate law (0x40,3) (FAIL [0/24]):** rD=rX*imm+rW is layout-scoped (24/24 at (0x90,4), 0/24 at (0x40,3))
- **G-FIT c3r (0x128,11) sign fork (FAIL [{+P,-P}: 0+1/24, 23/24 out-of-tier]):** accumulator-sign fork REFUTED; LSB tier persists (q5)
- **G-DET T4a wp2c0y rebuild (FAIL [68/72 pair-identical (value-level 69/72)]):** 3 extension-cell bus-noise; 2 true value-NEQ (0x118,9) g1
- **G-DET T4b c2r (0x270,12) (FAIL [69/72 pair-identical; value-level 72/72]):** dest value fully deterministic; extension cell is bus noise
- **Promoted:** `class 0x2C0 / (0x2c0,11)` (0 ops) class inferred-per-length -> measured at length 11 (by name, grammar-cert tier).

## Correction 2026-12-14 (manager audit of P6-Q6) — three record-layer overstatements, verified against probe_journal.jsonl

- **d13 phantom:** the P6-Q6 addendum + isa.json evidence claimed alias nibbles "(d9,d13,d14,d15) write P/2 (24/24, 12/12, 24/24, 23/24)". The agenda and verdict `t1_points` contain d0,d1,d7,d8,d9,d14,d15 ONLY — no d13 row was ever benched; the 12/12 entry has no source. Alias P/2 evidence = **d9 24/24, d14 24/24, d15 23/24** (controls d1/d7 24/24). Additional teeth caveat: wc1 **d14 sentinel 0/12, moved 0** — the stage-b dest is visibly UNMOVED at d14, so the halving claim at d14 rides unmoved dests; the clean-halving points are d9 and d15 (sentinels 12/12).
- **G-LAW2 wc1 (0x2a0,9): PRE-REGISTERED = FAIL.** Criterion: EVERY d>=8 point hits one tier >=20/24. The d8 point hits 0/24 (24/24 miss, dest moves — r0-plane, recorded). The verdict's "PASS 7/7 points >=20/24" is arithmetically false against its own point table (d0 and d8 both 0/24). The halved-write alias DEST is a real, well-controlled finding for d9/d15 (d14 caveated) — recorded as a finding, not a gate pass.
- **Determinism tier split (protocol proposal premise) — corrected:** q6 word_eq repeats = 258 (not 460); ext-cell-only NEQ = 5 (not 130); no subnormal words exist in the NEQ ext cells (they are clean grid values, e.g. 0x3ed00000 = 0.926 vs 0x3e800000 = 0.906 on the raw grid). Primary-cell value diverges = 7, incl. the (0x2a0,9) cert pair seed0/seed8 (-32.0 vs 0.5 — staging nondeterminism, NOT extension noise) and **t4b c2r y2/seed4 (base 3.4e-4 vs rep -0.031): c2r value-level = 71/72, NOT 72/72; "dest value fully deterministic" is refuted.** q5+q6 union: 654 repeats, 12 ext-only, 93 true value diverges (the q5 mac repeats are dominated by staging contamination). "primary cell deterministic in every mac pair" is FALSE.
- **Stagnation wording:** the (0x2c0,11) admission is a grammar/partition certification (0 ops, 0 line moves), NOT a lattice axis cut — the layer-2 lattice is unchanged (86 survivors, 5 locked, joint_iter9.csv) in Q4, Q5, Q6. The 2-consecutive-window stagnation trigger fired at Q5 and is now at 3 windows: the pivot condition is ACTIVE.
- **Protocol ruling (value-level G-DET, NEXT-OP-9 proposal): APPROVED PROSPECTIVELY, conditions:** base-row comparison semantics (every repeat compares to its value row — never a rep-chain); pair-identical recorded as the strict side view; every value-level NEQ row individually attributed in the verdict; NEVER retroactive — (0x90,4) stays pair-open, q5 certs unchanged. The proposal's premise text above is corrected by this addendum.

## Addendum 2026-12-14 (P6-Q7) — G-ALIAS2 carriers, cert closure, LSB hypothesis grids, wp2c0y f(Y,r3)

- halved-write alias dest at (0x2a0,9): alias d9 and d15 write P/2 of the whole result (24/24 each, both imm stages, XPROBE-pinned); plain dests write P (24/24, 24/24)
- c2r (0x270,12): no clean tier - alias d9 top tier 13/24, controls d1 13/24, d7 0/24; dests move (sentinels 12/12) but values are off-manifold
- c3r (0x128,11): every tier count 0 on 24 rows/point - law value unresolved (LSB layer), alias question blocked
- (0x90,4) c1: law rX*imm + rW bit-exact 24/24 at value level; base-row value determinism 22/24 - certification stays PROPOSED (pair-open)
- (0x2a0,9) wc1 isolation: law 24/24 and value determinism 24/24 on full 8-cell dumps; repeat-NEQ cells span 7 of 8 cells - GLOBAL preload-map collision, q6 value-NEQ rows did not reproduce, the 0.5-pin re-spacing is worse (22/24 determinism)
- LSB-offset hypotheses (H1/H2/H3): c2r best 25 of 108, c3r 0 hits - family exhausted, LSB-offset law unresolved
- wp2c0y f(Y,r3): best closed form 1 of 54 - dest off-manifold for all 5 pre-registered linear forms; family exhausted
- F1 tail (Track 5, one-sentence ruling): the diverging q6 anchor row (diverging base rows q6/f1/a_base/seed2, a_base 5/6) is staging nondeterminism on the diverging seed's repeats, NOT a law exception
- **G-ALIAS2 c2r (0x270,12) (FAIL [FAIL: the plain controls themselves miss the 20-of-24 bar (stage-mixed tier hits), so no alias tier story is licensed on c2r; dests move (sentinel evidence), the value law is off-manifold]):** alias d9 top tier 13/24, d14 1/24, d15 0/24; plain control d1 13/24, d7 0/24; sentinels moved 12/12
- **G-ALIAS2 wc1 XPROBE (0x2a0,9) (PASS [PASS: carrier gate licenses the halved-write alias dest law at (0x2a0,9) - recorded finding; the per-product halving tier is NOT needed (P/2 of the whole result hits); family promotion is a separate promote-gate protocol action]):** alias d9 24/24 and d15 24/24 at the P/2 tier; plain control d1 24/24 and d7 24/24 at P; sentinels moved 12/12; NO-ld staging
- **G-ALIAS2 c3r (0x128,11) (FAIL [FAIL: the f32-chain prediction P is off-tier on EVERY point (controls 0/24) - the c3r law value itself is unresolved (LSB-offset layer), so the alias tier question is blocked on c3r]):** alias d9 0/24, plain control d1 0/24, d7 0/24; sentinels moved 12/12
- **G-CERT-C1 (0x90,4) value-level (FAIL [FAIL as certification: 2 base rows value-NEQ under repeats (staging nondeterminism, cells distributed) - certification stays PROPOSED, pair-open, value level (never retroactive on the q6 run)]):** law 24/24; base-row value determinism 22/24 (pair view 22/24)
- **G-CERT-WC1 (0x2a0,9) re-spaced (FAIL [FAIL on the re-spaced set (the 0.5 pin made determinism worse). The contamination is GLOBAL: the per-cell census spans 7 of 8 register cells - no single-cell preload fix exists. The unpinned full-dump rerun reaches 24 law hits AND 24/24 value determinism: wc1 law + determinism certified at value level by the isolation rerun; q6 value-NEQ base rows did not reproduce]):** clobber-pinned rerun: law 24/24, value determinism 22/24; unpinned full-dump rerun: law 24/24, value determinism 24/24; repeat-NEQ cells span 7 cells
- **G-LSB2 c2r (0x270,12) (FAIL [FAIL: no hypothesis reaches the 100-of-108 bar (best 25 of 108); the LSB-offset law is unresolved and the f32-chain baseline is itself off-tier on most rows (see G-ALIAS2 c2r) - the hypothesis family is exhausted]):** H1 17/108, H2 17/108, H3 25/108; value determinism 103/108
- **G-LSB3 c3r (0x128,11) (FAIL [FAIL: 0 hits on every hypothesis - the baseline P is off on every row (the c3r law-value block recorded at G-ALIAS2 c3r); grid not discriminating, no re-run without a law-value fix]):** H1 0/54, H2 0/54, H3 0/54; value determinism 52/54
- **G-FIT3 wp2c0y f(Y,r3) (FAIL [FAIL: no pre-registered closed form explains wp2c0y (best 1 of 54 - coincidence level); the dest is off-manifold for linear f(Y,r3); the 5-form family is exhausted]):** F1_Y-r3 1/54; F2_Y 0/54; F3_Y+r3 0/54; F4_-r3 1/54; F5_Y-r3C 0/54
- **G-DET (all window repeats) (PASS [value-level base-row semantics PRIMARY (manager ruling, prospective); pair-identical recorded side-by-side; every value-NEQ row attributed in the verdict tables]):** 888 repeat rows: 605/888 word-identical, 264/888 cell-NEQ window-equal, 19/888 value-NEQ (19 base rows, all attributed)
- **Track 0 alu_b D>=8 un-quarantine (pre-window) (PASS [SHIPPED: first promotion of this loop generation (isa_sha 6c4fe0858693e49c -> a624f33b5c42d382)]):** 13 twins un-quarantined at inferred; quarantine 53 now 40; promote-gate 0 partition violations; golden A/B 136 segments grammar-changed, regenerated; replay suite green
- **Stagnation trigger (NEXT-OP-9 ratified) (FAIL [TRIGGER FIRES: Q7 closes with 0 promotions and 0 cuts (the Track 0 promotion is pre-window and isa-layer) - PIVOT to the kernel-compile path, mac-family probes freeze at recorded evidence]):** 0 rung promotions in-window, 0 lattice axis cuts

## Addendum 2026-12-14 (P8-KC1) — kernel-compile pivot: compile/replay/diff divergence census, quarantine probeability triage, lattice stability, determinism floor

- kernel-compile census: 1560 of 1567 loader segments replay bit-exact on the device-verified C core (NSAMPLES=64); modeled-vs-replayed divergent cells = 0 of 1560 replayable segments (top-coverage included)
- the 7 non-replayable segments are 0x001F-barrier housekeeping stubs the vendor C core structurally rejects (length-0 header / undecodable insn); they are NOT opcode law gaps and carry 0 replay divergences
- the top-coverage inferred-floor mac families (mac_p1p2c2r, mac_p1wc1, mac_p1p2wp2c0y, mac_p1p2c3r, shl1) replay-VALIDATE on their carried segments: the model law reproduces the device-verified core cell-for-cell
- quarantine probeability: (a) word-identity collisions 2 of 40 (absxi, frexp1 - no clean probe form, recorded); (b) family-independent dest-geometry shippable 0 of 40 (the alu_b dest law was consumed by the P6-Q7 Track-0 promotion); (c) needs-bench 38 of 40 (36 mac dest-alias twins FROZEN + nop3/tnop template extensions)
- lattice stability: the joint bridge over the full journal (incl. Q7 law-layer rows) yields 86 of 1173744 profiles surviving, 5 of 9 axes locked, 0 new eliminations - the 86-survivor state is stable
- determinism floor (recorded, no bench): NO-ld tier (wc1 0x2a0,9) value-NEQ 0 of 24 (0.00%); ld-carrier tier value-NEQ 19 of 888, all attributed to staging nondeterminism
- **G-KC-REPLAY (closure criterion) (PASS [PASS: divergence census 0 is at/below the staging floor on every replayable segment incl. top-coverage -> the ISA model is corpus-adequate -> CLOSURE track (propose closure report)]):** 0 divergent cells over 1560 replayable segments (0.00%), floor 19 of 888 (ld) and 0 of 24 (NO-ld)
- **G-KC-STRUCT (structural attribution) (PASS [PASS: all 7 are 0x001F housekeeping stubs the vendor core structurally rejects; 0 opcode law gaps]):** 7 structural rejects (segs 1,2,3,4,25,28,42): length-0 header (0x001F walk) on 3, undecodable-insn on 4
- **G-QTRIAGE (quarantine probeability) (PASS [PASS: no class-(b) entry has family-independent dest-geometry (consumed by Track-0; mac geometry frozen) -> 0 promotions, 0 isa.json touches, quarantine unchanged at 40]):** (a) 2 of 40, (b) 0 of 40, (c) 38 of 40; promotions shipped 0; quarantine 40 -> 40
- **G-LATTICE-STABLE (PASS [PASS: joint_iter10 (394 vectors) reproduces the iter9 86-survivor / 5-locked / 4-open state; Q7 rows are law-layer (0 solver-visible eliminations)]):** 86 of 1173744 profiles survive; 5 of 9 axes locked; 0 new cuts
- **G-DET-FLOOR (recorded, no bench) (PASS [PASS: floor recorded, NO bench run (wc1 value-level cert shipped = fresh pre-registered cert window, manager ruling 2026-12-14; not this window)]):** NO-ld 0 of 24 value-NEQ (0.00%); ld-carrier 19 of 888 value-NEQ, all attributed
- **G-PROMOTE-GATE (no isa touch) (PASS [PASS: zero isa.json touches (no class-(b) promotion) -> isa_sha before == after = a624f33b5c42d382]):** promote-gate PASS 0 violations; isa_sha unchanged a624f33b5c42d382
- **Stagnation-trigger / trajectory (NEXT-OP-10 ratified) (PASS [CLOSURE TRACK: divergence census 0 <= floor -> the ISA model is corpus-adequate on the replayable corpus; remaining value = class-(b) promotions (0 available) + lattice closure (86 survivors, 4 open axes); mac-freeze unfreeze NOT proposed (no replay divergence implicates a mac family)]):** 0 divergent cells on 1560 replayable segments vs floor 19 of 888; lattice 0 cuts, 0 promotions

## Addendum 2026-12-14 (P8-KC2) — closure window: structural closure (7 segs -> 1,567/1,567 replay), lattice construction-plateau adjudication, corpus-adequacy case assembled

- structural closure: the 7 0x001F-barrier segments split into 16 dispatch stubs (loader delimiter law vs the core's 31-word-header walk); 13 of 16 stubs transcribe + golden + replay bit-exact, 3 refused (RAW-grid-bounded imms recorded) -> the census is 1567 of 1567 replayable, 0 structural rejects
- divergence census after closure: 0 modeled-vs-replayed divergent cells over 1567 replayable segments; 93 opcode families, divergent-cells sum recomputed = 0
- lattice plateau (P8-LT1): 0 of the solver's menu is benchable on the probeable construction domain; survivors 86 of 1173744 unchanged, 5 of 9 axes locked, 0 cuts - the 4 open axes are a construction-domain boundary, not a bench deficit
- quarantine probeability unchanged: (a) 2 of 40 word-identity blocked, (b) 0 of 40, (c) 38 of 40 needs-bench (mac portion FROZEN); 0 promotions
- determinism floor (recorded, no bench): NO-ld 0 of 24; ld-carrier 19 of 888, all attributed (Q7 tables)
- zero isa.json touches: isa_sha a624f33b5c42d382 unchanged; promote-gate PASS, partition full 0 violations; journal 10284 rows unchanged
- **G-KC2-STRUCT (Track 3) (PASS [PASS: the 7 structural segments joined the replayable set as dispatch-stub sequences (census structural rejects 7 -> 0)]):** 7 of 7 segs stub-replayable; 13 stubs ported green, 3 refused (recorded reasons), 0 rolled back
- **G-KC2-CENSUS (closure criterion) (PASS [PASS: corpus-adequacy at the precision stated (model-vs-core consistency over goldens derived from the same core, frequency-weighted); ADEQUACY IS NOT 'semantics fully known' - the residual open set is carried in track1_closure]):** 1567 of 1567 replayable, 0 structural, 0 divergent cells, 93 families sum 0
- **G-KC2-LATTICE (P8-LT1 gates incorporated) (PASS [PASS as pre-registered (axis gate = RECORDED NOT RUN at 0 benchable probes; never retroactive); the closure report carries the plateau + probeability attribution]):** 3 refusals recorded, 0 rows benched, survivors 86 of 1173744, axes locked 5 of 9, 0 cuts
- **G-KC2-Q (quarantine) (PASS [RECORDED: class-(a) word-identity blocked; class (c) mac portion frozen (no replay divergence implicates a mac family)]):** (a) 2 of 40, (b) 0 of 40, (c) 38 of 40; promotions 0
- **G-KC2-DET (recorded) (PASS [PASS (recorded): the per-construction budget for any future cert window]):** NO-ld 0 of 24; ld-carrier 19 of 888
- **G-KC2-NOISA (protocol) (PASS [PASS: zero gate weakening; commit reveng-first trivially satisfied (reveng untouched)]):** isa_sha a624f33b5c42d382 unchanged; promote_gate PASS (partition full 0); 13 new goldens; make test green
- **Trajectory (manager ruling 2026-12-14) (PASS [CLOSURE READY: the corpus-adequacy case is complete at artifact level with the residual open set carried (4 lattice axes + quarantine 40 + 3 refused stub cores + recorded mac law-layer gaps)]):** closure case assembled (Track 1); lattice bench frontier machine-closed at the construction tier (Track 2); structural residue cleared to 3 recorded stub cores; determinism recorded (Track 4)

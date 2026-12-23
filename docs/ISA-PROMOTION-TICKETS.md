# ISA Promotion Tickets — emission parity vs stock encodings

Hard Rule 9: `lift_only`/`opaque` is a **transitional interlock, never the
resting state — every gap carries a promotion ticket**. This file is the
worker-side ticket ledger for the eDSL/bridge (BACKLOG §1.1/§1.2 is the
owner ledger; the proposed BACKLOG line edits at the bottom are owner-only).
Loop mechanics per `OPCODE-TO-EVIDENCE-PLAYBOOK.md`; gate standards per
`EDSL-PORTING-PLAYBOOK.md` (sim test on the silicon law, baseline-oracle
differential, dev census, cert on silicon).

Generated from the stock seg42 emission-parity census, 2026-12-23
(`mc-1r1/target/dsp-artifacts/disasm/seg42.s`, 4,269 op tokens / 1,608
bundles; bridge = `isa_bridge.toml` rule entries keyed by mnemonic, default
policy `both` when the key is absent; offers = 2026-12-23 sugar dev-census).

## Stock seg42 encoding matrix (mnemonic | stock count | isa status | bridge policy | builder offers)

| mnemonic | stock | isa | bridge | offers | parity state |
|---|---|---|---|---|---|
| ld | 2991 | transfer:measured | both (mode-254) + lift_only (modes 62/14/16/18) | 13,016 | partial — field-form modes = T1 |
| st | 1658 | transfer:measured | both + lift_only (modes 62/14/16/18) | 7,539 | partial — T1 |
| mul | 703 | alu_a:exact | both (default) | 2,811 | OK (census mul-units 960=960) |
| mac_p1 | 632 | mac:exact | both | 3,268 | OK |
| ymacd | 324 | alu_a:exact | **both** | 972 | OK (picks 324 = 324) |
| addxy | 313 | alu_a:exact | both | 1,484 | OK |
| ymsubd | 302 | alu_a:exact | both | 2,852 | OK |
| **f6** | **200** | f_words:measured | rule plumbed (`add_h_mod512`) | **0** | **GAP — T2 (producer missing)** |
| mac_p1p2c0 | 128 | mac:measured | both, modeled `add3` = X+W+Z (silicon law 24) | 384 | OK — **emitted at pick parity 128** |
| mac_p1w2 | 110 | mac:exact | both | 1,756 | OK |
| cond | 81 | cond:measured | both | — | OK (idiom-built) |
| mac_p1p2wp2c0 | 68 | mac:measured | both, modeled −X+W+Z | 204 | OK — emitted at pick parity |
| **stf** | **66** | transfer:measured | **lift_only** | **0** | **GAP — T1** |
| mad | 64 | alu_a:exact | both | 1,244 | OK |
| **ldf** | **58** | transfer:measured | **lift_only** | **0** | **GAP — T1** |
| hset/mov/bic/absy/sum8/setflags/cmp/shl1/shl/and1i/xor1/shr1/and1/and | 159 | exact/measured | both | — | OK (idiom-built) |
| mac_p1p2 | 32 | mac:measured | both | fused-REJECTED (law 12) | offered via producer-off; stock 32 sites |
| mac_p1wc1 | 3 | mac:measured | both | — | OK |
| ldb5h7 / ldb1idx_* / stb1idx_* / stidx_h7 / stb2_8c | 81 | transfer | both (ldb5h7 store variant lift_only) | — | OK / T4 |
| f7 | 2 | f_words:measured | lift_only (section barrier) | — | N/A — linker-inserted (`link_program.py`) |
| f5 | 2 | f_words:measured | both | — | OK |
| raw | 3 | raw | — | — | section terminators, not ops |

Companion (immediate-Y) variants `mac_p1p2c0y` / `mac_p1p2wp2c0y`:
`lift_only` (law-24 interlock, 2026-12-23) — **T3** (ticket was never
opened; Rule 9 requires one).

## RECORD CORRECTION (stock-exhibit evidence, 2026-12-23 census)

AUDIO_AND_DSP law 24 says: *"stock's 128/68 sites encode the coefficient as
an immediate"*. The disassembly exhibits the opposite for seg42: every
stock `mac_p1p2c0` / `mac_p1p2wp2c0` site is **register-form**
(e.g. `mac_p1p2c0 r3, r2, r2, r3`), the bundle's single immediate word
(spec 4.4 shared-immediate) belongs to the co-bundled
`mac_p1 … #0.5 …` rounding op, and the products in the mac_p1p2c0 sites are
**intentionally absent** — silicon law 24 (`X+W+Z`, `-X+W+Z`), matching our
bridge model (`add3`). Consequences, to be applied in phase 0:

1. Law 24's *probe results stand* (register Y = product-less adder;
   immediate Y = product; C inert). Its *stock-attribution sentence is
   refuted by the exhibits* and must be amended.
2. The fuse3 failure mode is fully explained: we bound `round(±a*b+c+d)`
   (product INSIDE the y-form) — stock binds the 3-term SUM (products
   pre-computed by legal `mul` sites, coefficient loads `ld r,[cXXX]` in
   the same bundles).
3. The non-y adder producer **already ships at pick parity** (mac_p1p2c0
   128 = 128). The poked-immediate-y-family thesis is therefore NOT the
   seg42 lever; it retires (T3 keeps the imm-y variants ticketed for
   corpus-wide parity, not for sec0).
4. The pair-bundle deficit (582 vs 480) remains what the CB census
   measured: register-bound packing (pair form 2-live/val vs stock scalar
   1-live/val; stock 4-to-6-transfer bundles need >8 live values for our
   emission).

## Tickets

### T1 — `stf`/`ldf` + mode-62/14/16/18 `ld`/`st` forms (stock x124 + ld/st mode variants)
- Gap: `lift_only`, builder offers 0. Stock uses them for I/O field cells
  (`[ac42]`, `[3076]`, `[2066]`-style field addresses) in preamble/tail DMA.
- Work: field-address transfer encoding in export + transfer-selector mode
  coverage; promote rules to `both`; sim tests on the field-form law
  (probe: OPCODE-TO-EVIDENCE m1–m5 on one field-form load + store, DSP5).
- Gate: k845_comp cert replay (harness-change rule), bit-exact k42
  differential, sec0 census delta (audit said unit-neutral: VERIFY at
  bundle level — stock's field forms ride its 6-transfer bundles).
- Exit: offers > 0, scheduler picks > 0, sec0 delta recorded, cert pass.

### T2 — `f6` producer (`add_h_mod512` at h-register advance sites, stock x200)
- Gap: rule plumbed, producer missing, offers 0.
- Work: emit-side producer at every `hreg`-advance site; sim test for the
  mod-512 law; co-unit/layout invariance checks per playbook.
- Gate: same as T1. Expect ~200 removed advance-add units (unit-count win).

### T3 — immediate-Y mac variants (`mac_p1p2c0y`/`mac_p1p2wp2c0y` + family `c1/c2/c3/r` siblings in `lift_only`)
- Rule 9 requires a promotion ticket on every lift_only with corpus users.
- Work: OPCODE-TO-EVIDENCE campaign per family: full field sweep (product
  gate bits, W/Z roles, rounding, saturation), isa.json variant semantics
  rewrite, sim tests, promote to `both` with a producer ONLY where a
  corpus segment needs it (stock seg42 does not; census over all segments
  via `tools/kernel_stats.py` decides priority).
- Gate: sim law tests at promotion; no k42 cert impact expected.

### T4 — transfer-variant residues (`ldb5h7` store variant, `ldb1_70`/`stb1_70`)
- `ldb1_70`/`stb1_70` already tracked in BACKLOG §1.2 (owner ledger) —
  mirror; `ldb5h7` store lift_only variant needs the DSP5 mode-219-style
  verification pattern already used for `stb5h7_db`.

## Proposed BACKLOG.md edits (owner-only file; proposed text)
- §1.1: reference this ledger; add T1/T2/T3/T4 lines.
- k42-shape-parity line (currently "levers CLOSED"): replace the
  y-family-closed clause with: register-form 3-term adders AT parity
  (mac_p1p2c0 128/128, ymacd 324/324); open gaps = T1 (stf/ldf), T2 (f6);
  law-24 attribution corrected (see RECORD CORRECTION); remaining pair
  deficit = register-bound packing.

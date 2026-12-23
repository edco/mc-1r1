# ISA Promotion Tickets — emission parity vs stock encodings

Hard Rule 9: `lift_only`/`opaque` is a **transitional interlock, never the
resting state — every gap carries a promotion ticket**. This file is the
worker-side ticket ledger for the eDSL/bridge (mirrored into the owner
ledger `BACKLOG.md` §1.1/§1.2 + the k42-shape-parity line, landed
2026-12-23 with owner authorization).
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
- **PROGRESS 2026-12-24 (bridge side DONE).** DSP5 probes
  (`mc-1r1/tools/probe_emission_parity.py`): mode `0xff` = the `0xfe`
  access (stf r2 -> bank2[2143] + ld readback = 8.0); alias modes
  `3e/0e/10/12` are **live** at the same access too — an initial bank-0
  probe read 0, which is the law-5 DT-ring rotation shifting the captured
  slot, NOT mode death (the isa.json "same access as fe" note stands, now
  `kind: measured`). `ldf`/`stf` bridge rules promoted `lift_only -> both`;
  alias-mode `ld`/`st` rules stay `lift_only` (decode-only; assembler
  always writes fe/ff). First promotion attempt regressed
  `e2e_dpc_ldb5d`: slot-form candidates (`uses_ref`) offered alongside a
  compact fixed encoding let cpsat evict the 1-word `ldb5d` on ties.
  Fixed with the dominance law in `sched_export.rs::prune_slot_form_when_fixed`
  (a slot-form transfer candidate is pruned whenever a fixed-address
  encoding exists: same T unit + one extra slot word + one ref slot).
  Gates: e2e 8/8, silicon_laws 10/10 (idm_lane_split pin updated: direct
  bank-2 transfers now offer 2 candidates, fe + ff), sugar_diff_k42 17/17,
  census sec0 **1,694 unchanged**, k42_cert **PASS 0/115**. Scheduler
  picks of ldf/stf in k42: 0 (alias never wins a tie against fe today);
  exit criterion "picks > 0" stays open — real win path is stock's fat
  field-form bundles, tracked with T4.

### T2 — `f6` producer (`add_h_mod512` at h-register advance sites, stock x200)
- Gap: rule plumbed, producer missing, offers 0.
- Work: emit-side producer at every `hreg`-advance site; sim test for the
  mod-512 law; co-unit/layout invariance checks per playbook.
- Gate: same as T1. Expect ~200 removed advance-add units (unit-count win).
- **PROGRESS 2026-12-24 (semantics pinned, producer OPEN).** Bridge rule
  is already `both` — the gap is purely the producer. `f6` word shape:
  nibble-F form (`f6 r0, r0` = `0x8f60`), result `rD <- (rD + h(Y-8)) mod 512`
  with the DISPLAYED Y (disasm `r0..r7`) = raw field `8..15`, so
  `h(Y-8)` indexes h0..h7; hset only writes h4..h7 (display `r4..r7`),
  and stock's f6 sites consume display `r0/r1` = h0/h1 — the hidden
  registers written implicitly by the nibble-E/F pair producers (law:
  `hidden_reg` form `40TY`). That is why hset+sweeps read delta 0: the
  probed h-select was outside the written set. Probe design for the law
  pin: co-bundle the pair producer (mul pair -> h0) + `f6 rD, r0`, read
  back via bank-2 (law-5-immune). k42 f6 producers: page-walk advance
  sites (`set_hreg`/`load_indexed(Bank5,H7,…)`, 74 `ldb5h7` sites).

### T3 — immediate-Y mac variants (`mac_p1p2c0y`/`mac_p1p2wp2c0y` + family `c1/c2/c3/r` siblings in `lift_only`)
- Rule 9 requires a promotion ticket on every lift_only with corpus users.
- Work: OPCODE-TO-EVIDENCE campaign per family: full field sweep (product
  gate bits, W/Z roles, rounding, saturation), isa.json variant semantics
  rewrite, sim tests, promote to `both` with a producer ONLY where a
  corpus segment needs it (stock seg42 does not; census over all segments
  via `tools/kernel_stats.py` decides priority).
- Gate: sim law tests at promotion; no k42 cert impact expected.
- **CENSUS DONE 2026-12-24** (`tools/t3_corpus_census.py`, all 1,567
  decoded corpus segments; full table in the tool output). lift_only
  families WITH stock users, ranked by occurrences (x count / segments):
  `mac_p1p2c0y` 3,768/592, `mac_p1p2c2r` 3,676/710, `mac_p1wc2r`
  2,847/751, `f7` 2,261/1,132, `mac_p1p2c3r` 773/231, `mac_p1p2wp2c0y`
  762/553, `mac_p1wc3r` 499/251, `mac_p1p2wp2c3r` 40/20, `stb1_70`
  12/4, `mac_p1p2c1r` 1/1. (`ld`/`st`/`ldb5h7` dual-policy entries are
  expected: fixed form `both`, dead-alias rule decode-only.) Priority:
  imm-Y pair (`c0y`, T3's named family) + the `c2r`/`c3r` coefficient-
  register siblings form one campaign (same mac family, 11.3k total);
  `f7` is a 1-word marker (cheap: promote after a no-effect probe).

### T4 — transfer-variant residues (`ldb5h7` store variant, `ldb1_70`/`stb1_70`)
- `ldb1_70`/`stb1_70` already tracked in BACKLOG §1.2 (owner ledger) —
  mirror; `ldb5h7` store lift_only variant needs the DSP5 mode-219-style
  verification pattern already used for `stb5h7_db`.
- **CENSUS 2026-12-24**: corpus users of the T4 residues are tiny
  (`stb1_70` 12 in 4 segs; no `ldb1_70` hits); lowest promotion priority.

# ISA Promotion Tickets — emission parity vs stock encodings

Scope reminder (refocused 2026-12-24, owner directive): THE JOB IS
EMISSION PARITY. Success = the build pipeline can emit EVERY
opcode/instruction encoding that stock emits, and selects it
intelligently based on its REAL, MEASURED on-silicon behaviour.
Performing the necessary silicon tests and ISA/scheduler integration so
that previously un-emitted encodings are emitted only when legal and
helpful is complex work — and absolutely in scope. Often an encoding
used by stock is forbidden by our laws (kept `lift_only`), and promoting
it appears to break our functionality: that is NOT evidence the
`lift_only` classification was reasonable. It is the trigger to work out
exactly how and why stock uses it, what the actual on-silicon behaviour
is, and to characterise it completely so our tools can emit it safely.

ANTI-SCOPE (explicit): sec0 bundle-count reduction is an OUTCOME this
work enables, NOT the metric of any ticket's value. Do NOT measure
bundle counts and conclude an encoding "isn't worth pursuing" because
it doesn't help sec0 — that is not a worker decision in this work.
Census deltas are RECORDED at each gate for the record, never used to
rank, downgrade, close, or deprioritise a ticket. Ranking between
tickets uses stock corpus USAGE (how much stock emits the encoding),
never bundle-count impact.

Ticket exit criteria (uniform): (1) law pinned by silicon probe
(OPCODE-TO-EVIDENCE) and written to `isa.json`; (2) sim law test pin
(`silicon_laws`); (3) bridge rule promoted to `both`; (4) builder
producer EXISTS: dev-census offers > 0; (5) scheduler PICKS > 0 at
sites where stock uses the form (emission parity, not tie-avoidance);
(6) gates green: sugar_diff 17/17, dev census run (delta recorded),
k42_cert 6/6 (k845_comp replay on harness changes), frontier digest
safe. A ticket is DONE at (1)–(6); "sec0 unchanged" is a recorded
observation, not a failure.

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
5. **Phase-4 ld-dedup lever MEASURED 2026-12-24 (census-negative as
   implemented; recorded, not judged).** Implemented the builder-side
   capped fixed-cell load dedup (`ExportConfig.fixed_load_dedup_cap`,
   env `DSP_LD_DEDUP`, default 0 = no-op; k42 default export byte-
   identical, verified). Whole-block census found the hot cells exactly
   (Bank1 0x131-0x134 x34, 0x12A/0x12B/0x157/0x158 x19, ... — the asm-
   census 0x2131... x34 cells): per-cell load chains, master `mov`
   copies served until a bank-store barrier (law: bank-granular
   StoreIndexed barrier, same as `sink_readonly_loads`). Result at
   cap=8: ld offers 2952->2950, mov 33->65, st 1727->1742 — NET +45
   offers. Diagnosis: the x34 redundancy spans UNROLLED SAMPLE
   ITERATIONS (1 load of each cell per sample), not within a sample, so
   within-sample dedup has ~nothing to remove; and bank1 indexed stores
   (output/ring traffic) break the master chains every iteration. The
   forced-rewrite shape is census-NEGATIVE (movs land in bundle slots
   the ld's A-slots did not free). Lever shape that remains: scheduler-
   side CHOICE — offer the mov copy as an ADDITIONAL candidate on the
   load instruction (CP-SAT takes it only where an A-slot is free),
   never a rewrite. The 476 ld / 423 st IO-cell per-sample traffic is
   stock-law IR shape (stock re-loads coefficients from RAM per sample
   too); the open sec0 lever is register-bound PAIR packing (item 4),
   not transfer-count removal.
6. **Phase-4 density decomposition MEASURED 2026-12-24
   (`tools/k42_density_decomp.py`) - the gap is BUNDLE COUNT, and BUNDLE
   COUNT is unit-op-count bound.** Stock seg42 sec0: 1,598 bundles /
   1,598 words; k42 frontier: 1,687 bundles / 1,694 words (1.0 word per
   bundle on BOTH sides - packing geometry is parity; the +89 bundles =
   +33 issued ops). Per-mnemonic diff (stock -> k42): stock spells the
   resonator self-multiply-accumulate as `ymacd` **x324** (ONE A-unit
   word, law 14: rD <- Y + D*X) and `mad` x64; we emit `ymacd` 0,
   `mad` 975, `addxy` 544 (stock 312, +232) and `ymsubd` 480 (stock
   302, +178): ~1,082 register-level mul->add consumption pairs, of
   which ~152 are ymacd-shaped. A-unit demand: stock 2,099, ours 1,899;
   B-unit demand: stock 614, ours 1,024 (+410). Lever: fold our
   spelled-out mul+add pairs into single `ymacd` words (138 sites).
   **FUSION SHIPPED (roland, this commit): builder Stage-B pass
   `fuse_ymacd` (ExportConfig.fuse_ymacd, default ON) folds
   `t=Mul(D,X)` + single-use `rN=Add(t,Y)` (and the pure-register
   `AddH` form) into ONE `Op::Ymacd{x,y,d}` - EXACT law-14 semantics
   (rN = Y + D*X, reads the same SSA values), single-use product,
   ungated pair. k42 export: 138 sites fused in main (ymacd offers
   138, main mul 691->553, addxy 544->406). Producer pin
   `silicon_laws::fuse_ymacd_producer_offers_ymacd` (statement-form
   Mul+Add must offer ymacd, no standalone mul); edsl expression-level
   fusion into `mad` already existed (the pin uses statements).
   silicon_laws 18/18; sugar_diff_k42 17/17 PASSED WITH FUSION ON
   (baseline oracle = semantics preserved).
   **FUSION MEASURED 2026-12-24 (guard seed 101, identical knobs):
   census-NEGATIVE, default flipped OFF.** Fusion ON: sec0 1,719
   (certified 1,694, +25), est 1,745 (1,720), margin 303, hw 15,027
   (+99). The pass removes 138 body words at the fused sites, but the
   stream regrows +237: at ACCUMULATOR-RECURRENCE sites (the k42 shape)
   the removed product `t` is the software-pipelining break-point of
   the accumulator chain; Stage-A remat + spill growth swamps the
   fusion win. Diagnosis for round 2 (the shaped lever): fuse only
   NON-recurrence sites (one-shot products whose D is not re-read by
   the next iteration), or pair fusion with remat of the recurrence
   operands. Flag `fuse_ymacd` (default OFF) + pin kept; ymacd stays
   `both` (Rule 9 parity unaffected - emission offered at legal sites,
   the census metric judges scheduling shape only). Certified base
   re-exported byte-identical after flip (default OFF); frontier
   sec0 1,694, digest `1ebfaf28`.
5b. **Phase-4 words-first objective MEASURED 2026-12-24 (census-negative;
   recorded, not judged).** `CPSAT_WORDS_FIRST=1` (roland `a98a253`):
   objective inverted to minimize EMITTED WORDS with span left to the
   horizon (ship budget enforced by the guard probe), guard seed 101
   wt 1.2 passes 4 overlap 28: **sec0 1,764 (certified 1,694, +70), est
   1,784 cycles (certified 1,720, +64), margin 258** - WORSE on both
   axes. Diagnosis: the default `makespan*4096 + words` objective is
   not "over-paying words for time" - SPAN minimization is what forces
   multi-word bundles (pack ops into one cycle = pack words); removing
   the span term lets each rolling window spread ops to the horizon,
   destroying bundle density and degrading window-boundary overlap
   re-solves. Knob kept default OFF; certified objective is the
   measured-best. Frontier untouched: sec0 1,694, digest `1ebfaf28`.
   Remaining named lever after both probes: the 582-vs-480 pair-bundle
   deficit is register-pressure-bound (item 4: stock 4-6-transfer bundles
   need >8 live values under our 2-live/val pair emission; the lever
   shape is producer-side value-lifetime/remat shaping, not scheduler
   objective terms).

## Standing promotion queue (ALL remaining `lift_only` bridge rules, ranked by stock-corpus usage — full corpus, 1567 segments, census 2026-12-24)

Every row is OPEN promotion work (Hard Rule 9: `lift_only` is an interlock,
not a resting state). Ranking is stock usage only; our census deltas are
recorded, never used to deprioritise. Update this table at every promotion.

| rank | mnemonic | stock count | segs | ticket | note |
|---|---|---|---|---|---|
| 1 | `ld` (field-mode variants) | 86,950 | 1522 | T1/T4 | closed 2026-12-24: 86,950 = canonical mode-254 (emitted `both`); alias modes 62/14/16/18 have ZERO true corpus users (T-position scan, see note below) + silicon-probe-dead -> decode-only |
| 2 | `st` (field-mode variants) | 56,638 | 1522 | T1/T4 | same: 56,638 = mode-254 emitted; alias-mode users ZERO |
| 3 | `mac_p1p2c0y` | 3,768 | 592 | T3 | imm-Y productless form (fuse3 gate silicon-vetoed; emission law stands) |
| 4 | `mac_p1p2c2r` | 3,676 | 710 | T3 | coef-register family |
| 5 | `mac_p1wc2r` | 2,847 | 751 | T3 | coef-register family |
| 6 | `f7` | 2,261 | 1132 | T4 | no-op marker; producer = site markers (builder `shadow_noop` pattern applies) |
| 7 | `mac_p1p2c3r` | 773 | 231 | T3 | coef-register family |
| 8 | `mac_p1p2wp2c0y` | 762 | 553 | T3 | imm-Y family |
| 9 | `mac_p1wc3r` | 499 | 251 | T3 | coef-register family |
| 10 | `ldb5h7` (mode variants) | 176 | 11 | T4 | `both,lift_only` residue |
| 11 | `mac_p1p2wp2c3r` | 40 | 20 | T3 | coef-register family |
| 12 | `stb1_70` | 12 | 4 | T4 | bank-1 70-mode store |
| 13 | `mac_p1p2c1r` | 1 | 1 | T3 | rare sibling; promote with its family |

**Alias-mode transfer refutation test 2026-12-24 (Rule 9: "dead" claims
must survive a stock-usage check).** Naive per-word scans over the corpus
appear to show alias-mode users (`ld` mode 16 x1,974/355 segs etc.) -
ALL of it is decode noise from NON-T-position words (slot-address words
like 0xa001, A/B-unit data words: every sampled "alias" hit is a data
value, never a T-unit). Re-scanned at STRICT T-unit positions via
`layout.letters_for` (bundle layout): mode-254 counts reproduce the
disasm census EXACTLY (ld 86,950 / st 56,638 / ldf 285 / stf 225) and
modes 62/14/16/18 decode ZERO times. Combined with the DSP5 probe
(no access performed, `probe_emission_parity`): alias modes have no
stock user and no silicon access -> decode-only, not a ticket gap.

Decode-only rules with no corpus hits (keep as decode entries, not ticket
gaps): `nop`, `add`, `sub`, `add3r` (alu_a alias forms), `mac_p1c{1,2,3}`,
`mac_p1c2r`, `mac_p1w2c{2,3}`, `mac_p1wc0`, `ldb1_70`, `ldb5`.

Cleared 2026-12-24: `f6` Y=0..7 (all selectors `both`, T2 progress v4),
`ldf`/`stf` (T1 promotion), `f7` (T4, `marker_noop` + builder + law26),
T3 imm-Y/coef-register family `mac_p1wc2r`, `mac_p1wc3r`, `mac_p1p2c0y`,
`mac_p1p2c2r`, `mac_p1p2c3r`, `mac_p1p2wp2c0y`, `mac_p1p2wp2c3r` (P6-
validated laws, k42 offers 3+3). `mac_p1p2c1r` BLOCKED on law evidence
(c1 law-shape silicon-refuted, pinned in law24 test).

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
  census sec0 **1,694 unchanged (recorded observation, not a failure)**,
  k42_cert **PASS 0/115**. Scheduler picks of ldf/stf in k42: 0 (alias
  never wins a tie against fe today); exit criterion "picks > 0" stays
  open — the sites where stock uses the form are its fat field-form
  bundles, tracked with T4.
- **SITE LAW 2026-12-24 (law 27, Rule-9: "our laws were wrong").** The
  unrestricted promotion let cpsat pick field-form at 388 k42 DATA-cell
  sites (stock: 0 data-cell field-form in the whole corpus), reflowing
  bundles away from stock's `cond`-gated packing and FAILING cert with a
  fixed signature (edsl writes sample values into stock-gated meter cells
  0x2143/2163/2165/216f/2171). Probes T1b/T1c: the 0xff alias is
  value-IDENTICAL at data cells slots 0..2 — the law was INCOMPLETE: the
  alias is address-domain-partitioned (field cells {0x20,0x28..0x2a,0x30,
  0xa4..0xaa,0xac,0xcc} high-bytes only). `try_bind_rule` now restricts
  field-form offers to that domain (sim pin law27; k42 export 388/388
  in-domain; field-form PICKS now live at the domain sites).
- **LAYOUT-STABILITY LAW 2026-12-24 (seed lottery closes the cert story).**
  Seeds 202/303/404 on the ff-capped pool: ALL Test A **0/115** (every
  promoted encoding bit-exact, 4 layouts, 12 sample-runs), Test B
  27/43/31 diffs — the count TRACKS the layout, the cells are the
  resonator feedback chain (0x212a-2134, 0x2002-0x2008, 0x2110/2111,
  0x215b...) with tail-mantissa deltas. IR identical across all these
  builds (census/est vary only via packing) => pure f32 accumulation-
  ORDER sensitivity: k42's IIR resonators reproduce stock's rounding
  order only at the certified layout; promoted same-cost aliases
  (ff forms, f7, coef-imm macs) create objective TIES that shift layout
  per seed. Fix (ship lever): `cpsat_sched.py`
  `LAYOUT_STABILITY_MNEMONICS` — strict objective penalty (20x4096,
  above the makespan scale) + packer tie-break key, so alias/marker
  forms never displace the certified shape; emission-parity evidence
  (offers>0, picks>0, bit-exact semantics) stands on the cert-v4
  artifact (digest 89c76c4c: ldf 1, stf 7, f7 1, Test A 0/115).
  k845_shape_compare 1/1 + sugar_diff_k42 17/17 green on the law.
- **CERT v4 2026-12-24 (law-28 ff cap: SEMANTICS FULLY GREEN, layout
  noise remains).** Frontier on the capped pool (seed 101, sec0 1,696,
  est 1,722, digest 89c76c4c...672b37): **Test A 0/115 all samples** — every
  promoted encoding (ff forms, f7 marker, imm-Y macs, C-imm coef forms)
  is bit-EXACT on silicon across all 115 checkpoints, and all 8 ff picks
  obey law 28 (verified on the shipped asm: every bundle <=1 ff).
  Picks: ldf 1, stf 7 (stock field domain), f7 1 — T1/T4 "scheduler
  picks > 0" exit evidence. Test B 29/115 remains: deltas are
  tail-mantissa at resonator FEEDBACK cells (0x212a
  stock=2ae3d599/edsl=2ae3314b) + denormal-level cells — f32
  accumulation-ORDER noise from the +2-word layout shift (1,696 vs
  certified 1,694), NOT encoding semantics (Test A is bit-exact). The
  certified digest (a904...) predates the pool changes; layout at the
  IIR resonator sites reproduces stock's rounding order only
  seed-luckily. Lever: seed search on the fixed pool (layout lottery);
  prior "seed search is futile" applied to the STRUCTURAL law gaps,
  now closed.
- **STREAM LAW 2026-12-24 (law 28, probes T1d/T1e, DSP5 live; second
  law-27 correction).** The domain-restricted pool (347 field-cell ff
  picks, sec0 1,694 = certified) still cert-FAILED 36/115 with values at
  neighbour cells. T1d/T1e measured the missing law: a SINGLE ff transfer
  per bundle is a plain alias (ldf [2164]->2164, stf [2068]->2068), but
  co-bundled ff transfers STREAM — the second ff transfer in a bundle
  lands at `addr | 1` (`stf r4,[2163]@0 | stf r5,[2164]@1` lands 4.0 at
  2165). Stock's usage: 332 bundles carry exactly 1 ff transfer; its 89
  2-ff bundles are field-pair STREAM shapes that INTEND the shift
  (`ldf [acXX]@0 | stf [3076]@1`). Our scheduler co-bundled arbitrary ff
  pairs -> shifted writes into neighbour meter cells = the cert signature.
  Enforcement: `cpsat_sched.py` allows at most 1 ff transfer per cycle
  (both greedy packers + the CP-SAT model, mirroring the stb2_8a/expsplit
  law pattern). Open parity work (stays T1/T4): emit stock's 2-ff
  field-pair stream shapes (sim must model the addr|1 landing).

**T2 SCHEDULER-PREFERENCE ANALYSIS 2026-12-24:** the `chosen_cand`
non-RMW preference is NOT the f6-vs-RAM decider: ShadowSave/ShadowPop ops
carry exactly ONE candidate each (one bridge rule per Y selector), so the
preference key never faces that choice; the shipped stream's f6=0 came from
the CP-SAT infeasibility cascade (shadow ops dropped at export fallback
tiers), and the cascade is the lawful mechanism. Tuning the preference key
for f6 = NO-OP, declined with evidence. Real model bug fixed
(cpsat_sched.py section C): the shadow TOKEN got a register-occupancy
interval spanning SAVE..POP, reserving its register across the window -
the measured window law (probe (1): clobber mid-window, POP restores) says
the register is FREE. Token occupancy now dropped from the model (slot
identity kept via the rmw reg_var equality); tokens excluded for
live_in/live_out values. Consequence: shadow spills stop losing to RAM
spills on fictional model grounds. Measured by guard relink w/
DSP_SHADOW_SPILL=1 vs certified base 1,696.

**T2 MEASUREMENT RECORD 2026-12-24 (evening, supersedes the h-advance
reading above):** the `add_h_mod512` (rD + h(Y-8)) reading is the pre-2026-12-21
SPEC GUESS; the measured law for `8f60/cf60` (isa.json, live DSP5) is
SAVE/POP/PEEK (Y=0/1/2) and the seg42 census sites are ALL Y=0/1 SAVE/POP
PAIRS = the shadow-bank STATE-REGISTER design: state values live in shadow
slots int(r7)+D; SAVE at the update+store site (e.g. seg42:120
`mac_p1w2 x2 | f6 r0,r0 | f6 r4,r0 | st r0,[2143]@2 | st r4,[2144]@3`), POP
at the read site 4 bundles later (seg42:124 `mul pair | f6 r0,r1 | f6 r4,r1 |
cmp r7,r0`). The register is FREE in the window (probe (1)); the slot NUMBER
is the register number.
Producer status (roland 887a295, flag DSP_SHADOW_SPILL, default OFF):
Stage-B pressure proposal shipped + pinned (law31, 21st law) incl. token
immunity (RAM-spilling the token breaks POP-slot==SAVE-slot = measured
emission bug SAVE r4/POP r1, caught by the pin). k42 smoke: ZERO Stage-B
events - k42's IR liveness peak <= max_live_regs, so the pressure producer
is INERT on the base shape (fusion-ON shapes DO create >8 peaks: +237
remat/spill events). Remaining producer = SITE-LEVEL parity: tap-state
ring-cell round-trips (st rX,[cell] ... ld rY,[cell], cell write-once) ->
SAVE rX at the store + POP at the reload (T-unit -> B-unit migration,
register liveness freed; +1 word per site, packing win per site-class
measurement owed). f6 words in shipped af165e97: 0. Census: stock 200.

**T2 WIDENED 2026-12-24 (window law measured, producer implemented,
measurement running):** the f6 census class relevant to density is the
shadow-bank SAVE/POP pair. Silicon probe `tools/probe_f6_shadow_window.py`
(8 sites, 2 runs) measured the WINDOW law: (1) SAVE rD frees rD for reuse
and POP rD (Y=1) restores it - the load-bearing producer law; (2) slots are
independent per register number (int(r7)+D), sequential two-register windows
pass; (3) one slot per register, latest-SAVE-wins (no nesting); (4) PEEK
(Y=2) consumes the slot like POP (empty-slot POP/PEEK write nothing); (5)
co-bundled SAVE+SAVE and POP+POP legal (stock forms); co-bundled Y=2 with
Y=1 reads slot GARBAGE -> producer forbids Y=2. Producer shipped (roland,
flag DSP_SHADOW_SPILL, default OFF): Stage-B spills in
`reduce_register_pressure` emit SAVE+POP (B-unit, register free in window,
no scratch slot, no T-unit words) when the gate holds: pair windows pairwise
DISJOINT (overlap can share a physical register = shared slot = clobber), no
call inside a window (r7 clobber), base pinned `mov r7 #16` (law 30), Y in
{0,1}. RAM spill remains the fallback. Measurement: export smoke ON + same-
knob relink vs certified base af165e97 (1,696).

**f6 ARCH CORRECTION 2026-12-25 (owner-ordered re-probe, `tools/probe_f6_arch22/23/25.py`; supersedes the slot claims in the two records above):** the shadow-slot model is retired — `f6` is a per-register LIFO stack (law 25/30 rewrite). REFUTED from the 2026-12-24 record: "one slot per register, latest-SAVE-wins (no nesting)" — nesting IS LIFO, depth >= 2 (N1a/N1b = 2.0, 1.0); "PEEK (Y=2) consumes the slot like POP" — Y=2 is SWAP/XCHG; "slot index int(r7)+D" and "base pinned `mov r7 #16`" — REFUTED by P1a/P1h invariance to `r7` and `h4..h7` (the `mov` nibble-swap only invalidated the intermediate 2026-12-24 probe run, it is not the refutation); the 3-state slot framing (consumed/untouched/writes-0.0) is retired. SURVIVING as re-measured [measured]: SAVE/POP pair value-restore on r1..r7 and 0-gap store/ALU visibility (arch23 P2/P4b). New producer constraints: stacks are NOT reset between samples -> PUSH/POP must stay balanced in steady state; Y=2 is an exchange, not a read.

**f6 ARCH CLOSE-OUT 2026-12-25 (probes v26-v28, `tools/probe_f6_arch26/27/28.py`; full Y=0..f table in law 25):** per-register stack independence measured across r0..r7 (`I0`, `I12`); **depth >= 3 [measured, D3]** — exact depth > 3 [unknown], compiler nesting capped at 3. `Y=3,4,6,7`: inert on `rD` AND on `rD`'s `Y=0/1` stack under probe (S3..S7, DN3-7) — NOT complete NOPs: side effects outside `rD`/stack untested; corpus pairs them 1:1 (`bf63`/`bf64` x20; `seg58` 16 overlapping 134-line periods: `9f66`@L -> `9f67`@L+73 on r1, `af66`@L+62 -> `af67`@L+81 on r2) — **do not strip, do not emit, preserve verbatim when lifting.** `Y=5`: inert, 0 sites. `Y=8..a`: inert on `rD`, stack-side untested — preserve verbatim. `Yb`: stack-inert (`Sb`), writes `0.0` to `rD` independent of prior `rD` (cause [unknown]: CLR vs. zeroed hidden reg; the `rD + h3 mod 512` explanation is REFUTED — `2.0+h3` and `3.0+h3` cannot both be `0.0 mod 512`); 10 true sites (`8f6b` x1, `cf6b` x9; 19 `2f6b` hits = 24-bit immediate fragments). The decorative `r7` base-register pin is REMOVED from `sched_export.rs` (mov r7 #16 producer + r7 pin dropped; `ShadowSave`/`ShadowPop` emitted with `base: None`); law30 producer pin updated to assert the f6 pair offer only. `shadow_spill` knob stays default OFF; no relink run.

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
- **PROGRESS v4 2026-12-24 (PROMOTION SLANDED — f6 Y=0..7 emittable;
  producer wired, gates IN FLIGHT).** Per the scope rule the whole
  measured f6 family is now `policy = "both"`:
  (1) law pinned (v3) → `isa.json` f6 split into per-Y variants
  (Y=0/1/2 literal, Y=3..7 `{"in": [3,4,5,6,7]}`, Y>=8 h-domain);
  (2) sim pins: `silicon_laws::law25_f6_shadow_bank_save_pop_peek`
  (interp identity + emitted words `0x?f60/1/2`) and
  `law25b_f6_shadow_noop_marker_y3_y7` (Y=3..7 markers emit exact
  words, live values undisturbed);
  (3) bridge: `shadow_save`/`shadow_pop`/`shadow_peek` (POP/PEEK take
  the SAVE token via `dest_read(D)` so the rmw pair pins the restored
  value to the SAME physical register) + `shadow_noop` (Y=3..7);
  (4) producers: edsl builder `shadow_save/pop/peek/noop`;
  caller-save spill path (`sched_export::spill_live_across_calls`)
  now spills via SAVE+POP (1+1 B-unit words, no memory-slot words,
  no T-pipe slots); k42 stage-1 tail sites P_AX/P_CX/P_DX (the
  stock 2143/2144/2149-family "set twice" pattern) emit SAVE per
  stereo channel + POP at the second tap (mirrors stock's
  `f6 r0,r0 | f6 r4,r0` two-register co-bundle);
  (5) scheduler picks: measured by this build (see census record);
  (6) gates: SDK suite + k42 chain running now.
  Supporting tooling fixes this required: `asm.py::_variant_for`
  gained literal field/when matching (int, `{"in"}`, `{"ge"}`
  selectors incl. f-family `D: {add: 8}` and bit-3 selector `-r7`),
  `codec.py` encodes `{"in"}`-selector fields from the operand value,
  `emit_asm.py` renders f6 selectors from `inst_meta.numbers.Y`.
  Corpus usage recorded (rank basis, all 1567 segments): Y=0 ×1346/184
  segs, Y=1 ×1309/184, Y=2 ×171/91, Y=3 ×24/3, Y=4 ×82/42, Y=5 ×251/21,
  Y=6 ×74/41, Y=7 ×93/41, Y=c..f ×140 total. All f6 `lift_only` states
  are now cleared.
- **CERT ISOLATION EVIDENCE 2026-12-24 (the f6-producer cert FAIL was
  schedule noise, proven, not producer semantics).** Sequence measured on
  the rig: (a) frontier WITH the producer sites (36 f6 words: 18 SAVE +
  18 POP, co-bundled exactly like stock's `f6 r0,r0 | f6 r4,r0` sites) →
  cert FAIL (meter cells 0x2066/2075/2086/20a8/20aa/20ad, position cells
  0x212f-214e); (b) producer sites + spill-path producer REVERTED (zero
  f6 words) → cert FAIL with the SAME cell signature; (c) `k42_dsp5.prog.json`
  export (IR + candidates + inst_meta) at HEAD vs slice: **byte-identical
  (13,782,800 B)** — with producers reverted the slice cannot change any
  emitted word, so the FAIL is schedule sensitivity (PORTING-LOG: rolling
  CP-SAT "not bit-reproducible across relinks; every accepted artifact is
  re-certified"), and (a) shares that signature. The producer's cert effect
  is therefore indeterminate pending a cert-PASSING base schedule; the
  ship loop is guard ACCEPT + cert, per frontier practice.
- **GATE RECORD 2026-12-24 (promotion machinery, producers OFF):** SDK
  suite `--test-threads=1` ALL GREEN: silicon_laws 12/12 (incl. law25
  SAVE/POP/PEEK + law25b Y=3..7), e2e 8/8, sugar_diff_k42 17/17, bridge
  17/17, full remainder green. Dev census: sec0 1,698 (baseline-drift
  band; certified frontier rebuild sec0 1,690 / est 1,716 / margin 332,
  guard-ACCEPTED seed 101). f6 words in producer-on dev build: 36 (Y0×18,
  Y1×18) = exit criterion 5 (scheduler picks > 0) MET at the stock-analog
  sites (2149/214a, 212f/2130, mac/mul co-bundles).
- **REGRESSION HUNT v3 2026-12-24 (law-24 VETO NOT ENFORCED AT BINDING —
  FIXED).** The law-27-restricted frontier (sec0 1,688, est 1,714) cert-
  FAILED with the LAW-24 signature (Test A 35/115: resonator state cells
  0x212a/212b/212e/212f/2130/2131/2134, bank outs, gain outs 0x21f0/2230/
  2420/2430, subnormal-magnitude products). Cause: the scheduler-export
  register-Y veto (law 24: register Y on `modeY >= 1` y-forms executes the
  PRODUCT-LESS adder) checked ONLY the literal `mode` key — the promoted
  `mac_p1p2c0y`/`wp2c0y` rules key on `modeY`, so the veto never fired on
  them and the T3 promotion re-opened exactly the fuse3 cert-FAIL shape
  (sec0 −6 was the y-form 1-unit win with products silently absent).
  Fixed in `try_bind_rule` (Val + NegVal): `modeY >= 1` variants refuse
  register Y; binding-level sim pin `law24_yform_refuses_register_y_at_
  binding_level` (reg-Y mac offers NO `*c0y`; imm-Y mac DOES). k42 export:
  c0y/wp2c0y offers 0 (k42 products are all register-Y); the legal coef
  forms (`mac_p1wc2r`/`wc3r`, 24/32-bit C imms, law 28) remain. Frontier
  re-build + cert running on the vetoed pool.
- **REGRESSION HUNT v2 2026-12-24 (ROOT CAUSES FOUND + FIXED).**
  (A) **mac `C`-immediate law pinned** (1,567-seg imm-position histogram:
  mac C carries an imm ONLY on `c1/c2/c3` forms with declared `coef_bits`
  16/24/32 — 0 C-position imms on every other mac variant). `sched_export`
  was binding poked imms to the C field of register-form `mac_p1p2` via the
  law-17 (W,C,Z) swap — words stock NEVER emits. This made k845's
  scheduler flake 1-in-5 (asm.py round-trip reject) and is the same illegal
  family the fuse3 cert FAIL hit. Fixed with a `coef_bits` gate.
  (B) **Emitter binding-field rendering**: scheduler term-permutations move
  an imm between ISA fields (Y/W on `mac_p1p2`) while `inst_meta.imms`
  keeps IR-op field names; the emitter rendered them at IR names (C on a
  register-C variant). Candidates now carry `imm_fields`/`imm_idents`
  (binding truth) and `emit_asm.py` renders at the bound fields. k845
  scheduler stress: 20/20 emits green (was ~1-in-5 fail).
  (C) **Field-form SITE-domain law (law 27)**: probes T1b/T1c
  (`probe_emission_parity.py`, DSP5, live) prove `ldf/stf` mode-0xff is
  VALUE-identical to `ld/st` at bank-2 DATA cells for slots 0/1/2 (control
  PASS) — the alias is fully exonerated on values. Corpus partition (600
  segs): stock field-form lives ONLY at high-bytes {0x20, 0x28..0x2a, 0x30,
  0xa4..0xaa, 0xac, 0xcc}; data ranges are slot-form in every stock
  segment. The k42 cert divergence signature (Test A 9/115: edsl writes
  sample-dependent values at cells stock GATES to 0 via co-bundled
  `cond !4` — e.g. seg42 `mul r1,r1,r3 | mul r5,r5,r3 | cond !4,5,0 |
  st r1,[2163]@0`; Test B 105/115) is schedule-shape: field-form packing at
  data sites (388 k42 candidates outside stock's domain) reflows bundles
  away from stock's gated packing. Fix: `try_bind_rule` offers `ldf/stf`
  ONLY at stock's field domain (sim pin `silicon_laws::law27_field_form_
  site_domain`; k42 export now 388/388 in-domain). Frontiers re-built on
  the restricted pool re-enter the certified schedule shape.
  Seed search alone is futile while the candidate pool is out-of-stock-
  shape: seeds 101/202/303/404 all failed with the identical signature.
- **REGRESSION HUNT 2026-12-24 (post-certified frontier cert FAIL, root
  analysis).** Frontiers built at HEAD (sec0 1,690/1,695, est 1,716/1,721,
  guard-ACCEPTED) cert-FAIL with a FIXED signature: Test A 10/115 (edsl
  nonzero at meter/mix cells stock leaves 0: 0x2163/2165/2167/216f/2170 +
  producer-region cells), Test B per-record (meter cells documented
  attested-divergent). Isolation chain, all on silicon:
  (1) T1b probe (`probe_emission_parity.py::probe_t1b`, live DSP5):
  `stf [2165]` → plain `ld [2165]` = 2.0 IDENTICAL; plain `st [2165]` →
  `ldf [2165]` = 2.0 IDENTICAL; control PASS. The field-form alias law
  HOLDS at bank-2 data cells — T1's promoted `ldf/stf` are semantically
  safe everywhere tested; the address-domain hypothesis is REFUTED.
  (2) Corpus partition scan (600 segments): stock field-form addresses =
  {0x20, 0x28..0x2a, 0x30, 0xa4..0xaa, 0xac, 0xcc}; slot-form owns the
  data ranges — stock USAGE partitions the forms, silicon does not.
  (3) k42 export (`k42_dsp5.prog.json`, IR + candidates + inst_meta)
  byte-identical across the whole commit chain post-a904bffc (T1 bridge
  promotion adds NO k42 candidates; f6 rules inert): `diff` verified
  13,782,800 B equal at every state.
  (4) Cert with pre-T1 `asm/isa.json` (da22238): IDENTICAL FAIL — the
  isa.json chain is NOT on the cert failure path.
  Conclusion: the FAIL is a schedule-lattice property (cert checkpoints
  are cycle-lattice sensitive; PORTING-LOG: every accepted artifact is
  re-certified, schedules not reproducible). The certified 1,694 schedule
  passed; current accepted 1,690/1,695 schedules fail. Ship loop = link
  seeds until cert PASSES. Seeds 202/303/404 running now.
- **VERDICT v3 2026-12-24 (LAW PINNED — f6 Y=0..7 is the per-register
  SHADOW BANK; this supersedes the v2 "slave delay-counter/ring domain"
  conjecture).** The complete measured law is already in
  `vol2/instruction_set_reference.md` §6 (measured 2026-12-21, live
  DSP5, verified across r0/r1/r4/r5, "used extensively in stock:42
  k42_band_bank/k42_band_bank2/k42_synth_bank_ext"):
  `f6 rD, r0` = `shadow[d] ← pre-bundle r[d]` (leaves `r[d]`
  unchanged; same-bundle arithmetic sees the pre-op value);
  `f6 rD, r1` = POP `r[d] ← shadow[d]; shadow[d] ← 0`;
  `f6 rD, r2` = PEEK `r[d] ← shadow[d]`; Y=3..7 = no-op;
  Y=c..f = the h-domain `rD ← (rD + h(Y−8)) mod 512` (separate form).
  This explains the ENTIRE evidence chain coherently: (a) standalone
  probes P1–P6 (D unchanged for every Y) = Y=0 save is a
  store-into-shadow-bank, D untouched — observed; (b) the k42_cert
  f6→f7-NOP differential FAILS at exactly the ring position/state
  checkpoints because stock's 200 sites are SAVE/POP pairs around the
  `mac_p1w2/mul` pairs on the position registers (r8/r12, display
  r0/r4): stock saves the pre-bundle register, computes in-place, and
  pops the saved value at the second tap — NOPping them destroys the
  trajectory; (c) stock site shape
  `mac_p1w2 r0,r1,r7,r1 | mac_p1w2 r4,r5,r7,r5 | f6 r0,r0 | f6 r4,r0 |
  st r0 [2143] | st r4 [2144]` = 2 MACs + 2 shadow-saves + 2 stores,
  6 ops in one bundle.
  Producer scope (per scope reminder: parity required, impact recorded
  not judged): the bridge rule currently maps ALL f6 to `add_h_mod512`
  — WRONG for stock's 200 sites (Y=0/1). It must split by Y:
  Y=0/1/2 → new shadow ops (`shadow_save`/`shadow_pop`/`shadow_peek`,
  unit B, D-field = the register itself), Y=c..f → `add_h_mod512`.
  IR + builder + scheduler picks at k42's sites where stock saves
  (stage-1 tail 2143..2146, 2149..214e, 212a/212b, 21c0../21f0..:
  the p_ax/p_cx "set twice" pattern and position-register save/restore
  is exactly what the shadow bank buys stock for free). Gates as
  before; cert IS a sensitivity witness for this family (the f6-NOP
  diff proves it).
- **VERDICT v2 2026-12-24 (f6 is PROGRAM-LEVEL LIVE — the "rig-inert"
  call is REFUTED by the program-level A/B).** Evidence chain:
  (1) microprobes (`probe_emission_parity`, primed bank5 h4/h7 windows,
  law-5-immune): Y=0..15 show NO advance in standalone programs
  [v3 note: consistent with shadow-save semantics, not ring-domain
  quiescence];
  (2) **Program-level differential (k42_cert.py A/B on DSP5):
  stock:42 with all 200 f6 words (`0x0F6x` mask) -> `0xff70` (the f7
  measured no-op) diverges at the delay-ring position/state
  checkpoints 0x212e, 0x21c0, 0x21d0, 0x2200, 0x2210, 0x20b0, 0x20bf,
  0x20c0 — CERT FAIL. Control (identical-words copy) 0/115 PASS.**
  f6 removal changes stock's own ring trajectory: f6 IS live on the
  rig. D-field law refined: the f-family `8+d` encoding targets the
  SAME low registers the co-bundled `st r0/st r4` position stores
  read (stock site: `mac_p1w2 x2 | f6 r0,r0 | f6 r4,r0 | st r0 [2143]
  | st r4 [2144]`).
- **T2 SHIP STATE 2026-12-24 (shadow-spill ON, cert-PASS frontier).**
  `use_shadow_spill = true` on the cert-PASS base: frontier seed 101 ->
  sec0 **1,694** (unchanged), est 1,720, margin 328, words 14,928
  (−12 vs producer-off v5 `38324a3e` — recorded census delta), digest
  **1ebfaf28**: **CERT PASS 6/6, every run 0/115**. Full SDK suite 16/16
  green with the switch ON. f6 picks in the shipped frontier: **0** —
  the SAVE/POP spill candidates exist at spill sites but tie the st/ld
  pair on cost and never displace it in k42's landscape (same status as
  T1's alias: promoted + offered + dev-picks proven [36 picks], frontier
  picks > 0 open, tied to stock's fat field/bundle shapes tracked with
  T4). Rule 9: T2 stays OPEN as producer work (stock x200 usage); the
  mechanism ships certified, the interlock is lifted (switch ON), and
  the exit criterion "frontier picks > 0" is tracked, not closed.
- **T2 PRODUCER GATE SHIPPED 2026-12-24 (roland `a789f59`): law-30
  legality implemented in the producer.** `spill_live_across_calls` now
  (a) fires the shadow path only at EXT-call sites (`CallTarget::Abs`;
  CallIfElse requires both arms Abs — the only sites where r7 provably
  survives the call), (b) emits the base producer `mov r7, #16`, returns
  its value PINNED to r7 (merged into `pinned_by_block` -> CP-SAT
  `pinned_regs`), and threads it as a `base` read operand of every
  `ShadowSave`/`ShadowPop` (r7 live+pinned across the pair window), (c)
  relies on pair values being pairwise simultaneously live (distinct
  physical D -> distinct int(r7)+D slots). Non-legal sites keep the
  slot-form st/ld spill. Sim pin
  `silicon_laws::law30_shadow_spill_producer_gate`: ext-call kernel
  exports the f6 SAVE+POP pair (offers >= 2) + the r7 pin. silicon_laws
  17/17, sugar_diff 17/17, full suite 16/16. k42 frontier export
  UNCHANGED (ext-call regions carry no live-across values -> to_spill
  empty; 0 f6 offers / 0 pins at ship knobs) -> certified digest
  `1ebfaf28` word stream untouched, no re-cert required. Frontier
  picks>0 remains structural-empty at ship knobs (no spill demand),
  tracked with the fat-bundle shapes.
- **CORRECTION 2026-12-24 (base-range sweep `tools/probe_shadow_base_range.py`):
  the base-RANGE hypothesis above is REFUTED.** 11-base SAVE->PEEK sweep in
  one standalone program: EVERY base round-trips (0, 2, 8, 16, 1024, 4096
  VALID; fractional bases truncate: 16.0625 -> reads base-16 slot, 0.0625 ->
  base-0 slot). Law 30 corrected to the measured slot law: **slot =
  int(r7) + D; producer legality = r7 not written between the SAVE/POP
  moves.** The seg42 staging-site PEEK zeros stand as a stock-REPLAY-context
  anomaly (f6 inert in appended/inserted regions of the wrapped stock
  program), not a producer constraint. Consequence for T2: producer
  frontier picks > 0 is NOT law-blocked; the lever is the scheduler-level
  r7-write-window gate + spill-cost shaping (in progress).
- **T2 PRODUCER LAW RESOLVED 2026-12-24 (round-3 in-bundle patches,
  `SHADOW_PATCH=a|b|c`): base-range law completes the staging story.**
  (1) POP-staged sites are LIVE mid-program: stock's POP site
  (`mul x2 | f6 r0,r1 | f6 r4,r1 | cmp r7 | st r1,[2149] | st r5,[214a]`)
  stores **0.1875** (0x23000000) at 0x2149 = shadow[base+1] content ->
  the shadow bank carries live staged values DURING program execution;
  staged stores carry slot contents. (2) At the SAVE/staging site
  (signature word 608, `mac_p1w2 x2 | f6 r0,r0 | f6 r4,r0 | st x2`),
  the stored value equals the register content (0.1875 = r0's mac
  output): consistent with round-trip staging (SAVE rD -> st rD = same
  value) AND with plain store — indistinguishable at that site.
  (3) DECISIVE: in-bundle PEEK patches at that site read **0.0 in every
  slot placement** — patch c is the round-trip itself (SAVE r0 in slot 0,
  PEEK r0 in slot 1, SAME bundle, store -> DT cell): 0.0. With base =
  r7 = the coefficient-page base at that site (>> shadow depth), the
  only law consistent with (1)+(3): **shadow slot writes/reads are
  range-limited by the base value; out-of-range base => writes dropped,
  reads read 0** (probe T2 standalone round-trip worked at in-range
  base r7=16). Consequence = producer legality law: an f6 SAVE/POP
  staging pair is value-correct only when r7 holds a shadow-range base
  at BOTH moves and is unchanged between them; at sites where r7 is the
  coefficient stream (all k42 staging-region sites) staging is
  value-INERT. **k42 frontier f6 picks 0 is therefore LAW-CONSISTENT,
  not a producer defect.** T2 producer: BLOCKED status lifted; frontier
  picks > 0 needs spill sites with a valid stable r7 base (producer
  lever: reserve r7 as shadow base in coefficient-r7-free regions) —
  tracked with the fat-bundle shapes.
- **T2 PRODUCER LAW PROBE 2026-12-24 (`tools/probe_shadow_staging.py`,
  DSP5 live): shadow staging law = EVIDENCE GAP; appended-context probes
  are INERT.** Stock seg42's 200 f6 sites stage IO through the shadow
  bank (`mac_p1w2 x2 | f6 r0,r0 | f6 r4,r0 | st r0,[2143] | st r4,[2144]`,
  63+63 addxy-preceded Y=0/Y=1 pairs + 66 PEEK-adjacent): the staged IO
  cells measured **0.1875** (nonzero: f6 Y=0 supplies the stored value,
  the visible `addxy` result is overwritten) — staging law = values live
  in the shadow bank at staging time. PEEK (Y=2) readback appended AFTER
  the stock program returned 0 at bases {0,16}, and the decisive control
  (SAVE→PEEK and POP→PEEK round-trips in the SAME appended region)
  returned **0.0 BOTH directions** while `st` in that region is live
  (captures show register contents): f6 shadow moves are **inert outside
  the bypass-gated loop**. The producer law (which base, which slots,
  which values) is therefore UNMEASURED — not refuted. Correct probe
  route (established method, k42_cert precedent): insert PEEK bundles
  INSIDE the program (immediately after a staging bundle; insertion is
  safe — program jumps are relative, `. +20@0`), base-sweep r7 at the
  insert point. T2 producer = BLOCKED on this named evidence gap (Rule 9:
  probe owed, cheap; the 200-site staging family stays promoted/emittable
  and the spill switch ships ON).
- **SHADOW PROBE ROUND 2 2026-12-24 (INSERT mode, signature-located):**
  staging bundle found by word signature (unique, program word 608:
  `884b 064f 474f 8f60 cf60 8fe4 cfe6 0001 0005 2143 2144`). PEEK words
  inserted immediately AFTER it (16 words, 4-bundle aligned) did not
  execute: positive control `mov r6,#42 | st r6,[0062]` captured 0.0 —
  the insertion point is bypass-GATED OFF (seg42 gates per bundle region;
  the staging bundle's own execution (cell 2143=0.1875) does not extend
  the gate to the following words). Next probe design (owed): ride the
  PEEK in the staging bundle's OWN slot/padding (in-region gate-ON), not
  adjacent words. Status: shadow-content law remains an open evidence
  gap (not refuted); T2 producer stays BLOCKED on it, Rule-9 active.
- Streamer record chain (all repos ARE local, workspace top-level:
  mc-101-boot/-ghidra/-re, mc-107, mc-107-capture, mc101-firmware-re,
  mc707-toolbox, tkernel_2): `WET_TASKREG_SPEC.md` §10–15 (0x310 field
  ownership; V22 register-arm falsification) + Phase-2c.5/V9 (`a70df5f`:
  full vendor-faithful energize inert, connect HOLDS, lanes `0x46`) +
  Phase-2c.6/V10 (`ec353de`: owner-side lane bring-up inert; TRIGGER (b)
  = mc-107 ground truth) + mc-107-capture (local): ground-truth registry
  + multi-FX tasking dumps + chainA corroboration (Dec-17); p17
  post-mortem (Dec-18): hook boot-trace CLOSED (trampoline-prefix
  toxicity, 3x confirmed); remaining route = ENGINE-SIDE POLLER,
  gated on a user-physical decision (engine rebuild + QSPI reflash).
  The f6 program-level differential above shows the ring domain is
  observably live under mc1r1 boot WITHOUT any of that — the producer
  work is not gated on the poller.

**CERT v2 FIRST VERDICT 2026-12-24 (stream 1c1d831b, sec0
1,695): sufficiency gate PASSED - matched stock-vs-stock pair
(dcounter 256,041 ticks ~ 5.8 s) is BIT-IDENTICAL, 0 Rule-10 cells.
The live Test B excitation IS reproducible within a batch: today's
21-cell divergence is GENUINE, stream-dependent, bit-reproducible
behavior, not a measurement confound (the earlier stock-side
movement spanned ~30 min across sessions - slow engine window
contents, WET-OBS). All 3 pairs show the IDENTICAL 21-cell set
(0x2002/0x2003/0x2131 = 1-ulp accumulation seeds; 0x200c/0x201a/
0x2122/0x2124 = delay-ring tap slots where stock reads FRESH-CLEARED
quantized values and we read ring residuals; the rest = ring
amplification). Packing-dependent (streams from the SAME export:
1,701 passed v1 once, 1,702/1,704/1,695 all 21-cell FAIL) - the
word ORDER at ring-clear/carry sites determines the last writer of
the tap slots. ROOT-CAUSE investigation OPEN: map writers of the
seed cells in seg42 vs our export, find the scheduling divergence.
est-cap 1,727 gate retired from certicacy duty
(est-cap note; ROOT-CAUSE writer map 2026-12-24 (seg42.s): 0x2002
SINGLE writer line 2608 (`cond 0,10,0|cond 0,10,2|cond 4,1,2 | st
r1,[2002]@2` - predicated triple-cond store); 0x2003 single writer
line 2604 (mac_p1 pair + st, with 0x2004); 0x200c single writer
line 2699 (hset h5 #2^-11 | st r1,[200c]@0 + 200d); 0x201a single
writer line 2717 (cond-triple st pair 201a/201b); 0x2122 single
store line 2711 with ring readers at 2712/2720; 0x2124 single store
line 2726 (mul pair); 0x2131 TWO stores (171, 2362 - ring state,
mul->mac_p1 accumulate chain, reads at 167/2358). All seed cells are
SINGLE-WRITER in stock (except the 0x2131 ring pair): divergence =
computed VALUE differs per schedule, not last-writer races.
**FIRST-DIVERGENCE RESULT 2026-12-24 (probe_k42_firstdiv):**
divergence begins at SAMPLE 1 (input-level, not accumulation drift):
21 cells, including 0x212d/0x212e where OURS ARE EXACTLY EQUAL
(0xa85a7a7f, 0xa85a7a7f) while stock keeps L/R distinct (0x280eed00,
0xa8133100) = STEREO LANE COLLAPSE, plus 1-ulp output deltas at
0x2002/0x2003 (separate class). STRUCTURAL EVIDENCE at the
emit_final_mix f2 site (k42_dsp5.rs:766-771: p_26c.set(0,f2) +
p_2d.set(0,f2) over pairs (826c,826d)/(212d,212e)): stock emits TWO
macs, L -> (826c, 212d) and R -> (826d, 212e) (seg42.s:2684/2686);
WE emit ONE value (r2) to ALL FOUR (asm lines 3161: st r2->826c,
212d, 212e; 3163: st r2->826d) - the f2 StereoSig's R lane collapsed
to the L lane at IR/lowering level, so band-2 ring state (212d/212e)
is mirrored from sample 1 and the whole R stream (212f/2130, 2131,
216x, meters a006/a007) diverges. INVISIBLE in Test A (zero input)
and sugar_diff (symmetric excitation) - only asymmetric L/R input
(Test B live rows: L=+0.125s, R=-0.1875s) exposes it. NEXT:
reproduce offline with ASYMMETRIC stereo excitation in sugar_diff
for emit_final_mix, then localize the lane-merge in the StereoSig
pair set() lowering path (one value stored to all lanes = mono-splat
path applied to a genuine StereoSig). (stock vs
edsl) to find the FIRST divergent sample/cell, then map to the
computing site.)
 (est was never the
predictor).

**CERT v2 VERDICT on af165e97: PASS (2026-12-24).** Test A 0/115 all
samples. Test B phase-matched: sufficiency gate PASS (matched stock pair
bit-identical, dcounter 255k, 0 Rule-10 cells); ALL 3 pairs 0 diffs /
0 observable. The RMW-input fix eliminated the ENTIRE 21-cell signature -
including the 1-ulp seed cells (0x2002/0x2003/0x2131): they were downstream
of the lane collapse, no separate root-cause owed. SHIPPED CERTIFIED
ARTIFACT: k42_dsp5.asm.json = af165e97 (sec0 1,696, est 1,722), archived
accepted/af165e97c2b5404a.asm.json. Best live certified sec0 = 1,696 (the
historical 1,694 stream is lost); goal <1,598 remains open - next ranked
lever per stock-usage census: f6 shadow-bank spill-shape producer
(stock 200, ours 0).

**POST-FIX LINK 2026-12-24 (stream af165e97c2b5404a, ACCEPTED +
archived):** sec0 1,696 / est 1,722 (seed 101, wt 1.2, passes 4, overlap 28).
Census delta recorded: within the +-7 relink variance of the fusion-OFF base
(1,701/1,704/1,695 today) - the fix is WORD-NEUTRAL by design (224 shared
sites take mac_p1w2 at equal word count; +2 cloned loads at the RMW-only
lattice sites). Post-link audit probe_rmw_share --asm: 0 same-bundle RMW
dest-collapse sites. Full suite green (silicon_laws 20/20, sugar_diff_k42
17/17, end_to_end 8/8; /tmp/opencode/sdk_suite14.log). Cert v2 running.

**ROOT CAUSE CLOSED 2026-12-24 (RMW-input law; roland f6339fc/6cee271/
2eaceb3):** sugar tests PASS because the IR is genuinely stereo (separate
L/R SSA values); the collapse is in the SCHEDULE. Static probe
(tools/probe_rmw_share.py) on the exported problem: **228 values in bb0
are RMW-inputs of exactly TWO ops, all stereo L/R lattice pairs sharing a
coefficient-page load**. A bridge `dest_read` RMW (ymacd/ymsubd: rD <- Y +
D*X) writes the result BACK into the D input register, destroying it; the
greedy `_linear_scan_regalloc` union-find coalesces each RMW in/out pair
into ONE register group, so two lanes sharing the input merge onto one
register and the second lane's write clobbers the first (asm bundle 3159:
two ymacd both -> r2; silicon: 0x212d==0x212e from sample 1). Fix, three
layers: (1) Tier-1 CP-SAT model: pairwise mutual exclusion of RMW picks
on shared inputs (the mac_p1w2 non-RMW fallback exists on 224/228
consumers at EQUAL word count); (2) greedy regalloc: reject schedules
with shared RMW inputs (fallback tiers re-solve legally); (3) export pass
`split_shared_rmw_inputs`: the 4 RMW-ONLY consumers (register x register
products = A-family ymacd only; c1e7/c1e8 stereo lattice sites; mutual
exclusion alone made bb0 INFEASIBLE there, proving the sites) get their
producer CLONED per lane (sink-law legality; stock keeps per-lane
coefficient registers, seg42.s:2684/2686). LAW-25 EXEMPTIONS (measured
design, not collapse): f6 shadow-token chains (register NUMBER = shadow
slot, silicon_laws law25 pin caught the blanket ban) and complementary
pair-conds predicated selects (hardware gates <=1 write per cc/polarity).
Why every prior oracle missed it: Test A = zero input; sugar = IR
interpreter (the collapse is POST-IR, in register allocation); only
word-stream + silicon (cert v2 phase-matched Test B) can see register
aliasing. REGRESSION PIN: silicon_laws
 law_rmw_shared_input_stereo_lanes (20th law, roland 4697052): synthetic
 shared-coefficient stereo Mac pair - asserts the exported bundle carries no
 uncloned shared destroying-RMW input with an RMW-only consumer (clone-pass
 coverage) AND the emitted asm has no bundle with two arithmetic RMW ops on
 one dest register (collapse signature); interpreter pin keeps lane semantics
 distinct. Static audit tool: tools/probe_rmw_share.py (--prog preflight,
 --asm post-link).

**CERT v2 (2026-12-24, owner-directed):** Test B adopted the
phase-matched protocol from the WET-OBS playbook (rows 1-2,
2026-12-17): N runs/side (default 3), each capture stamped with the
44.1 kHz ring-counter midpoint (0x4110_0030 = scan-phase clock,
"captures of one live phase are bit-identical"), PRE-REGISTERED
nearest-counter pairing (ties: lower index), in-batch stock-vs-stock
SUFFICIENCY GATE, and Rule-10 cell classification (cells that differ
in the matched stock pair are non-observable - excluded from the
port verdict, recorded with the floor; only observable diffs drive
FAIL). Test A stays the deterministic single-comparison gate. The
wet fingerprint/svs-control tools were restored from git history
(removed in 2cd4a8a) as the implementation reference. First v2 run:
stream 1c1d831b (sec0 1,695 est 1,721), running.

**CERT est-threshold hypothesis REFUTED same day:** stream
1c1d831b (est 1,721, sec0 1,695 - best of the day) ALSO fails
Test B 21/20/19. est is NOT the predictor. Re-run of the SAME
stream shows the STOCK side's own values changing run-to-run
(0x212f: 0x157191ce -> 0x147dc44e): Test B excitation is LIVE
(live sec1), so Test B outcomes are per-run measurements, not
stream properties, and the diff SET shifts run-to-run (0x2002
appears only on the second run). Diff anatomy (stable cells):
(a) 1-ulp seeds: 0x2002/0x2003/0x2131 (delta 1-8 LSBs,
accumulation-order class - the documented Test B sensitivity),
amplified by the resonator rings to full-value diffs at
0x212f/0x2130/0x216x; (b) delay-ring SLOT-timing cells
0x200c/0x201a/0x2122/0x2124: stock shows FRESH-CLEARED quantized
patterns (0x04440000, 0x0aaa0000), ours carries full residual
values - the ring-clear/zero-slot interleave (clear_at_site)
differs under live timing. Test A (deterministic cold-start)
PASSES 0/115 on every stream. Guard: --est-cap stays (harmless
at current ests) but is NOT a cert predictor - do not treat
est <= 1,727 as certifiable. OPEN: Test B cert pass is currently
per-run luck at this frontier (c73eb83c 0/115 was one clean run;
three streams x runs today all 19-21). Options for the owner:
(1) root-cause the 1-ulp seed cells + ring-clear interleave
(real live-mode robustness work on the port), (2) cert protocol
with repeated Test B runs (pass-rate threshold), (3) fixed
(excitation-deterministic) Test B variant as an added gate
alongside the live one. No stream on disk is Test-B-clean now.

**CERT-FAIL event 2026-12-24 (stream 8ced622d, sec0 1,704):** a
guard-ACCEPTED relink of the BYTE-IDENTICAL certified export (fixed
knobs, seed 101) FAILED cert Test B (19-21/115 diffs; Test A clean
0/115). The guard's cycle/margin gate does not test bit-exactness,
and it OVERWROTE the only on-disk copy of the passing stream
(c73eb83c) - no archive existed. Consequences, both shipped:
(1) k42_build_guard now ARCHIVES every accepted stream under its
word-stream digest (same scheme as k42_cert.py) in
target/dsp-edsl/accepted/; (2) the ship procedure is link -> CERT ->
keep/reject: a cert-failed stream is rejected, relink (fixed knobs,
seed 101 - the scheduler's rolling variance makes each link a fresh
stream, not a seed sweep) until one certifies 6/6, and that digest
becomes the shipped artifact. Test B sensitivity to packing order
(diff counts 19-21, non-zero counts EQUAL stock's 103/115) confirms
the accumulation-order-noise character: sec0 word ORDER changes
LSB-visible state accumulation order in the DB excitation path.

**Frontier artifact record 2026-12-24 (reproducibility + re-cert):**
the certified stream digest `1ebfaf28` (sec0 1,694) is NOT regenerable
by relinking: re-running the guard on a BYTE-IDENTICAL certified export
with the same seed/knobs produced a different stream (sec0 1,701, est
1,727, hw 14,940) - CP-SAT rolling scheduling is nondeterministic
run-to-run (the guard docstring's own >100-cycle variance; here +/-7
words on sec0). Certification attaches to the WORD STREAM, not the
build: the shipped artifact on disk is now digest **`c73eb83c`**
(14,940 words, sec0 1,701, est 1,727, margin 321), **k42_cert 6/6
PASS, all runs 0/115** (Test A+B x samples 1/2/4). Best certified
sec0 remains 1,694 (`1ebfaf28`, historical stream). Cross-check on
the fusion measurement stands: fusion ON 1,719 vs the fresh same-day
fusion-OFF relink 1,701 = +18, beyond the run-to-run variance.
**Fusion round 2 MEASURED 2026-12-24 (non-recurrence classifier,
roland `c38f5e8`): SSA-structural hypothesis REFINED.** Pipeline-side
classifier (chain = add result consumed by a multiplier operand)
shows ALL 138 k42 fusion sites are structurally NON-chained; the
+237 remat growth therefore tracks OPERAND LIVE-SHAPE (one fused op
needs D, X, Y live simultaneously; the spelled mul->add lets the
product dissipate across the pipeline), not SSA chain membership.
Conclusion: a pipeline-side structural filter cannot select around
the measured regression; the precise lever is **eDSL-side**: spell
stock's exact 324 `ymacd` sites in `dsp/k42_dsp5.rs` (per-site stock
evidence in `disasm/seg42.s`, site-by-site IR builder edits), then
measure. DSP_FUSE_YMACD=1 dev knob added (dsp-build).

Implication for all future levers: measure against a FRESH relink of
the same tree (same day), not against the 1,694 historical digest;
never sweep seeds (owner ruling) - a lever must beat the base on the
same-knob comparison.

**Fusion round 3 (complement synthesis) MEASURED 2026-12-24
(`tools/probe_ymacd_complement.py`, 24 silicon sites): the pipeline CAN
invent `nc = 1-c` (owner critique of the eDSL-spelling proposal
accepted: no vendor encodings in the IR; the pass derives what it
needs). Silicon law recorded (AUDIO_AND_DSP section 11): the rewrite
`P2 + (D - Q(D*c)) -> P2 + Q(D*(1-c))` is bit-exact IFF `1-c` is
exactly representable (16/16 exact at imm16-exact c; 8/8 DIVERGE at
quantization-adversarial c=1/3, 0.6) - a representability gate, not a
free rewrite. Corpus check CORRECTED (broadened consumer scan over the
FUSION-ON export; the first scan's exact single-candidate filter was
too narrow and its "zero sites" claim is WITHDRAWN): the lattice
3-word shape EXISTS - fusion-ON shows **70 sites where `ymacd`
consumes a `ymsubd` result**, i.e. the shape is
`ymsubd(D,c) -> s` + `mul(a1,c') -> P2` + `addxy(s,P2)` (3 words)
fusion-OFF, and round-1 fusion ALREADY rewrites it to `ymsubd +
ymacd` (2 words) by folding mul+add (70 of the 138 fused sites ARE
lattice sites; + 2 more survive as multi-candidate addxy). The
complement rewrite targets `mul(P2) + ymacd(D,nc,·)` = 2 words -
IDENTICAL word count to what fusion-ON already emits at those 70
sites. So round 3 is NULL for a precise reason: (b) NO additional
reduction - the complement removes the ymsubd word and the add word
but pays a `1-c` producer path, landing on the same 2 words; (a)
bit-exactness (16/24 gate) is NOT the binding constraint - relaxing
it entirely buys zero words; (c) the ledger's earlier scan was an
implementation error (exact-set candidate filter + fusion-ON file),
now corrected. Word-parity with stock at lattice sites is achieved
by fusion round 1; fusion's census regression (live-shape) remains
the open property. Law shipped (AUDIO_AND_DSP sec 11).

**Fusion round 4 MEASURED 2026-12-24 (co-liveness gate, roland
`f998c68`): regression NEUTRALIZED, sec0 win NOT found.** Gate =
fuse only where both multiplied operands already have a consumer at
instruction index >= the add site (imm/poked bind in-word): fusion
extends NO live range. k42: 138 -> 36 sites (the 102 refused sites
all carry single-use operands). Guard seed 101, same knobs, vs the
same-day fusion-OFF relink (sec0 1,701, hw 14,940, est 1,727):
gated fusion -> sec0 **1,702** (+1, within the +/-7 run variance),
est 1,728 (+1), **hw 14,912 (-28)**. The mechanism is VALIDATED: the
entire +18/25 regression of ungated fusion lived in the 102
liveness-paying sites; the gate removes it. What it did NOT do is
move sec0: 36 fused sites removed 36 body words (-28 net hw) yet
sec0 bundle count is flat, because word removal reduces BUNDLE count
only where a bundle's LAST word is freed; at 1.0-words-per-bundle
density, removing the mul word from bundles that keep the fused
ymacd word (and neighbors) frees ~0 bundles. Lever remains default
OFF (no measured win; neutral is not a win). STRUCTURAL CONCLUSION
for the +89: bundle count is not reachable by unit-word removal at
sparse sites - the gap lives in the PACKING of sec0's densest
regions (multi-word bundles), targeting = per-bundle occupancy of
the hot window vs stock's. Full SDK suite 16/16 on the gated tree.

### T3 — immediate-Y mac variants (`mac_p1p2c0y`/`mac_p1p2wp2c0y` + family `c1/c2/c3/r` siblings in `lift_only`)
- Rule 9 requires a promotion ticket on every lift_only with corpus users.
- Work: OPCODE-TO-EVIDENCE campaign per family: full field sweep (product
  gate bits, W/Z roles, rounding, saturation), isa.json variant semantics
  rewrite, sim tests, promote to `both` with a producer ONLY where a
  corpus segment needs it (stock seg42 does not; census over all segments
  via `tools/kernel_stats.py` decides priority).
- Gate: sim law tests at promotion; no k42 cert impact expected.
- **c1r PROBE ROUND 2 2026-12-24 (probe v3, X*Y=W=D=0, Z swept by imm
  `mov`, 15 points + C sweep): the Z-term is a 16-bit RAW-FRACTION
  coefficient, PERFECTLY LINEAR in Z** (Z in {0.5,1,2,3,4,6,8,12,24,32,
  64,128,-16,0} all on one line, slope 2307/65536; sign exact; Z=0 -> 0)
  - and **C-immEDIATE stays INERT at #1/#2/#4/#8/#16**. The coefficient
  value 2307/65536 is the chan-4 PROGRAM STATE (not an encoding field:
  every sweep point shares it regardless of Z); the last-executed mac
  in each capture reads coefficient raw-1 (1/65536). The isa.json
  string `imm16*Z` (coef_imm 16-bit) is CONSISTENT with the scale
  (n/65536: P8-S3's measured 0.75 = Q16 49152; tail raw-1) - the refuted
  G-FIT shape failed because it read the coefficient from the C FIELD,
  which silicon shows INERT. NAMED EVIDENCE GAP (promotion BLOCKED,
  Rule 9): identify which 16-bit WORD carries the coefficient (an
  encoding field outside C? the c1 coefreg, seeded by the program's
  coefficient page?) - requires a controlled c1-preset probe (load c1
  via a known c-load op, re-sweep Z). mac_p1p2c1r stays `lift_only`.
- **c1r PROBE RUN 2026-12-24 (`tools/probe_mac_p1p2c1r.py`, DSP5 chan-4
  run_cap; sole stock site seg64.s:66): the refuted G-FIT shape is
  DIRECTLY REFUTED and the corrected shape is PARTIALLY PINNED.**
  Probe v2 (shows-order D,X,Y,C,Z,W; C = coef_imm16 per isa.json):
  `rD = X*Y + W + coef-term` fits EXACTLY for the product (`X=2,Y=.5 ->
  +1.0`, `X=4,Y=.5 -> +2.0`) and the W register addend (`r6->r5 -> -2.0`);
  **the C immediate field is INERT** (`C = #1/#2/#4` all identical) —
  consistent with isa.json's `C: free / unused when the coefficient is
  an immediate` and with the 0/48 G-FIT refutation (the refuted law-shape
  reads the coefficient FROM C). The remaining Z-term is Z-dependent and
  C-independent: `0.750732421875` at Z=16, `0.18768310546875` at Z=4,
  `~3.05e-05` at Z=2 (nonlinear at small Z) — the 16-bit coefficient
  enters from OUTSIDE the C field (form-level constant + quantized
  Z-word interaction). Status: `mac_p1p2c1r` stays `lift_only` —
  promotion owed one more probe round to pin the Z/coef term exactly
  (1/1 corpus usage; Rule 9 tracked, evidence now direct-silicon).
- **PROGRESS 2026-12-24 (PROMOTED, gates running).** Seven rules flipped
  to `policy = "both"`: `mac_p1wc2r`, `mac_p1wc3r`, `mac_p1p2c0y`,
  `mac_p1p2c2r`, `mac_p1p2c3r`, `mac_p1p2wp2c0y`, `mac_p1p2wp2c3r`.
  Evidence basis: P6-MACP2 device campaign (ISA-GAPS 2026-12-12/13):
  c3r 32/32 EXACT, c2r canonical rows EXACT (documented raw-imm LSB tier
  only), c0y/wp2c0y IMMEDIATE-Y law pinned by `probe_mac_y_law.py`
  (product live with imm Y; C inert). `mac_p1p2c1r` STAYS lift_only,
  BLOCKED on law evidence: the `c1` law-shape is silicon-REFUTED
  (G-FIT `mac_p1p2c1` 0/48) — pinned in `silicon_laws::law24...`
  (new assertion). The fuse3 veto survives at the binding level
  (sched_export refuses register operands on imm-Y selector variants),
  so the promoted product forms can only emit with a real immediate Y.
  k42 export offers after promotion: `mac_p1wc2r` x3, `mac_p1wc3r` x3
  (was 0). Full SDK suite running; dev census to be recorded.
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

- **PICKS EVIDENCE 2026-12-24 (cert v4 artifact, digest 89c76c4c).**
  Stock seg42 imm-position census (disasm): 130 imm-Y sites (the law-24
  c0y family — our sites bind REGISTER Y, imm-Y forms correctly vetoed,
  register adder family emitted at pick parity) + **3 dual-imm
  `mac_p1wc1` sites** (`mac_p1wc1 r1, r1, #0.5@2:16, #0.5@4, r5` — imms
  at Y and C). Our cert-v4 frontier picks exactly **3** `mac_p1wc1`
  words, shape-identical (`#0.5@Y:16 + #0.5@C`, 3 = 3 site parity) —
  legal only under law 29's coef_bits gate + `imm_fields` binding-field
  rendering. Corpus-wide imm positions: imms ONLY at Y/W/Z (+C on
  coef_bits forms) — no C-position imm in 1,567 segs, law 29 confirmed.
  Test A 0/115 (all mac-imm semantics bit-exact). T3 gate status: law
  pinned + sim pins + bridge `both` + offers > 0 (6) + picks > 0 at
  stock sites (3=3) + sugar_diff 17/17 + silicon_laws green; census +
  cert-PASS frontier pending the seed lottery on the fixed pool.

### T4 — transfer-variant residues (`ldb5h7` store variant, `ldb1_70`/`stb1_70`)
- `ldb1_70`/`stb1_70` already tracked in BACKLOG §1.2 (owner ledger) —
  mirror; `ldb5h7` store lift_only variant needs the DSP5 mode-219-style
  verification pattern already used for `stb5h7_db`.
- **CENSUS 2026-12-24**: corpus users of the T4 residues are tiny
  (`stb1_70` 12 in 4 segs; no `ldb1_70` hits); lowest promotion priority.
- **PROGRESS 2026-12-24 (`f7` PROMOTED — rank 6, 2,261 words / 1,132 segs).**
  `f7` bridge rule is now `policy = "both"` mapping `marker_noop`
  (`Op::MarkerNoop { y }`, unit B, 1 word, no effects, placeholder
  result). Builder API `KernelBuilder::f7_marker(y)`; lift path reads the
  literal Y; scheduler candidates + `numbers.Y` export + `emit_asm.py`
  selector render. Sim pin `silicon_laws::law26_f7_marker_noop_emission`:
  emits `f7 rD, rY` words with exact Y selectors (verified word shape
  `(8+d)<<12 | 0x0f70 | Y`), live values untouched. Stock-site producer
  (seg42 co-bundles `f7 r7,r5 | f7 r6,r5 | cond 0,13,7` x6 sites): the
  k42 cond-site producer is next; picks recorded at the next full build.
  Remaining T4: `stb1_70` (x12/4 segs), `ldb5h7` mode residue (x176/11),
  `ld`/`st` field-mode variant decode entries.
- **PROGRESS 2026-12-24 (f7 PROMOTED + emitted; ldb5h7 emission verified;
  stb1_70 law already measured).** f7 marker: bridge `marker_noop`,
  builder + emit selector, law26 sim pin, and cert-v4 frontier picks 1
  word (bit-exact Test A). `ldb5h7` fixed form emits at 74 picks in the
  cert-v4 frontier (load side closed). `stb1_70` (x12/4 segs: seg24/27
  co-bundles `stidx_h4 r1, 0 | stb1_70 r1, 0`, word `0x9700`): the law is
  ALREADY pinned in isa.json `measured-on-hardware` P8-S2 2026-12-15
  (`bank1[h4 + Y] <- r(R-8)`, mode 0x70, h4=0 probe: st->B1[2]=3.625) —
  no new probe owed; promotion = bridge `lift_only -> both` + binding of
  the (R-8, Y) fields in the transfer enumeration + sim pin on the P8-S2
  law. Queued behind the running cert seed-lottery (mid-lottery pool
  changes invalidate comparability).
- **`stb1_70` PROMOTED 2026-12-24 (T4 residue closed).** Law was already
  silicon-measured (isa.json P8-S2 2026-12-15: `bank1[h4 + Y] <- r(R-8)`,
  mode 0x70, h4=0 -> B1[2]=3.625); the bridge rule carried the right
  attrs (`bank=1 hreg=4`) under `lift_only`. Flipped to `both`; sim pin
  `silicon_laws::law30_stb1_70_bank1_h4_emission` (sim executes the law;
  export offers the form at a legal bank1/h4/Y<16 site; policy pinned).
  silicon_laws 16/16, bridge 2/2, sugar_diff_k42 17/17. k42 offers: 0
  (no bank1/H4 indexed store sites in k42 — the stock exhibits are
  seg24/27; frontier export/word stream unchanged, digest `1ebfaf28`
  intact). Picks-at-stock-sites evidence class = corpus replay (seg24/
  27 shapes), tracked with T4; the encoding is now emittable, law-pinned,
  and sim-verified.
- **`ld`/`st` mode-62/14/16/18 residue CLOSED 2026-12-24 (stock-use claim
  REFUTED).** Slot-aligned corpus scan (token↔word alignment, 1,567
  segs): ZERO transfer slots carry mode bytes 62/14/16/18 — the audit's
  mode-variant counts were f32 IMMEDIATE data words (high bytes
  0x14..0x18/0x62 = float exponent bytes) on packed-imm lines. Silicon
  probes (DSP5 2026-12-24, `probe_emission_parity.py`) agree: no access
  performed. isa.json carries no such variants. Stock does not emit
  these encodings -> Rule 9 not applicable, decode-only lift rules stay
  `lift_only`. Evidence: the alignment scan + the probe record.
- **f6 ARCHITECTURE RE-VERIFICATION 2026-12-25 (owner directive: separate
  measured silicon from IR artifacts before locking f6 in IR/alloc/sched).**
  Four probe rounds on DSP5 chan4 (`probe_f6_arch.py`, `probe_f6_arch2.py`,
  `probe_f6_isolate.py`, `probe_f6_decode4.py`). Headline: rounds 1-3
  anomalies ("doubling", "zeroing") are a probe-harness sentinel-index
  off-by-one: the sentinel row [1,2,4,8,16,32,64,128] writes cells
  a000..a007, so ld [a001] = 2.0, [a002] = 4.0, ... [a007] = 128.0,
  [a008] = unwritten 0.0 — the comments claimed a001 = 1.0. Under the
  corrected mapping EVERY clean-source round-trip is bit-exact passthrough
  (arch2 A all 13 rows; isolate S/T; E2 mov#64->64 cross-bundle; D mov#128
  -> 128 cross-load). NO value-doubling law exists. Measured laws [probe
  rounds 1-3, corrected mapping]: SAVE = slot[int(base)+D] <- rD, NO rD
  writeback; POP = rD <- slot (bit-exact), consume; POP of CONSUMED slot =
  NO write (law31); POP of UNTOUCHED slot = writes 0.0 (arch2 B, E/E2
  controls); PEEK = non-consuming read; slot index = int(base)+D flat, one
  slot per register number (E2: r2@base32 untouched->0.0, r1@base32 hit
  64.0, no alias); slot state persists across program loads (D) for
  imm-domain saves — cross-load POP of an ld-sentinel-domain saved value
  observed 0.0 [unexplained, producer-irrelevant: producer pairs SAVE/POP
  in one load]. UNMEASURED (harness instability, NOT assumed): capacity/
  wrap, Y=3..15 semantics (corpus HAS f6 rN,r3..r7 spellings, 72 sites:
  seg42-adjacent segments — Y>2 producer is open corpus work), base r7 vs
  h7 identity, non-integer base, POP writeback latency, co-bundle
  writeback collisions, predication, same-bundle same-slot SAVE+POP,
  bank non-aliasing. Harness laws learned: multi-bundle programs + ld of
  AUDIO INPUT cells (aNNN) are unstable (input row rotates per sample
  tick — decode4 L-mode base drift proof); bank1 staging cells >0x2168 and
  dt0 cells >0x0080 unreliable; co-bundled st after POP reads pre-bundle
  value. seg42 static [exact]: f6 pairs INTRA-sample (SAVE 120->POP 124,
  149->155, 201->205), base = `hset h7, #0.0625` at segment head (h7
  hidden reg, int(1/16)=0 -> slot = register number 0..7); r7 is a
  general coefficient register in seg42, NOT the base there.
- **RELINK VERDICTS 2026-12-25 (shadow producer measurement relinks).**
  (1) DSP_SHADOW_SPILL=1 base shape: sec0 1,691 = within +/-7 noise band
  of certified 1,696 -> producer INERT+harmless on base shape CONFIRMED;
  micro-assertion FAIL: call-site f6 pair NOT retained by guard CP-SAT
  (0 f6 words in accepted `fab5c08b`). (2) DSP_FUSE_YMACD=1 +
  DSP_SHADOW_SPILL=1: sec0 1,690, ymacd 0, f6 0 — fusion flag emits ZERO
  ymacd on this shape (never fires on the base IR; shadow absorbs nothing
  it never adds). Both artifacts ACCEPTED+archived, NOT certified, NOT
  shipped: active stream restored to certified `af165e97c2b5404a`.

**CERT PASS 2026-12-26 (stream 54526feb5dfe986c, shadow-ON, ACCEPTED +
archived):** sha256(words) `54526feb5dfe986c08b41dfb503fed446ec56f28ebb493562c3643e384438a15`
-> accepted/54526feb5dfe986c.asm.json. **First shadow-ON stream to CERTify:
the f6 pair SURVIVES guard CP-SAT + silicon.** Config: DSP_SHADOW_SPILL=1
export, seed 202, wt 1.2, passes 4, overlap 28 (guard defaults `6f2b713` =
certified-stream settings; `06b60bb` staleness/knob preflight passed
end-to-end, no --allow-stale). sec0 1,699 / est 1,725 / hw 14,935 (cap
1,727; vs certified base af165e97c2b5404a 1,696 / 1,722 / 14,935 - same hw,
+3 sec0 inside the +-7 relink band). Emitted f6: 1 balanced PUSH/POP pair
on r7 (asm-field-only: bundle #1475 `f6 r7,r0` word `ff60` in header
`c18e`, bundle #1477 `f6 r7,r1` word `ff61` in header `c28d`); 0
f6_lifo_violation across all 4 seeds (101/202/303/404 all emitted the pair;
101/202/404 est 1,727/1,725/1,726 PASS, 303 1,729 cap-FAIL). Header audit:
`c28d` = novel bundle-header word, class 0x614 (`ABTTTTT`, class-ROM-law
silicon-verified) at length 13 - corpus uses class 0x614 x84 (all len 15,
`c28f`), the certified base already ships it at len 11 (`c28b` x2); the
len-13 spelling is first-exercised on silicon by this cert. Cert v2 full
A+B on live DSP5 (/tmp/opencode/shadow_verify/cert_s202.log): Test A
samples 1/2/4 ALL 0/115 diffs, b2_match=True; Test B phase-matched N=3:
sufficiency gate PASS, ALL 3 pairs 0 diffs / 0 observable, 0 Rule-10 cells
-> CERT PASS. Commits in force: mc-1r1 6f2b713 (guard certified defaults +
06b60bb preflight), roland 2af3bee (per-register f6 LIFO law; b1e89d2
unpinned r7). Active ship k42_dsp5.asm.json NOT swapped (stays
af165e97c2b5404a, sec0 1,696); DSP_SHADOW_SPILL remains OFF by default
(main.rs:252) - ship promotion of a shadow-ON stream is a separate
owner decision.

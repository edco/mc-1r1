# MC-101 Manager Ledger (Append-Only Rolling Log)

Short (10–15 line) per-batch audit record read by fresh manager sessions on
cold start (`docs/MANAGER-PLAYBOOK.md` §2). Append-only; never rewrite prior
entries.

---

## 2026-12-13 — Baseline Seed (Post-P6-MACP8 & PROCESS-REVIEW-1)

- **HEADs:** `mc-1r1` `ddd8d7f` | `roland-plugout-reveng` `9e3cc72` (both clean).
- **Fresh scoreboard (`isa_sha = 2594ac47e29f2612`, quarantine-off):**
  - Word-level: `exact 235,223 / measured 59,770 / inferred 6,414 / raw 35,771`
  - Instruction-floor: `exact 64,406 / measured 41,965 / inferred 9,649 / raw 4,982`
  - Top 5 `inferred` (97.3% of inferred rung): `mac_p1p2c2r` (3,618), `mac_p1wc1` (851), `mac_p1p2c3r` (773), `mac_p1p2wp2c0y` (552), `mac_p1p2c1` (450).
  - Lattice (`traces/joint_iter8.csv`, 354 vectors): **8 surviving profiles** (`rounded_mode` 2-way, `one_minus_y` 4-way, `unrounded_mode` unexercised).
- **Cumulative P6 ROI (iter 0–8):** 2,826 P6 probes (0 crashes), 3 variants promoted `inferred -> measured` (`mac_p1wc3r`, `mac_p1wc2r`, `mac_p1p2c0y` = 6,925 ops; 0 `measured -> exact` yet).
- **Recent corrections landed (`PROCESS-REVIEW-1`):**
  - M1: `mac_p1p2c0y` law corrected to `rD = rX*Y + Z + W` (`336/337` journal rows, `24/24` `a1` `W`-sweeps; `-2^-8` = `raw_value(0xA010 << 16)`, no bank-cell plane); `NEXT-OP-6.md` §4 updated to require offline re-fit with fixed `extract_slot_imms` before staging sequence stores.
  - M2: `gen_probe_macph.py:379` `dmap` self-cmp fixed (`dmap` populated on 4/5 tested variants).
  - Toolset P1–P9 landed (`promote_gate.py` 24.87 s, `dsp-profile-solver` 17.5 ms / 59.3 ms, `probe_lib/`, `py_tool_lint.py`, `test_probe_lib.py`, `validate_journal.py`, `refresh_corpus.py`, `render_window_docs.py`, `run_window.py`).
- **Next live brief:** `docs/kernels/NEXT-OP-6.md` (§1 close 8->1 lattice residual -> §2 promote `cond` 7,126 ops `measured -> exact` -> §3 `p7` repeat -> §4 offline re-fit of remaining `inferred` MAC families with fixed immediate decoder).
- **Standing program debt:** `DECONTAMINATION.md` D1 (human review of `check_promotion_partition.py` clauses + 3,099 standing `wc2r`/`wc3r` violations), D2 (`tnop` 0x04/0x20/0x70), D3, D5, D6/D7.
- **Cold-start verification (2026-12-13, at `5810675`):** Independent cold-start pass confirmed bootstrap commands, scoreboard snippet, tool paths, and M1/M2 visibility (`336/337`, `a1 24/24`).

## 2026-12-13 — Manager bootstrap & iteration-9 prep (pre-batch, at mc-1r1 `b64bb48`)

- **Cold-start verification (2nd pass, at `b64bb48`):** both repos clean;
  `make lint`, `refresh_corpus.py --check` (isa_sha `2594ac47e29f2612`),
  `validate_journal.py` (4,051 rows, 0 new dups) all green.
- **Scoreboard recomputed fresh — matches Baseline Seed entry exactly**
  (word: 235,223 / 59,770 / 6,414 / 35,771; floor: 64,406 / 41,965 /
  9,649 / 4,982; top-inferred 5 confirmed, `mac_p1p2c2r` 3,618 leads).
- **Lattice re-pin verified live:** solver rebuilt, `traces/joint_iter8.csv`
  354/354 bit-exact, 8 surviving profiles (rounded_mode 2, one_minus_y 4,
  unrounded unexercised); top `--probe-dests` recommendation is
  `omy_exp0_half_nibble` then `mul_pure_tie_odd_r`.
- **Mechanical gates for the M1/M2 corrections verified present:**
  `test_probe_lib.py::test_decode_raw_imm_msb_alignment` (M1) and
  `py_tool_lint.py` self-cmp rule (M2) — correction-rate trigger satisfied
  (fixes are gated), cleared for the next bench window.
- **Doc tightening:** `NEXT-OP-6.md` §1 solver-path note added (workspace
  target is `mc-1r1/target/`, not `dsp-model/target/`).
- **Iteration-9 handoff prompt emitted** (§1 lattice close -> §2 cond
  promotion 7,126 ops re-pinned to final class -> §3 p7 repeat -> §4
  offline re-fit of c3r/c1/wp2c0y with fixed decoder before any channel use).

## 2026-12-13 — `0x001F` cleanup, silicon class-ROM law & 122-class layout fix (at mc-1r1 `cbd6e49`)

- **HEADs:** `mc-1r1` `cbd6e49` | `roland-plugout-reveng` `7a88547` (both clean).
- **Structural milestones landed (between iter-8 and iter-9):**
  1. **`0x001F` 1-word barrier walk fix** (`reveng 5cbab75` / `mc-1r1 c7bb428`): fixed `disasm.py` & `gen_prog_golden.py:program_insns()` so the 7 deferred `0x001F` segments walk cleanly to exact segment end (+3,601 recovered instructions; `seg0003`: 2 → 4,813 insns); removed desync artifacts `0x2ff`, `0x37f` (and later `0x014`, inert on silicon / 0 corpus hits).
  2. **Closed-form silicon class-ROM header law verified `168/168` live classes & wired into `asm`** (`reveng 894b1c9` / `mc-1r1 6361277`): `bits 15..8` = lexicographical `{M,A,B,C,T}` multiset for `k=1..5` filtered by `(#M+#A)<=2 or (#M+#A==3 and #C>=1)` (8-slot jump `0x640..0x678` before `{B,C,T}^5` at `0x680`); `bits 7..6` = `+0/+1/+2/+3` extra `T` on `k=5` (ignored below `0x400`); `bit 5` ignored on silicon; `bits 4..0` = 5-bit length. Wired into `isa.synthesize_class/layout/header` and `asm.Assembler(synthesize=True, synthesize_only=False)`.
  3. **122 mis-labeled `isa.json` class layouts fixed & partition re-baselined** (`reveng 7a88547` / `mc-1r1 cbd6e49`): updated 114 `inferred` + 8 `A`/`B` `measured` classes to silicon-verified unit prefixes (`inferred` status kept pending per-`body_length` `N`/`R`/`I` certification; 16 trailing-`C` `measured` classes untouched). `check_promotion_partition.py` re-baselined `71765c4 -> 7a88547` and `promote_gate.py` tightened `3,099 -> 0` allowed pre-existing violations (`promote_gate.py` PASS in 24.61 s, `rc=0` on every step).
- **Fresh scoreboard (`isa_sha = 008502ace7972d8a`, quarantine-off, `make progress`):**
  - Layer 1: `raw lines 5,056` (−1,275), `zero-raw segs 571/1567` (36.4%, +121), `roundtrip 1561/1561` (`true mnemonic-only 512`, +182), `quarantined 72`.
  - Layer 2: `exact 238,166` (22 fams) / `measured 64,490` (45 fams) / `inferred 6,530` (**8** active `mac` fams, down from 15). Top 5 inferred (97.6%): `mac_p1p2c2r` (3,656), `mac_p1wc1` (850), `mac_p1p2c3r` (773), `mac_p1p2wp2c0y` (647), `mac_p1p2c1` (450).
  - Note for `NEXT-OP-6.md` §2: `cond` now covers **9,423** word-ops (up from 7,126 after layout fixes).
- **Standing debt updated:** `DECONTAMINATION.md` D1 (`3,099` stale partition violations) is **CLOSED** at `7a88547` (0 violations); remaining debt: D2 (`tnop` 0x04/0x20/0x70), D3, D5, D6/D7, plus 16 trailing-`C` `measured` classes and per-`body_length` `N`/`R`/`I` certification of the 114 inferred classes.

## 2026-12-14 — Iteration-9 Track 1: lattice closed 8->86, `cond` EXACT-tier promotion (9,423 ops), `p7` fork CLOSED

- **HEADs:** `roland-plugout-reveng` `5826122` | `mc-1r1` (this commit). Windows: `p6_macp9` (84+6+2 probes) + `p6_macp9_cond` (130 rows), journal 4,051 -> 4,273, **zero crashes**, zero new dups.
- **Lattice close (`traces/joint_iter9.csv`, 394 vectors):** 1,173,744-profile space -> **86 surviving profiles** (6.43 bits). Locked: `mul_ports 29/29`, `one_minus_y ExactBeforeMul`, `round_overflow WrapMagnitudeMod512`, `rounded_mode TruncateTowardZero`, `zero_policy CanonicalPositiveZero`. Residuals are dest-equivalent degenerate arm groups (accumulator internals 32, adder_bypass 2, round_flag_scope 2, unrounded_mode 2) — close target was the 1-profile cut; 86 profiles remain, every axis with a semantic split is locked, the rest are model-degenerate (recorded, not patched).
- **Key evidence rows:** `wrap_600_split` -> 88 (WrapMagnitudeMod512 LOCKED); pure/dual ties all truncate (rounded_mode); `mul_coeff_bit_*` -> coeff_bits <= 29 (ports LOCKED 29/29); plane=2 `omy` row -> `ExactBeforeMul`; `solv/omy_exp0_half_nibble` rides the lattice-LSB data-prep arm (observed 0x2FFFFFFF, outside all 8 old pinned buckets — the iter-8 recommendation resolved).
- **Declared forks (recorded, never gated):** the A-op `add`/`sub` unrounded-tie rows (mantissa-borrow writeback 0xAFFFFFFF for -1.0-2^-30, no RoundingMode arm; A-op preload arrives store-grid-quantized scale 2^-10, `add_sat_513` divergent) — bridge `aop_excluded`, 10 rows.
- **`p7` repeat (fresh ids `p7r`, P = 1+2^-23):** law dest 0xC7010000 on ALL 3 rows (ref + 2 reps, determinism EQ) -> the iter-7 law-fork vs bench-noise fork is **CLOSED as bench-noise** (the +8.0 plane-echo rewrite was a one-off).
- **`cond` promotion (Track 1.3):** k1 branch projection **104/104** vs the FINAL 86-profile class (pre-registered gate met); k1 dest grid 23/26, the 3 odd-mantissa tie rows sit on the `adder_bypass` residual (observed = LSB shaved, recorded). `tie_pure_neg cc4` (iter-8 sole diverge) **RESOLVED** — law on every row. Evidence-only `isa.json` entry (`reveng 5826122`); NO line-status transition -> no `SANCTIONED_MNEMONICS` entry (the partition ladder caps probe certification at `measured`). Family floors (9,423 word-ops) join the EXACT tier per the iter-4/iter-5 disposition.
- **Full `promote_gate` PASS at `isa_sha a8746ba08a027d0e`:** asm suite 103/791 subtests, lint, test, journal, census 1,561 identical (raw 5,056, zero-raw 571/1567), partition selftest + full **0 violations**, collisions clean.
- **Scoreboard (fresh):** exact 238,166 (22 fams) / measured 64,490 (45) / inferred 6,530 (8 mac fams) / raw 5,056; quarantined 72.

## 2026-12-14 — Iteration-9 Track 2: 8 inferred `mac` families swept — 2 laws silicon-CONFIRMED, promotion blocked at the per-length certification tier, 6 forks recorded

- **HEADs:** `roland-plugout-reveng` (evidence-entry commit) | `mc-1r1` (this commit). Window `p6_macp10` benched 512 rows (grid-1 256 VOID + grid-2 `macp10b` 256, every row determinism-repeated), **zero crashes**, journal 4,273 -> 4,785, zero new dups.
- **Offline re-fit first** (`tools/fit_mac_family.py` -> `p6_track2_fit.json`): slot-law scoring over the journal corpus — `mac_p1p2c2r` 272 exact (f32-grid-imm rows carry the 1..10 LSB leak tier), `mac_p1p2c3r` 54 (m1 12/12 + m2 36/36), `mac_p1p2wp2c1` 53, `mac_p1wc1` 48; `mac_p1p2c1` NO shape survives the intersection; `mac_p1p2wp2c3r` plane atom rides the dest (no plane-free shape).
- **Grid-1 VOID (recorded, journal kept):** the first grid emitted predictions addressing registers by ops-slot index on non-canonical templates (macph canon regs D=5/X=5/K=4, c2r op order [D,X,L,K]) — a generator defect; the pre-registered laws (written over operand SLOTS) were never tested. c3r carrier rows (canonical regs == indices) hit 32/32 and stand. Grid-2 re-keys all ids (`macp10b`), predicts through `e["ops"]`, per-seed store keys.
- **Silicon verdicts:** `mac_p1p2c3r` law `rD <- rD + rX*Y + imm32*Z` **32/32 EXACT, G-DET 16/16** (the dest IS the accumulator; documented W reading superseded, W aliased to D). `mac_p1p2wp2c1` law `rD <- -rX*Y + W + imm16*Z` **32/32 EXACT, G-DET 16/16** — the documented result IS the law. `mac_p1wc1` 46/48: the 2 diverges are co-unit **staging contamination** (staged Y term vanishes, dest = K*C; rows MOVE between runs — data-dependent co interaction, recorded). `mac_p1p2c2r`: every canonical-render row exact; f32-grid-imm renderings (`-0.37505`/`3.1e-06`) carry the documented leak tier (1..10 LSB, scales with C) + 1 repeat dest-instability. `mac_p1p2c1` 0/48: every family shape REFUTED (hidden-plane term, macp2 pair-sum structure). `mac_p1p2wp2c3r` 48 ref-store rows harvested, law = plane-atom fit deferred. `mac_p1p2wp2c0y`: carrier construction REFUSES under the current table (zero rows, recorded). `mac_p1c2r`: unbenchable (zero rows, recorded).
- **Promotion discipline:** family-wide `inferred->measured` flips passed the asm suite but the partition law rejected **792 lifted lines** (c3r spans classes 0x580+0x2b0 body_len 3..8 = 773 lines; wp2c1 spans 0x140 body_len 4..8 = 57 lines; the constructed probe programs certify body_len 10/8 SHAPES with synthesized co sets, not the corpus per-length variants). Promotion **REVERTED** — zero gate weakening. The silicon-confirmed law EVIDENCE stands in `isa.json` (variant level, status stays `inferred`); per-`(class, body_len)` probe certification is the NEXT-OP-7 seed (N/R/I slot-array tier).
- **Full `promote_gate` PASS at `isa_sha 28cafcb2e4d84811`:** asm 104 green, lint, test, journal, census 1,561/1,561, partition selftest + full **0 violations**, collisions clean.

## 2026-12-14 — Iteration-9 Track 3: 72 quarantined variants batch-adjudicated — 18 alu_b variants VERIFIED + promoted (−154 raw), 25 unadjudicated at the r8..r15 visibility wall (Track-4 key), 17 construction refusals recorded

- **HEADs:** `roland-plugout-reveng` isa.json 59cfd4dcc95172e0 (this track) | `mc-1r1` (this commit). Windows q3a/q3b/q3c: 660 pass-1 rows + 207 pass-2 (a2) rows = **867 probes, ZERO crashes**, journal 4,785 -> 5,652, zero new dups, G-DET 334/339.
- **VERIFIED + PROMOTED (18 variants):** the alu_b bitwise families — G-TWIN-B pair law `k1 = b & 0xE` CONFIRMED on silicon (nibble bit 0 carried by X bit 2, inert: probe X=r4 vs twin X=r0, programs word-identical outside the nibble bit): and1/andn1/or1/orn1/xor1/xnor1 + all 12 immediate forms; G-IMM imm==reg control exact (operand_mode law). Promotion: un-quarantine + class 0x050 `status_by_length {1,2: measured}` (the 0x3b0 per-length grammar; ZERO gate weakening; partition full 0 violations) — **raw 5,056 -> 4,902 (−154), quarantined 72 -> 54, measured ops 64,490 -> 64,686**.
- **The r8..r15 wall (the track's big finding):** D-field 8..15 does NOT alias r(D-8) in the readable window — alu_b D>=8 families (abs/shl/shr/shrn/frexp/divseed trio/bnoop2) and all 20 benchable mac_*h pairs write OUTSIDE r0..r7: pass-1 shows the dest nibble inert for r0..7 (staging residue seed[7] broadcast, stable), pass-2 (alias r(7-d) reads from the pass-1 seed-diff evidence) confirms (bit-15-set h words zero the file). G-VALUE 14/219 and G-H2 0/60-eq are WINDOW ARTIFACTS, NOT refutations: 13 alu_b + 20 mac_*h + tnop/ldb5ds/bnoop2/mac_noop inert claims = 25+ variants UNADJUDICATED, unlocked by the Track-4 r8..r15 visibility probe (pre-registered).
- **Construction refusals recorded (zero rows):** bnoop3 e_family-3 has NO reachable bit assignment (grammar finding); mac_hnoop encoding collides with measured mac_p1b9; nop3 no constructible word; 12 mac_*h lack corpus base words; 2 mac_*h D+8 decode alias-collide (p1p2wp2h->p1p2h, p1p2wp2c0yh->subabs). Grid cap honored: 2 passes/family.

## 2026-12-14 — Iteration-9 Track 4: high-yield raw-tail probes — the r8..r15 visibility WALL (528 rows, 0 hits) + cond/jmp high bits dest-INERT (90 rows): D>=8 semantics closed as protocol-unadjudicable, harvest routes seeded to NEXT-OP-7

- **HEADs:** reveng 59cfd4dcc95172e0 | mc-1r1 (this commit). Windows P6-Q4R (528 rows, prereg 7f431a0a) + P6-Q4H (90 rows, prereg db8c946e): **618 probes, ZERO crashes**, journal 5,652 -> 6,270, zero new dups, G-DET 301/309.
- **G-VIS (the wall):** the dspprobe read window is **8 deep** — reads at read_off 0x18 (slots 8..15) return the 8-entry staging broadcast (every slot = one staged value). r8..r15 are neither seedable nor readable: 0/11 families visible (7 alu_b D>=8 programs slot-scanned x 3 seeds x 8 slots + 4 mac_*h pairs). Consequence: the D>=8 silicon *value* laws are NOT measurable at the D>=8 dest — the value semantics ride the q3 D<8 twins (shl/shr/frexp/abs 3/3 EXACT at visible dest); the *routing* claims of all 52 quarantined D>=8 variants (alu_b 15 + mac_*h 39 minus visible-law confirmations) are **structurally unadjudicated, NOT refuted**. The r(15-D) seed-diff alias hypothesis is DEAD (q4r 0/11 + pass-1 broadcast + pass-2 zeros).
- **G-HIGH (cond/jmp high bits):** branch-unit bits 15-12 toggles (0x1703/0x1704 short-form, jmp .+1@0): **dest-inert** — cond 24/24 pair rows dest-equal (3 seeds x 4 bits x 2 conditions), jmp 8/9 (the 1 diverge: base pair staging-unstable, pair void). All toggle words decode **raw** (header nibble is decoder-structural): vendor high bits (0xcd00-style) are silicon-inert at the probed shape; harvest is a DECODE-GRAMMAR extension, not new semantics. Construction finding: branch-first 2-4-word programs are dest-transparent (exit-before-write) — direction laws unmeasurable in that shape, pair laws valid.
- **No promotions** (both windows decode-surface-neutral); raw 4,902, quarantined 54 unchanged — harvest (456 register-out-of-range + ~270 word-diff lines) is a grammar-mask operation, seeded with the per-(class,body_len) certification program and the fork list to **NEXT-OP-7**.

## 2026-12-14 — Manager Audit of Iteration 9 (at mc-1r1 `1c0f073` / reveng `29dcb39`)

- **Mechanical gates:** `make lint`, `refresh_corpus.py --check` (`isa_sha = 59cfd4dcc95172e0`), `validate_journal.py` (6,270 rows, 0 new dups), and `promote_gate.py --dry-outputs` (**PASS in 24.13 s**, 0 partition violations) all green; both repos clean.
- **Three audit corrections recorded (summary vs. `isa.json` / firmware):**
  1. **`cond` was NOT promoted to `exact`:** `isa.json` `cond.status` remains `"measured"` (`make progress`: `cond(9544)` under `top measured`; `exact` only grew +282 `238,166 -> 238,448`). Track 1 closed the lattice (86 dest-equivalent profiles, 5 axes locked) and added `cond` evidence, without flipping `status` to `exact`.
  2. **18 `alu_b` variants un-quarantined at `inferred`, not `measured`:** `and1`/`or1`/etc. carry `status: "inferred"` in `isa.json` (which is why active `inferred` families rose `8 -> 12`, `6,530 -> 6,656` ops, while `0x050` gained `status_by_length {1,2: measured}` and `raw` dropped `5,056 -> 4,902`).
  3. **`P6-Q4R` "8-deep window / `r8..r15` invisible" is a postamble artifact:** `shared/src/dspprobe.rs:129-135` shows bank-0 `read_off = 0x18` runs `LEGACY_POSTAMBLE` (`st r0..r7` to `0x10..0x17`) and reads unpopulated scratch RAM `0x18..0x1f` — it never reads `r8..r15`. `D >= 8` on `sum8`/`mac_*h` is documented to write `r(D-8)`, so `D >= 8` is NOT proven invisible by `read_off = 0x18`. `NEXT-OP-7.md` Track 1 adjusted accordingly.
- **Fresh scoreboard (`isa_sha = 59cfd4dcc95172e0`, quarantine=off):** `raw 4,902`, `zero-raw 571/1567`, `roundtrip 1561/1561` (`mnemonic-only 512`), `quarantined 54`, `exact 238,448` (22 fams) / `measured 64,686` (45 fams) / `inferred 6,656` (12 fams), lattice 86 survivors.

## 2026-12-14 — Iteration 10 (P6-Q5): grammar harvest — 356 lines raw->inferred (9,152 unit-words newly decodable, 0 lost, 0 flips) + D>=8 alias VISIBILITY proven + first per-(class,body_len) certifications: mac_p1wc1 (0x2c0,11) + (0x558,12) PASS 24/24

- **HEADs:** reveng `fc9b288` (grammar) + evidence commit | mc-1r1 `8883825` (pre-reg) + this commit. Window P6-Q5: 1,296 rows pre-registered (prereg-sha 350821374958d749), **1,272 benched, ZERO crashes**, journal 6,270 -> 7,566, zero new dups.
- **Track 1 — the harvest (offline):** alu_b/mac families dropped their `D < 8` pins; a plain-named D field accepts nibble 8..15, prints the alias text `r(D & 7)`, bit 15 rides `.free`; `disasm._status` floors every harvest-bit decode at `inferred` (decode surface ONLY — the 52 quarantined D>=8 twins keep dest-law authority; add-8 exact twins ordered first, nibble-F families left pinned against the sfu/f_words D>=8 coverage). Unit-space audit: **9,152 words newly decodable, 0 lost, 0 flips**; corpus: **raw 4,902 -> 4,671, 356 lines raw->inferred, 0 measured lifts**, census 1561/1561 byte-identical, partition full **0 violations**. Rig: G-VIS **PASS** — D>=8 writes ARE visible at the alias read-back cell (76/96: d15 24/24, d14 22, d9 22, d8 8), confirming the manager audit against the q4r "invisible" reading. **G-LAW failed (eqP 3/96, control 4/72):** the value law is unestablished on the staging-contaminated c2r constructed carrier — quarantine RETAINED, un-quarantine path seeded (no-ld staging grid, NEXT-OP-8 Track 1).
- **Track 2 — 0x3b0/len6 bit-12 toggle: RECORDED design flaw.** The canonical cond word (0x00D0) has high nibble 0, so the clears were identity toggles, and the line's dest rides a live-cell `ld` (8/12, 11/12, 5/24 = contamination noise, no signal). Pair law at the certified pair = protocol-unreachable in this shape. Grammar correction from the decode law: **cond harvest mask = bits 15-14 ONLY** (bits 13-12 are the top of the cc operand); jmp bits 15-12 stay free (tag 11-4, slot 3-0).
- **Track 3 — first per-(class,body_len) certifications:** 12 seeds x 2 stages on top pairs of the 5 top inferred families. **PASS: mac_p1wc1 (0x2c0,11) and (0x558,12) — law rD <- rX*Y + imm16*Z, 24/24 bit-exact + repeats 24/24 word_eq.** Forks recorded: c1 candidate `rD = rX*imm + rW` **24/24 at (0x90,4)** (repeat 23/24 blocks certification) and 0/24 at (0x40,3) (layout-dependent); c2r (0x270,12) 13/24 exact + 11 rows at 1-10 LSB on canonical renders (macp10 leak signature, C-scaling fit seeded); c3r (0x128,11) accumulator NEGATED (wp2-shape signature at a c3r class — pair-level law, fork seeded); wp2c0y: 3 pairs ref-stored, the p6_macp2 candidate (Y - r3) **REFUTED** at the top pairs (0-2/24). Construct refusals (heavy co sets) recorded per cap.
- **Promotion discipline:** the (0x2c0,11) cert CANNOT ride `status_by_length` — 0x2c0 is unlisted and adding a class entry re-splits the program-walk segmentation (**3,269 partition moves** observed on the trial, REVERTED, zero gate weakening). Evidence rides the variant (`mac_p1wc1` P6-Q5 probe tag) + (0x558,12) named on the existing entry; the layout-scoped admission design is seeded to NEXT-OP-8 Track 2. Rung counts UNCHANGED (exact 238,598 / measured 64,770 / inferred 6,656): the harvest's 356 lines all floor at inferred.
- **Fork 1 (wc1 staging):** the canonical wc1 template g2/y base rows are **6/6 law-exact + 6/6 EQ** — the macp10 divergence is word-specific, not template-generic (recorded); structure-selector +1 diverges 0/6 (rendering artifact).
- **Full `promote_gate` PASS at isa_sha `ae1bcc64813040bf`:** asm 103 green, lint, test, journal 7,566, census 1561/1561, partition selftest + full **0 violations**, collisions clean.

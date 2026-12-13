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

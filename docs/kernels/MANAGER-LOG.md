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
- **Cold-start verification (2026-12-13, at `5810675`):** Independent cold-start pass confirmed bootstrap commands, scoreboard snippet, tool paths, and M1/M2 visibility (`336/337`, `a1 24/24`). Note: `fix-one-opcode.json` in `mc-1r1/` root is gitignored raw session metadata (ignore).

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

# MC-101 Kernel-Reimplementation Program — Process & Toolset Review 1

- **Date:** 2026-12-13
- **Scope:** Read-only audit + live offline timings/dry-runs of `mc-1r1` (HEAD `f3ae616`, 322 commits), `roland-plugout-reveng` (HEAD `a6519a1`), and `mc-101-re` (`sdram1.bin`, 3.6 MB). Zero journal appends, zero `isa.json` edits, zero promotions executed.
- **Evidence baseline (recomputed fresh 2026-12-13, `isa.json` sha16 `6be176912891f690`, 14-core host):**
  - Corpus (`--quarantine off`, fresh `kernel_stats.py --no-cache`): **1,567 segments**, **121,002 instructions**, **301,407 decoded units** (`exact` 235,223 / `measured` 59,770 / `inferred` 6,414 / `raw` 35,771 word-level; `exact` 64,406 / `measured` 41,965 / `inferred` 9,649 / `raw` 4,982 instruction-floor). *(Note: committed `docs/kernels/kernel_stats.json` is STALE at pre-macp8 sha `4de978dcbc245dba`.)*
  - Soft-op cohort (fresh `softop_cohort.json`, `6be17691`, quarantine off): **66,184 soft ops** = **6,414 `inferred`** (15 families) + **59,770 `measured`** (47 families) + **0 `fitted`**; **4,982 raw lines**.
  - ISA table (`roland-plugout-reveng/asm/isa.json`): **202 variants** (`40 exact / 77 measured / 84 inferred / 1 raw`; **72 quarantined** across `alu_a:1, alu_b:33, mac:36, transfer:2`), **264 classes** (`1 exact / 116 measured / 147 inferred`).
  - Tooling (`mc-1r1/tools/`): **70 Python scripts, 22,869 lines** (5,189 lines in `probe_campaign.py` alone; 6,150 lines across 7 `gen_probe_mac*.py` files); Rust numfmt lattice (`dsp-model/src/numfmt/` + `dsp-profile-solver.rs`): **4,412 lines**.
  - Journal (`docs/kernels/probe_journal.jsonl`): **4,051 lines** (`4,051 done`, `0 crash`, `0 parse_err`), **4,023 unique IDs** (**28 duplicate `done` IDs**, 11 with differing readbacks). Playbook loop iterations 0–8 (P6-MACNULL..P6-MACP8): **2,826 journal rows**, **3 variants promoted** (`mac_p1wc3r` 480 ops, `mac_p1wc2r` 2,771 ops, `mac_p1p2c0y` 3,674 ops = **6,925 ops** `inferred -> measured`; **0 ops** `measured -> exact`).

---

## Executive Summary of Highest-Leverage Findings

1. **One uncached function (`tools/gen_prog_golden.py:program_insns`) wastes ~4–6 minutes per promotion window.** It re-reads and pure-Python byte-swaps the 3.6 MB `sdram1.bin` + re-parses `programs.json` on *every* segment call (116.3 ms/seg × 1,567 = **182.3 s** single-threaded). Caching `sdram1.bin` + array slice-swap runs all 1,567 segments in **34.5 ms** (**5,276× faster**). Combined with parallelizing `roundtrip_census.py` (measured **256.12 s -> 7.25 s**, **35.3× faster**) and moving `isa.Table.load()` into worker initializers, the full promotion + cohort refresh gate drops from **~362 s (~6.0 min)** to **~25–30 s** with zero weakening of any check.
2. **Five-to-six-way manual prose duplication per window is the largest human/agent turn cost (~15–30 min/window) and already causes silent record drift.** Every window manually re-narrates identical results into `p6_*_verdict.json`, `NEXT-OP-N.md`, `NEXT-OP-(N+1).md`, `ISA-GAPS.md`, `KERNELS-SURVEY-1.md`, `OPCODE-TO-EVIDENCE-PLAYBOOK.md`, and a 60–90 line commit body. Consequence: `KERNELS-SURVEY-1.md` silently skipped P6-MACP6 and P6-MACP7 (jumping §26 -> §27) and duplicated §16; `p6_macph6_verdict.json` still holds the uncorrected instrument claim; `kernel_stats.json` was left stale after P6-MACP8.
3. **Four active silent-correctness hazards in `tools/` directly threaten evidence discipline right now** (found during audit):
   - **`tools/gen_probe_macp2.py:101-104` (`_imm_val`)** decodes `#raw.a010@0:16` without left-shifting by `32 - width` (`9.54e-6` instead of `raw_value(0xA010 << 16) == -2^-8`). **This single bug drove 4+ iterations of chasing an imaginary bank-cell plane on `mac_p1p2c0y` (336/337 `c0y` journal rows — including 24/24 `a1` `W`-sweep rows across 6 distinct `W` values — already fit `r1*Y - r2 + W`!) and resulted in a misstated law in `isa.json` and a misguided `NEXT-OP-6.md` §4 plan** (full proof in §5 M1).
   - **`tools/gen_probe_macph.py:379`** has a 1-character self-comparison typo (`if regs[i][0] != regs[i][0]` instead of `regs0[i][0] != regs[i][0]`), making `dmap` unconditionally empty and fabricating a false architectural claim in `ISA-GAPS.md` L200 and `KERNELS-SURVEY-1.md` L1060 — 4 of 5 tested variants actually have a clean 4-bit D-field map at word 1 bits 12..15 (full proof in §5 M2).
   - **`tools/kernel_stats.py:86`** omits `quarantine` from its cache key: running `--quarantine off` after a `quarantine=on` run returns cached `quarantine=on` counts (`raw: 2593`, `ops: 311064`) in 0.051 s and stamps `"quarantine": "off"` on them!
   - **`tools/gap_register.py:119`** overwrites `docs/kernels/ISA-GAPS.md` from scratch (`open(OUT_MD, "w")`), which will **destroy 340 lines of append-only dated dispositions/corrections (L162–502)** the next time anyone runs it.
   - Additionally: 2 of 4 hand-rolled `raw_encode()` copies in `tools/` (`fit_c0y_law.py`, `probe_campaign.py`) diverge from `isa.Table.raw_encode` (1-LSB and `-0.0 -> 0x80000000`), bypassing the Rust<->Python cross-lock test.

---

## §1. Friction Inventory (Ranked by Minutes-Per-Window)

Timings below are fresh-measured on this host (14 CPU cores) on 2026-12-13; turn-time estimates derive from `fix-one-opcode-retro.md` (141 min total, ~111 s tool execution -> >98% agent/human turns) and git commit timestamp spans across iterations 1–8 (`mc-1r1` git log: P6-MACP2 95 min, P6-MACPH 175 min, Phase C + lattice 122 min, P6-MACP6 58 min + 118 min corrections, P6-MACP7 55 min, P6-MACP8 213 min).

| Rank | Friction Item | Est. Cost / Window | Measured Evidence & Root Cause |
|---|---|---:|---|
| 1 | **Multi-doc narrative hand-sync (5–6 files/window)** | **15–30 min** (turns) | Git numstat across iterations 0–8: **118–415 Markdown lines/window** hand-written across 3–5 docs (`NEXT-OP-N`, `NEXT-OP-(N+1)`, `ISA-GAPS.md`, `KERNELS-SURVEY-1.md`, `PLAYBOOK`) + ad-hoc prose `verdict.json` + 60–90 line commit messages. Already caused 2 dropped sections (`SURVEY-1` skipped P6-MACP6 & P6-MACP7), duplicate §16, and stale `p6_macph6_verdict.json` after correction. |
| 2 | **Per-campaign generator & fit/report boilerplate (7 scripts, 6,150 LOC)** | **15–25 min** (turns) | Each iteration writes 287–1,547 LOC (`macph` 1,547, `macph5` 1,235, `macph6` 878, `macp7` 948, `fit_c0y_law` 470, `macp8` 287). Module docstrings alone are 44–203 lines; custom `report()`/`verdict()` functions are 105–327 lines/file; `_ent()` (4×), `f32`/`f3` (10×), `raw_encode` (4×), `load_agenda` (2×), and journal parsing (10×) are repeatedly rewritten. Note the trend: `macp8` dropped to 287 lines only by importing 7 prior campaign scripts as accidental libraries. |
| 3 | **Uncached `program_insns()` + single-threaded `roundtrip_census.py` + uncached `Table.load()` in promotion protocol** | **6.0 min compute** (+ 5–10 min manual diffing/re-runs) | Fresh timings: `roundtrip_census.py` **256.12 s** (single-threaded + 1,567 × 116.3 ms `sdram1.bin` byte-swaps), `check_promotion_partition.py` **26.39 s** (1,567 × `program_insns` + 3,134 `isa.Table.load()`), `check_promotion_collisions.py` **19.17 s**, `softop_report.py` cold **18.48 s**, `kernel_stats.py` cold **18.37 s**, `scan_bank_feeds.py` **18.05 s**. Meanwhile Rust `make test` (all 8 suites, 1,723 tests) is **3.81 s**, `pytest asm/tests` (95 tests) is **1.34 s**, `make lint` is **0.08 s**. |
| 4 | **Standing 3,099 partition violations + `/tmp` baseline dependency + golden `NSAMPLES=256` default trap** | **5–15 min** (on promotion windows) | `check_promotion_partition.py:74` omits `mac_p1wc2r`/`mac_p1wc3r` (promoted 2026-12-12, `2b38de7`), so full partition run exits `rc=1` with **3,099 pre-existing violations** (`promotion_partition.json` = 1.65 MB, **93,356-line git diff** in `64f230c`). Every promotion manually diffs violations against baseline. Both `partition` and `collisions` hardcode `BASELINE = "/tmp/opencode/g95/isa-baseline.json"` (breaks after reboot). `gen_prog_golden.py:123` defaults to `NSAMPLES=256` while committed goldens (`seg0005.csv`: 66 lines) are **64 samples** — directly caused a wasted full golden regen in P6-MACP8 (`64f230c`). |
| 5 | **Uncached 64K `Construct.__init__` sweep on every generator/selftest run** | **1–3 min** (across edit/selftest cycles) | `gen_probe_macph.py:271` sweeps all 65,536 N-word values via `disasm.disassemble_insn()` on every call to `MG.templates()`. Fresh timings: `gen_probe_macp8.py --selftest` **11.33 s**, `gen_probe_macp7.py --selftest` **11.33 s**, 5 variants in `macph` **~29 s** — zero memoization on `(isa_sha, variant, words)`. |
| 6 | **Manual multi-step solver <-> agenda <-> bench <-> trace loop** | **5–10 min** (turns) | Manual 5-command relay: `gen_probe --k1points > traces/k1_points_*.csv` -> `cargo build --release --target x86_64-unknown-linux-gnu` -> `dsp-profile-solver --probe-dests` -> `gen_probe` -> `run_agenda_bench.py` -> manual CSV append to `traces/joint_iterN.csv` -> re-sweep (`exhaustive` 3.33M profiles = **11.47 s** single-threaded; `standard` 586,872 profiles = **1.96 s**). Plus `solver_probes_to_agenda.py` does not check journal/word-duplication: `matrix`/`matrix2`/`matrix3` emitted **14/15 already-benched probes (93% overlap)**. |
| 7 | **Two divergent bench drivers + 150 ms/probe unconditional `set_regs` sleep + `macph_c_results.json` clobber** | **2–5 min** (bench + debug) | `probe_g9_5.py:56-62` sleeps `8 × 15 ms + 30 ms = 150 ms` on every `set_regs()`, called unconditionally per probe by `run_agenda_bench.py:148` (**73 s** of pure sleep in a 488-probe window). `run_agenda_bench.py` hardcodes `id.startswith("macph/")` (L120), defaults `--out` to `macph_c_results.json` (silently clobbering it in macp6, macp7, macp8), and drops `store_map` on resume. `probe_campaign.py` logs wrong `seed` for custom-reg probes (L278) and failed to dedup intra-agenda IDs (**28 duplicate `done` IDs** in `probe_journal.jsonl`). |
| 8 | **Silent Python bugs with zero Python linting / cross-tool schema validation** | **Hours (amortized across windows)** | `make lint` checks only Rust `mod_decl_lint.py` (0.08 s); **0 static checks** on 22,869 lines of `tools/*.py`. Directly allowed: `gen_probe_macph.py:379` `regs[i][0] != regs[i][0]` (false `dmap` empty law), `gen_probe_macp2.py:103` `#raw.` missing bit-shift (4+ wasted iterations on `c0y`), `kernel_stats.py:86` `--quarantine` cache collision, and `raw_encode` drift in `fit_c0y_law.py`/`probe_campaign.py`. |
| 9 | **Post-window two-repo commit discipline & workspace clutter** | **2–5 min** | Promotions touch both `mc-1r1` and `roland-plugout-reveng`; P6-MACP8 left both trees dirty (`64f230c` note). `mc-1r1/` root mixes 10 historical docs/logs (`fix-one-opcode.json` 966 KB untracked, `PLAN.md`, `TASKS.md`, `solver-temp.md`), and `tools/` mixes 24 legacy `probe3/4/5_*` / `lift32_*` scripts with live tools, increasing agent discovery turns (`fix-one-opcode-retro.md` waste #4, #6). |

### Measured Benchmark Summary (2026-12-13, Read-Only)

| Command / Gate | Measured Wall Time | Notes / Bottleneck |
|---|---:|---|
| `make lint` | **0.08 s** | Rust `mod_decl_lint.py` only |
| `make test` (all 8 Rust suites, warm) | **3.81 s** | `xtask` (19) 0.53 s; `shared` (114) 0.00 s; `dsp-model` unit (12) 0.72 s; `golden` (3) 0.01 s; `program` (1,575) 0.23 s |
| `pytest roland-plugout-reveng/asm/tests` | **1.34 s** | 95 passed, 4 skipped |
| `tools/run_agenda_bench.py --dry` (`p6_macphc_probes.json`) | **0.05 s** | 45 planned, all 45 `SKIP (done)` (summary doesn't separate skipped vs runnable) |
| `tools/journal_to_vectors.py` / `tools/joint_bridge.py` | **0.06 s / 0.05 s** | Fast; negligible |
| `tools/fit_c0y_law.py --selftest` | **0.04 s** | Fast synthetic-world smoke |
| `tools/check_promotion_partition.py --selftest` | **0.08 s** | Fast 0x3b0 fixture regression |
| `dsp-profile-solver traces/joint_iter8.csv` (standard, 586,872 profiles) | **1.96 s** | Single-threaded (`USER=1.96 s`), 8 matches |
| `dsp-profile-solver --exhaustive traces/joint_iter8.csv` (3,330,360 profiles) | **11.47 s** | Single-threaded (`USER=11.35 s`), 8 matches (playbook still quotes 1.5 s / 1.1M) |
| `dsp-profile-solver ... --probe-dests traces/k1_points_iter8.csv` | **3.83 s** | Re-runs full sweep every invocation (no profile-class checkpoint) |
| `tools/gen_probe_macp7.py --selftest` / `macp8.py --selftest` | **11.33 s / 11.33 s** | Uncached 64K `Construct.__init__` disasm sweep |
| `tools/softop_report.py` (warm / cold, `--quarantine off`) | **0.29 s / 18.48 s** | Cold bound by 1,567 × `program_insns()` |
| `tools/kernel_stats.py` (warm / cold, `--quarantine off`) | **0.054 s / 18.37 s** | Warm has `--quarantine` cache-key collision bug! |
| `tools/scan_bank_feeds.py` (14 cores) | **18.05 s** | No cache; bound by `program_insns()` |
| `tools/check_promotion_collisions.py` (13 cores) | **19.17 s** | Bound by `program_insns()` + 1,567 × `isa.Table.load()` |
| `tools/check_promotion_partition.py` (full, 13 cores) | **26.39 s** | `rc=1` (3,099 standing violations); 3,134 × `isa.Table.load()` + 1,567 × `program_insns()` |
| `tools/roundtrip_census.py` (full, **single-threaded**) | **256.12 s** | 4 min 16 s! Measured parallel + cached prototype: **7.25 s (35.3× speedup)** |
| `gen_prog_golden.program_insns()` (uncached 1,567 est. vs cached) | **182.3 s vs 0.0345 s** | **5,276× speedup** verified bit-identical on segs 1, 42, 1458 |

---

## §2. Acceleration Proposals

Risk rating legend (per §E):
- **`none`**: Purely mechanical speedup/hygiene; identical outputs, identical gates, zero change to evidence semantics.
- **`low`**: Changes workflow wiring/formatting; preserves pre-registration, append-only logs, and full protocol if implemented with the stated guardrail.
- **`reduced`**: Actively *improves* evidence discipline by eliminating current silent failure modes.

### P1. Fix & Cache `program_insns()` + Parallelize & Cache the Promotion Protocol
- **What:**
  1. In `tools/gen_prog_golden.py`, memoize `sdram1.bin` load + 32-bit halfword swap (`array.array("H")` slice swap: 10.3 ms once vs 116.3 ms/seg) and index `programs.json` by `seg_id`. Also change default `NSAMPLES` from `256` to `64` (matching committed `dsp-model/golden/seg*.csv`) or require an explicit `--samples` flag with a guard checking committed row count.
  2. Parallelize `tools/roundtrip_census.py` with `multiprocessing.Pool` (`initializer` loading `table` and `table_off` once per worker) and stamp `isa_sha` into `roundtrip_census.json`. Measured result: **256.12 s -> 7.25 s (35.3×)**.
  3. Move `isa.Table.load()` out of `check_segment()` / `collect_words()` / `compare_listings._WORKER` inner loops into per-worker `initializer`s.
  4. Replace hardcoded `BASELINE = "/tmp/opencode/g95/isa-baseline.json"` in `check_promotion_partition.py` and `check_promotion_collisions.py` with a repo-committed baseline snapshot (or `git -C ../roland-plugout-reveng show <baseline-sha>:asm/isa.json` materialized into a deterministic cache path).
  5. Audit and either add `mac_p1wc2r` / `mac_p1wc3r` (already promoted with `2b38de7` evidence) to `SANCTIONED_MNEMONICS` *after* human D1 sign-off, or add `--known-baseline-violations <file>` so `check_promotion_partition.py` returns `rc=0` iff *new* violations == 0 instead of normalizing `rc=1`! Also add `--compact` (or summarize `moved` by `(cls, len, s0, s1)`) so `promotion_partition.json` stops generating 93,356-line git diffs.
  6. Wrap the full promotion gate in one read-only orchestrator (`tools/promote_gate.py`) that runs `asm/tests`, `make test`, `make lint`, `roundtrip_census`, `partition --selftest` + full, `collisions`, and golden zero-diff concurrently/sequentially and emits a single machine-readable `promotion_gate_report.json` (zero weakening of any step).
- **Impact:** **High** — Promotion + cohort refresh wall time drops from **~362 s (~6.0 min) to ~25–30 s**; eliminates the 256-sample golden footgun and the `/tmp` reboot footgun.
- **Effort:** **Small** (~120 LOC across 5 existing files + ~80 LOC orchestrator).
- **Risk to Evidence Discipline:** **`none`** (every check executes identically over all 1,561/1,567 segments; fixing `rc=1` normalization and `NSAMPLES=64` actually hardens discipline).
- **Status quo justified?** No.

### P2. Extract Shared Probe Framework (`tools/probe_lib/`) — Separate Framework from Healthy Divergence
- **What:** Audit of the 7 `gen_probe_mac*.py` scripts (6,150 LOC) shows an organic import ladder (`macp8 -> macp7 -> macph -> macp2 -> macnull`) where earlier campaign scripts became fragile implicit libraries while duplicating primitives.
  - **Extract into `tools/probe_lib/`** (single source of truth):
    1. `numfmt.py`: ONE canonical `raw_encode` / `raw_decode` delegating directly to `isa.Table.raw_encode` / `probe_g9_5.raw_value` (deleting all 4 hand-rolled copies in `macnull`, `macp2`, `fit_c0y_law`, `probe_campaign`), ONE `f32`, and a **fixed** `_imm_val(tok, width)` that honors bit-width MSB alignment (`<< (32 - width)`) — with unit tests in `make test` / `pytest`!
    2. `construct.py`: `Construct` (with **fixed `dmap` L379** + disk cache keyed by `(isa_sha, variant, base_words)` so the 64K sweep drops from **11.33 s -> <0.05 s**), `unit_regs`, `mac_struct`, `check_point`, `staged_ok`, `seq_prefix_search` (reusable class-`0x60` store-prefix builder + tuple/order adjudicator), and `D`-collision preload guard.
    3. `journal.py`: unified append-only journal reader/writer + agenda entry factory `make_entry(...)` + strict **duplicate-ID / schema validator** (rejects duplicate IDs inside an agenda or re-used IDs at generation time; unified first-vs-last policy; consistent `ts` and actual `regs` logging).
    4. `fit.py`: parameterized expression-tier fitter (atom pool, MITM/sum shapes, synthetic-world smoke harness, intersection gate evaluator, `seedD` alias check, ALL-ONES carve-out tagging) and solver `--probe-dests` CSV parser.
  - **Keep divergent per campaign (DO NOT over-abstract):** per-family stage grids (`j0..j4`, `k0..k3`, `q1`, `r1`), family-specific semantic priors, and pre-registration docstrings/specs. Healthy divergence lives in the *experiment design* (~150–250 LOC per window, like `gen_probe_macp8.py`), not in bit-splicing or journal parsing.
- **Impact:** **High** — Cuts new-campaign generator authoring from ~900–1,500 LOC to ~150–250 LOC (~15–20 min saved/window), eliminates 11.3 s × N selftest wait, and prevents recurrence of the `_imm_val` / `dmap` / `raw_encode` bug class.
- **Effort:** **Medium** (~1–2 sessions to extract cleanly + migrate `macp8` / iter-9 as first consumer; keep older `gen_probe_macnull..macp7` frozen as historical reproducible scripts).
- **Risk to Evidence Discipline:** **`reduced`** — Centralizing `raw_encode`, `_imm_val`, `dmap`, and tuple-adjudication under one unit-tested library eliminates silent drift across campaigns.
- **Status quo justified?** No (the import spaghetti already caused 3 distinct silent bugs).

### P3. Canonical Verdict JSON Schema -> Automated Doc Addenda Generator (`tools/render_window_docs.py`)
- **What:** Standardize `docs/kernels/p6_<tag>_verdict.json` to a strict versioned schema (`schema_ver: 1`: `window`, `date`, `brief`, `isa_sha_before`, `isa_sha_after`, `agenda_files`, `journal_range`, `rows_benched`, `crashes`, `pre_registered_gates[]` with `{id, acceptance, observed, passed, disposition}`, `laws_fitted[]`, `lattice_delta`, `promotions[]` with embedded `promotion_gate_report` summary, `corrections[]`, `next[]`).
  Build `tools/render_window_docs.py --verdict <json>` to **append** (never overwrite!) dated, structured Markdown blocks into:
  - `docs/KERNELS-SURVEY-1.md` (auto-numbered `## N.` section — eliminates skipped windows like macp6/macp7!)
  - `docs/kernels/NEXT-OP-<k>.md` (results addendum) + scaffold `NEXT-OP-<k+1>.md` (seeded from `verdict.next[]` + fresh cohort numbers!)
  - `docs/kernels/ISA-GAPS.md` (dated disposition addendum — **separately**, fix `tools/gap_register.py` so it writes auto-generated tables to `docs/kernels/ISA-GAPS-TABLES.md` or splits on a `<!-- APPEND-ONLY LOG BELOW -->` marker so it can NEVER wipe lines 162–502!)
  - Standard git commit message template (`stdout`).
- **Impact:** **High** — Saves **15–25 min/window** of repetitive prose drafting and eliminates multi-doc inconsistency (missing SURVEY-1 sections, stale verdict prose after corrections).
- **Effort:** **Small** (~200 LOC + JSON schema validator).
- **Risk to Evidence Discipline:** **`reduced`** — Single source of truth (`verdict.json` + machine gate outputs) means numbers cannot drift between verdict JSON, SURVEY-1, ISA-GAPS, and NEXT-OP; append-only markers protect historical corrections.
- **Status quo justified?** No for boilerplate summaries; **YES for free-form playbook lessons and post-window corrections** (those reflect human/agent judgment and should stay hand-authored dated addenda).

### P4. Cohort / Census Auto-Refresh Hooks + Freshness Enforcement (`isa_sha` Everywhere)
- **What:**
  1. Fix `tools/kernel_stats.py:86` immediately: include `d.get("quarantine") == a.quarantine` in the cache check (and separate cache files `kernel_stats_on.json` / `kernel_stats_off.json` or embed both views in one pass!).
  2. Stamp `isa_sha` (16-hex SHA-256 of `roland-plugout-reveng/asm/isa.json`) into ALL machine records: `roundtrip_census.json`, `promotion_partition.json`, `bank_feeds.json`, `isa_gaps.json`, `softop_cohort.json`, `kernel_stats.json`.
  3. Add a `make refresh-census` (or `tools/refresh_corpus.py`) target that refreshes `kernel_stats.json` (quarantine=off), `softop_cohort.json`, `bank_feeds.json`, and `isa_gaps.json` in one ~10 s parallel pass after every `isa.json` edit (and add a `--check-fresh` mode to `make test` / `promote_gate.py` that warns or fails if committed `kernel_stats.json`/`softop_cohort.json` have a stale `isa_sha`, like `kernel_stats.json` does right now!).
  4. In `softop_report.py`, print `inferred` and `measured` totals separately in the top summary line (currently conflated into `soft_ops: 66184`) and fix `soft_ops_quarantined` (which is always `0` under `--quarantine off` because quarantined variants fall to `raw_lines` — compute it from the `on` vs `off` delta!).
- **Impact:** **Medium** — Prevents stale-scoreboard drift (`kernel_stats.json` is stale today) and eliminates manual multi-tool refresh steps after promotions.
- **Effort:** **Trivial** (~60 LOC).
- **Risk to Evidence Discipline:** **`reduced`** — Directly enforces §E's "every corpus claim recomputed fresh" rule mechanically and fixes a live cache-poisoning bug.
- **Status quo justified?** No.

### P5. Unify Bench Drivers, Fix Journal Validators, and Speed Up Live Register Preloads
- **What:**
  1. **Unify `run_agenda_bench.py` as the sole live P6 driver** (retiring `probe_campaign.py` for new P6 campaigns):
     - Remove hardcoded `if not e["id"].startswith("macph/"): continue` (L120).
     - Require `--out` (or derive `<agenda_stem>_results.json`) instead of silently overwriting `docs/kernels/macph_c_results.json`.
     - Add `--limit N` validation-slice support (currently only in `probe_campaign.py`).
     - Pre-populate `store_map` from already-`done` journal rows on startup so resumed runs still evaluate `word_eq` / `npair` live predictions against previously benched `ref` rows!
     - Print `dry run: X to_run, Y skipped (done)` instead of ambiguous `dry run: 45 planned`.
     - Reject any agenda containing duplicate IDs BEFORE opening the serial port, and update in-memory `done.add(e["id"])` immediately on each write.
  2. **Add `tools/validate_journal.py`** (fast <0.1 s offline check, wired into `make test` or `make lint`): verifies JSONL parseability, schema completeness (`id`, `status`, `seed` length 8, `out` pairs), flags any *new* duplicate `done` IDs (grandfathering the 28 pre-existing macph rows via an explicit allowlist file so append-only history is never mutated!), and checks `agenda -> journal` ID hygiene.
  3. **Bench preload speedup (defer or gate behind firmware batching):** In `Mc101Probe.set_regs()` (`probe_g9_5.py:56-62`), `8 × 15 ms + 30 ms = 150 ms` of fixed sleeps run per probe. Host-side poke elision (skipping unchanged registers) is **NOT recommended without its own pre-registered determinism-probe gate first**: register-file / DPC4 persistence across probes is an empirically live hardware axis (e.g., the K=7 post-write `r7` special mode), so elision is an unmeasured axis dressed as a speedup. Prefer either keeping full 8-register pokes (status quo) or implementing a single `pokeregs` 8-word batch command in firmware (same 8 pokes on silicon, 1 serial round-trip).
- **Impact:** **Medium** — Eliminates 3 driver bugs and protects journal integrity; firmware `pokeregs` batching would additionally cut live bench wall time by ~30–50% without eliding any register write.
- **Effort:** **Small** (~100 LOC Python for driver unification/validation; ~30 LOC Rust if `pokeregs` is added later).
- **Risk to Evidence Discipline:** **`reduced`** for driver unification/validation; **`low`** (and **blocked pending a dedicated determinism gate**) if host-side poke elision were ever attempted; **`none`** for firmware `pokeregs` batching.
- **Status quo justified?** **YES** for unconditional 8-register pokes until a dedicated determinism gate or firmware `pokeregs` batch command lands; **NO** for the dual-driver bugs and missing journal validation.

### P6. Parallelize & Vector-Order `dsp-profile-solver` + Deduplicate Solver -> Agenda Pipeline
- **What:**
  1. In `dsp-model/src/numfmt/solver.rs` (`solve_mode`, L870):
     - Reorder `vectors` internally before Pass 1 so the highest-rejection vectors (wrap / tie / LSB / non-zero `c` rows — or a 1,000-profile pilot sample's top-failing vectors!) execute FIRST in `vectors.iter().all(...)`. Zero semantic change (`.all()` is commutative), cuts Pass 1 evaluations by ~5–10× even single-threaded.
     - Parallelize Pass 1 & Pass 2 across `std::thread::available_parallelism()` using `std::thread::scope` (zero external crate dependencies — `dsp-model` stays dependency-free!). Exhaustive 3.33M-profile sweep drops from **11.47 s -> ~0.5–1.0 s**.
     - Add `--save-survivors <file>` / `--load-survivors <file>` (or accept `--probe-dests` directly on a cached 8-profile class) so pinning new probe points doesn't re-sweep 586K–3.33M profiles every time.
  2. In `tools/solver_probes_to_agenda.py`: deduplicate candidate probes against `probe_journal.jsonl` by canonical `(words, regs)` tuple (not just ID string!) so solver iterations stop emitting already-benched matrix rows (14/15 wasted in `matrix`/`matrix2`/`matrix3`).
  3. Add `c2r` and `c0y` (and future measured MAC laws) via a declarative family-mapping table in `tools/joint_bridge.py` instead of hand-coding one function per family.
- **Impact:** **Medium** — Exhaustive lattice sweep drops **11.47 s -> <1 s**; eliminates redundant solver-matrix agenda rows.
- **Effort:** **Small** (~90 LOC Rust + ~40 LOC Python).
- **Risk to Evidence Discipline:** **`none`** — Exact same profile set, exact same Q63.64 arithmetic, identical bit-exact matching.
- **Status quo justified?** No.

### P7. Campaign-Runner Chaining with Explicit Pre-Registration Barrier (`tools/run_window.py`)
- **What:** Chain the mechanical offline/online stages into a two-phase CLI rather than 6–10 manual commands per window:
  - **Phase 1 (`prepare`, zero bench):** `refresh-cohort-check` -> `solver --probe-dests` -> `generator --build` -> `generator --selftest` (disasm round-trip + co-unit invariance + synthetic-world fit + duplicate-ID check) -> **HARD STOP: emits `agenda.json` + pre-registration summary hash (`sha256`) committed/inspected BEFORE bench**.
  - **Phase 2 (`execute`, post-preflight):** `recover.py` preflight -> validation slice (`--limit 20`, abort on crash/unexpected failure) -> full `run_agenda_bench.py` -> `validate_journal.py` -> `fit` + `joint_bridge.py` + `dsp-profile-solver` -> emit canonical `verdict.json` -> `render_window_docs.py`.
- **Impact:** **Medium–High** — Compresses the 8–10 command manual relay into 2 deterministic commands, guarantees preflight + validation slice + journal validation + lattice re-sweep never get skipped.
- **Effort:** **Medium** (~200 LOC, builds on P2/P3/P5).
- **Risk to Evidence Discipline:** **`low`** — *Guardrail:* **NEVER** chain Phase 1 (`prepare`) straight into Phase 2 (`execute`) without an explicit pre-registration checkpoint (committed or hash-pinned agenda + predictions BEFORE the first live probe), and **NEVER** auto-promote `isa.json` inside the runner — promotion must remain an explicit human/agent act after inspecting the verdict + running `promote_gate.py`.
- **Status quo justified?** Manual separation between *design/pre-registration*, *bench*, and *promotion* IS justified; manual command-chaining *inside* each phase is pure friction.

### P8. Add Fast Python Static Lint + Tool Self-Tests to `make lint` / `make test`
- **What:** Extend `make lint` (~0.1 s) to run `ruff check tools/` (or stdlib AST check if zero external deps preferred: self-comparisons like `x != x`, unused imports, undefined names) AND extend `make test` to run fast (<1 s) unit tests for `probe_lib` (`raw_encode` cross-lock against `isa.Table.raw_encode` across all copies, `_imm_val` 16/24/32-bit `#raw.` shift tests, `dmap` non-empty regression on `mac_p1p2wp2c3r`, `kernel_stats` `--quarantine` cache-isolation test, `validate_journal.py`).
- **Impact:** **High** (preventative) — Would have caught **all 4 live silent bugs** discovered in this review before a single bench probe was wasted.
- **Effort:** **Trivial** (~100 LOC tests + 2 Makefile lines, <0.5 s runtime).
- **Risk to Evidence Discipline:** **`reduced`**.
- **Status quo justified?** No.

### P9. Tool & Root-Doc Classification / Retirement Map (**Mark & Archive — Do NOT Delete**)
Do **not** delete historical evidence tools (they reproduce committed `probe3/4/5` verdicts and G9.3/G9.5 baselines). Instead, add a concise `tools/README.md` (and a 1-page `tools/REVENG-API.md` cheat-sheet as recommended in `fix-one-opcode-retro.md` takeaway #4) and/or move historical scripts to `tools/archive/` (or mark with a `# STATUS: HISTORICAL (frozen)` header) so agents immediately see the active surface.

#### `mc-1r1/tools/` Classification (70 scripts, 22,869 LOC)

| Category | Count | Lines | Scripts | Action |
|---|---:|---:|---|---|
| **Active Loop (Step 1–8)** | 15 | 4,768 | `kernel_stats.py`, `softop_report.py`, `scan_bank_feeds.py`, `run_agenda_bench.py`, `probe_g9_5.py`, `silicon_recovery.py`, `recover.py`, `journal_to_vectors.py`, `joint_bridge.py`, `solver_probes_to_agenda.py`, `fit_c0y_law.py`, `gen_probe_macp8.py`, `gen_crosslock_vectors.py`, `mod_decl_lint.py`, `build_dsp.py` | **KEEP LIVE** (refactor shared core into `tools/probe_lib/`) |
| **Active Promotion Protocol** | 8 | 1,452 | `roundtrip_census.py`, `check_promotion_partition.py`, `check_promotion_collisions.py`, `compare_listings.py`, `gen_golden.py`, `gen_prog_golden.py`, `gap_register.py`, `tail_taxonomy.py` | **KEEP LIVE** (optimize per P1; fix `gap_register.py` clobber) |
| **Historical P6 Campaign Generators** | 6 | 5,863 | `gen_probe_macnull.py`, `gen_probe_macp2.py`, `gen_probe_macph.py`, `gen_probe_macph5.py`, `gen_probe_macph6.py`, `gen_probe_macp7.py` | **MARK HISTORICAL** once shared code moves to `probe_lib/` (currently still imported by `macp8` / `solver_probes_to_agenda` / `joint_bridge`!) |
| **Legacy `probe_campaign.py` Monolith** | 1 | 5,189 | `probe_campaign.py` (contains v1–v5 runners/selftests + `seeds()`) | **EXTRACT `seeds()`**, mark v1–v5 monolith **HISTORICAL** |
| **Legacy `probe3_*` / `probe4_*` / `probe5_*` Fit Suites** | 15 | 2,953 | `probe3_cure_windows.py`, `probe3_fit_{1,9,10,base}.py`, `probe3_fit10_verdicts.py`, `probe4_{cure_windows,family_verdicts,fit_base,shadow_fit}.py`, `probe5_{cure_windows,fit_base,lawfit,tail_replay,v53_lawfit}.py`, `bench3_cure.py` (16 incl. `bench3_cure`) | **MARK HISTORICAL** (reproduce `probe3/4/5` journals & `BENCH.md` FIT 3–5; zero live P6 callers) |
| **Legacy `lift32_*` / G9.1–G9.3 / G9.5 Grammar Campaign Tools** | 25 | 2,644 | `lift32_{contract_test,gtr_amp,preflight,resched}.py`, `lift_verify.py`, `e_cell_census.py` (1,000L), `extract_dsp_progs.py`, `fit_{class,raw}_layouts.py`, `fit_nopcont_law.py`, `gen_{b_twins,isa_promotion,mac_half,prog_kernel,replay_mode_fixture,unit_nops}.py`, `harvest_{imm_encodings,mac_variants}.py`, `infer_dsp_templates.py`, `port_segments.py`, `quarantine_apply.py`, `reindex_kernels.py`, `tnop_context.py`, `wavea_rederive.py` | **MARK HISTORICAL** (except `gen_unit_nops.py` needed for `DECONTAMINATION.md` D2 and `harvest_*` reusable for future families) |

#### Root `mc-1r1/` Docs & Files Classification (Mark — Do NOT Delete)

| File | Date / Size | Status | Recommendation |
|---|---:|---|---|
| `README.md` | Dec 7 / 2 KB | **Current** (workspace intro) | Keep; add 5-line pointer to `docs/OPCODE-TO-EVIDENCE-PLAYBOOK.md` and `docs/kernels/NEXT-OP-*.md` |
| `fix-one-opcode-retro.md` | Dec 12 / 14 KB | **Historical (reference)** | Keep (cited by Playbook); mark header `HISTORICAL RETRO` |
| `fix-one-opcode.json` | Dec 12 / 966 KB | **Untracked raw transcript** | Add to `.gitignore` or archive outside repo root (currently shows as `?? fix-one-opcode.json` in `git status`) |
| `solver-temp.md` | Dec 12 / 9.7 KB | **Historical (superseded)** | Already landed in `dsp-model/src/bin/dsp-profile-solver.rs` (commit `9f6d6cf`). Mark `SUPERSEDED` at top or move to `docs/archive/` |
| `PLAN.md`, `TASKS.md`, `TASKS-GAP.md` | Dec 7–11 / 105 KB | **Historical (G1–G9.5 phase)** | Pre-Playbook firmware/gap roadmaps (Dec 4–11). Mark `HISTORICAL (firmware bring-up & G9.5; active DSP loop = docs/OPCODE-TO-EVIDENCE-PLAYBOOK.md)` |
| `DISPLAY.md`, `POSTCARD.md`, `USB_STORAGE_HW.md` | Dec 7 / 89 KB | **Historical / Hardware Ref** | Active hardware refs for Core 0/1 bring-up, unrelated to DSP loop; mark or move under `docs/hw/` when convenient |

---

## §3. Metrics the Program Does NOT Track (Recomputed Fresh)

Every metric below is cheap (<0.2 s) to compute from existing artifacts (`probe_journal.jsonl`, `softop_cohort.json`, `kernel_stats.json`, `p6_*_verdict.json`, `git log`) and would immediately sharpen prioritization.

### 1. Rung-Separated Frontier & Cost-Per-Op-Retired
Currently `softop_cohort.json` sums `inferred + measured` into one static `66,184` count — so promoting `mac_p1p2c0y` (3,674 ops `inferred -> measured`) moved `soft_ops` by **0**! Track the **three distinct rungs** separately:

| Metric (Playbook Loop Iter 0–8, Fresh 2026-12-13) | Measured Value | Steering Signal |
|---|---:|---|
| Remaining **`inferred`** ops (quarantine-off, word-level) | **6,414 ops** across **15 families** (top 5 = 6,244 ops, 97.3%) | Almost finished! Top 5 inferred families (`c2r` 3,618, `wc1` 851, `c3r` 773, `wp2c0y` 552, `c1` 450) are 97% of the entire remaining inferred rung. |
| Remaining **`measured`** ops (quarantine-off, word-level) | **59,770 ops** across **47 families** (top 6 = 27,295 ops, 45.7%) | Largest mass, gated on datapath lattice closure (`cond` 7,126, `setflags` 5,737, `ph_clamp` 4,027, `sum8` 3,876, `c0y` 3,674, `c2` 3,548). |
| Remaining **`raw`** lines (quarantine-off) | **4,982 lines** (35,771 word units; 2,389 lines = quarantined claims) | Completely untracked by the Playbook loop since 2026-12-12. |
| **Probes per promoted variant** (iter 0–8) | **942 probes/variant** (2,826 P6 probes / 3 promoted variants) | High variance: `macnull+macp2` = **492 probes/variant** (984 / 2); `macph..macp8` = **1,842 probes / 1 variant** (`c0y`) + lattice narrowing (1.1M -> 8). |
| **Probes per `inferred -> measured` op retired** | **0.41 probes/op** (2,826 / 6,925 ops) | `wc2r+wc3r`: **0.30 probes/op** (984 / 3,251); `c0y`: **0.50 probes/op** (1,842 / 3,674, incl. lattice+cond probes). |
| **Probes per `measured -> exact` op retired** | **∞ (0 ops promoted yet)** | Confirms the `measured -> exact` pipeline has not yet closed its first promotion (queued in `NEXT-OP-6` §2). |

### 2. Pre-Registered Gate First-Pass Rate & Correction Rate
Track across all Playbook windows (`P6-MACNULL` through `P6-MACP8`, 8 windows):
- **ISA-promotion gate first-pass rate:** **2 / 8 windows (25%)** landed a promotion on the first pass (`P6-MACP2` family-split 2/11 variants, `P6-MACP8` `c0y` — and `c0y`'s law description now requires a post-review correction, §5 M1; `P6-MACNULL` discovered the law after all 6 pre-registered shapes died 0/12).
- **Post-window correction / retraction rate:** **3 / 8 windows (37.5%)** required formal retractions or post-window corrections (Phase C mirror artifact retraction `81d4830`, P6-MACP6 bank-mismatch gate adjudication + instrument downgrade `2bd57b9` + c0y opacity refit `a300f75`, plus the two new findings in §5 M1/M2).
- *Why track this:* A rising correction rate is an early warning that generator/fit machinery lacks unit tests or that offline decoding is under-verified before benching.

### 3. Lattice Axis-Cut Yield per Benched Probe
| Milestone | Vectors | Surviving Profiles (space) | Marginal Probes Added | Yield (bits pruned / probe) |
|---|---:|---:|---:|---:|
| Base `wp2c3r` (iter 3, free from journal) | 54 | 706,440 / 1,110,120 | 0 (reused) | 0.65 bits total (free) |
| Phase C solver probes (iter 4) | 60 | 501,312 / 1,110,120 | +7 solver probes | **0.07 bits/probe** (`omy` 7 -> 5) |
| Joint bridge `wp2c3r + mac_dualr` (iter 5, free) | 313 | 77,286 / 1,110,120 | 0 (reused) | **2.70 bits free** (`zero_policy` locked) |
| Iter 7 `k1` cond/wrap probes | 328 | 18,018 -> **0** (std) | +14 dest (+56 cc) | **Model refutation** (discovered `WrapMagnitudeMod512` + `adder_bypass`) |
| Iter 8 `k1` wrap/tie probes | 354 | 24 -> **8** (std 586,872) | +26 dest (+104 cc) | **0.06 bits/dest-probe** (`rounded_mode` 6 -> 2, `omy` -> 4) |

*Steering takeaway:* **Free multi-opcode joint bridging of existing journal rows produced 2.70 bits of pruning at zero bench cost**, far exceeding single-opcode sweeps. Adding `mac_p1p2c2r` (46 existing rows) and `mac_p1p2c0y` (existing rows) to `joint_bridge.py` before running new benches should be tracked and prioritized.

### 4. Agenda Hygiene, Overlap Waste, & Bench Reliability Rate
- **Agenda overlap (already-done IDs re-emitted):** **272 / 3,074** entries across the 13 `p6_*_probes.json` files (**8.8%**), concentrated in `matrix`/`matrix2`/`matrix3` (**14/15 = 93.3%** redundant against earlier agendas — only `acc_per_product_quant_f40` in `matrix2` was net-new and benched in P6-MACP6; all 15/15 are now in `probe_journal.jsonl`), `macph5` (**188/684 = 27.5%**), and `macp8` (**70/186 = 37.6%**).
- **Intra-agenda duplicate IDs:** **40** across `macph` (4), `macphb` (24), `macph5` (12) -> produced **28 duplicate `done` rows** in `probe_journal.jsonl`, **11 with differing readbacks**.
- **Hardware crash / poison rate:** `probe_journal.jsonl` has **0 crashes across 4,051 rows (0.00%)** (versus legacy `probe3`: 30 `decay` / 8,705 = 0.34%; `probe4`: 3 cure events / 8,012 = 0.04%; `probe5`: 144 blocked + 1 decay / 2,000). This quantitatively validates the 2026-12-13 bench addendum (unrationed probes).

### 5. Doc-to-Code Ratio & Artifact Staleness
- **Markdown churn per window:** median **233 lines/window** (range 118–415) across 3–5 files — ~30% as many lines as Python generator code, repeated across commit messages.
- **Artifact staleness count:** Currently **1 of 2** SHA-tracked JSONs is stale (`kernel_stats.json` at `4de978dc` vs HEAD `6be17691`), and **4 of 6** core JSON records (`roundtrip_census.json`, `promotion_partition.json`, `bank_feeds.json`, `isa_gaps.json`) have **no `isa_sha` field at all**.

---

## §4. KEEP List (Load-Bearing Discipline — Do NOT Weaken)

Everything below looks like overhead on paper, and every single item has already paid for itself with hard empirical catches:

1. **Pre-registration BEFORE bench (predictions + gates + fork rules in docstring/agenda).** Load-bearing: it turned "all 6 candidate laws 0/12" in `P6-MACNULL` into the two-product discovery instead of post-hoc curve-fitting, forced honest `RECORDED` dispositions when `macp2`/`macph`/`macph5`/`macp7` gates failed, and gave the post-window audit the exact acceptance text needed to catch the `P6-MACP6` bank-mismatch error.
2. **Append-only journal (`probe_journal.jsonl`) & dated append-only corrections (`ISA-GAPS.md`, `NEXT-OP-*.md`, `DECONTAMINATION.md`).** Load-bearing: the `P6-MACP6` downgrade, `c0y` opacity challenge, and `mirror artifact` retraction were auditable *only* because earlier claims and raw readbacks were preserved intact. Never rewrite or delete journal rows; fix future drift with validators and dated addenda.
3. **Full promotion protocol (round-trip census 1,561 byte-identical, partition selftest + full check, collisions, reveng asm suite, `make test`, golden zero-diff quarantine-off).** Load-bearing: caught the `0x3b0` class-level lift bug (133 refuted lines), the `ldb5ds` golden contamination (487 CSVs moved), and the `0x4a8` multiset overlay (228 ambiguous lines). **Accelerate it 12–35× (P1), never skip or weaken a single check.**
4. **Cross-lock codec test (`tools/gen_crosslock_vectors.py` <-> `dsp-model/tests/data/word_vectors.txt`, 78 vectors in `make test`).** Load-bearing: guarantees the mirror-artifact failure mode (where a convention flip fabricated a false 1.1M-profile refutation in `SURVEY-1` §21–22) fails a 0.01 s unit test instead of wasting a session. *Extend* it to cover Python tools' `raw_encode` (P2/P8), never drop it.
5. **Disasm round-trip + co-unit invariance asserts at generation time + synthetic-world fit smoke tests (`--selftest`).** Load-bearing: eliminates the 15-turn layout bug-saga (`fix-one-opcode-retro.md` waste #1) and caught co-unit contamination before bench. Speed up via `Construct` caching (P2), keep the asserts mandatory.
6. **Mandatory preflight canary (`tools/recover.py` / `0a02 ff70`), validation slice first, and determinism repeat controls on every `ld`-carrying construction.** Load-bearing: eliminated the poisoned-boot 200-row dead run (`retro` waste #2) and caught the `macp6` `q1/m9` store-back flip and `macph5` `c2r/p2/hi` contamination.
7. **ALL-ONES carve-outs (recorded, never gated) & family-split promotion.** Load-bearing: surfaced the `K=7` (`0x7f00`) post-write `r7` special mode without blocking `mac_p1wc2r`/`wc3r` promotion or patching magic modes into the family law.
8. **Quarantine on/off split (`isa.Table.load(quarantine="off")` for ground-truth consumers).** Load-bearing: prevents transcription-only model-consistency claims (72 variants) from leaking into goldens, gap registers, or soft-op targeting.
9. **Commit-per-window across BOTH touched repos (`mc-1r1` and `roland-plugout-reveng`) + post-compaction state reconciliation (`git log`/`git status`/journal tail).** Load-bearing: prevents the `016812f` duplicate-commit failure (`retro` waste #3) and dirty-tree `isa.json` divergence (`64f230c`).

---

## §5. Meta-Commentary: Fundamental Misunderstandings in Our Approach?

Reviewing the full artifact chain from first principles surfaced **five structural blind spots** — two of them concrete, verifiable errors currently baked into the record and the `NEXT-OP-6.md` plan.

### M1. CRITICAL: The `mac_p1p2c0y` `-2^-8` "Offset Atom" and Sequence-Store Attribution Are Artifacts of a 16-Bit Shift Bug in `_imm_val`

This is the single most important finding of this review. Look at the constructed `mac_p1p2c0y` instruction (`fit_c0y_law.py:14`, `p6_macp7_probes.json` `j0/ref`):
```
words: 1408 0c66 6fe4 a010 0011 0012 0000 0014
text:  mac_p1p2c0y r0, r1, #0@6:24, -r2, r0, #raw.a010@0:16 | ld r6, [0012]@2
```
1. **What `#raw.a010@0:16` actually is:** A 16-bit immediate sits in the **upper 16 bits** of the 32-bit RAW number-format word (`0xA010_0000`: sign=1, scale `s=1`, mantissa `0x0010_0000`). Evaluated via `probe_g9_5.raw_value`:
   $$\text{raw\_value}(\texttt{0xA0100000}) = -2^{20} \cdot 2^{4(1)-32} = -2^{-8} = -0.00390625\text{ (exact!)}$$
2. **The bug:** `tools/gen_probe_macp2.py:101-103` (`_imm_val`) decoded `raw.a010` as `raw_value(0x0000a010) = +9.540468454360962e-06` (missing `<< (32 - width)`!), and `tools/fit_c0y_law.py:101` repeated the exact same shift error (`C0RAW = 0xA010 * 2.0**-32`). *(The same bug also affects 24-bit `#raw.40a600` on `mac_p1p2c2` and `#raw.400011` on `mac_p1p2wc2`.)*
3. **Direct proof across ALL 337 `mac_p1p2c0y` journal rows (zero new probes — including `a1` `W`-sweeps!):** Decoding `(Y, W)` directly from each instruction's slot-array bytes at `disasm`'s `@(offset:width)` selector and evaluating `pred = r1*Y - r2 + W` against EVERY `mac_p1p2c0y` row in `probe_journal.jsonl` yields **336 / 337 exact matches**:
   - `a0`: 12/12, `b1`: 12/12, `b2`: 24/24, `a2`: 40/40, `b4`: 8/8, `c1`: 108/108, `c3`: 8/8, `j0/j2/j3/j4`: 34/34, `k/q/x`: 56/56, `j1`: 10/11 (sole miss = non-reproducing `j1/p7` glitch row).
   - **Critically, `a1` (`W`-sweep): 24 / 24 exact** across **6 distinct `W` values** (positive and negative, 16-bit and 32-bit, 6 byte offsets):
     - `a1/n1` (`0xa011`, `#0.06641@1:16`): `delta = +0.06640625` (`0x11000000`)
     - `a1/n16` (`0xa010`, `#raw.a010@0:16`): `delta = -0.00390625` (`0x81000000`)
     - `a1/n2` (`0xa012`, `#0.00026@2:16`): `delta = +0.0002593994141` (`0x00110000`)
     - `a1/n32` (`0xa030`, `#raw.a0300011@0:32`): `delta = -0.01171881333` (`0x83000110`)
     - `a1/n4` (`0xa014`, `#0.000275@4:16`): `delta = +0.0002746582031` (`0x00120000`)
     - `a1/n8` (`0xa018`, `#0.00031@8:16`): `delta = +0.0003051757812` (`0x00140000`)
   - Therefore **`W` is ALREADY device-swept and confirmed live** (not hardwired at `-2^-8`, and not merely inferred). What is device-proven across 336/337 rows is **`rD = rX*Y + Z + W`** (`Z = -r2`, `W` = slot-array immediate at its decoded `@off:width`, `C` unused per `op2=0`).
4. **What really happened in P6-MACP7 and P6-MACP8 (process failure anatomy):**
   - **The sequence-store channel (`st r3, [0012]@2`) NEVER fed `c0y`'s dest.** In `probe_journal.jsonl`, `j3/b` (**NO prefix store at all**, `r6 = +2.0`, benched *inside iteration 7's own window*) and `j3/a` (`st r3,[0012]@2`, `r3 = 1.0`, `r6 = +1.0`) and `j1/p10` (`r3 = 100.0`, `r6 = +100.0`) all produce the **bit-identical dest `0xC7010000` (`-7.00390625`)**.
   - P6-MACP7 declared **"CHANNEL + PLANE CONFIRMED (2 unique dest words over 11 planes)"** not only because a single non-reproducing glitch row (`j1/p7` -> `+8.0`, which failed to reproduce across 11/11 rows in P6-MACP8) satisfied the weak proxy `len(set(dests)) == 2`, **but also by narrating around its own benched control `j3/b`** (explaining away `j3/b == j3/a` with "staged store beats harness store-back"). Weak proxy acceptance criteria (`len(set(dests)) > 1` without checking `j3/a != j3/b`) let a single glitch override an explicit control — a playbook lesson addendum is owed here alongside M2's rule.
   - P6-MACP8 then added literal `2^-8` to `fit_c0y_law.py`, fitted `dest = -(r2 + 2^-8) + r1*Y` with **zero plane dependence**, and promoted `mac_p1p2c0y` with a **misstated law in `isa.json`** (`rD = -(W + 2^-8) + X*Y (RAW domain, W = the fed writeback cell)` — conflating `Z = -r2` with `W`, turning `W = #raw.a010` into a phantom silicon constant, and crediting the sequence-store channel).
   - **Action needed before executing `NEXT-OP-6.md`:**
     - Issue a dated correction in `ISA-GAPS.md` and `isa.json` (`mac_p1p2c0y` evidence tag): **`rD = rX*Y + Z + W`** (`336/337` journal rows across `a0/a1/a2/b1/b2/b4/c1/c3/j0-j4/k/q/x`, incl. `24/24` `a1` `W`-sweep rows over 6 distinct `W` values; sole non-fit = non-reproducing `j1/p7`; no bank-cell plane). The `measured` status itself **stands on stronger evidence than before**!
     - **Revise `NEXT-OP-6.md` §4 before running it:** its motivating clause ("the channel took c0y from opaque to PROMOTED") is dead. Sequence-prefix staging IS a verified bank-cell writer (`r6` echo 11/11) and remains a valid tool *only* for families whose law demonstrably consumes a fed cell — **gated first by an offline re-fit of `c3r`/`c1`/`wp2c0y` with the fixed `_imm_val` / slot-array immediate decoder!**

### M2. Silent Bug -> False ISA Law (`gen_probe_macph.py:379` `dmap` Typo)
In `tools/gen_probe_macph.py:379`:
```python
ch = [(i, regs0[i][0] ^ regs[i][0])
      for i in range(len(regs)) if regs[i][0] != regs[i][0]]
```
Comparing `regs[i][0]` to itself forced `self.dmap = {}` unconditionally. Both `ISA-GAPS.md` (L200) and `KERNELS-SURVEY-1.md` (L1060) then recorded an **invented hardware explanation** (*"every single-bit flip moves ≥2 register slots, breaks structure, or moves co text ⇒ b7 D==X alias probe unavailable"*). Re-running with `regs0[i][0] != regs[i][0]` on 5 variants yields:
- `mac_p1p2wp2c3r`, `mac_p1p2c0y`, `mac_p1p2c2`, `mac_p1p2wp2c3`: **`dmap = {0: (1, 12), 1: (1, 13), 2: (1, 14), 3: (1, 15)}`** (complete 4-bit D field in word 1!).
- `mac_p1p2c2r`: `{}` (genuinely empty due to co-unit `st r0` coupling).

**Implication:** Not only is the `D==X` alias probe available on those variants, **repointing `D` off the operand registers can break the `seedD` alias**, making inertness/accumulate refutation *non-vacuous*! More deeply, this exposes an epistemic failure mode: **never narrate a causal explanation for an empty search result ("every flip moves ≥2 slots") unless the tool actually logged the rejection reasons per candidate!**

### M3. Brute-Force Expression Search vs. ISA-First Hypothesis Testing
Why did M1 happen? Because the fit machinery (`gen_probe_macph.py`, `fit_c0y_law.py`) treats each variant as a black box and brute-forces 1–4 term sums over an ad-hoc float pool (`{r0..r7, Y, C, 1, 2^-8, 1+2^-8, ...}`), instead of **first** decoding the variant's own `isa.json` `fields`/`shows` using the authoritative `isa.py`/`codec.py` immediate decoders and testing the documented expression as Hypothesis #0. Adding magic constants like `2^-8` to a combinatoric pool guarantees *some* shape will fit (484 shapes survived in `p6_macp8_c0ylaw.json`!) while obscuring *where* the term physically comes from in the instruction words. **Rule of thumb:** decode every operand bitfield through `isa.py`/`codec.py` (never regex-scrape disasm text with a separate `_imm_val`), and test the ISA-documented equation first.

### M4. Two Different Goals Conflated Under One Loop & Scoreboard
Look at the trajectory across iterations 0–8:
- **Goal A (Kernel Reimplementation / Functional ISA Coverage):** Retire the remaining **6,414 `inferred` ops** (only 15 families; top 5 = 97%) and **4,982 `raw` lines** / **72 quarantined claims** so vendor DSP kernels compile and run cleanly in Rust. Note that **Playbook Step 3** (`dsp-model/kernels/semantics/kNNNN_*.rs`) has **only 2 files** (`k579_eq.rs`, `k1458_fx.rs`) and was **not executed once** in iterations 1–8.
- **Goal B (Bit-Exact Silicon Micro-Architecture / Datapath Lattice):** Close the 29-bit rounding/tie/alignment/wrap equivalence class (`1.1M -> 8 -> 1` profiles) to move the **59,770 `measured` ops** to `exact`. Iterations 3–8 spent **~1,500+ probes** largely on a **40-op variant (`mac_p1p2wp2c3r`)** and `cond` boundary ties/wraps.

Both goals are valuable — closing the shared MAC datapath lattice *does* pay dividends across all 59,770 measured ops (and prevents silent DSP audio drift). **The misunderstanding is treating them as one linear "soft-op retirement" scoreboard** (`66,184` undifferentiated ops). Specifically:
- `measured -> exact` requires **hardware-global datapath closure** (1–2 targeted lattice windows), after which *many* measured families (`cond`, `setflags`, `ph_*`, `sum8`, `mac_*`) can be certified rapidly in batches.
- `inferred -> measured` requires **expression-law & operand-decoding closure** (15 families left, only 6,414 ops!) — and with M1's `_imm_val` fix + `dmap` fix, several remaining `inferred` MAC variants may close offline or in 1 small window.
- `raw` + `quarantined` (D2–D7 in `DECONTAMINATION.md`) have sat untouched since 2026-12-12 while the loop orbited `p1p2`. Explicitly budgeting sessions across **(1) Lattice Closure**, **(2) Inferred-Rung Mop-Up (6.4k ops)**, and **(3) Decontamination / Raw Tail** — with separate scoreboard lines for each — will prevent further tunnel vision.

### M5. Self-Governance & "Normalizing Deviance" in Gates
Two subtle process-integrity erosions have crept in despite the strong evidence culture:
1. **Normalized nonzero exit code:** `check_promotion_partition.py` currently exits **`rc=1` with 3,099 violations** on every run (`mac_p1wc2r`/`wc3r` not in `SANCTIONED_MNEMONICS`), forcing agents to visually diff "no NEW violations". Simultaneously, `DECONTAMINATION.md` **D1** (human adversarial review of the agent-authored `unit-form`/`model-form` clauses) remains **OPEN**. A red gate that people routinely ignore loses its protective value — close D1 and restore a strict `rc=0` baseline.
2. **Prose-heavy hand-crafted verdicts replace machine-checked assertions:** `p6_macp8_verdict.json` is largely free-form English sentences inside JSON keys rather than structured gate booleans computed by a `--report` tool (`gen_probe_macp8.py` has **0 lines of `report()` code**!). When verdicts are hand-typed instead of tool-computed, subtle discrepancies (`p6_macp6` bank-mismatch acceptance, `p6_macp8` `W` vs `Z` label) slip right past the gate. Returning to **machine-computed verdicts** (P3) closes that gap while cutting window time.

# `mc-1r1/tools/` Index (Active vs. Historical)

> **Rule:** Never delete historical scripts (they reproduce committed `probe3/4/5` and G9.3/G9.5 verdicts). New work should import from `tools/probe_lib/` and use the active loop tools below.

## Active Playbook Loop (Steps 1–8)
- `probe_lib/` — Shared framework: `numfmt.py` (cross-locked `raw_encode`, bit-width-aware `decode_raw_imm`, `extract_slot_imms`), `journal.py` (`seeds()`, `load_journal`, `check_unique_ids`, `make_entry`), `construct.py` (disk-cached 64K `Vc` sweep).
- `kernel_stats.py` — Per-segment instruction-floor & word-level decode tallies (cached by `isa_sha` + `stats_ver` + `quarantine`).
- `softop_report.py` — Per-segment soft-op extraction & cohort report (separates `inferred` / `fitted` / `measured`).
- `progress_report.py` — 4-layer progress dashboard (`make progress`: decode/emit surface, rung-separated semantics + lattice bits, semantic Rust, compiled DSP kernels).
- `scan_bank_feeds.py` — Offline corpus scan of co-unit bank loads vs stores.
- `run_agenda_bench.py` — Unified live agenda bench driver (idempotent ID-skip, `--limit` validation slice, pre-populated `store_map`, duplicate-ID guard).
- `run_window.py` — Two-phase window runner (`prepare` with SHA-256 pre-registration barrier -> `execute`).
- `probe_g9_5.py` — Live `Mc101Probe` serial rig substrate + `raw_value` decoder.
- `dsp_silicon_harness.py` — **Multi-DSP on-silicon segment harness** (`ver` / `selftest` / `flash` / `run` / `compare`): loads any full program (up to 32,768 halfwords / 64 KiB) onto **any** DSP core `chan 0..6` (DSP0..DSP5 + DSP6/DSPM) and A/B-compares two programs bit-for-bit on real silicon. Programs are compiler-agnostic: `stock:<id>`, `.asm.json`, `.s`/`.asm`, `.bin`, `.hex`. This is the tool for hardware verification of a DSP segment on any unit — see `docs/EDSL-PORTING-PLAYBOOK.md` Rung 2.
- `recover.py` / `silicon_recovery.py` — One-command stuck-silicon recovery registry (`0a02 ff70` poison cure -> reboot -> Wave-Bus detect).
- `journal_to_vectors.py` / `joint_bridge.py` — Journal -> `dsp-profile-solver` trace CSV bridges.
- `solver_probes_to_agenda.py` — Solver probe CSV -> bench agenda (deduplicates `(words, regs)` against `probe_journal.jsonl`).
- `validate_journal.py` — Append-only journal integrity & duplicate-ID validator.
- `render_window_docs.py` — Canonical verdict JSON -> append-only `SURVEY-1` / `ISA-GAPS` / `NEXT-OP` addenda + commit template.
- `gen_crosslock_vectors.py` — Python `isa.py` <-> Rust `DspWord` gauge-law cross-lock generator.
- `py_tool_lint.py` / `test_probe_lib.py` / `mod_decl_lint.py` — Fast static lint & tool regression tests (`make lint` / `make test`).
- `build_dsp.py` — Compile `mc-1r1/dsp/*.rs` DSP kernels via `s1cc`.
- `segment_scan.py` — On-demand pre-implementation readiness scan for any stock DSP segment (metadata, opcode readiness vs `isa.json` + `isa_bridge.toml`, Bank 0..7 footprint, `h4..h7`/indexed/control ops, `raw` & `inferred`-class bundle locations).
- `segment_stats.py` — Generate untracked per-segment stock vs semantic eDSL stats Markdown under `target/dsp-stats/seg<id>_<name>.md` (halfwords, bundles/cycles, op breakdown, loads/stores, poked relocations, raw/NOPs).
- `build_dsp_artifacts.py` — Incremental 3-stage DSP artifact builder (`make dsp-artifacts`): `target/dsp-artifacts/programs.json` (master list) → `target/dsp-artifacts/disasm/seg<id>.s` (all stock listings) → `mc-1r1/dsp-build/` (`.asm.json`) + `target/dsp-stats/seg<id>_<name>.md`.
- `pack_dsp_system.py` — Pack/split multi-entry DSP PRG RAM images using the vendor `[0x001F, 0x0001]` barrier (`--dispatch-header` emits the 4-hw `core1` `jmp` trampoline + `f7 r7, r0` section halts; `--split-stock` disassembles & splits any stock segment on `0x001F`; optional `--bin-out` emits `StackWriteDspProg` u32 LE bytes).

## Active Promotion Protocol & Corpus Refresh
- `promote_gate.py` — Full promotion-protocol orchestrator (zero weakening; runs all gates in ~25–30 s).
- `refresh_corpus.py` — Refresh/check freshness (`isa_sha`) of `kernel_stats.json`, `softop_cohort.json`, `bank_feeds.json`, `isa_gaps.json`.
- `roundtrip_census.py` — Parallel 1,561-segment decode -> re-encode byte-identity census (~7 s).
- `check_promotion_partition.py` — Per-(class, len) decoding-partition preservation proof (`--selftest` + full).
- `check_promotion_collisions.py` — Promoted-class multiset collision scan.
- `compare_listings.py` — Cross-table listing-manifest byte-identity gate.
- `gen_golden.py` / `gen_prog_golden.py` — Reference-core golden generators (`program_insns` cached; default `NSAMPLES=64`).
- `gap_register.py` — Regenerates `isa_gaps.json` and `ISA-GAPS.md` tables (preserves append-only dated log).
- `tail_taxonomy.py` — Raw-tail cause taxonomy.

## Historical / Campaign-Specific (Frozen — Do Not Delete)
- **P6 campaign generators (iter 0–8):** `gen_probe_macnull.py`, `gen_probe_macp2.py`, `gen_probe_macph.py`, `gen_probe_macph5.py`, `gen_probe_macph6.py`, `gen_probe_macp7.py`, `gen_probe_macp8.py`, `fit_c0y_law.py`.
- **Legacy campaign monolith:** `probe_campaign.py` (v1–v5 runners/selftests; use `run_agenda_bench.py` + `probe_lib.journal.seeds()` for new work).
- **Legacy `probe3/4/5` fit suites:** `probe3_*.py`, `probe4_*.py`, `probe5_*.py`, `bench3_cure.py`.
- **Legacy `lift32` / G9.1–G9.5 grammar tools:** `lift32_*.py`, `lift_verify.py`, `e_cell_census.py`, `extract_dsp_progs.py`, `fit_{class,raw}_layouts.py`, `fit_nopcont_law.py`, `gen_{b_twins,isa_promotion,mac_half,prog_kernel,replay_mode_fixture,unit_nops}.py`, `harvest_{imm_encodings,mac_variants}.py`, `infer_dsp_templates.py`, `port_segments.py`, `quarantine_apply.py`, `reindex_kernels.py`, `tnop_context.py`, `wavea_rederive.py`.

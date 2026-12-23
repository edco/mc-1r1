# MC-101 eDSL Porting Log

Dedicated append-only record of per-segment eDSL port work, one section per
segment (newest on top). This is the process log for the Worker/Manager
workflow in [`EDSL-PORTING-PLAYBOOK.md`](EDSL-PORTING-PLAYBOOK.md) — it is
**not** the owner's roadmap (`BACKLOG.md`, edited only by the owner).

Rules for every entry:
- Use the template in Playbook §2 Rung 4; fill every field (`N/A` + reason if
  a field does not apply).
- **Record the certifying command verbatim**, including every `--seed-*` /
  value flag, so a control run can be replayed exactly (an unseeded `compare`
  of a Bank-6-compute segment is all-zero → `VACUOUS`, not a regression).
- **Pin the artifact digest.** CP-SAT is nondeterministic: the same kernel
  re-emits different code every `cargo test`. The digest identifies *which*
  image the silicon cert was run on. A digest moving on a later `cargo test`
  is **expected** and is **not** a regression signal — regressions are judged
  on silicon, not on artifact bytes.

Digest helper (u16 little-endian over the JSON `words` array):
```bash
python3 -c "import json,hashlib,sys;w=json.load(open(sys.argv[1]))['words'];print(hashlib.sha256(bytearray(sum([[x&0xFF,x>>8] for x in w],[]))).hexdigest())" <path.asm.json>
```

---

## seg 1/2/42/845/1458 (all): slot-layout refactor — named layout tables + baseline extraction (2026-12-23)

- **Scope:** convention change, ZERO semantic change. All five segment files in `mc-1r1/dsp/` now carry named layout tables (k845-shape `Cells`/`StereoCells` consts; `k42_layout.rs` sibling for the 181-address seg-42 table incl. the new `FoldCells` modulo-fold descriptor `base + i % len` + `k.slot_folded`), zero `k.slot(0x… + i)` arithmetic in any emitter body, oracle (`*_baseline`) builders extracted to `mc-1r1/dsp/baselines/` (interleaved k42 emitters split: 25 runs, 1,119 lines), PoC kernels moved to `mc-1r1/dsp/legacy/`, and the retired `bmc_edsl/examples/` copies replaced by direct `include!("../../../../mc-1r1/dsp/…")` in 9+ test files. `dsp-build` TARGETS' 17 k42 `*_baseline` entries repointed to the new `k42_dsp5_baselines` module.
- **Gate (byte identity, exports only):** `DSP_EXPORT_ONLY=1 cargo run -q --manifest-path mc-1r1/dsp-build/Cargo.toml -- --prg-base 0x0010` -> **46 exports, every `*.bundle.json`/`*.prog.json` byte-identical** to the pre-refactor snapshot taken from clean HEAD. (asm.json is CP-SAT output and not a valid gate.)
- **Differential gate:** full `bmc_edsl` suite green, incl. `sugar_diff_k42` **17/17**, `sugar_diff_k1` 3/3, `sugar_diff_k2` 3/3, `sugar_diff_k1458`, `sugar_diff_k1` bit-exact, `stereo_sugar` (+ new `fold_cells_descriptor_math` pin for the `FoldCells` extension), `stereo_colocate`, `stereo_shape_census`, `k845_shape_compare`.
- **Certified artifact UNTOUCHED:** sec0 `1,694` / est `1,720`, cert 6/6, digest `a904bffc…` — no re-cert required (builder IR provably unchanged at the export level).
- **SDK extension:** `bmc_edsl::stereo::FoldCells` (+ `KernelBuilder::slot_folded`) — placement-neutral fold addressing; pinned by unit test per the stereo.rs convention.

## seg 42 (`k42_dsp5`): FULL SINGLE-IMAGE BIT-EXACT on live DSP5 silicon (2026-12-22)

- **Scope:** Complete single-image multi-section semantic eDSL port of `stock:42` (`DSP5`, `15,683` hw / `1,608` bundles / `8,003` ops) in `mc-1r1/dsp/k42_dsp5.rs::build_k42_dsp5_program()` (`sec0 + f7 r7,r0 + 0x001F, 0x0001 + sec1`, linked via `dsp-build` -> `link_program.py`, **ZERO call neutralization**).
- **Compile (Rung 1):** `14,968` halfwords / `1,732` bundles (`7,959` ops, `−715` hw / `−4.6%` vs stock, `0` spills, `0` dst collisions, `0` dual-`absy`, fits cleanly under DSP5's live-measured `2,048`-cycle sample budget including all 4 live `sec1` subroutine calls).
- **Build command:**
  ```bash
  cargo run --manifest-path mc-1r1/dsp-build/Cargo.toml -- --prg-base 0x0010 k42_dsp5
  ```
- **Artifact digest (pinned `k42_dsp5.asm.json`):** `sha256(words)`=`369cc46a4c4180f3fdc60739599e6c049c3f11c9a91f6c344fdac82521f88304`
- **Live DSP5 silicon results (vs `stock:42` with `f7 r7,r0` halt inserted before `0x001F` and `0x3d33 -> 0x3d35`, ZERO call neutralization):**
  - **Full 19-stage Bank-5 double-buffer excitation (`0x0400`/`0x0464` seeded non-zero) + 479 Bank-6 ENV cells + `in_cells=[0x2119, 0x211b]` + all 4 live `sec1` calls:**
    - `samples=1`: **`0/115` diffs (`103/115` non-zero)**, `sec1` Bank-2 `[0, 19, 20, 117, 118, 129, 130*]` = `['0x0', '0x0', '0x0', '0x0', '0x0', '0x0', '0x2a000000']` (`match=True`)
    - `samples=2`: **`0/115` diffs (`103/115` non-zero)**, `sec1` Bank-2 `match=True`
    - `samples=4`: **`0/115` diffs (`103/115` non-zero)**, `sec1` Bank-2 `match=True`
  - **Clean cold-start Bank-6 + `in_cells` + live `sec1` (`samples=1, 2, 4`):** **`0/115` diffs**, `sec1` Bank-2 `match=True`.
  - **Focused slice `k42_taps_prog` (`b1399..b1426` + `sec1`, ZERO call neutralization):** **`0/23` diffs (`13/23` non-zero)** including `sec1` Bank-0 clears (`0x0320`, `0x0352`) and exact `Bank2[0..117]` cleared / `Bank2[118]` untouched.
- **Compiler & silicon fixes unlocked (`roland-plugout-reveng/`):**
  1. `cpsat_sched.py`: Bank-5 `1W/cycle` port cap (`_bank_port_cap`); filter phantom 3-pipe classes (`a_cnt+m_cnt>=3 || b_cnt>=3`, live-confirmed on `0x56c` `AAACCTT`) and 3-compute+1-`C` classes; forbid `hset`+`setflags` co-scheduling (`b3ce`/`a50c`); extend single-issue comparator rule (`<= 1/cycle`) to `absy`/`absx`/`absxy` (live-confirmed: `absy|absy` zeroes outputs on DSP5); exact `AddMaxEquality` for `need_cc`; OR-Tools 9.15 `presolve=False` fallback on `IndexError` with `NewFixedSizeIntervalVar` clobbers.
  2. `emit_asm.py`: exact 1-based hardware unit slot for `setflags` via `flag_src_by_dst`; field-name binding for `mac_p1p2c0y`/`mac_p1p2wp2c0y`.
  3. `isa_bridge.toml`: mark ambiguous `ldb5` (`mode=222`) / `ldb5h7` (`mode=223`) stores as `lift_only` and promote DSP5-verified `stb5h7_db` (`mode=219, R>=8`) to `both`.
  4. `link_program.py`: `--mode` (`auto|rolling|list|cpsat`), `--window-time`, and `flag_src_by_dst` forwarding.
- **Status:** `seg 42` **CERTIFIED BIT-EXACT END-TO-END**.
- **Runtime-budget certification & shipping schedule (2026-12-22, `k42-optimisation.md` flow):**
  DSP5's live-measured `2,048`-cycle/sample budget is enforced by `mc-1r1/tools/k42_build_guard.py`
  (multi-seed guarded link, accept est ≤ `2,008` = budget − 40) + `k42_cycle_probe.py`
  (est = sec0 bundles + dynamic sec1). `window_time` shipped at **0.85** (mode `rolling`,
  guard default; the earlier `0.85`-over-budget measurement, est `2,104..2,120`, predates the
  tail-jump clobber fix + `--cpsat-small-blocks` + the `sec1_clear_loop32` cascade).
  **Shipping artifact (2026-12-22b):** `15,034` hw, sec0 `1,671`, `dyn_sec1` `304`, est `1,981`
  (margin 67), `sha256(words)`=`d3b63773601683c32a116d774d7c7c1821faef2024869a42e237cb850b67c38e` —
  re-certified **`0/115`** (Tests A+B, samples 1/2/4, `b2_match=True`) via `mc-1r1/tools/k42_cert.py`.
  The rolling CP-SAT schedule is not bit-reproducible across relinks (time-limited search), so every
  accepted artifact is re-certified on silicon; the guard limit + cert are the ship gates.
- **Rejected optimization attempts (measured, logged in `k42-progress-log.md`):** fused
  `mac_p1p2` in the resonator tail (est `2,042..2,069` — sec0 is memory-op-bound, fusion costs a
 `- **fuse3 y-family 3-term fusion (2026-12-23, SILICON-VETOED):** the `mac_p1p2c0y`/`mac_p1p2wp2c0y` producer binding (register Y = RAM coefficient cells; dev resonator pair 583→487 bundles, sec0 1,605 guard-ACCEPTED) CERT-FAILED — `probe_mac_y_law.py` measures the y-family product ABSENT for register Y (plain adder) and C-inert for immediate Y; rules are `lift_only`, producer default-off (AUDIO_AND_DSP law 24).`
  full bundle); `StoreIndexed` pair groups (bare dual-`stb2_8c` bundles ALIAS to one word on
  silicon — see `AUDIO_AND_DSP.md` §6; only stock's CCTT slot-skip-conds form writes 2, gated
  behind `ExportConfig::pair_indexed_stores = false`); 2-round `sum8` fold-down (exposed the
  add-unit `add3` rounding-law mismatch — 3-input single-round nodes must use `sum8`, enforced by
  an `emit_asm.py` link guard).

---

## seg 1 (`k1_dsp0`): initial semantic eDSL port + DSP0 mix-tail verified (2026-12-21)

- **Scope:** Initial semantic eDSL port of `stock:1` (`DSP0`, `adrs=0`, `3,494` hw, `751` bundles) written solely in `mc-1r1/dsp/k1_dsp0.rs` (zero edits to `roland-plugout-reveng/`).
- **Live DSP0 silicon probes:**
  - `frexp(1.5)` (`0x8c0c`) → `0x26000000` (`0.375`)
  - `ph_clamp(1.5)` (`0x8ed8`) → `0x30000000` (`1.0`)
  - `expsplit(0.5)` (`0x9f18`) → `r1 = 0x30000000`, `r2 = 0x00000000`
- **Compile & live DSP0 silicon result:**
  - `k1_mix_tail` (`43` hw) vs `stock:1` tail (`743..748`, sans `cond 0, 15, 8`): **`0/3` mismatches (`3/3` non-zero)** — `26000000(0.375) 2a000000(0.625) 28000000(0.5)`.
  - `k1_exp_curve` (`129` hw, `0` dual-`expsplit`, `0` dual-`min|min`) **vs exact-width `stock:1` `555..582` on live DSP0:** **`0/10` mismatches (`10/10` non-zero, strict bit-exact)** across `(0,0,1.0)`, `(1,2,1.0)`, `(6,12,0.5)`, `(24,35.8,0.5)`, `(30,40,0.5)` (`30000000`, `30f38f92`, `31f59ac3`, `2b504f31`, `2ffffff6`, `3ffffff0`, `42d413c9`, `43f151af`).
  - `stock:1` shaper stage (`040..046`) live-verified on DSP0 (`r0=1.5, r1=0.75, B4[0]=1.5, B4[1]=0.75, mix_l=mix_r=0.375` using pre-shaper `B4[h4+0]`); `k1_dsp0.rs::run_shaper_stage` updated to match.
  - `k1_dsp0` (`426` hw, `0` dual-`expsplit`, `0` dual-`min|min`) compiles and schedules cleanly.
- **Sugar port (2026-12-23):** `build_k1_mix_tail` / `build_k1_exp_curve` /
  `build_k1_dsp0` rewritten on `bmc_edsl::stereo` (layout table
  `BUS_IN`/`BUS_ACC`/`PASS_IN`/`PASS_OUT`/`SHUTTLE_*`/`FILTER_FB`/`VOICE_BASE`/
  `CURVE_GAIN` + `StereoSig` pair trees; the shaper cross-mix is one
  `pre * g + pre.swap() * x_fb` tree). Hand-unrolled bodies kept verbatim as
  `*_baseline` builders. **Differential: `tests/sugar_diff_k1.rs` 3/3
  bit-exact** under the IR interpreter (all cells, banks 0..6).
- **Compiler / silicon fixes unlocked:**
  1. `cpsat_sched.py`: fixed `exec_cand` var name in Tier 1/3 `expsplit` constraint and added `<= 1` `min`/`max` per cycle (DSP0 `min|min` reads `rD` instead of `rX` when `rD != rX`, `AUDIO_AND_DSP.md` §9).
  2. `emit_asm.py`: fixed `mac_p1p2c*` swap to check `reg_fields[-2:] == ["Z", "W"]` instead of `list(shown)[-2:] == ["Z", "W"]` (previously swapped `Y` and `Z` when `W` was an immediate).
  3. `k1_dsp0.rs`: added DSP0 ROM `[e01f] = 0.25` scale on `e_frac^2` and fixed `run_shaper_stage` to cross-mix pre-shaper `B4[h4+0]`.
- **Status:** `seg 1` **CERTIFIED BIT-EXACT** — `k1_exp_curve` (`0/10` mismatches, `10/10` non-zero vs exact-width `stock:1` `555..582`), `k1_mix_tail` (`0/3` mismatches, `3/3` non-zero vs `stock:1` `743..748`), and `run_shaper_stage` aligned to live DSP0 `040..046`.

---

## seg 2 (`k2_dsp2`): initial semantic eDSL port + DSP2 mix-tail verified (2026-12-21)

- **Scope:** First semantic eDSL port of `stock:2` (`DSP2`, `adrs=0`, `883` hw, `190` bundles) at `mc-1r1/dsp/k2_dsp2.rs` / `roland-plugout-reveng/sdk/bmc_edsl/examples/k2_dsp2.rs` (`k2_mix_tail`: `47` hw; `k2_dsp2`: `314` hw).
- **Toolchain & ISA findings unlocked (commits `roland-plugout-reveng` + `mc-1r1`):**
  1. Exposed `set_hreg`, `load_indexed`, `store_indexed`, `store_indexed_if`, `load_reg_indirect`, `store_reg_indirect`, `read_f5`, and `add_h_mod512` on `edsl::KernelBuilder`.
  2. `emit_asm.py`: format `ldreg_bN`/`streg_bN` address register as bare integer `0..7`; format `f5`/`f6` `Y` operand as `-r1`/`-r7`.
  3. **Live-verified DSP2 hardware laws** (`AUDIO_AND_DSP.md` Law 7):
     - **Bank 4 (`MXM`, `8000..9FFF`)**: `<= 1` read AND `<= 1` write per cycle (`1R+1W` ok; `2R` or `2W` drops transfers). Enforced in `cpsat_sched.py::_bank_port_cap`.
     - **`f5 rD, -r1` (`0xaf59`)**: `rD <- h5`.
     - **`f6 rD, -r7` (`0xdf6f`)**: `rD <- rD + h7`.
     - **`h4..h7` stride**: `0x0004_0000` per word slot.
     - **`stb4idx_h4`/`ldb4idx_h4` and `stb1idx_h6`/`ldb1idx_h6`**: native on DSP2.
- **Live DSP2 silicon result (`0x85FE, 0x85FF, 0x85FC, 0x85FD` bus mix tail):**
  - `stock:2` tail (`180..187`, raw with `cond 0, 15, 8` in bundle 186): `REPRODUCIBLE` (`0/0` — suppressed/gated by `cond 0, 15, 8`, same class as `stock:1458` Law 8).
  - `stock:2` tail (`180..187`, without `cond 0, 15, 8`): `26000000(0.375) 24000000(0.25) 28000000(0.5) 28000000(0.5)`
  - `k2_dsp2` (`314` hw): `26000000(0.375) 24000000(0.25) 28000000(0.5) 28000000(0.5)` (**`0/4` mismatches, `4/4` non-zero**)
- **1:1 voice strip 0 port (`k2_voice_strip`, `218` hw, `stock:2` lines `013..039`) — BIT-EXACT ON DSP2:**
  - Ported in `mc-1r1/dsp/k2_dsp2.rs::build_k2_voice_strip`: 3-stage cascaded stereo biquad (`Bank-0[0..5]`, `Bank-1[3..8]`), `a44e..a78e` coeff stages, `0x2303`/`0x2304` feedback (`b6_4`/`b6_6`), `s2_a_pre`/`s2_b_pre` (`a_x1`/`b_x1`), `s2_a`/`s2_b` (`in_a`/`in_b`), `0x0301` indirect base (`f6` + `0.00055`), `shr1` mono sum, `0x8480..0x8483` 2×2 stereo send matrix, and `cmp`/`setflags` mute gate.
  - **22-cell live DSP2 A/B vs `stock:2` `013..039` (`Δs = 0`, zero offset allowances, `ld` for DPC2 coeffs since `ldf` reads hardware ENV):** **`0/22` mismatches (`22/22` non-zero)** — `2303`, `2304`, `0301`, `8000`, `8001`, `8480..8483`, `B0_0..B0_5`, `B1_2..B1_8` all bit-exact.
  - **Real compiler bug caught & fixed (`roland-plugout-reveng` `src/sched_export.rs`):** `LoadIndexed`/`StoreIndexed`/`LoadRegIndirect`/`StoreRegIndirect` exported `mem_bank = None`, blinding `cpsat_sched.py`'s per-bank port cap (caused 3 Bank-1 reads in one bundle, silently zeroing `ld r2, [2030]`). Fixed all 4 arms to emit `Some(*bank as u8)`.
- **Sugar port (2026-12-23):** `build_k2_mix_tail` / `build_k2_dsp2` /
  `build_k2_voice_strip` + `run_biquad_strip` rewritten on `bmc_edsl::stereo`
  (layout table `BUS_IN`/`BUS_ACC`/`PASS_OUT`/`SHUTTLE_*`/`FB_STATE`/
  `SEND_MATRIX`/`PAN_BASE` + named coefficient cells `C1_*`/`C2_*`/`C3_*`;
  channel-identical biquad sections become single `StereoSig` trees, e.g. the
  2×2 send matrix is `o * [s_l, fb_r] + o.swap() * [fb_l, s_r]`). Lanes stay
  explicit where STOCK itself runs asymmetric trees per lane (`stock:2`
  bundle 019: `mac_p1` on L vs `ymacd` on R). Hand-unrolled bodies kept as
  `*_baseline` builders. **Differential: `tests/sugar_diff_k2.rs` 3/3
  bit-exact** under the IR interpreter.
- **Status:** `seg 2` **CERTIFIED BIT-EXACT** — both voice strip 0 (`013..039`, `0/22` mismatches, `22/22` non-zero) and stereo bus mix tail (`180..187`, `0/4` mismatches, `4/4` non-zero) verified strictly bit-exact (`Δs = 0`) on live DSP2 silicon.

---

## seg 1458 (`k1458_fx`): BIT-EXACT on live DSP5 silicon (2026-12-21)

- **Scope:** Full standalone DSP5 `dspcapture` comparison of `stock:1458` (`1,316` hw / `148` cyc) vs semantic eDSL port `k1458_fx` (`1,238` hw / `136–137` cyc, `48` poked relocs) with `--remap-delay-to-bank0 --defuse-ring`.
- **Root causes resolved (commits `roland-plugout-reveng 8b43a2e`, `1315a25`, `df1d7c9`, `ec05a17`; `mc-1r1 d9425f1`, `fe43d6e`):**
  1. `ymacd` Law 14 corrected to single-destination `rD <- rY + rD * rX` (`rX`/`rY` untouched); `mac_p1w2` confirmed `W - X * Y`.
  2. Same-bundle pre-mul stores fixed in `k1458_fx.rs` (`0x0370`/`0x0375`… and `0x03BA`/`0x03B8`).
  3. `isa.json` stale layouts fixed to match ROM law and live DSP5 probes (`0x2D8`: `AAB → AABC`; `0x318`: `AB → ABCC`; `0x590`: `AABC → AABCC`).
  4. `emit_asm.py` pins `rX = r1` for `bic` with immediate `Y` to avoid the `rX >= r4` `f5`/`f7` encoding collision.
- **Certifying command (verbatim, per cell):**
  ```bash
  python3 mc-1r1/tools/dsp_silicon_harness.py compare \
    --dsp 5 --prog-a stock:1458 \
    --prog-b roland-plugout-reveng/sdk/bmc_edsl/target/e2e/k1458_fx.asm.json \
    --in-cells 2008,2009 --out-cells <cell> \
    --samples 12 --seed-bank6-auto --seed-poked-auto \
    --bank6-value 0.5 --poked-value 0.5 \
    --stimulus dc --remap-delay-to-bank0 --defuse-ring --show-trace
  ```
- **Live DSP5 results:**
  - `0x03B8`: **`BIT-EXACT MATCH`** (`12×1`, `0` mismatches, `10/10` non-zero)
  - `0x200A` (`out_a`): **`BIT-EXACT MATCH`** (`12×1`, `0` mismatches, `10/10` non-zero)
  - `0x200B` (`out_b`): bit-exact trajectory (`80000006, 80000013, 00000024, 00000259, 00000C79, 00002D41, 000080E1, 00013208, 000275DA`)
  - Upstream cells `0x0114`, `0x011A`, `0x036E`, `0x0370`, `0x03AC`, `0x03AD`, `0x0166` (`4066`), `0x0167` (`4067`), `0x03BA`, `0x03BC`, `0x03BE` all match bit-for-bit.
- **Health canary (`k845_comp` on DSP4):** `BIT-EXACT MATCH` (`16×2`, `0` mismatches, `0x2032:15/15`, `0x2033:15/15`).
- **Sugar port (2026-12-23):** `seg1458()` rewritten on `bmc_edsl::stereo`
  with a full auditable layout table (interleaved pair runs: taps
  `0x03ac..0x03b7`, predly `4014..4019`, diffuser `401a..4029`, tank
  `0x0370+10b`/`402a+10b`, mix rows `c25f+4b`, damping rows `c277+14b`;
  block pairs at stride 14/2/5: pre-filter `0352`/`0360`, `POST_EQ_*`;
  master scales `c2cb..c2d2`). Every channel-identical tree (input 2×2
  matrix, pre-filter sections, tank filter/allpass chains, output network)
  is now a single `StereoSig` tree; per-lane `poked32` coefficient pairs ride
  it. The hand-unrolled body is kept verbatim as `seg1458_baseline()`.
  **Differential: `tests/sugar_diff_k1458.rs` 1/1 bit-exact** under the IR
  interpreter. Export+schedule+emit green: **`1,246` hw** (was `1,238`; stock
  `1,316`).
- **Status:** `seg 1458` **CERTIFIED BIT-EXACT**. Queue (`stock:1`, `stock:2`, `stock:42`) unblocked.

---

## seg 845 — `k845_comp`  (native DSP 4)

- **Status:** CERTIFIED — bit-exact on live DSP4 **and** DSP6 silicon. This is
  the standing **control kernel** for regression re-checks.
- **Port:** `mc-1r1/dsp/k845_comp.rs`   **fixture:** `.../examples/k845_comp.rs`
- **Port fidelity (Rung 0):** faithful stereo compressor (gain + sidechain +
  `ph_clamp`), exact stock state addresses.
- **Compile (Rung 1):** halfwords=209 / cycles=31 (stock 288 / —); raw lines=0;
  peak live ≤ 8; poked relocs=18; cargo test: green.
- **Artifact digest (pinned):** `sha256(words)`=`4aa62ad6bd2f07b8…` (this run;
  nondeterministic — re-pin on each cert).
- **Certifying command (verbatim):**
  `python3 mc-1r1/tools/dsp_silicon_harness.py compare --dsp 4 --prog-a stock:845 --prog-b roland-plugout-reveng/sdk/bmc_edsl/target/e2e/k845_comp.asm.json --in-cells 2030,2031 --out-cells 2032,2033 --samples 16 --seed-bank6-auto`
- **Silicon result (Rung 2):** 0 mismatches, non-zero outlets `2032/2033` (with
  `--seed-bank6-auto`). **Do not run this control without `--seed-bank6-auto`**
  — k845's compute is products off Bank-6 ENV cells `c1f4..c1fa`; unseeded they
  read 0 → outlets 0 → `VACUOUS` (a mis-run, not a regression).
- **Observables:** audio out_cells `2032,2033`.
- **Bank-6 / poked seeding:** `--seed-bank6-auto` (ENV cells `c1f4..c1fa`);
  poked relocs seeded by harness.
- **Micro-probes (Rung 3):** N/A (certified; no toolchain edit required).
- **Toolchain edits:** N/A.
- **Regression re-check:** **PASS** (`d5ed5b6` control A/B, 2026-12-16). Replayed
  the recorded certifying command through the current harness (`22fdcc2` changes
  active) on DSP4: **0 mismatches over 16 samples × 2 cells**, non-zero outlets
  via `--show-trace` (`0x2032`: `81040000,0126BC0D,8146FB8A`; `0x2033`:
  `01040000,8126BC0D,0146FB8A`, non-zero 3/3 frames A==B). Artifact regenerated
  at 209 words, `sha256(words)`=`70033a9db33ef3e5…` (digest moved from
  `4aa62ad6…` = CP-SAT nondeterminism, not a regression; silicon reproduces).
  Harness + `--seed-bank6-auto` seeding (7 ENV cells `c1f4..c1fa`) exonerated.
- **Commit(s):** certified examples present; `roland-plugout-reveng@9014243`.
- **Blockers / next:** none.

## k42 stereo-sugar port (2026-12-23, in progress — dev loop only)

Sections ported to `bmc_edsl::stereo` (pair provenance on every tree;
hand-unrolled bodies kept verbatim as `*_baseline` oracle builders):

- `emit_allpass_band_bank` (band bank + band bank 2): block-pair runs at
  stride 16 (`0x2066/0x2076` in, `0x21c0/0x21d0/0x21e0/0x21f0` out),
  `StereoCells::pair` state/feed, coef modulo-fold `c_base + i%8`.
- `emit_resonator_bank` (both banks): ten split-bank state runs
  L `Bank0[b0+d+10i]` / R `Bank1[b1+d+2+12i]` -> new
  `StereoCells::split(l_base, r_base, len, l_stride, r_stride)`
  (legacy constructors keep `r_stride = elem_stride`; 15 legacy tests
  re-verified neutral). The two R-bank-only output cells (`Bank1[b1]`,
  `+1`) stay explicit slots.
- `emit_stage1` + `emit_stage1_tail`: adjacent pair runs + the 2x2
  cross-mix idiom `x*G + x.swap()*FB` (lane-symmetric cross-coupled
  coefficient pairs); the `2149/214d/2151` quartets are INTERLEAVED
  pair runs (`StereoCells::interleaved`).
- `emit_resonator_gain` (x2): pair-coefficient cross-mix
  `(x*G(c1,c4)).round() + x.swap()*FB(c3,c2)` (baseline rounds the
  first product; the oracle caught a missing `.round()`).
- `emit_synth_bank(_ext)`: stride-16 pair runs, modulo-fold coefs,
  `pair(0x2114/0x212f/0x2116)` accumulators.
- `emit_output_sum`, `emit_mix_loop`: stride-16 pair runs + pair-view
  accumulators (exact per-accumulator rounding preserved).
- `emit_output_tail`: 8-ch fold-down = four stride-16 pair runs into
  an INTERLEAVED pair run `0x2584..`; IOMD/tag sections stay slots.
- `emit_final_mix` + `emit_wet_dry_mix`: adjacent pair views through
  the accumulation chains; `2118/211a`, `2127/2129`, `2126/2128`,
  `2165/2167`, `2169/216b`, `2172/2174` are stride-2 pair views; the
  mono folds (`0x2171`, tap monos) keep the explicit cross-lane `mac`.
- Tap sections (`emit_tap_blend/tap_sum/tap_env_fb/tap_env_simple` +
  `emit_taps_0_1/2_3`): adjacent pair views, pair accumulator
  `212a/212b`, hreg/DMA sections unchanged.

NOT sugared (measured no pair structure): `emit_preamble` (hreg-indexed
Bank-5 DMA staging), `emit_meters` (per-channel copy/max to distinct
I/O cells), `emit_inline_delay_clear` (indexed stores).

**Differential: `tests/sugar_diff_k42.rs` 17/17 bit-exact** (32 samples,
all cells, banks 0..6). Four fidelity bugs were caught by the oracle
gate and fixed pre-ship (missing `.round()` on `r0/t2/st`; `r2` state
store mapped to the wrong slot run; `quarter` imm16-vs-imm24 +
interleaved quartet mapping + direct-store pair in stage1_tail;
resonator_gain first-product rounding).

Dev-loop census (export+cpsat+emit, default soft-pin weight 32):

| kernel | bundles | words | soft pins | kept |
| --- | --- | --- | --- | --- |
| band_bank (sugar) | 147 | 1,462 | 232 | 194 |
| band_bank2 (sugar) | 147 | 1,468 | 232 | 210 |
| band bank baselines | 147 | 1,443 | 0 | — |
| resonator_bank (sugar) | 292 | 2,438 | 320 | 291 |
| resonator_bank_ext (sugar) | 291 | 2,435 | 320 | 296 |
| resonator baselines | 291 | 2,435 | 0 | — |

Full cargo suite on this state: 59/59 (includes the full k42 program
e2e with all sugar sections inlined). The certified k42 artifact is
untouched (dev-profile exports; the sugar-inlined full program ships
only via guard ACCEPTED + `k42_cert.py` 6/6 + digest). Full-program
export + guard/cert ship pending.

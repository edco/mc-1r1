# MC-101 DSP Segments Summary

Plain-English reference for every vendor DSP segment ported to semantic eDSL in `mc-1r1/dsp/`. Segment files are source of truth and ship ONLY the semantic builders over named layout tables (`Cells`/`StereoCells`/`FoldCells` views, no base+index slot arithmetic); oracle bodies live in `mc-1r1/dsp/baselines/`, PoC kernels in `mc-1r1/dsp/legacy/` (2026-12-23 convention — see the Playbook Rung 0). The old `bmc_edsl/examples/` mirror copies are retired; tests include the `mc-1r1/dsp/` files directly. For per-run certification logs, raw traces, and artifact digests, see [`PORTING-LOG.md`](PORTING-LOG.md).

---

## Segment 845 — Stereo Compressor (`mc-1r1/dsp/k845_comp.rs`)

- **Status:** **BIT-EXACT** on live DSP4 and DSP6 silicon (`0` mismatches, `16×2`, `0x2032:15/15`, `0x2033:15/15`).
- **Native core:** DSP4 (FX lane)
- **Size:** `288` halfwords / `80` cycles (`39` active + `41` NOP) → **`209` halfwords / `31` cycles** (`−27.4%` size, `−20.5%` active cycles).
- **What it does:** A classic **stereo dynamics compressor** with linked peak/envelope detection. On each sample, it reads the stereo input pair, tracks the signal level using attack/release smoothing, computes a shared gain-reduction factor when the level crosses the threshold (shaped by ratio/knee coefficients), and applies that gain reduction plus makeup gain to both left and right outputs.
- **Inputs:** `DT1` `0x2030` (L), `0x2031` (R)
- **Outputs:** `DT1` `0x2032` (L), `0x2033` (R)
- **Parameters / control:** 7 Bank-6 (`ENV`) cells + `18` ARM-poked 32-bit immediates (attack, release, threshold, ratio, makeup gain, etc.).
- **Hardware features used:** Straight-line `A`/`M`/`B` ALU/MAC (`absy`/`ph_abs`, `divseed`/`newton`, `mul`/`mac`), Bank-1 (`DT1`) I/O, Bank-6 (`ENV`) coefficients. No jumps, no Bank-2 delay lines, no Bank-3 (`IOMD0`) or Bank-4 (`MXM`).

---

## Segment 1458 — Stereo Reverb (`mc-1r1/dsp/k1458_fx.rs`)

- **Status:** **BIT-EXACT** on live DSP5 silicon (`0x03B8` and `0x200A` `0` mismatches; `0x200B` and all internal stages `0x0114`, `0x011A`, `0x036E`, `0x0370`, `0x03AC`, `0x03AD`, `0x4066`, `0x4067`, `0x03BA`, `0x03BC`, `0x03BE` bit-exact).
- **Native core:** DSP5 (FX lane)
- **Size:** `1,316` halfwords / `148` cycles → **`1,244` halfwords / `136` cycles** (`−5.5%` size, `−8.1%` cycles) (2026-12-23 sugar port + soft stereo pins; `1,238` hand-unrolled).
- **Authoring (2026-12-23):** stereo-sugar port (`bmc_edsl::stereo` layout table + `StereoSig` pair trees incl. the seg1458 interleaved L,R,L,R idiom); hand-unrolled body kept as `seg1458_baseline()` oracle, proven bit-exact by `tests/sugar_diff_k1458.rs` under the IR interpreter. Stereo pair pins ride the export (`stereo_colocate`).
- **What it does:** A full **stereo algorithmic reverb** with:
  1. **Stereo input gain & 2×2 input matrix** (`0x0352`/`0x0360`) mixing dry L/R into the reverb send.
  2. **3-section input pre-filtering** (two biquad-style sections + a 5-tap section) shaping the signal before diffusion.
  3. **4-stage Schroeder allpass diffuser** (`0x401A..0x4029` → `0x036E`/`0x036F`) smearing transients into a dense wash.
  4. **6 parallel stereo reverb tank branches** (`0x0370..0x03B7`), each combining a feedback delay line, a 2-section tone/damping filter, and a tank allpass filter.
  5. **Stereo tank sum, wet gate, cross-coupled feedback network** (`0x03B8`/`0x03BA`/`0x03BC`/`0x03BE`), and **final output gain** into the wet stereo bus.
- **Inputs:** `DT1` `0x2008` (L), `0x2009` (R)
- **Outputs:** `DT1` `0x200A` (wet L), `0x200B` (wet R); dry passthrough preserved.
- **Parameters / control:** `117` Bank-6 (`ENV`) cells + `48` ARM-poked 32-bit immediates (filter/diffuser/tank coefficients and wet/cross-feed gates) + 3 fixed ROM literals (`-0.0964965818`, `-0.1176147459`, `0.585968018`).
- **Hardware features used:** Straight-line `A`/`M`/`B` ALU/MAC (`ymacd`, `mac_p1`, `mac_p1w`, `mac_p1w2`, `sum8`, `add3`, `bic`), Bank-0 (`DT0`) state ring, Bank-1 (`DT1`) I/O, Bank-2 (`0x4014..0x4069`) delay window (86 refs, driven natively via `DRAM_IO1` `mode=1` descriptors or remapped to Bank-0 `DT0` with `--remap-delay-to-bank0`), Bank-6 (`ENV`) coefficients. No jumps, no Bank-3 or Bank-4.

---

## Segment 42 — DSP5 16-Channel Stereo Filter/Tank & Peak Meter (`mc-1r1/dsp/k42_dsp5.rs`)

- **Status:** **CERTIFIED BIT-EXACT (full single-image multi-section `k42_dsp5`: `sec0 + f7 r7,r0 + 0x001F, 0x0001 + sec1`, ZERO call neutralization)** on live MC-101 DSP5 silicon (`/dev/ttyACM0`).
- **Native core:** DSP5 (`adrs=0`, `prg_base=0x0010` standalone with 2 `in_cells`)
- **Size:** `15,683` halfwords / `1,608` bundles (`8,003` ops) stock → **`14,968` halfwords / `1,732` bundles (`7,959` ops, `0` spills)** (`−715` hw / `−4.6%` size, `−44` ops / `−0.5%`, fits comfortably within DSP5's live-measured `2,048`-cycle sample budget including all 4 live `sec1` subroutine calls).
- **Shipping schedule (2026-12-24, CERTIFIED frontier, emission-parity pool):** guard ACCEPTED seed 101, ship knobs `wt 1.2 passes 4 overlap 28`: `14,928` hw / sec0 `1,694` / probe est `1,720` (margin `328`), `sha256(words)`=`1ebfaf289f4bcef46cd9dec0d27c277c10ca8173bfef7e4ec1d3555565e9e10e`, **cert `6/6` `0/115` Tests A+B × samples 1/2/4, Bank-2 clear match `True`** — full SDK suite 16/16 green on the state. The candidate pool now carries ALL promoted encoding families (T1 `ldf/stf` field-form + site law 27 + stream law 28 ff-cap; T2 shadow-spill f6 SAVE/POP switch ON; T3 coef-imm mac family + law-24 binding veto + law-29 C-imm gate; T4 `f7` marker) under the layout-stability law (`cpsat_sched.py`: promoted same-cost aliases penalized out of the shipped schedule; emission-parity picks evidence on artifacts `89c76c4c` ldf 1/stf 7/f7 1 and `38324a3e`, all Test A 0/115 bit-exact). Supersedes the `a904bffc…` frontier (identical sec0 `1,694`/est `1,720`; +4 hw words, inside rolling noise) and the `ae0985e7…`, `cae55829…`, `4f7b520e…` artifacts. Gap to `<1,598` = `-96`. Shape levers CLOSED by measurement: the 1-unit y-family 3-term fusion is silicon-vetoed (law 24, register Y = product-less adder); `mac_p1p2` 2-product alternative measured-REJECTED (est 2,042..2,069, memory-op-bound). Next measured lever: resonator ld/st spill reduction (464 ld / 256 st vs 19+10 semantic per channel).
- **Shipping schedule (2026-12-23, CERTIFIED frontier):** guard ACCEPTED seed 101 with the ship knobs `wt 1.2 passes 4 overlap 28`: `14,924` hw / sec0 `1,694` / `dyn_sec1` `20`, probe est `1,720` (margin `328`), `sha256(words)`=`a904bffc7af14c4cf0c422b5f2739c635f47178349c7be168f4e385e28add49b`, **cert `6/6` `0/115` Tests A+B × samples 1/2/4, Bank-2 clear match `True`** — baseline semantics + `emit_preamble` named parameter cells with `StereoCells` pair views (pair provenance pins: 2,120 soft deps; lowers identical; cert-checkpoint cells 0x2066/2075/2086/20a8/20aa/20ad documented silicon-attested). Supersedes the `1,693`/est `1,719` digest `ae0985e7…` frontier (inside ±100 rolling noise; the pair pins are provenance, not a unit win) and the earlier `1,796`/`1,822` digest `cae55829…` and mono `1,697` digest `4f7b520e…` artifacts. Gap to `<1,598` = `-96`. Shape levers CLOSED by measurement: the 1-unit y-family 3-term fusion (`mac_p1p2c0y`/`mac_p1p2wp2c0y`, dev pair 583→487) is **silicon-vetoed** — the y-family product exists only for IMMEDIATE Y; register Y executes a product-less adder (`probe_mac_y_law.py`, AUDIO_AND_DSP law 24; rules `lift_only`), and the 2-product `mac_p1p2` alternative was measured-REJECTED (est 2,042..2,069, memory-op-bound). Next measured lever: resonator ld/st spill reduction (464 ld / 256 st vs 19+10 semantic per channel).
- **Shipping schedule (2026-12-22b, budget-guarded):** `window_time = 0.85` (mode `rolling` + `--cpsat-small-blocks`; the earlier `0.85` over-budget reading, est `2,104..2,120`, predates the tail-jump clobber fix, the opt-in small-block CP-SAT, and the `sec1_clear_loop32` cascade). Shipping artifact `15,034` hw / sec0 `1,671` / `dyn_sec1` `304` bundles, probe est `1,981` (margin `67` under the guard's `2,048 − 40 = 2,008` limit), `sha256(words)`=`d3b63773601683c32a116d774d7c7c1821faef2024869a42e237cb850b67c38e`, **re-certified `0/115` Tests A+B × samples 1/2/4 with `sec1` Bank-2 clear match `True`**. Flow: `mc-1r1/tools/k42_build_guard.py` (multi-seed guarded link) + `k42_cycle_probe.py` (cycle model) + `k42_cert.py` (115-checkpoint A/B cert). The rolling CP-SAT schedule is not bit-reproducible across relinks (time-limited search): each accepted artifact is re-certified on silicon.
- **Authoring:** Original DRY semantic Rust in `mc-1r1/dsp/k42_dsp5.rs` (`build_k42_dsp5_program() -> Program`, shared `emit_*` stage helpers + pure-eDSL `define_sec1_delay_clear` 16/4/1-unrolled subroutine + preserved per-section standalone builders and `build_k42_taps_prog`), with zero mechanical lifting. **Stereo-sugar port (2026-12-23):** all pair-structured sections are `StereoSig` pair trees over explicit layout tables — band banks (block-pair runs stride 16 + modulo-fold coefs), resonator banks (ten split-bank state runs `Bank0[b0+d+10i]`/`Bank1[b1+d+2+12i]` via the new `StereoCells::split`), stage1/tail (2×2 cross-mix `x*G + x.swap()*FB`, interleaved quartets), resonator gain, synth banks, output sum/tail (interleaved fold-down), final mix, wet/dry mix, tap filters/envelopes. Hand-unrolled bodies kept verbatim as `*_baseline` oracle builders (2026-12-23: extracted to `mc-1r1/dsp/baselines/k42_dsp5_baselines.rs`, which `include!`s the segment); every cell named in `mc-1r1/dsp/k42_layout.rs` (`Cells`/`StereoCells`/`FoldCells` tables, no base+index slot arithmetic); bit-exact per `tests/sugar_diff_k42.rs` (**17/17**, 32 samples, all cells; 4 fidelity bugs caught pre-ship). Non-pair sections (preamble DMA, meters, delay clear) stay hand-written. Pair pins ride the export (232/kernel band banks, 320/kernel resonators, 83–91% kept). Dev-loop census (bundles/words sugar vs baseline): band banks 147/1,462–1,468 vs 147/1,443; resonators 291–292/2,435–2,438 vs 291/2,435. Certified artifact UNCHANGED; the sugar full program ships only via guard ACCEPTED + `k42_cert.py` 6/6 re-cert.
- **Full single-image live DSP5 A/B certification (`stock:42` with `f7 r7,r0` halt before `0x001F` vs `k42_dsp5`, ZERO call neutralization):**
  - **Full 19-stage pipeline excitation (Bank-5 double-buffer pages `0x0400`/`0x0464` + 479 Bank-6 ENV cells + `in_cells=[0x2119, 0x211b]` + all 4 live `sec1` calls):**
    - `samples=1`: **`0/115` diffs (`103/115` non-zero)**, `sec1` Bank-2 clear match = **`True`** (`0, 19, 20, 117, 118, 129 -> 0x0`, `130 -> 0x2a000000`)
    - `samples=2`: **`0/115` diffs (`103/115` non-zero)**, `sec1` Bank-2 clear match = **`True`**
    - `samples=4`: **`0/115` diffs (`103/115` non-zero)**, `sec1` Bank-2 clear match = **`True`**
    - Covers preamble Bank-5 de-interleave (`2066..211d`), `stage1`/`stage1_tail` (`212f..2178`), `band_bank` 1 & 2 (`212a..2230`), `resonator_bank` 1 & 2 (`20b0..20ef`, ch0 & ch15), `resonator_gain` 1 & 2 (`2400..243f`), `synth_bank` 1 & 2 (`2440..2480`), `output_sum` (`2520..2540`), `mix_loop` (`20f0..2111`), all 4 delay-ring tap envelopes & blend filters (`2002..201a`, `211e..2124`), `final_mix` (`215b..2162`, `2580..2582`), `wet_dry_mix` (`2163..2174`), all 18 `output_tail` channels (`2584..2595`), and all 20 Bank-5 peak meters (`a006..a019`) + `e043 -> a01a` forwarding.
  - **Cold-start Bank-6 + `in_cells` + live `sec1` (`samples = 1, 2, 4`):** **`0/115` diffs**, `sec1` Bank-2 clear match = **`True`**.
  - **Focused multi-section slice `k42_taps_prog` (`b1399..b1426` + `sec1`, ZERO call neutralization):** **`0/23` diffs (`13/23` non-zero)** including both `sec1` Bank-0 clears (`0x0320`, `0x0352`) and exact `Bank2[0..117]` clear / `Bank2[118]` untouched.
  - **All 18 standalone per-section builders (`k42_param_stage`..`k42_output_tail`):** also individually verified **`0` mismatches** on live DSP5 (including Bank-4 MXM feeds in `k42_stage1`, `k42_stage1_tail`, and `k42_output_tail`).
- **Compiler / toolchain & silicon fixes landed during `k42`:**
  - `cpsat_sched.py`: Bank-5 `1W/cycle` port cap (`_bank_port_cap`); filter phantom 3-pipe classes (`a_cnt + m_cnt >= 3 or b_cnt >= 3`, live-proven on `0x56c` `AAACCTT`) and 3-compute+1-`C` silicon-trap classes (`(a_cnt + b_cnt + m_cnt) >= 3 and c_cnt == 1`); forbid `hset` + `setflags` co-scheduling (`b3ce`/`a50c` drop `hset`); extend single-issue comparator constraint (`<= 1/cycle`) from `min`/`max` to `absy`/`absx`/`absxy` (live-proven: `absy|absy` zeroes outputs on DSP5); exact `AddMaxEquality` for `need_cc`; OR-Tools 9.15 `presolve=False` fallback on `IndexError` with `NewFixedSizeIntervalVar` clobbers; `<= 1` `hset`/cycle; prefix-only class caps; `rmw_pairs`/`fixed_regs` enforcement in `_apply_boundary_renames`.
  - `emit_asm.py`: compute exact 1-based hardware unit slot for `setflags` via `flag_src_by_dst` (replacing hardcoded `setflags 1, 1`); field-name binding for `mac_p1p2c0y`/`mac_p1p2wp2c0y`; `ymsubd`; `pow2`/`pow2_lo` + `hset` 16→24-bit bump; **link-time guard: never emit the add-unit `add3`** (DSP5 rounds 3-input add-unit adds differently from the single-round model — 3-input single-round IR nodes must use `sum8`; proven by Tier-2a cert diffs at `0x2590`).
  - `isa_bridge.toml`: mark ambiguous `ldb5` (`mode=222`) and `ldb5h7` (`mode=223`) stores as `lift_only` and promote unambiguous DSP5-verified `stb5h7_db` (`mode=219, R>=8`) to `both`.
  - `link_program.py`: `--mode` (`auto|rolling|list|cpsat`), `--window-time`, and `flag_src_by_dst` forwarding.
  - `sched_export.rs` & `dsp_silicon_harness.py`: MAC legalization + strict opt-out, `--post-halt` capture, and multi-section `0x001F` preservation.
- **Hardware features used:** `h4..h7` indexed transfers (`ldb1idx_h4/h5/h6`, `stb1idx_h4/h5/h6`, `stb2_8c` post-inc, `ldb5h7`, `stb5h7_db`, `stidx_h7`), `f5`/`f6`/`f7` (`f7 r7, r0` halt), `absy`, `ymacd`/`ymsubd`, `mac_p1`/`mac_p1w2`/`mac_p1p2c0`/`mac_p1p2wp2c0`, Bank-0/1/2/3(`IOMD0`)/4(`MXM`)/5/6/7, multi-section `0x001F, 0x0001` barrier with live `call_if_else` subroutine dispatch.

---

## Segment 2 — DSP2 Voice Strip & Stereo Bus Mix (`mc-1r1/dsp/k2_dsp2.rs`)

- **Status:** **PARTIAL / IN PROGRESS** — stereo bus mix tail (`0x85FE`, `0x85FF`, `0x85FC`, `0x85FD`) verified **bit-exact** (`0/4` mismatches) on live DSP2 silicon; full `k2_dsp2` compiles cleanly (`314` hw), while conditional reset/fade blocks (`041..056`, `086..108`, `127..149`) and full voice-strip A/B vs standalone `stock:2` remain to be verified.
- **Native core:** DSP2 (`adrs=0`)
- **Size:** `883` halfwords / `190` cycles (`stock:2`); current partial port `k2_mix_tail` = `47` hw, `k2_dsp2` = `314` hw.
- **Authoring (2026-12-23):** stereo-sugar port (`StereoSig` trees for every channel-identical biquad/send stage; lanes explicit where stock itself is lane-asymmetric, e.g. bundle 019 `mac_p1` L vs `ymacd` R); hand-unrolled bodies kept as `*_baseline` oracles, proven bit-exact by `tests/sugar_diff_k2.rs` (3/3) under the IR interpreter.
- **What it does:** A **DSP2 base/orchestration program** combining:
  1. **Two indexed stereo dual-biquad voice strips** (`005..039`, `057..084`) with gain/pan, Bank-4 (`MXM`) feedback/writeback, and a zero/mute gate.
  2. **Three conditional parameter-fade / state-reset blocks** (`041..056`, `086..108`, `127..149`) driven by slot-scheduler `cond` flags.
  3. **Indexed voice state zero-clear** (`168..176`), computing `h6 = h5 * 12` to clear Bank-0 (`0..5`) and Bank-1 (`0..8`) state slots.
  4. **Stereo bus mix tail** (`180..187`) accumulating `0x81FE/0x81FF` into `0x85FE/0x85FF`, copying `0x81FC` to `0x85FC/0x85FD`, and forwarding indexed Bank-0/1 values to `0xA400..0xA403`.
- **Inputs / outputs:** Bank-4 (`MXM`) bus `0x81FC..0x81FF` → `0x85FC..0x85FF`, Bank-5 (`DPC`) `0xA404..0xA407` → `0xA400..0xA403`, indexed voice buffers in Bank-0/1/4/6.
- **Parameters / control:** `14` ARM-poked zero-32 immediates, Bank-6 (`ENV`) indexed via `h7`, Bank-5 (`DPC`) via `h5`/`a404..a407`.
- **Hardware features used:** `h4..h7` hidden index registers (`0x0004_0000` stride/word), `f5` (`rD <- h5`), `f6` (`rD <- rD + h7`), indexed transfers (`ldidx`/`stidx`, `ldb1idx_h6`/`stb1idx_h6`, `ldb4idx_h4`/`stb4idx_h4`, `ldb6idx_h7`), indirect transfers (`ldreg_b0/b1/b4/b6`, `streg_b4`), `cmp`/`setflags`/`cond`, 1 `jmp`, Bank-4 (`MXM`, `<= 1R` and `<= 1W` per cycle).

---

## Segment 1 — DSP0 Wave-Shaper / Limiter & Stereo Bus Mix (`mc-1r1/dsp/k1_dsp0.rs`)

- **Status:** **PARTIAL / IN PROGRESS** — stereo bus mix tail (`0x85FE`, `0x85FF`, `0x85FC`) verified **bit-exact** (`0/3` mismatches) on live DSP0 silicon for both `k1_mix_tail` (`43` hw) and expanded `k1_dsp0` (`420` hw); `frexp`, `ph_clamp`, and `expsplit` verified on DSP0. Expanded port now implements the 5-way mode select, 4 `frexp`/`ph_clamp`/`frexp` + 2×2 cross-mix shaper stages, and exact Horner `expsplit` curve (`k1_exp_curve`: `123` hw, caught overlapping `expsplit r5,r0 | expsplit r4,r1` dest pair to fix next).
- **Native core:** DSP0 (`adrs=0`)
- **Size:** `3,494` halfwords / `751` cycles (`stock:1`); current port `k1_mix_tail` = `43` hw, `k1_exp_curve` = `129` hw, `k1_dsp0` = `431` hw.
- **Authoring (2026-12-23):** stereo-sugar port (layout table + `StereoSig`; the shaper cross-mix is one `pre * g + pre.swap() * x_fb` tree); hand-unrolled bodies kept as `*_baseline` oracles, proven bit-exact by `tests/sugar_diff_k1.rs` (3/3) under the IR interpreter.
- **What it does:** The **DSP0 base/orchestration program** combining:
  1. **Stereo input routing & filter pair** (`005..031`) indexed via `h4`/`h5`/`h6`.
  2. **5-way `jmp` dispatch table** (`032..041`) selecting Bank-0/1 tap offsets `3/4/5/6`.
  3. **4 stereo wave-shaper / soft-clip / limiter stages** (`042..533`) using `frexp`, `ph_clamp`, and `f6` (`h7` offset).
  4. **`expsplit` exponential curve sections** (`561..624`, constants `2.56533e-05` and `0.0002821868`).
  5. **Indexed voice state zero-clear** (`721..739`), clearing Bank-0 (`0..13`) and Bank-1 (`0..12`).
  6. **Stereo bus mix tail** (`743..748`) writing `85fe = 81fe + 81fd`, `85ff = 81ff + 81fd`, `85fc = 81fc`, and forwarding indexed Bank-0/1 values to `0xA400..0xA403`.
- **Inputs / outputs:** Bank-4 (`MXM`) bus `0x81FC..0x81FF` → `0x85FC..0x85FF`, Bank-5 (`DPC`) `0xA404..0xA407` → `0xA400..0xA403`, indexed voice buffers in Bank-0/1/4/6.
- **Parameters / control:** `27` ARM-poked zero-32 immediates, Bank-6 (`ENV`) indexed via `h7`, Bank-5 (`DPC`) via `h5`/`a404..a407`.
- **Hardware features used:** `h4..h7` indexed transfers, `f5`/`f6`, `frexp`, `ph_clamp`, `expsplit`, `ldreg_b0/b1`, `67` `jmp`s, `77` `cond` gates, Bank-4 (`MXM`, `<= 1R` and `<= 1W` per cycle).

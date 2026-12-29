# MC-101 DSP Segments Summary

Current status and plain-English reference for every vendor DSP segment ported to semantic eDSL in `mc-1r1/dsp/`. Segment files contain only semantic builders over named layout tables (`Cells`/`StereoCells`/`FoldCells` views + shared platform constants from `bmc_edsl::mc101_layout`); oracle bodies live in `mc-1r1/dsp/baselines/`, and PoC kernels live in `mc-1r1/dsp/legacy/`.

---

## Segment 845 — Stereo Compressor (`mc-1r1/dsp/k845_comp.rs`)

- **Status:** **CERTIFIED BIT-EXACT** on live DSP4 and DSP6 silicon (`0` mismatches, `16×2`, `0x2032:15/15`, `0x2033:15/15`). Standing control canary for harness/toolchain regression checks.
- **Native core:** DSP4 (FX lane)
- **Size:** `288` hw / `80` cyc stock → **`209–210` hw / `31` cyc** (`−27%` size, `−61%` total cycles).
- **Authoring:** `StereoSig` + `VOICE_IN`/`VOICE_OUT` from `bmc_edsl::mc101_layout` + `dot2` combinators.
- **Certifying command (verbatim — do NOT omit `--seed-bank6-auto`):**
  ```bash
  python3 mc-1r1/tools/dsp_silicon_harness.py compare \
    --dsp 4 --prog-a stock:845 \
    --prog-b roland-plugout-reveng/sdk/bmc_edsl/target/e2e/k845_comp.asm.json \
    --in-cells 2030,2031 --out-cells 2032,2033 --samples 16 --seed-bank6-auto
  ```
- **What it does:** Stereo dynamics compressor with linked peak/envelope detection, attack/release smoothing, threshold/ratio/knee gain-reduction polynomial (`poked32`), and modulated wet/dry + 2-stage biquad output.

---

## Segment 1458 — Stereo Reverb (`mc-1r1/dsp/k1458_fx.rs`)

- **Status:** **CERTIFIED BIT-EXACT** on live DSP5 silicon (`0x03B8`, `0x200A`, `0x200B`, and all internal tank/filter/diffuser state cells `0` mismatches with `--remap-delay-to-bank0 --defuse-ring`).
- **Native core:** DSP5 (FX lane)
- **Size:** `1,316` hw / `148` cyc stock → **`1,251` hw / `137` cyc** (`−4.9%` size, `−7.4%` cycles).
- **Authoring:** `StereoSig` interleaved pair trees + `sum_stereo` combinator; oracle in `baselines/k1458_fx_baselines.rs` (`sugar_diff_k1458` 1/1).
- **Certifying command (verbatim):**
  ```bash
  python3 mc-1r1/tools/dsp_silicon_harness.py compare \
    --dsp 5 --prog-a stock:1458 \
    --prog-b roland-plugout-reveng/sdk/bmc_edsl/target/e2e/k1458_fx.asm.json \
    --in-cells 2008,2009 --out-cells <cell> \
    --samples 12 --seed-bank6-auto --seed-poked-auto \
    --bank6-value 0.5 --poked-value 0.5 \
    --stimulus dc --remap-delay-to-bank0 --defuse-ring --show-trace
  ```
- **What it does:** Full stereo algorithmic reverb: input gain + 2×2 matrix, 3-section pre-filter, 4-stage Schroeder allpass diffuser, 6 parallel stereo tank branches (delay + damping filter + allpass), cross-coupled feedback network, and wet output gain.

---

## Segment 42 — DSP5 16-Channel Stereo Filter/Tank & Peak Meter (`mc-1r1/dsp/k42_dsp5.rs`)

- **Status:** **CERTIFIED BIT-EXACT** (full single-image multi-section `k42_dsp5`: `sec0 + f7 r7,r0 + 0x001F, 0x0001 + sec1`, zero call neutralization) on live DSP5 silicon via `mc-1r1/tools/k42_cert.py` (`CERT PASS`: TEST A `0/115`, TEST B `0` observable diffs, Bank-2 clear match `True`).
- **Native core:** DSP5 (`adrs=0`, `default_prg_base = 16` in `mc-1r1/dsp-build/src/main.rs`)
- **Size:** `15,683` hw / `1,598` `sec0` + `10` `sec1` stock → **`14,148` hw / `sec0 = 1,586` (`−12` below stock!) / `sec1 = 4`**, `harness_est = 1,612`, `margin = 436` under the `2,048`-cycle budget, `0` Stage-B spills (deterministic single-seed `seed = 101`, promoted `mc-1r1/target/dsp-edsl/k42_dsp5.asm.json`, `sha256(words)`=`005929cd0f7d28fa…`).
- **Authoring:** `StereoSig` + `k42_layout.rs` (importing shared platform constants from `bmc_edsl::mc101_layout`), `IndexedView` (`ldf`/`stf`) in `emit_preamble` (Law 33), eager `k.eval_stereo` eliminating all 26 Stage-B spills in `emit_mix_loop` and enabling registerized accumulators, and 130-word Bank-2 delay-window clear absorbed into `emit_preamble`. Oracle in `baselines/k42_dsp5_baselines.rs` (`sugar_diff_k42` 17/17).
- **What it does:** 19-stage DSP5 engine covering Bank-5 double-buffered parameter DMA de-interleave, 2×2 stage1 cross-mix, band banks, 16-channel resonators, synth banks, output sum/fold-down, 4 delay-ring tap envelopes & blend filters, wet/dry mix, `IOMD0` outputs, and 20 Bank-5 peak meters.

---

## Segment 2 — DSP2 Voice Strip & Stereo Bus Mix (`mc-1r1/dsp/k2_dsp2.rs`)

- **Status:** **CERTIFIED BIT-EXACT** (full multi-section `k2_dsp2_prog` `Program`) on live DSP2 silicon via `mc-1r1/tools/k2_cert.py`: **4/4 suites (`CERT PASS`)** — active voice strips 0/1/2, muted fade/notify (free & busy), guarded `zero_clear`, and `mix_tail` + `a400..a403` shuttle + heartbeat.
- **Native core:** DSP2 (`adrs=0`, `default_prg_base = 0x0100` in `mc-1r1/dsp-build/src/main.rs`)
- **Size:** `883` hw / `190` cyc stock → **`182` bundles / `880` hw** kernel (`917` hw linked `mode=auto` `Program`, 3 entries, 2 relocs).
- **Authoring:** `StereoSig` + `StereoIndexedView` + `dot2_stereo` combinator + shared `MXM_BUS_*`/`DPC_SHUTTLE_*`/`VOICE_IN` from `bmc_edsl::mc101_layout`. Differential suite: `sugar_diff_k2` 7/7.
- **What it does:** DSP2 base/orchestration program combining indexed stereo dual-biquad voice strips with Bank-4 feedback/writeback, conditional parameter-fade / state-reset blocks, indexed voice state zero-clear, and the stereo bus mix tail + `DPC` shuttle.

---

## Segment 1 — DSP0 Wave-Shaper / Limiter & Stereo Bus Mix (`mc-1r1/dsp/k1_dsp0.rs`)

- **Status:** **CERTIFIED BIT-EXACT** (full multi-section `k1_dsp0_prog` `Program`) on live DSP0 silicon via `mc-1r1/tools/k1_cert.py`: **5/5 suites (`CERT PASS`)**.
- **Native core:** DSP0 (`adrs=0`, `default_prg_base = 0x0100` in `mc-1r1/dsp-build/src/main.rs`)
- **Size:** `3,494` hw / `751` cyc stock → **`539` bundles / `2,368` hw** linked `mode=auto` `Program` (12 entries, 11 relocs).
- **Authoring:** `StereoSig` + `IndexedView`/`StereoIndexedView` + `dot2`/`dot2_stereo` combinators + shared `MXM_BUS_*`/`DPC_SHUTTLE_*`/`VOICE_IN`/`VOICE_OUT` from `bmc_edsl::mc101_layout`. Differential suite: `sugar_diff_k1` 10/10.
- **What it does:** DSP0 base/orchestration program combining stereo input routing, 5-way `jmp` dispatch, TVF/SVF/dual-SVF filters, 4 stereo wave-shaper/limiter stages (`frexp`, `ph_clamp`), `expsplit` exponential/linear mod curves, indexed voice state zero-clear, and stereo bus mix tail + `DPC` shuttle.

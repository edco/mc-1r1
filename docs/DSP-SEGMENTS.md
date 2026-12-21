# MC-101 DSP Segments Summary

Plain-English reference for every vendor DSP segment ported to semantic eDSL in `mc-1r1/dsp/`. New segment ports default to `mc-1r1/dsp/` only; mirror a segment into `roland-plugout-reveng/sdk/bmc_edsl/examples/` only if it proves useful as an end-to-end test fixture. For per-run certification logs, raw traces, and artifact digests, see [`PORTING-LOG.md`](PORTING-LOG.md).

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
- **Size:** `1,316` halfwords / `148` cycles → **`1,238` halfwords / `136–137` cycles** (`−5.9%` size, `−8.1%` cycles).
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

- **Status:** **14 MODULAR SECTIONS LIVE-VERIFIED; 10 `BIT-EXACT` A/B SLICES ON DSP5** — 14 loop-based semantic sections (`5,443` total emitted hw) packed into `target/dsp-edsl/k42_packed_dispatch.asm.json` (`5,504` hw with 4-hw `core1` jump trampoline + `f7 r7, r0` + `[0x001F, 0x0001]` barriers; live-dispatched on DSP5 for `stage1 @ hw=304` and `meters @ hw=5361`).
- **Bit-exact live DSP5 A/B compares (`0` mismatches, all non-zero):**
  - `k42_param_stage` (`L14..L86`, `296` hw): **`BIT-EXACT` (`0/8`, `8/8` nz)**
  - `k42_stage1` (`L95..L110`, `77` hw vs `89` hw stock): **`BIT-EXACT` (`0/10`, `10/10` nz)**
  - `k42_stage1_tail` (sec A `L129..L136`, sec B `L137..L149`, `137` hw): **`BIT-EXACT` (`0/2` + `0/6`, all nz)**
  - `k42_band_bank2` (`L412..L415`, `499` hw): **`BIT-EXACT` (`0/4`, `4/4` nz)** (fixed `ymacd` Law 14 order `e + prev * c`)
  - `k42_resonator_gain` (`L1848..L1853`, `499` hw): **`BIT-EXACT` (`0/4`, `4/4` nz)**
  - `k42_resonator_gain_ext` (`L1928..L1933`, `499` hw): **`BIT-EXACT` (`0/4`, `4/4` nz)**
  - `k42_mix_loop` (`L2517..L2522`, `506` hw): **`BIT-EXACT` (`0/2`, `2/2` nz)**
  - `k42_meters` (`L2809..L2813`, `122` hw): **`BIT-EXACT` (`0/4`, `4/4` nz)**
  - `k42_output_sum` (`L2372..L2375`, `435` hw): **`BIT-EXACT` trajectory (`+[0.25, 0.125, 0.125, 0.0625]`/frame on `0x2131..0x2134`)** against even-parity `stock:42` `L2372..L2380` (ping-pong swap fixed; `16` even swaps vs `1`-ch odd swap).
  - Remaining sections verified live non-zero (`4/4` each): `k42_band_bank`, `k42_resonator_bank`, `k42_synth_bank`, `k42_synth_bank_ext`; `k42_tail` verified clean (4 frames, 4× `stb2_8c` post-inc).
  - Compiler/toolchain fixes landed during `k42`: `cpsat_sched.py` (`<= 1` `hset`/cycle, `dec4533`), `sched_export.rs` (MAC legalization + strict opt-out, `42a7f2d`), `emit_asm.py` (`ymsubd` `rD <- rY - rD * rX`, `edb49c1`).
- **Built & live-verified DSP5 sections (full list, `14` sections, `5,444` hw):**
  - `k42_param_stage` (`L12..L84`, `296` hw): `B5` `0xac10..0xac61` → `DT1` parameter staging (`5/6` non-zero).
  - `k42_stage1` (`L95..L112`, `77` hw): opening stereo gain/filter pairs (`10/10` non-zero, exact).
  - `k42_stage1_tail` (`L120..L187`, `138` hw): stereo pre-filter cascade completion (`6/6` non-zero).
  - `k42_band_bank` (`L199..L370`, `542` hw): 16-band stereo allpass/filter bank (`4/4` non-zero).
  - `k42_band_bank2` (`L412..L470`, `499` hw): second 16-band stereo state-feedback allpass bank (`4/4` non-zero).
  - `k42_resonator_bank` (`L752..L1847`, `898` hw): 16-channel stereo resonator delay/allpass bank (`4/4` non-zero).
  - `k42_resonator_gain` (`L1848..L1928`, `499` hw): lower 16-channel 2×2 rotation & gain matrix (`4/4` non-zero).
  - `k42_resonator_gain_ext` (`L1928..L2008`, `499` hw): upper 16-channel 2×2 rotation & gain matrix (`4/4` non-zero).
  - `k42_synth_bank` (`L2070..L2180`, `475` hw): lower synthesis sum/feedback bank (`4/4` non-zero).
  - `k42_synth_bank_ext` (`L2195..L2369`, `444` hw): upper synthesis sum/feedback bank (`4/4` non-zero).
  - `k42_output_sum` (`L2372..L2516`, `436` hw): 16-channel output sum/filter bank (`4/4` non-zero).
  - `k42_mix_loop` (`L2517..L2596`, `506` hw): 16-channel stereo mixer + indexed Bank-1 accumulator (exact: `[0.375, -0.25, 0.75, 0.0]`). Fixed `cpsat_sched.py` (`<= 1` `hset` per cycle, `dec4533`).
  - `k42_meters` (`L2809..L2830`, `122` hw): 20-channel Bank-5 peak-meter bank (exact: `[0.25, 0.5, 0.75, 0.125, 0.375, 0.625]`).
  - `k42_tail` (`L2857..L2865`, `15` hw): post-`0x001F` 4× `stb2_8c` post-incrementing Bank-2 stores.
- **Hardware features used:** `h4..h7` indexed transfers (`ldb1idx_h4/h5/h6`, `stb1idx_h4/h5/h6`, `stb2_8c` post-inc, `ldb5h7`, `stidx_h7`), `absy`, `ymacd`/`ymsubd`, `mac_p1`/`mac_p1w2`/`mac_p1p2c0`, Bank-0/1/3(`IOMD0`)/4(`MXM`)/5/6/7, `1` `0x001F` barrier.

---

## Segment 2 — DSP2 Voice Strip & Stereo Bus Mix (`mc-1r1/dsp/k2_dsp2.rs`)

- **Status:** **PARTIAL / IN PROGRESS** — stereo bus mix tail (`0x85FE`, `0x85FF`, `0x85FC`, `0x85FD`) verified **bit-exact** (`0/4` mismatches) on live DSP2 silicon; full `k2_dsp2` compiles cleanly (`314` hw), while conditional reset/fade blocks (`041..056`, `086..108`, `127..149`) and full voice-strip A/B vs standalone `stock:2` remain to be verified.
- **Native core:** DSP2 (`adrs=0`)
- **Size:** `883` halfwords / `190` cycles (`stock:2`); current partial port `k2_mix_tail` = `47` hw, `k2_dsp2` = `314` hw.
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
- **Size:** `3,494` halfwords / `751` cycles (`stock:1`); current port `k1_mix_tail` = `43` hw, `k1_exp_curve` = `123` hw, `k1_dsp0` = `420` hw.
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

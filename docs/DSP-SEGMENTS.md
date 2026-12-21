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

- **Status:** **IN PROGRESS (18 `sec0` math sections + `DT1` arithmetic of `k42_tap_envelopes` verified bit-exact standalone on live DSP5 via `--post-halt`; `0x3d33` undecoded, full single-image A/B and `sec1` A/B still open)** — original DRY semantic Rust in `mc-1r1/dsp/k42_dsp5.rs` (`14,911` hw `sec0` + `15` hw `sec1` = `14,926` hw vs `15,683` hw stock; shared helpers `emit_allpass_band_bank`, `emit_resonator_bank`, `emit_resonator_gain`, `emit_tap_blend`, `emit_tap_sum`, `emit_tap_envelope`), with zero mechanical lifting.
- **Bit-exact live DSP5 A/B compares (`0` mismatches, all non-zero):**
  - `k42_param_stage` (`L14..L86`, `296` hw): **`BIT-EXACT` (`0/8`, `8/8` nz)**
  - `k42_stage1` (`b85..b106`, `77` hw): **`BIT-EXACT` (`0/6`, `0x2178/2179, 0x213f/2140, 0x2135/2136`)**
  - `k42_stage1_tail` (`b107..b150`, `278` hw): **`BIT-EXACT` (`0/16` chained with `k42_stage1` vs `b0..b150`: `0x2143..0x214e, 0x2139..0x213c, 0x2131..0x2134`)**
  - `k42_band_bank` (`b151..b301`, `1,666` hw): **`BIT-EXACT` (`0/8`: `0x21c0/21d0, 0x21e0/21f0, 0x21c1/21d1, 0x212a/212b`)**
  - `k42_band_bank2` (`b302..b452`, `1,682` hw): **`BIT-EXACT` (`0/8`: `0x2200/2210, 0x2220/2230, 0x2201/2211, 0x212d/212e`)**
  - `k42_resonator_bank` (`b451..b693`, `2,491` hw): **`BIT-EXACT` (`0/10` ch0 `s=1`, `0/6` ch15)**
  - `k42_resonator_bank_ext` (`b693..b933`, `2,490` hw): **`BIT-EXACT` (`0/6` ch0 vs `b691..b708`)**
  - `k42_resonator_gain` (`b931..b980`, `499` hw): **`BIT-EXACT` (`0/6`)**
  - `k42_resonator_gain_ext` (`b979..b1028`, `499` hw): **`BIT-EXACT` (`0/6`)**
  - `k42_synth_bank` (`b1027..b1125`, `1,034` hw): **`BIT-EXACT` (`0/8` at `s=1, 4` with `b1027/b1028` stray ch15 boundary stores neutralized)**
  - `k42_synth_bank_ext` (`b1123..b1254`, `1,595` hw): **`BIT-EXACT` (`0/8` at `s=4` with `b1123` stray `st r1, [0x246f]` boundary store neutralized)**
  - `k42_output_sum` (`b1253..b1351`, `610` hw): **`BIT-EXACT` (`0/8` chained with `k42_mix_loop` vs `b1253..b1399`: `0x2131..0x2134, 0x20f0/2100, 0x2110/2111`; fixed missing `0x2540+i`/`0x2550+i` terms)**
  - `k42_mix_loop` (`b1349..b1399`, `491` hw): **`BIT-EXACT` (`0/6` at `s=1, 4`: `0x20f0/2100, 0x20f1/2101, 0x2110/2111`)**
  - `k42_tap_filters` (`b1406..1412 + b1420..1426 + b1470..1473 + b1479..1482`, `114` hw): **`BIT-EXACT` (`0/8` at `s=1`: `0x211e..0x2125`)**
  - `k42_final_mix` (`b1425..b1464`, `282` hw): **`BIT-EXACT` (`0/16` at `s=1`: `0x215b..0x2162, 0x2580..0x2583, 0x212d..0x2130`)**
  - `k42_wet_dry_mix` (`b1483..b1507`, `196` hw): **`BIT-EXACT` (`0/10` at `s=1`, `c00c=0`: `0x2163..0x216e, 0x2172/2174`; captured `b1493` `cond !4` skipping `ld r3, [c1f0]`)**
  - `k42_meters` (`b1554..b1575`, `122` hw): **`BIT-EXACT` (`0/7` at `s=1`: `0xa006..0xa00b, 0xa019`)**
  - `k42_output_tail` (`b1508..b1553 + b1576..b1597`, `382` hw): **`BIT-EXACT` (`0/4` at `s=1`: `0x2584/2585` nz, `0x6020/6021`)**
  - `k42_tail` (`sec1`, post-`0x001F` barrier, `15` hw): verified clean (4 frames, 4× `stb2_8c` post-inc).
  - `k42_tap_envelopes` (`b1400..1405 + b1414..1419 + b1465..1469 + b1474..1478`, `107` hw): **`DT1` arithmetic `0/4` at `s=1` (`0x200c/200d, 0x201a/201b`) vs neutralized `stock:42`** — **INCOMPLETE as a full port**: writes placeholder `h_desc = (0, 0, 0, 0)` instead of real `h7..h4` descriptors and omits the `0x00a0/0x00a2` call. **Solved:** `0x3d33` is **not** an opcode — it is the absolute hw target `sec0_len + 18` (`0x3d21 + 0x12 = 0x3d33`, matching `seg4`'s `0x0e95 + 0x12 = 0x0ea7`) calling the byte-for-byte identical shared `sec1` delay-ring subroutine (`f5`, `stidx_h7`, `hset h5, r4`, 4× `stb2_8c`). Neutralizing `0x00A0 0x00A2 0x0812` to `0x00E8` (`dsp_silicon_harness.py` `2f96019`) skips that call so standalone `15,649`-hw `stock42_sec0` executes live (`6/10` nz at `s=2`).
  - **Known `stock:42` `sec0` standalone cliff:** bundle `b1404` (`wo=14223`, `cls=0x3a8`: `cond 0,10,0 | cond 0,10,2 | cond 4,1,2 | st r1, [2002]`) causes full `15,649`-hw `sec0` to return all zeros standalone; removing `b1404` (`15,641` hw) restores normal execution.
  - **Compiler/toolchain fixes landed during `k42`:** `cpsat_sched.py` (`<= 1` `hset`/cycle `dec4533`, prefix-only class caps `dd39988`, `rmw_pairs`/`fixed_regs` enforcement in `_apply_boundary_renames` `e6ed55c`), `sched_export.rs` (MAC legalization + strict opt-out `42a7f2d`), `emit_asm.py` (`ymsubd` `edb49c1`, `pow2`/`pow2_lo` + `hset` 16→24-bit bump `dd39988`), `lift.rs` (`f6` shadow-reg law `dd39988`), and `dsp_silicon_harness.py` (`--post-halt` capture `c80df10`).
- **Hardware features used:** `h4..h7` indexed transfers (`ldb1idx_h4/h5/h6`, `stb1idx_h4/h5/h6`, `stb2_8c` post-inc, `ldb5h7`, `stidx_h7`), `f6` `Y=0..7` per-register shadow bank, `absy`, `ymacd`/`ymsubd`, `mac_p1`/`mac_p1w2`/`mac_p1p2c0`/`mac_p1p2wp2c0`, Bank-0/1/3(`IOMD0`)/4(`MXM`)/5/6/7, `1` `0x001F` barrier.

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

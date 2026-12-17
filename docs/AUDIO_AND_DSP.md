# Audio Bring-Up & Clean-Room BMC DSP Spec (Phase 5)

**Status:** **Hardware-verified on live MC-101** (`core1/src/audio_poc.rs` produces an audible 440 Hz stereo sawtooth on physical headphones & line-out from cold boot via `tone 440` with zero manual pokes).
**Hardware truth sources:** Live MC-101 silicon verification (`4002_622C` I2S pin toggle proof + `router_state_1795000566.json` diff), `App1_Main` (`0x600A_9E40..9ED4`, `0x6001_ABB0..AE54`, `0x6001_B120..B1A8`), `sdram1.bin` (`Core1BootModeSvc` `0x6100_0C40`, `Core1DevRegSetup` `0x6103_238C`, `Core1CfgBlkStore` `0x6100_1D2A`, `Core1DevBit7Fire` `0x6100_140A`), and `external/roland-plugout-reveng/docs/`.

---

## 1. Ground-Truth MC-101 Audio Signal Chain

The MC-101 DAC is fed directly over I2S from the **BMC DSP hardware engine (`0x4110_0000`)** at **44,100 Hz** (live-measured `0x4110_0030` = 44,112 Hz). There is **no** I2C codec init on MC-101.

```text
Core 1 M4F (control rate)
  └─ writes IEEE-754 params to DPC4 (0x4112_4000, ISA A000+)
       │
       ▼
BMC DSP4 (44.1 kHz audio rate, PRG4 @ 0x4186_0000, CTL @ 0x4110_8000)
  └─ writes stereo L/R samples to IOMD0[6020]/[6021] (0x4113_C080 / 0x4113_C084)
       │
       ▼
BMC DAI TX Slot 2 (0x4110_0110 = 0x9C00_2020 -> IOMD0 index 0x20)
  └─ I2S physical pins (0x4002_6228):
       • bit 2 (0x4002_6668 = 0xC02): I2S SDATA  (verified toggling live on tone on/off)
       • bit 3 (0x4002_666C = 0xC01): I2S clock
       • bit 6 (0x4002_6678 = 0xC01): I2S clock
       • bit 9 (0x4002_6684 = 0xC01): I2S clock
       │
       ▼
External DAC + Analog Output Stage
  • Analog/DAC Power Rail (active-low): 0x424C_4050 = 0 (0x4002_6200 bit 20, pinmux 0x4002_6458 = 0x800)
  • DAC Reset (active-low):             0x424C_4500 = 1 (0x4002_6228 bit 0,  pinmux 0x4002_6660 = 0x800)
  • Analog Mute #1 (active-low):        0x424C_4504 = 1 (0x4002_6228 bit 1,  pinmux 0x4002_6664 = 0x800)
  • Analog Mute #2 (active-low):        0x424C_4510 = 1 (0x4002_6228 bit 4,  pinmux 0x4002_6670 = 0x800)
```

---

## 2. Verified Cold-Boot Bring-Up Sequence (`core1/src/audio_poc.rs`)

### 2.1 Critical Hardware Minefields (Do Not Violate)

1. **Analog/DAC power rail (`0x424C_4050`, `0x4002_6200` bit 20) — active-low:**
   - `App0` (`0x0100_1228`) boots with bit 20 = `1` (OFF).
   - `App1_Main` (`0x600A_9E40` → `0x6001_B120(1)`) sets `0x424C_4050 = 0` and waits **200 ms** before releasing DAC reset.
   - **Owner boundary:** `0x424C_4054` (bit 21) is the SD card 3.3V power rail (`core0/src/sd.rs`). `0x424C_4050` (bit 20) is the **analog/DAC rail** (`core1/src/audio_poc.rs`). Core 0 `sd.rs` must **never** write `0x424C_4050`!
   - Bits 23 & 24 (`0x424C_405C` / `0x424C_4060`) are the BATT/LED4V selector & power-cut latches (`0x6001_B134` / `0x6001_B174`); writing `1` to **both** cuts board power. Never touch them from audio code.
2. **Dead eval-board code (`C1CodecInitSeq` / `C1_ROUTER_WRITES`) — DO NOT CALL:**
   - `C1CodecInitSeq` (`0x6101_B4F2..0x6101_B6B3`, TI TLV320AIC3104 over I2C1) and `C1RouterReinit` (`0x6101_B360`, `C1_ROUTER_WRITES` in `audio_router.rs`) have **zero callers or address references** across `idm1.bin`, `sdram1.bin`, and `App1_Main`.
   - Applying `C1_ROUTER_WRITES` overwrites `0x4002_6660`/`6664`/`666C` and **breaks MC-101 DAC reset and analog mute #1**.
3. **Mute #2 (`0x424C_4510`, `0x4002_6228` bit 4) is safe:**
   - Verified on live hardware and against `App1_Main 0x600A_9ECE` (`0x6001_B198(0)`): setting `0x424C_4510 = 1` releases the second analog mute and brings `0x4002_6228` to the exact stock value `0x0000_0D93`.
4. **Never write `0x4002_6468`, `0x4002_646C`, or unmapped `0x4002_6A3C`.**

### 2.2 Step-by-Step Bring-Up Order

1. **Core 0 audio clock:** `clocks.init_audio_pll_44k1()` configures the 44.1 kHz audio PLL before releasing Core 1.
2. **Pinmux & router waves (`shared/src/mmio/audio_router.rs`):**
   - Assert DAC reset (`0x424C_4500 = 0`) and both analog mutes (`0x424C_4504 = 0`, `0x424C_4510 = 0`).
   - Apply `WAVE1_WRITES` (`0x4002_6660 = 0x800`, `6668 = 0xC02`, `666C/6678/6684 = 0xC01`), keep `0x4002_6664 = 0x800` & `0x4002_6670 = 0x800` as GPIO outputs.
   - Enable the analog/DAC rail: `0x4002_6458 = 0x800`, `0x424C_4050 = 0`.
   - Apply `WAVE2_ENABLE_BITS` (note `0x4002_6210` bit **13**, `0x424C_4234`), `WAVE2_WRITES` (all `0x800` except `6450=0`, `6454=0`, `6460=6`), `BMC_SETUP_WRITES` (note `67C8/67CC = 0x800`), and `BMC_INIT_WRITES`.
3. **BMC clock & reset release (`Core1BootModeSvc` + `Core1DevRegSetup`):**
   - `0x4002_6000 |= 0x0001_0131` (mandatory before accessing `0x4110_xxxx`; without bits `0x31`, `0x4110_0030` does not tick and DSP control regs return `0xF000_0000`).
   - `0x4110_0000` reads `0x424D_4342` (`"BMCB"`).
   - Write `0x4110_0020 = 0x20`, wait for `0x4110_0030 & 0x7F_FFFF` to tick (44.1 kHz sample counter), write `0x4110_003C = 7`, wait 2 ms.
   - Soft-reset BMC: `0x4110_000C = 0x8000_0000` and spin until bit 31 clears.
   - Initialize `0x4110_002C = 0x3422_222F`, `0x4110_0004 = 0x2400_0000`, `0x4110_0080..9C`, clear internal RAMs via `+0x50/+0x54` and `+0x40/+0x44`, raise `+0x04 |= 0x0200_0000`.
4. **DAI / IOMD0 slot routing (`0x4110_0100..0x4110_0188`):**
   - Read board mode bit `0x424C_40D8` (reads `1` on MC-101):
     - `+0x180 = 0x8013_2000`, `+0x184 = 0x8111_0003`, `+0x188 = 0x8013_2000`
     - `+0x100 = 0x0C00_3000`, `+0x104 = 0x3800_8200`
     - `+0x108 = 0x0C00_3000`, `+0x10C = 0x3800_8000`
     - `+0x110 = 0x9C00_2020` (**bit 31 = enable, bit 28 = TX, bits 7:0 = `0x20` → `IOMD0[6020..6021]`**)
     - `+0x118..+0x178 (step 8) = 0x0C00_3000`, `+0x114..+0x17C (step 8) = 0`
   - Raise `+0x04 |= 0x0100_0000`, zero `+0x380..+0x3A4`, halt all 7 DSP slots (`0x2000_0000` to `0x4110_{4,5,6,7,8,9,2}310`).
5. **DSP4 bank/page maps, SDRAM timing, FIR unity & audio gate:**
   - Initialize DSP4 (`0x4110_8000`) `+0x20..+0x3C`, `+0x100..+0x140`, `+0x200..+0x240`.
   - Write `Core1CfgBlkStore` (`0x4110_00C0..+0xF0`, `+0x70`).
   - Write unity impulse `0x7FFF_0000` at FIR centers `0x4115_21C0` (225-tap) and `0x4115_3380` (449-tap).
   - Enable audio gate (`Core1DevBit7Fire`): `0x4005_4028 |= 0x80`.
6. **Clock DSP slots BEFORE loading PRG RAM, then start DSP4:**
   - Write `0x4110_0004 = 0x2700_7FFF` and wait 2 ms (**PRG4 drops writes while DSP4 is unclocked**).
   - Halt DSP4 (`0x4110_8310 = 0x2000_0000`), write microcode to `PRG4` (`0x4186_0000`) as 32-bit words packed **high halfword first** `(w[2i] << 16) | w[2i+1]`.
   - Zero `DPC4` parameters (`0x4112_4000+`), then start DSP4 in **standalone run mode**: `0x4110_8310 = 0x3000_0000` (runs from `0x0000` every 44.1 kHz sample; do NOT use `0x3200_0000` standalone).
7. **Pop-free DAC reset & analog unmute (`App1_Main 0x600A_9E44..9ED4`):**
   - Wait **200 ms** (using `0x4110_0030` sample counter) for the `0x424C_4050` analog rail to settle with I2S clocks running.
   - Release DAC reset: `0x424C_4500 = 1`, wait **100 ms**.
   - Release analog mute #1: `0x424C_4504 = 1`, wait **10 ms**.
   - Release analog mute #2: `0x424C_4510 = 1`, and set `0x424C_4924 = 0`.

---

## 3. BMC DSP Memory & Core Ownership Reference

| DSP Core | Control Base | Run Reg (`+0x310`) | Program RAM | Owned `IOMD` Bank (ISA) | CPU IEEE-754 Window |
|---|---|---|---|---|---|
| DSP0 / DSP1 | `0x4110_4000` / `5000` | `0x4110_4310` / `5310` | `0x4146_0000` / `4156_0000` | `IOMD2` (`60E0..60FF`) | `0x4113_C380..C3FF` |
| DSP2 / DSP3 | `0x4110_6000` / `7000` | `0x4110_6310` / `7310` | `0x4166_0000` / `4176_0000` | `IOMD1` (`60C0..60DF`) | `0x4113_C300..C37F` |
| **DSP4 / DSP5** | **`0x4110_8000` / `9000`** | **`0x4110_8310` / `9310`** | **`0x4186_0000`** / `4196_0000` | **`IOMD0` (`6000..60BF`)** | **`0x4113_C000..C2FF`** |
| DSPM | `0x4110_2000` | `0x4110_2310` | `0x4126_0000` | Inter-DSP mixer | — |

- **DAC L/R output addresses:** `IOMD0[6020]` = `0x4113_C080` (IEEE-754) / `0x4113_D080` (SD31), `IOMD0[6021]` = `0x4113_C084` / `0x4113_D084`. Only DSP4/DSP5 can store to `IOMD0`!
- **DSP4 live parameter bank (`DPC4`):** `0x4112_4000` (IEEE-754 float view, ISA `A000..AFFF`), writable from Core 1 M4F while DSP4 is running.
- **DSP4 data RAM (`DT40`):** `0x4180_0000` (ISA `0000..3FFF`).

### Silicon-Verified DSP Programming & Test-Harness Laws (`DSP0..DSP6`)
1. **Per-DSP page maps required for all 7 cores (`shared/src/dspprobe.rs::DSP_HW_MAPS`, `core1/src/audio_poc.rs::init_dsp_chan_maps`):**
   - Every DSP core (`0x4110_4000..9000` for DSP0..5, `0x4110_2000` for DSP6/DSPM) must have `+0x20..+0x3C`, `+0x100..+0x140` (16 linear PRG pages = `0x10000` B = 32,768 halfwords), and `+0x200..+0x240` (12 IPG pages) initialized before loading/running PRG RAM (`ctl20_word0 = 0x8400_0005` for DSP0..5, `0x0400_0005` for DSP6). Verified live on all 7 DSPs (`DSP0..DSP6` canary + 19,523-halfword Segment 3 on DSP6).
2. **ARM read/writeability law for DSP memory mirrors (live-verified on DSP4/DSP5):**
   - **ARM-writable & persistent:** `DPC_IEEE` (`0x4111_4000..4112_8000`, DSP6 `0x4111_0000`; hardware auto-converts to RAW) and `ENVn` Bank-6 parameter RAM (`0x414A_0000 + chan * 0x10_0000` for DSP0..5).
   - **ARM read-only mirrors:** `DTn0` / `DTn1` (both IEEE `0x41x0_0000`/`0x41x1_0000` and RAW `+0x4000`) and `DPC_RAW` (`DPC_IEEE + 0x2000`). Direct ARM `poke` writes echo from the bus write buffer on an immediate readback but do **not** commit to DSP RAM. To seed or zero `DTn0`/`DTn1` cells, write values into `DPC_IEEE` and copy them from inside the DSP.
3. **Bank-6 (`ENVn`, ISA `C000..CFFF`) static write layout (live-verified on DSP4/DSP5):**
   - `ENVn` uses a **16-byte stride** per cell (`ENV_BASE + (off & 0x3FF) * 16`): `+0x0` = current IEEE-754 float, `+0xC` = target IEEE-754 float, `+0x8` = ramp control. Writing `+0x8 = 0x0800_0000` triggers hardware envelope ramping (which mutates `+0x0` across samples); for static/deterministic test values, write `+0x8 = 0` first, then `+0xC` and `+0x0`. DSP clocks (`0x4110_0004 = 0x2700_7FFF` / `cold_boot_init()`) must be enabled before writing `ENVn`.
4. **Hardware counters & run/halt behaviour (live-verified):**
   - `0x4110_0030` (low 23 bits) is a **44.1 kHz down-counter** (`t0.wrapping_sub(now) & 0x7FFFFF` = elapsed samples; keeps ticking even while DSPs are frozen).
   - `0x4010_B000` (`DSP_MICROS_CNT`) is a **~184.4 MHz** free-running up-counter (~184.4 ticks/µs, not 1 MHz).
   - Writing `ctl_run = 0x2000_0000` or `0x0000_0000` (`+0x310`) does **not** halt DSP execution. Clearing bit `chan` of `0x4110_0004` (`0x2700_7FFF & !(1 << chan)`) halts/resets DSP `chan` and its `ENV` clock (requiring ~3 frames to settle on re-enable). For zero-reset, 0-pre-tick atomic loading in `dspcapture`, bracket PRG RAM with `0x0A02_FF71` at `prg_base[0]` and `0x0A02_FF70` at `prg_base[n_u32]` while copying `[1..n_u32]`, then arm/disarm `prg_base[0]` with 1 single `u32` write. Also keep `ctl20[4] = 0x0400_0000` (only `ctl20[0] = hw.ctl20_word0`) so each 44.1 kHz frame runs the program once instead of twice.
5. **Vendor segment slot-scheduler bookends & Bank-0 delay-line shift:** Stock segments extracted from `sdram1.bin` begin with `0a02 ff71` (`f7 r7, r1`) and end with `0a02 ff70` (`f7 r7, r0`), often preceded by `0b02 00f8` (`cond 0, 15, 8`) + `0001` NOPs; strip all of these for standalone silicon comparison. Both `DTn0` (Bank 0, 2048 words) and `DTn1` (Bank 1) are hardware circular delay lines whose offsets auto-shift by +1 every 44.1 kHz tick even while gated, so `zero_dt_cells_on_dsp` clears all 2048 Bank-0 slots **and all 2048 Bank-1 slots** (see law 12) in 1024-cycle-frame store bundles.
6. **Multi-DSP segment harness (`tools/dsp_silicon_harness.py`):** Uses USB-CDC `dspload <dsp> <bytes> <crc> [zero|stage]`, `dsprun <dsp> <samples> [keep]`, and `dspcapture <dsp> <prog_words> <req_bytes> <crc>` (staged at `IPC_STAGING_BASE + 0x10000..0x3FFFF`, up to 64 KiB / 32,768 halfwords, 1,024 samples × 16 outputs) to deploy and test segments on any DSP `0..6`.
7. **Pipeline latencies, multiplier sharing & per-bank transfer port limits (`tools/probe_timings.py` + `k845_comp` silicon verification on DSP4 & DSP6):**
   - **Compute RAW (`min_delta = 1`):** `addxy`, `absy`, `mul`, `mac_p1`, `divseed`, `newton` all complete in 1 cycle (`delta = 1`, zero stall cycles).
   - **Same-bundle (`delta = 0`) snapshot:** `addxy | st` and `ld | st` on the same register both store the **pre-instruction (old)** register snapshot; `delta = 1` stores the new value.
   - **Load-to-use (`ld -> ALU`, `min_delta = 1`):** Bank 0 (`DT0`), Bank 1 (`DT1`), Bank 3 (`IOMD0`), Bank 5 (`DPC`), and Bank 6 (`ENV`) all satisfy `min_delta = 1` (no `LAT2` stall).
   - **Store-to-load (`st [a] -> ld [a]`, `min_delta = 1`):** Bank 0 (`DT0`) and Bank 1 (`DT1`) both forward at `min_delta = 1`.
   - **`jmp` delay slots:** **0 delay slots** (instructions immediately following an unconditional `jmp` do not execute).
   - **DSP6 SFU (`recipseed`, `expsplit`, `sqrtsplit`, `log2split`):** Both `rD` and `rD+1` are ready at **`min_delta = 1`**, and back-to-back SFUs (`delta = 1`) are **fully pipelined** (1 SFU/cycle, zero structural hazard).
   - **CRITICAL — Shared 2-multiplier budget across `M` and `A` (`sum(mul_units) <= 2` per bundle):**
     - 2-product MACs (`mac_p1w*`, `mac_p1p2*`) consume **both** hardware multipliers (`mul_units = 2`). Co-issuing them with a 1-multiplier `A`-slot op (`mul`/`mad`/`ymacd`) silently drops the MAC result! Co-issuing them with 0-multiplier `A`-slot ops (`addxy`) or `B`/`T` ops works cleanly.
   - **CRITICAL — Per-bank transfer port limits:**
     - Banks 0/1/3/6 support `<= 2` reads and `<= 2` writes per bank per cycle (`3+` to the same bank silently drops transfers).
     - Bank 5 (`DPC`) supports **`<= 1` read per cycle** (`2x` `DPC` reads in one bundle silently drop).
   - **Opcode semantics verified on DSP4 silicon:** `ph_clamp rD, r3, -rY` computes `clamp(+rY, -1, 1)` (bit 3 / `-rY` is the opcode selector vs `ph_abs`, not negation); `absy rD, rX, rY` computes `max(|rX|, rY)` (use `ph_abs rD, r3, rY` for `|rY|`); `add rD, Y` (`op=0, X=6`) does not compute `rD + Y` (use `addxy`).
8. **`cond 0, 15, 8` (`00f8`) slot op WEDGES the core in the frame-gated `dspcapture` path (live-verified on DSP5 chan 5 and DSP4 chan 4):**
   - A bundle whose slot op is the slot-scheduler condition `cond 0, 15, 8` (bundle header class `0x0d`, operand word `00f8`) never becomes true for a segment running standalone on one core, and the core **spins inside that bundle**: the 44.1 kHz frame never returns to PC=0, so *every* cell of the segment reads back as zero (the harness preamble's own `st`, which runs before the bundle, goes silent too, and never comes back).
   - Bisect evidence on stock seg 1458 (DSP5): prefixes of the vendor body are live through instruction **145** and dead at **146**, which is exactly `3d06 00f8 8fe0 200a cfe2 200b` = `cond 0,15,8 | st r0,[200a] | st r4,[200b]` — the vendor's audio-output store. The same bundle in isolation (5 instructions) wedges DSP5, wedges DSP4, and wedges DSP5 in seg 845's own output-bundle form.
   - Neutralizing it: dropping only the `00f8` operand word (header length 6 -> 5) frees the frame but **drops the stores** (the header word is the slot-3 op, `00f8` is its operand, and the store operands follow); setting the header class to the `0x00` nop wedges the frame. Replacing the whole bundle with one 3-halfword `st` per store operand (`0c03 8fe0 200a`, `0c03 cfe0 200b`) is the working normalization: probe `200a` = RAW `0.5`, `200b` = RAW `0.25`, end-marker store lands, 0 raw disassembly lines. `dsp_silicon_harness.py` applies this by default (`--no-neutralize-cond-gates` disables it).
   - Consequence: a vendor segment's audible output is *unobservable* on silicon until this bundle is neutralized, and the ported kernel stores unconditionally, so an A/B `compare` must normalize both images identically.
9. **`dspcapture` framing, input feed and per-frame execution (live-verified on DSP5):**
   - `dspcapture` parks PRG word0 at `0x0A02_FF71` for the whole ~4 ms PRG load, then writes the **image's own first u32** to PRG word0 at the arm tick and appends the tail gate `0x0A02_FF70` at `prg_base[n_u32]`, so the staged image lands verbatim and runs exactly once per 44.1 kHz frame (`ctl20[4] = 0x0400_0000`). A 1,257-halfword image (1,235-hw kernel + preamble + marker) completes every frame: a `ld r7,[a000] ; st r7,[200a]` marker at the absolute end of the image publishes the injected sample every frame. Adding `0a02 ff71`/`0a02 ff70` bookends around the harness-preamble image changes nothing (they are not required).
   - The per-sample input feed works on **every** lane: with `n_in = 4`, all four `in_cells` receive their own `DPC[k]` value every frame, and the harness's RAW -> IEEE -> hardware RAW round-trip is exact for dyadic values (`0x28000000` = 0.5, `0x22000000` = 0.125, `0xA2000000` = -0.125).
   - Bank 2 (`4nnn`) delay window on DSP5 is fully usable standalone: `st r1,[401c]` commits, `ld r3,[401c]` in the same frame reads it back (store-to-load forward), and `ld r2,[4026]` sees shifted content, i.e. the per-tick `+1` window shift that the vendor's tap distances (`st [401c]` -> `ld [4026]`) rely on. It has **no ARM mirror**, so it must be cleared by DSP `st` bundles.
10. **Vendor ARM-poked PRG immediates make an un-poked vendor segment silent (live-verified, seg 1458 DSP5):** stock 1458 ships **48** 32-bit PRG immediates as ROM zeros (the ARM pokes the live coefficients at runtime) plus 3 real ROM literals (`-0.0964965818`, `-0.1176147459`, `0.585968018`). An un-poked `stock:1458` run is a silent, all-zero FX, so a `compare` against a port that declares non-zero `poked32` defaults is meaningless: seed both images with identical values, pairing the stock's ROM-zero slots to the port's `poked_relocations` by **`poked_id` (port declaration order)**, not by program order (the scheduler moves immediates). Refuse to run when the counts differ (`--seed-poked-auto`; `--poked-value` forces one value on every slot).
11. **Non-vacuity of a `compare` is per out-cell (harness-enforced):** a 0-mismatch run is only evidence if **every** probed out cell carries at least one non-zero word in **both** runs; any cell that is zero on both sides is an un-exercised path and `compare` exits 2 (`VACUOUS RUN ... probed out cell(s) stayed zero in both runs`). Related live facts: a 4-sample impulse through a loop gain of 0.25 decays below the SD31 RAW flush-to-zero floor before it reaches the deep tank taps (`4014..4069` = up to 85-sample taps), so long-latency feedback networks need a `--stimulus sustained`/`dc` drive; and Bank-0/Bank-1 cells auto-shift every tick, so a state cell that is never written reads 0 and a stored value appears at `addr+1` in the next frame (probe shift-adjacent pairs).
12. **A `compare` is only deterministic if the whole Bank-1 ring is cleared, not just the named cells (live-verified on DSP5, seg 1458):** `zero_dt_cells_on_dsp` used to clear all 2048 Bank-0 (`DTn0`) slots plus only the Bank-1 (`DTn1`) cells a program *names*. Because both rings auto-shift `+1` every 44.1 kHz tick, residue from an un-named offset walks into a named one, and the A and B sides of one `compare` start from *different* states (A starts from the previous invocation's B residue, B from that invocation's A residue). Live symptom: the identical seg-1458 command reported `MISMATCH sample=20 cell=0x03AC: A=0x00000000 vs B=0x2BFFFFCF` on one invocation and `0 mismatches` on the next. `zero_dt_cells_on_dsp` now clears all 2048 Bank-1 slots (`2000..27FF`) with the same 2-stores/cycle bundle program (~2,300 bundles ⇒ 4 frames), and two repeat runs of the same command are bit-identical. Treat a `compare` that changes across invocations as a state-leak bug, never as a port divergence.
13. **ARM single-cell reads of shifting cells are not evidence; relay through a fixed-phase cell and mind the 1-frame shift (live-verified on DSP5, seg 1458):** publishing internal values with an appended `ld r7,[src] ; st r7,[relay]` epilogue shows a value stored at `relay = X` arriving at `X+1` in the next frame, so a single-cell read of `X` is zero for a value stored at `X`. Reading a DT0/DT1 cell therefore only proves something about a cell the segment writes at a stable per-frame phase (e.g. `0x0352`, `0x0360`), and a cell written by the *last* bundle of a frame (`st r0,[200a] | st r4,[200b]`) is not visible at its own address at the `dspcapture` read phase. Any relay-based A/B must be validated for its own relay phase on both sides before being used as outlet evidence.

14. **`ymacd rD, rX, rY` is NOT an accumulator (live-verified DSP5, `tools/probe_r3_outgain.py` P4, 2026-12-16):** silicon computes `rD <- (+-rX)*(+-rY)` (**old rD discarded**) and **`rY <- rY + rD(new)`**; `rX` is untouched. Probe: feed `r0(acc)=0.25, r1(X)=0.5, r2(Y)=0.75` -> observed `r0=0.375` (=X*Y, acc gone), `r2=0.875` (=Y+X*Y); steady state `Y_{n+1} = Y_n + X*Y_n`. The `isa_bridge.toml` rule (`mnemonic="ymacd" -> op=mac`) and `interp.rs Op::Mac` (`rD += X*Y`) model it as an accumulator, so any eDSL `mac` the scheduler lowers to a `ymacd` mnemonic runs **unmodeled** on silicon (root cause of seg 1458 outlet divergence; sim stays green because it runs the accumulator law).
15. **Intra-bundle registers read PRE-BUNDLE state: a RAW `mul|mul` chain must NEVER pack into one bundle (live-verified DSP5, seg 1458 cert, 2026-12-16; the original P3 reading is RETRACTED):** the earlier version of this law claimed FORWARD chaining from probe P3 (`1503 1402 0442`); hex re-read shows that bundle is a **parallel pair** (`mul r1, r4, r2 | mul r0, r4, r2` — both muls read r4/r2, no RAW edge), so P3 never demonstrated forwarding. Positive silicon evidence: with the scheduler packing a RAW `mul|mul` chain into one bundle, the seg 1458 cert outlet `0x200A` computed `0.25 = old_r3 * [c2cf]` (the PRE-bundle register value) every frame. Intra-bundle reads are snapshots, consistent with law 7. Consequence: both schedulers (ASAP/ALAP + CP-SAT Tier-2) enforce full `+1+latency` separation for RAW pairs inside `mul|mul` bundles; the old "forward" relaxation packed chains that silicon evaluates on stale inputs (root cause of the seg 1458 `0x200A`/`0x200B` divergence together with law 14).
16. **`bic` with immediate Y ignores rX entirely (live-verified DSP5, P2+P5, 2026-12-16):** for both the single-destination form (`bic r2, r0, #imm` = `0A04 ...imm`, P2, 5/5 seeds rX in {0,.25,.5,1,2}) and the 2-destination-class form (`bic r4, r3, #0.5` = `0A03 CE50 2800`, P5, 5/5 seeds), the result is `rD <- +-imm` (sign from imm bit 31) and **rX, rY-dest are untouched** — `rX` is a don't-care shadow per the isa.json variant note (`rD <- +-rY`, Y=imm). Consequence: every eDSL `Sig::bic(#imm)` (e.g. seg 1458's wet-selects `bic r2, r0, #0.5@2:32`, 15 emitted) computes a constant `+-imm`, so all sign-based gates (`wet < 0`-style select/collapse) are **dead** and wet gains pin to `+-imm` (observed: wet comb at 0.5 -> `0x03BC/BE` ~1e-7 vs stock -0.081..+3.68). A sign-select on this hardware cannot use `bic rD, rX, #imm`.

17. **MAC unit: the W field is a FACTOR of C, not an addend (live-verified DSP5, `tools/probe_l17_latency.py` P6, 2026-12-16; the earlier "latency 2" reading of this law is RETRACTED):** `mac_p1p2 rD, rX, rY, rW, rC, rZ` computes `rD <- rX*Y + rW*rC + rZ` — the isa.json string `rX + W + rC*Z` is refuted: P6 (`X=0.5, Y=0.25, W=-0.5, C=0.25, Z=0.5`) returned `+0.5 = 0.125 + (-0.5*0.25) + 0.5` on all 7 steady frames; the addend reading predicts `-0.25` (never observed). Corroboration: stock's allpass line `mac_p1p2 r0, r0, r3, -r1, r3, r1` becomes the textbook Schroeder allpass `(r0-r1)*r3 + r1` under this reading. Scheduler compensation: `isa_bridge.toml` marks the `mac_p1p2`-family rules `w_mul_c = true` and `sched_export::enumerate_mac_candidates` binds the swapped flat `(W, C, Z) = (Zt, Ct, Wt)` for a tree op `p1 + Wt + Ct*Zt`, so the emitted fields compute the tree exactly. The `mac_p1w*`/`mac_p1wc3` families keep addend semantics (their emitted words are cert-validated on outlets `0x2008/200A/200B`). Latency: P6's distance-1 `st r7, [0010]` saw the FRESH result, never the `bic #9.0` marker -> result consumable ONE cycle after issue; the `latency_cycles = 1` rule is removed. The pre-fix seg 1458 "phase-lag" signature (samples 3..21 ramp, cells `0x0352/0360/036E`) was the diffuser chain's **math** error (the port's own `mac_p1p2c3` emissions computed `imm*C + Z` instead of the intended `imm + C*Z`); the latency rule merely rescheduled fields and masked it. Related probes: bank-2 delay-window taps are consumable at distance 1 (`P7b`: `st r0, [4014]` -> `ld r4, [4018]` one frame later, fresh in the distance-1 store; the window tap pairing is `+4` (stock `4014->4018`, `4015->4019`) — a `+1` link (`4017->4018`) delivers nothing, so "bank-2 load latency 2" was a pairing artifact); bank-0 ring loads are fresh at distance 1 (`P8` control, and stock consumes its bank-2 loads at distance 1, `L24 -> L26`).

 18. **Ring-defuse: an in-frame `ld ring ; st IOMD` snapshot makes ring reads deterministic, but ONLY at frame-tail phase (live-verified DSP5, `tools/probe_ring_defuse.py` + `tools/probe_ring_defuse_iomd.py` P1/P2/P5i/P6i/P7i, 2026-12-17; implemented in `dsp_silicon_harness.py --defuse-ring`):** a ring-slot `ld` at a fixed **program** phase is deterministic (the image runs frame-locked), so a ring cell becomes reliably observable by snapshotting it inside the frame into a static, ARM-readable, DSP-writeable cell and reading the mirror. The sub-laws:
     - **Bank 5 (`DPC`) rejects DSP stores** (P2: `st r0,[a200]` reads all-zero forever); **Bank 3 (`IOMD0`, ISA `6000..60BF`, ARM `0x4113_C000` IEEE / `+0x2000` RAW) accepts DSP stores, is ARM-readable, and does not rotate** across ticks — the mirror sink (spare slots `0x60A0..` used by the harness; `6020/6021` stay the DAC path).
     - **Bank-3 write port = 1 store per cycle:** a 2-store bundle to IOMD drops **BOTH** stores (P5i: `st [60a0] | st [60a1]` -> both zero; singles commit). This is stricter than law 7's "banks 0/1/3/6 <= 2 writes" reading, which does not hold for Bank-3 writes.
     - **Frame phase is the whole law:** a mirror store landing **mid-frame** (occupancy ~630/710/960 cycles) races the `dspcapture` readout loop and diverges across runs (P6i: 3/3 runs differ); the same snapshot NOP-padded to land at **frame tail** (~870 cycles, and ~1010) is bit-identical 3/3 with a fixed 1-frame lag (P7i) — the same frame-tail phase that makes the vendor output-bundle stores `0x200A/200B` reproducible (law 13). The harness pads the epilogue to land at ≥850 cycles (`DEFUSE_TARGET_CYCLES = 864`), one `ld`+`st` per cell per cycle (bank-3 port), and drops the first `DEFUSE_WARMUP_FRAMES = 4` frames (the arm tick sits inside the capture loop's startup transient; without the trim a startup blip appears at samples 1–2 in ~1/3 of runs).
     - A defused read reports **what the program wrote at frame tail**, not what the ring rotated past an absolute address: under the 1458 DC-0.5 seeds, `0x036E/0x036F` defuse to a deterministic **0** while raw absolute reads show exponent-shifted relay content (8.5, 27.25 …) — that non-zero "content" was the rotating-phase artifact, the program's own store value is 0. `0x0352/0x0360` (stock L9/L10 input-matrix stores) defuse to a real non-zero 0.1875 trajectory, 64/64 frames.
     - Acceptance: `compare stock:1458 vs exported-identical-words` on the ring set with `--defuse-ring` → **0 mismatches, 3/3 runs** (was 1–4/run; baseline re-confirmed 2/run on 2026-12-17); self-test `tools/ring_defuse_selftest.py` asserts cross-run determinism + mirror non-vacuity. Control-A/B (Hard Rule 7): k845 recorded cert through the modified harness BIT-EXACT 3/3 with non-zero outlets.
     - Environment note (2026-12-17): the recorded 1458 outlet cert trajectories `0x200A/0x200B` read **0/0 in all frames on both sides on the unmodified f249f13 harness too** — the outlet observable is currently flat-zero on this device session (defuse proves it is the program's true frame-tail value, not a read phase); outlet A==B (0 mismatches) holds in every run. Re-check after a device power cycle before treating outlet content as cert evidence.

 19. **The bank-2 (4nnn) delay window shifts ONLY in the vendor delay-memory streamer state — mc1r1 boots leave it STATIC, which structurally zeroes seg 1458's wet path (live-verified DSP5, `tools/probe_wet_gain.py` P9/P10/P11/P12, 2026-12-17):** with the window fed every frame (`st r0,[4014] = st r0,[401a] = 0.5`) and the taps mapped to frame-tail IOMD mirrors (law 18 phase), the steady-state window reads **0.5 at offset +0 only** (the `st->ld` store-to-load forward, law 9) and **0 at every other tap** (offsets -12..-1, +1, +4, +6, +18, +85): the per-tick window shift that laws 9/17 measured on the Dec-16 device state is **absent** on every boot the rig can produce. Sub-laws:
      - **State, not scalar:** a 14-point grid of `--bank6-value`/`--poked-value` (0, 0.25, 0.5, 0.6, 0.75, 0.9, 1.0 on each axis, defused, 64 samples, dc) leaves `0x200A/0x200B` at **0/64 on both sides at every point** (dry `0x2008` 64/64 everywhere) — no seedable scalar energizes the wet path. Energy flow-localizes at the tap pairing: `0x0352` 64/64, `0x0358` 64/64 alive, `0x036E/036F/0x0370/0x03AC/0x03BC/0x03BD/0x03BE/0x200A/0x200B` **0/64**. Stock `st[4014] -> ld[4018]` delivers nothing, so pre-delay/diffuser/tanks never start, and the wet comb (`z <- [03bc]->[03bd]`, bank-0 ring) has no source: `wa, ca, fb[4068/4069]` all derive from tank taps / bank-2 taps, so `z = 0` for every seeding.
      - **Not recoverable by reset/clock/free-run (Manager-scoped 2026-12-17 — this is NOT "out-of-rig"):** law-4 slot-clock toggle (clear bit chan of `0x4110_0004`, restore, settle) -> static; **6 console reboots** (Core1 soft reset re-runs the BMC cold boot, BMC soft reset `0x4110_000C` + IDM/EDM RAM clears included) -> 0/6 boots with shift; physical power-cycle (prior session, n=1, cold boot verified by the
      `ver → up 19107ms` counter, post-cycle sweeps -> wet 0/0) -> static; free-run mode (`dsprun` `0x3000_0000`, mirrors read over the ARM view) -> static. The 44.1 kHz counter `0x4110_0030` ticks in every state; IDM/EDM monitors (`0x4110_0048`/`+0x58`) sit idle (delta 0).
      **Scope (Manager 2026-12-17): every one of these ran WITHOUT the ARM-side
      connect recipe.** They prove the state does not restore **spontaneously by
      restarting** (kills the passive fix); they say NOTHING about "reboot/connect
      applied on boot", which is untested. Dec-16 proves some device state does
      energize it. **Reboot is excluded as the fix.** What is NOT excluded, and is the documented energizer: the window is an **ARM-connected DMA window** — Vol. II ch. 4 §9.1 (measured 2026-10-16): "Only where the ARM connected the task's bank-2 window to the delay memory (master DSP4 global-delay slot 0xF7DC, window `4300`)"; Vol. II ch. 6: "the DMA window of the delay memory **where the ARM wired it** (§9.1)"; OS init helper `0x011123A2(dsp, bank, addr, mode)` writes `mode<<28 | bank<<24 | addr` (bank < 3, addr even). Reboots stay static because the mc1r1 bring-up never performs that ARM-side connect; the connect is ARM-register tooling on this rig, untried by us. (mutable_memory.md 2026-11-03: own `tapreq` at non-`0x0` is served **never** — only the program at `0x0` gets it — so the streamer must be the OS effect program (set 12, master B) tasked on the master, not our own tapreq.)
      - **Mechanism (Vol II ch. 6 §7.1):** bank 2 is the **DMA window of the delay memory**, "written by: the OS effect on master B, the slave's counter" — the vendor OS delay+reverb effect program (set 12, bank 2 `4001..402D`) streams the window; the mc1r1 bring-up never starts that streamer, so standalone boots get a static window. The Dec-16 wet signal rode a device state that had it. Consequence: **seg 1458's wet outlets `0x200A/0x200B` are structurally 0 under standalone operation** (fan-in: outlet = `z*[c2d0]*[c2cf]*[c2cd]`, `z` fed ONLY via the bank-2 tap chain), and any wet-path A/B on a static-window boot is **vacuous** (Rule 2); the energize recipe = ARM-side bank-2 window connect + the OS effect program (set 12, master B) tasked on the master: **not energized by any current rig mechanism (proven), NOT proven out-of-reach** (the ARM-side connect is documented precedent, untried by mc1r1; 2026-12-17).
      - **Energize campaign (2026-12-17, 11 runs: `probe_wet_connect.py` E1/E2/E4/E5/E6/M1/M2/M3, `probe_wet_m4_bisect.py` M4×4, `probe_wet_w1_sendreturn.py`, `probe_wet_w2_task.py`) — Manager scope: tooling-blocked, NOT out-of-rig:** every ARM-side lever leaves wet 0: connect modes 2/3 @addr 324, §9.1 base/tapreq programs, task masks (bits 0-6, prio 7), sys slot bits, set-12 knobs, send/return hammer (W1: ARM writes `0x200A=0.5` x240 free-run, return `0x200B` stays 0; master-B mailbox reads 0), staged master-B effect program (M3: `2000`->ring `4300`/base-324->`3a90` tapreq->`2001`). **Decisive (M4 bisection, V0 = M1-exact control): V0 is ZERO too** — M1's earlier "+4 master shift" was **phase luck, not reproducible**. Mechanism: **the live Core1 engine (mc1r1 firmware — our code, see BOOT.md; 17b's "vendor idm1" retracted) owns `+0x310`/`+0x318`/`sys+0x04`** (idle state `0x08`, mask drift `0x5F->0x1D->0x47->0x08`) and **rewrites ARM pokes within milliseconds** — external pokes to the master's run/slot registers are transient and cannot hold the connect.
- **Consequence / remaining lever:** since the *engine owns* that register set, the connect can only be made to hold by its OWNER. **Manager ruling FINAL (2026-12-17c; supersedes the 17b "vendor idm1 runs live" error): per `BOOT.md`, mc-101-boot loads MC-1R1 C0A to `0x6000_0000` and jumps to mc1r1 Core0→Core1 — the live engine is OUR firmware (mc1r1); `idm1`/App1/sdram1 are RE reference images, never runtime callees.** So the fix is to **implement** the bank-2 mode-2 connect + effect-program tasking **in the mc1r1 scheduler** (rig-engine tooling, permitted), using the vendor driver semantics (`SetExeMode 0x0112D9BC` asserts, `mode<<28|bank<<24|addr`, `SetDspFlag 0x0112C30A`, task bits `0x41104318+n*0x1000`) as the SPEC. Pokes under the scheduler loop are reclaimed by our own scheduler (M4) — implement in the loop. MC-101 has no master-B `0x0` set-12 program: the tapreq streamer = vendor effect programs **ids 807-825 (chan 4, slot 0x4020)**, to be tasked via the mc1r1 loader path. This remains a **bounded tooling capability to build, not an out-of-rig condition** (firmware change + debug-interface tooling; power-cycle recovery cheap, rig on-demand). Master-safety: foreign code at master B `0x0` historically hangs/switches off the master (EDMOWN/EDMENT); recovery = power-cycle.
       - **The energized streamer state is LIVE engine state: defused wet `0x200A/0x200B` is NON-REPRODUCIBLE stock-vs-stock (live-verified DSP5, `tools/probe_wet_svs_control.py` + `tools/probe_wet_fingerprint.py`, 2026-12-17, mask 0x04):** the first-ever energized stock-vs-stock control (`compare stock:1458 vs identical-words export`, digest-verified word-identical, seeds/flags of the recorded cert command, wet defused per law 18, 64 samples, x3, wet non-zero = Rule-2-valid) **diverges on wet in every run** (TOTAL 26/163/128) while the dry cells `0x2008/0352/0360` are **bit-exact in the same runs**. Signatures: (a) trajectories replay as a bounded **value family at +-1..2 sample phase offsets** across runs AND across the two sides of one compare (run2-A[s2] = run1-A[s0] = -4.1573; run2-B[0..63] = run3-A[0..63] offset 0 — two captures of the same live phase produce identical trajectories, so the observable IS deterministic in the engine state, just not seedable); (b) one side can read **all-zero wet** while the identical words on the other side read -1.7..-4.4 (streamer phase dropped inside the B capture); (c) every capture converges to the same comb steady state ~ -4.3677. Fingerprint correlation: task mask `sys+0x04 = 0x04` constant across all runs (necessary, NOT sufficient), ARM DT2 floats 0.0 (idle), **ring counter `0x4110_0030` free-runs between captures** (0x552E70 -> 0x4FCEE5 across the batch) and the wet start phase tracks it; P9 tap map `live` (engine delay content at taps, `4014->4018` pairing off) while wet flows, `static` after the state decayed (mid-session, natively: mask stayed 0x04, wet -> 0/0 both sides x3) — the energized regime self-decays and is engine-internal (M4), so it cannot be pinned between the two capture runs a `compare` performs. **P9 semantics (WET-OBS Phase 1, 2026-12-17): P9 "live" means WINDOW CONTENTS PRESENT, not streamer liveness** (residual 1458 window content reads live with wet 0/0: tap `4015=11.6875`); streamer liveness = wet-nz + DT2 non-zero + P9, all three. **Decay mechanism (Phase 0/1): rank-1 = OUR chan-6 park — `DspLoad` overwrites from word 0 and NOP-fills the entire master slot, destroying the resident streamer program permanently (`main.rs:424-427`); this also explains the stock control run-3 B-side mid-A/B dropout (the B-side load/park killed the streamer).** **Consequence (Rule 10): in the energized regime the wet outlets join the `0x0358` class = non-observable; a port-vs-stock wet A/B (Gate-4's 150/156/155) has ZERO discriminating power and a divergence there is a measurement confound, attributable to NEITHER the port source nor the compiler** (supporting static discriminator: the authored port chain and the emitted image carry the stock `0x200A` fan-in exactly — outlet `z*[c2d0]*[c2cf]*[c2cd]`, `z=[03bd]<-st[03bc]`, and all 86 bank-2 window refs (36 st + 50 ld, 4014..4069) set-identical to stock). A well-posed wet A/B requires pinning/snapshotting the streamer window state (capability ticket, same role `--defuse-ring` played for the ring: the defused READ is already deterministic — the non-reproducibility is in the consumed STATE, not the read).
- Related classification (Rule 10): defused reads of `0x0358` under uniform 0.5 seeds are **non-reproducible** (stock-vs-stock 62/64 mismatches: the unstable trajectory, 2.6->54, replays at +-1-2 frame lags); exclude from cert observables.
- **Scheduler servicing is master-program-driven (Phase 2, `7f3d7ab`/`3ddcf50`, 2026-12-17, silicon):** parked master (halted): `sys+0x04 = 0x6D` perfectly stable (50 ms x 100, 2 s x 30, zero movement); master running ANY program: `sys+0x04`/`+0x318` rotate at audio-scan rate. The vendor master id-3 (MC-101's only chan-6 program) IS the slot scheduler; `+0x318` is its live state - the real mechanism behind the native "mask walk". Connect/arms/knobs/hammer on an UNregistered id-3 rotate default tasks and never service a foreign tapreq/effect task: task registration is a Core1-OS protocol (`KernDataXfer` tail `0x01121F2C`, `DspFlagOrStore 0x0112C2F6`, `SetDspFlag 0x0112C30A`), not implemented by mc1r1 (Phase-2b: implement per spec + `DSP_FLAG_WORD` mirror `shared/src/sram.rs:111`).
- **Scan engine slot-table mechanics (Phase 2b/2c, `b5e3dc7`/`72c83f2`, 2026-12-17, silicon; SUPERSEDES the 2b "consumed-then-waiting" model, refuted by control):** the scan engine walks the slot table at word `0x2010`; overwriting that word with code STALLS it (`0x6D`) - V8's quiescence was a **stalled walk**, not "consumed-then-waiting-for-registration". Fresh run-resident id-3 with untouched tables idles at ctl `0x46` **stone-stable** = idle-WAIT (halt `+0x140 = 0xF000_0000`, `+0x31C = 0x0001_1102`); the audio-rate rotation seen in V4-V7 was **driven by our arms/knobs/hammer**, not by the table's NOPs. Service (window shift) requires **live `tapreq` traffic from a registered consumer task** - standalone consumer runs + arms + knobs + hammer never produce it. Verified mechanics stand: `0x4110_0004` republished by the running master program (re-assert arms per wave); slot content destroyed by later full-slot `dspload` (NOP fill) - load order = id-3 first, offset path second.
- **Task registration protocol = DIRECT WRITEs, no packet wire (Phase 2c spec `WET_TASKREG_SPEC.md`, targeted RE, 2026-12-17):** entry map `KernDataXfer_tail 0x01121F2C` (mask word -> per-slot `+0x318`), `SetDspFlag 0x0112C30A`/`SetExeMode 0x0112D9BC` (gate laws, enforced in mc1r1), `DspFlagOrStore 0x0112C2F6` (mirror `g_dwDspFlagWordBA0 -> 0x4110_0004`), `ChangeDspMemoryAdrs` family = payload builder; 16-byte segment descriptors `{dsp_word_addr, seg_off, seg_idx, len, shift, float_flag, seg_slot}` with segment-table translation under busy guards `g_abDspProgBusyWdBB0[0/1]`; staging SRAM block `0x2008_5B90..5BB1` fully mapped (`DSP_LIST_CTL/STATE/INIT_CNT/FLAG_WORD/PROG_BUSY`); `obj[+4]` = slot, `obj[+0x30]` = live mask. mc1r1 covers EVERY protocol write (measured). Open item: the vendor write-sequence leaving a SERVICEABLE tapreq pair (morning latched regime) dispatches through `KernelCtlMailboxCmdVen` mailbox bodies (vtbl-addressed, no static xrefs) - bounded closure = xrefs INTO the mapped callees + vtbl census targets (Phase-2c.5), NOT general OS decompilation (fence).

### Wave-ROM, Wave-RAM, and Delay Memory (IDM / EDM)
1. **256 MiB External Wave ROM (hardware-verified live, `idm1 0x0113_0DD8`):**
   - Shared identically between MC-101 and MC-707 (16 × 16 MiB banks, `ITGR7 WRom00v100..WRom15v100`).
   - **Direct CPU read port:** write 32-bit even byte address to `0x4110_00E0`, write `0` to `0x4110_00E8` to trigger read, spin until `0x4110_00E4` bit 31 clears, read 16-bit halfword from `0x4110_00E8 & 0xFFFF`.
   - **Hardware PCM Wave Generator (`0x4118_4000` / `0x411C_0000` / `0x411C_C000`, 100% hardware-verified audibly on MC-101):**
     - **Verified Wave-Bus physical address map (`0x4110_00E0` & `0x4118_4004`):**
       - `0x0000_0000..0x03FF_FFFF` (64 MiB, CS0): **External Wave RAM (ERAM)** — writable SDRAM for user samples & delay lines (uninitialized at power-on).
       - `0x1000_0000..0x13FF_FFFF` (64 MiB, CS1): **`"RolandPCM-EX      1.0009"`** (Wave ROM partition 1).
       - `0x1400_0000..0x17FF_FFFF` (64 MiB, CS1): **`"RolandPCMX        1.0001"`** (`wpf_muse_cmn.bin`, 4 × 16 MiB banks: `0x1400_0000`, `0x1500_0000`, `0x1600_0000`, `0x1700_0000`).
     - **End-to-end verified signal chain:**
       ```text
       Wave ROM (0x1400_0000+ RolandPCMX) -> Hardware PCM Wave Generator (0x4118_4000 / 0x411C_C000 / 0x411C_0000)
         -> MXM0M[slot] (0x411D_0000 + slot*4, DSP0 bank 4 ISA 8000+slot)
         -> DSP0 (Z 8405) -> MXM2M[005] (0x4143_0014)
         -> DSP2 (Z 8405) -> MXM4M[005] (0x4163_0014)
         -> DSP4 -> IOMD0[6020..6021] (0x4113_C080/84) -> Stereo DAC
       ```
     - **Voice routing word (`0x411C_C00C`):** bits `17..8` select the `MXM0` output slot (`0x000..0x1FF`, e.g. `0x8001_FC00` → `MXM0M[0x1FC]` at `0x411D_07F0`, DSP0 ISA `81FC`). All Hardware PCM voices feed **`MXM0` (DSP0's input mixer)**!
     - **Verified pitch-rate format (`0x411C_C004`):** linear **4.28 fixed-point**, where **`0x1000_0000` = 1.0× playback speed** (~65.8 KB/s ≈ 44,100 Hz × 1.5 B/sample Roland compressed ROM; `0x0800_0000` = 0.5×, `0x0400_0000` = 0.25×, `0x0100_0000` = 0.0625×).
     - **Audible verification:** Played `wpf_muse_cmn.bin` Grand Piano E2 (`cmn[9]` @ `0x1400_0000`), G2 (`cmn[11]` @ `0x1500_0000`), and F3 (`cmn[21]` @ `0x1500_0000`) cleanly through `MXM0M[81FC]` → `DSP0` → `DSP2` → `DSP4` → `IOMD0[6020..6021]` → Stereo DAC!
     - **MINEFIELD — Out-of-range Wave-Bus addresses latch `0x4110_00E4`:** Passing an invalid/unmapped address to `0x4118_4004` (e.g. ARM SDRAM `0x6180_0000`) or using invalid `ctrl`/`loop == end` combinations latches the Wave-Bus controller (`0x4110_00E4 = 0xC000_0000`, `0x4110_00EC |= 0x0800_0000`) until a full power cycle.
2. **BMC IDM (Internal Delay Memory) & EDM / ERAM (External Delay Memory) (`idm1 0x0112_D6E2..0x0112_D950`):**
   - **Port A (IDM):** address `0x4110_0040`, read strobe `0x4110_0044 = 0xA000_0000`, data `0x4115_8000` (float) / `0x4115_8004` (fixed) / `0x4115_8008` (raw).
   - **Port B (EDM / ERAM):** address `0x4110_0050`, read strobe `0x4110_0054 = 0xA000_0000`, data `0x4115_8010` (float) / `0x4115_8014` (fixed) / `0x4115_8018` (raw).
   - **Note:** IDM and EDM addresses are **ring-indexed relative to a 44.1 kHz hardware counter** (decrementing every audio sample), and are read by BMC DSP microcode via bank 2 (`4000..5FFF`) `tapreq`.

---

## 4. Clean-Room Rust → BMC DSP Pipeline (`mc-1r1/dsp/` + `tools/build_dsp.py`)

**Hardware-verified live on MC-101:** BMC DSP kernels are authored in **plain `#![no_std]` Rust** (`mc-1r1/dsp/*.rs`) and compiled automatically by `mc-1r1/xtask` (`[1/6]`) into BMC DSP microcode arrays in `mc-1r1/core1/src/dsp_gen.rs`:

```text
mc-1r1/dsp/poly4_saw.rs  (plain #![no_std] Rust: structs, loops, f32 math, s1_wrap, dpc(slot))
  │  rustc --edition 2021 -O --emit=llvm-ir -C panic=abort
  ▼
LLVM IR (.ll)  (+ 2-line LLVM 20+ attribute normalizer + tiny S1_PARAM(dpc) shim)
  │  external/roland-plugout-reveng/sdk/s1cc/build/s1cc  (LLVM 19 range profiler + DAG lowerer)
  ▼
.s1k kernel  (asserts unity DPC4 scale s = 1.0; maps {P:dpc:k} -> A000+k, {S<k>} -> DT40, {OUT} -> 6020/6021)
  │  external/roland-plugout-reveng/asm/dspsched.py + asm.py
  ▼
mc-1r1/core1/src/dsp_gen.rs  (pub const POLY4_SAW_MICROCODE: [u16; 62] = [...]; // 13 VLIW insns, 124 B)
```

### Mandatory Workflow for New DSP Programs
1. Write a clean-room `#![no_std]` Rust DSP kernel in `mc-1r1/dsp/` using `dpc(slot)` (maps 1-to-1 to `DPC4[A000 + slot]` at `0x4112_4000 + 4 * slot`) and BMC intrinsics (`s1_wrap`, `s1_clamp`, `s1_tri`, `s1_exp2`, `s1_floor`, `s1_abs`, `s1_mac2`, `s1_sum3`, etc.).
2. Run `make -C mc-1r1` (or `python3 mc-1r1/tools/build_dsp.py --force`): `xtask` automatically compiles the Rust kernel through `s1cc` + `dspsched.py` + `asm.py`, asserts unity `DPC4` scaling (`1.0`), and regenerates `mc-1r1/core1/src/dsp_gen.rs`.
3. Optionally verify SNR against native Rust offline with `external/roland-plugout-reveng/sdk/s1cc/tools/s1check.py` (101.3 dB SNR verified on `poly4_saw.rs`).
4. Control at 1 kHz control rate from Core 1 M4F via `DPC4` (`0x4112_4000+`), with Core 0 driving Core 1 over Window B (`C0Cmd`).

### Division of Labor (M4F Core 1 vs BMC DSP4)
- **Core 1 M4F (control rate, 1 ms SysTick / Window B IPC):** Consume `C0Cmd` (`NoteOn`, `NoteOff`, `SetParam`, `SetTestTone`, etc.), run pure-Rust polyphonic voice allocator, ADSR envelopes, LFOs, modulation matrix, and write smoothed per-voice frequencies/gains/filter cutoffs to `DPC4` (`0x4112_4000+`).
- **BMC DSP4 (audio rate, 44.1 kHz, Rust-compiled microcode):** PolyBLEP/VA oscillators, resonant filters, chorus/delay/reverb MFX, stereo bus summing into `IOMD0[6020..6021]`.
- **Stage 5a (DONE):** Cold-boot audible BMC DSP4 audio on MC-101 headphones & line-out (`tone <hz|off>`).
- **Stage 5b (DONE — hardware-verified):** 4-voice polyphonic sawtooth oscillator authored in pure Rust ([dsp/poly4_saw.rs](../dsp/poly4_saw.rs) → 13 VLIW instructions / 62 halfwords = 124 B), compiled automatically by `xtask` and verified playing polyphonic chords on live MC-101 hardware.
- **Stage 5c (Next — local-agent tasks in `TASKS.md`):** Multi-voice polyphonic VA + filter + ADSR envelopes + Hardware PCM Wave Generator (`0x4118_4000`) drum/sample playback.

---

## 5. G8.3 Register, IPC & Kernel Substrate Closure (`VERIFIED` Census + `PROBED` Live)

- **`0x4003_1000` (was mislabeled PL080) — `VERIFIED` census (`ParamFreqCompute` `0x0112_27E0`, `DspBootKick`) + `PROBED`:**
  `0x4003_1030 = 1` is the Core B IPC mailbox kick (`0x4000_2030 = 1` for Core A); live `peek 40031000 8` reads `0000_0000` when idle. There is **no** PL080 DMA in the MC-101 audio path.
- **PCM Hardware Voice Triad (`0x1FC + lane`) — `VERIFIED` census (`PatchDspProgLaneWrite` `0x0110_A106`, `VoiceLaneCtlValidSet` `0x0111_19DC`):**
  - Param/Env lane `0x411C_C000 + idx * 0x20`: `+0x04 = pitch_4_28`, `+0x0C = 0x8001_FC00`, `+0x10 = gain_q31`, `+0x18 = aux`, `+0x1C = 0x1000_0000`.
  - Mail/Wave-Bus lane `0x4118_4000 + idx * 0x20`: `+0x00 = ctrl | 0x800`, `+0x04 = start_addr`, `+0x08 = loop_start`, `+0x0C = end_addr`, `+0x1C = 0x1000_0000`.
  - Status/Trigger lane `0x411C_0000 + idx * 4`: `0x8400_0000` triggers; kill sets bit 24 (`| 0x0100_0000`) and updates decay `(w & 0xFF81_FFFF) + 0x0040_0000`.
- **DSP Program RAM & Window Map (`g_adDspWinBaseTab @ 0x0113_8184`, `WriteDspProgAllImpl` `0x0112_EAA2`, `StackWriteDspProg` `0x0112_C3D2`) — `VERIFIED` census + `PROBED`:**
  - Program RAM windows (`+0x100_0000` stride for `0..5`, `DSPM` at `0x4126_0000`): `0x4148_0000, 0x4158_0000, 0x4168_0000, 0x4178_0000, 0x4188_0000, 0x4198_0000, 0x4126_0000`.
  - `g_adDspWinBaseTab` DRAM-IO PROG bases: `0x4154_0000, 0x4164_0000, 0x4174_0000, 0x4184_0000, 0x4194_0000, 0x4144_4000` (`PROBED` `0x4110_4000..403C` and `0x4110_8000..803C` read `0x0000_0084` when idle).
  - NOP instruction word: `0x807F_FFFF` (`FillDspProgNopImpl` `0x0112_F2FA`).
  - `sdram1.bin` contains **108 `mode=0` `ProgListPkt` packets** (**1,567 unique segments**, `0x6108_A510..0x612A_8514`, 832,053 halfwords) + **88 `mode=1` DRAM-IO packets** (`tools/extract_dsp_progs.py`).
- **DIN-MIDI UART Decision — `VERIFIED`:** Core 0 SCI Ch 6 (`0x4002_3000`, 31,250 baud) is the sole active DIN-MIDI TX/RX path (`core0/src/midi_din.rs`); Core 1 Ch 10 (`0x4005_6000`) is unused on MC-101 hardware.

# Audio Bring-Up & Clean-Room BMC DSP Spec (Phase 5)

**Scope:** Stage 5a (pure Cortex-M4F audio output on Core 1) and Stage 5b (clean-room BMC DSP microcode via `external/roland-plugout-reveng/`).
**Hardware truth sources:** `docs/mc101_core1_structural_map.md` §3.1, `docs/mmio_register_map.md` §11–14, §19, §21–22, `mc-1r1/shared/src/mmio/{audio_router,audio_rings,dram_io,doorbell}.rs`, and `external/roland-plugout-reveng/docs/`.

---

## 1. Stage 5a: Pure Cortex-M4F Audio Bring-Up

**Goal:** Output a clean, verified 440 Hz stereo sine wave from Core 1's Cortex-M4F onto the MC-101's physical headphone/line outputs — with **zero** BMC DSP microcode involved yet. This de-risks clocks, crossbar routing, codec init, and PL080 DMA before touching DSP microcode.

### 1.1 Hardware Blocks & Verified Registers

1. **Audio Crossbar (`0x4002_64xx..0x4002_67xx`) — already encoded in `shared/src/mmio/audio_router.rs`:**
   - **Core 0 side (boot init):**
     - `WAVE1_CLEAR_BITS`: clear `0x4002_6228` bit 0 (bit-band `0x424C_4500`).
     - `WAVE1_WRITES`: `0x4002_6660 = 0x800` (downmix L/R), `0x4002_6684/6678/666C = 0xC01`, `0x4002_6668 = 0xC02`.
     - `WAVE2_ENABLE_BITS` (23 bit-band enables) + `WAVE2_WRITES`.
     - **Minefield:** NEVER touch `0x4002_6468` or `0x4002_646C` (poweroff-adjacent).
   - **Core 1 side (audio init):**
     - `C1_ROUTER_WRITES`: `0x4002_6454/6450 = 0xC01`; codec mailbox `0x4002_6CEC = 0`, `0x4002_6CE8 = 0`, `0x4002_6D00 = 1`; `0x4002_6660/6664 = 0xC02`, `0x4002_666C/6678 = 0x801`.
     - `BMC_SETUP_WRITES` (84 route-cell writes) + `BMC_INIT_WRITES` (30 ERAM/DAC/ring writes).

2. **Hardware Audio Codec (DAC/ADC):**
   - `CODEC_INIT_PAIRS` in `shared/src/mmio/audio_router.rs` — 15 `(reg, val)` pairs sent **twice** (30 writes) over Core 1's serial channel 1 (`chan_lane_cell(1) = 0x4005_6400`, busy flag `cell[+4] & 3`):
     `(0x01,0x00), (0x01,0x80), (0x07,0x8A), (0x08,0x00), (0x09,0xF0), (0x0F,0x00), (0x10,0x00), (0x13,0x07), (0x16,0x07), (0x29,0xA2), (0x2B,0x00), (0x25,0xC0), (0x2F,0x80), (0x40,0x80), (0x33,0x0D)`.

3. **PL080 Audio DMAC (`0x4003_1000`):**
   - Base: `0x4003_1000`. Global config / raw IRQ enable at `+0x30`.
   - Channel `n` register block: `0x4003_1100 + n * 0x20` (5-word descriptor: `+0x00` SrcAddr, `+0x04` DstAddr, `+0x08` LLI, `+0x0C` Control, `+0x10` Config; active bit = `[ch + 0x10] & 1`).
   - Core 1 NVIC completion IRQs (from `idm1.bin` vector table): `IRQ 18` (`0x0112_C049` DMA callback dispatch), `IRQ 21` (`0x0110_0FE7`), `IRQ 22` (`0x0110_0EE5`).
   - **Pre-PoC verification item:** Disassemble `0x6100_1600..0x6100_1882` (in `sdram1.bin`) and `0x0112_2800` / `0x0112_C000` (in `idm1.bin`) with Capstone to extract the exact PL080 channel number, peripheral FIFO destination address, sample format (24-bit in 32-bit word vs 16-bit), sample rate (44.1 kHz vs 48 kHz), and LLI ping-pong buffer size.

4. **Audio HW Rings (`0xE004_3000`, `shared/src/mmio/audio_rings.rs`):**
   - `HEARTBEAT` (`+0x04`), `SAMPLE_RING` (`0xE004_3038`, 64 entries), `HW_RING` (`0xE004_3138`, 64 entries).

### 1.2 Stage 5a Software Architecture (Core 1)

```
Core 1 SRAM1 (0x2002_0000..0x2008_0000)
├── AUDIO_BUF_A: [i32; FRAMES * CHANNELS]   <-- PL080 LLI 0
├── AUDIO_BUF_B: [i32; FRAMES * CHANNELS]   <-- PL080 LLI 1
└── AudioEngine (M4F)
    ├── PL080 IRQ handler: swap active buffer flag, wake render loop
    ├── TestTone (440 Hz phase accumulator)
    └── SynthEngine (voices, envelopes, LFOs, mixer -> fills inactive buffer)
```

### 1.3 Stage 5a Acceptance Criteria
- [ ] Capstone-verified PL080 channel number, FIFO address, sample format, and frame size documented in `core1/src/audio_dma.rs`.
- [ ] `core1` outputs a steady 440 Hz stereo sine wave on physical MC-101 headphones/line-out without clicks or DMA underruns.
- [ ] Core 0 console command (over Window B `C0Cmd::SetTestTone`) toggles frequency/gain live and reads back Core 1 `C1Event::Heartbeat` + `C1Event::Meters` on Window A.

---

## 2. Stage 5b: Clean-Room BMC DSP Engine (`external/roland-plugout-reveng/`)

**Goal:** Offload heavy per-sample synthesis & effects (multi-oscillator VA, resonant filters, chorus/reverb/delay, MFX) to the BMC's dedicated DSP core using clean-room microcode built and verified offline.

### 2.1 Offline Toolchain & Verification Loop

Everything lives in `external/roland-plugout-reveng/`:
- **C/C++ → BMC DSP compiler:** `sdk/s1cc` (LLVM-19 backend + `s1dsp.h` SDK header).
- **Assembler & Scheduler:** `asm/` (`dspsched.py`, `s1rules.py`, `tools/check_optimized.py`).
- **Bit-Exact C Emulator:** `examples/from_scratch/emu/` (`cchain.py` / `dspcore.*`, ~3.5× real-time).
- **Reference Designs:** `docs/vol2_dsp_core_isa/`, `docs/vol5_toolchain_compiler_sdk/`, `docs/vol6_reference_designs_applications/` (including Mutable Instruments ports `sdk/mport` and wavetable engines).

**Mandatory workflow for every DSP program:**
1. Write clean-room C (`s1dsp.h`) or DSP assembly in `mc-1r1/dsp/`.
2. Compile with `s1cc` / `asm/` and verify bit-exactness against a native reference (`s1cc check` / emulator WAV output).
3. Embed the verified microcode blob (or load from SD via `C0Cmd::LoadDspProg`) into Core 1.

### 2.2 Core 1 Hardware DSP Driver Boundaries

Already mapped in `mc-1r1/shared/src/mmio/` and `sram.rs` (Capstone-verified):
- **DRAM-IO Program/Page Loader:** `0x4144_0000` (`shared/src/mmio/dram_io.rs`).
- **DSP Lane Windows:** `0x4118_4000`, `0x411C_0000`, `0x411C_C000` (parameter/coefficient/state writes).
- **DSP Slot Window:** `0x4128_0000` (CH5 slot dispatch).
- **DSP Doorbell Cells:** `0x4110_23xx` (`shared/src/mmio/doorbell.rs`).
- **DSP State Cells (Core 1 SRAM):** `0x2008_5B84..0x2008_5BB0` (`shared/src/sram.rs`, `DSP_ACK_WORD = 0x2008_5B9C`).
- **Wave RAM:** `0x6180_0000..0x61FF_FFFF` (8 MiB, populated from QSPI1 `RPG69_C1C` or SD WAV samples).

### 2.3 Clean Division of Labor (M4F vs BMC DSP)
- **Core 1 M4F runs (control rate, per-block):** IPC command consumption, polyphonic voice allocation/stealing, ADSR envelopes, LFOs, modulation matrix, wave-RAM sample management, and writing smoothed coefficients into DSP lane windows.
- **BMC DSP runs (audio rate, per-sample):** Band-limited oscillators / wavetable interpolation, resonant filters, distortion/EQ, chorus/delay/reverb MFX, and stereo summing.

### 2.4 Stage 5b Acceptance Criteria
- [ ] Trivial clean-room DSP program (pass-through + stereo gain or 440 Hz sawtooth) passes bit-exact emulator check in `external/roland-plugout-reveng/`.
- [ ] Core 1 loads the microcode via `dram_io.rs`, updates gain/frequency live via DSP lane windows, and produces verified audio on hardware.
- [ ] Polyphonic 4-track synth voice + basic MFX running within Core 1 WCET and DSP cycle budget.

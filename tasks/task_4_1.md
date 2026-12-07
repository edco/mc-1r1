# Task 4.1 — ZEN-Core Core 1 & Multi-DSP Runtime Harness (`DSP0..DSP5` / `DSPM`)

- **Files:** `mc-1r1/core1/src/main.rs`, `mc-1r1/core1/src/dsp_runtime.rs` (replaces `audio_poc.rs`), `mc-1r1/core1/src/dsp_gen.rs`, `mc-1r1/shared/src/mmio/dram_io.rs`, `mc-1r1/dsp/*.rs`, `mc-1r1/tools/build_dsp.py`
- **Depends on:** Task 1.4 (`C0Cmd` / `C1Event` IPC contract)
- **Vendor Oracle:** `Core1BootInit` (`0x0110_1A1A`), `Core1DevRegSetup` (`0x6103_238C`), `DspBootKick` (`0x0112_27E0`), `StackWriteDramIOProg` (`0x0112_C7B4`), `SetDramIOProgPage` (`0x0112_CCEE`), `TriggerDramIOProgPage` (`0x0112_CD62`), `WriteDspCoefFloatWithEnv` (`0x0112_D2CC`), `WriteDspCoefFloatWithoutEnv` (`0x0112_D35E`), `StopEnv` (`0x0112_D528`), `DspEnvQueueInit` (`0x0112_2BB4`)
- **Reference Specs:** `mc-1r1/docs/AUDIO_AND_DSP.md`, `mc-101-re/docs/cross_core_protocol.md` (§5, §7), `roland-plugout-reveng/docs/vol1_system_architecture/bus_interconnect.md`, `roland-plugout-reveng/docs/vol2_dsp_core_isa/memory_banks_dma.md`

---

## Goal 1 — Production Multi-DSP Pipeline Allocation & Cold-Boot Bring-Up

### Vendor Ground Truth & Pitfalls
- **Fixed BMC inter-DSP topology (`bus_interconnect.md` §2, §4.3–4.7):** 6 DSPs in 3 pairs `(0,1)`, `(2,3)`, `(4,5)` plus `DSPM` (`0x4110_2000`), clocked at **44,100 Hz** (live-measured `0x4110_0030` = 44,112 Hz).
  - **Even chain:** `MXM0M` (`0x411D_0000`, Hardware PCM outputs) → `DSP0` (`Z 84nn`) → `DSP2` (`M 80nn` / `Z 84nn`) → `DSP4` (`M 80nn`) → `IOMD0[6020..6021]` (`0x4113_C080`/`84`, Stereo DAC).
  - **Odd chain:** `MXM1M` (`0x411D_8000`) → `DSP1` (`Z 84nn`) → `DSP3` (`O 82nn` / `Z 84nn`) → `DSP5` (`O 82nn`) → `DP45` pair mailbox (`A400..A403`, `0x4113_8000`) → `DSP4`.
  - **MXM latch law:** 1-sample latency, **no summing** (last write wins), **no retention** (must write every sample or reader sees `0`).
  - **IOMD ownership:** Only `DSP4`/`DSP5` may write `IOMD0` (`6000..60BF`); `DSP2`/`DSP3` own `IOMD1` (`60C0..60DF`); `DSP0`/`DSP1` own `IOMD2` (`60E0..60FF`).
  - **Bank 0 (`DTn0`) / Bank 1 (`DTn1`) ring law:** Every sample advances ring pointer by 1 (`st [S]` → read at `[S+1]` next sample). Never place fixed LUTs in Bank 0.
- **Cold-boot ordering (`AUDIO_AND_DSP.md` §2.2, `Core1DevRegSetup`):**
  1. Assert DAC reset (`0x424C_4500=0`) & analog mutes (`0x424C_4504=0`, `0x424C_4510=0`), apply `WAVE1`/`WAVE2`/`BMC_SETUP`/`BMC_INIT`, enable analog rail (`0x4002_6458=0x800`, `0x424C_4050=0`), set `0x4002_6000 |= 0x0001_0131`.
  2. Reset BMC (`0x4110_000C=0x8000_0000`), clear IDM (`+0x54=0xC002_0000`) & EDM (`+0x44=0xC080_0000`), configure DAI (`+0x110=0x9C00_2020` when `0x424C_40D8 != 0`), init page maps (`+0x20..+0x3C`, `+0x100..+0x140`, `+0x200..+0x240`) on **all 6 DSPs** (`0x4110_4000 + n*0x1000`), write `Core1CfgBlkStore` (`+0xC0..+0xF0`), FIR unity impulses (`0x4115_21C0`, `0x4115_3380 = 0x7FFF_0000`), audio gate (`0x4005_4028 |= 0x80`).
  3. **Pitfall:** Clock all DSPs (`0x4110_0004 = 0x2700_7FFF` + 2 ms wait) **before** writing `PRG0..PRG5` (`0x4146_0000 + n*0x10_0000`) — unclocked PRG RAM silently drops writes. Pack 16-bit halfwords **high-halfword first**: `(w[2i] << 16) | w[2i+1]`.
  4. Start each active DSP in standalone run mode (`ctl + 0x310 = 0x3000_0000`; never `0x3200_0000` standalone), then pop-free unmute delays (`200 ms` → `0x424C_4500=1` → `100 ms` → `0x424C_4504=1` → `10 ms` → `0x424C_4510=1`).
- **Minefields:** Never call `C1_ROUTER_WRITES` / `CODEC_INIT_PAIRS`; never write `0x4002_6468`/`646C`, `0x4002_6688`/`66BC`, `0x4002_6A3C`, or `0x424C_405C`/`4060`.
- **USB stem `IOMD0` slot map (verified from `sdram1` DSP4 output microcode `0x610B_58D0..0x610B_594A`):** `IOMD0[6020..6021]` = Stereo Analog DAC L/R (`DSP_SYS + 0x110`); `IOMD0[6080..6081]`, `IOMD0[6090..6091]`, and `IOMD0[60A0..60A1]` = 3 stereo DAI bridge pairs (`DSP_SYS + 0x104 = 0x3800_8200`, `DSP_SYS + 0x10C = 0x3800_8000`) connected to the Task 6.1 USB Audio bridge (`0x4008_0800`/`0x4008_0900`).

### Rust Design
- **Production multi-DSP role split:**
  - `DSP0` / `DSP1`: Voice synthesis (Hardware PCM ingest from `MXM0M`/`MXM1M` + VA/SuperSAW/Noise oscillators, Task 4.2) → `MXM Z`.
  - `DSP2` / `DSP3`: Per-voice TVF/VCF filters, Partial Structures (`SYNC`/`RING`/`XMOD`), per-partial 3-band EQ, 6-bus Drum Compressor (Tasks 4.3–4.4) → `MXM Z`.
  - `DSP4`: Track Mixer (`0..NUM_TRACKS`), Send Chorus/Delay & Reverb returns, Total FX (5-band Master EQ + 3-band Master Comp), Metronome mix → `IOMD0[6020..6021]` (Tasks 4.4, 4.6).
  - `DSP5`: Tone/Track MFX hot-swappable segment host → `DP45` (`A400..A403`) → `DSP4` (Task 4.6).
  - `DSPM` (`0x4110_2000`): Kept permanently halted (`0x4110_2310 = 0x2000_0000`) — vendor `KernDataXfer01121eac` (`0x0112_1EAC`) uses `DSPM` for vendor MTCB/doorbell plumbing, which is unnecessary for `mc-1r1`'s standalone `DSP0..DSP5` (`MXM` + `DP45`) chain.
- Replace `audio_poc.rs` lazy init with `core1/src/dsp_runtime.rs`:
  - `pub unsafe fn cold_boot_init() -> DspRuntime` called unconditionally in `sdram1_entry` before entering the main loop (while `CORE1_DSP_READY_FLAG = 1` still publishes promptly; keep mute-settle delays non-blocking or staged via SysTick if Core 0 waits on `CORE1_DSP_READY_FLAG`).
  - `pub fn load_prg(dsp: u8, word_offset: usize, halfwords: &[u16])` (halts `dsp`, writes packed big-endian halfwords, leaves halted until `start_dsp(dsp)`).
- Generalize `mc-1r1/tools/build_dsp.py` to compile a manifest of kernels (`dsp/dsp0_osc.rs`, `dsp/dsp2_filt.rs`, `dsp/dsp4_mix.rs`, `dsp/dsp5_mfx.rs`, plus `dsp/poly4_saw.rs` test kernel) with per-kernel `{IN:mxm:k}` / `{OUT:mxm:k}` / `{OUT:iomd:k}` / `{P:dpc:k}` / `{P:env:k}` placeholder maps into `core1/src/dsp_gen.rs`.

---

## Goal 2 — Clean-Room `CBmcDspDrv` Segment Loader & Hardware-Ramped Coefficient Writes

### Vendor Ground Truth & Pitfalls
- **Verified live Ghidra tables (`0x0113_8180..0x0113_82CF` — CRITICAL STRIDE FIXES):**
  - `g_adDspDramIo1BaseTab180` (`0x0113_8180`): **`0x4144_0000 + chan * 0x10_0000`** (`chan <= 5`, **1 MiB stride**! Note existing `shared/src/mmio/dram_io.rs` erroneously has `0x1_0000` stride for `dram_io1`/`dram_io2` — MUST fix!).
  - `g_adDspDramIo2BaseTab198` (`0x0113_8198`): **`0x4144_4000 + chan * 0x10_0000`** (1 MiB stride).
  - `g_adDspDramIo3/4BaseTab` (`0x0113_81B0`/`C8`): `0x4144_8000` / `0x4144_C000 + chan * 0x10_0000`.
  - `g_adDspPageCtlRegTab234` (`0x0113_8234`): **`0x4110_4200 + chan * 0x1000`** (`chan <= 5`, **4 KiB stride** — matches `DSP4_CTL + 0x200`).
  - `g_adDspCoefSlotTab2A0` (`0x0113_82A0`): **`0x414A_0000 + chan * 0x10_0000`** (1 MiB stride, `0x10` B/slot).
  - `g_adDspCoefCntTab2B8` (`0x0113_82B8`): slot counts `[0x800, 0x800, 0x400, 0x400, 0x400, 0x400]` for `DSP0..DSP5`.
- **`StackWriteDramIOProg` (`0x0112_C7B4`):** Gates `chan <= 5` and `(raw_addr | byte_len) & 7 == 0` (**8-byte aligned**). Writes to `(area2 ? tab2 : tab1)[chan] + raw_addr`. For clean-room Core 1, direct 32-bit volatile copy (like vendor `< 0x40` path) avoids needing the vendor `0x4003_1120` descriptor-list DMA IRQ (`IRQ 18`) unless bulk hot-swap throughput requires it. DRAM-IO NOP word = `0` (whereas `PRG` NOP = `0x0001_0001`).
- **`SetDramIOProgPage` (`0x0112_CCEE`) & `TriggerDramIOProgPage` (`0x0112_CD62`):**
  - Gates: `chan <= 5`, `(page_off & 0x3FF) == 0`, `page_off <= 0x2FFF`, `(page_wd & 0x3FF) == 0`, `page_wd <= 0x2FFF` (12 × 1 KiB pages).
  - Store: `*(0x4110_4200 + chan * 0x1000 + (page_off >> 10) * 4) = page_wd | 0x8000_0000`.
  - Trigger: `*(0x4110_4240 + chan * 0x1000) = (if trig8 { 8 } else { 2 }) << 28` (atomic page flip on next sample boundary).
- **Hardware-ramped `ENVn` Bank 6 (`C000+`) writes (`WriteDspCoefFloatWithEnv` `0x0112_D2CC`):**
  - Slot base: `slot = 0x414A_0000 + chan * 0x10_0000 + idx * 0x10` (`idx < cnt[chan]`, `env_tc <= 0xF`, `ref_type <= 8`).
  - Ramped write order: `slot[+0x08] = (ref_type << 28) | (ack_clr << 24) | ((env_tc & 0xF) << 20) | 0x0800_0000`; then `slot[+0x0C] = val_f32`.
  - Immediate write (`WriteDspCoefFloatWithoutEnv` `0x0112_D35E`): `slot[+0x08]=0x8000_0000`, `slot[+0x0C]=0.0`, `slot[+0x04]=0.0`, `slot[+0x00]=val`, `slot[+0x08]=(ref_type<<28)|0x0C00_0000`, `slot[+0x0C]=val`.
  - Stop ramp (`StopEnv` `0x0112_D528`): `slot[+0x08]=0x8000_0000`; `slot[+0x0C]=slot[+0x00]`.
  - Unramped Bank 5 (`DPCn`, `A000..A3FF`): direct IEEE-754 write at `0x4111_4000 + chan * 0x4000 + slot * 4`.
  - **`ENVn` hardware ramp curve (`env_tc = 0..15`, verified in `roland-plugout-reveng/examples/system_1_ramp/README.md` §3):** Linear ramp independent of amplitude distance, stepping every `32` samples (`3 kHz` at 96 kHz; `1378.125 Hz` at 44.1 kHz, scaling durations by `96 / 44.1 ≈ 2.177×`). Measured durations at 96 kHz for `env_tc = 0..15`: `[3.98, 8.13, 12.20, 16.25, 20.08, 24.38, 28.43, 32.50, 35.91, 40.14, 48.77, 56.84, 64.96, 71.81, 80.25, 97.44]` ms (≈ `8.7 .. 212 ms` at 44.1 kHz; increment steps `+C * 2048 = [172, 84, 56, 42, 34, 28, 24, 21, 19, 17, 14, 12, 10.5, 9.5, 8.5, 7]`). Use `env_tc = 0..2` (~9–27 ms @ 44.1 kHz) for smooth click-free parameter updates.

### Rust Design
- Fix `DRAM_IO_CHAN_STRIDE` (`0x10_0000`) in `shared/src/mmio/dram_io.rs` and add pure host-tested address/gate helpers:
  - `pub const fn page_ctl_reg(chan: usize, page_off: u32) -> Option<usize>`
  - `pub const fn env_slot_addr(chan: usize, idx: u32) -> Option<usize>`
  - `pub const fn dpc_ieee_addr(chan: usize, slot: u32) -> Option<usize>`
  - `pub fn build_env_ctl(ref_type: u8, ack_clr: bool, env_tc: u8) -> Option<u32>`
- Core 1 `DspDriver` wrapper (`core1/src/dsp_runtime.rs`):
  - `write_dram_io_prog(chan, raw_addr, words, area2)`, `set_dram_io_page(chan, page_off, page_wd)`, `trigger_dram_io_page(chan, trig8)`.
  - `write_coef_env(chan, idx, val, env_tc, ref_type)`, `write_coef_immediate(chan, idx, val, ref_type)`, `stop_coef_env(chan, idx)`, `write_dpc(chan, slot, val)`.

---

## Goal 3 — Core 1 1 kHz Control Tick & Window B Command Dispatch

### Vendor Ground Truth & Pitfalls
- **1 kHz SysTick (`Core1BootInit` `0x0110_1A48`, `core1/src/main.rs`):** `SYSTICK_LOAD = (CORE1_TICK_RATE / 1000) - 1`, `SHPR3 = 0x20`, `SYSTICK_CTRL = 7`; `SysTick_Handler` increments `sram::IPC_STATE_WORD` (`0x2008_00D4`).
- **SPSC IPC (`shared/src/ipc.rs`):** Window B (`0x4004_8128`) = C0 → C1 (`C0Cmd`), Window A (`0x4004_8000`) = C1 → C0 (`C1Event`). Must execute `dsb()` around shared-SDRAM staging reads (e.g., `LoadTone`/`LoadKit`/`LoadDspProg`).
- **Pitfall:** Running `init_audio_and_dsp()` lazily on first `NoteOn`/`SetTestTone` causes a 310+ ms stall during performance and blocks Window B draining. Cold-boot init removes this completely.
- **Keep `audio_rings::heartbeat_kick()`** every tick so Core 0 health checks remain satisfied.

### Rust Design
- Restructure `sdram1_entry` in `core1/src/main.rs`:
  1. Call `dsp_runtime::cold_boot_init()` once at boot, load baseline passthrough/mix microcode on `DSP0`→`DSP2`→`DSP4`, unmute DAC silently.
  2. Track `last_tick = reg_read(sram::IPC_STATE_WORD)`. Main loop wakes from `wfi()`:
     - Drain all pending Window B `C0Cmd` records (`Ping`, `SetTestTone`, `NoteOn`, `NoteOff`, `AllNotesOff`, `ControlChange`, `PitchBend`, `SetParam`, `SetTrackMix`, `SetTransport`, `LoadTone`/`LoadKit`/`TriggerPcm`/`LooperCtl` from Task 1.4), returning `C1Event::CmdAck` on Window A.
     - On each 1 ms `IPC_STATE_WORD` advance: step `Engine::tick_1khz(&mut dsp_drv)` (envelopes, LFOs, parameter smoothing, voice timeouts), emit `C1Event::Heartbeat` every 50 ms with active voice count & worst-case tick cycles.
     - Keep `C0Cmd::SetTestTone` wired directly to a dedicated test oscillator slot on `DSP4` (or `DSP0`→`DSP2`→`DSP4` chain) for regression checks.

---

## Verification & Unit Tests
- **Host tests (`make -C mc-1r1 test`):**
  - `dram_io_addr_and_page_gates`: verify `dram_io1(0..=5)` = `0x4144_0000..0x4194_0000` (1 MiB stride), `page_ctl_reg(4, 0x800)` = `0x4110_8208`, reject `chan > 5`, unaligned offsets, and `page_off > 0x2FFF`.
  - `env_coef_slot_and_ctl_encoding`: verify `env_slot_addr(0, 0x7FF)` = `Some(0x414A_7FF0)`, `env_slot_addr(2, 0x400)` = `None`, `build_env_ctl(2, true, 0xF)` = `Some(0x29F0_0000)` (`(2 << 28) | (1 << 24) | (0xF << 20) | 0x0800_0000`), and verify `env_tc > 0xF` or `ref_type > 8` returns `None`.
  - `build_dsp.py` dry run: verify multi-kernel generation compiles cleanly and asserts unity `DPC` scale (`1.0`).
- **On-device verification (MC-101):**
  - Cold-boot deploy (`MC1R1.C0A` + `MC1R1.C1A`): zero audible pop on headphones/line-out at unmute.
  - CDC-ACM CLI `ping` returns `CmdAck(status=0)`; `tone 440` produces clean 440 Hz routed across `DSP0` → `MXM2M` → `DSP2` → `MXM4M` → `DSP4` → `IOMD0[6020..6021]`; `tone off` returns silence.
  - Ramp test: `write_coef_env(4, 0, 0.25, 0x8, 0)` audibly fades gain smoothly with zero zipper clicks.

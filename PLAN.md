# mc-1r1: Clean-Room Rust Firmware Plan for Roland MC-101

> **Doc note (2026-12-04):** this document absorbs the former `CODEGEN_PLAN.md`
> (the ROADMAP §4.5 codegen scoping document, ledger #726) — see §6–§9.
> One binding planning document lives here: architecture and compatibility
> contract (§1–§3.6), phase status (§4), gap ledger (§5), knowledge map (§6),
> per-phase sources (§7), working-method laws (§8), execution order (§9).

## 1. Objective & Compatibility Contract

`mc-1r1` is a Rust reimplementation of the two application firmware images for the Roland MC-101 (BMC / ESC2 dual-core ARM Cortex-M4 r0p1 SoC, `CPUID 0x410FC241`):

1. **Core 0 (`mc1r1-core0`)** — replaces `RPG69_C0A_up.bin` (`App1_Main`, host OS, UI, sequencer, MIDI, USB, SD card, Core 1 loader).
2. **Core 1 (`mc1r1-core1` + `mc1r1-core1-sdram`)** — replaces `RPG69_C1A_up.bin` (`idm1.bin` + `sdram1.bin`, real-time Zen-Core sound engine & DSP coprocessor).

**Interface Swap Goal:** Either core's Rust firmware must match the stock firmware's external and inter-core interfaces so that **either Core 0 or Core 1 can be swapped independently** with the stock v1.82 binary and the device continues to boot and function identically, with equal or better real-time performance.

**DESIGN LAW (read this before every ledger; it wins over anything below):**
**vendor fidelity ends at the wire.** The compatibility contract binds us
to the *observable interface*: registers, cell values, wire protocols,
container formats, timings, IRQ/stir semantics, boot sequence.
Everything *inside* that boundary — module structure, control flow,
object systems, data structures, function boundaries — is ours to design
in clean, modern, idiomatic Rust (Embassy tasks + `embassy-sync` /
IRQ-waker event primitives, typed enums, `Result`, data tables over
switchfests). The decompilation corpus, plates, and RE docs are the
**acceptance oracle** for behavior, never the blueprint for code shape:
transliterating vendor control flow, reproducing vendor object systems
(TCBs, relay/vtab chains, service families, mega-case dispatchers), or
mirroring vendor function boundaries in Rust is a **defect** even when
behavior matches. Any instruction in this file (or a §35-style mega-case
plate, census row, or "implement X exactly" note) that reads as a
directive to reproduce vendor structure must be read as pinning a wire
contract: extract the contract, design the Rust yourself, keep the
vendor shape as the test.

The RE corpus prerequisites are CLOSED (ROADMAP §4.1–§4.4, ledger #717–#725,
2026-12-04): 11,360 in-scope functions named/typed/plated, audit mean 93.98,
median 95. This is a documented project to consume, not an RE project to run
(§8 covers the narrow cases where an RE gap-probe band is still required).

---

## 2. Review of Existing Reverse-Engineering Documentation

Based on `docs/`, `8-track/8-TRACK.md`, and `tools/ghidra/worklog/` (12,392 functions in `all_fns.txt`; batches through #461 documented in `tools/ghidra/specs/` and `CHECKPOINT.md`), the following subsystems are already mapped:

### 2.1 Boot, Packaging & Memory Map (Verified)
- **Container Formats:**
  - `RPG69_C0A_up.bin`: 96-byte header (`App1_Main`, target `0x6000_0000`, Word 20 = payload IEEE CRC-32, Word 21 = `0x0000_0000` for unencrypted DMA load by `App0`/BootROM), payload, 64-byte footer (CRC-32 + 48-byte build tag). Repackaged by `tools/package_c0a_firmware.py`.
  - `RPG69_C1A_up.bin`: QSPI container (`"QSPI"` magic at `0x20`, 32-byte TOC entries for `idm1.bin` and `sdram1.bin`, `sum16le` per-file checksums, IEEE CRC-32 + 48-byte build tag). Repackaged by `8-track/tools/repack_qspi_container.py`.
- **Core 0 Entry & Memory:**
  - `App0` loads `App1_Main` into SDRAM at `0x6000_0000` and jumps to `0x6000_0001` (Thumb).
  - Stock CRT0 (`ScatterLoadAndLaunchKernel` @ `0x6000_0040`) uses `DMAC0` (`0x4000_1000`) to relocate vector table + fast kernel to Core 0 ITCM (`0x0100_0000`, 512 KiB), sets `MSP = 0x0105_0800`, sets `SCB->VTOR = 0x0100_0000`, and jumps to `KernelMainEntry` (`0x0100_8F28`).
- **Core 1 Entry & Memory (Hardware-Verified):**
  - `RPG69_C1A_up.bin` has a 32-byte container header (`0x00..0x1F`) followed by the `"QSPI"` TOC at `+0x20`. All TOC `file_off` values (`0x1000` for `idm1.bin`, etc.) are **relative to `+0x20`**, so `App1` (`0x6009_A668`) reads from `file_off + 0x20`.
  - `idm1.bin` loads directly at `0x0110_0000` (256 KiB ITCM, locally aliased at `0x0000_0000`) with the Cortex-M4 vector table starting at `0x0110_0000` (`MSP = 0x200A_91C8`, `Reset` at `+0x04`).
  - `sdram1.bin` loads directly at `0x6100_0000` (entry code at `0x6100_0000`).
  - Core 1 `.data`/`.bss`/audio buffers live in shared System SRAM (`0x2002_0000..0x200A_9000`).
  - Chip 1 QSPI NOR Flash is accessed via `QSPI1` (`0x4003_2000`, bit-band `0x4264_0000`), not an AXI XIP window (`0x0C00_0000` is an SMC1 window onto SDRAM1).

### 2.2 RTOS, Peripherals & DSP (Partially to Well Documented)
- **Core 0 RTOS:** µT-Kernel 2.00.01 (`docs/core0_tkernel_boot_tree.md`) — 47-function boot tree, TCB/ready-queue/timer/semaphore/eventflag/mailbox/cyclic/alarm modules fully mapped.
- **DMA & Crypto & CRC:** `DMAC0` (`0x4000_1000`), `DMAC1` (`0x4003_0000`), `PL080 Audio DMAC` (`0x4003_1000`), `3DES` (`0x4002_0000`), `CRC32` (`0x4010_5000`).
- **Audio Crossbar & Streaming:** `0x4002_66xx` router slots, `0x4002_62xx` bitband enables, `0x4002_6688` / `0x4002_66BC` streaming DMA FIFOs (`8-track/8-TRACK.md`).
- **Core 1 DSP & Drivers:** `CBmcDspDrv` (`0x0112_C000..0x0112_D56B`), `Core1BootInit` (`0x0110_1A1A`), `KernelCtl` (`0x4110_0000`), `BMC DSP` (`0x4006_0000..0x4007_5000`).
- **IPC, Panel Link & Display (`mc-1r1/DISPLAY.md`):**
  - `0x0114_0000..0x0114_2000+` IPC mailbox SRAM, `0x60F0_0000`/`0x60F0_0004`/`0x60F0_0008` SDRAM anchor words, `0x2000_03E0` (`g_pIpcCore1AnchorPtr`), `0x0100_031C` (`g_pfnIpcMboxHandler = 0x0100_5DAC`), `0x4110_0000` (`KernelCtl`: `+0x34` busy, `+0x40` chan, `+0x50` ack, `+0x200` irq-mask mirror), `0x4112_2000` (`Periph12`).
  - **Core 1 Boot (Hardware-Verified):** Core 0 reads `idm1.bin` and `sdram1.bin` from Chip 1 QSPI NOR (`0x4003_2000`, pure-PIO `0x0B` Fast Read after enabling `*(0x4264_0000) = 1`) into `0x0110_0000` and `0x6100_0000`, then releases Core 1 from reset via `App1` ITCM0 kernel `0x0101_0E10` (`*(0x4005_1054) = 1`, `*(0x4005_1058) &= ~1`, pulse `*(0x4005_4028)` bit 0 low then high).
  - **16×2 LCD & Backlight (`mc-1r1/DISPLAY.md` §6 & §9, Hardware-Verified):** Driven directly from Core 0 via **Serial Channel 7 (`0x4002_2C00`)** + RS GPIO bit-band **`0x424C_4374`** (`0` = cmd, `1` = data) using an ST7032-compatible command set (`38 39 14 76 56 6B(200ms) 38 06 0C 38`, row0 `0x80` + 16B, row1 `0xC0` + 16B), with Ch7 clock `*(0x4002_9504) = 3`, Ch7 pinmux (`0x4002_656C..657C`), `desc[0] = 0x0147`, status poll bits 8/9 (`0x100`/`0x200`), and backlight pinmux `0x4002_676C = 0x806` + **`0x4002_5028`** (bits 1 & 5) + **`0x4002_5300`** (bit 1 = 0, bit 9 = 1 steady ON). (`g_abDispBuf0` `0x6096_2A34` is a separate 53×35 diagnostic grid.)

---

## 3. Workspace Structure

```
mc-1r1/
├── Cargo.toml              # Workspace (thumbv7em-none-eabihf, no_std)
├── Makefile                # Self-contained build, test & packaging entrypoint
├── .cargo/config.toml      # arm-none-eabi-ld + -nostdlib
├── PLAN.md                 # This implementation plan & constraints
├── DISPLAY.md              # Verified display/panel/Core 1 bring-up findings
├── USB_STORAGE_HW.md       # Address-anchored trace: sub-CPU link, USB storage, SD path
├── README.md               # Build & packaging instructions
├── shared/                 # mc1r1-shared: memory map, FPU init, IPC primitives
├── core0/                  # mc1r1-core0: SDRAM @ 0x6000_0000 + ITCM @ 0x0100_0000
├── core1/                  # mc1r1-core1: single ELF split by xtask into idm1.bin + sdram1.bin
└── xtask/                  # mc1r1-xtask: build, constraint checks, C0A/C1A packager
```

## 3.6 Drop-In Compatibility Constraints

To guarantee that **either Core 0 (`RPG69_C0A_up.bin`) or Core 1 (`RPG69_C1A_up.bin`)** can be swapped independently alongside stock v1.82 firmware, `mc-1r1` must satisfy the following constraints (items marked **[Build-Enforced]** are verified automatically by linker `ASSERT`s and `xtask`):

1. **Shared Memory Partitioning (Strict Non-Overlap) [Build-Enforced]:**
   - **Core 0 SDRAM**: `0x6000_0000..0x602C_C000` (strictly below `g_bDispDirty` `0x602C_C114`, `g_abDispBuf0` `0x6096_2A34`, and the `0x60F0_0000..0x60FF_FFFF` shared IPC pool).
   - **Core 0 ITCM0**: `0x0100_0000..0x0105_0000` (strictly below initial `MSP = 0x0105_0800`).
   - **Core 0 SRAM0**: `0x2000_0000..0x2001_FFFF` (strictly below Core 1 SRAM).
   - **Core 1 ITCM1 (`idm1.bin`)**: `0x0110_0000..0x0114_0000` (≤ 256 KiB), Cortex-M4 vector table at `0x0110_0000` (`MSP = 0x200A_91C8`), stored in `RPG69_C1A_up.bin` at `0x20 + toc.file_off`.
   - **Core 1 SRAM1**: `0x2002_0000..0x200A_9000` (strictly above Core 0 SRAM and below Core 1 initial stack).
   - **Core 1 SDRAM1 (`sdram1.bin`)**: `0x6100_0000..0x6170_0000` (strictly below wave RAM `0x6180_0000`), entry at `0x6100_0000`, stored in `RPG69_C1A_up.bin` at `0x20 + toc.file_off`.
2. **Entry & Container Contracts [Build-Enforced]:**
   - Core 0 ELF entry at `0x6000_0001` (Thumb); `RPG69_C0A_up.bin` 16-byte aligned payload, header Word 20 payload CRC-32, Word 21 `0x0000_0000` plaintext DMA mode, IEEE 802.3 CRC-32 trailer, `Roland RPG69_C0A...` build tag.
   - `RPG69_C1A_up.bin` 4 MiB QSPI container (`0x003F_FF60`), `"QSPI"` header, 4 KiB-aligned `idm1.bin` + `sdram1.bin`, `sum16le` per-region checksums, IEEE 802.3 CRC-32 trailer, `Roland RPG69_C1A...` build tag.
3. **FPU Enable Before Hard-Float Execution [Implemented in CRT0]:**
   - Both cores compile for `thumbv7em-none-eabihf` and must enable `CP10`/`CP11` in `SCB->CPACR` (`0xE000_ED88 |= 0x00F0_0000`) and `SCB->FPCCR = 0xC000_017A` in `Reset_Handler`.
4. **Boot-Time Handshakes & Peripheral Ownership:**
   - Swapping Core 1 with stock Core 0 requires Core 1 to initialize `PINMUX` (`0x4002_6704..0x4002_67F0`), `SCI |= 0x31`, `g_dwCore1DspReadyFlag` (`0x2008_00D8 = 1`), and `KernelCtl` (`0x4110_0000`) / `SEV`.
   - Swapping Core 0 with stock Core 1 requires Core 0 to publish `0x60F0_0000`/`0x60F0_0004`/`0x2000_03E0`, seed `0x0114_0000`, zero wave RAM (`0x6180_0000`), and speak `KernelCtl`/`Periph12`.
5. **Hardware Minefields:**
   - Never write `0x4002_6468`/`0x4002_646C` (triggers immediate power shutdown on MC-101).
   - Never read `>= 0x0120_4000` (Boot ROM boundary) or unmapped ITCM ranges (bus timeout/lockup).
   - Never modify QSPI0 Sector 0 (`0x0000_0000..0x000B_FFFF`, preserves `[SHIFT]` SD recovery).
6. **Read-Only Content & External Interfaces:**
   - Parse stock `RPG69_C0C` (QSPI0), `RPG69_C1C` (Chip 1 AXI `0x0C40_0000`), and SD card project formats identically.
   - Preserve USB VID/PID (`0x0582`), USB-MIDI, 20-ch USB Audio (`0x4002_66xx` crossbar & `0x4002_6688`/`0x4002_66BC` streaming FIFOs), 5-pin DIN MIDI, and Roland SysEx/ZEN-Core parameter maps.
   - Keep Core 1 audio DMA ISRs (`PL080` `0x4003_1000`, 44.1 kHz) in ITCM with zero heap allocation.

---

## 3.5 Framework & Runtime Strategy

Because the Roland BMC (ESC2) is a proprietary SoC with no off-the-shelf vendor HAL/PAC and uses non-standard boot/vector layouts on both cores, `mc-1r1` uses a **hybrid per-core runtime strategy**:

- **Phase 0 (Bring-Up):** Zero external dependencies (`core` + `core::arch::asm!` only) on both cores to keep early hardware bring-up independent of linker/runtime assumptions.
- **Core 0 (`embassy-executor` + `embassy-sync` + `embassy-time`):**
  - Core 0 handles I/O-heavy, concurrent subsystems (SD/MMC filesystem, QSPI0 asset loading, Sub-CPU serial link, USB-MIDI/Audio, 5-pin DIN MIDI, display UI, and sequencer).
  - `embassy-executor` (hardware-agnostic) provides `async/await` with multi-priority preemption (`InterruptExecutor` for low-jitter MIDI/sequencer/IPC, thread-mode `Executor` for UI/storage) without per-task stack RAM overhead.
  - Our custom CRT0 (`0x6000_0000` entry -> ITCM `0x0100_0000` vector relocation) initializes hardware and launches the Embassy executors, backed by a custom `embassy_time_driver::Driver` on `DSP_MICROS_CNT` (`0x4010_B000`) + SysTick.
- **Core 1 (Hand-coded bare-metal Rust, optionally RTIC):**
  - Stock Core 1 runs **no RTOS**—only hard-real-time audio synthesis driven by `PL080` Audio DMAC (`0x4003_1000`) ping-pong interrupts, `IRQ22` IPC interrupts, and a `WFI` heartbeat loop.
  - Hand-coded bare-metal Rust (`no_std`, lock-free SPSC queues, direct FPU/ITCM placement) avoids fighting `cortex-m-rt` assumptions around the 32-byte zero header + `0x0110_0020` vector table and the `idm1.bin`/`sdram1.bin` split.
  - **RTIC** remains a zero-overhead option for Core 1 later if compile-time `BASEPRI` resource-sharing guarantees between `IRQ22` and `PL080` DMA ISRs are desired.

---

## 4. Phased Implementation Plan

**Status snapshot: 2026-12-04.** `make package` + `make test` green (C0A 38,704 B,
C1A 4 MiB, all constraint checks pass). The workspace is ahead of the phase
bookkeeping below the phase headers: Core 0 carries substantial Phase 3/4
driver code built after Phase 0; the true frontiers are **Phase 2 (stock IPC,
green on both cores)** and **Phase 5 (Core 1 engine)**.

### Phase 0: Bare-Metal Bring-Up & Hello World (**COMPLETE — HARDWARE-VERIFIED 2026-11-22**)
- **Core 0 SDRAM (`0x6000_0000`) + ITCM0 (`0x0100_0000`):** Boots from `0x6000_0001`, relocates vector table + `.itcm` to `0x0100_0000`, sets `MSP = 0x0105_0800` and `VTOR = 0x0100_0000`, enables FPU, displays `"Hello, MC-1R1!"` on physical 16×2 LCD row 0 from ITCM0, loads `idm1.bin` + `sdram1.bin` via `QSPI1` PIO (`0x4003_2000`), releases Core 1 (`0x4005_1054`/`0x4005_1058`/`0x4005_4028`), and polls `HelloMailbox` (`0x0114_0800`).
- **Core 1 ITCM1 (`0x0110_0000`) + SDRAM1 (`0x6100_0000`):** Boots from `idm1.bin` vector table at `0x0110_0000`, initializes `.data`/`.bss` in `SRAM1`, enables FPU, waits for `HELLO_MAGIC`, jumps to `sdram1_entry` at `0x6100_0000`, posts `"Hello from C1!"` to `HelloMailbox` (displayed on LCD row 1), and parks in `WFI`.

### Phase 1: Core 0 Hardware Bring-Up & Async/RTOS Executor
**Status 2026-12-04: PARTIAL.** `clocks.rs` (SYSCTRL/PLL), `dmac.rs` (DMAC0),
`crc32.rs`, `time.rs` (SysTick 1 ms + `DSP_MICROS_CNT` embassy-time driver),
and `power.rs` exist; the Embassy executor runs Core 0 tasks (`main.rs`).
**Remaining:** the Core 0 event layer (Embassy-native: IRQ wakers for
the CH9 stir bus, `embassy-sync` objects for the CH3 queues/mailboxes,
`embassy-time` timers) + boot-sequence parity. Per the §1 design law,
µT-Kernel semantics are the **acceptance tests** for this band (wake
latency, wake ordering, boot order measured against
`docs/core0_tkernel_boot_tree.md`), NOT the implementation target: do
NOT build TCBs, ready queues, sysmod/dispatch-lock emulation, or a
preemptive kernel core in userland.
- Deliver the event layer as Embassy tasks + IRQ wakers; deterministic
  latency legs run in ISRs (the vendor's own IRQ-driven model).
  Escalate scheduling machinery (priority executors, RTOS) only on
  measured P6 WCET data, never preventively.
- (Landed: `SYSCTRL`/PLL clocking `clocks.rs`; `DMAC0` scatter-copy +
  `CRC32` `dmac.rs`/`crc32.rs`; SysTick 1 ms + `DSP_MICROS_CNT`
  embassy-time driver `time.rs`.)

### Phase 2: Stock-Compatible Core 1 Loader & Inter-Core IPC
**Status 2026-12-06: record-queue transport LANDED (#861) + hands-free
Core 1 deploy LANDED (#862) — Rust↔Rust traffic live on hardware;
stir-wake + stock Core-0 pairing remain.**
`shared::ipc::StockQ` implements the §5/#784 window law
(`IpcSendPacket`/`IpcQueueState`/`IpcSlotFlagSet`): 12-word stamp record
at `slot_record`, arm-flag-last (DMB release), consumer copy + disarm.
Core 1 posts every ~10 ticks; Core 0 drains per census poll and the
panel S word rides the stamp counter (`E` = continuity gap). Live-
verified on the full-boot pair: window A stamps advance monotonically
(0x15F6 → 0x1A06 in 3 s) with the consumer draining. Wake is POLLED;
the CH9 stir wake leg rides the Phase 5 IRQ layer. `HelloMailbox` keeps
the bring-up greeting.
(The 2026-12-04 frontier note follows.)
The register substrate is in: `shared/src/mmio/` — 13 per-window driver
modules from `docs/mmio_register_map.md` (KernelCtl cells + SWI sequence,
doorbell cells + slot window + canonical op-3 post + cmd-ring producer,
flag lanes + CH2 post/ack, IPC queue, audio rings + push/pop, DRAM-IO
ack leg, lane triads, NVIC stir + IRQ-guard, QSPI0, cipher, SYSCTRL,
System Info) and `shared/src/sram.rs` (CH4 contract cells + CH5 ring
bookkeeping + CH1 anchors). The boot contract (PLAN §3.6 item 4) landed
on both cores: Core 0 runs the stock CRT0 publish sequence
(`shared/src/boot.rs`: CH1 anchors + `InitIpcKernelPrep` clamp leg,
`g_pC1IPCBase` seed `0x0114_0000` = self-link heap base (`LibInitRun
0x0110_0496` AC5 heap law; value = probe item §5.9 #7),
Core 1 tick-rate word `0x2008_00DC`, shared-SRAM BSS zero span
`0x2000_0D3C +0x18EB8`, wave-RAM zero `0x6180_0000 +0x0080_0000`);
Core 1 runs the verified `Core1BootInit 0x01101A1A` skeleton (PINMUX/SCI,
1 ms SysTick tick pump on `g_dwIpcStateWord 0x2008_00D4`, IRQ6 prio,
`SvcInitLateD` slot-window init + CH2 `hsk_post`/`hsk_ack_wait`,
DSP-ready flag `0x2008_00D8 = 1`, heartbeat kick loop). The loader half
is done since Phase 0 (`loader.rs`, hardware-verified DISPLAY.md §7–§9).
**Hardware-verified scope is unchanged by the boot-contract block above**
(code-landed, build-green, not yet flashed): `HelloMailbox` stays as the
bring-up proof channel — the existing Rust firmware boots both cores and
exchanges the hello over it — so the next flash probe isolates any
boot-contract regression from the protocol layer. The CH5 cmd-ring
**consumer** landed (`drain_dispatch` in `doorbell.rs`: full §5.4 op table
1–9 with gates/accounting/pause law; ops 4/6 timed-leg `val` packing is a
documented probe item, reported busy like the vendor busy leg).
Remaining frontier: the stock message protocol glue
(`shared/src/ipc.rs` is still the Phase-0 `HelloMailbox` placeholder) +
both-direction swap probes. Schema
questions are CLOSED (§5.3; cross_core §2/§12).
- Core 0: Load `idm1.bin` from Chip 1 / QSPI (`0x0110_0000`) and `sdram1.bin` (`0x6100_0000`), initialize `0x60F0_0000..0x60F0_0008` and `0x2000_03E0`, and release Core 1 reset via `SYSCTRL`.
- Replace `HelloMailbox` with the exact stock `0x0114_0000` ring-buffer + `0x4110_0000` (`KernelCtl`) + `IRQ22` / `0x0100_5DAC` doorbell protocol so either core can talk to the stock counterpart.

### Phase 3: Physical Display, Sub-CPU & Storage
**Status 2026-12-04: PARTIAL.** LCD + backlight done, hardware-verified
(`display.rs`, DISPLAY.md §6/§9). Sub-CPU Ch4 panel driver implemented with
RX framing solved (`panel.rs`: 4-byte `0x81` Release / `0x82` Press packets +
10-byte Roland SysEx, anchored to `0x0102_41B4` + `0x0101_2F5C`; §5.1 CLOSED).
SDHI SD/MMC driver, FAT filesystem, and async USB-MSC bridge implemented
(`sd.rs`, `fs.rs`, `msc.rs`) — address-anchored per DISPLAY.md and
USB_STORAGE_HW.md, **not yet hardware-probed against the Rust drivers**.
**Debug cycle landed 2026-12-04:** the USB-serial console (`core0/src/console.rs`
+ `shared/src/console.rs` protocol + `logstream.rs`) streams firmware to
`/firmware/...` (CRC-verified `.NEW` publish), toggles MSC mode, peeks memory,
and reboots over CDC-ACM (`tools/serial_send.py` host tool) — the full
flash-free debug cycle, probe items §5.9 #9–#10.
**Remaining:** QSPI0 (`0x4000_4000`) `RPG69_C0C` asset reader (tones/kits/
`init.lzs`), on-device probes of the SD/MSC paths.
- Implement the physical 2-line display driver (wiring `core0/src/display.rs` to the hardware MMIO / Sub-CPU link).
- Implement the Sub-CPU serial/SPI protocol (buttons, pads, encoders, pots, LEDs).
- Implement `QSPI0` (`0x4000_4000`) asset reader (`RPG69_C0C` tones/kits/init) and SD/MMC filesystem driver for projects and WAV/SMF import/export.

### Phase 4: MIDI, USB & Audio Crossbar
**Status 2026-12-04: PARTIAL.** USB device-controller driver implemented
(`usb.rs`: `0x4006_2000` handshake + `0x4008_0000` bridge + EP config RAM +
DMAC0 CH1 DMA, IRQ 20/107/108, silicon setup-intercept + HS/FS negotiation
quirks; bootROM/App1-anchored per USB_STORAGE_HW.md Part C) plus the MSC
class (`msc.rs`) — §5.4 CLOSED in code.
**Remaining:** USB-MIDI, 20-channel USB Audio + `0x4002_66xx` crossbar
programming, 5-pin DIN MIDI UART (§5.6 OPEN), sequencer / clip launcher /
parameter state / UI state machine (manuals as spec).
- 5-pin DIN MIDI UART driver.
- USB Device stack (CDC/Vendor, USB-MIDI, 20-channel USB Audio matching `0x4002_66xx` crossbar & `0x4002_6688`/`0x4002_66BC` streaming FIFOs).
- Sequencer, clip launcher, parameter state, and UI state machine.

### Phase 5: Core 1 Zen-Core DSP Engine
**Status 2026-12-04: NOT STARTED.** Core 1 is the Phase-0 skeleton only
(boot, `.data`/`.bss`, FPU, hello mailbox, WFI). The engine is the longest
pole; sequence it by the C1 structural map (§7 P5 row) and schedule the
BMC DSP register-semantics RE band (§9 ranked gaps) early.
- `PL080` Audio DMAC (`0x4003_1000`) ping-pong double-buffered ISR in `0x2002_0000`.
- `BMC DSP` hardware accelerator driver (`0x4006_0000..0x4007_5000`) and `CBmcDspDrv` DRAM-IO.
- Direct AXI `0x0C00_0000` wavetable/patch streaming (`RPG69_C1C`), voice allocation, envelopes, LFOs, filters, MFX, and mixer.

### Phase 6: Cross-Swap & Performance Verification
**Status 2026-12-04: NOT STARTED.** The DISPLAY.md probe method is
established; the swap matrix runs once Phase 2 protocol work lands.
- Test **Rust Core 0 + Stock Core 1** on hardware.
- Test **Stock Core 0 + Rust Core 1** on hardware.
- Profile audio callback worst-case execution time (WCET) against stock DSP budgets.

---

## 5. Key Missing Information (gap ledger)

Historical list (the items that had to be discovered); statuses as of
2026-12-04. "CLOSED in code" means the behavior is implemented in an
`mc-1r1/` module with address-anchored citations.

1. **STM32G0 Sub-CPU Front-Panel Input Protocol (Buttons/Pads/Encoders/LEDs):**
   **CLOSED 2026-12-04 (in code).** RX framing decoded and implemented in
   `core0/src/panel.rs`: 4-byte binary packets with bit-7 header (`0x81` =
   Release, `0x82` = Press, byte 1 = `button_id`) and 10-byte Roland SysEx
   (`F0 41 60 00 <msb> <b0..b3> F7`), anchored to App1 `0x0102_41B4` +
   `0x0101_2F5C`; TX boot commands + G0 reset sequence per DISPLAY.md §1.
   The key-matrix scan lives in the G0 MCU (USB_STORAGE_HW.md Part A).
2. **Hardware Inter-Core Doorbell / IRQ Trigger:**
   **CLOSED in corpus; on-device verification rides Phase 2.** Doorbell op
   table, canonical posted-doorbell sequence, and the IRQ-accept cell
   (`0x4110_2320 = desc | 0x3000_0000`) per `docs/cross_core_protocol.md`
   §5.4/§5.5; the NVIC STIR stir bus per §9 (CH9); SysTick = IRQ `0xB7`.
3. **Stock `0x0114_0000` / `0x60F0_0000` / `0x4110_0000` IPC Message Schema:**
   **CLOSED** (`docs/cross_core_protocol.md` §2/§12; ledger #716/#726 audit).
   Residual codegen item: the per-record field map of the `0x4004_8000`
   queue slots (cross_core §13.5) — resolve while implementing Phase 2 from
   the `IPCNotifySend` packer + CH3 record codec.
4. **USB Controller MMIO Map:**
   **CLOSED 2026-12-04 (in code).** `core0/src/usb.rs` drives the
   `0x4006_2000` handshake block + `0x4008_0000` bridge shared memory +
   EP config RAM, DMAC0 CH1 bulk DMA, IRQ 20/107/108, including silicon
   setup-packet interception and HS/FS negotiation. Trace provenance:
   USB_STORAGE_HW.md Part C (incl. §C.8 caveat: the UDC has no core0-side
   register window; it is driven through the handshake + bridge).
5. **SD/MMC Card Controller MMIO Map:**
   **CLOSED 2026-12-04 (in code).** SDHI `0x4000_5000` register map
   (`SD_CMD`/`SD_ARG`/`SD_INFO1/2`/`SD_CLK_CTRL`/`SD_BUF0`/`SOFT_RST`),
   DMAC0 CH3 companion DMA, and pinmux in `core0/src/sd.rs`, anchored to the
   App1 ITCM kernel band `0x0100_35F0..0x0100_4E20` + `0x6031_10E4` + pinmux
   `0x6001_AF98`; card-detect = `SD_INFO1` bit 5. (USB_STORAGE_HW.md notes a
   Core-1-side SDHI0 view at `0x4006_F000` with owner module not localized —
   the Core 0 path is what `mc-1r1` uses.)
6. **5-Pin DIN MIDI UART & Audio Codec (DAC/ADC) Initialization:**
   **PARTIAL (chain law closed 2026-12-05, ledgers #748/#749; core-1
   side closed #793, register map §30).** DIN MIDI is NOT a direct
   Core-1 UART: bytes ride the panel/sub-CPU serial link
   (SCI `0x4002_6000`) whose RX side calls `RxByteToMidiRingPush`
   (STIR slot 1; static BL caller `0x01100F0A`, idm1 RX pump task
   `0x01100EE4`); Core1 IRQ1 = default stub (no UART IRQ). Core-1
   bring-up decoded: boot chain `0x01102404` → `DinLaneInit
   0x01100F48` (lane = serial chan 10, cell `0x4005_6000`) + pinmux
   `0x4002_6458 := 6`, `0x4002_645C := 1`, `0x4002_6A78 := 0x803` +
   NVIC IRQ 22. The serial-channel registration law (dual tables
   `0x4002_1000`/`0x4005_3800`, stride `0x100`, vector law, record
   field law) is documented `mmio_register_map.md` §18. **Still
   open:** the panel-MCU DIN-jack UART init (sub-CPU firmware side,
   on-device probe) and the I2C/SPI/GPIO codec/DAC/ADC sequence
   (kernel `AudioCodec*` band `0x010242FC..0x01024AE2` = Core0
   file-codec objects, not hardware init; no Core1-side codec MMIO
   in the boot chain).
7. **Full `BMC DSP` (`0x4006_0000..0x4007_5000`) & `PL080` (`0x4003_1000`) Register Spec:**
   **OPEN — the largest documented-thin area**; gates Phase 5 depth.
   Channel/voice slot layout, sample format, and hardware MFX/filter
   register programming.
8. **SYSCTRL (`0x4000_0000`) Warm Reset (Optional):**
   **OPEN (probe-only, optional).** No verified vendor writer exists in any
   image (cross_core §13.3, mmio_register_map §2.1); only needed for
   software-triggered Core 1 warm restart; not used by stock cold boot.

### 5.9 Probe agenda (PLAN §8 law 7(d) — the hardware-session checklist)

Assumptions named in code, awaiting the next device session (in priority
order; each maps to the module that reworks if it fails):

1. **Flash probe of the boot contract** (`boot.rs` + Core 1 skeleton):
   hello exchange must survive; then panel shows C1 alive. Fails → `boot.rs`.
2. **`CORE1_TICK_RATE` writer value** (`sram.rs 0x2008_00DC`): Rust Core 0
   writes sysclk (SysTick = core clock, CTRL clksrc bit); vendor writer is
   xref-invisible. Fails → tick pump cadence only.
3. **Wave-RAM zero extent** (`boot.rs 0x6180_0000 +0x0080_0000`): vendor
   App0_UPD `0x6002_BF4C` writer extent unverified. Fails → `zero_wave_ram`.
4. **CH2 peer responder**: Core 0's embassy-task poll of `HSK_C0` bit0
   suffices for the boot handshake latency (no stir wiring yet).
5. **op-9 cursor cell width** (`MboxWordPostB`): cursor taken as
   `MBOX2_CURSOR` low byte + `&3` wrap; full pointer-array population
   (`g_adMboxWordPtrs2008202C`) rides Phase 5 users.
6. **`BOOT_HSK_WORD` set-side**: only the clear leg is xref-visible; Rust
   never sets it. If stock Core 0 pairs with Rust Core 1, confirm the
   handshake completes from the `0` state.
7. **`g_pC1IPCBase` seed value** (`boot.rs 0x0114_0000`): `LibInitRun
   0x0110_0496` consumes it as the AC5 heap base (`.. 0x0114_2000`); Rust
   seeds the self-link `0x0114_0000` (only sane heap-base reading). Rust↔Rust:
   inert. Fails → `boot::seed_core1_ipc_base`.
8. **Doorbell accept without PROG**: `0x4110_2320` bit31 clear-on-accept is
   performed by the DSP peripheral; behavior with no PROG-loaded engine
   (Phase 5) is unobserved. Rust legs are spin-capped (bounded `Timeout`),
   so worst case is the busy accounting path. Fails → `doorbell` leaf only.
9. **Composite USB / CDC-ACM debug console** (`core0/src/console.rs`,
   `usb.rs`) — **#829: SOLVED, console live on hardware.** The
   composite-EP0/enable saga resolved in four laws: #820 (console loop
   must not poll `Disabled` endpoint futures pre-SET_CONFIG — the
   Ready-Err spin starved `dev.run()`); #826 (EP-zone law: interrupt
   endpoints are slotless, Boot ROM EP12-style; bulk keeps the vendor
   slot-pair map — the old allocation pushed bulk IN onto inert EP5);
   #827 (CFG-RAM word carries the configuration-enable bit 7 —
   mc-101-boot's hardware-proven CSW law; without it slots read
   STAT=0000 and bulk IN parks). #828 protocol law: CDC bulk is a byte
   stream (`PktStream` carries packet tails; the host packs frame hdr +
   payload in one write); greeting rides the first RX packet (the
   host's toggle reset discards configure-time FIFO writes); leading
   control bytes are dropped. #829: publish is SD-slow, announced by
   `OK verify (publishing)`, host tool patient (60 s). #830 reboot
   law: AIRCR must carry the Boot ROM handoff word `0x05FA0005`
   (key | VECTRESET | SYSRESETREQ) — plain `0x05FA0004` is inert on
   this silicon; kernel variant adds PRIGROUP 0x300. #831 load
   verdicts: publish round-trip VERIFIED (file reached the card);
   `0x05FA0005` alone also inert from thread context → #832 writes
   BOTH proven words (ROM word, then kernel `AircSysReqKey` RMW
   `(val & 0xF8FF) | 0x05FA0304`); greeting moved to the DTR rising
   edge (`split_with_control`, re-greet on reopen — first-RX trigger
   missed pure readers); `parse_path` peek bug fixed (the final-
   component test consumed a segment: `/firmware/mc1r1/X` streamed
   into `/firmware`). Verified:
   `ttyACM0` binds, greeting + clean help + `send` streams the full
   image. Remaining: `reboot` re-enumeration (dual-word in flight);
   MSC+CDC 3-iface composite
   (DEV_MODE=2, same laws). Fails → `console_task` loop / embassy
   class legs only; the MSC path is untouched (verified 1-iface
   enumeration, #819 control).
10. **Send-publish copy**: `.NEW` → final copy runs at SD write speed
    (a 4 MiB C1A image costs ~2× transfer time); behavior of the FAT
    free-space path during repeated pushes unobserved. Fails →
    `console::send_file` publish leg.
11. **Doorbell timer tick** (`drain_wait_release`, #318): the drain-pump
    target compares `0x4110_2324 & 0x3ff` (doorbell-window timer) against
    `round(cnt*0.25)+1`. The tick rate/origin of that counter (hardware
    free-run vs doorbell-activity count) is unobserved; Rust evaluates the
    comparison on the 1 ms tick pump. If the counter needs a faster pump,
    the tick cadence is the only knob. Fails → `drain_wait_release` call
    site cadence only (the leaf arithmetic is #318-verified).
12. **DSP ack cell identity** (`dsp_drv`/`kernel_ctl` ack spins, #335–#337):
    the plates name the ack word `g_dwDspAckWordB9C` (`0x2009_B9C`, bits
    4/2/0 = list kick / coef-env / mailbox), while the decompiler prints
    the env-kick + mailbox spins as `g_dwDspIrqCntWdBa4` (`0x2009_BA4`).
    Rust spins `0x2009_B9C` per the plates; if the live cell is `BA4` the
    spins read the wrong word. Fails → the `DSP_ACK_WORD` constant only.
13. **Coef-slot stride**: the #336 plate prose says `0x414a0000 +
    chan*0x10000`; the live tab words at `0x011382A0` show
    `0x414a0000, 0x415a0000, ...` (**1 MiB stride**). Rust pins the tab
    law; a device coef readback (`read_coef_no_env`) settles it. Fails →
    `dsp_drv::COEF_SLOT_CHAN_STRIDE` only.
14. **Sample-ring record pairing** (`audio_rings::sample_ring_push` +
    `record::kit_notify_word`, ledger #733): Rust Core 1 pushes record
    words into the SARAM sample ring (`0xE004_3038`, head/tail/peak/
    overflow at `+0x0C..0x1C`, enable `+0x08`); the vendor enqueue gate
    (`KitSampleEnqueue`) is `ring_space > 0x10`, the consumer advances
    tail "off the image base" (plate) — the pairing (stock Core 0
    consumer vs Rust pushes, `SAMPLE_ENABLE` seed, issued/peak/overflow
    accounting) is unobserved. Fails → `audio_rings` push leaf +
    `record` word stamp only.
15. **`dsp_drv::drv_init` bootstrap on live silicon** (ledger #735
    leaf, NOT wired into the Rust Core 1 boot): the vendor sequence
    writes the debug-halt control byte `0xE000_E412 = 0x20`
    (`DBHOLTCTL` semantics on this BMC core unobserved), enables NVIC
    IRQ 18 (ISER0 `0x40000`), and seeds the kernel IRQ slots 8–0xd/0x17
    with the ack ven code labels — effects on a shared / debug-attached
    core are unproven. Rust keeps the leaf OFF until probed
    single-stepped from the console. Fails → `dsp_drv::drv_init` only.
16. **TplCtx entry → flash-band pointer walk** (narrowed from #763/#764:
    the rec-id→service binding is **static code** — 171
    `ParamTbl<NNN>ValGetSvc` services, `rec_id = decimal(NNN)` as hex,
    all on kit TplCtx `0x60394A08`; content = the descriptor bands
    `f:0x12043B0..0x120FD20+` (RAM `0x6012_043B0..`), mirrored copy
    `f:0x1349140..0x134DB60` (RAM `0x6013_49140..`, byte-identical
    over 16 KiB #779) — the `0x6034_9140` label was itself a
    base-law artifact (law 8 audit #777; #779 corrected it); grid
    code tables **CLOSED static** #778). Remaining probe
    = live TplCtx `0x60394A08` walk: for each template slot (tplIdx used
    by the services + the `RecDefaultsFactoryInit` tplIdx set 3..7),
    read `pFields/pEntries/pRecDescs` and correlate `pFields` back to
    the flash bands (the RAM template is seeded from one of the two
    flash copies). Fails → codegen builder-leg sweep only.
17. **Scan-record byte `+8` semantics** (ledger #765): `RecDescOpen`
    stores an **uninitialized stack byte** into scan word 0's byte 8,
    and `TplFieldReadEval` receives it as `dwArgB`-adjacent arg (fed to
    the entry fn `entry[+0](argA, argB)`). Whether the entry fns read
    that arg at all (garbage-tolerant) is unobserved. Probe = live
    entry-fn census on the kit TplCtx (arg usage), or static sweep of
    the vtab entry targets; Rust pins `flag_byte = 0`. Fails → keep
    pinned-0 (no behavior change if entry fns ignore the arg).
18. **CH10 stream-ctx object layout** (ledger #770 census): objects
    `0x2001_5930`/`0x605C_6190`/`0x6053_EA1C` live only in RAM
    bands (zero image content); the three literals sit adjacent at
    RAM `0x6032_56DC..E4` (codegen data band, #779 relabel). Probe = live walk of
    the objects (vtab cells, relay-dispatch arg shapes for
    `RelayObjectDispatchKind` kinds 0/1/2/5/9). Fails → static sweep
    of the 14 referencing sites' object-field offsets.
19. **MIDI device-ctx runtime state** (ledger #780): injector ctx
    objects `0x2001_95E8`/`0x2001_97F0` (shared SRAM) are runtime-
    initialized; the injector (`0x0101356A`) pins the layout
    (`+4` mode, ring `+5`, `wd16[+0x206]` count, `[0]` vtable) and
    the kit translator (`0x0101B0AC`) the producers, but live mode
    value, ring content, and the vtable target consumer are
    unobserved. Probe = live walk of both ctxs + the vtable at
    `[[ctx]]`. Fails → static sweep of the vtable band only.
20. **Kernel RAM function-pointer tables** (ledger #794): the kernel
    calls App1's import services through RAM pointer tables
    (RamVecCallThunkA..D legs, #787), and **no static pointer** to any
    kernel-side veneer VA exists in ROM (word-sweep of SRAM/ITCM rows)
    — the tables are filled by computed runtime stores. Probe = dump
    the pointer tables on-device (find the RAM cells holding odd VAs
    in the `0x0102_5940..0x0102_628C` band, e.g. full-RAM VA-range
    scan) and bind thunks→targets; also locates the serial-chan
    registration writer (#785) and the translator cell consumer
    (#791). Fails → the import-face consumption model in
    register map §25/§31 only.
21. **idm1 boot argv strings** (ledger #799, register map §30): the
    core-1 boot chain is an AC5-style main (`0x011023E4` argv
    prologue + strtol pair `0x011294F4`/`0x01129518`), and
    `DinLaneInit 0x01100F48` consumes `dst`/`src` from the
    argv-derived frame — the chan-10 lane-cell 5-word map is
    runtime boot data, not ROM. Probe = capture the argv strings
    (and the frame buffer) at core-1 boot on-device. Fails → the
    lane-cell geometry in §30 only.

**Probe session results (over-the-wire, #856, live v0.3.0)**:
- #2 `CORE1_TICK_RATE` `0x2008_00DC` = **`0x0ABA9500` (180 MHz = sysclk)**,
  stable across samples — our Rust writer value matches the live cell.
- #5 `MBOX2_CURSOR` `0x2008_203C` = 0 and `0x2008_0218` = 0 (no C1
  engine running — consistent baseline).
- #7 `g_pC1IPCBase` `0x0114_0000` = `0x0114_0000` **self-link confirmed**
  (row: `01140000 011406AC 01140000 9A3F7650`).
- #3 Wave-RAM: `0x6180_0000`, `0x61FF_C000`, `0x61FF_F000` all read 0
  (our 8 MiB zero extent holds through boot; vendor extent stays static).
- #8/#11 DSP doorbell: `0x4110_2320` = `0x0300038F` (static),
  `0x4110_2324` = **idle-decaying activity counter, NOT free-running**
  (130 → 88 → 35 over ~6 s, no engine loaded); `0x4110_2328/2C` =
  `424D4342` ASCII tag.
- #13 **SETTLED by live readback**: tab at `0x0113_82A0` =
  `414A0000, 415A0000, 416A0000, 417A0000, 418A0000, 419A0000, 800, 800`
  → **1 MiB coef-slot stride confirmed**; Rust
  `dsp_drv::COEF_SLOT_CHAN_STRIDE = 0x10_0000` matches (plate prose's
  `chan*0x10000` was wrong). PASS, no rework.
- #6 `BOOT_HSK_WORD` `0x2008_0218` = 0 with the system running — the
  `0`-state baseline Rust relies on is the live state (full set-side
  pairing rides Phase 2, Core 1 boot: hello mailbox `0x0114_0804..0C`
  all 0 = Core 1 not booted in the Rust stack, as designed).
- #8 doorbell baseline: `0x4110_2320` = `0x0300038F`, bit31 clear with
  no engine — accept-behavior probing is Phase 5 (needs a kick leg).
- #10 **CLOSED by operation**: dozens of publish rounds (repeated
  pushes + `flash` loop) all verified; FAT free-space path is good.
- #12 correction (post-guard re-probe, v0.3.1): the faulting probe
  string was 7 digits — `2009B9C` parses to `0x0200_9B9C`, the
  **unmapped gap** `0x0121_0000..0x2000_0000` (blind reads there =
  fault, the hard-lock law). The plate cells are `0x2009_0B9C`/
  `0x2009_0BA4` (8-digit, Core-1-view SARAM window, above the proven
  Core-0 window `0x2008_0000..0x2008_C000`). Settle = Core 1 side
  (Phase 5) or a measured window extension; NOT Core-0-probeable now.
- **Probeability boundary (items 16–21)**: those probe the *stock App1
  runtime* in RAM — our firmware replaced App1, so their RAM cells hold
  no vendor state. They settle with implementation (Phase 5+), not the
  console. Register/ROM/SDRAM-geometry items are done.
---

## 6. Knowledge map — where every answer lives

(Former `CODEGEN_PLAN.md` §2, absorbed 2026-12-04.)

### 6.1 The Ghidra corpus (primary source of truth for code behavior)

- **Program:** `/App1_Main_decrypted.bin` in project
  `ghidra_project/MC101_sys_v182` — contains ALL segments of BOTH cores
  (C0_ITCM_KERNEL, C0_SDRAM_APP1, SRAM, SHARED_SRAM, PERIPH, C1_ITCM_IDM1,
  C1_SDRAM_SDRAM1, QSPI archives, overlays). Committed state: `db.64`
  (post-#724; every fix band since #499 is in it).
- **Access from your session:** the `ghidra-mcp` tool family (decompile a
  function, list/set functions, xrefs, disassembly, structs, comments) and
  the REST bridge on `127.0.0.1:8089`. If the bridge is down, cold-start:
  `tools/ghidra/start_headless_bridge.sh`. Python helper layer:
  `tools/ghidra/mc101lib.py` (`run(script, args)` for GhidraScripts,
  `decompile(addr)`, `audit_fns`, `set_*` writers).
- **Every function has a plate comment** that states its algorithm in prose,
  parameters, returns, magic numbers, and cross-references. **The plate text
  is the reimplementation contract** (project law since #715): translate the
  plate + the typed decompile together; the decompile gives structure, the
  plate gives intent, the disasm (authoritative when they disagree —
  the scorer's law: "Do not trust decompiler display") gives encodings.
- **Ledger:** `tools/ghidra/worklog/CHECKPOINT.md` — every band #1–#726,
  including per-subsystem batch notes; `tools/ghidra/worklog/all_fns.txt` is
  the function census. `tools/ghidra/specs/` holds historic per-band specs.
- **Function index:** regenerate with `tools/ghidra` + `FnList.java`
  (segment, addr, name) — or read `live_fn_list.tsv` format from any census
  script. Names are Hungarian: `Svc` services, `Ven` veneers, `Cls` ctor,
  prefixes `g_` globals (`dw` u32, `b` u8, `aw` u16, `pdw` ptr, `ab/aw` arrays).

### 6.2 Prose documentation (`docs/`)

| Document | Content / use in codegen |
|---|---|
| `ROADMAP.md` | RE corpus roadmap; §4.5 points here (this document is the codegen work order). |
| `mmio_register_map.md` | **All 12 MMIO windows, per-cell**: SYSCTRL, QSPI0 (SPID engine, boot leg, USB leg, geometry profiles), DES cipher, IPC queue 0x40048000, IPC flag lanes 0x400590xx, KernelCtl 0x41100000 (mailbox, lane arrays, SMC1 writers), doorbell 0x411023xx, channel/lane windows 0x41104000/41184000/411C0000/411CC000, DRAM-IO, slot window, audio rings, NVIC STIR. Primary source for every `shared/src` register driver. |
| `cross_core_protocol.md` | **The complete inter-core protocol**: 9 channels (boot publish, 0x400590C0 handshake lane, T-Kernel relay objects, shared-SRAM contract, DSP doorbell/slot-window, byte-IPC TX/SCI, DRAM-IO PROG loader, audio rings, IRQ stir), end-to-end sequences (§12), open boundaries (§13). |
| `update_pack_file_formats.md` | Per-file format map of all 31 update-container files, tone/kit table containers, `wromInfo`, `init.lzs` TOC, QSPI TOC/checksums. |
| `muse_pcmx_sound_table_formats.md` | Sound/patch table formats + the Wave ROM §7 (16 banks × 16 MiB). |
| `firmware_format_and_contents.md`, `sibling_package_extraction_summary.md` | Container headers/CRCs, sibling (C0C/C1C) content. |
| `core0_boot_and_memory_architecture.md`, `system_architecture_and_boot_flow.md`, `boot_rom_analysis.md` | Boot chain App0→App1, scatter load, DMAC0 ITCM relocation, vector/VTOR, Core 1 release sequence. |
| `core0_tkernel_boot_tree.md` | µT-Kernel 2.00.01: 47-fn boot tree, TCB/queue/timer/sem/flag/mbox/cyclic modules — the **acceptance oracle** for Phase 1 (boot-order contract + wake semantics); per the §1 design law it is not a code-shape blueprint. |
| `mc101_core1_structural_map.md` | Core 1 (idm1/sdram1) subsystem map. |
| `probe_results.md` | Hardware probe log (runtime-verified values). |
| `toolchain_fingerprint_ac5.md` | ArmCC v5 build fingerprint + the **scorer laws** (read §"laws" only if you plan to touch Ghidra). |
| `mc101_batch_runbook.md` | The RE band workflow (only if you run more RE bands). |

Workspace-local evidence: `DISPLAY.md` (hardware-verified panel/SCI/Core-1
bring-up, §9 hardware summary), `USB_STORAGE_HW.md` (read-only
address-anchored trace of the sub-CPU key-scan interface, USB-storage mode,
SD path).

### 6.3 Vendor manuals (`manuals/`)

- `MC-101_eng02_W.pdf` — owner's manual: **user-visible behavior spec**
  (UI flow, screens, pattern/clip semantics) — the UI state machine's spec.
- `MC-101_Reference_eng01_W.pdf` — parameter/assign tables: **the parameter
  ID space** (SysEx parameter maps, kit/patch params) for MIDI/USB control.
- `MC-101_MIDIImpleChart_eng03_W.pdf` — MIDI implementation chart: the
  Phase 4 MIDI-compat acceptance list.
- `MC-101_SoundList_multi01_W.pdf` — preset/sound list: tone-name tables to
  match against the C0C container + tone record structures.
- `MC-101_update_eng09_W.pdf` — update procedure (how the containers get
  flashed; the [SHIFT] SD recovery path).

### 6.4 Tooling

- `tools/package_c0a_firmware.py`, `8-track/tools/repack_qspi_container.py` —
  container builders the Rust `xtask` packager mirrors (bit-exact
  parity tests available).
- `tools/sysex_dump_client.py` — SysEx probing against hardware.
- `8-track/8-TRACK.md` + `8-track/investigation/` — audio crossbar/DMA
  streaming findings (0x4002_66xx router; **law**: `0x4002_6688`/`66BC` are
  streaming DMA FIFO controls, NOT router slots; `0x4002_64xx` writes =
  instant power-off, strictly prohibited).

---

## 7. Per-phase source map

(Former `CODEGEN_PLAN.md` §3, status notes updated 2026-12-04.)

| Phase | Consume | Notes |
|---|---|---|
| **P1 Core 0 HAL + executor** (PARTIAL) | `mmio_register_map.md` (SYSCTRL/PLL/DMA/CRC/MICROS), `core0_tkernel_boot_tree.md`, Ghidra: `KernelMainEntry` 0x0100_8F28 tree, T-Kernel module functions (`K*`/`Svc*Kern*` names) | HAL + timebase + Embassy executor landed (§4 P1 status). The RTOS replacement is the Embassy-native event layer (§4 P1 rewrite + §1 design law): the mapped T-Kernel functions are the *acceptance oracle* for boot order and wake semantics, not a code-shape blueprint; the µT-Kernel object IDs cross into Core 1 via cross_core CH3 (that wire is the contract). |
| **P2 Loader + IPC** (NOT STARTED — frontier) | `cross_core_protocol.md` (CH1/CH2/CH4/CH5/CH9), `mmio_register_map.md` (KernelCtl, doorbell, flag lanes), `DISPLAY.md` (release sequence, hardware-verified) | Loader half done since Phase 0 (`loader.rs`). The 0x0114_0000/0x60F0_0000 schema question (§5.3) is CLOSED: cross_core §2/§12. Implement queue invariants exactly; test both swap directions. |
| **P3 Panel, Sub-CPU, storage** (PARTIAL) | `cross_core_protocol.md` CH6 (byte-IPC TX / SCI DMA panel link), `DISPLAY.md` (display solved), `update_pack_file_formats.md` (QSPI0 assets), manuals (UI behavior) | Sub-CPU input framing CLOSED in code (§5.1) — `panel.rs` RX decoder anchored to 0x0102_41B4 + 0x0101_2F5C. Remaining: QSPI0 C0C asset reader; SD/MSC paths hardware probes. |
| **P4 MIDI / USB / audio crossbar** (PARTIAL) | `8-track/8-TRACK.md`, `mmio_register_map.md` (QSPI0 USB leg 0x4002_194..1AC), MIDI chart + Reference manuals | USB device MMIO CLOSED in code (§5.4, `usb.rs` + `msc.rs`). **Open gaps** (§5.6): DIN MIDI UART instance, codec init — RE follow-up; entry points: `SCI`/UART drivers 0x4002_1xxx. Remaining code: USB-MIDI, 20-ch USB Audio, crossbar programming, sequencer/UI. |
| **P5 Core 1 DSP engine** (NOT STARTED) | `mc101_core1_structural_map.md`, `cross_core_protocol.md` CH5/CH7/CH8, `muse_pcmx_sound_table_formats.md`, `mmio_register_map.md` (DSP lane/param/slot windows, DRAM-IO) | The engine is the deepest work: voice alloc, envelopes, MFX, mixer live in C1_SDRAM_SDRAM1 functions (all named/plated; the KitClsCtor/DspGlue clusters from the census notes are the object-model constructors). DRAM-IO PROG loader = CH7. BMC DSP 0x4006_0000..75000 register semantics are the largest documented-thin area (§5.7). |
| **P6 Swap + WCET** (NOT STARTED) | §3.6, §4 Phase 6 | Acceptance = this document's contract; add per-module equivalence tests (§8.5). |

---

## 8. Working method (inherited laws — they apply to you)

(Former `CODEGEN_PLAN.md` §4, ledger number updated 2026-12-04.)

0. **Idiomatic Rust, not transliteration.** The blanket statement is §1's
   **DESIGN LAW** (vendor fidelity ends at the wire) — it wins over any
   narrower instruction below, and over any plate/census/"implement X
   exactly" reading. The corpus specifies *behavior* (the compatibility
   contract of §3.6); it does not prescribe code shape.
   Reimplement clean, modern, idiomatic Rust — safe abstraction boundaries
   around MMIO, typed bitfields/enums over magic numbers, `Result` over
   status codes, iterators over hand-rolled loops — while keeping the
   externally observable behavior faithful (registers, timings, formats,
   IRQ semantics). Concretely forbidden as design inputs: copying vendor
   control flow into Rust functions, reproducing vendor object systems
   (TCBs, relay/vtab chains, `MsgCmdDispatchSvc` mega-case shapes,
   `ParamTbl*` service families as one-fn-per-vendor-service), mirroring
   vendor function boundaries. The §8.5(b) structural diff checks constants
   and observable control flow against the decompile; it is not a shape audit,
   and Rust code is not expected to mirror vendor function boundaries
   one-for-one.

1. **Byte-verified claims only.** Rust code comments that assert behavior
   must trace to decompile/disasm/plate evidence; cite the Ghidra address in
   the `Safety`/doc comment of every translated routine.
2. **Translate from the corpus, not the decompile alone.** Plate = intent,
   decompile = structure, disassembly = authority. Where the decompiler
   lies (its documented habit: ghost locals, restart warnings), the disasm
   wins. Hungarian names carry types (`dw`=u32, `b`=u8, `aw`=u16, `pdw`=ptr,
   `ab/aw[N]`=slices); struct fields are typed in Ghidra.
3. **If you must extend RE** (open gaps §5/§7): follow the band workflow —
   audit → apply → gate → ledger entry in `tools/ghidra/worklog/CHECKPOINT.md`
   (next number **#727**) → local-only commits (never push; stage exact paths,
   the worktree has pre-existing dirty files that must not be staged). Ghidra
   edits rotate the db snapshot (stage as rename pair). `python3
   tools/ghidra/cite_lint.py` must PASS when touching `docs/` or `mc-1r1/*.md`;
   `make -C mc-1r1 lint` additionally gates the load-table anchors and
   module reachability (`tools/mod_decl_lint.py` — a `.rs` file with no
   `mod` declaration is dead code and its tests never run; audio_router
   hid this way for five ledgers, #777..#781) and the BL T2 decode
   (`tools/bl_callers.py` — the offset is **22 bits**: `hi & 0x3FF`,
   sign bit `0x200000`; masking `hi` to 11 bits sign-extends from the
   wrong bit, every backward call lands 4 MiB high, and whole call
   families vanish into false "no BL callers" claims). Import-veneer
   bands are scanned by `tools/thunk_scan.py` (capstone ground truth:
   `movw ip/movt ip/bx ip` windows over both load rows; self-tested in
   `make lint`; #787).
   Sector-0 law: never modify OVL_APP0*, OVL_BOOTSTUB, BOOTROM, OVL alias
   segments. `toolchain_fingerprint_ac5.md` collects the Ghidra-12.1.2 API +
   bridge pitfalls (stale build cache → `touch` script; REST write timeouts
   may still apply — verify before retry).
4. **Residual scorer-floor categories are your friends, not bugs**: the 2,276
   sub-90 functions carry the scorer's per-row fix recipes; their plates
   already state the algorithm. Deep-typed bodies (structs, locals) live in
   the codegen diff loop, not in more audit passes.
5. **Verification loops per module:** (a) compile the Rust module; (b)
   structural diff vs decompile (control flow + constants); (c) targeted
   hardware probes where cheap (panel/LCD/mailbox paths are probe-proven via
   DISPLAY.md method); (d) container parity: `make test` + bit-diff
   `xtask` packager vs `tools/package_c0a_firmware.py` outputs.
6. **Minefields are non-negotiable** (§3.6 item 5): never touch QSPI0 sector 0,
   0x4002_6468/6C (poweroff), Boot ROM reads ≥0x0120_4000, unmapped ITCM.
7. **No-hardware sessions: bound the blast radius, don't idle.** Remote
   sessions have no probes; hardware verification is a *delay*, not a stop.
   (a) Every unproven hardware/peripheral assumption must live pinned in the
   smallest leaf surface — the `mmio/`/`sram.rs` leaf functions — and upper
   layers speak only to the leaf's documented contract. (b) Deep call chains
   are safe: if `A → B → C` and only `C` touches the peripheral under an
   unproven assumption, a false assumption reworks `C` alone — implement all
   three. What to avoid is *independent* work sections rooted in *separate*
   unproven assumptions, where one probe session can invalidate several.
   (c) Keep the logic pure: codecs, state machines, ring arithmetic, bit
   packing belong in host-testable `#[cfg(test)]` modules; only volatile
   I/O sits in the leaves. (d) Every unproven assumption is a named
   **probe item** in the code + PLAN §5 gap ledger, so probe sessions run
   from that list as an agenda. (e) RE closes assumptions too: the Ghidra
   bridge needs no hardware — read plates/decompiles to convert probe items
   into byte-verified law while remote.
8. **Load-table discipline (cross_core §1 LAW, enforced):** never assume an
   address→file base; read the `tools/ghidra/setup_ghidra_layout.py` row
   (`Ghidra VA = fileoff + VMA − offset`). App1 rows: `0x0→0x60000000`
   (SDRAM runtime view — every runtime/kernel address), `0x31279C→0x01000000`
   (ITCM kernel copy — the `0x010xxxxx` function band), `0x35583C→0x20000000`.
   Raw-file capstone scans of App1 MUST use base `0x60000000`; the shorthand
   "`VA = fileoff + 0x01000000`" is an App0-overlay row, not App1. Data past
   `0x603565B0` is uninitialized BSS — claims there are §5.9 probe items,
   not image content. The word "twin" is retired: multi-view = one image
   loaded at several rows (ledger #777 audit). **Enforcement (ledger
   #779, the anti-relapse machinery):** prose is not the mechanism.
   `tools/ghidra/load_table.py` (generated from the setup script) is the
   single VA↔file authority — scan scripts import `va2file`/`file2va`,
   never hand-code a base. File offsets are written `f:0x…`; bare `0x…`
   = Ghidra VA and must resolve in a non-overlay block (cite_lint R5/R6/
   R7). `make -C mc-1r1 lint` runs the anchor regressions + lint; it is
   part of the commit gate. No new prose laws on this topic.

---

## 9. Execution order

(Former `CODEGEN_PLAN.md` §5, updated 2026-12-04 against the §4 status
snapshot: Phase 0 done, P3/P4 drivers landed, P2 green on both cores.
Step 1 **landed 2026-12-04**: `shared/src/mmio/` + `shared/src/sram.rs`.)

1. ✅ `shared/`: register driver modules straight from `mmio_register_map.md`
   (one module per window; each cell's observed writers/readers cited from
   the census in that doc) + shared-SRAM layout constants from cross_core CH4.
2. **Stock IPC protocol on both cores (P2)** — replace `HelloMailbox` with
   the CH1 publish + CH2 handshake lane + KernelCtl/doorbell + CH9 stir
   protocol; implement the §3.6 item 4 handshakes on each side; run the
   Rust-Core1-against-stock-Core0 swap probe (and reverse). The protocol is
   fully documented and the hardware probe method is proven — this is the
   earliest end-to-end signal.
   **Architecture note (2026-12-04, from the CH3/CH5 census):** the stock
   Core 0 app reaches Core 1 by **direct calls into idm1 addresses** (the
   `QueueSlot*`/kit-app functions physically live in Core 1's ITCM; core0
   borrows Core 1's CPU for its own app legs). Consequence: the
   boot-level swap probe (CH1/CH2/CH4/CH5 init + ready stamp) is fully
   covered by the Rust Core 1 skeleton, but **app-level** stock-Core0
   pairing additionally requires address-pinned ABI shims at the vendor
   entry points (linker-placed exports in the Rust Core 1 image) — a P6
   swap-matrix work item, not a Phase 2 blocker.
3. Core 0 event layer + boot-sequence parity (P1 remainder): Embassy-native
   event primitives (§4 P1 rewrite + §1 design law). The
   `core0_tkernel_boot_tree.md` map pins the boot-order contract and the
   wake-latency/ordering acceptance tests — not the code shape.
4. Then P3 remainder (QSPI0 asset reader, SD/MSC on-device probes), P4
   remainder (USB-MIDI, USB Audio + crossbar, DIN MIDI — schedule the DIN
   MIDI + codec RE gap-probe bands **early**, they gate the most external
   surface), P5 full engine (longest pole; sequence by the C1 structural map
   and schedule the BMC DSP register band early).
5. P6 swap matrix + WCET profiling.

Open RE gaps, ranked by codegen dependency (updated 2026-12-04 — USB device
MMIO, SD/MMC, and Sub-CPU input framing CLOSED in code, §5.1/§5.4/§5.5;
**BMC DSP register semantics CLOSED in code** ledgers #727–#731: full
`CBmcDspDrv` CH7 leaf surface in `mmio/{dram_io,dsp_drv}.rs` — coef/env
band, literal x3 windows, data-memory sextet, page band, desc-list PROG
writer, mappers, `drv_init` bootstrap; physical probes deferred §5.9
#12/#13; **prog band window #337 fully CLOSED** ledgers #735–#742
(PROG/NOP writers, seg-pages façade, unique+seg façades, dram-io band,
FillDramIONopSeg, busy-byte fixes; **MIDI ring band CLOSED** #738/#741
— RX/TX/Msg rings + DrainFwd pack/flush + MsgSend9 producer in
`mmio/midi_rings.rs`, accessor band byte-verified on `idm1.bin` #747;
**CH3 relay pair + msg-slot producer CLOSED** #743–#745
(`ipc_queue::relay_*` twins + `msg_slot_post2/bytes`, copier direction
and twin-cursor offsets pinned by Capstone on-disk); **DIN MIDI byte
source CLOSED as a census** #748 (`RxByteToMidiRingPush` has zero
static callers and no literal in any extract image — runtime-dispatched
codegen module only; Core1 IRQ1 = default stub, so no UART IRQ):
**DIN UART *hardware init*
(panel-side probe + codec init scan; serial-chan registration law
CLOSED, register map §18 #749) → record **field-map mechanism CLOSED**
(#751–#759: Tpl 16-B descriptors, nibble packer, eval/clamp laws,
win-session records + B-variants #760, relay dispatch legs + vtab trio
#754/#761, record→SysEx 0x35E broadcast + kernel twins #758, stream
splitter #762 — the producer→relay→vtab→splitter chain is fully
pinned; rec-id→service binding **CLOSED as static code** #764/#766 —
171 `ParamTbl*ValGetSvc` services, all on the 12-B scan-record →
`TplFieldReadEval` chain #765, content = flash descriptor bands
#763 census, win-sweep + map-copy bands #767–#768, factory band +
grid/gate geometry #769/#771/#772 — console geometry: 64 units,
64 tracks, 500 track ids) → **SCB sample-stream band mapped**
#773 (signature `RPG68   `, 64 KiB-window chunk law, fill-cursor
legs; body transcription = P4/P5 work item) →
SYSCTRL bitmasks (probe-only; cold-boot path documented).**

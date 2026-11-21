# DISPLAY.md — Panel Link & Core 1 Bring-Up: Verified Findings

Trace session 2026-11-22 (display-link detour, extended). All addresses are in the
Ghidra program `App1_Main_decrypted.bin` unless noted. Verification = read-through of
decompiled bodies / instruction dumps / ROM pool-cell scans.

## TL;DR

1. The BMC-side serial link to the panel Sub-CPU (STM32G0) is the **SCI block at
   `0x4002_6000`** (control word), with its **pinmux at `0x4002_67xx`**, a tick-rate
   word at `+0x30`, and a TX-DMA doorbell at `+0x200`. It is driven by **App0**
   (panel scanner), **App0UPD** (`= Upd Sub Cpu =` update mode), the **mask ROM serial
   bootloader**, and Core 1's `Core1DevRegSetup`. Core 0's App1 image never touches it.
2. **No code in the vendor images writes SYSCTRL `0x4000_0000`.** Every Ghidra
   "xref" to `0x4000_0000` in App1/idm1/sdram1 is a **soft-float literal** (high word
   of double `2.0` = `0x4000_0000`, e.g. `__hardfp_pow`, `DpfTanbDispatcher`) or an
   SDRAM controller config value. Instruction scans of `C0_ITCM_KERNEL`, App0, App0UPD
   and BOOTSTUB for `movw/movt`-built `0x4000_00xx` values returned **zero hits**.
   Core 1 boots autonomously (mask ROM, QSPI chip 1 → ITCM `0x0110_0000`); Core 0's
   role is mailbox publication + DMA loading, not a reset-release write.

## 1. BMC → STM32G0 serial hop

### 1.1 SCI MMIO block (verified register facts)

| Address | Evidence | Semantics |
|---|---|---|
| `0x4002_6000` | named `g_dwMmioSciWd40026000` | SCI control word. App0UPD Sub-CPU-update init `FUN_OVL_APP0UPD::60002616`: `|= 0x110` (enable bits 4+8) then ~5000-iteration settle delay. |
| `0x4002_6010` bit0 | mask ROM `0x0120_3BF6`: pool cell `0x0120_3C50` = `0x4002_6030`, `subs r0,#0x30` → base, `ldr/orr/str [r0,#0x10] #1` | ROM serial-bootloader SCI enable (the "re-flash via serial bootloader commands" path). |
| `0x4002_6030` | named `g_dwClkRegWd40026030` | timer tick-rate (units/second) word: `App0TimerArm 0x0100_3728` computes `window_us * (reg/1_000_000)`. 29 xrefs incl. boot ROM + App1 `6001cbb6`, `60022xxx`. |
| `0x4002_6200` bit3 | App0 `0x0100_37B6`: `[r2,#0x200] \|= 8` where r2 = SCI base via pool `0x0100_39F0` | TX kick/doorbell, paired with DMA submit `bl 0x0100_8C24` using a 7-word param block on stack: word0 = `0x10C0_0000 \| (len16-1)`, word1 = channel code (pool `0x0100_3A00`), word2 = src ptr, word3 = `[SCI+4]` (device/DMA id). |
| `0x4002_6704`–`0x4002_67F0` | App0UPD handshake `FUN_OVL_APP0UPD::6002298`: `FUN__60023326(&DAT_4002_67xx, mode)` for ~40 words | **pinmux**: per-pin function words, modes `0x800/0x801/0x802/0x806/0xC01` (AF-select encoding). This is the SCI/pin group setup used by Sub-CPU update mode. |

Consumers: App0 band `0x0100_0C68/0x0100_30F0/0x0100_35A8/0x0100_376C` (panel link +
protocol), App0UPD `0x6000_2616/0x6000_5574/0x6003_052C`, boot ROM `0x0120_3BF6`,
BOOTSTUB, idm1 `0x0112_286C`, sdram1 `Core1DevRegSetup 0x6103_238C` + `0x6100_138x` +
`6108_16DA/16F4` (`[ctx+0x248] |= /&= 0x8000` — core1-side SCI state flag).
**Core 0 App1 (this image's app band) has zero SCI xrefs** — the panel link is
App0/core1-owned; App1 talks to it via the kit/MsgSlot/Periph12 path documented in
`docs/core0_tkernel_boot_tree.md` (display-link trace section).

### 1.2 Protocol sketch (App0 packet core; partial)

- App0 packet handlers: `0x0100_3144` (status/ID check: compares two state words via
  pools `0x0100_3450/0x3454/0x3458` → state/dev pointers; mismatch → alert `0x0100_5FD8`),
  `0x0100_3174` (main handler: command byte bound `cmp #0xF0` → invalid-id error
  `~0x10`; per-command bit tests `[r6]>>1`), `0x0100_35F0` (frame gate:
  `[ctx+4] == 0x400` → update-block path; uses `[ctx+0x1EC]` bit31, `[ctx+0x38]`).
- Panel event facts (from `docs/core0_boot_and_memory_architecture.md` §5): 2 ms
  matrix scan in the G0; press/release packets streamed over the link; logical button
  IDs parsed from lookup table `0x602CABA4`; boot-mode bitmask SRAM cell inspected by
  App1 cold-boot (`0x4002_6040` strap is hardware-only, *not* G0-provided).
- Update mode (`= Upd Sub Cpu =`, `[EXIT]` at cold boot): App0UPD overlay owns the
  transfer: pinmux init (`0x4002_67xx` words above), SCI enable (`|=0x110`), chunk
  framing gate `0x400`-byte blocks.

### 1.3 Not resolved (open work)

- Exact Sub-CPU packet framing/CRC-checksum bytes: the G0-side firmware is required.
  **The G0 image is not extractable from the shipped vendor files**: `RPG69_C0A_up.bin`
  payload is encrypted (C0 container), a Cortex-M0+ vector-table scan
  (SP ∈ `0x2000_xxxx`, reset ∈ `0x0800_xxxx` thumb) returned **zero candidates**, and
  no plaintext `Sub CPU`/`STM32` markers exist in the container.
- Suggested path to the exact protocol: extract the G0 image from a live device
  (SWD on the G0), or dump the Sub-CPU update traffic on a bench serial tap; the
  App0UPD band `0x6000_2298–0x6000_5FFF` (overlay `OVL_APP0UPD_60000000`) is the
  core0-side counterpart to decode framing (chunk=0x400, command words, acks).

## 2. Core 0 → Core 1 bring-up (Rust port notes)

### 2.1 What the vendor images actually do

1. **Loading is DMA-table driven** (documented `docs/core0_boot_and_memory_architecture.md`
   §4, §167): the loader services Core 1 with `idm1.bin → ITCM 0x0110_0000`
   (32-byte zero header + vector table at `0x0110_0020`), IPC block at
   `0x0114_0000`, `sdram1.bin → 0x6100_0000`. QSPI chain: Core 1/IDM1 continues on
   **flash chip 1** (`docs/toolchain_fingerprint_ac5.md` ~line 2870).
2. **Core 0 publishes the inter-core IPC mailbox** (verified bodies):
   - `KernelMainEntry 0x0100_8F28`: `g_pIpcCore1MboxHdr (0x60F0_0000) = 0x60F0_0008`
     (head self-link), `g_pIpcCore1MboxTail (0x60F0_0004) = 0x6100_0000`.
   - `InitIpcKernelPrep 0x0100_6044`: stores anchor `0x60F0_0008` into
     `g_pIpcCore1AnchorPtr (0x2000_03E0)`; clamps base ≥ `0x6000_0000`; registers the
     IPC mailbox handler entry `0x0100_5DAC` at ITCM word `0x0100_031C`.
   - `PoolZoneInitIpc 0x0100_544E`: carves the T-Kernel shared pool from
     `[0x60F0_0000 .. min(*0x60F0_0004, 0x6100_0000)]`.
   - `g_pC1IPCBase (0x0114_0000)` is consumed on the core1 side at `0x0110_0496`;
     App1 CRT0 (`0x6000_0052/0x6000_005C`) seeds it.
3. **Runtime core0↔core1 control** = KernelCtl block `0x4110_0000`:
   busy word `0x4110_0034`, DMA doorbell chan port `+0x40` / ack strobe `+0x50`
   (`Periph110DmaDoorbellLoop 0x0101_185E`), DSP IRQ-mask mirror `0x4110_0200`
   (idm1 `DspIrqNvicEnableAll 0x0112_DA8C` mirrors `g_dwDspIrqMaskWdBAC` there).
   `DspBootKick 0x0112_27E0` (kick word = 1 at core-A IPC base `0x4000_2030` /
   core-B `0x4003_1030`) targets the **DSP peripheral** IPC, not core 1's reset.

### 2.2 SYSCTRL conclusion

- `SYSCTRL 0x4000_0000..0x4000_0034`: **no verified writer exists in App1, C0 kernel,
  App0, App0UPD, BOOTSTUB, idm1, sdram1.** Every apparent xref resolves to
  soft-float constants (`0x4000_0000` = high word of double 2.0) or SDRAM-controller
  data values (`FUN_6005_03BC` writes it as a config word to `0x411c_E044`-style
  SDRAM block regs).
- Therefore Core 1's release from reset is performed by the **mask ROM / hardware**
  boot chain (it begins executing its QSPI-loaded ITCM image without an App1 write);
  the "Core 0 wakes Core 1 via SYSCTRL" line in
  `docs/core0_boot_and_memory_architecture.md` §6 describes the *custom patched-C1
  takeover scenario*, not a verified vendor instruction sequence.
- For mc-1r1: replicate (a) the loader DMA entries for idm1/sdram1/IPC, (b)
  `KernelMainEntry`-style mailbox publication at `0x60F0_0000/04/08` +
  `0x2000_03E0`, (c) KernelCtl busy/doorbell protocol at `0x4110_0000`. If a true
  software core1 re-reset is ever needed (warm restart), the SYSCTRL bitmask must be
  found by probing on hardware — it is **not recoverable from these images**.
- Clocking words seen on the SDRAM-controller path (not SYSCTRL):
  `0x4005_4000` (`g_dwUsbHwWinWd40054000`-named cell; boot ROM
  `0x0120_0170-0x0120_3AC6` + App0 `0x0100_342E-0x0100_3E5C` + idm1 `0x0112_2B74`
  heavy users) — the `0x4005_xxxx` window is used by boot ROM/App0/init; PLL offsets
  for the Rust port should be read from the boot ROM band `0x0120_0170` sequence.

## 3. Quick register card (for `mc-1r1/shared/src/memmap.rs`)

```
SCI_BASE          = 0x4002_6000   # control word (update-mode init sets bits 0x110)
SCI+0x10          = boot/tx enable bit0 (mask ROM serial bootloader)
SCI+0x30          = tick rate (units/sec) word
SCI+0x200 bit3    = TX-DMA kick
PINMUX_BASE       = 0x4002_6704   # per-pin AF words up to 0x4002_67F0, modes 0x800/0x801/0x802/0x806/0xC01
DMA_SUBMIT_FN     = App0 0x0100_8C24 (7-word param block; word0 = 0x10C0_0000 | (len-1))
IPC_MBOX_HDR      = 0x60F0_0000   # head self-link @ +8
IPC_MBOX_TAIL     = 0x60F0_0004   # = 0x6100_0000
IPC_ANCHOR_PTR    = 0x2000_03E0   # = 0x60F0_0008
C1_IPC_BASE       = 0x0114_0000
KERNELCTL_BASE    = 0x4110_0000   # +0x34 busy, +0x40 chan, +0x50 ack, +0x200 irq-mask mirror
DSP_IPC_COREA     = 0x4000_2000   # kick word @ +0x30 (DSP peripheral, not core1)
DSP_IPC_COREB     = 0x4003_1000
SYSCTRL_BASE      = 0x4000_0000   # NO verified vendor writer; bitmask unknown (probe on hw)
```

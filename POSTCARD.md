## postcard-rpc proposal

This is a general recommendation for debugging bare metal no-std Rust firmware on Corex-M4F processors. File paths and other specifics are not tailored to mc-1r1.

---

Below is a concrete three-crate layout (`icd`, `firmware`, and `host-cli`) demonstrating how to combine **`postcard-rpc`** over High-Speed USB bulk endpoints (`embassy-usb`), **width-aware `Peek`/`Poke**` with Cortex-M4 fault guarding, and a **retained-RAM panic buffer** that survives resets.

---

### 1. Shared `icd` Crate (`no_std`)

Both the Cortex-M4F firmware and the host CLI depend on this crate so wire types, endpoint paths, and max buffer sizes cannot drift.

```rust
#![no_std]

use postcard_rpc::{endpoints, topics, TopicDirection};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum AccessWidth {
    U8,
    U16,
    U32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum MemError {
    UnalignedAddress,
    InvalidLength,
    UnmappedOrFault,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PeekReq {
    pub addr: u32,
    pub count: u16, // Number of elements of `width`
    pub width: AccessWidth,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PokeReq<'a> {
    pub addr: u32,
    pub width: AccessWidth,
    pub data: &'a [u8], // Little-endian packed values
}

#[derive(Debug, Serialize, Deserialize)]
pub struct WriteChunkReq<'a> {
    pub offset: u32,
    pub data: &'a [u8],
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum RebootMode {
    Normal,
    SafeMode,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PanicReport<'a> {
    pub valid: bool,
    pub boot_count: u8,
    pub cfsr: u32, // Configurable Fault Status Register
    pub hfsr: u32, // HardFault Status Register
    pub bfar: u32, // BusFault Address Register
    pub message: &'a str,
}

endpoints! {
    list = ENDPOINT_LIST;
    omit_std = true;
    | EndpointTy      | RequestTy         | ResponseTy                 | Path              |
    | ----------      | ---------         | ----------                 | ----              |
    | PeekEndpoint    | PeekReq           | Result<[u8; 256], MemError>| "dbg/peek"        |
    | PokeEndpoint    | PokeReq<'a>       | Result<(), MemError>       | "dbg/poke"        |
    | WriteChunkEp    | WriteChunkReq<'a> | Result<u32, ()>            | "sd/write_chunk"  |
    | CommitImageEp   | u32               | Result<(), ()>             | "sd/commit_crc32" |
    | RebootEp        | RebootMode        | ()                         | "sys/reboot"      |
    | GetPanicEp      | ()                | PanicReport<'a>            | "sys/panic_dump"  |
}

topics! {
    list = TOPIC_LIST;
    direction = TopicDirection::ToHost;
    omit_std = true;
    | TopicTy     | MessageTy | Path       |
    | -------     | --------- | ----       |
    | DefmtTopic  | [u8; 256] | "logs/defmt" |
}

```

---

### 2. Retained-RAM Panic & Fault Capture (`firmware/src/retained.rs`)

Place a static struct in `.uninit` (non-zero-initialized SRAM) with a magic sentinel so it survives warm resets (`SCB::sys_reset()`) and watchdog resets without being wiped by `.bss` initialization.

```rust
use core::mem::MaybeUninit;
use core::panic::PanicInfo;
use core::sync::atomic::{AtomicBool, Ordering};

const PANIC_MAGIC: u32 = 0xDEAD_BEEF;

#[repr(C)]
pub struct RetainedState {
    pub magic: u32,
    pub boot_count: u8,
    pub cfsr: u32,
    pub hfsr: u32,
    pub bfar: u32,
    pub msg_len: u16,
    pub msg_buf: [u8; 256],
}

#[link_section = ".uninit.retained"]
static mut RETAINED: MaybeUninit<RetainedState> = MaybeUninit::uninit();

/// Call early in `main` before spawning tasks.
pub unsafe fn init_retained() -> &'static mut RetainedState {
    let ptr = core::ptr::addr_of_mut!(RETAINED) as *mut RetainedState;
    if (*ptr).magic != PANIC_MAGIC {
        ptr.write(RetainedState {
            magic: PANIC_MAGIC,
            boot_count: 0,
            cfsr: 0,
            hfsr: 0,
            bfar: 0,
            msg_len: 0,
            msg_buf: [0; 256],
        });
    }
    (*ptr).boot_count = (*ptr).boot_count.saturating_add(1);
    &mut *ptr
}

pub fn mark_boot_healthy() {
    unsafe {
        let ptr = core::ptr::addr_of_mut!(RETAINED) as *mut RetainedState;
        (*ptr).boot_count = 0;
    }
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    cortex_m::interrupt::disable();
    unsafe {
        let ptr = core::ptr::addr_of_mut!(RETAINED) as *mut RetainedState;
        let scb = &*cortex_m::peripheral::SCB::PTR;

        (*ptr).magic = PANIC_MAGIC;
        (*ptr).cfsr = scb.cfsr.read();
        (*ptr).hfsr = scb.hfsr.read();
        (*ptr).bfar = scb.bfar.read();

        // Format panic message into fixed buffer without heap
        let mut cursor = BufWriter { buf: &mut (*ptr).msg_buf, pos: 0 };
        let _ = core::fmt::write(&mut cursor, format_args!("{}", info));
        (*ptr).msg_len = cursor.pos as u16;
    }
    cortex_m::peripheral::SCB::sys_reset();
}

struct BufWriter<'a> {
    buf: &'a mut [u8],
    pos: usize,
}

impl core::fmt::Write for BufWriter<'_> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let bytes = s.as_bytes();
        let avail = self.buf.len().saturating_sub(self.pos);
        let n = bytes.len().min(avail);
        self.buf[self.pos..self.pos + n].copy_from_slice(&bytes[..n]);
        self.pos += n;
        Ok(())
    }
}

```

*(In `memory.x`, ensure `.uninit (NOLOAD) : { *(.uninit .uninit.*); } > RAM` is defined so the linker script doesn't zero it.)*

---

### 3. Safe `Peek` / `Poke` with BusFault Suppression (`firmware/src/mem_io.rs`)

On Cortex-M4F, setting `BFHFNMIGN` (bit 8 of `SCB->CCR`) causes a data BusFault during an unmapped MMIO read to be ignored by the exception unit while still latching `SCB->CFSR` (`PRECISERR` / `IMPRECISERR`), letting you catch invalid peripheral probes cleanly.

```rust
use core::ptr::{read_volatile, write_volatile};
use icd::{AccessWidth, MemError};

/// Validated address ranges (SRAM, SDRAM, and peripheral MMIO window)
fn is_allowed_range(addr: u32, byte_len: u32) -> bool {
    let end = match addr.checked_add(byte_len) {
        Some(e) => e,
        None => return false,
    };
    matches!(
        (addr, end),
        (0x2000_0000..=0x2008_0000, 0x2000_0000..=0x2008_0000) | // Internal SRAM
        (0x4000_0000..=0x5000_0000, 0x4000_0000..=0x5000_0000) | // Peripherals
        (0xC000_0000..=0xC200_0000, 0xC000_0000..=0xC200_0000)   // External SDRAM
    )
}

pub fn safe_peek(addr: u32, count: u16, width: AccessWidth, out: &mut [u8; 256]) -> Result<(), MemError> {
    let stride = match width {
        AccessWidth::U8 => 1,
        AccessWidth::U16 => 2,
        AccessWidth::U32 => 4,
    };
    if addr % stride != 0 {
        return Err(MemError::UnalignedAddress);
    }
    let total_bytes = (count as u32) * stride;
    if total_bytes == 0 || total_bytes > 256 {
        return Err(MemError::InvalidLength);
    }
    if !is_allowed_range(addr, total_bytes) {
        return Err(MemError::UnmappedOrFault);
    }

    cortex_m::interrupt::free(|_| unsafe {
        let scb = &*cortex_m::peripheral::SCB::PTR;
        // Clear any sticky BusFault status bits (bits 8..15 of CFSR)
        scb.cfsr.write(0x0000_FF00);
        // Temporarily ignore precise data BusFaults in privileged thread mode
        scb.ccr.modify(|r| r | (1 << 8)); // BFHFNMIGN
        cortex_m::asm::dsb();

        for i in 0..(count as u32) {
            let p = (addr + i * stride) as *const u8;
            let dst = (i * stride) as usize;
            match width {
                AccessWidth::U8 => {
                    out[dst] = read_volatile(p);
                }
                AccessWidth::U16 => {
                    let v = read_volatile(p as *const u16).to_le_bytes();
                    out[dst..dst + 2].copy_from_slice(&v);
                }
                AccessWidth::U32 => {
                    let v = read_volatile(p as *const u32).to_le_bytes();
                    out[dst..dst + 4].copy_from_slice(&v);
                }
            }
        }

        cortex_m::asm::dsb();
        let faulted = (scb.cfsr.read() & 0x0000_FF00) != 0;
        scb.cfsr.write(0x0000_FF00);
        scb.ccr.modify(|r| r & !(1 << 8));

        if faulted {
            Err(MemError::UnmappedOrFault)
        } else {
            Ok(())
        }
    })
}

```

---

### 4. Embassy Task Topology (`firmware/src/main.rs`)

Keep the debug transport at higher priority than experimental application tasks so an infinite loop in user DSP/driver code never starves the agent's control channel:

```rust
#[embassy_executor::main]
async fn main(spawner: Spawner) {
    let retained = unsafe { retained::init_retained() };

    // 1. Initialize clocks, USB HS peripheral, and SDHI DMA first
    let usb_driver = /* board USB HS driver */;
    let sd_storage = /* shared Mutex<CriticalSectionRawMutex, SdCard> */;

    // 2. Spawn the high-priority debug & RPC dispatcher immediately
    spawner.must_spawn(usb_rpc_task(usb_driver, sd_storage, retained));
    spawner.must_spawn(defmt_forwarder_task());

    // 3. Only spawn experimental application tasks if boot_count < 3
    if retained.boot_count < 3 {
        spawner.must_spawn(application_main_task(sd_storage));
        // Once application_main_task finishes initializing peripherals, it calls:
        // retained::mark_boot_healthy();
    } else {
        // Stay in SafeMode: USB harness stays alive so the agent can pull
        // GetPanicEp, inspect registers, and flash a fixed binary to SD.
        defmt::error!("Boot loop detected (count={}); holding in SafeMode", retained.boot_count);
    }
}

```

### Why This Works Well for Autonomous Agents

* **Zero manual recovery:** If the agent flashes firmware that panics or hits a HardFault during startup, the `#[panic_handler]` records `CFSR`/`HFSR`/`BFAR` + the panic string in `.uninit` RAM and resets. After 3 consecutive crashes, the firmware halts in `SafeMode` with USB still enumerating.
* **Deterministic CLI commands:** Your host Rust tool (`devctl`) exposes subcommands (`devctl panic-dump`, `devctl peek 0x40062000 --width 32 --count 16`, `devctl flash build/app.bin`, `devctl reboot`) that each send one `postcard-rpc` frame, await the typed response, and exit with status `0` or `1`.

Yes—having an immutable NOR-flash bootloader load the main firmware from the SD card directly affects **retained RAM**, **boot-loop fallback**, and **how the agent stages new firmware**, though it actually makes true bricking much harder if you structure the handoff properly.

Here is how each recovery mechanism interacts with an SD-booting architecture and what you need to adjust:

---

## Working with the bootloader

### 1. Retained RAM Across Bootloader Execution

A warm reset (`SCB::sys_reset()`) preserves SRAM contents as long as power isn't cycled, **but your NOR bootloader runs before your Rust `main()` does.**

* **What breaks:** If the NOR bootloader uses SRAM for its own `.bss`/`.data`, stack, or SD card read buffers, it will overwrite whatever region it touches—potentially clobbering your `RetainedState` panic dump.
* **The fix:** Place `.uninit.retained` at the **very top of SRAM** (or inside a dedicated TCM/backup SRAM block if your SoC exposes one) away from the bootloader's load/stack regions, and verify your bootloader's linker map doesn't zero all of SRAM on startup. If the bootloader does wipe main SRAM, you can fall back to storing the panic dump and boot counter in a small reserved raw sector (or `PANIC.BIN` file) on the SD card—though that won't capture faults that happen before the SDHI driver initializes.

---

### 2. Boot-Loop Fallback (Image Rollback vs. `SafeMode`)

If the agent flashes a binary that crashes before USB or `init_retained()` even runs (for example, a corrupt vector table, invalid `VTOR` alignment, or clock-tree hang), your Rust `SafeMode` check will never execute.

You have two ways to handle this cleanly depending on whether you can modify the NOR bootloader:

* **If you control the NOR bootloader (Best):** Implement an **A/B or `current` / `known_good` slot check** in the bootloader using a small state file or magic header on the SD card (or a hardware scratch register that survives warm reset):
1. Agent writes `app_next.bin` to the SD card and sets a `PENDING_TRIAL` flag.
2. On reset, the bootloader increments a trial counter, boots `app_next.bin`, and starts a hardware watchdog (IWDG).
3. Once your Rust firmware brings up USB `postcard-rpc` and completes initialization, it promotes `app_next.bin` → `app_good.bin` and clears `PENDING_TRIAL`.
4. If the firmware panics, HardFaults, or hangs before promoting itself, the watchdog resets the chip, the bootloader sees the trial failed, and it automatically loads `app_good.bin` instead.


* **If the NOR bootloader is stock / read-only:** It likely looks for a single fixed filename on the SD card (e.g., `FIRMWARE.BIN`). In that case:
* **Never overwrite `FIRMWARE.BIN` in place** while streaming chunks over USB—a USB disconnect or agent crash mid-transfer leaves a truncated binary on the SD card that permanently bricks auto-boot until someone pulls the SD card manually.
* Instead, stream chunks to `FIRMWARE.TMP`, verify the CRC32 on-device, and use an atomic rename (`FIRMWARE.BIN` → `FIRMWARE.BAK`, `FIRMWARE.TMP` → `FIRMWARE.BIN`) only inside `CommitImageEp`.
* Keep the `boot_count >= 3` `SafeMode` guard in your Rust startup: as long as your new binary reaches `main()` and `usb_rpc_task`, 3 consecutive panics in experimental driver code will still drop into `SafeMode` so the agent can inspect the panic dump and roll `FIRMWARE.BAK` back to `FIRMWARE.BIN`.



---

### 3. Hardware Watchdog (IWDG) Continuity

* **Check whether your NOR bootloader enables an independent watchdog:** On many ARM Cortex-M SoCs, once the IWDG is started, it **cannot be disabled** except by a full power-on reset (POR)—it continues ticking across warm resets (`SCB::sys_reset()`).
* If the NOR bootloader enables IWDG with a short timeout (e.g., 500 ms), your Rust firmware must start kicking the watchdog early in startup (before USB enumeration completes, which can take 100–300 ms on High-Speed USB) and inside your `usb_rpc_task` loop, or it will enter an endless reset loop.

---

### 4. Vector Table Relocation (`VTOR`) & HardFaults

Because the NOR bootloader starts at `0x0000_0000` (or `0x0800_0000`) and jumps to your SD-loaded image in SRAM/SDRAM:

* Ensure your Rust startup sets `SCB->VTOR` to the exact base address of your loaded image **before** enabling interrupts or spawning Embassy tasks.
* Note that `VTOR` on Cortex-M4F requires power-of-two alignment matching the vector table size (typically **512-byte aligned**, `#[repr(align(512))]`). If the agent accidentally alters the linker script or `.vector_table` alignment, the first SysTick or USB interrupt will jump to the NOR bootloader's fault handler instead of your Rust `#[panic_handler]`, bypassing your retained-RAM panic capture.

## Remote deploy laws (ledger #841, hardware-confirmed)

The build → push → reboot loop runs over `/dev/ttyACM0` (the console),
with the host tools `tools/serial_send.py` (file push) and
`tools/acm_cli.py` (one-shot command; keeps the read window open).

1. **Pointer law** (user-confirmed): the bootloader reads ONLY
   `/firmware/firmware.ini` (`[c0a] image = ...`, `[c1a] image = ...`).
   `/firmware/mc1r1.ini` and `/firmware/mc107.ini` are the user's
   backup TEMPLATES for swapping firmware by hand — they are read by
   nothing and MUST NOT be written by automation.
2. **Publish-settle law**: `send` verifies then publishes `.NEW` →
   final at SD write speed. `OK verify (publishing)` is INTERMEDIATE
   (#829); only `OK saved <path>` is terminal. A reboot issued between
   them can kill the rename mid-flight: the loader then boots the OLD
   pointer (observed 3× — three reboots ran the stale 68128 B image
   while a published `firmware.ini` pointed at the new file).
   Discipline: read `OK saved`, sleep ~10 s (measured: a boot 3 s
   after `OK saved` can still serve the OLD image — the rename
   finishes after the boot; a second, settled boot applies. If a
   deploy boots the old stamp once, REBOOT AGAIN BEFORE THEORISING;
   `ls` (sizes) + panel `BOOT: LOAD C0A <path>` are the zero-write
   discriminators.
3. **8.3 creation law (embedded-sdmmc 0.10.0), accepted 2026-12-05**:
   ALL device-side file creation is 8.3 — `open_file_in_dir` is bound
   by `ToShortFileName`; LFN is READ-only (`iterate_dir_lfn`), in this
   crate and in mc-101-boot's helper. Long names on the card exist
   because the HOST created them. So remote deploys use an 8.3
   image name (current convention: `/firmware/mc1r1/MC1R1.C0A`) and
   `firmware.ini` points at it (that ini write IS the deploy
   mechanism under this law). #840's console LFN parser stays
   (host-side convenience + future-ready). TODO: flip deploys to
   natural names when embedded-sdmmc gains LFN creation (vendor +
   implement LFN write entries, verify via MSC host `ls`).
3. **Invisible-boot law**: an ordinary reboot runs the SD image named
   by `firmware.ini`; if that load fails the loader falls back
   silently — `ver` (build identity + uptime) and a benign
   `poke`/`peek` round-trip are the cheap "which image am I talking
   to" check after every deploy. RAM contents identical across a
   "boot" (same word at a scratch address) = the same image ran.
4. **Self-reload deploy law (#852/#852b, proven on v0.3.0)**: the
   standard deploy is `flash [path]` (default `/firmware/mc1r1/
   MC1R1.C0A`): the running image streams + CRC-verifies the card
   container into SDRAM staging (`0x6010_0000`), relocates over the
   live image from the ITCM stub, and enters via the loader handoff
   law: `bx (0x6000_0000|1)` — payload offset 0 is `.text.entry`
   CODE, NOT a vector table (vectors live in ITCM; reading SP/PC
   from payload base jumps to garbage, the #852b bug) — with
   `MSP = 0x0105_0800`, SysTick off, NVIC ICER0/1/2 cleared,
   BASEPRI 0. A bad image => retained panic dump + SafeMode park
   (#848/#850); `poweroff` + button = loader-level escape.
5. **Warm-reboot law (#849, user-confirmed)**: console `reboot`
   (AIRCR SYSRESETREQ, swapped key) resets **Core 0 only**: the core
   re-enters `Reset_Handler` on the RAM/ITCM image, USB re-enumerates
   (detach+attach — what the #838 test observed), but the Boot ROM,
   App0, and mc-101-boot NEVER run: the SD card is never re-read and
   flash is never touched. Consequences: deploying a pushed image
   requires a FULL boot = SCI soft power-off (`poweroff` command,
   safe_shutdown, mc-101-boot off-switch law) + panel power button;
   census `B` boot-count increments on warm resets (SRAM0 survives);
   "ver answers old stamp after reboot" = core warm reset, not a
   loader fault. The remote deploy loop: build -> push -> `poweroff`
   -> user presses power -> `ver`.
6. **Console-read discipline**: replies stream only while a reader
   holds the port; `acm_cli.py` opens, sends, and reads for N s.
   A bare `echo cmd > ttyACM0` with no reader is invisible by design.
7. **Core 1 hands-free deploy law (#862)**: `c1flash [path]` (default
   `/firmware/mc1r1/MC1R1.C1A`) — no power, no card, no button. Core 0
   stages the C1A prefix into SDRAM staging (`flash::STG`), validates
   the QSPI TOC, posts a C1RELOC record on window A (the census re-posts
   it — the census never owns it). Core 1's consumer leg acks (C1ACK),
   copies staged `sdram1` from ITCM1, then copies the `idm1` payload via
   the fixed trampoline page (`link.x .tramp` @ `0x0113_F000`; `idm1.bin`
   is the full 256 KiB ITCM1 span) and jumps the new MSP + Reset. CH2
   round 2 passes: the `D0` marker persists, so Core 1's ack-spin takes
   it immediately. Completion: the census S word drops to the new stamp
   stream (the ack opens the continuity grace); watch `peek 40048008 1`.
   Bootstrap: the FIRST #862-era C1A needs one full boot (button); from
   then on the loop is fully remote: `send` → `c1flash` → `peek`.

## Stage 2: retained panic dump + SafeMode (ledger #848, relocated #850)

Retained block: 256 B at `0x2001_FF00` (SRAM0 TOP band). Layout +
accessors: `shared::mmio::nvic` (`RET_*` slots). Hardware law
measured #850: Core 0 warm reset CLEARS the SRAM0 mid band
(0x2001_8000 pokes read 0 at the next `Reset_Handler`) while the top
band survives (0x2001_FF00/FFF0 sentinels persisted) — #848's mid-band
placement was wrong and is relocated. A FULL boot (loader runs, its
stack lives at the top) may scramble the band: magic dies, count
restarts, panic record clears — acceptable, full boots reload the
image and the record is consumed after the panic's WARM auto-reboot.

Flow: panic (thread context) -> record {MSP, CFSR/HFSR/BFAR/MMFAR,
file ptr + line, 64 B message, boot seq} -> panel `BOOT=<cnt> P` ->
auto warm-reboot (proven swapped-key sequence). Console reads it back
after re-enumeration: `dump`. Self-test: `panic` command (answers
first, crashes after 300 ms).

SafeMode: `boot_tick` (Reset_Handler) sees the PREVIOUS session died
before its census heartbeat -> this boot parks on panic (soft-power
law alive, no reboot loop) and paints `SAFE MODE BOOT`. Reaching the
census heartbeat at all clears the chain.

Panel law refinement: the old `FAULT: PANIC / ADDR=` banner read the
panic-time MSP as an exception frame — garbage (`ADDR=43DE000E`);
the HardFault path keeps its stacked-frame decode, the panic path
now shows boot count + dump-presence instead.

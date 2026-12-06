//! MC-101 Core 1 ("mc1r1-core1") — Unified ITCM + SDRAM Bare-Metal Firmware.
//!
//! Linked as a single ELF and split by `xtask` into `idm1.bin` (`0x0110_0000`)
//! and `sdram1.bin` (`0x6100_0000`) for stock `RPG69_C1A_up.bin` QSPI TOC
//! compatibility:
//! - `idm1.bin`: 32-byte zero header at `0x0110_0000..0x0110_001F`, Cortex-M4
//!   vector table at `0x0110_0020` (`MSP = 0x200A_91C8`), hot code/ISRs.
//! - `sdram1.bin`: 32-byte zero header at `0x6100_0000..0x6100_001F`, cold DSP
//!   code/tables starting at `0x6100_0020` (`#[link_section = ".sdram.*"]`).
//! - `.data`/`.bss` reside strictly in Core 1's SRAM window (`0x2002_0000+`),
//!   never overlapping Core 0's `0x2000_0000..0x2001_FFFF`.

#![no_std]
#![no_main]

use core::panic::PanicInfo;
use core::sync::atomic::Ordering;
use mc1r1_shared::ipc::{dsb, dmb, wfi, HelloMailbox, StockQ, C1ACK_MAGIC, C1RELOC_MAGIC, HELLO_MAGIC};
use mc1r1_shared::memmap::{CORE1_INITIAL_MSP, SCI_BASE, enable_fpu};
use mc1r1_shared::mmio::{self, audio_rings, doorbell, ipc_lanes};
use mc1r1_shared::sram;

extern "C" {
    static __sidata: u32;
    static mut __sdata: u32;
    static mut __edata: u32;
    static mut __sbss: u32;
    static mut __ebss: u32;
}

#[repr(C)]
pub union Vector {
    handler: unsafe extern "C" fn(),
    reserved: u32,
}

/// Core 1 Cortex-M4 Vector Table (placed at `0x0110_0020`).
#[link_section = ".vector_table"]
#[no_mangle]
pub static VECTOR_TABLE: [Vector; 16] = [
    Vector { reserved: CORE1_INITIAL_MSP },    // 0: Initial MSP (0x200A_91C8)
    Vector { handler: Reset_Entry },           // 1: Reset
    Vector { handler: Default_Handler },       // 2: NMI
    Vector { handler: HardFault_Handler },     // 3: HardFault
    Vector { handler: Default_Handler },       // 4: MemManage
    Vector { handler: Default_Handler },       // 5: BusFault
    Vector { handler: Default_Handler },       // 6: UsageFault
    Vector { reserved: 0 },                    // 7: Reserved
    Vector { reserved: 0 },                    // 8: Reserved
    Vector { reserved: 0 },                    // 9: Reserved
    Vector { reserved: 0 },                    // 10: Reserved
    Vector { handler: Default_Handler },       // 11: SVCall
    Vector { handler: Default_Handler },       // 12: DebugMonitor
    Vector { reserved: 0 },                    // 13: Reserved
    Vector { handler: Default_Handler },       // 14: PendSV
    Vector { handler: SysTick_Handler },       // 15: SysTick (tick pump)
];

/// 1 ms tick pump — increments `g_dwIpcStateWord` (sram cell
/// `0x2008_00D4`) exactly like the vendor `TickHeartbeatPump 0x011019BC`
/// legs drive it (core0_tkernel_boot_tree #281); the boot WFI gate and
/// heartbeat loop consume it.
#[no_mangle]
pub unsafe extern "C" fn SysTick_Handler() {
    let w = mmio::reg_read(sram::IPC_STATE_WORD);
    mmio::reg_write(sram::IPC_STATE_WORD, w.wrapping_add(1));
}

#[no_mangle]
pub unsafe extern "C" fn Reset_Entry() {
    Reset_Handler()
}

#[no_mangle]
pub unsafe extern "C" fn Reset_Handler() -> ! {
    // 1. Copy .data from ITCM1 load image to Core 1 SRAM (0x2002_0000+).
    let mut src = &__sidata as *const u32;
    let mut dst = &raw mut __sdata;
    let data_end = &raw mut __edata;
    while dst < data_end {
        core::ptr::write_volatile(dst, core::ptr::read_volatile(src));
        src = src.add(1);
        dst = dst.add(1);
    }

    // 2. Zero-initialize .bss in Core 1 SRAM.
    let mut bss = &raw mut __sbss;
    let bss_end = &raw mut __ebss;
    while bss < bss_end {
        core::ptr::write_volatile(bss, 0);
        bss = bss.add(1);
    }

    // 3. Enable FPU (CP10/CP11 + lazy stacking) before any hard-float code.
    enable_fpu();

    core1_main()
}

/// Core 1 boot contract (PLAN §3.6 swap-in requirements + verified
/// `Core1BootInit 0x01101A1A` boot sequence, boot-tree band #281):
/// PINMUX/SCI bring-up, 1 ms SysTick tick pump, late-init slot-window
/// setup, CH2 boot handshake, then the DSP-ready stamp + heartbeat loop.
fn core1_main() -> ! {
    // PLAN §3.6 item: PINMUX + `SCI |= 0x31` (verified legs below).
    // SAFETY: boot-time exclusive MMIO; never touches the 0x4002_6468/646C
    // power-off registers.
    unsafe { init_pinmux_and_sci() };

    // Core1BootInit step 2 (C1BootSystickGateL1 0x01101A48): 1 ms reload
    // from g_dwCore1TickRateHz, gate < 0x1000_0000, SHP byte 0x20,
    // CALIB = 0, CTRL = 7.
    unsafe {
        let reload = (mmio::reg_read(sram::CORE1_TICK_RATE) / 1000)
            .wrapping_sub(1)
            .min(0x0FFF_FFFF);
        mmio::reg_write(0xE000_E014, reload); // SYSTICK_LOAD
        core::ptr::write_volatile(0xE000_ED23 as *mut u8, 0x20); // SHPR3 SysTick prio
        mmio::reg_write(0xE000_E018, 0); // SYSTICK_CALIB
        mmio::reg_write(0xE000_E010, 7); // SYSTICK_CTRL: enable + irq + core clock
    }

    // DspBootKick(1) (0x011227E0, ledger #320): the core-B DSP IPC mailbox
    // kick word `0x4003_1030 = 1` (core A twin = 0x4000_2030).
    unsafe { mmio::reg_write(0x4003_1030, 1) };

    // NVIC IRQ6 priority byte 0x10 (g_pdwNvicIprIrq6LitA 0x01101C54
    // = 0xE000_E006 + 0x400 fold -> 0xE000_E406, Core1BootInit late phase).
    // Enable (ISER) rides its Phase 5 stir consumer, like the vendor demo IRQ.
    unsafe { core::ptr::write_volatile(0xE000_E406 as *mut u8, 0x10) };

    // SvcInitLateD 0x0111EAD4 (cross_core §5.1): slot-window base cell,
    // 0x2000-slot {0,0,0,2,0,0,0,0} template, timer 0x84, init flag,
    // then the CH2 handshake post (+ ack-wait leg, cross_core §4).
    unsafe {
        mmio::reg_write(sram::SLOT_BASE_PTR, doorbell::SLOT_WIN as u32);
        doorbell::slots_init();
        doorbell::timer_init();
        mmio::reg_write(sram::QUEUE_INIT_FLAG, 1);
        ipc_lanes::hsk_post();
        ipc_lanes::hsk_ack_wait();
        dsb();
    }

    let mbox = unsafe { HelloMailbox::get() };

    // Wait until Core 0 initializes the bring-up mailbox.
    while mbox.magic.load(Ordering::Acquire) != HELLO_MAGIC {
        core::hint::spin_loop();
    }

    // Jump from ITCM1 (idm1.bin) into SDRAM1 (sdram1.bin) to post the greeting,
    // proving both Core 1 ITCM and Core 1 SDRAM loaded and executed.
    sdram1_entry(mbox)
}

/// Replicates the verified `Core1BootModeSvc` (`0x6100_0C40`) pinmux writes
/// and `Core1DevRegSetup` (`0x6103_238C`) `SCI |= 0x31` enable from
/// `mc-1r1/DISPLAY.md` §4.3 so the panel/SCI link comes up (PLAN §3.6
/// swap-in requirement — Core 1 owns this leg).
///
/// Note: Never touches `0x4002_6468`/`0x4002_646C` (MC-101 power-off minefield).
#[link_section = ".sdram"]
#[inline(never)]
unsafe fn init_pinmux_and_sci() {
    #[inline(always)]
    unsafe fn wr(addr: usize, val: u32) {
        core::ptr::write_volatile(addr as *mut u32, val);
    }

    // 0x4002_65B0..=0x4002_65EC (stride 4) = 0xC01
    let mut a = 0x4002_65B0usize;
    while a <= 0x4002_65EC {
        wr(a, 0xC01);
        a += 4;
    }

    // 0x4002_6600..=0x4002_6638 (stride 4) = 0x801
    a = 0x4002_6600;
    while a <= 0x4002_6638 {
        wr(a, 0x801);
        a += 4;
    }
    wr(0x4002_6640, 0x801);
    wr(0x4002_6648, 0x801);
    wr(0x4002_664C, 0x801);
    wr(0x4002_6650, 0x801);
    wr(0x4002_6654, 0x801);

    // 0x4002_6704..=0x4002_6758 (stride 4) = 0x801, 0x4002_6768 = 0x801
    a = 0x4002_6704;
    while a <= 0x4002_6758 {
        wr(a, 0x801);
        a += 4;
    }
    wr(0x4002_6768, 0x801);

    // 0x4002_6780..=0x4002_67BC (stride 4) = 0xC01
    a = 0x4002_6780;
    while a <= 0x4002_67BC {
        wr(a, 0xC01);
        a += 4;
    }

    // 0x4002_67C0..=0x4002_67F0
    wr(0x4002_67C0, 0x801);
    wr(0x4002_67C4, 0x801);
    wr(0x4002_67C8, 0x800);
    wr(0x4002_67CC, 0x800);
    wr(0x4002_67D0, 0x802);
    wr(0x4002_67D4, 0x802);
    wr(0x4002_67D8, 0x802);
    wr(0x4002_67DC, 0x806);
    wr(0x4002_67E0, 0x801);
    wr(0x4002_67E4, 0x801);
    wr(0x4002_67E8, 0x801);
    wr(0x4002_67EC, 0x801);
    wr(0x4002_67F0, 0x801);

    // SCI control enable: 0x4002_6000 |= 0x31
    let sci = SCI_BASE as *mut u32;
    let cur = core::ptr::read_volatile(sci);
    core::ptr::write_volatile(sci, cur | 0x31);
    dsb();
}

/// Core 1 SDRAM DSP entry point at `0x6100_0000` (extracted into `sdram1.bin`).
/// Runs the `Core1BootInit` tail: "CORE1 DSP Ready" stamp +
/// `g_dwCore1DspReadyFlag = 1` (0x2008_00D8), then the heartbeat loop
/// (`SdHeartbeatKick 0x0112474E` leg = audio-ring heartbeat counter,
/// cross_core §8; wfi wakes on the 1 ms SysTick pump).
#[link_section = ".sdram.entry"]
#[no_mangle]
#[inline(never)]
pub extern "C" fn sdram1_entry(mbox: &mut HelloMailbox) -> ! {
    mbox.post_from_core1(b"Hello from C1!");
    unsafe {
        mmio::reg_write(sram::CORE1_DSP_READY_FLAG, 1);
        dsb();
    }
    // #861: stock-queue producer state (window A, stamp counter 1-based).
    let stockq = StockQ::window_a();
    let mut seq: u32 = 1;
    let mut beat: u32 = 0;
    // #862: control-plane consumer record buffer (c1flash relocation).
    let mut crec = [0u32; 12];
    loop {
        unsafe {
            audio_rings::heartbeat_kick();
            // CH5 drain: the vendor fires this from the slot-9 stir; the
            // Rust v1 loop polls it each 1 ms tick (no stir wiring needed
            // until the Phase 5 IRQ layer).
            doorbell::drain_dispatch();
            // Drain pump `DspCmdDrainWait 0x01121706` (#318): the vendor
            // evaluates the timer target every tick and clears the pause
            // bytes + re-kicks; a dispatch `Timeout` sets pause byte[0],
            // which ONLY this pump clears, so the polling loop must run it
            // too. STIR vector 9 = "MTCB_CTRL" (kernel stir slot 9, boot
            // tree #319); the write is inert until the IRQ layer enables
            // the vector.
            doorbell::drain_wait_release(9);
            // #861 stock-queue producer: one 12-word stamp record every
            // ~10 ticks over window A (`IpcSendPacket` law, `StockQ`).
            // Full window = drop (the consumer stalling shows as a frozen
            // census S word, `E` marker).
            beat = beat.wrapping_add(1);
            if beat % 10 == 0 {
                if stockq.post(seq).is_some() {
                    seq = seq.wrapping_add(1);
                }
            }
            // #862 control-plane consumer: a C1RELOC record = "the new
            // C1A payload is staged; copy it and reboot into it". This
            // is the hands-free Core 1 deploy leg (no power, no card).
            if let Some(w0) = stockq.recv(&mut crec) {
                if w0 == C1RELOC_MAGIC {
                    c1_relocate(&stockq, &crec);
                }
            }
        }
        wfi();
    }
}

#[no_mangle]
pub unsafe extern "C" fn HardFault_Handler() {
    loop {
        wfi();
    }
}

#[no_mangle]
pub unsafe extern "C" fn Default_Handler() {
    loop {
        wfi();
    }
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {
        wfi();
    }
}

// ---------------------------------------------------------------------------
// Hands-free Core 1 relocation (ledger #862)
//
// The #852 self-reload law applied per-core: Core 0 stages the C1A
// payload prefix in SDRAM and posts a C1RELOC record; this leg copies
// the new `sdram1` image (runs from ITCM1, safe), then calls the
// fixed-address trampoline in the ITCM1 top page — outside the copied
// payload range — which copies the new `idm1` payload to `0x0110_0000`
// and enters it via MSP + Reset from the new vector table. The new
// image re-runs the full boot contract (CH2 round 2 passes: the Core 0
// ack marker `D0` already carries `HSK_MARKER`, so Core 1's ack spin
// takes it immediately).
// ---------------------------------------------------------------------------

/// Copy ceiling for the trampoline: the payload range below its own page.
const TRAMP_COPY_MAX_WORDS: usize = (0x0113_FC00 - 0x0110_0000) / 4;
/// Guard ceiling for the `sdram1` copy (payload is ~1.3 KiB; a corrupt
/// record must never stream past the SDRAM1 image band).
const SDRAM1_COPY_MAX_WORDS: usize = 0x0001_0000;

/// Relocation entry (`C1RELOC` record: `[tag, stage, idm_off, idm_len,
/// sd_off, sd_len, ..]`). Diverges into the new image.
unsafe fn c1_relocate(q: &StockQ, rec: &[u32; 12]) -> ! {
    // Last words on the old image: ack the record (retry while the
    // census drains stamps), so Core 0 and the host see the handover.
    let ack = [C1ACK_MAGIC, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    let mut tries = 0u32;
    while q.post_batch(&ack).is_none() {
        tries += 1;
        if tries > 2000 {
            break; // Census stalled: relocate un-acknowledged anyway.
        }
    }

    let stage = rec[1] as usize;
    let (idm_off, idm_len) = (rec[2] as usize, rec[3] as usize);
    let (sd_off, sd_len) = (rec[4] as usize, rec[5] as usize);

    // Phase 1 (runs from ITCM1): stage -> SDRAM1.
    let sd_words = (sd_len / 4).min(SDRAM1_COPY_MAX_WORDS);
    let sd_src = (stage + sd_off) as *const u32;
    let mut i = 0;
    while i < sd_words {
        core::ptr::write_volatile((mc1r1_shared::memmap::CORE1_SDRAM_BASE + i * 4) as *mut u32, core::ptr::read_volatile(sd_src.add(i)));
        i += 1;
    }
    dmb();

    // Phase 2: the trampoline copies idm1 (capped below its own page)
    // and jumps the new MSP + Reset.
    let words = (idm_len / 4).min(TRAMP_COPY_MAX_WORDS);
    c1_reloc_tramp((stage + idm_off) as *const u32, words, mc1r1_shared::memmap::CORE1_ITCM_BASE)
}

/// The #862 trampoline: resident at the fixed ITCM1 top page
/// (`link.x .tramp` @ `0x0113_FC00`), outside the copy range, so it
/// survives copying the payload over `0x0110_0000`.
#[link_section = ".tramp"]
#[no_mangle]
pub unsafe extern "C" fn c1_reloc_tramp(src: *const u32, words: usize, vec: usize) -> ! {
    let mut i = 0;
    while i < words {
        core::ptr::write_volatile(
            (vec + i * 4) as *mut u32,
            core::ptr::read_volatile(src.add(i)),
        );
        i += 1;
    }
    dsb();
    let msp = core::ptr::read_volatile(vec as *const u32);
    let reset = core::ptr::read_volatile((vec + 4) as *const u32);
    core::arch::asm!(
        "msr MSP, r1",
        "bx r2",
        in("r1") msp,
        in("r2") reset,
        options(noreturn)
    );
}

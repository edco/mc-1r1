//! MC-101 Core 1 ("mc1r1-core1") — Unified ITCM + SDRAM Bare-Metal Firmware.
//!
//! Linked as a single ELF and split by `xtask` into `idm1.bin` (`0x0110_0000`)
//! and `sdram1.bin` (`0x6100_0000`) for stock `RPG69_C1A_up.bin` QSPI TOC
//! compatibility:
//! - `idm1.bin`: Cortex-M4 vector table at `0x0110_0000` (`MSP = 0x200A_91C8`),
//!   hot code/ISRs.
//! - `sdram1.bin`: cold DSP code/tables starting at `0x6100_0000`
//!   (`#[link_section = ".sdram.*"]`).
//! - `.data`/`.bss` reside strictly in Core 1's SRAM window (`0x2002_0000..0x2008_0000`),
//!   never overlapping Core 0's `0x2000_0000..0x2001_FFFF` or the `0x2008_0000+`
//!   shared contract cells.

#![no_std]
#![no_main]

mod audio_poc;
mod dsp_gen;
mod dsp_gen_seg1458;
mod dsp_manifest;
mod dsp_runtime;
mod eram;
mod fx_engine;
mod fx_swap;
mod idm_edm;
mod looper;
mod metronome;
mod partial_ctl;
mod pcm_gen;
mod routing;
mod usb_audio_dsp;
mod voice_mgr;

use core::panic::PanicInfo;
use core::sync::atomic::Ordering;
use mc1r1_shared::ipc::{dsb, wfi, HelloMailbox, StockQ, HELLO_MAGIC};
use mc1r1_shared::ipc_msg::{C0Cmd, C1Event};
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

/// Core 1 Cortex-M4 Vector Table (placed at `0x0110_0000`).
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
    // Dedicated SPSC windows:
    // - Window A (`0x4004_8000`): Core 1 -> Core 0 (`C1Event` telemetry & acks)
    // - Window B (`0x4004_8128`): Core 0 -> Core 1 (`C0Cmd` commands)
    let tx_q = StockQ::window_a();
    let rx_q = StockQ::window_b();
    let mut tx_seq: u32 = 1;
    let mut beat: u32 = 0;
    let mut rx_rec = [0u32; 12];
    let mut dsp = dsp_runtime::DspDriver::new();
    let mut tone_on = false;
    let mut tone_gain: f32 = 0.25;
    let mut voices = mc1r1_shared::synth_state::VoiceAllocator::<4>::new();
    let mut voice_mgr = voice_mgr::VoiceManager::new();
    let mut fx_engine = fx_engine::FxEngine::new();
    let mut metronome = metronome::Metronome::new();
    let mut looper = looper::LooperEngine::new();
    let mut project = mc1r1_shared::synth_state::ProjectState::new();
    wet_seg1458_energize(&mut dsp);
    // Continuous scan-pin table (WET-1458 Phase-3, WET_TASKREG_SPEC.md s10,
    // `C0Cmd::DspScanPin`): the scan scheduler hardware re-publishes its own
    // idle connect state (V12-V17: `0x310 = 0xF0xx_xxxx` every wave), so a
    // live connect/flag/arm must be re-issued at frame rate (ipc law "every
    // later command re-issues the owner writes"). Entries published by the
    // 1 ms tick below; owner-side writes (M4 law), same vendor gates.
    let mut scan_pins: [(u8, u16, u32); 12] = [(0, 0, 0); 12];
    let mut n_pins: usize = 0;
    fn scanpin_gate(chan: u8, reg_off: u16, word: u32) -> bool {
        // Mirrors the DspSlotCtl vendor gates (SetExeMode 0x0112D9BC,
        // SetDspFlag 0x0112C30A, DspFlagOrStore 0x0112C2F6 + 0x5CE law).
        match reg_off {
            0x310 => {
                let ref_type = word >> 28;
                let mode = (word >> 24) & 0xF;
                ref_type <= 8
                    && matches!(mode, 0 | 2 | 3)
                    && !(mode == 2 && (chan == 4 || chan == 5))
                    && (word & 1) == 0
            }
            0x318 => (word >> 28) <= 8,
            0x004 => chan == 6 && word & 0xFFFF_0000 == 0x2700_0000,
            _ => false,
        }
    }
    fn scanpin_publish(chan: u8, reg_off: u16, word: u32) {
        if let Some(hw) = mc1r1_shared::dspprobe::dsp_hw_map(chan) {
            unsafe {
                if reg_off == 0x004 {
                    // Global sys flag: SRAM shadow mirror + MMIO (dual-write
                    // law, DspFlagOrStore 0x0112C2F6: g_dwDspFlagWordBA0 |=
                    // then 0x4110_0004; published as absolute owner value).
                    mmio::reg_write(mc1r1_shared::sram::DSP_FLAG_WORD, word);
                    mmio::reg_write(0x4110_0004, word);
                } else {
                    mmio::reg_write(hw.ctl_base + reg_off as usize, word);
                }
                dsb();
            }
        }
    }
    loop {
        unsafe {
            audio_rings::heartbeat_kick();
            doorbell::drain_dispatch();
            doorbell::drain_wait_release(9);

            // Drain Core 0 -> Core 1 commands from Window B.
            while rx_q.recv(&mut rx_rec).is_some() {
                if let Some((cmd_seq, cmd)) = C0Cmd::decode(&rx_rec) {
                    let ack = match cmd {
                        C0Cmd::Ping { cookie } => Some(C1Event::CmdAck {
                            ack_seq: cmd_seq,
                            status: 0,
                            detail: cookie,
                        }),
                        C0Cmd::DspProbe {
                            prog_words,
                            read_off,
                            read_words,
                        } => {
                            let ok = dsp.cold_boot_init();
                            // G9.5: the read spec picks the postamble.
                            // Bank-0 read_off keeps the historic register
                            // postamble bit-identical; bank-addressed
                            // read_offs (param window C.., hardware
                            // region E.., DPC A.., IOMD 6..) generate an
                            // ld-cells->r0..r7 + st-scratch postamble
                            // (shared::dspprobe, host-tested).
                            let plan = mc1r1_shared::dspprobe::read_plan(
                                read_off, read_words,
                            );
                            let n_hw = (prog_words as usize).min(32);
                            let r_cnt = plan.read_words;
                            const TOTAL_W32: usize = 64;
                            let mut saved = [0u32; TOTAL_W32];
                            const PREAMBLE: [u16; 26] = [
                                0x0C03, 0x0FE0, 0xA000,
                                0x0C03, 0x1FE0, 0xA001,
                                0x0C03, 0x2FE0, 0xA002,
                                0x0C03, 0x3FE0, 0xA003,
                                0x0C03, 0x4FE0, 0xA004,
                                0x0C03, 0x5FE0, 0xA005,
                                0x0C03, 0x6FE0, 0xA006,
                                0x0C03, 0x7FE0, 0xA007,
                                0x0001, 0x0001,
                            ];
                            let mut hw_buf = [0x0001u16; TOTAL_W32 * 2];
                            let mut pos = 0usize;
                            for &w in &PREAMBLE {
                                hw_buf[pos] = w;
                                pos += 1;
                            }
                            unsafe {
                                let stg = mc1r1_shared::ipc_msg::IPC_STAGING_BASE as usize;
                                let mut k = 0usize;
                                while k < n_hw {
                                    let w32 = mmio::reg_read(stg + (k / 2) * 4);
                                    let hw = if (k & 1) == 0 {
                                        (w32 >> 16) as u16
                                    } else {
                                        (w32 & 0xFFFF) as u16
                                    };
                                    hw_buf[pos] = hw;
                                    pos += 1;
                                    k += 1;
                                }
                                for &w in plan.postamble[..plan.post_len].iter() {
                                    hw_buf[pos] = w;
                                    pos += 1;
                                }
                                let ctl_run = 0x4110_8310usize;
                                let prg = 0x4186_0000usize;
                                mmio::reg_write(ctl_run, 0x2000_0000);
                                dsb();
                                let mut i = 0usize;
                                while i < TOTAL_W32 {
                                    saved[i] = mmio::reg_read(prg + i * 4);
                                    let w32 = ((hw_buf[i * 2] as u32) << 16) | (hw_buf[i * 2 + 1] as u32);
                                    mmio::reg_write(prg + i * 4, w32);
                                    i += 1;
                                }
                                dsb();
                                mmio::reg_write(ctl_run, 0x3000_0000);
                                dsb();
                                for _ in 0..200_000u32 {
                                    core::hint::spin_loop();
                                }
                                mmio::reg_write(ctl_run, 0x2000_0000);
                                dsb();
                                let mut r = 0usize;
                                while r < r_cnt {
                                    // Bank-0 mirror law (shared::dspprobe):
                                    // register mode reads `read_off..`; bank
                                    // mode reads the scratch landing cells.
                                    let idx = mc1r1_shared::dspprobe::mirror_index(&plan, r) * 4;
                                    mmio::reg_write(stg + 0x1000 + r * 4, mmio::reg_read(0x4180_0000 + idx));
                                    mmio::reg_write(stg + 0x1100 + r * 4, mmio::reg_read(0x4180_4000 + idx));
                                    r += 1;
                                }
                                let mut j = 0usize;
                                while j < TOTAL_W32 {
                                    mmio::reg_write(prg + j * 4, saved[j]);
                                    j += 1;
                                }
                                dsb();
                                mmio::reg_write(ctl_run, 0x3000_0000);
                                dsb();
                            }
                            Some(C1Event::CmdAck {
                                ack_seq: cmd_seq,
                                status: if ok { 0 } else { 2 },
                                detail: prog_words as u32,
                            })
                        }
                        C0Cmd::DspLoad {
                            chan,
                            prog_words,
                            zero_dt: _,
                            word_off,
                        } => {
                            let ok = dsp.cold_boot_init();
                            let st = if let Some(hw) = mc1r1_shared::dspprobe::dsp_hw_map(chan) {
                                let n_hw = (prog_words as usize)
                                    .min(mc1r1_shared::dspprobe::MAX_SEG_HALFWORDS);
                                let total_u32 = mc1r1_shared::dspprobe::MAX_SEG_HALFWORDS / 2;
                                let src_base = (mc1r1_shared::ipc_msg::IPC_STAGING_BASE as usize)
                                    + mc1r1_shared::dspprobe::DSP_STAGE_PRG_OFF;
                                let pairs = (n_hw + 1) / 2;
                                // `word_off` = vendor slot halfword address (adrs);
                                // u32 words start at word_off / 2 (DspProgEntry convention).
                                let word_base = (word_off as usize) / 2;
                                if word_off != 0 && word_base + pairs > total_u32 {
                                    1 // slot-offset image exceeds the PRG window
                                } else {
                                    unsafe {
                                        mmio::reg_write(0x4110_0004, 0x2700_7FFF);
                                        mmio::reg_write(hw.ctl_run, 0x2000_0000);
                                        dsb();
                                        if word_off == 0 {
                                            crate::audio_poc::init_dsp_chan_maps(chan);
                                        }
                                        let src = core::slice::from_raw_parts(
                                            src_base as *const u8,
                                            n_hw * 2,
                                        );
                                        let mut i = 0usize;
                                        while i < pairs {
                                            let b0 = i * 4;
                                            let hi =
                                                ((src[b0] as u32) << 8) | (src[b0 + 1] as u32);
                                            let lo = if i * 2 + 1 < n_hw {
                                                ((src[b0 + 2] as u32) << 8) | (src[b0 + 3] as u32)
                                            } else {
                                                0x0001
                                            };
                                            mmio::reg_write(
                                                hw.prg_base + (word_base + i) * 4,
                                                (hi << 16) | lo,
                                            );
                                            i += 1;
                                        }
                                        if word_off == 0 {
                                            // Bring-up path: NOP-fill the rest of the slot.
                                            while i < total_u32 {
                                                mmio::reg_write(hw.prg_base + i * 4, 0x0001_0001);
                                                i += 1;
                                            }
                                            dsb();
                                            if ok {
                                                0
                                            } else {
                                                2
                                            }
                                        } else {
                                            // Slot-offset task load: readback verify
                                            // (`VerifyProg`); no NOP fill, no chan-map
                                            // reset — word 0 and the rest survive.
                                            dsb();
                                            let mut vok = true;
                                            let mut j = 0usize;
                                            while j < pairs {
                                                let b0 = j * 4;
                                                let hi = ((src[b0] as u32) << 8)
                                                    | (src[b0 + 1] as u32);
                                                let lo = if j * 2 + 1 < n_hw {
                                                    ((src[b0 + 2] as u32) << 8)
                                                        | (src[b0 + 3] as u32)
                                                } else {
                                                    0x0001
                                                };
                                                if mmio::reg_read(
                                                    hw.prg_base + (word_base + j) * 4,
                                                ) != (hi << 16) | lo
                                                {
                                                    vok = false;
                                                    break;
                                                }
                                                j += 1;
                                            }
                                            if !vok {
                                                5 // readback verify failed
                                            } else if ok {
                                                0
                                            } else {
                                                2
                                            }
                                        }
                                    }
                                }
                            } else {
                                1
                            };
                            Some(C1Event::CmdAck {
                                ack_seq: cmd_seq,
                                status: st,
                                detail: prog_words as u32,
                            })
                        }
                        C0Cmd::DspSlotCtl {
                            chan,
                            reg_off,
                            word,
                        } => {
                            // Owner-side write of the slot-scheduler control word
                            // (the ONLY way these survive — M4 law). Gate validation
                            // mirrors the vendor drivers (WET_CONNECT_RECIPE §2):
                            // SetExeMode 0x0112D9BC (+0x310) / SetDspFlag 0x0112C30A
                            // (+0x318). mode 3 is the mc1r1 standalone-run extension.
                            let ok = dsp.cold_boot_init();
                            let st = if let Some(hw) = mc1r1_shared::dspprobe::dsp_hw_map(chan) {
                                let ref_type = word >> 28;
                                let mode = (word >> 24) & 0xF;
                                let legal = match reg_off {
                                    0x310 => {
                                        ref_type <= 8
                                            && matches!(mode, 0 | 2 | 3)
                                            // assert 0x5CE law: mode-2 bank-2 connect
                                            // is illegal on DSP4/DSP5.
                                            && !(mode == 2 && (chan == 4 || chan == 5))
                                            // addr field (w & 0x1FFFE) must be even.
                                            && (word & 1) == 0
                                    }
                                    0x318 => ref_type <= 8,
                                    // DspFlagOrStore 0x0112C2F6 (+0x04 = sys word):
                                    // mirror g_dwDspFlagWordBA0, then 0x4110_0004.
                                    // Global scheduler word: master (chan 6) owns it.
                                    // Upper field 0x2700 is the mc1r1 boot constant.
                                    0x004 => chan == 6 && word & 0xFFFF_0000 == 0x2700_0000,
                                    _ => false,
                                };
                                if legal {
                                    unsafe {
                                        if reg_off == 0x004 {
                                            mmio::reg_write(
                                                mc1r1_shared::sram::DSP_FLAG_WORD,
                                                word,
                                            );
                                            mmio::reg_write(0x4110_0004, word);
                                        } else {
                                            mmio::reg_write(hw.ctl_base + reg_off as usize, word);
                                        }
                                        dsb();
                                    }
                                    if ok {
                                        0
                                    } else {
                                        2
                                    }
                                } else {
                                    4 // vendor-gate rejection
                                }
                            } else {
                                1
                            };
                            Some(C1Event::CmdAck {
                                ack_seq: cmd_seq,
                                status: st,
                                detail: word,
                            })
                        }
                        C0Cmd::DspBringup { chan } => {
                            // Vendor scan-engine lane bring-up (FUN_6103293E,
                            // WET_TASKREG_SPEC.md s7): fill the lane-config
                            // region + secondary block, halt word last.
                            // Owner-side write (Core 1 IPC loop = register
                            // owner, M4 law); the region is scan-engine state.
                            let st =
                                if let Some(hw) = mc1r1_shared::dspprobe::dsp_hw_map(chan) {
                                    unsafe {
                                        for (i, w) in
                                            mc1r1_shared::dspprobe::bringup_main_words()
                                                .iter()
                                                .enumerate()
                                        {
                                            mmio::reg_write(hw.ctl_base + i * 4, *w);
                                        }
                                        mmio::reg_write(hw.ctl_base + 0x40, 0x2000_0000);
                                        if chan < 6 {
                                            for (i, w) in
                                                mc1r1_shared::dspprobe::bringup_sec_words()
                                                    .iter()
                                                    .enumerate()
                                            {
                                                mmio::reg_write(hw.ctl_base + 0x1000 + i * 4, *w);
                                            }
                                            mmio::reg_write(hw.ctl_base + 0x1040, 0x2000_0000);
                                        }
                                        dsb();
                                    }
                                    0
                                } else {
                                    1
                                };
                            Some(C1Event::CmdAck {
                                ack_seq: cmd_seq,
                                status: st,
                                detail: chan as u32,
                            })
                        }
                        C0Cmd::DspScanPin {
                            chan,
                            reg_off,
                            word,
                            on,
                        } => {
                            // Continuous scan pin (WET-1458 Phase-3,
                            // WET_TASKREG_SPEC.md s10): add/update/remove a
                            // (chan, reg_off) entry; the 1 ms tick publishes
                            // every entry (owner-side, M4 law). Writes land
                            // once immediately; st=4 = vendor-gate rejection,
                            // st=3 = pin table full.
                            let st = if chan
                                >= mc1r1_shared::dspprobe::NUM_DSP_CORES as u8
                                || !scanpin_gate(chan, reg_off, word)
                            {
                                4
                            } else {
                                let mut idx = scan_pins.len();
                                for (i, &(c, r, _)) in
                                    scan_pins.iter().enumerate().take(n_pins)
                                {
                                    if c == chan && r == reg_off {
                                        idx = i;
                                        break;
                                    }
                                }
                                if on {
                                    if idx == scan_pins.len() {
                                        if n_pins == scan_pins.len() {
                                            3
                                        } else {
                                            idx = n_pins;
                                            n_pins += 1;
                                            scan_pins[idx] = (chan, reg_off, word);
                                            scanpin_publish(chan, reg_off, word);
                                            0
                                        }
                                    } else {
                                        scan_pins[idx] = (chan, reg_off, word);
                                        scanpin_publish(chan, reg_off, word);
                                        0
                                    }
                                } else {
                                    if idx < n_pins {
                                        scan_pins.copy_within(idx + 1..n_pins, idx);
                                        n_pins -= 1;
                                        scan_pins[n_pins] = (0, 0, 0);
                                    }
                                    0
                                }
                            };
                            Some(C1Event::CmdAck {
                                ack_seq: cmd_seq,
                                status: st,
                                detail: word,
                            })
                        }
                        C0Cmd::DspRun {
                            chan,
                            samples,
                            leave_running,
                        } => {
                            let ok = dsp.cold_boot_init();
                            let (st, elapsed) =
                                if let Some(hw) = mc1r1_shared::dspprobe::dsp_hw_map(chan) {
                                    const SAMPLE_CNT: usize = 0x4110_0030;
                                    const MASK: u32 = 0x007F_FFFF;
                                    if samples == 0 {
                                        unsafe {
                                            mmio::reg_write(
                                                hw.ctl_run,
                                                if leave_running {
                                                    0x3000_0000
                                                } else {
                                                    0x2000_0000
                                                },
                                            );
                                            dsb();
                                        }
                                        (if ok { 0 } else { 2 }, 0u32)
                                    } else {
                                        let mut got = 0u32;
                                        let mut timed_out = false;
                                        unsafe {
                                            let t_pre = mmio::reg_read(SAMPLE_CNT) & MASK;
                                            let mut spin = 0u32;
                                            while (mmio::reg_read(SAMPLE_CNT) & MASK) == t_pre {
                                                spin += 1;
                                                if spin > 500_000 {
                                                    timed_out = true;
                                                    break;
                                                }
                                                core::hint::spin_loop();
                                            }
                                            if !timed_out {
                                                let t0 = mmio::reg_read(SAMPLE_CNT) & MASK;
                                                mmio::reg_write(hw.ctl_run, 0x3000_0000);
                                                dsb();
                                                let target = samples as u32;
                                                let max_spins = target.saturating_mul(50_000).max(500_000);
                                                let mut w = 0u32;
                                                loop {
                                                    let now = mmio::reg_read(SAMPLE_CNT) & MASK;
                                                    got = t0.wrapping_sub(now) & MASK;
                                                    if got >= target {
                                                        break;
                                                    }
                                                    w += 1;
                                                    if w > max_spins {
                                                        timed_out = true;
                                                        break;
                                                    }
                                                    core::hint::spin_loop();
                                                }
                                                if !leave_running {
                                                    let t_done = mmio::reg_read(SAMPLE_CNT) & MASK;
                                                    let us0 = mmio::reg_read(mc1r1_shared::memmap::DSP_MICROS_CNT);
                                                    while mmio::reg_read(mc1r1_shared::memmap::DSP_MICROS_CNT)
                                                        .wrapping_sub(us0)
                                                        < 2950
                                                    {
                                                        if (mmio::reg_read(SAMPLE_CNT) & MASK) != t_done {
                                                            break;
                                                        }
                                                        core::hint::spin_loop();
                                                    }
                                                    mmio::reg_write(hw.ctl_run, 0x2000_0000);
                                                    dsb();
                                                }
                                            }
                                        }
                                        let code = if timed_out {
                                            3
                                        } else if ok {
                                            0
                                        } else {
                                            2
                                        };
                                        (code, got)
                                    }
                                } else {
                                    (1, 0)
                                };
                            Some(C1Event::CmdAck {
                                ack_seq: cmd_seq,
                                status: st,
                                detail: elapsed,
                            })
                        }
                        C0Cmd::DspCapture { chan, prog_words } => {
                            use mc1r1_shared::dspprobe::{
                                DSP_CAP_MAX_IN, DSP_CAP_MAX_OUT, DSP_CAP_MAX_OUT_WORDS,
                                DSP_CAP_MAX_SAMPLES, DSP_STAGE_CAP_OUT_OFF, DSP_STAGE_CAP_REQ_OFF,
                                DSP_STAGE_PRG_OFF, MAX_SEG_HALFWORDS,
                            };
                            let ok = dsp.cold_boot_init();
                            let (st, captured) =
                                if let Some(hw) = mc1r1_shared::dspprobe::dsp_hw_map(chan) {
                                    const SAMPLE_CNT: usize = 0x4110_0030;
                                    const MASK: u32 = 0x007F_FFFF;
                                    let stg = mc1r1_shared::ipc_msg::IPC_STAGING_BASE as usize;
                                    let req_base = stg + DSP_STAGE_CAP_REQ_OFF;
                                    let out_base = stg + DSP_STAGE_CAP_OUT_OFF;

                                    let samples = mmio::reg_read(req_base) as usize;
                                    let n_in = mmio::reg_read(req_base + 4) as usize;
                                    let n_out = mmio::reg_read(req_base + 8) as usize;

                                    let mut valid = samples >= 1
                                        && samples <= DSP_CAP_MAX_SAMPLES
                                        && n_in <= DSP_CAP_MAX_IN
                                        && n_out >= 1
                                        && n_out <= DSP_CAP_MAX_OUT
                                        && samples.saturating_mul(n_out) <= DSP_CAP_MAX_OUT_WORDS;

                                    let mut out_addrs = [0usize; DSP_CAP_MAX_OUT];
                                    if valid {
                                        for k in 0..n_out {
                                            let a = mmio::reg_read(req_base + 16 + k * 4) as usize;
                                            if (a & 3) != 0 || a < 0x4100_0000 || a >= 0x41B0_0000 {
                                                valid = false;
                                                break;
                                            }
                                            out_addrs[k] = a;
                                        }
                                    }

                                    if !valid {
                                        (1u32, 0u32)
                                    } else {
                                        let in_base = req_base + 16 + n_out * 4;
                                        let mut primask: u32;
                                        core::arch::asm!(
                                            "mrs {}, PRIMASK",
                                            "cpsid i",
                                            out(reg) primask,
                                            options(nomem, nostack)
                                        );

                                        // Gate DSP `chan` cleanly at PC=0 with `0x0A02_FF71` (`f7 r7, r1`,
                                        // the hardware slot-scheduler gate) while copying `prg_base[1..total_u32]`
                                        // so 0 segment instructions execute during the ~4 ms PRG RAM load,
                                        // without touching `0x4110_0004` (which resets DSP/ENV clocks).
                                        mmio::reg_write(0x4110_0004, 0x2700_7FFF);
                                        mmio::reg_write(hw.ctl_run, 0x3000_0000);
                                        dsb();
                                        let total_u32 = MAX_SEG_HALFWORDS / 2;
                                        let n_hw = (prog_words as usize).min(MAX_SEG_HALFWORDS);
                                        let n_u32 = (n_hw + 1) / 2;
                                        let mut word0: u32 = 0x0001_0001;
                                        if prog_words > 0 {
                                            crate::audio_poc::init_dsp_chan_maps(chan);
                                            mmio::reg_write(hw.prg_base, 0x0A02_FF71);
                                            dsb();
                                            // Wait 1 full tick so any in-flight frame finishes and
                                            // the next frame hits `0x0A02_FF71` at PC=0.
                                            let t_g = mmio::reg_read(SAMPLE_CNT) & MASK;
                                            let mut gspin = 0u32;
                                            while (mmio::reg_read(SAMPLE_CNT) & MASK) == t_g {
                                                gspin += 1;
                                                if gspin > 500_000 {
                                                    break;
                                                }
                                                core::hint::spin_loop();
                                            }
                                            let src = core::slice::from_raw_parts(
                                                (stg + DSP_STAGE_PRG_OFF) as *const u8,
                                                n_hw * 2,
                                            );
                                            let hi0 = ((src[0] as u32) << 8) | (src[1] as u32);
                                            let lo0 = if n_hw > 1 {
                                                ((src[2] as u32) << 8) | (src[3] as u32)
                                            } else {
                                                0x0001
                                            };
                                            word0 = (hi0 << 16) | lo0;
                                            for i in 1..n_u32 {
                                                let b0 = i * 4;
                                                let hi = ((src[b0] as u32) << 8)
                                                    | (src[b0 + 1] as u32);
                                                let lo = if i * 2 + 1 < n_hw {
                                                    ((src[b0 + 2] as u32) << 8)
                                                        | (src[b0 + 3] as u32)
                                                } else {
                                                    0x0001
                                                };
                                                mmio::reg_write(
                                                    hw.prg_base + i * 4,
                                                    (hi << 16) | lo,
                                                );
                                            }
                                            for i in n_u32..total_u32 {
                                                let w = if i == n_u32 {
                                                    0x0A02_FF70
                                                } else {
                                                    0x0001_0001
                                                };
                                                mmio::reg_write(hw.prg_base + i * 4, w);
                                            }
                                            dsb();
                                        }

                                        // Preload sample 0 inputs into `DPC_IEEE[0..n_in]`.
                                        for k in 0..n_in {
                                            let v = mmio::reg_read(in_base + k * 4);
                                            mmio::reg_write(hw.dpc_ieee + k * 4, v);
                                        }
                                        dsb();

                                        // Align to a fresh EVEN 44.1 kHz tick edge.
                                        let mut timed_out = false;
                                        let t_pre = mmio::reg_read(SAMPLE_CNT) & MASK;
                                        let mut spin = 0u32;
                                        loop {
                                            let cur = mmio::reg_read(SAMPLE_CNT) & MASK;
                                            if cur != t_pre && (cur & 1) == 0 {
                                                break;
                                            }
                                            spin += 1;
                                            if spin > 1_000_000 {
                                                timed_out = true;
                                                break;
                                            }
                                            core::hint::spin_loop();
                                        }

                                        // Wait ~3 us (~550 ticks) so `t_pre` has already gated off
                                        // at `0x0A02_FF71`, then arm PC=0 with 1 single u32 write!
                                        if !timed_out && prog_words > 0 {
                                            let us_q = mmio::reg_read(
                                                mc1r1_shared::memmap::DSP_MICROS_CNT,
                                            );
                                            while mmio::reg_read(
                                                mc1r1_shared::memmap::DSP_MICROS_CNT,
                                            )
                                            .wrapping_sub(us_q)
                                                < 550
                                            {
                                                core::hint::spin_loop();
                                            }
                                            mmio::reg_write(hw.prg_base, word0);
                                            dsb();
                                        }

                                        let mut done_samples = 0usize;
                                        if !timed_out {
                                            let mut cur_tick = mmio::reg_read(SAMPLE_CNT) & MASK;

                                            for t in 0..samples {
                                                // Wait for next 44.1 kHz frame start (sample `t` begins).
                                                let mut w = 0u32;
                                                let mut next_tick = cur_tick;
                                                while next_tick == cur_tick {
                                                    next_tick = mmio::reg_read(SAMPLE_CNT) & MASK;
                                                    w += 1;
                                                    if w > 500_000 {
                                                        timed_out = true;
                                                        break;
                                                    }
                                                    core::hint::spin_loop();
                                                }
                                                if timed_out {
                                                    break;
                                                }
                                                cur_tick = next_tick;

                                                // Wait ~10 us (~1840 ticks @ 184.4 MHz) so DSP finishes
                                                // sample `t` cleanly with >12 us margin before `t+1`.
                                                let us0 = mmio::reg_read(
                                                    mc1r1_shared::memmap::DSP_MICROS_CNT,
                                                );
                                                while mmio::reg_read(
                                                    mc1r1_shared::memmap::DSP_MICROS_CNT,
                                                )
                                                .wrapping_sub(us0)
                                                    < 1840
                                                {
                                                    if (mmio::reg_read(SAMPLE_CNT) & MASK)
                                                        != cur_tick
                                                    {
                                                        break;
                                                    }
                                                    core::hint::spin_loop();
                                                }

                                                for k in 0..n_out {
                                                    let v = mmio::reg_read(out_addrs[k]);
                                                    mmio::reg_write(
                                                        out_base + (t * n_out + k) * 4,
                                                        v,
                                                    );
                                                }

                                                if t + 1 < samples {
                                                    let next_in = in_base + (t + 1) * n_in * 4;
                                                    for k in 0..n_in {
                                                        let v = mmio::reg_read(next_in + k * 4);
                                                        mmio::reg_write(hw.dpc_ieee + k * 4, v);
                                                    }
                                                }
                                                done_samples = t + 1;
                                            }

                                            // Disarm segment immediately after last captured sample.
                                            mmio::reg_write(hw.prg_base, 0x0A02_FF71);
                                            dsb();
                                        }

                                        if (primask & 1) == 0 {
                                            core::arch::asm!(
                                                "cpsie i",
                                                options(nomem, nostack)
                                            );
                                        }
                                        dsb();
                                        let code = if timed_out {
                                            3
                                        } else if ok {
                                            0
                                        } else {
                                            2
                                        };
                                        (code, done_samples as u32)
                                    }
                                } else {
                                    (1, 0)
                                };
                            Some(C1Event::CmdAck {
                                ack_seq: cmd_seq,
                                status: st,
                                detail: captured,
                            })
                        }
                        C0Cmd::SetTestTone {
                            enable,
                            freq_hz,
                            gain,
                        } => {
                            let ok = dsp.cold_boot_init();
                            let st = if ok { 0 } else { 2 };
                            tone_on = enable;
                            tone_gain = gain;
                            audio_poc::set_test_tone(enable, freq_hz, gain);
                            Some(C1Event::CmdAck {
                                ack_seq: cmd_seq,
                                status: st,
                                detail: if tone_on { freq_hz as u32 } else { 0 },
                            })
                        }
                        C0Cmd::NoteOn {
                            track,
                            note,
                            velocity,
                            ..
                        } => {
                            let _ = dsp.cold_boot_init();
                            let _ = voice_mgr.note_on(track, note, velocity, 0);
                            let slot = voices.note_on(track, note, velocity);
                            let hz = mc1r1_shared::midi_parse::midi_note_to_hz(note);
                            let gain = ((velocity as f32) / 127.0) * 0.15;
                            audio_poc::set_voice(slot, true, hz, gain);
                            Some(C1Event::CmdAck {
                                ack_seq: cmd_seq,
                                status: 0,
                                detail: slot as u32,
                            })
                        }
                        C0Cmd::NoteOff { track, note, .. } => {
                            if dsp.initialized {
                                voice_mgr.note_off(track, note);
                                voices.note_off(track, note);
                                for i in 0..4usize {
                                    let v = voices.slots()[i];
                                    if v.active && !v.gate {
                                        voices.finish_voice(i);
                                        audio_poc::set_voice(i, false, 0.0, 0.0);
                                    }
                                }
                            }
                            Some(C1Event::CmdAck {
                                ack_seq: cmd_seq,
                                status: 0,
                                detail: voices.active_count() as u32,
                            })
                        }
                        C0Cmd::AllNotesOff { track_mask } => {
                            voices.all_notes_off(track_mask);
                            if dsp.initialized {
                                for i in 0..4usize {
                                    if !voices.slots()[i].active {
                                        audio_poc::set_voice(i, false, 0.0, 0.0);
                                    }
                                }
                            }
                            Some(C1Event::CmdAck {
                                ack_seq: cmd_seq,
                                status: 0,
                                detail: 0,
                            })
                        }
                        C0Cmd::SetTrackMix {
                            track,
                            gain,
                            pan,
                            mute_solo,
                        } => {
                            let idx = (track as usize).min(mc1r1_shared::synth_state::NUM_TRACKS - 1);
                            project.tracks[idx].mix.level = (gain * 127.0).clamp(0.0, 127.0) as u8;
                            project.tracks[idx].mix.pan = (pan * 64.0).clamp(-64.0, 63.0) as i8;
                            project.tracks[idx].mix.mute = (mute_solo & 1) != 0;
                            project.tracks[idx].mix.solo = (mute_solo & 2) != 0;
                            Some(C1Event::CmdAck {
                                ack_seq: cmd_seq,
                                status: 0,
                                detail: track as u32,
                            })
                        }
                        C0Cmd::ControlChange { track, cc, value } => {
                            if cc == 64 {
                                voice_mgr.set_sustain(track, value >= 64);
                            }
                            Some(C1Event::CmdAck {
                                ack_seq: cmd_seq,
                                status: 0,
                                detail: ((cc as u32) << 8) | (value as u32),
                            })
                        }
                        C0Cmd::LooperCtl { track, op, .. } => {
                            let st = match op {
                                mc1r1_shared::ipc_msg::LooperOp::Record => looper::LooperState::Recording,
                                mc1r1_shared::ipc_msg::LooperOp::Play => looper::LooperState::Playing,
                                mc1r1_shared::ipc_msg::LooperOp::Overdub => looper::LooperState::Overdubbing,
                                mc1r1_shared::ipc_msg::LooperOp::Stop => looper::LooperState::Stopped,
                                mc1r1_shared::ipc_msg::LooperOp::SetStretch => looper.state[(track as usize).min(3)],
                            };
                            looper.set_state(track as usize, st);
                            Some(C1Event::CmdAck {
                                ack_seq: cmd_seq,
                                status: 0,
                                detail: track as u32,
                            })
                        }
                        _ => Some(C1Event::CmdAck {
                            ack_seq: cmd_seq,
                            status: 1, // unimplemented opcode
                            detail: 0,
                        }),
                    };
                    if let Some(ev) = ack {
                        if tx_q.post_batch(&ev.encode(tx_seq)).is_some() {
                            tx_seq = tx_seq.wrapping_add(1);
                        }
                    }
                }
            }

            if dsp.initialized {
                voice_mgr.tick_1ms(&dsp, &project);
                fx_engine.tick_1ms(&dsp);
            }

            // Scan-pin re-publish (owner-side, frame-rate sustained; see
            // C0Cmd::DspScanPin, WET_TASKREG_SPEC.md s10).
            for i in 0..n_pins {
                let (chan, reg_off, word) = scan_pins[i];
                scanpin_publish(chan, reg_off, word);
            }

            // Periodic Core 1 -> Core 0 Heartbeat every ~50 ms on Window A.
            beat = beat.wrapping_add(1);
            if beat % 50 == 0 {
                let hb = C1Event::Heartbeat {
                    uptime_ms: beat,
                    audio_irqs: 0,
                    active_voices: (voices.active_count() as u32).max(u32::from(tone_on)),
                    cpu_load_permille: (tone_gain * 1000.0) as u32,
                };
                if tx_q.post_batch(&hb.encode(tx_seq)).is_some() {
                    tx_seq = tx_seq.wrapping_add(1);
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

/// WET-1458 Phase-2c seg-1458 FX energize (boot): replace the Fx-lane
/// thru-gain kernel with the certified candidate program
/// (`dsp_gen_seg1458`: relay + 1251-hw body + yield tail) on chan 5.
/// The boot-armed mode-0 scan scheduler re-executes PRG[0] every frame
/// (s15/V26 law: the only frame-execution law on mc1r1), so the
/// program runs per audio frame once installed. Load sequence mirrors
/// the production `DspLoad` handler law (flag word, halt, chan maps,
/// program pairs, run). Chunked to keep the boot stack small.
fn wet_seg1458_energize(dsp: &mut dsp_runtime::DspDriver) {
    const CHAN: u8 = 5;
    const CHUNK: usize = 64;
    let mc = &dsp_gen_seg1458::SEG1458_FX_MICROCODE;
    unsafe {
        dsp.cold_boot_init();
        let Some(hw) = mc1r1_shared::dspprobe::dsp_hw_map(CHAN) else {
            return;
        };
        mmio::reg_write(0x4110_0004, 0x2700_7FFF);
        mmio::reg_write(hw.ctl_run, 0x2000_0000); // halt lane
        dsb();
        crate::audio_poc::init_dsp_chan_maps(CHAN);
        let mut off = 0usize;
        while off < dsp_gen_seg1458::SEG1458_FX_LEN / 2 {
            let mut words = [0u32; CHUNK];
            let n = CHUNK.min(dsp_gen_seg1458::SEG1458_FX_LEN / 2 - off);
            for (i, w) in words.iter_mut().enumerate().take(n) {
                *w = ((mc[(off + i) * 2] as u32) << 16)
                    | (mc[(off + i) * 2 + 1] as u32);
            }
            dsp.load_microcode_at(CHAN, off, &words[..n]);
            off += n;
        }
        dsb();
        mmio::reg_write(hw.ctl_run, 0x3000_0000); // run lane
        dsb();
    }
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {
        wfi();
    }
}

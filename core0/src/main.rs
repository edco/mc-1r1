//! MC-101 Core 0 ("mc1r1-core0") — Bare-Metal CRT0 + Safe HAL + Embassy Runtime.
//!
//! Matches the stock `RPG69_C0A_up.bin` (`App1_Main`) entry contract:
//! - Loaded to SDRAM `0x6000_0000`, entered in Thumb mode at `0x6000_0001`.
//! - Relocates vector table + ITCM code to `0x0100_0000`.
//! - Sets `MSP = 0x0105_0800` and `SCB->VTOR = 0x0100_0000`.
//! - Takes exclusive peripheral ownership via `hal::Peripherals::take()`,
//!   starts the 1 ms SysTick `embassy-time` driver, and runs async tasks on
//!   `embassy_executor::Executor` in 100% safe Rust.

#![no_std]
#![no_main]

mod app;
mod clocks;
mod console;
mod crc32;
mod display;
mod dmac;
mod fs;
mod hal;
mod loader;
mod midi_din;
mod msc;
mod panel;
mod power;
mod qspi0;
mod sd;
mod time;
mod usb;
mod usb_audio;

use core::arch::asm;
use core::panic::PanicInfo;
use core::sync::atomic::{AtomicBool, Ordering};

use embassy_executor::{Executor, Spawner};
use embassy_futures::join::join;
use embassy_futures::select::{select, Either};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_sync::mutex::Mutex;
use embassy_time::{Duration, Ticker, Timer};
use embassy_usb::{Builder, Config};
use mc1r1_shared::ipc::{HelloMailbox, MAX_MSG_LEN};
use mc1r1_shared::memmap::{
    enable_fpu, CORE0_INITIAL_MSP, CORE0_ITCM_BASE, CORE1_PRELOADED_MAGIC,
    CORE1_PRELOADED_MAGIC_ADDR, SCB_VTOR,
};
use static_cell::StaticCell;

use display::{LcdCh7, COLS};
use fs::{probe_fat_volume, FatVolumeSummary, FsError};
use hal::{BlockDevice, Peripherals, TextDisplay};
use msc::{
    is_media_ejected, is_usb_configured, set_storage_mode, AsyncMsc, MscControlHandler, SharedSd,
    StorageMode,
};
use panel::{button, button_name, PanelCh4, PanelEvent};
use power::PowerCtl;
use sd::{SdCard, SdError};
use usb::UsbDevice;

extern "C" {
    static __sitcm: u32;
    static __eitcm: u32;
    static __siitcm: u32;
    static __sidata: u32;
    static mut __sdata: u32;
    static mut __edata: u32;
    static mut __sbss: u32;
    static mut __ebss: u32;
}

#[repr(C)]
#[derive(Clone, Copy)]
pub union Vector {
    handler: unsafe extern "C" fn(),
    reserved: u32,
}

#[repr(C, align(512))]
pub struct AlignedVectorTable([Vector; 128]);

const fn build_vector_table() -> AlignedVectorTable {
    let mut t = [Vector {
        handler: Default_Handler,
    }; 128];
    t[0] = Vector {
        reserved: CORE0_INITIAL_MSP,
    };
    t[1] = Vector {
        handler: Reset_Entry,
    };
    t[2] = Vector {
        handler: Default_Handler,
    };
    t[3] = Vector {
        handler: HardFault_Handler,
    };
    t[4] = Vector {
        handler: Default_Handler,
    };
    t[5] = Vector {
        handler: Default_Handler,
    };
    t[6] = Vector {
        handler: Default_Handler,
    };
    t[7] = Vector { reserved: 0 };
    t[8] = Vector { reserved: 0 };
    t[9] = Vector { reserved: 0 };
    t[10] = Vector { reserved: 0 };
    t[11] = Vector {
        handler: Default_Handler,
    };
    t[12] = Vector {
        handler: Default_Handler,
    };
    t[13] = Vector { reserved: 0 };
    t[14] = Vector {
        handler: Default_Handler,
    };
    t[15] = Vector {
        handler: time::SysTick_Handler,
    };
    // External NVIC IRQs (index = 16 + irq_num):
    t[16 + usb::USB_IRQ_NUM] = Vector {
        handler: usb::USB_IRQ_Handler,
    };
    t[16 + sd::SD_DMA_IRQ_NUM] = Vector {
        handler: sd::SD_DMA_IRQ_Handler,
    };
    t[16 + 107] = Vector {
        handler: usb::USB_IRQ_Handler,
    };
    t[16 + 108] = Vector {
        handler: usb::USB_IRQ_Handler,
    };
    AlignedVectorTable(t)
}

/// Core 0 Cortex-M4 Vector Table (128 entries, 512-byte VTOR aligned, relocated to `0x0100_0000`).
#[link_section = ".vector_table"]
#[no_mangle]
pub static VECTOR_TABLE: AlignedVectorTable = build_vector_table();

#[no_mangle]
pub unsafe extern "C" fn Reset_Entry() {
    Reset_Handler()
}

/// Entry point at `0x6000_0000` (jumped to at `0x6000_0001` by App0/BootROM).
#[link_section = ".text.entry"]
#[no_mangle]
pub unsafe extern "C" fn Reset_Handler() -> ! {
    // 0. Retained-RAM diagnostics (#848/#850): boot count chain +
    //    SafeMode (previous session died before its census heartbeat).
    //    Compute `safe` now, and store into `SAFE_MODE` AFTER `.bss` zero-init
    //    so the `.bss` wipe does not clobber it.
    let safe = mc1r1_shared::mmio::nvic::boot_tick();

    // 1. Copy vector table + ITCM code from SDRAM load image to 0x0100_0000.
    let mut src = &__siitcm as *const u32;
    let mut dst = &__sitcm as *const u32 as *mut u32;
    let end = &__eitcm as *const u32 as *mut u32;
    while dst < end {
        core::ptr::write_volatile(dst, core::ptr::read_volatile(src));
        src = src.add(1);
        dst = dst.add(1);
    }

    // 2. Copy initialized .data from SDRAM_RO load image to SDRAM_RW so warm
    //    resets restore pristine non-zero statics.
    let mut dsrc = &__sidata as *const u32;
    let mut ddst = &raw mut __sdata;
    let dend = &raw mut __edata;
    while ddst < dend {
        core::ptr::write_volatile(ddst, core::ptr::read_volatile(dsrc));
        dsrc = dsrc.add(1);
        ddst = ddst.add(1);
    }

    // 3. Zero-initialize .bss in SDRAM_RW.
    let mut bss = &raw mut __sbss;
    let bss_end = &raw mut __ebss;
    while bss < bss_end {
        core::ptr::write_volatile(bss, 0);
        bss = bss.add(1);
    }

    // Publish SafeMode flag now that `.bss` is initialized.
    SAFE_MODE.store(safe, core::sync::atomic::Ordering::Relaxed);

    // 3. Enable FPU (CP10/CP11 + lazy stacking) before any hard-float code.
    enable_fpu();

    // 4. Set MSP = 0x0105_0800 and VTOR = 0x0100_0000.
    core::ptr::write_volatile(SCB_VTOR as *mut u32, CORE0_ITCM_BASE as u32);
    asm!(
        "dsb sy",
        "isb",
        "msr msp, {msp}",
        "isb",
        msp = in(reg) CORE0_INITIAL_MSP,
        options(nostack)
    );

    kernel_main()
}

// -----------------------------------------------------------------------------
// Safe Application & Async Embassy Tasks
// -----------------------------------------------------------------------------

pub(crate) enum DisplayCmd {
    WriteLine { row: usize, len: usize, buf: [u8; COLS] },
    WriteFrame([[u8; COLS]; 2]),
    SetContrast(u8),
    Shutdown(PowerCtl),
}

pub(crate) static DISPLAY_CH: Channel<CriticalSectionRawMutex, DisplayCmd, 8> = Channel::new();
pub(crate) static DISPLAY_TASK_LIVE: AtomicBool = AtomicBool::new(false);
static EXECUTOR: StaticCell<Executor> = StaticCell::new();
static SHUTDOWN_REQ: AtomicBool = AtomicBool::new(false);
static STORAGE_QUIESCED: AtomicBool = AtomicBool::new(true);

/// Set once the Core 1 bring-up greeting arrives on `HelloMailbox`. The
/// probe window yields row 1 permanently to the greeting once seen, so
/// the bring-up proof survives the 1 s probe repaints.
pub(crate) static C1_GREETED: AtomicBool = AtomicBool::new(false);

/// Fault words carried from the exception banner into the thread-mode park.
static FAULT_FAR: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
static FAULT_PC: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
/// #848 SafeMode: this boot inherited a session that died before its
/// census heartbeat (decided in `Reset_Handler` from the retained block).
static SAFE_MODE: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

/// Executed from relocated Core 0 ITCM (`0x0100_0040+`).
#[link_section = ".itcm"]
#[inline(never)]
#[no_mangle]
fn itcm_show_banner(lcd: &mut LcdCh7) {
    lcd.init();
    lcd.write_line(0, b"Hello, MC-1R1!");
    lcd.flush();
}

#[embassy_executor::task]
async fn display_task(mut lcd: LcdCh7) {
    DISPLAY_TASK_LIVE.store(true, Ordering::Release);
    send_trace(b"T:DISPLAY").await;
    loop {
        crate::time::wd_pet();
        let first = DISPLAY_CH.receive().await;
        let mut cur = Some(first);
        while let Some(cmd) = cur {
            match cmd {
                DisplayCmd::WriteLine { row, len, buf } => {
                    lcd.write_line(row, &buf[..len]);
                }
                DisplayCmd::WriteFrame(frame) => {
                    lcd.write_frame(&frame);
                }
                DisplayCmd::SetContrast(c) => {
                    lcd.set_contrast(c);
                }
                DisplayCmd::Shutdown(mut pwr) => {
                    SHUTDOWN_REQ.store(true, Ordering::Release);
                    let deadline = time::now_ms().wrapping_add(1000);
                    while !STORAGE_QUIESCED.load(Ordering::Acquire) && time::now_ms() < deadline {
                        Timer::after_millis(5).await;
                    }
                    pwr.safe_shutdown(&mut lcd, || {});
                }
            }
            cur = DISPLAY_CH.try_receive().ok();
        }
        lcd.flush();
    }
}

/// 4 hex digits of `v` (big-endian / MSB first) into `buf[at..at+4]`.
fn hex4(v: u32, buf: &mut [u8; COLS], at: usize) {
    for i in 0..4 {
        let n = ((v >> (4 * (3 - i))) & 0xF) as u8;
        buf[at + i] = n + if n < 10 { b'0' } else { b'A' - 10 };
    }
}

/// C1 liveness line: `C1R{ready} HB{heartbeat:04X} T{tick:04X}{q}` —
/// Core 1 heartbeat counter (`SdHeartbeatKick` cell), Core 1 tick pump
/// (`g_dwIpcStateWord`), and cmd-ring state (`F` filled / `D` dropped).
/// PLAN §5.9 probe-agenda item 1 visibility.
fn fmt_c1_status() -> [u8; COLS] {
    let mut l = *b"C1R.HB0000T0000-";
    unsafe {
        use mc1r1_shared::{mmio::audio_rings, sram};
        l[3] = if mc1r1_shared::mmio::reg_read(sram::CORE1_DSP_READY_FLAG) != 0 { b'1' } else { b'.' };
        hex4(mc1r1_shared::mmio::reg_read(audio_rings::HEARTBEAT), &mut l, 6);
        hex4(mc1r1_shared::mmio::reg_read(sram::IPC_STATE_WORD), &mut l, 11);
        l[15] = if mc1r1_shared::mmio::reg_read(sram::CMD_RING_DROP) > 0 {
            b'D'
        } else if mc1r1_shared::mmio::reg_read(sram::CMD_RING_COUNT) > 0 {
            b'F'
        } else {
            b'-'
        };
    }
    l
}

/// Row-1 boot-trace marker (probe session): a task's marker proves that
/// task was polled; console build-phase markers localize a hang inside the
/// composite USB build. The C1 greeting wins row 1 permanently.
pub(crate) async fn send_trace(label: &[u8]) {
    let mut buf = [b' '; COLS];
    let n = label.len().min(COLS);
    buf[..n].copy_from_slice(&label[..n]);
    let _ = DISPLAY_CH.send(DisplayCmd::WriteLine { row: 1, len: COLS, buf }).await;
}

/// Serialized boot sequence (probe session): spawns one subsystem at a
/// time, flushing a row-1 marker + 20 ms drain before each next spawn.
/// The last visible marker pins a first-poll starver to ONE task; "SEQ
/// START" missing at all means the executor poll loop itself is dead.
#[embassy_executor::task]
async fn boot_seq(
    spawner: Spawner,
    power: PowerCtl,
    panel: PanelCh4,
    midi_din: midi_din::MidiDinCh6,
    usb: UsbDevice,
    sd: &'static SharedSd,
) {
    send_trace(b"SEQ START").await;
    Timer::after_millis(20).await;
    spawner.spawn(power_monitor_task(power).unwrap());
    send_trace(b"SEQ: POWER").await;
    Timer::after_millis(20).await;
    spawner.spawn(core1_ipc_task().unwrap());
    send_trace(b"SEQ: IPC").await;
    Timer::after_millis(20).await;
    spawner.spawn(panel_task(panel).unwrap());
    spawner.spawn(midi_din::midi_din_task(midi_din).unwrap());
    spawner.spawn(midi_din::midi_router_task().unwrap());
    spawner.spawn(app::seq_task().unwrap());
    spawner.spawn(app::ui_task().unwrap());
    spawner.spawn(app::storage_task(sd).unwrap());
    send_trace(b"SEQ: APP").await;
    Timer::after_millis(20).await;
    spawner.spawn(console::console_task(usb, spawner, sd).unwrap());
    send_trace(b"SEQ: CONSOLE").await;
}

#[embassy_executor::task]
async fn c1_probe_task() {
    // Probe-session evidence window: show Core 1 liveness on row 1 for
    // 10 s after boot (heartbeat must increment ~1/ms → visible flicker),
    // then yield the row to panel events. The greeting lives on row 0,
    // so this window no longer races it.
    send_trace(b"T:PROBE").await;
    for _ in 0..10 {
        let buf = fmt_c1_status();
        DISPLAY_CH
            .send(DisplayCmd::WriteLine { row: 1, len: COLS, buf })
            .await;
        Timer::after_millis(1000).await;
    }
}

/// Latest Core 1 `C1Event::CmdAck` received on Window A (used by console `ping`/`tone`).
static C1_ACK_SEQ: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
static C1_ACK_STATUS: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
static C1_ACK_DETAIL: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
static C0_CMD_SEQ: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(1);

/// Non-blocking post of a typed `C0Cmd` to Core 1 on Window B (for real-time MIDI / panel hooks).
pub fn try_post_c1_cmd(cmd: mc1r1_shared::ipc_msg::C0Cmd) -> bool {
    let seq = C0_CMD_SEQ.fetch_add(1, Ordering::Relaxed);
    let rec = cmd.encode(seq);
    let q = mc1r1_shared::ipc::StockQ::window_b();
    unsafe { q.post_batch(&rec).is_some() }
}

/// Send a typed `C0Cmd` to Core 1 on Window B and wait up to `timeout_ms`
/// for a matching `C1Event::CmdAck` on Window A.
pub async fn send_c1_cmd(
    cmd: mc1r1_shared::ipc_msg::C0Cmd,
    timeout_ms: u32,
) -> Option<(u32, u32, u32)> {
    let seq = C0_CMD_SEQ.fetch_add(1, Ordering::Relaxed);
    let rec = cmd.encode(seq);
    let q = mc1r1_shared::ipc::StockQ::window_b();
    let mut posted = false;
    for _ in 0..50 {
        if unsafe { q.post_batch(&rec).is_some() } {
            posted = true;
            break;
        }
        Timer::after(Duration::from_millis(1)).await;
    }
    if !posted {
        return None;
    }
    let start = time::now_ms();
    while time::now_ms().wrapping_sub(start) < timeout_ms as u64 {
        if C1_ACK_SEQ.load(Ordering::Acquire) == seq {
            return Some((
                seq,
                C1_ACK_STATUS.load(Ordering::Relaxed),
                C1_ACK_DETAIL.load(Ordering::Relaxed),
            ));
        }
        Timer::after(Duration::from_millis(2)).await;
    }
    None
}

#[embassy_executor::task]
async fn core1_ipc_task() {
    send_trace(b"T:IPC").await;
    let mut rx_buf = [0u8; MAX_MSG_LEN];
    let mut polls: u32 = 0;
    // Window A consumer (Core 1 -> Core 0): typed `C1Event` records.
    let stockq = mc1r1_shared::ipc::StockQ::window_a();
    let mut rec = [0u32; 12];
    let mut stock_seq: u32 = 0;
    let mut stock_ok = true;
    loop {
        crate::time::wd_pet();
        while unsafe { stockq.recv(&mut rec).is_some() } {
            if let Some((seq, ev)) = mc1r1_shared::ipc_msg::C1Event::decode(&rec) {
                stock_ok = stock_seq == 0 || seq == stock_seq.wrapping_add(1);
                stock_seq = seq;
                if let mc1r1_shared::ipc_msg::C1Event::CmdAck {
                    ack_seq,
                    status,
                    detail,
                } = ev
                {
                    C1_ACK_STATUS.store(status, Ordering::Relaxed);
                    C1_ACK_DETAIL.store(detail, Ordering::Relaxed);
                    C1_ACK_SEQ.store(ack_seq, Ordering::Release);
                }
            }
        }
        // Every ~10 s paint the console/USB census on row 1:
        // "S<seq4> U<irq3hex> R<rx1hex> G<gate>" — SEQ is the #861
        // stock-queue stamp counter drained from Core 1 (row-1 `E`
        // replaces `S` on a continuity gap), U counts USB IRQ 20 bursts,
        // R counts console bulk-OUT packets (mod 16), G is the SET_CONFIG
        // gate flag (#823: transient row-1 trace markers are overwritten
        // by this line's repaint, so console state must ride the census
        // itself).
        // Row 0 rides the same 10 s beat with a rotating register probe
        // (#824): "EPn ssss E? L?" = EPn STAT word, enabled (E), IRQ
        // unmasked/listening (L) — for n=3 (bulk OUT), n=4 (bulk IN);
        // "I-CCCCSSSSS00000" = USB_CFG nibble [31:28] then USB_INT_STAT
        // bits [31:16] as 5 hex digits, bits [15:0] elided (all zero).
        polls = polls.wrapping_add(1);
        if polls % 2000 == 1 {
            // #848 census heartbeat: this session is ALIVE (SafeMode
            // breaker: a boot that reaches here clears the death chain).
            mc1r1_shared::mmio::nvic::mark_alive();
            // #858: first heartbeat also arms the thread-liveness
            // watchdog (boot stages run armed: no, armed FROM HERE on).
            crate::time::wd_arm();
            // SafeMode boot paints its banner once, then normal census
            // resumes (the console stays fully usable for forensics).
            if SAFE_MODE.swap(false, Ordering::Relaxed) {
                let b0 = *b"SAFE MODE BOOT  ";
                let _ = DISPLAY_CH.send(DisplayCmd::WriteLine { row: 0, len: COLS, buf: b0 }).await;
            }
            let mut l = *b"S0000 U000 R0 G0";
            // #861: S word = stock-queue stamp counter (Core 1 liveness
            // over the stock window law); `E` = continuity gap.
            l[0] = if stock_ok { b'S' } else { b'E' };
            hex4(stock_seq, &mut l, 1);
            let burst = crate::usb::usb_irq_burst();
            for (i, d) in [(6usize, 0x100u32), (7, 0x10), (8, 1)] {
                let n = (burst / d) % 16;
                l[i + 1] = if n < 10 { b'0' + n as u8 } else { b'a' + (n - 10) as u8 };
            }
            let rx = crate::console::rx_pkts();
            l[12] = {
                let n = rx % 16;
                if n < 10 { b'0' + n as u8 } else { b'a' + (n - 10) as u8 }
            };
            // G = SET_CONFIG gate; #834: shown as `1`, `0`, or `e` =
            // configured + last command FAILED parse (reset-probe
            // visibility: does a `reboot` line reach the parser?).
            l[15] = if !crate::usb::bus_configured() {
                b'0'
            } else if crate::console::last_cmd_ok() {
                b'1'
            } else {
                b'e'
            };
            let _ = DISPLAY_CH.send(DisplayCmd::WriteLine { row: 1, len: COLS, buf: l }).await;

            // Row 0: rotating EP/IRQ probe (#825). EP numbers from the
            // live dmesg: 3 = CDC bulk OUT, 5 = CDC bulk IN, 4 = CDC
            // notification int-IN. Phases (9 = enabled digit, 10 =
            // IRQ-unmasked "listening" digit):
            //   0: "EP5 ssss EL Nnnn" — bulk IN + SET_INTERFACE count
            //   1: "EP3 ssss EL Mmmm" — bulk OUT + EP_ENABLED_MASK hex
            //   2: "I-<cfg4><int_hi5>" = USB_CFG[31:28] + INT_STAT[31:16]
            //   3: "Bnnnn Axxxxxxxx T" — #833 reset probe: warm-reboot
            //      count, last AIRCR read-back after BOTH proven words,
            //      T = reset-attempt marker this session (1 = attempted;
            //      a landing reset clears it to 0 on the next boot).
            let mut l0 = *b"EP5 0000 00 N000";
            match (polls / 2000) % 4 {
                0 => {
                    let (stat, enabled, listening) = crate::usb::ep_census(5);
                    hex4(stat, &mut l0, 4);
                    l0[9] = if enabled { b'1' } else { b'0' };
                    l0[10] = if listening { b'1' } else { b'0' };
                    let n = crate::usb::set_iface_count();
                    for (i, d) in [(13usize, 0x100u32), (14, 0x10), (15, 1)] {
                        let x = (n / d) % 16;
                        l0[i] = if x < 10 { b'0' + x as u8 } else { b'a' + (x - 10) as u8 };
                    }
                }
                1 => {
                    l0 = *b"EP3 0000 00 M000";
                    let (stat, enabled, listening) = crate::usb::ep_census(3);
                    hex4(stat, &mut l0, 4);
                    l0[9] = if enabled { b'1' } else { b'0' };
                    l0[10] = if listening { b'1' } else { b'0' };
                    let m = crate::usb::ep_enabled_mask();
                    for (i, d) in [(13usize, 0x100u32), (14, 0x10), (15, 1)] {
                        let x = (m / d) % 16;
                        l0[i] = if x < 10 { b'0' + x as u8 } else { b'a' + (x - 10) as u8 };
                    }
                }
                2 => {
                    l0 = *b"I-00000000000000";
                    crate::usb::irq_census(|status, cfg| {
                        hex4(cfg >> 28, &mut l0, 2);
                        let hi = (status >> 16) & 0xFFFF_F;
                        for (i, d) in [(6usize, 0x1_0000u32), (7, 0x1000), (8, 0x100), (9, 0x10), (10, 1)] {
                            let n = (hi / d) % 16;
                            l0[i] = if n < 10 { b'0' + n as u8 } else { b'a' + (n - 10) as u8 };
                        }
                    });
                }
                _ => {
                    l0 = *b"B0000 A000000000";
                    hex4(mc1r1_shared::mmio::nvic::boot_count(), &mut l0, 1);
                    let snap = mc1r1_shared::mmio::nvic::aircr_snapshot();
                    for (i, d) in [
                        (14usize, 1u32), (13, 0x10), (12, 0x100), (11, 0x1000),
                        (10, 0x1_0000), (9, 0x10_0000), (8, 0x100_0000), (7, 0x1000_0000),
                    ] {
                        let x = (snap / d) % 16;
                        l0[i] = if x < 10 { b'0' + x as u8 } else { b'a' + (x - 10) as u8 };
                    }
                    // T digit = reset-word sequence step reached
                    // (0xA1..0xA4 → 1..4 writes fired; 0 = none this
                    // session: a landing reset clears the marker).
                    let m = mc1r1_shared::mmio::nvic::reset_try_marker() & 0xF;
                    l0[15] = if m < 10 { b'0' + m as u8 } else { b'a' + (m - 10) as u8 };
                }
            }
            let _ = DISPLAY_CH.send(DisplayCmd::WriteLine { row: 0, len: COLS, buf: l0 }).await;
        }
        // CH2 boot-completion ack leg (cross_core §12.4: "Peer posts
        // D0 = 0x1A4; IpcHandshakeD0Spin clears boot hsk"): respond as soon
        // as Core 1 raises HSK_C0 bit0 (must NOT wait for C1_GREETED,
        // because Core 1 waits for HSK_D0 before posting its greeting).
        unsafe {
            if mc1r1_shared::mmio::reg_read(mc1r1_shared::mmio::ipc_lanes::HSK_C0)
                & mc1r1_shared::mmio::ipc_lanes::HSK_REQUEST
                != 0
                && mc1r1_shared::mmio::reg_read(mc1r1_shared::mmio::ipc_lanes::HSK_D0)
                    < mc1r1_shared::mmio::ipc_lanes::HSK_MARKER
            {
                mc1r1_shared::mmio::reg_write(
                    mc1r1_shared::mmio::ipc_lanes::HSK_D0,
                    mc1r1_shared::mmio::ipc_lanes::HSK_MARKER,
                );
            }
        }
        // SAFETY: HelloMailbox is at fixed shared SRAM 0x0114_0800 and accessed
        // exclusively by this task on Core 0 via atomic acquire/release protocol.
        let msg_len = unsafe { HelloMailbox::get().poll_core0(&mut rx_buf) };
        if let Some(len) = msg_len {
            C1_GREETED.store(true, Ordering::Relaxed);
            crate::log!("c1 msg: {}", core::str::from_utf8(&rx_buf[..len]).unwrap_or("<bin>"));
            // Proof channel law (probe session): the greeting paints
            // ROW 0 — permanent, no repaint windows racing it. A
            // zero-length message is a protocol anomaly: self-report
            // the exact protocol words instead of blanking the row.
            let mut line = [b' '; COLS];
            if len == 0 {
                let mut l = *b"C1 PHNTM S=0000 ";
                let (seq, ack, mlen) = unsafe {
                    (
                        mc1r1_shared::mmio::reg_read(
                            mc1r1_shared::ipc::HELLO_MBOX_ADDR + 4,
                        ),
                        mc1r1_shared::mmio::reg_read(
                            mc1r1_shared::ipc::HELLO_MBOX_ADDR + 8,
                        ),
                        mc1r1_shared::mmio::reg_read(
                            mc1r1_shared::ipc::HELLO_MBOX_ADDR + 12,
                        ),
                    )
                };
                hex4(seq, &mut l, 11);
                let _ = (ack, mlen);
                line = l;
            } else {
                let n = len.min(COLS);
                line[..n].copy_from_slice(&rx_buf[..n]);
            }
            DISPLAY_CH
                .send(DisplayCmd::WriteLine {
                    row: 0,
                    len: COLS,
                    buf: line,
                })
                .await;
        }
        Timer::after_millis(5).await;
    }
}

#[embassy_executor::task]
async fn power_monitor_task(mut pwr: PowerCtl) {
    send_trace(b"T:POWER").await;
    let mut ticker = Ticker::every(Duration::from_millis(power::POLL_INTERVAL_MS));
    loop {
        ticker.next().await;
        crate::time::wd_pet();
        if pwr.poll_tick() {
            DISPLAY_CH.send(DisplayCmd::Shutdown(pwr)).await;
            return;
        }
    }
}

fn fmt_panel_event(ev: PanelEvent) -> [u8; COLS] {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    match ev {
        PanelEvent::Press(id) | PanelEvent::Release(id) => {
            let tag = if matches!(ev, PanelEvent::Press(_)) {
                b"DN"
            } else {
                b"UP"
            };
            let mut line = *b"BTN XX: 00      ";
            line[4] = tag[0];
            line[5] = tag[1];
            line[8] = HEX[((id >> 4) & 0xF) as usize];
            line[9] = HEX[(id & 0xF) as usize];
            let name = button_name(id);
            let n = name.len().min(6);
            line[10..10 + n].copy_from_slice(&name[..n]);
            line
        }
        PanelEvent::Encoder { id, delta } => {
            let mut line = *b"ENC 00: +000    ";
            line[4] = HEX[((id >> 4) & 0xF) as usize];
            line[5] = HEX[(id & 0xF) as usize];
            line[8] = if delta < 0 { b'-' } else { b'+' };
            let mag = delta.unsigned_abs();
            line[9] = b'0' + (mag / 100);
            line[10] = b'0' + ((mag / 10) % 10);
            line[11] = b'0' + (mag % 10);
            line
        }
        PanelEvent::Pot { id, value } => {
            let mut line = *b"POT 00: 0000    ";
            line[4] = HEX[((id >> 4) & 0xF) as usize];
            line[5] = HEX[(id & 0xF) as usize];
            line[8] = HEX[((value >> 12) & 0xF) as usize];
            line[9] = HEX[((value >> 8) & 0xF) as usize];
            line[10] = HEX[((value >> 4) & 0xF) as usize];
            line[11] = HEX[(value & 0xF) as usize];
            line
        }
        PanelEvent::PadPress { pad, velocity } => {
            let mut line = *b"PAD 00: V000    ";
            line[4] = HEX[((pad >> 4) & 0xF) as usize];
            line[5] = HEX[(pad & 0xF) as usize];
            line[9] = b'0' + (velocity / 100);
            line[10] = b'0' + ((velocity / 10) % 10);
            line[11] = b'0' + (velocity % 10);
            line
        }
        PanelEvent::PadRelease { pad } => {
            let mut line = *b"PAD 00: UP      ";
            line[4] = HEX[((pad >> 4) & 0xF) as usize];
            line[5] = HEX[(pad & 0xF) as usize];
            line
        }
    }
}

/// Latest Sub-CPU battery & 4V LED rail ADC readings (`POT 0x0B` = BATT, `0x0C` = LED4V).
pub(crate) static BATT_ADC: core::sync::atomic::AtomicU16 = core::sync::atomic::AtomicU16::new(0);
pub(crate) static LED4V_ADC: core::sync::atomic::AtomicU16 = core::sync::atomic::AtomicU16::new(0);
/// Boot-time QSPI0 (`RPG69_C0C`) & QSPI1 (`RPG69_C1C`) TOC probe counts + first entry flags.
pub(crate) static QSPI0_C0C_INFO: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
pub(crate) static QSPI1_C1C_INFO: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
pub(crate) static QSPI0_C0C_HDR0: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
pub(crate) static QSPI1_C1C_HDR0: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);

#[embassy_executor::task]
async fn panel_task(mut panel: PanelCh4) {
    send_trace(b"T:PANEL").await;
    let mut ticker = Ticker::every(Duration::from_millis(2));
    loop {
        ticker.next().await;
        crate::time::wd_pet();
        while let Some(ev) = panel.poll_event() {
            // Suppress continuous BATT (0x0B) & LED4V (0x0C) ADC telemetry from LCD/log spam.
            if let PanelEvent::Pot { id, value } = ev {
                if id == panel::pot::BATT_ADC {
                    BATT_ADC.store(value, Ordering::Relaxed);
                    continue;
                }
                if id == panel::pot::LED4V_ADC {
                    LED4V_ADC.store(value, Ordering::Relaxed);
                    continue;
                }
            }
            match ev {
                PanelEvent::Press(id) => crate::log!("panel: BTN DN 0x{:02x}", id),
                PanelEvent::Release(id) => crate::log!("panel: BTN UP 0x{:02x}", id),
                PanelEvent::Encoder { id, delta } => {
                    crate::log!("panel: ENC 0x{:02x} d={}", id, delta);
                }
                PanelEvent::Pot { id, value } => {
                    crate::log!("panel: POT 0x{:02x} v={}", id, value);
                }
                PanelEvent::PadPress { pad, velocity } => {
                    crate::log!("panel: PAD DN 0x{:02x} vel={}", pad, velocity);
                }
                PanelEvent::PadRelease { pad } => {
                    crate::log!("panel: PAD UP 0x{:02x}", pad);
                }
            }
            let _ = panel::PANEL_CH.try_send(ev);
            let line = fmt_panel_event(ev);
            let _ = DISPLAY_CH.try_send(DisplayCmd::WriteLine {
                row: 1,
                len: COLS,
                buf: line,
            });
        }
        while let Ok(cmd) = panel::LED_CH.try_receive() {
            match cmd {
                panel::PanelLedCmd::SetLed { ch, mode, val } => panel.set_led(ch, mode, val),
                panel::PanelLedCmd::SetPadRgb { pad, mode, r, g, b } => {
                    panel.set_pad_rgb_mode(pad, mode, r, g, b)
                }
                panel::PanelLedCmd::SetFaderRgb {
                    fader,
                    mode,
                    r,
                    g,
                    b,
                } => panel.set_fader_rgb_mode(fader, mode, r, g, b),
                panel::PanelLedCmd::SetBrightness(v) => panel.set_led_brightness(v),
                panel::PanelLedCmd::AllOff => panel.all_leds_off(),
            }
        }
    }
}

fn fmt_sd_status(mb: u32, sig: u16) -> [u8; COLS] {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut line = *b"SD 00000MB XXXX ";
    let mut n = mb;
    for i in (3..8).rev() {
        line[i] = b'0' + (n % 10) as u8;
        n /= 10;
    }
    line[11] = HEX[((sig >> 12) & 0xF) as usize];
    line[12] = HEX[((sig >> 8) & 0xF) as usize];
    line[13] = HEX[((sig >> 4) & 0xF) as usize];
    line[14] = HEX[(sig & 0xF) as usize];
    line
}

fn fmt_sd_err(err: SdError) -> [u8; COLS] {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    match err {
        SdError::NoCard => *b" < No SD Card > ",
        SdError::Timeout => *b"SD ERR: TIMEOUT ",
        SdError::NotMounted => *b"SD ERR: UNMOUNT ",
        SdError::InitFailed(cmd, code) => {
            let mut l = *b"SD I00 E:XXXX   ";
            l[4] = HEX[((cmd >> 4) & 0xF) as usize];
            l[5] = HEX[(cmd & 0xF) as usize];
            l[9] = HEX[((code >> 12) & 0xF) as usize];
            l[10] = HEX[((code >> 8) & 0xF) as usize];
            l[11] = HEX[((code >> 4) & 0xF) as usize];
            l[12] = HEX[(code & 0xF) as usize];
            l
        }
        SdError::CmdError(bits) => {
            let mut l = *b"SD CMD ERR XXXX ";
            l[11] = HEX[((bits >> 12) & 0xF) as usize];
            l[12] = HEX[((bits >> 8) & 0xF) as usize];
            l[13] = HEX[((bits >> 4) & 0xF) as usize];
            l[14] = HEX[(bits & 0xF) as usize];
            l
        }
    }
}

fn fmt_sd_usb_status(mb: u32, high_speed: bool, read_only: bool) -> [u8; COLS] {
    let mut line = *b"SD 00000MB HS RW";
    let mut n = mb;
    for i in (3..8).rev() {
        line[i] = b'0' + (n % 10) as u8;
        n /= 10;
    }
    if !high_speed {
        line[11] = b'F';
    }
    if read_only {
        line[15] = b'O';
    }
    line
}

fn fmt_fat_summary(sum: FatVolumeSummary) -> [u8; COLS] {
    // Format: "FAT32 F00 D00 R+" (or "R-" if /ROLAND directory is absent).
    let mut line = *b"FAT32 F00 D00 R-";
    let f = sum.root_files.min(99);
    line[7] = b'0' + (f / 10) as u8;
    line[8] = b'0' + (f % 10) as u8;
    let d = sum.root_dirs.min(99);
    line[11] = b'0' + (d / 10) as u8;
    line[12] = b'0' + (d % 10) as u8;
    if sum.has_roland_dir {
        line[15] = b'+';
    }
    line
}

fn fmt_fat_err(err: FsError) -> [u8; COLS] {
    match err {
        FsError::Sd(e) => fmt_sd_err(e),
        FsError::BusyUsbMsc => *b"FAT32: USB BUSY ",
        FsError::VolumeOpen => *b"FAT32: VOL ERR  ",
        FsError::RootDirOpen => *b"FAT32: ROOT ERR ",
        FsError::DirIter => *b"FAT32: DIR ERR  ",
        FsError::FileOpen => *b"FAT32: OPEN ERR ",
        FsError::FileIo => *b"FAT32: IO ERR   ",
    }
}

static SHARED_SD: StaticCell<SharedSd> = StaticCell::new();

#[embassy_executor::task]
async fn usb_msc_task(usb: UsbDevice, sd: SdCard, mb: u32, auto_reboot_on_eject: bool) {
    const READ_ONLY: bool = false;
    STORAGE_QUIESCED.store(false, Ordering::Release);
    set_storage_mode(StorageMode::UsbMsc);

    let sd_mutex: &'static SharedSd = SHARED_SD.init(Mutex::new(sd));

    let mut cfg = Config::new(0x0582, 0x022C); // Roland MC-101
    cfg.manufacturer = Some("Roland");
    cfg.product = Some("MC-1R1");
    cfg.serial_number = Some("000000000001");
    cfg.device_release = 0x0100;
    cfg.device_class = 0x00;
    cfg.device_sub_class = 0x00;
    cfg.device_protocol = 0x00;
    cfg.composite_with_iads = false;
    cfg.max_power = 0;
    cfg.self_powered = true;
    cfg.max_packet_size_0 = 64;

    let mut config_desc = [0u8; 128];
    let mut bos_desc = [0u8; 64];
    let mut msos_desc = [0u8; 64];
    let mut control_buf = [0u8; 128];
    let mut ctrl_handler = MscControlHandler::new();

    let mut builder = Builder::new(
        usb,
        cfg,
        &mut config_desc,
        &mut bos_desc,
        &mut msos_desc,
        &mut control_buf,
    );
    builder.handler(&mut ctrl_handler);

    let mut func = builder.function(0x08, 0x06, 0x50); // Mass Storage / SCSI / BOT
    let mut iface = func.interface();
    let mut alt = iface.alt_setting(0x08, 0x06, 0x50, None);
    let mut ep_out = alt.endpoint_bulk_out(None, 512);
    let mut ep_in = alt.endpoint_bulk_in(None, 512);
    drop(func);

    let mut usb_dev = builder.build();
    let mut msc = AsyncMsc::new(READ_ONLY);

    let usb_and_msc = join(
        usb_dev.run(),
        msc.run(&mut ep_out, &mut ep_in, sd_mutex),
    );

    let monitor = async {
        let mut was_configured = false;
        let mut was_ejected = false;
        loop {
            if SHUTDOWN_REQ.load(Ordering::Acquire) {
                break;
            }
            let cfg_now = is_usb_configured() && !usb::is_suspended();
            let ej_now = is_media_ejected();
            if cfg_now && (!was_configured || (was_ejected && !ej_now)) {
                was_configured = true;
                was_ejected = ej_now;
                let line = if ej_now {
                    *b"USB: EJECTED    "
                } else {
                    fmt_sd_usb_status(mb, usb::is_high_speed(), READ_ONLY)
                };
                let _ = DISPLAY_CH.try_send(DisplayCmd::WriteLine {
                    row: 1,
                    len: COLS,
                    buf: line,
                });
            } else if cfg_now && ej_now && !was_ejected {
                was_ejected = true;
                let _ = DISPLAY_CH.try_send(DisplayCmd::WriteLine {
                    row: 1,
                    len: COLS,
                    buf: *b"USB: EJECTED    ",
                });
                if auto_reboot_on_eject {
                    // Let the host receive the START_STOP_UNIT CSW before disconnecting.
                    Timer::after_millis(250).await;
                    break;
                }
            } else if !cfg_now && was_configured {
                was_configured = false;
                was_ejected = ej_now;
                let _ = DISPLAY_CH.try_send(DisplayCmd::WriteLine {
                    row: 1,
                    len: COLS,
                    buf: *b"USB: DETACHED   ",
                });
                if auto_reboot_on_eject {
                    Timer::after_millis(250).await;
                    break;
                }
            }
            Timer::after_millis(20).await;
        }
    };

    match select(usb_and_msc, monitor).await {
        Either::First(_) | Either::Second(_) => {
            set_storage_mode(StorageMode::Firmware);
            {
                let mut sd_guard = sd_mutex.lock().await;
                sd_guard.abort_dma();
                let _ = sd_guard.flush();
            }
            usb::force_disconnect();
            STORAGE_QUIESCED.store(true, Ordering::Release);
            if auto_reboot_on_eject && !SHUTDOWN_REQ.load(Ordering::Acquire) {
                console::reboot_now();
            }
        }
    }
}

fn kernel_main() -> ! {
    let mut p = Peripherals::take().expect("Peripherals already taken");

    p.power.init();
    p.dmac0.reset_and_enable();
    time::init(p.clocks.sysclk_hz());
    p.clocks.init_audio_pll_44k1();

    itcm_show_banner(&mut p.lcd);

    // Initialize 5-pin DIN MIDI UART (Channel 6 @ 31,250 baud) alongside the panel Sub-CPU.
    p.midi_din.init();

    // Initialize Sub-CPU AFTER LCD init (which blocks ~210 ms) and immediately
    // drain the Sub-CPU's initial state dump so Channel 4's RX FIFO never overruns.
    p.panel.init();
    let boot_scan_end = time::now_ms().wrapping_add(150);
    while time::now_ms() < boot_scan_end {
        while p.panel.poll_event().is_some() {}
    }

    let usb_profile = unsafe { usb_audio::consume_oneshot_usb_profile() };
    let oneshot_msc = usb_profile == mc1r1_shared::usb_audio_desc::UsbProfile::StorageMsc;
    let storage_mode = p.panel.is_held(button::PROJECT) || oneshot_msc;
    let mut mounted_mb: Option<u32> = None;
    if storage_mode {
        p.lcd.write_line(0, b"  STORAGE MODE  ");
        match p.sd.mount() {
            Ok(info) => {
                let mut mbr = [0u8; 512];
                match p.sd.read_block(0, &mut mbr) {
                    Ok(()) => {
                        let mb = (info.block_count / 2048) as u32;
                        let sig = u16::from_be_bytes([mbr[510], mbr[511]]);
                        let line = fmt_sd_status(mb, sig);
                        p.lcd.write_line(1, &line);
                        mounted_mb = Some(mb);
                    }
                    Err(e) => {
                        let line = fmt_sd_err(e);
                        p.lcd.write_line(1, &line);
                    }
                }
            }
            Err(e) => {
                let line = fmt_sd_err(e);
                p.lcd.write_line(1, &line);
            }
        }
        p.lcd.flush();
    } else {
        // Normal boot: Core 0 firmware owns SD via embedded-sdmmc (StorageMode::Firmware).
        set_storage_mode(StorageMode::Firmware);
        let fat_line = match probe_fat_volume(&mut p.sd) {
            Ok(summary) => fmt_fat_summary(summary),
            Err(e) => fmt_fat_err(e),
        };
        p.lcd.write_line(0, &fat_line);
        p.lcd.flush();

        // Initialize inter-core mailbox, load Core 1 (idm1 + sdram1) unless pre-loaded
        // by mc-101-boot (`CORE1_PRELOADED_MAGIC`), and release Core 1.
        // SAFETY: Called once before core1_ipc_task starts and before releasing Core 1.
        unsafe { HelloMailbox::get().init_core0() };
        p.qspi1.init();

        // Hardware PoC: probe read-only QSPI0 RPG69_C0C (0x0100_0000) and QSPI1 RPG69_C1C (0x0040_0000).
        {
            use mc1r1_shared::qspi_toc::{QspiEntry, QspiHeader, QSPI_HEADER_LEN};

            let mut hdr = [0u8; 256];
            if p.qspi0.read_c0c(0x0100_0000, &mut hdr).is_ok() {
                QSPI0_C0C_HDR0.store(
                    u32::from_le_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]),
                    Ordering::Relaxed,
                );
                if let Ok(qh) = QspiHeader::parse(&hdr) {
                    QSPI0_C0C_INFO.store(
                        ((qh.qspi_off as u32) << 16) | (qh.num_files & 0xFFFF),
                        Ordering::Relaxed,
                    );
                    let ent0 = QspiEntry::parse(&hdr[qh.qspi_off + QSPI_HEADER_LEN..]).ok();
                    let first = ent0.as_ref().map(|e| e.name_str()).unwrap_or("?");
                    crate::log!(
                        "qspi0 C0C: QSPI@{} cnt={} first={}",
                        qh.qspi_off,
                        qh.num_files,
                        first
                    );
                } else {
                    crate::log!(
                        "qspi0 C0C: no magic {:02x}{:02x}{:02x}{:02x} / {:02x}{:02x}{:02x}{:02x}",
                        hdr[0], hdr[1], hdr[2], hdr[3], hdr[0x20], hdr[0x21], hdr[0x22], hdr[0x23]
                    );
                }
            }
            p.qspi1.read_pio(0x0040_0000, &mut hdr);
            QSPI1_C1C_HDR0.store(
                u32::from_le_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]),
                Ordering::Relaxed,
            );
            if let Ok(qh1) = QspiHeader::parse(&hdr) {
                QSPI1_C1C_INFO.store(
                    ((qh1.qspi_off as u32) << 16) | (qh1.num_files & 0xFFFF),
                    Ordering::Relaxed,
                );
                let ent0 = QspiEntry::parse(&hdr[qh1.qspi_off + QSPI_HEADER_LEN..]).ok();
                let first = ent0.as_ref().map(|e| e.name_str()).unwrap_or("?");
                crate::log!(
                    "qspi1 C1C: QSPI@{} cnt={} first={}",
                    qh1.qspi_off,
                    qh1.num_files,
                    first
                );
            } else {
                crate::log!(
                    "qspi1 C1C: no magic {:02x}{:02x}{:02x}{:02x} / {:02x}{:02x}{:02x}{:02x}",
                    hdr[0], hdr[1], hdr[2], hdr[3], hdr[0x20], hdr[0x21], hdr[0x22], hdr[0x23]
                );
            }
        }
        let preloaded = unsafe {
            let ptr = CORE1_PRELOADED_MAGIC_ADDR as *mut u32;
            let ok = core::ptr::read_volatile(ptr) == CORE1_PRELOADED_MAGIC;
            if ok {
                core::ptr::write_volatile(ptr, 0);
            }
            ok
        };
        // Stock CH1 boot-publish contract (PLAN §3.6 item 4, cross_core §3,
        // vendor CRT0 ScatterLoadAndLaunchKernel 0x6000_0040): publish the
        // IPC anchors, seed g_pC1IPCBase, write the Core 1 SysTick rate
        // (Core1BootInit 0x01101A1A step 2 reads 0x2008_00DC / 1000), zero
        // shared-SRAM BSS + wave RAM — all before Core 1 exits reset.
        unsafe {
            mc1r1_shared::boot::publish_anchors();
            mc1r1_shared::boot::seed_core1_ipc_base();
            mc1r1_shared::mmio::ipc_queue::zero_windows();
            mc1r1_shared::mmio::reg_write(
                mc1r1_shared::sram::CORE1_TICK_RATE,
                p.clocks.sysclk_hz(),
            );
            mc1r1_shared::boot::zero_shared_sram_bss();
            mc1r1_shared::boot::zero_wave_ram();
        }
        if preloaded || p.qspi1.load_core1() {
            p.qspi1.release_core1();
        }
    }

    let executor = EXECUTOR.init(Executor::new());
    // Boot-trace marker (probe session): the last synchronous line before
    // the executor takes the LCD. If row 1 never advances past this, the
    // executor/task layer is the failure, not the boot block.
    p.lcd.write_line(1, b"EXEC START      ");
    p.lcd.flush();
    let lcd = p.lcd;
    let panel = p.panel;
    let midi_din = p.midi_din;
    let power = p.power;
    let sd = p.sd;
    let usb = p.usb;
    executor.run(|spawner| {
        spawner.spawn(display_task(lcd).unwrap());
        if storage_mode {
            spawner.spawn(power_monitor_task(power).unwrap());
            if let Some(mb) = mounted_mb {
                spawner.spawn(usb_msc_task(usb, sd, mb, oneshot_msc).unwrap());
            }
        } else {
            let sd_mutex: &'static SharedSd = SHARED_SD.init(Mutex::new(sd));
            spawner.spawn(boot_seq(spawner, power, panel, midi_din, usb, sd_mutex).unwrap());
        }
    });
}

/// Fault banner (probe session law): LCD FIRST (init + write before any
/// peripheral touch), `force_disconnect` runs only after the banner is
/// visible, and the display carries CFSR + MMFAR/BFAR + stacked PC so a
/// fault self-reports its address. A faulting fault handler leaves the
/// pre-fault display frozen — indistinguishable from a silent hang.
unsafe fn fault_banner(sp: *const u32, tag: &[u8; 16]) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    #[inline(always)]
    fn hex8(v: u32, buf: &mut [u8], at: usize) {
        for i in 0..8 {
            buf[at + i] = HEX[((v >> (4 * (7 - i))) & 0xF) as usize];
        }
    }
    // Reads of 0xE000_EDxx are always safe on Cortex-M4; the stacked frame
    // is on the faulting stack (MSP at fault entry — our task context).
    let cfsr = core::ptr::read_volatile(0xE000_ED28 as *const u32);
    let mmfar = core::ptr::read_volatile(0xE000_ED34 as *const u32);
    let bfar = core::ptr::read_volatile(0xE000_ED38 as *const u32);
    let pc = core::ptr::read_volatile(sp.add(6));
    let far = if cfsr & 0x8000 != 0 { bfar } else { mmfar };

    let mut lcd = LcdCh7::new();
    lcd.init();
    lcd.write_line(0, tag);
    // 2-line display law: row 1 alternates the faulting address (BFAR if
    // set, else MMFAR) and the stacked PC every ~2 s, so both critical
    // words are readable on the two available rows.
    let mut l1 = *b"ADDR=00000000   ";
    hex8(far, &mut l1, 5);
    let mut lpc = *b"PC =00000000    ";
    hex8(pc, &mut lpc, 4);
    lcd.write_line(1, &l1);
    lcd.flush();

    usb::force_disconnect();

    // mc-101-boot off-switch law (fault_halt): the soft power switch
    // stays live while halted, because the halt loop runs in THREAD
    // context where the SysTick time driver advances poll_tick. Inside
    // the HardFault exception SysTick (lowest priority) can never fire,
    // poll_tick freezes, and the switch dies. So: patch the stacked
    // frame to return into fault_park instead of looping here.
    FAULT_FAR.store(far, core::sync::atomic::Ordering::Relaxed);
    FAULT_PC.store(pc, core::sync::atomic::Ordering::Relaxed);
    let park = fault_park as *const () as u32 | 1;
    (sp.add(6) as *mut u32).write_volatile(park);
    (sp.add(7) as *mut u32).write_volatile(0x0100_0000); // xPSR: Thumb
}

/// Halted-state park (thread context after the fault handler returns):
/// keeps the soft power switch polling alive (mc-101-boot fault_halt
/// pattern: poll_tick + time::delay_ms) and keeps flipping ADDR/PC.
fn fault_park() -> ! {
    use core::sync::atomic::Ordering;
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    #[inline(always)]
    fn hex8(v: u32, buf: &mut [u8], at: usize) {
        for i in 0..8 {
            buf[at + i] = HEX[((v >> (4 * (7 - i))) & 0xF) as usize];
        }
    }
    let far = FAULT_FAR.load(Ordering::Relaxed);
    let pc = FAULT_PC.load(Ordering::Relaxed);
    let mut l1 = *b"ADDR=00000000   ";
    hex8(far, &mut l1, 5);
    let mut lpc = *b"PC =00000000    ";
    hex8(pc, &mut lpc, 4);
    let mut lcd = LcdCh7::new();
    let mut pwr = PowerCtl::new();
    let mut flip = false;
    loop {
        crate::time::wd_pet(); // deliberate park: never reap the park
        if pwr.poll_tick() {
            pwr.safe_shutdown(&mut lcd, || {});
        }
        time::delay_ms(20);
        flip = !flip;
        if flip {
            lcd.write_line(1, &lpc);
            lcd.flush();
        } else {
            lcd.write_line(1, &l1);
            lcd.flush();
        }
    }
}

/// EXC_RETURN bit 2 picks MSP vs PSP for the pushed frame; the naked
/// trampolines hand the frame pointer to the tagged banner dispatchers.
#[no_mangle]
#[unsafe(naked)]
pub unsafe extern "C" fn HardFault_Handler() {
    core::arch::naked_asm!(
        "tst lr, #4",
        "mrs  r0, PSP",
        "it   eq",
        "mrseq r0, MSP",
        "b {h}",
        h = sym hard_fault_with_sp,
    )
}

/// Record a hardware fault into the retained panic slots (#856): the
/// same `record_panic` formatter is reused (CFSR/HFSR/BFAR/MMFAR are
/// read live, valid in fault context); `file`/`line` are 0 and the
/// message carries the dispatcher tag + stacked PC. `dump` shows it
/// after the auto-recovery reboot.
unsafe fn record_fault(sp: *const u32, tag: &[u8]) {
    use core::fmt::Write;
    let pc = core::ptr::read_volatile(sp.add(6));
    let mut mw = mc1r1_shared::mmio::nvic::MsgWriter::new();
    let _ = mw.write_fmt(format_args!(
        "{} PC={pc:08X}",
        core::str::from_utf8(tag).unwrap_or("FAULT")
    ));
    mc1r1_shared::mmio::nvic::record_panic(sp as *const u32 as u32, 0, 0, &mw.buf[..mw.n]);
}

unsafe extern "C" fn hard_fault_with_sp(sp: *const u32) {
    fault_banner(sp, b"FAULT: HARDFAULT");
    // #856: a fault (e.g. a blind probe read) records forensics and
    // AUTO-RECOVERS with a warm reboot (swapped-key law #838: fires
    // fine from fault context, the sequence spins cycles not SysTick).
    // SafeMode (crash-loop breaker): park via the patched stacked PC
    // (return = exception return into fault_park, switch stays live).
    record_fault(sp, b"HARDFAULT");
    if !mc1r1_shared::mmio::nvic::safemode() {
        mc1r1_shared::mmio::nvic::sysreset_req();
    }
}

#[no_mangle]
#[unsafe(naked)]
pub unsafe extern "C" fn Default_Handler() {
    core::arch::naked_asm!(
        "tst lr, #4",
        "mrs  r0, PSP",
        "it   eq",
        "mrseq r0, MSP",
        "b {h}",
        h = sym default_fault_with_sp,
    )
}

unsafe extern "C" fn default_fault_with_sp(sp: *const u32) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let ipsr: u32;
    asm!("mrs {}, ipsr", out(reg) ipsr, options(nomem, nostack, preserves_flags));
    let mut msg = *b"FAULT: IRQ 0x00 ";
    msg[13] = HEX[((ipsr >> 4) & 0xF) as usize];
    msg[14] = HEX[(ipsr & 0xF) as usize];
    fault_banner(sp, &msg);
    // #856: same record + auto-recover law as the HardFault dispatcher
    // (an unexpected IRQ firing on an armed peripheral is a routine
    // outcome of the probe agenda's pokes; the console must live again).
    record_fault(sp, &msg[7..15]);
    if !mc1r1_shared::mmio::nvic::safemode() {
        mc1r1_shared::mmio::nvic::sysreset_req();
    }
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    // #848 retained-RAM panic dump: record MSP + SCB fault words +
    // location + message into the SRAM0-mid retained block, then
    // AUTO-RECOVER with a warm reboot (the panic runs in thread
    // context: SysTick delays and the proven reset sequence work).
    // SafeMode (this boot inherited a pre-heartbeat death): park with
    // the mc-101-boot soft-power law alive and NEVER reboot — the
    // crash-loop breaker.
    let msp: u32;
    unsafe {
        asm!("mrs {}, MSP", out(reg) msp, options(nomem, nostack, preserves_flags));
    }
    {
        use core::fmt::Write;
        let mut mw = mc1r1_shared::mmio::nvic::MsgWriter::new();
        // PanicMessage implements Display (empty when no message).
        let _ = mw.write_fmt(format_args!("{}", info.message()));
        let (file, line) = match info.location() {
            Some(l) => (l.file().as_ptr() as u32, l.line() as u32),
            None => (0, 0),
        };
        mc1r1_shared::mmio::nvic::record_panic(msp, file, line, &mw.buf[..mw.n]);
    }
    let safe = mc1r1_shared::mmio::nvic::safemode();

    let mut lcd = LcdCh7::new();
    lcd.init();
    lcd.write_line(0, if safe { b"SAFE: PANIC HALT" } else { b"FAULT: PANIC    " });
    // Row 1: this boot's count + retained panic-record presence. The
    // dump is read over the console (`dump`) after the auto-reboot.
    let mut l1 = *b"BOOT=0000     -P";
    hex4(mc1r1_shared::mmio::nvic::boot_count(), &mut l1, 5);
    l1[14] = b'-';
    l1[15] = if mc1r1_shared::mmio::nvic::panic_dump().is_some() { b'P' } else { b'-' };
    lcd.write_line(1, &l1);
    lcd.flush();
    usb::force_disconnect();

    if safe {
        // Park in THREAD context (mc-101-boot fault_halt law: poll_tick
        // keeps the soft power switch live; a hardfault-context loop
        // freezes it and forces a power pull).
        let mut pwr = PowerCtl::new();
        loop {
            crate::time::wd_pet(); // deliberate park: never reap
            if pwr.poll_tick() {
                pwr.safe_shutdown(&mut lcd, || {});
            }
            time::delay_ms(20);
        }
    }
    // Let the banner + USB disconnect settle, then reboot (#838 law:
    // the swapped-key sequence lands from thread context).
    time::delay_ms(1500);
    mc1r1_shared::mmio::nvic::sysreset_req()
}

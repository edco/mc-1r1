//! USB-serial debug console over CDC-ACM (`embassy-usb` class) — the
//! remote-debug cycle: stream firmware to the SD card (the paths
//! `mc-101-boot` loads), reboot into it, and watch live logs, all over one
//! serial port. Protocol + frame parsing are pure in
//! `mc1r1_shared::console` (PLAN §8 law 7(c)); this module is the I/O glue.
//!
//! Wire: composite USB device (MSC if0 + CDC-ACM if1/if2). ASCII command
//! lines on the data interface; `send` switches to binary frames
//! (8-byte header + payload, ≤ 512 B chunks per frame) until the
//! terminator frame, then the line mode resumes.
//!
//! USB-layer law (vendor ground truth, kernel `UsbApplyDescRecords`
//! `0x60023190`): the BMC is endpoint-centric — `USB_IFACE_CFG` is an
//! SCI-channel register (no interface-count field) and CFG-RAM words
//! carry no iface field; composites route in software by EP address.

use core::cell::RefCell;
use core::fmt::{self, Write};
use core::ops::ControlFlow;
use core::sync::atomic::{AtomicBool, Ordering};

use embassy_executor::Spawner;
use embassy_futures::join::join;
use embassy_futures::select::{select, Either};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::blocking_mutex::Mutex as SyncMutex;
use embassy_time::Timer;
use embassy_usb::class::cdc_acm::{CdcAcmClass, ControlChanged, Receiver, Sender, State};
use embassy_usb::{Builder, Config};
use embedded_sdmmc::{Mode, VolumeIdx, VolumeManager};

use mc1r1_shared::console::{self as proto, Crc32, Frame, FRAME_HDR};
use mc1r1_shared::logstream::LogRing;
use mc1r1_shared::mmio::{self, nvic};

use crate::fs::{ArbitratedSd, Mc1r1TimeSource};
use crate::hal::TextDisplay;
use crate::msc::{
    set_storage_mode, storage_mode, AsyncMsc, MscControlHandler, SharedSd, StorageMode,
};
use crate::sd::{SdCard, SdError};
use crate::usb::{self, BmcEndpointIn, BmcEndpointOut, UsbDevice};
use crate::time;

// ---- Direct LCD trace (probe session) ---------------------------------------

/// Synchronous row-1 trace written straight to the display window.
/// Console-build phases run in one long synchronous section: while it
/// spins, the display task is starved and channel markers stay invisible,
/// so the markers must bypass the channel. The boot-time write path
/// (new + write_line + flush) is the proven one.
pub(crate) fn lcd_trace(label: &[u8]) {
    use crate::hal::TextDisplay;
    let mut lcd = crate::display::LcdCh7::new();
    let mut buf = [b' '; 16];
    let n = label.len().min(16);
    buf[..n].copy_from_slice(&label[..n]);
    lcd.write_line(1, &buf);
    lcd.flush();
}

// ---- Log stream (`log!` macro target) ---------------------------------------

static LOG_RING: SyncMutex<CriticalSectionRawMutex, RefCell<LogRing>> =
    SyncMutex::new(RefCell::new(LogRing::new()));

/// Console-side log streaming switch (`log on|off`); the ring records
/// unconditionally so `log on` also reveals the trailing 2 KiB of history.
pub static LOG_TX_ON: AtomicBool = AtomicBool::new(false);

/// Bulk-OUT packets received by the console loop (#822 row-1 probe).
static RX_PKTS: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);

/// Bytes of the most recent `dispatch` (1 = the last command succeeded
/// at parse time). Census row 1 `G` digit: `1` = last command parsed OK,
/// `0` = parse failure / none yet. The #834 reset probe reads the panel
/// to learn whether a `reboot` line ever reached the parser at all.
static LAST_CMD_OK: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

/// True when the last console command parsed successfully.
pub fn last_cmd_ok() -> bool {
    LAST_CMD_OK.load(Ordering::Relaxed)
}

/// Busy-wait `ms` using the SysTick-derived clock (`time::now_ms`,
/// IRQ-context-safe, no executor Timer task): the #834 reboot leg must
/// not depend on embassy timers, which proved fragile in this driver
/// (observed: the leg parked forever, console RX died with it).
pub fn busy_wait_ms(ms: u64) {
    let t0 = crate::time::now_ms();
    while crate::time::now_ms().wrapping_sub(t0) < ms {
        core::hint::spin_loop();
    }
}

/// Console RX packet census (the durable row-1 census line, #823).
pub fn rx_pkts() -> u32 {
    RX_PKTS.load(Ordering::Relaxed)
}

struct BufWriter {
    buf: [u8; 256],
    n: usize,
}

impl Write for BufWriter {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for &b in s.as_bytes() {
            if self.n < self.buf.len() {
                self.buf[self.n] = b;
                self.n += 1;
            }
        }
        Ok(())
    }
}

/// Format one record into the log ring (ring drops oldest on overflow).
pub fn log_write(args: fmt::Arguments) {
    let mut w = BufWriter { buf: [0; 256], n: 0 };
    let _ = w.write_fmt(args);
    if w.n == 0 {
        return;
    }
    LOG_RING.lock(|cell| cell.borrow_mut().publish(&w.buf[..w.n]));
}

/// `log!("tick {}", n)` — append a formatted record to the console log ring.
#[macro_export]
macro_rules! log {
    ($($arg:tt)*) => { $crate::console::log_write(format_args!($($arg)*)) };
}

// ---- Console task ------------------------------------------------------------

/// Device-config probe ladder (PLAN §5.9 probe item #9):
/// `0` = MSC-only (hardware-VERIFIED enumeration),
/// `1` = CDC-ACM only (2 interfaces — the vendor driver proves the BMC
/// routes composites by endpoint address; `USB_IFACE_CFG` keeps the
/// boot-verified constant in every mode),
/// `2` = composite MSC + CDC-ACM (3 interfaces).
/// Current on-device step: `1` = CDC-only on the #826 Boot ROM EP law
/// (notification int-IN = slotless EP12, data pair EP3 OUT / EP4 IN =
/// the mask-ROM + MSC-hardware-proven geometry; the old allocation
/// parked EP4 on the notification EP and pushed bulk IN onto the
/// hardware-inert EP5, wedging the IN gate spin).
const DEV_MODE: u8 = 1;

/// #835 staged reset: `false` = `reboot` answers "Rebooting..." and does
/// nothing else (proves the RX→dispatch→TX path end-to-end for this
/// command). `true` = fires the #834 AIRCR key matrix after the reply.
/// #838: ARMED — the #837 load proved the full chain for `reboot`
/// (wire trace `reboot\n` intact, `disp:reboot`, `Rebooting...` seen),
/// so the reset action is now the only unproven link. Evidence of a
/// landing reset: the host session dies + dmesg detach/attach; if the
/// console instead answers `ERR reset inert`, the census T digit
/// (writes fired, 1..4) + A snapshot decode the key/gate law.
const REBOOT_ARMED: bool = true;

/// Composite debug device: MSC (if0, endpoints move into `msc_run_task` on
/// the `msc on` command) + CDC-ACM console (if1 comm / if2 data). The
/// console loop runs beside `usb_dev.run()`.
#[embassy_executor::task]
pub async fn console_task(usb: UsbDevice, spawner: Spawner, sd: &'static SharedSd) {
    // Boot-trace markers on row 1 (probe session): each proves the task
    // reached that build phase. A hang between markers is now localized
    // (entry = task polled; BUILD-1 = Builder built; BUILD-2 = classes +
    // build done; CONSOLE UP = composite built, attach pending in run()).
    lcd_trace(b"T:CONSOLE");
    let mut cfg = Config::new(0x0582, 0x022C); // Roland MC-101 ids
    cfg.manufacturer = Some("Roland");
    cfg.product = Some("MC-1R1 debug");
    cfg.serial_number = Some("000000000002");
    cfg.max_packet_size_0 = 64;
    cfg.self_powered = true;
    cfg.max_power = 0;

    let mut config_desc = [0u8; 256];
    let mut bos_desc = [0u8; 64];
    let mut msos_desc = [0u8; 64];
    let mut control_buf = [0u8; 128];
    let mut ctrl_handler = MscControlHandler::new();
    let mut cdc_state = State::new();

    // Composite iface counts are pure software: the vendor runs a
    // 4-interface audio+MIDI device on this controller with
    // `USB_IFACE_CFG` at the boot-verified constant (no iface-count field
    // exists — the #811/#812 generalization was the EP0 killer).

    let mut builder = Builder::new(
        usb,
        cfg,
        &mut config_desc,
        &mut bos_desc,
        &mut msos_desc,
        &mut control_buf,
    );
    builder.handler(&mut ctrl_handler);
    lcd_trace(b"T:BUILD-1");

    // if0: Mass Storage (bulk pair) — absent in CDC-only mode.
    let msc_eps = if DEV_MODE != 1 {
        let mut func = builder.function(0x08, 0x06, 0x50);
        let mut iface = func.interface();
        let mut alt = iface.alt_setting(0x08, 0x06, 0x50, None);
        let ep_out = alt.endpoint_bulk_out(None, 512);
        let ep_in = alt.endpoint_bulk_in(None, 512);
        drop(func);
        Some((ep_out, ep_in))
    } else {
        None
    };
    lcd_trace(b"T:MSC");

    match DEV_MODE {
        0 => {
            // Proven law config: MSC-only, IFACE_CFG=(1<<24), iface 0.
            lcd_trace(b"T:NOCDC");
            let mut dev = builder.build();
            lcd_trace(b"T:BUILT");
            crate::log!("console: MSC-only device (CDC probe law off)");
            lcd_trace(b"MSC ONLY    ");
            // Endpoints idle under StorageMode::Firmware (the `msc on`
            // command channel lives on CDC); the device answers EP0.
            dev.run().await;
        }
        1 => {
            // CDC-ACM only: comm iface 0 (notif-IN) + data iface 1
            // (bulk pair). Software routing: the CFG-RAM words carry no
            // iface field (vendor law); EP0/config/descriptors are all
            // embassy-usb software. Enumeration is the probe.
            // Data mps 512: High Speed bulk (the host flags 64-byte HS
            // bulk as "invalid maxpacket"; the vendor's HS composites
            // use 512 B bulk too).
            let cdc = CdcAcmClass::new(&mut builder, &mut cdc_state, 512);
            lcd_trace(b"T:CDC");
            let mut dev = builder.build();
            lcd_trace(b"T:BUILT");
            let (mut tx, mut rx, ctl) = cdc.split_with_control();
            crate::log!("console: CDC-only device (2 ifaces)");
            lcd_trace(b"CDC ONLY    ");
            join(
                dev.run(),
                console_loop(&mut tx, &mut rx, &ctl, spawner, sd, None),
            )
            .await;
        }
        _ => {
            // Composite MSC + CDC-ACM (3 ifaces, software-routed).
            // Data mps 512: High Speed bulk (the host flags 64-byte HS
            // bulk as "invalid maxpacket"; the vendor's HS composites
            // use 512 B bulk too).
            let cdc = CdcAcmClass::new(&mut builder, &mut cdc_state, 512);
            lcd_trace(b"T:CDC");
            let mut dev = builder.build();
            lcd_trace(b"T:BUILT");
            let (mut tx, mut rx, ctl) = cdc.split_with_control();
            crate::log!("console up (composite MSC+CDC, 3 ifaces)");
            lcd_trace(b"CONSOLE UP");
            join(
                dev.run(),
                console_loop(&mut tx, &mut rx, &ctl, spawner, sd, msc_eps),
            )
            .await;
        }
    }
}

async fn console_loop(
    tx: &mut Sender<'_, UsbDevice>,
    rx: &mut Receiver<'_, UsbDevice>,
    ctl: &ControlChanged<'_>,
    spawner: Spawner,
    sd: &'static SharedSd,
    mut msc_eps: Option<(BmcEndpointOut, BmcEndpointIn)>,
) {
    // Bus-configured gate (#820): endpoint futures return Ready(Disabled)
    // before SET_CONFIG, so polling them pre-config busy-spins this task
    // and starves `dev.run()` (the CDC/composite EP0 killer). Park on the
    // timer until configured; on reconfiguration/reset (configured drops),
    // re-enter the gate (never return: `join` would end `dev.run()`).
    loop {
    while !usb::bus_configured() {
        Timer::after_millis(50).await;
    }
    // #823: transient row-1 markers are overwritten by the 10 s census
    // repaint, so the gate/counter state rides the census line instead
    // (main.rs core1_ipc_task paints "S… U… R… G…").
    //
    // The greeting rides the DTR rising edge, not configure time and not
    // first RX (#832 supersedes #828's trigger): the host's tty layer
    // sends SET_LINE_CODING/CTL_STREAM requests that assert DTR when the
    // port opens, visible via `ControlChanged::dtr()`. First-RX missed
    // pure-reader sessions (`cat` before any echo); configure-time FIFO
    // writes are discarded by the host's toggle reset. Re-greets on
    // every DTR rise (port close/reopen).
    let mut dtr_prev = false;
    let mut buf = [0u8; 64];
    let mut line = [0u8; 128];
    let mut llen = 0usize;
    while usb::bus_configured() {
        match select(rx.read_packet(&mut buf), Timer::after_millis(200)).await {
            Either::First(Ok(n)) => {
                RX_PKTS.fetch_add(1, Ordering::Relaxed);
                // #836 wire-trace: every OUT packet as hex + per-packet
                // dropped-control-byte count, streamed by `log on`. The
                // reboot/gibberish line-merge report (their bytes sat in
                // the line buffer until `help` dispatched the merged
                // line) points at trailing-newline loss; this proves
                // whether the newlines ever reach the assembler.
                {
                    let seq = RX_PKTS.load(Ordering::Relaxed);
                    let mut s = Sink::new();
                    let _ = write!(s, "pkt{seq}[{n}]:");
                    for &b in &buf[..n.min(24)] {
                        let _ = write!(s, "{b:02x}");
                    }
                    let txt = core::str::from_utf8(s.bytes()).unwrap_or("pkt?");
                    crate::log!("{txt}");
                }
                let mut dropped = 0u32;
                for &b in &buf[..n] {
                    if b == b'\n' || b == b'\r' {
                        crate::log!("nl@llen{llen}");
                        if llen > 0 {
                            let l = core::str::from_utf8(&line[..llen]).unwrap_or("");
                            crate::log!("disp:{}", l);
                            dispatch(l, tx, rx, spawner, sd, &mut msc_eps).await;
                            llen = 0;
                        }
                    } else if llen == 0 && b < 0x20 {
                        // Drop leading control bytes: toggle-reset residue
                        // prefixed a stray NUL to the first command line
                        // (observed: "ERR ? (help)" on a clean `help`).
                        dropped += 1;
                    } else if llen < line.len() {
                        line[llen] = b;
                        llen += 1;
                    }
                }
                if dropped > 0 {
                    crate::log!("drop{dropped}");
                }
            }
            // Disabled (EP torn down / bus dropped): yield, the outer
            // while-gate rechecks configuration; never spin on Ready.
            Either::First(Err(_)) => Timer::after_millis(50).await,
            Either::Second(()) => flush_logs(tx).await,
        }
        // DTR poll on every loop tick (the 200 ms timer bounds latency):
        // greet on the rising edge.
        let dtr = ctl.dtr();
        if dtr && !dtr_prev {
            wtx(tx, b"MC-1R1 debug console (help)\r\n").await;
        }
        dtr_prev = dtr;
    }
    }
}

/// Drain the log ring; stream it to the console when `log on` is set.
async fn flush_logs(tx: &mut Sender<'_, UsbDevice>) {
    let mut chunk = [0u8; 192];
    loop {
        let taken = LOG_RING.lock(|cell| {
            cell.borrow_mut().take(chunk.len(), |b| {
                chunk[..b.len()].copy_from_slice(b);
                true
            })
        });
        if taken == 0 {
            return;
        }
        if LOG_TX_ON.load(Ordering::Relaxed) {
            wtx(tx, &chunk[..taken]).await;
        }
    }
}

/// Dispatch one ASCII command line.
async fn dispatch(
    line: &str,
    tx: &mut Sender<'_, UsbDevice>,
    rx: &mut Receiver<'_, UsbDevice>,
    spawner: Spawner,
    sd: &'static SharedSd,
    msc_eps: &mut Option<(BmcEndpointOut, BmcEndpointIn)>,
) {
    let cmd = proto::parse_line(line);
    LAST_CMD_OK.store(!matches!(cmd, proto::Cmd::Unknown), Ordering::Relaxed);
    match cmd {
        proto::Cmd::Help => {
            let mut s = Sink::new();
            proto::help_text(&mut s);
            wtx(tx, s.bytes()).await;
        }
        proto::Cmd::Reboot => {
            // #835: `reboot` is shaped exactly like the proven `peek`
            // leg — one plain reply through `reply()` — and the reset
            // action is COMPILED OUT (REBOOT_ARMED = false). Rationale:
            // every prior reboot build showed no visible effect
            // anywhere (panel, dmesg, census), so first prove the
            // command reaches dispatch and the reply reaches the host.
            // Flip REBOOT_ARMED once "Rebooting..." lands.
            reply(tx, "Rebooting...\r\n").await;
            if REBOOT_ARMED {
                // Never returns; no embassy timers (BusySpin law).
                busy_wait_ms(300);
                nvic::mark_reset_try();
                let snap = nvic::try_sysreset();
                let _ = snap;
                loop {
                    core::hint::spin_loop();
                }
            }
        }
        proto::Cmd::Ver => {
            let mut s = Sink::new();
            let _ = write!(
                s,
                "MC1R1 core0 v{} up {}ms usb {}\r\n",
                env!("CARGO_PKG_VERSION"),
                time::now_ms(),
                if usb::is_high_speed() {
                    "HS"
                } else {
                    "FS"
                }
            );
            wtx(tx, s.bytes()).await;
        }
        proto::Cmd::Log(on) => {
            LOG_TX_ON.store(on, Ordering::Relaxed);
            reply(tx, if on { "OK log on\r\n" } else { "OK log off\r\n" }).await;
        }
        proto::Cmd::Msc(on) => {
            if on {
                match msc_eps.take() {
                    Some((out, inp)) => {
                        // Endpoints move into the task; MSC runs until reboot.
                        set_storage_mode(StorageMode::UsbMsc);
                        spawner.spawn(msc_run_task(sd, out, inp).unwrap());
                        reply(tx, "OK msc on (SD exposed; reboot to exit)\r\n").await;
                    }
                    None => reply(tx, "ERR msc active\r\n").await,
                }
            } else {
                reply(tx, "ERR msc off: reboot to exit\r\n").await;
            }
        }
        proto::Cmd::Peek { addr, words } => {
            // #856 read guard: an unmapped read from Core 0 BusFaults into
            // fault park (observed: 0x2009_B9C, a Core-1-view SARAM cell —
            // the Core 0 SARAM window is 0x2008_0000..0x2008_C000). Same
            // allowlist law as poke, plus the read windows proven on HW.
            let allow = |a: u32| {
                a & 3 == 0
                    && matches!(a,
                        0x0100_0000..0x0105_0000  // ITCM0
                        | 0x0110_0000..0x0115_0000 // ITCM1 + IPC mailbox
                        | 0x0120_0000..0x0120_4000 // Boot ROM (>= 0x4000 times out)
                        | 0x2000_0000..0x2002_0000 // SRAM0
                        | 0x2008_0000..0x2008_C000 // SARAM (Core 0 view)
                        | 0x4000_0000..0x5000_0000 // BMC MMIO
                        | 0x6000_0000..0x6200_0000 // SDRAM (full 32 MiB)
                        | 0xE000_0000..0xE001_0000) // PPB (NVIC/SCB)
            };
            let mut s = Sink::new();
            let mut a = addr;
            for _ in 0..words {
                if !allow(a) {
                    let _ = write!(s, "ERR peek range @ {a:08X}\r\n");
                    break;
                }
                let v = unsafe { mmio::reg_read(a as usize) };
                let _ = write!(s, "{a:08X}={v:08X}\r\n");
                a = a.wrapping_add(4);
            }
            wtx(tx, s.bytes()).await;
        }
        proto::Cmd::Poke { addr, val } => {
            // POSTCARD stage 1 (#839): one guarded word write, echoing
            // the read-back. The allowlist is the BusFault guard: every
            // denied range is one a blind write could fault on (Boot ROM,
            // apertures we have not mapped) or must never be touched
            // (SCI power-off cells, anti-relapse law).
            let deny = match addr & 3 {
                0 => match addr {
                    // SCI power-off cells: NEVER write (anti-relapse law).
                    0x4002_6468 | 0x4002_646C => Some("sci"),
                    0x2000_0000..0x2002_0000 => None, // SRAM0
                    0x6000_0000..0x602C_C000 => None, // SDRAM (link.x)
                    0x0100_0000..0x0105_0000 => None, // ITCM0
                    0x4000_0000..0x5000_0000 => None, // BMC MMIO
                    0xE000_0000..0xE001_0000 => None, // PPB (NVIC/SCB)
                    _ => Some("range"),
                },
                _ => Some("align"),
            };
            match deny {
                Some(why) => {
                    let mut s = Sink::new();
                    let _ = write!(s, "ERR poke {why} @ {addr:08X}\r\n");
                    wtx(tx, s.bytes()).await;
                }
                None => {
                    unsafe { core::ptr::write_volatile(addr as *mut u32, val) };
                    let rb = unsafe { mmio::reg_read(addr as usize) };
                    let mut s = Sink::new();
                    let _ = write!(s, "{addr:08X}<={val:08X} read {rb:08X}\r\n");
                    wtx(tx, s.bytes()).await;
                }
            }
        }
        proto::Cmd::Panic => {
            // #848 self-test: prove the retained panic dump end-to-end
            // (record -> auto-reboot -> `dump` after re-enumeration).
            reply(tx, "OK panicking (retained dump test)\r\n").await;
            busy_wait_ms(300);
            panic!("console test panic #848: retained dump check");
        }
        proto::Cmd::Dump => {
            let mut s = Sink::new();
            match mmio::nvic::panic_dump() {
                Some(d) => {
                    let msg = core::str::from_utf8(&d.msg[..d.msg_len]).unwrap_or("?");
                    let _ = write!(
                        s,
                        "PANI boot={seq} msp={msp:08X} loc={file:08X}:{line}\r\n\
                         CFSR={cfsr:08X} HFSR={hfsr:08X} BFAR={bfar:08X} MMFAR={mmar:08X}\r\n\
                         msg[{mlen}]: {msg}\r\n",
                        seq = d.seq,
                        msp = d.msp,
                        file = d.file,
                        line = d.line,
                        cfsr = d.cfsr,
                        hfsr = d.hfsr,
                        bfar = d.bfar,
                        mmar = d.mmar,
                        mlen = d.msg_len,
                    );
                }
                None => {
                    let _ = write!(s, "no panic record (boot {})\r\n", mmio::nvic::boot_count());
                }
            }
            wtx(tx, s.bytes()).await;
        }
        proto::Cmd::Poweroff => {
            // #849 boot law (user-confirmed): console `reboot` is a
            // CORE-0 warm reset only — the core re-enters Reset_Handler
            // on the RAM/ITCM image; the boot ROM, App0, and mc-101-boot
            // never run, so the SD card is never re-read. The ONLY
            // full-boot reboot is the SCI soft power switch:
            // `safe_shutdown` (mc-101-boot's proven off-switch law)
            // cuts panel power; the panel button powers the full chain
            // back on = fresh SD image load.
            reply(tx, "OK powering off (press panel power to boot)\r\n").await;
            busy_wait_ms(500);
            let mut lcd = crate::display::LcdCh7::new();
            lcd.init();
            let mut pwr = crate::power::PowerCtl::new();
            pwr.safe_shutdown(&mut lcd, || {});
        }
        proto::Cmd::Bootrom => {
            // #851 full-remote-loop leg: re-enter the silicon mask
            // Boot ROM at its reset handler (docs/boot_rom_analysis.md
            // §3: Mode-4 QSPI boot = header 'BMC ' check -> PLL setup
            // (idempotent, same config) -> DMA the flashed App0 slot
            // (= mc-101-boot) into ITCM0 -> ITCM remap -> core soft
            // reset -> loader -> FRESH SD load -> app). The ROM's own
            // reset key works from ROM context (it boots production
            // units), and the jump touches no flash: the ROM only
            // reads QSPI0 sector 0. Recovery if the chain traps:
            // power button (panel shows the loader's banners).
            reply(tx, "OK jumping to boot ROM (full chain)\r\n").await;
            busy_wait_ms(500);
            bootrom_jump();
        }
        proto::Cmd::Wdtreset => {
            // #853 escalation Step C: the ROM's BUDW/BUDB protocols are
            // Renesas Synergy "UD Writer" lineage -> the 0x4005_2000
            // block is a Synergy WDT (probed: WDCSR=0 idle, WDCNTR=
            // FFFFFFFF preset, WDSTKIP=0x20 default). Synergy WDT
            // underflow asserts RESB = full-chip reset (the POR-class
            // line the #849/#851 laws say owns the real boot chain).
            // Arm minimal interval, mask interrupts, spin.
            reply(tx, "OK arming WDT (underflow = chip reset)\r\n").await;
            let wdt = 0x4005_2000usize;
            let rdw = |o: usize| unsafe { mmio::reg_read(wdt + o) };
            let wrw = |o: usize, v: u32| unsafe { mmio::reg_write(wdt + o, v) };
            wrw(0x04, 0xFFFF_FFFF); // WDCNTR preset
            wrw(0x08, 1); // WDSTKIP = 1 tick
            wrw(0x0C, 3); // WDTOR = overflow 3
            wrw(0x10, 0); // WDSTK = 0
            wrw(0x00, 0xA600 | 0x20); // WDCSR: key | start
            let mut s = Sink::new();
            let _ = write!(s, "armed WDCSR={:08X} WDCNTR={:08X} spin 5s\r\n", rdw(0), rdw(4));
            wtx(tx, s.bytes()).await;
            let _mask = nvic::irq_off();
            busy_wait_ms(5000);
            // Survived: the WDT never fired; report what latched.
            let mut s2 = Sink::new();
            let _ = write!(s2, "WDT survived WDCSR={:08X} WDCNTR={:08X}\r\n", rdw(0), rdw(4));
            wtx(tx, s2.bytes()).await;
        }
        proto::Cmd::Flash { path } => {
            // #852 self-reload: the true-reset ladder is exhausted
            // (#853: live AIRCR = core reset only, ROM re-entry dead,
            // no reset controller, WDT underflow inert) and POR is
            // the button. So the running image replays mc-101-boot's
            // load+handoff in software: stream + CRC-verify the C0A
            // container from the card into SDRAM staging, copy it
            // over the live image from the ITCM stub, jump.
            let target = path.unwrap_or("/firmware/mc1r1/MC1R1.C0A");
            let pp = match parse_path(target) {
                Some(p) => p,
                None => {
                    reply(tx, "ERR bad path\r\n").await;
                    return;
                }
            };
            reply(tx, "OK flashing (staging)\r\n").await;
            let staged = flash_stage(sd, &pp).await;
            match staged {
                Err(e) => {
                    let mut s = Sink::new();
                    let _ = write!(s, "ERR flash: {e}\r\n");
                    wtx(tx, s.bytes()).await;
                }
                Ok(n) => {
                    let kb = (n / 1024) as u32;
                    let mut s = Sink::new();
                    let _ = write!(s, "OK staged {} B (reloading)\r\n", n);
                    wtx(tx, s.bytes()).await;
                    busy_wait_ms(500);
                    let mut lcd = crate::display::LcdCh7::new();
                    lcd.init();
                    lcd.write_line(0, b"FLASH: RELOAD   ");
                    let mut l1 = *b"STAGED 000 KB   ";
                    l1[7] = b'0' + (kb / 100 % 10) as u8;
                    l1[8] = b'0' + (kb / 10 % 10) as u8;
                    l1[9] = b'0' + (kb % 10) as u8;
                    lcd.write_line(1, &l1);
                    lcd.flush();
                    busy_wait_ms(500);
                    // Diverges: new image takes the core.
                    unsafe { crate::flash::relocate_and_jump(n) }
                }
            }
        }
        proto::Cmd::C1Flash { path } => {
            // #862 hands-free Core 1 deploy: stage the C1A payload
            // prefix from the card into SDRAM staging, validate the
            // "QSPI" TOC, and post the C1RELOC record over window A.
            // Core 1's consumer leg copies its own images (sdram1 from
            // ITCM1, idm1 via the fixed trampoline page) and enters the
            // new vectors. Completion signal: the census S word drops
            // to the new stamp stream.
            let target = path.unwrap_or("/firmware/mc1r1/MC1R1.C1A");
            let pp = match parse_path(target) {
                Some(p) => p,
                None => {
                    reply(tx, "ERR bad path\r\n").await;
                    return;
                }
            };
            reply(tx, "OK c1 staging\r\n").await;
            match c1_stage_reloc(sd, &pp).await {
                Ok((idm, sd1)) => {
                    let mut s = Sink::new();
                    let _ = write!(
                        s,
                        "OK c1 reloc posted (idm {} B, sdram {} B)\r\n",
                        idm, sd1
                    );
                    wtx(tx, s.bytes()).await;
                }
                Err(e) => {
                    let mut s = Sink::new();
                    let _ = write!(s, "ERR c1flash: {e}\r\n");
                    wtx(tx, s.bytes()).await;
                }
            }
        }
        proto::Cmd::Ls => {
            let mut g = sd.lock().await;
            let mut s = Sink::new();
            fs_ls(&mut g, &mut s);
            wtx(tx, s.bytes()).await;
        }
        proto::Cmd::Send { path, len, crc } => {
            send_file(tx, rx, sd, path, len, crc).await;
        }
        proto::Cmd::Unknown => reply(tx, "ERR ? (help)\r\n").await,
    }
}

// ---- MSC activation task -----------------------------------------------------

#[embassy_executor::task]
async fn msc_run_task(sd: &'static SharedSd, mut ep_out: BmcEndpointOut, mut ep_in: BmcEndpointIn) {
    let mut msc = AsyncMsc::new(false);
    msc.run(&mut ep_out, &mut ep_in, sd).await;
    set_storage_mode(StorageMode::Firmware);
}

// ---- Small console I/O helpers -------------------------------------------------

struct Sink {
    buf: [u8; 1024],
    n: usize,
}

impl Sink {
    const fn new() -> Self {
        Self { buf: [0; 1024], n: 0 }
    }
    fn bytes(&self) -> &[u8] {
        &self.buf[..self.n]
    }
}

impl Write for Sink {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for &b in s.as_bytes() {
            if self.n < self.buf.len() {
                self.buf[self.n] = b;
                self.n += 1;
            }
        }
        Ok(())
    }
}

/// Write a chunk to the CDC data endpoint (≤ 1 packet per 64 B).
async fn wtx(tx: &mut Sender<'_, UsbDevice>, mut data: &[u8]) {
    while !data.is_empty() {
        let n = data.len().min(64);
        let _ = tx.write_packet(&data[..n]).await;
        data = &data[n..];
    }
}

async fn reply(tx: &mut Sender<'_, UsbDevice>, s: &str) {
    wtx(tx, s.as_bytes()).await;
}

// ---- `ls` -----------------------------------------------------------------------

type Vm<'x> = embedded_sdmmc::VolumeManager<ArbitratedSd<'x>, Mc1r1TimeSource, 4, 4, 1>;
type Vol<'x> = embedded_sdmmc::Volume<'x, ArbitratedSd<'x>, Mc1r1TimeSource, 4, 4, 1>;
/// `vm.open_volume` with the `vm` borrow made explicit (the returned
/// `Volume` borrows `vm`, which borrows the SD guard — keeps NLL from
/// killing `vm` while its outputs are alive).
fn open_vol_ok<'x>(vm: &'x Vm<'x>) -> Result<Vol<'x>, embedded_sdmmc::Error<SdError>> {
    vm.open_volume(VolumeIdx(0))
}

/// List `/`, `/firmware`, `/firmware/mc1r1` (the `mc-101-boot` search path).
fn fs_ls(sd: &mut SdCard, out: &mut Sink) {
    let vm = VolumeManager::new(ArbitratedSd(&*sd), Mc1r1TimeSource);
    // Scoped so the `vm` borrow ends before the temporaries below live.
    let root = {
        let r = open_vol_ok(&vm)
            .and_then(|vol| vol.open_root_dir())
            .map_err(|_| ());
        r
    };
    match root {
        Ok(root) => {
            let _ = write!(out, "/:\r\n");
            let _ = root.iterate_dir(|e| {
                emit_entry(out, e);
                ControlFlow::Continue(())
            });
            if let Ok(fw) = root.open_dir("firmware") {
                let _ = write!(out, "/firmware:\r\n");
                let _ = fw.iterate_dir(|e| {
                    emit_entry(out, e);
                    ControlFlow::Continue(())
                });
                if let Ok(mc) = fw.open_dir("mc1r1") {
                    let _ = write!(out, "/firmware/mc1r1:\r\n");
                    let _ = mc.iterate_dir(|e| {
                        emit_entry(out, e);
                        ControlFlow::Continue(())
                    });
                }
            }
        }
        Err(()) => {
            let _ = write!(out, "ERR volume/root\r\n");
        }
    }
}

fn emit_entry(out: &mut Sink, e: &embedded_sdmmc::DirEntry) {
    if e.attributes.is_volume() || e.attributes.is_hidden() {
        return;
    }
    let base = core::str::from_utf8(&e.name.base_name()).unwrap_or("????????");
    let ext = core::str::from_utf8(&e.name.extension()).unwrap_or("");
    let _ = write!(out, "  {base}");
    if !ext.is_empty() {
        let _ = write!(out, ".{ext}");
    }
    if e.attributes.is_directory() {
        let _ = write!(out, "/\r\n");
    } else {
        let _ = write!(out, "  {}B\r\n", e.size);
    }
}

// ---- `send <path> <len> <crc32>` frame stream ------------------------------------

/// Validate `/dir.../FILE[.EXT]` into components (dirs ≤ 12 chars, base
/// 1..=60, ext ≤ 3 — vfat-LFN shape; the loader and vendor firmware
/// both accept long names, so 8.3 is NOT imposed, ledger #840). The
/// returned `PathParts` borrows `path`.
struct PathParts<'a> {
    dirs: [&'a str; 3],
    ndirs: usize,
    file: &'a str,
}

fn parse_path(path: &str) -> Option<PathParts<'_>> {
    let mut parts = PathParts {
        dirs: [""; 3],
        ndirs: 0,
        file: "",
    };
    // Peekable: the "is this the final component?" test must NOT consume
    // the next segment. Plain `it.next()` did — `/firmware/mc1r1/X.BIN`
    // swallowed `mc1r1`, streamed into `/firmware` (observed, #831 load).
    let mut it = path.split('/').filter(|s| !s.is_empty()).peekable();
    loop {
        let Some(seg) = it.next() else { return None };
        let valid = seg
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'!' | b'#' | b'-' | b'_' | b'~' | b'.'));
        if !valid || seg.len() > 84 {
            return None;
        }
        if it.peek().is_none() {
            // Final component: FILE[.EXT], LFN shape (#840: mc-101-boot
            // and the vendor firmware accept long names, e.g. the
            // 12-char base `RPG69_C0A_up.bin`).
            let (base, ext) = match seg.rsplit_once('.') {
                Some((b, e)) => (b, e),
                None => (seg, ""),
            };
            if base.is_empty()
                || base.len() > 80
                || ext.len() > 8
                || base.contains('.')
                || ext.contains('.')
            {
                return None;
            }
            parts.file = seg;
            return Some(parts);
        }
        if seg.contains('.') || seg.len() > 12 || parts.ndirs >= 3 {
            return None;
        }
        parts.dirs[parts.ndirs] = seg;
        parts.ndirs += 1;
    }
}

/// Stream one file: frames to `<BASE>.NEW`, publish to the final name only
/// Result of one `send` streaming pass over the SD card.
struct SendResult {
    ok: bool,
    written: u32,
    crc_ok: bool,
}

/// Open `<BASE>.NEW` (creating missing directories), stream frames to it,
/// and flush. All volume handles die before the guard is released, so the
/// publish pass can re-open the volume cleanly.
async fn write_new_file(
    tx: &mut Sender<'_, UsbDevice>,
    rx: &mut Receiver<'_, UsbDevice>,
    sd: &'static SharedSd,
    pp: &PathParts<'_>,
    tmp: &str,
    len: u32,
    crc: u32,
) -> Result<SendResult, ()> {
    let mut g = sd.lock().await;
    let vm = VolumeManager::new(ArbitratedSd(&mut *g), Mc1r1TimeSource);
    // Consume the open result in this statement: `file` then borrows only
    // the guard, so `vm` releases at the statement end (drop-later NLL).
    let file = open_vol_ok(&vm)
        .and_then(|vol| {
            let mut dir = vol.open_root_dir()?;
            for d in pp.dirs.iter().take(pp.ndirs) {
                let d: &str = *d;
                if dir.open_dir(d).is_err() {
                    let _ = dir.make_dir_in_dir(d);
                }
                dir = dir.open_dir(d)?;
            }
            let _ = dir.delete_entry_in_dir(tmp);
            dir.open_file_in_dir(tmp, Mode::ReadWriteCreateOrTruncate)
        })
        .map_err(|_| ())?;
    reply(tx, "DATA 0\r\n").await;

    let mut crc_acc = Crc32::new();
    let mut written: u32 = 0;
    let mut ok = true;
    let mut stream = PktStream::new(rx);
    'stream: loop {
        crate::time::wd_pet(); // stream frames: pet per frame
        // Frame header (8 bytes, may straddle packets; #828 stream law).
        let mut hdr = [0u8; FRAME_HDR];
        if !stream.read_exact(&mut hdr).await {
            ok = false;
            break 'stream;
        }
        match proto::frame_decode(hdr, len) {
            Frame::End => break 'stream,
            Frame::Bad => {
                ok = false;
                break 'stream;
            }
            Frame::Data { offset, len: flen } => {
                if offset != written {
                    // Resync hint; drop this frame's payload.
                    let mut s = Sink::new();
                    let _ = write!(s, "DATA {written}\r\n");
                    wtx(tx, s.bytes()).await;
                    if !stream.skip(flen).await {
                        ok = false;
                        break 'stream;
                    }
                    continue;
                }
                let mut rem = flen;
                let mut chunk = [0u8; 512];
                while rem > 0 {
                    let want = rem.min(chunk.len() as u32);
                    if !stream.read_exact(&mut chunk[..want as usize]).await {
                        ok = false;
                        break 'stream;
                    }
                    crc_acc.update(&chunk[..want as usize]);
                    if file.write(&chunk[..want as usize]).is_err() {
                        ok = false;
                        break 'stream;
                    }
                    written += want;
                    rem -= want;
                }
            }
        }
    }

    let _ = file.flush();
    drop(file);
    drop(g);
    Ok(SendResult {
        ok,
        written,
        crc_ok: crc_acc.finish() == crc,
    })
}

async fn send_file(
    tx: &mut Sender<'_, UsbDevice>,
    rx: &mut Receiver<'_, UsbDevice>,
    sd: &'static SharedSd,
    path: &str,
    len: u32,
    crc: u32,
) {
    let Some(pp) = parse_path(path) else {
        reply(tx, "ERR path (/dir.../FILE.ext)\r\n").await;
        return;
    };
    if storage_mode() != StorageMode::Firmware {
        reply(tx, "ERR SD busy (msc)\r\n").await;
        return;
    }

    // "<BASE>.NEW" in a fixed buffer (no alloc). Sized for the #840 LFN
    // law (base <= 80): the old [0u8; 12] matched 8.3 (8+4) and panicked
    // slice-OOB on a 12-char base (`RPG69_C0A_up` + ".NEW" = 16 > 12),
    // observed as FAULT: PANIC on the panel during a natural-name send
    // (ledger #844).
    let (base, _) = pp.file.rsplit_once('.').unwrap_or((pp.file, ""));
    if base.len() > 80 {
        reply(tx, "ERR name too long\r\n").await;
        return;
    }
    let mut tmpb = [0u8; 84];
    let bl = base.len();
    tmpb[..bl].copy_from_slice(base.as_bytes());
    tmpb[bl..bl + 4].copy_from_slice(b".NEW");
    let tmp = core::str::from_utf8(&tmpb[..bl + 4]).unwrap();

    match write_new_file(tx, rx, sd, &pp, tmp, len, crc).await {
        Err(()) => {
            reply(tx, "ERR open .NEW\r\n").await;
            return;
        }
        Ok(r) if !r.ok || r.written != len || !r.crc_ok => {
            // Keep .NEW for forensics; it is not published.
            reply(tx, "ERR transfer\r\n").await;
            return;
        }
        Ok(_) => {}
    }
    // Publish: re-open the volume for the copy pass (the streaming `vm`
    // and its guard borrow are gone). The copy runs at SD write speed
    // (seconds for a multi-MiB image), so announce it: the host tool's
    // final read must stay patient (#829).
    reply(tx, "OK verify (publishing)\r\n").await;
    let g2 = sd.lock().await;
    let vm2 = VolumeManager::new(ArbitratedSd(&*g2), Mc1r1TimeSource);
    let publish = open_vol_ok(&vm2)
        .and_then(|vol| {
            // (all handles die when this closure returns: `Ok` carries no
            // borrow, so `vm2` releases at the statement end.)
            let mut dir = vol.open_root_dir()?;
            for d in pp.dirs.iter().take(pp.ndirs) {
                let d: &str = *d;
                dir = dir.open_dir(d)?;
            }
            let _ = dir.delete_entry_in_dir(pp.file);
            let src = dir.open_file_in_dir(tmp, Mode::ReadOnly)?;
            let dst = dir.open_file_in_dir(pp.file, Mode::ReadWriteCreate)?;
            let mut buf = [0u8; 512];
            loop {
                crate::time::wd_pet(); // SD copies can run minutes
                let n = src.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                dst.write(&buf[..n])?;
            }
            dst.flush()?;
            drop(dst);
            drop(src);
            let _ = dir.delete_entry_in_dir(tmp);
            Ok(())
        });
    drop(g2);
    match publish {
        Ok(()) => {
            let mut s = Sink::new();
            let _ = write!(s, "OK saved {path}\r\n");
            wtx(tx, s.bytes()).await;
        }
        Err(_) => reply(tx, "ERR publish\r\n").await,
    }
}

/// #852: stream + verify the C0A container on the card into the SDRAM
/// staging band (see `crate::flash`). SD guard scoped to this fn: it
/// is released before the caller's diverging jump.
async fn flash_stage(sd: &'static SharedSd, pp: &PathParts<'_>) -> Result<usize, &'static str> {
    let g = sd.lock().await;
    let vm = VolumeManager::new(ArbitratedSd(&*g), Mc1r1TimeSource);
    let vol = open_vol_ok(&vm).map_err(|_| "vol")?;
    let mut dir = vol.open_root_dir().map_err(|_| "root")?;
    for d in pp.dirs.iter().take(pp.ndirs) {
        let d: &str = *d;
        dir = dir.open_dir(d).map_err(|_| "dir")?;
    }
    let mut f = dir
        .open_file_in_dir(pp.file, Mode::ReadOnly)
        .map_err(|_| "open")?;
    crate::flash::stage_image(&mut f)
}

/// #862 hands-free Core 1 deploy: stream the C1A prefix (header + TOC +
/// `idm1` + `sdram1` payloads) into `flash::STG`, validate the "QSPI"
/// TOC, and post the C1RELOC record. Returns the payload lengths.
async fn c1_stage_reloc(
    sd: &'static SharedSd,
    pp: &PathParts<'_>,
) -> Result<(usize, usize), &'static str> {
    // Covers header+TOC, a 256 KiB `idm1.bin` (the #862 tramp page is
    // inside it), and a 64 KiB `sdram1.bin` — the real payloads are
    // far smaller; this is a ceiling, not a read-ahead requirement.
    const PREFIX: usize = 0x0005_0000;
    const QSPI_TAG: u32 = 0x4950_5351; // "QSPI" LE
    let g = sd.lock().await;
    let vm = VolumeManager::new(ArbitratedSd(&*g), Mc1r1TimeSource);
    let vol = open_vol_ok(&vm).map_err(|_| "vol")?;
    let mut dir = vol.open_root_dir().map_err(|_| "root")?;
    for d in pp.dirs.iter().take(pp.ndirs) {
        let d: &str = *d;
        dir = dir.open_dir(d).map_err(|_| "dir")?;
    }
    let f = dir
        .open_file_in_dir(pp.file, Mode::ReadOnly)
        .map_err(|_| "open")?;
    let mut total = 0usize;
    let mut chunk = [0u8; 4096];
    while total < PREFIX {
        crate::time::wd_pet(); // multi-second card leg
        let want = chunk.len().min(PREFIX - total);
        let n = f.read(&mut chunk[..want]).map_err(|_| "read")?;
        if n == 0 {
            break; // short file: TOC validation below gates it
        }
        // SAFETY: STG.. is the reserved staging band (flash.rs docs);
        // the payloads land inside PREFIX and are validated before use.
        unsafe {
            let p = (crate::flash::STG + total) as *mut u8;
            for i in 0..n {
                core::ptr::write_volatile(p.add(i), chunk[i]);
            }
        }
        total += n;
    }
    if total < 0x100 {
        return Err("short");
    }
    let rd = |o: usize| unsafe { mc1r1_shared::mmio::reg_read(crate::flash::STG + o) };
    let qspi_off = if rd(0x20) == QSPI_TAG {
        0x20
    } else if rd(0x00) == QSPI_TAG {
        0x00
    } else {
        return Err("toc magic");
    };
    if rd(qspi_off + 0x08) != 32 {
        return Err("toc entry");
    }
    let num = rd(qspi_off + 0x0C);
    if num == 0 || num > 6 {
        return Err("toc count");
    }
    // TOC entry: 16-byte NUL-padded name, file_off at +16 (relative to
    // the "QSPI" header), file_len at +20 (loader.rs law).
    const IDM_W0: u32 = 0x316D_6469; // "idm1"
    const BIN_W1: u32 = 0x6E69_622E; // ".bin"
    const SDR_W0: u32 = 0x6172_6473; // "sdra"
    const SDR_W1: u32 = 0x622E_316D; // "m1.b"
    const SDR_W2: u32 = 0x0000_6E69; // "in"
    let mut idm: Option<(usize, usize)> = None;
    let mut sd1: Option<(usize, usize)> = None;
    for i in 0..num as usize {
        let e = qspi_off + 0x10 + i * 32;
        let (w0, w1, w2) = (rd(e), rd(e + 4), rd(e + 8));
        let off = qspi_off + rd(e + 16) as usize;
        let len = rd(e + 20) as usize;
        if w0 == IDM_W0 && w1 == BIN_W1 {
            idm = Some((off, len));
        } else if w0 == SDR_W0 && w1 == SDR_W1 && w2 == SDR_W2 {
            sd1 = Some((off, len));
        }
    }
    let (idm_off, idm_len) = idm.ok_or("no idm1")?;
    let (sd_off, sd_len) = sd1.ok_or("no sdram1")?;
    if idm_len == 0 || idm_len > 0x0004_0000 || sd_len == 0 || sd_len > 0x0010_0000 {
        return Err("toc length");
    }
    if idm_off + idm_len > total || sd_off + sd_len > total {
        return Err("toc range");
    }
    // Post the reloc record; the window breathes (stamps drain), so
    // retry for ~2 s before declaring the consumer dead.
    let rec = [
        mc1r1_shared::ipc::C1RELOC_MAGIC,
        crate::flash::STG as u32,
        idm_off as u32,
        idm_len as u32,
        sd_off as u32,
        sd_len as u32,
        0,
        0,
        0,
        0,
        0,
        0,
    ];
    let q = mc1r1_shared::ipc::StockQ::window_a();
    for _ in 0..2000 {
        crate::time::wd_pet();
        if unsafe { q.post_batch(&rec).is_some() } {
            return Ok((idm_len, sd_len));
        }
        busy_wait_ms(1);
    }
    Err("window full")
}

/// Drain `n` payload bytes (frame resync path).
/// Bulk-OUT byte stream over whole packets (#828 protocol law): a
/// `send` frame's 8-byte header and its payload share one host write,
/// so they arrive coalesced in one 512-byte OUT packet; `read_packet`
/// caps at the caller's buffer and drops the tail. `PktStream` carries
/// the unread tail across reads — CDC bulk is a byte stream, packet
/// boundaries are protocol-transparent.
struct PktStream<'r, 'a> {
    rx: &'r mut Receiver<'a, UsbDevice>,
    buf: [u8; 512],
    len: usize,
    pos: usize,
}

impl<'r, 'a> PktStream<'r, 'a> {
    fn new(rx: &'r mut Receiver<'a, UsbDevice>) -> Self {
        Self { rx, buf: [0; 512], len: 0, pos: 0 }
    }

    /// True when the carry buffer has bytes; blocks on the next packet.
    async fn fill(&mut self) -> bool {
        loop {
            if self.pos < self.len {
                return true;
            }
            match self.rx.read_packet(&mut self.buf).await {
                // Zero-length packets (host short-packet framing): drain.
                Ok(n) if n > 0 => {
                    self.pos = 0;
                    self.len = n;
                    return true;
                }
                Ok(_) => continue,
                Err(_) => return false,
            }
        }
    }

    async fn read_exact(&mut self, dst: &mut [u8]) -> bool {
        let mut filled = 0usize;
        while filled < dst.len() {
            if !self.fill().await {
                return false;
            }
            let n = (dst.len() - filled).min(self.len - self.pos);
            dst[filled..filled + n].copy_from_slice(&self.buf[self.pos..self.pos + n]);
            self.pos += n;
            filled += n;
        }
        true
    }

    async fn skip(&mut self, mut n: u32) -> bool {
        while n > 0 {
            if !self.fill().await {
                return false;
            }
            let d = (n as usize).min(self.len - self.pos);
            self.pos += d;
            n -= d as u32;
        }
        true
    }
}

// Packet-spanning frame streaming lives in `PktStream` (#828).

/// Re-enter the mask Boot ROM (#851): mask interrupts, load the ROM's
/// own initial MSP (`boot_rom_analysis.md` §2 vector[0] = `0x0106_0000`,
/// ITCM scratch ABOVE our ITCM0 code band), branch to its Reset_Handler
/// (`vector[1] = 0x0120_00D1`). The ROM then runs the production Mode-4
/// chain: 'BMC ' header check, PLL (same config, idempotent), App0 slot
/// (= mc-101-boot) DMA'd into ITCM0, ITCM remap to 0, core soft reset
/// -> loader -> fresh SD image load. Diverging: our SDRAM image dies
/// when the ROM overwrites ITCM0; only the power button returns here
/// (or the loader boots whatever the card holds).
fn bootrom_jump() -> ! {
    unsafe {
        core::arch::asm!(
            "cpsid i",
            "dsb",
            "isb",
            "msr msp, {sp}",
            "isb",
            "bx {entry}",
            sp = in(reg) 0x0106_0000u32,
            entry = in(reg) 0x0120_00D1u32,
            options(nostack, noreturn),
        );
    }
    #[allow(unreachable_code)]
    {
        loop {
            core::hint::spin_loop();
        }
    }
}

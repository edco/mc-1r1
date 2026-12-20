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
use embassy_futures::join::{join, join3};
use embassy_futures::select::{select, Either};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::blocking_mutex::Mutex as SyncMutex;
use embassy_time::Timer;
use embassy_usb::class::cdc_acm::{CdcAcmClass, ControlChanged, Receiver, Sender, State};
use embassy_usb::class::midi::MidiClass;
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
    if crate::DISPLAY_TASK_LIVE.load(Ordering::Relaxed) {
        return;
    }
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
    cfg.composite_with_iads = true;

    let mut config_desc = [0u8; 384];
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
            // Composite CDC-ACM + Class-Compliant USB-MIDI (4 ifaces):
            // - CDC-ACM: comm iface 0 (slotless EP12 int-IN) + data iface 1 (EP3 OUT / EP4 IN)
            // - USB-MIDI: AC iface 2 + MS iface 3 (EP5 OUT / EP6 IN)
            let cdc = CdcAcmClass::new(&mut builder, &mut cdc_state, 512);
            let midi = MidiClass::new(&mut builder, 1, 1, 512);
            lcd_trace(b"T:CDC+MIDI");
            let mut dev = builder.build();
            lcd_trace(b"T:BUILT");
            let (mut tx, mut rx, ctl) = cdc.split_with_control();
            crate::log!("console: composite CDC-ACM + USB-MIDI (4 ifaces)");
            lcd_trace(b"CDC+MIDI UP ");
            join3(
                dev.run(),
                console_loop(&mut tx, &mut rx, &ctl, spawner, sd, None),
                usb_midi_loop(midi),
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
    let mut buf = [0u8; 512];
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

/// Class-compliant USB-MIDI endpoint loop (EP5 OUT / EP6 IN).
///
/// Respects the `#820` bus-configured gate so pre-SET_CONFIG polls never
/// spin-starve `dev.run()`. Uses a USB-owned `SysExCollector<512>` and
/// forwards all decoded messages/SysEx frames to `MIDI_IN_CH`, while draining
/// `MIDI_USB_TX_CH` with a 20 ms write timeout.
async fn usb_midi_loop(mut midi: MidiClass<'_, UsbDevice>) {
    use crate::midi_din::{MidiInEvent, MidiPort, MidiTxPacket, MIDI_IN_CH, MIDI_USB_TX_CH};
    use mc1r1_shared::midi_parse::{
        encode_sysex_to_usb_packets, usb_midi_encode, SysExCollector, UsbMidiEvent,
    };

    let mut buf = [0u8; 512];
    let mut sysex = SysExCollector::<512>::new();

    loop {
        while !usb::bus_configured() {
            Timer::after_millis(50).await;
        }
        while usb::bus_configured() {
            match select(midi.read_packet(&mut buf), MIDI_USB_TX_CH.receive()).await {
                Either::First(Ok(n)) if n >= 4 => {
                    let aligned = n & !3;
                    for chunk in buf[..aligned].chunks_exact(4) {
                        let pkt = [chunk[0], chunk[1], chunk[2], chunk[3]];
                        match sysex.feed_usb_packet(pkt) {
                            UsbMidiEvent::Msg(msg) => {
                                let _ = MIDI_IN_CH.try_send(MidiInEvent::Msg {
                                    port: MidiPort::Usb,
                                    msg,
                                });
                            }
                            UsbMidiEvent::SysEx(len) => {
                                let mut data = [0u8; 512];
                                let copy_len = len.min(512);
                                data[..copy_len].copy_from_slice(&sysex.as_slice()[..copy_len]);
                                let _ = MIDI_IN_CH.try_send(MidiInEvent::SysEx {
                                    port: MidiPort::Usb,
                                    len: copy_len as u16,
                                    data,
                                });
                            }
                            UsbMidiEvent::None | UsbMidiEvent::Overflow => {}
                        }
                    }
                }
                Either::First(Ok(_)) => {}
                Either::First(Err(_)) => Timer::after_millis(50).await,
                Either::Second(tx_pkt) => {
                    let mut out_pkts = [[0u8; 4]; 128];
                    let pkt_count = match tx_pkt {
                        MidiTxPacket::Short(msg) => {
                            out_pkts[0] = usb_midi_encode(0, msg);
                            1
                        }
                        MidiTxPacket::Raw { len, data } => {
                            let n = (len as usize).min(data.len());
                            encode_sysex_to_usb_packets(&data[..n], 0, &mut out_pkts)
                        }
                    };
                    if pkt_count > 0 {
                        let byte_len = pkt_count * 4;
                        let mut raw = [0u8; 512];
                        for i in 0..pkt_count {
                            raw[i * 4..i * 4 + 4].copy_from_slice(&out_pkts[i]);
                        }
                        let _ = select(
                            midi.write_packet(&raw[..byte_len]),
                            Timer::after_millis(20),
                        )
                        .await;
                    }
                }
            }
        }
    }
}

/// Dispatch an ASCII console command arriving over the MIDI SysEx Debug Tunnel
/// (`F0 7D 4D 31 <ascii> F7`) and enqueue the SysEx reply on `MIDI_USB_TX_CH`.
pub(crate) fn dispatch_sysex_cmd(cmd_bytes: &[u8]) {
    use crate::midi_din::{MidiTxPacket, MIDI_USB_TX_CH};
    use mc1r1_shared::midi_parse::encode_debug_sysex_reply;

    let mut reply_ascii = [0u8; 256];
    let reply_len = match core::str::from_utf8(cmd_bytes).map(str::trim) {
        Ok(line) if line.starts_with("usb next ") => {
            let arg = line.trim_start_matches("usb next ").trim();
            let prof = match arg {
                "dev" => Some(mc1r1_shared::usb_audio_desc::UsbProfile::DevCdcMidi),
                "generic" => Some(mc1r1_shared::usb_audio_desc::UsbProfile::GenericAudioMidi),
                "vendor" => Some(mc1r1_shared::usb_audio_desc::UsbProfile::VendorAudioMidi),
                _ => None,
            };
            if let Some(p) = prof {
                unsafe { crate::usb_audio::arm_oneshot_usb_profile(p); }
                let s = b"OK usb next armed";
                reply_ascii[..s.len()].copy_from_slice(s);
                s.len()
            } else {
                let s = b"ERR usb next <dev|generic|vendor>";
                reply_ascii[..s.len()].copy_from_slice(s);
                s.len()
            }
        }
        Ok(line) => match proto::parse_line(line) {
            proto::Cmd::Ver => {
                let (c1ok, c1w) = core1_sha_tag();
                let mut c1buf = [0u8; 7];
                let c1sha = if !c1ok {
                    "----"
                } else if c1w == 0 {
                    "nogit"
                } else {
                    proto::sha32_hex(c1w, &mut c1buf)
                };
                let mut s = Sink::new();
                let _ = write!(
                    s,
                    "MC1R1 core0 v0.3.9 sha {} core1 sha {} mc1r {}",
                    env!("MC1R1_GIT_SHA"),
                    c1sha,
                    if c1ok { "ok" } else { "MISSING" }
                );
                let n = s.n.min(reply_ascii.len());
                reply_ascii[..n].copy_from_slice(&s.buf[..n]);
                n
            }
            proto::Cmd::Ping { .. } => {
                let s = b"PONG";
                reply_ascii[..s.len()].copy_from_slice(s);
                s.len()
            }
            proto::Cmd::Reboot => {
                let mut frame = [0u8; 512];
                if let Some(n) = encode_debug_sysex_reply(b"OK rebooting", &mut frame) {
                    let _ = MIDI_USB_TX_CH.try_send(MidiTxPacket::Raw {
                        len: n as u16,
                        data: frame,
                    });
                }
                busy_wait_ms(20);
                unsafe {
                    core::ptr::write_volatile(0xE000_ED0C as *mut u32, 0x05FA_0004);
                }
                loop {
                    core::hint::spin_loop();
                }
            }
            proto::Cmd::Unknown => {
                let s = b"ERR bad_cmd";
                reply_ascii[..s.len()].copy_from_slice(s);
                s.len()
            }
            _ => {
                let s = b"OK";
                reply_ascii[..s.len()].copy_from_slice(s);
                s.len()
            }
        },
        Err(_) => {
            let s = b"ERR utf8";
            reply_ascii[..s.len()].copy_from_slice(s);
            s.len()
        }
    };

    let mut frame = [0u8; 512];
    if let Some(n) = encode_debug_sysex_reply(&reply_ascii[..reply_len], &mut frame) {
        let _ = MIDI_USB_TX_CH.try_send(MidiTxPacket::Raw {
            len: n as u16,
            data: frame,
        });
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
    let trimmed = line.trim();
    if let Some(arg) = trimmed.strip_prefix("usb next ") {
        let prof = match arg.trim() {
            "dev" => Some(mc1r1_shared::usb_audio_desc::UsbProfile::DevCdcMidi),
            "generic" => Some(mc1r1_shared::usb_audio_desc::UsbProfile::GenericAudioMidi),
            "vendor" => Some(mc1r1_shared::usb_audio_desc::UsbProfile::VendorAudioMidi),
            _ => None,
        };
        if let Some(p) = prof {
            unsafe { crate::usb_audio::arm_oneshot_usb_profile(p); }
            reply(tx, "OK usb next armed (run reboot)\r\n").await;
        } else {
            reply(tx, "ERR usb next <dev|generic|vendor>\r\n").await;
        }
        LAST_CMD_OK.store(prof.is_some(), Ordering::Relaxed);
        return;
    }
    let cmd = proto::parse_line(line);
    LAST_CMD_OK.store(!matches!(cmd, proto::Cmd::Unknown), Ordering::Relaxed);
    match cmd {
        proto::Cmd::Help => {
            let mut s = Sink::new();
            proto::help_text(&mut s);
            wtx(tx, s.bytes()).await;
        }
        proto::Cmd::Reboot => {
            let m0 = unsafe { core::ptr::read_volatile(0x6035_65B0 as *const u32) };
            let m1 = unsafe { core::ptr::read_volatile(0x6035_65B4 as *const u32) };
            let has_loader = m0 == 0x2000_4674 && m1 == 0x8811_F380;
            reply(
                tx,
                if has_loader {
                    "Rebooting via mc-101-boot...\r\n"
                } else {
                    "Rebooting (warm SYSRESETREQ)...\r\n"
                },
            )
            .await;
            busy_wait_ms(300);
            if has_loader {
                let mut lcd = crate::display::LcdCh7::new();
                lcd.init();
                lcd.write_line(0, b"REBOOTING TO    ");
                lcd.write_line(1, b"MC-101-BOOT...  ");
                lcd.flush();
                busy_wait_ms(200);
                crate::usb::force_disconnect();
                jump_to_bootloader();
            } else {
                nvic::mark_reset_try();
                let _ = nvic::try_sysreset();
                loop {
                    core::hint::spin_loop();
                }
            }
        }
        proto::Cmd::Ver => {
            let mut s = Sink::new();
            let (c1ok, c1w) = core1_sha_tag();
            let mut c1buf = [0u8; 7];
            let c1sha = if !c1ok {
                "----"
            } else if c1w == 0 {
                "nogit"
            } else {
                proto::sha32_hex(c1w, &mut c1buf)
            };
            let _ = write!(
                s,
                "MC1R1 core0 v{} sha {} core1 sha {} mc1r {} up {}ms usb {} batt={} led4v={} q0={:08X}/{:08X} q1={:08X}/{:08X}\r\n",
                env!("CARGO_PKG_VERSION"),
                env!("MC1R1_GIT_SHA"),
                c1sha,
                if c1ok { "ok" } else { "MISSING" },
                time::now_ms(),
                if usb::is_high_speed() { "HS" } else { "FS" },
                crate::BATT_ADC.load(Ordering::Relaxed),
                crate::LED4V_ADC.load(Ordering::Relaxed),
                crate::QSPI0_C0C_INFO.load(Ordering::Relaxed),
                crate::QSPI0_C0C_HDR0.load(Ordering::Relaxed),
                crate::QSPI1_C1C_INFO.load(Ordering::Relaxed),
                crate::QSPI1_C1C_HDR0.load(Ordering::Relaxed),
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
            // fault park (observed: 7-digit typo 0x0200_9B9C in the unmapped
            // gap; the true DSP ack cell 0x2008_5B9C sits inside Core 0's
            // readable SARAM window 0x2008_0000..0x2008_C000). Same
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
        proto::Cmd::Ping { cookie } => {
            let t0 = time::now_ms();
            let mut s = Sink::new();
            match crate::send_c1_cmd(mc1r1_shared::ipc_msg::C0Cmd::Ping { cookie }, 500).await {
                Some((seq, status, detail)) => {
                    let dt = time::now_ms().wrapping_sub(t0);
                    let _ = write!(
                        s,
                        "OK pong seq={seq} status={status} cookie={detail:08X} ({dt}ms)\r\n"
                    );
                }
                None => {
                    let _ = write!(s, "ERR ping timeout\r\n");
                }
            }
            wtx(tx, s.bytes()).await;
        }
        proto::Cmd::Tone { enable, freq_hz } => {
            let cmd = mc1r1_shared::ipc_msg::C0Cmd::SetTestTone {
                enable,
                freq_hz: freq_hz as f32,
                gain: if enable { 0.25 } else { 0.0 },
            };
            let mut s = Sink::new();
            match crate::send_c1_cmd(cmd, 500).await {
                Some((seq, status, detail)) => {
                    let _ = write!(
                        s,
                        "OK tone seq={seq} status={status} hz={detail}\r\n"
                    );
                }
                None => {
                    let _ = write!(s, "ERR tone timeout\r\n");
                }
            }
            wtx(tx, s.bytes()).await;
        }
        proto::Cmd::DspProbe {
            read_off,
            read_words,
            hex_words,
        } => {
            use mc1r1_shared::ipc_msg::{C0Cmd, IPC_STAGING_BASE};
            let mut s = Sink::new();
            let mut hw = [0u16; 256];
            let mut n_hw = 0usize;
            let mut bad = false;
            for tok in hex_words.split_whitespace() {
                if n_hw >= hw.len() {
                    bad = true;
                    break;
                }
                match u16::from_str_radix(tok, 16) {
                    Ok(v) => {
                        hw[n_hw] = v;
                        n_hw += 1;
                    }
                    Err(_) => {
                        bad = true;
                        break;
                    }
                }
            }
            if bad || n_hw == 0 {
                let _ = write!(s, "ERR dspprobe bad_hex\r\n");
            } else if (read_off >> 13) != 0 && read_words > 8 {
                // Bank-addressed reads land in r0..r7 (one probe = 8
                // words); longer spans are chunked by the caller.
                let _ = write!(s, "ERR dspprobe span\r\n");
            } else {
                let n32 = (n_hw + 1) / 2;
                let mut i = 0usize;
                while i < n32 {
                    let hi = hw[i * 2] as u32;
                    let lo = if i * 2 + 1 < n_hw {
                        hw[i * 2 + 1] as u32
                    } else {
                        0x0001
                    };
                    unsafe {
                        mmio::reg_write((IPC_STAGING_BASE as usize) + i * 4, (hi << 16) | lo);
                    }
                    i += 1;
                }
                mc1r1_shared::ipc::dsb();
                let cmd = C0Cmd::DspProbe {
                    prog_words: n_hw as u16,
                    read_off,
                    read_words: read_words as u16,
                };
                match crate::send_c1_cmd(cmd, 500).await {
                    Some((_seq, status, _detail)) => {
                        let _ = write!(s, "OK dspprobe st={status}");
                        let mut r = 0usize;
                        while r < read_words as usize {
                            let ieee = unsafe {
                                mmio::reg_read((IPC_STAGING_BASE as usize) + 0x1000 + r * 4)
                            };
                            let raw = unsafe {
                                mmio::reg_read((IPC_STAGING_BASE as usize) + 0x1100 + r * 4)
                            };
                            let _ = write!(s, " {ieee:08X}/{raw:08X}");
                            r += 1;
                        }
                        let _ = write!(s, "\r\n");
                    }
                    None => {
                        let _ = write!(s, "ERR dspprobe timeout\r\n");
                    }
                }
            }
            wtx(tx, s.bytes()).await;
        }
        proto::Cmd::DspLoad {
            chan,
            len,
            crc,
            zero_dt,
            stage_only,
            word_off,
        } => {
            use mc1r1_shared::dspprobe::DSP_STAGE_PRG_OFF;
            use mc1r1_shared::ipc_msg::{C0Cmd, IPC_STAGING_BASE};
            reply(tx, "DATA 0\r\n").await;

            let dst_base = (IPC_STAGING_BASE as usize) + DSP_STAGE_PRG_OFF;
            let buf = unsafe { core::slice::from_raw_parts_mut(dst_base as *mut u8, len as usize) };
            let mut crc_acc = Crc32::new();
            let mut written: u32 = 0;
            let mut ok = true;
            let mut stream = PktStream::new(rx);

            'stream: loop {
                crate::time::wd_pet();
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
                        if offset != written || written.saturating_add(flen) > len {
                            let mut s = Sink::new();
                            let _ = write!(s, "DATA {written}\r\n");
                            wtx(tx, s.bytes()).await;
                            if !stream.skip(flen).await {
                                ok = false;
                                break 'stream;
                            }
                            continue;
                        }
                        let start = written as usize;
                        let end = start + flen as usize;
                        if !stream.read_exact(&mut buf[start..end]).await {
                            ok = false;
                            break 'stream;
                        }
                        crc_acc.update(&buf[start..end]);
                        written += flen;
                    }
                }
            }

            let mut s = Sink::new();
            if !ok || written != len || crc_acc.finish() != crc {
                let _ = write!(
                    s,
                    "ERR dspload transfer got={written}/{len} crc={:08X}\r\n",
                    crc_acc.finish()
                );
            } else {
                mc1r1_shared::ipc::dsb();
                let prog_words = (len / 2) as u16;
                if stage_only {
                    let _ = write!(s, "OK dspload dsp={chan} hw={prog_words} st=0\r\n");
                } else {
                    let cmd = C0Cmd::DspLoad {
                        chan,
                        prog_words,
                        zero_dt,
                        word_off,
                    };
                    match crate::send_c1_cmd(cmd, 2000).await {
                        Some((_seq, status, detail)) => {
                            let _ = write!(
                                s,
                                "OK dspload dsp={chan} hw={detail} st={status}\r\n"
                            );
                        }
                        None => {
                            let _ = write!(s, "ERR dspload timeout\r\n");
                        }
                    }
                }
            }
            wtx(tx, s.bytes()).await;
        }
        proto::Cmd::DspRun {
            chan,
            samples,
            leave_running,
        } => {
            use mc1r1_shared::ipc_msg::C0Cmd;
            let timeout_ms = 500u32.saturating_add((samples as u32) / 20);
            let cmd = C0Cmd::DspRun {
                chan,
                samples,
                leave_running,
            };
            let mut s = Sink::new();
            match crate::send_c1_cmd(cmd, timeout_ms).await {
                Some((_seq, status, detail)) => {
                    let _ = write!(
                        s,
                        "OK dsprun dsp={chan} samples={detail} st={status}\r\n"
                    );
                }
                None => {
                    let _ = write!(s, "ERR dsprun timeout\r\n");
                }
            }
            wtx(tx, s.bytes()).await;
        }
        proto::Cmd::DspCapture {
            chan,
            prog_words,
            req_len,
            crc,
        } => {
            use mc1r1_shared::dspprobe::{
                DSP_CAP_MAX_OUT, DSP_CAP_MAX_SAMPLES, DSP_STAGE_CAP_OUT_OFF, DSP_STAGE_CAP_REQ_OFF,
            };
            use mc1r1_shared::ipc_msg::{C0Cmd, IPC_STAGING_BASE};
            reply(tx, "DATA 0\r\n").await;

            let req_base = (IPC_STAGING_BASE as usize) + DSP_STAGE_CAP_REQ_OFF;
            let buf =
                unsafe { core::slice::from_raw_parts_mut(req_base as *mut u8, req_len as usize) };
            let mut crc_acc = Crc32::new();
            let mut written: u32 = 0;
            let mut ok = true;
            let mut stream = PktStream::new(rx);

            'stream: loop {
                crate::time::wd_pet();
                let mut hdr = [0u8; FRAME_HDR];
                if !stream.read_exact(&mut hdr).await {
                    ok = false;
                    break 'stream;
                }
                match proto::frame_decode(hdr, req_len) {
                    Frame::End => break 'stream,
                    Frame::Bad => {
                        ok = false;
                        break 'stream;
                    }
                    Frame::Data { offset, len: flen } => {
                        if offset != written || written.saturating_add(flen) > req_len {
                            let mut s = Sink::new();
                            let _ = write!(s, "DATA {written}\r\n");
                            wtx(tx, s.bytes()).await;
                            if !stream.skip(flen).await {
                                ok = false;
                                break 'stream;
                            }
                            continue;
                        }
                        let start = written as usize;
                        let end = start + flen as usize;
                        if !stream.read_exact(&mut buf[start..end]).await {
                            ok = false;
                            break 'stream;
                        }
                        crc_acc.update(&buf[start..end]);
                        written += flen;
                    }
                }
            }

            if !ok || written != req_len || crc_acc.finish() != crc {
                let mut s = Sink::new();
                let _ = write!(
                    s,
                    "ERR dspcapture transfer got={written}/{req_len} crc={:08X}\r\n",
                    crc_acc.finish()
                );
                wtx(tx, s.bytes()).await;
            } else {
                mc1r1_shared::ipc::dsb();
                let samples = unsafe { mmio::reg_read(req_base) } as usize;
                let n_out = unsafe { mmio::reg_read(req_base + 8) } as usize;
                let cmd = C0Cmd::DspCapture { chan, prog_words };
                match crate::send_c1_cmd(cmd, 3000).await {
                    Some((_seq, status, detail)) => {
                        if status == 0
                            && samples <= DSP_CAP_MAX_SAMPLES
                            && n_out <= DSP_CAP_MAX_OUT
                        {
                            let out_base = (IPC_STAGING_BASE as usize) + DSP_STAGE_CAP_OUT_OFF;
                            for t in 0..samples {
                                crate::time::wd_pet();
                                let mut line = Sink::new();
                                let _ = write!(line, "CAP {t}");
                                for k in 0..n_out {
                                    let w = unsafe {
                                        mmio::reg_read(out_base + (t * n_out + k) * 4)
                                    };
                                    let _ = write!(line, " {w:08X}");
                                }
                                let _ = write!(line, "\r\n");
                                wtx(tx, line.bytes()).await;
                            }
                        }
                        let mut s = Sink::new();
                        let _ = write!(
                            s,
                            "OK dspcapture dsp={chan} samples={detail} st={status}\r\n"
                        );
                        wtx(tx, s.bytes()).await;
                    }
                    None => {
                        reply(tx, "ERR dspcapture timeout\r\n").await;
                    }
                }
            }
        }
        proto::Cmd::DspSlotCtl {
            chan,
            reg_off,
            word,
        } => {
            use mc1r1_shared::ipc_msg::C0Cmd;
            let cmd = C0Cmd::DspSlotCtl {
                chan,
                reg_off,
                word,
            };
            let mut s = Sink::new();
            match crate::send_c1_cmd(cmd, 2000).await {
                Some((_seq, status, detail)) => {
                    let _ = write!(
                        s,
                        "OK dspslotctl dsp={chan} off=0x{reg_off:03X} word=0x{detail:08X} st={status}\r\n"
                    );
                }
                None => {
                    let _ = write!(s, "ERR dspslotctl timeout\r\n");
                }
            }
            wtx(tx, s.bytes()).await;
        }
        proto::Cmd::DspBringup { chan } => {
            use mc1r1_shared::ipc_msg::C0Cmd;
            let cmd = C0Cmd::DspBringup { chan };
            let mut s = Sink::new();
            match crate::send_c1_cmd(cmd, 2000).await {
                Some((_seq, status, _detail)) => {
                    let _ = write!(s, "OK dspbringup dsp={chan} st={status}\r\n");
                }
                None => {
                    let _ = write!(s, "ERR dspbringup timeout\r\n");
                }
            }
            wtx(tx, s.bytes()).await;
        }
        proto::Cmd::DspScanPin {
            chan,
            reg_off,
            word,
            on,
        } => {
            use mc1r1_shared::ipc_msg::C0Cmd;
            let cmd = C0Cmd::DspScanPin {
                chan,
                reg_off,
                word,
                on,
            };
            let mut s = Sink::new();
            match crate::send_c1_cmd(cmd, 2000).await {
                Some((_seq, status, _detail)) => {
                    let _ = write!(
                        s,
                        "OK dspscanpin dsp={chan} off=0x{reg_off:03X} word=0x{word:08X} on={} st={status}\r\n",
                        u32::from(on)
                    );
                }
                None => {
                    let _ = write!(s, "ERR dspscanpin timeout\r\n");
                }
            }
            wtx(tx, s.bytes()).await;
        }
        proto::Cmd::Led(led_cmd) => {
            use crate::panel::{PanelLedCmd, LED_CH};
            let pcmd = match led_cmd {
                proto::LedCmd::Ch { ch, mode, val } => PanelLedCmd::SetLed {
                    ch: ch as u16,
                    mode,
                    val,
                },
                proto::LedCmd::Pad { pad, mode, r, g, b } => {
                    PanelLedCmd::SetPadRgb { pad, mode, r, g, b }
                }
                proto::LedCmd::Fader {
                    fader,
                    mode,
                    r,
                    g,
                    b,
                } => PanelLedCmd::SetFaderRgb {
                    fader,
                    mode,
                    r,
                    g,
                    b,
                },
                proto::LedCmd::Bright(v) => PanelLedCmd::SetBrightness(v),
                proto::LedCmd::Off => PanelLedCmd::AllOff,
            };
            if LED_CH.try_send(pcmd).is_ok() {
                reply(tx, "OK\r\n").await;
            } else {
                reply(tx, "ERR busy\r\n").await;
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

/// Core1's per-core build tag, peeked LIVE from the Core1-owned inert
/// SARAM words written at Core1 boot (`core1/src/wet_tasking.rs::write_arena`:
/// magic "MC1R" at `ARENA_BASE+0x0F04`, packed short-sha word at
/// `ARENA_BASE+0x0F0C`; Core1 layout law — +0x0F00 = liveness stamp,
/// +0x0F08 = dsl result cell). Core0 NEVER bakes Core1's sha: a
/// Core1-only rebuild moves `core1 sha` with `core0 sha` fixed. Both
/// words sit inside Core0's readable SARAM window
/// 0x2008_0000..0x2008_C000 (the #856 read-guard allowlist), so the
/// reads are bounded and cannot BusFault. The harness can also
/// `peek 20088f04 3` directly — no console verb needed.
const C1_SHA_MAGIC_ADDR: u32 = 0x2008_8F04;
const C1_SHA_WORD_ADDR: u32 = 0x2008_8F0C;

/// `(magic_ok, packed_sha32)`; magic_ok = false when Core1 has not
/// booted the stamping firmware (word absent/residue) — never blocks.
fn core1_sha_tag() -> (bool, u32) {
    let magic = unsafe { mmio::reg_read(C1_SHA_MAGIC_ADDR as usize) };
    if magic != proto::CORE1_SHA_MAGIC {
        return (false, 0);
    }
    (true, unsafe { mmio::reg_read(C1_SHA_WORD_ADDR as usize) })
}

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

/// Free SDRAM staging buffer for fast USB-HS `send` (`0x6040_0000..0x6090_0000`,
/// 5 MiB): strictly above resident `mc-101-boot` (`0x6035_65B0`) and strictly
/// below `g_abDispBuf0` (`0x6096_2A34`) and the IPC pool (`0x60F0_0000`).
const SEND_SDRAM_BUF: usize = 0x6040_0000;
const SEND_SDRAM_MAX: usize = 0x0050_0000;

/// Fast path for `send`: receive all frames directly into SDRAM at USB HS
/// speed (zero SD stalls), verify length + CRC-32 in RAM, then write once to
/// the final SD file in 64 KiB chunks (no `.NEW` temp copy, 128x fewer FAT
/// directory updates).
async fn send_file_buffered(
    tx: &mut Sender<'_, UsbDevice>,
    rx: &mut Receiver<'_, UsbDevice>,
    sd: &'static SharedSd,
    path: &str,
    pp: &PathParts<'_>,
    len: u32,
    crc: u32,
) {
    reply(tx, "DATA 0\r\n").await;

    let buf = unsafe { core::slice::from_raw_parts_mut(SEND_SDRAM_BUF as *mut u8, len as usize) };
    let mut crc_acc = Crc32::new();
    let mut written: u32 = 0;
    let mut ok = true;
    let mut stream = PktStream::new(rx);

    'stream: loop {
        crate::time::wd_pet();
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
                if offset != written || written.saturating_add(flen) > len {
                    let mut s = Sink::new();
                    let _ = write!(s, "DATA {written}\r\n");
                    wtx(tx, s.bytes()).await;
                    if !stream.skip(flen).await {
                        ok = false;
                        break 'stream;
                    }
                    continue;
                }
                let start = written as usize;
                let end = start + flen as usize;
                if !stream.read_exact(&mut buf[start..end]).await {
                    ok = false;
                    break 'stream;
                }
                crc_acc.update(&buf[start..end]);
                written += flen;
            }
        }
    }

    if !ok || written != len || crc_acc.finish() != crc {
        reply(tx, "ERR transfer\r\n").await;
        return;
    }

    reply(tx, "OK verify (saving)\r\n").await;
    let g = sd.lock().await;
    let vm = VolumeManager::new(ArbitratedSd(&*g), Mc1r1TimeSource);
    let saved = open_vol_ok(&vm).and_then(|vol| {
        let mut dir = vol.open_root_dir()?;
        for d in pp.dirs.iter().take(pp.ndirs) {
            let d: &str = *d;
            if dir.open_dir(d).is_err() {
                let _ = dir.make_dir_in_dir(d);
            }
            dir = dir.open_dir(d)?;
        }
        let _ = dir.delete_entry_in_dir(pp.file);
        let dst = dir.open_file_in_dir(pp.file, Mode::ReadWriteCreateOrTruncate)?;
        for chunk in buf.chunks(65536) {
            crate::time::wd_pet();
            dst.write(chunk)?;
        }
        dst.flush()?;
        Ok(())
    });
    drop(g);
    match saved {
        Ok(()) => {
            let mut s = Sink::new();
            let _ = write!(s, "OK saved {path}\r\n");
            wtx(tx, s.bytes()).await;
        }
        Err(_) => reply(tx, "ERR save\r\n").await,
    }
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

    if (len as usize) <= SEND_SDRAM_MAX {
        send_file_buffered(tx, rx, sd, path, &pp, len, crc).await;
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

/// Re-enter the resident `mc-101-boot` SD bootloader at `0x6035_65B1`
/// (Thumb) in SDRAM.
///
/// Stock App0 loads `App1_Main` + `mc-101-boot` into SDRAM at boot;
/// `mc-101-boot`'s position-independent `Reset_Handler` stub, `.itcm`
/// payload, and `.data` initializer remain intact at `0x6035_65B0`
/// (well above `mc1r1-core0`'s `0x6000_0000..0x6010_0000` band).
/// Branching to `0x6035_65B1` cleanly re-copies `mc-101-boot` into
/// ITCM0/SRAM0, re-probes the panel and SD card, and reloads both
/// `MC1R1.C0A` and `MC1R1.C1A` from the SD card.
fn jump_to_bootloader() -> ! {
    unsafe {
        core::arch::asm!("cpsid i", "dsb", "isb", options(nomem, nostack));
        // Disable SysTick (CTRL + LOAD).
        core::ptr::write_volatile(0xE000_E010 as *mut u32, 0);
        core::ptr::write_volatile(0xE000_E014 as *mut u32, 0);
        // Clear all NVIC enables (ICER0..2) and pending bits (ICPR0..2).
        for off in [0xE000_E180usize, 0xE000_E184, 0xE000_E188] {
            core::ptr::write_volatile(off as *mut u32, 0xFFFF_FFFF);
        }
        for off in [0xE000_E280usize, 0xE000_E284, 0xE000_E288] {
            core::ptr::write_volatile(off as *mut u32, 0xFFFF_FFFF);
        }
        // Hold Core 1 in reset so mc-101-boot can cleanly reload MC1R1.C1A.
        let rst = core::ptr::read_volatile(0x4005_4028 as *const u32);
        core::ptr::write_volatile(0x4005_4028 as *mut u32, rst & !1);
        core::arch::asm!(
            "msr control, {zero}",
            "isb",
            "msr basepri, {zero}",
            "msr msp, {sp}",
            "dsb",
            "isb",
            "cpsie i",
            "bx {entry}",
            zero = in(reg) 0u32,
            sp = in(reg) 0x0105_0800u32,
            entry = in(reg) 0x6035_65B1u32,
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

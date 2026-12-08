//! 5-Pin DIN MIDI Serial Driver (SCI Channel 6, `0x4002_2800`, 31,250 baud 8N1).
//!
//! Hardware contract verified from `App1_Main` (`0x6001_B030` + `0x6002_666C`
//! `IrqChan6CbRegSvc` + `0x600A_9ED4`), stock MMIO dump `tools/router_state_1795000566.json`,
//! and live MC-101 silicon probing:
//! - Pinmux (`0x6001_B030` + `0x600A_9ED4`):
//!   - `0x4002_66B8 = 0x0000` (MIDI IN RX pin)
//!   - `0x4002_6A48 = 0x0001` (Channel 6 RX mux select)
//!   - `0x4002_66BC = 0x0803` (MIDI OUT TX pin)
//!   - `0x4002_66B4 = 0x0800`, `0x424C_4924 = 0` (`0x4002_6248` bit 9)
//! - Channel 6 SCI registers (`0x4002_2800`):
//!   - `+0x0C = 0x0B3F` -> `90 MHz / (0x0B3F + 1) = 90_000_000 / 2880 = 31,250 baud`
//!   - `+0x00 = 0xB301` (reads `0xFFFF_3301` when active), `+0x14 = 0x0803`, `+0x18 = 0x2000`.
//! - Note: MC-101 DIN MIDI lives on Core 0 SCI Channel 6 (`0x4002_2800`), NOT
//!   Channel 10 (`0x4005_6000`, which is unused on MC-101 and whose pinmux `0x4002_6458`/`645C`
//!   conflicts with the MC-101 analog/SD power rail GPIOs!).

#![allow(dead_code)]

use mc1r1_shared::ipc::dsb;

/// SCI Channel 6 register base (`0x4002_1000 + 6 * 0x400`).
pub const MIDI_DIN_CH6_BASE: usize = 0x4002_2800;

const MIDI_RX_PINMUX: usize = 0x4002_66B8;
const MIDI_RX_MUX: usize = 0x4002_6A48;
const MIDI_TX_PINMUX: usize = 0x4002_66BC;
const MIDI_AUX_PINMUX: usize = 0x4002_66B4;
const MIDI_AUX_BB: usize = 0x424C_4924;

#[inline(always)]
unsafe fn wr32(addr: usize, val: u32) {
    core::ptr::write_volatile(addr as *mut u32, val);
}

#[inline(always)]
unsafe fn rd32(addr: usize) -> u32 {
    core::ptr::read_volatile(addr as *const u32)
}

/// Owned handle to the MC-101 5-pin DIN MIDI UART on SCI Channel 6 (`0x4002_2800`).
pub struct MidiDinCh6 {
    rx_bytes: u32,
    tx_bytes: u32,
}

impl MidiDinCh6 {
    pub(crate) const fn new() -> Self {
        Self {
            rx_bytes: 0,
            tx_bytes: 0,
        }
    }

    /// Configure Channel 6 pinmux and 31,250 baud 8N1 UART matching stock `App1_Main`.
    pub fn init(&mut self) {
        // SAFETY: Exclusive ownership of Channel 6 & MIDI pinmux guaranteed by Peripherals::take().
        unsafe {
            // Pinmux (`App1_Main 0x6001_B030` + `0x600A_9ED4`)
            wr32(MIDI_RX_PINMUX, 0x0000);
            wr32(MIDI_RX_MUX, 0x0001);
            wr32(MIDI_TX_PINMUX, 0x0803);
            wr32(MIDI_AUX_BB, 0);
            wr32(MIDI_AUX_PINMUX, 0x0800);
            dsb();

            // Channel 6 hardware config (`App1_Main 0x6002_666C` -> `0x6001_E3F0`):
            // 31,250 baud (`0x0B3F`), 8N1, TX/RX FIFOs enabled.
            wr32(MIDI_DIN_CH6_BASE + 0x00, 0xFFFF_8000); // reset
            wr32(MIDI_DIN_CH6_BASE + 0x14, 0x000C);
            wr32(MIDI_DIN_CH6_BASE + 0x14, 0x0803);
            wr32(MIDI_DIN_CH6_BASE + 0x18, 0x2000);
            wr32(MIDI_DIN_CH6_BASE + 0x04, 0x0000);
            wr32(MIDI_DIN_CH6_BASE + 0x0C, 0x0B3F); // 31,250 baud
            wr32(MIDI_DIN_CH6_BASE + 0x00, 0xB301); // enable
            dsb();
        }
    }

    /// Transmit one raw MIDI byte over DIN MIDI OUT (blocking only if the 64-byte TX FIFO is full).
    pub fn tx_byte(&mut self, byte: u8) {
        // SAFETY: Exclusive ownership of Channel 6 registers.
        unsafe {
            while (rd32(MIDI_DIN_CH6_BASE + 0x18) & 0xFF) > 0x3C {
                core::hint::spin_loop();
            }
            wr32(MIDI_DIN_CH6_BASE + 0x08, byte as u32);
            dsb();
        }
        self.tx_bytes = self.tx_bytes.wrapping_add(1);
    }

    /// Transmit a slice of raw MIDI bytes over DIN MIDI OUT.
    pub fn tx_bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.tx_byte(b);
        }
    }

    /// Non-blocking poll for one byte from the DIN MIDI IN RX FIFO.
    pub fn poll_rx_byte(&mut self) -> Option<u8> {
        // SAFETY: Exclusive ownership of Channel 6 registers.
        unsafe {
            let st = rd32(MIDI_DIN_CH6_BASE + 0x04);
            if (st & 0x3800) != 0 {
                // Clear framing/overrun/parity errors and reset RX FIFO (`0x0102_41FA`).
                wr32(MIDI_DIN_CH6_BASE + 0x04, st | 0x8000);
                let ctl = rd32(MIDI_DIN_CH6_BASE + 0x14);
                wr32(MIDI_DIN_CH6_BASE + 0x14, ctl | 0x08);
                let ctl = rd32(MIDI_DIN_CH6_BASE + 0x14);
                wr32(MIDI_DIN_CH6_BASE + 0x14, ctl | 0x02);
            }
            if (rd32(MIDI_DIN_CH6_BASE + 0x18) & 0xFF00) == 0 {
                return None;
            }
            let b = (rd32(MIDI_DIN_CH6_BASE + 0x08) & 0xFF) as u8;
            self.rx_bytes = self.rx_bytes.wrapping_add(1);
            Some(b)
        }
    }

    #[inline]
    pub fn rx_bytes(&self) -> u32 {
        self.rx_bytes
    }

    #[inline]
    pub fn tx_bytes_count(&self) -> u32 {
        self.tx_bytes
    }
}

use embassy_futures::yield_now;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_time::{Duration, Ticker};
use mc1r1_shared::midi_parse::{
    encode_identity_reply, parse_roland_sysex, MidiByteParser, MidiMsg, MidiRouter,
    MidiRouterConfig, RolandSysEx, RoutedAction, SysExCollector, SysExStep, DEFAULT_DEVICE_ID,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MidiPort {
    Din,
    Usb,
}

#[allow(clippy::large_enum_variant)]
pub enum MidiInEvent {
    Msg { port: MidiPort, msg: MidiMsg },
    SysEx { port: MidiPort, len: u16, data: [u8; 512] },
}

#[allow(clippy::large_enum_variant)]
pub enum MidiTxPacket {
    Short(MidiMsg),
    Raw { len: u16, data: [u8; 512] },
}

pub static MIDI_IN_CH: Channel<CriticalSectionRawMutex, MidiInEvent, 32> = Channel::new();
pub static MIDI_DIN_TX_CH: Channel<CriticalSectionRawMutex, MidiTxPacket, 32> = Channel::new();
pub static MIDI_USB_TX_CH: Channel<CriticalSectionRawMutex, MidiTxPacket, 32> = Channel::new();

#[embassy_executor::task]
pub async fn midi_din_task(mut din: MidiDinCh6) {
    let mut parser = MidiByteParser::new();
    let mut sysex = SysExCollector::<512>::new();
    let mut ticker = Ticker::every(Duration::from_millis(1));

    loop {
        ticker.next().await;
        crate::time::wd_pet();

        while let Some(b) = din.poll_rx_byte() {
            if let Some(msg) = parser.feed(b) {
                let _ = MIDI_IN_CH.try_send(MidiInEvent::Msg {
                    port: MidiPort::Din,
                    msg,
                });
            }
            match sysex.feed_byte(b) {
                SysExStep::Complete(len) => {
                    let mut data = [0u8; 512];
                    let n = len.min(512);
                    data[..n].copy_from_slice(&sysex.as_slice()[..n]);
                    let _ = MIDI_IN_CH.try_send(MidiInEvent::SysEx {
                        port: MidiPort::Din,
                        len: n as u16,
                        data,
                    });
                }
                SysExStep::Realtime(_) | SysExStep::None | SysExStep::Overflow => {}
            }
        }

        while let Ok(pkt) = MIDI_DIN_TX_CH.try_receive() {
            match pkt {
                MidiTxPacket::Short(msg) => {
                    let raw = mc1r1_shared::midi_parse::usb_midi_encode(0, msg);
                    let len = match msg {
                        MidiMsg::ProgramChange { .. } | MidiMsg::ChannelPressure { .. } => 2,
                        MidiMsg::Clock
                        | MidiMsg::Start
                        | MidiMsg::Continue
                        | MidiMsg::Stop
                        | MidiMsg::ActiveSensing
                        | MidiMsg::SystemReset => 1,
                        _ => 3,
                    };
                    din.tx_bytes(&raw[1..1 + len]);
                }
                MidiTxPacket::Raw { len, data } => {
                    let n = (len as usize).min(data.len());
                    for chunk in data[..n].chunks(32) {
                        din.tx_bytes(chunk);
                        yield_now().await;
                    }
                }
            }
        }
    }
}

#[embassy_executor::task]
pub async fn midi_router_task() {
    let mut router = MidiRouter::new();
    let cfg = MidiRouterConfig::default();

    loop {
        match MIDI_IN_CH.receive().await {
            MidiInEvent::Msg { port: _, msg } => {
                router.route_msg(&cfg, 0, msg, &mut |act| {
                    if let RoutedAction::SynthCmd(cmd) = act {
                        let _ = crate::try_post_c1_cmd(cmd);
                    }
                });
            }
            MidiInEvent::SysEx { port, len, data } => {
                let slice = &data[..(len as usize).min(data.len())];
                match parse_roland_sysex(slice) {
                    Ok(RolandSysEx::DebugConsoleCmd(cmd)) if port == MidiPort::Usb => {
                        crate::console::dispatch_sysex_cmd(cmd);
                    }
                    Ok(RolandSysEx::IdentityReq { dev })
                        if dev == 0x7F || dev == cfg.device_id =>
                    {
                        let mut reply = [0u8; 512];
                        let mut id = [0u8; 15];
                        encode_identity_reply(DEFAULT_DEVICE_ID, &mut id);
                        reply[..15].copy_from_slice(&id);
                        let pkt = MidiTxPacket::Raw {
                            len: 15,
                            data: reply,
                        };
                        let _ = match port {
                            MidiPort::Din => MIDI_DIN_TX_CH.try_send(pkt),
                            MidiPort::Usb => MIDI_USB_TX_CH.try_send(pkt),
                        };
                    }
                    _ => {}
                }
            }
        }
    }
}

/// Emit a clock/transport message to DIN and/or USB TX channels.
pub fn midi_tx_clock_event(msg: MidiMsg, sync_din: bool, sync_usb: bool) {
    if sync_din {
        let _ = MIDI_DIN_TX_CH.try_send(MidiTxPacket::Short(msg));
    }
    if sync_usb {
        let _ = MIDI_USB_TX_CH.try_send(MidiTxPacket::Short(msg));
    }
}

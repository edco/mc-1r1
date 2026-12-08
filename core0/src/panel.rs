//! Front-Panel Sub-CPU Serial Driver (Channel 4, `0x4002_2000`).
//!
//! Hardware contract verified from `App1_Main`:
//! - Pinmux (`0x6001_B074`): `0x4002_6558 = 0`, `0x4002_6A30 = 6`,
//!   `0x4002_655C = 0x806`, `0x4002_6560 = 0x800` (`BOOT0` @ `0x424C_4360`),
//!   `0x4002_6564 = 0x800` (`NRST` @ `0x424C_4364`).
//! - Sub-CPU reset (`0x600A_9E1E..0x600A_9E3A`): `NRST = 0`, `BOOT0 = 0`,
//!   wait 10 ms, `NRST = 1`, wait 300 ms.
//! - Channel 4 config (`0x601D_0378` via `0x6002_72E0` -> `0x6001_E3F0`):
//!   `desc = [0xB301, 0x0000, 0x0803, 0x030C, 0x2000]` (115200 baud).
//! - Boot init TX commands (`0x6004_7EDE..0x6004_7EEA` -> `0x600A_0918`):
//!   `[0x80, 0x28, 0x00, 0x26]`, `[0x80, 0x20, 0x00, 0x0D]`,
//!   `[0x80, 0x0C, 0x00, 0x00]`, `[0x80, 0x14, 0x00, 0x00]`.
//! - Wire RX (`0x0102_41B4` + `0x0101_2F5C`): 4-byte binary packets starting
//!   with bit 7 set (`0x81` = Release, `0x82` = Press, byte 1 = `button_id`),
//!   or 10-byte Roland SysEx `F0 41 60 00 <msb> <b0> <b1> <b2> <b3> F7`.

#![allow(dead_code)]

use crate::time;
use mc1r1_shared::ipc::dsb;
use mc1r1_shared::memmap::{
    PANEL_BOOT0_BB, PANEL_BOOT0_PINMUX, PANEL_CH4_BASE, PANEL_NRST_BB, PANEL_NRST_PINMUX,
    PANEL_RX_MUX, PANEL_RX_PINMUX, PANEL_TX_PINMUX,
};

static PANEL_RX_UNMODELLED: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);

/// Global count of panel RX packets dropped for lack of a modeled decode (G8.4).
pub fn rx_unmodelled_total() -> u32 {
    PANEL_RX_UNMODELLED.load(core::sync::atomic::Ordering::Relaxed)
}

/// Complete 38-button MC-101 logical IDs (`App1_Main 0x602C_ABA4`).
pub mod button {
    pub const SHIFT: u8 = 0x00;
    pub const PROJECT: u8 = 0x01;
    pub const REC: u8 = 0x02;
    pub const MEAS_L: u8 = 0x03;
    pub const MEAS_R: u8 = 0x04;
    pub const START: u8 = 0x05;
    pub const TRACK_1: u8 = 0x06;
    pub const TRACK_2: u8 = 0x07;
    pub const TRACK_3: u8 = 0x08;
    pub const TRACK_4: u8 = 0x09;
    pub const MULTI_FX: u8 = 0x0A;
    pub const SOUND: u8 = 0x0B;
    pub const FILTER: u8 = 0x0C;
    pub const MOD: u8 = 0x0D;
    pub const FX: u8 = 0x0E;
    pub const TEMPO: u8 = 0x0F;
    pub const EXIT: u8 = 0x10;
    pub const ENTER: u8 = 0x11;
    pub const CLIP: u8 = 0x12;
    pub const SEQ: u8 = 0x13;
    pub const NOTE: u8 = 0x14;
    pub const SCATTER: u8 = 0x15;
    pub const PAD_1: u8 = 0x16;
    pub const PAD_2: u8 = 0x17;
    pub const PAD_3: u8 = 0x18;
    pub const PAD_4: u8 = 0x19;
    pub const PAD_5: u8 = 0x1A;
    pub const PAD_6: u8 = 0x1B;
    pub const PAD_7: u8 = 0x1C;
    pub const PAD_8: u8 = 0x1D;
    pub const PAD_9: u8 = 0x1E;
    pub const PAD_10: u8 = 0x1F;
    pub const PAD_11: u8 = 0x20;
    pub const PAD_12: u8 = 0x21;
    pub const PAD_13: u8 = 0x22;
    pub const PAD_14: u8 = 0x23;
    pub const PAD_15: u8 = 0x24;
    pub const PAD_16: u8 = 0x25;
}

/// Hardware-verified MC-101 Sub-CPU LED PWM channel IDs (`App1_Main 0x601D_0554` & `0x602C_AC44`).
///
/// The MC-101 front panel has 48 logical LED slots (`0x00..=0x2F`) backed by
/// **100 PWM channels (`0x00..=0x63`)**:
/// - `0x00..=0x1B`: 28 single-color LEDs (buttons, knobs, and 4 Measure LEDs)
/// - `0x1C..=0x33`: 4 Track Fader RGB groups (2 RGB LEDs = 6 channels per fader)
/// - `0x34..=0x63`: 16 Step Pad RGB LEDs (1 RGB LED = 3 channels per pad)
pub mod led {
    pub const SHIFT: u8 = 0x00;
    pub const PROJECT: u8 = 0x01;
    pub const REC: u8 = 0x02;
    pub const MEASURE_PREV: u8 = 0x03;
    pub const MEASURE_NEXT: u8 = 0x04;
    pub const PLAY: u8 = 0x05;
    pub const TRACK_1: u8 = 0x06;
    pub const TRACK_2: u8 = 0x07;
    pub const TRACK_3: u8 = 0x08;
    pub const TRACK_4: u8 = 0x09;
    pub const MULTI_FX: u8 = 0x0A;
    pub const KNOB_ASSIGN_1: u8 = 0x0B;
    pub const KNOB_ASSIGN_2: u8 = 0x0C;
    pub const KNOB_ASSIGN_3: u8 = 0x0D;
    pub const KNOB_ASSIGN_4: u8 = 0x0E;
    pub const TEMPO: u8 = 0x0F;
    pub const EXIT: u8 = 0x10;
    pub const CLIP: u8 = 0x11;
    pub const SEQ: u8 = 0x12;
    pub const NOTE: u8 = 0x13;
    pub const SCATTER: u8 = 0x14;
    pub const FX_PRM: u8 = 0x15;
    pub const FX_DEPTH: u8 = 0x16;
    pub const VALUE: u8 = 0x17;
    pub const MEASURE_1: u8 = 0x18;
    pub const MEASURE_2: u8 = 0x19;
    pub const MEASURE_3: u8 = 0x1A;
    pub const MEASURE_4: u8 = 0x1B;
    /// Base PWM channel for Fader 1..4 RGB LEDs (6 channels per fader: 2 × RGB).
    pub const FADER_RGB_BASE: u8 = 0x1C;
    /// Base PWM channel for Pad 1..16 RGB LEDs (3 channels per pad: 1 × RGB).
    pub const PAD_RGB_BASE: u8 = 0x34;
}

/// Hardware-verified MC-101 Sub-CPU analog ADC channel IDs (`PanelEvent::Pot`).
/// Channels `0x00..=0x0A` verified live on MC-101; `0x0B`/`0x0C` verified from
/// `App1_Main 0x6006_DEA4..0x6006_DF04` (`"BATT:  %4d"`, `"LED4V: %4d"`).
pub mod pot {
    pub const VOLUME: u8 = 0x00;
    pub const FADER_1: u8 = 0x01;
    pub const FADER_2: u8 = 0x02;
    pub const FADER_3: u8 = 0x03;
    pub const FADER_4: u8 = 0x04;
    pub const FX_PRM: u8 = 0x05;
    pub const FX_DEPTH: u8 = 0x06;
    pub const KNOB_1: u8 = 0x07;
    pub const KNOB_2: u8 = 0x08;
    pub const KNOB_3: u8 = 0x09;
    pub const KNOB_4: u8 = 0x0A;
    /// Battery voltage monitor ADC (`App1_Main 0x6006_DEA4`, `"BATT"`).
    pub const BATT_ADC: u8 = 0x0B;
    /// 4V LED power rail voltage monitor ADC (`App1_Main 0x6006_DEAC`, `"LED4V"`).
    pub const LED4V_ADC: u8 = 0x0C;
}

/// Decoded event from the Sub-CPU front-panel stream (`App1_Main 0x0101_2F5C`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelEvent {
    Press(u8),
    Release(u8),
    /// Rotary encoder (Value dial) signed step delta (`cmd = 3`).
    Encoder { id: u8, delta: i8 },
    /// Analog knob / fader 12-bit ADC value (`cmd = 4` or `cmd = 10`).
    Pot { id: u8, value: u16 },
    /// Velocity-sensitive pad hit (`cmd = 0x0C`, 8-bit raw velocity).
    PadPress { pad: u8, velocity: u8 },
    /// Velocity-sensitive pad release (`cmd = 0x0B`).
    PadRelease { pad: u8 },
}

#[inline(always)]
unsafe fn wr32(addr: usize, val: u32) {
    core::ptr::write_volatile(addr as *mut u32, val);
}

#[inline(always)]
unsafe fn rd32(addr: usize) -> u32 {
    core::ptr::read_volatile(addr as *const u32)
}

/// Owned handle to the Sub-CPU serial link on Channel 4 (`0x4002_2000`).
pub struct PanelCh4 {
    pkt: [u8; 4],
    pkt_len: usize,
    sysex_buf: [u8; 10],
    sysex_len: usize,
    in_sysex: bool,
    held_mask: u64,
    rx_bytes: u32,
    /// Count of decoded RX words whose command kind is not modeled
    /// (G8.4 census law: an unmodelled panel command must be visible on
    /// device, never silently dropped; see `docs/PANEL_PROTOCOL.md` §3/§6).
    rx_unmodelled: u32,
}

impl PanelCh4 {
    pub(crate) const fn new() -> Self {
        Self {
            pkt: [0; 4],
            pkt_len: 0,
            sysex_buf: [0; 10],
            sysex_len: 0,
            in_sysex: false,
            held_mask: 0,
            rx_bytes: 0,
            rx_unmodelled: 0,
        }
    }

    /// Initialize Channel 4 pinmux, reset the STM32G0 Sub-CPU, configure
    /// Channel 4 (`0x601D_0378`, 115200 baud), and send the 4 boot-query packets.
    pub fn init(&mut self) {
        // SAFETY: Exclusive ownership of Channel 4 & Sub-CPU GPIOs guaranteed by Peripherals::take().
        unsafe {
            // 1. Pinmux (`App1 0x6001_B074`)
            wr32(PANEL_RX_PINMUX, 0x0000);
            wr32(PANEL_RX_MUX, 0x0006);
            wr32(PANEL_TX_PINMUX, 0x0806);
            wr32(PANEL_BOOT0_BB, 0);
            wr32(PANEL_BOOT0_PINMUX, 0x0800);
            wr32(PANEL_NRST_BB, 0);
            wr32(PANEL_NRST_PINMUX, 0x0800);
            dsb();

            // 2. Channel 4 hardware config (`App1 0x6002_72E0` -> `0x6001_E41E` with `0x601D_0378`)
            wr32(PANEL_CH4_BASE + 0x00, 0xFFFF_8000); // reset
            wr32(PANEL_CH4_BASE + 0x14, 0x000C);
            wr32(PANEL_CH4_BASE + 0x14, 0x0803); // desc[4]
            wr32(PANEL_CH4_BASE + 0x18, 0x2000); // desc[8] FIFO threshold
            wr32(PANEL_CH4_BASE + 0x04, 0x0000); // desc[2]
            wr32(PANEL_CH4_BASE + 0x0C, 0x030C); // desc[6] baud divisor (115200)
            wr32(PANEL_CH4_BASE + 0x00, 0xB301); // desc[0] enable
            dsb();

            // 3. Reset Sub-CPU (`App1 0x600A_9E1E..0x600A_9E3A`):
            //    NRST=0, BOOT0=0 -> 10 ms -> NRST=1 -> 300 ms boot settle.
            wr32(PANEL_NRST_BB, 0);
            wr32(PANEL_BOOT0_BB, 0);
            dsb();
            time::delay_ms(10);
            wr32(PANEL_NRST_BB, 1);
            dsb();
            time::delay_ms(300);
        }

        // 4. Send the 4 Sub-CPU wake & initial-key-query commands (`App1 0x6004_7EDE..0x6004_7EEA`).
        self.tx_bytes(&[0x80, 0x28, 0x00, 0x26]); // 0x600A_07B4(0, 0x26)
        self.tx_bytes(&[0x80, 0x20, 0x00, 0x0D]); // 0x600A_0814()
        self.tx_bytes(&[0x80, 0x0C, 0x00, 0x00]); // 0x600A_083A()
        self.tx_bytes(&[0x80, 0x14, 0x00, 0x00]); // 0x600A_08D4()
        self.set_led_brightness(0x0A); // 0x600A_08AE(10) default LED brightness
    }

    /// Set global front-panel LED brightness (`App1_Main 0x600A_08AE`, param `0xE3`).
    pub fn set_led_brightness(&mut self, level: u8) {
        self.tx_bytes(&[0x80, 0x30, level & 0x7F, 0x00]);
    }

    /// Set a single Sub-CPU LED PWM channel (`App1_Main 0x600A_0884`, opcode `0x85`).
    ///
    /// - `led_ch`: 10-bit LED channel index (`0x34 + pad * 3 + {0,1,2}` for the 16 RGB pads).
    /// - `mode`: `0` = off, `1` = steady on, `2..=5` = Sub-CPU blink patterns (`0x6009_60A0`).
    /// - `val`: 8-bit PWM intensity (`0..=255`).
    pub fn set_led(&mut self, led_ch: u16, mode: u8, val: u8) {
        let b0 = 0x85u8;
        let b1 = (led_ch & 0x7F) as u8;
        let b2 = (((led_ch >> 7) & 0x07) as u8)
            | ((mode & 0x07) << 3)
            | (((val >> 7) & 0x01) << 6);
        let b3 = val & 0x7F;
        self.tx_bytes(&[b0, b1, b2, b3]);
    }

    /// Set RGB color (`0..=255` per channel) for one of the 16 MC-101 step pads (`pad = 0..16`).
    /// Channel mapping verified from `App1_Main SlotByteLaneSet` (`0x0102_52B0`):
    /// pad `n` uses LED channels `0x34 + n * 3 + {0, 1, 2}`.
    pub fn set_pad_rgb(&mut self, pad: u8, r: u8, g: u8, b: u8) {
        let mode = if (r | g | b) == 0 { 0 } else { 1 };
        self.set_pad_rgb_mode(pad, mode, r, g, b);
    }

    pub fn set_pad_rgb_mode(&mut self, pad: u8, mode: u8, r: u8, g: u8, b: u8) {
        if pad >= 16 {
            return;
        }
        let m = mode.min(5);
        let base = (led::PAD_RGB_BASE as u16) + (pad as u16) * 3;
        self.set_led(base, m, r);
        self.set_led(base + 1, m, g);
        self.set_led(base + 2, m, b);
    }

    /// Set the RGB color of one of the 4 track faders (`fader` in `0..4`).
    /// Each fader has 2 RGB LEDs (`6` consecutive PWM channels starting at
    /// `0x1C + fader * 6`, per `App1_Main 0x601D_0554` slots `0x1C..=0x1F`).
    pub fn set_fader_rgb(&mut self, fader: u8, r: u8, g: u8, b: u8) {
        let mode = if (r | g | b) == 0 { 0 } else { 1 };
        self.set_fader_rgb_mode(fader, mode, r, g, b);
    }

    pub fn set_fader_rgb_mode(&mut self, fader: u8, mode: u8, r: u8, g: u8, b: u8) {
        if fader >= 4 {
            return;
        }
        let m = mode.min(5);
        let base = (led::FADER_RGB_BASE as u16) + (fader as u16) * 6;
        for led_idx in 0..2u16 {
            let ch = base + led_idx * 3;
            self.set_led(ch, m, r);
            self.set_led(ch + 1, m, g);
            self.set_led(ch + 2, m, b);
        }
    }

    /// Turn off all 100 Sub-CPU LED PWM channels (`0..100`).
    pub fn all_leds_off(&mut self) {
        for ch in 0..100u16 {
            self.set_led(ch, 0, 0);
        }
    }

    fn tx_bytes(&mut self, bytes: &[u8]) {
        // SAFETY: Exclusive ownership of Channel 4 registers guaranteed by Peripherals::take().
        unsafe {
            for &b in bytes {
                while (rd32(PANEL_CH4_BASE + 0x18) & 0xFF) > 0x3C {
                    core::hint::spin_loop();
                }
                wr32(PANEL_CH4_BASE + 0x08, b as u32);
            }
            dsb();
        }
    }

    /// Returns `true` if logical `button_id` (`0..=0x25`) is currently held.
    #[inline]
    pub fn is_held(&self, button_id: u8) -> bool {
        if button_id > 0x25 {
            return false;
        }
        (self.held_mask & (1u64 << button_id)) != 0
    }

    /// Raw 64-bit bitmask of currently held buttons.
    #[inline]
    pub fn held_mask(&self) -> u64 {
        self.held_mask
    }

    /// Total raw bytes received from Channel 4.
    #[inline]
    pub fn rx_bytes(&self) -> u32 {
        self.rx_bytes
    }

    /// Poll Channel 4 RX FIFO and return the next decoded `PanelEvent`, if any.
    pub fn poll_event(&mut self) -> Option<PanelEvent> {
        loop {
            let byte = self.read_rx_byte()?;
            self.rx_bytes = self.rx_bytes.wrapping_add(1);
            if let Some(ev) = self.feed_byte(byte) {
                return Some(ev);
            }
        }
    }

    fn read_rx_byte(&mut self) -> Option<u8> {
        // SAFETY: Exclusive ownership of Channel 4 registers guaranteed by Peripherals::take().
        unsafe {
            let st = rd32(PANEL_CH4_BASE + 0x04);
            if (st & 0x3800) != 0 {
                wr32(PANEL_CH4_BASE + 0x04, st | 0x8000);
                let ctl = rd32(PANEL_CH4_BASE + 0x14);
                wr32(PANEL_CH4_BASE + 0x14, ctl | 0x08);
                let ctl = rd32(PANEL_CH4_BASE + 0x14);
                wr32(PANEL_CH4_BASE + 0x14, ctl | 0x02);
            }
            if (rd32(PANEL_CH4_BASE + 0x18) & 0xFF00) == 0 {
                return None;
            }
            Some((rd32(PANEL_CH4_BASE + 0x08) & 0xFF) as u8)
        }
    }

    fn feed_byte(&mut self, b: u8) -> Option<PanelEvent> {
        // Path 1: 10-byte Roland SysEx framing (`F0 41 60 00 <msb> <b0..b3> F7`).
        if b == 0xF0 {
            self.sysex_buf[0] = 0xF0;
            self.sysex_len = 1;
            self.in_sysex = true;
            self.pkt_len = 0;
            return None;
        }
        if self.in_sysex {
            if b >= 0xF8 {
                return None;
            }
            if self.sysex_len < self.sysex_buf.len() {
                self.sysex_buf[self.sysex_len] = b;
                self.sysex_len += 1;
            } else {
                self.in_sysex = false;
                self.sysex_len = 0;
                return None;
            }
            if b == 0xF7 {
                self.in_sysex = false;
                let len = self.sysex_len;
                self.sysex_len = 0;
                return self.decode_sysex(len);
            }
            return None;
        }

        // Path 2: Native 4-byte Sub-CPU binary packet (byte 0 has bit 7 set: 0x80..0x9F).
        if (b & 0x80) != 0 {
            self.pkt[0] = b;
            self.pkt_len = 1;
            return None;
        }
        if self.pkt_len > 0 && self.pkt_len < 4 {
            self.pkt[self.pkt_len] = b;
            self.pkt_len += 1;
            if self.pkt_len == 4 {
                self.pkt_len = 0;
                return self.decode_word(u32::from_le_bytes(self.pkt));
            }
        }
        None
    }

    fn decode_sysex(&mut self, len: usize) -> Option<PanelEvent> {
        if len != 10
            || self.sysex_buf[0] != 0xF0
            || self.sysex_buf[1] != 0x41
            || self.sysex_buf[2] != 0x60
            || self.sysex_buf[3] != 0x00
            || self.sysex_buf[9] != 0xF7
        {
            return None;
        }
        let msb = self.sysex_buf[4];
        let out = [
            self.sysex_buf[5] | ((msb << 4) & 0x80),
            self.sysex_buf[6] | ((msb << 5) & 0x80),
            self.sysex_buf[7] | ((msb << 6) & 0x80),
            self.sysex_buf[8] | ((msb << 7) & 0x80),
        ];
        self.decode_word(u32::from_le_bytes(out))
    }

    fn decode_word(&mut self, word: u32) -> Option<PanelEvent> {
        let cmd = (word & 0x1F) as u8;
        let id7 = ((word >> 8) & 0x7F) as u8;
        let id8 = id7 | (((word >> 16) as u8 & 1) << 7);
        match cmd {
            1 => {
                if id8 <= 0x25 {
                    self.held_mask &= !(1u64 << id8);
                }
                Some(PanelEvent::Release(id8))
            }
            2 => {
                if id8 <= 0x25 {
                    self.held_mask |= 1u64 << id8;
                }
                Some(PanelEvent::Press(id8))
            }
            3 => {
                // `App1_Main 0x0101_2F5C` case 3: signed 8-bit encoder delta packed in
                // bits [27:24] (low nibble) and bits [22:19] (high nibble).
                let lo = ((word >> 24) & 0x0F) as u8;
                let hi = (((word >> 19) & 0x0F) as u8) << 4;
                let delta = (lo | hi) as i8;
                Some(PanelEvent::Encoder { id: id8, delta })
            }
            4 | 10 => {
                // `App1_Main 0x0101_2F5C` cases 4 & 10: 12-bit analog pot/fader value
                // (bits [30:24] = low 7 bits, bits [22:18] = high 5 bits).
                let pot_id = id7 | ((((word >> 16) & 0x03) as u8) << 7);
                let val = (((word >> 24) & 0x7F) | (((word >> 18) & 0x1F) << 7)) as u16;
                Some(PanelEvent::Pot {
                    id: pot_id,
                    value: val,
                })
            }
            7 | 8 => {
                let val = (((word >> 24) & 0x7F) | (((word >> 16) & 0x7F) << 7)) as u16;
                Some(PanelEvent::Pot {
                    id: id7,
                    value: val,
                })
            }
            0x0B => Some(PanelEvent::PadRelease { pad: id7 }),
            0x0C => {
                let vel = (((word >> 24) & 0x7F) | (((word >> 16) & 1) << 7)) as u8;
                Some(PanelEvent::PadPress {
                    pad: id7,
                    velocity: vel,
                })
            }
            // Kinds 0 (note gate), 5/6/9 (vendor-verified dead) and 0xA
            // (sample send) + the default: counted, not silent
            // (`App1_Main 0x0101_2F5C`; census tickets P1/P2, PANEL_PROTOCOL §3).
            _ => {
                self.rx_unmodelled += 1;
                PANEL_RX_UNMODELLED.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
                None
            }
        }
    }

    /// Number of RX words dropped for lack of a modeled decode (G8.4).
    pub fn rx_unmodelled(&self) -> u32 {
        self.rx_unmodelled
    }
}

/// Short human-readable label (up to 6 ASCII chars) for all 38 MC-101 buttons.
pub fn button_name(id: u8) -> &'static [u8] {
    match id {
        button::SHIFT => b"SHIFT ",
        button::PROJECT => b"PROJ  ",
        button::REC => b"REC   ",
        button::MEAS_L => b"MEAS< ",
        button::MEAS_R => b"MEAS> ",
        button::START => b"START ",
        button::TRACK_1 => b"SEL1  ",
        button::TRACK_2 => b"SEL2  ",
        button::TRACK_3 => b"SEL3  ",
        button::TRACK_4 => b"SEL4  ",
        button::MULTI_FX => b"MFX   ",
        button::SOUND => b"SOUND ",
        button::FILTER => b"FILTER",
        button::MOD => b"MOD   ",
        button::FX => b"FX    ",
        button::TEMPO => b"TEMPO ",
        button::EXIT => b"EXIT  ",
        button::ENTER => b"ENTER ",
        button::CLIP => b"CLIP  ",
        button::SEQ => b"SEQ   ",
        button::NOTE => b"NOTE  ",
        button::SCATTER => b"SCAT  ",
        button::PAD_1 => b"PAD01 ",
        button::PAD_2 => b"PAD02 ",
        button::PAD_3 => b"PAD03 ",
        button::PAD_4 => b"PAD04 ",
        button::PAD_5 => b"PAD05 ",
        button::PAD_6 => b"PAD06 ",
        button::PAD_7 => b"PAD07 ",
        button::PAD_8 => b"PAD08 ",
        button::PAD_9 => b"PAD09 ",
        button::PAD_10 => b"PAD10 ",
        button::PAD_11 => b"PAD11 ",
        button::PAD_12 => b"PAD12 ",
        button::PAD_13 => b"PAD13 ",
        button::PAD_14 => b"PAD14 ",
        button::PAD_15 => b"PAD15 ",
        button::PAD_16 => b"PAD16 ",
        _ => b"KEY   ",
    }
}

use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;

/// Commands routed to `panel_task` (sole owner of `PanelCh4`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelLedCmd {
    SetLed { ch: u16, mode: u8, val: u8 },
    SetPadRgb { pad: u8, mode: u8, r: u8, g: u8, b: u8 },
    SetFaderRgb { fader: u8, mode: u8, r: u8, g: u8, b: u8 },
    SetBrightness(u8),
    AllOff,
}

pub static LED_CH: Channel<CriticalSectionRawMutex, PanelLedCmd, 32> = Channel::new();
pub static PANEL_CH: Channel<CriticalSectionRawMutex, PanelEvent, 32> = Channel::new();

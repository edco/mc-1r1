//! Roland RQ1/DT1 SysEx codec, USB-MIDI SysEx packetizer, 28-bit address mapper,
//! Universal Identity / Debug Console SysEx tunnel, and multi-track `MidiRouter`.
//!
//! Vendor oracles (`App1_Main_decrypted.bin`):
//! - `SysExRecATransferParse` (`0x0101_4500`): Roland checksum & header validation.
//! - `SysExProtocolMessageDispatch` (`0x0101_46F4`): SysEx `F0..F7` framing & real-time passthrough.
//! - `0x6002_7EB0..0x6002_7EBE`: Exact 15-byte MC-101 Universal Identity Reply.

use crate::ipc_msg::C0Cmd;
use crate::midi_parse::{decode_channel_msg, MidiMsg};
use crate::synth_state::NUM_TRACKS;

pub const ROLAND_MFR_ID: u8 = 0x41;
pub const MODEL_ID_MC101: u8 = 0x5E;
pub const MODEL_ID_MC707: u8 = 0x5D;
pub const DEFAULT_DEVICE_ID: u8 = 0x10;

/// Exact 9-byte MC-101 Universal Identity Reply body (`App1_Main 0x6002_7EB5..0x6002_7EBD`).
pub const MC101_IDENTITY_BODY: [u8; 9] = [0x41, 0x52, 0x03, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00];

/// Non-Commercial Educational/Dev SysEx prefix (`0x7D`, `"M1"`) for Debug Console Tunnel.
pub const DEBUG_SYSEX_PREFIX: [u8; 3] = [0x7D, 0x4D, 0x31];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SysExError {
    TooShort,
    BadFraming,
    Non7BitByte,
    BadChecksum,
    Unsupported,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SysExStep {
    None,
    Realtime(MidiMsg),
    Complete(usize),
    Overflow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UsbMidiEvent {
    None,
    Msg(MidiMsg),
    SysEx(usize),
    Overflow,
}

/// Fixed-capacity SysEx collector (`N = 280` or `512` bytes recommended).
#[derive(Clone, Debug)]
pub struct SysExCollector<const N: usize> {
    buf: [u8; N],
    len: usize,
    active: bool,
    overflowed: bool,
}

impl<const N: usize> Default for SysExCollector<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> SysExCollector<N> {
    pub const fn new() -> Self {
        Self {
            buf: [0; N],
            len: 0,
            active: false,
            overflowed: false,
        }
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.buf[..self.len]
    }

    #[inline]
    fn push(&mut self, b: u8) -> bool {
        if self.len < N {
            self.buf[self.len] = b;
            self.len += 1;
            true
        } else {
            self.overflowed = true;
            false
        }
    }

    /// Feed one raw byte; real-time bytes (`0xF8..=0xFF`) pass through without disturbing SysEx.
    pub fn feed_byte(&mut self, b: u8) -> SysExStep {
        if b >= 0xF8 {
            return match b {
                0xF8 => SysExStep::Realtime(MidiMsg::Clock),
                0xFA => SysExStep::Realtime(MidiMsg::Start),
                0xFB => SysExStep::Realtime(MidiMsg::Continue),
                0xFC => SysExStep::Realtime(MidiMsg::Stop),
                0xFE => SysExStep::Realtime(MidiMsg::ActiveSensing),
                0xFF => SysExStep::Realtime(MidiMsg::SystemReset),
                _ => SysExStep::None,
            };
        }
        if b == 0xF0 {
            self.buf[0] = 0xF0;
            self.len = if N > 0 { 1 } else { 0 };
            self.active = N > 0;
            self.overflowed = N == 0;
            return if self.overflowed {
                SysExStep::Overflow
            } else {
                SysExStep::None
            };
        }
        if b == 0xF7 {
            if !self.active {
                return SysExStep::None;
            }
            self.active = false;
            if self.overflowed || !self.push(0xF7) {
                self.len = 0;
                self.overflowed = false;
                return SysExStep::Overflow;
            }
            let total = self.len;
            return SysExStep::Complete(total);
        }
        if (b & 0x80) != 0 {
            // Non-real-time status aborts incomplete SysEx.
            self.active = false;
            self.len = 0;
            self.overflowed = false;
            return SysExStep::None;
        }
        if self.active && !self.overflowed {
            self.push(b);
        }
        SysExStep::None
    }

    /// Feed one 4-byte USB-MIDI Event Packet `[cable_cin, b0, b1, b2]`.
    pub fn feed_usb_packet(&mut self, pkt: [u8; 4]) -> UsbMidiEvent {
        let cin = pkt[0] & 0x0F;
        match cin {
            0x4 => {
                // SysEx starts or continues (3 bytes).
                for &b in &pkt[1..4] {
                    if let SysExStep::Overflow = self.feed_byte(b) {
                        return UsbMidiEvent::Overflow;
                    }
                }
                UsbMidiEvent::None
            }
            0x5 => {
                // 1-byte SysEx end (`F7`) OR 1-byte System Real-Time (`F8..FF`).
                match self.feed_byte(pkt[1]) {
                    SysExStep::Realtime(m) => UsbMidiEvent::Msg(m),
                    SysExStep::Complete(n) => UsbMidiEvent::SysEx(n),
                    SysExStep::Overflow => UsbMidiEvent::Overflow,
                    SysExStep::None => UsbMidiEvent::None,
                }
            }
            0x6 => {
                // 2-byte SysEx ends.
                for &b in &pkt[1..3] {
                    match self.feed_byte(b) {
                        SysExStep::Complete(n) => return UsbMidiEvent::SysEx(n),
                        SysExStep::Overflow => return UsbMidiEvent::Overflow,
                        _ => {}
                    }
                }
                UsbMidiEvent::None
            }
            0x7 => {
                // 3-byte SysEx ends.
                for &b in &pkt[1..4] {
                    match self.feed_byte(b) {
                        SysExStep::Complete(n) => return UsbMidiEvent::SysEx(n),
                        SysExStep::Overflow => return UsbMidiEvent::Overflow,
                        _ => {}
                    }
                }
                UsbMidiEvent::None
            }
            0x8..=0xE => match decode_channel_msg(pkt[1], pkt[2], pkt[3]) {
                Some(m) => UsbMidiEvent::Msg(m),
                None => UsbMidiEvent::None,
            },
            0xF => match self.feed_byte(pkt[1]) {
                SysExStep::Realtime(m) => UsbMidiEvent::Msg(m),
                _ => UsbMidiEvent::None,
            },
            _ => UsbMidiEvent::None,
        }
    }
}

/// Packetize a complete `F0..F7` SysEx frame into 4-byte USB-MIDI packets (`CIN 0x4..0x7`).
pub fn encode_sysex_to_usb_packets(frame: &[u8], cable: u8, out: &mut [[u8; 4]]) -> usize {
    if frame.len() < 2 || frame[0] != 0xF0 || *frame.last().unwrap() != 0xF7 {
        return 0;
    }
    let hi = (cable & 0x0F) << 4;
    let mut written = 0usize;
    let mut pos = 0usize;
    while pos < frame.len() {
        if written >= out.len() {
            break;
        }
        let rem = frame.len() - pos;
        if rem > 3 {
            out[written] = [hi | 0x4, frame[pos], frame[pos + 1], frame[pos + 2]];
            pos += 3;
        } else {
            out[written] = match rem {
                1 => [hi | 0x5, frame[pos], 0, 0],
                2 => [hi | 0x6, frame[pos], frame[pos + 1], 0],
                3 => [hi | 0x7, frame[pos], frame[pos + 1], frame[pos + 2]],
                _ => unreachable!(),
            };
            pos += rem;
        }
        written += 1;
    }
    written
}

/// Roland checksum (`(128 - (sum % 128)) % 128`) over `bytes`.
pub fn roland_checksum(bytes: &[u8]) -> u8 {
    let sum: u32 = bytes.iter().map(|&b| b as u32).sum();
    ((128 - (sum % 128)) % 128) as u8
}

/// Pack a 28-bit linear address into 4 × 7-bit big-endian bytes.
pub const fn pack_7bit_u28(v: u32) -> [u8; 4] {
    [
        ((v >> 21) & 0x7F) as u8,
        ((v >> 14) & 0x7F) as u8,
        ((v >> 7) & 0x7F) as u8,
        (v & 0x7F) as u8,
    ]
}

/// Unpack 4 × 7-bit big-endian bytes into a 28-bit linear address.
pub const fn unpack_7bit_u28(a: [u8; 4]) -> Option<u32> {
    if (a[0] | a[1] | a[2] | a[3]) & 0x80 != 0 {
        return None;
    }
    Some(
        ((a[0] as u32) << 21)
            | ((a[1] as u32) << 14)
            | ((a[2] as u32) << 7)
            | (a[3] as u32),
    )
}

/// Relabel a 28-bit linear address for MC-101/MC-707 DT1 replies (`MC707-SYSEX.md`).
pub const fn relabel_reply_addr(linear: u32) -> [u8; 4] {
    [
        ((linear >> 24) & 0x7F) as u8,
        ((linear >> 16) & 0x7F) as u8,
        ((linear >> 8) & 0x7F) as u8,
        (linear & 0x7F) as u8,
    ]
}

pub const fn encode_nib2(val: i32, bias: i32) -> [u8; 2] {
    let u = (val + bias) as u32;
    [((u >> 4) & 0x0F) as u8, (u & 0x0F) as u8]
}

pub const fn decode_nib2(b: [u8; 2], bias: i32) -> Option<i32> {
    if b[0] > 0x0F || b[1] > 0x0F {
        return None;
    }
    Some((((b[0] as i32) << 4) | (b[1] as i32)) - bias)
}

pub const fn encode_nib4(val: i32, bias: i32) -> [u8; 4] {
    let u = (val + bias) as u32;
    [
        ((u >> 12) & 0x0F) as u8,
        ((u >> 8) & 0x0F) as u8,
        ((u >> 4) & 0x0F) as u8,
        (u & 0x0F) as u8,
    ]
}

pub const fn decode_nib4(b: [u8; 4], bias: i32) -> Option<i32> {
    if b[0] > 0x0F || b[1] > 0x0F || b[2] > 0x0F || b[3] > 0x0F {
        return None;
    }
    let u = ((b[0] as i32) << 12) | ((b[1] as i32) << 8) | ((b[2] as i32) << 4) | (b[3] as i32);
    Some(u - bias)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RolandSysEx<'a> {
    IdentityReq {
        dev: u8,
    },
    Rq1 {
        dev: u8,
        model: u8,
        addr: [u8; 4],
        size: [u8; 4],
    },
    Dt1 {
        dev: u8,
        model: u8,
        addr: [u8; 4],
        data: &'a [u8],
    },
    DebugConsoleCmd(&'a [u8]),
}

/// Parse a complete `F0..F7` SysEx frame.
pub fn parse_roland_sysex<'a>(frame: &'a [u8]) -> Result<RolandSysEx<'a>, SysExError> {
    if frame.len() < 4 {
        return Err(SysExError::TooShort);
    }
    if frame[0] != 0xF0 || frame[frame.len() - 1] != 0xF7 {
        return Err(SysExError::BadFraming);
    }
    let body = &frame[1..frame.len() - 1];
    if body.iter().any(|&b| b >= 0x80) {
        return Err(SysExError::Non7BitByte);
    }

    // Debug Console SysEx Tunnel: F0 7D 4D 31 <ascii> F7
    if body.len() >= 3 && body[0..3] == DEBUG_SYSEX_PREFIX {
        return Ok(RolandSysEx::DebugConsoleCmd(&body[3..]));
    }

    // Universal Identity Request: F0 7E <dev> 06 01 F7
    if body.len() == 4 && body[0] == 0x7E && body[2] == 0x06 && body[3] == 0x01 {
        return Ok(RolandSysEx::IdentityReq { dev: body[1] });
    }

    // Roland RQ1/DT1: 41 <dev> 00 00 00 <model> <cmd> <a0 a1 a2 a3> ... <sum>
    if body.len() < 12 || body[0] != ROLAND_MFR_ID {
        return Err(SysExError::Unsupported);
    }
    if body[2] != 0x00 || body[3] != 0x00 || body[4] != 0x00 {
        return Err(SysExError::Unsupported);
    }
    let dev = body[1];
    let model = body[5];
    let cmd = body[6];
    let addr = [body[7], body[8], body[9], body[10]];
    let payload_and_sum = &body[7..];
    let sum: u32 = payload_and_sum.iter().map(|&b| b as u32).sum();
    if (sum & 0x7F) != 0 {
        return Err(SysExError::BadChecksum);
    }

    match cmd {
        0x11 => {
            if body.len() != 16 {
                return Err(SysExError::BadFraming);
            }
            Ok(RolandSysEx::Rq1 {
                dev,
                model,
                addr,
                size: [body[11], body[12], body[13], body[14]],
            })
        }
        0x12 => Ok(RolandSysEx::Dt1 {
            dev,
            model,
            addr,
            data: &body[11..body.len() - 1],
        }),
        _ => Err(SysExError::Unsupported),
    }
}

/// Encode the exact 15-byte MC-101 Universal Identity Reply (`0x6002_7EB0`).
pub fn encode_identity_reply(dev: u8, out: &mut [u8; 15]) {
    out[0] = 0xF0;
    out[1] = 0x7E;
    out[2] = dev & 0x7F;
    out[3] = 0x06;
    out[4] = 0x02;
    out[5..14].copy_from_slice(&MC101_IDENTITY_BODY);
    out[14] = 0xF7;
}

/// Encode a Roland DT1 (`0x12`) packet into `out`.
pub fn encode_dt1(
    dev: u8,
    model: u8,
    addr: [u8; 4],
    data: &[u8],
    out: &mut [u8],
) -> Option<usize> {
    let total = 14 + data.len();
    if out.len() < total {
        return None;
    }
    out[0] = 0xF0;
    out[1] = ROLAND_MFR_ID;
    out[2] = dev & 0x7F;
    out[3] = 0x00;
    out[4] = 0x00;
    out[5] = 0x00;
    out[6] = model & 0x7F;
    out[7] = 0x12;
    out[8..12].copy_from_slice(&addr);
    out[12..12 + data.len()].copy_from_slice(data);
    out[12 + data.len()] = roland_checksum(&out[8..12 + data.len()]);
    out[13 + data.len()] = 0xF7;
    Some(total)
}

/// Encode a Roland RQ1 (`0x11`) packet into `out`.
pub fn encode_rq1(
    dev: u8,
    model: u8,
    addr: [u8; 4],
    size: [u8; 4],
    out: &mut [u8; 18],
) -> usize {
    out[0] = 0xF0;
    out[1] = ROLAND_MFR_ID;
    out[2] = dev & 0x7F;
    out[3] = 0x00;
    out[4] = 0x00;
    out[5] = 0x00;
    out[6] = model & 0x7F;
    out[7] = 0x11;
    out[8..12].copy_from_slice(&addr);
    out[12..16].copy_from_slice(&size);
    out[16] = roland_checksum(&out[8..16]);
    out[17] = 0xF7;
    18
}

/// Encode a Debug Console SysEx Tunnel reply `F0 7D 4D 31 <7-bit ASCII> F7`.
pub fn encode_debug_sysex_reply(ascii: &[u8], out: &mut [u8]) -> Option<usize> {
    let total = 5 + ascii.len();
    if out.len() < total {
        return None;
    }
    out[0] = 0xF0;
    out[1..4].copy_from_slice(&DEBUG_SYSEX_PREFIX);
    for (i, &b) in ascii.iter().enumerate() {
        out[4 + i] = b & 0x7F;
    }
    out[4 + ascii.len()] = 0xF7;
    Some(total)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToneBlock {
    Cmn,
    Mfx,
    Pmt,
    Ptl(u8),
    Penv(u8),
    Fenv(u8),
    Aenv(u8),
    Lfo(u8),
    Eq(u8),
    Scmn,
    Spmt,
    Sptl(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KitBlock {
    Kcmn,
    Mfx,
    Kcmp(u8),
    Kptl(u8),
    Keq(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SysExTarget {
    Project { offset: u32 },
    TrackSettings { track: u8, offset: u32 },
    TrackEq { track: u8, offset: u32 },
    ProjectMfx { idx: u8, offset: u32 },
    DelayChorus { offset: u32 },
    Reverb { offset: u32 },
    MasterEq { offset: u32 },
    MasterComp { offset: u32 },
    ClipSeq { track: u8, clip: u8, sub_block: u8, offset: u32 },
    Tone { track: u8, clip: u8, block: ToneBlock, offset: u32 },
    Kit { track: u8, clip: u8, block: KitBlock, offset: u32 },
}

/// Decode a 4-byte 7-bit-packed Roland SysEx address into a structured `SysExTarget`.
pub fn decode_sysex_address(addr: [u8; 4], num_tracks: usize) -> Option<SysExTarget> {
    let lin = unpack_7bit_u28(addr)?;
    let max_slots = num_tracks * 17;

    let proj_base = unpack_7bit_u28([0x10, 0x00, 0x00, 0x00])?;
    let seq_base = unpack_7bit_u28([0x20, 0x00, 0x00, 0x00])?;
    let tone_base = unpack_7bit_u28([0x30, 0x00, 0x00, 0x00])?;
    let kit_base = unpack_7bit_u28([0x32, 0x10, 0x00, 0x00])?;

    if lin >= proj_base && lin < seq_base {
        let rel = lin - proj_base;
        return match rel {
            0x0000..=0x03FF => Some(SysExTarget::Project { offset: rel }),
            0x0400..=0x0BFF => {
                let t = ((rel - 0x0400) >> 8) as usize;
                if t < num_tracks {
                    Some(SysExTarget::TrackSettings {
                        track: t as u8,
                        offset: rel & 0xFF,
                    })
                } else {
                    None
                }
            }
            0x0C00..=0x0FFF => {
                let t = ((rel - 0x0C00) >> 7) as usize;
                if t < num_tracks {
                    Some(SysExTarget::TrackEq {
                        track: t as u8,
                        offset: rel & 0x7F,
                    })
                } else {
                    None
                }
            }
            0x1000..=0x12FF => Some(SysExTarget::ProjectMfx {
                idx: ((rel - 0x1000) >> 8) as u8,
                offset: rel & 0xFF,
            }),
            0x1300..=0x137F => Some(SysExTarget::DelayChorus {
                offset: rel - 0x1300,
            }),
            0x1380..=0x13FF => Some(SysExTarget::Reverb {
                offset: rel - 0x1380,
            }),
            0x1C80..=0x1CFF => Some(SysExTarget::MasterEq {
                offset: rel - 0x1C80,
            }),
            0x1D00..=0x1D7F => Some(SysExTarget::MasterComp {
                offset: rel - 0x1D00,
            }),
            _ => None,
        };
    }

    if lin >= seq_base && lin < tone_base {
        let slot_stride = 8u32 << 14;
        let rel = lin - seq_base;
        let slot = (rel / slot_stride) as usize;
        if slot >= max_slots {
            return None;
        }
        let in_slot = rel % slot_stride;
        let sub_block = (in_slot >> 14) as u8;
        let offset = in_slot & 0x3FFF;
        return Some(SysExTarget::ClipSeq {
            track: (slot / 17) as u8,
            clip: (slot % 17) as u8,
            sub_block,
            offset,
        });
    }

    if lin >= tone_base && lin < kit_base {
        let slot_stride = 2u32 << 14;
        let rel = lin - tone_base;
        let slot = (rel / slot_stride) as usize;
        if slot >= max_slots {
            return None;
        }
        let in_slot = rel % slot_stride;
        let hi = (in_slot >> 7) as u8;
        let offset = in_slot & 0x7F;
        let block = match hi {
            0x00 => ToneBlock::Cmn,
            0x01 => ToneBlock::Mfx,
            0x10 => ToneBlock::Pmt,
            0x20..=0x23 => ToneBlock::Ptl(hi - 0x20),
            0x24..=0x27 => ToneBlock::Penv(hi - 0x24),
            0x28..=0x2B => ToneBlock::Fenv(hi - 0x28),
            0x2C..=0x2F => ToneBlock::Aenv(hi - 0x2C),
            0x30..=0x37 => ToneBlock::Lfo((hi - 0x30) / 2),
            0x38..=0x3B => ToneBlock::Eq(hi - 0x38),
            0x3C => ToneBlock::Scmn,
            0x3D => ToneBlock::Spmt,
            0x3E..=0x41 => ToneBlock::Sptl(hi - 0x3E),
            _ => return None,
        };
        let lfo_off = if matches!(block, ToneBlock::Lfo(_)) && ((hi - 0x30) & 1 != 0) {
            offset + 0x80
        } else {
            offset
        };
        return Some(SysExTarget::Tone {
            track: (slot / 17) as u8,
            clip: (slot % 17) as u8,
            block,
            offset: lfo_off,
        });
    }

    if lin >= kit_base {
        let slot_stride = 3u32 << 14;
        let rel = lin - kit_base;
        let slot = (rel / slot_stride) as usize;
        if slot >= max_slots {
            return None;
        }
        let in_slot = rel % slot_stride;
        let hi = (in_slot >> 7) as u8;
        let offset = in_slot & 0x7F;
        let block = match hi {
            0x00 => KitBlock::Kcmn,
            0x01 => KitBlock::Mfx,
            0x10..=0x15 => KitBlock::Kcmp(hi - 0x10),
            0x16..=0x6D => KitBlock::Kptl(hi - 0x16),
            0x6E..=0xC5 => KitBlock::Keq(hi - 0x6E),
            _ => return None,
        };
        return Some(SysExTarget::Kit {
            track: (slot / 17) as u8,
            clip: (slot % 17) as u8,
            block,
            offset,
        });
    }

    None
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MidiRouterConfig {
    pub track_ch: [u8; NUM_TRACKS],
    pub control_ch: Option<u8>,
    pub control_rx: bool,
    pub rx_scatter: bool,
    pub rx_auto_ch: Option<u8>,
    pub rx_start_stop: bool,
    pub device_id: u8,
    pub model_id: u8,
}

impl Default for MidiRouterConfig {
    fn default() -> Self {
        Self {
            track_ch: [0, 1, 2, 3],
            control_ch: Some(15),
            control_rx: true,
            rx_scatter: true,
            rx_auto_ch: None,
            rx_start_stop: true,
            device_id: DEFAULT_DEVICE_ID,
            model_id: MODEL_ID_MC101,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RoutedAction {
    SynthCmd(C0Cmd),
    SelectClip { track: u8, clip: u8 },
    SelectScene { scene: u8 },
    ScatterPad { pad: u8, active: bool },
    MidiClock,
    TransportStart,
    TransportContinue,
    TransportStop,
}

#[derive(Clone, Debug, Default)]
pub struct MidiRouter {
    control_bank_lsb: u8,
}

impl MidiRouter {
    pub const fn new() -> Self {
        Self {
            control_bank_lsb: 0,
        }
    }

    pub fn route_msg(
        &mut self,
        cfg: &MidiRouterConfig,
        selected_track: u8,
        msg: MidiMsg,
        emit: &mut impl FnMut(RoutedAction),
    ) {
        match msg {
            MidiMsg::Clock => emit(RoutedAction::MidiClock),
            MidiMsg::Start if cfg.rx_start_stop => emit(RoutedAction::TransportStart),
            MidiMsg::Continue if cfg.rx_start_stop => emit(RoutedAction::TransportContinue),
            MidiMsg::Stop if cfg.rx_start_stop => emit(RoutedAction::TransportStop),
            MidiMsg::Start | MidiMsg::Continue | MidiMsg::Stop => {}
            MidiMsg::ActiveSensing | MidiMsg::SystemReset => {}
            _ => {
                let ch = match msg {
                    MidiMsg::NoteOff { ch, .. }
                    | MidiMsg::NoteOn { ch, .. }
                    | MidiMsg::PolyAftertouch { ch, .. }
                    | MidiMsg::ControlChange { ch, .. }
                    | MidiMsg::ProgramChange { ch, .. }
                    | MidiMsg::ChannelPressure { ch, .. }
                    | MidiMsg::PitchBend { ch, .. } => ch,
                    _ => return,
                };

                // Control Channel: Scatter pads (notes 60..=75) and Scene selection (PC).
                if cfg.control_ch == Some(ch) {
                    match msg {
                        MidiMsg::NoteOn { note, .. } if cfg.rx_scatter && (60..=75).contains(&note) => {
                            emit(RoutedAction::ScatterPad {
                                pad: note - 60,
                                active: true,
                            });
                        }
                        MidiMsg::NoteOff { note, .. } if cfg.rx_scatter && (60..=75).contains(&note) => {
                            emit(RoutedAction::ScatterPad {
                                pad: note - 60,
                                active: false,
                            });
                        }
                        MidiMsg::ControlChange { cc: 32, val, .. } if cfg.control_rx => {
                            self.control_bank_lsb = val & 0x07;
                        }
                        MidiMsg::ProgramChange { prog, .. } if cfg.control_rx => {
                            let scene = ((self.control_bank_lsb & 0x07) << 4) | (prog & 0x0F);
                            if scene < 128 {
                                emit(RoutedAction::SelectScene { scene });
                            }
                        }
                        _ => {}
                    }
                }

                // Track fan-out + Auto Channel (without double-triggering selected_track).
                for (t_idx, &tch) in cfg.track_ch.iter().enumerate() {
                    let t = t_idx as u8;
                    let matches_track = tch == ch;
                    let matches_auto = cfg.rx_auto_ch == Some(ch) && t == selected_track;
                    if !matches_track && !matches_auto {
                        continue;
                    }
                    match msg {
                        MidiMsg::NoteOn { note, vel, .. } => {
                            emit(RoutedAction::SynthCmd(C0Cmd::NoteOn {
                                track: t,
                                note,
                                velocity: vel,
                                detune_cents: 0,
                            }));
                        }
                        MidiMsg::NoteOff { note, vel, .. } => {
                            emit(RoutedAction::SynthCmd(C0Cmd::NoteOff {
                                track: t,
                                note,
                                velocity: vel,
                            }));
                        }
                        MidiMsg::PolyAftertouch { note, pressure, .. } => {
                            emit(RoutedAction::SynthCmd(C0Cmd::Aftertouch {
                                track: t,
                                note,
                                pressure,
                                poly: true,
                            }));
                        }
                        MidiMsg::ChannelPressure { pressure, .. } => {
                            emit(RoutedAction::SynthCmd(C0Cmd::Aftertouch {
                                track: t,
                                note: 0,
                                pressure,
                                poly: false,
                            }));
                        }
                        MidiMsg::PitchBend { value, .. } => {
                            emit(RoutedAction::SynthCmd(C0Cmd::PitchBend {
                                track: t,
                                bend: value as i32,
                            }));
                        }
                        MidiMsg::ControlChange { cc: 120 | 123, .. } => {
                            emit(RoutedAction::SynthCmd(C0Cmd::AllNotesOff {
                                track_mask: 1u32 << t,
                            }));
                        }
                        MidiMsg::ControlChange { cc, val, .. } => {
                            emit(RoutedAction::SynthCmd(C0Cmd::ControlChange {
                                track: t,
                                cc,
                                value: val,
                            }));
                        }
                        MidiMsg::ProgramChange { prog, .. } => {
                            if prog < 16 {
                                emit(RoutedAction::SelectClip {
                                    track: t,
                                    clip: prog,
                                });
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usb_midi_sysex_reassembly_and_realtime_interleave() {
        let mut rq1 = [0u8; 18];
        encode_rq1(
            0x10,
            MODEL_ID_MC101,
            [0x30, 0x00, 0x00, 0x00],
            [0x00, 0x00, 0x00, 0x10],
            &mut rq1,
        );
        let mut pkts = [[0u8; 4]; 8];
        let n = encode_sysex_to_usb_packets(&rq1, 0, &mut pkts);
        assert_eq!(n, 6);

        let mut col = SysExCollector::<280>::new();
        let mut got_len = 0;
        for (i, &p) in pkts[..n].iter().enumerate() {
            if i == 2 {
                // Interleave Clock mid-SysEx.
                assert_eq!(
                    col.feed_usb_packet([0x0F, 0xF8, 0, 0]),
                    UsbMidiEvent::Msg(MidiMsg::Clock)
                );
            }
            if let UsbMidiEvent::SysEx(l) = col.feed_usb_packet(p) {
                got_len = l;
            }
        }
        assert_eq!(got_len, 18);
        assert_eq!(col.as_slice(), &rq1);
        assert!(matches!(
            parse_roland_sysex(col.as_slice()),
            Ok(RolandSysEx::Rq1 {
                dev: 0x10,
                model: MODEL_ID_MC101,
                ..
            })
        ));
    }

    #[test]
    fn checksum_address_math_and_identity() {
        assert_eq!(
            unpack_7bit_u28([0x10, 0x00, 0x08, 0x00]),
            Some(0x0200_0400)
        );
        assert_eq!(relabel_reply_addr(0x0200_0400), [0x02, 0x00, 0x04, 0x00]);

        assert_eq!(
            decode_sysex_address([0x30, 0x66, 0x00, 0x00], 4),
            Some(SysExTarget::Tone {
                track: 3,
                clip: 0,
                block: ToneBlock::Cmn,
                offset: 0
            })
        );
        assert_eq!(
            decode_sysex_address([0x21, 0x08, 0x00, 0x00], 4),
            Some(SysExTarget::ClipSeq {
                track: 1,
                clip: 0,
                sub_block: 0,
                offset: 0
            })
        );
        assert_eq!(
            decode_sysex_address([0x30, 0x00, 0x31, 0x05], 4),
            Some(SysExTarget::Tone {
                track: 0,
                clip: 0,
                block: ToneBlock::Lfo(0),
                offset: 0x85
            })
        );

        assert_eq!(encode_nib4(500, 0), [0x00, 0x01, 0x0F, 0x04]);
        assert_eq!(decode_nib4([0x00, 0x01, 0x0F, 0x04], 0), Some(500));
        assert_eq!(encode_nib2(-100, 128), [0x01, 0x0C]);
        assert_eq!(encode_nib2(100, 128), [0x0E, 0x04]);
        assert_eq!(decode_nib4(encode_nib4(-20000, 32768), 32768), Some(-20000));

        let mut dt1 = [0u8; 32];
        let len = encode_dt1(
            0x10,
            MODEL_ID_MC101,
            [0x10, 0x00, 0x00, 0x10],
            &encode_nib4(12800, 0),
            &mut dt1,
        )
        .unwrap();
        assert!(matches!(
            parse_roland_sysex(&dt1[..len]),
            Ok(RolandSysEx::Dt1 { .. })
        ));
        dt1[len - 2] ^= 0x01;
        assert_eq!(parse_roland_sysex(&dt1[..len]), Err(SysExError::BadChecksum));

        let mut id = [0u8; 15];
        encode_identity_reply(0x10, &mut id);
        assert_eq!(
            id,
            [0xF0, 0x7E, 0x10, 0x06, 0x02, 0x41, 0x52, 0x03, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0xF7]
        );

        // Debug console tunnel
        let mut dbg = [0u8; 32];
        let dlen = encode_debug_sysex_reply(b"ver", &mut dbg).unwrap();
        assert_eq!(
            parse_roland_sysex(&dbg[..dlen]),
            Ok(RolandSysEx::DebugConsoleCmd(b"ver"))
        );
    }

    #[test]
    fn midi_router_fanout_auto_ch_and_scatter() {
        let mut cfg = MidiRouterConfig::default();
        cfg.track_ch = [0, 0, 2, 3]; // tracks 0 & 1 share ch 0
        cfg.rx_auto_ch = Some(0);
        let mut router = MidiRouter::new();
        let mut out = [RoutedAction::MidiClock; 8];
        let mut n = 0usize;

        router.route_msg(
            &cfg,
            0,
            MidiMsg::NoteOn {
                ch: 0,
                note: 60,
                vel: 100,
            },
            &mut |a| {
                out[n] = a;
                n += 1;
            },
        );
        // Should emit once for track 0 and once for track 1 (no duplicate on track 0).
        assert_eq!(n, 2);

        n = 0;
        router.route_msg(
            &cfg,
            0,
            MidiMsg::NoteOn {
                ch: 15,
                note: 60,
                vel: 127,
            },
            &mut |a| {
                out[n] = a;
                n += 1;
            },
        );
        assert_eq!(n, 1);
        assert_eq!(
            out[0],
            RoutedAction::ScatterPad {
                pad: 0,
                active: true
            }
        );
    }
}

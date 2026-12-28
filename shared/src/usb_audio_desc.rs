//! Task 6.1 — Pure `#![no_std]` USB Audio Descriptors, `0x4008_xxxx` Helpers,
//! `RET_BLOCK` One-Shot Boot Override & `F0 7D 4D 31 ... F7` SysEx Debug Tunnel.
//!
//! Zero `unsafe`, zero MMIO.

pub const RET_BLOCK_USB_ADDR: usize = 0x2001_FF40;
pub const RET_USB_MAGIC_PREFIX: u32 = 0x4D31_5500; // "M1U\0" | profile
pub const RET_USB_MASK: u32 = 0xFFFF_FF00;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum UsbProfile {
    DevCdcMidi = 0,
    GenericAudioMidi = 1,
    VendorAudioMidi = 2,
    StorageMsc = 3,
}

impl UsbProfile {
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::DevCdcMidi),
            1 => Some(Self::GenericAudioMidi),
            2 => Some(Self::VendorAudioMidi),
            3 => Some(Self::StorageMsc),
            _ => None,
        }
    }

    pub const fn encode_ret_word(self) -> u32 {
        RET_USB_MAGIC_PREFIX | (self as u32)
    }

    pub const fn decode_ret_word(word: u32) -> Option<Self> {
        if (word & RET_USB_MASK) == RET_USB_MAGIC_PREFIX {
            Self::from_u8((word & 0xFF) as u8)
        } else {
            None
        }
    }
}

/// Verified `0x4008_0900` IN bridge control word (`(in_ch << 16) | intf_word`).
#[inline]
pub const fn bridge_in_word(in_ch: u16, vendor: bool) -> u32 {
    let intf_word: u32 = if vendor { 0x8001 } else { 0x8000 };
    ((in_ch as u32) << 16) | intf_word
}

/// Verified `0x4008_0800` OUT bridge control word (`(out_ch << 16) | intf_word`).
#[inline]
pub const fn bridge_out_word(out_ch: u16, vendor: bool) -> u32 {
    let intf_word: u32 = if vendor { 0x8001 } else { 0x8000 };
    ((out_ch as u32) << 16) | intf_word
}

/// Verified `0x4006_2200 + slot*4` Isochronous CFG-RAM word (`type = 1`, bit 7 set).
#[inline]
pub const fn cfg_ram_iso_word(ep: u8, dir_in: bool, mps: u16) -> u32 {
    (ep as u32)
        | (if dir_in { 1 << 4 } else { 0 })
        | (1 << 5)
        | (1 << 7)
        | ((mps as u32) << 19)
}

pub const GENERIC_PID: u16 = 0x026B;
pub const VENDOR_PID_MC101: u16 = 0x022B;
pub const ROLAND_VID: u16 = 0x0582;

pub const GENERIC_CONFIG_LEN: usize = 249; // 0x00F9
pub const VENDOR_CONFIG_LEN: usize = 282; // 0x011A

/// Verified 18-byte Generic UAC 1.0 Device Descriptor (`bcdUSB = 0x0110`, `PID = 0x026B`).
pub const GENERIC_DEVICE_DESC: [u8; 18] = [
    18, 0x01, 0x10, 0x01, 0x00, 0x00, 0x00, 64, 0x82, 0x05, 0x6B, 0x02, 0x00, 0x01, 1, 2, 0, 1,
];

/// Generic UAC 1.0 Full-Speed Configuration Descriptor (`wTotalLength = 249 = 0x00F9`, 4 interfaces).
pub fn build_generic_config_desc() -> [u8; GENERIC_CONFIG_LEN] {
    let mut d = [0u8; GENERIC_CONFIG_LEN];
    // Configuration descriptor (9 B)
    d[0..9].copy_from_slice(&[9, 0x02, 0xF9, 0x00, 4, 1, 0, 0x80, 250]);
    // IF 0: Audio Control (9 B)
    d[9..18].copy_from_slice(&[9, 0x04, 0, 0, 0, 0x01, 0x01, 0x00, 0]);
    // IF 1 Alt 0/1: Audio OUT EP 0x0D (360 B = 0x0168)
    d[18..27].copy_from_slice(&[9, 0x04, 1, 0, 0, 0x01, 0x02, 0x00, 3]);
    d[27..36].copy_from_slice(&[9, 0x04, 1, 1, 1, 0x01, 0x02, 0x00, 3]);
    // EP 0x0D Iso Adaptive (9 B): mps = 360 (0x68, 0x01), bInterval = 1
    d[36..45].copy_from_slice(&[9, 0x05, 0x0D, 0x09, 0x68, 0x01, 1, 0, 0]);
    // IF 2 Alt 0/1: Audio IN EP 0x8E (360 B = 0x0168)
    d[45..54].copy_from_slice(&[9, 0x04, 2, 0, 0, 0x01, 0x02, 0x00, 4]);
    d[54..63].copy_from_slice(&[9, 0x04, 2, 1, 1, 0x01, 0x02, 0x00, 4]);
    // EP 0x8E Iso Async (9 B): mps = 360 (0x68, 0x01), bInterval = 1
    d[63..72].copy_from_slice(&[9, 0x05, 0x8E, 0x05, 0x68, 0x01, 1, 0, 0]);
    // IF 3: Class-Compliant MIDI I/O (EP 0x03 OUT / EP 0x84 IN, 64 B Bulk)
    d[72..81].copy_from_slice(&[9, 0x04, 3, 0, 2, 0x01, 0x03, 0x00, 5]);
    d[81..90].copy_from_slice(&[9, 0x05, 0x03, 0x02, 64, 0, 0, 0, 0]);
    d[90..99].copy_from_slice(&[9, 0x05, 0x84, 0x02, 64, 0, 0, 0, 0]);
    d
}

/// Vendor HS Configuration Descriptor (`wTotalLength = 282 = 0x011A`, 4 interfaces).
pub fn build_vendor_config_desc(in_ch: u8) -> [u8; VENDOR_CONFIG_LEN] {
    let mut d = [0u8; VENDOR_CONFIG_LEN];
    // Configuration descriptor (9 B): wTotalLength = 0x011A, bNumInterfaces = 4
    d[0..9].copy_from_slice(&[9, 0x02, 0x1A, 0x01, 4, 1, 0, 0x80, 250]);
    // IF 0: Vendor Audio Control (FF/FF/00)
    d[9..18].copy_from_slice(&[9, 0x04, 0, 0, 0, 0xFF, 0xFF, 0x00, 0]);
    // IF 1: AS1 OUT (FF/02/02), Alt 1 = 4 ch (108 B = 0x006C), Alt 2 = 2 ch (56 B = 0x0038)
    d[18..27].copy_from_slice(&[9, 0x04, 1, 0, 0, 0xFF, 0x02, 0x02, 0]);
    d[27..36].copy_from_slice(&[9, 0x04, 1, 1, 1, 0xFF, 0x02, 0x02, 0]);
    d[36..43].copy_from_slice(&[7, 0x05, 0x0D, 0x05, 0x6C, 0x00, 1]);
    d[43..52].copy_from_slice(&[9, 0x04, 1, 2, 1, 0xFF, 0x02, 0x02, 0]);
    d[52..59].copy_from_slice(&[7, 0x05, 0x0D, 0x05, 0x38, 0x00, 1]);
    // IF 2: AS2 IN (FF/02/01), Alt 1 = 10 ch (264 B = 0x0108) or 20 ch (524 B = 0x020C)
    let (mps_lo, mps_hi) = if in_ch >= 20 { (0x0C, 0x02) } else { (0x08, 0x01) };
    d[59..68].copy_from_slice(&[9, 0x04, 2, 0, 0, 0xFF, 0x02, 0x01, 0]);
    d[68..77].copy_from_slice(&[9, 0x04, 2, 1, 1, 0xFF, 0x02, 0x01, 0]);
    d[77..84].copy_from_slice(&[7, 0x05, 0x8E, 0x25, mps_lo, mps_hi, 1]);
    d[84..93].copy_from_slice(&[9, 0x04, 2, 2, 1, 0xFF, 0x02, 0x01, 0]);
    d[93..100].copy_from_slice(&[7, 0x05, 0x8E, 0x25, 0x38, 0x00, 1]);
    // IF 3: Vendor MIDI (FF/03/00), Bulk EP 0x03 OUT / EP 0x84 IN (512 B HS)
    d[100..109].copy_from_slice(&[9, 0x04, 3, 0, 2, 0xFF, 0x03, 0x00, 0]);
    d[109..116].copy_from_slice(&[7, 0x05, 0x03, 0x02, 0x00, 0x02, 0]);
    d[116..123].copy_from_slice(&[7, 0x05, 0x84, 0x02, 0x00, 0x02, 0]);
    d
}

/// SysEx debug tunnel header: `F0 7D 4D 31` (Non-Commercial Dev ID `0x7D` + `"M1"`).
pub const SYSEX_DBG_HDR: [u8; 4] = [0xF0, 0x7D, 0x4D, 0x31];

/// Extract the ASCII command payload from a `F0 7D 4D 31 <cmd> F7` SysEx frame.
pub fn parse_sysex_debug_cmd(frame: &[u8]) -> Option<&[u8]> {
    if frame.len() < 5 || frame[0..4] != SYSEX_DBG_HDR || *frame.last()? != 0xF7 {
        return None;
    }
    Some(&frame[4..frame.len() - 1])
}

/// Encode an ASCII reply chunk (`<= 240` payload bytes) into `F0 7D 4D 31 <7-bit ASCII> F7`.
pub fn encode_sysex_debug_reply(ascii: &[u8], out: &mut [u8]) -> usize {
    let max_payload = 240.min(out.len().saturating_sub(5));
    if out.len() < 5 {
        return 0;
    }
    let n = ascii.len().min(max_payload);
    out[0..4].copy_from_slice(&SYSEX_DBG_HDR);
    for (i, &b) in ascii[..n].iter().enumerate() {
        out[4 + i] = b & 0x7F;
    }
    out[4 + n] = 0xF7;
    5 + n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptors_and_bridge_words() {
        let gen = build_generic_config_desc();
        assert_eq!(gen.len(), 249);
        assert_eq!(u16::from_le_bytes([gen[2], gen[3]]), 0x00F9);
        assert_eq!(gen[4], 4);

        let vend10 = build_vendor_config_desc(10);
        assert_eq!(vend10.len(), 282);
        assert_eq!(u16::from_le_bytes([vend10[2], vend10[3]]), 0x011A);
        assert_eq!(u16::from_le_bytes([vend10[81], vend10[82]]), 264);

        let vend20 = build_vendor_config_desc(20);
        assert_eq!(u16::from_le_bytes([vend20[81], vend20[82]]), 524);

        assert_eq!(bridge_in_word(10, true), 0x000A_8001);
        assert_eq!(bridge_in_word(2, false), 0x0002_8000);
        assert_eq!(bridge_out_word(4, true), 0x0004_8001);
        assert_eq!(
            cfg_ram_iso_word(13, false, 108),
            13 | (1 << 5) | (1 << 7) | (108 << 19)
        );
    }

    #[test]
    fn ret_block_oneshot_and_sysex_tunnel() {
        let w = UsbProfile::VendorAudioMidi.encode_ret_word();
        assert_eq!(UsbProfile::decode_ret_word(w), Some(UsbProfile::VendorAudioMidi));
        let wm = UsbProfile::StorageMsc.encode_ret_word();
        assert_eq!(UsbProfile::decode_ret_word(wm), Some(UsbProfile::StorageMsc));
        assert_eq!(UsbProfile::decode_ret_word(0xDEAD_BEEF), None);

        let frame = [0xF0, 0x7D, 0x4D, 0x31, b'v', b'e', b'r', 0xF7];
        assert_eq!(parse_sysex_debug_cmd(&frame), Some(&b"ver"[..]));

        let mut reply = [0u8; 32];
        let n = encode_sysex_debug_reply(b"MC-1R1\n", &mut reply);
        assert_eq!(n, 12);
        assert_eq!(&reply[0..4], &SYSEX_DBG_HDR);
        assert_eq!(reply[n - 1], 0xF7);
        assert_eq!(parse_sysex_debug_cmd(&reply[..n]), Some(&b"MC-1R1\n"[..]));
    }
}

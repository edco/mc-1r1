//! Task 6.1 — Hardware USB Audio Bridge (`0x4008_0800`/`0x4008_0900`),
//! One-Shot `RET_BLOCK` Profile Override & `embassy_usb::Handler`.

#![allow(dead_code)]

use core::ptr::{read_volatile, write_volatile};
use embassy_usb::Handler;
use mc1r1_shared::ipc::dsb;
use mc1r1_shared::usb_audio_desc::{
    bridge_in_word, bridge_out_word, UsbProfile, RET_BLOCK_USB_ADDR,
};

#[inline(always)]
unsafe fn wr32(addr: usize, val: u32) {
    write_volatile(addr as *mut u32, val);
}

#[inline(always)]
unsafe fn rd32(addr: usize) -> u32 {
    read_volatile(addr as *const u32)
}

/// Read and immediately clear the one-shot `RET_BLOCK` (`0x2001_FF00`) USB profile override.
/// Always defaults to `UsbProfile::DevCdcMidi` if absent/invalid so `ttyACM0` is never locked out.
pub unsafe fn consume_oneshot_usb_profile() -> UsbProfile {
    let raw = rd32(RET_BLOCK_USB_ADDR);
    wr32(RET_BLOCK_USB_ADDR, 0);
    dsb();
    UsbProfile::decode_ret_word(raw).unwrap_or(UsbProfile::DevCdcMidi)
}

/// Arm a single-boot USB profile override in `RET_BLOCK` (`0x2001_FF00`) before soft reboot.
pub unsafe fn arm_oneshot_usb_profile(profile: UsbProfile) {
    wr32(RET_BLOCK_USB_ADDR, profile.encode_ret_word());
    dsb();
}

/// Hardware `0x4008_xxxx` USB Audio bridge controller (`SendDspCmdA/B` + `SendDspRateCmd`).
pub struct UsbAudioBridge {
    pub profile: UsbProfile,
    pub out_alt: u8,
    pub in_alt: u8,
}

impl UsbAudioBridge {
    pub const fn new(profile: UsbProfile) -> Self {
        Self {
            profile,
            out_alt: 0,
            in_alt: 0,
        }
    }

    /// Configure `0x4008_xxxx` on `SET_CONFIGURATION` (`configured == true/false`).
    pub unsafe fn on_set_config(&mut self, high_speed: bool, configured: bool) {
        if !configured {
            wr32(0x4301_0080, 0); // bitband 0x4008_0804 bit 0 = 0
            wr32(0x4301_2080, 0); // bitband 0x4008_0904 bit 0 = 0
            wr32(0x4300_7008, 0); // ClearDspRunFlag (0x4008_0380 bit 2 = 0)
            dsb();
            return;
        }
        let clk = rd32(0x4002_6030);
        let rate_word = if high_speed {
            ((clk.saturating_mul(9)) / 10_000) | 0x8000_0000
        } else {
            ((clk << 2) / 40_000) | 0x8000_0000
        };
        wr32(0x4008_0210, rate_word);
        wr32(0x4008_0388, 4);
        wr32(0x4300_7008, 1); // Set bridge run bit
        dsb();
    }

    /// Arm or disarm `AS1` OUT (`iface == 1`) or `AS2` IN (`iface == 2`) on `SET_INTERFACE`.
    pub unsafe fn on_set_interface(&mut self, iface: u8, alt: u8) {
        let vendor = self.profile == UsbProfile::VendorAudioMidi;
        if iface == 1 {
            self.out_alt = alt;
            if alt == 0 {
                wr32(0x4301_0080, 0);
            } else {
                let ch = if vendor && alt == 1 { 4 } else { 2 };
                let burst = if vendor { 0x0030 } else { 0x0100 };
                wr32(0x4008_0114, 0x80);
                wr32(0x4008_0810, burst);
                wr32(0x4008_0800, bridge_out_word(ch, vendor));
                wr32(0x4301_0080, 1);
            }
        } else if iface == 2 {
            self.in_alt = alt;
            if alt == 0 {
                wr32(0x4301_2080, 0);
            } else {
                let ch = if vendor && alt == 1 { 10 } else { 2 };
                wr32(0x4008_0110, 0x81);
                wr32(0x4008_0910, 0x02);
                wr32(0x4008_0914, 0xFF);
                wr32(0x4008_0900, bridge_in_word(ch, vendor));
                wr32(0x4301_2080, 1);
            }
        }
        dsb();
    }
}

pub struct UsbAudioHandler {
    pub bridge: UsbAudioBridge,
}

impl UsbAudioHandler {
    pub const fn new(profile: UsbProfile) -> Self {
        Self {
            bridge: UsbAudioBridge::new(profile),
        }
    }
}

impl Handler for UsbAudioHandler {
    fn configured(&mut self, configured: bool) {
        unsafe {
            self.bridge
                .on_set_config(crate::usb::is_high_speed(), configured);
        }
    }

    fn set_alternate_setting(&mut self, iface: embassy_usb::types::InterfaceNumber, alternate_setting: u8) {
        unsafe {
            self.bridge.on_set_interface(iface.0, alternate_setting);
        }
    }
}

//! USB-serial debug console protocol (pure, host-testable — PLAN §8 law 7(c)).
//!
//! The debug cycle this serves: stream a firmware container onto the SD
//! card (the paths `mc-101-boot` reads: `/firmware/firmware.ini`,
//! `/firmware/mc1r1/mc1r1-0.bin`, `/firmware/mc1r1/mc1r1-1.bin` —
//! `mc-101-boot/shared/src/firmware_cfg.rs`), reboot into it over serial,
//! and watch live logs. Commands are ASCII lines on the CDC-ACM console;
//! image payloads stream as binary frames.

use core::fmt::Write;

/// CRC-32 (IEEE 802.3, reflected, init `0xFFFF_FFFF`, final xor) — the
/// update-container footer checksum family (`crc32.rs` on-core table;
/// bitwise form kept here pure for host tests).
#[inline]
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

/// Incremental CRC-32 accumulator (streaming frames).
#[derive(Debug, Clone, Copy)]
pub struct Crc32(u32);

impl Crc32 {
    pub const fn new() -> Self {
        Self(0xFFFF_FFFF)
    }
    pub fn update(&mut self, data: &[u8]) {
        for &b in data {
            let mut c = self.0 ^ b as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
            }
            self.0 = c;
        }
    }
    pub const fn finish(self) -> u32 {
        !self.0
    }
}

/// A parsed console command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cmd<'a> {
    /// `help`
    Help,
    /// `reboot` — software reset (SCB AIRCR SYSRESETREQ).
    Reboot,
    /// `msc on|off` — hand the SD card to/from USB mass storage.
    Msc(bool),
    /// `ver` — firmware + build identity.
    Ver,
    /// `log on|off` — live log streaming.
    Log(bool),
    /// `ls` — list `/firmware` + `/firmware/mc1r1`.
    Ls,
    /// `send <path> <len> <crc32-hex>` — begin a streamed file write.
    Send { path: &'a str, len: u32, crc: u32 },
    /// `mem <addr-hex> <words>` — peek MMIO/SRAM words (probe sessions).
    Peek { addr: u32, words: u32 },
    /// `poke <addr-hex> <val-hex>` — write one word (POSTCARD stage 1;
    /// the device enforces a range allowlist + word alignment).
    Poke { addr: u32, val: u32 },
    /// `panic` — deliberately panic (exercises the #848 retained dump).
    Panic,
    /// `dump` — print the retained panic record.
    Dump,
    /// `poweroff` — SCI soft power-off (#849: the only full-boot
    /// reboot; the panel button powers back on).
    Poweroff,
    /// `bootrom` — jump to the mask Boot ROM reset handler (#851: the
    /// ROM re-runs the full chain — flash header, App0/mc-101-boot
    /// reload into ITCM, core reset — closing the remote deploy loop).
    Bootrom,
    /// `wdtreset` — watchdog-underflow full-chip reset (#853: Synergy
    /// lineage; WDT reset asserts RESB = the true hardware reset).
    Wdtreset,
    /// `flash [path]` — self-reload (#852): stream + verify the C0A
    /// container from the card into SDRAM staging, relocate over the
    /// live image from an ITCM stub, jump (mc-101-boot handoff law).
    /// Default path: `/firmware/mc1r1/MC1R1.C0A`.
    Flash { path: Option<&'a str> },
    /// `c1flash [path]` — hands-free Core 1 deploy (#862): stage the
    /// C1A payload from the card and post the relocation record.
    C1Flash { path: Option<&'a str> },
    /// Unrecognized line.
    Unknown,
}

/// Parse one console line (CR/LF stripped by the reader).
pub fn parse_line(line: &str) -> Cmd<'_> {
    let mut it = line.split_ascii_whitespace();
    match it.next() {
        Some("help") => Cmd::Help,
        Some("reboot") => Cmd::Reboot,
        Some("msc") => match it.next() {
            Some("on") => Cmd::Msc(true),
            Some("off") => Cmd::Msc(false),
            _ => Cmd::Unknown,
        },
        Some("ver") => Cmd::Ver,
        Some("log") => match it.next() {
            Some("on") => Cmd::Log(true),
            Some("off") => Cmd::Log(false),
            _ => Cmd::Unknown,
        },
        Some("ls") => Cmd::Ls,
        Some("send") => {
            let (Some(path), Some(len), Some(crc)) = (it.next(), it.next(), it.next()) else {
                return Cmd::Unknown;
            };
            let (Some(len), Some(crc)) = (len.parse::<u32>().ok(), u32::from_str_radix(crc, 16).ok())
            else {
                return Cmd::Unknown;
            };
            if it.next().is_some() || !path.starts_with('/') || path.len() > 100 || len == 0 {
                return Cmd::Unknown;
            }
            Cmd::Send { path, len, crc }
        }
        Some("peek") => {
            let (Some(addr), Some(words)) = (it.next(), it.next()) else { return Cmd::Unknown };
            let (Ok(addr), Ok(words)) = (u32::from_str_radix(addr, 16), words.parse::<u32>()) else {
                return Cmd::Unknown;
            };
            if it.next().is_some() || words == 0 || words > 64 {
                return Cmd::Unknown;
            }
            Cmd::Peek { addr, words }
        }
        Some("poke") => {
            let (Some(addr), Some(val)) = (it.next(), it.next()) else { return Cmd::Unknown };
            let (Ok(addr), Ok(val)) =
                (u32::from_str_radix(addr, 16), u32::from_str_radix(val, 16))
            else {
                return Cmd::Unknown;
            };
            if it.next().is_some() {
                return Cmd::Unknown;
            }
            Cmd::Poke { addr, val }
        }
        Some("panic") => {
            if it.next().is_some() {
                return Cmd::Unknown;
            }
            Cmd::Panic
        }
        Some("dump") => {
            if it.next().is_some() {
                return Cmd::Unknown;
            }
            Cmd::Dump
        }
        Some("poweroff") => {
            if it.next().is_some() {
                return Cmd::Unknown;
            }
            Cmd::Poweroff
        }
        Some("bootrom") => {
            if it.next().is_some() {
                return Cmd::Unknown;
            }
            Cmd::Bootrom
        }
        Some("wdtreset") => {
            if it.next().is_some() {
                return Cmd::Unknown;
            }
            Cmd::Wdtreset
        }
        Some("flash") => {
            match it.next() {
                None => Cmd::Flash { path: None },
                Some(p) => {
                    if !p.starts_with('/') {
                        return Cmd::Unknown;
                    }
                    if it.next().is_some() {
                        return Cmd::Unknown;
                    }
                    Cmd::Flash { path: Some(p) }
                }
            }
        }
        Some("c1flash") => {
            match it.next() {
                None => Cmd::C1Flash { path: None },
                Some(p) => {
                    if !p.starts_with('/') {
                        return Cmd::Unknown;
                    }
                    if it.next().is_some() {
                        return Cmd::Unknown;
                    }
                    Cmd::C1Flash { path: Some(p) }
                }
            }
        }
        _ => Cmd::Unknown,
    }
}

/// Render the `help` banner.
pub fn help_text<W: Write>(w: &mut W) {
    let _ = w.write_str(
        "help|reboot|msc on|off|ver|log on|off|ls\n\
         send <path> <len> <crc32hex> [frames]\n\
         peek <addr-hex> <words>\n\
         poke <addr-hex> <val-hex>\n\
         panic | dump | poweroff | bootrom | wdtreset\n\
         flash [path] | c1flash [path]\n",
    );
}

// ---- Image streaming frames ------------------------------------------------

/// Frame header size: `offset` u32 LE + `len` u32 LE.
pub const FRAME_HDR: usize = 8;
/// Terminator frame: `offset = 0, len = 0xFFFF_FFFF`.
pub const FRAME_END: u32 = 0xFFFF_FFFF;
/// Max frame payload (keeps the CDC read buffer small and bounded).
pub const FRAME_MAX: u32 = 4096;

/// A decoded stream frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Frame {
    Data { offset: u32, len: u32 },
    End,
    /// Malformed: len > FRAME_MAX, or offset+len overflows the expected
    /// file length.
    Bad,
}

/// Decode a frame header; `expect_len` bounds the total file.
pub fn frame_decode(hdr: [u8; FRAME_HDR], expect_len: u32) -> Frame {
    let offset = u32::from_le_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]);
    let len = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]);
    if len == FRAME_END && offset == 0 {
        Frame::End
    } else if len > FRAME_MAX || offset.checked_add(len).is_none_or(|e| e > expect_len) {
        Frame::Bad
    } else {
        Frame::Data { offset, len }
    }
}

/// Encode a data frame header (host-side helper for tests/tools).
pub fn frame_encode(offset: u32, len: u32) -> [u8; FRAME_HDR] {
    let mut h = [0u8; FRAME_HDR];
    h[0..4].copy_from_slice(&offset.to_le_bytes());
    h[4..8].copy_from_slice(&len.to_le_bytes());
    h
}

/// Console reply line builders (bounded writes).
pub fn reply_ok<W: Write>(w: &mut W) {
    let _ = w.write_str("OK\n");
}
pub fn reply_err<W: Write>(w: &mut W, what: &str) {
    let _ = write!(w, "ERR {}\n", what);
}
pub fn reply_data_req<W: Write>(w: &mut W, offset: u32) {
    let _ = write!(w, "DATA {}\n", offset);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_known_vectors() {
        // Standard IEEE CRC-32 vectors.
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0x0000_0000);
        let mut acc = Crc32::new();
        acc.update(b"1234");
        acc.update(b"56789");
        assert_eq!(acc.finish(), 0xCBF4_3926);
    }

    #[test]
    fn parse_commands() {
        assert_eq!(parse_line("help"), Cmd::Help);
        assert_eq!(parse_line("reboot"), Cmd::Reboot);
        assert_eq!(parse_line("msc on"), Cmd::Msc(true));
        assert_eq!(parse_line("msc off"), Cmd::Msc(false));
        assert_eq!(parse_line("log on"), Cmd::Log(true));
        assert_eq!(parse_line("ls"), Cmd::Ls);
        assert_eq!(parse_line("ver"), Cmd::Ver);
        assert_eq!(parse_line("msc sideways"), Cmd::Unknown);
        assert_eq!(parse_line("nonsense"), Cmd::Unknown);
    }

    #[test]
    fn parse_send() {
        let line = "send /firmware/mc1r1/mc1r1-0.bin 4194144 2CC02E82";
        assert_eq!(
            parse_line(line),
            Cmd::Send { path: "/firmware/mc1r1/mc1r1-0.bin", len: 4194144, crc: 0x2CC0_2E82 }
        );
        // Reject: relative path, trailing junk, zero len, bad hex.
        assert_eq!(parse_line("send rel/path 10 AB"), Cmd::Unknown);
        assert_eq!(parse_line("send /p 10 AB extra"), Cmd::Unknown);
        assert_eq!(parse_line("send /p 0 AB"), Cmd::Unknown);
        assert_eq!(parse_line("send /p xyz AB"), Cmd::Unknown);
        assert_eq!(parse_line("send /p 10"), Cmd::Unknown);
        // LFN is legal (#840): 12-char base like the vendor's own names.
        assert_eq!(
            parse_line("send /firmware/mc1r1/RPG69_C0A_up.bin 68480 ABBACABB"),
            Cmd::Send { path: "/firmware/mc1r1/RPG69_C0A_up.bin", len: 68480, crc: 0xABBACABB }
        );
    }

    #[test]
    fn parse_peek() {
        assert_eq!(parse_line("peek 40059000 4"), Cmd::Peek { addr: 0x4005_9000, words: 4 });
        assert_eq!(parse_line("peek 200800d8 1"), Cmd::Peek { addr: 0x2008_00D8, words: 1 });
        assert_eq!(parse_line("peek f 0"), Cmd::Unknown);
        assert_eq!(parse_line("peek f 65"), Cmd::Unknown);
    }

    #[test]
    fn parse_poke() {
        assert_eq!(
            parse_line("poke 2001fff0 52455354"),
            Cmd::Poke { addr: 0x2001_FFF0, val: 0x5245_5354 }
        );
        assert_eq!(
            parse_line("poke e000ed0c fa050005"),
            Cmd::Poke { addr: 0xE000_ED0C, val: 0xFA05_0005 }
        );
        assert_eq!(parse_line("poke 2001fff0"), Cmd::Unknown);
        assert_eq!(parse_line("poke 2001fff0 zz"), Cmd::Unknown);
        assert_eq!(parse_line("poke 2001fff0 1 extra"), Cmd::Unknown);
    }

    #[test]
    fn parse_panic_dump() {
        assert_eq!(parse_line("panic"), Cmd::Panic);
        assert_eq!(parse_line("dump"), Cmd::Dump);
        assert_eq!(parse_line("panic now"), Cmd::Unknown);
        assert_eq!(parse_line("dump all"), Cmd::Unknown);
        assert_eq!(parse_line("poweroff"), Cmd::Poweroff);
        assert_eq!(parse_line("poweroff now"), Cmd::Unknown);
        assert_eq!(parse_line("bootrom"), Cmd::Bootrom);
        assert_eq!(parse_line("bootrom now"), Cmd::Unknown);
        assert_eq!(parse_line("wdtreset"), Cmd::Wdtreset);
        assert_eq!(parse_line("wdtreset now"), Cmd::Unknown);
    }

    #[test]
    fn parse_flash() {
        assert_eq!(parse_line("flash"), Cmd::Flash { path: None });
        assert_eq!(parse_line("c1flash"), Cmd::C1Flash { path: None });
        assert_eq!(
            parse_line("c1flash /firmware/mc1r1/MC1R1.C1A"),
            Cmd::C1Flash {
                path: Some("/firmware/mc1r1/MC1R1.C1A")
            }
        );
        assert_eq!(parse_line("c1flash x"), Cmd::Unknown);
        assert_eq!(
            parse_line("flash /firmware/mc1r1/MC1R1.C0A"),
            Cmd::Flash { path: Some("/firmware/mc1r1/MC1R1.C0A") }
        );
        assert_eq!(parse_line("flash relative/path"), Cmd::Unknown);
        assert_eq!(parse_line("flash /a/b extra"), Cmd::Unknown);
    }

    #[test]
    fn frames() {
        assert_eq!(frame_decode(frame_encode(0, FRAME_END), 100), Frame::End);
        assert_eq!(frame_decode(frame_encode(64, 32), 100), Frame::Data { offset: 64, len: 32 });
        // Overrun past the declared file length, oversized, and END-with-offset.
        assert_eq!(frame_decode(frame_encode(80, 32), 100), Frame::Bad);
        assert_eq!(frame_decode(frame_encode(0, FRAME_MAX + 1), 1_000_000_000), Frame::Bad);
        assert_eq!(frame_decode(frame_encode(9, FRAME_END), 100), Frame::Bad);
    }
}

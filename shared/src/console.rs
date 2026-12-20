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

// ---- Per-core build tags (console `ver`, peek-readable) ---------------------
//
// Core 1 stamps its own git sha at boot into inert SARAM
// (`ARENA_CORE1_SHA` = magic "MC1R", `ARENA_CORE1_SHA+4` = packed
// sha word; see `core1/src/wet_tasking.rs`), and the Core 0 console
// `ver` PEEKS it live — Core 0 never bakes Core 1's sha, so a
// Core1-only rebuild moves `core1 sha` while `core0 sha` stays put.
// The harness can also `peek 20088f04 3` directly.

/// Magic word published beside Core 1's sha word ("MC1R"); the
/// console prints `mc1r ok` only when the word matches (Core 1 has
/// booted the wet-tasking module).
pub const CORE1_SHA_MAGIC: u32 = 0x4D43_3152;

/// Pack a short git sha (all hex, ≤ 7 chars, as `git rev-parse
/// --short` emits) into the 28-bit sha word; `sha32_hex` decodes it
/// back. Returns `None` for non-hex tokens (e.g. the `nogit`
/// no-repo build fallback) or shas that cannot round-trip.
pub fn sha32_pack(sha: &str) -> Option<u32> {
    if sha.is_empty() || sha.len() > 7 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(sha, 16).ok()
}

/// Render a packed sha word as 7 lowercase hex chars into `buf`
/// (no_std, no allocation). Always returns a 7-char `&str` slice.
pub fn sha32_hex(word: u32, buf: &mut [u8; 7]) -> &str {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut w = word;
    for i in (0..7).rev() {
        buf[i] = HEX[(w & 0xF) as usize];
        w >>= 4;
    }
    core::str::from_utf8(buf).unwrap_or("???????")
}

/// Sub-commands for `led` debug CLI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LedCmd {
    Ch { ch: u8, mode: u8, val: u8 },
    Pad { pad: u8, mode: u8, r: u8, g: u8, b: u8 },
    Fader { fader: u8, mode: u8, r: u8, g: u8, b: u8 },
    Bright(u8),
    Off,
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
    /// `poweroff` — SCI soft power-off (cuts panel power; panel button powers on).
    Poweroff,
    /// `ping [cookie-hex]` — send `C0Cmd::Ping` to Core 1 over Window B and await `CmdAck` on Window A.
    Ping { cookie: u32 },
    /// `tone <freq-hz|off>` — toggle Stage 5a/5b Core 1 test tone via `C0Cmd::SetTestTone`.
    Tone { enable: bool, freq_hz: u32 },
    /// `led <ch|pad|fader|bright|off> ...` — direct Sub-CPU LED test command.
    Led(LedCmd),
    /// `dspprobe <read_off_hex> <read_words_dec> <hex_words...>` — run a DSP4 probe via Core 1.
    DspProbe {
        read_off: u16,
        read_words: u8,
        hex_words: &'a str,
    },
    /// `dspload <dsp 0..6> <byte_len> <crc32_hex> [zero|stage] [@word_off_hex]` — stream full-size DSP microcode
    /// (up to 65,536 bytes = 32,768 halfwords, big-endian halfwords) into SDRAM staging (and PRG RAM unless `stage`).
    /// `@word_off_hex` (default 0) selects the slot-offset task load: PRG RAM
    /// `[word_off, ...)` only — word 0, the chan maps, and the rest of the slot
    /// are left untouched (WET_OBS_PHASE0_MEMO §4).
    DspLoad {
        chan: u8,
        len: u32,
        crc: u32,
        zero_dt: bool,
        stage_only: bool,
        word_off: u16,
    },
    /// `dsprun <dsp 0..6> <samples 0..65535> [keep]` — step DSP `chan` for exact `samples`
    /// 44.1 kHz ticks (halted afterwards unless `keep` is specified).
    DspRun {
        chan: u8,
        samples: u16,
        leave_running: bool,
    },
    /// `dspcapture <dsp 0..6> <prog_words> <req_byte_len> <crc32_hex>` — stream a real-time
    /// 44.1 kHz multi-sample capture request and read back `samples x n_out` RAW words.
    DspCapture {
        chan: u8,
        prog_words: u16,
        req_len: u32,
        crc: u32,
    },
    /// `dspslotctl <dsp 0..6> <reg_off 310|318|004> <word_hex>` — write one word to the slot
    /// scheduler's `+0x310` (run/connect) / `+0x318` (task mask) register THROUGH Core 1,
    /// validated against the vendor `SetExeMode`/`SetDspFlag` gates (see `C0Cmd::DspSlotCtl`).
    /// `004` = global sys flag word (chan 6 only; `DspFlagOrStore` mirror, see core1).
    DspSlotCtl {
        chan: u8,
        reg_off: u16,
        word: u32,
    },
    /// `dspbringup <dsp 0..6>` — vendor scan-engine lane bring-up
    /// (`FUN_6103293E`, `WET_TASKREG_SPEC.md` §7): fill the lane-config
    /// region + secondary block with the vendor patterns, halt word written
    /// (see `C0Cmd::DspBringup`).
    DspBringup {
        chan: u8,
    },
    /// `dspscanpin <dsp 0..6> <reg_off 310|318|004> <word_hex> on|off` — pin a
    /// slot-scheduler control word: Core 1 RE-PUBLISHES `ctl_base + reg_off =
    /// word` every 1 ms tick while on (scan hardware re-publishes its idle
    /// state, so live connect must be frame-rate sustained; see
    /// `C0Cmd::DspScanPin`, `WET_TASKREG_SPEC.md` §10). Same vendor gates
    /// as `dspslotctl`.
    DspScanPin {
        chan: u8,
        reg_off: u16,
        word: u32,
        on: bool,
    },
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
        Some("dspprobe") => {
            let (Some(off_s), Some(cnt_s)) = (it.next(), it.next()) else {
                return Cmd::Unknown;
            };
            let (Ok(read_off), Ok(read_words)) =
                (u16::from_str_radix(off_s, 16), cnt_s.parse::<u8>())
            else {
                return Cmd::Unknown;
            };
            let end_off = (cnt_s.as_ptr() as usize) - (line.as_ptr() as usize) + cnt_s.len();
            let rest = line[end_off..].trim();
            if rest.is_empty() || read_words == 0 || read_words > 32 {
                return Cmd::Unknown;
            }
            Cmd::DspProbe {
                read_off,
                read_words,
                hex_words: rest,
            }
        }
        Some("dspload") => {
            let (Some(ch_s), Some(len_s), Some(crc_s)) = (it.next(), it.next(), it.next()) else {
                return Cmd::Unknown;
            };
            let (Ok(chan), Ok(len), Ok(crc)) = (
                ch_s.parse::<u8>(),
                len_s.parse::<u32>(),
                u32::from_str_radix(crc_s, 16),
            ) else {
                return Cmd::Unknown;
            };
            let mut zero_dt = false;
            let mut stage_only = false;
            let mut word_off = 0u16;
            loop {
                match it.next() {
                    None => break,
                    Some("zero") => zero_dt = true,
                    Some("stage") => stage_only = true,
                    Some(off) => match off.strip_prefix('@') {
                        Some(h) => match u16::from_str_radix(h, 16) {
                            Ok(v) => word_off = v,
                            Err(_) => return Cmd::Unknown,
                        },
                        None => return Cmd::Unknown,
                    },
                }
            }
            if chan >= crate::dspprobe::NUM_DSP_CORES as u8
                || len == 0
                || (len & 1) != 0
                || (len as usize) > crate::dspprobe::MAX_SEG_BYTES
                || (zero_dt && stage_only)
                || (word_off != 0 && (stage_only || zero_dt))
            {
                // `@off` is a complete PRG-RAM load mode: it never pairs with
                // `stage` (no IPC round-trip) or `zero` (DT zeroing uses its own
                // program and would clobber the loaded task).
                return Cmd::Unknown;
            }
            Cmd::DspLoad {
                chan,
                len,
                crc,
                zero_dt,
                stage_only,
                word_off,
            }
        }
        Some("dspslotctl") => {
            let (Some(ch_s), Some(off_s), Some(word_s)) = (it.next(), it.next(), it.next())
            else {
                return Cmd::Unknown;
            };
            let (Ok(chan), Ok(reg_off), Ok(word)) = (
                ch_s.parse::<u8>(),
                u16::from_str_radix(off_s, 16),
                u32::from_str_radix(word_s, 16),
            ) else {
                return Cmd::Unknown;
            };
            if it.next().is_some()
                || chan >= crate::dspprobe::NUM_DSP_CORES as u8
                || !(reg_off == 0x310 || reg_off == 0x318
                    || (reg_off == 0x004 && chan == 6))
            {
                return Cmd::Unknown;
            }
            Cmd::DspSlotCtl {
                chan,
                reg_off,
                word,
            }
        }
        Some("dspbringup") => {
            let Some(ch_s) = it.next() else { return Cmd::Unknown };
            let Ok(chan) = ch_s.parse::<u8>() else { return Cmd::Unknown };
            if it.next().is_some() || chan >= crate::dspprobe::NUM_DSP_CORES as u8 {
                return Cmd::Unknown;
            }
            Cmd::DspBringup { chan }
        }
        Some("dspscanpin") => {
            let (Some(ch_s), Some(off_s), Some(word_s), Some(on_s)) =
                (it.next(), it.next(), it.next(), it.next())
            else {
                return Cmd::Unknown;
            };
            let (Ok(chan), Ok(reg_off), Ok(word)) = (
                ch_s.parse::<u8>(),
                u16::from_str_radix(off_s, 16),
                u32::from_str_radix(word_s, 16),
            ) else {
                return Cmd::Unknown;
            };
            let on = match on_s {
                "on" => true,
                "off" => false,
                _ => return Cmd::Unknown,
            };
            if it.next().is_some()
                || chan >= crate::dspprobe::NUM_DSP_CORES as u8
                || !(reg_off == 0x310 || reg_off == 0x318
                    || (reg_off == 0x004 && chan == 6))
            {
                return Cmd::Unknown;
            }
            Cmd::DspScanPin {
                chan,
                reg_off,
                word,
                on,
            }
        }
        Some("dsprun") => {
            let (Some(ch_s), Some(samp_s)) = (it.next(), it.next()) else {
                return Cmd::Unknown;
            };
            let (Ok(chan), Ok(samples)) = (ch_s.parse::<u8>(), samp_s.parse::<u16>()) else {
                return Cmd::Unknown;
            };
            let leave_running = match it.next() {
                None => false,
                Some("keep") => true,
                Some(_) => return Cmd::Unknown,
            };
            if it.next().is_some() || chan >= crate::dspprobe::NUM_DSP_CORES as u8 {
                return Cmd::Unknown;
            }
            Cmd::DspRun {
                chan,
                samples,
                leave_running,
            }
        }
        Some("dspcapture") => {
            let (Some(ch_s), Some(pw_s), Some(len_s), Some(crc_s)) =
                (it.next(), it.next(), it.next(), it.next())
            else {
                return Cmd::Unknown;
            };
            let (Ok(chan), Ok(prog_words), Ok(req_len), Ok(crc)) = (
                ch_s.parse::<u8>(),
                pw_s.parse::<u16>(),
                len_s.parse::<u32>(),
                u32::from_str_radix(crc_s, 16),
            ) else {
                return Cmd::Unknown;
            };
            if it.next().is_some()
                || chan >= crate::dspprobe::NUM_DSP_CORES as u8
                || (prog_words as usize) > crate::dspprobe::MAX_SEG_HALFWORDS
                || req_len < 16
                || (req_len & 3) != 0
                || (req_len as usize) > crate::dspprobe::DSP_CAP_MAX_REQ_BYTES
            {
                return Cmd::Unknown;
            }
            Cmd::DspCapture {
                chan,
                prog_words,
                req_len,
                crc,
            }
        }
        Some("ping") => match it.next() {
            None => Cmd::Ping {
                cookie: 0xCAFE_BABE,
            },
            Some(hex) => {
                let Ok(cookie) = u32::from_str_radix(hex, 16) else {
                    return Cmd::Unknown;
                };
                if it.next().is_some() {
                    return Cmd::Unknown;
                }
                Cmd::Ping { cookie }
            }
        },
        Some("tone") => match it.next() {
            Some("off") | Some("0") => {
                if it.next().is_some() {
                    return Cmd::Unknown;
                }
                Cmd::Tone {
                    enable: false,
                    freq_hz: 0,
                }
            }
            Some(hz) => {
                let Ok(freq_hz) = hz.parse::<u32>() else {
                    return Cmd::Unknown;
                };
                if it.next().is_some() || !(20..=20000).contains(&freq_hz) {
                    return Cmd::Unknown;
                }
                Cmd::Tone {
                    enable: true,
                    freq_hz,
                }
            }
            None => Cmd::Unknown,
        },
        Some("led") => parse_led(&mut it),
        _ => Cmd::Unknown,
    }
}

fn parse_led<'a>(it: &mut core::str::SplitAsciiWhitespace<'a>) -> Cmd<'a> {
    match it.next() {
        Some("off") if it.next().is_none() => Cmd::Led(LedCmd::Off),
        Some("bright") => {
            let Some(v) = it.next().and_then(|s| s.parse::<u8>().ok()) else {
                return Cmd::Unknown;
            };
            if v > 127 || it.next().is_some() {
                return Cmd::Unknown;
            }
            Cmd::Led(LedCmd::Bright(v))
        }
        Some("ch") => {
            let (Some(ch), Some(mode), Some(val)) = (
                it.next().and_then(|s| s.parse::<u8>().ok()),
                it.next().and_then(|s| s.parse::<u8>().ok()),
                it.next().and_then(|s| s.parse::<u8>().ok()),
            ) else {
                return Cmd::Unknown;
            };
            if ch > 99 || mode > 5 || it.next().is_some() {
                return Cmd::Unknown;
            }
            Cmd::Led(LedCmd::Ch { ch, mode, val })
        }
        Some("pad") => {
            let (Some(pad), Some(r), Some(g), Some(b)) = (
                it.next().and_then(|s| s.parse::<u8>().ok()),
                it.next().and_then(|s| s.parse::<u8>().ok()),
                it.next().and_then(|s| s.parse::<u8>().ok()),
                it.next().and_then(|s| s.parse::<u8>().ok()),
            ) else {
                return Cmd::Unknown;
            };
            let mode = match it.next() {
                Some(m) => match m.parse::<u8>() {
                    Ok(v) if v <= 5 => v,
                    _ => return Cmd::Unknown,
                },
                None => if (r | g | b) == 0 { 0 } else { 1 },
            };
            if pad >= 16 || it.next().is_some() {
                return Cmd::Unknown;
            }
            Cmd::Led(LedCmd::Pad { pad, mode, r, g, b })
        }
        Some("fader") => {
            let (Some(fader), Some(r), Some(g), Some(b)) = (
                it.next().and_then(|s| s.parse::<u8>().ok()),
                it.next().and_then(|s| s.parse::<u8>().ok()),
                it.next().and_then(|s| s.parse::<u8>().ok()),
                it.next().and_then(|s| s.parse::<u8>().ok()),
            ) else {
                return Cmd::Unknown;
            };
            let mode = match it.next() {
                Some(m) => match m.parse::<u8>() {
                    Ok(v) if v <= 5 => v,
                    _ => return Cmd::Unknown,
                },
                None => if (r | g | b) == 0 { 0 } else { 1 },
            };
            if fader >= 4 || it.next().is_some() {
                return Cmd::Unknown;
            }
            Cmd::Led(LedCmd::Fader { fader, mode, r, g, b })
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
         ping [cookie-hex] | tone <hz|off>\n\
         led <ch|pad|fader|bright|off> ...\n\
         panic | dump | poweroff\n",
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

// ---- `send` path parse + SDRAM window plan (pure; core0 is the I/O glue) ----

/// Max path components kept as directories (loader search path depth).
pub const SEND_MAX_DIRS: usize = 3;

/// Validated `/dir.../FILE[.EXT]` split into components (dirs ≤ 12 chars,
/// base 1..=80, ext ≤ 8 — vfat-LFN shape; the loader and the vendor
/// firmware both accept long names, so 8.3 is NOT imposed, ledger #840).
/// The returned `PathParts` borrows `path`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PathParts<'a> {
    pub dirs: [&'a str; SEND_MAX_DIRS],
    pub ndirs: usize,
    pub file: &'a str,
}

/// Validate a `send` target path (see [`PathParts`]). The peekable iterator
/// is load-bearing: the "is this the final component?" test must NOT
/// consume the next segment — plain `next()` swallowed `mc1r1` in
/// `/firmware/mc1r1/X.BIN` (observed, #831 load).
pub fn parse_send_path(path: &str) -> Option<PathParts<'_>> {
    let mut parts = PathParts {
        dirs: [""; SEND_MAX_DIRS],
        ndirs: 0,
        file: "",
    };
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
        if seg.contains('.') || seg.len() > 12 || parts.ndirs >= SEND_MAX_DIRS {
            return None;
        }
        parts.dirs[parts.ndirs] = seg;
        parts.ndirs += 1;
    }
}

/// The `<BASE>.NEW` forensic temp name for `file` (transfer-mismatch
/// keeps only), written into `buf` (≥ 84 bytes). Sized for the #840 LFN
/// law (base ≤ 80): the old `[0u8; 12]` matched 8.3 (8+4) and panicked
/// slice-OOB on a 12-char base (`RPG69_C0A_up` + ".NEW" = 16 > 12),
/// observed as FAULT: PANIC on the panel during a natural-name send
/// (ledger #844). Returns `None` when the base exceeds 80 chars.
pub fn send_tmp_name<'a>(file: &'a str, buf: &'a mut [u8]) -> Option<&'a str> {
    let (base, _) = file.rsplit_once('.').unwrap_or((file, ""));
    if base.len() > 80 {
        return None;
    }
    let bl = base.len();
    if buf.len() < bl + 4 {
        return None;
    }
    buf[..bl].copy_from_slice(base.as_bytes());
    buf[bl..bl + 4].copy_from_slice(b".NEW");
    core::str::from_utf8(&buf[..bl + 4]).ok()
}

/// Streaming plan for pushing `len` bytes through a fixed SDRAM staging
/// window of capacity `cap` (the all-sizes `send` path, #858): frames
/// arrive strictly sequentially, so the window flushes to SD on fill —
/// `full` flushes of `window` bytes plus one `tail` flush of `rem`,
/// covering `[0, len)` exactly. `len <= cap` (every firmware image) is
/// the single-flush case. `cap == 0` yields an empty plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowPlan {
    pub window: usize,
    pub full: usize,
    pub tail: usize,
}

pub fn window_plan(len: usize, cap: usize) -> WindowPlan {
    let window = len.min(cap);
    if window == 0 {
        return WindowPlan { window: 0, full: 0, tail: 0 };
    }
    WindowPlan {
        window,
        full: len / window,
        tail: len % window,
    }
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
    use std::format;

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
    fn sha32_pack_decode_roundtrip() {
        // The frozen-sha-era value + leading-zero + all-hex edges.
        let cases = ["6c56660", "0abcdef", "eef92f4", "0000000", "deadbee", "0", "f", "1234567"];
        for s in cases {
            let w = sha32_pack(s).expect("packable short sha");
            let mut buf = [0u8; 7];
            let back = sha32_hex(w, &mut buf);
            // Padded to the 7-char grid (git short shas >= 7 chars).
            let want = format!("{s:0>7}");
            assert_eq!(back, want.as_str(), "round-trip of {s}");
        }
        assert_eq!(sha32_pack("6c56660"), Some(0x06C5_6660));
        // Rejects the no-git fallback, non-hex, over-long (no
        // round-trip), empty.
        assert_eq!(sha32_pack("nogit"), None);
        assert_eq!(sha32_pack("6c5666g"), None);
        assert_eq!(sha32_pack("12345678"), None);
        assert_eq!(sha32_pack(""), None);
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
    fn parse_send_path_laws() {
        // Root and the loader search path; the peekable walk must NOT
        // swallow `mc1r1` (#831: plain next() streamed into /firmware).
        let p = parse_send_path("/MC1R1.C0A").unwrap();
        assert_eq!((p.ndirs, p.file), (0, "MC1R1.C0A"));
        let p = parse_send_path("/firmware/mc1r1/MC1R1.C0A").unwrap();
        assert_eq!((p.ndirs, p.dirs[0], p.dirs[1], p.file), (2, "firmware", "mc1r1", "MC1R1.C0A"));
        // LFN base is legal (#840).
        let p = parse_send_path("/firmware/mc1r1/RPG69_C0A_up.bin").unwrap();
        assert_eq!(p.file, "RPG69_C0A_up.bin");
        // No extension is legal.
        let p = parse_send_path("/firmware/NOTES").unwrap();
        assert_eq!((p.ndirs, p.file), (1, "NOTES"));
        // Reject: empty, 4 dirs, dotted dir, over-long dir/segment,
        // over-long base/ext, dotted base/ext, bad chars, leading junk.
        assert_eq!(parse_send_path(""), None);
        assert_eq!(parse_send_path("/a/b/c/d/F"), None);
        assert_eq!(parse_send_path("/firm.ware/F"), None);
        assert_eq!(parse_send_path("/toolongdirname123/F"), None);
        // Trailing slash: empty segments are filtered, so this is just file `c`.
        assert_eq!(parse_send_path("/a/b/c/").map(|p| (p.ndirs, p.file)), Some((2, "c")));
        let long80 = "x".repeat(80);
        let s80 = format!("/{long80}");
        let s81 = format!("/{}", "x".repeat(81));
        assert_eq!(parse_send_path(&s80).map(|p| p.file), Some(long80.as_str()));
        assert_eq!(parse_send_path(&s81), None);
        assert_eq!(parse_send_path("/F.123456789"), None); // ext 9
        assert_eq!(parse_send_path("/F.12345678"), Some(PathParts {
            dirs: [""; 3],
            ndirs: 0,
            file: "F.12345678",
        })); // ext 8 is the cap
        assert_eq!(parse_send_path("/a.b/c"), None);
        assert_eq!(parse_send_path("/F.a.b"), None);
        assert_eq!(parse_send_path("/.hidden"), None); // empty base
        assert_eq!(parse_send_path("/sp ace"), None);
        assert_eq!(parse_send_path("/a\x24b/F"), None);
    }

    #[test]
    fn send_tmp_name_laws() {
        let mut buf = [0u8; 84];
        // 8.3 name: base swap only.
        assert_eq!(send_tmp_name("MC1R1.C0A", &mut buf), Some("MC1R1.NEW"));
        // LFN base (#840/#844: the 12-char vendor base must NOT slice-OOB).
        assert_eq!(send_tmp_name("RPG69_C0A_up.bin", &mut buf), Some("RPG69_C0A_up.NEW"));
        // No extension: whole name is the base.
        assert_eq!(send_tmp_name("NOTES", &mut buf), Some("NOTES.NEW"));
        // Base cap 80 OK, 81 rejected.
        let base80 = "x".repeat(80);
        let exp = format!("{base80}.NEW");
        assert_eq!(send_tmp_name(&format!("{base80}.BIN"), &mut buf), Some(exp.as_str()));
        assert_eq!(send_tmp_name(&format!("{}.BIN", "x".repeat(81)), &mut buf), None);
        // Undersized caller buffer is rejected, never overflows.
        let mut small = [0u8; 3];
        assert_eq!(send_tmp_name("MC1R1.C0A", &mut small), None);
    }

    #[test]
    fn window_plan_laws() {
        let cap = 0x0050_0000; // SEND_SDRAM_MAX (5 MiB)
        // Images (<= 5 MiB) are the single-flush case.
        assert_eq!(window_plan(159 * 1024, cap), WindowPlan { window: 159 * 1024, full: 1, tail: 0 });
        assert_eq!(window_plan(cap, cap), WindowPlan { window: cap, full: 1, tail: 0 });
        // Windowed: cap+1 streams full window + 1-byte tail.
        assert_eq!(window_plan(cap + 1, cap), WindowPlan { window: cap, full: 1, tail: 1 });
        assert_eq!(window_plan(2 * cap, cap), WindowPlan { window: cap, full: 2, tail: 0 });
        assert_eq!(window_plan(2 * cap + 4096, cap), WindowPlan { window: cap, full: 2, tail: 4096 });
        // Degenerate: zero len / zero cap => empty plan (no division).
        assert_eq!(window_plan(0, cap), WindowPlan { window: 0, full: 0, tail: 0 });
        assert_eq!(window_plan(1024, 0), WindowPlan { window: 0, full: 0, tail: 0 });
        // Coverage: full*window + tail == len, window never exceeds cap.
        for len in [1usize, 511, 4096, cap - 1, cap, cap + 1, 3 * cap + 17] {
            let p = window_plan(len, cap);
            assert_eq!(p.full * p.window + p.tail, len, "coverage of {len}");
            assert!(p.window <= cap && p.tail < p.window.max(1), "bounds of {len}");
        }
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
    }

    #[test]
    fn parse_led_commands() {
        assert_eq!(
            parse_line("led ch 2 1 255"),
            Cmd::Led(LedCmd::Ch { ch: 2, mode: 1, val: 255 })
        );
        assert_eq!(
            parse_line("led pad 0 255 0 0"),
            Cmd::Led(LedCmd::Pad { pad: 0, mode: 1, r: 255, g: 0, b: 0 })
        );
        assert_eq!(
            parse_line("led pad 3 0 0 0"),
            Cmd::Led(LedCmd::Pad { pad: 3, mode: 0, r: 0, g: 0, b: 0 })
        );
        assert_eq!(
            parse_line("led pad 15 10 20 30 3"),
            Cmd::Led(LedCmd::Pad { pad: 15, mode: 3, r: 10, g: 20, b: 30 })
        );
        assert_eq!(
            parse_line("led fader 2 0 128 255 4"),
            Cmd::Led(LedCmd::Fader { fader: 2, mode: 4, r: 0, g: 128, b: 255 })
        );
        assert_eq!(parse_line("led bright 10"), Cmd::Led(LedCmd::Bright(10)));
        assert_eq!(parse_line("led off"), Cmd::Led(LedCmd::Off));

        // Reject out-of-range values
        assert_eq!(parse_line("led ch 100 1 255"), Cmd::Unknown);
        assert_eq!(parse_line("led ch 2 6 255"), Cmd::Unknown);
        assert_eq!(parse_line("led ch 2 1 256"), Cmd::Unknown);
        assert_eq!(parse_line("led pad 16 1 2 3"), Cmd::Unknown);
        assert_eq!(parse_line("led fader 4 1 2 3"), Cmd::Unknown);
        assert_eq!(parse_line("led bright 128"), Cmd::Unknown);
    }

    #[test]
    fn parse_dspprobe() {
        // Historic register-region reads (unchanged syntax).
        assert_eq!(
            parse_line("dspprobe 10 8 0902 3c01"),
            Cmd::DspProbe { read_off: 0x0010, read_words: 8, hex_words: "0902 3c01" }
        );
        assert_eq!(
            parse_line("dspprobe 13 2 0902 3c01"),
            Cmd::DspProbe { read_off: 0x0013, read_words: 2, hex_words: "0902 3c01" }
        );
        // G9.5: bank-addressed read specs parse as plain 16-bit hex refs.
        assert_eq!(
            parse_line("dspprobe c1f4 8 0a02 8ee0"),
            Cmd::DspProbe { read_off: 0xC1F4, read_words: 8, hex_words: "0a02 8ee0" }
        );
        assert_eq!(
            parse_line("dspprobe e930 8 0a02 8ee0"),
            Cmd::DspProbe { read_off: 0xE930, read_words: 8, hex_words: "0a02 8ee0" }
        );
        assert_eq!(
            parse_line("dspprobe a010 4 0001"),
            Cmd::DspProbe { read_off: 0xA010, read_words: 4, hex_words: "0001" }
        );
        // Rejections: no program words, count bounds (the bank-mode 8-word
        // span cap is enforced by the core0 handler, not the parser).
        assert_eq!(parse_line("dspprobe 10 8"), Cmd::Unknown);
        assert_eq!(parse_line("dspprobe 10 0 0001"), Cmd::Unknown);
        assert_eq!(parse_line("dspprobe 10 33 0001"), Cmd::Unknown);
        assert_eq!(parse_line("dspprobe zz 8 0001"), Cmd::Unknown);
        assert_eq!(parse_line("dspprobe 10000 8 0001"), Cmd::Unknown); // u16 range
    }

    #[test]
    fn parse_dspload_and_dsprun() {
        assert_eq!(
            parse_line("dspload 6 39046 1234ABCD"),
            Cmd::DspLoad { chan: 6, len: 39046, crc: 0x1234_ABCD, zero_dt: false, stage_only: false, word_off: 0 }
        );
        assert_eq!(
            parse_line("dspload 5 2632 deadbeef zero"),
            Cmd::DspLoad { chan: 5, len: 2632, crc: 0xDEAD_BEEF, zero_dt: true, stage_only: false, word_off: 0 }
        );
        assert_eq!(
            parse_line("dspload 4 576 01020304 stage"),
            Cmd::DspLoad { chan: 4, len: 576, crc: 0x0102_0304, zero_dt: false, stage_only: true, word_off: 0 }
        );
        // Slot-offset task load (Phase 2): `@word_off_hex`, full-load mode only.
        assert_eq!(
            parse_line("dspload 6 1126 1234ABCD @4020"),
            Cmd::DspLoad { chan: 6, len: 1126, crc: 0x1234_ABCD, zero_dt: false, stage_only: false, word_off: 0x4020 }
        );
        assert_eq!(parse_line("dspload 6 4 00000000 stage @4020"), Cmd::Unknown); // stage + @off
        assert_eq!(parse_line("dspload 6 4 00000000 zero @4020"), Cmd::Unknown);  // zero + @off
        assert_eq!(parse_line("dspload 6 4 00000000 @zz"), Cmd::Unknown);         // bad hex
        assert_eq!(parse_line("dspload 7 4 00000000"), Cmd::Unknown); // chan > 6
        assert_eq!(parse_line("dspload 0 0 00000000"), Cmd::Unknown); // zero len
        assert_eq!(parse_line("dspload 0 3 00000000"), Cmd::Unknown); // odd byte len
        assert_eq!(parse_line("dspload 0 65538 00000000"), Cmd::Unknown); // > 64 KiB

        assert_eq!(
            parse_line("dspslotctl 6 310 32004020"),
            Cmd::DspSlotCtl { chan: 6, reg_off: 0x310, word: 0x3200_4020 }
        );
        assert_eq!(
            parse_line("dspslotctl 6 318 70000004"),
            Cmd::DspSlotCtl { chan: 6, reg_off: 0x318, word: 0x7000_0004 }
        );
        assert_eq!(
            parse_line("dspslotctl 6 04 27000004"),
            Cmd::DspSlotCtl {
                chan: 6,
                reg_off: 0x004,
                word: 0x2700_0004
            }
        ); // sys flag-word (DspFlagOrStore mirror)
        assert_eq!(parse_line("dspslotctl 5 04 27000004"), Cmd::Unknown); // sys word is master-owned
        assert_eq!(
            parse_line("dspscanpin 6 310 32002010 on"),
            Cmd::DspScanPin {
                chan: 6,
                reg_off: 0x310,
                word: 0x3200_2010,
                on: true,
            }
        );
        assert_eq!(
            parse_line("dspscanpin 4 318 20003FFF off"),
            Cmd::DspScanPin {
                chan: 4,
                reg_off: 0x318,
                word: 0x2000_3FFF,
                on: false,
            }
        );
        assert_eq!(parse_line("dspscanpin 6 310 32002010"), Cmd::Unknown); // on/off required
        assert_eq!(parse_line("dspscanpin 5 04 27007FFF on"), Cmd::Unknown); // chan-6-only sys word
        assert_eq!(parse_line("dspscanpin 6 310 32002010 on extra"), Cmd::Unknown);
        assert_eq!(parse_line("dspslotctl 6 300 00000000"), Cmd::Unknown); // reg_off not 310/318/004
        assert_eq!(parse_line("dspbringup 6"), Cmd::DspBringup { chan: 6 });
        assert_eq!(parse_line("dspbringup 0"), Cmd::DspBringup { chan: 0 });
        assert_eq!(parse_line("dspbringup 7"), Cmd::Unknown); // chan > 6
        assert_eq!(parse_line("dspbringup 6 0"), Cmd::Unknown);
        assert_eq!(parse_line("dspbringup"), Cmd::Unknown);
        assert_eq!(parse_line("dspslotctl 7 310 00000000"), Cmd::Unknown); // chan > 6
        assert_eq!(parse_line("dspslotctl 6 310"), Cmd::Unknown);

        assert_eq!(
            parse_line("dsprun 5 1"),
            Cmd::DspRun { chan: 5, samples: 1, leave_running: false }
        );
        assert_eq!(
            parse_line("dsprun 6 64 keep"),
            Cmd::DspRun { chan: 6, samples: 64, leave_running: true }
        );
        assert_eq!(parse_line("dsprun 7 1"), Cmd::Unknown);
        assert_eq!(parse_line("dsprun 4 1 bad"), Cmd::Unknown);

        assert_eq!(
            parse_line("dspcapture 4 288 152 CAFEBABE"),
            Cmd::DspCapture { chan: 4, prog_words: 288, req_len: 152, crc: 0xCAFE_BABE }
        );
        assert_eq!(parse_line("dspcapture 7 288 152 CAFEBABE"), Cmd::Unknown);
        assert_eq!(parse_line("dspcapture 4 288 12 CAFEBABE"), Cmd::Unknown); // < 16 B header
        assert_eq!(parse_line("dspcapture 4 288 18 CAFEBABE"), Cmd::Unknown); // non-4B aligned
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

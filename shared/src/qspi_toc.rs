//! Zero-copy parser for Roland `"QSPI"` archive containers and `qspi_ver_def.h`.
//!
//! Vendor oracles (`App1_Main_decrypted.bin`, Core 1 ITCM):
//! - `AppSvcReady` (`0x0112_3ADC`): validates `"QSPI"`, `entry_size == 0x20`, `num_files > 0`, TOC at `+0x10`.
//! - `FileQspiNameCmpI` (`0x0112_3B70`): 16-byte case-normalized filename comparison.
//! - `FileOpenFind` (`0x0112_3BD0`): TOC linear scan.
//! - `FileRecStreamRead` (`0x0112_3EC4`): bounded chunked stream cursor.
//! - `SvcInitLateA` (`0x0112_415C`): `qspi_ver_def.h` `T(key, val)` state-machine parser.

/// Magic bytes at the start of a Roland QSPI archive header (`"QSPI"`).
pub const QSPI_MAGIC: [u8; 4] = *b"QSPI";
/// Length of the optional outer update/flash wrapper (`u32 payload_len` + 28 zero bytes).
pub const QSPI_WRAPPER_LEN: usize = 0x20;
/// Length of the `"QSPI"` header itself.
pub const QSPI_HEADER_LEN: usize = 0x10;
/// Length of each TOC entry in bytes.
pub const QSPI_ENTRY_LEN: usize = 0x20;
/// Length of the `*_up.bin` trailer (IEEE 802.3 CRC-32 + 48-byte ASCII build stamp).
pub const QSPI_UP_TRAILER_LEN: usize = 0x34;

/// Maximum number of `T(key, val)` entries parsed from `qspi_ver_def.h`.
pub const MAX_VER_ENTRIES: usize = 8;
/// Maximum byte length of each key/value token in `qspi_ver_def.h`.
pub const MAX_VER_STR_LEN: usize = 15;

/// Errors returned while parsing a `"QSPI"` archive header or TOC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QspiError {
    BadMagic,
    BadEntrySize,
    EmptyToc,
    Truncated,
    OutOfBounds,
}

#[inline]
fn le_u32(buf: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}

/// Parsed `"QSPI"` container header (`0x10` bytes at `qspi_off`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QspiHeader {
    /// Offset of `"QSPI"` within the input buffer/flash partition (`0x00` or `0x20`).
    pub qspi_off: usize,
    /// Optional outer wrapper payload length at `+0x00` when `qspi_off == 0x20`.
    pub payload_len: Option<u32>,
    /// Header size field at `qspi_off + 0x04` (informational; `0x20` in stock archives).
    pub header_size: u32,
    /// TOC entry stride at `qspi_off + 0x08` (must be `0x20`).
    pub entry_size: u32,
    /// Number of TOC entries at `qspi_off + 0x0C` (must be `> 0`).
    pub num_files: u32,
}

impl QspiHeader {
    /// Parse a `"QSPI"` header from a buffer starting at either offset `0x00` or `0x20`.
    pub fn parse(buf: &[u8]) -> Result<Self, QspiError> {
        if buf.len() < QSPI_HEADER_LEN {
            return Err(QspiError::Truncated);
        }

        let (qspi_off, payload_len) = if buf[0..4] == QSPI_MAGIC {
            (0usize, None)
        } else if buf.len() >= QSPI_WRAPPER_LEN + QSPI_HEADER_LEN
            && buf[QSPI_WRAPPER_LEN..QSPI_WRAPPER_LEN + 4] == QSPI_MAGIC
        {
            (QSPI_WRAPPER_LEN, Some(le_u32(buf, 0)))
        } else {
            return Err(QspiError::BadMagic);
        };

        let header_size = le_u32(buf, qspi_off + 4);
        let entry_size = le_u32(buf, qspi_off + 8);
        let num_files = le_u32(buf, qspi_off + 12);

        if entry_size != QSPI_ENTRY_LEN as u32 {
            return Err(QspiError::BadEntrySize);
        }
        if num_files == 0 {
            return Err(QspiError::EmptyToc);
        }

        Ok(Self {
            qspi_off,
            payload_len,
            header_size,
            entry_size,
            num_files,
        })
    }

    /// Byte `(start, len)` of the TOC array within the container buffer.
    pub const fn toc_byte_range(&self) -> (usize, usize) {
        (
            self.qspi_off + QSPI_HEADER_LEN,
            (self.num_files as usize) * QSPI_ENTRY_LEN,
        )
    }

    /// Byte offset immediately following the last TOC entry.
    pub const fn toc_end(&self) -> usize {
        let (start, len) = self.toc_byte_range();
        start + len
    }
}

/// Single `0x20`-byte TOC entry inside a `"QSPI"` archive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QspiEntry {
    pub name: [u8; 16],
    pub offset: u32,
    pub length: u32,
    pub checksum: u32,
    pub reserved: u32,
}

impl QspiEntry {
    /// Parse one `0x20`-byte TOC entry.
    pub fn parse(buf: &[u8]) -> Result<Self, QspiError> {
        if buf.len() < QSPI_ENTRY_LEN {
            return Err(QspiError::Truncated);
        }
        let mut name = [0u8; 16];
        name.copy_from_slice(&buf[0..16]);
        Ok(Self {
            name,
            offset: le_u32(buf, 16),
            length: le_u32(buf, 20),
            checksum: le_u32(buf, 24),
            reserved: le_u32(buf, 28),
        })
    }

    /// Offset relative to the start of the wrapped/unwrapped buffer or flash partition.
    pub const fn abs_offset(&self, qspi_off: usize) -> usize {
        qspi_off + self.offset as usize
    }

    /// Best-effort UTF-8 view of the 16-byte filename, trimmed at the first NUL.
    pub fn name_str(&self) -> &str {
        let end = self.name.iter().position(|&b| b == 0).unwrap_or(16);
        core::str::from_utf8(&self.name[..end]).unwrap_or("")
    }

    /// Case-normalized 16-byte filename match (`FileQspiNameCmpI`).
    pub fn matches_name(&self, query: &str) -> bool {
        qspi_name_eq(&self.name, query.as_bytes())
    }
}

#[inline]
const fn normalize_qspi_char(b: u8) -> u8 {
    match b {
        b'a'..=b'z' => b - 0x20,
        0x20..=0x7E => b,
        _ => b'_',
    }
}

/// Compare a 16-byte TOC name against `query` using `FileQspiNameCmpI` (`0x0112_3B70`) rules.
///
/// Query strings longer than 16 bytes are matched against the 16-byte TOC slot, so e.g.
/// `"tone_pcmx_cmn.bin"` matches TOC `"tone_pcmx_cmn.bi"`.
pub fn qspi_name_eq(toc_name: &[u8; 16], query: &[u8]) -> bool {
    let mut i = 0;
    while i < 16 {
        let lhs_raw = toc_name[i];
        let rhs_raw = if i < query.len() { query[i] } else { 0 };
        if normalize_qspi_char(lhs_raw) != normalize_qspi_char(rhs_raw) {
            return false;
        }
        if lhs_raw == 0 {
            return true;
        }
        i += 1;
    }
    true
}

/// Wrapping little-endian 16-bit word sum over `region` (odd trailing byte padded with `0x00`).
pub fn sum16le(region: &[u8]) -> u16 {
    let mut acc: u16 = 0;
    let mut chunks = region.chunks_exact(2);
    for pair in &mut chunks {
        acc = acc.wrapping_add(u16::from_le_bytes([pair[0], pair[1]]));
    }
    if let [last] = chunks.remainder() {
        acc = acc.wrapping_add(u16::from_le_bytes([*last, 0]));
    }
    acc
}

/// Zero-copy view over a `"QSPI"` archive backed by a contiguous byte slice.
#[derive(Clone, Copy, Debug)]
pub struct QspiArchive<'a> {
    header: QspiHeader,
    data: &'a [u8],
}

impl<'a> QspiArchive<'a> {
    /// Parse a `"QSPI"` archive header and validate that the full TOC fits within `data`.
    pub fn parse(data: &'a [u8]) -> Result<Self, QspiError> {
        let header = QspiHeader::parse(data)?;
        if header.toc_end() > data.len() {
            return Err(QspiError::Truncated);
        }
        Ok(Self { header, data })
    }

    pub const fn header(&self) -> &QspiHeader {
        &self.header
    }

    pub const fn len(&self) -> usize {
        self.header.num_files as usize
    }

    pub const fn is_empty(&self) -> bool {
        self.header.num_files == 0
    }

    /// Return TOC entry `idx`, or `None` if `idx >= self.len()`.
    pub fn entry(&self, idx: usize) -> Option<QspiEntry> {
        if idx >= self.len() {
            return None;
        }
        let off = self.header.qspi_off + QSPI_HEADER_LEN + idx * QSPI_ENTRY_LEN;
        QspiEntry::parse(&self.data[off..off + QSPI_ENTRY_LEN]).ok()
    }

    /// Linear scan for the first entry matching `name` (`FileOpenFind`).
    pub fn find(&self, name: &str) -> Option<(usize, QspiEntry)> {
        let count = self.len();
        for idx in 0..count {
            if let Some(ent) = self.entry(idx) {
                if ent.matches_name(name) {
                    return Some((idx, ent));
                }
            }
        }
        None
    }

    /// Locate `"init.lzs"` in the archive (`C0C` factory project seed).
    pub fn find_init_lzs(&self) -> Option<QspiEntry> {
        self.find("init.lzs").map(|(_, ent)| ent)
    }

    /// Exact payload byte slice `[offset, offset + length)` for `entry`.
    pub fn file_bytes(&self, entry: &QspiEntry) -> Option<&'a [u8]> {
        let start = entry.abs_offset(self.header.qspi_off);
        let end = start.checked_add(entry.length as usize)?;
        self.data.get(start..end)
    }

    /// Full padded region `[offset_i, next_offset)` relative to `qspi_off` used for `sum16le`.
    ///
    /// For the final entry, `payload_end_rel` is the end of the QSPI payload relative to
    /// `qspi_off` (e.g. `data.len() - QSPI_UP_TRAILER_LEN - qspi_off` for `*_up.bin`).
    pub fn region_bytes(&self, idx: usize, payload_end_rel: usize) -> Option<&'a [u8]> {
        let cur = self.entry(idx)?;
        let start = cur.abs_offset(self.header.qspi_off);
        let end_rel = if idx + 1 < self.len() {
            self.entry(idx + 1)?.offset as usize
        } else {
            payload_end_rel
        };
        let end = self.header.qspi_off.checked_add(end_rel)?;
        if start > end {
            return None;
        }
        self.data.get(start..end)
    }

    /// Verify entry `idx`'s `sum16le` checksum over its full padded region.
    pub fn verify_entry_checksum(&self, idx: usize, payload_end_rel: usize) -> bool {
        let Some(ent) = self.entry(idx) else {
            return false;
        };
        let Some(region) = self.region_bytes(idx, payload_end_rel) else {
            return false;
        };
        sum16le(region) == (ent.checksum as u16)
    }
}

/// Chunked stream cursor mirroring `FileRecStreamRead` (`0x0112_3EC4`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StreamCursor {
    pub base: u32,
    pub size: u32,
    pub pos: u32,
}

impl StreamCursor {
    pub const fn new(base: u32, size: u32) -> Self {
        Self { base, size, pos: 0 }
    }

    pub const fn remaining(&self) -> u32 {
        self.size.saturating_sub(self.pos)
    }

    /// Advance by up to `max_len` bytes, returning `(abs_offset, chunk_len)`.
    pub fn next_chunk(&mut self, max_len: u32) -> Option<(u32, u32)> {
        let rem = self.remaining();
        if rem == 0 || max_len == 0 {
            return None;
        }
        let len = rem.min(max_len);
        let addr = self.base.checked_add(self.pos)?;
        self.pos += len;
        Some((addr, len))
    }
}

/// Single `T(key, val)` entry parsed from `qspi_ver_def.h`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QspiVerEntry {
    key: [u8; 16],
    key_len: u8,
    val: [u8; 16],
    val_len: u8,
}

impl QspiVerEntry {
    const EMPTY: Self = Self {
        key: [0; 16],
        key_len: 0,
        val: [0; 16],
        val_len: 0,
    };

    pub fn key_str(&self) -> &str {
        core::str::from_utf8(&self.key[..self.key_len as usize]).unwrap_or("")
    }

    pub fn val_str(&self) -> &str {
        core::str::from_utf8(&self.val[..self.val_len as usize]).unwrap_or("")
    }
}

/// Parsed `qspi_ver_def.h` table (`SvcInitLateA` `0x0112_415C` state machine).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QspiVerTable {
    entries: [QspiVerEntry; MAX_VER_ENTRIES],
    len: usize,
}

impl QspiVerTable {
    /// Parse `T(key, val)` macro entries from `qspi_ver_def.h` bytes.
    pub fn parse(src: &[u8]) -> Self {
        #[derive(Clone, Copy)]
        enum State {
            LineStart,
            SawT,
            Key,
            Val,
            SkipToEol,
            ConsumeEol,
            SawSlash,
        }

        let mut table = Self {
            entries: [QspiVerEntry::EMPTY; MAX_VER_ENTRIES],
            len: 0,
        };

        let mut state = State::LineStart;
        let mut cur_key = [0u8; 16];
        let mut cur_val = [0u8; 16];
        let mut arg_len: usize = 0;

        for &b in src {
            // Re-process the first non-EOL byte in LineStart (state 5 -> 0).
            if matches!(state, State::ConsumeEol) {
                if b == b'\r' || b == b'\n' {
                    continue;
                }
                state = State::LineStart;
            }

            if matches!(state, State::SkipToEol) {
                if b == b'\r' || b == b'\n' {
                    state = State::ConsumeEol;
                }
                continue;
            }

            // SvcInitLateA ignores whitespace/control bytes (<= 0x20 or >= 0x7F) in states 0,1,2,3,6.
            if !(0x21..=0x7E).contains(&b) {
                continue;
            }

            match state {
                State::LineStart => {
                    if b == b'T' {
                        state = State::SawT;
                    } else if b == b'/' {
                        state = State::SawSlash;
                    }
                }
                State::SawSlash => {
                    state = if b == b'/' {
                        State::SkipToEol
                    } else {
                        State::LineStart
                    };
                }
                State::SawT => {
                    if b == b'(' {
                        arg_len = 0;
                        cur_key = [0; 16];
                        state = State::Key;
                    } else {
                        state = State::LineStart;
                    }
                }
                State::Key => {
                    if b == b',' {
                        if table.len >= MAX_VER_ENTRIES {
                            break;
                        }
                        if arg_len == 0 {
                            state = State::SkipToEol;
                        } else {
                            table.entries[table.len].key = cur_key;
                            table.entries[table.len].key_len = arg_len as u8;
                            arg_len = 0;
                            cur_val = [0; 16];
                            state = State::Val;
                        }
                    } else if arg_len >= MAX_VER_STR_LEN {
                        break;
                    } else {
                        cur_key[arg_len] = b;
                        arg_len += 1;
                    }
                }
                State::Val => {
                    if b == b')' {
                        if arg_len > 0 {
                            table.entries[table.len].val = cur_val;
                            table.entries[table.len].val_len = arg_len as u8;
                            table.len += 1;
                        }
                        state = State::SkipToEol;
                    } else if arg_len >= MAX_VER_STR_LEN {
                        break;
                    } else {
                        cur_val[arg_len] = b;
                        arg_len += 1;
                    }
                }
                State::SkipToEol | State::ConsumeEol => unreachable!(),
            }
        }

        table
    }

    pub fn entries(&self) -> &[QspiVerEntry] {
        &self.entries[..self.len]
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries()
            .iter()
            .find(|e| e.key_str() == key)
            .map(QspiVerEntry::val_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Exact first 0x1B0 bytes of RPG69_C0C_up.bin (32-byte wrapper + QSPI header + 12 TOC entries).
    const C0C_HDR: [u8; 0x1B0] = [
        0xb0, 0xff, 0x7f, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x51, 0x53, 0x50, 0x49, 0x20, 0x00, 0x00, 0x00, 0x20, 0x00, 0x00, 0x00, 0x0c,
        0x00, 0x00, 0x00, 0x74, 0x6f, 0x6e, 0x65, 0x5f, 0x70, 0x63, 0x6d, 0x78, 0x5f, 0x63, 0x6d,
        0x6e, 0x2e, 0x62, 0x69, 0x00, 0x10, 0x00, 0x00, 0x20, 0x4a, 0x12, 0x00, 0xfe, 0x5d, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x74, 0x6f, 0x6e, 0x65, 0x5f, 0x70, 0x63, 0x6d, 0x45, 0x78,
        0x5f, 0x6b, 0x79, 0x30, 0x32, 0x32, 0x00, 0x60, 0x12, 0x00, 0x3c, 0x6e, 0x0b, 0x00, 0xe0,
        0x88, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x74, 0x6f, 0x6e, 0x65, 0x5f, 0x70, 0x63, 0x6d,
        0x45, 0x78, 0x5f, 0x72, 0x70, 0x67, 0x36, 0x38, 0x00, 0xd0, 0x1d, 0x00, 0x3c, 0x75, 0x04,
        0x00, 0x2a, 0xf0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x74, 0x6f, 0x6e, 0x65, 0x5f, 0x70,
        0x63, 0x6d, 0x45, 0x78, 0x5f, 0x73, 0x6c, 0x67, 0x6e, 0x64, 0x00, 0x50, 0x22, 0x00, 0x1c,
        0x30, 0x03, 0x00, 0x25, 0xd4, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x74, 0x6f, 0x6e, 0x65,
        0x5f, 0x70, 0x63, 0x6d, 0x45, 0x78, 0x5f, 0x73, 0x6e, 0x73, 0x79, 0x6e, 0x00, 0x90, 0x25,
        0x00, 0xfc, 0x9d, 0x1b, 0x00, 0xd4, 0xca, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x74, 0x6f,
        0x6e, 0x65, 0x5f, 0x70, 0x63, 0x6d, 0x45, 0x78, 0x5f, 0x69, 0x35, 0x30, 0x38, 0x30, 0x00,
        0x30, 0x41, 0x00, 0x1c, 0x50, 0x16, 0x00, 0x81, 0xf7, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x6b, 0x69, 0x74, 0x5f, 0x70, 0x63, 0x6d, 0x78, 0x5f, 0x63, 0x6d, 0x6e, 0x2e, 0x62, 0x69,
        0x6e, 0x00, 0x90, 0x57, 0x00, 0x20, 0xc2, 0x03, 0x00, 0x1a, 0x77, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x69, 0x6e, 0x73, 0x74, 0x5f, 0x70, 0x63, 0x6d, 0x78, 0x5f, 0x63, 0x6d, 0x6e,
        0x2e, 0x62, 0x69, 0x00, 0x60, 0x5b, 0x00, 0x10, 0x58, 0x02, 0x00, 0x74, 0xaa, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x6b, 0x69, 0x74, 0x5f, 0x70, 0x63, 0x6d, 0x78, 0x5f, 0x72, 0x70,
        0x67, 0x36, 0x38, 0x2e, 0x62, 0x00, 0xc0, 0x5d, 0x00, 0x20, 0xff, 0x02, 0x00, 0xd6, 0xb4,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x69, 0x6e, 0x73, 0x74, 0x5f, 0x70, 0x63, 0x6d, 0x78,
        0x5f, 0x72, 0x70, 0x67, 0x36, 0x38, 0x2e, 0x00, 0xc0, 0x60, 0x00, 0x10, 0x06, 0x00, 0x00,
        0x30, 0x29, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x71, 0x73, 0x70, 0x69, 0x5f, 0x76, 0x65,
        0x72, 0x5f, 0x64, 0x65, 0x66, 0x2e, 0x68, 0x00, 0x00, 0x00, 0xd0, 0x60, 0x00, 0x7b, 0x00,
        0x00, 0x00, 0x35, 0x52, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x69, 0x6e, 0x69, 0x74, 0x2e,
        0x6c, 0x7a, 0x73, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xe0, 0x60, 0x00,
        0x55, 0xc9, 0x0e, 0x00, 0xe9, 0x6b, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    ];

    // Exact first 0x230 bytes of RPG69_C1C_up.bin (32-byte wrapper + QSPI header + 16 TOC entries).
    const C1C_HDR: [u8; 0x230] = [
        0x30, 0xff, 0x3f, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x51, 0x53, 0x50, 0x49, 0x20, 0x00, 0x00, 0x00, 0x20, 0x00, 0x00, 0x00, 0x10,
        0x00, 0x00, 0x00, 0x77, 0x72, 0x6f, 0x6d, 0x49, 0x6e, 0x66, 0x6f, 0x5f, 0x4b, 0x59, 0x30,
        0x32, 0x32, 0x2e, 0x62, 0x00, 0x10, 0x00, 0x00, 0x40, 0x00, 0x00, 0x00, 0x03, 0x02, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x74, 0x6f, 0x6e, 0x65, 0x5f, 0x70, 0x63, 0x6d, 0x78, 0x5f,
        0x74, 0x65, 0x73, 0x74, 0x2e, 0x62, 0x00, 0x20, 0x00, 0x00, 0xe4, 0x10, 0x00, 0x00, 0xce,
        0xa6, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x6d, 0x65, 0x74, 0x72, 0x6f, 0x6e, 0x6f, 0x6d,
        0x65, 0x2e, 0x62, 0x69, 0x6e, 0x00, 0x00, 0x00, 0x00, 0x40, 0x00, 0x00, 0x08, 0x19, 0x00,
        0x00, 0x58, 0x19, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x6b, 0x69, 0x74, 0x5f, 0x70, 0x63,
        0x6d, 0x78, 0x5f, 0x6d, 0x65, 0x74, 0x72, 0x6f, 0x2e, 0x62, 0x00, 0x60, 0x00, 0x00, 0x20,
        0x0d, 0x00, 0x00, 0xa7, 0x37, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x69, 0x6e, 0x73, 0x74,
        0x5f, 0x70, 0x63, 0x6d, 0x78, 0x5f, 0x6d, 0x65, 0x74, 0x72, 0x6f, 0x2e, 0x00, 0x70, 0x00,
        0x00, 0xc0, 0x17, 0x00, 0x00, 0x3f, 0x20, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x73, 0x70,
        0x66, 0x5f, 0x6d, 0x75, 0x73, 0x65, 0x5f, 0x63, 0x6d, 0x6e, 0x2e, 0x62, 0x69, 0x6e, 0x00,
        0x90, 0x00, 0x00, 0x50, 0xff, 0x03, 0x00, 0x2a, 0x55, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x77, 0x70, 0x66, 0x5f, 0x6d, 0x75, 0x73, 0x65, 0x5f, 0x63, 0x6d, 0x6e, 0x2e, 0x62, 0x69,
        0x6e, 0x00, 0x90, 0x04, 0x00, 0x20, 0xab, 0x02, 0x00, 0x89, 0x75, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x73, 0x70, 0x66, 0x5f, 0x6d, 0x75, 0x73, 0x65, 0x5f, 0x73, 0x6e, 0x73, 0x79,
        0x6e, 0x2e, 0x62, 0x00, 0x40, 0x07, 0x00, 0x70, 0x7b, 0x01, 0x00, 0xd4, 0x5e, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x77, 0x70, 0x66, 0x5f, 0x6d, 0x75, 0x73, 0x65, 0x5f, 0x73, 0x6e,
        0x73, 0x79, 0x6e, 0x2e, 0x62, 0x00, 0xc0, 0x08, 0x00, 0xc0, 0x41, 0x01, 0x00, 0x38, 0x77,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x73, 0x70, 0x66, 0x5f, 0x6d, 0x75, 0x73, 0x65, 0x5f,
        0x61, 0x78, 0x5f, 0x6a, 0x64, 0x2e, 0x62, 0x00, 0x10, 0x0a, 0x00, 0xe0, 0x92, 0x02, 0x00,
        0x13, 0x34, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x77, 0x70, 0x66, 0x5f, 0x6d, 0x75, 0x73,
        0x65, 0x5f, 0x61, 0x78, 0x5f, 0x6a, 0x64, 0x2e, 0x62, 0x00, 0xb0, 0x0c, 0x00, 0x30, 0xbd,
        0x01, 0x00, 0x77, 0x31, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x73, 0x70, 0x66, 0x5f, 0x6d,
        0x75, 0x73, 0x65, 0x5f, 0x72, 0x70, 0x67, 0x36, 0x38, 0x2e, 0x62, 0x00, 0x70, 0x0e, 0x00,
        0x40, 0x87, 0x03, 0x00, 0xfc, 0xa2, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x77, 0x70, 0x66,
        0x5f, 0x6d, 0x75, 0x73, 0x65, 0x5f, 0x72, 0x70, 0x67, 0x36, 0x38, 0x2e, 0x62, 0x00, 0x00,
        0x12, 0x00, 0x30, 0x44, 0x02, 0x00, 0x04, 0xac, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x73,
        0x70, 0x66, 0x5f, 0x6d, 0x75, 0x73, 0x65, 0x5f, 0x6d, 0x65, 0x74, 0x72, 0x6f, 0x2e, 0x62,
        0x00, 0x50, 0x14, 0x00, 0xf0, 0x0d, 0x00, 0x00, 0xbe, 0x99, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x77, 0x70, 0x66, 0x5f, 0x6d, 0x75, 0x73, 0x65, 0x5f, 0x6d, 0x65, 0x74, 0x72, 0x6f,
        0x2e, 0x62, 0x00, 0x60, 0x14, 0x00, 0xf0, 0x01, 0x00, 0x00, 0x08, 0x7d, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x71, 0x73, 0x70, 0x69, 0x5f, 0x76, 0x65, 0x72, 0x5f, 0x64, 0x65, 0x66,
        0x2e, 0x68, 0x00, 0x00, 0x00, 0x70, 0x14, 0x00, 0x7b, 0x00, 0x00, 0x00, 0x35, 0x52, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00,
    ];

    const VER_DEF_BYTES: &[u8] = b"// QSPI Version\r\nT(TARGET,    PCM-EX)\r\nT(PRM_VER,   0.039)\r\nT(QSPI_DATA, 0.058)\r\nT(PCMEX_WAVE, 0.13)\r\nT(PCMX_WAVE,  0.09)\r\n";

    #[test]
    fn header_wrapped_and_unwrapped_validation() {
        let h_wrap = QspiHeader::parse(&C0C_HDR).unwrap();
        assert_eq!(h_wrap.qspi_off, 0x20);
        assert_eq!(h_wrap.payload_len, Some(0x007F_FFB0));
        assert_eq!(h_wrap.header_size, 0x20);
        assert_eq!(h_wrap.entry_size, 0x20);
        assert_eq!(h_wrap.num_files, 12);
        assert_eq!(h_wrap.toc_byte_range(), (0x30, 12 * 0x20));

        // Unwrapped (+0x00) header also parses identically.
        let h_raw = QspiHeader::parse(&C0C_HDR[0x20..]).unwrap();
        assert_eq!(h_raw.qspi_off, 0);
        assert_eq!(h_raw.payload_len, None);
        assert_eq!(h_raw.num_files, 12);

        // Reject truncated, bad magic, bad entry_size, zero num_files.
        assert_eq!(QspiHeader::parse(&[0u8; 8]), Err(QspiError::Truncated));
        let mut bad = [0u8; 0x30];
        assert_eq!(QspiHeader::parse(&bad), Err(QspiError::BadMagic));
        bad[0..4].copy_from_slice(b"QSPI");
        bad[8..12].copy_from_slice(&0x18u32.to_le_bytes());
        bad[12..16].copy_from_slice(&1u32.to_le_bytes());
        assert_eq!(QspiHeader::parse(&bad), Err(QspiError::BadEntrySize));
        bad[8..12].copy_from_slice(&0x20u32.to_le_bytes());
        bad[12..16].copy_from_slice(&0u32.to_le_bytes());
        assert_eq!(QspiHeader::parse(&bad), Err(QspiError::EmptyToc));
    }

    #[test]
    fn c0c_and_c1c_toc_lookups() {
        let c0c = QspiArchive::parse(&C0C_HDR).unwrap();
        assert_eq!(c0c.len(), 12);

        let (_, tone) = c0c.find("tone_pcmx_cmn.bin").unwrap();
        assert_eq!(tone.name_str(), "tone_pcmx_cmn.bi");
        assert_eq!(tone.offset, 0x1000);
        assert_eq!(tone.length, 1_198_624);
        assert_eq!(tone.checksum, 0x5DFE);

        assert!(c0c.find("kit_pcmx_rpg68.bin").is_some());
        let (_, ver) = c0c.find("qspi_ver_def.h").unwrap();
        assert_eq!(ver.offset, 0x60D000);
        assert_eq!(ver.length, 123);
        assert_eq!(ver.checksum, 0x5235);

        let init = c0c.find_init_lzs().unwrap();
        assert_eq!(init.offset, 0x60E000);
        assert_eq!(init.length, 969_045);
        assert_eq!(init.checksum, 0x6BE9);

        let c1c = QspiArchive::parse(&C1C_HDR).unwrap();
        assert_eq!(c1c.len(), 16);
        assert!(c1c.find("wpf_muse_cmn.bin").is_some());
        assert!(c1c.find("spf_muse_rpg68.bin").is_some());
        assert!(c1c.find("wromInfo_KY022.bin").is_some());
        assert!(c1c.find("metronome.bin").is_some());
        assert!(c1c.find_init_lzs().is_none());
    }

    #[test]
    fn qspi_name_eq_edge_cases() {
        let mut slot = *b"tone_pcmx_cmn.bi";
        assert!(qspi_name_eq(&slot, b"TONE_PCMX_CMN.BIN"));
        assert!(qspi_name_eq(&slot, b"tone_pcmx_cmn.bi"));
        assert!(!qspi_name_eq(&slot, b"tone_pcmx_cmn.b"));

        slot = *b"init.lzs\0\0\0\0\0\0\0\0";
        assert!(qspi_name_eq(&slot, b"INIT.LZS"));
        assert!(!qspi_name_eq(&slot, b"init.lz"));
        assert!(!qspi_name_eq(&slot, b"init.lzsx"));

        // Control and high bytes normalize to '_'.
        let ctrl_slot = *b"a\x01b\x7Fc\0\0\0\0\0\0\0\0\0\0\0";
        assert!(qspi_name_eq(&ctrl_slot, b"A_B_C"));
    }

    #[test]
    fn sum16le_and_synthetic_archive_regions() {
        // Odd length: [0x01, 0x02, 0x03] => 0x0201 + 0x0003 = 0x0204.
        assert_eq!(sum16le(&[0x01, 0x02, 0x03]), 0x0204);

        // Build a synthetic 2-entry archive where entry 0 has odd length 3 inside a 6-byte region
        // with non-zero padding in the region tail.
        let mut buf = [0u8; 0x20 + 0x10 + 0x40 + 10];
        let total_len = buf.len() as u32;
        let q = 0x20;
        buf[0..4].copy_from_slice(&total_len.to_le_bytes());
        buf[q..q + 4].copy_from_slice(b"QSPI");
        buf[q + 4..q + 8].copy_from_slice(&0x20u32.to_le_bytes());
        buf[q + 8..q + 12].copy_from_slice(&0x20u32.to_le_bytes());
        buf[q + 12..q + 16].copy_from_slice(&2u32.to_le_bytes());

        // Entry 0: "a.bin", off=0x50, len=3, region [0x50..0x56)
        let e0 = q + 0x10;
        buf[e0..e0 + 5].copy_from_slice(b"a.bin");
        buf[e0 + 16..e0 + 20].copy_from_slice(&0x50u32.to_le_bytes());
        buf[e0 + 20..e0 + 24].copy_from_slice(&3u32.to_le_bytes());

        // Entry 1: "b.bin", off=0x56, len=3, region [0x56..0x5A)
        let e1 = e0 + 0x20;
        buf[e1..e1 + 5].copy_from_slice(b"b.bin");
        buf[e1 + 16..e1 + 20].copy_from_slice(&0x56u32.to_le_bytes());
        buf[e1 + 20..e1 + 24].copy_from_slice(&3u32.to_le_bytes());

        buf[q + 0x50..q + 0x56].copy_from_slice(&[0x11, 0x22, 0x33, 0x44, 0x55, 0x66]);
        buf[q + 0x56..q + 0x5A].copy_from_slice(&[0x01, 0x02, 0x03, 0xFF]);

        let c0 = sum16le(&buf[q + 0x50..q + 0x56]) as u32;
        let c1 = sum16le(&buf[q + 0x56..q + 0x5A]) as u32;
        buf[e0 + 24..e0 + 28].copy_from_slice(&c0.to_le_bytes());
        buf[e1 + 24..e1 + 28].copy_from_slice(&c1.to_le_bytes());

        let arc = QspiArchive::parse(&buf).unwrap();
        let f0 = arc.file_bytes(&arc.entry(0).unwrap()).unwrap();
        assert_eq!(f0, &[0x11, 0x22, 0x33]);
        assert_ne!(sum16le(f0), c0 as u16);
        assert!(arc.verify_entry_checksum(0, 0x5A));
        assert!(arc.verify_entry_checksum(1, 0x5A));
        assert!(!arc.verify_entry_checksum(1, 0x59));

        let mut cur = StreamCursor::new(0x0100_1000, 10);
        assert_eq!(cur.next_chunk(4), Some((0x0100_1000, 4)));
        assert_eq!(cur.next_chunk(4), Some((0x0100_1004, 4)));
        assert_eq!(cur.next_chunk(4), Some((0x0100_1008, 2)));
        assert_eq!(cur.next_chunk(4), None);
    }

    #[test]
    fn qspi_ver_def_parser() {
        assert_eq!(VER_DEF_BYTES.len(), 123);
        let tbl = QspiVerTable::parse(VER_DEF_BYTES);
        assert_eq!(tbl.entries().len(), 5);
        assert_eq!(tbl.get("TARGET"), Some("PCM-EX"));
        assert_eq!(tbl.get("PRM_VER"), Some("0.039"));
        assert_eq!(tbl.get("QSPI_DATA"), Some("0.058"));
        assert_eq!(tbl.get("PCMEX_WAVE"), Some("0.13"));
        assert_eq!(tbl.get("PCMX_WAVE"), Some("0.09"));

        // LF-only, empty arg T(,val) skipped, // comments skipped, >8 entries capped.
        let edge = b"// cmt T(NO,PE)\nT(,SKIP)\nT(A,1)\nT(B,2)\nT(C,3)\nT(D,4)\nT(E,5)\nT(F,6)\nT(G,7)\nT(H,8)\nT(I,9)\n";
        let tbl2 = QspiVerTable::parse(edge);
        assert_eq!(tbl2.entries().len(), 8);
        assert_eq!(tbl2.get("A"), Some("1"));
        assert_eq!(tbl2.get("H"), Some("8"));
        assert_eq!(tbl2.get("I"), None);

        // >15-char token aborts immediately.
        let too_long = b"T(OK,1)\nT(ABCDEFGHIJKLMNOP,2)\nT(AFTER,3)\n";
        let tbl3 = QspiVerTable::parse(too_long);
        assert_eq!(tbl3.entries().len(), 1);
        assert_eq!(tbl3.get("OK"), Some("1"));
        assert_eq!(tbl3.get("AFTER"), None);
    }
}

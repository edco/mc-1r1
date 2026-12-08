//! Zero-copy parsers for Roland Muse / PCMX sound tables (`wpf_muse_*`, `spf_muse_*`,
//! `inst_pcmx_*`, `metronome.bin`, `wromInfo_KY022.bin`).
//!
//! Vendor oracles (`App1_Main_decrypted.bin`, Core 1 ITCM):
//! - `FileRecRead35Chain` (`0x0110_D54A`): `0x1C` header + `metronome.bin` Type-3 → Type-5 chain.
//! - `CurveParamApply` (`0x0110_D96A`): 0-based `wpf_muse` lookup.
//! - `CurveParamCalc` (`0x0110_D9B8`): 1-based `spf_muse` lookup (`slot = idx - 1`).
//! - `InstPcmxSlotRead` (`0x0110_DCC6`): `0xD8`-byte `inst_pcmx` record parser.
//! - `WromKy022SlotRead` (`0x0110_DA1A`) / `WromKy022SlotCnt` (`0x0110_DA4A`): `wromInfo_KY022.bin`.

/// Size of the common table container header (`0x1C` = 28 bytes).
pub const TABLE_HEADER_LEN: usize = 0x1C;
/// Optional zero-filled QSPI extraction wrapper preceding the `0x1C` header.
pub const TABLE_WRAPPER_LEN: usize = 0x20;

pub const WPF_REC_SIZE: usize = 0x24;
pub const SPF_REC_SIZE: usize = 0x110;
pub const INST_REC_SIZE: usize = 0xD8;
pub const WROM_INFO_REC_SIZE: usize = 0x10;

/// Validated Wave-Bus address ranges (prevents `0x4110_00E4` hardware latch).
pub const ERAM_BUS_START: u32 = 0x0000_0000;
pub const ERAM_BUS_END: u32 = 0x03FF_FFFF;
pub const WROM_BUS_START: u32 = 0x1000_0000;
pub const WROM_BUS_END: u32 = 0x1FFF_FFFF;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
pub enum TableType {
    Wpf = 1,
    Spf = 2,
    Inst = 3,
    Tone = 4,
    Kit = 5,
}

impl TableType {
    pub const fn from_u16(v: u16) -> Option<Self> {
        match v {
            1 => Some(Self::Wpf),
            2 => Some(Self::Spf),
            3 => Some(Self::Inst),
            4 => Some(Self::Tone),
            5 => Some(Self::Kit),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableError {
    Truncated,
    BadHeader,
    TypeMismatch,
    BadRecordSize,
    OutOfBounds,
}

#[inline]
fn le_u16(buf: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([buf[off], buf[off + 1]])
}

#[inline]
fn le_i16(buf: &[u8], off: usize) -> i16 {
    i16::from_le_bytes([buf[off], buf[off + 1]])
}

#[inline]
fn le_u32(buf: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}

/// Common 28-byte (`0x1C`) container header used by `wpf_*`, `spf_*`, `inst_*`, `tone_*`, `kit_*`,
/// and `metronome.bin`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableHeader {
    /// Byte offset where this `0x1C` header starts (`0x00` or `0x20` if zero-wrapped).
    pub base_off: usize,
    pub table_type: TableType,
    pub version: u16,
    pub header_size: u32,
    pub body_size: u32,
    pub sub_flags: u32,
    pub record_count: u16,
    pub reserved: u16,
    pub data_offset: u32,
    pub record_size: u32,
}

impl TableHeader {
    /// Parse a `0x1C` container header at `buf[0..]` (or after a `0x20`-byte zero wrapper).
    pub fn parse(buf: &[u8]) -> Result<Self, TableError> {
        if buf.len() < TABLE_HEADER_LEN {
            return Err(TableError::Truncated);
        }
        let base_off = if le_u16(buf, 0) == 0 {
            if buf.len() < TABLE_WRAPPER_LEN + TABLE_HEADER_LEN {
                return Err(TableError::Truncated);
            }
            TABLE_WRAPPER_LEN
        } else {
            0
        };
        Self::parse_at(buf, base_off)
    }

    /// Parse a `0x1C` container header at an explicit byte offset `base_off`.
    pub fn parse_at(buf: &[u8], base_off: usize) -> Result<Self, TableError> {
        if buf.len().saturating_sub(base_off) < TABLE_HEADER_LEN {
            return Err(TableError::Truncated);
        }
        let h = &buf[base_off..];
        let table_type = TableType::from_u16(le_u16(h, 0)).ok_or(TableError::BadHeader)?;
        let version = le_u16(h, 2);
        let header_size = le_u32(h, 4);
        let body_size = le_u32(h, 8);
        let sub_flags = le_u32(h, 12);
        let record_count = le_u16(h, 16);
        let reserved = le_u16(h, 18);
        let data_offset = le_u32(h, 20);
        let record_size = le_u32(h, 24);

        if header_size != 0x10 {
            return Err(TableError::BadHeader);
        }

        Ok(Self {
            base_off,
            table_type,
            version,
            header_size,
            body_size,
            sub_flags,
            record_count,
            reserved,
            data_offset,
            record_size,
        })
    }

    /// Offset relative to `base_off` where record `0` begins (`header_size + data_offset`).
    pub const fn records_start(&self) -> usize {
        (self.header_size + self.data_offset) as usize
    }

    /// Absolute byte offset in the buffer where record `0` begins.
    pub const fn abs_records_start(&self) -> usize {
        self.base_off + self.records_start()
    }

    /// Offset relative to `base_off` of the next chained chunk (`header_size + body_size`).
    pub const fn next_chunk_offset(&self) -> usize {
        (self.header_size + self.body_size) as usize
    }

    /// Locate a chunk of `target` type (following `FileRecRead35Chain` Type-3 → Type-5 chains).
    pub fn find_chained_type(buf: &[u8], target: TableType) -> Result<Self, TableError> {
        let first = Self::parse(buf)?;
        if first.table_type == target {
            return Ok(first);
        }
        let mut cur = first;
        // Guard against malformed loops: at most 4 chained hops.
        for _ in 0..4 {
            let next_off = cur
                .base_off
                .checked_add(cur.next_chunk_offset())
                .ok_or(TableError::OutOfBounds)?;
            if next_off >= buf.len() {
                break;
            }
            cur = Self::parse_at(buf, next_off)?;
            if cur.table_type == target {
                return Ok(cur);
            }
        }
        Err(TableError::TypeMismatch)
    }
}

/// Muse Wave-ROM / QSPI sound bank IDs (`AppSvcKickA` `0x612D_619C`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i16)]
pub enum MuseBank {
    Metro = 4,
    Cmn = 8,
    Snsyn = 10,
    AxJd = 11,
    Rpg68 = 21,
}

impl MuseBank {
    pub const fn from_id(id: i16) -> Option<Self> {
        match id {
            4 => Some(Self::Metro),
            8 => Some(Self::Cmn),
            10 => Some(Self::Snsyn),
            11 => Some(Self::AxJd),
            21 => Some(Self::Rpg68),
            _ => None,
        }
    }

    pub const fn file_suffix(self) -> &'static str {
        match self {
            Self::Metro => "metro",
            Self::Cmn => "cmn",
            Self::Snsyn => "snsyn",
            Self::AxJd => "ax_jd",
            Self::Rpg68 => "rpg68",
        }
    }
}

/// Single `wpf_muse_*` record (`0x24` = 36 bytes, 0-based indexing).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WpfRecord {
    pub dsp_ctrl: u32,
    pub wave_start: u32,
    pub loop_start: u32,
    pub wave_end: u32,
    pub rom_bank: u8,
    pub root_key: u8,
    pub gain: u16,
    pub dsp_param: u32,
    pub fine_tune_1: i16,
    pub fine_tune_2: i16,
    pub reserved_1c: u32,
    pub reserved_20: u32,
}

impl WpfRecord {
    pub fn parse(buf: &[u8]) -> Result<Self, TableError> {
        if buf.len() < WPF_REC_SIZE {
            return Err(TableError::Truncated);
        }
        Ok(Self {
            dsp_ctrl: le_u32(buf, 0x00),
            wave_start: le_u32(buf, 0x04),
            loop_start: le_u32(buf, 0x08),
            wave_end: le_u32(buf, 0x0C),
            rom_bank: buf[0x10],
            root_key: buf[0x11],
            gain: le_u16(buf, 0x12),
            dsp_param: le_u32(buf, 0x14),
            fine_tune_1: le_i16(buf, 0x18),
            fine_tune_2: le_i16(buf, 0x1A),
            reserved_1c: le_u32(buf, 0x1C),
            reserved_20: le_u32(buf, 0x20),
        })
    }

    /// Compute and validate the Wave-Bus base address (`0x4118_4004`) for this descriptor.
    ///
    /// Returns `None` if `addr` falls outside ERAM (`0x0000_0000..=0x03FF_FFFF`) and Wave ROM
    /// (`0x1000_0000..=0x1FFF_FFFF`), or if `wave_start > wave_end` (preventing the `0x4110_00E4` latch).
    pub fn wave_bus_addr(&self, partition_base: u32) -> Option<u32> {
        if self.wave_start > self.wave_end {
            return None;
        }
        let bank_off = (self.rom_bank as u32).checked_mul(0x0100_0000)?;
        let addr = partition_base.checked_add(bank_off)?;
        let in_eram = (ERAM_BUS_START..=ERAM_BUS_END).contains(&addr);
        let in_wrom = (WROM_BUS_START..=WROM_BUS_END).contains(&addr);
        if in_eram || in_wrom {
            Some(addr)
        } else {
            None
        }
    }
}

/// Zero-copy `wpf_muse_*` table view.
#[derive(Clone, Copy, Debug)]
pub struct WpfTable<'a> {
    header: TableHeader,
    data: &'a [u8],
}

impl<'a> WpfTable<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, TableError> {
        let header = TableHeader::parse(data)?;
        if header.table_type != TableType::Wpf {
            return Err(TableError::TypeMismatch);
        }
        if header.record_size as usize != WPF_REC_SIZE {
            return Err(TableError::BadRecordSize);
        }
        let end = header
            .abs_records_start()
            .checked_add((header.record_count as usize) * WPF_REC_SIZE)
            .ok_or(TableError::OutOfBounds)?;
        if end > data.len() {
            return Err(TableError::Truncated);
        }
        Ok(Self { header, data })
    }

    pub const fn len(&self) -> usize {
        self.header.record_count as usize
    }

    pub const fn is_empty(&self) -> bool {
        self.header.record_count == 0
    }

    pub fn get(&self, idx: usize) -> Option<WpfRecord> {
        if idx >= self.len() {
            return None;
        }
        let off = self.header.abs_records_start() + idx * WPF_REC_SIZE;
        WpfRecord::parse(&self.data[off..off + WPF_REC_SIZE]).ok()
    }
}

/// Zero-copy `spf_muse_*` record (`0x110` = 272 bytes).
#[derive(Clone, Copy, Debug)]
pub struct SpfRecord<'a> {
    raw: &'a [u8; SPF_REC_SIZE],
}

impl<'a> SpfRecord<'a> {
    pub fn parse(buf: &'a [u8]) -> Result<Self, TableError> {
        let raw: &'a [u8; SPF_REC_SIZE] = buf
            .get(..SPF_REC_SIZE)
            .ok_or(TableError::Truncated)?
            .try_into()
            .map_err(|_| TableError::Truncated)?;
        Ok(Self { raw })
    }

    pub fn name_str(&self) -> &str {
        let end = self.raw[0..16].iter().position(|&b| b == 0).unwrap_or(16);
        core::str::from_utf8(&self.raw[..end]).unwrap_or("").trim_end()
    }

    /// 0-based `wpf_muse` index for `midi_note` (`0..=127`).
    pub fn wpf_index(&self, midi_note: u8) -> Option<u16> {
        if midi_note > 127 {
            return None;
        }
        let off = 0x10 + (midi_note as usize) * 2;
        Some(le_u16(self.raw, off))
    }
}

/// Zero-copy `spf_muse_*` table view (1-based lookup matching `CurveParamCalc`).
#[derive(Clone, Copy, Debug)]
pub struct SpfTable<'a> {
    header: TableHeader,
    data: &'a [u8],
}

impl<'a> SpfTable<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, TableError> {
        let header = TableHeader::parse(data)?;
        if header.table_type != TableType::Spf {
            return Err(TableError::TypeMismatch);
        }
        if header.record_size as usize != SPF_REC_SIZE {
            return Err(TableError::BadRecordSize);
        }
        let end = header
            .abs_records_start()
            .checked_add((header.record_count as usize) * SPF_REC_SIZE)
            .ok_or(TableError::OutOfBounds)?;
        if end > data.len() {
            return Err(TableError::Truncated);
        }
        Ok(Self { header, data })
    }

    pub const fn len(&self) -> usize {
        self.header.record_count as usize
    }

    pub const fn is_empty(&self) -> bool {
        self.header.record_count == 0
    }

    /// 1-based lookup (`CurveParamCalc 0x0110_D9B8`: `0` is rejected, `1..=len`).
    pub fn get_one_based(&self, idx_1based: u16) -> Option<SpfRecord<'a>> {
        if idx_1based == 0 {
            return None;
        }
        let idx = (idx_1based - 1) as usize;
        if idx >= self.len() {
            return None;
        }
        let off = self.header.abs_records_start() + idx * SPF_REC_SIZE;
        SpfRecord::parse(&self.data[off..off + SPF_REC_SIZE]).ok()
    }
}

/// Single `0x1C`-byte partial inside an `inst_pcmx_*` record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InstPartial {
    pub enable: u8,
    pub wave_src: u8,
    pub wave_bank: i16,
    pub wave_num_l: i16,
    pub wave_num_r: i16,
    pub wave_gain: i8,
    pub wave_flags: [u8; 3],
    pub coarse_tune: i8,
    pub fine_tune: i8,
    pub tune_pan: [u8; 3],
    pub level: u8,
    pub env_filter_ofst: [u8; 6],
    pub vel_lower: u8,
    pub vel_upper: u8,
    pub vel_fade_lower: u8,
    pub vel_fade_upper: u8,
}

impl InstPartial {
    pub fn parse(buf: &[u8]) -> Result<Self, TableError> {
        if buf.len() < 0x1C {
            return Err(TableError::Truncated);
        }
        Ok(Self {
            enable: buf[0x00],
            wave_src: buf[0x01],
            wave_bank: le_i16(buf, 0x02),
            wave_num_l: le_i16(buf, 0x04),
            wave_num_r: le_i16(buf, 0x06),
            wave_gain: buf[0x08] as i8,
            wave_flags: [buf[0x09], buf[0x0A], buf[0x0B]],
            coarse_tune: buf[0x0C] as i8,
            fine_tune: buf[0x0D] as i8,
            tune_pan: [buf[0x0E], buf[0x0F], buf[0x10]],
            level: buf[0x11],
            env_filter_ofst: [
                buf[0x12], buf[0x13], buf[0x14], buf[0x15], buf[0x16], buf[0x17],
            ],
            vel_lower: buf[0x18],
            vel_upper: buf[0x19],
            vel_fade_lower: buf[0x1A],
            vel_fade_upper: buf[0x1B],
        })
    }
}

/// Apply the `PatchRecParamCurveA`/`B` right-channel `+100` offset rule for `snsyn` (bank `10`).
pub const fn effective_spf_r(wave_bank: i16, wave_num_r: i16) -> Option<u16> {
    if wave_num_r <= 0 {
        return None;
    }
    let raw = wave_num_r as u16;
    if wave_bank == 10 {
        Some(raw + 100)
    } else {
        Some(raw)
    }
}

/// Single `inst_pcmx_*` record (`0xD8` = 216 bytes, 0-based indexing).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InstRecord {
    pub name: [u8; 16],
    pub category: u8,
    pub inst_level: u8,
    pub coarse_tune: i8,
    pub fine_tune: i8,
    pub common_params: [u8; 6],
    pub vel_range_sw: u8,
    pub pad_1b: u8,
    pub partials: [InstPartial; 4],
    pub synth_params: [u8; 76],
}

impl InstRecord {
    pub fn parse(buf: &[u8]) -> Result<Self, TableError> {
        if buf.len() < INST_REC_SIZE {
            return Err(TableError::Truncated);
        }
        let mut name = [0u8; 16];
        name.copy_from_slice(&buf[0x00..0x10]);
        let mut common_params = [0u8; 6];
        common_params.copy_from_slice(&buf[0x14..0x1A]);
        let partials = [
            InstPartial::parse(&buf[0x1C..0x38])?,
            InstPartial::parse(&buf[0x38..0x54])?,
            InstPartial::parse(&buf[0x54..0x70])?,
            InstPartial::parse(&buf[0x70..0x8C])?,
        ];
        let mut synth_params = [0u8; 76];
        synth_params.copy_from_slice(&buf[0x8C..0xD8]);

        Ok(Self {
            name,
            category: buf[0x10],
            inst_level: buf[0x11],
            coarse_tune: buf[0x12] as i8,
            fine_tune: buf[0x13] as i8,
            common_params,
            vel_range_sw: buf[0x1A],
            pad_1b: buf[0x1B],
            partials,
            synth_params,
        })
    }

    pub fn name_str(&self) -> &str {
        let end = self.name.iter().position(|&b| b == 0).unwrap_or(16);
        core::str::from_utf8(&self.name[..end]).unwrap_or("").trim_end()
    }
}

/// Zero-copy `inst_pcmx_*` table view.
#[derive(Clone, Copy, Debug)]
pub struct InstTable<'a> {
    header: TableHeader,
    data: &'a [u8],
}

impl<'a> InstTable<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, TableError> {
        let header = TableHeader::parse(data)?;
        if header.table_type != TableType::Inst {
            return Err(TableError::TypeMismatch);
        }
        if header.record_size as usize != INST_REC_SIZE {
            return Err(TableError::BadRecordSize);
        }
        let end = header
            .abs_records_start()
            .checked_add((header.record_count as usize) * INST_REC_SIZE)
            .ok_or(TableError::OutOfBounds)?;
        if end > data.len() {
            return Err(TableError::Truncated);
        }
        Ok(Self { header, data })
    }

    pub const fn len(&self) -> usize {
        self.header.record_count as usize
    }

    pub const fn is_empty(&self) -> bool {
        self.header.record_count == 0
    }

    pub fn get(&self, idx: usize) -> Option<InstRecord> {
        if idx >= self.len() {
            return None;
        }
        let off = self.header.abs_records_start() + idx * INST_REC_SIZE;
        InstRecord::parse(&self.data[off..off + INST_REC_SIZE]).ok()
    }
}

/// Entry inside `wromInfo_KY022.bin` (`0x10` bytes per slot).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WromInfoEntry {
    pub id: u32,
    pub partition_offset: u32,
}

/// Zero-copy parser for `wromInfo_KY022.bin` (16-byte descriptor header + 16-byte entries).
#[derive(Clone, Copy, Debug)]
pub struct WromInfoTable<'a> {
    base_off: usize,
    record_count: usize,
    data_offset: usize,
    data: &'a [u8],
}

impl<'a> WromInfoTable<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, TableError> {
        if data.len() < 16 {
            return Err(TableError::Truncated);
        }
        let base_off = if le_u32(data, 0) == 0 {
            if data.len() < TABLE_WRAPPER_LEN + 16 {
                return Err(TableError::Truncated);
            }
            TABLE_WRAPPER_LEN
        } else {
            0
        };
        let h = &data[base_off..];
        let record_count = le_u16(h, 0) as usize;
        let record_size = le_u32(h, 4) as usize;
        let data_offset = le_u32(h, 8) as usize;
        if record_size != WROM_INFO_REC_SIZE {
            return Err(TableError::BadRecordSize);
        }
        let end = base_off
            .checked_add(data_offset)
            .and_then(|v| v.checked_add(record_count * WROM_INFO_REC_SIZE))
            .ok_or(TableError::OutOfBounds)?;
        if end > data.len() {
            return Err(TableError::Truncated);
        }
        Ok(Self {
            base_off,
            record_count,
            data_offset,
            data,
        })
    }

    pub const fn len(&self) -> usize {
        self.record_count
    }

    pub const fn is_empty(&self) -> bool {
        self.record_count == 0
    }

    pub fn get(&self, idx: usize) -> Option<WromInfoEntry> {
        if idx >= self.record_count {
            return None;
        }
        let off = self.base_off + self.data_offset + idx * WROM_INFO_REC_SIZE;
        Some(WromInfoEntry {
            id: le_u32(self.data, off),
            partition_offset: le_u32(self.data, off + 4),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WPF_HDR_28: [u8; 28] = [
        0x01, 0x00, 0x11, 0x00, 0x10, 0x00, 0x00, 0x00, 0x10, 0xab, 0x02, 0x00, 0x00, 0x00, 0x00,
        0x00, 0xf9, 0x12, 0x00, 0x00, 0x0c, 0x00, 0x00, 0x00, 0x24, 0x00, 0x00, 0x00,
    ];
    const SPF_HDR_28: [u8; 28] = [
        0x02, 0x00, 0x20, 0x00, 0x10, 0x00, 0x00, 0x00, 0x3c, 0xff, 0x03, 0x00, 0x00, 0x00, 0x00,
        0x00, 0xc3, 0x03, 0x00, 0x00, 0x0c, 0x00, 0x00, 0x00, 0x10, 0x01, 0x00, 0x00,
    ];
    const INST_HDR_28: [u8; 28] = [
        0x03, 0x00, 0x12, 0x00, 0x10, 0x00, 0x00, 0x00, 0xf4, 0x57, 0x02, 0x00, 0x1d, 0x00, 0x00,
        0x00, 0xc7, 0x02, 0x00, 0x00, 0x0c, 0x00, 0x00, 0x00, 0xd8, 0x00, 0x00, 0x00,
    ];

    const WPF_CMN_0: [u8; 0x24] = [
        0x00, 0x09, 0x00, 0x08, 0x00, 0xe0, 0x7c, 0x18, 0x00, 0xbb, 0x36, 0x19, 0x00, 0x3b, 0x7a,
        0x19, 0x01, 0x21, 0x22, 0x67, 0x00, 0xb5, 0x00, 0x10, 0xd6, 0xff, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x78, 0x02, 0x21, 0x00,
    ];
    const WPF_CMN_9: [u8; 0x24] = [
        0x00, 0x09, 0x00, 0x08, 0x00, 0x21, 0x17, 0x9f, 0x00, 0x6b, 0xbf, 0x9f, 0x00, 0xa2, 0xff,
        0x9f, 0x00, 0x28, 0xc7, 0x61, 0x00, 0xb5, 0x00, 0x10, 0xfd, 0xff, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x78, 0x02, 0x21, 0x00,
    ];

    const INST_CMN_1: [u8; 0xD8] = [
        0x4a, 0x61, 0x7a, 0x7a, 0x20, 0x4b, 0x69, 0x63, 0x6b, 0x20, 0x31, 0x20, 0x20, 0x20, 0x20,
        0x20, 0x01, 0x7f, 0x3c, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x01, 0x00,
        0x08, 0x00, 0x15, 0x02, 0x00, 0x00, 0x03, 0x00, 0x01, 0x00, 0xff, 0x00, 0x00, 0x01, 0x01,
        0x7f, 0x00, 0x00, 0x00, 0x0c, 0x00, 0x00, 0x01, 0x7f, 0x00, 0x00, 0x01, 0x00, 0x08, 0x00,
        0x17, 0x02, 0x00, 0x00, 0x03, 0x00, 0x01, 0x00, 0xfe, 0x00, 0x00, 0x01, 0x01, 0x7f, 0x00,
        0x00, 0x00, 0x0c, 0x00, 0x00, 0x01, 0x7f, 0x00, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x01, 0x01, 0x7f, 0x00, 0x00, 0x00,
        0x0c, 0x00, 0x00, 0x01, 0x7f, 0x00, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x01, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x01, 0x01, 0x7f, 0x00, 0x00, 0x00, 0x0c, 0x00,
        0x00, 0x01, 0x7f, 0x00, 0x00, 0x01, 0x00, 0x06, 0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01,
        0x32, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0x03, 0xff, 0x03, 0xff, 0x03, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x49, 0x00, 0x90, 0x01, 0x00, 0x00, 0xff, 0x03, 0xff, 0x03,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    ];

    #[test]
    fn headers_and_metronome_chaining() {
        let w = TableHeader::parse(&WPF_HDR_28).unwrap();
        assert_eq!(w.table_type, TableType::Wpf);
        assert_eq!(w.version, 0x11);
        assert_eq!(w.record_count, 4857);
        assert_eq!(w.record_size, 0x24);

        let s = TableHeader::parse(&SPF_HDR_28).unwrap();
        assert_eq!(s.table_type, TableType::Spf);
        assert_eq!(s.version, 0x20);
        assert_eq!(s.record_count, 963);
        assert_eq!(s.record_size, 0x110);

        let i = TableHeader::parse(&INST_HDR_28).unwrap();
        assert_eq!(i.table_type, TableType::Inst);
        assert_eq!(i.version, 0x12);
        assert_eq!(i.record_count, 711);
        assert_eq!(i.record_size, 0xD8);

        // Chained metronome.bin: Type-3 (body_size = 0xBDC) -> Type-5 @ 0xBEC.
        let mut metro = [0u8; 0xBEC + 0x1C];
        metro[0..2].copy_from_slice(&3u16.to_le_bytes());
        metro[2..4].copy_from_slice(&0x12u16.to_le_bytes());
        metro[4..8].copy_from_slice(&0x10u32.to_le_bytes());
        metro[8..12].copy_from_slice(&0xBDCu32.to_le_bytes());
        metro[16..18].copy_from_slice(&14u16.to_le_bytes());
        metro[20..24].copy_from_slice(&0x0Cu32.to_le_bytes());
        metro[24..28].copy_from_slice(&0xD8u32.to_le_bytes());

        metro[0xBEC..0xBEC + 2].copy_from_slice(&5u16.to_le_bytes());
        metro[0xBEC + 2..0xBEC + 4].copy_from_slice(&0x12u16.to_le_bytes());
        metro[0xBEC + 4..0xBEC + 8].copy_from_slice(&0x10u32.to_le_bytes());
        metro[0xBEC + 8..0xBEC + 12].copy_from_slice(&0xD0Cu32.to_le_bytes());
        metro[0xBEC + 16..0xBEC + 18].copy_from_slice(&1u16.to_le_bytes());
        metro[0xBEC + 20..0xBEC + 24].copy_from_slice(&0x0Cu32.to_le_bytes());
        metro[0xBEC + 24..0xBEC + 28].copy_from_slice(&0xD00u32.to_le_bytes());

        let kit_hdr = TableHeader::find_chained_type(&metro, TableType::Kit).unwrap();
        assert_eq!(kit_hdr.base_off, 0xBEC);
        assert_eq!(kit_hdr.record_count, 1);
    }

    #[test]
    fn wpf_cmn_fixtures_and_wave_bus_bounds() {
        let w0 = WpfRecord::parse(&WPF_CMN_0).unwrap();
        assert_eq!(w0.dsp_ctrl, 0x0800_0900);
        assert_eq!(w0.wave_start, 0x187C_E000);
        assert_eq!(w0.loop_start, 0x1936_BB00);
        assert_eq!(w0.wave_end, 0x197A_3B00);
        assert_eq!(w0.rom_bank, 1);
        assert_eq!(w0.root_key, 33);
        assert_eq!(w0.gain, 0x6722);
        assert_eq!(w0.dsp_param, 0x1000_B500);
        assert_eq!(w0.fine_tune_1, -42);
        assert_eq!(w0.fine_tune_2, 0);

        let w9 = WpfRecord::parse(&WPF_CMN_9).unwrap();
        assert_eq!(w9.rom_bank, 0);
        assert_eq!(w9.root_key, 40);
        assert_eq!(w9.gain, 0x61C7);
        assert_eq!(w9.fine_tune_1, -3);
        assert_eq!(w9.wave_bus_addr(0x1400_0000), Some(0x1400_0000));
        assert_eq!(w9.wave_bus_addr(0x6180_0000), None);
    }

    #[test]
    fn spf_one_based_indexing() {
        let mut buf = [0u8; 0x1C + SPF_REC_SIZE];
        buf[0..2].copy_from_slice(&2u16.to_le_bytes());
        buf[2..4].copy_from_slice(&0x20u16.to_le_bytes());
        buf[4..8].copy_from_slice(&0x10u32.to_le_bytes());
        buf[8..12].copy_from_slice(&((0x0C + SPF_REC_SIZE) as u32).to_le_bytes());
        buf[16..18].copy_from_slice(&1u16.to_le_bytes());
        buf[20..24].copy_from_slice(&0x0Cu32.to_le_bytes());
        buf[24..28].copy_from_slice(&(SPF_REC_SIZE as u32).to_le_bytes());
        buf[0x1C..0x1C + 9].copy_from_slice(b"Piano 1 L");
        buf[0x1C + 0x10 + 60 * 2..0x1C + 0x10 + 61 * 2].copy_from_slice(&39u16.to_le_bytes());

        let tbl = SpfTable::parse(&buf).unwrap();
        assert!(tbl.get_one_based(0).is_none());
        let r1 = tbl.get_one_based(1).unwrap();
        assert_eq!(r1.name_str(), "Piano 1 L");
        assert_eq!(r1.wpf_index(60), Some(39));
        assert!(tbl.get_one_based(2).is_none());
    }

    #[test]
    fn inst_pcmx_fixture_and_snsyn_right_channel_rule() {
        let rec = InstRecord::parse(&INST_CMN_1).unwrap();
        assert_eq!(rec.name_str(), "Jazz Kick 1");
        assert_eq!(rec.category, 1);
        assert_eq!(rec.inst_level, 127);
        assert_eq!(rec.coarse_tune, 60);
        assert_eq!(rec.fine_tune, 0);
        assert_eq!(rec.vel_range_sw, 1);
        let p0 = rec.partials[0];
        assert_eq!(p0.enable, 1);
        assert_eq!(p0.wave_src, 0);
        assert_eq!(p0.wave_bank, 8);
        assert_eq!(p0.wave_num_l, 533);
        assert_eq!(p0.wave_num_r, 0);
        assert_eq!(p0.wave_gain, 3);
        assert_eq!(p0.coarse_tune, -1);
        assert_eq!(p0.level, 127);
        assert_eq!((p0.vel_lower, p0.vel_upper), (1, 127));

        assert_eq!(effective_spf_r(10, 5), Some(105));
        assert_eq!(effective_spf_r(10, 0), None);
        assert_eq!(effective_spf_r(8, 5), Some(5));
        assert_eq!(MuseBank::from_id(21), Some(MuseBank::Rpg68));
    }

    #[test]
    fn wrom_info_ky022_fixture() {
        let mut buf = [0u8; 0x40];
        buf[0..4].copy_from_slice(&2u32.to_le_bytes());
        buf[4..8].copy_from_slice(&0x10u32.to_le_bytes());
        buf[8..12].copy_from_slice(&0x20u32.to_le_bytes());
        // Entry 0: id=0, offset=0; Entry 1: id=1, offset=0x01D0_0000.
        buf[0x20..0x24].copy_from_slice(&0u32.to_le_bytes());
        buf[0x24..0x28].copy_from_slice(&0u32.to_le_bytes());
        buf[0x30..0x34].copy_from_slice(&1u32.to_le_bytes());
        buf[0x34..0x38].copy_from_slice(&0x01D0_0000u32.to_le_bytes());

        let tbl = WromInfoTable::parse(&buf).unwrap();
        assert_eq!(tbl.len(), 2);
        assert_eq!(
            tbl.get(0),
            Some(WromInfoEntry {
                id: 0,
                partition_offset: 0
            })
        );
        assert_eq!(
            tbl.get(1),
            Some(WromInfoEntry {
                id: 1,
                partition_offset: 0x01D0_0000
            })
        );
        assert_eq!(tbl.get(2), None);
    }
}

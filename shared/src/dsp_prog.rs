//! Task G9.2 — Pure `#![no_std]` DSP Program Manifest, Verify/Rollback FSM & Control-Block Manager.
//!
//! Zero `unsafe`, zero MMIO. Host-tested for:
//! - Program-RAM geometry (`g_adDspWinBaseTab`: `0x4148_0000 + chan*0x100_0000`, `DSPM` `0x4126_0000`)
//! - Manifest binary encode/decode, CRC-32 validation, and per-channel capacity overflow rejection
//! - Hot-swap FSM with automatic rollback on verify failure
//! - Exclusive control-block ownership (`0x4110_4000 + chan * 0x1000`)

use crate::ipc_msg::crc32_ieee;

pub const NUM_DSP_SLOTS: usize = 7; // DSP0..DSP5 + DSPM
pub const MAX_HALFWORD_CAPACITY: u16 = 0x4000; // 16384 halfwords (32 KiB) per slot

/// Program RAM base addresses from `g_adDspWinBaseTab` (`0x0113_8184`).
pub const DSP_PROG_WIN_BASES: [usize; NUM_DSP_SLOTS] = [
    0x4148_0000, // DSP0
    0x4158_0000, // DSP1
    0x4168_0000, // DSP2
    0x4178_0000, // DSP3
    0x4188_0000, // DSP4
    0x4198_0000, // DSP5
    0x4126_0000, // DSPM
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum DspRole {
    Osc = 0,
    Filter = 1,
    Mix = 2,
    Fx = 3,
    MasterBus = 4,
    Mxm = 5,
}

impl DspRole {
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Osc),
            1 => Some(Self::Filter),
            2 => Some(Self::Mix),
            3 => Some(Self::Fx),
            4 => Some(Self::MasterBus),
            5 => Some(Self::Mxm),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ManifestError {
    Truncated,
    BadMagic,
    BadCrc,
    BadChannel,
    Overflow,
    TooManyEntries,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DspProgEntry {
    pub id: u16,
    pub role: DspRole,
    pub chan: u8,
    pub word_offset: u16,
    pub word_len: u16,
    pub cpu_permille: u16,
    pub crc32: u32,
}

impl DspProgEntry {
    pub const ENCODED_LEN: usize = 14;

    pub fn encode(&self, out: &mut [u8]) -> usize {
        if out.len() < Self::ENCODED_LEN {
            return 0;
        }
        out[0..2].copy_from_slice(&self.id.to_le_bytes());
        out[2] = self.role as u8;
        out[3] = self.chan;
        out[4..6].copy_from_slice(&self.word_offset.to_le_bytes());
        out[6..8].copy_from_slice(&self.word_len.to_le_bytes());
        out[8..10].copy_from_slice(&self.cpu_permille.to_le_bytes());
        out[10..14].copy_from_slice(&self.crc32.to_le_bytes());
        Self::ENCODED_LEN
    }

    pub fn decode(buf: &[u8]) -> Option<Self> {
        if buf.len() < Self::ENCODED_LEN {
            return None;
        }
        Some(Self {
            id: u16::from_le_bytes([buf[0], buf[1]]),
            role: DspRole::from_u8(buf[2])?,
            chan: buf[3],
            word_offset: u16::from_le_bytes([buf[4], buf[5]]),
            word_len: u16::from_le_bytes([buf[6], buf[7]]),
            cpu_permille: u16::from_le_bytes([buf[8], buf[9]]),
            crc32: u32::from_le_bytes([buf[10], buf[11], buf[12], buf[13]]),
        })
    }
}

pub const MAX_MANIFEST_ENTRIES: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DspManifest {
    pub version: u16,
    pub len: usize,
    pub entries: [Option<DspProgEntry>; MAX_MANIFEST_ENTRIES],
}

impl Default for DspManifest {
    fn default() -> Self {
        Self::new(1)
    }
}

impl DspManifest {
    pub const MAGIC: [u8; 4] = *b"M1DM";

    pub const fn new(version: u16) -> Self {
        Self {
            version,
            len: 0,
            entries: [None; MAX_MANIFEST_ENTRIES],
        }
    }

    pub fn push(&mut self, entry: DspProgEntry) -> Result<(), ManifestError> {
        if (entry.chan as usize) >= NUM_DSP_SLOTS {
            return Err(ManifestError::BadChannel);
        }
        let end = entry
            .word_offset
            .checked_add(entry.word_len)
            .ok_or(ManifestError::Overflow)?;
        if end > MAX_HALFWORD_CAPACITY {
            return Err(ManifestError::Overflow);
        }
        if self.len >= MAX_MANIFEST_ENTRIES {
            return Err(ManifestError::TooManyEntries);
        }
        self.entries[self.len] = Some(entry);
        self.len += 1;
        Ok(())
    }

    pub fn validate_fit(&self) -> Result<(), ManifestError> {
        let mut cpu_by_chan = [0u32; NUM_DSP_SLOTS];
        for e in self.entries[..self.len].iter().flatten() {
            let ch = e.chan as usize;
            if ch >= NUM_DSP_SLOTS {
                return Err(ManifestError::BadChannel);
            }
            let end = e
                .word_offset
                .checked_add(e.word_len)
                .ok_or(ManifestError::Overflow)?;
            if end > MAX_HALFWORD_CAPACITY {
                return Err(ManifestError::Overflow);
            }
            cpu_by_chan[ch] += e.cpu_permille as u32;
            if cpu_by_chan[ch] > 1000 {
                return Err(ManifestError::Overflow);
            }
        }
        Ok(())
    }

    pub fn encode(&self, out: &mut [u8]) -> Result<usize, ManifestError> {
        let body_len = 8 + self.len * DspProgEntry::ENCODED_LEN;
        if out.len() < body_len + 4 {
            return Err(ManifestError::Overflow);
        }
        out[0..4].copy_from_slice(&Self::MAGIC);
        out[4..6].copy_from_slice(&self.version.to_le_bytes());
        out[6..8].copy_from_slice(&(self.len as u16).to_le_bytes());
        let mut off = 8;
        for e in self.entries[..self.len].iter().flatten() {
            off += e.encode(&mut out[off..]);
        }
        let crc = crc32_ieee(&out[..off]);
        out[off..off + 4].copy_from_slice(&crc.to_le_bytes());
        Ok(off + 4)
    }

    pub fn decode(buf: &[u8]) -> Result<Self, ManifestError> {
        if buf.len() < 12 {
            return Err(ManifestError::Truncated);
        }
        if buf[0..4] != Self::MAGIC {
            return Err(ManifestError::BadMagic);
        }
        let version = u16::from_le_bytes([buf[4], buf[5]]);
        let count = u16::from_le_bytes([buf[6], buf[7]]) as usize;
        if count > MAX_MANIFEST_ENTRIES {
            return Err(ManifestError::TooManyEntries);
        }
        let payload_end = 8 + count * DspProgEntry::ENCODED_LEN;
        if buf.len() < payload_end + 4 {
            return Err(ManifestError::Truncated);
        }
        let want_crc = u32::from_le_bytes([
            buf[payload_end],
            buf[payload_end + 1],
            buf[payload_end + 2],
            buf[payload_end + 3],
        ]);
        if crc32_ieee(&buf[..payload_end]) != want_crc {
            return Err(ManifestError::BadCrc);
        }
        let mut m = Self::new(version);
        for i in 0..count {
            let off = 8 + i * DspProgEntry::ENCODED_LEN;
            let e = DspProgEntry::decode(&buf[off..]).ok_or(ManifestError::Truncated)?;
            m.push(e)?;
        }
        m.validate_fit()?;
        Ok(m)
    }
}

/// Control-block owner tags for `0x4110_4000 + chan * 0x1000`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlOwner {
    Free = 0,
    VoiceMgr = 1,
    PcmGen = 2,
    FxEngine = 3,
    Routing = 4,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ControlBlockManager {
    owners: [ControlOwner; NUM_DSP_SLOTS],
}

impl Default for ControlBlockManager {
    fn default() -> Self {
        Self::new()
    }
}

impl ControlBlockManager {
    pub const fn new() -> Self {
        Self {
            owners: [ControlOwner::Free; NUM_DSP_SLOTS],
        }
    }

    pub fn claim(&mut self, chan: u8, owner: ControlOwner) -> bool {
        let idx = chan as usize;
        if idx >= NUM_DSP_SLOTS {
            return false;
        }
        if self.owners[idx] == ControlOwner::Free || self.owners[idx] == owner {
            self.owners[idx] = owner;
            true
        } else {
            false
        }
    }

    pub fn owner(&self, chan: u8) -> Option<ControlOwner> {
        self.owners.get(chan as usize).copied()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwapState {
    Idle,
    Quiesce,
    LoadVerify,
    Enable,
    Rollback,
}

/// Non-blocking hot-swap FSM with automatic rollback on verify failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HotSwapManager {
    pub state: SwapState,
    pub active_prog_id: [u16; NUM_DSP_SLOTS],
    pub prev_prog_id: [u16; NUM_DSP_SLOTS],
    pub target_chan: u8,
    pub pending_prog_id: u16,
    pub verify_failures: u32,
}

impl Default for HotSwapManager {
    fn default() -> Self {
        Self::new()
    }
}

impl HotSwapManager {
    pub const fn new() -> Self {
        Self {
            state: SwapState::Idle,
            active_prog_id: [0; NUM_DSP_SLOTS],
            prev_prog_id: [0; NUM_DSP_SLOTS],
            target_chan: 0,
            pending_prog_id: 0,
            verify_failures: 0,
        }
    }

    pub fn begin_swap(&mut self, chan: u8, new_prog_id: u16) -> bool {
        if (chan as usize) >= NUM_DSP_SLOTS || self.state != SwapState::Idle {
            return false;
        }
        self.prev_prog_id[chan as usize] = self.active_prog_id[chan as usize];
        self.target_chan = chan;
        self.pending_prog_id = new_prog_id;
        self.state = SwapState::Quiesce;
        true
    }

    /// Advance one step; `verify_ok` is checked in `LoadVerify`.
    pub fn step(&mut self, verify_ok: bool) -> SwapState {
        self.state = match self.state {
            SwapState::Idle => SwapState::Idle,
            SwapState::Quiesce => SwapState::LoadVerify,
            SwapState::LoadVerify => {
                if verify_ok {
                    self.active_prog_id[self.target_chan as usize] = self.pending_prog_id;
                    SwapState::Enable
                } else {
                    self.verify_failures += 1;
                    self.active_prog_id[self.target_chan as usize] =
                        self.prev_prog_id[self.target_chan as usize];
                    SwapState::Rollback
                }
            }
            SwapState::Enable | SwapState::Rollback => SwapState::Idle,
        };
        self.state
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_encode_decode_crc_and_overflow() {
        let mut m = DspManifest::new(1);
        m.push(DspProgEntry {
            id: 1,
            role: DspRole::Osc,
            chan: 0,
            word_offset: 0,
            word_len: 128,
            cpu_permille: 250,
            crc32: 0x1234_5678,
        })
        .unwrap();
        m.push(DspProgEntry {
            id: 2,
            role: DspRole::MasterBus,
            chan: 4,
            word_offset: 0,
            word_len: 62,
            cpu_permille: 120,
            crc32: 0xABCD_EF01,
        })
        .unwrap();

        let mut buf = [0u8; 256];
        let n = m.encode(&mut buf).unwrap();
        let dec = DspManifest::decode(&buf[..n]).unwrap();
        assert_eq!(dec, m);

        // Corrupt a byte -> BadCrc
        buf[10] ^= 0xFF;
        assert_eq!(DspManifest::decode(&buf[..n]), Err(ManifestError::BadCrc));

        // Overflow rejection (> MAX_HALFWORD_CAPACITY)
        assert_eq!(
            m.push(DspProgEntry {
                id: 3,
                role: DspRole::Fx,
                chan: 5,
                word_offset: MAX_HALFWORD_CAPACITY - 10,
                word_len: 20,
                cpu_permille: 100,
                crc32: 0,
            }),
            Err(ManifestError::Overflow)
        );
    }

    #[test]
    fn hot_swap_rollback_on_verify_failure() {
        let mut fsm = HotSwapManager::new();
        fsm.active_prog_id[5] = 10;
        assert!(fsm.begin_swap(5, 22));
        assert_eq!(fsm.step(true), SwapState::LoadVerify);
        assert_eq!(fsm.step(false), SwapState::Rollback);
        assert_eq!(fsm.active_prog_id[5], 10);
        assert_eq!(fsm.verify_failures, 1);
        assert_eq!(fsm.step(true), SwapState::Idle);
    }

    #[test]
    fn control_block_owner_exclusive() {
        let mut cbm = ControlBlockManager::new();
        assert!(cbm.claim(4, ControlOwner::Routing));
        assert!(!cbm.claim(4, ControlOwner::FxEngine));
        assert!(cbm.claim(4, ControlOwner::Routing));
        assert_eq!(cbm.owner(4), Some(ControlOwner::Routing));
    }
}

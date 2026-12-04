//! Audio crossbar router init — ESC2 router register write waves.
//!
//! Source: `docs/mmio_register_map.md` §19 (ledger #777). Kernel band
//! `0x6001ABB0..0x6001ADC8` (the `USB-ROUTER-INIT` of `8-track/8-TRACK.md`
//! §9.6), App1 file twin verified at content level `0x0101ABB0..0x0101ADC8`
//! (leading `str 0 → 0x424C4500` + pool words = the documented register
//! set; Ghidra labels in that span are blob-boundary artifacts — raw
//! disassembly is ground truth). Every router write goes through the
//! store veneer `RouterRegWrite 0x010220F0` (kernel `0x600220F0`),
//! literally `*r0 = r1; bx lr`.

/// Bit-band alias for `bit` of the byte at `addr` in the peripheral
/// band: `0x4200_0000 + (addr - 0x4000_0000) * 32 + bit * 4`
/// (verified against `memmap::PWR_SW_BITBAND`: `0x4002_6207` bit 1 ⇒
/// `0x424C_40E4`).
#[inline]
pub const fn bitband_alias(addr: u32, bit: u32) -> u32 {
    0x4200_0000 + (addr - 0x4000_0000) * 32 + bit * 4
}

/// Wave 1 clear bits (`0x0101ABB0`, cleared via direct `str 0`).
pub const WAVE1_CLEAR_BITS: [(u32, u32); 1] = [
    (0x4002_6228, 0), // alias 0x424C_4500
];

/// Wave 1 router writes (`0x0101ABB0`, all via the store veneer;
/// exact match to the 8-TRACK §9.6 hardware-verified list).
pub const WAVE1_WRITES: [(u32, u32); 5] = [
    (0x4002_6660, 0x800), // downmix L/R
    (0x4002_6684, 0xC01), // track 4
    (0x4002_6678, 0xC01), // track 3
    (0x4002_666C, 0xC01), // track 2
    (0x4002_6668, 0xC02), // track 1 (tail call)
];

/// Wave 2 enable bits (`0x0101AC6C`, set via bit-band `str 1`,
/// grouped ahead of each register-write group).
pub const WAVE2_ENABLE_BITS: [(u32, u32); 23] = [
    (0x4002_6200, 0),
    (0x4002_6200, 1),
    (0x4002_6200, 2),
    (0x4002_6200, 3),
    (0x4002_6208, 12),
    (0x4002_6208, 13),
    (0x4002_6210, 9),
    (0x4002_6218, 16),
    (0x4002_6218, 17),
    (0x4002_6218, 18),
    (0x4002_6218, 19),
    (0x4002_6218, 20),
    (0x4002_6220, 2),
    (0x4002_6220, 3),
    (0x4002_6228, 7),
    (0x4002_6228, 8),
    (0x4002_6228, 10),
    (0x4002_6228, 11),
    (0x4002_6248, 8),
    (0x4002_6248, 12),
    (0x4002_6248, 13),
    (0x4002_6248, 14),
    (0x4002_6248, 15),
];

/// Wave 2 router writes (`0x0101AC6C`, in stream order; `0x800` is the
/// internal-source selector materialized by `lsls r1,r0,#0xb` and by
/// `asrs r4,#0x13` on the register address itself). Net-state note:
/// 8-TRACK §9.6 lists `0x66B0/B4/B8 = 0xC01` and `0x66C0/64 = 0` as the
/// post-boot final state — later stock writers set those; this function
/// writes `0x800` to `0x66B0/66C0/66C4` (the `0x6688` DMA-FIFO caveat
/// is respected: stock writes only `0` there).
pub const WAVE2_WRITES: [(u32, u32); 24] = [
    (0x4002_6400, 0x800),
    (0x4002_6404, 0x800),
    (0x4002_6408, 0x800),
    (0x4002_640C, 0x800),
    (0x4002_6450, 0),
    (0x4002_6454, 0),
    (0x4002_6460, 6),
    (0x4002_64A0, 0x800),
    (0x4002_64A4, 0),
    (0x4002_64E4, 0x800),
    (0x4002_6540, 0x800),
    (0x4002_6544, 0),
    (0x4002_6548, 0),
    (0x4002_654C, 0),
    (0x4002_6550, 0),
    (0x4002_6588, 0x800),
    (0x4002_658C, 0),
    (0x4002_667C, 0x800),
    (0x4002_6680, 0),
    (0x4002_6688, 0),
    (0x4002_668C, 0),
    (0x4002_66B0, 0x800),
    (0x4002_66C0, 0x800),
    (0x4002_66C4, 0x800), // ×3 total (two repeats + tail call)
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bitband_alias_law() {
        // memmap::PWR_SW_BITBAND: 0x4002_6204 bit 25 = byte 0x4002_6207 bit 1.
        assert_eq!(bitband_alias(0x4002_6207, 1), 0x424C_40E4);
        // Wave 1 clear + first wave-2 enable.
        assert_eq!(bitband_alias(0x4002_6228, 0), 0x424C_4500);
        assert_eq!(bitband_alias(0x4002_6200, 0), 0x424C_4000);
        assert_eq!(bitband_alias(0x4002_6248, 8), 0x424C_4920);
    }

    #[test]
    fn router_write_waves() {
        // Wave 1 = the 8-TRACK §9.6 verified list.
        assert_eq!(WAVE1_WRITES[0], (0x4002_6660, 0x800));
        assert_eq!(WAVE1_WRITES[4], (0x4002_6668, 0xC02));
        assert_eq!(WAVE1_CLEAR_BITS[0], (0x4002_6228, 0));
        // Wave 2 stream order + DMA-FIFO caveat (0x6688 written 0 only).
        assert_eq!(WAVE2_WRITES.len(), 24);
        assert_eq!(WAVE2_WRITES[6], (0x4002_6460, 6));
        assert_eq!(WAVE2_WRITES[19], (0x4002_6688, 0));
        assert_eq!(WAVE2_WRITES[23], (0x4002_66C4, 0x800));
        assert_eq!(WAVE2_ENABLE_BITS.len(), 23);
        assert!(WAVE2_ENABLE_BITS.iter().all(|(a, b)| *b < 32));
    }
}

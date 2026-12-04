//! Audio crossbar router init — ESC2 router register write waves.
//!
//! Source: `docs/mmio_register_map.md` §19 (ledger #777). Kernel band
//! `0x6001ABB0..0x6001ADC8` (the `USB-ROUTER-INIT` of `8-track/8-TRACK.md`
//! §9.6), byte-verified at the SDRAM load row = `f:0x1ABB0..0x1ADC8`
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

// ---- Core 1 codec consumer path (register map §21, ledger #781) ---------
//
// The DSP program (sdram1) owns no codec MMIO: codec register writes
// ride the core-1 send path. `C1CodecRegWrite 0x6101B4C2=f:0x1B4E2`
// spins the SRAM busy flag `0x2008_3804`, arms control block
// `0x2009_C998` (`+4 := 2`, `+8 := 0`, `+C := 2`, `+0x14 := &{reg,val}`)
// and posts through `C1ChanSend 0x6101AAB4=f:0x1ACAE(channel 1)`:
// per-channel objects at table `0x2008_37F4+chan*4` / registration
// `0x2008_37FC+chan*4`, lane cell `0x4005_6000 + chan*0x400`
// (busy = `cell[+4] & 3`), vtable post `[[obj]] = obj[+0x20]`.
// Core 0 consumes the lane (the `AudioCtl*` mailbox band, #737) and
// performs the physical codec access.

/// Channel lane cell base (the send-path register window).
#[inline]
pub const fn chan_lane_cell(chan: u32) -> u32 {
    0x4005_6000 + chan * 0x400
}

/// The codec init pair sequence (`C1CodecInitSeq 0x6101B4F2/0x6101B5D0
/// = f:0x1B512/f:0x1B5F0`, 8-bit `(reg, value)` pairs; the block runs
/// twice — 30 sends total).
pub const CODEC_INIT_PAIRS: [(u8, u8); 15] = [
    (0x01, 0x00),
    (0x01, 0x80),
    (0x07, 0x8A),
    (0x08, 0x00),
    (0x09, 0xF0),
    (0x0F, 0x00),
    (0x10, 0x00),
    (0x13, 0x07),
    (0x16, 0x07),
    (0x29, 0xA2),
    (0x2B, 0x00),
    (0x25, 0xC0),
    (0x2F, 0x80),
    (0x40, 0x80),
    (0x33, 0x0D),
];

/// The core-1 router re-init direct writes
/// (`C1RouterReinit 0x6101B360..=f:0x1B380`, via `C1RegWrite
/// 0x6107D452=f:0x1D492` `(addr, value)`), stream order. Resolves the
/// §19 net-state caveat: the `0xC01`-class router values come from
/// core 1, not the kernel waves.
pub const C1_ROUTER_WRITES: [(u32, u32); 8] = [
    (0x4002_6454, 0xC01),
    (0x4002_6450, 0xC01),
    (0x4002_6CEC, 0),
    (0x4002_6CE8, 0),
    (0x4002_6D00, 1),
    (0x4002_6660, 0xC02),
    (0x4002_6664, 0xC02),
    (0x4002_666C, 0x801),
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

    #[test]
    fn codec_consumer_path() {
        // Ledger #781: lane cell law + init sequence shape.
        assert_eq!(chan_lane_cell(0), 0x4005_6000);
        assert_eq!(chan_lane_cell(1), 0x4005_6400);
        assert_eq!(chan_lane_cell(10), 0x4005_8800);
        assert_eq!(CODEC_INIT_PAIRS.len(), 15);
        assert_eq!(CODEC_INIT_PAIRS[0], (0x01, 0x00));
        assert_eq!(CODEC_INIT_PAIRS[9], (0x29, 0xA2));
        assert_eq!(CODEC_INIT_PAIRS[14], (0x33, 0x0D));
        assert_eq!(C1_ROUTER_WRITES[0], (0x4002_6454, 0xC01));
        assert_eq!(C1_ROUTER_WRITES[7], (0x4002_666C, 0x801));
        // Minefield law (§19): no 0x4002_6468/646C (poweroff) writes.
        assert!(C1_ROUTER_WRITES.iter().all(|(a, _)| *a != 0x4002_6468 && *a != 0x4002_646C));
    }
}

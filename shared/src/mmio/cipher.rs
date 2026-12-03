//! DES/3DES cipher engine `0x4002_0000` (register map §4).
//!
//! Boot-decryption FIFO pair: input at `+0x000`, output at `+0x200`
//! (`docs/boot_rom_analysis.md` §1.1, `docs/core0_boot_and_memory_architecture.md` §7).
//! Producer: DMAC0 ch2 (App0 boot path decrypts App1_Main into SDRAM).
//! App1-side runtime ping/pong pair: channel A → `0x4002_0000` (ping),
//! channel B → `0x4002_0200` (pong) (boot-tree cipher band).
//!
//! Streaming format: 32-bit DMA words; each 64-bit DES block = two 32-bit
//! words, byte-packed big-endian, **word-swapped** `[W1:W0]`.
//!
//! Census (band #719): FIFO cells referenced by the QSPI streaming legs
//! (`QspiWindowChunkXfer`, `QspiSpidXferEngine`, `SampleDmaChanInitSvc`);
//! a 14-cell **stream-config block** `0x4002_0400..0x438` is written by
//! `App0DspStreamSetup`, `QspiModeRegSet`, `App0SdramDmaIssue/Reset`,
//! `QspiDescSubmit` — the DMA/stream-mode setup surface beside the FIFOs
//! (per-cell semantics ride those plates).

use crate::memmap::CIPHER_BASE;

/// Cipher engine base (== `memmap::CIPHER_BASE`).
pub const CIPHER: usize = CIPHER_BASE;

/// Cipher input FIFO (DMA destination, 32-bit words).
pub const FIFO_IN: usize = CIPHER + 0x000;
/// Cipher output FIFO (DMA source, 32-bit words).
pub const FIFO_OUT: usize = CIPHER + 0x200;

/// Stream-config block base: 14 cells, `0x4002_0400..0x4002_0438`
/// (band #719 census; per-cell roles documented in the writer plates).
pub const STREAM_CFG: usize = CIPHER + 0x400;
pub const STREAM_CFG_END: usize = CIPHER + 0x438;

/// DES block = two 32-bit words, byte-packed big-endian, word-swapped:
/// a 64-bit block `[B0..B7]` streams as words `W1` (bytes B0..B3) then
/// `W0` (bytes B4..B7) (register map §4 streaming law).
#[inline(always)]
pub fn swap_words(block: [u8; 8]) -> [u32; 2] {
    let w0 = u32::from_be_bytes([block[4], block[5], block[6], block[7]]);
    let w1 = u32::from_be_bytes([block[0], block[1], block[2], block[3]]);
    [w1, w0]
}

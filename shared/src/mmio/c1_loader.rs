//! Core 1 image loader law (register map §23, ledger #783).
//!
//! The DSP program image (`sdram1`) is **self-extracting**: its entry
//! point `0x61000000=f:0x20` (Ghidra view = file + `0x61000000 − 0x20`)
//! walks a 10-record **load table** and calls a copy/fill/decompress
//! routine per record. That is why the audio setup functions
//! ([`crate::mmio::audio_router`]) have no BL callers — they run from
//! this table.
//!
//! Stub shape (`f:0x20..`): `adr r0,#0x28; ldm.w r0,{sl,fp}` reads the
//! table bounds as **offsets from the PC base** (`f:0x54`/`f:0x58`),
//! then `ldm.w sl!,{r0,r1,r2,r3}; tst r3,#1; [subne r3,r7,r3; orr r3,#1];
//! bx r3` calls each record's routine with `(r0, r1, r2)` = the record's
//! first three words. The Thumb-bit fixup leg (`tst r3,#1`) never fires
//! in this image: every routine field is an even, image-internal VA.

/// Record: `(src, dst, len, routine)` exactly as stored in the table.
pub type LoadRecord = (u32, u32, u32, u32);

/// The load table: bounds words at `f:0x54` = `0x389790` / `f:0x58` =
/// `0x389830` (offsets from the descriptor at `0x61000034`), i.e. 10
/// records at `0x6138_97C4=f:0x3897A4`.
pub const LOAD_TABLE: [LoadRecord; 10] = [
    (0x0113_8748, 0x2008_0000, 0x008C, MEMCPY),
    (0x0113_87D4, 0x2008_008C, 0x5B30, LZSS),
    (0x0113_B04C, 0xE004_3000, 0x0038, MEMCPY),
    (0x6138_9B14, 0x6140_0000, 0x0004, MEMCPY),
    (0x6138_9B18, 0x617F_FFFC, 0x0004, MEMCPY),
    (0x0113_B04C, 0x2008_5BBC, 0x2360C, MEMSET),
    (0x0113_B04C, 0x4004_8000, 0x0250, MEMSET),
    (0x0113_B084, 0xE004_3038, 0x03BC, MEMSET),
    (0x6138_9B18, 0x6140_0004, 0x6F550, MEMSET),
    (0x6138_9B18, 0x6170_0000, 0xAC40, MEMSET),
];

/// `0x61000098=f:0xB8` — word-wise copy (16B/8B/4B tails).
pub const MEMCPY: u32 = 0x6100_0098;
/// `0x6100003C=f:0x5C` — the LZSS leg ([`lzss`]).
pub const LZSS: u32 = 0x6100_003C;
/// `0x610000B4=f:0xD4` — zero fill (`r3..r6 := 0`, `r0` ignored).
pub const MEMSET: u32 = 0x6100_00B4;

/// The mailbox window the loader zero-fills (record 6, `0x250` bytes;
/// the CH5/CH2 core-0↔core-1 window of `docs/cross_core_protocol.md`).
pub const MAILBOX_WINDOW: u32 = 0x4004_8000;

/// Vendor LZSS (`C1Lzss 0x6100003C=f:0x5C`). Control byte `c`:
/// - literal run `(c & 7) - 1` bytes (when `c & 7 == 0` the run length
///   comes from the next byte, so `n - 1` literals);
/// - run length `m = c >> 4` (when `m == 0`, the next byte supplies it);
/// - `c & 8` set ⇒ one back-reference: offset byte `o`, copy `m + 3`
///   bytes from the output at `w - o` (when `w - o == 0` the ARM code
///   takes the zero leg and fills `m + 1` zeros);
/// - `c & 8` clear ⇒ fill `m + 1` zeros.
///
/// Decodes exactly `out.len()` bytes; panics if the source is
/// exhausted. The decompressed payload is coefficient data (floats),
/// not code — register map §23.
pub fn lzss(src: &[u8], out: &mut [u8]) {
    let (mut i, mut w) = (0usize, 0usize);
    while w < out.len() {
        let c = src[i];
        i += 1;
        let mut n = (c & 7) as usize;
        if n == 0 {
            n = src[i] as usize;
            i += 1;
        }
        let mut m = (c >> 4) as usize;
        if m == 0 {
            m = src[i] as usize;
            i += 1;
        }
        for _ in 0..n.saturating_sub(1) {
            out[w] = src[i];
            i += 1;
            w += 1;
            if w >= out.len() {
                return;
            }
        }
        if c & 8 != 0 {
            let o = src[i] as usize;
            i += 1;
            if w >= o && w - o > 0 {
                let mut p = w - o;
                for _ in 0..m + 3 {
                    let b = out[p];
                    out[w] = b;
                    p += 1;
                    w += 1;
                    if w >= out.len() {
                        return;
                    }
                }
            } else {
                for _ in 0..m + 1 {
                    out[w] = 0;
                    w += 1;
                    if w >= out.len() {
                        return;
                    }
                }
            }
        } else {
            for _ in 0..m + 1 {
                out[w] = 0;
                w += 1;
                if w >= out.len() {
                    return;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_table_shape() {
        // All routine fields are image-internal, even (no Thumb fixup).
        for (src, dst, len, rt) in LOAD_TABLE {
            assert_eq!(rt & 1, 0, "routine {rt:#x} carries the Thumb bit");
            assert!(matches!(rt, MEMCPY | LZSS | MEMSET), "unknown routine {rt:#x}");
            assert!(len > 0);
            let _ = (src, dst);
        }
        // Record 1 is the coefficient payload; record 6 clears the mailbox.
        assert_eq!(LOAD_TABLE[1], (0x0113_87D4, 0x2008_008C, 0x5B30, LZSS));
        assert_eq!(LOAD_TABLE[6].1, MAILBOX_WINDOW);
        assert_eq!(LOAD_TABLE[6].2, 0x250);
    }

    #[test]
    fn lzss_control_legs() {
        // Literal + zero legs: c = 0x23 => 2 literals, then m + 1 = 3 zeros.
        let mut out = [0xFFu8; 5];
        lzss(&[0x23, 0xAA, 0xBB], &mut out);
        assert_eq!(&out, &[0xAA, 0xBB, 0x00, 0x00, 0x00]);
        // Back-reference leg: c = 0x3B => 2 literals, then copy m + 3 = 6
        // bytes from the output window at w - 1 (in-place, overlapping).
        let mut out = [0u8; 8];
        lzss(&[0x3B, 0x11, 0x22, 0x01], &mut out);
        assert_eq!(&out, &[0x11, 0x22, 0x22, 0x22, 0x22, 0x22, 0x22, 0x22]);
        // Extended lengths: c = 0x00 => n from the next byte (3 => 2
        // literals), m from the next byte (2 => 3 zeros).
        let mut out = [0xFFu8; 5];
        lzss(&[0x00, 0x03, 0x02, 0x11, 0x22], &mut out);
        assert_eq!(&out, &[0x11, 0x22, 0x00, 0x00, 0x00]);
    }
}

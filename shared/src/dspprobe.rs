//! DSP4 probe postamble generation (task G9.5, rig substrate).
//!
//! Pure, host-tested address/postamble generation for the `C0Cmd::DspProbe`
//! context in `core1`. A probe runs staged program words on DSP4; the
//! postamble is what turns probe state into ARM-readable cells:
//!
//! * **Register mode** (`read_off` in bank 0, the historic probes): the
//!   fixed postamble stores `r0..r7` into DT40 cells `0x0010..0x0017`;
//!   the host reads cells `read_off..` from the DT40 IEEE/RAW mirrors
//!   (`0x4180_0000` / `0x4180_4000`, 0x800 words each, Vol. II ch.6 §1
//!   table rows 82/84).
//! * **Bank mode** (`read_off` carries bank bits, e.g. `0xC1F4` param
//!   window, `0xE930` hardware region, `0xA010` DPC window): the
//!   postamble first `ld`s the exact bank-addressed cells into `r0..r7`,
//!   then stores them to the bank-0 scratch cells `0x0010..` so the host
//!   mirror can see them. One probe reads at most 8 words (registers
//!   `r0..r7`); longer spans are chunked by the campaign.
//!
//! Encoding law (VERIFIED, Vol. II ch.6 §1/§3.1 + `asm/isa.json` transfer
//! variants): a transfer word is `R<<12 | mode<<4 | Y`; mode byte `0xFE`
//! ("fe", plain cell access) with field `R < 8` is `ld rR, [ref]`, with
//! `R >= 8` is `st r(R-8), [ref]`; the reference is the slot word (`Y>>1`)
//! as a full 16-bit reference `bank<<13 | addr` (bits 15–13 = bank).
//! So the historic postamble words `0x8FE0..0xFFE0` are **stores** of
//! `r0..r7` — not loads of `r8..r15` (the field-R-≥8 store law). The
//! preamble words `0x0FE0..0x7FE0` load `r0..r7` from the bank-5 DPC
//! window `A000..A007` — bank-bearing immediates in working silicon
//! probes (103 classes, `g9_5_probes.json`) prove the ld/st immediates
//! use the full 16-bit bank reference, VERIFIED.
//!
//! Normalization law (from the reference model's rd/wr, recorded in
//! `roland-plugout-reveng/asm/dspsched.py::mem_key`): the word an address
//! reaches is `(bank, off & 0x7FF)` for banks 0/1/5 (repeat every 0x800),
//! `(bank, off & 0x1FFF)` otherwise (IOMD/bank 3 spans 0x2000). It applies
//! to the **word reached**, not to the emitted reference word; this module
//! applies it when stepping consecutive cells (`cell_ref`) and when
//! deriving the host mirror index (`mem_key`). Bank 0 mirror indexing
//! below 0x800 is VERIFIED by the historic probes; the alias band
//! 0x800..0x1FFF is law-applied (HYPOTHESIS until a bench row lands).

/// No-op padding word (Roland pads transfers with these; `dspsched`
/// distance law: a transfer needs distance ≥ 1 from its feeder).
pub const NOP: u16 = 0x0001;
/// Class 0x60, length 3: one transfer word + one reference slot word.
pub const XFER_HDR: u16 = 0x0C03;
/// Transfer word base for mode `0xFE` (plain cell access), Y=0 → slot 0.
pub const XFER_FE: u16 = 0x0FE0;

/// Historic postamble store/scratch cells (DT40 bank 0, the OS region
/// `0x0000..0x0017`; programs keep their state above `0x0018`).
pub const SCRATCH_BASE: u16 = 0x0010;
/// Bank-mode reads are register-limited: `ld` lands in `r0..r7`.
pub const MAX_BANK_READ: usize = 8;
/// Register-mode reads are window-limited (DT40 mirror, Vol. II ch.6 §1).
pub const MAX_REG_READ: usize = 32;
/// Longest generated postamble: 2 NOP + 8 ld + 2 NOP + 8 st = 4 + 6·8.
pub const POSTAMBLE_MAX: usize = 52;

/// Number of BMC DSP cores addressable by the multi-DSP segment harness (`DSP0..DSP5` + `DSP6/DSPM`).
pub const NUM_DSP_CORES: usize = 7;
/// Maximum segment length in 16-bit halfwords (`0x8000` = 32,768 halfwords = 64 KiB,
/// matching the full `0x10000`-byte PRG RAM of every DSP including Segment 3's 19,523 halfwords).
pub const MAX_SEG_HALFWORDS: usize = 0x8000;
/// Maximum segment length in bytes (`65,536` B).
pub const MAX_SEG_BYTES: usize = MAX_SEG_HALFWORDS * 2;
/// Offset within `IPC_STAGING_BASE` (`0x60F1_0000`) where `dspload` stages full-size
/// segment microcode (`0x60F2_0000..0x60F2_FFFF`), kept disjoint from legacy `dspprobe`.
pub const DSP_STAGE_PRG_OFF: usize = 0x1_0000;
/// Offset within `IPC_STAGING_BASE` for `dspcapture` request header + `out_addrs` + `in_data`
/// (`0x60F3_0000..0x60F3_FFFF`, 64 KiB).
pub const DSP_STAGE_CAP_REQ_OFF: usize = 0x2_0000;
/// Offset within `IPC_STAGING_BASE` for `dspcapture` captured output words
/// (`0x60F4_0000..0x60F4_FFFF`, 64 KiB = up to 16,384 `u32` RAW words).
pub const DSP_STAGE_CAP_OUT_OFF: usize = 0x3_0000;
/// Bounds for `dspcapture` request payloads.
pub const DSP_CAP_MAX_SAMPLES: usize = 1024;
pub const DSP_CAP_MAX_IN: usize = 8;
pub const DSP_CAP_MAX_OUT: usize = 16;
pub const DSP_CAP_MAX_REQ_BYTES: usize = 0x1_0000;
pub const DSP_CAP_MAX_OUT_WORDS: usize = 0x4000;

/// Verified hardware MMIO map for one BMC DSP core (`DSP0..DSP5` or `DSP6/DSPM`).
/// Derived from `roland-plugout-reveng/docs/vol2_dsp_core_isa/memory_banks_dma.md` §§1–2.2
/// and `mc-1r1/docs/AUDIO_AND_DSP.md` §3.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DspHwMap {
    pub chan: u8,
    /// Per-DSP control block base (`+0x20..+0x3C`, `+0x100..+0x140`, `+0x200..+0x240`, `+0x310`).
    pub ctl_base: usize,
    /// Run/halt control register (`ctl_base + 0x310`: `0x2000_0000` = halt, `0x3000_0000` = run).
    pub ctl_run: usize,
    /// Program RAM base (`0x10000` bytes = 32,768 halfwords, packed big-endian `(w0 << 16) | w1`).
    pub prg_base: usize,
    /// Bank-0 data RAM (`DTn0`) IEEE-754 mirror (`0x800` words).
    pub dt0_ieee: usize,
    /// Bank-0 data RAM (`DTn0`) RAW mirror (`dt0_ieee + 0x4000`, `0x800` words).
    pub dt0_raw: usize,
    /// Bank-1 data RAM (`DTn1`) IEEE-754 mirror (`0x800` words).
    pub dt1_ieee: usize,
    /// Bank-1 data RAM (`DTn1`) RAW mirror (`dt1_ieee + 0x4000`, `0x800` words).
    pub dt1_raw: usize,
    /// Bank-5 parameter RAM (`DPCn`) IEEE-754 mirror (`0x400` words).
    pub dpc_ieee: usize,
    /// Bank-5 parameter RAM (`DPCn`) RAW mirror (`dpc_ieee + 0x2000`, `0x400` words).
    pub dpc_raw: usize,
    /// Initial word written to `ctl_base + 0x20` and `+0x30` (`0x8400_0005` for DSP0..5, `0x0400_0005` for DSP6/DSPM).
    pub ctl20_word0: u32,
}

pub const DSP_HW_MAPS: [DspHwMap; NUM_DSP_CORES] = [
    DspHwMap {
        chan: 0,
        ctl_base: 0x4110_4000,
        ctl_run: 0x4110_4310,
        prg_base: 0x4146_0000,
        dt0_ieee: 0x4140_0000,
        dt0_raw: 0x4140_4000,
        dt1_ieee: 0x4141_0000,
        dt1_raw: 0x4141_4000,
        dpc_ieee: 0x4111_4000,
        dpc_raw: 0x4111_6000,
        ctl20_word0: 0x8400_0005,
    },
    DspHwMap {
        chan: 1,
        ctl_base: 0x4110_5000,
        ctl_run: 0x4110_5310,
        prg_base: 0x4156_0000,
        dt0_ieee: 0x4150_0000,
        dt0_raw: 0x4150_4000,
        dt1_ieee: 0x4151_0000,
        dt1_raw: 0x4151_4000,
        dpc_ieee: 0x4111_8000,
        dpc_raw: 0x4111_A000,
        ctl20_word0: 0x8400_0005,
    },
    DspHwMap {
        chan: 2,
        ctl_base: 0x4110_6000,
        ctl_run: 0x4110_6310,
        prg_base: 0x4166_0000,
        dt0_ieee: 0x4160_0000,
        dt0_raw: 0x4160_4000,
        dt1_ieee: 0x4161_0000,
        dt1_raw: 0x4161_4000,
        dpc_ieee: 0x4111_C000,
        dpc_raw: 0x4111_E000,
        ctl20_word0: 0x8400_0005,
    },
    DspHwMap {
        chan: 3,
        ctl_base: 0x4110_7000,
        ctl_run: 0x4110_7310,
        prg_base: 0x4176_0000,
        dt0_ieee: 0x4170_0000,
        dt0_raw: 0x4170_4000,
        dt1_ieee: 0x4171_0000,
        dt1_raw: 0x4171_4000,
        dpc_ieee: 0x4112_0000,
        dpc_raw: 0x4112_2000,
        ctl20_word0: 0x8400_0005,
    },
    DspHwMap {
        chan: 4,
        ctl_base: 0x4110_8000,
        ctl_run: 0x4110_8310,
        prg_base: 0x4186_0000,
        dt0_ieee: 0x4180_0000,
        dt0_raw: 0x4180_4000,
        dt1_ieee: 0x4181_0000,
        dt1_raw: 0x4181_4000,
        dpc_ieee: 0x4112_4000,
        dpc_raw: 0x4112_6000,
        ctl20_word0: 0x8400_0005,
    },
    DspHwMap {
        chan: 5,
        ctl_base: 0x4110_9000,
        ctl_run: 0x4110_9310,
        prg_base: 0x4196_0000,
        dt0_ieee: 0x4190_0000,
        dt0_raw: 0x4190_4000,
        dt1_ieee: 0x4191_0000,
        dt1_raw: 0x4191_4000,
        dpc_ieee: 0x4112_8000,
        dpc_raw: 0x4112_A000,
        ctl20_word0: 0x8400_0005,
    },
    DspHwMap {
        chan: 6,
        ctl_base: 0x4110_2000,
        ctl_run: 0x4110_2310,
        prg_base: 0x4126_0000,
        dt0_ieee: 0x4120_0000,
        dt0_raw: 0x4120_4000,
        dt1_ieee: 0x4121_0000,
        dt1_raw: 0x4121_4000,
        dpc_ieee: 0x4111_0000,
        dpc_raw: 0x4111_2000,
        ctl20_word0: 0x0400_0005,
    },
];

/// Look up the verified hardware MMIO map for DSP `chan` (`0..=6`).
#[inline]
pub const fn dsp_hw_map(chan: u8) -> Option<&'static DspHwMap> {
    if (chan as usize) < NUM_DSP_CORES {
        Some(&DSP_HW_MAPS[chan as usize])
    } else {
        None
    }
}

/// The historic register-mode postamble, bit-identical to the pre-G9.5
/// `core1` constant: 2 NOPs, then `st r0..r7 → [0x0010..0x0017]`.
pub const LEGACY_POSTAMBLE: [u16; 26] = [
    NOP, NOP,
    XFER_HDR, 0x8FE0, 0x0010,
    XFER_HDR, 0x9FE0, 0x0011,
    XFER_HDR, 0xAFE0, 0x0012,
    XFER_HDR, 0xBFE0, 0x0013,
    XFER_HDR, 0xCFE0, 0x0014,
    XFER_HDR, 0xDFE0, 0x0015,
    XFER_HDR, 0xEFE0, 0x0016,
    XFER_HDR, 0xFFE0, 0x0017,
];

/// Bank number of a 16-bit DSP data reference (bits 15–13).
#[inline]
pub fn bank_of(addr: u16) -> u8 {
    (addr >> 13) as u8
}

/// The memory word an address reaches: `(bank, word offset in bank)`.
/// Banks 0/1/5 repeat every 0x800; banks 2..4/6/7 use the 13-bit field.
#[inline]
pub fn mem_key(addr: u16) -> (u8, u16) {
    let bank = bank_of(addr);
    let off = addr & 0x1FFF;
    if matches!(bank, 0 | 1 | 5) {
        (bank, off & 0x7FF)
    } else {
        (bank, off)
    }
}

/// The i-th consecutive cell reference after `base`, normalized to the
/// word reached (a span that walks off the end of a repeating window
/// aliases back, per the `mem_key` law).
#[inline]
pub fn cell_ref(base: u16, i: usize) -> u16 {
    let bank = bank_of(base);
    let mask = if matches!(bank, 0 | 1 | 5) { 0x7FF } else { 0x1FFF };
    ((bank as u16) << 13) | (((base & 0x1FFF) + i as u16) & mask)
}

/// What one probe run must do: the postamble words to append after the
/// staged program, and where the host reads the `read_words` results.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadPlan {
    /// Postamble words to append after the staged program words.
    pub postamble: [u16; POSTAMBLE_MAX],
    /// Used prefix length of `postamble`.
    pub post_len: usize,
    /// Word index in the DT40 IEEE/RAW mirrors where results appear.
    pub read_base: u16,
    /// Words the probe produces (clamped: ≤ 32 register, ≤ 8 bank).
    pub read_words: usize,
    /// True when the postamble reads bank-addressed cells into `r0..r7`.
    pub bank_mode: bool,
}

/// Build the probe plan for a `(read_off, read_words)` read spec.
/// `read_off` is a full 16-bit DSP data reference; bank 0 selects the
/// historic register-region behaviour (bit-identical postamble).
pub fn read_plan(read_off: u16, read_words: u16) -> ReadPlan {
    let mut p = ReadPlan {
        postamble: [NOP; POSTAMBLE_MAX],
        post_len: 0,
        read_base: SCRATCH_BASE,
        read_words: 0,
        bank_mode: false,
    };
    if bank_of(read_off) == 0 {
        p.postamble[..LEGACY_POSTAMBLE.len()].copy_from_slice(&LEGACY_POSTAMBLE);
        p.post_len = LEGACY_POSTAMBLE.len();
        p.read_base = mem_key(read_off).1;
        p.read_words = (read_words as usize).min(MAX_REG_READ);
        return p;
    }
    let n = (read_words as usize).min(MAX_BANK_READ);
    let mut pos = 0usize;
    let mut put = |p: &mut ReadPlan, w: u16| {
        p.postamble[pos] = w;
        pos += 1;
    };
    put(&mut p, NOP);
    put(&mut p, NOP);
    for i in 0..n {
        put(&mut p, XFER_HDR);
        put(&mut p, (i as u16) << 12 | XFER_FE);
        put(&mut p, cell_ref(read_off, i));
    }
    put(&mut p, NOP);
    put(&mut p, NOP);
    for i in 0..n {
        put(&mut p, XFER_HDR);
        put(&mut p, (8 + i as u16) << 12 | XFER_FE);
        put(&mut p, SCRATCH_BASE + i as u16);
    }
    p.post_len = pos;
    p.read_words = n;
    p.bank_mode = true;
    p
}

/// Host mirror word index (DT40, 0x800 words) for result `r` of a plan:
/// the bank-0 `mem_key` law applied to the read span.
#[inline]
pub fn mirror_index(plan: &ReadPlan, r: usize) -> usize {
    ((plan.read_base as usize) + r) & 0x7FF
}

/// Vendor scan-engine lane bring-up (`FUN_6103293E`, Phase-2c.6 spec
/// `WET_TASKREG_SPEC.md`): the 16 config words the vendor boot writes at the
/// lane block base (`0x4110_{4,5,6,7,8,9,2}000`, pairs i=0..7:
/// `0x8000_0000 | i<<12`, `0x8000_0000 | i<<12 | 0x1000`), then
/// `base + 0x40 = 0x2000_0000`. mc1r1's boot writes only the `+0x100/+0x200`
/// page maps (`audio_poc::init_dsp_chan_maps`); this fills the vendor's
/// lane-config region.
pub const fn bringup_main_words() -> [u32; 16] {
    let mut w = [0u32; 16];
    let mut k = 0;
    while k < 16 {
        w[k] = 0x8000_0000 | ((k as u32) << 12);
        k += 1;
    }
    w
}

/// Vendor secondary per-lane block (chan < 6, block at `base + 0x1000`):
/// 12 words, pairs i=0..5: `0x8000_0000 | i<<10`, `0x8000_0000 | i<<10 |
/// 0x400`, then `base + 0x1040 = 0x2000_0000`.
pub const fn bringup_sec_words() -> [u32; 12] {
    let mut w = [0u32; 12];
    let mut k = 0;
    while k < 12 {
        w[k] = 0x8000_0000 | ((k as u32) << 10);
        k += 1;
    }
    w
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec;
    use std::vec::Vec;

    #[test]
    fn mem_key_law() {
        // (addr, expected (bank, word)) — repeat law on 0/1/5, 13-bit else.
        let table = [
            (0x0010u16, (0u8, 0x010u16)),
            (0x0800, (0, 0x000)), // bank 0 repeats every 0x800
            (0x1800, (0, 0x000)),
            (0x2000, (1, 0x000)),
            (0x27FE, (1, 0x7FE)),
            (0x2800, (1, 0x000)), // bank 1 repeats every 0x800
            (0x41F4, (2, 0x1F4)),
            (0x6ABC, (3, 0xABC)), // IOMD: full 13-bit field
            (0x7FFF, (3, 0x1FFF)),
            (0x8123, (4, 0x123)),
            (0xA000, (5, 0x000)),
            (0xA800, (5, 0x000)), // bank 5 repeats every 0x800
            (0xC1F4, (6, 0x1F4)),
            (0xE930, (7, 0x930)),
        ];
        for (addr, want) in table {
            assert_eq!(mem_key(addr), want, "mem_key({addr:#06x})");
        }
    }

    #[test]
    fn cell_ref_walks_and_wraps() {
        // Plain walk inside a window.
        let refs: Vec<u16> = (0..8).map(|i| cell_ref(0xC1F4, i)).collect();
        assert_eq!(refs, (0xC1F4..0xC1FC).collect::<Vec<_>>());
        let refs: Vec<u16> = (0..8).map(|i| cell_ref(0xE930, i)).collect();
        assert_eq!(refs, (0xE930..=0xE937).collect::<Vec<_>>());
        // Repeating windows alias back (banks 0/1/5 every 0x800).
        let refs: Vec<u16> = (0..9).map(|i| cell_ref(0xA7FC, i)).collect();
        assert_eq!(refs, vec![
            0xA7FC, 0xA7FD, 0xA7FE, 0xA7FF, 0xA000, 0xA001, 0xA002, 0xA003, 0xA004
        ]);
        let refs: Vec<u16> = (0..8).map(|i| cell_ref(0x27FE, i)).collect();
        assert_eq!(refs, vec![
            0x27FE, 0x27FF, 0x2000, 0x2001, 0x2002, 0x2003, 0x2004, 0x2005
        ]);
        // IOMD spans 0x2000 (bank 3 field is 13 bits).
        let refs: Vec<u16> = (0..8).map(|i| cell_ref(0x6FF8, i)).collect();
        assert_eq!(refs, vec![
            0x6FF8, 0x6FF9, 0x6FFA, 0x6FFB, 0x6FFC, 0x6FFD, 0x6FFE, 0x6FFF
        ]);
        let refs: Vec<u16> = (0..8).map(|i| cell_ref(0x7FFC, i)).collect();
        assert_eq!(refs, vec![
            0x7FFC, 0x7FFD, 0x7FFE, 0x7FFF, 0x6000, 0x6001, 0x6002, 0x6003
        ]);
    }

    #[test]
    fn register_region_plan_is_bit_identical_legacy() {
        // Historic probes: bank-0 read_off keeps the 26-word postamble and
        // the direct mirror read of `read_off..` — ab/newton behaviour.
        for off in [0x0010u16, 0x0013, 0x0017, 0x0000] {
            let p = read_plan(off, 8);
            assert!(!p.bank_mode);
            assert_eq!(&p.postamble[..p.post_len], &LEGACY_POSTAMBLE[..]);
            assert_eq!(p.post_len, 26);
            assert_eq!(p.read_base, off);
            assert_eq!(p.read_words, 8);
        }
        assert_eq!(read_plan(0x0010, 64).read_words, MAX_REG_READ);
    }

    #[test]
    fn bank6_param_window_plan_loads_exact_cells() {
        let p = read_plan(0xC1F4, 8);
        assert!(p.bank_mode);
        assert_eq!(p.read_words, 8);
        assert_eq!(p.read_base, SCRATCH_BASE);
        let w = &p.postamble[..p.post_len];
        assert_eq!(&w[0..2], &[NOP, NOP]);
        // 8 loads of the exact bank-6 cells C1F4..C1FB into r0..r7
        for i in 0..8usize {
            assert_eq!(&w[2 + i * 3..5 + i * 3], &[
                XFER_HDR, (i as u16) << 12 | XFER_FE, 0xC1F4 + i as u16
            ], "ld word {i}");
        }
        // 8 stores r0..r7 -> scratch 0x0010..0x0017 (field R = 8+reg)
        assert_eq!(&w[26..28], &[NOP, NOP]);
        for i in 0..8usize {
            assert_eq!(&w[28 + i * 3..31 + i * 3], &[
                XFER_HDR, (8 + i as u16) << 12 | XFER_FE, SCRATCH_BASE + i as u16
            ], "st word {i}");
        }
        assert_eq!(p.post_len, 52);
    }

    #[test]
    fn bank7_hardware_region_plan_and_clamp() {
        let p = read_plan(0xE930, 8);
        assert!(p.bank_mode);
        let w = &p.postamble[..p.post_len];
        assert_eq!(&w[2..5], &[XFER_HDR, XFER_FE, 0xE930]);
        assert_eq!(&w[23..26], &[XFER_HDR, 0x7FE0, 0xE937]);
        // Bank reads are register-limited: 16 words requested -> 8.
        assert_eq!(read_plan(0xE930, 16).read_words, MAX_BANK_READ);
        assert_eq!(read_plan(0xC1F4, 0).read_words, 0);
        assert_eq!(read_plan(0xC1F4, 0).post_len, 4); // NOP padding only
    }

    #[test]
    fn bank5_a_window_plan_wraps_by_law() {
        // A-window read starting at the 0x800-repeat edge.
        let p = read_plan(0xA7FC, 9);
        assert!(p.bank_mode);
        assert_eq!(p.read_words, 8); // bank reads stay register-limited
        let w = &p.postamble[..p.post_len];
        let refs: Vec<u16> = (0..8).map(|i| w[4 + i * 3]).collect();
        assert_eq!(refs, vec![
            0xA7FC, 0xA7FD, 0xA7FE, 0xA7FF, 0xA000, 0xA001, 0xA002, 0xA003
        ]);
    }

    #[test]
    fn plans_fit_the_program_window() {
        // Preamble (26) + max staged program (32) + max postamble (52)
        // must fit the 64 32-bit words (128 halfwords) of the probe slot.
        assert!(26 + 32 + POSTAMBLE_MAX <= 128);
        for off in [0x0010u16, 0x2010, 0x400A, 0x6FF8, 0xA7FC, 0xC1F4, 0xE930] {
            assert!(read_plan(off, 32).post_len <= POSTAMBLE_MAX);
        }
    }

    #[test]
    fn mirror_index_applies_bank0_law() {
        let p = read_plan(0x0010, 8);
        assert_eq!(mirror_index(&p, 0), 0x10);
        assert_eq!(mirror_index(&p, 7), 0x17);
        // Alias band: mirror has 0x800 words; the span wraps by law.
        let p = read_plan(0x07F8, 32);
        assert_eq!(mirror_index(&p, 8), 0x000);
        assert_eq!(mirror_index(&p, 9), 0x001);
        let p = read_plan(0xC1F4, 8);
        assert_eq!(mirror_index(&p, 0), 0x10);
        assert_eq!(mirror_index(&p, 7), 0x17);
    }

    #[test]
    fn dsp_hw_maps_cover_all_seven_cores_and_segment3_capacity() {
        assert!(dsp_hw_map(7).is_none());
        assert!(MAX_SEG_HALFWORDS >= 19_523); // Segment 3 on DSP6
        for ch in 0..7u8 {
            let m = dsp_hw_map(ch).expect("valid DSP chan");
            assert_eq!(m.chan, ch);
            assert_eq!(m.ctl_run, m.ctl_base + 0x310);
            assert_eq!(m.dt0_raw, m.dt0_ieee + 0x4000);
            assert_eq!(m.dt1_raw, m.dt1_ieee + 0x4000);
            assert_eq!(m.dpc_raw, m.dpc_ieee + 0x2000);
        }
        assert_eq!(dsp_hw_map(4).unwrap().prg_base, 0x4186_0000);
        assert_eq!(dsp_hw_map(5).unwrap().prg_base, 0x4196_0000);
        assert_eq!(dsp_hw_map(6).unwrap().prg_base, 0x4126_0000);
        assert_eq!(dsp_hw_map(6).unwrap().ctl_base, 0x4110_2000);
    }

    #[test]
    fn bringup_words_match_vendor_fun_6103293e_pattern() {
        // Vendor loop (FUN_6103293E): w[i]=i<<12, w[i+1]=i*0x1000+0x1000, i
        // += 2  =>  linear w[k] = k<<12 (main), w[k] = k<<10 (secondary) -
        // the same page-map pattern mc1r1 writes at +0x100/+0x200, here at
        // the scheduler windows +0x00/+0x1000.
        let m = bringup_main_words();
        assert_eq!(m[0], 0x8000_0000);
        assert_eq!(m[1], 0x8000_1000);
        assert_eq!(m[2], 0x8000_2000);
        assert_eq!(m[3], 0x8000_3000);
        assert_eq!(m[14], 0x8000_E000);
        assert_eq!(m[15], 0x8000_F000);
        let s = bringup_sec_words();
        assert_eq!(s[0], 0x8000_0000);
        assert_eq!(s[1], 0x8000_0400);
        assert_eq!(s[10], 0x8000_2800);
        assert_eq!(s[11], 0x8000_2C00);
    }
}

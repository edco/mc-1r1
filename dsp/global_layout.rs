//! MC-101 GLOBAL cell layout for segment programs (voice bus pair, poke
//! page, hardware contract regions). The authoritative table lives in
//! `bmc_edsl::mc101_layout`; every segment kernel must name cross-program
//! cells through it (see `k845_comp.rs` for the pattern), and segment-
//! private state in a segment-local layout table.
//!
//! Ground truth (2026-12-23 census of all kernels in this directory): the
//! only shared RAM cells are the voice bus pair `0x2030..0x2033` (k1, k2,
//! k845 read/write it as the stereo in/output); the coefficient page is a
//! shared convention with per-segment offsets; `0x8xxx/0xa4xx/0xa5xx`
//! "shared addresses" in sources are program words, not RAM.

#![allow(dead_code, unused_imports)]

pub use bmc_edsl::mc101_layout::{
    core_bank_alloc_bounds, B2_TAIL_CELL, CHAN_WINDOW_BASE, DAC_OUT, DAC_OUT_L, DAC_OUT_R,
    DPC_COMPACT_RANGE, DPC_DMA_PAGE_HIGH, DPC_DMA_PAGE_LEN, DPC_DMA_PAGE_LOW, DPC_SHUTTLE_DST,
    DPC_SHUTTLE_SRC, DT0_PAGE_REL_RANGE, DT1_PAGE_REL_RANGE, DT_MIRROR_BASE, IOMD0_RANGE,
    IOMD1_RANGE, IOMD2_RANGE, MXM_BUS_AUX, MXM_BUS_IN, MXM_BUS_OUT, MXM_BUS_PASS_IN,
    MXM_BUS_PASS_OUT, POKE_PAGE, RESERVED_RANGES, VOICE_IN, VOICE_OUT,
};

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
    B2_TAIL_CELL, CHAN_WINDOW_BASE, DT_MIRROR_BASE, POKE_PAGE, VOICE_IN, VOICE_OUT,
};

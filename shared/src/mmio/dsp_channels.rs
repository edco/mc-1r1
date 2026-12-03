//! DSP channel windows `0x4110_4000..0x4110_9FFF` (register map §8 census).
//!
//! Six channel blocks of stride `0x1000`. Each block's `+0x310` word is
//! written by `Core1DevRegSetup` + the `SvcInitLateD` transfer leg; block 0
//! additionally takes an 8-word init cluster `+0x20..+0x3C`. No runtime
//! readers in the corpus → DSP-side consumed; semantics ride the DSP
//! peripheral (open PLAN.md §5.7 territory — nothing beyond the observed
//! writes is claimed).

/// Channel window base.
pub const CH_BASE: usize = 0x4110_4000;
/// Six blocks, stride `0x1000` (register map §8).
pub const CH_COUNT: usize = 6;
pub const CH_STRIDE: usize = 0x1000;
/// Per-block init cell written by `Core1DevRegSetup` (`+0x310`).
pub const CH_INIT_CELL: usize = 0x310;
/// Block-0 init cluster (`+0x20..+0x3C`, 8 words, register map §8).
pub const CH0_CLUSTER_START: usize = 0x20;
pub const CH0_CLUSTER_WORDS: usize = 8;

/// Base address of channel block `n` (`n < 6`).
///
/// # Panics
/// If `n >= CH_COUNT`.
#[inline]
pub const fn ch(n: usize) -> usize {
    assert!(n < CH_COUNT);
    CH_BASE + n * CH_STRIDE
}

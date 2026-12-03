//! DSP lane windows — the per-voice-lane control triad (register map §11).
//!
//! - **Param/tag lane** `0x411C_C000 + idx*0x20`: lane tag word; boot
//!   stamps 8-word boot blocks; kill-arm ack bit `0x1000_0000` at `+8`
//!   (`(w>>0x13)&0xF == 8`).
//! - **Status lane** `0x411C_0000`: live bit `0x8000_0000` at
//!   `(idx*2 + 0x1F8)*4`; live&tag!=8 rewrite leg, 13-mask chains
//!   (register map §11 — chain arithmetic rides the lane-family plates;
//!   cells and bits exposed here, bit-twiddling recipes preserved verbatim).
//! - **Mail lane** `0x4118_4000 + idx*0x20`: tag-change message at
//!   `+8 >> 9`; stride-0x20 8-word zero fill (boot); lane release word at
//!   `+0x1FC` (`SlotRelease`).
//!
//! Census: `0x411C_0000` is the hot base (230 pool refs, computed `+idx`
//! legs); `0x4118_4000`/`0x411C_C000` appear as pool literals only — all
//! per-lane offsets are computed at runtime by the lane family.
//! `0x411C_0408/040C` are SMC1 DMA writes (`SampleDmaChanInitSvc`).

/// Param/tag lane window base.
pub const PARAM_LANE_BASE: usize = 0x411C_C000;
/// Status lane window base (hot cell, 230 pool refs).
pub const STATUS_LANE_BASE: usize = 0x411C_0000;
/// Mail lane window base.
pub const MAIL_LANE_BASE: usize = 0x4118_4000;

/// Per-lane record stride (param & mail lanes, register map §11).
pub const LANE_STRIDE: usize = 0x20;
/// Boot block size stamped per lane (8 words).
pub const BOOT_BLOCK_WORDS: usize = 8;
/// Kill-arm ack bit at mail/param `+8` (register map §11).
pub const ACK_BIT: u32 = 0x1000_0000;
/// Kill-arm tag test: `(w >> 0x13) & 0xF == 8` (register map §11).
pub const KILL_ARM_SHIFT: u32 = 0x13;
pub const KILL_ARM_TAG: u32 = 8;
/// Mail lane tag-change message word offset (`+8`, value `>> 9`).
pub const MAIL_MSG_OFF: usize = 0x08;
pub const MAIL_MSG_SHIFT: u32 = 9;
/// Lane release word offset in the mail lane (`SlotRelease`, register map §11).
pub const LANE_RELEASE_OFF: usize = 0x1FC;

/// Status-lane live-bit cell address for lane `idx`
/// (`(idx*2 + 0x1F8)*4`, register map §11).
#[inline]
pub const fn status_live_cell(idx: usize) -> usize {
    STATUS_LANE_BASE + (idx * 2 + 0x1F8) * 4
}

/// Param-lane record base for lane `idx`.
#[inline]
pub const fn param_lane(idx: usize) -> usize {
    PARAM_LANE_BASE + idx * LANE_STRIDE
}

/// Mail-lane record base for lane `idx`.
#[inline]
pub const fn mail_lane(idx: usize) -> usize {
    MAIL_LANE_BASE + idx * LANE_STRIDE
}

/// Is the param/tag word a kill arm? (`(w >> 0x13) & 0xF == 8`, §11).
#[inline]
pub const fn is_kill_arm(tag_word: u32) -> bool {
    (tag_word >> KILL_ARM_SHIFT) & 0xF == KILL_ARM_TAG
}

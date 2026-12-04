//! CBmcDspDrv register-window driver leaves (CH7 band, cross_core §7,
//! Ghidra ledgers #335/#336/#337 read-throughs).
//!
//! The vendor class drives the BMC DSP through per-channel register windows
//! (base tabs `g_adDsp*Tab1xx`, flash words at `0x0113_81xx`, live-db read
//! #727/#728). This module pins the verified leaf laws: coef/env writes,
//! literal windows, the channel flag poke, and the ack spins.
//!
//! Channel stride laws (tab words, live db): prog `0x4148_0000+chan*0x10_0000`,
//! coef slots `0x414A_0000+chan*0x10_0000` (1 MiB stride — the #336 plate
//! prose said `0x10000`; the tab words rule), register windows
//! `0x4110_4x00..+chan*0x1_0000`.
//!
//! Ack word law (#336): RAM `0x2009_B9C` — bit 4 = list kick, bit 2 =
//! coef/env ack, bit 0 = mailbox ack. The env-kick/mailbox decompiles print
//! the cell as `g_dwDspIrqCntWdBa4` (`0x2009_BA4`); the cell identity
//! `B9C` vs `BA4` is a probe item (PLAN §5.9). Spins are bounded by
//! [`super::SPIN_CAP`] (the vendor spins unbounded).

use crate::sram::DSP_ACK_WORD;
use super::{reg_clear, reg_read, reg_write, SPIN_CAP};

// ---- Window bases (live-db tab words #727/#728, cross_core §7) ----

/// `g_adDspCoefSlotTab2A0`: coef slot array base per channel (1 MiB stride).
pub const COEF_SLOT_BASE: usize = 0x414A_0000;
pub const COEF_SLOT_CHAN_STRIDE: usize = 0x10_0000;
/// Coef slot stride (`DspCoefSlot`: `flCoefVal@0 / flCoefTc@4 /
/// dwCoefCtlWd@8 / flCoefW@0xc`).
pub const COEF_SLOT_STRIDE: usize = 0x10;
/// `g_adDspLitFloatRegTab24C`: literal float window per channel.
pub const LIT_FLOAT_BASE: usize = 0x4110_4400;
/// `g_adDspLitFixedRegTab268`: literal fixed window per channel.
pub const LIT_FIXED_BASE: usize = 0x4110_4600;
/// `g_adDspFlagPtrTab1E0`: channel flag word per channel.
pub const FLAG_PTR_BASE: usize = 0x4110_4318;
/// Register-window channel stride for the `0x4110_4x00` tabs.
pub const REG_WIN_STRIDE: usize = 0x1_0000;

/// Coef counts per channel (`g_adDspCoefCntTab2B8` tab words:
/// `0x800, 0x800, 0x400, 0x400, 0x400, 0x400`).
#[inline]
pub const fn coef_cnt(chan: u32) -> u32 {
    if chan < 2 {
        0x800
    } else {
        0x400
    }
}

/// Coef slot address for `(chan, idx)` (pure, host-tested).
#[inline]
pub const fn coef_slot(chan: u32, idx: u32) -> usize {
    COEF_SLOT_BASE + (chan as usize) * COEF_SLOT_CHAN_STRIDE + (idx as usize) * COEF_SLOT_STRIDE
}

/// Env-kick control word (`DspEnvValKickSpin`).
pub const ENV_KICK_CTL: u32 = 0x2500_0000;
/// Stop control word (`StopEnv`).
pub const STOP_CTL: u32 = 0x8000_0000;
/// No-env operating control tag (`WriteDspCoefFloatWithoutEnv` rebuild).
pub const NOENV_CTL_TAG: u32 = 0x0C00_0000;

// ---- Pure word builders / gates (host-tested) ----

/// `WriteDspCoefFloatWithEnv` control word:
/// `refType << 0x1c | ackClear << 0x18 | USAT4(env_tc) << 0x14 | 0x0800_0000`.
#[inline]
pub const fn coef_ctl_word(ref_type: u32, ack_clear: bool, env_tc: u32) -> u32 {
    (ref_type << 0x1c)
        | ((ack_clear as u32) << 0x18)
        | ((if env_tc > 0xF { 0xF } else { env_tc }) << 0x14)
        | 0x0800_0000
}

/// `WriteDspCoefFloatWithEnv` gates (assert lines 0x39a–0x39d):
/// `chan <= 5`, `idx < coef_cnt(chan)`, `env_tc <= 0xF`, `ref_type <= 8`.
#[inline]
pub const fn coef_env_gates(chan: u32, idx: u32, env_tc: u32, ref_type: u32) -> bool {
    chan <= 5 && idx < coef_cnt(chan) && env_tc <= 0xF && ref_type <= 8
}

/// `WriteDspCoefFloatWithoutEnv` / `StopEnv` gates (0x3b6/0x3b7,
/// 0x412/0x413): `chan <= 5`, `idx < coef_cnt(chan)`.
#[inline]
pub const fn coef_plain_gates(chan: u32, idx: u32) -> bool {
    chan <= 5 && idx < coef_cnt(chan)
}

/// `IsDspCoefFloatWithEnvOperating` predicate: `(ctl & 0x0e00_0000) ==
/// 0x0c00_0000`.
#[inline]
pub const fn coef_operating(ctl: u32) -> bool {
    ctl & 0x0E00_0000 == NOENV_CTL_TAG
}

/// `DspEnvValKickSpin` value law: `nVal24 * 2^-24`
/// (pool literal `0x33800000` = exact `2^-24` f32).
#[inline]
pub const fn env_scale(val24: i32) -> f32 {
    // `5.960464477539063e-8` is the f32 nearest 2^-24 (pool word 0x33800000).
    (val24 as f32) * 5.960_464_477_539_063e-8_f32
}

/// Literal window control word (`WriteLiteral*`):
/// `(raw & 0x7ffff) | size << 0x1c`.
#[inline]
pub const fn lit_ctl(raw: u32, size: u32) -> u32 {
    raw & 0x0007_FFFF | size << 0x1c
}

/// Literal writer/reader gates (`WriteLiteralFixed` 0x269/0x26a):
/// `chan <= 6`, size in `2..=4` (the `2 < size - 2` unsigned-range assert).
#[inline]
pub fn lit_gates(chan: u32, size: u32) -> bool {
    chan <= 6 && (2..=4).contains(&size)
}

/// `SetDspFlag` value word: `flag & 0x7f | refType << 0x1c`.
#[inline]
pub const fn flag_word(flag: u32, ref_type: u32) -> u32 {
    flag & 0x7F | ref_type << 0x1c
}

/// `SetDspFlag` gates (0xd0–0xd2): `chan <= 6`, `flag & !0x7f == 0`,
/// `ref_type <= 8`.
#[inline]
pub const fn flag_gates(chan: u32, flag: u32, ref_type: u32) -> bool {
    chan <= 6 && flag & !0x7F == 0 && ref_type <= 8
}

// ---- MMIO leaves (address-pinned; hardware probe items in §5.9) ----

/// Write a coef with envelope (`WriteDspCoefFloatWithEnv 0x0112D2CC`):
/// gates → `slot[+8] = ctl word` → `slot[+0xc] = flVal`;
/// `ack_clear` additionally clears bit 2 of the list-state word
/// (`g_abDspListStateB94 + 4`, the D3E4 cell leg). The vendor's
/// ack-clear leg also writes into a read-only SDRAM signature string —
/// an assert-string phantom, NOT replicated. Returns `false` on gate fail.
///
/// SAFETY: raw MMIO into the BMC DSP coef window.
#[inline]
pub unsafe fn write_coef_with_env(
    chan: u32,
    idx: u32,
    val: f32,
    env_tc: u32,
    ack_clear: bool,
    ref_type: u32,
) -> bool {
    if !coef_env_gates(chan, idx, env_tc, ref_type) {
        return false;
    }
    let slot = coef_slot(chan, idx);
    reg_write(slot + 8, coef_ctl_word(ref_type, ack_clear, env_tc));
    reg_write(slot + 0xC, val.to_bits());
    if ack_clear {
        reg_clear(crate::sram::DSP_LIST_STATE + 4, 2);
    }
    true
}

/// Write a coef without envelope (`WriteDspCoefFloatWithoutEnv
/// 0x0112D35E`) — the verified store order:
/// `slot[+8] = 0x8000_0000` → `slot[+0xc] = 0.0` → `slot[+4] = 0.0` →
/// `slot[+0] = flVal` → `slot[+8] = refType << 0x1c | 0x0c00_0000` →
/// `slot[+0xc] = flVal`. Returns `false` on gate fail.
///
/// SAFETY: raw MMIO into the BMC DSP coef window.
#[inline]
pub unsafe fn write_coef_no_env(chan: u32, idx: u32, val: f32, ref_type: u32) -> bool {
    if !coef_plain_gates(chan, idx) || ref_type > 8 {
        return false;
    }
    let slot = coef_slot(chan, idx);
    reg_write(slot + 8, STOP_CTL);
    reg_write(slot + 0xC, 0.0f32.to_bits());
    reg_write(slot + 4, 0.0f32.to_bits());
    reg_write(slot, val.to_bits());
    reg_write(slot + 8, (ref_type << 0x1C) | NOENV_CTL_TAG);
    reg_write(slot + 0xC, val.to_bits());
    true
}

/// Peek a no-env coef (`ReadDspCoefFloatWithoutEnv 0x0112D410`): gates →
/// `slot[+0]` float read. Gate failure returns `None` (vendor: `0.0f`
/// fail-code).
///
/// SAFETY: raw MMIO read of the BMC DSP coef window.
#[inline]
pub unsafe fn read_coef_no_env(chan: u32, idx: u32) -> Option<f32> {
    if !coef_plain_gates(chan, idx) {
        return None;
    }
    Some(f32::from_bits(reg_read(coef_slot(chan, idx))))
}

/// Envelope value kick (`DspEnvValKickSpin 0x0112D4D0`): clear ack bit 2 →
/// `slot[+8] = 0x2500_0000` → `slot[+0xc] = val24 * 2^-24`; with
/// `spin_ack2` spin for ack bit 2 then clear it (vendor
/// `DspAckBit2SpinClear 0x0112D46C` clears `&= ~6`). Returns `false` on
/// spin timeout.
///
/// SAFETY: raw MMIO into the BMC DSP coef window.
#[inline]
pub unsafe fn env_val_kick(chan: u32, idx: u32, val24: i32, spin_ack2: bool) -> bool {
    reg_clear(DSP_ACK_WORD, 2);
    let slot = coef_slot(chan, idx);
    reg_write(slot + 8, ENV_KICK_CTL);
    reg_write(slot + 0xC, env_scale(val24).to_bits());
    if spin_ack2 {
        for _ in 0..SPIN_CAP {
            if reg_read(DSP_ACK_WORD) & 2 != 0 {
                reg_clear(DSP_ACK_WORD, 6);
                return true;
            }
        }
        return false;
    }
    true
}

/// Stop an envelope (`StopEnv 0x0112D528`): gates → `slot[+8] =
/// 0x8000_0000` → `slot[+0xc] = slot[+0]`. Returns `false` on gate fail.
/// (The #336 plate prose mentions a busy spin; the #337 body read shows
/// none — body rules.)
///
/// SAFETY: raw MMIO into the BMC DSP coef window.
#[inline]
pub unsafe fn stop_env(chan: u32, idx: u32) -> bool {
    if !coef_plain_gates(chan, idx) {
        return false;
    }
    let slot = coef_slot(chan, idx);
    reg_write(slot + 8, STOP_CTL);
    reg_write(slot + 0xC, reg_read(slot));
    true
}

/// Spin for the coef/env ack then clear it (`DspAckBit2SpinClear
/// 0x0112D46C`): spin `(ack & 2)`, then `ack &= ~6`. Bounded by
/// [`SPIN_CAP`]; `false` on timeout.
#[inline]
pub unsafe fn ack_bit2_spin_clear() -> bool {
    for _ in 0..SPIN_CAP {
        if reg_read(DSP_ACK_WORD) & 2 != 0 {
            reg_clear(DSP_ACK_WORD, 6);
            return true;
        }
    }
    false
}

/// Write the literal FIXED window (`WriteLiteralFixed 0x0112CDEC`):
/// gates → `[win] = lit_ctl(raw, size)` → `[win+4] = data`.
///
/// SAFETY: raw MMIO into the BMC DSP literal window.
#[inline]
pub unsafe fn write_literal_fixed(chan: u32, raw: u32, size: u32, data: i32) -> bool {
    if !lit_gates(chan, size) {
        return false;
    }
    let win = LIT_FIXED_BASE + (chan as usize) * REG_WIN_STRIDE;
    reg_write(win, lit_ctl(raw, size));
    reg_write(win + 4, data as u32);
    true
}

/// Read the literal FIXED window (`ReadLiteralFixed 0x0112CEAA`):
/// chan gate → spin DSP-busy (`KernelCtl+0x08` bit 31) → `[win+4]`
/// signed read-back. `None` on gate fail / spin timeout.
///
/// SAFETY: raw MMIO read of the BMC DSP literal window.
#[inline]
pub unsafe fn read_literal_fixed(chan: u32) -> Option<i32> {
    if chan > 6 {
        return None;
    }
    for _ in 0..SPIN_CAP {
        if reg_read(super::kernel_ctl::DSP_BUSY) & 0x8000_0000 == 0 {
            let win = LIT_FIXED_BASE + (chan as usize) * REG_WIN_STRIDE;
            return Some(reg_read(win + 4) as i32);
        }
    }
    None
}

/// Write the literal FLOAT window (`WriteLiteralFloat 0x0112CD9E`): the
/// fixed twin with a float data word (gate prose 0x24b = the chan leg).
///
/// SAFETY: raw MMIO into the BMC DSP literal window.
#[inline]
pub unsafe fn write_literal_float(chan: u32, raw: u32, size: u32, data: f32) -> bool {
    if !lit_gates(chan, size) {
        return false;
    }
    let win = LIT_FLOAT_BASE + (chan as usize) * REG_WIN_STRIDE;
    reg_write(win, lit_ctl(raw, size));
    reg_write(win + 4, data.to_bits());
    true
}

/// Read the literal FLOAT window (`ReadLiteralFloat 0x0112CE3E`): twin of
/// [`read_literal_fixed`] with the float read-back.
///
/// SAFETY: raw MMIO read of the BMC DSP literal window.
#[inline]
pub unsafe fn read_literal_float(chan: u32) -> Option<f32> {
    if chan > 6 {
        return None;
    }
    for _ in 0..SPIN_CAP {
        if reg_read(super::kernel_ctl::DSP_BUSY) & 0x8000_0000 == 0 {
            let win = LIT_FLOAT_BASE + (chan as usize) * REG_WIN_STRIDE;
            return Some(f32::from_bits(reg_read(win + 4)));
        }
    }
    None
}

/// Set the channel flag (`SetDspFlag 0x0112C30A`): gates →
/// `flag_ptr[chan] = flag_word(flag, ref_type)`. Returns `false` on gate
/// fail.
///
/// SAFETY: raw MMIO into the BMC DSP window.
#[inline]
pub unsafe fn set_dsp_flag(chan: u32, flag: u32, ref_type: u32) -> bool {
    if !flag_gates(chan, flag, ref_type) {
        return false;
    }
    reg_write(
        FLAG_PTR_BASE + (chan as usize) * REG_WIN_STRIDE,
        flag_word(flag, ref_type),
    );
    true
}

/// Global flag OR-store (`DspFlagOrStore 0x0112C2F6`):
/// `g_dwDspFlagWordBA0 |= val` + the `0x4110_0004` mirror store.
///
/// SAFETY: raw MMIO + shared RAM flag cell.
#[inline]
pub unsafe fn dsp_flag_or_store(val: u32) {
    super::reg_set(crate::sram::DSP_FLAG_WORD, val);
    reg_write(0x4110_0004, reg_read(crate::sram::DSP_FLAG_WORD));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coef_ctl_word_law() {
        // refType 8, ackClear 1, tc 9 (<= 0xF stays).
        assert_eq!(coef_ctl_word(8, true, 9), 8 << 0x1C | 1 << 0x18 | 9 << 0x14 | 0x0800_0000);
        // USAT4 clamp: tc 16 saturates to 15.
        assert_eq!(coef_ctl_word(0, false, 16) >> 0x14 & 0xF, 0xF);
    }

    #[test]
    fn coef_gates() {
        assert!(coef_env_gates(5, coef_cnt(5) - 1, 0xF, 8));
        assert!(!coef_env_gates(6, 0, 0, 0)); // chan bound
        assert!(!coef_env_gates(0, coef_cnt(0), 0, 0)); // idx < count
        assert!(!coef_env_gates(0, 0, 0x10, 0)); // tc > 0xF
        assert!(!coef_env_gates(0, 0, 0, 9)); // refType > 8
        assert!(coef_plain_gates(1, 0x7FF));
        assert!(!coef_plain_gates(2, 0x400)); // lanes >= 2 count 0x400
    }

    #[test]
    fn coef_addr_law() {
        // 1 MiB chan stride, 0x10 slot stride.
        assert_eq!(coef_slot(0, 0), 0x414A_0000);
        assert_eq!(coef_slot(1, 0), 0x415A_0000);
        assert_eq!(coef_slot(2, 3), 0x416A_0000 + 0x30);
    }

    #[test]
    fn coef_operating_pred() {
        assert!(coef_operating(0x0C00_0000));
        assert!(coef_operating(8 << 0x1C | 0x0C00_0000));
        assert!(!coef_operating(STOP_CTL));
        assert!(!coef_operating(0x0800_0000)); // with-env ctl word
    }

    #[test]
    fn env_scale_law() {
        assert_eq!(env_scale(1 << 24), 1.0);
        assert_eq!(env_scale(0), 0.0);
        assert_eq!(env_scale(-(1 << 23)), -0.5);
    }

    #[test]
    fn lit_word_and_gates() {
        assert_eq!(lit_ctl(0x0007_FFFF, 3), 0x0007_FFFF | 3 << 0x1C);
        assert_eq!(lit_ctl(0x00FF_FFFF, 2), 0x0007_FFFF | 2 << 0x1C); // mask
        assert!(lit_gates(6, 2) && lit_gates(6, 4));
        assert!(!lit_gates(7, 3));
        assert!(!lit_gates(0, 1) && !lit_gates(0, 5)); // size 2..=4
    }

    #[test]
    fn flag_word_and_gates() {
        assert_eq!(flag_word(0x7F, 8), 0x7F | 8 << 0x1C);
        assert!(flag_gates(6, 0x7F, 8));
        assert!(!flag_gates(7, 0, 0));
        assert!(!flag_gates(0, 0x80, 0)); // flag & !0x7f
        assert!(!flag_gates(0, 0, 9));
    }
}

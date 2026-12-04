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

// ---- Typed data-memory sextet (#336 plate + live-db tab words, #729) ----
//
// `WriteDspMemory{Float,Fixed,Raw} 0x0112CEFC/CF C0/D038` + read twins over
// the tab-of-tabs `g_adDspMem{Flt,Fix,Raw}{Base,Bound}Tab2D0/300/330/360/
// 390/3C0` (uint[12] type entries, RAM-side 6-word chan sub-tables at
// `0x0113_83xx..`). Live tab read: **types 0..5 carry data, 6..11 are all
// null**; type 3 is chan-invariant; type-4 float has irregular per-chan
// bases. Gate law (`0x2c7/0x2c8/0x2d3/0x2ce`): `chan <= 6`, `type < 0xC`,
// base non-null, `bound > off` (word offset; the store is
// `[base + off*4]`).

/// Data-memory access kind (the three tab pairs).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemKind {
    Float,
    Fixed,
    Raw,
}

/// Per-(kind, type) region: 6 channel bases + the word bound.
pub struct DspMemRegion {
    pub bases: [u32; 6],
    pub bound: u32,
}

/// Region table (live-db sub-table words, `0x011383F0..0x011386DC`):
/// `type` must be `< 6`; `None` = the vendor base-null assert (0x2d3).
#[inline]
pub const fn mem_region(kind: MemKind, rtype: u32) -> Option<DspMemRegion> {
    // The const fn mirrors the six sub-tables; irregular type-4 float
    // bases are spelled out.
    if rtype > 5 {
        return None;
    }
    let bound: u32 = match (kind, rtype) {
        (MemKind::Float, 0 | 1) | (MemKind::Fixed, 0 | 1) | (MemKind::Raw, 0 | 1) => 0x800,
        (MemKind::Float, 2) => 0x600,
        (_, 3) => 0x100,
        (MemKind::Float, 4) => 0x200,
        (_, 5) => 0x400,
        _ => return None,
    };
    let bases = match (kind, rtype) {
        (MemKind::Float, 0) => chan_tab(0x4140_0000, 0x10_0000),
        (MemKind::Float, 1) => chan_tab(0x4141_0000, 0x10_0000),
        (MemKind::Float, 2) => chan_tab(0x4142_0000, 0x10_0000),
        (MemKind::Float, 3) => [0x4113_C000; 6],
        (MemKind::Float, 4) => [0x411D_0000, 0x411D_8000, 0x4143_0000, 0x4153_0000, 0x4163_0000, 0x4173_0000],
        (MemKind::Float, 5) => chan_tab(0x4111_4000, 0x4000),
        (MemKind::Fixed, 0) => chan_tab(0x4140_2000, 0x10_0000),
        (MemKind::Fixed, 1) => chan_tab(0x4141_2000, 0x10_0000),
        (MemKind::Fixed, 2) => return None, // tab word 0
        (MemKind::Fixed, 3) => [0x4113_D000; 6],
        (MemKind::Fixed, 4) => return None, // tab word 0
        (MemKind::Fixed, 5) => chan_tab(0x4111_5000, 0x4000),
        (MemKind::Raw, 0) => chan_tab(0x4140_4000, 0x10_0000),
        (MemKind::Raw, 1) => chan_tab(0x4141_4000, 0x10_0000),
        (MemKind::Raw, 2) => return None, // tab word 0
        (MemKind::Raw, 3) => [0x4113_E000; 6],
        (MemKind::Raw, 4) => return None, // tab word 0
        (MemKind::Raw, 5) => chan_tab(0x4111_6000, 0x4000),
        (_, _) => return None,
    };
    Some(DspMemRegion { bases, bound })
}

const fn chan_tab(base: u32, stride: u32) -> [u32; 6] {
    [
        base,
        base + stride,
        base + 2 * stride,
        base + 3 * stride,
        base + 4 * stride,
        base + 5 * stride,
    ]
}

/// Gate + region resolution (pure): `chan <= 6`, `type < 0xC`, region
/// live, `bound > off`. Returns the target cell address.
#[inline]
pub const fn mem_cell(kind: MemKind, chan: u32, rtype: u32, off: u32) -> Option<usize> {
    match mem_region(kind, rtype) {
        Some(r) if chan <= 6 && off < r.bound => Some(r.bases[chan as usize] as usize + (off as usize) * 4),
        _ => None,
    }
}

/// Write a typed data-memory word (`WriteDspMemory* 0x0112CEFC/0112CFC0/
/// 0x0112D038`): `chan <= 6`, `type < 0xC`, live region, `bound > off` →
/// `[base + off*4] = val`. `None` returns `false` (vendor asserts 0x2d3/
/// 0x2ce + return).
///
/// SAFETY: raw MMIO into the BMC DSP data-memory windows.
#[inline]
pub unsafe fn write_mem(kind: MemKind, chan: u32, rtype: u32, off: u32, val: u32) -> bool {
    match mem_cell(kind, chan, rtype, off) {
        Some(cell) => {
            reg_write(cell, val);
            true
        }
        None => false,
    }
}

/// Read a typed data-memory word (`ReadDspMemory* 0x0112D0B0/0112D1A4/
/// 0x0112D238`): same gates; the float twin adds the **type-6 coef-slot
/// fallback** (pass `rtype = 6` with the float kind: reads
/// `coef_slot(chan, off)` slot[+0], bound = `coef_cnt(chan)`).
///
/// SAFETY: raw MMIO read of the BMC DSP data-memory windows.
#[inline]
pub unsafe fn read_mem(kind: MemKind, chan: u32, rtype: u32, off: u32) -> Option<u32> {
    if kind == MemKind::Float && rtype == 6 {
        // coef-slot fallback (0x0112D0B0, 0x2db-0x2ee).
        if chan <= 5 && off < coef_cnt(chan) {
            return Some(reg_read(coef_slot(chan, off)));
        }
        return None;
    }
    mem_cell(kind, chan, rtype, off).map(|cell| reg_read(cell))
}

// ---- Page band (CopyDramIOProgPage 0x0112CC10 / SetDramIOProgPage
// ---- 0x0112CCEE / TriggerDramIOProgPage 0x0112CD62, #336/#729) ----

/// `g_adDspCopyPageRegTab218` = `0x41104300 + chan*0x10000` (live tab).
pub const COPY_PAGE_BASE: usize = 0x4110_4300;
/// `g_adDspPageCtlRegTab234` = `0x41104200 + chan*0x10000` (live tab).
pub const PAGE_CTL_BASE: usize = 0x4110_4200;
/// DMA page size / alignment mask (`0x3ff` gates, 0x216–0x21a).
pub const PAGE_SHIFT: u32 = 10;
pub const PAGE_MASK: u32 = 0x3FF;
/// Prog-page address bound (`0x3000` / `0x2fff` gates, 0x217/0x219/0x22d/0x22f).
pub const PAGE_ADDR_MAX: u32 = 0x3000;

/// Copy law (pure): `chan <= 5`, src/dst/len 0x400-aligned,
/// `src+len <= 0x3000`, `dst+len <= 0x3000`.
#[inline]
pub const fn copy_page_gates(chan: u32, src: u32, len: u32, dst: u32) -> bool {
    chan <= 5
        && src & PAGE_MASK == 0
        && dst & PAGE_MASK == 0
        && len & PAGE_MASK == 0
        && src + len <= PAGE_ADDR_MAX
        && dst + len <= PAGE_ADDR_MAX
}

/// DMA page copy (`CopyDramIOProgPage 0x0112CC10`): gates → per 0x400-byte
/// page: `[win] = src + i*0x400 | 0x10000`, `[win+4] = dst + i*0x400`,
/// spin `[win+8] == 0` (bounded). `false` on gate fail or spin timeout.
///
/// SAFETY: raw MMIO into the BMC DSP page-copy window.
#[inline]
pub unsafe fn copy_dram_io_prog_page(chan: u32, src: u32, len: u32, dst: u32) -> bool {
    if !copy_page_gates(chan, src, len, dst) {
        return false;
    }
    let win = COPY_PAGE_BASE + (chan as usize) * REG_WIN_STRIDE;
    for i in 0..(len >> PAGE_SHIFT) {
        reg_write(win, src + i * 0x400 | 0x1_0000);
        reg_write(win + 4, dst + i * 0x400);
        let mut done = false;
        for _ in 0..SPIN_CAP {
            if reg_read(win + 8) == 0 {
                done = true;
                break;
            }
        }
        if !done {
            return false;
        }
    }
    true
}

/// Page ctl word law (pure): `chan <= 5`, `off` 0x400-aligned `<= 0x2fff`,
/// `wd` 0x400-aligned `<= 0x2fff` (gates 0x22b–0x22f); store
/// `[ctl + (off>>10)*4] = wd | 0x80000000`.
#[inline]
pub const fn set_page_gates(chan: u32, off: u32, wd: u32) -> bool {
    chan <= 5
        && off & PAGE_MASK == 0
        && wd & PAGE_MASK == 0
        && off < PAGE_ADDR_MAX
        && wd < PAGE_ADDR_MAX
}

/// Set a prog-page ctl word (`SetDramIOProgPage 0x0112CCEE`).
///
/// SAFETY: raw MMIO into the BMC DSP page-ctl window.
#[inline]
pub unsafe fn set_dram_io_prog_page(chan: u32, off: u32, wd: u32) -> bool {
    if !set_page_gates(chan, off, wd) {
        return false;
    }
    reg_write(
        PAGE_CTL_BASE + (chan as usize) * REG_WIN_STRIDE + ((off >> PAGE_SHIFT) as usize) * 4,
        wd | STOP_CTL,
    );
    true
}

/// Trigger the prog-page DMA (`TriggerDramIOProgPage 0x0112CD62`):
/// `chan < 6` → `[ctl+0x40] = (trig8 ? 8 : 2) << 0x1c`. The vendor tail
/// fires `IpcTxBytes 0x01124C5C` (CH6 notify, ctx `g_dwIpcChWd9da04`) —
/// the Rust caller rides the CH6 TX lane leg for the notify.
///
/// SAFETY: raw MMIO into the BMC DSP page-ctl window.
#[inline]
pub unsafe fn trigger_dram_io_prog_page(chan: u32, trig8: bool) -> bool {
    if chan >= 6 {
        return false;
    }
    reg_write(
        PAGE_CTL_BASE + (chan as usize) * REG_WIN_STRIDE + 0x40,
        (if trig8 { 8 } else { 2 }) << 0x1C,
    );
    true
}

/// Page count for a byte span (`SetDramIOProgSegPagesImpl 0x0112F420`):
/// `(len + 0x3ff) >> 10`.
#[inline]
pub const fn seg_page_count(len: u32) -> u32 {
    (len + 0x3FF) >> PAGE_SHIFT
}

/// Page-set execution law: the per-page loop runs only when
/// `1 <= pages <= 0xc` (clamp 12; `pages > 0xc` SKIPS all sets and the
/// trigger still fires — body rule).
#[inline]
pub const fn seg_pages_exec(pages: u32) -> bool {
    pages >= 1 && pages <= 0xC
}

/// Page-rounded byte span of a segment (`CopyDramIOProgSegPagesImpl
/// 0x0112F554` / `DmaKickDramIOProgSegPages 0x0112F48E` word law):
/// `(len + addr + 0x3ff) & ~0x3ff − (addr & ~0x3ff)`.
#[inline]
pub const fn seg_span(addr: u32, len: u32) -> u32 {
    ((addr + len + 0x3FF) & !PAGE_MASK) - (addr & !PAGE_MASK)
}

/// Segment capacity pre-gate (`WriteUniqueDspProgSegmentImpl
/// 0x0112EFA2` 0x113 / `WriteUniqueDramIOProgSegmentPreImpl 0x0112F0D8`
/// 0x165/0x166): every packet entry length must be `<=` the dev
/// segment-table capacity word (dram-io twin checks two entry fields).
#[inline]
pub const fn seg_caps_ok(caps: &[u32], lens: &[u32]) -> bool {
    if lens.len() > caps.len() {
        return false;
    }
    let mut i = 0;
    while i < lens.len() {
        if caps[i] < lens[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// Per-chan dram-io prog flag byte cell (`0x2008_5BB4 + chan`).
#[inline(always)]
pub const fn dram_io_prog_flag(chan: u32) -> usize {
    crate::sram::DRAM_IO_PROG_FLAGS + chan as usize
}

/// Flush + clear the per-chan dram-io prog flag
/// (`DramIOProgFlagClearKick 0x0112F2C6`): `DspListFlush(fFlush)` →
/// flag byte nonzero → clear → the vendor fires the copy-pages vtable
/// kick (`+0x5c`) — the Rust caller rides
/// `CopyDramIOProgSegPagesImpl`-style legs itself. `false` = flush
/// failed / flag was already clear (vendor returns without kick).
///
/// SAFETY: raw MMIO flush + flag cell.
#[inline]
pub unsafe fn dram_io_prog_flag_clear_kick(chan: u32, f_flush: bool) -> bool {
    if !list_flush(f_flush) {
        return false;
    }
    let cell = dram_io_prog_flag(chan);
    if reg_read(cell) & 0xFF == 0 {
        return false;
    }
    reg_write(cell, reg_read(cell) & !0xFF);
    true
}

/// Set + trigger a segment's prog pages
/// (`SetDramIOProgSegPagesImpl 0x0112EAA2`-family law): busy byte
/// `BB0[2]` set → `pages = seg_page_count(len)`; when
/// [`seg_pages_exec`] set per page `src+i*0x400 → dst+i*0x400` →
/// **trigger always fires** (`trig8` = `fTrigger`) → busy clear.
/// `false` = a page-set gate failed (trigger still fires, vendor law).
///
/// SAFETY: raw MMIO into the page-ctl window.
#[inline]
pub unsafe fn set_dram_io_prog_seg_pages(
    chan: u32,
    src: u32,
    len: u32,
    dst: u32,
    trigger: bool,
) -> bool {
    let busy = reg_read(crate::sram::DSP_PROG_BUSY);
    // `g_abDspProgBusyWdBB0._2_1_` = byte INDEX 2 → bits 0x00FF_0000.
    reg_write(crate::sram::DSP_PROG_BUSY, busy & !0xFF_0000 | 0x0001_0000);
    let pages = seg_page_count(len);
    let mut ok = true;
    if seg_pages_exec(pages) {
        for i in 0..pages {
            ok &= set_dram_io_prog_page(chan, src + i * 0x400, dst + i * 0x400);
        }
    }
    let trig_ok = trigger_dram_io_prog_page(chan, trigger);
    reg_write(crate::sram::DSP_PROG_BUSY, busy & !0xFF_0000);
    ok && trig_ok
}

// ---- Desc-list PROG writer (DspListedMemcpy 0x0112C0E0 / DspListKick
// ---- 0x0112C20A / DspListFlush 0x0112C4F4 / StackWriteDramIOProg
// ---- 0x0112C7B4, ledgers #335/#336, body rules, #730) ----

/// Desc-list entry array base (`g_dwDspDescSrcA4`, #335 records
/// `0x200A78A4`): per-entry stride `0x10` — `+0` dsp-dst? **`+0` src
/// (cpu), `+4` dst (dsp), `+8` next-link, `+0xc` ctl** (the
/// `SrcA4/DstA8/LinkAC/CtlB0` word cells).
pub const DESC_BASE: usize = 0x200A_78A4;
/// Desc capacity: enqueue gate `chunks + idx < 0x21` (0x159).
pub const DESC_CAP: u32 = 0x21;
/// Max words per desc entry (chunk clamp).
pub const DESC_CHUNK_WORDS: u32 = 0xFFF;
/// Kick lane array (`g_dwDspKickCtlA9C`, #335: `[idx*0x10] = 0`,
/// `[idx*0x10+4] |= 0x80000000`).
pub const KICK_LANE_BASE: usize = 0x200A_789C;
/// Kick register window (`0x4003_1120..30` = the 4 desc heads + list ctl).
pub const KICK_REGS: usize = 0x4003_1120;
/// The ack-bit-4 event ctx pointer (`LblDspAck4Ven 0x0112C27C`, thumb +1).
pub const ACK4_VEN_CTX: u32 = 0x0112_C27D;

/// `DspListedMemcpy` word count: `(len + ((len>>0x1f)>>0x1e)) >> 2` —
/// positive truncates, negative rounds away from zero (body rule).
#[inline]
pub const fn memcpy_words(len: i32) -> i32 {
    (len + if len < 0 { -1 } else { 0 }) >> 2
}

/// Chunks needed for `words`: `(words + 0xffe) / 0xfff`.
#[inline]
pub const fn memcpy_chunks(words: u32) -> u32 {
    (words + 0xFFE) / DESC_CHUNK_WORDS
}

/// Capacity gate (0x159): `chunks + idx < 0x21`.
#[inline]
pub const fn memcpy_fits(words: u32, idx: u32) -> bool {
    memcpy_chunks(words) + idx < DESC_CAP
}

/// Desc ctl word law: `prev & 0x7ffff000 | chunk & 0xfff | 0x4000000`.
#[inline]
pub const fn desc_ctl(prev: u32, chunk: u32) -> u32 {
    prev & 0x7FFF_F000 | chunk & 0xFFF | 0x0400_0000
}

/// Desc link word: address of the **next entry** (`+0x10` stride).
#[inline]
pub const fn desc_link(idx: u32) -> u32 {
    (DESC_BASE + (idx as usize + 1) * 0x10) as u32
}

/// List state values (`g_abDspListStateB94` byte): `0` idle, `'\x01'`
/// armed (flush-eligible), `'\x02'` flush-in-flight.
pub const STATE_IDLE: u32 = 0;
pub const STATE_ARMED: u32 = 1;
pub const STATE_FLUSH: u32 = 2;

/// Reset the desc index (`DspListIdxClear 0x0112C202`).
#[inline]
pub unsafe fn list_idx_clear() {
    reg_write(crate::sram::DSP_DESC_IDX, 0);
}

/// Enqueue a desc-list memcpy (`DspListedMemcpy 0x0112C0E0`):
/// 4-byte align gate (0x153) → capacity gate (0x159) → per chunk
/// `[+8] = link, [+0] = src, [+4] = dst, [+0xc] = ctl word`, advancing
/// `src/dst` by `chunk*4` and bumping the desc index. `false` on gate
/// fail (nothing enqueued).
///
/// SAFETY: raw MMIO + shared RAM desc array; `src_ptr` must point to
/// `len` readable bytes.
#[inline]
pub unsafe fn listed_memcpy(src_ptr: u32, dst_cell: u32, len: i32) -> bool {
    if (src_ptr | dst_cell | len as u32) & 3 != 0 {
        return false;
    }
    let mut words = memcpy_words(len) as u32;
    let mut idx = reg_read(crate::sram::DSP_DESC_IDX);
    if !memcpy_fits(words, idx) {
        return false;
    }
    let mut src = src_ptr;
    let mut dst = dst_cell;
    while words != 0 {
        let chunk = if words > DESC_CHUNK_WORDS { DESC_CHUNK_WORDS } else { words };
        let e = DESC_BASE + (idx as usize) * 0x10;
        reg_write(e + 8, desc_link(idx));
        reg_write(e, src);
        reg_write(e + 4, dst);
        reg_write(e + 0xC, desc_ctl(reg_read(e + 0xC), chunk));
        src += chunk * 4;
        dst += chunk * 4;
        words -= chunk;
        idx += 1;
    }
    reg_write(crate::sram::DSP_DESC_IDX, idx);
    true
}

/// Kick the armed desc list (`DspListKick 0x0112C20A`): `idx == 0` →
/// no-op; else event-ctx cell, lane clear + busy-bit, and the 5 kick
/// registers `0x4003_1120..30` = the desc **entry-0** words + list ctl.
/// `false` when nothing was armed.
///
/// SAFETY: raw MMIO kick window.
#[inline]
pub unsafe fn list_kick(event_pp: u32) -> bool {
    let idx = reg_read(crate::sram::DSP_DESC_IDX);
    if idx == 0 {
        return false;
    }
    reg_write(crate::sram::DSP_EVENT_PTR, event_pp);
    let lane = KICK_LANE_BASE + (idx as usize) * 0x10;
    reg_write(lane, 0);
    super::reg_set(lane + 4, 0x8000_0000);
    reg_write(KICK_REGS, reg_read(DESC_BASE));
    reg_write(KICK_REGS + 4, reg_read(DESC_BASE + 4));
    reg_write(KICK_REGS + 8, reg_read(DESC_BASE + 8));
    reg_write(KICK_REGS + 0xC, reg_read(DESC_BASE + 0xC));
    reg_write(KICK_REGS + 0x10, reg_read(crate::sram::DSP_LIST_CTL));
    true
}

/// Flush the armed list (`DspListFlush 0x0112C4F4`): state must be
/// `'\x01'` → clear ack bit 4 → state `'\x02'` → kick on the ack-4 ven;
/// with `f_wait` spin ack bit 4 (bounded), clear it, state `0`.
/// `false` = not armed / spin timeout.
///
/// SAFETY: raw MMIO kick window + ack cell.
#[inline]
pub unsafe fn list_flush(f_wait: bool) -> bool {
    if reg_read(crate::sram::DSP_LIST_STATE) & 0xFF != STATE_ARMED {
        return false;
    }
    reg_clear(crate::sram::DSP_ACK_WORD, 4);
    reg_write(crate::sram::DSP_LIST_STATE, STATE_FLUSH);
    if !list_kick(ACK4_VEN_CTX) {
        return false;
    }
    if !f_wait {
        return true;
    }
    for _ in 0..SPIN_CAP {
        if reg_read(crate::sram::DSP_ACK_WORD) & 4 != 0 {
            reg_clear(crate::sram::DSP_ACK_WORD, 4);
            reg_write(crate::sram::DSP_LIST_STATE, STATE_IDLE);
            return true;
        }
    }
    false
}

/// Write a DRAM-IO program region (`StackWriteDramIOProg 0x0112C7B4`):
/// gates chan ≤ 5 (0x153) + `(raw|len) & 7` (0x154); state `'\x02'`
/// warns (0x155, not fatal); `len == 0` = no-op success. Small writes
/// (`len < 0x40`): word copy straight into `tab[chan] + raw` (the vendor
/// 2-word unrolled loop). Large writes: state-2 ack-4 spin + state `1`
/// + idx clear + desc-list enqueue of `(src, dst)`. The vendor's
/// enqueue fires from the stir-kick; the Rust caller pairs
/// [`list_flush`].
///
/// SAFETY: raw MMIO into the DRAM-IO window; `src` must be 4-byte
/// aligned to the vendor law when `len >= 0x40` (desc src word).
#[inline]
pub unsafe fn write_dram_io_prog(chan: u32, raw: u32, src: &[u32], area2: bool) -> bool {
    let len = (src.len() * 4) as u32;
    if chan > 5 || (raw | len) & 7 != 0 {
        return false;
    }
    if len == 0 {
        return true;
    }
    let base = if area2 {
        super::dram_io::DRAM_IO2_BASE
    } else {
        super::dram_io::DRAM_IO1_BASE
    };
    let dst = base + (chan as usize) * super::dram_io::DRAM_IO_CHAN_STRIDE + raw as usize;
    if len < super::dram_io::SMALL_WRITE_MAX as u32 {
        for (i, w) in src.iter().enumerate() {
            reg_write(dst + i * 4, *w);
        }
        return true;
    }
    // Large-write leg: drain a pending flush (state-2 spin), arm, enqueue.
    if reg_read(crate::sram::DSP_LIST_STATE) & 0xFF == STATE_FLUSH {
        for _ in 0..SPIN_CAP {
            if reg_read(crate::sram::DSP_ACK_WORD) & 4 != 0 {
                reg_clear(crate::sram::DSP_ACK_WORD, 4);
                break;
            }
        }
        reg_write(crate::sram::DSP_LIST_STATE, STATE_ARMED);
    }
    list_idx_clear();
    listed_memcpy(src.as_ptr() as u32, dst as u32, len as i32)
}

// ---- Raw literal window + NOP fill + prog-addr mapper (#731) ----

/// `g_adDspLitPtrTab284` = `0x41104700 + chan*0x10000` (live tab, #731).
pub const LIT_RAW_BASE: usize = 0x4110_4700;

/// Raw-literal align-shift law (`WriteLiteralRaw 0x0112C378`):
/// `fAlign → val << ((4 - size) * 8 & 0xff)`.
#[inline]
pub const fn raw_align_shift(val: u32, size: u32, align: bool) -> u32 {
    if align {
        val << ((4 - size) * 8 & 0xFF)
    } else {
        val
    }
}

/// Write the raw literal window (`WriteLiteralRaw 0x0112C378`): gates
/// chan ≤ 6 (0x287) + size 2..=4 (0x288) → `[win] = lit_ctl(raw, size)`
/// → `[win+4] = shifted val`.
///
/// SAFETY: raw MMIO into the BMC DSP raw-literal window.
#[inline]
pub unsafe fn write_literal_raw(chan: u32, raw: u32, size: u32, val: u32, align: bool) -> bool {
    if !lit_gates(chan, size) {
        return false;
    }
    let win = LIT_RAW_BASE + (chan as usize) * REG_WIN_STRIDE;
    reg_write(win, lit_ctl(raw, size));
    reg_write(win + 4, raw_align_shift(val, size, align));
    true
}

/// Read the raw literal window (`ReadLiteralRaw 0x0112C538`): gates →
/// `[win] = lit_ctl(raw, size)` → spin DSP-busy bit31 → `[win+4]`,
/// `fAlign → >> ((4-size)*8)`. `None` on gate fail / spin timeout.
///
/// SAFETY: raw MMIO of the BMC DSP raw-literal window.
#[inline]
pub unsafe fn read_literal_raw(chan: u32, raw: u32, size: u32, align: bool) -> Option<u32> {
    if !lit_gates(chan, size) {
        return None;
    }
    let win = LIT_RAW_BASE + (chan as usize) * REG_WIN_STRIDE;
    reg_write(win, lit_ctl(raw, size));
    for _ in 0..SPIN_CAP {
        if reg_read(super::kernel_ctl::DSP_BUSY) & 0x8000_0000 == 0 {
            let v = reg_read(win + 4);
            return Some(if align {
                v >> ((4 - size) * 8 & 0xFF)
            } else {
                v
            });
        }
    }
    None
}

/// Prog-region address mapper (pure twin of `GetDramIOProgAdrs
/// 0x0112C9C4` / `GetDspProgAdrs 0x0112C77A`): dram-io gates chan ≤ 5 +
/// 8-align; prog gates chan ≤ 6 + (off|len)&7.
#[inline]
pub const fn dram_io_prog_adrs(chan: u32, off: u32, area2: bool) -> Option<usize> {
    if chan <= 5 && off & 7 == 0 {
        Some(
            (if area2 {
                super::dram_io::DRAM_IO2_BASE
            } else {
                super::dram_io::DRAM_IO1_BASE
            }) + chan as usize * super::dram_io::DRAM_IO_CHAN_STRIDE
                + off as usize,
        )
    } else {
        None
    }
}

/// DSP prog-region base (`g_adDspProgBaseTab164` = `0x41480000 +
/// chan*0x100000`, live tab).
pub const PROG_BASE: usize = 0x4148_0000;
pub const PROG_CHAN_STRIDE: usize = 0x10_0000;

/// Prog address mapper: `chan <= 6` + 8-align → `PROG_BASE +
/// chan*0x100000 + off`.
#[inline]
pub const fn dsp_prog_adrs(chan: u32, off: u32) -> Option<usize> {
    if chan <= 6 && off & 7 == 0 {
        Some(PROG_BASE + chan as usize * PROG_CHAN_STRIDE + off as usize)
    } else {
        None
    }
}

/// Bootstrap the DSP driver (`DspDrvInit 0x0112C2A0`, #335 body): init
/// count clamp → flag word `0x2000_0000` (+ mirror) → state 0 → slot
/// event cfg 8–0xd to the ack-2 ven, 0x17 to the ack-1 ven → debug-halt
/// byte `0x20` → NVIC ISER `0x40000` → 32-entry desc clear with the ctl
/// mask ladder → list ctl `0x8001`. The SlotEventCfgExt leg rides the
/// kernel-ctl IRQ slot table ([`super::kernel_ctl::irq_slot`]); the ven
/// ctx pointers are the vendor code labels.
///
/// SAFETY: boot-time MMIO + RAM seeding; call once.
#[inline]
pub unsafe fn drv_init() {
    if (reg_read(crate::sram::DSP_INIT_CNT) as i32) < 0 {
        reg_write(crate::sram::DSP_INIT_CNT, 0);
    }
    reg_write(crate::sram::DSP_FLAG_WORD, 0x2000_0000);
    reg_write(0x4110_0004, 0x2000_0000);
    reg_write(crate::sram::DSP_LIST_STATE, STATE_IDLE);
    // Slot event cfg: IRQ slots 8..=13 -> ack-2 ven, 0x17 -> ack-1 ven.
    for n in 8..=0xd {
        reg_write(super::kernel_ctl::irq_slot(n as usize), 0x0112_C289); // LblDspAckBit2Ven+1
    }
    reg_write(super::kernel_ctl::irq_slot(0x17), 0x0112_C295); // LblDspAckBit1Ven+1
    // Debug-halt control byte 0xE000_E412 = 0x20 (g_dwDbgHaltCtlE412).
    reg_write(0xE000_E412, 0x20);
    // NVIC ISER: IRQ 18 (bit 0x40000 of ISER0).
    super::nvic::irq_enable(18);
    // Desc clear: 32 entries, 3 words zeroed + the ctl mask ladder
    // (DspDrvInit 0x0112C2A0 exact sequence).
    for i in 0..0x20usize {
        let e = DESC_BASE + i * 0x10;
        reg_write(e, 0);
        reg_write(e + 4, 0);
        reg_write(e + 8, 0);
        let mut c = reg_read(e + 0xC);
        c = (c & 0xFFFF_8000) + 0x3000;
        c = (c & 0xFFFC_7FFF) + 0x18000;
        c = (c & 0xFFE3_FFFF) + 0x8_0000;
        c = (c & 0xFF1F_FFFF) + 0x40_0000;
        c = (c & 0x8CFF_FFFF) | 0x0C00_0000;
        c = (c + 0x3000_0000) & 0x7FFF_FFFF;
        reg_write(e + 0xC, c);
    }
    reg_write(crate::sram::DSP_LIST_CTL, 0x8001);
}

// ---- PROG writer band (StackWriteDspProg 0x0112C3D2 / StackFillDspProgNop
// ---- 0x0112CA0A / WriteDspProgAllImpl 0x0112EAA2, #337 + bodies, #735) ----

/// DSP prog NOP word (the listed-memset fill value).
pub const DSP_NOP_WORD: u32 = 0x0001_0001;

/// Prog-write gates (`StackWriteDspProg` 0xe5/0xe6): `chan <= 6`,
/// `(raw|len) & 1 == 0` (even-byte law, NOT the 8-align of the
/// dram-io twin).
#[inline]
pub const fn prog_write_gates(chan: u32, raw: u32, len: u32) -> bool {
    chan <= 6 && (raw | len) & 1 == 0
}

/// Listed-**memset** ctl law (`DSP_listed_memset` 0x0112C268 family):
/// `prev & 0x7BFF_F000 | chunk & 0xfff` — no `0x4000000` copy bit (the
/// src is always the fill cell).
#[inline]
pub const fn fill_ctl(prev: u32, chunk: u32) -> u32 {
    prev & 0x7BFF_F000 | chunk & 0xFFF
}

/// Enqueue a listed memset (the fill leg of `StackFillDspProgNop` →
/// `DSP_listed_memset`): align gate `(dst|len) & 3` (0x18c), fill cell
/// `DSP_FILL_SRC` = fill word, capacity `chunks + idx <= 0x20` (0x194),
/// per chunk `[+0] = fill-cell addr, [+4] = dst, [+8] = link,
/// [+0xc] = fill_ctl`, dst advances `chunk*4`.
fn listed_memset_fill_val(dst: u32, len: u32, fill_word: u32) -> bool {
    let mut words = memcpy_words(len as i32) as u32;
    let mut idx = unsafe { reg_read(crate::sram::DSP_DESC_IDX) };
    if (dst | len) & 3 != 0 || memcpy_chunks(words) + idx > 0x20 {
        return false;
    }
    unsafe {
        reg_write(crate::sram::DSP_FILL_SRC, fill_word);
    }
    let mut d = dst;
    while words != 0 {
        let chunk = if words > DESC_CHUNK_WORDS { DESC_CHUNK_WORDS } else { words };
        let e = DESC_BASE + (idx as usize) * 0x10;
        unsafe {
            reg_write(e, crate::sram::DSP_FILL_SRC as u32);
            reg_write(e + 4, d);
            reg_write(e + 8, desc_link(idx));
            reg_write(e + 0xC, fill_ctl(reg_read(e + 0xC), chunk));
        }
        d += chunk * 4;
        words -= chunk;
        idx += 1;
    }
    unsafe { reg_write(crate::sram::DSP_DESC_IDX, idx) };
    true
}

/// Desc-list state drain leg shared by the two prog writers
/// (`StackWriteDspProg`/`StackFillDspProgNop` 0x1d0-shape): state-2 →
/// bounded ack-4 spin + clear → arm + idx clear; state-1 → join as
/// armed; state-0 → arm + idx clear. `false` = spin timeout.
unsafe fn list_arm_for_enqueue() -> bool {
    let state = reg_read(crate::sram::DSP_LIST_STATE) & 0xFF;
    if state == STATE_FLUSH {
        let mut acked = false;
        for _ in 0..SPIN_CAP {
            if reg_read(DSP_ACK_WORD) & 4 != 0 {
                reg_clear(DSP_ACK_WORD, 4);
                acked = true;
                break;
            }
        }
        if !acked {
            return false; // spin never saw the ack
        }
        reg_write(crate::sram::DSP_LIST_STATE, STATE_ARMED);
        list_idx_clear();
        true
    } else {
        if state == STATE_IDLE {
            reg_write(crate::sram::DSP_LIST_STATE, STATE_ARMED);
            list_idx_clear();
        }
        true
    }
}

/// Write a DSP prog region (`StackWriteDspProg 0x0112C3D2`): gates →
/// dst = prog base tab + raw; 2-aligned head literal
/// (`(u16)*src`, align-shifted) and tail literal (last word's high
/// half, unshifted) via `WriteLiteralRaw(chan, ·, 2, ·)`; then
/// `len < 0x40` = direct word copy, else state arm + desc-list
/// enqueue. `false` = gate fail / spin timeout / enqueue capacity.
///
/// SAFETY: raw MMIO into the DSP prog window + desc RAM; `src` words
/// are read per the vendor head/tail word law (the tail literal reads
/// word `((len+3)>>2)-1` — guarded where the vendor reads past it).
#[inline]
pub unsafe fn write_dsp_prog(chan: u32, raw: u32, src: &[u32]) -> bool {
    let mut len = (src.len() * 4) as u32;
    if !prog_write_gates(chan, raw, len) {
        return false;
    }
    if len == 0 {
        return true;
    }
    let mut dst = (PROG_BASE + chan as usize * PROG_CHAN_STRIDE + raw as usize) as u32;
    let mut si = 0usize;
    if dst & 2 != 0 {
        if !write_literal_raw(chan, dst, 2, src[0] & 0xFFFF, true) {
            return false;
        }
        len -= 2;
        dst += 2;
        si += 1;
    }
    if len & 2 != 0 {
        let ti = si + (((len + 3) >> 2) as usize) - 1;
        let v = src.get(ti).copied().unwrap_or(0) & 0xFFFF_0000;
        if !write_literal_raw(chan, (len & !3) + dst, 2, v, false) {
            return false;
        }
        len -= 2;
    }
    if len < 0x40 {
        for i in 0..(len >> 2) as usize {
            reg_write(dst as usize + i * 4, src[si + i]);
        }
        return true;
    }
    if !list_arm_for_enqueue() {
        return false;
    }
    // Enqueue leg: the vendor passes the POST-SHIFT pointers (head-word
    // consumed): src = slice word `si`, dst = the shifted cell.
    let src_ptr = src.as_ptr().add(si) as u32;
    listed_memcpy(src_ptr, dst, len as i32)
}

/// Fill a DSP prog region with NOPs (`StackFillDspProgNop 0x0112CA0A`):
/// same gates as `write_dsp_prog`; 2-aligned head/tail 2-byte literals
/// with value `1` (both align-shifted); then enqueue when `len > 0x3f`
/// **or** the list is already armed (state 1), else a direct NOP word
/// fill. `false` = gate fail / spin timeout / enqueue reject.
///
/// SAFETY: raw MMIO into the DSP prog window + desc RAM.
#[inline]
pub unsafe fn fill_dsp_prog_nop(chan: u32, raw: u32, len: u32) -> bool {
    if !prog_write_gates(chan, raw, len) {
        return false;
    }
    let mut len = len;
    let mut dst = (PROG_BASE + chan as usize * PROG_CHAN_STRIDE + raw as usize) as u32;
    if len != 0 {
        if dst & 2 != 0 {
            if !write_literal_raw(chan, dst, 2, 1, true) {
                return false;
            }
            len -= 2;
            dst += 2;
        }
        if len & 2 != 0 {
            if !write_literal_raw(chan, (len & !3) + dst, 2, 1, true) {
                return false;
            }
            len -= 2;
        }
        if len > 0x3F {
            if !list_arm_for_enqueue() {
                return false;
            }
            return listed_memset_fill_val(dst, len, DSP_NOP_WORD);
        }
    }
    if reg_read(crate::sram::DSP_LIST_STATE) & 0xFF == STATE_ARMED {
        return listed_memset_fill_val(dst, len, DSP_NOP_WORD);
    }
    // Direct NOP word fill (vendor 2-word unroll).
    for i in 0..(len >> 2) as usize {
        reg_write(dst as usize + i * 4, DSP_NOP_WORD);
    }
    true
}

/// Write all DSP prog entries + optional flush (`WriteDspProgAllImpl
/// 0x0112EAA2` law): prog-busy byte `BB0[0]` 1 → per-entry
/// [`write_dsp_prog`] → `fFlush` → [`list_flush`] (wait) → busy clear.
/// The manager packet gates (chan-match, mode 0) are caller-side
/// contract. The vendor's busy-set warning leg (0x46, non-fatal) has
/// no Rust leg; concurrent prog writers serialize at the caller.
///
/// SAFETY: raw MMIO prog-window writes; `chan` must match the device
/// context (`<= 6`).
#[inline]
pub unsafe fn write_dsp_prog_all(chan: u32, entries: &[(u32, &[u32])], flush: bool) -> bool {
    if chan > 6 {
        return false;
    }
    let busy = reg_read(crate::sram::DSP_PROG_BUSY);
    reg_write(crate::sram::DSP_PROG_BUSY, busy & !0xFF | 1);
    let mut ok = true;
    for (raw, src) in entries {
        ok &= write_dsp_prog(chan, *raw, src);
    }
    if flush && !list_flush(true) {
        ok = false;
    }
    reg_write(crate::sram::DSP_PROG_BUSY, busy & !0xFF);
    ok
}

/// dram-io prog writer gates (`StackFillDramIOProgNop` 0x1f8 /
/// `ReadDramIOProg` 0x176): `chan <= 5` + `(raw|len) & 7 == 0`
/// (**8-align**, unlike the DSP prog twin's `(raw|len) & 1`).
#[inline]
pub const fn dram_io_prog_gates(chan: u32, raw: u32, len: u32) -> bool {
    chan <= 5 && (raw | len) & 7 == 0
}

/// 8-byte NOP-scan marker word (`WriteDramIOProgAllImpl 0x0112EB48`):
/// a data pair `[NOP_SCAN_MARK, 0]` (word `-0x7f800001`) emits an
/// 8-byte `StackWriteDramIOProg` leg for that pair.
pub const NOP_SCAN_MARK: u32 = 0x807F_FFFF;

/// Fill a dram-io prog region (`StackFillDramIOProgNop 0x0112CB3E`):
/// gates above; state-2 warns only (0x1f9). `len < 0x40` with the list
/// not armed = direct **zero-word** fill (the dram-io NOP value is 0,
/// NOT `DSP_NOP_WORD`); `len >= 0x40` or armed mid-range = state arm +
/// listed memset from fill cell `0`. `false` = gate / spin / enqueue
/// reject.
///
/// SAFETY: raw MMIO into the dram-io prog window + desc RAM.
#[inline]
pub unsafe fn fill_dram_io_prog_nop(chan: u32, raw: u32, len: u32, area2: bool) -> bool {
    if !dram_io_prog_gates(chan, raw, len) {
        return false;
    }
    let Some(dst) = dram_io_prog_adrs(chan, raw, area2) else {
        return false;
    };
    let dst = dst as u32;
    if len < 0x40 {
        if reg_read(crate::sram::DSP_LIST_STATE) & 0xFF != STATE_ARMED {
            for i in 0..(len >> 2) as usize {
                reg_write(dst as usize + i * 4, 0);
            }
            return true;
        }
    } else if !list_arm_for_enqueue() {
        return false;
    }
    listed_memset_fill_val(dst, len, 0)
}

/// Read a dram-io prog region (`ReadDramIOProg 0x0112C8A2`): gates →
/// `len < 0x40` direct word copy from the mapped cell; else state arm
/// + `listed_memcpy` **prog → buffer** (direction flip) → when armed:
/// ack-4 clear, state 2, `list_kick(ACK4_VEN_CTX)` (vendor ignores the
/// kick result), bounded spin for ack-4 + clear + state 0.
/// `false` = gate fail / spin timeout / enqueue reject.
///
/// SAFETY: raw MMIO; the desc engine writes `dst.len()*4` bytes.
pub unsafe fn read_dram_io_prog(chan: u32, raw: u32, dst: &mut [u32], area2: bool) -> bool {
    let len = dst.len() as u32 * 4;
    if !dram_io_prog_gates(chan, raw, len) {
        return false;
    }
    if len == 0 {
        return true;
    }
    let Some(src) = dram_io_prog_adrs(chan, raw, area2) else {
        return false;
    };
    if len < 0x40 {
        for (i, d) in dst.iter_mut().enumerate() {
            *d = reg_read(src + i * 4);
        }
        return true;
    }
    if !list_arm_for_enqueue() {
        return false;
    }
    if !listed_memcpy(src as u32, dst.as_mut_ptr() as u32, len as i32) {
        return false;
    }
    if reg_read(crate::sram::DSP_LIST_STATE) & 0xFF != STATE_ARMED {
        return true;
    }
    reg_clear(DSP_ACK_WORD, 4);
    reg_write(crate::sram::DSP_LIST_STATE, STATE_FLUSH);
    list_kick(ACK4_VEN_CTX);
    for _ in 0..SPIN_CAP {
        if reg_read(DSP_ACK_WORD) & 4 != 0 {
            reg_clear(DSP_ACK_WORD, 4);
            reg_write(crate::sram::DSP_LIST_STATE, STATE_IDLE);
            return true;
        }
    }
    false
}

/// Write all dram-io prog entries (`WriteDramIOProgAllImpl
/// 0x0112EB48` law): gate `chan <= 5` (tighter than the DSP twin's
/// ≤ 6, 0xc0); busy byte `BB0[1]` (`_1_1_`, warn 0x47 non-fatal);
/// NOP-scan pass entries DESCENDING, pairs DESCENDING:
/// `[NOP_SCAN_MARK, 0]` pair → 8-byte `write_dram_io_prog` leg; main
/// pass ascending: per-entry write + `fill_dram_io_prog_nop` pad for
/// `len < total`; `fFlush` → `list_flush(true)`; busy clear. The
/// packet chan-match + **mode 1** gates (0xc2/0xc7) are caller
/// contract.
///
/// SAFETY: raw MMIO dram-io prog writes; `chan` must match the device
/// context (`<= 5`). Entry tuples: `(raw, total_bytes, data)`.
pub unsafe fn write_dram_io_prog_all(
    chan: u32,
    entries: &[(u32, u32, &[u32])],
    flush: bool,
) -> bool {
    if chan > 5 {
        return false;
    }
    let busy = reg_read(crate::sram::DSP_PROG_BUSY);
    reg_write(crate::sram::DSP_PROG_BUSY, busy & !0xFF00 | 0x100);
    let mut ok = true;
    for (raw, _total, data) in entries.iter().rev() {
        let dlen = data.len() as u32 * 4;
        let mut k = (dlen >> 3) as i32 - 1;
        while k >= 0 {
            let i = k as usize;
            if data[i * 2] == NOP_SCAN_MARK && data[i * 2 + 1] == 0 {
                ok &= write_dram_io_prog(chan, raw + (i as u32) * 8, &data[i * 2..i * 2 + 2], false);
            }
            k -= 1;
        }
    }
    for (raw, total, data) in entries {
        ok &= write_dram_io_prog(chan, *raw, data, false);
        let dlen = data.len() as u32 * 4;
        if dlen < *total {
            ok &= fill_dram_io_prog_nop(chan, raw + dlen, total - dlen, false);
        }
    }
    if flush && !list_flush(true) {
        ok = false;
    }
    reg_write(crate::sram::DSP_PROG_BUSY, busy & !0xFF00);
    ok
}

/// Write a unique DSP prog segment (`WriteUniqueDspProgSegmentImpl
/// 0x0112EFA2` law): gates (chan ≤ 6, caps via [`seg_caps_ok`], mode 0)
/// are caller contract; busy byte `BB0[0]` (warn 0x46); per dev entry
/// the DST address comes from the **dev seg table**
/// (`pDev->pSegTbl[i*2]` — the "unique" law), length = entry `+4`,
/// data = entry `+0xc`; NO per-entry NOP pad (the dram-io twin pads);
/// `fFlush` → flush; busy clear. Entry tuples carry the seg-table
/// address in `raw`.
///
/// SAFETY: raw MMIO prog writes; `chan` must match the device ctx.
#[inline]
pub unsafe fn write_unique_dsp_prog_segment(
    chan: u32,
    entries: &[(u32, &[u32])],
    flush: bool,
) -> bool {
    write_dsp_prog_all(chan, entries, flush)
}

/// Pre-kick unique dram-io prog segment write
/// (`WriteUniqueDramIOProgSegmentPreImpl 0x0112F0D8` law): gates
/// chan ≤ 5, caps (entry `+4` **and** `+8` vs seg table, 0x165/0x166),
/// per-chan flag `0x2008_5BB4 + chan` must be CLEAR (0x168) — all
/// caller contract upstream of [`dram_io_prog_flag`]. Leg order: busy
/// byte `BB0[1]` set (warn 0x47) → the two vtable kicks (page-set
/// `+0x60` + copy `+0x5c`) are caller-side legs
/// ([`set_dram_io_prog_seg_pages`] / copy-pages) → **flag[chan] = 1**
/// → per entry: write at seg-tbl2 address + NOP pad when
/// `len < total` → `fFlush` → flush + flag clear (flag survives when
/// not flushing — the later [`dram_io_prog_flag_clear_kick`]) → busy
/// clear. Entry tuples: `(raw_from_segtbl2, total_bytes, data)`.
///
/// SAFETY: raw MMIO dram-io prog writes + flag cell.
pub unsafe fn write_unique_dram_io_prog_segment_pre(
    chan: u32,
    entries: &[(u32, u32, &[u32])],
    flush: bool,
) -> bool {
    if chan > 5 {
        return false;
    }
    if reg_read(dram_io_prog_flag(chan)) & 0xFF != 0 {
        return false;
    }
    let busy = reg_read(crate::sram::DSP_PROG_BUSY);
    reg_write(crate::sram::DSP_PROG_BUSY, busy & !0xFF00 | 0x100);
    reg_write(dram_io_prog_flag(chan), 1);
    let mut ok = true;
    for (raw, total, data) in entries {
        ok &= write_dram_io_prog(chan, *raw, data, false);
        let dlen = data.len() as u32 * 4;
        if dlen < *total {
            ok &= fill_dram_io_prog_nop(chan, raw + dlen, total - dlen, false);
        }
    }
    if flush {
        ok &= list_flush(true);
        reg_write(dram_io_prog_flag(chan), 0);
    }
    reg_write(crate::sram::DSP_PROG_BUSY, busy & !0xFF00);
    ok
}

/// Fill every dram-io prog segment with NOPs (`FillDramIONopSegImpl
/// 0x0112F350` law): gate chan ≤ 5 (0x1c8) + flag[chan] must be CLEAR
/// (0x1c9); busy byte `BB0[1]` (warn 0x47) → **flag[chan] = 1** →
/// per seg-table pair `(addr, len)` a full
/// [`fill_dram_io_prog_nop`](chan, addr, len, false) → `list_flush(true)`
/// → flag clear → busy clear. The vtable kicks (`+0x60` page-set,
/// `+0x5c` copy ×2) are caller-side legs. `false` = gate fail; a
/// fill-leg failure is recorded in the return, legs continue (vendor
/// void legs).
///
/// SAFETY: raw MMIO dram-io prog writes + flag cell.
pub unsafe fn fill_dram_io_nop_seg(chan: u32, segs: &[(u32, u32)]) -> bool {
    if chan > 5 {
        return false;
    }
    if reg_read(dram_io_prog_flag(chan)) & 0xFF != 0 {
        return false;
    }
    let busy = reg_read(crate::sram::DSP_PROG_BUSY);
    reg_write(crate::sram::DSP_PROG_BUSY, busy & !0xFF00 | 0x100);
    reg_write(dram_io_prog_flag(chan), 1);
    let mut ok = true;
    for (raw, len) in segs {
        ok &= fill_dram_io_prog_nop(chan, *raw, *len, false);
    }
    ok &= list_flush(true);
    reg_write(dram_io_prog_flag(chan), 0);
    reg_write(crate::sram::DSP_PROG_BUSY, busy & !0xFF00);
    ok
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

    #[test]
    fn mem_region_table() {
        // Live tab words: type-0 float = 0x41400000+chan*0x100000, bound 0x800.
        let r = mem_region(MemKind::Float, 0).unwrap();
        assert_eq!(r.bases[0], 0x4140_0000);
        assert_eq!(r.bases[5], 0x4190_0000);
        assert_eq!(r.bound, 0x800);
        // Type 3 is chan-invariant.
        let r3 = mem_region(MemKind::Raw, 3).unwrap();
        assert_eq!(r3.bases[2], 0x4113_E000);
        assert_eq!(r3.bound, 0x100);
        // Dead regions: fixed/raw type 2 and 4, types 6..11.
        assert!(mem_region(MemKind::Fixed, 2).is_none());
        assert!(mem_region(MemKind::Raw, 4).is_none());
        assert!(mem_region(MemKind::Float, 6).is_none());
        // Irregular type-4 float list.
        let r4 = mem_region(MemKind::Float, 4).unwrap();
        assert_eq!(r4.bases[0], 0x411D_0000);
        assert_eq!(r4.bases[2], 0x4143_0000);
    }

    #[test]
    fn mem_cell_law() {
        // [base + off*4]; bound-exclusive (bound <= off = assert leg).
        assert_eq!(mem_cell(MemKind::Float, 1, 0, 3), Some(0x4150_0000 + 12));
        assert_eq!(mem_cell(MemKind::Float, 0, 0, 0x800), None); // bound
        assert_eq!(mem_cell(MemKind::Float, 7, 0, 0), None); // chan
        assert_eq!(mem_cell(MemKind::Fixed, 5, 5, 0x3FF), Some(0x4112_9000 + 0xFFC));
    }

    #[test]
    fn page_gates() {
        assert!(copy_page_gates(5, 0x0, 0x3000, 0)); // full span exactly 0x3000
        assert!(!copy_page_gates(6, 0, 0x400, 0)); // chan
        assert!(!copy_page_gates(0, 0x100, 0x400, 0)); // align
        assert!(!copy_page_gates(0, 0, 0x100, 0)); // len align
        assert!(!copy_page_gates(0, 0x2C00, 0x800, 0)); // src+len > 0x3000
        assert!(set_page_gates(0, 0x400, 0x2C00));
        assert!(!set_page_gates(0, 0x2FFF, 0)); // bound
        assert!(!set_page_gates(0, 0, 0x3000)); // wd bound
    }

    #[test]
    fn desc_list_arith() {
        // word count: positive truncates, negative rounds away from zero.
        assert_eq!(memcpy_words(4), 1);
        assert_eq!(memcpy_words(7), 1);
        assert_eq!(memcpy_words(8), 2);
        assert_eq!(memcpy_words(-4), -2); // (-5) >> 2
        // chunk math.
        assert_eq!(memcpy_chunks(0xFFF), 1);
        assert_eq!(memcpy_chunks(0x1000), 2);
        assert_eq!(memcpy_chunks(0x1FFE), 2);
        assert_eq!(memcpy_chunks(0x1FFF), 3);
        // capacity gate: chunks + idx < 0x21.
        assert!(memcpy_fits(0x1000, 0x1E)); // 2 + 0x1E = 0x20
        assert!(!memcpy_fits(0x1000, 0x1F)); // 2 + 0x1F = 0x21
        // ctl word law.
        assert_eq!(desc_ctl(0xFFFF_FFFF, 0x123), 0x7FFF_F000 | 0x123 | 0x0400_0000);
        assert_eq!(desc_ctl(0, DESC_CHUNK_WORDS + 1), 0x0400_0000); // &0xfff mask (clamp is caller-side min)
        // link = next entry address.
        assert_eq!(desc_link(0), (DESC_BASE + 0x10) as u32);
    }

    #[test]
    fn raw_literal_and_adrs() {        // align shift: val << ((4-size)*8), size 2 -> <<16, size 4 -> <<0.
        assert_eq!(raw_align_shift(0xAB, 2, true), 0x00AB_0000);
        assert_eq!(raw_align_shift(0xAB, 4, true), 0xAB);
        assert_eq!(raw_align_shift(0xAB, 2, false), 0xAB);
        // dram-io mapper: chan <= 5, 8-align; area tabs 0x10000 stride.
        assert_eq!(dram_io_prog_adrs(1, 0x10, false), Some(0x4144_0010 + 0x1_0000));
        assert_eq!(dram_io_prog_adrs(1, 8, true), Some(0x4144_4008 + 0x1_0000));
        assert_eq!(dram_io_prog_adrs(6, 0, false), None);
        assert_eq!(dram_io_prog_adrs(0, 3, false), None);
        // prog mapper: chan <= 6, 1 MiB stride.
        assert_eq!(dsp_prog_adrs(6, 0x100), Some(0x4148_0000 + 6 * 0x10_0000 + 0x100));
        assert_eq!(dsp_prog_adrs(7, 0), None);
    }

    #[test]
    fn prog_gates_and_fill_ctl() {
        // Prog-write gate law: even bytes (NOT 8-align): len 6 passes.
        assert!(prog_write_gates(6, 0, 6));
        assert!(prog_write_gates(6, 2, 4));
        assert!(!prog_write_gates(7, 0, 4));
        assert!(!prog_write_gates(0, 1, 4)); // odd raw
        assert!(!prog_write_gates(0, 0, 3)); // odd len
        // memset ctl: mask 0x7BFF_F000, NO copy bit (unlike desc_ctl).
        assert_eq!(fill_ctl(0xFFFF_FFFF, 0x123), 0x7BFF_F000 | 0x123);
        assert_eq!(fill_ctl(0, 0x1000), 0); // &0xfff masks the chunk
        // NOP word law.
        assert_eq!(DSP_NOP_WORD, 0x10001);
    }

    #[test]
    fn seg_page_laws() {
        // Page count rounds up.
        assert_eq!(seg_page_count(0), 0);
        assert_eq!(seg_page_count(1), 1);
        assert_eq!(seg_page_count(0x400), 1);
        assert_eq!(seg_page_count(0x401), 2);
        assert_eq!(seg_page_count(0x2FFF), 0xC);
        assert_eq!(seg_page_count(0x3000), 0xC); // 12 pages
        assert_eq!(seg_page_count(0x3001), 0xD);
        // 13+ pages skip the set loop (trigger still fires).
        assert!(seg_pages_exec(1));
        assert!(seg_pages_exec(0xC));
        assert!(!seg_pages_exec(0));
        assert!(!seg_pages_exec(0xD));
        // Page-rounded span law.
        assert_eq!(seg_span(0x0, 0x400), 0x400);
        assert_eq!(seg_span(0x100, 0x100), 0x400); // rounds to one page
        assert_eq!(seg_span(0x400, 1), 0x400); // page base + 1 byte = one page
        assert_eq!(seg_span(0x200, 0x600), 0x800);
        // Segment capacity pre-gate.
        assert!(seg_caps_ok(&[8, 8, 8], &[4, 8]));
        assert!(!seg_caps_ok(&[8, 7], &[4, 8])); // 8 > 7
        assert!(!seg_caps_ok(&[8], &[4, 4])); // fewer caps than lens
        // Flag cell geometry.
        assert_eq!(dram_io_prog_flag(3), 0x2008_5BB7);
        // dram-io prog gates: 8-align (raw|len), chan <= 5.
        assert!(dram_io_prog_gates(5, 0x100, 8));
        assert!(!dram_io_prog_gates(5, 4, 8)); // raw not 8-aligned
        assert!(!dram_io_prog_gates(5, 0, 4)); // len not 8-aligned
        assert!(!dram_io_prog_gates(6, 0, 8)); // chan bound
        // NOP-scan marker (word -0x7f800001).
        assert_eq!(NOP_SCAN_MARK, (-0x7f80_0001i32) as u32);
    }
}

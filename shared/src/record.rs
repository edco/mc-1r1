//! CH3 record-word codec (cross_core §13 item 5, ledger #732).
//!
//! The stock kit record path (body rules, verified 2026-12-04):
//!
//! - **Message cell** (`MsgTagBlockWrite` Ghidra `0x60325200`): payload
//!   bytes copied to the cell head (length clamped to **7**), then
//!   cell **byte[7] = type << 1**. `MsgWrapTag5Build 0x60324EA8` =
//!   `MsgBufStateClear` (`0x60325070`, byte[7] = 0) + tag-5 write of
//!   4 payload bytes → byte[7] = `0x0A`.
//! - **Dispatch** (`KitRecordSendWord 0x603237A6`):
//!   `kind = byte[7] >> 1`; `2` → `KitWordRelaySend` (`0x603254C6`) leg
//!   (word cell
//!   `0x2000_0458`); `3` → event-record leg (`EventRecordCopy4`
//!   `0x60324E70`); `5` → the record leg: `RecordHeadCopy4`
//!   (`0x60324EC0`) copies the cell's first 4 bytes into a record
//!   word, then the **kind-stamp remap** (below) → enqueue loop
//!   `while (!KitSampleEnqueue(&rec)) McSysTimeSet(2)`
//!   (`KitSampleEnqueue` Ghidra `0x603235F2`).
//! - **Enqueue gate** (`KitSampleEnqueue` Ghidra `0x603235F2`): pushes
//!   (`SampleRingPush 0x603367B6`) only when
//!   `SampleRingSpace 0x60336846() > 0x10`.
//! - `IPCNotifySend 0x6032E934` kit cell `(1, 8, slot, 0)` → record
//!   word LE `1 | 8<<8 | slot<<16` (high nibble of byte0 = 0 → no
//!   stamp; low nibble 1 ≠ 9 → no ctx gate; straight enqueue).
//!
//! Kind-stamp law (byte0 high nibble, `dwRec >> 4 & 0xf`, remapped
//! onto the same nibble): kinds `1,2,4,5,6,7,8,0xc → 0x10`; `9 →
//! 0x20`; `10 → 0x30`; anything else keeps the word untouched. The
//! gate reads byte0's **low** nibble: code `9` with `*szCtx != 0`
//! skips the enqueue (kit-enqueue-skip leg).
//!
//! The full per-record field maps (rec ids 0x226/0x3c9/0x3ca/0x484…)
//! stay a PLAN §9 codegen item; this module is the wire-level word law
//! every sender rides. The kernel message-slot refcount legs
//! (`AtomicCounterDec`/`SlotFinalizeChain`) are object-model machinery,
//! not wire content, and are not modeled here.

/// `MsgTagBlockWrite` payload clamp: length > 7 becomes 7.
#[inline]
pub const fn tag_write_len(len: u32) -> u32 {
    if len > 7 {
        7
    } else {
        len
    }
}

/// Message cell byte[7] law (`MsgTagBlockWrite`): `type << 1`.
#[inline]
pub const fn tag_byte(kind: u32) -> u8 {
    (kind << 1) as u8
}

/// `KitRecordSendWord` dispatch read: `byte[7] >> 1`.
#[inline]
pub const fn kind_of(b7: u8) -> u32 {
    (b7 >> 1) as u32
}

/// Kind-stamp remap value (byte0 high nibble → stamp word); `None` =
/// keep the record word untouched (the switch default).
#[inline]
pub const fn rec_stamp(hi_nibble: u32) -> Option<u32> {
    match hi_nibble {
        1 | 2 | 4 | 5 | 6 | 7 | 8 | 0xC => Some(0x10),
        9 => Some(0x20),
        10 => Some(0x30),
        _ => None,
    }
}

/// Apply the kind-stamp remap to a record word (kind-5 leg,
/// `KitRecordSendWord` switch on `rec >> 4 & 0xf`).
#[inline]
pub const fn rec_stamp_apply(rec: u32) -> u32 {
    match rec_stamp((rec >> 4) & 0xF) {
        Some(stamp) => rec & 0xFFFF_FF0F | stamp,
        None => rec,
    }
}

/// Kind-5 gate (`kitEnqSkip`): record code `9` + non-zero ctx byte →
/// skip the enqueue (return after unlock).
#[inline]
pub const fn rec_enqueue_skip(rec: u32, ctx_byte: u8) -> bool {
    rec & 0xF == 9 && ctx_byte != 0
}

/// `KitSampleEnqueue` push gate: `SampleRingSpace() > 0x10`.
#[inline]
pub const fn sample_ring_can_push(space: u32) -> bool {
    space > 0x10
}

/// `IPCNotifySend` kit message cell `(1, 8, slot, 0)` as the LE record
/// word (byte0 = 1, byte1 = 8, byte2 = slot).
#[inline]
pub const fn kit_notify_word(slot: u32) -> u32 {
    1 | 8 << 8 | (slot & 0xFF) << 16
}

// ---- Tpl field record packer (cross_core §10, ledger #751) ----------------
//
// Template-driven record pack/unpack (`RecRecordFieldsPack 0x01015AAC`
// / `RecRecordFieldsUnpack 0x01015CAC`, plate #669): the field map is
// DATA — `TplCtx.pFields` is a table of **16-byte field descriptors**;
// descriptor byte `0xE` **high nibble** = field width (nibbles:
// 1/2/4/8), byte `0xF` bit1 = delta leg: `delta =
// g_adSmpDeltaTab[(byte0xF & 0x7C)/4]` (table `0x010420B8` via pool
// cell `0x01015EF4`; the vendor indexes it by BYTE offset). Field
// value = `TplFieldReadEval(...) + delta`, nibble-packed big-endian:
// w1: lane0 = `v & 0x7F`; w2: lane0 = `v>>4 & 0xF`, lane1 = `v & 0xF`;
// w4: lanes 0..3 = nibbles of the low 16 bits (MSB first);
// w8: lanes 0..3 = nibbles of `v>>16`, lanes 4..7 = nibbles of `v &
// 0xFFFF`. Loop: idx `(idx + 1) & 0xffff`; a field is written only
// while `budget >= used + width` (break otherwise); returns bytes used.
// The **per-rec-id field maps** (which template carries which fields)
// ride the kit codegen templates and stay the PLAN §9 codegen item.

/// Descriptor geometry: stride, width byte, delta-flag byte.
pub const TPL_FIELD_STRIDE: usize = 0x10;
pub const TPL_FIELD_WBYTE: usize = 0x0E;
pub const TPL_FIELD_FLAGBYTE: usize = 0x0F;

/// Field width from a descriptor's byte `0xE` (high nibble).
#[inline]
pub const fn tpl_field_width(desc_byte14: u8) -> u32 {
    (desc_byte14 >> 4) as u32
}

/// Delta-table law: flag byte bit1 set ⇒ vendor byte index
/// `flag & 0x7C` into `g_adSmpDeltaTab 0x010420B8`.
#[inline]
pub const fn tpl_delta_byte_index(flag: u8) -> Option<usize> {
    if flag & 2 == 0 {
        None
    } else {
        Some((flag & 0x7C) as usize)
    }
}

/// Nibble-pack one field value (`value + delta` pre-shift): fills the
/// first `width` lanes of `out` with the vendor frame; widths other
/// than 1/2/4/8 write nothing (no vendor lane).
#[inline]
pub fn tpl_field_pack(value: u32, delta: i32, width: usize, out: &mut [u8; 8]) {
    let v = (value as i32).wrapping_add(delta) as u32;
    let n = |sh: u32| ((v >> sh) & 0xF) as u8;
    match width {
        1 => out[0] = (v & 0x7F) as u8,
        2 => {
            out[0] = n(4);
            out[1] = n(0);
        }
        4 => {
            out[0] = n(12);
            out[1] = n(8);
            out[2] = n(4);
            out[3] = n(0);
        }
        8 => {
            out[0] = n(28);
            out[1] = n(24);
            out[2] = n(20);
            out[3] = n(16);
            out[4] = n(12);
            out[5] = n(8);
            out[6] = n(4);
            out[7] = n(0);
        }
        _ => {}
    }
}

/// Budget gate (`RecRecordFieldsPack` loop head): the field is written
/// only when `budget >= used + width`.
#[inline]
pub const fn tpl_field_fits(budget: u32, used: u32, width: u32) -> bool {
    budget >= used + width
}

/// Field-value evaluation law (`TplFieldReadEval 0x0101542C`,
/// plate #669): descriptor word 0 = **default value** (fallback),
/// word 1 = signedness (signed when `< 0`), word 2 = **min**, word 3 =
/// **max**, byte `0xC` (u16) = read offset, byte `0xE` **low** nibble =
/// accessor width (1/2/4 bytes, other ⇒ 0). Read `mem[base + off]`
/// with that width (signed per word 1); return the read value only
/// when `min <= v <= max` (signed), else the default. The entry/rec-
/// desc gate legs (`pEntries[idx*0x10]` fn pointer, `pRecDescs` 6-byte
/// range cells at `+0`/`+2`) select the read leg in the vendor; Rust
/// callers evaluate the read leg directly.
#[inline]
pub const fn tpl_field_eval(raw: u32, width: u32, desc_word0: u32, signed: bool, min: i32, max: i32) -> u32 {
    let v = if signed {
        // Sign-extend the raw `width`-byte read (vendor accessor legs).
        let sh = 32 - 8 * width;
        ((raw << sh) as i32) >> sh
    } else {
        raw as i32
    };
    if min <= v && v <= max {
        raw
    } else {
        desc_word0
    }
}

/// Accessor width from descriptor byte `0xE` **low** nibble
/// (`TplFieldReadEval`: 1/2/4 bytes, signedness by descriptor word 1;
/// anything else reads 0).
#[inline]
pub const fn tpl_accessor_width(desc_byte14: u8) -> u32 {
    match desc_byte14 & 0xF {
        w @ (1 | 2 | 4) => w as u32,
        _ => 0,
    }
}

// ---- Tpl write side (cross_core §10, ledger #752) -------------------------
//
// `TplFieldWriteEval 0x01015366`: flushes a template's field
// **defaults** — walks the rec-desc range (`pRecDescs[tpl.recIdx*6]`,
// u16 range `+0`..`+1`, limit `+2`), each field writes
// `*(w[base + desc[0xC]]) := desc.word0` with the accessor width
// (base = entry fn `()(a, b)`), returns the end index.
// `TplFieldApplySet 0x010154A4`: the set leg — gate
// `rec_start <= idx <= rec_end && desc byte0xF bit0 == 0`; clamp
// `v = min(max(v, desc.word1), desc.word3)` (signed); call the entry
// setter `entry[+4](a, b, idx, &v, c, &changed)`; **write back**
// `*(base + desc[0xC]) := v` (accessor width) only when the
// `changed` byte comes back **0** (vendor quirk: 0 = proceed).

/// Range gate (`TplFieldApplySet` head): inside the rec-desc span AND
/// descriptor byte `0xF` **bit0 clear** = writable.
#[inline]
pub const fn tpl_field_writable(idx: u32, rec_start: u16, rec_end: u16, flag15: u8) -> bool {
    (rec_start as u32) <= idx && idx <= (rec_end as u32) && (flag15 & 1) == 0
}

/// Set-leg clamp (`TplFieldApplySet`): `min(max(v, word1), word3)`.
#[inline]
pub const fn tpl_set_clamp(v: i32, min: i32, max: i32) -> i32 {
    let hi = if v > max { max } else { v };
    if hi < min {
        min
    } else {
        hi
    }
}

// ---- Tpl band tail (cross_core §10, ledger #759) --------------------------
//
// `TplRecRangeGate 0x010155B8`: the rec-desc range test for
// `idx = fieldIdx` against the entry's rec-desc cell
// (`pRecDescs[pEntries[tplIdx*0x10] u16 @+0xC * 6]`, u16 bounds
// `+0` and `+2`) with the **boundary-exclusion law**: the gate passes
// when `lo <= idx` **and** `idx != lo`, else when `hi <= idx` **and**
// `idx != hi` (the pair test at `+0` is skipped when `lo == idx`,
// then `+2` decides). `TplRecFieldsFlush 0x01015692` = defaults flush
// over rec range `[rec[+0] .. rec[+4]]` (note: **`+4`** limit here,
// `+2` in `TplFieldWriteEval`) — same accessor-write legs.
// `TplMapFieldFillEval 0x010155DA` = fill from **static map tables**:
// mode 7 pair = `(u16 @ idx*4 + 0x01041EF8, g_awSmpMapTabA_wE0[idx*2])`,
// mode 8 = `(g_awSmpMapTabB, g_awSmpMapTabB_wE0)`, mode 9 =
// `(g_awSmpMapTabC, g_awSmpMapTabC_wE0)`; negative runtime index ⇒
// rec-desc leg (`rec[+0]..rec[+4]`); then the defaults-fill walk.
// `TplFieldWireSpanScan 0x01016042`: consecutive-field budget scan —
// widths = descriptor byte `0xE` **high** nibbles (the packer widths
// #751), accumulate until `budget - total < width` (then
// `*truncOut = width` and stop); consumed ≥ 1 ⇒ bracket post
// `pfnPost(desc.wVal, {wPadA, bSel, bPad[0]}, startIdx, lastIdx, 1)`.
// `TplKindPostDispatch 0x01015550` = `pfnPost(tplIdx, a, b, c, d, 0)`
// then `entry[+8](a, b, c, d, e)`; `TplKindPostNotify2 0x01015594` =
// `pfnPost(a, b, c, d, e, 2)`.

// ---- Scan-record accessor chain (cross_core §10, ledger #765) ------------
//
// `MsgScanArm 0x60019F5E` → `RecDescOpen 0x01018A28` fills a 12-byte
// scan record: `+0` TplCtx ptr, `+4` u16 template index (**= rec id**,
// the #764 ParamTbl census passes it as the service's decimal id),
// `+6` u16 aux (page-object word 0), `+8` byte = **uninitialized
// stack byte** (vendor quirk, §5.9 probe #17), then invokes TplCtx
// vtab word 5 (`VtabSlot14Invoke 0x01015346`). `MsgPickup
// 0x60019F68` → `RecDescGet 0x01018A4E` = `TplFieldReadEval(ctx,
// tplIdx, aux, byte@8, fieldIdx)`; `MsgScanRelease 0x60019F72` →
// `RecDescClose 0x01018A40` invokes vtab word 6 (`VtabSlot18Invoke
// 0x0101534A`). Eval gate: rec-desc cell `pRecDescs + (u16)entry[+3]
// * 6` (stride **6**), membership = `tpl_rec_desc_gate(field, +0, +2)`
// (inclusive bounds — distinct from the #759 exclusion gate law).

/// Scan record (`RecDescOpen` field writes, §10 ledger #765).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TplScanRec {
    /// TplCtx context pointer (kit global `0x6039_4A08`).
    pub ctx: u32,
    /// Template index = rec id (entry stride `0x10`).
    pub tpl_idx: u16,
    /// Aux word = page-object word 0 (u16 read).
    pub aux: u16,
    /// Byte `+8`: vendor leaves it **uninitialized** (stack garbage);
    /// Rust pins 0 (§5.9 probe #17).
    pub flag_byte: u8,
}

impl TplScanRec {
    /// `RecDescOpen` field writes (vendor `flag_byte` = uninit, §5.9 #17).
    #[inline]
    pub const fn arm(ctx: u32, tpl_idx: u16, aux: u16) -> Self {
        TplScanRec { ctx, tpl_idx, aux, flag_byte: 0 }
    }

    /// vtab words invoked by the open/close legs (`VtabSlot14/18`).
    pub const VTAB_OPEN_WORD: usize = 5;
    pub const VTAB_CLOSE_WORD: usize = 6;

    /// `RecDescGet`'s argument tuple for `TplFieldReadEval`.
    #[inline]
    pub const fn eval_args(&self) -> (u32, u32, u32, u32) {
        (self.ctx, self.tpl_idx as u32, self.aux as u32, self.flag_byte as u32)
    }
}

/// Rec-desc membership gate (`TplFieldReadEval` head): the vendor
/// boolean structure over the stride-6 cell bounds `lo = cell[+0]`,
/// `hi = cell[+2]` reduces to the **inclusive** range `lo <= field <= hi`
/// (trace: `field < lo` skips; `field == lo` proceeds when `hi > lo`;
/// `field > hi` skips). Distinct from `tpl_rec_range_gate` (#759).
#[inline]
pub const fn tpl_rec_desc_gate(field: u32, lo: u16, hi: u16) -> bool {
    let (mut f1, mut f2) = (field <= lo as u32, lo as u32 == field);
    if !f1 || f2 {
        f1 = hi as u32 <= field;
        f2 = field == hi as u32;
    }
    !f1 || f2
}

/// `RecDescGet` composition: range gate (`tpl_rec_desc_gate`, true =
/// proceed) then the eval leg (`tpl_field_eval`); gate-skip returns
/// the descriptor default.
#[inline]
pub const fn tpl_rec_desc_get(
    field: u32,
    gate_lo: u16,
    gate_hi: u16,
    raw: u32,
    accessor_w: u32,
    default_w0: u32,
    signed: bool,
    min: i32,
    max: i32,
) -> u32 {
    if tpl_rec_desc_gate(field, gate_lo, gate_hi) {
        tpl_field_eval(raw, accessor_w, default_w0, signed, min, max)
    } else {
        default_w0
    }
}

// ---- Map-copy block services (cross_core §10, ledger #767) ---------------
//
// `TplMapFieldCopy030Svc 0x6005682C` / `TplMapFieldCopy054Svc
// 0x6005688C` / `TplMapFieldCopy02CSvc 0x600568F0` (kernel RAM):
// per-slot block copy on a map record — `src = pdwFldOff + slot *
// STRIDE`; **fill gate**: slot flag byte `pbSlotFlag[slot] == 0` ⇒
// `TplMapFieldFillEval(kit TplCtx 0x6039_4A08, src, STRIDE, MODE)`
// with the stride→mode binding **0x30→8, 0x54→7, 0x2C→9** (closes
// the #759 mode census); then ALWAYS
// `MemcpyUnaligned(pRecDataBlk + dstOff, pRecDataBlk + src,
// dwBlkByteSize)`. `TplWinSlotSweep16Svc 0x600265FC`: sweep 16 slots
// — work-region leg `WinRegSweepASvc(g_abWorkKitTblBase + slot *
// 0x198)`, `PlaySlotPatternSendFull(slot, …)`, then a Win-A session
// on the stack header `{0x28, 0x52, 0x29, 0x60}` (word
// `0x6029_5228`): `TplWinOpenA(hdr, slot)`, sends tag `0x1C3`/`0x1C8`
// lane 0, tag `0x1C6` lane 1, `TplWinCloseA(hdr, 1)`.

/// Stride → `TplMapFieldFillEval` mode binding (ledger #767).
#[inline]
pub const fn tpl_map_copy_mode(stride: u32) -> Option<u32> {
    match stride {
        0x30 => Some(8),
        0x54 => Some(7),
        0x2C => Some(9),
        _ => None,
    }
}

/// Map-copy fill gate: fill runs iff the slot flag byte is **0**.
#[inline]
pub const fn tpl_map_copy_fill(flag: u8) -> bool {
    flag == 0
}

/// Map-copy slot source offset: `pdwFldOff + slot * stride`.
#[inline]
pub const fn tpl_map_copy_src(base: u32, slot: u32, stride: u32) -> u32 {
    base.wrapping_add(slot.wrapping_mul(stride))
}

/// Win-A sweep header word (`TplWinSlotSweep16Svc` stack bytes
/// `{0x28, 0x52, 0x29, 0x60}`, LE word).
pub const TPL_WIN_SWEEP_HDR_WORD: u32 = 0x6029_5228;

/// Win-A sweep shape: 16 slots, work-region stride `0x198`.
pub const TPL_WIN_SWEEP_SLOTS: u32 = 16;
pub const TPL_WIN_SWEEP_WORK_STRIDE: u32 = 0x198;

// ---- Record factory band (cross_core §10, ledger #769) -------------------
//
// The kit/ParamTbl **tplIdx space is shared with the rec-id space**
// (#764/#765: `MsgScanArm` rec_id = `TplFieldReadEval` nTplIdx): the
// factory flushes seed every class via
// `TplRecFieldsFlush(ctx, tplIdx, recIdx, slot)` — 105 call sites in
// 22 factory functions. Kit ctx = `(TplCtx *)(&g_dwAdrsRecDescKit + 3)`
// (byte-address + 3); ParamTbl ctx = `0x6039_4A08`. Class map:
// `0x0`/`0x1` key-map A/B, `0x2` gate, `0x3`/`0x4` rec tables 3/4,
// `0x5` pattern slot, `0x6`/`0x7` track-slot grid, `0xC`/`0xD`,
// `0xEE`/`0xEF` kit-slot spread, `0x113`/`0x114` track counters
// (= ParamTbl275/276 rec ids), `0x115`/`0x116` project kit (0x115
// per `wKit`, 0x116 per `wKit` × 0x80 slots), unit params
// `0xFE..0x106`, track params `0x10A..0x112`.
// `RecTable34BlockClear 0x600192EE`: flush tpl 3/4, clear fields
// `0x2D1 + col + row*8` (`row` = recIdx, rows/cols 0..7 ⇒
// `0x2D1..=0x310`) + field `0x23F` (recIdx 10), all value 0.
// `PatSlotCellInit 0x6001937A`: flush tpl 5 slot, then pat-ctl cell
// (`g_abPatCtlCellBase`, stride `0x100`) bytes `+1..+8` = `1..=8`
// sequential, and cfg cell (`g_bSlot0Cfg234`, stride `0x100`) byte
// `+0` = `slot + 0xC`.

/// Pat-ctl cell seed (`PatSlotCellInit`): bytes `+1..=+8` of the
/// `0x100`-stride cell take values `1..=8`; every other byte is
/// untouched (`None`).
#[inline]
pub const fn pat_ctl_seed_byte(off: u32) -> Option<u8> {
    if off >= 1 && off <= 8 {
        Some(off as u8)
    } else {
        None
    }
}

/// Pat-cfg cell seed (`PatSlotCellInit`): byte `+0` of the
/// `0x100`-stride cfg cell = `(slot + 0xC) as u8`.
#[inline]
pub const fn pat_cfg_seed_byte(slot: u32) -> u8 {
    (slot as u8).wrapping_add(0xC)
}

/// Rec-table-3/4 clear field law (`RecTable34BlockClear`):
/// `0x2D1 + col + row * 8` (`recIdx = row`, rows/cols 0..7).
#[inline]
pub const fn rec34_field(row: u32, col: u32) -> u32 {
    0x2D1 + col + row * 8
}

// ---- Grid factories (cross_core §10, ledger #771) ------------------------
//
// `RecCellGridFlushMark 0x600194BC` (row gate `< 0x11`) flushes the
// per-cell grid: tplIdx = `code[cell * 0x1C + lane]` (u16 code table,
// lane 0 base `0x010422D4` per decompiler; the #771
// 'runtime-materialized' verdict was a base-law artifact — the table
// is STATIC image content, see the #778 block below (cross_core §1
// load-table law; §5.9 #16 narrowed to the live TplCtx walk).
// for 7 lanes A..G; lanes E/F/G loop slots 0..0x80.
// `RecRowGridFlushMark` (row gate `<= 0x10`) flushes the per-row
// grid: tplIdx = `code[set * 0x12 + lane]`, lanes A..G, slot loops
// 6 / 0x58 / …. Dirty-mark leg: `ItcmCellDirtyFlagMark(cell, row,
// row)`. Grid ctl bytes seed at cell stride `0x5C40` (A0..A2 =
// `0x50/0x51/0x52 …`).

/// Cell-grid code-table index: `cell * 0x1C + lane` (7 lanes, u16
/// tplIdx cells; gate `row < 0x11`).
#[inline]
pub const fn cell_grid_idx(cell: u32, lane: u32) -> u32 {
    cell * 0x1C + lane
}

/// Row-grid code-table index: `set * 0x12 + lane` (7 lanes, u16
/// tplIdx cells; gate `row <= 0x10`).
#[inline]
pub const fn row_grid_idx(set: u32, lane: u32) -> u32 {
    set * 0x12 + lane
}

// ---- Gate factory geometry (cross_core §10, ledger #772) -----------------
//
// `RecGateFactoryInitFull 0x6001A34C` (first factory): gate tplIdx 2
// flush → `ThunkSampleStateEnsure` + `ThunkSampleDmaFill(&rec,
// 0x6180_0000)` (wave-RAM); **if sample count < 1** seed key-map
// classes: tplIdx 0 flush, `g_bRecKeyMapA0..A3 = 1, 0x60, 2, 4`,
// SysEx-ring key byte `= 0`, `g_bNoteRecKeyByte1..3 = 1, 2, 3`,
// `g_bRecKeyMapB0..B3 = 4, 5, 6, 7`, tplIdx 1 flush; then
// `RecDefaultsFactoryInit`; **64** × `ItcmUnitParamBandInit`
// (unit band 0xFE..0x106), **64** × `ItcmTrackParamBandInit`
// (track band 0x10A..0x112), track counters 0x113/0x114 flushed over
// ids `0..499` (500 tracks), project kit 0x115/0x116 follow.

/// Console geometry (`RecGateFactoryInitFull` loop bounds).
pub const GATE_UNIT_COUNT: u32 = 0x40;
pub const GATE_TRACK_COUNT: u32 = 0x40;
pub const GATE_TRACK_ID_MAX: u32 = 500;

/// Key-map A/B class seed bytes (`RecGateFactoryInitFull`, empty-
/// sample leg): lane index 0..7 → `A0..A3, B0..B3`.
#[inline]
pub const fn keymap_seed_byte(lane: u32) -> u8 {
    match lane {
        0 => 1,
        1 => 0x60,
        2 => 2,
        3 => 4,
        4 => 4,
        5 => 5,
        6 => 6,
        _ => 7,
    }
}

// ---- Fmt-marker note send (cross_core §10, ledger #774) ------------------
//
// `FmtMarkerNoteSendCore`: scans rec **`0x3C9`** (msg-queue id) for
// the mode code — code `1` ⇒ S-band (`g_bFmtMarkerNoteSA`, stride
// **`0xD00`**), code `0`/`2` ⇒ main band (`g_bFmtMarkerNoteS`, stride
// **`0x660`**), other ⇒ stop. The band's marker byte selects the
// send tag: `0x52→0x4B6, 0x53→0x4BA, 0x57→0x4B4, 0x5B→0x4B9`
// (other ⇒ stop); Win-A session on header word `0x6029_4B24`
// (rec id = header low byte `0x24` = 36): `WinInitJ` +
// `WinSendNote(0, tag)` + `WinCloseJ(1)`.

/// Fmt-marker band stride by mode code (`1` → S-band `0xD00`,
/// `0`/`2` → main `0x660`, other → no band).
#[inline]
pub const fn fmt_marker_stride(code: u32) -> Option<u32> {
    match code {
        1 => Some(0xD00),
        0 | 2 => Some(0x660),
        _ => None,
    }
}

/// Fmt-marker byte → send tag (`0x52/0x53/0x57/0x5B`, other ⇒ stop).
#[inline]
pub const fn fmt_marker_tag(marker: u8) -> Option<u32> {
    match marker {
        0x52 => Some(0x4B6),
        0x53 => Some(0x4BA),
        0x57 => Some(0x4B4),
        0x5B => Some(0x4B9),
        _ => None,
    }
}

/// Fmt-marker Win-A header word.
pub const FMT_MARKER_WIN_HDR: u32 = 0x6029_4B24;

// ---- Cell-grid code table content (cross_core SS10, ledger #778) ---------
//
// The grid factory code tables (#771) are STATIC image content, read at
// the ITCM load-table row (`0x31279C\u21920x01000000`, cross_core SS1 law /
// PLAN law 8): base literal `0x010422D4` = file `0x354A70`. Layout:
// `0x11` cells x `0x1C` u32 words. Cells 0..11 carry one note code per
// word (0x0E..0xEF range, zero slots in cells 9..11); cells 12..16 are
// pair-packed (`0x0554_0544` = codes `0x544`,`0x554`). The #771
// "runtime-materialized" verdict and the #763 "mirror twin" label
// (pseudo-VA `0x01349140..` = `f:0x1349140..`) were base-law
// artifacts (overlay-only VA; real mirrored descriptor band =
// RAM `0x6013_49140`, byte-identical over 16 KiB, #779 audit).
// Flush law (#771): `tplIdx` leg = `code[cell*0x1C + lane]` raw word,
// lanes A..G = 0..6, gate `cell < 0x11`.

/// Full 17 x `0x1C` cell-grid code words (image content, file
/// `0x354A70`, ITCM row).
pub const CELL_GRID_CODES: [[u32; 0x1C]; 0x11] = [
        [0x0000000E, 0x0000000F, 0x00000010, 0x00000014, 0x00000011, 0x00000012, 0x00000013, 0x00000015, 0x00000016, 0x00000017, 0x0000001B, 0x00000018, 0x00000019, 0x0000001A, 0x0000001C, 0x0000001D, 0x0000001E, 0x00000022, 0x0000001F, 0x00000020, 0x00000021, 0x00000023, 0x00000024, 0x00000025, 0x00000029, 0x00000026, 0x00000027, 0x00000028],
        [0x0000002A, 0x0000002B, 0x0000002C, 0x00000030, 0x0000002D, 0x0000002E, 0x0000002F, 0x00000031, 0x00000032, 0x00000033, 0x00000037, 0x00000034, 0x00000035, 0x00000036, 0x00000038, 0x00000039, 0x0000003A, 0x0000003E, 0x0000003B, 0x0000003C, 0x0000003D, 0x0000003F, 0x00000040, 0x00000041, 0x00000045, 0x00000042, 0x00000043, 0x00000044],
        [0x00000046, 0x00000047, 0x00000048, 0x0000004F, 0x00000050, 0x00000049, 0x0000004A, 0x0000004B, 0x0000004C, 0x0000004D, 0x0000004E, 0x00000051, 0x00000052, 0x00000053, 0x00000054, 0x0000005B, 0x0000005C, 0x00000055, 0x00000056, 0x00000057, 0x00000058, 0x00000059, 0x0000005A, 0x0000005D, 0x0000005E, 0x0000005F, 0x00000060, 0x00000067],
        [0x00000068, 0x00000061, 0x00000062, 0x00000063, 0x00000064, 0x00000065, 0x00000066, 0x00000069, 0x0000006A, 0x0000006B, 0x0000006C, 0x00000073, 0x00000074, 0x0000006D, 0x0000006E, 0x0000006F, 0x00000070, 0x00000071, 0x00000072, 0x00000075, 0x00000076, 0x00000077, 0x00000078, 0x0000007F, 0x00000080, 0x00000079, 0x0000007A, 0x0000007B],
        [0x0000007C, 0x0000007D, 0x0000007E, 0x00000081, 0x00000082, 0x00000083, 0x00000084, 0x0000008B, 0x0000008C, 0x00000085, 0x00000086, 0x00000087, 0x00000088, 0x00000089, 0x0000008A, 0x0000008D, 0x0000008E, 0x0000008F, 0x00000090, 0x00000097, 0x00000098, 0x00000091, 0x00000092, 0x00000093, 0x00000094, 0x00000095, 0x00000096, 0x00000099],
        [0x0000009A, 0x0000009B, 0x0000009C, 0x000000A3, 0x000000A4, 0x0000009D, 0x0000009E, 0x0000009F, 0x000000A0, 0x000000A1, 0x000000A2, 0x000000A5, 0x000000A6, 0x000000A7, 0x000000A8, 0x000000A9, 0x000000AA, 0x000000CE, 0x000000CF, 0x000000D0, 0x000000D1, 0x000000AB, 0x000000AC, 0x000000AD, 0x000000AE, 0x000000AF, 0x000000D2, 0x000000D3],
        [0x000000D4, 0x000000D5, 0x000000B0, 0x000000B1, 0x000000B2, 0x000000B3, 0x000000B4, 0x000000D6, 0x000000D7, 0x000000D8, 0x000000D9, 0x000000B5, 0x000000B6, 0x000000B7, 0x000000B8, 0x000000B9, 0x000000DA, 0x000000DB, 0x000000DC, 0x000000DD, 0x000000BA, 0x000000BB, 0x000000BC, 0x000000BD, 0x000000BE, 0x000000DE, 0x000000DF, 0x000000E0],
        [0x000000E1, 0x000000BF, 0x000000C0, 0x000000C1, 0x000000C2, 0x000000C3, 0x000000E2, 0x000000E3, 0x000000E4, 0x000000E5, 0x000000C4, 0x000000C5, 0x000000C6, 0x000000C7, 0x000000C8, 0x000000E6, 0x000000E7, 0x000000E8, 0x000000E9, 0x000000C9, 0x000000CA, 0x000000CB, 0x000000CC, 0x000000CD, 0x000000EA, 0x000000EB, 0x000000EC, 0x000000ED],
        [0x000000A9, 0x000000AA, 0x000000AE, 0x000000AF, 0x000000B3, 0x000000B4, 0x000000B8, 0x000000B9, 0x000000BD, 0x000000BE, 0x000000C2, 0x000000C3, 0x000000C7, 0x000000C8, 0x000000CC, 0x000000CD, 0x000000A9, 0x000000AA, 0x000000CE, 0x000000CF, 0x000000D0, 0x000000D1, 0x00000000, 0x00000000, 0x00000000, 0x000000AE, 0x000000AF, 0x000000D2],
        [0x000000D3, 0x000000D4, 0x000000D5, 0x00000000, 0x00000000, 0x00000000, 0x000000B3, 0x000000B4, 0x000000D6, 0x000000D7, 0x000000D8, 0x000000D9, 0x00000000, 0x00000000, 0x00000000, 0x000000B8, 0x000000B9, 0x000000DA, 0x000000DB, 0x000000DC, 0x000000DD, 0x00000000, 0x00000000, 0x00000000, 0x000000BD, 0x000000BE, 0x000000DE, 0x000000DF],
        [0x000000E0, 0x000000E1, 0x00000000, 0x00000000, 0x00000000, 0x000000C2, 0x000000C3, 0x000000E2, 0x000000E3, 0x000000E4, 0x000000E5, 0x00000000, 0x00000000, 0x00000000, 0x000000C7, 0x000000C8, 0x000000E6, 0x000000E7, 0x000000E8, 0x000000E9, 0x00000000, 0x00000000, 0x00000000, 0x000000CC, 0x000000CD, 0x000000EA, 0x000000EB, 0x000000EC],
        [0x000000ED, 0x00000000, 0x00000000, 0x00000000, 0x000000EE, 0x000000EF, 0x000000F0, 0x000000F1, 0x000000F2, 0x000000F3, 0x000000F4, 0x000000F5, 0x000000F6, 0x000000F7, 0x000000F8, 0x000000F9, 0x000000FA, 0x000000FB, 0x000000FC, 0x000000FD, 0x04D704D3, 0x04E604D8, 0x04F404E7, 0x050204F5, 0x050C0503, 0x051D050D, 0x053A051E, 0x0543053B],
        [0x05540544, 0x05670555, 0x05700568, 0x05810571, 0x058A0582, 0x0593058B, 0x05A70594, 0x05B705A8, 0x05C305B8, 0x05CE05C4, 0x05DA05CF, 0x05E605DB, 0x060305E7, 0x06120604, 0x062A0613, 0x063A062B, 0x064B063B, 0x065F064C, 0x066D0660, 0x067D066E, 0x068B067E, 0x0697068C, 0x06A30698, 0x06AA06A4, 0x06BF06AB, 0x06CA06C0, 0x06D506CB, 0x06E006D6],
        [0x06EB06E1, 0x06FE06EC, 0x071406FF, 0x072A0715, 0x0744072B, 0x07620745, 0x07810763, 0x078F0782, 0x07A10790, 0x07AD07A2, 0x07B707AE, 0x07C507B8, 0x07DD07C6, 0x07EA07DE, 0x07F807EB, 0x080507F9, 0x08120806, 0x08200813, 0x082D0821, 0x0841082E, 0x08570842, 0x086B0858, 0x0880086C, 0x08950881, 0x08A90896, 0x08BB08AA, 0x08CE08BC, 0x08E208CF],
        [0x08F608E3, 0x090A08F7, 0x0917090B, 0x09250918, 0x09320926, 0x09430933, 0x09550944, 0x09670956, 0x096F0968, 0x097E0970, 0x0986097F, 0x09970987, 0x09A00998, 0x09C309A1, 0x09D609C4, 0x09DD09D7, 0x09F809DE, 0x0A0909F9, 0x0A110A0A, 0x0A1D0A12, 0x0A330A1E, 0x0A4D0A34, 0x0A540A4E, 0x0A5C0A55, 0x0A660A5D, 0x0A6C0A67, 0x0A7B0A6D, 0x0A8C0A7C],
        [0x0A970A8D, 0x0AB30A98, 0x0AD70AD7, 0x0AD90AD8, 0x0ADC0ADA, 0x0ADF0ADD, 0x0AE20AE0, 0x0AF30AE3, 0x0AFB0AF4, 0x0B030AFC, 0x0B260B26, 0x0B340B27, 0x0B4C0B4C, 0x0B550B4D, 0x0B5D0B56, 0x0B670B5E, 0x0B6B0B68, 0x0B7C0B6C, 0x0B870B7D, 0x0B890B88, 0x0BA20BA2, 0x0BA50BA3, 0x0BA60BA6, 0x0BA70BA7, 0x0BAC0BA8, 0x0BB20BAD, 0x0BBE0BB3, 0x0BC70BBF],
        [0x0BD20BC8, 0x0BD40BD3, 0x09C409C0, 0x09D309C5, 0x09E109D4, 0x09EF09E2, 0x09F909F0, 0x0A0A09FA, 0x0A270A0B, 0x0A300A28, 0x0A410A31, 0x0A540A42, 0x0A5D0A55, 0x0A6E0A5E, 0x0A770A6F, 0x0A800A78, 0x0A940A81, 0x0AA40A95, 0x0AB00AA5, 0x0ABB0AB1, 0x0AC70ABC, 0x0AD30AC8, 0x0AF00AD4, 0x0AFF0AF1, 0x0B170B00, 0x0B270B18, 0x0B380B28, 0x0B4C0B39],
];

/// Raw grid code word at (cell, lane); `None` past the table
/// (gate `cell < 0x11` from the #771 flush law, lane < `0x1C`).
#[inline]
pub const fn cell_grid_code(cell: u32, lane: u32) -> Option<u32> {
    if cell < 0x11 && lane < 0x1C {
        Some(CELL_GRID_CODES[cell as usize][lane as usize])
    } else {
        None
    }
}

/// Range gate (`TplRecRangeGate`): boundary-exclusion pair law over
/// the rec-desc bounds (`lo = cell[+0]`, `hi = cell[+2]`).
#[inline]
pub const fn tpl_rec_range_gate(idx: u32, lo: u16, hi: u16) -> bool {
    let (mut f1, mut f2) = (lo as u32 <= idx, lo as u32 == idx);
    if !f1 || f2 {
        f1 = hi as u32 <= idx;
        f2 = idx == hi as u32;
    }
    !f1 || f2
}

/// Wire-span budget scan (`TplFieldWireSpanScan` core loop, pure over
/// pre-extracted widths): returns `(bytes_total, consumed,
/// trunc_width)` — scan fields from 0, stop at the first width with
/// `budget - total < width` (that width is the truncation report),
/// consuming fields while `total < budget`. `consumed >= 1` is the
/// bracket-post gate; the vendor then posts
/// `pfnPost(wVal, sel-bytes, start, start + consumed - 1, 1)`.
#[inline]
pub const fn tpl_wire_span(widths: &[u32], budget: u32) -> (u32, u32, u32) {
    let mut total = 0u32;
    let mut consumed = 0u32;
    let mut trunc = 0u32;
    if budget == 0 {
        return (0, 0, 0);
    }
    let mut i = 0;
    while i < widths.len() {
        let w = widths[i];
        if budget - total < w {
            trunc = w;
            break;
        }
        total += w;
        consumed += 1;
        i += 1;
        if total >= budget {
            break;
        }
    }
    (total, consumed, trunc)
}

// ---- Win-session relay records (cross_core §10, ledger #753) --------------
//
// `TplWinOpenA 0x0101FD0C` session record (`0x14` bytes): `+0x04`
// template lane (`WinBufTplALane`), `+0x08` start cursor (init
// `0x7FFF`), `+0x0A` end cursor (init 0), `+0x0C` byte, `+0x0D` chan
// byte, `+0x10` flags. `TplWinSend 0x0101FF7E` maps msg tags to flag
// bits (`0x1C3`→bit0, `0x1C4`→bit1, `0x1C5`→bit2, `0x1E4`→bit3), then
// `TplWinFlagMap` per-tag bit sets. `TplWinCloseA 0x0101FD7A`: close
// word `= (chan & 0x3F) | ((hdr >> 0x10 & 0x1FC) << 0x10)`; flags
// bit0 ⇒ `| 0x8000`, bit2 ⇒ `| 0x2000`; when the cursors are EQUAL the
// quiet-close leg posts msg-slot kind-5 word `start<<0x10 | 0x9F91`
// through `KitWordRelayDispatch` app-relay cell `0x2000_0450`.

/// Session-record field offsets.
pub const WINSES_LANE: usize = 0x04;
pub const WINSES_START: usize = 0x08;
pub const WINSES_END: usize = 0x0A;
pub const WINSES_CHAN: usize = 0x0D;
pub const WINSES_FLAGS: usize = 0x10;

/// Send-tag → flag bit (`TplWinSend` fast lane `tag - 0x1C3`:
/// `0x1C3`→bit0, `0x1C4`→bit1, `0x1C5`→bit2, `0x1E4`→bit3; other
/// tags set nothing here — `TplWinFlagMap` maps the rest, e.g.
/// `0x1C8`→bits {1, 0x12, 0x13}, `0x1C9`→bit2, `0x1D2`→bit4,
/// `0x1E3`→bit 0x12, `0x1E4`→bit 0x13).
#[inline]
pub const fn winses_send_bit(tag: u32) -> Option<u32> {
    match tag {
        0x1C3 => Some(0),
        0x1C4 => Some(1),
        0x1C5 => Some(2),
        0x1E4 => Some(3),
        _ => None,
    }
}

/// Close-word composition (`TplWinCloseA` head): base
/// `(chan & 0x3F) | (hdrbits << 0x10)`; flags bit0 ⇒ `| 0x8000`,
/// bit2 ⇒ `| 0x2000`.
#[inline]
pub const fn winses_close_word(chan: u8, hdrbits: u32, flags: u8) -> u32 {
    let w = ((chan as u32) & 0x3F) | ((hdrbits & 0x1FC) << 0x10);
    w | (if flags & 1 != 0 { 0x8000 } else { 0 })
        | (if flags & 4 != 0 { 0x2000 } else { 0 })
}

/// Quiet-close slot word (`TplWinCloseA` cursors-equal leg):
/// `start << 0x10 | 0x9F91` (kind-5 msg-slot post).
#[inline]
pub const fn winses_quiet_close_word(start: u16) -> u32 {
    ((start as u32) << 0x10) | 0x9F91
}

// ---- Win-session B-variants (cross_core §10, ledger #760) ----------------
//
// `TplWinOpenB 0x0101EEDA` = `TplWinOpenA` shape with
// `WinBufTplBLane(chan)` and **no** `+0x10` flags init.
// `TplWinCloseB 0x0101EF46`: cursors-equal quiet leg = the same
// `start<<0x10 | 0x9F91` kind-5 post; the close word is the
// **marker-embedded** form `(hdrbits<<5 | chan) << 0x10 | 0xBC91`
// (vs A's flag-bit form #753), and the `nB != 0` leg posts
// `0xBC`-tagged bytes over `[start .. end]` when `start <= end`.
// `WinSendNote 0x0101E7xx` (lane write + cursor expand): write value
// at `lane + desc[+0xC]` sized by desc word `+0x10` (1 byte / 2 half /
// 4 word); then **cursor law**: `start = min(start, idx)`,
// `end = max(end, idx)` (u16 signed). The B copy
// `WinSendNote 0x0101F158` (ledger #768) is the **identical twin**:
// same widths (`1`/other → 8-bit via the fall-through, 2 → 16, 4 → 32),
// null-`rec[+4]` early return (value = desc row), cursor law after.
// `TplWinFlagBitSet 0x0102FD30`: `flags |= 1 << (0x1F - bit)` —
// vendor bit numbering is **MSB-first**.

/// B-session close word (`TplWinCloseB`):
/// `(((hdrbits | (chan & 0x3F)) << 0x10) | 0xBC91)` with
/// `hdrbits = (hdr >> 0x10) & 0x1FC0` — vendor leg at bits `4..12`,
/// overlapping the chan byte's bits 4/5 exactly as the vendor `or`
/// does (A-form #753 normalizes to bits `2..8`; B keeps the raw leg).
#[inline]
pub const fn winses_close_word_b(hdrbits: u32, chan: u8) -> u32 {
    ((((hdrbits & 0x1FC0) | ((chan as u32) & 0x3F)) << 0x10)) | 0xBC91
}

/// Send-note cursor law (`WinSendNote` tail): `start = min(start,
/// idx)`, `end = max(end, idx)` (u16 signed compare).
#[inline]
pub const fn winses_cursor_expand(start: i16, end: i16, idx: i16) -> (i16, i16) {
    (
        if idx < start { idx } else { start },
        if idx > end { idx } else { end },
    )
}

/// Flag bit set (`TplWinFlagBitSet`): MSB-first bit numbering,
/// `flags |= 1 << (0x1F - bit)`.
#[inline]
pub const fn winses_flag_set(flags: u32, bit: u32) -> u32 {
    flags | (1 << (0x1F - bit))
}

/// Send-note store width by descriptor-row type (`WinSendNote` A
/// `0x0101E7C2` and B copy `0x0101F158`, ledger #768): desc row word
/// `+0x10` selects the store at `recBuf + desc[+0xC]` — `2` → 16-bit,
/// `4` → 32-bit, everything else (incl. `1`) → 8-bit (B's
/// `if (type != 1)` guard only skips the 2/4 checks for type 1, which
/// falls through to the byte leg — A/B widths identical). The B copy
/// additionally early-returns the desc row when `recBuf = rec[+4]`
/// is 0, and runs the #760 cursor law unconditionally after.
#[inline]
pub const fn win_note_store_width(desc_type: u32) -> u32 {
    match desc_type {
        2 => 2,
        4 => 4,
        _ => 1,
    }
}

/// Slot-vtab drop gate (`RelaySlotDispatchVtab 0x01012D2A`, ledger
/// #761): on the kind-3 leg (4-word copy) the slot is **dropped**
/// (no vtab call) when the message word's low nibble is `1`; kinds
/// 1 = 2-word fetch → SysEx splitter leg, 2 = 4-byte fetch → vtab.
#[inline]
pub const fn relay_vtab_drop(kind: u32, msg_word: u32) -> bool {
    kind == 3 && (msg_word & 0xF) == 1
}

// ---- SysEx stream splitter (cross_core §10, ledger #762) -----------------
//
// `SysExStreamSplitter3 0x01012C40` (kind-1 slot-vtab leg): walks the
// msg-slot payload in **3-byte chunks**, each dispatched as a 4-byte
// packet: byte 0 = fragment header `stream * 0x10 + tag` with
// `stream = slot byte @ word[6]`, tags
// **4** = 3-byte continuation, **5** = 1-byte final, **6** = 2-byte
// final, **7** = 3-byte final (payload length `<= 3` takes the tail
// tags; each `> 3` chunk takes tag 4); bytes 1..3 = chunk data.

/// Fragment header byte (`SysExStreamSplitter3`):
/// `stream << 4 | tag`, tag = `4` (3-byte continuation), `5` (1-byte
/// final), `6` (2-byte final), `7` (3-byte final). `None` = the
/// chunk shape does not exist (e.g. 1-byte continuation).
#[inline]
pub const fn sysex_frag_tag(stream: u8, nbytes: u32, last: bool) -> Option<u8> {
    let tag = match (nbytes, last) {
        (3, false) => 4,
        (1, true) => 5,
        (2, true) => 6,
        (3, true) => 7,
        _ => return None,
    };
    Some((stream << 4) | tag)
}

// ---- SysEx 0x35E packet frame (cross_core §10, ledger #756) --------------
//
// `SysExPacketHeaderBuild 0x01014B74` frame (broadcast buf base
// `+0x6C`, #755): `F0 41 dev` (3 bytes), then for ids `> 0x100`
// **pad** = `(id - 1) / 256` zero data bytes, then `id & 0x7F`, then
// the marker `0x12`; then the value `nbytes` deep from
// `RecMapTabLookup(id)`: **7-bit mode** = MSB-first 7-bit lanes
// `v >> ((n-1-i)*7) & 0x7F`; **8-bit mode** (flag arg set) = MSB-first
// raw bytes. Return = total header length (3 + pad + 2 + nbytes).
// `SysExPacketChecksumTerm 0x01014CA6`: sum the frame bytes after the
// `F0 41 dev` header (zero-pad/id/marker legs skipped), append
// `(-sum) & 0x7F` then the terminator `F7`. Kernel-side twins:
// `SysexIntParamBuild 0x60327310`, `SysexChecksumScan 0x60327442`.

/// SysEx status/ID prefix for the record relay family.
pub const SYSEX_STATUS: u8 = 0xF0;
pub const SYSEX_ID_BYTE: u8 = 0x41;
pub const SYSEX_MARKER_12: u8 = 0x12;
pub const SYSEX_EOT: u8 = 0xF7;

/// Zero-pad count before the id byte (`SysExPacketHeaderBuild`: ids
/// `> 0x100` pad `(id - 1) / 256` zero bytes; small ids pad 0).
#[inline]
pub const fn sysex_id_pad(id: u32) -> u32 {
    if id > 0x100 {
        (id - 1) / 256
    } else {
        0
    }
}

/// Header length (`SysExPacketHeaderBuild` return):
/// `3 + pad + 2 + nbytes` (dev byte, id + marker, value lanes).
#[inline]
pub const fn sysex_hdr_len(id: u32, nbytes: u32) -> u32 {
    3 + sysex_id_pad(id) + 2 + nbytes
}

/// 7-bit value encoding (`SysExPacketHeaderBuild` 7-bit leg): the
/// first `n` lanes = value MSB-first 7-bit bytes, rest zero.
#[inline]
pub const fn sysex_encode_7bit(v: u32, n: u32) -> [u8; 8] {
    let mut out = [0u8; 8];
    let mut i = 0;
    while i < n && i < 8 {
        out[i as usize] = ((v >> ((n - 1 - i) * 7)) & 0x7F) as u8;
        i += 1;
    }
    out
}

/// 8-bit value encoding (8-bit leg): first `n` lanes = value
/// MSB-first raw bytes, rest zero.
#[inline]
pub const fn sysex_encode_8bit(v: u32, n: u32) -> [u8; 8] {
    let mut out = [0u8; 8];
    let mut i = 0;
    while i < n && i < 4 {
        out[i as usize] = ((v >> ((n - 1 - i) * 8)) & 0xFF) as u8;
        i += 1;
    }
    out
}

/// Checksum byte (`SysExPacketChecksumTerm`): `(-sum of bytes) & 0x7F`.
#[inline]
pub const fn sysex_checksum(bytes: &[u8]) -> u8 {
    let mut sum: u8 = 0;
    let mut i = 0;
    while i < bytes.len() {
        sum = sum.wrapping_add(bytes[i]);
        i += 1;
    }
    (0u8).wrapping_sub(sum) & 0x7F
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tag_byte_law() {
        // MsgWrapTag5Build: tag 5 -> byte[7] = 10, kind reads back 5.
        assert_eq!(tag_byte(5), 0x0A);
        assert_eq!(kind_of(0x0A), 5);
        assert_eq!(kind_of(tag_byte(3)), 3);
        assert_eq!(tag_write_len(4), 4);
        assert_eq!(tag_write_len(9), 7);
    }

    #[test]
    fn kind_stamp_map() {
        for n in [1u32, 2, 4, 5, 6, 7, 8, 0xC] {
            assert_eq!(rec_stamp(n), Some(0x10));
        }
        assert_eq!(rec_stamp(9), Some(0x20));
        assert_eq!(rec_stamp(10), Some(0x30));
        assert_eq!(rec_stamp(0), None);
        assert_eq!(rec_stamp(3), None);
        assert_eq!(rec_stamp(0xB), None);
    }

    #[test]
    fn stamp_apply_and_gate() {
        // byte0 = 0x59 (kind nibble 5, code 9) -> stamp 0x10 into nibble.
        let rec = 0x1234_0059;
        assert_eq!(rec_stamp_apply(rec), 0x1234_0019);
        // Kind nibble 9 -> 0x20.
        assert_eq!(rec_stamp_apply(0x90), 0x20);
        // Kind nibble 0 -> untouched.
        assert_eq!(rec_stamp_apply(0x05), 0x05);
        // code 9 + ctx nonzero = skip; code 1 = enqueue.
        assert!(rec_enqueue_skip(0x59, 1));
        assert!(!rec_enqueue_skip(0x59, 0));
        assert!(!rec_enqueue_skip(0x01, 1));
        // Ring space gate is strictly greater than 0x10.
        assert!(sample_ring_can_push(0x11));
        assert!(!sample_ring_can_push(0x10));
    }

    #[test]
    fn kit_notify_cell() {
        // IPCNotifySend cell (1, 8, slot=3, 0): LE word.
        assert_eq!(kit_notify_word(3), 0x0003_0801);
        // High nibble of byte0 = 0 -> stamp keeps the word (no remap).
        assert_eq!(rec_stamp_apply(kit_notify_word(3)), kit_notify_word(3));
        // Low nibble 1 != 9 -> never skipped.
        assert!(!rec_enqueue_skip(kit_notify_word(3), 0x20));
    }

    #[test]
    fn tpl_field_pack_laws() {
        // w1: lane0 = v & 0x7F (top bit dropped).
        let mut f = [0u8; 8];
        tpl_field_pack(0x1FF, 0, 1, &mut f);
        assert_eq!(f[0], 0x7F);
        // w2: nibble pair, MSB lane first.
        tpl_field_pack(0xAB, 0, 2, &mut f);
        assert_eq!((f[0], f[1]), (0xA, 0xB));
        // w4: low 16 bits, MSB nibble first.
        tpl_field_pack(0x1234, 0, 4, &mut f);
        assert_eq!(&f[..4], &[1, 2, 3, 4]);
        // w8: full 32 bits, high half lanes first.
        tpl_field_pack(0xAB_CD12_34, 0, 8, &mut f);
        assert_eq!(&f[..], &[0xA, 0xB, 0xC, 0xD, 1, 2, 3, 4]);
        // Delta leg applies BEFORE packing (0x10 + -0x60 wraps u32).
        tpl_field_pack(0x10, -0x60, 2, &mut f);
        assert_eq!((f[0], f[1]), (0xB, 0x0));
        // Descriptor geometry + delta-index law.
        assert_eq!(tpl_field_width(0x40), 4);
        assert_eq!(tpl_field_width(0x10), 1);
        assert_eq!(tpl_delta_byte_index(0x06), Some(4));
        assert_eq!(tpl_delta_byte_index(0x01), None);
        // Budget gate: strictly needs used+width <= budget.
        assert!(tpl_field_fits(4, 2, 2));
        assert!(!tpl_field_fits(3, 2, 2));
        // Accessor widths (low nibble): 1/2/4, anything else reads 0.
        assert_eq!(tpl_accessor_width(0x41), 1);
        assert_eq!(tpl_accessor_width(0x44), 4);
        assert_eq!(tpl_accessor_width(0x48), 0);
        // Eval clamp: in-range keeps the read, out-range = default.
        assert_eq!(tpl_field_eval(0x30, 1, 0xDEAD, false, 0, 0x3F), 0x30);
        assert_eq!(tpl_field_eval(0x40, 1, 0xDEAD, false, 0, 0x3F), 0xDEAD);
        // Signed accessor: 0xFFFF read w2 sign-extends to -1, passes.
        assert_eq!(tpl_field_eval(0xFFFF, 2, 0xDEAD, true, -1, 0x3F), 0xFFFF);
        assert_eq!(tpl_field_eval(0xFFFF, 2, 0xDEAD, false, 0, 0x3F), 0xDEAD);
        // Signed 1-byte: 0x80 -> -128, rejected by a 0.. range.
        assert_eq!(tpl_field_eval(0x80, 1, 0x11, true, 0, 0x7F), 0x11);
        // Write-side laws: writable gate + set clamp.
        assert!(tpl_field_writable(5, 2, 8, 0x02));
        assert!(!tpl_field_writable(5, 2, 8, 0x03)); // bit0 = locked
        assert!(!tpl_field_writable(9, 2, 8, 0x02)); // past rec_end
        assert_eq!(tpl_set_clamp(-5, 0, 0x3F), 0);
        assert_eq!(tpl_set_clamp(0x7F, 0, 0x3F), 0x3F);
        assert_eq!(tpl_set_clamp(0x21, 0, 0x3F), 0x21);
        // Win-session laws.
        assert_eq!(winses_send_bit(0x1C3), Some(0));
        assert_eq!(winses_send_bit(0x1E4), Some(3));
        assert_eq!(winses_send_bit(0x1D2), None);
        // Close word: chan nibble + hdr bits <<0x10 + flag legs.
        assert_eq!(winses_close_word(0x3F, 0x1FC, 0), 0x1FC_003F);
        assert_eq!(winses_close_word(0x05, 0x004, 0x5), 0x0004_A005); // bits 13|15
        assert_eq!(winses_close_word(5, 4, 0), 0x0004_0005);
        assert_eq!(winses_close_word(5, 4, 1) & 0x8000, 0x8000);
        assert_eq!(winses_close_word(5, 4, 4) & 0x2000, 0x2000);
        // Quiet-close word: start<<0x10 | 0x9F91.
        assert_eq!(winses_quiet_close_word(0x1234), 0x1234_9F91);
        // SysEx 0x35E frame laws.
        assert_eq!(sysex_id_pad(0x35E), 3);
        assert_eq!(sysex_id_pad(0x7F), 0);
        assert_eq!(sysex_hdr_len(0x35E, 2), 10);
        assert_eq!(&sysex_encode_7bit(0x2C01, 2)[..2], &[0x58, 0x01]);
        assert_eq!(&sysex_encode_7bit(0x5E, 1)[..1], &[0x5E]);
        assert_eq!(&sysex_encode_8bit(0xABCD, 2)[..2], &[0xAB, 0xCD]);
        // Checksum: -sum & 0x7F (58+01 = 89 -> -89 & 0x7F = 0x27).
        assert_eq!(sysex_checksum(&[0x58, 0x01]), 0x27);
        assert_eq!(sysex_checksum(&[]), 0);
        // Tpl band tail: boundary-exclusion range gate (vendor port).
        assert!(tpl_rec_range_gate(1, 2, 8)); // below lo
        assert!(tpl_rec_range_gate(2, 2, 8)); // == lo swaps legs
        assert!(!tpl_rec_range_gate(3, 2, 8)); // interior fails
        assert!(!tpl_rec_range_gate(8, 2, 8)); // == hi fails
        assert!(tpl_rec_range_gate(2, 2, 2)); // lo == hi degenerate passes
        // Wire-span budget scan: stop-and-report, bracket gate.
        assert_eq!(tpl_wire_span(&[2, 2, 2], 5), (4, 2, 2));
        assert_eq!(tpl_wire_span(&[4], 4), (4, 1, 0));
        assert_eq!(tpl_wire_span(&[2, 2], 0), (0, 0, 0));
        assert_eq!(tpl_wire_span(&[], 8), (0, 0, 0));
        // Win B-variant laws (vendor leg = (hdr >> 0x10) & 0x1FC0).
        assert_eq!(winses_close_word_b(0x1FC0, 0x3F), 0x1FFF_BC91);
        assert_eq!(winses_close_word_b(0x0040, 0x05), 0x0045_BC91);
        assert_eq!(winses_cursor_expand(0x7FFF, 0, 0x10), (0x10, 0x10));
        assert_eq!(winses_cursor_expand(5, 9, 3), (3, 9));
        assert_eq!(winses_flag_set(0, 0), 0x8000_0000);
        assert_eq!(winses_flag_set(0, 31), 1);
        // Slot-vtab drop gate: kind 3 + low nibble 1.
        assert!(relay_vtab_drop(3, 0x21));
        assert!(!relay_vtab_drop(3, 0x20));
        assert!(!relay_vtab_drop(2, 0x21));
        // Stream splitter fragment headers.
        assert_eq!(sysex_frag_tag(0x03, 3, false), Some(0x34));
        assert_eq!(sysex_frag_tag(0x03, 1, true), Some(0x35));
        assert_eq!(sysex_frag_tag(0x03, 2, true), Some(0x36));
        assert_eq!(sysex_frag_tag(0x03, 3, true), Some(0x37));
        assert_eq!(sysex_frag_tag(0x03, 1, false), None);
        // Scan-record chain (ledger #765): shape + vtab words + args.
        let s = TplScanRec::arm(0x6039_4a08, 0x11, 0x2d1);
        assert_eq!(s.eval_args(), (0x6039_4a08, 0x11, 0x2d1, 0));
        assert_eq!(TplScanRec::VTAB_OPEN_WORD, 5);
        assert_eq!(TplScanRec::VTAB_CLOSE_WORD, 6);
        // Rec-desc gate: inclusive bounds (distinct from the #759 law).
        assert!(tpl_rec_desc_gate(10, 10, 20));
        assert!(tpl_rec_desc_gate(20, 10, 20));
        assert!(tpl_rec_desc_gate(15, 10, 20));
        assert!(!tpl_rec_desc_gate(9, 10, 20));
        assert!(!tpl_rec_desc_gate(21, 10, 20));
        // RecDescGet composition: gate skip → default; eval clamp.
        assert_eq!(tpl_rec_desc_get(15, 10, 20, 0x50, 1, 0xDEAD, false, 0, 100), 0x50);
        assert_eq!(tpl_rec_desc_get(9, 10, 20, 0x7F, 1, 0xDEAD, false, 0, 100), 0xDEAD);
        assert_eq!(tpl_rec_desc_get(15, 10, 20, 0xFF, 1, 0xDEAD, false, 0, 100), 0xDEAD);
        // Map-copy band (ledger #767): mode binding, fill gate, src law.
        assert_eq!(tpl_map_copy_mode(0x30), Some(8));
        assert_eq!(tpl_map_copy_mode(0x54), Some(7));
        assert_eq!(tpl_map_copy_mode(0x2C), Some(9));
        assert_eq!(tpl_map_copy_mode(0x10), None);
        assert!(tpl_map_copy_fill(0));
        assert!(!tpl_map_copy_fill(1));
        assert_eq!(tpl_map_copy_src(0x6040_0000, 5, 0x54), 0x6040_01A4);
        assert_eq!(TPL_WIN_SWEEP_HDR_WORD, u32::from_le_bytes([0x28, 0x52, 0x29, 0x60]));
        assert_eq!(TPL_WIN_SWEEP_SLOTS * TPL_WIN_SWEEP_WORK_STRIDE, 0x1980);
        // WinSendNote B copy twin (ledger #768): width law + cursor.
        assert_eq!(win_note_store_width(1), 1);
        assert_eq!(win_note_store_width(0), 1);
        assert_eq!(win_note_store_width(2), 2);
        assert_eq!(win_note_store_width(4), 4);
        assert_eq!(win_note_store_width(3), 1);
        assert_eq!(winses_cursor_expand(5, 9, 3), (3, 9));
        assert_eq!(winses_cursor_expand(5, 9, 12), (5, 12));
        // Factory band (ledger #769): pat seeds + rec34 field law.
        assert_eq!(pat_ctl_seed_byte(1), Some(1));
        assert_eq!(pat_ctl_seed_byte(8), Some(8));
        assert_eq!(pat_ctl_seed_byte(0), None);
        assert_eq!(pat_ctl_seed_byte(9), None);
        assert_eq!(pat_cfg_seed_byte(0), 0xC);
        assert_eq!(pat_cfg_seed_byte(0xF3), 0xFF);
        assert_eq!(rec34_field(0, 0), 0x2D1);
        assert_eq!(rec34_field(7, 7), 0x310);
        assert_eq!(rec34_field(3, 5), 0x2D1 + 5 + 24);
        // Grid factories (ledger #771): code-table index laws.
        assert_eq!(cell_grid_idx(0, 0), 0);
        assert_eq!(cell_grid_idx(2, 4), 0x38 + 4);
        assert_eq!(row_grid_idx(3, 5), 0x36 + 5);
        assert_eq!(cell_grid_idx(0x10, 6), 0x1C0 + 6);
        // Gate factory (ledger #772): geometry + key-map seeds.
        assert_eq!(GATE_UNIT_COUNT, 64);
        assert_eq!(GATE_TRACK_COUNT, 64);
        assert_eq!(GATE_TRACK_ID_MAX, 500);
        assert_eq!(keymap_seed_byte(0), 1);
        assert_eq!(keymap_seed_byte(1), 0x60);
        assert_eq!(keymap_seed_byte(3), 4);
        assert_eq!(keymap_seed_byte(7), 7);
        // Fmt-marker note send (ledger #774).
        assert_eq!(fmt_marker_stride(0), Some(0x660));
        assert_eq!(fmt_marker_stride(1), Some(0xD00));
        assert_eq!(fmt_marker_stride(2), Some(0x660));
        assert_eq!(fmt_marker_stride(3), None);
        assert_eq!(fmt_marker_tag(0x52), Some(0x4B6));
        assert_eq!(fmt_marker_tag(0x53), Some(0x4BA));
        assert_eq!(fmt_marker_tag(0x57), Some(0x4B4));
        assert_eq!(fmt_marker_tag(0x5B), Some(0x4B9));
        assert_eq!(fmt_marker_tag(0x41), None);
        assert_eq!(FMT_MARKER_WIN_HDR & 0xFF, 0x24);
        // Cell-grid code table content (ledger #778).
        assert_eq!(cell_grid_code(0, 0), Some(0x0E));
        assert_eq!(cell_grid_code(0, 6), Some(0x13));
        assert_eq!(cell_grid_code(11, 0), Some(0xED));
        assert_eq!(cell_grid_code(12, 0), Some(0x0554_0544));
        assert_eq!(cell_grid_code(16, 0), Some(0x0BD2_0BC8));
        assert_eq!(cell_grid_code(0x11, 0), None);
    }
}

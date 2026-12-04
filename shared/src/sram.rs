//! Shared-System-SRAM data contract (CH4, cross_core §11 + §3/§4/§5/§7).
//!
//! Role map of the inter-processor cells, grouped by page:
//!
//! - **`0x2008_xxxx` page** — inter-processor ring-descriptor + driver
//!   control region (266 idm1 sites, 120 sdram1 sites; layout convention
//!   per stream block = base/size/head/tail words, structural-map §3.8).
//!   Individually documented cells below; the remaining hot slots
//!   (`0x2008_0094/9C`, `0x2008_00A0/A4`, `0x2008_00B8..C0`, `0x2008_00C8/CC`,
//!   `0x2008_0210/21C`, `0x2008_031C`, `0x2008_0804/80C/828/82C/854`,
//!   `0x2008_0FC0`) are enumerated in cross_core §11 without asserting
//!   semantics beyond the corpus.
//! - **`0x2000_xxxx` kernel control block** — kernel param block, IPC
//!   anchor, kit-queue link, relay/callback slots (cross_core §11/§10).
//! - **`0x2001_9xxx` mirror block** — core0-owned state mirrored for core1
//!   (tempo ring, kit sysblk, …; Phase 4 territory).
//!
//! Ownership note (PLAN §3.6): `0x2000_0000..0x2001_FFFF` is Core 0 SRAM,
//! `0x2002_0000..0x200A_9000` is Core 1 SRAM; the CH4 contract cells are
//! deliberately cross-visible through those windows.

// ---- CH2/CH4: boot + handshake control -----------------------------------

/// `g_dwBootHskWord` — boot handshake word, cleared by
/// `IpcHandshakeD0Spin` on peer ack (cross_core §4). The set-side writer
/// is not xref-visible in the idm1 image (full xref set = the spin's
/// read + two clear legs at `0x01102980/84/90`); the clear is idempotent
/// from `0`, so the Rust contract only performs the clear leg.
pub const BOOT_HSK_WORD: usize = 0x2008_0218;
/// `g_dwCore1DspReadyFlag` — Core 1 DSP-ready flag, `= 1` by Core 1 at
/// bring-up when swapping against stock Core 0 (PLAN §3.6 item 4).
pub const CORE1_DSP_READY_FLAG: usize = 0x2008_00D8;
/// `g_dwCore1TickRate` — Core 1 SysTick rate word (Hz; `Core1BootInit
/// 0x0110_1A1A` step 2 divides by 1000 for the 1 ms reload).
pub const CORE1_TICK_RATE: usize = 0x2008_00DC;
/// `g_dwIpcStateWord` — IPC tick state word: `TickHeartbeatPump
/// 0x011019BC` (SysTick pump) increments it; the boot WFI gate
/// (`C1BootWfiGateL1 0x01101ACA`) spins WFI while `< 20` ticks
/// (core0_tkernel_boot_tree band #281 full plate). cross_core §11 names
/// the slot "msg-emit ctx" (the sdram1 consumer family rides it, §6).
pub const IPC_STATE_WORD: usize = 0x2008_00D4;

// ---- CH5: cmd ring + doorbell accounting (cross_core §5.4) ----------------

/// Cmd ring base: 2048 entries × 8 B `(cmd, val)` pairs
/// (`DspCmdRingPush 0x011214C8`).
pub const CMD_RING: usize = 0x2009_8130;
/// Cmd ring capacity / index mask (entries) (cross_core §5.4).
pub const CMD_RING_ENTRIES: usize = 2048;
pub const CMD_RING_MASK: u32 = 0x7FF;
/// Ring head (producer index) / tail (consumer index) / count.
/// Consumer law (documented): drain advances `tail = (tail+1) & 0x7ff`,
/// `cnt--` under IRQ guard; the producer mirrors at head (SPSC pair).
pub const CMD_RING_HEAD: usize = 0x2008_206C;
pub const CMD_RING_TAIL: usize = 0x2008_2070;
pub const CMD_RING_COUNT: usize = 0x2008_2074;
/// Ring overrun drop-cnt (`DspCmdRingPush 0x011214C8` full gate
/// `(head+1)&0x7ff == tail` leg, ledger #318).
pub const CMD_RING_DROP: usize = 0x2008_207C;
/// Ring fill high-water mark (`DspCmdRingPush` max leg).
pub const CMD_RING_HIGH: usize = 0x2008_2078;
/// Ring total-pushed counter (`DspCmdRingPush` tot leg).
pub const CMD_RING_TOT: usize = 0x2008_2080;
/// `g_dwDspKickFlag2008208C` — drain kick flag (bit0 = stir kick,
/// `DspCmdStirKick 0x01121D10`; bit1 = slot-event kick).
pub const DSP_KICK_FLAG: usize = 0x2008_208C;
/// `g_dwDspPostCntB20082068` — drain pause bytes `[0]`/`[1]`
/// (byte cells; pause release `DspCmdDrainWait 0x01121706`).
pub const DRAIN_PAUSE: usize = 0x2008_2068;
/// Drain busy-cnt / post-cnt (`DspCmdDrainDispatch` accounting, cross_core §5.4).
pub const DRAIN_BUSY_CNT: usize = 0x2008_2084;
pub const DRAIN_POST_CNT: usize = 0x2008_2088;
/// Producer-side post-cnt / drop-cnt (cross_core §5.4 drop accounting).
pub const POST_CNT: usize = 0x2008_1090;
pub const DROP_CNT: usize = 0x2008_1094;
/// `g_bMbox2Cur2008203c` — mbox-2 cursor byte (op-3 stamp source).
pub const MBOX2_CURSOR: usize = 0x2008_203C;
/// `g_adMboxWordPtrs2008202C` — op-9 word-mailbox pointer array + total.
pub const MBOX_WORD_PTRS: usize = 0x2008_202C;
pub const MBOX_WORD_TOT: usize = 0x2008_2040;
/// `g_bQueueInitFlag20081088` — slot-window init flag (`SvcInitLateD`).
pub const QUEUE_INIT_FLAG: usize = 0x2008_1088;
/// `g_pdwQueueSlotBase2008108c` — slot-window base pointer cell.
pub const SLOT_BASE_PTR: usize = 0x2008_108C;
/// `g_dwIpcFlagLaneBase…` family: lane-0 pool literal cell (idm1 §4 note).
pub const LANE_BASE_LITERAL: usize = 0x2008_021C;

// ---- CH7: DRAM-IO loader handshake ----------------------------------------

/// DSP→core ack word (`g_dwDspAckWordB9C`): **bit 4** = PROG ack leg
/// (cross_core §7); **bit 2** = coef/env ack leg (#336,
/// `DspAckBit2SpinClear 0x0112D46C`); **bit 0** = KernelCtl mailbox ack leg
/// (`KernelCtlMailboxCmdFire 0x0112D6C4`, ledger #337). Cell identity vs
/// the decompiler's `g_dwDspIrqCntWdBa4` (`0x2009_BA4`) print: probe item
/// (PLAN §5.9).
pub const DSP_ACK_WORD: usize = 0x2009_B9C;
/// NOP fill source word cell (`g_dwDspFillSrcWdB88`, cross_core §7).
pub const DSP_FILL_SRC: usize = 0x2009_B88;
/// DSP event pointer cell (`g_dwDspEventPtrB84`, #335: `DspListKick` leg).
pub const DSP_EVENT_PTR: usize = 0x2009_B84;
/// Desc-list enqueue index (`g_dwDspDescIdxB8C`, #335).
pub const DSP_DESC_IDX: usize = 0x2009_B8C;
/// Desc-list control word (`g_dwDspListCtlB90`, seed `0x8001`, #335).
pub const DSP_LIST_CTL: usize = 0x2009_B90;
/// List state byte cell (`g_abDspListStateB94`, #335/#336: char compare
/// `'\x01'`/`'\x02'`; the coef env ack-clear rides the `+4` word).
pub const DSP_LIST_STATE: usize = 0x2009_B94;
/// DSP init counter cell (`g_dwDspInitCntB98`, #335 bootstrap clamp).
pub const DSP_INIT_CNT: usize = 0x2009_B98;
/// Global DSP flag word (`g_dwDspFlagWordBA0`, seed `0x2000_0000`;
/// mirrored to `0x4110_0004`, `DspFlagOrStore 0x0112C2F6`, #335).
pub const DSP_FLAG_WORD: usize = 0x2009_BA0;
/// Prog-writer busy bytes (`g_abDspProgBusyWdBB0`, #337 bodies):
/// byte[0] = DSP prog busy (`WriteDspProgAllImpl`), byte[1] = dram-io
/// prog busy (`WriteDramIOProgAllImpl`).
pub const DSP_PROG_BUSY: usize = 0x2009_BB0;
/// Per-chan dram-io prog busy flag bytes (`g_abDramIoProgFlagsBB4`,
/// full address `0x2008_5BB4 + chan` per the #337 decompiles: set by
/// `WriteUniqueDramIOProgSegmentPreImpl`, cleared by
/// `DramIOProgFlagClearKick 0x0112F2C6`).
pub const DRAM_IO_PROG_FLAGS: usize = 0x2008_5BB4;

// ---- CH9: stir bus bookkeeping ---------------------------------------------

/// Stir over-count cell, bumped on slot ≥ 0x10 (cross_core §9).
pub const STIR_OVERCOUNT: usize = 0x2008_00BC;

// ---- CH6: byte-IPC TX link state (cross_core §6) ---------------------------

/// `g_bIpcTxDone2008390C` — TX completion flag.
pub const IPC_TX_DONE: usize = 0x2008_390C;
/// `g_bIpcTxInit2008390D` — TX init-once flag.
pub const IPC_TX_INIT: usize = 0x2008_390D;

// ---- CH1/CH3: kernel control block (cross_core §3/§10/§11) -----------------

/// Kit-queue link cell (`g_pdwKitQueueLink`, mailbox object pointer;
/// `KitMailboxLockTake 0x0101119C` blocks on it).
pub const KIT_QUEUE_LINK: usize = 0x2000_045C;
/// Kit-queue lock depth counter (`KitMailboxLockTake/Give` pair).
pub const KIT_QUEUE_LOCK_DEPTH: usize = 0x2000_0460;
/// Kernel param block (`0x2000_0204`, cross_core §11).
pub const KERNEL_PARAM_BLOCK: usize = 0x2000_0204;
/// IPC anchor ptr cell — re-export of `memmap::IPC_CORE1_ANCHOR_PTR`
/// (`0x2000_03E0`, CH1 publish, cross_core §3.3).
pub const IPC_ANCHOR_PTR: usize = crate::memmap::IPC_CORE1_ANCHOR_PTR;
/// `g_dwSysexRelayObj` — SysEx relay object id (cross_core §10).
pub const SYSEX_RELAY_OBJ: usize = 0x2000_0E40;
/// Tempo callback slots (cross_core §10: `0x2000_0E58/5C/60`).
pub const TEMPO_CB_SLOTS: [usize; 3] = [0x2000_0E58, 0x2000_0E5C, 0x2000_0E60];

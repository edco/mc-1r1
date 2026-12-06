//! KernelCtl / SMC1 block `0x4110_0000..0x4110_0FFF` (register map §7).
//!
//! Vendor kernel (T-Kernel port) + SMC1 service-cell aperture. Cell map from
//! register map §7 + band #719 census (746 refs; hot trio `+0xE0/E4/E8`).
//!
//! Verified accessor semantics:
//! - `KernelSwiPostValue 0x01011D28`: write `SwiNum`, DMB, spin `SwiStat`
//!   bit31, write `SwiReq` (the kernel-SWI doorbell sequence).
//! - SMC1 CMD `+0x10`: the boot ROM / loader sequence is `=5 → poll → =0x16`
//!   (DISPLAY.md §7 — implemented in `core0/src/loader.rs`).
//! - Mailbox pair `+0x44` CMD / `+0x54` ACK (`KernelCtlMailboxCmdFire`
//!   0x0112D6C4, census 34/33 refs — hot): full fire/ack ordering CLOSED
//!   2026-12-04 via #337 read-through — see [`mailbox_fire`] (ctl word
//!   `cmd | ack<<0x1c | 0xC0000000`, strobe lane pair, ack word
//!   `0x2008_5B9C` bit-0 leg).

use crate::ipc::{dmb, dsb};
use crate::memmap::KERNEL_CTL_BASE;
use super::{reg_read, reg_write, spin_bit31_clear};

/// KernelCtl window base (== `memmap::KERNEL_CTL_BASE`).
pub const KERNEL_CTL: usize = KERNEL_CTL_BASE;

// ---- Cell map (register map §7) ------------------------------------------

/// `g_dwDspBusyWord` — DSP busy gate (bit31), read before every doorbell leg.
pub const DSP_BUSY: usize = KERNEL_CTL + 0x08;
/// SMC1 command cell: boot/loader sequence `=5 → poll → =0x16` (DISPLAY.md §7).
pub const SMC1_CMD: usize = KERNEL_CTL + 0x10;
/// `g_dwKernelCtlBusyWord` — kernel-service busy word (bit31 busy; spun by
/// WaveEdmChanKick loops).
pub const KERNEL_BUSY: usize = KERNEL_CTL + 0x34;
/// `g_dwKernelCtlChanPort` — DMA doorbell channel port
/// (`Periph110DmaDoorbellLoop 0x0101185E`, ring cnt3 leg).
pub const DMA_CHAN_PORT: usize = KERNEL_CTL + 0x40;
/// Mailbox CMD (`KernelCtlMailboxCmdFire` pair with `MAILBOX_ACK`).
pub const MAILBOX_CMD: usize = KERNEL_CTL + 0x44;
/// `g_dwKernelCtlAckStrobe` — DMA doorbell ack strobe (register self-move).
pub const DMA_ACK_STROBE: usize = KERNEL_CTL + 0x50;
/// Mailbox ACK (`KernelCtlMailboxCmdFire` / `AsgnTickBarPage` read leg).
pub const MAILBOX_ACK: usize = KERNEL_CTL + 0x54;
/// Boot-msg byte cluster base (`KernelBootMsgFire4301Svc`,
/// `KernelMsgBytePostSvc2` write legs; `+0x80..+0x8C`).
pub const BOOT_MSG: usize = KERNEL_CTL + 0x80;
/// Config words (`Core1CfgBlkStore` writes; `+0xC0..+0xC8`).
pub const CFG_WORDS: usize = KERNEL_CTL + 0xC0;
/// `g_dwKernelSwiReq` — SWI request word.
pub const SWI_REQ: usize = KERNEL_CTL + 0xE0;
/// `g_dwKernelSwiStat` — SWI status (bit31 busy).
pub const SWI_STAT: usize = KERNEL_CTL + 0xE4;
/// `g_dwKernelSwiNum` — SWI number (`KernelSwiPostValue` hard-wires 0).
pub const SWI_NUM: usize = KERNEL_CTL + 0xE8;
/// `g_dwAsgnTickLatch` — assignment tick latch (`word & 0xFFFFFF` compare).
pub const TICK_LATCH: usize = KERNEL_CTL + 0xF0;
/// SWI arg window — arg-word write-through cell.
pub const SWI_ARG_WINDOW: usize = KERNEL_CTL + 0xF8;

/// IRQ-slot registration array base `g_adwKernelCtlIrqSlotArr`:
/// cell `+0x300 + N*4` written+read by `DspSlotEvDispatchLaneN`, N ≤ 30
/// (observed span `+0x300..+0x378`) — per-lane slot-event service stamps.
pub const IRQ_SLOT_ARR: usize = KERNEL_CTL + 0x300;
/// Highest registered lane index (census span end, register map §7).
pub const IRQ_SLOT_MAX: usize = 30;
/// Lane-msg array base (`Core1DevRegSetup` init + `DspMsgLanesDispatch`
/// per lane; observed span `+0x380..+0x3A4`).
pub const LANE_MSG_ARR: usize = KERNEL_CTL + 0x380;

// ---- Verified sequences ---------------------------------------------------

/// Is the DSP busy gate raised? (`DSP_BUSY` bit31, register map §7) —
/// must be clear before every doorbell leg (cross_core §5.5).
#[inline]
pub unsafe fn dsp_busy() -> bool {
    reg_read(DSP_BUSY) & 0x8000_0000 != 0
}

/// Kernel SWI post (`KernelSwiPostValue 0x01011D28` / `KernelSwiInvoke`
/// family, register map §7 accessor line): write the SWI number, DMB, spin
/// the status busy bit clear, raise the request.
///
/// Returns `false` if the status word stayed busy past [`SPIN_CAP`](super::SPIN_CAP).
#[inline]
pub unsafe fn swi_post(num: u32) -> bool {
    reg_write(SWI_NUM, num);
    dmb();
    if !spin_bit31_clear(SWI_STAT) {
        return false;
    }
    reg_write(SWI_REQ, 1);
    dsb();
    true
}

/// IRQ-slot registration cell address for lane `n`.
///
/// # Panics
/// If `n > IRQ_SLOT_MAX` (the census-observed span).
#[inline]
pub const fn irq_slot(n: usize) -> usize {
    assert!(n <= IRQ_SLOT_MAX);
    IRQ_SLOT_ARR + n * 4
}

// ---- Mailbox CMD/ACK fire (KernelCtlMailboxCmdFire 0x0112D6C4, #337) ------

/// Mailbox port select (`fPortB`): which cell pair drives the command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Port {
    /// Port B: ctl = `+0x54` (`MAILBOX_ACK` cell), strobe = `+0x50`
    /// (`DMA_ACK_STROBE`).
    B,
    /// Port A: ctl = `+0x44` (`MAILBOX_CMD` cell), strobe = `+0x40`
    /// (`DMA_CHAN_PORT`).
    A,
}

/// Mailbox command fire (`KernelCtlMailboxCmdFire 0x0112D6C4`, ledger #337
/// full read-through):
///
/// ```text
/// 1. spin while (ctl & 0x8000_0000) — vendor yields via IpcTxBytes(ctx, 0x28, 1)
/// 2. if ack_wait: pre-clear ack word 0x2008_5B9C &= ~1
/// 3. ctl word = cmd | ack_wait << 0x1c | 0xC000_0000
/// 4. port B: strobe(+0x50) = port_word; ctl(+0x54) = ctl word
///    port A: ctl(+0x44) = ctl word; strobe(+0x40) = port_word
/// 5. if ack_wait: spin (ack word & 1), clear bit0, ctl = 0xC000_0000 (strobe tail)
/// ```
///
/// The yield leg (1) rides the CH6 byte-IPC channel of the **vendor**
/// kernel — in the Rust replacement the spin is plain-capped: returns
/// `false` on spin cap exhaustion (observable behavior: command not fired).
/// `ack_word` bit 0 is the mailbox ack leg of `g_dwDspAckWordB9C`
/// (bit 4 = the DRAM-IO PROG ack, cross_core §7).
#[inline]
pub unsafe fn mailbox_fire(port: Port, port_word: u32, cmd: u32, ack_wait: bool) -> bool {
    let (ctl_cell, strobe_cell) = match port {
        Port::B => (MAILBOX_ACK, DMA_ACK_STROBE),
        Port::A => (MAILBOX_CMD, DMA_CHAN_PORT),
    };
    // 1. busy spin (vendor ipc-yield leg replaced by capped spin).
    for _ in 0..super::SPIN_CAP {
        if reg_read(ctl_cell) & 0x8000_0000 == 0 {
            break;
        }
    }
    if reg_read(ctl_cell) & 0x8000_0000 != 0 {
        return false;
    }
    // 2. ack pre-clear.
    if ack_wait {
        super::reg_clear(crate::sram::DSP_ACK_WORD, 1);
    }
    // 3. ctl word build.
    let ctl = cmd | (u32::from(ack_wait) << 0x1c) | 0xC000_0000;
    // 4. lane stores.
    match port {
        Port::B => {
            reg_write(strobe_cell, port_word);
            reg_write(ctl_cell, ctl);
        }
        Port::A => {
            reg_write(ctl_cell, ctl);
            reg_write(strobe_cell, port_word);
        }
    }
    // 5. ack spin + clear + strobe tail.
    if ack_wait {
        for _ in 0..super::SPIN_CAP {
            if reg_read(crate::sram::DSP_ACK_WORD) & 1 != 0 {
                break;
            }
        }
        if reg_read(crate::sram::DSP_ACK_WORD) & 1 == 0 {
            return false;
        }
        super::reg_clear(crate::sram::DSP_ACK_WORD, 1);
        reg_write(ctl_cell, 0xC000_0000);
    }
    true
}

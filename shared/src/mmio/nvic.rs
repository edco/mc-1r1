//! NVIC STIR stir bus + IRQ-guard helpers (CH9, register map §15).
//!
//! `IrqSlotStirPulse 0x01101150` (cross_core §9): with IRQs off, write the
//! slot's vector number (from the runtime table `g_abwIrqSlotVecTbl
//! 0x6108_A4E0`, ushort[16]) into NVIC STIR `0xE000_EF00`. Slot ≥ 0x10
//! bumps the over-count `0x2008_00BC` (cell in [`crate::sram`]).
//!
//! Vendor slot assignments (cross_core §9): 1 = MIDI RX
//! (`RxByteToMidiRingPush 0x011201B0`), 2 = lane-msg word-bus drain
//! (`LaneMsgDrainSweep 0x01120C30`), 6 = demo IRQ, 9 = DSP cmd drain
//! (`DspCmdStirKick 0x01121D10`).
//!
//! The vector-number table is sdram1-side runtime data; the numeric IRQ a
//! slot maps to is *not* static in the corpus — the kick helpers take the
//! vector directly ([`stir`]), and slot bookkeeping lives in Phase 5 code.

use core::arch::asm;

/// NVIC software trigger register (CORTEX_E0000000 aperture).
pub const NVIC_STIR: usize = 0xE000_EF00;

/// Stir slot → role map (cross_core §9 "known slot assignments").
pub mod slots {
    /// MIDI RX (`RxByteToMidiRingPush 0x011201B0`).
    pub const MIDI_RX: usize = 1;
    /// Lane-msg word-bus drain (`LaneMsgDrainSweep 0x01120C30`).
    pub const LANE_MSG_DRAIN: usize = 2;
    /// Demo IRQ (`DemoIrq6PulseBit1/2`).
    pub const DEMO: usize = 6;
    /// DSP cmd drain (`DspCmdStirKick 0x01121D10`).
    pub const DSP_CMD_DRAIN: usize = 9;
    /// Slot index at/above which the vendor bumps the over-count
    /// (cross_core §9: `slot >= 0x10`).
    pub const OVER_COUNT_FLOOR: usize = 0x10;
}

/// SysTick external IRQ number (CH1 §3.3: `0xB7`), priority `0xE0` set by
/// `InitIpcKernelPrep` so kernel/IPC interrupts dominate the tick.
pub const SYSTICK_IRQ: usize = 0xB7;
pub const SYSTICK_IPC_PRIORITY: u8 = 0xE0;

/// Software-trigger IRQ `irq` (NVIC STIR write, register map §15).
/// The vendor leg runs with IRQs off — pair with [`irq_off`]/[`irq_on`].
#[inline]
pub unsafe fn stir(irq: u16) {
    core::ptr::write_volatile(NVIC_STIR as *mut u32, irq as u32);
}

/// Enable external IRQ `n` via ISER0 (`g_abNVIC_ISER`, register map §15;
/// `DspDrvInit 0x0112C2A0` writes ISER0 = `0x40000` = IRQ 18).
#[inline]
pub unsafe fn irq_enable(n: usize) {
    let iser = 0xE000_E100 + (n / 32) * 4;
    core::ptr::write_volatile(iser as *mut u32, 1 << (n % 32));
}

/// Disable interrupts, returning the saved PRIMASK (for [`irq_on`]).
/// Host builds (unit tests) get no-op fallbacks (PLAN §8 law 7(c)).
#[inline(always)]
pub fn irq_off() -> u32 {
    #[cfg(target_arch = "arm")]
    {
        let old: u32;
        unsafe { asm!("mrs {}, primask", out(reg) old, options(nomem, nostack, preserves_flags)) };
        unsafe { asm!("cpsid i", options(nomem, nostack, preserves_flags)) };
        old
    }
    #[cfg(not(target_arch = "arm"))]
    {
        0
    }
}

/// Restore interrupts from a saved [`irq_off`] token.
#[inline(always)]
pub fn irq_on(saved: u32) {
    #[cfg(target_arch = "arm")]
    unsafe { asm!("msr primask, {}", in(reg) saved, options(nomem, nostack, preserves_flags)) };
    #[cfg(not(target_arch = "arm"))]
    let _ = saved;
}

// ---- System reset (debug console `reboot`) --------------------------------

/// SCB AIRCR (`0xE000_ED0C`): write `0x05FA` key << 16 | bits.
pub const SCB_AIRCR: usize = 0xE000_ED0C;
/// AIRCR key + VECTRESET | SYSRESETREQ: the Boot ROM's own machine-handoff
/// value (`QspiBootJump 0x012025EA` writes `0x05FA0005` on EVERY QSPI boot
/// and it demonstrably resets the BMC; the vendor kernel's soft reboot
/// `AircSysReqKey 0x01100DBA` writes `(val & 0xF8FF) | 0x05FA0300 | 0x04`,
/// key + PRIGROUP 0x300 + SYSRESETREQ). The plain `0x05FA0004` we wrote
/// before #830 matches neither proven value and does nothing on hardware
/// (console `reboot` was inert).
pub const AIRCR_SYSRESETREQ: u32 = 0x05FA_0005;

/// Request a system reset (Cortex-M4F AIRCR). #830's single write of the
/// Boot ROM word `0x05FA0005` was inert in console context (observed),
/// so `sysreset_req` fires BOTH proven words in sequence: the Boot ROM
/// handoff, then the vendor kernel's exact soft-reboot write
/// (`(read & 0xF8FF) | 0x05FA0300 | 0x04` — key + PRIGROUP 0x300 +
/// SYSRESETREQ, `AircSysReqKey 0x01100DBA`, the kernel's in-system
/// path, demonstrably live on this machine). Whichever lands, the spin
/// follows (the request is self-clearing; PRIGMASK first via [`irq_off`]
/// so pending IRQs cannot delay it).
#[inline(always)]
pub fn sysreset_req() -> ! {
    let _saved = irq_off();
    unsafe {
        core::ptr::write_volatile(SCB_AIRCR as *mut u32, AIRCR_SYSRESETREQ);
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
        core::ptr::write_volatile(
            SCB_AIRCR as *mut u32,
            (core::ptr::read_volatile(SCB_AIRCR as *const u32) & 0x0F8F_FFFF)
                | 0x05FA_0304,
        );
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
    }
    loop {
        core::hint::spin_loop();
    }
}

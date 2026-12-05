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

// ---- Retained diagnostics block (SRAM0 top band, ledger #848/#850) -------
//
// Hardware law (measured on-device, #850): a Core 0 warm reset (the
// proven swapped-key SYSRESETREQ) CLEARS the SRAM0 MID band — words
// poked at 0x2001_8000 read 0 at the next `Reset_Handler` — while the
// TOP band survives: sentinels poked at 0x2001_FF00 and 0x2001_FFF0
// came back intact after the same reset. So the block lives at the
// top, where #833's boot-count chain was already proven to increment.
// Loader law: mc-101-boot's stack sits at 0x2002_0000 growing down,
// so this band is loader scratch DURING FULL BOOTS: a full boot may
// scramble it (magic dies -> count restarts, panic record clears).
// That is ACCEPTABLE by design: full boots legitimately re-load the
// image, and the panic record is consumed (via `dump`) after the
// panic's AUTO warm reboot, which preserves the band.

/// Base of the 256 B retained block (top band: 0x2001_FF00..0x2001_FFFF).
pub const RET_BLOCK: usize = 0x2001_FF00;
const fn slot(i: usize) -> usize {
    RET_BLOCK + i * 4
}

/// Magic gate cell.
pub const RET_MAGIC: usize = slot(0);
/// Warm-reboot count (1 on the very first boot after power-on).
pub const RET_BOOT_CNT: usize = slot(1);
/// Alive checkpoint: census heartbeat sets it each boot; [`boot_tick`]
/// reads the PREVIOUS session's value for the SafeMode decision.
pub const RET_ALIVE: usize = slot(2);
/// 1 = this boot inherited a session that died before its heartbeat
/// (crash-loop breaker: the panic handler parks instead of rebooting).
pub const RET_SAFEMODE: usize = slot(3);
/// AIRCR read back after the reset words (latched? cleared?).
pub const RET_AIRCR_SNAP: usize = slot(4);
/// Reset-attempt step marker (0xA1..0xA4 = words fired; 0 cleared at boot).
pub const RET_RESET_TRY: usize = slot(5);
/// Panic record magic: valid only when `PANI`.
pub const RET_PANIC_MAGIC: usize = slot(6);
/// Boot count at the moment the panic was recorded.
pub const RET_PANIC_SEQ: usize = slot(7);
/// MSP captured at panic (the panel `ADDR` breadcrumb).
pub const RET_PANIC_MSP: usize = slot(8);
/// Panic location: `file()` string pointer (rodata in the SDRAM image).
pub const RET_PANIC_FILE: usize = slot(9);
/// Panic location line.
pub const RET_PANIC_LINE: usize = slot(10);
/// SCB CFSR at panic.
pub const RET_PANIC_CFSR: usize = slot(11);
/// SCB HFSR at panic.
pub const RET_PANIC_HFSR: usize = slot(12);
/// SCB BFAR at panic.
pub const RET_PANIC_BFAR: usize = slot(13);
/// SCB MMFAR at panic.
pub const RET_PANIC_MMAR: usize = slot(14);
/// Panic message length (bytes).
pub const RET_PANIC_MSGLEN: usize = slot(15);
/// Panic message bytes (64 B, little-endian words).
pub const RET_PANIC_MSG: usize = slot(16);

/// Magic value (`'MC1R'`).
pub const RET_MAGIC_VAL: u32 = 0x4D43_3152;
/// Panic-record magic (`'PANI'`).
pub const RET_PANIC_VAL: u32 = 0x5041_4E49;

#[inline(always)]
fn ret_read(a: usize) -> u32 {
    unsafe { core::ptr::read_volatile(a as *const u32) }
}

#[inline(always)]
fn ret_write(a: usize, v: u32) {
    unsafe { core::ptr::write_volatile(a as *mut u32, v) }
}

/// Count this boot; call FIRST thing in `Reset_Handler`. Returns SafeMode:
/// true when the PREVIOUS session never reached its census heartbeat
/// (magic was valid: a real carried chain, not a cold power-on).
pub fn boot_tick() -> bool {
    let magic_ok = ret_read(RET_MAGIC) == RET_MAGIC_VAL;
    let cnt = if magic_ok {
        ret_read(RET_BOOT_CNT).wrapping_add(1)
    } else {
        1
    };
    let safe = magic_ok && ret_read(RET_ALIVE) == 0;
    ret_write(RET_MAGIC, RET_MAGIC_VAL);
    ret_write(RET_BOOT_CNT, cnt);
    ret_write(RET_ALIVE, 0);
    ret_write(RET_SAFEMODE, safe as u32);
    ret_write(RET_RESET_TRY, 0);
    safe
}

/// Warm-reboot count carried across resets (0 pre-init / on cold power-up
/// before the first [`boot_tick`]).
pub fn boot_count() -> u32 {
    if ret_read(RET_MAGIC) == RET_MAGIC_VAL { ret_read(RET_BOOT_CNT) } else { 0 }
}

/// Census heartbeat: mark this session alive (SafeMode breaker).
pub fn mark_alive() {
    ret_write(RET_ALIVE, 1);
}

/// True when this boot inherited a pre-heartbeat death (panic handler
/// parks on the panel instead of auto-rebooting).
pub fn safemode() -> bool {
    ret_read(RET_SAFEMODE) == 1
}

/// Read AIRCR live (bits [2:0] = VECTRESET|SYSRESETREQ pending state).
pub fn aircr_read() -> u32 {
    ret_read(SCB_AIRCR)
}

/// Record that a reset is being attempted (before firing the words).
pub fn mark_reset_try() {
    ret_write(RET_RESET_TRY, 0xA1);
}

/// AIRCR snapshot from the last completed [`try_sysreset`] attempt.
pub fn aircr_snapshot() -> u32 {
    ret_read(RET_AIRCR_SNAP)
}

/// Nonzero if a reset was attempted during this boot session.
pub fn reset_try_marker() -> u32 {
    ret_read(RET_RESET_TRY)
}

/// Fixed 64 B formatter for panic messages (`core::fmt::Write`).
pub struct MsgWriter {
    /// Message bytes written so far (truncated at 64).
    pub buf: [u8; 64],
    /// Bytes used.
    pub n: usize,
}

impl MsgWriter {
    /// Empty writer.
    pub const fn new() -> Self {
        Self { buf: [0; 64], n: 0 }
    }
}

impl core::fmt::Write for MsgWriter {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        for &b in s.as_bytes() {
            if self.n < self.buf.len() {
                self.buf[self.n] = b;
                self.n += 1;
            }
        }
        Ok(())
    }
}

/// Record a panic in the retained block (fault-status words read live
/// from SCB; the panic runs in thread context so they are meaningful).
pub fn record_panic(msp: u32, file: u32, line: u32, msg: &[u8]) {
    let scb = 0xE000_ED00usize;
    let rd = |off: usize| unsafe { core::ptr::read_volatile((scb + off) as *const u32) };
    ret_write(RET_PANIC_SEQ, boot_count());
    ret_write(RET_PANIC_MSP, msp);
    ret_write(RET_PANIC_FILE, file);
    ret_write(RET_PANIC_LINE, line);
    ret_write(RET_PANIC_CFSR, rd(0x28));
    ret_write(RET_PANIC_HFSR, rd(0x2C));
    ret_write(RET_PANIC_BFAR, rd(0x30));
    ret_write(RET_PANIC_MMAR, rd(0x34));
    let n = msg.len().min(64);
    ret_write(RET_PANIC_MSGLEN, n as u32);
    for i in 0..16 {
        let mut w = 0u32;
        for j in 0..4 {
            let k = i * 4 + j;
            if k < n {
                w |= (msg[k] as u32) << (8 * j);
            }
        }
        ret_write(RET_PANIC_MSG + i * 4, w);
    }
    ret_write(RET_PANIC_MAGIC, RET_PANIC_VAL);
}

/// One retained panic record.
pub struct PanicDump {
    /// Boot count when the panic was recorded.
    pub seq: u32,
    /// MSP at panic.
    pub msp: u32,
    /// Location file pointer.
    pub file: u32,
    /// Location line.
    pub line: u32,
    /// CFSR.
    pub cfsr: u32,
    /// HFSR.
    pub hfsr: u32,
    /// BFAR.
    pub bfar: u32,
    /// MMFAR.
    pub mmar: u32,
    /// Message length.
    pub msg_len: usize,
    /// Message bytes.
    pub msg: [u8; 64],
}

/// Read the retained panic record (None when absent/never armed).
pub fn panic_dump() -> Option<PanicDump> {
    if ret_read(RET_PANIC_MAGIC) != RET_PANIC_VAL {
        return None;
    }
    let n = (ret_read(RET_PANIC_MSGLEN) as usize).min(64);
    let mut msg = [0u8; 64];
    for i in 0..16 {
        let w = ret_read(RET_PANIC_MSG + i * 4);
        for j in 0..4 {
            msg[i * 4 + j] = (w >> (8 * j)) as u8;
        }
    }
    Some(PanicDump {
        seq: ret_read(RET_PANIC_SEQ),
        msp: ret_read(RET_PANIC_MSP),
        file: ret_read(RET_PANIC_FILE),
        line: ret_read(RET_PANIC_LINE),
        cfsr: ret_read(RET_PANIC_CFSR),
        hfsr: ret_read(RET_PANIC_HFSR),
        bfar: ret_read(RET_PANIC_BFAR),
        mmar: ret_read(RET_PANIC_MMAR),
        msg_len: n,
        msg,
    })
}

/// Fire the proven reset words AND the byte-swapped-key variants, spinning
/// ~0.2 M cycles after each, snapshotting AIRCR + a step marker after
/// every write (`RET_RESET_TRY` = 0xA1..0xA4 = how far the sequence got:
/// a landing reset shows `0` at the next boot, a full 0xA4 means ALL
/// words were rejected). #834: hardware `peek E000ED0C` reads
/// VECTKEYSTAT = `0xFA05` (NOT the ARM-standard `0x05FA`) — this SCB
/// appears to check a byte-swapped key, so the standard-key writes
/// (Boot ROM `0x05FA0005`, kernel `…05FA0304`) may all be silently
/// REJECTED; the swapped pair `0xFA050005` / RMW `…FA050304` tests that
/// law. Returns the final AIRCR read-back.
#[inline(always)]
pub fn try_sysreset() -> u32 {
    let _saved = irq_off();
    for (i, w) in [AIRCR_SYSRESETREQ, 0xFA05_0005u32].iter().enumerate() {
        unsafe {
            core::ptr::write_volatile(SCB_AIRCR as *mut u32, *w);
            core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
            for _ in 0..200_000u32 {
                core::hint::spin_loop();
            }
            // Kernel-style RMW with the same key: preserve PRIGROUP
            // region, stamp PRIGROUP 0x300 | SYSRESETREQ.
            let v = core::ptr::read_volatile(SCB_AIRCR as *const u32);
            let key = *w & 0xFFFF_0000;
            core::ptr::write_volatile(SCB_AIRCR as *mut u32, (v & 0x0F8F_FFFF) | key | 0x0304);
            core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
            for _ in 0..200_000u32 {
                core::hint::spin_loop();
            }
        }
        ret_write(RET_AIRCR_SNAP, aircr_read());
        ret_write(RET_RESET_TRY, 0xA0 + i as u32 + 1);
    }
    aircr_read()
}

/// Request a system reset (Cortex-M4F AIRCR, both proven words via
/// [`try_sysreset`]). Diverges only if a reset lands; if it returns, the
/// request was inert (the console answers; the panel census shows the
/// snapshot).
#[inline(always)]
pub fn sysreset_req() -> ! {
    let _ = try_sysreset();
    loop {
        core::hint::spin_loop();
    }
}

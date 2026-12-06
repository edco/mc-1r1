//! Self-reload (#852): the final leg of the fully remote deploy loop.
//!
//! Mask ROM warm re-entry is dead (#851: the `bootrom` jump stalls —
//! the ROM latches its strap at `RESET_L` and its own soft-reset word
//! is rejected from live context, the #838 key law). So the RUNNING
//! image replays mc-101-boot's job in software we own: stream the C0A
//! container from the card, verify it, then relocate + jump with the
//! loader's exact handoff semantics (`handoff_to_target`: cpsid i,
//! SysTick off, NVIC ICER clears every enable + pending, BASEPRI 0,
//! entry = payload base as a Thumb function).
//!
//! The copy stub lives in ITCM (the destination is the live SDRAM
//! code band — SDRAM cannot overwrite itself under a running PC).
//! The ICER clears mean ZERO IRQ sources are enabled between the
//! final `cpsie i` and the new image's own driver init, so the
//! stale-vector window is inert.

use mc1r1_shared::console::Crc32;

/// Staging region: free SDRAM between the running image
/// (text+data+bss tops at ~0x6002_0000; ASSERT caps 0x602C_C000) and
/// mc-101-boot's top cells (`g_bDispDirty` at 0x602C_C114). Nothing
/// in our footprint uses it (no heap; link.x reserves no region).
pub const STG: usize = 0x6010_0000;

/// Image target: `CORE0_SDRAM_BASE` (the loader law: jumped at |1).
pub const DST: usize = 0x6000_0000;

/// Maximum container payload (the staging band is 512 KiB).
pub const MAX_PAYLOAD: usize = 0x0008_0000;

/// Volume-bound file type (console's SD stack; matches `console::Vol`).
pub type FlFile<'x> =
    embedded_sdmmc::File<'x, crate::fs::ArbitratedSd<'x>, crate::fs::Mc1r1TimeSource, 4, 4, 1>;

/// Stream + verify the C0A container into `STG`. Loader law
/// (`load_c0a_image`): 96-byte header, magic `App1_Main` at +0x00,
/// payload length at +0x44, payload CRC-32 at +0x50
/// (`package_c0a_firmware.py`), control word at +0x54 must be 0.
/// Returns the payload length streamed.
pub fn stage_image(f: &mut FlFile<'_>) -> Result<usize, &'static str> {
    let mut hdr = [0u8; 96];
    let mut off = 0usize;
    while off < 96 {
        let n = f.read(&mut hdr[off..]).map_err(|_| "header read")?;
        if n == 0 {
            return Err("header short");
        }
        off += n;
    }
    if &hdr[0..9] != b"App1_Main" {
        return Err("magic");
    }
    if u32::from_le_bytes(hdr[0x54..0x58].try_into().unwrap()) != 0 {
        return Err("control");
    }
    let plen = u32::from_le_bytes(hdr[0x44..0x48].try_into().unwrap()) as usize;
    if plen < 64 || plen > MAX_PAYLOAD {
        return Err("length");
    }
    let pcrc = u32::from_le_bytes(hdr[0x50..0x54].try_into().unwrap());

    let mut crc = Crc32::new();
    let mut chunk = [0u8; 4096];
    let mut total = 0usize;
    while total < plen {
        crate::time::wd_pet(); // 4 KiB/chunk leg can run seconds: pet
        let want = chunk.len().min(plen - total);
        let n = f.read(&mut chunk[..want]).map_err(|_| "payload read")?;
        if n == 0 {
            return Err("payload short");
        }
        // SAFETY: STG..STG+MAX_PAYLOAD is a reserved-no-load band
        // (module docs); `total + n <= plen <= MAX_PAYLOAD`.
        unsafe {
            let p = (STG + total) as *mut u8;
            for i in 0..n {
                core::ptr::write_volatile(p.add(i), chunk[i]);
            }
        }
        crc.update(&chunk[..n]);
        total += n;
    }
    if crc.finish() != pcrc {
        return Err("crc");
    }
    Ok(total)
}

/// ITCM-resident relocate + handoff (DIVERGING). Mirrors mc-101-boot
/// `handoff_to_target`: mask interrupts, kill SysTick, clear every
/// NVIC enable and pending, BASEPRI 0; copy the staged payload over
/// the live image from ITCM; load the new MSP + entry; enable
/// interrupts and branch. The copy runs from ITCM because the
/// destination is the SDRAM band this call's caller lives in.
///
/// # Safety
/// Requires `len` bytes of a verified image staged at [`STG`] and
/// that all console/SD activity is quiesced (the caller replies and
/// settles first; the SD guard is dropped).
#[link_section = ".itcm"]
pub unsafe fn relocate_and_jump(len: usize) -> ! {
    core::arch::asm!("cpsid i", "dsb", "isb", options(nomem, nostack));
    // SysTick off (CTRL + VAL), matching loader time::deinit.
    core::ptr::write_volatile(0xE000_E010 as *mut u32, 0);
    core::ptr::write_volatile(0xE000_E014 as *mut u32, 0);
    // NVIC clear-enable: every IRQ disabled + pending cleared
    // (loader writes ICER0/1 = 0xFFFF_FFFF; ICER2 for IRQs 64..95).
    core::ptr::write_volatile(0xE000_E180 as *mut u32, 0xFFFF_FFFF);
    core::ptr::write_volatile(0xE000_E184 as *mut u32, 0xFFFF_FFFF);
    core::ptr::write_volatile(0xE000_E188 as *mut u32, 0xFFFF_FFFF);

    let nw = len / 4;
    for i in 0..nw {
        let v = core::ptr::read_volatile((STG + i * 4) as *const u32);
        core::ptr::write_volatile((DST + i * 4) as *mut u32, v);
    }
    for i in nw * 4..len {
        let v = core::ptr::read_volatile((STG + i) as *const u8);
        core::ptr::write_volatile((DST + i) as *mut u8, v);
    }
    core::arch::asm!("dsb", "isb", options(nomem, nostack));

    // Loader entry law (`handoff_to_target`): the payload base IS the
    // entry function (`entry = (CORE0_SDRAM_BASE | 1)` called as a
    // plain Thumb fn) -- payload offset 0 is `.text.entry` CODE (the
    // image's entry stub), NOT a vector table (vectors live in ITCM
    // via `.itcm`). Reading [DST]/[DST+4] as SP/PC jumps to garbage
    // (first self-reload attempt hung exactly there). MSP: the app's
    // initial stack (vector[0] = 0x0105_0800); the loader hands off
    // on its own stack, so the entry stub relies on a sane SP.
    core::arch::asm!(
        "msr basepri, {zero}",
        "cpsie i",
        "msr msp, {sp}",
        "isb",
        "bx {entry}",
        zero = in(reg) 0u32,
        sp = in(reg) 0x0105_0800u32,
        entry = in(reg) (DST | 1) as u32,
        options(nomem, nostack, noreturn),
    );
}

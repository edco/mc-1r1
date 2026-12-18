//! WET-1458 Phase-2c v3: Core1 registry + tasking module.
//!
//! Session-5 law bank (WET1458_RUN_REPORT.md): every isolated
//! direct-MMIO tasking leg is inert (V19-V34); the vendor tasking
//! SET is issued per frame by the Core1 engine task (owner re-issue;
//! `0x310` reads `0xF0xx_xxxx` idle at steady state = the scan HW
//! reclaims non-owner writes). This module is the mc1r1 owner task:
//! it materializes the vendor registry shape (SLOTREC/OBJTBL arena,
//! mc-107-capture `registry_decoded` law), publishes the production
//! PRG layout at boot (relay program word 0, seg 42 base word 16,
//! WET slot word 0x5000 - V33-certified words), and re-issues the
//! tasking SET every 1 ms tick riding the scan-pin owner-publish
//! machinery (connect/rail/sys-flag as pins; masks + pair page +
//! arena stamp as direct owner writes).
//!
//! Laws encoded (each proven on silicon this campaign):
//! - connect encode `ref<<28 | mode<<24 | adrs` (SetExeMode
//!   0x0112D9BC gates mirrored in `main::scanpin_gate`);
//! - task-mask arm `(PRIO_ON<<28) | (cur & 0x7F) | task_bit`
//!   (V10/V16 arm law; WET = DSP5 E6 bit5, master = task2 bit2);
//! - pair flags = cell page {0x60+2i} = 0x0002 x19 (V17/V20 s8.4;
//!   bank-0 mirror = `dt0_raw + cell*4`, harness cell law);
//! - chainA descriptors {0x4020+0x700i, cnt 0x700} (SLOTREC table,
//!   Session-5), WET slot descriptor adrs 0xA000;
//! - sys flag `0x2700_7FFF` dual-write (DspFlagOrStore law) - the
//!   0x004 pin already dual-writes (scanpin_publish);
//! - lane-6 rail `0x3200_0144` mode2 adrs 324 (m5 PROVEN: one-shot
//!   burst per write; the pin sustains it per wave);
//! - PRG window law: `0x4180_0000 + chan*0x1_8000` writes land in
//!   the lane PRG (Session-5 alias law) - `DspDriver::load_microcode*`
//!   keeps that window.

use mc1r1_shared::dspprobe::dsp_hw_map;
use mc1r1_shared::ipc::dsb;
use mc1r1_shared::mmio;

use crate::dsp_gen_seg1458 as gen;
use crate::dsp_runtime::DspDriver;

/// WET consumer lane and the scan-master lane.
pub const WET_CHAN: u8 = 5;
pub const DSPM_CHAN: u8 = 6;

/// Connect word for the WET lane: ref3, mode0, adrs 0 - the boot
/// walk re-executes PRG word 0 per frame (s15/V26 frame law), and
/// word 0 carries the certified relay program.
pub const CONNECT_WET: u32 = 0x3000_0000;
/// Lane-6 task rail: mode2, adrs 324 (PROVEN burst rail, m5 law).
pub const RAIL_DSPM: u32 = 0x3200_0144;
/// Global DSP sys flag (boot value, owner-owned via the 0x004 pin).
pub const SYS_FLAG: u32 = 0x2700_7FFF;
/// WET lane task mask: vendor prio 2 enable + DSP5 E6 bit5.
pub const MASK_WET: u32 = (2 << 28) | 0x20;
/// Scan-master task mask: vendor prio 2 enable + task2 bit2.
pub const MASK_DSPM: u32 = (2 << 28) | 0x04;

/// Registry arena base in shared SARAM: peek-visible (Core0 window
/// 0x2008_0000..0x2008_C000), clear of the mc1r1 control cells
/// (0x2008_00xx-0x2008_20xx) and the vendor kernel-shadow block
/// (0x2008_5B80.., ground-truth capture region).
pub const ARENA_BASE: usize = 0x2008_8000;
pub const ARENA_OBJTBL: usize = ARENA_BASE;
pub const ARENA_SLOTREC: usize = ARENA_BASE + 0x0400;
pub const ARENA_CHAINC: usize = ARENA_BASE + 0x0A00;
pub const ARENA_STAMP: usize = ARENA_BASE + 0x0F00;
/// Vendor strides/counts (registry_decoded capture law).
pub const N_SLOTS: usize = 19;
pub const SLOTREC_STRIDE: usize = 0x48;
pub const OBJTBL_STRIDE: usize = 0x14;
pub const WET_SLOT_IDX: usize = 14;
pub const SLOT_ADRS0: u32 = 0x4020;
pub const SLOT_STRIDE: u32 = 0x700;
pub const SLOT_CNT: u32 = 0x700;
pub const CHAINB_STRIDE: u32 = 0x160;
pub const CHAINB_CNT: u32 = 0x160;
/// WET slot descriptor: seg-1458 production slot adrs.
pub const WET_SLOT_ADRS: u32 = 0xA000;
/// Pair flag page: bank-0 cells {0x60 + 2i}, value 0x0002 (s8.4).
pub const PAIR_PAGE_CELL: u32 = 0x0060;
pub const PAIR_VALUE: u32 = 0x0002;
/// Engine-object stamp ("MC1R"): replaces the vendor vtable pointer
/// (0x612BF964) with a mc1r1-identifying marker at the same slot.
pub const OBJ_STAMP: u32 = 0x4D43_3152;

/// The production PRG layout word bases (u32 words; adrs = 2*word).
pub const WORD_RELAY: usize = 0;
pub const WORD_FX_BASE: usize = 16;
pub const WORD_WET_SLOT: usize = 0x5000;

/// Owner-side tasking state (no allocation; boot + 1 ms tick only).
pub struct WetTasking {
    installed: bool,
    ticks: u32,
}

impl WetTasking {
    pub const fn new() -> Self {
        Self {
            installed: false,
            ticks: 0,
        }
    }

    /// Scan-pin entries to register at boot (published every wave by
    /// the owner-publish loop; gates in `main::scanpin_gate`).
    pub const fn pins(&self) -> [(u8, u16, u32); 3] {
        [
            (WET_CHAN, 0x310, CONNECT_WET),
            (DSPM_CHAN, 0x310, RAIL_DSPM),
            (DSPM_CHAN, 0x004, SYS_FLAG),
        ]
    }

    /// Boot install: production PRG layout on the WET lane + pair
    /// page + registry arena. Mirrors the `DspLoad` bring-up order
    /// (sys flag, halt, chan maps, pairs, run) chunked for the boot
    /// stack. Never spins; pure MMIO/SRAM writes.
    pub fn boot_install(&mut self, dsp: &mut DspDriver) {
        const CHUNK: usize = 64;
        let Some(hw) = dsp_hw_map(WET_CHAN) else {
            return;
        };
        unsafe {
            dsp.cold_boot_init();
            mmio::reg_write(0x4110_0004, SYS_FLAG);
            mmio::reg_write(hw.ctl_run, 0x2000_0000); // halt lane
            dsb();
            crate::audio_poc::init_dsp_chan_maps(WET_CHAN);
            self.write_prg_chunked(&gen::SEG1458_FX_MICROCODE, WORD_RELAY);
            self.write_prg_chunked(&gen::SEG42_MICROCODE, WORD_FX_BASE);
            self.write_prg_chunked(&gen::SEG1458_SLOT_MICROCODE, WORD_WET_SLOT);
            self.write_pair_page();
            self.write_arena();
            dsb();
            mmio::reg_write(hw.ctl_run, 0x3000_0000); // run lane
            dsb();
        }
        self.installed = true;
    }

    /// True once boot install completed (module armed).
    pub const fn installed(&self) -> bool {
        self.installed
    }

    /// Per-frame owner re-issue of the tasking SET (rides the 1 ms
    /// tick; the connect/rail/sys-flag legs ride the scan-pin
    /// publish loop registered from `pins()`).
    pub fn tick_1ms(&mut self) {
        if !self.installed {
            return;
        }
        let (Some(wet), Some(mst)) = (dsp_hw_map(WET_CHAN), dsp_hw_map(DSPM_CHAN)) else {
            return;
        };
        unsafe {
            mmio::reg_write(wet.ctl_base + 0x318, MASK_WET);
            mmio::reg_write(mst.ctl_base + 0x318, MASK_DSPM);
            self.write_pair_page();
            self.ticks = self.ticks.wrapping_add(1);
            mmio::reg_write(ARENA_STAMP, self.ticks);
            dsb();
        }
    }

    /// Write `mc` as u32 PRG words starting at u32 word `base`, via
    /// the AUTHORITATIVE vendor window `DSP_HW_MAPS[chan].prg_base`
    /// (Session-5 alias law: the legacy 0x4180+chan*0x18000 window
    /// write-aliases only at some offsets and self-reads DT cells;
    /// V33 certified 0x4196 publishes).
    unsafe fn write_prg_chunked(&self, mc: &[u16], base: usize) {
        let Some(hw) = dsp_hw_map(WET_CHAN) else {
            return;
        };
        let total = mc.len() / 2;
        let mut off = 0usize;
        while off < total {
            let w = mc[(off + 0) * 2] as u32;
            let v = mc[(off + 0) * 2 + 1] as u32;
            mmio::reg_write(hw.prg_base + (base + off) * 4, (w << 16) | v);
            off += 1;
        }
    }

    /// Pair flag page: bank-0 mirror law (`dt0_raw + cell*4`).
    unsafe fn write_pair_page(&self) {
        let Some(hw) = dsp_hw_map(WET_CHAN) else {
            return;
        };
        for i in 0..N_SLOTS as u32 {
            mmio::reg_write(
                hw.dt0_raw + ((PAIR_PAGE_CELL + 2 * i) as usize) * 4,
                PAIR_VALUE,
            );
        }
    }

    /// Materialize the SLOTREC/OBJTBL arena (vendor strides; chainA
    /// descriptors per the {0x4020+0x700i, 0x700} law; WET slot 14 =
    /// adrs 0xA000, len 1316 hw; chainC entry table = capture
    /// descriptors; engine-object stamp).
    unsafe fn write_arena(&self) {
        for i in 0..N_SLOTS {
            let rec = ARENA_SLOTREC + SLOTREC_STRIDE * i;
            let (adrs, cnt) = if i == WET_SLOT_IDX {
                (WET_SLOT_ADRS, gen::SEG1458_SLOT_LEN as u32)
            } else {
                (
                    SLOT_ADRS0 + SLOT_STRIDE * i as u32,
                    SLOT_CNT,
                )
            };
            mmio::reg_write(rec, 4); // SLOTREC type = 4
            mmio::reg_write(rec + 0x04, adrs); // chainA adrs descriptor
            mmio::reg_write(rec + 0x08, cnt);
            mmio::reg_write(rec + 0x0C, CHAINB_STRIDE * i as u32); // chainB
            mmio::reg_write(rec + 0x10, CHAINB_CNT);
            mmio::reg_write(rec + 0x14, (ARENA_CHAINC + 0x18 * i) as u32); // chainC ptr
            mmio::reg_write(rec + 0x18, 0);
            mmio::reg_write(rec + 0x1C, 1); // slot flags (armed)
            let obj = ARENA_OBJTBL + OBJTBL_STRIDE * i;
            mmio::reg_write(obj, OBJ_STAMP);
            mmio::reg_write(obj + 0x04, ARENA_CHAINC as u32); // shared block ptr
            mmio::reg_write(obj + 0x08, rec as u32); // SLOTREC entry ptr
            mmio::reg_write(obj + 0x0C, 0);
            mmio::reg_write(obj + 0x10, obj as u32); // self ptr
        }
        // chainC descriptor table (capture law: {ptr, cnt} x6).
        let chainc: [u32; 12] = [
            0, 259, 0, 259, 0xB000, 1024, 0x320, 1024, 0x320, 50, 0, 100,
        ];
        for (i, v) in chainc.iter().enumerate() {
            mmio::reg_write(ARENA_CHAINC + i * 4, *v);
        }
    }
}

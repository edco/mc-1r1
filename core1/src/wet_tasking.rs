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

/// Connect word for the WET lane: ref3, mode0, adrs = the WET slot
/// dispatch adrs 0xA220 (= body word 0x5110; slot-14 grid law,
/// Session 8b: dispatch adrs = seg adrs 0xA000 + 0x220). V34 adrs
/// law: the adrs field survives and the program executes per wave
/// (mode0-adrs0 = proven inert). v5.3 test: dispatch WET directly
/// (BASE adrs 0x10 kept the graph alive - dt1 floats - but WET out
/// stayed zero = the scheduler never SET lane 5 to the slot adrs).
pub const CONNECT_WET: u32 = 0x3000_A220;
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
/// Per-core build tag (telemetry; inert owner-owned SRAM, NOT a
/// scheduler control register and clear of the engine live-status
/// words `+0x310/+0x318/+0x31C` and the read-replicated tick words):
/// `ARENA_CORE1_SHA` = magic "MC1R" (0x4D43_3152),
/// `ARENA_CORE1_SHA + 4` = packed short-sha word (28-bit hex value,
/// `shared::console::sha32_pack`; 0 = non-hex stamp, e.g. `nogit`).
/// Written ONCE at boot install, next to the ARENA_STAMP liveness
/// writes; Core0's console `ver` peeks it live (never baked) and the
/// harness can `peek 20088f04 3` directly. Layout law: +0x0F00 =
/// stamp, +0x0F08 = dsl result cell (probe KEEPERS), so this tag
/// pair lives at +0x0F04/+0x0F0C.
pub const ARENA_CORE1_SHA: usize = ARENA_BASE + 0x0F04;
pub const ARENA_CORE1_SHA32: usize = ARENA_BASE + 0x0F0C;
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

// ---- DspList service (v5.2, decoded from vendor 0x0112C0E0
// `DSP_listed_memcpy` / 0x0112C20A kick / 0x0112C4F4 flush /
// 0x0112D46C ack; cells match the sram.rs law set + the live
// ground-truth capture: ctl=0x8001, event=0x0112C27D) ----
/// Entry table base (w0=dst, w1=src, w2=data, w3=len|flags; stride
/// 0x10, 32 entries max, chunks <= 0xFFF words).
pub const DSL_TABLE: usize = 0x200A_78A4;
pub const DSL_DATA: usize = 0x200A_78B4;
pub const DSL_EVENT: usize = 0x2008_5B84;
pub const DSL_COUNT: usize = 0x2008_5B8C;
pub const DSL_CTL: usize = 0x2008_5B90;
pub const DSL_STATE: usize = 0x2008_5B94;
pub const DSL_ACK: usize = 0x2008_5B9C;
pub const DSL_MB: usize = 0x4003_1120;
pub const DSL_CTL_VALUE: u32 = 0x8001;
pub const DSL_EVENT_TAG: u32 = 0x0112_C27D;
/// Staging workspace for program bodies (free SDRAM).
pub const STAGE42: usize = 0x6130_0000;
pub const STAGE1458: usize = 0x6130_8000;
/// v7 straddle: eDSL body staging for the slot-15 placement
/// (window word 0x5490 = adrs 0xA920; eDSL executes from word 0).
pub const STAGE_EDSL: usize = 0x6131_0000;
/// v3.1 BISECT gate (Session 6): the live-lane SET legs - connect/
/// rail/sys-flag pins + mask writes + pair page - are OFF while the
/// PRG-view fix (dual-window write) is witnessed against the green
/// v1 law. Flip to true to re-arm the full SET, one leg per run.
/// v4: ON - the registry replay (vendor seg 3 + captured registry at
/// vendor addresses) is the scheduler context the SET rides on.
pub const TICK_SET_LEGS: bool = true;
/// Engine-object stamp ("MC1R"): replaces the vendor vtable pointer
/// (0x612BF964) with a mc1r1-identifying marker at the same slot.
pub const OBJ_STAMP: u32 = 0x4D43_3152;
/// Vendor-replay boot gate cell (CONSOLE-POKEABLE law: Core0 poke
/// allowlist = SRAM0/SDRAM 0x6000_0000..0x602C_C000/ITCM0/BMC/PPB -
/// SARAM 0x2008 is peek-only). Lives at the far tail of Core0's
/// SDRAM_RW linker region (link.x: 0x6010_0000+0x1CC000), thousands
/// of KB past Core0's .bss, Core1-readable. Poke 0x5652_3001
/// ("VR01") before `reboot` to boot with the lane-6 seg-3 scheduler
/// + registry replay; poke 0 to restore the plain mc1r1 scan-body
/// boot. Gates the replay because replacing the lane-6 boot scan
/// body may cut the capture/plan machinery the harness gates ride.
pub const ARENA_CMD: usize = 0x602C_BFFC;
pub const VENDOR_BOOT_MAGIC: u32 = 0x5652_3001;
/// v6 Phase-1b: MAGIC+1 = eDSL swap boot - same vendor graph boot
/// (seg 3 + registry + BASE), but the slot-14 body = the certified
/// eDSL WET (`SEG1458_FX_MICROCODE`, entry word 0) and the connect
/// adrs = 0xA000 (word 0x5000) per the per-build entry law.
pub const VENDOR_BOOT_EDSL: u32 = 0x5652_3002;
/// v7 STRADDLE: vendor body in slot 14 (connect 0xA220) AND the
/// eDSL body in slot 15 (window word 0x5490 = adrs 0xA920, pair
/// flag cell 0x7E armed by the pair page) - both bodies in ONE
/// graph, so per-boot timing noise is common-mode and cancels in
/// the vendor-vs-eDSL footprint comparison.
pub const VENDOR_BOOT_STRADDLE: u32 = 0x5652_3003;
/// v7.5 PHASE-1b NORMALIZED straddle: the vendor body in slot 14
/// is the cond-NEUTRALIZED image (PROG1458_NEUT_WORDS, harness
/// V37 law) so BOTH bodies store unconditionally per wave, and
/// the vendor-vs-eDSL footprints are comparable on the signal-
/// moving surface (raw vendor stores nothing: cond never true).
pub const VENDOR_BOOT_NEUT: u32 = 0x5652_3004;
/// v7.10 FEED-INJECT (Session 15): normalized straddle PLUS the boot-time
/// gate-seed SUPPRESSION that leaves dt1 0x110 UNOWNED so the CONSOLE CAM
/// feed wins the aperture. The graph FX engine is OFF on this boot (boot
/// gate seed suppressed), so dt1 0x110 is unowned = console IEEE CAM pokes
/// stick (sentinel FFFFFFFF survived 20/20 peeks) and the body prologue
/// copy (dt1 0x110 -> dt0 0x0300/1, DSP-side winner law) carries the feed
/// into BOTH bodies' spliced loads. The original v7.10 per-tick firmware
/// injector (`ARENA_FEED` -> dt1 0x110) is REMOVED as inert
/// (WET1458_RUN_REPORT.md §1110-1113: the 1 kHz mmio write is killed by the
/// PRG-aperture hijack law; the console CAM aperture is the winner feed
/// path, driven by `fxdrive`'s `h.poke`).
pub const VENDOR_BOOT_FEED: u32 = 0x5652_3005;
/// Historical host feed-word aperture (console-POKEABLE, inside the Core0
/// poke allowlist 0x6000_0000..0x602C_C000): native dt value
/// (0x1000_0000 = +1.0 grid). Kept for the console contract; the live feed
/// is the dt1 CAM aperture `fxdrive` pokes directly (the firmware injector
/// that read this word is inert, see VENDOR_BOOT_FEED).
pub const ARENA_FEED: usize = ARENA_CMD - 4;

/// The production PRG layout word bases (u32 words; adrs = 2*word).
/// v3.1 PLACEMENT LAW: the legacy executor window is ONE address
/// space - the vendor layout (base program at word 16) OVERLAPS a
/// 641-word relay at word 0 (16 < 641), which is why the V33 vendor
/// stack publish and the v3/v3.1 installs went inert: seg 42 at
/// word 16 punched through the relay body. The live layout keeps
/// the spaces disjoint: relay at word 0 (the boot-armed dispatch
/// law, V27-green on v1), seg 42 at legacy word 7168 (past the
/// relay, inside the 0x6000-word stride), WET slot at word 0x5000
/// (past the stride: lands in the vendor view, V33-certified).
pub const WORD_RELAY: usize = 0;
pub const WORD_FX_BASE: usize = 7168;
pub const WORD_WET_SLOT: usize = 0x5000;

/// Owner-side tasking state (no allocation; boot + 1 ms tick only).
pub struct WetTasking {
    installed: bool,
    ticks: u32,
    /// v5.3: number of listed-memcpy spans queued at boot (program
    /// placements kept resident by the tick keeper).
    nspans: usize,
    /// v5.3 SHADOW HEADS: the FIRST-READ readback of each span's
    /// first resident PRG word (measured AFTER our copy). PRG words
    /// read back in a form that differs from the staged word
    /// (write 0x3604FF01 reads 0x3604FF75), so the keeper compares
    /// dst readback vs this shadow, never vs the stage.
    want: [u32; 8],
    /// v7.3 CADENCE phase: on straddle boots the WET connect flips
    /// the slot dispatch adrs (0xA220 vendor slot 14 <-> 0xA920
    /// eDSL slot 15) on each consumption edge.
    cad_phase: bool,
}

impl WetTasking {
    pub const fn new() -> Self {
        Self {
            installed: false,
            ticks: 0,
            nspans: 0,
            want: [0; 8],
            cad_phase: false,
        }
    }

    /// Scan-pin entries to register at boot (published every wave by
    /// the owner-publish loop; gates in `main::scanpin_gate`).
    ///
    /// v3.1 BISECT (Session 6): legs gated by `TICK_SET_LEGS`. The
    /// v3 rail pin (per-wave `0x3200_0144`) bursts INTO the lane-6
    /// boot scheduler code page every wave - prime suspect for
    /// killing the boot-armed frame dispatch that made the v1
    /// witness (V27-B) go green. Disabled entries carry reg_off
    /// 0xFFFF, rejected by `scanpin_gate`, so they never register.
    pub const fn pins(&self) -> [(u8, u16, u32); 3] {
        if TICK_SET_LEGS {
            [
                (WET_CHAN, 0x310, CONNECT_WET),
                (DSPM_CHAN, 0x310, RAIL_DSPM),
                (DSPM_CHAN, 0x004, SYS_FLAG),
            ]
        } else {
            [(0, 0xFFFF, 0); 3]
        }
    }

    /// Runtime-gated pins (v4): the SET pins (rail burst into lane 6
    /// in particular) only make sense - and are only safe - on a
    /// vendor-replay boot (ARENA_CMD marker). Plain mc1r1 boots keep
    /// the scan-body lane 6 untouched.
    ///
    /// v5.3 RAIL LAW (measured): the per-wave `0x3200_0144` burst IS
    /// how seg 3 runs (scan-type: one execution burst from adrs 324
    /// per wave, m5). Dropping the rail pin (v5.3 test) left the
    /// lane-6 rail UNCONSUMED (ctl6 = 0xF000_0000) = seg 3 inert -
    /// restored. The live/static boundary is NOT per-boot bistable:
    /// the graph came alive minutes into the SAME boot (feed
    /// streaming after ~40 s) = scheduler settle on the minute
    /// scale; witnesses must sample the full boot timeline.
    pub fn pins_live(&self) -> [(u8, u16, u32); 3] {
        // v7.1 CONSUMPTION-LOCK law: the scanpin loop republishes
        // pins UNCONDITIONALLY at frame rate - free-running vs the
        // DSP's wave consumption on an independent clock = a per-boot
        // phase race that seeds the whole graph distribution
        // (measured: boot-to-boot CAM population diffs ~= the
        // vendor-vs-eDSL swap delta). The pins are now pinned ONCE in
        // boot_install and re-armed ONLY on observed consumption in
        // tick_1ms (`gated_rearm`), so no scanpin registration here.
        [(0, 0xFFFF, 0); 3]
    }

    /// Boot install: production PRG layout on the WET lane + seg 3
    /// vendor scheduler on the lane-6 boot page (V34 recipe) +
    /// verbatim registry replay at vendor addresses + pair page +
    /// synthetic arena (liveness stamp). Mirrors the `DspLoad`
    /// bring-up order (sys flag, halt, chan maps, program, run).
    /// Never spins; pure MMIO/SRAM/SDRAM writes.
    pub fn boot_install(&mut self, dsp: &mut DspDriver) {
        let Some(hw) = dsp_hw_map(WET_CHAN) else {
            return;
        };
        unsafe {
            dsp.cold_boot_init();
            mmio::reg_write(0x4110_0004, SYS_FLAG);
            mmio::reg_write(hw.ctl_run, 0x2000_0000); // halt lane
            dsb();
            crate::audio_poc::init_dsp_chan_maps(WET_CHAN);
            self.nop_fill(WET_CHAN);
            self.write_prg(WET_CHAN, &gen::SEG1458_FX_MICROCODE, WORD_RELAY);
            self.write_prg(WET_CHAN, &gen::SEG42_MICROCODE, WORD_FX_BASE);
            self.write_prg(WET_CHAN, &gen::SEG1458_SLOT_MICROCODE, WORD_WET_SLOT);
            // Vendor replay (console-armed, see ARENA_CMD): lane-6
            // seg 3 boot page + captured registry at vendor addresses.
            if Self::vendor_boot_armed() {
                // v7 WIPE EXPERIMENT (falsified, kept as law):
                // zeroing the dt banks at boot did NOT collapse the
                // boot-to-boot population distribution - and it
                // starved the graph (live cells 66->32, eDSL 79->20:
                // banks carry graph-loaded coefficients/state).
                // The distribution is live scheduler timing with an
                // INCOMPLETE graph (loader fetches garbage from the
                // missing vendor workspace), not reboot residue.
                // Wipe removed; determinism leg = full vendor
                // sdram1 workspace (v8).
                // Lane 6 boot page = vendor scheduler body (V34):
                // halt, NOP-fill, seg 3 at word 0.
                if let Some(mst) = dsp_hw_map(DSPM_CHAN) {
                    mmio::reg_write(mst.ctl_run, 0x2000_0000);
                    dsb();
                    self.nop_fill(DSPM_CHAN);
                    self.write_prg(DSPM_CHAN, &gen::SEG3_MICROCODE, 0);
                }
                // Registry replay (mc-107-capture verbatim, vendor
                // addresses): CLUSTER/SLOTREC in SDRAM, OBJTBL in
                // SRAM, kernel-shadow words in Core0 SARAM.
                self.replay(&gen::CLUSTER_WORDS, gen::CLUSTER_ADRS);
                self.replay(&gen::SLOTREC_WORDS, gen::SLOTREC_ADRS);
                self.replay(&gen::OBJT_WORDS, gen::OBJT_ADRS);
                for (a, v) in gen::KSHDW_WORDS {
                    mmio::reg_write(a, v);
                }
                // v5: vendor workspace slices (engine vtable
                // neighborhood) so the registry pointer chain
                // resolves to vendor objects, not residue.
                for (vma, words) in gen::VENDOR_SLICES {
                    self.replay(words, vma);
                }
            }
            if TICK_SET_LEGS && Self::vendor_boot_armed() {
                self.write_pair_page();
            }
            self.write_arena();
            dsb();
            if Self::vendor_boot_armed() {
                if let Some(mst) = dsp_hw_map(DSPM_CHAN) {
                    mmio::reg_write(mst.ctl_run, 0x3000_0000); // seg 3 runs
                }
                // Settle: let seg 3's boot walk (its own loader pass)
                // complete before we place programs - v5.2 boot showed
                // the boot walk overwriting earlier placements.
                for _ in 0..500_000u32 {
                    dsb();
                }
                // v5.2 listed-memcpy service, ARM-executed: stage the
                // vendor bodies, queue the lane-5 placements (adrs
                // law: seg42 adrs 32 = byte 0x40, seg1458 adrs 0xA000
                // = byte 0x14000) in BOTH views, copy, doorbell.
                // Result cell (peek-visible): 0xA301 acked, 0xA300 timeout.
                let legacy = crate::dsp_runtime::DSP_PRG_BASE
                    + (WET_CHAN as usize) * crate::dsp_runtime::DSP_PRG_STRIDE;
                self.replay(&gen::PROG42_WORDS, STAGE42);
                // v6 Phase-1b: slot body = vendor seg 1458 (VR01)
                // or the certified eDSL WET build (VR02, packed
                // halfwords -> staged words; executes from word 0).
                let edsl = Self::edsl_boot_armed();
                let slot_words: usize;
                if edsl {
                    Self::stage_prg(STAGE1458, &gen::SEG1458_FX_MICROCODE);
                    slot_words = gen::SEG1458_FX_MICROCODE.len() / 2;
                } else if unsafe { mmio::reg_read(ARENA_CMD) } == VENDOR_BOOT_NEUT {
                    // v7.5 Phase-1b: normalized vendor body (cond
                    // store bundle -> unconditional stores, V37 law).
                    self.replay(&gen::PROG1458_NEUT_WORDS, STAGE1458);
                    slot_words = gen::PROG1458_NEUT_WORDS.len();
                } else {
                    self.replay(&gen::PROG1458_WORDS, STAGE1458);
                    slot_words = gen::PROG1458_WORDS.len();
                }
                let mut n = 0usize;
                n = self.dsplist_queue(hw.prg_base + 0x40, STAGE42, gen::PROG42_WORDS.len(), n);
                n = self.dsplist_queue(legacy + 0x40, STAGE42, gen::PROG42_WORDS.len(), n);
                n = self.dsplist_queue(hw.prg_base + 0x5000 * 4, STAGE1458, slot_words, n);
                n = self.dsplist_queue(legacy + 0x5000 * 4, STAGE1458, slot_words, n);
                // v7 STRADDLE: the eDSL body joins slot 15 (window
                // word 0x5490, disjoint below-slot 14 top; 641 words
                // < 0x380 window) - vendor slot 14 + eDSL slot 15
                // execute in ONE graph (pair flag cell 0x7E is armed
                // by the pair page); per-boot timing noise becomes
                // common-mode between the two bodies.
                if Self::straddle_armed() {
                    Self::stage_prg(STAGE_EDSL, &gen::SEG1458_FX_MICROCODE);
                    let n5 = gen::SEG1458_FX_MICROCODE.len() / 2;
                    n = self.dsplist_queue(hw.prg_base + 0x5490 * 4, STAGE_EDSL, n5, n);
                    n = self.dsplist_queue(legacy + 0x5490 * 4, STAGE_EDSL, n5, n);
                }
                self.dsplist_copy(n);
                let acked = self.dsplist_kick(n);
                self.nspans = n;
                mmio::reg_write(ARENA_BASE + 0x0F08, if acked { 0xA301 } else { 0xA300 });
            }
            if Self::vendor_boot_armed() {
                // v7.1: pin connect + rail ONCE (v6 entry law for
                // the connect word); the tick's `gated_rearm` keeps
                // them armed from consumption edges only.
                mmio::reg_write(hw.ctl_base + 0x310, Self::connect_wet());
                if let Some(mst) = dsp_hw_map(DSPM_CHAN) {
                    mmio::reg_write(mst.ctl_base + 0x310, RAIL_DSPM);
                }
            }
            // v7.2d: feed-gate cells written BEFORE lane release
            // (lane running = dt1 pool wipes post-run writes:
            // gate read 0/75 samples when written after ctl_run).
            // Gate dt1 0x1F0 = 1.0; cond-flag source 0x1F4 = 0x100
            // (bit 8 = `cond 0,15,8`, V37 harness law); plain
            // boots write 0 (feed = mix-zero = today's behaviour).
            // v7.4 law: NO other boot dt seeds - dt0 pool init
            // zeroes boot writes too (dt0 0x103 seed read back
            // -0.0/0.0 at runtime) = dt cell values can only be
            // produced by lane programs (program dt0 writes land:
            // busout 105/106), never seeded by ARM.
            mmio::reg_write(hw.dt1_raw + 0x110 * 4,
                            if Self::vendor_boot_armed()
                                && !Self::feed_inject_armed()
                            { 0x3F80_0000 } else { 0 });
            mmio::reg_write(hw.ctl_run, 0x3000_0000); // run lane 5
            dsb();
        }
self.installed = true;
    }

    /// True when the console-armed vendor-replay marker is set
    /// (ARENA_CMD, survives `reboot`; boot never writes it). v6:
    /// both vendor (MAGIC) and eDSL-swap (MAGIC+1) boots.
    pub unsafe fn vendor_boot_armed() -> bool {
        let v = mmio::reg_read(ARENA_CMD);
        v == VENDOR_BOOT_MAGIC || v == VENDOR_BOOT_EDSL
            || v == VENDOR_BOOT_STRADDLE || v == VENDOR_BOOT_NEUT
            || v == VENDOR_BOOT_FEED
    }

    /// True on the v6 Phase-1b eDSL-swap boot (slot body = our eDSL
    /// WET build, connect adrs 0xA000 = body word 0).
    pub unsafe fn edsl_boot_armed() -> bool {
        mmio::reg_read(ARENA_CMD) == VENDOR_BOOT_EDSL
    }

    /// True on the v7 straddle boots (vendor body slot 14 + eDSL
    /// body slot 15 in ONE graph; VR04 = the vendor body is the
    /// cond-neutralized normalized image, v7.5 Phase-1b).
    pub unsafe fn straddle_armed() -> bool {
        let v = mmio::reg_read(ARENA_CMD);
        v == VENDOR_BOOT_STRADDLE || v == VENDOR_BOOT_NEUT || v == VENDOR_BOOT_FEED
    }

    /// v7.10: the FEED-INJECT boot (normalized straddle + tick
    /// injector of `ARENA_FEED` into dt1 0x110, see VENDOR_BOOT_FEED).
    pub unsafe fn feed_inject_armed() -> bool {
        mmio::reg_read(ARENA_CMD) == VENDOR_BOOT_FEED
    }

    /// v6: the lane-5 connect word follows the body's entry law:
    /// vendor slot body = slot dispatch adrs 0xA220 (body + 0x220
    /// header law); eDSL build executes from word 0 = adrs 0xA000.
    pub const CONNECT_WET_EDSL: u32 = 0x3000_A000;
    /// v7.3 CADENCE: slot-15 dispatch adrs (grid law 0x4020 +
    /// 0x700*15 = 0xA920 = window word 0x5490, the straddle eDSL
    /// placement). The scheduler pair walk does NOT service pairs
    /// it did not register itself (V14 law; measured v7.2f straddle
    /// boot: s15 head resident 111/111, pair15 band graph-consumed,
    /// ctl5 frozen 0xF000_A220, wet_out 0/111 = slot 15 never SET).
    /// The consumption-locked connect re-arm IS our SET mechanism,
    /// so `cadence_rearm` flips adrs 0xA220 <-> 0xA920 per
    /// consumption edge = per-wave SET cadence for both bodies.
    pub const CONNECT_EDSL15: u32 = 0x3000_A920;

    pub unsafe fn connect_wet() -> u32 {
        if Self::edsl_boot_armed() {
            Self::CONNECT_WET_EDSL
        } else {
            CONNECT_WET
        }
    }

    /// True once boot install completed (module armed).
    pub const fn installed(&self) -> bool {
        self.installed
    }

    /// Per-frame owner re-issue of the tasking SET (rides the 1 ms
    /// tick; the connect/rail/sys-flag legs ride the scan-pin
    /// publish loop registered from `pins()`).
    ///
    /// v3.1 BISECT: masks + pair page gated OFF (Session-6 live
    /// verify: both words are scan-OWNED - reclaimed to 0x49 / cells
    /// rewritten - so the writes are inert at best, and lane-5 DT0
    /// cell traffic is a live-lane variable the green v1 witness
    /// never had). The stamp (inert SRAM) stays on: liveness witness.
    pub fn tick_1ms(&mut self) {
        if !self.installed {
            return;
        }
        if TICK_SET_LEGS && unsafe { Self::vendor_boot_armed() } {
            let (Some(wet), Some(mst)) = (dsp_hw_map(WET_CHAN), dsp_hw_map(DSPM_CHAN)) else {
                return;
            };
            unsafe {
                // v7.1 CONSUMPTION-LOCK re-arm: rewrite a tasking
                // word ONLY when the cell no longer holds it (the
                // scheduler's consumed 0xF000_xxxx form or its own
                // drift state). Free-running unconditional publishes
                // raced consumption on the independent DSP clock =
                // per-boot dispatch phase = the graph distribution.
                self.cadence_rearm(wet.ctl_base + 0x310);
                self.gated_rearm(mst.ctl_base + 0x310, RAIL_DSPM);
                self.gated_rearm(wet.ctl_base + 0x318, MASK_WET);
                self.gated_rearm(mst.ctl_base + 0x318, MASK_DSPM);
                self.gated_pair_page();
                // v7.10 FEED-INJECT tick injector: REMOVED (housekeeping,
                // 2026-12-20). The 1 kHz mmio write to the dt1_raw gate
                // cell is INERT at runtime - WET1458_RUN_REPORT.md
                // §1110-1113/§1159-1161 measured it (injector wrote feed
                // 0x10000000, ticks alive 2002/2 s via ARENA_STAMP, gate
                // cell stayed 0 = PRG-aperture hijack law). The WINNER
                // feed aperture is the CONSOLE CAM poke that `fxdrive`
                // drives directly (harness `h.poke(in_addr, s)`); the
                // body prologue copy (dt1 0x110 -> dt0 0x0300/1) carries
                // it into BOTH bodies' spliced loads. The boot-time gate
                // seed suppression in `boot_install` (graph FX off =
                // dt1 0x110 unowned) is UNCHANGED and is what makes
                // VR05 feed-inject work; only the per-tick write was dead.
                // `feed_inject_armed()` stays (used by boot_install).
                // v5.3 PLACEMENT KEEPER: seg 3's loader pass races our
                // placements (Session 8b nondeterminism - graph live in
                // one boot, static in the next). Head-probe each queued
                // span every tick; full re-copy only on mismatch.
                self.place_keep();
            }
        }
        self.ticks = self.ticks.wrapping_add(1);
        unsafe {
            mmio::reg_write(ARENA_STAMP, self.ticks);
        }
    }

    /// Write `mc` as u32 PRG words starting at u32 word `base` into
    /// BOTH windows (v3.1 law): the legacy executor window
    /// `0x4180_0000 + chan*0x18000` - the address space the boot-armed
    /// dispatch reads (V27-A + v1 program law) - AND the vendor view
    /// `DSP_HW_MAPS[chan].prg_base` (self-read-certified, V33 law).
    unsafe fn write_prg(&self, chan: u8, mc: &[u16], base: usize) {
        let Some(hw) = dsp_hw_map(chan) else {
            return;
        };
        let legacy = crate::dsp_runtime::DSP_PRG_BASE
            + (chan as usize) * crate::dsp_runtime::DSP_PRG_STRIDE;
        let total = mc.len() / 2;
        let mut off = 0usize;
        while off < total {
            let w = mc[(off + 0) * 2] as u32;
            let v = mc[(off + 0) * 2 + 1] as u32;
            mmio::reg_write(legacy + (base + off) * 4, (w << 16) | v);
            mmio::reg_write(hw.prg_base + (base + off) * 4, (w << 16) | v);
            off += 1;
        }
        dsb();
    }

    /// NOP-fill law (dspload bring-up, production): fill the executor
    /// stride window and the vendor view with 0x0001_0001 so the
    /// per-wave walk survives past program tails (v3 zero windows =
    /// static walk, v3.2 cert).
    unsafe fn nop_fill(&self, chan: u8) {
        let Some(hw) = dsp_hw_map(chan) else {
            return;
        };
        let legacy = crate::dsp_runtime::DSP_PRG_BASE
            + (chan as usize) * crate::dsp_runtime::DSP_PRG_STRIDE;
        for w in 0..(crate::dsp_runtime::DSP_PRG_STRIDE / 4) {
            mmio::reg_write(legacy + w * 4, 0x0001_0001);
        }
        // v5.3: fill the FULL vendor view (the slot grid walks live
        // at words 0x5110+ - filling only 4096 words left the walk
        // path zeroed = NOP-fill law).
        for w in 0..(crate::dsp_runtime::DSP_PRG_STRIDE / 4) {
            mmio::reg_write(hw.prg_base + w * 4, 0x0001_0001);
        }
        dsb();
    }

    /// Write a captured word block verbatim at `adrs` (registry replay).
    unsafe fn replay(&self, words: &[u32], adrs: usize) {
        for (i, w) in words.iter().enumerate() {
            mmio::reg_write(adrs + i * 4, *w);
        }
        dsb();
    }

    /// Stage a halfword microcode program as packed u32 words
    /// (v6 eDSL body -> SDRAM staging for the listed-memcpy span).
    unsafe fn stage_prg(stage: usize, mc: &[u16]) {
        let total = mc.len() / 2;
        for i in 0..total {
            mmio::reg_write(
                stage + i * 4,
                ((mc[i * 2] as u32) << 16) | (mc[i * 2 + 1] as u32),
            );
        }
        dsb();
    }

    /// Queue a `DSP_listed_memcpy` span (vendor FUN_0112c0e0 law:
    /// chunks of <=0xFFF words, entries {dst, src, data, len|0x4000000},
    /// data = DSL_DATA + idx*4, count cell = entries used). Returns
    /// the new entry count.
    unsafe fn dsplist_queue(&self, mut dst: usize, mut src: usize, nwords: usize, count: usize) -> usize {
        let mut idx = count;
        let mut left = nwords;
        while left > 0 {
            let chunk = 0xFFF.min(left);
            mmio::reg_write(DSL_TABLE + idx * 0x10, dst as u32);
            mmio::reg_write(DSL_TABLE + idx * 0x10 + 4, src as u32);
            mmio::reg_write(DSL_TABLE + idx * 0x10 + 8, (DSL_DATA + idx * 4) as u32);
            mmio::reg_write(
                DSL_TABLE + idx * 0x10 + 0x0C,
                (mmio::reg_read(DSL_TABLE + idx * 0x10 + 0x0C) & 0x7FFF_F000)
                    | (chunk as u32 & 0xFFF)
                    | 0x0400_0000,
            );
            dst += chunk * 4;
            src += chunk * 4;
            left -= chunk;
            idx += 1;
        }
        mmio::reg_write(DSL_COUNT, idx as u32);
        idx
    }

    /// Kick + service + ack (vendor FUN_0112c20a/0x0112c4f4 law:
    /// last entry src |= 0x8000_0000, head entry words + ctl to the
    /// mailbox, state 1->2, spin ack bit2 (bounded - never hangs the
    /// boot), clear, state 0). Returns true on ack.
    unsafe fn dsplist_kick(&self, count: usize) -> bool {
        if count == 0 {
            return false;
        }
        mmio::reg_write(DSL_CTL, DSL_CTL_VALUE);
        mmio::reg_write(DSL_EVENT, DSL_EVENT_TAG);
        let last = (count - 1) * 0x10;
        mmio::reg_write(DSL_TABLE + last, 0);
        mmio::reg_write(DSL_TABLE + last + 4, mmio::reg_read(DSL_TABLE + last + 4) | 0x8000_0000);
        for (i, off) in [0usize, 4, 8, 0x0C].iter().enumerate() {
            mmio::reg_write(DSL_MB + i * 4, mmio::reg_read(DSL_TABLE + *off));
        }
        mmio::reg_write(DSL_MB + 0x10, DSL_CTL_VALUE);
        mmio::reg_write(DSL_STATE, 2);
        dsb();
        for _ in 0..200_000 {
            if mmio::reg_read(DSL_ACK) & 4 != 0 {
                break;
            }
        }
        let acked = mmio::reg_read(DSL_ACK) & 4 != 0;
        mmio::reg_write(DSL_ACK, mmio::reg_read(DSL_ACK) & !4);
        mmio::reg_write(DSL_STATE, 0);
        dsb();
        acked
    }

    /// Execute the queued span copies ARM-side (the listed memcpy
    /// worker: the ARM owns bus writes to the lane PRG windows; the
    /// mailbox kick then notifies the DSP engine the programs are
    /// resident). dst 0 entries (kick-flagged) are skipped.
    unsafe fn dsplist_copy(&self, count: usize) {
        for i in 0..count {
            let dst = mmio::reg_read(DSL_TABLE + i * 0x10) as usize;
            let src = (mmio::reg_read(DSL_TABLE + i * 0x10 + 4) & 0x7FFF_FFFF) as usize;
            let n = (mmio::reg_read(DSL_TABLE + i * 0x10 + 0x0C) & 0xFFF) as usize;
            if dst == 0 || src == 0 {
                continue;
            }
            for w in 0..n {
                mmio::reg_write(dst + w * 4, mmio::reg_read(src + w * 4));
            }
        }
        dsb();
    }

    /// Head-probe each queued span (first word) and re-copy the full
    /// span only when the resident readback differs from the shadow
    /// captured after the last copy (seg 3's loader pass rewriting
    /// program heads). Self-calibrating: PRG writes read back in a
    /// lane form that differs from the staged word (0x3604FF01 reads
    /// 0x3604FF75), so the stage is never the comparison base -
    /// comparing against it keeps a re-copy storm (9.3K words/ms)
    /// that rewrites the live program under the running lane
    /// (measured v5.3 first run: graph went static).
    unsafe fn place_keep(&mut self) {
        for i in 0..self.nspans.min(self.want.len()) {
            let dst = mmio::reg_read(DSL_TABLE + i * 0x10) as usize;
            let src = (mmio::reg_read(DSL_TABLE + i * 0x10 + 4) & 0x7FFF_FFFF) as usize;
            if dst == 0 || src == 0 {
                continue;
            }
            let head = mmio::reg_read(dst);
            if self.want[i] == 0 || head == self.want[i] {
                self.want[i] = head;
                continue;
            }
            let n = (mmio::reg_read(DSL_TABLE + i * 0x10 + 0x0C) & 0xFFF) as usize;
            for w in 0..n {
                mmio::reg_write(dst + w * 4, mmio::reg_read(src + w * 4));
            }
            dsb();
            self.want[i] = mmio::reg_read(dst);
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

    /// v7.1: re-arm one tasking word only on a consumption edge
    /// (readback differs from the pin: consumed F-form, scheduler
    /// drift, or graph overwrite). Landed in the post-consumption
    /// window of each wave = phase-locked dispatch, unlike the
    /// free-running frame-rate publish.
    unsafe fn gated_rearm(&self, addr: usize, pin: u32) {
        if mmio::reg_read(addr) != pin {
            mmio::reg_write(addr, pin);
        }
    }

    /// v7.3 CADENCE: the WET connect leg with the slot-15 flip.
    /// Non-straddle boots: plain consumption-locked re-arm (v7.1).
    /// Straddle boots: on each consumption edge, flip the dispatch
    /// adrs 0xA220 (vendor slot 14) <-> 0xA920 (eDSL slot 15) =
    /// pair-flag-style per-wave SET cadence driving BOTH bodies
    /// (the eDSL build is linear - its 0x200A/B output store is
    /// PRE its frame-yield tail - so dispatching slot 15 writes
    /// the wet_out witness; slot-15 dispatch is unreachable via
    /// the scheduler pair walk, V14 law).
    unsafe fn cadence_rearm(&mut self, addr: usize) {
        if !Self::straddle_armed() {
            self.gated_rearm(addr, Self::connect_wet());
            return;
        }
        let pin = if self.cad_phase {
            Self::CONNECT_EDSL15
        } else {
            CONNECT_WET
        };
        if mmio::reg_read(addr) != pin {
            self.cad_phase = !self.cad_phase;
            mmio::reg_write(addr, if self.cad_phase {
                Self::CONNECT_EDSL15
            } else {
                CONNECT_WET
            });
        }
    }

    /// v7.1: pair page with the same consumption-edge gate (the
    /// graph writes audio values into these cells = the consumed
    /// form; re-arm = re-dispatch arming for the next wave).
    unsafe fn gated_pair_page(&self) {
        let Some(hw) = dsp_hw_map(WET_CHAN) else {
            return;
        };
        for i in 0..N_SLOTS as u32 {
            let a = hw.dt0_raw + ((PAIR_PAGE_CELL + 2 * i) as usize) * 4;
            if mmio::reg_read(a) != PAIR_VALUE {
                mmio::reg_write(a, PAIR_VALUE);
            }
        }
    }

    /// v7 (law, unwired): zeroing a lane's dt0/dt1 data-bank
    /// windows at boot = the "cold boot" experiment. Falsified:
    /// soft-reboot bank residue is NOT the boot-distribution cause,
    /// and the wipe starves the graph (banks carry graph-loaded
    /// coefficients/state: live cells 66->32 vendor, 79->20 eDSL).
    /// Kept for the law; not called.
    #[allow(dead_code)]
    unsafe fn wipe_banks(&self, chan: u8) {
        let Some(hw) = dsp_hw_map(chan) else {
            return;
        };
        for w in 0..0x800usize {
            mmio::reg_write(hw.dt0_raw + w * 4, 0);
            mmio::reg_write(hw.dt1_raw + w * 4, 0);
        }
        dsb();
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
        // Per-core build tag (telemetry, inert SRAM): Core 1 stamps
        // its OWN git sha (MC1R1_CORE1_GIT_SHA from core1/build.rs,
        // refreshed on every Core1 rebuild) so the Core0 console `ver`
        // and the harness can pin Core 1 without Core 0 ever baking
        // it (PORTING-LOG.md eef92f4). Non-hex stamps (`nogit`)
        // publish magic + sha32 0.
        mmio::reg_write(ARENA_CORE1_SHA, mc1r1_shared::console::CORE1_SHA_MAGIC);
        mmio::reg_write(
            ARENA_CORE1_SHA32,
            mc1r1_shared::console::sha32_pack(env!("MC1R1_CORE1_GIT_SHA")).unwrap_or(0),
        );
    }
}

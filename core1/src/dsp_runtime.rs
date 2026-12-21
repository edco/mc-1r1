//! Task 4.1 — Multi-DSP Runtime Harness (`DSP0`..`DSP5`) for Core 1.
//!
//! Provides `DspDriver` wrapping the Ghidra-verified `0x10_0000`-strided
//! `dram_io1` / `dram_io2` program windows, `ENVn` ramped coefficient slots
//! (`0x414A_0000`), `DPCn` IEEE-754 float banks (`0x4112_0000`), per-channel
//! page control (`0x4110_4200 + chan * 0x1000`), and program RAM
//! (`0x4180_0000 + chan * 0x18000`).

use mc1r1_shared::ipc::dsb;
use mc1r1_shared::mmio::{
    self,
    dram_io::{
        build_env_ctl, dpc_ieee_addr, env_slot_addr, page_ctl_reg, DRAM_IO1_BASE, DRAM_IO2_BASE,
        DRAM_IO_CHAN_STRIDE, NUM_DSP_CHANS,
    },
};

/// Base of DSP0..5 instruction program RAM (`0x4180_0000 + chan * 0x18000`).
pub const DSP_PRG_BASE: usize = 0x4180_0000;
pub const DSP_PRG_STRIDE: usize = 0x1_8000;

/// Base of DSP0..5 control blocks (`0x4110_4000 + chan * 0x1000`).
pub const DSP_CTL_BASE: usize = 0x4110_4000;
pub const DSP_CTL_STRIDE: usize = 0x1000;

/// Global DSP enable register (`0x4110_0004`, `0x2700_7FFF` enables DSP0..5).
pub const DSP_SYS_ENABLE: usize = 0x4110_0004;

/// Multi-DSP hardware driver for Core 1.
pub struct DspDriver {
    pub initialized: bool,
}

impl DspDriver {
    pub const fn new() -> Self {
        Self { initialized: false }
    }

    /// Cold-boot initialization of the audio crossbar, DAC, and BMC DSP0..5.
    pub unsafe fn cold_boot_init(&mut self) -> bool {
        if self.initialized {
            return true;
        }
        let ok = crate::audio_poc::init_audio_and_dsp();
        self.initialized = true;
        ok
    }

    /// Write microcode instruction words into DSP `chan` (`0..6`) program RAM.
    pub unsafe fn load_microcode(&self, chan: u8, words: &[u32]) {
        if chan >= NUM_DSP_CHANS {
            return;
        }
        let base = DSP_PRG_BASE + (chan as usize) * DSP_PRG_STRIDE;
        for (i, &w) in words.iter().enumerate() {
            mmio::reg_write(base + i * 4, w);
        }
        dsb();
    }

    /// Like `load_microcode`, writing from u32 program word offset `word_off`
    /// (manifest `word_offset / 2` convention).
    pub unsafe fn load_microcode_at(&self, chan: u8, word_off: usize, words: &[u32]) {
        if chan >= NUM_DSP_CHANS {
            return;
        }
        let base = DSP_PRG_BASE + (chan as usize) * DSP_PRG_STRIDE;
        for (i, &w) in words.iter().enumerate() {
            mmio::reg_write(base + (word_off + i) * 4, w);
        }
        dsb();
    }

    /// Start or stop a DSP channel (`0x4110_4310 + chan * 0x1000`).
    pub unsafe fn set_chan_run(&self, chan: u8, run: bool) {
        if chan >= NUM_DSP_CHANS {
            return;
        }
        let ctl = DSP_CTL_BASE + (chan as usize) * DSP_CTL_STRIDE + 0x310;
        mmio::reg_write(ctl, if run { 0x3000_0000 } else { 0 });
        dsb();
    }

    /// Retarget the 4-halfword dispatch trampoline at `prg_base[0..2]` to jump
    /// straight to `entry_hw` (`>= 4`, `< MAX_SEG_HALFWORDS`) inside a packed
    /// multi-entry `[0x001F, 0x0001]` DSP image without reloading PRG RAM.
    ///
    /// Silicon-verified on DSP5 (`2026-12-21`): `[0x0B03, 0x0090, entry_hw - 3, 0x0001]`
    /// jumps from PC=0 directly to `prg_hw = entry_hw`; each non-terminal section
    /// halts with `f7 r7, r0` (`0x0A02, 0xFF70`) before `[0x001F, 0x0001]`.
    pub unsafe fn select_entry_hw(&self, chan: u8, entry_hw: u16) -> bool {
        let Some(hw) = mc1r1_shared::dspprobe::dsp_hw_map(chan) else {
            return false;
        };
        let entry = entry_hw as usize;
        if entry < 4 || entry >= mc1r1_shared::dspprobe::MAX_SEG_HALFWORDS {
            return false;
        }
        let rel = (entry_hw - 3) as u32;
        mmio::reg_write(hw.prg_base, 0x0B03_0090);
        mmio::reg_write(hw.prg_base + 4, (rel << 16) | 0x0001);
        dsb();
        true
    }

    /// Write `dram_io1` (`prog_idx == 0`) or `dram_io2` (`prog_idx == 1`) program words
    /// using the verified `0x10_0000` per-channel stride.
    pub unsafe fn write_dram_io_prog(
        &self,
        chan: u8,
        prog_idx: u8,
        word_offset: usize,
        words: &[u32],
    ) {
        if chan >= NUM_DSP_CHANS {
            return;
        }
        let base = if prog_idx == 0 {
            DRAM_IO1_BASE
        } else {
            DRAM_IO2_BASE
        } + (chan as usize) * DRAM_IO_CHAN_STRIDE;
        for (i, &w) in words.iter().enumerate() {
            mmio::reg_write(base + (word_offset + i) * 4, w);
        }
        dsb();
    }

    /// Select the active `dram_io` page on DSP `chan` (`0..6`).
    pub unsafe fn set_dram_io_page(&self, chan: u8, page: u8) {
        if let Some(reg) = page_ctl_reg(chan) {
            mmio::reg_write(reg, (page as u32) & 0xF);
            dsb();
        }
    }

    /// Trigger a `dram_io` page swap on DSP `chan` (`0..6`).
    pub unsafe fn trigger_dram_io_page(&self, chan: u8, page: u8) {
        if let Some(reg) = page_ctl_reg(chan) {
            mmio::reg_write(reg, 0x8000_0000 | ((page as u32) & 0xF));
            dsb();
        }
    }

    /// Write an IEEE-754 float coefficient through an `ENVn` ramp slot
    /// (`WriteDspCoefFloatWithEnv` `0x0110_82C8`).
    pub unsafe fn write_coef_env(
        &self,
        chan: u8,
        env: u8,
        slot: u8,
        bank: u8,
        tc_idx: u8,
        val: f32,
    ) {
        if let Some(addr) = env_slot_addr(chan, env, slot) {
            mmio::reg_write(addr, val.to_bits());
            mmio::reg_write(addr + 4, build_env_ctl(tc_idx, slot, bank));
            dsb();
        }
    }

    /// Write an immediate (non-ramped, `tc_idx = 0`) coefficient through `ENVn`.
    pub unsafe fn write_coef_immediate(&self, chan: u8, env: u8, slot: u8, bank: u8, val: f32) {
        self.write_coef_env(chan, env, slot, bank, 0, val);
    }

    /// Halt an active `ENVn` ramp (`StopDspCoefEnv`).
    pub unsafe fn stop_coef_env(&self, chan: u8, env: u8, slot: u8) {
        if let Some(addr) = env_slot_addr(chan, env, slot) {
            mmio::reg_write(addr + 4, 0);
            dsb();
        }
    }

    /// Write an IEEE-754 float directly to `DPCn` (`0x4112_0000 + chan * 0x1000 + word * 4`).
    pub unsafe fn write_dpc(&self, chan: u8, word: u16, val: f32) {
        if let Some(addr) = dpc_ieee_addr(chan, word) {
            mmio::reg_write(addr, val.to_bits());
            dsb();
        }
    }
}

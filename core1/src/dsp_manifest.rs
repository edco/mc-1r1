//! Task G9.2 — Core 1 Manifest-Driven DSP Program Loader & Verify Guard.

use crate::dsp_runtime::{DspDriver, DSP_PRG_BASE, DSP_PRG_STRIDE};
use mc1r1_shared::dsp_prog::{DspProgEntry, HotSwapManager};
use mc1r1_shared::mmio::{self, dram_io::NUM_DSP_CHANS};

pub struct DspManifestLoader {
    pub swap: HotSwapManager,
}

impl DspManifestLoader {
    pub const fn new() -> Self {
        Self {
            swap: HotSwapManager::new(),
        }
    }

    /// Pack 16-bit microcode halfwords into 32-bit `PRGn` words (high halfword first),
    /// write to DSP `chan`, and read back to verify (`aDSP VerifyProg()`).
    pub unsafe fn load_and_verify(
        &mut self,
        dsp: &DspDriver,
        entry: &DspProgEntry,
        halfwords: &[u16],
    ) -> bool {
        if entry.chan >= NUM_DSP_CHANS {
            return false;
        }
        dsp.set_chan_run(entry.chan, false);

        let base = DSP_PRG_BASE + (entry.chan as usize) * DSP_PRG_STRIDE;
        let word_off = (entry.word_offset as usize) / 2;
        let pairs = (halfwords.len() + 1) / 2;
        for i in 0..pairs {
            let hi = halfwords[i * 2] as u32;
            let lo = halfwords.get(i * 2 + 1).copied().unwrap_or(0x0001) as u32;
            let packed = (hi << 16) | lo;
            mmio::reg_write(base + (word_off + i) * 4, packed);
        }

        // Readback verify (`VerifyProg`)
        let mut ok = true;
        for i in 0..pairs {
            let hi = halfwords[i * 2] as u32;
            let lo = halfwords.get(i * 2 + 1).copied().unwrap_or(0x0001) as u32;
            let expected = (hi << 16) | lo;
            if mmio::reg_read(base + (word_off + i) * 4) != expected {
                ok = false;
                break;
            }
        }

        if ok {
            self.swap.active_prog_id[entry.chan as usize] = entry.id;
            dsp.set_chan_run(entry.chan, true);
        } else {
            self.swap.verify_failures += 1;
        }
        ok
    }
}

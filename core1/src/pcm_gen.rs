//! Task 4.2 / G8.3 — Core 1 Hardware PCM Wave Generator Driver (`0x4118_4000`..`0x411C_C000`).
//!
//! Register layout verified from `App1_Main_decrypted.bin`:
//! - `PatchDspProgLaneWrite` (`0x0110_A106`): `idx = 0x1FC + lane`
//!   - Param/Env lane (`0x411C_C000 + idx * 0x20`): `+0x04 = pitch_4_28`,
//!     `+0x0C = 0x8001_FC00`, `+0x10 = gain_q31`, `+0x18 = aux`, `+0x1C = 0x1000_0000`.
//!   - Mail/Wave-Bus lane (`0x4118_4000 + idx * 0x20`): `+0x00 = ctrl | 0x800`,
//!     `+0x04 = start_addr`, `+0x08 = loop_start`, `+0x0C = end_addr`, `+0x1C = 0x1000_0000`.
//!   - Status/Trigger lane (`0x411C_0000 + idx * 4`): `0x8400_0000` triggers;
//!     kill sets bit 24 (`| 0x0100_0000`) and updates decay `(w & 0xFF81_FFFF) + 0x0040_0000`.
//!
//! Validates every `PcmVoiceDesc` via `osc_math::validate_pcm_desc` before touching
//! the PCM Voice Triad, preventing the `0x4110_00E4` hardware latch.

use mc1r1_shared::ipc::dsb;
use mc1r1_shared::mmio::{
    self,
    dsp_lanes::{mail_lane, param_lane, STATUS_LANE_BASE},
};
use mc1r1_shared::osc_math::{validate_pcm_desc, OscError, PcmVoiceDesc, MAX_PCM_LANES};

/// Base hardware lane index in `PatchDspProgLaneWrite` (`0x1FC + lane`).
pub const PCM_LANE_BASE_IDX: usize = 0x1FC;

/// Hardware PCM Wave Generator driver for Core 1.
pub struct PcmGenDriver;

impl PcmGenDriver {
    #[inline]
    const fn hw_idx(lane: u16) -> usize {
        PCM_LANE_BASE_IDX + (lane as usize)
    }

    /// Start a validated PCM voice on its hardware lane (`0..128`).
    pub unsafe fn trigger_voice(desc: &PcmVoiceDesc) -> Result<(), OscError> {
        validate_pcm_desc(desc)?;
        let idx = Self::hw_idx(desc.lane);
        let param = param_lane(idx);
        let mail = mail_lane(idx);
        let status = STATUS_LANE_BASE + idx * 4;

        let cur = mmio::reg_read(status);
        if (cur & 0x8000_0000) != 0 {
            mmio::reg_write(status, cur & 0x7FFF_FFFF);
        }

        // Param/Env lane (`0x411C_C000 + idx * 0x20`)
        let gain_q31 = ((desc.gain_l.max(desc.gain_r).clamp(0.0, 1.0)) * 2_147_483_647.0) as u32;
        mmio::reg_write(param + 0x00, 0);
        mmio::reg_write(param + 0x04, desc.pitch_4_28);
        mmio::reg_write(param + 0x08, 0);
        mmio::reg_write(param + 0x0C, 0x8001_FC00);
        mmio::reg_write(param + 0x10, gain_q31);
        mmio::reg_write(param + 0x14, 0);
        mmio::reg_write(param + 0x18, 0);
        mmio::reg_write(param + 0x1C, 0x1000_0000);

        // Mail/Wave-Bus lane (`0x4118_4000 + idx * 0x20`)
        mmio::reg_write(mail + 0x00, (desc.loop_mode as u32) | 0x800);
        mmio::reg_write(mail + 0x04, desc.start_addr);
        mmio::reg_write(mail + 0x08, desc.loop_start);
        mmio::reg_write(mail + 0x0C, desc.end_addr);
        mmio::reg_write(mail + 0x10, 0);
        mmio::reg_write(mail + 0x14, 0);
        mmio::reg_write(mail + 0x18, 0);
        mmio::reg_write(mail + 0x1C, 0x1000_0000);

        // Trigger valid + gate (`0x8400_0000`)
        mmio::reg_write(status, 0x8400_0000);
        dsb();
        Ok(())
    }

    /// Update the 4.28 pitch increment of an active PCM lane without retriggering.
    pub unsafe fn set_pitch_4_28(lane: u16, pitch_4_28: u32) {
        if lane >= MAX_PCM_LANES {
            return;
        }
        let param = param_lane(Self::hw_idx(lane));
        mmio::reg_write(param + 0x04, pitch_4_28.max(1));
        dsb();
    }

    /// Arm graceful fast-decay kill on a PCM lane (`PatchDspProgLaneWrite`).
    pub unsafe fn release_lane(lane: u16) {
        if lane >= MAX_PCM_LANES {
            return;
        }
        let status = STATUS_LANE_BASE + Self::hw_idx(lane) * 4;
        let cur = mmio::reg_read(status);
        if (cur & 0x8000_0000) != 0 {
            let w = (cur | 0x0100_0000) & 0xFF81_FFFF;
            mmio::reg_write(status, w.wrapping_add(0x0040_0000));
            dsb();
        }
    }

    /// Poll whether the hardware PCM lane still reports live (`0x8000_0000` in status cell).
    pub unsafe fn is_lane_live(lane: u16) -> bool {
        if lane >= MAX_PCM_LANES {
            return false;
        }
        let status = STATUS_LANE_BASE + Self::hw_idx(lane) * 4;
        (mmio::reg_read(status) & 0x8000_0000) != 0
    }
}

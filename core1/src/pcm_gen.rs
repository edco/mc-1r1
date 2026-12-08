//! Task 4.2 — Core 1 Hardware PCM Wave Generator Driver (`0x4118_4000`..`0x411C_C000`).
//!
//! Validates every `PcmVoiceDesc` via `osc_math::validate_pcm_desc` before touching
//! the PCM Voice Triad, preventing the `0x4110_00E4` hardware latch.

use mc1r1_shared::ipc::dsb;
use mc1r1_shared::mmio::{
    self,
    dsp_lanes::{
        is_kill_arm, mail_lane, param_lane, status_live_cell, ACK_BIT, LANE_RELEASE_OFF,
        MAIL_MSG_OFF,
    },
};
use mc1r1_shared::osc_math::{validate_pcm_desc, OscError, PcmVoiceDesc, MAX_PCM_LANES};

/// Hardware PCM Wave Generator driver for Core 1.
pub struct PcmGenDriver;

impl PcmGenDriver {
    /// Start a validated PCM voice on its hardware lane (`0..128`).
    pub unsafe fn trigger_voice(desc: &PcmVoiceDesc) -> Result<(), OscError> {
        validate_pcm_desc(desc)?;
        let lane = desc.lane as usize;
        let mail = mail_lane(lane);
        let param = param_lane(lane);

        // Program start/loop/end/pitch in the mail/param lane triad.
        mmio::reg_write(mail + 0x04, desc.start_addr);
        mmio::reg_write(mail + 0x0C, desc.loop_start);
        mmio::reg_write(mail + 0x10, desc.end_addr);
        mmio::reg_write(mail + 0x14, desc.pitch_4_28);
        mmio::reg_write(mail + 0x18, desc.gain_l.to_bits());
        mmio::reg_write(mail + 0x1C, desc.gain_r.to_bits());
        mmio::reg_write(param, (desc.loop_mode as u32) | (1 << 31));
        dsb();
        Ok(())
    }

    /// Update the 4.28 pitch increment of an active PCM lane without retriggering.
    pub unsafe fn set_pitch_4_28(lane: u16, pitch_4_28: u32) {
        if lane >= MAX_PCM_LANES {
            return;
        }
        mmio::reg_write(mail_lane(lane as usize) + 0x14, pitch_4_28.max(1));
        dsb();
    }

    /// Arm graceful release/kill on a PCM lane (`SlotRelease` at mail `+0x1FC`).
    pub unsafe fn release_lane(lane: u16) {
        if lane >= MAX_PCM_LANES {
            return;
        }
        let idx = lane as usize;
        let param = param_lane(idx);
        let tag = mmio::reg_read(param);
        if is_kill_arm(tag) {
            mmio::reg_write(param + MAIL_MSG_OFF, ACK_BIT);
        }
        mmio::reg_write(mail_lane(idx) + LANE_RELEASE_OFF, 1);
        dsb();
    }

    /// Poll whether the hardware PCM lane still reports live (`0x8000_0000` in status cell).
    pub unsafe fn is_lane_live(lane: u16) -> bool {
        if lane >= MAX_PCM_LANES {
            return false;
        }
        (mmio::reg_read(status_live_cell(lane as usize)) & 0x8000_0000) != 0
    }
}

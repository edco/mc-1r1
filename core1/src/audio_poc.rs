//! Stage 5a/5b Clean-Room Audio & BMC DSP Bring-Up PoC (Core 1).
//!
//! Brings up:
//! 1. Core 1 audio crossbar / pinmux (`shared::mmio::audio_router`, `Core1BootModeSvc`).
//! 2. BMC DSP system block (`0x4110_0000`, `Core1DevRegSetup` + `Core1CfgBlkStore`) and
//!    DSP4 (`0x4110_8000`, program RAM `0x4186_0000`, DPC4 IEEE-float bank `0x4112_4000`,
//!    IOMD0 DAC output `6020`/`6021` -> `0x4113_C080`/`84`).
//! 3. A 71-halfword clean-room sawtooth microcode assembled with `external/roland-plugout-reveng/asm`
//!    and verified in `dspref.py`, controlled live from Core 0 via `C0Cmd::SetTestTone`.
//!
//! Note: `sdram1.bin 0x6101_B596` (`C1CodecInitSeq`, TI TLV320AIC3104 @ I2C1 `0x30`) has zero
//! callers in `idm1.bin` or `sdram1.bin` (dead eval-board code); the MC-101 DAC runs directly
//! off the BMC I2S/DAC bus configured by `BMC_SETUP_WRITES`/`BMC_INIT_WRITES` + `0x4005_4028 |= 0x80`.

use mc1r1_shared::ipc::dsb;
use mc1r1_shared::mmio::{
    self,
    audio_router::{
        bitband_alias, BMC_INIT_WRITES, BMC_SETUP_WRITES, WAVE1_CLEAR_BITS, WAVE1_WRITES,
        WAVE2_ENABLE_BITS, WAVE2_WRITES,
    },
};

/// BMC DSP system control block (`0x4110_0000`).
const DSP_SYS: usize = 0x4110_0000;
/// DSP4 control block (`0x4110_8000` — owns `IOMD0` `6000..60BF`, including DAC `6020`/`6021`).
const DSP4_CTL: usize = 0x4110_8000;
/// DSP4 program memory (`0x4186_0000` / `0x4188_0000` alias).
const DSP4_PRG_BASE: usize = 0x4186_0000;
/// DSP4 Bank 5 / DPC4 IEEE-754 float window (`0x4112_4000`).
const DPC4_IEEE: usize = 0x4112_4000;

/// Clean-room 4-voice polyphonic sawtooth oscillator (239 halfwords = 478 bytes),
/// assembled from `mc-1r1/dsp/poly4_saw.s` with `external/roland-plugout-reveng/asm/asm.py`.
/// - `DPC4[A000 + 2*v]` (`0x4112_4000 + 8*v`) = voice `v` phase step (`2.0 * freq_hz / 44_100.0`)
/// - `DPC4[A001 + 2*v]` (`0x4112_4004 + 8*v`) = voice `v` gain (`0.0` = mute, `0.0..=0.25`)
/// - `DT40[2*v + 1] -> [2*v]` (`0x4180_0000+`) = voice `v` phase accumulator in `[-1.0, +1.0)`
/// - Sums all 4 voices and drives `IOMD0[6020]/[6021]` (`0x4113_C080`/`84`, stereo DAC L/R)
const SAW_MICROCODE: [u16; 239] = [
    0x0A02, 0xFF70, 0x0904, 0x0070, 0x0000, 0x0000, 0x0904, 0x5070, 0x0000, 0x0000, 0x0904, 0x6070,
    0x3000, 0x0000, 0x0C03, 0x1FE0, 0x0001, 0x0C03, 0x3FE0, 0xA000, 0x0C03, 0x4FE0, 0xA001, 0x0902,
    0x1CC1, 0x0904, 0x2C70, 0xB000, 0x0000, 0x0A02, 0xA485, 0x0904, 0x24B0, 0x7000, 0x0000, 0x0A02,
    0xA086, 0x0904, 0x24B0, 0x7000, 0x0000, 0x0A02, 0xA086, 0x0904, 0x24B0, 0x7000, 0x0000, 0x0A02,
    0xA086, 0x0904, 0x24B0, 0x7000, 0x0000, 0x0A02, 0xA086, 0x0904, 0x24B0, 0x4200, 0x0000, 0x0902,
    0x1E81, 0x0C03, 0x9FE0, 0x0000, 0x0902, 0x2444, 0x0902, 0x0C80, 0x0C03, 0x1FE0, 0x0003, 0x0C03,
    0x3FE0, 0xA002, 0x0C03, 0x4FE0, 0xA003, 0x0902, 0x1CC1, 0x0904, 0x2C70, 0xB000, 0x0000, 0x0A02,
    0xA485, 0x0904, 0x24B0, 0x7000, 0x0000, 0x0A02, 0xA086, 0x0904, 0x24B0, 0x7000, 0x0000, 0x0A02,
    0xA086, 0x0904, 0x24B0, 0x7000, 0x0000, 0x0A02, 0xA086, 0x0904, 0x24B0, 0x7000, 0x0000, 0x0A02,
    0xA086, 0x0904, 0x24B0, 0x4200, 0x0000, 0x0902, 0x1E81, 0x0C03, 0x9FE0, 0x0002, 0x0902, 0x2444,
    0x0902, 0x0C80, 0x0C03, 0x1FE0, 0x0005, 0x0C03, 0x3FE0, 0xA004, 0x0C03, 0x4FE0, 0xA005, 0x0902,
    0x1CC1, 0x0904, 0x2C70, 0xB000, 0x0000, 0x0A02, 0xA485, 0x0904, 0x24B0, 0x7000, 0x0000, 0x0A02,
    0xA086, 0x0904, 0x24B0, 0x7000, 0x0000, 0x0A02, 0xA086, 0x0904, 0x24B0, 0x7000, 0x0000, 0x0A02,
    0xA086, 0x0904, 0x24B0, 0x7000, 0x0000, 0x0A02, 0xA086, 0x0904, 0x24B0, 0x4200, 0x0000, 0x0902,
    0x1E81, 0x0C03, 0x9FE0, 0x0004, 0x0902, 0x2444, 0x0902, 0x0C80, 0x0C03, 0x1FE0, 0x0007, 0x0C03,
    0x3FE0, 0xA006, 0x0C03, 0x4FE0, 0xA007, 0x0902, 0x1CC1, 0x0904, 0x2C70, 0xB000, 0x0000, 0x0A02,
    0xA485, 0x0904, 0x24B0, 0x7000, 0x0000, 0x0A02, 0xA086, 0x0904, 0x24B0, 0x7000, 0x0000, 0x0A02,
    0xA086, 0x0904, 0x24B0, 0x7000, 0x0000, 0x0A02, 0xA086, 0x0904, 0x24B0, 0x7000, 0x0000, 0x0A02,
    0xA086, 0x0904, 0x24B0, 0x4200, 0x0000, 0x0902, 0x1E81, 0x0C03, 0x9FE0, 0x0006, 0x0902, 0x2444,
    0x0902, 0x0C80, 0x0C03, 0x8FE0, 0x6020, 0x0C03, 0x8FE0, 0x6021, 0x0B02, 0x00F8, 0x0001,
];

/// Bounded spin waiting for bit 31 of `addr` to clear.
unsafe fn wait_bit31_clear(addr: usize) {
    for _ in 0..500_000u32 {
        if (mmio::reg_read(addr) & 0x8000_0000) == 0 {
            break;
        }
        core::hint::spin_loop();
    }
}

/// Wait approximately `ms` milliseconds using the 44.1 kHz BMC sample counter
/// (`0x4110_0030` low 23 bits, counting down at 44,100 Hz; bounded fallback if
/// called before the BMC sample clock is enabled).
unsafe fn wait_bmc_ms(ms: u32) {
    let target_ticks = ms.saturating_mul(44);
    let mut last = mmio::reg_read(DSP_SYS + 0x30) & 0x007F_FFFF;
    let mut elapsed = 0u32;
    let mut spins = 0u32;
    while elapsed < target_ticks && spins < ms.saturating_mul(200_000) {
        let now = mmio::reg_read(DSP_SYS + 0x30) & 0x007F_FFFF;
        let delta = last.wrapping_sub(now) & 0x007F_FFFF;
        if delta > 0 && delta < 0x10_0000 {
            elapsed = elapsed.saturating_add(delta);
            last = now;
        }
        spins += 1;
        core::hint::spin_loop();
    }
}

/// One-time initialization of the audio crossbar and BMC DSP4.
/// Follows the Ghidra-verified `Core1BootInit` order:
/// 1. `Core1BootModeSvc` (`0x6100_0C40`): crossbar/pinmux + `0x4002_6000 |= 0x130`
/// 2. `Core1DevRegSetup` (`0x6103_238C`): `0x4002_6000 |= 0x31`, BMC clock/reset/router/IOMD
/// 3. `Core1CfgBlkStore` (`0x6100_1D2A`): BMC `0x4110_00C0..0xF0`
/// 4. `Core1DevBit7Fire` (`0x6100_140A`): `0x4005_4028 |= 0x80`
/// 5. DSP4 sawtooth microcode load + `0x4110_0004 = 0x2700_7FFF` + `0x4110_8310 = 0x3000_0000`
///
/// Returns `true` if the BMC DSP sample clock (`0x4110_0030`) is ticking.
pub unsafe fn init_audio_and_dsp() -> bool {
    // 1. Audio crossbar / pinmux (`Core1BootModeSvc` + Wave 1/2, WITHOUT dead `C1_ROUTER_WRITES`).
    for &(addr, bit) in &WAVE1_CLEAR_BITS {
        mmio::reg_write(bitband_alias(addr, bit) as usize, 0);
    }
    for &(addr, val) in &WAVE1_WRITES {
        mmio::reg_write(addr as usize, val);
    }
    // Keep analog mutes asserted (active-low = 0) and DAC in reset during bring-up.
    mmio::reg_write(0x424C_4504, 0);
    mmio::reg_write(0x424C_4510, 0);
    mmio::reg_write(0x424C_4500, 0);
    mmio::reg_write(0x4002_6664, 0x800);
    mmio::reg_write(0x4002_6670, 0x800);
    // Enable the analog / DAC power rail (`App1_Main 0x600A_9E40` -> `0x6001_B120(1)`):
    // active-low `0x4002_6200` bit 20 (`0x424C_4050 = 0`, pinmux `0x4002_6458 = 0x800`).
    // App0 leaves this high (off); App1_Main clears it and waits 200 ms before releasing DAC reset.
    mmio::reg_write(0x4002_6458, 0x0800);
    mmio::reg_write(0x424C_4050, 0);
    for &(addr, bit) in &WAVE2_ENABLE_BITS {
        mmio::reg_write(bitband_alias(addr, bit) as usize, 1);
    }
    for &(addr, val) in &WAVE2_WRITES {
        mmio::reg_write(addr as usize, val);
    }
    for &(addr, val) in &BMC_SETUP_WRITES {
        mmio::reg_write(addr as usize, val);
    }
    for &(addr, val) in &BMC_INIT_WRITES {
        mmio::reg_write(addr as usize, val);
    }
    dsb();

    // `Core1BootModeSvc` tail (`0x6100_138C`) + stock bit 16 (`0x0001_0131` in probe_results.md).
    let sys_ctl = mmio::reg_read(0x4002_6000);
    mmio::reg_write(0x4002_6000, sys_ctl | 0x0001_0130);
    dsb();

    // 2. `Core1DevRegSetup` (`0x6103_238C`): release BMC DSP reset & bring up audio clock.
    let sys_ctl = mmio::reg_read(0x4002_6000);
    mmio::reg_write(0x4002_6000, sys_ctl | 0x31);
    dsb();

    mmio::reg_write(DSP_SYS + 0x20, 0x20);
    // Wait for `0x4110_0030` low 23 bits to advance (sample clock running).
    let t0 = mmio::reg_read(DSP_SYS + 0x30) & 0x007F_FFFF;
    let mut clk_ticking = false;
    for _ in 0..200_000u32 {
        if (mmio::reg_read(DSP_SYS + 0x30) & 0x007F_FFFF) != t0 {
            clk_ticking = true;
            break;
        }
        core::hint::spin_loop();
    }
    mmio::reg_write(DSP_SYS + 0x3C, 7);
    wait_bmc_ms(2);

    let sys_ctl = mmio::reg_read(0x4002_6000);
    mmio::reg_write(0x4002_6000, sys_ctl | 0x100);
    mmio::reg_write(DSP_SYS + 0x0C, 0x8000_0000);
    wait_bit31_clear(DSP_SYS + 0x0C);
    wait_bmc_ms(5);

    mmio::reg_write(DSP_SYS + 0x2C, 0x3422_222F);
    let mut flag_w = 0x2400_0000u32;
    mmio::reg_write(DSP_SYS + 0x04, flag_w);

    mmio::reg_write(DSP_SYS + 0x80, 0x8000_0007);
    mmio::reg_write(DSP_SYS + 0x84, 0);
    mmio::reg_write(DSP_SYS + 0x88, 0);
    mmio::reg_write(DSP_SYS + 0x8C, 0);
    mmio::reg_write(DSP_SYS + 0x90, 0x8000_0005);
    mmio::reg_write(DSP_SYS + 0x94, 0);
    mmio::reg_write(DSP_SYS + 0x98, 0);
    mmio::reg_write(DSP_SYS + 0x9C, 0);

    wait_bit31_clear(DSP_SYS + 0x54);
    mmio::reg_write(DSP_SYS + 0x50, 0);
    mmio::reg_write(DSP_SYS + 0x54, 0xC002_0000);
    wait_bit31_clear(DSP_SYS + 0x54);

    wait_bit31_clear(DSP_SYS + 0x44);
    mmio::reg_write(DSP_SYS + 0x40, 0);
    mmio::reg_write(DSP_SYS + 0x44, 0xC080_0000);
    wait_bit31_clear(DSP_SYS + 0x44);

    flag_w |= 0x0200_0000;
    mmio::reg_write(DSP_SYS + 0x04, flag_w);

    // IOMD / Audio slot routing (`0x6103_24DE..0x6103_25B8`): routes `IOMD[6020]`/`6021` to DAC.
    let mode_bit = mmio::reg_read(0x424C_40D8) != 0;
    let r180 = if mode_bit { 0x8013_2000 } else { 0x8013_3000 };
    let r110 = if mode_bit { 0x9C00_2020 } else { 0x9500_3020 };
    mmio::reg_write(DSP_SYS + 0x180, r180);
    mmio::reg_write(DSP_SYS + 0x184, 0x8111_0003);
    mmio::reg_write(DSP_SYS + 0x188, r180);
    mmio::reg_write(DSP_SYS + 0x100, 0x0C00_3000);
    mmio::reg_write(DSP_SYS + 0x108, 0x0C00_3000);
    mmio::reg_write(DSP_SYS + 0x110, r110);
    for off in (0x118..=0x178).step_by(8) {
        mmio::reg_write(DSP_SYS + off, 0x0C00_3000);
    }
    mmio::reg_write(DSP_SYS + 0x104, 0x3800_8200);
    mmio::reg_write(DSP_SYS + 0x10C, 0x3800_8000);
    for off in (0x114..=0x17C).step_by(8) {
        mmio::reg_write(DSP_SYS + off, 0);
    }

    flag_w |= 0x0100_0000;
    mmio::reg_write(DSP_SYS + 0x04, flag_w);
    for off in (0x380..=0x3A4).step_by(4) {
        mmio::reg_write(DSP_SYS + off, 0);
    }

    // Halt all 7 DSP slots (`0x6103_26AE..0x6103_26D8`).
    for base in [
        0x4110_4000usize,
        0x4110_5000,
        0x4110_6000,
        0x4110_7000,
        0x4110_8000,
        0x4110_9000,
        0x4110_2000,
    ] {
        mmio::reg_write(base + 0x310, 0x2000_0000);
    }

    // DSP4 bank/DMA control + PRG/IPG page maps (`DmaChCfgTblInitSvc(4)`).
    let ctl20 = [
        0x8400_0005u32,
        0x0400_0000,
        0x0400_0000,
        0x0400_0000,
        0x8400_0005,
        0x0400_0000,
        0x0400_0000,
        0x0400_0000,
    ];
    for (i, &w) in ctl20.iter().enumerate() {
        mmio::reg_write(DSP4_CTL + 0x20 + i * 4, w);
    }
    for i in 0..16u32 {
        mmio::reg_write(DSP4_CTL + 0x100 + (i as usize) * 4, (i << 12) | 0x8000_0000);
    }
    mmio::reg_write(DSP4_CTL + 0x140, 0x2000_0000);
    for i in 0..12u32 {
        mmio::reg_write(DSP4_CTL + 0x200 + (i as usize) * 4, (i << 10) | 0x8000_0000);
    }
    mmio::reg_write(DSP4_CTL + 0x240, 0x2000_0000);
    dsb();

    // 3. `Core1CfgBlkStore` (`0x6100_1D2A`): BMC SDRAM/timing block `0x4110_00C0..0xF0`.
    mmio::reg_write(DSP_SYS + 0xC0, 0x0180_0402);
    mmio::reg_write(DSP_SYS + 0xC4, 0x0380_0402);
    mmio::reg_write(DSP_SYS + 0xEC, 0x001F_1F2F);
    mmio::reg_write(DSP_SYS + 0xC8, 0x0F04_3731);
    mmio::reg_write(DSP_SYS + 0xCC, 0x0F04_3731);
    mmio::reg_write(DSP_SYS + 0xD0, 0x1704_3731);
    mmio::reg_write(DSP_SYS + 0xD4, 0xFF03_3333);
    mmio::reg_write(DSP_SYS + 0xD8, 0xFF03_3333);
    mmio::reg_write(DSP_SYS + 0xDC, 0xFF03_3333);
    mmio::reg_write(DSP_SYS + 0xE0, 0x0002_0000);
    mmio::reg_write(DSP_SYS + 0xE4, 0x0080_0000);
    wait_bit31_clear(DSP_SYS + 0xE4);
    mmio::reg_write(DSP_SYS + 0x70, 0x4100_0000);
    mmio::reg_write(DSP_SYS + 0x70, 0x4080_0000);
    let f0 = mmio::reg_read(DSP_SYS + 0xF0);
    mmio::reg_write(DSP_SYS + 0xF0, ((f0 | 0x1000_0000) & !0x00FC_0000).wrapping_add(0x00C0_0000));
    dsb();

    // Unity impulse in BMC FIR tables (`0x4115_2000` 225-tap, `0x4115_3000` 449-tap).
    mmio::reg_write(0x4115_21C0, 0x7FFF_0000);
    mmio::reg_write(0x4115_3380, 0x7FFF_0000);

    // 4. `Core1DevBit7Fire` (`0x6100_140A`): release DAC mute / audio gate bit 7.
    let gate = mmio::reg_read(0x4005_4028);
    mmio::reg_write(0x4005_4028, gate | 0x80);
    dsb();

    // 5. Enable all DSP slots (`0x2700_7FFF`) + 2 ms settle delay (`Core1SyncSpinFire`)
    //    BEFORE loading DSP4 PRG RAM (PRG4 drops writes while DSP4 is unclocked).
    flag_w |= 0x7FFF;
    mmio::reg_write(DSP_SYS + 0x04, flag_w);
    dsb();
    wait_bmc_ms(2);

    // Halt DSP4 cleanly while loading microcode.
    mmio::reg_write(DSP4_CTL + 0x310, 0x2000_0000);
    dsb();

    // Load clean-room sawtooth microcode into DSP4 at `0x0000`
    // as 32-bit stores (high halfword first).
    let mut idx = 0usize;
    let mut dst = DSP4_PRG_BASE;
    while idx < SAW_MICROCODE.len() {
        let hi = SAW_MICROCODE[idx] as u32;
        let lo = if idx + 1 < SAW_MICROCODE.len() {
            SAW_MICROCODE[idx + 1] as u32
        } else {
            0x0001
        };
        // BMC DSP program RAM packs 16-bit words high-halfword first: (w0 << 16) | w1.
        mmio::reg_write(dst, (hi << 16) | lo);
        idx += 2;
        dst += 4;
    }

    // Mute all 4 DPC4 voice slots (`A000..A007`) initially.
    for slot in 0..4usize {
        mmio::reg_write(DPC4_IEEE + slot * 8, 0.0f32.to_bits());
        mmio::reg_write(DPC4_IEEE + slot * 8 + 4, 0.0f32.to_bits());
    }
    dsb();

    // Start DSP4 in standalone run mode (`0x3000_0000` runs at 0x0000 every sample).
    mmio::reg_write(DSP4_CTL + 0x310, 0x3000_0000);
    dsb();

    // 6. `App1_Main 0x600A_9E44..0x600A_9ED4`: wait 200 ms for the `0x424C_4050` analog
    //    rail to settle with I2S clocks running, release DAC reset (`0x424C_4500`), wait
    //    100 ms, then release both active-low analog mutes (`0x424C_4504`, `0x424C_4510`).
    wait_bmc_ms(200);
    mmio::reg_write(0x424C_4500, 1);
    wait_bmc_ms(100);
    mmio::reg_write(0x424C_4504, 1);
    wait_bmc_ms(10);
    mmio::reg_write(0x424C_4510, 1);
    mmio::reg_write(0x424C_4924, 0);
    dsb();

    clk_ticking
}

/// Update one of the 4 polyphonic DSP4 sawtooth voice slots (`slot = 0..4`) live via DPC4.
/// BMC sample rate is 44,100 Hz (live-measured `0x4110_0030` = 44,112 Hz).
pub unsafe fn set_voice(slot: usize, enable: bool, freq_hz: f32, gain: f32) {
    if slot >= 4 {
        return;
    }
    let step = if enable {
        2.0 * freq_hz / 44_100.0
    } else {
        0.0
    };
    let g = if enable { gain } else { 0.0 };
    mmio::reg_write(DPC4_IEEE + slot * 8, step.to_bits());
    mmio::reg_write(DPC4_IEEE + slot * 8 + 4, g.to_bits());
    dsb();
}

/// Update DSP4 voice 0 frequency and stereo gain live via DPC4 IEEE-float window.
pub unsafe fn set_test_tone(enable: bool, freq_hz: f32, gain: f32) {
    set_voice(0, enable, freq_hz, gain);
}

//! MC-101 Core 1 ("mc1r1-core1") — Unified ITCM + SDRAM Bare-Metal Firmware.
//!
//! Linked as a single ELF and split by `xtask` into `idm1.bin` (`0x0110_0000`)
//! and `sdram1.bin` (`0x6100_0000`) for stock `RPG69_C1A_up.bin` QSPI TOC
//! compatibility:
//! - `idm1.bin`: Cortex-M4 vector table at `0x0110_0000` (`MSP = 0x200A_91C8`),
//!   hot code/ISRs.
//! - `sdram1.bin`: cold DSP code/tables starting at `0x6100_0000`
//!   (`#[link_section = ".sdram.*"]`).
//! - `.data`/`.bss` reside strictly in Core 1's SRAM window (`0x2002_0000..0x2008_0000`),
//!   never overlapping Core 0's `0x2000_0000..0x2001_FFFF` or the `0x2008_0000+`
//!   shared contract cells.

#![no_std]
#![no_main]

mod audio_poc;
mod dsp_gen;
mod dsp_manifest;
mod dsp_runtime;
mod eram;
mod fx_engine;
mod fx_swap;
mod idm_edm;
mod looper;
mod metronome;
mod partial_ctl;
mod pcm_gen;
mod routing;
mod usb_audio_dsp;
mod voice_mgr;

use core::panic::PanicInfo;
use core::sync::atomic::Ordering;
use mc1r1_shared::ipc::{dsb, wfi, HelloMailbox, StockQ, HELLO_MAGIC};
use mc1r1_shared::ipc_msg::{C0Cmd, C1Event};
use mc1r1_shared::memmap::{CORE1_INITIAL_MSP, SCI_BASE, enable_fpu};
use mc1r1_shared::mmio::{self, audio_rings, doorbell, ipc_lanes};
use mc1r1_shared::sram;

extern "C" {
    static __sidata: u32;
    static mut __sdata: u32;
    static mut __edata: u32;
    static mut __sbss: u32;
    static mut __ebss: u32;
}

#[repr(C)]
pub union Vector {
    handler: unsafe extern "C" fn(),
    reserved: u32,
}

/// Core 1 Cortex-M4 Vector Table (placed at `0x0110_0000`).
#[link_section = ".vector_table"]
#[no_mangle]
pub static VECTOR_TABLE: [Vector; 16] = [
    Vector { reserved: CORE1_INITIAL_MSP },    // 0: Initial MSP (0x200A_91C8)
    Vector { handler: Reset_Entry },           // 1: Reset
    Vector { handler: Default_Handler },       // 2: NMI
    Vector { handler: HardFault_Handler },     // 3: HardFault
    Vector { handler: Default_Handler },       // 4: MemManage
    Vector { handler: Default_Handler },       // 5: BusFault
    Vector { handler: Default_Handler },       // 6: UsageFault
    Vector { reserved: 0 },                    // 7: Reserved
    Vector { reserved: 0 },                    // 8: Reserved
    Vector { reserved: 0 },                    // 9: Reserved
    Vector { reserved: 0 },                    // 10: Reserved
    Vector { handler: Default_Handler },       // 11: SVCall
    Vector { handler: Default_Handler },       // 12: DebugMonitor
    Vector { reserved: 0 },                    // 13: Reserved
    Vector { handler: Default_Handler },       // 14: PendSV
    Vector { handler: SysTick_Handler },       // 15: SysTick (tick pump)
];

/// 1 ms tick pump — increments `g_dwIpcStateWord` (sram cell
/// `0x2008_00D4`) exactly like the vendor `TickHeartbeatPump 0x011019BC`
/// legs drive it (core0_tkernel_boot_tree #281); the boot WFI gate and
/// heartbeat loop consume it.
#[no_mangle]
pub unsafe extern "C" fn SysTick_Handler() {
    let w = mmio::reg_read(sram::IPC_STATE_WORD);
    mmio::reg_write(sram::IPC_STATE_WORD, w.wrapping_add(1));
}

#[no_mangle]
pub unsafe extern "C" fn Reset_Entry() {
    Reset_Handler()
}

#[no_mangle]
pub unsafe extern "C" fn Reset_Handler() -> ! {
    // 1. Copy .data from ITCM1 load image to Core 1 SRAM (0x2002_0000+).
    let mut src = &__sidata as *const u32;
    let mut dst = &raw mut __sdata;
    let data_end = &raw mut __edata;
    while dst < data_end {
        core::ptr::write_volatile(dst, core::ptr::read_volatile(src));
        src = src.add(1);
        dst = dst.add(1);
    }

    // 2. Zero-initialize .bss in Core 1 SRAM.
    let mut bss = &raw mut __sbss;
    let bss_end = &raw mut __ebss;
    while bss < bss_end {
        core::ptr::write_volatile(bss, 0);
        bss = bss.add(1);
    }

    // 3. Enable FPU (CP10/CP11 + lazy stacking) before any hard-float code.
    enable_fpu();

    core1_main()
}

/// Core 1 boot contract (PLAN §3.6 swap-in requirements + verified
/// `Core1BootInit 0x01101A1A` boot sequence, boot-tree band #281):
/// PINMUX/SCI bring-up, 1 ms SysTick tick pump, late-init slot-window
/// setup, CH2 boot handshake, then the DSP-ready stamp + heartbeat loop.
fn core1_main() -> ! {
    // PLAN §3.6 item: PINMUX + `SCI |= 0x31` (verified legs below).
    // SAFETY: boot-time exclusive MMIO; never touches the 0x4002_6468/646C
    // power-off registers.
    unsafe { init_pinmux_and_sci() };

    // Core1BootInit step 2 (C1BootSystickGateL1 0x01101A48): 1 ms reload
    // from g_dwCore1TickRateHz, gate < 0x1000_0000, SHP byte 0x20,
    // CALIB = 0, CTRL = 7.
    unsafe {
        let reload = (mmio::reg_read(sram::CORE1_TICK_RATE) / 1000)
            .wrapping_sub(1)
            .min(0x0FFF_FFFF);
        mmio::reg_write(0xE000_E014, reload); // SYSTICK_LOAD
        core::ptr::write_volatile(0xE000_ED23 as *mut u8, 0x20); // SHPR3 SysTick prio
        mmio::reg_write(0xE000_E018, 0); // SYSTICK_CALIB
        mmio::reg_write(0xE000_E010, 7); // SYSTICK_CTRL: enable + irq + core clock
    }

    // DspBootKick(1) (0x011227E0, ledger #320): the core-B DSP IPC mailbox
    // kick word `0x4003_1030 = 1` (core A twin = 0x4000_2030).
    unsafe { mmio::reg_write(0x4003_1030, 1) };

    // NVIC IRQ6 priority byte 0x10 (g_pdwNvicIprIrq6LitA 0x01101C54
    // = 0xE000_E006 + 0x400 fold -> 0xE000_E406, Core1BootInit late phase).
    // Enable (ISER) rides its Phase 5 stir consumer, like the vendor demo IRQ.
    unsafe { core::ptr::write_volatile(0xE000_E406 as *mut u8, 0x10) };

    // SvcInitLateD 0x0111EAD4 (cross_core §5.1): slot-window base cell,
    // 0x2000-slot {0,0,0,2,0,0,0,0} template, timer 0x84, init flag,
    // then the CH2 handshake post (+ ack-wait leg, cross_core §4).
    unsafe {
        mmio::reg_write(sram::SLOT_BASE_PTR, doorbell::SLOT_WIN as u32);
        doorbell::slots_init();
        doorbell::timer_init();
        mmio::reg_write(sram::QUEUE_INIT_FLAG, 1);
        ipc_lanes::hsk_post();
        ipc_lanes::hsk_ack_wait();
        dsb();
    }

    let mbox = unsafe { HelloMailbox::get() };

    // Wait until Core 0 initializes the bring-up mailbox.
    while mbox.magic.load(Ordering::Acquire) != HELLO_MAGIC {
        core::hint::spin_loop();
    }

    // Jump from ITCM1 (idm1.bin) into SDRAM1 (sdram1.bin) to post the greeting,
    // proving both Core 1 ITCM and Core 1 SDRAM loaded and executed.
    sdram1_entry(mbox)
}

/// Replicates the verified `Core1BootModeSvc` (`0x6100_0C40`) pinmux writes
/// and `Core1DevRegSetup` (`0x6103_238C`) `SCI |= 0x31` enable from
/// `mc-1r1/DISPLAY.md` §4.3 so the panel/SCI link comes up (PLAN §3.6
/// swap-in requirement — Core 1 owns this leg).
///
/// Note: Never touches `0x4002_6468`/`0x4002_646C` (MC-101 power-off minefield).
#[link_section = ".sdram"]
#[inline(never)]
unsafe fn init_pinmux_and_sci() {
    #[inline(always)]
    unsafe fn wr(addr: usize, val: u32) {
        core::ptr::write_volatile(addr as *mut u32, val);
    }

    // 0x4002_65B0..=0x4002_65EC (stride 4) = 0xC01
    let mut a = 0x4002_65B0usize;
    while a <= 0x4002_65EC {
        wr(a, 0xC01);
        a += 4;
    }

    // 0x4002_6600..=0x4002_6638 (stride 4) = 0x801
    a = 0x4002_6600;
    while a <= 0x4002_6638 {
        wr(a, 0x801);
        a += 4;
    }
    wr(0x4002_6640, 0x801);
    wr(0x4002_6648, 0x801);
    wr(0x4002_664C, 0x801);
    wr(0x4002_6650, 0x801);
    wr(0x4002_6654, 0x801);

    // 0x4002_6704..=0x4002_6758 (stride 4) = 0x801, 0x4002_6768 = 0x801
    a = 0x4002_6704;
    while a <= 0x4002_6758 {
        wr(a, 0x801);
        a += 4;
    }
    wr(0x4002_6768, 0x801);

    // 0x4002_6780..=0x4002_67BC (stride 4) = 0xC01
    a = 0x4002_6780;
    while a <= 0x4002_67BC {
        wr(a, 0xC01);
        a += 4;
    }

    // 0x4002_67C0..=0x4002_67F0
    wr(0x4002_67C0, 0x801);
    wr(0x4002_67C4, 0x801);
    wr(0x4002_67C8, 0x800);
    wr(0x4002_67CC, 0x800);
    wr(0x4002_67D0, 0x802);
    wr(0x4002_67D4, 0x802);
    wr(0x4002_67D8, 0x802);
    wr(0x4002_67DC, 0x806);
    wr(0x4002_67E0, 0x801);
    wr(0x4002_67E4, 0x801);
    wr(0x4002_67E8, 0x801);
    wr(0x4002_67EC, 0x801);
    wr(0x4002_67F0, 0x801);

    // SCI control enable: 0x4002_6000 |= 0x31
    let sci = SCI_BASE as *mut u32;
    let cur = core::ptr::read_volatile(sci);
    core::ptr::write_volatile(sci, cur | 0x31);
    dsb();
}

/// Core 1 SDRAM DSP entry point at `0x6100_0000` (extracted into `sdram1.bin`).
/// Runs the `Core1BootInit` tail: "CORE1 DSP Ready" stamp +
/// `g_dwCore1DspReadyFlag = 1` (0x2008_00D8), then the heartbeat loop
/// (`SdHeartbeatKick 0x0112474E` leg = audio-ring heartbeat counter,
/// cross_core §8; wfi wakes on the 1 ms SysTick pump).
#[link_section = ".sdram.entry"]
#[no_mangle]
#[inline(never)]
pub extern "C" fn sdram1_entry(mbox: &mut HelloMailbox) -> ! {
    mbox.post_from_core1(b"Hello from C1!");
    unsafe {
        mmio::reg_write(sram::CORE1_DSP_READY_FLAG, 1);
        dsb();
    }
    // Dedicated SPSC windows:
    // - Window A (`0x4004_8000`): Core 1 -> Core 0 (`C1Event` telemetry & acks)
    // - Window B (`0x4004_8128`): Core 0 -> Core 1 (`C0Cmd` commands)
    let tx_q = StockQ::window_a();
    let rx_q = StockQ::window_b();
    let mut tx_seq: u32 = 1;
    let mut beat: u32 = 0;
    let mut rx_rec = [0u32; 12];
    let mut dsp = dsp_runtime::DspDriver::new();
    let mut tone_on = false;
    let mut tone_gain: f32 = 0.25;
    let mut voices = mc1r1_shared::synth_state::VoiceAllocator::<4>::new();
    let mut voice_mgr = voice_mgr::VoiceManager::new();
    let mut fx_engine = fx_engine::FxEngine::new();
    let mut metronome = metronome::Metronome::new();
    let mut looper = looper::LooperEngine::new();
    let mut project = mc1r1_shared::synth_state::ProjectState::new();
    loop {
        unsafe {
            audio_rings::heartbeat_kick();
            doorbell::drain_dispatch();
            doorbell::drain_wait_release(9);

            // Drain Core 0 -> Core 1 commands from Window B.
            while rx_q.recv(&mut rx_rec).is_some() {
                if let Some((cmd_seq, cmd)) = C0Cmd::decode(&rx_rec) {
                    let ack = match cmd {
                        C0Cmd::Ping { cookie } => Some(C1Event::CmdAck {
                            ack_seq: cmd_seq,
                            status: 0,
                            detail: cookie,
                        }),
                        C0Cmd::DspProbe {
                            prog_words,
                            read_off,
                            read_words,
                        } => {
                            let ok = dsp.cold_boot_init();
                            // G9.5: the read spec picks the postamble.
                            // Bank-0 read_off keeps the historic register
                            // postamble bit-identical; bank-addressed
                            // read_offs (param window C.., hardware
                            // region E.., DPC A.., IOMD 6..) generate an
                            // ld-cells->r0..r7 + st-scratch postamble
                            // (shared::dspprobe, host-tested).
                            let plan = mc1r1_shared::dspprobe::read_plan(
                                read_off, read_words,
                            );
                            let n_hw = (prog_words as usize).min(32);
                            let r_cnt = plan.read_words;
                            const TOTAL_W32: usize = 64;
                            let mut saved = [0u32; TOTAL_W32];
                            const PREAMBLE: [u16; 26] = [
                                0x0C03, 0x0FE0, 0xA000,
                                0x0C03, 0x1FE0, 0xA001,
                                0x0C03, 0x2FE0, 0xA002,
                                0x0C03, 0x3FE0, 0xA003,
                                0x0C03, 0x4FE0, 0xA004,
                                0x0C03, 0x5FE0, 0xA005,
                                0x0C03, 0x6FE0, 0xA006,
                                0x0C03, 0x7FE0, 0xA007,
                                0x0001, 0x0001,
                            ];
                            let mut hw_buf = [0x0001u16; TOTAL_W32 * 2];
                            let mut pos = 0usize;
                            for &w in &PREAMBLE {
                                hw_buf[pos] = w;
                                pos += 1;
                            }
                            unsafe {
                                let stg = mc1r1_shared::ipc_msg::IPC_STAGING_BASE as usize;
                                let mut k = 0usize;
                                while k < n_hw {
                                    let w32 = mmio::reg_read(stg + (k / 2) * 4);
                                    let hw = if (k & 1) == 0 {
                                        (w32 >> 16) as u16
                                    } else {
                                        (w32 & 0xFFFF) as u16
                                    };
                                    hw_buf[pos] = hw;
                                    pos += 1;
                                    k += 1;
                                }
                                for &w in plan.postamble[..plan.post_len].iter() {
                                    hw_buf[pos] = w;
                                    pos += 1;
                                }
                                let ctl_run = 0x4110_8310usize;
                                let prg = 0x4186_0000usize;
                                mmio::reg_write(ctl_run, 0x2000_0000);
                                dsb();
                                let mut i = 0usize;
                                while i < TOTAL_W32 {
                                    saved[i] = mmio::reg_read(prg + i * 4);
                                    let w32 = ((hw_buf[i * 2] as u32) << 16) | (hw_buf[i * 2 + 1] as u32);
                                    mmio::reg_write(prg + i * 4, w32);
                                    i += 1;
                                }
                                dsb();
                                mmio::reg_write(ctl_run, 0x3000_0000);
                                dsb();
                                for _ in 0..200_000u32 {
                                    core::hint::spin_loop();
                                }
                                mmio::reg_write(ctl_run, 0x2000_0000);
                                dsb();
                                let mut r = 0usize;
                                while r < r_cnt {
                                    // Bank-0 mirror law (shared::dspprobe):
                                    // register mode reads `read_off..`; bank
                                    // mode reads the scratch landing cells.
                                    let idx = mc1r1_shared::dspprobe::mirror_index(&plan, r) * 4;
                                    mmio::reg_write(stg + 0x1000 + r * 4, mmio::reg_read(0x4180_0000 + idx));
                                    mmio::reg_write(stg + 0x1100 + r * 4, mmio::reg_read(0x4180_4000 + idx));
                                    r += 1;
                                }
                                let mut j = 0usize;
                                while j < TOTAL_W32 {
                                    mmio::reg_write(prg + j * 4, saved[j]);
                                    j += 1;
                                }
                                dsb();
                                mmio::reg_write(ctl_run, 0x3000_0000);
                                dsb();
                            }
                            Some(C1Event::CmdAck {
                                ack_seq: cmd_seq,
                                status: if ok { 0 } else { 2 },
                                detail: prog_words as u32,
                            })
                        }
                        C0Cmd::SetTestTone {
                            enable,
                            freq_hz,
                            gain,
                        } => {
                            let ok = dsp.cold_boot_init();
                            let st = if ok { 0 } else { 2 };
                            tone_on = enable;
                            tone_gain = gain;
                            audio_poc::set_test_tone(enable, freq_hz, gain);
                            Some(C1Event::CmdAck {
                                ack_seq: cmd_seq,
                                status: st,
                                detail: if tone_on { freq_hz as u32 } else { 0 },
                            })
                        }
                        C0Cmd::NoteOn {
                            track,
                            note,
                            velocity,
                            ..
                        } => {
                            let _ = dsp.cold_boot_init();
                            let _ = voice_mgr.note_on(track, note, velocity, 0);
                            let slot = voices.note_on(track, note, velocity);
                            let hz = mc1r1_shared::midi_parse::midi_note_to_hz(note);
                            let gain = ((velocity as f32) / 127.0) * 0.15;
                            audio_poc::set_voice(slot, true, hz, gain);
                            Some(C1Event::CmdAck {
                                ack_seq: cmd_seq,
                                status: 0,
                                detail: slot as u32,
                            })
                        }
                        C0Cmd::NoteOff { track, note, .. } => {
                            if dsp.initialized {
                                voice_mgr.note_off(track, note);
                                voices.note_off(track, note);
                                for i in 0..4usize {
                                    let v = voices.slots()[i];
                                    if v.active && !v.gate {
                                        voices.finish_voice(i);
                                        audio_poc::set_voice(i, false, 0.0, 0.0);
                                    }
                                }
                            }
                            Some(C1Event::CmdAck {
                                ack_seq: cmd_seq,
                                status: 0,
                                detail: voices.active_count() as u32,
                            })
                        }
                        C0Cmd::AllNotesOff { track_mask } => {
                            voices.all_notes_off(track_mask);
                            if dsp.initialized {
                                for i in 0..4usize {
                                    if !voices.slots()[i].active {
                                        audio_poc::set_voice(i, false, 0.0, 0.0);
                                    }
                                }
                            }
                            Some(C1Event::CmdAck {
                                ack_seq: cmd_seq,
                                status: 0,
                                detail: 0,
                            })
                        }
                        C0Cmd::SetTrackMix {
                            track,
                            gain,
                            pan,
                            mute_solo,
                        } => {
                            let idx = (track as usize).min(mc1r1_shared::synth_state::NUM_TRACKS - 1);
                            project.tracks[idx].mix.level = (gain * 127.0).clamp(0.0, 127.0) as u8;
                            project.tracks[idx].mix.pan = (pan * 64.0).clamp(-64.0, 63.0) as i8;
                            project.tracks[idx].mix.mute = (mute_solo & 1) != 0;
                            project.tracks[idx].mix.solo = (mute_solo & 2) != 0;
                            Some(C1Event::CmdAck {
                                ack_seq: cmd_seq,
                                status: 0,
                                detail: track as u32,
                            })
                        }
                        C0Cmd::ControlChange { track, cc, value } => {
                            if cc == 64 {
                                voice_mgr.set_sustain(track, value >= 64);
                            }
                            Some(C1Event::CmdAck {
                                ack_seq: cmd_seq,
                                status: 0,
                                detail: ((cc as u32) << 8) | (value as u32),
                            })
                        }
                        C0Cmd::LooperCtl { track, op, .. } => {
                            let st = match op {
                                mc1r1_shared::ipc_msg::LooperOp::Record => looper::LooperState::Recording,
                                mc1r1_shared::ipc_msg::LooperOp::Play => looper::LooperState::Playing,
                                mc1r1_shared::ipc_msg::LooperOp::Overdub => looper::LooperState::Overdubbing,
                                mc1r1_shared::ipc_msg::LooperOp::Stop => looper::LooperState::Stopped,
                                mc1r1_shared::ipc_msg::LooperOp::SetStretch => looper.state[(track as usize).min(3)],
                            };
                            looper.set_state(track as usize, st);
                            Some(C1Event::CmdAck {
                                ack_seq: cmd_seq,
                                status: 0,
                                detail: track as u32,
                            })
                        }
                        _ => Some(C1Event::CmdAck {
                            ack_seq: cmd_seq,
                            status: 1, // unimplemented opcode
                            detail: 0,
                        }),
                    };
                    if let Some(ev) = ack {
                        if tx_q.post_batch(&ev.encode(tx_seq)).is_some() {
                            tx_seq = tx_seq.wrapping_add(1);
                        }
                    }
                }
            }

            if dsp.initialized {
                voice_mgr.tick_1ms(&dsp, &project);
                fx_engine.tick_1ms(&dsp);
            }

            // Periodic Core 1 -> Core 0 Heartbeat every ~50 ms on Window A.
            beat = beat.wrapping_add(1);
            if beat % 50 == 0 {
                let hb = C1Event::Heartbeat {
                    uptime_ms: beat,
                    audio_irqs: 0,
                    active_voices: (voices.active_count() as u32).max(u32::from(tone_on)),
                    cpu_load_permille: (tone_gain * 1000.0) as u32,
                };
                if tx_q.post_batch(&hb.encode(tx_seq)).is_some() {
                    tx_seq = tx_seq.wrapping_add(1);
                }
            }
        }
        wfi();
    }
}

#[no_mangle]
pub unsafe extern "C" fn HardFault_Handler() {
    loop {
        wfi();
    }
}

#[no_mangle]
pub unsafe extern "C" fn Default_Handler() {
    loop {
        wfi();
    }
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {
        wfi();
    }
}

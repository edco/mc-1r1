//! Task 5.3 — Core 0 Application State (`AppState`), Sequencer, UI & SD Storage Tasks.
//!
//! Single source of truth for `ProjectState` + `Sequencer` + `SystemConfig` on Core 0.
//! `Sequencer` is placed in `.sdram.bss` (`0x6000_0000+`) so Core 0 SRAM stays tiny.
//! Lock-hold rule: NEVER hold `APP_STATE` across `.await` or SD card I/O.

use core::cell::RefCell;

use embassy_futures::select::{select3, Either3};
use embassy_futures::yield_now;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::channel::Channel;
use embassy_time::{Duration, Ticker};

use mc1r1_shared::ipc_msg::C0Cmd;
use mc1r1_shared::project_fmt::{decode_project_into, encode_project};
use mc1r1_shared::sequencer::{SeqEvent, Sequencer};
use mc1r1_shared::synth_state::{
    param_id, KnobTarget, ProjectState, SystemConfig, TrackKind, NUM_TRACKS,
};
use mc1r1_shared::ui::browser::BrowserSource;
use mc1r1_shared::ui::errors::UiError;
use mc1r1_shared::ui_model::{LedCmd, UiAction, UiInput, UiOut, UiState};

use crate::fs;
use crate::panel::{PanelEvent, PanelLedCmd, LED_CH, PANEL_CH};
use crate::{try_post_c1_cmd, DisplayCmd, SharedSd, DISPLAY_CH};

pub struct AppState {
    pub project: ProjectState,
    pub sys: SystemConfig,
    pub project_name: [u8; 16],
    pub project_locked: bool,
    pub dirty: bool,
    pub seq_inited: bool,
}

impl AppState {
    pub const fn new() -> Self {
        Self {
            project: ProjectState::new(),
            sys: SystemConfig::new(),
            project_name: *b"NEW PRJ.MPJ     ",
            project_locked: false,
            dirty: false,
            seq_inited: false,
        }
    }

    pub fn factory_init(&mut self) {
        self.project = ProjectState::new();
        self.project.tracks[0].kind = TrackKind::Drum;
        self.project_name = *b"NEW PRJ.MPJ     ";
        self.project_locked = false;
        self.dirty = false;
        unsafe {
            seq_mut().init_in_place();
        }
        self.seq_inited = true;
    }
}

pub static APP_STATE: Mutex<CriticalSectionRawMutex, RefCell<AppState>> =
    Mutex::new(RefCell::new(AppState::new()));

/// Free SDRAM above resident `mc-101-boot` (`0x6035_65B0`) and below IPC pool (`0x60F0_0000`).
const SEQ_SDRAM_ADDR: usize = 0x6040_0000;
const PROJ_IO_SDRAM_ADDR: usize = 0x6050_0000;
const PROJ_IO_SDRAM_LEN: usize = 256 * 1024;

#[inline]
unsafe fn seq_mut() -> &'static mut Sequencer {
    &mut *(SEQ_SDRAM_ADDR as *mut Sequencer)
}

#[inline]
unsafe fn proj_io_buf_mut() -> &'static mut [u8] {
    core::slice::from_raw_parts_mut(PROJ_IO_SDRAM_ADDR as *mut u8, PROJ_IO_SDRAM_LEN)
}

#[derive(Clone, Copy, Debug)]
pub enum StorageReq {
    BootLoad,
    LoadProject([u8; 16]),
    SaveProject([u8; 16]),
    NewProject,
    LoadSysConfig,
    SaveSysConfig,
    BrowseDir(BrowserSource),
    FormatSd,
    FactoryReset,
}

#[derive(Clone, Copy, Debug)]
pub enum UiNotify {
    SeqStep { track: u8, step: u8 },
    BrowserPage { total: u16, window_start: u16, entries: [[u8; 16]; 8] },
    StorageError(UiError),
}

pub static STORAGE_CH: Channel<CriticalSectionRawMutex, StorageReq, 8> = Channel::new();
pub static UI_NOTIFY_CH: Channel<CriticalSectionRawMutex, UiNotify, 8> = Channel::new();

/// Push full project mix/track state to Core 1 over Window B.
pub fn sync_project_to_core1(app: &AppState) {
    let mask = (1u32 << NUM_TRACKS) - 1;
    let _ = try_post_c1_cmd(C0Cmd::AllNotesOff { track_mask: mask });
    for t in 0..NUM_TRACKS {
        let _ = try_post_c1_cmd(app.project.tracks[t].mix.to_ipc_cmd(t as u8));
    }
}

#[embassy_executor::task]
pub async fn seq_task() {
    APP_STATE.lock(|cell| {
        let mut s = cell.borrow_mut();
        if !s.seq_inited {
            unsafe {
                seq_mut().init_in_place();
            }
            s.seq_inited = true;
        }
    });

    loop {
        let (bpm_x100, playing) = APP_STATE.lock(|cell| {
            let s = cell.borrow();
            let p = unsafe { seq_mut().playing };
            (s.project.bpm_x100().max(4000), p)
        });
        // 96 PPQN tick period in microseconds: 60_000_000 / (bpm * 96)
        let tick_us = (6_000_000_000u64 / (bpm_x100 as u64 * 96)).clamp(1500, 20_000);
        embassy_time::Timer::after_micros(tick_us).await;

        if !playing {
            continue;
        }
        let step_notify: Option<(u8, u8)> = APP_STATE.lock(|cell| {
            let s = cell.borrow();
            let seq = unsafe { seq_mut() };
            let mut out = [SeqEvent::MidiClock; 16];
            let n = seq.tick_96ppqn(&s.project, &mut out);
            for ev in &out[..n] {
                match *ev {
                    SeqEvent::NoteOn { track, note, vel } => {
                        let _ = try_post_c1_cmd(C0Cmd::NoteOn {
                            track,
                            note,
                            velocity: vel,
                            detune_cents: 0,
                        });
                    }
                    SeqEvent::NoteOff { track, note } => {
                        let _ = try_post_c1_cmd(C0Cmd::NoteOff {
                            track,
                            note,
                            velocity: 0,
                        });
                    }
                    SeqEvent::MotionParam {
                        track,
                        param_id: pid,
                        value,
                        ..
                    } => {
                        let _ = try_post_c1_cmd(C0Cmd::SetParam {
                            track,
                            param_id: pid,
                            value: (value as f32) / 127.0,
                        });
                    }
                    _ => {}
                }
            }
            Some((0, seq.current_step[0]))
        });
        if let Some((track, step)) = step_notify {
            let _ = UI_NOTIFY_CH.try_send(UiNotify::SeqStep { track, step });
        }
    }
}

#[embassy_executor::task]
pub async fn ui_task() {
    let mut ui = UiState::new();
    let mut out = UiOut::new();
    let mut ticker = Ticker::every(Duration::from_millis(20));

    loop {
        let input = match select3(PANEL_CH.receive(), UI_NOTIFY_CH.receive(), ticker.next()).await {
            Either3::First(ev) => match ev {
                PanelEvent::Press(id) => UiInput::KeyDown(id),
                PanelEvent::Release(id) => UiInput::KeyUp(id),
                PanelEvent::Encoder { delta, .. } => UiInput::Encoder(delta),
                PanelEvent::Pot { id, value } => UiInput::Pot { id, raw12: value },
                PanelEvent::PadPress { pad, velocity } => UiInput::PadHit { pad, velocity },
                PanelEvent::PadRelease { pad } => UiInput::PadRelease(pad),
            },
            Either3::Second(note) => match note {
                UiNotify::SeqStep { track, step } => UiInput::SeqStep { track, step },
                UiNotify::BrowserPage {
                    total,
                    window_start,
                    entries,
                } => UiInput::BrowserPage {
                    total,
                    window_start,
                    entries,
                },
                UiNotify::StorageError(e) => UiInput::StorageError(e),
            },
            Either3::Third(()) => UiInput::TickMs(20),
        };

        APP_STATE.lock(|cell| {
            let mut s = cell.borrow_mut();
            if !s.seq_inited {
                unsafe {
                    seq_mut().init_in_place();
                }
                s.seq_inited = true;
            }
            let seq = unsafe { seq_mut() };
            ui.handle_input(input, &s.project, seq, &s.sys, &mut out);
            for act in out.actions_slice().iter().flatten() {
                match *act {
                    UiAction::TogglePlay => {
                        if seq.playing {
                            let mut stop_evs = [SeqEvent::MidiClock; 8];
                            let _ = seq.stop(&mut stop_evs);
                        } else {
                            seq.start();
                        }
                    }
                    UiAction::RestartPattern => {
                        let mut stop_evs = [SeqEvent::MidiClock; 8];
                        let _ = seq.stop(&mut stop_evs);
                        seq.start();
                    }
                    UiAction::PanicAllNotesOff => {
                        let _ = try_post_c1_cmd(C0Cmd::AllNotesOff {
                            track_mask: (1u32 << NUM_TRACKS) - 1,
                        });
                    }
                    UiAction::TriggerNote { track, note, vel } => {
                        let _ = try_post_c1_cmd(C0Cmd::NoteOn {
                            track,
                            note,
                            velocity: vel,
                            detune_cents: 0,
                        });
                    }
                    UiAction::ReleaseNote { track, note } => {
                        let _ = try_post_c1_cmd(C0Cmd::NoteOff {
                            track,
                            note,
                            velocity: 0,
                        });
                    }
                    UiAction::SetTrackFader { track, level } => {
                        if (track as usize) < NUM_TRACKS {
                            s.project.tracks[track as usize].mix.level = level;
                            let _ = try_post_c1_cmd(
                                s.project.tracks[track as usize].mix.to_ipc_cmd(track),
                            );
                        }
                    }
                    UiAction::SetKnobParam { track, target, val } => {
                        let pid = match target {
                            KnobTarget::Cutoff => param_id::FILTER_CUTOFF,
                            KnobTarget::Resonance => param_id::FILTER_RESO,
                            KnobTarget::Attack => param_id::AMP_ATTACK_MS,
                            KnobTarget::Release => param_id::AMP_RELEASE_MS,
                            _ => param_id::FILTER_CUTOFF,
                        };
                        let _ = try_post_c1_cmd(C0Cmd::SetParam {
                            track,
                            param_id: pid,
                            value: (val as f32) / 127.0,
                        });
                    }
                    UiAction::SetBpmX100(bpm) => {
                        s.project.set_bpm_tenths(bpm / 10);
                    }
                    UiAction::BrowseDir(src) => {
                        let _ = STORAGE_CH.try_send(StorageReq::BrowseDir(src));
                    }
                    UiAction::LoadBrowserItem { source: _, name } => {
                        let _ = STORAGE_CH.try_send(StorageReq::LoadProject(name));
                    }
                    _ => {}
                }
            }
        });

        for cmd in out.leds_slice().iter().flatten() {
            let pcmd = match *cmd {
                LedCmd::Single { slot, mode, val } => PanelLedCmd::SetLed {
                    ch: slot as u16,
                    mode,
                    val,
                },
                LedCmd::FaderRgb { track, rgb, mode } => PanelLedCmd::SetFaderRgb {
                    fader: track,
                    mode,
                    r: rgb.r,
                    g: rgb.g,
                    b: rgb.b,
                },
                LedCmd::PadRgb { pad, rgb, mode } => PanelLedCmd::SetPadRgb {
                    pad,
                    mode,
                    r: rgb.r,
                    g: rgb.g,
                    b: rgb.b,
                },
                LedCmd::Brightness(v) => PanelLedCmd::SetBrightness(v),
            };
            let _ = LED_CH.try_send(pcmd);
        }

        if let Some(frame) = ui.lcd.take_dirty() {
            let _ = DISPLAY_CH.try_send(DisplayCmd::WriteFrame(frame));
        }
    }
}

#[embassy_executor::task]
pub async fn storage_task(sd: &'static SharedSd) {
    let _ = STORAGE_CH.try_send(StorageReq::BootLoad);
    loop {
        let req = STORAGE_CH.receive().await;
        match req {
            StorageReq::BootLoad | StorageReq::LoadSysConfig => {
                let mut cfg_buf = [0u8; SystemConfig::ENCODED_LEN];
                let res = {
                    let guard = sd.lock().await;
                    fs::read_path_file(&guard, &["ROLAND", "GROOVEBOX"], "MC1R1SYS.BIN", &mut cfg_buf)
                };
                if let Ok(n) = res {
                    if let Some(cfg) = SystemConfig::decode(&cfg_buf[..n]) {
                        APP_STATE.lock(|c| {
                            c.borrow_mut().sys = cfg;
                        });
                        let _ = DISPLAY_CH.try_send(DisplayCmd::SetContrast(cfg.contrast));
                    }
                }
                APP_STATE.lock(|c| sync_project_to_core1(&c.borrow()));
            }
            StorageReq::SaveSysConfig => {
                let mut cfg_buf = [0u8; SystemConfig::ENCODED_LEN];
                let n = APP_STATE.lock(|c| c.borrow().sys.encode(&mut cfg_buf));
                if n > 0 {
                    let guard = sd.lock().await;
                    let _ = fs::write_path_file(
                        &guard,
                        &["ROLAND", "GROOVEBOX"],
                        "MC1R1SYS.BIN",
                        &cfg_buf[..n],
                    );
                }
            }
            StorageReq::BrowseDir(src) => {
                let dir: &[&str] = match src {
                    BrowserSource::Project => &["ROLAND", "GROOVEBOX", "PROJECT"],
                    BrowserSource::Clip => &["ROLAND", "GROOVEBOX", "CLIP"],
                    BrowserSource::Sample => &["ROLAND", "GROOVEBOX", "SAMPLE"],
                    BrowserSource::Midi => &["ROLAND", "GROOVEBOX", "MIDI"],
                    BrowserSource::SoundPack => &["ROLAND", "SOUND"],
                    BrowserSource::Preset => &["ROLAND"],
                };
                let res = {
                    let guard = sd.lock().await;
                    fs::list_dir_page(&guard, dir, 0)
                };
                match res {
                    Ok((total, entries)) => {
                        let _ = UI_NOTIFY_CH.try_send(UiNotify::BrowserPage {
                            total: total as u16,
                            window_start: 0,
                            entries,
                        });
                    }
                    Err(_) => {
                        let _ = UI_NOTIFY_CH.try_send(UiNotify::StorageError(UiError::NoSdCard));
                    }
                }
            }
            StorageReq::LoadProject(name) => {
                let mut name_buf = [0u8; 16];
                name_buf.copy_from_slice(&name);
                let name_str = core::str::from_utf8(&name_buf)
                    .unwrap_or("NEW PRJ.MPJ")
                    .trim();
                let buf = unsafe { proj_io_buf_mut() };
                let res = {
                    let guard = sd.lock().await;
                    fs::read_path_file(&guard, &["ROLAND", "GROOVEBOX", "PROJECT"], name_str, buf)
                };
                yield_now().await;
                match res {
                    Ok(n) => {
                        let ok = APP_STATE.lock(|c| {
                            let mut s = c.borrow_mut();
                            let seq = unsafe { seq_mut() };
                            if decode_project_into(&buf[..n], &mut s.project, seq).is_ok() {
                                s.project_name = name;
                                s.seq_inited = true;
                                sync_project_to_core1(&s);
                                true
                            } else {
                                false
                            }
                        });
                        if !ok {
                            let _ =
                                UI_NOTIFY_CH.try_send(UiNotify::StorageError(UiError::FormatError));
                        }
                    }
                    Err(_) => {
                        let _ =
                            UI_NOTIFY_CH.try_send(UiNotify::StorageError(UiError::ClipNotFound));
                    }
                }
            }
            StorageReq::SaveProject(name) => {
                let buf = unsafe { proj_io_buf_mut() };
                let len = APP_STATE.lock(|c| {
                    let s = c.borrow();
                    let seq = unsafe { seq_mut() };
                    encode_project(&s.project, seq, buf).unwrap_or(0)
                });
                yield_now().await;
                if len > 0 {
                    let name_str = core::str::from_utf8(&name)
                        .unwrap_or("NEW PRJ.MPJ")
                        .trim();
                    let guard = sd.lock().await;
                    let _ = fs::write_path_file(
                        &guard,
                        &["ROLAND", "GROOVEBOX", "PROJECT"],
                        name_str,
                        &buf[..len],
                    );
                }
            }
            StorageReq::NewProject | StorageReq::FactoryReset => {
                APP_STATE.lock(|c| {
                    let mut s = c.borrow_mut();
                    s.factory_init();
                    if matches!(req, StorageReq::FactoryReset) {
                        s.sys = SystemConfig::new();
                    }
                    sync_project_to_core1(&s);
                });
            }
            StorageReq::FormatSd => {
                let _ = UI_NOTIFY_CH.try_send(UiNotify::StorageError(UiError::FormatError));
            }
        }
    }
}

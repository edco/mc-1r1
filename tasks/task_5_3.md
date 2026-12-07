# Task 5.3 — Core 0 Application Task Integration & SD Persistence (`core0/src/app.rs`)

- **Files:** new `mc-1r1/core0/src/app.rs`, `mc-1r1/core0/src/main.rs`, `mc-1r1/core0/src/fs.rs` (subdirectory + chunked streaming helpers), `mc-1r1/core0/src/display.rs` (dirty 2×16 buffer command)
- **Depends on:** Task 1.1 (`qspi_toc`), Task 1.4 (`C0Cmd`/`C1Event` & SDRAM staging window), Task 2.2 (unified MIDI task), Task 2.3 (`LED_CH` & `display_task`), Task 3.1 & 3.2 (sequencer/motion/Scatter), Task 3.3 (`.mpj`/WAV/SMF codecs), Task 5.1 & 5.2 (`UiState`, `SystemConfig`, `UiAction`)
- **Vendor Oracle:** `ProjOpenBootSvc` (`0x600A_0E20..`), `ProjOpenReloadSvc` (`0x600A_0E20..0x600A_2288`), `PatProjInitSvc` (`0x6005_13C6`)
- **Reference Specs:** `mc-1r1/docs/CORE0_APP_ARCH.md`, `mc-1r1/docs/IPC_SCHEMA.md`, `mc-1r1/docs/PERIPHERALS.md`, `manuals/roland_mc_101_reference_manual_firmware_specification.md` (§"SD Card Directory Structure", §"UTILITY", §"Project Operations")

---

## Goal 1 — Shared `AppState` Ownership & Push-on-Edit Core 1 Contract

### Vendor Ground Truth & Pitfalls
- **Single Source of Truth (`CORE0_APP_ARCH.md` §3):** Core 0 owns `ProjectState` + `Sequencer` + `SystemConfig` (parameterized on `NUM_TRACKS`). Core 1 NEVER reads Core 0's `ProjectState` directly; every parameter/mix/patch mutation pushes a `C0Cmd` onto Window B (`try_post_c1_cmd` in `core0/src/main.rs`).
- **Lock-Hold Minefield:** `AppState` lives in `embassy_sync::blocking_mutex::Mutex<CriticalSectionRawMutex, RefCell<AppState>>` (or `embassy_sync::mutex::Mutex<CriticalSectionRawMutex, AppState>`). **NEVER hold the `AppState` lock across `.await`, SD card I/O, or QSPI reads!** Snapshot/serialize into a dedicated SDRAM staging buffer (`0x6040_0000+` or `static mut` in `.sdram`), drop the lock immediately, then perform async SD or Window B transfers.
- **Factory Init Sequence (`PatProjInitSvc` `0x6005_13C6`):**
  - Default blank project name is **`"NEW PRJ.MPJ"`** (`0x6005_14A4`); clears all track/clip/scene/motion/knob-assign/sample tables, loads factory default track kinds (`Track 0 = Drum`, `Tracks 1..N = Tone`), pushes full initial state (`SetTrackKind`, `LoadKit`/`LoadTone`, `SetTrackMix`, `SetParam`, `SetTransport`) to Core 1, and clears dirty flags.
- **Project Open / Boot Gate (`ProjOpenBootSvc` `0x600A_0E20`):**
  - Stops active playback and waits for Core 1 voice/DMA quiesce (`PanelPinStopArmSvc` + `CtlBusyDelayWaitSvc`) BEFORE mutating `AppState` or overwriting ERAM samples.
  - On SD missing or corrupt project, falls back cleanly to `PatProjInitSvc` blank project and surfaces `UiError::NoSdCard` / `UiError::FormatError` (never panics or wedges boot).
- **Hardware Minefields:**
  - `core0/src/sd.rs` owns SD 3.3V rail `0x424C_4054` (bit 21) ONLY; NEVER touch analog rail `0x424C_4050` (bit 20, Core 1) or power-cut latches `0x424C_405C`/`4060` (`core0/src/power.rs`).
  - `SHUTDOWN_REQ` / `STORAGE_QUIESCED` handshake (`main.rs:256-264`): storage/app tasks MUST flush pending SD writes and abort cleanly on `SHUTDOWN_REQ` so `power_monitor_task` can cut power within its 1000 ms grace window.

### Rust Design (`mc-1r1/core0/src/app.rs`)
- `pub struct AppState { pub project: ProjectState, pub seq: Sequencer, pub sys: SystemConfig, pub project_name: [u8; 16], pub project_locked: bool, pub dirty: bool }` stored in `static APP_STATE: StaticCell<Mutex<CriticalSectionRawMutex, AppState>>`.
- `pub fn sync_project_to_core1(app: &AppState)`: emits deterministic sequence of `C0Cmd` records (`AllNotesOff`, per-track `SetTrackKind`, `LoadTone`/`LoadKit` via shared-SDRAM staging pointer + len + CRC32, `SetTrackMix`, `SetParam` for MFX/Chorus/Reverb/Master EQ/Comp, `SetTransport`).
- `pub enum StorageReq { BootLoad, LoadProject([u8; 16]), SaveProject([u8; 16]), NewProject, LoadSysConfig, SaveSysConfig, BrowseDir(BrowserSource), ImportWav { track: u8, pad: u8, name: [u8; 16] }, ExportWav { track: u8, name: [u8; 16] }, ImportSmf { track: u8, clip: u8, name: [u8; 16] }, ExportSmf { track: u8, clip: u8, name: [u8; 16] }, FormatSd, FactoryReset }` sent over `STORAGE_CH: Channel<CriticalSectionRawMutex, StorageReq, 8>`.

---

## Goal 2 — Core 0 Task Topology & Async SD Persistence (`SharedSd`)

### Vendor Ground Truth & Pitfalls
- **Embassy Cooperative Task Graph (all on `EXECUTOR` in `main.rs`, `CORE0_APP_ARCH.md` §1):**
  1. **`seq_task`:** Driven by `embassy_time::Ticker` at 96 PPQN (period derived from `bpm_hundredths`, or slaved to external MIDI/USB `0xF8` clock when `Sync Src` locks external). Locks `APP_STATE` briefly per tick -> advances `Sequencer` -> posts `C0Cmd::NoteOn`/`NoteOff`/`SetParam`/`MetronomeTrig` to Window B -> pushes MIDI Out / `0xF8` (every 4th internal tick = 24 PPQN) to `MIDI_OUT_CH` -> notifies `UI_CH` on step/bar change for playhead LED update.
  2. **`ui_task`:** Selects over `PANEL_CH` (from `panel_task`), `UI_NOTIFY_CH` (step/playhead/storage results), and a 20 ms `Ticker` (for transient overlay countdown `500/1000/1500/10000 ms` and long-press detection such as 1000 ms `KNOB ASSIGN` / scene store). Runs `UiState::handle_input` -> applies `UiAction` to `APP_STATE` -> pushes immediate `C0Cmd` to Window B, `LedCmd`s to `LED_CH`, `StorageReq`s to `STORAGE_CH`, and dirty 2×16 rows to `DISPLAY_CH`.
  3. **`ipc_rx_task` (evolve existing `core1_ipc_task`):** Drains Core 1 Window A (`C1Event`: `Heartbeat`, `CmdAck`, `Fault`, `LooperStatus`, `GrMeters`) and forwards status/faults to `UI_NOTIFY_CH`.
  4. **`storage_task`:** Exclusive firmware consumer of `&'static SharedSd` (arbitrated with `StorageMode::UsbMsc` via `ArbitratedSd` in `fs.rs`).
  5. **`display_task` / `panel_task` / `midi_task` / `console_task`:** Keep existing hardware ownership boundaries; retire boot-only `console::lcd_trace` and `c1_probe_task` once `ui_task` owns `DISPLAY_CH`!
- **SD Directory Layout (byte-verified from `App1_Main 0x6003_E490..0x6004_78B8` & `0x602A_77D3..0x602A_8700`, matching Reference Manual §"SD Card Directory Structure"):**
  - `/ROLAND/GROOVEBOX/PROJECT/*.MPJ` (native `"PRJ5"` projects, Task 3.3)
  - `/ROLAND/GROOVEBOX/CLIP/{TONE, DRUM, LOOPER}/` (exported clips)
  - `/ROLAND/GROOVEBOX/SAMPLE/*.WAV` & `/ROLAND/GROOVEBOX/SAMPLE/EXPORT/*.WAV` (16/24-bit 44.1 kHz PCM WAVs)
  - `/ROLAND/GROOVEBOX/MIDI/*.MID` (SMF Type 0/1)
  - `/ROLAND/SOUND/*.SDZ` (ZEN-Core sound packs; note Roland Cloud encrypted `.sdz` license check -> emit `UiError::LicenseError` / `FormatError` on unsupported header)
  - **System Config Persistence:** Stock stores live system config in internal flash user-area and backs it up to `A:/EZBKUP/userArea.bin` (`0x6003_E490`, alongside `userAreaImage.bin` at `0x6003_FC20`). Because `mc-1r1` MUST NEVER write QSPI0 `< 0x0100_0000`, `mc-1r1` persists `SystemConfig` cleanly to SD at `/ROLAND/GROOVEBOX/MC1R1SYS.BIN` (and leaves `A:/EZBKUP/` untouched).
- **Real-Time Jitter Guard (`CORE0_APP_ARCH.md` §1):**
  - `embedded-sdmmc` file reads/writes are synchronous block calls; chunk all `.mpj`/WAV/ERAM streams in `<= 64 KiB` slices with `embassy_futures::yield_now().await` between chunks so `seq_task` and `midi_task` stay `< 1 ms` jitter.
  - `[PROJECT]`-held boot (`main.rs:958`) MUST continue to bypass `storage_task`/Core 1 and spawn `usb_msc_task` exclusively (`STORAGE MODE`).
- **Boot Project Policy (`Load Proj` in `SystemConfig`):**
  - `storage_task` first loads `SystemConfig` (`MC1R1SYS.BIN`); applies `Contrast`/`Backlight`/`LED Bright` to `DISPLAY_CH`/`LED_CH` and `Sync`/`MIDI` settings to `APP_STATE`.
  - If `Load Proj == LAST`, loads last saved `.MPJ` filename recorded in `SystemConfig`; if `INIT` or missing, runs `PatProjInitSvc`-equivalent default init and syncs to Core 1.

### Rust Design
- `core0/src/fs.rs`: add subdirectory walker (`open_path(&root, &["ROLAND", "GROOVEBOX", "PROJECT"])`), directory listing (`list_dir_page` returning up to 8 8.3 names from `offset`), and chunked stream reader/writer (`read_file_chunked` / `write_file_chunked`) honoring `storage_mode() == StorageMode::Firmware`.
- `core0/src/main.rs`: wire `APP_STATE`, `PANEL_CH`, `LED_CH`, `DISPLAY_CH`, `STORAGE_CH`, `UI_NOTIFY_CH` in `boot_seq` (normal boot) while preserving `[PROJECT]`-held `usb_msc_task` and `SAFE_MODE` console fallback.
- `#[link_section = ".sdram.bss"] static mut PROJ_IO_BUF: [u8; 512 * 1024]` (or dynamic slice in free SDRAM `0x6040_0000+`) for staging `.mpj` serialization/deserialization off-stack without blocking `APP_STATE`.

---

## Verification & Unit Tests
- **Host tests (`cargo test -p mc1r1-shared --target x86_64-unknown-linux-gnu`):**
  - Verify `AppState` default init (`NEW PRJ.MPJ`, `NUM_TRACKS` tracks) -> `.mpj` serialize -> deserialize produces bit-identical `ProjectState` + `Sequencer` state.
  - Verify `SystemConfig` `Load Proj` (`LAST` vs `INIT`) selection and fallback-to-default on corrupt/missing config bytes.
- **On-device verification (`make -C mc-1r1 package` + deploy):**
  - Normal boot: verify `SystemConfig` loads, default or `LAST` `.mpj` syncs to Core 1, playhead LEDs and 2×16 LCD respond cleanly with zero `lcd_trace` overwrite.
  - Edit a multi-track pattern (Tone + Drum + Looper + Motion + Scene) on the physical front panel, play audibly, save `.mpj` to SD while verifying `< 1 ms` sequencer timing during save, reboot, and confirm identical reload.
  - Hold `[PROJECT]` on power-on: confirm `STORAGE MODE` enumerates over USB-MSC and saved `.MPJ` is readable on host PC (`mc707-toolbox`).
  - Trigger power-off during active SD/USB session: confirm `SHUTDOWN_REQ` flushes SD and powers down cleanly within 1 s.

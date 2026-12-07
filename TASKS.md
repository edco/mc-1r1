# MC-1R1 Work Cards for Local / Feature Agents

This file breaks remaining `mc-1r1` feature development into self-contained, scoped work cards built on top of our **hardware-verified dual-core foundation**:
- Core 0 (`mc1r1-core0`) + Core 1 (`mc1r1-core1`) boot, IPC (`Window A`/`Window B`, `C0Cmd`/`C1Event`), 16×2 LCD, Sub-CPU Panel RX + RGB LED TX, SD FAT32 + USB-MSC, 5-pin DIN MIDI (SCI Ch 6 @ 31,250 baud), Composite CDC-ACM + Class-Compliant USB-MIDI, and audible 44.1 kHz BMC DSP4 audio output are **all live-verified on MC-101 hardware**.
- Pure-Rust domain skeletons (`midi_parse`, `synth_state`, `sequencer`, `ui_model`, `project_fmt`) already compile and pass unit tests on `x86_64` in `mc1r1-shared`.

---

## 0. Mandatory Rules & Verification Commands

### Build, Test, Lint, Deploy
```bash
# 1. Host unit tests (fast — run after every edit to mc1r1-shared / xtask)
make -C mc-1r1 test

# 2. Cross-compile Core 0 + Core 1 ARM ELFs & package C0A/C1A images
make -C mc-1r1 package

# 3. Repository citation & module-declaration lint gates (must pass before commit)
make -C mc-1r1 lint

# 4. Fast live deploy over USB CDC-ACM (0.8s total) + reboot into mc-101-boot
python3 tools/serial_send.py /dev/ttyACM0 mc-1r1/target/dist/RPG69_C0A_up.bin /firmware/mc1r1/MC1R1.C0A
python3 tools/serial_send.py /dev/ttyACM0 mc-1r1/target/dist/MC1R1.C1A /firmware/mc1r1/MC1R1.C1A
python3 tools/acm_cli.py reboot 0.5
```

### Design Laws
1. **Pure logic in `mc1r1-shared` (`#![no_std]`, zero `unsafe`, zero MMIO):** Every algorithm, state machine, parser, and serializer MUST live in `mc1r1-shared` with unit tests that pass on `x86_64`. Thin async hardware glue lives in `core0/src/` or `core1/src/`.
2. **Every new `.rs` file in `shared/src/` MUST be declared in `shared/src/lib.rs`** (`make lint` enforces zero orphan files).
3. **Read the architecture docs first:**
   - `mc-1r1/docs/IPC_SCHEMA.md` (Core 0 ↔ Core 1 `C0Cmd` / `C1Event`)
   - `mc-1r1/docs/AUDIO_AND_DSP.md` (verified BMC DSP4 + DAC power/reset/mute chain)
   - `mc-1r1/docs/PERIPHERALS.md` (verified DIN MIDI Ch 6, Panel Ch 4 LEDs, QSPI0, USB Composite)
   - `mc-1r1/docs/CORE0_APP_ARCH.md` (Embassy task topology & state ownership)

### Hardware Minefields (NEVER Violate)
- **`0x424C_4050` (`0x4002_6200` bit 20):** Active-low **Analog/DAC audio power rail** (`0` = ON, `1` = OFF), owned strictly by `core1/src/audio_poc.rs`. **NEVER write `0x424C_4050` from `core0/src/sd.rs`!**
- **`0x424C_4054` (`0x4002_6200` bit 21):** Active-low **SD card 3.3V power rail**, owned strictly by `core0/src/sd.rs`.
- **`0x424C_405C` & `0x424C_4060` (bits 23/24):** BATT/LED4V & **power-cut latch** (writing `1` to both cuts board power), owned strictly by `core0/src/power.rs`.
- **NEVER write `0x4002_6468`, `0x4002_646C`, or unmapped `0x4002_6A3C`.**
- **NEVER call `C1_ROUTER_WRITES` or `CODEC_INIT_PAIRS`** in `audio_router.rs` — both are dead eval-board code; `C1_ROUTER_WRITES` clobbers MC-101 DAC reset (`0x4002_6660`) and analog mute #1 (`0x4002_6664`).
- **DIN MIDI is Core 0 SCI Channel 6 (`0x4002_2800`, 31,250 baud `0x0B3F`)**, NOT Core 1 Channel 10 (`0x4005_6000`).
- **NEVER erase or write QSPI0 `< 0x0100_0000`** (`App0` & `mc-101-boot` live there).
- **USB endpoint loops** (`core0/src/console.rs`) MUST wait `while !usb::bus_configured()` before awaiting endpoint I/O and MUST bound IN writes with a timeout so an unread host port never stalls OUT reads.

---

## 1. Pure-Host Cards (`mc1r1-shared` — Zero Hardware Required)

These cards require **no MC-101 hardware** and can be developed and verified purely with `make -C mc-1r1 test && make -C mc-1r1 package && make -C mc-1r1 lint`.

### Card T1 — MIDI Router & SysEx / SMF Helpers
- **Files:** `mc-1r1/shared/src/midi_parse.rs`
- **Goal:**
  1. Add a fixed-buffer SysEx collector (`MidiSysExBuf<const N: usize>`) for Roland DT1/RQ1 messages (`F0 41 ... F7`) with Roland checksum verification.
  2. Add `MidiRouter` mapping incoming `MidiMsg` (by channel `0..=15`) onto MC-101 tracks `0..=3` using `ProjectState::tracks[t].midi_channel`, returning `C0Cmd` values (`NoteOn`, `NoteOff`, `ControlChange`, `PitchBend`).
  3. Add unit tests for multi-channel routing, omni mode, SysEx checksum validation, and oversized SysEx truncation safety.
- **Done when:** `make -C mc-1r1 test && make -C mc-1r1 lint` passes with zero warnings.

### Card T2 — Control-Rate ADSR Envelope & LFO Engine
- **Files:** `mc-1r1/shared/src/synth_state.rs` (or new `mc-1r1/shared/src/mod_engine.rs` declared in `lib.rs`)
- **Goal:**
  1. Implement `AdsrEnv` (Idle / Attack / Decay / Sustain / Release, ticked at 1 kHz control rate using `SynthPatch` ms times, returning linear gain `0.0..=1.0` and reporting completion so `VoiceAllocator::finish_voice` frees slots cleanly).
  2. Implement `LfoGen` (Sine / Triangle / Square / S&H, ticked at 1 kHz, returning `-1.0..=1.0`).
  3. Add deterministic host unit tests verifying attack/decay/sustain/release curve endpoints, retrigger without clicks, and `finish_voice` handoff.
- **Done when:** `make -C mc-1r1 test && make -C mc-1r1 package && make -C mc-1r1 lint` passes with zero warnings.

### Card T3 — Step Sequencer Extensions (Chords, Swing, Scale, Live Rec)
- **Files:** `mc-1r1/shared/src/sequencer.rs`
- **Goal:**
  1. Upgrade `Step` from single-note to up to 4 simultaneous notes (`notes: [u8; 4]`, `note_count: u8`) for polyphonic Tone tracks while keeping `Step` `Copy` and compact.
  2. Implement micro-timing / swing delay (`ProjectState::swing_pct`) on odd 16th-note steps.
  3. Add `record_live_note(&mut self, track, note, vel)` quantizing incoming MIDI/pad notes onto the nearest step while `playing == true`.
  4. Update `project_fmt.rs` (`FORMAT_VERSION = 2` or backwards-compatible v1/v2 decode) + add unit tests for polyphonic chords, swing timing, and live recording.
- **Done when:** `make -C mc-1r1 test && make -C mc-1r1 package && make -C mc-1r1 lint` passes with zero warnings.

### Card T4 — Full Front-Panel UI State Machine & Pad Palette
- **Files:** `mc-1r1/shared/src/ui_model.rs`
- **Goal:**
  1. Complete all 4 screens (`StepEdit`, `TrackMix`, `SoundEdit`, `ClipLaunch`) plus `Shift` modifier combos (e.g. Shift+Pad = mute/solo or page select 1..4 for 64-step clips).
  2. Add a transient 1-second parameter-edit overlay on LCD row 1 (e.g. `"CUTOFF: 075%    "`) when knobs/encoder change a value.
  3. Add a `UiDiff` helper comparing previous vs current `UiFrame` so Core 0 only transmits changed LCD rows and changed RGB pads over Channel 7 / Channel 4.
  4. Add unit tests for every screen, Shift combo, overlay expiry, and dirty-pad diffing.
- **Done when:** `make -C mc-1r1 test && make -C mc-1r1 package && make -C mc-1r1 lint` passes with zero warnings.

### Card T5 — Roland `"QSPI"` Archive Parser & WAV Header Codec
- **Files:** new `mc-1r1/shared/src/qspi_toc.rs` (declare in `lib.rs`) + `mc-1r1/shared/src/project_fmt.rs`
- **Goal:**
  1. Implement a `#![no_std]` zero-copy parser for Roland `"QSPI"` container headers (`0x20` TOC entry layout, filename, offset, size, `sum16le` verification).
  2. Add a host unit test that parses the header of `vendor/mc101_sys_v182/extracts/RPG69_C0C/` (or fixture bytes) and verifies entry names (`tone_pcmx_cmn.bin`, `kit_pcmx_*.bin`, `init.lzs`).
  3. Add a `#![no_std]` RIFF/PCM WAV header parser/writer (16-bit & 24-bit mono/stereo @ 44.1 kHz) with round-trip unit tests.
- **Done when:** `make -C mc-1r1 test && make -C mc-1r1 package && make -C mc-1r1 lint` passes with zero warnings.

---

## 2. Core 0 Hardware Integration Cards (`mc1r1-core0`)

### Card H1 — Complete Panel Button Map, LED Channel & Display Owner Cleanup
- **Files:** `mc-1r1/core0/src/panel.rs`, `mc-1r1/core0/src/main.rs`, `mc-1r1/core0/src/console.rs`
- **Goal:**
  1. Add a `LED_CH: Channel<CriticalSectionRawMutex, PanelLedCmd, 32>` consumed by `panel_task` (which exclusively owns `PanelCh4`), supporting `SetPadRgb(u8, u8, u8, u8)`, `SetLed(u16, u8, u8)`, and `SetBrightness(u8)`.
  2. Add a `led <pad> <r> <g> <b>` console command (in `shared/src/console.rs` + `core0/src/console.rs`) to test individual RGB pads and single-color LEDs `0x00..0x33` live.
  3. Record all remaining physical MC-101 button/encoder IDs (`0x00..0x25` + encoder events) into `panel::button` constants.
  4. Gate/retire `console::lcd_trace` once `display_task` is running so `display_task` is the sole runtime owner of `LcdCh7`.
- **Verification:** Deploy to MC-101, verify `led 0 255 0 0` lights Pad 1 red, press buttons and verify LCD + log output.

### Card H2 — Unified MIDI Task (DIN Ch 6 + USB-MIDI)
- **Files:** `mc-1r1/core0/src/midi_din.rs`, `mc-1r1/core0/src/console.rs`, `mc-1r1/core0/src/main.rs`
- **Goal:**
  1. Spawn `midi_din_task(mut midi_din: MidiDinCh6)` polling `midi_din.poll_rx_byte()` through `shared::midi_parse::MidiByteParser`.
  2. Route both USB-MIDI and DIN MIDI messages through `shared::midi_parse::MidiRouter` into `C0Cmd` posts on Window B (and optional MIDI Thru / Clock Out to DIN Ch 6 + USB-MIDI IN).
- **Verification:** `amidi -p hw:X,0,0 -S '90 3C 7F'` plays C4 on MC-101 and `80 3C 00` stops it; DIN MIDI OUT/IN loopback verifies Ch 6 RX/TX.

### Card H3 — Core 0 Sequencer, UI Task & SD Project Load/Save
- **Files:** `mc-1r1/core0/src/main.rs`, new `mc-1r1/core0/src/app.rs`
- **Goal:**
  1. Hold `ProjectState` + `Sequencer` in `Mutex<CriticalSectionRawMutex, AppState>` (never held across `.await` or SD I/O).
  2. Spawn `seq_task` ticking at `24 PPQN` (`interval_us = 60_000_000 / (bpm_tenths * 24 / 10)`), emitting `C0Cmd::NoteOn`/`NoteOff`/`SetParam` to Core 1 Window B.
  3. Connect `panel_task` events → `ui_model::UiState::handle_input` → `DISPLAY_CH` + `LED_CH`.
  4. Add `save <name>` / `load <name>` console commands writing/reading `/ROLAND/MC1R1/<name>.M1P` via `shared::project_fmt` and `SharedSd`.
- **Verification:** Toggle steps on pads, press Play, hear sequenced notes on MC-101 headphones/line-out, save to SD, reboot, load back and confirm identical pattern.

### Card H4 — Read-Only QSPI0 `RPG69_C0C` Asset Driver
- **Files:** new `mc-1r1/core0/src/qspi0.rs`, `mc-1r1/core0/src/hal/mod.rs`
- **Goal:**
  1. Implement read-only `Qspi0` (`0x4000_4000` / `0x4208_0000`, mirroring `core0/src/loader.rs`'s proven PIO `0x0B` Fast Read for `QSPI1`) with a hard guard rejecting any read `< 0x0100_0000` and omitting all erase/program opcodes.
  2. Verify reading `"QSPI"` magic + 12 factory TOC entries at `0x0100_0000` via a console diagnostic command.

---

## 3. Core 1 & Clean-Room BMC DSP Cards (`mc1r1-core1` + `mc-1r1/dsp/`)

### Card D1 — 4-Voice Polyphonic VA Synth on BMC DSP4
- **Files:** `mc-1r1/dsp/poly4_saw.rs` (extend to `va4.rs`), `mc-1r1/tools/build_dsp.py`, `mc-1r1/core1/src/audio_poc.rs` → `synth_dsp.rs`, `mc-1r1/core1/src/main.rs`
- **Goal:**
  1. Extend the Rust-to-BMC-DSP4 kernel (`mc-1r1/dsp/poly4_saw.rs`, compiled automatically by `xtask` via `tools/build_dsp.py`: `rustc --emit=llvm-ir` → `s1cc` → `dspsched.py` → `asm.py` → `core1/src/dsp_gen.rs`) to add saw/square waveform selection + 1-pole/SVF lowpass filter reading per-voice `(phase_step, amp, cutoff)` floats from **`DPC4` (`0x4112_4000+`, ISA `A000+`)** into **`IOMD0[6020]/[6021]`**.
  2. Move `init_audio_and_dsp()` to Core 1 boot (instead of lazy init on first note) so the very first chord never drops notes during the 200 ms analog-rail settle.
  3. On Core 1 M4F (`main.rs` 1 kHz SysTick loop), handle `C0Cmd::NoteOn`, `NoteOff`, `AllNotesOff`, `SetParam`, `SetTrackMix` using `shared::synth_state::VoiceAllocator<4>` + `AdsrEnv` (Card T2), writing smoothed per-voice parameters to `DPC4` every 1 ms.
  4. **User-visible parity target (deferred to ZEN-Core phase):** Exact vendor voice-stealing (4-partial dynamic DSP-budget model across tracks) will be implemented as part of the ZEN-Core engine.
  5. Keep `C0Cmd::SetTestTone` working (e.g. driving voice 0) so existing `tone 440` regression checks stay green.
- **Verification:** Send a 4-note chord over `amidi` (`C4-E4-G4-B4`) and hear clean 4-voice polyphony with ADSR envelope and filter sweep on MC-101 headphones/line-out!

### Card D2 — Wave-RAM Drum/Sample Playback, Stereo MFX & Live Peak Meters
- **Files:** `mc-1r1/dsp/`, `mc-1r1/core1/src/`
- **Goal:**
  1. Add a clean-room drum/sample playback voice reading PCM from Wave RAM (`0x6180_0000..0x61FF_FFFF`, populated from SD WAV or `RPG69_C1C` via Core 0).
  2. Add a stereo feedback delay / chorus MFX stage in DSP4 (or DSP0..3 → DSPM → DSP4) before `IOMD0[6020..6021]`.
  3. Read live peak levels from `IOMD0` / `DT40` on Core 1 M4F and emit `C1Event::Meters` on Window A every ~50 ms.

---

## 4. USB Expansion Card

### Card U1 — USB-Audio Class (UAC1/UAC2 Isochronous `EP13`/`EP14`)
- **Files:** `mc-1r1/core0/src/usb.rs`, `mc-1r1/core0/src/console.rs`
- **Goal:**
  1. Add Isochronous endpoint support (`EP13` OUT slots `12..21`, `EP14` IN slots `22..31`) to `core0/src/usb.rs` behind a boot-selectable USB Music Profile (keeping Dev Profile CDC+MIDI as the safe default or selectable via button/INI).
  2. Stream stereo 44.1 kHz audio between USB Isochronous endpoints and BMC `IOMD0` via Core 1 / crossbar.

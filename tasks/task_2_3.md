# Task 2.3 — Complete Front-Panel Hardware Driver (`panel.rs` + `display.rs`)

- **Files:** `mc-1r1/core0/src/panel.rs`, `mc-1r1/core0/src/display.rs`, `mc-1r1/core0/src/main.rs`, `mc-1r1/core0/src/console.rs`, `mc-1r1/shared/src/console.rs`
- **Depends on:** Existing `PanelCh4` (SCI Ch 4, `0x4002_2000`) & `LcdCh7` (SPI Ch 7, `0x4002_2C00`) bring-up drivers
- **Vendor Oracle:** `MidiMsgWordEventParse` (`0x0101_2F5C`), `MidiMsgRetParam2A/2B/2C` (`0x0102_5284`/`88`/`90`), `SendVoiceParamWord` (`0x6009_60A0` → `0x600A_0884`), `MidiEventCc14BitSvc` (`0x600A_0854`), `MidiEventCtrlChg` (`0x600A_08AE`), `ArmPlayWorker` (`0x6009_6C84`), `KitSlotNotifyDispatchSvc` LED table (`0x601D_0554`), button/LED name tables (`0x602C_ABA4` / `0x602C_AC44`), `KeyRange16RefreshSvc` (`0x6009_E694`)
- **Reference Specs:** `mc-1r1/docs/PERIPHERALS.md` §2, `mc-101-re/docs/core0_boot_and_memory_architecture.md` §5.2

---

## Goal 1 — Complete `panel::button` Constants (`0x00..=0x25`) & Encoder (`cmd = 3`) Decoding

### Vendor Ground Truth & Pitfalls
- **Complete 38-button logical ID table (`App1_Main 0x602C_ABA4`, verified from firmware pointer table):**
  - `0x00` `SHIFT`, `0x01` `PROJECT`, `0x02` `REC`, `0x03` `MEAS_L`, `0x04` `MEAS_R`, `0x05` `START` (`PLAY/STOP`)
  - `0x06..=0x09` `TRACK_1..TRACK_4` (`SEL1..SEL4`), `0x0A` `MULTI_FX`, `0x0B` `SOUND`, `0x0C` `FILTER`, `0x0D` `MOD`, `0x0E` `FX`, `0x0F` `TEMPO`
  - `0x10` `EXIT`, `0x11` `ENTER` (`[VALUE]` push), `0x12` `CLIP`, `0x13` `SEQ`, `0x14` `NOTE`, `0x15` `SCATTER`
  - `0x16..=0x25` `PAD_1..PAD_16` (confirmed by `KeyRange16RefreshSvc` `0x6009_E694`: `nKey - 0x16 < 0x10`). (`0x26` = `POWER` is outside the 38-bit matrix bitset.)
- **Existing `panel::led` BUG in `core0/src/panel.rs` (caught via `0x601D_0554` + `0x602C_AC44`):**
  - `0x601D_0554` stores 48 × 8 B entries `[id: u16, start_ch: u16, kind: u16, count: u16]`, paired 1:1 with `0x602C_AC44` names:
  - **`0x02` is `REC` (`kind = 0`, red) and `0x05` is `START`/`PLAY` (`kind = 1`)** — current `panel.rs` has `PLAY = 0x02` and `REC = 0x05` SWAPPED!
  - **`0x11..=0x14` are `CLIP`, `SEQ`, `NOTE`, `SCAT`** (shifted by −1 from buttons `0x12..=0x15` because button `0x11` `ENTER` is the `[VALUE]` encoder's integrated push-switch, whose backlight LED is placed at slot `0x17` `VALUE`; MC-101 has no dedicated `CHORD` button). Current `PERIPHERALS.md` listed `NOTE/SEQ/CHORD/SCATTER`.
  - Complete `0x00..=0x1B` single-color LED slots from `0x602C_AC44` (**hardware-verified live on MC-101**): `0x00=SHIFT(kind=3)`, `0x01=PROJ`, `0x02=REC(kind=0, red)`, `0x03=MEAS_L`, `0x04=MEAS_R`, `0x05=START`, `0x06..0x09=SEL1..4`, `0x0A=MFX`, `0x0B..0x0E=SOUND/FILTER/MOD/FX`, `0x0F=TEMPO`, `0x10=EXIT`, `0x11..0x14=CLIP/SEQ/NOTE/SCAT`, `0x15=FX_PRM`, `0x16=FX_DEPTH`, `0x17=VALUE` (all three `0x15..0x17` physically wired & verified lit!), `0x18..0x1B=MEAS_P1..4`.
  - RGB slots: `0x1C..=0x1F` (`kind = 5, count = 2`, ch `0x1C..=0x33`) = Faders 1..4 (6 ch each); `0x20..=0x2F` (`kind = 5, count = 1`, ch `0x34..=0x63`) = Pads 1..16 (3 ch each).
- **Packet decode (`MidiMsgWordEventParse` `0x0101_2F5C`):**
  - `cmd = 1` (Release) / `cmd = 2` (Press): clears/sets bit `id < 0x26`; boot-scan completion sets `bActivity = 1` when `id == 0x25`.
  - `cmd = 3` (Encoder `[VALUE]`): `delta = (((word >> 24) & 0x0F) | (((word >> 19) & 0x0F) << 4)) as i8`. **Verified live:** `id = 0x00`, **CW = `+1`**, **CCW = `-1`**.
  - `cmd = 0x0B` (`PadRelease`) / `0x0C` (`PadPress`): velocity-sensitive pad hits (MC-707 hardware). **Verified live on MC-101:** physical pads are non-velocity switches emitting standard `cmd = 2`/`1` (`BTN DN`/`BTN UP`) on `0x16..=0x25` (`ENTER = 0x11`, `CLIP/SEQ/NOTE/SCATTER = 0x12..=0x15` also live-verified; keep `0x0B`/`0x0C` decoded for future MC-707 compatibility).

### Rust Design
- Populate all 38 constants in `panel::button` (`SHIFT..=PAD_16`), fix `panel::led` (`REC = 0x02`, `PLAY = 0x05`, `CLIP = 0x11`, `SEQ = 0x12`, `NOTE = 0x13`, `SCATTER = 0x14`, `VALUE = 0x17`, plus `SHIFT = 0x00`, `PROJECT = 0x01`, `MULTI_FX = 0x0A`, `TEMPO = 0x0F`, `EXIT = 0x10`), and update `button_name(id)` for every button.
- Add `pub static PANEL_CH: Channel<CriticalSectionRawMutex, PanelEvent, 32> = Channel::new();` so `panel_task` forwards decoded events cleanly to UI/console tasks (still filtering `BATT_ADC` `0x0B` / `LED4V_ADC` `0x0C` into atomics).

---

## Goal 2 — Exclusive `LED_CH` & Sub-CPU Blink Modes (`0..=5`)

### Vendor Ground Truth & Pitfalls
- **Opcode `0x85` (`SendVoiceParamWord` `0x6009_60A0` → `0x600A_0884`, hardware-verified live on MC-101):**
  - Mode semantics: `0` = off, `1` = steady, `2` = **5.33 Hz** fast blink, `3` = **2.67 Hz** medium blink, `4` = **1.33 Hz** slow blink, `5` = off (`> 5` dropped).
  - Packing: `b0 = 0x85`, `b1 = ch & 0x7F`, `b2 = ((ch >> 7) & 7) | ((mode & 7) << 3) | ((val >> 7) << 6)`, `b3 = val & 0x7F`.
  - Opcode `0x86` (`0x600A_0854` via `0x6002_651C`) has 0 direct callers in `App1_Main` and does not hold LEDs lit on MC-101 — use `0x85` exclusively.
- **Global brightness (`0x600A_08AE`):** `[0x80, 0x30, level & 0x7F, 0x00]` (boot default `0x0A`).
- **Existing limitation:** `PanelCh4::set_pad_rgb` / `set_fader_rgb` currently hardcode `mode = 0 | 1`, preventing hardware blink modes on RGB pads/faders.
- **No RX starvation:** `panel_task` is sole owner of `PanelCh4` (Ch 4 UART @ 115,200 baud). Always drain all pending RX bytes before flushing queued `LED_CH` TX packets on every 2 ms tick.

### Rust Design
- Add to `core0/src/panel.rs`:
  ```rust
  #[derive(Clone, Copy, Debug, PartialEq, Eq)]
  pub enum PanelLedCmd {
      SetLed { ch: u16, mode: u8, val: u8 },
      SetPadRgb { pad: u8, mode: u8, r: u8, g: u8, b: u8 },
      SetFaderRgb { fader: u8, mode: u8, r: u8, g: u8, b: u8 },
      SetBrightness(u8),
      AllOff,
  }
  pub static LED_CH: Channel<CriticalSectionRawMutex, PanelLedCmd, 32> = Channel::new();
  ```
- Add `set_pad_rgb_mode(pad, mode, r, g, b)` and `set_fader_rgb_mode(fader, mode, r, g, b)` (clamping `mode <= 5` and `ch <= 99`) plus `all_leds_off()` (`0..100` → `set_led(ch, 0, 0)`).
- In `main.rs::panel_task`: on each 2 ms tick, drain `panel.poll_event()` first, then drain `while let Ok(cmd) = LED_CH.try_receive()` and execute on `panel`.

---

## Goal 3 — `led` Debug CLI Command

### Vendor Ground Truth & Pitfalls
- CLI parser MUST live in pure `mc1r1-shared::console` (zero `unsafe`, host unit-tested); `core0/src/console.rs` only dispatches `Cmd::Led` to `LED_CH.try_send(...)`.

### Rust Design
- In `mc1r1-shared/src/console.rs`, add `LedCmd` enum and `Cmd::Led(LedCmd)` variant:
  - `led ch <0..=99> <mode 0..=5> <val 0..=255>`
  - `led pad <0..=15> <r> <g> <b> [mode 0..=5]` (default `mode = 1` if any of `r|g|b != 0`, else `0`)
  - `led fader <0..=3> <r> <g> <b> [mode 0..=5]`
  - `led bright <0..=127>`
  - `led off`
- Update `help_text` and handle `Cmd::Led` in `core0/src/console.rs::dispatch` by posting `PanelLedCmd` to `LED_CH` (reply `OK` or `ERR busy`).

---

## Goal 4 — Retire `console::lcd_trace` & Dirty-Flag 2×16 `display_task`

### Vendor Ground Truth & Pitfalls
- **SPI Ch 7 bus race:** `console::lcd_trace` (`core0/src/console.rs:53`) creates a rogue `LcdCh7::new()` and blasts SPI Ch 7 (`0x4002_2C00`) + RS bit-band (`0x424C_4374`) concurrently with `display_task`. This corrupts in-flight ST7032 command/data bytes.
- **Vendor refresh model (`ArmPlayWorker` `0x6009_6C84`):** Single 2×16 char framebuffer (`g_abDispBuf0` `0x6096_2A34`) + dirty flag (`g_bDispDirty` `0x602C_C114`), flushing full row 0 (`cmd(0x80)` + 16 B) and row 1 (`cmd(0xC0)` + 16 B) whenever dirty — NOT a per-cell diff.
- **ST7032 contrast / backlight (`OVL_APP0UPD 0x6000_7260` + `0x6000_729E`):**
  - Contrast: `39`, `70 | (c & 0xF)`, `54 | ((c >> 4) & 3)`, `38`.
  - Backlight (`pct` in `0..=100`): `0` → `0x4002_5300` bit 1 = 0, bit 9 (`0x424A_6024`) = 0 (OFF); `>= 100` → bit 1 = 0, bit 9 = 1 (steady 100% ON); `1..=99` → bit 1 = 1 (PWM ON) and **`*(u32 *)0x4002_5384 = ((100 - pct) * 0x1194) / 100 - 1`** (`0x1194` = 4500 PWM period ticks, timer init via `0x4002_5028` bit 5 = 1, `0x4002_5240` bit 1 = 1).

### Rust Design
- Add `pub(crate) static DISPLAY_TASK_LIVE: AtomicBool = AtomicBool::new(false);` set at entry of `display_task`.
- Remove post-spawn `lcd_trace(...)` calls in `core0/src/console.rs` and `core0/src/usb.rs` (log via `crate::log!` instead; keep `lcd_trace` only as a no-op once `DISPLAY_TASK_LIVE` is true, or remove entirely once `display_task` is spawned first).
- Extend `DisplayCmd` in `main.rs` (capacity `8`):
  - `WriteLine { row: usize, len: usize, buf: [u8; 16] }`
  - `WriteFrame([[u8; 16]; 2])`
  - `SetContrast(u8)`
  - `Shutdown(PowerCtl)`
- In `display_task`: on receiving a `DisplayCmd`, apply it to `lcd` and immediately coalesce any additional queued commands (`while let Ok(cmd) = DISPLAY_CH.try_receive()`) before calling a single `lcd.flush()` (flushes only when `lcd.dirty` is set). Add `LcdCh7::set_contrast(&mut self, contrast: u8)` in `display.rs`.

---

## Verification & Unit Tests
- **Host tests (`mc1r1-shared`):** Parse every `led` CLI form (`ch`, `pad`, `fader`, `bright`, `off`), reject out-of-range channel `100`, mode `6`, pad `16`, fader `4`, val `256`.
- **On-device MC-101 checks:**
  1. Press buttons (`SHIFT` through `PAD 16`) + turn `[VALUE]` CW/CCW + move pots/faders: confirm `panel::button_name()` and `ENC 0x00 d=+1/-1` log cleanly.
  2. Run `led ch 2 1 255` vs `led ch 5 1 255` and `led ch 17..20 1 255` over CDC-ACM: confirm `0x02 = REC`, `0x05 = PLAY`, `0x11..0x14 = CLIP/SEQ/NOTE/SCAT`, test `0x15..0x17`, test modes `2..=5` blink patterns, and test `led pad 0 255 0 0` / `led fader 0 0 0 255`.
  3. Confirm zero LCD garbling under simultaneous USB enumeration, panel events, and `display_task` updates.

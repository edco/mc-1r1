# Remaining Phase 3 & Phase 4 Peripheral Specs

**Scope:** Ground-truth hardware contracts for 5-pin DIN MIDI, Front-Panel Sub-CPU LED TX & button map, QSPI0 `RPG69_C0C` asset reader, and USB Composite modes (CDC-ACM + USB-MIDI / USB-Audio).

---

## 1. 5-Pin DIN MIDI (RX & TX — SCI Channel 6, `0x4002_2800`)

**Status:** **Hardware-verified bit-exact loopback on MC-101** (`core0/src/midi_din.rs` initializes Channel 6 matching stock `router_state_1795000566.json` on cold boot; 9-byte MIDI loopback `90 3C 7F B0 4A 40 80 3C 00` verified 9/9 exact match).
**Ground truth (`App1_Main 0x6001_B030`, `0x6002_666C` `IrqChan6CbRegSvc`, `0x600A_9ED4`, `tools/router_state_1795000566.json`):**
- **Base register:** **Core 0 SCI Channel 6** at `0x4002_2800` (`0x4002_1000 + 6 * 0x400`).
- **Pinmux (`0x6001_B030` + `0x600A_9ED4`):**
  - `0x4002_66B8 = 0x0000` (DIN MIDI IN RX pin)
  - `0x4002_6A48 = 0x0001` (Channel 6 RX mux select)
  - `0x4002_66BC = 0x0803` (DIN MIDI OUT TX pin)
  - `0x4002_66B4 = 0x0800`, `0x424C_4924 = 0` (`0x4002_6248` bit 9)
- **Channel 6 UART config (31,250 baud 8N1):**
  - `+0x00 = 0xFFFF_8000` (reset) → `+0x14 = 0x000C` → `+0x14 = 0x0803` → `+0x18 = 0x2000` → `+0x04 = 0x0000` → **`+0x0C = 0x0B3F`** (`90 MHz / 2880 = 31,250 Hz`) → `+0x00 = 0xB301` (reads `0xFFFF_3301`).
- **CRITICAL WARNING — DO NOT USE CHANNEL 10 (`0x4005_6000`) ON MC-101:**
  - Earlier notes assumed DIN MIDI lived on Core 1 Channel 10 (`0x4005_6000`) with pinmux `0x4002_6458 = 6` / `0x4002_645C = 1`.
  - On MC-101, `0x4002_6458` and `0x4002_645C` are the **Analog/DAC power rail (`0x424C_4050`) and SD card 3.3V power rail (`0x424C_4054`)**! Writing `6`/`1` there breaks both audio and SD storage. Channel 10 is unused on MC-101 (`App1_Main` has zero references to `0x4005_6xxx`, and stock `router_state_1795000566.json` confirms Channel 6 `0x4002_2800` is the active 31,250 baud DIN MIDI port).
- **Ownership in `mc-1r1`:** `core0/src/midi_din.rs` (`MidiDinCh6` in `hal::Peripherals`) polls/sends raw bytes; `mc1r1-shared::midi_parse` parses running-status MIDI messages and merges them with USB-MIDI in Core 0's MIDI router.

---

## 2. Front-Panel Sub-CPU (STM32G0 on Channel 4, `0x4002_2000`)

**Status:** **RX + LED TX implemented in `core0/src/panel.rs`** (protocol byte-verified from `App1_Main 0x600A_07B4..0x600A_0918` and `0x0102_52B0`).
- **RX wire format (verified):**
  - 4-byte binary packet (byte 0 bit 7 set): `cmd = word & 0x1F` (`1` = Release, `2` = Press), `btn = (word >> 8) & 0x7F` (`0x00..0x25`; 16 step pads are logical slots `0x20..0x2F` per `0x0102_564E`).
  - Or 10-byte Roland SysEx `F0 41 60 00 <msb> <b0..b3> F7` carrying the same 32-bit word.
- **TX wire format (`App1_Main 0x600A_07B4..0x600A_0918`):**
  - **Global LED brightness (`0x600A_08AE`, param `0xE3`):** `[0x80, 0x30, level & 0x7F, 0x00]` (default `0x0A`, sent in `PanelCh4::init()`).
  - **Set LED PWM channel (`0x600A_0884`, opcode `0x85`, `PanelCh4::set_led`):**
    ```text
    b0 = 0x85
    b1 = led_ch & 0x7F
    b2 = ((led_ch >> 7) & 0x07) | ((mode & 0x07) << 3) | (((val >> 7) & 1) << 6)
    b3 = val & 0x7F
    ```
    where `mode` (`0x6009_60A0`) is `0` = off, `1` = steady on, `2..=5` = Sub-CPU blink patterns, and `val` is 8-bit PWM brightness (`0..=255`).
  - **Complete 48-Slot / 100-Channel LED Table (`App1_Main 0x601D_0554`, `KitSlotNotifyDispatchSvc`):**
    Each logical slot `0x00..=0x2F` has `[id, start_ch, kind, count]`:
    - **Slots `0x00..=0x1B` (`kind = 0/1/3`, `count = 1`, PWM `0x00..=0x1B`): 28 Single-Color LEDs:**
      - `0x02` = `PLAY` (green, `kind=0`), `0x03`/`0x04` = Measure `<`/`>`, `0x05` = `REC`, `0x06..=0x09` = Track 1..4 Select, `0x0B..=0x0E` = 4 Knob Assign LEDs (`FILTER`/`MOD`/`FX`/`SOUND`), `0x11..=0x14` = 4 Pad Mode LEDs (`NOTE`/`SEQ`/`CHORD`/`SCATTER`), **`0x18..=0x1B` = 4 Measure LEDs (`MEASURE 1..4`)**.
    - **Slots `0x1C..=0x1F` (`kind = 5`, `count = 2`, PWM `0x1C..=0x33`): 4 Track Fader RGB LEDs** (`PanelCh4::set_fader_rgb`):
      - Fader `t` (`0..4`) owns **2 RGB LEDs = 6 consecutive PWM channels** `0x1C + t * 6 .. +5` (`0x1C..0x21`, `0x22..0x27`, `0x28..0x2D`, `0x2E..0x33`).
    - **Slots `0x20..=0x2F` (`kind = 5`, `count = 1`, PWM `0x34..=0x63`): 16 RGB Step Pads** (`PanelCh4::set_pad_rgb`):
      - Pad `n` (`0..16`) owns 3 consecutive PWM channels `0x34 + n * 3 + {0, 1, 2}` (`0x34..0x63`).
  - **Hardware-Verified Analog ADC Pot Map (`PanelEvent::Pot`, `cmd = 4` / `10`):**
    - `0x00` = Volume, `0x01..=0x04` = Faders 1..4, `0x05` = FX PRM, `0x06` = FX DEPTH, `0x07..=0x0A` = Control Knobs 1..4.
    - `0x0B` = `BATT_ADC` (battery voltage monitor, `App1_Main 0x6006_DEA4`), `0x0C` = `LED4V_ADC` (4 V LED rail monitor, `App1_Main 0x6006_DEAC`). Both report continuously and are filtered into atomics in `ver`.
  - **Alternate trigger LED command (`0x600A_0854`, opcode `0x86`):** Same packing with `b2 |= 0x04` (used for single-color/triggered indicator updates).
  - **LED off shorthand (`0x600A_08EE`):** Opcode `0x85` with `val = 0`.

**Remaining local-agent tasks:**
1. Record the remaining physical button & encoder IDs (`0x00..0x25`, plus encoder CW/CCW events) in `core0/src/panel.rs` using console logging while pressing each physical button, and map single-color indicator LED channel IDs (`0x00..0x33`).
2. Route all runtime LCD writes exclusively through `DISPLAY_CH` / `display_task` (retire `console::lcd_trace` once boot debugging is no longer needed).

---

## 3. QSPI0 `RPG69_C0C` Asset Reader (`0x4000_4000` / `0x4208_0000`)

**Ground truth (`docs/firmware_format_and_contents.md` §5.2, Boot ROM `0x0120_1E70`):**
- Physical QSPI0 NOR flash (32 MiB) partition map:
  - `0x0000_0000..0x000B_FFFF`: `App0` (**NEVER ERASE OR WRITE**)
  - `0x000C_0000..0x00FF_FFFF`: `App1_Main` + `mc-101-boot` (**NEVER ERASE OR WRITE**)
  - **`0x0100_0000..0x017F_FFB0` (8 MiB): `RPG69_C0C`** — standard Roland `"QSPI"` flat archive containing 12 read-only factory files (`tone_pcmx_cmn.bin`, `tone_pcmEx_*.bin`, `kit_pcmx_*.bin`, `init.lzs`).
- **Controller:** QSPI0 hardware registers at `0x4000_4000` / `0x4208_0000` (Boot ROM driver-state RAM is `0x4001_0000..0x4001_0200` — do NOT confuse with the QSPI0 controller).
- **Driver (`core0/src/qspi0.rs`, hardware-verified live):** Read-only 4-Byte Fast Read (`0x0C`) PIO reader (`Qspi0` in `hal::Peripherals`) with hard guard rejecting any read below `0x0100_0000` and zero write/erase opcodes. Live `ver` confirmed `"QSPI"` TOC headers on both `QSPI0` (`0x0100_0000` → `00200020/007FFFB0`) and `QSPI1` (`0x0040_0000` → `00200020/003FFF30`).
- **Local-agent friendly:** Once `qspi0.rs` reads `"QSPI"` at `0x0100_0000`, the TOC parser and `tone_pcmx` / `kit_pcmx` / `init.lzs` decoders live in `mc1r1-shared` and can be unit-tested on `x86_64` directly against `vendor/mc101_sys_v182/extracts/RPG69_C0C/`.

---

## 4. USB Composite Modes (`core0/src/usb.rs` + `core0/src/console.rs`)

**Status:** **Composite CDC-ACM + Class-Compliant USB-MIDI hardware-verified live at USB 2.0 High Speed** (`lsusb` + `amidi -l` → `IO hw:X,0,0 MC-1R1 debug MIDI 1`, bidirectional loopback + live Note-On/Off → Core 1 BMC DSP4 verified!).

**Ground truth (`docs/mmio_register_map.md` §35, hardware-verified in `core0/src/usb.rs`):**
- Keep `+0xFC = (1 << 24) | (1 << 2)` (never stamp interface count into `+0xFC`).
- Every CFG-RAM slot (`0x4006_2200 + slot*4`) MUST set **bit 7** (`1 << 7`, config-enable).
- **Bus-configured gate (`#820`):** Every USB endpoint task MUST wait `while !usb::bus_configured() { Timer::after_millis(50).await; }` before awaiting `read_packet`/`write_packet`, or pre-config `Disabled` errors busy-spin and starve `dev.run()`.
- **Non-blocking IN writes:** Wrap `midi.write_packet(...)` in a short timeout (`select(..., Timer::after_millis(20))`) so an unread host MIDI IN port never stalls MIDI OUT reception.
- **Verified EP Allocation (Active Composite CDC-ACM + USB-MIDI, 4 interfaces):**
  - `EP0`: Control (64 B, slot 1)
  - `EP12` IN (slotless): CDC-ACM Interrupt Notification
  - `EP3` OUT (slot 2) / `EP4` IN (slot 4): CDC-ACM Bulk Data (512 B HS) — `/dev/ttyACM0`
  - `EP5` OUT (slot 5) / `EP6` IN (slot 7): USB-MIDI Bulk Streaming (512 B HS) — ALSA rawmidi
  - **Free for future expansion:** `EP7` (slot 8), `EP8` (slot 9), `EP9` (slot 10), `EP10` (slot 11, mutually exclusive with EP12), and Isochronous `EP13` OUT (slots `12..21`) / `EP14` IN (slots `22..31`) for USB-Audio!
- **Storage Mode (hold `PROJECT` at boot):** Standalone USB-MSC (`EP3` OUT / `EP4` IN, 512 B HS).

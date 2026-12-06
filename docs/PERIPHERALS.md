# Remaining Phase 3 & Phase 4 Peripheral Specs

**Scope:** Ground-truth hardware contracts for the peripherals not yet fully wired in `mc-1r1/core0` and `mc-1r1/core1`: 5-pin DIN MIDI, Front-Panel LED TX & full key map, QSPI0 `RPG69_C0C` asset reader, and USB-MIDI / USB-Audio composite modes.

---

## 1. 5-Pin DIN MIDI (RX & TX)

**Ground truth (`docs/mmio_register_map.md` §18, §30; `shared/src/mmio/serial_chan.rs`):**
- DIN MIDI rides **serial channel 10** at `chan_cell_base(10) = 0x4005_6000` (owned by Core 1 in stock firmware; accessible via BMC MMIO).
- **Pinmux (`DIN_INIT_WRITES` in `serial_chan.rs`):**
  - `0x4002_6458 = 6`
  - `0x4002_645C = 1`
  - `0x4002_6A78 = 0x803`
  - **Minefield:** `0x4002_6458`/`645C` are adjacent to `0x4002_6468`/`646C` (power-off) — NEVER touch `0x6468`/`0x646C`.
- **IRQ:** `DIN_IRQ = 22` (`NVIC ISER0/ISPR0` bit 22 = `0x0040_0000` on Core 1; `RxByteToMidiRingPush` / STIR slot 1).
- **Open hardware probe (Pass 2 PoC):** Confirm the 5-word channel-10 baud/framing config (`0x4005_6000 + 0x00/0x04/0x0C/0x14/0x18`) for 31,250 baud 8N1 (in stock `idm1`, `DinLaneInit` receives these from `argv`; dumping live values under stock firmware or probing the baud divider closes this in one session).
- **Ownership in `mc-1r1`:** Core 0 (or Core 1 forwarding over Window A) parses raw MIDI bytes with a clean, host-tested 3-byte running-status MIDI parser in `mc1r1-shared` (handling Note On/Off, CC, Pitch Bend, Program Change, Clock `0xF8`/Start `0xFA`/Stop `0xFC`, Active Sensing `0xFE`, SysEx).

---

## 2. Front-Panel Sub-CPU (STM32G0 on Channel 4, `0x4002_2000`)

**Already landed in `core0/src/panel.rs`:**
- Pinmux, `NRST`/`BOOT0` reset sequence, 115,200 baud Channel 4 init, 4 boot-query packets, and RX parser (`0x81` Release / `0x82` Press + 10-byte Roland SysEx `F0 41 60 00 ... F7`).

**Remaining work (Pass 2 PoC + local-agent task):**
1. **Complete button & encoder ID map (`panel.rs`):** Record all physical MC-101 button IDs (16 step pads, Track 1–4 select/mute, Play/Stop/Rec, Value encoder CW/CCW + push, 4×4 knobs C1–C4 if multiplexed via Sub-CPU or ADC). Easy live console probe: log raw `PanelEvent` / SysEx bytes while pressing each control.
2. **LED TX packet format:** Inspect `App1_Main` callers of Channel 4 TX (`0x600A_0918`) in Ghidra/Capstone to extract the exact Sub-CPU LED update packet (pad RGB colors, transport/track LEDs) and implement `PanelCh4::set_led(id, r, g, b)` + `flush_leds()`.
3. **Remove `lcd_trace` dual-owner bypass (`core0/src/main.rs`):** Route all LCD writes exclusively through `DISPLAY_CH` and the single `display_task` owner.

---

## 3. QSPI0 `RPG69_C0C` Asset Reader (`0x4000_4000` / `0x4208_0000`)

**Ground truth (`docs/firmware_format_and_contents.md` §5.2, Boot ROM `0x0120_1E70`):**
- Physical QSPI0 NOR flash (32 MiB) partition map:
  - `0x0000_0000..0x000B_FFFF`: `App0` (**NEVER ERASE OR WRITE**)
  - `0x000C_0000..0x00FF_FFFF`: `App1_Main` + `mc-101-boot` (**NEVER ERASE OR WRITE**)
  - **`0x0100_0000..0x017F_FFB0` (8 MiB): `RPG69_C0C`** — standard Roland `"QSPI"` flat archive containing 12 read-only factory files (`tone_pcmx_cmn.bin`, `tone_pcmEx_*.bin`, `kit_pcmx_*.bin`, `init.lzs`).
- **Controller:** QSPI0 hardware registers at `0x4000_4000` / `0x4208_0000` (Boot ROM driver-state RAM is `0x4001_0000..0x4001_0200` — do NOT confuse with the QSPI0 controller).
- **Driver design (`core0/src/qspi0.rs`):** Read-only PIO/XIP reader supporting `find_entry(name) -> Option<(u32, u32)>` and `read_at(flash_off, buf)` with a hard compile-time/runtime guard refusing any write command and any read below `0x0100_0000`.
- **Local-agent friendly:** Once `qspi0.rs` reads `"QSPI"` at `0x0100_0000`, the TOC parser and `tone_pcmx` / `kit_pcmx` / `init.lzs` decoders live in `mc1r1-shared` and can be unit-tested on `x86_64` directly against `vendor/mc101_sys_v182/extracts/RPG69_C0C/`!

---

## 4. USB Composite Modes (`core0/src/usb.rs`)

**Ground truth (`docs/mmio_register_map.md` §35, hardware-verified in `core0/src/usb.rs`):**
- Keep `+0xFC = (1 << 24) | (1 << 2)` (never stamp interface count into `+0xFC`).
- Every CFG-RAM slot (`0x4006_2200 + slot*4`) MUST set **bit 7** (`1 << 7`, config-enable).
- **EP-zone law:**
  - Interrupt endpoints → **EP12** (slotless, register-driven).
  - Bulk endpoints → `SLOT_PAIRS` table (e.g., EP1/EP2 for MSC, EP3 OUT / EP4 IN for CDC-ACM or USB-MIDI).
  - Isochronous endpoints → **EP13 OUT / EP14 IN** (slots `0x0C/0x15` and `0x16/0x1F`, 524 B HS / 360 B FS).

### Two Clean USB Profiles (Selected at Boot)
Because the MC-101 has a fixed set of hardware endpoint slots, split USB into two clean profiles (selected via `/firmware/mc1r1.ini` or holding a panel button at boot):
1. **Dev Profile (default during development):** CDC-ACM Console (`EP3/EP4` + `EP12`) + USB-MSC (`EP1/EP2`) — already working at USB HS.
2. **Music Profile (Phase 4 target):**
   - **USB-MIDI** (class-compliant, Bulk `EP3 OUT / EP4 IN`) — standard 4-byte USB-MIDI Event Packets bridged directly to Core 0's `midi_router`.
   - **USB-Audio** (UAC1/UAC2 Isochronous `EP13 OUT / EP14 IN`, stereo first, expandable to 20-channel matching `0x4002_66xx` crossbar).
   - *(Optional)* CDC-ACM debug console on a spare bulk pair if endpoint slots permit, or switch back to Dev Profile via reboot/button.

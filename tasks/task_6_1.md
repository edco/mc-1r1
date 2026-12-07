# Task 6.1 — Hardware USB Audio Bridge (`0x4008_0900`) & `EP13`/`EP14` Isochronous Streaming

- **Files:** `mc-1r1/core0/src/usb.rs`, `mc-1r1/core0/src/usb_audio.rs` (new — descriptors, class requests, `0x4008_xxxx` bridge driver), `mc-1r1/core0/src/main.rs` (mode select), `mc-1r1/core1/src/` (USB Audio stem staging & return routing)
- **Depends on:** Task 2.2 (USB-MIDI), Task 4.1 (multi-DSP runtime), Task 4.4 (per-track mixer), Task 4.6 (Total FX & `MetPos`), Task 5.3 (`SystemConfig::usb_drv`, `usb_mix`, `d_usb_mixout`)
- **Vendor Oracle:** `SetConfHandler` / `USB_OnBusResetOrConnect` (`0x600A_AD74`, `0x600A_ADE6..EE`), `SetMidiIntfAssign` / `USB_OnSetInterface` (`0x600A_B480`, `0x600A_B4AC`/`B51E`/`B58C`), `SendDspCmdA` (`0x600A_AB34`), `SendDspCmdB` (`0x600A_AC0C`), `SendDspRateCmd` (`0x600A_AC40`), `GetIntfWord` (`0x600A_AD30`), `SrtrimCfgApplySvc` (`0x6002_3190`), HS Vendor Audio descriptor (`0x602C_A674..0x602C_A7A0`)
- **Reference Specs:** `mc101-rex-8track/8-track/8-TRACK.md` (§9.4, §10.10, §11.5–11.9), `mc-101-re/docs/mmio_register_map.md` (§35), `mc-1r1/docs/PERIPHERALS.md` (§4), `manuals/roland_mc_101_reference_manual_firmware_specification.md` (§"Complete System Audio & USB Routing Block Diagram", §"SYSTEM -> CTRL")

---

## Goal 1 — USB Audio Modes (`GENERIC` / `VENDOR`) & `0x4008_xxxx` Hardware Bridge

### Vendor Ground Truth & Pitfalls
- **Exact Hardware USB Audio Bridge Register Map (`0x4008_0000`, decompiled & literal-pool verified from `0x600A_AB34..0x600A_ACAE`):**
  - **IN Bridge (`EP14` Device -> Host, `SendDspCmdA` `0x600A_AB34`):**
    - `0x4008_0110` = `0x80 | (mode << 4) | sel` (bit 7 = valid; Vendor/Generic audio uses `mode=0, sel=1` -> `0x81`).
    - `0x4008_0910` = `0x02` (sub-mode byte), `0x4008_0914` = `0xFF`.
    - **`0x4008_0900`** = `(in_ch << 16) | intf_word`, where `in_ch` = **`2`** (Generic / Alt2), **`10`** (`0x0A`, MC-101 Vendor Alt1), **`20`** (`0x14`, MC-707 Vendor Alt1), **`8`** (mode 2), and `intf_word` (`GetIntfWord` `0x600A_AD30`) = **`0x8000`** (mode 0 Generic / mode 2) or **`0x8001`** (mode 1 Vendor; bit 15 = valid, bit 0 = 24-bit Vendor).
    - **IN Enable (`SetConfOn` `0x600A_ABC4`):** bitband `0x4301_2080 = 1` (**`0x4008_0904` bit 0 = 1**).
  - **OUT Bridge (`EP13` Host -> Device, `SendDspCmdB` `0x600A_AC0C`):**
    - `0x4008_0114` = `0x80 | (mode << 4) | sel` (`mode=0, sel=0` -> `0x80`).
    - `0x4008_0810` = burst/framing word: **`0x0100`** (Generic mode 0), **`0x0030`** (48 B, MC-101 Vendor), **`0x0048`** (72 B, MC-707 Vendor).
    - **`0x4008_0800`** = `(out_ch << 16) | intf_word` (also shadowed to RAM `0x602C_DC84`), where `out_ch` / FIFO param 3 = **`2`** (Generic / Alt2), **`4`** (MC-101 Vendor Alt1: `USB OUT - MIX` + `USB OUT - PC`), **`6`** (MC-707 Vendor Alt1), **`8`** (mode 2).
    - **OUT Enable / Disable (`SetSeqRun` `0x600A_ABC8` / `ClearConf` `0x600A_ABCC`):** bitband `0x4301_0080 = 1 / 0` (**`0x4008_0804` bit 0 = 1 / 0**).
  - **Sample-Rate & Run Flag (`SendDspRateCmd` `0x600A_AC40` / `ClearDspRunFlag` `0x600A_ACA8`):**
    - Checks negotiated speed via `(0x4006_2008 & 0x30000)`: if `0` (Full Speed), writes `0x4008_0210 = ((clk << 2) / 40000) | 0x8000_0000`; else (High Speed), writes `0x4008_0210 = ((clk * 9) / 10000) | 0x8000_0000` (where `clk` is queried from `0x4002_6030`).
    - Writes `0x4008_0388 = 4`, then sets bridge run bit via bitband **`0x4300_7008 = 1`** (`0x4008_0380` bit 2; cleared to `0` on unconfigure / `ClearDspRunFlag`).
    - In Generic mode (`mode == 0`) on `SET_CONFIGURATION(1)`, vendor also enables NVIC IRQ `104` (`0xE000_E10C = 0x100`, `0xE000_E28C = 0x100`; disabled via `0xE000_E18C = 0x100` on unconfigure).
- **Verified HS Vendor Audio Descriptor (`0x602C_A674..0x602C_A797`, MC-101 `VID 0x0582` / `PID 0x022B`, MC-707 `PID 0x0229`, 4 interfaces, `wTotalLength = 0x011A`):**
  - **Iface 0:** `FF/FF/00` (Vendor Audio Control, 0 EPs).
  - **Iface 1 (`AS1` OUT, `FF/02/02`):** Alt 0 = 0 EPs; **Alt 1** = 4 ch, 4 B subframe, 24-bit, `44100 Hz` (`44 AC 00`), **`EP 0x0D` (`EP13`)** Iso OUT Async (`bmAttr = 0x05`), `wMaxPacketSize = 0x006C` (`108 B`), `bInterval = 1` (125 µs microframe); **Alt 2** = 2 ch, `wMaxPacketSize = 0x0038` (`56 B`).
  - **Iface 2 (`AS2` IN, `FF/02/01`):** Alt 0 = 0 EPs; **Alt 1** = **`10 ch`** (`0x0A`, or `0x14` = 20 ch on MC-707), 4 B subframe, 24-bit, `44100 Hz`, **`EP 0x8E` (`EP14`)** Iso IN Implicit-Feedback (`bmAttr = 0x25`), `wMaxPacketSize = 0x0108` (`264 B`, or `0x020C` = `524 B` on MC-707), `bInterval = 1`; **Alt 2** = 2 ch, `wMaxPacketSize = 0x0038` (`56 B`).
  - **Iface 3 (Vendor MIDI, `FF/03/00`):** Alt 0 = Bulk `EP 0x03` OUT / `EP 0x84` IN (`512 B` HS); Alt 1 = Interrupt `EP 0x03` / `EP 0x84`.
- **`GENERIC` Mode (Class-Compliant UAC 1.0, `PID 0x026B`, Full Speed `bcdUSB 1.10`, byte-verified at `App1_Main 0x602C_A164..0x602C_A270`):**
  - **Device Descriptor (`0x602C_A164`, 18 B):** `bcdUSB = 0x0110`, `VID = 0x0582`, `PID = 0x026B`, `bMaxPacketSize0 = 64`.
  - **Config Descriptor (`0x602C_A178`, `wTotalLength = 249` / `0x00F9`, 4 interfaces, `bmAttributes = 0x80`, `bMaxPower = 500 mA`):**
    - **IF 0 (`Audio Control`):** 4 terminals (USB Streaming OUT/IN + Analog Speaker/Mic).
    - **IF 1 Alt 1 (`Audio OUT`):** `EP 0x0D` (`EP13 OUT`), 2 ch, 4-byte subframe, 32-bit @ `44100 Hz` (`44 AC 00`), `wMaxPacketSize = 360` (`0x0168`), `bmAttributes = 0x09` (Iso Adaptive), `bInterval = 1` (1 ms FS frame).
    - **IF 2 Alt 1 (`Audio IN`):** `EP 0x8E` (`EP14 IN`), 2 ch, 4-byte subframe, 32-bit @ `44100 Hz`, `wMaxPacketSize = 360` (`0x0168`), `bmAttributes = 0x05` (Iso Async), `bInterval = 1`.
    - **IF 3 (`MIDI I/O`):** Class-Compliant USB-MIDI `EP 0x03` OUT (`64 B` Bulk) / `EP 0x84` IN (`64 B` Bulk).
    - **String Descriptors:** `"Roland"`, `"MC-101"`, `"Audio OUT"`, `"Audio IN"`, `"MIDI I/O"`.
- **BMC USB Controller (`0x4006_2000`) Rules (`SrtrimCfgApplySvc` `0x6002_3190`, `mmio_register_map.md` §35):**
  - **CFG-RAM slots (`0x4006_2200 + slot*4`):** `EP13` OUT owns slots **`12..21`** (`0x0C..0x15`), `EP14` IN owns slots **`22..31`** (`0x16..0x1F`). Word = `ep | (dir<<4) | (type<<5) | (1<<7) | (mps<<19)` (`type = 1` for Isochronous; **bit 7 MUST be set**).
  - **NEVER stamp interface count into `0x4006_20FC`**; keep `0x4006_20FC` as verified `(1 << 24) | (1 << 2)` (or exact `SrtrimCfgApplySvc` type-2/4 fields for FS vs HS PHY select).
- **Default Boot Profile, One-Shot Music Override & MIDI SysEx Debug Tunnel (user-mandated dev workflow):**
  - **Keep Dev Profile (`CDC-ACM + USB-MIDI`) as the default boot profile** for the foreseeable future so `serial_send.py` / `acm_cli.py` live deploy remains unbroken out of the box.
  - **Single-Boot One-Shot Override (`RET_BLOCK` `0x2001_FF00`):** Reserve a tagged 32-bit slot in retained SRAM0 `RET_BLOCK` (`magic = 0x4D31_5553` `"M1US"`, `next_profile = 0` Dev / `1` Generic UAC1 / `2` Vendor UAC) that survives `AIRCR` soft reset. On boot, `core0` reads and **immediately clears** `next_profile = 0` before enumerating USB, so any reboot (or crash/watchdog reset) automatically returns to Dev Profile without locking out `ttyACM0`. Expose console command `usb next <dev|generic|vendor>` (followed by `reboot`) so both users and agents can test Music Profile for a single boot cycle.
  - **MIDI SysEx Debug Console Tunnel (works in BOTH Dev and Music Profiles):** Reuse the exact `shared::console::parse_command` command set over USB-MIDI SysEx (`EP3`/`EP4`, active in every non-MSC profile) using Non-Commercial Educational/Dev Manufacturer ID `0x7D` + `"M1"` (`0x4D 0x31`):
    - Host -> Device: `F0 7D 4D 31 <7-bit ASCII command line> F7` (e.g. `F0 7D 4D 31 72 65 62 6F 6F 74 F7` for `"reboot"`).
    - Device -> Host: `F0 7D 4D 31 <7-bit ASCII reply bytes, high bit stripped/escaped if needed> F7` (chunked cleanly into `<= 256 B` SysEx frames for multi-line `dump`/`peek` replies).
    - Wire this tunnel inside Task 2.1/2.2's SysEx router so `reboot`, `ver`, `peek`, `poke`, `dump`, `usb next ...`, and `c1` diagnostics remain reachable over `amidi` even when CDC-ACM is absent in `GenericAudioMidi` / `VendorAudioMidi` mode!

### Rust Design
- `core0/src/usb_audio.rs`:
  - `pub enum UsbProfile { DevCdcMidi, GenericAudioMidi, VendorAudioMidi }` — defaults to `UsbProfile::DevCdcMidi`; checks and immediately clears the one-shot `RET_BLOCK` (`0x2001_FF00`) override on boot (and optionally supports a future compile-time/config toggle once production-ready).
  - `pub struct UsbAudioBridge` encapsulating all `0x4008_xxxx` writes (`on_set_config(profile, high_speed, configured)`, `on_set_interface(iface: u8, alt: u8, profile)`).
  - Raw descriptor tables (verified `GENERIC` 249 B FS + `VENDOR` `0x011A` B HS) & `embassy_usb::Handler` intercepting `SET_INTERFACE` on Iface 1 (`AS1` OUT) and Iface 2 (`AS2` IN) to arm/disarm `0x4008_0800`/`0x4008_0900` immediately.
- `core0/src/usb.rs`: extend `program_hw_ep_table()` to support `EndpointType::Isochronous` on `EP13` (slot `12`) and `EP14` (slot `22`) with `1 << 7` config-enable and negotiated HS/FS MPS; add `BmcBus` hook to notify `UsbAudioBridge` on `INT_BUS_RESET` / `INT_SET_CONFIG`.
- `core0/src/console.rs` + `core0/src/midi.rs`: route `F0 7D 4D 31 ... F7` payloads directly into the shared `console::dispatch_cmd` buffer and stream ASCII output back as `F0 7D 4D 31 ... F7` USB-MIDI SysEx packets; add `usb next <dev|generic|vendor>` command writing `RET_BLOCK` (`0x2001_FF00`).

---

## Goal 2 — Core 1 Per-Track Stem Staging & Return Mixing

### Vendor Ground Truth & Pitfalls
- **Channel Mapping (Reference Manual §"Complete System Audio & USB Routing Block Diagram"):**
  - **USB IN (MC-101 -> Host, `10 ch` = `5` stereo pairs in Vendor mode, parameterized on `NUM_TRACKS`):**
    - `Ch 1–2`: `USB IN - MIX` (tapped per `USBMix` `PRE T-FX` or `POST T-FX`, scaled by `D.USB Mixout` `1..127` or `[VOLUME]` when `OFF`; includes Metronome only if `MetPos != MIXOUT`).
    - `Ch 3–4 .. Ch (2 + 2*NUM_TRACKS)`: `USB IN - TRACK 1..N` (tapped post-MFX/Scatter/EQ/Pan, pre-fader).
    - On MC-707 (`20 ch`): `Ch 19–20` = `EXT IN` (zeroed/silence on MC-101).
  - **USB OUT (Host -> MC-101, `4 ch` in Vendor / `2 ch` in Generic):**
    - `Ch 1–2`: `USB OUT - MIX` -> summed into Master Bus `PRE T-FX` or `POST T-FX` per `USBMix`.
    - `Ch 3–4` (Vendor only): `USB OUT - PC` -> `PC SCATTER -> PAN -> {Rec Source(PC), Delay/Reverb sends, Master Mix}`.
- **CRITICAL Hardware Minefields (verified in `8-TRACK.md` §10.10 & §11.5–11.9 and `TASKS.md`):**
  - **NEVER write `0x4002_6688`, `0x4002_66BC`, `0x4002_6468`, `0x4002_646C`, or unmapped `0x4002_6A3C`!** (MC-101 ESC2/BMC router slots have a silicon write-enable fuse masking bit 13 (`0x2C00` -> `0x0C00`), `0x4002_6468`/`646C` cause instant power-off, and `0x4002_6688`/`66BC` are streaming FIFOs, not router slots.)
  - **Do NOT rely on the retracted §10.7 "28-row T2 table" (`0x6109_B148`)** — `8-TRACK.md` §10.10 proved it is a diagnostic printer dump, NOT audio routing.
  - **Verified `DSP4` `IOMD0` Output Slots & DAI Bridge (`sdram1` DSP4 output microcode `0x610B_58D0..0x610B_594A` & `Core1DevRegSetup` `0x6103_238C`):**
    - `IOMD0[6020..6021]` = Stereo Analog DAC L/R (`DSP_SYS + 0x110` route).
    - `IOMD0[6080..6081]`, `IOMD0[6090..6091]`, `IOMD0[60A0..60A1]` = 3 stereo `IOMD0` pairs routed through the BMC DAI bridge registers (`DSP_SYS + 0x104 = 0x3800_8200`, `DSP_SYS + 0x10C = 0x3800_8000`) to/from the `0x4008_0800` / `0x4008_0900` USB Audio bridge. When first enabling live `GENERIC` / `VENDOR` audio streaming on-device, confirm individual channel-pair assignment across `6080..60BF` by injecting distinct test tones per slot and capturing `arecord` (zero prohibited-register writes needed).

### Rust Design
- `mc-1r1/dsp/master_bus.rs` & `core1/src/usb_audio_dsp.rs`:
  - Allocate stereo stem output slots in `IOMD0` (exact indices filled in once DAI/bridge mapping is verified) for `MIX` + `NUM_TRACKS` individual track stems, plus 2 stereo USB return input taps (`USB_OUT_MIX`, `USB_OUT_PC`).
  - Handle `C0Cmd::SetParam` updates for `USBMix` (`PRE`/`POST T-FX`), `D.USB Mixout` (`OFF` -> tracks analog volume scalar, `1..127` -> fixed linear gain), and `MetPos` via ramped `DPC4` coefficients.

---

## Verification & Unit Tests
- **Host tests (`cargo test -p mc1r1-shared --target x86_64-unknown-linux-gnu`):**
  - Validate Vendor HS (`wTotalLength = 0x011A`, 4 interfaces, `EP 0x0D` `108/56 B`, `EP 0x8E` `264/56 B` or `524 B` for 20-ch), Generic FS (`wTotalLength = 0x00F9` / `249 B`, `PID 0x026B`, `EP 0x0D`/`0x8E` `360 B`, `EP 0x03`/`0x84` `64 B`), `0x4008_0800`/`0x4008_0900` word-packing helpers (`(ch << 16) | intf_word`), `RET_BLOCK` one-shot override consume-and-clear, and `F0 7D 4D 31 ... F7` SysEx debug tunnel framing/chunking.
- **On-device verification (`make -C mc-1r1 package` + deploy):**
  - Default boot: verify Dev Profile (`CDC-ACM` + `USB-MIDI`) enumerates by default; test `F0 7D 4D 31 76 65 72 F7` (`"ver"`) over `amidi` and verify SysEx reply matches `acm_cli.py "ver"`.
  - One-shot `GENERIC` boot (`usb next generic` + `reboot`): verify Linux ALSA / macOS CoreAudio enumerates `0582:026B` 2-ch 44.1 kHz stereo audio + USB-MIDI (`aplay`/`arecord` clean loopback, zero xruns); send `F0 7D 4D 31 72 65 62 6F 6F 74 F7` (`"reboot"`) over `amidi` and confirm the next boot automatically returns to Dev Profile (`ttyACM0` back).
  - One-shot `VENDOR` boot (`usb next vendor` + `reboot`): verify `lsusb` enumerates `0582:022B` HS 4-interface composite; capture 10-ch `44100 Hz` (`arecord -c 10 -r 44100 -f S32_LE`) while playing distinct tones on Tracks 1–4, confirming isolated stems on Ch `3–10`, downmix on Ch `1–2`, `USBMix` `PRE`/`POST T-FX`, and `D.USB Mixout` independence from `[VOLUME]`; verify SysEx console `"reboot"` returns cleanly to Dev Profile.
  - Stream host audio into `USB OUT - MIX` (Ch 1–2) and `USB OUT - PC` (Ch 3–4) and verify clean playback/routing with zero dropouts or prohibited-register faults.

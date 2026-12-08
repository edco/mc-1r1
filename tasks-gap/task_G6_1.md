# Task G6.1 — USB Audio Streaming: ISO Pump, Profile Selection, Channel Map, Rate Switching

- **Severity:** P0
- **Relates to:** Task 6.1 (`shared/src/usb_audio_desc.rs`, `core0/src/usb_audio.rs`, `core1/src/usb_audio_dsp.rs`) — same scope, unfinished depth
- **Depends on:** G4.7 (routing taps), G1.5 (project state), G1.4 (`UsbAudioMap`)
- **Blocks:** G7.4 (USB storage mode co-existence), G8.2
- **Files:** `core0/src/usb_audio.rs`, `core0/src/console.rs`, `core0/src/usb.rs`, `core1/src/usb_audio_dsp.rs`, `shared/src/usb_audio_desc.rs`
- **Spec sources:** manual §Complete System Audio & USB Routing Block Diagram
  (line 1558+), §System Settings (`USBMix`, `D.USB Mixout` v1.60, `SyncOut USB`),
  §Recording (`REC SOURCE: MIXOUT`), the verified descriptor constants in
  `shared/src/usb_audio_desc.rs` (config lengths 249 / 282, PIDs, bridge words),
  PLAN.md §5.6

## What already exists (verified)

- `usb_audio_desc.rs`: `UsbProfile { None=0, GenericAudioMidi=1, VendorAudioMidi=2 }`,
  the RET-block word (`0x2001_FF40`, magic `M1U\0`), `bridge_in_word`
  (`0x4008_0900`), `bridge_out_word` (`0x4008_0800`), `cfg_ram_iso_word`
  (`0x4006_2200 + slot*4`), Roland VID `0x0582`, PIDs `0x026B`/`0x022B`,
  `build_generic_config_desc()` (249 B) and `build_vendor_config_desc(in_ch)`
  (282 B, 4 interfaces: vendor AC; AS1 OUT alt1 = 4 ch (108 B MPS) / alt2 = 2 ch
  (56 B); AS2 IN alt1 = 10 ch (264 B) **or** 20 ch (524 B) / alt2 = 2 ch; vendor
  MIDI bulk `0x03` OUT / `0x84` IN 512 B).
- `core0/src/usb_audio.rs`: `UsbAudioBridge::on_set_config` (bitband writes
  `0x4301_0080`/`0x4301_2080`, `ClearDspRunFlag 0x4300_7008`) and
  `on_set_interface(alt)`; `UsbAudioHandler` implements the embassy `Handler`
  hooks. **Nothing constructs it** (grep: zero users outside its own file).
- `core0/src/usb.rs:609 configure_iso_audio_eps(out_mps, in_mps)` programs
  EP13 OUT / EP14 IN iso in config RAM.
- `core1/src/usb_audio_dsp.rs` is 38 lines with `IOMD0_STUB_BASE = 0x4113_C080`
  and a gain accessor — a placeholder.

## Gap in current code

**No audio ever streams.** The built device is CDC-ACM + 1×1 MIDI
(`console.rs:227`: `MidiClass::new(&mut builder, 1, 1, 512)`), so profile 1/2
descriptors are never served; **there is no isochronous data pump** (no frame
loop, no endpoint buffer, no sample packing), **no channel map** to the routing
taps (G4.7), **no rate switching / clocking** (44.1/48 kHz, HS microframe
scheduling, sample-rate feedback), **no `USBMix` PRE/POST T-FX tap selection**,
**no `D.USB Mixout`** (v1.60: `OFF` = follow `[VOLUME]`, `1–127` = fixed),
**no `PC SCATTER` path** for `USB OUT - PC` (host OUT Ch 3–4 → scatter → pan),
and **no REC SOURCE taps** (`MIXOUT` etc., manual §Recording).

Consequences: no audio interface, no recording to a DAW, no stem recording,
no USB-MIDI + audio composite device like the stock unit.

## Required behavior

1. **Profile selection at boot/RET**: honor the RET-block profile word
   (`usb_audio_desc::decode_ret_word`) and the STORAGE-MODE gesture (G7.4):
   build CDC+MIDI (dev), GENERIC Audio+MIDI (1), VENDOR Audio+MIDI (2),
   MSC (G7.4) — one builder, per-profile descriptor set, with the verified
   config lengths and endpoints.
2. **ISO pump**: an embassy task pair driving EP13 OUT (host→device) and
   EP14 IN (device→host) at the negotiated MPS, packing/unpacking interleaved
   16/24-bit PCM into/from fixed buffers, with drift absorption by the
   **audio-side** resampler/elastic buffer (never by slipping frames), and
   feedback (implicit HS) handled per the controller census notes
   (`mc-101-re/docs/system_architecture_and_boot_flow.md`, `shared/src/mmio/`);
   `configure_iso_audio_eps` is the entry point).
   Hard law: no allocation, no blocking FS calls on the ISO path; gate on
   `usb::bus_configured()`; respect the existing IN-write timeout law (TASKS.md
   minefield) so a stalled host cannot stall audio.
3. **Channel map** (project-controlled, pushed via `UsbAudioMap`, G1.4, from
   the G4.7 routing table):
   - IN: `MIX` = Ch 1–2, `TRACK1–4` = Ch 3–10 (stem mode), with
     `USBMix: PRE T-FX / POST T-FX` selection;
   - OUT: `MIX` = Ch 1–2, `PC` = Ch 3–4 (with the `PC SCATTER` + pan path),
     2-channel low-latency alt-setting (alt2) support;
   - 10-channel and 20-channel IN alt settings (descriptor supports both).
4. **Rate/latency**: 44.1/48 kHz selection, HS frame scheduling, a documented
   buffer depth (samples), measured round-trip latency, and glue-free behavior on
   suspend/resume, bus disconnect, alt-setting changes, and profile switches
   (never leave the DSP run flag set with a dead stream: `ClearDspRunFlag`
   pairing in `on_set_config` must be total).
5. **Rec taps**: `REC SOURCE` (`MIXOUT`, per-track, PC IN) feeds both the looper
   (G4.5) and the USB IN streams, honoring “`POST T-FX` excludes computer
   audio” as the manual states.
6. **`core1/src/usb_audio_dsp.rs` becomes real**: IOMD0/DSP-side stream endpoints
   connected to the routing table, replacing the stub gain accessor.

## Acceptance gates

- [ ] Host: descriptor tests — built config descriptors are byte-identical to the
      verified captures (249 B / 282 B), total-length/endpoint/alt fields
      consistent, and `in_ch = 10` vs `20` produce the documented MPS words.
- [ ] Host: packing tests — interleaved PCM pack/unpack round-trip at 16/24-bit,
      2/4/10/20 ch, and the elastic-buffer model is continuous (no gap/overlap)
      under a ±0.1 % clock-drift simulation for 10 minutes of simulated frames.
- [ ] Device: `lsusb`/`dmesg` on Linux and the Windows/UAC driver accept profile 1
      and 2 (class-compliant + vendor), enumeration stable across 100
      connect/disconnect cycles, no bus errors.
- [ ] Device: a DAW sees `IN 1–10` / `OUT 1–4`, records the mix on Ch 1–2, and
      4 isolated track stems on Ch 3–10 (stem mode) — verified silent on
      non-selected stems (G4.7 gate).
- [ ] Device: round-trip latency measured (loopback `OUT 1` → `IN 1`) within the
      documented budget at 48 kHz; `USBMix: POST T-FX` shows FX,
      `PRE T-FX` does not; `D.USB Mixout: 100` is independent of `[VOLUME]`.
- [ ] Device: suspend/resume, host sleep, and unplug during playback recover
      cleanly (no DSP run-flag latch, no Core 0 panic, audio resumes; 30-cycle
      soak).

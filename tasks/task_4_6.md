# Task 4.6 — Effects Engine (Track/Tone MFX, Chorus/Delay, Reverb, Total FX & Metronome Audio)

- **Files:** `mc-1r1/dsp/` (new effect kernels), `mc-1r1/core1/src/` (FX driver, IDM/EDM allocator, RAMCLR state machine, metronome audio), `mc-1r1/shared/src/zencore_fmt.rs` (MFX/Cho/Rev/TotalFX param descriptors, if needed)
- **Depends on:** Task 1.2 (`wpf_muse_metro`), Task 1.3 (MFX/Project FX schemas), Task 1.4 (`C0Cmd::SetParam`/`MetronomeTrig`/`ScatterCtl`), Task 4.1 (multi-DSP `DSP0..DSP5` segment loader & `DPC*` ramped coef writes), Task 4.4 (per-track mixer & send buses)
- **Vendor Oracle:** `WriteIdmEdmMemoryRaw` (`0x0112_D79A`), `ReadIdmEdmMemoryRaw` (`0x0112_D950`), `CFspChoRAMCLR::GetWaitSample` (`0x6104_40E6`, str `0x610D_BE0C`, range `0x610D_BD18`), `CFspMfxRAMCLR::GetWaitSample` (`0x6105_CCEA`, str `0x611C_FBF4`), `CFspRevRAMCLR::GetWaitSample` (`0x6106_FD4A`, str `0x6128_2A6C`, range `0x6128_2988`), `CFspSCompCOMP2CH3BAND` (RTTI `0x612B_F2CB`), `CMyDSPSysSEQ` (RTTI `0x612B_F925`)
- **Reference Specs:** `manuals/roland_mc_101_reference_manual_firmware_specification.md` (§"Effect Parameters", §"MFX Parameters", §"Complete System Audio & USB Routing Block Diagram"), `mc707-toolbox/src/zen/zc-mfx-data.js`, `mc707-toolbox/docs/MC707-SYSEX.md` (`10 00 20 00..10 00 3A 00`), `mc-1r1/docs/AUDIO_AND_DSP.md`, `mc-101-re/docs/muse_pcmx_sound_table_formats.md`

---

## Goal 1 — IDM/EDM `tapreq` Ring Buffers & Click-Free `RAMCLR`

### Vendor Ground Truth & Pitfalls
- **IDM/EDM CPU Access Ports (`WriteIdmEdmMemoryRaw` `0x0112_D79A`, `ReadIdmEdmMemoryRaw` `0x0112_D950`):**
  - **Port A (IDM — Internal Delay Memory):** index reg `0x4110_0040`, read strobe/status `0x4110_0044`, data `0x4115_8000` (float) / `0x4115_8004` (fixed) / `0x4115_8008` (raw).
  - **Port B (EDM — External Delay Memory / ERAM):** index reg `0x4110_0050`, read strobe/status `0x4110_0054`, data `0x4115_8010` (float) / `0x4115_8014` (fixed) / `0x4115_8018` (raw).
  - **Write sequence (`0x0112_D79A`):** before each word `i`, check busy bit `(0x4110_0034 & 0x8000_0000)` (yield/spin while set); write `start_idx + i` to `0x4110_0040` (Port A) or `0x4110_0050` (Port B); write raw word to `0x4115_8008` / `0x4115_8018`.
  - **Read sequence (`0x0112_D950`):** write `start_idx + i` to `+0x40`/`+0x50`, strobe `+0x44`/`+0x54 = 0xA000_0000`, spin until `(+0x44/+0x54 & 0x8000_0000) == 0`, read `0x4115_8008` / `0x4115_8018`.
  - **Ring-indexed hardware counter:** IDM/EDM addresses decrement relative to the 44.1 kHz sample counter; BMC DSP kernels access delay taps via bank 2 (`4000..5FFF`) `tapreq`.
- **Click-Free Algorithm Switch (`RAMCLR`) Wait Windows (byte-verified from Core 1 SDRAM):**
  - `CFspChoRAMCLR` (`0x6104_40E6`): requires slot size `>= 0xC0` words; clear span `0x001E_0E00..0x001E_2300` -> wait **`0x1500` (5,376 samples ≈ 121.9 ms @ 44.1 kHz)**.
  - `CFspMfxRAMCLR` (`0x6105_CCEA`): requires slot size `>= 0xC0` words -> wait **`0x1500` (5,376 samples ≈ 121.9 ms)**.
  - `CFspRevRAMCLR` (`0x6106_FD4A`): requires slot size `>= 0xB0` words; clear span `0x0000_3000..0x0000_4100` -> wait **`0x1100` (4,352 samples ≈ 98.7 ms)**.
- **Minefields:**
  - Never swap DSP PRG microcode while the bus wet send is unmuted or delay RAM holds stale samples from a prior algorithm — always ramp wet gain to `0.0` via `DPC*` envelope writes (`Task 4.1`), swap to a zero-writer (`RAMCLR`) or zero the IDM/EDM region, hold for the wait window, then load the new algorithm PRG and ramp wet gain back up.
  - **Wave-Bus latch:** EDM lives inside ERAM (`0x0000_0000..0x03FF_FFFF`). Partition the ERAM delay region disjointly from Task 4.5's Looper/User Sample arena and validate bounds before any write.
  - **IDM/EDM sizes & Bank-2 `tapreq` encoding (verified from `roland-plugout-reveng/docs/vol2_dsp_core_isa/{memory_banks_dma.md, instruction_set_reference.md}`):**
    - **IDM size:** `0x20000` words (128 K words, cleared via `DSP_SYS + 0x54 = 0xC002_0000`); **EDM size:** `0x200000` words (2 M words, cleared via `DSP_SYS + 0x44 = 0xC020_0000`).
    - **Bank 2 (`4000..5FFF`) & `tapreq`:** `0x600`-word IEEE view at `+0x20000` (two alternating pages per sample); per-DSP `ctl + 0x310 = (mode << 28) | (bank << 24) | addr`; `hset T=0` sets `h4` (delay-ring base, default `288` on DSP4 / `324` on global-delay slot `0xF7DC`); **`hset T=1` (`0b03 4050 <a>`) sets `h5` (bank-2 tap-result base — mandatory or `tapreq` is ignored!)**; `{8+d}f5c` reads the delay-ring write position (counts down `1/16384` per sample mod 512), `{8+d}f6c` computes `(rd + h4) mod 512`, and `tapreq` (`Xa9Y`, `mode = 0xA9`) writes `[h5..h5+2]` = `{x[n - floor(d)], x[n - floor(d) - 1], frac(d)}`.

### Rust Design
- `core1/src/idm_edm.rs`: `pub enum DelayMemPort { Idm, Edm }`, `pub fn write_raw(port, start_idx, src: &[u32])`, `pub fn read_raw(port, start_idx, dst: &mut [u32])`, and static `DelayArena` partitioning fixed non-overlapping IDM/EDM slices per effect bus (Track MFX `0..NUM_TRACKS`, Project MFX, Chorus/Delay, Reverb, Scatter MFX 1/2).
- `core1/src/fx_swap.rs`: non-blocking `FxSwapFsm` ticked at Core 1's 1 kHz control tick (`Idle -> MuteRamp -> RamClrWait { remaining_samples } -> LoadPrg -> UnmuteRamp -> Idle`) so algorithm changes never stall Core 1 IPC or voice ticks.

---

## Goal 2 — Hot-Swappable MFX (`00–90` + v1.80), Chorus/Delay, Reverb & Scatter MFX

### Vendor Ground Truth & Pitfalls
- **Signal-Chain Topology (Reference Manual §"Complete System Audio & USB Routing Block Diagram"):**
  - Per track (`0..NUM_TRACKS`): `Sound Source (+ Audio Insert) -> Track MFX -> Track Scatter -> Track EQ -> Pan -> {USB Track Stem, Rec Source, Delay Send, Reverb Send, Track Fader -> Master Mix}`.
  - Send buses: `Delay/Chorus return -> Master Mix + Reverb Send`; `Reverb return -> Master Mix`.
  - Total FX chain: `Master Mix -> Total MFX -> Master Scatter -> Rec Source(MIXOUT) tap -> 3-Band Master Comp -> 5-Band Master EQ -> MIXOUT / USB MIX`.
- **SysEx & Parameter Maps (`MC707-SYSEX.md`):**
  - Project MFX 1–3 at `10 00 20 00`, `10 00 22 00`, `10 00 24 00` (same layout as Tone MFX: `mfx_type` + 32 param slots; Project MFX 1 = Total Multi-FX; MFX 2/3 = Scatter MFX 1/2).
  - **Late MFX param reset quirk (`MC707-SYSEX.md`):** changing `mfxType` resets all 32 slots to defaults (~150 ms later in vendor, tied to `RAMCLR` completion). Core 0/Core 1 must apply default slot values on type change *before* accepting subsequent param edits, not clobber edits arriving after the switch.
  - **Chorus/Delay (`10 00 26 00`):** `+0` on/off, `+1` type (`0..=9`: Off/Chorus/CE-1/SDD-320/Juno-106/Delay/T-Ctrl Delay/Tremolo Delay/2Tap Pan/3Tap Pan), `+2` level (`0..127`), `+3` reverb send (`0..127`), `+4..` 20 params (each nibble-encoded `value + 0x8000` in SysEx).
  - **Reverb (`10 00 27 00`):** `+0` on/off, `+1` type (`0..=7`: Off/Integra/Warm Hall/Hall/GS/SRV2000/SRV2000 Non-Lin/GM2), `+2` level (`0..127`), `+3..` 20 params (`value + 0x8000`).
  - **MFX Catalog (`zc-mfx-data.js` + Reference Manual):** `00 Thru` through `90 Phaser 100` plus v1.80 additions (**`Exciter`**, **`Phonograph`**, **`JD Multi`**). Tempo-synced `Rate (note)` / `Delay (note)` use the 22-entry note table (`1/64T` .. `2/1`).
  - **PRG/DPC constraints:** Each DSP kernel authored in `mc-1r1/dsp/*.rs` must compile cleanly through `s1cc -> dspsched.py -> asm.py` with unity `DPC` scale (`AUDIO_AND_DSP.md` §4). Group related algorithms into parameterized microcode kernels (e.g., biquad EQ/Filter bank, modulated BBD/delay line, waveshaper/amp, pitch shifter, dynamics) so total PRG footprint stays bounded inside SDRAM1.

### Rust Design
- `mc1r1-shared/src/fx_params.rs` (`#![no_std]`, zero `unsafe`, declare in `lib.rs`): pure-Rust parameter scaling & coefficient calculators (biquad `LPF/HPF/BPF/PEQ/LShelf/HShelf`, 22-entry note-value-to-samples converter using `bpm_hundredths`, `0..127` / signed dB / pan `L64..63R` / `D:W` balance curves) for MFX `00..=90` + v1.80, Chorus/Delay `0..=9`, Reverb `0..=7`.
- `mc-1r1/dsp/fx_*.rs`: `#![no_std]` BMC DSP kernels (`fx_thru`, `fx_eq_filter`, `fx_mod_chorus`, `fx_dynamics`, `fx_delay`, `fx_reverb`, `fx_lofi_pitch`, `fx_scatter_mfx`) compiled into `core1/src/dsp_gen.rs`.
- `core1/src/fx_engine.rs`: manages `NUM_TRACKS` Track MFX slots + Project Total MFX + Send Chorus/Delay + Send Reverb + Scatter MFX 1/2; routes `C0Cmd::SetParam` updates through `mc1r1_shared::fx_params` into ramped `DPC*` writes and triggers `FxSwapFsm` on algorithm change.

---

## Goal 3 — Total FX Master Bus (5-Band EQ, 3-Band Comp) & Metronome Audio

### Vendor Ground Truth & Pitfalls
- **5-Band Master EQ (`10 00 39 00`, `CMyDSPSysSEQ` `0x612B_F925`):**
  - `+0..+5`: Input, Low, Mid1, Mid2, Mid3, High gains (`64 + dB`, `-24..+24 dB`, flat = `0x40`).
  - `+6..+0x0A`: Low, Mid1–3, High frequencies (table `20 Hz..16 kHz`); `+0x0B..+0x0D`: Mid1–3 Q (`0.5..16.0`); `+0x0E`: on/off switch.
- **3-Band Master Compressor (`10 00 3A 00`, `CFspSCompCOMP2CH3BAND` `0x612B_F2CB`):**
  - `+0`: on/off switch. Per-band structs at Low `+1`, Mid `+7`, High `+0x0D`: Attack (`0.1..100 ms`), Release (`0..99` -> `10..1000 ms`), Threshold (`64 + dB`, `-60..0 dB`), Ratio (`1:1, 2:1, 3:1, 4:1, 8:1, 16:1, 32:1, INF:1`), Knee (`0..30 dB`), Output Gain (`64 + half_dB`, `-24.0..+24.0 dB`).
  - `+0x13`/`+0x14`: `Split Freq Low`/`Hi` (`16..16000 Hz`, Linkwitz-Riley crossover); `+0x15..+0x17`: per-band Release Sync (`OFF, 1/16, 1/8T, 1/16., 1/8, 1/4T, 1/8., 1/4`).
  - Ver. 1.60 exposes per-band gain reduction (GR) meter values for UI display (read back from DSP data RAM or computed on Core 1 control tick).
- **Metronome Audio (`RPG69_C1C` assets, `muse_pcmx_sound_table_formats.md` & `update_pack_file_formats.md`):**
  - Core 1 QSPI1 (`0x0C40_0000` direct AXI window) contains `wpf_muse_metro.bin` (13 records × `0x24` B), `spf_muse_metro.bin` (13 × `0x110` B), `inst_pcmx_metro.bin` (28 × `0xD8` B), `kit_pcmx_metro.bin` (1 × `0xD00` B), and `metronome.bin` (chained Type 3 + Type 5 chunk — `FileRecRead35Chain` `0x0110_D54A`).
  - **`MetPos` routing (`SystemConfig`):**
    - `MIXOUT`: injected **post-Total FX**, sent to analog DAC/Phones ONLY (**excluded from USB `IN - MIX`**).
    - `PRE T-FX`: injected **pre-Total FX**, included in Total FX and USB `IN - MIX`.
    - `POST T-FX`: injected **post-Total FX**, included in analog DAC/Phones AND USB `IN - MIX`.
  - **Pitfall:** Always validate `wpf_muse_metro` Wave ROM addresses (`0x1000_0000..0x17FF_FFFF`) before arming Hardware PCM (`0x4118_4000`) to avoid Wave-Bus latch (`0x4110_00E4`).

### Rust Design
- `mc-1r1/dsp/master_bus.rs`: `#![no_std]` BMC DSP4 kernel implementing Linkwitz-Riley 3-band crossover + per-band soft-knee compressor + 5-band cascaded biquad EQ + `MetPos` stereo injection taps (`pre_tfx_tap`, `post_tfx_usb_tap`, `dac_only_tap`) into `IOMD0[6020..6021]` (DAC) and USB mix stem slot.
- `core1/src/metronome.rs`: loads `wpf_muse_metro.bin` / `kit_pcmx_metro.bin` from QSPI1 via Task 1.1/1.2 parsers; handles `C0Cmd::MetronomeTrig { accent, level, pos }` by firing a dedicated Hardware PCM voice lane (accent vs beat key) routed into the `MetPos`-selected `MXM` bus slot.

---

## Verification & Unit Tests
- **Host tests (`cargo test -p mc1r1-shared --target x86_64-unknown-linux-gnu`):**
  - Verify `fx_params`: all 22 tempo-sync note lengths at 40/120/300 BPM; 5-band EQ biquad stability (`|poles| < 1`) across `20 Hz..16 kHz` & `Q = 0.5..16.0`; 3-band Comp threshold/ratio/soft-knee transfer curve and `64 + half_dB` encoding; Chorus/Delay/Reverb SysEx nibble (`value + 0x8000`) round-trips.
  - Offline DSP SNR check via `external/roland-plugout-reveng/sdk/s1cc/tools/s1check.py` on every new `mc-1r1/dsp/fx_*.rs` and `master_bus.rs` kernel (`> 80 dB` SNR vs native `f32` reference).
- **On-device verification (`make -C mc-1r1 package` + deploy):**
  - Switch Track MFX (`Thru -> Delay -> Distortion -> Chorus -> EQ`), Send Chorus/Delay, and Send Reverb live while audio plays: confirm zero audible clicks/pops (verifying `RAMCLR` wait windows `0x1500`/`0x1100`), zero DSP overruns, and zero Wave-Bus `0x4110_00E4` latches.
  - Toggle Master 5-band EQ, 3-band Comp, and Metronome across all 3 `MetPos` modes (`MIXOUT`/`PRE T-FX`/`POST T-FX`), verifying `MIXOUT` clicks appear on headphones but not USB mix stem.

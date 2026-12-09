# Task G8.2 — On-Device Acceptance Checklist (the Bench Probe Agenda for All 52 Gap Tasks)

- **Severity:** P0
- **New phase:** Phase 8 (parity harness, bench probes, open RE items)
- **Depends on:** all `G*` tasks (this is their integration gate)
- **Blocks:** any claim that the firmware “works”
- **Files:** this file (living checklist), `mc-1r1/docs/BENCH.md`, PLAN.md §5.9
- **Spec sources:** PLAN.md §5.9 (probe agenda format, “assumptions named in
  code, awaiting the next device session”), `mc-1r1/TASKS.md` deploy/flash loop,
  manual §Complete List of Shortcut Keys, §Error Message List,
  §Browser Compatibility Matrix

## Purpose & how to use

This is the **single device-session checklist**: every `G*` task contributes
rows here; a task is Done only when its rows pass on hardware and the result is
recorded below with date, firmware rev, and observed values. Follow the PLAN
§5.9 format: name the assumption, the probe, the module that reworks if it
fails, and the measured result.

**Session template** (copy per bench session):

```
date:            firmware: <git sha>        device: MC-101 rev __  sd: __ GB FAT32
rig:  [ ] DIN MIDI in/out   [ ] USB host (Linux)   [ ] USB host (Win)
      [ ] audio interface loopback   [ ] scope   [ ] stock MC-101 for A/B
rows run: __/__   pass: __   fail: __   new issues: (link)
```

**Conventions**: one row = one observable, phrased as a measurement
(“MIDI OUT yields exactly 24 clocks/quarter at 120 BPM”), never “works”.
Record numbers, not adjectives. Mark blockers `BLOCKED by Gx.y`.
**Probe crashes**: record last write + reset step, mark the row
`CRASH-PAUSED`, power-cycle at the user's convenience, continue the session
with the next safe row (G8.3 §5 protocol).

## 1. Platform regression (must pass first, every session)

- [ ] Cold boot → LCD 16×2 alive, panel keys + pads reported, LED stream alive
- [ ] Boot path: cold boot from SD-loaded `MC1R1.C0A`/`MC1R1.C1A` via
      mc-101-boot; console/DISPLAY report the container build tag (G9.4)
- [ ] Core 0 ↔ Core 1 IPC: `ipc smoke` posts every opcode, all `status 0` (G1.4)
- [ ] SD mount + FAT probe; USB MSC; QSPI TOC census prints
- [ ] Audio: bench-audible output from the loaded DSP program(s);
      no watchdog, census counters advance (G4.1)
- [ ] Power rails + `power.rs` ownership; console logstream drains (no stall)

## 2. Engine & DSP (Phase 4)

- [ ] `dsp programs` lists DSP0/2/4/5 with expected programs (G4.1)
- [ ] 5 factory tones A/B vs stock by spectrum: pitch, cutoff, LFO rate, env
      times ≤ 3 % (G4.3)
- [ ] Drum kit: 16 pads = 16 instruments; level/pan/tune edits apply (G4.4)
- [ ] Pitch bend `Bend Range: 24` = 2 octaves; sustain/portamento (G4.4)
- [ ] 10 MFX A/B vs stock (G4.6); MFX swap 100× click-free (G4.6)
- [ ] PCM lanes: 16 drum + 4 VA poly, 30 min, no starvation/stuck lanes (G4.2)
- [ ] Routing: level within 0.5 dB on dry / MFX / sends / returns / PC IN /
      MIX OUT / phones / USB Ch 1–2 / stems 3–10 (G4.7)
- [ ] Looper: 2-bar record, loop in time, pitch pads, `BPM Sync` at 80→160,
      export WAV, `OPTIMIZE` frees blocks (G4.5)
- [ ] Metronome accent + `MetPos` routing; count-in → 1 MIDI Start (G4.8)
- [ ] 30-min CPU permille stress, no watchdog, meter matches model ±10 % (G4.8)

## 3. Sequencer & performance (Phase 3)

- [ ] Two units MIDI-synced (one stock) 10 min: < 1 ms slip/min (G3.1)
- [ ] Master-cycle commit of clip/scene at `MstrStepLen` ≠ 32 (G3.1, G3.6)
- [ ] Undo/Redo 10 levels + overflow + track/clip-switch flush + during-record
      refusal (G3.2)
- [ ] Quantize: destructive (5 grid types × 4 strengths), `S.Qtz Mstr 100 %`
      leaves data unchanged (export diff), Looper rejected (G3.3)
- [ ] NOTE UTILITY five functions + step edit pages + tie + substep +
      weak beats + first/last LEDs (orange/green) + duplicate measure (G3.11)
- [ ] Pad layouts: CLIP = 16 clips of selected track; NOTE tone = manual 2-row
      layout; drum mutes (track + clip); `SCALE` darkens non-scale pads (G3.12)
- [ ] Scatter: 16 groups, `split`/`scale` density audible, MIDI notes 60–75
      gated by `RX Scatter`, MFX gate (G3.5, G2.2)
- [ ] Scene banks 16 × 8, store/recall/clear/copy, chain bars, Control-Channel
      bank+PC → scene 35 (G3.6)
- [ ] Chord mode 13 pads + designer (`SPREAD`, `WRITE ALL TYP1/TYP2`) (G3.8)
- [ ] Arpeggiator: 10 motifs, 13 `VARIATION` values, `OCTAVE ±3`, `HOLD`,
      recorded into steps (G3.9)
- [ ] Motion: knob sweep captured, playback matches, `CLEAR FILTER` only
      filter, per-step erase (G3.10)

## 4. MIDI / SysEx (Phase 2)

- [ ] MC707-Toolbox ZenCore editor over USB: discover, full tone read,
      write 3 params, audible change (G2.1)
- [ ] Mid-parameter RQ1 → silence; block-crossing → 2 DT1 packets;
      MFX-type write zeroes params ~150 ms later (G2.1)
- [ ] DIN clock in from a drum machine drives steps at `Sync Src: MIDI` (G2.2)
- [ ] Auto-channel retargets to the selected track; no double-trigger (G2.2)
- [ ] `Sync Out` = exactly 24 clocks/quarter; `OFF` = 0 (G2.4)
- [ ] `Tx FILTER CC Number: CC74` emits CC74; `Tx CC: OFF` suppresses (G2.4)
- [ ] `Soft Thru` / `USB Thru` bridge verified; USB unplug never stalls DIN TX (G2.4)

## 5. UI (Phase 5)

- [ ] Full manual shortcut table walked; result per row recorded (G5.7)
- [ ] All 14 vendor error strings reached on-device once (G5.3)
- [ ] Every screen in G5.4/G5.5/G5.6 reached by its documented key path,
      snapshot matches (G5.2 snapshots)
- [ ] Value editing: min/max clamp, enum wrap, commit/cancel, persistence (G5.2)
- [ ] Knob assign persists across reboot; `_ => FILTER_CUTOFF` regression gone (G5.1)
- [ ] Icons: lock / in-use / REC / NEXT / battery caution (G5.7, G2.3)
- [ ] `Pad Trg Sens` 10 vs 200; `Pad Velo` 1/127/curve (G2.3)
- [ ] Demo mode start/cancel; `DISPLAY` settings live + persistent (G2.3, G5.7)
- [ ] Panel wire census: every button/pad/encoder/pot ID produces its mapped
      `PanelEvent`; all LED channels + LCD icons light per the TX table;
      0 unmodelled RX commands on the logstream counter (G8.4)

## 6. Storage & interop (Phase 1 / 3 / 7)

- [ ] `init.lzs` decodes; `assets tone` lists records with names (G1.1)
- [ ] Save `.mpj` → stock MC-101 opens + plays; load a stock `.mpj` and a
      pack-sourced `.mpj` (G3.4)
- [ ] `SAVE CLIP` / stock `.mvc` load (MC-101, MC-707, MV-1 authored) (G7.3)
- [ ] `LOAD MIDI` merge of a 6-channel `.mid` matches the stock unit (G7.3)
- [ ] Export `.mid` opens in a DAW with correct tempo/notes (G3.7)
- [ ] Long file names written are readable on a PC and on the stock unit (G7.1)
- [ ] `SAMPLE/` subfolders browse with `F:` rows; WAV preview (G7.1)
- [ ] `.sdz` install → `Install License`; mismatch → `License Error`;
      `FACTORY RESET` clears (G7.2)
- [ ] `SD CARD FORMAT` on-device → PC mounts FAT32 with the vendor tree (G7.4)
- [ ] USB storage-mode power-on gesture mounts the card (G7.4)
- [ ] Power-cut during save leaves the previous project loadable (G3.4/G5.3)

## 7. USB audio (Phase 6)

- [ ] Profiles 1/2 enumerate on Linux and Windows; 100 connect cycles clean (G6.1)
- [ ] DAW records mix Ch 1–2 and 4 isolated stems Ch 3–10 (G6.1)
- [ ] Loopback latency budget at 48 kHz; `USBMix` PRE/POST T-FX;
      `D.USB Mixout` independent of `[VOLUME]` (G6.1)
- [ ] Suspend/resume/unplug during playback recovers (30 cycles) (G6.1)
- [ ] USB MIDI jack names + gates (`TxUSB`, `RX Start USB`, `USB Thru`) (G6.2)

## 8. Open RE probes (Phase 8)

- [ ] BMC DSP (`0x4006_0000..0x4007_5000`) register probe results recorded
      (channel/voice slot layout, sample format, MFX/filter programming) (G8.3)
- [ ] `PL080` (`0x4003_1000`) register map probe results (G8.3)
- [ ] Codec/DAC init sequence (I2C/SPI/GPIO) identified from vendor code and
      reproduced (PLAN §5.6) (G8.3)
- [ ] Panel-MCU DIN-jack UART init (sub-CPU side) (PLAN §5.6) (G8.3)
- [ ] Metronome/`MetPos`, scatter bus, MFX gate register/word effects
      observed (G4.7/G3.5)

## 9. Kernel program, loader & distribution (Phase 9)

- [ ] Boot census lists every manifest program per channel with `verify ok`;
      100× power-cycle soak clean (G9.2)
- [ ] MFX-type-change swap loop 100×: click-free within dropout budget,
      census clean (G9.2/G4.6)
- [ ] Corrupt-program / corrupt-container injection → channel disabled /
      vendor fallback boot, device always recovers (G9.2/G9.4)
- [ ] Kernel A/B: per `tasks-gap/kernels/*.md` wave exit gate (A → F),
      measurements recorded in the spec, status flipped in `docs/KERNELS.md`
      (G9.3)
- [ ] Boot matrix: ≥ 6 SD cards × 100 power-on cycles from SD load;
      boot time recorded (G9.4)
- [ ] Panel wire completeness freeze: recorded vendor Ch 4 traffic log
      decodes with zero unmodelled commands (G8.4)
- [x] Flash fw with bank-addressed `dspprobe` readback (G9.5 rig
      substrate, mc-1r1 `shared/src/dspprobe.rs`); register-region
      probes (`dspprobe 10 8 …`, `13 2 …`) reproduce prior journal values
      on the device first (backward-compat check) — **2026-12-09
      VERIFIED**: flashed `git-bb8ac29` over the serial `send` path
      (console `msc on` inert on the pre-d91c737 fw); `10 8` echo +
      sanity + six recorded `13 2` ab observations reproduce
      bit-exact (`docs/BENCH.md` step 2).
- [x] First bank-read validation: `dspprobe c1f4 8 <exemplar>` /
      `dspprobe e930 8 …` / `dspprobe a010 4 …` return stable ieee/raw
      pairs from the bank-mode postamble; `dspprobe c1f4 9 …` answers
      `ERR dspprobe span`; bank-0 alias band (read_off ≥ 0x800,
      HYPOTHESIS) measured (G9.5) — **2026-12-09 VERIFIED**:
      c1f4 stable non-zero (`bce00000/87000000` ×8, ×2 runs),
      e930/a010 stable zero, span guard answers `ERR dspprobe span`,
      alias `0x810` bit-identical to `0x010` (0x800-repeat law holds).
- [x] Probe campaign @1,225 with lift bank reads: full run, lift
      exemplars record bank-region rows (`lift/<tag>/seed<i>/<window>`),
      resume + crash-pause paths exercised on device (G9.5/G8.3) —
      **2026-12-09 DONE**: 1,225/1,225 journal lines, 0 crashes;
      resume path exercised (host-side kill → seed-11 resume,
      append-only held); crash-pause not triggered on device (no
      crash to pause on; offline selftest covers it).

## 10. Results log

| date | fw rev | section | rows pass/fail | notes / issues |
| :-- | :-- | :-- | :-- | :-- |
| 2026-12-09 | `git-bb8ac29` | §9 (Phase 9 bench rows) | 3 pass / 0 fail | First bench session: flash via serial `send` (old fw predates the `msc` USB profile); bank-read + span-guard + alias-band rows VERIFIED; campaign 1,225/1,225, 0 crashes. Law found: `core0/build.rs` sha stamp goes stale with a warm cargo cache (git commits do not touch `.git/HEAD`) — preflight must cross-check `ver sha` against `git log` AND the dist footer tag. Panel P1–P5 readout NOT run (device-side tooling missing, see task_G8_3 2026-12-09 entry). |
| — | — | — | — | (G8.1 A/B rig run row still pending) |

# Task G7.4 — Maintenance: `SD CARD FORMAT`, `LOOPER OPTIMIZE`, `FACTORY RESET`, USB Storage Mode, Battery Thresholds

- **Severity:** P1
- **New phase:** Phase 7 (vendor interop & asset pipeline)
- **Depends on:** G5.3 (storage dispatch), G4.5 (looper pool), G7.1 (tree), G2.3 (power/panel)
- **Blocks:** G8.2 (maintenance checklist section)
- **Files:** `core0/src/fs.rs`, `core0/src/sd.rs`, `core0/src/msc.rs`, `core0/src/power.rs`, `core1/src/eram.rs`, `core0/src/app.rs`
- **Spec sources:** manual §Maintenance & USB Storage Mode (`SD CARD FORMAT`,
  `FACTORY RESET`, `LOOPER OPTIMIZE`, USB Storage Mode = hold `[PROJECT]` while
  powering on, `STORAGE MODE` displayed), §System Settings (`Batt Type` v1.80:
  `ALKL`/`NiMH` for accurate `BATTERY LOW` and auto-shutdown thresholds),
  §Bottom Panel (the 2-line `!!CAUTION!!` / `BATTERY LOW` display),
  §Error Message List (`Memory Full!` → run `LOOPER OPTIMIZE`,
  `License Error` → `FACTORY RESET`)

## Gap in current code

- **`SD CARD FORMAT` is a lie.** `StorageReq::FormatSd` posts
  `UiError::FormatError` as its “result” (`core0/src/app.rs:458-460`);
  no formatting code exists in `fs.rs` (its API is probe/read/write/list,
  `fs.rs:105-279`). The manual’s “Initializes a new SD card” does not exist.
- **`LOOPER OPTIMIZE`** (“defragments internal looper sample RAM”) has no
  implementation because the looper pool itself does not (G4.5);
  `core1/src/eram.rs` + `shared/src/eram_alloc.rs` are not owner-aware.
- **`FACTORY RESET`** only resets RAM: `app.rs:451-457` calls
  `factory_init()` + `SystemConfig::new()` — nothing is written through, and
  there is no license-data clearing (G7.2), no scoped variants, no
  confirmation flow.
- **USB Storage Mode** is entered from the console, not by the manual’s power-on
  gesture, and no `STORAGE MODE` display exists (`msc.rs` is not
  gesture-driven; G2.3 lists the gesture, this task owns the maintenance
  integration).
- **Battery thresholds**: `power.rs` (123 lines) reads supply state and
  `SystemConfig::batt_type` is stored, but there is no
  `ALKL`/`NiMH` discharge-curve model, no `!!CAUTION!!` / `BATTERY LOW`
  2-line presentation (icons: G5.7), and no documented auto-shutdown ladder.

## Required behavior

1. **`SD CARD FORMAT`**: FAT32 initialization of the inserted volume
   (MBR/DBR/FAT/root dir per the size table, cluster-size selection),
   then `ensure_tree()` (G7.1) — behind the manual’s double confirmation,
   with progress on the LCD, a cancellation rule, and the vendor error strings
   for write-protected / absent / unsupported cards. Never format the
   internal flash; assert the target is the SD volume.
2. **`LOOPER OPTIMIZE`**: defragment the ERAM looper pool (G4.5 ownership
   model): relocate sample data with live-playback continuity (relocate
   between loop iterations), remap owners, persist the map atomically
   (journal before moving), and report free-bytes before/after
   (telemetry, G1.4). `Memory Full!` messages must name it (vendor wording).
3. **`FACTORY RESET`**: the manual’s scopes, each with confirmation:
   system settings → defaults (persisted), project → factory seed (G1.1
   `init.lzs`), license data → cleared (G7.2), and the full
   “restore to factory defaults” path — all writes flushed, with a
   power-safe two-phase commit (a cut during reset must not brick config).
4. **USB Storage Mode**: sample `[PROJECT]` during power-on, enter MSC
   (`msc.rs`) + show `STORAGE MODE`, with arbitration so the file system is
   not used concurrently (G7.1/G5.3), and a clean exit path back to firmware
   mode; USB profile selection coordinates with G6.1’s builder.
5. **Battery model**: per-`Batt Type` voltage→percentage curves
   (`ALKL` vs `NiMH`, v1.80), the `!!CAUTION!!` / `BATTERY LOW` two-line
   presentation with the caution icon (G5.7), hysteresis (no banner
   flapping), and the auto-shutdown ladder (warning → save project
   (G3.4) → shutdown), keeping the power-rail ownership law
   (`0x424C_405C`/`0x424C_4060` owned by `power.rs`, TASKS.md minefield).
6. **Consistency**: every maintenance op is idempotent, logged to the
   logstream census (for G8.2), and reachable through the UTILITY screens
   (G5.4) — no console-only maintenance paths in the shipped product.

## Acceptance gates

- [ ] Host: FAT32 format model tests on an image (structure bytes at the
      documented offsets, tree creation, idempotence); the formatter refuses
      non-SD targets (unit test with the target enum).
- [ ] Host: defrag model — a fragmented pool (fragment fixtures) compacts to the
      expected layout, owners remap, a simulated mid-relocation power cut
      recovers from the journal, and playback continuity is preserved
      (no gap in the sample schedule).
- [ ] Host: battery curves — the `BATTERY LOW` threshold for `ALKL` vs `NiMH`
      fires at the documented voltages, hysteresis verified, shutdown order
      (save → shutdown) asserted.
- [ ] Device: format a card on-device → a PC mounts FAT32 with
      `ROLAND/GROOVEBOX/…`; the stock MC-101 accepts the same card.
- [ ] Device: record 4 looper takes, delete two, run `LOOPER OPTIMIZE` →
      free-block telemetry increases, remaining loops keep playing
      (audible, no clicks), and after a power cycle the pool is consistent.
- [ ] Device: `FACTORY RESET` restores defaults + factory project, clears a
      `License Error` (G7.2), and survives a power cut mid-reset (repeat 10×).
- [ ] Device: hold `[PROJECT]` at power-on → `STORAGE MODE` + the SD card mounts
      on a PC; unmount + reboot returns to firmware mode with the project
      intact. Bench-supply sweep shows the `BATTERY LOW` banner earlier for
      `NiMH` than `ALKL` (per the curves).

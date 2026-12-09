# Task G9.4 — C0A/C1A Container, Boot-Load & Recovery Contract (mc-101-boot)

- **Severity:** P0
- **New phase:** Phase 9 (kernel program, distribution contract)
- **Depends on:** 1.1 (packaging today), 4.1 (C1A contents)
- **Blocks:** any external release; G8.2 (boot matrix section); G7.4
  (storage-mode co-existence on the SD-load path)
- **Files:** `mc-1r1/tools/package_c0a_firmware.py`,
  `mc-101-re/tools/repack_qspi_container.py` (reference), `mc-1r1/Makefile`
  (`package` target), new `mc-1r1/docs/BOOT.md`, `xtask` (container
  validator)
- **Spec sources:** PLAN.md §2.1 (container + load laws, quoted below);
  `mc-101-re/docs/firmware_format_and_contents.md`; the deploy loop
  (`TASKS.md:26-28`: `serial_send.py … MC1R1.C0A / MC1R1.C1A` →
  `/firmware/mc1r1/`); mc-101-boot (external project — its payload
  expectations are the contract to pin)

## Distribution model (the requirement)

Users flash the **four vendor files** (`RPG69_C0A/C0C/C1A/C1C`) with **C0A
patched to mc-101-boot**. That leaves on the device: current vendor sub-CPU
firmware (panel MCU), and all factory data in C0C/C1C. MC-1R1 ships as
**two complete, unencrypted, flashable binaries replacing C0A and C1A**; most
users do not flash them — **mc-101-boot loads them from SD at boot**. So the
product's first-run path is: vendor boot chain → mc-101-boot → read
`MC1R1.C0A` / `MC1R1.C1A` from SD → load → jump. Failure handling and
fallback are therefore **product-critical, not dev-loop convenience**.

## Load contract (verified facts to encode as tests)

- **C0A**: 96-byte header (`App1_Main`, target `0x6000_0000`, Word 20 =
  payload IEEE CRC-32, **Word 21 = `0x0000_0000` ⇒ unencrypted DMA load by
  `App0`/BootROM**), payload, 64-byte footer (CRC-32 + 48-byte build tag)
  (PLAN §2.1; builder today: `tools/package_c0a_firmware.py`).
  `App0` loads to SDRAM `0x6000_0000`, jumps `0x6000_0001` (Thumb); stock
  CRT0 (`ScatterLoadAndLaunchKernel` `0x6000_0040`) relocates vectors/fast
  kernel to Core 0 ITCM (`0x0100_0000`) via DMAC0, sets `MSP`, `VTOR`, jumps
  `KernelMainEntry` (`0x0100_8F28`) — mc-1r1 boots under exactly these laws.
- **C1A**: 32-byte container header + `"QSPI"` TOC at `0x20`, 32-byte TOC
  entries for the ITCM file and the SDRAM file, **`file_off` relative to
  `+0x20`** (so `App1` `0x6009_A668` reads `file_off + 0x20`), `sum16le`
  per-file checksums, IEEE CRC-32 + 48-byte build tag; `idm1` →
  `0x0110_0000` (256 KiB, vector table at base), `sdram1` → `0x6100_0000`
  (PLAN §2.1). Chip-1 QSPI via `QSPI1` (`0x4003_2000`); `0x0C00_0000` is the
  SMC1 window, not XIP.
- Reference repacker: `mc-101-re/tools/repack_qspi_container.py` (also
  `mc101-rex-8track/8-track/tools/`).

## Gap in current code

`make package` produces `target/dist/RPG69_C0A_up.bin` + `MC1R1.C1A` for the
**dev deploy loop** (serial send + reboot). Nothing pins the **shipping
contract**: no validator asserting the MC1R1 files satisfy the load laws
(header words, CRC placement, Word-21 unencrypted flag, TOC offsets,
alignment, size limits), no documented mc-101-boot expectations (file names,
locations, SD layout, boot-order/flags), no **recovery law** (what happens
on missing/corrupt/half-written files, boot loops, power cut during boot),
and no boot matrix. Today's loop assumes a working device + console;
the shipping path assumes nothing.

## Required behavior

1. **Container builders as release artifacts**: `make package` emits
   `MC1R1.C0A` + `MC1R1.C1A` built by the documented laws (C0A builder
   exists; C1A: adopt/extend `repack_qspi_container.py` semantics for our
   `idm1`/`sdram1` replacements), with version/build-tag fields populated
   (git sha) that the console banner and the `DISPLAY` version screen show.
2. **Contract validator** (`xtask validate-dist`, host): parse both files
   exactly as the boot chain does — header fields, Word-21 = 0, CRC-32s,
   `sum16le`s, TOC offsets (`+0x20` law), load targets
   (`0x6000_0000` / `0x0110_0000` / `0x6100_0000`), sizes vs ITCM/SDRAM
   limits — and fail on any drift. Negative tests: flipped CRC, off-by-0x20
   TOC, oversized image.
3. **`docs/BOOT.md` — the distribution contract**: exact user steps (flash
   4 vendor files with patched mc-101-boot C0A → place `MC1R1.C0A`/`.C1A` on
   SD → boot), file naming/location mc-101-boot expects (pinned with the
   mc-101-boot project), SD requirements (FAT32, size, card brand matrix),
   boot-order semantics (SD load vs flashed fallback), and the
   **version/rollback story** (the flashed vendor C0A is always the
   recovery path — a failed MC-1R1 boot must never outlive its fallback).
4. **Recovery law (design law, device-tested)**: missing file → vendor
   boot; CRC/TOC invalid → vendor boot + (where the console lives) a logged
   reason; N consecutive failed MC-1R1 boots → latched vendor boot until a
   good boot or user gesture; power cut at any boot stage → next boot
   succeeds (no partial-state corruption; the SD files are read-only inputs,
   never written during boot).
5. **Co-existence**: mc-101-boot's SD reads happen **before** our FAT driver
   exists; document that boundary, and the storage-mode gesture (G7.4) uses
   the same card — boot-time file access vs runtime MSC must not overlap.
6. **Factory-data dependency contract**: MC-1R1 assumes flashed C0C/C1C
   (tones, kits, wave ROM, panel firmware) — boot must **census-check** the
   QSPI TOC (`qspi_toc.rs`) and, on missing/foreign data, present the
   documented vendor-equivalent failure (and never proceed to audio with an
   unloaded asset set).

## Acceptance gates

- [x] Host: `xtask validate-dist` passes on `make package` output; negative
      fixtures (bad CRC/TOC/size/Word-21) each fail with a readable error.
      (2026-12-09: `make validate-dist` over all 4 artifacts + 12 negative
      fixture tests in `xtask`.)
- [x] Host: C1A TOC byte layout matches the vendor containers structurally
      (field-by-field diff vs a vendor capture, values obviously ours).
      (2026-12-09: `test_c1a_toc_structural_match_vs_vendor_capture` diffs
      header words, TOC self-ref/entry-size/count, names, `idm1` offset
      `0x1000`, `sdram1` 0x1000-alignment law vs
      `mc-101-re/vendor/mc101_sys_v182/RPG69_C1A_up.bin`.)
- [ ] Device: boot matrix — ≥ 6 SD cards (brands/sizes/allocations),
      100 power-on cycles from SD load, boot time recorded; every row in
      G8.2 §1 extended with the SD-load column. (rig session; host
      pre-req `validate-dist` now done)
- [ ] Device: inject each failure (delete file, flip one payload byte,
      truncate mid-file, power-cut at each boot stage) → device always
      recovers to a bootable state (vendor fallback), 10× each.
      (host-side analog done: every injection class has a failing
      validator test; device rows pending with recovery latch #3)
- [ ] Device: console + `DISPLAY` version screen report the MC-1R1 build tag
      from the container footer. (code landed 2026-12-09: git-sha tags in
      all footers + console `Ver sha <sha>`; DISPLAY readout needs the
      mc-101-boot footer handoff cell, BOOT.md §10)
- [x] Doc: `docs/BOOT.md` reviewed against the mc-101-boot project's current
      release (file names/paths/flags pinned, with its version cited).
      (2026-12-09: `../mc-101-boot` @ `6b94139`, payload v0.2, BOOT.md §11.6)

## Progress log

- **2026-12-08, contract census complete → `docs/BOOT.md`.** Pinned
  mc-101-boot's actual load contract from source (`../mc-101-boot`,
  payload v0.2): ini law (`/firmware/firmware.ini`, `[c0a]/[c1a]`
  `image|firmware` + ≤4 `patch`, 4 KiB/96-char limits), C0A law (magic
  `App1_Main`@0, plen@+0x44, control@+0x54 must be 0 ⇒ unencrypted,
  8 MiB cap, entry `0x6000_0001`, raw-binary accepted) — builder/consumer
  fields cross-matched (xtask main.rs:443/454/455 ↔ boot main.rs:359-380);
  C1A TOC law (TOC@0x20 **or 0x00**, 32-B entries, TOC-relative offsets,
  idm1 ≤256 KiB staged `0x6180_0000`, sdram1 ≤`0x70_0000` direct
  `0x6100_0000`); dual C1A path (stock = CAVE-02 `0x602D_2B00` hooks at
  the three `bl` sites `0x600A_A528/A548/A56C` w/ byte-patch stub; mc-1r1
  = direct ITCM copy + `"C1SD"` magic — VERIFIED honored by
  `core0/src/main.rs:1092`); MC1P v2 format law; recovery law as-built
  (no ini → vendor boot; configured-image failure → fault-halt + safe
  shutdown, no auto-fallback) + latch target; MULTI_FX→USB-MSC
  co-existence law. GAPs enumerated BOOT.md §11 (MC1R1.C0A builder,
  validate-dist, latch, sha tags, device matrix).
- **2026-12-08, GAP #1 closed: `MC1R1.C0A` builder implemented.**
  `xtask package` now emits `target/dist/MC1R1.C0A` (main.rs:136,
  156-157): byte-identical to the verified `RPG69_C0A_up.bin` container
  (`cmp` clean; no padding to trim). Artifact checked against the
  mc-101-boot acceptance law: magic `App1_Main`@0x00, control@+0x54 = 0,
  plen@+0x44 = 140416, span 0x60+plen+64 = file size 140576. BOOT.md
  §4/§11 updated. Remaining GAPs: validate-dist (#2), recovery latch
  (#3), sha tags (#4), device matrix (#5), boot-release pin review (#6).
- **2026-12-09, GAPs #2 + #4 + #6 closed (host/console); device gates
  remain.** `xtask validate-dist` (new subcommand; `make validate-dist`)
  parses all four dist artifacts with the boot-chain consumption laws —
  C0A: magic, Word-21 control @+0x54 = 0, payload ∈ [64, 8 MiB] ↔
  file-size, Word-20 + trailer CRC-32, load-target words = `0x6000_0000`;
  C1A: `"QSPI"` @+0x20 TOC law, `file_off + 0x20` law, exactly
  `idm1.bin`/`sdram1.bin`, idm1 ≤ 256 KiB, sdram1 ≤ `0x70_0000`, file ≤
  5 MiB (`C1A_TEMP_MAX`), per-file `sum16le`s, build-tag presence — and
  `make package` runs it on its own output. 12 negative-fixture tests:
  control ≠ 0, payload-CRC flip, trailer-CRC flip, mid-file truncation,
  oversize payload, missing magic, empty tag, TOC off-by-0x20, flipped
  payload byte, oversized idm1, SD truncation, SD sum16le break (xtask
  4 → 19 tests; suite 1,632 → 1,647). C1A TOC structural gate closed via
  field-by-field test vs `mc-101-re/vendor/mc101_sys_v182/RPG69_C1A_up.bin`
  (layout identical; tags obviously ours). **GAP #4:** `xtask package`
  stamps `MC1R1-<C0A|C1A> git-<sha> <date>` 48-byte build tags into all
  footers (C0A trailer, C1A tag offset, compact `MC1R1.C1A` gets a real
  builder `package_c1a_sd` with its own sum16le regions + trailing tag,
  BOOT.md §3); Core 0 `build.rs` embeds the same sha, console `Ver`
  reports `sha <git-sha>` (SysEx-tunnel + CDC-ACM paths). DISPLAY-screen
  readout from the C0A **footer** needs an mc-101-boot handoff cell (the
  footer is not loaded into RAM — only the payload streams to
  `0x6000_0000`); pinned as a device-side follow-up in BOOT.md §10.
  **GAP #6:** contract re-verified against `../mc-101-boot` @ `6b94139`
  (payload v0.2) — ini/C0A/C1A/`"C1SD"`/MULTI_FX laws all match
  BOOT.md §2–§8. Device gates (#3 latch, #5 boot matrix, version-screen
  probe, failure injection ×10) stay open per the 2026-12-09 deferral.
- **2026-12-09, recovery latch (#3) explicitly DEFERRED, with a new
  consumer.** The bench is remote-operated; the G8.3 open-item-5 probe
  agenda (instruction characterization toward `measured` for all
  firmware-footprint classes) runs in best-effort mode: safe
  single-instruction probes proceed unattended-friendly, a crash pauses
  until a human power-cycles the device. The crashy agenda (undecoded
  encodings, parallel-form experiments) stays gated. The unattended
  probe farm therefore depends on: this latch (#3, device floor after
  a bad self-inflicted boot) + rig automation (host: PDU/USB-relay
  power + console watchdog + resume — host-side, tracked with
  G8.3 open item 5) + DSP slave-reset characterization (G8.3 open
  item 4). None scheduled; they become P0-adjacent the day the device
  returns to a physical bench, and #3's acceptance test is exactly the
  latch law in §7 of BOOT.md (N failed boots → vendor boot; gesture
  re-arms).

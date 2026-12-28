# Boot, Container & Distribution Contract (G9.4)

The shipping contract for MC-1R1: what gets flashed, what lives on the SD
card, what mc-101-boot does with them, and what mc-1r1 must satisfy on
arrival. Status tags: **VERIFIED** = read from source/images with file:line;
**GAP** = required by G9.4, not yet built. Companion specs: PLAN §2.1,
`mc-101-re/docs/firmware_format_and_contents.md`, mc-101-boot
(`../mc-101-boot/`).

## 1. Distribution model (the requirement, VERIFIED framing)

- Users flash the **four vendor files** (`RPG69_C0A/C0C/C1A/C1C`); the C0A
  carries the **mc-101-boot patch**. mc-101-boot is delivered as a
  copy/append patch over the stock encrypted C0A: stock ciphertext copied
  verbatim, changed header bytes, the single 3DES-ECB hook block at
  `0x78..0x7F`, the encrypted boot payload, updated 64-byte footer
  (`../mc-101-boot/ROADMAP.md` §Clean-Room). The boot payload hooks stock
  `App1_Main` at `0x6000_001C` (appended body at `0x6035_65B0`) **or** runs
  standalone at `0x6000_0000` (`mc-101-boot/core0/src/main.rs:3-4`).
- MC-1R1 ships as **two unencrypted binaries on SD** replacing C0A/C1A,
  loaded by mc-101-boot before the stock chain. Factory data (C0C/C1C,
  panel MCU) is never touched (never redistributed).
- Chain: QSPI flash → BootROM/App0 → C0A (stock + mc-101-boot hook) →
  boot payload runs (SD) → loads MC-1R1 C0A to `0x6000_0000` (+ C1A preload)
  → jumps → mc-1r1 Core 0 → Core 1.

## 2. C0A container law (VERIFIED both sides agree)

96-byte header, payload, 64-byte footer. Fields pinned by matching the
builder to the consumer:

| offset | field | builder (mc-1r1 `xtask/src/main.rs`) | consumer (mc-101-boot `core0/src/main.rs:359-380`) |
| :-- | :-- | :-- | :-- |
| `+0x00` | name, `"App1_Main"` | `hdr[0..9]` (main.rs:443) | magic test `&data[0..9] == b"App1_Main"` |
| `+0x44` | payload length | (header writer) | read, streams exactly `plen` bytes |
| `+0x50` | payload CRC-32 (word 20) | `write_u32_le(hdr, 0x50, payload_crc)` (main.rs:454) | — (loader streams; integrity = footer CRC) |
| `+0x54` | control word (word 21) = **`0` ⇒ unencrypted** | `C0A_CONTROL_NO_DECRYPT` (main.rs:455) | **`control != 0` → reject `"C0A ENCRYPTED"`** (main.rs:361-364) |
| footer | CRC-32 + 48-byte build tag | (footer writer) | — |

Load law (VERIFIED): payload → `0x6000_0000`, max `0x0080_0000` (8 MiB,
`C0A_MAX_IMAGE_SIZE`, main.rs:64), minimum 64 bytes (main.rs:425); entry =
`0x6000_0001` Thumb (main.rs:612). A **raw (headerless) binary** is also
accepted — streamed to `0x6000_0000` as-is (main.rs:382-396). mc-1r1's
Core 0 ELF links at `0x6000_0000` and its CRT0 reproduces the stock
relocation (`ScatterLoadAndLaunchKernel 0x6000_0040` → ITCM `0x0100_0000`,
`MSP`, `VTOR`, `KernelMainEntry` law, PLAN §2.1).

## 3. C1A container law (VERIFIED)

32-byte header + `"QSPI"` TOC at `+0x20` (the boot loader also accepts the
TOC at `+0x00` — a container with no 32-byte header, `parse_and_stage_c1a`
mc-101-boot/core0/src/c1a_stub.rs:150-153). TOC: count @TOC+8 (≤16 entries
consumed), 32-byte entries `{name[16], file_off u32, len u32, ?, ?}` with
**`file_off` TOC-relative** (c1a_stub.rs:163-169). Consumer constraints
(VERIFIED, c1a_stub.rs:173-187):

| file | load | size cap | note |
| :-- | :-- | :-- | :-- |
| `idm1.bin` | staging `0x6180_0000` (→ `0x0110_0000` per path, §5) | ≤ 256 KiB | vector table at base |
| `sdram1.bin` | **directly to `0x6100_0000`** | ≤ `0x0070_0000` | entry `0x6100_0020` |

Both must be present + in-bounds, else `"BAD C1A TOC"` (main.rs:501).
Vendor checksum laws (PLAN §2.1): `sum16le` per file, IEEE CRC-32 + 48-byte
build tag in the footer; mc-1r1 emits all of them (`xtask/src/main.rs:548-560`).

`MC1R1.C1A` = the **compact SD image**: `RPG69_C1A_up.bin` layout trimmed
after `sdram1.bin`, 512-byte sector aligned, with a **48-byte build tag
appended at the end of the file** (provenance only: `parse_and_stage_c1a`
stages TOC-addressed bytes and ignores trailing bytes, c1a_stub.rs:148-195).
sum16le law in the compact image: `idm1.bin` covers its padded region up to
`sdram1.bin` (as in the flash container); `sdram1.bin` covers exactly its
2-padded payload (the flash container's trailing padding does not exist
here). No trailer CRC in the compact image (the full container keeps it).
mc-101-boot stages at most 5 MiB (`C1A_TEMP_MAX`, `0x61A0_0000`,
c1a_stub.rs:21-22) — validated against by `xtask validate-dist`.
Builders: `xtask/src/main.rs` (`package_c1a_sd`).

## 4. SD layout & configuration (VERIFIED, mc-101-boot)

- FAT volume on the SD card; boot reads **`/firmware/firmware.ini`**
  (≤ 4096 B, main.rs:232-234).
- ini schema (`shared/src/firmware_cfg.rs:315-380`): sections `[c0a]`,
  `[c1a]`; keys `image` (alias `firmware`) = one container path, `patch` =
  comma-separated list (≤ 4/core, `MAX_PATCHES_PER_CORE`), paths ≤ 96 chars,
  `;` comments, values quoted or bare. Case-insensitive.
- Shipping ini (the MC-1R1 configuration — name paths as shipped):
  `[c0a] image = /firmware/mc1r1/MC1R1.C0A` +
  `[c1a] image = /firmware/mc1r1/MC1R1.C1A` (file names free; the ini
  pins them). Both SD images ship from `make package`: `MC1R1.C1A` is
  the compact C1A (§3), `MC1R1.C0A` is the standard C0A container
  (header + payload + footer, no padding to trim, byte-identical to
  `RPG69_C0A_up.bin`; xtask main.rs:136, 156-157).

## 5. Boot flow (VERIFIED, mc-101-boot/core0/src/main.rs:195-336, cited)

1. Entry stub (64 B, main.rs:79-120): copy `.itcm` → `0x0100_0000`,
   `.data` → `0x2000_0000`, zero `.bss`, enable FPU, jump to ITCM; full
   32 MiB SDRAM free.
2. Power init, DMAC0, LCD; banner `MC-101 BOOT v0.2`; panel probe 120 ms;
   **MULTI_FX held → USB storage mode** (§8), else continue (main.rs:216-218).
3. `CORE1_PRELOADED_MAGIC_ADDR` (`IPC_MBOX+0x0FF0`) cleared to 0
   (main.rs:225).
4. SD mount → FAT → ini. Missing card/ini/volume → skip everything,
   silent vendor boot (main.rs:228-333 nesting).
5. `[c0a] image` → §2 load law; failure ⇒ **fault halt** (§7).
6. `[c0a] patch` MC1P applied over the loaded C0A (RAM patching,
   main.rs:431-476); failure ⇒ fault halt.
7. `[c1a]` dual path (main.rs:259-329):
   - **stock Core 0** (`is_stock_app1()` byte-matching the three loader
     `bl` sites at `0x600A_A528/A548/A56C`, c1a_stub.rs:29-43): stage
     `idm1 → 0x6180_0000`, `sdram1 → 0x6100_0000`, patches →
     `0x6160_0000`; install CAVE-02 (`0x602D_2B00`) trampolines that
     swap the idm1 loader, skip the sdram1 loader (already staged), and
     run the MC1P record stub right before the Core 1 release call
     (c1a_stub.rs:198-274).
   - **custom Core 0 (mc-1r1)**: copy staged `idm1` → `0x0110_0000`,
     apply `[c1a]` patches, write `CORE1_PRELOADED_MAGIC = 0x4331_5344`
     (`"C1SD"`) at `IPC_MBOX+0x0FF0` (main.rs:323-328).
8. Handoff (main.rs:611-620): C0A from SD → jump `0x6000_0001`; else
   stock path (`APP1_STOCK_PREINIT = 0x6000_0199`, then hook-return).
9. mc-1r1 Core 0 boot reads the magic and **skips its own QSPI1
   `load_core1()`** when `"C1SD"` is set (`core0/src/main.rs:1092-1093`,
   `shared/src/memmap.rs:22-23`), then releases Core 1. **This magic
   handshake is the boot-side IPC contract; it is VERIFIED implemented
   on both sides.**

## 6. MC1P v2 patch format (VERIFIED, shared/src/firmware_cfg.rs)

16-byte header `{magic "MC1P", u16 version = 2, u16 record_count, u32
flags, u32 crc32(=IEEE over the records)}`; records 8-byte header
`{addr u32, len u16, kind u16}` + payload, 4-byte aligned (`Write` carries
`expected_crc32` pre-image check). Kinds (firmware_cfg.rs:16-24):
`Write 0` (verify `crc32_ieee(mem) == expected` then write), `Copy 1`,
`Fill 2`, `WriteRaw 3` (free regions, no pre-image). Verification runs
**before any target write** (`verify_mc1p` is read-only,
firmware_cfg.rs:87-106); `Apply` only after clean verify. Patch files
≤ 1 MiB staging (`STAGED_PATCH_MAX`); clean-room rule: patches never
embed vendor bytes — target integrity = `expected_crc32` (ROADMAP §2).

## 7. Recovery law (as-built, VERIFIED) — and the target (GAP)

As-built (mc-101-boot today):

| condition | behavior |
| :-- | :-- |
| no SD / no FAT vol / no ini | silent vendor boot (step 4) |
| `[c0a]`/`[c1a]` image missing, corrupt, encrypted, oversize, bad TOC | **LCD error + `fault_halt`** (main.rs:636-649: show, then safe-shutdown on power tick) — **no automatic vendor fallback once an image is configured** |
| MC1P verify/apply failure | same fault halt (`ERR: C0A PATCH …` family, main.rs:246-320) |
| power cut at any stage | next boot clean: SD is read-only at boot, staged targets are RAM; flash untouched |

Target additions (G9.4 req. 4, **GAP**, device-tested): N-consecutive-
failure latch to vendor boot with a user gesture to re-arm; logged reason
on the console once mc-1r1 Core 0 runs (G8.2 logstream); the halt-on-error
law must be recorded in the user docs (it is a deliberate fail-loud: a
configured image that fails is a support case, not a silent downgrade).

## 8. Co-existence (VERIFIED law)

mc-101-boot owns the SD **only before handoff**; runtime storage-mode MSC
(G7.4) runs inside mc-1r1 Core 0 with the same card. The overlap window is
zero: boot never writes the card; MSC mode is entered **only** by the
MULTI_FX boot gesture (main.rs:216) → USB MSC `0x0582:0x022C`
`"Roland MC-101 BOOT"` (main.rs:704-707), which then quiesces the card on
shutdown (`STORAGE_QUIESCED`, main.rs:699-700, 672-677). Our FAT driver
exists only after handoff; the boot-time window ends at the jump.

## 9. Factory-data dependency contract (G9.4 req. 6)

MC-1R1 assumes flashed C0C/C1C (tones, kits, wave tables) reached through
the QSPI1 TOC census (`shared/src/qspi_toc.rs`); the panel MCU firmware
lives outside our containers (vendor C1A/DD01x family, §1). Boot-side rule
to encode: **never proceed to audio with an unloaded asset set** — census
check, vendor-equivalent failure display (no audio init) when
foreign/missing (device gate, G9.4 acceptance).

## 10. Version & build tag (VERIFIED as-built, `xtask`)

Every MC-1R1 container carries a 48-byte build tag
`MC1R1-<C0A|C1A> git-<sha> <YYYY-MM-DD>` in its footer (C0A: after the
trailer CRC; C1A full container: at the tag offset; `MC1R1.C1A` compact
image: appended at end of file — §3). Tags are stamped by `xtask package`
(`build_tag()`) and **validated for presence and `MC1R1` prefix** by
`xtask validate-dist` (G9.4 req. 1, done 2026-12-09). The Core 0 console
`Ver` command reports the same sha (`env!("MC1R1_GIT_SHA")` from
`core0/build.rs`), so a device pins to an exact build over one console
line. **Per-core (2026-12-20, publish pending):** `ver` is now
`core0 sha <c0> core1 sha <c1> mc1r <ok|MISSING>` — Core 1 stamps its
own sha at boot into inert SRAM (`0x2008_8F04` magic `"MC1R"` +
`0x2008_8F0C` packed sha, `core1/src/wet_tasking.rs`) and Core 0
PEEKS it live (never bakes it), so a Core1-only rebuild moves
`core1 sha` with `core0 sha` fixed; `core0/build.rs` dropped the
frozen-sha `rerun-if-changed=../.git/HEAD` trigger. Harness identity
check without the console: `peek 20088f04 3` (AUDIO_AND_DSP.md law 23).
**Device gate (G8.2):** the `DISPLAY` version screen showing the
tag needs the footer delivered past handoff — the C0A footer is **not
loaded into RAM** by the boot chain (only the payload is streamed to
`0x6000_0000`), so a footer-tag readout requires an mc-101-boot handoff
cell (proposed: write the 48-byte C0A tag at an IPC-mbox address,
companion to `"C1SD"` §5.9); until then the console `sha` line is the
authoritative version readout.

## 11. Open items (roll-up of the GAPs above)

1. ~~`MC1R1.C0A` SD image builder in `xtask package`~~ — **done
   2026-12-08**: `xtask` package step now writes `MC1R1.C0A`
   (byte-identical to the verified C0A container, main.rs:136/156-157).
2. ~~`xtask validate-dist` host validator + negative fixtures~~ — **done
   2026-12-09**: `make validate-dist` (`xtask validate-dist`) parses all
   four dist artifacts with the boot-chain laws (magic, Word-21 = 0,
   payload ∈ [64, 8 MiB], Word-20 + trailer CRC-32s, load-target words,
   TOC `+0x20` law, idm1 ≤ 256 KiB / sdram1 ≤ `0x70_0000` / file ≤ 5 MiB,
   sum16les, build-tag presence). Negative fixtures in `xtask` tests
   (control ≠ 0, payload-CRC flip, trailer-CRC flip, truncation,
   oversize, TOC off-by-0x20, empty tag) each fail with a readable
   message. `make package` runs the validator on its own output.
3. Recovery latch (N-failure) design + device matrix (G9.4 reqs. 3–4;
   §7 target rows) — **deferred 2026-12-09** (task log: needs a physical
   bench; consumer = the unattended probe farm).
4. ~~Git-sha build tags + version screens (G9.4 req. 1)~~ — **done
   2026-12-09 (host/console)**: tags stamped + validated (§10), console
   `Ver` reports `sha <git-sha>`. DISPLAY-screen readout stays with the
   mc-101-boot handoff cell (§10) and the G8.2 device gate.
5. Boot matrix on device: ≥ 6 SD cards, 100 power-on cycles, boot time,
   G8.2 §1 SD-load column (device gates; rig session).
6. Pin this contract against the mc-101-boot release cited here —
   **reviewed 2026-12-09** against `../mc-101-boot` @ `6b94139`
   ("Initial standalone mc-101-boot repository", payload v0.2): ini law,
   C0A law (`control@+0x54`, `plen@+0x44`, 8 MiB cap, entry
   `0x6000_0001`), C1A TOC law (`c1a_stub.rs:148-195`), `"C1SD"` magic,
   MULTI_FX→MSC gesture all re-verified and match §2–§8 above. Re-review
   at each boot release.

## 9. Device-side console `send` FAT law (MEASURED 2026-12-18, rig = build 6c56660)

Probes: `send` of 96-182 B scratch files + listings (console `ls`), root and
`/firmware`; 26 KB + 147 KB image publishes; two reboots after publish.

| operation | result |
|---|---|
| CREATE small file, root | persists, visible |
| DELETE+recreate, root | persists, visible |
| CREATE small file, /firmware | persists, visible (SCR1.BIN 96B) |
| DELETE+recreate, /firmware | `OK saved`, entry INVISIBLE to ls (dir intact) |
| CREATE 26 KB / 147 KB, /firmware | `OK saved`, entries INVISIBLE (MC1R1A.C0A/.C1A) |
| DELETE+recreate images, /firmware/mc1r1 | `OK saved`, dir iteration STALLS (ls hangs; boot lookup still serves OLD bytes) |

Law: the device FAT write path (embedded-sdmmc via `send`) is safe ONLY for
small CREATEs; multi-cluster writes and delete+recreate entries do not
surface in the directory (bigger dirs corrupt iteration). `msc on` is
unavailable in this build (`DEV_MODE = 1`: composite CDC+MIDI, no MSC
interface, console.rs:151). Consequence: firmware images CANNOT be
published from the console; host-side card publish (`tools/push_firmware.py`
with the card mounted, or MSC boot mode = hold MULTI-FX at power-up,
mc-101-boot main.rs:216) is the ONLY publish path. Boot law cross-check:
custom C0A from SD (len < 0x000B_0000) => `is_stock=false` => boot takes the
PRELD-C1A branch (Core1 from `[c1a] image` on SD, skips QSPI load_core1),
so both images ride the SD path once the card is healthy.

### §9 addendum — send-path law update (2026-12-20, worker, ticket `32ede96`, fix `db550dc`)

**Buffer-selection law RESOLVED: all sizes via the SDRAM-buffered path.**
`send_file` now routes EVERY length through `send_file_buffered` (SDRAM
window, final-name writes, dir entry touched create+flush only, windowed
single-pass above 5 MiB); the legacy `write_new_file` `.NEW`-temp
512-byte stack-chunk path is REMOVED. The measured small-files-only law
above is now historical (it characterized that legacy path).

**Measured addendum (silicon, rig frozen `6c56660`, same day):** the
buffered path ALONE does not make console publish self-serve. Rig
`flash --reboot` of `MC1R1.C0A`+`.C1A` (148/159 KB, buffered path, card
in place) → both `OK saved`, reboot happened (`up 16124ms`), loader still
served OLD bytes (`ver sha 6c56660` unchanged, `peek 20088f04`
unchanged).

### §9 addendum v2 — cause CORRECTED + serial publish RESTORED (2026-12-20, staged probe, full log in PORTING-LOG)

The write-ordering theory in v1 is **disproven**: a `/firmware`
delete+recreate canary (`SCR1.BIN` 96→100 B) lands and is visible. The
damage is **localized to the `/firmware/mc1r1` directory** — its dir
cluster chain is corrupted (the §9 S5 stall, live: `ls` never reaches
that header), so entries written there are unreachable; the harness
`flash` law (delete+recreate `MC1R1.C0A` in that dir) is the poisoned
path, and the loader keeps finding a surviving OLD entry there.

**Working publish law (proven on silicon, serial only, card in place):**
send images to the **root** with fresh 8.3 names per build (root
multi-cluster CREATE + flush is durable — `MC1R1A.*` from the §9 probes
persist days later at flushed sizes), then rewrite `/firmware/firmware.ini`
(`[c0a] image=/C0A<sha>.BIN`, `[c1a] image=/C1A<sha>.BIN`) and reboot.
Verdict on the rig: `ver` → `core0 sha db550dc core1 sha eef92f4 mc1r ok`,
`peek 20088f04 3` → `4D433152 0000A300 0EEF92F4`, k845 BIT-EXACT.
**Console serial publish is self-serve via this law.** Until the card's
`mc1r1` dir is repaired (owner `dosfsck`/rebuild), do NOT publish into
it; the card-publish paths (`push_firmware.py`, MSC boot mode) remain
the fallback for the shipping layout.

### §9 addendum v3 — FAT write corruption root-caused + on-demand `msc on` restored (2026-12-28, live-verified on silicon)

**Root causes fixed:**
1. **Premature SDHI DMA teardown (`core0/src/sd.rs`):** `read_blocks_sync_dma` and `write_blocks_sync_dma` (used by `embedded-sdmmc::BlockDevice`) cleared `CC_EXT_MODE` bit 1 via `stop_sd_dma()` *before* waiting for `SD_INFO1.ACCESS_END`, and set `SD_STOP = 0x0100` (`SEC=1`) even on single-block `CMD17`/`CMD24` FAT metadata transfers. Both now wait for `ACCESS_END` before `stop_sd_dma()` (matching async `write_blocks_dma`) and set `SD_STOP = 0` for `chunk == 1`.
2. **LFN-orphaning delete + missing readback verify (`core0/src/console.rs`):** `send_file_buffered` called `delete_entry_in_dir` before `ReadWriteCreateOrTruncate`, which in `embedded-sdmmc` `0.10.0` marks only the 8.3 slot `0xE5` and leaves orphan LFN entries. Removed the redundant delete (in-place `ReadWriteCreateOrTruncate` preserves dir/LFN slots cleanly) and added a fresh-`VolumeManager` post-flush length + CRC-32 readback check (`ERR verify` on mismatch).

**On-demand USB Mass Storage (`msc on` / `usb next msc`):**
- Added `UsbProfile::StorageMsc = 3` in `RET_BLOCK` (`0x2001_FF40`). Under `DEV_MODE = 1`, `msc on` arms `StorageMsc` and reboots into standalone hardware-verified `usb_msc_task`. Host `eject` or `udisksctl power-off` (`START_STOP_UNIT` STOP/EJECT or USB suspend/detach) quiesces SD and automatically reboots back into CDC+MIDI.

**Silicon verification (2026-12-28):** 6/6 multi-size create/expand/truncate `send` tests in `/` and `/firmware/mc1r1` passed with byte-exact host verification; direct `send /firmware/mc1r1/MC1R1.C0A` (`147,232 B`, 2.02 s) + `reboot` booted cleanly; full hands-free `msc on` → `/dev/sda1` → `udisksctl unmount` + `udisksctl power-off` → automatic `/dev/ttyACM0` return passed (17 s round-trip).

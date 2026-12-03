# mc-1r1 Codegen Scoping Plan (ROADMAP §4.5) — for the reimplementation agent

**Audience:** the agent implementing the Rust reimplementation in `mc-1r1/`.
**Status of prerequisites:** the reverse-engineering corpus is FORMALY CLOSED
(ROADMAP §4.1–§4.4, ledger #717–#725, 2026-12-04). The Ghidra program is fully
named/typed/plated: 11,360 in-scope functions, audit mean **93.98**, median 95,
`untyped_global`/signature/variable-typing categories drained to the documented
floors. You are not starting an RE project — you are consuming a documented one.

---

## 1. Mission and compatibility contract

Implement `mc-1r1` (this workspace) as a faithful, interface-compatible
replacement of the two MC-101 application firmwares such that **either core's
Rust image can be swapped against the stock v1.82 binary** and the device
boots and behaves identically. The binding contract — memory partitioning,
container formats, entry sequences, FPU bring-up, handshakes, hardware
minefields — is written in **[PLAN.md](PLAN.md) §3.6** and is build-enforced
by `xtask` + linker `ASSERT`s. Phase 0 (dual-core bring-up, LCD hello, Core 1
release, mailbox) is **hardware-verified complete** (PLAN.md §4 Phase 0).

Read first, in order:
1. `mc-1r1/PLAN.md` — architecture, constraints, phases (Phases 1–6 are your work order).
2. `mc-1r1/README.md`, `mc-1r1/Makefile`, `xtask/` — build/package/constraint checks.
3. `mc-1r1/DISPLAY.md` — hardware-verified panel/SCI/Core-1 bring-up findings;
   `mc-1r1/USB_STORAGE_HW.md` — read-only address-anchored hardware trace of
   the sub-CPU key-scan interface, USB-storage mode, and SD path.
4. This document's knowledge map (§2), then the per-phase source table (§3).

## 2. Knowledge map — where every answer lives

### 2.1 The Ghidra corpus (primary source of truth for code behavior)

- **Program:** `/App1_Main_decrypted.bin` in project
  `ghidra_project/MC101_sys_v182` — contains ALL segments of BOTH cores
  (C0_ITCM_KERNEL, C0_SDRAM_APP1, SRAM, SHARED_SRAM, PERIPH, C1_ITCM_IDM1,
  C1_SDRAM_SDRAM1, QSPI archives, overlays). Committed state: `db.64`
  (post-#724; every fix band since #499 is in it).
- **Access from your session:** the `ghidra-mcp` tool family (decompile a
  function, list/set functions, xrefs, disassembly, structs, comments) and
  the REST bridge on `127.0.0.1:8089`. If the bridge is down, cold-start:
  `tools/ghidra/start_headless_bridge.sh`. Python helper layer:
  `tools/ghidra/mc101lib.py` (`run(script, args)` for GhidraScripts,
  `decompile(addr)`, `audit_fns`, `set_*` writers).
- **Every function has a plate comment** that states its algorithm in prose,
  parameters, returns, magic numbers, and cross-references. **The plate text
  is the reimplementation contract** (project law since #715): translate the
  plate + the typed decompile together; the decompile gives structure, the
  plate gives intent, the disasm (authoritative when they disagree —
  the scorer's law: "Do not trust decompiler display") gives encodings.
- **Ledger:** `tools/ghidra/worklog/CHECKPOINT.md` — every band #1–#725,
  including per-subsystem batch notes; `tools/ghidra/worklog/all_fns.txt` is
  the function census. `tools/ghidra/specs/` holds historic per-band specs.
- **Function index:** regenerate with `tools/ghidra` + `FnList.java`
  (segment, addr, name) — or read `live_fn_list.tsv` format from any census
  script. Names are Hungarian: `Svc` services, `Ven` veneers, `Cls` ctor,
  prefixes `g_` globals (`dw` u32, `b` u8, `aw` u16, `pdw` ptr, `ab/aw` arrays).

### 2.2 Prose documentation (`docs/`)

| Document | Content / use in codegen |
|---|---|
| `ROADMAP.md` | Phase status; §4.5 is you. |
| `mmio_register_map.md` | **All 12 MMIO windows, per-cell**: SYSCTRL, QSPI0 (SPID engine, boot leg, USB leg, geometry profiles), DES cipher, IPC queue 0x40048000, IPC flag lanes 0x400590xx, KernelCtl 0x41100000 (mailbox, lane arrays, SMC1 writers), doorbell 0x411023xx, channel/lane windows 0x41104000/41184000/411C0000/411CC000, DRAM-IO, slot window, audio rings, NVIC STIR. Primary source for every `shared/src` register driver. |
| `cross_core_protocol.md` | **The complete inter-core protocol**: 9 channels (boot publish, 0x400590C0 handshake lane, T-Kernel relay objects, shared-SRAM contract, DSP doorbell/slot-window, byte-IPC TX/SCI, DRAM-IO PROG loader, audio rings, IRQ stir), end-to-end sequences (§12), open boundaries (§13). |
| `update_pack_file_formats.md` | Per-file format map of all 31 update-container files, tone/kit table containers, `wromInfo`, `init.lzs` TOC, QSPI TOC/checksums. |
| `muse_pcmx_sound_table_formats.md` | Sound/patch table formats + the Wave ROM §7 (16 banks × 16 MiB). |
| `firmware_format_and_contents.md`, `sibling_package_extraction_summary.md` | Container headers/CRCs, sibling (C0C/C1C) content. |
| `core0_boot_and_memory_architecture.md`, `system_architecture_and_boot_flow.md`, `boot_rom_analysis.md` | Boot chain App0→App1, scatter load, DMAC0 ITCM relocation, vector/VTOR, Core 1 release sequence. |
| `core0_tkernel_boot_tree.md` | µT-Kernel 2.00.01: 47-fn boot tree, TCB/queue/timer/sem/flag/mbox/cyclic modules — maps 1:1 onto the Phase 1 scheduler work. |
| `mc101_core1_structural_map.md` | Core 1 (idm1/sdram1) subsystem map. |
| `probe_results.md` | Hardware probe log (runtime-verified values). |
| `toolchain_fingerprint_ac5.md` | ArmCC v5 build fingerprint + the **scorer laws** (read §"laws" only if you plan to touch Ghidra). |
| `mc101_batch_runbook.md` | The RE band workflow (only if you run more RE bands). |

### 2.3 Vendor manuals (`manuals/`)

- `MC-101_eng02_W.pdf` — owner's manual: **user-visible behavior spec**
  (UI flow, screens, pattern/clip semantics) — the UI state machine's spec.
- `MC-101_Reference_eng01_W.pdf` — parameter/assign tables: **the parameter
  ID space** (SysEx parameter maps, kit/patch params) for MIDI/USB control.
- `MC-101_MIDIImpleChart_eng03_W.pdf` — MIDI implementation chart: the
  Phase 4 MIDI-compat acceptance list.
- `MC-101_SoundList_multi01_W.pdf` — preset/sound list: tone-name tables to
  match against the C0C container + tone record structures.
- `MC-101_update_eng09_W.pdf` — update procedure (how the containers get
  flashed; the [SHIFT] SD recovery path).

### 2.4 Tooling

- `tools/package_c0a_firmware.py`, `8-track/tools/repack_qspi_container.py` —
  container builders the Rust `xtask` packager mirrors (bit-exact
  parity tests available).
- `tools/sysex_dump_client.py` — SysEx probing against hardware.
- `8-track/8-TRACK.md` + `8-track/investigation/` — audio crossbar/DMA
  streaming findings (0x4002_66xx router; **law**: `0x4002_6688`/`66BC` are
  streaming DMA FIFO controls, NOT router slots; `0x4002_64xx` writes =
  instant power-off, strictly prohibited).

## 3. Per-phase source map

| PLAN.md phase | Consume | Notes |
|---|---|---|
| **P1 Core 0 HAL + executor** | `mmio_register_map.md` (SYSCTRL/PLL/DMA/CRC/MICROS), `core0_tkernel_boot_tree.md`, Ghidra: `KernelMainEntry` 0x0100_8F28 tree, T-Kernel module functions (`K*`/`Svc*Kern*` names) | The RTOS replacement is semantic-compatible only (PLAN §3.5) — map TCB/queue semantics from the mapped T-Kernel functions; the µT-Kernel object IDs cross into Core 1 via cross_core CH3. |
| **P2 Loader + IPC** | `cross_core_protocol.md` (CH1/CH2/CH4/CH5/CH9), `mmio_register_map.md` (KernelCtl, doorbell, flag lanes), `DISPLAY.md` (release sequence, hardware-verified) | The 0x0114_0000/0x60F0_0000 schema question from PLAN §5.3 is CLOSED: cross_core §2/§12. Implement queue invariants exactly; test both swap directions. |
| **P3 Panel, Sub-CPU, storage** | `cross_core_protocol.md` CH6 (byte-IPC TX / SCI DMA panel link), `DISPLAY.md` (display solved), `update_pack_file_formats.md` (QSPI0 assets), manuals (UI behavior) | Remaining gap: Sub-CPU **input framing/CRC** (buttons/pads/knobs/LEDs, PLAN §5.1) — CH6 documents the TX direction; RX framing needs a targeted RE probe band (the SCI/DMA functions in the CH6 write-up are the entry points). |
| **P4 MIDI / USB / audio crossbar** | `8-track/8-TRACK.md`, `mmio_register_map.md` (QSPI0 USB leg 0x4002_194..1AC), MIDI chart + Reference manuals | **Open gaps** (PLAN §5.4/5.6): USB device-controller MMIO map, DIN MIDI UART instance, codec init. These are the highest-priority RE follow-ups; entry points: USB init functions in App1 (`Usb*`/`usb` named cluster), `SCI`/UART drivers 0x4002_1xxx. |
| **P5 Core 1 DSP engine** | `mc101_core1_structural_map.md`, `cross_core_protocol.md` CH5/CH7/CH8, `muse_pcmx_sound_table_formats.md`, `mmio_register_map.md` (DSP lane/param/slot windows, DRAM-IO) | The engine is the deepest work: voice alloc, envelopes, MFX, mixer live in C1_SDRAM_SDRAM1 functions (all named/plated; the KitClsCtor/DspGlue clusters from the census notes are the object-model constructors). DRAM-IO PROG loader = CH7. BMC DSP 0x4006_0000..75000 register semantics are the largest documented-thin area (PLAN §5.7 partial). |
| **P6 Swap + WCET** | PLAN §3.6, §4 Phase 6 | Acceptance = PLAN's contract; add per-module equivalence tests (§4 below). |

## 4. Working method (inherited laws — they apply to you)

1. **Byte-verified claims only.** Rust code comments that assert behavior
   must trace to decompile/disasm/plate evidence; cite the Ghidra address in
   the `Safety`/doc comment of every translated routine.
2. **Translate from the corpus, not the decompile alone.** Plate = intent,
   decompile = structure, disassembly = authority. Where the decompiler
   lies (its documented habit: ghost locals, restart warnings), the disasm
   wins. Hungarian names carry types (`dw`=u32, `b`=u8, `aw`=u16, `pdw`=ptr,
   `ab/aw[N]`=slices); struct fields are typed in Ghidra.
3. **If you must extend RE** (open gaps §3): follow the band workflow —
   audit → apply → gate → ledger entry in `tools/ghidra/worklog/CHECKPOINT.md`
   (next number **#726**) → local-only commits (never push; stage exact paths,
   the worktree has pre-existing dirty files that must not be staged). Ghidra
   edits rotate the db snapshot (stage as rename pair). `python3
   tools/ghidra/cite_lint.py` must PASS when touching `docs/`. Sector-0 law:
   never modify OVL_APP0*, OVL_BOOTSTUB, BOOTROM, OVL alias segments.
   `toolchain_fingerprint_ac5.md` collects the Ghidra-12.1.2 API + bridge
   pitfalls (stale build cache → `touch` script; REST write timeouts may
   still apply — verify before retry).
4. **Residual scorer-floor categories are your friends, not bugs**: the 2,276
   sub-90 functions carry the scorer's per-row fix recipes; their plates
   already state the algorithm. Deep-typed bodies (structs, locals) live in
   the codegen diff loop, not in more audit passes.
5. **Verification loops per module:** (a) compile the Rust module; (b)
   structural diff vs decompile (control flow + constants); (c) targeted
   hardware probes where cheap (panel/LCD/mailbox paths are probe-proven via
   DISPLAY.md method); (d) container parity: `make test` + bit-diff
   `xtask` packager vs `tools/package_c0a_firmware.py` outputs.
6. **Minefields are non-negotiable** (PLAN §3.5): never touch QSPI0 sector 0,
   0x4002_6468/6C (poweroff), Boot ROM reads ≥0x0120_4000, unmapped ITCM.

## 5. Suggested execution order for the agent

1. `shared/`: register driver modules straight from `mmio_register_map.md`
   (one module per window; each cell's observed writers/readers cited from
   the census in that doc) + shared-SRAM layout constants from cross_core CH4.
2. Core 1 IPC + audio frame loop (P2 + minimal P5 skeleton) — the protocol is
   fully documented and the hardware is available; swap-tests against stock
   Core 0 give the earliest end-to-end signal.
3. Core 0 scheduler + boot tree (P1), mirroring the T-Kernel boot semantics
   documented in `core0_tkernel_boot_tree.md`.
4. Then P3 (panel/display/storage), P4 (MIDI/USB — schedule the USB/SD/codec
   RE gap-probe bands **early**, they gate the most external surface), P5
   full engine (longest pole; sequence by the C1 structural map).
5. P6 swap matrix + WCET profiling.

Open RE gaps, ranked by codegen dependency: USB device MMIO → SD/MMC
controller → Sub-CPU input framing → DIN MIDI UART + codec init → BMC DSP
register semantics → SYSCTRL bitmasks (probe-only; cold-boot path documented).

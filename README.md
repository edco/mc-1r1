# mc-1r1 — Rust Firmware for Roland MC-101

Self-contained `#![no_std]` Rust workspace targeting both ARM Cortex-M4F cores of the Roland BMC (ESC2) SoC (`thumbv7em-none-eabihf`), plus semantic `bmc_edsl` DSP segment ports and a pure-Rust container packager (`xtask`) producing flashable `RPG69_C0A_up.bin` and `RPG69_C1A_up.bin` update images.

## Crates & Directories

- `shared` (`mc1r1-shared`): Memory map constants (`memmap.rs`), FPU bring-up, dual-window IPC (`StockQ`), and host-tested domain logic.
- `core0` (`mc1r1-core0`): Core 0 application (`App1_Main` replacement, linked at `0x6000_0000` with ITCM vector table relocated to `0x0100_0000`).
- `core1` (`mc1r1-core1`): Unified Core 1 ELF linking both `ITCM1` (`0x0110_0000`) and `SDRAM1` (`0x6100_0000`), split by `xtask` into `idm1.bin` and `sdram1.bin`.
- `dsp/`: Semantic `bmc_edsl` ports of stock MC-101 DSP segments (`k845_comp.rs`, `k1458_fx.rs`, `k42_dsp5.rs`, `k2_dsp2.rs`, `k1_dsp0.rs`) plus `baselines/` oracles and `legacy/` PoC kernels.
- `dsp-build/` (`mc1r1-dsp-build`): Host driver exporting and linking `dsp/` kernels and multi-section `Program`s with per-target `default_prg_base`.
- `xtask` (`mc1r1-xtask`): Host build, ELF/binary constraint checker, and container packager.

## Documentation Index

Every markdown document in `mc-1r1/`:

- [README.md](README.md) — Workspace overview, build commands, and index of all documentation in `mc-1r1/`.
- [PLAN.md](PLAN.md) — Architecture, memory-map layout, and drop-in compatibility contract for Core 0 and Core 1.
- [AGENTS.md](AGENTS.md) — Quick routing map telling agents which docs to read before starting and update after finishing work.
- [DISPLAY.md](DISPLAY.md) — Hardware-verified 16×2 LCD, backlight, panel link, and Core 1 bring-up notes.
- [USB_STORAGE_HW.md](USB_STORAGE_HW.md) — Address-anchored trace of the sub-CPU link, USB device controller/MSC, and SD card path.
- [docs/AUDIO_AND_DSP.md](docs/AUDIO_AND_DSP.md) — Core 1 audio bring-up spec (`PL080`, codec, crossbar) and live-verified BMC DSP silicon Laws 1–38.
- [docs/BACKLOG.md](docs/BACKLOG.md) — Active backlog of specific deferred ISA, compiler, and verification tasks.
- [docs/BOOT.md](docs/BOOT.md) — Boot chain, `mc-101-boot` SD reload flow, and console recovery procedures.
- [docs/CORE0_APP_ARCH.md](docs/CORE0_APP_ARCH.md) — Core 0 Embassy task topology and host-testable application module boundaries.
- [docs/DSP-SEGMENTS.md](docs/DSP-SEGMENTS.md) — Current status, bundle counts, signal flow, and verbatim certifying commands for all 5 ported DSP segments.
- [docs/EDSL-PORTING-PLAYBOOK.md](docs/EDSL-PORTING-PLAYBOOK.md) — Worker and adversarial auditor playbook for porting and live-certifying BMC DSP segments in `bmc_edsl`.
- [docs/IPC_SCHEMA.md](docs/IPC_SCHEMA.md) — Typed Core 0 ↔ Core 1 dual-window SPSC command and event protocol specification.
- [docs/KERNELS.md](docs/KERNELS.md) — Catalogue of the 1,567 extracted stock `ProgListPkt` DSP segments and MFX type mappings.
- [docs/PANEL_PROTOCOL.md](docs/PANEL_PROTOCOL.md) — Front-panel sub-CPU serial framing, button/encoder packet format, and LED TX protocol.
- [docs/PERIPHERALS.md](docs/PERIPHERALS.md) — Peripheral specs for 5-pin DIN MIDI, panel LEDs, QSPI0 asset reading, and USB-MIDI/Audio profiles.
- [docs/kernels/ISA-GAPS.md](docs/kernels/ISA-GAPS.md) — Auto-generated register of remaining quarantined variants and decode/word gaps in `isa.json`.
- [dsp/legacy/README.md](dsp/legacy/README.md) — Note explaining the archived PoC DSP kernels under `dsp/legacy/`.
- [tools/README.md](tools/README.md) — Index of active vs. historical Python/Rust tooling under `mc-1r1/tools/`.
- [tools/REVENG-API.md](tools/REVENG-API.md) — Quick API cheat-sheet for importing and driving `roland-plugout-reveng/asm` from tools.

## Building & Packaging

From inside `mc-1r1/`:

```bash
make package   # Build Core 0/1 ELFs, verify drop-in constraints, write target/dist/RPG69_C{0,1}A_up.bin
make test      # Run host unit tests and packager/constraint checks
```

# `mc-1r1` Agent Map

## When starting work, read:
| Task | Files |
| --- | --- |
| Porting a DSP segment to eDSL | `docs/EDSL-PORTING-PLAYBOOK.md`, `docs/DSP-SEGMENTS.md`, `docs/PORTING-LOG.md`, `../roland-plugout-reveng/sdk/bmc_edsl/PROGRAMMING.md` |
| Probing ISA opcodes / hardware laws | `docs/OPCODE-TO-EVIDENCE-PLAYBOOK.md`, `docs/AUDIO_AND_DSP.md`, `docs/kernels/ISA-GAPS.md` |
| Using/building tools or running on silicon | `tools/README.md`, `tools/REVENG-API.md` (`tools/dsp_silicon_harness.py` for all DSP `0..6` verification; `make dsp-artifacts` for `programs.json`, `disasm/seg*.s`, `.asm.json`, and `dsp-stats/`) |
| Firmware / boot / IPC / peripherals | `docs/BOOT.md`, `docs/CORE0_APP_ARCH.md`, `docs/IPC_SCHEMA.md`, `docs/PANEL_PROTOCOL.md`, `docs/PERIPHERALS.md` |
| Manager oversight / planning | `docs/MANAGER-PLAYBOOK.md`, `docs/BACKLOG.md` |

## When finishing work, update:
| What changed | Files |
| --- | --- |
| New or updated DSP segment port | `dsp/k<id>_<name>.rs` (default: `mc-1r1/dsp/` only), `docs/PORTING-LOG.md`, `docs/DSP-SEGMENTS.md` |
| Newly proven DSP hardware / silicon law | `docs/AUDIO_AND_DSP.md` (and `../roland-plugout-reveng/asm/isa.json` / `sdk/bmc_edsl/` if promoted, with micro-probe proof) |
| Completed or newly discovered roadmap item | `docs/BACKLOG.md` (owner-requested edits only during playbook runs) |
| Toolchain / harness changes | `tools/README.md` (if interface changed); run `make lint && make test` |

# Kernel Family K10 — Looper (2 MFX types)

- **Wave:** E (G9.3 wave plan)
- **Depends on:** G9.2 (loader), G8.3 (slot-binding probe)
- **Data:** `docs/kernels/registry.json` (rows for types 82–83), `docs/kernels/programs.json`

## Types in family

| type | MFX | slots | candidate kernels |
| :-: | :-- | :-: | :-- |
| 82 | DJFX Looper | 4 | KPROG_024 · KPROG_084 · KPROG_090 · KPROG_091 |
| 83 | BPM Looper | 8 | KPROG_031 · KPROG_241 · KPROG_032 · KPROG_035 |

## Shared-kernel hypothesis

Candidate pool (multi-type overlap): KPROG_024, KPROG_084, KPROG_090, KPROG_031, KPROG_241, KPROG_032.
Types sharing one kernel are distinguished by mode/param rows
(kernel count << type count); confirm per family with the G8.3
slot-binding probe.

## Exit criteria (per G9.3 wave gate)

- [ ] Slot binding VERIFIED for every type in the table above.
- [ ] Rust reimplementation of each distinct kernel (G9.3 law: all kernels
      reimplemented, modifiability is the goal).
- [ ] A/B per type vs vendor on-device (E wave gate, `xtask parity --coverage`).

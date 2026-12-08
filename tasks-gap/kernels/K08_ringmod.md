# Kernel Family K08 — Ringmod (1 MFX types)

- **Wave:** D (G9.3 wave plan)
- **Depends on:** G9.2 (loader), G8.3 (slot-binding probe)
- **Data:** `docs/kernels/registry.json` (rows for types 17–17), `docs/kernels/programs.json`

## Types in family

| type | MFX | slots | candidate kernels |
| :-: | :-- | :-: | :-- |
| 17 | Ring Modulator | 7 | KPROG_032 · KPROG_051 · KPROG_102 · KPROG_242 |

## Shared-kernel hypothesis

Candidate pool (multi-type overlap): KPROG_032, KPROG_051, KPROG_102.
Types sharing one kernel are distinguished by mode/param rows
(kernel count << type count); confirm per family with the G8.3
slot-binding probe.

## Exit criteria (per G9.3 wave gate)

- [ ] Slot binding VERIFIED for every type in the table above.
- [ ] Rust reimplementation of each distinct kernel (G9.3 law: all kernels
      reimplemented, modifiability is the goal).
- [ ] A/B per type vs vendor on-device (D wave gate, `xtask parity --coverage`).

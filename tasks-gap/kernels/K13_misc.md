# Kernel Family K13 — Misc (2 MFX types)

- **Wave:** D (G9.3 wave plan)
- **Depends on:** G9.2 (loader), G8.3 (slot-binding probe)
- **Data:** `docs/kernels/registry.json` (rows for types 7–46), `docs/kernels/programs.json`

## Types in family

| type | MFX | slots | candidate kernels |
| :-: | :-- | :-: | :-- |
| 7 | Enhancer | 5 | KPROG_036 · KPROG_037 · KPROG_050 · KPROG_158 |
| 46 | Bit Crusher | 6 | KPROG_228 · KPROG_231 · KPROG_232 · KPROG_233 |

## Shared-kernel hypothesis

Candidate pool (multi-type overlap): KPROG_036, KPROG_037, KPROG_050, KPROG_228, KPROG_231, KPROG_232.
Types sharing one kernel are distinguished by mode/param rows
(kernel count << type count); confirm per family with the G8.3
slot-binding probe.

## Exit criteria (per G9.3 wave gate)

- [ ] Slot binding VERIFIED for every type in the table above.
- [ ] Rust reimplementation of each distinct kernel (G9.3 law: all kernels
      reimplemented, modifiability is the goal).
- [ ] A/B per type vs vendor on-device (D wave gate, `xtask parity --coverage`).

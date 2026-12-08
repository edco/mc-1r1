# Kernel Family K01 — Eq (5 MFX types)

- **Wave:** C (G9.3 wave plan)
- **Depends on:** G9.2 (loader), G8.3 (slot-binding probe)
- **Data:** `docs/kernels/registry.json` (rows for types 1–77), `docs/kernels/programs.json`

## Types in family

| type | MFX | slots | candidate kernels |
| :-: | :-- | :-: | :-- |
| 1 | Equalizer | 11 | KPROG_070 · KPROG_041 · KPROG_043 · KPROG_071 |
| 2 | Spectrum | 10 | KPROG_041 · KPROG_043 · KPROG_071 · KPROG_234 |
| 3 | Isolator | 10 | KPROG_041 · KPROG_043 · KPROG_071 · KPROG_234 |
| 4 | Low Boost | 6 | KPROG_228 · KPROG_231 · KPROG_232 · KPROG_233 |
| 77 | Mid-Side EQ | 30 | KPROG_112 · KPROG_111 · KPROG_113 · KPROG_011 |

## Shared-kernel hypothesis

Candidate pool (multi-type overlap): KPROG_041, KPROG_043, KPROG_071, KPROG_070, KPROG_228, KPROG_231, KPROG_232, KPROG_112, KPROG_111, KPROG_113.
Types sharing one kernel are distinguished by mode/param rows
(kernel count << type count); confirm per family with the G8.3
slot-binding probe.

## Exit criteria (per G9.3 wave gate)

- [ ] Slot binding VERIFIED for every type in the table above.
- [ ] Rust reimplementation of each distinct kernel (G9.3 law: all kernels
      reimplemented, modifiability is the goal).
- [ ] A/B per type vs vendor on-device (C wave gate, `xtask parity --coverage`).

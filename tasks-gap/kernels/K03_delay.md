# Kernel Family K03 — Delay (11 MFX types)

- **Wave:** C (G9.3 wave plan)
- **Depends on:** G9.2 (loader), G8.3 (slot-binding probe)
- **Data:** `docs/kernels/registry.json` (rows for types 37–80), `docs/kernels/programs.json`

## Types in family

| type | MFX | slots | candidate kernels |
| :-: | :-- | :-: | :-- |
| 37 | Delay | 15 | KPROG_026 · KPROG_048 · KPROG_080 · KPROG_138 |
| 38 | Modulation Delay | 18 | KPROG_034 · KPROG_058 · KPROG_029 · KPROG_082 |
| 39 | 3Tap Pan Delay | 18 | KPROG_034 · KPROG_058 · KPROG_029 · KPROG_082 |
| 40 | 4Tap Pan Delay | 22 | KPROG_117 · KPROG_118 · KPROG_147 · KPROG_150 |
| 41 | Multi Tap Delay | 26 | KPROG_114 · KPROG_115 · KPROG_116 · KPROG_260 |
| 42 | Reverse Delay | 27 | KPROG_260 · KPROG_114 · KPROG_115 · KPROG_116 |
| 43 | Time Ctrl Delay | 10 | KPROG_077 · KPROG_103 · KPROG_222 · KPROG_223 |
| 44 | Tape Echo | 14 | KPROG_044 · KPROG_045 · KPROG_047 · KPROG_057 |
| 74 | SDD-320 | 4 | KPROG_024 · KPROG_084 · KPROG_090 · KPROG_091 |
| 75 | 2Tap Pan Delay | 13 | KPROG_046 · KPROG_076 · KPROG_079 · KPROG_081 |
| 80 | Mid-Side Delay | 23 | KPROG_117 · KPROG_118 · KPROG_147 · KPROG_150 |

## Shared-kernel hypothesis

Candidate pool (multi-type overlap): KPROG_034, KPROG_058, KPROG_029, KPROG_117, KPROG_118, KPROG_147, KPROG_114, KPROG_115, KPROG_026, KPROG_048, KPROG_080, KPROG_116.
Types sharing one kernel are distinguished by mode/param rows
(kernel count << type count); confirm per family with the G8.3
slot-binding probe.

## Exit criteria (per G9.3 wave gate)

- [ ] Slot binding VERIFIED for every type in the table above.
- [ ] Rust reimplementation of each distinct kernel (G9.3 law: all kernels
      reimplemented, modifiability is the goal).
- [ ] A/B per type vs vendor on-device (C wave gate, `xtask parity --coverage`).

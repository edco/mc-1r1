# Kernel Family K07 — Dist (9 MFX types)

- **Wave:** D (G9.3 wave plan)
- **Depends on:** G9.2 (loader), G8.3 (slot-binding probe)
- **Data:** `docs/kernels/registry.json` (rows for types 29–89), `docs/kernels/programs.json`

## Types in family

| type | MFX | slots | candidate kernels |
| :-: | :-- | :-: | :-- |
| 29 | Overdrive | 8 | KPROG_019 · KPROG_020 · KPROG_021 · KPROG_072 |
| 30 | Distortion | 8 | KPROG_019 · KPROG_020 · KPROG_021 · KPROG_072 |
| 31 | T-Scream | 3 | KPROG_061 · KPROG_062 · KPROG_132 · KPROG_134 |
| 32 | Guitar Amp Simulator | 17 | KPROG_178 · KPROG_181 · KPROG_179 · KPROG_119 |
| 81 | RD EPAmpSim | 13 | KPROG_129 · KPROG_124 · KPROG_130 · KPROG_131 |
| 84 | Saturator | 18 | KPROG_178 · KPROG_181 · KPROG_141 · KPROG_179 |
| 85 | Warm Saturator | 22 | KPROG_142 · KPROG_141 · KPROG_180 · KPROG_066 |
| 86 | Fuzz | 3 | KPROG_061 · KPROG_062 · KPROG_132 · KPROG_134 |
| 89 | HMS Distortion | 2 | KPROG_060 · KPROG_063 · KPROG_064 · KPROG_135 |

## Shared-kernel hypothesis

Candidate pool (multi-type overlap): KPROG_019, KPROG_020, KPROG_021, KPROG_061, KPROG_062, KPROG_132, KPROG_178, KPROG_181, KPROG_141, KPROG_179, KPROG_129, KPROG_124.
Types sharing one kernel are distinguished by mode/param rows
(kernel count << type count); confirm per family with the G8.3
slot-binding probe.

## Exit criteria (per G9.3 wave gate)

- [ ] Slot binding VERIFIED for every type in the table above.
- [ ] Rust reimplementation of each distinct kernel (G9.3 law: all kernels
      reimplemented, modifiability is the goal).
- [ ] A/B per type vs vendor on-device (D wave gate, `xtask parity --coverage`).

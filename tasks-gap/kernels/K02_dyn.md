# Kernel Family K02 — Dyn (7 MFX types)

- **Wave:** C (G9.3 wave plan)
- **Depends on:** G9.2 (loader), G8.3 (slot-binding probe)
- **Data:** `docs/kernels/registry.json` (rows for types 33–78), `docs/kernels/programs.json`

## Types in family

| type | MFX | slots | candidate kernels |
| :-: | :-- | :-: | :-- |
| 33 | Compressor | 7 | KPROG_019 · KPROG_020 · KPROG_021 · KPROG_072 |
| 34 | Limiter | 7 | KPROG_019 · KPROG_020 · KPROG_021 · KPROG_072 |
| 35 | Sustainer | 7 | KPROG_019 · KPROG_020 · KPROG_021 · KPROG_072 |
| 36 | Gate | 7 | KPROG_019 · KPROG_020 · KPROG_021 · KPROG_072 |
| 45 | LOFI Compress | 8 | KPROG_019 · KPROG_020 · KPROG_021 · KPROG_072 |
| 76 | Transient | 5 | KPROG_036 · KPROG_037 · KPROG_050 · KPROG_158 |
| 78 | Mid-Side Compressor | 15 | KPROG_119 · KPROG_120 · KPROG_121 · KPROG_122 |

## Shared-kernel hypothesis

Candidate pool (multi-type overlap): KPROG_019, KPROG_020, KPROG_021, KPROG_036, KPROG_037, KPROG_050, KPROG_119, KPROG_120, KPROG_121.
Types sharing one kernel are distinguished by mode/param rows
(kernel count << type count); confirm per family with the G8.3
slot-binding probe.

## Exit criteria (per G9.3 wave gate)

- [ ] Slot binding VERIFIED for every type in the table above.
- [ ] Rust reimplementation of each distinct kernel (G9.3 law: all kernels
      reimplemented, modifiability is the goal).
- [ ] A/B per type vs vendor on-device (C wave gate, `xtask parity --coverage`).

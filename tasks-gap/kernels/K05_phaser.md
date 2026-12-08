# Kernel Family K05 — Phaser (7 MFX types)

- **Wave:** D (G9.3 wave plan)
- **Depends on:** G9.2 (loader), G8.3 (slot-binding probe)
- **Data:** `docs/kernels/registry.json` (rows for types 11–90), `docs/kernels/programs.json`

## Types in family

| type | MFX | slots | candidate kernels |
| :-: | :-- | :-: | :-- |
| 11 | Phaser 1 | 13 | KPROG_046 · KPROG_076 · KPROG_079 · KPROG_081 |
| 12 | Phaser 2 | 5 | KPROG_025 · KPROG_030 · KPROG_038 · KPROG_039 |
| 13 | Phaser 3 | 5 | KPROG_025 · KPROG_030 · KPROG_038 · KPROG_039 |
| 14 | Step Phaser | 16 | KPROG_027 · KPROG_028 · KPROG_078 · KPROG_148 |
| 15 | Multi Stage Phaser | 10 | KPROG_077 · KPROG_103 · KPROG_222 · KPROG_223 |
| 16 | Infinite Phaser | 8 | KPROG_031 · KPROG_241 · KPROG_032 · KPROG_035 |
| 90 | Phaser 100 | 11 | KPROG_163 · KPROG_193 · KPROG_226 · KPROG_240 |

## Shared-kernel hypothesis

Candidate pool (multi-type overlap): KPROG_025, KPROG_030, KPROG_038, KPROG_046, KPROG_076, KPROG_079, KPROG_027, KPROG_028, KPROG_078, KPROG_077, KPROG_103, KPROG_222.
Types sharing one kernel are distinguished by mode/param rows
(kernel count << type count); confirm per family with the G8.3
slot-binding probe.

## Exit criteria (per G9.3 wave gate)

- [ ] Slot binding VERIFIED for every type in the table above.
- [ ] Rust reimplementation of each distinct kernel (G9.3 law: all kernels
      reimplemented, modifiability is the goal).
- [ ] A/B per type vs vendor on-device (D wave gate, `xtask parity --coverage`).

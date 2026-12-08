# Kernel Family K04 — Mod (13 MFX types)

- **Wave:** C (G9.3 wave plan)
- **Depends on:** G9.2 (loader), G8.3 (slot-binding probe)
- **Data:** `docs/kernels/registry.json` (rows for types 18–87), `docs/kernels/programs.json`

## Types in family

| type | MFX | slots | candidate kernels |
| :-: | :-- | :-: | :-- |
| 18 | Tremolo | 8 | KPROG_031 · KPROG_241 · KPROG_032 · KPROG_035 |
| 19 | Auto Pan | 8 | KPROG_031 · KPROG_241 · KPROG_032 · KPROG_035 |
| 20 | Slicer | 25 | KPROG_114 · KPROG_115 · KPROG_116 · KPROG_117 |
| 21 | Rotary | 11 | KPROG_163 · KPROG_193 · KPROG_226 · KPROG_240 |
| 22 | VK Rotary | 20 | KPROG_033 · KPROG_147 · KPROG_150 · KPROG_152 |
| 23 | Chorus | 12 | KPROG_056 · KPROG_059 · KPROG_075 · KPROG_195 |
| 24 | Flanger | 13 | KPROG_046 · KPROG_076 · KPROG_079 · KPROG_081 |
| 25 | Step Flanger | 16 | KPROG_027 · KPROG_028 · KPROG_078 · KPROG_148 |
| 26 | Hexa-Chorus | 10 | KPROG_077 · KPROG_103 · KPROG_222 · KPROG_223 |
| 27 | Tremolo Chorus | 12 | KPROG_056 · KPROG_059 · KPROG_075 · KPROG_195 |
| 28 | Space-D | 10 | KPROG_077 · KPROG_103 · KPROG_222 · KPROG_223 |
| 72 | CE-1 | 4 | KPROG_024 · KPROG_084 · KPROG_090 · KPROG_091 |
| 87 | JUNO-106 Chorus | 4 | KPROG_024 · KPROG_084 · KPROG_090 · KPROG_091 |

## Shared-kernel hypothesis

Candidate pool (multi-type overlap): KPROG_031, KPROG_241, KPROG_032, KPROG_056, KPROG_059, KPROG_075, KPROG_077, KPROG_103, KPROG_222, KPROG_024, KPROG_084, KPROG_090.
Types sharing one kernel are distinguished by mode/param rows
(kernel count << type count); confirm per family with the G8.3
slot-binding probe.

## Exit criteria (per G9.3 wave gate)

- [ ] Slot binding VERIFIED for every type in the table above.
- [ ] Rust reimplementation of each distinct kernel (G9.3 law: all kernels
      reimplemented, modifiability is the goal).
- [ ] A/B per type vs vendor on-device (C wave gate, `xtask parity --coverage`).

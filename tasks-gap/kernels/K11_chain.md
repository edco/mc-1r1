# Kernel Family K11 — Chain (23 MFX types)

- **Wave:** F (G9.3 wave plan)
- **Depends on:** G9.2 (loader), G8.3 (slot-binding probe)
- **Data:** `docs/kernels/registry.json` (rows for types 49–71), `docs/kernels/programs.json`

## Types in family

| type | MFX | slots | candidate kernels |
| :-: | :-- | :-: | :-- |
| 49 | Overdrive → Chorus | 9 | KPROG_035 · KPROG_073 · KPROG_074 · KPROG_083 |
| 50 | Overdrive → Flanger | 10 | KPROG_077 · KPROG_103 · KPROG_222 · KPROG_223 |
| 51 | Overdrive → Delay | 9 | KPROG_035 · KPROG_073 · KPROG_074 · KPROG_083 |
| 52 | Distortion → Chorus | 9 | KPROG_035 · KPROG_073 · KPROG_074 · KPROG_083 |
| 53 | Distortion → Flanger | 10 | KPROG_077 · KPROG_103 · KPROG_222 · KPROG_223 |
| 54 | Distortion → Delay | 9 | KPROG_035 · KPROG_073 · KPROG_074 · KPROG_083 |
| 55 | OD/DS → TouchWah | 16 | KPROG_027 · KPROG_028 · KPROG_078 · KPROG_148 |
| 56 | OD/DS → AutoWah | 18 | KPROG_034 · KPROG_058 · KPROG_029 · KPROG_082 |
| 57 | GtAmpSim → Chorus | 16 | KPROG_027 · KPROG_028 · KPROG_078 · KPROG_148 |
| 58 | GtAmpSim → Flanger | 17 | KPROG_029 · KPROG_082 · KPROG_149 · KPROG_153 |
| 59 | GtAmpSim → Phaser | 17 | KPROG_029 · KPROG_082 · KPROG_149 · KPROG_153 |
| 60 | GtAmpSim → Delay | 16 | KPROG_027 · KPROG_028 · KPROG_078 · KPROG_148 |
| 61 | EPAmpSim → Tremolo | 14 | KPROG_044 · KPROG_045 · KPROG_047 · KPROG_057 |
| 62 | EPAmpSim → Chorus | 15 | KPROG_026 · KPROG_048 · KPROG_080 · KPROG_138 |
| 63 | EPAmpSim → Flanger | 16 | KPROG_027 · KPROG_028 · KPROG_078 · KPROG_148 |
| 64 | EPAmpSim → Phaser | 16 | KPROG_027 · KPROG_028 · KPROG_078 · KPROG_148 |
| 65 | EPAmpSim → Delay | 16 | KPROG_027 · KPROG_028 · KPROG_078 · KPROG_148 |
| 66 | Enhancer → Chorus | 9 | KPROG_035 · KPROG_073 · KPROG_074 · KPROG_083 |
| 67 | Enhancer → Flanger | 10 | KPROG_077 · KPROG_103 · KPROG_222 · KPROG_223 |
| 68 | Enhancer → Delay | 9 | KPROG_035 · KPROG_073 · KPROG_074 · KPROG_083 |
| 69 | Chorus → Delay | 13 | KPROG_046 · KPROG_076 · KPROG_079 · KPROG_081 |
| 70 | Flanger → Delay | 14 | KPROG_044 · KPROG_045 · KPROG_047 · KPROG_057 |
| 71 | Chorus → Flanger | 14 | KPROG_044 · KPROG_045 · KPROG_047 · KPROG_057 |

## Shared-kernel hypothesis

Candidate pool (multi-type overlap): KPROG_035, KPROG_073, KPROG_074, KPROG_027, KPROG_028, KPROG_078, KPROG_077, KPROG_103, KPROG_222, KPROG_029, KPROG_044, KPROG_045.
Types sharing one kernel are distinguished by mode/param rows
(kernel count << type count); confirm per family with the G8.3
slot-binding probe.

## Exit criteria (per G9.3 wave gate)

- [ ] Slot binding VERIFIED for every type in the table above.
- [ ] Rust reimplementation of each distinct kernel (G9.3 law: all kernels
      reimplemented, modifiability is the goal).
- [ ] A/B per type vs vendor on-device (F wave gate, `xtask parity --coverage`).

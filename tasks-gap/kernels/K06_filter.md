# Kernel Family K06 — Filter (8 MFX types)

- **Wave:** D (G9.3 wave plan)
- **Depends on:** G9.2 (loader), G8.3 (slot-binding probe)
- **Data:** `docs/kernels/registry.json` (rows for types 5–88), `docs/kernels/programs.json`

## Types in family

| type | MFX | slots | candidate kernels |
| :-: | :-- | :-: | :-- |
| 5 | Super Filter | 13 | KPROG_129 · KPROG_124 · KPROG_130 · KPROG_131 |
| 6 | Step Filter | 25 | KPROG_066 · KPROG_142 · KPROG_112 · KPROG_141 |
| 8 | Auto Wah | 13 | KPROG_129 · KPROG_124 · KPROG_130 · KPROG_131 |
| 9 | Humanizer | 15 | KPROG_119 · KPROG_120 · KPROG_121 · KPROG_122 |
| 10 | Speaker Simulator | 5 | KPROG_036 · KPROG_037 · KPROG_050 · KPROG_158 |
| 73 | SBF-325 | 11 | KPROG_070 · KPROG_041 · KPROG_043 · KPROG_071 |
| 79 | Tone Fattener | 3 | KPROG_061 · KPROG_062 · KPROG_132 · KPROG_134 |
| 88 | Multi Mode Filter | 6 | KPROG_228 · KPROG_231 · KPROG_232 · KPROG_233 |

## Shared-kernel hypothesis

Candidate pool (multi-type overlap): KPROG_129, KPROG_124, KPROG_130, KPROG_066, KPROG_142, KPROG_112, KPROG_119, KPROG_120, KPROG_121, KPROG_036, KPROG_037, KPROG_050.
Types sharing one kernel are distinguished by mode/param rows
(kernel count << type count); confirm per family with the G8.3
slot-binding probe.

## Exit criteria (per G9.3 wave gate)

- [ ] Slot binding VERIFIED for every type in the table above.
- [ ] Rust reimplementation of each distinct kernel (G9.3 law: all kernels
      reimplemented, modifiability is the goal).
- [ ] A/B per type vs vendor on-device (D wave gate, `xtask parity --coverage`).

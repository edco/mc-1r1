# Kernel Family K09 — Pitch (2 MFX types)

- **Wave:** D (G9.3 wave plan)
- **Depends on:** G9.2 (loader), G8.3 (slot-binding probe)
- **Data:** `docs/kernels/registry.json` (rows for types 47–48), `docs/kernels/programs.json`

## Types in family

| type | MFX | slots | candidate kernels |
| :-: | :-- | :-: | :-- |
| 47 | Pitch Shifter | 10 | KPROG_077 · KPROG_103 · KPROG_222 · KPROG_223 |
| 48 | 2Voice Pitch Shifter | 20 | KPROG_033 · KPROG_147 · KPROG_150 · KPROG_152 |

## Shared-kernel hypothesis

Candidate pool (multi-type overlap): KPROG_077, KPROG_103, KPROG_222, KPROG_033, KPROG_147, KPROG_150.
Types sharing one kernel are distinguished by mode/param rows
(kernel count << type count); confirm per family with the G8.3
slot-binding probe.

## Exit criteria (per G9.3 wave gate)

- [ ] Slot binding VERIFIED for every type in the table above.
- [ ] Rust reimplementation of each distinct kernel (G9.3 law: all kernels
      reimplemented, modifiability is the goal).
- [ ] A/B per type vs vendor on-device (D wave gate, `xtask parity --coverage`).

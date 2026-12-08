# Kernel Family K17 — LFO Set (Wave A, G9.3)

- **Wave:** A — "LFO set"
- **Depends on:** G9.2, G8.3
- **Data:** `docs/kernels/wavea_sig.json`

## Law

LFO = small phase-unit program publishing modulated values (no delay bank).
Signature `ph ≥ 6`, `instr ≤ 60`: **K098(1p,33i)** · **K264(4p,43i)** ·
**K265(4p,51i)** · **K266(4p,56i)** (4 candidates; ops `ph_clamp/ph_wrap/
mac_p1*` — clamp-based triangle/sine, rate from `c6` params). K067–K068,
K100 (≤41 instr, `newton`+`ph_clamp`) = rate-scaling companions (division
via Newton for slow-rate precision). The K114 listing shows the consumer
side: LFO phase published over mailbox cells `2040–2043`.

## Status & exit criteria

Status: **DECOMPILED** — algorithm notes in
`docs/kernels/NOTES-waveA.md` §Modulator/LFO (K098 = 8-channel LFO bank
with lossy-resonator smoothing; K264–266 = PWL-parabola shaper + one-pole
`k=0.0077754` smoothing, publishes mailbox `2044–2047`; full law +
constants there). Exit: Rust port (RAW format), LFO-rate A/B (wave-A gate).

Blockers (2026-12-08 G9.3 rig census): K098 undecodable at insn 13
(RAW class `0x45c`); K264–266 undecodable at insn 0 — none run on the
rig → class recovery = **G9.5** (first target).

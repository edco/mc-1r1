# Kernel Family K21 — VA-Model / Strike-Resonator Drums (waves B/D, G9.3)

- **Wave:** B (drum trigger DSP) / D (VA-model family)
- **Depends on:** G9.2, G8.3
- **Data:** `docs/kernels/listings/K146.lst`, `docs/kernels/wavea_sig.json`

## Law

Only three programs read the bank-5 note zone (`A030–A06F`, the measured
note table): **K146, K147, K187**. K146 (136 instr, full listing) is a
note-triggered **strike-resonator**: phase excitation (`ph_add` pitch const
`16.0157`, `ph_clamp` strike), resonator pair with poles `0.998047`/
`0.996094`, `hset h4` rate constants, delay-tap tail (`402D` write,
`4034` read) = struck-string/resonant-body model (analog-modeling kit
tones). K228–K234 (10p, `log2+atanh+exp+newton`) = closed-form curve set
(tanh saturators / pitch math) — VA specialty curves.

## Status & exit criteria

Status: **CENSUSED** (note-zone readers = VERIFIED unique set). Decompile
K146/147/187 → notes; Rust port; drum A/B (factory kit gate, wave B).

Blockers (2026-12-08 G9.3 rig census): K146 undecodable at insn 0;
K187 tap-blocked (XTAP insn 56); K228–229/231–233 undecodable at insn 0.
Portable today: K147, K230, K234. Jump/tap/class work = **G9.5**.

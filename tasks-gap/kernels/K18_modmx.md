# Kernel Family K18 — Mod Matrix / Voice Mailbox Relay (Wave A, G9.3)

- **Wave:** A — "mod matrix"
- **Depends on:** G9.2, G8.3
- **Data:** `docs/kernels/wavea_sig.json`, `docs/kernels/listings/`

## Law

The bank-1 pair mailbox (`22NN`) is the modulation bus (Vol. II ch.6 §7.1:
"mailbox between the main program and the voice sections"). Only two
programs touch it: **K009** (k22=83 cells, 43 params, delay-window
r85/w61, 78 instr) and **K010** (k22=34, 51 params, 77 instr) — matrix
table kernels (param cells = routing rows; `mac_p1` = depth scaling).
High-param relay candidates: K111/K112/K113 (30–32 params, no phase) —
disambiguate vs K15 at probe.

## Status & exit criteria

Status: **CENSUSED** (sole mailbox users = VERIFIED unique; role =
HYPOTHESIS). Related: K094–K097 publish modulation to mailbox
`205E–2061` (allpass/depth relay, decomposed — see
`docs/kernels/NOTES-waveA.md`).
Decompile K009/K010 → note (slot/dest/depth record layout); Rust port of
the matrix engine; A/B: mod-routing smoke (pitch-vib → 3 destinations).

Blockers (2026-12-08 G9.3 rig census): K009 undecodable at insn 28,
K010 at insn 1 (mixed code/data image) → rig/class work = **G9.5**.

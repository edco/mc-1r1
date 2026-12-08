# Kernel Family K20 — Master Path (volume/pan) + System Routing (Wave A, G9.3)

- **Wave:** A — "master path (volume/pan)"
- **Depends on:** G9.2
- **Data:** `docs/kernels/listings/K007.lst`, `docs/kernels/listings/K001.lst`

## Candidates (VERIFIED structural, role = HYPOTHESIS)

- **Volume/pan**: K007 gain legs (`(1+g)·in` stereo pair, param `c01e`)
  — same kernel as K19 (the master/MXM stage is one program).
- **System routing/thru**: K001–K004 (0 params, bank-7 hw-counter reads,
  e-window copy engines; full listing K001 = 185 instr: counter-gated
  cell copies, ring index mod-511, LCG-style rate constants). Family K12
  (Thru, wave F) shares these programs; the tone "dry routing" role binds
  the same set — one probe covers both.

## Status & exit criteria

Status: **DECOMPILED** (K001/K007 listings). Rust port with the K19 engine;
A/B: master-volume curve + pan law smoke vs stock.

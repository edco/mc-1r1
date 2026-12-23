# `dsp/legacy/` — historical / proof-of-concept kernels

Not compiled by `dsp-build` and not referenced by any test. Kept for
provenance: these were the first clean-room BMC kernels (tasks 4.x / G4,
G9 in `mc-1r1/tasks*/`), written before the `bmc_edsl` StereoSig porting
convention (named layout tables + `StereoCells`/`Cells` views + baseline
oracle + bit-exact diff).

The stock-reproducing segment files live directly in `mc-1r1/dsp/`;
their baseline (oracle) builders live in `mc-1r1/dsp/baselines/`.

Files:

- `dsp0_osc.rs` — voice oscillator kernel draft (task 4.2 / G9.3, DPC0 contract).
- `dsp2_filt.rs` — DSP2 filter draft.
- `dsp4_mix.rs` — DSP4 mixer draft.
- `fx_thru.rs` — FX pass-through smoke kernel.
- `master_bus.rs` — master bus draft.
- `poly4_saw.rs` — 4-voice saw draft.

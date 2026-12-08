# Kernel Family K15 — SVF / Biquad Filters (Wave A, G9.3)

- **Wave:** A — "SVF (all modes)"
- **Depends on:** G9.2, G8.3, G1.3
- **Data:** `docs/kernels/wavea_sig.json`

## Law

Filter arithmetic signature (VERIFIED from decode): `mac_p1*` coefficient
MACs + bank-0 state cells + `c6` param coefficients, no delay-bank window,
no LUT. Resonator constants seen: pole pair `0.998047/−0.998047` and
`0.996094` (K146/K114 listings), `1/√2 = 0.707107` M/S junction (K114).
Candidate pool (params, no phase, >90 instr, 10 programs):
K020(8p,205i) · K179(16p,190i) · K019(8p,173i) · K021(8p,170i)
· K180(20p,164i) · K181(17p,164i) · K111(31p,152i) · K113(32p,150i)
· K112(30p,147i) · K022(4p,128i). K111–K113 (30–32 params) are also
top candidates for the mod-matrix param relay — disambiguate at probe.

## Status & exit criteria

Status: **DECOMPILED for anchors** — K111/K112/K113 = stereo 4-stage
biquad cascade, M/S `1/√2` input, per-stage param pairs + state quads
(law + constants in `docs/kernels/NOTES-waveA.md` §Filter kernels).
K019/020/021/179–181 reclassified: lossy resonator cascades
(`0.998047/0.996094/0.99997`) = reverb/chorus comb substrate → wave C/D
(K03/K05/K13 rows). Exit: param-layout binding (G8.3), Rust port,
filter-sweep A/B (wave-A gate: landmarks ≤ 3 %).

Portability (2026-12-08 G9.3 rig census): **K111/K113 ported bit-exact**
on the host rig (`dsp-model` goldens); K019 (resonator cascade) ported;
K112 undecodable at insn 0 (class/image structure) → **G9.5**.

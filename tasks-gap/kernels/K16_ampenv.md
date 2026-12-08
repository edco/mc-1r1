# Kernel Family K16 — Amp Envelopes (Wave A, G9.3)

- **Wave:** A — "amp env"
- **Depends on:** G9.2, G8.3, G1.3
- **Data:** `docs/kernels/wavea_sig.json`

## Law

Envelopes are **software ramps, not hardware units and not LUTs** (VERIFIED:
zero `ldb5`/ENV_CURVE use in the catalog; Vol. II native_ops notes envelopes
run "every N samples with a counter and a jump"). Signature: `cmp` +
`setflags` + `cond` segment legs + `addxy` ramp + saturation, few MACs,
no phase, no delay window. Candidate pool (params-only, ≤90 instr, 26):
K062(3p,77i) · K061(3p,64i) · K096(8p,57i) · K064(2p,56i) · K060(2p,49i)
· K220(2p,47i) · K199(3p,42i) · K094/K097/K095(8p) · K156 · K183 · K168 ·
K036 … (predicate `!ph && c6>0 && !d4 && !m8 && !k22 && instr<=90`).
The 8-param quartet K094–K097 is RETRACTED as envelope: decomposed
(see notes) = stereo allpass fractional-delay chains + depth relay to
mailbox `205E–2061` (chorus modulation network, → K18/K03).

## Status & exit criteria

Status: **CENSUSED (revised)** — census law re-verified (no software-ramp
envelope kernel in the catalog: zero cmp-segmented ramps in the non-delay
pool, zero ENV-API users; see `docs/kernels/NOTES-waveA.md` §Open
questions). Envelope law: per-partial inside the phase+params tone pool
(83), or ARM-side param dispatch. Binding = G8.3 probe (param writes on
note events). Then: Rust port, env-times A/B at 3 param sets.

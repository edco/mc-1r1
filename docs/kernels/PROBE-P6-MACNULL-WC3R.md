# P6-MACNULL-WC3R — probe design (queued 2026-12-12; bench-window, user-owned)

**Target.** The single `inferred`-floor word of seg 1458:
`mac_p1wc3r r4, r5, #0@8:32, #0@4, r1` (words `580d 4978`, imm slots
zero). Context (SURVEY-1 §15): inertness REFUTED by dataflow (r4's
only writer; feeds the lane-B biquad multiplicatively; reaches audio
out `[200b]`); the MEASURED lane-A twin `mac_p1wc3 r0, r1, #0@2:32,
#0@6, r5` constrains the law to `dest = X·regcoef + Y + C`. Undecided
offline: write-back form, immediate inclusion, rounding/quantization,
register-field generality. This probe set decides all of it.

**Design law.** Every probe word is emitted by
`tools/gen_probe_macnull.py` and round-tripped through `disasm`
asserting the exact intended unit text — layout claims are machine-
verified at generation, never asserted by comment. Probe words carry
the seg-1458 co-units rewritten as harmless scratch stores
(`st r0 [0010]@1 | st r1 [0011]@2 | st r5 [0012]@3`): preloaded
`r5=X`, `r1=K`, `r4=sentinel` survive; side effects hit scratch slots
only. The co-unit words are REQUIRED for the wc3r variant to decode
(zero words decode as `wc0` — verified, and itself a family fact).

**Stages** (agenda `docs/kernels/p6_macnull_wc3r_probes.json`, 200
probes, merged into `probe_campaign` automatically):

| stage | n | question |
|---|---|---|
| m1/p | 12 | Y=C=0: overwrite-product vs INERT vs ACCUMULATE (r4 preloaded as sentinel seed[4]; X≠K seeds) |
| m2/y, m2/c, m2/f | 36 | immediates Y=-0.375 / C=1.25 / both: inclusion + addition stage |
| m3/twin, m3/twinf | 24 | measured lane-A word, same seeds, roles swapped: commutativity vs the measured family law (device is arbiter) |
| m4/round0-7 | 8 | custom regs: LSB grid ((1+2⁻²³)², half-way, sign parity) + (300,300) saturation: rounding law + overflow |
| m5/fam/×10 | 120 | (D,X,K) field sweep incl. ALIAS cases D==X, D==K (in-place accumulate check), 12 seeds each |

**Candidate laws** (predictions computed offline, compared bit-exact
on RAW u32): `mul_chain_rne` (RNE mul, RNE adds), `fma_single`
(single-round), `mul_only` (immediates ignored), `inert`,
`accumulate`, `dsp_quant_product` (product quantized to the ISA
number grid, saturating at 512).

**Bench procedure**
```
python3 tools/probe_campaign.py --run --port /dev/ttyACM0
python3 tools/gen_probe_macnull.py --report
```
Journal is resumable (crash-pause, per-probe `done` lines). No
poking needed beyond register preload: this op's inputs are
registers + immediate words, so the vacuity problem of captured-RAM
probes (all-zero parameters, SURVEY-1 §15) does not apply — the
probe words carry their own nonzero values.

**Acceptance (honesty ladder)**
- `measured` (this word): m1+m2+m3, 12/12 seeds, ONE law globally
  consistent, `inert` and `accumulate` refuted, twin commutativity
  12/12. Verdict: `p6_macnull_verdict.json`.
- `exact` (family law): m4 (rounding + saturation) and m5 (field
  sweep, alias cases) 12/12 under the SAME law. Then the isa.json
  promotion protocol (census 1,561 identical, partition selftest,
  collisions, asm suite, golden zero-diff under quarantine-off).
- Refutation paths recorded, not patched: device r4 == sentinel →
  inert (the k1458 lane-B interpretation collapses; RECORDED);
  r4 == sentinel+product → accumulate (biquad model changes);
  m5 alias mismatch → field law is word-specific (no family
  promotion).
- Selftest of the fit path: fake-journal simulation (mul_chain
  generator) reproduces PASS on both gates; the grid discriminates
  (m4/round4 kills `fma_single`; m4/round6-7 kill `dsp_quant`).

## RESULTS (executed 2026-12-12, verdict p6_macnull_verdict.json)

Measured gate: **PASS** - law `dest = rX*Y + rK*C` (two-product),
12/12 on m1/m2/m3, inert+accumulate refuted. m4 (rounding/saturation):
**PASS** 8/8. m5 field sweep: all K in {0..6} probes fit (96/96);
K=7 (0x7f00) = silicon special mode (coefficient = post-write r7,
r7 self-write side effect): 10/24 deviate, recorded, not promoted.
10 seed0 m5 probes = stale-preload harness artifact (fixed by the
restore patch; law-consistent on the registers actually in effect).
Word floor promoted inferred->MEASURED; family law measured for
K in {0..6}. Model: k1458_fx.rs G4 resolved.

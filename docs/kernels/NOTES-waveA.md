# Wave A per-kernel algorithm notes (G9.3 step-1, pass 2, 2026-12-08)

Method: full disassembly through the ISA oracle (`roland-plugout-reveng/asm`),
read-out of cells/constants. Number format (Vol. II ch.2 §1, **[exact]**):
**RAW** = 32-bit sign-magnitude, 2-bit scale `s`, ranges |v| < 1/8, < 2,
< 32, < 512 (resolutions 2^−32…2^−20). Constants below are RAW-decoded
decimals. Listings: `listings/K<nnn>.lst` (NOP/raw lines elided).
Status: **VERIFIED** = law read from the decoded listing.

## Unit law (VERIFIED, applies to every kernel below)

- `f6 rD, rY` = `rD + h(Y−8) mod 512` — 512-slot ring step (explains the
  "mod-511" counter in K001); `f7` = section marker (no effect); `f4` =
  register rotate. Vol. II §596–599.
- Phase unit: `ph_mod2` = (x mod 2)/2; `ph_tri` = 1−2|wrap(−x−1.5)|;
  `ph_clamp` = clamp(x,−1,1). Vol. II §583–586.
- `ymacd rD, rX, imm` = `rD + x·acc` Horner step (MPORT SDK §99).
- Delay: `tapreq` lands results at `[h5..h5+2]` (bank 2); `h4` = delay base.
- **Zero LUT usage in the whole catalog** (no `ldb5*`/`ldidx` users) —
  table-free synthesis is the engine law.

## Modulator / LFO kernels (family K17) — DECOMPILED

**K098** (33 instr, 1 param `C1FC`/`C20B`) — 8-channel LFO bank. Eight
identical legs: phase add `ph_add` from per-channel rate cell (`009E…00A3`
state, phase out `00B1…00C4`), each output smoothed by a lossy resonator
trio (constants `0.996093/−0.996093`, `0.99902344/−0.99902344`, `0.998047`),
shaped by `ph_clamp` + `mul #4` + `mul #0.41421` (=√2−1, 22.5° phase
balance), published to state cells `0084–008A`. 8 channels = the MC-101
mod-source set (VERIFIED count).

**K264 / K265 / K266** (43–56 instr, 4 params `C258–C25B` family per leg)
— modulation shaper + publisher, 4 legs. Law per leg (VERIFIED from K264):
phase → `mul #2` → `ph_clamp` → `absadd #−0.25` → `max 0` → `subxy #1.75`
→ `mul` (self) → `mac_p1 #0.375` chain = **PWL parabola sine approximation**
(squared clamped triangle); then one-pole smoothing pair
`#0.0077754/#0.992224596` (complementary = 1, fc ≈ 55 Hz @44.1 k) and
resonator pair `#0.968794/−#0.968794`, `#1.894188`; depth = param `×2.8`,
rate = param `×67.2`; output → **mailbox `2044–2047`** (stereo pair
`2046/2047` per leg). Consumer side confirmed in K114 (reads `2040/2041`).

## Modulation network — chorus allpasses (families K18/K03) — DECOMPILED

**K094 / K095 / K096 / K097** (19–73 instr, 8 params each) — stereo
**allpass fractional-delay chains**: 2-tap recursions with the pair
`1.312514305 / −0.49451351`, `−1.920993805 / 0.960496902` (= −a/2,
half-pole pair), `1.919433594 / −0.92255497`, gains `0.0454998612 /
0.0909997225` and `0.70175743 / −1.403514862 / 0.70175743` (centered
3-tap allpass); per-leg state quads `04DB…0515` (K094) / `0551…057E`
(K095). Tail: depth relay `mac_p1w2` chains × params → mailbox
`205E–2061`. These are **not** envelopes (earlier K16 hypothesis,
RETRACTED — see K16 stub).

## Filter kernels (family K15) — DECOMPILED anchors

**K111 / K112 / K113** (147–152 instr, 30–32 params) — **stereo 4-stage
biquad cascade**. Input via mailbox `2034/2035` with `1/√2 = 0.707107`
M/S crossover (`addxy r0±r4`); each stage: coefficient pairs from params
(`C20B…C210` per stage), state quads (`00E8…00F6`), `mac_p1` +
`mac_p1p2c0y` biquad legs, `addxy` mix-forward. 31 params ≈ 4 stages ×
cutoff/resonance pairs + mix. Primary tone-SVF anchor; param layout
binding = G8.3 probe.

**K019 / K020 / K021 / K179–K181** (170–205 instr, 8–20 params) — **lossy
resonator cascades** (not tone SVF): input × gain (param) → resonator pair
`0.998047/−0.998047 + 0.996094` → allpass legs with `0.99997`, state
quads (`0594…05A5` in K020); input from mailbox (`2064/2065` in K020).
This is the reverb/chorus comb substrate (same constants as K114) —
move to wave C/D family rows.

## Math services (shared library) — DECOMPILED

**K060–K064, K106–K109** (26–77 instr, 2–3 params) — transcendental
service kernels: `log2split` + `mul #0.69314718` (ln 2) = log2/exp2;
`atanhsplit` + 3× `newton` + series `#0.666666664, #0.4, #0.285714284`
= **2/3, 2/5, 2/7** → atanh(x) = 2(x + x³/3 + x⁵/5 + x⁷/7) (VERIFIED
coefficient match); `recipseed/divseed` + Newton division;
`mul #6.060471`, `mul #0.0625` scaling legs. Consumer law: pitch math
(2^(n/12)) and the tanh-saturator curve for the distortion family
(log2/exp/atanh users in K228–K234, K056–K059, K119–K124).

## System / master kernels (families K12/K19/K20) — DECOMPILED

**K001** (185 instr, 0 params) — system routing/thru: hw-counter-gated
cell copies (bank-7 `E060…E06F` reads), 512-ring step (`f6`), LCG-style
rate constants, mod-511 index (`mov r7,#511` + `cmp`), param-free.
Full listing `listings/K001.lst`.

**K007** (18 instr, 1 param `C01E`) — master/MXM stage (sole MXM writer):
gain `(1+g)·in` (`mac_p1w2` pattern) → MXM `860E/860F`, `861F`; MXM
outputs `820A/820B` → `8478/8479`; frame stamp `E043 → A026`; 24 mailbox
→ MXM routing legs (`ld 2048+2k, st 8620+2k`). Listing `K007.lst`.

## Strike-resonator drums (family K21) — DECOMPILED (K146)

**K146** (136 instr, 15 params, note-zone reader `A062`) — note-triggered
strike-resonator: pitch constant `#16.0157471` phase add, `ph_clamp`
strike gate, resonator pair `0.998047/0.996094` (same family constants),
`hset h4` rate constants, body tap: delay write `402D` / read `4034`,
`f6` ring gate. K147/K187: same signature (probe-pending). Listing
`K146.lst`.

## Modulated-delay FX core (wave C/D evidence, family K03/K04) — DECOMPILED

**K114** (118 instr, 26 params) — modulated allpass-resonator delay core:
pole pair `0.998047/−0.998047` + `0.996094` resonators, 7 delay taps
(`40B4–40BC` writes/reads), `1/√2` M/S junction, clamped-phase LFO
consumer (mailbox `2040/2041` in, `2042/2043` out), `ph_clamp` feedback
saturation. Listing `K114.lst`.

## Open questions (honest)

1. **Tone amp envelope**: no software-ramp envelope kernel exists in the
   catalog (no cmp-segmented ramp in the non-delay pool; no ENV-API user
   in any kernel). Law: envelope law = software ramp (Vol. II native_ops);
   binding = computed inside the phase+params tone kernels (83-pool) per
   partial, or ARM-side via param dispatch (`KernelParamGateDispatch`
   modes 2–8). Resolve with the G8.3 probe (load one tone, watch param
   writes at note events).
2. **OSC pool** (83 phase+params programs): role binding per MFX/tone
   remains HYPOTHESIS (fingerprint law + this pass's unit law narrow it;
   probe binds).
3. SVF param layout (`C20B…` per-stage binding) = probe.

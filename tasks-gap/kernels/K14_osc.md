# Kernel Family K14 — Tone Oscillators (Wave A, G9.3)

- **Wave:** A (tone) — G9.3 wave plan: "osc set (saw/square/tri/sin/sync/noise + PW/PWM/SuperSAW)"
- **Depends on:** G9.2 (loader), G8.3 (slot-binding probe), G1.3 (param registry)
- **Data:** `docs/kernels/wavea_sig.json` (census signatures), `docs/kernels/programs.json`

## Synthesis law (VERIFIED, full-catalog decode 2026-12-08)

No program in the 301-image catalog uses `ldb5*`/`ldidx` LUT transfers:
**oscillator waveforms are table-free piecewise-polynomial synthesis.**
The toolkit (ISA semantics, Vol. II instruction_set_reference §583–586 +
mport SDK §99):

| unit | semantics | role |
| :-- | :-- | :-- |
| `ph_add` / `ph_wrap` | phase accumulate, wrap (mod 2) | phase oscillator core |
| `ph_mod2` | `(x mod 2)/2` | saw from accumulating phase |
| `ph_tri` | `1 − 2·|wrap(−x − 1.5)|` | triangle (→ square via abs) |
| `ph_clamp` | `clamp(x, −1, 1)` | soft saturation, PW/PWM clipping, SuperSAW stack |
| `ymacd` Horner chains | `y + x·acc` (SDK sample = 1/6, 1/2, 1 ⇒ sine Taylor) | sine shaping, allpass |

Candidate pool (phase + params, no delay/MXM/mailbox/note zone, 83 programs,
instr desc): K279(10p,274i) · K280(10p,250i) · K278(10p,246i) · K142(22p,234i)
· K216(9p,234i) · K043(10p,220i) · K141(20p,212i) · K215(9p,209i)
· K041(10p,187i) · K119–K123(15p,~155i) · K071(10p,148i) … (full list in
`wavea_sig.json`, predicate `ph>0 && c6>0 && !d4 && !m8 && !k22 && !notes`).
`ph_tri` users K215/K216/K217 = triangle/saw set (VERIFIED unit use);
`ph_clamp`-heavy K114–K118 are modulated-delay (chorus) cores, not oscillators
(listing `docs/kernels/listings/K114.lst` shows resonator poles + delay taps).

## Shared math services (VERIFIED)

K060–K064, K106–K109 = transcendental library kernels: log2 (`log2split`
+ ln2 `0.69314718`), atanh (Newton ×3 + series `2/3, 2/5, 2/7` =
`0.666666664, 0.4, 0.285714284`), Newton division (`recipseed`).
`f6` = 512-ring step, `f7` = section marker. Law + listings in
`docs/kernels/NOTES-waveA.md` §Math services.

## Status & exit criteria

Status: **CENSUSED** (structural law VERIFIED; role binding = HYPOTHESIS).

- [ ] Decompile each distinct candidate to an algorithm note (G9.3 step 1).
- [ ] Slot binding via G8.3 probe (load one factory tone, read ProgListPkt).
- [ ] Rust port + A/B (wave-A gate: pitch, harmonics within G8.1 tolerance).

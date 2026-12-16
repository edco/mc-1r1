# MC-101 eDSL Porting Log

Dedicated append-only record of per-segment eDSL port work, one section per
segment (newest on top). This is the process log for the Worker/Manager
workflow in [`EDSL-PORTING-PLAYBOOK.md`](EDSL-PORTING-PLAYBOOK.md) — it is
**not** the owner's roadmap (`BACKLOG.md`, edited only by the owner).

Rules for every entry:
- Use the template in Playbook §2 Rung 4; fill every field (`N/A` + reason if
  a field does not apply).
- **Record the certifying command verbatim**, including every `--seed-*` /
  value flag, so a control run can be replayed exactly (an unseeded `compare`
  of a Bank-6-compute segment is all-zero → `VACUOUS`, not a regression).
- **Pin the artifact digest.** CP-SAT is nondeterministic: the same kernel
  re-emits different code every `cargo test`. The digest identifies *which*
  image the silicon cert was run on. A digest moving on a later `cargo test`
  is **expected** and is **not** a regression signal — regressions are judged
  on silicon, not on artifact bytes.

Digest helper (u16 little-endian over the JSON `words` array):
```bash
python3 -c "import json,hashlib,sys;w=json.load(open(sys.argv[1]))['words'];print(hashlib.sha256(bytearray(sum([[x&0xFF,x>>8] for x in w],[]))).hexdigest())" <path.asm.json>
```

---

## seg 1458 — `k1458_fx`  (native DSP 5)
- **Status:** OPEN — Rung 0/1 pass; **Rung 2 = MISMATCH** (outlets observable via
  `cond`-gate neutralization); **Rung 3 root cause pinned on silicon** (probes
  P1–P5, `mc-1r1/tools/probe_r3_outgain.py`, DSP5, 2026-12-16): the port's
  output-gain stage violates three ISA laws, now documented as `AUDIO_AND_DSP.md`
  laws **14** (`ymacd` discards the accumulator and writes back `rY += X*Y`),
  **15** (intra-bundle `mul|mul` chains FORWARD), **16** (`bic rD, rX, #imm`
  ignores rX → constant `+-imm`). The compiler lowers eDSL `mac` to `ymacd`
  (`isa_bridge.toml:42`) where sim models `rD += X*Y` — unmodeled divergence;
  the port's `mul r1,r6,r4 | mul r0,r1,r4` bundle clobbers the R outlet
  (observed `0x200B` all-zero vs stock +1.03..+1.38); the 15 emitted
  `bic r?, r?, #imm` wet-selects pin wet gains to `+-imm` (observed
  `0x03BC/BE` ~1e-7 vs stock −0.081/+3.68). Fix is **tooling + port** (bridge
  semantics, scheduler WAR rule, port output-stage rewrite) — Rung 3/4 work, not
  a one-line patch.
   - **Manager audit (2026-12-16): Rung 3 APPROVED.** Probes P1–P5 isolate each law
     before the claim (Hard Rule 1); toolchain untouched, harness oracle untouched,
     probe is a new mc-1r1 tool; k845 Control A/B BIT-EXACT. Bridge/sim bug
     confirmed (`isa_bridge.toml:42` -> `mad`; `interp.rs Op::Mac`/`eval_bic` model
     silicon-wrong semantics). This is a **sim-coverage gap** -> new **Hard Rule 8**
     (green `cargo test` is not silicon proof; close gaps with a sim unit test
     asserting the silicon law). Fix is **Control-A/B-gated** (bridge + Tier 2 +
     CP-SAT) and must land the sim tests for laws 14/15/16 before the port rewrite.
- **Port:** `mc-1r1/dsp/k1458_fx.rs`   **fixture:** `.../examples/k1458_fx.rs`
- **Port fidelity (Rung 0):** 123 exact + 25 measured, 0 inferred, 0 raw (quarantine off).
- **Compile (Rung 1):** halfwords=1235 / cycles=146 (stock 1316 / 148); IR ops=581;
  raw lines=0; poked relocs=48; cargo test: green.
- **Artifact digest (pinned):** `sha256(words)`=`2f3525a9…` (1225 hw, Rung 2 run);
  earlier pins `b1a07a6c…` (1235) / 1231 on other runs — CP-SAT nondeterminism,
  expected. Silicon is the certifying evidence, not the digest.
- **Certifying command (verbatim, `--samples 64` window):**
  `python3 mc-1r1/tools/dsp_silicon_harness.py compare --dsp 5 --prog-a stock:1458 --prog-b roland-plugout-reveng/sdk/bmc_edsl/target/e2e/k1458_fx.asm.json --in-cells 2008,2009 --out-cells 2008,0352,0360,036e,200a,200b --samples 64 --stimulus dc --seed-bank6-auto --seed-poked-auto --bank6-value 0.5 --poked-value 0.5`
  *(≥64 samples required: 32 leaves outlets below the RAW flush-to-zero floor on
  both sides → VACUOUS. `0.5` seeds required; unity 1.0 silences the FX. Outlet
  content is the seeded-ENV DC state, stimulus-independent: `dc` and `sustained`
  give bit-identical outlet trajectories.)*
- **Silicon result (Rung 2): MISMATCH** (exit 1; logs `/tmp/opencode/r2/`,
  `/tmp/opencode/r3/`). Observability **closed**: `neutralize_cond_gates` rewrites
  the image's only `cond` bundle (hw 0x051C `cond 0,15,8`) to unconditional
  `[200A]/[200B]` stores (A stays 1316 hw; B stores unconditionally, last bundle
  `1E05 9FE0 8FE2 200A 200B`). Control `--no-neutralize-cond-gates`: A → 0
  non-zero words (law-8 wedge), B → 129 → neutralization necessary + sufficient.
  Sustained 64/64 @0.5 (non-vacuity: A=400, B=185 non-zero): stock `0x200A`
  −0.042..−0.098 (63/64), `0x200B` +1.03392..+1.37855 (127/127); port `0x200A`
  = LSB floor 1.5e-08..3.1e-08, `0x200B` = **all-zero**. Seeding symmetric
  (117 Bank-6 cells incl. `c2cd`; 48↔48 poked slots incl. `wet_bic_scale`
  0.5↔0.5, `post_bic` 0.5126↔0.5126) → not a seeding artifact. First divergence
  = frame 0 `0x03BC` (A −0.0810691 vs B 4.098e-08; B sample 0 word = its
  `tank4_ka` reloc slot @0x03BC); `0x03BE` B runs 11.03× hot at frame 1.
  *(Correction of earlier draft: the "0x200B 2:1 limit cycle 11.40/22.80" line
  was a transcription artifact — that pair is the `0x03BE` trajectory; the
  traced `0x200B` is all-zero.)*
- **Bisect (Rung 3 step 1):** `--out-cells 03b8,03ba,03bc,03be,03bf,200a,200b`
  (s64 dc 0.5, log `/tmp/opencode/r3/bisect_s64dc.log`, 391 mismatches):
  divergence in all 7 cells from samples 0–2; B `0x03BE` = 3.7e-08 for samples
  1–8 (stock −0.179) → the wet comb + output stage, not the tanks.
- **Micro-probes (Rung 3, DSP5, `mc-1r1/tools/probe_r3_outgain.py`, all inputs
  harness-DPC-fed, results from fixed cells/outlets; log `/tmp/opencode/r3/probes.log`,
  `probe_p5.log`):**
  - P1 baseline (`1E05 0FE0 1FE2 0300 0301 0902 2401 1E05 AFE0 AFE2 0010 200A`):
    mul + store incl. `st [200a]` readable → outlet stores work standalone.
  - P2 (`0A04 AE70 9E1B FFFF` = `bic r2, r0, #-0.1176147459`): `0x0010 = imm`
    for all 5 rX seeds → law 16.
  - P3 (`1503 1402 0442` = `mul r1,r0,r2 | mul r0,r1,r2`): `[0020]=0.125`
    (2/2 frames) → forward, law 15.
  - P4 (`0A02 AE70 9E1B` = `ymacd r0, r1, r2`): `r0=X*Y`, `r2+=X*Y` (3/3 frames)
    → law 14; eDSL sim models the opposite.
  - P5 (`0A03 CE50 2800` = `bic r4, r3, #0.5`): `r4=0.5` constant, r3 pass-through
    (5/5 seeds) → no 2-destination select law; sign-select via bic is impossible.
- **Bank-6 / poked seeding:** `--seed-bank6-auto --seed-poked-auto --bank6-value 0.5 --poked-value 0.5` (130 param cells + 48 poked relocs).
- **Toolchain edits:** none to `roland-plugout-reveng` (clean at `9014243`);
  `mc-1r1/tools/` gains the probe script (oracle untouched).
- **Regression re-check:** `k845_comp` Control A/B on DSP4 at this state →
  **BIT-EXACT MATCH**, 0 mismatches, non-zero outlets (`0x2032/33` 3/3) —
  harness/toolchain exonerated.
- **Commit(s):** (this commit: probes + laws 14–16 + record update).
- **Blockers / next (fix plan, Rung 3/4, tooling-gated; per Hard Rule 9: widen the eDSL to silicon, don't narrow it):**
  1. Model the silicon laws: `ymacd` bridge/interp semantics (acc-discarding +
     Y write-back) and intra-bundle mul-WAR forward edge in the scheduler
     (`sched_export.rs` + CP-SAT); add sim unit tests FIRST (Hard Rule 8: fail pre-fix, pass post-fix);
      promote `lift_only -> both` once modeled (promotion ticket per op); re-run Control A/B (harness gate) after.
  2. Rewrite the port output stage in `k1458_fx.rs` (both copies): replace the
     dead `bic #imm` wet-selects (law 16 — vendor select pattern is not bic;
     re-derive from `mac_p1wc3` + `0060`/`0040` slot-op bundles in the stock
     disasm) and the ymacd pair (use `mac`/`ymacd` per the true law, mirroring
     the stock tail `C2CD 1503 0401 4501 3D06 00F8 8FE0 CFE2 200A 200B`).
  3. Re-cert with the verbatim command above (≥64 samples), then k845 Control
     A/B, then flip to CERTIFIED. **No new segments** (queued: stock:1 DSP0,
     stock:2 DSP2, stock:42 orchestration).


---

## seg 845 — `k845_comp`  (native DSP 4)
- **Status:** CERTIFIED — bit-exact on live DSP4 **and** DSP6 silicon. This is
  the standing **control kernel** for regression re-checks.
- **Port:** `mc-1r1/dsp/k845_comp.rs`   **fixture:** `.../examples/k845_comp.rs`
- **Port fidelity (Rung 0):** faithful stereo compressor (gain + sidechain +
  `ph_clamp`), exact stock state addresses.
- **Compile (Rung 1):** halfwords=209 / cycles=31 (stock 288 / —); raw lines=0;
  peak live ≤ 8; poked relocs=18; cargo test: green.
- **Artifact digest (pinned):** `sha256(words)`=`4aa62ad6bd2f07b8…` (this run;
  nondeterministic — re-pin on each cert).
- **Certifying command (verbatim):**
  `python3 mc-1r1/tools/dsp_silicon_harness.py compare --dsp 4 --prog-a stock:845 --prog-b roland-plugout-reveng/sdk/bmc_edsl/target/e2e/k845_comp.asm.json --in-cells 2030,2031 --out-cells 2032,2033 --samples 16 --seed-bank6-auto`
- **Silicon result (Rung 2):** 0 mismatches, non-zero outlets `2032/2033` (with
  `--seed-bank6-auto`). **Do not run this control without `--seed-bank6-auto`**
  — k845's compute is products off Bank-6 ENV cells `c1f4..c1fa`; unseeded they
  read 0 → outlets 0 → `VACUOUS` (a mis-run, not a regression).
- **Observables:** audio out_cells `2032,2033`.
- **Bank-6 / poked seeding:** `--seed-bank6-auto` (ENV cells `c1f4..c1fa`);
  poked relocs seeded by harness.
- **Micro-probes (Rung 3):** N/A (certified; no toolchain edit required).
- **Toolchain edits:** N/A.
- **Regression re-check:** **PASS** (`d5ed5b6` control A/B, 2026-12-16). Replayed
  the recorded certifying command through the current harness (`22fdcc2` changes
  active) on DSP4: **0 mismatches over 16 samples × 2 cells**, non-zero outlets
  via `--show-trace` (`0x2032`: `81040000,0126BC0D,8146FB8A`; `0x2033`:
  `01040000,8126BC0D,0146FB8A`, non-zero 3/3 frames A==B). Artifact regenerated
  at 209 words, `sha256(words)`=`70033a9db33ef3e5…` (digest moved from
  `4aa62ad6…` = CP-SAT nondeterminism, not a regression; silicon reproduces).
  Harness + `--seed-bank6-auto` seeding (7 ENV cells `c1f4..c1fa`) exonerated.
- **Commit(s):** certified examples present; `roland-plugout-reveng@9014243`.
- **Blockers / next:** none.

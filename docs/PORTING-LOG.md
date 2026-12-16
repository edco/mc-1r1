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
- **Status:** OPEN — Rung 0/1 pass; **Rung 2 observability RESOLVED** (outlet now
  observable after `cond`-gate neutralization) and the run is a genuine
  **MISMATCH** in the **output-gain stage** (`0x03B8..0x03BE` → `0x200A/0x200B`),
  i.e. a Rung 3 **port**-fidelity item, not a tooling/observability one.
- **Port:** `mc-1r1/dsp/k1458_fx.rs`   **fixture:** `.../examples/k1458_fx.rs`
- **Port fidelity (Rung 0):** 123 exact + 25 measured, 0 inferred, 0 raw (quarantine off).
- **Compile (Rung 1):** halfwords=1235 / cycles=146 (stock 1316 / 148); IR ops=581;
  raw lines=0; poked relocs=48; cargo test: green.
- **Artifact digest (pinned):** `sha256(words)`=`2f3525a9…` (1225 hw, Rung 2 run);
  earlier pins `b1a07a6c…` (1235) / 1231 on other runs — CP-SAT nondeterminism,
  expected. Silicon is the certifying evidence, not the digest.
- **Certifying command (verbatim):**
  `python3 mc-1r1/tools/dsp_silicon_harness.py compare --dsp 5 --prog-a stock:1458 --prog-b mc-1r1/target/e2e/k1458_fx.asm.json --in-cells 2008,2009 --out-cells 2008,0352,0360,036e,0370,0373,0375,0379,03ac,03ad,03b0,03b4,03bc,03be,200a,200b --samples 64 --stimulus dc --seed-bank6-auto --seed-poked-auto --bank6-value 0.5 --poked-value 0.5`
  *(Cert window must be ≥ 64 samples: the outlets stay below their floor-crossing
  for the first ~32 frames, so `--samples 32` reads all-zero on both sides →
  `VACUOUS`. `--bank6-value/--poked-value 0.5` required; unity 1.0 seeds silence
  the whole FX. Outlet content is the seeded-ENV DC state, stimulus-independent.)*
- **Silicon result (Rung 2):** outlets **observable** after `cond 0,15,8` neutralization
  (stock `0x200A` −0.042→−0.098, `0x200B` +1.03→+1.38 over 63/64 frames,
  bit-reproducible). **MISMATCH:** divergence starts at **frame 0** in output-stage
  state `0x03BC` (A −0.081 vs B 4e-8) and `0x03BE` (A −0.179..+3.68 vs B +5.4e-8..+40.5,
  11.03× hot at frame 1); outlet `0x200B` B is an exact 2:1 limit cycle (11.40/22.80).
  Seeding symmetric (117 Bank-6 cells incl. `c2cd`, 48↔48 poked pairs) → not a
  seeding artifact. Verdict: **MISMATCH** (Rung 3 port item).
- **Observables:** audio out_cells `200a,200b` — **observable** with neutralization
  on (`--no-neutralize-cond-gates` → A all-zero law-8 wedge, B live: neutralization
  necessary + sufficient, the sole `00f8` bundle neutralizes 1:1, 1316→1316 hw).
- **Bank-6 / poked seeding:** `--seed-bank6-auto --seed-poked-auto --bank6-value 0.5 --poked-value 0.5` (130 param cells + 48 poked relocs).
- **Micro-probes (Rung 3):** laws 8–13 in `AUDIO_AND_DSP.md` (cond-op wedge,
  Bank-1 determinism, shifting-cell reads, poked coefficients, non-vacuity,
  Bank-2 exoneration). No toolchain edit made.
- **Toolchain edits:** N/A (harness changes are in the mc-1r1 capture tool,
  gated behind micro-probes; `roland-plugout-reveng` clean at `9014243`).
- **Regression re-check:** `k845_comp` on DSP4 via its recorded command
  **reproduces its cert** (confirmed PASS at `d5ed5b6`, and again in the Rung 2
  batch) → the harness and toolchain are exonerated. The 1458 outlet is a real
  port divergence, not a harness regression.
- **Commit(s):** `mc-1r1@22fdcc2` (harness determinism + docs +
  `tools/e2e_artifact_check.py`).
- **Blockers / next:** Observability is **closed** (see Observables). Rung 3 port
  diagnosis of the **output-gain stage** divergence (`0x03B8..0x03BE`): the port's
  tail uses poked literals `1584/0444` where stock has `0401/4501`, and produces
  an exact 2:1 limit cycle at `0x200B`. **Approved next step:** a 1–5-instruction
  DSP5 micro-probe pinning the vendor output-gain formula
  (`ld [c2cd]; ld [03be]; mul; st [200a]` with ARM-seeded dyadic inputs, hex +
  expected-vs-observed RAW), compare against the emitted tail; fix is expected in
  the **port** (`mc-1r1/dsp/k1458_fx.rs`) + fixture, not tooling — any ISA/bridge
  claim requires the probe. Cert window is `--samples 64`.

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

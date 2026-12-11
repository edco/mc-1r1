# Probes v5 — design and pre-registered expectations (2026-12-11, pre-bench, device in storage)

Design-session inputs: the probe4 corpus + FIT session 4 verdicts
(`probe4_shadow_verdicts.json`, `probe4_family_verdicts.json`,
`probe4_campaign_report.json`, `probe4_cure_windows.json`), the probes-v4
named gap list and the named probes-v5 list (BENCH "FIT session 4 results",
6 items), the E-cell census summary (`e_cell_census.json` section
`d_probe_v5_candidates`, 44 named candidates) + the mechanism hypotheses and
discriminators (`e_cell_census_notes.md`, 2026-12-11), all BENCH rig-law
sections (poison classes, the `ff70` CURE law, decay = HYPOTHESIS, fresh-poke
control, stage law, E0E0 quarantine, cold-boot/stale-sha, cure-window
sidecars, trip-4, the lens law), `probes_v4_design.md` (format + rig
discipline), `tools/probe_campaign.py` `agenda4()` (the row shape this design
must be expressible in), Vol II (`memory_banks_dma.md` §2.2/§7),
`dspcore.h` ([code] claims only — the community RE'd reference model, never
vendor truth), and the in-tree DSP-control evidence (`audio_router.rs`,
`audio_poc.rs`, `dsp_runtime.rs`, `core1/src/main.rs` probe handler).

**Expectation law (inherited, binding):** every expectation is written HERE,
pre-bench. Verdicts are comparisons (match / mismatch-signature /
inconclusive), never discoveries. Probes certify at most `measured`;
S1/S8 baseline divergences are `S1-RE-DIVERGENCE`.

**Lens law (BENCH 2026-12-11, binding on every v5 row and on the fit):** a rig
readback is a 32-bit PATTERN; numeric reading is a hypothesis with evidence
obligations — grid fingerprint, stability, bitfield shape, numeric laws
earned by grid match. Every v5 readback row journals RAW hex (the journal's
raw lane — keep it, per the law); expectation metadata carries the bitfield
hypothesis where the lens tests point (grid fingerprint / stability /
bitfield shape); register-lane observations score as WORDS with stability
stats, not as numbers, until write observability is established. The lane-5
constant `0xc02cc000` (FIT-4 record: "−Q16(2.7)") is the anchor: the float
reading is NOT adopted; its decode is battery v5-3.

## 0. Charter — what makes v5 different (recorded, binding)

1. **Certification hunting is CLOSED as a strategy** (KERNELS.md "FIT
   session 4"; `probe4_family_verdicts.json` certification: 0/305 forms
   (battery #6), 0/117 (0x3b0 len5/len7), thin-27 control stratum diverges
   27/27). v5 batteries are designed for **law material and word decodes**,
   not for promotions. If a battery happens to yield a 12/12 certifiable
   law, the FIT session handles it via the standard protocol (full gates,
   per-length grammar) — that is an outcome, never a design goal. No
   battery below is arranged around "certify class X".
2. **The lens law is binding** (BENCH 2026-12-11): per-row raw-hex journal,
   bitfield hypothesis in expectation metadata, register-lane words +
   stability stats (no numbers until write observability exists).
3. **The mechanism layer is on the table** (census notes 2026-12-11): the
   E-band "absent features" are phenomenon-level ("writes DROP IN THE BUS
   VIEW OF THE PROBED DSP UNIT UNDER VENDOR CONFIG"); the three mechanism
   hypotheses (per-DSP-unit wiring / partner-less interconnect / ARM config
   gating) and their discriminators (a: offline config-vs-drop correlation,
   b: post-latch/pre-cure interconnect-state reads, c: second-DSP-unit slot
   probe) are turned into rows below: (b) = battery v5-7, (c) = v5-8
   (parked, §2), (a) rides v5-3's config-state axis (offline correlation
   runs on its journal).

Bench-trip scope: trip #5 = probes-only (v4 §0 precedent). Panel P1–P5
stays GATED behind 100% ISA coverage (user directive 2026-12-10); v5's
success criteria (§4) are law-material criteria, not coverage criteria.

## 1. Rig discipline (VERIFIED laws, binding on every agenda row)

1. **Poison classes (VERIFIED), GROUPED AT THE TAIL / cure-window group:**
   `0a02 ff71` (system-start shape; agenda-LAST terminus,
   campaign-terminating); the unitB in-slot executor form `0a02 8f60` (the
   "safe control" reading REFUTED — scheduled program-slot executor, VERIFIED
   ×3 deaths, probe2/probe2b/probe3@5086); the `0x8EE0` band store forms and
   the `0xEE00` bank-7 read band (shallow preload latch, serial reopen
   recovers); **the WIDER latch band (trip 4): the `0x8Exx` E-band store
   forms latch at bench beyond the recorded 0x8EE0 band** (cure cycles
   `cure@v4/2/sweep_8e20/bank/s2` and `cure@v4/2/cat0/bank/s6` — v4 design
   §2#2 treated those forms as agenda-safe; that treatment is REFUTED).
   Consequence for v5: every row executing a latch-class form lives in a
   cure-window battery (v5-3, v5-7) or the poison TAIL; the agenda BUILD
   refuses them elsewhere (the `poison_form()` law, widened from the
   0x8EE0 cell to the 0x8E00-bank-4 store forms — §3).
2. **Cure law (VERIFIED ×3 poison classes + 3 supervisor cures trip 3, 3/3
   gates trip 4):** `0a02 ff70` is the full remote cure for the unitB
   in-slot poison class (`tools/bench3_cure.py`); the runner auto-cures at
   every decay-STOP and gates resume on the 12/12 seed control (run4
   integration — no external supervisor). Console `reboot` never restores
   (trip-3 register-granularity confirmation).
3. **Decay = HYPOTHESIS, arm cause-agnostic:** all-zero read + FAILED
   fresh-poke control = STOP, human power-cycle (poison and decay share the
   recovery). Trip-4 datum: 94 all-zero reads armed the control, ALL 94
   read live (benign bank-window zeros — keep as-is, not poison).
4. **Fresh-poke control law (trip-3 amendment):** controls run on a FRESH
   seed poke (register-writing batteries legally clobber mid-seed); control
   = the v1 sanity vector `0902 3c01`, r3 = r0 + r1, 12/12 bit-exact
   (12-seed set: v1 VALUES, RNG 20261208 — unchanged for v5).
5. **Stage law (enforced at build):** ≤ 32 probe words, preamble + probe +
   postamble ≤ 128 halfwords (rig-law postamble mirror `post_len4`; v4
   achieved 0 violations, max 29 words).
6. **Quarantines:** the `E0E0..E0E7` bank-7 counter read stays QUARANTINED
   (never generated; `read_off_clean` asserts every row). Probe stores into
   hardware banks 3/6/7 = `BLOCKED:hw-store-target` law (journalized loud,
   never silent). Bank-read safety ledger: 0xE930 SAFE (VERIFIED), 0xEE00
   band poison, 0xE0E0 poison; bank 3 (IOMD) and bank-7 `E000–E007` reads
   are UNRECORDED-risk — v5 rows that read them are cure-windowed (§2 v5-7).
7. **Cold-boot law:** the first probe after a cold boot absorbs the one-shot
   `cold_boot_init` (runner throwaway probe; re-poke after).
8. **Stale-sha preflight law (BENCH 2026-12-09, trip-4 exercised):**
   `touch .git/HEAD` (warm-cache build.rs trap) → `make package` →
   `make validate-dist` green → dist sha256 recorded → serial `send`
   (frame law `shared/src/console.rs`) → console `ver` sha-field check
   against the certified tree HEAD, VERBATIM at preflight.
9. **Cure-window sidecar law (trips 3–4 derivation law, extended for v5):**
   cure windows derive mechanically from `cure@<id>` (cure-attempt) +
   `cure-gate` (n, gate12) + `ctl/decay@<id>` (cured/checked) rows with
   monotonic `ts`; VOID = the zero-read trigger rows; the [trigger→gate]
   seed-integrity caveat NARROWS to that interval (run4 law: seed pokes
   re-issued after the readback-verified gate); rows within ~5 s after a
   gate carry the rule-(a) crosscheck flag; raw zeros on cured-window rows
   = write window, not register bits (rule (b)). Trip-4's windows contained
   ONLY the trigger rows (asserted); **v5 deliberately places declared read
   rows and peek sidecars INSIDE the [trigger→gate] window** (v5-7) — the
   sidecar derivation for v5 (`tools/probe5_cure_windows.py`, harness
   session) must: tag in-window agenda rows `cure-window-read` (words +
   stability, seed-independent reads by design, §2), tag `peek@<id>`
   sidecars `armed-state-evidence`, keep VOID/gate/crosscheck rules
   verbatim. Cure-window rows (all flavors) are excluded from every future
   fit. Journal shape stays `{"id", "status", "seed", "out": [[ieee, raw]],
   "ts"}` per row so the derivation is mechanical.
10. **Design-amendment law:** pre-bench amendments to this document are
    dated blocks appended here; post-bench the document is FROZEN.

## 2. Batteries (question — design — PRE-REGISTERED expectation)

Ranking rationale: FIT-4 recorded where law material lives — the
writability/observability tool (v5-1), the flagship config-state decode
(v5-3), and the mechanism discriminator (v5-7) carry the program's
open questions; the census d-candidates route to v5-2/v5-6 (word-identity
and readback-view decodes); the small shape probes (v5-4/v5-5) ride
recorded partials; the second-unit discriminator cannot be expressed
offline and is PARKED with the named gap (v5-8, §2/§5).

Row-count budget: **≈ 1,789 rows** (23% of v4's 7,909). Rationale: the
v4 certification block (#3 2,760 + #6 3,660 = 6,420 rows, 0/117 + 0/305
certified, 27/27 thin divergent) is retired by charter item 1; v5 runs
7 law-material batteries + controls + the poison tail. The trip must
survive ONE attended day with the cure tail at the end: v4's 7,909-row
single pass fit one day, and v5's shorter agenda leaves wall-clock room
for the cure cycles (each = 12 fresh-poke control probes + gate; budget
6–10 cures ≈ 15–20 min) plus the phase/peek interventions of v5-3/v5-7.
selftest5 certifies the exact counts; per-battery budgets:

| battery | rows |
| :-- | --: |
| ctl (start 12 + end 12) | 24 |
| v5-1 letter-granular write observability | ≤ 420 |
| v5-2 0x1f-slot live-content identity | 192 |
| v5-3 E-bank write journal × config states (flagship) | 504 |
| v5-4 seed-including-0.0 xfer | 144 |
| v5-5 newton d0..d5 pair-shape | 144 |
| v5-6 st-win multi-store tail vs LAW-S | 132 |
| v5-7 post-latch/pre-cure interconnect state | 156 |
| poison TAIL (6 groups × 12 + ff71 terminus) | 73 |
| v5-8 second-DSP-unit probe | 0 — BLOCKED, parked |

### v5-1 Letter-granular write observability (named item 1 — the tool the writability law needs)
Q: WHICH A-letter positions land device-visible writes, per lane and form?
The record (`probe4_family_verdicts.json` #3-reg-pos1): the layout-DB
A-letter write predictions at register 1 are REFUTED — 1,058 of 1,173 pos-1
diff rows show device 0.0 (the v2 B1 zero-write lesson generalized); #6
0/305. The cert path is closed; the probe path is open. This battery builds
the observability instrument v5-3 and every later writability law needs.
D: sentinel-driven letter-position sweep on the fitted-layout canonical
forms: 0x3b0 len5 (catalog forms 000/049 + fitted-min; 5 body letter slots)
and len7 (catalog 000 + fitted-min; 7 body slots) — in each row exactly ONE
letter slot carries a distinct non-grid raw16 sentinel (`sentinel_load`
law), the remaining slots ride the seed grid; transfers pinned
(`pin_transfers`); register lane (0x10) readback per row + window-lane
(CELL_WINDOW) rows where the form pins transfers; 12 seeds; controls =
all-sentinel and all-seed forms per length.
E: the layout-DB letter-write claim is the RECORDED falsifiable baseline
(REFUTED battery-wide, cited above — expect mostly non-landing).
PRE-REGISTERED success = separability, not a value: for each
(form, letter-slot, lane) the 12-seed words classify into
(a) seed echo (no write), (b) sentinel-tracking (write landed, value law
fittable later), (c) constant word (machine word — report word + stability
stat, lens law, no numeric reading). Success = the classification map is
12-seed separable and NOT all-(a). Falsifier (a real answer, recorded):
every letter reads (a) under sentinel drive — write-landing is NOT
observable via the register lane, the writability law stays ungateable on
this transport, named as such.

### v5-2 0x1f-slot live-content identity (named item 2)
Q: identity of the live words the 0x1f-slot readbacks return: the record
(`probe4_family_verdicts.json` #4-0x1f-dump): 119/120 model-refused rows
read LIVE; zlen readbacks all-live ("device RAM, not zeros") — the model
predicts nothing; the lens law names the classes to test.
D: the v4 #4 stream family (AB-pattern `0A02 3CC1` with `0x001F` inserted
at positions 0..3 + `mid_dump(3)`) re-run with DUMP_WINDOW (0x0780) +
register-lane readbacks, 12 seeds (96 rows); a SECOND consecutive pass of
the same streams without any register re-poke between rows (the
prior-seed-echo test: RAM echo predicts the dump words equal the PREVIOUS
row's seed-derived values, 48 rows); zlen controls (48 rows).
E: PRE-REGISTERED (lens-law classes, per word position): each live dump
word classifies into (a) seed-tracking (program data: equals the current
seed's grid-decoded value — the consumer executed), (b) prior-seed echo
(stale RAM: equals the prior pass's value — the slot reads campaign
history, not the program), (c) constant-across-seeds word (machine/config
word — report word + stability). Success = a complete per-word class map
(each word position labeled a/b/c per form, no unclassifiable residue);
falsifier = residue in ≥ 1 word position across all forms (content depends
on campaign order beyond the immediate prior row) — recorded, v6 scope.
No numeric law claimed for any word; the RAW lane + fingerprint ride the
journal.

### v5-3 E-bank write journal across audio-router config states (named item 3 — FLAGSHIP)
Q: the E-bank WRITABILITY law as a bus-view + config-state law of the
probed DSP unit (census notes, FIT-4 step-3 binding), the config-vs-drop
correlation (census discriminator (a) axis), and the lane-5 word decode
(BENCH lens law: "Its decode … is probes-v5 item 3"; record:
`probe4_family_verdicts.json` #5-unitb-ebank — register lane 5 = the
E-bank RAM view; word `0xc02cc000` constant 84×, seed-independent; v4 #2:
bank lane 91/96 zero (unwritten-cell law) + 5 bank-visible live reads).

**Config states, defined by rig affordances:**
- **S0 COLD/INIT** — the campaign phase right after the cold-boot absorb:
  the one-shot `cold_boot_init` audio bring-up has run (router waves +
  `BMC_SETUP_WRITES`/`BMC_INIT_WRITES` + the `DSP_SYS` sequence,
  `audio_poc.rs`); engine resident in PRG4, idle (tone off).
- **S1 ENGINE-PLAYING** — the resident DSP4 program (poly4-saw engine)
  executes between probes (the probe-context law: stop → save PRG4 → run
  probe → restore PRG4 → run, `core1/src/main.rs`), and console `tone on`
  drives it: engine traffic flows on IOMD0 (DAC words `6020/6021` →
  `0x4113_C080/84`, `audio_poc.rs`) and bank 0 between probe windows.
- **S2 POST-CURE** — rows after an `ff70` cure cycle within the campaign
  (runner automation; run4 law: seed pokes re-issued after the
  readback-verified 12/12 gate; rig caveat VERIFIED: post-cure ctl/no-store
  rows read raw-channel = 0 = write window, not register bits).
**How a row observes the transitions:** each row carries
`meta.pins.config_state ∈ {S0,S1,S2}` + phase-tagged id; the runner
journalizes the transitions as sidecar rows — `state@<phase>` (console
`tone on/off` between phase blocks) and the cure cycles (`cure@`/
`cure-gate`/`ctl/decay@`, §1.9); the decode statistic is the
(form, seed, lane) triple ACROSS phase blocks.

D: E-band write forms — ALL latch-class (§1.1 wider band) → the battery
lives in the cure-window group: catalog class-0x050 E-forms `cat0`/`cat1`
(len 3), `thru` `[0A02 8E93]`, store sweeps `[0A03 9FE0 8E20]` /
`[0A03 9FE0 8E40]` (seed-source forms), plus the census register-source
discriminators: `[0A03 AFE0 8E93]` with `mov r2 #sentinel` (1.3) and
`[0A03 CFE0 8E93]` with `mov r4 #sentinel` (−2.7) — "sentinel V from r2
(not r4)" verbatim from `e_cell_census.json` d (0xE930-37 mirror).
Readback lanes per row: register lane (0x10 — the lane-5 named target
`0xc02cc000`) and SAFE bank window 0xE930 (8 cells, §1.6 VERIFIED-safe);
RAW-hex journal per position (lens law); 12 seeds × 3 states: 5 seed-forms
× 3 × 2 × 12 = 360 + 2 sentinel-source forms × 3 × 2 × 12 = 144 = 504.
E: PRE-REGISTERED from the records: (i) the unwritten-cell zero law
reproduces (91/96 baseline, v4 #2) on non-write lanes; (ii) bank-visible
write events EXIST (5 live reads, v4 #2 — the separability material);
(iii) the E930-37 mirror discriminator (census d, verbatim): if 0xE934..37
mirror the LAST E-band store's DATA register, the sentinel-from-r2 rows
return the sentinel at those cells (window-lane readback) on a
NON-LATCHING boot (and the sentinel-from-r4 rows return the r4 sentinel),
NOT the seed-r4 grid value (the v4 observed pattern with seed sources).
**The lane-5 decode discriminator matrix** (pre-registered for word
`0xc02cc000` across S0/S1/S2): (1) BMC_INIT_WRITES match — the record says
NO direct IEEE-word correlation offline (family verdicts #5: router values
are u32 0x801/0xC01) → pre-registered NOT to match; (2) grid fingerprint —
pre-registered PRESENT (lens law: low bits exactly zero → RAW-grid
quantized live state); (3) stability across config states — PRE-REGISTERED
CONSTANT across S0/S1/S2 (machine state of the probed unit; the census
binding is the seed-invariance 84×, and cold_boot_init/BMC init is
one-shot-per-boot so the BMC-write axis is cold, not mid-campaign);
FALSIFIER = the word changes between phases (then it is config-linked
state, and the change pattern vs the `state@`/cure@ timeline is the
hypothesis-3 datum). Success = the WRITABILITY law is SEPARABLE from the
12-seed × 3-state × 2-lane data: every (form, source, state) cell
classifies bank-visible-write / drop / latch (cure-window row), and the
lane-5 word classifies per the matrix — separability, not a value (the v4
shadow-tail precedent). If all forms drop identically in all states,
config gating shows nothing in the unit view: recorded (hypothesis 3
narrowed), the 3c gate stays closed.

### v5-4 Seed-including-0.0 xfer probe (named item 4)
Q: the xfer mode-3 `r0 = 0.0` shape law: the record (family verdicts
#2-xfer-r0): observed on 12/48 rows — "the seed grid never pins r0 = 0.0
exactly, so the 0.0-xfer case is seed-dependent" (the v1 VALUES set has no
0.0, §1.4); probe3 B3 `xfer_0ff0`: device writes r0 = 0.0 12/12, model
inert (REFUTED, fit session 2026-12-10).
D: reps `XFER_MODE3_REP` (0ff0) + `XFER_MODE1_REP` (0a80, control) ×
r0-source {seed grid, `mov r0 #0` (the missing sentinel — raw16 immediate
0, assert encodable at build), `mov r0 #1.3`} × address carrier
{fitted, sentinel cell 0x0790} (v4 #5 carrier law, trimmed), register lane,
12 seeds (2 × 3 × 2 × 12 = 144).
E: PRE-REGISTERED from the records: with r0 = 0.0 (sentinel), the mode-3
form leaves r0 = 0.0 (the probe3 12/12 observation + the v4 12/48
seed-conditioned shape — the shape-domain reading: 0.0-in ⇒ 0.0-out, per
carrier); the 1.3-source and seed-source rows are the controls that show
what the form writes when the condition is absent. Falsifier: r0 leaves
0.0 (non-zero word lands) on the 0.0-source rows — the shape record is
REFUTED and the mode-3 address law re-opens as the open measurement
(signatures recorded raw). No number claims: r0 rows scored as words +
stability (lens law); a grid-fingerprint word (low bits zero) is a live
quantized state, not a float.

### v5-5 Newton d0..d5 pair-shape probe (named item 5)
Q: the newton write shape on MC-101. The record (family verdicts
#7-newton): the v4 expectation FLIP (S1-style pair writes) is REFUTED —
pair-shaped rows 1/~144, signatures dominated by `(5,7)` shadow +
`(0,4,5,7)`; 72/216 rows model-refused = newton-with-r7 exactly where the
device diverges; S1-RE-DIVERGENCE scorecard row.
D: fixed d = 0..5, operand sweep: the enc class-0x048 form (asm
`newton r{d}, r0`, `mov r0 #1.3` sentinel prefix — 1.3 is not a newton
fixed point) and the v1 rig form `[0002 (d<<12)|0080]` (model: no class-0
template, refuses — rides refused-baseline scoring), seed grid, register
lane, 12 seeds (6 × 2 × 12 = 144).
E: PRE-REGISTERED from the record: pair-shape (d, d+1 mod 8) writes stay
RARE (≈ 1/144 recorded) — the pair law does NOT generalize on this bench
(the recorded baseline, not the model); lanes 4..7 of register readbacks
carry device-internal state (LAW-S record: lane 4 = model raw-cell echo
word, lane 5 = E-bank RAM view, 6/7 = seed-preserved layout) — pair-shape
is scored on lanes 0..3 as WORDS + stability (lens law). Success =
separable per-(d, form) write map on the clean lanes (write-set per row vs
the seed echo); falsifier of the recorded reading = pair shape DOMINATES
the clean lanes on 12 seeds for some d — the 1/144 record re-scopes to a
form class (recorded; the model's d0..d6 pair law, [code] dspcore.h, rides
as claim).

### v5-6 st-win multi-store tail confirmation vs LAW-S (named item 6)
Q: the LAW-S window-store broadcast law (FIT 4 record,
`probe4_shadow_verdicts.json`: on a WINDOW-region readback with window
WRITE stream E non-empty, window words 4..7 = `quantize(E[-2])` (RAW
mirror = raw_encode); 150 rows fixed, 0 broken; per-form offsets recorded:
bic (1,3), L6 (2,2), probe4 shadow (2,2,2)) — on the v4 `st/win` rows the
law scores 54/96 (`1/st{0..7}/win` verdicts) — "the tail there is mixed
store-target/broadcast": when is the tail the E[-2] broadcast, when the
store-target cell?
D: multi-store programs: N = 1..5 window stores, distinct non-grid
sentinel sources per store (`mov rK #v` + `st rK → cell`), two target
patterns {single cell 0x0790 (all stores), cycling 0x0790..0x0794}, window
-lane readback (CELL_WINDOW), 12 seeds; fresh-poke controls bracket the
sequence (5 × 2 × 12 + 12 = 132). The sentinel sources make the E-stream
values pairwise distinct — the offset law (E[-1] vs E[-2]) becomes
readable per row.
E: PRE-REGISTERED (falsifiable): LAW-S reproduces — tail =
`quantize(E[-2])` with E = the window-region WRITE event stream (seed
preamble fills + stores, one per instruction group; grid LOAD groups read
cells and do NOT count) — for every N, both target patterns (the v4
single-store st rows 12/12 and 11/12 on several forms). Falsifiers
recorded per row: tail = `quantize(E[-1])` (the bic (1,3) offset family)
or store-target-cell echo (the STORE-RESULT law at the window lane,
1,332/1,356, family verdicts #3-win-store-targets). Success = the tail
offset law is resolved per store-count (the 54/96 mix decomposed into a
stated per-form rule), i.e. the window readback VIEW law is complete.

### v5-7 Post-latch/pre-cure interconnect state (census discriminator (b))
Q: is there READABLE armed/handshake state between a latch-class write and
the `ff70` cure? Mechanism hypothesis 2 (`e_cell_census_notes.md`):
single-BMC interconnect with no partner — "an armed handshake awaiting a
partner that never answers STALLS the slot scheduler — a functional
mechanization of the poison class (latching writes = handshake-arming
forms; `ff70`, the SYSTEM-8 start/end marker, clears it)" — prediction:
readable armed state EXISTS, and the latch set is FORMS (handshake-arming
shapes), not magic values.
D: three latch-class triggers × 2 seeds (armed state is expected
seed-independent): triggers = E-band store sweep `0x8E20`, store sweep
`0x8E40`, in-slot executor `0a02 8f60` (trip-4/3 poison classes — whole
battery in the cure-window/tail group, §1.1). Per window (24 rows):
fresh-poke ctl bracket → BASELINE read-set (11 rows, all seed-independent
state reads): IOMD words `6000–6027` (bank-3 read_off 0x6000/6008/6010/
6018/0x6020 — Vol II §7.1: 6000/6001 output, 600E–6021 master→slave, DAC
6020/6021), bank-2 tap/EDM anchors `0x4000–0x4007` + `0x4300–0x4307`
(the h4/h5 proxy: tap-dest region, dspcore.h [code] `tap()` hidden[5]
law; the model's `iomd[0x2000]`/`hidden[8]` fields), bank-7 `E000–E007`
(Vol II §7.1 hardware counters; NOT the quarantined E0E0) + two NOP-pair
double-read rows (one ld, 6 × NOP pad, second ld, both stored to the
window: the census counter discriminator "reading it mid-program N
samples apart must return values that increase by N mod 512" — Vol II
names `E000` the frame counter; the recorded E0E0 datum is 511.875 in a
mod-511 ring) + SAFE `E930–E937`; → TRIGGER row (the latch form); → POST
read-set (same 11 rows, immediately after, BEFORE any cure). On a LATCHING
boot the trigger reads all-zero, the decay arm fires, and the cure is
automated (§1.2): the POST rows then run post-gate and measure the
RESTORED state (cure clears the armed state — the trip-4 post-terminus
datum: "post-terminus control read = live (−1.0) because the cure had
already restored the engine"); the ARMED-state evidence on a latching boot
is the runner's ARM-side PEEK sidecar sequence, journalized `peek@<id>`
BEFORE the cure fires (console `peek`, the trip-3 recovery channel):
DSP4 control block `+0x310`/`+0x318` (run/task words; CAVEAT recorded:
`0x4110_x310` reads `F000_0000` even on a HEALTHY rig — the indicator is
the differential, never the absolute), IOMD0 window `0x4113_C000..`
(the DAC-word law `6020/6021 → 0x4113_C080/84`), `DSP_SYS` `+0x30`
(sample counter), `+0x48`/`+0x58` (EDM/IDM monitors, Vol II debug-page
law). On a NON-LATCHING boot (trip-4 datum: "the 48 non-terminus tail rows
read LIVE and are scored as normal verdicts" — latch state is
boot-dependent) the POST rows run in the live window and ARE the
armed-state reads. 3 × 2 × 24 (1 ctl + 11 baseline + 1 trigger + 11 post)
+ 12 ctl = 156.
E: PRE-REGISTERED (the armed-handshake prediction, hypothesis 2): the
POST/peek state DIFFERS from the BASELINE of the same window (IOMD words
move, counters advance off-baseline, peeked `+0x310`/`+0x318`/IOMD0
differentials non-zero) after ANY of the three latch-class forms — the
latch set is FORMS, not values. FALSIFIER: state reads identical to
baseline on non-latching boots, and peek differentials zero on latching
boots ⇒ the rig is cure-BLIND to reads at this granularity: hypothesis 2
WEAKENED (the poison story stays phenomenon-level; recorded as an answer,
both directions are law material). Scoring = WORDS + stability stats
(lens law; grid fingerprint flagged in metadata where present) — no
numeric reading. Sidecar law: §1.9 (in-window reads tagged
`cure-window-read`, `peek@` rows tagged `armed-state-evidence`, both
excluded from instruction-law fits — they are rig-state evidence).

### v5-8 Second-DSP-unit probe (census discriminator (c)) — PARKED: BLOCKED:probe-transport-single-unit
The slot→DSP-unit mapping question FIRST, from the in-tree record:
`dsp_runtime.rs` — DSP0..5 control blocks `0x4110_4000 + chan*0x1000`
(+0x310 run word), program RAM `0x4180_0000 + chan*0x18000`, DPCn IEEE
`0x4112_0000 + chan*0x1000`; `DSP_SYS_ENABLE 0x2700_7FFF` ("enables
DSP0..5"); Vol II §2.2 [code]: the same per-DSP block layout n = 0..5,
+0x310 run/sync word ("DSP4/5 may not use bank 2"), +0x318 task mask.
The MC-101 audio + probe path is DSP4-only: `audio_poc.rs` (DSP4_CTL
`0x4110_8000` owns IOMD0 `6000..60BF` incl. DAC `6020/6021`; PRG4
`0x4186_0000`; DPC4 `0x4112_4000`), `core1/src/main.rs` probe handler
(ctl_run `0x4110_8310`, PRG4 save/restore, bank-0 mirror reads). So the
plug-out/probe unit is DSP4; the candidate second units are DSP0..3/DSP5
with Vol II routing [code] (DSP4/DSP5 = effect/master roles in SYSTEM-8
routing; on MC-101 the enabled set is a bench fact).
**The rig model CANNOT express the probe offline:** the agenda4 row shape
(`id/battery/seed/words/read_off/read_words/expected/meta`) has no unit
selector; `C0Cmd::DspProbe` has no chan field; the probe handler hardcodes
DSP4. PARKED as `BLOCKED:probe-transport-single-unit` — the valid design
deliverable is the named firmware/protocol gap (§5): (1) protocol:
`DspProbe` + console `dspprobe` gain a `chan` parameter; (2) firmware: the
probe context installs/saves/restores the probe program in the chan's
control block (`0x4110_4000+chan*0x1000` +0x310, program RAM
`0x4180_0000+chan*0x18000`, DPCn mirror readback); (3) agenda row shape:
an `unit` field. The mapping question's bench-lite half (which units are
enabled/armed: peek `+0x310`/`+0x318` per n=0..5, ARM side, no DSP-bus
risk) is a HARNESS side-channel (peek-map phase, §5(b)).
Pre-registered expectation FOR THE UNBLOCKED PROBE (rides v6, recorded
here so it is never discovered later): hypothesis 1 (per-DSP-unit wiring)
predicts the FEATURE SET DIFFERS PER UNIT — a tap request run on the unit
with the EDM wired shows non-zero tap results at `0x4000 + hidden[5]`
(the dspcore.h `tap()` [code] law: three 0.0 writes at the dest with the
EDM null — the rig's recorded flat anchor on DSP4); falsifier: every
probed unit reads tap-zero (the flat anchor is machine-wide, hypothesis 1
weakened).

## 3. Harness + bench plan (agenda5)

- `agenda5()` + `--selftest5` (offline, before ANY bench): every row carries
  the model prediction in both lanes + the §2 expectation (V5_EXPECT per
  battery) + `meta.pins.config_state` / `meta.pins.lens_hypothesis`
  (grid-fingerprint / stability / bitfield flags where the lens tests
  point) + the named-target tags (lane-5 word, E930 mirror, pair shape).
  Build laws (inherited, verified at build): stage law; E0E0 never
  generated; poison-class forms REFUSE any battery outside {3, 7, tail}
  (the WIDER 0x8Exx store band per §1.1 — the trip-4 lesson); hw-store
  (banks 3/6/7) target rows `BLOCKED` journalized loud (0 expected at
  build); **the parked v5-8 emits NO rows — selftest5 asserts the parked
  list by name** (`BLOCKED:probe-transport-single-unit`).
- Agenda order (§3 discipline: controls → safe → cure-window → poison TAIL
  → terminus): **ctl start (12)** → v5-1 → v5-4 → v5-5 → v5-6 → v5-2
  (all agenda-safe) → **v5-3 S0 phase** → `tone on` (state@ row) → **v5-3
  S1 phase** (cure cycles interleave; post-cure phase = S2 rows) → `tone
  off` → **v5-7** (cure-window, tail-adjacent) → **poison TAIL**: in-slot
  `8f60`, store-`8ee0`, sweep-`8ee0`, sweep-`8e20`, sweep-`8e40`,
  read-`ee00` × 12 (wider latch band grouped per §1.1) → **ctl end (12)**
  → `0a02 ff71` terminus, agenda-LAST, campaign-terminating (zeros = the
  row COMPLETED; runner auto-cures ff70 for the post-session rig).
- Supervisor: run4 laws verbatim (auto-`ff70` cure at decay-STOP, 12/12
  fresh-poke resume gate, STOP on gate failure = human power-cycle, journal
  `probe5_journal.jsonl` append-only, resume by row id, crash-pause exit 3,
  `--skip` honored, BLOCKED journalized loud). v5 additions (harness):
  phase hooks (console `tone on/off` between blocks → `state@<phase>`
  sidecar rows), peek hooks (v5-7: on a trigger zero-read, run the
  `peek@<id>` list BEFORE curing → `armed-state-evidence` sidecar rows),
  `tools/probe5_cure_windows.py` derivation per §1.9.
- Preflight (§1.7/§1.8): fresh power-cycle, certified tree, stale-sha law
  end-to-end, `ver` sha-field VERIFIED VERBATIM, span-guard
  (`dspprobe c1f4 9 0001` → `ERR dspprobe span`), `--selftest5` green
  BEFORE the bench, cold-boot absorb, 12/12 fresh-poke start controls;
  expected agenda total recorded at preflight.
- Scoring law (lens law, binding on `--report5`): per-row model
  comparison recorded raw (match / mismatch / model-refused — the v4
  shape, so the sidecar derivation law extends); battery verdicts score as
  WORDS + stability statistics (per-position word frequency across seeds
  and across config states), numeric reading only where the grid/
  observability evidence exists (LAW-S-class match earned on the window
  lane; register lanes carry no earned numeric semantics until v5-1/v5-3
  establish write observability). Cure-window rows (all flavors) excluded
  from every future fit (§1.9).
- Sessions do NOT fit/promote; scoring vs frozen §2 expectations only.

## 4. Success criteria (post-bench fit, for the record)

Stated in LAW-MATERIAL terms (charter item 1): no criterion is a class
promotion.

1. **Writability separable?** v5-1's observability map is non-empty (≥ 1
   letter slot per family tracks a sentinel on a lane) AND v5-3 classifies
   every (form, source, state, lane) cell write/drop/latch with the E930-37
   data-register-mirror discriminator resolved (sentinel-from-r2 lands).
   Both green = the E-bank writability law is fittable offline (FIT owns
   the fit; the 3c canary gate opens). Any falsifier recorded = the gate
   stays closed with the named missing observable.
2. **Lane-5 word decode resolved or narrowed:** word `0xc02cc000`
   classified by the §2 v5-3 matrix (state-constant → machine state of the
   unit; state-varying → config-linked state word, timeline-bound; write-
   tracking → writable view). Words + stability stats; no float adopted
   (lens law).
3. **Armed state observed?** v5-7: baseline-vs-post differential (live
   boots) + peek@ sidecars (latching boots) → hypothesis 2 SUPPORTED
   (latch set = FORMS; the trigger-class membership recorded) or
   WEAKENED (cure-blind at this granularity) — either outcome is law
   material; no third answer (residue ⇒ named v6 gap).
4. **0x1f content identity:** the per-word class map (a/b/c) complete over
   all forms (v5-2), i.e. the live-content identity question answered per
   word position; residue enumerated as v6.
5. **Window-view law complete:** v5-6 resolves the tail offset per store
   count (LAW-S E[-2] confirmed where due, the 54/96 mix decomposed, the
   bic (1,3) family bounded); v5-5/v5-4 word signatures recorded per the
   recorded baselines (S1-RE-DIVERGENCE row stays current if pair shape
   stays rare).
6. **Panel gate, stated honestly:** the coverage ledger is UNCHANGED by the
   v5 design (the v4 §4 framing stands: "the panel gate opens on measured
   facts, never on optimism"; recorded ledger after FIT-4's no-promotion
   close: board 1,560/1,567, 7 deferred 0x001F segments (KERNELS program
   inventory; BENCH #4: the split law NOT certified for those 7); census
   measured 36,047 / inferred 15,482 — the 0x3b0/len6 per-length
   re-promotion moved it "36,016 → 36,047" (FIT-3 audit record) and
   FIT-4 moved nothing ("no core change, no golden moves"). Trip #5's law
   material feeds the fit session that moves the ledger — via the standard
   protocol, on emergent 12/12 laws only (charter item 1).

## 5. Feasibility (not expressible in the agenda4 row shape — marked for the harness session)

The agenda4 row shape is `{id, battery, seed, words, read_off, read_words,
expected, meta{expectation, battery_expect_q, model_role, model_expect,
pins}}` and the transport is one `dspprobe` frame (prog words + read spec,
DSP4-only, `core1/src/main.rs`). Every v5 battery above is expressible in
it; these gaps are NOT, and are named for the harness session:

- **(a) ARM-side peek sidecars (v5-7):** `peek@<id>` console-peek rows are
  not dspprobe frames. Gap: runner hook + journalization (row ids
  `peek@<trigger>`, `addr`, RAW-hex value). The armed-state evidence on a
  latching boot rides this channel (the DSP-side read path is muted while
  latched — trip-3 recovery evidence).
- **(b) Config-state phases:** the row shape has no state field. Gap:
  `meta.pins.config_state` (pins carry it) + runner PHASE table
  (console `tone on/off` between blocks, journalized `state@<phase>` sidecar
  rows) — a harness-side phase scheduler, not a row field. The v5-7
  peek-map phase (control-block +0x310/+0x318 per n=0..5) rides the same
  hook and answers the mapping question's bench-lite half (§2 v5-8).
- **(c) Second DSP unit:** `BLOCKED:probe-transport-single-unit` (§2 v5-8:
  DspProbe `chan` field; probe-handler chan support; row `unit` field).
  Parked; NO agenda5 rows.
- **(d) Census IOMD-store discriminators** (`st r_k,[0x623c]` /
  `[0x66bf]`, `e_cell_census.json` d): probe stores into bank 3 are the
  `BLOCKED:hw-store-target` law (banks 3/6/7 store ban, VERIFIED rig
  safety) — NOT generatable; the IOMD presence question routes through
  v5-7 READS + peek instead. Recorded here so the census row is not
  silently dropped.
- **(e) Scheduler-zone (F-band) write probes** (census d: 0xEE9C, 0xEEDE,
  0xEEE6, 0xF000, 0xFE81, 0xFEDF, 0xFEE7, 0xFF6C, 0xFF75 "scheduler-zone
  state, writing a sentinel V mid-program…"): parked out of v5 — the
  scheduler-domain WRITE is poison-adjacent by construction (0xFF71/0xFF70
  ARE scheduler-domain references: poison/cure), and F-band READS are an
  unrecorded risk band. The scheduler-state question rides v5-7's peek
  channel (+0x310/+0x318). Named gap for v6 with the reason.
- **(f) Counter "N samples apart" identity on the E0E0 family:** the E0E0
  counter read is QUARANTINED (never generated); the census mod-512
  discriminator is answered for the `E000–E007` family by v5-7's NOP-pair
  rows; the E0E0 family stays open (E0E0 mod-511 datum on record).
- **(g) Sentinel `mov rN #0` (v5-4):** raw16 immediate 0 — build asserts
  `sentinel_load(reg, 0.0) is not None`; the asm path encodes it (the
  v1-era grid includes 0.0 words); if the assembler refuses, the harness
  records the row `BLOCKED:sentinel-not-encodable`, fail loud (never
  silent).

## 6. Design-amendment law

Pre-bench amendments to this design are appended HERE as dated blocks
(the v3 §1.1 precedent). Post-bench this document is frozen; verdicts
compare against it, never edit it.

### Amendment 2026-12-11 (harness session, pre-bench) — v5-3 `cat0`/`cat1`
are hw-store targets: 144 rows parked `BLOCKED:hw-store-target`

§2 v5-3 names the catalog class-0x050 E-forms `cat0` `[0A03 9050 623C]`
and `cat1` `[0A03 8010 66BF]` as agenda forms. Mechanically the forms'
cell-reference words store to BANK 3 cells (0x050/0x23C/0x010 with the
mode-9/8 store words) — §1.6 VERIFIED + §5(d): bank 3/6/7 store targets
latch the interconnect ("NOT generatable" outside the cure-window
automation). They ARE latch-class, so §1.1 admits them ONLY in the
cure-window batteries — v5-3 is one — but the §1.6 law is stricter for
HW-bank STORE targets: the rig's interconnect latches on the FIRST such
store, and these two forms give no safe readback lane before the cure.
Resolution per the §6 amendment law: all 2 forms × 2 lanes × 3 states ×
12 seeds = **144 rows emit as `BLOCKED:hw-store-target` records** (built
loud, journalized, NEVER run at the bench — the v4 BLOCKED law). Battery
total stays 504 = 360 runnable + 144 blocked; the campaign runs 1,645
rows of the 1,789 budget. The decode-matrix statistic loses the two
catalog forms; the sweep/thru/sentinel-source forms (5 seed-forms +
2 source-forms) carry the battery as designed.

### Amendment 2026-12-11 (harness session, pre-bench) — console `tone`
syntax: the enable line is `tone <hz>`, not `tone on`

§2 v5-3 / §3 name the S0→S1 transition console line `tone on`. The
VERIFIED firmware parser (`shared/src/console.rs:208`) reads `tone` as
`tone <hz 20..20000>` for ENABLE and `tone off` for DISABLE; the literal
`tone on` parses as Unknown. The runner's PHASE table therefore issues
`tone 440` at S0→S1 (the enable the design means; frequency is not part
of the router-config claim — recorded so any config-state effect is
attributed to the tone engine RUNNING, not to a pitch) and `tone off`
at S2→S0, exactly the design's `tone on` / `tone off` semantics
(`SetTestTone` → core1 `cold_boot_init` + `set_test_tone`, engine start
as §2 requires). The `state@<phase>` sidecar journalizes the exact line
sent. No other affordance gap: `peek`, `ver`, `send`, `dspprobe` exist
as designed (core0/src/console.rs peek allowlist covers every v5-7 peek
address).

### Amendment 2026-12-11 (harness session, pre-bench) — v5-1 window-lane
scope: the §2 budget fixes the literal reading

§2 v5-1 says "window-lane (CELL_WINDOW) rows where the form pins
transfers" with a ≤ 420 budget. MECHANICALLY all five canonical forms
pin transfers (pin law: word 2 → 0x790 in len5, words 2,3 → 0x791 in
len7 — verified at build), so a literal per-form reading gives 348 +
(5 forms × slots × 12) window rows = 540 > 420. The binding budget
fixes the scope: **the 24 window rows ride exactly the two catalog-000
forms (the design's canonical names) at the transfer-PINNING source
slot (slot 1)** — the only (form, slot) cells whose sentinel provably
lands in a window cell under the pin law. 420 = 348 register-lane +
24 window-lane + 48 controls, exact.

## 7. FIT session 5 amendment (2026-12-11): probes-v6 named list

FIT-5 fitted the v5 material offline (BENCH "FIT session 5"); the open
items below are the pre-registered probe requests for the next session —
this section is an amendment AFTER the campaign (the §6 design-amendment
law: no v5 re-scope, v5 verdicts stand as frozen-scored).

1. **Thru goldens + s1cc raw encoder for `0a02 8e93`** (rung 3c,
   task_G9_3): the probe side is CLOSED (the E-cell store is word-
   invisible on rig, 24/24 — probe5_v53_lawfit). What remains is
   offline: compiled Thru round-trip goldens (the family does not exist
   in reveng yet) + the s1cc encoder path that emits `0a02 8e93` raw +
   the lift32 driver acceptance. Tripwire = full asm suite + goldens
   bit-exact.
2. **Window-domain read transport**: every probe2c/v5 window-tail law
   test is NULL on this transport (all reads `0x10`; v5 battery 3's bank
   reads = the only window-lane domain). v6 must read window regions
   (0x0780-0x079F, 0x0400-0x041F) through a NON-latching address class,
   else the per-N tail law (v5-6) and LAW-S can never be scored on the
   big corpora.
3. **IOMD 0x6020 armed-state census expansion**: the trigger moved-lane
   law (v5-7: iomd_6020 6/6) is a 1-lane census; v6 should read the full
   IOMD window (0x6000-0x603F) per trigger form BEFORE/AFTER the ff70
   cure, to map armed-state words (census-notes hypothesis (2) is
   confirmed at 1 lane; depth unknown).
4. **RAW-lane encoding**: the v5-5 re-fit shows the RAW lane carries the
   model IEEE value with the low 12 mantissa bits zeroed
   (`x & 0xFFFFF000` census: 0/12 full-word RAW matches) — a dedicated
   RAW-encoding battery (known values, both lanes) is a cheap offline-
   scoreable probe.
5. **E-window group-B depth**: group B (E934-37) = seed grid word 24/24;
   WHICH seed slot per position (pos4-7) is unmeasured (this boot all
   seeds share the `ae000000` family at those slots); v6 needs seeds
   with distinct slot-4..7 values to resolve the seed-slot map.

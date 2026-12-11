# E-cell census — interpretation notes (amendment channel)

`e_cell_census.json` is a tool artifact (regenerable byte-identical by
`tools/e_cell_census.py`); it is NOT hand-edited. Interpretive amendments to how
its buckets are to be READ are recorded here, dated, append-only.

## 2026-12-11 — phenomenon-level rewording + three mechanism hypotheses

The census bucket `named_absent` (672 cells: bank-4 MXM zone, IOMD, EDM/tap) is
PHENOMENON-LEVEL: the correct claim is "writes DROP IN THE BUS VIEW OF THE
PROBED DSP UNIT UNDER VENDOR CONFIG", not "feature absent from the BMC
silicon". Roland shipping tape-out variants per product is economically
implausible; the silicon is one chip, and three mechanism hypotheses stand
between the phenomenon and a machine-level story (user-directed, program-adopted):

1. **Per-DSP-unit wiring.** The BMC carries multiple DSP units with individual
   control blocks and peripheral wiring — evidenced IN THIS TREE:
   `shared/src/mmio/audio_router.rs` (`DSP4_CTL` 0x4110_8000 owns IOMD0
   6000..60BF incl. DAC words 6020/6021; DSP system control block 0x4110_0000;
   audio router; wave engines). The plug-out-slot DSP is ONE unit; its bus view
   has no DAC path, no inter-chip MXM partner, no EDM. The tap()/EDM-null
   anchor fits as "EDM wired to the SYSTEM-8 master-effect DSP, not to this
   unit"; MC-101 delay effects being ring-memory (bank 0) implementations is
   consistent.
2. **Interconnect with no partner (single-BMC).** Vol II: IOMD + MXM bank-4
   zone are inter-CHIP paths; MC-101 is single-BMC. Writes to crossbar ports
   with no partner: reads = zero (91/96), interface-local state stays live
   (5 live reads, E0E0 mod-511 counter), and an armed handshake awaiting a
   partner that never answers STALLS the slot scheduler — a functional
   mechanization of the poison class (latching writes = handshake-arming
   forms; `ff70`, the SYSTEM-8 start/end marker, clears it).
3. **Config gating.** The ARM-side config path (Vol II `FCEC`/`FD6C`, absolute
   0x4014C000-style) programs BMC routing/enable state; our own
   `BMC_INIT_WRITES` (30) + `BMC_SETUP_WRITES` in `audio_router.rs` are the
   reverse-engineered sequence (proven: mc1r1 firmware drives the machine's
   audio). "Absent" may mean "not enabled for this unit by the MC-101 config";
   the SYSTEM-8 model's richer bus view is the same chip with more paths
   enabled.

Consequences (binding on the queue):

- **FIT session 4 step 3** fits the writability law as a **bus-view +
  config-state law of the probed DSP unit**, never as a silicon feature list.
- **New v5/offline discriminators** (added to section (d)'s menu, in priority
  order):
  (a) OFFLINE: correlate the census drop-set vs the `audio_router.rs` config
      writes + vendor-OS BMC init — do dropped cells map to paths the config
      leaves disabled for the probed unit? (hypothesis 3, zero bench time)
  (b) BENCH: after a latching write, BEFORE the ff70 cure, read DSP-visible
      interconnect state (IOMD words 6000-6021, h4/h5, counters) — armed/
      handshake state should be readable (hypothesis 2; predicts the latch set
      is handshake-arming FORMS, not magic values)
  (c) BENCH: probe from a second DSP unit if any plug-out slot maps to one —
      feature set per unit vs per machine (hypothesis 1, direct test; slot→
      unit mapping is a design question for the v5 session)

## 2026-12-11 (FIT session 5) — flagship law fit + model-growth tripwire REJECTION

The census drop-set hypothesis met its flagship fit on rig data (device in
storage; the fit is fully offline over the probe-5 corpus):

- **E-window store DROP, rig-measured**: probe-5 battery 3 — every store to
  the E-window cells (0x8E20 / 0x8E40 / 0x8E93) is word-invisible at the
  SAFE bank window 0xE930-37 on 24/24 reads, both boots, all 10 store sets
  (`invisible_24`, docs/kernels/probe5_v53_lawfit.json). Group A (E930-33)
  reads zero 24/24 under ALL forms — the store values NEVER land. The
  probe4 "mirror" reading is refuted: group B (E934-37) carries the seed
  grid word (24/24 for the src/sweep forms), not the store.
- **Hypothesis (2) (section-(d) discriminator b) CONFIRMED**: v5-7 — after
  the latch-class trigger forms, the IOMD interconnect lane 0x6020 MOVED on
  6/6 trigger/window comparisons (15/66 post rows moved total): the armed
  state is readable DSP-visible interconnect state, and the armed set is
  FORMS, not magic values (BENCH trip-5, hypothesis (2) SUPPORTED).
- **Model-pair growth REJECTED by the tripwire (recorded, growth
  REVERTED)**: adding the store-path drop law (0x2020-22, 0x623c, 0x66bf,
  0x8E20/40/93/EE0, bank lane 0xA000-0xBFFF) to `dsp-model/src/program.rs`
  regressed the blessed goldens segs 49-58 (10 failed / 1,575): vendor XB5
  indexed stores land in the drop range and the goldens DEPEND on them.
  The drop law is therefore **kernel-conditional** — device/rig store-path
  semantics, NOT a model-memory law. The blessed model's store-landing
  over-prediction (probe4 battery-3 divergence, 282 match / 66 mismatch)
  stays OPEN as a kernel-conditional item; it is not patchable into the
  model without breaking vendor-kernel replay.

Records: `docs/kernels/probe5_v53_lawfit.json` (flagship),
`docs/kernels/probe5_lawfit.json` (batteries 1/2/5/6/7 + tail),
`docs/kernels/probe5_tail_replay.json` (per-N tail law vs probe2c corpus:
NULL — probe2c reads register lanes only, all rows `read_off 0x10`;
baseline 16,312 confirmed).

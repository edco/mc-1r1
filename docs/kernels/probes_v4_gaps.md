# probes-v4 — named gap list (opened by the 2026-12-10 FIT session 3)

Every item is a NAMED probe: design, the law it discriminates, and the
gate it unblocks. Pre-registration law: expectations are written BEFORE
the bench; verdicts are comparisons. Rig laws binding on every v4 row:
the §1 rig discipline of `probes_v3_design.md` (fresh-poke amendment in
force; `0a02 ff70` remote cure verified; 0x8EE0 band / 0xEE00 read =
shallow-latch poison, quarantined).

## #1b — shadow-slot tail: cell-index discriminator
Battery #1 fit (`probe3_b1_fit.json`): the 0x790 window tail (words 3-7)
carries the shadow-slot value; a load from cell **0x790** into r7 updates
it, a load into r7 from cell 0x792+ does not (mix1 vs load6/7 split),
stores never update it. The mechanism (which cell index drives the
shadow slot) is NOT separable from the v3 data.
Probe: 8 forms `ld r7, [0x790+c]`, c = 0..7, seeded grid, register lane
+ window lane readback, 12 seeds, fresh-poke gate.
Unblocks: the shadow-register MODEL extension (dspcore.h + Rust mirror,
lockstep, goldens) and the 16,312-word shadow baseline.
Also recorded for the trip: seed-6's one OBSERVED stale r7 (post-cure
gate, 12/12 gate rows) — the v4 agenda must readback-verify every seed's
pokes after each cure.

## #10b — 0x3b0 lengths 5/7: layout/transfer separation
0x3b0/len6 is 12/12 (measured, isa.json ebc1d67). The same class at
len5 (4/12) and len7 (1/12) is REFUTED at the MODEL-TRANSFER level —
the layout constants of those lengths are not certified either way.
Probe: for the fitted len5/len7 domains, sentinel-driven forms with
pin_transfers on every plain-access field + mid-program register dump,
12 seeds (separates decode-layout from transfer semantics).
Unblocks: len5/len7 census lines (30 + 11 words routed, currently raw)
and the class's measured scope.

## #7b — E-cell write law via a NON-POISON bank read
The E7 bank-7 read (0xEE00 band) IS the shallow-latch poison trigger:
72/120 battery rows voided, the rest write-window zeros. The E-CELL
write law (bank 7, 0x8Exx sweep cells) is not separable.
Probe: the same 0x8Exx store sweeps + thru forms, readback ONLY via
the v2 safe bank-read postamble (staged postamble, not the 0xEE00
window), 12 seeds, fresh-poke gate.
Unblocks: task 3c (the canary that diverged 11/12) and the isa.json
E-class status (battery #7 fed "fit only" — register lane already 12/12).

## #11b — 0x001F terminator: full stream-position law
pos0/pos2 STOP, pos1 CONTINUE, pos3 mixed (14/24 STOP).
Probe: terminator at positions 4..7 + mid-program dump discriminators
(was the consumer executed?), 12 seeds.
Unblocks: the stream-stop law (class-0 template gap; the model refuses
all 96 rows) + 30 probe-bound census segments (SEG 49-58, 237-255, 890
tail — gated on #1 + this law).

## #10c — RAW-lane law certification
0x150/len6: IEEE lane 12/12 with RAW-lane outliers (11/12 clean6); RAW
lane divergences are recorded battery-wide (`probe3_fit10_verdicts.json`).
Probe: RAW-lane readback of the IEEE-12/12 words under the fresh-poke
gate on a fresh boot, 12 seeds — separates RAW-encoding law from seed
integrity.
Unblocks: full-match (IEEE+RAW) promotions for the promoted-ieee set.

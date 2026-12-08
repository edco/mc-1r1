# Kernel Family K19 — MXM Dry Path / Mixer Matrix (Wave A, G9.3)

- **Wave:** A — "MXM dry path"
- **Depends on:** G9.2
- **Data:** `docs/kernels/listings/K007.lst` (full listing, DECOMPILED)

## Algorithm (VERIFIED, K007 = the only MXM-window writer, 18 instructions)

Bank-4 is the hardware mixer matrix (Vol. II ch.6 §7.1 MXMnM). K007:

1. Loads mailbox `2042/2043` + `a050/a053` + param `c01e`;
   `mac_p1w2 r6 = r0·g + r0` pattern (gain `(1+g)·in`, g from param) →
   stores `860E/860F` (stereo pair) and `861F` to MXM inputs.
2. Copies MXM outputs `820A/820B` → `8478/8479` (mix result forward).
3. Publishes hw counter `E043` → `A026` (frame sync stamp).
4. 24 routing legs in the slot tail: pairs `(ld 2048+2k, st 8620+2k)` =
   mailbox words → MXM input cells (12 stereo pairs), 8-phase repeated
   `.class` tail (fully decoded in the listing).

Status: **DECOMPILED** (listing + notes). Rust port = trivial routing
matrix (no state); A/B = level/routing smoke.

Blockers (2026-12-08 G9.3 rig census): K007 undecodable at insn 0 →
image structure / class recovery = **G9.5**.

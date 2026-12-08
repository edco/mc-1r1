# Task G3.13 — Random Tone Designer (Ver. 1.60)

- **Severity:** P2
- **Relates to:** Phase 3 (no existing task) → incremented ID
- **Depends on:** G1.2 (preset catalog), G1.3 (parameter metadata)
- **Blocks:** none (feature-completeness only)
- **Files:** new `shared/src/random_tone.rs`, `shared/src/ui/browser.rs`, `core0/src/app.rs`
- **Spec sources:** manual §Selecting Sounds & Random Tone Designer
  (`PAD [NOTE]` → `[VALUE]` → `RANDOM`, `BROWSER: T2-01 / >RANDOM` → `ALGORITHM: >POLY`)
  and its algorithm table

## Manual contract

12 algorithms: `POLY`, `MONO`, `PAD`, `MOD`, `ANALOG`, `A.MONO`, `A.PAD`, `DRUM`,
`KICK`, `SNARE`, `CYMBAL`, `C.BELL` — each “generates” a tone of that character on a
**Tone track** (drum variants on a Drum track/instrument), reachable from the
browser’s `RANDOM` source.

## Gap in current code

Nothing exists (grep `random_tone`/`RANDOM` design path: 0 hits). The browser
(`shared/src/ui/browser.rs`) has no `RANDOM` source type, and there is no code that
synthesizes a parameter set. The prerequisite data is also missing: parameter
ranges/labels (G1.3) and the preset/wave catalogs to constrain choices (G1.2).

## Required behavior

1. `random_tone.rs` (pure, deterministic): a seeded generator producing a complete
   `ZenTone` (drum variant → `ZenKit` instrument) per algorithm, constrained by the
   G1.3 descriptor table (ranges, enum sets, sensible musical subsets — e.g.
   `ANALOG` favors super-saw waves, filter env, 2 partials detuned; `KICK` favors a
   pitch-descending PCM/VA structure with a short amp env).
2. Determinism: `(algorithm, seed) → byte-identical tone record` — the seed must be
   carried in the clip/project record so a stock-style “same project, same result”
   parity test is possible (verify the vendor’s persistence behavior in G8.1; if the
   vendor stores no seed, store the generated record, which is the manual’s
   implication: the designer writes a tone into the clip).
3. Guard rails: generated values must pass `zencore_fmt` encode/decode and be
   audible (no silence, no full-scale DC) — assert in host tests; wave references
   must validate against the wave-ROM bounds (G1.1/G1.2) so the
   `0x4110_00E4` latch minefield is never triggered by generated data.
4. UI: browser source `RANDOM` on a Tone track, `ALGORITHM` picker with the 12
   vendor labels, `[VALUE]` to regenerate, and write-into-clip semantics (undo via
   G3.2, dirty mark, Core 1 reload via G1.4).

## Acceptance gates

- [ ] Host: 12 algorithms × 64 seeds — every generated record encodes, decodes,
      and stays in range; seeded output is byte-reproducible.
- [ ] Host: algorithm constraints hold (e.g. `MONO`/`A.MONO` set mono mode,
      `DRUM`/`KICK`… target drum structures, `POLY` sets poly mode).
- [ ] Host: generated wave references pass `validate_pcm_desc` (ROM bounds) —
      zero out-of-range addresses.
- [ ] Device: browser → `RANDOM` → `ALGORITHM: POLY` produces an auditable, audible
      tone on a Tone track; the same seed reproduces the same sound; the clip keeps
      the tone (survives save/load, G3.4).

# Task G7.2 — Sound-Pack Containers: `.sdz` / `.svz` / `.mcz`, License Install, `License Error`

- **Severity:** P1
- **New phase:** Phase 7 (vendor interop & asset pipeline)
- **Depends on:** G1.1 (LZSS/QSPI assets), G7.1 (SD tree), G1.2 (catalogs)
- **Blocks:** G5.5 (browser sources), G7.3 (`.mcz` clip import)
- **Files:** new `shared/src/pack_fmt.rs`, `core0/src/fs.rs`, `core0/src/app.rs`
- **Spec sources:** manual §Selecting Sounds & Random Tone Designer
  (`SOUND FILE` Ver. 1.50/1.60: `.sdz`/`.svz` in `ROLAND/SOUND`,
  `Install License` prompt, `License Error` cleared only by `FACTORY RESET`),
  §Browser Compatibility Matrix, §Error Message List, §Maintenance
  (`FACTORY RESET` clears installed Roland Cloud license data);
  `mc-101-re/docs/update_pack_file_formats.md`

## Gap in current code

There is **no pack container support**: grep shows no
`sdz`/`svz`/`mcz`/`pack` codec module (the browser’s `BrowserSource` enum has
preset/project/sample variants and the app routes everything to
`LoadProject`, G5.3). The browser compatibility matrix’s `SOUND FILE` column
(Tone / Drum kit / Drum instrument = Yes) is unimplementable, and the license
flow (`Install License`, `License Error`) does not exist — so Roland Cloud
content, MC/MV Production Clip packs, and the vendor’s own expansion packs
cannot be installed.

Consequently the storage-side half of `FACTORY RESET` (“clears installed Roland
Cloud user license data”, manual §Maintenance) has nothing to clear.

## Required behavior

1. **`pack_fmt.rs`** (pure, streaming, no heap): container readers for
   - `.sdz` / `.svz` — the vendor pack layout (header, entry table, tone/kit
     records at the ZEN record sizes `0x598`/`0x660`/`0xD00`, name tables,
     compressed payloads reusing the G1.1 LZSS decoder),
   - `.mcz` — MC/MV Production Clip pack (clip blocks + embedded tone records,
     the same clip block layout as `.mvc`/`.mpj`, G3.4/G3.7),
   with a shared entry-iterator API so the browser streams entries in
   ≤ 8 KiB windows (packs are tens of MB; no full-file buffering).
2. **Install path**: streaming extraction to the SD sample/tone pool
   (`ROLAND/SOUND` stays read-only in the vendor flow — verify: extraction goes
   to the internal pool + the project’s clip slots, per §Selecting Sounds),
   progress on the LCD, and atomicity (no half-installed pack on power loss).
3. **License handling**: the manual’s observable contract only —
   first load of licensed content → `Install License` prompt
   (`ConfirmKind`, G5.3 confirm flow), license store (a documented region in
   flash/SD), mismatch → `License Error` (string from `ui/errors.rs`), and
   `FACTORY RESET` clearing the license store. **Do not implement any
   cryptographic license validation**; the clean-room target is the
   observable flow, with the store treated as opaque data
   (add a note in the code pointing at this task, so nobody invents crypto).
4. **Browser sources** wired honestly (G5.3): `SOUND FILE` lists `.sdz`/`.svz`/
   `.mcz` from `ROLAND/SOUND` filtered by the current track type
   (Tone / Drum kit / Drum instrument / Looper per the compatibility matrix),
   and selecting one loads tone/kit/clip content into the track/clip
   (project copy semantics: the clip keeps a full copy, G1.2).
5. **Interop fixtures**: build fixtures from real vendor packs (in the repo’s
   fixture policy: sizes/hashes recorded, contents not committed if licensed),
   and a documented extraction tool (`tools/`) that dumps a pack’s entry table
   for host tests.

## Acceptance gates

- [ ] Host: container parse tests over fixtures (entry count, names, record
      sizes, offsets, compressed regions), streaming window reuse
      (peak RSS bounded), and truncation/CRC-mismatch → vendor error.
- [ ] Host: `.mcz` clip entries decode through the `.mvc`/`.mpj` clip codec
      (same code path, no fork).
- [ ] Host: license store tests — install, mismatch → `License Error`,
      `FACTORY RESET` clears, and the store survives project save/load.
- [ ] Device: install a vendor `.sdz` from `ROLAND/SOUND` → the tones appear in
      the `PRESET`-style browser, load into a clip, and play (G4.3 mapping);
      first install prompts `Install License`.
- [ ] Device: an MC/MV `.mcz` clip imports into a clip with its sound, matching
      the `CLIP/TONE` and `CLIP/DRUM` flows (G7.3).
- [ ] Device: a pack from a different license shows `License Error`;
      `FACTORY RESET` then permits install (per the manual).

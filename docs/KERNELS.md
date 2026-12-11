# Kernel Catalogue (G9.1) — Re-indexed to 1,567 Real `ProgListPkt` Segments (2026-12-09)

Machine-readable data: `kernels/programs.json` (**1567** `mode=0` `ProgListPkt` segments across DSP0–DSP6),
`kernels/registry.json` (91 MFX types, families, candidate segments).
Extractor: `tools/extract_dsp_progs.py` (`WriteDspProgAllImpl` `0x0112_EAA2` + `StackWriteDspProg` `0x0112_C3D2`).

## Program inventory (VERIFIED)

- Extraction: **108 `mode=0` `ProgListPkt` packets** (**1567** unique segments, `0x6108_A510..0x612A_8514`, 832,053 halfwords) + **88 `mode=1` DRAM-IO packets**.
- Unpack & decode: **1,567 / 1,567 segments** (**126,145 / 126,145 instructions**, 100.00%) decode cleanly via `dspcomp` + 120 inferred templates (`tools/inferred_templates.txt`) + `0x001F` = 1-word; **95.00%** (`119,833` insns, `305` segments) pass `dsp_check == 0`.
- Structural split (`programs.json`):

| class | segments |
| :-- | :-: |
| no delay · params | 602 |
| delay-bank · params | 901 |
| no delay · no-params | 62 |
| delay-bank · no-params | 2 |

### Packet semantics — dated amendment (2026-12-11, user-directed)

Prior summaries loosely implied packet-granular installation ("boot
installs every copy"). That is REFUTED by capacity arithmetic
(computed 2026-12-11 from the manifest): slot-targeted entries carry
**1,605,970 bytes** against a slot-array capacity of 19 × 1,792 =
**34,048 bytes** — the catalog overflows the hardware **47×**, so a
bulk install of every packet is physically impossible, and sequential
whole-packet installs would clobber (last family wins).

Adopted architecture reading: **a packet is a source catalog, not the
unit of installation.** Each family packet carries one copy per slot
position (family width = positions it can occupy; the 19-wide families
map 1:1 onto the 19 slot addresses) so ANY subset of slots can take
that family. Installation is **entry-granular per slot**: the
slot-assignment mechanism writes the chosen family's per-slot copy
into each assigned slot; coexisting effects occupy distinct slots and
never collide; writing a slot's new copy IS the reassignment.
`StackWriteDspProg` (single-entry write) is the identified mechanism
this requires; `WriteDspProgAllImpl` (whole-packet) serves bulk jobs
(boot/factory state — jobs not enumerated).
Evidence grades: loader functions + two-granularity `[code]`
(Ghidra-identified); shared slot destinations + 47× arithmetic = data;
per-slot entry writes driving patch changes = strongly implied,
UNTRACED (G8.3 open item 1 — selector call sequence); live observation
of ANY install = ZERO (rig runs mc1r1 firmware; vendor-OS patch
changes never observed). Consequence for open item 1: the probe/audit
target is sharpened from `chan/adrs → slot → KPROG` mapping to the
**patch-change call sequence that selects packets and issues
entry-granular writes**.
**Update (2026-12-11, Ghidra bridge; corrected same day):** the static
half of the dispatch question is answered — see KERNELS-SURVEY-1 §9.1
caller graph: the kernel-management API ships as a 67-entry vector table
inside the C1A image (`f:0x2FC984` / sdram1 `0x612B_F964`). **All** loader
granularities are wired as flag0/flag1 partial-application slots: ALL
[6]/[8], SEG [10]/[15], unique-segment [12]/[13], DramIO parallels
[7]/[9], [11]/[16]. (An earlier same-day note claimed the ALL pass was
unwired — false; artifact of census gap-literal symbols masking code
bytes as data, see §9.1 band-decode root cause.) The Impls' zero-xref
status is explained: sole static callers are the partial-application
stubs, reachable only through table data. Open item 1 narrows to:
**which table-slot calls fire on a patch change** — consumers load the
table base by register, so no static xref can name them; only live
observation can.

## MFX type registry × kernel families (re-indexed to real DSP4/DSP5 `ProgListPkt` segments)

**Re-derivation status (2026-12-09, `tools/wavea_rederive.py` →
`wavea_rederive.json`):** the candidate columns below remain the
heuristic pass; re-derived on the 1,530 bit-exact ports with structural
laws (identical-structure slot-copy groups + exact param-count law +
family law + cross-type exclusivity): **2 types VERIFIED-STRUCTURAL**
(32 Guitar Amp Simulator, 80 Mid-Side Delay — unique exclusive group),
**56 narrowed** to 1–4 structure groups, **33 open** (no segment with
matching param count — panel binding required). Conclusion (VERIFIED as
a negative): param-count + program-shape is NOT a type identifier —
dyn types 33–36 (Compressor/Limiter/Sustainer/Gate) share one
identical-structure group at 7 params, as EQ families share shapes;
the authoritative type↔segment binding is panel data, G8.3 P1–P5.

| type | MFX | slots | family | candidate segments (`SEG_NNNN`, chan@VMA, params, delays) |
| :-: | :-- | :-: | :-- | :-- |
| 0 | Thru | 0 | thru | SEG_0750 (ch4@0x611baff8, 0p,0d) · SEG_0751 (ch4@0x611bb320, 0p,0d) · SEG_0752 (ch4@0x611bb648, 0p,0d) · SEG_0753 (ch4@0x611bb970, 0p,0d) · SEG_0754 (ch4@0x611bbc98, 0p,0d) |
| 1 | Equalizer | 11 | eq | SEG_0560 (ch4@0x6117ff2c, 9p,0d) · SEG_0561 (ch4@0x6118052c, 9p,0d) · SEG_0562 (ch4@0x61180b2c, 9p,0d) · SEG_0563 (ch4@0x6118112c, 9p,0d) · SEG_0564 (ch4@0x6118172c, 9p,0d) |
| 2 | Spectrum | 10 | eq | SEG_0560 (ch4@0x6117ff2c, 9p,0d) · SEG_0561 (ch4@0x6118052c, 9p,0d) · SEG_0562 (ch4@0x61180b2c, 9p,0d) · SEG_0563 (ch4@0x6118112c, 9p,0d) · SEG_0564 (ch4@0x6118172c, 9p,0d) |
| 3 | Isolator | 10 | eq | SEG_0560 (ch4@0x6117ff2c, 9p,0d) · SEG_0561 (ch4@0x6118052c, 9p,0d) · SEG_0562 (ch4@0x61180b2c, 9p,0d) · SEG_0563 (ch4@0x6118112c, 9p,0d) · SEG_0564 (ch4@0x6118172c, 9p,0d) |
| 4 | Low Boost | 6 | eq | SEG_1301 (ch4@0x6124de28, 6p,0d) · SEG_1302 (ch4@0x6124e3c0, 6p,0d) · SEG_1303 (ch4@0x6124e958, 6p,0d) · SEG_1304 (ch4@0x6124eef0, 6p,0d) · SEG_1305 (ch4@0x6124f488, 6p,0d) |
| 5 | Super Filter | 13 | filter | SEG_0674 (ch4@0x611a5e4c, 15p,0d) · SEG_0675 (ch4@0x611a6174, 15p,0d) · SEG_0676 (ch4@0x611a649c, 15p,0d) · SEG_0677 (ch4@0x611a67c4, 15p,0d) · SEG_0678 (ch4@0x611a6aec, 15p,0d) |
| 6 | Step Filter | 25 | filter | SEG_1130 (ch4@0x61227744, 21p,0d) · SEG_1131 (ch4@0x61227b18, 21p,0d) · SEG_1132 (ch4@0x61227eec, 21p,0d) · SEG_1133 (ch4@0x612282c0, 21p,0d) · SEG_1134 (ch4@0x61228694, 21p,0d) |
| 7 | Enhancer | 5 | misc | SEG_0997 (ch4@0x61201b10, 5p,0d) · SEG_0998 (ch4@0x61201fd4, 5p,0d) · SEG_0999 (ch4@0x61202498, 5p,0d) · SEG_1000 (ch4@0x6120295c, 5p,0d) · SEG_1001 (ch4@0x61202e20, 5p,0d) |
| 8 | Auto Wah | 13 | filter | SEG_0674 (ch4@0x611a5e4c, 15p,0d) · SEG_0675 (ch4@0x611a6174, 15p,0d) · SEG_0676 (ch4@0x611a649c, 15p,0d) · SEG_0677 (ch4@0x611a67c4, 15p,0d) · SEG_0678 (ch4@0x611a6aec, 15p,0d) |
| 9 | Humanizer | 15 | filter | SEG_0674 (ch4@0x611a5e4c, 15p,0d) · SEG_0675 (ch4@0x611a6174, 15p,0d) · SEG_0676 (ch4@0x611a649c, 15p,0d) · SEG_0677 (ch4@0x611a67c4, 15p,0d) · SEG_0678 (ch4@0x611a6aec, 15p,0d) |
| 10 | Speaker Simulator | 5 | filter | SEG_0997 (ch4@0x61201b10, 5p,0d) · SEG_0998 (ch4@0x61201fd4, 5p,0d) · SEG_0999 (ch4@0x61202498, 5p,0d) · SEG_1000 (ch4@0x6120295c, 5p,0d) · SEG_1001 (ch4@0x61202e20, 5p,0d) |
| 11 | Phaser 1 | 13 | phaser | SEG_0351 (ch4@0x61135324, 13p,1d) · SEG_0352 (ch4@0x61135858, 13p,1d) · SEG_0353 (ch4@0x61135d8c, 13p,1d) · SEG_0354 (ch4@0x611362c0, 13p,1d) · SEG_0355 (ch4@0x611367f4, 13p,1d) |
| 12 | Phaser 2 | 5 | phaser | SEG_0617 (ch4@0x611966bc, 5p,3d) · SEG_0618 (ch4@0x61196aec, 5p,3d) · SEG_0619 (ch4@0x61196f1c, 5p,3d) · SEG_0620 (ch4@0x6119734c, 5p,3d) · SEG_0621 (ch4@0x6119777c, 5p,3d) |
| 13 | Phaser 3 | 5 | phaser | SEG_0617 (ch4@0x611966bc, 5p,3d) · SEG_0618 (ch4@0x61196aec, 5p,3d) · SEG_0619 (ch4@0x61196f1c, 5p,3d) · SEG_0620 (ch4@0x6119734c, 5p,3d) · SEG_0621 (ch4@0x6119777c, 5p,3d) |
| 14 | Step Phaser | 16 | phaser | SEG_0294 (ch4@0x6111afec, 17p,4d) · SEG_0295 (ch4@0x6111b654, 17p,4d) · SEG_0296 (ch4@0x6111bcbc, 17p,4d) · SEG_0297 (ch4@0x6111c324, 17p,4d) · SEG_0298 (ch4@0x6111c98c, 17p,4d) |
| 15 | Multi Stage Phaser | 10 | phaser | SEG_0503 (ch4@0x611706f4, 10p,2d) · SEG_0504 (ch4@0x61170cb4, 10p,2d) · SEG_0505 (ch4@0x61171274, 10p,2d) · SEG_0506 (ch4@0x61171834, 10p,2d) · SEG_0507 (ch4@0x61171df4, 10p,2d) |
| 16 | Infinite Phaser | 8 | phaser | SEG_1567 (ch5@0x612a7f34, 8p,65d) · SEG_0275 (ch4@0x61115a54, 8p,7d) · SEG_0276 (ch4@0x61115da0, 8p,7d) · SEG_0277 (ch4@0x611160ec, 8p,7d) · SEG_0278 (ch4@0x61116438, 8p,7d) |
| 17 | Ring Modulator | 7 | ringmod | SEG_0788 (ch4@0x611c4984, 7p,0d) · SEG_0789 (ch4@0x611c4dd8, 7p,0d) · SEG_0790 (ch4@0x611c522c, 7p,0d) · SEG_0791 (ch4@0x611c5680, 7p,0d) · SEG_0792 (ch4@0x611c5ad4, 7p,0d) |
| 18 | Tremolo | 8 | mod | SEG_1567 (ch5@0x612a7f34, 8p,65d) · SEG_0275 (ch4@0x61115a54, 8p,7d) · SEG_0276 (ch4@0x61115da0, 8p,7d) · SEG_0277 (ch4@0x611160ec, 8p,7d) · SEG_0278 (ch4@0x61116438, 8p,7d) |
| 19 | Auto Pan | 8 | mod | SEG_1567 (ch5@0x612a7f34, 8p,65d) · SEG_0275 (ch4@0x61115a54, 8p,7d) · SEG_0276 (ch4@0x61115da0, 8p,7d) · SEG_0277 (ch4@0x611160ec, 8p,7d) · SEG_0278 (ch4@0x61116438, 8p,7d) |
| 20 | Slicer | 25 | mod | SEG_0807 (ch4@0x611ca3c8, 23p,6d) · SEG_0808 (ch4@0x611ca830, 23p,6d) · SEG_0809 (ch4@0x611cac98, 23p,6d) · SEG_0810 (ch4@0x611cb100, 23p,6d) · SEG_0811 (ch4@0x611cb568, 23p,6d) |
| 21 | Rotary | 11 | mod | SEG_0465 (ch4@0x6115c2f8, 11p,7d) · SEG_0466 (ch4@0x6115c8e8, 11p,7d) · SEG_0467 (ch4@0x6115ced8, 11p,7d) · SEG_0468 (ch4@0x6115d4c8, 11p,7d) · SEG_0469 (ch4@0x6115dab8, 11p,7d) |
| 22 | VK Rotary | 20 | mod | SEG_0313 (ch4@0x61124024, 20p,4d) · SEG_0314 (ch4@0x6112471c, 20p,4d) · SEG_0315 (ch4@0x61124e14, 20p,4d) · SEG_0316 (ch4@0x6112550c, 20p,4d) · SEG_0317 (ch4@0x61125c04, 20p,4d) |
| 23 | Chorus | 12 | mod | SEG_0484 (ch4@0x611669b8, 12p,5d) · SEG_0485 (ch4@0x61166f28, 12p,5d) · SEG_0486 (ch4@0x61167498, 12p,5d) · SEG_0487 (ch4@0x61167a08, 12p,5d) · SEG_0488 (ch4@0x61167f78, 12p,5d) |
| 24 | Flanger | 13 | mod | SEG_0351 (ch4@0x61135324, 13p,1d) · SEG_0352 (ch4@0x61135858, 13p,1d) · SEG_0353 (ch4@0x61135d8c, 13p,1d) · SEG_0354 (ch4@0x611362c0, 13p,1d) · SEG_0355 (ch4@0x611367f4, 13p,1d) |
| 25 | Step Flanger | 16 | mod | SEG_0294 (ch4@0x6111afec, 17p,4d) · SEG_0295 (ch4@0x6111b654, 17p,4d) · SEG_0296 (ch4@0x6111bcbc, 17p,4d) · SEG_0297 (ch4@0x6111c324, 17p,4d) · SEG_0298 (ch4@0x6111c98c, 17p,4d) |
| 26 | Hexa-Chorus | 10 | mod | SEG_0503 (ch4@0x611706f4, 10p,2d) · SEG_0504 (ch4@0x61170cb4, 10p,2d) · SEG_0505 (ch4@0x61171274, 10p,2d) · SEG_0506 (ch4@0x61171834, 10p,2d) · SEG_0507 (ch4@0x61171df4, 10p,2d) |
| 27 | Tremolo Chorus | 12 | mod | SEG_0484 (ch4@0x611669b8, 12p,5d) · SEG_0485 (ch4@0x61166f28, 12p,5d) · SEG_0486 (ch4@0x61167498, 12p,5d) · SEG_0487 (ch4@0x61167a08, 12p,5d) · SEG_0488 (ch4@0x61167f78, 12p,5d) |
| 28 | Space-D | 10 | mod | SEG_0503 (ch4@0x611706f4, 10p,2d) · SEG_0504 (ch4@0x61170cb4, 10p,2d) · SEG_0505 (ch4@0x61171274, 10p,2d) · SEG_0506 (ch4@0x61171834, 10p,2d) · SEG_0507 (ch4@0x61171df4, 10p,2d) |
| 29 | Overdrive | 8 | dist | SEG_0598 (ch4@0x6118ecdc, 8p,0d) · SEG_0599 (ch4@0x6118f270, 8p,0d) · SEG_0600 (ch4@0x6118f804, 8p,0d) · SEG_0601 (ch4@0x6118fd98, 8p,0d) · SEG_0602 (ch4@0x6119032c, 8p,0d) |
| 30 | Distortion | 8 | dist | SEG_0598 (ch4@0x6118ecdc, 8p,0d) · SEG_0599 (ch4@0x6118f270, 8p,0d) · SEG_0600 (ch4@0x6118f804, 8p,0d) · SEG_0601 (ch4@0x6118fd98, 8p,0d) · SEG_0602 (ch4@0x6119032c, 8p,0d) |
| 31 | T-Scream | 3 | dist | SEG_1035 (ch4@0x6120d438, 3p,0d) · SEG_1036 (ch4@0x6120d920, 3p,0d) · SEG_1037 (ch4@0x6120de08, 3p,0d) · SEG_1038 (ch4@0x6120e2f0, 3p,0d) · SEG_1039 (ch4@0x6120e7d8, 3p,0d) |
| 32 | Guitar Amp Simulator | 17 | dist | SEG_1054 (ch4@0x612146c4, 17p,0d) · SEG_1055 (ch4@0x61214ba8, 17p,0d) · SEG_1056 (ch4@0x6121508c, 17p,0d) · SEG_1057 (ch4@0x61215570, 17p,0d) · SEG_1058 (ch4@0x61215a54, 17p,0d) |
| 33 | Compressor | 7 | dyn | SEG_0788 (ch4@0x611c4984, 7p,0d) · SEG_0789 (ch4@0x611c4dd8, 7p,0d) · SEG_0790 (ch4@0x611c522c, 7p,0d) · SEG_0791 (ch4@0x611c5680, 7p,0d) · SEG_0792 (ch4@0x611c5ad4, 7p,0d) |
| 34 | Limiter | 7 | dyn | SEG_0788 (ch4@0x611c4984, 7p,0d) · SEG_0789 (ch4@0x611c4dd8, 7p,0d) · SEG_0790 (ch4@0x611c522c, 7p,0d) · SEG_0791 (ch4@0x611c5680, 7p,0d) · SEG_0792 (ch4@0x611c5ad4, 7p,0d) |
| 35 | Sustainer | 7 | dyn | SEG_0788 (ch4@0x611c4984, 7p,0d) · SEG_0789 (ch4@0x611c4dd8, 7p,0d) · SEG_0790 (ch4@0x611c522c, 7p,0d) · SEG_0791 (ch4@0x611c5680, 7p,0d) · SEG_0792 (ch4@0x611c5ad4, 7p,0d) |
| 36 | Gate | 7 | dyn | SEG_0788 (ch4@0x611c4984, 7p,0d) · SEG_0789 (ch4@0x611c4dd8, 7p,0d) · SEG_0790 (ch4@0x611c522c, 7p,0d) · SEG_0791 (ch4@0x611c5680, 7p,0d) · SEG_0792 (ch4@0x611c5ad4, 7p,0d) |
| 37 | Delay | 15 | delay | SEG_0294 (ch4@0x6111afec, 17p,4d) · SEG_0295 (ch4@0x6111b654, 17p,4d) · SEG_0296 (ch4@0x6111bcbc, 17p,4d) · SEG_0297 (ch4@0x6111c324, 17p,4d) · SEG_0298 (ch4@0x6111c98c, 17p,4d) |
| 38 | Modulation Delay | 18 | delay | SEG_0294 (ch4@0x6111afec, 17p,4d) · SEG_0295 (ch4@0x6111b654, 17p,4d) · SEG_0296 (ch4@0x6111bcbc, 17p,4d) · SEG_0297 (ch4@0x6111c324, 17p,4d) · SEG_0298 (ch4@0x6111c98c, 17p,4d) |
| 39 | 3Tap Pan Delay | 18 | delay | SEG_0294 (ch4@0x6111afec, 17p,4d) · SEG_0295 (ch4@0x6111b654, 17p,4d) · SEG_0296 (ch4@0x6111bcbc, 17p,4d) · SEG_0297 (ch4@0x6111c324, 17p,4d) · SEG_0298 (ch4@0x6111c98c, 17p,4d) |
| 40 | 4Tap Pan Delay | 22 | delay | SEG_0807 (ch4@0x611ca3c8, 23p,6d) · SEG_0808 (ch4@0x611ca830, 23p,6d) · SEG_0809 (ch4@0x611cac98, 23p,6d) · SEG_0810 (ch4@0x611cb100, 23p,6d) · SEG_0811 (ch4@0x611cb568, 23p,6d) |
| 41 | Multi Tap Delay | 26 | delay | SEG_0807 (ch4@0x611ca3c8, 23p,6d) · SEG_0808 (ch4@0x611ca830, 23p,6d) · SEG_0809 (ch4@0x611cac98, 23p,6d) · SEG_0810 (ch4@0x611cb100, 23p,6d) · SEG_0811 (ch4@0x611cb568, 23p,6d) |
| 42 | Reverse Delay | 27 | delay | SEG_0807 (ch4@0x611ca3c8, 23p,6d) · SEG_0808 (ch4@0x611ca830, 23p,6d) · SEG_0809 (ch4@0x611cac98, 23p,6d) · SEG_0810 (ch4@0x611cb100, 23p,6d) · SEG_0811 (ch4@0x611cb568, 23p,6d) |
| 43 | Time Ctrl Delay | 10 | delay | SEG_0503 (ch4@0x611706f4, 10p,2d) · SEG_0504 (ch4@0x61170cb4, 10p,2d) · SEG_0505 (ch4@0x61171274, 10p,2d) · SEG_0506 (ch4@0x61171834, 10p,2d) · SEG_0507 (ch4@0x61171df4, 10p,2d) |
| 44 | Tape Echo | 14 | delay | SEG_0351 (ch4@0x61135324, 13p,1d) · SEG_0352 (ch4@0x61135858, 13p,1d) · SEG_0353 (ch4@0x61135d8c, 13p,1d) · SEG_0354 (ch4@0x611362c0, 13p,1d) · SEG_0355 (ch4@0x611367f4, 13p,1d) |
| 45 | LOFI Compress | 8 | dyn | SEG_0598 (ch4@0x6118ecdc, 8p,0d) · SEG_0599 (ch4@0x6118f270, 8p,0d) · SEG_0600 (ch4@0x6118f804, 8p,0d) · SEG_0601 (ch4@0x6118fd98, 8p,0d) · SEG_0602 (ch4@0x6119032c, 8p,0d) |
| 46 | Bit Crusher | 6 | misc | SEG_1301 (ch4@0x6124de28, 6p,0d) · SEG_1302 (ch4@0x6124e3c0, 6p,0d) · SEG_1303 (ch4@0x6124e958, 6p,0d) · SEG_1304 (ch4@0x6124eef0, 6p,0d) · SEG_1305 (ch4@0x6124f488, 6p,0d) |
| 47 | Pitch Shifter | 10 | pitch | SEG_0503 (ch4@0x611706f4, 10p,2d) · SEG_0504 (ch4@0x61170cb4, 10p,2d) · SEG_0505 (ch4@0x61171274, 10p,2d) · SEG_0506 (ch4@0x61171834, 10p,2d) · SEG_0507 (ch4@0x61171df4, 10p,2d) |
| 48 | 2Voice Pitch Shifter | 20 | pitch | SEG_0313 (ch4@0x61124024, 20p,4d) · SEG_0314 (ch4@0x6112471c, 20p,4d) · SEG_0315 (ch4@0x61124e14, 20p,4d) · SEG_0316 (ch4@0x6112550c, 20p,4d) · SEG_0317 (ch4@0x61125c04, 20p,4d) |
| 49 | Overdrive → Chorus | 9 | chain | SEG_0332 (ch4@0x6112db2c, 9p,6d) · SEG_0333 (ch4@0x6112e074, 9p,6d) · SEG_0334 (ch4@0x6112e5bc, 9p,6d) · SEG_0335 (ch4@0x6112eb04, 9p,6d) · SEG_0336 (ch4@0x6112f04c, 9p,6d) |
| 50 | Overdrive → Flanger | 10 | chain | SEG_0503 (ch4@0x611706f4, 10p,2d) · SEG_0504 (ch4@0x61170cb4, 10p,2d) · SEG_0505 (ch4@0x61171274, 10p,2d) · SEG_0506 (ch4@0x61171834, 10p,2d) · SEG_0507 (ch4@0x61171df4, 10p,2d) |
| 51 | Overdrive → Delay | 9 | chain | SEG_0332 (ch4@0x6112db2c, 9p,6d) · SEG_0333 (ch4@0x6112e074, 9p,6d) · SEG_0334 (ch4@0x6112e5bc, 9p,6d) · SEG_0335 (ch4@0x6112eb04, 9p,6d) · SEG_0336 (ch4@0x6112f04c, 9p,6d) |
| 52 | Distortion → Chorus | 9 | chain | SEG_0332 (ch4@0x6112db2c, 9p,6d) · SEG_0333 (ch4@0x6112e074, 9p,6d) · SEG_0334 (ch4@0x6112e5bc, 9p,6d) · SEG_0335 (ch4@0x6112eb04, 9p,6d) · SEG_0336 (ch4@0x6112f04c, 9p,6d) |
| 53 | Distortion → Flanger | 10 | chain | SEG_0503 (ch4@0x611706f4, 10p,2d) · SEG_0504 (ch4@0x61170cb4, 10p,2d) · SEG_0505 (ch4@0x61171274, 10p,2d) · SEG_0506 (ch4@0x61171834, 10p,2d) · SEG_0507 (ch4@0x61171df4, 10p,2d) |
| 54 | Distortion → Delay | 9 | chain | SEG_0332 (ch4@0x6112db2c, 9p,6d) · SEG_0333 (ch4@0x6112e074, 9p,6d) · SEG_0334 (ch4@0x6112e5bc, 9p,6d) · SEG_0335 (ch4@0x6112eb04, 9p,6d) · SEG_0336 (ch4@0x6112f04c, 9p,6d) |
| 55 | OD/DS → TouchWah | 16 | chain | SEG_0294 (ch4@0x6111afec, 17p,4d) · SEG_0295 (ch4@0x6111b654, 17p,4d) · SEG_0296 (ch4@0x6111bcbc, 17p,4d) · SEG_0297 (ch4@0x6111c324, 17p,4d) · SEG_0298 (ch4@0x6111c98c, 17p,4d) |
| 56 | OD/DS → AutoWah | 18 | chain | SEG_0294 (ch4@0x6111afec, 17p,4d) · SEG_0295 (ch4@0x6111b654, 17p,4d) · SEG_0296 (ch4@0x6111bcbc, 17p,4d) · SEG_0297 (ch4@0x6111c324, 17p,4d) · SEG_0298 (ch4@0x6111c98c, 17p,4d) |
| 57 | GtAmpSim → Chorus | 16 | chain | SEG_0294 (ch4@0x6111afec, 17p,4d) · SEG_0295 (ch4@0x6111b654, 17p,4d) · SEG_0296 (ch4@0x6111bcbc, 17p,4d) · SEG_0297 (ch4@0x6111c324, 17p,4d) · SEG_0298 (ch4@0x6111c98c, 17p,4d) |
| 58 | GtAmpSim → Flanger | 17 | chain | SEG_0294 (ch4@0x6111afec, 17p,4d) · SEG_0295 (ch4@0x6111b654, 17p,4d) · SEG_0296 (ch4@0x6111bcbc, 17p,4d) · SEG_0297 (ch4@0x6111c324, 17p,4d) · SEG_0298 (ch4@0x6111c98c, 17p,4d) |
| 59 | GtAmpSim → Phaser | 17 | chain | SEG_0294 (ch4@0x6111afec, 17p,4d) · SEG_0295 (ch4@0x6111b654, 17p,4d) · SEG_0296 (ch4@0x6111bcbc, 17p,4d) · SEG_0297 (ch4@0x6111c324, 17p,4d) · SEG_0298 (ch4@0x6111c98c, 17p,4d) |
| 60 | GtAmpSim → Delay | 16 | chain | SEG_0294 (ch4@0x6111afec, 17p,4d) · SEG_0295 (ch4@0x6111b654, 17p,4d) · SEG_0296 (ch4@0x6111bcbc, 17p,4d) · SEG_0297 (ch4@0x6111c324, 17p,4d) · SEG_0298 (ch4@0x6111c98c, 17p,4d) |
| 61 | EPAmpSim → Tremolo | 14 | chain | SEG_0351 (ch4@0x61135324, 13p,1d) · SEG_0352 (ch4@0x61135858, 13p,1d) · SEG_0353 (ch4@0x61135d8c, 13p,1d) · SEG_0354 (ch4@0x611362c0, 13p,1d) · SEG_0355 (ch4@0x611367f4, 13p,1d) |
| 62 | EPAmpSim → Chorus | 15 | chain | SEG_0294 (ch4@0x6111afec, 17p,4d) · SEG_0295 (ch4@0x6111b654, 17p,4d) · SEG_0296 (ch4@0x6111bcbc, 17p,4d) · SEG_0297 (ch4@0x6111c324, 17p,4d) · SEG_0298 (ch4@0x6111c98c, 17p,4d) |
| 63 | EPAmpSim → Flanger | 16 | chain | SEG_0294 (ch4@0x6111afec, 17p,4d) · SEG_0295 (ch4@0x6111b654, 17p,4d) · SEG_0296 (ch4@0x6111bcbc, 17p,4d) · SEG_0297 (ch4@0x6111c324, 17p,4d) · SEG_0298 (ch4@0x6111c98c, 17p,4d) |
| 64 | EPAmpSim → Phaser | 16 | chain | SEG_0294 (ch4@0x6111afec, 17p,4d) · SEG_0295 (ch4@0x6111b654, 17p,4d) · SEG_0296 (ch4@0x6111bcbc, 17p,4d) · SEG_0297 (ch4@0x6111c324, 17p,4d) · SEG_0298 (ch4@0x6111c98c, 17p,4d) |
| 65 | EPAmpSim → Delay | 16 | chain | SEG_0294 (ch4@0x6111afec, 17p,4d) · SEG_0295 (ch4@0x6111b654, 17p,4d) · SEG_0296 (ch4@0x6111bcbc, 17p,4d) · SEG_0297 (ch4@0x6111c324, 17p,4d) · SEG_0298 (ch4@0x6111c98c, 17p,4d) |
| 66 | Enhancer → Chorus | 9 | chain | SEG_0332 (ch4@0x6112db2c, 9p,6d) · SEG_0333 (ch4@0x6112e074, 9p,6d) · SEG_0334 (ch4@0x6112e5bc, 9p,6d) · SEG_0335 (ch4@0x6112eb04, 9p,6d) · SEG_0336 (ch4@0x6112f04c, 9p,6d) |
| 67 | Enhancer → Flanger | 10 | chain | SEG_0503 (ch4@0x611706f4, 10p,2d) · SEG_0504 (ch4@0x61170cb4, 10p,2d) · SEG_0505 (ch4@0x61171274, 10p,2d) · SEG_0506 (ch4@0x61171834, 10p,2d) · SEG_0507 (ch4@0x61171df4, 10p,2d) |
| 68 | Enhancer → Delay | 9 | chain | SEG_0332 (ch4@0x6112db2c, 9p,6d) · SEG_0333 (ch4@0x6112e074, 9p,6d) · SEG_0334 (ch4@0x6112e5bc, 9p,6d) · SEG_0335 (ch4@0x6112eb04, 9p,6d) · SEG_0336 (ch4@0x6112f04c, 9p,6d) |
| 69 | Chorus → Delay | 13 | chain | SEG_0351 (ch4@0x61135324, 13p,1d) · SEG_0352 (ch4@0x61135858, 13p,1d) · SEG_0353 (ch4@0x61135d8c, 13p,1d) · SEG_0354 (ch4@0x611362c0, 13p,1d) · SEG_0355 (ch4@0x611367f4, 13p,1d) |
| 70 | Flanger → Delay | 14 | chain | SEG_0351 (ch4@0x61135324, 13p,1d) · SEG_0352 (ch4@0x61135858, 13p,1d) · SEG_0353 (ch4@0x61135d8c, 13p,1d) · SEG_0354 (ch4@0x611362c0, 13p,1d) · SEG_0355 (ch4@0x611367f4, 13p,1d) |
| 71 | Chorus → Flanger | 14 | chain | SEG_0351 (ch4@0x61135324, 13p,1d) · SEG_0352 (ch4@0x61135858, 13p,1d) · SEG_0353 (ch4@0x61135d8c, 13p,1d) · SEG_0354 (ch4@0x611362c0, 13p,1d) · SEG_0355 (ch4@0x611367f4, 13p,1d) |
| 72 | CE-1 | 4 | mod | SEG_1456 (ch5@0x61282a90, 4p,57d) · SEG_1457 (ch5@0x6128426c, 4p,57d) · SEG_0064 (ch5@0x610dc2dc, 4p,6d) · SEG_1320 (ch4@0x612556b8, 4p,4d) · SEG_1321 (ch4@0x61255890, 4p,4d) |
| 73 | SBF-325 | 11 | filter | SEG_0560 (ch4@0x6117ff2c, 9p,0d) · SEG_0561 (ch4@0x6118052c, 9p,0d) · SEG_0562 (ch4@0x61180b2c, 9p,0d) · SEG_0563 (ch4@0x6118112c, 9p,0d) · SEG_0564 (ch4@0x6118172c, 9p,0d) |
| 74 | SDD-320 | 4 | delay | SEG_1456 (ch5@0x61282a90, 4p,57d) · SEG_1457 (ch5@0x6128426c, 4p,57d) · SEG_0064 (ch5@0x610dc2dc, 4p,6d) · SEG_1320 (ch4@0x612556b8, 4p,4d) · SEG_1321 (ch4@0x61255890, 4p,4d) |
| 75 | 2Tap Pan Delay | 13 | delay | SEG_0351 (ch4@0x61135324, 13p,1d) · SEG_0352 (ch4@0x61135858, 13p,1d) · SEG_0353 (ch4@0x61135d8c, 13p,1d) · SEG_0354 (ch4@0x611362c0, 13p,1d) · SEG_0355 (ch4@0x611367f4, 13p,1d) |
| 76 | Transient | 5 | dyn | SEG_0997 (ch4@0x61201b10, 5p,0d) · SEG_0998 (ch4@0x61201fd4, 5p,0d) · SEG_0999 (ch4@0x61202498, 5p,0d) · SEG_1000 (ch4@0x6120295c, 5p,0d) · SEG_1001 (ch4@0x61202e20, 5p,0d) |
| 77 | Mid-Side EQ | 30 | eq | SEG_0389 (ch4@0x61140be0, 38p,0d) · SEG_0390 (ch4@0x61141164, 38p,0d) · SEG_0391 (ch4@0x611416e8, 38p,0d) · SEG_0392 (ch4@0x61141c6c, 38p,0d) · SEG_0393 (ch4@0x611421f0, 38p,0d) |
| 78 | Mid-Side Compressor | 15 | dyn | SEG_0674 (ch4@0x611a5e4c, 15p,0d) · SEG_0675 (ch4@0x611a6174, 15p,0d) · SEG_0676 (ch4@0x611a649c, 15p,0d) · SEG_0677 (ch4@0x611a67c4, 15p,0d) · SEG_0678 (ch4@0x611a6aec, 15p,0d) |
| 79 | Tone Fattener | 3 | filter | SEG_1035 (ch4@0x6120d438, 3p,0d) · SEG_1036 (ch4@0x6120d920, 3p,0d) · SEG_1037 (ch4@0x6120de08, 3p,0d) · SEG_1038 (ch4@0x6120e2f0, 3p,0d) · SEG_1039 (ch4@0x6120e7d8, 3p,0d) |
| 80 | Mid-Side Delay | 23 | delay | SEG_0807 (ch4@0x611ca3c8, 23p,6d) · SEG_0808 (ch4@0x611ca830, 23p,6d) · SEG_0809 (ch4@0x611cac98, 23p,6d) · SEG_0810 (ch4@0x611cb100, 23p,6d) · SEG_0811 (ch4@0x611cb568, 23p,6d) |
| 81 | RD EPAmpSim | 13 | dist | SEG_0674 (ch4@0x611a5e4c, 15p,0d) · SEG_0675 (ch4@0x611a6174, 15p,0d) · SEG_0676 (ch4@0x611a649c, 15p,0d) · SEG_0677 (ch4@0x611a67c4, 15p,0d) · SEG_0678 (ch4@0x611a6aec, 15p,0d) |
| 82 | DJFX Looper | 4 | looper | SEG_1456 (ch5@0x61282a90, 4p,57d) · SEG_1457 (ch5@0x6128426c, 4p,57d) · SEG_0064 (ch5@0x610dc2dc, 4p,6d) · SEG_1320 (ch4@0x612556b8, 4p,4d) · SEG_1321 (ch4@0x61255890, 4p,4d) |
| 83 | BPM Looper | 8 | looper | SEG_1567 (ch5@0x612a7f34, 8p,65d) · SEG_0275 (ch4@0x61115a54, 8p,7d) · SEG_0276 (ch4@0x61115da0, 8p,7d) · SEG_0277 (ch4@0x611160ec, 8p,7d) · SEG_0278 (ch4@0x61116438, 8p,7d) |
| 84 | Saturator | 18 | dist | SEG_1054 (ch4@0x612146c4, 17p,0d) · SEG_1055 (ch4@0x61214ba8, 17p,0d) · SEG_1056 (ch4@0x6121508c, 17p,0d) · SEG_1057 (ch4@0x61215570, 17p,0d) · SEG_1058 (ch4@0x61215a54, 17p,0d) |
| 85 | Warm Saturator | 22 | dist | SEG_1130 (ch4@0x61227744, 21p,0d) · SEG_1131 (ch4@0x61227b18, 21p,0d) · SEG_1132 (ch4@0x61227eec, 21p,0d) · SEG_1133 (ch4@0x612282c0, 21p,0d) · SEG_1134 (ch4@0x61228694, 21p,0d) |
| 86 | Fuzz | 3 | dist | SEG_1035 (ch4@0x6120d438, 3p,0d) · SEG_1036 (ch4@0x6120d920, 3p,0d) · SEG_1037 (ch4@0x6120de08, 3p,0d) · SEG_1038 (ch4@0x6120e2f0, 3p,0d) · SEG_1039 (ch4@0x6120e7d8, 3p,0d) |
| 87 | JUNO-106 Chorus | 4 | mod | SEG_1456 (ch5@0x61282a90, 4p,57d) · SEG_1457 (ch5@0x6128426c, 4p,57d) · SEG_0064 (ch5@0x610dc2dc, 4p,6d) · SEG_1320 (ch4@0x612556b8, 4p,4d) · SEG_1321 (ch4@0x61255890, 4p,4d) |
| 88 | Multi Mode Filter | 6 | filter | SEG_1301 (ch4@0x6124de28, 6p,0d) · SEG_1302 (ch4@0x6124e3c0, 6p,0d) · SEG_1303 (ch4@0x6124e958, 6p,0d) · SEG_1304 (ch4@0x6124eef0, 6p,0d) · SEG_1305 (ch4@0x6124f488, 6p,0d) |
| 89 | HMS Distortion | 2 | dist | SEG_1035 (ch4@0x6120d438, 3p,0d) · SEG_1036 (ch4@0x6120d920, 3p,0d) · SEG_1037 (ch4@0x6120de08, 3p,0d) · SEG_1038 (ch4@0x6120e2f0, 3p,0d) · SEG_1039 (ch4@0x6120e7d8, 3p,0d) |
| 90 | Phaser 100 | 11 | phaser | SEG_0465 (ch4@0x6115c2f8, 11p,7d) · SEG_0466 (ch4@0x6115c8e8, 11p,7d) · SEG_0467 (ch4@0x6115ced8, 11p,7d) · SEG_0468 (ch4@0x6115d4c8, 11p,7d) · SEG_0469 (ch4@0x6115dab8, 11p,7d) |

## Lift loop (2026-12-09, G9.3 stage-2 gate)

**Rig:** `tools/lift_verify.py` — compiled word stream (s1cc/dspsched/asm
output) → decoded `LIFT<seg>` op-table kernel → cargo replay vs every
family golden. Selftest: SEG_1054 vendor words reproduce their own golden
(1 passed). **Param-sensitivity law (VERIFIED):** the constant-baked
1054 words FAIL 17 of 18 sibling goldens (one sibling output is
bit-identical) — a family lift must be parameterized, copying is caught.

**First lift target = type 32 Guitar Amp Simulator** (VERIFIED-STRUCTURAL,
19 segments × 626 words, 80 instructions: 106 A / 31 B / 33 M / 68 Ld /
36 St / 17 Xflag / 17 conds). **Parameterization law (VERIFIED,
`kernels/lift32_contract.json`):** across the 19 segments exactly 104 of
626 word positions vary, and ALL are bank-address references in 3 linear
window families — 20 param-window refs (bank 6, stride 0x14 from 0xc1f4:
17 params + 3), 78 state-window refs (bank 0, stride 0x64 from 0x0080:
100 words/instance), 6 bank-1 refs (0x2030+, stride 4) — **zero varying
scalar immediates**: the engine program is identical per slot, only the
slot-local window bases are baked. The lift contract: one idiomatic
kernel, window bases as per-instance literals, replay must hit all 19
goldens bit-exact. Open engineering risk: s1cc/dspsched capacity for an
80-instruction multi-unit program (untested at this size).

**Ladder status (2026-12-09):** rungs 0-2 DONE (contract selftest 19/19,
vendor reschedule 19/19 bit-exact, capacity pre-flight at 80-insn scale).
Rung 3's build glue is in: per-instance window bases, the 4/6 packing
law, `--no-fold-branches` and the hex word-file output, driven by

    python3 tools/lift32_gtr_amp.py --walls        # construct/wall inventory
    python3 tools/lift32_gtr_amp.py --rawcells     # state-window cells: names and words to carry
    python3 tools/lift32_gtr_amp.py --smoke        # glue selftest (window law on a listing)
    python3 tools/lift32_gtr_amp.py --accept       # compile 19 + replay 19 + remove

Authoring was stopped at three measured walls (recorded with their
retirement in `tasks-gap/task_G9_3.md`): **Wall 3 retired by rung 3a**
(mc-1r1 `1eb471d`: the replay grew an output-only acceptance mode,
`replay_outputs`, mode chosen by the golden's columns; the 1,521 pinned
replays and the default law are untouched); **Wall 1 retired by rung 3b**
(reveng `e3cfcbb`: `s1cc lower --raw-state LIST` keeps the window cells
as RAW grid words — scale 1, offset 0, bare bit-exact ld/st transfers,
band-normalised loads so the RAW ±512 saturation never bites; the glue
passes `raw_states=("S",)` per kernel, and `--walls` now measures 0
scale walls on the state window (20 cells, max word 666.5062411112533:
raw-legal) — the 3 param-window scale-law cells remain, they are a
separate law). **Wall 2 stays open**: 11 vendor instructions carry
undecoded classes (0x0440/0x0320/0x00d0), the probe-and-encode work of
rungs 3c/3d (the Thru E-cell `0a02 8e93` goes on the G8.3 probe agenda
as measured, semantics unassumed). **3c status 2026-12-10:
probe-gated** — the E-cell write law is UNFITTED (11/12 wholesale
divergence vs the model); the targeted battery is probes-v3 input #7
(`docs/BENCH.md`). The glue is self-tested: `--smoke`
compiles a raw-cell kernel per instance and checks the window law on the
scheduled listing (PASS).

## Open items

1. Slot binding probe (G8.3): assign one type per family, trace
   ProgListPkt chan/adrs → slot number → KPROG; converts candidates to
   VERIFIED rows.
2. Voice-kernel classes (ZENOCore voice DSP: OSC/filter/AMP/envelope per
   the voice strings zone `0x612C_xxxx`) are in the 185 no-delay programs;
   voice-side mapping rides the same probe law.
3. Reverb buses (`Rev Delay Feedback` strings) sit in the delay class;
   MFX-type 37 family rows are candidates for shared reverb kernels.
4. E-cell semantic census (2026-12-11, offline): `docs/kernels/e_cell_census.json`
   tags the corpus-named E-band features; every `open` cell carries its
   named probe-v5 discriminator (summary section `d_probe_v5_candidates`) —
   the v5 design session picks from that list; the E-band write law itself
   is FIT session 4's (overlay only here, no re-fit). FIT-4 offline result:
    probe4 #5 unitB shows the register-lane-5 constant `0xc02cc000` =
    −Q16(2.7) in 84 unit-view reads — register lane 5 IS the E-bank RAM
    view (unit view + config state, census-binding); the WRITABILITY law
    and the config-vs-drop correlation need an E-bank write journal →
    probes-v5 named item 3.

## FIT session 4 (2026-12-11, offline, probe4 mining)

**Certification-path closure (VERDICT):** certification hunting on the
layout-DB path is **CLOSED as a strategy**: probe4 certified **0/305**
coverage-tail forms (battery #6) and **0/117** 0x3b0 len5/len7 forms
(#3), and the thin-27 control stratum diverges **27/27** (BENCH trip-4
evidence). No mask candidate survives; the promoted 0x3b0/len6 anchor
itself diverges at the v4 endpoints. isa.json promotion stays reserved
for emergent 12/12 laws through the full protocol (census 1,561/1,561
byte-identical, partition exit 0, collisions clean, per-length grammar)
— none emerged this session. The productive route for the layout
families is the named probes-v5 list (BENCH "FIT session 4 results").

**Laws recorded (no core change, no golden moves):** the window-store
broadcast law (`tools/probe4_shadow_fit.py` → `probe4_shadow_verdicts.json`:
window words 4..7 = `quantize(2nd-from-last window WRITE)` broadcast on
window readbacks; 150 rows fixed, 0 broken, 8 sets IEEE-12/12), the
STORE-RESULT law extended to the window lane (#3 win 1,332/1,356), and
register lane 5 = E-bank RAM view; refuted baselines RECORDED (register-
lane NO-SHADOW, layout-DB A-letter writes at lane 1 [1,058/1,173 device-
zero], newton pair-write flip, 0x1f split-law certification). The probe2c
replay harness reproduces the pinned 16,312-IEEE-diff baseline exactly;
the shadow law is out of the v2 corpus domain (0 rows fire) — residual
stays 16,312. Full detail: BENCH "FIT session 4 results".

## FIT session 5 (2026-12-11, offline, probe5 corpus)

**Flagship (v5-3, E-bank writability) — FITTED as kernel evidence**: E-window
stores (0x8E20/0x8E40/0x8E93) are **word-invisible** at the SAFE window
0xE930-37 — 24/24 reads both boots, all 10 sets (`invisible_24`), group A
(E930-33) zero 24/24 under ALL forms, group B (E934-37) = seed grid word
(the probe4 mirror reading REFINED: A zero, B seed word). The Thru canary
store `0a02 8e93` is word-invisible on rig (S0/S1 24/24; 0/12 land at S2) —
the probe side of rung 3c is CLOSED (`docs/kernels/probe5_v53_lawfit.json`).

**Model-pair growth — TRIPWIRE REJECTION (reverted, recorded)**: adding the
store-path drop law (0x2020-22, 0x623c, 0x66bf, 0x8E20/40/93/EE0, bank lane
0xA000-0xBFFF, every store site in `dsp-model/src/program.rs`) regressed the
blessed program goldens segs 49-58 (10 failed / 1,575): vendor XB5 indexed
stores land in the drop range and the goldens DEPEND on them. The drop law
is **kernel-conditional** (rig store-path semantics, not model memory);
model growth CLOSED on this evidence, the model stays at the blessed state.

**Battery verdicts vs the frozen design (§2.1-2.7)**: v5-1 falsifier
CONFIRMED (0 landing rows; write landing not observable on this transport);
v5-2 pos map COMPLETE (pos1 = `34cc0000` 12/12 all arms = sentinel-landing
word; pos0/2/3 scattered residue); v5-5 fit of record = the trip-5 BENCH
fit, row scoring vs the model enc IEEE 68/72, RAW full 55/72 (RAW lane
truncates the mantissa to 20 bits vs `raw_encode` — recorded open);
v5-6 per-N tail CONFIRMED (n2/n3 = E[-1], n4 = E[-2], n5 = E[-3], all
12/12; n1 indeterminate — sentinel-0 word carries no index); v5-7
hypothesis (2) CONFIRMED at lane resolution (iomd_6020 moved 6/6, tap
lanes 9/66, 51 quiet; the armed state is readable IOMD state, armed set =
FORMS). Tail replay vs probe2c: baseline 16,312 REPRODUCED, every
window-tail law NULL (probe2c reads are register-lane only).
Records: `docs/kernels/probe5_lawfit.json`, `probe5_tail_replay.json`,
census overlay in `e_cell_census.json` (+ notes amendment). No promotions
(FIT-4 closure stands). Full detail: BENCH "FIT session 5".

## Wave A tone-engine census (2026-12-08, G9.3 step-1 pass)

Full-catalog decode with the ISA oracle (all 301 images through
`roland-plugout-reveng/asm/disasm.py`), classified by bank-window
semantics (Vol. II ch.6 §7.1: 0=ring, 1=mailbox `22NN`, 2=delay `4NNN`,
3=IOMD `6NNN`, 4=MXM `8NNN`, 5=ARM/LUT `ANNN`, 6=params `CNNN`,
7=hw counters `ENNN`). Data: `kernels/wavea_sig.json` (per-program
signatures); listings: `kernels/listings/K001.lst, K007.lst, K014.lst,
K114.lst, K146.lst`. Status tags as above.

Classification (VERIFIED — machine counts over the decode):

| class | programs | reading |
| :-- | :-: | :-- |
| NOP pad (1 instr) | 37 | loader fill slots (NOP law, SURVEY-1 §9.1) |
| delay + phase | 98 | modulated-delay FX cores (waves C/D) — e.g. K114: allpass resonators (poles `0.998047/−0.998047`, `0.996094`), 7 taps `40B4+`, `1/√2` M/S junction, clamped-phase LFO over mailbox `2040–2043` (listing) |
| phase + params (no delay) | 83 | **oscillators / tone** (wave A, K14) — incl. EQ-family K041/K043 (10p) with `ph_clamp`×18 band limiters |
| params only, no phase | 36 | filters (K15), envelopes (K16), relays |
| delay, no phase | 18 | fixed-delay/EQ types |
| hw-counter, 0 params | 7 | system routing (K001–004 thru family, listing K001: counter-gated copies, mod-511 ring) |
| mailbox (`22NN`) | 2 | **K009/K010 = mod matrix** (sole users; 43/51 param rows, K18) |
| MXM (`8NNN`) | 1 | **K007 = master/MXM stage** (sole writer; DECOMPILED, K19/K20) |
| note-zone readers (`A030–A06F`) | 5 | K007, K014 + **K146/K147/K187 = strike-resonator drums** (K21; K146: `ph_add` pitch `16.0157`, strike `ph_clamp`, resonator poles, tap `4034`) |
| other | 19 | misc |

Tone-synthesis law (VERIFIED): **zero `ldb5*`/`ldidx` LUT transfers in the
whole catalog** — the engine is table-free piecewise-polynomial synthesis:
phase unit (`ph_add/ph_wrap/ph_mod2`), geometry (`ph_tri` = triangle,
`ph_clamp` = saturation/PW/SuperSAW stack), sine by `ymacd` Horner chains
(SDK sample constants 1/6, 1/2, 1 = Taylor sine). Envelopes are software
ramps (`cmp/setflags/cond` + `addxy`), not the ENV block (no `ldb5`, no
ENV-window API users). This retires Open item 2's open question: the
voice-kernel pool is the 83+36 no-delay set, role-bound by stubs
`tasks-gap/kernels/K14_osc.md … K21_vamod.md` (candidates HYPOTHESIS,
slot binding = the same G8.3 probe).

## Per-kernel notes (wave A, pass 2, 2026-12-08)

Decompile-to-note pass over 35 kernel listings: **`kernels/NOTES-waveA.md`**
(unit law, RAW number format, per-kernel algorithms + constants; listings
under `kernels/listings/`). Headline results: K098 = 8-channel LFO bank
(VERIFIED); K264–266 = PWL-parabola modulator shapers publishing to
mailbox `2044–2047` (VERIFIED); K111–113 = stereo 4-stage biquad cascade
(SVF anchor, VERIFIED); K019/020/021/179–181 reclassified as lossy
resonator cascades = reverb/chorus comb (resonator constant family
`0.998047/0.996094/0.99997`); K094–097 = chorus allpass networks
(envelope hypothesis RETRACTED); K060–064/106–109 = shared
log2/exp/atanh math services (atanh series coefficients 2/3, 2/5, 2/7
VERIFIED); tone amp-envelope = open question (no ramp kernel; binding =
G8.3 probe).

## Port harness (G9.3 step-2 foundation, 2026-12-08)

**Reference-model law (pinned 2026-12-09).** All goldens come from the
reference model: the C core (`roland-plugout-reveng/examples/from_scratch/
emu/dspcore.{h,c}`, driven as `dspref.Machine`) — a **reverse-engineered
model of the vendor DSP interpreter, validated by measurement against BMC
silicon**, not vendor source. Its scope is the ISA footprint of the
specific Roland firmware it was tested against — precisely the domain our
kernel ports live in. Knowledge enters it only by that same route:
probe → fit → check. **Additions are on equal footing with everything
already there**; a class's provenance *is* its probe record
(`g9_5_probes.json`) + isa.json status. Where the model refuses
(`dsp_check != 0`), that is a TODO for the device session, not a wall:
measure on BMC, extend `dspcore.h`, goldens follow — the worked example
is the newton-r7 refusal (`dspcore.c:116`), measured INERT on MC-101
silicon (12-seed d7 + d6-control probes) and retired 2026-12-10 (reveng
`4ebe22e`), which unblocked the SEG 712–730 ports. Phrases like
"blessed core" mean exactly this and nothing more.

`dsp-model/` = host-tested crate: a bit-exact Rust model of the DSP
arithmetic (RAW format, quant grid, and 14 unit ops) validated against
**28,000 golden vectors** generated through the reference model's
single-instruction harness (`test_core.one_instruction` = full chain
sample on a one-instruction program; silicon-validated core). Regenerate:
`python3 tools/gen_golden.py dsp-model/golden 2000` (needs
`roland-plugout-reveng/examples/from_scratch/emu`). Wired into `make test`.

Laws pinned by golden probing (VERIFIED, beyond the doc texts):

- Registers re-quantize after **every** instruction (`dspcore.c:83`):
  state words are canonical smallest-exponent encodings; the golden
  comparison compares canonical words, model pass-throughs round-trip.
- **MAC operand mapping** (probe, not doc text): `mac_p1 D,X,Y,W` =
  rD = rX·Y + W; `mac_p1p2 D,X,Y,Z,C,W` = rD = rX·Y + rZ·C + W.
  MAC is exact-integer in the core (`mac_exact`) and applies **no**
  mod-512 (results ≥512 kept unquantized) — the A unit's
  copysign(fmod(|v|,512)) is A-unit-only.
- **B-unit op pairs share a slot; bit 3 of the Y field selects the
  second op** (listed as `-rY` in program listings): ph_add/ph_sub,
  ph_abs/ph_clamp, ph_wrap/ph_tri, ph_mod2/ph_neg. `ph_tri(y) =
  1−2|wrap(−y−1.5)|` confirmed coefficient-for-coefficient.
- A-unit overflow band covered by dedicated near-full-scale vectors
  (mod-512 law); B/MAC vectors use |v|-bounded bands because their
  large results are not RAW-encodable.

Model scope v1: registers only (flags/pending = next increment),
single-instruction semantics; whole-program (multi-slot class)
goldens = step-2 exit item.

### Program-level port harness (2026-12-08, re-keyed 2026-12-09)

Whole vendor programs now port and validate the same way. Method:
`tools/gen_prog_kernel.py` transcribes a segment mechanically
(`dspcomp.decode_program` → a Rust op table, `dsp-model/kernels/segNNNN.rs`);
`dsp-model/src/program.rs` is a program interpreter that mirrors the C core
unit-for-unit (`a_op`/`mac`/`mac_exact`/`quant_ref`/`exec_insn` incl. cond
skip, intra-instruction parallel staging, per-instruction re-quantization,
flags-pending, K_J/XTAP/`0x001F`); `tools/gen_prog_golden.py` produces the
golden through the reference core (`dspref.Machine`, flat-memory full-program
simulator) — read-only addrs seeded on the RAW grid, audio i\*, state s\*,
outputs o\*, flags and hidden h4–7 recorded in the CSV (t = −1 seed row).
Goldens in `dsp-model/golden/`, replayed bit-exact by
`dsp-model/tests/program.rs` (`make test`).

Ports are keyed by **loader segment id** (`SEG_NNNN`, from the
`ProgListPkt`/`ProgListEnt` tables in `programs.json`) — the retired
`KPROG_NNN` 301-window numbering indexed the old catalog by position and
is superseded (walk bug, task_G9_5.md 2026-12-09).

Aligned segment ports (bit-exact, 64 samples, in `make test`):
**SEG 675** (chan DSP4; = the K111 SVF biquad stream, 73 insns),
**SEG 590** (chorus family, 58 insns), **SEG 559** (exercises HID +
XFLAG dynamic flags + conditional skips, 80 insns). Slice-era
interpreter-fidelity vectors (`golden_kNNN`, 8 streams from the retired
catalog, incl. K113/K114/K063/K090/K019/K094/K092/K111) remain green —
they validate unit semantics bit-exactly against the C core, but are **not
proven to be whole vendor programs** (mid-program slices). Wave-A family
identifications from the slice era (e.g. "K113 = SVF") are HYPOTHESIS
until re-derived on aligned segments.
Interpreter scope: A (incl. newton), MAC, B (`b_op` full: SFU, phase
pairs, bit ops, shifts, min/max, divseed), HID, XFLAG (Res → rv/rz →
flag_bits), skip conds, K_J, XTAP, X28/XB5 indexed transfers
(`dspcore.h` K_X28/K_XB5, hidden-register page addressing), `0x001F`;
NaN/∞ law: every NaN canonicalizes to `+qNaN` in `quant`, `pymod`
follows C's quieting, A-unit mod-512 keeps `fmod(±∞,512) = NaN`.
Catalog portability (VERIFIED, `dsp-model/kernels/portability.json`):
**1,567/1,567** segments (126,145 insns) decode **syntactically** via the
120 inferred templates + `0x001F` fix; `dsp_check == 0` on 95.00%.
**Syntax ≠ semantics**: B1 v2 adjudicated all 77 slot classes
(slot-domain records only, BENCH.md); the probes-v3 program-context
campaign ran FULL 8,496/8,496 on the bench (trip #3,
`docs/kernels/probe3_journal.jsonl` + `probe3_campaign_report.json`,
pre-registered expectations in `probes_v3_design.md` §2) — **fit
pending**: 849/879 probe sets mismatch the model (~91% of battery
rows unmodeled, concentrated in #9/#10 program-context behavior; the
layout-DB "most variants match" prediction is REFUTED wholesale) —
that corpus is the G9.5 semantics-tail fit input (data-quality
guidance in BENCH.md trip-3 section). Segments that lean on unprobed
classes carry a probe-pending caveat until that tail closes. The
**asm table is listing-only**; `dspcomp.decode_program` (the core decoder)
is the portability oracle. E-band probe coverage: the per-cell
semantic census (`tools/e_cell_census.py` →
`docs/kernels/e_cell_census.json`, 2026-12-11, offline) inventories
bank-7 / 0x8Exx-latch-band / tap()-EDM cells with a probe-v5
candidate list per unresolved cell; the probe4 battery-#2 silicon
overlay rides it un-fitted (FIT session 4 owns the writability law).

Mass-port board (2026-12-09, `tools/port_segments.py`; per-segment detail
in `docs/kernels/port_report.json`):

| catalog | status |
|---|---|
| **1,560 / 1,567 (99.6%)** | ported, **bit-exact** vs `dspref.Machine` goldens (64 samples), in `make test` |
| 0 | **probe-bound: retired 2026-12-10** — SEG 49–58, 237–255, 890 (the 30-segment cluster) ported 30/30 after two mirror laws brought `program.rs` up to `dspcore.h`: the flat rd/wr **range law** (indexed load at an out-of-range address reads `0.0`, store dropped — `dspcore.h:228/:264`, K_XB5 passes the address ungarded) and the **`tap()` flat law** (edm null on the rig: three `0.0` writes at `0x4000 + dest`, dest from `hidden[5]`, hidden[5] NOT updated — `dspcore.h:580`, superseding the slice-era interpolated-ring reading). Both laws already lived in the C core, so no golden moved: the 28k-vector suite + all 1,545 prior replays stayed bit-exact (1,575 total). Listing-status only elsewhere: SEG 49–58 carry the `0x3b0`/len6 asm-table gap, SEG 890 eight asm-table gaps |
| 0 | golden-fail = model-gap: **retired 2026-12-10** — SEG 712–730 (the newton `d=7` units) ported 19/19 after the BMC 12-seed probes measured the register-form newton INERT and `dspcore.h:323` retired the refusal (reveng `4ebe22e`); listing note: all 19 carry one asm-table gap, class `0x080`/len2 (`0a02 fe81`, core-decoded, disasm keeps raw) — census residue, golden unaffected |
| 7 | deferred: `0x001F`-terminated streams (golden walker split law, probe-bound G8.3) |
| 6 | (within ported) data-only segments (1461–1471 odd, 223 words, **zero instructions**): nothing to execute, port is the passthrough |

Text round-trip census (`tools/roundtrip_census.py`,
`docs/kernels/roundtrip_census.json`): disasm → `Assembler`
(`allow_inferred=True`) re-encodes **1,561/1,561** instruction-bearing
segments **byte-identical** (value/length/rejection/decode-gap 0).
**1,327** of them (105,622 insns) list part of their content as
`.class`/`raw` pass-through (no mnemonic syntax for the class); the
assembler replays those verbatim, so they remain byte-identical —
syntax coverage, not round-trip failure. Per-instruction listing
status: **exact 64,406 · measured 36,123 · fitted 0 · inferred
15,892 · raw 4,581 = 121,002** listing insns (out[]-dest campaign
2026-12-12: 456 lines of MAC-destination `register-out-of-range
r8..r15` — the MAC `d` field is the PRODUCT BUS, core `out[d & 7]`
with `d >= 8` = result/2, documented exact (`core_architecture.md`
5.4, 20 forms x 1536 cases 2026-10-29; guard `op1 >= 4` = P2) —
`tools/gen_mac_half.py` generates the half-variants (`mac_*h`, D
operand with `add: 8`, the sum8/min convention), and the `ldb5d`
bank-5 table number `N = mode & 7` (instruction_set_reference.md,
exact) becomes an operand; **458 lines escaped raw** — 382 raw →
inferred at promoted classes, 76 raw → measured at measured classes
as rig-swept FORMS (new partition clause, self-tested: swept-form
transitions need table-validated measured/exact evidence; the 0x3b0
fit-audit fixture stays protected). The type case `0x446/len14` —
earlier called a field-model gap — was exactly this: pattern
matches, `mac_p1p2wp2c0yh r1` decodes, gate passes; Raw-class grammar campaign 2026-12-12: `tools/fit_raw_layouts.py` fitted 90 pure-raw
classes / 158 (class,len) variants, promoted 8 new + refreshed 118 at
their raw lengths, **28 lines raw → inferred** (gates: asm suite 95
green, partition 0 violations, collisions clean, census 1,561/1,561
byte-identical, goldens untouched); `0x4a8` len11/13 EXCLUDED as
residue — its fitted pattern overlays the 0x440 decode set (228
baseline lines ambiguous, resched suite failure — the recorded
multiset-overlay law at work); the fitted-but-still-raw 1,889 lines
were NOT a pattern gap: the cause-level probe below (same day) found
word-form syntax — the MAC product-bus destinations and the `ldb5d`
table nibble — and the out[]-dest campaign cleared 458 lines. **Raw
cause taxonomy (2026-12-12 snapshot, `tools/tail_taxonomy.py` →
`docs/kernels/raw_tail_taxonomy.json`): all 5,039 raw lines then
standing probed
through the listing's own decode+reassembly gate, cause per line —
2,991 unit-form-gap (body word has no form: T-letters 1,513, B 1,021,
M 254, A ~71; top combos 0x1f0/5 361, 0x50/1 289, 0x140/7 152);
658 imm-past-instruction (spec 4.4: an immediate reads past the last
word — the listing refuses to print what it cannot re-encode);
456 out[]-dest (`register-out-of-range r8..r15`: the MAC/a_op
destination field is the PRODUCT BUS — core `out[d & 7]` with bit3 =
half-scale, dspcore.h mac/a_op; the grammar has no syntax for d>=8);
263 field-model-gap (assembles to different words: bits outside field
coverage); 199 slot-double-claim (two T words name one slot word —
streams run in the goldens, so the listing's claim law is too strict);
195 class-entry-missing (no class holds the unit multiset);
173 length-not-in-layout (residue-excluded lengths); ~104 misc
(ldb5d operand range 57 — cleared same day, slot-outside-array,
slot-count jump). The earlier 3-bucket decomposition (above) bucketed
by table provenance; this is the cause-level map the campaigns work
from; post-out[]-dest tail: 4,581 lines (unit-form-gap 2,991,
imm-past-instruction 658, field-model-gap 263, slot-double-claim 199,
class-entry-missing 195, length-not-in-layout 173, misc ~100). (Earlier fit-session promotions
2026-12-10: bic `fitted → measured` 1,262 + 19 inferred floor,
`mac_p1c1` status `measured` with 0 corpus lines, `0x3b0` **per-length**
status `measured` at len6 (probe3 `10/0x3b0/len6` 12/12 IEEE+RAW; len5
4/12 + len7 1/12 transfer refutations recorded, probes-v4 #10b) —
**31** len6 lines `inferred → measured` (SEG 42, 49–58), the 102
len5/len7 lines of that class UNTOUCHED; per-length grammar +
line-by-line verification in the paragraph below); the catalog's loader
size-bound count (126,145) exceeds it by 5,143 across **18** segments
where the stream-split walk stops at a zero-length header before the
size bound (dominated by SEG 3: 4,813 catalog insns, walk stops after
2 — the `0x001F`-family probe-bound tail). The 2026-12-09 promotion
(mask paragraph below) moved **raw → inferred 3,332 insns** on promoted
classes and gave 21 segments (1035–1053, 1456–1457) mnemonic syntax —
no-syntax 1,403 → 1,382; byte-identity and all other status counts
unchanged.
Generative round-trip (mnemonic syntax per class) remains PARTIAL by
isa.json policy: 99 classes emit (exact 40 + measured 59 — bic and
mac_p1c1 promoted 2026-12-10), MAC 30 inferred need `allow_inferred`,
the 126 mask-promoted G9.5 classes (8 more from the 2026-12-12
raw-class campaign) list units with an inferred honesty
floor (bic → measured); XB5 has no syntax.

### P6-NOP-CONT law fit — RECORDED, stream law REFUTED (2026-12-12, offline, `tools/fit_nopcont_law.py` → `docs/kernels/nopcont_lawfit.json`)

The proposed NOP-CONT walk law (`0x0000` header = 1-word NOP, walk
continues; `0x001F` = 1-word barrier; partial final unit = not an
instruction) was fitted over the 14 segments with post-stop tails
(21,093 catalog words, dominated by SEG 3's 19,490):

* **Core-consistency fit = 12/12 x 14** (runs on `dspref.Machine`,
  outputs finite; the same rig-decodability oracle golden generation
  uses). Grammar fact: the core decodes **all 4,813** SEG 3 NOP-CONT
  units, **including the 1,586 class/len combos ABSENT from the ledger**
  (consistency: decoder-legality, per the separation law).
* **Stream-semantics verdict = REFUTED.** The rig evidence already
  exists and says STOP: probes-v4 #4 "the zlen model-CONTINUES baseline
  REFUTED at pos0/2/3 (6 sets mismatch)"; probes-v3 #11 "pos0/2 STOP,
  pos1 CONTINUE"; the loader zero-length-header stop is a VERIFIED walk
  law (probes-v3 #11 design). The C core cannot arbitrate (it takes
  explicit unit starts and has no zero-length semantics), so the 12/12
  core fit is consistency, not understanding. The 5,143 size-bound words
  stay post-stop data/padding (never executed); the 18-segment 5,143
  unannotated bucket is **retained**, P6-NOP-CONT needs no new probe
  (closed on existing rig data); the 7 `0x001F`-deferred segments stay
  deferred.
* **`0x001F` is context-ambiguous (measured, 2026-12-12):** the exact
  word `0x001F` at an instruction start is a REAL 31-word class-0
  instruction in ~470 segments (their blessed goldens prove core
  execution), and a 31-word core-REFUSED unit at insn 1 of SEG 1/2/3
  (0/12 seeds, all seeds refuse). A blanket 1-word split rewrites 492
  goldens — recorded as the refutation basis for the naive fix. The
  split law for the 7 deferred segments remains the named probes-v4
  gap #11b.

### Canonical coverage metrics (2026-12-11, user-directed, binding on summaries)

**Consistency–understanding separation law (2026-12-11, third
overclaim of one session, binding):** consistency results may never be
phrased as understanding/fidelity evidence. Captured phrasings (all
same species): "coexistence understood" (goldens are model-generated =
tautology); "95.8% of words" off the 121,002 denominator (drops the
hardest 5,143); "observed type set closed by clean-walk + byte-identity"
(the checks certify length-model consistency + encoding inverse, not
class assignment). Understanding/fidelity requires EXTERNAL evidence:
vendor checksum, hardware probes, vendor-machine arbitration. Test for
any summary sentence: if the check's data comes from our own artifacts
(model, listing, walker), it is consistency; phrase it as consistency.

**Goal law (2026-12-12, user-directed, binding).** The goal is
UNDERSTANDING of the ISA and its semantics; the ISA must be as complete
as possible; every gap in understanding is DOCUMENTED and PROBE-QUEUED
(`docs/kernels/ISA-GAPS.md`, regenerated by `tools/gap_register.py`).
The round-trip (1,561/1,561 byte-identical) is a HYGIENE CHECK that the
encoding story is not lying to itself — it is not the goal, and
"mnemonics %" is a transcription number, never an understanding claim.
Quarantine law: variants whose claim rests on model-consistency only
(campaign additions) carry a `quarantine` tag in `asm/isa.json`; they
transcribe (the listing prints them) but NO ground-truth consumer decodes
with them: the golden harness loads `isa.Table.load(quarantine="off")`.
Proof of necessity: the committed goldens consumed a committed campaign
claim (`ldb5ds` store references entered harness monitoring/seed sets;
487 golden CSVs moved when regenerated evidence-only — SURVEY-1 section
13). Canonical golden state = quarantine-off regeneration.

**Denominator law.** Understanding/coverage claims use the FULL catalog
count **126,145**, never the listing count 121,002 (which silently drops
the 5,143 size-count-only instructions in 18 stream-format segments —
the hardest to express). The honest three-bucket ledger (2026-12-12,
unit-form campaign, full-transcription grammar): reconstructed from
printed mnemonics **123,552 = 97.9%** — a TRANSCRIPTION number: 2,313 of
those lines ride quarantined claims (goal law above) and 76 measured
floors are quarantined-variant floors; byte-copied (recognized, no
mnemonic) **2,593 = 2.1%**; counted by size only, never annotated
**5,143 = 4.1%**. The UNDERSTANDING ledger is the evidence-only grammar
(census `status_instructions_quarantine_off`): exact 64,406 (51.1%) +
measured 36,047 (28.6%) = **100,453 = 79.6% evidence-backed**; inferred
15,567 (12.3%); raw **4,982 = 3.95%** — the documented gap surface,
enumerated cause-by-cause in `docs/kernels/ISA-GAPS.md`. Round-trip
stays 126,145/126,145 byte-identical (hygiene gate only).

**Lossless-archive phrasing law.** "1,561/1,561 byte-identical" is an
archive-fidelity + encoding-inverse claim, NOT understanding: 1,231 of
the 1,561 segments (78.9%, 2026-12-12 unit-form campaign; was
1,327/85.0%) contain copy content (byte-copy words survive
reassembly trivially); only **330 segments reassemble entirely from
mnemonics** (under the FULL grammar; under the evidence-only grammar the
raw-line segment set is larger, `ISA-GAPS.md`). The semantic pillar is separate: 1,560/1,567 segments
EXECUTE to expected outputs (execution cannot be faked by copying).

**Type law (occurrence counts flatter).** Occurrence-weighted 83%
(exact+measured of listing lines) rides on high-frequency variants of a
few big classes (top-10 classes = 47.1% of all occurrences). Per
OBSERVED class word (258 classes in the listing, census
`status_by_class_len`, computed 2026-12-11): fully exact 5 + fully
measured 37 = **42 classes (16.3%) fully certified**; 12 mixed-status
(4.7%); 39 all-inferred (15.1%); 165 (64%) contain raw lines. The real
remaining work is the variant tail INSIDE common classes, not a small
long tail: 22 classes have ≤5 samples (40 occurrences) — those thin
single-sample classes are also the compensating-length-error window
(misclassification risk in the count).

**Non-linearity law.** Percent coverage does NOT extrapolate to
round-trip distance: the tail is cost-superlinear, evidenced by every
tail family to date requiring a grammar/tool change (mask classes
2026-12-09; per-length status 2026-12-10; `0x6d4` grammar open; stream
listing support open), and the probe campaigns' thin-27 diverging 27/27.
**Unknown-unknowns (classification-correctness bound, 2026-12-11
amended).** Every word carries a label, so the observed set is closed
TRIVIALLY — the real claim "observed type set = firmware's type set" is
exactly "classification has zero misclassifications," and a true unknown
opcode mislabeled as class X hides INSIDE an observed class. Closure is
therefore bounded by classification correctness, NOT proven by the
consistency checks: clean walks certify length-model consistency (holes:
single-sample compensating lengths; embedded data walking clean as
phantom instructions); byte-identity certifies the encoding inverse on
printed text, never class assignment (a misclassified word reassembles
perfectly as its mislabel). **The round-trip metric is
classification-invariant: it reproduces our own reading and can NEVER
detect misclassification.** Clean walk + vendor checksum (95%) +
byte-identity + execution-to-expected-output are mutually reinforcing
consistency evidence that makes systematic misclassification unlikely;
the residual windows are named: 22 single-sample classes, the 5% not
checksummed, the stream regions. Closure evidence for the type set =
the same open items as for semantics: vendor checksum on the 5%,
hardware probes, vendor-machine audio arbitration. Unobserved class
slots do not bound reconstruction of existing binaries (under the
bound above); they bound new-code compilation and full ISA
documentation, and the corpus cannot bound the ISA's permitted forms.
Canonical summary phrasing = the three-bucket ledger + the type ledger,
both, quoted from this section.
Layout-fitting progress (2026-12-09, `tools/fit_class_layouts.py` →
`docs/kernels/inferred_layouts.json`): all **5,160** catalog instances of
the 120 inferred classes fit a per-(class, length) subfield layout
(207 variants, header-constant 207/207): 3,780 pinned constant fields,
1,246 variable fields — 366 addr, 141 reg3, 30 imm, 709 unclassified —
the probe agenda's "vary these" list (29 variants thin, <4 instances,
low-confidence flags). **Law found:** isa.json class entries carry
unit-letter layouts only; entering the 120 letters collides with
measured classes the core separates by word pattern (suite-proved:
`ld r0,[0400] | st r1,[0401]` became ambiguous 0x0f0/0x560) — promotion
needs mask-aware class entries, a reveng grammar step sequenced behind
the probes. (Reveng suite note: 5 pre-existing failures on a clean
tree — 4 mac-confidence + 1 `.class`-directive expectation — stale
table-state expectations, to refresh with the promotion.)

**Promotion executed (2026-12-09, G9.5 item 2):** reveng isa.json class
entries gained an optional `"pattern": {len: [[mask, value] | null, …]}` —
a class claims a word only when every `(word & mask) == value` pair holds,
at the lengths its pattern names. Masks derive mechanically from the layout
DB: fitted constant fields plus bits constant across each variable field's
whole `[min,max]` interval, minus bits any variant of the unit form leaves
free (spec 14, DISCREPANCIES D3 — free bits carry no meaning, so they
cannot define a class). `tools/gen_isa_promotion.py` promotes **118 classes
/ 202 lengths** as `status: "inferred"` (27 thin variants carry a
low-confidence note; the table grows 140 → 258 classes — the promotion
adds its 118 mask entries to a 140-class base; the 2026-12-10
fit-session promotions (bic, mac_p1c1, 0x3b0) change status, not count); promoted lines
floor at `inferred` in listings (the honesty floor, `disasm.py`), the 31
letter-only MAC classes keep their census status. **Residue** (mask
mechanism cannot separate, `tools/isa_promotion_residue.json`): 0x6d4/len8
(body below the template's unit prefix — grammar), 0x1e0/len3+4+6 and
0x0d0/len2 (patterns overlay measured 0x170/0x0a8 decode sets —
`tools/check_promotion_collisions.py` proves the remaining 118 variants
disjoint: 0 corpus overlays). Decoding-partition preservation proved
per instruction (`tools/check_promotion_partition.py`,
`docs/kernels/promotion_partition.json`): every baseline listing line
re-assembles under the new table to identical words and class; all
statuses stable; the only transition is **raw → inferred (3,332 insns)**
on promoted classes. Reveng suite refreshed to green (83 passed: the
mac coefreg=1 expectation accepts measured — measured since the
2026-10-28 SYSTEM-8 master — and the 0x040 lowest-choice tiebreak law
removes the `.class` pin); the scheduler glue keeps vendor-packed
instructions whole when their split halves cannot emit alone (the
instruction-scoped slot array, spec 4.4). Census re-run after promotion:
**1,561/1,561 byte-identical** (value/length/rejection/decode-gap 0),
raw → inferred **3,332** insns, inferred 12,162 → 15,494, raw 8,399 →
5,067, no-syntax segments 1,403 → 1,382 (21 segments gained mnemonic
syntax: 1035–1053, 1456–1457); exact/measured/fitted counts unchanged —
the promotion's complete census delta family.

**Per-length status grammar (2026-12-10, audit remediation of the
FIT-session-3 0x3b0 revert):** isa.json class entries gained an optional
`status_by_length: {len: status}` keyed exactly like `pattern` (reveng
`e18f7c6`) — the class `status` stays the default for unnamed lengths, so
every class-level-only entry behaves byte-identically (proved:
1,561/1,561 corpus listings identical, census zero delta). The disasm
honesty floor and the partition checker read status per **(class, len)**
(`ClassDef.status_for`, `tools/check_promotion_partition.py`, census
`status_by_class_len`); the ladder is UNCHANGED — raw → inferred/fitted,
inferred/fitted → measured, NEVER raw → measured in one step
(`isa.ALLOWED_TRANSITIONS`): a raw → measured listing step is legal ONLY
as the decomposition raw → class status (mask promotion) + class status →
measured at a length `status_by_length` names by name with its probe tag.
The checker's `--selftest` carries the **0x3b0 audit regression fixture**
(reveng suite: `tests/test_status_by_length.py`): replaying the
class-level promotion (ebc1d67) gives exit 1 / exactly **133 violations**
(= 100 len5 + 31 len6 + 2 len7 listing lines, SEG 42, 49–58 — the
certified len6 lines violate too, they skip the inferred rung as well;
the handoff phrase "all len5/len7" is imprecise), while the per-length
form moves len6 only. **0x3b0 re-promoted per-length** (`status_by_length
{"6": "measured"}`, probe3 `10/0x3b0/len6` 12/12, cure-window sidecar
rows excluded): census delta verified line-by-line — exactly 31 lines
`inferred → measured` (all 0x3b0/len6, SEG 42, 49–58), the 102
len5/len7 lines and 41 raw lines of the class untouched, listings of
exactly those 11 segments changed, census 1,561/1,561 byte-identical,
partition 0 violations exit 0, collisions clean, `measured 36,016 →
36,047`, `inferred 15,513 → 15,482`.

Laws pinned at program level (VERIFIED against the core):

- **grid32 boundary** (`dspcore.h:504`): exact-MAC path requires every
  factor on the 2⁻³² grid **and |v| < 2²⁰**; overflow-band values
  (|v| ≥ 512, kept unquantized) take the core's double path — a model
  that widens the grid range diverges by 1 ULP on large products.
- **A-unit mod-512 is IEEE `fmod`**: for **finite** |v| ≥ 2⁶¹, v/512 is
  already an integer in f64, so `fmod(|v|,512) = 0`; an i128-floor model
  must special-case that band (the cast saturates above 2⁶¹). The band
  law does **not** cover infinity: `fmod(±∞, 512) = NaN` (invalid), and
  the core's plain `copysign(fmod(...))` (`dspcore.h:341`) then yields a
  NaN, not the fast-path zero (VERIFIED: SEG 788–792, `X·D` overflow to
  ∞; a model mapping the whole band to ±0 diverges at the first store).
- **every NaN leaves `quant` as the canonical `+qNaN`** (`0x7FF8000000000000`,
  `dspcore.h:127` `QNAN_BITS`: the core fixes the sign so compiler
  operand-commuting cannot leak a NaN sign into flags — the GCC-14 p0s
  story). A model that keeps the input NaN payload/sign diverges the
  moment a NaN reaches a store (VERIFIED: SEG 788–792 at sample 11).
  Corollary: `pymod` of a NaN must return the canonical NaN (C's
  fast-path compares all fall to `fmod`, which quiets; Rust's `%`
  propagates an sNaN payload).
- **segment stream split** (loader law): instruction length = header &
  0x1F; stop at a length-0 header (NOP pad / data tail) **and at the
  segment size bound** (`ProgListEnt` size). SEG 675 shows the K111
  stream spans 152 insns > its table size (73-insn size-bound walk):
  whether the core executes past a segment's size into adjacent program
  RAM (span-walk) is runtime-layout-dependent and **probe-bound (G8.3)**;
  the rig follows the size-bound law. (The 2026-12-08 "catalog-window
  chain" law derived from the bogus 301-window walk and is retired.)
- Program goldens must **record every seed** (read-only addrs, flags,
  hidden h4–7) in the CSV: divergence localizes only against an identical
  initial state.

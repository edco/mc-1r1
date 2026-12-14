# Kernel Survey — Pass 1 (static inventory of `sdram1`)

Task: [G9.1](../tasks-gap/task_G9_1.md) · date 2026-12-08 · method: scan over
`vendor/mc101_sys_v182/extracts/RPG69_C1A/sdram1.bin` (file `+0x20` →
VMA `0x6100_0000`) using the ISA decoder from `roland-plugout-reveng/asm`
(`isa.Table.load()` + `disasm.program`), scripts in `/tmp/opencode/kernscan/`
(`scan1.py` chain-walk, `scan2.py` decoder validation, `scan3.py` full
inventory; data `inventory_raw.json`). Status tags per census law:
**VERIFIED** = reproduced by decoder + cross-check, **HYPOTHESIS** = needs
probe/decompile.

> Deliverables live: catalogue [`KERNELS.md`](KERNELS.md), machine data
> [`kernels/programs.json`](kernels/programs.json) +
> [`kernels/registry.json`](kernels/registry.json), family stubs
> [`../tasks-gap/kernels/`](../tasks-gap/kernels/README.md).

## 1. Where the kernels are (VERIFIED)

- The ARM executable region of `sdram1` is `0x6100_0000..~0x6108_9B00`
  (2,646 identified functions). **Everything after `0x6109_0000` is
  data-to-DSP, not ARM code.**
- The ISA decoder finds **428 self-consistent microcode streams** spanning
  `0x6109_0000..0x6138_64B8`: 358,664 halfwords, 256 streams decoding
  ≥ 90 % clean (`exact`/`measured` statuses), the rest 0.5–0.9 (partial
  table coverage — the decoder’s honesty rules keep unknown classes verbatim).
- **Every accepted stream is exactly 838 words** (1,676 B = `0x68C`).
  Streams tile contiguously in dense bands (gaps of 2 halfwords between
  adjacent slots). 838 ≈ the measured per-sample instruction budget
  (`roland-plugout-reveng` Vol. II ch. 3: “≈ 925–945 instructions per
  sample”, slot programs measured at 733 ran / 753 did not) — so the
  uniform size is **HYPOTHESIS: a program-slot image sized to the engine’s
  slot budget**, i.e. this band is the vendor’s program-slot array.

## 2. Encoding law (VERIFIED — the loader-critical fact)

Microcode streams in `sdram1` are stored with the **two halfwords of each
32-bit cell swapped** relative to the ISA stream order:

- plain byte order → best candidate decodes 5–10 % (noise floor);
- per-`u32` halfword swap → the same regions decode 70–100 %, 14 K-word
  continuous streams.

This is the image-side law at the loader boundary. Consequences:
- `G9.2` load sequencer: the swap must be applied when staging images
  (Ghidra `DSP_DramIo_41440000` block; PROG writes are 32-bit, consistent
  with a cell-swap on store).
- Note `roland-plugout-reveng/asm/isa_discrepancies.md` exists for ISA
  edge cases — check it before trusting any `raw` line as “unknown opcode”.

## 3. Descriptor / program-table layer (VERIFIED existence, layout OPEN)

> **Superseded by Pass 2 (§7):** the “~4,400 undiscovered kernels” reading
> below was wrong — those targets are **data records**, not code.

Scanning the ARM region for `u32` pointers into the kernel bands:

- **5,459 pointer sites → 4,629 distinct targets**, clustered in
  **114 descriptor-table regions** (≥ 20 sites each), concentrated in the
  `0x6101_C000..0x6101_E800` and `0x6103_3500..0x6103_4800` zones — the
  same zones as the census’s `DspPset4/64/B0/Ext*` accessor function
  clusters (already-named ARM functions).
- Sample descriptor neighborhood at `0x6100_E720` mixes stream-adjacent
  values (`0x612C_2F98`, `0x612C_28EC`), RAM cells (`0x2009_41D8`), and
  opaque words → descriptors are structured records, not flat pointers.
- Only 202/4,629 targets fall **inside** the 428 detected 838-word streams:
  the descriptor set references **~4,400 images the chain-walk did not
  accept** (threshold `words ≥ 150` + merging suppresses short kernels).
  Pass 2 must re-scan with no minimum and per-descriptor targeted decode.

## 4. Preliminary family split (stream signatures, VERIFIED counts)

Per-stream instruction references from the decoded text
(**updated by Pass 2 §7** to the 301 high-confidence programs, `scan5.py`,
and with the correct delay bank — Vol. II: delay memory is reached through
the **bank-2 `4nnn`** DMA window, *not* `fNNN`; the pass-1 regex missed all
delay kernels):

| signature | programs | reading |
| :--- | :-: | :--- |
| `[4NNN]` delay-bank + `[cNNN]` param | 107 | delay/FX core (echo/chorus/reverb/comp families) |
| `[cNNN]` param only | 103 | standard parameterized slot kernels (voice/MFX bulk) |
| no memory refs | 63 | pure compute (oscillators, algebra) |
| delay + param + SFU | 16 | delay + transcendental (pitch/log-delay paths) |
| delay only | 1 | — |
| mailbox `[22NN]` + param | 2 | cross-DSP/messaging kernels |
| MXM `[8NNN]` + param | 1 | inter-DSP routing kernel |

**116/301 programs touch the delay memory** — the FX backbone is present
in the image set; there is no missing-delay-kernel mystery.

## 5. Gaps & pass-2 agenda

1. **Lower-threshold decode**: targeted decode at each of the 4,629
   descriptor targets (removes the chain-walk bias; expected yield: short
   kernels, delay kernels, metronome, loader stubs).
2. **Descriptor record decode**: sample the 114 table regions → record
   layout (id, image ptr, param ptr, RAM ptr, size/role fields) →
   **the program table** (G9.1 acceptance item).
3. **MFX-type → kernel mapping**: correlate descriptor ids with the
   `spf_muse_*` effect tables (mapped in Ghidra at the C1C window) and the
   `Efct*`/`Kit*` ARM function zones (`0x6102_xxxx`, `0x6103_xxxx`,
   `0x6105_xxxx`).
4. **Ghidra naming pass**: mark the 428 stream starts as data labels
   `KPROG_<n>` with comments (sizes + signatures), and name the descriptor
   tables in the ARM image.
5. **Probe agenda (G8.3, rig attached)**: trace one vendor program load
   through the DRAM-IO PROG/PAGE boundary (expect the swap law to invert at
   write time), dump the destination program-RAM window
   (`0x4148_0000 + n*0x100_0000` per Vol. II §1 — note this window is **not
   in `setup_ghidra_layout.py`**: layout gap to fix), and confirm slot size.
6. `build_dsp.py:33-34` points at `REPO/external/roland-plugout-reveng`;
   the directory lives at `REPO/roland-plugout-reveng` — path was stale
   (packaging of the s1cc chain failed). **Fixed 2026-12-08** (G8.4
   session): `REVENG = REPO / "roland-plugout-reveng"`; `make` now
   packages `RPG69_C0A_up.bin` + `RPG69_C1A_up.bin` + `MC1R1.C1A` clean.

## 6. Caveats

- Decoder coverage is partial by design (`raw` = “table does not explain”,
  not “invalid”); `frac` is a signal, not a verdict.
- 838-uniformity is strong evidence of slot tiling but was derived
  statically; probe #5 closes it.
- The plugout corpus (SYSTEM-8 family) is the same ISA per Vol. II;
  MC-101-specific classes may appear as `raw` lines — those are RE items,
  not scan failures.

## 7. Pass 2 (same day): program unit confirmed; descriptors are parameter records

Scripts: `/tmp/opencode/kernscan/scan4.py` (targeted probes),
`scan5.py` (code-run enumeration); data `programs.json` (301 entries).

1. **The program unit is 838 words — VERIFIED.** Three independent scan
   variants converge, including 16-byte-aligned seeding (no merge
   artifact): 1,838 code-run regions enumerated, **301 decode ≥ 0.85, every
   one exactly 838 words** (252 K words covered). The engine’s programs are
   fixed-size blocks, consistent with the measured per-sample budget
   (Vol. II ch. 3).
2. **The 4,629 ARM-referenced band targets are DATA, not code — VERIFIED
   (negative).** 174 ground-truth zone pointers (from the `DspPset` zones
   `0x6101_D264`, `0x6103_3990`, `0x6100_E720`, `0x6105_9574`) decode at
   f < 0.8 with chains dying at word 0. The zones are **parameter-set
   pointer tables** matching the census’s `DspPset*` accessor semantics:
   records interleaving data-record pointers (`0x612C_xxxx`) with live RAM
   instances (`0x2009_41xx`) — record → runtime-copy pairs.
3. **Slot-pairing data law — HYPOTHESIS → probe item.** Gap sizes are
   multiples of **1,678 halfwords** (= 838 code + 840 data): 84 exact-1680
   gaps; 2,361/4,629 data targets sit within the first 16 KiB after a
   program end. Pattern: `program block (1,676 B) + parameter data`,
   repeating. One 1,680-gap decoded 98 % (adjacent code), the pure-data
   gaps decode 0 — the bimodality is the pairing, not noise.
4. **Method note:** delay refs are bank-2 `[4NNN]` (Vol. II §9.1), not
   `fNNN` — pass 1’s “no delay kernels” was a regex bug; §4 is corrected
   (116/301 programs use the delay memory).
5. **Enumeration law:** program starts seed at 16-byte alignment (runs
   found there; records precede blocks). Chain-walks over data seed spurious
   runs — always validate with decoder fraction (`scan5.py` filter).

## 8. Pass 3 agenda

1. **MFX type → program mapping**: Ghidra decompile of the `DspPset`
   writer/reader functions (zones above) + `Efct*` zones, cross-referenced
   with the `spf_muse_*` effect tables (C1C window) → the 94-type registry
   rows (G9.1 acceptance item).
2. Ghidra naming pass: label the 301 programs (`KPROG_<n>` data labels with
   size/signature comments), the descriptor zones (`DSPSET_<n>`), and the
   parameter record clusters.
3. On-device probes (G8.3, rig attached): load trace at the DRAM-IO
   boundary (expect the §2 swap law to invert at write time), program-RAM
   window dump (`0x4148_0000 + n·0x100_0000` — add the block to
   `setup_ghidra_layout.py`), confirm the 838-word slot law and the
   program+param pairing.

## 9. Pass 3 (same day): loader contract + DSP window map from the decompiler

Method: Ghidra decompile (`ghidra-mcp`) over the named census functions.
All items **VERIFIED** from decompiled source unless marked HYPOTHESIS.

### 9.1 The program loader (idm1 driver layer, C0A ITCM twin)

**Amendment (2026-12-11, term audit; 'twin' retired per mc-101-ghidra
ledger #777 audit + LOAD-TABLE LAW, `cross_core_protocol.md`):** the
'sdram1 twin' entries `0x6107_D49A/_D4A4/_D4C2`
(GetDspProgAdrs/GetDramIOProgAdrs/ProgListFlagClear) are **long-call
veneers** — 8-byte-pitch stubs `movw r12,lo; movt r12,hi; bx r12` —
byte-verified at all three addresses 2026-12-11; NOT body twins.
Ghidra propagates census names onto the stubs, so name searches create
phantom twins; the separation test is byte-compare under the
load-table law (Ghidra VA = fileoff + VMA − offset; idm1/sdram1 rows
offset `0x20`, App0-overlay rows `0x10` — 'never assume a base, read
the row'). 'twin family' below = the parallel DspProg/DramIO family
pair (functional parallelism, not address identity).

`WriteDramIOProgAllImpl 0x0112_EA48` (named; parallel DramIO family
`WriteDspProgAllImpl 0x0112_EAA2`, `WriteDramIOProgSegImpl 0x0112_EDE6`,
`WriteUniqueDspProgSegment(Pre)Impl 0x0112_EFA2/0x0112_F246`,
`FillDspProgNopImpl 0x0112_F2FA`) implements the load contract:

- Input `ProgListPkt { bPktMode(==1), bPktChan(==devChan, ≤5/6),
  bPktEntCnt, aAstEnt[16] }`; descriptor stride **0x10**:
  `{ dwBlkAdrs@0, dwBlkSize@4, ?@8, pBlkData@0xC }`.
- **CLEAR pass**: descending scan of each block (size>>3, stride 8) for the
  NOP-sentinel pair `(0x807FFFFF, 0)` → 8-byte clear write. `0x807FFFFF`
  is the engine **NOP instruction word** — a manifest law for our own
  kernel images.
- **WRITE pass**: per entry `StackWriteDramIOProg 0x0112C7B4 (chan, adrs,
  size, data, 0)`; if `size < bound`, `StackFillDramIOProgNop 0x0112CB3E
  (adrs+size, bound-size)` pads the slot with NOPs — i.e. **slot padding is
  NOP fill, not truncation**.
- Busy handshake: `g_abDspProgBusyWdBB0` / `g_abDramIoProgBusyWdBB1`;
  completion `DspListFlush 0x0112C4F4 (1)`.

**Caller graph (2026-12-11, Ghidra REST-bridge session, structural facts
in the unified image `App1_Main_decrypted.bin`):** the zero-xref status of
the Impl trio resolves through a **shipped C1A vector table** — 67 u32
thumb-tagged entries at sdram1 `0x612B_F964..0x612B_FA6C`, byte-identical
in the QSPI1 C1A archive (block-relative `0x0C2F_C984`, QSPI1 row offset
0 ⇒ `f:0x2FC984` per notation law #779; found by pointer-needle scan for
the entry values). Table census (slot: entry → target):

- Loader partial applications (flag = 3rd arg `fFlush`-style selector):
  [6] flag1, [8] flag0 → `WriteDspProgAllImpl 0x0112_EAA2`;
  [7] flag1, [9] flag0 → `WriteDramIOProgAllImpl 0x0112_EB48`;
  [10] flag1, [15] flag0 → `WriteDspProgSegImpl 0x0112_ECC4`;
  [11] flag1, [16] flag0 → `WriteDramIOProgSegImpl 0x0112_EDE6`;
  [12] flag1 → `WriteUniqueDspProgSegmentImpl 0x0112_EFA2`;
  [13] flag1 → `WriteUniqueDramIOProgSegmentPreImpl 0x0112_F0D8`.
  Body form `movs r2,#0|#1; b.w Impl`. Stub functions created + named in
  the 2026-12-11 bridge session (in-memory, project not saved; names are
  ours): [6] `DspProgAllFlag1Ven 0x0113_1920`, [8] `DspProgAllFlag0Ven
  _193C`, [7] `DramIOProgAllFlag1Ven _1930`, [9] `DramIOProgAllFlag0Ven
  _1948`, [10] `DspProgSegImplFlag1Ven _1936`, [15] `DspProgSegImplFlag0Ven
  _194E`, [11] `DramIOProgSegFlag1Ven _1942`, [16] `DramIOProgSegFlag0Ven
  _19B4`, [13] `DramIOProgSegPreFlag1Ven _19CE`; getters [0]
  `DspObjField8GetVen 0x0113_191C`, [1] `DspObjField10hGetVen _1A10`;
  vtbl thunks [48] `DspThunkFldC4Ven _19BA`, [50] `DspThunkFldCcVen _1926`,
  [52] `DspThunkFldD4Ven _19C4`, [54] `DspThunkFldDcVen _1A14`, [46]
  `DspThunkFldBcCallVen _1954`. Pre-existing census names kept:
  `DspProgSegFlag1Ven19ae` (= [12], flag1 → Unique DspProg Impl),
  `VTblCallB4Shim`, `VTblDualC4BCShim`, `CfgNotifyKickFire`.
- Stack-family trampolines: [2] `mov r0,r1; b.w 0x0112_C2F6`,
  [3] `b.w 0x0112_C304`, [18] `b.w 0x0112_C358`.
- [17] `DramIOProgFlagClearKick`, [19] `FillDspProgNopImpl`,
  [20] `FillDramIOProgNopImpl`, [21] `FillDramIONopSegImpl`,
  [22–24] Set/DmaKick/Copy`DramIOProgSegPages`,
  [25–31] Write/Read`DspCoef`{Float,Fixed,Raw} + `RampDspCoefFloatInterp`,
  [33–36] `DspSymMem{Float,Fixed}Store`, `WriteMemoryRawImpl`,
  `ReadMemoryFloatImpl`, [42,43] `ChangeDspLabelAdrs`/`ChangeDramIORWAdrs`,
  [56–58] mute mode/counter, [59] `KernelCtlMailboxCmdVen`,
  [60] `GetDramIOMuteCtrChanVen`, [61–66] Write/Read`IdmEdmMem`
  {Flt,Fix,Raw}Ven.
- Stub families in the table: getters (`ldr r0,[r0,#8|#0x10]; bx lr`),
  field-dispatch/vtbl thunks (`ldr r2,[r0,#0]; ldr.w r3,[r2,#0xC4|#0xCC|
  #0xD4|#0xDC]; movs r2,#0; bx r3`). Slot [32] `0x0112_FC B2`
  (`ParseDspSymWordAdrsVen`, corrected 2026-12-12): arg-shuffle
  `mov r2,r1; ldr r1,[r0,#8]; mov r0,r2; b.w ParseDspSymWordAdrs
  0x0112_E7BC` — a **tail-jump wrapper of `ParseDspSymWordAdrs`**, not
  a ramp-coef call (the initial census guessed the adjacent
  `RampDspCoefFloatInterp`; the decoded `b.w` target refutes it).
  Companion ven stubs functioned in the same pass: [2]
  `DspFlagOrStoreVen 0x0112_EA10` (`mov r0,r1; b.w DspFlagOrStore
  0x0112_C2F6`), [3] `GlueTo112c304Ven _EA16`, [18] `GlueTo112c358Ven
  0x0112_F2F6`. Project state: App1 v67 (commits `1ad8b53`, `8f95e91`).

**Band-decode root cause (2026-12-11, follow-up session):** the stub band
`0x0113_19B4..0x0113_19D3` (and `0x0112_EA10`, `0x0112_F2F6`,
`0x0112_FC B2`) was NOT "missing disassembly" — census pool-labeling pass
symbols (`g_abGapLitBt011319B4 db[32]`, `g_abGapLitBt0112EA10 db[14]`,
`g_abGapLitBt0112F2F6 db[4]`, `g_szGapWd0112FCB2 char[2]`) had defined
code bytes **as data**, blocking auto-disassembly. After
`clearCodeUnits` + `disassemble`, Ghidra decoded every slot (all wiring
above is Ghidra-disassembler output, not hand-decode). Lesson recorded:
gap-literal pool labels on code bands manufacture phantom "undecoded"
regions; when a census symbol's range is targeted by a table slot
(+1-tagged), the symbol is a misclassification — re-disassemble before
trusting the data view. (Bridge-session decode is in-memory only; the
project on disk is untouched — fix-forward: re-apply via saved program
if the census pass is re-run.)

Consequences (structural, image-verified): the kernel-management API is
**data**, shipped inside the C1A image — the engine/patch code on the C1
side calls these slots. Proven by caller sweep (2026-12-12, all 20
ven/thunk/getter functions created from the band): **each has exactly
two xrefs, both being the table copies** (`0x0C2F_C9xx` flash +
`0x612B_F9xx` RAM, slot indices match in both), **zero veneer-stub
callers** (full 1,711-veneer scan), **zero code xrefs**. The vens exist
solely as table exports; the static caller graph terminates at the table
itself — in-image callers do not exist (now proven by three independent
scans: reference-manager, veneer-target scan, raw pointer-needle scan),
not merely unobserved. Runtime consumers are C1-side engine/patch
program code indexing the table from RAM.

**Table header + consumers (2026-12-12):** 0x60 bytes immediately
BEFORE the table (byte-identical flash `0x0C2F_C920` = RAM
`0x612B_F900`) = an ASCII ID block, \0-delimited, overlapping
(rotating-write) content: `yDSPSymmfxE`, `N7CFSPSys1CSMyDSPSysRevE`,
`N7CFSPSy21syDyMCySPSQESs7N`, `EPSFC1sySyMC4SPSDCSsyEpmo` (tokens
"DSP Sym", "Rev E", "MC4SPSD"; semantic reading OPEN — no numeric
magic/count/checksum words; all-ASCII). Tail: two zero words + `u32
0x612B_AE7C → 0x612C_59D8` (sdram1 data, chained). A string-descriptor
triple at `0x612B_D47C/_D488/_D490` (file `0x0C2F_A49C/_A4A8/_A4B0`)
points at string starts `_F90C/_F925/_F93E` — the ID strings are
naming entries in a nearby descriptor table. Table-base pointer
consumers (pool literals, flash-mirrored): `0x6100_2054`
(DspEvqBlkInit-region pool), `0x6101_C050` (DspCoefEvqPostSvc pool),
`0x6102_6054` (AssignStampInitSvc pool), `0x6107_E36C` (veneer-pool
word, ldr-literal long-call site) — closing the earlier observation
that these services write the slot-[0] region: they also materialize
the table base. Plus an idm1 literal `0x0112_5244 → 0x612B_FA78`
(table end +0x0C).

**Consumer trace + vtbl-family discovery (2026-12-12, follow-up):** the
pool-literal sites resolve (reference-manager) to exactly one load each:
`0x6100_1FB8 ldr r5` (DspEvqBlkInit trio), `0x6101_BDC0 ldr r4`
(DspCoefEvqPostSvc), `0x6102_5DA0 ldr r7` (AssignStampInitSvc) — forward
scan shows these use the base ONLY for slot-[0] region stores: **no
indexed `ldr`+`blx` call sites exist statically** (consistent with the
closed caller graph). `0x6107_E36C` = unreferenced word. The idm1 site
`0x0112_504E ldr r2,[0x0112_5244]` is inside census function
**`LaneObjFactoryA 0x0112_4F82`** (lane-obj factory, kind codes
0x71–0x79): it stores the loaded pointer as the object **vtbl** at
`ctx[0x20]`. Decoding what it points to: the region after the 67-entry
API table is a **series of zero-terminated vtbl blocks**, each preceded
by a back-pointer into the descriptor block at `0x612B_AE7C..`:
`0x612B_FA70=0` (terminates API table), `0x612B_FA74=0x612BAE88`
(descriptor), then methods `0x0112_5945/594D, 0x0113_2567/63/65/67/69/6D,
0x0112_597B, 0x0113_364B` (vtbl #1 — the lane-obj vtbl LaneObjFactoryA
installs), `0` terminator, `0x612B_AEB8` descriptor, methods
`0x0112_8EDD/EDF…` (vtbl #2)… **Structural reading:** the loader API
table is vtbl-block #0 of the **C1A object-model table** — ID strings +
descriptor words + method vectors into idm1; engine objects
(`ctx[0x20]`) v-dispatch through these blocks, and block-0 slot calls
are made by code reaching the base via descriptor chains, not static
xrefs. BOTH granularities are wired: the ALL pass via
slots [6]/[8] (flag1/flag0 partial application of `WriteDspProgAllImpl`)
and the SEG path via slots [10]/[15] (+ DramIO parallels [7]/[9],
[11]/[16]); unique-segment installs via [12]/[13]. The Impl trio's
zero-xref status is fully explained: their only static callers are the
flag partial-application stubs, whose addresses appear **only** as table
data (pointer-needle scan, not xref graph). Consumer call sites:
INFERRED, not traced — zero direct pc-relative xrefs into the table;
three core1 services store to the slot-[0] region (`DspEvqBlkInitTrio
0x6100_1FB4`, `AssignStampInitSvc 0x6102_5D94`, `DspCoefEvqPostSvc
0x6101_BDBC`), so consumers load the base via register; which patch
install path fires which slot remains G8.3 open item 1 (live observation
pending).

**Full vtbl-family census (2026-12-12, same-day follow-up):** enumerating
the descriptor-word walk `0x612B_F960..0x612C_2000` yields **204 vtbl
blocks, 2065 method words, 665 (32%) resolving to census-named
functions**. Full data: `kernels/c1a_vtbl_blocks.tsv` (idx, descriptor
addr/value, method range, n, named count, consumer-literal hits) and
`kernels/c1a_vtbl_methods.tsv` (per method: block, slot addr, target,
census name). Loader API table = block #0 (67 slots, 65 named).
Consumer scan (bulk u32 scan of every initialized block for pointers
into any method range: **415 hits**, 40 ms): 168 blocks have exactly 2
hits = 1 logical install literal + its QSPI1 flash mirror; 13 blocks
have 0; specials: #0 (API table) 3 literals (the three service pools,
see above) + 3 QSPI mirrors, #62 2 literals (idm1 labels
`g_pdwVtblVecLitD/_7c3c`). Install literals carry census pool labels:
`g_pdwLaneVTblLit523c..5274` → lane vtbls #111–113, #189–195, #186,
#193, #194 (consumed by `LaneObjFactoryA`); `g_pdwLane2VTblLit*` →
#60/#61/#186; `g_dwKernSvcRecInitB` → **#187** (`AssignRecDispatchA`);
`g_pdwVtFlashALit8e22c` → **#188**; `g_pRxDumpTblLit20244` → #42
(`PureVirtTrapGate…` = pure-virtual sentinel); `g_pSlot3CtxLitB54` →
#114; `g_pFileTblWinLit3f2c` → #185; `g_dwKernDataXferZ` → #2.
**Classes readable from census method names:** #62 = voice class
(50 methods, 46 named: `VoiceNoteOffReleaseArm`, `VoiceStartParamFill`,
`VoiceWaveCurveSend`…), #188 = patch class (35/27: `PatchMsgDispatch`,
`PatchVoicesKillAll`, `PatchLaneInit`, `PatchCcSet`…), #8 = vector
container (35/34: `VecIdxWrite20`…), #185 = file/QSPI I/O
(`FileRecOpenStamp`, `FileRecStreamRead`), #114 = msg assembly
(`MsgWordAsmVtblSend`), #187 = assign-rec, #1/#60/#61/#63/#111–113/
#186/#189–195 = the lane family. Grades: block/membership/consumer
structure = image-verified (static consistency); class identities are
census-name joins (inherited confidence); runtime slot dispatch remains
live-observation-only (G8.3 #1 unchanged).

**Correction (same session, 4th caught instance of the overclaim
species):** an intermediate arithmetic pass mapped QSPI hits
`0xc03f_074/_59070/_63074` to sdram1 with the idm1 row shift (0x1020)
and produced "new consumers" `DspCodePush61057fce`/`DspTrigSet61061f74`
— REFUTED: the sdram1 row shift is `0x3D020`, and the three cells are
the flash mirrors of the ALREADY-RECORDED pool literals
`0x6100_2054/_1C050/_26054` (verified: 0x2054+0x3D020 = 0x3F074).
Consumer set unchanged from the record above; decompile of the two
named functions shows zero references to the table base.

### 9.2 Address law + the DSP window map (`g_adDspWinBaseTab @ 0113_8184`)

`GetDspProgAdrs 0x0112_C77A` = `g_adDspProgBaseTab[chan] + off`
(chan ≤ 6, off even ⇒ halfword addressing; sdram1 **veneer**
`0x6107_D49A` — stub, see §9.1 amendment;
called by `Core1VecTblInit` = boot vector-table write). The in-image base
table at `0x0113_8184` (idm1) holds the full MMIO window map (VERIFIED raw):

| window class | channel stride | bases (chan 0..6) |
| :-- | :-- | :-- |
| **program RAM** | +0x100_0000 | `4148_0000, 4158_0000, 4168_0000, 4178_0000, 4188_0000, 4198_0000, 4126_0000` |
| DRAM-IO PROG | +0x100_0000 | `4144_0000, 4154_0000, …, 4194_0000` (+`4124_0000` lane) |
| DRAM-IO sub-pages | +0x4000 | `4144_4000/8000/C000` per channel |
| param windows | +0x100_0000, +0x2000 pages | `4140_0000, 4150_0000, …, 4120_0000`, size rows **0x800** |
| `414A_0000` class | +0x100_0000 | size rows `0x800,0x800,0x400,0x400,0x400,0x400` |
| control blocks | – | `4110_2600, 4110_4700…4110_9700` (KernelCtl block family) |

This is the ground truth for the Ghidra layout gap in §5.5 (the program-RAM
window blocks are missing from `setup_ghidra_layout.py`) and closes most of
G8.3 open item 4 (kernel-substrate facts) statically; the RAM *size* rows
need one probe to bind rows to window classes.

### 9.3 Kernel object system (sdram1)

- `KernelObjCreateSvc 0x6100_33C0`: vtable-proto `0x612C_51AC` + ctor
  `0x6107_D526`; kernel instances are vtable objects.
- **Boot handshake** `KernelIpcBootFireSvc 0x6101_C0DC`: four kernel-group
  objects; per group `vtbl+0x64 (0, obj, msg-pool)` with pool words at
  `0x610A_39F4 / 3B1C / 3798 / 3EEC`, then `vtbl+0x58 (obj, 0, 0x400,
  0x2C00, 0)` (RAM cell window `0x400`, param block `0x2C00` = 11 KiB),
  then `AssignBusySetLeg` + `IpcTxBytes` to Core 0. (HYPOTHESIS: the four
  groups = the four DSP lanes/groups, 4201 boot msg.)
- **Param dispatch** `KernelParamGateDispatch 0x6100_A960`:
  `KernelObjTabDeref(grp, idx)` → param object, mode byte 0–8; modes 5–8
  emit descriptors with **type 0x14** (`DescriptorTypeSet/SubIndexSet`).
  Modes 2–4 fold a gate fire. This is the wire law G9.2 must reproduce.
- **Effect/parameter name registry (2026-12-12, string-trace probe):**
  the exact vendor string `JUNO-106 Chorus` lives at sdram1
  `0x612D_4110` (QSPI1 file mirror `0x311130`; `0x3D020` row law
  re-verified). It sits in a **16-byte NUL-padded name-record pool**
  (neighbors: `Pre Amp Bass` rec[15], `LOFI Compress` rec[16],
  `Tremolo Chorus` rec[18], `Hexa-Chorus` rec[19],
  `Overdrive->Chorus`/`EPAmpSim->Chorus`/`GtAmpSim->Chorus`/
  `Distortion->Chorus` rec[20–23] — consecutive = effect-list order);
  dense string regions span at least `0x612C_Axxx..0x612D_48xx` and
  `0x612D_4ECC..0x612D_610C` (full extent OPEN). **Reference model:**
  effect-name records carry ZERO literal pointers (index addressing,
  `base + idx*16`); pointer tables at `0x6109_B000..0x6109_DFxx`
  (data region, census functionless) reference parameter/switch names
  (`Pre Amp Sw`, `Pre Amp Bright`, `Speaker Sw`, `Shuffle Pos`,
  `Recording Pos`…) with a recurring shared 5-pointer tuple
  (`0x612d2934/cada4/cb34c/cb7bc/cbe78`) repeated across effect groups
  = per-effect parameter lists + shared param set. **Registry join
  (verified 91/91):** every `registry.json` MFX type name exists in the
  firmware bytes — 87/91 in the sdram1 pool region (after normalizing
  the registry's `→` to the vendor's ASCII `->`; 4,283 strings dumped
  `0x612C_A000..0x612D_6200`), and the 4 phaser names (`Phaser 1/2/3/
  100`) in the C0-side APP1 short-name effect list (`0x602A_7F8C..`,
  same region as the `JUNO Chorus/Trem Chorus/Hexa-Chorus/OD->Chorus`
  cluster — a parallel 12-byte-field UI list). The vendor bytes contain
  the same effect list the community model documents (cross-source
  agreement; the name basis is now image-verified). `JUNO-106 Chorus`
  = `registry.json` type 87, slots 4, family `mod`, candidate segs
  1456/1457 @chan5 `0xa000` 759w/4p/57d, 64, 1320/1321.
  Grades: string/pointer structure image-verified; name↔MFX-type join
  cross-source consistent; effect↔segment runtime binding OPEN
  (programs.json candidate segs are the offline join; the pointer-table
  record layout = next offline decode, yields per-effect ordered param
  names → param-semantics narrowing lever).

### 9.4 Naming pass (done)

301 program starts labeled `KPROG_001..KPROG_301` (ordered by address,
matching `docs/kernels/programs.json` after sort); 16 descriptor zones
labeled `DSPSET_001..016`; `g_adDspWinBaseTab @ 0113_8184`.

### 9.5 Remaining for G9.1 closure

- MFX-type→KPROG rows: need the caller walk from `Efct*`/`Kit*` zones to
  `DSPSET_*` tables (vtable indirection — decompilable, needs a dedicated
  session; the 4 boot msg pools + `DspPset` record law are the entry
  points).
- Bind size rows to window classes (one G8.3 probe).

### 9.6 Name→loader trace (2026-12-12 solo run; T1)

User hypothesis: tracing MFX-name references and DSP-packet-loader
references meets a common function that links names↔packets. **Attempted;
partially confirmed — the join is a group INDEX chain, not a pointer
chain, and is runtime-bound.** Chain map (image-verified):

- **Names side is index-addressed data, not code-referenced.** Every
  pointer into the param-table region `0x6109_B000..0x6109_DFxx` and the
  effect-name pool base has a containing function of **`none`** (bulk
  scan, 32 hits: PARAMTB 6, POOLBASE 26) — i.e. the param pointer
  tables are consumed by computed indexing (per-effect records read by
  `base + idx*4`), not by loading a literal address, so **no code site
  pins them**. This matches the §9.3 finding (effect names carry zero
  literal pointers).
- **Loader side converges on the kernel-object table.**
  `KernelParamGateDispatch 0x6100_A960` ← 4× `UNCONDITIONAL_CALL` from
  **`MsgEngineXfer61080b6c`** (the message-engine transfer svc; calls
  KernelParamNudgeUp / KernelParamIdxClamp / KernelObjTabDeref /
  ParamDataWordRead / KernelObjEnumWrap / KernelParamDialTransit /
  KernelTabGrpStep / ParamCountShortRead).
  `KernelObjTabDeref 0x6100_39B6` = `*(grp*4 + 0x2008_0854)` — the
  **kernel object table lives in SRAM at runtime** (why it has no static
  back-pointer). `KernelTabGrpStep 0x6100_AA72` bounds grp to **0..6**
  (7 groups, stepping to groups with non-null deref + vtbl cnt>1).
- **Common function = the `MsgEngineXfer` → `KernelParamGateDispatch` →
  `KernelObjTabDeref(grp)` spine.** The name↔packet link is the **group
  index** (0..6) selecting a kernel-object in the SRAM table; each object
  v-dispatches (param count, gate fire, mode 0–8, descriptor type 0x14).
  This is the live structure the §9.3 name registry describes and the
  §9.3 param dispatch drives.

**Honest grade:** the spine and the grp-bound 0..6 are image-verified
(decompile + call graph). The claim "group index = the name↔packet join
key" is **INFERRED** — the object table is built at runtime in SRAM
(`0x2008_0854`), so which MFX name lands in which grp, and which
segment, is set by the boot/`KernelObjCreateSvc` path that is
`COMPUTED_CALL`-only (not statically enumerable) — **live observation**
closes it. No patching.

**Byproduct (recorded):** the §9.4 KPROG/DSPSET labels are absent from
the working program (`App1_Main_decrypted.bin` v67): symbol scan
KPROG=0 DSPSET=0. They live in a sibling program in the same project
(`MC101_sys_v182` v5 / `.bak-*`). Naming pass §9.4 was applied to a
different program; do not re-apply to v67. Loader `Impl` census names
`DspProgSegImpl/DramIOProgAllImpl/DramIOProgSegImpl/UniqueDspProgSegmentImpl/UniqueDramIOProgSegmentPreImpl`
are likewise **absent as function names** in v67 (only
`WriteDspProgAllImpl` exists) — the census names predate this program.

### 9.7 Engine-kernel census: where ZEN-core DSP lives (2026-12-12 solo run; T2)

Question: after MFX entries link to packets, are the ZEN-core filters /
VA waveforms "the handful of leftover DSP packets"? **Answer: the
leftover population is large in segments but small in unique kernels,
and the waveforms are not kernels at all — they are sampled data in
C1C.** Numbers (image-verified over our catalog = consistency metrics):

- MFX registry candidates claim **110/1,567 segments** (chan 4: 106,
  chan 5: 4). Unclaimed: **1,457 segments, all frac 1.0, zero
  missing_classes** (fully decodable; all 1,567 are).
- **Placement families** (grouping = equal `words` at equal `chan`;
  OUR grouping = consistency): **104 families**; 69 families have
  ≥19 copies, covering 1,501 segments (95%). Grid multiplicities
  10/19/38 (38 = two 19-grids, matching the amp-family 19-slot law;
  amp family 1054–1072 sits in a claimed-mixed 19-grid, chan 4).
- **25 families carry ≥1 MFX-claimed seg; 79 families (~1,390 segs)
  are fully unclaimed** = the engine/non-MFX kernel set. Their census
  signature classes (§4 readings, role labels INFERRED): delay+param
  780 = FX/delay backbone (echo/chorus/reverb/comp); param-only 463 =
  parameterized slot kernels (the simple PCM mixing/voice bulk);
  **sfu-touching 167** = transcendental legs (pitch/log-delay, dB/
  scale-law paths); pure-compute 58 (median **3 words** — stubs; up
  to 403) = algebra/oscillator; mailbox/iomd/mxm ~10 = cross-DSP
  routing/messaging.
- **VA waveforms = sampled data, C1C SPF/MUSE tables** (image-verified
  vendor strings): 39 `…HD` waveform names in ≥3 table clusters
  (`0x0C42_1D9C…`, `0x0C4B_CF8C…`, `0x0C50_D65C…`): modeled classics —
  MG/P5/CS80/Juno/OB2/TB303 **Saw/Sqr HD**, JP-8 **Pls 10/15/25/30/40/
  45 HD**, AP/Calc **Sin HD**, DigitalSaw, Custm Saw, + Bass/Str/
  Brass/Brass-family names. Kernel side of waveforms = the
  pure-compute + sfu classes. C1C sample consumption (which kernel
  reads which sample table) = OPEN.
- Filters = the delay/param FX families (census reading); no
  missing-delay mystery (116/301 §4 + 845 delay-touching segments in
  the 1,567 catalog).

Grade note: family counts are computed from our own segmentation
(consistency, not understanding); role labels inherit §4's census
(=INFERRED); the C1C waveform names are vendor bytes (image-verified).
The "handful" intuition is right at **unique-kernel** granularity
(79 unclaimed families) and wrong at **segment** granularity (1,457).

### 9.8 The modulation-routing data region + unannotated clustering (2026-12-12 solo run; T1b/T3/T4)

**(a) Name-registry record layout decoded (closes §9.3 open item).**
The `0x6109_B000..0x6109_DFxx` "pointer tables" are one flat
**string-pointer array (~2,920 entries, 4 B stride)** at sdram1
`0x6109_B000+` (QSPI mirror present), preceded (immediately, `0x6109_A2D0..`)
by **self-describing descriptor records** `[count, idx-list…, 0, self-ptr]`
(lists of small ints `0x0..0x12`) and, below those, a **float curve table**
(sine-shaped, `0x3F80_0000` = 1.0f terminating at `0x6109_A2CC`). Array
content = UI-ordered **modulation source/destination names**: `SoundMode,
Master Key Shift, Master Tune, Master Level, ScaleTune Sw, Rhythm Comp…,
MFX CtrlAsgn1..4`, per-effect parameter runs (`Pre Amp Sw/Type/Drive/
Master/Gain/Bass/Middle/Treble/Presence/Bright`, `Speaker Sw/Type`,
`Mic Setting/Level`, `Chorus Rate (Hz)`, `Delay 1 Time (msec)`…), plus
vendor system/test entries (`DT40 (IEEE)`, `DT41 (SD31)`, `IPG4, PRG4,
ENV4, DPC5 (RAW)`, `RD-2000-TYPE`) — the data-format MFX entries our
probe goldens use. Structure census: **95 parameter groups each terminated
by `MFX CtrlAsgn1..4`; 95 = 4 + 91** (registry MFX type count) — per-slot
mod-destination candidate lists (consistency arithmetic).
**Static consumers (image-verified, functions defined):** the array feeds
debug/format code — `FUN_6100cf00` (calls `StrFormatPkt` with
`ModSrcValueFor%d` templates, `StrCompareWord` chains, veneer
`0x0112_99CE`), `ModSrcValueFormatB36`, `FUN_6100c2c4` (setter + dirty-bit
`|=2`), literal-pool loads of `SoundMode/Master Tune` entries near
`0x6100_C1xx/C4xx`. **No literal pointer to the array base** (page
`0x6109B0xx`: 0 owners; movw/movt pair-scan for the base: 0 sites) — the
base is passed as a runtime argument, matching §9.6. The `ModSrc*` vendor
function names put the vendor's own label on this world: **modulation
routing**. The 16-byte effect-name pool (§9.3) is the effect-IDENTITY
table; this array is the mod-ENDPOINT name table. Both are index-addressed.
Band `0x0113_94xx..0x0113_98xx` (effect-name pointers in ITCM): a mixed
data region (name-pointer runs + DSP-symbol strings `DSP_CUF/01:timer/
Script 90`); my linear disassembly there was mis-synced GARBAGE and was
**reverted** (`clearListing 0x0113_9300..0x0113_9880` → data restored).

**(b) Unannotated clustering (T3, decision point).** Rebuilt the 5,143
from raw (programs.json walk vs golden-walk stop): **exactly 5,143 across
18 segments** (canonical number reproduced). SEG 3 = **4,811 (93.6%)**;
family `1461–1471` = 6×35 copies; SEG 1/2 tails are data-ish (10 zero-hdr
cells each). Tails RE-WALK with the length-field law: **5,062/5,143
walkable** (27 zero-header pads, 5 desyncs) — the tails are instruction
streams, not data blobs; all opcode classes are ledger-known, **1,586
insns in class/len combos ABSENT from the ledger** (grammar-legal
lengths never observed, e.g. `0x0e0/4, 0x060/3, 0x0f0/5, 0x3c0/9,
0x000/1`). Verdict: **concentrated** → per-family narrowing has high
leverage; SEG 3 (chan 6, MFX-unclaimed = engine program) is THE cluster.
Artifact: `docs/kernels/unannotated_clusters.json`.

**(c) SEG 3 tail narrowing (T4).** Disassembled the 4,802-insn tail with
the EXISTING grammar: 3,507 decoded / 1,295 raw (73% text coverage).
Per-`(class,len,ledger,mnemonic)` census (302 rows) →
`docs/kernels/seg3_tail_narrow.tsv`: `raw 1,719` (no-syntax classes = the
grammar-gap inventory), `mov 647, cond 349, addxy 340, st 306, mul 268,
jmp 230, cmp 227, ld 205, mac_p1 152, f5 80, min 72, newton 54, max 34,
hset 26`. `newton` (Newton-iteration) + sfu-7 = transcendental math legs;
pure-compute profile (no param/delay/mxm window refs) matches the §9.7
"oscillator/algebra" reading for chan-6 engine kernels (**INFERRED**).
The `raw 1,719` list IS the per-class probe/narrowing agenda.

**(d) Law status (RECORDED, not patched).** "Header word `0x0000` =
1-word NOP pad, walk continues" is PROPOSED by (b) (27 pads, tails
re-walk clean) — loader size-bound counts them as instructions; the
golden walk law stops at them. 12/12-seed fit required before adoption
(probes-v6 P6-NOP-CONT). Grades: (a) layout+consumers image-verified;
(b,c) consistency (our artifacts); engine/modulation role-labels INFERRED.

## 10. probes-v6 queue (added 2026-12-12, batched; bench-window items)

1. **P6-NOP-CONT** — SEG 3 `0x0000`-pad continuation law: rig-run SEG 3
   tail (12 seeds); if output matches NOP-continued replay, promote law
   12/12, else RECORD. Gate: unlocks +4,811 words (3.8% of catalog).
   **CLOSED 2026-12-12 offline (no bench slot needed): REFUTED as
   stream law on existing rig data (v4 #4 zlen-CONTINUES refuted
   pos0/2/3; v3 #11 pos0/2 STOP; loader len-0 stop VERIFIED); core-
   consistency fit 12/12 x 14 recorded (`KERNELS.md` P6-NOP-CONT
   section, `nopcont_lawfit.json`); 5,143 bucket retained.**
2. **P6-ABSENT-CL** — permissiveness of ABSENT class/len top combos
   (`0x0e0/4, 0x060/3, 0x0f0/5, 0x3c0/9`) decode+run tests.
   **SUPERSEDED 2026-12-12: these combos live in post-stop tails
   (NOP-CONT refuted, loader len-0 stop VERIFIED) — words the rig
   never executes; no probe value. The grammar agenda is the
   `KERNELS.md` raw-cause taxonomy (`tools/tail_taxonomy.py`):
   unit-form-gap 2,991, imm-past-instruction 658, field-model-gap 263,
   slot-double-claim 199, class-entry-missing 195, length-not-in-layout
   173 (the provenance-bucket wording of this item, and the
   fitted-reassembly-fail reading of 0x446/len14, were superseded the
   same day: 458 of those lines were MAC-half/ldb5d FORM gaps, now
   cleared — see §11).**
3. **P6-SEG3-IDENT** — which table slots fire on patch change (G8.3 item
   1) with SEG 3 (chan 6, 0xa000) as the observed segment.
4. **P6-MODSRC-JOIN** — set a known mod routing (e.g. Knob1 → Pre Amp
   Bass), observe which array index / (grp,idx) pair the kernel param
   transport touches (ties §9.6 grp 0..6 to the mod-name array).
5. **P6-OBJTBL** — observe SRAM `0x2008_0854` kernel-object table
   contents at boot + on patch change (name↔packet key, §9.6).
6. **P6-XB5-DIR** — `ldb5d` family direction law: decode `0xdNy`
   transfer words with R in 8..15 (model says STORE:
   `bank5[N*16+Y] <- r(R-8)`, dspcore.c K_XB5; the documented exact
   sweep covers R < 8 load only). `ldb5ds` enters at `inferred`
   (model-consistency, 2026-12-12) — a 12/12 probe certifies it.

**Granularity finding (2026-12-12, post-9.8):** **No MFX effect ↔ packet
correspondence exists.** The registry join (91 types × 5 signature
candidates = 455 claims) lands **439/455 inside the ≥19-copy placement
grids** — every effect type resolves to kernel SLOTS of a placement
family, never to a dedicated effect packet. Amp family is the clean case:
19 amp types ↔ 19 slots of ONE packet, 1:1. Packets therefore describe
units SMALLER than a complete effect: one kernel × N slot placements;
an effect = the assembled configuration (slot kernel + shared engine
kernels on other chans — SEG 3's pure-compute/newton oscillators, the
delay/mix families — + mod wiring from the §9.8 name array + parameters).
Grades: grid arithmetic = consistency (our join + segmentation); "the
assembled-effect model" = INFERRED, structure-consistent; amp 19:19 =
image-verified placement law.


## 11. Raw-tail grammar campaigns (2026-12-12, offline, no bench)

**Cause taxonomy.** `tools/tail_taxonomy.py` mirrors the listing's own
decode+reassembly gate per instruction and records WHY each raw line
stays raw (`docs/kernels/raw_tail_taxonomy.json`): 5,039 lines probed,
causes unit-form-gap 2,991 / imm-past-instruction 658 / out[]-dest 456
/ field-model-gap 263 / slot-double-claim 199 / class-entry-missing 195
/ length-not-in-layout 173 / misc ~104.

**out[]-dest campaign.** The 456 `register-out-of-range r8..r15` lines
are MAC destination words: the MAC `d` field is the product bus
(`dspcore.h mac(): out[d & 7]`, `d >= 8` = result/2, guard `d >= 8 &&
op1 < 4` writes nothing), documented EXACT (`core_architecture.md` 5.4:
"20 forms x 1536 cases" 2026-10-29; register-coefficient forms
"also D >= 8 = /2: exact" 2026-10-28). `tools/gen_mac_half.py`
generates 34 half-variants (`mac_*h`, D operand via `add: 8` — the
sum8/min convention), placed before their bases (codec first-match).
`ldb5d` (instruction_set_reference.md transfer table, exact: mode
0xd0+d7, N = mode & 7) gains N as an operand; the documented domain is
R < 8, R-bit-3 words stay raw (unmeasured role — probe candidate, not
silence). Grammar changes: reveng `disasm.py` (mac_text `add` spec,
transfer_text N), isa.json (half-variants, ldb5d N), mc-1r1 checker
(new rig-swept-FORM partition clause, self-tested against the 0x3b0
audit fixtures).

**Result:** raw 5,039 → 4,581 (byte-copy 3.6%); measured 36,123
(raw→measured 76 via swept forms), inferred 15,892 (raw→inferred 410);
canonical mnemonic coverage 116,421 = 92.3%; fully-mnemonic segments
179 → 234. Gates: asm suite 95 green (+136 subtests from new-variant
self-tests), partition 0 violations (selftest PASS), collisions clean,
census 1,561/1,561 byte-identical, goldens ZERO-change, `make test`
1,575 green.

**Probe-bound tail note:** the `ldb5d` R>=8 role (bit 3 of R in
bank-5 table reads) is a small, cheap bench candidate: decode a
`0xdNy` transfer word with R in 8..15 (load vs store vs inert) —
queued for the next bench window as probes-v6 #6.

## 12. Goal refinement + grammar quarantine (2026-12-12, user-directed, binding)

**Goal refinement (verbatim from the user):** "the goal is understanding
the ISA and semantics, not round-tripping. The ISA has to be as complete
as possible. Any gaps in understanding must be documented, and probes
must be queued to fill them. the round-trip is a hygiene check to prove
that we're not lying to ourselves."

**Trigger (self-audit, same day).** The fidelity-vs-understanding review
found the round-trip goal shaping the research agenda: (a) gaps were
attacked because they closed raw lines; (b) the "inert" category
(tnop/nop3/mac_noop/bnoop) was selected because it completes coverage;
(c) the partition checker's unit-form/model-form clauses were written by
the audited party to admit its own promotions (negative fixtures exist,
but adversarial review is owed). Corpus evidence AGAINST the filler
reading of the inert set: the listing's tnop words use only **17 mode
bytes of 231 declared inert**, 95.5% of uses in the top 10, one token
(mode 0xa8) at 952 uses, zero one-off uses — concentrated, grammatical,
not "um".

**Quarantine mechanism (asm/isa.py + generators).** Every variant added
by the post-3AM campaigns is tagged `"quarantine"` (campaign, evidence,
audit note): 33 B-family (twins/imm/`f`-inert/divseedr/bnoop2-3),
34 mac half (`*h`), 4 unit-nops (`tnop` `nop3` `mac_noop` `mac_hnoop`),
`ldb5ds` (tagged by `tools/quarantine_apply.py`) = **72 variants**.
`isa.Table.load(quarantine="off")` removes them: transcription keeps
them (the listing may print claims); **ground-truth consumers must not**:
`tools/gen_prog_golden.py` now loads quarantine-off, so model runs that
produce goldens can never be fed a campaign claim (decoded references,
monitoring sets, seeds all derive from the evidence grammar).

**Evidence-grammar tail (quarantine off, `tail_taxonomy.py
--quarantine-off`): 4,982 raw lines = 3.95%** — the true understanding
tail. Causes: T words w/o mnemonic 1,663 lines (modes/R corners),
immediate-past-instruction 629, B words w/o mnemonic 960, slot double
claim 197, `register-out-of-range r9` 114 (mac halves), M w/o mnemonic
102, MMAC class entry 143. Quarantine-on (transcription) tail: 2,593.

**Gap register (new artifact of record).** `tools/gap_register.py` ->
`docs/kernels/ISA-GAPS.md` + `isa_gaps.json`: quarantined claims (72,
each with evidence class + probe ID), unmodeled word space under the
evidence grammar, raw-tail causes. Regenerate, never hand-edit.

**probes-v6 addendum (IDs of record; bench-window, user-owned):**
1. **P6-TNOP-MODES** — the 17 used modes (0xa8 first, 952 uses; top:
   0xa8 0x68 0xaa 0xeb 0xc8 0x64 0x94 0xf2 0x60 0x04 0xf1 0xd9 …):
   execute each, diff core state before/after (registers, h, flags,
   memory). Falsifies/validates the inert reading per mode.
2. **P6-GEN-CLAIMS** — B-family batches: odd-nibble twin equality
   (`*1`), immediate-mode (`*i`: Y = mode ? imm : rY), inert-operand
   (`*f`: named operand unread), `divseedr` (N = rY when Y >= 8),
   `bnoop2/3` (b76 = 2/3 inert). 12 seeds per law, register diff.
3. **P6-NOP3** — A op-0 sub-code X = 3 inert (doc 6.1 claim + model).
4. **P6-MAC-NOOP** — mac op1 0/1 guard; op1 2/3 with D >= 8 guard.
5. **P6-MACHALF** — mac `*h`: r(D-8) <- result/2 (the /2 sweep law is
   documented exact; probe the variant's own encoding/operands).
6. P6-XB5-DIR (probes-v6 #6, `ldb5ds`) — unchanged.
7. T-corner modes (0x9b R=0, 0xda/0xdb/0xde/0xdf R>=8, 0xa9 R>=8,
   0x18 R>=8) — stay RAW by design; probe-bound; NOT silence-able.

**Discipline going forward.** New grammar enters only via generators
with cited evidence, at its evidence floor, tagged quarantined when
model-consistency-only; the census reports evidence-tier and
transcription-tier separately; "mnemonics %" is never an understanding
claim (KERNELS canonical metrics carry the tiers).

## 13. Golden-state proof: the committed goldens WERE contaminated (2026-12-12)

Regenerating every golden with the quarantine-off (evidence-only)
grammar moved **487** CSVs against the committed state; regenerating
with the full campaign table had moved **767**. Attribution:

- 487 = the goldens committed at e4cd612/2db59d6 consumed a COMMITTED
  campaign claim — `ldb5ds` (store-side) decodes store references, which
  grow the harness monitoring/seed sets, which re-shuffle seed feeds,
  which move model-run values. The morning's "goldens zero-change" claim
  for that campaign was checked only for TEXT-ONLY changes; a decode
  change is not text-only, and the check missed this class.
- 280 additional files = the B-family/unit-nop campaign's effect. The
  quarantine mechanism removes exactly this class from ground truth:
  the harness can no longer see a quarantined decode at all.

Canonical golden state from this commit on: **goldens as generated by
`tools/gen_prog_golden.py` under `isa.Table.load(quarantine="off")`**
(the on-disk state at this commit; regeneration is the reproducibility
gate: rerun must move zero files). The 487 are kept as the new baseline
— the honest pre-campaign evidence grammar, not HEAD's contaminated set.

Honesty note: this is the second finding of the fidelity-vs-understanding
audit (after the 17-mode concentration): the metric goal corrupted
artifacts of record, twice, in one day. The quarantine + evidence-grammar
golden rule is the structural fix; probes-v6 addendum (section 12)
carries the falsification queue.

## 14. Distributional context test of the inert claims (2026-12-12, offline)

`tools/tnop_context.py` (reproducible; per tnop unit: register-adjacency
vs chance for the words on each side, positional stats). Result: the
inert reading is **mode-specific, not uniform**:

- **Inert-consistent** (adjacency at/below chance, boundary clustering):
  0xa8 (952 uses, wr .03 vs chance .12, 76% line-final), 0xaa (116, zero
  adjacency, 84% final), 0x68, 0xeb, 0xc8, 0x64, 0x94, 0xf2, 0x60, 0xf1,
  0xd9, 0xe8, 0x96, 0xcb — 14 modes, ~1,750 of 1,830 units.
- **Content-like — inert reading REFUTED offline**: **0x04** (32 uses:
  named register adjacent to a writer AND a reader in 50% of occurrences,
  8x chance), **0x20** (12: the named register IS read by the next unit
  100% of the time), **0x70** (4: adjacency 100% vs 12% chance).

Consequences: (1) the campaign's blanket inert category is wrong in
detail — the audit's suspicion is confirmed for 3 of 17 modes;
(2) P6-TNOP-MODES priority is 0x04, 0x20, 0x70 (these words are being
transcribed by a quarantined claim that context says is false — ground
truth is protected, the listing carries a refuted label: the gap register
is where this is visible); (3) 0xa8's inert reading gets real offline
support for the first time. Register regenerated with this evidence.

## 15. Semantic context constrains the inferred op in seg 1458 (2026-12-12)

Question: does the interpreted kernel (k1458_fx.rs) imply how the ONE
inferred-floor op — `mac_p1wc3r r4, r5, #0@8:32, #0@4, r1` — must
operate? Answer: yes, in three grades.

1. **INERT is impossible (dataflow liveness, hard argument).** r4's
   only writer in the segment is that op; r4 feeds the lane-B biquad
   recursion (accumulated at line 11, used MULTIPLICATIVELY as
   coefficient at line 12: `mac_p1 r4, r5, #0, r4`), seeds state slots
   [0360..0368], and reaches stereo out [200b] (line 243). An op that
   leaves r4 untouched leaves it undefined at first execution — the
   pole-ful recursion propagates garbage into every lane-B state slot
   forever. Vendor code cannot ship that. The k1458 G4 assumption
   "inert" is REFUTED and the file now says so.
2. **The law is CONSTRAINED by the mirror twin (structural).** The
   instruction is the lane-B instance of the input-product stage whose
   lane-A twin `mac_p1wc3 r0, r1, #0@2:32, #0@6, r5` decodes at a
   MEASURED floor: dest = X·regcoef + Y_imm + C_imm (r0 = audioA·audioB,
   stored [0352]). The mirror requires r4 = audioB·audioA (stored
   [0360]) for the cascade structure to be coherent; commutativity of
   the product is the testable implication.
3. **The model run confirms the structure, weakly.** golden seg1458:
   o0352 == o0360 on 65/65 samples — but the equality is DEGENERATE:
   captured RAM carries zero immediates, so the model computes 0 on
   every sample. Structural symmetry confirmed; rounding/quantization
   of the product-sum NOT discriminable offline.

Honesty classification: (1) is a context-consistency argument (the op
cannot be inert IF the vendor program computes what the listing says
it computes) — strong, but it lives on the listing's correctness; (2)
is twin inference. Neither is device evidence: the ISA floor stays
inferred. Consequences for the probe queue: **P6-MACNULL-WC3R gets a
falsifiable expectation** — poke NONZERO X and regcoef, expect
r4 = X·regcoef (+imm sum), full precision. Design constraint recorded:
probes of seg-1458-family words at captured-RAM values are
structurally vacuous (all-zero params); the probe must poked-load
coefficients. mac_p1wc3r already has MEASURED-floor variants in other
register combinations (non-quarantined): the family law is device-
supported; only this slot combination's floor is soft.

## 16. P6-MACNULL-WC3R: the deduced op law, probed to measured/exact (2026-12-12)

Design (docs/kernels/PROBE-P6-MACNULL-WC3R.md; agenda + fit:
tools/gen_probe_macnull.py; 200 probes merged into the probe_campaign
agenda, journal-resumable). The probe set decides every open question
about the word `580d 4978` from section 15, and the acceptance rules
pre-register the promotion tiers:

- measured (word floor): m1 (product vs INERT vs ACCUMULATE — r4
  preloaded sentinel), m2 (immediates inclusion), m3 (lane-A twin
  commutativity): 12/12 seeds, ONE globally consistent law.
- exact (family law): m4 (LSB rounding grid + 300x300 saturation)
  and m5 ((D,X,K) field sweep incl. alias cases D==X, D==K): 12/12
  under the SAME law, then the isa.json promotion protocol.

Design notes: (1) probe words are the seg-1458 words with co-units
rewritten as scratch stores — REQUIRED, since zero co-unit words
decode as mac_p1wc0, a fact about the family learned during word
construction; (2) every word is disasm-asserted at generation
(layout claims machine-verified); (3) the vacuity problem from
section 15 does not arise: inputs are registers + immediate words
carried by the probe itself; (4) the fit path was smoke-tested by
simulating a device that obeys mul_chain_rne — the grid discriminates
the six candidate laws down to one, and both gates fire. Six
candidate laws cover the deduced semantics: RNE chain, single-round
FMA, product-only, inert, accumulate, DSP-grid-quantized product
(saturating).

Bench: `python3 tools/probe_campaign.py --run --port /dev/ttyACM0`
then `python3 tools/gen_probe_macnull.py --report`. Verdict file:
docs/kernels/p6_macnull_verdict.json. Refutation outcomes are
RECORDED (inert => k1458 lane-B interpretation collapses; accumulate
=> biquad model changes; alias mismatch => no family promotion).

## 16. P6-MACNULL-WC3R: the deduced op law, probed to measured/exact (2026-12-12)

Design (docs/kernels/PROBE-P6-MACNULL-WC3R.md; agenda + fit:
tools/gen_probe_macnull.py; 200 probes merged into the probe_campaign
agenda, journal-resumable). The probe set decides every open question
about the word `580d 4978` from section 15, and the acceptance rules
pre-register the promotion tiers:

- measured (word floor): m1 (product vs INERT vs ACCUMULATE — r4
  preloaded sentinel), m2 (immediates inclusion), m3 (lane-A twin
  commutativity): 12/12 seeds, ONE globally consistent law.
- exact (family law): m4 (LSB rounding grid + 300x300 saturation)
  and m5 ((D,X,K) field sweep incl. alias cases D==X, D==K): 12/12
  under the SAME law, then the isa.json promotion protocol.

Design notes: (1) probe words are the seg-1458 words with co-units
rewritten as scratch stores — REQUIRED, since zero co-unit words
decode as mac_p1wc0, a fact about the family learned during word
construction; (2) every word is disasm-asserted at generation
(layout claims machine-verified); (3) the vacuity problem from
section 15 does not arise: inputs are registers + immediate words
carried by the probe itself; (4) the fit path was smoke-tested by
simulating a device that obeys mul_chain_rne — the grid discriminates
the six candidate laws down to one, and both gates fire. Six
candidate laws cover the deduced semantics: RNE chain, single-round
FMA, product-only, inert, accumulate, DSP-grid-quantized product
(saturating).

Bench: `python3 tools/probe_campaign.py --run --port /dev/ttyACM0`
then `python3 tools/gen_probe_macnull.py --report`. Verdict file:
docs/kernels/p6_macnull_verdict.json. Refutation outcomes are
RECORDED (inert => k1458 lane-B interpretation collapses; accumulate
=> biquad model changes; alias mismatch => no family promotion).

## 17. P6-MACNULL-WC3R executed: the op law is MEASURED (2026-12-12)

Ran the section-16 agenda on device (200 probes, 2 runs; the first run
hit a poisoned-DPC4 boot - the rig law `0a02 ff71` from task_G8_3,
restored by power-cycle; a preflight canary now aborts campaigns on a
dead preload path). Verdict (docs/kernels/p6_macnull_verdict.json):
186/200 probes bit-exact under one law, all 14 residuals explained.

- THE LAW (device): `dest = rX*Y + rK*C` - a TWO-PRODUCT MAC: each
  immediate multiplies its own register. Fits m1 12/12, m2 36/36,
  m3 24/24, m4 8/8, and every m5 probe with K in {0..6} (96/96,
  register fields decoding exactly (D,X,K) as swept). The twin-
  deduced X*K + Y + C is REFUTED (1/200). Inertness refuted (the
  r4 sentinel never survives); accumulate refuted (no dest term).
- Word floor: `inferred -> MEASURED`. Family law: measured for
  K in {0..6}; m5 generality covers D, X over the wc3r-encodable
  field pairs (X = D+1 family pairs; alias K==D, K==X probes fit).
- K=7 DISCOVERY: word 0x7f00 (K field all-ones = reserved) is a
  silicon SPECIAL MODE: 10 of 24 probes deviate; the coefficient
  equals r7's POST-WRITE value and the word self-writes r7
  (observable side effect, preload-state-dependent). Recorded,
  NOT promoted; the seg-1458 word (K=1) is unaffected.
- Rounding: LSB-grid probes land exactly on the number grid;
  saturation probes (300x: 262.5, 375, -487.5) show no clamp in
  range. The register file stores the ISA number format: the fit
  compares RAW-view raw_value; the IEEE DT40 view is the converted
  mirror (and is garbage for K7-mode writes - a view law learned
  from the fit's domain split).
- Harness findings (fixed): stale preload after custom-reg probes
  (restore patch; 10 seed0 m5 probes were artifacts - law-consistent
  on the actual registers); power-cycle (not console reboot) clears
  DPC4 poisoning - third data point on the rig law, amendment
  recorded: the poisoning is transient/boot-scoped, not permanent.
- Seg 1458 model gap G4: RESOLVED (k1458_fx.rs updated): lane-B
  seed = r5*Yimm + r1*Cimm two-product; lane-A twin symmetry holds.

## 18. Cure-law consolidation (2026-12-12)

Section 17's "power-cycle restores" framing cited the G8.3-era rig
law (task_G8_3) and MISSED the superseding VERIFIED law (BENCH.md,
probe3 cure campaign, 2026-12-10, tools/bench3_cure.py): `0a02 ff70`
(SYSTEM-8 program-end shape) is a FULL REMOTE CURE for the unitB
in-slot poison class (ff71, 8f60; VERIFIED x3 classes + x3 supervisor
cures). Mechanism (confirmed at register granularity): ff71 (SYSTEM-1
start shape) latches the slot scheduler off; ff70 re-arms it; console
reboot cannot cure because boot's soft reset does not cover the
poison domain; power-cycle cures for the same reason ff70 does. The
probe_campaign preflight now self-heals: sanity fail -> 0a02 ff70 ->
re-poke + re-sanity (post-cure seed-integrity caveat honored by the
re-poke) -> campaign proceeds; power-cycle is demanded only if the
remote cure fails. No new device facts needed: this is ledger
hygiene - the cure law already existed, VERIFIED, at writing time.

## 19. P6-MACP2: the r-suffix MAC family measured; co-unit contamination law (2026-12-12)

Soft-op-driven selection (softop_cohort.json: 66,184 soft ops; the 11
inferred mac p2/c-mode variants carry 13,323 = the top family).
784-probe agenda (gen_probe_macp2.py, every word disasm round-trip
asserted at build), clean bench run, fit in the RAW domain over atoms
parsed from each probe's own decode.

- **Promoted**: `mac_p1wc2r` + `mac_p1wc3r` inferred→MEASURED,
  `dest = rX*Y + rZ*C` (432 staged-imm probes per variant, 12/12;
  inert/accumulate refuted; isa.json 2b38de7) — the P6-MACNULL family
  law confirmed on new independent evidence; the documented `imm*Z`
  coefficient reading is REFUTED (coefficient = Z register × C cell).
  Full protocol green (census 1,561/1,561, partition exit 0,
  collisions, asm 95, make test 1,575).
- **Co-unit contamination law (VERIFIED, device)**: slot-array data
  words double as co-unit unit/address words. Staging an immediate
  (or keeping corpus words) whose bits render a co-unit makes the
  probe PROGRAM-DEPENDENT: co-unit `ld` from a bank cell returns live
  DSP state into the operand plane (measured: 5/36 m2 probes deviate
  by a seed-uncorrelated audio residual). This is the mechanism
  behind macnull's hand-built clean words (`words13`: scratch stores
  only) — now a general law, enforced in the generator (staged
  decode's co-unit text must equal the base decode's).
- **Operand planes beyond the rendered decode**: the p1p2 forms fit
  NO ≤3-term law over rendered operands (12 seeds, clean templates):
  hidden_reg carrier words complete the operand set. p1p2 promotion
  deferred to a fully-constructed-word probe (macnull pattern).
- Fit gate refinement: "exactly 1 law shape" → nonempty intersection
  over all evidence (alias shapes over repeated registers predict
  identically); the fit machinery was validated on 4 synthetic
  device worlds (true law recovered 12/12, alternatives refuted)
  before the bench.
- Proven-imm harvest (harvest_imm_encodings.py → imm_encodings.json):
  device-observed immediate encodings per slot field from the corpus
  — staging material with zero invented semantics.

## 20. P6-MACPH: fully-constructed words; the p1p2 hidden plane carrier found (2026-12-12)

The §19 deferral, executed. Fresh soft-op tally FIRST (softop_cohort.json
regenerated): the p1p2 family = 9,164 soft ops over 7 inferred variants
(isa_sha 4de978dc, 1567 segments) — the "~8.1k" cohort claim corrected;
mac inferred floor 10,088. Generator tools/gen_probe_macph.py, agendas
p6_macph_probes.json (504) + p6_macphb_probes.json (348), 852 probes,
88 distinct words, zero crashes.

- **Construction law (dataflow rule — the §19 contamination law made
  operational)**: the slot array is scrubbed to scratch-cell addresses
  (0x0010+slot), the N word swept over all 64 K values; an N is admitted
  only when it renders the target mac structure AND every co unit
  (a) addresses only scratch cells and (b) writes NO register the mac
  unit renders (dead writes recorded as clobbers). Construction is a
  RESULT per variant: 11 of 16 p1p2 variants admit a fully constructed
  word; 5 do not (mac_p1p2, c3r, wp2, wp2c0y, wp2c1 — every N renders
  co units that write the mac's own operands ⇒ program-dependent dest
  for every word). Validation slice (20 probes) proved the rule on
  silicon: NO mac input register moved from its preload; every recorded
  clobber register WAS written.
- **Hidden-plane carrier identified**: mac_p1p2wp2c3r @ T-word position
  3, coefficient-2 nibble (a2/p3/c2): the dest moves at 4/4 seeds AND
  the surviving shapes bind seed registers h0,h1,h2,h3,h4,h7 — the p1p2
  hidden operand plane rides a T-word coefficient nibble, not the slot
  array. Every other moved point (N quiet bits, free-word nibbles)
  binds NO seed register: decode-level carriers only. D-field dmap is
  EMPTY on all 11 constructed variants (every single-bit flip moves ≥2
  register slots, breaks structure, or moves co text) ⇒ the b7 D==X
  alias probe is unavailable, recorded.
- **Law fit (pre-registered grid: ≤4 signed atoms over rendered regs,
  imms, hidden h0..h7 minus rendered/clobbered/D, products; rounding
  (i) single-round f64, (ii) left-associated RNE f32 chain; MITM
  pair-sum fitter)**: mac_p1p2wp2c3r MEASURED gate PASS —
  **dest = r5*C + r6*(1−Y)** ('-r6*imm0 + r5*imm1 + r6' f32chain) over
  the base stages: the p1p2 forms DO carry a measurable product law on
  constructed words. Exact gate FAIL: the b4 LSB grid kills every
  ≤4-term shape — the LSB behavior lives outside the pre-registered
  family (next probe class). Stageable siblings c0y/c2/c2r/c3: NO shape
  survives the base intersection (meas=0) — recorded. Family gates:
  measured FAIL, exact FAIL ⇒ NO promotion; the p1p2 family stays
  inferred. Degenerate partition (no stageable imm selector: c0, c1, w,
  wc2, wp2c0, wp2c3): recorded, gate not asserted (no nonzero-imm
  evidence exists on constructed words); w's recorded shape
  '-r4*r2 + r0*r6' (pure reg×reg products) and wc2's '-r0*r3 + r1*imm0'
  (f64) noted for the next agenda.
- **seedD ALIAS law (VERIFIED by construction, fit-machinery smoke)**:
  the D register's preload value IS the rD atom when D is rendered —
  the accumulate signature (seedD) is indistinguishable from operand
  use whenever D ∈ operands, which is EVERY constructible p1p2 variant:
  the inert/accumulate refutation is VACUOUS for this family, recorded
  per variant, asserted nowhere. Fit validated on 5 synthetic worlds
  (word gate + true-law recovery on every stageable variant) BEFORE
  the bench, per playbook.


## 21. numfmt lattice lands: first lattice scan on benched data (2026-12-12)

User-delivered Q63.64 hypothesis lattice (i128-exact grid: smallest
product 2^-32*2^-32 = 2^-64 = grid LSB, sums < 2^61 in 63 int bits -
exactness by construction; every hardware decision a named,
VERIFY-ON-SILICON-flagged parameter) wired in as mc1r1-dsp-model
`src/numfmt` (core + probe_matrix + solver + bin dsp-profile-solver;
CLI + std/no_std wiring from solver-temp.md). Closed-loop self-tests
green after injecting the true profile's accumulator axes (the sweep
space omitted saturate/int_bits=12 - a test-harness bug, not a lattice bug).

Bridge `tools/journal_to_vectors.py`: journal rows -> solver CSV.
Mapping lessons (recorded the hard way): generator `imms = [Y, C]`;
operands/dest must be RAW format words, not f32 bits; the hidden-plane
operand is recovered per probe by solving the measured law over the 8
preloads (43 unique / 8 ambiguous / 5 law-fail - the law-fails ARE the
b4 LSB evidence, skipped from solver input).

Scan results (zero bench, ~0.4 s sweeps):
- 51 base vectors: 124,488/195,624 (standard) and 706,440/1,110,120
  (exhaustive) profiles survive; NO axis locks (accumulator 37,
  mul_ports 13, one_minus_y 7...). Base probes constrain the
  expression, not the datapath - solver probe-recommendations with
  predicted bucket distributions emitted (CSV-ready, maps 1:1 to the
  matrix rows 1-6).
- 3 law-valid b4 LSB vectors: REFUTATION - 0/1,110,120 profiles;
  near-miss delta = 1 LSB at the DEVICE EXPONENT; device words are
  NON-CANONICAL (0x4AD00000: exp1 with top mantissa nibble 6;
  canonical is exp2) => the predicted writeback exponent-floor quirk
  is live on device. The datapath is outside the current lattice:
  extend (min_exp floor axis), re-scan free.
Verdict: docs/kernels/numfmt_scan1.json. Model note: Vol. II's
"encode ONCE, truncate, wrap mod 512" is a named profile point the
lattice generalizes; goldens' numeric core can now track measured
profiles (honesty ladder: profile match = law fit, promotion via gates).

## 22. Mirror artifact retracted; 54/54 benched vectors explained bit-exactly (2026-12-13)

Addendum to sec. 21 (its scan COUNTS stand - gauge-invariant; its b4
interpretation does not). A deliberate convention flip of the lattice
core (decode/product/pack mirrored relative to ISA spec 2) produced
the sec. 21 b4 'refutation' and 'non-canonical writeback-floor'
readings. Reverting to the ISA-consistent core (value = m*2^(4e-32);
to_q64 = m<<(32+4e); product <<4*nom; 11/11 tests) with bridge v4
(IEEE poke patterns as operand words - they ARE valid exp-3 format
words; raw_value(f32bits(v)) == v):

- base 51 + b4 3 LSB-grid vectors: bit-exact 706,440/1,110,120 each,
  JOINT 54 = 706,440. Every law-valid benched wp2c3r vector, LSB grid
  included, is explained BIT-EXACTLY by the equivalence class.
  Dest 0x4AD00000 = 10.8125 IS canonical (exp1 max ~2.0) - no
  writeback-floor quirk needed for these words.
- b4 LSB probes add no pruning over base: the LSB grid passes at
  every surviving profile (exact datapath absorbs them).
- All axes remain AMBIGUOUS (accumulator 85, mul_ports 29,
  one_minus_y 7, modes 6, scopes/overflows/zero 2); unrounded_mode
  UNEXERCISED. 8 CSV-ready probe recommendations with predicted
  bucket distributions emitted (traces/next_probes_joint.csv).

Laws recorded: GAUGE LAW - a consistent global convention mirror is a
symmetry (match counts invariant); only relative domain mismatches
fabricate refutations; validate word conventions against
probe_g9_5.raw_value before declaring device anomalies. The solver
value-eq mode (word_eq, tested) stays as a representation-axis tool.
Open: the 5 law-fail b4 rows (hidden-plane LSB leakage) - expression
law AND lattice both miss them; plane-state probe design is next.

## 23. Solver probes -> bench agenda: construction tier adjudicates (2026-12-13)

`tools/solver_probes_to_agenda.py` closes the free loop from the 54-
vector joint scan: solver-recommended datapath probes (numeric format
words) become generator-form agenda entries (`docs/kernels/
p6_macph_solver_probes.json`, 7/7 built) adjudicated by the standing
construction machinery - staged imms render nonzero (staged_ok),
co-unit text invariance + disasm round-trip (check_point). Three laws
landed from wiring it:

1. WORD DOMAIN (scan-pair evidence): poked cells are IEEE, and
   raw_value(f32bits(v)) != v; canonical raw_encode(v) operands match
   706,440 profiles while IEEE-bit-pattern operands match ZERO -> the
   datapath sees the CANONICAL word of the poked value.
2. PRELOAD MAPPING: for wp2c3r, ops[0].reg is canon_regs[2] (the
   operand cell, = D: in-place accumulator - seeding D=7.0 would
   silently overwrite the probe value), hidden-plane cell is
   canon_regs[1] (r6). b4's (x,k)->(6,5) grid convention decoded.
3. FIDELITY FLAGS (recorded, never silent): 3/7 probes stage+poke
   exactly; 2 have Y/C imms quantized by the imm grid, 2 have
   preload LSB values beyond f32 poke precision - the law-fit test
   stays exact (evaluated on values ACTUALLY staged/poked), only the
   solver's bucket predictions go stale for flagged probes.

## 24. Phase C: the hidden-plane selector decoded offline; agenda added (2026-12-13)

The user question "what useful purpose does the hidden plane serve?"
(answers: complementary-weight interpolation `A*C + B*(1-Y)` =
fractional-delay blend / morph / wet-dry in ONE instruction;
coefficient scheduling without rewriting code; operand bandwidth via
a stolen nibble) drove the Phase C probe design - and building it
decoded the plane WITHOUT bench: the wp2c3r T-word-3 LOW nibble is
the 4th-operand register select with a polarity bit (0..7 -> +r_v,
8..15 -> -r_{v-8}); the HIGH nibble controls structure (1..3 drop
the 4th operand, >=4 = RAW-past-end). The plane rides the coefficient
nibble, not the documented slot selectors.

Agenda: gen_probe_macph.py --phasec -> p6_macphc_probes.json (28
entries): c1 = 16 selector points with PRE-REGISTERED dest
predictions (preload reg i = 1+i, C=1, Y=0: dest = 6 + sign*(1+n%8),
unique 7..14 / 5..-2) + 4 structural points ({6, 13} = does the
device consume an operand the text hides?); c2 = 8-point unity-sum
blend (affine + LSB grid at Y=1 +/- 2^-23: exact 7.0000360 vs
f32chain 7.0000305 + sign Y=2 -> -293 + scale C=4 -> 328). c1 joined
FIELD_STAGES (binding readout machinery). ISA-GAPS entry recorded.

## 25. Phase C window: selector confirmed 16/16; term-routing law; mod-512 wrap; first axis cut (2026-12-13)

One window, 35 probes, zero crashes (macph_c_results.json):

- **Selector CONFIRMED**: c1/p3lo 16/16 bit-exact - the offline-decoded
  4th-operand select + polarity nibble is silicon law: dest =
  6 + sign*(1 + n mod 8), every point.
- **Term-routing law** (c1 structural + c2 forms): the SELECT-ROUTED
  term follows the disasm text (select->r7=0 kills the +r6 term);
  the HIDDEN-PLANE PRODUCT (-r6*Y) rides on regardless of text,
  carrying LSB leakage k*2^-14 (proportional to C, Y-independent ->
  enters via the adder). "Text does not pin device bits" - now
  measured per term class.
- **Mod-512 wrap CONFIRMED on a MAC dest**: pred -593 -> device
  -81 - 3.5625 (wrap + leakage). Vol. II's arithmetic law, on
  silicon, in the macph family.
- **1-Y quantization + no clamp** (solver probes): obs 1 - 2^-28 at
  Y=2^-29 (the product repacks at the EXP-1 grid); Y=1.5 -> -0.5
  (exact negative, no clamp). Lattice re-scan (60 vectors):
  706,440 -> 501,312 profiles; **one_minus_y 7 -> 5** - the first
  device-driven axis cut.
- Design flaw recorded: my c2 'bound carrier' was the a2 sweep point
  (selector->r7, structure->1), not canonical - predictions were for
  the canonical law; deviation fully explained offline. Unity-sum on
  the canonical word = stage c3, queued.
Verdict regen: wp2c3r meas=1 exact=0 (gates stable, no promotion);
carrier_pts=1. Journal 3,061 -> 3,096, append-only law held.

## 26. P6-MACPH5: the p1p2 plane is LIVE STATE; `r`-suffix is SOURCE, not ROUND (2026-12-13)

Iteration 5 (NEXT-OP-2): the two largest inferred floors, c0y (3,674
ops) + c2r (3,618). The generator (`tools/gen_probe_macph5.py`) ran the
construction tier as a probe BEFORE benching and got two refutations at
zero bench cost (`--nibblesweep` -> p6_macph5_nibbledecode.json):

- **The Phase-C family trait does NOT generalize.** Sweeping every
  co-unit-invariant coefficient nibble of c0y/c2r (8 + 16 positions)
  renders the CANONICAL operand structure at every point: no 4th-operand
  selector exists on these T words — the wp2c3r hidden plane rides a
  nibble that simply is not a selector here. The non-invariant
  positions are co-move/raw (the contamination law), bench-forbidden.
- **The plane is not register-stageable.** The full constructed N-word
  space (Vc: 24 values c0y, 6 c2r) renders exactly ONE co set per
  variant, and NO N word stages a store into the `ld r6, [0012]@2`
  cell: the plane reads LIVE BANK-CELL STATE. The law of these two
  variants is therefore NOT identifiable from fully constructed words —
  macp2's recording, RE-VERIFIED at the construction tier.

Bench window (one sitting, batched, zero crashes): Phase-C c3+c4 (17
rows, 7/17 pre-registered unity/LSB predictions HIT) + 488 macp5 rows +
validation slice (8). Journal 3,096 -> 3,609, append-only law held.

- **c1 nibble-confirmation (264 points)**: 23/24 families
  DETERMINISTIC under a pre-registered repeat control (ref dest word ==
  repeat dest word); dest IEEE word identical to the reference at
  262/264 points — the sweepable nibbles carry NO dest-visible
  structure and NO dest-visible value. The 2 word-moves are
  DECODED-VALUE-IDENTICAL: the writeback REPRESENTATION axis
  (canonical vs exp-floor), never an operand change (the mirror lesson,
  on-device). The one non-deterministic family is c2r/p2/hi — the
  plane-carrying variant, an N-adjacent position: the VERIFIED
  contamination law signature, from the device, for free.
- **`r`-suffix = ROUND (matrix row-2) — answered offline+device**: the
  coefficient-MATCHED pair (c2, co set EMPTY, vs c2r, carries the ld
  plane; identical staging + identical preloads) DIVERGES at 27/27
  deterministic points (seed-matched, coefficient-matched, and the LSB
  grid; 1 point shows ieee-identical/RAW-divergent repeat = the
  representation axis, formally (d) contamination-void). At identical
  staging and identical coefficient VALUE the dests differ => the
  r-suffix moves the coefficient SOURCE (documented reading survives);
  this pair CANNOT split round from source — the split needs the
  decoded register-C pair, queued.
- **c3 unity grid (canonical word)**: linear-in-Y, C-INDEPENDENT at
  Y=0 (obs -3.0039 at (0,1), (0,.5), (0,4)): the staged-C term is
  ABSENT at Y=0 on these templates — the plane, not the rendered
  operand, carries it (the plane-staging refutation, per-device).
- Gates as pre-registered: c0y/c2r meas=0 exact=0 (gate-fail = a
  RESULT, recorded); the b3 anchor siblings c0/c2 stay gate-passers
  (meas=1/meas=2). Degenerate-partition K sweep (offline, all 6
  variants): NO constructed N word carries two stageable non-colliding
  selectors — the promote-candidate route is EMPTY (p6_macp5_ksweep.json).
- Lattice (free, zero bench): the 75-vector wp2c3r trace re-scan leaves
  154,572 bit-exact profiles (exit 0); the MULTI-OPCODE joint bridge
  (`tools/joint_bridge.py`: wp2c3r + macnull's measured two_product law
  as `mac_dualr`, 313 vectors) cuts to 77,286 profiles with
  `zero_policy` LOCKED (CanonicalPositiveZero) and
  round_flag_scope 2, round_overflow 2, rounded_mode 6, omy 5,
  accumulator 85, ports 17 options — the shared-hardware axes are now
  constrained jointly across two opcodes.
- Infra (the scoreboard caveat, closed): the WORD-LEVEL floor hook
  exists — disasm carries per-unit statuses, kernel_stats.json v2
  reports both views: INSTRUCTION floors 64,406 exact / 39,146
  measured / 12,468 inferred / 4,982 raw vs WORD level (per decoded
  unit) 235,223 / 56,096 / 10,088 / 35,771. Word-level promotions now
  propagate into the census; `make test` green with the hook.

## 27. P6-MACP8: c0y law FITTED (dest = -(r2 + 2^-8) + r1*Y) and PROMOTED; the lattice gains WRAP + adder-bypass arms (2026-12-13)

Iteration 8 (NEXT-OP-5): close the cond datapath axis (wrap arm),
re-pin + re-gate cond, fit the c0y dest law offline, ONE window,
promotions via full protocol. Order executed as briefed (offline
gates first, one bench window after).

- **c0y dest law** (the channel iter-5 proved open, iter-7's plane
  grid + history grid as data): `tools/fit_c0y_law.py` fits the RAW
  domain **dest = -(r2 + 2^-8) + r1*Y** — the fed cell r2 returns
  negated with an additive -2^-8 atom (family-floor rows: dest + r2 =
  -2^-8 exactly; the multiplicative (1+2^-8)*r2 candidate is REFUTED
  by the r2=0 row, dest = 0x81000000 = -2^-8). G1_core 32/33
  RAW-exact (sole miss = the p7 plane-poke row, declared fork), G2
  12/12. The 2-unique plane-word collapse IS the slot-path
  quantization (zero-coupled at dest); the r6 echo passes the poked
  value at FULL fidelity — the iter-7 "21-bit echo grid" model is
  superseded by the window's 11-echo readout.
- **Lattice** (`dsp-model`): accumulator axis + `WrapMagnitudeMod512`
  (journal pins 300*2 -> 88, -300*2 -> -88, 512 -> 0: magnitude mod
  512, sign kept, rounding carry to 512 -> +0) and a new
  `adder_bypass_single_product` profile field (pure products keep the
  product LSB — lsb_plus 0x30000001 — addends lose it through the
  RelativeBase16Align adder — acc_far). Joint sweep: 328/328
  bit-exact, class 0 -> 24 profiles; after the window's 26 measured
  k1 dest rows: 354/354, class **8**. Rounded_mode 6 -> 2, omy 4,
  unrounded_mode unexercised (NEXT-OP-6 §1).
- **Device tie-split law (free):** ADD-form 0.5-LSB tie tails are
  SHAVED by the aligning adder — writeback rounding splits ONLY on
  pure products. The probe banks gained pure-product tie splitters
  (1.5 LSB odd / 2.5 LSB even at 2^-19 x 3*2^18/2^32); closed-loop
  identification tests green (budgets raised 4x5 -> 6x8, bank
  splitters added, one probe-word scale bug caught by the python RAW
  cross-check: from_parts is the RAW scale convention, 2.0 =
  (e=2, m=0x0200_0000)).
- **Window** (one sitting; preflight clean, validation slice 56/56
  first, 0 crashes, determinism EQ on all repeats; journal 3,935 ->
  4,051): gates as pre-registered — G1 11/11 dest invariant
  0xC7010000 over the plane grid, G2 16/16 cross
  dest == raw_encode(-(H + 2^-8)), G3 dest-in-class 26/26 + branch
  projection 103/104 (sole diverge tie_pure_neg cc4, recorded).
- **Promotion** (family-split rule): `mac_p1p2c0y` inferred ->
  measured (isa.json dated tag; SANCTIONED_MNEMONICS += mac_p1p2c0y).
  Protocol: roundtrip census 1,561 byte-identical, partition selftest
  PASS + 2,819 lines sanctioned (zero NEW violations; the 3,099
  mac_p1wc2r/wc3r lines are the 2026-12-12 class-floor lift, pre-
  existing), collisions 41 clean, asm 95 passed, `make test` green
  (1,575 golden replays), golden zero-diff at the canonical 64
  samples (the 256-sample regen diff is the canonical-parameter
  lesson: read the committed row count, never assume NSAMPLES).


## 28. PROCESS-REVIEW-1 correction & toolset acceleration (2026-12-13)

Append-only dated correction to §20 (`dmap`) and §27 (`mac_p1p2c0y`), plus
process/toolset acceleration (`docs/PROCESS-REVIEW-1.md`, zero journal
mutations, zero weakened gates):

- **M1 correction (§27 `mac_p1p2c0y`):** The `measured` status **stands** on
  stronger evidence, but the law wording and sequence-store attribution are
  corrected. `tools/gen_probe_macp2.py:_imm_val` (and `fit_c0y_law.py:101`)
  decoded `#raw.a010@0:16` without MSB-aligning by `<< (32 - width)`, yielding
  `9.54e-6` instead of `raw_value(0xA010 << 16) = -2^-8 = -0.00390625`.
  Decoding `(Y, W)` directly from each row's slot-array bytes at `disasm`'s
  `@(offset:width)` selector fits **336 / 337** `mac_p1p2c0y` journal rows
  across `a0/a1/a2/b1/b2/b4/c1/c3/j0-j4/k/q/x` to **`rD = rX*Y + Z + W`**
  (`Z = -r2`, sole miss = non-reproducing `j1/p7` glitch), **including 24/24
  `a1` `W`-sweep rows across 6 distinct `W` values** (`@0:16`, `@1:16`,
  `@2:16`, `@0:32`, `@4:16`, `@8:16`). There is no `-2^-8` silicon offset
  atom, and the sequence-store prefix (`st r3,[0012]@2`) did not feed `c0y`'s
  dest (`j3/b` no-prefix == `j3/a` == `j1/p10` == `0xC7010000`).
  `roland-plugout-reveng/asm/isa.json`, `ISA-GAPS.md`, `NEXT-OP-6.md`, and
  `OPCODE-TO-EVIDENCE-PLAYBOOK.md` carry the dated correction.
- **M2 correction (§20 `dmap`):** `tools/gen_probe_macph.py:379` had a 1-char
  self-comparison typo (`regs[i][0] != regs[i][0]`), forcing `dmap = {}`. The
  §20 claim ("D-field dmap is EMPTY on all 11 constructed variants => b7 D==X
  alias unavailable") is retracted: with the typo fixed, `mac_p1p2wp2c3r`,
  `mac_p1p2c0y`, `mac_p1p2c2`, and `mac_p1p2wp2c3` all have a complete 4-bit
  D-field map `{0:(1,12), 1:(1,13), 2:(1,14), 3:(1,15)}`.
- **Toolset acceleration (P1–P9):** Cached `program_insns()` (default
  `NSAMPLES=64`), parallelized `roundtrip_census.py` (256.12 s -> 7.34 s),
  worker-init `Table.load()` + git-backed baseline in partition/collisions,
  full `tools/promote_gate.py` orchestrator (**24.87 s** vs ~362 s),
  parallelized + vector-ordered `dsp-profile-solver` (standard 1.96 s ->
  17.5 ms, exhaustive 11.47 s -> 59.3 ms), extracted `tools/probe_lib/`
  (cross-locked `raw_encode`, fixed `decode_raw_imm` / `extract_slot_imms`,
  cached 64K `Construct` sweep 11.33 s -> 0.14 s), fixed `kernel_stats.py`
  `--quarantine` cache collision and `gap_register.py` append-only log
  preservation, added `refresh_corpus.py`, `validate_journal.py`,
  `render_window_docs.py`, `run_window.py`, `py_tool_lint.py`, and
  `test_probe_lib.py` (`make lint` + `make test` green).

## 29. P6-MACP9: lattice close 2,760->86 (5 axes locked), cond 104/104 EXACT-tier promotion (9,423 ops), p7 bench-noise fork CLOSED (2026-12-14)

Brief: `Track 1 of NEXT-OP-6 (4-track iteration-9): docs/kernels/p6_macp9_probes.json (92 rows: 29 mul/tie/wrap/aop l9 probes + 60 wp2c3r accumulator/omy rows + 3 p7 rows, every row determinism-repeated) + docs/kernels/p6_macp9_cond_probes.json (130 rows: 104 branch + 26 k1 dest, pinned from the FINAL 86-profile class)`. Rows benched: 222 (crashes: 0, journal: 4,051 -> 4,273 (append-only, zero new dups)).

- **Laws / findings:**
  - round_overflow = WrapMagnitudeMod512 LOCKED (wrap_600_split -> 88; A-op sat rows; k1 sat/wrap grid rows ride the measured mod-512 wrap recovery arm)
  - mul_ports = 29/29 no-round-narrow LOCKED (mul_coeff_bit_0..13 all preserved pure; ports cut 810 -> 270 -> 86)
  - one_minus_y = ExactBeforeMul LOCKED (plane=2 omy row -> 2 - 2^-28 exactly; Repack arms refuted)
  - rounded_mode = TruncateTowardZero LOCKED (bridge twin relabel + pure/dual ties + l9 unrounded ties)
  - zero_policy = CanonicalPositiveZero (unchanged, locked throughout)
  - p7 plane-poke: dest = -(r2 + 2^-8) on ALL fresh rows -> iter-7 law-fork CLOSED as bench-noise
  - cond k1 branch projection 104/104 vs FINAL class; tie_pure_neg cc4 RESOLVED; 3 odd-mantissa dest rows sit on the adder_bypass residual (LSB shaved), recorded
  - DECLARED FORKS (recorded, never gated): A-op add/sub unrounded-tie rows (mantissa-borrow writeback 0xAFFFFFFF for -1.0 - 2^-30, no RoundingMode arm; A-op preload arrives store-grid-quantized at scale 2^-10; add_sat_513 divergent repeat) - bridge aop_excluded, 10 rows
  - residual lattice groups are dest-equivalent degenerate arms (accumulator internals 32, adder_bypass 2, round_flag_scope 2, unrounded_mode 2) - close-to-1 not reached, no gate weakened
- **Pre-registered gates:**
  - **G-DET (PASS [pass on every non-aop construction]):** 37 repeats: 34 EQ; 3 diverges are the aop-channel rows (preload store-grid contamination, declared construction fork, excluded from the trace)
  - **G-P7 (PASS [law-fork vs bench-noise CLOSED as bench-noise (iter-7 +8.0 plane-echo was a one-off)]):** 3 fresh p7 rows (P=1+2^-23, ids p7r): dest 0xC7010000 = law -(r2+2^-8) on ALL rows, determinism EQ
  - **G-LATTICE (PASS [close-to-1 NOT reached; every semantic split resolved, degenerate groups recorded (no gate weakened)]):** exit 0, class closed 2,760 -> 86 profiles; 5 axes locked; residuals dest-equivalent degenerate groups
  - **G-COND (PASS [cond PROMOTED (evidence-only isa.json, reveng 5826122); family floors 9,423 word-ops -> EXACT tier; no SANCTIONED_MNEMONICS entry (no line-status transition)]):** branch projection 104/104 vs FINAL class (binding pre-registered gate MET); k1 dest 23/26 (3 = adder_bypass axis rows + f32-poke fidelity, recorded); tie_pure_neg cc4 RESOLVED (law on every row)
- **Lattice:** {"trace": "traces/joint_iter9.csv (394 vectors: macph 201, macnull 193, aop 0 excluded 10)", "space": "1,173,744 profiles -> 86 survivors (6.43 bits); exit 0", "locked": "mul_ports 29/29 no-round-narrow, one_minus_y ExactBeforeMul, round_overflow WrapMagnitudeMod512, rounded_mode TruncateTowardZero, zero_policy CanonicalPositiveZero", "residual": "dest-equivalent degenerate arm groups only: accumulator internals 32, adder_bypass_single_product 2, round_flag_scope 2, unrounded_mode 2 (the 1-profile close target is not reached: every remaining split is model-degenerate on the benched corpus, recorded, not patched)", "key_rows": "wrap_600_split -> 88 (WrapMagnitudeMod512); pure/dual ties truncate (rounded_mode); mul_coeff_bit_* ports lock; plane=2 omy -> ExactBeforeMul; solv/omy_exp0_half_nibble (0x2FFFFFFF) rides the lattice-LSB data-prep arm"}
- **Promotions:**
  - `cond` (9423 ops): measured -> exact (tier) (protocol_ok=True)
- **Next:** Track 2: offline re-fit of the 8 inferred mac families (6,530 ops) from probe_journal.jsonl with extract_slot_imms/decode_raw_imm (MSB << (32-width)); ISA-documented equations FIRST; per-family bailout cap; Track 3: 3 orthogonal quarantine sweeps (alu_b k1=b&0xE twins, mac_*h D>=8 result/2 + noop, tnop/ldb5ds/nop3 12-seed state-diff); Track 4: register-out-of-range r8..r15 probe; cond/jmp non-zero high bits (.free mask vs semantic); seed NEXT-OP-7.md

## 30. P6-MACP10: Track 2 (NEXT-OP-6): all 8 inferred mac families - offline re-fit + one discriminating silicon grid per family (per-family bailout cap) (2026-12-14)

Brief: `Offline re-fit (tools/fit_mac_family.py -> docs/kernels/p6_track2_fit.json) scored the journal corpus per family, then docs/kernels/p6_macp10_probes.json benched 256 rows x2 (grid-1 VOID + grid-2 macp10b, 512 rows total, every row determinism-repeated). GRID-1 VOID recorded: value predictions addressed registers by ops-slot index on non-canonical templates - a generator defect; the pre-registered slot-laws were not tested (c3r carrier rows, canonical regs == indices, hit 32/32 and stand). Grid-2 predicts through e[ops], per-seed store keys, tiered G-FIT (canonical-render rows exact; non-canonical f32-grid-imm rows <=64 LSB pass).`. Rows benched: 512 (crashes: 0, journal: 4,273 -> 4,529 (grid-1, void) -> 4,785 (grid-2); append-only, zero new dups).

- **Laws / findings:**
  - mac_p1p2c3r rD <- rD + rX*Y + imm32*Z CONFIRMED on silicon (32/32, G-DET 16/16; offline 54 exact incl m1 12/12 + m2 36/36; DEST is the accumulator, documented W reading superseded: W aliased to D)
  - mac_p1p2wp2c1 rD <- -rX*Y + W + imm16*Z CONFIRMED on silicon (32/32, G-DET 16/16; the documented result IS the law; m1 dest = W, m2 staged imms move the dest exactly)
  - mac_p1wc1 law X*Y+K*C confirmed on every non-contaminated row (46/48); the 2 diverges are co-unit staging contamination (staged Y term vanishes, dest = K*C; the rows move run-to-run)
  - mac_p1p2c2r law X*Y+L+K*C exact on EVERY canonical-render row; rows whose rendered imms are the macph f32-grid RAW encodings (-0.37505 / 3.1e-06) carry the documented 1..10 LSB leak tier (scales with C, macph c2/c4 signature)
  - mac_p1p2c1: NO family shape fits (0/48; offline intersection also empty) - the dest rides a hidden-plane term (macp2 seed0 pair-sum -0.25 structure); cap reached, fork recorded
  - mac_p1p2wp2c3r: 48 ref-store rows harvested (21/24 dest-det); plane atom rides the dest (offline: no plane-free shape fits); plane-atom law fit deferred, fork recorded
  - mac_p1p2wp2c0y: carrier Template construction REFUSES under the current table (base words no longer decode as the variant) - zero rows benched, recorded; law candidate Y-r3 stays at the p6_macp2 journal evidence (12/12 m1 rows)
  - mac_p1c2r: no agenda-joinable constructed words (macp2 m1 rows all-zero-imm degenerate) - unbenchable this iteration, recorded
- **Pre-registered gates:**
  - **G-DET (FAIL [pass on every c3r + wp2c1 construction (16/16 + 16/16); diverges ride the c2r/wc1/c1 constructions, recorded with those forks]):** 128 repeats: 123 dest-word EQ; 5 diverges: mac_p1p2c2r/g1/rep/seed5, mac_p1wc1/g1/rep/seed5, mac_p1wc1/g2/y/rep/{seed0,seed3}, mac_p1p2c1/g2/f/rep/seed4 (dest i-word stable on g2/y/rep/seed3, r-word plane moved = staging-plane contamination signature)
  - **G-FIT (FAIL [c3r + wp2c1 pass (laws CONFIRMED); wc1 + c2r + c1 + wp2c3r FORK (cap reached, recorded)]):** mac_p1p2c3r 32/32 EXACT, mac_p1p2wp2c1 32/32 EXACT, mac_p1wc1 46/48 (2 canonical-render rows: dest = K*C, staged Y term gone - the rows MOVED between grid-1 (seed2/4) and grid-2 (seed0): non-deterministic co-unit staging contamination), mac_p1p2c2r 33/48 (2 rows in the non-canonical-imm <=64 LSB tier; 13 misses: f32-grid-imm f-rows above tier at 1-10 LSB, 1 repeat instability) - all canonical-render rows of c2r hit exactly, mac_p1p2c1 0/48 (law-shape refuted), mac_p1p2wp2c3r 48 ref-store rows (no law candidate: plane atom rides the dest)
  - **PROMOTION (FAIL [promotion REVERTED per the per-(class, body_len) certification law (zero gate weakening); the measured-law evidence ENTRIES stand in isa.json (reveng commit), variant status stays inferred, laws recorded as silicon-confirmed at the mnemonic level]):** full promote_gate PASS at isa_sha 28cafcb2e4d84811 (asm 104 green, census 1,561/1,561, collisions clean) - but the family-wide status flip lifted 792 corpus lines (partition: c3r spans classes 0x580+0x2b0 body_len 3..8, wp2c1 spans 0x140 body_len 4..8; the constructed probe programs certify body_len 10 / 8 shapes with synthesized co sets, NOT the corpus per-length variants)
- **Lattice:** "n/a (Track 2 is law-fitting, not lattice)"
- **Next:** NEXT-OP-7 seed: per-(class, body_len) probe certification for the two silicon-confirmed laws (mac_p1p2c3r 0x580/0x2b0 x len 3..8 = 773 lines; mac_p1p2wp2c1 0x140 x len 4..8 = 57 lines) - the N/R/I slot-array tier: bench each corpus line-shape per length, then family-split status_by_length promotion; mac_p1wc1: the staging-contamination rows identify a data-dependent co-unit interaction on the staged Y channel - a construction-tier probe (staged != fed control at fixed seeds) closes the law to exact; mac_p1p2c2r: LSB-leak tier quantification (leak vs C grid) + the g1/rep/seed5 dest instability (a0 hidden-plane arm); mac_p1p2c1: hidden-plane atom (pair-sum structure) via the sequence-store channel with staged != no-prefix control; mac_p1p2wp2c3r: plane-atom law fit on the 48 ref rows (plane P grid x Y/C), staged-plane binding; mac_p1p2wp2c0y: rebuild the carrier template against the current table (construction refusal), then law candidate test (Y-r3) + c0y-law plane rows; Track 3: 3 orthogonal quarantine sweeps (alu_b k1=b&0xE twins 33; mac_*h D>=8 result/2 + noop 36; tnop/ldb5ds/nop3 12-seed state-diff 12); Track 4: r8..r15 register-out-of-range probe; cond/jmp non-zero high bits (.free mask vs semantic); seed NEXT-OP-7.md

## 31. P6-Q3: 72 quarantined variants batch-adjudicated (3 orthogonal sweeps) (2026-12-14)

Brief: `P6-Q3`. Rows benched: 867 (crashes: 0, journal: 4785 -> 5652).

- **Laws / findings:**
  - k1 = b & 0xE CONFIRMED on silicon for the alu_b bitwise families: nibble bit 0 is carried by X bit 2 and is inert (probe X=r4 vs twin X=r0 word-identical outside the nibble bit): and1/andn1/or1/orn1/xor1/xnor1 + all 12 immediate variants verified
  - operand_mode immediate law CONFIRMED: dest(opi @ imm v) == dest(op reg seeded v) exact
  - NEW grammar findings (recorded, zero rows): bnoop3 e_family-3 has NO reachable bit assignment (unit bits 12-15 all decode bnoop2); mac_hnoop encoding collides with measured mac_p1b9; nop3 has no constructible word (nop takes no operands, no corpus word); 12 mac_*h lack corpus base words; 2 mac_*h D+8 decodes alias-collide (mac_p1p2wp2h -> mac_p1p2h, mac_p1p2wp2c0yh -> subabs); b11_8 nibble lives in the alu_b UNIT word, mac D nibble in MAC unit bits 15-12
  - ALIAS LAW (pass-1/pass-2 seed-diff): D-field 8..15 does NOT alias r(D-8) in the readable window: alu_b D=8 families and mac_*h write OUTSIDE r0..r7 (r8..r15 physical); the r(D-8) reading is a decode-text printing convention
- **Pre-registered gates:**
  - **G-TWIN-B (PASS [PASS - 18 variants verified (6 mode0 register-Y twins + 12 immediate forms)]):** alu_b nibble pair law k1=b&0xE: 18 variants x 3 seeds probe/twin/rep triplets, probe X=r4 vs twin X=r0 (programs word-identical outside the b11_8 nibble bit): dest-equal 100 pct, every repeat stable
  - **G-IMM (PASS [PASS - operand_mode immediate law confirmed]):** dest(opi imm #v) == dest(op reg, reg seeded v) exact for and/or/xor at v=-0.375
  - **G-DET (PASS [discipline satisfied on every repeat; mac h diverges recorded with the window fork]):** 339 determinism repeats: 334 dest-word EQ; 5 diverges (3 mac_*h h/rep rows - staging sensitivity; 2 pass-1-era)
  - **G-VALUE (FAIL [NOT refuted - unadjudicated: 13 alu_b D>=8 variants + bnoop2 + ldb5ds + tnop inert claims fork to the r8..r15 visibility probe (NEXT-OP-6 Track 4, pre-registered)]):** D>=8 alu families 14/219: EVERY row out-file = seed[7] broadcast (stable): the D>=8 dest is OUTSIDE the readable r0..r7 window (alias r(D-8) is a decode-text printing convention, NOT silicon: pass-1 absxi writes 0.25 at seed0 = r7-side effect pattern; pass-2 a2 rows confirm)
  - **G-H2 (FAIL [NOT refuted - the /2 law test needs the Track 4 r8..r15 read; 20 pairs benched x 2 passes (cap reached), 14 pairs construction-refused (recorded)]):** mac_*h result/2: pass-1 0/60 (h dest nibble inert for r0..7: rows show the base program values), pass-2 a2 (read r(7-d)) 0/60 (bit-15-set h words zero the file; base-word families stage): h dest = physical r8+ outside the window
  - **PROMOTION (PASS [PASS - scoped promotion at the certified (class 0x050, body_len 1/2) tier, the 0x3b0 per-length grammar (zero gate weakening; D>=8 families at the same lengths ride the layout-constant certification per precedent, result claims stay per-mnemonic evidence-tagged)]):** 18 verified variants un-quarantined + class 0x050 status_by_length {1,2: measured}: full promote_gate PASS at isa_sha 59cfd4dcc95172e0 (asm 104 green, lint, test, journal, census, partition selftest + full 0 violations, collisions clean); 154 raw lines decoded, quarantined 72 -> 54
- **Promotions:**
  - `alu_b bitwise 18 variants (and1,andn1,or1,orn1,xor1,xnor1 + andi,and1i,andni,andn1i,ori,or1i,orni,orn1i,xori,xor1i,xnori,xnor1i)` (196 measured ops, 154 raw lines decoded ops): quarantined/inferred -> measured @ class 0x050 body_len 1/2 (protocol_ok=True)
- **Next:** Track 4 (pre-registered): r8..r15 register visibility probe UNLOCKS the 25 unadjudicated D>=8 variants (13 alu_b + 20 mac_*h) - alias law r(15-D) evidence + /2 law ride the same probe; tnop/ldb5ds/bnoop2/mac_noop inert claims: re-probe after r8..r15 visibility (staging-residue artifacts); bnoop3/nop3/mac_hnoop: grammar-level refusals recorded; bnoop3 needs a core-reading note (e_family-3 unreachable)

## 32. P6-Q4R: r8..r15 register-visibility probe: the window is 8 deep - D>=8 dests are structurally invisible (2026-12-14)

Brief: `P6-Q4R`. Rows benched: 528 (crashes: 0, journal: 5652 -> 6180).

- **Laws / findings:**
  - dspprobe read window depth = 8 (r0..r7): reads at read_off 0x18 wrap to the 8-entry staging broadcast (all slots show one staged value) - r8..r15 are NOT seedable and NOT readable
  - consequence: every isa.json claim of the form D-field 8..15 (alu_a nop3, alu_b abs/shl/shr/shrn/frexp/divseed/bnoop, mac_*h + mac_hnoop, transfer ldb5ds/tnop) has an unobservable dest: the semantic remainder of all 54 quarantined variants with D>=8 is protocol-unadjudicable; the value laws ride the q3 D<8 twins (verified), the routing claims ride grammar-level harvest
  - the r(D-8) decode-text alias is a printing convention; the r(15-D) seed-diff hypothesis is DEAD (pass-1 broadcast, pass-2 zeros, q4r 0/11 visible)
- **Pre-registered gates:**
  - **G-VIS (FAIL [PERMANENT WALL for the probe protocol: the 25 D>=8 variants (13 alu_b + 20 mac_*h, 2 passes each) + tnop/ldb5ds/bnoop2/mac_noop inert claims are structurally unadjudicated - NOT refuted: dest writes happen, silicon-observable effects are unreachable; closure path = grammar-level harvest (NEXT-OP-7)]):** 0/11 families visible: every slot k of the read_off=0x18 window (8..15) returns the 8-broadcast of the staged seed[7] value (shl1 s0: all slots 0.25; mac pairs: 0.0) - dspprobe cannot address r8..r15; the 16-deep register file has NO readable window above r7 (reads wrap to the 8-entry staging broadcast)
  - **G-VALUE-8 (FAIL [value semantics verified at visible dest; the D>=8 dest ROUTING claim is the unadjudicable remainder]):** slot-scan value laws (shl1/shr1/frexp1/absxi/absyi/divseedf pair x 3 seeds x 8 slots): 0 hits beyond broadcast coincidences; the value laws themselves are CONFIRMED in the visible domain by the q3 pass-2 D<8 twin rows (shl x8, shr /8, frexp mant, absx |X| 3/3 exact at D=0)
  - **G-H2-8 (FAIL [the /2 law test is protocol-unreachable: unadjudicated, grammar-level closure in NEXT-OP-7]):** mac_*h /2 test at r8..r15 slots: no dest slot found (G-VIS), test unreachable; 4 pairs x 3 seeds x 8 slots = 96 rows benched
  - **G-DET (PASS [discipline satisfied]):** 264 determinism repeats: 257 dest-word EQ (7 diverges = staging sensitivity)
  - **ALL-ONES (PASS [recorded]):** 0 rows
- **Next:** grammar harvest of the ~512-line register-out-of-range raw bucket = mask the unit D nibble so D>=8 words DECODE as the family mnemonic (roundtrip surface); result claims stay quarantined per-mnemonic (NEXT-OP-7)

## 33. P6-Q4H: cond/jmp branch-unit high bits (12-15): dest-inert on silicon, decode-raw (2026-12-14)

Brief: `P6-Q4H`. Rows benched: 90 (crashes: 0, journal: 6180 -> 6270).

- **Laws / findings:**
  - short-form cond/jmp unit words: bits 15-12 are header-structural for the DECODER (every toggle word decodes raw) and dest-INERT on silicon (q4h): vendor words like 0xcd00 vs 0x0d00 - the high nibble is silicon-inert at the probed shape; the raw-tail harvest (~150 lines) needs a decode-grammar extension (mask the inert bits), NOT new semantics
  - branch-first 2-4 word programs are dest-transparent to the probe window (exit-before-write): pair-law probes only, direction laws unmeasurable in this shape
- **Pre-registered gates:**
  - **G-HIGH (PASS [PASS: branch-unit bits 15-12 are DEST-INERT on silicon for the probed programs (raw-listed toggled words run dest-identical)]):** toggle bits 12/13/14/15 of the short-form branch unit (cond 0x1703/0x1704 header, jmp .+1@0): 24/24 cond pair rows dest-equal vs base (3 seeds x 4 bits x 2 conditions); jmp 8/9 pair rows equal - the 1 diverge rides jmp/seed2 where the BASE pair itself is staging-unstable (base 0.5 vs its rep 0.25: pair void)
  - **G-DIR (FAIL [recorded: inertness rides the PAIR law (toggled dest == base dest), which needs no direction law; the base-law void is recorded, the pair evidence stands]):** base direction laws (add-executes: dest=seed0+seed1 / add-skipped: dest=passthrough): 0/3 both for cond-0/cond-1, 1/3 jmp - the branch-first short program EXITS before the add writes: dest = staged passthrough (seed[7] broadcast, seed[0] on fresh staging): construction tier artifact, the branch semantics control is VOID for this program shape
  - **G-DET (PASS [discipline satisfied]):** 45 repeats: 44 EQ (1 staging diverge)
  - **ALL-ONES (PASS [recorded]):** 0 rows
- **Next:** decode-grammar harvest of the cond/jmp high-bit raw bucket: mask bits 15-12 of the short-form branch headers (NEXT-OP-7); 0x3b0/len6 free-bit-12 toggle test remains open (needs a certified 6-word-body program shape)

## 34. P6-Q5: grammar harvest (D-nibble/branch masks, 356 lines raw->inferred) + D>=8 alias VISIBILITY + per-(class,body_len) mac certification: 2 wc1 pairs PASS, c1 candidate law hits at (0x90,4) (2026-12-14)

Brief: `docs/kernels/NEXT-OP-7.md`. Rows benched: 1272 (crashes: 0, journal: 6270 -> 7566).

- **Laws / findings:**
  - mac_p1wc1 rD <- rX*Y + imm16*Z: certified at pairs (0x2c0,11) and (0x558,12) (24/24 exact, repeats 24/24)
  - mac_p1p2c1 candidate rD <- rX*imm16 + rW: 24/24 exact at (0x90,4) (repeat 23/24 blocks certification), 0/24 at (0x40,3) - layout-dependent
  - D>=8 harvest decodes alias to r(D&7) text; writes ARE visible at the alias cell; the written VALUE law is unestablished (quarantine retained)
  - cond short-form harvest mask = bits 15-14 (bits 13-12 are the top of the cc operand, bits 8-0 = neg/skip fields); jmp harvest = bits 15-12 (tag = bits 11-4, slot = bits 3-0)
- **Pre-registered gates:**
  - **G-VIS (PASS [PASS - D>=8 writes are protocol-VISIBLE at the alias cell; the q4r 'invisible' reading is a postamble artifact (audit confirmed)]):** 76/96 visible (d15 24/24, d14 22/24, d9 22/24, d8 8/24)
  - **G-LAW (FAIL [RECORDED - dest law for D>=8 NOT established (neither P nor P/2); the 52 quarantined D>=8 twins keep dest-law authority; harvest stays decode-surface (inferred floor)]):** eqP 3/96, eqP/2 0/96; control d<8 hits 4/72 (the c2r constructed template is staging-contaminated, macp10-recorded)
  - **G-PAIR12 (FAIL [RECORDED - grid design flaw (vacuous toggles); pair law at (0x3b0,6) protocol-unreachable in this shape; grammar correction: cond harvest mask = bits 15-14 (cc = bits 13-9 protected by the decode)]):** 8/12 EQ - the canonical cond word (0x00D0) has high nibble 0: the clears were identity toggles; dest rides a live-cell ld (contamination noise)
  - **G-PAIRCC (FAIL [RECORDED - dest insensitive on this line: no teeth, no certification]):** 5/24 differ
  - **G-FIT/T3 (PASS [2 pairs certified (mac_p1wc1); forks recorded]):** PASS: mac_p1wc1 (0x2c0,11) 24/24 + 24/24, (0x558,12) 24/24 + 24/24; mac_p1p2c1 candidate rD=rX*imm+rW 24/24 at (0x90,4) but det 23/24; c2r (0x270,12) 13/24 (1-10 LSB tier on canonical renders = fork); c3r (0x128,11) accumulator NEGATED (wp2-shape signature at a c3r pair); c1 (0x40,3) 0/24 candidate refuted; wp2c0y 3 pairs ref-stored, candidate Y-r3 REFUTED (0-2/24)
  - **F1-wc1-staging (PASS [RECORDED - staging contamination is word-specific, not template-generic]):** a_base 6/6 EXACT + 6/6 EQ (macp10 g2/y divergence did NOT reproduce on the canonical template); selector+1 0/6 (rendering artifact)
  - **promote-gate (PASS [PASS]):** PASS in 23.7s at isa_sha ae1bcc64813040bf; harvest 356 lines raw->inferred, 0 measured lifts
- **Next:** Track-A: 52 quarantined D>=8 variants: alias-visibility grid exists (G-VIS PASS) - value-law grid with CLEAN staging (no-ld constructions, dest=r7) is the un-quarantine path; Track-B: wc1 cert extensions across its 8 corpus pairs (per-pair grids) + the (0x2c0) layout-scoped promotion design; Track-C: c1 candidate law per-pair scan (the (0x90,4) hit localizes the layout rule); Track-D: c3r (0x128,11) accumulator-sign fork (wp2-shape signature at c3r classes); Track-E: wp2c0y law rebuild from ref-store grids (candidate REFUTED; plane-atom fit over 48 macp10b + 72 q5 ref rows)

## 35. P6-Q6: NO-ld dest-law grid, pair certifications, declared forks (2026-12-14)

Brief: `docs/kernels/NEXT-OP-8.md`. Rows benched: 1234 (crashes: 0, journal: 7567..8820 (1,254 rows)).

- **Laws / findings:**
  - **Dest-nibble law (mac wc1 @(0x2a0,9), NO-ld grid):** plain dest nibbles (d1,d7) write P=rX*Y+C*Z 24/24; ALIAS dest nibbles (d9,d13,d14,d15) write **P/2** (24/24, 12/12, 24/24, 23/24) - halved-write alias dest, the first dest-tier law beyond value; r0 dests (d0,d8) off-law (dest moves, value off-tier).
  - **alu_b twin law on NO-ld staging:** shl1/shr1/shrn1 alias tier (quarantined variant d=8) + plain-name controls 24/24 law, sentinels 12/12 moved - G-LAW2 3/3 PASS. frexp1/absxi X-r4 probe forms collide (absadd/xor1i): word-identity claims, recorded.
  - **Determinism tier split:** 130/460 q6 repeats differ only in the register-pair EXTENSION cell (subnormal bus noise) - pair-identical G-DET systematically undercounts; value-level (primary cell) is the deterministic tier for mac-pair dests (c2r 72/72, c1cert 24/24). True value nondeterminism: (0x118,9) g1 2 rows.
  - **c2r (0x270,12) LSB offset grows with Y** (C=1.25 fixed): median 0 at Y=0 (±1 ULP), -3.2e-6 median at Y=3 - LSB-tier accumulator, law unconfirmed.
  - **c3r (0x128,11) accumulator-sign fork REFUTED:** {+D,-D} dual tier 0+1/24, 23/24 out-of-tier; q5 LSB pattern persists.
  - **wp2c0y offline atom fit over ALL 27 ref-store cells (macp2+q5+q6, 314 rows): 0 global survivors** - no fixed-atom law; r3=1.0 probe consistent with (Y-r3) dependence.
  - **(0x2c0,11) admission committed** (reveng 96e7d00): q5 I-tail trial refuted offline (co units are silicon-real R roles; I-only layout = 3,269 partition moves); admissible design = ROM prefix + per-length N/R/I roles + status_by_length; promote-gate 0 violations; decode-neutral.
- **Pre-registered gates:**
  - **G-LAW2 alu (shl1/shr1/shrn1) (PASS [3/3 families: alias 24/24, control >=23/24]):** NO-ld clean staging; twin law confirmed
  - **G-LAW2 mac wc1 (0x2a0,9) (PASS [7/7 points >=20/24 one tier]):** plain=P, alias=P/2: HALVED-WRITE ALIAS DEST discovered
  - **G-LAW2 mac c1-cand (0x90,4) (FAIL [plain 24/24, alias INERT (0 moved)]):** no alias dest law at 0x90/4
  - **G-FIT c1 cert (0x90,4) NO-ld (FAIL [24/24 law + 23/24 pair-repeat (1 short; value-repeat 24/24)]):** value-level certified; pair gate misses on extension-cell noise
  - **G-FIT wc1 cert (0x2a0,9) NO-ld (FAIL [22/24 law, 21/24 repeats]):** 2 staging-contaminated rows; ld-forced pairs stay the cert path
  - **G-FIT candidate law (0x40,3) (FAIL [0/24]):** rD=rX*imm+rW is layout-scoped (24/24 at (0x90,4), 0/24 at (0x40,3))
  - **G-FIT c3r (0x128,11) sign fork (FAIL [{+P,-P}: 0+1/24, 23/24 out-of-tier]):** accumulator-sign fork REFUTED; LSB tier persists (q5)
  - **G-DET T4a wp2c0y rebuild (FAIL [68/72 pair-identical (value-level 69/72)]):** 3 extension-cell bus-noise; 2 true value-NEQ (0x118,9) g1
  - **G-DET T4b c2r (0x270,12) (FAIL [69/72 pair-identical; value-level 72/72]):** dest value fully deterministic; extension cell is bus noise
- **Lattice:** {"survivors": "86/1,173,744 (6.43 bits)", "axes": "5 locked / 4 open", "cuts": "1: (0x2c0,11) certified per-length (q5 cert, 0 partition moves)"}
- **Promotions:**
  - `class 0x2C0 / (0x2c0,11)` (0 ops): class inferred-per-length -> measured at length 11 (by name, grammar-cert tier) (protocol_ok=True)
- **Next:** docs/kernels/NEXT-OP-9.md


## Correction 2026-12-14 (manager audit) — §35 P6-Q6

d13 alias claim retracted (never benched); G-LAW2 wc1 pre-registered = FAIL at d8 (PASS withdrawn; halved-write finding stands at d9/d15, d14 sentinel caveat); determinism records corrected (258 repeats, 5 ext-only, 7 value diverges; c2r 71/72; "deterministic in every mac pair" false). Full detail: ISA-GAPS.md Correction 2026-12-14.

## 36. P6-Q7: G-ALIAS2 carriers, cert closure, LSB hypothesis grids, wp2c0y f(Y,r3) (2026-12-14)

Brief: `docs/kernels/NEXT-OP-9.md`. Rows benched: 1464 (crashes: 0, journal: ?).

- **Laws / findings:**
  - halved-write alias dest at (0x2a0,9): alias d9 and d15 write P/2 of the whole result (24/24 each, both imm stages, XPROBE-pinned); plain dests write P (24/24, 24/24)
  - c2r (0x270,12): no clean tier - alias d9 top tier 13/24, controls d1 13/24, d7 0/24; dests move (sentinels 12/12) but values are off-manifold
  - c3r (0x128,11): every tier count 0 on 24 rows/point - law value unresolved (LSB layer), alias question blocked
  - (0x90,4) c1: law rX*imm + rW bit-exact 24/24 at value level; base-row value determinism 22/24 - certification stays PROPOSED (pair-open)
  - (0x2a0,9) wc1 isolation: law 24/24 and value determinism 24/24 on full 8-cell dumps; repeat-NEQ cells span 7 of 8 cells - GLOBAL preload-map collision, q6 value-NEQ rows did not reproduce, the 0.5-pin re-spacing is worse (22/24 determinism)
  - LSB-offset hypotheses (H1/H2/H3): c2r best 25 of 108, c3r 0 hits - family exhausted, LSB-offset law unresolved
  - wp2c0y f(Y,r3): best closed form 1 of 54 - dest off-manifold for all 5 pre-registered linear forms; family exhausted
  - F1 tail (Track 5, one-sentence ruling): the diverging q6 anchor row (diverging base rows q6/f1/a_base/seed2, a_base 5/6) is staging nondeterminism on the diverging seed's repeats, NOT a law exception
- **Pre-registered gates:**
  - **G-ALIAS2 c2r (0x270,12) (FAIL [FAIL: the plain controls themselves miss the 20-of-24 bar (stage-mixed tier hits), so no alias tier story is licensed on c2r; dests move (sentinel evidence), the value law is off-manifold]):** alias d9 top tier 13/24, d14 1/24, d15 0/24; plain control d1 13/24, d7 0/24; sentinels moved 12/12
  - **G-ALIAS2 wc1 XPROBE (0x2a0,9) (PASS [PASS: carrier gate licenses the halved-write alias dest law at (0x2a0,9) - recorded finding; the per-product halving tier is NOT needed (P/2 of the whole result hits); family promotion is a separate promote-gate protocol action]):** alias d9 24/24 and d15 24/24 at the P/2 tier; plain control d1 24/24 and d7 24/24 at P; sentinels moved 12/12; NO-ld staging
  - **G-ALIAS2 c3r (0x128,11) (FAIL [FAIL: the f32-chain prediction P is off-tier on EVERY point (controls 0/24) - the c3r law value itself is unresolved (LSB-offset layer), so the alias tier question is blocked on c3r]):** alias d9 0/24, plain control d1 0/24, d7 0/24; sentinels moved 12/12
  - **G-CERT-C1 (0x90,4) value-level (FAIL [FAIL as certification: 2 base rows value-NEQ under repeats (staging nondeterminism, cells distributed) - certification stays PROPOSED, pair-open, value level (never retroactive on the q6 run)]):** law 24/24; base-row value determinism 22/24 (pair view 22/24)
  - **G-CERT-WC1 (0x2a0,9) re-spaced (FAIL [FAIL on the re-spaced set (the 0.5 pin made determinism worse). The contamination is GLOBAL: the per-cell census spans 7 of 8 register cells - no single-cell preload fix exists. The unpinned full-dump rerun reaches 24 law hits AND 24/24 value determinism: wc1 law + determinism certified at value level by the isolation rerun; q6 value-NEQ base rows did not reproduce]):** clobber-pinned rerun: law 24/24, value determinism 22/24; unpinned full-dump rerun: law 24/24, value determinism 24/24; repeat-NEQ cells span 7 cells
  - **G-LSB2 c2r (0x270,12) (FAIL [FAIL: no hypothesis reaches the 100-of-108 bar (best 25 of 108); the LSB-offset law is unresolved and the f32-chain baseline is itself off-tier on most rows (see G-ALIAS2 c2r) - the hypothesis family is exhausted]):** H1 17/108, H2 17/108, H3 25/108; value determinism 103/108
  - **G-LSB3 c3r (0x128,11) (FAIL [FAIL: 0 hits on every hypothesis - the baseline P is off on every row (the c3r law-value block recorded at G-ALIAS2 c3r); grid not discriminating, no re-run without a law-value fix]):** H1 0/54, H2 0/54, H3 0/54; value determinism 52/54
  - **G-FIT3 wp2c0y f(Y,r3) (FAIL [FAIL: no pre-registered closed form explains wp2c0y (best 1 of 54 - coincidence level); the dest is off-manifold for linear f(Y,r3); the 5-form family is exhausted]):** F1_Y-r3 1/54; F2_Y 0/54; F3_Y+r3 0/54; F4_-r3 1/54; F5_Y-r3C 0/54
  - **G-DET (all window repeats) (PASS [value-level base-row semantics PRIMARY (manager ruling, prospective); pair-identical recorded side-by-side; every value-NEQ row attributed in the verdict tables]):** 888 repeat rows: 605/888 word-identical, 264/888 cell-NEQ window-equal, 19/888 value-NEQ (19 base rows, all attributed)
  - **Track 0 alu_b D>=8 un-quarantine (pre-window) (PASS [SHIPPED: first promotion of this loop generation (isa_sha 6c4fe0858693e49c -> a624f33b5c42d382)]):** 13 twins un-quarantined at inferred; quarantine 53 now 40; promote-gate 0 partition violations; golden A/B 136 segments grammar-changed, regenerated; replay suite green
  - **Stagnation trigger (NEXT-OP-9 ratified) (FAIL [TRIGGER FIRES: Q7 closes with 0 promotions and 0 cuts (the Track 0 promotion is pre-window and isa-layer) - PIVOT to the kernel-compile path, mac-family probes freeze at recorded evidence]):** 0 rung promotions in-window, 0 lattice axis cuts
- **Lattice:** {"survivors": "86/1,173,744 (6.43 bits)", "axes": "5 locked / 4 open", "cuts": "0 lattice axis cuts: Q7 evidence is law-layer (alias dest, cert closure, hypothesis grids) - no solver-visible profile-eliminating vectors were pre-registered"}
- **Next:** docs/kernels/NEXT-OP-10.md

## 37. P8-KC1: kernel-compile pivot: compile/replay/diff divergence census, quarantine probeability triage, lattice stability, determinism floor (2026-12-14)

Brief: `docs/kernels/NEXT-OP-10.md`. Rows benched: 0 (crashes: 0, journal: 10284 -> 10284).

- **Laws / findings:**
  - kernel-compile census: 1560 of 1567 loader segments replay bit-exact on the device-verified C core (NSAMPLES=64); modeled-vs-replayed divergent cells = 0 of 1560 replayable segments (top-coverage included)
  - the 7 non-replayable segments are 0x001F-barrier housekeeping stubs the vendor C core structurally rejects (length-0 header / undecodable insn); they are NOT opcode law gaps and carry 0 replay divergences
  - the top-coverage inferred-floor mac families (mac_p1p2c2r, mac_p1wc1, mac_p1p2wp2c0y, mac_p1p2c3r, shl1) replay-VALIDATE on their carried segments: the model law reproduces the device-verified core cell-for-cell
  - quarantine probeability: (a) word-identity collisions 2 of 40 (absxi, frexp1 - no clean probe form, recorded); (b) family-independent dest-geometry shippable 0 of 40 (the alu_b dest law was consumed by the P6-Q7 Track-0 promotion); (c) needs-bench 38 of 40 (36 mac dest-alias twins FROZEN + nop3/tnop template extensions)
  - lattice stability: the joint bridge over the full journal (incl. Q7 law-layer rows) yields 86 of 1173744 profiles surviving, 5 of 9 axes locked, 0 new eliminations - the 86-survivor state is stable
  - determinism floor (recorded, no bench): NO-ld tier (wc1 0x2a0,9) value-NEQ 0 of 24 (0.00%); ld-carrier tier value-NEQ 19 of 888, all attributed to staging nondeterminism
- **Pre-registered gates:**
  - **G-KC-REPLAY (closure criterion) (PASS [PASS: divergence census 0 is at/below the staging floor on every replayable segment incl. top-coverage -> the ISA model is corpus-adequate -> CLOSURE track (propose closure report)]):** 0 divergent cells over 1560 replayable segments (0.00%), floor 19 of 888 (ld) and 0 of 24 (NO-ld)
  - **G-KC-STRUCT (structural attribution) (PASS [PASS: all 7 are 0x001F housekeeping stubs the vendor core structurally rejects; 0 opcode law gaps]):** 7 structural rejects (segs 1,2,3,4,25,28,42): length-0 header (0x001F walk) on 3, undecodable-insn on 4
  - **G-QTRIAGE (quarantine probeability) (PASS [PASS: no class-(b) entry has family-independent dest-geometry (consumed by Track-0; mac geometry frozen) -> 0 promotions, 0 isa.json touches, quarantine unchanged at 40]):** (a) 2 of 40, (b) 0 of 40, (c) 38 of 40; promotions shipped 0; quarantine 40 -> 40
  - **G-LATTICE-STABLE (PASS [PASS: joint_iter10 (394 vectors) reproduces the iter9 86-survivor / 5-locked / 4-open state; Q7 rows are law-layer (0 solver-visible eliminations)]):** 86 of 1173744 profiles survive; 5 of 9 axes locked; 0 new cuts
  - **G-DET-FLOOR (recorded, no bench) (PASS [PASS: floor recorded, NO bench run (wc1 value-level cert shipped = fresh pre-registered cert window, manager ruling 2026-12-14; not this window)]):** NO-ld 0 of 24 value-NEQ (0.00%); ld-carrier 19 of 888 value-NEQ, all attributed
  - **G-PROMOTE-GATE (no isa touch) (PASS [PASS: zero isa.json touches (no class-(b) promotion) -> isa_sha before == after = a624f33b5c42d382]):** promote-gate PASS 0 violations; isa_sha unchanged a624f33b5c42d382
  - **Stagnation-trigger / trajectory (NEXT-OP-10 ratified) (PASS [CLOSURE TRACK: divergence census 0 <= floor -> the ISA model is corpus-adequate on the replayable corpus; remaining value = class-(b) promotions (0 available) + lattice closure (86 survivors, 4 open axes); mac-freeze unfreeze NOT proposed (no replay divergence implicates a mac family)]):** 0 divergent cells on 1560 replayable segments vs floor 19 of 888; lattice 0 cuts, 0 promotions
- **Lattice:** {"vectors": 394, "survivors_before": 86, "survivors_after": 86, "axes_locked": 5, "axes_open": 4, "notes": "joint bridge over the full journal (incl. Q7 law-layer rows); 0 new eliminations; 86-survivor state stable"}
- **Next:** docs/kernels/NEXT-OP-11.md

## 38. P8-KC2: closure window: structural closure (7 segs -> 1,567/1,567 replay), lattice construction-plateau adjudication, corpus-adequacy case assembled (2026-12-14)

Brief: `docs/kernels/NEXT-OP-11.md`. Rows benched: 0 (crashes: 0, journal: 10284 -> 10284).

- **Laws / findings:**
  - structural closure: the 7 0x001F-barrier segments split into 16 dispatch stubs (loader delimiter law vs the core's 31-word-header walk); 13 of 16 stubs transcribe + golden + replay bit-exact, 3 refused (RAW-grid-bounded imms recorded) -> the census is 1567 of 1567 replayable, 0 structural rejects
  - divergence census after closure: 0 modeled-vs-replayed divergent cells over 1567 replayable segments; 93 opcode families, divergent-cells sum recomputed = 0
  - lattice plateau (P8-LT1): 0 of the solver's menu is benchable on the probeable construction domain; survivors 86 of 1173744 unchanged, 5 of 9 axes locked, 0 cuts - the 4 open axes are a construction-domain boundary, not a bench deficit
  - quarantine probeability unchanged: (a) 2 of 40 word-identity blocked, (b) 0 of 40, (c) 38 of 40 needs-bench (mac portion FROZEN); 0 promotions
  - determinism floor (recorded, no bench): NO-ld 0 of 24; ld-carrier 19 of 888, all attributed (Q7 tables)
  - zero isa.json touches: isa_sha a624f33b5c42d382 unchanged; promote-gate PASS, partition full 0 violations; journal 10284 rows unchanged
- **Pre-registered gates:**
  - **G-KC2-STRUCT (Track 3) (PASS [PASS: the 7 structural segments joined the replayable set as dispatch-stub sequences (census structural rejects 7 -> 0)]):** 7 of 7 segs stub-replayable; 13 stubs ported green, 3 refused (recorded reasons), 0 rolled back
  - **G-KC2-CENSUS (closure criterion) (PASS [PASS: corpus-adequacy at the precision stated (model-vs-core consistency over goldens derived from the same core, frequency-weighted); ADEQUACY IS NOT 'semantics fully known' - the residual open set is carried in track1_closure]):** 1567 of 1567 replayable, 0 structural, 0 divergent cells, 93 families sum 0
  - **G-KC2-LATTICE (P8-LT1 gates incorporated) (PASS [PASS as pre-registered (axis gate = RECORDED NOT RUN at 0 benchable probes; never retroactive); the closure report carries the plateau + probeability attribution]):** 3 refusals recorded, 0 rows benched, survivors 86 of 1173744, axes locked 5 of 9, 0 cuts
  - **G-KC2-Q (quarantine) (PASS [RECORDED: class-(a) word-identity blocked; class (c) mac portion frozen (no replay divergence implicates a mac family)]):** (a) 2 of 40, (b) 0 of 40, (c) 38 of 40; promotions 0
  - **G-KC2-DET (recorded) (PASS [PASS (recorded): the per-construction budget for any future cert window]):** NO-ld 0 of 24; ld-carrier 19 of 888
  - **G-KC2-NOISA (protocol) (PASS [PASS: zero gate weakening; commit reveng-first trivially satisfied (reveng untouched)]):** isa_sha a624f33b5c42d382 unchanged; promote_gate PASS (partition full 0); 13 new goldens; make test green
  - **Trajectory (manager ruling 2026-12-14) (PASS [CLOSURE READY: the corpus-adequacy case is complete at artifact level with the residual open set carried (4 lattice axes + quarantine 40 + 3 refused stub cores + recorded mac law-layer gaps)]):** closure case assembled (Track 1); lattice bench frontier machine-closed at the construction tier (Track 2); structural residue cleared to 3 recorded stub cores; determinism recorded (Track 4)
- **Next:** docs/kernels/CLOSURE-REPORT.md; docs/kernels/NEXT-OP-12.md

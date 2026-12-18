# WET task-registration spec — KernDataXfer family (Phase-2c, 2026-12-17, Worker)

Named scope per Manager GO: the task-registration payload protocol of the
`0x01121F2C` family ONLY (entry points, payload builders, staging SRAM).
General vendor-OS decompilation NOT performed (fence respected; every address
here is a named entry of the family, its direct callees, or our prior census).
Status tags per reveng convention: `[code]` = read from the image,
`[measured]` = silicon-verified on our rig, `[open]` = not settled.

## 1. Verdict

**There is no packet wire.** Registration is a set of DIRECT writes by the
B-side app (Core0) to the scheduler ctl block and DSP SDRAM, guarded by SRAM
busy bytes. mc1r1 implements every write (`dspslotctl 310/318/004`,
`dspload` full + `word_off` path, `poke`) — silicon-verified Phase-2/2b.
The residual gap is ONE `[open]`: what makes a task **serviced** (live tapreq
traffic) — see §5.

## 2. Entry points `[code]` (B-side App1, MC101_sys_v182 image)

| address | name (decompiled assert string) | write |
| :-- | :-- | :-- |
| `0x01121F2C` | `KernDataXfer_tail` | `obj[+0x30] = (m &~(1<<task)) | (1<<task) | prio<<28`; switch `obj[+4]` 0..6 → `0x4110_{4,5,6,7,8,9,2}318` |
| `0x0112C2F6` | `DspFlagOrStore` | `g_dwDspFlagWordBA0 |= v; → 0x4110_0004` |
| `0x0112C30A` | `SetDspFlag` | gates `chan<=6`, `task&0x80==0`, `prio<=8`; `*(objptr[chan])[0x30] = task | prio<<28` (objptr table `DAT_011381E0`) |
| `0x0112D9BC` | `SetExeMode` (+0x310 path) | `refType<<28 | mode<<24 | addr` → `+0x310`; mode-2 rejected on DSP4/5 (assert `0x5CE`) `[measured: st=4]` |
| `0x0112FE62` | `CBmcDspMgr::ReadDspMemoryFixed` | data-sym type table `DAT_01138330` (ptr[chan]) / sizes `DAT_01138360`; type byte at `sym+0x10` (must be 2..0xB) |
| `0x0112FF02` | `CBmcDspMgr::ChangeDspMemoryAdrs` | payload builder, §3 |
| `0x612BF9F8..A04` | C1A vtbl (class 0): `KernDlbvGlue0112FE62/0112FEB2/0112FF02`, `KernPdsaGlue011301B6` | Core1-OS doorbell glue → same B-side family `[code, census]` |
| `0x01130CA9` | `KernelCtlMailboxCmdVen` (census name) | Core1→B mailbox command sender — **body NOT read** (targeted-entry list exhausted; §5) |

### 2.1 Caller layer (Phase-2c.5 xref graph, in-scope per refined fence)

| caller | role |
| :-- | :-- |
| `FUN_61025D94` (3x `SetExeMode` veneer `0x6107D4C2`) | Core1-OS bootstrap: builds **19 slot-objects** at `DAT_2009F62C` (stride 0x14: vtbl `PTR_LAB_0113191C`, `+4` obj, `+C` task-bits byte, `+10` slot record `&DAT_610A2DB4+i*0x48`) + 12+2 engine objects; ctor `0x0112EA0A` zeroes `obj[+0xc]` |
| `0x0112EA11` `DspFlagOrStoreVen`, `0x0112EA51` `DspFlagBitStore` (vtbl class 0) | `DspFlagBitStore` = SetTaskBit: `obj[+0xc] |=/&=~ 1<<task` → `SetDspFlag(chan, mask, PRIO 2 ON / 8 OFF)` — vendor enablement prio = **2** |
| `FUN_6103238C` (3x `DspFlagOrStore` veneer `0x6107D4AE`) | Core1 boot-init: counter-sync + `[cfg+0xc]=0x80000000` wait-clear handshakes, flag bits `0x0400_0000`/`0x0200_0000`/`0x0100_0000`, 8-byte slot-config table `[cfg+0x100..0x178]`, tap/delay-table downloads to `0x4115_2000+` (225 + 0x1C0 entries, u16<<16), 7x2x4 per-DSP copies, `[X+0x280]=0x40_0000` |

## 3. Payload builder format `[code]` (ChangeDspMemoryAdrs)

DataSym object: `{+0x10: type byte (2..0xB), +0x14: descriptor array ptr,
+0x18: count}`. Each descriptor is **16 bytes** `{+0x00: DSP word address,
+0x04: segment-relative offset, +0x0A: segment index, +0x0B: length words-1,
+0x0C: shift, +0x0D: flag (1 = float), +0x0E: slot-segment index}`. Segment
translation: `seginfo = objptr[chan][+4]`, entries `{base, size}` at
`+8 + 8*segIdx` (bounds-checked). Write legs, each under a busy guard:
- program: guard `g_abDspProgBusyWdBB0[0]` (`0x2008_5BB0` = our
  `DSP_PROG_BUSY` byte 0); float leg = value scaled `*2^-14`
  (`VectorUnsignedToFloat` then `6.1035156e-05`) → prog write; int leg =
  read (`0x0112C538`) + masked write (`0x0112C378`, mask from `len<<shift`).
- dram-io (type 2 / 0xB): guard byte[1] `0x2008_5BB1`; 8-byte read
  (`0x0112C8A2`), bit-patch (`param<<shift & mask`), 8-byte write
  (`0x0112C7B4`), commit `0x0112C4F4(1)`.

## 4. Staging SRAM layout `[code]` (B-side globals = our `shared/src/sram.rs`)

| addr | global | role |
| :-- | :-- | :-- |
| `0x2008_5B90` | `g_dwDspListCtlB90` (seed `0x8001`) | desc-list control (`DSP_LIST_CTL`) |
| `0x2008_5B94` | `g_abDspListStateB94` | list state bytes (`'\x01'/'\x02'`) |
| `0x2008_5B98` | `g_dwDspInitCntB98` | init counter |
| `0x2008_5BA0` | `g_dwDspFlagWordBA0` (seed `0x2000_0000`) | flag mirror → `0x4110_0004` (`DSP_FLAG_WORD`; mc1r1 mirror path implemented + mirror readback measured) |
| `0x2008_5BB0` | `g_abDspProgBusyWdBB0` | byte0 prog-write busy, byte1 dram-io busy |
| `0x011381E0` | objptr[chan] | per-chan scheduler obj (`obj[+4]`=slot id, `obj[+0x30]`=live mask) |
| `0x01138330/0x01138360` | type ptr/size tables | data-sym type → per-chan array |

## 5. Scheduler service model `[measured]` (our rig, Phases 2/2b)

- ctl block `0x4110_x000..x400`: every cell reads `0x46` (idle) except
  `+0x140` (RBASP halt `0xF000_0000`), `+0x310` (run/connect),
  `+0x318` (mask), `+0x31C = 0x0001_1102`.
- The scan engine **walks the slot-table region at word `0x2010`** (vendor
  slot `0x4020` halfword adrs): overwriting it with code froze the engine
  (V8: `sys04/318 = 0x6D` stone-stable, 24 waves).
- Fresh boot + id-3 run-resident (NOP table at `0x2010`, no consumer):
  `sys04/318 = 0x46` stone-stable 12×0.5 s — idle-WAIT, not rotation.
  V4–V7 audio-rate rotation therefore was knob/hammer/arm-driven, not the
  table's NOPs.
- Quiescent codes: `0x46` = idle-wait (fresh), `0x6D` = consumed-then-waiting
  (post V8 slot overwrite).
- Service requires **live tapreq traffic from a consumer task**; the
  consumer-side task bit (`+0x318`) + arms + knobs + W1 hammer (V7) do not
  generate it under mc1r1 standalone consumer runs.
- `[open]` the write-sequence that arms a **serviceable** tapreq pair
  (master table entry + consumer task registration as the vendor Core1 OS
  leaves them — the morning latched regime): reachable only through
  `KernelCtlMailboxCmdVen` mailbox bodies (vtbl-dispatched, no static xrefs)
  → target list exhausted under the fence. **Fallback (separately gated):
  ground-truth capture on a stock-chain boot** (mc-101-boot hook
  `0x6000_001C`/`0x6035_65B0` = our logger in that boot) → read registered
  table + ctl state during real effect tasking, replicate via mc1r1 writes.
  **RESOLVED as dead-end by Phase-2c.5 (memo s11):** the xref graph of the
  named callees lands on the Core1-OS BOOT bring-up (`FUN_61025D94`
  slot-obj factories, `FUN_6103238C` handshakes + flag bits, slot-config
  tables) — an OS bootstrap body, out of the refined fence; V9 showed the
  live scan state ignores all direct writes (`0x46` stone-stable under the
  full vendor-faithful sequence). Fallback = mc-107 capture platform (GO
  ready).

## 6. mc1r1 coverage of the protocol

| protocol write | mc1r1 op | status |
| :-- | :-- | :-- |
| `+0x310` connect | `dspslotctl c 310 w` (mode gates incl. 0x5CE law) | measured (`st=4` chan5-mode2; `F000_0144/F000_2010` holds) |
| `+0x318` mask | `dspslotctl c 318 w` | measured |
| flag word | `dspslotctl 6 004 w` (gate chan6 + `0x2700` upper; mirror then reg) | measured (mirror `0x27000004`) |
| program placement | `dspload` (full slot, NOP fill) / `dspload ... @off` (word_off/2 words, word 0 intact, readback-verify) | measured (word 324 readback) |
| data/dram-io writes | `poke` on arm windows | measured (campaign-wide) |

Encode/decode unit tests: `shared/src/console.rs` (parser gates incl.
`004` master-only) + `ipc_msg` encode/decode, 116/116 green.

## 7. Lane bring-up `FUN_6103293E` (Phase-2c.6) `[code]` `[measured]`

Boot-init `FUN_6103238C` tail: halt all 7 slots (`[lane_base]+0x310 =
0x2000_0000`), then `FUN_6103293E(0..6)` `[code]`. Pointer tables
`DAT_01138714[chan]` = lane block base (`0x4110_{4,5,6,7,8,9,2}000`),
`DAT_01138730[chan]` = secondary (`+0x1000`) `[code]`. Body `[code]`:

| write | value |
| :-- | :-- |
| `block + 0x00 + 4k`, k=0..15 | `0x8000_0000 | k<<12` |
| `block + 0x40` | `0x2000_0000` (halt) |
| chan<6: `block + 0x1000 + 4k`, k=0..11 | `0x8000_0000 | k<<10` |
| chan<6: `block + 0x1040` | `0x2000_0000` |

Semantic `[code+measured]`: scheduler-window page map — the same linear
pattern mc1r1 writes at `+0x100/+0x200` (`audio_poc::init_dsp_chan_maps`),
here at the `+0x00/+0x1000` scheduler windows; the region is
read-replicated live status (reads track ticks `0x46->0x4B`). mc1r1 op:
`dspbringup <chan>` (`C0Cmd::DspBringup 0x002B`, `st=0` measured).
V10 (bringup + full V9 sequence, vendor order): silicon inert -> live
capture (mc-107) is the decider (memo s12).

## 8. RAM-side task registry, live capture (MC-107 vendor OS, 2026-12-17) `[measured]`

Captured on live vendor OS via the mc-107-capture logger (MC1P pats on the
mc-107 stack + QSPI-flashed UMDW sysex dump engine; raw dumps in
`mc-107-capture/data/registry_decoded.txt`). Boot-time snapshot at
Core1 boot-init entry (`SNAP_A @0x61420000`, magic `S1.A`): **all three
tables ZERO** -> the registry is built by post-boot-init tasking, which is
the construction V11 must replicate.

### 8.1 Slot-object table `OBJTBL @0x2009F62C` (19 x 0x14)
`{ engineObj=0x612BF964, sharedSRAM=0x2009DA00, &SLOTREC[i], 0, self+0x14*i }`
One object per effect slot (19 = panel ids 807..825, the mc1r1 effect-id
law, one-to-one).

### 8.2 Slot record `SLOTREC @0x610A2DB4` (19 x 0x48)
`{ type=4, chainA*, id=0x100+i, chainB*, id, parent=0x610A27AC, chainC*, n=1,
   + 5 more {ptr,1} descriptor pairs (chainD..) }`
All pointers land in one cluster `0x610A2744..0x610A2D18` = the registry
arena; every record is fully static-regular (no per-slot variation beyond
`+8*stride` and `id`).

### 8.2a ChainA nodes `@0x610A28DC + 8*i` = **the law pair**
`{ adrs = 0x4020 + 0x700*i, mask = 0x0700 }`
Direct corroboration of mc1r1's energize law (halfword `0x4020`, boot flag
bits `0x0700_0000`): the vendor registry stores them as a per-slot
`(adrs, mask)` pair with slot stride `0x700`.

### 8.2b Other per-slot node tables
| table | slot law (value(i)) | meaning |
| :-- | :-- | :-- |
| chainB `@0x610A2974+8i` | `{0x160, 0x160*(i+1)}` | DSP data block, stride 0x160 (ChangeDspMemoryAdrs geometry) |
| chainC `@0x610A2C84+8i` | `{500+20*i, 0x14}` | param units, stride 20, base 500 |
| flag-pair `@0x610A2BEC+8i` | `{0x60+2*i, 0x0002}` | per-slot halfword flag adrs + mask 2 |
| prog-offset `@0x610A2B58+8i` | `{0x22, 0x2C+0x22*i}` | DSP program stride 34 words |

Global block `@0x610A27BC`: `{0xB000, 0x400, 0x320, 0x400, 0x320, 0x32,
0x64, 0x5DC, 0x14, 0x80, 0x258, 6, 0x001E0E00, 0x0001E800, 5}` with
`(ptr, 1)` descriptor chains at `0x610A2808/0x610A2898` (ids 0x100/0x103).

### 8.3 Capture-law (hook toxicity) `[measured]`
Probes on the mc-107 stack (matrix in `mc-107-capture/docs/CAPTURE_RUN1.md`):
patching the boot-flag entries (`DspFlagOrStore/SetDspFlag/DspFlagBitStore`)
and letting them FIRE hangs Core1 in every medium (ITCM tramp, pure-ITCM,
SDRAM tramp) -> boot-phase construction cannot be traced at those entries;
tasking-time entries (`KernDataXfer_tail`, `ChangeDspMemoryAdrs`,
`KernelCtlMailboxCmdVen`) fire at UI runtime and are the hook set for the
tasking trace (probe `wetcap-16.pat`, staged).

### 8.4 V11 operational note `[code]`
`tools/probe_wet_energize_v11.py` = V10 + slot-0 service flag:
DT0 word cell `0x0030` (bank 0, ARM raw mirror `dt0_raw+0xC0`) lower
halfword |= `0x0002`, set after the global boot-bit write, reasserted
every hammer wave, restored in `finally`. Run on a live mc1r1 boot:
`python3 tools/probe_wet_energize_v11.py` (console `/dev/ttyACM0`);
verdict line `V11: ENERGIZED`; artifact `v11.json`. Gates green
(`make test` 1591, py_tool_lint).

### 8.5 V11b field result (run 2026-12-17, live mc1r1 boot) `[measured]`
Slot-space write of word `0x30` (`dspload 6 [0x0002] @0x0060`,
`zero_dt=False`): console accepted, Core1 wrote, **readback verify failed
(`st=5`)** -> `prg_base+0x30*4` does not retain writes on chan6: the
mc1r1 program window protects words below the task region (chan-map
zone). The registry flag-pair adrs `0x60` therefore lands on
hardware-protected map space from the mc1r1 side; the vendor OS reaches
it at boot by a mechanism mc1r1 does not model (Phase-2c.5: boot
bring-up). Side-effect measured: the per-wave store-program hammer
(`dsprun 6` 1-frame + id-3 reinstall) puts the scan state into live
ROTATION (`sys04` values walking every wave, `stable` never increments -
contrast V11's stone-stable `0x84` x24), confirming s5 "rotation is
knob/hammer/arm-driven"; rotation alone does NOT produce the liveness
triple (detector static, carries [], dt2 {}).
CONCLUSION: the V-series direct-write program is exhausted on mc1r1
(V9 stone-stable + V11b map-write-protected). The s8 registry data +
p16 tasking-time capture on the mc-107 platform is the designated
source for the arming sequence (s5 fallback law, GO).

## 9. ARM<->DSP driver surface, stock firmware (static survey 2026-12-18) `[code]`

Source: idm1 (ITCM `idm1.bin` @0x01100000) + `sdram1.bin` (@0x61000000) in
`mc101_sys_v182/.../extracts/RPG69_C1A/`; Ghidra `MC101_sys_v182`.

### 9.1 KernelCtl mailbox vtable (RESOLVES s5 `[open]` dead-end)
The vtbl §5 called "vtbl-dispatched, no static xrefs" is static data:
`sdram1 @0x612BFA40..0x612BFA90` = KernelCtl command dispatch table. Slot
`@0x612BFA70 = 0x01130CA9` -> thunk `FUN_01130ca8` -> `FUN_0112d664`.
Command cluster (thunk -> service):
| slot | thunk | service | role |
| :-- | :-- | :-- | :-- |
| 0x612BFA6C | 01130BE1 | (multi-arg) | command family A |
| 0x612BFA70 | 01130CA9 | FUN_0112d664 | **mailbox cmd write** |
| 0x612BFA74 | 01130CBD | FUN_0112d656 | mailbox busy query |
| 0x612BFA78..8C | 01130CC3..0D27 | FUN_0112d6e2/d740/d79a | **EDM indexed writes** (count>0 loops) |
|  |  | FUN_0112d86a/d8e4/d950 | `ReadIdmEdmMemory{Float,Fixed,Raw}` |

### 9.2 Mailbox command protocol (FUN_0112d664)
- lane B regs: data `_DAT_41100040`, cmd `_DAT_41100044`; lane A: `+0x50/+0x54`.
- cmd word = `0xC000_0000 | (class<<28) | payload`; busy = bit31 of the cmd
  reg (writer spins on `while (cmd<0)` with `FUN_01124c5c(DAT_2009da04,0x28,1)`
  = kernel semaphore wait); completion clears cmd to `0xC000_0000`.
- busy status word also `_DAT_41100034` (bit31).

### 9.3 EDM indexed aperture (data plane; NOT in mc1r1's maps)
- index reg = `0x4110_0040` (lane B) / `0x4110_0050` (lane A) = cell index;
- data ports `0x4115_8000/8004/8008` (write), read mirrors `0x4115_8010/14/18`;
- vendor streams `param_4[]` words with index = `param_2+i` (FUN_0112d6e2/740/79a).
This is the vendor's door into DSP data RAM (bank page aperture). mc1r1's
console/peek can reach `0x4110_00xx` and `0x4115_8xxx` directly (plain ARM
bus) -> V13 tests the s8 flag pair `{0x60, 0x0002}` via this aperture.

### 9.4 CBmcDspDrv register writes (per-lane pointer tables in idm1 .data)
- `DAT_011381FC[chan]` -> `0x4110_x310` connect word (SetExeMode:
  `ref<<28 | mode<<24 | taskmask`) — direct MMIO, no shadow; engine clears
  foreign writes (V12: `310=0xF0002010` every wave).
- `DAT_011381E0[chan]` -> flag/mask word (SetDspFlag: `flag&0x7F | ref<<28`).
- sys flag: shadow `DAT_20085BA0` (SRAM, readable) mirrored to `0x4110_0004`;
  vendor steady value `0x2700_7FFF` (ground truth, s8.6).

### 9.5 Task-mask writer + lane bring-up (validates mc1r1 models)
- `KernDataXfer_tail` (0x01121F2C): lane word shadow at `obj+0x30`
  (`set/clear task bit | ref<<28`), then switch(obj.slot): MMIO
  `0x4110_4318` (slot0) / lane base `0x4110_{5,6,7,8,9,2}000 + 0x318` —
  mc1r1 `dspslotctl c 318 w` replicates exactly (owner-side write law).
- Lane bring-up `FUN_6103293E`: config bases from pointer tables
  `DAT_01138714[chan]` (all lanes) / `DAT_01138730[chan]` (chan<6).
  Primary window words k=0..15 @base+4k: `0x8000_0000 | k<<12` (valid |
  4096-word page frame); secondary k=0..11 @+0x00..: `0x8000_0000 |
  k<<10`; halt word @base+0x40 = `0x2000_0000`. Identical to mc1r1 s7
  table + `dspbringup` (cross-validated vendor law: page-map entries
  ARE `0x80000000|frame`, per-lane config blocks are MMIO).

## 10. Vendor boot arming script: CORE1_DSPEnable `[code]` (2026-12-18)

Ghidra static survey, `sdram1.bin`/`idm1.bin` (RPG69_C1A extracts):

- `FUN_01101A1A` (idm1) = **Core1 boot main**: version prints ->
  `thunk_FUN_6103238C` (BootInit) -> I/O init -> ... ->
  `thunk_FUN_61001EE8` (CORE1_DSPEnable) -> "CORE1 DSP Ready"
  (`DAT_200800d8=1`) -> eternal service loop.
- `FUN_61001EE8` CORE1_DSPEnable body (the arming script):
  - `thunk_FUN_0112c2f6(0x45C5)` -- sys flag OR-accum (boot-era bits;
    live multi-FX steady state is 0x2700_7FFF, s8.6);
  - `SetExeMode(0, MODE2, adrs=0, REF3)`, `(1, MODE0, 0, 3)`,
    `(2, MODE2, 0, 3)`, `(3, 0)`, `(6, MODE2, 0, 3)` -- connect word
    `ref<<28 | mode<<24 | adrs` (SetExeMode 0x0112D9BC gates:
    ref<=8, mode<=2, adrs<0x10000, mode2 banned on ch4/5).
- Law: connect `adrs` field is WRITE-THROUGH from ARM (V15: 0x310
  readback kept adrs, ref/mode showed scheduler publish F0 = mc1r1's
  own park value, not a vendor clear). ref/mode fields are owned by
  the lane scheduler's per-frame publish.
- Semantics: master lane(s) MODE2 = scan-execute walking the slot
  table; consumer lanes MODE0. Consumers 4/5 are NOT armed at vendor
  boot (effect tasking at runtime arms them, s8 chainA {0x4020+0x700i,
  0x0700} = per-effect slot entries, stride 0x700 = mc1r1 law).
- Architecture law (mc1r1 recon 2026-12-18): mc1r1 C1A = mc1r1's own
  Core1 (SDRAM vendor regions read uninit garbage on mc1r1 boot:
  0x612BF964, 0x610A2DB4, arena). The vendor Core1 OS (idm1+sdram1,
  registry, scan engine, mailbox) runs ONLY on vendor boots; mc1r1's
  "engine" = mc1r1's own scheduler (set_chan_run publishes 0x310
  0x3000_0000/0). => energize servicing must be implemented in mc1r1
  firmware; V-probe register games cannot exceed mc1r1 scheduler
  semantics. SRAM 0x2009_xxxx is outside mc1r1's peek window.

## 11. Scope anchor: why WET tasking matters to mc1r1 (2026-12-18)

The session objective is NOT "energize the vendor WET". It is: measure
bit-exactness of DSP segments reversed to the Rust eDSL (k845 = the
proven template). The WET/scan-type segments are free-running
streamers: their state (slot scheduler connect ref/mode, tapreq
pairs, scan walk) is armed by vendor task-time machinery that mc1r1
does not replicate, so no two runs start from the same state -> no
reliable A/B. THE PROBLEM = repeatable arming, not vendor revival.

Consequences of s10 for that goal:
- Connect ref/mode are scheduler-owned, re-published at frame rate by
  the scan hardware (one-shot writes decay within one wave: V12-V17
  `0x310 = 0xF0xx_xxxx`). Deterministic arming therefore requires a
  frame-rate-sustained owner: the firmware scan-pin
  (`C0Cmd::DspScanPin` + Core1 1ms publish, this build) is a
  fully-determined, IPC-settable arming state: pin set = the state
  machine starts each run from an identical published word sequence.
- Vendor Core1 OS (registry/scan engine/mailbook) is ABSENT on mc1r1
  boots (s10 recon) -> the replication target is the scan
  SCHEDULER semantics, not the OS: pin law + arms + flag + boot-page
  pair instructions {0x60+2i, 0x0002} (V17 program-store path).
- Measurement gate: with pins ON, the k845-style `compare` (stock
  segment A vs eDSL B, N frames, DT/delay pre-zero) becomes
  well-defined for WET segments; the liveness triple
  (P9 4014->4018 carry + DT2 + wet-nz) is the segment-running
  witness, not the end goal.

Repo map (project-wide): manuals (ref) | mc-101-boot (bootloader) |
mc-101-ghidra (vendor maps/decompiles) | mc-101-re (unpack/pack +
note-127 hook fw) | mc-107-capture (WET-1458 capture platform, this
session) | mc-107 (vendor patch framework) | mc-1r1 (Rust
reimplementation, THE product) | mc101-firmware-re (ref) |
mc707-toolbox (MIDI/tone structure ref) | roland-plugout-reveng
(BMC ISA: disasm/asm/sched + our new compiler/sched) | tkernel_2
(Core0 kernel source ref).

## 12. Frame-publish ownership law + working console publish (2026-12-18)

V18 pins (Core1 1 ms owner writes, all gates st=0) produced
`0x310 = 0xF000_2010` at every wave read: the scan scheduler
re-publishes the REF field (F = idle) at FRAME rate; adrs is
write-through, ref is scheduler-owned (s10 law, now quantized:
ref-decay period = one scan frame ~5.8 ms, so an owner connect needs
>= frame-rate publication; 1 ms pin cadence keeps adrs/mode written
but wave-sampled ref = F0). `0x318` walks (sys04-1) = the engine
walks; consumer `0x318` stays pinned = no tapreq service. Energize
hypothesis space now reduces to: ref3 surviving a frame boundary
(frame-rate pin from the Core1 audio tick), and mode3 (mc1r1
standalone extension).

Publish (console-only, rig-verified): root-dir images + 1-line ini
rewrite = boot-visible (INI_BUF 0x2000_0120 residue diagnostic;
mc-101-boot .bss head, SRAM0 peek-allowlisted). Subdirectory
device-side writes are FORBIDDEN by the FAT law (BOOT.md s9).

## 13. Stock firmware connect-word semantics, Ghidra-decoded (2026-12-18)

Q: does stock publish ref=3 at frame cadence? A: NO.

- `SetExeMode` (idm1 0x0112D9BC) body = assert gates then ONE
  full-word store: `ref<<28 | mode<<24 | adrs` -> `[ctl_table[chan]]`
  (= lane ctl_base + 0x310), `bx lr`. No loop, no timer, no frame
  task writes 0x310. (Gate asserts decoded: ref>8 -> 0x5CC,
  mode>3 -> 0x5CD, (chan4|5 & mode2) -> 0x5CE, adrs&0x1FFFE==0 ->
  0x5CF, ref>=9 -> 0x5D0; assert handler = 0x01131768, 269 xrefs.)
- The ONLY vendor writers of 0x310: (1) boot arm `CORE1_DSPEnable`
  (FUN_61001EE8): sysflag `thunk_FUN_0112C2F6(0x45C5)` [SRAM
  0x2008_5BA0 |= then MMIO 0x4110_0004, dual-write] then
  SetExeMode(0,2,0,3),(1,0,0,3),(2,2,0,3),(3,0),(6,2,0,3) —
  MASTER arm = 0x3000_0000 (adrs 0!); lanes BOOTED = 0,1,2,3 + 6
  (not 4/5); consumers 4/5 armed at runtime via mailbox vtbl
  (computed-call thunk 0x6107D4C0); (2) mailbox-dispatched task
  commands (runtime effect tasking).
- `GetExeMode` (0x0112DA36) = reads [ctl] and `ubfx r0,r0,#0x18,#2`
  = bits 24-25 are a STATUS readback: the scheduler writes engine
  state INTO the connect word (mc1r1 0x310 = 0x2010..0x2710 walk =
  that status). => the F0-ref re-publish observed on mc1r1 (vendor
  code absent) is the HARDWARE scheduler publishing status into
  0x310. ref is a status field, not an owner field: nobody "publishes
  ref=3"; the ARM write lands, and ongoing scheduler status-publish
  rewrites ref (F = idle walk state).
- Consequence: stock's mechanism = ONE-SHOT ARM into a register the
  engine mutates as its state word, under boot-armed conditions
  (boot-page tapreq pair tables, slot table, bring-up). mc1r1
  equivalents needed: master arm 0x3000_0000 (not 0x3200_2010),
  sysflag |= 0x45C5 dual-write, pair table on the MASTER boot page
  (V17 wrote consumers only), then mode0 consumer arms.

## 14. Vendor tasking-time law set, Ghidra-decoded (2026-12-18)

Full effect-graph boot sequence (SDRAM `FUN_6101CACC`, the effect-app
init, on Core1): registry ctor `FUN_61025D94` (OBJTBL 19x{engineObj,
0x2009DA00, SLOTREC+0x48i, 0, self} + tkernel_ObjStart x12+2) -> per
slot `vtbl+0x64` AddEffect (task numbers `DAT_610A689C[i]`) ->
`vtbl+0x58` ChangeDspMemoryAdrs(0,0x400,0,0) -> SetParam streams
`vtbl+0xc0/0xc4` -> FUN_6102a53a/FUN_61031396 (graph start).

Engine vtable `sdram1 @0x612BF964` (61 slots) key entries:
+0x58=0x0112F420, +0x64=0x0112F554, +0xc0=0x01131997 (thunk ->
EDM family FUN_0112EDE6/0112EFA2/0112F0D8), +0xbc read.

Driver primitives (exact):
- `CBmcDspDrv::SetDramIOProgPage` (0x0112CCEE): gates chan<=5,
  offs 1K-aligned <0x3000; page table entry
  `DAT_01138234[chan][(dst>>10)*4] = src | 0x8000_0000`
  (= the ctl+0x100 page-map words; mc1r1 boot identity-maps k->k).
- `CBmcDspDrv::CopyDramIOProgPage` (0x0112CC10): DMA window
  `DAT_01138218[chan]`: `[0]=dstPage|0x10000`, `[4]=srcPage|0x10000`,
  `[8]=busy` (spin !=0), loop per 1K block = the program-stream path
  (mc1r1 `dspload` replicates).
- `TriggerDramIOProgPage` (0x0112CD62): `ctl+0x140 = 2<<28 (2K) |
  8<<28 (8K)` (mc1r1 boot writes 2<<28 = 0x2000_0000, matches).
- `KernDataXfer_tail` (0x01121F2C): lane word shadow `obj+0x30 =
  prio<<28 | SUM(prio_i << task_i)` -> MMIO lane+0x318: task bits
  carry PRIORITY-NIBBLE values, not a plain mask.
- Mailbox `FUN_0112D664`: spin cmd bit31, write
  `0xC000_0000 | class<<28 | payload` (+ index port lane A/B),
  completion clears to 0xC000_0000 (mc1r1 kernel_ctl.rs mirrors).

V22 field result `[measured]`: certified seg1458 body (k1458_fx,
1251 words) in consumer lane 5, mode0 boot arm + continuous run +
full V21 config + chainA: P9 delta EMPTY, carries [], dt2 {} x3,
walk unchanged. MODE0-FRAME-EXECUTED-CONSUMER IS FALSIFIED at
register level: no register-visible arm makes the scheduler execute
lane programs and service DTs. Remaining vendor leg = the Core1
CBmcDspMgr object graph + tkernel task loop (DT servicing is an OS
service, not an engine register). Phase-2c scope = implement that
service loop (drivers above are the primitives; mc1r1 kernel_ctl.rs
has the mailbox law).

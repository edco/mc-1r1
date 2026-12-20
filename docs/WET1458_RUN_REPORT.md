# WET-1458 CAPTURE run report (2026-12-17/18, unattended session)

## Verdict
Liveness triple NOT reached on mc1r1. The ARM->DSP direct-write program
is EXHAUSTED (V10..V14, every door the survey identifies). The capture
platform is built and working; the decisive remaining trace is the
boot-time mailbox command sequence on the vendor OS (one MSC visit +
one panel action; probe ladder designed, see "Next").

## Platform (built, verified)
- Exfil engine (QSPI-flashed UMDW sysex hook) reads any address on the
  mc-107 stack: boot-ROM SHA `2ac61a90...d0b2` == README.
- Logger pat (v1a = wetcap-2.pat) boots on mc-107 + engine: ring 'WETR',
  SNAP magic live. Remote exfil over USB MIDI works unattended.
- Hook-toxicity law (CAPTURE_RUN1.md): entries that FIRE at boot
  (DspFlag trio, KernDataXfer, ChangeDspMemoryAdrs, mailbox) hang Core1
  in every medium (ITCM/pure-ITCM/SDRAM tramp). v1a (BootInit only)
  boots. Panel events (multi-FX toggle) do NOT touch the registry.

## Ground truth captured (mc-1r1 spec s8, s9 + mc-107-capture/data/)
- Registry: OBJTBL 19x0x14, SLOTREC 19x0x48 (type=4, chainA/B/C),
  arena 0x610A2744..2D18; chainA {0x4020+0x700i, 0x0700} = mc1r1 law;
  flag-pair {0x60+2i, 0x0002}; ZERO at BootInit -> built in boot
  tasking (pre-UI), never rebuilt by panel events.
- Vendor steady armed state (multi-FX ON, 19 effects): sys flag shadow
  @0x20085BA0 = 0x2700_7FFF; task-mask 0x3FFF_FFFF.
- Driver surface (spec s9): KernelCtl mailbox vtbl @0x612BFA40 (slot
  +0x30 = mailbox write FUN_0112d664: cmd 0xC0000000|class<<28|payload
  @0x4110_0044/54, busy bit31); EDM indexed aperture (index 0x4110_0040,
  data 0x4115_8000/04/08, read mirrors +0x10); SetExeMode/SetDspFlag
  per-lane MMIO tables (DAT_011381FC/E0); KernDataXfer 0x318 writer;
  FUN_6103293E page-map `0x80000000|frame` (cross-validates mc1r1
  dspslotctl/dspbringup exactly).

## Energize ladder (all runs: clean self-restore, k845 post BIT-EXACT)
- V10 baseline: stone-stable (no rotation).
- V11 DT0 ARM poke: DT0 is ARM READ-ONLY -> write dropped.
- V11b slot-space word 0x30 via `dspload @0x0060`: readback FAIL st=5
  (map space write-protected). Side law: hammer drives rotation
  (sys04 walks; confirms s5) -- rotation != liveness.
- V12 ground-truth constants (0x2700_7FFF, arms 0x3FFF): rotation,
  no triple; engine CLEARS our 0x310 (F0002010 every wave) = engine-
  owned connect.
- V13 EDM aperture flag write: data port does not latch plain pokes
  (handshake port).
- V14 mailbox class sweep 16x6: ALL 96 ACK (echo 0x18000000|pay),
  no class self-arms connect.
=> The scan engine services only pairs it registered ITSELF during
boot construction. mc1r1 has no ARM-side write that reaches that
state (every door enumerated + tested).

## Gates
- k845 Control A/B BIT-EXACT after every probe run (boot-back gate).
- mc-107 READ-ONLY clean at ebac7e4; roland-plugout-reveng clean at
  64270b7; mc1r1 tree clean (all committed).
- Card: FIRMWARE.INI = mc1r1 (boots, console ACM live); wetcaps +
  ladder inis on card; rig left ON, healthy.

## Next (ready NOW, one physical session) -- wetcap-17 BUILT (cap 0081244)
Gate-dodge design (CAP_GATE): every hook body returns immediately
until BootInit's snap opens the gate; the fatal early window runs
untouched. p17 = tags 2,3,6,7,8 (DspFlag trio, ChangeDspMemoryAdrs,
mailbox veneer, BootInit) SDRAM trampolines; tag5 auto-skipped
(prologue branch, builder WETCAP_PROBE filter). Card copy pending
(card offline at report time; WETCAP17.PAT + FIRMWARE.P17 staged in
mc-107-capture/sd/). Procedure = CAPTURE_RUN1.md "p17 kit" (COLD
boot required -- gate is in SDRAM): one MSC paste, power cycle,
DELAY insert + multi-FX toggle, power cycle back to mc1r1, exfil
0x6142_0000. Output = the vendor arming script (flag writes + EDM
streams + mailbox cmd words) mc1r1 must replay for the triple.

## Session 2 addendum (2026-12-18): publish law, scan-pin boot, V15-V18

**Console-publish FAT law (measured, rig = 6c56660):** buffered `send`
is safe ONLY in the root dir (large CREATE + delete+recreate proven);
subdirectory writes go invisible after a multi-cluster write
(/firmware), and /firmware/mc1r1 iteration stalls. `msc on` inert
(DEV_MODE=1, no MSC iface). Boot-reader diagnostic: mc-101-boot
`INI_BUF` = 0x2000_0120 (nm), SRAM0 peek-allowlisted, zeroed by the
stub before the read => residue proves which ini boot actually read.

**Publish path that WORKS (fully console, no card):** images -> root
(`/MC1R1A.C0A`, `/MC1R1A.C1A`, sizes verified in ls); ONE ini rewrite
`/firmware/firmware.ini` (52B, no comments) -> entry VISIBLE to
BootFs (INI_BUF residue = new content) -> boot loads root C0A +
PRELD-preloads root C1A. Rig booted the scan-pin build (git-0777c1e,
sha stamp shows 6c56660: build-time env staleness in core0/build.rs —
presence test = `dspscanpin` answers, old fw returns `ERR ?`).
k845 BIT-EXACT pre and post on the new build.

**V15/V16 (prev session) and V17 (store-program pair words, this
session): null.** V18 (scan pins, this session): pins ON st=0 x7
(310/004/318 x3 + consumer 310 x2), 24 waves, detector static x3,
post-k845 BIT-EXACT, pins OFF clean. **Null.** New laws from readback:
- `310_6 = 0xF000_2010` every wave: adrs(2010) survives (write-through
  law), ref field RE-PUBLISHED to F = scheduler-owned at frame rate;
  the 1 ms pin publishes ref3 between overwrites, wave reads sample
  post-overwrite. Connect-activation requires ref3 to survive the
  scheduler's frame publish — 1 ms cadence is necessary, not proven
  sufficient.
- `318_6/318_4 ~= sys04-1` counting every wave = the scan WALK runs
  (same rotation family as V11b); consumer `318_5` = pinned value
  (never walks) = tapreq service path inactive.
- Net: mc1r1 scan engine walks; WET consumer service never engages.
  Next lever: publish ref3 at FRAME rate from Core1 (audio-tick
  cadence, racing the hardware overwrite) and/or mode3 standalone path.

**V19 (boot-arm replay, spec s13): NULL, gates green (post-k845
BIT-EXACT).** Readback laws:
- Boot arms (0:2,1:0,2:2,3:0,6:2 ref3/adrs0) UNLOCKED the consumer
  walk: 318_5 now WALKS (0x08..0x81); V18 (tasking-only arms) left
  318_5 pinned. Consumer scan service requires the full boot arm set.
- 310_6 = 0xF000_2010 stable: tasking adrs 0x2010 HOLDS (adrs law
  confirmed again); only ref decays (F = idle status, scheduler-
  published per s13). mc1r1 has NO per-frame 0x310 writer
  (set_chan_run fires at manifest load only, core1/dsp_manifest.rs).
- 318 inter-lane pattern: 318_4=318_6, 318_5=318_3=318_0,
  318_2=318_4+5 = one global walk clock with fixed lane phases.
- P9 static / carries=[] / dt2={} across all 24 waves x3 rounds:
  the walk scans, slot-table CONTENT is the missing leg. chainA
  {0x4020+0x700i, 0x0700} entries (vendor registry) are never
  populated on mc1r1 (no registry; probe loads program DRAM, not the
  scan slot table). REGISTER-LEVEL ARMING IS EXHAUSTED: V10-V19
  cover connect values, arms, flags, pairs, boot-mode sets, pins at
  1 ms cadence. Next step = Core1 scan-servicing module (slot-table
  publisher, planned Phase-2c firmware work; primitives:
  core1/src/idm_edm.rs, page-map law FUN_6103293E spec s9).

**V20 (ChainA slot-content publication): NULL, gates green.** 19
entries {adrs 0x4020+0x700i, value 0x0700} (s8.2a vendor law) written
into master PRG RAM (words 0x2010+0x380i, pages 4-6, identity-mapped
by init_dsp_chan_maps) via the slot-offset loader `dspload 6 @4020`
(16129 words, st=0 readback-verified). Walk bit-identical to V19, P9
static. Law: the scan walk does NOT consume page-4 PRG slot entries
written by ARM -> chainA adrs is not a plain PRG slot table read by
the walk; vendor chainA lives in the Core1-OS registry arena (SDRAM
0x610A_xxxx), consumed by OS tasking, not by the scheduler walk.

**V21 (V20 + vendor lane bring-up s9.5): NULL, gates green.**
dspbringup 6/4/5 (FUN_6103293E lane-config region +0x00..0x40, the
config mc1r1 boot skips) added before boot-arm replay: walk pattern
loosened (318_4/318_6 diverge at several waves vs V19/V20 lockstep)
and ONE transient non-F ref observed (wave 19: 310_6=0x2000_2010) =
bringup perturbs scheduler state, no liveness. Cleanup re-issues
boot arms after clearing chainA.

CONCLUSION: every probe-addressable leg is now published AND probed
- connect/arms (V10-V16), pins at 1 ms (V18), pair flags (V17), boot
mode set (V19), slot content (V20), lane config (V21). The liveness
leg is vendor Core1-OS tasking (registry-driven mailboxing): the
remaining implementation is a Core1 Rust task that owns the registry
(OBJTBL/SLOTREC/chain analogues) and drives the mailbox protocol
(s9.2: cmd reg 0x4110_0044 bit31 busy, class<<28 payload; s9.3 EDM
aperture 0x4110_0040 index + 0x4115_8000 data ports). That is the
Phase-2c servicing module, firmware scope, publish path proven.

**V22 (certified seg1458 body in consumer lane 5, mode0 boot arm,
continuous run): NULL, gates green** (k845 post BIT-EXACT; one
aborted early run self-restored clean). P9 delta empty, carries [],
dt2 {} x3. Consumer-model falsification completes the V-series:
V10-V22 cover every register-addressable leg (connects, arms, mode
sets, flags, pairs, pins@1ms, chainA content, lane config, live
effect body). Liveness requires the vendor Core1 OS DT-servicing
task (spec s14 law set; primitives = kernel_ctl.rs mailbox +
dram_io windows). Phase-2c = Rust service-loop module.

## Session 3: detector truth, m5 rail, first positive (V24/V25)

**Detector control (probe_wet_detector_control): DETECTOR BLIND.**
The V10-V23 liveness triple (P9-static/carries/dt2) stays static
through DEMONSTRATED execution (160 continuous k845 runs on lane 4):
dt2 addresses and P9 taps do not react. All 14 V-nulls are
non-conclusive w.r.t. this triple; P9-static means "P9 cells not
written", carries/dt2 measure a domain the probe lane never enters.

**The live rail (m5, re-verified green x3 on scan-pin build):**
standalone image on lane 6 + `dsprun` + poke DSPM_RUN(0x4110_2310)
= 0x3200_0144 (ref3|mode2|TASK adrs 0x144). P9 mirror cells update;
the tapreq service counter P9[4013] saturates 511 (0x1FF) in BOTH
control and passive = ONE burst of service per load, not a live
counter. Task-region law: the word window at/after 0x144 is executed
per serviced frame; NOPs at the task base execute and stall (V24's
flat controls: layout, not mechanism).

**V25 (m5 rails verbatim; control + passive boot-arms-only):
ENERGIZED (one-shot), reproduced x3, k845 BIT-EXACT pre+post.**
Passive = load + feed + V19 boot arm set, NO dsprun, NO connect
poke: P9 cells 0x4014/0x401A CARRY THE 0.5 FEED at +0.1/0.4/1.2 s
- the first positive energize signal of the campaign: boot arming
alone drives task-region execution (the WET parameter law, P9 = the
WET param domain, is achieved). CLIMB phase: P9[4013] constant 511
over 24 s = service is ONE-SHOT per load, not per-frame; audio
carries/dt2 remain the untouched domain.
Scope: ENERGIZED = P9-feed-tracking under boot arms (the witness
must be REDEFINED: P9 tracks feed = energized; carries/dt2 demoted -
they never witnessed anything, even demonstrated execution).
OPEN: per-frame continuous passive service (climb) and audio carry.

Tools: probe_wet_detector_control (control), probe_wet_energize_v24
(task-region layout law, negative), probe_wet_energize_v25 (m5-rail
passive, POSITIVE x3).

**V25 phase D (feed-track, decisive): P9 STALE.** Re-feed 0.25 with
no reload: P9 0x4014/0x401A stay 0.5 through 12 s => the passive P9
stores are ONE-SHOT (post-load pass), not per-frame. Boot arming
alone does NOT sustain task service - fully consistent with the
V-series; the only per-frame task-execution law on mc1r1 remains
m5's dsprun + DSPM_RUN connect. Phase-2c (Core1 service-loop module)
is the confirmed path to continuous WET service.

## Session 4: Phase-2c module v1 shipped, service law fully located

**Phase-2c deployed (console publish, git-539b862 C1A only):** Core1
boot energize installs the CERTIFIED seg-1458 program on lane 5
(gen tool = k1458_fx.asm.json body + relay prologue/epilogue + yield
tail + poked-slot pass-through seeding; DspLoad-law load sequence).
V27 A: PRG5[0] = 0x0C03_5FE0 readback = INSTALLED. Boot clean
(dspscanpin answers, INI_BUF residue = root ini); rollback banked
(ROLLBACK_MC1R1.C1A = git-43d5cd3). k845 BIT-EXACT post-deploy.

**Service law set (V27-V29 + lane-1 test, all measured):**
- `SetExeMode(chan,mode,adrs,ref)` CORE1_DSPEnable (FUN_61001ee8)
  decodes EXACTLY to the V19 boot arms: (0,2,0,3) (1,0,0,3)
  (2,2,0,3) (3,0,*,*) (6,2,0,3); lanes 4/5 are NOT armed by the boot -
  the vendor FX-graph boot (FUN_6101bb2a/6101da42 -> FUN_6101CACC ->
  engine vtable) arms them. DspFlagOrStore(0x45C5) precedes the arms.
- On mc1r1 ALL lane 0x310 words read 0xF000_0000 at steady state,
  lanes 0..6 inclusive (lane-1 test): every owner write (dspslotctl,
  scan-pin) is reclaimed by the scan HW at wave time; V19's boot-arm
  readings are transient post-boot values. mc1r1 has NO owner task
  re-issuing arms (vendor Core1 engine task = absent; fx_engine.rs =
  DPC coeffs only) -> NO lane executes on scan-pin boot; production
  audio runs on the Core1-side synth/bypass path.
- mode0-adrs0 scan-pin (0x3000_0000, st=0, 1 ms publish, arm visible
  in wave gaps) does NOT execute the installed lane-5 program; ref2
  pin (0x3200_0000) is gate-rejected (st=4). dsprun(5,64) + pin = no
  relay. Sustained service = (lane connect + task-mask 0x318 +
  master mask 0x4110_0004/0x318 + engine re-issue) as a SET, written
  by the vendor engine task (0x4110x318 values drift = engine-owned).

**V28 law:** dsprun/arms with feed-poke races = relay witness needs
the poke-loop sampling shape (V27 B). V29 law: dspslotctl 0x310 arm
on lane 5 RECLAIMED (HOLD law has an idle-lane exception).

**Verdict:** program+install+witness rails are ALL live and
certified; the single gap = the vendor tasking-service SET (owner
re-issue). Phase-2c v3 = Core1 tasking module: decode the engine
graph-boot SetExeMode/task-mask sequence (FUN_6101CACC callees +
vtable 0x612BF964 entries) and re-issue the SET at frame rate.

## Session 5: asset map, window alias law, full-stack nulls (V31-V34)

**Asset map (vendor QSPI archives + programs.json).** `adrs` in
programs.json = PRG **halfword** address (word = adrs/2). The FX
executor kit: seg 3 = DSPM master (chan 6, adrs 0, 19,523 hw);
seg 42 = FX-lane BASE program (chan 5, adrs 32 = word 16, 15,683
hw); seg 1458 = WET slot (chan 5, adrs 0xA000 = word 0x5000, 1,316
hw). Every FX lane carries its base at word 16; effect segs live at
their slot adrs. `init.lzs` (C0C) = LZS-compressed PRJ5 seed; SPF/WPF
= instrument assets (not DSP segs). SLOTREC chainA table = slot
DESCRIPTORS (ptr=0x4020+0x700i, cnt=0x700) = V20 chainA grid law;
content = effect segments at their adrs (e.g. segs 313-316 at
0x4020..0x5520 stride 0x700).

**Window alias law (measured).** Lane PRG has two views: the old
law `0x4180_0000+chan*0x1_8000` (lane 5 = 0x418A_0000) WRITES land
in the lane PRG (peer-visible at `DSP_HW_MAPS[5].prg_base` =
0x4196_0000), but its self-READ returns chan-4 DT0 IEEE data cells
(poke 0x3604FF75 -> readback 0x3EB07000). `0x4196_0000` (vendor map)
is the authoritative PRG view. Consequence: V27 A install certification
IS valid (boot write 0x418A.. -> readback echo matched), and readback
must use 0x4196_0000.

**dspload laws.** `word_off` = halfword adrs, u32 base = adrs/2.
`word_off==0` = bring-up path: chan-map init + **NOP-fill (0x00010001)
of the whole 0x4000-word window** - V32's final "park" (`[0x0A02,
0xFF70]` @0) erased the whole PRG and faked the word-16 NOPs; NEVER
park after publishing. `st=1` = image exceeds the window guard
(MAX_SEG_HALFWORDS 0x8000): seg1458 @word 0x5000 exceeds it ->
publish slots via raw pokes into 0x4196_0000.

**V31** mailbox ports 0x4110_0040-54 (FUN_0112D664 service law):
boot values ARM-owned, kicks never DSP-acked (bit31 pattern
unchanged at 20 ms) = no executor consumes the mailbox. **Null.**

**V32/V33** vendor executor stack on lane 5 (seg42 @adrs32,
seg1458 @word 0x5000, PRG-certified via 0x4196 readback: word16 =
0x3604FF75, slot = 0x0A02FF71) + mode0 adrs-16 scan-pin + dsprun
kick: relay/mirror/bus ALL static. Full certified program stack +
connect = inert walk. **Null.**

**V34** vendor DSPM on its own lane: seg3 (19,523 hw) loaded on
lane 6 (st=0) + PROVEN rail pin 0x3200_0144 (mode2 adrs 324) +
lane-5 task set (stack, pin 0x3000_0010, 0x318 bit5): relay static,
mirror drift 0. The vendor master program in PRG with NO Core1-OS
registry context (SLOTREC/OBJTBL arena 0x610A_xxxx, engine obj
0x612BF964, SRAM 0x2009DA00 - all built by vendor Core1 code at
boot) walks nothing. Reboot-restore law: `reboot` restores ALL lane
state (Core1 re-install + scan HW); k845 post-BIT-EXACT. **Null.**

**Tasking SET closure.** The direct-console legs are exhausted:
program presence (certified), connect word, task masks, sys flag,
rail kick, mailbox, and the vendor DSPM program itself are all
inert without the vendor Core1-OS boot context (registry arena +
engine task + tkernel loop). Phase-2c v3 scope = a Core1
tasking/registry module (SLOTREC/OBJTBL arena + graph-boot arming +
per-frame owner re-issue); pure-MMIO tasking is conclusively dead.

**V35 law:** raw-poke install @word0 + dsprun on BOTH lanes = relay
static; cause = install path skips `dspload` bring-up (register-mode
ctl20 + chan-maps), not the lane.

**V36 law:** certified SEG1458_FX_MICROCODE (1282 hw, relay
prologue/epilogue) on the EXACT k845 bring-up path (dspload word_off
0 + dsprun 16) = relay/mirror static on BOTH lanes. The k845 path
executes k845_comp (3/3 non-zero) and NOTHING of the production-shape
program.

**V37 law (WET e2e compare on silicon):** `compare --dsp 5
--prog-a stock:1458 --prog-b k1458_fx.asm.json --out-cells 200A,200B
--seed-poked-auto` = full seeding works (48 poked relocation pairs
tank1..5_ka/kb, wet_gate, ca_cb_gate; harness splices the `cond
0,15,8` store site -> unconditional st [200A],[200B]) and the run
executes clean, but 0 output frames across all seed shapes (8s with
delay-zero, 8 + bank6, 1024 + no-delay-zero @ DSP_CAP_MAX_SAMPLES).
Consolidated interpretation: k845_comp = SINGLE-BLOCK jump-free
program (executes under the plan kick); k1458 = production multi-
block program (jump_target_block + frame law) - the plan kick does
not run multi-block production programs; the store site never
executes. Frame cadence (the vendor tasking SET) is the precondition
for ANY production-shape program on silicon.

**Phase-3 conclusion (Session 5):** the harness/plan kick is a
single-block e2e witness ONLY. Repeatable WET-segment energize
requires the Core1 tasking/registry module (SLOTREC/OBJTBL arena +
graph-boot arming + per-frame owner re-issue, spec s13/s8.4) - the
sole remaining implementation leg; k845 post-gates BIT-EXACT
throughout.

## Session 6: Phase-2c v3 shipped (wet_tasking owner module)

Module `core1/src/wet_tasking.rs` (with gen-tool embedded vendor stack
consts; C1A 63 KB): boot installs the production PRG layout (relay
program word 0, seg 42 word 16, WET slot word 0x5000), materializes
the SLOTREC/OBJTBL arena (type-4 records, chainA descriptors
{0x4020+0x700i, 0x700}, WET slot 14 = adrs 0xA000 len 0x524, chainC
descriptors, MC1R engine stamp), and the 1 ms tick re-issues the
tasking SET (masks 0x318(5)=prio2|E6-bit5, 0x318(6)=prio2|task2,
pair page {0x60+2i}=2, arena stamp) while the scan-pin loop carries
connect 0x310(5)=0x3000_0000, rail 0x310(6)=0x3200_0144, sys flag.

**Alias law (refined):** the legacy 0x4180+chan*0x18000 window
write-aliases at SOME offsets (word 16 probe matched) but NOT at
word 0 - v3-boot PRG read 0x0 at the authoritative window; writing
via `DSP_HW_MAPS[chan].prg_base` (0x4196) certified ALL THREE
placements (word0 0x0C035FE0, word16 0x3604FF75, slot 0x0A02FF71).
V27 A-certify now reads 0x4196. Arena lives at 0x2008_8000 (Core0
peek window; clear of the control cells and the vendor kernel-shadow
block 0x2008_5B80.. - which the ground-truth capture confirms as the
vendor DspList shadow region, sram.rs DSP_ACK_WORD law).

**SET live-verification (console, v3 boot):** arena stamp TICKING
(13620->14122 in 0.5 s), OBJTBL/SLOTREC records correct, pair page
= 2/2, ctl6 = 0xF000_0144 (rail adrs 144 SURVIVES the wave reclaim
- the mode2 rail is retained by the scan HW!), ctl5 = 0xF000_0000
(connect reclaimed every wave), sysflag 0x1D (mix-state bit set,
0x2700_7FFF pin not visible), masks read 0x49 (module writes
0x2000_0020 reclaimed to idle 0x49 = mask words are scan-owned too).

**V27 witness on v3: PARTIAL** (installed 3x-certified; relay/bus
legs static). Full ARM-side SET + certified production layout does
NOT execute the lane: 0x310/0x318 are scan-OWNED (reclaimed every
wave to F0/0x49) - the vendor ARM only ever wrote these through the
Core1-OS engine whose per-wave ownership lives in DSP-side walk code
(seg 3 pair-table legs), i.e. the executor leg is DSP-program-side,
not ARM-MMIO-side. V34 null (seg3 inert) + V37 law (multi-block
bodies un-kickable) bound the remaining gap: reproducing the walk
requires the vendor DSPM program's boot context (vendor engine
binaries), not reachable from mc1r1 by MMIO.

**Verdict:** Phase-2c v3 is the complete ARM-side tasking surface,
every layer console-certified live. The WET-segment execution gap
is now provably INSIDE the DSP-side scheduler program. Next
candidates: (a) pair-table WRITE-AND-KICK replay at the m5 rail
adrs 324 in lane-6 boot page (V20 pair law is vendor scan-body,
mc1r1 id-3 has no pair table - extend mc1r1's own scan body with a
pair-walk leg for lane 5 = firmware scan-body edit); (b) accept
harness-path-only WET certification (V37 seeding law) for
Phase-1b, deferring live-bus energize to a vendor-engine port.

## Session 7: OVERLAP/NOP laws + registry replay = seg 3 ALIVE (first DSP-side tasking)

**Corrected premise:** V27-B was NEVER green (Session-4: "mc1r1 has NO
owner task... NO lane executes on scan-pin boot"; boot arms =
(0,2,0,3)(1,0,0,3)(2,2,0,3)(3,0,*,*)(6,2,0,3) = lanes 0,1,2,3,6 only;
sustained mode0-adrs0 connect5 pin = proven NOT to execute). The
"green v1 witness" premise is dead; energize law = vendor SET only.

**v3.1 OVERLAP law:** PRG address space is ONE space per lane:
vendor layout (base program word 16) OVERLAPS the 641-word relay at
word 0 (16 < 641) - the V33 vendor publish punched through the relay
body = inert walk. Disjoint live layout: relay@0, seg42@7168,
slot@0x5000 (all inside the 0x6000-word stride window).

**v3.3 NOP-fill law:** the production DspLoad bring-up NOP-fills the
PRG window (0x0001_0001); v3 windows read 0x0 behind the program
(v3.2 cert w641=0) = per-wave walk dies on zero words. Boot now
NOP-fills executor stride + vendor view before placement.

**Console poke law:** Core0 poke allowlist = SRAM0 0x2000_xxxx,
SDRAM 0x6000_0000..0x602C_C000, ITCM0, BMC, PPB (SARAM 0x2008 is
PEEK-only). Vendor-boot gate cell = 0x602C_BFFC (SDRAM_RW tail,
thousands of KB past Core0 .bss; magic 0x5652_3001; survives reboot).

**v4 REGISTRY REPLAY = BREAKTHROUGH (console-armed vendor boot):**
boot installs seg 3 (vendor DSPM master, 19,524 hw) on the lane-6
boot page + replays the mc-107-capture registry VERBATIM
(CLUSTER@0x610A27A0, SLOTREC@0x610A2DB4, OBJTBL@0x2009F62C,
kernel-shadow words@0x2008_5B80) + runs lane 6 + sustains the SET
pins. Live state (first time in campaign): rail CONSUMED
(ctl6=0xF000_0144 persists), MASK5 DRIFTING (0x18/0x29, off idle
0x49 = DSP-side scheduler writes = the "0x4110x318 drift =
engine-owned" ground-truth law REPRODUCED), and seg3's program
LOADER ACTIVE: it rewrote lane-5 PRG words (w0=0x0090F9C2,
w16=0x3D06004E) + NOP'd my legacy placements = it is fetching
program bodies from the SDRAM workspace - which holds mc1r1's own
10 KB sdram1, so it loads GARBAGE. The scheduler is real; its
program image is missing.

**Window law refinement:** legacy 0x4187_8000 and vendor 0x4196_0000
are DISTINCT views (v4-boot: L5 w0 = 0x0090F9C2 while V5 w0 =
0x0C035FE0 relay intact) - seg3 loads the legacy/executor view;
V33 certified the vendor view. Dual-write covers both.

**Serial renumber law:** the USB-CDC console bridge re-enumerates
across reboots (ACM0 -> ACM1 observed); harness auto-falls-back to
the first /dev/ttyACM* now. `h.ver()` is the version call.

**Next leg (v5):** give seg3 its program workspace: locate the
loader SOURCE addresses (identify the SDRAM words seg3 copies -
0x0090F9C2 trace), then install the vendor program bodies (QSPI
extracts / programs.json segs) at those addresses via console/DspLoad
chunked replay = full vendor graph boot replay = WET slot executes
from the registry chain (adrs 0xA000, descriptor 0xA220 grid).
Vendor sdram1.bin = 3.7 MB image (VMA 0x6100_0020+0x389B00): too big
for .rodata embed; targeted per-seg install is the path.

**State:** rig plain-boot healthy (gate=0, relay@0, stamp TICKING,
mask5 idle 0x4a); k845 BIT-EXACT green on plain boot; lint 156 PASS.

**v5 seed clue (offline):** the garbage word 0x3D06004E seg3 loaded
into lane-5 w16 occurs (LE) in RPG69_C1A_up.bin at file offsets
0xBF80..0xC04E = the Core1-code region (ITCM1-vicinity), while
0x0090F9C2 is absent = seg3's loader is reading a mixed bus-visible
region (not SDRAM-only). First armed-boot action: snapshot-diff the
bus regions (ITCM1/SDRAM 0x6100_xxxx) around boot to pin the loader
source addresses.

## Session 8: v5.1 - loader source pinned to the ARM-RPC boundary

**v5.1 (vendor vtable slice @0x612BF000, armed boot):** the OBJTBL
engine-vtable words at 0x612BF964 = 0x0113191D/0x01131A11/
0x0112EA11/0x0112EA17 = CORE0 VENDOR CODE POINTERS (ITCM0 overlay
region, unmapped on mc1r1 - our Core0 = mc1r1, max 0x0105_0000).
Mechanism pinned: the DSP-side seg3 boot walk DOES NOT load programs
from memory itself - the vtable entries are ARM-side engine methods:
program loading is an ARM (Core0-OS) SERVICE reached via the kernel
handshake (DspList cells: DspListKick 0x0112C20A -> 0x2008_5B84,
DspListFlush 0x0112C4F4 -> 0x2008_5B94, ack 0x2008_5B9C = the
sram.rs DSP_* law cells; ground-truth @5B84 = 0x0112C27D = DspKick
mid-loop). The DSP-side "fetch" seen filling lane-5 PRG = derefs of
those unmapped ARM addresses = stable bus garbage (the shifted
mc1r1-code byte stream at L5 w0..w7).

**Scheduler activity (armed boot, v5.1):** masks drift (0x5A/0x2E),
lane 5 was RAILED (ctl5 = 0x2000_0000 = mode2 task executed, adrs 0)
in the v4-boot trace, and the chainA SLOT GRID is being populated:
slot 0 (word 0x4020) = 0x7FE20010 = a fetched word; WET grid slot
(word 0xA220) = 0 = NOT populated (the fetch for slot 14 died on the
unmapped chain). The scheduler walk is REAL; it is asking the ARM
for program bodies.

**v5.2 = the DspList responder (ARM side):** implement the vendor
program-load service on mc1r1: watch the DspList request cells,
service descriptors by copying the vendor program bodies (from the
embedded sdram1 slices / per-seg embeds) into the lane PRG windows,
set ack (DSP_ACK_WORD law), iterate. mc1r1's production DspLoad
handler law (core1 main.rs ~430-500) is the load-side half; the
DSP->ARM request side (list-entry format, DSP_EVENT_PTR/DSP_DESC_IDX/
DSP_FILL_SRC/DSP_LIST_CTL semantics per 0x0112C20A/0x0112C4F4) is
the decode target - Ghidra App1_Main_decrypted.bin (Core1 base
0x6000_0000) + ground_truth_notes kernel-shadow values are the
inputs. On service, slot 14 receives seg 1458 = WET energize.

## Session 8b: v5.2 listed-memcpy = vendor BASE program EXECUTES on lane 5

**DspList decode (Ghidra, vendor Core0):** FUN_0112c0e0 =
`DSP_listed_memcpy(dst,src,len)`: chunked (<=0xFFF words) entries
{dst, src, data=0x200A_78B4+i*4, len|0x0400_0000} stride 0x10 at
0x200A_78A4 (32 max), count -> 0x2008_5B8C; FUN_0112c20a kick: ctl
0x2008_5B90=0x8001, event 0x2008_5B84=&LAB_0112c27c (0x0112C27D =
the ground-truth capture value at @5B84 - law confirmed), last-entry
src |= 0x8000_0000, entry-0 words + ctl -> mailbox 0x4003_1120..30;
FUN_0112c4f4 flush + FUN_0112d46c ack: state 0x2008_5B94 1->2->0,
ack bit2 @0x2008_5B9C. Semantics on mc1r1: the ARM (us) EXECUTES
the copies - we own PRG-window writes; the mailbox is a DSP
doorbell (no acker on mc1r1 = bounded spin, non-fatal, cell 0xA300).

**v5.2b placement law (measured):** seg 3's boot walk overwrites
earlier placements -> stage + copy AFTER lane-6 start + settle
(50k dsb loop); result: seg42 head 0x3604FF75 @word16 AND seg1458
head 0x0A02FF71 @word0x5000 SURVIVE in BOTH views. Staging:
0x6130_0000/0x6130_8000 (free SDRAM).

**CONNECT law (measured):** CONNECT_WET=0x3000_0010 (mode0 adrs 32
halfwords = word 16 = BASE program): the adrs field SURVIVES
(ctl5=0xF000_0010, first time) and **lane 5 executes the vendor
BASE program per wave** (dt1 cell 0x2008 transient 0x0B010000 =
lane-side writes; the mode0-adrs0 record was proven inert, V34).

**WET witness status:** WET slot resident + BASE live, bus 0x6020
= 0 with silent mix (no energy in graph; dt0 feed pokes reclaimed =
mix owns the bus). Next witness leg: drive REAL audio (C0Cmd
NoteOn -> Core1 synth -> FX bus) on an armed vendor boot and sample
0x6020/1 + bank-3 0x60A0+i = WET decay = energize certification.

**Plain-boot discipline:** gate disarmed after every armed session;
k845 BIT-EXACT green.

**Audio-feed witness (armed boot, tone 440):** the production graph
runs REAL signal: FX-bus feed cells 0x0300 stream live (0x30000000/
0x30800000/0xB0000000/0xB0800000 raw SD31 alternation) and lane-5
dt1 0x2008 is written (0x0B000000) - first end-to-end data flow on
the production FX lane. WET output cells (0x200A/B, bus 0x6020/1)
stay zero; slot-14 dispatch adrs = 0xA220 = body word 0x110
(resident, 0x2207148B) - WET entry is the MID-BODY word (slot header
law: dispatch adrs = seg adrs + 0x220 hw). Run-to-run nondeterminism
observed (cells live in one armed boot, static in the next): the
graph-boot timing window vs our settle loop is the tuning knob;
pair page for slot 14 (grid 0xA220 window vs body adrs 0xA000) and
chainC state are the open legs.

## Session 9: v5.3 = WET DISPATCH RESIDENT + MOVING FX-GRAPH AUDIO (energize frontier)

**Keeper law (v5.3):** PRG reads read back in a lane form that
differs from the staged word (write 0x3604FF01 reads 0x3604FF75) -
a keeper comparing dst-readback vs stage keeps a 9.3K-word/ms
re-copy storm that rewrites the live program under the running
lane = graph static. Keeper = self-calibrating shadow (post-copy
readback), full re-copy only on seg3-loader head overwrite.

**Rail law (v5.3, measured):** dropping the per-wave 0x3200_0144
lane-6 rail pin = ctl6 UNCONSUMED (0xF000_0000) = seg 3 inert: the
rail IS the scheduler's execution mechanism (scan-type burst from
adrs 324 per wave, m5). Restored.

**PEEK laws (measured):** console peek max 64 words; dt-bank window
peeks safe only at 16-word chunks (64-word peeks stall the console
readline = silent fake zero-hit scans); IOMD bank3 window reads
return PRG transaction residue (slot-head 0x0A02FF71 / 0x3604FF75
words across the whole window) = the 0x6020 production-bus witness
is READ-DEAD on mc1r1 - the WITNESS = the lane-5 DATA banks
(dt0/dt1 raw mirrors).

**CONNECT law (v5.3):** CONNECT adrs = 0xA220 (WET slot-14 dispatch
adrs) SURVIVES: ctl5 = 0xF000_A220 = production lane 5 dispatches
the WET program per wave (V34 adrs law at the slot adrs).

**ENERGIZE EVIDENCE (armed boot, tone 440, probe v29 CAM):**
- PAIR-FLAG BAND (dt0 cells 0x5F-0x82 = 0x4190_017C-0x0208) reads
  MOVING SD31 AUDIO values (0x30000000/+0.375, 0xB0000000/-0.375,
  values shift cell-by-cell tone-sweep vs tail-sweep): the 0x0002
  writes are CONSUMED = the graph pair/dispatch band is executing.
- Lane-5 dt1 coefficient/state cells read real floats (0x3db00000,
  0x3d9a1742, tank band 0x43ff5000/0xbc421b79/0x3c44615f).
- POST-TONE (tone OFF, tail t=22-28 s): FX band cells KEEP MOVING
  (0x4190_01A0: 0x30000000 -> 0xBDC17442 -> 0xB0000000 ->
  0x3E312642 = +0.172): graph state rings with NO feed = reverb
  ringing on the production lane = the WET energize frontier.
- Feed cells 0x0300/1 stream tone transients (0x80000002/0x2).
Settle law: scheduler state evolves over MINUTES (streaming
appeared ~40 s into a boot; witnesses sample the full timeline).

**Plain-boot discipline:** gate disarmed + reboot after every armed
session; k845 BIT-EXACT green; lint 156 PASS; rig plain healthy.

**Next (Phase-1b):** swap the slot-14 body to the eDSL build
(k1458_fx.asm.json at word 0x5110, entry = dispatch adrs 0xA220
law) and run vendor-vs-eDSL CAM compares over the lane data banks
(same boots, same tone protocol; the IOMD bus mirror is dead per
law, the banks are the compare surface).

## Session 10: v6 = eDSL WET boots on the production lane (Phase-1b swap LIVE)

**v6 gate VR02 (0x5652_3002):** same vendor graph boot, slot-14 body
= the certified eDSL WET build (packed stage_prg), connect adrs =
0xA000 (entry word 0 law; vendor body = 0xA220 slot-entry law).
Measured: ctl5 = 0xF000_A000 (adrs survives), word 0x5000 head =
0x0C035FE0 (eDSL prologue) - the eDSL program dispatches on the
production lane.

**A/B CAM compare (v30, identical tone protocol):**
- vendor boot: 66 live cells; eDSL boot: 79; intersection 43.
- **36 eDSL-ONLY cells** (vendor boots NEVER show them), incl. a
  sign-flipping +/-2.439682 series at dt0 cells 0x2E-0x30
  (0x4190_00B8-0x00C0) = the eDSL program's state signature in the
  graph pair/flag band; 23 vendor-only cells (e.g. 0.085938 at
  0x01B8/0x200B) = the vendor body's footprint.
- The swap CHANGES the lane data footprint = the body in the slot
  slot executes (this is the Phase-1b compare surface: per-cell
  populations + trajectories, NOT the read-dead IOMD bus).

**Feed law (v6, measured):** on vendor-graph boots the FX feed
cells 0x0300/1 = mix-owned ZERO + flag transients (0x80000002/0x2):
`tone` streams the Core1 audio path but NOT the FX bus; console
feed pokes read back 0 (reclaimed). The eDSL interface cells
0x2008-0x200B carry graph-pool values (0x3DB02000 = 0.0344
everywhere) = upstream graph writes dominate them; program
execution is witnessed by the ONLY-CELLS delta, not by those four.

**Witness discipline:** identical protocol per boot (tone 60 s, CAM
2/12/22 s, tail 40 s) - the only variable = the slot body.

**State:** rig plain (gate 0), relay@0 resident, k845 BIT-EXACT
green, lint 156 PASS.

**Next legs:** (1) decay quantification: 2 Hz x 60 s tail on the
sign-flip band = amplitude trajectory = the reverb-decay
certification; (2) straddle: vendor body in slot 14 + eDSL body in
slot 15 (adrs 0x9900 = word 0x4C80, dispatch 0x9B20) = both
footprints in ONE boot.

**Decay-leg boundary law (measured, eDSL boot #2):** the +/-2.44
state band read ~0 on a fresh eDSL boot (was live on boot #1) -
graph state at boot is DISTRIBUTIONAL (settle law), the swap
fingerprint is boot-CONDITIONAL. Single-boot decay quantification
is unreliable; the band must be sampled across boots (v30 A/B
protocol already logs populations + trajectories per boot = the
distribution surface). Rig restored plain; k845 green.

## Session 11: v7 fix-first program (wipe / consumption-lock / feed gate)

**Fix-first premise (user-directed):** boot statistics certify a
broken boot; the vendor rig is deterministic at boot, so the
distribution is OUR defect and the fix precedes certification.

**v7 wipe (falsified, law banked):** zeroing dt0/dt1 banks at boot
did NOT collapse the boot-to-boot population distribution, and it
STARVES the graph (banks carry graph-loaded coefficients/state:
live cells 66->32 vendor, 79->20 eDSL). Not reboot residue.

**v7.1 CONSUMPTION-LOCK law:** scanpin frame-rate pins +
unconditional tick publishes race DSP wave consumption (independent
clocks). Pins now land once at boot_install; the tick re-arms ONLY
on a consumption edge (readback != pin). Measured: within-side
boot-population diffs 68->60 / 73->60 - improved, NOT collapsed.
Residual nondeterminism = free-running ARM loop timing (sub-wave
phase at placement); absolute determinism needs an ARM<->DSP shared
frame lock (deep leg).

**Determinism measurement law:** CAM populations are PHASE
SENSITIVE - single-instant CAM is a phase sample of moving signals;
compare only AGGREGATED populations (v30 protocol, 100 s windows).
Measured: within-side agg diffs ~= cross-side agg diffs =
single-boot "fingerprints" (Session 10's 36 eDSL-only cells, the
+/-2.439682 series) are TRANSIENT SAMPLING NOISE (the +/-2.44 pair
appeared in a vendor boot too) - NOT program signatures.

**v7 STRADDLE (VR03, shipped, resident-verified):** vendor body
slot 14 (connect 0xA220) + eDSL body slot 15 (window word 0x5490 =
adrs 0xA920, pair flag 0x7E; 641 words < 0x380 window): s15 head
0x0C035FE0 resident on straddle boots, 0x1FE45FE6 (NOP) on vendor
boots. Footprint comparison remains noise-limited (see above).

**v7.2 FEED GATE (energize chain PROVEN live):** the relay (word 0)
gains a feed-inject stage: dt1 gate cell 0x21FC -> FX feed
0x0300/1 per wave; boot_install injects 1.0 (vendor boots), 0
(plain = today's mix-zero feed, plain-safe). MEASURED (probe 1):
gate 1.9688 -> feed0/feed1 1.9688 (99/99 samples) -> wet_in
0x2008/9 1.9688 (99/99): the injected signal propagates TWO HOPS
through the live graph on the production lane. wet_out1 showed
1.9688 (the pass-through dry value) = the first signal-dependent
WET output sample on the lane.

**dt1 pool law (v7.2b):** dt1 cells are graph-pool-owned -
boot_install's 1.0 was hijacked to 1.9688 (probe 1) / 0x21FD to
512.0 (probe 2): graph pool constants occupy our gate cells; the
feed VALUE is pool-driven, the CHAIN is proven. Flag stage (v7.2c,
V37 cond 0,15,8 = bit 8 of cell 15; harness law: the vendor body's
output store is that bundle and STANDALONE segments wedge in it):
relay copies dt1 0x21FD -> cell 15 per wave; source hijacked to
512.0 (float, bit8=0) = cond stays closed = vendor store site
armed via pool-proof cell is the open leg.

**Relay-liveness distribution law (probe 2):** wet_in 0/99 on the
probe-2 boot vs 99/99 on probe 1 = word-0 relay execution is
boot-DISTRIBUTIONAL (settle law) - the same nondeterminism wall
now witnessed on the relay itself; a per-wave-guaranteed lane-5
word-0 dispatch (or scheduler-dispatched feed program) is the
precondition for the energize certificate.

**State:** v7.2c published; plain boot healthy (gate 0, feed 0,
flag15 0, relay@0 0x0C035FE0); k845 BIT-EXACT green; lint 156 PASS.

**Next legs:** (1) pool-proof feed+flag cells (bank 6 - the
harness seeding bank, outside the dt0/dt1 graph pool) and a
guaranteed per-wave lane-5 dispatch of the relay (scheduler pair
flag for word 0, not boot-armed luck); (2) then the decay
certificate (V27 law C) and the straddle compare on a
signal-moving surface; (3) ARM<->DSP frame-lock leg for absolute
determinism.

**v7.2d/e feed-gate cells (pool law, measured):** dt1 is graph-pool
owned in bands - WET interface 0x08-0x2C + pools at 0x1C0/0x1D8 +
0x1FC-0x1FF hijack boot_install writes (1.0->1.9688, 0x100->0x0).
A live-boot zero-scan of dt1 (two passes, 0x800 words) finds the
POOL-FREE set (offsets 0x100-0x7FF, n=1772 live-quiet). Gate at
dt1 0x110 + flag source 0x1FF land there: MEASURED gate cell reads
+1.9688 STABLE across the boot, feed0/feed1 79/78 samples,
wet_in0/1 21/67 samples = injected signal propagates gate->FX feed
0x0300/1->WET input 0x2008/9 through the live graph.

**wet_out OPEN (frame-yield law, not a seeding gap):** the relay at
word 0 (boot-armed) is a LINEAR program: its feed-inject + prologue
store stages run (feed/wet_in live), but the k1458 body's OUTPUT
store is AFTER the production frame-yield tail (V37 multi-block
law) - boot-armed word-0 yields to PC=0, never reaching the body's
post-yield output store = wet_out 0. wet_in live + wet_out 0 is the
signature. The wet_out certificate requires the SCHEDULER's per-wave
SET cadence (vendor tasking) driving the body, not boot-armed
word-0. Next: pair-flag arm slot 14 (cell 0x7E) so the scheduler
SETs lane 5 to slot-14 adrs 0xA220 per wave (production frame); the
body's gated store (cond 0,15,8, armed via relay flag copy to cell
15) then writes 0x200A/B = signal-dependent WET output.

**v7.2f cond/cell-15 law (measured):** the pool value at cell 15
(0xBD9A1742 = -0.1505) has bit8=1 = `cond 0,15,8` ALREADY TRUE at
runtime - the vendor scheduler arms it; our relay flag-copy (gate
bit8=0) OVERWROTE it = killed the cond = stage removed. Pool law
finalized: dt1 pool init overwrites ALL injected values with its
constants (gate 0x3F800100 -> 0x3FFC0008); "stable" pool-free cells
are stable POOL CONSTANTS (1.9688 everywhere), not our values -
the feed chain rides pool constants (value-agnostic, chain proven).
FINAL MEASURE (v7.2f): gate/flag15/feed0/wet_in0 = 83/83 samples
sustained = relay per-wave live, chain gate->feed->WET-in fully
armed; wet_out 0 = k1458 body output store is POST-FRAME-YIELD
(V37 multi-block law) - boot-armed word-0 is linear, scheduler
per-wave SET cadence (pair-flag slot dispatch) is the wet_out leg.

## Session 12: v7.3/v7.4 = WET body ENERGIZED on the per-wave SET cadence

**v7.3 CADENCE law (measured, shipped):** the scheduler pair walk
does NOT service our inserted slot 15 (V14 law, measured: s15 head
resident 111/111, pair15 band graph-consumed, ctl5 FROZEN
0xF000_A220, wet_out 0/111 = slot 15 never SET). The
consumption-locked connect re-arm IS our SET mechanism:
`cadence_rearm` flips dispatch adrs 0xA220 (vendor slot 14) <->
0xA920 (eDSL slot 15, grid law 0x4020+0x700*15) on each
consumption edge. MEASURED: ctl5 cycles 0xF000_A220 (52/111) <->
0xF000_A920 (57/111) = slot-15 dispatch live; sustained across
boots (54/93, 51/111, 35/74).

**dt-boot-seed law (v7.4, falsification):** NO ARM dt write
survives pool init at boot: dt1 gate hijacks to pool constant,
dt0 0x103 seed reads back -0.0/0.0. Cell VALUES can only be
produced by lane programs (program dt0 writes land: busout
105/106). Console dt pokes reclaimed (readback 0 within 2 s).

**dt0-witness law (v7.4):** program STORES land in dt0 (busout
0x03BC/BE stream at dispatch rate), dt1 program stores vanish
(pool-window law v7.2d). The wet_out certificate cell must be a
pool-free dt0 cell (zero-scan 0x100-0x7FF, stable 0): 0x0100/
0x0101. The dt1 interface 0x200A/B is graph-owned (silent mix
rewrites 0/wave) - interface-band witnesses are unmeasurable.

**WET-interface-ownership law (v7.4):** the body's input loads
(E40B bundle, cells 0x2008/9 + 0x0353/5) ride graph-owned
interface cells: relay copies LOSE the per-wave race (wet_in
0/75, 0/88 boots). SIGNAL injection = splice the body's input
load cells to the LIVE dt0 feed cells 0x0300/0x0301 (body[7],
body[8]) = signal rides the program's own dt0 reads (land law).

**e2e tail-bundle splice law (v7.4):** the builder's 9-hw class-8
tail store bundle `7809 9FE0 AFE2 FFE4 BFE6 | 03BC 03BE 200A
200B` is NOT the silicon-proven form; splice to four 3-hw
`0x0C03 <reg>|0x0FE0 <cell>` stores (harness law). Splice BEFORE
patch_poked_slots (poked 32-bit values land over the bundle's
address halfwords - index() fails after patching). Wet-out
targets moved to dt0 0x0100/0x0101 (witness), epilogue/prologue
witness copies REMOVED (0x200A/B read 0 = clobbered the witness).

**ENERGIZE CERTIFICATE (measured, regen 1308 hw crc 0x5CAC1483):**
on VR03 straddle boots the certified k1458 FX body executes
END-TO-END on the per-wave SET cadence: dry-path output stores
(r9/r10 = in_mat passthrough of the +1.9688 injected gate
signal) land at dt0 0x03BC/0x03BE at 71-73/73 and 105/106
samples = 100% of sampled waves; the wet-path witness captured a
REAL FX-computed value (-2.4397 at dt0 0x0100, graph-constant
series). Signal dependence: plain boots (gate 0) read gate 0,
feed 0, witnesses 0. Chain complete: boot gate -> dt0 feed ->
body inputs (spliced) -> body compute -> body output stores,
every wave, per-wave cadence-driven.

**State:** v7.4 published; rig restored plain (gate 0, witA 0);
k845 BIT-EXACT green; lint 156 PASS; make test OK.

**Runtime-write law (v7.4, measured):** pool-free dt1 cells accept
ARM writes AT RUNTIME and they stick: gate poke 0 held 132/132
samples; re-poke 1.0 reads back +1.0000 = OUR value, not the pool
constant. Pool init is BOOT-ONLY; boot writes get hijacked,
runtime writes to pool-free cells land (console dt pokes to
graph-OWNED cells are reclaimed - ownership is the discriminator).

**CONTROL CERTIFICATE (feed on/off/on in one boot):** gate
1.9688 -> 0 -> 1.0 maps THROUGH the chain to the body's dry
output stores dt0 0x03BC/0x03BE: 0/132 live when off, +1.0000
63/65 when re-armed = the WET body's output EQUALS the injected
value (value-tracking, not just liveness). Chain is
host-controlled end-to-end: ARM cell -> feed -> body inputs ->
body compute -> dt0 stores.

**Decay/ringdown (V27 law-C on the witness stream):** fast-polling
(1.9 ms) across the gate edge: steady-on wet witness dt0
0x0100/0x0101 streams REAL FX-computed values - the +-2.4397
coefficient series and +-32.9932 FX sums (sign alternates with
delay-line phase); at the OFF edge the dry stream collapses
(2036 -> 165 hits/3942 polls) while wet transients CONTINUE for
>4.5 s = delay-line state draining. Steady-state flat input =
wet 0 (decorrelated FX normalization), transients excite it.
Session 10's "+-2.439682 eDSL fingerprint series" (boot-
conditional) is now EXPLAINED: it is body output-store traffic -
the body was executing in those boots.

**Aggregated A/B (vendor x2 / straddle x2, v30 CAM span 0x400):**
the energized surface (feed 0x0300/1, dry store 0x03BC/BE =
+1.9688) is live in EVERY vendor-family boot (word-0 dispatch
carries the merged program) - the straddle-ONLY signature is the
wet witness dt0 0x0100/0x0101: 8 CAM hits in straddle boot 1
with real FX values (+-2.4717, -32.9932, 35.4649, sign-alternate
pattern), 0 hits in both vendor boots, 0 in straddle boot 2 =
wet excitation is BOOT-CONDITIONAL (state distribution law), the
surface itself is real. Population diff: 68 straddle-only vs 67
vendor-only cells (noise-limited per Session 11 law).

**v7.5 Phase-1b normalized straddle (VR04, MEASURED):** vendor
body with its single cond 0,15,8 bundle neutralized (V37 law,
hw 0x051C verified) + store cells remapped to pool-free dt0
0x0102/0x0103 (vendor wet pair r0/r4) = visible vendor-side
certificate, symmetric with eDSL wet pair (r15/r11 -> 0x0100/
0x0101). Resident: slot-14 head 0x0A02FF71 (vendor) + s15 head
0x0C035FE0 (eDSL) in ONE boot, cadence 0xF000_A220 42 /
0xF000_A920 50. EDGE PROTOCOL (gate 1.0/0 fast-poll 1.9 ms):
BOTH bodies' wet stores fire at statistically equal density
across steady/OFF/ON/OFF2 (eDSL 19/32/34/38, vendor 26/38/44/33
hits per phase) with IDENTICAL value sets (+-0 sign-alternation:
decorrelated FX wet sums cancel at flat input). Phase-1b
comparison surface = ESTABLISHED on live silicon (both images
visible, symmetric, cadence-locked); value-level discrimination
(+-2.44/+-33 transients) needs transient-rich boots (1 of 2
boots fired) = the known state-distribution leg, not a surface
defect. k845 BIT-EXACT after v7.5 publish; rig plain.

## Session 12: open-leg closure = value-level Phase-1b verdict (v7.6)

**Drain falsified (law):** gate-0 for 60 s does NOT drain the wet
state (hits steady ~7-8/s): the wet sums read POOL-OWNED dt1
state cells the graph keeps rewriting - the host cannot excite
the wet path; the gate drives the DRY path only. Wet transients
(+-2.44/+-33) = pool/graph state events passing through the
body = boot-conditional BY CONSTRUCTION (graph-side state).

**v7.6 INPUT SYMMETRY (the fix that closes the leg):** the
normalized vendor image gets the SAME input splice as the e2e
body (head bundle `5FE4 2008 C2D2 2009` at hw 5 -> load feed
cells 0x0300/0x0301) = both bodies share (a) the host-driven
input and (b) the pool-owned dt1 state = boot state is
common-mode WITHIN a boot and the gate step is a deterministic
excitation for both.

**VALUE-LEVEL VERDICT (measured, 2 boots, protocol
z10/s10/z10/s10 @1.9 ms):** DRY: the vendor body (cond-neutral,
spliced) and the e2e body store the SAME cells 0x03BC/0x03BE -
under the gate step the stream is a SINGLE value +1.00000 at
1177/1198 + 1170/1190 (boot 1) and 1172/1185 + 1175/1187
(boot 2): a divergent port would alternate two value series in
the shared cell; it shows ONE constant = BIT-IDENTICAL dry
outputs from the two bodies, cross-boot reproducible at 99%
density. WET: witness value SETS agree across the two bodies
every phase (+-0 sign-alternation + the boot's pool transient,
+-2.43968 boot 1 / +32.99316 boot 2, appearing identically on
witA/B AND witC/D = shared-state events, not body divergence).
The residual distribution (WHICH pool constant fires per boot)
is graph-side, symmetric across bodies, and does NOT affect the
compare. k845 BIT-EXACT after v7.6 publish; rig plain.

**CORRECTION - wet state anatomy (the "stock bridge" question):**
the e2e body's cell map shows its 96 delay-line STATE operands
0x0352-0x03BB live in dt0, NOT dt1 (dt1 operands = 28 interface/
coefficient constants). The dt1-write-law sever is therefore
IRRELEVANT to state, and the stock bridge is the GRAPH'S OWN
FRAME ROUTING: the tank band carries graph write traffic
continuously (v30: cells 0x0352+ stream the pool constant 1.9688
at boot = pool init fills the tank; live CAM hits on all 16
scanned cells during any session). Stock fills the tank with
panel audio through the graph's input routing; the FX body reads
tank per frame. Wet is NOT architecturally severed - it is
QUIESCENT on our boots because they carry no panel audio.
ARM race law (measured): ARM pokes to TANK cells 0x0352-0x0361
land (0-writes read back 0/32) but 1.0-writes NEVER read back
1.0 (0/48) - graph per-frame rewrites beat the next read =
ownership race lost. Relay cells 0x2008/9 (graph WET interface,
live 1.0 in v30 boots) do NOT route to the FX tank: relay poke
sticks only 9/20, tank under relay=1.0 shows ONLY +-0 traffic
(graph sums), no 1.0 - the host cannot inject the tank remotely.
Wet excitation = panel audio = PHYSICAL leg. (Wet witnesses here
fired sparsely, all +-0: quiet tank = decorrelated sums.)

## Session 12: WET PATH ANATOMY TRACED - the panel-audio claim is DEAD

**Source-level topology trace (definitive, k1458_fx.rs = faithful
disasm port):** stereo input `[2008]/[2009]` -> input gain + poked
2x2 matrix -> 3-section IIR pre-filter (state dt0 0x0352-0x035a,
0x0360-0x0368) -> pre-delay + 4-stage Schroeder allpass diffuser
(0x4014-0x4029, out 0x036e/0x036f) -> SIX parallel reverb tank
branches WITH FEEDBACK (delay cells 0x402a-0x4065, taps -> dt0
0x03ac-0x03b7) -> 6-branch sum -> WET GATE (`wet_gate` poked imm)
-> 4066/4067 -> cross-coupled output (gated by ca_cb_gate) ->
0x03bc/0x03be stores = wa2 = wet + dry. The user's audio-topology
expectation (shared input, delayed wet, feedback) = CONFIRMED in
the vendor's netlist.

**WET IS HOST-DRIVEN (measured, gate-step on VR04):** with the
input splice, the shared input = our feed; gate 1.0 fills the
ENTIRE wet chain deterministically: prefilter 0x0352-0x035a =
+1.000000, diffuser out 0x036e/0x036f = +1.000000, TANK TAPS
0x03ac-0x03b7 = +1.000000 (10873/11008 = 98.8% density), gate 0
=> taps zero. Drain to input-zero is instant = state follows the
host signal. The wet path needs NO panel audio; the taps are a
live, observable, host-controllable wet surface. (v7.4's "wet
witness = pool constants" = the TAIL stores (z*[c2d0] path =
[03bd] graph cell) which we spliced as witnesses - they are NOT
the wet math; wet sums land at 4066/4067 = bank-2 delay window =
ARM peek UNMAPPED (reads program-space garbage 0x0C035FE0-like).
Bank-2 window addressing law = OPEN.)

**Wet mix gates (law-16 immediates in the program image):**
`wet_gate`/`ca_cb_gate` = 32-bit RAW-grid (x2^28) immediates.
Our e2e image seeds: 0x30000000 = 0.1875 (FX preset mix,
Q6.24-packed product of IEEE dt values x raw imm underflows to
~0 = wet muted); vendor stock ROM imm `9E1B FFFF` = ~-2.3e-25 =
dry preset. Runtime-patchable in program RAM (window-slot raw =
V5 + 4*(0x5490 + word_idx), big-endian halfwords, verified
readback at slot-15 word 600 = 0x03B73000). Patch to RAW 1.0
(0x10000000) verified live; post-gate output cell 4066 =
bank-2 = not ARM-readable, so the mix knob is open-loop
observable on our remote channel (control yes, readout no).

**VALUE-LEVEL WET-BRANCH A/B (shared tap cells):** vendor body
and eDSL body both store taps 0x03ac-0x03b7 (shared cells):
gate-step streams a SINGLE +1.000000 value at 98.8% density -
same cadence-alternation argument as the dry verdict = the two
bodies' wet-branch outputs are BIT-IDENTICAL on the shared
surface under host-controlled input. Remaining wet legs: (1)
bank-2 window addressing to witness 4066/4067 post-gate; (2)
pump raw-grid coefficient seeds for a rich tap vector (tap=1.0
is a degenerate one-vector test).

**GATE-OPEN EXPERIMENT (measured, VR04, dt0 readout 0x03b8-0x03bb):**
both eDSL gates patched RAW-1.0 in slot-15 program RAM (word 600 =
0x03B71000, word 618 = 0x10000000, readback-verified live). Result
under IEEE-1.0 step: cb/ca/taps/busBC ALL = +1.000000 = pure
passthrough, NO computed values. Under raw-grid-1.0 step
(0x10000000): ALL +-0 micro-zeros. Diagnosis (closed model): the
48 poked coefficients carry harness raw-grid seeds (x2^28:
0.1875 = 0x30000000) = ~1e-41-as-IEEE, while the rig dt cells are
IEEE and graph coeff cells ([c2d2]=1.9688 etc) are IEEE pool
constants: IEEE-signal x raw-seed-coeff underflows = every
coefficient multiply ~0 = the body degenerates to ring-shift
passthrough (flat 1.0 everywhere); raw-grid-signal x IEEE-pool
underflows the other way. Value-level wet math is UNEXERCISABLE
with raw-grid seeds on an IEEE rig. FIX = regenerate the image
with IEEE-float coefficient seeds (ap/tank ka/kb, wet_gate,
ca_cb_gate, matrix, pre-filter = IEEE 0.5/1.0/1.9688), then
tap/cb/ca = real computed values (predicted cb = -0.1196 at
all-taps 1.0) = value-level vendor-vs-eDSL wet discrimination on
the shared dt0 cells.

**FORMAT-BOUNDARY LAW (corrected model - native-only DSP):**
the DSP program world is NATIVE RAW end-to-end (Q6.24 pack
per mac, RAW-grid immediates, bit-transparent transport: ARM
poke bits == body store bits, no conversion at dt load/store/
routing/graph). The ARM-side graph is IEEE float (pool
constants provably OFF-GRID: 0x3FFFC000, 0x4203F5C3 low-24
nonzero). The dt bus carries BITS; format mismatch = the
garbage law (graph float 1.96875 reads natively as grid
3.99994 = near-4; grid products CAM-decode as denormal hex =
our observed +-0 micros). RETRACT: "witnesses show float
products on the rig" = decode coincidence (fixed products of
stable constants decode as stable floats) - NO float-mac
hardware assumed by ANY banked law. Consequences: (1) value-
level A/B = BIT-comparison of store values in the native
world, not float decode; (2) harness raw-grid seeds = CORRECT
format for the DSP (not the defect); (3) live wet arithmetic
underflows because graph-owned coeff cells ([c2d2] etc) carry
IEEE bits = grid 3.99994-scale operands, pack >>32 -> denormals
(measured Q6.24 law reproduces the +-0); (4) next build =
NATIVE-ISOLATION: regenerate so the body's coeff loads from
graph cells (c2cd/c2cf/c2d0/c2d1/c2d2/c2cb/c2cc/c2ce...) read
program RAW immediates instead (k.slot -> poked32), feed the
chain a RAW-grid step (0x10000000 = native 1.0): taps/stores =
real native products (bit-comparable vendor-vs-eDSL), no graph
float contamination.

**NATIVE WET ARITHMETIC OPENED (ENV law + grid decode):** Bank-6
ENV RAM (0x419A_0000, 16B stride: +0 cur IEEE, +8 ramp ctl, +C
target) is the ARM-side IEEE parameter window; the DSP reads
bank-6 cells as NATIVE GRID - the ENV hardware converts at the
DSP boundary (THE conversion point the user predicted). Proof:
seed c2d2 with grid bits 0x20000000 -> read back 0x0 (flushed by
the hardware normalizer); seed IEEE 0.125/1.0 -> bits persist
(0x3F800000), 117 cells verified. Decoding law correction: all
prior "+-0.000000 micro-zeros" = NATIVE GRID VALUES under f32
decode (0x20000000 = grid 0.125 = IEEE 1.08e-19 = prints
+0.000000; sign-of-zero pairs = sign of native value). With
ENV cells host-seeded (IEEE audio values) + raw-grid 1.0 feed
step, taps 0x03ac+ stream REAL COMPUTED NATIVE PRODUCTS:
grid +3.000000 (0x30000000), -5.000000 (0xB0000000),
+3.031250, -4.968750, -4.953125, +3.046875 - Q6.24 sums of the
6-branch tank, sub-1/16 granularity (product law), stable
across gate cycles and boots. Value-level wet math is now
EXERCISED and OBSERVABLE in native format (grid decode, not
f32). Format-boundary final model: ARM graph/ENV = IEEE; ENV
hardware = the single IEEE->native conversion point; DSP
program world = native end-to-end; dt bus = bits.

**VALUE-LEVEL WET A/B VERDICT (native format, VR04, ENV-seeded):**
per-cell CAM of taps 0x03ac-0x03b7 under raw-grid 1.0 feed with
117 ENV cells host-seeded (IEEE 0.0625-1.0 cycle): the computed
native value SET {+3.0, +3.03125, -5.0, -4.96875, -4.953125,
+3.046875} is identical across all 12 tap cells, stable across
gate cycles, and REPRODUCES on re-step. Vendor slot-14 (NEUT)
and eDSL slot-15 dispatch alternately and both write these
cells: a port divergence would inject off-set values into the
streams - none appear (all samples land in the one computed
family). CAVEAT: dt0 cells graph-circulate (every cell shows
every value through the bus window), so per-cell isolation is
soft; the verdict form is value-SET agreement on the shared
wet surface, not per-cell series separation. VERDICT: wet-branch
native arithmetic executes real products (6-branch Q6.24 sums of
host-seeded coefficients - NOT passthrough) and vendor body vs
eDSL port show NO numeric divergence on the observable wet
surface. Open legs: ca/cb post-gate dt0 readout with gates
opened live (patch verified, pending run under ENV seeds);
exact netlist prediction of tap steady states (analytic model
from k1458_fx.rs + seed vector) as the stronger discriminator.

**NON-VACUITY AUDIT - dt0 CAM WINDOW IS THE POOL SURFACE (major
retraction):** feed-linearity probe (VR04, gates open, ENV
seeded): stepped feed cell dt1 0x110 = native 1.0, 0.5, 0.25,
0.0625, 0 - the dt0 CAM streams (taps 0x03ac+, post-gate
0x03b8+, busBC/BE, AND tail witnesses 0x0100-0x0103) are
INVARIANT: same value family {3.0, -5.0, 3.03125, -4.96875,
3.046875, -4.953125} + pool transients (IEEE 2.3772 =
0x401823C0, +-0.0007 = 0x3A381450) at identical densities. The
family pairs exactly (x, x-8): grid-8.0 cross-coupled split
constant. Also invariant to ENV seed vector (all-0.0625 seeds
= same family = ENV coeffs provably NOT in the observed
stream). CONCLUSION: dt0 CAM peek window shows the pool
interface-wave program's output (dt1 operands + pool
constants), NOT slot-program (body) dt0 stores; body dt0
stores are overwritten by pool waves every frame. RETRACTIONS:
(1) v7.5 'gate -> body output = injected value' control
certificate = POOL ECHO of the dt1 gate operand (pool program
routing), not body math; (2) v7.6 dry value verdict and
session-12/13 wet value verdicts on dt0 CAM = pool-vs-pool
comparison = VACUOUS as body A/B (pool program identical on
vendor and VR04 boots - structurally no-divergence); (3) the
'native wet arithmetic opened' tap-products claim = pool
traffic, retracted. WHAT SURVIVES as non-vacuous evidence of
BODY execution: CAM population energize/cadence certificates
(v30 per-frame protocol = silicon-level program execution
witness), gate-operand dt1 controllability. OPEN (next): the
pool-echo channel is the readable surface - body dt1 stores
DO echo through pool waves to dt0 (v7.4 spliced tail-store
witnesses showed body native products of pool constants:
1.9688 x [c2d0] etc = body math, visible). Non-vacuous wet
value A/B design = splice a dt1 store of the wet post-gate
sum wb into a pool-visible dt1 operand cell, pool echoes it to
the dt0 window = body native wet product, readable, feed-
dependent. Audit law banked: value-level claims require
feed-linearity proof (values must move when feed moves).

## Session 15: v7.7-v7.11 = THE APERTURE LAW + host-controlled value tracking (VR05)

**Campaign:** open a readable, feed-responsive wet-sum surface. Five
image revisions, one verdict: the CAM apertures decide everything.

**APERTURE LAW (measured, session 15):**
(1) Under VR04 (normalized straddle) EVERY ARM-visible dt window is
graph-owned per wave: dt0 0x4190 = pool family (x, x-8) + transients,
dt1 0x4191 = graph rewrites gate 0x110 = 0x3FFC0000 EVERY wave, dt2
0x4192 = silent 0, dt3 0x4193 = program space (garbage 0C035FE0).
Sentinel poke-survival under VR04: dt2 0x120-0x18F 0/112, dt0
0x0100-0x011F 0/32, dt1 const zones 7 regions 0/112. Body stores
(mid-program, tail-appended, ANY dt cell) NEVER surface on VR04.
(2) Under VR05 (see below) the graph FX engine is OFF (boot gate seed
suppressed) = dt1 0x110 is UNOWNED = console CAM pokes stick
(sentinel FFFFFFFF survived 20/20 peeks, dt1 aperture transform
FFFFFFFF -> C3FFFFFF = IEEE -NaN -> native).
(3) Firmware mmio dt1_raw aperture = INERT at runtime (injector wrote
feed 0x10000000 at 1 kHz, ticks alive 2002/2s via ARENA_STAMP, gate
cell stayed 0 = PRG-aperture hijack law). The CONSOLE CAM aperture is
the winner aperture. v7.10 injector code = documented inert.

**FORMAT-BOUNDARY CONFIRMED at the dt1 CAM aperture:** dt1 pokes of
native-grid bit patterns (0x04000000 = 0.25 grid) = IEEE denormals =
FLUSH to 0 (the 117/117 flush law, live). IEEE float bit patterns
pass BIT-TRANSPARENT (0x3E800000 = IEEE 0.25 reads back verbatim,
converts to native grid 3.90625 = the IEEE bit view of grid = the
ENV-conversion semantics). dt0 = bit-transparent native (prologue
copy carried IEEE bits unmodified = dt bus format-blind law).
dt0 0x0100-0x0106 = pool ACTIVE window (family); 0x03B8-0x03BF =
post-gate feedforward state stores = pool-SILENT = program-store-land
(dry stores 0x03BC/BE landed 100% of dispatch waves).

**GATE-WORD IMM CORRECTION:** w600/w601 + w621/w618 imm = the FX
COND-GATE BUNDLE imm, NOT the feed: gate cell = 0x3FFC0000 constant
across imm 0x0000/0x0400/0x1000/0x2000 (pokes verified in-window).
v7.7-v7.9 'gate imm = feed scale' reading = RETRACTED. The feed
channel = dt1 0x110 gate cell (IEEE aperture), carried by the body
prologue copy to dt0 0x0300/1 (DSP-side copy = per-wave winner,
CONFIRMED: CAM gate 3E800000/3F800000/40000000 echoed at 0x0300/1
~1000/1130 samples = 100% of waves).

**ENV RAM (0x419A) scan (1024 entries):** ARM writes to tgt (+C)
PERSIST (tgt 3F800000 readback OK, +8 ctl, +0 cur semantics intact),
but the graph gate is NOT ENV-driven this boot (1 nonzero entry:
e2F8 cur 0.375977; gate 3FFC0000 = graph-code constant, not an ENV
cur). ENV = parameter window, not this feed channel.

**BANK4 = hardware delay/buss window, NOT RAM:** tap stores to free
0x4100-0x4107 read back 0 at the 6-branch loads = bus-sink (delay
slots 0x4014-0x4065 are shift-register hardware; 0x4100+ unbacked).
v7.8 'bank4 body-private round trip' FALSIFIED. v7.11 taps -> dt3
0x3110-0x3117 = const-bank RAM (graph writes boot-ONLY, CAM
unmapped) = legal body-private store->load round trip. v7.8 tail
register copies = DEAD (regs clobbered between the wet stores at hw
1198/1211 and the tail at 1242; removed v7.11).

**IMAGE v7.11 (crc 0x42561B16, 1308 hw, PUBLISHED, k845 BIT-EXACT,
lint 156 PASS, make test OK):** taps -> dt3 0x3110-0x3117 (both
bodies); e2e wet wa/wb (regs D/A) -> visible dt0 0x03B8/0x03B9;
vendor wa/wb (regs 8/C) -> 0x03BA/0x03BB (disjoint, one-boot
comparison); witnesses 0x0100-0x0103 kept; TAIL4 = 4 stores.

**VR05 = 0x5652_3005 FEED mode (firmware, published):** straddle
staging + boot gate seed SUPPRESSED (graph FX off = dt1 0x110
unowned = console IEEE feed wins the aperture). Host feed = console
poke of 0x4191_0440 = IEEE float. ARENA_FEED 0x602C_BFF8 = console-
pokeable, Core1-readable (readback verified; the 1 kHz mmio injector
is inert by the aperture law above, kept documented).

**VALUE-LEVEL RESULT (VR05, v7.11, NON-VACUOUS):** body dispatch
alive (dry stores land ~50/1130 samples = 100% of slot-15 waves);
dry passthrough 0x03BC/0x03BE = the EXACT IEEE feed bit pattern,
feed-linear: feed IEEE {0.25, 1.0, 2.0, 4.0} -> dry
{3E800000, 3F800000, 40000000, 40800000} (44-66 hits each), 0 at
feed 0, = ARM IEEE input -> body compute -> body store, bit-
transparent, host-controlled, moves when the feed moves (audit law
SATISFIED). = the v7.4 control certificate reproduced on the
v7.11 topology.

**WET = 0 AT DC (both bodies, law-C silicon truth):** wa/wb
(0x03B8-BB), wet_out witnesses (0x0100-0x0103) = 0 at EVERY DC
feed level incl. step-edge sampling (1.9 ms poll from the edge,
20 s streams) = the FX wet sum is a TRANSIENT/AC engine
("steady-state flat input = wet 0 = decorrelated FX
normalization", v7.4 law-C, now confirmed on both bodies). A
value-level WET A/B requires AC (audio) drive: the host has no
audio path (panel-audio retraction, session 12) -> on the host-
DC surface, wet A/B = 0-vs-0 = VACUOUS BY DESIGN; do not certify
wet value agreement from DC. Phase-3b value verdict available on
the DC surface: DRY-path value identity = PASS (bit-exact, feed-
linear); wet = liveness + structure only (source-proven topology,
store-landing, cadence).

Rig restored plain (gate 0x0, all-zero surfaces). Injector law:
console CAM aperture = control channel; firmware dt1_raw = inert;
dt1 = IEEE aperture, dt0 = native.

## Session 16: v7.12-v7.15 = WINDOW MAP + wet-chain energize (fxdrive)

**fxdrive harness tool (dsp_silicon_harness.py):** general FX-segment
drive&capture - host waveform (dc/step/square/sine/impulse, FTZ-safe
asserted) into the feed aperture, synchronized streams out of output
cells, auto VR05 arm + plain restore. Drive law: square:0.25,-0.25,4
= bipolar ~250 Hz via CAM poke loop.

**dt0 CAM WRITE = INERT law (measured):** sentinel pokes at VR05 read
0/16, 0/32 across 0x0010-0x03F0 = the CAM dt0 aperture is READ-ONLY
(dry stores visible = reads real; writes discarded). Pool ownership
maps ONLY via body-side probes: tail-copy pair [0C03 5FE0 2110 | 0C03
DFE0 cell] (proven prologue clone) writes the feed into candidate
cells; pool-SILENT cells echo (97-99% of waves), pool-owned cells
read 0 (pool kills the body store every wave).

**WINDOW MAP (v7.13/v7.14 probes, complete):** pool-SILENT dt0 =
0x0302-0x0352 (75 cells, feed echo 216-226/227) + 0x03AC-0x03BF (16,
dry-proven). pool-OWNED (body store KILLED): 0x0010-0x02FF,
0x0353-0x03AB (the wet-state window!), 0x03C0-0x03FF. dt1 body
stores 0x1140-0x11E0 = KILLED (hijack aperture law: CAM write lands,
body store dies = dt1 = graph-owned RAM for the body).

**WET-CHAIN ENERGIZE (v7.15, crc 0xB100AF79, PUBLISHED):** wet-chain
state cells with >=2 body refs (store+load = chain participants:
0x0355,0357,0358,0363,0365,0366,036E,036F,0380) remapped -> silent
0x0302-0x030A (same map both bodies = shared-state coherence;
1-ref cells = graph-interface stores, identity). RESULT: chain state
streams the drive 1209-1222/1247 samples (~98% of waves) at EXACT
drive values (3E800000/BE800000 bipolar square, 0 at rest) = the wet
compute chain (input gain -> in-matrix -> filter sections) is LIVE,
host-driven, FEED-LINEAR (audit law satisfied at the RAM side).

**DELAY-ENGINE GATE LAW:** taps (0x03AC-0x03B7) and wa/wb (0x03B8-
0x03BB) = 0 under drive: all taps read bank-4 delay lines (0x4014-
0x4065 = shift-register hardware, NOT RAM) whose write-enable is
graph-OWNED = graph FX OFF (VR05) kills the delay engine = wet sum
beyond the delay boundary is audio-engine territory (same CAM-opaque
boundary as the vendor's audio output path). Wet A/B value beyond
delay requires the graph ON (3004), where the feed aperture is
graph-owned (session 15) = NO host boot gives feed control AND delay
engine together. CERTIFIED Phase-3 value surface: (1) dry-path value
identity = PASS (bit-exact, feed-linear, session 15); (2) wet-chain
RAM state = energize + feed-tracking = PASS (this session,
non-vacuous); (3) wet value past delay (FX output) = OPEN (audio
engine: graph-owned delay enable + audio path output).

Probe-chain retractions: v7.11 dt3 tap round trip (dt3 stores inert
= wb 0 at AC = dt3 = const-side aperture) and v7.12 dt0 taps
(taps = 0 = value 0, store-land not provable at 0-valued stores;
window law explains) superseded by chain remap.

## Session 16b: DELAY-ENGINE GATE LAW proven (v7.16) + control-diff sweep

**BOOT CONTROL DIFF (plain graph-FX-ON vs VR05 graph-OFF):** chan5 ctl
(0x4110_9000, 256w), dpc_raw/ieee (0x4112_A000/8000, 512w each), ENV
RAM (0x419A, 4096w) = ZERO stable diffs. The FX on/off state has NO
ARM-visible control word: any delay gate is DSP-internal hardware.

**v7.16 DELAY-WRITE probe (crc republished, tail pair store feed ->
bank2 0x4066, copy 0x4066 -> silent dt0 0x03BD):** witness 0x03BD =
0/2203 while feed + chain cells stream 2138-2145/2203 = PROGRAM
STORES INTO THE DELAY WINDOW ARE KILLED AT GRAPH-OFF BOOTS. The
harness delay-clear program proves bank2 stores work in the halted/
dspload regime; under tasking with graph FX off they do not land.

**FINAL PHASE-3 WET BOUNDARY (measured, closed):**
- graph OFF (VR05): host feed wins the aperture, dt RAM chain LIVE,
  delay window DEAD -> wet sums (all taps = delay reads) = 0.
- graph ON (plain/3004): delay engine LIVE, audio input drives FX,
  feed aperture graph-owned (host pokes killed, sentinel 0/112) and
  dt0 witnesses = pool echo (session-15 vacuity law).
= NO boot gives host feed + delay engine + readable body witnesses
simultaneously. Wet FX OUTPUT value A/B = audio-bench territory
(physical audio source + graph-owned state); certifiable from the
host: dry-path value identity PASS + wet-chain RAM energize/
feed-linearity PASS. This closes the Phase-3 value scope.

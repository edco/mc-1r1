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

## Next (named, one physical session)
Boot-time vendor trace = the missing arming script: build wetcap-17
(ZAP-only counter at mailbox writer FUN_0112d664 + EDM aperture writer
FUN_0112d6e2 entries, SDRAM trampolines, mc107-1+engine stack) to
confirm boot-time firing counts WITHOUT logging bodies (toxicity),
then a body-logging probe scoped to a post-flag window (start hook
only after BootInit ring record exists -- gate in the C body, so it
stays inert during the fatal early context). Panel: DELAY insert.
Exfil decodes the (class<<28|payload) stream = the exact write
sequence mc1r1 must replay.

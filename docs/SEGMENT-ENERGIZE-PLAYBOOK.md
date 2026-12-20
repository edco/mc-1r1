# Segment Energize Playbook (FX / wet-segment host drive-and-capture)

> **Purpose:** freeze the Phase-3 (seg-1458) energize recipe into a **per-segment
> template** so the next `segNNNN` FX segment energizes in ONE pass. It packages
> (1) the window-map probe as the standard FIRST run per segment, (2) the
> chain-remap generator pattern, (3) the `fxdrive` drive-and-capture protocol,
> and (4) the per-lane silent/owned window map + boot-regime cache.
>
> **Scope:** this certifies the **host-reachable value surface** of a wet FX
> segment — dry-path value identity + wet-chain **RAM** energize/feed-tracking.
> The FX **output past the delay line** is NOT host-reachable (law 22,
> `AUDIO_AND_DSP.md`): that leg goes to the audio bench (physical source under
> graph-ON), NOT a host tool. Rule 11: re-scoping to the audio bench with the
> host route exhausted by evidence is honest; calling it "closed, out-of-rig" is not.
>
> **Authority for every law cited:** `AUDIO_AND_DSP.md` laws 14–22 and
> `WET1458_RUN_REPORT.md` §1191-1267. This playbook is a RECIPE, not new law.

---

## 0. Preflight (every session, before any energize)

1. **Port discovery:** the rig USB-CDC node re-enumerates after every reboot
   (`/dev/ttyACM0` … `ACM2`). Resolve it (`ls /dev/ttyACM*`) and pass
   `--port` to EVERY harness/probe call; a stale node opens `FileNotFoundError`.
2. **Firmware identity (per-core `ver`):** `harness ver` prints
   `core0 sha <sha> core1 sha <sha> mc1r ok|MISSING`. **Core1** is the engine
   running this segment's wet-tasking (wet_tasking.rs + generated
   `dsp_gen_<id>.rs`); confirm `core1 sha` is the wet-tasking build and `mc1r
   ok`. Harness pin: `peek 20088f04 3` -> magic `4D433152` + Core1 packed sha. A
   rig booting an OLD Core1 sha has **no wet-tasking**: VR05 does not arm the
   feed injector / straddle / chain remap, and `fxdrive` chain witnesses read
   `0/N` (a bare feed, not a wet verdict). Confirm before trusting any energize.
3. **Publish is SERIAL self-serve (BOOT.md §9, law v2 `1957abd`):** console
   `send` of full C0A/C1A over serial publishes -- route is the **root+ini law**
   (unique per-build **root** CREATE `C0A<sha>.BIN`/`C1A<sha>.BIN` + rewrite
   `firmware.ini` to point at them) -> console `reboot` -> mc-101-boot loader
   serves the NEW bytes. **NO card-in-hand, NO owner-presence.** Do NOT
   delete+recreate inside `/firmware/mc1r1` (FAT-damaged dir: entries written
   there are unreachable to `ls` AND the loader => serves OLD bytes); fresh-name
   root CREATEs only. Owner-presence is needed only for power-cycle after a
   failed recovery, and card repair (`dosfsck`/rebuild `mc1r1` dir).
2b. **Energize of record = the PUBLISHED-diagnostic path, NOT live owner-ops:**
   the certified wet-chain RAM energize (law 21, chain streams ~98%) was a
   PUBLISHED diagnostic image (v7.15, crc `0xB100AF79`) where chain remap + feed
   + straddle are baked into the DSP body under its own dispatch. Live owner-op
   energize (`dspslotctl`/`dspscanpin` connect/mask/sys-flag) is **INERT**: the
   running master RE-PUBLISHES `0x310/0x318/sys04` at the frame rate
   (scheduler-owned) and mc1r1 has NO per-frame writer, so owner writes decay
   within one frame (sys-flag write gate-rejects `st=4`; connect word does not
   hold). => to energize the wet-RAM surface on demand, use the
   published-diagnostic path, NOT `fxdrive` + owner-ops. Live owner-op energize
   is a dead tooling route on the running scheduler (`3b60f8c`).
4. **Health canary:** `k845` Control A/B (recorded cert command,
   `PORTING-LOG.md`) must be BIT-EXACT (0 mismatches + non-zero outlets,
   `--seed-bank6-auto`). This runs on the base dspload/dsprun/dspcapture path and
   works on any mc1r1 build. If it aborts, run the recovery ladder
   (`0a02 ff70` cure → console `reboot`) before probing (PLAYBOOK §4).
5. **Fingerprint baseline (wet segments):** `probe_wet_fingerprint.py full`
   (task mask `sys+0x04`, `+0x310/+0x318` set, DT2 floats, P9 tap map, ring
   counter `0x4110_0030`). Snapshot `+0x310/+0x318` + sys set on connect;
   restore + strict post-verify after every run; park chan-6 `[0x0A02,0xFF70]`.

---

## 1. Boot regimes (arena-armed via `ARENA_CMD 0x602C_BFFC`, survives reboot)

| magic | name | slot-14 body | slot-15 body | feed injector | use |
|:--|:--|:--|:--|:--|:--|
| `0` | plain | mc1r1 scan body | — | no | k845 / dry cert, host feed wins |
| `0x56523001` VR01 | vendor | vendor `PROG<id>_WORDS` (raw) | — | no | vendor graph liveness |
| `0x56523002` VR02 | eDSL swap | eDSL `SEG<id>_FX_MICROCODE` (adrs 0xA000) | — | no | eDSL-only energize |
| `0x56523003` VR03 | straddle | vendor raw (0xA220) | eDSL (0xA920) | no | both bodies, raw vendor store dead (cond) |
| `0x56523004` VR04 | NEUT straddle | vendor **cond-neutralized** `PROG<id>_NEUT_WORDS` (0xA220) | eDSL (0xA920) | no | both bodies store unconditionally |
| `0x56523005` VR05 | FEED-INJECT | vendor NEUT (0xA220) | eDSL (0xA920) | **yes** | **the energize boot: host feed + both bodies + cadence** |

- **Straddle cadence (`wet_tasking.rs::cadence_rearm`):** on the straddle boots
  the WET connect flips dispatch adrs `0xA220` (vendor slot-14) ↔ `0xA920`
  (eDSL slot-15) on each consumption edge = per-wave SET cadence driving BOTH
  bodies in ONE graph, so per-boot timing noise is **common-mode** between the
  two bodies. **This is the per-cadence sampling basis for the vendor-vs-eDSL
  agreement test (§4).**
- **VR05 is the energize default** (`fxdrive` arms it): the firmware 1 ms tick
  mirrors `ARENA_FEED` into the gate cell `dt1 0x110` at the consumption edge —
  the ONLY proven winner-timing feed writer (CAM/ENV/gate pokes all lose the
  race to the per-wave pool rewrite, session-15 law).
- **`reboot` disarms:** after an armed run, plain-restore (poke `ARENA_CMD 0` +
  `reboot`) restores the mc1r1 scan body. `fxdrive` auto-restores (no `--no-restore`).

---

## 2. Window-map probe — STANDARD FIRST RUN per segment (cache per lane per regime)

**Do this before any value claim.** The window map is per-lane (per DSP WET
channel) and per boot-regime (VR05 feed vs plain/3004 graph). Cache it
per segment; re-measure only if the boot-regime changes.

**Why body-side:** the `dt0` CAM aperture is READ-ONLY (law 20) — host pokes are
discarded, so ownership is invisible from the host. Map it with a **body-side
tail-copy pair** appended to the diagnostic tail:
`[0C03 5FE0 2110 | 0C03 DFE0 <cell>]` = "copy the live gate `dt1 0x110` (index
0x2110) into `<cell>`". Iterate candidate cells; classify:

- **pool-SILENT** → the cell echoes the feed (97-99% of waves). Chain participants
  belong here.
- **pool-OWNED** → the cell reads 0 (pool is last writer, kills the body store).
  Wet-state cells parked here are STARVED by the window law, not by DC/gain.

**seg-1458 (DSP5 WET lane) reference map (law 20), reuse as the shape:**

| class | `dt0` range | note |
|:--|:--|:--|
| pool-SILENT (body store lands) | `0x0302-0x0352` (75) + `0x03AC-0x03BF` (16) | chain targets land here |
| pool-OWNED (body store KILLED) | `0x0010-0x02FF`, `0x0353-0x03AB`, `0x03C0-0x03FF` | `0x0353-0x03AB` = the wet-state window |
| `dt1` body stores | `0x1140-0x11E0` | KILLED (hijack aperture: dt1 = graph-owned RAM) |
| bus input (CAM-inert) | `0x2008/0x0009` | wet-chain real input; host feed reaches it only via the spliced prologue |

Run: `gen_seg1458_microcode.py`'s `PROBES`/`TAIL4` stage (dead-control sentinels
at pool-owned cells MUST read 0; feed cells MUST echo). A new segment: swap in
its own candidate cells and re-derive the map.

---

## 3. Chain-remap generator pattern (freeze into `gen_segNNNN_microcode.py`)

**Goal:** a wet chain parked in a pool-OWNED window starves (law 20). Remap its
state cells into a pool-SILENT window, **identically in both bodies**, so the
chain streams a host feed (law 21). From `gen_seg1458_microcode.py`:

```python
# CHAIN REMAP: cells in the pool-KILLED window with >=2 body refs (store+load
# = chain participants) -> pool-SILENT dt0 0x0302+; SAME map in vendor + eDSL.
from collections import Counter as _Cnt
_c = _Cnt(x for x in body if 0x0353 <= x <= 0x03AB)          # the pool-KILLED wet-state window
CHAIN = [c for c in sorted(_c) if _c[c] >= 2]                # >=2 refs = chain participants
for i, c in enumerate(CHAIN):
    t = 0x0302 + i                                            # pool-SILENT target (law 20 map)
    for k, x in enumerate(body):                              # BOTH references (store + load)
        if x == c:
            body[k] = t
# ... apply the IDENTICAL map to the vendor NEUT body (shared-state coherence):
for i, c in enumerate(CHAIN):
    t = 0x0302 + i
    for k, x in enumerate(segNnNn):
        if x == c:
            segNnNn[k] = t
```

**Rules baked in (all length-invariant / reloc-safe):**
- Only cells with **>= 2** refs are remapped (single-ref cells are graph-interface
  stores = identity, leave them).
- **Both bodies, same map** = the vendor/eDSL chain reads/writes the SAME cells =
  shared-state coherence, so the value-for-value test (§4) is well-posed.
- Body-disjoint **wet-sum witnesses** for writer attribution: remap the eDSL wet
  stores (wa/wb) to pool-SILENT `dt0 0x03B8/0x03B9`, the vendor wet stores to the
  disjoint `0x03BA/0x03BB`. Each body's wet-sum non-zero-ness identifies which
  body produced the last write of a shared chain cell (the per-cadence key, §4).
- Input splice both bodies' head-bundle loads to the host feed cells `0x0300/0x0301`
  (the prologue copies `dt1 0x110 -> dt0 0x0300/1` = the body-side winner path).
- Cond-neutralize the vendor body (`neutralize_cond_gates`, harness V37 law) so
  BOTH bodies store unconditionally per wave — the raw vendor store bundle
  (`cond 0,15,8 | st [200a] | st [200b]`) never turns true under our dispatch.

---

## 4. `fxdrive` protocol (the drive-and-capture cert)

```bash
python3 mc-1r1/tools/dsp_silicon_harness.py --port <ACM> fxdrive \
  --dsp <wet-chan> \
  --wave "square:0.5,-0.5,4" --secs 30 \
  --out-cells <chain-cells 0302..030A>,<eDSL-wet 03b8,03b9>,<vendor-wet 03ba,03bb> \
  --enable-addr 0x4191_0008 --enable-value 0.5 \
  --dump /tmp/opencode/wetNNNN_p/chain.json
```

- **Feed aperture:** default `--in-cell` = `dt1 0x110` gate cell (raw view); VR05
  firmware mirrors `ARENA_FEED` in per tick. `--in-addr` overrides for an absolute
  aperture.
- **Enable:** `--enable-addr dt1 0x2008` (= CAM index 0x008) held at `--enable-value`
  = the 6-branch tap-block dispatch condition (`w7`); without it the wet block
  is not enabled for the session.
- **Wave:** dc/step/square/sine/impulse; every sample is FTZ-safe asserted at
  build (dt1 CAM flushes `|x| < ~1e-7`). `square:0.5,-0.5,4` = bipolar ~250 Hz
  via the ~20 ms CAM poke loop = the lower audio band.
- **Duration:** 30-60 s streams ~2800-5600 samples; the chain witnesses must
  track the drive (non-vacuity) — a feed of `dc:0` (rest) must read ~0.

**Non-vacuity (Rule 2), per-cell per-run TOTALS from the raw `--dump` JSON
(audit checklist #7, never from capped display lines):** every probed
out-cell needs non-zero samples tracking the drive; a cell stuck at 0 on all
runs is an unexercised path (exit 2 = "no evidence", not pass).

**Sufficiency controls (mandatory):**
1. **Repeat control (stock-vs-stock / boot-vs-boot, Rule 10):** run the SAME
   fxdrive command twice on the SAME boot-regime. The chain streams must
   reproduce (bit-identical per-cell streams within the boot distribution).
   Non-reproducible = a measurement confound, NOT a port verdict (Rule 10).
2. **Feed-tracking (Rule 2):** drive `dc:0` (rest) → chain ~0; drive a bipolar
   square → chain streams the drive values. Both non-zero transitions required.
3. **k845 Control A/B** (recorded cert) BIT-EXACT after every flash/mutation.

---

## 5. Vendor-vs-eDSL agreement on the shared chain state (the on-rig wet win)

Under a VR05 **straddle** boot, the cadence (§1) alternates slot-14 (vendor) and
slot-15 (eDSL). The chain cells `0x0302-0x030A` are shared (same remap, law 21).
Writer attribution per sample = the body-disjoint wet witnesses:

- sample where `0x03BA/0x03BB` (vendor wet) non-zero & `0x03B8/0x03B9` (eDSL)
  zero → the shared chain cell carries the **vendor** body's chain write.
- sample where `0x03B8/0x03B9` (eDSL wet) non-zero & `0x03BA/0x03BB` zero → the
  cell carries the **eDSL** body's chain write.

Split the chain-cell stream by writer phase, then test **value-for-value**
agreement between the two bodies' chain writes **under the same host feed**
(both bodies see the identical spliced feed + identical pool-owned state =
boot state is common-mode). Verdict from per-cell per-run TOTALS in the raw
`--dump` JSON.

**Document where the vendor chain reads graph-state cells the host cannot
supply:** any chain input the vendor reads from a pool-OWNED cell
(`0x0353-0x03AB`) that the host feed cannot reach (law 20: dt0 CAM read-only,
dt1 graph-owned) is a divergence source the eDSL cannot be charged for — it is a
measurement/environment cause (trichotomy), not a port defect. Record each such
cell and its regime.

**Gate:** the vendor-vs-eDSL agreement test needs the v7.16 wet-tasking firmware
published to the rig (§0.3, owner-presence). If the rig boots a pre-wet-tasking
sha, `fxdrive` chain witnesses read `0/N` and the test is VACUOUS — publish
before running; do not mark the leg closed on a bare-feed `0/0`.

---

## 6. What this playbook does NOT close

- **Wet FX OUTPUT past the delay line** (Gate-4's `0x200A/0x200B` divergence):
  the delay engine is graph-OWNED hardware with no ARM-visible control (law 22).
  Host boots give host-feed XOR live-delay XOR readable witnesses, never all
  three. This leg = **audio bench** (physical source under graph-ON). Open.
- **The streamer connect energizer** (bank-2 window shift, law 19): the vendor
  serviceable state is built by RAM-side bring-up mc1r1 does not replicate; the
  decider is a vendor-OS runtime capture (mc-107, READ-ONLY, CAPTURE GO).

#!/usr/bin/env python3
"""seg 1458 WET-OBS Phase-3 V23: production-shaped seg1458 energize.

Production law (dsp_gen manifest survey, s15): EVERY mc1r1 production
program ends with the frame-yield pair XFER[reg]->cell 0x6020,
XFER[reg]->cell 0x6021 (POLY4/OSC0/FILT2/MIX4/FX_THRU/MASTER_BUS all
verified) - the scheduler services a lane program per frame ONLY if
it yields on the frame cells. V22's consumer carried the bare eDSL
body (no tail) -> never serviced. V23 appends the production tail
(XFER r0->0x6020, XFER r7->0x6021 = 0x0C03,0x8FE0,0x0C03,0xEFE0,
0x6020,0x6021) and re-runs the V22 consumer-arm sequence.
V22 = V21 + live body; V21 = V20 + bringup; V20 = V19 + chainA;
V19 = V18 + boot-arm replay (s13).

Vendor consumer model (s13/s14): lanes 4/5 boot-armed MODE0 (gate
bans mode2 there) = frame-executed: the scan walk executes the lane
program (page 0, adrs 0) once per frame; DT traffic (liveness triple:
P9 taps / carries / dt2) is produced BY the executing program. No
probe ever put a real effect body in a consumer lane: V10-V21 left
park/one-shots there. V22 loads the certified seg1458 eDSL body
(k1458_fx.asm.json, 1251 words, uses P9 cells 0x4014..0x4065) into
lane 5 program page 0, keeps the mode0 boot arm, and watches.
V21 = V20 + lane bring-up; V20 = V19 + ChainA publication;
V19 = V18 + boot-arm replay (s13).

V21 = V20 plus the ONE config delta mc1r1's boot skips (s9.5): the
vendor scan-engine lane bring-up FUN_6103293E writes the lane-config
region at ctl base +0x00..0x40 (16 x 0x8000_0000|i<<12, halt word
0x2000_0000) and the secondary block (+0x1000, i<<10, halt); mc1r1
boot writes ONLY the +0x100/+0x200 page maps (init_dsp_chan_maps).
V20 published the ChainA slot content (page-4 PRG) and the walk was
unchanged -> the scheduler's own config window (lane-config region)
is the remaining known gap. dspbringup 6/4/5 BEFORE the boot-arm
replay, chainA publish after (same page-identity law). V20 = V19 +
ChainA publication; V19 = V18 + boot-arm replay (s13).

V20 = V19 plus the ONE registry content the scan walk never saw (s8.2a):
vendor ChainA per-slot entries {adrs 0x4020+0x700*i, mask 0x0700}
published into the MASTER lane program RAM via the Phase-2 slot-offset
load (dspload @word_off, PRG word = hw/2, page-4 identity-mapped by
init_dsp_chan_maps). V19 laws kept: boot-arm set replayed per wave
(unlocks consumer walk), tasking connect 0x3200_2010 last, pair-prog
on consumers, 1 ms pins. V19 = V18 + vendor boot-arm replay (s13).

V19 = V18 plus the Ghidra-decoded stock arm law (s13): boot arms are
ONE-SHOT SetExeMode stores into the scheduler status word 0x310;
CORE1_DSPEnable mode set (0:2,1:0,2:2,3:0,6:2) ref3 adrs0 replayed
first, tasking connect 0x3200_2010 LAST and pinned (boot->tasking
order). Master pair-table write skipped (id-3 boot page = live scan
body). V18 = V17 + continuous scan pins (1 ms owner publishes).

V18 = V17 + mc1r1 firmware scan pins (dspscanpin, C0Cmd::DspScanPin,
spec s10 law: the scan hardware re-publishes idle connect state, so
a live connect must be frame-rate sustained - V12-V17 one-shot writes
all decayed to 0xF0xx within a wave). Pins ON pre-wave: connect ch6
0x3200_2010, sys flag 0x2700_7FFF, arms 0x2000_3FFF x3, consumer
connects 0x3000_0000 x2; OFF in finally. REQUIRES the scan-pin
firmware build on the rig (st=1/unknown cmd = firmware too old).

V17 = V16 + executed-store-program flag-pair words {0x60+2i,0x0002}.

V17 = V16 plus the s8.4 registry flag pair {0x60+2i, 0x0002} written
by PROGRAM EXECUTION (store program: mov r0,#2 + 19 st r0,[0x60+2i])
on lanes 4/5 right after body loads, pre-connect, lanes halted; then
PARK page-restores (pairs consumed by boot bring-up = vendor law
s10: boot pages self-configure at boot; this replays that step for
consumers). Loader-map writes to that region fail st=5 (V11b) - the
executed-store path (zero-DT law) is the vendor-legal door.

V16 = V12 + consumer-lane connect 0x3000_0000 (s10 consumer law).

Spec s10 (CORE1_DSPEnable FUN_61001EE8, vendor boot arming): EVERY
lane gets a connect word - master lane6 MODE2/adrs0/REF3, consumer
lanes MODE0/REF3 = 0x3000_0000 (lane1 form). V10-V15 connected ONLY
lane 6; lanes 4/5 sat 0x310=F0 unarmed, so the scan engine never had
a tapreq service path to the consumer bodies (s5: "service requires
live tapreq traffic from a consumer task"). V16 = V12 + lane4/5
connect 0x3000_0000, re-published every wave, parked in finally.

V12 = V10 + ground-truth arming (flag 0x2700_7FFF, arms 0x3FFF).

V12 = V10 with the flag/mask constants read from the LIVE vendor OS
(multi-FX ON, all 19 effects tasking; mc-107-capture/data/
dsp_ground_20261217/): sys flag shadow = 0x2700_7FFF (ALL task bits +
boot bits; V4-V11 wrote 0x2700_0704 = task2 only) and task-mask
neighbor 0x3FFF_FFFF; arms widened to prio2|tasks0..13. First energize
variant using vendor steady-state ground truth instead of inference.

V10 = V9 + vendor lane bring-up (FUN_6103293E).

V10 = V9 with the Phase-2c.6 bring-up prefix: dspbringup(0..6) in vendor
order (lane-config region +0x00..0x3C + halt +0x40 + secondary +0x1000
block, all through the engine owner path, WET_TASKREG_SPEC s7) BEFORE any
load/run. If the scan engine services from the +0x00 scheduler window, the
arms/connect now land on a brought-up lane.

Phase-2c.5 RE (docs/WET_TASKREG_SPEC.md + s11) produced the vendor write-
sequence for a serviceable tapreq pair:
  1. boot flag bits: DspFlagOrStore 0x0400_0000, 0x0200_0000, 0x0100_0000
     (FUN_6103238c boot-init, three thunk calls) -> sys |= 0x0700_0000;
  2. program placement: the VENDOR EFFECT PROGRAM at chan4 slot 0x4020
     (programs.json ids 807-825, chan 4, adrs 16416 = 0x4020 WORDS ->
     mc1r1 word_off 0x8040) - NO energize variant ever loaded it;
  3. SetExeMode connect (+0x310) per pair;
  4. DspFlagBitStore(task, ON): mask = bits | 1<<task, PRIO 2 (vendor
     enablement prio from the 0x0112EA50 wrapper: on->2, off->8) - V6-V8
     used prio 7;
  5. slot doc: effect of DSP4 = task 3; scan services live tapreqs with the
     effect program resident + task 3 armed + master scheduler (id-3)
     run-resident at word 0 (energize prerequisite).

V9 = id-3 @chan6 word0 running + connect 0x3200_2010 (tapreq region word
0x2010) + master task bits @prio2 + EFFECT id807 @chan4 word_off 0x8040 +
chan4 task 3 @prio2 + DSP5 wet consumer (stock:1458) run(keep) + DSP5 E6
bit5 @prio2 + flag word 0x2700_7FFF (boot bits | task2) + E5 knobs + W1
hammer + 24-wave re-arm monitor + detector rounds x3.
Acceptance: liveness triple (4014->4018 carry + DT2 non-zero + P9) stable >=3.
Cleanup every exit: park, ENV restore, chan4 halt+park, reg restore, k845.
Logs: /tmp/opencode/wet1458_p2/v10.json
"""
from __future__ import annotations

import datetime
import json
import os
import re
import struct
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
WS = os.path.dirname(ROOT)
sys.path.insert(0, HERE)

import dsp_silicon_harness as H  # noqa: E402
import probe_wet_m5_energize as M5  # noqa: E402
from probe_wet_fingerprint import dt2_scan, p9_state, task_masks  # noqa: E402

OUTDIR = "/tmp/opencode/wet1458_p2"
os.makedirs(OUTDIR, exist_ok=True)
os.environ["MC1458_SKIP_B2ZERO"] = "1"

DSPM_RUN, DSPM_MASK = 0x4110_2310, 0x4110_2318
DSP4_MASK, DSP5_MASK = 0x4110_8318, 0x4110_9318
K845_CMD = [
    sys.executable, os.path.join(HERE, "dsp_silicon_harness.py"), "compare",
    "--dsp", "4", "--prog-a", "stock:845",
    "--prog-b", "roland-plugout-reveng/sdk/bmc_edsl/target/e2e/k845_comp.asm.json",
    "--in-cells", "2030,2031", "--out-cells", "2032,2033",
    "--samples", "16", "--seed-bank6-auto",
]
PARKED = 0xF000_0000
PARK = [0x0A02, 0xFF70]
KNOBS = {0xC001: 1.0, 0xC002: 0.5, 0xC004: 0.5}
CONNECT = 0x3200_2010          # mode 2, tapreq region word 0x2010 (slot 0x4020 hw)
EFFECT_ID = 807
# programs.json adrs 16416 = 0x4020 is the HALFWORD slot adrs (word 0x2010,
# 2x overflows the 64 KiB prog window if read as words) - matches the
# energize spec's slot 0x4020 / connect addr 0x2010 exactly.
EFFECT_WORD_OFF = 0x4020
PRIO_ON = 2                    # vendor enablement prio (0x0112EA50 wrapper)


def k845_gate(tag: str) -> int:
    r = subprocess.run(K845_CMD, cwd=WS, capture_output=True, text=True, timeout=900)
    tail = (r.stdout + r.stderr).strip().splitlines()[-1] if r.stdout.strip() else "NO OUT"
    print(f"  k845[{tag}]: rc={r.returncode} :: {tail[:100]}")
    return r.returncode


def st_of(resp: str) -> int:
    m = re.search(r"st=(\d+)", resp)
    return int(m.group(1)) if m else -1


def arm(h: H.Mc101Harness, chan: int, task_bit: int) -> str:
    reg = {4: DSP4_MASK, 5: DSP5_MASK, 6: DSPM_MASK}[chan]
    cur = h.peek(reg, 1)[0]
    return h.dspslotctl(chan, 0x318, (PRIO_ON << 28) | (cur & 0x7F) | 0x3FFF)


def main() -> int:
    results: dict = {"ts": datetime.datetime.now().isoformat(timespec="seconds")}

    def save() -> None:
        with open(os.path.join(OUTDIR, "v23.json"), "w") as f:
            json.dump(results, f, indent=1)

    if k845_gate("pre") != 0:
        print("ABORT: k845 pre-gate not bit-exact")
        return 3
    h = H.Mc101Harness()
    env_snap: dict = {}
    snap: dict = {}
    live = False
    try:
        print("Device:", h.ver())
        snap = M5.snapshot(h)
        if not M5.rehearse(h, snap):
            print("ABORT: rehearsal failed")
            return 3
        results["rehearsal_ok"] = True

        # 0. vendor lane bring-up, all 7 lanes, vendor order (FUN_6103293E
        # runs 0..6 right after the boot handshakes, before any program).
        resp = []
        for ch in range(7):
            rr = h.dspbringup(ch)
            resp.append(rr)
            if "st=0" not in rr:
                print(f"ABORT bringup({ch}): {rr}")
                return 3
        print("bringup 0..6:", resp[-1], "(st=0 x7)")
        results["bringup"] = resp

        # 1. master scheduler id-3 run-resident (energize prerequisite).
        words3, _ = H.load_stock_segment(3)
        ld = h.dspload(6, words3, zero_dt=False)
        print(f"master id-3: {ld['resp']}")
        if st_of(ld["resp"]) != 0:
            return 3
        h.dsprun(6, 0, leave_running=True)

        # 2. vendor EFFECT program at chan4 slot 0x4020 (word_off 0x8040).
        weff, ch_eff = H.load_stock_segment(EFFECT_ID)
        print(f"effect seg chan: {ch_eff}")
        lde = h.dspload(4, weff, zero_dt=False, word_off=EFFECT_WORD_OFF)
        print(f"effect id{EFFECT_ID} @{EFFECT_WORD_OFF:04X} ({len(weff)} hw): {lde['resp']}")
        results["loads"] = [ld["resp"], lde["resp"]]
        if st_of(lde["resp"]) != 0:
            return 3

        # 3. consumer DSP5: wet program resident + running (keep).
        w1458, _ = H.load_stock_segment(1458)
        ld5 = h.dspload(5, w1458, zero_dt=False)
        print(f"consumer stock:1458: {ld5['resp']}")
        results["loads"].append(ld5["resp"])
        if st_of(ld5["resp"]) != 0:
            return 3
        h.dsprun(5, 0, leave_running=True)

        # 4. arms @prio2: master task2, chan4 effect task3, DSP5 E6 bit5.
        r_m = arm(h, 6, 0x04)
        r_4 = arm(h, 4, 0x08)
        r_5 = arm(h, 5, 0x20)
        print(f"arms: m {r_m} | 4 {r_4} | 5 {r_5}")

        # 5. flag word: boot bits 0x0700_0000 | task2, upper 0x2700.
        r_flag = h.dspslotctl(6, 0x004, 0x2700_7FFF)
        # 5a. V17: flag-pair words {0x60+2i, 0x0002} (spec s8.4 registry
        # law) written by PROGRAM EXECUTION on the consumer lanes: V11b
        # showed LOADER-map writes to word 0x30 (hw 0x60) fail st=5, but
        # executed stores reach protected RAM (zero-DT law). Store
        # program runs while lanes 4/5 are halted (bodies already
        # loaded, never started), then PARK restores the page.
        pairs = []
        for i in range(19):
            pairs += [0x0C03, 0x8FE0, 0x60 + 2 * i]  # st r0,[0x60+2i]
        # mov r0,#2 (verified mov-imm encoding 903 50 4200, reveng asm
        # probe 2026-12-18) = pair VALUE 0x0002 per s8.4.
        pairprog = [0x903, 0x50, 0x4200] + pairs + [0x0A02, 0xFF70]
        for ch in (4, 5):
            lp = h.dspload(ch, pairprog, zero_dt=False)
            rp = h.dsprun(ch, 1, leave_running=False)
            print(f"pair-prog lane{ch}: load {lp} run {rp}")
        results["pair_prog"] = "lanes4,5 x19 st 0x60+2i=0"
        # 5b2. V21: vendor lane bring-up (FUN_6103293E, s9.5): lane-config
        # region main+sec+halt words on master + consumers (the config
        # mc1r1 boot skips). Console command, plain MMIO writes.
        bres0 = []
        for ch in (6, 4, 5):
            rb = h.dspbringup(ch)
            bres0.append(f"{ch}:{'OK' if rb.startswith('OK') else rb}")
        print("V21 bringup:", " ".join(bres0))
        results["bringup"] = bres0

        # 5b3. V22: live effect body in consumer lane 5 (vendor consumer
        # law: mode0 boot arm = frame-executed program, adrs 0/page 0).
        # k1458_fx.asm.json = certified WET-1458 body (1251 words,
        # P9 cells 0x4014..0x4065, in 0x2008/9, out 0x200a/b).
        fx_path = os.path.join(HERE, "..", "..", "roland-plugout-reveng", "sdk",
                               "bmc_edsl", "target", "e2e", "k1458_fx.asm.json")
        fx_path = os.path.normpath(fx_path)
        with open(fx_path) as f:
            fx_words = json.load(f)["words"]
        # V23: production frame-yield tail (s15 law, verbatim from
        # FX_THRU/MASTER_BUS tails): XFER r0 -> 0x6020, XFER r7 -> 0x6021.
        fx_words = fx_words + [0x0C03, 0x8FE0, 0x6020, 0x0C03, 0xEFE0, 0x6021]
        lf = h.dspload(5, fx_words, zero_dt=False)
        print(f"fx body lane5: {lf} ({len(fx_words)} words)")
        results["fx_body"] = {"load": str(lf), "words": len(fx_words)}

        # 5c. V19: vendor boot arm replay (spec s13: CORE1_DSPEnable =
        # ONE-SHOT SetExeMode stores, no frame publisher; 0x310 is the
        # scheduler STATUS word, ref=F0 = idle walk state). Exact boot
        # mode set: (0,MODE2),(1,MODE0),(2,MODE2),(3,MODE0),(6,MODE2),
        # all ref3 adrs0 -> 0x3200_0000 (mode2 lanes) / 0x3000_0000
        # (mode0 lanes). Boot arm FIRST, tasking connect LAST (vendor
        # boot->tasking order). Pair table on MASTER lane skipped:
        # id-3 boot page words 0x60..0x84 = scan-body instructions,
        # overwriting them kills the walk (id-3 has NO pair table;
        # s13 pair law = vendor scan body, not id-3).
        bootarms = [(0, 0x3200_0000), (1, 0x3000_0000), (2, 0x3200_0000),
                    (3, 0x3000_0000), (6, 0x3200_0000)]
        bres = []
        for ch, w in bootarms:
            rb = h.dspslotctl(ch, 0x310, w)
            bres.append(f"{ch}:{'OK' if rb.startswith('OK') else rb}")
        print("V19 boot arms:", " ".join(bres))
        results["boot_arms"] = bres

        # 5d. V20: ChainA slot entries (s8.2a law {0x4020+0x700i, 0x0700})
        # written into master PRG RAM by the slot-offset loader (word_off
        # = vendor halfword addr, PRG word = hw/2 -> words 0x2010+0x380i,
        # page 4/6, identity-mapped). Value = mask 0x0700 = the boot-flag
        # service bits (s8.2a corroboration of the mc1r1 energize law).
        CHA_BASE_HW = 0x4020
        CHA_STRIDE_HW = 0x700
        CHA_N = 19
        n_words = ((CHA_BASE_HW + CHA_STRIDE_HW * (CHA_N - 1)) // 2) - (CHA_BASE_HW // 2) + 1
        chaina = [0] * n_words
        for i in range(CHA_N):
            chaina[(CHA_BASE_HW + CHA_STRIDE_HW * i) // 2 - (CHA_BASE_HW // 2)] = 0x0700
        lc = h.dspload(6, chaina, zero_dt=False, word_off=CHA_BASE_HW)
        print(f"chainA publish: {lc} ({n_words} words @hw{CHA_BASE_HW:04X})")
        results["chaina"] = {"load": str(lc), "words": n_words, "n_slots": CHA_N}
        results["boot_arms"] = bres
        # 5b. V16: consumer-lane connect (vendor CORE1_DSPEnable law,
        # spec s10: SetExeMode(1, MODE0, adrs 0, REF3) -> 0x3000_0000
        # for consumer lanes). V10-V15 armed 0x318 ONLY on lanes 4/5;
        # their 0x310 sat F0 (unarmed) = no tapreq service path.
        # V17 note: value law per s8.4 pair VALUE = 0x0002 (r0), not 0.
        cons = {}
        for ch in (4, 5):
            rc = h.dspslotctl(ch, 0x310, 0x3000_0000)
            cons[ch] = rc
            print(f"cons-conn lane{ch}: {rc}")
        results["cons_conn"] = {str(k): str(v) for k, v in cons.items()}
        # 6. connect LAST.
        r_conn = h.dspslotctl(6, 0x310, CONNECT)
        print(f"flag {r_flag} | conn {r_conn}")
        results["arms"] = [str(r_m), str(r_4), str(r_5), str(r_flag), str(r_conn)]

        # E5 knobs + W1 send-hammer.
        for ch in (4, 5):
            for knob in KNOBS:
                base = H.ENV_BASES[ch] + (knob & 0x3FF) * 16
                env_snap[(ch, knob)] = [h.peek(base + o, 1)[0] for o in (0x0, 0x8, 0xC)]
            for knob, v in KNOBS.items():
                H.write_bank6_cell(h, ch, knob, v)
        # 6. V18: continuous scan pins (spec s10 + mc1r1 ipc law: hardware
        # re-publishes idle connect, live connect must be frame-rate
        # sustained). Pin = Core1 1ms tick writes: connect ch6 (mode2/adrs
        # 0x2010/ref3), sys flag 0x2700_7FFF, arms 0x2000_3FFF {6,4,5},
        # consumer connects 0x3000_0000 {4,5}.
        pins = [
            (6, 0x310, CONNECT),
            (6, 0x004, 0x2700_7FFF),
            (6, 0x318, 0x2000_3FFF),
            (4, 0x318, 0x2000_3FFF),
            (5, 0x318, 0x2000_3FFF),
            (4, 0x310, 0x3000_0000),
            (5, 0x310, 0x3000_0000),
        ]
        for ch, off, w in pins:
            r = h.dspscanpin(ch, off, w, True)
            print(f"pin on {ch:02d}/{off:03X}=0x{w:08X}: {r[-6:]}")
        results["pins"] = [(c, f"0x{o:03X}", f"0x{w:08X}") for c, o, w in pins]
        print("E5 knobs set")

        # V22: start lane 5 continuous (mode0 frame-executed under the
        # boot arm); scheduler restarts per frame.
        rr = h.dsprun(5, 1, leave_running=True)
        print("V23 lane5 run:", rr)
        results["fx_run"] = str(rr)
        hammer_addr = H.cell_arm_addr(5, 0x200A, raw_view=False)
        w05 = struct.unpack("<I", struct.pack("<f", 0.5))[0]

        samples, converged_at, last, stable_run = [], None, None, 0
        for i in range(24):
            arm(h, 6, 0x04)
            arm(h, 4, 0x08)
            arm(h, 5, 0x20)
            h.dspslotctl(6, 0x004, 0x2700_7FFF)
            h.dspslotctl(4, 0x310, 0x3000_0000)
            h.dspslotctl(5, 0x310, 0x3000_0000)
            h.dspslotctl(6, 0x310, CONNECT)
            for bch, bw in bootarms:  # V19 re-issue boot arms per wave
                h.dspslotctl(bch, 0x310, bw)
            for _ in range(120):
                h.poke(hammer_addr, w05)
                time.sleep(0.001)
            time.sleep(1.2)
            tm = task_masks(h)
            key = (tm["sys04"], tm["masks318"][6], tm["masks318"][5],
                   tm["masks318"][4], tm["run310"][6])
            samples.append({
                "i": i, "sys04": f"0x{tm['sys04']:02X}",
                "m318": {str(c): f"0x{v:08X}" for c, v in enumerate(tm["masks318"])},
                "run310_6": f"0x{tm['run310'][6]:08X}",
            })
            if key == last:
                stable_run += 1
            else:
                stable_run = 0
            last = key
            single = tm["sys04"] and not (tm["sys04"] & (tm["sys04"] - 1))
            if stable_run >= 2 and single:
                converged_at = i
            print(f"  wave {i:2d}: sys04=0x{tm['sys04']:02X} 318_6=0x{tm['masks318'][6]:08X} "
                  f"318_4=0x{tm['masks318'][4]:08X} 318_5=0x{tm['masks318'][5]:08X} "
                  f"310_6=0x{tm['run310'][6]:08X} stable={stable_run}")
            if converged_at is not None:
                break
            save()
        results["samples"] = samples
        results["converged_at"] = converged_at

        print("Detector rounds x3:")
        rounds = []
        p9_prev = p9_state(h)
        for _ in range(3):
            time.sleep(0.5)
            p9 = p9_state(h)
            p9delta = [c for c, vals in p9["taps"].items()
                       if any(abs(a - b) > 1e-9
                              for a, b in zip(vals, p9_prev["taps"].get(c, vals)))]
            p9_prev = p9
            dt2 = dt2_scan(h)
            carries = [t for t, vals in p9["taps"].items()
                       if t not in ("0x4014", "0x401A")
                       and any(abs(v - 0.5) < 1e-6 for v in vals)]
            dt2_nz = {k: v for lane in dt2.values() for k, v in lane.items() if v}
            rounds.append({"p9": p9["state"], "carries": carries, "dt2_nz": dt2_nz,
                           "p9delta": p9delta,
                           "taps": {k: v[-1] for k, v in p9["taps"].items()}})
            print(f"  round: p9={p9['state']} p9delta={p9delta} carries={carries} dt2={dt2_nz}")
        results["rounds"] = rounds
        live = all(r["carries"] and r["dt2_nz"] for r in rounds)
        results["live"] = live
        save()
        print("V23:", "ENERGIZED" if live else "no liveness triple")
        return 0 if live else 2
    finally:
        for ch, off, w in ((6, 0x310, CONNECT), (6, 0x004, 0x2700_7FFF),
                           (6, 0x318, 0x2000_3FFF), (4, 0x318, 0x2000_3FFF),
                           (5, 0x318, 0x2000_3FFF), (4, 0x310, 0x3000_0000),
                           (5, 0x310, 0x3000_0000)):
            try:
                h.dspscanpin(ch, off, w, False)
            except Exception as e:  # noqa: BLE001
                print(f"pin off {ch}/{off:03X} skipped: {e}")
        print("V23 pins OFF")
        for ch in (4, 5):
            try:
                h.dspslotctl(ch, 0x310, PARKED)
            except Exception as e:  # noqa: BLE001
                print(f"cons lane{ch} park skipped: {e}")
        for (ch, knob), (cur, ctl, tgt) in env_snap.items():
            base = H.ENV_BASES[ch] + (knob & 0x3FF) * 16
            h.poke(base + 0x8, ctl)
            h.poke(base + 0xC, tgt)
            h.poke(base + 0x0, cur)
        print("E5 ENV knobs restored")
        h.dspload(6, PARK, zero_dt=False)
        h.dspload(4, PARK, zero_dt=False)
        h.dspload(5, PARK, zero_dt=False)
        n_words = locals().get("n_words", 0)
        try:  # V23: clear chainA slot entries, re-issue boot arms
            if n_words:
                h.dspload(6, [0] * n_words, zero_dt=False, word_off=CHA_BASE_HW)
            for bch, bw in bootarms:
                h.dspslotctl(bch, 0x310, bw)
            print("chainA cleared, boot arms re-issued")
        except Exception as e:  # noqa: BLE001
            print(f"chainA cleanup skipped: {e}")
        for reg in (DSPM_RUN, DSPM_MASK, DSP4_MASK, DSP5_MASK):
            h.poke(reg, snap.get(reg, 0x2000_0000 if reg == DSPM_RUN else 0))
        rc = k845_gate("post")
        results["k845_post_rc"] = rc
        save()
        h.close()


if __name__ == "__main__":
    sys.exit(main())

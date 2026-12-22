#!/usr/bin/env python3
"""Probe a k42_dsp5 linked asm.json: static bundles + estimated dynamic cycles.

est_runtime = sec0_bundles + dyn_sec1
dyn_sec1    = sum over the 4 live calls (rem words = 20, 98, 12, 0) of
              5 + i16*(L16+2) + i4*(L4+1) + i1*(L1+3) + 4
              (calibrated: baseline sec0 1,678 + dyn 297 + harness 6 = 1,981
               vs documented 1,980 / 1,986 with harness; sec1 model 297 vs 302)
"""
import json, sys

BUDGET = 2048

def count_bundles(words):
    cycles, i = 0, 0
    while i < len(words):
        n = words[i] & 0x1F
        if n == 0:
            i += 1
            continue
        i += n
        cycles += 1
    return cycles

def probe(path):
    d = json.load(open(path))
    words = d["words"]
    ents = {e["name"]: e for e in d["entries"]}
    sec0 = ents["k42_dsp5"]
    total = count_bundles(words)
    sec0_b = count_bundles(words[sec0["offset_hw"]:sec0["offset_hw"]+sec0["word_count"]])
    L1 = count_bundles(words[ents["sec1_clear_loop1"]["offset_hw"]:ents["sec1_clear_loop1"]["offset_hw"]+ents["sec1_clear_loop1"]["word_count"]])
    L4 = count_bundles(words[ents["sec1_clear_loop4"]["offset_hw"]:ents["sec1_clear_loop4"]["offset_hw"]+ents["sec1_clear_loop4"]["word_count"]])
    L16 = count_bundles(words[ents["sec1_clear_loop16"]["offset_hw"]:ents["sec1_clear_loop16"]["offset_hw"]+ents["sec1_clear_loop16"]["word_count"]])
    D = count_bundles(words[ents["sec1_delay_clear"]["offset_hw"]:ents["sec1_delay_clear"]["offset_hw"]+ents["sec1_delay_clear"]["word_count"]])
    e32 = ents.get("sec1_clear_loop32")
    L32 = count_bundles(words[e32["offset_hw"]:e32["offset_hw"]+e32["word_count"]]) if e32 else 0
    sec1_static = L1 + L4 + L16 + D + L32
    dyn = 0
    for W in (20, 98, 12, 0):
        if W == 0:
            dyn += 5
            continue
        if e32:
            i32, r1 = W // 32, W % 32
            dyn += 7 + i32 * L32 + 5  # entry + loop32 iters + loop32 exit check
            W = r1
        else:
            dyn += 7
        i16, r2 = W // 16, W % 16
        dyn += i16 * L16 + 5
        i4, i1 = r2 // 4, r2 % 4
        dyn += i4 * L4 + 9 + i1 * L1 + 5
    est = sec0_b + dyn
    return dict(hw=d["word_count"], total_bundles=total, sec0=sec0_b,
                sec1_static=sec1_static, L1=L1, L4=L4, L16=L16,
                dyn_sec1=dyn, est_runtime=est, harness_est=est + 6,
                margin=BUDGET - est - 6)

if __name__ == "__main__":
    for p in sys.argv[1:]:
        r = probe(p)
        print(p.split("/")[-1], json.dumps(r))

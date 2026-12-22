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
    def sub_bundles(name):
        e = ents.get(name)
        if not e:
            return 0
        return count_bundles(words[e["offset_hw"]:e["offset_hw"]+e["word_count"]])
    # Tier 2b-B topology: word16/word4/word2/word1 cascade of 2-words/bundle pair loops.
    pair_topo = "sec1_clear_word16" in ents
    if pair_topo:
        L1 = sub_bundles("sec1_clear_word1")
        L2 = sub_bundles("sec1_clear_word2")
        L4 = sub_bundles("sec1_clear_word4")
        L16 = sub_bundles("sec1_clear_word16")
        L32 = sub_bundles("sec1_clear_word32")
    else:
        L1, L4, L16 = (sub_bundles(n) for n in
                       ("sec1_clear_loop1", "sec1_clear_loop4", "sec1_clear_loop16"))
        L2 = 0
    D = sub_bundles("sec1_delay_clear")
    # Phase 1b self-loop topology: the `sec1_delay_clear` section is one
    # self tail-calling 4-word clear loop (jmp back to its head). Each
    # iteration executes the whole section body; the final iteration takes
    # the `ret` exit (+2 bundles: ret|cond + delay nop). Site counts
    # (words to clear): 20, 98, 12, 0.
    def self_loop(name):
        e = ents.get(name)
        if not e:
            return 0, False
        b = count_bundles(words[e["offset_hw"]:e["offset_hw"]+e["word_count"]])
        looped = any(r.get("target") == name for r in d.get("call_relocations", [])
                     if r.get("kind") in ("jmp", "jmp_abs", "tail_call"))
        return b, looped
    D, looped = self_loop("sec1_delay_clear")
    if not pair_topo and L1 == 0 and L4 == 0 and L16 == 0:
        if not looped:
            # Phase 1 inline topology: clear stores live in sec0; the four
            # sec1 calls are pure bookkeeping -> dyn = 4 x (sub + 1).
            dyn = 4 * (D + 1)
        else:
            # Self-loop: each iteration executes the section MINUS the
            # `ret`-path bundles (ret|cond + its delay store bundle = 2,
            # taken once per call on exit). Site counts (words): 20, 98, 12, 0.
            U = 4  # unroll width (stores/iter: 2 body + stidx-bundled + jmp fill)
            dyn = 0
            for W in (20, 98, 12, 0):
                iters = -(-W // U) if W else 1
                dyn += iters * (D - 2) + (4 if W else 1)
        est = sec0_b + dyn
        return dict(hw=d["word_count"], total_bundles=total, sec0=sec0_b,
                    sec1_static=D, L1=0, L2=0, L4=0, L16=0, L32=0,
                    dyn_sec1=dyn, est_runtime=est,
                    harness_est=est + 6, margin=BUDGET - (est + 6))
    e32 = "sec1_clear_loop32" in ents
    L32 = sub_bundles("sec1_clear_loop32")
    sec1_static = L1 + L2 + L4 + L16 + D + L32
    dyn = 0
    for W in (20, 98, 12, 0):
        if W == 0:
            dyn += 5
            continue
        if e32 and W >= 32:
            i32, r1 = W // 32, W % 32
            dyn += 7 + i32 * L32 + 5  # entry + loop32 iters + loop32 exit check
            W = r1
        else:
            dyn += 7
        i16, r2 = W // 16, W % 16
        dyn += i16 * L16 + 5
        i4, r4 = r2 // 4, r2 % 4
        dyn += i4 * L4 + 9
        if pair_topo and r4:
            i2, i1 = r4 // 2, r4 % 2
            dyn += i2 * L2 + 5 + i1 * L1 + 5
        else:
            i1 = r2 % 4
            dyn += i1 * L1 + 5
    est = sec0_b + dyn
    return dict(hw=d["word_count"], total_bundles=total, sec0=sec0_b,
                sec1_static=sec1_static, L1=L1, L2=L2, L4=L4, L16=L16, L32=L32,
                dyn_sec1=dyn, est_runtime=est, harness_est=est + 6,
                margin=BUDGET - est - 6)

if __name__ == "__main__":
    for p in sys.argv[1:]:
        r = probe(p)
        print(p.split("/")[-1], json.dumps(r))

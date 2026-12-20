#!/usr/bin/env python3
"""Generate the production FX seg-1458 manifest microcode (Phase-2c wiring).

Merges the CERTIFIED candidate body (`k1458_fx.asm.json`, campaign
bit-exact line) with the production cell-relay law into ONE manifest
program for chan 5 (the mc1r1 manifest boot law = the only continuous
frame-execution law, s15/V26):

    prologue   ld r5,[0300] st r5,[2008] ld r6,[0301] st r6,[2009]
               (FX bus in  -> eDSL in cells; cells, not registers:
                the body owns r0..r7, zero register hazard)
    body       1251 halfwords, poked slots seeded to pass-through
               defaults (input matrix aa=bb=1, ab=ba=0; all other
               poked 1.0) via the harness patch law
    epilogue   ld r5,[200a] st r5,[6020] ld r6,[200b] st r6,[6021]
               (eDSL out -> FX bus out)
    tail       production frame-yield (XFER r5->0x6020, XFER r7->0x6021)

Emits `core1/src/dsp_gen_seg1458.rs` (const + crc + word_len lines).
Run: `python3 tools/gen_seg1458_microcode.py` (from mc-1r1 root).
"""
from __future__ import annotations

import json
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, HERE)

import dsp_silicon_harness as H  # noqa: E402
import probe_wet_gain as G  # noqa: E402

FX_JSON = os.path.normpath(os.path.join(
    ROOT, "..", "roland-plugout-reveng", "sdk", "bmc_edsl",
    "target", "e2e", "k1458_fx.asm.json"))
OUT_RS = os.path.join(ROOT, "core1", "src", "dsp_gen_seg1458.rs")

PROLOGUE = [0x0C03, 0x5FE0, 0x2110, 0x0C03, 0xDFE0, 0x0300,
            0x0C03, 0x6FE0, 0x2110, 0x0C03, 0xEFE0, 0x0301,
            # v7.3 BODY-SOURCE law: the eDSL body's 0x200A/B output
            # store bundle SOURCES dt0 0x03BC/0x03BE (FX bus OUT,
            # mix-owned, zero at rest) - feed into 0x0300/1 alone
            # leaves the body's store 0. Inject the gate into the
            # OUT cells too so the body's store is signal-live.
            0x0C03, 0x5FE0, 0x2110, 0x0C03, 0xDFE0, 0x03BC,
            0x0C03, 0x6FE0, 0x2110, 0x0C03, 0xEFE0, 0x03BE,
            # v7.4: PROLOGUE witness copies REMOVED - the dt1
            # interface reads 0 (pool-window law) and the pre-body
            # copies wrote 0 into the dt0 witness cells every wave;
            # the witness is now written ONLY by the body's own
            # tail stores (TAIL4 -> dt0 0x0100/0x0101).
            # v7.4: the 0x103->0x0202 store-gate seed stage is
            # REMOVED: dt0 boot seeds are zeroed by pool init
            # (measured: 0x103 read back -0.0/0.0), and the body's
            # tail store bundle is unconditional (class-8 header,
            # no cond gate) = no gate cell to seed.
            # (flag-copy stage REMOVED v7.2f: the pool value at
            # cell 15 = 0xBD9A1742 has bit8=1 = `cond 0,15,8`
            # ALREADY TRUE; copying our gate (bit8=0) overwrote it
            # = killed the cond. Pool owns cell 15 - hands off.)
            ] + \
           [0x0C03, 0x5FE0, 0x0300, 0x0C03, 0xDFE0, 0x2008,
            0x0C03, 0x6FE0, 0x0301, 0x0C03, 0xEFE0, 0x2009]
EPILOGUE = [0x0C03, 0x5FE0, 0x200A, 0x0C03, 0xDFE0, 0x6020,
            0x0C03, 0x6FE0, 0x200B, 0x0C03, 0xEFE0, 0x6021]
# v7.4: the epilogue's 0x200A/B -> dt0 witness copies are REMOVED:
# dt1 interface reads 0 (pool-window law) and the copies clobbered
# the body's dt0 witness stores (TAIL4 now stores r15/r11 straight
# to pool-free dt0 0x0100/0x0101 = the stable certificate cells).
TAIL = [0x0C03, 0xAFE0, 0x6020, 0x0C03, 0xAFE0, 0x6021]


def crc32_ieee(data: bytes) -> int:
    crc = 0xFFFF_FFFF
    for b in data:
        crc ^= b
        for _ in range(8):
            mask = -(crc & 1) & 0xFFFFFFFF
            crc = ((crc >> 1) ^ (0xEDB8_8320 & mask)) & 0xFFFFFFFF
    return (~crc) & 0xFFFFFFFF


def main() -> int:
    doc = json.load(open(FX_JSON))
    body = list(doc["words"])
    # v7.4 TAIL-BUNDLE splice (BEFORE poke patch: poked 32-bit
    # values land over the bundle's address halfwords): the e2e
    # builder emits the 0x200A/B (and 0x03BC/BE) output stores as
    # one 9-hw class-8 bundle `7809 9FE0 AFE2 FFE4 BFE6 | 03BC
    # 03BE 200A 200B` - NOT the silicon-proven 3-hw `0x0C03
    # <reg>|0x0FE0 <cell>` store form (harness neutralize law:
    # stores that way "execute the stores bit-exactly"). Dispatch
    # wedges at the bundle = wet_out/epilogue/witness never run
    # (measured: witnesses 0 with the body resident + slot-15
    # cadence live 44/92). Splice to four 3-hw stores.
    TAIL9 = [0x7809, 0x9FE0, 0xAFE2, 0xFFE4, 0xBFE6,
             0x03BC, 0x03BE, 0x200A, 0x200B]
    # v7.8 LAST-WRITER law: pool waves overwrite dt0 AFTER mid-program
    # stores (measured: wa/wb landing cells show ONLY pool-family values
    # = pool is last writer; TAIL witnesses are visible because the
    # body writes them LAST). Append wet-sum register copies to the tail
    # bundle: wa = reg D (bundle DFE0|4066), wb = reg A (AFE0|4067) ->
    # visible free dt0 0x0104/0x0105.
    TAIL4 = [0x0C03, 0x9FE0, 0x03BC, 0x0C03, 0xAFE0, 0x03BE,
             0x0C03, 0xFFE0, 0x0100, 0x0C03, 0xBFE0, 0x0101]
    # v7.13 WINDOW-PROBE law: dt0 CAM writes are INERT (sentinel
    # 0/16, 0/32 at VR05: the CAM dt0 aperture is read-only) = pool
    # ownership can only be mapped with a BODY-side probe. Clone the
    # proven prologue copy pair (gate 0x2110 -> cell) into the tail
    # for candidate windows: pool-SILENT cells echo the feed,
    # pool-owned cells read 0 (pool is last writer after the tail).
    # v7.13 measurement: 0x0340 = SILENT (98% waves); 0x0010/0x0110/
    # 0x0200-0x02C0/0x03C0-0x03F0 = pool-owned (store killed).
    # v7.14 widen: dt0 0x0302-0x033F + dt1 RAM 0x1140-0x11E0.
    # v7.15: window map COMPLETE (dt0 0x0302-0x0352 + 0x03AC-0x03BF =
    # pool-SILENT 91 cells; dt0 0x0010-0x02FF/0x0353-0x03AB/0x03C0+ =
    # pool-owned KILLED; dt1 body stores KILLED = hijack aperture).
    # Probes REMOVED: the tail copy would overwrite chain targets.
    PROBES = [0x0010, 0x0110]  # dead controls (must read 0)
    for c in PROBES:
        TAIL4 += [0x0C03, 0x5FE0, 0x2110, 0x0C03, 0xDFE0, c]
    # v7.16 DELAY-WRITE probe (ENERGIZE CERTIFICATE) is gated behind
    # MC1458_DELAY_PROBE=1 and appended to `body` AFTER the wet-sum
    # 4066->03B8 remap (see below), so its bank2 0x4066 stores cannot
    # collide with the wet-cell uniqueness assert.
    pos = next(i for i in range(len(body) - 8) if body[i:i + 9] == TAIL9)
    body[pos:pos + 9] = TAIL4
    print(f"tail bundle spliced at hw {pos}")
    # v7.7 WET-SUM SURFACE: the gated wet stores wa->0x4066/wb->0x4067
    # land in the bank-2 delay window = ARM peek UNMAPPED (program-space
    # garbage). The mac_p1 stage reads wa/wb from REGISTERS (r0/r4,
    # source-proven), NOT from 4066/4067, so re-point the store cell
    # halfwords to pool-free dt0 0x0105/0x0106 (busout 105/106 landing
    # law) = the post-gate wet sum becomes remotely readable. Downstream
    # math is untouched; length is invariant (no reloc shift).
    # v7.9 GRAPH-PATH law (session 15): in 3004 straddle EVERY CAM
    # window (dt0 0x4190, dt2 0x4191 incl. gate survivor, dt1/dt3,
    # bank-4) is graph/pool-owned and the pool wave is LAST WRITER
    # every frame - body stores (mid-PROGRAM, tail, sentinel
    # survivors 0/112, 0/144, 0/32) NEVER surface. The body's wet
    # sum surfaces ONLY through the graph's own wet path: wa/wb ->
    # 0x4066/0x4067 = the silicon busout slots -> hardware mix ->
    # graph wet_in (2008/9) -> graph mix -> wet_out (200A/B, dt2
    # window, graph-written = readable). Store cells RESTORED; the
    # tail copies to 0x0104/0x0105 are kept as (invisible) probes.
    # v7.11: wa (reg D) / wb (reg A) stores land at pool-silent dt0
    # 0x03B8/0x03B9 (the post-gate feedforward state stores, 1 ref
    # each): program-store-land law = visible under FEED-INJECT
    # (graph FX off = window silent). The state-store function moves
    # with the cell = common-mode (identical remap in NEUT law below).
    assert body.count(0x4066) == 1 and body.count(0x4067) == 1, "wet cells not unique"
    body[body.index(0x4066)] = 0x03B8
    body[body.index(0x4067)] = 0x03B9
    print("wet-sum stores 4066/4067 -> dt0 0x03B8/0x03B9 (visible)")
    # v7.16 DELAY-WRITE probe (ENERGIZE CERTIFICATE, gated behind
    # MC1458_DELAY_PROBE=1): store the feed into free bank2 (delay window)
    # 0x4066, then copy 0x4066 BACK to the silent dt0 witness 0x03BD.
    # Witness 0 at 0x03BD while the feed + chain cells stream = bank2
    # program stores KILLED at graph-off boots = the DELAY-ENGINE GATE LAW
    # (AUDIO_AND_DSP.md law 22; measured 0/2203 vs feed/chain 2138-2145).
    # DIAGNOSTIC witness, NOT production math: the shipping (default) image
    # omits it (keeps the tail minimal and frees 0x03BD for the chain
    # remap). `MC1458_DELAY_PROBE=1 python3 tools/gen_seg1458_microcode.py`
    # regenerates the certificate build for a delay-gate re-verification.
    # Appended AFTER the wet-sum 4066->03B8 remap so the native-wet
    # uniqueness assert above is unaffected.
    if os.environ.get("MC1458_DELAY_PROBE") == "1":
        body += [0x0C03, 0x5FE0, 0x2110, 0x0C03, 0xDFE0, 0x4066,
                 0x0C03, 0x5FE0, 0x4066, 0x0C03, 0xDFE0, 0x03BD]
        print("v7.16 DELAY-PROBE tail INCLUDED (certificate build)")
    # v7.7 TAP-SURFACE splice: the taps 0x03ac-0x03b7 are pool-owned
    # dt0 (silent-mix law: pool writes 0 during body waves) - the body's
    # tap store -> 6-branch-sum-load round trip reads 0, wb = 0 by
    # construction (measured: wa/wb = 0x00000000 at all feeds/gates).
    # Re-point BOTH tap references (branch store + sum load, exactly 2
    # per cell) to the pool-free dt0 landing cluster 0x0104+0x010F
    # (busout-105/106 land law) = the wet sum becomes the body's REAL
    # 6-branch product. Length-invariant, reloc-safe.
    # v7.12: taps STAY at dt0 0x03AC-0x03B7 (the graph's post-gate
    # state slots). Laws: dt3 0x3110 = const/program-side aperture =
    # body stores INERT there (v7.11 wb=0 at AC, dt3 store inert);
    # bank4 0x4100+ = bus-sink (v7.8 falsified). dt0 program stores
    # LAND (v7.4 dry law = 100% of waves) and under VR05 the graph
    # FX engine is off = nobody writes 0x03AC-B7 = body is sole
    # writer; store->6-branch-load in-wave = a real round trip.
    print("tap cells identity dt0 0x03AC-0x03B7 (VR05: body-sole-writer)")
    # v7.4 INPUT splice: the body's head bundle `E40B | 2FE0 3FE2
    # 0FE4 1FE6 4FE8 C2D2 | 2008 2009 0353 0355` loads r2,r3,r0,
    # r1,r4,r6 from WET interface dt1 0x2008/9 + dt0 0x0353/5.
    # The interface cells are graph-owned and rewritten every wave
    # (silent mix = 0; relay copies lose the race, measured wet_in
    # 0/75 and 0/88) = body input dead, output store 0 (witness
    # read +/-0.0 = epilogue ran, store value 0). Re-point the
    # interface loads at the LIVE dt0 feed cells 0x0300/0x0301
    # (gate-injected, 100/104 samples).
    body[7], body[8] = 0x0300, 0x0301
    # v7.15 CHAIN REMAP: wet-chain state cells with >=2 body refs
    # (store+load = participate in body math) are pool-KILLED at
    # dt0 0x0353-0x03AB = chain starves (wet 0 by window law, not
    # by DC law). Remap to pool-SILENT dt0 0x0302+ (proven 97-99%
    # store-land). Same map in NEUT = shared-state coherence.
    from collections import Counter as _Cnt
    _c = _Cnt(x for x in body if 0x0353 <= x <= 0x03AB)
    CHAIN = [c for c in sorted(_c) if _c[c] >= 2]
    for i, c in enumerate(CHAIN):
        t = 0x0302 + i
        for k, x in enumerate(body):
            if x == c:
                body[k] = t
    print(f"chain remap {len(CHAIN)} cells:",
          ", ".join(f"{c:04X}->{t:04X}" for c, t in zip(CHAIN, range(0x0302, 0x0302 + len(CHAIN)))))
    slots = H.extract_poked_relocs(FX_JSON)
    names = {s["name"]: s for s in slots}
    values = []
    for s in slots:
        if s["name"].startswith("in_mat_"):
            values.append(1.0 if s["name"] in ("in_mat_aa", "in_mat_bb") else 0.0)
        else:
            values.append(1.0)
    body = H.patch_poked_slots(G.TABLE, body, slots, values)
    words = PROLOGUE + body + EPILOGUE + TAIL
    if len(words) % 2:
        words.append(0x0001)
    crc = crc32_ieee(b"".join(w.to_bytes(2, "little") for w in words))

    # Phase-2c v3 (tasking module): embed the vendor executor stack so
    # boot can publish the production layout: seg 42 = FX-lane BASE
    # program at adrs 32 (u32 word 16, the 0x310 adrs-field law),
    # seg 1458 = WET slot body at adrs 0xA000 (u32 word 0x5000).
    seg42, chan42 = H.load_program("stock:42")
    seg1458, chan1458 = H.load_program("stock:1458")
    assert chan42 == 5 and chan1458 == 5, (chan42, chan1458)
    if len(seg42) % 2:
        seg42.append(0x0001)
    if len(seg1458) % 2:
        seg1458.append(0x0001)

    # Phase-2c v4 (registry replay): seg 3 = vendor DSPM master /
    # scheduler body (chan 6, adrs 0; V34 lane-6 boot-page recipe),
    # plus the VERBATIM mc-107-capture registry (multi-FX-ON live
    # state): CLUSTER @0x610A27A0, SLOTREC @0x610A2DB4, OBJTBL
    # @0x2009F62C, kernel-shadow words @0x2008_5B80..
    seg3, chan3 = H.load_program("stock:3")
    assert chan3 == 6, chan3
    if len(seg3) % 2:
        seg3.append(0x0001)
    cap = os.path.join(ROOT, "..", "mc-107-capture", "data")

    def words32(name: str) -> list[int]:
        with open(os.path.join(cap, name), "rb") as f:
            b = f.read()
        return list(struct.unpack("<%dI" % (len(b) // 4), b))

    cluster = words32("cluster.bin")
    slotrec = words32("slot_full.bin")
    objt = words32("objt_full.bin")

    # v5.2: vendor program bodies staged to SDRAM workspace 0x6130_0000
    # for DSP_listed_memcpy service (FUN_0112c0e0 law: {dst,src,...,
    # chunk|0x4000000} entries -> mailbox 0x4003_1120..30 kick).
    def to_words(hw: list[int]) -> list[int]:
        if len(hw) % 2:
            hw = hw + [1]
        return [(hw[2 * i] << 16) | hw[2 * i + 1] for i in range(len(hw) // 2)]

    prog42 = to_words(seg42)
    prog1458 = to_words(seg1458)
    # v7.5 Phase-1b NORMALIZED vendor body: the vendor 1458 body's
    # single `cond 0,15,8` store bundle (hw 0x051C = `3d06 00f8
    # 8fe0 cfe2 200a cfe2...` = the 200A/B output store) never
    # turns true under our dispatch = the vendor side of a
    # vendor-vs-eDSL compare produces nothing. Harness law (V37,
    # live-verified): "an A/B compare normalizes both images the
    # same way" - neutralize the vendor bundle to unconditional
    # stores, exactly as the e2e k845 runs do in the harness.
    seg1458n, notes1458 = H.neutralize_cond_gates(list(seg1458))
    assert len(notes1458) == 1, notes1458
    assert len(seg1458n) == len(seg1458), "normalize is length 1:1"
    # Witness remap (symmetric with the eDSL side, whose wet
    # stores TAIL4 targets pool-free dt0 0x0100/0x0101): the
    # neutralized vendor stores land in dt1 0x200A/0x200B =
    # pool-window = INVISIBLE (dt0-witness law). Re-point them to
    # pool-free dt0 0x0102/0x0103 = the vendor-side certificate
    # cells, so the vendor-vs-eDSL compare runs on two VISIBLE,
    # signal-dependent output streams in ONE boot.
    for i in range(len(seg1458n) - 1):
        if seg1458n[i] == 0x0C03 and seg1458n[i + 1] == 0x8FE0 \
                and seg1458n[i + 2] == 0x200A:
            seg1458n[i + 2] = 0x0102
        elif seg1458n[i] == 0x0C03 and seg1458n[i + 1] == 0xCFE0 \
                and seg1458n[i + 2] == 0x200B:
            seg1458n[i + 2] = 0x0103
    # v7.7 WET-SUM + TAP SURFACE (symmetric with the eDSL side): the
    # vendor store bundle `C70C 2078 8FE0 CFE2 1FE4 5FE6 | 4066 4067
    # 4069 4068` puts gated wet wa/wb into the invisible bank-2 window;
    # re-point the wa/wb cell halfwords to pool-free dt0 0x0110/0x0111
    # (fb 4069/4068 stores keep their bank-2 feedforward targets). And
    # the taps 0x03ac-0x03b7 (pool-owned, silent-mix = body tap reads
    # 0): re-point both references per cell to pool-free dt0
    # 0x0104+0x010F. V37 normalization law: the vendor image is
    # normalized EXACTLY as the e2e image above.
    # v7.9: vendor wet stores RESTORED to busout 4066/4067 (graph path)
    print("vendor taps identity dt0 0x03AC-0x03B7 (symmetric)")
    # v7.15 CHAIN REMAP (vendor side): apply the SAME cell->target map
    # (from the e2e multi-ref chain set) = shared wet-chain state
    # coherence between the two bodies (common-mode law).
    for i, c in enumerate(CHAIN):
        t = 0x0302 + i
        for k, x in enumerate(seg1458n):
            if x == c:
                seg1458n[k] = t
    print(f"vendor chain remap: {len(CHAIN)} map entries applied")
    # v7.11 vendor wet stores -> DISJOINT visible dt0 0x03BA/0x03BB
    # (wa = reg 8, wb = reg C; symmetric with the eDSL 0x03B8/0x03B9)
    assert seg1458n.count(0x4066) == 1 and seg1458n.count(0x4067) == 1, \
        "vendor wet cells not unique"
    seg1458n[seg1458n.index(0x4066)] = 0x03BA
    seg1458n[seg1458n.index(0x4067)] = 0x03BB
    print("vendor wet-sum 4066/4067 -> dt0 0x03BA/0x03BB (visible)")

    # v7.6 INPUT SYMMETRY (value-level Phase-1b): the vendor head
    # bundle `3E07 1FE0 7FE2 5FE4 2008 C2D2 2009` loads the WET
    # interface (graph-owned, race-lost); the e2e body got the
    # input splice to the host-driven feed cells (v7.4). Splice
    # the vendor loads the SAME way (hw 6/8: 0x2008/0x2009 ->
    # 0x0300/0x0301) = both bodies see the identical host-driven
    # input AND the identical pool-owned dt1 state = boot state is
    # common-mode WITHIN the boot and the gate step excites both
    # bodies deterministically: the response pair (witC/D vs
    # witA/B) is a value-level bit-exactness test of the port.
    INSP = [0x5FE4, 0x2008, 0xC2D2, 0x2009]
    pos = next(i for i in range(len(seg1458n) - 3)
               if seg1458n[i:i + 4] == INSP)
    seg1458n[pos + 1] = 0x0300
    seg1458n[pos + 3] = 0x0301
    print(f"vendor input splice at hw {pos}")
    prog1458n = to_words(seg1458n)

    # v5: vendor SDRAM workspace slices (mc-101-re sdram1.bin,
    # file_off = 0x20 + VMA - 0x6100_0000). The OBJTBL engine vtable
    # lives at 0x612BF964; on v4-boot it was residue, and seg3's
    # pointer chain ran off into Core1 code (lane-5 PRG filled with
    # mc1r1 code bytes). Install the real vendor objects.
    sd1 = os.path.join(ROOT, "..", "mc-101-re", "vendor", "mc101_sys_v182",
                       "extracts", "RPG69_C1A", "sdram1.bin")
    with open(sd1, "rb") as f:
        sd1b = f.read()

    def slice32(vma: int, nwords: int) -> list[int]:
        off = 0x20 + (vma - 0x6100_0000)
        return list(struct.unpack("<%dI" % nwords, sd1b[off:off + 4 * nwords]))

    SLICES = [
        (0x612B_F000, 4096),  # engine vtable 0x612BF964 neighborhood
    ]
    slices = [(vma, slice32(vma, n)) for vma, n in SLICES]
    KSHDW = [
        (0x2008_5B80, 0x2009_DA00), (0x2008_5B84, 0x0112_C27D),
        (0x2008_5B8C, 0x0000_0001), (0x2008_5B90, 0x0000_8001),
        (0x2008_5BA0, 0x2700_7FFF), (0x2008_5BA4, 0x0000_0003),
        (0x2008_5BA8, 0x0000_0001), (0x2008_5BAC, 0x3FFF_FFFF),
        (0x2008_5BBC, 0x0112_04F8), (0x2008_5BC0, 0x0112_023C),
        (0x2008_5BC4, 0x0112_0EC0), (0x2008_5BC8, 0x0112_0B38),
        (0x2008_5BCC, 0x0111_CC4C), (0x2008_5BD0, 0x0110_B0EC),
        (0x2008_5BD4, 0x0112_8CF8), (0x2008_5BD8, 0x0110_DDF8),
        (0x2008_5BDC, 0x6101_BBC0), (0x2008_5BE0, 0x0112_1D2C),
        (0x2008_5BE4, 0x6100_41FC), (0x2008_5BE8, 0x6107_5228),
        (0x2008_5BFC, 0x0000_0010),
    ]

    def fmt(chunk: list[int]) -> str:
        lines, cur = [], ""
        for w in chunk:
            tok = f"0x{w:04X}, "
            if len(cur) + len(tok) > 96:
                lines.append("    " + cur)
                cur = ""
            cur += tok
        if cur:
            lines.append("    " + cur)
        return "\n".join(lines)

    src = f"""//! Generated by `tools/gen_seg1458_microcode.py` - DO NOT EDIT.
//!
//! Production FX seg-1458 manifest program (chan 5, role Fx): CERTIFIED
//! `k1458_fx.asm.json` body ({len(doc['words'])} hw) + cell-relay
//! prologue/epilogue (FX bus 0x0300/0x0301 <-> eDSL cells 0x2008/9 ->
//! 0x200a/b) + production frame-yield tail (s15 law). Poked slots seeded
//! pass-through (in_mat aa=bb=1, ab=ba=0, rest 1.0) at generation time.

#![allow(dead_code)]

/// Merged production FX program ({len(words)} halfwords = {len(words) // 2} words).
pub const SEG1458_FX_MICROCODE: [u16; {len(words)}] = [
{fmt(words)}
];

/// CRC32-IEEE over the little-endian halfword stream (manifest entry law).
pub const SEG1458_FX_CRC32: u32 = 0x{crc:08X};

/// Halfword count (manifest `word_len`).
pub const SEG1458_FX_LEN: usize = {len(words)};

/// Vendor FX-lane BASE program (stock seg 42, chan 5): the production
/// layout places it at adrs 32 = u32 word 16 (the 0x310 adrs-field
/// law; V33 certified the publish). {len(seg42)} halfwords.
pub const SEG42_MICROCODE: [u16; {len(seg42)}] = [
{fmt(seg42)}
];

/// WET slot body (stock seg 1458, chan 5): production slot adrs
/// 0xA000 = u32 word 0x5000 (beyond the harness PRG guard; raw MMIO
/// publish law, V33). {len(seg1458)} halfwords.
pub const SEG1458_SLOT_MICROCODE: [u16; {len(seg1458)}] = [
{fmt(seg1458)}
];

/// Halfword counts of the embedded vendor stack.
pub const SEG42_LEN: usize = {len(seg42)};
pub const SEG1458_SLOT_LEN: usize = {len(seg1458)};

/// Vendor DSPM master / scheduler body (stock seg 3, chan 6, adrs 0):
/// the V34 lane-6 boot-page recipe program. {len(seg3)} halfwords.
pub const SEG3_MICROCODE: [u16; {len(seg3)}] = [
{fmt(seg3)}
];

/// Halfword count of seg 3.
pub const SEG3_LEN: usize = {len(seg3)};

/// Vendor registry replay (mc-107-capture verbatim, multi-FX-ON
/// live state): CLUSTER @0x610A27A0 ({len(cluster)} words).
pub const CLUSTER_ADRS: usize = 0x610A_27A0;
pub const CLUSTER_WORDS: [u32; {len(cluster)}] = [
{fmt(cluster)}
];

/// SLOTREC @0x610A2DB4 ({len(slotrec)} words).
pub const SLOTREC_ADRS: usize = 0x610A_2DB4;
pub const SLOTREC_WORDS: [u32; {len(slotrec)}] = [
{fmt(slotrec)}
];

/// OBJTBL @0x2009F62C ({len(objt)} words).
pub const OBJT_ADRS: usize = 0x2009_F62C;
pub const OBJT_WORDS: [u32; {len(objt)}] = [
{fmt(objt)}
];

/// Core0 kernel-shadow words (ground_truth_notes capture):
/// engine pointers / sys-flag mirror / DspList state cells.
pub const KSHDW_WORDS: [(usize, u32); {len(KSHDW)}] = [
{chr(10).join(f"    (0x{a:08X}, 0x{v:08X})," for a, v in KSHDW)}
];

/// v5 vendor SDRAM workspace slices (verbatim from mc-101-re
/// sdram1.bin): vma/words pairs replayed before seg 3 runs.
{chr(10).join(f"pub const VSLICE_{i}: [u32; {len(ws)}] = [\n{fmt(ws)}\n];" for i, (vma, ws) in enumerate(slices))}

pub const VENDOR_SLICES: [(usize, &[u32]); {len(slices)}] = [
{chr(10).join(f"    (0x{vma:08X}, &VSLICE_{i})," for i, (vma, ws) in enumerate(slices))}
];

/// v5.2 vendor program bodies as u32 words (staged to SDRAM for
/// DSP_listed_memcpy service): seg 42 ({len(prog42)} words),
/// seg 1458 ({len(prog1458)} words).
pub const PROG42_WORDS: [u32; {len(prog42)}] = [
{fmt(prog42)}
];

pub const PROG1458_WORDS: [u32; {len(prog1458)}] = [
{fmt(prog1458)}
];

/// v7.5 Phase-1b: vendor 1458 body with the `cond 0,15,8`
/// output-store bundle neutralized to unconditional stores
/// (harness V37 law, length 1:1) = the normalized vendor image
/// for the vendor-vs-eDSL straddle compare (VR04).
pub const PROG1458_NEUT_WORDS: [u32; {len(prog1458n)}] = [
{fmt(prog1458n)}
];
"""
    with open(OUT_RS, "w") as f:
        f.write(src)
    print(f"wrote {OUT_RS}: {len(words)} halfwords, crc 0x{crc:08X}, "
          f"{len(slots)} poked slots seeded")
    poked_names = sorted(names)
    print("poked:", poked_names[:8], "..." if len(poked_names) > 8 else "")
    return 0


if __name__ == "__main__":
    sys.exit(main())

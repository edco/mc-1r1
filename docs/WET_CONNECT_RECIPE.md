# seg 1458 wet-connect — Phase-1 static findings + go/no-go memo (2026-12-17)

Worker package: close the wet-outlet leg (Rule 11 gate). Phase 1 = static only
(no rig touched). Authority: Ghidra program `App1_Main_decrypted.bin`
(project `MC101_sys_v182`) + vendor extracts. reveng repo untouched.

## 1. Where the vendor delay programs live (image + header + tapreq sequence)

- **Tapreq programs = ids 807–825** in `sdram1.bin` (`programs.json`): 19
  programs, 563 words, **chan 4**, slot load word-addr `adrs=0x4020` (NOT 0x0),
  consecutive packet at VAs `0x611CA3C8..0x611CF604` (stride 0x468 B). Raw
  halfwords, same load convention as `load_stock_segment` (no header).
- Native tapreq pair (verified disasm of id 807):
  `tapreq_h4 r2, 0` = `1d04 4050 2a80 000f` (base/amount `h4` from r2) and
  `tapreq r3, 0` = `0c02 3a90`, with `hset h5, #k` (`1d04 4050 …` pool).
  **Window cells: writes `400a`/`400b`; results `400c..4011`** (6 taps).
  Inputs `2030/2031`, outputs `2032/2033`, knobs `c1f4..c206`.
- **MC-101 has no master-B `0x0` set-12 program** (programs.json chan 6: 1
  record). The MC-101 delay ecosystem = chan 4 (875 delay-user recs) + chan 5
  (14, incl. 1456/1457/1458/1567).
- **seg 1458 contains no tapreq/hset**: its 86 bank-2 refs are 44 fixed cells
  `4014..4069` (each exactly once) in `st [4014]/ld [4018]` (+4) pairs → it is
  a **window consumer**: data only flows if the bank-2 window shifts
  (law 9/17 pairing). Wet outlet: `st r0,[200a] | st r4,[200b]`.

## 2. Host-slot answer (Vol. VI ch.7 open question, closed for MC-101)

Vendor drivers in idm1 (Core1 engine, composite VA = fileoff + 0x010FFFE0):

- **`SetExeMode @0x0112D9BC`** (writes `+0x310[chan]` via table
  `g_adExeModePtrTab1FC @0x011381FC`, DSP0..5 then DSPM):
  `word = refType<<28 | mode<<24 | (addr & 0x1FFFE)`; gates: chan>6, **mode>2**,
  **mode==2 && chan∈{4,5} → assert 0x5CE** (hardware law: "DSP4/5 may not use
  bank 2", Vol. II ch.6 +0x310 row), `addr & 0xffff0001 != 0`, refType>8.
- **`SetDspFlag @0x0112C30A`** (`+0x318[chan]`): `flag & 0x7F | refType<<28`.
- Live `+0x310` reads of `0xF000_0000` = the mc1r1 **slot-busy nibble**
  readback (`STATUS_BUSY_MASK`), i.e. live state = mode 0, addr 0 =
  **no window connect on any slot** at mc1r1 boots (law 19, now code-proven).
- **Answer: yes, non-`0x0` host slots serve tapreq.** mode-2 connect is legal
  on chan {0,1,2,3,6}; S8 uses master slot `0xF7DC`; MC-101 loads its effect
  programs at slot word `0x4020`. Master (DSPM, harness chan 6) accepts
  mode-2 (doc: DSPM DSPEnable `0x3200_0000` = refType3|mode2). **M1
  (2026-12-17 rig run) proved it on our rig**: chan-6 program under
  `+0x310 = 0x32000144` → tap `0x4018` carried the `0x4014` write = the
  master bank-2 window shifts +4 (law-17 pairing live).
- 1458's own slot (chan 5) can NEVER connect the window (gate `0x5CE`) → the
  wet window must be served by a **chan-6 (master) slot program**; that is the
  documented "OS effect on master B / slave's counter" bank-2 pairing
  (Vol. II ch.6 bank table, row 2).

## 3. MC-101's own DT2 service (the streamer state, code-found)

idm1 `0x0112D868` (lane A) / `0x0112D8E4` (lane B) / loopers `0x0112D8FC`,
`0x0112D950` — args `(laneSel, wordAddr, count, dstBuf)`; per word:

1. `sys 0x4110_0040 = wordAddr` (A) / `0x4110_0050` (B),
2. kick `sys 0x4110_0044 = 0xA000_0000` (A) / `0x4110_0054` (B), spin while
   bit31 set (busy) — these are the sys words the probes already read
   (`0x48/0x58` neighbors, FC5/FF1 idle),
3. result = **float at `0x4115_8000`** (A) / **`0x4115_8010`** (B).

`0x4115_8000` is the S8 DT2 window constant (Vol. VI §3.3) — present and used
on MC-101; the ARM can read DT2 results **without any DSP cooperation**.

## 4. Connect recipe the engine must program (values, engine-owned)

For a chan-6 (master) tapreq slot (harness `dspload(6)/dsprun(6,keep)` proven
functional + restorable in M1/M2):

- program: §9.1-style free-run with base instruction at **word 324** and the
  **MC-101 native cells**: ring write `st [400b]`, results **`400c..4011`**
  (M1–M3 used the S8 cells `4300/4301` — that is why M2/M3 read zeros);
- `0x4110_2310 = 0x32000144` (refType 3 | mode 2 | addr 324 = ring-entry word
  address of the base instruction; `addr & 0x7FFE`);
- `0x4110_2318 = (mask & ~(1<<t)) | (1<<t) | refType<<28` (≤ 0x7F, refType ≤ 8);
- `sys 0x4110_0004` slot bit on (live: 0x08 = slot 3 only);
- detectors: (a) P9 tap map (non-zero at tap offsets, law-18 phase; ≥3 runs,
  M4 discipline), (b) ARM float read `0x4115_8000`/`0x4115_8010` after kick
  `sys+0x40/0x44` (MC-101-native DT2 result — never raw-WMEM peek).

## 5. Go/no-go memo

**GO (recommend), Phase-2 scope = chan-6 slot program + mode-2 connect + P9
detector + DT2 float reads.** All levers are now code-verified on MC-101 and
M1 already showed the master window shifting +4 under exactly this connect.
The probe must use the native result cells (`400c..4011`), not the S8 cells.

Risks + mitigations (rig-safety, campaign discipline unchanged):
- engine reclaims `+0x310/+0x318/sys+0x04` (M4): snapshot all + restore exact
  + post-verify every run; chan-6 parked `[0x0A02,0xFF70]`;
- master 0x0 / raw WMEM untouched (no `0x4130_0000` peeks; loads via
  `dspload(6)` only);
- recovery path = console `reboot` + 12 s reconnect (P11 precedent), rehearsed;
- k845 Control A/B BIT-EXACT gate each session; non-vacuity gate never relaxed;
- non-0x0 host preferred = harness chan-6 slot base load (M1/M2 path) — no
  writes to master address 0x0.

Blocked-for: seg 1458 wet A/B stays vacuous until Phase-2 energize; cert
stays dry-leg CONDITIONAL (Rule 11).

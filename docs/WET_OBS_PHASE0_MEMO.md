# WET-OBS Phase 0 — source-audit interface map + go/no-go memo (2026-12-17, Worker)

Scope: mc1r1 (`mc-1r1/`) + mc-101-boot source audit ONLY. **No rig contact.**
Engine identity per BOOT.md §1 / ruling 17c: the live Core1 engine is mc1r1
(our firmware). `idm1`/App1/sdram1 = RE reference images = the SPEC.
reveng untouched (HEAD `64270b7`, clean). mc-1r1 baseline `3fb0d28` (HEAD
`3719297`), mc-101-boot `6b94139` (clean, audited: touches NO BMC DSP
registers — pure loader).

## 1. The scheduler interface map (file:line, every writer/reader)

### `+0x310` (per-slot run/connect word, 7 slots `0x4110_{4..9,2}310`)
Writers in our source (all in the Core1 IPC command loop = "the scheduler";
the loop body `core1/src/main.rs:276-919` runs each 1 ms SysTick wake):
| site | write |
| :-- | :-- |
| `core1/src/audio_poc.rs:190-200` | cold boot: halt all 7 (`0x2000_0000`) |
| `core1/src/audio_poc.rs:244,272` | DSP4 halt, then standalone run `0x3000_0000` |
| `core1/src/main.rs:346-348,358,363,381` | `DspProbe` handler: DSP4 (`0x4110_8310`) halt→run→halt→run |
| `core1/src/main.rs:404` | `DspLoad`: halt `hw.ctl_run` |
| `core1/src/main.rs:452-459,479,509` | `DspRun`: run/halt per `samples`/`keep` |
| `core1/src/main.rs:587` | `DspCapture`: run `0x3000_0000` |
| `core1/src/dsp_runtime.rs:62-69` | `set_chan_run` — only callers are `dsp_manifest.rs:29,55`; loader **not wired** (`main.rs:19` declares the module, no call site) = gap |

No writer ever emits the vendor connect form (`refType<<28|mode<<24|addr`):
mc1r1 writes only mode-2-halt `0x2000_0000` / mode-3-standalone `0x3000_0000`.
**The mode-2 bank-2 connect is the confirmed GAP** (ruling 17c consequence 2).

### `+0x318` (per-slot task mask)
**ZERO writers in mc1r1 and mc-101-boot** (whole-tree grep; the only hit
`dsp-model/kernels/seg0042.rs:7147` is a stock-disasm fixture, not firmware).
The vendor twins (SPEC, WET_CONNECT_RECIPE §2): `SetDspFlag 0x0112C30A`
(`flag & 0x7F | refType<<28`), `KernDataXfer` tail `0x01121F2C`
(`(mask & ~(1<<task)) | (1<<task) | prio<<28`). mc1r1 implements neither.

### `sys+0x04` (`0x4110_0004`)
| site | write |
| :-- | :-- |
| `audio_poc.rs:139-140` | cold-boot seed `0x2400_0000` |
| `audio_poc.rs:161-162,183-184` | `|= 0x0200_0000`, `|= 0x0100_0000` (Core1DevRegSetup replication) |
| `audio_poc.rs:238-239` | `|= 0x7FFF` (all slot clocks) → final `0x2700_7FFF` |
| `main.rs:403` | `DspLoad` re-asserts `0x2700_7FFF` |
| `main.rs:586` | `DspCapture` re-asserts `0x2700_7FFF` |

Vendor twin: `DspFlagOrStore 0x0112C2F6` mirrors SRAM `g_dwDspFlagWordBA0` →
`0x4110_0004` — the constant exists (`shared/src/sram.rs:111-113`
`DSP_FLAG_WORD`) with **zero users** = mirror not implemented.

### Readers
`tools/probe_wet_fingerprint.py:54-59` (`task_masks`), `tools/probe_wet_m5_energize.py:52-63`
(snapshot) `:66-89` (`restore_all` — STRICT on the static `+0x310` set, informational
drift on `+0x318`/`sys+0x04`), `shared/src/protocol.rs:77-82` +
`shared/src/mmio/doorbell.rs:56-57` (`STATUS_BUSY_MASK 0xF000_0000`).

### The M4 "reclamation within ms" — named code path
Every host capture command (`dspload`/`dsprun`/`dspcapture` = the entire
harness per `capture_run`) re-issues the owner writes `main.rs:403-404` /
`:586-587` / `:452-509`. An external poke to `+0x310`/`sys+0x04` therefore
dies within one command round-trip (ms). **No idle-path writer exists**:
the idle loop writes only IPC windows + doorbell cells (`main.rs:278-280`)
+ heartbeat; the 1 ms tick (`voice_mgr.rs:65`, `fx_engine.rs:25` →
`partial_ctl.rs:81-93`) writes **only DPC values**.

### Mask semantics (settled by code)
mc1r1 writes only `0x2700_7FFF` to `sys+0x04` (boot + every load/capture),
yet live reads **never** show `0x2700_7FFF` — they show 7-bit patterns
(`0x04/0x08/0x1D/0x47/0x5F`), and `+0x310` reads show `0xF000_0000`
(the busy nibble, `STATUS_BUSY_MASK`). **These registers are
write-request / read-live-state**: the readback is the BMC hardware slot
scheduler's servicing state. The "mask self-walk" `0x4F→0x80→0x2B→0x04`
is therefore NOT a Rust code path (grepped: none writes it) — it is the
hardware scheduler's servicing-state readback after the arming events below.

## 2. Arrival of the effect-tasking state — the triggering condition

The energized state (mask `0x04` = slot 2 = task2/DCO1 servicing + live P9
window content) arrived after the energize-campaign probes **armed the task
bits**: `tools/probe_wet_w2_task.py:77-79` (master `+0x318` and DSP5 `+0x318`
:= `(x & 0xF000_00FF) | 0x7F | (7<<28)`, `sys+0x04 |= 0x7F`) and
`tools/probe_wet_connect.py` E6 (bit 5 + prio 7 into `0x4110_9318` + sys
slot-5 bit). The probes' exact-restore pokes (w2:86-88) did not un-arm:
`+0x318` hardware arming is **latched** (W2 post-read, w2:91-92 "OS rewrites
expected"; morning revival with zero pokes = the arm survived the session —
only a BMC soft reset `0x4110_000C` (P11 path) clears it).

**Arrival condition (code-stated):** task bit armed in master `+0x318` + a
resident master-slot program (base word = connect addr, e.g. 324 / slot
0x4020) + master clocked (`sys+0x04` slot bit, re-asserted by every
`DspLoad`/`DspCapture`). The walk 0x4F→…→0x04 = slot-service aging in the
hardware readback, settling at slot 2. Wet capture at mask `0x04` = slot-2
streamer live.

## 3. Decay — candidates, code paths, predicted observable signatures

**Rank 1a — chan-6 park (ours):** `probe_wet_fingerprint.py:146` (the
`finally` runs the park on **every** fingerprint run),
`probe_wet_m5_energize.py:99,188`, `probe_wet_connect.py:174,219,348`,
`probe_wet_m4_bisect.py:70`, `probe_wet_w1_sendreturn.py:85`,
`probe_wet_w2_task.py:94`, `probe_wet_gain.py:179`.
Code effect = `C0Cmd::DspLoad` handler `main.rs:390-439`: `:403` sys+0x04 ←
`0x2700_7FFF`; `:404` **master halt** (`0x4110_2310 ← 0x2000_0000`);
`:406` `init_dsp_chan_maps(6)` (page-map/ctl20 reset); `:411-427` **PRG RAM
overwrite from word 0 + NOP fill of the entire 16,384-u32 slot** — destroys
any streamer program at word 324 and at slot 0x4020. Writer stopped + host
halted.
Predicted signature (gradual): master PRG word-324 readback = NOP
`0x0001_0001`; taps drain over window depth (≤ +85 samples, law 17) →
P9 `live→static` (store-forward `+0` survives, law 9); wet IIR → 0/0 within
frames (law 11 flush floor); **mask stays `0x04`** (hardware arm untouched);
DT2 floats → 0.0. This is exactly the observed decay chain.

**Rank 1b — DT-cell zeroing (ours, every capture):**
`dsp_silicon_harness.py:295-345` `zero_dt_cells_on_dsp`, called by EVERY
`capture_run` (`:833`); the bank-2 clear is armed by
`extract_delay_cells(A) | extract_delay_cells(B)` (`:1121`) — stock 1458
references bank-2 (`4014..4069`) so the clear program (`:334-336`,
`DELAY_CLEAR_CELLS = 0x200` at `:182`, cells `4000..41FF`) runs on chan 5
via `dspload`(`main.rs:403-406`)+`dsprun(4)`. The fingerprint P9 probe
clears `4000..4069` itself (`probe_wet_fingerprint.py:102`).
Predicted signature (immediate): consumed-window contents = exactly 0
after each capture; phase-replay family collapses to zero-initial-state
trajectories; mask + master PRG untouched.
(Rank 2 — scheduler idle-path: **no code candidate** (§1); predicted
observable if it existed = decay continues with all hygiene deferred + BMC
task-register writes while idle; none exist in source.)

**Decisive experiment (Phase 1):** Batch A (hygiene on) must reproduce the
decay; Batch B (chan-6 park + DT-cell/bank-2 zeroing DEFERRED, logged,
restored after) — if decay stops ⇒ hygiene-inflicted, named code paths above;
if decay continues ⇒ rank-2 (hardware slot-arm aging) → report, no harness patch.

## 4. Chan-4 slot-program loader/task path + minimal firmware diff

Existing path: `tools/dsp_silicon_harness.py:675-697` (`dspload`) →
`core0/src/console.rs:~880-943` → `C0Cmd::DspLoad`
(`shared/src/ipc_msg.rs:164-168`, opcode `0x0027`, decode `:650`) →
`main.rs:390-439` — **word-0 only + NOP-fills the whole slot** (destroys
slot offsets like `0x4020`); no mode/refType/task support.
The offset loader already exists, unit-tested, **unwired**:
`core1/src/dsp_manifest.rs:20-60` `load_and_verify` (`word_offset` per
`shared/src/dsp_prog.rs:61-96`; halts, loads at offset, readback-verifies,
tasks via `set_chan_run`). Free IPC opcodes: `0x002A/0x002B`.

Proposed minimal diff (Phase 2, **gated on Manager GO**):
1. `shared/src/ipc_msg.rs`: `C0Cmd::DspSlotCtl { chan, reg_off, word }`
   (`0x002A`) + `C0Cmd::DspSlotLoad { chan, word_off, prog_words }`
   (`0x002B`), encode/decode.
2. `core1/src/main.rs` handlers **inside the IPC loop** (the register owner
   writes — pokes become structurally unnecessary):
   - `DspSlotCtl`: validate per the idm1 SPEC — `reg_off ∈ {0x310,0x318}`;
     `+0x310`: `refType = w>>28 ≤ 8`, `mode = (w>>24)&0xF ∈ {0,2,3}`,
     **mode 2 on chan 4/5 → reject** (assert-0x5CE law; chan 6 = DSPM legal),
     `addr = w & 0x1FFFE`, `addr` even; `+0x318`: `refType ≤ 8`,
     `flag ≤ 0x7F`. Then `reg_write(hw.ctl_base + reg_off, w)` + `dsb`.
   - `DspSlotLoad`: route through `dsp_manifest::load_and_verify` —
     word-offset write, readback verify, **no NOP fill, no
     `init_dsp_chan_maps`, word 0 untouched**, leave halted.
3. `core0/src/console.rs`: `dspslotctl <chan> <off> <word>` +
   `dspload … --off N` parsers.
4. Host energize (new tool `probe_wet_energize_v2.py`): snapshot+rehearsal →
   `DspSlotLoad(6, 324, native-tapreq image)` (id-807 encodings `1d04 4050
   … / 0c02 3a90`, native cells `400a/400b → 400c..4011`) →
   `DspSlotCtl(6, 0x310, 0x3200_0144)` → `DspSlotCtl(6, 0x318,
   (mask & ~(1<<t)) | (1<<t) | 3<<28)` → `dsprun(6, 0, keep)`;
   detectors = P9 tap map **live** + `4014→4018` pairing + ARM DT2 float
   `0x4115_8000` non-zero, **stable ≥3 runs** (M4 discipline); then
   park + `restore_all` + k845 Control A/B after every mutation.

## 5. Risks + restore plan

- `+0x310` is the mutation surface: restore = write `0x2000_0000` + park
  end-marker `[0x0A02,0xFF70]` + `restore_all` with STRICT static-set
  post-verify (path proven 14/14 CLEAN, Phase-3 record).
- Master-safety: word 0 never written (offset loader); no raw-WMEM peeks;
  `0x424C_405C/4060` power latches untouched.
- Recovery: console `reboot` + 12 s reconnect (P11 precedent), rehearsed via
  `M5.rehearse` (Gate 1) before the first mutation; BMC soft reset
  (`0x4110_000C`) clears latched hardware task arms (last resort).
- k845 Control A/B BIT-EXACT after every mutation; cannot re-establish →
  reboot, halt, report.
- Hardware arm state persists across software restores — record it in every
  fingerprint; it is the revival mechanism (no power-cycle), not a defect.
- If Phase 1 classifies decay as hygiene-inflicted: the conditionalization
  patch touches harness **zero logic** = Hard-Rule-7 oracle gate → ships in
  its own commit with k845 Control-A/B through the modified harness
  (same commit), opt-in flag, flag-off path byte-identical
  (`--defuse-ring` precedent shape).
- Firmware edits (Phase 2) land in **mc1r1 only**; mc-101-boot untouched;
  reveng stays `64270b7`, zero edits.

## 6. Verdict: **GO**

The energize gap is a named, bounded absence in our own scheduler (mode-2
connect write, `+0x318` task-bit API, offset loader wiring) — all three
have code-verified vendor semantics as spec and host-proven precedent (M1).
The decay is code-attributable to our hygiene (R1a/R1b above) with a
pre-registered discriminator; harness-side pokes are confirmed dead by the
reclamation map (§1). Phase 1 proceeds (rig, low risk); Phase 2 awaits
Manager GO on this memo.

## 7. Phase 1 result addendum (executed 2026-12-17, `probe_wet_decay_probe.py`, 2×4 batches, logs `/tmp/opencode/wet1458_phase1/`)

Batches A (full hygiene) / C (park deferred) / D (bank-2 zero deferred,
`--no-delay-zero`) / B (both deferred), each run = the exact recorded cert
command (stock:1458 vs `stock1458_asb.json`, dc, 64 samples, defused ring).

**Safety:** dry `2008/0352/0360` 0 mismatches in all 8 captures; k845
Control A/B BIT-EXACT after every batch; fingerprint `restore_ok` 16/16;
mask `sys04=0x04` constant through all 16 fingerprints; chan-6 parked at
close. Rig left in the known-good state.

**Findings:**
1. Wet `200A/200B` = **0/0 in all 8 captures**, DT2 floats 0 everywhere:
   the streamer wet path was ALREADY fully decayed at session start.
   Deferring all hygiene does NOT re-energize it — consistent with **R1a**
   (park destroyed the master program permanently: NOP-fill covers the
   slot base AND word `0x4020`), NOT requiring R2. The pre-registered
   discriminator (decay-rate A-vs-B) is INCONCLUSIVE BY DESIGN on an
   already-decayed system.
2. **P9 detector confound (new):** with the bank-2 clear deferred, P9 read
   `live` (B2: tap `4015=11.6875`) with wet 0/0 — the non-zero taps are
   **1458's own residual window content** from the preceding capture on
   DSP5, not streamer flow. The P9 state is "window contents present",
   NOT "streamer live". The fingerprint remains valid as a Phase-3 blind
   PIN (exact-equality of the full fingerprint set); streamer liveness
   must be asserted from wet `200A/200B` non-zero + DT2 + P9 TOGETHER.
3. Under hygiene-on (A/C/D) P9 stayed `static` every run: the clear + the
   park erase everything a capture leaves behind, run over.

**Protocol amendment (Phase 1b, gated on Phase-2 energize):** run batch A
×2 (full hygiene) then batch B ×2 (deferred) **immediately after**
energize, same cert command. A decays + B stable ⇒ hygiene-inflicted
(R1a primary; conditionalization patch per §5 ships under the Rule-7
Control-A/B gate). B decays ⇒ R2 hardware slot-arm aging: report, no
harness patch. This is the decisive experiment; §3's discriminator stands
unchanged, only its execution must straddle an energized start.

**Request to Manager:** GO on Phase 2 (firmware diff §4) — Phase 1b and
Phase 3 both require an energized start, and the energize is the gated
deliverable.

## 8. Phase 2 result addendum (executed 2026-12-17 under GO; firmware `7f3d7ab`, campaign `3ddcf50`, logs `/tmp/opencode/wet1458_p2/`)

**Delivered + silicon-verified (capability = GO-complete):**
- Engine connect **HOLDS**: live `+0x310` readback `0xF000_0144` / `0xF000_2010`
  in every sample across all variants — the M4 reclamation problem is solved
  exactly as designed (owner writes in the IPC loop).
- Vendor gate law on silicon: `dspslotctl chan5 +0x310 mode2` → `st=4` reject
  (assert-0x5CE law enforced by our scheduler).
- Slot-offset load verified: image lands at `word_off/2` (word 324 readback
  `0x1D064022`), **word 0 untouched**, no NOP fill, readback-verify `st=0`.
- k845 Control A/B **BIT-EXACT at every single gate** (pre, post-flash, after
  every variant, after V6/V7). Master never lost; rig parked + restored.

**Energize outcome: NO-GO across all levers this session (7 variants):**
V1/V3 (tapreq task image @word 324, task bit 2 / all bits), V2 (vendor slot
0x4020 + connect @0x2010), V4/V5 (resident **vendor master id-3** — MC-101's
only chan-6 program, `stock:3`, 19,523 hw at word 0 — via the standard loader),
V6 (+ DSP5 E6 bit-5 arm engine-path + W1 send-hammer + 60 s monitor),
V7 (+ E5 set-12 knobs C001=1.0/C002=0.5/C004=0.5 on DSP4+5 + 64 re-arm waves
over 140 s). Detectors: P9 static, DT2 zero, `4014->4018` never carries.

**Decisive new finding (scheduler dynamics identified):** parked mc1r1
master-halted => `sys04 = 0x6D` **perfectly stable** (50 ms x 100 and 2 s x 30
samples, zero movement). The moment the master slot RUNS (park-loop in V1,
id-3 in V4-V7), `sys04`/`+0x318` rotate at audio-scan rate (V7: every 2 s
sample differs). The scheduler servicing is **master-program-driven**: id-3 IS
the slot scheduler; `+0x318` = its live servicing state (this is the true
mechanism behind the morning "mask walk/drift", and why pokes never bind: the
master program rewrites its own mask every scan).
Consequence: connect+arms+knobs+hammer on top of an unregistered id-3 rotates
default tasks — it never services OUR tapreq/effect tasks because the Core1 OS
(idm1) registered the program/task tables via the **doorbell/KernDataXfer
protocol** (0x01121F2C tail, 0x0112C2F6/30A, 0x0112D9BC), which mc1r1 does not
implement (`dsp_manifest` loader is unwired; `doorbell.rs` covers only the
`+0x23xx` window). The morning wet-live regime was the latched arm state with
the master HALTED (quasi-static mask, minute-scale aging) — that exact
combination is NOT reproducible post-power-cycle (law 19: boots leave it
static) and no lever combination tried reproduces its observable.

**Proposed Phase 2b (scope decision for Manager):** implement in mc1r1 the
Core1<->master-B task-registration protocol per the idm1 SPEC —
KernDataXfer-style registration of (a) the effect/tapreq program (slot
0x4020) and (b) the consumer slot — plus the `g_dwDspFlagWordBA0` mirror
(`DSP_FLAG_WORD` already defined, unused, `shared/src/sram.rs:111`). Bounded,
named, code-spec'd; bigger than the §4 diff; all safety laws unchanged.
Phase 1b / Phase 3 stay gated on a stable energize.

## 9. Phase-2b result addendum (executed 2026-12-17 under Manager GO; logs `/tmp/opencode/wet1458_p2/v8.json`)

**Gate scope implemented + silicon-verified (all three levers):**
1. **Effect program at `0x4020` ALONGSIDE the master** — the V4–V7 gap: the
   id-3 `dspload` NOP-fills the slot, erasing `0x4020`. V8 loads id-3 first,
   then the tapreq task image at `word_off=0x4020` (offset path: word 0 =
   id-3 head `0x0A02FF75` intact, task word `0x0A038E50` readback, no NOP
   fill, `st=0`).
2. **Consumer slot** — DSP5 `+0x318` = `7<<28 | (flags | bit5)` via
   `dspslotctl` (engine path, `st=0`).
3. **Flag-word mirror** — new `dspslotctl 6 004` (DspFlagOrStore
   `0x0112C2F6`): firmware gate = chan 6 + upper field `0x2700`, writes
   `g_dwDspFlagWordBA0` (`0x2008_5BA0` = `0x27000004` readback) then
   `0x4110_0004`. Silicon fact: the `0x4110_0004` readback is republished by
   the scan engine (vendor-identical — the register binds at scan
   boundaries), so V8 re-asserts it every wave.

**Acceptance (liveness triple, master run-resident): NO-GO — with a decisive
state change.** V8 (id-3 running + task image @`0x4020` + connect `0x3200_2010`
holding at `0xF000_2010` + mask `7<<28|0x04` + flag `0x2700_0004` + E5 knobs
+ W1 hammer, 24 re-arm waves): `sys04 = 0x6D`, `+0x318 = 0x6D` on ALL lanes,
**stone-stable for the entire run** — the QUIESCENT scheduler state (boot
idle), where V4–V7 (NOP-filled `0x4020`) rotated at audio rate. The scan
engine is neither servicing nor rotating: it is **waiting for registration
packets** (KernDataXfer task-table entries), not for code placement. Raw
programs + register arms do not populate the table.
Conclusion: the remaining gap is the **KernDataXfer payload protocol**
(idm1 `0x01121F2C` family: the packet framing/handshake that writes task
descriptors into id-3's table) — RE of the packet format + doorbell data
path in mc1r1 is the named next scope (Phase 2c). The quiescent state is
itself evidence: the scan engine consumed our slot content and entered its
wait-for-registration loop.
Wet leg stays OPEN; queue BLOCKED; Phase 1b/3 stay gated. k845 Control A/B
BIT-EXACT at every gate (pre, post-flash, post-V8); rig parked + restored.

## 10. Phase-2c result addendum (2026-12-17 under GO + fence; spec `docs/WET_TASKREG_SPEC.md`)

**Fence respected:** targeted family entries only (`0x01121F2C` family +
`0x0112FE62/FF02` payload builders + census names); no general vendor-OS
decompilation; `KernelCtlMailboxCmdVen 0x01130CA9` body NOT read (named in
census only, cited as the boundary).

**Verdict: the registration protocol is DIRECT-WRITE, no packet wire.**
Full entry map, 16-byte segment-descriptor payload format, staging SRAM
layout (`g_dwDspListCtlB90/B94/B98`, `g_dwDspFlagWordBA0`,
`g_abDspProgBusyWdBB0` = our `sram.rs` constants), obj layout
(`obj[+4]`=slot, `obj[+0x30]`=live mask) — spec'd in `WET_TASKREG_SPEC.md`.
mc1r1 already implements every write of the protocol (dspslotctl
310/318/004, dspload full/offset, poke), silicon-measured.

**Scheduler service model (new silicon facts):** ctl block idles at `0x46`
every cell (halt `+0x140=0xF0000000`, `+0x31C=0x00011102`); fresh id-3
run-resident = `0x46` STONE-stable (12x0.5s) = idle-WAIT, not rotation —
V4-V7 rotation was knob/hammer/arm-driven; scan engine walks the slot-table
at word `0x2010` (overwrite with code froze it: V8 `0x6D`). Service needs
**live tapreq from a registered consumer task**; standalone consumer runs +
arms + knobs + hammer (V7) do not produce it.

**One `[open]`, at the fence boundary:** the vendor Core1-OS write-sequence
that leaves a latched, serviceable tapreq pair (the morning regime) is
dispatched through `KernelCtlMailboxCmdVen` mailbox bodies (vtbl, no static
xrefs) — reading them = general vendor-OS decompilation = FORBIDDEN scope.
Per the gate hierarchy this is the **fallback trigger: ground-truth capture
on stock-chain boot** (our mc-101-boot hook as logger; boot-mode switching
needs its own safety plan). Requesting fallback GO.
Acceptance (liveness triple) NOT met this session; Phase 1b straddle stays
gated; wet leg OPEN, queue BLOCKED. Rig parked; trees clean.

## 11. Phase-2c.5 result addendum (2026-12-17 under GO; xref-graph scope, fence respected)

**Xref-graph findings (bounded: callers of named callees only):**
- `SetExeMode` has exactly one caller site cluster: Core1-side
  `thunk_FUN_0112d9bc` (veneer at `0x6107D4C2`), 3 call sites in
  `FUN_61025D94` = OS bootstrap: builds **19 slot-objects** (`DAT_2009F62C`,
  stride 0x14: vtbl `PTR_LAB_0113191C`, +4 obj, +C task-bits byte, +10 slot
  record `&DAT_610A2DB4+i*0x48`) + 12+2 engine objects; ctor `0x0112EA0A`
  zeroes `obj[+0xc]`.
- `SetDspFlag`/`DspFlagOrStore` callers = the vtbl veneers (census names:
  `DspFlagOrStoreVen 0x0112EA11`, `DspFlagBitStore 0x0112EA51`):
  `DspFlagBitStore` = SetTaskBit: `obj[+0xc] |= / &=~ 1<<task` then
  `SetDspFlag(chan, mask, PRIO 2 ON / 8 OFF)` — **vendor enablement prio = 2**
  (V6-V8 used 7).
- `DspFlagOrStore` callers: `FUN_61001EE8` + boot-init `FUN_6103238C`
  (Core1 boot: flag bits `0x0400_0000`, `0x0200_0000`, `0x0100_0000` written
  AFTER a counter-sync + `[cfg+0xc]=0x80000000` wait-clear handshakes;
  8-byte slot-config table entries `[cfg+0x100..0x178]`; tap/delay-table
  downloads to `0x4115_2000+` (225 + 0x1C0 u16<<16 entries); 7x2x4 per-DSP
  data copies; `[X+0x280]=0x40_0000`).
- `KernDataXfer_tail`/`ChangeDspMemoryAdrs`: no static xrefs (TBB/vtbl
  dispatch only) — graph dead-ends at the dispatch boundary (fence).

**Write-sequence spec (final):** obj ctor -> program placement (busy-guarded
prog-write family) -> SetExeMode connect -> DspFlagBitStore(task, ON, prio2);
flag boot bits 0x0700_0000 at boot; effect = chan4 task 3 (slot `0x4020`).

**V9 (vendor-faithful: effect id807 563 hw at chan4 word 0x2010 `st=0`,
consumer stock:1458 run-keep, arms prio2 task2/3/5, flag 0x2700_0704,
connect 0x3200_2010, knobs+hammer, 24 waves): NO-GO.** Decisive: the LIVE
readback state ignores every write — `sys04 = 0x46`, all `+0x318 = 0x46`
stone-stable for 24 waves (connect `+0x310` is the lone exception:
`F000_2010` holds). All arms ack `st=0`; the engine's ack reads its own
shadow. The mask/connect/task path mc1r1 owns is NOT the state the vendor
scan engine services from; the scan engine's live state is established by
the vendor Core1-OS boot bring-up (handshakes + slot-obj tables at
`0x2009F62C` + `0x610A2DB4`) that mc1r1 replaced with its own scheduler.

**DECLARED DEAD-END (per gate = fallback trigger):** the missing capability
is not a write-sequence reachable by static xrefs — it is the vendor
Core1-OS boot bring-up of the scan engine, an OS bootstrap body = OUT of the
refined fence. **Ground-truth capture on a stock-chain boot (mc-107
platform, MC1P symbolic patches at `KernelCtlMailboxCmdVen`/`SetExeMode`/
`ChangeDspMemoryAdrs`, per GO) is the requested next step; gates: mc1r1
restore path rehearsed BEFORE first patch, power-latch law untouched, k845
Control A/B after boot-back = boot-back gate, capture scope = mailbox
dispatch + direct protocol writes during real DELAY/effect tasking.**
k845 BIT-EXACT pre + post-V9; rig parked + restored; trees clean.

## 12. Phase-2c.6 result addendum (2026-12-17 under GO; firmware + V10)

**Extraction (the two named bootstrap bodies + layout) — COMPLETE, unambiguous
(trigger (a) NOT fired):** boot-init `FUN_6103238C` tail = halt all 7 slots
(`[lane_base]+0x310 = 0x2000_0000`) + per-lane bring-up `FUN_6103293E(0..6)`;
pointer tables `DAT_01138714` = lane blocks `0x4110_{4,5,6,7,8,9,2}000`,
`DAT_01138730` = secondary `+0x1000` (exact literal decode; the earlier
boot-literal reads were string-region artifacts — noted and corrected).
`FUN_6103293E(chan)`: 16 config words `0x8000_0000 | k<<12` at
`block+0x00..0x3C` (unrolled pair loop i,i+1 = linear), `block+0x40 =
0x2000_0000`; chan<6: 12 words `0x8000_0000 | k<<10` at `block+0x1000..
+0x102C`, `+0x1040 = 0x2000_0000`. Semantic: the vendor's scheduler-window
page map — identical pattern to mc1r1's `audio_poc::init_dsp_chan_maps`
page maps at `+0x100/+0x200`, written at the `+0x00`/`+0x1000` scheduler
windows. Slot-record layout (72B, `0x610A2DB4+i*0x48`) = RAM runtime
structures (no flash template); slot objs = vtbl-dispatched (census:
`DspObjField8GetVen` etc.) — not needed for the write sequence.

**mc1r1 implementation (owner-side, gate laws unchanged):**
`C0Cmd::DspBringup { chan }` opcode `0x002B` (encode/decode + roundtrip
tests), console `dspbringup <chan 0..6>` (parser + 5 tests), core0
forwarder, core1 arm writing the vendor patterns (`bringup_main_words`/
`bringup_sec_words` in `dspprobe.rs`, unit-tested), harness `dspbringup()`.
Pre-flash gates: 117/117 tests, `make package`, lint green. Flashed: k845
BIT-EXACT pre + post-flash + post-V10; `dspbringup` verified `st=0` on
silicon (region is read-replicated status: reads track ticks `0x46->0x4B`).

**V10 (V9 + bringup 0..6 vendor order, before all loads/runs): NO-GO.**
Silicon STAYS INERT: `sys04`/all `+0x318 = 0x4B` stone-stable 24 waves
(tick-tracking idle constant, same class as `0x46` pre-flash), connect
holds, detector rounds static/zero. **Trigger (b) FIRED: extraction
faithful + silicon inert -> ground-truth capture is the decider.**
Requesting mc-107 fallback GO per record (MC1P v2 symbolic patches at
`KernelCtlMailboxCmdVen`/`SetExeMode`/`ChangeDspMemoryAdrs`, SDRAM
`0x60F8_0000+`, `.pat`+`firmware.ini` over the wire; gates: mc1r1 restore
path rehearsed before first patch, power-latch law untouched, k845
boot-back gate, scope = mailbox dispatch + direct writes during real
DELAY/effect tasking).
Wet leg OPEN; queue BLOCKED; Phases 1b/3 gated; rig parked; trees clean.

# Bench session log (device probes)

Bench law: `tasks-gap/task_G8_3.md` (crash-pause, safe agenda); recovery
law `docs/BOOT.md` §7. Console: `/dev/ttyACM0` 115200. Flash = serial
`send` to the SD FAT volume (console command set `shared/src/console.rs`).

## 2026-12-09 — probe campaign session (preflight + flash)

**HEAD at session start:** `bb8ac29`. Console `/dev/ttyACM0` present.

**Preflight (1st pass) — STOP condition hit:**
- Device responsive: `ping` 4 ms; legacy register `dspprobe` healthy
  (readback echoes `REGS`).
- `ver`: `MC1R1 core0 v0.3.9 up 51653702ms …` — **no `sha` field** →
  flashed fw predates `d91c737` (sha build tags) and `b8f25bb`
  (bank readback + span guard): bank reads inert (all zeros),
  `dspprobe c1f4 9` answered OK/9 pairs (no `ERR dspprobe span`).
- Hand sanity vector `dspprobe 10 8 0902 3c01` on the old fw: **PASS**
  (r3 = 0.5+0.25 = 0.75, ieee `3f400000` raw `2c000000`).

**Flash (user-authorized 2026-12-09, `make validate-dist`-green):**
- Console `msc on` **inert on the old fw** (`ERR msc active` from a
  clean boot: the pre-b8f25bb build enumerates the CDC-only "MC-1R1
  debug" USB profile; no MSC endpoints exist). Console `reboot` clears
  stale MSC arming ("reboot to exit" law).
- Staging path used instead: serial `send <path> <len> <crc32>`
  (frame law `shared/src/console.rs`: 8-byte LE `{offset,len}`,
  chunks ≤ 4096, END `len=0xFFFFFFFF`; device CRC-verifies then saves
  to SD). Both images streamed `OK saved` CRC-clean:
  `MC1R1.C1A` 19,456 B, `MC1R1.C0A` 142,112 B → `/firmware/mc1r1/`.
- Console `reboot` → boots from SD. No power-cycle needed (boot law
  §7: power cut never required for a clean re-stage; SD read at boot).

**Stale-sha finding (device-gated, record):** first boot of the new
image reported `sha 9230e71` (an older commit) while the dist footer
tag said `git-bb8ac29`. Cause: `core0/build.rs` stamps
`MC1R1_GIT_SHA` from `git rev-parse --short HEAD` with
`rerun-if-changed=../.git/HEAD`, and git commits do **not** touch
`.git/HEAD` (they update `refs/heads/*`) → a warm cargo cache keeps a
stale baked sha. Evidence the *source* was current: span guard
`ERR dspprobe span` live, bank probes live. Fix on the bench:
`touch .git/HEAD` + `make package` + re-send C0A + reboot →
`ver` = `MC1R1 core0 v0.3.9 sha bb8ac29` (**matches HEAD, VERIFIED**).
Follow-up: build.rs should watch the real ref (or xtask stamp the
sha), and BOOT.md §10's "console sha is the authoritative readout"
carries this cache caveat.
- Dist sha256: first stage `MC1R1.C0A 6c5b1bbb…`, `MC1R1.C1A 9bd54002…`;
  restaged banner-fix `MC1R1.C0A 5942cdce…` (payload rebuild only).

**Preflight (2nd pass, new fw @ sha bb8ac29):**
- Span guard: `dspprobe c1f4 9 0001` → `ERR dspprobe span` **VERIFIED**.
- Sanity: at ~7 s uptime the first probe read r3 = 0.0 (DSP4 probe
  window not ready that early after boot — readback all zeros);
  retry at ~2 min: base echo of `REGS` clean, `0902 3c01` →
  r3 = 0.75 **PASS**. Law: give the device > ~30 s uptime (Core 1
  bring-up) before probe sessions; the campaign's sanity gate is
  probe #1 and catches the persistent case.
- Bank reads on fresh boot (no exemplar run): `c1f4`/`e930`/`a010`
  windows read `00000000` pairs — bank mode returns *cells*, cells
  are zero until a probe writes them; not a failure signal (rig
  rows measure stability, below).

**Tooling used:** `tools/probe_campaign.py --selftest` green (agenda
1,225: 924 ab-slot, 24 newton, 276 lift, 1 sanity); `tools/probe_g9_5.py`
`Mc101Probe`; host sender `/tmp/opencode/bench_send.py` (session tool).

## 2026-12-09 — step 2: G8.2 §9 rig rows (first bank reads on silicon)

Probe-context law measured (explains an early all-zero sequence):
**the first `dspprobe` after a cold boot runs `cold_boot_init`
(one-shot, `core1/src/dsp_runtime.rs:40`), which mutes the DPC4
preload cells (`audio_poc` init writes `A000..A007 = 0`)** → that
probe reads zeros; registers must be re-`poke`d after it. All early
zero readbacks reproduced exactly under this law; no transport fault.
Bench law: fire one throwaway probe post-boot before a campaign
(the campaign's per-seed `set_regs` + sanity gate self-recovers
via crash-pause in the worst case).

| row (§9) | probe | observed | status |
| :-- | :-- | :-- | :-- |
| backward-compat register probes | `dspprobe 10 8` echo/`0902 3c01`; `13 2` × 6 recorded ab classes | echo = `REGS` bit-exact; r3 = 0.75; all 6 recorded observations reproduce bit-exact (`B`, pair `3f200000/2a000000` for the `0x3CC1` pattern) | **VERIFIED** |
| first bank read bank-6 params | `dspprobe c1f4 8 <amp 0x440 exemplar>` ×2 | stable, repeatable, non-zero: all 8 cells `bce00000/87000000` (= −0.02734375) both runs | **VERIFIED** (bank-6 `ld` visibility; equal-value 8-cell window noted for the fit step) |
| first bank read bank-7 hw region | `dspprobe e930 8 <thru 0a02 8ee0>` ×2 | stable, repeatable: all cells `00000000/00000000` both runs | **VERIFIED stable**; bank-7 cells read zero on the quiet bench — semantics stay probe-derived |
| bank-5 A-window read | `dspprobe a010 4 <midside 0x446 exemplar>` ×2 | stable: all cells zero (exemplar's A-store targets `A000`, not `A010`) | **VERIFIED stable** |
| span guard | `dspprobe c1f4 9` | `ERR dspprobe span` | **VERIFIED** |
| bank-0 alias band (`read_off ≥ 0x800`) | `read_off 0x810 8` vs `0x010 8` after identical probe | **bit-identical** pairs (alias = same scratch cells) | **VERIFIED** (HYPOTHESIS resolved: 0x800-repeat normalization law holds on silicon) |
| (observation) | `read_off 0x910 4` (→ cell `0x110`, never stored) | all pairs `bd800000/90000000` (= r7 IEEE) | recorded, no claim — register-region aliasing at the 0x100 stride; fit-step question |

## 2026-12-09 — step 3: probe campaign (1,225 probes)

Run: `python3 tools/probe_campaign.py --run` on fw `sha bb8ac29`.
- **Result: 1,225/1,225 done, 0 crash lines, exit 0.** Journal
  `docs/kernels/probe_journal.jsonl` (1,225 lines), report
  `docs/kernels/probe_campaign_report.json`.
- Resume law exercised on silicon: the first runner process was
  killed by a **host-side** 120 s shell timeout at the seed-10/11
  boundary (journal intact at 1,123 lines); rerunning the same command
  resumed exactly at seed 11 and finished (102 probes). No probe was
  re-run; journal append-only law held. (Not a device crash; no
  power-cycle needed.)
- Sanity gate (probe 1 of seed 0) passed on the live device; the
  §9-verified transport law carried the whole run.

Report shape (raw; classification is the offline fit session):
- ab: all 77 pending slots have 12/12 seeds — **1 slot B
  (`0x450/slot3`), 18 slots `?`, 58 slots classified `inactive`**
  (recorded observation: the `0x3CC1` in-slot pattern read inert at
  the `0x13` r3 read for most pending slots across all seeds —
  fit-step must say whether that means non-slot, inert unit, or
  read-window mismatch; the `13 2` backward-compat rows above show
  the window is correct for classes with recorded history).
- newton: d6 + d7 × 12 seeds recorded (2 sets, 24 vectors).
- lift: 23 tag sets × 12 seeds = 276 rows, including the 10
  bank-region read specs (rows carry `read_off`/`read_words`).
- No quarantine entries (no crashes).

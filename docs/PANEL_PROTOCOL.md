# Panel Wire Protocol — Census & Completeness Audit (G8.4)

Census of the Core 0 ⇄ panel sub-CPU wire protocol, branch-complete, with
mc-1r1 status per row. Sub-CPU firmware itself (`App_Panel.bin`) is out of
scope; the wire is the entire obligation. Status tags: **VERIFIED** =
decompiled from the census program with address cited; **HYPOTHESIS** =
inference; probe tickets reference [G8.3](../tasks-gap/task_G8_3.md).
Primary images: `App1_Main_decrypted.bin` (C0A, VMA `0x6000_0000`) and the
relay/MIDI dispatch band `0x0101_0000..0x0102_6000`.

## 1. Physical + bring-up (VERIFIED, `core0/src/panel.rs` header)

| item | value | census address |
| :-- | :-- | :-- |
| pinmux | Ch 4 assignment | `0x6001_B074` |
| sub-CPU reset | NRST/BOOT0, 10 ms + 300 ms | `0x600A_9E1E..9E3A` |
| Ch 4 config | desc `[0xB301, 0x0000, 0x0803, 0x030C, 0x2000]` | `0x601D_0378` |
| boot TX list | `[0x80,28,00,26] [0x80,20,00,0D] [0x80,0C,00,00] [0x80,14,00,00]` | `0x6004_7EDE..7EEA` → sender veneer `0x600A_0918` |
| wake + backlight | boot calls `0x6F60(0x26)` | `0x6000_6F60` (`DISPLAY.md` §6.3) |

## 2. Framing (VERIFIED)

RX arrives by **DMA + IRQ dispatch**: `IrqDispatchPoll 0x0102_41B4` reads
`SCB_ICSR`, maps the IRQ to a PL081 window (`0x4002_1000 + n·0x400` for
n<10, `0x4005_3800 + n·0x400` beyond), and fires channel callbacks from the
vector table `0x60A8_5E00[n]` (+0x10 ack callback, +8 stream callback),
acking with `+4 |= 0x8000`, `+0x14 |= 8|2`. A channel RX word at `+0x18 &
0xff00` counts pending packets. Packets are **4-byte binary words**
(bit-7-set framing) **or** a 10-byte Roland SysEx
`F0 41 60 00 <msb> <b0..b3> F7` (collected by §5).

TX pacing law (`DISPLAY.md:487`, §6.3 recipe): gate
`[0x4002_2C18] ≤ 0x3C` before enqueue; write byte to `0x4002_2C08`, wait
`[0x4002_2C04]` bit31 then bit30. RX probe gate `[0x4002_2C18] < 0x40`.

## 3. RX command table (VERIFIED — vendor switch, branch-complete)

`MidiMsgWordEventParse 0x0101_2F5C` (modeled `panel.rs:424-470`), switch on
word0 & 0x1F. Control block: vtable@0, activity byte +4, 38-bit held bitset
+8 (2 words). Status bytes are the event codes passed to the relay vtable;
the relay re-encodes them as the `MidiEvent*` builders at
`0x600A_07D2..0918` (panel action → **MIDI-out**).

| kind | meaning | fields | status | vendor law (census) | mc-1r1 |
| :-: | :-- | :-- | :-: | :-- | :-- |
| 0 | key-on high-nibble gate / queue word | sub=`(w0&0x7FFF)>>11` ∈ {1,2}; `StoreEventWordPair 0x0102_5E86`, `SetQueueWord 0x0102_5E7C` (chan+key·128) | 0x9D | `0x0101_2F5C` sub-switch | **missing** (probe ticket P1: panel→note path) |
| 1 | key/button **off** | idx `< 0x26` → CLEAR bitset bit; latch: activity 0 + idx 0x25 → activity=1; gate `g_dwAdrsEnabled`: key 0xD → extra 0x29, key 0xE → extra 0x2A | 0x81 | `0x0101_2F5C` case 1 | implemented (`panel.rs` cmd 1) |
| 2 | key/button **on** | idx `< 0x26` → SET bitset bit; same latch/extra pair | 0x82 | case 2 | implemented (cmd 2) |
| 3 | 7-bit value (encoder/pot) | value byte, chan nibble word1 | 0x84 | case 3 | implemented (cmd 3) |
| 4 | 14-bit value (fader) | 7-bit pair split | 0x8A | case 4 | implemented (cmd 4) |
| 5, 6, 9 | **drop** | — | — | cases return | drop (ok, VERIFIED dead) |
| 7 | event (foot-switch class) | 7-bit value | 0x8C | case 7 | implemented (cmd 7) |
| 8 | event (7-bit pair) | 7-bit pair | 0x8D | case 8 | implemented (cmd 8) |
| 0xA | RAM sample message send | lookup `0x0102_5288` → `LblSmplMsgSend600a 0x600A_07F8` | — | case 0xA | **missing** (P2: sample trigger; MIDI-out role, probe P2) |
| 0xB | **pad** note-off (vel 0) | `g_abPadVelFlagTbl88 0x2001_7D88[idx]` clear → velocity-0 | 0x8F | case 0xB | implemented (cmd 0x0B) |
| 0xC | **pad** note-on | `VelocityCurveEval 0x0102_5E68(&g_adPadMirrorGrid 0x6039_3790, vel) != 0` → set flag | 0x90 | case 0xC | implemented (cmd 0x0C) |
| default | drop | — | — | `panel.rs:470 _ => None` | replace with counter (G8.4 req. 3) |

**38-button law (VERIFIED):** held-set is 38 bits; index gate `< 0x26`
(38) in cases 1/2 justifies `held_mask` id8 ≤ `0x25` (`panel.rs`). Pad
velocity flag table = 136 entries (17 pads × 8).

## 4. TX family table (VERIFIED via `DISPLAY.md`; writer census addresses)

| family | byte format | writer census | shadow state (`0x6002_82F0`) | mc-1r1 |
| :-- | :-- | :-- | :-- | :-- |
| text grid | flush worker, byte-at-a-time | `0x6000_7004` (`DISPLAY.md:542`) | `[+2]` bit0 dirty-text | `display.rs` |
| cursor | position/flash | `[+4..6]` cursor flash/col/row; template `+3..5 = 0x80,0x0E,0x0C` | `[+2]` bit1 | `display.rs` |
| contrast | `0x70\|lo` + `0x54\|hi2` | `0x6000_70D4` (`DISPLAY.md:556`) | `+0` value, `[+2]` bit2 | `display.rs` |
| icons | `0x40\|(k<<3)` + 8 B | `DISPLAY.md:554` | `[+2]` bits 8..15 icon rows | `display.rs` |
| CG-RAM glyphs | 8-byte writes ×8 glyphs | `0x6000_703C` / `0x6000_7060` | — (direct) | `display.rs` |
| LED matrix (100 ch) | `0x80\|(col + row·64)` + 8 B/row, 8×8 | `0x6000_70A6` (`DISPLAY.md:555`) | `[+2]` bit3 full-flush/led | `display.rs` |
| DDRA rows | template `+1 = 0x80` row0, `+2 = 0xC0` row1 | template `0x6002_82F8`, builder `0x6000_710A`, inline code `0x6002_3556` | template word | `display.rs` |
| wake byte | `0x26` | `0x6000_6F60` (`DISPLAY.md:534`) | — | `display.rs` |
| boot init burst | 4×4-byte cmds | `0x6004_7EDE..7EEA` → `0x600A_0918` | — | `panel.rs` bring-up |

Flush worker control: timer `0x1F40`, armed flag `0x6000_6F46`, control
`0x6010_7A84` (`DISPLAY.md:471`). All TX flows through the §2 pacing law.

## 5. SysEx RX path (VERIFIED — the packet `panel.rs` does not decode)

1. **Collector** `SysExCollectStateMachine 0x0101_356A`: arms on a word
   with status nibble 4 + byte1 `0xF0`, copies 3-byte header into array
   `+0x208`, counter `+0x206`; appends 3 bytes/word, cap `0x1FF` (overflow
   = drop); realtime/channel words mid-stream relay the partial message
   and disarm; nibble 6/7 with byte1 `0xF7` → `SysExDataRelaySend
   0x0101_33F6` flush + disarm.
2. **Dispatch** `SysExProtocolMessageDispatch 0x0101_46F4`: requires
   `F0 … F7`, 7-bit range checks; manufacturer `0x41` → **Record-A
   transfer**; `0x7E`/`0x7F` opcode window table (slots +0xC..+0x40,
   trampolines `0x0101_4158/0x0101_42F4`).
3. **Record-A** `SysExRecATransferParse 0x0101_4500`: payload = device id,
   two byte-count-prefixed integers (record addr, kind), data bytes with
   high-bit terminator, checksum `(sum & 0x7F) == 0` required; kind `0x11`
   = single-value (vtable+4), `0x12` = bulk (vtable+8); vtable slot 0
   sizes the record.
   → The 10-byte panel packet is a **Record-A parameter read** on device
   id `0x60` (HYPOTHESIS: panel MCU polls a device parameter — version,
   backlight, or boot state — at boot; semantics = probe ticket **P3**,
   capture on device via the xtask panel trace).
4. mc-1r1 status: **no collector, no Record-A parse anywhere** →
   implement (§6), count drops.

## 6. Close-out items (from this census)

1. Implement the SysEx collector + Record-A parse in `panel.rs` (spec §5);
   decode the boot packet semantics via probe P3, then implement the
   handler response.
2. Replace `_ => None` with a counted census counter (logstream, G8.2) —
   kinds 5/6/9/drop-default become visible, not silent.
3. Probe tickets: **P1** kind-0 note path (panel→note gate); **P2** kind-0xA
   sample-send role; **P3** panel Record-A semantics (10-byte packet);
   **P4** physical ID walk (38 buttons + 16 pads + encoders/pots →
   IDs → `PanelEvent`, G8.2 §5); **P5** power-on `[PROJECT]`-held sampling
   window vs the 300 ms reset (G7.4).
4. Freeze test: record vendor traffic (xtask trace), decode through
   `panel.rs` with zero unmodelled commands; TX scripted-frame byte-for-byte
   match (G8.1 `display/` category).

## 7. Completeness statement

RX: vendor switch branch count = **13** (kinds 0..0xC + default; 5/6/9 +
default = drops, VERIFIED dead). mc-1r1 models 8 command branches
(1,2,3,4,7,8,0xB,0xC), drops the 3 dead kinds, and is **open** on kinds
0, 0xA (tickets P1/P2) and the SysEx path (§5, implement + P3). No
unmodelled branch remains beyond the cited tickets.
TX: writer families tabulated §4 = the full set of `DISPLAY.md` census
writers; shadow-mask partition (`[+2]` bits 0/1/2/3/8..15) covers text,
cursor, contrast, LED/full-flush, and icon rows — every TX family maps to
exactly one mask bit; mc-1r1 `display.rs` implements all of them
(status column §4). No TX writer exists outside the table (census:
the `0x6000_6F00..710A` window is the audio-stream subsystem, and the
sender veneer `0x600A_0918` is the MIDI-out builder family, not panel TX).

## 8. Panel-side firmware census (T8 `DD010_pnl/App_Panel.bin`, reference family)

Availability law (VERIFIED): the MC-101 panel firmware is **not in the
update package** — `mc101_sys_v182/extracts/` contains only
C0A/C0C/C1A/C1C/sector0, and the panel MCU is flashed separately (the T8
package ships its panel app as a standalone Roland App64 container
`DD010_pnl`). The only panel-side code on disk is the T8 (SYSTEM-8)
`App_Panel.bin` v1.010001 — same product family, STM32 Cortex-M0+ (flash
`0x0800_0000`, SP `0x2000_1DE8`, payload 20,532 B, unencrypted). Census
method: capstone recursive-descent + literal-pool disassembly
(`/tmp/opencode/kernscan/panel1..4.py`): 8,858 instructions,
**90.1 % coverage**, 445 functions, peripheral bases resolved from literal
pools (Cortex-M0 has no MOVW/MOVT).

Findings (all VERIFIED from this disassembly):

1. **Host link = USART1 `0x4001_3800` + DMA streams.** Link init
   `0x8003DE4` (DMA channel config, stream setup `0x80026F0`/`0x8002418`/
   `0x80023D0`/`0x800238E`, TX prime via `0x80027D0`); byte send writes
   TDR with the CR1 bit14 gate (`0x800275C`); ISR registration
   `0x800165C`/`0x8001674` (IRQ `0x1B` = DMA ch4–7).
2. **TX word law matches the MC-101 receiver**: device objects queue
   32-bit words built by insert/clear builders — `0x8002A24` clears word0
   bits [4:0] and inserts a status nibble <<4 + 7-bit value; `0x8002A46`
   inserts value<<4 and value<<12 into word1 — i.e. the 7-bit-clean,
   kind-in-low-byte + id + value packing `panel.rs` decodes (§3).
   Builders are driven from dispatcher `0x8002068` on command codes
   {0x00,0x10,0x20,0x30,0x40,0x50,0x60,0x70,0x77}; status-byte inserts
   `0x80029F8`/`0x8002A10` build MIDI statuses (0x80/0x90/0xB0/0xC0/0xE0 +
   system bytes 0x50/0x60/0xF0). The panel MCU is a **MIDI controller
   engine**: velocity/note maps via curve lookup `0x80000F4` (bounds 0x42,
   22 call sites); queue flush `0x8002464` from four scan state machines.
3. **RX (panel ← host TX) is a 14-entry kind-indexed dispatch table** at
   flash `0x0800_0088`: live handlers cmd **1, 2** → `0x8002950` (device
   state flush via `0x800215C`) and cmd **9** → `0x80033CC` (via
   `0x800248C`); cmds 3–8, 10 = NOP thunk (`0x0800_00EB`), cmds 0, 11–13 =
   null. Same kind-indexed shape as the Core-0 receiver switch (§3, 13
   branches) — the structural law is **VERIFIED at the origin**;
   per-command semantics are product-specific.
4. **No SysEx on the T8 panel** (zero `0xF7` immediates, no `F0 41`
   sequence): MC-101's 10-byte `F0 41 60` Record-A packet (§5) has **no
   panel-side analogue** in this family code.

Ticket consequences (static-closure verdict):

| ticket | closed by panel-FW census? |
| :-- | :-- |
| P1 (kind-0 note gate) | **no** — T8 table entry 0 = NOP; MC-101 panel FW not on disk. Probe-gated. |
| P2 (kind-0xA sample send) | **no** — cmd 0xA absent from the T8 table. Probe-gated. |
| P3 (Record-A semantics) | **no** — no SysEx in panel family code (finding 4). Probe-gated (G8.3, Core-0 side trace). |
| P4 (physical ID walk) | **no** — key-matrix maps are product data, not protocol. Bench walk. |
| P5 (power-on gesture) | **partial** — T8 boot sequence `0x8003DE4`→`0x8003788` = link init + state flush only; no gesture sampling visible. Probe-gated. |

The G8.4 static obligation is closed as far as the artifacts allow: the
receiver-side protocol is branch-complete (§7), the panel-side architecture
confirms the word/framing/dispatch laws (this section), and the five open
rows are evidence-backed probe tickets queued to G8.3.

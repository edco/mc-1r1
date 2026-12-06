# Core 0 Application Architecture (`mc-1r1/core0`)

**Scope:** Clean, idiomatic Rust architecture for Core 0's application layer — Embassy task topology, state ownership, MIDI routing, sequencer/clip launcher, UI state machine, and SD project storage.
**Design law (`PLAN.md` §1):** Do NOT transliterate stock µT-Kernel TCBs, relay vtables, or mega-case dispatchers. Keep pure-Rust domain logic in host-testable modules so local agents can implement and unit-test features on `x86_64` with `cargo test`.

---

## 1. Real-Time & Concurrency Topology

**Core rule:** Never block the real-time MIDI/sequencer/panel path on SD card I/O or USB console operations.

```
┌─────────────────────────────────────────────────────────────────────────┐
│                         Core 0 (Cortex-M4F @ 180 MHz)                   │
│                                                                         │
│  [ISR / High-Priority]                                                  │
│   ├─ SysTick (1 kHz) ──► embassy-time driver + sequencer clock tick     │
│   ├─ USB IRQ (20)    ──► embassy-usb driver (CDC / MSC / USB-MIDI)      │
│   └─ Panel Ch4 RX    ──► PANEL_CH (Channel<PanelEvent, 32>)             │
│                                                                         │
│  [Embassy Tasks (Cooperative Thread Mode)]                              │
│   ├─ midi_task       : USB-MIDI + DIN MIDI ──► MIDI_CH ──► Core 1 IPC   │
│   ├─ seq_task        : 4-track step sequencer / clip launcher           │
│   │                    ticks on Timer/Ticker ──► Core 1 Window B        │
│   ├─ ui_task         : PANEL_CH + Core 1 Meters ──► AppState            │
│   │                    ──► DISPLAY_CH (LCD 16x2) + LED_CH (Sub-CPU)     │
│   ├─ ipc_rx_task     : drains Core 1 Window A (Heartbeat/Meters/Fault)  │
│   ├─ display_task    : sole owner of LcdCh7 (SPI Ch7, ~30 Hz max)       │
│   └─ console_task    : CDC-ACM debug CLI + MSC + SD file I/O (SharedSd) │
└─────────────────────────────────────────────────────────────────────────┘
```

### Escalation Rule
- Start all tasks on the single `embassy-executor::Executor` (proven on hardware), keeping SD writes chunked with `yield_now().await` between 64 KiB chunks so `seq_task` and `midi_task` stay responsive.
- Only if Phase 6 WCET profiling measures MIDI/sequencer jitter > 1 ms during SD access, move `midi_task` + `seq_task` onto an `embassy-executor::InterruptExecutor` at higher NVIC priority than SD/USB.

---

## 2. Module Boundaries & Ownership

Pure-Rust logic modules (host-compilable and unit-tested in `mc1r1-shared` or `core0` under `#[cfg(test)]`) vs thin hardware-glue tasks in `core0/src/`:

| Module | Crate | Responsibility | Host-Testable? |
|---|---|---|---|
| `ipc_msg.rs` | `shared` | `C0Cmd` / `C1Event` 12-word encode/decode | **Yes** |
| `midi_parse.rs` | `shared` | Byte-stream MIDI parser (running status, SysEx, RT) + USB-MIDI 4-byte packet codec | **Yes** |
| `synth_state.rs` | `shared` | 4-track `ProjectState`: per-track `TrackKind` (Tone / Drum / Looper), patch params, mixer gain/pan/mute/solo, master tempo/swing | **Yes** |
| `sequencer.rs` | `shared` | 4-track × N-clip step sequencer (up to 128 steps/clip, note + velocity + gate + probability + parameter locks, clip launch quantization) | **Yes** |
| `ui_model.rs` | `shared` | Pure state machine: `(UiState, PanelEvent, &ProjectState) -> (UiAction, [u8; 32] lcd_2x16, [Rgb; 16] pad_leds)` | **Yes** |
| `project_fmt.rs` | `shared` | Project serialize/deserialize (SD `/ROLAND/MC1R1/*.m1p`) + WAV/SMF import/export | **Yes** |
| `console.rs` | `core0` | CDC-ACM CLI (`ver`, `reboot`, `send`, `peek`, `poke`, `dump`, `ls`, `msc`, `poweroff`) | Protocol in `shared` |
| `panel.rs` | `core0` | STM32G0 Ch4 UART RX/TX driver | Framing in `shared` |
| `display.rs` | `core0` | Sole owner of 16×2 LCD (SPI Ch7) | — |
| `usb.rs` / `msc.rs` | `core0` | BMC USB-HS driver + CDC / MSC / USB-MIDI / USB-Audio classes | — |
| `sd.rs` / `fs.rs` | `core0` | SDHI DMA block driver + FAT32 `embedded-sdmmc` | — |
| `qspi0.rs` | `core0` | Read-only QSPI0 `RPG69_C0C` asset reader | TOC/decoders in `shared` |

---

## 3. Data Flow & State Ownership

1. **Single source of truth (`ProjectState`):**
   - Owned by `ui_task` / `seq_task` via a lightweight `Mutex<CriticalSectionRawMutex, ProjectState>` (locked only for microsecond reads/edits, NEVER held across `.await` or SD I/O).
   - Every parameter edit immediately pushes a `C0Cmd::SetParam` or `C0Cmd::SetTrackMix` to Core 1 via Window B so Core 1 never reads Core 0's `ProjectState` directly.
2. **Sequencer timing:**
   - Driven at **24 PPQN** (or 96 PPQN internally, dividing down to 24 PPQN for MIDI clock out `0xF8`).
   - Step events emit `C0Cmd::NoteOn` / `NoteOff` / `SetParam` (p-locks) into Window B and optional MIDI Out bytes into `MIDI_OUT_CH`.
3. **UI rendering:**
   - `ui_model.rs` is a **pure function** producing a 2×16 ASCII buffer + 16 pad RGB colors. This makes every menu, step-edit screen, mute/clip view, and knob overlay 100% unit-testable on the host with zero hardware needed.
4. **SD Project / WAV / SMF Storage:**
   - Load/save runs on `console_task` or a dedicated `storage_task` using `SharedSd`.
   - Snapshots `ProjectState` into a buffer (or free SDRAM `0x6040_0000+`), releases the state lock, and writes to SD asynchronously.

---

## 4. Handoff Readiness for Local Agents

With this split, **70%+ of the Phase 3–4 application code** (`midi_parse`, `synth_state`, `sequencer`, `ui_model`, `project_fmt`) has **zero MMIO or unsafe Rust** and can be built and verified by local agents purely with `cargo test -p mc1r1-shared --target x86_64-unknown-linux-gnu`.

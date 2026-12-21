//! Self-owned Core 0 ↔ Core 1 IPC command and telemetry schema.
//!
//! Rides the hardware-verified dual SPSC queue windows in [`crate::ipc::StockQ`]:
//! - **Window B (`0x4004_8128`, C0 → C1):** [`C0Cmd`] records (`magic_hi = 0xC001`).
//! - **Window A (`0x4004_8000`, C1 → C0):** [`C1Event`] records (`magic_hi = 0xC100`).
//!
//! See `mc-1r1/docs/IPC_SCHEMA.md` for the wire layout and ownership invariants.

/// High 16 bits of `w[0]` for Core 0 → Core 1 command records (Window B).
pub const C0_MAGIC_HI: u16 = 0xC001;
/// High 16 bits of `w[0]` for Core 1 → Core 0 telemetry records (Window A).
pub const C1_MAGIC_HI: u16 = 0xC100;

/// Base address of the shared Core 0 ↔ Core 1 SDRAM staging window (`960 KiB`).
pub const IPC_STAGING_BASE: u32 = 0x60F1_0000;
/// Size in bytes of the shared SDRAM staging window (`0x60F1_0000..0x6100_0000`).
pub const IPC_STAGING_SIZE: u32 = 0x000F_0000;

/// Target parameter block for `C0Cmd::SetZenParam` (`0x0023`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ParamTarget {
    ToneCmn = 0,
    ToneMfx = 1,
    TonePmt = 2,
    TonePartial = 3,
    KitCmn = 4,
    KitMfx = 5,
    KitComp = 6,
    KitKey = 7,
    KitKeyEq = 8,
    TrackEq = 9,
    TotalMfx = 10,
    DelayChorus = 11,
    Reverb = 12,
    MasterEq = 13,
    MasterComp = 14,
}

impl ParamTarget {
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::ToneCmn),
            1 => Some(Self::ToneMfx),
            2 => Some(Self::TonePmt),
            3 => Some(Self::TonePartial),
            4 => Some(Self::KitCmn),
            5 => Some(Self::KitMfx),
            6 => Some(Self::KitComp),
            7 => Some(Self::KitKey),
            8 => Some(Self::KitKeyEq),
            9 => Some(Self::TrackEq),
            10 => Some(Self::TotalMfx),
            11 => Some(Self::DelayChorus),
            12 => Some(Self::Reverb),
            13 => Some(Self::MasterEq),
            14 => Some(Self::MasterComp),
            _ => None,
        }
    }
}

/// Looper transport/capture operation for `C0Cmd::LooperCtl` (`0x0032`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum LooperOp {
    Stop = 0,
    Play = 1,
    Record = 2,
    Overdub = 3,
    SetStretch = 4,
}

impl LooperOp {
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Stop),
            1 => Some(Self::Play),
            2 => Some(Self::Record),
            3 => Some(Self::Overdub),
            4 => Some(Self::SetStretch),
            _ => None,
        }
    }
}

/// Core 0 → Core 1 commands (Window B, `[u32; 12]`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum C0Cmd {
    /// Round-trip health check; Core 1 replies with `C1Event::CmdAck { ack_seq: seq, status: 0, detail: cookie }`.
    Ping { cookie: u32 },
    /// Trigger a voice on `track` (`0..NUM_TRACKS`).
    NoteOn {
        track: u8,
        note: u8,
        velocity: u8,
        detune_cents: i32,
    },
    /// Release voice(s) matching `(track, note)`.
    NoteOff { track: u8, note: u8, velocity: u8 },
    /// Silence all active voices on tracks selected by `track_mask` (`0x0F` = 4 tracks, `0xFF` = 8 tracks).
    AllNotesOff { track_mask: u32 },
    /// MIDI Control Change (CC 0..127).
    ControlChange { track: u8, cc: u8, value: u8 },
    /// Per-track pitch bend (`-8192..=8191`).
    PitchBend { track: u8, bend: i32 },
    /// Polyphonic (`poly = true`) or Channel (`poly = false`, `note = 0`) Aftertouch.
    Aftertouch {
        track: u8,
        note: u8,
        pressure: u8,
        poly: bool,
    },
    /// Legacy/bring-up typed synth parameter update (`0x0020`).
    SetParam {
        track: u8,
        param_id: u16,
        value: f32,
    },
    /// Per-track mixer level, pan (`-1.0..=1.0`), and mute/solo flags (`0x0021`).
    SetTrackMix {
        track: u8,
        gain: f32,
        pan: f32,
        mute_solo: u32,
    },
    /// Set track engine kind (`0=Tone, 1=Drum, 2=Looper, 3=DrumComp, 0xFF=None`).
    SetTrackKind { track: u8, kind: u8 },
    /// Typed ZEN-Core parameter update targeting `ParamTarget` (`0x0023`).
    SetZenParam {
        target: ParamTarget,
        track: u8,
        sub: u8,
        param_id: u16,
        value: i32,
    },
    /// Stage a `0x598`/`0x660`-byte `ZenTone` from shared SDRAM (`0x0024`).
    LoadTone {
        track: u8,
        sdram_addr: u32,
        byte_len: u32,
        crc32: u32,
    },
    /// Stage a `0xD00`-byte `ZenKit` (optionally followed by `88 × 0xD8` `InstRecord`s) from SDRAM (`0x0025`).
    LoadKit {
        track: u8,
        sdram_addr: u32,
        byte_len: u32,
        crc32: u32,
    },
    /// Execute a short DSP4 probe program staged at `IPC_STAGING_BASE` and read back `DT40` (`0x0026`).
    /// `read_off` is a full 16-bit DSP data reference: bank 0 = historic
    /// register-region read (cells `read_off..`); banks 1–7 (A/2/6/7..) =
    /// bank-addressed cell read, ≤ 8 words (postamble loads the cells into
    /// `r0..r7` and stores them to the DT40 scratch cells; G9.5).
    DspProbe {
        prog_words: u16,
        read_off: u16,
        read_words: u16,
    },
    /// Load a full-size segment (up to 32,768 halfwords) staged at
    /// `IPC_STAGING_BASE + DSP_STAGE_PRG_OFF` into any DSP `chan` (`0..=6`) PRG RAM (`0x0027`).
    /// Leaves the DSP halted so the host can seed DT0/DT1/DPC/ENV/IOMD deterministically.
    /// `word_off == 0`: the bring-up path (chan-map init + NOP fill of the slot).
    /// `word_off > 0`: slot-offset task load —
    /// `word_off` is the vendor slot **halfword** address (`adrs`, like the effect
    /// programs' `0x4020`; Core 1 writes u32 words from `word_off / 2`, same
    /// convention as `DspProgEntry::word_offset`); writes ONLY the image words,
    /// readback-verifies, touches NOTHING else (word 0 resident program, chan
    /// maps, and the rest of the slot all survive); leaves the slot halted.
    DspLoad {
        chan: u8,
        prog_words: u16,
        zero_dt: bool,
        word_off: u16,
    },
    /// Step DSP `chan` (`0..=6`) for an exact `samples` count of 44.1 kHz ticks (`0x0028`).
    /// If `samples == 0`, simply halts (`!leave_running`) or starts (`leave_running`) the DSP.
    DspRun {
        chan: u8,
        samples: u16,
        leave_running: bool,
    },
    /// Continuous 44.1 kHz real-time multi-sample capture on DSP `chan` (`0..=6`) (`0x0029`).
    /// Reads request header + `out_addrs` + `in_data` from `DSP_STAGE_CAP_REQ_OFF`,
    /// optionally loads `prog_words` from `DSP_STAGE_PRG_OFF` atomically before `t = 0`,
    /// captures `samples` consecutive 44.1 kHz frames into `DSP_STAGE_CAP_OUT_OFF`, and halts.
    DspCapture {
        chan: u8,
        prog_words: u16,
    },
    /// Write ONE word to a slot-scheduler control register `ctl_base + reg_off`
    /// (`0x002A`), by the register's OWNER (the Core 1 IPC loop) — the only way a
    /// connect/task-mask value survives, since every later command re-issues the
    /// owner writes and reclaims external pokes (M4 law).
    /// `reg_off` is `0x310` (run/connect) or `0x318` (task mask). Core 1 validates
    /// against the vendor drivers before writing:
    ///   `+0x310` (`SetExeMode @0x0112D9BC`): `refType = w>>28 <= 8`,
    ///     `mode = (w>>24) & 0xF in {0,2,3}`, `addr = w & 0x1FFFE` EVEN, and
    ///     `mode == 2` on chan 4/5 is REJECTED (assert `0x5CE`, "DSP4/5 may not
    ///     use bank 2" — hardware law; chan 6 / DSPM accepts mode 2).
    ///   `+0x318` (`SetDspFlag @0x0112C30A`): `refType = w>>28 <= 8`, `flag = w & 0x7F`.
    DspSlotCtl {
        chan: u8,
        reg_off: u16,
        word: u32,
    },
    /// Vendor scan-engine lane bring-up (`0x002B`, Phase-2c.6,
    /// `WET_TASKREG_SPEC.md` §2.1/§7 = `FUN_6103293E`): fill the lane-config
    /// region `ctl_base + 0x00..0x3C` with the vendor pattern
    /// (`bringup_main_words`), write `ctl_base + 0x40 = 0x2000_0000`, and for
    /// chan < 6 the secondary block `ctl_base + 0x1000..0x102C`
    /// (`bringup_sec_words`) + `+0x1040 = 0x2000_0000`. Owner-side (Core 1)
    /// write: the region is scan-engine state (read-back is live status).
    DspBringup {
        chan: u8,
    },
    /// Continuous scan pin (0x002C, WET-1458 Phase-3, `WET_TASKREG_SPEC.md` s10):
    /// while `on`, the Core 1 1 ms tick RE-PUBLISHES `ctl_base + reg_off = word`
    /// every tick. A one-shot owner write decays: the scan scheduler hardware
    /// re-publishes its own idle state (`ref = 0xF`, V12-V17 readbacks
    /// `0x310 = 0xF000_xxxx` every wave), so a live scan connect must be
    /// re-issued at frame rate (ipc law "every later command re-issues the
    /// owner writes"). `on = false` removes the pin. `reg_off`/`word` pass the
    /// SAME vendor gates as `DspSlotCtl` (SetExeMode/SetDspFlag/SetDspFlagOrStore).
    DspScanPin {
        chan: u8,
        reg_off: u16,
        word: u32,
        on: bool,
    },
    /// Select the active section entry offset (`entry_hw >= 4`, halfwords from
    /// PRG RAM base) inside a multi-entry `[0x001F, 0x0001]`-packed DSP image
    /// (`0x002D`). Writes the silicon-verified 4-halfword `jmp .+(entry_hw - 3);
    /// nop` dispatch trampoline (`[0x0B03, 0x0090, entry_hw - 3, 0x0001]`) into
    /// `hw.prg_base[0..2]` without reloading PRG RAM.
    DspSelectEntry {
        chan: u8,
        entry_hw: u16,
    },
    /// Stage 5a M4F test-tone generator control (`0x0030`).
    SetTestTone {
        enable: bool,
        freq_hz: f32,
        gain: f32,
    },
    /// Direct Hardware PCM Wave Generator lane trigger (`0x0031`).
    TriggerPcm {
        slot: u8,
        ctrl: u32,
        base_addr: u32,
        start_24_8: u32,
        loop_24_8: u32,
        end_24_8: u32,
        pitch_4_28: u32,
        gain: u32,
        mxm0_slot: u16,
    },
    /// Looper playback / capture / time-stretch control (`0x0032`).
    LooperCtl {
        track: u8,
        op: LooperOp,
        eram_addr: u32,
        sample_frames: u32,
        pitch_4_28: u32,
        flags: u32,
    },
    /// Stage 5b clean-room DSP program load from shared SDRAM (`0x0040`).
    LoadDspProg {
        slot: u32,
        sdram_addr: u32,
        byte_len: u32,
        crc32: u32,
    },
    /// Transport / tempo sync for LFOs and tempo-synced FX (`0x0050`).
    SetTransport {
        playing: bool,
        bpm_x100: u32,
        tick_24ppqn: u32,
    },
    /// Metronome click trigger (`routing`: `0=MixOut, 1=PreTfx, 2=PostTfx`) (`0x0051`).
    MetronomeTrig {
        accent: bool,
        level: u8,
        routing: u8,
    },
    /// Scatter DSP slice / FX trigger (`0x0052`).
    ScatterCtl {
        active: bool,
        pad: u8,
        step: u8,
        track_mask: u32,
        fx_flags: u32,
    },
}

/// Core 1 → Core 0 telemetry and acks (Window A, `[u32; 12]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum C1Event {
    /// Periodic health & load heartbeat.
    Heartbeat {
        uptime_ms: u32,
        audio_irqs: u32,
        active_voices: u32,
        cpu_load_permille: u32,
    },
    /// Command acknowledgement matching `seq` from a `C0Cmd` (`status`: `0=OK, 1=BadAddr, 2=CrcMismatch, 3=FmtErr`).
    CmdAck {
        ack_seq: u32,
        status: u32,
        detail: u32,
    },
    /// Non-fatal DSP / DMA overrun or fault report.
    Fault {
        code: u32,
        pc: u32,
        cfsr: u32,
        detail: u32,
    },
}

/// Compute standard IEEE 802.3 CRC-32 (`0xEDB8_8320`) for shared-SDRAM staging validation.
pub fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

/// Validate that `[addr, addr + len)` is non-empty, 4-byte aligned, and strictly inside
/// `[IPC_STAGING_BASE, IPC_STAGING_BASE + IPC_STAGING_SIZE)`.
pub const fn is_valid_staging_range(addr: u32, len: u32) -> bool {
    if len == 0 || (addr & 3) != 0 || addr < IPC_STAGING_BASE {
        return false;
    }
    match addr.checked_add(len) {
        Some(end) => end <= IPC_STAGING_BASE + IPC_STAGING_SIZE,
        None => false,
    }
}

#[inline]
const fn tag(magic_hi: u16, op: u16) -> u32 {
    ((magic_hi as u32) << 16) | (op as u32)
}

#[inline]
const fn pack_u8x2(a: u8, b: u8) -> u32 {
    (a as u32) | ((b as u32) << 8)
}

#[inline]
const fn pack_u8x3(a: u8, b: u8, c: u8) -> u32 {
    (a as u32) | ((b as u32) << 8) | ((c as u32) << 16)
}

#[inline]
const fn pack_u8x4(a: u8, b: u8, c: u8, d: u8) -> u32 {
    (a as u32) | ((b as u32) << 8) | ((c as u32) << 16) | ((d as u32) << 24)
}

#[inline]
const fn unpack_u8x2(w: u32) -> (u8, u8) {
    (w as u8, (w >> 8) as u8)
}

#[inline]
const fn unpack_u8x3(w: u32) -> (u8, u8, u8) {
    (w as u8, (w >> 8) as u8, (w >> 16) as u8)
}

#[inline]
const fn unpack_u8x4(w: u32) -> (u8, u8, u8, u8) {
    (w as u8, (w >> 8) as u8, (w >> 16) as u8, (w >> 24) as u8)
}

impl C0Cmd {
    /// Encode this command with sequence number `seq` into a 12-word `StockQ` record.
    pub fn encode(&self, seq: u32) -> [u32; 12] {
        let mut r = [0u32; 12];
        r[1] = seq;
        match *self {
            Self::Ping { cookie } => {
                r[0] = tag(C0_MAGIC_HI, 0x0001);
                r[2] = cookie;
            }
            Self::NoteOn {
                track,
                note,
                velocity,
                detune_cents,
            } => {
                r[0] = tag(C0_MAGIC_HI, 0x0010);
                r[2] = pack_u8x3(track, note, velocity);
                r[3] = detune_cents as u32;
            }
            Self::NoteOff {
                track,
                note,
                velocity,
            } => {
                r[0] = tag(C0_MAGIC_HI, 0x0011);
                r[2] = pack_u8x3(track, note, velocity);
            }
            Self::AllNotesOff { track_mask } => {
                r[0] = tag(C0_MAGIC_HI, 0x0012);
                r[2] = track_mask;
            }
            Self::ControlChange { track, cc, value } => {
                r[0] = tag(C0_MAGIC_HI, 0x0013);
                r[2] = pack_u8x3(track, cc, value);
            }
            Self::PitchBend { track, bend } => {
                r[0] = tag(C0_MAGIC_HI, 0x0014);
                r[2] = track as u32;
                r[3] = bend as u32;
            }
            Self::Aftertouch {
                track,
                note,
                pressure,
                poly,
            } => {
                r[0] = tag(C0_MAGIC_HI, 0x0015);
                r[2] = pack_u8x4(track, note, pressure, u8::from(poly));
            }
            Self::SetParam {
                track,
                param_id,
                value,
            } => {
                r[0] = tag(C0_MAGIC_HI, 0x0020);
                r[2] = (track as u32) | ((param_id as u32) << 8);
                r[3] = value.to_bits();
            }
            Self::SetTrackMix {
                track,
                gain,
                pan,
                mute_solo,
            } => {
                r[0] = tag(C0_MAGIC_HI, 0x0021);
                r[2] = track as u32;
                r[3] = gain.to_bits();
                r[4] = pan.to_bits();
                r[5] = mute_solo;
            }
            Self::SetTrackKind { track, kind } => {
                r[0] = tag(C0_MAGIC_HI, 0x0022);
                r[2] = pack_u8x2(track, kind);
            }
            Self::SetZenParam {
                target,
                track,
                sub,
                param_id,
                value,
            } => {
                r[0] = tag(C0_MAGIC_HI, 0x0023);
                r[2] = pack_u8x4(target as u8, track, sub, 0);
                r[3] = param_id as u32;
                r[4] = value as u32;
            }
            Self::LoadTone {
                track,
                sdram_addr,
                byte_len,
                crc32,
            } => {
                r[0] = tag(C0_MAGIC_HI, 0x0024);
                r[2] = track as u32;
                r[3] = sdram_addr;
                r[4] = byte_len;
                r[5] = crc32;
            }
            Self::LoadKit {
                track,
                sdram_addr,
                byte_len,
                crc32,
            } => {
                r[0] = tag(C0_MAGIC_HI, 0x0025);
                r[2] = track as u32;
                r[3] = sdram_addr;
                r[4] = byte_len;
                r[5] = crc32;
            }
            Self::DspProbe {
                prog_words,
                read_off,
                read_words,
            } => {
                r[0] = tag(C0_MAGIC_HI, 0x0026);
                r[2] = prog_words as u32;
                r[3] = read_off as u32;
                r[4] = read_words as u32;
            }
            Self::DspLoad {
                chan,
                prog_words,
                zero_dt,
                word_off,
            } => {
                r[0] = tag(C0_MAGIC_HI, 0x0027);
                r[2] = chan as u32;
                r[3] = prog_words as u32;
                r[4] = u32::from(zero_dt);
                r[5] = u32::from(word_off);
            }
            Self::DspRun {
                chan,
                samples,
                leave_running,
            } => {
                r[0] = tag(C0_MAGIC_HI, 0x0028);
                r[2] = chan as u32;
                r[3] = samples as u32;
                r[4] = u32::from(leave_running);
            }
            Self::DspCapture { chan, prog_words } => {
                r[0] = tag(C0_MAGIC_HI, 0x0029);
                r[2] = chan as u32;
                r[3] = prog_words as u32;
            }
            Self::DspSlotCtl {
                chan,
                reg_off,
                word,
            } => {
                r[0] = tag(C0_MAGIC_HI, 0x002A);
                r[2] = chan as u32;
                r[3] = u32::from(reg_off);
                r[4] = word;
            }
            Self::DspBringup { chan } => {
                r[0] = tag(C0_MAGIC_HI, 0x002B);
                r[2] = chan as u32;
            }
            Self::DspScanPin {
                chan,
                reg_off,
                word,
                on,
            } => {
                r[0] = tag(C0_MAGIC_HI, 0x002C);
                r[2] = chan as u32;
                r[3] = u32::from(reg_off);
                r[4] = word;
                r[5] = u32::from(on);
            }
            Self::DspSelectEntry { chan, entry_hw } => {
                r[0] = tag(C0_MAGIC_HI, 0x002D);
                r[2] = chan as u32;
                r[3] = u32::from(entry_hw);
            }
            Self::SetTestTone {
                enable,
                freq_hz,
                gain,
            } => {
                r[0] = tag(C0_MAGIC_HI, 0x0030);
                r[2] = u32::from(enable);
                r[3] = freq_hz.to_bits();
                r[4] = gain.to_bits();
            }
            Self::TriggerPcm {
                slot,
                ctrl,
                base_addr,
                start_24_8,
                loop_24_8,
                end_24_8,
                pitch_4_28,
                gain,
                mxm0_slot,
            } => {
                r[0] = tag(C0_MAGIC_HI, 0x0031);
                r[2] = (slot as u32) | ((mxm0_slot as u32) << 8);
                r[3] = ctrl;
                r[4] = base_addr;
                r[5] = start_24_8;
                r[6] = loop_24_8;
                r[7] = end_24_8;
                r[8] = pitch_4_28;
                r[9] = gain;
            }
            Self::LooperCtl {
                track,
                op,
                eram_addr,
                sample_frames,
                pitch_4_28,
                flags,
            } => {
                r[0] = tag(C0_MAGIC_HI, 0x0032);
                r[2] = pack_u8x2(track, op as u8);
                r[3] = eram_addr;
                r[4] = sample_frames;
                r[5] = pitch_4_28;
                r[6] = flags;
            }
            Self::LoadDspProg {
                slot,
                sdram_addr,
                byte_len,
                crc32,
            } => {
                r[0] = tag(C0_MAGIC_HI, 0x0040);
                r[2] = slot;
                r[3] = sdram_addr;
                r[4] = byte_len;
                r[5] = crc32;
            }
            Self::SetTransport {
                playing,
                bpm_x100,
                tick_24ppqn,
            } => {
                r[0] = tag(C0_MAGIC_HI, 0x0050);
                r[2] = u32::from(playing);
                r[3] = bpm_x100;
                r[4] = tick_24ppqn;
            }
            Self::MetronomeTrig {
                accent,
                level,
                routing,
            } => {
                r[0] = tag(C0_MAGIC_HI, 0x0051);
                r[2] = pack_u8x3(u8::from(accent), level, routing);
            }
            Self::ScatterCtl {
                active,
                pad,
                step,
                track_mask,
                fx_flags,
            } => {
                r[0] = tag(C0_MAGIC_HI, 0x0052);
                r[2] = pack_u8x3(u8::from(active), pad, step);
                r[3] = track_mask;
                r[4] = fx_flags;
            }
        }
        r
    }

    /// Decode a 12-word `StockQ` record into `(seq, C0Cmd)`.
    pub fn decode(r: &[u32; 12]) -> Option<(u32, Self)> {
        if ((r[0] >> 16) as u16) != C0_MAGIC_HI {
            return None;
        }
        let op = (r[0] & 0xFFFF) as u16;
        let seq = r[1];
        let cmd = match op {
            0x0001 => Self::Ping { cookie: r[2] },
            0x0010 => {
                let (track, note, velocity) = unpack_u8x3(r[2]);
                Self::NoteOn {
                    track,
                    note,
                    velocity,
                    detune_cents: r[3] as i32,
                }
            }
            0x0011 => {
                let (track, note, velocity) = unpack_u8x3(r[2]);
                Self::NoteOff {
                    track,
                    note,
                    velocity,
                }
            }
            0x0012 => Self::AllNotesOff { track_mask: r[2] },
            0x0013 => {
                let (track, cc, value) = unpack_u8x3(r[2]);
                Self::ControlChange { track, cc, value }
            }
            0x0014 => Self::PitchBend {
                track: r[2] as u8,
                bend: r[3] as i32,
            },
            0x0015 => {
                let (track, note, pressure, poly) = unpack_u8x4(r[2]);
                Self::Aftertouch {
                    track,
                    note,
                    pressure,
                    poly: poly != 0,
                }
            }
            0x0020 => Self::SetParam {
                track: r[2] as u8,
                param_id: (r[2] >> 8) as u16,
                value: f32::from_bits(r[3]),
            },
            0x0021 => Self::SetTrackMix {
                track: r[2] as u8,
                gain: f32::from_bits(r[3]),
                pan: f32::from_bits(r[4]),
                mute_solo: r[5],
            },
            0x0022 => {
                let (track, kind) = unpack_u8x2(r[2]);
                Self::SetTrackKind { track, kind }
            }
            0x0023 => {
                let (t_raw, track, sub, _) = unpack_u8x4(r[2]);
                let target = ParamTarget::from_u8(t_raw)?;
                Self::SetZenParam {
                    target,
                    track,
                    sub,
                    param_id: r[3] as u16,
                    value: r[4] as i32,
                }
            }
            0x0024 => Self::LoadTone {
                track: r[2] as u8,
                sdram_addr: r[3],
                byte_len: r[4],
                crc32: r[5],
            },
            0x0025 => Self::LoadKit {
                track: r[2] as u8,
                sdram_addr: r[3],
                byte_len: r[4],
                crc32: r[5],
            },
            0x0026 => Self::DspProbe {
                prog_words: r[2] as u16,
                read_off: r[3] as u16,
                read_words: r[4] as u16,
            },
            0x0027 => Self::DspLoad {
                chan: r[2] as u8,
                prog_words: r[3] as u16,
                zero_dt: r[4] != 0,
                word_off: r[5] as u16,
            },
            0x0028 => Self::DspRun {
                chan: r[2] as u8,
                samples: r[3] as u16,
                leave_running: r[4] != 0,
            },
            0x0029 => Self::DspCapture {
                chan: r[2] as u8,
                prog_words: r[3] as u16,
            },
            0x002A => Self::DspSlotCtl {
                chan: r[2] as u8,
                reg_off: r[3] as u16,
                word: r[4],
            },
            0x002B => Self::DspBringup { chan: r[2] as u8 },
            0x002C => Self::DspScanPin {
                chan: r[2] as u8,
                reg_off: r[3] as u16,
                word: r[4],
                on: r[5] != 0,
            },
            0x002D => Self::DspSelectEntry {
                chan: r[2] as u8,
                entry_hw: r[3] as u16,
            },
            0x0030 => Self::SetTestTone {
                enable: r[2] != 0,
                freq_hz: f32::from_bits(r[3]),
                gain: f32::from_bits(r[4]),
            },
            0x0031 => Self::TriggerPcm {
                slot: r[2] as u8,
                ctrl: r[3],
                base_addr: r[4],
                start_24_8: r[5],
                loop_24_8: r[6],
                end_24_8: r[7],
                pitch_4_28: r[8],
                gain: r[9],
                mxm0_slot: (r[2] >> 8) as u16,
            },
            0x0032 => {
                let (track, op_raw) = unpack_u8x2(r[2]);
                let op = LooperOp::from_u8(op_raw)?;
                Self::LooperCtl {
                    track,
                    op,
                    eram_addr: r[3],
                    sample_frames: r[4],
                    pitch_4_28: r[5],
                    flags: r[6],
                }
            }
            0x0040 => Self::LoadDspProg {
                slot: r[2],
                sdram_addr: r[3],
                byte_len: r[4],
                crc32: r[5],
            },
            0x0050 => Self::SetTransport {
                playing: r[2] != 0,
                bpm_x100: r[3],
                tick_24ppqn: r[4],
            },
            0x0051 => {
                let (accent, level, routing) = unpack_u8x3(r[2]);
                Self::MetronomeTrig {
                    accent: accent != 0,
                    level,
                    routing,
                }
            }
            0x0052 => {
                let (active, pad, step) = unpack_u8x3(r[2]);
                Self::ScatterCtl {
                    active: active != 0,
                    pad,
                    step,
                    track_mask: r[3],
                    fx_flags: r[4],
                }
            }
            _ => return None,
        };
        Some((seq, cmd))
    }
}

impl C1Event {
    /// Encode this telemetry event with sequence number `seq` into a 12-word `StockQ` record.
    pub fn encode(&self, seq: u32) -> [u32; 12] {
        let mut r = [0u32; 12];
        r[1] = seq;
        match *self {
            Self::Heartbeat {
                uptime_ms,
                audio_irqs,
                active_voices,
                cpu_load_permille,
            } => {
                r[0] = tag(C1_MAGIC_HI, 0x0001);
                r[2] = uptime_ms;
                r[3] = audio_irqs;
                r[4] = active_voices;
                r[5] = cpu_load_permille;
            }
            Self::CmdAck {
                ack_seq,
                status,
                detail,
            } => {
                r[0] = tag(C1_MAGIC_HI, 0x0002);
                r[2] = ack_seq;
                r[3] = status;
                r[4] = detail;
            }
            Self::Fault {
                code,
                pc,
                cfsr,
                detail,
            } => {
                r[0] = tag(C1_MAGIC_HI, 0x00FF);
                r[2] = code;
                r[3] = pc;
                r[4] = cfsr;
                r[5] = detail;
            }
        }
        r
    }

    /// Decode a 12-word `StockQ` record into `(seq, C1Event)`.
    pub fn decode(r: &[u32; 12]) -> Option<(u32, Self)> {
        if ((r[0] >> 16) as u16) != C1_MAGIC_HI {
            return None;
        }
        let op = (r[0] & 0xFFFF) as u16;
        let seq = r[1];
        let ev = match op {
            0x0001 => Self::Heartbeat {
                uptime_ms: r[2],
                audio_irqs: r[3],
                active_voices: r[4],
                cpu_load_permille: r[5],
            },
            0x0002 => Self::CmdAck {
                ack_seq: r[2],
                status: r[3],
                detail: r[4],
            },
            0x00FF => Self::Fault {
                code: r[2],
                pc: r[3],
                cfsr: r[4],
                detail: r[5],
            },
            _ => return None,
        };
        Some((seq, ev))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::StockQ;
    use crate::mmio::ipc_queue::WINDOW_STRIDE;

    #[test]
    fn c0_cmd_roundtrip_all_variants() {
        let cases = [
            C0Cmd::Ping {
                cookie: 0xDEAD_BEEF,
            },
            C0Cmd::NoteOn {
                track: 2,
                note: 60,
                velocity: 112,
                detune_cents: -15,
            },
            C0Cmd::NoteOff {
                track: 1,
                note: 64,
                velocity: 0,
            },
            C0Cmd::AllNotesOff { track_mask: 0x0F },
            C0Cmd::DspBringup { chan: 6 },
            C0Cmd::DspBringup { chan: 0 },
            C0Cmd::ControlChange {
                track: 3,
                cc: 74,
                value: 96,
            },
            C0Cmd::PitchBend {
                track: 0,
                bend: -4096,
            },
            C0Cmd::Aftertouch {
                track: 1,
                note: 60,
                pressure: 90,
                poly: true,
            },
            C0Cmd::Aftertouch {
                track: 2,
                note: 0,
                pressure: 64,
                poly: false,
            },
            C0Cmd::SetParam {
                track: 2,
                param_id: 0x0123,
                value: 0.75,
            },
            C0Cmd::SetTrackMix {
                track: 1,
                gain: 0.85,
                pan: -0.25,
                mute_solo: 0x01,
            },
            C0Cmd::SetTrackKind { track: 0, kind: 1 },
            C0Cmd::SetZenParam {
                target: ParamTarget::MasterComp,
                track: 0,
                sub: 2,
                param_id: 0x0015,
                value: -240,
            },
            C0Cmd::LoadTone {
                track: 1,
                sdram_addr: IPC_STAGING_BASE,
                byte_len: 0x660,
                crc32: 0x1122_3344,
            },
            C0Cmd::LoadKit {
                track: 0,
                sdram_addr: IPC_STAGING_BASE + 0x1000,
                byte_len: 0xD00,
                crc32: 0x5566_7788,
            },
            C0Cmd::SetTestTone {
                enable: true,
                freq_hz: 440.0,
                gain: 0.25,
            },
            C0Cmd::TriggerPcm {
                slot: 12,
                ctrl: 0x0800_0900,
                base_addr: 0x1400_0000,
                start_24_8: 0x0000_4000,
                loop_24_8: 0x0000_8000,
                end_24_8: 0x0001_0000,
                pitch_4_28: 0x1000_0000,
                gain: 0x7FFF_0000,
                mxm0_slot: 0x01FD,
            },
            C0Cmd::LooperCtl {
                track: 3,
                op: LooperOp::SetStretch,
                eram_addr: 0x0010_0000,
                sample_frames: 88_200,
                pitch_4_28: 0x1000_0000,
                flags: 0x0001,
            },
            C0Cmd::LoadDspProg {
                slot: 0,
                sdram_addr: 0x60F1_0000,
                byte_len: 4096,
                crc32: 0x1234_5678,
            },
            C0Cmd::SetTransport {
                playing: true,
                bpm_x100: 12000,
                tick_24ppqn: 96,
            },
            C0Cmd::MetronomeTrig {
                accent: true,
                level: 110,
                routing: 1,
            },
            C0Cmd::ScatterCtl {
                active: true,
                pad: 4,
                step: 7,
                track_mask: 0x0000_00FF,
                fx_flags: 0x0000_0003,
            },
        ];

        for (i, cmd) in cases.iter().enumerate() {
            let seq = (i as u32) + 1;
            let raw = cmd.encode(seq);
            assert_eq!(C0Cmd::decode(&raw), Some((seq, *cmd)));
            assert_eq!(C1Event::decode(&raw), None);
        }
    }

    #[test]
    fn c1_event_roundtrip_all_variants() {
        let cases = [
            C1Event::Heartbeat {
                uptime_ms: 12345,
                audio_irqs: 500,
                active_voices: 4,
                cpu_load_permille: 185,
            },
            C1Event::CmdAck {
                ack_seq: 42,
                status: 0,
                detail: 0xCAFE_BABE,
            },
            C1Event::Fault {
                code: 3,
                pc: 0x0110_1234,
                cfsr: 0x0000_8200,
                detail: 0x2008_5B9C,
            },
        ];

        for (i, ev) in cases.iter().enumerate() {
            let seq = (i as u32) + 100;
            let raw = ev.encode(seq);
            assert_eq!(C1Event::decode(&raw), Some((seq, *ev)));
            assert_eq!(C0Cmd::decode(&raw), None);
        }
    }

    #[test]
    fn rejects_bad_magic_and_unknown_opcode() {
        let mut bad = [0u32; 12];
        assert_eq!(C0Cmd::decode(&bad), None);
        assert_eq!(C1Event::decode(&bad), None);

        bad[0] = tag(C0_MAGIC_HI, 0x9999);
        assert_eq!(C0Cmd::decode(&bad), None);

        bad[0] = tag(C1_MAGIC_HI, 0x9999);
        assert_eq!(C1Event::decode(&bad), None);

        // Removed C1Event::Meters (0x0010) must be rejected.
        bad[0] = tag(C1_MAGIC_HI, 0x0010);
        assert_eq!(C1Event::decode(&bad), None);

        // Invalid ParamTarget (> 14) and LooperOp (> 4) must be rejected.
        bad[0] = tag(C0_MAGIC_HI, 0x0023);
        bad[2] = 15;
        assert_eq!(C0Cmd::decode(&bad), None);

        bad[0] = tag(C0_MAGIC_HI, 0x0032);
        bad[2] = 5 << 8;
        assert_eq!(C0Cmd::decode(&bad), None);
    }

    #[test]
    fn staging_bounds_and_crc32_ieee() {
        assert_eq!(crc32_ieee(b"123456789"), 0xCBF4_3926);

        assert!(is_valid_staging_range(IPC_STAGING_BASE, 0x660));
        assert!(is_valid_staging_range(IPC_STAGING_BASE + 0x1000, 0xD00));
        assert!(!is_valid_staging_range(IPC_STAGING_BASE - 4, 0x660));
        assert!(!is_valid_staging_range(IPC_STAGING_BASE + 2, 0x660));
        assert!(!is_valid_staging_range(IPC_STAGING_BASE, 0));
        assert!(!is_valid_staging_range(
            IPC_STAGING_BASE + IPC_STAGING_SIZE - 4,
            8
        ));
        assert!(!is_valid_staging_range(u32::MAX - 3, 16));
    }

    #[test]
    fn stockq_dual_window_ipc_roundtrip() {
        let mut win_a = [0u32; WINDOW_STRIDE / 4];
        let mut win_b = [0u32; WINDOW_STRIDE / 4];
        let q_a = StockQ {
            base: core::ptr::addr_of_mut!(win_a) as usize,
        };
        let q_b = StockQ {
            base: core::ptr::addr_of_mut!(win_b) as usize,
        };

        let cmd = C0Cmd::SetTestTone {
            enable: true,
            freq_hz: 440.0,
            gain: 0.25,
        };
        assert_eq!(unsafe { q_b.post_batch(&cmd.encode(7)) }, Some(0));

        let mut rx = [0u32; 12];
        assert!(unsafe { q_b.recv(&mut rx) }.is_some());
        assert_eq!(C0Cmd::decode(&rx), Some((7, cmd)));

        let ack = C1Event::CmdAck {
            ack_seq: 7,
            status: 0,
            detail: 0,
        };
        assert_eq!(unsafe { q_a.post_batch(&ack.encode(1)) }, Some(0));
        assert!(unsafe { q_a.recv(&mut rx) }.is_some());
        assert_eq!(C1Event::decode(&rx), Some((1, ack)));
    }
}

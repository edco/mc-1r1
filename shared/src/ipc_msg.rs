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

/// Core 0 → Core 1 commands (Window B, `[u32; 12]`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum C0Cmd {
    /// Round-trip health check; Core 1 replies with `C1Event::CmdAck { ack_seq: seq, status: 0, detail: cookie }`.
    Ping { cookie: u32 },
    /// Trigger a voice on `track` (0..3).
    NoteOn {
        track: u8,
        note: u8,
        velocity: u8,
        detune_cents: i32,
    },
    /// Release voice(s) matching `(track, note)`.
    NoteOff { track: u8, note: u8, velocity: u8 },
    /// Silence all active voices on tracks selected by `track_mask` (`0x0F` = all 4 tracks).
    AllNotesOff { track_mask: u32 },
    /// MIDI Control Change (CC 0..127).
    ControlChange { track: u8, cc: u8, value: u8 },
    /// Per-track pitch bend (`-8192..=8191`).
    PitchBend { track: u8, bend: i32 },
    /// Typed synth / FX parameter update.
    SetParam {
        track: u8,
        param_id: u16,
        value: f32,
    },
    /// Per-track mixer level, pan (`-1.0..=1.0`), and mute/solo flags.
    SetTrackMix {
        track: u8,
        gain: f32,
        pan: f32,
        mute_solo: u32,
    },
    /// Stage 5a M4F test-tone generator control.
    SetTestTone {
        enable: bool,
        freq_hz: f32,
        gain: f32,
    },
    /// Stage 5b clean-room DSP program load from shared SDRAM.
    LoadDspProg {
        slot: u32,
        sdram_addr: u32,
        byte_len: u32,
        crc32: u32,
    },
    /// Transport / tempo sync for LFOs and tempo-synced FX.
    SetTransport {
        playing: bool,
        bpm_x100: u32,
        tick_24ppqn: u32,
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
    /// Command acknowledgement matching `seq` from a `C0Cmd`.
    CmdAck {
        ack_seq: u32,
        status: u32,
        detail: u32,
    },
    /// Peak audio levels (`0..=65535`) for master L/R and tracks 0..3.
    Meters {
        master_l: u16,
        master_r: u16,
        tracks: [u16; 4],
        clip_mask: u32,
    },
    /// Non-fatal DSP / DMA overrun or fault report.
    Fault {
        code: u32,
        pc: u32,
        cfsr: u32,
        detail: u32,
    },
}

#[inline]
const fn tag(magic_hi: u16, op: u16) -> u32 {
    ((magic_hi as u32) << 16) | (op as u32)
}

#[inline]
const fn pack_u8x3(a: u8, b: u8, c: u8) -> u32 {
    (a as u32) | ((b as u32) << 8) | ((c as u32) << 16)
}

#[inline]
const fn unpack_u8x3(w: u32) -> (u8, u8, u8) {
    (w as u8, (w >> 8) as u8, (w >> 16) as u8)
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
            0x0030 => Self::SetTestTone {
                enable: r[2] != 0,
                freq_hz: f32::from_bits(r[3]),
                gain: f32::from_bits(r[4]),
            },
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
            Self::Meters {
                master_l,
                master_r,
                tracks,
                clip_mask,
            } => {
                r[0] = tag(C1_MAGIC_HI, 0x0010);
                r[2] = (master_l as u32) | ((master_r as u32) << 16);
                r[3] = (tracks[0] as u32) | ((tracks[1] as u32) << 16);
                r[4] = (tracks[2] as u32) | ((tracks[3] as u32) << 16);
                r[5] = clip_mask;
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
            0x0010 => Self::Meters {
                master_l: r[2] as u16,
                master_r: (r[2] >> 16) as u16,
                tracks: [
                    r[3] as u16,
                    (r[3] >> 16) as u16,
                    r[4] as u16,
                    (r[4] >> 16) as u16,
                ],
                clip_mask: r[5],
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
            C0Cmd::ControlChange {
                track: 3,
                cc: 74,
                value: 96,
            },
            C0Cmd::PitchBend {
                track: 0,
                bend: -4096,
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
            C0Cmd::SetTestTone {
                enable: true,
                freq_hz: 440.0,
                gain: 0.25,
            },
            C0Cmd::LoadDspProg {
                slot: 0,
                sdram_addr: 0x6040_0000,
                byte_len: 4096,
                crc32: 0x1234_5678,
            },
            C0Cmd::SetTransport {
                playing: true,
                bpm_x100: 12000,
                tick_24ppqn: 96,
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
            C1Event::Meters {
                master_l: 30000,
                master_r: 31000,
                tracks: [1000, 2000, 3000, 4000],
                clip_mask: 0x02,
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

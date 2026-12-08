//! Pure-Rust, `#![no_std]` MIDI 1.0 byte-stream parser and USB-MIDI 4-byte event packet codec.
//!
//! Used by both Core 0 (`midi_din.rs` SCI Channel 6 + USB-MIDI) and host tests.
//! Handles running status, velocity-0 Note-Off normalization, interleaved real-time
//! bytes (`0xF8..=0xFF`), SysEx collection/RQ1/DT1 (re-exported from [`crate::sysex`]),
//! and standard 12-TET MIDI note → Hz conversion.

pub use crate::sysex::*;

/// Decoded MIDI 1.0 message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MidiMsg {
    NoteOff { ch: u8, note: u8, vel: u8 },
    NoteOn { ch: u8, note: u8, vel: u8 },
    PolyAftertouch { ch: u8, note: u8, pressure: u8 },
    ControlChange { ch: u8, cc: u8, val: u8 },
    ProgramChange { ch: u8, prog: u8 },
    ChannelPressure { ch: u8, pressure: u8 },
    /// Signed 14-bit pitch bend centered at `0` (`-8192..=8191`).
    PitchBend { ch: u8, value: i16 },
    Clock,
    Start,
    Continue,
    Stop,
    ActiveSensing,
    SystemReset,
}

/// Stateful MIDI 1.0 byte-stream parser (running status + real-time + SysEx).
#[derive(Clone, Debug)]
pub struct MidiByteParser {
    running_status: u8,
    in_sysex: bool,
    data: [u8; 2],
    data_len: u8,
    expected: u8,
}

impl Default for MidiByteParser {
    fn default() -> Self {
        Self::new()
    }
}

impl MidiByteParser {
    pub const fn new() -> Self {
        Self {
            running_status: 0,
            in_sysex: false,
            data: [0; 2],
            data_len: 0,
            expected: 0,
        }
    }

    /// Feed one raw byte from a UART/DIN MIDI RX stream.
    /// Real-time bytes (`0xF8..=0xFF`) return immediately without disturbing running status.
    pub fn feed(&mut self, byte: u8) -> Option<MidiMsg> {
        // Real-time messages (0xF8..=0xFF) can appear anywhere, even mid-message or mid-SysEx.
        if byte >= 0xF8 {
            return match byte {
                0xF8 => Some(MidiMsg::Clock),
                0xFA => Some(MidiMsg::Start),
                0xFB => Some(MidiMsg::Continue),
                0xFC => Some(MidiMsg::Stop),
                0xFE => Some(MidiMsg::ActiveSensing),
                0xFF => Some(MidiMsg::SystemReset),
                _ => None,
            };
        }

        // Status byte (bit 7 set, < 0xF8).
        if (byte & 0x80) != 0 {
            if byte == 0xF0 {
                self.in_sysex = true;
                self.running_status = 0;
                self.data_len = 0;
                self.expected = 0;
                return None;
            }
            if byte == 0xF7 {
                self.in_sysex = false;
                self.running_status = 0;
                self.data_len = 0;
                self.expected = 0;
                return None;
            }
            self.in_sysex = false;
            self.data_len = 0;
            if byte >= 0xF0 {
                // System common cancels running status.
                self.running_status = 0;
                self.expected = match byte {
                    0xF1 | 0xF3 => 1,
                    0xF2 => 2,
                    _ => 0,
                };
                return None;
            }
            // Channel voice message (0x80..=0xEF): update running status.
            self.running_status = byte;
            self.expected = expected_data_bytes(byte);
            return None;
        }

        // Data byte (0x00..=0x7F).
        if self.in_sysex || self.expected == 0 {
            return None;
        }
        if self.running_status == 0 {
            // Skipping system-common payload bytes.
            self.data_len += 1;
            if self.data_len >= self.expected {
                self.data_len = 0;
                self.expected = 0;
            }
            return None;
        }

        self.data[self.data_len as usize] = byte;
        self.data_len += 1;
        if self.data_len < self.expected {
            return None;
        }
        self.data_len = 0;
        decode_channel_msg(self.running_status, self.data[0], self.data[1])
    }
}

#[inline]
const fn expected_data_bytes(status: u8) -> u8 {
    match status & 0xF0 {
        0xC0 | 0xD0 => 1,
        0x80 | 0x90 | 0xA0 | 0xB0 | 0xE0 => 2,
        _ => 0,
    }
}

/// Decode a channel-voice status + data bytes, normalizing `NoteOn(vel=0)` to `NoteOff`.
#[inline]
pub const fn decode_channel_msg(status: u8, d1: u8, d2: u8) -> Option<MidiMsg> {
    let ch = status & 0x0F;
    let d1 = d1 & 0x7F;
    let d2 = d2 & 0x7F;
    match status & 0xF0 {
        0x80 => Some(MidiMsg::NoteOff {
            ch,
            note: d1,
            vel: d2,
        }),
        0x90 => {
            if d2 == 0 {
                Some(MidiMsg::NoteOff {
                    ch,
                    note: d1,
                    vel: 0,
                })
            } else {
                Some(MidiMsg::NoteOn {
                    ch,
                    note: d1,
                    vel: d2,
                })
            }
        }
        0xA0 => Some(MidiMsg::PolyAftertouch {
            ch,
            note: d1,
            pressure: d2,
        }),
        0xB0 => Some(MidiMsg::ControlChange {
            ch,
            cc: d1,
            val: d2,
        }),
        0xC0 => Some(MidiMsg::ProgramChange { ch, prog: d1 }),
        0xD0 => Some(MidiMsg::ChannelPressure { ch, pressure: d1 }),
        0xE0 => {
            let raw = (d1 as i16) | ((d2 as i16) << 7);
            Some(MidiMsg::PitchBend {
                ch,
                value: raw - 8192,
            })
        }
        _ => None,
    }
}

/// Decode one standard 4-byte USB-MIDI Event Packet `[cable_cin, b0, b1, b2]`.
pub const fn usb_midi_decode(pkt: [u8; 4]) -> Option<MidiMsg> {
    let cin = pkt[0] & 0x0F;
    match cin {
        0x8..=0xE => decode_channel_msg(pkt[1], pkt[2], pkt[3]),
        0xF => match pkt[1] {
            0xF8 => Some(MidiMsg::Clock),
            0xFA => Some(MidiMsg::Start),
            0xFB => Some(MidiMsg::Continue),
            0xFC => Some(MidiMsg::Stop),
            0xFE => Some(MidiMsg::ActiveSensing),
            0xFF => Some(MidiMsg::SystemReset),
            _ => None,
        },
        _ => None,
    }
}

/// Encode a [`MidiMsg`] into a standard 4-byte USB-MIDI Event Packet for `cable` (`0..=15`).
pub const fn usb_midi_encode(cable: u8, msg: MidiMsg) -> [u8; 4] {
    let hi = (cable & 0x0F) << 4;
    match msg {
        MidiMsg::NoteOff { ch, note, vel } => [hi | 0x8, 0x80 | (ch & 0x0F), note & 0x7F, vel & 0x7F],
        MidiMsg::NoteOn { ch, note, vel } => [hi | 0x9, 0x90 | (ch & 0x0F), note & 0x7F, vel & 0x7F],
        MidiMsg::PolyAftertouch { ch, note, pressure } => {
            [hi | 0xA, 0xA0 | (ch & 0x0F), note & 0x7F, pressure & 0x7F]
        }
        MidiMsg::ControlChange { ch, cc, val } => {
            [hi | 0xB, 0xB0 | (ch & 0x0F), cc & 0x7F, val & 0x7F]
        }
        MidiMsg::ProgramChange { ch, prog } => [hi | 0xC, 0xC0 | (ch & 0x0F), prog & 0x7F, 0],
        MidiMsg::ChannelPressure { ch, pressure } => {
            [hi | 0xD, 0xD0 | (ch & 0x0F), pressure & 0x7F, 0]
        }
        MidiMsg::PitchBend { ch, value } => {
            let clamped = if value < -8192 {
                -8192
            } else if value > 8191 {
                8191
            } else {
                value
            };
            let raw = (clamped + 8192) as u16;
            [
                hi | 0xE,
                0xE0 | (ch & 0x0F),
                (raw & 0x7F) as u8,
                ((raw >> 7) & 0x7F) as u8,
            ]
        }
        MidiMsg::Clock => [hi | 0xF, 0xF8, 0, 0],
        MidiMsg::Start => [hi | 0xF, 0xFA, 0, 0],
        MidiMsg::Continue => [hi | 0xF, 0xFB, 0, 0],
        MidiMsg::Stop => [hi | 0xF, 0xFC, 0, 0],
        MidiMsg::ActiveSensing => [hi | 0xF, 0xFE, 0, 0],
        MidiMsg::SystemReset => [hi | 0xF, 0xFF, 0, 0],
    }
}

/// Convert MIDI note number `0..=127` to Hz (`A4 = 69 -> 440.0 Hz`, 12-TET).
pub fn midi_note_to_hz(note: u8) -> f32 {
    const SEMI: [f32; 12] = [
        1.0,
        1.059_463_1,
        1.122_462,
        1.189_207_1,
        1.259_921_1,
        1.334_839_8,
        1.414_213_5,
        1.498_307_1,
        1.587_401,
        1.681_792_9,
        1.781_797_4,
        1.887_748_6,
    ];
    let n = (note & 0x7F) as i32;
    let rel = n - 69;
    let oct = rel.div_euclid(12);
    let semi = rel.rem_euclid(12) as usize;
    let mut hz = 440.0f32 * SEMI[semi];
    if oct > 0 {
        for _ in 0..oct {
            hz *= 2.0;
        }
    } else if oct < 0 {
        for _ in 0..(-oct) {
            hz *= 0.5;
        }
    }
    hz
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn running_status_and_vel0_note_off() {
        let mut p = MidiByteParser::new();
        let stream = [0x90, 60, 100, 64, 90, 60, 0];
        let mut out = [None; 7];
        for (i, &b) in stream.iter().enumerate() {
            out[i] = p.feed(b);
        }
        assert_eq!(out[2], Some(MidiMsg::NoteOn { ch: 0, note: 60, vel: 100 }));
        assert_eq!(out[4], Some(MidiMsg::NoteOn { ch: 0, note: 64, vel: 90 }));
        assert_eq!(out[6], Some(MidiMsg::NoteOff { ch: 0, note: 60, vel: 0 }));
    }

    #[test]
    fn interleaved_realtime_and_sysex_skip() {
        let mut p = MidiByteParser::new();
        assert_eq!(p.feed(0xB2), None);
        assert_eq!(p.feed(74), None);
        assert_eq!(p.feed(0xF8), Some(MidiMsg::Clock)); // interleaved!
        assert_eq!(
            p.feed(64),
            Some(MidiMsg::ControlChange {
                ch: 2,
                cc: 74,
                val: 64
            })
        );
        // SysEx ignored, but real-time inside SysEx still passes through.
        assert_eq!(p.feed(0xF0), None);
        assert_eq!(p.feed(0x41), None);
        assert_eq!(p.feed(0xFA), Some(MidiMsg::Start));
        assert_eq!(p.feed(0xF7), None);
        // Running status was cleared by SysEx.
        assert_eq!(p.feed(60), None);
    }

    #[test]
    fn usb_midi_roundtrip_all_kinds() {
        let cases = [
            MidiMsg::NoteOn { ch: 3, note: 69, vel: 127 },
            MidiMsg::NoteOff { ch: 3, note: 69, vel: 0 },
            MidiMsg::ControlChange { ch: 1, cc: 1, val: 64 },
            MidiMsg::ProgramChange { ch: 9, prog: 42 },
            MidiMsg::ChannelPressure { ch: 0, pressure: 55 },
            MidiMsg::PitchBend { ch: 0, value: 0 },
            MidiMsg::PitchBend { ch: 0, value: -8192 },
            MidiMsg::PitchBend { ch: 0, value: 8191 },
            MidiMsg::Clock,
            MidiMsg::Start,
            MidiMsg::Stop,
        ];
        for msg in cases {
            let pkt = usb_midi_encode(0, msg);
            assert_eq!(usb_midi_decode(pkt), Some(msg));
        }
    }

    #[test]
    fn note_to_hz_accuracy() {
        assert!((midi_note_to_hz(69) - 440.0).abs() < 0.01);
        assert!((midi_note_to_hz(57) - 220.0).abs() < 0.01);
        assert!((midi_note_to_hz(81) - 880.0).abs() < 0.01);
        assert!((midi_note_to_hz(60) - 261.6256).abs() < 0.05);
    }
}

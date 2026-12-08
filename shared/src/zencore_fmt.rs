//! ZEN-Core Tone (`0x598`/`0x660`), Drum Kit (`0xD00`), and Total FX parameter codecs.
//!
//! Vendor oracles (`App1_Main_decrypted.bin`):
//! - `TonePcmExSlotRead` (`0x0110_DA9A`): `0x660` record decode & `ver < 0x23` `PENV.vcrv = 1` rule.
//! - `KitPcmxSlotRead` (`0x0110_DCE0`) / `KitSlotLoadGate` (`0x0111_0972`): `0xD00` Drum Kit decode.
//! - `PatchDspProgLaneWrite` (`0x0110_A106`): `KPTL` key slot fields (`+0x08` pan, `+0x0C` out_asgn, `+0x0D` key_ofst).

/// Size of a `tone_pcmx_*` (ver `0x14`) record (`CMN`..`EQ`).
pub const TONE_PCMX_SIZE: usize = 0x598;
/// Size of a `tone_pcmEx_*` (ver `0x17`) record (`CMN`..`SPTL[4]`).
pub const TONE_PCMEX_SIZE: usize = 0x660;
/// Size of a `kit_pcmx_*` (ver `0x12`) record.
pub const KIT_REC_SIZE: usize = 0xD00;
/// Number of MIDI key slots in a ZEN-Core Drum Kit (MIDI notes `21..=108`).
pub const KIT_NUM_KEYS: usize = 88;
/// First MIDI note represented in `KPTL[88]` / `KEQ[88]`.
pub const KIT_FIRST_MIDI_NOTE: u8 = 21;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FmtError {
    Truncated,
    BadRange,
    BadVersion,
    BadTable,
}

#[inline]
fn le_u16(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}

#[inline]
fn le_i16(b: &[u8], o: usize) -> i16 {
    i16::from_le_bytes([b[o], b[o + 1]])
}

#[inline]
fn put_u16(b: &mut [u8], o: usize, v: u16) {
    b[o..o + 2].copy_from_slice(&v.to_le_bytes());
}

#[inline]
fn put_i16(b: &mut [u8], o: usize, v: i16) {
    b[o..o + 2].copy_from_slice(&v.to_le_bytes());
}

/// Tone Common (`CMN`, 64 B at `+0`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToneCmn {
    pub name: [u8; 16],
    pub category: u8,
    pub level: u8,
    pub pan: i8,
    pub priority: u8,
    pub pit_crs: i8,
    pub pit_fine: i8,
    pub octave: i8,
    pub stretch: u8,
    pub analog_feel: u8,
    pub mono_poly: u8,
    pub legato_sw: u8,
    pub retrig_intvl: u8,
    pub porta_sw: u8,
    pub porta_mode: u8,
    pub porta_type: u8,
    pub porta_start: u8,
    pub porta_time: u16,
    pub bend_range_up: u8,
    pub bend_range_dw: u8,
    pub bend_mode: u8,
    pub soft_level_sens: u8,
    pub porta_crv: u8,
    pub ptl_lfo_lock: u8,
}

impl Default for ToneCmn {
    fn default() -> Self {
        Self {
            name: *b"Init Tone       ",
            category: 0,
            level: 100,
            pan: 0,
            priority: 0,
            pit_crs: 0,
            pit_fine: 0,
            octave: 0,
            stretch: 0,
            analog_feel: 0,
            mono_poly: 1,
            legato_sw: 0,
            retrig_intvl: 0,
            porta_sw: 0,
            porta_mode: 0,
            porta_type: 0,
            porta_start: 0,
            porta_time: 0,
            bend_range_up: 2,
            bend_range_dw: 2,
            bend_mode: 0,
            soft_level_sens: 0,
            porta_crv: 0,
            ptl_lfo_lock: 0,
        }
    }
}

impl ToneCmn {
    pub fn from_bytes(b: &[u8]) -> Result<Self, FmtError> {
        if b.len() < 64 {
            return Err(FmtError::Truncated);
        }
        let mut name = [0u8; 16];
        name.copy_from_slice(&b[0..16]);
        let category = b[16];
        let level = b[20];
        if category > 49 || level > 127 {
            return Err(FmtError::BadRange);
        }
        Ok(Self {
            name,
            category,
            level,
            pan: b[21] as i8,
            priority: b[24],
            pit_crs: b[25] as i8,
            pit_fine: b[26] as i8,
            octave: b[27] as i8,
            stretch: b[28],
            analog_feel: b[29],
            mono_poly: b[30],
            legato_sw: b[31],
            retrig_intvl: b[32],
            porta_sw: b[33],
            porta_mode: b[34],
            porta_type: b[35],
            porta_start: b[37],
            porta_time: le_u16(b, 38),
            bend_range_up: b[40],
            bend_range_dw: b[41],
            bend_mode: b[42],
            soft_level_sens: b[43],
            porta_crv: b[48],
            ptl_lfo_lock: b[49],
        })
    }

    pub fn write_bytes(&self, b: &mut [u8]) {
        b[0..64].fill(0);
        b[0..16].copy_from_slice(&self.name);
        b[16] = self.category;
        b[20] = self.level;
        b[21] = self.pan as u8;
        b[24] = self.priority;
        b[25] = self.pit_crs as u8;
        b[26] = self.pit_fine as u8;
        b[27] = self.octave as u8;
        b[28] = self.stretch;
        b[29] = self.analog_feel;
        b[30] = self.mono_poly;
        b[31] = self.legato_sw;
        b[32] = self.retrig_intvl;
        b[33] = self.porta_sw;
        b[34] = self.porta_mode;
        b[35] = self.porta_type;
        b[37] = self.porta_start;
        put_u16(b, 38, self.porta_time);
        b[40] = self.bend_range_up;
        b[41] = self.bend_range_dw;
        b[42] = self.bend_mode;
        b[43] = self.soft_level_sens;
        b[48] = self.porta_crv;
        b[49] = self.ptl_lfo_lock;
    }
}

/// Shared 80-byte Multi-FX block (used by Tone `+64`, Kit `+0x1C`, and Project MFX 1–3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MfxBlock {
    pub mfx_type: u8,
    pub mfx_switch: u8,
    pub cho_send: u8,
    pub rev_send: u8,
    pub ctrl_src: [u8; 4],
    pub ctrl_sens: [i8; 4],
    pub ctrl_asgn: [u8; 4],
    pub params: [i16; 32],
}

impl Default for MfxBlock {
    fn default() -> Self {
        Self::new()
    }
}

impl MfxBlock {
    pub const fn new() -> Self {
        Self {
            mfx_type: 0,
            mfx_switch: 0,
            cho_send: 0,
            rev_send: 0,
            ctrl_src: [0; 4],
            ctrl_sens: [0; 4],
            ctrl_asgn: [0; 4],
            params: [0; 32],
        }
    }

    pub fn from_bytes(b: &[u8]) -> Result<Self, FmtError> {
        if b.len() < 80 {
            return Err(FmtError::Truncated);
        }
        let mfx_type = b[0];
        if mfx_type > 90 {
            return Err(FmtError::BadRange);
        }
        let mut ctrl_src = [0u8; 4];
        let mut ctrl_sens = [0i8; 4];
        let mut ctrl_asgn = [0u8; 4];
        for i in 0..4 {
            ctrl_src[i] = b[4 + i * 2];
            ctrl_sens[i] = b[5 + i * 2] as i8;
            ctrl_asgn[i] = b[12 + i];
        }
        let mut params = [0i16; 32];
        for (i, p) in params.iter_mut().enumerate() {
            *p = le_i16(b, 16 + i * 2);
        }
        Ok(Self {
            mfx_type,
            mfx_switch: b[1],
            cho_send: b[2],
            rev_send: b[3],
            ctrl_src,
            ctrl_sens,
            ctrl_asgn,
            params,
        })
    }

    pub fn write_bytes(&self, b: &mut [u8]) {
        b[0] = self.mfx_type;
        b[1] = self.mfx_switch;
        b[2] = self.cho_send;
        b[3] = self.rev_send;
        for i in 0..4 {
            b[4 + i * 2] = self.ctrl_src[i];
            b[5 + i * 2] = self.ctrl_sens[i] as u8;
            b[12 + i] = self.ctrl_asgn[i];
        }
        for (i, &p) in self.params.iter().enumerate() {
            put_i16(b, 16 + i * 2, p);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TonePmtSlot {
    pub ptl_sw: u8,
    pub krange_lo: u8,
    pub krange_up: u8,
    pub kfade_lo: u8,
    pub kfade_up: u8,
    pub vrange_lo: u8,
    pub vrange_up: u8,
    pub vfade_lo: u8,
    pub vfade_up: u8,
}

impl Default for TonePmtSlot {
    fn default() -> Self {
        Self {
            ptl_sw: 0,
            krange_lo: 0,
            krange_up: 127,
            kfade_lo: 0,
            kfade_up: 0,
            vrange_lo: 1,
            vrange_up: 127,
            vfade_lo: 0,
            vfade_up: 0,
        }
    }
}

/// Partial Mix Table (`PMT`, 56 B at `+144`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TonePmt {
    pub vel_ctrl: u8,
    pub level_crv: u8,
    pub slots: [TonePmtSlot; 4],
}

impl Default for TonePmt {
    fn default() -> Self {
        let mut slots = [TonePmtSlot::default(); 4];
        slots[0].ptl_sw = 1;
        Self {
            vel_ctrl: 0,
            level_crv: 1,
            slots,
        }
    }
}

impl TonePmt {
    pub fn from_bytes(b: &[u8]) -> Result<Self, FmtError> {
        if b.len() < 56 {
            return Err(FmtError::Truncated);
        }
        let mut slots = [TonePmtSlot::default(); 4];
        for (i, s) in slots.iter_mut().enumerate() {
            let o = 8 + i * 12;
            *s = TonePmtSlot {
                ptl_sw: b[o],
                krange_lo: b[o + 4],
                krange_up: b[o + 5],
                kfade_lo: b[o + 6],
                kfade_up: b[o + 7],
                vrange_lo: b[o + 8],
                vrange_up: b[o + 9],
                vfade_lo: b[o + 10],
                vfade_up: b[o + 11],
            };
        }
        Ok(Self {
            vel_ctrl: b[4],
            level_crv: b[5],
            slots,
        })
    }

    pub fn write_bytes(&self, b: &mut [u8]) {
        b[0..56].fill(0);
        b[4] = self.vel_ctrl;
        b[5] = self.level_crv;
        for (i, s) in self.slots.iter().enumerate() {
            let o = 8 + i * 12;
            b[o] = s.ptl_sw;
            b[o + 4] = s.krange_lo;
            b[o + 5] = s.krange_up;
            b[o + 6] = s.kfade_lo;
            b[o + 7] = s.kfade_up;
            b[o + 8] = s.vrange_lo;
            b[o + 9] = s.vrange_up;
            b[o + 10] = s.vfade_lo;
            b[o + 11] = s.vfade_up;
        }
    }
}

/// Matrix Control slot (`12 B`: `src: u8`, `4 × (dst, sens)` + 3 B pad).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct MctlSlot {
    pub src: u8,
    pub dst: [u8; 4],
    pub sens: [i8; 4],
}

/// Tone Partial (`PTL`, 124 B at `+200`, stride `124`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TonePtl {
    pub level: u8,
    pub pit_crs: i8,
    pub pit_fine: i8,
    pub pit_rnd: u16,
    pub pan: i8,
    pub pan_kf: i8,
    pub pan_rnd: u8,
    pub pan_alt: i8,
    pub env_mode: u8,
    pub delay_mode: u8,
    pub dly_time_sync: u8,
    pub dly_time_note: u8,
    pub dly_time: u16,
    pub cho_send: u8,
    pub rev_send: u8,
    pub rx_bend_sw: u8,
    pub rx_expr_sw: u8,
    pub rx_hold_sw: u8,
    pub rx_redamp_sw: u8,
    pub out_asgn: u8,
    pub wav_gtype: u8,
    pub wav_gid: u16,
    pub wav_num_l: u16,
    pub wav_num_r: u16,
    pub wav_gain: u8,
    pub fxm_sw: u8,
    pub fxm_color: u8,
    pub fxm_depth: u8,
    pub pit_kf: i16,
    pub soft_eq_sens: u8,
    pub filter_type: u8,
    pub cutoff: u16,
    pub cutoff_kf: i16,
    pub cutoff_vcrv: u8,
    pub cutoff_vsens: i8,
    pub reso: u16,
    pub reso_vsens: i8,
    pub bias_level: i8,
    pub bias_pos: u8,
    pub bias_dir: u8,
    pub level_vcrv: u8,
    pub level_vsens: i8,
    pub penv_tkf: i8,
    pub fenv_tkf: i8,
    pub aenv_tkf: i8,
    pub vib_pit_sens: i8,
    pub vib_cut_sens: i8,
    pub vib_amp_sens: i8,
    pub mctl: [MctlSlot; 4],
    pub damp_free: u8,
    pub stereo_width: u8,
    pub stereo_detn: i8,
    pub df_dcy_ofst: i8,
    pub tempo_sync: u8,
}

impl Default for TonePtl {
    fn default() -> Self {
        Self {
            level: 100,
            pit_crs: 0,
            pit_fine: 0,
            pit_rnd: 0,
            pan: 0,
            pan_kf: 0,
            pan_rnd: 0,
            pan_alt: 0,
            env_mode: 1,
            delay_mode: 0,
            dly_time_sync: 0,
            dly_time_note: 0,
            dly_time: 0,
            cho_send: 0,
            rev_send: 0,
            rx_bend_sw: 1,
            rx_expr_sw: 1,
            rx_hold_sw: 1,
            rx_redamp_sw: 0,
            out_asgn: 0,
            wav_gtype: 0,
            wav_gid: 0,
            wav_num_l: 0,
            wav_num_r: 0,
            wav_gain: 3,
            fxm_sw: 0,
            fxm_color: 0,
            fxm_depth: 0,
            pit_kf: 100,
            soft_eq_sens: 0,
            filter_type: 1,
            cutoff: 1023,
            cutoff_kf: 0,
            cutoff_vcrv: 1,
            cutoff_vsens: 0,
            reso: 0,
            reso_vsens: 0,
            bias_level: 0,
            bias_pos: 60,
            bias_dir: 0,
            level_vcrv: 1,
            level_vsens: 0,
            penv_tkf: 0,
            fenv_tkf: 0,
            aenv_tkf: 0,
            vib_pit_sens: 0,
            vib_cut_sens: 0,
            vib_amp_sens: 0,
            mctl: [MctlSlot::default(); 4],
            damp_free: 0,
            stereo_width: 0,
            stereo_detn: 0,
            df_dcy_ofst: 0,
            tempo_sync: 0,
        }
    }
}

impl TonePtl {
    pub fn from_bytes(b: &[u8]) -> Result<Self, FmtError> {
        if b.len() < 124 {
            return Err(FmtError::Truncated);
        }
        let mut mctl = [MctlSlot::default(); 4];
        for (i, slot) in mctl.iter_mut().enumerate() {
            let o = 60 + i * 12;
            slot.src = b[o];
            for j in 0..4 {
                slot.dst[j] = b[o + 1 + j * 2];
                slot.sens[j] = b[o + 2 + j * 2] as i8;
            }
        }
        Ok(Self {
            level: b[0],
            pit_crs: b[2] as i8,
            pit_fine: b[3] as i8,
            pit_rnd: le_u16(b, 4),
            pan: b[6] as i8,
            pan_kf: b[7] as i8,
            pan_rnd: b[8],
            pan_alt: b[9] as i8,
            env_mode: b[10],
            delay_mode: b[11],
            dly_time_sync: b[12],
            dly_time_note: b[13],
            dly_time: le_u16(b, 14),
            cho_send: b[16],
            rev_send: b[17],
            rx_bend_sw: b[18],
            rx_expr_sw: b[19],
            rx_hold_sw: b[20],
            rx_redamp_sw: b[21],
            out_asgn: b[22],
            wav_gtype: b[23],
            wav_gid: le_u16(b, 24),
            wav_num_l: le_u16(b, 26),
            wav_num_r: le_u16(b, 28),
            wav_gain: b[30],
            fxm_sw: b[31],
            fxm_color: b[32],
            fxm_depth: b[33],
            pit_kf: le_i16(b, 34),
            soft_eq_sens: b[36],
            filter_type: b[37],
            cutoff: le_u16(b, 40),
            cutoff_kf: le_i16(b, 42),
            cutoff_vcrv: b[44],
            cutoff_vsens: b[45] as i8,
            reso: le_u16(b, 46),
            reso_vsens: b[48] as i8,
            bias_level: b[49] as i8,
            bias_pos: b[50],
            bias_dir: b[51],
            level_vcrv: b[52],
            level_vsens: b[53] as i8,
            penv_tkf: b[54] as i8,
            fenv_tkf: b[55] as i8,
            aenv_tkf: b[56] as i8,
            vib_pit_sens: b[57] as i8,
            vib_cut_sens: b[58] as i8,
            vib_amp_sens: b[59] as i8,
            mctl,
            damp_free: b[108],
            stereo_width: b[109],
            stereo_detn: b[110] as i8,
            df_dcy_ofst: b[111] as i8,
            tempo_sync: b[112],
        })
    }

    pub fn write_bytes(&self, b: &mut [u8]) {
        b[0..124].fill(0);
        b[0] = self.level;
        b[2] = self.pit_crs as u8;
        b[3] = self.pit_fine as u8;
        put_u16(b, 4, self.pit_rnd);
        b[6] = self.pan as u8;
        b[7] = self.pan_kf as u8;
        b[8] = self.pan_rnd;
        b[9] = self.pan_alt as u8;
        b[10] = self.env_mode;
        b[11] = self.delay_mode;
        b[12] = self.dly_time_sync;
        b[13] = self.dly_time_note;
        put_u16(b, 14, self.dly_time);
        b[16] = self.cho_send;
        b[17] = self.rev_send;
        b[18] = self.rx_bend_sw;
        b[19] = self.rx_expr_sw;
        b[20] = self.rx_hold_sw;
        b[21] = self.rx_redamp_sw;
        b[22] = self.out_asgn;
        b[23] = self.wav_gtype;
        put_u16(b, 24, self.wav_gid);
        put_u16(b, 26, self.wav_num_l);
        put_u16(b, 28, self.wav_num_r);
        b[30] = self.wav_gain;
        b[31] = self.fxm_sw;
        b[32] = self.fxm_color;
        b[33] = self.fxm_depth;
        put_i16(b, 34, self.pit_kf);
        b[36] = self.soft_eq_sens;
        b[37] = self.filter_type;
        put_u16(b, 40, self.cutoff);
        put_i16(b, 42, self.cutoff_kf);
        b[44] = self.cutoff_vcrv;
        b[45] = self.cutoff_vsens as u8;
        put_u16(b, 46, self.reso);
        b[48] = self.reso_vsens as u8;
        b[49] = self.bias_level as u8;
        b[50] = self.bias_pos;
        b[51] = self.bias_dir;
        b[52] = self.level_vcrv;
        b[53] = self.level_vsens as u8;
        b[54] = self.penv_tkf as u8;
        b[55] = self.fenv_tkf as u8;
        b[56] = self.aenv_tkf as u8;
        b[57] = self.vib_pit_sens as u8;
        b[58] = self.vib_cut_sens as u8;
        b[59] = self.vib_amp_sens as u8;
        for (i, slot) in self.mctl.iter().enumerate() {
            let o = 60 + i * 12;
            b[o] = slot.src;
            for j in 0..4 {
                b[o + 1 + j * 2] = slot.dst[j];
                b[o + 2 + j * 2] = slot.sens[j] as u8;
            }
        }
        b[108] = self.damp_free;
        b[109] = self.stereo_width;
        b[110] = self.stereo_detn as u8;
        b[111] = self.df_dcy_ofst as u8;
        b[112] = self.tempo_sync;
    }
}

/// Pitch Envelope (`PENV`, 24 B at `+696`, stride `24`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TonePenv {
    pub depth: i8,
    pub vsens: i8,
    pub t1_vsens: i8,
    pub t4_vsens: i8,
    pub t: [u16; 4],
    pub l: [i16; 5],
    pub vcrv: u8,
}

impl Default for TonePenv {
    fn default() -> Self {
        Self {
            depth: 0,
            vsens: 0,
            t1_vsens: 0,
            t4_vsens: 0,
            t: [0, 0, 0, 0],
            l: [0, 240, 240, 240, 0],
            vcrv: 1,
        }
    }
}

impl TonePenv {
    pub fn from_bytes(b: &[u8]) -> Result<Self, FmtError> {
        if b.len() < 24 {
            return Err(FmtError::Truncated);
        }
        Ok(Self {
            depth: b[0] as i8,
            vsens: b[1] as i8,
            t1_vsens: b[2] as i8,
            t4_vsens: b[3] as i8,
            t: [le_u16(b, 4), le_u16(b, 6), le_u16(b, 8), le_u16(b, 10)],
            l: [
                le_i16(b, 12),
                le_i16(b, 14),
                le_i16(b, 16),
                le_i16(b, 18),
                le_i16(b, 20),
            ],
            vcrv: b[22],
        })
    }

    pub fn write_bytes(&self, b: &mut [u8]) {
        b[0..24].fill(0);
        b[0] = self.depth as u8;
        b[1] = self.vsens as u8;
        b[2] = self.t1_vsens as u8;
        b[3] = self.t4_vsens as u8;
        for i in 0..4 {
            put_u16(b, 4 + i * 2, self.t[i]);
        }
        for i in 0..5 {
            put_i16(b, 12 + i * 2, self.l[i]);
        }
        b[22] = self.vcrv;
    }
}

/// Filter Envelope (`FENV`, 24 B at `+792`, stride `24`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToneFenv {
    pub depth: i8,
    pub vcrv: u8,
    pub vsens: i8,
    pub t1_vsens: i8,
    pub t4_vsens: i8,
    pub t: [u16; 4],
    pub l: [u16; 5],
}

impl Default for ToneFenv {
    fn default() -> Self {
        Self {
            depth: 0,
            vcrv: 1,
            vsens: 0,
            t1_vsens: 0,
            t4_vsens: 0,
            t: [0, 200, 200, 200],
            l: [0, 1023, 512, 512, 0],
        }
    }
}

impl ToneFenv {
    pub fn from_bytes(b: &[u8]) -> Result<Self, FmtError> {
        if b.len() < 24 {
            return Err(FmtError::Truncated);
        }
        Ok(Self {
            depth: b[0] as i8,
            vcrv: b[1],
            vsens: b[2] as i8,
            t1_vsens: b[3] as i8,
            t4_vsens: b[4] as i8,
            t: [le_u16(b, 6), le_u16(b, 8), le_u16(b, 10), le_u16(b, 12)],
            l: [
                le_u16(b, 14),
                le_u16(b, 16),
                le_u16(b, 18),
                le_u16(b, 20),
                le_u16(b, 22),
            ],
        })
    }

    pub fn write_bytes(&self, b: &mut [u8]) {
        b[0..24].fill(0);
        b[0] = self.depth as u8;
        b[1] = self.vcrv;
        b[2] = self.vsens as u8;
        b[3] = self.t1_vsens as u8;
        b[4] = self.t4_vsens as u8;
        for i in 0..4 {
            put_u16(b, 6 + i * 2, self.t[i]);
        }
        for i in 0..5 {
            put_u16(b, 14 + i * 2, self.l[i]);
        }
    }
}

/// Amp Envelope (`AENV`, 16 B at `+888`, stride `16`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToneAenv {
    pub t1_vsens: i8,
    pub t4_vsens: i8,
    pub t: [u16; 4],
    pub l: [u16; 3],
}

impl Default for ToneAenv {
    fn default() -> Self {
        Self {
            t1_vsens: 0,
            t4_vsens: 0,
            t: [0, 200, 200, 100],
            l: [1023, 1023, 1023],
        }
    }
}

impl ToneAenv {
    pub fn from_bytes(b: &[u8]) -> Result<Self, FmtError> {
        if b.len() < 16 {
            return Err(FmtError::Truncated);
        }
        Ok(Self {
            t1_vsens: b[0] as i8,
            t4_vsens: b[1] as i8,
            t: [le_u16(b, 2), le_u16(b, 4), le_u16(b, 6), le_u16(b, 8)],
            l: [le_u16(b, 10), le_u16(b, 12), le_u16(b, 14)],
        })
    }

    pub fn write_bytes(&self, b: &mut [u8]) {
        b[0] = self.t1_vsens as u8;
        b[1] = self.t4_vsens as u8;
        for i in 0..4 {
            put_u16(b, 2 + i * 2, self.t[i]);
        }
        for i in 0..3 {
            put_u16(b, 10 + i * 2, self.l[i]);
        }
    }
}

/// Partial LFO (`LFO1`/`LFO2`, 52 B each; 2 per partial at `+952`, stride `104`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PartialLfo {
    pub form: u8,
    pub rate_sync: u8,
    pub rate_note: u8,
    pub step_max: u8,
    pub rate: u16,
    pub ofst: i8,
    pub rate_detn: u8,
    pub delay: u16,
    pub delay_kf: i8,
    pub fade_mode: u8,
    pub fade: u16,
    pub key_trig: u8,
    pub pit_depth: i8,
    pub tvf_depth: i8,
    pub tva_depth: i8,
    pub pan_depth: i8,
    pub phase_pos: u8,
    pub steps: [i8; 16],
    pub step_curves: [u8; 16],
}

impl Default for PartialLfo {
    fn default() -> Self {
        Self {
            form: 0,
            rate_sync: 0,
            rate_note: 10,
            step_max: 15,
            rate: 300,
            ofst: 0,
            rate_detn: 0,
            delay: 0,
            delay_kf: 0,
            fade_mode: 0,
            fade: 0,
            key_trig: 0,
            pit_depth: 0,
            tvf_depth: 0,
            tva_depth: 0,
            pan_depth: 0,
            phase_pos: 0,
            steps: [0; 16],
            step_curves: [0; 16],
        }
    }
}

impl PartialLfo {
    pub fn from_bytes(b: &[u8]) -> Result<Self, FmtError> {
        if b.len() < 52 {
            return Err(FmtError::Truncated);
        }
        let mut steps = [0i8; 16];
        let mut step_curves = [0u8; 16];
        for i in 0..16 {
            steps[i] = b[20 + i] as i8;
            step_curves[i] = b[36 + i];
        }
        Ok(Self {
            form: b[0],
            rate_sync: b[1],
            rate_note: b[2],
            step_max: b[3],
            rate: le_u16(b, 4),
            ofst: b[6] as i8,
            rate_detn: b[7],
            delay: le_u16(b, 8),
            delay_kf: b[10] as i8,
            fade_mode: b[11],
            fade: le_u16(b, 12),
            key_trig: b[14],
            pit_depth: b[15] as i8,
            tvf_depth: b[16] as i8,
            tva_depth: b[17] as i8,
            pan_depth: b[18] as i8,
            phase_pos: b[19],
            steps,
            step_curves,
        })
    }

    pub fn write_bytes(&self, b: &mut [u8]) {
        b[0] = self.form;
        b[1] = self.rate_sync;
        b[2] = self.rate_note;
        b[3] = self.step_max;
        put_u16(b, 4, self.rate);
        b[6] = self.ofst as u8;
        b[7] = self.rate_detn;
        put_u16(b, 8, self.delay);
        b[10] = self.delay_kf as u8;
        b[11] = self.fade_mode;
        put_u16(b, 12, self.fade);
        b[14] = self.key_trig;
        b[15] = self.pit_depth as u8;
        b[16] = self.tvf_depth as u8;
        b[17] = self.tva_depth as u8;
        b[18] = self.pan_depth as u8;
        b[19] = self.phase_pos;
        for i in 0..16 {
            b[20 + i] = self.steps[i] as u8;
            b[36 + i] = self.step_curves[i];
        }
    }
}

/// Shared 3-band EQ (`16 B`: Tone `EQ[4]` at `+1368` and Drum `KEQ[88]` at `+0x780`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PartialEq3 {
    pub lo_gain: i16,
    pub mid_gain: i16,
    pub hi_gain: i16,
    pub lo_freq: u16,
    pub mid_freq: u16,
    pub hi_freq: u16,
    pub mid_q: u8,
    pub sw: u8,
}

impl Default for PartialEq3 {
    fn default() -> Self {
        Self {
            lo_gain: 0,
            mid_gain: 0,
            hi_gain: 0,
            lo_freq: 200,
            mid_freq: 1000,
            hi_freq: 2000,
            mid_q: 10,
            sw: 0,
        }
    }
}

impl PartialEq3 {
    pub fn from_bytes(b: &[u8]) -> Result<Self, FmtError> {
        if b.len() < 16 {
            return Err(FmtError::Truncated);
        }
        Ok(Self {
            lo_gain: le_i16(b, 0),
            mid_gain: le_i16(b, 2),
            hi_gain: le_i16(b, 4),
            lo_freq: le_u16(b, 6),
            mid_freq: le_u16(b, 8),
            hi_freq: le_u16(b, 10),
            mid_q: b[12],
            sw: b[13],
        })
    }

    pub fn write_bytes(&self, b: &mut [u8]) {
        b[0..16].fill(0);
        put_i16(b, 0, self.lo_gain);
        put_i16(b, 2, self.mid_gain);
        put_i16(b, 4, self.hi_gain);
        put_u16(b, 6, self.lo_freq);
        put_u16(b, 8, self.mid_freq);
        put_u16(b, 10, self.hi_freq);
        b[12] = self.mid_q;
        b[13] = self.sw;
    }
}

/// Synth Common (`SCMN`, 9 B at `+1432`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct ToneScmn {
    pub unison_sw: u8,
    pub unison_size: u8,
    pub unison_detn: u8,
    pub bend_range_fine_up: u8,
    pub bend_range_fine_dw: u8,
    pub rnd_pit_val: u8,
    pub rnd_pit_num: u8,
    pub condition: u8,
}

impl ToneScmn {
    pub fn from_bytes(b: &[u8]) -> Result<Self, FmtError> {
        if b.len() < 9 {
            return Err(FmtError::Truncated);
        }
        Ok(Self {
            unison_sw: b[0],
            unison_size: b[1],
            unison_detn: b[2],
            bend_range_fine_up: b[4],
            bend_range_fine_dw: b[5],
            rnd_pit_val: b[6],
            rnd_pit_num: b[7],
            condition: b[8],
        })
    }

    pub fn write_bytes(&self, b: &mut [u8]) {
        b[0..9].fill(0);
        b[0] = self.unison_sw;
        b[1] = self.unison_size;
        b[2] = self.unison_detn;
        b[4] = self.bend_range_fine_up;
        b[5] = self.bend_range_fine_dw;
        b[6] = self.rnd_pit_val;
        b[7] = self.rnd_pit_num;
        b[8] = self.condition;
    }
}

/// Synth Partial Mix (`SPMT`, 48 B at `+1440`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct ToneSpmt {
    pub struct12: u8,
    pub struct34: u8,
    pub ring12_level: u8,
    pub ring34_level: u8,
    pub ring_osc_level: [u8; 4],
    pub xmod12_depth: u16,
    pub xmod34_depth: u16,
    pub xmod_osc_level: [u8; 4],
    pub ptl_phs_lock: u8,
    pub xmod2_12_depth: u8,
    pub xmod2_34_depth: u8,
}

impl ToneSpmt {
    pub fn from_bytes(b: &[u8]) -> Result<Self, FmtError> {
        if b.len() < 48 {
            return Err(FmtError::Truncated);
        }
        Ok(Self {
            struct12: b[12],
            struct34: b[13],
            ring12_level: b[16],
            ring34_level: b[17],
            ring_osc_level: [b[18], b[19], b[20], b[21]],
            xmod12_depth: le_u16(b, 24),
            xmod34_depth: le_u16(b, 26),
            xmod_osc_level: [b[28], b[29], b[30], b[31]],
            ptl_phs_lock: b[32],
            xmod2_12_depth: b[33],
            xmod2_34_depth: b[34],
        })
    }

    pub fn write_bytes(&self, b: &mut [u8]) {
        b[0..48].fill(0);
        b[12] = self.struct12;
        b[13] = self.struct34;
        b[16] = self.ring12_level;
        b[17] = self.ring34_level;
        b[18..22].copy_from_slice(&self.ring_osc_level);
        put_u16(b, 24, self.xmod12_depth);
        put_u16(b, 26, self.xmod34_depth);
        b[28..32].copy_from_slice(&self.xmod_osc_level);
        b[32] = self.ptl_phs_lock;
        b[33] = self.xmod2_12_depth;
        b[34] = self.xmod2_34_depth;
    }
}

/// Synth Partial (`SPTL`, 36 B at `+1488`, stride `36`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct ToneSptl {
    pub osc_type: u8,
    pub va_form: u8,
    pub sync_wav_num: u16,
    pub pw: u8,
    pub pwm_depth: i8,
    pub ssaw_detune: u8,
    pub click_type: u8,
    pub hpf_cutoff: u16,
    pub filter_type: u8,
    pub filter_slope: u8,
    pub adsr_env_sw: u8,
    pub fat: u8,
    pub vcf_type: u8,
    pub osc_att: u8,
    pub cutoff_kf_bp: u8,
    pub va_invert_sw: u8,
    pub fenv_fine_depth: i8,
    pub penv_lfo_trig_sw: u8,
    pub fenv_lfo_trig_sw: u8,
    pub aenv_lfo_trig_sw: u8,
    pub pitch_down_depth: u8,
    pub vcf_gc: u8,
}

impl ToneSptl {
    pub fn from_bytes(b: &[u8]) -> Result<Self, FmtError> {
        if b.len() < 36 {
            return Err(FmtError::Truncated);
        }
        Ok(Self {
            osc_type: b[0],
            va_form: b[1],
            sync_wav_num: le_u16(b, 2),
            pw: b[4],
            pwm_depth: b[5] as i8,
            ssaw_detune: b[6],
            click_type: b[7],
            hpf_cutoff: le_u16(b, 8),
            filter_type: b[10],
            filter_slope: b[11],
            adsr_env_sw: b[12],
            fat: b[13],
            vcf_type: b[14],
            osc_att: b[15],
            cutoff_kf_bp: b[16],
            va_invert_sw: b[17],
            fenv_fine_depth: b[18] as i8,
            penv_lfo_trig_sw: b[19],
            fenv_lfo_trig_sw: b[20],
            aenv_lfo_trig_sw: b[21],
            pitch_down_depth: b[22],
            vcf_gc: b[23],
        })
    }

    pub fn write_bytes(&self, b: &mut [u8]) {
        b[0..36].fill(0);
        b[0] = self.osc_type;
        b[1] = self.va_form;
        put_u16(b, 2, self.sync_wav_num);
        b[4] = self.pw;
        b[5] = self.pwm_depth as u8;
        b[6] = self.ssaw_detune;
        b[7] = self.click_type;
        put_u16(b, 8, self.hpf_cutoff);
        b[10] = self.filter_type;
        b[11] = self.filter_slope;
        b[12] = self.adsr_env_sw;
        b[13] = self.fat;
        b[14] = self.vcf_type;
        b[15] = self.osc_att;
        b[16] = self.cutoff_kf_bp;
        b[17] = self.va_invert_sw;
        b[18] = self.fenv_fine_depth as u8;
        b[19] = self.penv_lfo_trig_sw;
        b[20] = self.fenv_lfo_trig_sw;
        b[21] = self.aenv_lfo_trig_sw;
        b[22] = self.pitch_down_depth;
        b[23] = self.vcf_gc;
    }
}

/// Complete partial bundle (`PTL` + `PENV` + `FENV` + `AENV` + `LFO1/2` + `EQ` + `SPTL`).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct TonePartial {
    pub ptl: TonePtl,
    pub penv: TonePenv,
    pub fenv: ToneFenv,
    pub aenv: ToneAenv,
    pub lfo: [PartialLfo; 2],
    pub eq: PartialEq3,
    pub sptl: ToneSptl,
}

/// Complete ZEN-Core Tone (`0x598` PCMX or `0x660` PCM-EX).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ZenTone {
    pub cmn: ToneCmn,
    pub mfx: MfxBlock,
    pub pmt: TonePmt,
    pub partials: [TonePartial; 4],
    pub scmn: ToneScmn,
    pub spmt: ToneSpmt,
}

impl ZenTone {
    /// Decode a `0x598`-byte (`tone_pcmx`) or `0x660`-byte (`tone_pcmEx`) record.
    pub fn from_pcmx_bytes(buf: &[u8]) -> Result<Self, FmtError> {
        Self::from_pcmx_bytes_with_ver(buf, 0x23)
    }

    /// Decode with explicit container version (`ver < 0x23` forces `penv[i].vcrv = 1` per
    /// `TonePcmExSlotRead` `0x0110_DA9A`).
    pub fn from_pcmx_bytes_with_ver(buf: &[u8], ver: u16) -> Result<Self, FmtError> {
        if buf.len() < TONE_PCMX_SIZE {
            return Err(FmtError::Truncated);
        }
        let cmn = ToneCmn::from_bytes(&buf[0..64])?;
        let mfx = MfxBlock::from_bytes(&buf[64..144])?;
        let pmt = TonePmt::from_bytes(&buf[144..200])?;

        let has_ex = buf.len() >= TONE_PCMEX_SIZE;
        let scmn = if has_ex {
            ToneScmn::from_bytes(&buf[1432..1441])?
        } else {
            ToneScmn::default()
        };
        let spmt = if has_ex {
            ToneSpmt::from_bytes(&buf[1440..1488])?
        } else {
            ToneSpmt::default()
        };

        let mut partials = [
            TonePartial::default(),
            TonePartial::default(),
            TonePartial::default(),
            TonePartial::default(),
        ];
        for (i, p) in partials.iter_mut().enumerate() {
            p.ptl = TonePtl::from_bytes(&buf[200 + i * 124..200 + (i + 1) * 124])?;
            p.penv = TonePenv::from_bytes(&buf[696 + i * 24..696 + (i + 1) * 24])?;
            if ver < 0x23 {
                p.penv.vcrv = 1;
            }
            p.fenv = ToneFenv::from_bytes(&buf[792 + i * 24..792 + (i + 1) * 24])?;
            p.aenv = ToneAenv::from_bytes(&buf[888 + i * 16..888 + (i + 1) * 16])?;
            p.lfo[0] = PartialLfo::from_bytes(&buf[952 + i * 104..952 + i * 104 + 52])?;
            p.lfo[1] = PartialLfo::from_bytes(&buf[952 + i * 104 + 52..952 + (i + 1) * 104])?;
            p.eq = PartialEq3::from_bytes(&buf[1368 + i * 16..1368 + (i + 1) * 16])?;
            if has_ex {
                p.sptl = ToneSptl::from_bytes(&buf[1488 + i * 36..1488 + (i + 1) * 36])?;
            }
        }

        Ok(Self {
            cmn,
            mfx,
            pmt,
            partials,
            scmn,
            spmt,
        })
    }

    pub fn to_pcmex_bytes(&self, out: &mut [u8; TONE_PCMEX_SIZE]) {
        out.fill(0);
        self.cmn.write_bytes(&mut out[0..64]);
        self.mfx.write_bytes(&mut out[64..144]);
        self.pmt.write_bytes(&mut out[144..200]);
        for (i, p) in self.partials.iter().enumerate() {
            p.ptl
                .write_bytes(&mut out[200 + i * 124..200 + (i + 1) * 124]);
            p.penv
                .write_bytes(&mut out[696 + i * 24..696 + (i + 1) * 24]);
            p.fenv
                .write_bytes(&mut out[792 + i * 24..792 + (i + 1) * 24]);
            p.aenv
                .write_bytes(&mut out[888 + i * 16..888 + (i + 1) * 16]);
            p.lfo[0].write_bytes(&mut out[952 + i * 104..952 + i * 104 + 52]);
            p.lfo[1].write_bytes(&mut out[952 + i * 104 + 52..952 + (i + 1) * 104]);
            p.eq.write_bytes(&mut out[1368 + i * 16..1368 + (i + 1) * 16]);
            p.sptl
                .write_bytes(&mut out[1488 + i * 36..1488 + (i + 1) * 36]);
        }
        self.scmn.write_bytes(&mut out[1432..1441]);
        self.spmt.write_bytes(&mut out[1440..1488]);
    }
}

/// Drum Kit Common (`KCMN`, 28 B at `+0x000`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KitCmn {
    pub name: [u8; 16],
    pub phrase: u16,
    pub level: u8,
    pub phrase_vel_rate: u8,
    pub phrase_vel_shift: i8,
}

impl Default for KitCmn {
    fn default() -> Self {
        Self {
            name: *b"Init Kit        ",
            phrase: 0,
            level: 100,
            phrase_vel_rate: 100,
            phrase_vel_shift: 0,
        }
    }
}

/// Drum Kit Compressor (`KCMP`, 8 B at `+0x070`, 6 buses).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct KitComp {
    pub sw: u8,
    pub attack: u8,
    pub release: u8,
    pub threshold: i8,
    pub ratio: u8,
    pub knee: u8,
    pub post_gain: i8,
    pub out_asgn: u8,
}

/// Drum Kit Key Slot (`KPTL`, 20 B at `+0x0A0`, 88 keys MIDI `21..=108`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KitKeySlot {
    pub inst_num: u16,
    pub inst_gtype: u8,
    pub inst_gid: i16,
    pub level: u8,
    pub pan: i8,
    pub cho_send: u8,
    pub rev_send: u8,
    pub mute_grp: u8,
    pub out_asgn: u8,
    pub key_ofst: i8,
    pub pit_fine_ofst: i8,
    pub cutoff_ofst: i8,
    pub reso_ofst: i8,
    pub tva_atk_ofst: i8,
    pub tva_dcy_ofst: i8,
    pub tva_rel_ofst: i8,
}

impl Default for KitKeySlot {
    fn default() -> Self {
        Self {
            inst_num: 0,
            inst_gtype: 0,
            inst_gid: 0,
            level: 127,
            pan: 0,
            cho_send: 0,
            rev_send: 0,
            mute_grp: 0,
            out_asgn: 0,
            key_ofst: 0,
            pit_fine_ofst: 0,
            cutoff_ofst: 0,
            reso_ofst: 0,
            tva_atk_ofst: 0,
            tva_dcy_ofst: 0,
            tva_rel_ofst: 0,
        }
    }
}

/// Complete ZEN-Core Drum Kit (`0xD00` = 3328 bytes).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZenKit {
    pub cmn: KitCmn,
    pub mfx: MfxBlock,
    pub comps: [KitComp; 6],
    pub keys: [KitKeySlot; KIT_NUM_KEYS],
    pub eqs: [PartialEq3; KIT_NUM_KEYS],
}

impl Default for ZenKit {
    fn default() -> Self {
        Self {
            cmn: KitCmn::default(),
            mfx: MfxBlock::default(),
            comps: [KitComp::default(); 6],
            keys: [KitKeySlot::default(); KIT_NUM_KEYS],
            eqs: [PartialEq3::default(); KIT_NUM_KEYS],
        }
    }
}

impl ZenKit {
    pub fn from_bytes(buf: &[u8]) -> Result<Self, FmtError> {
        if buf.len() < KIT_REC_SIZE {
            return Err(FmtError::Truncated);
        }
        let mut name = [0u8; 16];
        name.copy_from_slice(&buf[0..16]);
        let level = buf[20];
        if level > 127 {
            return Err(FmtError::BadRange);
        }
        let cmn = KitCmn {
            name,
            phrase: le_u16(buf, 18),
            level,
            phrase_vel_rate: buf[23],
            phrase_vel_shift: buf[24] as i8,
        };
        let mfx = MfxBlock::from_bytes(&buf[0x1C..0x1C + 80])?;
        let mut comps = [KitComp::default(); 6];
        for (i, c) in comps.iter_mut().enumerate() {
            let o = 0x70 + i * 8;
            *c = KitComp {
                sw: buf[o],
                attack: buf[o + 1],
                release: buf[o + 2],
                threshold: buf[o + 3] as i8,
                ratio: buf[o + 4],
                knee: buf[o + 5],
                post_gain: buf[o + 6] as i8,
                out_asgn: buf[o + 7],
            };
        }
        let mut keys = [KitKeySlot::default(); KIT_NUM_KEYS];
        for (i, k) in keys.iter_mut().enumerate() {
            let o = 0xA0 + i * 20;
            *k = KitKeySlot {
                inst_num: le_u16(buf, o),
                inst_gtype: buf[o + 2],
                inst_gid: le_i16(buf, o + 4),
                level: buf[o + 6],
                pan: buf[o + 8] as i8,
                cho_send: buf[o + 9],
                rev_send: buf[o + 10],
                mute_grp: buf[o + 11],
                out_asgn: buf[o + 12],
                key_ofst: buf[o + 13] as i8,
                pit_fine_ofst: buf[o + 14] as i8,
                cutoff_ofst: buf[o + 15] as i8,
                reso_ofst: buf[o + 16] as i8,
                tva_atk_ofst: buf[o + 17] as i8,
                tva_dcy_ofst: buf[o + 18] as i8,
                tva_rel_ofst: buf[o + 19] as i8,
            };
        }
        let mut eqs = [PartialEq3::default(); KIT_NUM_KEYS];
        for (i, eq) in eqs.iter_mut().enumerate() {
            *eq = PartialEq3::from_bytes(&buf[0x780 + i * 16..0x780 + (i + 1) * 16])?;
        }
        Ok(Self {
            cmn,
            mfx,
            comps,
            keys,
            eqs,
        })
    }

    pub fn to_bytes(&self, out: &mut [u8; KIT_REC_SIZE]) {
        out.fill(0);
        out[0..16].copy_from_slice(&self.cmn.name);
        out[16] = 0xCD;
        out[17] = 0xCD;
        put_u16(out, 18, self.cmn.phrase);
        out[20] = self.cmn.level;
        out[21] = 0xCD;
        out[22] = 0xCD;
        out[23] = self.cmn.phrase_vel_rate;
        out[24] = self.cmn.phrase_vel_shift as u8;
        out[25] = 0xCD;
        out[26] = 0xCD;
        out[27] = 0xCD;
        self.mfx.write_bytes(&mut out[0x1C..0x1C + 80]);
        for (i, c) in self.comps.iter().enumerate() {
            let o = 0x70 + i * 8;
            out[o] = c.sw;
            out[o + 1] = c.attack;
            out[o + 2] = c.release;
            out[o + 3] = c.threshold as u8;
            out[o + 4] = c.ratio;
            out[o + 5] = c.knee;
            out[o + 6] = c.post_gain as u8;
            out[o + 7] = c.out_asgn;
        }
        for (i, k) in self.keys.iter().enumerate() {
            let o = 0xA0 + i * 20;
            put_u16(out, o, k.inst_num);
            out[o + 2] = k.inst_gtype;
            out[o + 3] = 0xCD;
            put_i16(out, o + 4, k.inst_gid);
            out[o + 6] = k.level;
            out[o + 7] = 0xCD;
            out[o + 8] = k.pan as u8;
            out[o + 9] = k.cho_send;
            out[o + 10] = k.rev_send;
            out[o + 11] = k.mute_grp;
            out[o + 12] = k.out_asgn;
            out[o + 13] = k.key_ofst as u8;
            out[o + 14] = k.pit_fine_ofst as u8;
            out[o + 15] = k.cutoff_ofst as u8;
            out[o + 16] = k.reso_ofst as u8;
            out[o + 17] = k.tva_atk_ofst as u8;
            out[o + 18] = k.tva_dcy_ofst as u8;
            out[o + 19] = k.tva_rel_ofst as u8;
        }
        for (i, eq) in self.eqs.iter().enumerate() {
            eq.write_bytes(&mut out[0x780 + i * 16..0x780 + (i + 1) * 16]);
        }
    }
}

/// 5-Band Track / Master EQ (`10 00 18 00` / `10 00 39 00`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MasterEq5 {
    pub sw: u8,
    pub input_gain: i8,
    pub lo_gain: i8,
    pub m1_gain: i8,
    pub m2_gain: i8,
    pub m3_gain: i8,
    pub hi_gain: i8,
    pub freqs: [u8; 5],
    pub mid_qs: [u8; 3],
}

impl Default for MasterEq5 {
    fn default() -> Self {
        Self::new()
    }
}

impl MasterEq5 {
    pub const fn new() -> Self {
        Self {
            sw: 0,
            input_gain: 0,
            lo_gain: 0,
            m1_gain: 0,
            m2_gain: 0,
            m3_gain: 0,
            hi_gain: 0,
            freqs: [4, 10, 14, 18, 22],
            mid_qs: [5, 5, 5],
        }
    }
}

/// Project Delay/Chorus (`10 00 26 00`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DelayChorusBlock {
    pub sw: u8,
    pub effect_type: u8,
    pub level: u8,
    pub rev_send: u8,
    pub params: [i16; 20],
}

impl Default for DelayChorusBlock {
    fn default() -> Self {
        Self::new()
    }
}

impl DelayChorusBlock {
    pub const fn new() -> Self {
        Self {
            sw: 0,
            effect_type: 0,
            level: 100,
            rev_send: 0,
            params: [0; 20],
        }
    }
}

/// Project Reverb (`10 00 27 00`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReverbBlock {
    pub sw: u8,
    pub effect_type: u8,
    pub level: u8,
    pub params: [i16; 20],
}

impl Default for ReverbBlock {
    fn default() -> Self {
        Self::new()
    }
}

impl ReverbBlock {
    pub const fn new() -> Self {
        Self {
            sw: 0,
            effect_type: 0,
            level: 64,
            params: [0; 20],
        }
    }
}

/// Single band of the 3-Band Master Compressor (`10 00 3A 00`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MasterCompBand {
    pub attack: u8,
    pub release: u8,
    pub threshold: i8,
    pub ratio: u8,
    pub knee: u8,
    pub gain: i8,
}

impl MasterCompBand {
    pub const fn new() -> Self {
        Self {
            attack: 10,
            release: 30,
            threshold: -12,
            ratio: 2,
            knee: 6,
            gain: 0,
        }
    }
}

impl Default for MasterCompBand {
    fn default() -> Self {
        Self::new()
    }
}

/// 3-Band Master Compressor (`10 00 3A 00`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MasterComp3Band {
    pub sw: u8,
    pub bands: [MasterCompBand; 3],
    pub split_freq: [u8; 2],
    pub release_sync: [u8; 3],
}

impl Default for MasterComp3Band {
    fn default() -> Self {
        Self::new()
    }
}

impl MasterComp3Band {
    pub const fn new() -> Self {
        Self {
            sw: 0,
            bands: [MasterCompBand::new(); 3],
            split_freq: [10, 20],
            release_sync: [0; 3],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tone_pcmx_and_pcmex_roundtrip_with_signed_values() {
        let mut pcmx = [0u8; TONE_PCMX_SIZE];
        pcmx[0..16].copy_from_slice(b"Piano 1         ");
        pcmx[16] = 1;
        pcmx[20] = 75;
        pcmx[21] = (-64i8) as u8;
        pcmx[64] = 0; // mfx_type
        put_i16(&mut pcmx, 64 + 16, -20000);
        put_i16(&mut pcmx, 696 + 12, -511); // penv[0].l[0]
        pcmx[696 + 22] = 0; // vcrv before ver < 0x23 fixup

        let t = ZenTone::from_pcmx_bytes_with_ver(&pcmx, 0x14).unwrap();
        assert_eq!(&t.cmn.name, b"Piano 1         ");
        assert_eq!(t.cmn.category, 1);
        assert_eq!(t.cmn.level, 75);
        assert_eq!(t.cmn.pan, -64);
        assert_eq!(t.mfx.params[0], -20000);
        assert_eq!(t.partials[0].penv.l[0], -511);
        assert_eq!(t.partials[0].penv.vcrv, 1);

        let mut pcmex = [0u8; TONE_PCMEX_SIZE];
        t.to_pcmex_bytes(&mut pcmex);
        // Set PCM-EX fields matching tone_pcmEx_ky022[0] ("AX Classic Lead").
        pcmex[0..16].copy_from_slice(b"AX Classic Lead ");
        pcmex[16] = 34;
        pcmex[20] = 80;
        pcmex[64] = 39;
        pcmex[1432 + 1] = 4; // unison_size
        pcmex[1432 + 2] = 20; // unison_detn

        let t2 = ZenTone::from_pcmx_bytes(&pcmex).unwrap();
        assert_eq!(t2.cmn.category, 34);
        assert_eq!(t2.mfx.mfx_type, 39);
        assert_eq!(t2.scmn.unison_size, 4);
        assert_eq!(t2.scmn.unison_detn, 20);

        let mut rt = [0u8; TONE_PCMEX_SIZE];
        t2.to_pcmex_bytes(&mut rt);
        let t3 = ZenTone::from_pcmx_bytes(&rt).unwrap();
        assert_eq!(t2, t3);
    }

    #[test]
    fn kit_pcmx_roundtrip_and_key_offsets() {
        let mut raw = [0u8; KIT_REC_SIZE];
        raw[0..16].copy_from_slice(b"TR-909 3        ");
        raw[20] = 120;
        // Key 36 = idx 15 @ 0xA0 + 15*20
        let k36 = 0xA0 + 15 * 20;
        put_u16(&mut raw, k36, 49);
        raw[k36 + 6] = 127;
        raw[k36 + 8] = (-12i8) as u8; // pan
        raw[k36 + 10] = 30; // rev
        raw[k36 + 12] = 1; // out_asgn
        raw[k36 + 13] = (-3i8) as u8; // key_ofst
        // Key 42/46 mute_grp = 1
        raw[0xA0 + 21 * 20 + 11] = 1;
        raw[0xA0 + 25 * 20 + 11] = 1;
        // Key 48 pan = +20
        raw[0xA0 + 27 * 20 + 8] = 20;
        // Key 36 EQ
        let eq36 = 0x780 + 15 * 16;
        put_u16(&mut raw, eq36 + 6, 200);
        put_u16(&mut raw, eq36 + 8, 1000);
        put_u16(&mut raw, eq36 + 10, 2000);
        raw[eq36 + 12] = 10;
        raw[eq36 + 13] = 1;

        let kit = ZenKit::from_bytes(&raw).unwrap();
        assert_eq!(kit.cmn.level, 120);
        assert_eq!(kit.keys[15].inst_num, 49);
        assert_eq!(kit.keys[15].pan, -12);
        assert_eq!(kit.keys[15].rev_send, 30);
        assert_eq!(kit.keys[15].out_asgn, 1);
        assert_eq!(kit.keys[15].key_ofst, -3);
        assert_eq!(kit.keys[21].mute_grp, 1);
        assert_eq!(kit.keys[27].pan, 20);
        assert_eq!(kit.eqs[15].lo_freq, 200);
        assert_eq!(kit.eqs[15].mid_q, 10);
        assert_eq!(kit.eqs[15].sw, 1);

        let mut rt = [0u8; KIT_REC_SIZE];
        kit.to_bytes(&mut rt);
        assert_eq!(ZenKit::from_bytes(&rt).unwrap(), kit);
    }

    #[test]
    fn range_and_truncation_validation() {
        assert_eq!(
            ZenTone::from_pcmx_bytes(&[0u8; TONE_PCMX_SIZE - 1]),
            Err(FmtError::Truncated)
        );
        assert_eq!(
            ZenKit::from_bytes(&[0u8; KIT_REC_SIZE - 1]),
            Err(FmtError::Truncated)
        );

        let mut bad = [0u8; TONE_PCMX_SIZE];
        bad[16] = 50;
        assert_eq!(ZenTone::from_pcmx_bytes(&bad), Err(FmtError::BadRange));
        bad[16] = 0;
        bad[20] = 128;
        assert_eq!(ZenTone::from_pcmx_bytes(&bad), Err(FmtError::BadRange));
        bad[20] = 100;
        bad[64] = 91;
        assert_eq!(ZenTone::from_pcmx_bytes(&bad), Err(FmtError::BadRange));
    }
}

//! Task 4.3 — Pure `#![no_std]` Partial Modulation Engine, Envelopes, LFO & Filters.
//!
//! Zero `unsafe`, zero MMIO. Implements 1 kHz 5-stage envelopes (PENV/FENV/AENV),
//! 11-shape LFO, keyfollow, `g_awModCurveSrc` shaping, 4-slot modulation matrix,
//! ZDF-SVF filter coefficients, and pre-scaled (`0.25`) 3-band RBJ biquad EQ.

use core::f32::consts::PI;

pub const CONTROL_RATE_HZ: f32 = 1000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnvStage {
    Idle = 0,
    Attack1 = 1,
    Attack2 = 2,
    Decay = 3,
    Sustain = 4,
    Release = 5,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnvParams {
    pub t1_ms: u16,
    pub t2_ms: u16,
    pub t3_ms: u16,
    pub t4_ms: u16,
    pub l0: f32,
    pub l1: f32,
    pub l2: f32,
    pub l3: f32,
}

impl Default for EnvParams {
    fn default() -> Self {
        Self {
            t1_ms: 5,
            t2_ms: 20,
            t3_ms: 250,
            t4_ms: 150,
            l0: 0.0,
            l1: 1.0,
            l2: 0.85,
            l3: 0.7,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Adsr5Env {
    pub stage: EnvStage,
    pub value: f32,
    stage_ticks: u32,
    start_val: f32,
}

impl Adsr5Env {
    pub const fn new() -> Self {
        Self {
            stage: EnvStage::Idle,
            value: 0.0,
            stage_ticks: 0,
            start_val: 0.0,
        }
    }

    pub fn trigger(&mut self, p: &EnvParams) {
        self.stage = EnvStage::Attack1;
        self.value = p.l0;
        self.start_val = p.l0;
        self.stage_ticks = 0;
    }

    pub fn release(&mut self) {
        if self.stage != EnvStage::Idle {
            self.stage = EnvStage::Release;
            self.start_val = self.value;
            self.stage_ticks = 0;
        }
    }

    /// Advance 1 ms (`1 kHz` control tick).
    pub fn tick_1ms(&mut self, p: &EnvParams) -> f32 {
        match self.stage {
            EnvStage::Idle => {
                self.value = 0.0;
            }
            EnvStage::Attack1 => {
                let dur = (p.t1_ms as u32).max(1);
                self.stage_ticks += 1;
                let frac = (self.stage_ticks as f32 / dur as f32).min(1.0);
                self.value = self.start_val + (p.l1 - self.start_val) * frac;
                if self.stage_ticks >= dur {
                    self.stage = EnvStage::Attack2;
                    self.start_val = p.l1;
                    self.stage_ticks = 0;
                }
            }
            EnvStage::Attack2 => {
                let dur = (p.t2_ms as u32).max(1);
                self.stage_ticks += 1;
                let frac = (self.stage_ticks as f32 / dur as f32).min(1.0);
                self.value = self.start_val + (p.l2 - self.start_val) * frac;
                if self.stage_ticks >= dur {
                    self.stage = EnvStage::Decay;
                    self.start_val = p.l2;
                    self.stage_ticks = 0;
                }
            }
            EnvStage::Decay => {
                let dur = (p.t3_ms as u32).max(1);
                self.stage_ticks += 1;
                let frac = (self.stage_ticks as f32 / dur as f32).min(1.0);
                self.value = self.start_val + (p.l3 - self.start_val) * frac;
                if self.stage_ticks >= dur {
                    self.stage = EnvStage::Sustain;
                    self.value = p.l3;
                    self.stage_ticks = 0;
                }
            }
            EnvStage::Sustain => {
                self.value = p.l3;
            }
            EnvStage::Release => {
                let dur = (p.t4_ms as u32).max(1);
                self.stage_ticks += 1;
                let frac = (self.stage_ticks as f32 / dur as f32).min(1.0);
                self.value = self.start_val * (1.0 - frac);
                if self.stage_ticks >= dur {
                    self.stage = EnvStage::Idle;
                    self.value = 0.0;
                }
            }
        }
        self.value
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum LfoShape {
    Sin = 0,
    Tri = 1,
    SawUp = 2,
    SawDn = 3,
    Sqr = 4,
    SampleHold = 5,
    Rand = 6,
    Trapezoid = 7,
    Step = 8,
    Chaos = 9,
    Bend = 10,
}

impl LfoShape {
    pub const fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Sin,
            1 => Self::Tri,
            2 => Self::SawUp,
            3 => Self::SawDn,
            4 => Self::Sqr,
            5 => Self::SampleHold,
            6 => Self::Rand,
            7 => Self::Trapezoid,
            8 => Self::Step,
            9 => Self::Chaos,
            _ => Self::Bend,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct LfoState {
    pub phase: f32,
    pub lcg: u32,
    pub held: f32,
    pub fade_gain: f32,
}

impl LfoState {
    pub const fn new(seed: u32) -> Self {
        Self {
            phase: 0.0,
            lcg: if seed == 0 { 0x1234_5678 } else { seed },
            held: 0.0,
            fade_gain: 0.0,
        }
    }

    fn next_rand(&mut self) -> f32 {
        self.lcg = self.lcg.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((self.lcg >> 16) as f32) / 32768.0 - 1.0
    }

    /// Tick LFO at 1 kHz. Returns output in `[-1.0, 1.0]`.
    pub fn tick_1ms(&mut self, rate_hz: f32, shape: LfoShape, fade_ms: u16) -> f32 {
        let prev = self.phase;
        self.phase += rate_hz / CONTROL_RATE_HZ;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        let wrapped = self.phase < prev;
        if fade_ms == 0 {
            self.fade_gain = 1.0;
        } else {
            self.fade_gain = (self.fade_gain + 1.0 / (fade_ms as f32)).min(1.0);
        }

        let raw = match shape {
            LfoShape::Sin => sin_approx(self.phase * 2.0 * PI),
            LfoShape::Tri => {
                if self.phase < 0.25 {
                    self.phase * 4.0
                } else if self.phase < 0.75 {
                    2.0 - self.phase * 4.0
                } else {
                    self.phase * 4.0 - 4.0
                }
            }
            LfoShape::SawUp => self.phase * 2.0 - 1.0,
            LfoShape::SawDn => 1.0 - self.phase * 2.0,
            LfoShape::Sqr => {
                if self.phase < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            LfoShape::SampleHold => {
                if wrapped || self.held == 0.0 {
                    self.held = self.next_rand();
                }
                self.held
            }
            LfoShape::Rand | LfoShape::Chaos => self.next_rand(),
            LfoShape::Trapezoid => {
                if self.phase < 0.15 {
                    self.phase / 0.15
                } else if self.phase < 0.5 {
                    1.0
                } else if self.phase < 0.65 {
                    1.0 - (self.phase - 0.5) / 0.15
                } else {
                    0.0
                }
            }
            LfoShape::Step => {
                let s = (self.phase * 4.0) as i32;
                (s as f32) * 0.5 - 0.75
            }
            LfoShape::Bend => {
                let u = self.phase * 2.0 - 1.0;
                u * u * if u < 0.0 { -1.0 } else { 1.0 }
            }
        };
        (raw * self.fade_gain).clamp(-1.0, 1.0)
    }
}

/// Pure `#![no_std]` `sin(x)` approximation (`|err| < 1e-3`).
fn sin_approx(mut x: f32) -> f32 {
    while x > PI {
        x -= 2.0 * PI;
    }
    while x < -PI {
        x += 2.0 * PI;
    }
    let b = 4.0 / PI;
    let c = -4.0 / (PI * PI);
    let y = b * x + c * x * x.abs();
    0.225 * (y * y.abs() - y) + y
}

fn cos_approx(x: f32) -> f32 {
    sin_approx(x + PI * 0.5)
}

/// Keyfollow pitch/cutoff offset in cents (`kf_pct` in `-200..=200`).
#[inline]
pub fn keyfollow_cents(note: u8, kf_pct: i16) -> f32 {
    ((note as i32 - 60) as f32) * (kf_pct as f32)
}

/// `g_awModCurveSrc` shaping (`x` in `[-1.0, 1.0]`).
#[inline]
pub fn apply_mod_curve(x: f32, shape: u8) -> f32 {
    let xc = x.clamp(-1.0, 1.0);
    match shape {
        1 => xc * xc * xc,                             // concave/exp
        2 => xc.signum() * (1.0 - (1.0 - xc.abs()).powi_2()), // convex
        3 => -xc,                                      // inverted linear
        _ => xc,                                       // linear
    }
}

trait Powi2 {
    fn powi_2(self) -> f32;
}
impl Powi2 for f32 {
    #[inline]
    fn powi_2(self) -> f32 {
        self * self
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ModSlot {
    pub src_idx: u8,
    pub dst_idx: u8,
    pub sens: f32,
    pub curve: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ModAccum {
    pub pitch_cents: f32,
    pub cutoff_cents: f32,
    pub reso: f32,
    pub amp: f32,
    pub pan: f32,
}

pub fn eval_mod_matrix(slots: &[ModSlot; 4], sources: &[f32]) -> ModAccum {
    let mut acc = ModAccum::default();
    for s in slots {
        let raw = *sources.get(s.src_idx as usize).unwrap_or(&0.0);
        let shaped = apply_mod_curve(raw, s.curve) * s.sens;
        match s.dst_idx {
            1 => acc.pitch_cents += shaped * 1200.0,
            2 => acc.cutoff_cents += shaped * 2400.0,
            3 => acc.reso += shaped,
            4 => acc.amp += shaped,
            5 => acc.pan += shaped,
            _ => {}
        }
    }
    acc
}

/// ZDF-SVF (Cytomic TPT) coefficients (`mode`: `0=LPF, 1=BPF, 2=HPF, 3=Notch`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SvfCoeffs {
    pub g: f32,
    pub k: f32,
    pub a1: f32,
    pub a2: f32,
    pub a3: f32,
    pub mode: u8,
}

pub fn svf_coeffs(cutoff_hz: f32, reso_q: f32, sample_rate_hz: f32, mode: u8) -> SvfCoeffs {
    let nyquist = sample_rate_hz * 0.45;
    let fc = cutoff_hz.clamp(20.0, nyquist.max(20.0));
    let w = PI * fc / sample_rate_hz.max(1.0);
    let s = sin_approx(w);
    let c = cos_approx(w).max(0.05);
    let g = (s / c).clamp(0.001, 10.0);
    let q = reso_q.clamp(0.5, 20.0);
    let k = 1.0 / q;
    let a1 = 1.0 / (1.0 + g * (g + k));
    let a2 = g * a1;
    let a3 = g * a2;
    SvfCoeffs {
        g,
        k,
        a1,
        a2,
        a3,
        mode,
    }
}

/// RBJ Biquad coefficients pre-scaled by `0.25` for DSP headroom (`Eq3CoefUpdate`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f32,
    pub b1: f32,
    pub b2: f32,
    pub a1: f32,
    pub a2: f32,
}

pub fn peaking_biquad(freq_hz: f32, q: f32, gain_db: f32, sample_rate_hz: f32) -> BiquadCoeffs {
    if gain_db.abs() < 0.05 {
        return BiquadCoeffs {
            b0: 0.25,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        };
    }
    let fc = freq_hz.clamp(20.0, sample_rate_hz * 0.45);
    let w0 = 2.0 * PI * fc / sample_rate_hz.max(1.0);
    let cos_w0 = cos_approx(w0);
    let sin_w0 = sin_approx(w0);
    let alpha = sin_w0 / (2.0 * q.clamp(0.2, 16.0));
    // 10^(db/40) ~= exp(db * ln(10)/40)
    let a = exp_approx(gain_db * 0.057564628);

    let b0 = 1.0 + alpha * a;
    let b1 = -2.0 * cos_w0;
    let b2 = 1.0 - alpha * a;
    let a0 = 1.0 + alpha / a;
    let a1 = -2.0 * cos_w0;
    let a2 = 1.0 - alpha / a;

    let inv_a0 = 1.0 / a0;
    BiquadCoeffs {
        b0: (b0 * inv_a0) * 0.25,
        b1: (b1 * inv_a0) * 0.25,
        b2: (b2 * inv_a0) * 0.25,
        a1: (a1 * inv_a0),
        a2: (a2 * inv_a0),
    }
}

pub fn eq3_biquad_coeffs(
    lo_hz: f32,
    lo_db: f32,
    mid_hz: f32,
    mid_q: f32,
    mid_db: f32,
    hi_hz: f32,
    hi_db: f32,
    sample_rate_hz: f32,
) -> [BiquadCoeffs; 3] {
    [
        peaking_biquad(lo_hz, 0.707, lo_db, sample_rate_hz),
        peaking_biquad(mid_hz, mid_q, mid_db, sample_rate_hz),
        peaking_biquad(hi_hz, 0.707, hi_db, sample_rate_hz),
    ]
}

fn exp_approx(x: f32) -> f32 {
    let xc = x.clamp(-6.0, 6.0);
    1.0 + xc * (1.0 + xc * (0.5 + xc * ((1.0 / 6.0) + xc * (1.0 / 24.0))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn env_5stage_attack_sustain_release() {
        let p = EnvParams {
            t1_ms: 2,
            t2_ms: 2,
            t3_ms: 2,
            t4_ms: 2,
            l0: 0.0,
            l1: 1.0,
            l2: 0.8,
            l3: 0.6,
        };
        let mut env = Adsr5Env::new();
        env.trigger(&p);
        for _ in 0..6 {
            env.tick_1ms(&p);
        }
        assert_eq!(env.stage, EnvStage::Sustain);
        assert!((env.value - 0.6).abs() < 1e-4);
        env.release();
        env.tick_1ms(&p);
        env.tick_1ms(&p);
        assert_eq!(env.stage, EnvStage::Idle);
        assert_eq!(env.value, 0.0);
    }

    #[test]
    fn lfo_all_shapes_bounded() {
        for s in 0..=10u8 {
            let mut lfo = LfoState::new(42);
            let shape = LfoShape::from_u8(s);
            for _ in 0..200 {
                let v = lfo.tick_1ms(5.0, shape, 0);
                assert!((-1.0..=1.0).contains(&v), "shape {s} out of bounds: {v}");
            }
        }
    }

    #[test]
    fn svf_zdf_stability_bounds() {
        let c = svf_coeffs(1000.0, 4.0, 44_100.0, 0);
        assert!(c.a1 > 0.0 && c.a1 < 1.0);
        assert!(c.a2 > 0.0);
        assert!(c.a3 > 0.0);
    }

    #[test]
    fn eq3_biquad_prescale_unity() {
        let bands = eq3_biquad_coeffs(200.0, 0.0, 1000.0, 1.0, 0.0, 4000.0, 0.0, 44_100.0);
        for b in bands {
            assert_eq!(b.b0, 0.25);
            assert_eq!(b.a1, 0.0);
        }
    }
}

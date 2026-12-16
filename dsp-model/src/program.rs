//! Program interpreter for kernel ports (G9.3): executes a generated
//! kernel table (`kernels/kNNN.rs`) with the hardware law, mirroring the
//! device-verified C core (dspcore.h/dspcore.c) instruction for
//! instruction, in IEEE doubles exactly as the core computes:
//!
//! - one instruction = a set of parallel units: all units read the
//!   pre-instruction registers and write a staging array (dspcore.c
//!   exec_insn: `regs` / `out` copies), then ALL registers pass through
//!   quant (dspcore.c:83, quant_ref law: data_types_arithmetic.md §3);
//! - A unit (a_op dspcore.h:304): op table incl. the |v| >= 512 ->
//!   copysign(fmod(|v|, 512)) overflow law;
//! - MAC unit (mac + mac_exact dspcore.h:516): exact integer path in
//!   units of 2^-64 (grid32), smallest exponent whose truncated
//!   mantissa fits 29 bits, |v| >= 512 kept (no mod-512, no grid);
//! - transfers (K_XMEM): ld/st move doubles between registers (the
//!   staging array for loads) and flat memory (flat_key folding);
//! - B unit (b_op dspcore.h:408): SFU (recip/sqrt/log splits, exp ROM),
//!   the b76=1 family (mov, zero, 512-ring hidden add, write position),
//!   compare/mov/divseed, the phase pairs (+,-,abs,clamp,wrap,tri,mod2,
//!   neg), the bit ops (2^23 fixed-point), shifts and min/max;
//! - HID (kind 5) writes hidden registers; XFLAG (kind 8) writes
//!   pending flags from a unit's Res (rv/rz/done, flag_bits);
//! - every A/B/M unit quantizes all registers and yields a Res
//!   (default: destination word, zero flag).
//!
//! Scope (asserted): A units (incl. newton), MAC units, B units, HID,
//! XFLAG, transfers, skip conditions, static addresses; no jumps (K_J),
//! indexed transfers (X28/XB5), taps (XTAP). Most of Wave A is in scope.

use crate::decode;

/// floor for any f64 in i128 range (no_std has no libm).
fn floorf(x: f64) -> f64 {
    if x.is_nan() || x >= 1.7014118346046923e38 || x <= -1.7014118346046923e38 {
        x
    } else {
        let t = (x as i128) as f64;
        if t > x {
            t - 1.0
        } else {
            t
        }
    }
}

/// 2^k for k in -1022..=1023 by exponent bits.
fn pow2(k: i32) -> f64 {
    f64::from_bits(((1023 + k) as u64) << 52)
}

/// floor(log2(v)) for v > 0, exact: v = m * 2^e (m in [0.5, 1)) has
/// log2 in (e-1, e], with equality to e only at m = 1 (powers of two,
/// where libm log2 is exact).
fn floor_log2(v: f64) -> f64 {
    let (m, e) = frexp(v);
    (if m == 1.0 { e } else { e - 1 }) as f64
}

/// frexp (glibc): v = m * 2^e, m in [0.5, 1) (signed).
fn frexp(v: f64) -> (f64, i32) {
    let b = v.to_bits();
    let be = ((b >> 52) & 0x7FF) as i32;
    if be == 0 {
        // subnormal: scale up, recurse
        let (m, e) = frexp(v * 9007199254740992.0);
        (m, e - 53)
    } else {
        (
            f64::from_bits((b & (1 << 63)) | (1022u64 << 52) | (b & ((1u64 << 52) - 1))),
            be - 1022,
        )
    }
}

/// nearbyint under FE_TONEAREST (ties to even), valid for |x| < 2^51.
fn nearbyint(x: f64) -> f64 {
    (x + 6755399441055744.0) - 6755399441055744.0
}

/// pymod (dspcore.h:177): Python float %, fast paths + fmod bits.
fn pymod(x: f64, m: f64) -> f64 {
    // C's fast paths all compare false for NaN and fmod(NaN, m) quiets to
    // +qNaN; Rust's % propagates an sNaN payload, so take the explicit path
    if x.is_nan() {
        return f64::from_bits(0x7FF8000000000000);
    }
    if m > 0.0 {
        if x > 0.0 && x < m {
            return x;
        }
        if x >= m && x < 2.0 * m {
            return x - m;
        }
        if x < 0.0 && x >= -m {
            let r = x + m;
            return if r == 0.0 { 0.0 } else { r };
        }
    }
    let mut r = x % m; // Rust's % is IEEE fmod, as C's
    if r != 0.0 {
        if (m < 0.0) != (r < 0.0) {
            r += m;
        }
    } else {
        r = 0.0f64.copysign(m);
    }
    r
}

/// wrap1 (dspcore.h:431).
fn wrap1(v: f64) -> f64 {
    pymod(v + 1.0, 2.0) - 1.0
}

fn pymin(x: f64, y: f64) -> f64 {
    if y < x {
        y
    } else {
        x
    }
}

fn pymax(x: f64, y: f64) -> f64 {
    if y > x {
        y
    } else {
        x
    }
}

/// recip_seed (dspcore.h:200): the reciprocal split's seed ROM.
fn recip_seed(m: f64) -> f64 {
    let mut k = ((m - 0.5) * 128.0) as i32;
    if k > 63 {
        k = 63;
    }
    floorf(4096.0 / (0.5 + (2 * k + 1) as f64 / 256.0) + 0.5) / 4096.0
}

/// RSQRT_Q (dspcore.h:211): 1/sqrt seed ROM, 48 bins of 1/16 on [1, 4).
static RSQRT_Q: [i32; 48] = [
    504, 490, 476, 464, 452, 442, 432, 422, 414, 406, 398, 391, 384, 377, 371, 365, 359, 354, 349, 344, 339, 334, 330,
    326, 322, 318, 314, 311, 307, 304, 300, 297, 294, 291, 288, 285, 283, 280, 277, 275, 272, 270, 268, 266, 263, 261,
    259, 257,
];

/// rsqrt_seed (dspcore.h:213).
fn rsqrt_seed(m: f64) -> f64 {
    let mut k = ((m - 1.0) * 16.0) as i32;
    if k > 47 {
        k = 47;
    }
    RSQRT_Q[k as usize] as f64 / 512.0
}

/// EXP_ROM (dspcore.h:156): e^n for n = -19..6, RAW words, read from device.
static EXP_ROM: [u32; 26] = [
    0x00000018, 0x00000041, 0x000000b2, 0x000001e3, 0x00000522, 0x00000df3, 0x000025ec, 0x00006715, 0x00011835,
    0x0002f9af, 0x00081679, 0x0015fc21, 0x003bc2d7, 0x00a27290, 0x01b993fe, 0x04b0556e, 0x0cbed866, 0x222a5554,
    0x25e2d58d, 0x30000000, 0x42b7e151, 0x4763992e, 0x5415e5bf, 0x63699205, 0x69469c4c, 0x7936dc56,
];

const RAW_MAX: f64 = 536870911.0 / 1048576.0;

/// exp_rom (dspcore.h:163).
fn exp_rom(n: f64) -> f64 {
    let i = n as i32 + 19;
    if i < 0 {
        return 0.0;
    }
    if i >= 26 {
        return RAW_MAX;
    }
    let w = EXP_ROM[i as usize];
    let s = (w >> 29) & 3;
    let v = (w & 0x1FFF_FFFF) as f64 / pow2(32 - 4 * s as i32);
    if w >> 31 != 0 {
        -v
    } else {
        v
    }
}

/// flag_bits (dspcore.h:582): !Z, !N, !V, N|Z for X9bY.
fn flag_bits(v: f64, z: bool) -> u32 {
    let n = v < 0.0;
    let ov = v.abs() >= 512.0;
    (!z) as u32 | (!(n) as u32) << 1 | (!(ov) as u32) << 2 | ((n || z) as u32) << 3
}

/// A unit result (Res dspcore.h): value, zero flag (feeds XFLAG).
struct Res {
    set: bool,
    v: f64,
    z: bool,
}

/// RAW word -> the double the C core decodes it to (exact: grid values are
/// binary fractions with <= 29 significant bits).
fn raw_f64(w: u32) -> f64 {
    let (num, e) = decode(w);
    (num as f64) * pow2(-(e as i32))
}

/// A condition word: test flag bit `cc` (inverted when `neg`), skipping
/// op index `op_t` when true, `op_f` when false (-1: skip nothing).
pub struct Cond {
    pub cc: u8,
    pub neg: u8,
    pub op_t: i8,
    pub op_f: i8,
}

/// One decoded unit of a kernel program (raw op words, immediates as RAW
/// words; field layout per instruction_set_reference.md ch. 4). `unit` is
/// the 1-based unit number of A/B/M ops (the XFLAG rv/rz index).
pub enum Op {
    A { w: u16, imm: u32, unit: u8 },
    B { w: u16, imm: u32, unit: u8 },
    M { w1: u16, w2: u16, immy: u32, immc: u32, immw: u32, unit: u8 },
    Hid { slot: u8, reg: u8, imm_mode: bool, imm: u32 },
    /// Wide hidden-register immediate (e.g. clearing-stub values >= 512.0 beyond DspWord).
    HidF64 { slot: u8, val: f64 },
    Xflag { a: u8, b: u8 },
    Ld { reg: u8, addr: u16 },
    St { reg: u8, addr: u16 },
    /// G9.5: `X28` indexed transfer, `rd/wr` at `((hidden[6]*16384)+b)&0x7FF`
    /// (dspcore.c K_X28; a<8 = load to reg a, a>=8 = store regs[a-8]).
    X28 { a: u8, b: i32 },
    /// G9.5: `XB5` indexed transfer, `rd/wr` at `(c? hidden[c]*16384+b : b)+0xA000`
    /// (dspcore.c K_XB5).
    Xb5 { a: u8, b: i32, c: u8 },
    /// G9.5: `K_J` conditional/unconditional jump to instruction index `target`.
    Jump { target: usize },
    /// G9.5: `XTAP` delay-bank tap read using integer+frac offset in `regs[reg]`.
    Tap { reg: u8 },
    /// G9.5: 1-word `0x001F` segment barrier/halt opcode.
    Special001F,
}

pub struct Insn {
    pub ops: &'static [Op],
    pub conds: &'static [Cond],
}

/// quant_ref (dspcore.h:139): grid floor 2^-32 / 2^-28 / 2^-24 / 2^-20
/// by magnitude band, |v| >= 512 kept.
pub fn quant(v: f64) -> f64 {
    // dspcore.h:127: every NaN leaves quant as the canonical +qNaN
    // (the DSP has no NaN; the C core fixes the sign so optimization
    // can't leak a NaN's sign into flags, cf. the GCC-14 p0s story)
    if v.is_nan() {
        return f64::from_bits(0x7FF8000000000000);
    }
    let m = v.abs();
    if v == 0.0 || m >= 512.0 {
        return v;
    }
    let g: f64 = if m < 0.125 {
        4294967296.0
    } else if m < 2.0 {
        268435456.0
    } else if m < 32.0 {
        16777216.0
    } else {
        1048576.0
    };
    (floorf(m * g) / g).copysign(v)
}

/// grid32 (dspcore.h:504): a multiple of 2^-32 below 2^20, as units of
/// 2^-32; None (the MAC double path) otherwise.
fn grid32(v: f64) -> Option<i64> {
    let t = v * 4294967296.0;
    if v.abs() < 1048576.0 && t == floorf(t) {
        Some(t as i64)
    } else {
        None
    }
}

/// The core: 8 registers, flags, hidden registers, sample counter, and
/// the per-instruction pending window (pmask/pval). Flat memory is
/// passed to `run`.
pub struct Core {
    pub regs: [f64; 8],
    pub flags: u32,
    pub hidden: [f64; 8],
    pub t: f64,
    pmask: u32,
    pval: u32,
}

impl Core {
    /// Fresh core: zero registers, the `flags` context bits, the hardware
    /// hidden registers (ring base 288, 512-ring step 1/63).
    pub fn new(flags: u32) -> Core {
        Core {
            regs: [0.0; 8],
            flags,
            hidden: [0.0, 0.0, 0.0, 0.0, 288.0, 0.01593017578125, 0.0, 0.0],
            t: 0.0,
            pmask: 0,
            pval: 0,
        }
    }

    /// One program pass (follows `Op::Jump` targets via PC with bounded step guard).
    pub fn run(&mut self, prog: &[Insn], mem: &mut [f64]) {
        let mut pc = 0usize;
        let mut steps = 0usize;
        while pc < prog.len() && steps < 100_000 {
            if let Some(next_pc) = self.exec(&prog[pc], mem, pc) {
                pc = next_pc;
            } else {
                break;
            }
            steps += 1;
        }
    }

    /// `run` with a per-instruction callback (index, registers, memory) for
    /// debugging kernel ports.
    pub fn run_traced(&mut self, prog: &[Insn], mem: &mut [f64], mut at: impl FnMut(usize, &[f64; 8], &[f64])) {
        let mut pc = 0usize;
        let mut steps = 0usize;
        while pc < prog.len() && steps < 100_000 {
            let cur = pc;
            let next = self.exec(&prog[pc], mem, pc);
            at(cur, &self.regs, mem);
            if let Some(next_pc) = next {
                pc = next_pc;
            } else {
                break;
            }
            steps += 1;
        }
    }

    /// THROWAWAY debug helper (removed before commit): human-readable law of
    /// each op in `insn`, evaluated on `regs`.
    pub fn law_probe(&self, insn: &Insn, regs: &[f64; 8]) -> Vec<String> {
        let mut v = Vec::new();
        for op in insn.ops {
            let mut out = *regs;
            let mut res = Res { set: false, v: 0.0, z: false };
            let line = match op {
                Op::M { w1, w2, immy, immc, immw, .. } => {
                    mac(*w1, *w2, raw_f64(*immy), raw_f64(*immc), raw_f64(*immw), regs, &mut out);
                    let d = (*w1 as i32 >> 12) & 7;
                    format!("M -> r{d} = {:?} m32={} (w1={w1:04x} w2={w2:04x} immy={immy:08x} immc={immc:08x} immw={immw:08x})", out[d as usize], out[d as usize] * 4294967296.0)
                }
                Op::A { w, imm, .. } => {
                    self.a_op(*w, raw_f64(*imm), regs, &mut out, &mut res);
                    let d = (*w as i32 >> 12) & 7;
                    format!("A -> r{d} = {:?} m32={} (w={w:04x} imm={imm:08x})", out[d as usize], out[d as usize] * 4294967296.0)
                }
                Op::B { w, imm, .. } => {
                    self.b_op(*w, raw_f64(*imm), regs, &mut out, &mut res);
                    let d = (*w as i32 >> 12) & 7;
                    format!("B -> r{d} = {:?} (w={w:04x} imm={imm:08x})", out[d as usize])
                }
                Op::Ld { reg, addr } => format!("Ld r{reg} = [{addr:04x}]"),
                Op::St { reg, addr } => format!(
                    "St [{addr:04x}] = pre-r{reg} = {:?} (m32={})",
                    regs[*reg as usize],
                    regs[*reg as usize] * 4294967296.0
                ),
                Op::Hid { .. } | Op::HidF64 { .. } | Op::Xflag { .. } | Op::X28 { .. } | Op::Xb5 { .. }
                | Op::Jump { .. } | Op::Tap { .. } | Op::Special001F => {
                    let _ = out;
                    "other".to_string()
                }
            };
            v.push(line);
        }
        v
    }

    fn exec(&mut self, insn: &Insn, mem: &mut [f64], pc: usize) -> Option<usize> {
        let mut next_pc = Some(pc + 1);
        let mut skip = 0u64;
        for c in insn.conds {
            let cond = ((self.flags >> c.cc) & 1) as u8 != c.neg;
            let o = if cond { c.op_t } else { c.op_f };
            if o >= 0 {
                skip |= 1u64 << o;
            }
        }
        let regs = self.regs;
        let mut out = regs;
        let mut rv = [0.0f64; 64];
        let mut rz = [false; 64];
        let mut done = 0u64;
        let mut um = 0u32;
        let mut uv = 0u32;
        for (i, op) in insn.ops.iter().enumerate() {
            if skip >> i & 1 == 1 {
                continue;
            }
            let mut res = Res { set: false, v: 0.0, z: false };
            let mut unit = 0u8;
            match op {
                Op::A { w, imm, unit: u } => {
                    unit = *u;
                    self.a_op(*w, raw_f64(*imm), &regs, &mut out, &mut res);
                }
                Op::B { w, imm, unit: u } => {
                    unit = *u;
                    self.b_op(*w, raw_f64(*imm), &regs, &mut out, &mut res);
                }
                Op::M { w1, w2, immy, immc, immw, unit: u } => {
                    unit = *u;
                    mac(*w1, *w2, raw_f64(*immy), raw_f64(*immc), raw_f64(*immw), &regs, &mut out)
                }
                Op::Hid { slot, reg, imm_mode, imm } => {
                    self.hidden[*slot as usize] =
                        if *imm_mode { raw_f64(*imm) } else { pymod(regs[*reg as usize], 512.0) };
                }
                Op::HidF64 { slot, val } => {
                    self.hidden[*slot as usize] = *val;
                }
                Op::Xflag { a, b } => {
                    if *a != 0 && *b < 64 && done >> *b & 1 == 1 {
                        let sh = 4 * *a as u32;
                        um |= 0xF << sh;
                        uv = (uv & !(0xF << sh)) | flag_bits(rv[*b as usize], rz[*b as usize]) << sh;
                    }
                }
                Op::Ld { reg, addr } => out[*reg as usize] = mem[*addr as usize],
                Op::St { reg, addr } => mem[*addr as usize] = regs[*reg as usize],
                Op::X28 { a, b } => {
                    // C `(int64_t)(hidden*16384)`: on x86 a NaN/∞ cast yields
                    // INT64_MIN (low bits 0); Rust saturates to 0 for NaN —
                    // same low 11 bits. ∞ saturates to i64::MAX in Rust
                    // (low bits 0x7FF): a divergence edge, probe-bound.
                    let ia = (((self.hidden[6] * 16384.0) as i64) + i64::from(*b)) & 0x7FF;
                    let ia = ia as usize;
                    if *a < 8 {
                        out[*a as usize] = mem[ia];
                    } else {
                        mem[ia] = regs[(*a - 8) as usize];
                    }
                }
                Op::Xb5 { a, b, c } => {
                    let base = if *c != 0 {
                        (self.hidden[*c as usize] * 16384.0) as i64 + i64::from(*b)
                    } else {
                        i64::from(*b)
                    };
                    let ia = base + 0xA000;
                    let ia = if (0xA000..0xC000).contains(&ia) {
                        0xA000 | (ia & 0x3FF)
                    } else {
                        ia
                    };
                    // dspcore.h rd/wr (flat, :228/:264): an indexed LOAD at an
                    // address outside the flat memory reads 0.0 (rd()'s range
                    // law) — it does NOT leave the target register unchanged
                    // (dspcore.c:62 K_XB5 passes ia through ungarded); a
                    // STORE outside the flat memory is dropped. A hidden-page
                    // address (hidden[c]*16384 + b) at full page scale lands
                    // >= 0x10000, and vendor programs run that form (SEG 49).
                    if *a < 8 {
                        out[*a as usize] = if (0..0x10000).contains(&ia) {
                            mem[ia as usize]
                        } else {
                            0.0
                        };
                    } else if (0..0x10000).contains(&ia) {
                        mem[ia as usize] = regs[(*a - 8) as usize];
                    }
                }
                Op::Jump { target } => next_pc = Some(*target),
                Op::Tap { reg: _ } => {
                    // tap() (dspcore.h:578) on the rig's flat machine: the
                    // golden generator (tools/gen_prog_golden.py) never calls
                    // set_edm, so s->edm is null and x0 = x1 = fr = 0.0; the
                    // three writes go to 0x4000 + dest, (dest+1)&0x1FFF,
                    // (dest+2)&0x1FFF with dest = (int64)(hidden[5]*16384) &
                    // 0x1FFF (the hidden[5] WRITE-POINTER law). The address
                    // is not read and hidden[5] is NOT updated (the slice-era
                    // interpolated-ring reading is superseded: dspcore.h is
                    // the oracle, VERIFIED on SEG 237 sample 1: the vendor
                    // program taps at dest 0x15 and reads back the zeros).
                    let dest = ((self.hidden[5] * 16384.0) as i64) & 0x1FFF;
                    for j in 0..3i64 {
                        let a = 0x4000 + ((dest + j) & 0x1FFF);
                        if (0..0x10000).contains(&a) {
                            mem[a as usize] = 0.0;
                        }
                    }
                }
                Op::Special001F => next_pc = None,
            }
            if unit != 0 {
                // dspcore.c:565: every A/B/M unit quantizes all registers
                // and yields a Res (default: the destination word)
                for r in out.iter_mut() {
                    *r = quant(*r);
                }
                if !res.set {
                    let dest = match op {
                        Op::A { w, .. } | Op::B { w, .. } => (*w as i32 >> 12) & 7,
                        Op::M { w1, .. } => (*w1 as i32 >> 12) & 7,
                        _ => 0,
                    };
                    res.v = out[dest as usize];
                    res.z = out[dest as usize] == 0.0;
                }
                rv[unit as usize] = res.v;
                rz[unit as usize] = res.z;
                done |= 1u64 << unit;
            }
        }
        // dspcore.c:91: flags update from the previous pending window;
        // this instruction's window replaces it
        self.flags = (self.flags & !self.pmask) | self.pval;
        self.pmask = um;
        self.pval = uv;
        self.regs = out;
        next_pc
    }

    /// a_op (dspcore.h:304), Res included.
    fn a_op(&self, w: u16, immy: f64, regs: &[f64; 8], out: &mut [f64; 8], res: &mut Res) {
        let w = w as i32;
        let (d, op, x, mode, y) = (w >> 12, (w >> 9) & 7, (w >> 6) & 7, (w >> 4) & 3, w & 15);
        let yy = if mode != 0 {
            immy
        } else if y & 8 != 0 {
            -regs[(y & 7) as usize]
        } else {
            regs[(y & 7) as usize]
        };
        let (dd, xx) = (regs[(d & 7) as usize], regs[x as usize]);
        if d >= 8 {
            out[(d - 8) as usize] = xx + yy + regs[op as usize];
            res.set = true;
            res.v = out[(d - 8) as usize];
            res.z = out[(d - 8) as usize] == 0.0;
            return;
        }
        if op == 0 {
            match x {
                1 => out[d as usize] = yy,
                2 => {
                    // newton (dspcore.h:321): the reciprocal step
                    if mode != 0 {
                        out[d as usize] = 0.25 * regs[(y & 7) as usize] * regs[(y & 7) as usize];
                    } else if d == 7 {
                        // newton r7, register form: inert on MC-101 silicon
                        // (fit session 2026-12-10, 12-seed d7 + d6-control
                        // vectors, probe_campaign_report.json newton_raw);
                        // mirrors dspcore.h:323. The pair writes below are
                        // NOT executed for d = 7.
                    } else {
                        let r = regs[(d + 1) as usize];
                        let ry = regs[(y & 7) as usize];
                        out[d as usize] = dd * r;
                        out[(d + 1) as usize] = 2.0 - r * ry;
                        out[(y & 7) as usize] = r * ry;
                    }
                }
                4 | 5 => out[d as usize] = dd + yy + self.hidden[x as usize],
                6 | 7 => out[d as usize] = dd + yy,
                _ => {}
            }
            return;
        }
        let r = match op {
            1 => dd + xx + yy,
            2 => xx * yy,
            3 => dd + xx * yy,
            4 => yy + xx * dd,
            5 => yy - xx * dd,
            6 => xx + yy,
            _ => yy - xx,
        };
        out[(d & 7) as usize] = if r.abs() >= 512.0 {
            // dspcore.h:341: copysign(fmod(|r|, 512), r). fmod(±inf, 512) is
            // NaN (invalid, not the fast integer path); a finite |r| >= 2^61
            // has ulp >= 512, is an exact multiple of 512, fmod is 0; and
            // 512 * trunc(|r|/512) is Sterbenz-exact against |r| below 2^61.
            res.set = true;
            res.v = r;
            let a = r.abs();
            let v = if a.is_infinite() {
                f64::NAN
            } else if a >= 2305843009213693952.0 {
                0.0
            } else {
                a - 512.0 * ((a / 512.0) as i128) as f64
            };
            let v = v.copysign(r);
            res.z = v == 0.0;
            v
        } else {
            r
        };
    }

    /// b_op (dspcore.h:408), including sfu, Res included.
    fn b_op(&self, w: u16, immy: f64, regs: &[f64; 8], out: &mut [f64; 8], res: &mut Res) {
        let w16 = w;
        let w = w as i32;
        let (d, b, x, mode, y) = (w >> 12, (w >> 8) & 15, (w >> 6) & 7, (w >> 4) & 3, w & 15);
        if d >= 8 && b == 0xF {
            let b76 = (w >> 6) & 3;
            if b76 == 0 {
                self.sfu(w16, regs, out);
                return;
            }
            if b76 == 1 {
                let (sub, yy) = ((w >> 4) & 3, w & 15);
                if sub == 0 {
                    out[(d & 7) as usize] = regs[(yy & 7) as usize];
                } else if sub == 2 && yy >= 12 {
                    out[(d & 7) as usize] = pymod(regs[(d & 7) as usize] + self.hidden[(yy - 8) as usize], 512.0);
                } else if sub == 1 && yy != 12 {
                    out[(d & 7) as usize] = 0.0;
                } else if sub == 1 {
                    out[(d & 7) as usize] = (self.t % (512.0 * 16384.0)) / 16384.0;
                }
            }
            return;
        }
        let yy = if mode != 0 {
            immy
        } else if y & 8 != 0 {
            -regs[(y & 7) as usize]
        } else {
            regs[(y & 7) as usize]
        };
        let xx = regs[x as usize];
        if d >= 8 && b == 0xE {
            let dd = regs[(d & 7) as usize];
            match (w >> 6) & 3 {
                0 => {
                    res.set = true;
                    res.v = dd + yy;
                    res.z = dd + yy == 0.0;
                }
                1 => out[(d & 7) as usize] = yy,
                2 => {
                    // divseed (dspcore.h:445): reciprocal seed with numerator
                    let r = regs[(y & 7) as usize];
                    let n = if y & 8 != 0 { r } else { regs[(2 * mode) as usize] };
                    if r != 0.0 {
                        let (m, e) = frexp(r.abs());
                        out[(d & 7) as usize] =
                            if e > -9 { floorf(n * pow2(32 - e).copysign(r)) * (1.0 / 4294967296.0) } else { 0.0 };
                        out[((d + 1) & 7) as usize] = recip_seed(m);
                        out[(y & 7) as usize] = m;
                    }
                }
                _ => {
                    // phase pairs (dspcore.h:452): mode x (Y bit 3 = pair 2nd op)
                    let r = regs[(y & 7) as usize];
                    let neg = y & 8 != 0;
                    let v = match mode {
                        0 => {
                            if neg {
                                dd - r
                            } else {
                                dd + r
                            }
                        }
                        1 => {
                            if neg {
                                pymax(-1.0, pymin(1.0, r))
                            } else {
                                r.abs()
                            }
                        }
                        2 => {
                            if neg {
                                1.0 - 2.0 * wrap1(-r - 1.5).abs()
                            } else {
                                wrap1(r)
                            }
                        }
                        _ => {
                            if neg {
                                -r
                            } else {
                                pymod(r, 2.0) / 2.0
                            }
                        }
                    };
                    out[(d & 7) as usize] = v;
                }
            }
            return;
        }
        let (k0, k1) = (d >> 3, b & 0xE);
        if k0 == 0 && k1 <= 0xA {
            // bit ops (dspcore.h:459): 2^23 fixed-point on the ring values
            const Q: f64 = 8388608.0;
            let xi = nearbyint(xx * Q) as i64;
            let yi = nearbyint(yy * Q) as i64;
            let r: i64 = match k1 {
                0 => xi & yi,
                2 => !xi & yi,
                4 => xi | yi,
                6 => !xi | yi,
                8 => xi ^ yi,
                _ => !(xi ^ yi),
            };
            out[(d & 7) as usize] = pymod(r as f64 / Q, 512.0);
            return;
        }
        if k0 == 1 && k1 == 0xC {
            if mode != 0 {
                // two's-complement shift at 2^-32, wrapping [-512, 512)
                let sh = if mode == 1 {
                    y
                } else if mode == 2 {
                    -y
                } else {
                    -16 - y
                };
                out[(d & 7) as usize] = pymod(floorf(xx * pow2(sh + 32)) * (1.0 / 4294967296.0) + 512.0, 1024.0) - 512.0;
            } else {
                let (m, e) = if xx != 0.0 { frexp(xx) } else { (0.0, -31) };
                out[(d & 7) as usize] = m;
                out[(y & 7) as usize] = e as f64;
            }
            return;
        }
        let v = match (k0, k1) {
            (0, 0xC) => xx.abs() + yy,
            (0, 0xE) => yy - xx.abs(),
            (1, 0) => pymin(xx, yy),
            (1, 4) => pymax(xx, yy),
            (1, 2) => pymin(-xx, yy),
            (1, 6) => pymax(-xx, yy),
            (1, 8) => xx.abs(),
            (1, 0xA) => yy.abs(),
            (1, 0xE) => yy,
            _ => return,
        };
        out[(d & 7) as usize] = v;
        if k0 == 1 && k1 <= 6 {
            res.set = true;
            res.v = v;
            res.z = (if k1 & 2 != 0 { -xx } else { xx }) == yy;
        }
    }

    /// sfu (dspcore.h:350): the SFU unit (destination d = (w >> 12) - 8).
    fn sfu(&self, w: u16, regs: &[f64; 8], out: &mut [f64; 8]) {
        let w = w as i32;
        let (d, mode, y) = ((w >> 12) - 8, (w >> 4) & 3, w & 15);
        let yy = regs[(y & 7) as usize];
        if mode == 0 && (y & 8) != 0 {
            if yy + 1.0 != 0.0 {
                let (m, e) = frexp((yy + 1.0) / 2.0);
                out[d as usize] = (yy - 1.0) / 2.0 * pow2(-e);
                out[(y & 7) as usize] = m;
                out[(d + 1) as usize] = recip_seed(m);
            }
        } else if mode == 0 {
            if yy != 0.0 {
                let (m, e) = frexp(yy.abs());
                out[d as usize] = if e > -9 { pow2(-e).copysign(yy) } else { 0.0 };
                out[(d + 1) as usize] = recip_seed(m);
                out[(y & 7) as usize] = m;
            }
        } else if mode == 1 && (y & 8) == 0 {
            if yy != 0.0 {
                let mut m = yy.abs();
                let mut k = 0i32;
                while m >= 4.0 {
                    m /= 4.0;
                    k -= 1;
                }
                while m < 1.0 {
                    m *= 4.0;
                    k += 1;
                }
                out[(y & 7) as usize] = m;
                out[(d + 1) as usize] = rsqrt_seed(m);
                out[(d + 3) as usize] = pow2(-k).copysign(yy);
            }
        } else if mode == 2 && (y & 8) == 0 {
            if yy > 0.0 {
                let e = floor_log2(yy / 0.75);
                out[d as usize] = e;
                out[(y & 7) as usize] = yy / pow2(e as i32);
            } else if yy < 0.0 {
                let e = floor_log2((yy + 512.0) / 0.75);
                out[d as usize] = e;
                out[(y & 7) as usize] = floorf(yy * pow2(32 - e as i32)) * (1.0 / 4294967296.0);
            }
        } else if mode == 1 {
            let fl = floorf(yy);
            out[d as usize] = exp_rom(fl);
            out[(y & 7) as usize] = yy - fl;
        } else if mode == 2 {
            out[d as usize] = if yy != 0.0 { 1.0f64.copysign(yy) } else { 0.0 };
        } else if (y & 8) != 0 {
            out[d as usize] = floorf(yy);
        } else {
            out[d as usize] = -floorf(-yy);
        }
    }
}

/// mac (dspcore.h:540) + mac_exact (dspcore.h:516): P1 = X*Y (X alone in
/// sum mode without an immediate Y), P2 = Z*C (Z alone in sum mode),
/// r = +-P1 + [W] + [P2], /2 when d >= 8; exact in units of 2^-64 when
/// every operand is on the 2^-32 grid, smallest exponent whose truncated
/// mantissa fits 29 bits; |v| >= 512 kept (no mod, no grid).
fn mac(w1: u16, w2: u16, immy: f64, immc: f64, immw: f64, regs: &[f64; 8], out: &mut [f64; 8]) {
    let (w1, w2) = (w1 as i32, w2 as i32);
    let (d, op1, x, ym, y) = (w1 >> 12, (w1 >> 9) & 7, (w1 >> 6) & 7, (w1 >> 4) & 3, w1 & 15);
    let (z, op2, c, wm, wf) = (w2 >> 12, (w2 >> 9) & 7, (w2 >> 6) & 7, (w2 >> 4) & 3, w2 & 15);
    if op1 < 2 || (d >= 8 && op1 < 4) {
        return;
    }
    let yy = if ym != 0 { immy } else { regs[(y & 7) as usize] };
    let cc = if op2 >> 1 != 0 { immc } else { regs[c as usize] };
    let wv = if wm != 0 {
        immw
    } else if wf & 8 != 0 {
        -regs[(wf & 7) as usize]
    } else {
        regs[(wf & 7) as usize]
    };
    let zz = if z & 8 != 0 { -regs[(z & 7) as usize] } else { regs[(z & 7) as usize] };
    let xx = regs[x as usize];
    let sum = op2 == 0 && op1 >= 6;
    let p1 = if sum && ym == 0 { xx } else { xx * yy };
    let p2 = if sum { zz } else { zz * cc };
    let mut r = (if op1 & 1 != 0 { -p1 } else { p1 })
        + if op1 & 2 != 0 { wv } else { 0.0 }
        + if op1 & 4 != 0 { p2 } else { 0.0 };
    if d >= 8 {
        r /= 2.0;
    }
    // exact path (mac_exact): all five FACTORS on the 2^-32 grid
    let f1 = if sum && ym == 0 { 1.0 } else { yy };
    let f2 = if sum { 1.0 } else { cc };
    let g = [grid32(xx), grid32(f1), grid32(zz), grid32(f2), grid32(wv)];
    if let (Some(x), Some(y), Some(zc), Some(c), Some(w)) = (g[0], g[1], g[2], g[3], g[4]) {
        let p1 = (x as i128) * (y as i128);
        let mut r = if op1 & 1 != 0 { -p1 } else { p1 };
        if op1 & 2 != 0 {
            r += (w as i128) << 32;
        }
        if op1 & 4 != 0 {
            r += (zc as i128) * (c as i128);
        }
        let neg = r < 0;
        let m = (r as i128).unsigned_abs();
        let sh = if d >= 8 { 65 } else { 64 };
        let mut done = false;
        for s in 0..4u32 {
            let q = sh as u32 - (32 - 4 * s);
            let mv = (m as u128) >> q;
            if mv < (1u128 << 29) {
                let v = (mv as f64) * pow2(-(32 - 4 * s as i32));
                out[(d & 7) as usize] = if neg { -v } else { v };
                done = true;
                break;
            }
        }
        if !done {
            let v = (m as u128 as f64) * pow2(-(sh as i32));
            out[(d & 7) as usize] = if neg { -v } else { v };
        }
        return;
    }
    out[(d & 7) as usize] = r;
}

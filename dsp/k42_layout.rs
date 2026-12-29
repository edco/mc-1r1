// MC-101 seg42 (DSP5) SEGMENT LAYOUT TABLE — every RAM cell the k42
// semantic emitters touch, named. Addresses come from the stock
// disassembly (`stock:42`, `/tmp/opencode/seg42_stock.asm` disasm and
// `mc-1r1/docs/DSP-SEGMENTS.md`); names follow the signal-flow role the
// kernel comments establish (acc/bus/state/coefficient roles), and
// role+address names (`PARAM_C177`, `OUT_BUS_5B`) where only the cell
// identity is known. No emitter body may contain a bare cell address.
//
// Included by `k42_dsp5.rs` (`mod k42_layout { include!("k42_layout.rs"); }`).

use bmc_edsl::mc101_layout::{
    DAC_OUT_L, DAC_OUT_R, DPC_DMA_PAGE_HIGH, DPC_DMA_PAGE_LOW, IOMD0_RANGE,
};
use bmc_edsl::stereo::{Cells, FoldCells, StereoCells};

// =============================================================================
// Preamble / I/O contract (`b0000..b0087`)
// =============================================================================

/// Bank-7 input-DMA FIFO port (`b0072..b0087`): each read pulls one word
/// off the input stream; writes forward to the output stream. NOT normal
/// RAM (the two reads model the FIFO, see `emit_preamble` NOTE).
pub const DMA_FIFO: u16 = 0xf000;
/// Bank-5 double-buffer page selector flag (`b0003..b0004` cond `4`).
pub const DMA_PAGE_FLAG: Cells = Cells::at(0xe040, 1);
/// The two Bank-5 buffer page bases selected by `DMA_PAGE_FLAG`.
pub const DMA_PAGE_LOW: u16 = DPC_DMA_PAGE_LOW;
pub const DMA_PAGE_HIGH: u16 = DPC_DMA_PAGE_HIGH;
/// Input stream gain pair (`[a000] * [a001]` scales the Bank-7 bus).
pub const IN_GAIN_A: Cells = Cells::at(0xa000, 1);
pub const IN_GAIN_B: Cells = Cells::at(0xa001, 1);
/// First-frame forwards of the stage-1 forwards to the Bank-7 stream.
pub const IO_FWD_A: Cells = Cells::at(0xa002, 1);
pub const IO_FWD_B: Cells = Cells::at(0xa003, 1);
/// Per-sample parameter-bus cells (Bank-5 double-buffered parameter frame,
/// page at `0x0400`/`0x0464` selected by `[0xe040] & (1/16384)`, depaged by
/// `emit_preamble`). `PARAMS_A`/`PARAMS_B` are stereo runs (R = L + 16); the
/// store loops chunk irregularly because the SOURCE frame is word-interleaved
/// in stock's page layout, while the destination runs are contiguous.
/// `0x2066/0x2075/0x2086/0x20a8/0x20aa/0x20ad` are cert readback checkpoints
/// (`k42_cert.py`): silicon-attested.
pub const PARAMS_A: StereoCells = StereoCells::at(0x2066, 16); // 16-cell stereo run (L=0x2066, R=0x2076)
pub const PARAMS_B: StereoCells = StereoCells::at(0x2086, 16); // 16-cell stereo run (L=0x2086, R=0x2096)
pub const PARAMS_AB_MIX: StereoCells = StereoCells::pair(0x20a6); // adjacent L/R pair (frame words 0/1)
pub const PARAMS_MONO: u16 = 0x20a8; // 6-cell mono run
pub const PARAMS_TAIL: StereoCells = StereoCells::pair(0x211c); // adjacent L/R pair (page + 0x60)
/// Tail state written back into the parameter page (chunk 5).
pub const TAIL_STATE_A: u16 = 0x2119;
pub const TAIL_STATE_B: u16 = 0x211b;
/// Accumulator/bus cells cleared every sample (`emit_preamble`: DMA
/// accumulators and the `0x2110..0x2117`/`0x212d..0x212e` bus staging).
pub const CLEAR_CELLS: &[u16] = &[
    0x60a2, 0x0000, 0x2065, 0x2110, 0x2111, 0x2114, 0x2115, 0x2116, 0x2117, 0x2112, 0x2113,
    0x212d, 0x212e,
];
/// Bank-3 (`IOMD0`) output cells unit-scaled in place (`b1586..b1595`).
pub const BANK7_OUT_CELLS: [u16; 8] = [0x6090, 0x6091, 0x60a0, 0x60a1, 0x6080, 0x6081, DAC_OUT_L, DAC_OUT_R];
/// DMA tag word forwarded `e043 -> a01a` at segment end (`b1596..b1597`).
pub const DMA_TAG: Cells = Cells::at(0xe043, 1);
pub const DMA_TAG_FWD: Cells = Cells::at(0xa01a, 1);
/// Cold-start clear targets (`b0000..b0072` region).
pub const COLD_CLEAR_BANK3: Cells = Cells::at(0x60a2, 1);
pub const COLD_CLEAR_BANK1: Cells = Cells::at(0x2064, 1);
/// First two FIFO words' mirrors (`[0003..0004]`, `[8276..8277]`).
pub const FIFO_HEAD: StereoCells = StereoCells::pair(0x0003);
pub const FIFO_BANK7: StereoCells = StereoCells::pair(0x8276);
/// State cell pair carried across samples (cold-cleared in preamble; final-mix/wet-dry `p_d0`).
pub const STATE_PAIR_0001: StereoCells = StereoCells::pair(0x0001);

// =============================================================================
// Bank-4/7 input mirrors (stage-1 & final-mix inputs, `b0088..b0151`)
// =============================================================================

pub const STAGE1_TOP_IN: StereoCells = StereoCells::pair(0x8278);
pub const STAGE1_IN_A: StereoCells = StereoCells::pair(0x826a);
pub const STAGE1_TAIL_IN_A: StereoCells = StereoCells::pair(0x8266);
pub const STAGE1_TAIL_IN_B: StereoCells = StereoCells::pair(0x8272);
/// 2x2 rotation inputs feeding the resonator routing (`r_a..r_d`).
pub const STAGE1_RES_A: StereoCells = StereoCells::pair(0x8270);
pub const STAGE1_RES_B: StereoCells = StereoCells::pair(0x826e);
pub const STAGE1_RES_C: StereoCells = StereoCells::pair(0x8274);
pub const STAGE1_RES_D: StereoCells = StereoCells::pair(0x82b8);
/// Final-mix rotation inputs.
pub const MIX_RES_A: StereoCells = StereoCells::pair(0x8268);
pub const MIX_RES_C: StereoCells = StereoCells::pair(0x826c);
pub const TAIL_SRC_827A: StereoCells = StereoCells::pair(0x827a);

// =============================================================================
// Stage-1 gain/filter bank (`b0088..b0151`)
// =============================================================================

/// Stage-1 L/R mirror pair written for stage-2 replay.
pub const STAGE1_MIRROR: StereoCells = StereoCells::pair(0x2178);
/// Biquad A/B output + working pairs.
pub const PA_OUT: StereoCells = StereoCells::pair(0x213f);
pub const PA_W: StereoCells = StereoCells::pair(0x2135);
pub const PB_OUT: StereoCells = StereoCells::pair(0x2141);
pub const PB_W: StereoCells = StereoCells::pair(0x2137);
/// Stage-1 coefficients `c178..c17d` (pre-gain + biquad A tap set).
pub const STAGE1_COEFFS: Cells = Cells::at(0xc178, 6); // idx: c178=0..c17d=5
/// Stage-1 forwards to the Bank-7 stream / IO_FWD mirrors (`L109..L111`).
pub const STAGE1_FWD_A: Cells = Cells::at(0x2166, 1);
pub const STAGE1_FWD_B: Cells = Cells::at(0x2168, 1);

// =============================================================================
// Stage-1 tail: biquad chain + routing (`b0152` region, `212f..2178`)
// =============================================================================

/// Accumulator pairs (`212f` wet-sum, `2131/2133` output-sum accs).
pub const ACC_F: StereoCells = StereoCells::pair(0x212f);
pub const ACC0: StereoCells = StereoCells::pair(0x2131);
pub const ACC1: StereoCells = StereoCells::pair(0x2133);
/// Per-chain (a..d) state: out, cross-state, y, and x pairs.
pub const P_AO: StereoCells = StereoCells::pair(0x2143);
pub const P_BO: StereoCells = StereoCells::pair(0x2145);
pub const P_DO: StereoCells = StereoCells::pair(0x2147);
pub const P_AX: StereoCells = StereoCells::interleaved(0x2149, 2);
pub const P_CX: StereoCells = StereoCells::interleaved(0x214d, 2);
pub const P_DX: StereoCells = StereoCells::interleaved(0x2151, 2);
pub const P_YA: StereoCells = StereoCells::pair(0x2139);
pub const P_YB2: StereoCells = StereoCells::pair(0x217e);
pub const P_YC: StereoCells = StereoCells::pair(0x213b);
pub const P_DY: StereoCells = StereoCells::pair(0x2155);
/// Wet-blend taps feeding the output tail / final mix.
pub const W_A: StereoCells = StereoCells::pair(0x2157);
pub const W_B: StereoCells = StereoCells::pair(0x2159);
pub const W_C: StereoCells = StereoCells::pair(0x212a);
pub const W_D: StereoCells = StereoCells::pair(0x213d);
/// Stage-1-tail biquad coefficient block `c17e..c18f` (per-chain a/b taps).
pub const STAGE1_BQ_COEFFS: Cells = Cells::at(0xc17e, 18); // c17e + n
/// Stage-1-tail routing/gain coefficient block `c190..c19c`.
pub const STAGE1_ROUTE_COEFFS: Cells = Cells::at(0xc190, 13); // c190 + n

// =============================================================================
// Band banks 1 & 2 (`b0152..b0452`, `b1028..b1254` region kernels)
// =============================================================================

/// Band bank state pairs (aliases `W_C` = `0x212a..0x212b` and `BUS_2D` = `0x212d..0x212e`).
pub const BAND1_STATE: StereoCells = W_C;
pub const BAND2_STATE: StereoCells = BUS_2D;
/// Band cascade outputs `out_c/d` and `out_e/f` (16-cell stereo runs).
pub const BAND_STATE_CD: StereoCells = StereoCells::at(0x21c0, 16);
pub const BAND_STATE_EF: StereoCells = StereoCells::at(0x21e0, 16);
/// Band coefficient tables, 16-band modulo-8 fold (stock idiom).
pub const BAND1_COEFFS_A: FoldCells = FoldCells::at(0xc19d, 8);
pub const BAND1_COEFFS_B: FoldCells = FoldCells::at(0xc1a5, 8);
pub const BAND2_COEFFS: FoldCells = FoldCells::at(0xc1ad, 8);
/// Band bank outputs = resonator bank inputs (16-cell stereo runs).
pub const RES1_IN: StereoCells = StereoCells::at(0x2200, 16);
pub const RES2_IN: StereoCells = StereoCells::at(0x2220, 16);

// =============================================================================
// Resonator banks (`b0452..b0932`): state runs + 11 coefficient tables
// =============================================================================

/// Bank-0 (L) / Bank-1 (R) state run bases, bank 1 & 2 (`b452..b932`).
pub const RES1_STATE_L_BASE: u16 = 0x0009;
pub const RES1_STATE_R_BASE: u16 = 0x2240;
pub const RES2_STATE_L_BASE: u16 = 0x00a9;
pub const RES2_STATE_R_BASE: u16 = 0x2300;
/// State run pitches: L `+10*i`, R `+12*i` (R skewed +2), 16 channels.
pub const RES_STATE_LEN: u16 = 16;
pub const RES_PITCH_L: u16 = 10;
pub const RES_PITCH_R: u16 = 12;
pub const RES_R_SKEW: u16 = 2;
/// Residue roles within a 10-cell L state run (R run = base+2, 12 pitch).
pub const RES_RES_X: u16 = 0; //  x  (current input)
pub const RES_RES_S1: u16 = 1; //  s1 (ff state)
pub const RES_RES_S2: u16 = 2; //  s2 (ff state; r4 write-through)
pub const RES_RES_S3: u16 = 3; //  s3 (ff state)
pub const RES_RES_R4: u16 = 4; //  r4 (ff out, re-read at out_s)
pub const RES_RES_U: u16 = 5; //  u  (damping input)
pub const RES_RES_P: u16 = 6; //  p  (damping sum, stored)
pub const RES_RES_V: u16 = 7; //  v  (damping addend)
pub const RES_RES_O: u16 = 8; //  o  (resonator out, stored)
pub const RES_RES_W: u16 = 9; //  w  (damping core state)
/// Split-bank state view for one residue role.
pub const fn res_state(b0: u16, b1: u16, residue: u16) -> StereoCells {
    StereoCells::split(
        b0 + residue,
        b1 + RES_R_SKEW + residue,
        RES_STATE_LEN,
        RES_PITCH_L,
        RES_PITCH_R,
    )
}
/// Resonator coefficient tables, one 16-cell run per role (stock
/// `b0452..b0932` bundle streams):
pub const RES_IN_GAIN: Cells = Cells::at(0xc097, 16); // x  * c097 (input gain)
pub const RES_FF1: Cells = Cells::at(0xc0a7, 16); // s1 * c0a7 (ff tap 1)
pub const RES_FF2: Cells = Cells::at(0xc0b7, 16); // s2 * c0b7 (ff tap 2)
pub const RES_CROSS: Cells = Cells::at(0xc0c7, 16); // r2 * c0c7 (ff cross)
pub const RES_FF_T2: Cells = Cells::at(0xc0d7, 16); // s2 * c0d7 (ff t2)
pub const RES_FF3: Cells = Cells::at(0xc0e7, 16); // s3 * c0e7 (ff tap 3)
pub const RES_DAMP_FB: Cells = Cells::at(0xc0f7, 16); // w|c * c0f7 (damping fb)
pub const RES_DAMP_GAIN: Cells = Cells::at(0xc107, 16); // b  * c107 (damping)
pub const RES_OUT_CPL: Cells = Cells::at(0xc117, 16); // o  * c117 (out coupling)
pub const RES_OUT_GAIN: Cells = Cells::at(0xc087, 16); // s  * c087 (out gain)
pub const RES_DRY_BLEND: Cells = Cells::at(0xc077, 16); // x2 * c077 (dry blend)
/// Resonator bank outputs (into the gain matrices).
pub const RES1_OUT: StereoCells = StereoCells::at(0x20b0, 16);
pub const RES2_OUT: StereoCells = StereoCells::at(0x20d0, 16);

// =============================================================================
// Resonator gain matrices (`b0933..b1028`): 2x2 rotation + gain
// =============================================================================

pub const RG_M11: Cells = Cells::at(0xc017, 16);
pub const RG_M12: Cells = Cells::at(0xc027, 16);
pub const RG_M21: Cells = Cells::at(0xc037, 16);
pub const RG_M22: Cells = Cells::at(0xc047, 16);
pub const RG_GAIN: Cells = Cells::at(0xc057, 16);
/// Gain matrix state runs (16-cell L/R block pairs, stock stride 16).
pub const GAIN_OUT_A: StereoCells = StereoCells::with_stride(0x23c0, 16, 16);
pub const GAIN_OUT_B: StereoCells = StereoCells::with_stride(0x23e0, 16, 16);

// =============================================================================
// Synthesis banks (`b1028..b1254`)
// =============================================================================

pub const SYNTH_Y0: StereoCells = StereoCells::with_stride(0x2400, 16, 16);
pub const SYNTH_Y1: StereoCells = StereoCells::with_stride(0x2420, 16, 16);
pub const SYNTH_O44: StereoCells = StereoCells::with_stride(0x2440, 16, 16);
pub const SYNTH_O46: StereoCells = StereoCells::with_stride(0x2460, 16, 16);
pub const SYNTH_H: StereoCells = StereoCells::with_stride(0x2480, 16, 16);
/// Synth accumulators.
pub const SYNTH_ACC: StereoCells = StereoCells::pair(0x2114);
pub const SYNTH_ACC2: StereoCells = StereoCells::pair(0x2116);
pub const SYNTH_ACC3: StereoCells = StereoCells::with_stride(0x2118, 1, 2);
pub const BUS_211C: StereoCells = StereoCells::pair(0x211c);
/// Synth coefficient tables (modulo-8 fold, stock idiom) + per-channel gain.
pub const SYNTH_B_COEFFS: FoldCells = FoldCells::at(0xc1b5, 8);
pub const SYNTH_D_COEFFS: FoldCells = FoldCells::at(0xc1bd, 8);
pub const SYNTH_GAIN: Cells = Cells::at(0xc067, 16);
pub const SYNTH_EXT_C_COEFFS: FoldCells = FoldCells::at(0xc1cd, 8);
pub const SYNTH_EXT_D_COEFFS: FoldCells = FoldCells::at(0xc1c5, 8);
pub const SYNTH_EXT_MIX_COEFFS: FoldCells = FoldCells::at(0xc1dd, 8);

// =============================================================================
// Output sum / mix loop / output buses (`b1254..b1399`)
// =============================================================================

/// 32-tap stereo output-sum coefficient runs (inputs are `OUT_BUS_520` / `OUT_BUS_540`).
pub const OUTSUM_COEF_A: Cells = Cells::at(0xc127, 16);
pub const OUTSUM_COEF_B: Cells = Cells::at(0xc147, 16);
pub const OUTSUM_COEF_C: Cells = Cells::at(0xc137, 16);
pub const OUTSUM_COEF_D: Cells = Cells::at(0xc157, 16);
/// Output bus runs (16-cell L/R block pairs).
pub const OUT_BUS_520: StereoCells = StereoCells::with_stride(0x2520, 16, 16);
pub const OUT_BUS_540: StereoCells = StereoCells::with_stride(0x2540, 16, 16);
/// 16-channel mixer output run + accumulator.
pub const MIX_OUT_RUN: StereoCells = StereoCells::with_stride(0x20f0, 16, 16);
pub const MIX_ACC: StereoCells = StereoCells::pair(0x2110);
pub const MIX_ACC_CELL: Cells = Cells::at(0x2110, 1);
pub const MIX_COEFFS: FoldCells = FoldCells::at(0xc167, 8);

// =============================================================================
// Delay-ring taps, tap envelopes & blend filters (`b1399..b1507`)
// =============================================================================

/// Delay-ring tap H-register descriptor (`h7..h4`), in Q14 (`1/16384`) units
/// as loaded by the tap envelopes and `emit_inline_delay_clear`.
#[derive(Copy, Clone, Debug)]
pub struct DelayTapDesc {
    /// `h7`: Bank-0 bookkeeping slot index (in Q14, `word_idx / 16384`).
    pub b0_slot_q14: f64,
    /// `h6`: tap-DMA descriptor parameter (24-bit fixed-point).
    pub dma_desc: f64,
    /// `h5`: Bank-2 delay-window clear length (in Q14, `clear_words / 16384`).
    pub clear_len_q14: f64,
    /// `h4`: Bank-2 delay-window clear base offset (in Q14, `clear_base / 16384`).
    pub clear_base_q14: f64,
}

impl DelayTapDesc {
    pub const fn from_words(
        b0_slot: u16,
        dma_desc: f64,
        clear_words: u16,
        clear_base: u16,
    ) -> Self {
        const STEP: f64 = 1.0 / 16384.0;
        Self {
            b0_slot_q14: b0_slot as f64 * STEP,
            dma_desc,
            clear_len_q14: clear_words as f64 * STEP,
            clear_base_q14: clear_base as f64 * STEP,
        }
    }

    pub fn clear_words(self) -> u32 {
        (self.clear_len_q14 * 16384.0).round() as u32
    }
}

impl From<(f64, f64, f64, f64)> for DelayTapDesc {
    fn from((b0_slot_q14, dma_desc, clear_len_q14, clear_base_q14): (f64, f64, f64, f64)) -> Self {
        Self { b0_slot_q14, dma_desc, clear_len_q14, clear_base_q14 }
    }
}

/// Stock delay-ring tap descriptors (`b1399..b1482`, 130 total Bank-2 clear words).
pub const TAP0_DESC: DelayTapDesc = DelayTapDesc::from_words(800, 120.21875, 20, 0);
pub const TAP1_DESC: DelayTapDesc = DelayTapDesc::from_words(850, 0.75, 98, 20);
pub const TAP2_DESC: DelayTapDesc = DelayTapDesc::from_words(960, 6.546875, 12, 118);
pub const TAP3_DESC: DelayTapDesc = DelayTapDesc::from_words(1000, 6.7578125, 0, 130);

/// Delay-ring taps: per-tap ring / in-pair / mono env cells.
pub const TAP0_ENV: Cells = Cells::at(0x2002, 1);
pub const TAP0_IN: StereoCells = StereoCells::pair(0x2003);
pub const TAP0_RING: StereoCells = StereoCells::pair(0x2005);
pub const TAP1_ENV: Cells = Cells::at(0x2007, 1);
pub const TAP1_IN: StereoCells = StereoCells::pair(0x2008);
pub const TAP1_RING: StereoCells = StereoCells::pair(0x200a);
pub const TAP2_RING: StereoCells = StereoCells::pair(0x200c);
pub const TAP2_SUM_IN: StereoCells = StereoCells::pair(0x200e);
pub const TAP3_RING: StereoCells = StereoCells::pair(0x201a);
pub const TAP3_SUM_IN: StereoCells = StereoCells::pair(0x201c);
/// Tap coefficients (per-ring blend/decay) + tap-sum gains.
pub const TAP_COEF_0: Cells = Cells::at(0xc000, 1);
pub const TAP_COEF_1: Cells = Cells::at(0xc001, 1);
pub const TAP_COEF_2: Cells = Cells::at(0xc002, 1);
pub const TAP_COEF_3: Cells = Cells::at(0xc003, 1);
pub const TAP_COEF_4: Cells = Cells::at(0xc004, 1);
pub const TAP_COEF_5: Cells = Cells::at(0xc005, 1);
pub const TAP_SUM_GAIN_0: Cells = Cells::at(0xc009, 1);
pub const TAP_SUM_GAIN_1: Cells = Cells::at(0xc00a, 1);
pub const TAP_BLEND_0: Cells = Cells::at(0xc1e5, 1);
pub const TAP_BLEND_1: Cells = Cells::at(0xc1e6, 1);
pub const TAP_SUM_GAIN_C008: Cells = Cells::at(0xc008, 1);
/// Tap input/accumulator stereo sources.
pub const TAP_IN_AA: StereoCells = StereoCells::pair(0x20aa);
pub const TAP_IN_AC: StereoCells = StereoCells::pair(0x20ac);
/// Tap envelope outputs (per-tap L/R pairs).
pub const ENV_TAP0: StereoCells = StereoCells::pair(0x211e);
pub const ENV_TAP1: StereoCells = StereoCells::pair(0x2120);
pub const ENV_TAP2: StereoCells = StereoCells::pair(0x2122);
pub const ENV_TAP3: StereoCells = StereoCells::pair(0x2124);
/// Tap blend-filter state.
pub const ENV_BLEND_26: StereoCells = StereoCells::with_stride(0x2126, 1, 2);
pub const ENV_BLEND_27: StereoCells = StereoCells::with_stride(0x2127, 1, 2);

// =============================================================================
// Final mix (`b1399..b1426`), wet/dry (`b1425..b1507`), output tail
// =============================================================================

pub const MIX_A6: StereoCells = StereoCells::pair(0x20a6);
pub const MIX_A8: StereoCells = StereoCells::pair(0x20a8);
/// Final-mix blend gains c012..c016, shared blend gain c177, per-bus gains.
pub const MIX_COEFFS_C012: Cells = Cells::at(0xc012, 5); // c012..c016
pub const MIX_GAIN_177: Cells = Cells::at(0xc177, 1);
pub const MIX_COEFFS_C1E7: Cells = Cells::at(0xc1e7, 4); // c1e7..c1ea
pub const WETDRY_COEFFS_C00B: Cells = Cells::at(0xc00b, 7); // c00b..c011
pub const WETDRY_COEFFS_C1EB: Cells = Cells::at(0xc1eb, 7); // c1eb..c1f1
/// Output buses 5b..61 (per-section pair destinations).
pub const OUT_BUS_5B: StereoCells = StereoCells::pair(0x215b);
pub const OUT_BUS_5D: StereoCells = StereoCells::pair(0x215d);
pub const OUT_BUS_5F: StereoCells = StereoCells::pair(0x215f);
pub const OUT_BUS_61: StereoCells = StereoCells::pair(0x2161);
/// Final-mix staging bus pair (cleared per sample, see `CLEAR_CELLS`).
pub const BUS_2D: StereoCells = StereoCells::pair(0x212d);
/// Final-mix blend pairs + wet/dry state.
pub const FINAL_2580: StereoCells = StereoCells::pair(0x2580);
pub const FINAL_2582: StereoCells = StereoCells::pair(0x2582);
pub const WETDRY_63: StereoCells = StereoCells::pair(0x2163);
pub const WETDRY_65: StereoCells = StereoCells::with_stride(0x2165, 1, 2);
pub const WETDRY_69: StereoCells = StereoCells::with_stride(0x2169, 1, 2);
pub const WETDRY_6D: StereoCells = StereoCells::pair(0x216d);
pub const WETDRY_6F: StereoCells = StereoCells::pair(0x216f);
pub const WETDRY_72: StereoCells = StereoCells::with_stride(0x2172, 1, 2);
pub const WETDRY_71: Cells = Cells::at(0x2171, 1);
/// Output-tail state: gain rows (8+16 stride), fold destination, tail copy.
pub const TAIL_Q0: StereoCells = StereoCells::with_stride(0x2400, 8, 16);
pub const TAIL_Q1: StereoCells = StereoCells::with_stride(0x2420, 8, 16);
pub const TAIL_Q2: StereoCells = StereoCells::with_stride(0x2408, 8, 16);
pub const TAIL_Q3: StereoCells = StereoCells::with_stride(0x2428, 8, 16);
pub const FOLD_DEST: StereoCells = StereoCells::interleaved(0x2584, 8);
pub const TAIL_DST_94: StereoCells = StereoCells::pair(0x2594);
pub const SINK_SRC_BASE: Cells = Cells::at(0x2584, 8);
/// Tail copy links (source cell -> mirror cell).
pub const TAIL_LINKS: [(u16, u16); 8] = [
    (0x2169, 0x6020),
    (0x216b, 0x6021),
    (0x216d, 0x60a0),
    (0x216e, 0x60a1),
    (0x216f, 0x6080),
    (0x2170, 0x6081),
    (0x2173, 0x6090),
    (0x2175, 0x6091),
];

// =============================================================================
// Peak meters (`a006..a019`) + reset-flag chain
// =============================================================================

pub const METER_RESET_FLAG: Cells = Cells::at(0xa005, 1);
pub const METER_FLAG_PREV: Cells = Cells::at(0x2176, 1);
pub const METER_FLAG_RAW: Cells = Cells::at(0x2177, 1);
/// 20 peak-hold links: (source level cell, meter destination).
pub const METER_LINKS: [(u16, u16); 20] = [
    (0x2169, 0xa006),
    (0x216b, 0xa007),
    (0x215d, 0xa008),
    (0x215e, 0xa009),
    (0x2584, 0xa00a),
    (0x2585, 0xa00b),
    (0x2586, 0xa00c),
    (0x2587, 0xa00d),
    (0x2588, 0xa00e),
    (0x2589, 0xa00f),
    (0x258a, 0xa010),
    (0x258b, 0xa011),
    (0x258c, 0xa012),
    (0x258d, 0xa013),
    (0x258e, 0xa014),
    (0x258f, 0xa015),
    (0x2590, 0xa016),
    (0x2591, 0xa017),
    (0x2592, 0xa018),
    (0x2593, 0xa019),
];

// =============================================================================
// Extern sub-program addresses (stock ROM shared subs, NOT RAM cells)
// =============================================================================

pub const SUB_5000: u16 = 0x5000;
pub const SUB_5800: u16 = 0x5800;
pub const SUB_5A00: u16 = 0x5a00;
pub const SUB_5E00: u16 = 0x5e00;
pub const SUB_6000: u16 = IOMD0_RANGE.0;
pub const SUB_6003: u16 = 0x6003;
/// Bypass-gated call target (`stage1_tail`).
pub const SUB_BYPASS: u16 = 0x6006;

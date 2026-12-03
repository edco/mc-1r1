//! SYSCTRL `0x4000_0000` — system control window (register map §2).
//!
//! **Read-only by law here:** the band #719 census and `mc-1r1/DISPLAY.md`
//! §2.2 both confirm *no vendor code in any image writes
//! `0x4000_0000..0x4000_0034`*. The "core 0 wakes core 1 via SYSCTRL" boot
//! diagram line is unsupported by code — Core 1 release is the loader's
//! ITCM publish + SMC1 command pair (register map §7.3, `DISPLAY.md` §7,
//! implemented in `core0/src/loader.rs`).
//!
//! The core-1 reset/deassert bitmask is **not recoverable from firmware**;
//! a software warm restart requires a live hardware probe (PLAN.md §5.8,
//! open). No write API is provided on purpose.

use crate::memmap::SYSCTRL_BASE;

/// Window extent observed in the census (register map §1).
pub const SYSCTRL_WINDOW_LEN: usize = 0x34 + 4;

/// Census-confirmed base address (mirrors `memmap::SYSCTRL_BASE`).
pub const SYSCTRL: usize = SYSCTRL_BASE;

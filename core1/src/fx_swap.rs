//! Task 4.6 — Non-Blocking `RAMCLR` Effect Swap State Machine (`0x1500`/`0x1100`).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwapPhase {
    Idle,
    FadeOut,
    ClearDelayRam { ticks_left: u16 },
    LoadMicrocode,
    FadeIn,
}

pub struct FxSwapFsm {
    pub phase: SwapPhase,
    pub pending_mfx_type: u8,
}

impl FxSwapFsm {
    pub const fn new() -> Self {
        Self {
            phase: SwapPhase::Idle,
            pending_mfx_type: 0,
        }
    }

    pub fn request_swap(&mut self, mfx_type: u8) {
        self.pending_mfx_type = mfx_type;
        self.phase = SwapPhase::FadeOut;
    }

    /// Advance 1 ms non-blocking on SysTick. Returns `Some(mfx_type)` when ready to load.
    pub fn tick_1ms(&mut self) -> Option<u8> {
        match self.phase {
            SwapPhase::Idle => None,
            SwapPhase::FadeOut => {
                self.phase = SwapPhase::ClearDelayRam { ticks_left: 4 };
                None
            }
            SwapPhase::ClearDelayRam { ticks_left } => {
                if ticks_left <= 1 {
                    self.phase = SwapPhase::LoadMicrocode;
                } else {
                    self.phase = SwapPhase::ClearDelayRam {
                        ticks_left: ticks_left - 1,
                    };
                }
                None
            }
            SwapPhase::LoadMicrocode => {
                self.phase = SwapPhase::FadeIn;
                Some(self.pending_mfx_type)
            }
            SwapPhase::FadeIn => {
                self.phase = SwapPhase::Idle;
                None
            }
        }
    }
}

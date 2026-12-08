//! Task 5.2 — Menu Stack, Confirm Dialogs & Tap Tempo Calculator.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuId {
    ToneEdit,
    KitEdit,
    LooperEdit,
    TrackSettings,
    ClipSettings,
    MeasureSettings,
    MotionEdit,
    CopyMenu,
    TotalFx,
    ScatterEdit,
    Tempo,
    Utility,
    Project,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuFrame {
    pub id: MenuId,
    pub tab: u8,
    pub item: u8,
    pub editing: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfirmKind {
    FactoryReset,
    SdCardFormat,
    DeleteProject,
    ClearTrack,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConfirmDialog {
    pub kind: ConfirmKind,
    pub title: [u8; 16],
}

impl ConfirmDialog {
    pub const PROMPT_ROW1: [u8; 16] = *b"Exit:N Ent:Y    ";

    pub const fn new(kind: ConfirmKind) -> Self {
        let title = match kind {
            ConfirmKind::FactoryReset => *b"Factory Reset?  ",
            ConfirmKind::SdCardFormat => *b"SD Card Format? ",
            ConfirmKind::DeleteProject => *b"Delete Project? ",
            ConfirmKind::ClearTrack => *b"Clear Track?    ",
        };
        Self { kind, title }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuStack {
    frames: [Option<MenuFrame>; 4],
    depth: usize,
    pub confirm: Option<ConfirmDialog>,
}

impl Default for MenuStack {
    fn default() -> Self {
        Self::new()
    }
}

impl MenuStack {
    pub const fn new() -> Self {
        Self {
            frames: [None; 4],
            depth: 0,
            confirm: None,
        }
    }

    pub fn push(&mut self, id: MenuId) -> bool {
        if self.depth >= 4 {
            return false;
        }
        self.frames[self.depth] = Some(MenuFrame {
            id,
            tab: 0,
            item: 0,
            editing: false,
        });
        self.depth += 1;
        true
    }

    pub fn pop(&mut self) -> bool {
        if self.confirm.is_some() {
            self.confirm = None;
            return true;
        }
        if self.depth == 0 {
            return false;
        }
        self.depth -= 1;
        self.frames[self.depth] = None;
        true
    }

    pub fn top_mut(&mut self) -> Option<&mut MenuFrame> {
        if self.depth == 0 {
            None
        } else {
            self.frames[self.depth - 1].as_mut()
        }
    }

    pub fn top(&self) -> Option<MenuFrame> {
        if self.depth == 0 {
            None
        } else {
            self.frames[self.depth - 1]
        }
    }

    pub fn open_confirm(&mut self, kind: ConfirmKind) {
        self.confirm = Some(ConfirmDialog::new(kind));
    }
}

/// Rolling tap-tempo calculator (`[SHIFT] + [EXIT]`, 3+ taps -> `40.00..=300.00` BPM).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TapTempoCalc {
    timestamps_ms: [u32; 4],
    count: u8,
}

impl Default for TapTempoCalc {
    fn default() -> Self {
        Self::new()
    }
}

impl TapTempoCalc {
    pub const fn new() -> Self {
        Self {
            timestamps_ms: [0; 4],
            count: 0,
        }
    }

    /// Record a tap at `now_ms`. Returns `Some(bpm_x100)` once 3+ taps are recorded within 2 s.
    pub fn tap(&mut self, now_ms: u32) -> Option<u16> {
        if self.count > 0 {
            let prev = self.timestamps_ms[(self.count - 1) as usize];
            if now_ms.saturating_sub(prev) > 2000 {
                self.count = 0;
            }
        }
        if (self.count as usize) < 4 {
            self.timestamps_ms[self.count as usize] = now_ms;
            self.count += 1;
        } else {
            self.timestamps_ms.copy_within(1..4, 0);
            self.timestamps_ms[3] = now_ms;
        }
        if self.count < 3 {
            return None;
        }
        let n = self.count as usize;
        let span = self.timestamps_ms[n - 1].saturating_sub(self.timestamps_ms[0]);
        let intervals = (n - 1) as u32;
        if span == 0 {
            return Some(30_000);
        }
        // bpm_x100 = 6_000_000 * intervals / span
        let bpm_x100 = (6_000_000u64 * intervals as u64 / span as u64) as u32;
        Some(bpm_x100.clamp(4_000, 30_000) as u16)
    }
}

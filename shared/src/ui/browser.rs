//! Task 5.2 — Non-Blocking SD / Preset Browser State.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowserSource {
    Project,
    Clip,
    Sample,
    Midi,
    SoundPack,
    Preset,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BrowserState {
    pub source: BrowserSource,
    pub cursor: u16,
    pub total_count: u16,
    pub window_start: u16,
    pub entries: [[u8; 16]; 8],
    pub loading: bool,
}

impl Default for BrowserState {
    fn default() -> Self {
        Self::new(BrowserSource::Project)
    }
}

impl BrowserState {
    pub const fn new(source: BrowserSource) -> Self {
        Self {
            source,
            cursor: 0,
            total_count: 0,
            window_start: 0,
            entries: [[b' '; 16]; 8],
            loading: false,
        }
    }

    pub fn begin_load(&mut self, source: BrowserSource) {
        self.source = source;
        self.cursor = 0;
        self.window_start = 0;
        self.total_count = 0;
        self.loading = true;
    }

    pub fn apply_page(&mut self, total: u16, window_start: u16, entries: &[[u8; 16]; 8]) {
        self.total_count = total;
        self.window_start = window_start;
        self.entries = *entries;
        self.loading = false;
        if self.cursor >= total && total > 0 {
            self.cursor = total - 1;
        }
    }

    pub fn move_cursor(&mut self, delta: i8) {
        if self.total_count == 0 {
            return;
        }
        let next = (self.cursor as i32 + delta as i32).clamp(0, (self.total_count - 1) as i32);
        self.cursor = next as u16;
    }

    pub fn selected_name(&self) -> Option<[u8; 16]> {
        if self.total_count == 0 {
            return None;
        }
        let rel = self.cursor.checked_sub(self.window_start)? as usize;
        self.entries.get(rel).copied()
    }
}

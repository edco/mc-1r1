//! Task 4.5 — Pure `#![no_std]` 64 MiB ERAM Page Arena & `LOOPER OPTIMIZE` Compaction.
//!
//! Zero `unsafe`, zero MMIO. Manages `2048 × 32 KiB` pages (`0x0000_0000..=0x03FF_FFFF`),
//! enforcing `0x40` zeroed guard words at sample lead-in/tail.

pub const ERAM_PAGES: usize = 2048;
pub const ERAM_PAGE_BYTES: usize = 32 * 1024;
pub const ERAM_GUARD_WORDS: usize = 0x40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EramSlot {
    pub start_page: u16,
    pub page_count: u16,
    pub sample_frames: u32,
    pub sample_rate_hz: u32,
    pub loop_start: u32,
    pub loop_end: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompactionMove {
    pub slot_idx: u16,
    pub from_page: u16,
    pub to_page: u16,
    pub page_count: u16,
}

#[derive(Clone, Debug)]
pub struct EramArena {
    bitmap: [u64; ERAM_PAGES / 64],
}

impl Default for EramArena {
    fn default() -> Self {
        Self::new()
    }
}

impl EramArena {
    pub const fn new() -> Self {
        Self {
            bitmap: [0u64; ERAM_PAGES / 64],
        }
    }

    #[inline]
    fn is_used(&self, page: usize) -> bool {
        (self.bitmap[page / 64] >> (page % 64)) & 1 != 0
    }

    #[inline]
    fn set_used(&mut self, page: usize, used: bool) {
        let word = &mut self.bitmap[page / 64];
        let bit = 1u64 << (page % 64);
        if used {
            *word |= bit;
        } else {
            *word &= !bit;
        }
    }

    pub fn used_pages(&self) -> u16 {
        let mut count = 0u16;
        for w in self.bitmap {
            count = count.saturating_add(w.count_ones() as u16);
        }
        count
    }

    pub fn free_pages(&self) -> u16 {
        (ERAM_PAGES as u16).saturating_sub(self.used_pages())
    }

    pub fn largest_free_run(&self) -> u16 {
        let mut best = 0u16;
        let mut cur = 0u16;
        for p in 0..ERAM_PAGES {
            if self.is_used(p) {
                cur = 0;
            } else {
                cur += 1;
                if cur > best {
                    best = cur;
                }
            }
        }
        best
    }

    /// Allocate `bytes` (rounded up to `32 KiB` pages, including `0x40` guard words).
    pub fn alloc(&mut self, bytes: usize) -> Option<(u16, u16)> {
        let total = bytes.saturating_add(ERAM_GUARD_WORDS * 4);
        let needed = total.div_ceil(ERAM_PAGE_BYTES).max(1);
        if needed > ERAM_PAGES {
            return None;
        }
        let mut run_start = 0usize;
        let mut run_len = 0usize;
        for p in 0..ERAM_PAGES {
            if self.is_used(p) {
                run_start = p + 1;
                run_len = 0;
            } else {
                run_len += 1;
                if run_len == needed {
                    for k in run_start..run_start + needed {
                        self.set_used(k, true);
                    }
                    return Some((run_start as u16, needed as u16));
                }
            }
        }
        None
    }

    pub fn free(&mut self, start_page: u16, page_count: u16) {
        let end = (start_page as usize)
            .saturating_add(page_count as usize)
            .min(ERAM_PAGES);
        for p in (start_page as usize)..end {
            self.set_used(p, false);
        }
    }

    /// `LOOPER OPTIMIZE`: plan contiguous compaction from page `0` upward.
    /// Updates `slots` and `self.bitmap`, returning the number of `CompactionMove`s emitted.
    pub fn plan_compaction(
        &mut self,
        slots: &mut [Option<EramSlot>],
        moves: &mut [CompactionMove],
    ) -> usize {
        // Sort active indices by `start_page` via simple insertion selection (no alloc).
        let mut order: [Option<usize>; 64] = [None; 64];
        let mut count = 0usize;
        for (idx, s) in slots.iter().enumerate() {
            if s.is_some() && count < order.len() {
                order[count] = Some(idx);
                count += 1;
            }
        }
        for i in 0..count {
            for j in (i + 1)..count {
                let ia = order[i].unwrap();
                let ib = order[j].unwrap();
                if slots[ib].unwrap().start_page < slots[ia].unwrap().start_page {
                    order.swap(i, j);
                }
            }
        }

        self.bitmap = [0u64; ERAM_PAGES / 64];
        let mut cursor = 0u16;
        let mut emitted = 0usize;
        for k in 0..count {
            let idx = order[k].unwrap();
            let mut s = slots[idx].unwrap();
            if s.start_page != cursor && emitted < moves.len() {
                moves[emitted] = CompactionMove {
                    slot_idx: idx as u16,
                    from_page: s.start_page,
                    to_page: cursor,
                    page_count: s.page_count,
                };
                emitted += 1;
            }
            s.start_page = cursor;
            for p in (cursor as usize)..((cursor + s.page_count) as usize).min(ERAM_PAGES) {
                self.set_used(p, true);
            }
            cursor = cursor.saturating_add(s.page_count);
            slots[idx] = Some(s);
        }
        emitted
    }
}

#[inline]
pub const fn eram_page_addr(page: u16) -> u32 {
    (page as u32) * (ERAM_PAGE_BYTES as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eram_alloc_free_and_compaction() {
        let mut arena = EramArena::new();
        assert_eq!(arena.free_pages(), 2048);

        let a = arena.alloc(64 * 1024).unwrap(); // 3 pages (64 KiB + guard)
        let b = arena.alloc(32 * 1024).unwrap(); // 2 pages
        let c = arena.alloc(32 * 1024).unwrap(); // 2 pages
        assert_eq!(a.0, 0);
        assert_eq!(b.0, a.1);

        arena.free(a.0, a.1);
        let mut slots = [
            None,
            Some(EramSlot {
                start_page: b.0,
                page_count: b.1,
                sample_frames: 1000,
                sample_rate_hz: 44100,
                loop_start: 0,
                loop_end: 1000,
            }),
            Some(EramSlot {
                start_page: c.0,
                page_count: c.1,
                sample_frames: 1000,
                sample_rate_hz: 44100,
                loop_start: 0,
                loop_end: 1000,
            }),
        ];
        let mut moves = [CompactionMove {
            slot_idx: 0,
            from_page: 0,
            to_page: 0,
            page_count: 0,
        }; 4];
        let n = arena.plan_compaction(&mut slots, &mut moves);
        assert_eq!(n, 2);
        assert_eq!(moves[0].to_page, 0);
        assert_eq!(slots[1].unwrap().start_page, 0);
        assert_eq!(slots[2].unwrap().start_page, b.1);
        assert_eq!(arena.largest_free_run(), 2048 - b.1 - c.1);
    }

    #[test]
    fn eram_out_of_memory() {
        let mut arena = EramArena::new();
        assert!(arena.alloc(ERAM_PAGES * ERAM_PAGE_BYTES + 1).is_none());
    }
}

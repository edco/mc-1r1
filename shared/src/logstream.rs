//! Log stream ring buffer (debug console `log on` — PLAN §8 law 7(c) pure).
//!
//! A byte ring producers `log!` into and the console drains to CDC-ACM.
//! Core 0 wraps this in a critical section; the ring itself is pure logic
//! so it is host-testable. On overflow the oldest bytes are dropped (the
//! newest evidence is the valuable kind in a crash-adjacent log).

/// Ring capacity used on-target (bytes).
pub const LOG_RING_CAP: usize = 2048;

/// Byte ring with drop-oldest overflow.
#[derive(Clone)]
pub struct LogRing {
    buf: [u8; LOG_RING_CAP],
    head: usize,
    tail: usize,
}

impl Default for LogRing {
    fn default() -> Self {
        Self::new()
    }
}

impl LogRing {
    pub const fn new() -> Self {
        Self {
            buf: [0; LOG_RING_CAP],
            head: 0,
            tail: 0,
        }
    }

    /// Bytes currently buffered.
    #[inline]
    pub const fn len(&self) -> usize {
        self.head.wrapping_sub(self.tail)
    }

    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.head == self.tail
    }

    /// Append `data`; drop-oldest on overflow (returns bytes dropped).
    pub fn publish(&mut self, data: &[u8]) -> usize {
        let cap = LOG_RING_CAP;
        if data.len() >= cap {
            // Keep the tail of an oversized record.
            let keep = cap - 1;
            let src = &data[data.len() - keep..];
            self.buf[..keep].copy_from_slice(src);
            self.tail = 0;
            self.head = keep;
            return data.len() - keep;
        }
        let free = cap - 1 - self.len();
        let mut dropped = 0;
        if data.len() > free {
            // Drop oldest to make room.
            let need = data.len() - free;
            self.tail = self.tail.wrapping_add(need);
            dropped = need;
        }
        for &b in data {
            self.buf[self.head % cap] = b;
            self.head = self.head.wrapping_add(1);
        }
        dropped
    }

    /// Take up to `max` buffered bytes, oldest first, handing them to `f`
    /// (which returns `false` to stop the drain). Returns bytes taken.
    pub fn take<F: FnMut(&[u8]) -> bool>(&mut self, max: usize, mut f: F) -> usize {
        let cap = LOG_RING_CAP;
        let n = self.len().min(max);
        let mut taken = 0;
        // Contiguous run [tail, min(tail+n, cap)) then wrap.
        let first = n.min(cap - (self.tail % cap));
        if first > 0 {
            let base = self.tail % cap;
            if !f(&self.buf[base..base + first]) {
                return 0;
            }
            taken += first;
        }
        let rest = n - first;
        if rest > 0 && !f(&self.buf[0..rest]) {
            return taken;
        }
        taken += rest;
        self.tail = self.tail.wrapping_add(taken);
        taken
    }
}

#[cfg(test)]
mod tests {
    extern crate alloc;
    use alloc::vec;
    use alloc::vec::Vec;

    use super::*;

    #[test]
    fn fifo_order_and_drain() {
        let mut r = LogRing::new();
        assert_eq!(r.publish(b"ab"), 0);
        assert_eq!(r.publish(b"cd"), 0);
        assert_eq!(r.len(), 4);
        let mut out = [0u8; 8];
        let n = r.take(8, |b| {
            out[..b.len()].copy_from_slice(b);
            true
        });
        assert_eq!(n, 4);
        assert_eq!(&out[..4], b"abcd");
        assert!(r.is_empty());
    }

    #[test]
    fn drop_oldest_on_overflow() {
        let mut r = LogRing::new();
        let big = vec![b'x'; LOG_RING_CAP + 100];
        let dropped = r.publish(&big);
        assert_eq!(dropped, 101);
        assert_eq!(r.len(), LOG_RING_CAP - 1);
        // Wrap-around crossing: fill near the end, then publish more.
        let mut r2 = LogRing::new();
        for _ in 0..(LOG_RING_CAP - 4) {
            r2.publish(b"a");
        }
        r2.publish(b"123456789");
        let mut got = Vec::new();
        r2.take(LOG_RING_CAP, |b| {
            got.extend_from_slice(b);
            true
        });
        assert_eq!(got.len(), LOG_RING_CAP - 1);
        assert_eq!(&got[got.len() - 9..], b"123456789");
    }

    #[test]
    fn oversized_keeps_tail() {
        let mut r = LogRing::new();
        r.publish(b"old");
        let dropped = r.publish(&vec![b'y'; LOG_RING_CAP]);
        assert!(dropped >= LOG_RING_CAP - (LOG_RING_CAP - 1));
        assert_eq!(r.len(), LOG_RING_CAP - 1);
    }
}

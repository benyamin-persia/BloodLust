//! Memory between the network and the disk.
//!
//! A slow lane has a small buffer. One that fills it in no time gets a larger one, as long as all
//! together stay below a bound.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::lock;

pub(crate) const SMALLEST: usize = 32 * 1024;
const LARGEST: usize = 512 * 1024;
/// What all lanes together may hold in buffers larger than the smallest.
const MOST: usize = 32 * 1024 * 1024;
/// Buffers kept for the next lane.
const KEPT: usize = 32;

#[derive(Debug, Default)]
pub(crate) struct Buffers {
    free: Mutex<Vec<Vec<u8>>>,
    lent: AtomicUsize,
}

impl Buffers {
    /// One of this size, which is a power of two, or a smaller one when many are out.
    pub(crate) fn take(&self, size: usize) -> Vec<u8> {
        let lent = self.lent.load(Ordering::Relaxed);
        let size = if lent + size > MOST {
            SMALLEST
        } else {
            size.clamp(SMALLEST, LARGEST)
        };
        self.lent.fetch_add(size, Ordering::Relaxed);
        let mut free = lock(&self.free);
        let same = free.iter().position(|buffer| buffer.len() == size);
        let buffer = same.map(|at| free.swap_remove(at));
        drop(free);
        buffer.unwrap_or_else(|| vec![0; size])
    }

    pub(crate) fn give_back(&self, buffer: Vec<u8>) {
        let out = self.lent.fetch_sub(buffer.len(), Ordering::Relaxed) - buffer.len();
        let mut free = lock(&self.free);
        if out == 0 {
            // The last lane is done, and rest means small.
            *free = Vec::new();
        } else if free.len() < KEPT {
            free.push(buffer);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_has_a_bound_and_none_is_kept_at_rest() {
        let buffers = Buffers::default();
        let lent: Vec<_> = (0..200).map(|_| buffers.take(LARGEST)).collect();
        let large = lent.iter().filter(|buffer| buffer.len() == LARGEST).count();
        assert_eq!(large, MOST / LARGEST);
        assert!(
            lent.iter()
                .all(|buffer| [SMALLEST, LARGEST].contains(&buffer.len()))
        );
        for buffer in lent {
            buffers.give_back(buffer);
        }
        assert!(lock(&buffers.free).is_empty());
        assert_eq!(buffers.lent.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn a_buffer_is_used_again_while_there_is_work() {
        let buffers = Buffers::default();
        let _busy = buffers.take(SMALLEST);
        let buffer = buffers.take(SMALLEST * 2);
        let place = buffer.as_ptr();
        buffers.give_back(buffer);
        let again = buffers.take(SMALLEST * 2);
        assert_eq!(again.as_ptr(), place);
    }
}

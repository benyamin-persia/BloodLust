//! What a lane is told while it runs, and how far it is.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use tokio::sync::Notify;

use crate::lock;

/// Shared by a lane and whoever steers it.
///
/// Three rules hold at any time: `written <= claimed <= until`, `until` never grows, and a write
/// is only begun for bytes that are claimed. So a byte after the end that a trim was answered with
/// is never written.
#[derive(Debug)]
pub(crate) struct Reins {
    claims: Mutex<Claims>,
    written: AtomicU64,
    halted: AtomicBool,
    /// Something above has changed. Only the lane waits for it.
    pulled: Notify,
}

#[derive(Clone, Copy, Debug)]
struct Claims {
    claimed: u64,
    until: u64,
}

impl Reins {
    pub(crate) fn new(from: u64, until: Option<u64>) -> Self {
        Self {
            claims: Mutex::new(Claims {
                claimed: from,
                until: until.unwrap_or(u64::MAX).max(from),
            }),
            written: AtomicU64::new(from),
            halted: AtomicBool::new(false),
            pulled: Notify::new(),
        }
    }

    /// The lane ends at `until`, or where it has claimed bytes already. Gives back which.
    pub(crate) fn trim(&self, until: u64) -> u64 {
        let mut claims = lock(&self.claims);
        claims.until = claims.until.min(until.max(claims.claimed));
        self.pulled.notify_one();
        claims.until
    }

    /// Claims up to `count` bytes after the last claimed one, and gives back how many it got.
    pub(crate) fn claim(&self, count: usize) -> usize {
        let mut claims = lock(&self.claims);
        let room = claims.until - claims.claimed;
        let count = usize::try_from(room).map_or(count, |room| count.min(room));
        claims.claimed += count as u64;
        count
    }

    /// How many bytes after the claimed ones are still wanted.
    pub(crate) fn room(&self) -> u64 {
        let claims = lock(&self.claims);
        claims.until - claims.claimed
    }

    /// So many claimed bytes are in the file.
    pub(crate) fn wrote(&self, count: usize) {
        self.written.fetch_add(count as u64, Ordering::Release);
    }

    /// Every byte before this place is in the file.
    pub(crate) fn at(&self) -> u64 {
        self.written.load(Ordering::Acquire)
    }

    pub(crate) fn halt(&self) {
        self.halted.store(true, Ordering::Release);
        self.pulled.notify_one();
    }

    pub(crate) fn is_halted(&self) -> bool {
        self.halted.load(Ordering::Acquire)
    }

    pub(crate) async fn pulled(&self) {
        self.pulled.notified().await;
    }

    /// Ends when nothing more is wanted, for the time before the first byte.
    pub(crate) async fn done(&self) {
        while !self.is_halted() && self.room() > 0 {
            self.pulled().await;
        }
    }
}

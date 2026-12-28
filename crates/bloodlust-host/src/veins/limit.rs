//! Speed limits that several lanes share.
//!
//! A group is a line in time: whoever takes bytes moves its end on by the time they may take, and
//! waits until the place where they began. A lane that is in several groups waits for the latest.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::watch;
use tokio::time::Instant;

use crate::lock;

/// Every flow is in this one.
const ALL: u64 = 0;
/// What a group may catch up after a moment in which nobody took anything.
const BURST: Duration = Duration::from_millis(250);
/// What a lane takes at once is as much as it may have in this time.
const SIP: Duration = Duration::from_millis(20);
const LEAST: usize = 512;
/// More would wake fast lanes less often, and give each of them larger buffers.
const MOST: usize = 64 * 1024;

#[derive(Debug)]
struct Group {
    /// Bytes a second, or 0 for no limit.
    rate: AtomicU64,
    /// When the bytes that were taken so far have had their time.
    until: Mutex<Instant>,
}

#[derive(Debug)]
pub(crate) struct Groups {
    groups: Mutex<HashMap<u64, Arc<Group>>>,
    changed: watch::Sender<()>,
}

/// The groups of one lane.
#[derive(Clone, Debug)]
pub(crate) struct Share {
    groups: Vec<Arc<Group>>,
    changed: watch::Receiver<()>,
}

impl Groups {
    pub(crate) fn new() -> Self {
        Self {
            groups: Mutex::default(),
            changed: watch::Sender::new(()),
        }
    }

    pub(crate) fn limit(&self, id: u64, rate: u64) {
        let group = Arc::clone(lock(&self.groups).entry(id).or_insert_with(Group::new));
        if group.rate.swap(rate, Ordering::Relaxed) == rate {
            return;
        }
        *lock(&group.until) = Instant::now();
        // Those that wait took their place by the old rate.
        self.changed.send_replace(());
    }

    /// Forgets groups that nobody is in and that have no limit.
    pub(crate) fn tidy(&self) {
        lock(&self.groups).retain(|_, group| {
            Arc::strong_count(group) > 1 || group.rate.load(Ordering::Relaxed) > 0
        });
    }

    pub(crate) fn share(&self, ids: &[u64]) -> Share {
        let mut groups = lock(&self.groups);
        let mut seen = HashMap::new();
        for id in ids.iter().copied().chain([ALL]) {
            if let Entry::Vacant(entry) = seen.entry(id) {
                entry.insert(Arc::clone(groups.entry(id).or_insert_with(Group::new)));
            }
        }
        Share {
            groups: seen.into_values().collect(),
            changed: self.changed.subscribe(),
        }
    }
}

impl Group {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            rate: AtomicU64::new(0),
            until: Mutex::new(Instant::now()),
        })
    }
}

impl Share {
    pub(crate) fn is_limited(&self) -> bool {
        self.rates().any(|(_, rate)| rate > 0)
    }

    /// Takes the next few bytes in every group. Gives back when they may be read, and how many.
    ///
    /// These are few enough that all moves smoothly. A lane that a slow group holds back and that
    /// then has to wait its turn in a faster one takes more the next time, so that it does not
    /// fall behind its own rate.
    pub(crate) fn take(&self) -> (Instant, usize) {
        let now = Instant::now();
        let Some((slowest, rate)) = self.rates().min_by_key(|(_, rate)| *rate) else {
            return (now, MOST);
        };
        let behind = now.saturating_duration_since(*lock(&slowest.until));
        let bytes = u128::from(rate) * (SIP + behind.min(BURST)).as_nanos() / 1_000_000_000;
        let bytes = usize::try_from(bytes).unwrap_or(MOST).clamp(LEAST, MOST);
        let places = self.rates().map(|(group, rate)| {
            let mut until = lock(&group.until);
            let begin = (*until).max(now.checked_sub(BURST).unwrap_or(now));
            #[expect(clippy::cast_precision_loss, reason = "a nanosecond more or less")]
            let time = Duration::from_secs_f64(bytes as f64 / rate as f64);
            *until = begin + time;
            begin
        });
        (places.max().unwrap_or(now), bytes)
    }

    /// The groups that have a limit.
    fn rates(&self) -> impl Iterator<Item = (&Group, u64)> {
        let groups = self.groups.iter();
        let rates = groups.map(|group| (&**group, group.rate.load(Ordering::Relaxed)));
        rates.filter(|(_, rate)| *rate > 0)
    }

    /// Ends when a limit has changed since the last time.
    pub(crate) async fn changed(&mut self) {
        if self.changed.changed().await.is_err() {
            std::future::pending::<()>().await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Takes sips for ten seconds of a clock that only the test moves. Gives back what each lane
    /// had, and when.
    async fn sips(shares: Vec<Share>) -> Vec<Vec<(Duration, u64)>> {
        let start = Instant::now();
        let mut lanes = Vec::new();
        for share in shares {
            lanes.push(tokio::spawn(async move {
                let mut taken = Vec::new();
                loop {
                    let (begin, sip) = share.take();
                    tokio::time::sleep_until(begin).await;
                    if start.elapsed() >= Duration::from_secs(10) {
                        return taken;
                    }
                    taken.push((start.elapsed(), sip as u64));
                }
            }));
        }
        let mut all = Vec::new();
        for lane in lanes {
            all.push(lane.await.unwrap());
        }
        all
    }

    async fn drink(shares: Vec<Share>) -> Vec<u64> {
        let lanes = sips(shares).await;
        let sum = |lane: &Vec<(Duration, u64)>| lane.iter().map(|(_, sip)| sip).sum();
        lanes.iter().map(sum).collect()
    }

    /// The last sips of the ten seconds are taken and not counted.
    fn close(got: u64, wanted: u64) -> bool {
        got.abs_diff(wanted) * 25 <= wanted
    }

    #[tokio::test(start_paused = true)]
    async fn lanes_of_a_group_share_its_rate() {
        for rate in [10_000, 1_000_000, 300_000_000] {
            let groups = Groups::new();
            groups.limit(7, rate);
            let shares = (0..8).map(|_| groups.share(&[7])).collect();
            let taken = drink(shares).await;
            assert!(close(taken.iter().sum(), rate * 10), "{rate}: {taken:?}");
            let least = taken.iter().min().unwrap();
            assert!(close(least * 8, rate * 10), "fair: {taken:?}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_shared_rate_is_even_from_moment_to_moment() {
        for (rate, lanes) in [(50_000, 32), (1_000_000, 24), (100_000_000, 64)] {
            let groups = Groups::new();
            groups.limit(ALL, rate);
            // Three downloads.
            let shares = (0..lanes).map(|lane| groups.share(&[lane % 3 + 1]));
            let mut moments = [0; 100];
            for lane in sips(shares.collect()).await {
                let mut last = Duration::ZERO;
                for (at, sip) in lane {
                    moments[usize::try_from(at.as_millis() / 100).unwrap()] += sip;
                    assert!(at < last + Duration::from_secs(1), "{rate}: a long wait");
                    last = at;
                }
            }
            // The first moments may catch up for the time before.
            let even = |moment: &u64| close(*moment, rate / 10);
            assert!(moments[5..].iter().all(even), "{rate}: {moments:?}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn the_tightest_group_counts_and_the_rest_is_for_others() {
        let groups = Groups::new();
        groups.limit(ALL, 1_000_000);
        groups.limit(1, 100_000);
        for others in [1, 8] {
            let mut shares = vec![groups.share(&[1])];
            shares.extend((0..others).map(|_| groups.share(&[2])));
            let taken = drink(shares).await;
            let (slow, fast) = (taken[0], taken[1..].iter().sum());
            assert!(
                close(slow, 1_000_000) && close(fast, 9_000_000),
                "{taken:?}"
            );
        }
    }

    #[tokio::test(start_paused = true)]
    async fn nothing_waits_for_an_old_limit() {
        let groups = Groups::new();
        groups.limit(1, 1);
        let mut share = groups.share(&[1]);
        share.take();
        assert!(share.is_limited() && share.take().0 > Instant::now() + Duration::from_mins(5));
        groups.limit(1, 0);
        share.changed().await;
        assert!(!share.is_limited());
    }

    #[test]
    fn groups_without_use_are_forgotten() {
        let groups = Groups::new();
        for id in 1..100 {
            drop(groups.share(&[id, id]));
        }
        groups.limit(5, 10);
        groups.limit(6, 10);
        groups.limit(6, 0);
        groups.tidy();
        assert_eq!(
            lock(&groups.groups).keys().copied().collect::<Vec<_>>(),
            [5]
        );
    }
}

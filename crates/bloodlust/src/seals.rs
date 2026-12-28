//! The seals that are pressed onto downloads as they end well. Each is seen for a moment only, and
//! never on one that was finished before.
//!
//! One of them comes down with a few bats. The others that end meanwhile only lie there, so that a
//! queue that comes to its end is no swarm.

use std::cell::Cell;

use bloodlust_link::protocol::Id;

/// Seconds that one stays.
const STAYS: f64 = 2.5;
/// Seconds after which a row that has not been drawn yet was out of sight as it ended.
const LATE: f64 = 0.2;

#[derive(Debug, Default)]
pub(crate) struct Seals(Vec<Seal>);

#[derive(Debug)]
struct Seal {
    id: Id,
    /// When a frame has seen it first.
    since: Option<f64>,
    /// Whether it comes down with bats. That is known when its row is drawn, and stays so.
    fresh: Cell<Option<bool>>,
}

impl Seals {
    pub(crate) fn press(&mut self, finished: &[Id]) {
        self.0.retain(|seal| !finished.contains(&seal.id));
        self.0.extend(finished.iter().map(|id| Seal {
            id: *id,
            since: None,
            fresh: Cell::new(None),
        }));
    }

    /// The seal on this one, for the row that is drawn now. Whether it is a fresh one.
    pub(crate) fn on(&self, id: Id) -> Option<bool> {
        let own = self.0.iter().find(|seal| seal.id == id)?;
        let fresh = own.fresh.get().unwrap_or_else(|| {
            let other = self.0.iter().any(|seal| seal.fresh.get() == Some(true));
            !other
        });
        own.fresh.set(Some(fresh));
        Some(fresh)
    }

    /// Takes away those whose time is over. Whether there was one, and when to look again.
    pub(crate) fn pass(&mut self, now: f64) -> (bool, Option<f64>) {
        let before = self.0.len();
        let mut next: Option<f64> = None;
        self.0.retain_mut(|seal| {
            let since = *seal.since.get_or_insert(now);
            if seal.fresh.get().is_none() && now >= since + LATE {
                seal.fresh.set(Some(false));
            }
            let known = seal.fresh.get().is_some();
            let then = since + if known { STAYS } else { LATE };
            let stays = then > now;
            if stays {
                next = Some(next.map_or(then, |next| next.min(then)));
            }
            stays
        });
        (self.0.len() < before, next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_seal_goes_by_itself() {
        let mut seals = Seals::default();
        assert_eq!(seals.pass(0.0), (false, None));
        seals.press(&[7]);
        seals.pass(10.0);
        assert_eq!(seals.on(7), Some(true));
        assert_eq!(seals.pass(12.0), (false, Some(12.5)));
        // It is the same one until it goes, or it would come down again.
        assert_eq!(seals.on(7), Some(true));
        assert_eq!(seals.pass(12.5), (true, None));
        assert_eq!(seals.on(7), None);
    }

    #[test]
    fn a_hundred_that_end_together_are_no_swarm() {
        let mut seals = Seals::default();
        let all: Vec<Id> = (1..=100).collect();
        seals.press(&all);
        seals.pass(0.0);
        let fresh = || all.iter().filter(|id| seals.on(**id) == Some(true)).count();
        assert_eq!((fresh(), fresh()), (1, 1));
        seals.press(&[101]);
        seals.pass(1.0);
        assert_eq!(seals.on(101), Some(false));
        seals.pass(STAYS + 1.0);
        seals.press(&[102]);
        assert_eq!(seals.on(102), Some(true));
    }

    #[test]
    fn a_row_that_was_out_of_sight_has_no_bats_later() {
        let mut seals = Seals::default();
        seals.press(&[1]);
        assert_eq!(seals.pass(0.0), (false, Some(LATE)));
        assert_eq!(seals.pass(LATE), (false, Some(STAYS)));
        assert_eq!(seals.on(1), Some(false));
    }
}

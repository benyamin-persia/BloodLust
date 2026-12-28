//! What changes without a hand on it: what the core says, and time that passes. The window would
//! swap such a change in one frame, so whoever takes it in asks here whether it is to move.

use bloodlust_link::protocol::{Event, Id};
use rune::Tx;

/// More rows than these at once do not each move on their own.
const ROWS: usize = 50;

/// Seconds that rows take to their new places, and a little more.
const WAY: f64 = 0.25;

/// The rows that pass one another on the way to their new places.
#[derive(Debug, Default)]
pub(crate) struct Passing {
    rows: Vec<Id>,
    /// When they are there. `None` until a frame has seen them.
    until: Option<f64>,
}

impl Passing {
    /// The list was `before` and is `after` now. With one more or less all others only close up.
    pub(crate) fn start(&mut self, before: &[Id], after: &[Id]) {
        if before.len() != after.len() {
            return;
        }
        let both = before.iter().zip(after);
        let moved: Vec<Id> = both.filter(|(a, b)| a != b).map(|(_, b)| *b).collect();
        if !moved.is_empty() {
            *self = Self {
                rows: moved,
                until: None,
            };
        }
    }

    /// Whether this one is on its way.
    pub(crate) fn has(&self, id: Id) -> bool {
        !self.are_many() && self.rows.contains(&id)
    }

    /// So many that they are at their places at once.
    pub(crate) fn are_many(&self) -> bool {
        self.rows.len() > ROWS
    }

    /// Whether they have just arrived, and when to look again.
    pub(crate) fn pass(&mut self, now: f64) -> (bool, Option<f64>) {
        if self.rows.is_empty() {
            return (false, None);
        }
        let until = *self.until.get_or_insert(now + WAY);
        if until > now {
            return (false, Some(until));
        }
        *self = Self::default();
        (true, None)
    }
}

/// What has come since the last frame.
#[derive(Debug, Default)]
pub(crate) struct Stir {
    moves: bool,
    rows: usize,
}

impl Stir {
    pub(crate) fn hear(&mut self, event: &Event) {
        match event {
            // Numbers that come several times a second and go straight to what shows them.
            Event::Pulse(_) | Event::Detail(_) => {}
            Event::Downloads { changed, gone } => {
                self.rows += changed.len() + gone.len();
                self.moves = true;
            }
            _ => self.moves = true,
        }
    }

    /// The time of something is over, or the core is gone.
    pub(crate) fn pass(&mut self) {
        self.moves = true;
    }

    fn is_on(&self) -> bool {
        self.moves && self.rows <= ROWS
    }

    /// Lets the change that a view runs for come with its motion.
    pub(crate) fn give(&self, tx: &mut Tx) {
        if self.is_on() {
            tx.animated();
        }
    }
}

#[cfg(test)]
mod tests {
    use bloodlust_link::protocol::Pulse;

    use super::*;

    fn after(events: &[Event]) -> bool {
        let mut stir = Stir::default();
        for event in events {
            stir.hear(event);
        }
        stir.is_on()
    }

    #[test]
    fn a_pulse_alone_moves_nothing() {
        let pulse = Event::Pulse(Pulse::default());
        assert!(!after(&[]));
        assert!(!after(&[pulse.clone(), pulse.clone()]));
        assert!(after(&[pulse, Event::Countdown(None)]));
    }

    #[test]
    fn those_that_change_places_pass_one_another_for_a_moment() {
        let mut passing = Passing::default();
        passing.start(&[1, 2, 3, 4], &[1, 2, 4]);
        assert_eq!(passing.pass(0.0), (false, None));
        passing.start(&[1, 2, 3, 4], &[1, 3, 2, 4]);
        assert_eq!(
            [1, 2, 3, 4].map(|id| passing.has(id)),
            [false, true, true, false]
        );
        assert_eq!(passing.pass(5.0), (false, Some(5.0 + WAY)));
        assert_eq!(passing.pass(5.0 + WAY), (true, None));
        assert!(!passing.has(2));
        let all: Vec<Id> = (0..100).collect();
        let turned: Vec<Id> = (0..100).rev().collect();
        passing.start(&all, &turned);
        assert!(passing.are_many() && !passing.has(0));
    }

    #[test]
    fn a_few_rows_move_and_a_great_many_do_not() {
        let gone = |ids: std::ops::Range<u64>| Event::Downloads {
            changed: Vec::new(),
            gone: ids.collect(),
        };
        assert!(after(&[gone(1..2)]));
        assert!(!after(&[gone(1..30), gone(30..60)]));
    }
}

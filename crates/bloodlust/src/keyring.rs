//! Whether the system lets us at our passwords. Mostly it does so at once. After an update, or when
//! the keyring is locked, it asks the person first, and that window of the system may lie behind
//! ours.

use bloodlust_link::protocol::{HostCall, Id};

/// Seconds that an answer may take before a person has to be behind it.
const SOON: f64 = 1.0;

/// What the keyring has been asked and has not answered yet.
#[derive(Debug, Default)]
pub(crate) struct Keyring {
    /// Each with the time from which on it takes long. `None` until a frame has seen it.
    open: Vec<(Id, Option<f64>)>,
    asks: bool,
}

impl Keyring {
    /// Whether this is a call that the person may be asked about.
    pub(crate) fn is_for(call: &HostCall) -> bool {
        matches!(call, HostCall::Keep { .. } | HostCall::Recall { .. })
    }

    pub(crate) fn asked(&mut self, call: Id) {
        self.open.push((call, None));
    }

    pub(crate) fn answered(&mut self, call: Id) {
        self.open.retain(|(open, _)| *open != call);
    }

    /// Whether the system seems to ask the person.
    pub(crate) fn asks_the_person(&self) -> bool {
        self.asks
    }

    /// Whether that is not as it was, and when to look again.
    pub(crate) fn pass(&mut self, now: f64) -> (bool, Option<f64>) {
        let long = self.open.iter_mut();
        let first = long
            .map(|(_, long)| *long.get_or_insert(now + SOON))
            .reduce(f64::min);
        let asks = first.is_some_and(|long| long <= now);
        let turned = asks != self.asks;
        self.asks = asks;
        (turned, first.filter(|long| *long > now))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_at_once_leaves_nothing_behind() {
        let mut keyring = Keyring::default();
        assert_eq!(keyring.pass(0.0), (false, None));
        keyring.asked(1);
        keyring.answered(1);
        assert_eq!(keyring.pass(10.0), (false, None));
        keyring.asked(2);
        assert_eq!(keyring.pass(10.0), (false, Some(10.0 + SOON)));
        keyring.answered(2);
        assert_eq!(keyring.pass(10.5), (false, None));
    }

    /// One answer of the person is one for all that wait, and they come one after the other.
    #[test]
    fn several_questions_are_one_until_none_is_open() {
        let mut keyring = Keyring::default();
        keyring.asked(1);
        keyring.pass(0.0);
        keyring.asked(2);
        keyring.pass(0.9);
        assert_eq!(keyring.pass(SOON), (true, None));
        assert_eq!(keyring.pass(5.0), (false, None));
        keyring.answered(1);
        assert_eq!(keyring.pass(5.0), (false, None));
        assert!(keyring.asks_the_person());
        keyring.answered(2);
        assert_eq!(keyring.pass(5.0), (true, None));
        assert!(!keyring.asks_the_person());
    }
}

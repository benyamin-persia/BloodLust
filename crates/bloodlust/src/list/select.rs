//! What is chosen in a list, and how pointer and keys change it.

use std::collections::HashSet;

use bloodlust_link::protocol::Id;

/// How a press changes what is chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reach {
    /// This one and nothing else.
    Only,
    /// This one too, or not any more.
    Toggle,
    /// Everything from the last one that was pressed to this one.
    Span,
    /// The same, and what was chosen before stays.
    AddSpan,
}

impl Reach {
    pub(crate) fn of(shift: bool, cmd: bool) -> Self {
        match (shift, cmd) {
            (false, false) => Self::Only,
            (false, true) => Self::Toggle,
            (true, false) => Self::Span,
            (true, true) => Self::AddSpan,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Selection {
    chosen: HashSet<Id>,
    /// Where a span starts.
    anchor: Option<Id>,
    cursor: Cursor,
}

/// Where the keys go on from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Cursor {
    #[default]
    Nowhere,
    On(Id),
    /// Its download has left the list, and this many stand before the gap.
    Gap(usize),
}

impl Cursor {
    fn id(self) -> Option<Id> {
        match self {
            Self::On(id) => Some(id),
            Self::Nowhere | Self::Gap(_) => None,
        }
    }
}

impl Selection {
    pub(crate) fn has(&self, id: Id) -> bool {
        self.chosen.contains(&id)
    }

    pub(crate) fn len(&self) -> usize {
        self.chosen.len()
    }

    pub(crate) fn cursor(&self) -> Option<Id> {
        self.cursor.id()
    }

    /// The chosen one that an act for a single one is about, and the panel shows: the last that was
    /// touched, or the first when that is not chosen any more.
    pub(crate) fn one(&self, shown: &[Id]) -> Option<Id> {
        if self.chosen.is_empty() {
            return None;
        }
        let chosen = |id: &Id| self.has(*id);
        self.cursor()
            .filter(chosen)
            .or_else(|| shown.iter().copied().find(chosen))
    }

    /// The chosen ones in the order of the list.
    pub(crate) fn in_order(&self, shown: &[Id]) -> Vec<Id> {
        shown.iter().copied().filter(|id| self.has(*id)).collect()
    }

    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn only(&mut self, id: Id) {
        self.chosen.clear();
        self.chosen.insert(id);
        self.anchor = Some(id);
        self.cursor = Cursor::On(id);
    }

    pub(crate) fn all(&mut self, shown: &[Id]) {
        self.chosen = shown.iter().copied().collect();
        self.anchor = shown.first().copied();
        if self.cursor().is_none() {
            self.cursor = self.anchor.map_or(Cursor::Nowhere, Cursor::On);
        }
    }

    pub(crate) fn press(&mut self, id: Id, reach: Reach, shown: &[Id]) {
        match reach {
            Reach::Only => self.only(id),
            Reach::Toggle => {
                if !self.chosen.remove(&id) {
                    self.chosen.insert(id);
                }
                self.anchor = Some(id);
                self.cursor = Cursor::On(id);
            }
            Reach::Span | Reach::AddSpan => {
                let place = |id: Id| shown.iter().position(|other| *other == id);
                let (Some(from), Some(to)) = (self.anchor.and_then(place), place(id)) else {
                    return self.only(id);
                };
                if reach == Reach::Span {
                    self.chosen.clear();
                }
                let span = shown.get(from.min(to)..=from.max(to)).unwrap_or_default();
                self.chosen.extend(span);
                self.cursor = Cursor::On(id);
            }
        }
    }

    /// Goes `by` lines on from the cursor, and says where it is then.
    pub(crate) fn step(&mut self, by: isize, extend: bool, shown: &[Id]) -> Option<Id> {
        let last = shown.len().checked_sub(1)?;
        let at = |cursor: Id| shown.iter().position(|id| *id == cursor);
        let to = match self.cursor {
            // Behind the gap stands what took the place, and is the first on the way down.
            Cursor::Gap(before) if by > 0 => before.saturating_add_signed(by - 1),
            Cursor::Gap(before) => before.saturating_add_signed(by),
            _ => match self.cursor().and_then(at) {
                Some(now) => now.saturating_add_signed(by),
                None if by < 0 => last,
                None => 0,
            },
        };
        let id = *shown.get(to.min(last))?;
        let reach = if extend { Reach::Span } else { Reach::Only };
        self.press(id, reach, shown);
        Some(id)
    }

    /// Forgets what does not stay in the list. Nothing takes its place that the person did not
    /// choose, but the arrow keys go on from the gap. `before` is the list as it was, and `shown` as
    /// it is.
    pub(crate) fn keep(&mut self, before: &[Id], shown: &[Id], stays: impl Fn(Id) -> bool) {
        self.chosen.retain(|id| stays(*id));
        self.anchor = self.anchor.filter(|id| stays(*id));
        let was = match self.cursor {
            Cursor::On(id) if !stays(id) => before.iter().position(|other| *other == id),
            Cursor::Gap(at) => Some(at),
            Cursor::On(_) | Cursor::Nowhere => return,
        };
        let next = was.and_then(|was| before.iter().skip(was).find(|id| stays(**id)));
        let at = next.and_then(|next| shown.iter().position(|id| id == next));
        self.cursor = Cursor::Gap(at.unwrap_or(shown.len()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHOWN: [Id; 6] = [10, 20, 30, 40, 50, 60];

    fn after(steps: &[(Id, Reach)]) -> (Vec<Id>, Option<Id>) {
        let mut selection = Selection::default();
        for (id, reach) in steps {
            selection.press(*id, *reach, &SHOWN);
        }
        (selection.in_order(&SHOWN), selection.cursor())
    }

    #[test]
    fn presses_choose_as_they_do_in_every_list() {
        use Reach::{AddSpan, Only, Span, Toggle};
        for (presses, chosen) in [
            (&[(20, Only), (40, Only)][..], &[40][..]),
            (&[(20, Only), (40, Toggle)], &[20, 40]),
            (&[(20, Only), (20, Toggle)], &[]),
            (&[(20, Only), (40, Span)], &[20, 30, 40]),
            // The other end moves, and the span turns around where it started.
            (&[(40, Only), (60, Span), (20, Span)], &[20, 30, 40]),
            (&[(10, Only), (40, Toggle), (50, AddSpan)], &[10, 40, 50]),
            (&[(50, Span)], &[50]),
        ] {
            let last = presses.last().map(|(id, _)| *id);
            assert_eq!(after(presses), (chosen.to_vec(), last), "{presses:?}");
        }
    }

    #[test]
    fn keys_go_through_the_list_and_stop_at_its_ends() {
        let mut selection = Selection::default();
        for (by, extend, at, chosen) in [
            (1, false, 10, 1),
            (-1, false, 10, 1),
            (2, false, 30, 1),
            (1, true, 40, 2),
            (isize::MAX, true, 60, 4),
            (isize::MIN, false, 10, 1),
        ] {
            assert_eq!(selection.step(by, extend, &SHOWN), Some(at));
            assert_eq!(selection.len(), chosen);
        }
        let mut other = Selection::default();
        assert_eq!(other.step(-1, false, &SHOWN), Some(60));
        assert_eq!(other.step(1, false, &[]), None);
    }

    /// The list is `shown` now.
    fn keep(selection: &mut Selection, before: &[Id], shown: &[Id]) {
        selection.keep(before, shown, |id| shown.contains(&id));
    }

    #[test]
    fn the_keys_go_on_from_the_gap_of_one_that_is_gone() {
        for (gone, down, up) in [
            (&[30][..], 40, 20),
            (&[30, 40], 50, 20),
            (&[30, 20, 10], 40, 40),
            (&[30, 40, 50, 60], 20, 20),
        ] {
            let mut selection = Selection::default();
            selection.only(30);
            let mut before = SHOWN.to_vec();
            // One after the other, as they come.
            for id in gone {
                let shown: Vec<Id> = before.iter().copied().filter(|own| own != id).collect();
                keep(&mut selection, &before, &shown);
                before = shown;
            }
            assert_eq!((selection.cursor(), selection.len()), (None, 0));
            let mut other = selection.clone();
            assert_eq!(selection.step(1, false, &before), Some(down), "{gone:?}");
            assert_eq!(other.step(-1, false, &before), Some(up), "{gone:?}");
        }
        let mut selection = Selection::default();
        selection.only(30);
        keep(&mut selection, &[30], &[]);
        assert_eq!(selection.step(1, false, &[]), None);
    }

    /// Several are chosen, and the last that was touched is gone, or chosen no more.
    #[test]
    fn an_act_for_one_is_never_for_one_that_is_not_chosen() {
        let mut selection = Selection::default();
        assert_eq!(selection.one(&SHOWN), None);
        selection.only(20);
        selection.press(50, Reach::Toggle, &SHOWN);
        assert_eq!(selection.one(&SHOWN), Some(50));
        let mut toggled = selection.clone();
        toggled.press(50, Reach::Toggle, &SHOWN);
        assert_eq!(
            (toggled.cursor(), toggled.one(&SHOWN)),
            (Some(50), Some(20))
        );
        keep(&mut selection, &SHOWN, &[10, 20, 30]);
        assert_eq!(selection.one(&[10, 20, 30]), Some(20));
    }

    /// Whatever happens, nothing is chosen that nobody can see.
    #[test]
    fn nothing_hidden_is_ever_chosen() {
        let mut selection = Selection::default();
        selection.all(&SHOWN);
        keep(&mut selection, &SHOWN, &[20, 60]);
        assert_eq!(selection.in_order(&SHOWN), [20, 60]);
        keep(&mut selection, &[20, 60], &SHOWN);
        assert_eq!(selection.len(), 2);
    }
}

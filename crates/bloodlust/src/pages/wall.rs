//! Downloads as a wall of cells, with a new row for each of its parts, such as a day.

use crate::app::{Page, State};
use crate::figures;
use crate::pages::hunt::Style;
use crate::pages::{crypt, grid};

/// The joint between two cells.
pub(super) const GAP: f32 = 8.0;

/// The least width of a cell, and its height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Size {
    pub(super) least: f32,
    pub(super) high: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Wall {
    /// The first of each part.
    starts: Vec<usize>,
    many: usize,
    columns: usize,
    cell: (f32, f32),
}

impl Wall {
    fn new(starts: Vec<usize>, many: usize, room: f32, size: Size) -> Self {
        let room = room.max(size.least);
        let mut columns = 1_u16;
        while f32::from(columns + 1).mul_add(size.least + GAP, -GAP) <= room && columns < 64 {
            columns += 1;
        }
        let joints = f32::from(columns - 1) * GAP;
        // A little less than the whole room, so that rounding never costs a column.
        let wide = ((room - joints) / f32::from(columns) * 4.0).floor() / 4.0;
        Self {
            starts,
            many,
            columns: usize::from(columns),
            cell: (wide, size.high),
        }
    }

    pub(super) fn cell(&self) -> (f32, f32) {
        self.cell
    }

    /// Where each day starts, and how many it has.
    pub(super) fn days(&self) -> impl Iterator<Item = (usize, usize)> {
        let ends = self.starts.iter().skip(1).copied().chain([self.many]);
        self.starts
            .iter()
            .copied()
            .zip(ends)
            .map(|(start, end)| (start, end - start))
    }

    pub(super) fn first(&self, day: usize) -> usize {
        self.starts.get(day).copied().unwrap_or(self.many)
    }

    /// How far it is from `at` to the niche below or above it. In a shorter row that is its last
    /// one, and at the end of the wall it is no step at all.
    pub(super) fn step(&self, at: usize, down: bool) -> isize {
        let day = self.starts.partition_point(|start| *start <= at).max(1) - 1;
        let (from, end) = (self.first(day), self.first(day + 1));
        let column = (at - from) % self.columns;
        let row = at - column;
        let target = if down {
            let next = row + self.columns;
            let next = if next < end { next } else { end };
            let last = self.end_of_row(next);
            (next + column).min(last)
        } else if row > from {
            at - self.columns
        } else if from > 0 {
            let before = self.first(day - 1);
            let short = (from - 1 - before) / self.columns * self.columns;
            (before + short + column).min(from - 1)
        } else {
            at
        };
        isize::try_from(target).unwrap_or(isize::MAX) - isize::try_from(at).unwrap_or(isize::MAX)
    }

    /// The last one in the row that begins at `row`, or the last of all.
    fn end_of_row(&self, row: usize) -> usize {
        let day = self.starts.partition_point(|start| *start <= row);
        (row + self.columns).min(self.first(day)).max(1) - 1
    }
}

impl State {
    /// The cells of the page that is shown, or `None` when it has a list with rows.
    pub(super) fn wall(&self) -> Option<Wall> {
        let many = self.list.shown().len();
        match self.page {
            Page::Crypt => {
                let days = self.list.days(figures::day_of);
                let starts = days.into_iter().map(|(at, _)| at).collect();
                Some(Wall::new(starts, many, self.room.get(), crypt::NICHE))
            }
            Page::Hunt if self.style() == Style::Grid => {
                Some(Wall::new(vec![0], many, self.room.get(), grid::CELL))
            }
            _ => None,
        }
    }

    /// How far a step up or down goes in the list: in a wall to the cell above or below.
    pub(crate) fn step_of(&self, by: isize) -> isize {
        let Some(wall) = self.wall().filter(|_| by.abs() == 1) else {
            return by;
        };
        let cursor = self.selection.cursor();
        let mut shown = self.list.shown().iter();
        let at = cursor.and_then(|cursor| shown.position(|id| *id == cursor));
        at.map_or(by, |at| wall.step(at, by > 0))
    }

    /// Whether there is something at the left and the right.
    pub(crate) fn has_beside(&self) -> bool {
        self.wall().is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::{GAP, Size, Wall};

    const LEAST: f32 = 272.0;
    const CELL: Size = Size {
        least: LEAST,
        high: 92.0,
    };

    /// The rows as they are seen: each holds the places of its niches.
    fn rows(wall: &Wall) -> Vec<Vec<usize>> {
        wall.days()
            .flat_map(|(start, many)| {
                let all: Vec<usize> = (start..start + many).collect();
                let rows = all.chunks(wall.columns).map(<[usize]>::to_vec);
                rows.collect::<Vec<_>>()
            })
            .collect()
    }

    #[test]
    fn a_step_goes_where_the_eye_expects_it() {
        for columns in [1_u16, 2, 3, 5] {
            let room = f32::from(columns) * (LEAST + GAP);
            for starts in [vec![0], vec![0, 1], vec![0, 4, 5, 11], vec![0, 7, 14]] {
                let wall = Wall::new(starts, 17, room, CELL);
                assert_eq!(wall.columns, usize::from(columns));
                let rows = rows(&wall);
                for (nth, row) in rows.iter().enumerate() {
                    for (column, at) in row.iter().enumerate() {
                        for (down, other) in [
                            (true, rows.get(nth + 1)),
                            (false, nth.checked_sub(1).and_then(|nth| rows.get(nth))),
                        ] {
                            let expected = other.map_or_else(
                                || if down { *row.last().unwrap() } else { *at },
                                |other| other[column.min(other.len() - 1)],
                            );
                            let found = at.checked_add_signed(wall.step(*at, down)).unwrap();
                            assert_eq!(found, expected, "{wall:?} from {at}, down: {down}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_niches_fill_the_wall_at_every_width() {
        let mut room = 200.0;
        while room < 4000.0 {
            let wall = Wall::new(vec![0], 1, room, CELL);
            let columns = u16::try_from(wall.columns).unwrap();
            let used = f32::from(columns).mul_add(wall.cell.0 + GAP, -GAP);
            let free = room.max(LEAST) - used;
            assert!(
                (0.0..=f32::from(columns) * 0.25).contains(&free),
                "{room}: {free}"
            );
            assert!(wall.cell.0 >= LEAST, "{room}");
            // There is no room for one more.
            assert!(used + GAP + LEAST > room, "{room}");
            room += 0.7;
        }
    }
}

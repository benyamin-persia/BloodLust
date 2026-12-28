//! Which downloads a page shows, and in which order.
//!
//! The list keeps a few facts about every download, so that one change costs a search and a move
//! and not a walk through all of them. Only another question sorts everything again.

pub(crate) mod select;

use std::cmp::Ordering;
use std::collections::HashMap;

use bloodlust_link::protocol::{Download, Id, Status};

/// The parts that the downloads fall into. Everyone is in exactly one of them, besides `All`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum Filter {
    #[default]
    All,
    Running,
    Waiting,
    Paused,
    Finished,
    Failed,
}

/// Whether there is a share of it to show. Of one that runs the size may not be known yet.
pub(crate) fn is_measured(download: &Download) -> bool {
    download.size.is_some() || Filter::of(download.status) != Filter::Running
}

impl Filter {
    pub(crate) const ALL: [Self; 6] = [
        Self::All,
        Self::Running,
        Self::Waiting,
        Self::Paused,
        Self::Finished,
        Self::Failed,
    ];

    pub(crate) fn of(status: Status) -> Self {
        match status {
            Status::Preparing | Status::Running | Status::Finishing => Self::Running,
            Status::Waiting | Status::Retrying => Self::Waiting,
            Status::Resting | Status::Paused => Self::Paused,
            Status::Finished => Self::Finished,
            Status::Failed => Self::Failed,
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Running => "Running",
            Self::Waiting => "Waiting",
            Self::Paused => "Paused",
            Self::Finished => "Finished",
            Self::Failed => "Failed",
        }
    }
}

/// How many downloads there are of each part. `All` is the sum of the others.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Counts([usize; 6]);

impl Counts {
    pub(crate) fn of(&self, filter: Filter) -> usize {
        self.0.get(filter as usize).copied().unwrap_or_default()
    }

    /// Those that are not over yet and would run by themselves.
    pub(crate) fn left(&self) -> usize {
        self.of(Filter::Running) + self.of(Filter::Waiting)
    }

    fn note(&mut self, filter: Filter, by: isize) {
        for part in [Filter::All, filter] {
            if let Some(count) = self.0.get_mut(part as usize) {
                *count = count.saturating_add_signed(by);
            }
        }
    }

    fn add(&mut self, other: &Self) {
        for (one, other) in self.0.iter_mut().zip(other.0) {
            *one += other;
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum Sort {
    /// The order of starting, which a person can change by dragging.
    #[default]
    Order,
    Name,
    Size,
    Status,
    Added,
    Finished,
}

impl Sort {
    pub(crate) const ALL: [Self; 6] = [
        Self::Order,
        Self::Name,
        Self::Size,
        Self::Status,
        Self::Added,
        Self::Finished,
    ];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Order => "Start order",
            Self::Name => "Name",
            Self::Size => "Size",
            Self::Status => "Status",
            Self::Added => "Added",
            Self::Finished => "Finished",
        }
    }

    /// What people look for first: the newest and the largest, but names from A.
    pub(crate) fn starts_down(self) -> bool {
        matches!(self, Self::Size | Self::Added | Self::Finished)
    }
}

/// What a page asks of the list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Query {
    pub(crate) filter: Filter,
    /// Only this category.
    pub(crate) category: Option<Id>,
    pub(crate) queue: Option<Id>,
    /// Words that all have to be in the name or the address.
    pub(crate) search: String,
    pub(crate) sort: Sort,
    pub(crate) down: bool,
}

/// What the list knows of one download.
#[derive(Clone, Debug)]
struct Row {
    /// Name and address in small letters.
    text: Box<str>,
    /// Bytes of `text` that are the name.
    name: usize,
    filter: Filter,
    category: Option<Id>,
    queue: Option<Id>,
    /// 0 while it is not known.
    size: u64,
    added: i64,
    finished: i64,
    /// Its place in the order of starting.
    place: u32,
}

impl Row {
    fn new(download: &Download, place: u32) -> Self {
        let mut text = download.name.to_lowercase();
        let name = text.len();
        text.push('\n');
        text.push_str(&download.url.to_lowercase());
        Self {
            text: text.into_boxed_str(),
            name,
            filter: Filter::of(download.status),
            category: download.category,
            queue: download.queue,
            size: download.size.unwrap_or_default(),
            added: download.added,
            finished: download.finished,
            place,
        }
    }

    fn name(&self) -> &str {
        self.text.get(..self.name).unwrap_or_default()
    }
}

/// Where a download stands. No two are alike, because the last part names it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    Figure(i64, u32, Id),
    Name(Vec<u8>, Id),
}

#[derive(Debug, Default)]
pub(crate) struct List {
    rows: HashMap<Id, Row>,
    /// The place of the next one that is new. It stands behind all others.
    next: u32,
    query: Query,
    /// The words of the search, in small letters.
    words: Vec<String>,
    shown: Vec<Id>,
    categories: HashMap<Option<Id>, Counts>,
    queues: HashMap<Option<Id>, Counts>,
}

impl List {
    pub(crate) fn shown(&self) -> &[Id] {
        &self.shown
    }

    /// Whether this one is among those that are shown.
    pub(crate) fn shows(&self, id: Id) -> bool {
        self.rows.get(&id).is_some_and(|row| self.matches(row))
    }

    /// Whether they stand in the order of starting. Only there is a place to put something.
    pub(crate) fn is_in_order(&self) -> bool {
        self.query.sort == Sort::Order && !self.query.down
    }

    /// How many there are of each part, in the category that is asked for.
    pub(crate) fn counts(&self) -> Counts {
        match self.query.category {
            Some(_) => self.in_category(self.query.category),
            None => self.total(),
        }
    }

    pub(crate) fn total(&self) -> Counts {
        let mut all = Counts::default();
        self.categories.values().for_each(|part| all.add(part));
        all
    }

    pub(crate) fn in_category(&self, category: Option<Id>) -> Counts {
        self.categories.get(&category).copied().unwrap_or_default()
    }

    pub(crate) fn in_queue(&self, queue: Id) -> Counts {
        self.queues.get(&Some(queue)).copied().unwrap_or_default()
    }

    /// Asks something else. The same question again costs nothing.
    pub(crate) fn ask(&mut self, query: &Query) {
        if self.query != *query {
            self.query.clone_from(query);
            self.words = query
                .search
                .split_whitespace()
                .map(str::to_lowercase)
                .collect();
            self.rebuild();
        }
    }

    /// Takes in downloads that are new or changed.
    pub(crate) fn put<'a>(&mut self, changed: impl ExactSizeIterator<Item = &'a Download>) {
        // From here on one sort is quicker than all the moves.
        let many = changed.len() > 64 + self.shown.len() / 64;
        for download in changed {
            let place = self.rows.get(&download.id).map(|row| row.place);
            let place = place.unwrap_or_else(|| {
                self.next += 1;
                self.next
            });
            let row = Row::new(download, place);
            self.take(download.id, !many);
            self.count(&row, 1);
            let stands = !many && self.matches(&row);
            let key = stands.then(|| self.key(download.id, &row));
            self.rows.insert(download.id, row);
            let place = key.map(|key| self.search(&key).unwrap_or_else(|place| place));
            if let Some(place) = place {
                self.shown.insert(place, download.id);
            }
        }
        if many {
            self.rebuild();
        }
    }

    pub(crate) fn remove(&mut self, gone: &[Id]) {
        if gone.len() > 64 + self.shown.len() / 64 {
            for id in gone {
                self.take(*id, false);
            }
            self.rebuild();
            return;
        }
        for id in gone {
            self.take(*id, true);
        }
    }

    /// Another order of starting. It names every download there is.
    pub(crate) fn order(&mut self, order: &[Id]) {
        self.next = 0;
        for id in order {
            if let Some(row) = self.rows.get_mut(id) {
                self.next += 1;
                row.place = self.next;
            }
        }
        if matches!(self.query.sort, Sort::Order | Sort::Status) {
            self.rebuild();
        }
    }

    /// Takes a download out. `find` takes it off what is shown too.
    fn take(&mut self, id: Id, find: bool) {
        let Some(row) = self.rows.get(&id) else {
            return;
        };
        // The search looks at the row, so it goes only afterwards.
        let place = (find && self.matches(row))
            .then(|| self.search(&self.key(id, row)).ok())
            .flatten();
        if let Some(row) = self.rows.remove(&id) {
            self.count(&row, -1);
        }
        if let Some(place) = place {
            self.shown.remove(place);
        }
    }

    fn count(&mut self, row: &Row, by: isize) {
        let category = self.categories.entry(row.category).or_default();
        category.note(row.filter, by);
        self.queues
            .entry(row.queue)
            .or_default()
            .note(row.filter, by);
    }

    fn matches(&self, row: &Row) -> bool {
        let query = &self.query;
        (query.filter == Filter::All || query.filter == row.filter)
            && query
                .category
                .is_none_or(|category| Some(category) == row.category)
            && query.queue.is_none_or(|queue| row.queue == Some(queue))
            && self.words.iter().all(|word| row.text.contains(&**word))
    }

    fn key(&self, id: Id, row: &Row) -> Key {
        match self.query.sort {
            Sort::Name => Key::Name(natural(row.name()), id),
            Sort::Order => Key::Figure(0, row.place, id),
            Sort::Status => Key::Figure(row.filter as i64, row.place, id),
            Sort::Size => Key::Figure(i64::try_from(row.size).unwrap_or(i64::MAX), 0, id),
            Sort::Added => Key::Figure(row.added, 0, id),
            Sort::Finished => Key::Figure(row.finished, 0, id),
        }
    }

    fn search(&self, key: &Key) -> Result<usize, usize> {
        self.shown.binary_search_by(|id| {
            let other = self.rows.get(id).map(|row| self.key(*id, row));
            let order = other
                .as_ref()
                .map_or(Ordering::Less, |other| other.cmp(key));
            if self.query.down {
                order.reverse()
            } else {
                order
            }
        })
    }

    fn rebuild(&mut self) {
        let mut keyed: Vec<(Key, Id)> = self
            .rows
            .iter()
            .filter(|(_, row)| self.matches(row))
            .map(|(id, row)| (self.key(*id, row), *id))
            .collect();
        keyed.sort_unstable();
        if self.query.down {
            keyed.reverse();
        }
        self.shown.clear();
        self.shown.extend(keyed.into_iter().map(|(_, id)| id));
    }

    /// The places in `shown` where another day begins, when it is sorted by the end. `day` is asked
    /// a few times for each day and not for each download.
    pub(crate) fn days(&self, day: impl Fn(i64) -> i64) -> Vec<(usize, i64)> {
        let at = |id: &Id| self.rows.get(id).map_or(0, |row| row.finished);
        let mut days = Vec::new();
        let mut from = 0;
        while let Some(rest) = self.shown.get(from..).filter(|rest| !rest.is_empty()) {
            let first = rest.first().map_or(0, at);
            let this = day(first);
            days.push((from, first));
            from += rest.partition_point(|id| day(at(id)) == this).max(1);
        }
        days
    }
}

/// Bytes that sort the way people do: `part 2` before `part 10`.
fn natural(name: &str) -> Vec<u8> {
    let mut key = Vec::with_capacity(name.len() + 8);
    let mut rest = name.as_bytes();
    while let Some((&first, after)) = rest.split_first() {
        if !first.is_ascii_digit() {
            key.push(first);
            rest = after;
            continue;
        }
        let end = rest.iter().position(|byte| !byte.is_ascii_digit());
        let (digits, after) = rest.split_at(end.unwrap_or(rest.len()));
        let zeros = digits.iter().take_while(|digit| **digit == b'0').count();
        let digits = digits.get(zeros..).unwrap_or_default();
        // The longer of two numbers is the larger one.
        key.push(b'0');
        key.push(u8::try_from(digits.len()).unwrap_or(u8::MAX));
        key.extend_from_slice(digits);
        rest = after;
    }
    key
}

#[cfg(test)]
mod tests;

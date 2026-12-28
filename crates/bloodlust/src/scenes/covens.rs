//! The queues, in every state.

use bloodlust_link::protocol::{After, Download, Event, Queue, Schedule, Status};

use super::{MB, download, hunt, settings};
use crate::app::{Menu, Page, State};
use crate::dialogs::Ask;

fn queue(id: u64, name: &str) -> Queue {
    Queue {
        id,
        name: name.to_owned(),
        at_once: 2,
        schedule: Schedule {
            on: false,
            days: [true; 7],
            from: 23 * 60,
            until: Some(7 * 60),
        },
        ..Queue::default()
    }
}

/// Puts these downloads into the first queue.
fn fill(state: &mut State, ids: &[u64]) {
    let changed = ids
        .iter()
        .filter_map(|id| state.core.downloads.get(id))
        .map(|old| Download {
            queue: Some(1),
            ..(**old).clone()
        })
        .collect();
    state.apply(Event::Downloads {
        changed,
        gone: Vec::new(),
    });
}

pub(super) fn usual(state: &mut State) {
    hunt(state);
    let night = Queue {
        running: true,
        schedule: Schedule {
            on: true,
            days: [true, true, true, true, true, false, false],
            from: 21 * 60,
            until: Some(6 * 60 + 30),
        },
        limit: 20 * MB,
        stop_when_empty: true,
        after: After::Sleep,
        ..queue(1, "Night")
    };
    let all = vec![night, queue(2, "Lectures"), queue(3, "Weekend")];
    state.apply(Event::Queues(all));
    fill(state, &[2, 3, 4, 5, 7, 8]);
    state.go(Page::Covens);
}

pub(super) fn none(state: &mut State) {
    state.apply(Event::Settings(settings()));
    state.go(Page::Covens);
}

/// A queue that nobody has put anything into.
pub(super) fn idle(state: &mut State) {
    usual(state);
    state.apply(Event::Queues(vec![queue(2, "Lectures")]));
}

/// Where there is one column, its rules are a part of their own.
pub(super) fn rules(state: &mut State) {
    usual(state);
    state.covens.show_rules();
}

pub(super) fn wrong(state: &mut State) {
    rules(state);
    state.covens.write(["", "fast", "dusk", "25"]);
}

fn renamed(state: &mut State, name: &str) {
    rules(state);
    let mut all = state.core.queues.to_vec();
    for queue in &mut all {
        queue.name = format!("{name} {}", queue.id);
    }
    state.apply(Event::Queues(all));
}

pub(super) fn long(state: &mut State) {
    renamed(
        state,
        "Everything from the archive of the old house, for the nights in which nobody else is up",
    );
}

pub(super) fn rtl(state: &mut State) {
    renamed(state, "الليل الطويل في القلعة");
}

pub(super) fn many(state: &mut State) {
    usual(state);
    let mut all = state.core.queues.to_vec();
    all.extend((4..40).map(|id| queue(id, &format!("Shelf {id}"))));
    state.apply(Event::Queues(all));
    let changed = (10..4_000).map(|id| {
        let name = format!("plate-{id:04}-of-the-atlas-of-bats.tif");
        Download {
            queue: Some(1),
            ..download(id, &name, 5, Status::Waiting, id * MB, 0)
        }
    });
    state.apply(Event::Downloads {
        changed: changed.collect(),
        gone: Vec::new(),
    });
}

pub(super) fn remove(state: &mut State) {
    usual(state);
    state.ask = Some(Ask::RemoveQueue(1));
}

pub(super) fn after(state: &mut State) {
    rules(state);
    state.menu = Some(Menu::QueueAfter);
}

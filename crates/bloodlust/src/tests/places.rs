//! What comes and goes takes no place from what stays. The toolkit knows children without a key by
//! their number alone: with one more before them each becomes the one behind it, and what stays
//! fades away here and in again there.

use std::collections::HashSet;

use bloodlust_link::protocol::{Download, Event, Id, Status};
use rune::ElementInfo;

use super::familiar::familiar_with;
use super::hands::Hands;
use super::{FRAME, nothing_runs};
use crate::app::{Page, State};
use crate::list::Filter;
use crate::scenes;

const LARGE: (f32, f32) = (1600.0, 1000.0);
const NARROW: (f32, f32) = (480.0, 640.0);
/// What is out of sight is simply gone, and nobody would hear of it.
const TALL: (f32, f32) = (1600.0, 1600.0);

type Change = (&'static str, (f32, f32), fn(&mut State));
type Press = (&'static str, fn(&mut State), &'static str);

/// As if this were what is there now.
fn turns_into(state: &mut State, scene: &str) {
    (scenes::named(scene).1)(state);
}

fn all_are_gone(state: &mut State) {
    let gone = state.core.downloads.keys().copied().collect();
    let changed = Vec::new();
    state.apply(Event::Downloads { changed, gone });
}

/// What each of them changes comes or goes before something that stays.
const CHANGES: &[Change] = &[
    ("hunt-alone", LARGE, nothing_runs),
    ("hunt-alone", LARGE, all_are_gone),
    ("hunt-empty", LARGE, |state| turns_into(state, "hunt-alone")),
    ("hunt", LARGE, |state| state.filter(Filter::Paused)),
    ("hunt", LARGE, |state| state.selection.clear()),
    ("hunt", LARGE, |state| state.selection.only(4)),
    ("hunt", LARGE, |state| state.go(Page::Crypt)),
    ("hunt", NARROW, |state| state.dead = turned("dead").dead),
    ("grid", LARGE, |state| state.selection.clear()),
    ("table", LARGE, |state| state.selection.clear()),
    ("table", LARGE, |state| {
        state.change(|settings| settings.look.columns.retain(|own| own != "status"));
    }),
    ("table", LARGE, |state| {
        state.change(|settings| settings.look.detail = false);
    }),
    ("hunt", LARGE, |state| {
        let own = Download {
            size: None,
            ..(*state.core.downloads[&1]).clone()
        };
        let (changed, gone) = (vec![own], Vec::new());
        state.apply(Event::Downloads { changed, gone });
    }),
    ("offer-empty", LARGE, |state| turns_into(state, "offer")),
    ("offer", LARGE, |state| turns_into(state, "offer-many")),
    ("offer", LARGE, has_a_twin),
    ("offer", NARROW, has_a_twin),
    ("offer", LARGE, |state| looks_again(state, true)),
    ("offer-many", LARGE, |state| looks_again(state, false)),
    ("offer-many", LARGE, |state| turns_into(state, "offer")),
    ("offer-many", LARGE, |state| {
        let mut draft = (*state.core.draft.clone().unwrap()).clone();
        for item in &mut draft.items {
            item.variants = vec!["1080p".to_owned(), "720p".to_owned()];
        }
        state.apply(Event::Draft(Some(draft)));
    }),
    ("remove-files", LARGE, |state| {
        // The rest of them are fewer than are named.
        let (changed, gone) = (Vec::new(), vec![1, 5, 6, 7, 8, 9]);
        state.apply(Event::Downloads { changed, gone });
    }),
    ("crypt", LARGE, all_are_gone),
    ("crypt", LARGE, |state| state.selection.clear()),
    ("covens", LARGE, nothing_runs),
    ("covens-wrong", TALL, |state| state.covens.write([""; 4])),
    ("sanctum-network", LARGE, |state| {
        turns_into(state, "sanctum");
    }),
    ("details", LARGE, nothing_runs),
    ("details", LARGE, |state| {
        let mut detail = (*state.core.detail.clone().unwrap()).clone();
        assert!(detail.log.pop().is_some() && !detail.log.is_empty());
        state.apply(Event::Detail(detail));
    }),
];

/// The same by a press on this, after a change.
const PRESSES: [Press; 3] = [
    ("offer", |_| {}, "offer/more"),
    // Something is said below what opens.
    (
        "edit",
        |state| becomes(state, 5, Status::Running),
        "edit/more",
    ),
    ("covens-rules", |_| {}, "covens/clock"),
];

fn becomes(state: &mut State, id: Id, status: Status) {
    let own = Download {
        status,
        ..(*state.core.downloads[&id]).clone()
    };
    let (changed, gone) = (vec![own], Vec::new());
    state.apply(Event::Downloads { changed, gone });
}

fn turned(scene: &str) -> State {
    let mut state = State::new();
    turns_into(&mut state, scene);
    state
}

fn has_a_twin(state: &mut State) {
    let mut draft = (*state.core.draft.clone().unwrap()).clone();
    draft.items[0].twin = Some(1);
    state.apply(Event::Draft(Some(draft)));
}

/// The server is asked about all links, or has said what it knows of them.
fn looks_again(state: &mut State, looks: bool) {
    let mut draft = (*state.core.draft.clone().unwrap()).clone();
    for item in &mut draft.items {
        item.looking = looks;
    }
    state.apply(Event::Draft(Some(draft)));
}

/// The path of the next one above that has a key.
fn whose(path: &str) -> &str {
    let (mut whose, _) = path.rsplit_once('/').unwrap_or_default();
    while let Some((up, last)) = whose.rsplit_once('/')
        && last
            .strip_prefix('#')
            .is_some_and(|nth| nth.parse::<usize>().is_ok())
    {
        whose = up;
    }
    whose
}

/// What it is for a person, and whose it is.
fn what(el: &ElementInfo) -> Option<(String, String)> {
    let own = el.key.as_ref().or(el.text.as_ref()).or(el.label.as_ref());
    let own = own.filter(|own| !own.is_empty())?;
    Some((whose(&el.path).to_owned(), own.clone()))
}

fn lie_on_each_other(a: [f32; 4], b: [f32; 4]) -> bool {
    let both = |at: usize| (a[at] + a[at + 2]).min(b[at] + b[at + 2]) - a[at].max(b[at]);
    both(0) > 2.0 && both(1) > 2.0
}

/// Words that fade away under others that have come to their place.
fn through(hands: &Hands) -> Vec<(String, String)> {
    let mut all = hands.0.elements();
    all.retain(|el| el.text.as_ref().is_some_and(|text| !text.is_empty()));
    let (goes, stays): (Vec<_>, Vec<_>) = all.iter().partition(|el| el.exiting);
    let mut found = Vec::new();
    for old in goes {
        // Dialogs and menus lie over what is below them.
        let near = |new: &&ElementInfo| {
            old.path.starts_with(&new.path) || whose(&old.path) == whose(&new.path)
        };
        let new = stays
            .iter()
            .copied()
            .filter(near)
            .find(|new| lie_on_each_other(old.rect, new.rect));
        let words = |el: &ElementInfo| el.text.clone().unwrap_or_default();
        found.extend(new.map(|new| (words(old), words(new))));
    }
    found
}

/// Everything that fades away while it is there as well.
fn twice(hands: &Hands) -> Vec<(String, String)> {
    let all = hands.0.elements();
    let (goes, stays): (Vec<_>, Vec<_>) = all.iter().partition(|el| el.exiting);
    let stays: HashSet<_> = stays.into_iter().filter_map(what).collect();
    let goes = goes.into_iter().filter_map(what);
    goes.filter(|own| stays.contains(own)).collect()
}

/// What is wrong in this frame, the first of it.
fn told(hands: &Hands, what: &str) -> Option<String> {
    let all = [twice(hands), through(hands)].concat();
    let some: Vec<_> = all.iter().take(3).collect();
    (!all.is_empty()).then(|| format!("{what}, {}: {some:#?}", all.len()))
}

#[test]
fn what_stays_does_not_fade_away_and_in_again() {
    let mut wrong = Vec::new();
    for (nth, (scene, size, change)) in CHANGES.iter().enumerate() {
        let mut hands = Hands::on(scene, *size);
        hands.0.update(|state, tx| {
            change(state);
            tx.animated();
        });
        hands.0.frame(FRAME);
        wrong.extend(told(&hands, &format!("{nth}, {scene}")));
    }
    for (scene, before, key) in PRESSES {
        let mut hands = Hands::on(scene, LARGE);
        hands.0.update(|state, _| before(state));
        hands.pass();
        let [x, y] = hands.at(key);
        hands.0.pointer_move(x, y);
        hands.0.pointer_down(x, y);
        hands.0.frame(FRAME);
        hands.0.pointer_up(x, y);
        hands.0.frame(FRAME);
        wrong.extend(told(&hands, key));
    }
    let mut hands = familiar_with("hunt-alone");
    hands.0.update(|state, tx| {
        nothing_runs(state);
        tx.animated();
    });
    hands.0.frame(FRAME);
    wrong.extend(told(&hands, "familiar"));
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

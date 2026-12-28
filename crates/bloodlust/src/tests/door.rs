//! Links that come from outside, and what the window says about them.

use std::sync::Arc;

use bloodlust_host::door::Knock;
use bloodlust_link::protocol::{Draft, Event, Msg, NoticeAction, Offer, Start, Tone, Via};

use super::hands::Hands;
use crate::args::Add;
use crate::dialogs::Ask;
use crate::start::Purpose;

const LARGE: (f32, f32) = (1600.0, 1000.0);

fn poll(hands: &mut Hands, now: f64) {
    hands.0.update(|state, tx| {
        state.poll_at(now, tx);
    });
    hands.pass();
}

/// What the core gets to hear of these links.
fn offered(hands: &mut Hands, knock: Knock) -> Offer {
    hands.0.update(|state, _| state.knock(knock));
    poll(hands, 0.0);
    match &*hands.sent() {
        [Msg::Offer(offer)] => offer.clone(),
        other => panic!("{other:?}"),
    }
}

/// Whether a notice says this.
fn tells(hands: &Hands, words: &str) -> bool {
    let all = hands.0.elements();
    all.iter()
        .any(|el| el.text.as_deref().is_some_and(|text| text.contains(words)))
}

/// `bloodlust --quiet --queue <queue> https://a.example.org/x`, where nothing runs yet.
fn first_start(queue: &str) -> Knock {
    let offer = Offer {
        text: "https://a.example.org/x".to_owned(),
        quiet: true,
        start: Start::Now,
        via: Via::Command,
        ..Offer::default()
    };
    let purpose = Purpose {
        folders: Err(String::new()),
        add: Some(Add {
            offer,
            queue: Some(queue.to_owned()),
        }),
        background: false,
        desktop: false,
    };
    purpose.knock().unwrap()
}

#[test]
fn nothing_starts_outside_of_the_queue_it_was_meant_for() {
    let mut hands = Hands::on("hunt", LARGE);
    let name = hands.0.state.core.queues[0].name.clone();
    let id = hands.0.state.core.queues[0].id;
    let offer = offered(&mut hands, first_start(&name.to_uppercase()));
    assert_eq!((offer.queue, offer.quiet), (Some(id), true));
    assert!(!tells(&hands, "There is no queue"));

    let offer = offered(&mut hands, first_start("Nihgt"));
    // So the core opens the question about it, and there it is said until there is a queue.
    assert_eq!((offer.queue, offer.quiet), (None, false));
    let told = "There is no queue called Nihgt.";
    let mut draft = Draft {
        text: offer.text,
        ..Draft::default()
    };
    for (queue, says) in [(None, true), (Some(id), false)] {
        draft.queue = queue;
        let draft = Some(draft.clone());
        hands.0.update(|state, _| {
            state.apply(Event::Draft(draft));
        });
        hands.pass();
        assert_eq!(tells(&hands, told), says);
    }
    draft.queue = None;
    for draft in [None, Some(draft)] {
        hands.0.update(|state, _| {
            state.apply(Event::Draft(draft));
        });
        hands.pass();
        assert!(!tells(&hands, told));
    }
}

/// Nobody reads what lies in the dark under a dialog.
#[test]
fn a_notice_waits_until_the_dialog_over_it_is_closed() {
    let mut hands = Hands::on("hunt", LARGE);
    hands.0.update(|state, _| {
        state.tell(Tone::Info, "Stay", "");
        state.ask = Some(Ask::Quit(None));
    });
    poll(&mut hands, 0.0);
    poll(&mut hands, 1000.0);
    hands.0.update(|state, _| state.ask = None);
    poll(&mut hands, 1000.1);
    assert!(tells(&hands, "Stay"));
    poll(&mut hands, 1002.0);
    assert!(tells(&hands, "Stay"));
    poll(&mut hands, 1010.0);
    assert!(!tells(&hands, "Stay"));
}

/// Whether a browser may add something without a question is for the person to say.
#[test]
fn a_browser_is_quiet_only_when_the_settings_allow_it() {
    for (allowed, wanted) in [(false, true), (true, false)] {
        let mut hands = Hands::on("hunt", LARGE);
        hands.0.update(|state, _| {
            let settings = state.core.settings.as_mut().unwrap();
            Arc::make_mut(settings).browser.quiet = allowed;
        });
        let offer = Offer {
            quiet: wanted,
            ..Offer::default()
        };
        let knock = Knock::Offer {
            offer,
            queue: None,
            browser: true,
        };
        assert_eq!(offered(&mut hands, knock).quiet, allowed);
    }
}

/// Two windows look at one state, and the clock of each begins as it opens.
#[test]
fn a_notice_stays_its_time_whichever_window_looks() {
    let mut hands = Hands::on("hunt", LARGE);
    hands.0.update(|state, tx| {
        state.tell(Tone::Info, "Stay", "");
        state.poll(0.1, tx);
        state.poll(4000.0, tx);
    });
    hands.pass();
    assert!(tells(&hands, "Stay"));
}

/// The core takes back only what was removed last.
#[test]
fn only_the_last_removal_can_be_taken_back() {
    let mut hands = Hands::on("hunt", LARGE);
    let removed = |what: &str| bloodlust_link::protocol::Notice {
        message: format!("{what} was removed."),
        action: NoticeAction::UndoRemove,
        ..Default::default()
    };
    hands.0.update(|state, _| {
        state.toasts.add(removed("One"));
        state.toasts.add(removed("Two"));
    });
    hands.pass();
    assert!(tells(&hands, "Two was removed.") && !tells(&hands, "One was removed."));
}

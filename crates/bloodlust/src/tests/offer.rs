//! What is written in the dialog for new links, and cannot be.

use bloodlust_link::protocol::{DraftEdit, Event, Msg, Start};
use rune::{Key, Mods};

use super::hands::Hands;

const LARGE: (f32, f32) = (1600.0, 1000.0);

/// The dialog with one link, and the rarer things in it.
fn hands() -> Hands {
    let mut hands = Hands::on("offer", LARGE);
    hands.press("offer/more");
    hands.sent();
    hands
}

/// What was sent about this, without what each letter says on the way.
fn last(hands: &mut Hands) -> Option<Msg> {
    hands.sent().pop()
}

fn is_red(hands: &Hands, name: &str) -> bool {
    let all = hands.0.accessibility_tree().nodes;
    let own = all.iter().find(|(_, el)| el.label() == Some(name));
    own.unwrap().1.invalid().is_some()
}

#[test]
fn a_checksum_that_cannot_be_read_stops_the_offer() {
    let mut hands = hands();
    hands.write("offer/checksum", "ab12");
    assert!(is_red(&hands, "Checksum"));
    // The core would refuse it with a notice for each letter.
    assert_eq!(hands.sent(), []);
    assert!(!hands.0.state.can_accept());
    hands.press("offer/now");
    hands.press("offer/later");
    hands.0.update(|state, _| state.accept(Start::Now));
    assert_eq!(hands.sent(), []);
    // It is said where the eye is.
    let told = "Not an MD5, SHA-1, SHA-256 or SHA-512 checksum.";
    let all = hands.0.elements();
    assert!(all.iter().any(|el| el.text.as_deref() == Some(told)));

    let whole = format!("sha256:{}", "Ab".repeat(32));
    hands.0.update(|state, _| {
        state.form.as_mut().unwrap().checksum = rune::TextEdit::new(whole.clone());
        state.checksum_typed();
    });
    hands.pass();
    assert!(!is_red(&hands, "Checksum"));
    let edit = DraftEdit::Checksum(whole);
    assert_eq!(last(&mut hands), Some(Msg::EditDraft(edit)));
    hands.press("offer/now");
    let start = Start::Now;
    assert_eq!(last(&mut hands), Some(Msg::AcceptDraft { start }));

    hands.write("offer/checksum", "x");
    hands.key(Key::Backspace, Mods::NONE);
    let none = DraftEdit::Checksum(String::new());
    assert_eq!(last(&mut hands), Some(Msg::EditDraft(none)));
}

#[test]
fn a_limit_that_cannot_be_read_stops_the_offer() {
    let mut hands = hands();
    hands.write("offer/limit", "2 MB/s");
    let edit = DraftEdit::Limit(2_000_000);
    assert_eq!(last(&mut hands), Some(Msg::EditDraft(edit)));
    assert!(!is_red(&hands, "Speed limit") && hands.0.state.can_accept());
    hands.write("offer/limit", "fast");
    assert!(is_red(&hands, "Speed limit"));
    hands.sent();
    hands.press("offer/now");
    hands.0.update(|state, _| state.accept(Start::Now));
    assert_eq!(hands.sent(), []);
    // What is wrong stays in sight.
    hands.press("offer/more");
    assert!(hands.has("offer/limit"));
}

/// The field for a checksum is only there for a single link.
#[test]
fn nobody_is_stopped_by_a_field_that_is_not_there() {
    let mut hands = Hands::on("offer-many", LARGE);
    hands.0.update(|state, _| {
        state.form.as_mut().unwrap().checksum = rune::TextEdit::new("ab12");
    });
    hands.pass();
    assert!(hands.0.state.can_accept());
}

/// The core left some out and says so. What it took can be had all the same.
#[test]
fn a_word_about_some_links_is_no_fault_of_the_others() {
    let mut hands = Hands::on("offer-many", LARGE);
    hands.0.update(|state, _| {
        let mut draft = (**state.core.draft.as_ref().unwrap()).clone();
        draft.problem = "500 links were left out.".to_owned();
        state.apply(Event::Draft(Some(draft)));
    });
    hands.pass();
    let all = hands.0.elements();
    let told = |el: &rune::ElementInfo| el.text.as_deref() == Some("500 links were left out.");
    assert!(all.iter().any(told));
    assert!(!is_red(&hands, "Links, one per line") && hands.0.state.can_accept());
}

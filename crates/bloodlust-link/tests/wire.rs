//! Both sides of the line read the same words.
//!
//! `core/fixtures` holds one message a line. The core's tests read the same files, so a field
//! that is renamed on one side alone fails on the other.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test stops where it is"
)]

use std::collections::BTreeSet;
use std::fmt::Debug;

use bloodlust_link::protocol::{Event, Msg};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

const MESSAGES: &str = include_str!("../../../core/fixtures/messages.jsonl");
const EVENTS: &str = include_str!("../../../core/fixtures/events.jsonl");

/// Reads every line, writes it again and expects the same bytes. Gives back the words of
/// all variants and all plain values it saw.
fn round_trip<T: DeserializeOwned + Serialize + Debug + PartialEq>(
    lines: &str,
) -> BTreeSet<String> {
    let mut words = BTreeSet::new();
    for (at, line) in lines.lines().enumerate() {
        let read: T = serde_json::from_str(line)
            .unwrap_or_else(|error| panic!("line {}: {error}\n{line}", at + 1));
        assert_eq!(
            serde_json::to_string(&read).unwrap(),
            line,
            "line {}",
            at + 1
        );
        match serde_json::from_str(line).unwrap() {
            Value::String(word) => words.insert(word),
            Value::Object(object) => {
                let (word, value) = object.iter().next().unwrap();
                // Some hold words of their own, right inside or in a field.
                let nested = ["call", "reply", "change"]
                    .iter()
                    .find_map(|field| value.get(field))
                    .unwrap_or(value);
                match nested {
                    Value::String(inner) => words.insert(format!("{word}.{inner}")),
                    Value::Object(inner) => {
                        let inner = inner.keys().next().map_or("", String::as_str);
                        words.insert(format!("{word}.{inner}"))
                    }
                    _ => false,
                };
                words.insert(word.clone())
            }
            other => panic!("line {} is no message: {other}", at + 1),
        };
    }
    words
}

/// The words serde would accept, taken from its own complaint about one it does not know.
fn variants<T: DeserializeOwned + Debug>(json: &str) -> BTreeSet<String> {
    let error = serde_json::from_str::<T>(json).unwrap_err().to_string();
    let (_, list) = error.split_once("expected one of ").expect(&error);
    list.split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

fn missing(all: &BTreeSet<String>, seen: &BTreeSet<String>, prefix: &str) -> Vec<String> {
    all.iter()
        .map(|word| format!("{prefix}{word}"))
        .filter(|word| !seen.contains(word))
        .collect()
}

/// `nested` names messages that hold words of their own, with a line that has a wrong one.
fn covers<T: DeserializeOwned + Serialize + Debug + PartialEq>(
    lines: &str,
    nested: &[(&str, &str)],
) {
    let seen = round_trip::<T>(lines);
    let mut gaps = missing(&variants::<T>("\"?\""), &seen, "");
    for (word, wrong) in nested {
        gaps.extend(missing(&variants::<T>(wrong), &seen, &format!("{word}.")));
    }
    assert_eq!(gaps, [""; 0]);
}

#[test]
fn messages_read_the_same_on_both_sides() {
    covers::<Msg>(
        MESSAGES,
        &[
            ("host", r#"{"host":{"id":1,"reply":"?"}}"#),
            ("vein", r#"{"vein":"?"}"#),
            ("editDraft", r#"{"editDraft":"?"}"#),
            ("editDownload", r#"{"editDownload":{"id":1,"change":"?"}}"#),
        ],
    );
}

#[test]
fn events_read_the_same_on_both_sides() {
    covers::<Event>(
        EVENTS,
        &[
            ("host", r#"{"host":{"id":1,"call":"?"}}"#),
            ("vein", r#"{"vein":"?"}"#),
            ("omen", r#"{"omen":"?"}"#),
        ],
    );
}

/// Settings from before there was an own pointer, or from another program at the door.
#[test]
fn the_own_pointer_is_on_where_nothing_is_said_about_it() {
    const OWN: &str = r#","ownPointer":true"#;
    let line = MESSAGES.lines().find(|line| line.contains(OWN)).unwrap();
    let own_pointer = |now: &str| match serde_json::from_str(&line.replacen(OWN, now, 1)).unwrap() {
        Msg::SetSettings(settings) => settings.look.own_pointer,
        other => panic!("{other:?}"),
    };
    assert!(own_pointer(""));
    assert!(!own_pointer(r#","ownPointer":false"#));
}

/// A window that is one step behind the core still reads the rest of the section.
#[test]
fn a_field_from_the_future_is_ignored() {
    let line = EVENTS
        .lines()
        .find(|line| line.starts_with(r#"{"pulse":{"#))
        .unwrap();
    let newer = line.replacen("{\"pulse\":{", "{\"pulse\":{\"new\":[1],", 1);
    let read = |line: &str| serde_json::from_str::<Event>(line).unwrap();
    assert_eq!(read(&newer), read(line));
}

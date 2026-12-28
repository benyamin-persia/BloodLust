//! What belongs to others in this program, and the licences that they give it under.

use bloodlust_art::widgets::{Dialog, below, words};
use bloodlust_art::{Look, space, type_};
use rune::{El, Tx};

use super::close;
use crate::app::State;

/// The same text that lies beside the program.
const NOTICES: &str = include_str!("../../../../THIRD_PARTY_NOTICES.md");
/// What stands around a licence there.
const FENCE: &str = "```";

#[derive(Debug, PartialEq, Eq)]
enum Part {
    Heading(String),
    Prose(String),
    /// Word for word and line for line.
    Licence(String),
}

pub(super) fn dialog(look: &Look) -> El {
    let theme = &look.theme;
    let parts = parts(NOTICES).into_iter().enumerate().map(|(nth, part)| {
        let part = match part {
            Part::Heading(text) => words(text, type_::NAME, theme.title),
            Part::Prose(text) | Part::Licence(text) => words(text, type_::SECOND, theme.ink_soft),
        };
        part.key(format!("licences/{nth}")).selectable(true)
    });
    Dialog::new(look, "licences", "Licences")
        .wide()
        .body(below(space::GAP).children(parts))
        .el(|state: &mut State, _: &mut Tx| close(state))
}

/// What the notices say, without the marks of Markdown.
fn parts(notices: &str) -> Vec<Part> {
    let mut all = Vec::new();
    // Every second piece is between two fences.
    for (nth, piece) in notices.split(FENCE).enumerate() {
        let licence = nth % 2 == 1;
        let piece = if licence {
            piece.split_once('\n').map_or(piece, |(_, text)| text)
        } else {
            piece
        };
        for part in piece.split("\n\n").map(|part| part.trim_matches('\n')) {
            all.push(match part.strip_prefix('#') {
                _ if part.trim().is_empty() => continue,
                _ if licence => Part::Licence(part.to_owned()),
                Some(name) => Part::Heading(name.trim_start_matches('#').trim().to_owned()),
                None => Part::Prose(prose(part)),
            });
        }
    }
    all
}

/// Lines are as long as there is room, but every point of a list begins one.
fn prose(part: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    for line in part.lines() {
        let line = without_marks(line);
        match lines.last_mut() {
            Some(last) if !line.trim_start().starts_with("- ") => {
                last.push(' ');
                last.push_str(line.trim_start());
            }
            _ => lines.push(line),
        }
    }
    without_links(&lines.join("\n"))
}

fn without_marks(line: &str) -> String {
    let line = line.replace("**", "").replace('`', "");
    match line.split_once("<http") {
        Some((before, address)) => format!("{before}http{}", address.replacen('>', "", 1)),
        None => line,
    }
}

/// A link is its words.
fn without_links(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, link)) = rest.split_once('[') {
        plain.push_str(before);
        let whole = link.split_once("](").and_then(|(words, after)| {
            let (_, after) = after.split_once(')')?;
            Some((words, after))
        });
        if let Some((words, after)) = whole {
            plain.push_str(words);
            rest = after;
        } else {
            plain.push('[');
            rest = link;
        }
    }
    plain + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_marks_of_markdown_are_left_out() {
        let text = "## Core\n\nUnder [the\nlicence](LICENSE), by `cargo`.\n\n\
            - **one** 1.0, <https://example.org/one>\n  - MIT, text [1](#text-1)\n  - (c) A\n    and B\n\n\
            ```text\nCopyright [yyyy] <name>\n  **as is**\n```\n";
        let expected = [
            Part::Heading("Core".to_owned()),
            Part::Prose("Under the licence, by cargo.".to_owned()),
            Part::Prose(
                "- one 1.0, https://example.org/one\n  - MIT, text 1\n  - (c) A and B".to_owned(),
            ),
            Part::Licence("Copyright [yyyy] <name>\n  **as is**".to_owned()),
        ];
        assert_eq!(parts(text), expected);
    }

    #[test]
    fn no_mark_is_left_in_our_own_words() {
        let all = parts(NOTICES);
        assert!(all.iter().any(|part| matches!(part, Part::Licence(_))));
        for part in all {
            let (Part::Heading(text) | Part::Prose(text)) = part else {
                continue;
            };
            for mark in ["](", "`", "**", "<http"] {
                assert!(!text.contains(mark), "{text}");
            }
        }
    }
}

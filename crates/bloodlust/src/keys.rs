//! Every shortcut there is. The window acts by this table, and the help sheet and the tooltips are
//! written from it, so that none of them can say something else.

use rune::{Key, KeyEvent};

use crate::app::Page;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Command {
    Add,
    Search,
    Go(Page),
    PauseAll,
    ResumeAll,
    /// The speed limit, on or off.
    Limit,
    SelectAll,
    /// Pause what runs, start what does not.
    Toggle,
    /// The file when it is finished, the details otherwise.
    Open,
    Reveal,
    CopyLinks,
    Edit,
    Remove,
    RemoveFiles,
    UndoRemove,
    /// The places in the order of starting.
    Earlier,
    Later,
    /// Lines up or down in the list, and whether what lies between is chosen too.
    Step(isize, bool),
    /// The same to the side, where things stand beside each other.
    Beside(isize, bool),
    Details,
    Larger,
    Smaller,
    UsualSize,
    /// The small window over all others, there or not.
    Familiar,
    Help,
    CloseWindow,
    Quit,
    /// What is on top goes: a menu, the selection.
    Close,
}

impl Command {
    /// Whether it is about the downloads that are shown.
    pub(crate) fn is_of_list(self) -> bool {
        let own = SHORTCUTS.iter().find(|own| own.command == self);
        own.is_some_and(|own| own.group == Group::List)
    }
}

/// Lines that the keys for a page go.
const PAGE: isize = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cap {
    Letter(char),
    Function(u8),
    Space,
    Enter,
    Delete,
    Escape,
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    Home,
    End,
}

/// One way to press something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Chord {
    cmd: bool,
    shift: bool,
    alt: bool,
    cap: Cap,
}

const fn bare(cap: Cap) -> Chord {
    Chord {
        cmd: false,
        shift: false,
        alt: false,
        cap,
    }
}

const fn cmd(cap: Cap) -> Chord {
    Chord {
        cmd: true,
        ..bare(cap)
    }
}

const fn letter(letter: char) -> Chord {
    cmd(Cap::Letter(letter))
}

const fn shift(chord: Chord) -> Chord {
    Chord {
        shift: true,
        ..chord
    }
}

const fn alt(cap: Cap) -> Chord {
    Chord {
        alt: true,
        ..bare(cap)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Group {
    Everywhere,
    List,
    Window,
}

pub(crate) struct Shortcut {
    pub(crate) group: Group,
    pub(crate) chord: Chord,
    pub(crate) command: Command,
    /// What the help sheet says. Empty for a second way to do the same.
    pub(crate) does: &'static str,
}

const fn key(group: Group, chord: Chord, command: Command, does: &'static str) -> Shortcut {
    Shortcut {
        group,
        chord,
        command,
        does,
    }
}

#[rustfmt::skip]
pub(crate) const SHORTCUTS: &[Shortcut] = &[
    key(Group::Everywhere, letter('n'), Command::Add, "Add links"),
    key(Group::Everywhere, letter('f'), Command::Search, "Search"),
    key(Group::Everywhere, letter('p'), Command::PauseAll, "Pause all"),
    key(Group::Everywhere, letter('r'), Command::ResumeAll, "Resume all"),
    key(Group::Everywhere, letter('l'), Command::Limit, "Speed limit on or off"),
    key(Group::Everywhere, letter('1'), Command::Go(Page::Hunt), "Downloads"),
    key(Group::Everywhere, letter('2'), Command::Go(Page::Crypt), "Finished"),
    key(Group::Everywhere, letter('3'), Command::Go(Page::Covens), "Queues"),
    key(Group::Everywhere, letter(','), Command::Go(Page::Sanctum), "Settings"),
    key(Group::Everywhere, letter('4'), Command::Go(Page::Sanctum), ""),
    key(Group::List, bare(Cap::Space), Command::Toggle, "Pause or resume"),
    key(Group::List, bare(Cap::Enter), Command::Open, "Open the file, or show details"),
    key(Group::List, cmd(Cap::Enter), Command::Reveal, "Show in folder"),
    key(Group::List, bare(Cap::Delete), Command::Remove, "Remove from the list"),
    key(Group::List, shift(bare(Cap::Delete)), Command::RemoveFiles, "Remove with its file"),
    key(Group::List, letter('z'), Command::UndoRemove, "Undo the last removal"),
    key(Group::List, bare(Cap::Function(2)), Command::Edit, "Rename and edit"),
    key(Group::List, letter('c'), Command::CopyLinks, "Copy links"),
    key(Group::List, letter('a'), Command::SelectAll, "Select all"),
    key(Group::List, letter('i'), Command::Details, "Details on or off"),
    key(Group::List, alt(Cap::Up), Command::Earlier, "Start earlier"),
    key(Group::List, alt(Cap::Down), Command::Later, "Start later"),
    key(Group::List, bare(Cap::Up), Command::Step(-1, false), "Go up"),
    key(Group::List, bare(Cap::Down), Command::Step(1, false), "Go down"),
    key(Group::List, shift(bare(Cap::Up)), Command::Step(-1, true), "Select upwards"),
    key(Group::List, shift(bare(Cap::Down)), Command::Step(1, true), "Select downwards"),
    key(Group::List, bare(Cap::Left), Command::Beside(-1, false), "Go left"),
    key(Group::List, bare(Cap::Right), Command::Beside(1, false), "Go right"),
    key(Group::List, shift(bare(Cap::Left)), Command::Beside(-1, true), "Select to the left"),
    key(Group::List, shift(bare(Cap::Right)), Command::Beside(1, true), "Select to the right"),
    key(Group::List, bare(Cap::Home), Command::Step(isize::MIN, false), "Go to the first"),
    key(Group::List, bare(Cap::End), Command::Step(isize::MAX, false), "Go to the last"),
    key(Group::List, shift(bare(Cap::Home)), Command::Step(isize::MIN, true), ""),
    key(Group::List, shift(bare(Cap::End)), Command::Step(isize::MAX, true), ""),
    key(Group::List, bare(Cap::PageUp), Command::Step(-PAGE, false), ""),
    key(Group::List, bare(Cap::PageDown), Command::Step(PAGE, false), ""),
    key(Group::List, shift(bare(Cap::PageUp)), Command::Step(-PAGE, true), ""),
    key(Group::List, shift(bare(Cap::PageDown)), Command::Step(PAGE, true), ""),
    key(Group::Window, bare(Cap::Function(1)), Command::Help, "Shortcuts"),
    key(Group::Window, letter('+'), Command::Larger, "Larger"),
    key(Group::Window, letter('='), Command::Larger, ""),
    key(Group::Window, letter('-'), Command::Smaller, "Smaller"),
    key(Group::Window, letter('0'), Command::UsualSize, "Default size"),
    key(Group::Window, shift(letter('m')), Command::Familiar, "Small window on or off"),
    key(Group::Window, letter('w'), Command::CloseWindow, "Close the window"),
    key(Group::Window, letter('q'), Command::Quit, "Quit"),
    key(Group::Window, bare(Cap::Escape), Command::Close, "Close what is open"),
];

impl Chord {
    fn is(self, event: &KeyEvent) -> bool {
        let mods = event.mods;
        // Plus is typed with Shift on many keyboards.
        let shift = mods.shift == self.shift || self.cap == Cap::Letter('+');
        shift && mods.cmd == self.cmd && mods.alt == self.alt && self.cap.is(event)
    }

    /// What stands on the caps, as the controls want it: `Ctrl Shift M`.
    pub(crate) fn caps(self) -> String {
        let mac = cfg!(target_os = "macos");
        let held = [
            (self.cmd, "Ctrl", "⌘"),
            (self.alt, "Alt", "⌥"),
            (self.shift, "Shift", "⇧"),
        ];
        let mut caps: String = held
            .into_iter()
            .filter(|(held, ..)| *held)
            .flat_map(|(_, name, sign)| [if mac { sign } else { name }, " "])
            .collect();
        caps.push_str(&self.cap.name());
        caps
    }
}

impl Cap {
    fn is(self, event: &KeyEvent) -> bool {
        let key = match self {
            Self::Letter(letter) => return event.is_command(letter),
            Self::Space => return matches!(&event.key, Key::Text(text) if text == " "),
            // A small Mac keyboard has only the one that deletes backwards.
            Self::Delete if cfg!(target_os = "macos") && event.key == Key::Backspace => {
                return true;
            }
            Self::Function(number) => Key::Function(number),
            Self::Enter => Key::Enter,
            Self::Delete => Key::Delete,
            Self::Escape => Key::Escape,
            Self::Up => Key::Up,
            Self::Down => Key::Down,
            Self::Left => Key::Left,
            Self::Right => Key::Right,
            Self::PageUp => Key::PageUp,
            Self::PageDown => Key::PageDown,
            Self::Home => Key::Home,
            Self::End => Key::End,
        };
        event.key == key
    }

    fn name(self) -> String {
        let name = match self {
            Self::Letter(letter) => return letter.to_uppercase().to_string(),
            Self::Function(number) => return format!("F{number}"),
            Self::Space => "Space",
            Self::Enter => "Enter",
            Self::Delete => "Delete",
            Self::Escape => "Esc",
            Self::Up => "↑",
            Self::Down => "↓",
            Self::Left => "←",
            Self::Right => "→",
            Self::PageUp => "PgUp",
            Self::PageDown => "PgDn",
            Self::Home => "Home",
            Self::End => "End",
        };
        name.to_owned()
    }
}

fn find(event: &KeyEvent) -> Option<&'static Shortcut> {
    SHORTCUTS.iter().find(|shortcut| shortcut.chord.is(event))
}

/// What a key means before anything that has the focus gets it. `typing` when that is a field,
/// which keeps its own keys.
pub(crate) fn first(event: &KeyEvent, typing: bool) -> Option<Command> {
    let shortcut = find(event)?;
    let held = shortcut.chord.cmd || matches!(shortcut.chord.cap, Cap::Function(_));
    let of_list = shortcut.group == Group::List;
    (held && !(typing && of_list)).then_some(shortcut.command)
}

/// What a key means that nothing else wanted.
pub(crate) fn last(event: &KeyEvent) -> Option<Command> {
    find(event).map(|shortcut| shortcut.command)
}

/// The caps of the first way to press something, for a tooltip or a menu.
pub(crate) fn caps(command: Command) -> String {
    let shortcut = SHORTCUTS
        .iter()
        .find(|shortcut| shortcut.command == command);
    shortcut.map_or_else(Default::default, |shortcut| shortcut.chord.caps())
}

#[cfg(test)]
mod tests {
    use rune::Mods;

    use super::*;

    fn event(chord: Chord) -> KeyEvent {
        let key = match chord.cap {
            Cap::Letter(letter) => Key::Command(letter),
            Cap::Function(number) => Key::Function(number),
            Cap::Space => Key::Text(" ".to_owned()),
            Cap::Enter => Key::Enter,
            Cap::Delete => Key::Delete,
            Cap::Escape => Key::Escape,
            Cap::Up => Key::Up,
            Cap::Down => Key::Down,
            Cap::Left => Key::Left,
            Cap::Right => Key::Right,
            Cap::PageUp => Key::PageUp,
            Cap::PageDown => Key::PageDown,
            Cap::Home => Key::Home,
            Cap::End => Key::End,
        };
        let mods = Mods {
            cmd: chord.cmd,
            shift: chord.shift,
            alt: chord.alt,
            ..Mods::NONE
        };
        KeyEvent { key, mods }
    }

    #[test]
    fn every_shortcut_does_what_the_table_says() {
        for shortcut in SHORTCUTS {
            let does = last(&event(shortcut.chord));
            assert_eq!(does, Some(shortcut.command), "{:?}", shortcut.chord);
        }
    }

    #[test]
    fn every_command_is_explained_once() {
        for shortcut in SHORTCUTS {
            let said = SHORTCUTS
                .iter()
                .filter(|other| other.command == shortcut.command && !other.does.is_empty())
                .count();
            // The far steps are told by the near ones.
            let far = matches!(shortcut.command, Command::Step(by, _) if by.abs_diff(0) > 1);
            assert!(said == 1 || far && said == 0, "{:?}", shortcut.command);
        }
    }

    /// Whoever writes a name must be able to write a space, delete a letter and copy a word.
    #[test]
    fn a_field_keeps_the_keys_it_needs() {
        for sign in ['a', 'c', 'v', 'x', 'z'] {
            assert_eq!(first(&event(letter(sign)), true), None, "{sign}");
        }
        for cap in [Cap::Space, Cap::Enter, Cap::Delete, Cap::Up, Cap::Home] {
            for typing in [false, true] {
                assert_eq!(first(&event(bare(cap)), typing), None, "{cap:?}");
            }
        }
        assert_eq!(first(&event(letter('n')), true), Some(Command::Add));
        assert_eq!(first(&event(letter('a')), false), Some(Command::SelectAll));
    }

    #[test]
    fn letters_alone_do_nothing() {
        for sign in "abcfilnpqrw+-0123,".chars() {
            let key = Key::Text(sign.to_string());
            let mods = Mods::NONE;
            assert_eq!(last(&KeyEvent { key, mods }), None, "{sign}");
        }
    }
}

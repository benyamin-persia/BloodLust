//! The list as a table, for whoever has hundreds of downloads. A person chooses its columns.

use std::rc::Rc;

use bloodlust_art::widgets::{self, Line, Menu, Place, beside, chosen_line, line, passed, uncut};
use bloodlust_art::{Blade, Look, blade, sign, space, type_};
use bloodlust_link::protocol::{Download, Id};
use rune::{Align, Cx, El, PointerPress, Tx};

use super::blades::{answers, sign_of, state_of};
use super::one_list;
use crate::app::{self, State};
use crate::drag::{self, Way};
use crate::figures;
use crate::list::{Sort, is_measured};
use crate::moves::Move;
use crate::words::status;

const HIGH: f32 = 32.0;
const SIGN: f32 = 16.0;
/// The blade in a line has no hilt.
const STEEL: f32 = 14.0;
/// What the name has at least. Before it has less, the last columns go.
const NAME: f32 = 168.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Column {
    Name,
    Status,
    Progress,
    Size,
    Speed,
    Left,
    Added,
    Finished,
    Queue,
}

struct Head {
    column: Column,
    /// How the settings call it.
    key: &'static str,
    words: &'static str,
    wide: f32,
    sort: Option<Sort>,
}

const fn head(
    column: Column,
    key: &'static str,
    words: &'static str,
    wide: f32,
    sort: Option<Sort>,
) -> Head {
    Head {
        column,
        key,
        words,
        wide,
        sort,
    }
}

const HEADS: [Head; 9] = [
    head(Column::Name, "name", "Name", NAME, Some(Sort::Name)),
    head(
        Column::Status,
        "status",
        "Status",
        132.0,
        Some(Sort::Status),
    ),
    head(Column::Progress, "progress", "Progress", 136.0, None),
    head(Column::Size, "size", "Size", 84.0, Some(Sort::Size)),
    head(Column::Speed, "speed", "Speed", 88.0, None),
    head(Column::Left, "left", "Time left", 104.0, None),
    head(Column::Added, "added", "Added", 104.0, Some(Sort::Added)),
    head(
        Column::Finished,
        "finished",
        "Finished",
        104.0,
        Some(Sort::Finished),
    ),
    head(Column::Queue, "queue", "Queue", 104.0, None),
];

/// The columns for these names that fit into `room`, in their order. The name is always there.
fn fitting(names: &[String], room: f32) -> Vec<&'static Head> {
    let known = |name: &String| HEADS.iter().find(|head| head.key == name);
    let [first, ..] = &HEADS;
    let mut left = room - first.wide;
    let mut all = vec![first];
    for head in names.iter().filter_map(known) {
        let twice = all.iter().any(|own| own.column == head.column);
        if twice {
            continue;
        }
        left -= head.wide + space::GAP;
        if left < 0.0 {
            break;
        }
        all.push(head);
    }
    all
}

pub(super) fn list(state: &State, look: &Look, cx: &Cx<State>) -> El {
    let now = cx.unix_ms();
    let names = state.setting(|settings| settings.look.columns.clone());
    let room = state.room.get() - 2.0 * space::GAP;
    let heads: Rc<[_]> = fitting(&names.unwrap_or_default(), room).into();
    let dated = |head: &&Head| matches!(head.column, Column::Added | Column::Finished);
    if heads.iter().any(dated) {
        cx.wake_at_unix(figures::next_day(now));
    }
    let ids: Rc<[Id]> = state.list.shown().into();
    let (keys, own) = (Rc::clone(&ids), Rc::clone(&heads));
    let rows = rune::col()
        .w_full()
        .role("listbox")
        .label("Downloads")
        .growth(look.motion.rows())
        .virtual_rows(
            ids.len(),
            HIGH,
            move |_: &State, at| {
                let id = keys.get(at);
                id.map_or_else(String::new, |id| format!("row/{id}")).into()
            },
            move |state: &State, at| {
                let download = ids.get(at).and_then(|id| state.core.downloads.get(id));
                download.map_or_else(rune::el, |download| row(state, download, &own, now))
            },
        );
    let rows = rune::col().w_full().child(rows);
    rune::col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(top(state, look, &heads))
        .child(one_list(state, look, "hunt/table", rows))
}

/// The names of the columns. A press sorts by one, and a right press chooses which there are.
fn top(state: &State, look: &Look, heads: &[&'static Head]) -> El {
    let cells = heads.iter().map(|head| {
        let sort = head.sort;
        let sorted = sort.filter(|sort| *sort == state.query.sort);
        let cell = widgets::column(
            look,
            &format!("ledger/{}", head.key),
            widgets::Column {
                words: head.words,
                sorted: sorted.map(|_| !state.query.down),
                at_end: at_end(head.column),
            },
        );
        let cell = match sort {
            Some(sort) => cell.on_press(move |state: &mut State| state.sort(sort)),
            None => cell,
        };
        placed(cell, head)
    });
    let menu = match state.menu {
        Some(app::Menu::Columns(at)) => Some(which(state, look, at)),
        _ => None,
    };
    beside(space::GAP)
        .key("ledger/head")
        .w_full()
        .h(HIGH)
        .shrink_by(0.0)
        .px(space::GAP)
        .children(cells)
        .children(menu)
        .on_secondary_press(|state: &mut State, at: PointerPress, _: &mut Tx| {
            state.menu = Some(app::Menu::Columns([at.x, at.y]));
        })
}

fn which(state: &State, look: &Look, at: [f32; 2]) -> El {
    let own = state.setting(|settings| settings.look.columns.clone());
    let own = own.unwrap_or_default();
    let on = |head: &Head| own.iter().any(|name| name == head.key);
    let lines = HEADS
        .iter()
        .skip(1)
        .map(|head| Line::new(head.words).checked(on(head)));
    Menu::new(look, "ledger/which", Place::Point(at))
        .lines([Line::head("Columns")].into_iter().chain(lines))
        .el(
            |state: &mut State, at, _: &mut Tx| {
                state.menu = None;
                if let Some(head) = HEADS.get(at) {
                    state.change(|settings| turn(&mut settings.look.columns, head.key));
                }
            },
            |state: &mut State, _: &mut Tx| state.menu = None,
        )
}

/// Takes a column away, or puts it to its usual place among the others.
fn turn(names: &mut Vec<String>, name: &str) {
    if let Some(at) = names.iter().position(|own| own == name) {
        names.remove(at);
        return;
    }
    let place = |name: &str| HEADS.iter().position(|head| head.key == name);
    let after = names.iter().position(|own| place(own) > place(name));
    names.insert(after.unwrap_or(names.len()), name.to_owned());
}

/// Figures end below each other.
fn at_end(column: Column) -> bool {
    matches!(column, Column::Size | Column::Speed | Column::Left)
}

fn placed(cell: El, head: &Head) -> El {
    if head.column == Column::Name {
        cell.grow(1.0).flex_basis(0.0).min_w(0.0)
    } else {
        cell.w(head.wide).shrink_by(0.0)
    }
}

fn row(state: &State, download: &Download, heads: &[&'static Head], now: i64) -> El {
    let look = &*state.look();
    let own = state.moves.of(download, state.units());
    let cells = heads.iter().map(|head| {
        let cell = cell(state, look, download, &own, head.column, now);
        // Another column can come before it.
        let cell = placed(cell, head).key(head.key);
        // The row says all of it.
        if head.column == Column::Name {
            cell
        } else {
            cell.a11y_hidden()
        }
    });
    let row = beside(space::GAP).w_full().h(HIGH).px(space::GAP);
    let row = chosen_line(look, row, state.selection.has(download.id)).children(cells);
    let row = answers(row, state, download, status(download));
    let row = drag::beside(row, state, look, download.id, Way::Down, HIGH);
    look.motion
        .row(passed(look, row, state.passing.has(download.id)))
}

fn cell(
    state: &State,
    look: &Look,
    download: &Download,
    own: &Move,
    column: Column,
    now: i64,
) -> El {
    let theme = &look.theme;
    let quiet = |text: &str| line(text, type_::SECOND, theme.ink_soft).help_when_truncated(text);
    let live = |text| {
        let text = uncut("", type_::SECOND, theme.ink_soft).live_text_reflow(text);
        rune::row().justify_end().child(text)
    };
    match column {
        Column::Name => {
            let name =
                line(&*download.name, type_::BODY, theme.ink).help_when_truncated(&*download.name);
            let sign = sign(sign_of(state, download), SIGN, theme.ink_soft);
            beside(space::SNUG).child(sign).child(name)
        }
        Column::Status => match &download.fault {
            Some(fault) => {
                line(&*fault.title, type_::SECOND, theme.wound).help_when_truncated(&*fault.title)
            }
            None => quiet(status(download)),
        },
        Column::Progress => progress(state, look, download, own),
        Column::Size => {
            let size = download.size.map(|size| state.units().size(size));
            quiet(&size.unwrap_or_default()).align(Align::End)
        }
        Column::Speed => live(&own.speed),
        Column::Left => live(&own.left),
        Column::Added => quiet(&figures::moment(download.added, now)),
        Column::Finished if download.finished == 0 => rune::el(),
        Column::Finished => quiet(&figures::moment(download.finished, now)),
        Column::Queue if download.queue.is_none() => rune::el(),
        Column::Queue => quiet(state.queue_name(download.queue)),
    }
}

fn progress(state: &State, look: &Look, download: &Download, own: &Move) -> El {
    /// Room for "100 %".
    const SHARE: f32 = 42.0;
    let share = uncut("", type_::SECOND, look.theme.ink).live_text_reflow(&own.percent);
    let share = rune::row()
        .w(SHARE)
        .shrink_by(0.0)
        .justify_end()
        .child(share);
    let steel = blade(
        look,
        &format!("blade/{}", download.id),
        &format!("{}: {}", download.name, status(download)),
        Blade {
            state: state_of(download.status),
            share: &own.share,
            tide: &state.moves.tide,
            measured: is_measured(download),
            chosen: state.selection.has(download.id),
            sign: None,
        },
        STEEL,
    );
    beside(space::TIGHT)
        .child(rune::el().grow(1.0).min_w(0.0).child(steel))
        .child(share)
}

#[cfg(test)]
mod tests {
    use super::{Column, HEADS, fitting, turn};

    fn names(all: &[&str]) -> Vec<String> {
        all.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn the_last_columns_go_first_when_there_is_no_room() {
        let own = names(&["name", "status", "nonsense", "size", "size", "speed"]);
        let columns = |room| -> Vec<Column> {
            let all = fitting(&own, room);
            all.iter().map(|head| head.column).collect()
        };
        assert_eq!(columns(0.0), [Column::Name]);
        assert_eq!(columns(340.0), [Column::Name, Column::Status]);
        let all = [Column::Name, Column::Status, Column::Size, Column::Speed];
        assert_eq!(columns(2_000.0), all);
    }

    #[test]
    fn a_column_goes_and_comes_back_to_its_place() {
        for head in HEADS.iter().skip(1) {
            let all: Vec<String> = HEADS.iter().map(|head| head.key.to_owned()).collect();
            let mut own = all.clone();
            turn(&mut own, head.key);
            assert!(!own.contains(&head.key.to_owned()));
            turn(&mut own, head.key);
            assert_eq!(own, all);
        }
    }
}

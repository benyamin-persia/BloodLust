//! What the person has put together: categories, and sites with rules of their own.

use bloodlust_art::widgets::{Button, below, beside, empty, line, section};
use bloodlust_art::{Look, Sign, sign, space, type_};
use bloodlust_link::protocol::{Category, Site};
use rune::El;

use crate::app::State;
use crate::dialogs::{Ask, category, site};
use crate::figures::{self, Units};
use crate::rail::sign_named;

const SIGN: f32 = 22.0;

pub(super) fn categories(state: &State, look: &Look) -> Vec<El> {
    let add = add(look, |state| {
        let new = Category {
            sign: "document".to_owned(),
            ..Category::default()
        };
        state.ask = Some(Ask::Category(Box::new(category::Draft::new(new))));
    });
    let back = Button::quiet(look, "sanctum/usual", "Restore defaults")
        .on_press(|state: &mut State| state.ask = Some(Ask::ResetCategories));
    let rows = state.core.categories.iter().map(|own| {
        let about = match (own.extensions.is_empty(), own.sites.is_empty()) {
            (false, _) => own.extensions.join(", "),
            (true, false) => own.sites.join(", "),
            (true, true) => "No rules, only by hand".to_owned(),
        };
        let (id, edit) = (own.id, own.clone());
        let row = Row {
            key: format!("category/{id}"),
            sign: sign_named(&own.sign),
            name: &own.name,
            about,
        };
        row.el(
            look,
            move |state| {
                let draft = category::Draft::new(edit.clone());
                state.ask = Some(Ask::Category(Box::new(draft)));
            },
            move |state| state.ask = Some(Ask::RemoveCategory(id)),
        )
    });
    let head = section(look, "Categories", None);
    let foot = beside(space::SNUG).pt(space::GAP).child(add).child(back);
    [head].into_iter().chain(rows).chain([foot]).collect()
}

pub(super) fn sites(state: &State, look: &Look) -> Vec<El> {
    let add = add(look, |state| {
        let draft = site::Draft::new(Site::default(), state.units());
        state.ask = Some(Ask::Site(Box::new(draft)));
    });
    let head = section(look, "Sites", None);
    if state.core.sites.is_empty() {
        let hint = "Give a site its login, its speed limit or its number of connections here.";
        let nothing = empty(look, Sign::Shield, "No site has rules yet", hint, Some(add));
        return vec![head, nothing];
    }
    let units = state.units();
    let rows = state.core.sites.iter().map(|own| {
        let (id, edit) = (own.id, own.clone());
        let row = Row {
            key: format!("site/{id}"),
            sign: Sign::Globe,
            name: &own.host,
            about: rules(own, units),
        };
        row.el(
            look,
            move |state| {
                let draft = site::Draft::new(edit.clone(), state.units());
                state.ask = Some(Ask::Site(Box::new(draft)));
            },
            move |state| state.ask = Some(Ask::RemoveSite(id)),
        )
    });
    let foot = beside(space::SNUG).pt(space::GAP).child(add);
    [head].into_iter().chain(rows).chain([foot]).collect()
}

/// What holds for a site, in a line.
fn rules(own: &Site, units: Units) -> String {
    let lanes = usize::try_from(own.connections).unwrap_or(0);
    let all = [
        (!own.user.is_empty()).then(|| format!("as {}", own.user)),
        (lanes > 0).then(|| figures::count(lanes, "connection", "connections")),
        (own.limit > 0).then(|| format!("at most {}", units.speed(own.limit))),
        (!own.user_agent.is_empty()).then(|| "own user agent".to_owned()),
    ];
    let all: Vec<String> = all.into_iter().flatten().collect();
    if all.is_empty() {
        "Default rules".to_owned()
    } else {
        all.join(", ")
    }
}

fn add(look: &Look, add: fn(&mut State)) -> El {
    Button::second(look, "sanctum/add", "Add")
        .with(Sign::Plus)
        .on_press(add)
}

struct Row<'a> {
    key: String,
    sign: Sign,
    name: &'a str,
    about: String,
}

impl Row<'_> {
    fn el(
        self,
        look: &Look,
        edit: impl Fn(&mut State) + 'static,
        remove: impl Fn(&mut State) + 'static,
    ) -> El {
        let theme = &look.theme;
        let button = |end: &str, sign, does: &str| {
            let label = format!("{does} {}", self.name);
            Button::sign(look, format!("{}/{end}", self.key), sign, label)
        };
        let edit = button("edit", Sign::Edit, "Edit").on_press(edit);
        let remove = button("remove", Sign::Trash, "Remove").on_press(remove);
        let name = line(self.name, type_::LABEL, theme.ink).help_when_truncated(self.name);
        let about =
            line(&*self.about, type_::SECOND, theme.ink_soft).help_when_truncated(&*self.about);
        let told = below(0.0).grow(1.0).min_w(0.0).child(name).child(about);
        beside(space::GAP)
            .key(self.key)
            .w_full()
            .min_h(space::HILT)
            .child(sign(self.sign, SIGN, theme.ink_soft))
            .child(told)
            .child(edit)
            .child(remove)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_site_says_what_holds_for_it() {
        let units = Units {
            decimal: true,
            bits: false,
        };
        assert_eq!(rules(&Site::default(), units), "Default rules");
        let own = Site {
            user: "lucy".to_owned(),
            connections: 1,
            limit: 1_000_000,
            ..Site::default()
        };
        let told = rules(&own, units);
        assert!(
            told.starts_with("as lucy, 1 connection, at most 1"),
            "{told}"
        );
    }
}

//! Every part of the settings.

use bloodlust_link::protocol::{Category, Event, ProxyMode, Site, Update, UpdateState};

use super::{hunt, settings};
use crate::app::{Menu, Page, State};
use crate::dialogs::{Ask, category, site};
use crate::pages::sanctum::{Choice, Part};

fn part(state: &mut State, part: Part) {
    hunt(state);
    state.page = Page::Sanctum;
    state.sanctum.part = part;
}

pub(super) fn look(state: &mut State) {
    part(state, Part::Look);
}

pub(super) fn downloads(state: &mut State) {
    part(state, Part::Downloads);
}

pub(super) fn menu(state: &mut State) {
    part(state, Part::Downloads);
    state.menu = Some(Menu::Setting(Choice::Allocate));
}

pub(super) fn network(state: &mut State) {
    part(state, Part::Network);
    let mut own = settings();
    own.network.proxy.mode = ProxyMode::Manual;
    "socks5://127.0.0.1:9050".clone_into(&mut own.network.proxy.address);
    state.apply(Event::Settings(own));
}

pub(super) fn browser(state: &mut State) {
    part(state, Part::Browser);
    let mut own = settings();
    own.browser.on = true;
    own.browser.port = 17_866;
    "midnightmidnightmidnightmidnight".clone_into(&mut own.browser.key);
    state.apply(Event::Settings(own));
}

pub(super) fn system(state: &mut State) {
    part(state, Part::System);
}

pub(super) fn categories(state: &mut State) {
    part(state, Part::Categories);
}

pub(super) fn category(state: &mut State) {
    part(state, Part::Categories);
    let own = Category {
        id: 3,
        name: "Video".to_owned(),
        sign: "film".to_owned(),
        folder: "Video".to_owned(),
        extensions: vec!["mp4".to_owned(), "mkv".to_owned(), "webm".to_owned()],
        sites: Vec::new(),
    };
    state.ask = Some(Ask::Category(Box::new(category::Draft::new(own))));
}

pub(super) fn no_sites(state: &mut State) {
    part(state, Part::Sites);
}

pub(super) fn sites(state: &mut State) {
    part(state, Part::Sites);
    let own = |id, host: &str, user: &str, connections, limit| Site {
        id,
        host: host.to_owned(),
        user: user.to_owned(),
        connections,
        limit,
        ..Site::default()
    };
    state.apply(Event::Sites(vec![
        own(1, "archive.example.org", "lucy", 2, 0),
        own(2, "*.example.net", "", 1, 4_000_000),
        own(
            3,
            "mirror.of-a-very-long-name.in-the-carpathians.example.com",
            "",
            0,
            0,
        ),
    ]));
}

pub(super) fn site(state: &mut State) {
    sites(state);
    let own = state.core.sites.first().cloned().unwrap_or_default();
    let draft = site::Draft::new(own, state.units());
    state.ask = Some(Ask::Site(Box::new(draft)));
}

pub(super) fn about(state: &mut State) {
    part(state, Part::About);
    state.apply(Event::Update(Update {
        state: UpdateState::Available,
        version: "1.1.0".to_owned(),
        notes: "Queues can follow the moon.".to_owned(),
        ..Update::default()
    }));
}

pub(super) fn licences(state: &mut State) {
    about(state);
    state.ask = Some(Ask::Licences);
}

//! What is behind a link, before anything of it is loaded: the files in a zip.

use bloodlust_art::widgets::{Button, below, beside, line, spinner};
use bloodlust_art::{Look, Sign, space, type_};
use bloodlust_host::Inside;
use bloodlust_link::protocol::{DraftItem, Header, Link, Request};
use rune::{El, ScrollSpec};

use crate::app::State;
use crate::{figures, window};

/// Rows of a zip that are seen at once.
const SEEN: usize = 6;

#[derive(Debug, Default)]
pub(crate) struct Peek {
    /// The link that it is about.
    url: String,
    found: Found,
}

#[derive(Debug, Default)]
enum Found {
    #[default]
    Looking,
    Files(Vec<Inside>),
    /// In words for a person.
    Nothing(&'static str),
}

#[cfg(any(test, feature = "snap"))]
impl Peek {
    /// A zip that somebody has looked into.
    pub(crate) fn into_zip(url: &str, files: Vec<Inside>) -> Self {
        Self {
            url: url.to_owned(),
            found: Found::Files(files),
        }
    }
}

/// Whether the name is that of a zip. Many files are one and have another ending, but there nobody
/// wants to see it.
fn is_zip(item: &DraftItem) -> bool {
    let ending = item.name.rsplit_once('.').map(|(_, ending)| ending);
    ending.is_some_and(|ending| ending.eq_ignore_ascii_case("zip"))
}

impl State {
    /// Asks as the browser has asked, when the link came from there.
    fn request_for(&self, url: &str) -> Request {
        let brought = self.brought.iter().find(|link| link.url == url);
        let mut request = brought.cloned().map_or_else(
            || Request {
                url: url.to_owned(),
                ..Request::default()
            },
            request_of,
        );
        if let Some(draft) = self.core.draft.as_ref() {
            request.user.clone_from(&draft.user);
        }
        if let Some(form) = self.form.as_ref() {
            request.password.clone_from(&form.password.text);
        }
        request
    }

    /// Looks into the zip behind this link.
    fn peek(&mut self, url: &str) {
        let request = self.request_for(url);
        let about = url.to_owned();
        self.start_peek(url);
        if let Some(bridge) = &self.bridge {
            bridge.look_inside(request, move |files| {
                window::update(move |state, _| {
                    let found = match files {
                        Some(files) if files.is_empty() => Found::Nothing("This zip is empty."),
                        Some(files) => Found::Files(files),
                        None => Found::Nothing("The server does not let us look into this zip."),
                    };
                    state.peeked(&about, found);
                });
            });
        }
    }

    fn start_peek(&mut self, url: &str) {
        self.peek = Some(Peek {
            url: url.to_owned(),
            found: Found::Looking,
        });
    }

    fn peeked(&mut self, url: &str, found: Found) {
        if let Some(own) = self.peek.as_mut().filter(|own| own.url == url) {
            own.found = found;
        }
    }
}

/// What the browser would send along for this link.
fn request_of(link: Link) -> Request {
    let is_agent = |own: &Header| own.name.eq_ignore_ascii_case("user-agent");
    let (agent, headers): (Vec<Header>, Vec<Header>) = link.headers.into_iter().partition(is_agent);
    Request {
        url: link.url,
        headers,
        user_agent: agent.into_iter().next().unwrap_or_default().value,
        referrer: link.page,
        ..Request::default()
    }
}

/// In the dialog for a single link: the way to what is behind it, and what was found.
pub(crate) fn view(state: &State, look: &Look, item: &DraftItem) -> Option<El> {
    if item.looking || !is_zip(item) {
        return None;
    }
    let peek = state.peek.as_ref().filter(|own| own.url == item.url);
    let whole = below(space::TIGHT).w_full().key("offer/peek");
    Some(match peek.map(|own| &own.found) {
        None => whole.child(way(look, item)),
        Some(Found::Looking) => whole.child(
            beside(space::SNUG)
                .h(space::LINE)
                .child(spinner(look, 14.0, look.theme.ink_soft))
                .child(line("Looking", type_::SECOND, look.theme.ink_faint)),
        ),
        Some(Found::Nothing(words)) => whole
            .child(line(*words, type_::SECOND, look.theme.ink_soft))
            .child(way(look, item)),
        Some(Found::Files(files)) => whole.child(list(state, look, files)),
    })
}

fn way(look: &Look, item: &DraftItem) -> El {
    let url = item.url.clone();
    let button = Button::quiet(look, "peek/zip", "See what is inside")
        .with(Sign::Search)
        .on_press(move |state: &mut State| state.peek(&url));
    rune::row().ml(-space::GAP).child(button)
}

fn list(state: &State, look: &Look, files: &[Inside]) -> El {
    let theme = &look.theme;
    let whole = files
        .iter()
        .map(|own| own.size)
        .fold(0, u64::saturating_add);
    let head = format!(
        "{}, {} unpacked",
        figures::count(files.len(), "file", "files"),
        state.units().size(whole)
    );
    let rows = rune::col()
        .w_full()
        .growth(look.motion.rows())
        .virtual_rows(
            files.len(),
            space::LINE,
            |_: &State, at| format!("peek/{at}").into(),
            |state: &State, at| {
                let files = state.peek.as_ref().map(|own| &own.found);
                let Some(Found::Files(files)) = files else {
                    return rune::el();
                };
                files
                    .get(at)
                    .map_or_else(rune::el, |own| row(state, &state.look(), own))
            },
        );
    #[expect(clippy::cast_precision_loss, reason = "a handful")]
    let high = files.len().min(SEEN) as f32 * space::LINE;
    below(0.0)
        .w_full()
        .child(line(head, type_::SECOND, theme.ink_soft))
        .child(
            below(0.0)
                .key("peek/list")
                .h(high)
                .scroll(ScrollSpec::default())
                .child(rows),
        )
}

fn row(state: &State, look: &Look, own: &Inside) -> El {
    beside(space::SNUG)
        .w_full()
        .h(space::LINE)
        .child(
            line(&*own.name, type_::BODY, look.theme.ink)
                .help_when_truncated(&*own.name)
                .grow(1.0)
                .min_w(0.0),
        )
        .child(
            line(
                state.units().size(own.size),
                type_::SECOND,
                look.theme.ink_soft,
            )
            .shrink_by(0.0),
        )
}

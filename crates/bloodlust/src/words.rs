//! What places and states are called. A vampire's word never stands alone: the plain one is beside
//! it, or in its place when the settings say so.

use bloodlust_link::protocol::{Download, Status};

use crate::app::Page;

/// The name of a place, and the plain word under it. The second is empty when the first says it.
pub(crate) fn place(page: Page, plain: bool) -> [&'static str; 2] {
    let (own, usual) = match page {
        Page::Hunt => ("The Hunt", "Downloads"),
        Page::Crypt => ("Crypt", "Finished"),
        Page::Covens => ("Covens", "Queues"),
        Page::Sanctum => ("Sanctum", "Settings"),
    };
    if plain { [usual, ""] } else { [own, usual] }
}

/// What a download does now. Always plain: it is read in passing.
pub(crate) fn status(download: &Download) -> &'static str {
    match download.status {
        Status::Resting => "Not started",
        Status::Waiting => "Waiting for its turn",
        Status::Preparing => "Contacting the server",
        Status::Running => "Downloading",
        Status::Retrying => "Trying again soon",
        Status::Paused => "Paused",
        Status::Finishing => "Putting it together",
        Status::Finished if download.missing => "The file is gone",
        Status::Finished => "Finished",
        Status::Failed => "Failed",
    }
}

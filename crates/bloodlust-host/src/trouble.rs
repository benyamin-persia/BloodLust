//! What went wrong, in the kinds the core has words for.

use std::io::{self, ErrorKind};

use bloodlust_link::protocol::{Answer, Trouble, TroubleKind};

pub(crate) type Result<T> = std::result::Result<T, Trouble>;

#[expect(
    clippy::needless_pass_by_value,
    reason = "texts and errors are given alike"
)]
pub(crate) fn trouble(kind: TroubleKind, detail: impl ToString) -> Trouble {
    Trouble {
        kind,
        detail: detail.to_string(),
        answer: None,
    }
}

/// The server answered, and it was not what was wanted.
#[expect(
    clippy::needless_pass_by_value,
    reason = "texts and errors are given alike"
)]
pub(crate) fn unwanted(kind: TroubleKind, detail: impl ToString, answer: Answer) -> Trouble {
    Trouble {
        kind,
        detail: detail.to_string(),
        answer: Some(answer),
    }
}

/// For everything between two computers.
pub(crate) fn network(error: &io::Error) -> Trouble {
    let certificate = error
        .get_ref()
        .and_then(|inner| inner.downcast_ref::<rustls::Error>())
        .is_some_and(|inner| {
            matches!(
                inner,
                rustls::Error::InvalidCertificate(_) | rustls::Error::NoCertificatesPresented
            )
        });
    let kind = match error.kind() {
        _ if certificate => TroubleKind::Certificate,
        ErrorKind::ConnectionRefused => TroubleKind::Refused,
        ErrorKind::TimedOut => TroubleKind::Silence,
        _ => TroubleKind::Cut,
    };
    trouble(kind, error)
}

pub(crate) fn disk(error: &io::Error) -> Trouble {
    let kind = match error.kind() {
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => TroubleKind::DiskFull,
        ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => TroubleKind::Denied,
        _ => TroubleKind::Disk,
    };
    trouble(kind, error)
}

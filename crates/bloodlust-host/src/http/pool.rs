//! Connections that wait for the next request to the same server.

use std::collections::HashMap;
use std::io;
use std::pin::Pin;
use std::sync::{Arc, Mutex, Weak};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

use tokio::io::{AsyncRead, ReadBuf};
use tokio::time::sleep;

use super::address::Address;
use super::dial::Dialled;
use super::wire::Wire;
use crate::lock;

/// Most servers wait a little longer than this.
const IDLE: Duration = Duration::from_secs(15);
/// For one server. More lanes than this for one download are not to be had.
const MAX_IDLE: usize = 32;

type Origin = (bool, String, u16);

#[derive(Default)]
pub(crate) struct Pool {
    idle: Mutex<Idle>,
}

#[derive(Default)]
struct Idle {
    waiting: HashMap<Origin, Vec<(Instant, Dialled)>>,
    /// The task that closes old ones runs.
    swept: bool,
}

/// A connection that knows where it came from.
pub(crate) struct Pooled {
    dialled: Dialled,
    origin: Origin,
    home: Weak<Pool>,
}

impl Pooled {
    pub(crate) fn new(dialled: Dialled, to: &Address, pool: &Arc<Pool>) -> Self {
        Self {
            dialled,
            origin: origin(to),
            home: Arc::downgrade(pool),
        }
    }

    pub(crate) fn wire(&mut self) -> &mut Wire {
        &mut self.dialled.wire
    }

    /// What a proxy at the other end wants to know, when there is one.
    pub(crate) fn proxy(&self) -> Option<&str> {
        self.dialled.proxy.as_deref()
    }

    pub(crate) fn give_back(self) {
        let Some(pool) = self.home.upgrade() else {
            return;
        };
        let mut idle = lock(&pool.idle);
        let waiting = idle.waiting.entry(self.origin).or_default();
        if waiting.len() < MAX_IDLE {
            waiting.push((Instant::now(), self.dialled));
        }
        if !idle.swept {
            idle.swept = true;
            tokio::spawn(sweep(self.home));
        }
    }
}

impl Pool {
    /// The connection to this server that was used last, if it still stands.
    pub(crate) fn take(self: &Arc<Self>, to: &Address) -> Option<Pooled> {
        let origin = origin(to);
        let mut idle = lock(&self.idle);
        let waiting = idle.waiting.get_mut(&origin)?;
        let found = loop {
            let Some((since, mut dialled)) = waiting.pop() else {
                break None;
            };
            if since.elapsed() < IDLE && is_quiet(&mut dialled.wire) {
                break Some(dialled);
            }
        };
        if waiting.is_empty() {
            idle.waiting.remove(&origin);
        }
        found.map(|dialled| Pooled {
            dialled,
            origin,
            home: Arc::downgrade(self),
        })
    }
}

/// Closes what nobody has asked for in time, and ends with the last one.
async fn sweep(pool: Weak<Pool>) {
    loop {
        sleep(IDLE).await;
        let Some(pool) = pool.upgrade() else {
            return;
        };
        let mut idle = lock(&pool.idle);
        idle.waiting.retain(|_, waiting| {
            waiting.retain(|(since, _)| since.elapsed() < IDLE);
            !waiting.is_empty()
        });
        if idle.waiting.is_empty() {
            idle.swept = false;
            return;
        }
    }
}

fn origin(to: &Address) -> Origin {
    let (https, host, port) = to.origin();
    (https, host.to_owned(), port)
}

/// A server that has hung up, or says something that nobody asked for, is of no use.
fn is_quiet(wire: &mut Wire) -> bool {
    let mut byte = [0];
    let mut cx = Context::from_waker(Waker::noop());
    let read: Poll<io::Result<()>> =
        Pin::new(wire).poll_read(&mut cx, &mut ReadBuf::new(&mut byte));
    read.is_pending()
}

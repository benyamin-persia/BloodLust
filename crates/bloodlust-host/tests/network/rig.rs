//! A host with a folder of its own, and every report it has sent.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use bloodlust_host::Host;
use bloodlust_link::protocol::{
    Allocate, End, HostCall, HostReply, Network, Proxy, ProxyMode, Request, Trouble, VeinOrder,
    VeinReport,
};

use crate::content;

/// Nothing in a test may take longer, however busy the computer is.
const LONGEST: Duration = Duration::from_secs(30);

pub(crate) struct Rig {
    pub(crate) host: Option<Host>,
    pub(crate) folder: PathBuf,
    reports: Receiver<VeinReport>,
    /// All that came so far.
    pub(crate) seen: Vec<VeinReport>,
}

/// An order to draw, with the usual things filled in.
pub(crate) struct Wish {
    pub(crate) request: Request,
    pub(crate) from: u64,
    pub(crate) until: Option<u64>,
    pub(crate) to: Option<u64>,
    pub(crate) size: Option<u64>,
    pub(crate) whole: bool,
}

impl Wish {
    pub(crate) fn new(url: String) -> Self {
        Self {
            request: Request {
                url,
                ..Request::default()
            },
            from: 0,
            until: None,
            to: None,
            size: None,
            whole: false,
        }
    }
}

pub(crate) fn network() -> Network {
    Network {
        user_agent: "Test/1".into(),
        proxy: Proxy {
            mode: ProxyMode::None,
            ..Proxy::default()
        },
        patience: 20,
        trust_all: false,
    }
}

impl Rig {
    pub(crate) fn new() -> Self {
        Self::with(network())
    }

    pub(crate) fn with(network: Network) -> Self {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let name = format!("bloodlust-veins-{}-{count}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let (sender, reports) = channel();
        // Reports that come after the test is over are for nobody.
        let host = Host::start(&std::env::temp_dir(), move |report| {
            drop(sender.send(report));
        })
        .unwrap();
        host.order(VeinOrder::Network(network));
        Self {
            host: Some(host),
            folder,
            reports,
            seen: Vec::new(),
        }
    }

    pub(crate) fn order(&self, order: VeinOrder) {
        self.host.as_ref().unwrap().order(order);
    }

    pub(crate) fn path(&self, flow: u64) -> PathBuf {
        self.folder.join(format!("{flow}.part"))
    }

    pub(crate) fn open(&self, flow: u64, size: Option<u64>) {
        self.open_with(flow, size, Allocate::Sparse, vec![]);
    }

    pub(crate) fn open_with(
        &self,
        flow: u64,
        size: Option<u64>,
        allocate: Allocate,
        groups: Vec<u64>,
    ) {
        let path = self.path(flow).to_str().unwrap().to_owned();
        self.order(VeinOrder::Open {
            flow,
            path,
            size,
            allocate,
            groups,
        });
    }

    pub(crate) fn draw(&self, flow: u64, lane: u64, wish: Wish) {
        self.order(VeinOrder::Draw {
            flow,
            lane,
            request: wish.request,
            from: wish.from,
            until: wish.until,
            to: wish.to.unwrap_or(wish.from),
            size: wish.size,
            whole: wish.whole,
            cipher: None,
        });
    }

    /// The next report for which `pick` gives something, and nothing that was skipped is lost.
    pub(crate) fn wait<T>(&mut self, pick: impl Fn(&VeinReport) -> Option<T>) -> T {
        let until = Instant::now() + LONGEST;
        loop {
            let left = until.saturating_duration_since(Instant::now());
            let Ok(report) = self.reports.recv_timeout(left) else {
                panic!("it did not come; what came: {:#?}", self.seen);
            };
            let picked = pick(&report);
            self.seen.push(report);
            if let Some(picked) = picked {
                return picked;
            }
        }
    }

    /// Everything that is there now.
    pub(crate) fn drain(&mut self) {
        self.seen.extend(self.reports.try_iter());
    }

    /// Where and how this lane ends.
    pub(crate) fn end(&mut self, lane: u64) -> (u64, End) {
        self.wait(|report| match report {
            VeinReport::Ended {
                lane: ended,
                at,
                end,
                ..
            } if *ended == lane => Some((*at, end.clone())),
            _ => None,
        })
    }

    /// The trouble that this lane ends with, and where.
    pub(crate) fn trouble(&mut self, lane: u64) -> (u64, Trouble) {
        match self.end(lane) {
            (at, End::Failed(trouble)) => (at, trouble),
            other => panic!("{other:?}"),
        }
    }

    /// Waits until the lane has written up to this place.
    pub(crate) fn reach(&mut self, lane: u64, place: u64) -> u64 {
        self.wait(|report| match report {
            VeinReport::Moved(places) => {
                let found = places
                    .iter()
                    .find(|found| found.lane == lane && found.at >= place);
                found.map(|found| found.at)
            }
            _ => None,
        })
    }

    pub(crate) fn close(&mut self, flow: u64) {
        self.order(VeinOrder::Close { flow, length: None });
        self.wait(|report| (*report == VeinReport::Closed { flow }).then_some(()));
    }

    /// The file holds these bytes of the source at the same place.
    pub(crate) fn holds(&self, flow: u64, seed: u64, from: u64, until: u64) {
        let file = fs::read(self.path(flow)).unwrap();
        let (start, end) = (
            usize::try_from(from).unwrap(),
            usize::try_from(until).unwrap(),
        );
        let source = content(seed, from, until);
        let found = file.get(start..end).expect("the file is too short");
        if let Some(at) = found
            .iter()
            .zip(&source)
            .position(|(found, right)| found != right)
        {
            panic!("wrong from byte {} on", start + at);
        }
    }

    pub(crate) fn call(&self, call: HostCall) -> HostReply {
        let (sender, reply) = channel();
        self.host
            .as_ref()
            .unwrap()
            .call(call, move |reply| sender.send(reply).unwrap());
        reply.recv_timeout(LONGEST).unwrap()
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        drop(self.host.take());
        let _ = fs::remove_dir_all(&self.folder);
    }
}

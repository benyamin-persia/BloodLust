//! The bench itself, which reads what it costs from `/proc`.
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_precision_loss,
    reason = "a bench stops where it is"
)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, Instant};

use bloodlust_host::Host;
use bloodlust_link::protocol::{
    Allocate, End, Network, Proxy, ProxyMode, Request, VeinOrder, VeinReport,
};
use rcgen::{CertificateParams, KeyPair};
use rustls::pki_types::PrivateKeyDer;
use rustls::{ServerConfig, ServerConnection, StreamOwned};

const GB: u64 = 1 << 30;

/// Counts what is asked of the system's allocator.
struct Counting;

static ALLOCATIONS: AtomicU64 = AtomicU64::new(0);

#[global_allocator]
static COUNTING: Counting = Counting;

#[expect(unsafe_code, reason = "an allocator is unsafe by its nature")]
// SAFETY: every call goes to the system's allocator as it is.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        // SAFETY: as the caller promises.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, memory: *mut u8, layout: Layout) {
        // SAFETY: as the caller promises.
        unsafe { System.dealloc(memory, layout) }
    }
}

pub(super) fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("--serve") => serve(),
        _ => measure(),
    }
}

/// Two servers without end: one plain, one with TLS. Says their ports and lives as long as its
/// input.
fn serve() {
    let key = KeyPair::generate().unwrap();
    let certificate = CertificateParams::new(vec!["localhost".into()]).unwrap();
    let certificate = certificate.self_signed(&key).unwrap().der().clone();
    let key = PrivateKeyDer::Pkcs8(key.serialize_der().into());
    #[expect(deprecated, reason = "the one that the host uses as well")]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let tls = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![certificate], key)
        .unwrap();
    let tls = Arc::new(tls);
    for tls in [None, Some(tls)] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        println!("{}", listener.local_addr().unwrap().port());
        thread::spawn(move || {
            for stream in listener.incoming() {
                let (stream, tls) = (stream.unwrap(), tls.clone());
                thread::spawn(move || match tls {
                    Some(tls) => {
                        let session = ServerConnection::new(tls).unwrap();
                        answer(StreamOwned::new(session, stream))
                    }
                    None => answer(stream),
                });
            }
        });
    }
    std::io::stdin().read_to_end(&mut Vec::new()).unwrap();
}

/// Sends parts of a file of one gigabyte. With `/slow`, a few bytes and then nothing.
fn answer(mut stream: impl Read + Write) -> Option<()> {
    let block = vec![7; 256 * 1024];
    loop {
        let mut head = String::new();
        while !head.ends_with("\r\n\r\n") {
            let mut byte = [0];
            stream.read_exact(&mut byte).ok()?;
            head.push(byte[0].into());
        }
        let range = head
            .split("bytes=")
            .nth(1)
            .and_then(|rest| rest.split("\r\n").next());
        let (from, last) = range
            .and_then(|range| range.split_once('-'))
            .unwrap_or(("0", ""));
        let from: u64 = from.parse().unwrap();
        let last = last.parse().unwrap_or(GB - 1);
        let mut left = last + 1 - from;
        let answer = format!(
            "HTTP/1.1 206 P\r\nContent-Length: {left}\r\nContent-Range: bytes {from}-{last}/{GB}\r\n\r\n"
        );
        stream.write_all(answer.as_bytes()).ok()?;
        if head.starts_with("GET /slow") {
            stream.write_all(&[7; 1000]).ok()?;
            stream.read_exact(&mut [0]).ok()?;
        }
        while left > 0 {
            let count = left.min(block.len() as u64);
            stream
                .write_all(block.get(..usize::try_from(count).unwrap()).unwrap())
                .ok()?;
            left -= count;
        }
    }
}

struct Server {
    child: Child,
    ports: [u16; 2],
}

impl Server {
    fn start() -> Self {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .arg("--serve")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
        let ports = [(); 2].map(|()| lines.next().unwrap().unwrap().parse().unwrap());
        Self { child, ports }
    }

    fn url(&self, tls: bool, path: &str) -> String {
        let scheme = if tls { "https" } else { "http" };
        format!(
            "{scheme}://localhost:{}{path}",
            self.ports[usize::from(tls)]
        )
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        drop(self.child.stdin.take());
        let _ = self.child.wait();
    }
}

struct Rig {
    host: Host,
    reports: Receiver<VeinReport>,
    folder: PathBuf,
    flow: u64,
}

impl Rig {
    fn new(folder: &Path) -> Self {
        let (sender, reports) = channel();
        let host = Host::start(&std::env::temp_dir(), move |report| {
            drop(sender.send(report));
        })
        .unwrap();
        host.order(VeinOrder::Network(Network {
            user_agent: "Bench".into(),
            proxy: Proxy {
                mode: ProxyMode::None,
                ..Proxy::default()
            },
            patience: 30,
            trust_all: true,
        }));
        Self {
            host,
            reports,
            folder: folder.to_owned(),
            flow: 0,
        }
    }

    fn open(&mut self) {
        self.flow += 1;
        self.host.order(VeinOrder::Open {
            flow: self.flow,
            path: self.folder.join("bench.part").to_str().unwrap().into(),
            size: Some(GB),
            allocate: Allocate::Sparse,
            groups: vec![],
        });
    }

    fn draw(&self, lane: u64, url: String, from: u64, until: u64) {
        self.host.order(VeinOrder::Draw {
            flow: self.flow,
            lane,
            request: Request {
                url,
                ..Request::default()
            },
            from,
            until: Some(until),
            to: from,
            size: Some(GB),
            whole: false,
            cipher: None,
        });
    }

    fn wait(&self, wanted: impl Fn(&VeinReport) -> bool) {
        while !wanted(&self.reports.recv_timeout(Duration::from_secs(60)).unwrap()) {}
    }

    /// The whole file with so many lanes, and closed.
    fn fetch(&mut self, url: &str, lanes: u64) {
        self.open();
        let step = GB / lanes;
        for lane in 0..lanes {
            let until = if lane + 1 == lanes {
                GB
            } else {
                (lane + 1) * step
            };
            self.draw(self.flow * 1000 + lane, url.into(), lane * step, until);
        }
        for _ in 0..lanes {
            self.wait(|report| matches!(report, VeinReport::Ended { end: End::Full, .. }));
        }
        let flow = self.flow;
        self.host.order(VeinOrder::Close { flow, length: None });
        self.wait(|report| *report == VeinReport::Closed { flow });
    }
}

/// Whose processor time is read, as its place in `/proc/self/stat`.
#[derive(Clone, Copy)]
enum Whose {
    Own = 11,
    /// Of programs that it started and that are over.
    Children = 13,
}

/// Seconds of processor time that have been used.
fn cpu(whose: Whose) -> f64 {
    let stat = fs::read_to_string("/proc/self/stat").unwrap();
    let fields = stat
        .rsplit(')')
        .next()
        .unwrap()
        .split_whitespace()
        .skip(whose as usize)
        .take(2);
    fields
        .map(|ticks| ticks.parse::<f64>().unwrap())
        .sum::<f64>()
        / 100.0
}

fn resident() -> u64 {
    let status = fs::read_to_string("/proc/self/status").unwrap();
    let line = status
        .lines()
        .find_map(|line| line.strip_prefix("VmRSS:"))
        .unwrap();
    line.trim().trim_end_matches(" kB").parse().unwrap()
}

fn measure() {
    let folder =
        std::env::var_os("BLOODLUST_BENCH_DIR").map_or_else(std::env::temp_dir, PathBuf::from);
    let folder = folder.join(format!("bloodlust-bench-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let server = Server::start();

    println!("one gigabyte, best of five     MB/s   cpu s/GB   allocations");
    for (name, tls, lanes) in [
        ("plain, 1 lane", false, 1),
        ("plain, 8 lanes", false, 8),
        ("plain, 32 lanes", false, 32),
        ("TLS, 1 lane", true, 1),
        ("TLS, 8 lanes", true, 8),
    ] {
        let mut rig = Rig::new(&folder);
        let url = server.url(tls, "/");
        // The first one also reads the certificates and makes the buffers.
        rig.fetch(&url, lanes);
        let runs = (0..5).map(|_| {
            let (start, before, count) = (
                Instant::now(),
                cpu(Whose::Own),
                ALLOCATIONS.load(Ordering::Relaxed),
            );
            rig.fetch(&url, lanes);
            let count = ALLOCATIONS.load(Ordering::Relaxed) - count;
            (
                start.elapsed().as_secs_f64(),
                cpu(Whose::Own) - before,
                count,
            )
        });
        let best = runs.min_by(|one, other| one.0.total_cmp(&other.0)).unwrap();
        let speed = GB as f64 / 1e6 / best.0;
        println!("{name:<28} {speed:>6.0} {:>10.2} {:>13}", best.1, best.2);
    }
    for (name, tls) in [("curl, plain", false), ("curl, TLS", true)] {
        let out = folder.join("curl");
        let run = || {
            let before = cpu(Whose::Children);
            let output = Command::new("curl")
                .args([
                    "-sk",
                    "--noproxy",
                    "*",
                    "-w",
                    "%{speed_download}",
                    "-r",
                    "0-",
                ])
                .arg("-o")
                .arg(&out)
                .arg(server.url(tls, "/"))
                .output()
                .ok()?;
            let speed = String::from_utf8(output.stdout).ok()?;
            Some((speed.parse::<f64>().ok()?, cpu(Whose::Children) - before))
        };
        let best = (0..5)
            .filter_map(|_| run())
            .max_by(|one, other| one.0.total_cmp(&other.0));
        if let Some((speed, cpu)) = best {
            println!("{name:<28} {:>6.0} {cpu:>10.2}", speed / 1e6);
        }
    }

    for (name, tls) in [("plain", false), ("TLS", true)] {
        let mut rig = Rig::new(&folder);
        rig.fetch(&server.url(tls, "/"), 1);
        let before = resident();
        rig.open();
        for lane in 0..200 {
            rig.draw(
                lane,
                server.url(tls, "/slow"),
                lane * 2000,
                lane * 2000 + 1500,
            );
        }
        for _ in 0..200 {
            rig.wait(|report| matches!(report, VeinReport::Began { .. }));
        }
        thread::sleep(Duration::from_millis(500));
        println!(
            "a lane that waits, {name}: {} KiB",
            resident().saturating_sub(before) / 200
        );
        let slowest = (0..200).map(|lane| {
            let start = Instant::now();
            rig.host.order(VeinOrder::Halt {
                flow: rig.flow,
                lane,
            });
            rig.wait(
                |report| matches!(report, VeinReport::Ended { lane: ended, .. } if *ended == lane),
            );
            start.elapsed()
        });
        println!(
            "the slowest of 200 halts, {name}: {:?}",
            slowest.max().unwrap()
        );
    }
    drop(server);
    fs::remove_dir_all(folder).unwrap();
}

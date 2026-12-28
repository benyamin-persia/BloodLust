//! Which way a request takes: straight to the server, or through a proxy.

mod system;

use std::net::IpAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use bloodlust_link::protocol::{Proxy, ProxyMode, TroubleKind};
use tokio::task::spawn_blocking;

use super::address::Address;
use crate::lock;
use crate::trouble::{Result, trouble};

/// How long the word of the system counts. A laptop that moves gets another proxy.
const FRESH: Duration = Duration::from_secs(30);

pub(crate) type Login = (String, String);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Route {
    Direct,
    /// Asked for the whole address, or for a tunnel when the server speaks HTTPS.
    Http(Address, Option<Login>),
    /// Finds the server by its name itself, so that no name is asked for in the open.
    Socks {
        host: String,
        port: u16,
        login: Option<Login>,
    },
}

/// What the system says. An empty address is no proxy.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Rules {
    http: String,
    https: String,
    /// For what has none of its own.
    any: String,
    except: Vec<String>,
}

#[derive(Debug)]
pub(crate) struct Proxies {
    proxy: Proxy,
    system: Mutex<Option<(Instant, Rules)>>,
}

impl Proxies {
    pub(crate) fn new(proxy: Proxy) -> Self {
        Self {
            proxy,
            system: Mutex::new(None),
        }
    }

    pub(crate) async fn route(&self, to: &Address) -> Result<Route> {
        match self.proxy.mode {
            ProxyMode::None => Ok(Route::Direct),
            ProxyMode::Manual if excepted(to, &self.proxy.except) => Ok(Route::Direct),
            ProxyMode::Manual => {
                let login = (!self.proxy.user.is_empty())
                    .then(|| (self.proxy.user.clone(), self.proxy.password.clone()));
                route(&self.proxy.address, login)
            }
            ProxyMode::System => {
                let rules = self.rules().await;
                let own = if to.https() {
                    &rules.https
                } else {
                    &rules.http
                };
                let proxy = if own.is_empty() { &rules.any } else { own };
                if proxy.is_empty() || is_here(to.host()) || excepted(to, &rules.except) {
                    return Ok(Route::Direct);
                }
                route(proxy, None)
            }
        }
    }

    async fn rules(&self) -> Rules {
        let known = lock(&self.system).clone();
        if let Some((at, rules)) = known
            && at.elapsed() < FRESH
        {
            return rules;
        }
        // Some systems are asked with a program of theirs.
        let rules = spawn_blocking(system::rules).await.unwrap_or_default();
        *lock(&self.system) = Some((Instant::now(), rules.clone()));
        rules
    }
}

/// Reads `http://host:port`, `https://..`, `socks5://..`, or only `host:port`. A login in the
/// address counts when there is no other.
fn route(address: &str, login: Option<Login>) -> Result<Route> {
    let wrong = |why: &str| trouble(TroubleKind::Proxy, format!("{address}: {why}"));
    let (scheme, rest) = address.split_once("://").unwrap_or(("http", address));
    let scheme = scheme.to_ascii_lowercase();
    let socks = scheme.starts_with("socks");
    let read = match scheme.as_str() {
        "http" | "https" => format!("{scheme}://{rest}"),
        "socks" | "socks5" | "socks5h" => format!("http://{rest}"),
        _ => return Err(wrong("unknown kind of proxy")),
    };
    let parsed = Address::parse(&read).map_err(|error| wrong(&error.detail))?;
    let login = login.or_else(|| parsed.login());
    if !socks {
        return Ok(Route::Http(parsed, login));
    }
    // It was read as an address of the web, where no port means 80.
    let port = if parsed.port() == 80 && !rest.contains(":80") {
        1080
    } else {
        parsed.port()
    };
    Ok(Route::Socks {
        host: parsed.host().to_owned(),
        port,
        login,
    })
}

/// This computer has no use for a proxy.
fn is_here(host: &str) -> bool {
    host == "localhost"
        || host.ends_with(".localhost")
        || host
            .parse::<IpAddr>()
            .is_ok_and(|address| address.is_loopback())
}

/// One of the patterns names the host: `example.org` with all below it, `*.example.org`,
/// `10.0.0.0/8`, `<local>` for names without a dot, `*` for anything, each with `:port` or without.
fn excepted(to: &Address, patterns: &[String]) -> bool {
    let host = to.host();
    let address = host.parse::<IpAddr>().ok();
    patterns.iter().any(|pattern| {
        let pattern = pattern.trim().to_ascii_lowercase();
        let pattern = pattern
            .split_once("://")
            .map_or(&*pattern, |(_, rest)| rest);
        if pattern == "<local>" {
            return address.is_none() && !host.contains('.');
        }
        if let (Some(address), Some((net, bits))) = (address, pattern.split_once('/')) {
            return in_net(address, net, bits);
        }
        let pattern = match pattern.rsplit_once(':') {
            Some((name, port)) if !name.contains(':') || name.ends_with(']') => {
                if port.parse() != Ok(to.port()) {
                    return false;
                }
                name
            }
            _ => pattern,
        };
        let pattern = pattern.trim_matches(['[', ']']);
        if let Some(plain) = pattern
            .strip_prefix("*.")
            .or_else(|| pattern.strip_prefix('.'))
        {
            return is_below(host, plain);
        }
        if pattern.contains('*') {
            return matches(pattern, host);
        }
        !pattern.is_empty() && is_below(host, pattern)
    })
}

fn is_below(host: &str, name: &str) -> bool {
    host.strip_suffix(name)
        .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
}

/// `*` stands for any text.
fn matches(pattern: &str, text: &str) -> bool {
    let mut parts = pattern.split('*');
    let first = parts.next().unwrap_or_default();
    let Some(mut rest) = text.strip_prefix(first) else {
        return false;
    };
    let mut parts = parts.peekable();
    while let Some(part) = parts.next() {
        if parts.peek().is_none() {
            return rest.ends_with(part);
        }
        match rest.split_once(part) {
            Some((_, after)) => rest = after,
            None => return false,
        }
    }
    rest.is_empty()
}

/// The net may leave out its last parts, as in `169.254/16`.
fn in_net(address: IpAddr, net: &str, bits: &str) -> bool {
    fn number(address: IpAddr) -> (u32, u128) {
        match address {
            IpAddr::V4(address) => (32, u128::from(u32::from(address))),
            IpAddr::V6(address) => (128, u128::from(address)),
        }
    }
    let mut net = net.to_owned();
    while !net.contains(':') && net.matches('.').count() < 3 {
        net.push_str(".0");
    }
    let (Ok(net), Ok(bits)) = (net.parse::<IpAddr>(), bits.parse::<u32>()) else {
        return false;
    };
    let ((width, address), (net_width, net)) = (number(address), number(net));
    width == net_width
        && bits <= width
        && (address ^ net)
            .checked_shr(width - bits)
            .unwrap_or_default()
            == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn to(text: &str) -> Address {
        Address::parse(text).unwrap()
    }

    #[test]
    fn exceptions_name_hosts_in_every_way_systems_write_them() {
        let is = |host: &str, pattern: &str| {
            excepted(&to(&format!("http://{host}/")), &[pattern.to_owned()])
        };
        for (host, pattern) in [
            ("example.org", "example.org"),
            ("a.example.org", "example.org"),
            ("a.example.org", ".example.org"),
            ("a.example.org", "*.Example.org"),
            ("example.org", "*"),
            ("a.example.org", "a.*.org"),
            ("192.168.7.3", "192.168.*"),
            ("10.3.4.5", "10.0.0.0/8"),
            ("169.254.4.5", "169.254/16"),
            ("[fe80::1]", "fe80::/10"),
            ("[::1]", "::1"),
            ("intranet", "<local>"),
            ("example.org:81", "example.org:81"),
            ("example.org", " example.org "),
        ] {
            assert!(is(host, pattern), "{host} {pattern}");
        }
        for (host, pattern) in [
            ("badexample.org", "example.org"),
            ("example.org.evil.net", "example.org"),
            ("example.org", ""),
            ("11.3.4.5", "10.0.0.0/8"),
            ("10.3.4.5", "10.0.0.0/33"),
            ("a.b", "<local>"),
            ("example.org:82", "example.org:81"),
            ("[::1]", "10.0.0.0/8"),
        ] {
            assert!(!is(host, pattern), "{host} {pattern}");
        }
    }

    #[test]
    fn a_proxy_is_read_with_its_login() {
        let login = Some(("a".to_owned(), "b".to_owned()));
        let http = |text: &str, login| Ok(Route::Http(to(text), login));
        assert_eq!(route("proxy:3128", None), http("http://proxy:3128", None));
        assert_eq!(
            route("https://p", login.clone()),
            http("https://p", login.clone())
        );
        let socks = |port, login| {
            Ok(Route::Socks {
                host: "p".into(),
                port,
                login,
            })
        };
        assert_eq!(route("socks5://a:b@p:9050", None), socks(9050, login));
        assert_eq!(route("SOCKS5h://p", None), socks(1080, None));
        assert_eq!(route("socks5://p:80", None), socks(80, None));
        for odd in ["socks4://p", "", "ftp://p", "http://"] {
            assert_eq!(
                route(odd, None).unwrap_err().kind,
                TroubleKind::Proxy,
                "{odd}"
            );
        }
    }
}

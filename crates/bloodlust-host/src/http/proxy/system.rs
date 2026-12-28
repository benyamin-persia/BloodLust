//! What the system says about proxies.
//!
//! A script that picks a proxy for each address counts as no proxy: running it takes a whole
//! JavaScript engine.

use std::env;

use super::Rules;

/// The variables go first, because whoever sets them wants them to count.
pub(super) fn rules() -> Rules {
    let rules = from_variables(|name| env::var(name).ok());
    if rules == Rules::default() {
        of_desktop()
    } else {
        rules
    }
}

fn from_variables(read: impl Fn(&str) -> Option<String>) -> Rules {
    let read = |name: &str| {
        let value = read(name).or_else(|| read(&name.to_ascii_uppercase()));
        value.unwrap_or_default().trim().to_owned()
    };
    let rules = Rules {
        http: read("http_proxy"),
        https: read("https_proxy"),
        any: read("all_proxy"),
        except: list(&read("no_proxy")),
    };
    // Exceptions alone say nothing.
    if [&rules.http, &rules.https, &rules.any]
        .iter()
        .all(|proxy| proxy.is_empty())
    {
        return Rules::default();
    }
    rules
}

fn list(text: &str) -> Vec<String> {
    text.split([',', ';', ' '])
        .filter(|item| !item.is_empty())
        .map(str::to_owned)
        .collect()
}

#[cfg(not(windows))]
fn output(program: &str, arguments: &[&str]) -> String {
    let output = std::process::Command::new(program).args(arguments).output();
    output.map_or_else(
        |_| String::new(),
        |output| String::from_utf8_lossy(&output.stdout).into_owned(),
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn of_desktop() -> Rules {
    let desktop = env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    if desktop.contains("KDE") {
        let config = crate::system::config_dir().map(|dir| dir.join("kioslaverc"));
        let text = config.and_then(|path| std::fs::read_to_string(path).ok());
        return from_kde(&text.unwrap_or_default());
    }
    from_gnome(&output(
        "gsettings",
        &["list-recursively", "org.gnome.system.proxy"],
    ))
}

#[cfg(target_os = "macos")]
fn of_desktop() -> Rules {
    from_mac(&output("/usr/sbin/scutil", &["--proxy"]))
}

/// Lines such as `org.gnome.system.proxy.http host 'proxy.example.org'`.
#[cfg(any(test, not(any(windows, target_os = "macos"))))]
fn from_gnome(text: &str) -> Rules {
    let read = |part: &str, name: &str| {
        text.lines()
            .find_map(|line| {
                let rest = line.trim().strip_prefix("org.gnome.system.proxy")?;
                rest.strip_prefix(part)?
                    .strip_prefix(' ')?
                    .strip_prefix(name)?
                    .strip_prefix(' ')
            })
            .map_or_default(|value| value.trim().trim_matches('\'').to_owned())
    };
    if read("", "mode") != "manual" {
        return Rules::default();
    }
    let proxy = |part: &str, scheme: &str| {
        let (host, port) = (read(part, "host"), read(part, "port"));
        if host.is_empty() || port == "0" {
            return String::new();
        }
        format!("{scheme}{host}:{port}")
    };
    Rules {
        http: proxy(".http", ""),
        https: proxy(".https", ""),
        any: proxy(".socks", "socks5://"),
        except: read("", "ignore-hosts")
            .trim_matches(['[', ']'])
            .split(',')
            .map(|item| item.trim().trim_matches('\'').to_owned())
            .filter(|item| !item.is_empty())
            .collect(),
    }
}

/// `kioslaverc`, where port and host may stand apart: `httpProxy=http://proxy.example.org 8080`.
#[cfg(any(test, not(any(windows, target_os = "macos"))))]
fn from_kde(text: &str) -> Rules {
    let read = |name: &str| {
        text.lines()
            .skip_while(|line| line.trim() != "[Proxy Settings]")
            .skip(1)
            .take_while(|line| !line.starts_with('['))
            .find_map(|line| line.trim().strip_prefix(name)?.strip_prefix('='))
            .unwrap_or_default()
            .trim()
    };
    if read("ProxyType") != "1" {
        return Rules::default();
    }
    let proxy = |name: &str| read(name).replace(' ', ":");
    Rules {
        http: proxy("httpProxy"),
        https: proxy("httpsProxy"),
        any: proxy("socksProxy").replace("socks://", "socks5://"),
        except: list(read("NoProxyFor")),
    }
}

/// Lines such as `  HTTPProxy : proxy.example.org`, and the exceptions as a list with numbers.
#[cfg(any(test, target_os = "macos"))]
fn from_mac(text: &str) -> Rules {
    let read = |name: &str| {
        text.lines()
            .find_map(|line| line.trim().strip_prefix(name)?.strip_prefix(" : "))
            .unwrap_or_default()
    };
    let proxy = |kind: &str, scheme: &str| {
        if read(&format!("{kind}Enable")) != "1" {
            return String::new();
        }
        let host = read(&format!("{kind}Proxy"));
        let port = read(&format!("{kind}Port"));
        format!("{scheme}{host}:{port}")
    };
    let exceptions = text
        .lines()
        .skip_while(|line| !line.contains("ExceptionsList"))
        .skip(1)
        .take_while(|line| !line.contains('}'))
        .filter_map(|line| line.split_once(" : "))
        .map(|(_, host)| host.trim().to_owned());
    let simple = (read("ExcludeSimpleHostnames") == "1").then(|| "<local>".to_owned());
    Rules {
        http: proxy("HTTP", ""),
        https: proxy("HTTPS", ""),
        any: proxy("SOCKS", "socks5://"),
        except: exceptions.chain(simple).collect(),
    }
}

/// `proxy:8080` for all, or `http=a:80;https=b:81;socks=c:1080`.
#[cfg(any(test, windows))]
fn from_windows(proxies: &str, except: &str) -> Rules {
    let mut rules = Rules {
        except: list(except),
        ..Rules::default()
    };
    for item in list(proxies) {
        match item.split_once('=') {
            Some(("http", proxy)) => proxy.clone_into(&mut rules.http),
            Some(("https", proxy)) => proxy.clone_into(&mut rules.https),
            Some(("socks", proxy)) => rules.any = format!("socks5://{proxy}"),
            Some(_) => {}
            None => rules.any = item,
        }
    }
    rules
}

#[cfg(windows)]
#[expect(
    unsafe_code,
    reason = "Windows tells its proxies only through this function"
)]
fn of_desktop() -> Rules {
    use std::ptr;

    use windows_sys::Win32::Foundation::GlobalFree;
    use windows_sys::Win32::Networking::WinHttp::{
        WINHTTP_CURRENT_USER_IE_PROXY_CONFIG, WinHttpGetIEProxyConfigForCurrentUser,
    };

    let mut found = WINHTTP_CURRENT_USER_IE_PROXY_CONFIG {
        fAutoDetect: 0,
        lpszAutoConfigUrl: ptr::null_mut(),
        lpszProxy: ptr::null_mut(),
        lpszProxyBypass: ptr::null_mut(),
    };
    // SAFETY: the struct is ours and valid for the call.
    if unsafe { WinHttpGetIEProxyConfigForCurrentUser(&raw mut found) } == 0 {
        return Rules::default();
    }
    let take = |text: *mut u16| {
        // SAFETY: Windows gave null or a text that ends with a zero, and it is ours to free once.
        unsafe {
            let read = crate::system::wide_text(text);
            GlobalFree(text.cast());
            read
        }
    };
    take(found.lpszAutoConfigUrl);
    from_windows(&take(found.lpszProxy), &take(found.lpszProxyBypass))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(http: &str, https: &str, any: &str, except: &[&str]) -> Rules {
        Rules {
            http: http.into(),
            https: https.into(),
            any: any.into(),
            except: except.iter().map(|item| (*item).to_owned()).collect(),
        }
    }

    #[test]
    fn variables_count_in_both_spellings() {
        let read = |name: &str| match name {
            "https_proxy" => Some("http://p:1".to_owned()),
            "ALL_PROXY" => Some("socks5://q".to_owned()),
            "NO_PROXY" => Some("a.org, .b.org".to_owned()),
            _ => None,
        };
        let expected = rules("", "http://p:1", "socks5://q", &["a.org", ".b.org"]);
        assert_eq!(from_variables(read), expected);
        let only = |name: &str| (name == "no_proxy").then(|| "a".to_owned());
        assert_eq!(from_variables(only), Rules::default());
    }

    #[test]
    fn desktops_are_understood() {
        let gnome = "org.gnome.system.proxy autoconfig-url ''
org.gnome.system.proxy ignore-hosts ['localhost', '127.0.0.0/8']
org.gnome.system.proxy mode 'manual'
org.gnome.system.proxy.ftp host ''
org.gnome.system.proxy.http enabled false
org.gnome.system.proxy.http host 'p.example'
org.gnome.system.proxy.http port 8080
org.gnome.system.proxy.https host ''
org.gnome.system.proxy.https port 0
org.gnome.system.proxy.socks host 's.example'
org.gnome.system.proxy.socks port 1080
";
        let except = ["localhost", "127.0.0.0/8"];
        let expected = rules("p.example:8080", "", "socks5://s.example:1080", &except);
        assert_eq!(from_gnome(gnome), expected);
        assert_eq!(
            from_gnome(&gnome.replace("manual", "none")),
            Rules::default()
        );

        let kde = "[General]\nProxyType=0\n[Proxy Settings]\nNoProxyFor=a.org,b.org\nProxyType=1
httpProxy=http://p.example 8080\nhttpsProxy=http://q.example:81\nsocksProxy=socks://s 1080\n[x]\n";
        let (http, https) = ("http://p.example:8080", "http://q.example:81");
        assert_eq!(
            from_kde(kde),
            rules(http, https, "socks5://s:1080", &["a.org", "b.org"])
        );

        let mac = "<dictionary> {
  ExceptionsList : <array> {
    0 : *.local
    1 : 169.254/16
  }
  ExcludeSimpleHostnames : 1
  HTTPEnable : 1
  HTTPPort : 8080
  HTTPProxy : p.example
  HTTPSEnable : 0
  HTTPSProxy : off.example
  SOCKSEnable : 0
}
";
        let except = ["*.local", "169.254/16", "<local>"];
        assert_eq!(from_mac(mac), rules("p.example:8080", "", "", &except));

        assert_eq!(
            from_windows("p:1", "<local>;*.a"),
            rules("", "", "p:1", &["<local>", "*.a"])
        );
        let each = "http=a:80;https=b:81;ftp=x:1;socks=c:1080";
        assert_eq!(
            from_windows(each, ""),
            rules("a:80", "b:81", "socks5://c:1080", &[])
        );
        assert_eq!(from_windows("", ""), Rules::default());
    }
}

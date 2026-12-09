// SPDX-License-Identifier: AGPL-3.0-or-later

//! Keeps outbound fetches of caller-supplied URLs off this machine and off
//! the local network (SSRF).
//!
//! [`is_private_or_loopback_host`] reads a host as written: `localhost` and
//! literal addresses. [`check_host`] does that and then looks a hostname up,
//! so a public-looking name that points at `127.0.0.1` or `10.0.0.5` is
//! refused too. The caller pins its HTTP client to the addresses that
//! passed, so the address checked is the address connected to.
//!
//! Until v1.2.0 only the first check existed, it compared strings, and it
//! knew one IPv6 address (`::1`, which never matched, because a URL's host
//! is written `[::1]`).
//!
//! A name that does not resolve here is refused, unless a proxy will carry
//! the request ([`proxy_resolves`]). Without a pinned address the HTTP
//! client would look the name up a second time, and a hostile DNS server
//! could fail the first lookup and answer `127.0.0.1` to the second. Behind
//! an HTTP proxy only the proxy can resolve public names, and it is the
//! proxy that connects, so that request is let through unpinned and the
//! proxy decides what is reachable.
//!
//! Every hop, redirects included, is checked and pinned by the caller
//! ([`crate::monitor_scheduler::Fetcher`]), so the address checked is the
//! address connected to on each hop.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs};

use hyper_util::client::proxy::matcher::Matcher;

/// Said when a name could not be looked up here and no proxy will look it
/// up instead, so the request was not sent.
pub(crate) const UNRESOLVED_REFUSAL: &str =
    "Jura Trace could not look up this address, so it did not connect.";

/// True for an address a caller-supplied URL must not reach: this machine,
/// a private or link-local network, or a range with no public meaning.
pub(crate) fn is_blocked_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_blocked_v4(v4),
        IpAddr::V6(v6) => is_blocked_v6(v6),
    }
}

fn is_blocked_v4(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_broadcast()
        || ip.is_multicast()
        // 0.0.0.0/8, "this network".
        || o[0] == 0
        // 100.64.0.0/10, carrier-grade NAT (RFC 6598).
        || (o[0] == 100 && (64..=127).contains(&o[1]))
}

fn is_blocked_v6(ip: Ipv6Addr) -> bool {
    // An IPv4 address written as IPv6 (`::ffff:127.0.0.1`, or the older
    // `::127.0.0.1`) is judged as the IPv4 address it is.
    if let Some(v4) = ip.to_ipv4_mapped() {
        return is_blocked_v4(v4);
    }
    let s = ip.segments();
    if s[..6] == [0, 0, 0, 0, 0, 0] && (s[6] != 0 || s[7] > 1) {
        return is_blocked_v4(Ipv4Addr::new(
            (s[6] >> 8) as u8,
            s[6] as u8,
            (s[7] >> 8) as u8,
            s[7] as u8,
        ));
    }
    ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_multicast()
        // fc00::/7, unique local.
        || (s[0] & 0xfe00) == 0xfc00
        // fe80::/10, link-local, and fec0::/10, the retired site-local range.
        || (s[0] & 0xffc0) == 0xfe80
        || (s[0] & 0xffc0) == 0xfec0
}

/// True when `host`, as written in a URL, names this machine or a private
/// or link-local address. Accepts the forms `url::Url::host_str` returns,
/// including a bracketed IPv6 literal.
///
/// A hostname that is not an address returns `false` here whatever it
/// resolves to; [`PublicOnlyResolver`] covers that.
pub(crate) fn is_private_or_loopback_host(host: &str) -> bool {
    let h = host.trim_end_matches('.').to_ascii_lowercase();
    if h == "localhost" || h.ends_with(".localhost") {
        return true;
    }
    let literal = h
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(&h);
    literal.parse::<IpAddr>().is_ok_and(is_blocked_ip)
}

/// Drop the addresses a fetch must not reach. An error if none are left.
fn public_only(host: &str, addrs: Vec<SocketAddr>) -> Result<Vec<SocketAddr>, std::io::Error> {
    let public: Vec<SocketAddr> = addrs
        .into_iter()
        .filter(|a| !is_blocked_ip(a.ip()))
        .collect();
    if public.is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            format!("{host} resolves only to local or private addresses"),
        ));
    }
    Ok(public)
}

/// What looking a host up found.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum HostCheck {
    /// This machine, or a private or link-local address. Do not fetch.
    Blocked,
    /// Public. For a hostname, the addresses to pin the client to; empty
    /// for a literal address, which needs no pin.
    Public(Vec<SocketAddr>),
    /// A hostname that did not resolve on this machine. Refused unless a
    /// proxy will carry the request; see [`pin_for`].
    Unresolved,
}

/// Why a fetch was refused before connecting.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Refused {
    /// This machine, or a private or link-local address.
    Private,
    /// The name did not resolve here and no proxy will resolve it.
    Unresolved,
}

/// The addresses to pin a request to, or why it must not be sent.
///
/// `proxied` is asked only for an unresolved name: it says whether a proxy
/// that looks names up itself will carry this request ([`proxy_resolves`]).
/// An empty pin means "no pin": a literal address, or a request the proxy
/// resolves.
pub(crate) fn pin_for(
    check: HostCheck,
    proxied: impl FnOnce() -> bool,
) -> Result<Vec<SocketAddr>, Refused> {
    match check {
        HostCheck::Blocked => Err(Refused::Private),
        HostCheck::Public(addrs) => Ok(addrs),
        HostCheck::Unresolved if proxied() => Ok(Vec::new()),
        HostCheck::Unresolved => Err(Refused::Unresolved),
    }
}

/// True when reqwest would send a request for `url` through a proxy that
/// looks the name up itself, so this machine never resolves it.
///
/// Uses the matcher reqwest 0.12 builds for every client when none is
/// configured: `ALL_PROXY`, `HTTPS_PROXY`, `HTTP_PROXY` and `NO_PROXY`
/// (either case), then the macOS or Windows system proxy settings. Read
/// fresh each time, as reqwest reads them for each client it builds.
pub(crate) fn proxy_resolves(url: &url::Url) -> bool {
    proxy_resolves_with(&Matcher::from_system(), url)
}

fn proxy_resolves_with(matcher: &Matcher, url: &url::Url) -> bool {
    let Ok(uri) = url.as_str().parse() else {
        return false;
    };
    match matcher.intercept(&uri) {
        None => false,
        // A plain SOCKS4 or SOCKS5 proxy is handed an address, so the name
        // is looked up here. reqwest is built without SOCKS today; this
        // keeps the check honest if that changes.
        Some(proxy) => !matches!(proxy.uri().scheme_str(), Some("socks4" | "socks5")),
    }
}

/// Check a URL's host before fetching from it: as written, then by lookup.
pub(crate) fn check_host(host: &str) -> HostCheck {
    check_host_with(host, |h| Ok((h, 0).to_socket_addrs()?.collect()))
}

fn check_host_with(
    host: &str,
    lookup: impl Fn(&str) -> std::io::Result<Vec<SocketAddr>>,
) -> HostCheck {
    if is_private_or_loopback_host(host) {
        return HostCheck::Blocked;
    }
    let bare = host
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(host);
    if bare.parse::<IpAddr>().is_ok() {
        return HostCheck::Public(Vec::new());
    }
    match lookup(host) {
        Err(_) => HostCheck::Unresolved,
        Ok(addrs) if addrs.is_empty() => HostCheck::Unresolved,
        Ok(addrs) => match public_only(host, addrs) {
            Ok(public) => HostCheck::Public(public),
            Err(e) => {
                log::warn!("URL fetch refused: {e}");
                HostCheck::Blocked
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_for_this_machine() {
        for host in ["localhost", "LOCALHOST", "localhost.", "app.localhost"] {
            assert!(is_private_or_loopback_host(host), "{host}");
        }
        assert!(!is_private_or_loopback_host("localhost.example.org"));
        assert!(!is_private_or_loopback_host("notlocalhost"));
    }

    #[test]
    fn ipv4_literals() {
        for host in [
            "127.0.0.1",
            "127.255.255.254",
            "0.0.0.0",
            "0.1.2.3",
            "10.0.0.1",
            "10.255.255.255",
            "172.16.0.1",
            "172.31.255.255",
            "192.168.0.1",
            "192.168.255.255",
            "169.254.0.1",
            "169.254.169.254",
            "100.64.0.1",
            "100.127.255.255",
            "224.0.0.1",
            "255.255.255.255",
        ] {
            assert!(is_private_or_loopback_host(host), "{host}");
        }
        for host in [
            "172.15.255.255",
            "172.32.0.1",
            "100.63.255.255",
            "100.128.0.1",
            "8.8.8.8",
            "93.184.216.34",
        ] {
            assert!(!is_private_or_loopback_host(host), "{host}");
        }
    }

    /// The string comparison this replaced treated any host starting `10.`
    /// as private, and so refused public names such as `10.example.org`.
    #[test]
    fn a_name_that_starts_like_an_address_is_a_name() {
        assert!(!is_private_or_loopback_host("10.example.org"));
        assert!(!is_private_or_loopback_host("192.168.example.org"));
    }

    #[test]
    fn ipv6_literals_bracketed_as_a_url_writes_them() {
        for host in [
            "[::1]",
            "::1",
            "[::]",
            "[::ffff:127.0.0.1]",
            "[::ffff:10.0.0.1]",
            "[::127.0.0.1]",
            "[fc00::1]",
            "[fd12:3456:789a::1]",
            "[fe80::1]",
            "[febf::1]",
            "[fec0::1]",
            "[ff02::1]",
        ] {
            assert!(is_private_or_loopback_host(host), "{host}");
        }
        for host in ["[2606:4700:4700::1111]", "[::ffff:8.8.8.8]", "[fe00::1]"] {
            assert!(!is_private_or_loopback_host(host), "{host}");
        }
    }

    /// What `url` hands the check for the ways of writing loopback that are
    /// not dotted decimal. If `url` stopped normalising these, this fails.
    #[test]
    fn url_normalises_the_unusual_spellings_first() {
        for raw in [
            "http://2130706433/",
            "http://0x7f.0.0.1/",
            "http://0177.0.0.1/",
            "http://127.1/",
            "http://[::1]:8300/api/v1/stats",
            "http://[0:0:0:0:0:ffff:7f00:1]/",
        ] {
            let parsed = url::Url::parse(raw).expect(raw);
            let host = parsed.host_str().expect(raw);
            assert!(is_private_or_loopback_host(host), "{raw} gave host {host}");
        }
    }

    fn addr(s: &str) -> SocketAddr {
        SocketAddr::new(s.parse().unwrap(), 0)
    }

    #[test]
    fn resolution_keeps_public_addresses_and_drops_the_rest() {
        let kept = public_only(
            "mixed.example",
            vec![addr("10.0.0.5"), addr("93.184.216.34"), addr("::1")],
        )
        .unwrap();
        assert_eq!(kept, vec![addr("93.184.216.34")]);
    }

    #[test]
    fn a_name_resolving_only_to_private_addresses_is_refused() {
        let err =
            public_only("intranet.example", vec![addr("127.0.0.1"), addr("fd00::1")]).unwrap_err();
        assert!(err.to_string().contains("intranet.example"), "{err}");
        assert!(public_only("empty.example", vec![]).is_err());
    }

    #[test]
    fn a_public_name_pointing_at_a_private_address_is_blocked() {
        let to = |ips: &'static [&'static str]| {
            move |_: &str| Ok(ips.iter().map(|ip| addr(ip)).collect::<Vec<_>>())
        };
        assert_eq!(
            check_host_with("rebind.example.org", to(&["127.0.0.1"])),
            HostCheck::Blocked
        );
        assert_eq!(
            check_host_with("metadata.example.org", to(&["169.254.169.254", "fd00::1"])),
            HostCheck::Blocked
        );
        assert_eq!(
            check_host_with("cdn.example.org", to(&["93.184.216.34", "10.0.0.5"])),
            HostCheck::Public(vec![addr("93.184.216.34")])
        );
    }

    #[test]
    fn literals_and_local_names_are_decided_without_a_lookup() {
        let never = |h: &str| -> std::io::Result<Vec<SocketAddr>> { panic!("looked up {h}") };
        assert_eq!(check_host_with("localhost", never), HostCheck::Blocked);
        assert_eq!(check_host_with("[::1]", never), HostCheck::Blocked);
        assert_eq!(check_host_with("192.168.1.10", never), HostCheck::Blocked);
        assert_eq!(check_host_with("8.8.8.8", never), HostCheck::Public(vec![]));
        assert_eq!(
            check_host_with("[2606:4700:4700::1111]", never),
            HostCheck::Public(vec![])
        );
    }

    #[test]
    fn a_name_that_does_not_resolve_here_is_reported_unresolved() {
        let fails = |_: &str| Err(std::io::Error::other("no such host"));
        assert_eq!(
            check_host_with("only-the-proxy-knows.example", fails),
            HostCheck::Unresolved
        );
        let empty = |_: &str| Ok(Vec::new());
        assert_eq!(
            check_host_with("empty.example", empty),
            HostCheck::Unresolved
        );
    }

    fn public_pin() -> Vec<SocketAddr> {
        vec![addr("93.184.216.34")]
    }

    #[test]
    fn unresolved_with_no_proxy_is_refused() {
        assert_eq!(
            pin_for(HostCheck::Unresolved, || false),
            Err(Refused::Unresolved)
        );
    }

    #[test]
    fn unresolved_behind_a_proxy_is_sent_unpinned() {
        assert_eq!(pin_for(HostCheck::Unresolved, || true), Ok(Vec::new()));
    }

    #[test]
    fn blocked_is_refused_whatever_the_proxy() {
        let never = || -> bool { panic!("asked about a proxy for a blocked host") };
        assert_eq!(pin_for(HostCheck::Blocked, never), Err(Refused::Private));
    }

    #[test]
    fn public_addresses_are_pinned_whatever_the_proxy() {
        let never = || -> bool { panic!("asked about a proxy for a public host") };
        assert_eq!(
            pin_for(HostCheck::Public(public_pin()), never),
            Ok(public_pin())
        );
        assert_eq!(
            pin_for(HostCheck::Public(Vec::new()), never),
            Ok(Vec::new())
        );
    }

    fn u(s: &str) -> url::Url {
        url::Url::parse(s).unwrap()
    }

    #[test]
    fn no_proxy_configured_means_no_proxy() {
        let none = Matcher::builder().build();
        assert!(!proxy_resolves_with(&none, &u("https://example.org/a.jpg")));
        assert!(!proxy_resolves_with(&none, &u("http://example.org/a.jpg")));
    }

    #[test]
    fn a_proxy_for_the_scheme_applies() {
        let m = Matcher::builder().https("http://proxy.corp:3128").build();
        assert!(proxy_resolves_with(&m, &u("https://example.org/a.jpg")));
        // HTTPS_PROXY alone does not carry plain http.
        assert!(!proxy_resolves_with(&m, &u("http://example.org/a.jpg")));
        let all = Matcher::builder().all("http://proxy.corp:3128").build();
        assert!(proxy_resolves_with(&all, &u("http://example.org/a.jpg")));
    }

    #[test]
    fn no_proxy_exempts_a_host_so_it_is_resolved_here() {
        let m = Matcher::builder()
            .all("http://proxy.corp:3128")
            .no("intranet.example, .internal.example")
            .build();
        assert!(!proxy_resolves_with(&m, &u("https://intranet.example/x")));
        assert!(!proxy_resolves_with(&m, &u("https://a.internal.example/x")));
        assert!(proxy_resolves_with(&m, &u("https://example.org/x")));
    }

    #[test]
    fn a_socks_proxy_that_resolves_locally_does_not_count() {
        let local = Matcher::builder().all("socks5://127.0.0.1:1080").build();
        assert!(!proxy_resolves_with(&local, &u("https://example.org/x")));
        let remote = Matcher::builder().all("socks5h://127.0.0.1:1080").build();
        assert!(proxy_resolves_with(&remote, &u("https://example.org/x")));
    }

    /// The real lookup, on the one name every machine resolves without a
    /// network. It is blocked by name before any lookup; this checks the
    /// wiring of `check_host` itself.
    #[test]
    fn check_host_uses_the_system_lookup() {
        assert_eq!(check_host("localhost"), HostCheck::Blocked);
        assert_eq!(check_host("127.0.0.1"), HostCheck::Blocked);
    }
}

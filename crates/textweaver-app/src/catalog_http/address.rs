//! Addresses: only `http` and `https` (R1), their origins, the private
//! ranges of R4, and the joining of a redirect's `Location` to the
//! address it came from. Pure: no socket here.
//!
//! Addresses are read and joined by the `url` crate only, as the catalog
//! crate reads a page's links, so the two never disagree about where a
//! link leads (a backslash, an encoded dot, `http:g`). Like the catalog
//! crate, a backslash is refused outright rather than read as a slash.

use std::fmt;
use std::net::{IpAddr, Ipv4Addr};

use url::Url;

use super::auth::Secret;
use super::net::Uri;

/// The longest address the client takes.
const MAX_ADDRESS: usize = 8 * 1024;

/// An address the client may request: `http` or `https`, with a host,
/// and nothing else.
///
/// It may hold a key (Kavita's form, R2), so its debug form shows only
/// the scheme and host, it has no `Display`, and its full text is
/// reached only through [`Address::expose`]. Where an address must be
/// shown to the reader, [`Address::host`] is what is shown.
#[derive(Clone, PartialEq, Eq)]
pub struct Address {
    url: Url,
    uri: Uri,
    secret: bool,
}

/// Why an address was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddressError {
    /// Not `http` or `https` (a file, a share, `javascript:`, `data:`,
    /// or no scheme).
    Scheme,
    /// A control character, a space, a backslash, or more than 8 KiB.
    Characters,
    /// No host, or a host and port that do not parse.
    Host,
    /// A user name or password inside the address: they go in the
    /// server's fields, never in an address the client sends.
    UserInfo,
}

/// True for text no address may hold: a control character, any space,
/// or a backslash (which the web's address rules read as a slash, and
/// which on Windows names a share). Also too long.
fn bad_text(text: &str) -> bool {
    text.len() > MAX_ADDRESS
        || text
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
}

impl Address {
    /// Reads an address. Only `http` and `https` pass (R1).
    pub fn parse(text: &str) -> Result<Address, AddressError> {
        Address::parse_with(text, false)
    }

    /// Reads an address that holds a key (R2): the same checks, and it
    /// is marked secret.
    pub fn parse_secret(text: &Secret) -> Result<Address, AddressError> {
        Address::parse_with(text.expose(), true)
    }

    fn parse_with(text: &str, secret: bool) -> Result<Address, AddressError> {
        if bad_text(text) {
            return Err(AddressError::Characters);
        }
        let url = Url::parse(text).map_err(|e| match e {
            url::ParseError::RelativeUrlWithoutBase => AddressError::Scheme,
            _ => AddressError::Host,
        })?;
        Address::from_url(url, secret)
    }

    /// Checks a parsed address: the scheme, no user name, a host; the
    /// fragment, never sent, is dropped.
    fn from_url(mut url: Url, secret: bool) -> Result<Address, AddressError> {
        if url.scheme() != "http" && url.scheme() != "https" {
            return Err(AddressError::Scheme);
        }
        if !url.username().is_empty() || url.password().is_some() {
            return Err(AddressError::UserInfo);
        }
        if url.host_str().is_none_or(|h| h.is_empty() || h == "[]") {
            return Err(AddressError::Host);
        }
        // No catalog lives at an unspecified, broadcast or multicast
        // address, and 0.0.0.0 can reach the computer itself.
        let literal = match url.host() {
            Some(url::Host::Ipv4(v4)) => Some(IpAddr::V4(v4)),
            Some(url::Host::Ipv6(v6)) => Some(IpAddr::V6(v6)),
            _ => None,
        };
        if literal.is_some_and(is_unusable_ip) {
            return Err(AddressError::Host);
        }
        url.set_fragment(None);
        if url.as_str().len() > MAX_ADDRESS {
            return Err(AddressError::Characters);
        }
        let uri: Uri = url.as_str().parse().map_err(|_| AddressError::Host)?;
        Ok(Address { url, uri, secret })
    }

    /// True for `https`.
    pub fn is_https(&self) -> bool {
        self.url.scheme() == "https"
    }

    /// True when the address holds a key (R2).
    pub fn is_secret(&self) -> bool {
        self.secret
    }

    /// The host name, lower-cased, without the brackets of an IPv6
    /// address: what is shown where an address must be shown.
    pub fn host(&self) -> String {
        let host = self.url.host_str().unwrap_or("");
        host.trim_start_matches('[')
            .trim_end_matches(']')
            .to_ascii_lowercase()
    }

    /// The port, the scheme's own when none is written.
    pub fn port(&self) -> u16 {
        self.url
            .port_or_known_default()
            .unwrap_or(if self.is_https() { 443 } else { 80 })
    }

    /// The scheme, host and port: the unit sign-in is limited to.
    pub fn origin(&self) -> Origin {
        Origin {
            https: self.is_https(),
            host: self.host(),
            port: self.port(),
        }
    }

    /// The path and query, as sent on the request line (Digest's `uri`).
    pub(super) fn path_and_query(&self) -> &str {
        self.uri.path_and_query().map_or("/", |p| p.as_str())
    }

    /// Every part of the address that may hold a key, as written (all
    /// decoding is left to the caller, so a `+` stays a `+`): each path
    /// segment after the host; each query part's name and value (a part
    /// with no `=` is taken whole); and the whole query. Empty parts are
    /// left out.
    pub(super) fn key_candidates(&self) -> Vec<String> {
        let mut parts: Vec<String> = self
            .url
            .path_segments()
            .map(|s| s.filter(|p| !p.is_empty()).map(str::to_owned).collect())
            .unwrap_or_default();
        if let Some(query) = self.url.query() {
            for part in query.split('&') {
                match part.split_once('=') {
                    Some((name, value)) => {
                        parts.push(name.to_owned());
                        parts.push(value.to_owned());
                    }
                    None => parts.push(part.to_owned()),
                }
            }
            parts.push(query.to_owned());
        }
        parts.retain(|p| !p.is_empty());
        parts
    }

    /// The full address, for the moment of a request, or for the catalog
    /// parser to resolve a page's links against. Never shown or logged.
    pub fn expose(&self) -> String {
        self.url.as_str().to_owned()
    }

    pub(super) fn uri(&self) -> &Uri {
        &self.uri
    }

    /// The address a redirect's `Location` names, joined to this one by
    /// the `url` crate, as the catalog crate joins a page's links. It
    /// keeps this address's secret mark, so a key carried on is never
    /// shown. An error when the result is not an address the client may
    /// request.
    pub fn join(&self, reference: &str) -> Result<Address, AddressError> {
        if bad_text(reference) {
            return Err(AddressError::Characters);
        }
        let joined = self.url.join(reference).map_err(|_| AddressError::Host)?;
        Address::from_url(joined, self.secret)
    }
}

impl fmt::Debug for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Address({}://{}{})",
            if self.is_https() { "https" } else { "http" },
            self.host(),
            if self.secret { ", secret" } else { "" }
        )
    }
}

/// A scheme, host and port.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Origin {
    /// `https` rather than `http`.
    pub https: bool,
    /// The host, lower-cased, without IPv6 brackets.
    pub host: String,
    /// The port, the scheme's own when none was written.
    pub port: u16,
}

/// True for an address on a private network as R4 defines it: loopback,
/// the three private IPv4 ranges, link-local, the shared range
/// 100.64.0.0/10, unique-local IPv6. Also the unspecified, broadcast
/// and multicast addresses, which no catalog lives at; the old IPv6
/// site-local range fec0::/10; and an IPv4 address inside IPv6 (mapped,
/// compatible, NAT64's 64:ff9b::/96, or 6to4's 2002::/16) by its IPv4
/// rule.
pub fn is_private_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let o = v4.octets();
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_broadcast()
                || v4.is_multicast()
                || (o[0] == 100 && (o[1] & 0xc0) == 64)
                || o[0] == 0
        }
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return is_private_ip(IpAddr::V4(v4));
            }
            let s = v6.segments();
            // The deprecated IPv4-compatible form, ::a.b.c.d.
            if s[..6].iter().all(|&x| x == 0)
                && !v6.is_loopback()
                && !v6.is_unspecified()
                && let Some(v4) = v6.to_ipv4()
            {
                return is_private_ip(IpAddr::V4(v4));
            }
            // NAT64: 64:ff9b::a.b.c.d.
            if s[..6] == [0x64, 0xff9b, 0, 0, 0, 0] {
                return is_private_ip(IpAddr::V4(embedded_v4(s[6], s[7])));
            }
            // 6to4: 2002:aabb:ccdd::.
            if s[0] == 0x2002 {
                return is_private_ip(IpAddr::V4(embedded_v4(s[1], s[2])));
            }
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (s[0] & 0xfe00) == 0xfc00
                || (s[0] & 0xffc0) == 0xfe80
                || (s[0] & 0xffc0) == 0xfec0
        }
    }
}

/// True for an address no server lives at: unspecified (0.0.0.0, `::`),
/// broadcast, or multicast, also inside an IPv4-mapped IPv6 address.
/// Never a server address, written or looked up.
pub fn is_unusable_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_unspecified() || v4.is_broadcast() || v4.is_multicast() || v4.octets()[0] == 0
        }
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => is_unusable_ip(IpAddr::V4(v4)),
            None => v6.is_unspecified() || v6.is_multicast(),
        },
    }
}

fn embedded_v4(high: u16, low: u16) -> Ipv4Addr {
    let [a, b] = high.to_be_bytes();
    let [c, d] = low.to_be_bytes();
    Ipv4Addr::new(a, b, c, d)
}

/// True for a host that is private by its name or its literal address,
/// before any lookup: `localhost`, a name under `.localhost`, or a
/// private address written out.
pub fn is_private_host(host: &str) -> bool {
    let host = host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .trim_end_matches('.')
        .to_ascii_lowercase();
    if host == "localhost" || host.ends_with(".localhost") {
        return true;
    }
    host.parse::<IpAddr>().is_ok_and(is_private_ip)
}

/// True when a saved server is on the home network by the address the
/// reader wrote (B4): its host is a private address written out,
/// `localhost`, or a name under `.localhost`. A name is never home by
/// what its lookup answers; the app sets
/// [`ServerConfig::home`](super::ServerConfig::home) for it only after
/// the reader's yes to the home-network question for this server.
pub fn home_as_written(address: &Address) -> bool {
    let host = address.host();
    !host.parse::<IpAddr>().is_ok_and(is_unusable_ip) && is_private_host(&host)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_http_and_https_pass() {
        assert!(Address::parse("https://books.example/opds").is_ok());
        assert!(Address::parse("HTTP://books.example").is_ok());
        for bad in [
            "file:///C:/books",
            "file://server/share/book.epub",
            "javascript:alert(1)",
            "data:text/html,hi",
            "ftp://books.example/a",
            "opds://books.example/",
            "books.example/opds",
            "/books/a.epub",
            "C:/books/a.epub",
            "mailto:a@example.org",
        ] {
            assert_eq!(Address::parse(bad), Err(AddressError::Scheme), "{bad}");
        }
        for bad in [
            "https://books.example/a\nb",
            "https://books.example/a b",
            "https://books.example/a\tb",
            "https://books.example\\a",
            " https://books.example/",
        ] {
            assert_eq!(
                Address::parse(bad),
                Err(AddressError::Characters),
                "{bad:?}"
            );
        }
        // Text outside ASCII is percent-encoded, as the catalog crate does.
        assert!(
            Address::parse("https://books.example/\u{e9}")
                .unwrap()
                .expose()
                .ends_with("/%C3%A9")
        );
        assert_eq!(Address::parse("https://"), Err(AddressError::Host));
        assert_eq!(
            Address::parse("https://ada:pw@books.example/"),
            Err(AddressError::UserInfo)
        );
        assert_eq!(
            Address::parse("https://ada@books.example/"),
            Err(AddressError::UserInfo)
        );
    }

    #[test]
    fn an_address_shows_its_host_only() {
        let key = Secret::new("https://Books.Example:8443/api/opds/0123-secret-key");
        let a = Address::parse_secret(&key).unwrap();
        assert!(a.is_secret());
        assert_eq!(a.host(), "books.example");
        assert_eq!(a.port(), 8443);
        assert_eq!(a.key_candidates(), ["api", "opds", "0123-secret-key"]);
        let shown = format!("{a:?}");
        assert!(!shown.contains("secret-key"), "{shown}");
        assert!(a.expose().contains("secret-key"));
        let plain = Address::parse("http://[2001:db8::1]/opds#frag").unwrap();
        assert_eq!(plain.host(), "2001:db8::1");
        assert_eq!(plain.port(), 80);
        assert!(!plain.expose().contains("frag"));
    }

    #[test]
    fn origins_compare_scheme_host_and_port() {
        let a = Address::parse("https://books.example/opds").unwrap();
        let b = Address::parse("https://BOOKS.example:443/other").unwrap();
        let c = Address::parse("http://books.example/opds").unwrap();
        let d = Address::parse("https://books.example:8443/opds").unwrap();
        assert_eq!(a.origin(), b.origin());
        assert_ne!(a.origin(), c.origin());
        assert_ne!(a.origin(), d.origin());
    }

    #[test]
    fn private_ranges_are_those_of_r4() {
        for private in [
            "127.0.0.1",
            "127.255.0.9",
            "10.1.2.3",
            "172.16.0.1",
            "172.31.255.255",
            "192.168.1.20",
            "169.254.3.4",
            "100.64.0.1",
            "100.127.255.255",
            "0.0.0.0",
            "255.255.255.255",
            "::1",
            "::",
            "fc00::1",
            "fd12:3456::1",
            "fe80::1",
            "febf::1",
            "fec0::1",
            "::ffff:192.168.1.1",
            "::ffff:127.0.0.1",
            "::10.0.0.1",
            "64:ff9b::c0a8:101",
            "64:ff9b::7f00:1",
            "2002:c0a8:101::1",
            "2002:a00:1::",
        ] {
            let ip: IpAddr = private.parse().unwrap();
            assert!(is_private_ip(ip), "{private}");
        }
        for public in [
            "192.0.2.1",
            "198.51.100.7",
            "203.0.113.9",
            "172.15.255.255",
            "172.32.0.0",
            "100.63.255.255",
            "100.128.0.0",
            "2001:db8::1",
            "::ffff:203.0.113.9",
            "64:ff9b::cb00:7109",
            "2002:cb00:7109::1",
        ] {
            let ip: IpAddr = public.parse().unwrap();
            assert!(!is_private_ip(ip), "{public}");
        }
        assert!(is_private_host("localhost"));
        assert!(is_private_host("LOCALHOST."));
        assert!(is_private_host("shelf.localhost"));
        assert!(is_private_host("[::1]"));
        assert!(is_private_host("192.168.0.4"));
        assert!(!is_private_host("books.example"));
        assert!(!is_private_host("203.0.113.9"));
        // The web's address rules read the short forms of an IPv4
        // address, so the host the client checks is the address itself.
        for short in ["http://0x7f.1/", "http://2130706433/", "http://0177.0.0.1/"] {
            let a = Address::parse(short).unwrap();
            assert_eq!(a.host(), "127.0.0.1", "{short}");
            assert!(is_private_host(&a.host()), "{short}");
        }
    }

    /// RFC 3986, section 5.4: the normal and abnormal examples that stay
    /// within http, joined by the `url` crate.
    #[test]
    fn locations_join_as_rfc_3986_says() {
        let base = Address::parse("http://a/b/c/d;p?q").unwrap();
        for (reference, expected) in [
            ("g", "http://a/b/c/g"),
            ("./g", "http://a/b/c/g"),
            ("g/", "http://a/b/c/g/"),
            ("/g", "http://a/g"),
            ("//g", "http://g/"),
            ("?y", "http://a/b/c/d;p?y"),
            ("g?y", "http://a/b/c/g?y"),
            ("#s", "http://a/b/c/d;p?q"),
            ("g#s", "http://a/b/c/g"),
            (";x", "http://a/b/c/;x"),
            ("", "http://a/b/c/d;p?q"),
            (".", "http://a/b/c/"),
            ("./", "http://a/b/c/"),
            ("..", "http://a/b/"),
            ("../", "http://a/b/"),
            ("../g", "http://a/b/g"),
            ("../..", "http://a/"),
            ("../../g", "http://a/g"),
            ("../../../g", "http://a/g"),
            ("/./g", "http://a/g"),
            ("/../g", "http://a/g"),
            ("g.", "http://a/b/c/g."),
            ("..g", "http://a/b/c/..g"),
            ("./../g", "http://a/b/g"),
            ("g/../h", "http://a/b/c/h"),
            ("g;x=1/../y", "http://a/b/c/y"),
            ("https://other.example/x/../y", "https://other.example/y"),
            // Where the web's rules and the strict RFC differ, the
            // catalog crate's answer: an encoded dot is a dot, and
            // `http:g` is a path on the same host.
            ("%2e%2e/g", "http://a/b/g"),
            ("http:g", "http://a/b/c/g"),
        ] {
            assert_eq!(
                base.join(reference).map(|a| a.expose()).as_deref(),
                Ok(expected),
                "{reference}"
            );
        }
        // A backslash is refused, never read as a slash to another host.
        for bad in ["/\\evil.example/x", "\\\\evil.example\\x", "a\\b"] {
            assert_eq!(base.join(bad), Err(AddressError::Characters), "{bad}");
        }
    }

    #[test]
    fn a_joined_address_is_checked_and_keeps_its_secret_mark() {
        let a = Address::parse_secret(&Secret::new("https://books.example/api/opds/key/")).unwrap();
        let next = a.join("all?page=2").unwrap();
        assert!(next.is_secret());
        assert!(next.expose().ends_with("/api/opds/key/all?page=2"));
        assert_eq!(a.join("file:///etc/passwd"), Err(AddressError::Scheme));
        assert_eq!(a.join("javascript:x"), Err(AddressError::Scheme));
        assert_eq!(
            a.join("https://ada@other.example/"),
            Err(AddressError::UserInfo)
        );
        assert_eq!(
            a.join("http://other.example/b").unwrap().origin().host,
            "other.example"
        );
    }

    #[test]
    fn home_is_decided_by_the_address_as_written_only() {
        for home in [
            "http://192.168.1.20:8080/opds",
            "http://10.1/opds",
            "http://localhost:2283/opds",
            "http://shelf.localhost/opds",
            "http://[fd00::5]/opds",
            "https://127.0.0.1/opds",
        ] {
            assert!(home_as_written(&Address::parse(home).unwrap()), "{home}");
        }
        for public in [
            "https://books.example/opds",
            "http://nas.example:8080/opds",
            "http://192.0.2.10/opds",
            "http://[2001:db8::1]/opds",
        ] {
            assert!(
                !home_as_written(&Address::parse(public).unwrap()),
                "{public}"
            );
        }
    }

    #[test]
    fn every_path_segment_and_query_value_is_a_key_candidate() {
        let a = Address::parse("https://books.example/api/abc%20def/opds/?k=v1&apiKey=z%2Fy&e=")
            .unwrap();
        assert_eq!(
            a.key_candidates(),
            [
                "api",
                "abc%20def",
                "opds",
                "k",
                "v1",
                "apiKey",
                "z%2Fy",
                "e",
                "k=v1&apiKey=z%2Fy&e="
            ]
        );
        // A plus stays a plus, and a bare query is taken whole.
        let plus = Address::parse("https://srv.example/opds?apikey=Ab+cd9Ef0").unwrap();
        assert!(plus.key_candidates().contains(&"Ab+cd9Ef0".to_string()));
        let bare = Address::parse("https://srv.example/catalogue/opds?0f3c9a77abcdef").unwrap();
        assert!(
            bare.key_candidates()
                .contains(&"0f3c9a77abcdef".to_string())
        );
    }

    #[test]
    fn addresses_no_server_lives_at_are_refused_and_never_home() {
        for bad in [
            "http://0.0.0.0/opds",
            "http://0.1.2.3/opds",
            "http://[::]/opds",
            "http://[::ffff:0.0.0.0]/opds",
            "http://255.255.255.255/opds",
            "http://224.0.0.1/opds",
            "http://[ff02::1]/opds",
        ] {
            assert_eq!(Address::parse(bad), Err(AddressError::Host), "{bad}");
        }
        let a = Address::parse("http://192.168.1.20/opds").unwrap();
        assert_eq!(a.join("http://0.0.0.0:8080/x"), Err(AddressError::Host));
        for ip in ["0.0.0.0", "::", "224.0.0.1"] {
            assert!(is_unusable_ip(ip.parse().unwrap()), "{ip}");
        }
        assert!(!is_unusable_ip("127.0.0.1".parse().unwrap()));
    }
}

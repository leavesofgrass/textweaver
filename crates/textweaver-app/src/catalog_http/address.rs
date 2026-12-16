//! Addresses: only `http` and `https` (R1), their origins, the private
//! ranges of R4, and the joining of a redirect's `Location` to the
//! address it came from (RFC 3986, section 5.2). Pure: no socket here.

use std::fmt;
use std::net::IpAddr;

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
    uri: Uri,
    secret: bool,
}

/// Why an address was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddressError {
    /// Not `http` or `https` (a file, a share, `javascript:`, `data:`,
    /// or no scheme).
    Scheme,
    /// A control character, a space, or more than 8 KiB.
    Characters,
    /// No host, or a host and port that do not parse.
    Host,
    /// A user name or password inside the address: they go in the
    /// server's fields, never in an address the client sends.
    UserInfo,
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
        if text.len() > MAX_ADDRESS
            || text
                .chars()
                .any(|c| c.is_control() || c.is_whitespace() || !c.is_ascii())
        {
            // A non-ASCII address is refused too: whoever made it (the
            // catalog parser's resolver) percent-encodes.
            return Err(AddressError::Characters);
        }
        let colon = text.find(':').ok_or(AddressError::Scheme)?;
        let scheme = text[..colon].to_ascii_lowercase();
        if scheme != "http" && scheme != "https" {
            return Err(AddressError::Scheme);
        }
        let rest = &text[colon + 1..];
        let Some(after) = rest.strip_prefix("//") else {
            return Err(AddressError::Host);
        };
        let authority_end = after.find(['/', '?', '#']).unwrap_or(after.len());
        let authority = &after[..authority_end];
        if authority.contains('@') {
            return Err(AddressError::UserInfo);
        }
        if authority.is_empty() {
            return Err(AddressError::Host);
        }
        // The fragment is never sent.
        let without_fragment = match text.find('#') {
            Some(i) => &text[..i],
            None => text,
        };
        let normalized = format!("{scheme}{}", &without_fragment[colon..]);
        let uri: Uri = normalized.parse().map_err(|_| AddressError::Host)?;
        let host = uri.host().unwrap_or("");
        if host.is_empty() || host == "[]" {
            return Err(AddressError::Host);
        }
        Ok(Address { uri, secret })
    }

    /// True for `https`.
    pub fn is_https(&self) -> bool {
        self.uri.scheme_str() == Some("https")
    }

    /// True when the address holds a key (R2).
    pub fn is_secret(&self) -> bool {
        self.secret
    }

    /// The host name, lower-cased, without the brackets of an IPv6
    /// address: what is shown where an address must be shown.
    pub fn host(&self) -> String {
        let host = self.uri.host().unwrap_or("");
        host.trim_start_matches('[')
            .trim_end_matches(']')
            .to_ascii_lowercase()
    }

    /// The port, the scheme's own when none is written.
    pub fn port(&self) -> u16 {
        self.uri
            .port_u16()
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

    /// The full address, for the moment of a request, or for the catalog
    /// parser to resolve a page's links against. Never shown or logged.
    pub fn expose(&self) -> String {
        self.uri.to_string()
    }

    pub(super) fn uri(&self) -> &Uri {
        &self.uri
    }

    /// The address a redirect's `Location` names, joined to this one
    /// (RFC 3986, section 5.2.2). It keeps this address's secret mark,
    /// so a key carried on is never shown. An error when the result is
    /// not an address the client may request.
    pub fn join(&self, reference: &str) -> Result<Address, AddressError> {
        let joined = join_reference(&self.expose(), reference).ok_or(AddressError::Host)?;
        Address::parse_with(&joined, self.secret)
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
/// and multicast addresses, which no catalog lives at, and an IPv4
/// address inside IPv6 (mapped or compatible) by its IPv4 rule.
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
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (s[0] & 0xfe00) == 0xfc00
                || (s[0] & 0xffc0) == 0xfe80
        }
    }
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

/// Joins a reference to a base address, as RFC 3986 section 5.2.2 says,
/// with the fragment dropped. `None` when the base has no scheme.
fn join_reference(base: &str, reference: &str) -> Option<String> {
    let reference = match reference.find('#') {
        Some(i) => &reference[..i],
        None => reference,
    };
    let (b_scheme, b_rest) = base.split_once(':')?;
    let (b_authority, b_path, b_query) = split_hier(b_rest);
    // A scheme of its own: letters first, then letters, digits, + - .
    if let Some(colon) = reference.find(':') {
        let head = &reference[..colon];
        if !head.is_empty()
            && head.starts_with(|c: char| c.is_ascii_alphabetic())
            && head
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
        {
            let (r_authority, r_path, r_query) = split_hier(&reference[colon + 1..]);
            return Some(assemble(
                head,
                r_authority,
                &remove_dot_segments(r_path),
                r_query,
            ));
        }
    }
    let (r_authority, r_path, r_query) = split_hier(reference);
    if r_authority.is_some() {
        return Some(assemble(
            b_scheme,
            r_authority,
            &remove_dot_segments(r_path),
            r_query,
        ));
    }
    if r_path.is_empty() {
        let query = if r_query.is_some() { r_query } else { b_query };
        return Some(assemble(b_scheme, b_authority, b_path, query));
    }
    let path = if r_path.starts_with('/') {
        remove_dot_segments(r_path)
    } else {
        let merged = if b_authority.is_some() && b_path.is_empty() {
            format!("/{r_path}")
        } else {
            match b_path.rfind('/') {
                Some(i) => format!("{}{}", &b_path[..=i], r_path),
                None => r_path.to_string(),
            }
        };
        remove_dot_segments(&merged)
    };
    Some(assemble(b_scheme, b_authority, &path, r_query))
}

/// Splits what follows a scheme's colon into authority, path and query.
fn split_hier(text: &str) -> (Option<&str>, &str, Option<&str>) {
    let (before_query, query) = match text.find('?') {
        Some(i) => (&text[..i], Some(&text[i + 1..])),
        None => (text, None),
    };
    if let Some(after) = before_query.strip_prefix("//") {
        let end = after.find('/').unwrap_or(after.len());
        (Some(&after[..end]), &after[end..], query)
    } else {
        (None, before_query, query)
    }
}

fn assemble(scheme: &str, authority: Option<&str>, path: &str, query: Option<&str>) -> String {
    let mut out = format!("{scheme}:");
    if let Some(a) = authority {
        out.push_str("//");
        out.push_str(a);
    }
    out.push_str(path);
    if let Some(q) = query {
        out.push('?');
        out.push_str(q);
    }
    out
}

/// RFC 3986, section 5.2.4.
fn remove_dot_segments(path: &str) -> String {
    let mut input = path.to_string();
    let mut output = String::new();
    while !input.is_empty() {
        if let Some(rest) = input.strip_prefix("../") {
            input = rest.to_string();
        } else if let Some(rest) = input.strip_prefix("./") {
            input = rest.to_string();
        } else if input.starts_with("/./") {
            input = input[2..].to_string();
        } else if input == "/." {
            input = "/".to_string();
        } else if input.starts_with("/../") || input == "/.." {
            input = if input == "/.." {
                "/".to_string()
            } else {
                input[3..].to_string()
            };
            match output.rfind('/') {
                Some(i) => output.truncate(i),
                None => output.clear(),
            }
        } else if input == "." || input == ".." {
            input.clear();
        } else {
            let start = usize::from(input.starts_with('/'));
            let end = input[start..].find('/').map_or(input.len(), |i| i + start);
            output.push_str(&input[..end]);
            input = input[end..].to_string();
        }
    }
    output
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
        assert_eq!(
            Address::parse("https://books.example/a\nb"),
            Err(AddressError::Characters)
        );
        assert_eq!(
            Address::parse("https://books.example/a b"),
            Err(AddressError::Characters)
        );
        assert_eq!(
            Address::parse("https://books.example/\u{e9}"),
            Err(AddressError::Characters)
        );
        assert_eq!(Address::parse("https:///path"), Err(AddressError::Host));
        assert_eq!(Address::parse("https:books"), Err(AddressError::Host));
        assert_eq!(
            Address::parse("https://ada:pw@books.example/"),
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
            "::ffff:192.168.1.1",
            "::ffff:127.0.0.1",
            "::10.0.0.1",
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
            "fec0::1",
            "::ffff:203.0.113.9",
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
    }

    /// RFC 3986, section 5.4: the normal and abnormal examples that stay
    /// within http.
    #[test]
    fn locations_join_as_rfc_3986_says() {
        let base = "http://a/b/c/d;p?q";
        for (reference, expected) in [
            ("g", "http://a/b/c/g"),
            ("./g", "http://a/b/c/g"),
            ("g/", "http://a/b/c/g/"),
            ("/g", "http://a/g"),
            ("//g", "http://g"),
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
        ] {
            assert_eq!(
                join_reference(base, reference).as_deref(),
                Some(expected),
                "{reference}"
            );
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
            a.join("http://other.example/b").unwrap().origin().host,
            "other.example"
        );
    }
}

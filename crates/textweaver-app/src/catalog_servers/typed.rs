//! An address as the reader typed or pasted it into the server form (A2,
//! R2), read forgivingly:
//!
//! - no scheme: `https://` is tried first ([`Typed::guessed_scheme`]; the
//!   form asks before trying `http://`);
//! - `opds://` is read as `https://`;
//! - a doubled scheme (`https://https://`) is refused;
//! - `user:password@host` is taken apart: the name and password go to
//!   their fields and the address keeps neither;
//! - a trailing slash is kept for a catalog address and removed from a
//!   sync address;
//! - a path or query that looks like a key (Kavita's `/api/opds/<key>`)
//!   makes the address secret, and where the key sits in the path is
//!   noted ([`Typed::key_segment`]), never the key itself.
//!
//! Nothing here keeps, logs or says the address.

use textweaver_components::credentials;

use crate::catalog_http::{Address, AddressError, Secret};

/// An address read from the form.
pub(crate) struct Typed {
    /// The address to save or request, with no user name or password.
    pub(crate) address: String,
    /// No scheme was typed: `https://` was put in front.
    pub(crate) guessed_scheme: bool,
    /// A user name that was inside the address.
    pub(crate) user: Option<String>,
    /// A password that was inside the address.
    pub(crate) password: Option<String>,
    /// The address holds a key (R2): kept in the credential store, shown
    /// only by its host name.
    pub(crate) secret: bool,
    /// Where the key sits among the path's segments that are not empty,
    /// from 1; 0 when not known (the key is in the query, say).
    pub(crate) key_segment: u32,
}

impl Typed {
    /// The address as the client takes it: marked secret when it holds a
    /// key.
    pub(crate) fn client_address(&self) -> Result<Address, AddressError> {
        if self.secret {
            Address::parse_secret(&Secret::new(self.address.clone()))
        } else {
            Address::parse(&self.address)
        }
    }

    /// The host name: the only part ever shown.
    pub(crate) fn host(&self) -> String {
        self.client_address().map(|a| a.host()).unwrap_or_default()
    }
}

impl std::fmt::Debug for Typed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Typed(hidden)")
    }
}

/// Why an address typed in the form cannot be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TypedProblem {
    /// Not a web address.
    Bad,
    /// Two schemes, one after the other.
    Doubled,
    /// The starter list's `HOST` or `KEY` is still in it.
    Placeholder,
    /// A catalog address holds a key somewhere other than the end of its
    /// path (a query, a middle part): it cannot be kept out of titles and
    /// links safely (R2), so it is refused.
    KeyUnsafe,
    /// Longer than the credential store keeps
    /// ([`credentials::PASSWORD_MAX_CHARS`] characters).
    TooLong,
}

/// A fingerprint of `address`'s origin, its scheme, host and port: a
/// SHA-256 hash, never the address. `None` when it is not a web address.
/// What every consent, the key's place and a saved password are bound to
/// (crate::catalog_servers).
pub(crate) fn origin_print(address: &str) -> Option<String> {
    let url = url::Url::parse(address).ok()?;
    let host = url.host_str()?.trim_end_matches('.').to_ascii_lowercase();
    let port = url.port_or_known_default()?;
    let origin = format!(
        "textweaver catalog origin 1\n{}://{host}:{port}",
        url.scheme()
    );
    let digest = ring::digest::digest(&ring::digest::SHA256, origin.as_bytes());
    let mut out = String::from("v1-");
    for b in digest.as_ref() {
        out.push_str(&format!("{b:02x}"));
    }
    Some(out)
}

/// The starter list's stand-ins for the parts the reader types.
pub(crate) const PLACEHOLDER_HOST: &str = "HOST";
/// The stand-in for a key.
pub(crate) const PLACEHOLDER_KEY: &str = "KEY";

/// Reads `text`, typed for a catalog address (`sync` false) or a sync
/// address (`sync` true). `Ok(None)` when nothing was typed.
pub(crate) fn read_typed(text: &str, sync: bool) -> Result<Option<Typed>, TypedProblem> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(None);
    }
    if t.chars().count() > credentials::PASSWORD_MAX_CHARS {
        return Err(TypedProblem::TooLong);
    }
    if has_placeholder(t) {
        return Err(TypedProblem::Placeholder);
    }
    let (scheme, rest, guessed) = match t.split_once("://") {
        Some((s, rest)) => (s.to_ascii_lowercase(), rest, false),
        None => ("https".to_owned(), t, true),
    };
    let scheme = match scheme.as_str() {
        "http" | "https" => scheme,
        "opds" => "https".to_owned(),
        _ => return Err(TypedProblem::Bad),
    };
    let lower_rest = rest.to_ascii_lowercase();
    if ["http:", "https:", "opds:"]
        .iter()
        .any(|s| lower_rest.starts_with(s))
    {
        return Err(TypedProblem::Doubled);
    }
    let mut url = url::Url::parse(&format!("{scheme}://{rest}")).map_err(|_| TypedProblem::Bad)?;
    let user = Some(decode(url.username())).filter(|u| !u.is_empty());
    let password = url.password().map(decode).filter(|p| !p.is_empty());
    if user.is_some() || password.is_some() {
        url.set_username("").map_err(|_| TypedProblem::Bad)?;
        url.set_password(None).map_err(|_| TypedProblem::Bad)?;
    }
    url.set_fragment(None);
    let mut address = url.as_str().to_owned();
    if sync && url.query().is_none() {
        while address.ends_with('/') && address.matches('/').count() > 3 {
            address.pop();
        }
        if url.path() == "/" {
            address = address.trim_end_matches('/').to_owned();
        }
    }
    Address::parse(&address).map_err(|_| TypedProblem::Bad)?;
    let (secret, mut key_segment) = key_in(&url);
    if secret && !sync {
        // A catalog's key must end its path (textweaver_catalog's
        // SecretPrefix), so titles and links can be kept free of it.
        if textweaver_catalog::SecretPrefix::new(&address).is_none() {
            return Err(TypedProblem::KeyUnsafe);
        }
        let segments = url
            .path_segments()
            .map_or(0, |s| s.filter(|p| !p.is_empty()).count());
        if usize::try_from(key_segment).ok() != Some(segments) {
            return Err(TypedProblem::KeyUnsafe);
        }
        key_segment = u32::try_from(segments).unwrap_or(0);
    }
    Ok(Some(Typed {
        address,
        guessed_scheme: guessed,
        user,
        password,
        secret,
        key_segment,
    }))
}

/// True when the starter list's `HOST` or `KEY` is still in the address,
/// as written (the address library would lower-case the host).
fn has_placeholder(text: &str) -> bool {
    let host_part = text
        .split_once("://")
        .map_or(text, |(_, r)| r)
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("");
    let host = host_part.rsplit('@').next().unwrap_or("");
    let host = host.split(':').next().unwrap_or("");
    host == PLACEHOLDER_HOST || text.split(['/', '?', '#']).any(|s| s == PLACEHOLDER_KEY)
}

/// Percent-decoded text, as the reader meant it.
fn decode(text: &str) -> String {
    percent_encoding::percent_decode_str(text)
        .decode_utf8_lossy()
        .into_owned()
}

/// Whether `url` holds a key, and where in its path: a path segment that
/// looks like a key, the segment after `/api/opds/` (Kavita), or a query
/// value that looks like one, or whose name says it is a key. Of several
/// key-like segments, the last is the key (a long library id may come
/// before it).
fn key_in(url: &url::Url) -> (bool, u32) {
    let segments: Vec<&str> = url
        .path_segments()
        .map(|s| s.filter(|p| !p.is_empty()).collect())
        .unwrap_or_default();
    for (i, seg) in segments.iter().enumerate().rev() {
        let kavita = i >= 2
            && segments[i - 2].eq_ignore_ascii_case("api")
            && segments[i - 1].eq_ignore_ascii_case("opds")
            && seg.chars().count() >= 8;
        if kavita || looks_like_key(seg) {
            return (true, u32::try_from(i + 1).unwrap_or(0));
        }
    }
    let query_key = url.query_pairs().any(|(name, value)| {
        let n = name.to_ascii_lowercase();
        let named = ["key", "apikey", "api_key", "token", "auth", "password"].contains(&n.as_str());
        (named && !value.is_empty()) || looks_like_key(&value)
    });
    (query_key, 0)
}

/// True for text shaped like a key: at least 16 characters of letters,
/// digits, `-` and `_`, with both a letter and a digit.
pub(crate) fn looks_like_key(text: &str) -> bool {
    text.chars().count() >= 16
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        && text.chars().any(|c| c.is_ascii_digit())
        && text.chars().any(|c| c.is_ascii_alphabetic())
}

/// The key of a secret `address`: its `segment`th path segment that is
/// not empty, as written. `None` when not known or not there, and the
/// client then treats every long part as a key (fails closed).
pub(crate) fn key_at(address: &str, segment: u32) -> Option<Secret> {
    if segment == 0 {
        return None;
    }
    let url = url::Url::parse(address).ok()?;
    let seg = url
        .path_segments()?
        .filter(|p| !p.is_empty())
        .nth(usize::try_from(segment).ok()? - 1)?
        .to_owned();
    Some(Secret::new(seg))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Typed {
        read_typed(text, false).unwrap().unwrap()
    }

    #[test]
    fn an_address_is_read_forgivingly() {
        let t = read("books.example/opds");
        assert_eq!(t.address, "https://books.example/opds");
        assert!(t.guessed_scheme);
        let t = read("opds://books.example/opds/");
        assert_eq!(t.address, "https://books.example/opds/", "slash kept");
        assert!(!t.guessed_scheme);
        let t = read("HTTP://192.0.2.10:8080/opds");
        assert_eq!(t.address, "http://192.0.2.10:8080/opds");
        assert_eq!(read_typed("  ", false).unwrap().map(|t| t.address), None);
        assert_eq!(
            read_typed("https://https://books.example", false).err(),
            Some(TypedProblem::Doubled)
        );
        assert_eq!(
            read_typed("ftp://books.example", false).err(),
            Some(TypedProblem::Bad)
        );
        assert_eq!(
            read_typed("https://books example/", false).err(),
            Some(TypedProblem::Bad)
        );
        assert_eq!(
            read_typed("http://HOST:8080/opds", false).err(),
            Some(TypedProblem::Placeholder)
        );
        assert_eq!(
            read_typed("http://books.example:5000/api/opds/KEY", false).err(),
            Some(TypedProblem::Placeholder)
        );
    }

    #[test]
    fn a_name_and_password_in_the_address_are_taken_out() {
        let t = read("https://ada%40example.org:pass%20word@books.example/opds");
        assert_eq!(t.address, "https://books.example/opds");
        assert_eq!(t.user.as_deref(), Some("ada@example.org"));
        assert_eq!(t.password.as_deref(), Some("pass word"));
    }

    #[test]
    fn a_sync_address_loses_its_trailing_slash() {
        let t = read_typed("https://books.example/kosync/", true)
            .unwrap()
            .unwrap();
        assert_eq!(t.address, "https://books.example/kosync");
        let t = read_typed("https://books.example/", true).unwrap().unwrap();
        assert_eq!(t.address, "https://books.example");
    }

    #[test]
    fn a_key_makes_the_address_secret_and_its_place_is_noted() {
        let t = read("http://books.example:5000/api/opds/abcd1234");
        assert!(t.secret);
        assert_eq!(t.key_segment, 3);
        assert_eq!(
            key_at(&t.address, t.key_segment).unwrap().expose(),
            "abcd1234"
        );
        let t = read("https://books.example/feed/0f3c9a2e77b14c1e9d2a/");
        assert!(t.secret);
        assert_eq!(t.key_segment, 2);
        // A key a catalog's titles could not be kept free of is refused.
        assert_eq!(
            read_typed(
                "https://books.example/feed/0f3c9a2e77b14c1e9d2a/opds",
                false
            )
            .err(),
            Some(TypedProblem::KeyUnsafe)
        );
        assert_eq!(
            read_typed("https://books.example/opds?apikey=whatever", false).err(),
            Some(TypedProblem::KeyUnsafe)
        );
        // Position sync's client keeps any key to its own server.
        let t = read_typed("https://books.example/sync?apikey=whatever", true)
            .unwrap()
            .unwrap();
        assert!(t.secret);
        assert_eq!(t.key_segment, 0);
        let t = read("https://www.gutenberg.example/ebooks.opds/");
        assert!(!t.secret, "a word is not a key");
        assert!(!read("https://books.example/opds/v1.2/catalog").secret);
        assert!(format!("{t:?}") == "Typed(hidden)");
    }
}

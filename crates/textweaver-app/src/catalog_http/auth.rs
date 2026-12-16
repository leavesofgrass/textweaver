//! Sign-in: secrets, the challenges a server sends, and the answers to
//! HTTP Basic and Digest (RFC 7617, RFC 7616). Pure: no socket here.

use std::fmt;

use base64::Engine as _;
use md5::Digest as _;
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use ring::rand::{SecureRandom, SystemRandom};

/// A password, a key, or a secret address, held only in memory for as
/// long as it is needed.
///
/// It has no readable debug form and no `Display`, so it cannot be
/// formatted into a message, an error or a log line by accident; its
/// text is reached only through [`Secret::expose`], named so that every
/// use is plain to a reviewer.
///
/// Its bytes are overwritten when it is dropped, and that is a courtesy,
/// not a guarantee: copies made on the way are not reached (a string
/// grown in place, the header value handed to the HTTP library, the
/// encoded Basic text, the text hashed for Digest, and a secret address,
/// which lives in [`super::Address`] for as long as it is held).
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    /// Wraps a secret's text.
    pub fn new(text: impl Into<String>) -> Secret {
        Secret(text.into())
    }

    /// The secret's text, for the moment of a request.
    pub fn expose(&self) -> &str {
        &self.0
    }

    /// True when there is no text.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(hidden)")
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        let mut bytes = std::mem::take(&mut self.0).into_bytes();
        bytes.iter_mut().for_each(|b| *b = 0);
        std::hint::black_box(&bytes);
    }
}

/// A user name and password for one server.
///
/// An empty password is never sent (R9): [`Credentials::new`] refuses
/// one. The debug form shows neither the user name nor the password.
#[derive(Clone, PartialEq, Eq)]
pub struct Credentials {
    username: String,
    password: Secret,
}

impl Credentials {
    /// A user name and a password, or `None` when the password is empty
    /// or the user name could not be sent (a colon, for Basic, or a
    /// control character).
    pub fn new(username: impl Into<String>, password: Secret) -> Option<Credentials> {
        let username = username.into();
        if password.is_empty()
            || username.contains(':')
            || username.chars().any(char::is_control)
            || password.expose().chars().any(|c| c == '\r' || c == '\n')
        {
            return None;
        }
        Some(Credentials { username, password })
    }

    /// The user name.
    pub fn username(&self) -> &str {
        &self.username
    }

    /// The password.
    pub fn password(&self) -> &Secret {
        &self.password
    }
}

impl fmt::Debug for Credentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Credentials(hidden)")
    }
}

/// The sign-in kinds textweaver can answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignInKind {
    /// HTTP Basic: the password itself, encoded, not encrypted.
    Basic,
    /// HTTP Digest: a hash of the password with the server's nonce.
    Digest,
}

/// One challenge from a `WWW-Authenticate` header.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Challenge {
    /// The scheme, lower-cased: `basic`, `digest`, `bearer`, ...
    pub scheme: String,
    /// Its parameters, names lower-cased, values unquoted.
    pub params: Vec<(String, String)>,
}

impl Challenge {
    pub fn param(&self, name: &str) -> Option<&str> {
        self.params
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }
}

/// The longest `WWW-Authenticate` value read, and the most challenges.
const MAX_CHALLENGE_TEXT: usize = 8 * 1024;
const MAX_CHALLENGES: usize = 16;

/// Reads every challenge from the `WWW-Authenticate` header values (a
/// server may send several headers, or several challenges in one).
/// Hostile or broken text gives fewer challenges, never a panic.
pub(super) fn parse_challenges<'a>(values: impl IntoIterator<Item = &'a str>) -> Vec<Challenge> {
    let mut out = Vec::new();
    for value in values {
        if value.len() > MAX_CHALLENGE_TEXT {
            continue;
        }
        parse_one_header(value, &mut out);
        if out.len() >= MAX_CHALLENGES {
            out.truncate(MAX_CHALLENGES);
            break;
        }
    }
    out
}

fn is_token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || "!#$%&'*+-.^_`|~".contains(c)
}

/// One header value: `Scheme a=b, c="d", Scheme2 e=f`.
fn parse_one_header(value: &str, out: &mut Vec<Challenge>) {
    let chars: Vec<char> = value.chars().collect();
    let mut i = 0;
    let skip_ws = |i: &mut usize| {
        while *i < chars.len() && (chars[*i] == ' ' || chars[*i] == '\t') {
            *i += 1;
        }
    };
    let token = |i: &mut usize| -> String {
        let start = *i;
        while *i < chars.len() && is_token_char(chars[*i]) {
            *i += 1;
        }
        chars[start..*i].iter().collect()
    };
    loop {
        skip_ws(&mut i);
        while i < chars.len() && chars[i] == ',' {
            i += 1;
            skip_ws(&mut i);
        }
        if i >= chars.len() {
            return;
        }
        let scheme = token(&mut i);
        if scheme.is_empty() {
            return;
        }
        let mut challenge = Challenge {
            scheme: scheme.to_ascii_lowercase(),
            params: Vec::new(),
        };
        // Parameters, until a token followed by something other than `=`
        // starts the next challenge.
        loop {
            skip_ws(&mut i);
            while i < chars.len() && chars[i] == ',' {
                i += 1;
                skip_ws(&mut i);
            }
            if i >= chars.len() {
                break;
            }
            let save = i;
            let name = token(&mut i);
            skip_ws(&mut i);
            if name.is_empty() || i >= chars.len() || chars[i] != '=' {
                // The next challenge (or token68 data, which is skipped).
                if name.is_empty() {
                    i = save + 1;
                    continue;
                }
                i = save;
                break;
            }
            i += 1; // '='
            skip_ws(&mut i);
            let mut v = String::new();
            if i < chars.len() && chars[i] == '"' {
                i += 1;
                while i < chars.len() && chars[i] != '"' {
                    if chars[i] == '\\' && i + 1 < chars.len() {
                        i += 1;
                    }
                    v.push(chars[i]);
                    i += 1;
                }
                i += 1; // closing quote, if any
            } else {
                // A bare value (token68 padding `=` included).
                while i < chars.len() && chars[i] != ',' && chars[i] != ' ' && chars[i] != '\t' {
                    v.push(chars[i]);
                    i += 1;
                }
            }
            if challenge.params.len() < 32 && v.len() <= 1024 {
                challenge.params.push((name.to_ascii_lowercase(), v));
            }
        }
        out.push(challenge);
        if out.len() >= MAX_CHALLENGES {
            return;
        }
    }
}

/// What to answer a server's challenges with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Choice {
    /// HTTP Basic.
    Basic,
    /// HTTP Digest, with this challenge.
    Digest(DigestChallenge),
    /// Digest was offered, only in a form textweaver does not have (the
    /// session variant, hashed user names, an unknown algorithm, or a
    /// protection level other than `auth`), and nothing usable besides.
    DigestUnsupported,
    /// Nothing textweaver can answer (Bearer, a library sign-in, an
    /// unknown scheme), or no challenge at all.
    Nothing,
}

/// The rule of R4: when a server offers both Basic and Digest, Digest
/// is used over plain HTTP and Basic over HTTPS. Otherwise the one
/// offered is used.
pub(super) fn choose(challenges: &[Challenge], https: bool) -> Choice {
    let basic = challenges.iter().any(|c| c.scheme == "basic");
    let mut digest_seen = false;
    let mut digest = None;
    for c in challenges.iter().filter(|c| c.scheme == "digest") {
        digest_seen = true;
        if let Some(d) = DigestChallenge::from_challenge(c) {
            // Prefer SHA-256 when a server offers both.
            let better = match &digest {
                None => true,
                Some(DigestChallenge { algorithm, .. }) => {
                    *algorithm == DigestAlgorithm::Md5 && d.algorithm == DigestAlgorithm::Sha256
                }
            };
            if better {
                digest = Some(d);
            }
        }
    }
    match (basic, digest) {
        (true, Some(d)) => {
            if https {
                Choice::Basic
            } else {
                Choice::Digest(d)
            }
        }
        (true, None) => Choice::Basic,
        (false, Some(d)) => Choice::Digest(d),
        (false, None) if digest_seen => Choice::DigestUnsupported,
        (false, None) => Choice::Nothing,
    }
}

/// True when a challenge says the server wants a sign-in textweaver
/// recognizes but does not have: a Bearer or OAuth scheme, as the
/// public library sign-in uses.
pub(super) fn is_library_sign_in(challenges: &[Challenge]) -> bool {
    challenges
        .iter()
        .any(|c| c.scheme == "bearer" || c.scheme.starts_with("oauth"))
}

/// Digest's hash algorithms textweaver has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DigestAlgorithm {
    Md5,
    Sha256,
}

impl DigestAlgorithm {
    fn name(self) -> &'static str {
        match self {
            DigestAlgorithm::Md5 => "MD5",
            DigestAlgorithm::Sha256 => "SHA-256",
        }
    }

    fn hash_hex(self, data: &str) -> String {
        match self {
            DigestAlgorithm::Md5 => hex(&md5::Md5::digest(data.as_bytes())),
            DigestAlgorithm::Sha256 => {
                hex(ring::digest::digest(&ring::digest::SHA256, data.as_bytes()).as_ref())
            }
        }
    }
}

/// A Digest challenge textweaver can answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct DigestChallenge {
    pub realm: String,
    pub nonce: String,
    pub opaque: Option<String>,
    pub algorithm: DigestAlgorithm,
    /// `qop=auth` was offered; false for the old form with no `qop`.
    pub qop_auth: bool,
    /// The server said the nonce was stale: the password was right.
    pub stale: bool,
}

impl DigestChallenge {
    /// The challenge, if textweaver can answer it: MD5 or SHA-256, not
    /// the session variant, no hashed user name, `qop` absent or
    /// offering `auth`.
    fn from_challenge(c: &Challenge) -> Option<DigestChallenge> {
        let realm = c.param("realm")?.to_string();
        let nonce = c.param("nonce")?.to_string();
        let opaque = c.param("opaque").map(str::to_string);
        // Nothing from the server that could break the header it goes
        // back in.
        let unsafe_text = |t: &str| t.chars().any(|ch| ch.is_control() || !ch.is_ascii());
        if nonce.is_empty()
            || nonce.contains('"')
            || unsafe_text(&nonce)
            || unsafe_text(&realm)
            || opaque.as_deref().is_some_and(unsafe_text)
        {
            return None;
        }
        let algorithm = match c.param("algorithm").map(str::to_ascii_uppercase).as_deref() {
            None | Some("MD5") => DigestAlgorithm::Md5,
            Some("SHA-256") => DigestAlgorithm::Sha256,
            _ => return None,
        };
        if c.param("userhash")
            .is_some_and(|v| v.eq_ignore_ascii_case("true"))
        {
            return None;
        }
        let qop_auth = match c.param("qop") {
            None => false,
            Some(q) => {
                if !q.split(',').any(|v| v.trim().eq_ignore_ascii_case("auth")) {
                    return None;
                }
                true
            }
        };
        let stale = c
            .param("stale")
            .is_some_and(|v| v.eq_ignore_ascii_case("true"));
        Some(DigestChallenge {
            realm,
            nonce,
            opaque,
            algorithm,
            qop_auth,
            stale,
        })
    }
}

/// The `Authorization` value for HTTP Basic.
pub(super) fn basic_header(credentials: &Credentials) -> Secret {
    let plain = Secret::new(format!(
        "{}:{}",
        credentials.username(),
        credentials.password().expose()
    ));
    Secret::new(format!("Basic {}", base64(plain.expose().as_bytes())))
}

/// Standard base64 with padding (RFC 4648), for Basic.
pub(super) fn base64(data: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(data)
}

/// The `Authorization` value for HTTP Digest, for one request: `method`
/// and `uri` (its path and query, as sent), the nonce count `nc` and
/// the client nonce `cnonce`.
pub(super) fn digest_header(
    credentials: &Credentials,
    challenge: &DigestChallenge,
    method: &str,
    uri: &str,
    nc: u32,
    cnonce: &str,
) -> Secret {
    let alg = challenge.algorithm;
    let ha1 = Secret::new(alg.hash_hex(&format!(
        "{}:{}:{}",
        credentials.username(),
        challenge.realm,
        credentials.password().expose()
    )));
    let ha2 = alg.hash_hex(&format!("{method}:{uri}"));
    let nc_text = format!("{nc:08x}");
    let response = if challenge.qop_auth {
        alg.hash_hex(&format!(
            "{}:{}:{}:{}:auth:{}",
            ha1.expose(),
            challenge.nonce,
            nc_text,
            cnonce,
            ha2
        ))
    } else {
        alg.hash_hex(&format!("{}:{}:{}", ha1.expose(), challenge.nonce, ha2))
    };
    // A user name outside ASCII goes as `username*` (RFC 7616, section
    // 3.4.4), never raw inside the quoted string.
    let user = credentials.username();
    let user_field = if user.is_ascii() {
        format!("username=\"{}\"", quote(user))
    } else {
        format!(
            "username*=UTF-8''{}",
            utf8_percent_encode(user, NON_ALPHANUMERIC)
        )
    };
    let mut value = format!(
        "Digest {user_field}, realm=\"{}\", nonce=\"{}\", uri=\"{}\", algorithm={}, response=\"{}\"",
        quote(&challenge.realm),
        quote(&challenge.nonce),
        quote(uri),
        alg.name(),
        response
    );
    if challenge.qop_auth {
        value.push_str(&format!(", qop=auth, nc={nc_text}, cnonce=\"{cnonce}\""));
    }
    if let Some(opaque) = &challenge.opaque {
        value.push_str(&format!(", opaque=\"{}\"", quote(opaque)));
    }
    Secret::new(value)
}

/// Escapes a quoted-string's `"` and `\`.
fn quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c == '"' || c == '\\' {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// A fresh client nonce: 16 random bytes from the system, in hex.
pub(super) fn client_nonce() -> Option<String> {
    let mut bytes = [0u8; 16];
    SystemRandom::new().fill(&mut bytes).ok()?;
    Some(hex(&bytes))
}

/// Lower-case hex.
pub(super) fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push(DIGITS[usize::from(b >> 4)] as char);
        out.push(DIGITS[usize::from(b & 15)] as char);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn creds(user: &str, password: &str) -> Credentials {
        Credentials::new(user, Secret::new(password)).unwrap()
    }

    #[test]
    fn secrets_and_passwords_never_show_in_a_debug_form() {
        let s = Secret::new("hunter2-key");
        assert_eq!(format!("{s:?}"), "Secret(hidden)");
        let c = creds("ada", "hunter2-key");
        let shown = format!("{c:?}");
        assert!(!shown.contains("hunter2"), "{shown}");
        assert!(!shown.contains("ada"), "{shown}");
        assert!(!format!("{:?}", basic_header(&c)).contains("aHVudGVy"));
    }

    #[test]
    fn an_empty_password_or_a_bad_name_is_never_sent() {
        assert!(Credentials::new("ada", Secret::new("")).is_none());
        assert!(Credentials::new("a:da", Secret::new("x")).is_none());
        assert!(Credentials::new("ada\n", Secret::new("x")).is_none());
        assert!(Credentials::new("ada", Secret::new("x\r\ny")).is_none());
        assert!(Credentials::new("", Secret::new("any")).is_some());
    }

    #[test]
    fn base64_matches_rfc_4648_and_basic_matches_rfc_7617() {
        for (plain, coded) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64(plain.as_bytes()), coded);
        }
        assert_eq!(
            basic_header(&creds("Aladdin", "open sesame")).expose(),
            "Basic QWxhZGRpbjpvcGVuIHNlc2FtZQ=="
        );
    }

    #[test]
    fn challenges_are_read_from_one_or_many_headers() {
        let c = parse_challenges([
            "Basic realm=\"Home shelf\", charset=\"UTF-8\"",
            "Digest realm=\"calibre\", nonce=\"abc,def\", qop=\"auth,auth-int\", algorithm=MD5, Bearer",
        ]);
        let schemes: Vec<&str> = c.iter().map(|c| c.scheme.as_str()).collect();
        assert_eq!(schemes, ["basic", "digest", "bearer"]);
        assert_eq!(c[0].param("realm"), Some("Home shelf"));
        assert_eq!(c[1].param("nonce"), Some("abc,def"));
        assert_eq!(c[1].param("qop"), Some("auth,auth-int"));
        let two = parse_challenges(["Digest realm=\"a\", nonce=\"n\", Basic realm=\"b\""]);
        assert_eq!(two.len(), 2);
        assert_eq!(two[1].param("realm"), Some("b"));
        let escaped = parse_challenges(["Basic realm=\"say \\\"hi\\\"\""]);
        assert_eq!(escaped[0].param("realm"), Some("say \"hi\""));
    }

    #[test]
    fn hostile_challenges_give_nothing_or_less_never_a_panic() {
        for text in [
            "",
            ",,,",
            "=",
            "\"",
            "Digest",
            "Digest realm=",
            "Digest realm=\"unclosed",
            "Basic ===",
            "Negotiate abc==",
            "\u{0}\u{1}",
        ] {
            let _ = parse_challenges([text]);
        }
        let long = "Basic realm=\"".to_string() + &"x".repeat(20_000);
        assert!(parse_challenges([long.as_str()]).is_empty());
        let many = "Basic, ".repeat(100);
        assert!(parse_challenges([many.as_str()]).len() <= 16);
    }

    #[test]
    fn digest_over_plain_http_and_basic_over_https() {
        let both = parse_challenges([
            "Basic realm=\"r\"",
            "Digest realm=\"r\", nonce=\"n\", qop=\"auth\"",
        ]);
        assert_eq!(choose(&both, true), Choice::Basic);
        assert!(matches!(choose(&both, false), Choice::Digest(_)));
        let basic = parse_challenges(["Basic realm=\"r\""]);
        assert_eq!(choose(&basic, false), Choice::Basic);
        let digest = parse_challenges(["Digest realm=\"r\", nonce=\"n\""]);
        assert!(matches!(choose(&digest, true), Choice::Digest(_)));
        assert_eq!(choose(&[], true), Choice::Nothing);
        let bearer = parse_challenges(["Bearer realm=\"library\""]);
        assert_eq!(choose(&bearer, true), Choice::Nothing);
        assert!(is_library_sign_in(&bearer));
    }

    #[test]
    fn digest_forms_textweaver_lacks_are_named_unsupported() {
        for text in [
            "Digest realm=\"r\", nonce=\"n\", algorithm=MD5-sess",
            "Digest realm=\"r\", nonce=\"n\", algorithm=SHA-256-sess",
            "Digest realm=\"r\", nonce=\"n\", algorithm=SHA-512-256",
            "Digest realm=\"r\", nonce=\"n\", userhash=true",
            "Digest realm=\"r\", nonce=\"n\", qop=\"auth-int\"",
            "Digest realm=\"r\"",
        ] {
            assert_eq!(
                choose(&parse_challenges([text]), false),
                Choice::DigestUnsupported,
                "{text}"
            );
        }
        // Basic beside an unusable Digest still works.
        let mixed = parse_challenges(["Digest realm=\"r\", nonce=\"n\", userhash=true, Basic"]);
        assert_eq!(choose(&mixed, false), Choice::Basic);
        // SHA-256 is preferred when both are offered.
        let two = parse_challenges([
            "Digest realm=\"r\", nonce=\"n\", algorithm=MD5",
            "Digest realm=\"r\", nonce=\"n\", algorithm=SHA-256",
        ]);
        match choose(&two, false) {
            Choice::Digest(d) => assert_eq!(d.algorithm, DigestAlgorithm::Sha256),
            other => panic!("{other:?}"),
        }
    }

    fn digest_of(text: &str) -> DigestChallenge {
        match choose(&parse_challenges([text]), false) {
            Choice::Digest(d) => d,
            other => panic!("{other:?}"),
        }
    }

    fn response_of(header: &Secret) -> String {
        let text = header.expose();
        let start = text.find("response=\"").unwrap() + "response=\"".len();
        text[start..start + text[start..].find('"').unwrap()].to_string()
    }

    /// RFC 2617, section 3.5.
    #[test]
    fn digest_md5_matches_rfc_2617() {
        let ch = digest_of(
            "Digest realm=\"testrealm@host.com\", qop=\"auth,auth-int\", nonce=\"dcd98b7102dd2f0e8b11d0f600bfb0c093\", opaque=\"5ccc069c403ebaf9f0171e9517f40e41\"",
        );
        let h = digest_header(
            &creds("Mufasa", "Circle Of Life"),
            &ch,
            "GET",
            "/dir/index.html",
            1,
            "0a4f113b",
        );
        assert_eq!(response_of(&h), "6629fae49393a05397450978507c4ef1");
        assert!(h.expose().contains("nc=00000001"), "{}", h.expose());
        assert!(
            h.expose()
                .contains("opaque=\"5ccc069c403ebaf9f0171e9517f40e41\"")
        );
    }

    /// RFC 7616, section 3.9.1, both algorithms.
    #[test]
    fn digest_sha256_and_md5_match_rfc_7616() {
        let base = "realm=\"http-auth@example.org\", qop=\"auth, auth-int\", nonce=\"7ypf/xlj9XXwfDPEoM4URrv/xwf94BcCAzFZH4GiTo0v\", opaque=\"FQhe/qaU925kfnzjCev0ciny7QMkPqMAFRtzCUYo5tdS\"";
        let cnonce = "f2/wE4q74E6zIJEtWaHKaf5wv/H5QzzpXusqGemxURZJ";
        let who = creds("Mufasa", "Circle of Life");
        let sha = digest_of(&format!("Digest {base}, algorithm=SHA-256"));
        let h = digest_header(&who, &sha, "GET", "/dir/index.html", 1, cnonce);
        assert_eq!(
            response_of(&h),
            "753927fa0e85d155564e2e272a28d1802ca10daf4496794697cf8db5856cb6c1"
        );
        let md5 = digest_of(&format!("Digest {base}, algorithm=MD5"));
        let h = digest_header(&who, &md5, "GET", "/dir/index.html", 1, cnonce);
        assert_eq!(response_of(&h), "8ca523f5e9506fed4657c9700eebdbec");
    }

    #[test]
    fn the_old_digest_with_no_qop_is_answered() {
        let ch = digest_of("Digest realm=\"r\", nonce=\"n\"");
        assert!(!ch.qop_auth);
        let h = digest_header(&creds("a", "b"), &ch, "GET", "/", 1, "c");
        assert!(!h.expose().contains("qop="), "{}", h.expose());
        assert!(!h.expose().contains("cnonce"), "{}", h.expose());
    }

    /// RFC 1321, appendix A.5, through the digest Digest sign-in uses.
    #[test]
    fn md5_matches_rfc_1321() {
        for (text, hash) in [
            ("", "d41d8cd98f00b204e9800998ecf8427e"),
            ("a", "0cc175b9c0f1b6a831c399e269772661"),
            ("abc", "900150983cd24fb0d6963f7d28e17f72"),
            ("message digest", "f96b697d7cb7938d525a2f31aaf161d0"),
            (
                "abcdefghijklmnopqrstuvwxyz",
                "c3fcd3d76192e4007dfb496cca67e13b",
            ),
            (
                "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789",
                "d174ab98d277d9f5a5611c2c9f419d9f",
            ),
            (
                "12345678901234567890123456789012345678901234567890123456789012345678901234567890",
                "57edf4a22be3c955ac49da2e2107b67a",
            ),
        ] {
            assert_eq!(DigestAlgorithm::Md5.hash_hex(text), hash, "{text}");
        }
    }

    #[test]
    fn a_user_name_outside_ascii_goes_as_username_star() {
        let ch = digest_of("Digest realm=\"r\", nonce=\"n\", qop=\"auth\"");
        let h = digest_header(&creds("J\u{e4}s\u{f8}n", "pw"), &ch, "GET", "/", 1, "c");
        let text = h.expose();
        assert!(text.contains("username*=UTF-8''J%C3%A4s%C3%B8n"), "{text}");
        assert!(!text.contains("username=\""), "{text}");
        assert!(text.is_ascii(), "{text}");
    }

    #[test]
    fn a_stale_nonce_is_seen() {
        assert!(digest_of("Digest realm=\"r\", nonce=\"n\", stale=TRUE").stale);
        assert!(!digest_of("Digest realm=\"r\", nonce=\"n\", stale=false").stale);
    }

    #[test]
    fn client_nonces_differ() {
        let a = client_nonce().unwrap();
        let b = client_nonce().unwrap();
        assert_eq!(a.len(), 32);
        assert_ne!(a, b);
    }
}

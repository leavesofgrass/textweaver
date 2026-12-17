//! Secrets kept in the system credential store: the GitHub token for a
//! private components source (B1-c2), the password of each live source
//! (beta 5), and a catalog server's passwords and secret addresses (beta
//! 7, [`store_catalog_secret`]).
//!
//! Every entry has the service `textweaver` and an account naming what it
//! is for, never a person: `github.com` for the token, `live:<id>` for the
//! live source `id` ([`live_account`]). Only a build with the
//! `credentials` feature (which `download` brings) has the store; without
//! it, [`has_store`] is false and storing says so in words ([`NO_STORE`]).
//!
//! # The GitHub token
//!
//! A repository source (`[components] source = "owner/name"`) that is
//! private needs a token. Where it comes from, in order:
//!
//! 1. **The GitHub CLI**, when it is installed and signed in: `gh auth
//!    token` ([`gh_token`]), a process call with no window. The token stays
//!    with gh; textweaver keeps no copy of it.
//! 2. **The system credential store** ([`stored_token`]): Windows Credential
//!    Manager, macOS Keychain, or the Secret Service on Linux. The app asks
//!    for a token once and keeps it there ([`store_token`]), and nowhere
//!    else; [`forget_token`] removes it.
//!
//! A folder source needs no sign-in, and neither does a public repository.
//!
//! The token never goes into settings, the log, a message, or a file: a
//! [`Token`] prints as "hidden", and only the signed-in fetcher (with
//! downloads) reads it, to send it to GitHub's API and nowhere else.
//!
//! # Live source passwords
//!
//! A live source that signs in to its broker has its user name in
//! `settings.toml` and its password here only: [`store_password`],
//! [`stored_password`], [`forget_password`]. A [`Password`] is any
//! printable text up to [`PASSWORD_MAX_CHARS`] characters; like a token it
//! prints as "hidden" and has no `Display`.

use std::collections::BTreeMap;
use std::sync::Mutex;

/// A GitHub token. It is never printed: `{:?}` says `Token(hidden)`, and
/// there is no `Display`.
#[derive(Clone, PartialEq, Eq)]
pub struct Token(String);

impl Token {
    /// A token from what was typed or pasted (spaces around it are
    /// dropped), or `None` when it cannot be one: shorter than 20
    /// characters, longer than 255, or holding a space or anything other
    /// than printable ASCII. GitHub's tokens (`ghp_`, `gho_`,
    /// `github_pat_`) all fit.
    pub fn new(text: &str) -> Option<Token> {
        let t = text.trim();
        let ok = (20..=255).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_graphic());
        ok.then(|| Token(t.to_owned()))
    }

    /// The token itself, for the `Authorization` header only.
    pub(crate) fn secret(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Token(hidden)")
    }
}

/// The longest password a [`Password`] holds, in characters.
pub const PASSWORD_MAX_CHARS: usize = 1024;

/// A password, such as a live source's. It is never printed: `{:?}` says
/// `Password(hidden)`, and there is no `Display`.
#[derive(Clone, PartialEq, Eq)]
pub struct Password(String);

impl Password {
    /// A password from what was typed or pasted, kept exactly (spaces
    /// included), or `None` when it cannot be one: empty, longer than
    /// [`PASSWORD_MAX_CHARS`] characters, or holding a control character
    /// (a line break, a tab, an escape).
    pub fn new(text: &str) -> Option<Password> {
        let ok = !text.is_empty()
            && text.chars().count() <= PASSWORD_MAX_CHARS
            && !text.chars().any(char::is_control);
        ok.then(|| Password(text.to_owned()))
    }

    /// The password itself, to sign in with and for nothing else: never
    /// to show, log, or write to a file.
    pub fn reveal(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Password {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Password(hidden)")
    }
}

/// Why a secret cannot be kept in this build, in words.
pub const NO_STORE: &str =
    "this build of textweaver has no credential store, so it cannot keep a password";

/// The credential store account for the live source `id`: `live:<id>`.
pub fn live_account(id: &str) -> String {
    format!("live:{id}")
}

/// True when this build has a credential store to keep secrets in. It may
/// still be locked or missing on this computer; storing then says why.
pub fn has_store() -> bool {
    memory(|_| ()).is_some() || cfg!(feature = "credentials")
}

/// The password kept for the live source `id`, if any. A store that
/// cannot be reached is logged by its reason (never the password) and
/// gives none.
pub fn stored_password(id: &str) -> Option<Password> {
    get(&live_account(id)).and_then(|p| Password::new(&p))
}

/// Keeps `password` for the live source `id` in the system credential
/// store, replacing any kept before. The error, in words, never holds the
/// password.
pub fn store_password(id: &str, password: &Password) -> Result<(), String> {
    if !has_store() {
        return Err(NO_STORE.to_owned());
    }
    set(&live_account(id), password.reveal())
}

/// Removes the live source `id`'s password from the system credential
/// store: `Ok(true)` when one was there.
pub fn forget_password(id: &str) -> Result<bool, String> {
    forget(&live_account(id))
}

/// The account prefixes of a catalog server's secrets (beta 7): its
/// password, a secret catalog address, a sync password and a secret sync
/// address, each followed by the server's id.
pub const CATALOG_ACCOUNT_PREFIXES: [&str; 4] = [
    "catalog:",
    "catalog-address:",
    "catalog-sync:",
    "catalog-sync-address:",
];

/// True when `account` is a catalog server's: one of
/// [`CATALOG_ACCOUNT_PREFIXES`] and an id of letters, digits and hyphens.
pub fn is_catalog_account(account: &str) -> bool {
    CATALOG_ACCOUNT_PREFIXES.iter().any(|p| {
        account.strip_prefix(p).is_some_and(|id| {
            !id.is_empty()
                && id
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
    })
}

/// The secret kept for a catalog server's `account`
/// ([`is_catalog_account`]): a password or a secret address. Any other
/// account gives none.
pub fn stored_catalog_secret(account: &str) -> Option<Password> {
    if !is_catalog_account(account) {
        return None;
    }
    get(account).and_then(|p| Password::new(&p))
}

/// Keeps `secret` for a catalog server's `account`, replacing any kept
/// before. Any other account is refused. The error, in words, never holds
/// the secret.
pub fn store_catalog_secret(account: &str, secret: &Password) -> Result<(), String> {
    if !is_catalog_account(account) {
        return Err("not a catalog server's account".to_owned());
    }
    if !has_store() {
        return Err(NO_STORE.to_owned());
    }
    set(account, secret.reveal())
}

/// Removes a catalog server's `account`: `Ok(true)` when one was there.
pub fn forget_catalog_secret(account: &str) -> Result<bool, String> {
    if !is_catalog_account(account) {
        return Err("not a catalog server's account".to_owned());
    }
    forget(account)
}

/// Where a token came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignIn {
    /// The GitHub CLI's own sign-in (`gh auth token`).
    GitHubCli,
    /// The token kept in the system credential store.
    Stored,
}

/// True in a test build: this crate's own tests, or a build with the
/// `memory-credentials` feature, which the dev-dependencies of every crate
/// whose tests can reach credentials switch on. Then a store in memory is
/// the only one from the first instruction, the system store is compiled
/// out and `gh` is never run, so no test reads, writes or removes a real
/// secret, whatever order its tests run in.
const MEMORY_ONLY: bool = cfg!(any(test, feature = "memory-credentials"));

/// True when this build can reach the system's credential store: a build
/// of the program with the `credentials` feature, never a test build.
pub const fn system_store_in_build() -> bool {
    cfg!(all(
        feature = "credentials",
        not(any(test, feature = "memory-credentials"))
    ))
}

/// The memory store: `Some` from the start in a test build
/// ([`MEMORY_ONLY`]), by account; `None` in the program, which uses the
/// system store.
static MEMORY: Mutex<Option<BTreeMap<String, String>>> = Mutex::new(if MEMORY_ONLY {
    Some(BTreeMap::new())
} else {
    None
});

/// Kept for the tests that call it (`fake::memory_credentials`): a test
/// build already uses the memory store only, so this changes nothing
/// there. Outside a test build it switches this process to the memory
/// store; later calls keep what was stored.
pub(crate) fn use_memory() {
    if let Ok(mut m) = MEMORY.lock()
        && m.is_none()
    {
        *m = Some(BTreeMap::new());
    }
}

/// Runs `f` on the memory store, when tests switched to it.
fn memory<T>(f: impl FnOnce(&mut BTreeMap<String, String>) -> T) -> Option<T> {
    let mut m = MEMORY.lock().ok()?;
    m.as_mut().map(f)
}

/// The secret kept for `account`: the memory's in tests, else the system
/// store's.
fn get(account: &str) -> Option<String> {
    if memory(|_| ()).is_some()
        && let Ok(mut r) = READS.lock()
    {
        *r.entry(account.to_owned()).or_insert(0) += 1;
    }
    if hidden_in_memory(account) {
        return None;
    }
    if let Some(v) = memory(|m| m.get(account).cloned()) {
        return v;
    }
    store::get(account)
}

/// Tests only (`fake::credential_reads`): how often the memory store was
/// read for each account, found or not.
static READS: Mutex<BTreeMap<String, usize>> = Mutex::new(BTreeMap::new());

/// How often the memory store was read for `account` (tests).
pub(crate) fn reads_in_memory(account: &str) -> usize {
    READS
        .lock()
        .ok()
        .and_then(|r| r.get(account).copied())
        .unwrap_or(0)
}

/// Tests only (`fake::hide_credential_account`): accounts the memory
/// store cannot read, as a locked store answers no secret at all.
static HIDDEN: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Makes the memory store answer no secret for `account` (`on`), or
/// read it again (tests).
#[cfg(any(test, feature = "test-support"))]
pub(crate) fn hide_in_memory(account: &str, on: bool) {
    if let Ok(mut h) = HIDDEN.lock() {
        h.retain(|a| a != account);
        if on {
            h.push(account.to_owned());
        }
    }
}

/// True when the memory store is in use and cannot read `account`.
fn hidden_in_memory(account: &str) -> bool {
    memory(|_| ()).is_some() && HIDDEN.lock().is_ok_and(|h| h.iter().any(|a| a == account))
}

/// Tests only (`fake::refuse_credential_account`): accounts whose writes
/// and removals the memory store refuses, as a locked store would.
static REFUSED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Makes the memory store refuse (`on`) or accept again writes and
/// removals for `account` (tests).
#[cfg(any(test, feature = "test-support"))]
pub(crate) fn refuse_in_memory(account: &str, on: bool) {
    if let Ok(mut r) = REFUSED.lock() {
        r.retain(|a| a != account);
        if on {
            r.push(account.to_owned());
        }
    }
}

/// True when the memory store is in use and refuses `account`.
fn refused_in_memory(account: &str) -> bool {
    memory(|_| ()).is_some() && REFUSED.lock().is_ok_and(|r| r.iter().any(|a| a == account))
}

/// Keeps `secret` for `account`, replacing any kept before.
fn set(account: &str, secret: &str) -> Result<(), String> {
    if refused_in_memory(account) {
        return Err("the credential store refused the change".to_owned());
    }
    if memory(|m| m.insert(account.to_owned(), secret.to_owned())).is_some() {
        return Ok(());
    }
    store::set(account, secret)
}

/// Removes `account`'s secret: `Ok(true)` when one was there.
fn forget(account: &str) -> Result<bool, String> {
    if refused_in_memory(account) {
        return Err("the credential store refused the change".to_owned());
    }
    if let Some(had) = memory(|m| m.remove(account).is_some()) {
        return Ok(had);
    }
    store::forget(account)
}

/// The GitHub token's account: the host it is for, nothing personal.
const GITHUB_ACCOUNT: &str = "github.com";

/// The token to use: the GitHub CLI's when it is signed in, else the one
/// in the credential store, else none.
pub fn find_token() -> Option<(Token, SignIn)> {
    if let Some(t) = gh_token() {
        return Some((t, SignIn::GitHubCli));
    }
    stored_token().map(|t| (t, SignIn::Stored))
}

/// The GitHub CLI's token (`gh auth token --hostname github.com`), when
/// `gh` is on the PATH and signed in. Nothing is said or logged about the
/// answer; a `gh` that is missing, signed out, or slow (10 seconds) gives
/// none.
pub fn gh_token() -> Option<Token> {
    if MEMORY_ONLY || memory(|_| ()).is_some() {
        return None;
    }
    let gh = textweaver_core::process::find_program("gh")?;
    let out = textweaver_core::process::run_with_timeout(
        &gh,
        &["auth", "token", "--hostname", "github.com"],
        std::time::Duration::from_secs(10),
    )?;
    Token::new(&out)
}

/// The token kept in the system credential store, if any. A store that
/// cannot be reached is logged by its reason (never the token) and gives
/// none.
pub fn stored_token() -> Option<Token> {
    get(GITHUB_ACCOUNT).and_then(|t| Token::new(&t))
}

/// Keeps `token` in the system credential store, replacing any kept
/// before. The error, in words, never holds the token.
pub fn store_token(token: &Token) -> Result<(), String> {
    set(GITHUB_ACCOUNT, token.secret())
}

/// Removes the token from the system credential store: `Ok(true)` when
/// one was there. The GitHub CLI's own sign-in is not touched (`gh auth
/// logout` does that).
pub fn forget_token() -> Result<bool, String> {
    forget(GITHUB_ACCOUNT)
}

/// The system credential store, through `keyring` (feature
/// `credentials`), in a build of the program only: never compiled into a
/// test build ([`system_store_in_build`]).
#[cfg(all(
    feature = "credentials",
    not(any(test, feature = "memory-credentials"))
))]
mod store {
    /// The credential store entry's service: the program, nothing
    /// personal.
    const SERVICE: &str = "textweaver";

    /// Why a store call failed, in words, without the secret or anything
    /// the store echoed back.
    fn reason(e: &keyring::Error) -> String {
        match e {
            keyring::Error::NoDefaultStore => "this computer has no credential store".to_owned(),
            keyring::Error::NoStorageAccess(_) => {
                "the credential store is locked or refused access".to_owned()
            }
            _ => "the credential store failed".to_owned(),
        }
    }

    pub(super) fn get(account: &str) -> Option<String> {
        let entry = keyring::Entry::new(SERVICE, account)
            .map_err(|e| log::warn!("credential store: {}", reason(&e)))
            .ok()?;
        match entry.get_password() {
            Ok(t) => Some(t),
            Err(keyring::Error::NoEntry) => None,
            Err(e) => {
                log::warn!("credential store: {}", reason(&e));
                None
            }
        }
    }

    pub(super) fn set(account: &str, secret: &str) -> Result<(), String> {
        let entry = keyring::Entry::new(SERVICE, account).map_err(|e| reason(&e))?;
        entry.set_password(secret).map_err(|e| reason(&e))
    }

    pub(super) fn forget(account: &str) -> Result<bool, String> {
        let entry = keyring::Entry::new(SERVICE, account).map_err(|e| reason(&e))?;
        match entry.delete_credential() {
            Ok(()) => Ok(true),
            Err(keyring::Error::NoEntry) => Ok(false),
            Err(e) => Err(reason(&e)),
        }
    }
}

/// A build without the system credential store keeps nothing there: a
/// build without the `credentials` feature, and every test build, whose
/// only store is the memory.
#[cfg(not(all(
    feature = "credentials",
    not(any(test, feature = "memory-credentials"))
)))]
mod store {
    pub(super) fn get(_account: &str) -> Option<String> {
        None
    }

    pub(super) fn set(_account: &str, _secret: &str) -> Result<(), String> {
        Err(super::NO_STORE.to_owned())
    }

    pub(super) fn forget(_account: &str) -> Result<bool, String> {
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_test_build_has_only_the_memory_store_from_the_start() {
        assert!(!system_store_in_build(), "the system store is compiled out");
        const { assert!(MEMORY_ONLY) };
        // No call switched anything on: the memory is there already.
        assert!(memory(|_| ()).is_some());
        assert!(has_store());
        assert_eq!(gh_token(), None, "tests never run gh");
    }

    #[test]
    fn a_token_is_checked_and_never_printed() {
        let t = Token::new("  ghp_EXAMPLEonlyNotARealToken0000  ").unwrap();
        assert_eq!(t.secret(), "ghp_EXAMPLEonlyNotARealToken0000");
        assert_eq!(format!("{t:?}"), "Token(hidden)");
        assert!(Token::new("y").is_none());
        assert!(Token::new("ghp_has a space in it 0000000").is_none());
        assert!(Token::new(&"x".repeat(256)).is_none());
    }

    #[test]
    fn the_memory_store_keeps_and_forgets() {
        use_memory();
        assert_eq!(gh_token(), None, "tests never run gh");
        let t = Token::new("gho_EXAMPLEonlyNotARealToken1111").unwrap();
        store_token(&t).unwrap();
        assert_eq!(stored_token(), Some(t.clone()));
        assert_eq!(find_token(), Some((t, SignIn::Stored)));
        assert_eq!(forget_token(), Ok(true));
        assert_eq!(forget_token(), Ok(false));
        assert_eq!(stored_token(), None);
    }

    #[test]
    fn a_password_is_any_printable_text_and_never_printed() {
        let p = Password::new(" pass phrase, with spaces ").unwrap();
        assert_eq!(p.reveal(), " pass phrase, with spaces ", "kept exactly");
        assert_eq!(format!("{p:?}"), "Password(hidden)");
        assert_eq!(Password::new("x").unwrap().reveal(), "x");
        assert!(Password::new("caf\u{e9} \u{1f426}").is_some());
        assert!(Password::new("").is_none());
        assert!(Password::new("line\nbreak").is_none());
        assert!(Password::new("esc\u{1b}[0m").is_none());
        assert!(Password::new(&"p".repeat(PASSWORD_MAX_CHARS)).is_some());
        assert!(Password::new(&"p".repeat(PASSWORD_MAX_CHARS + 1)).is_none());
    }

    /// Live passwords sit beside the GitHub token, each under its own
    /// account. The token test may run at the same time, so this one
    /// checks only its own sources.
    #[test]
    fn live_passwords_are_kept_by_source() {
        use_memory();
        assert!(has_store());
        assert_eq!(live_account("practice"), "live:practice");
        let a = Password::new("example only one").unwrap();
        let b = Password::new("example only two").unwrap();
        store_password("pw-test-a", &a).unwrap();
        store_password("pw-test-b", &b).unwrap();
        assert_eq!(stored_password("pw-test-a"), Some(a.clone()));
        assert_eq!(stored_password("pw-test-b"), Some(b));
        assert_eq!(
            memory(|m| m.contains_key("live:pw-test-a")),
            Some(true),
            "the account is live:<id>"
        );
        assert_eq!(forget_password("pw-test-b"), Ok(true));
        assert_eq!(forget_password("pw-test-b"), Ok(false));
        assert_eq!(stored_password("pw-test-b"), None);
        assert_eq!(stored_password("pw-test-a"), Some(a));
        assert_eq!(forget_password("pw-test-a"), Ok(true));
    }

    #[test]
    fn catalog_secrets_are_kept_only_under_catalog_accounts() {
        use_memory();
        for ok in [
            "catalog:home",
            "catalog-address:home-2",
            "catalog-sync:a",
            "catalog-sync-address:x9",
        ] {
            assert!(is_catalog_account(ok), "{ok}");
        }
        for bad in [
            "live:home",
            "github.com",
            "catalog:",
            "catalog:Home",
            "catalog:a/b",
        ] {
            assert!(!is_catalog_account(bad), "{bad}");
            let p = Password::new("example only").unwrap();
            assert!(store_catalog_secret(bad, &p).is_err(), "{bad}");
            assert!(forget_catalog_secret(bad).is_err(), "{bad}");
            assert_eq!(stored_catalog_secret(bad), None);
        }
        let p = Password::new("https://books.example/api/opds/EXAMPLEKEY01").unwrap();
        store_catalog_secret("catalog-address:cat-test", &p).unwrap();
        assert_eq!(stored_catalog_secret("catalog-address:cat-test"), Some(p));
        assert_eq!(forget_catalog_secret("catalog-address:cat-test"), Ok(true));
        assert_eq!(forget_catalog_secret("catalog-address:cat-test"), Ok(false));
    }
}

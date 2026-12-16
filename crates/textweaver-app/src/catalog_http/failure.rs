//! Every way a request can end other than with an answer, as textweaver's
//! own fixed reasons (R2): an error from the HTTP library is never shown
//! or logged as the library words it.

use super::auth::SignInKind;

/// Why a request failed, each one of the fixed sentences Lane 0 added
/// (`catalog-reason-*`, said through [`Reason::message_id`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// The computer has no network.
    NoNetwork,
    /// No answer in time (connecting, or the whole request).
    Timeout,
    /// The host name was not found.
    NameNotFound,
    /// The connection was refused.
    Refused,
    /// The connection closed early.
    Closed,
    /// The server reported a fault of its own (a 5xx).
    ServerFault,
    /// The page is not there (404, 410).
    NotThere,
    /// More than five redirects.
    Redirects,
    /// The answer could not be read (broken HTTP, a compressed body).
    Unreadable,
    /// The answer was over the size limit.
    TooLarge,
    /// Nothing arrived for the idle time.
    Stalled,
    /// The certificate has expired.
    CertificateExpired,
    /// The certificate is from an unknown issuer, or the server's
    /// certificate file could not be read.
    CertificateUnknown,
    /// The certificate names another host.
    CertificateHost,
    /// Anything else.
    Other,
}

impl Reason {
    /// The id of its fixed sentence in `locales/en/catalogs.ftl`.
    pub fn message_id(self) -> &'static str {
        match self {
            Reason::NoNetwork => "catalog-reason-no-network",
            Reason::Timeout => "catalog-reason-timeout",
            Reason::NameNotFound => "catalog-reason-name-not-found",
            Reason::Refused => "catalog-reason-refused",
            Reason::Closed => "catalog-reason-closed",
            Reason::ServerFault => "catalog-reason-server-fault",
            Reason::NotThere => "catalog-reason-not-there",
            Reason::Redirects => "catalog-reason-redirects",
            Reason::Unreadable => "catalog-reason-unreadable",
            Reason::TooLarge => "catalog-reason-too-large",
            Reason::Stalled => "catalog-reason-stalled",
            Reason::CertificateExpired => "catalog-reason-certificate-expired",
            Reason::CertificateUnknown => "catalog-reason-certificate-unknown",
            Reason::CertificateHost => "catalog-reason-certificate-host",
            Reason::Other => "catalog-reason-other",
        }
    }

    /// True for a certificate the client could not trust
    /// (`catalog-certificate-bad`).
    pub fn is_certificate(self) -> bool {
        matches!(
            self,
            Reason::CertificateExpired | Reason::CertificateUnknown | Reason::CertificateHost
        )
    }
}

/// How a request ended, when it did not end with an answer. Each names
/// what the app says or asks next; none carries an address, a user
/// name, a key or the server's own words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The request could not be made or finished, for a fixed reason.
    Failed(Reason),
    /// The address is not one the client may request (R1): not `http`
    /// or `https`, a user name inside it, or broken.
    AddressRefused,
    /// The reader stopped it (Escape).
    Stopped,
    /// The server asks for a sign-in and none is held, or the user name
    /// is not saved: the app asks for the password, then tries again.
    SignInNeeded(SignInKind),
    /// The password sent was refused (a 401 after it was sent, R4):
    /// "Sign-in refused." No retry.
    SignInRefused,
    /// Signing in here would send a password or key over plain HTTP, and
    /// the reader has not said yes (B3, R9). Nothing was sent.
    PlainHttpNotAllowed,
    /// An `https` catalog leads to an `http` link (R4): "Download over an
    /// unencrypted link? y or n". Nothing was sent.
    PlainLinkNotAllowed,
    /// A redirect from `https` to `http`, refused (B2).
    RedirectToPlain,
    /// A request would reach a private address on the reader's own
    /// network without a yes (B4, R4). Nothing was sent to it. There are
    /// two questions, with two separate answers, and a caller must never
    /// answer both with one switch:
    ///
    /// - `own_server` true: the saved server itself (its own origin, the
    ///   chain not yet gone elsewhere) is on a private address, and it is
    ///   not a home server. Ask "Is this server on your own network?";
    ///   a yes is [`Client::allow_home_server`](super::Client::allow_home_server)
    ///   and a saved [`ServerConfig::home`](super::ServerConfig::home).
    ///   Never [`Client::allow_private_links`](super::Client::allow_private_links).
    /// - `own_server` false: a link or redirect points into the home
    ///   network (another host, port or scheme, or a chain that left the
    ///   server's origin). Ask "Follow a link into your own network?"; a
    ///   yes is `allow_private_links`.
    PrivateAddress {
        /// The host, to name in the question.
        host: String,
        /// True when the refused request was the saved server's own.
        own_server: bool,
    },
    /// Another host than the server's asks for a sign-in (B2): its own,
    /// which textweaver does not send.
    OtherHostSignIn,
    /// The catalog uses the public library sign-in (an authentication
    /// document, OAuth), recognized and not built (B2).
    LibrarySignIn,
    /// The server offers only a kind of Digest textweaver does not have
    /// (R4): the session variant, hashed user names, another algorithm.
    DigestUnsupported,
    /// The server asks for a sign-in textweaver does not know.
    SignInUnsupported,
    /// The address holds the server's key (R2) but is not the server's
    /// own: another host, or another port of it. Refused; nothing was
    /// sent. The key never goes anywhere but its own server.
    KeyElsewhere,
    /// Over plain HTTP, a server that signed in with Digest before now
    /// asks for Basic, which would send the password itself (B3). Nothing
    /// was sent; the app asks the reader again before saving the server
    /// with `digest_used` off.
    WeakerSignIn,
}

impl Failure {
    /// The fixed reason, for the failures that have one.
    pub fn reason(&self) -> Option<Reason> {
        match self {
            Failure::Failed(r) => Some(*r),
            _ => None,
        }
    }
}

impl From<Reason> for Failure {
    fn from(reason: Reason) -> Failure {
        Failure::Failed(reason)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_reason_names_a_fixed_sentence_lane_0_added() {
        let en = textweaver_lexicon::i18n::Catalog::english();
        let all = [
            Reason::NoNetwork,
            Reason::Timeout,
            Reason::NameNotFound,
            Reason::Refused,
            Reason::Closed,
            Reason::ServerFault,
            Reason::NotThere,
            Reason::Redirects,
            Reason::Unreadable,
            Reason::TooLarge,
            Reason::Stalled,
            Reason::CertificateExpired,
            Reason::CertificateUnknown,
            Reason::CertificateHost,
            Reason::Other,
        ];
        for r in all {
            assert!(en.has(r.message_id()), "{r:?}");
            assert!(crate::catalogs::MESSAGES.contains(&r.message_id()), "{r:?}");
        }
    }
}

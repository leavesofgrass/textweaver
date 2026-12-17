//! Book catalogs (OPDS) and reading position sync (KOSync), beta 7: the
//! app's side.
//!
//! For now only the commands' registration: with the `catalogs` feature
//! each command has a stub handler that says in words that the feature is
//! not built yet; without it each is registered as not in this version
//! ([`Availability::NotInThisBuild`](crate::menu::Availability)), hidden
//! from the menus and the palette, and says so when run by a key. The
//! catalog lanes replace the stubs with the real handlers.

use textweaver_keymap::ActionId;

use crate::app::App;
use crate::command::Effect;

/// Every catalog and position sync command, in the spec's order (J1,
/// then R9's two).
pub const COMMANDS: &[ActionId] = &[
    ActionId::Catalogs,
    ActionId::CatalogAdd,
    ActionId::CatalogAddKnown,
    ActionId::CatalogEdit,
    ActionId::CatalogForget,
    ActionId::CatalogSwitch,
    ActionId::CatalogSearch,
    ActionId::CatalogSearchAll,
    ActionId::CatalogReload,
    ActionId::CatalogDownloads,
    ActionId::CatalogCheckNew,
    ActionId::CatalogExport,
    ActionId::CatalogImport,
    ActionId::CatalogForgetPassword,
    ActionId::CatalogSignOut,
    ActionId::PositionSyncNow,
    ActionId::PositionSyncBook,
];

/// Every message of book catalogs and position sync in
/// `locales/en/catalogs.ftl`, by id, so each lane finds them, and the
/// catalog's completeness test counts them as used until their lane says
/// them. Ids are stable: a lane changes the words, not the id.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) const MESSAGES: &[&str] = &[
    // The client's fixed reasons (lane 3a), bound here by its own test.
    "catalog-reason-no-network",
    "catalog-reason-timeout",
    "catalog-reason-name-not-found",
    "catalog-reason-refused",
    "catalog-reason-closed",
    "catalog-reason-server-fault",
    "catalog-reason-not-there",
    "catalog-reason-redirects",
    "catalog-reason-unreadable",
    "catalog-reason-too-large",
    "catalog-reason-stalled",
    "catalog-reason-not-saved",
    "catalog-reason-certificate-expired",
    "catalog-reason-certificate-unknown",
    "catalog-reason-certificate-host",
    "catalog-reason-other",
    // Not yet said by any lane.
    "catalog-offline",
    "catalog-wait-asked",
    "catalog-level-entered",
    "catalog-search-all-skipped",
    "catalog-unreadable-format-ask",
    "catalog-comic-pages",
    "catalog-download-started",
    "catalog-download-progress",
    "catalog-download-done",
    "catalog-download-failed",
    "catalog-download-too-large",
    "catalog-download-large-ask",
    "catalog-plain-download-ask",
    "catalog-download-not-a-book",
    "catalog-download-mismatch-ask",
    "catalog-download-queued",
    "catalog-downloads-empty",
    "catalog-downloads-waiting",
    "catalog-download-cancel-ask",
    "catalog-download-running-ask",
    "catalog-download-newer",
    "catalog-download-exists",
    // The quiet check (lane 6a, crate::catalog_check).
    "catalog-check-ask",
    "catalog-check-first",
    "catalog-new-books",
    "catalog-new-books-none",
    "catalog-shelves-changed",
    "catalog-check-needs-password",
    "catalog-check-stopped",
    "catalog-check-unreachable",
    "catalog-check-skipped",
    "catalog-check-declined",
    "catalog-check-now-started",
    "catalog-check-now-done",
    "catalog-check-now-none",
    "catalog-check-now-skipped",
    "catalog-check-asks-each-time",
    // Not yet said by any lane.
    "position-sync-sent",
    "position-sync-up-to-date",
    "position-sync-ahead-ask",
    "position-sync-behind-ask",
    "position-sync-moved",
    "position-sync-not-found",
    "position-sync-offer-dropped",
    "position-sync-none",
    "position-sync-off",
    "position-sync-no-server",
    "position-sync-failed",
    "position-sync-unreachable",
    "position-sync-no-fingerprint",
    "position-sync-pending",
    "position-sync-book-set",
    "position-sync-book-none",
    "position-sync-not-matched",
    "position-sync-receive-only",
];

/// The position sync commands, whose messages name position sync rather
/// than catalogs.
const POSITION_SYNC: &[ActionId] = &[ActionId::PositionSyncNow, ActionId::PositionSyncBook];

impl App {
    /// The stub of a catalog command: says in words that book catalogs
    /// are not built yet, and does nothing else.
    #[cfg_attr(not(feature = "catalogs"), allow(dead_code))]
    pub(crate) fn catalogs_not_ready(&mut self) -> Vec<Effect> {
        let m = self.msg("catalogs-not-ready");
        self.warn(&m);
        vec![Effect::Redraw]
    }

    /// The stub of a position sync command: says in words that position
    /// sync is not built yet, and does nothing else.
    #[cfg_attr(not(feature = "catalogs"), allow(dead_code))]
    pub(crate) fn position_sync_not_ready(&mut self) -> Vec<Effect> {
        let m = self.msg("position-sync-not-ready");
        self.warn(&m);
        vec![Effect::Redraw]
    }

    /// Says that book catalogs are not in this version (a lean build
    /// without the `catalogs` feature).
    #[cfg_attr(feature = "catalogs", allow(dead_code))]
    pub(crate) fn catalogs_not_in_build(&mut self) -> Vec<Effect> {
        let m = self.msg("catalogs-not-in-build");
        self.error(&m);
        vec![Effect::Redraw]
    }

    /// Says that position sync is not in this version (a lean build
    /// without the `catalogs` feature).
    #[cfg_attr(feature = "catalogs", allow(dead_code))]
    pub(crate) fn position_sync_not_in_build(&mut self) -> Vec<Effect> {
        let m = self.msg("position-sync-not-in-build");
        self.error(&m);
        vec![Effect::Redraw]
    }
}

/// Gives every catalog command its handler: the stub with the `catalogs`
/// feature, else "not in this version".
pub(crate) fn register(app: &mut App) {
    for &action in COMMANDS {
        let sync = POSITION_SYNC.contains(&action);
        #[cfg(feature = "catalogs")]
        {
            let stub: crate::menu::Handler = if sync {
                App::position_sync_not_ready
            } else {
                App::catalogs_not_ready
            };
            // Saved servers (crate::catalog_servers), then browsing
            // (crate::catalog_browse), then the stubs.
            let handler = crate::catalog_servers::handler(action)
                .or_else(|| crate::catalog_browse::handler(action))
                .or_else(|| crate::catalog_check::handler(action))
                .unwrap_or(stub);
            app.register_handler(action, handler);
        }
        #[cfg(not(feature = "catalogs"))]
        {
            let handler: crate::menu::Handler = if sync {
                App::position_sync_not_in_build
            } else {
                App::catalogs_not_in_build
            };
            app.register_command(action, crate::menu::Availability::NotInThisBuild, handler);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Command;

    #[test]
    fn every_catalog_command_is_pending_until_registered() {
        for action in COMMANDS {
            assert!(crate::menu::PENDING.contains(action), "{action:?}");
        }
        assert_eq!(COMMANDS.len(), 17);
    }

    /// A message that says why a request failed takes one of textweaver's
    /// own fixed sentences, never a library's words or an address.
    #[test]
    fn failures_take_a_fixed_reason_and_echo_no_address() {
        let en = textweaver_lexicon::i18n::Catalog::english();
        for id in MESSAGES {
            let vars = en.variables(id);
            assert!(
                !vars.iter().any(|v| v == "error" || v == "address"),
                "{id}: {vars:?}"
            );
            if id.starts_with("catalog-reason-") {
                assert!(vars.is_empty(), "{id}: {vars:?}");
                assert!(en.tr(id).ends_with('.'), "{id}");
            }
        }
    }

    #[test]
    fn every_catalog_message_is_in_english_once() {
        let en = textweaver_lexicon::i18n::Catalog::english();
        let mut seen = std::collections::BTreeSet::new();
        for id in MESSAGES {
            assert!(en.has(id), "{id} is not in locales/en");
            assert!(seen.insert(*id), "{id} is listed twice");
        }
    }

    #[test]
    fn each_stub_says_in_words_what_is_missing() {
        let mut app = App::new(crate::app::AppConfig::for_tests());
        for &action in COMMANDS {
            // Saved servers (crate::catalog_servers) and browsing
            // (crate::catalog_browse) are built.
            #[cfg(feature = "catalogs")]
            if crate::catalog_servers::handler(action).is_some()
                || crate::catalog_browse::COMMANDS.contains(&action)
                || crate::catalog_check::handler(action).is_some()
            {
                continue;
            }
            app.dispatch(Command::Action(action));
            let said = app.status_text();
            let expected = if POSITION_SYNC.contains(&action) {
                if cfg!(feature = "catalogs") {
                    "Position sync is not built yet"
                } else {
                    "Position sync is not in this version"
                }
            } else if cfg!(feature = "catalogs") {
                "Book catalogs are not built yet"
            } else {
                "Book catalogs are not in this version"
            };
            assert!(said.contains(expected), "{action:?}: {said}");
        }
    }
}

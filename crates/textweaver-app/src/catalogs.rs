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
            let handler: crate::menu::Handler = if sync {
                App::position_sync_not_ready
            } else {
                App::catalogs_not_ready
            };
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
    fn every_catalog_command_is_pending_until_registered_and_in_the_menu() {
        for action in COMMANDS {
            assert!(crate::menu::PENDING.contains(action), "{action:?}");
        }
        assert_eq!(COMMANDS.len(), 17);
    }

    #[test]
    fn each_stub_says_in_words_what_is_missing() {
        let mut app = App::new(crate::app::AppConfig::for_tests());
        for &action in COMMANDS {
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
                "Catalogs are not in this version"
            };
            assert!(said.contains(expected), "{action:?}: {said}");
        }
    }
}

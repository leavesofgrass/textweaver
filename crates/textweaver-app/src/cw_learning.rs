//! The switch for the Morse code learning tools (beta 7, the learning
//! spec's Part A).
//!
//! - **One switch** (`[speech.cw] learning`, the command "Morse learning
//!   tools"): the practice drills, practice mode, the Koch lesson, practice
//!   progress and the Morse code tree ([`crate::menu::LEARNING`]) are in
//!   the menus and the command palette only while it is on. Key setup and
//!   keying never need it. Off by default.
//! - **Hidden means hidden, and honest.** A learning tool run while the
//!   tools are off (a key the user bound, JSON-RPC, a recent row, an exact
//!   id) says "Morse learning tools are off" and how to turn them on, and
//!   does nothing else; it is checked before an open prompt is left.
//! - **Turning the tools off** stops a practice round or closes the tree,
//!   wherever the change comes from: the command, a settings screen,
//!   JSON-RPC, sync or a settings import ([`App::settings_changed`]).
//! - **Only the user's choice is kept.** The command, a settings screen
//!   and JSON-RPC's `set_setting` mark the switch as set
//!   (`learning_explicit`); sync, an import or a profile carry the marker
//!   as it is, never set it.
//! - **Who practiced before sees them** ([`learning_on_load`]): while the
//!   marker is absent, a practice record with a Koch lesson above 1 or a
//!   round, or one that cannot be read, turns the tools on when settings
//!   load. That "on" is decided again at every start: it is never written
//!   to the settings file and never synced ([`App::settings_as_saved`]).

use textweaver_keymap::ActionId;
use textweaver_store::{CwPractice, Paths, Settings};

use crate::app::{App, ListKind};
use crate::command::{Effect, PromptPurpose};
use crate::menu::LEARNING;

/// The setting the switch changes.
pub(crate) const LEARNING_PATH: &str = "speech.cw.learning";

/// The record rule (the learning spec's R1 and R2): turns the tools on in
/// `settings` when the user never set the switch and this computer's
/// practice record shows practice (read without side effects; a record
/// that cannot be read counts). True when it turned them on, so the "on"
/// is known to be the rule's and is kept out of saves and sync.
pub(crate) fn learning_on_load(settings: &mut Settings, paths: Option<&Paths>) -> bool {
    let cw = &mut settings.speech.cw;
    if cw.learning || cw.learning_explicit {
        return false;
    }
    if paths.is_some_and(CwPractice::practiced_before) {
        cw.learning = true;
        return true;
    }
    false
}

/// Registers the switch and the Koch lesson command.
pub(crate) fn register(app: &mut App) {
    app.register_handler(ActionId::CwLearning, App::cw_learning_command);
    app.register_handler(ActionId::CwPracticeLesson, |app| {
        app.cw_practice_action(ActionId::CwPracticeLesson)
    });
}

impl App {
    /// True when `action` is a learning tool and the tools are off.
    pub(crate) fn learning_hidden(&self, action: ActionId) -> bool {
        !self.settings.speech.cw.learning && LEARNING.contains(&action)
    }

    /// What a learning tool says, and does, while the tools are off.
    pub(crate) fn learning_refused(&mut self) -> Vec<Effect> {
        let msg = self.msg("cw-learning-hidden");
        self.tell(&msg);
        vec![Effect::Redraw]
    }

    /// The command "Morse learning tools": turns the tools on or off and
    /// says which, meaning first. Off first stops a round or closes the
    /// tree.
    fn cw_learning_command(&mut self) -> Vec<Effect> {
        let on = !self.settings.speech.cw.learning;
        let old = self.settings.clone();
        self.settings.speech.cw.learning = on;
        self.mark_learning_set();
        self.settings_dirty = true;
        self.cw_learning_changed(&old, LEARNING_PATH);
        let msg = self.msg(if on {
            "cw-learning-on"
        } else {
            "cw-learning-off"
        });
        self.tell(&msg);
        vec![Effect::Redraw]
    }

    /// The user set the switch (the command, a settings screen, JSON-RPC's
    /// `set_setting`): the record rule no longer decides it, and the value
    /// is now the user's, saved and synced with its marker.
    pub(crate) fn mark_learning_set(&mut self) {
        self.settings.speech.cw.learning_explicit = true;
        self.learning_from_record = false;
    }

    /// Where a change to the switch is applied, from any source: turned
    /// off, a round stops or the tree closes, as Escape would. A value
    /// that arrives from elsewhere (sync, a profile) is no longer the
    /// record rule's, so it is saved as it is.
    pub(crate) fn cw_learning_changed(&mut self, old: &Settings, _path: &str) {
        let now = self.settings.speech.cw.learning;
        if now != old.speech.cw.learning {
            self.learning_from_record = false;
        }
        if old.speech.cw.learning && !now {
            self.cw_learning_put_away();
        }
    }

    /// `settings` as they are written to the settings file and sent to
    /// sync: an "on" that only the record rule gave is left out, so it
    /// is decided again at the next start and never travels.
    pub(crate) fn settings_as_saved(&self, settings: &Settings) -> Settings {
        let mut saved = settings.clone();
        if self.learning_from_record && !saved.speech.cw.learning_explicit {
            saved.speech.cw.learning = false;
        }
        saved
    }

    /// After a settings import: the record rule decides the switch again
    /// for the imported settings, and a switch that went from on to off
    /// puts a round or the tree away.
    pub(crate) fn cw_learning_imported(&mut self, old: &Settings) {
        self.learning_from_record = learning_on_load(&mut self.settings, self.paths.as_ref());
        if old.speech.cw.learning && !self.settings.speech.cw.learning {
            self.cw_learning_put_away();
        }
    }

    /// What a search offers for `action`: the switch in place of a hidden
    /// learning tool, so "koch", "practice" or "tree" in the palette finds
    /// the switch while the tools are off; else `action` itself.
    pub(crate) fn learning_stand_in(&self, action: ActionId) -> ActionId {
        if self.learning_hidden(action) {
            ActionId::CwLearning
        } else {
            action
        }
    }

    /// Stops a practice round, leaving its prompt, and closes the tree and
    /// the progress list.
    /// Keying is left as it was, except that a sending round gives back
    /// keying it turned on, as it always does.
    pub(crate) fn cw_learning_put_away(&mut self) {
        if self.cw_practice_running() {
            // The round's prompt goes with it. A command run over the
            // prompt has already left it (run_action), so its purpose is
            // what tells, not the mode.
            if crate::cw_practice::practice_purpose(self.prompt_purpose) {
                self.leave_prompt();
                if self
                    .prompt_model
                    .as_ref()
                    .is_some_and(|p| crate::cw_practice::practice_purpose(p.purpose))
                {
                    self.prompt_model = None;
                }
            }
            let _ = self.cw_practice_stop();
        }
        // The Koch lesson prompt goes too, changing nothing.
        if self.mode.is_prompt() && self.prompt_purpose == PromptPurpose::CwLesson {
            self.leave_prompt();
        }
        if self
            .prompt_model
            .as_ref()
            .is_some_and(|p| p.purpose == PromptPurpose::CwLesson)
        {
            self.prompt_model = None;
        }
        if self.list == Some(ListKind::CwTree) {
            // The tree's tick lets its state go once its list is gone.
            self.list = None;
            self.list_model = None;
        }
        // The progress list closes too, as the tree does.
        let progress = self.msg("name-cw-practice-progress");
        if self.list == Some(ListKind::Info)
            && self
                .list_model
                .as_ref()
                .is_some_and(|l| l.title == progress)
        {
            self.list = None;
            self.list_model = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use textweaver_speech::Caps;
    use textweaver_store::{ImportMode, SettingsStore};

    use super::*;
    use crate::command::Command;

    /// Settings import (review finding 5): the record rule decides the
    /// switch again for the imported settings, and the switch going from
    /// on to off puts a round away.
    #[test]
    fn an_import_reapplies_the_record_rule_and_puts_a_round_away() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::under(dir.path());
        CwPractice {
            koch_lesson: 4,
            ..CwPractice::default()
        }
        .save(&paths)
        .unwrap();
        let (speech, _log) = crate::testing::recording_service_with("cw", Caps::RAW_TEXT).unwrap();
        let mut settings = Settings::default();
        settings.speech.cw.practice_groups = 2;
        settings.speech.cw.practice_group = 5;
        let mut app = App::new(crate::AppConfig {
            speech,
            self_voicing: true,
            backend_name: "CW (Morse code)".into(),
            settings,
            paths: Some(paths.clone()),
            ..crate::AppConfig::for_tests()
        });
        app.seed_cw_practice(11);
        assert!(app.settings.speech.cw.learning, "on from the record");
        app.dispatch(Command::Action(ActionId::CwPracticeKoch));
        assert!(app.cw_practice_running(), "a round runs");

        // An export with the tools set off by the user.
        let mut off = Settings::default();
        off.speech.cw.learning_explicit = true;
        let store = SettingsStore::new(paths.clone());
        let text = toml::to_string(&off).unwrap();
        let plan = store.plan_import(&text, ImportMode::Merge).unwrap();
        app.apply_import(plan);
        assert!(!app.settings.speech.cw.learning, "the user's off, imported");
        assert!(!app.cw_practice_running(), "the round was put away");
        assert!(app.prompt_model.is_none());

        // An import with no marker: the record rule turns them on again,
        // and that "on" is not saved.
        let mut unmarked = Settings::default();
        unmarked.display.wrap_width = 72;
        let text = toml::to_string(&unmarked).unwrap();
        let plan = store.plan_import(&text, ImportMode::Merge).unwrap();
        app.apply_import(plan);
        assert!(app.settings.speech.cw.learning, "on from the record again");
        assert!(app.learning_from_record);
        assert!(!app.settings_as_saved(&app.settings).speech.cw.learning);
    }
}

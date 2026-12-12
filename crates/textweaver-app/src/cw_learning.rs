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
//!   JSON-RPC or sync ([`App::settings_changed`]).
//! - **Who practiced before keeps them** ([`learning_on_load`]): while the
//!   user has never set the switch (`learning_explicit` is false), a
//!   practice record with a Koch lesson above 1 or a round, or one that
//!   cannot be read, turns the tools on when settings load; the next save
//!   writes it. Once the user sets the switch, its value stands.

use textweaver_keymap::ActionId;
use textweaver_store::{CwPractice, Paths, Settings};

use crate::app::{App, ListKind};
use crate::command::{Effect, PromptPurpose};
use crate::menu::{Availability, LEARNING};

/// The setting the switch changes.
pub(crate) const LEARNING_PATH: &str = "speech.cw.learning";

/// The record rule, decided once when settings load (the learning spec's
/// R1 and R2): turns the tools on in `settings` when the user never set
/// the switch and this computer's practice record shows practice (read
/// without side effects; a record that cannot be read counts).
pub(crate) fn learning_on_load(settings: &mut Settings, paths: Option<&Paths>) {
    let cw = &mut settings.speech.cw;
    if cw.learning || cw.learning_explicit {
        return;
    }
    if paths.is_some_and(CwPractice::practiced_before) {
        cw.learning = true;
    }
}

/// Registers the switch, and the Koch lesson command as not yet available.
pub(crate) fn register(app: &mut App) {
    app.register_handler(ActionId::CwLearning, App::cw_learning_command);
    // Declared by the learning spec's first builder; the second builder's
    // work (B3, the lesson prompt) registers its handler with
    // `register_handler` in its place. Until then it is hidden from the
    // menus and the palette, and run some other way it says it is not
    // available in this version.
    app.register_command(
        ActionId::CwPracticeLesson,
        Availability::NotInThisBuild,
        |app| app.say_not_available(ActionId::CwPracticeLesson),
    );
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

    /// Where a change to the switch is applied, from any source: the user
    /// set it, so the record rule no longer decides it; turned off, a round
    /// stops or the tree closes, as Escape would.
    pub(crate) fn cw_learning_changed(&mut self, old: &Settings, path: &str) {
        let now = self.settings.speech.cw.learning;
        if path == LEARNING_PATH || now != old.speech.cw.learning {
            self.settings.speech.cw.learning_explicit = true;
        }
        if old.speech.cw.learning && !now {
            self.cw_learning_put_away();
        }
    }

    /// Stops a practice round, leaving its prompt, and closes the tree.
    /// Keying is left as it was, except that a sending round gives back
    /// keying it turned on, as it always does.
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

    fn cw_learning_put_away(&mut self) {
        if self.cw_practice_running() {
            // The round's prompt goes with it. A command run over the
            // prompt has already left it (run_action), so its purpose is
            // what tells, not the mode.
            if matches!(
                self.prompt_purpose,
                PromptPurpose::CwCopy | PromptPurpose::CwSend
            ) {
                self.leave_prompt();
                if self.prompt_model.as_ref().is_some_and(|p| {
                    matches!(p.purpose, PromptPurpose::CwCopy | PromptPurpose::CwSend)
                }) {
                    self.prompt_model = None;
                }
            }
            let _ = self.cw_practice_stop();
        }
        if self.list == Some(ListKind::CwTree) {
            // The tree's tick lets its state go once its list is gone.
            self.list = None;
            self.list_model = None;
        }
    }
}

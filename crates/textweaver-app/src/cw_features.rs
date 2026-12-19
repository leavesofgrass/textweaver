//! The one switch for every Morse code feature (beta 8; the page turner
//! keying spec, part I).
//!
//! - **One switch** (`[speech.cw] features`, "Morse code features" in
//!   Settings, Voice and speech): while it is off, neither app shows
//!   anything Morse. No Morse command is in a menu, the command palette,
//!   the keyboard help or Help's search ([`MORSE`]); no Morse code settings
//!   section, and no Morse setting in a search or All settings
//!   (`App::settings_schema` keeps them as textweaver's own); no CW among
//!   the speech engines. Keying cannot start, so no keyboard key, mouse
//!   button or MIDI input is taken, and the MIDI list is never read. Off by
//!   default. The `tw cw` commands run either way.
//! - **Hidden means honest.** A Morse command run while the switch is off
//!   (a key the user bound, JSON-RPC, an exact id) says "Morse code
//!   features are off." and names the setting, and does nothing else
//!   (`App::morse_refused`).
//! - **Who used Morse sees it** (`features_on_load`): while the user
//!   never set the switch, it is turned on once, and said on the status
//!   line, for a reader whose settings or records show Morse use: CW as
//!   the speech engine, any `[speech.cw]` value other than its default, a
//!   practice record, or the learning tools' switch on. That "on" is then
//!   the reader's, saved with its mark, so it is said once.
//! - **Turning it off in use** (`App::cw_features_changed`) stops keying,
//!   closes the key setup, the comfort check, a practice round, the tree
//!   and the practice progress, and moves speech off CW to the default
//!   engine, saying so. Nothing in the settings file is erased, so turning
//!   it on again brings everything back.
//! - **The learning tools' switch** (crate::cw_learning) stays as a second
//!   level under this one, with its own rule.
//!
//! Other modules ask [`App::morse_features_shown`].

use textweaver_keymap::ActionId;
use textweaver_store::{CwPractice, CwSettings, Paths, Settings};

use crate::app::{App, ListKind};
use crate::command::Effect;

/// The setting the switch changes.
pub(crate) const FEATURES_PATH: &str = crate::settings_sections::MORSE_SWITCH;

/// Every Morse code command: offered in the menus, the command palette,
/// the keyboard help and Help's search only while Morse code features are
/// on ([`App::is_available`]). Run some other way while they are off, each
/// says so and does nothing else. The learning tools
/// ([`crate::menu::LEARNING`]) are among them, with their own switch as a
/// second level.
pub const MORSE: &[ActionId] = &[
    ActionId::CwKeying,
    ActionId::CwMouseKeying,
    ActionId::CwKeyingSlower,
    ActionId::CwKeyingFaster,
    ActionId::CwSetupKey,
    ActionId::CwChooseInput,
    ActionId::CwComfortCheck,
    ActionId::CwLearning,
    ActionId::CwPracticeKoch,
    ActionId::CwPracticeCharacters,
    ActionId::CwPracticeWords,
    ActionId::CwPracticeCallsigns,
    ActionId::CwPracticeDocument,
    ActionId::CwPracticeMode,
    ActionId::CwPracticeLesson,
    ActionId::CwPracticeProgress,
    ActionId::CwTree,
];

/// CW's engine id.
const CW: &str = textweaver_engines::cw::BACKEND_ID;

/// True when `settings` or this computer's practice record show Morse
/// use (the spec's I3): CW as the speech engine, a `[speech.cw]` value
/// other than its default (the learning tools' switch on among them), or a
/// practice record that shows practice (read without side effects; one
/// that cannot be read counts, as for the learning tools).
pub(crate) fn shows_morse_use(settings: &Settings, paths: Option<&Paths>) -> bool {
    if settings.speech.backend.trim().eq_ignore_ascii_case(CW) {
        return true;
    }
    let mut cw = settings.speech.cw.clone();
    // The switch and its mark are not use.
    cw.features = false;
    cw.features_explicit = false;
    if cw != CwSettings::default() {
        return true;
    }
    paths.is_some_and(CwPractice::practiced_before)
}

/// The load rule (I3): turns Morse code features on in `settings` when the
/// user never set the switch and the settings or records show Morse use.
/// The "on" is marked as set, so it is saved, synced and said once. True
/// when it turned them on.
pub(crate) fn features_on_load(settings: &mut Settings, paths: Option<&Paths>) -> bool {
    let cw = &settings.speech.cw;
    if cw.features || cw.features_explicit {
        return false;
    }
    if shows_morse_use(settings, paths) {
        let cw = &mut settings.speech.cw;
        cw.features = true;
        cw.features_explicit = true;
        return true;
    }
    false
}

impl App {
    /// True while Morse code features are shown (`[speech.cw] features`):
    /// the one question every Morse feature asks before it shows itself,
    /// takes a key or opens a MIDI input.
    pub fn morse_features_shown(&self) -> bool {
        self.settings.speech.cw.features
    }

    /// True when `action` is a Morse code command and the features are
    /// off.
    pub(crate) fn morse_hidden(&self, action: ActionId) -> bool {
        !self.morse_features_shown() && MORSE.contains(&action)
    }

    /// What a Morse command says, and does, while the features are off.
    pub(crate) fn morse_refused(&mut self) -> Vec<Effect> {
        let msg = self.msg("cw-features-hidden");
        self.tell(&msg);
        vec![Effect::Redraw]
    }

    /// Why setting `path` to `value` is refused while the features are
    /// off: choosing CW as the speech engine.
    pub(crate) fn morse_setting_refused(
        &self,
        path: &str,
        value: &serde_json::Value,
    ) -> Option<String> {
        let cw_engine = path == "speech.backend"
            && value
                .as_str()
                .is_some_and(|v| v.trim().eq_ignore_ascii_case(CW));
        (cw_engine && !self.morse_features_shown()).then(|| self.msg("cw-features-hidden"))
    }

    /// The user set the switch (a settings screen, JSON-RPC's
    /// `set_setting`): the load rule no longer decides it.
    pub(crate) fn mark_features_set(&mut self) {
        self.settings.speech.cw.features_explicit = true;
    }

    /// Where a change to the switch is applied, from any source (a
    /// settings screen, JSON-RPC, sync, a profile, an import): turned off,
    /// Morse work in use is put away and speech leaves CW (I4). What is to
    /// be said about the engine waits in `features_note`.
    pub(crate) fn cw_features_changed(&mut self, old: &Settings) {
        if old.speech.cw.features && !self.morse_features_shown() {
            self.cw_features_put_away();
        }
        // Turned on: the MIDI list, never read while off, is read now for
        // the Morse key input's row.
        if !old.speech.cw.features && self.morse_features_shown() {
            self.refresh_device_lists();
        }
    }

    /// The note `cw_features_changed` left, if any, said now: for a change
    /// that comes from somewhere other than `set_setting`, which adds it to
    /// its own words.
    pub(crate) fn tell_features_note(&mut self) {
        if let Some(note) = self.features_note.take() {
            self.tell(&note);
        }
    }

    /// The load rule turned the features on in `App::new` or a settings
    /// import: said once, on the status line and to the screen reader,
    /// without textweaver's own voice talking over the start.
    pub(crate) fn say_features_turned_on(&mut self) {
        let msg = self.msg("cw-features-turned-on");
        self.say_kind_voiced(
            &msg,
            textweaver_a11y::Verbosity::Low,
            textweaver_a11y::Priority::Polite,
            textweaver_a11y::Importance::Answer,
            Some(false),
        );
    }

    /// After a settings import: the load rule decides the switch again for
    /// the imported settings, and a switch that went from on to off puts
    /// Morse work away.
    pub(crate) fn cw_features_imported(&mut self, old: &Settings) {
        if features_on_load(&mut self.settings, self.paths.as_ref()) {
            self.settings_dirty = true;
            self.say_features_turned_on();
        }
        self.cw_features_changed(old);
        self.tell_features_note();
    }

    /// Stops keying, closes every Morse list and prompt, and moves speech
    /// off CW. Nothing in the settings is erased but the speech engine's
    /// choice of CW.
    fn cw_features_put_away(&mut self) {
        // The learning tools first: a practice round, its prompt, the
        // Koch lesson prompt, the tree and the progress list.
        self.cw_learning_put_away();
        // The key setup (it may turn keying back on as it ends; keying is
        // stopped below).
        self.cw_setup_drop();
        if matches!(self.list, Some(ListKind::CwSetup(_))) {
            self.list = None;
            self.list_model = None;
        }
        // The comfort check.
        self.cw_comfort_end();
        if self.list == Some(ListKind::CwComfort) {
            self.list = None;
            self.list_model = None;
        }
        if self.cw_keying_active() {
            self.cw_keying_stop_quiet();
        }
        // Speech is never silent: CW, chosen as the engine, gives way to
        // the default engine, restarted at once when CW is the one
        // speaking. Done once, however many paths a change names.
        if self.settings.speech.backend.trim().eq_ignore_ascii_case(CW) {
            self.settings.speech.backend = Settings::default().speech.backend;
            self.settings_dirty = true;
            self.features_note = Some(self.msg("cw-features-engine-moved"));
            if self.speech.backend_id() == CW {
                let _ = self.restart_speech_command();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_morse_command_is_a_cw_command() {
        for a in ActionId::ALL {
            let cw = a.id().starts_with("cw_");
            assert_eq!(MORSE.contains(a), cw, "{a:?}");
        }
        for a in crate::menu::LEARNING {
            assert!(MORSE.contains(a), "{a:?} is a Morse command too");
        }
    }

    #[test]
    fn the_load_rule_reads_each_sign() {
        let mut s = Settings::default();
        assert!(!features_on_load(&mut s, None), "a new reader: off");
        assert!(!s.speech.cw.features);

        let mut s = Settings::default();
        s.speech.backend = "cw".into();
        assert!(features_on_load(&mut s, None), "CW as the engine");
        assert!(s.speech.cw.features && s.speech.cw.features_explicit);

        let mut s = Settings::default();
        s.speech.cw.wpm = 30;
        assert!(features_on_load(&mut s, None), "a [speech.cw] value");

        let mut s = Settings::default();
        s.speech.cw.learning = true;
        assert!(features_on_load(&mut s, None), "the learning tools on");

        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::under(dir.path());
        CwPractice {
            koch_lesson: 3,
            ..CwPractice::default()
        }
        .save(&paths)
        .unwrap();
        let mut s = Settings::default();
        assert!(features_on_load(&mut s, Some(&paths)), "a practice record");

        // Set off by the user: the rule never turns it on again.
        let mut s = Settings::default();
        s.speech.backend = "cw".into();
        s.speech.cw.features_explicit = true;
        assert!(!features_on_load(&mut s, Some(&paths)));
        assert!(!s.speech.cw.features);
    }
}

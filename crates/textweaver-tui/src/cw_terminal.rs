//! Morse keying in the terminal reader: keys, mouse buttons and focus
//! reports, and the terminal always put back (the sources spec's Part F).
//!
//! - **Keys.** A key press or release is a contact only where the terminal
//!   sends real key releases, and the reader never takes the system's
//!   word for that: [`ReleaseJudge`] finds it out from the events. Where
//!   release events can arrive at all (the Windows console's records, or
//!   a terminal with the kitty keyboard protocol once the key flags are
//!   pushed) the verdict starts "not yet proven". Elsewhere no keyboard
//!   key keys, and keying says so once in a run.
//! - **Mouse buttons.** Mouse capture is on only while mouse keying and
//!   CW keying are both on, so the terminal's own selection works at every
//!   other time.
//! - **Focus.** Focus reports are asked for while a key or mouse source is
//!   live; a lost focus opens every key and mouse contact.
//! - **Putting back.** What the reader turned on it turns off: each pass
//!   of the loop ([`steps`] from what is on to what is [`wanted`]), on the
//!   way out, and in the panic hook ([`restore_now`]). It never undoes
//!   what it did not do.
//!
//! A Control key pressed alone gives no event in the terminals tried, so
//! the Control keys are not Morse keys here, until one arrives.

use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use ratatui::crossterm::Command as _;
use ratatui::crossterm::event::{
    DisableFocusChange, DisableMouseCapture, EnableFocusChange, EnableMouseCapture, KeyCode,
    KeyEvent, KeyboardEnhancementFlags, MediaKeyCode, ModifierKeyCode, PopKeyboardEnhancementFlags,
    PushKeyboardEnhancementFlags,
};
use textweaver_app::App;
use textweaver_app::cw_source::{CwFrontend, KeyName, ReleaseJudge, Releases};

/// The three things the reader may turn on in the terminal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TermState {
    /// The keyboard enhancement flags that report key releases.
    pub key_flags: bool,
    /// Mouse capture.
    pub mouse: bool,
    /// Focus reports.
    pub focus: bool,
}

/// One change to the terminal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TermStep {
    /// Push the key flags.
    PushKeyFlags,
    /// Pop them.
    PopKeyFlags,
    /// Capture the mouse.
    MouseOn,
    /// Stop capturing it.
    MouseOff,
    /// Ask for focus reports.
    FocusOn,
    /// Stop asking.
    FocusOff,
}

impl TermStep {
    /// True for a step that turns something off.
    pub fn is_off(self) -> bool {
        matches!(
            self,
            TermStep::PopKeyFlags | TermStep::MouseOff | TermStep::FocusOff
        )
    }

    /// `state` after this step.
    pub fn after(self, mut state: TermState) -> TermState {
        match self {
            TermStep::PushKeyFlags => state.key_flags = true,
            TermStep::PopKeyFlags => state.key_flags = false,
            TermStep::MouseOn => state.mouse = true,
            TermStep::MouseOff => state.mouse = false,
            TermStep::FocusOn => state.focus = true,
            TermStep::FocusOff => state.focus = false,
        }
        state
    }
}

/// What is known of this terminal at launch. Not whether its key
/// releases are real: that is the judge's to find out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TermCan {
    /// Release events can arrive at all.
    pub release_events: bool,
    /// The terminal has the keyboard protocol: release events arrive only
    /// after the key flags are pushed.
    pub needs_key_flags: bool,
}

impl TermCan {
    /// The Windows console: its records include releases, and whether they
    /// are real is the judge's question. Known without asking anything.
    pub const CONSOLE: TermCan = TermCan {
        release_events: true,
        needs_key_flags: false,
    };

    /// A terminal with the keyboard protocol: releases arrive once the key
    /// flags are pushed. What the reader presumes until it has asked.
    pub const PROTOCOL: TermCan = TermCan {
        release_events: true,
        needs_key_flags: true,
    };

    /// What is known at launch, before the event loop starts (the only
    /// time the terminal may be asked): the console on `windows`, asked
    /// nothing; elsewhere, when `keys_on` (keying by keys is on in the
    /// saved settings), the answer of `ask`; otherwise `None`, nothing is
    /// asked, and the reader presumes the protocol and proves it from the
    /// events ([`crate::Tui::presume_term_can`]).
    pub fn at_launch(
        windows: bool,
        keys_on: bool,
        ask: &mut dyn FnMut() -> TermCan,
    ) -> Option<Self> {
        if windows {
            return Some(TermCan::CONSOLE);
        }
        keys_on.then(ask)
    }

    /// Asks the terminal whether it has the keyboard protocol. This writes
    /// a query and waits for the answer (up to about two seconds where
    /// none comes), so it is done only at launch, before the event loop
    /// reads anything. The time taken is logged when it is slow.
    pub fn ask() -> Self {
        let started = Instant::now();
        let protocol = ratatui::crossterm::terminal::supports_keyboard_enhancement()
            .unwrap_or_else(|e| {
                log::info!("cannot ask the terminal about key releases: {e}");
                false
            });
        let took = started.elapsed();
        if took.as_millis() > 200 {
            log::info!(
                "the terminal took {} ms to answer about key releases",
                took.as_millis()
            );
        }
        TermCan {
            release_events: protocol,
            needs_key_flags: protocol,
        }
    }

    /// Where the judge starts.
    pub fn start(self) -> Releases {
        if self.release_events {
            Releases::Unproven
        } else {
            Releases::NotReal
        }
    }
}

/// The steps from `have` to `want`, and no others. Things are turned off
/// before others are turned on, the key flags last on and first off.
pub fn steps(have: TermState, want: TermState) -> Vec<TermStep> {
    let mut out = Vec::new();
    if have.key_flags && !want.key_flags {
        out.push(TermStep::PopKeyFlags);
    }
    if have.mouse && !want.mouse {
        out.push(TermStep::MouseOff);
    }
    if have.focus && !want.focus {
        out.push(TermStep::FocusOff);
    }
    if !have.focus && want.focus {
        out.push(TermStep::FocusOn);
    }
    if !have.mouse && want.mouse {
        out.push(TermStep::MouseOn);
    }
    if !have.key_flags && want.key_flags {
        out.push(TermStep::PushKeyFlags);
    }
    out
}

/// What the terminal should be in now: the key flags while keyboard keys
/// key in a terminal that needs them, mouse capture while mouse buttons
/// key, and focus reports while either does.
pub fn wanted(app: &App, can: TermCan) -> TermState {
    let keys = app.cw_keys_live();
    let mouse = app.cw_mouse_live();
    TermState {
        key_flags: keys && can.needs_key_flags,
        mouse,
        focus: keys || mouse,
    }
}

/// The key flags pushed while keyboard keys key.
pub fn key_flags() -> KeyboardEnhancementFlags {
    KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES
        | KeyboardEnhancementFlags::REPORT_EVENT_TYPES
        | KeyboardEnhancementFlags::REPORT_ALL_KEYS_AS_ESCAPE_CODES
        | KeyboardEnhancementFlags::REPORT_ALTERNATE_KEYS
}

/// The escape sequence of one step.
pub fn sequence(step: TermStep) -> String {
    let mut s = String::new();
    let _ = match step {
        TermStep::PushKeyFlags => PushKeyboardEnhancementFlags(key_flags()).write_ansi(&mut s),
        TermStep::PopKeyFlags => PopKeyboardEnhancementFlags.write_ansi(&mut s),
        TermStep::MouseOn => EnableMouseCapture.write_ansi(&mut s),
        TermStep::MouseOff => DisableMouseCapture.write_ansi(&mut s),
        TermStep::FocusOn => EnableFocusChange.write_ansi(&mut s),
        TermStep::FocusOff => DisableFocusChange.write_ansi(&mut s),
    };
    s
}

/// Writes one step as its escape sequence.
pub fn apply(out: &mut impl io::Write, step: TermStep) -> io::Result<()> {
    out.write_all(sequence(step).as_bytes())?;
    out.flush()
}

/// What is on in the real terminal, for [`restore_now`]. Only
/// [`apply_live`] changes these.
static KEY_FLAGS_ON: AtomicBool = AtomicBool::new(false);
static MOUSE_ON: AtomicBool = AtomicBool::new(false);
static FOCUS_ON: AtomicBool = AtomicBool::new(false);

fn live_state() -> TermState {
    TermState {
        key_flags: KEY_FLAGS_ON.load(Ordering::SeqCst),
        mouse: MOUSE_ON.load(Ordering::SeqCst),
        focus: FOCUS_ON.load(Ordering::SeqCst),
    }
}

fn set_live_state(s: TermState) {
    KEY_FLAGS_ON.store(s.key_flags, Ordering::SeqCst);
    MOUSE_ON.store(s.mouse, Ordering::SeqCst);
    FOCUS_ON.store(s.focus, Ordering::SeqCst);
}

/// Applies one step to the real terminal, the way crossterm does it on
/// this system (on Windows the console's own calls for the mouse), and
/// records what is on.
pub fn apply_live(step: TermStep) -> io::Result<()> {
    apply_recorded(step, &mut write_live)
}

/// One step to the real terminal through crossterm, recording nothing.
fn write_live(step: TermStep) -> io::Result<()> {
    use ratatui::crossterm::execute;
    let mut out = io::stdout();
    match step {
        TermStep::PushKeyFlags => execute!(out, PushKeyboardEnhancementFlags(key_flags())),
        TermStep::PopKeyFlags => execute!(out, PopKeyboardEnhancementFlags),
        TermStep::MouseOn => execute!(out, EnableMouseCapture),
        TermStep::MouseOff => execute!(out, DisableMouseCapture),
        TermStep::FocusOn => execute!(out, EnableFocusChange),
        TermStep::FocusOff => execute!(out, DisableFocusChange),
    }
}

/// Applies one step through `write` and records what is on, for
/// [`restore_with`]. A step that turns something off counts as done even
/// when it fails, so it is never tried again in a loop. [`apply_live`]
/// is this with the real terminal; a test gives a writer.
pub fn apply_recorded(
    step: TermStep,
    write: &mut dyn FnMut(TermStep) -> io::Result<()>,
) -> io::Result<()> {
    let result = write(step);
    if result.is_ok() || step.is_off() {
        set_live_state(step.after(live_state()));
    }
    result
}

/// What the record says is on in the terminal.
pub fn recorded() -> TermState {
    live_state()
}

/// Turns off whatever of `have` is on, through `apply`, and returns what
/// is still on: nothing, since a failed step that turns something off is
/// logged and counted as off.
pub fn put_back(have: TermState, apply: &mut dyn FnMut(TermStep) -> io::Result<()>) -> TermState {
    let mut state = have;
    for step in steps(have, TermState::default()) {
        if let Err(e) = apply(step) {
            log::warn!("cannot put the terminal back ({step:?}): {e}");
        }
        state = step.after(state);
    }
    state
}

/// Undoes whatever the reader turned on in the real terminal. For the
/// exit path and the panic hook, before `ratatui::restore` runs.
pub fn restore_now() {
    restore_with(&mut write_live);
}

/// Undoes, through `write`, whatever the record says is on, and clears
/// the record, so a second call writes nothing. [`restore_now`] is this
/// with the real terminal; the panic hook and the way out both call it.
pub fn restore_with(write: &mut dyn FnMut(TermStep) -> io::Result<()>) {
    put_back(live_state(), &mut |s| apply_recorded(s, write));
}

/// A crossterm key as a key name, read as its place on a United States
/// keyboard: a character and its shifted form are the same key (a left
/// brace is the left bracket key, a capital letter its letter). `None`
/// for a key outside the list of Morse key names, or one that may not be
/// chosen.
pub fn key_name(code: KeyCode) -> Option<KeyName> {
    let name: String = match code {
        KeyCode::Char(c) => return char_key_name(c),
        KeyCode::Enter => "Enter".into(),
        KeyCode::Tab | KeyCode::BackTab => "Tab".into(),
        KeyCode::Backspace => "Backspace".into(),
        KeyCode::Delete => "Delete".into(),
        KeyCode::Left => "ArrowLeft".into(),
        KeyCode::Right => "ArrowRight".into(),
        KeyCode::Up => "ArrowUp".into(),
        KeyCode::Down => "ArrowDown".into(),
        KeyCode::Home => "Home".into(),
        KeyCode::End => "End".into(),
        KeyCode::PageUp => "PageUp".into(),
        KeyCode::PageDown => "PageDown".into(),
        KeyCode::F(n) => format!("F{n}"),
        KeyCode::Modifier(ModifierKeyCode::LeftControl) => "ControlLeft".into(),
        KeyCode::Modifier(ModifierKeyCode::RightControl) => "ControlRight".into(),
        // Sent apart from the character keys only with the terminal's key
        // reporting on (the kitty protocol).
        KeyCode::PrintScreen => "PrintScreen".into(),
        KeyCode::Pause => "Pause".into(),
        KeyCode::Media(m) => match media_name(m) {
            Some(n) => n.into(),
            None => return None,
        },
        _ => return None,
    };
    KeyName::parse(&name).ok()
}

/// A media key's code name, for those a key may be.
fn media_name(m: MediaKeyCode) -> Option<&'static str> {
    Some(match m {
        MediaKeyCode::RaiseVolume => "AudioVolumeUp",
        MediaKeyCode::LowerVolume => "AudioVolumeDown",
        MediaKeyCode::MuteVolume => "AudioVolumeMute",
        MediaKeyCode::PlayPause => "MediaPlayPause",
        MediaKeyCode::TrackNext => "MediaTrackNext",
        MediaKeyCode::TrackPrevious => "MediaTrackPrevious",
        MediaKeyCode::Stop => "MediaStop",
        _ => return None,
    })
}

/// The code name of any key a terminal reports, for the key setup's
/// "press any key" (Part E): the keys keying may use as [`key_name`] gives
/// them, and the rest as the window's code names, so the app can name them
/// and say they cannot key. `None` for what a terminal cannot tell apart
/// (a character with no key of its own on a United States keyboard).
pub fn code_name(code: KeyCode) -> Option<String> {
    if let Some(k) = key_name(code) {
        return Some(k.as_str().to_owned());
    }
    let name = match code {
        KeyCode::Esc => "Escape",
        KeyCode::Insert => "Insert",
        KeyCode::CapsLock => "CapsLock",
        KeyCode::NumLock => "NumLock",
        KeyCode::ScrollLock => "ScrollLock",
        KeyCode::Menu => "ContextMenu",
        KeyCode::Modifier(m) => match m {
            ModifierKeyCode::LeftShift => "ShiftLeft",
            ModifierKeyCode::RightShift => "ShiftRight",
            ModifierKeyCode::LeftAlt => "AltLeft",
            ModifierKeyCode::RightAlt => "AltRight",
            ModifierKeyCode::LeftSuper | ModifierKeyCode::LeftMeta => "MetaLeft",
            ModifierKeyCode::RightSuper | ModifierKeyCode::RightMeta => "MetaRight",
            _ => return None,
        },
        _ => return None,
    };
    Some(name.to_owned())
}

/// The key that types `c` on a United States keyboard, with or without
/// Shift.
fn char_key_name(c: char) -> Option<KeyName> {
    let name: String = if c.is_ascii_alphabetic() {
        format!("Key{}", c.to_ascii_uppercase())
    } else if c.is_ascii_digit() {
        format!("Digit{c}")
    } else {
        let name = match c {
            ')' => "Digit0",
            '!' => "Digit1",
            '@' => "Digit2",
            '#' => "Digit3",
            '$' => "Digit4",
            '%' => "Digit5",
            '^' => "Digit6",
            '&' => "Digit7",
            '*' => "Digit8",
            '(' => "Digit9",
            '`' | '~' => "Backquote",
            '-' | '_' => "Minus",
            '=' | '+' => "Equal",
            '[' | '{' => "BracketLeft",
            ']' | '}' => "BracketRight",
            '\\' | '|' => "Backslash",
            ';' | ':' => "Semicolon",
            '\'' | '"' => "Quote",
            ',' | '<' => "Comma",
            '.' | '>' => "Period",
            '/' | '?' => "Slash",
            ' ' => "Space",
            _ => return None,
        };
        name.into()
    };
    KeyName::parse(&name).ok()
}

/// The terminal reader's keying state, kept by [`crate::Tui`].
#[derive(Debug)]
pub(crate) struct CwTerm {
    /// What the terminal can do; `None` until the reader was told, and
    /// then nothing is declared to keying and nothing keys.
    pub(crate) can: Option<TermCan>,
    /// The judge of key releases.
    pub(crate) judge: ReleaseJudge,
    /// A Control key event arrived in this run: proof that they do.
    pub(crate) control_seen: bool,
    /// Capturing the mouse failed: the mouse does not key in this run.
    pub(crate) mouse_failed: bool,
    /// A press held back until the event behind it is read, with the
    /// time it was read.
    pub(crate) held: Option<(KeyEvent, KeyName, Instant)>,
    /// The keys that were chosen when keyboard keying was refused: their
    /// events are swallowed until they have been quiet a second.
    pub(crate) refused: Vec<KeyName>,
    /// The judge's clock starts here.
    pub(crate) origin: Instant,
    /// What the reader has turned on in the terminal.
    pub(crate) have: TermState,
    /// What failed to turn on: not tried again in this run.
    pub(crate) failed: TermState,
    /// What was last declared to keying.
    pub(crate) declared: Option<CwFrontend>,
    /// The Control keys down as contacts: a chord opens them at once.
    pub(crate) control_down: Vec<KeyName>,
    /// The event read last had another waiting behind it: the event read
    /// now was waiting, so its read time says nothing of when it came.
    pub(crate) prev_followed: bool,
    /// The terminal was not asked: the protocol is presumed until the
    /// events prove or disprove it.
    pub(crate) presumed: bool,
    /// The chosen keys pressed and not yet released, while presumed.
    pub(crate) down: Vec<KeyName>,
}

impl Default for CwTerm {
    fn default() -> Self {
        CwTerm {
            can: None,
            judge: ReleaseJudge::new(Releases::NotReal),
            control_seen: false,
            mouse_failed: false,
            held: None,
            refused: Vec::new(),
            origin: Instant::now(),
            have: TermState::default(),
            failed: TermState::default(),
            declared: None,
            control_down: Vec::new(),
            prev_followed: false,
            presumed: false,
            down: Vec::new(),
        }
    }
}

impl CwTerm {
    /// `at` on the judge's clock, in milliseconds.
    pub(crate) fn ms(&self, at: Instant) -> f64 {
        at.saturating_duration_since(self.origin).as_secs_f64() * 1000.0
    }

    /// What this frontend routes to keying, as it knows it now.
    pub(crate) fn frontend(&self) -> Option<CwFrontend> {
        let can = self.can?;
        let key_releases = if can.release_events {
            self.judge.verdict()
        } else {
            Releases::NotReal
        };
        Some(CwFrontend {
            key_releases,
            control_keys: self.control_seen,
            mouse: !self.mouse_failed,
            terminal: true,
        })
    }

    /// What the terminal should be in, less what failed to turn on.
    pub(crate) fn wanted(&self, app: &App) -> TermState {
        let Some(can) = self.can else {
            return TermState::default();
        };
        let w = wanted(app, can);
        TermState {
            key_flags: w.key_flags && !self.failed.key_flags,
            mouse: w.mouse && !self.failed.mouse,
            focus: w.focus && !self.failed.focus,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_states() -> Vec<TermState> {
        let mut out = Vec::new();
        for bits in 0u8..8 {
            out.push(TermState {
                key_flags: bits & 1 != 0,
                mouse: bits & 2 != 0,
                focus: bits & 4 != 0,
            });
        }
        out
    }

    #[test]
    fn steps_reach_every_state_from_every_state() {
        for have in all_states() {
            for want in all_states() {
                let s = steps(have, want);
                let reached = s.iter().fold(have, |st, step| step.after(st));
                assert_eq!(reached, want, "{have:?} to {want:?}: {s:?}");
                // No step is wasted.
                let changes = usize::from(have.key_flags != want.key_flags)
                    + usize::from(have.mouse != want.mouse)
                    + usize::from(have.focus != want.focus);
                assert_eq!(s.len(), changes);
            }
        }
    }

    #[test]
    fn every_step_has_a_sequence() {
        for step in [
            TermStep::PushKeyFlags,
            TermStep::PopKeyFlags,
            TermStep::MouseOn,
            TermStep::MouseOff,
            TermStep::FocusOn,
            TermStep::FocusOff,
        ] {
            let s = sequence(step);
            assert!(s.starts_with('\u{1b}'), "{step:?}: {s:?}");
        }
        assert_eq!(sequence(TermStep::FocusOn), "\u{1b}[?1004h");
        assert_eq!(sequence(TermStep::FocusOff), "\u{1b}[?1004l");
        assert_eq!(sequence(TermStep::PopKeyFlags), "\u{1b}[<1u");
    }

    #[test]
    fn put_back_counts_a_failed_step_as_off() {
        let all = TermState {
            key_flags: true,
            mouse: true,
            focus: true,
        };
        let mut tried = Vec::new();
        let left = put_back(all, &mut |s| {
            tried.push(s);
            Err(io::Error::other("gone"))
        });
        assert_eq!(left, TermState::default());
        assert_eq!(
            tried,
            [
                TermStep::PopKeyFlags,
                TermStep::MouseOff,
                TermStep::FocusOff
            ]
        );
    }
}

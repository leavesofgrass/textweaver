//! Typing with a Morse key: where keyed text lands.
//!
//! Each thing the keying thread decodes is first resolved: the extended
//! codes of `[speech.cw]` (Shift, Backspace, Enter, Space, Escape and the
//! command palette, behind the switch `extended_codes`) and a waiting
//! Shift turn it into one [`CwTyped`]. Then **the router** sends it to the
//! place that takes text now, found in this order ([`App::cw_target`]):
//! a question, a list, a prompt, the document in edit mode, or nothing.
//!
//! **Every keyed character is sent or spoken, never dropped in silence**
//! (the owner's ruling, Sunday, December 6, 2026). Sent: it lands as text
//! where the user is writing. Spoken: it is said, as the word keyed and
//! then "not typed" ("cq not typed."), at the next word gap, when that
//! many characters wait, after two seconds on the tick's clock, when the
//! place changes, or when keying turns off. In a secret field the
//! characters themselves are never said; that keyed text was not taken
//! is.
//!
//! The rulings that keep keying safe:
//!
//! - **No keyed thing ever answers yes.** A keyed y on a question says
//!   that yes needs the keyboard, and the question is said again; the
//!   Enter code only says it again. A keyed n or a, and the Escape code,
//!   answer no.
//! - **The Backspace code and the error sign erase keyed text only**: the
//!   run of characters keyed into this place that still sits, unbroken,
//!   just before the caret, with the place exactly as the last keyed
//!   landing left it. Any command from the keyboard, a change of the text
//!   or the caret, or another place ends the run. Text typed on the
//!   keyboard, pasted, completed, prefilled or already there is never
//!   removed.
//! - **A secret field takes nothing from the key**, and nothing keyed
//!   there is shown on the keyed line or said.
//! - **A practice answer takes text only** ([`cw_text_only`]): a keyed BT
//!   types `=`, and the Enter, Escape and palette codes do nothing there.
//! - **The Enter code is refused** where an answer replaces many things or
//!   sends something out ([`cw_enter_needs_keyboard`]).
//! - **Keyed text never lands where the user cannot see it.** Until the
//!   frontend says it shows the app core's prompts, lists and document
//!   ([`App::set_cw_frontend_shows_text`]) or hands keyed things to its
//!   own fields ([`App::set_cw_frontend_fields`]), keyed text is spoken,
//!   not typed, and the codes act only on a question or where nothing
//!   takes text. In reading mode a keyed letter is never a quick key.
//!
//! The Enter, Escape and palette codes act through [`App::dispatch`] with
//! the command the key sends in that place, so a code and its key never
//! disagree. After a keyed thing sent a command, the things decoded after
//! it wait for the next tick, when the models have adopted its effects.
//!
//! A frontend with text fields of its own (the textweaver app) says so
//! with [`App::set_cw_frontend_fields`]: keyed things then wait in a queue
//! ([`App::take_cw_typed`]), and the frontend hands each to the field with
//! the focus ([`App::cw_type_into_field`]), back to the router
//! ([`App::cw_step`]), or, where nothing takes text, to
//! [`App::cw_nowhere`]. What waits longer than [`CW_QUEUE_LIMIT`] is
//! spoken and dropped from the queue.
//!
//! The code tree (beta 7 task 3.6), while it is open, takes keyed things
//! before the router ([`App::cw_before_router`]): it is then the one place
//! where the voice speaks as keyed characters arrive.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use textweaver_core::{CharPos, CharRange};
use textweaver_cw::extended::{CodeProblem, Editing, ExtendedCodes};
use textweaver_cw::{Code, Decoded, Keyed};
use textweaver_keymap::ActionId;
use textweaver_lexicon::args;
use textweaver_store::CwTypingIn;

use crate::app::{App, ListKind};
use crate::command::{Command, Confirm, Effect, PromptPurpose};
use crate::list_model::{ListKey, PromptKey};

/// The most characters of the keyed run kept: enough for any word the
/// error sign erases.
const RUN_CHARS: usize = 200;

/// Keyed text that did not land is said once this many characters wait,
/// so "... not typed." stays within a 40-cell line.
const UNSENT_CHARS: usize = 28;

/// Keyed text that did not land is said once it has waited this long on
/// the tick's clock with no word gap (automatic spaces off, or a pause).
const UNSENT_LIMIT: Duration = Duration::from_secs(2);

/// How long keyed things wait for a frontend with fields of its own to
/// take them ([`App::take_cw_typed`]), on the tick's clock. Past it they
/// are spoken and dropped from the queue.
pub const CW_QUEUE_LIMIT: Duration = Duration::from_secs(2);

/// One keyed thing, after the extended codes and Shift, before it lands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CwTyped {
    /// A letter, a figure or a sign.
    Char(char),
    /// A prosign with no sign on its code: its text, such as `<CT>`.
    Prosign(&'static str),
    /// A code a prosign shares with a sign; `shift` asks for the other
    /// reading.
    Shared {
        /// Which code.
        code: SharedCode,
        /// Shift came before it.
        shift: bool,
    },
    /// A space: from a word gap (`automatic`), or from the Space code.
    Space {
        /// From a word gap.
        automatic: bool,
    },
    /// The Backspace code.
    Backspace,
    /// The Enter code.
    Enter,
    /// The Escape code.
    Escape,
    /// The command palette's code.
    Palette,
    /// The error sign.
    EraseWord,
}

/// BT and `=`, AR and `+`, AS and `&`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SharedCode {
    /// BT: a new paragraph in the document, `=` in a one-line place.
    Bt,
    /// AR: `<AR>` in the document, `+` in a one-line place.
    Ar,
    /// AS: `<AS>` in the document, `&` in a one-line place.
    As,
}

impl SharedCode {
    /// The sign on the code.
    fn sign(self) -> &'static str {
        match self {
            SharedCode::Bt => "=",
            SharedCode::Ar => "+",
            SharedCode::As => "&",
        }
    }

    /// The prosign's text.
    fn prosign(self) -> &'static str {
        match self {
            SharedCode::Bt => "<BT>",
            SharedCode::Ar => "<AR>",
            SharedCode::As => "<AS>",
        }
    }
}

/// Where keyed text lands, by the app core's own state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CwTarget {
    /// A yes-or-no question waits.
    Question,
    /// A list that filters as you type, or the file browser.
    FilterList,
    /// Any other list.
    List,
    /// A prompt that is not secret.
    Prompt,
    /// A prompt that takes text only: a practice answer.
    TextOnly,
    /// A secret prompt: a token or a password.
    Secret,
    /// The document in edit mode.
    Document,
    /// Nothing takes text.
    Nothing,
    /// A text field of the frontend's own. [`App::cw_target`] never gives
    /// it; it is kept as the last place after [`App::cw_type_into_field`].
    Field,
}

/// What one keyed thing does, by the app core's own state.
#[derive(Debug)]
pub enum CwStep {
    /// Send this command, as for the key.
    Do(Command),
    /// The app core typed it.
    Done,
    /// Nothing took it. What was due has been said, or will be at the end
    /// of the word.
    Nothing,
}

/// What one keyed thing does to a one-line text field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldEdit {
    /// The field's new text, and the caret as a byte offset in it.
    Replace {
        /// The whole new text.
        text: String,
        /// The caret, a byte offset in `text`.
        caret: usize,
    },
    /// As the Enter key in the field.
    Enter,
    /// As the Escape key in the field.
    Escape,
    /// Nothing changes. What was due has been said, or will be at the end
    /// of the word.
    Nothing,
}

/// True for a prompt that takes keyed text only: every Morse code types
/// its text, and no code answers, cancels or opens anything. The three
/// practice answers, `CwCopy`, `CwSend` and `CwEcho`.
pub(crate) fn cw_text_only(purpose: PromptPurpose) -> bool {
    matches!(
        purpose,
        PromptPurpose::CwCopy | PromptPurpose::CwSend | PromptPurpose::CwEcho
    )
}

/// True for a prompt whose answer replaces many things or sends something
/// out: `ReplaceWith`, `LiveCheckIn`, `LiveSetup`. The Enter code does
/// nothing there.
pub(crate) fn cw_enter_needs_keyboard(purpose: PromptPurpose) -> bool {
    matches!(
        purpose,
        PromptPurpose::ReplaceWith | PromptPurpose::LiveCheckIn | PromptPurpose::LiveSetup
    )
}

/// A character, a sign or a prosign's text: what is typed or spoken.
fn is_text(typed: &CwTyped) -> bool {
    matches!(
        typed,
        CwTyped::Char(_) | CwTyped::Prosign(_) | CwTyped::Shared { .. }
    )
}

/// Text or a space: what an automatic space may follow, or what keeps it.
fn char_like(typed: &CwTyped) -> bool {
    is_text(typed) || matches!(typed, CwTyped::Space { .. })
}

/// A place keyed text went: the target, and the prompt's purpose.
type Place = (CwTarget, Option<PromptPurpose>);

/// How a place stood just after the last keyed landing or erase. The
/// keyed run counts only while the place is exactly so.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Mark {
    /// A prompt's text and caret, in characters.
    Prompt(String, usize),
    /// The document's length and selection, in characters.
    Document {
        len: usize,
        anchor: usize,
        head: usize,
    },
    /// A field of the frontend's: its text, its caret as a byte offset,
    /// and whether it is a field whose Enter replaces ("Replace with"),
    /// so that field and "Find what" are never the same place.
    Field(String, usize, bool),
    /// A list's filter: its text is checked against the run.
    Filter,
}

/// The typing state, one field of `App` beside `cw_keying`.
#[derive(Debug, Default)]
pub(crate) struct CwTyping {
    /// The frontend has text fields of its own: keyed things wait for it.
    frontend_fields: bool,
    /// The frontend shows the app core's prompts, lists and document as
    /// they change, and has no panel of its own over them.
    frontend_shows: bool,
    /// Keyed things not yet routed, oldest first.
    waiting: VecDeque<CwTyped>,
    /// When the oldest thing in `waiting` began to wait for the frontend.
    queued_at: Option<Instant>,
    /// A keyed thing sent a command in this tick: the rest wait.
    held: bool,
    codes: ExtendedCodes,
    problems: Vec<CodeProblem>,
    /// Shift was keyed and waits for the next character.
    shift: bool,
    /// The keyed run: what was keyed into the present place and is still
    /// just before the caret. Emptied when the place changes.
    run: String,
    /// The place as the last keyed landing or erase left it.
    mark: Option<Mark>,
    /// The last thing that landed here was a character, a sign or a
    /// prosign's text: an automatic space may follow.
    after_char: bool,
    last: Option<Place>,
    /// "Nothing here takes keyed text" was said, and nothing has landed
    /// since.
    said_nowhere: bool,
    /// The once-a-place line (the document only, a plain list) was said
    /// in this place.
    said_here: bool,
    /// Keyed text that did not land, to be said as a word.
    unsent: String,
    /// Something was keyed into a secret field and not yet said.
    unsent_secret: bool,
    /// When `unsent` or `unsent_secret` began to wait.
    unsent_at: Option<Instant>,
    /// The latest tick's time.
    now: Option<Instant>,
}

/// What a resolved thing types in a place, and what the keyed line shows.
struct Typing {
    text: String,
    shown: String,
    /// An automatic space may follow it.
    char_like: bool,
}

impl App {
    /// The frontend has text fields of its own: [`App::tick`] then types
    /// nothing keyed, and keyed things wait for
    /// [`take_cw_typed`](Self::take_cw_typed).
    pub fn set_cw_frontend_fields(&mut self, on: bool) {
        self.cw_typing.frontend_fields = on;
    }

    /// The frontend shows the app core's prompts, lists and the document
    /// as they change on every redraw, and draws no panel of its own over
    /// them (the terminal reader). Until a frontend says so, or says it
    /// has fields of its own, keyed text is spoken instead of typed.
    pub fn set_cw_frontend_shows_text(&mut self, on: bool) {
        self.cw_typing.frontend_shows = on;
    }

    /// The keyed things that wait for the frontend, oldest first.
    pub fn take_cw_typed(&mut self) -> Vec<CwTyped> {
        if !self.cw_typing.frontend_fields {
            return Vec::new();
        }
        self.cw_typing.queued_at = None;
        self.cw_typing.waiting.drain(..).collect()
    }

    /// Where keyed text lands now.
    pub fn cw_target(&self) -> CwTarget {
        if self.confirmation_pending() {
            return CwTarget::Question;
        }
        if self.list_model().is_some() {
            return if self.list == Some(ListKind::Browse) || self.list_filter().is_some() {
                CwTarget::FilterList
            } else {
                CwTarget::List
            };
        }
        if let Some(p) = self.prompt_model() {
            return if p.is_secret() {
                CwTarget::Secret
            } else if cw_text_only(p.purpose) {
                CwTarget::TextOnly
            } else {
                CwTarget::Prompt
            };
        }
        if self.is_editing() {
            CwTarget::Document
        } else {
            CwTarget::Nothing
        }
    }

    /// What `typed` does now. Types it when the place is the document or
    /// a prompt; otherwise gives the command to send.
    pub fn cw_step(&mut self, typed: &CwTyped) -> CwStep {
        let target = self.cw_target();
        let purpose = self.prompt_model().map(|p| p.purpose);
        self.cw_enter_place((target, purpose));
        if !char_like(typed) {
            self.cw_typing.after_char = false;
        }
        let fields = self.cw_typing.frontend_fields;
        let unseen = !self.cw_typing.frontend_shows && !fields;
        let document_only = self.settings.speech.cw.typing_in == CwTypingIn::Document;
        let step = if document_only
            && matches!(
                target,
                CwTarget::Question | CwTarget::FilterList | CwTarget::List | CwTarget::Prompt
            ) {
            self.cw_refused(typed, "cw-typing-document-only")
        } else {
            match target {
                CwTarget::Secret => {
                    self.cw_secret_keyed(matches!(typed, CwTyped::Space { automatic: true }));
                    CwStep::Nothing
                }
                CwTarget::Question => self.cw_question(typed),
                // Where the user may not see it, keyed text is spoken.
                CwTarget::FilterList
                | CwTarget::List
                | CwTarget::Prompt
                | CwTarget::TextOnly
                | CwTarget::Document
                    if unseen =>
                {
                    self.cw_unseen(typed)
                }
                // In the app a prompt's text goes through its field.
                CwTarget::Prompt | CwTarget::TextOnly if fields => self.cw_unseen(typed),
                CwTarget::FilterList => self.cw_filter_list(typed),
                CwTarget::List => self.cw_plain_list(typed),
                CwTarget::Prompt | CwTarget::TextOnly => {
                    self.cw_prompt(typed, target == CwTarget::TextOnly, purpose)
                }
                CwTarget::Document => self.cw_document(typed),
                CwTarget::Nothing | CwTarget::Field => self.cw_nothing(typed),
            }
        };
        // The last guard: nothing keyed answers yes.
        match step {
            CwStep::Do(Command::Confirm(Confirm::Yes)) => {
                CwStep::Do(Command::Confirm(Confirm::Repeat))
            }
            other => other,
        }
    }

    /// [`cw_step`](Self::cw_step), with its command sent through
    /// [`dispatch`](Self::dispatch).
    pub fn cw_route(&mut self, typed: CwTyped) -> Vec<Effect> {
        self.cw_route_one(typed).1
    }

    /// Routes one thing; true when it sent a command.
    fn cw_route_one(&mut self, typed: CwTyped) -> (bool, Vec<Effect>) {
        match self.cw_step(&typed) {
            CwStep::Do(cmd) => (true, self.cw_dispatch(cmd)),
            CwStep::Done | CwStep::Nothing => (false, Vec::new()),
        }
    }

    /// A command the router sends: not a command from the keyboard, so
    /// the keyed run's mark is kept (the place's own check still runs).
    fn cw_dispatch(&mut self, cmd: Command) -> Vec<Effect> {
        let mark = self.cw_typing.mark.take();
        let effects = self.dispatch(cmd);
        if self.cw_typing.mark.is_none() {
            self.cw_typing.mark = mark;
        }
        effects
    }

    /// A command reached [`dispatch`](Self::dispatch): unless it is a tick
    /// or a resize, the keyed run no longer counts. The router's own
    /// commands put the mark back ([`cw_dispatch`](Self::cw_dispatch)).
    pub(crate) fn cw_typing_command(&mut self, cmd: &Command) {
        if !matches!(cmd, Command::Tick | Command::Resize { .. }) {
            self.cw_typing.mark = None;
        }
    }

    /// `typed` for a one-line field holding `text`, with `selection` as a
    /// byte range (the caret when empty). `enter_replaces` is true for a
    /// field whose Enter replaces or sends and that has no prompt model,
    /// such as "Replace with". Works with no prompt model open. A field
    /// whose text or caret is not as the last call left it is a new place:
    /// its keyed run starts empty.
    pub fn cw_type_into_field(
        &mut self,
        typed: &CwTyped,
        text: &str,
        selection: std::ops::Range<usize>,
        enter_replaces: bool,
    ) -> FieldEdit {
        // A question comes first, even with the focus in a field.
        if self.confirmation_pending() {
            let _ = self.cw_route(typed.clone());
            return FieldEdit::Nothing;
        }
        let model = self.prompt_model().map(|p| (p.purpose, p.is_secret()));
        let purpose = model.map(|(p, _)| p);
        if model.is_some_and(|(_, secret)| secret) {
            self.cw_enter_place((CwTarget::Secret, purpose));
            self.cw_secret_keyed(matches!(typed, CwTyped::Space { automatic: true }));
            return FieldEdit::Nothing;
        }
        let text_only = purpose.is_some_and(cw_text_only);
        let target = if text_only {
            CwTarget::TextOnly
        } else {
            CwTarget::Field
        };
        let empty_selection = selection.end <= selection.start;
        let here =
            empty_selection.then(|| Mark::Field(text.to_owned(), selection.start, enter_replaces));
        if here.is_none() || self.cw_typing.mark != here {
            self.cw_new_place((target, purpose));
        } else {
            self.cw_enter_place((target, purpose));
        }
        if !char_like(typed) {
            self.cw_typing.after_char = false;
        }
        if !text_only && self.settings.speech.cw.typing_in == CwTypingIn::Document {
            self.cw_refused(typed, "cw-typing-document-only");
            return FieldEdit::Nothing;
        }
        let (Some(head), Some(tail)) = (
            text.get(..selection.start),
            text.get(selection.end.max(selection.start)..),
        ) else {
            log::warn!("CW typing: a field's selection is not on its text");
            self.cw_unseen(typed);
            return FieldEdit::Nothing;
        };
        match typed {
            CwTyped::Space { automatic: true } if !self.cw_typing.after_char => FieldEdit::Nothing,
            CwTyped::Backspace | CwTyped::EraseWord => {
                let word = *typed == CwTyped::EraseWord;
                let gone = if empty_selection {
                    self.cw_erase_plan(head, word)
                } else {
                    None
                };
                let Some(gone) = gone else {
                    self.cw_nothing_erased(word);
                    return FieldEdit::Nothing;
                };
                let kept = &head[..head.len() - gone.len()];
                self.cw_erased(&gone, word);
                let new = format!("{kept}{tail}");
                self.cw_typing.mark = Some(Mark::Field(new.clone(), kept.len(), enter_replaces));
                FieldEdit::Replace {
                    text: new,
                    caret: kept.len(),
                }
            }
            CwTyped::Enter | CwTyped::Escape | CwTyped::Palette if text_only => {
                self.cw_say("cw-typing-text-only");
                FieldEdit::Nothing
            }
            CwTyped::Enter => {
                if enter_replaces || purpose.is_some_and(cw_enter_needs_keyboard) {
                    self.cw_say("cw-typing-enter-keyboard");
                    FieldEdit::Nothing
                } else {
                    self.cw_end_run();
                    FieldEdit::Enter
                }
            }
            CwTyped::Escape => {
                self.cw_end_run();
                FieldEdit::Escape
            }
            CwTyped::Palette => {
                self.cw_say("cw-typing-close-first");
                FieldEdit::Nothing
            }
            _ => {
                let Some(t) = self.cw_typing_of(typed, true) else {
                    return FieldEdit::Nothing;
                };
                if !head.ends_with(self.cw_typing.run.as_str()) {
                    self.cw_typing.run.clear();
                }
                let new = format!("{head}{}{tail}", t.text);
                let caret = head.len() + t.text.len();
                self.cw_landed_here(&t);
                self.cw_typing.mark = Some(Mark::Field(new.clone(), caret, enter_replaces));
                FieldEdit::Replace { text: new, caret }
            }
        }
    }

    /// No text field has the focus and nothing in the app core takes
    /// `typed` (a dialog of the frontend's is open): text is spoken at the
    /// end of the word, and a code says it is not used here.
    pub fn cw_nowhere(&mut self, typed: &CwTyped) {
        self.cw_unseen(typed);
    }

    /// The frontend's prompt field shows `text` as the result of a keyed
    /// step ([`FieldEdit::Replace`]): the prompt model takes it through
    /// the router, so the keyed run goes on. A keyboard edit sends
    /// `PromptKey::SetText` through [`dispatch`](Self::dispatch) instead,
    /// which ends the run. Does nothing with no prompt open.
    pub fn cw_prompt_text_keyed(&mut self, text: &str) -> Vec<Effect> {
        if self.prompt_model().is_none() {
            return Vec::new();
        }
        self.cw_dispatch(Command::PromptKey(PromptKey::SetText(text.to_owned())))
    }

    /// A field of the frontend's was edited by the keyboard, even back to
    /// the same text and caret: the keyed run there ends, so the
    /// Backspace code never erases what was typed.
    pub fn cw_field_edited(&mut self) {
        self.cw_typing.mark = None;
    }

    /// For tests: routes `decoded` as a tick does, with no keying thread
    /// and no clock. Keying must be on.
    #[doc(hidden)]
    pub fn cw_feed(&mut self, decoded: &[Decoded]) -> Vec<Effect> {
        self.entry(|app| {
            if !app.cw_keying_active() {
                return Vec::new();
            }
            let mut effects = app.cw_typing_resume();
            for d in decoded {
                effects.extend(app.cw_decoded(*d));
            }
            app.cw_typing_after_tick();
            app.show_keyed_line();
            effects.push(Effect::Redraw);
            effects
        })
    }

    /// For tests: opens the prompt for `purpose` as a command would, so
    /// the router meets every kind of prompt.
    #[doc(hidden)]
    pub fn cw_open_prompt(&mut self, purpose: PromptPurpose) -> Vec<Effect> {
        self.entry(|app| app.prompt(purpose))
    }

    /// The code tree's place in the tick (beta 7 task 3.6): while the tree
    /// is open it takes every keyed value before the router, and true is
    /// given back. The comfort check takes them first, while it measures,
    /// and drops them: nothing keyed then reaches the document.
    pub(crate) fn cw_before_router(&mut self, decoded: &Decoded) -> bool {
        self.cw_comfort_measuring() || self.cw_tree_keyed(decoded)
    }

    /// The extended code `code` stands for, when the extended codes are
    /// on: the tree names it rather than calling it no code.
    pub(crate) fn cw_editing_code(&self, code: Code) -> Option<Editing> {
        if !self.settings.speech.cw.extended_codes {
            return None;
        }
        self.cw_typing.codes.editing(code)
    }

    /// True while keyed things wait to be routed by the app core.
    pub(crate) fn cw_typing_waits(&self) -> bool {
        !self.cw_typing.frontend_fields && !self.cw_typing.waiting.is_empty()
    }

    /// True while any keyed thing waits in the queue, whichever frontend
    /// is to take it (the practice spec's R11).
    pub(crate) fn cw_typed_waiting(&self) -> bool {
        !self.cw_typing.waiting.is_empty()
    }

    /// Drops what waits in the keyed queue, saying nothing: echo practice
    /// starts taking keying once its group has sounded, and what was
    /// keyed before that is not an answer.
    pub(crate) fn cw_typing_drop_waiting(&mut self) {
        let t = &mut self.cw_typing;
        t.waiting.clear();
        t.queued_at = None;
        t.held = false;
    }

    /// Shift waits for the next character: the keyed line shows it.
    pub(crate) fn cw_shift_waiting(&self) -> bool {
        self.cw_typing.shift
    }

    /// The tick's time, first thing in each keying tick: keyed text that
    /// did not land and has waited [`UNSENT_LIMIT`] is said, and keyed
    /// things the frontend has not taken for [`CW_QUEUE_LIMIT`] are
    /// spoken and dropped from the queue.
    pub(crate) fn cw_typing_clock(&mut self, now: Instant) {
        self.cw_typing.now = Some(now);
        let t = &self.cw_typing;
        let expired = t.frontend_fields
            && t.queued_at
                .is_some_and(|at| now.saturating_duration_since(at) >= CW_QUEUE_LIMIT);
        if expired {
            let waiting: Vec<CwTyped> = self.cw_typing.waiting.drain(..).collect();
            self.cw_typing.queued_at = None;
            for typed in waiting {
                self.cw_speak_unrouted(&typed);
            }
            self.cw_flush_unsent();
        }
        let due = self
            .cw_typing
            .unsent_at
            .is_some_and(|at| now.saturating_duration_since(at) >= UNSENT_LIMIT);
        if due {
            self.cw_flush_unsent();
        }
    }

    /// At the start of a tick: what waited from the last one is routed, in
    /// order, until one sends a command.
    pub(crate) fn cw_typing_resume(&mut self) -> Vec<Effect> {
        self.cw_typing.held = false;
        let mut effects = Vec::new();
        if self.cw_typing.frontend_fields {
            return effects;
        }
        while !self.cw_typing.held {
            let Some(typed) = self.cw_typing.waiting.pop_front() else {
                break;
            };
            let (sent, e) = self.cw_route_one(typed);
            self.cw_typing.held = sent;
            effects.extend(e);
        }
        effects
    }

    /// At the end of a tick: when things still wait, the next tick is
    /// asked for at once.
    pub(crate) fn cw_typing_after_tick(&mut self) {
        if self.cw_typing_waits() {
            self.wake.wake();
        }
    }

    /// One value from the keying thread: resolved, then queued or routed.
    pub(crate) fn cw_decoded(&mut self, decoded: Decoded) -> Vec<Effect> {
        let word_end = decoded == Decoded::WordSpace;
        // A secret field takes nothing: not a character, not a code, not
        // even Shift. That something was keyed is said, never what.
        if self.cw_target() == CwTarget::Secret {
            let purpose = self.prompt_model().map(|p| p.purpose);
            self.cw_enter_place((CwTarget::Secret, purpose));
            self.cw_secret_keyed(word_end);
            return Vec::new();
        }
        if word_end {
            self.cw_flush_unsent();
        }
        let shift_before = self.cw_typing.shift;
        let typed = self.cw_resolve(decoded);
        if self.cw_typing.shift != shift_before {
            self.cw_landed("");
        }
        let Some(typed) = typed else {
            return Vec::new();
        };
        if self.cw_typing.frontend_fields || self.cw_typing.held {
            let t = &mut self.cw_typing;
            if t.frontend_fields && t.waiting.is_empty() {
                t.queued_at = t.now;
            }
            t.waiting.push_back(typed);
            return Vec::new();
        }
        let (sent, effects) = self.cw_route_one(typed);
        self.cw_typing.held = sent;
        effects
    }

    /// Keying turned on: the table is read, Shift and the place are reset.
    /// With `announce`, the lines to add to "CW keying on" when nothing
    /// takes text here; without it, none.
    pub(crate) fn cw_typing_start(&mut self, announce: bool) -> Option<String> {
        let t = &mut self.cw_typing;
        t.waiting.clear();
        t.queued_at = None;
        t.held = false;
        t.shift = false;
        t.run.clear();
        t.mark = None;
        t.after_char = false;
        t.last = None;
        t.said_nowhere = false;
        t.said_here = false;
        t.unsent.clear();
        t.unsent_secret = false;
        t.unsent_at = None;
        self.cw_read_codes();
        if !announce || self.cw_target() != CwTarget::Nothing {
            return None;
        }
        self.cw_typing.said_nowhere = true;
        Some(self.cw_nowhere_words())
    }

    /// Keying turned off. `left` is what the keying loop decoded and the
    /// tick had not routed, the character under way included. That, what
    /// waits in the queue, and keyed text not yet said are spoken, never
    /// typed after keying ends; a waiting Shift is said to be unused.
    pub(crate) fn cw_typing_end(&mut self, left: Vec<Decoded>) {
        let secret = self.cw_target() == CwTarget::Secret;
        let waiting: Vec<CwTyped> = self.cw_typing.waiting.drain(..).collect();
        self.cw_typing.queued_at = None;
        self.cw_typing.held = false;
        for typed in waiting {
            self.cw_speak_unrouted(&typed);
        }
        for d in left {
            if secret {
                self.cw_secret_keyed(d == Decoded::WordSpace);
                continue;
            }
            match d {
                Decoded::WordSpace => self.cw_typing.unsent.push(' '),
                Decoded::Char(Keyed::Text(text)) => self.cw_unsent_text(text),
                Decoded::Char(Keyed::Paragraph) => self.cw_unsent_text("<BT>"),
                Decoded::Char(Keyed::Error) => self.cw_nothing_erased(true),
                Decoded::Char(Keyed::Unknown(_)) => self.cw_say("cw-keying-unknown"),
            }
        }
        if std::mem::take(&mut self.cw_typing.shift) {
            self.cw_flush_unsent();
            let name = self.cw_code_name(Editing::Shift);
            let msg = self.msg_args("cw-typing-code-unused", &args!["name" => name]);
            self.tell(&msg);
        }
        self.cw_flush_unsent();
    }

    /// Says each code or pair that cannot be used, through `warn`. Nothing
    /// while the extended codes are off.
    pub(crate) fn cw_say_code_problems(&mut self) {
        if !self.settings.speech.cw.extended_codes {
            return;
        }
        for p in self.cw_typing.problems.clone() {
            let msg = match &p {
                CodeProblem::Taken(e) => {
                    let name = self.cw_code_name(*e);
                    self.msg_args("cw-code-taken", &args!["name" => name])
                }
                CodeProblem::Twice { unused, kept } => {
                    let (name, other) = (self.cw_code_name(*unused), self.cw_code_name(*kept));
                    self.msg_args("cw-code-twice", &args!["name" => name, "other" => other])
                }
                CodeProblem::BadPair(pair) => {
                    self.msg_args("cw-code-bad-pair", &args!["pair" => pair.as_str()])
                }
            };
            self.warn(&msg);
        }
    }

    /// A `[speech.cw]` setting changed: the table is read again, and
    /// unusable codes are said when they changed. With the extended codes
    /// off, a waiting Shift is dropped.
    pub(crate) fn cw_codes_changed(&mut self) {
        if !self.settings.speech.cw.extended_codes && std::mem::take(&mut self.cw_typing.shift) {
            self.cw_landed("");
        }
        let before = self.cw_typing.problems.clone();
        self.cw_read_codes();
        if self.cw_typing.problems != before && !self.cw_typing.problems.is_empty() {
            self.cw_say_code_problems();
        }
    }

    /// The code's name in words ("Command palette").
    pub(crate) fn cw_code_name(&self, e: Editing) -> String {
        let id = match e {
            Editing::Shift => "cw-code-name-shift",
            Editing::Backspace => "cw-code-name-backspace",
            Editing::Enter => "cw-code-name-enter",
            Editing::Space => "cw-code-name-space",
            Editing::Escape => "cw-code-name-escape",
            Editing::Palette => "cw-code-name-palette",
        };
        self.msg(id)
    }

    /// Reads the table of codes and pairs from the settings.
    fn cw_read_codes(&mut self) {
        let cw = &self.settings.speech.cw;
        let codes = [
            cw.code_shift.as_str(),
            cw.code_backspace.as_str(),
            cw.code_enter.as_str(),
            cw.code_space.as_str(),
            cw.code_escape.as_str(),
            cw.code_palette.as_str(),
        ];
        let pairs = [cw.code_shift_figures.as_str(), cw.code_shift_signs.as_str()];
        let (codes, problems) = ExtendedCodes::new(codes, &pairs);
        self.cw_typing.codes = codes;
        self.cw_typing.problems = problems;
    }

    /// One decoded value through the extended codes and Shift. `None`
    /// when nothing is to land; what was due has been said.
    fn cw_resolve(&mut self, decoded: Decoded) -> Option<CwTyped> {
        let extended = self.settings.speech.cw.extended_codes;
        let t = &mut self.cw_typing;
        match decoded {
            // While Shift waits, a word gap types no space.
            Decoded::WordSpace => (!t.shift).then_some(CwTyped::Space { automatic: true }),
            Decoded::Char(Keyed::Paragraph) => Some(CwTyped::Shared {
                code: SharedCode::Bt,
                shift: std::mem::take(&mut t.shift),
            }),
            Decoded::Char(Keyed::Error) => {
                t.shift = false;
                Some(CwTyped::EraseWord)
            }
            Decoded::Char(Keyed::Text(text)) => {
                let shift = std::mem::take(&mut t.shift);
                let shared = match text {
                    "<AR>" => Some(SharedCode::Ar),
                    "<AS>" => Some(SharedCode::As),
                    _ => None,
                };
                if let Some(code) = shared {
                    return Some(CwTyped::Shared { code, shift });
                }
                let mut chars = text.chars();
                let single = match (chars.next(), chars.next()) {
                    (Some(c), None) => Some(c),
                    _ => None,
                };
                match (single, shift) {
                    (Some(c), false) => Some(CwTyped::Char(c)),
                    (Some(c), true) => match t.codes.shifted(c) {
                        Some(s) => Some(CwTyped::Char(s)),
                        None => {
                            self.cw_no_pair(&c.to_string());
                            None
                        }
                    },
                    (None, false) => Some(CwTyped::Prosign(text)),
                    (None, true) => {
                        self.cw_no_pair(text);
                        None
                    }
                }
            }
            Decoded::Char(Keyed::Unknown(code)) => {
                let editing = if extended {
                    t.codes.editing(code)
                } else {
                    None
                };
                let Some(editing) = editing else {
                    t.shift = false;
                    self.cw_say("cw-keying-unknown");
                    return None;
                };
                if editing == Editing::Shift {
                    // Shift then Shift cancels.
                    t.shift = !t.shift;
                    return None;
                }
                t.shift = false;
                Some(match editing {
                    Editing::Backspace => CwTyped::Backspace,
                    Editing::Enter => CwTyped::Enter,
                    Editing::Space => CwTyped::Space { automatic: false },
                    Editing::Escape => CwTyped::Escape,
                    Editing::Palette | Editing::Shift => CwTyped::Palette,
                })
            }
        }
    }

    /// "No Shift sign for" the character or prosign keyed after Shift.
    fn cw_no_pair(&mut self, text: &str) {
        self.cw_flush_unsent();
        let msg = self.msg_args("cw-code-no-pair", &args!["char" => text]);
        self.tell(&msg);
    }

    /// Says the message `id`, after any keyed text waiting to be said.
    fn cw_say(&mut self, id: &str) {
        self.cw_flush_unsent();
        let msg = self.msg(id);
        self.tell(&msg);
    }

    /// The place keyed text goes to now: when it is another, keyed text
    /// waiting to be said is said, and the keyed run and the once-a-place
    /// lines are forgotten.
    fn cw_enter_place(&mut self, place: Place) {
        if self.cw_typing.last == Some(place) {
            return;
        }
        self.cw_new_place(place);
    }

    /// As [`cw_enter_place`](Self::cw_enter_place), for a place known to
    /// be new even when its kind is the same (another field).
    fn cw_new_place(&mut self, place: Place) {
        self.cw_flush_unsent();
        let t = &mut self.cw_typing;
        t.last = Some(place);
        t.run.clear();
        t.mark = None;
        t.after_char = false;
        t.said_here = false;
    }

    /// The keyed run ends where it is (Enter, Escape).
    fn cw_end_run(&mut self) {
        let t = &mut self.cw_typing;
        t.run.clear();
        t.mark = None;
        t.after_char = false;
    }

    /// The keyed run counts only while the place is as the last keyed
    /// landing or erase left it (`now`); otherwise it ends.
    fn cw_check_run(&mut self, now: Option<Mark>) {
        let t = &mut self.cw_typing;
        if now.is_none() || t.mark != now {
            t.run.clear();
            t.mark = None;
            t.after_char = false;
        }
    }

    /// Says `id` once in this place.
    fn cw_once_here(&mut self, id: &str) {
        if std::mem::replace(&mut self.cw_typing.said_here, true) {
            return;
        }
        self.cw_say(id);
    }

    /// "Nothing here takes keyed text", and how to give it a place.
    fn cw_nowhere_words(&self) -> String {
        let edit = self.key(ActionId::ToggleEditMode);
        let palette = self.key(ActionId::CommandPalette);
        format!(
            "{} {}",
            self.msg("cw-typing-nowhere"),
            self.msg_args(
                "cw-typing-nowhere-hint",
                &args!["key" => edit, "palette" => palette]
            )
        )
    }

    /// Keyed text that did not land: kept to be said as a word.
    fn cw_unsent(&mut self, typed: &CwTyped) {
        if let Some(t) = self.cw_typing_of(typed, true) {
            self.cw_unsent_text(&t.text);
        }
    }

    /// `text`, keyed and not landed, kept to be said as a word.
    fn cw_unsent_text(&mut self, text: &str) {
        let t = &mut self.cw_typing;
        if t.unsent.is_empty() {
            t.unsent_at = t.now;
        }
        t.unsent.push_str(text);
        if t.unsent.chars().count() >= UNSENT_CHARS {
            self.cw_flush_unsent();
        }
    }

    /// Something was keyed into a secret field (`word_end`: a word gap
    /// ends it): said at the end of the word, without the characters.
    fn cw_secret_keyed(&mut self, word_end: bool) {
        if word_end {
            self.cw_flush_unsent();
            return;
        }
        let t = &mut self.cw_typing;
        if !t.unsent_secret {
            t.unsent_at = t.now;
        }
        t.unsent_secret = true;
    }

    /// Says the keyed text that did not land, as one word: "cq not
    /// typed."; for a secret field, only that keyed text was not taken.
    pub(crate) fn cw_flush_unsent(&mut self) {
        let t = &mut self.cw_typing;
        let word = std::mem::take(&mut t.unsent);
        let secret = std::mem::take(&mut t.unsent_secret);
        t.unsent_at = None;
        if secret {
            let msg = self.msg("cw-typing-secret");
            self.tell(&msg);
        }
        let word = word.trim();
        if !word.is_empty() {
            let msg = self.msg_args("cw-typing-not-typed", &args!["text" => word]);
            self.tell(&msg);
        }
    }

    /// A keyed thing that was never routed (the frontend did not take it,
    /// or keying ended): text is kept to be said, a code is said unused.
    fn cw_speak_unrouted(&mut self, typed: &CwTyped) {
        if self.cw_target() == CwTarget::Secret {
            self.cw_secret_keyed(false);
        } else if is_text(typed) {
            self.cw_unsent(typed);
        } else if matches!(typed, CwTyped::Space { automatic: true }) {
            self.cw_typing.unsent.push(' ');
        } else {
            self.cw_code_unused(typed);
        }
    }

    /// Keyed where the user may not see it, or where nothing takes it:
    /// text is said at the end of the word, a code says it is not used.
    fn cw_unseen(&mut self, typed: &CwTyped) -> CwStep {
        match typed {
            CwTyped::Space { automatic: true } => self.cw_flush_unsent(),
            t if is_text(t) => self.cw_unsent(t),
            other => self.cw_code_unused(other),
        }
        CwStep::Nothing
    }

    /// Refused by a setting (`id` says which): text is said at the end of
    /// the word, with `id` once a place; a code says `id` each time.
    fn cw_refused(&mut self, typed: &CwTyped, id: &str) -> CwStep {
        match typed {
            CwTyped::Space { automatic: true } => self.cw_flush_unsent(),
            t if is_text(t) => {
                self.cw_once_here(id);
                self.cw_unsent(t);
            }
            _ => self.cw_say(id),
        }
        CwStep::Nothing
    }

    /// A code that does nothing here says so, by name.
    fn cw_code_unused(&mut self, typed: &CwTyped) {
        let e = match typed {
            CwTyped::Backspace => return self.cw_nothing_erased(false),
            CwTyped::EraseWord => return self.cw_nothing_erased(true),
            CwTyped::Enter => Editing::Enter,
            CwTyped::Escape => Editing::Escape,
            CwTyped::Palette => Editing::Palette,
            CwTyped::Space { .. } => Editing::Space,
            _ => return,
        };
        self.cw_flush_unsent();
        let name = self.cw_code_name(e);
        let msg = self.msg_args("cw-typing-code-unused", &args!["name" => name]);
        self.tell(&msg);
    }

    /// What `typed` types in a place, one-line or the document. `None`
    /// for what types nothing.
    fn cw_typing_of(&self, typed: &CwTyped, one_line: bool) -> Option<Typing> {
        let (text, shown, char_like) = match typed {
            CwTyped::Char(c) => (c.to_string(), c.to_string(), true),
            CwTyped::Prosign(p) => ((*p).to_owned(), (*p).to_owned(), true),
            CwTyped::Shared { code, shift } => {
                if one_line == *shift {
                    // The prosign's reading.
                    if !one_line && *code == SharedCode::Bt {
                        ("\n\n".to_owned(), " <BT> ".to_owned(), false)
                    } else {
                        (code.prosign().to_owned(), code.prosign().to_owned(), true)
                    }
                } else {
                    (code.sign().to_owned(), code.sign().to_owned(), true)
                }
            }
            CwTyped::Space { .. } => (" ".to_owned(), " ".to_owned(), false),
            _ => return None,
        };
        Some(Typing {
            text,
            shown,
            char_like,
        })
    }

    /// After keyed text landed: the run, the keyed line, and the space
    /// that may follow.
    fn cw_landed_here(&mut self, t: &Typing) {
        self.cw_flush_unsent();
        let typing = &mut self.cw_typing;
        typing.run.push_str(&t.text);
        let n = typing.run.chars().count();
        if n > RUN_CHARS {
            let cut = typing
                .run
                .char_indices()
                .nth(n - RUN_CHARS)
                .map_or(0, |(i, _)| i);
            typing.run.drain(..cut);
        }
        typing.after_char = t.char_like;
        typing.said_nowhere = false;
        self.cw_landed(&t.shown);
    }

    /// What the Backspace code (`word` false) or the error sign removes,
    /// when the keyed run still ends `before`, the text before the caret.
    fn cw_erase_plan(&self, before: &str, word: bool) -> Option<String> {
        let run = &self.cw_typing.run;
        if run.is_empty() || !before.ends_with(run.as_str()) {
            return None;
        }
        if !word {
            return run.chars().last().map(String::from);
        }
        let trimmed = run.trim_end();
        let start = trimmed
            .char_indices()
            .rev()
            .find(|(_, c)| c.is_whitespace())
            .map_or(0, |(i, c)| i + c.len_utf8());
        Some(run[start..].to_owned())
    }

    /// `gone` was erased: the run and the keyed line lose it; the error
    /// sign says what it erased, Backspace says nothing.
    fn cw_erased(&mut self, gone: &str, word: bool) {
        let run = &mut self.cw_typing.run;
        let keep = run.len().saturating_sub(gone.len());
        run.truncate(keep);
        self.cw_unlanded(gone);
        if word {
            let msg = self.msg_args("cw-keying-erased", &args!["text" => gone.trim()]);
            self.tell(&msg);
        }
    }

    /// Nothing keyed to erase: the error sign (`word`) or Backspace says
    /// so in its own words.
    fn cw_nothing_erased(&mut self, word: bool) {
        self.cw_say(if word {
            "cw-keying-nothing-erased"
        } else {
            "cw-keying-nothing-to-backspace"
        });
    }

    /// A question waits. No keyed thing answers yes.
    fn cw_question(&mut self, typed: &CwTyped) -> CwStep {
        match typed {
            CwTyped::Char(c) if c.to_lowercase().eq(['y']) => {
                self.cw_say("cw-typing-yes-keyboard");
                CwStep::Do(Command::Confirm(Confirm::Repeat))
            }
            CwTyped::Char(c) if c.to_lowercase().eq(['n']) || c.to_lowercase().eq(['a']) => {
                self.cw_flush_unsent();
                CwStep::Do(Command::Confirm(Confirm::No))
            }
            CwTyped::Escape => {
                self.cw_flush_unsent();
                CwStep::Do(Command::Confirm(Confirm::No))
            }
            CwTyped::Space { automatic: true } => {
                self.cw_flush_unsent();
                CwStep::Nothing
            }
            CwTyped::Palette => {
                self.cw_say("cw-typing-close-first");
                CwStep::Nothing
            }
            // Any other text answers nothing: it is said at the word's end.
            t if is_text(t) => {
                self.cw_unsent(t);
                CwStep::Nothing
            }
            _ => {
                self.cw_flush_unsent();
                CwStep::Do(Command::Confirm(Confirm::Repeat))
            }
        }
    }

    /// A list that filters as you type, or the file browser.
    fn cw_filter_list(&mut self, typed: &CwTyped) -> CwStep {
        // The file browser keeps its filter to itself: it is not read
        // here, so the Backspace code erases nothing there.
        let filter = self.list_filter().map(str::to_owned);
        let holds = self.cw_typing.mark == Some(Mark::Filter)
            && filter
                .as_deref()
                .is_some_and(|f| f.ends_with(self.cw_typing.run.as_str()));
        if !holds {
            self.cw_check_run(None);
        }
        match typed {
            CwTyped::Enter => {
                self.cw_end_run();
                CwStep::Do(Command::ListKey(ListKey::Enter))
            }
            CwTyped::Escape => {
                self.cw_end_run();
                CwStep::Do(Command::ListKey(ListKey::Escape))
            }
            CwTyped::Palette => {
                self.cw_say("cw-typing-close-first");
                CwStep::Nothing
            }
            CwTyped::EraseWord => {
                self.cw_nothing_erased(true);
                CwStep::Nothing
            }
            CwTyped::Backspace => {
                let gone = filter.and_then(|f| self.cw_erase_plan(&f, false));
                match gone {
                    Some(gone) => {
                        self.cw_erased(&gone, false);
                        self.cw_typing.mark = Some(Mark::Filter);
                        CwStep::Do(Command::ListKey(ListKey::Backspace))
                    }
                    None => {
                        self.cw_nothing_erased(false);
                        CwStep::Nothing
                    }
                }
            }
            CwTyped::Space { automatic: true } if !self.cw_typing.after_char => CwStep::Nothing,
            _ => {
                let Some(t) = self.cw_typing_of(typed, true) else {
                    return CwStep::Nothing;
                };
                let chars: Vec<char> = t.text.chars().collect();
                let Some((&last, before)) = chars.split_last() else {
                    return CwStep::Nothing;
                };
                let one = |c: char| Typing {
                    text: c.to_string(),
                    shown: c.to_string(),
                    char_like: t.char_like,
                };
                if self.cw_typing.frontend_fields {
                    // The frontend has taken the whole queue: a prosign's
                    // text goes in now, in order, its last character as
                    // the step.
                    for &c in before {
                        self.cw_landed_here(&one(c));
                        let _ = self.cw_dispatch(Command::ListKey(ListKey::Char(c)));
                    }
                    self.cw_landed_here(&one(last));
                    self.cw_typing.mark = Some(Mark::Filter);
                    return CwStep::Do(Command::ListKey(ListKey::Char(last)));
                }
                // A prosign's text goes in one character at a time, each
                // as a key: the rest wait for the next tick, first in line.
                let first = chars[0];
                for (i, &c) in chars[1..].iter().enumerate() {
                    self.cw_typing.waiting.insert(i, CwTyped::Char(c));
                }
                if chars.len() > 1 {
                    self.wake.wake();
                }
                self.cw_landed_here(&one(first));
                self.cw_typing.mark = Some(Mark::Filter);
                CwStep::Do(Command::ListKey(ListKey::Char(first)))
            }
        }
    }

    /// A plain list: a keyed letter never chooses, jumps or marks.
    fn cw_plain_list(&mut self, typed: &CwTyped) -> CwStep {
        match typed {
            CwTyped::Enter => {
                self.cw_flush_unsent();
                CwStep::Do(Command::ListKey(ListKey::Enter))
            }
            CwTyped::Escape => {
                self.cw_flush_unsent();
                CwStep::Do(Command::ListKey(ListKey::Escape))
            }
            CwTyped::Palette => {
                self.cw_say("cw-typing-close-first");
                CwStep::Nothing
            }
            CwTyped::Space { automatic: true } => {
                self.cw_flush_unsent();
                CwStep::Nothing
            }
            t if is_text(t) => {
                self.cw_once_here("cw-typing-nowhere");
                self.cw_unsent(t);
                CwStep::Nothing
            }
            other => {
                self.cw_code_unused(other);
                CwStep::Nothing
            }
        }
    }

    /// The prompt open now, as it stands.
    fn cw_prompt_mark(&self) -> Option<Mark> {
        self.prompt_model()
            .map(|m| Mark::Prompt(m.text(), m.caret()))
    }

    /// A prompt of the app core's (not secret).
    fn cw_prompt(
        &mut self,
        typed: &CwTyped,
        text_only: bool,
        purpose: Option<PromptPurpose>,
    ) -> CwStep {
        let before = self.prompt_model().map(|m| {
            let text: Vec<char> = m.text().chars().collect();
            text[..m.caret().min(text.len())].iter().collect::<String>()
        });
        let Some(before) = before else {
            return self.cw_unseen(typed);
        };
        let now = self.cw_prompt_mark();
        self.cw_check_run(now);
        match typed {
            CwTyped::Space { automatic: true } if !self.cw_typing.after_char => CwStep::Nothing,
            CwTyped::Backspace | CwTyped::EraseWord => {
                let word = *typed == CwTyped::EraseWord;
                match self.cw_erase_plan(&before, word) {
                    Some(gone) if self.prompt_keyed_erase(&gone) => {
                        self.cw_erased(&gone, word);
                        self.cw_typing.mark = self.cw_prompt_mark();
                        CwStep::Done
                    }
                    _ => {
                        self.cw_nothing_erased(word);
                        CwStep::Nothing
                    }
                }
            }
            CwTyped::Enter | CwTyped::Escape | CwTyped::Palette if text_only => {
                self.cw_say("cw-typing-text-only");
                CwStep::Nothing
            }
            CwTyped::Enter => {
                if purpose.is_some_and(cw_enter_needs_keyboard) {
                    self.cw_say("cw-typing-enter-keyboard");
                    CwStep::Nothing
                } else {
                    self.cw_end_run();
                    CwStep::Do(Command::PromptKey(PromptKey::Enter))
                }
            }
            CwTyped::Escape => {
                self.cw_end_run();
                CwStep::Do(Command::PromptKey(PromptKey::Escape))
            }
            CwTyped::Palette => {
                self.cw_say("cw-typing-close-first");
                CwStep::Nothing
            }
            _ => {
                let Some(t) = self.cw_typing_of(typed, true) else {
                    return CwStep::Nothing;
                };
                if !before.ends_with(self.cw_typing.run.as_str()) {
                    self.cw_typing.run.clear();
                }
                let (mut landed, mut refused) = (String::new(), String::new());
                for c in t.text.chars() {
                    if self.prompt_keyed_char(c) {
                        landed.push(c);
                    } else {
                        refused.push(c);
                    }
                }
                if !refused.is_empty() {
                    // Never expected (keyed text holds no control
                    // character); what did not go in is said.
                    self.cw_unsent_text(&refused);
                }
                let t = Typing { text: landed, ..t };
                self.cw_landed_here(&t);
                self.cw_typing.mark = self.cw_prompt_mark();
                CwStep::Done
            }
        }
    }

    /// The document as it stands: its length and selection.
    fn cw_document_mark(&self) -> Option<Mark> {
        let ed = self.edit.as_ref()?.session.editor()?;
        let sel = ed.selection();
        Some(Mark::Document {
            len: ed.text().len_chars(),
            anchor: sel.anchor.0,
            head: sel.head.0,
        })
    }

    /// The document in edit mode.
    fn cw_document(&mut self, typed: &CwTyped) -> CwStep {
        let now = self.cw_document_mark();
        self.cw_check_run(now);
        match typed {
            CwTyped::Space { automatic: true } if !self.cw_typing.after_char => CwStep::Nothing,
            CwTyped::Enter => {
                self.cw_end_run();
                self.cw_landed(" ");
                CwStep::Do(Command::Insert("\n".to_owned()))
            }
            CwTyped::Escape => CwStep::Do(Command::Action(ActionId::Stop)),
            CwTyped::Palette => CwStep::Do(Command::Action(ActionId::CommandPalette)),
            CwTyped::Backspace | CwTyped::EraseWord => {
                let word = *typed == CwTyped::EraseWord;
                let n = self.cw_typing.run.chars().count();
                let gone = self
                    .cw_document_before(n)
                    .filter(|(_, empty)| *empty)
                    .and_then(|(before, _)| self.cw_erase_plan(&before, word));
                let caret = self.cw_document_caret();
                match (gone, caret) {
                    (Some(gone), Some(caret)) => {
                        let len = gone.chars().count();
                        let start = CharPos(caret.saturating_sub(len));
                        self.replace_range(CharRange::new(start, CharPos(caret)), "");
                        self.cw_erased(&gone, word);
                        self.cw_typing.mark = self.cw_document_mark();
                        CwStep::Done
                    }
                    _ => {
                        self.cw_nothing_erased(word);
                        CwStep::Nothing
                    }
                }
            }
            _ => {
                let Some(t) = self.cw_typing_of(typed, false) else {
                    return CwStep::Nothing;
                };
                let n = self.cw_typing.run.chars().count();
                let valid = self
                    .cw_document_before(n)
                    .is_some_and(|(before, empty)| empty && before.ends_with(&self.cw_typing.run));
                if !valid {
                    self.cw_typing.run.clear();
                }
                if !self.cw_type(&t.text) {
                    // Edit mode with no editor: nothing takes text.
                    return self.cw_nothing(typed);
                }
                self.cw_landed_here(&t);
                self.cw_typing.mark = self.cw_document_mark();
                CwStep::Done
            }
        }
    }

    /// The last `n` characters before the start of the editor's selection,
    /// and whether the selection is empty.
    fn cw_document_before(&self, n: usize) -> Option<(String, bool)> {
        let ed = self.edit.as_ref()?.session.editor()?;
        let sel = ed.selection();
        let start = sel.anchor.0.min(sel.head.0);
        let from = start.saturating_sub(n);
        Some((
            ed.text().slice(from..start).to_string(),
            sel.anchor == sel.head,
        ))
    }

    /// The editor's caret, in characters.
    fn cw_document_caret(&self) -> Option<usize> {
        let ed = self.edit.as_ref()?.session.editor()?;
        Some(ed.selection().head.0)
    }

    /// Types `text` at the cursor, as typing does (one undo step with the
    /// typing around it). False when there is no editor.
    pub(crate) fn cw_type(&mut self, text: &str) -> bool {
        let Some(range) = self.edit.as_ref().and_then(|e| {
            let sel = e.session.editor()?.selection();
            Some(if sel.anchor <= sel.head {
                CharRange::new(sel.anchor, sel.head)
            } else {
                CharRange::new(sel.head, sel.anchor)
            })
        }) else {
            return false;
        };
        self.replace_range(range, text);
        true
    }

    /// Nothing takes text. The Escape code is the Stop action and the
    /// palette code opens the palette; text is said at the end of the
    /// word, with how to give it a place once a run.
    fn cw_nothing(&mut self, typed: &CwTyped) -> CwStep {
        match typed {
            CwTyped::Escape => CwStep::Do(Command::Action(ActionId::Stop)),
            CwTyped::Palette => CwStep::Do(Command::Action(ActionId::CommandPalette)),
            CwTyped::Space { automatic: true } => {
                self.cw_flush_unsent();
                CwStep::Nothing
            }
            t if is_text(t) => {
                if !std::mem::replace(&mut self.cw_typing.said_nowhere, true) {
                    self.cw_flush_unsent();
                    let msg = self.cw_nowhere_words();
                    self.tell(&msg);
                }
                self.cw_unsent(t);
                CwStep::Nothing
            }
            other => {
                self.cw_code_unused(other);
                CwStep::Nothing
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_pairs_are_the_stores() {
        use textweaver_cw::extended::{DEFAULT_SHIFT_FIGURES, DEFAULT_SHIFT_SIGNS, parse_code};
        assert_eq!(DEFAULT_SHIFT_FIGURES, textweaver_store::CW_SHIFT_FIGURES);
        assert_eq!(DEFAULT_SHIFT_SIGNS, textweaver_store::CW_SHIFT_SIGNS);
        let store = [
            textweaver_store::CW_CODE_SHIFT,
            textweaver_store::CW_CODE_BACKSPACE,
            textweaver_store::CW_CODE_ENTER,
            textweaver_store::CW_CODE_SPACE,
            textweaver_store::CW_CODE_ESCAPE,
            textweaver_store::CW_CODE_PALETTE,
        ];
        for (e, words) in Editing::ALL.into_iter().zip(store) {
            assert_eq!(
                parse_code(words).map(|c| c.to_string()).as_deref(),
                Some(e.default_code()),
                "{e:?}"
            );
        }
    }

    #[test]
    fn only_the_practice_answer_is_text_only() {
        assert!(cw_text_only(PromptPurpose::CwCopy));
        assert!(cw_text_only(PromptPurpose::CwSend));
        assert!(cw_text_only(PromptPurpose::CwEcho));
        assert!(!cw_text_only(PromptPurpose::CwListen));
        assert!(!cw_text_only(PromptPurpose::CwLesson));
        assert!(!cw_text_only(PromptPurpose::Find));
        assert!(!cw_text_only(PromptPurpose::CommandPalette));
        assert!(cw_enter_needs_keyboard(PromptPurpose::ReplaceWith));
        assert!(cw_enter_needs_keyboard(PromptPurpose::LiveCheckIn));
        assert!(cw_enter_needs_keyboard(PromptPurpose::LiveSetup));
        assert!(!cw_enter_needs_keyboard(PromptPurpose::Find));
    }
}

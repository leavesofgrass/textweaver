//! Typing with a Morse key: where keyed text lands.
//!
//! Each thing the keying thread decodes is first resolved: the extended
//! codes of `[speech.cw]` (Shift, Backspace, Enter, Space, Escape and the
//! command palette, behind the switch `extended_codes`) and a waiting
//! Shift turn it into one [`CwTyped`]. Then **the router** sends it to the
//! place that takes text now, found in this order ([`App::cw_target`]):
//! a question, a list, a prompt, the document in edit mode, or nothing.
//!
//! The rulings that keep keying safe:
//!
//! - **No keyed thing ever answers yes.** A keyed y on a question says
//!   that yes needs the keyboard, and the question is said again; the
//!   Enter code only says it again. A keyed n or a, and the Escape code,
//!   answer no.
//! - **The Backspace code and the error sign erase keyed text only**: the
//!   run of characters keyed into this place that still sits, unbroken,
//!   just before the caret. Text typed on the keyboard, pasted, prefilled
//!   or already there is never removed.
//! - **A secret field takes nothing from the key**, and nothing keyed
//!   there is shown on the keyed line.
//! - **A practice answer takes text only** ([`cw_text_only`]): a keyed BT
//!   types `=`, and the Enter, Escape and palette codes do nothing there.
//! - **The Enter code is refused** where an answer replaces many things or
//!   sends something out ([`cw_enter_needs_keyboard`]).
//! - **Keyed text with nowhere to go is said**, once, never dropped in
//!   silence. In reading mode a keyed letter is never a quick key.
//! - Keyed characters are not spoken: the sidetone is the sound of keying,
//!   and the keyed line ("CW: text") is shown, not said.
//!
//! The Enter, Escape and palette codes act through [`App::dispatch`] with
//! the command the key sends in that place, so a code and its key never
//! disagree. After a keyed thing sent a command, the things decoded after
//! it wait for the next tick, when the models have adopted its effects.
//!
//! A frontend with text fields of its own (the textweaver app) says so
//! with [`App::set_cw_frontend_fields`]: keyed things then wait in a queue
//! ([`App::take_cw_typed`]), and the frontend hands each to the field with
//! the focus ([`App::cw_type_into_field`]) or back to the router
//! ([`App::cw_step`]).
//!
//! The code tree (beta 7 task 3.6), when it is built, takes keyed things
//! before the router ([`App::cw_before_router`]): it is then the one place
//! where the voice speaks as keyed characters arrive.

use std::collections::VecDeque;

use textweaver_core::{CharPos, CharRange};
use textweaver_cw::extended::{CodeProblem, Editing, ExtendedCodes};
use textweaver_cw::{Decoded, Keyed};
use textweaver_keymap::ActionId;
use textweaver_lexicon::args;
use textweaver_store::CwTypingIn;

use crate::app::{App, ListKind};
use crate::command::{Command, Confirm, Effect, PromptPurpose};
use crate::list_model::{ListKey, PromptKey};

/// The most characters of the keyed run kept: enough for any word the
/// error sign erases.
const RUN_CHARS: usize = 200;

/// One keyed thing, after the extended codes and Shift, before it lands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CwTyped {
    /// A letter, a figure or a sign.
    Char(char),
    /// A prosign with no sign on its code: its text, such as "<CT>".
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
    /// Nothing took it. What was due has been said.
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
    /// Nothing changes. What was due has been said.
    Nothing,
}

/// True for a prompt that takes keyed text only: every Morse code types
/// its text, and no code answers, cancels or opens anything. Today the
/// practice answer, `CwCopy`. A practice purpose added later (the sending
/// answer) is added to this one function.
pub(crate) fn cw_text_only(purpose: PromptPurpose) -> bool {
    matches!(purpose, PromptPurpose::CwCopy)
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

/// A place keyed text went: the target, and the prompt's purpose.
type Place = (CwTarget, Option<PromptPurpose>);

/// The typing state, one field of `App` beside `cw_keying`.
#[derive(Debug, Default)]
pub(crate) struct CwTyping {
    /// The frontend has text fields of its own: keyed things wait for it.
    frontend_fields: bool,
    /// Keyed things not yet routed, oldest first.
    waiting: VecDeque<CwTyped>,
    /// A keyed thing sent a command in this tick: the rest wait.
    held: bool,
    codes: ExtendedCodes,
    problems: Vec<CodeProblem>,
    /// Shift was keyed and waits for the next character.
    shift: bool,
    /// The keyed run: what was keyed into the present place and is still
    /// just before the caret. Emptied when the place changes.
    run: String,
    /// The last thing that landed here was a character, a sign or a
    /// prosign's text: an automatic space may follow.
    after_char: bool,
    last: Option<Place>,
    /// "Nothing here takes keyed text" was said, and nothing has landed
    /// since.
    said_nowhere: bool,
    /// The once-a-place message (secret, the document only, a plain list,
    /// text only) was said in this place.
    said_here: bool,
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

    /// The keyed things that wait for the frontend, oldest first.
    pub fn take_cw_typed(&mut self) -> Vec<CwTyped> {
        if !self.cw_typing.frontend_fields {
            return Vec::new();
        }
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
        if !matches!(
            typed,
            CwTyped::Char(_) | CwTyped::Prosign(_) | CwTyped::Shared { .. } | CwTyped::Space { .. }
        ) {
            self.cw_typing.after_char = false;
        }
        let document_only = self.settings.speech.cw.typing_in == CwTypingIn::Document;
        let step = if document_only
            && matches!(
                target,
                CwTarget::Question | CwTarget::FilterList | CwTarget::List | CwTarget::Prompt
            ) {
            self.cw_once_here("cw-typing-document-only");
            CwStep::Nothing
        } else {
            match target {
                CwTarget::Secret => {
                    self.cw_once_here("cw-typing-secret");
                    CwStep::Nothing
                }
                CwTarget::Question => self.cw_question(typed),
                CwTarget::FilterList => self.cw_filter_list(typed),
                CwTarget::List => self.cw_plain_list(typed),
                CwTarget::Prompt | CwTarget::TextOnly if self.cw_typing.frontend_fields => {
                    // In the app a prompt's text goes through its field.
                    self.cw_nowhere();
                    CwStep::Nothing
                }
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
            CwStep::Do(cmd) => (true, self.dispatch(cmd)),
            CwStep::Done | CwStep::Nothing => (false, Vec::new()),
        }
    }

    /// `typed` for a one-line field holding `text`, with `selection` as a
    /// byte range (the caret when empty). `enter_replaces` is true for a
    /// field whose Enter replaces or sends and that has no prompt model,
    /// such as "Replace with". Works with no prompt model open.
    pub fn cw_type_into_field(
        &mut self,
        typed: &CwTyped,
        text: &str,
        selection: std::ops::Range<usize>,
        enter_replaces: bool,
    ) -> FieldEdit {
        let model = self.prompt_model().map(|p| (p.purpose, p.is_secret()));
        let purpose = model.map(|(p, _)| p);
        if model.is_some_and(|(_, secret)| secret) {
            self.cw_enter_place((CwTarget::Secret, purpose));
            self.cw_once_here("cw-typing-secret");
            return FieldEdit::Nothing;
        }
        let text_only = purpose.is_some_and(cw_text_only);
        let target = if text_only {
            CwTarget::TextOnly
        } else {
            CwTarget::Field
        };
        self.cw_enter_place((target, purpose));
        let char_like = matches!(
            typed,
            CwTyped::Char(_) | CwTyped::Prosign(_) | CwTyped::Shared { .. } | CwTyped::Space { .. }
        );
        if !char_like {
            self.cw_typing.after_char = false;
        }
        if !text_only && self.settings.speech.cw.typing_in == CwTypingIn::Document {
            self.cw_once_here("cw-typing-document-only");
            return FieldEdit::Nothing;
        }
        let (Some(head), Some(tail)) = (
            text.get(..selection.start),
            text.get(selection.end.max(selection.start)..),
        ) else {
            return FieldEdit::Nothing;
        };
        let empty_selection = selection.end <= selection.start;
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
                    self.cw_nothing_erased();
                    return FieldEdit::Nothing;
                };
                let kept = &head[..head.len() - gone.len()];
                self.cw_erased(&gone, word);
                FieldEdit::Replace {
                    text: format!("{kept}{tail}"),
                    caret: kept.len(),
                }
            }
            CwTyped::Enter | CwTyped::Escape | CwTyped::Palette if text_only => {
                self.cw_once_here("cw-typing-text-only");
                FieldEdit::Nothing
            }
            CwTyped::Enter => {
                if enter_replaces || purpose.is_some_and(cw_enter_needs_keyboard) {
                    let msg = self.msg("cw-typing-enter-keyboard");
                    self.tell(&msg);
                    FieldEdit::Nothing
                } else {
                    self.cw_typing.run.clear();
                    FieldEdit::Enter
                }
            }
            CwTyped::Escape => {
                self.cw_typing.run.clear();
                FieldEdit::Escape
            }
            CwTyped::Palette => {
                let msg = self.msg("cw-typing-close-first");
                self.tell(&msg);
                FieldEdit::Nothing
            }
            _ => {
                let Some(t) = self.cw_typing_of(typed, true) else {
                    return FieldEdit::Nothing;
                };
                if !empty_selection || !head.ends_with(self.cw_typing.run.as_str()) {
                    self.cw_typing.run.clear();
                }
                let new = format!("{head}{}{tail}", t.text);
                let caret = head.len() + t.text.len();
                self.cw_landed_here(&t);
                FieldEdit::Replace { text: new, caret }
            }
        }
    }

    /// A dialog of the frontend's is open and no text field has the
    /// focus: says so, once.
    pub fn cw_nowhere(&mut self) {
        if std::mem::replace(&mut self.cw_typing.said_nowhere, true) {
            return;
        }
        let msg = self.msg("cw-typing-nowhere");
        self.tell(&msg);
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
    /// given back. No tree is built yet, so nothing is taken here.
    pub(crate) fn cw_before_router(&mut self, _decoded: &Decoded) -> bool {
        false
    }

    /// True while keyed things wait to be routed.
    pub(crate) fn cw_typing_waits(&self) -> bool {
        !self.cw_typing.frontend_fields && !self.cw_typing.waiting.is_empty()
    }

    /// Shift waits for the next character: the keyed line shows it.
    pub(crate) fn cw_shift_waiting(&self) -> bool {
        self.cw_typing.shift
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
        // A secret field takes nothing: not a character, not a code, not
        // even Shift.
        if self.cw_target() == CwTarget::Secret {
            let purpose = self.prompt_model().map(|p| p.purpose);
            self.cw_enter_place((CwTarget::Secret, purpose));
            self.cw_once_here("cw-typing-secret");
            return Vec::new();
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
            self.cw_typing.waiting.push_back(typed);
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
        t.held = false;
        t.shift = false;
        t.run.clear();
        t.after_char = false;
        t.last = None;
        t.said_nowhere = false;
        t.said_here = false;
        self.cw_read_codes();
        if !announce || self.cw_target() != CwTarget::Nothing {
            return None;
        }
        self.cw_typing.said_nowhere = true;
        Some(self.cw_nowhere_words())
    }

    /// Says each code or pair that cannot be used, through `warn`.
    pub(crate) fn cw_say_code_problems(&mut self) {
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
    /// unusable codes are said when they changed.
    pub(crate) fn cw_codes_changed(&mut self) {
        let before = self.cw_typing.problems.clone();
        self.cw_read_codes();
        if self.cw_typing.problems != before && !self.cw_typing.problems.is_empty() {
            self.cw_say_code_problems();
        }
    }

    /// The code's name in words ("Command palette").
    fn cw_code_name(&self, e: Editing) -> String {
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
                    let msg = self.msg("cw-keying-unknown");
                    self.tell(&msg);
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
        let msg = self.msg_args("cw-code-no-pair", &args!["char" => text]);
        self.tell(&msg);
    }

    /// The place keyed text goes to now: when it is another, the keyed
    /// run and the once-a-place messages are forgotten.
    fn cw_enter_place(&mut self, place: Place) {
        let t = &mut self.cw_typing;
        if t.last == Some(place) {
            return;
        }
        t.last = Some(place);
        t.run.clear();
        t.after_char = false;
        t.said_here = false;
    }

    /// Says `id` once in this place.
    fn cw_once_here(&mut self, id: &str) {
        if std::mem::replace(&mut self.cw_typing.said_here, true) {
            return;
        }
        let msg = self.msg(id);
        self.tell(&msg);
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

    fn cw_nothing_erased(&mut self) {
        let msg = self.msg("cw-keying-nothing-erased");
        self.tell(&msg);
    }

    /// A question waits. No keyed thing answers yes.
    fn cw_question(&mut self, typed: &CwTyped) -> CwStep {
        match typed {
            CwTyped::Char(c) if c.to_lowercase().eq(['y']) => {
                let msg = self.msg("cw-typing-yes-keyboard");
                self.tell(&msg);
                CwStep::Do(Command::Confirm(Confirm::Repeat))
            }
            CwTyped::Char(c) if c.to_lowercase().eq(['n']) || c.to_lowercase().eq(['a']) => {
                CwStep::Do(Command::Confirm(Confirm::No))
            }
            CwTyped::Escape => CwStep::Do(Command::Confirm(Confirm::No)),
            CwTyped::Space { automatic: true } => CwStep::Nothing,
            CwTyped::Palette => {
                let msg = self.msg("cw-typing-close-first");
                self.tell(&msg);
                CwStep::Nothing
            }
            _ => CwStep::Do(Command::Confirm(Confirm::Repeat)),
        }
    }

    /// A list that filters as you type, or the file browser.
    fn cw_filter_list(&mut self, typed: &CwTyped) -> CwStep {
        // The file browser keeps its filter to itself: it is not read
        // here, so the Backspace code erases nothing there.
        let filter = self.list_filter().map(str::to_owned);
        match typed {
            CwTyped::Enter => CwStep::Do(Command::ListKey(ListKey::Enter)),
            CwTyped::Escape => CwStep::Do(Command::ListKey(ListKey::Escape)),
            CwTyped::Palette => {
                let msg = self.msg("cw-typing-close-first");
                self.tell(&msg);
                CwStep::Nothing
            }
            CwTyped::EraseWord => {
                self.cw_nothing_erased();
                CwStep::Nothing
            }
            CwTyped::Backspace => {
                let gone = filter.and_then(|f| self.cw_erase_plan(&f, false));
                match gone {
                    Some(gone) => {
                        self.cw_erased(&gone, false);
                        CwStep::Do(Command::ListKey(ListKey::Backspace))
                    }
                    None => {
                        self.cw_nothing_erased();
                        CwStep::Nothing
                    }
                }
            }
            CwTyped::Space { automatic: true } if !self.cw_typing.after_char => CwStep::Nothing,
            _ => {
                let Some(t) = self.cw_typing_of(typed, true) else {
                    return CwStep::Nothing;
                };
                let mut chars = t.text.chars();
                let Some(first) = chars.next() else {
                    return CwStep::Nothing;
                };
                // A prosign's text goes in one character at a time, each
                // as a key: the rest wait for the next tick.
                for (i, c) in chars.enumerate() {
                    self.cw_typing.waiting.insert(i, CwTyped::Char(c));
                }
                if !self.cw_typing.waiting.is_empty() {
                    self.wake.wake();
                }
                let valid = filter
                    .as_deref()
                    .is_some_and(|f| f.ends_with(self.cw_typing.run.as_str()));
                if !valid {
                    self.cw_typing.run.clear();
                }
                let one = Typing {
                    text: first.to_string(),
                    shown: first.to_string(),
                    char_like: t.char_like,
                };
                self.cw_landed_here(&one);
                CwStep::Do(Command::ListKey(ListKey::Char(first)))
            }
        }
    }

    /// A plain list: a keyed letter never chooses, jumps or marks.
    fn cw_plain_list(&mut self, typed: &CwTyped) -> CwStep {
        match typed {
            CwTyped::Enter => CwStep::Do(Command::ListKey(ListKey::Enter)),
            CwTyped::Escape => CwStep::Do(Command::ListKey(ListKey::Escape)),
            CwTyped::Palette => {
                let msg = self.msg("cw-typing-close-first");
                self.tell(&msg);
                CwStep::Nothing
            }
            CwTyped::Backspace | CwTyped::EraseWord => {
                self.cw_nothing_erased();
                CwStep::Nothing
            }
            CwTyped::Space { automatic: true } => CwStep::Nothing,
            _ => {
                self.cw_once_here("cw-typing-nowhere");
                CwStep::Nothing
            }
        }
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
            return CwStep::Nothing;
        };
        match typed {
            CwTyped::Space { automatic: true } if !self.cw_typing.after_char => CwStep::Nothing,
            CwTyped::Backspace | CwTyped::EraseWord => {
                let word = *typed == CwTyped::EraseWord;
                match self.cw_erase_plan(&before, word) {
                    Some(gone) if self.prompt_keyed_erase(&gone) => {
                        self.cw_erased(&gone, word);
                        CwStep::Done
                    }
                    _ => {
                        self.cw_nothing_erased();
                        CwStep::Nothing
                    }
                }
            }
            CwTyped::Enter | CwTyped::Escape | CwTyped::Palette if text_only => {
                self.cw_once_here("cw-typing-text-only");
                CwStep::Nothing
            }
            CwTyped::Enter => {
                if purpose.is_some_and(cw_enter_needs_keyboard) {
                    let msg = self.msg("cw-typing-enter-keyboard");
                    self.tell(&msg);
                    CwStep::Nothing
                } else {
                    self.cw_typing.run.clear();
                    CwStep::Do(Command::PromptKey(PromptKey::Enter))
                }
            }
            CwTyped::Escape => {
                self.cw_typing.run.clear();
                CwStep::Do(Command::PromptKey(PromptKey::Escape))
            }
            CwTyped::Palette => {
                let msg = self.msg("cw-typing-close-first");
                self.tell(&msg);
                CwStep::Nothing
            }
            _ => {
                let Some(t) = self.cw_typing_of(typed, true) else {
                    return CwStep::Nothing;
                };
                if !before.ends_with(self.cw_typing.run.as_str()) {
                    self.cw_typing.run.clear();
                }
                for c in t.text.chars() {
                    self.prompt_keyed_char(c);
                }
                self.cw_landed_here(&t);
                CwStep::Done
            }
        }
    }

    /// The document in edit mode.
    fn cw_document(&mut self, typed: &CwTyped) -> CwStep {
        match typed {
            CwTyped::Space { automatic: true } if !self.cw_typing.after_char => CwStep::Nothing,
            CwTyped::Enter => {
                self.cw_typing.run.clear();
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
                        CwStep::Done
                    }
                    _ => {
                        self.cw_nothing_erased();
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
    /// palette code opens the palette; anything else is said, once.
    fn cw_nothing(&mut self, typed: &CwTyped) -> CwStep {
        match typed {
            CwTyped::Escape => CwStep::Do(Command::Action(ActionId::Stop)),
            CwTyped::Palette => CwStep::Do(Command::Action(ActionId::CommandPalette)),
            CwTyped::Space { automatic: true } => CwStep::Nothing,
            _ => {
                if !std::mem::replace(&mut self.cw_typing.said_nowhere, true) {
                    let msg = self.cw_nowhere_words();
                    self.tell(&msg);
                }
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
        assert!(!cw_text_only(PromptPurpose::Find));
        assert!(!cw_text_only(PromptPurpose::CommandPalette));
        assert!(cw_enter_needs_keyboard(PromptPurpose::ReplaceWith));
        assert!(cw_enter_needs_keyboard(PromptPurpose::LiveCheckIn));
        assert!(cw_enter_needs_keyboard(PromptPurpose::LiveSetup));
        assert!(!cw_enter_needs_keyboard(PromptPurpose::Find));
    }
}

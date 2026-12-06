//! Keyed Morse text in the window: where each keyed thing lands.
//!
//! The window has text fields of its own (a prompt's field, the palette's
//! filter, a setting's new value, "Find what" and "Replace with"), so it
//! says so to the app core once, at start ([`declare`]). From then on the
//! core types nothing keyed by itself: each keyed thing waits in a queue,
//! and the window takes the queue on every tick of its clock, far more
//! often than the core's limit (`textweaver_app::CW_QUEUE_LIMIT`), and
//! hands each thing on, in order, with [`route`]:
//!
//! - **A text field of the window has the focus.** The core is given the
//!   field's real text and caret, and whether it is "Replace with"
//!   (`App::cw_type_into_field`). The field then shows what the core did
//!   (the keyed run, the automatic space, the keyed Backspace), and the
//!   window runs what a typed change, Enter or Escape in that field runs,
//!   so it is announced the way typing there is. In a prompt of the
//!   core's, the prompt model takes the new text at once, as a keyed step
//!   (`App::cw_prompt_text_keyed`), so the keyed run goes on.
//! - **A dialog is open and no field of it has the focus.** Only a question
//!   of the core's, or a list of the core's that the window draws, takes
//!   keyed things; anything else is "nothing takes keyed text"
//!   (`App::cw_nowhere`). So text keyed with the find and replace panel
//!   open never goes into the document behind it, even while the panel's
//!   replace loop holds a list the window does not show.
//! - **No dialog, or a question or a list.** The core's router decides
//!   (`App::cw_step`), and [`handle`] picks the window's handler: a
//!   question's answer, a list's key, any other command. No keyed step
//!   answers yes. Keyed text in a list's filter goes through
//!   `App::cw_route`, which keeps the keyed run, so the Backspace code can
//!   erase it.
//!
//! A keyboard edit of a field ends the keyed run there ([`keyboard_edit`]).
//! The window's driver calls these with its live window; the tests call
//! them with the test harness, the way the driver does.

use masonry::core::WidgetId;
use masonry::widgets::{TextAction, TextArea};
use textweaver_app::{
    App, Command, Confirm, CwStep, CwTarget, CwTyped, Effect, FieldEdit, ListKey,
};

use crate::gui::Host;

/// Tells the app core that the window has text fields of its own and
/// takes keyed things from the queue (`App::take_cw_typed`) on every tick.
/// The window calls it once, at start.
pub fn declare(app: &mut App) {
    app.set_cw_frontend_fields(true);
}

/// What the window has open, as keyed text needs to know it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Open {
    /// No dialog.
    Nothing,
    /// A prompt of the app core's, in the prompt field.
    Prompt,
    /// The command palette or a setting's new value, in the prompt field.
    Field,
    /// The find and replace panel, with its two fields.
    Find {
        /// "Find what".
        find: WidgetId,
        /// "Replace with": Enter there replaces.
        with: WidgetId,
    },
    /// A list of the app core's, or the voice manager, drawn by the window.
    List,
    /// A question of the app core's.
    Question,
    /// Any other dialog: the settings, the join QR code, and the like.
    Other,
}

/// What the window does next for one keyed thing.
#[derive(Debug)]
pub enum Step {
    /// Nothing more: what was due has been typed or said.
    Done,
    /// The field `field` now holds `text`: run what a typed change runs.
    Changed {
        /// The field.
        field: WidgetId,
        /// Its new text.
        text: String,
    },
    /// Run what Enter in the field `field` runs, with its `text`.
    Entered {
        /// The field.
        field: WidgetId,
        /// Its text.
        text: String,
    },
    /// Run what Escape in the field `field` runs.
    Cancelled {
        /// The field.
        field: WidgetId,
    },
    /// Send this command through the window's own handler: a question's
    /// answer, a list's key, or any other command.
    Command(Command),
    /// The core routed it into a list; the list dialog follows, and these
    /// effects run.
    Listed(Vec<Effect>),
}

/// The text field of the window with the focus, and whether its Enter
/// replaces ("Replace with").
pub fn focused_field(host: &mut impl Host, open: Open) -> Option<(WidgetId, bool)> {
    let focus = host.focus_now()?;
    match open {
        Open::Find { find, with } => {
            if focus == find {
                Some((find, false))
            } else if focus == with {
                Some((with, true))
            } else {
                None
            }
        }
        Open::Prompt | Open::Field => field_state(host, focus).map(|_| (focus, false)),
        Open::Nothing | Open::List | Open::Question | Open::Other => None,
    }
}

/// The text and selection (a byte range; the caret when empty) of the
/// editable text field `id`; `None` when `id` is not one.
pub fn field_state(host: &mut impl Host, id: WidgetId) -> Option<(String, std::ops::Range<usize>)> {
    if !host.has_widget(id) {
        return None;
    }
    host.edit_id(id, |mut w| {
        w.try_downcast::<TextArea<true>>().map(|t| {
            let text = t.widget.text().to_string();
            let sel = t.widget.selection_byte_range();
            let (start, end) = (sel.start.min(sel.end), sel.start.max(sel.end));
            (text, start..end)
        })
    })
}

/// Shows `text` in the field `id`, with the caret at the byte `caret`.
fn set_field(host: &mut impl Host, id: WidgetId, text: &str, caret: usize) {
    host.edit_id(id, |mut w| {
        if let Some(mut t) = w.try_downcast::<TextArea<true>>() {
            TextArea::reset_text(&mut t, text);
            TextArea::select_byte_range(&mut t, caret, caret);
        }
    });
}

/// One keyed thing, `typed`, with `open` open: lands it in the focused
/// field, or asks the core's router, and says what the window does next.
pub fn route(app: &mut App, host: &mut impl Host, open: Open, typed: &CwTyped) -> Step {
    if let Some((field, enter_replaces)) = focused_field(host, open) {
        let Some((text, selection)) = field_state(host, field) else {
            app.cw_nowhere(typed);
            return Step::Done;
        };
        return match app.cw_type_into_field(typed, &text, selection, enter_replaces) {
            FieldEdit::Replace { text, caret } => {
                set_field(host, field, &text, caret);
                Step::Changed { field, text }
            }
            FieldEdit::Enter => Step::Entered { field, text },
            FieldEdit::Escape => Step::Cancelled { field },
            FieldEdit::Nothing => Step::Done,
        };
    }
    let target = app.cw_target();
    let list = matches!(target, CwTarget::List | CwTarget::FilterList);
    // A list of the app core's takes keyed things only when the window
    // draws it: the find panel's replace loop and the join QR code keep
    // a list the window does not show, and its Enter is not the focused
    // control's. Keyed text there is said, never sent.
    if list && open != Open::List {
        app.cw_nowhere(typed);
        return Step::Done;
    }
    if open != Open::Nothing && target != CwTarget::Question && !list {
        // A dialog of the window's own with no field in focus (the find
        // panel's buttons, the settings): nothing here takes keyed text,
        // and nothing goes into the document behind it.
        app.cw_nowhere(typed);
        return Step::Done;
    }
    if list && !matches!(typed, CwTyped::Enter | CwTyped::Escape) {
        return Step::Listed(app.cw_route(typed.clone()));
    }
    match app.cw_step(typed) {
        CwStep::Do(cmd) => Step::Command(cmd),
        CwStep::Done | CwStep::Nothing => Step::Done,
    }
}

/// What a keyed step does to a field of the window, as the field's own
/// `TextAction` would.
#[derive(Debug, PartialEq, Eq)]
pub enum FieldDo {
    /// The field now holds this text.
    Changed(String),
    /// Enter, with the field's text.
    Entered(String),
    /// Escape.
    Cancelled,
}

/// Which of the window's handlers runs one keyed step ([`handle`]).
#[derive(Debug)]
pub enum Handle {
    /// None: the step is done.
    Nothing,
    /// The app's prompt model takes the prompt field's keyed text
    /// (`App::cw_prompt_text_keyed`), so the keyed run goes on.
    PromptKeyed(String),
    /// What a typed change, Enter or Escape in `field` runs.
    Field {
        /// The field.
        field: WidgetId,
        /// What happened in it.
        action: FieldDo,
    },
    /// The question dialog's answer. Never yes.
    Answer(Confirm),
    /// The list dialog's key.
    ListKey(ListKey),
    /// Any other command, through the window's dispatch. Never yes.
    Dispatch(Command),
    /// The list dialog follows a keyed change to its filter.
    ListShown(Vec<Effect>),
    /// A list key with no list in the window: never sent; the keyed thing
    /// is said instead (`App::cw_nowhere`).
    Dropped,
}

/// The window's handler for `step`, with `open` open.
pub fn handle(open: Open, step: Step) -> Handle {
    match step {
        Step::Done => Handle::Nothing,
        Step::Changed { text, .. } if open == Open::Prompt => Handle::PromptKeyed(text),
        Step::Changed { field, text } => Handle::Field {
            field,
            action: FieldDo::Changed(text),
        },
        Step::Entered { field, text } => Handle::Field {
            field,
            action: FieldDo::Entered(text),
        },
        Step::Cancelled { field } => Handle::Field {
            field,
            action: FieldDo::Cancelled,
        },
        Step::Command(Command::Confirm(a)) => {
            // One guard everywhere: no keyed step answers yes.
            let a = if a == Confirm::Yes {
                Confirm::Repeat
            } else {
                a
            };
            if open == Open::Question {
                Handle::Answer(a)
            } else {
                Handle::Dispatch(Command::Confirm(a))
            }
        }
        Step::Command(Command::ListKey(k)) if open == Open::List => Handle::ListKey(k),
        Step::Command(Command::ListKey(_)) => Handle::Dropped,
        Step::Command(cmd) => Handle::Dispatch(cmd),
        Step::Listed(effects) => Handle::ListShown(effects),
    }
}

/// A field of the window sent `action` from the keyboard (typed, pasted,
/// deleted), even one that puts back the same text and caret: the keyed
/// run there ends, so the Backspace code never erases typed text. The
/// window calls it for every `TextAction` its widgets send, never for
/// the ones keyed text makes.
pub fn keyboard_edit(app: &mut App, action: &TextAction) {
    if matches!(action, TextAction::Changed(_)) {
        app.cw_field_edited();
    }
}

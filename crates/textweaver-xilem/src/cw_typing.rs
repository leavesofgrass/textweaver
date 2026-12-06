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
//!   so it is announced the way typing there is.
//! - **A dialog is open and no field of it has the focus.** Only a question
//!   or a list of the core's takes keyed things; anything else is
//!   "nothing takes keyed text" (`App::cw_nowhere`). So text keyed with the
//!   find and replace panel open never goes into the document behind it.
//! - **No dialog, or a question or a list.** The core's router decides
//!   (`App::cw_step`), and the window sends what it says through its own
//!   handlers: a question's answer, a list's key, any other command. A
//!   keyed character never answers yes. Keyed text in a list's filter goes
//!   through `App::cw_route`, which keeps the keyed run, so the Backspace
//!   code can erase it.
//!
//! The window's driver calls these with its live window; the tests call
//! them with the test harness, the way the driver does.

use masonry::core::WidgetId;
use masonry::widgets::TextArea;
use textweaver_app::{App, Command, CwStep, CwTarget, CwTyped, Effect, FieldEdit};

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
    /// A dialog whose text field is the prompt field: a prompt of the app
    /// core's, the command palette, or a setting's new value.
    Field,
    /// The find and replace panel, with its two fields.
    Find {
        /// "Find what".
        find: WidgetId,
        /// "Replace with": Enter there replaces.
        with: WidgetId,
    },
    /// Any other dialog: a question, a list, the voice manager, the
    /// settings, the join QR code.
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
        Open::Field => field_state(host, focus).map(|_| (focus, false)),
        Open::Nothing | Open::Other => None,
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
    let core_dialog = matches!(
        target,
        CwTarget::Question | CwTarget::List | CwTarget::FilterList
    );
    if open != Open::Nothing && !core_dialog {
        // A dialog of the window's own with no field in focus (the find
        // panel's buttons, the settings): nothing here takes keyed text,
        // and nothing goes into the document behind it.
        app.cw_nowhere(typed);
        return Step::Done;
    }
    let list = matches!(target, CwTarget::List | CwTarget::FilterList);
    if list && !matches!(typed, CwTyped::Enter | CwTyped::Escape) {
        return Step::Listed(app.cw_route(typed.clone()));
    }
    match app.cw_step(typed) {
        CwStep::Do(cmd) => Step::Command(cmd),
        CwStep::Done | CwStep::Nothing => Step::Done,
    }
}

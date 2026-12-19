//! The settings dialog, built from the app's settings schema (ADR-0024).
//!
//! The schema (`App::settings_schema`) lists every setting with its
//! section, label, help, and kind. The dialog shows the sections as a list
//! on the left and the chosen section's settings as a form on the right:
//!
//! - an on-or-off setting is a check box;
//! - a number is a slider, with its range, step, and unit;
//! - a choice is a combo box showing the chosen value;
//! - text and lists are edit fields, typed in a prompt (Enter);
//! - tables (pronunciations, abbreviations) show their size and are edited
//!   in `settings.toml`.
//!
//! The form ([`SettingsGrid`]) is one focusable widget whose settings are
//! AccessKit nodes, like the lists ([`ChoiceList`](crate::dialog::ChoiceList)):
//! the focused setting is the form's active descendant, so a screen reader
//! reads it with its role, value, and help. Up and Down move between
//! settings, Left and Right change one, Space turns a switch on or off,
//! Enter types a new value, Delete puts the default back, and Control Page
//! Down and Control Page Up move between sections. Every change goes
//! through `App::set_setting`, which checks it, puts it into effect, and
//! saves it on the writer thread. The screen reader hears the new value
//! from the control itself; the dialog only announces what the control
//! cannot show (a value out of range, a change that needs a restart).

use masonry::accesskit::{Action, ActionData, Node, NodeId, Role, Toggled};
use masonry::core::keyboard::{Key, KeyState, NamedKey};
use masonry::core::{
    AccessCtx, AccessEvent, BrushIndex, ChildrenIds, EventCtx, LayoutCtx, MeasureCtx, PaintCtx,
    PointerButtonEvent, PointerEvent, PointerScrollEvent, PropertiesMut, PropertiesRef,
    RegisterCtx, StyleProperty, TextEvent, Update, UpdateCtx, Widget, WidgetMut, render_text,
};
use masonry::dpi::{LogicalPosition, PhysicalPosition};
use masonry::imaging::Painter;
use masonry::kurbo::{Affine, Axis, BezPath, Circle, Point, Rect, RoundedRect, Size, Stroke, Vec2};
use masonry::layout::{LenReq, Length};
use masonry::parley::Layout;
use masonry::parley::style::{FontFamily, FontWeight, LineHeight};
use serde_json::Value;
use textweaver_app::lexicon::args;
use textweaver_app::lexicon::i18n::Catalog;
use textweaver_app::{App, Frontend, Setting, SettingKind, SettingsContext, SettingsSchema};

use crate::theme::{self, Palette};

// --- The model.

/// How a setting is shown and changed in the form.
#[derive(Clone, Debug, PartialEq)]
pub enum RowKind {
    /// A check box, on or off.
    Toggle(bool),
    /// A slider.
    Number {
        /// The value.
        value: f64,
        /// Smallest value.
        min: f64,
        /// Largest value.
        max: f64,
        /// How much Left and Right change it.
        step: f64,
        /// The setting has a named first step before `min` ("same as
        /// character speed"); `value` is one step below `min` while it is
        /// chosen, and the value text names it.
        first: bool,
    },
    /// A combo box: Left and Right take the previous or next choice.
    Choice,
    /// An edit field, typed in a prompt.
    Text,
    /// A table, edited in `settings.toml`.
    Table,
}

/// One setting as the form shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct FormRow {
    /// The key's path in `settings.toml`.
    pub path: String,
    /// The label, shown and spoken.
    pub label: String,
    /// The help's first sentence: shown under the form and given as the
    /// control's description.
    pub help: String,
    /// The whole help, said by F1.
    pub full_help: String,
    /// How it is shown and changed.
    pub kind: RowKind,
    /// The value as shown and said ("300 words per minute", "Galaxy").
    pub value_text: String,
    /// A color setting's color, drawn as a sample beside its value (the
    /// value says the color and its contrast in words, so the sample is
    /// never the only cue); `None` for the theme's own color and other
    /// settings.
    pub swatch: Option<textweaver_app::theme::Rgb>,
    /// A choice that also takes typed text (a color: a name or
    /// `#rrggbb`): Enter types instead of stepping.
    pub typed_choice: bool,
}

impl FormRow {
    /// The row for a color setting (W6a6): its named color or `#rrggbb`,
    /// its contrast where it is drawn as a ratio and a word ("blue,
    /// contrast 4.8 to 1, good"), and a sample of the color.
    pub fn for_color(setting: &Setting, value: &Value, app: &App, c: &Catalog) -> Self {
        let mut row = FormRow::new(setting, value, c);
        row.typed_choice = true;
        row.swatch = value.as_str().and_then(|v| {
            textweaver_app::theme::reading::parse_setting(v)
                .ok()
                .flatten()
        });
        if app.system_colors_win() {
            // The system's high contrast colors are drawn instead: no
            // sample of a color that is not on the screen.
            row.swatch = None;
            row.value_text = c.fmt(
                "gui-colors-value-system",
                &args!["value" => row.value_text.as_str()],
            );
        } else if let Some((ratio, verdict)) = app.color_contrast(&setting.path) {
            row.value_text = c.fmt(
                "gui-colors-value",
                &args![
                    "value" => row.value_text.as_str(),
                    "ratio" => decimal(c, ratio),
                    "verdict" => verdict
                ],
            );
        }
        row
    }

    /// A highlight palette entry's row in the Colors dialog: the entry's
    /// name, then its color, shape and contrast in words, and a sample of
    /// its color. It is read only, like the other tables (the palette is
    /// edited in `settings.toml`); under 3 to 1 its help is the contrast
    /// warning, so the description says it too.
    pub fn for_palette(
        palette: &Setting,
        entry: textweaver_app::PaletteColorRow,
        c: &Catalog,
    ) -> Self {
        let warning = c.tr("colors-contrast-warning");
        let (help, full_help) = if entry.low {
            (warning.clone(), format!("{warning} {}", palette.help_in(c)))
        } else {
            (palette.short_help_in(c), palette.help_in(c))
        };
        FormRow {
            path: palette.path.clone(),
            label: entry.label,
            help,
            full_help,
            kind: RowKind::Table,
            value_text: entry.value,
            swatch: entry.color,
            typed_choice: false,
        }
    }

    /// The row for `setting` with its current `value`, in the catalog's
    /// language (W4d's labels, help, and values).
    pub fn new(setting: &Setting, value: &Value, c: &Catalog) -> Self {
        let kind = match &setting.kind {
            SettingKind::Toggle => RowKind::Toggle(value.as_bool().unwrap_or(false)),
            SettingKind::Number {
                min,
                max,
                step,
                first,
                ..
            } => RowKind::Number {
                value: if setting.is_first_step(value) {
                    min - step
                } else {
                    value.as_f64().unwrap_or(*min)
                },
                min: *min,
                max: *max,
                step: *step,
                first: first.is_some(),
            },
            SettingKind::Choice { .. } => RowKind::Choice,
            SettingKind::Text { .. } | SettingKind::List => RowKind::Text,
            SettingKind::Table => RowKind::Table,
        };
        FormRow {
            path: setting.path.clone(),
            label: setting.label_in(c),
            help: setting.short_help_in(c),
            full_help: setting.help_in(c),
            kind,
            value_text: setting.describe_in(c, value),
            swatch: None,
            typed_choice: false,
        }
    }

    /// What the prompt starts with when this setting is typed (Enter).
    pub fn is_typed(&self) -> bool {
        matches!(self.kind, RowKind::Number { .. } | RowKind::Text) || self.typed_choice
    }
}

/// A number with at most one decimal, in the catalog's form ("4.8" in
/// English, "4,8" in German), as the app writes contrast ratios.
fn decimal(c: &Catalog, x: f64) -> String {
    let rounded = (x * 10.0).round() / 10.0;
    let text = if rounded.fract() == 0.0 {
        format!("{}", rounded as i64)
    } else {
        format!("{rounded:.1}")
    };
    text.replace('.', &c.tr("number-decimal-separator"))
}

/// A change asked for in the form.
#[derive(Clone, Debug, PartialEq)]
pub enum FormChange {
    /// One step: `true` is larger, the next choice, or on.
    Step(bool),
    /// The default value.
    Reset,
    /// A value typed in the prompt, or set by a screen reader.
    Text(String),
    /// A number set by a screen reader (the slider's `SetValue`).
    Number(f64),
}

/// The first section of the settings dialog while nothing is typed: the
/// settings changed last, most recent first (W9b-d).
const RECENT: &str = "\u{1}recent";

/// The first section while a filter is typed: every setting it matches.
const MATCHING: &str = "\u{1}matching";

/// The last section of the settings dialog: every setting the window
/// shows, those that do not apply now too, each saying why.
const ALL: &str = "\u{1}all";

/// The highlight palette's table, whose entries end the Colors dialog.
const PALETTE: &str = "highlight.palette";

/// Which form a [`SettingsForm`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FormKind {
    /// The settings dialog: every section.
    Settings,
    /// View, Colors: every color setting.
    Colors,
    /// View, Reading settings: the reading settings.
    Reading,
}

/// The dialog's sections, in the schema's order, and their settings.
#[derive(Clone, Debug)]
pub struct SettingsForm {
    schema: SettingsSchema,
    /// Section ids (`voice`, `display`; the Colors and Reading dialogs'
    /// titles). The settings dialog's first section can be its recent
    /// block or the settings a filter matches, and its last is All
    /// settings ([`Self::special_section`]).
    pub sections: Vec<&'static str>,
    /// The speech engine and system the sections follow
    /// (`App::settings_context`).
    cx: SettingsContext,
    kind: FormKind,
    /// The settings changed last (`interface.recent_settings`).
    recent: Vec<String>,
    /// The filter typed in the form, and the settings it matches.
    filter: String,
    matching: Vec<String>,
}

impl SettingsForm {
    /// The window's settings form for `schema` (from
    /// `App::settings_schema`), leaving out the settings textweaver keeps
    /// for itself and those only the terminal reader uses.
    pub fn new(schema: SettingsSchema) -> Self {
        let mut form = SettingsForm {
            schema,
            sections: Vec::new(),
            kind: FormKind::Settings,
            recent: Vec::new(),
            filter: String::new(),
            matching: Vec::new(),
            cx: SettingsContext::any(),
        };
        form.fill_sections();
        form
    }

    /// The settings dialog as the window opens it: [`Self::new`] with the
    /// settings changed last as its first section, so it opens on the
    /// last-changed setting.
    pub fn for_window(app: &App) -> Self {
        let mut form = Self::new(app.settings_schema());
        form.recent = app.settings().interface.recent_settings.clone();
        form.cx = app.settings_context();
        form.fill_sections();
        form
    }

    /// Takes the device rows (the MIDI input) again from `app`'s schema,
    /// after a device list was read. True when a row's choices changed.
    pub fn take_device_rows(&mut self, app: &App) -> bool {
        let fresh = app.settings_schema();
        let mut changed = false;
        for s in &mut self.schema.settings {
            if !textweaver_app::device_lists::DEVICE_ROWS.contains(&s.path.as_str()) {
                continue;
            }
            if let Some(new) = fresh.get(&s.path)
                && new.kind != s.kind
            {
                s.kind = new.kind.clone();
                changed = true;
            }
        }
        changed
    }

    /// Follows `app` after a change: its speech engine and system, which
    /// decide what applies now. Returns true when the sections, or what
    /// section `section` lists, changed, so the dialog shows them again,
    /// and where that section now is in the list.
    pub fn follow(&mut self, app: &App, section: usize) -> (bool, usize) {
        let cx = app.settings_context();
        if cx == self.cx || self.kind != FormKind::Settings {
            return (false, section);
        }
        let id = self.sections.get(section).copied();
        let before: Vec<String> = self
            .settings_in(section)
            .iter()
            .map(|s| s.path.clone())
            .collect();
        let sections = self.sections.clone();
        // Morse code features turned on or off show or hide every Morse
        // setting (beta 8): the schema is taken again, and so is the
        // filter's list.
        if cx.morse != self.cx.morse {
            self.schema = app.settings_schema();
            if !self.filter.trim().is_empty() {
                let filter = self.filter.clone();
                let c = app.catalog();
                self.cx = cx.clone();
                self.set_filter(&filter, &c);
            }
        }
        self.cx = cx;
        self.fill_sections();
        let at = id
            .and_then(|id| self.sections.iter().position(|s| *s == id))
            .unwrap_or(0);
        let after: Vec<String> = self
            .settings_in(at)
            .iter()
            .map(|s| s.path.clone())
            .collect();
        (sections != self.sections || before != after, at)
    }

    /// The Colors dialog's form (W6a6): every color setting in one
    /// section, the reading aids' highlights first
    /// ([`textweaver_app::COLOR_SETTINGS`]).
    pub fn colors(schema: SettingsSchema) -> Self {
        SettingsForm {
            schema,
            sections: vec!["Colors"],
            kind: FormKind::Colors,
            recent: Vec::new(),
            filter: String::new(),
            matching: Vec::new(),
            cx: SettingsContext::any(),
        }
    }

    /// True for the Colors dialog's form.
    pub fn is_colors(&self) -> bool {
        self.kind == FormKind::Colors
    }

    /// The Reading settings dialog's form (W9b-d): the settings a reader
    /// changes most, in one section ([`textweaver_app::READING_SETTINGS`]).
    pub fn reading(schema: SettingsSchema) -> Self {
        SettingsForm {
            schema,
            sections: vec!["Reading settings"],
            kind: FormKind::Reading,
            recent: Vec::new(),
            filter: String::new(),
            matching: Vec::new(),
            cx: SettingsContext::any(),
        }
    }

    /// True for the Reading settings dialog's form.
    pub fn is_reading(&self) -> bool {
        self.kind == FormKind::Reading
    }

    /// The filter typed in the form ("" for none).
    pub fn filter(&self) -> &str {
        &self.filter
    }

    /// Types `query` as the form's filter, in `c`'s language and English:
    /// the first section becomes the settings it matches, which can be
    /// none. An empty query brings the recent block back.
    pub fn set_filter(&mut self, query: &str, c: &Catalog) {
        self.filter = query.to_owned();
        self.matching = if query.trim().is_empty() {
            Vec::new()
        } else {
            self.schema
                .in_window()
                .filter(|s| s.matches(c, query))
                .map(|s| s.path.clone())
                .collect()
        };
        self.fill_sections();
    }

    /// How many settings the filter matches.
    pub fn match_count(&self) -> usize {
        self.matching.len()
    }

    /// True when section `i` is the recent block or the filter's matches,
    /// not a section of the schema.
    pub fn special_section(&self, i: usize) -> bool {
        matches!(self.sections.get(i), Some(&RECENT | &MATCHING | &ALL))
    }

    fn fill_sections(&mut self) {
        if self.kind != FormKind::Settings {
            return;
        }
        let mut sections: Vec<&'static str> = Vec::new();
        if !self.filter.trim().is_empty() {
            sections.push(MATCHING);
        } else if self
            .recent
            .iter()
            .any(|p| self.schema.in_window().any(|s| &s.path == p))
        {
            sections.push(RECENT);
        }
        sections.extend(
            self.schema
                .sections_now(&self.cx, Frontend::Window)
                .into_iter()
                .map(|s| s.id),
        );
        sections.push(ALL);
        self.sections = sections;
    }

    fn by_paths<'a>(&'a self, paths: &'a [impl AsRef<str>]) -> Vec<&'a Setting> {
        paths
            .iter()
            .filter_map(|p| self.schema.get(p.as_ref()))
            .filter(|s| !s.internal && s.frontend.in_window())
            .collect()
    }

    /// The settings in section `i`, in order.
    pub fn settings_in(&self, i: usize) -> Vec<&Setting> {
        let Some(title) = self.sections.get(i) else {
            return Vec::new();
        };
        match self.kind {
            FormKind::Colors => return self.by_paths(&textweaver_app::COLOR_SETTINGS),
            FormKind::Reading => return self.by_paths(&textweaver_app::READING_SETTINGS),
            FormKind::Settings => {}
        }
        match *title {
            RECENT => {
                let n = textweaver_app::settings_schema::RECENT_SETTINGS;
                let mut v = self.by_paths(&self.recent);
                v.truncate(n);
                v
            }
            MATCHING => self.by_paths(&self.matching),
            ALL => self.schema.in_window().collect(),
            id => self.schema.in_section(id, &self.cx, Frontend::Window),
        }
    }

    /// The setting shown at `row` of section `section`. In the Colors
    /// dialog the rows after the color settings are the highlight
    /// palette's entries, which belong to `highlight.palette`.
    pub fn setting(&self, section: usize, row: usize) -> Option<&Setting> {
        let settings = self.settings_in(section);
        match settings.get(row) {
            Some(s) => Some(*s),
            None if self.is_colors() => self.palette_setting(),
            None => None,
        }
    }

    /// The highlight palette's table setting, when the window shows it.
    fn palette_setting(&self) -> Option<&Setting> {
        self.by_paths(&[PALETTE]).first().copied()
    }

    /// The rows of section `i`, with `app`'s current values. The Colors
    /// dialog ends with one row per highlight palette entry, each saying
    /// its color, shape and contrast in words (B1-g2c).
    pub fn rows(&self, i: usize, app: &App) -> Vec<FormRow> {
        let c = app.catalog();
        let mut rows: Vec<FormRow> = self
            .settings_in(i)
            .into_iter()
            .map(|s| {
                let value = app.setting_value(&s.path).unwrap_or(Value::Null);
                let mut row = if textweaver_app::is_color_setting(&s.path) {
                    FormRow::for_color(s, &value, app, &c)
                } else {
                    FormRow::new(s, &value, &c)
                };
                // Found by a search or in All settings: why it does
                // nothing now comes first in its description and help.
                if let Err(why) = textweaver_app::applies(&s.path, &self.cx) {
                    let why = why.message_in(&c);
                    row.help = format!("{why} {}", row.help).trim_end().to_owned();
                    row.full_help = format!("{why} {}", row.full_help).trim_end().to_owned();
                }
                row
            })
            .collect();
        if self.is_colors()
            && let Some(palette) = self.palette_setting()
        {
            rows.extend(
                app.palette_color_rows()
                    .into_iter()
                    .map(|e| FormRow::for_palette(palette, e, &c)),
            );
        }
        rows
    }

    /// Section `i`'s title in the catalog's language ("Speech").
    pub fn section_title(&self, i: usize, c: &Catalog) -> String {
        match self.kind {
            FormKind::Colors => return c.tr("section-colors"),
            FormKind::Reading => return c.tr("name-reading-form"),
            FormKind::Settings => {}
        }
        match self.sections.get(i) {
            Some(&RECENT) => return c.tr("gui-settings-recent"),
            Some(&MATCHING) => {
                return c.fmt(
                    "gui-settings-matching",
                    &args!["filter" => self.filter.as_str()],
                );
            }
            Some(&ALL) => return c.tr("settings-all"),
            _ => {}
        }
        let id = self.sections.get(i).copied().unwrap_or_default();
        let msg = format!("section-{id}");
        if c.has(&msg) {
            c.tr(&msg)
        } else {
            textweaver_app::settings_sections::section(id)
                .map_or(id, |s| s.title)
                .to_owned()
        }
    }

    /// The form's name for section `i`: "Speech settings".
    pub fn form_label(&self, i: usize, c: &Catalog) -> String {
        c.fmt(
            "gui-settings-form",
            &args!["section" => self.section_title(i, c)],
        )
    }

    /// The section list's rows as drawn: each section's title alone
    /// ("Speech"). The count is for screen readers ([`Self::section_items`]).
    pub fn section_titles(&self, c: &Catalog) -> Vec<String> {
        (0..self.sections.len())
            .map(|i| self.section_title(i, c))
            .collect()
    }

    /// The section list's accessible names: each title with how many
    /// settings it has ("Speech, 31 settings"), what NVDA and JAWS read;
    /// the screen shows only the title ([`Self::section_titles`]).
    pub fn section_items(&self, c: &Catalog) -> Vec<String> {
        (0..self.sections.len())
            .map(|i| {
                let n = self.settings_in(i).len();
                c.fmt(
                    "gui-settings-section-item",
                    &args!["section" => self.section_title(i, c), "n" => n],
                )
            })
            .collect()
    }

    /// The row the form starts on in section `i`: its first setting that is
    /// not a table. A table (edited in `settings.toml`) says only its size,
    /// so starting on one read "4 entries" and little else (CI's NVDA run).
    pub fn first_plain_row(&self, i: usize) -> usize {
        self.settings_in(i)
            .iter()
            .position(|s| !matches!(s.kind, SettingKind::Table))
            .unwrap_or(0)
    }

    /// Where the setting at `path` is: its section and row, or its row
    /// in All settings when it does not apply now.
    pub fn find(&self, path: &str) -> Option<(usize, usize)> {
        let all = self.sections.iter().position(|s| *s == ALL);
        (0..self.sections.len())
            .filter(|&i| !self.special_section(i))
            .chain(all)
            .find_map(|sec| {
                self.settings_in(sec)
                    .iter()
                    .position(|s| s.path == path)
                    .map(|row| (sec, row))
            })
    }
}

/// Makes `change` to `setting` through the app. Returns what the app says
/// ("Rate, 300 words per minute."), or why it cannot be done.
pub fn apply(app: &mut App, setting: &Setting, change: FormChange) -> Result<String, String> {
    let c = app.catalog();
    let now = app.setting_value(&setting.path).unwrap_or(Value::Null);
    let label = setting.label_in(&c);
    let value = match change {
        FormChange::Step(forward) => setting.stepped(&now, forward).ok_or_else(|| match setting
            .kind
        {
            SettingKind::Table => c.fmt("gui-settings-table", &args!["label" => label.as_str()]),
            _ => c.fmt(
                "gui-settings-press-enter",
                &args!["label" => label.as_str()],
            ),
        })?,
        FormChange::Reset => Value::Null,
        FormChange::Text(t) => setting.parse_in(&c, &t)?,
        // A slider set below its smallest number, where a named first step
        // sits, takes that step.
        FormChange::Number(n) => match &setting.kind {
            SettingKind::Number {
                min,
                first: Some(f),
                ..
            } if n < *min => f.value.clone(),
            _ => setting.parse_in(&c, &n.to_string())?,
        },
    };
    app.set_setting(&setting.path, value)
}

/// What to announce after `said` (from [`apply`]) for `row` as it now is:
/// only what the control does not show itself, such as "Out of range, so
/// the nearest value is used." `None` when the control says it all.
pub fn extra_note(said: &str, row: &FormRow) -> Option<String> {
    let plain = format!("{}, {}.", row.label, row.value_text);
    let rest = said.strip_prefix(plain.as_str()).unwrap_or(said).trim();
    (!rest.is_empty()).then(|| rest.to_owned())
}

// --- The form widget.

/// What the form asks the driver to do.
#[derive(Clone, Debug, PartialEq)]
pub enum FormAction {
    /// Change the setting at `row`.
    Change {
        /// The row.
        row: usize,
        /// The change.
        change: FormChange,
    },
    /// Type a new value for the setting at `row` (a prompt), starting
    /// with `text`.
    Edit {
        /// The row.
        row: usize,
        /// The prompt's first text.
        text: String,
    },
    /// Move to the next (1) or previous (-1) section.
    Section(isize),
    /// Text typed in the form: it adds to the filter (W9b-d).
    Type(String),
    /// Backspace: the filter's last letter goes.
    Backspace,
    /// Escape while a filter is typed: the filter goes, the dialog stays.
    ClearFilter,
    /// F1 on the setting at `row`: its name, value and help, said.
    Help(usize),
}

const ROW_H: f64 = 46.0;
const HELP_H: f64 = 58.0;
const ROW_PAD: f64 = 14.0;
/// Rows shown at most before the form scrolls.
const MAX_ROWS: usize = 9;

/// The settings of one section as a form. See the module documentation.
pub struct SettingsGrid {
    rows: Vec<FormRow>,
    /// The form's name ("Speech settings").
    title: String,
    /// How to use the form (its description).
    help_text: String,
    selected: usize,
    top: usize,
    visible_rows: usize,
    focused: bool,
    palette: Palette,
    node_ids: Vec<NodeId>,
    labels: Vec<Option<Layout<BrushIndex>>>,
    values: Vec<Option<Layout<BrushIndex>>>,
    help: Option<(usize, Layout<BrushIndex>)>,
    width: f64,
    /// A filter is typed: Escape clears it instead of closing.
    filtering: bool,
}

impl SettingsGrid {
    /// A form named `title` ("Speech settings", from
    /// [`SettingsForm::form_label`]) with `rows`.
    pub fn new(title: impl Into<String>, rows: Vec<FormRow>, palette: Palette) -> Self {
        let n = rows.len();
        SettingsGrid {
            rows,
            title: title.into(),
            help_text: String::new(),
            selected: 0,
            top: 0,
            visible_rows: MAX_ROWS,
            focused: false,
            palette,
            node_ids: Vec::new(),
            labels: vec![None; n],
            values: vec![None; n],
            help: None,
            width: 0.0,
            filtering: false,
        }
    }

    /// Escape clears the typed filter (`true`) or closes the dialog.
    pub fn with_filtering(mut self, on: bool) -> Self {
        self.filtering = on;
        self
    }

    /// Whether a filter is typed (see [`Self::with_filtering`]).
    pub fn set_filtering(this: &mut WidgetMut<'_, Self>, on: bool) {
        this.widget.filtering = on;
    }

    /// How to use the form, said as its description (`gui-settings-form-help`).
    pub fn with_help_text(mut self, text: impl Into<String>) -> Self {
        self.help_text = text.into();
        self
    }

    /// Starts on row `i`.
    pub fn with_selected(mut self, i: usize) -> Self {
        self.set_selected(i);
        self
    }

    /// The focused row.
    pub fn selected(&self) -> usize {
        self.selected
    }

    /// The rows shown.
    pub fn rows(&self) -> &[FormRow] {
        &self.rows
    }

    /// Shows new values for the same settings (after a change), keeping
    /// the focus; only the rows whose value changed are laid out again.
    pub fn update_rows(this: &mut WidgetMut<'_, Self>, rows: Vec<FormRow>) {
        let w = &mut *this.widget;
        if rows.len() != w.rows.len() {
            w.labels = vec![None; rows.len()];
            w.values = vec![None; rows.len()];
        } else {
            for (i, (old, new)) in w.rows.iter().zip(&rows).enumerate() {
                if old.value_text != new.value_text {
                    w.values[i] = None;
                }
                if old.label != new.label {
                    w.labels[i] = None;
                }
            }
        }
        w.rows = rows;
        let selected = w.selected;
        w.set_selected(selected);
        this.ctx.request_layout();
        this.ctx.request_render();
        this.ctx.request_accessibility_update();
    }

    /// Shows another section's rows, focused on `selected`.
    pub fn set_section(
        this: &mut WidgetMut<'_, Self>,
        title: impl Into<String>,
        rows: Vec<FormRow>,
        selected: usize,
    ) {
        let w = &mut *this.widget;
        w.title = title.into();
        w.labels = vec![None; rows.len()];
        w.values = vec![None; rows.len()];
        w.help = None;
        w.rows = rows;
        w.top = 0;
        w.set_selected(selected);
        this.ctx.request_layout();
        this.ctx.request_render();
        this.ctx.request_accessibility_update();
    }

    fn set_selected(&mut self, i: usize) {
        if self.rows.is_empty() {
            self.selected = 0;
            return;
        }
        self.selected = i.min(self.rows.len() - 1);
        let visible = self.visible_rows.max(1);
        if self.selected < self.top {
            self.top = self.selected;
        } else if self.selected >= self.top + visible {
            self.top = self.selected + 1 - visible;
        }
    }

    /// True when the next layout pass has text to build: a row scrolled
    /// into view with no text layout yet, or the help of a newly selected
    /// setting. Text is laid out in `layout`, not in `paint`, so without
    /// one the rows are drawn blank and the help stays the old setting's.
    fn needs_text(&self) -> bool {
        let last = (self.top + self.visible_rows + 1).min(self.rows.len());
        let rows = (self.top..last).any(|i| {
            self.labels.get(i).is_some_and(Option::is_none)
                || self.values.get(i).is_some_and(Option::is_none)
        });
        let help =
            !self.rows.is_empty() && self.help.as_ref().is_none_or(|(r, _)| *r != self.selected);
        rows || help
    }

    /// The step a click at `x` (in the form's own coordinates) on `row`
    /// makes when it lands on one of the row's chevrons, as they are
    /// painted: back for the left one, forward for the right one. `None`
    /// for other clicks and for rows without chevrons.
    pub fn chevron_step(&self, row: usize, x: f64) -> Option<bool> {
        let r = self.rows.get(row)?;
        if !matches!(r.kind, RowKind::Number { .. } | RowKind::Choice) {
            return None;
        }
        let w = f64::from(self.values.get(row)?.as_ref()?.width());
        let right = self.width - ROW_PAD;
        let left_chevron = right - ARROW_INSET - w - CHEVRON_GAP;
        let right_chevron = right - RIGHT_CHEVRON;
        if (x - right_chevron).abs() <= CHEVRON_HIT {
            Some(true)
        } else if (x - left_chevron).abs() <= CHEVRON_HIT {
            Some(false)
        } else {
            None
        }
    }

    /// Enter (or a click) on `row`: a switch or choice steps; a number or
    /// text is typed.
    fn activate(&self, row: usize) -> Option<FormAction> {
        let r = self.rows.get(row)?;
        Some(match r.kind {
            // A color: a name or `#rrggbb`, typed.
            RowKind::Choice if r.typed_choice => FormAction::Edit {
                row,
                text: String::new(),
            },
            RowKind::Toggle(_) | RowKind::Choice => FormAction::Change {
                row,
                change: FormChange::Step(true),
            },
            RowKind::Number {
                value,
                step,
                min,
                first,
                ..
            } => FormAction::Edit {
                row,
                text: number_edit_text(value, step, min, first),
            },
            RowKind::Text | RowKind::Table => FormAction::Edit {
                row,
                text: String::new(),
            },
        })
    }

    fn row_of_node(&self, node: NodeId) -> Option<usize> {
        self.node_ids
            .iter()
            .position(|id| *id == node)
            .filter(|&i| i < self.rows.len())
    }

    fn text_layout(
        ctx: &mut LayoutCtx<'_>,
        text: &str,
        size: f32,
        bold: bool,
        width: Option<f32>,
    ) -> Layout<BrushIndex> {
        let (fcx, lcx) = ctx.text_contexts();
        let mut b = lcx.ranged_builder(fcx, text, 1.0, true);
        b.push_default(StyleProperty::FontFamily(FontFamily::Source(
            crate::fonts::DEFAULT_STACK.into(),
        )));
        b.push_default(StyleProperty::FontSize(theme::ui_size(size)));
        b.push_default(StyleProperty::LineHeight(LineHeight::FontSizeRelative(1.3)));
        b.push_default(StyleProperty::Brush(BrushIndex(0)));
        if bold {
            b.push_default(StyleProperty::FontWeight(FontWeight::SEMI_BOLD));
        }
        let mut l = b.build(text);
        l.break_all_lines(width);
        l
    }
}

/// What a screen reader says for a table's row, which AccessKit names by
/// its value: the setting's name, then the value ("Speed presets, 4
/// entries").
pub fn table_name(label: &str, value: &str) -> String {
    if value.is_empty() {
        label.to_owned()
    } else {
        format!("{label}, {value}")
    }
}

/// A number as typed: no trailing zeros, whole for whole steps.
fn number_text(value: f64, step: f64) -> String {
    if step.fract() == 0.0 && value.fract() == 0.0 {
        format!("{}", value as i64)
    } else {
        let s = format!("{value:.3}");
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    }
}

/// What a number row's prompt starts with: the number, or nothing at the
/// named first step (an empty entry keeps it).
fn number_edit_text(value: f64, step: f64, min: f64, first: bool) -> String {
    if first && value < min {
        String::new()
    } else {
        number_text(value, step)
    }
}

impl Widget for SettingsGrid {
    type Action = FormAction;

    fn accepts_focus(&self) -> bool {
        true
    }

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        if let Update::FocusChanged(f) = event {
            self.focused = *f;
            ctx.request_render();
        }
    }

    fn on_text_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &TextEvent,
    ) {
        let TextEvent::Keyboard(k) = event else {
            return;
        };
        if k.state != KeyState::Down || k.modifiers.alt() || k.modifiers.meta() {
            return;
        }
        if k.modifiers.ctrl() {
            let delta = match &k.key {
                Key::Named(NamedKey::PageDown) => 1,
                Key::Named(NamedKey::PageUp) => -1,
                Key::Named(NamedKey::Tab) if k.modifiers.shift() => -1,
                Key::Named(NamedKey::Tab) => 1,
                _ => return,
            };
            ctx.submit_action::<FormAction>(FormAction::Section(delta));
            ctx.set_handled();
            return;
        }
        // Typing filters, as on the terminal's settings screen (W9b-d);
        // F1 says the focused setting's help.
        let filter_action = match &k.key {
            Key::Named(NamedKey::F1) if !self.rows.is_empty() => {
                Some(FormAction::Help(self.selected))
            }
            Key::Named(NamedKey::Backspace) => Some(FormAction::Backspace),
            Key::Named(NamedKey::Escape) if self.filtering => Some(FormAction::ClearFilter),
            Key::Character(s) if s != " " && s.chars().all(|c| !c.is_control()) => {
                Some(FormAction::Type(s.to_string()))
            }
            _ => None,
        };
        if let Some(a) = filter_action {
            ctx.submit_action::<FormAction>(a);
            ctx.set_handled();
            return;
        }
        let n = self.rows.len();
        if n == 0 {
            return;
        }
        let page = self.visible_rows.max(2) - 1;
        let row = self.selected;
        let kind = self.rows[row].kind.clone();
        let steps = !matches!(kind, RowKind::Text | RowKind::Table);
        let action = match &k.key {
            Key::Named(NamedKey::ArrowDown) => {
                self.set_selected((row + 1).min(n - 1));
                None
            }
            Key::Named(NamedKey::ArrowUp) => {
                self.set_selected(row.saturating_sub(1));
                None
            }
            Key::Named(NamedKey::Home) => {
                self.set_selected(0);
                None
            }
            Key::Named(NamedKey::End) => {
                self.set_selected(n - 1);
                None
            }
            Key::Named(NamedKey::PageDown) => {
                self.set_selected((row + page).min(n - 1));
                None
            }
            Key::Named(NamedKey::PageUp) => {
                self.set_selected(row.saturating_sub(page));
                None
            }
            Key::Named(NamedKey::ArrowRight) if steps => Some(FormAction::Change {
                row,
                change: FormChange::Step(true),
            }),
            Key::Named(NamedKey::ArrowLeft) if steps => Some(FormAction::Change {
                row,
                change: FormChange::Step(false),
            }),
            Key::Named(NamedKey::Delete) => Some(FormAction::Change {
                row,
                change: FormChange::Reset,
            }),
            Key::Named(NamedKey::Enter) => self.activate(row),
            Key::Named(NamedKey::F2) => match kind {
                RowKind::Number {
                    value,
                    step,
                    min,
                    first,
                    ..
                } => Some(FormAction::Edit {
                    row,
                    text: number_edit_text(value, step, min, first),
                }),
                _ => Some(FormAction::Edit {
                    row,
                    text: String::new(),
                }),
            },
            Key::Character(s) if s == " " => match kind {
                RowKind::Toggle(_) | RowKind::Choice => Some(FormAction::Change {
                    row,
                    change: FormChange::Step(true),
                }),
                _ => None,
            },
            _ => return,
        };
        if let Some(a) = action {
            ctx.submit_action::<FormAction>(a);
        }
        if self.needs_text() {
            ctx.request_layout();
        }
        ctx.request_render();
        ctx.request_accessibility_update();
        ctx.set_handled();
    }

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        match event {
            PointerEvent::Down(PointerButtonEvent { state, .. }) => {
                ctx.request_focus();
                let local = ctx.local_position(state.position);
                let row = self.top + (local.y / ROW_H).max(0.0) as usize;
                if row < self.rows.len() && local.y < self.visible_rows as f64 * ROW_H {
                    let again = row == self.selected;
                    self.set_selected(row);
                    // A click on a chevron steps the value the way it
                    // points (GUI audit QW8); a click on the value, or a
                    // second click on the row, changes it.
                    if let Some(forward) = self.chevron_step(row, local.x) {
                        ctx.submit_action::<FormAction>(FormAction::Change {
                            row,
                            change: FormChange::Step(forward),
                        });
                    } else if (again || local.x > self.width * 0.55)
                        && let Some(a) = self.activate(row)
                    {
                        ctx.submit_action::<FormAction>(a);
                    }
                    if self.needs_text() {
                        ctx.request_layout();
                    }
                    ctx.request_render();
                    ctx.request_accessibility_update();
                }
                ctx.set_handled();
            }
            PointerEvent::Scroll(PointerScrollEvent { delta, .. }) => {
                let scale = ctx.scale_factor();
                let px = delta.to_pixel_delta(
                    PhysicalPosition::new(ROW_H * scale, ROW_H * scale),
                    PhysicalPosition::new(ROW_H * 6.0 * scale, ROW_H * 6.0 * scale),
                );
                let LogicalPosition { y, .. } = px.to_logical::<f64>(scale);
                let rows = (-y / ROW_H).round() as isize;
                let max_top = self.rows.len().saturating_sub(self.visible_rows);
                self.top = (self.top as isize + rows).clamp(0, max_top as isize) as usize;
                if self.needs_text() {
                    ctx.request_layout();
                }
                ctx.request_render();
                ctx.request_accessibility_update();
                ctx.set_handled();
            }
            _ => {}
        }
    }

    fn on_access_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &AccessEvent,
    ) {
        // Actions on a setting's node arrive with the node named (the
        // vendored Masonry's patch); actions on the form act on the
        // focused setting.
        let row = match event.node {
            Some(node) => match self.row_of_node(node) {
                Some(r) => r,
                None => return,
            },
            None => self.selected,
        };
        if row >= self.rows.len() {
            return;
        }
        let action = match (event.action, &event.data) {
            (Action::Focus, _) => {
                self.set_selected(row);
                None
            }
            (Action::Click, _) => {
                self.set_selected(row);
                self.activate(row)
            }
            (Action::Increment, _) => Some(FormAction::Change {
                row,
                change: FormChange::Step(true),
            }),
            (Action::Decrement, _) => Some(FormAction::Change {
                row,
                change: FormChange::Step(false),
            }),
            (Action::SetValue, Some(ActionData::NumericValue(v))) => Some(FormAction::Change {
                row,
                change: FormChange::Number(*v),
            }),
            (Action::SetValue, Some(ActionData::Value(v))) => Some(FormAction::Change {
                row,
                change: FormChange::Text(v.to_string()),
            }),
            (Action::ScrollIntoView, _) => {
                self.set_selected(row);
                None
            }
            _ => return,
        };
        if let Some(a) = action {
            ctx.submit_action::<FormAction>(a);
        }
        if self.needs_text() {
            ctx.request_layout();
        }
        ctx.request_render();
        ctx.request_accessibility_update();
        ctx.set_handled();
    }

    fn measure(
        &mut self,
        _ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        len_req: LenReq,
        _cross: Option<Length>,
    ) -> Length {
        match axis {
            Axis::Horizontal => match len_req {
                LenReq::FitContent(space) => space,
                _ => Length::px(560.0),
            },
            Axis::Vertical => {
                let rows = self.rows.len().clamp(4, MAX_ROWS) as f64;
                Length::px(rows * ROW_H + HELP_H)
            }
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        self.visible_rows = (((size.height - HELP_H) / ROW_H).floor() as usize).max(1);
        if (size.width - self.width).abs() > 0.5 {
            self.width = size.width;
            self.labels.iter_mut().for_each(|l| *l = None);
            self.values.iter_mut().for_each(|l| *l = None);
            self.help = None;
        }
        let selected = self.selected;
        self.set_selected(selected);
        let last = (self.top + self.visible_rows + 1).min(self.rows.len());
        for i in self.top..last {
            if self.labels[i].is_none() {
                let l =
                    Self::text_layout(ctx, &self.rows[i].label, theme::UI_TEXT + 1.0, true, None);
                self.labels[i] = Some(l);
            }
            if self.values[i].is_none() {
                // A switch's value too ("on", "off"), in words beside it,
                // so its state never rests on the switch's color and
                // knob alone (GUI audit QW8).
                let text = self.rows[i].value_text.clone();
                let max = (size.width * 0.42) as f32;
                let l = Self::text_layout(ctx, &text, theme::UI_TEXT + 1.0, false, Some(max));
                self.values[i] = Some(l);
            }
        }
        let help_row = self.selected;
        if self.help.as_ref().is_none_or(|(r, _)| *r != help_row)
            && let Some(r) = self.rows.get(help_row)
        {
            let w = (size.width - 2.0 * ROW_PAD).max(40.0) as f32;
            let l = Self::text_layout(ctx, &r.help, theme::UI_TEXT, false, Some(w));
            self.help = Some((help_row, l));
        }
        ctx.set_clip_path(size.to_rect());
    }

    fn paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let p = &self.palette;
        let size = ctx.content_box().size();
        let last = (self.top + self.visible_rows).min(self.rows.len());
        let rows_h = self.visible_rows as f64 * ROW_H;
        for i in self.top..last {
            let y = (i - self.top) as f64 * ROW_H;
            let row = Rect::new(0.0, y + 2.0, size.width, y + ROW_H - 2.0);
            let selected = i == self.selected;
            if selected {
                painter
                    .fill(
                        RoundedRect::from_rect(row, theme::RADIUS),
                        theme::color(p.raised),
                    )
                    .draw();
                // The focus ring, or (unfocused) a hairline, so the row stays
                // visible where the raised colour is the page's (high
                // contrast).
                if self.focused {
                    // The double ring (design system D).
                    theme::paint_ring_inside(painter, row, theme::RADIUS, p);
                } else {
                    painter
                        .stroke(
                            RoundedRect::from_rect(row.inset(-1.0), theme::RADIUS),
                            &Stroke::new(1.0),
                            theme::color(p.border),
                        )
                        .draw();
                }
            } else if i + 1 < last {
                // A hairline between settings.
                let line_y = y + ROW_H - 0.5;
                painter
                    .stroke(
                        masonry::kurbo::Line::new(
                            (ROW_PAD, line_y),
                            (size.width - ROW_PAD, line_y),
                        ),
                        &Stroke::new(1.0),
                        theme::with_alpha(p.border, 0.6),
                    )
                    .draw();
            }
            let mid = y + ROW_H / 2.0;
            if let Some(l) = &self.labels[i] {
                let ty = mid - f64::from(l.height()) / 2.0;
                render_text(
                    painter,
                    Affine::translate(Vec2::new(ROW_PAD, ty)),
                    l,
                    &[theme::color(p.text).into()],
                    true,
                );
            }
            let right = size.width - ROW_PAD;
            match &self.rows[i].kind {
                RowKind::Toggle(on) => {
                    paint_switch(painter, p, Point::new(right, mid), *on);
                    if let Some(l) = &self.values[i] {
                        let x = right - SWITCH_W - 10.0 - f64::from(l.width());
                        let ty = mid - f64::from(l.height()) / 2.0;
                        render_text(
                            painter,
                            Affine::translate(Vec2::new(x, ty)),
                            l,
                            &[theme::color(p.text).into()],
                            true,
                        );
                    }
                }
                kind => {
                    let arrows = matches!(kind, RowKind::Number { .. } | RowKind::Choice);
                    let inset = match kind {
                        _ if arrows => ARROW_INSET,
                        RowKind::Text => 10.0,
                        _ => 0.0,
                    };
                    if let Some(l) = &self.values[i] {
                        let w = f64::from(l.width());
                        let x = right - inset - w;
                        let ty = mid - f64::from(l.height()) / 2.0;
                        if matches!(kind, RowKind::Text) {
                            // An edit field's box around the value.
                            let field = Rect::new(
                                (x - 12.0).min(right - 120.0),
                                mid - 15.0,
                                right,
                                mid + 15.0,
                            );
                            painter
                                .fill(
                                    RoundedRect::from_rect(field, theme::RADIUS),
                                    theme::color(p.background),
                                )
                                .draw();
                            painter
                                .stroke(
                                    RoundedRect::from_rect(field, theme::RADIUS),
                                    &Stroke::new(1.0),
                                    theme::color(p.border),
                                )
                                .draw();
                        }
                        let fg = if matches!(kind, RowKind::Table) {
                            p.dim_text
                        } else {
                            p.text
                        };
                        render_text(
                            painter,
                            Affine::translate(Vec2::new(x, ty)),
                            l,
                            &[theme::color(fg).into()],
                            true,
                        );
                        if arrows {
                            paint_chevron(painter, p, Point::new(x - CHEVRON_GAP, mid), false);
                            paint_chevron(painter, p, Point::new(right - RIGHT_CHEVRON, mid), true);
                        }
                        if let Some(rgb) = self.rows[i].swatch {
                            // A sample of the color, outlined in the text
                            // color so a light or dark one stays visible;
                            // the value beside it says the color and its
                            // contrast in words.
                            let sample = Rect::new(x - 50.0, mid - 11.0, x - 28.0, mid + 11.0);
                            painter
                                .fill(RoundedRect::from_rect(sample, 3.0), theme::color(rgb))
                                .draw();
                            painter
                                .stroke(
                                    RoundedRect::from_rect(sample, 3.0),
                                    &Stroke::new(1.5),
                                    theme::color(p.text),
                                )
                                .draw();
                        }
                    }
                }
            }
        }
        // The focused setting's help, under the form.
        if let Some((_, l)) = &self.help {
            let y = rows_h + 8.0;
            painter
                .stroke(
                    masonry::kurbo::Line::new((0.0, rows_h + 2.0), (size.width, rows_h + 2.0)),
                    &Stroke::new(1.0),
                    theme::color(p.border),
                )
                .draw();
            render_text(
                painter,
                Affine::translate(Vec2::new(ROW_PAD, y)),
                l,
                &[theme::color(p.dim_text).into()],
                true,
            );
        }
        // A scroll hint when there is more above or below.
        if self.rows.len() > self.visible_rows {
            let track = Rect::new(size.width - 3.0, 4.0, size.width - 1.0, rows_h - 4.0);
            let n = self.rows.len() as f64;
            let h = track.height() * (self.visible_rows as f64 / n);
            let top = track.y0 + track.height() * (self.top as f64 / n);
            painter
                .fill(
                    RoundedRect::new(track.x0, top, track.x1, top + h, 1.0),
                    theme::with_alpha(p.dim_text, 0.6),
                )
                .draw();
        }
    }

    fn accessibility_role(&self) -> Role {
        Role::Group
    }

    fn accessibility(
        &mut self,
        ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        node.set_label(self.title.as_str());
        if !self.help_text.is_empty() {
            node.set_description(self.help_text.as_str());
        }
        node.add_action(Action::Increment);
        node.add_action(Action::Decrement);
        // As in the dialogs' lists: the form clips its painting, but it
        // must not tell AccessKit it clips its rows, or the rows below the
        // fold are left out of the tree until they scroll into view.
        node.clear_clips_children();
        while self.node_ids.len() < self.rows.len() {
            self.node_ids.push(AccessCtx::next_node_id());
        }
        let n = self.rows.len();
        for (i, r) in self.rows.iter().enumerate() {
            let mut o = match &r.kind {
                RowKind::Toggle(on) => {
                    let mut o = Node::new(Role::CheckBox);
                    o.set_toggled(if *on { Toggled::True } else { Toggled::False });
                    o.add_action(Action::Click);
                    o
                }
                RowKind::Number {
                    value,
                    min,
                    max,
                    step,
                    first,
                } => {
                    let mut o = Node::new(Role::Slider);
                    o.set_numeric_value(*value);
                    // A named first step is one step below the smallest
                    // number, inside the slider's range; the value text
                    // below names it ("same as character speed").
                    o.set_min_numeric_value(if *first { min - step } else { *min });
                    o.set_max_numeric_value(*max);
                    o.set_numeric_value_step(*step);
                    o.set_value(r.value_text.as_str());
                    o.add_action(Action::Increment);
                    o.add_action(Action::Decrement);
                    o.add_action(Action::SetValue);
                    o
                }
                RowKind::Choice => {
                    let mut o = Node::new(Role::ComboBox);
                    o.set_value(r.value_text.as_str());
                    o.add_action(Action::Click);
                    o.add_action(Action::Increment);
                    o.add_action(Action::Decrement);
                    o
                }
                RowKind::Text => {
                    let mut o = Node::new(Role::TextInput);
                    o.set_value(r.value_text.as_str());
                    o.add_action(Action::Click);
                    o.add_action(Action::SetValue);
                    o
                }
                RowKind::Table => {
                    // A label's name is its value on every platform
                    // (AccessKit's `label_comes_from_value`), so the value
                    // carries the setting's name first: "Speed presets, 4
                    // entries", not "4 entries" alone.
                    let mut o = Node::new(Role::Label);
                    o.set_value(table_name(&r.label, &r.value_text));
                    o.set_read_only();
                    o
                }
            };
            o.set_label(r.label.as_str());
            if !r.help.is_empty() {
                o.set_description(r.help.as_str());
            }
            o.add_action(Action::Focus);
            o.add_action(Action::ScrollIntoView);
            // Zero-based in AccessKit; the size is set on the form.
            o.set_position_in_set(i);
            o.set_selected(i == self.selected);
            let y = (i as f64 - self.top as f64) * ROW_H;
            o.set_bounds(masonry::accesskit::Rect::new(0.0, y, self.width, y + ROW_H));
            ctx.tree_update().nodes.push((self.node_ids[i], o));
        }
        node.set_children(self.node_ids[..n].to_vec());
        node.set_size_of_set(n);
        if let Some(id) = self.node_ids.get(self.selected).filter(|_| n > 0) {
            node.set_active_descendant(*id);
        }
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }
}

/// A switch: a pill, filled with the accent when on, with its knob.
/// A switch's width.
const SWITCH_W: f64 = 42.0;

/// How near a click must land to a chevron, across, to step the value.
const CHEVRON_HIT: f64 = 12.0;
/// The room right of a number's or choice's value, for its right chevron.
const ARROW_INSET: f64 = 22.0;
/// The left chevron's center, left of the value's start.
const CHEVRON_GAP: f64 = 14.0;
/// The right chevron's center, left of the row's right edge.
const RIGHT_CHEVRON: f64 = 7.0;

fn paint_switch(painter: &mut Painter<'_>, p: &Palette, right_mid: Point, on: bool) {
    let (w, h) = (SWITCH_W, 24.0);
    let pill = RoundedRect::new(
        right_mid.x - w,
        right_mid.y - h / 2.0,
        right_mid.x,
        right_mid.y + h / 2.0,
        h / 2.0,
    );
    if on {
        painter.fill(pill, theme::color(p.accent)).draw();
    } else {
        painter.fill(pill, theme::color(p.background)).draw();
        painter
            .stroke(pill, &Stroke::new(1.5), theme::color(p.dim_text))
            .draw();
    }
    let r = h / 2.0 - 4.0;
    let cx = if on {
        right_mid.x - h / 2.0
    } else {
        right_mid.x - w + h / 2.0
    };
    let knob = if on { p.on_accent } else { p.dim_text };
    painter
        .fill(Circle::new((cx, right_mid.y), r), theme::color(knob))
        .draw();
}

/// A small chevron pointing right (or left), centred on `at`.
fn paint_chevron(painter: &mut Painter<'_>, p: &Palette, at: Point, right: bool) {
    let d = if right { 1.0 } else { -1.0 };
    let mut path = BezPath::new();
    path.move_to((at.x - 3.0 * d, at.y - 5.0));
    path.line_to((at.x + 2.0 * d, at.y));
    path.line_to((at.x - 3.0 * d, at.y + 5.0));
    painter
        .stroke(&path, &Stroke::new(1.8), theme::color(p.dim_text))
        .draw();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(label: &str, value_text: &str) -> FormRow {
        FormRow {
            path: "x".into(),
            label: label.into(),
            help: String::new(),
            full_help: String::new(),
            kind: RowKind::Choice,
            value_text: value_text.into(),
            swatch: None,
            typed_choice: false,
        }
    }

    #[test]
    fn only_notes_the_control_cannot_show_are_announced() {
        let r = row("Rate", "300 words per minute");
        assert_eq!(extra_note("Rate, 300 words per minute.", &r), None);
        assert_eq!(
            extra_note(
                "Rate, 300 words per minute. Out of range, so the nearest value is used.",
                &r
            )
            .as_deref(),
            Some("Out of range, so the nearest value is used.")
        );
        // Something else entirely is said whole.
        assert_eq!(
            extra_note("Rate cannot be that.", &r).as_deref(),
            Some("Rate cannot be that.")
        );
    }

    #[test]
    fn numbers_are_typed_without_trailing_zeros() {
        assert_eq!(number_text(300.0, 10.0), "300");
        assert_eq!(number_text(1.5, 0.1), "1.5");
        assert_eq!(number_text(0.3, 0.1), "0.3");
    }
}

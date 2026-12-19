//! The settings schema and the settings screen (Wave 3, Agent W3a).
//!
//! # The schema
//!
//! [`SettingsSchema::generate`] walks the store's settings, as
//! [`settings_to_json`] writes them, so every key in `settings.toml` is in
//! it with its type and default, and joins each key with a label, a help
//! sentence, and its range, step, unit, or choices from [`INFO`]. Tests keep
//! the two in step: a key the store gains without an entry in [`INFO`], or
//! an entry for a key the store lost, fails the build's tests with the key
//! named. The same schema drives:
//!
//! - the terminal reader's settings screen (below);
//! - the GUI's settings dialog (Agent W3b), which builds a labelled
//!   control for each [`SettingKind`];
//! - JSON-RPC's `settings_schema`, `get_setting`, and `set_setting`.
//!
//! Values are JSON ([`serde_json::Value`]), the same shape as
//! `tw settings export`. [`App::set_setting`] checks a value against the
//! store's types and ranges (the store's `validate` clamps it, and says
//! so), puts it into effect at once (the voice, the theme, the keys, the
//! accessibility mode), and saves it through the writer thread.
//!
//! # The settings screen
//!
//! The Settings command (`Shift+F10` in the terminal, `Ctrl+,` in the GUI,
//! or "settings" in the command palette) lists every setting as "Label:
//! value", grouped by section, and filters as you type. Up and Down move;
//! Left and Right change the value (a smaller or larger number, the
//! previous or next choice, on or off); Enter turns a switch on or off,
//! takes the next choice, or asks for a new number or text; Delete puts
//! the default back; Escape closes. Every change is said: "Rate, 300 words
//! per minute."

use serde_json::{Map, Value};
use textweaver_lexicon::args;
use textweaver_lexicon::i18n::Catalog;
use textweaver_speech::pauses::MAX_PAUSE_MS;
use textweaver_store::settings_io::settings_to_json;
use textweaver_store::{
    CW_MAX_KEYING_WPM, CW_MAX_WPM, CW_MIDI_OFF, CW_MIN_WPM, CW_PRACTICE_DELAY_MS,
    CW_PRACTICE_GROUP, CW_PRACTICE_GROUPS, CW_PRACTICE_LISTEN_PAUSE_MS, CW_PRACTICE_SEND_PAUSE_MS,
    CW_PRACTICE_SESSION_MINUTES, CW_PRACTICE_THRESHOLD, CW_TONE_RANGE_HZ, CW_WEIGHT_RANGE,
    CW_WORD_GAP_RANGE, CwSettings, DISPLAY_CELLS_RANGE, PREVIEW_DELAY_RANGE_MS, Settings,
};
// Keying comfort (beta 7, wave 4).
use textweaver_store::{
    CW_CONTACT_FILTER_MS, CW_DAH_RANGE, CW_LETTER_GAP_RANGE, CW_REPEAT_PAUSE_MS, CW_SAME,
    CW_SIDETONE_EDGE_MS,
};
// Tap keying (beta 8).
use textweaver_store::CW_TAP_LETTER_PAUSE_MS;

use crate::app::{App, ListKind};
use crate::command::{Effect, PromptPurpose};
use crate::list_model::ListKey;
use crate::settings_sections::{self as sections, Section, SettingsContext};

/// How a setting is changed, for a dialog or the settings screen.
#[derive(Clone, Debug, PartialEq)]
pub enum SettingKind {
    /// On or off.
    Toggle,
    /// A number from `min` to `max`, changed by `step` (whole numbers when
    /// `step` is whole), with a unit to say after it ("words per minute").
    Number {
        /// Smallest value.
        min: f64,
        /// Largest value.
        max: f64,
        /// How much Left and Right change it.
        step: f64,
        /// The unit, spoken after the value; may be empty.
        unit: &'static str,
        /// A named step before `min`, with a name instead of a number
        /// ("same as character speed"): its stored value and label. Left
        /// from `min` takes it, Right from it takes `min`, and an empty
        /// entry or its name types it. `None` for a plain number.
        first: Option<Choice>,
    },
    /// One of a list of values. With `open`, other values are allowed too
    /// (a theme of your own, an installed font, a folder).
    Choice {
        /// The values offered, in order.
        choices: Vec<Choice>,
        /// Other values may be typed.
        open: bool,
    },
    /// Free text; with `optional`, an empty answer unsets it.
    Text {
        /// Empty means not set.
        optional: bool,
    },
    /// A list of texts (favorite voices, library folders), typed as items
    /// separated by [`Setting::list_separator`]: commas, or semicolons for
    /// folders, whose names may hold commas.
    List,
    /// A table of names and values (pronunciations, abbreviations, speed
    /// presets): shown with its size, edited in `settings.toml`.
    Table,
}

/// One value offered by a [`SettingKind::Choice`].
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    /// The value as stored.
    pub value: Value,
    /// What is shown and said.
    pub label: String,
}

/// One setting: where it is, what it is called, and how it changes.
#[derive(Clone, Debug, PartialEq)]
pub struct Setting {
    /// The key's path in `settings.toml`, such as `speech.rate`.
    pub path: String,
    /// The section title in English, such as "Voice and speech": the
    /// setting's home section ([`crate::settings_sections::SECTIONS`]).
    pub section: &'static str,
    /// The home section's id, such as `voice`; `internal` for a setting
    /// kept by textweaver itself.
    pub section_id: &'static str,
    /// The label, shown and spoken, such as "Rate".
    pub label: &'static str,
    /// One or two sentences of help.
    pub help: &'static str,
    /// How it changes.
    pub kind: SettingKind,
    /// Its default value.
    pub default: Value,
    /// Kept by textweaver itself (a question already asked, a theme picked
    /// by hand): in the schema, but not on the settings screen.
    pub internal: bool,
    /// The frontends it does something in. A setting for one frontend
    /// only is left off the other's settings screen; `settings.toml`,
    /// `tw settings` and JSON-RPC keep every setting.
    pub frontend: Frontend,
}

/// The frontends a setting does something in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Frontend {
    /// The terminal reader and the window.
    #[default]
    Both,
    /// The terminal reader only (wrap width, the cursor's place).
    Terminal,
    /// The window only (its bars, its line length).
    Window,
}

impl Frontend {
    /// True when the setting does something in the window.
    pub fn in_window(self) -> bool {
        self != Frontend::Terminal
    }

    /// True when the setting does something in the terminal reader.
    pub fn in_terminal(self) -> bool {
        self != Frontend::Window
    }

    /// Its name in the JSON schema: "both", "terminal" or "window".
    pub fn name(self) -> &'static str {
        match self {
            Frontend::Both => "both",
            Frontend::Terminal => "terminal",
            Frontend::Window => "window",
        }
    }
}

/// The settings only the terminal reader uses: the window's settings
/// dialog leaves them out (the window's code never reads them).
pub const TERMINAL_ONLY: &[&str] = &[
    "display.wrap_width",
    "display.tab_width",
    "display.scroll_margin",
    "display.hints",
    "keyboard.digit_row",
    "accessibility.cursor",
    "interface.rtl",
];

/// The settings only the window uses: the terminal's settings screen
/// leaves them out.
pub const WINDOW_ONLY: &[&str] = &[
    "display.measure",
    "gui.announce",
    "gui.header",
    "gui.header_buttons",
    "gui.toolbar",
    "gui.auto_hide_menu",
    "gui.focus_mode",
    "gui.speak_messages",
    "gui.sidebar",
    "gui.graphics",
    // The Morse code tree's drawing (beta 7, wave 4): the terminal draws
    // no tree.
    "speech.cw.tree_view",
    "speech.cw.tree_zoom",
    "speech.cw.tree_direction",
];

/// Every setting, section by section, in the order the settings screens
/// list them ([`crate::settings_sections::SECTIONS`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SettingsSchema {
    /// The settings, section by section.
    pub settings: Vec<Setting>,
}

/// Help, label, and kind for one key, from [`INFO`].
#[derive(Clone, Copy, Debug)]
pub struct Info {
    /// The key's path.
    pub path: &'static str,
    /// The label.
    pub label: &'static str,
    /// The help.
    pub help: &'static str,
    kind: InfoKind,
}

#[derive(Clone, Copy, Debug)]
enum InfoKind {
    Toggle,
    Number(f64, f64, f64, &'static str),
    /// A number with a named first step: its stored value and label.
    NumberOr(f64, f64, f64, &'static str, &'static str, &'static str),
    Choice(&'static [(&'static str, &'static str)], bool),
    Text(bool),
    List,
    Table,
    Internal,
}

const fn toggle(path: &'static str, label: &'static str, help: &'static str) -> Info {
    Info {
        path,
        label,
        help,
        kind: InfoKind::Toggle,
    }
}

const fn number(
    path: &'static str,
    label: &'static str,
    help: &'static str,
    range: (f64, f64, f64),
    unit: &'static str,
) -> Info {
    Info {
        path,
        label,
        help,
        kind: InfoKind::Number(range.0, range.1, range.2, unit),
    }
}

/// A [`number`] with a named first step before its smallest value:
/// `first` is the stored value and its English label.
const fn number_or(
    path: &'static str,
    label: &'static str,
    help: &'static str,
    range: (f64, f64, f64),
    unit: &'static str,
    first: (&'static str, &'static str),
) -> Info {
    Info {
        path,
        label,
        help,
        kind: InfoKind::NumberOr(range.0, range.1, range.2, unit, first.0, first.1),
    }
}

const fn choice(
    path: &'static str,
    label: &'static str,
    help: &'static str,
    choices: &'static [(&'static str, &'static str)],
) -> Info {
    Info {
        path,
        label,
        help,
        kind: InfoKind::Choice(choices, false),
    }
}

const fn open_choice(
    path: &'static str,
    label: &'static str,
    help: &'static str,
    choices: &'static [(&'static str, &'static str)],
) -> Info {
    Info {
        path,
        label,
        help,
        kind: InfoKind::Choice(choices, true),
    }
}

const fn text(path: &'static str, label: &'static str, help: &'static str) -> Info {
    Info {
        path,
        label,
        help,
        kind: InfoKind::Text(false),
    }
}

const fn optional(path: &'static str, label: &'static str, help: &'static str) -> Info {
    Info {
        path,
        label,
        help,
        kind: InfoKind::Text(true),
    }
}

const fn list(path: &'static str, label: &'static str, help: &'static str) -> Info {
    Info {
        path,
        label,
        help,
        kind: InfoKind::List,
    }
}

const fn table(path: &'static str, label: &'static str, help: &'static str) -> Info {
    Info {
        path,
        label,
        help,
        kind: InfoKind::Table,
    }
}

const fn internal(path: &'static str, label: &'static str, help: &'static str) -> Info {
    Info {
        path,
        label,
        help,
        kind: InfoKind::Internal,
    }
}

const LEVELS: &[(&str, &str)] = &[("low", "low"), ("normal", "normal"), ("high", "high")];

/// The keys listed for an own Morse key (`speech.cw.keys_dit` and the
/// others); any other key name may be typed.
const CW_KEY_CHOICES: &[(&str, &str)] = &[
    ("none", "None"),
    ("BracketLeft", "Left bracket"),
    ("BracketRight", "Right bracket"),
    ("ControlLeft", "Left Control"),
    ("ControlRight", "Right Control"),
    ("Space", "Space"),
    ("Enter", "Enter"),
    ("KeyZ", "Z"),
    ("KeyX", "X"),
    ("Comma", "Comma"),
    ("Period", "Period"),
    ("Slash", "Slash"),
    ("ArrowLeft", "Left arrow"),
    ("ArrowRight", "Right arrow"),
];
const PERCENT: (f64, f64, f64) = (0.0, 500.0, 10.0);

/// Labels, help, ranges, and choices for every key in `settings.toml`, in
/// the store's order. Help follows the store's own documentation.
pub const INFO: &[Info] = &[
    // [speech]
    open_choice(
        "speech.backend",
        "Speech engine",
        "The speech engine: auto picks the best one available. A change restarts speech.",
        &[
            ("auto", "automatic"),
            ("eci", "Eloquence"),
            ("sapi", "SAPI 5 voices"),
            ("espeak", "eSpeak NG"),
            ("speechd", "Speech Dispatcher"),
            ("nsspeech", "Apple NSSpeech"),
            ("avspeech", "Apple AVSpeech"),
            ("dectalk", "DECtalk"),
            ("omnivox", "Omnivox"),
            ("piper", "Piper"),
            ("cw", "CW (Morse code)"),
            ("null", "silent"),
        ],
    ),
    number(
        "speech.rate",
        "Rate",
        "How fast textweaver speaks.",
        (50.0, 900.0, 20.0),
        "words per minute",
    ),
    number(
        "speech.volume",
        "Volume",
        "How loud textweaver speaks.",
        (0.0, 100.0, 10.0),
        "percent",
    ),
    number(
        "speech.pitch",
        "Pitch",
        "Higher or lower than the voice's own pitch.",
        (-12.0, 12.0, 1.0),
        "semitones",
    ),
    optional(
        "speech.voice",
        "Voice",
        "The voice's id; not set picks one automatically. The Voices command lists them.",
    ),
    optional(
        "speech.prefer_voice",
        "Preferred voice",
        "When no voice is set, the first voice whose name contains this, such as eloquence.",
    ),
    list(
        "speech.favorite_voices",
        "Favorite voices",
        "Voices listed first by the Voices command, by id, separated by commas.",
    ),
    choice(
        "speech.punctuation",
        "Punctuation",
        "How much punctuation is spoken.",
        &[("none", "none"), ("some", "some"), ("all", "all")],
    ),
    toggle(
        "speech.split_caps",
        "Split capitals",
        "Say words joined with capitals, such as TextWeaver, as separate words.",
    ),
    choice(
        "speech.caps",
        "Capitals",
        "How a capital letter is marked when characters are spoken and typed.",
        &[
            ("none", "not marked"),
            ("tone", "a tone"),
            ("pitch", "a higher pitch"),
            ("say_cap", "say cap"),
        ],
    ),
    toggle(
        "speech.auto_play",
        "Read on opening",
        "Start reading when a document opens.",
    ),
    toggle(
        "speech.skip_code",
        "Skip code blocks",
        "Do not speak code blocks.",
    ),
    table(
        "speech.speed_presets",
        "Speed presets",
        "Named rates that F8 cycles through.",
    ),
    table(
        "speech.voices_by_language",
        "Voices by language",
        "The voice for each interface language, by language tag, such as es = the voice's id. A language not listed uses the engine's first voice for it.",
    ),
    number(
        "speech.latency_offset_ms",
        "Highlight delay",
        "How long after an engine reports a word the highlight moves, for engines timed by their audio clock.",
        (0.0, 1000.0, 10.0),
        "milliseconds",
    ),
    number(
        "speech.pause_heading_ms",
        "Pause after headings",
        "Silence after a heading, shorter at faster rates. 0 turns it off.",
        (0.0, MAX_PAUSE_MS as f64, 50.0),
        "milliseconds",
    ),
    number(
        "speech.pause_paragraph_ms",
        "Pause after paragraphs",
        "Silence after a paragraph, shorter at faster rates. 0 turns it off.",
        (0.0, MAX_PAUSE_MS as f64, 50.0),
        "milliseconds",
    ),
    number(
        "speech.pause_list_item_ms",
        "Pause after list items",
        "Silence after a list item, shorter at faster rates. 0 turns it off.",
        (0.0, MAX_PAUSE_MS as f64, 50.0),
        "milliseconds",
    ),
    toggle(
        "speech.markup_pauses",
        "Pauses written as markup",
        "Read pause markup in a document, such as <break time=\"1s\"/>, as a pause. Turn it off for documents that quote such markup.",
    ),
    // Its choices, the system's default and the devices connected now, are
    // filled at run time (App::settings_schema, from crate::device_lists).
    open_choice(
        "speech.output_device",
        "Output device",
        "The sound device speech plays on. The system's default follows the system. A chosen device that is not connected uses the default until it comes back. The keying sidetone follows it too.",
        &[],
    ),
    choice(
        "speech.verbosity",
        "Verbosity",
        "How much textweaver says about what it does.",
        LEVELS,
    ),
    open_choice(
        "speech.eci.dictionaries",
        "Eloquence dictionaries",
        "The community pronunciation dictionaries for Eloquence: on, off, or a folder of your own. Restart speech to use a change.",
        &[("true", "on"), ("false", "off")],
    ),
    optional(
        "speech.eci.library",
        "Eloquence library",
        "The ECI library to load; not set searches the usual places. Restart speech to use a change.",
    ),
    toggle(
        "speech.eci.code_factory",
        "Search Code Factory's Eloquence",
        "Also look for Code Factory's Eloquence for Windows. Its license may not cover other programs. Restart speech to use a change.",
    ),
    toggle(
        "speech.sapi.onecore",
        "OneCore voices",
        "Also list the Windows OneCore voices through SAPI 5. Restart speech to use a change.",
    ),
    choice(
        "speech.apple.backend",
        "Apple speech engine",
        "Which of Apple's speech engines to use on macOS. Restart speech to use a change.",
        &[
            ("auto", "automatic"),
            ("nsspeech", "NSSpeechSynthesizer"),
            ("avspeech", "AVSpeechSynthesizer"),
        ],
    ),
    optional(
        "speech.dectalk.library",
        "DECtalk library",
        "The DECtalk library to load; not set searches the usual places. Restart speech to use a change.",
    ),
    choice(
        "speech.espeak.helper",
        "eSpeak NG helper program",
        "Run eSpeak NG in its own helper program, so an engine crash cannot close textweaver. Automatic uses the helper on Windows when it is installed, and runs eSpeak NG inside textweaver elsewhere. Restart speech to use a change.",
        &[
            ("auto", "automatic"),
            ("always", "always the helper"),
            ("never", "inside textweaver"),
        ],
    ),
    optional(
        "speech.piper.voices",
        "Piper voices folder",
        "The folder of Piper voices; not set uses the piper folder in textweaver's data folder. Restart speech to use a change.",
    ),
    optional(
        "speech.piper.voice",
        "Piper voice",
        "The Piper voice to start with, by id; not set takes the first installed. Restart speech to use a change.",
    ),
    choice(
        "speech.piper.phonemizer",
        "Piper phonemizer",
        "How Piper turns text into sounds. The espeak-ng library when installed, that library, or textweaver's own. Restart speech to use a change.",
        &[
            ("auto", "automatic"),
            ("library", "espeak-ng library"),
            ("rust", "textweaver's own"),
        ],
    ),
    number(
        "speech.cw.wpm",
        "CW character speed",
        "How fast each Morse character is sent, in words per minute. While CW is the engine, the rate keys change it by one, and the effective speed with it.",
        (CW_MIN_WPM as f64, CW_MAX_WPM as f64, 1.0),
        "words per minute",
    ),
    number(
        "speech.cw.effective_wpm",
        "CW effective speed",
        "The overall speed, set by stretching the gaps between characters and words (Farnsworth spacing). At or above the character speed, the spacing is standard.",
        (CW_MIN_WPM as f64, CW_MAX_WPM as f64, 1.0),
        "words per minute",
    ),
    number(
        "speech.cw.tone_hz",
        "CW tone",
        "The pitch of sent Morse code. The pitch keys move it by semitones. The sidetone heard while keying has its own pitch, CW sidetone pitch.",
        (CW_TONE_RANGE_HZ.0 as f64, CW_TONE_RANGE_HZ.1 as f64, 10.0),
        "hertz",
    ),
    number(
        "speech.cw.volume",
        "CW tone level",
        "How loud the Morse tone is, before the speech volume.",
        (0.0, 100.0, 5.0),
        "percent",
    ),
    toggle(
        "speech.cw.prosigns",
        "CW prosigns",
        "Send structure as prosigns: BT after headings and paragraphs, AR at the end. Prosigns written in angle brackets, such as <BT>, are sent too.",
    ),
    toggle(
        "speech.cw.status_line",
        "CW characters on the status line",
        "Show each character on the status line as it is sent, for a Braille display. Nothing extra is said.",
    ),
    toggle(
        "speech.cw.features",
        "Morse code features",
        "Shows Morse code reading, keying and practice.",
    ),
    internal(
        "speech.cw.features_explicit",
        "Morse code features set",
        "Set when you turn Morse code features on or off, or when textweaver turns them on once because your settings show Morse use.",
    ),
    toggle(
        "speech.cw.learning",
        "Morse learning tools",
        "Shows the Morse code learning tools in menus and the palette. They are the practice drills, practice progress and the Morse code tree. Keying with a Morse key does not need this.",
    ),
    internal(
        "speech.cw.learning_explicit",
        "Morse learning tools set",
        "Set when you turn the Morse learning tools on or off. A practice record then no longer turns them on.",
    ),
    number(
        "speech.cw.practice_threshold",
        "CW practice pass mark",
        "The score in a Koch practice round, in percent, that adds the next character. The Koch method uses 90.",
        (
            CW_PRACTICE_THRESHOLD.0 as f64,
            CW_PRACTICE_THRESHOLD.1 as f64,
            5.0,
        ),
        "percent",
    ),
    number(
        "speech.cw.practice_group",
        "CW practice group size",
        "How many characters each practice group has.",
        (CW_PRACTICE_GROUP.0 as f64, CW_PRACTICE_GROUP.1 as f64, 1.0),
        "characters",
    ),
    number(
        "speech.cw.practice_groups",
        "CW practice round length",
        "How many groups a practice round has. After the last, the round's score is said and kept.",
        (
            CW_PRACTICE_GROUPS.0 as f64,
            CW_PRACTICE_GROUPS.1 as f64,
            1.0,
        ),
        "groups",
    ),
    number(
        "speech.cw.practice_delay_ms",
        "CW practice start delay",
        "The quiet before each group is sent. It comes after the time textweaver's own spoken messages are expected to take.",
        (0.0, CW_PRACTICE_DELAY_MS as f64, 250.0),
        "milliseconds",
    ),
    choice(
        "speech.cw.keyer",
        "CW keyer",
        "How a paddle's contacts become dits and dahs when keying Morse code. Iambic A and B send dits and dahs in turn while both paddles are held; B adds one more element when a squeeze is let go. Iambic A sends nothing more after a squeeze is let go, and is the calmer one to learn on. Ultimatic sends the paddle pressed last. Single lever sends the paddle pressed first and ignores the other until it is let go. Bug times the dits and keys the dahs by hand. Straight key keys the tone from any contact. Not used with tap keying.",
        &[
            ("iambic_b", "iambic B"),
            ("iambic_a", "iambic A"),
            ("ultimatic", "ultimatic"),
            ("single_lever", "single lever"),
            ("bug", "bug"),
            ("straight", "straight key"),
        ],
    ),
    number_or(
        "speech.cw.keying_wpm",
        "CW keying speed",
        "The speed of the keyer's dits and dahs when keying Morse code. The decoder expects it at first. Its first step, same as character speed, keys at CW character speed, so you key at the speed you listen at; a number lets you key at one speed and listen at another.",
        (CW_MIN_WPM as f64, CW_MAX_KEYING_WPM as f64, 1.0),
        "words per minute",
        (CW_SAME, "same as character speed"),
    ),
    toggle(
        "speech.cw.keying_speed_from_hand",
        "CW paddle speed follows my straight key",
        "For a station with a straight key and a paddle. The paddles' keying speed moves to the speed measured from your straight key, after 8 of its tones, by 2 words per minute or more, at most once in 5 seconds. A number of its own for CW keying speed is where it starts, and the speed is saved there when keying turns off; same as character speed starts from CW character speed each time. Not used with tap keying.",
    ),
    number(
        "speech.cw.keyer_dah",
        "CW keying dah length",
        "How long a dah is, in dits. 3 is standard. Longer is easier to tell from a dit at low speed. Keying only: it acts in the iambic, ultimatic and single lever keyers, not on a bug's dahs or a straight key, which are made by hand.",
        (CW_DAH_RANGE.0, CW_DAH_RANGE.1, 0.1),
        "dits",
    ),
    number(
        "speech.cw.repeat_pause_ms",
        "CW keying repeat pause",
        "An extra wait before a held paddle repeats, once per hold. Gives time to let go after one dit or dah. 0 is standard keying. It is a learning aid: the pause is heard, inside letters too, and the decoder does not count it. Not used with tap keying.",
        (
            0.0,
            CW_REPEAT_PAUSE_MS.0 as f64,
            CW_REPEAT_PAUSE_MS.1 as f64,
        ),
        "milliseconds",
    ),
    choice(
        "speech.cw.keyer_memory",
        "CW dit and dah memory",
        "Which paddle tapped during the other's sound is remembered and sent next. Without memory, a paddle still held at the end is still sent. A bug uses dit memory only. Not used with tap keying.",
        &[
            ("both", "both"),
            ("dit", "dit only"),
            ("dah", "dah only"),
            ("off", "off"),
        ],
    ),
    number(
        "speech.cw.keyer_weight",
        "CW keyer weighting",
        "How much of a dit and the silence after it is tone. 50 is standard. Higher makes every dit and dah longer and every silence shorter by the same time; lower does the reverse. The speed does not change, and what you key is read the same.",
        (CW_WEIGHT_RANGE.0 as f64, CW_WEIGHT_RANGE.1 as f64, 1.0),
        "percent",
    ),
    number(
        "speech.cw.contact_filter_ms",
        "CW keying contact filter",
        "Ignores a contact's chatter for this many milliseconds after it changes. For keys and switches that send stray dits. 0 is off. It adds no delay to a press, and a single touch shorter than it still sends one element. In effect never more than half a dit at the keying speed. Not used with tap keying.",
        (0.0, CW_CONTACT_FILTER_MS as f64, 1.0),
        "milliseconds",
    ),
    number(
        "speech.cw.letter_gap",
        "CW keying letter gap",
        "How long a silence ends a letter, in units. It goes from 1.5 to 6, and 2 is what the decoder always used. Raise it if your letters break apart. Lower it if they run together. The word gap, from 4, is kept at least one above it.",
        (CW_LETTER_GAP_RANGE.0, CW_LETTER_GAP_RANGE.1, 0.5),
        "units",
    ),
    toggle(
        "speech.cw.auto_space",
        "CW automatic spaces",
        "Type a space after a silence as long as CW keying word gap. Off, a pause never types a space: key the Space code, or press the space bar.",
    ),
    number(
        "speech.cw.word_gap",
        "CW keying word gap",
        "How long a silence types a space when keying Morse code. It is counted in units of the speed the decoder has learned; a dit is one unit. 5 is standard. Raise it if spaces appear where you did not mean them. From 4 to 20, and at least one above CW keying letter gap, which is 1.5 to 6.",
        (CW_WORD_GAP_RANGE.0 as f64, CW_WORD_GAP_RANGE.1 as f64, 1.0),
        "units",
    ),
    choice(
        "speech.cw.decoder_patience",
        "CW keying decoder patience",
        "How the decoder follows your hand. Loose forgives uneven dits and dahs. Steady follows a change of speed sooner. Normal is the decoder as it always was.",
        &[
            ("normal", "normal"),
            ("steady", "steady"),
            ("loose", "loose"),
        ],
    ),
    toggle(
        "speech.cw.swap_paddles",
        "Swap CW paddles",
        "Swap dit and dah, for a paddle used with the other hand. Every kind of key follows it: MIDI, keyboard keys and the left and right mouse buttons.",
    ),
    toggle(
        "speech.cw.sidetone",
        "CW sidetone",
        "Play a tone while the key is down when keying Morse code. Its pitch is CW sidetone pitch.",
    ),
    number(
        "speech.cw.sidetone_hz",
        "CW sidetone pitch",
        "The pitch of the tone heard while keying Morse code. It is apart from the CW tone of sent Morse, and a change is heard at once, even while keying.",
        (CW_TONE_RANGE_HZ.0 as f64, CW_TONE_RANGE_HZ.1 as f64, 10.0),
        "hertz",
    ),
    toggle(
        "speech.cw.sidetone_low_delay",
        "CW sidetone low delay",
        "Ask the sound device for a smaller buffer for the keying sidetone. The tone then follows the key sooner. Turn it off if the sidetone crackles. Applies the next time keying turns on.",
    ),
    number_or(
        "speech.cw.sidetone_level",
        "CW sidetone level",
        "How loud the tone heard while keying is. Its first step, same as CW tone level, is as loud as Morse code being read; a number sets the sidetone apart, and reading keeps CW tone level. A change is heard at the next tone.",
        (0.0, 100.0, 5.0),
        "percent",
        (CW_SAME, "same as CW tone level"),
    ),
    number(
        "speech.cw.sidetone_edge_ms",
        "CW sidetone edge",
        "How fast each tone rises and falls. Higher is softer and easier on the ear. Lower is crisper. Keying only. A change applies from the next tone, and it is never more than half a dit at the keying speed.",
        (
            CW_SIDETONE_EDGE_MS.0 as f64,
            CW_SIDETONE_EDGE_MS.1 as f64,
            1.0,
        ),
        "milliseconds",
    ),
    toggle(
        "speech.cw.profile_per_input",
        "CW settings remembered per key",
        "Each Morse key keeps its own keyer settings. They are the keyer, keying speed, paddle swap, memories, weighting, dah length, contact filter and repeat pause. The key in use is the MIDI input that is open, else the keyboard keys, else the mouse. Choosing another key brings its settings back.",
    ),
    table(
        "speech.cw.profiles",
        "CW settings saved per key",
        "The keyer settings saved for each Morse key. They are saved while CW settings remembered per key is on. Delete forgets them all; the settings in effect stay as they are.",
    ),
    choice(
        "speech.cw.keys_preset",
        "Keyboard keys for Morse keying",
        "The keyboard keys that act as a Morse key while CW keying is on. With the Control keys, Left Control is the dit and Right Control is the dah. With the bracket keys, the left bracket is the dit and the right bracket is the dah. A screen reader stops speaking each time a Control key is pressed, and textweaver cannot prevent that; to hear speech while keying, choose the bracket keys or keys of your own. In the terminal reader a Control key pressed alone does not arrive, so only the bracket keys or keys of your own key there. A chosen key does nothing else while keying is on: it types nothing and starts no shortcut.",
        &[
            ("control_and_brackets", "Control keys and bracket keys"),
            ("control", "Control keys"),
            ("brackets", "Bracket keys"),
            ("custom", "The keys chosen below"),
            ("off", "No keyboard keys"),
        ],
    ),
    open_choice(
        "speech.cw.keys_dit",
        "Own dit key",
        "The dit key when the keyboard keys are set to the keys chosen below. Give one physical key by its standard name, such as KeyZ, Space, Comma or ControlLeft. The name follows the key's place on a United States keyboard, whatever layout is in use. None gives the dit no key.",
        CW_KEY_CHOICES,
    ),
    open_choice(
        "speech.cw.keys_dah",
        "Own dah key",
        "The dah key when the keyboard keys are set to the keys chosen below. Give one physical key by its standard name, such as KeyZ, Space, Comma or ControlLeft. The name follows the key's place on a United States keyboard, whatever layout is in use. None gives the dah no key.",
        CW_KEY_CHOICES,
    ),
    open_choice(
        "speech.cw.keys_straight",
        "Own straight key",
        "The straight key when the keyboard keys are set to the keys chosen below. Give one physical key by its standard name, such as KeyZ, Space, Comma or ControlLeft. The name follows the key's place on a United States keyboard, whatever layout is in use. None gives the straight key no key. A single switch that sends Space or Enter can be a straight key this way.",
        CW_KEY_CHOICES,
    ),
    // Tap keying (beta 8): what a press of each named key does.
    choice(
        "speech.cw.keys_dit_action",
        "Dit key action",
        "What a press of the keyboard's dit key does while CW keying is on. Hold keys while the key is down, as a paddle does. Tap sends one dit for each press, for keys that send press and release together, as many page turners do; it also keys in a terminal that sends no key releases. The keyer, its memories, the repeat pause and the contact filter do not act on a tapped key. A straight key cannot tap.",
        &[("hold", "hold"), ("tap", "tap")],
    ),
    choice(
        "speech.cw.keys_dah_action",
        "Dah key action",
        "What a press of the keyboard's dah key does while CW keying is on. Hold keys while the key is down, as a paddle does. Tap sends one dah for each press, for keys that send press and release together, as many page turners do; it also keys in a terminal that sends no key releases. The keyer, its memories, the repeat pause and the contact filter do not act on a tapped key. A straight key cannot tap.",
        &[("hold", "hold"), ("tap", "tap")],
    ),
    number(
        "speech.cw.tap_letter_pause_ms",
        "CW tap letter pause",
        "While a key taps, how long a silence ends a letter. Taps cannot be timed like a hand on a paddle, so the decoder waits this long instead; a word gap is longer still. Raise it if letters break apart, lower it if they run together. Not used while no key taps.",
        (
            CW_TAP_LETTER_PAUSE_MS.0 as f64,
            CW_TAP_LETTER_PAUSE_MS.1 as f64,
            CW_TAP_LETTER_PAUSE_MS.2 as f64,
        ),
        "milliseconds",
    ),
    toggle(
        "speech.cw.mouse_keying",
        "Mouse buttons as a Morse key",
        "While CW keying is on, the mouse buttons act as a Morse key. Left is the dit, right is the dah and middle is a straight key. Swap CW paddles swaps left and right. In the textweaver app every click then keys and does nothing else, so turn this off from the keyboard. In the terminal reader, the terminal's own selection with the mouse is off while the buttons key. Keep the pointer over textweaver: a click outside it goes to whatever is there.",
    ),
    // Its other choices, the inputs connected now, are filled at run time
    // (App::settings_schema, from crate::device_lists).
    open_choice(
        "speech.cw.midi_input",
        "CW MIDI input",
        "The MIDI input keying listens to. Automatic uses a known key adapter (CTR2, TinyMIDI, Vail or HaliKey) when one is connected, and every MIDI input otherwise. With an input chosen, only that one keys. Off listens to no MIDI input, so only keys or the mouse key.",
        &[("", "automatic"), ("off", "off")],
    ),
    internal(
        "speech.cw.midi_input_name",
        "CW MIDI input name",
        "The name of the chosen MIDI input, kept to find it again when its identity changes.",
    ),
    number(
        "speech.cw.dit_note",
        "CW dit MIDI note",
        "The MIDI note of the dit contact. 20 for the N6ARA TinyMIDI and the CTR2 MIDI.",
        (0.0, 127.0, 1.0),
        "",
    ),
    number(
        "speech.cw.dah_note",
        "CW dah MIDI note",
        "The MIDI note of the dah contact. 21 for the N6ARA TinyMIDI and the CTR2 MIDI.",
        (0.0, 127.0, 1.0),
        "",
    ),
    number(
        "speech.cw.straight_note",
        "CW straight key MIDI note",
        "The MIDI note of a straight key. 30 for the CTR2 MIDI in extended paddle mode.",
        (0.0, 127.0, 1.0),
        "",
    ),
    number(
        "speech.cw.midi_channel",
        "CW MIDI channel",
        "The MIDI channel keying listens to, 1 to 16, or 0 for any. The CTR2 MIDI always uses channel 1.",
        (0.0, 16.0, 1.0),
        "",
    ),
    choice(
        "speech.cw.typing_in",
        "Where CW keying types",
        "Where Morse code from a key is typed. Everywhere: the document in edit mode, prompts, the find box, the command palette, list filters and practice answers. The document only: the document in edit mode, and practice answers.",
        &[
            ("everywhere", "everywhere"),
            ("document", "the document only"),
        ],
    ),
    toggle(
        "speech.cw.extended_codes",
        "CW codes for editing",
        "Morse codes for Shift, Backspace, Enter, Space, Escape and the command palette. They are textweaver's own, with the signs Shift types. Off, those codes are not Morse characters.",
    ),
    text(
        "speech.cw.code_shift",
        "CW Shift code",
        "The Morse code that makes the next letter a capital or types a paired sign. Write it as dit and dah, or as dots and dashes. Empty turns it off. While Shift waits, a word gap types no space.",
    ),
    text(
        "speech.cw.code_backspace",
        "CW Backspace code",
        "The Morse code that deletes the character before the cursor. Write it as dit and dah, or as dots and dashes. Empty turns it off.",
    ),
    text(
        "speech.cw.code_enter",
        "CW Enter code",
        "The Morse code that acts as the Enter key. Write it as dit and dah, or as dots and dashes. Empty turns it off.",
    ),
    text(
        "speech.cw.code_space",
        "CW Space code",
        "The Morse code that types a space. Write it as dit and dah, or as dots and dashes. Empty turns it off.",
    ),
    text(
        "speech.cw.code_escape",
        "CW Escape code",
        "The Morse code that acts as the Escape key. Write it as dit and dah, or as dots and dashes. Empty turns it off.",
    ),
    text(
        "speech.cw.code_palette",
        "CW palette code",
        "The Morse code that opens the command palette. Write it as dit and dah, or as dots and dashes. Empty turns it off.",
    ),
    text(
        "speech.cw.code_shift_figures",
        "CW Shift figures",
        "What Shift types before a figure, as pairs. Each pair is the character keyed, then the sign typed, with a space between pairs.",
    ),
    text(
        "speech.cw.code_shift_signs",
        "CW Shift signs",
        "What Shift types before a sign, as pairs. Each pair is the character keyed, then the sign typed, with a space between pairs. A letter after Shift is always its capital.",
    ),
    choice(
        "speech.cw.practice_mode",
        "CW practice mode",
        "How you practice: copying, sending, listening or echo. Copying: textweaver sends a group and you type or key what you heard. Sending: textweaver shows a group and you key it. Listening: textweaver sends a group, waits, then says it. Echo: textweaver sends a group and you key it back. Sending and echo need CW keying.",
        &[
            ("copy", "copying"),
            ("send", "sending"),
            ("listen", "listening"),
            ("echo", "echo"),
        ],
    ),
    toggle(
        "speech.cw.practice_weighting",
        "CW practice favors misses",
        "Characters you missed lately come up more often in practice. This applies to Koch and random character groups, up to four times as often as a character you never miss.",
    ),
    number(
        "speech.cw.practice_send_pause_ms",
        "CW practice sending pause",
        "How long the key must be quiet before a sent group is checked. Enter on the keyboard checks it at once.",
        (
            CW_PRACTICE_SEND_PAUSE_MS.0 as f64,
            CW_PRACTICE_SEND_PAUSE_MS.1 as f64,
            250.0,
        ),
        "milliseconds",
    ),
    number(
        "speech.cw.practice_listen_pause_ms",
        "CW practice listening pause",
        "In listening practice, the pause between a group sounded and its spoken answer.",
        (
            CW_PRACTICE_LISTEN_PAUSE_MS.0 as f64,
            CW_PRACTICE_LISTEN_PAUSE_MS.1 as f64,
            100.0,
        ),
        "milliseconds",
    ),
    choice(
        "speech.cw.practice_order",
        "CW practice character order",
        "The order in which Koch practice adds characters. Learn CW Online's order is the default; CW Academy's beginner order and an order of your own are the others.",
        &[
            ("lcwo", "Learn CW Online"),
            ("cwa", "CW Academy"),
            ("custom", "your own"),
        ],
    ),
    text(
        "speech.cw.practice_order_custom",
        "CW practice own order",
        "Your own Koch order: the characters in the order to learn them. It is used when the character order is your own.",
    ),
    number(
        "speech.cw.practice_session_minutes",
        "CW practice session reminder",
        "After this many minutes of practice, a reminder suggests stopping. 0 turns it off. The reminder never stops a round.",
        (0.0, CW_PRACTICE_SESSION_MINUTES as f64, 5.0),
        "minutes",
    ),
    toggle(
        "speech.cw.tree_sound",
        "Sound the code in the code tree",
        "In the Morse code tree, each move sounds the code of the new place. A move may be made by a key, a click or a typed character. Moves made with the Morse key are not sounded again.",
    ),
    choice(
        "speech.cw.tree_view",
        "Code tree view",
        "What the Morse code tree's drawing shows in the app. The whole tree shrinks until every code is in view. Follow my place keeps the zoom and scrolls with the place. End in the tree switches between them.",
        &[("whole", "the whole tree"), ("follow", "follow my place")],
    ),
    number(
        "speech.cw.tree_zoom",
        "Code tree zoom",
        "The size of the Morse code tree's drawing when it follows your place. 100 is the standard size. Page Up and Page Down in the tree change it, and so do the text size keys.",
        (
            textweaver_store::CW_TREE_ZOOM.0 as f64,
            textweaver_store::CW_TREE_ZOOM.1 as f64,
            textweaver_store::CW_TREE_ZOOM_STEP as f64,
        ),
        "percent",
    ),
    choice(
        "speech.cw.tree_direction",
        "Code tree direction",
        "Which way the Morse code tree's drawing runs in the app. Top down is how printed charts draw it. Automatic picks the way that gives the larger circles. The keys are the same either way.",
        &[
            ("auto", "automatic"),
            ("across", "left to right"),
            ("down", "top down"),
        ],
    ),
    toggle(
        "speech.cw.tree_lesson_only",
        "Code tree shows the lesson only",
        "The Morse code tree shows only the characters of your Koch lesson. The Show row in the tree changes this too.",
    ),
    table(
        "speech.voice_params",
        "Rate and pitch per voice",
        "The rate and pitch each voice was last used at. Choosing a voice again brings them back.",
    ),
    // [highlight]
    toggle(
        "highlight.enabled",
        "Highlight spoken text",
        "Highlight the word or sentence being read.",
    ),
    choice(
        "highlight.granularity",
        "Highlight",
        "What the reading highlight covers.",
        &[
            ("word", "the word"),
            ("sentence", "the sentence"),
            ("both", "the word and the sentence"),
        ],
    ),
    number(
        "highlight.lead_words",
        "Highlight lead",
        "Draw the highlight this many words ahead of the word heard (1 is the word heard).",
        (-5.0, 5.0, 1.0),
        "words",
    ),
    number(
        "highlight.speed",
        "Highlight speed",
        "Speed of the timed highlight for engines that report no words, as a multiple. 1 is normal speed.",
        (0.5, 1.5, 0.1),
        "",
    ),
    open_choice(
        "highlight.color",
        "Word highlight color",
        "The color behind the word being read. Choose a name, or type a hex code. Default: the theme's color.",
        crate::colors::COLOR_CHOICES,
    ),
    open_choice(
        "highlight.sentence_color",
        "Sentence highlight color",
        "The color behind the sentence being read. Choose a name, or type a hex code. Default: the theme's color.",
        crate::colors::COLOR_CHOICES,
    ),
    table(
        "highlight.palette",
        "Highlight names",
        "Up to eight names for your highlights, each with a color and a shape. The first five have keys of their own.",
    ),
    // [normalization]
    toggle(
        "normalization.math",
        "Speak math",
        "Speak math notation in words.",
    ),
    choice(
        "normalization.math_verbosity",
        "Math verbosity",
        "How explicit spoken math is: low says a over b, normal and high say more.",
        LEVELS,
    ),
    optional(
        "normalization.asciimath_delimiter",
        "ASCIIMath delimiter",
        "The character around ASCIIMath, usually a backtick; not set reads no ASCIIMath.",
    ),
    toggle(
        "normalization.abbreviations",
        "Expand abbreviations",
        "Say abbreviations in full, such as Doctor for Dr.",
    ),
    table(
        "normalization.abbrev_expansions",
        "Your abbreviations",
        "Abbreviations of your own and what they stand for.",
    ),
    toggle(
        "normalization.numbers",
        "Numbers in words",
        "Say numbers, dates, times, and money in words.",
    ),
    toggle(
        "normalization.use_pronunciations",
        "Use pronunciations",
        "Apply your pronunciation list.",
    ),
    table(
        "normalization.pronunciations",
        "Pronunciations",
        "Words and how to say them.",
    ),
    choice(
        "normalization.table_mode",
        "Tables",
        "How tables are read.",
        &[
            ("structured", "with rows and columns"),
            ("flat", "as text"),
            ("skip", "skipped"),
        ],
    ),
    choice(
        "normalization.footnote_mode",
        "Footnotes",
        "Where footnotes are read.",
        &[
            ("inline", "where they are marked"),
            ("deferred", "at the end"),
            ("skip", "skipped"),
        ],
    ),
    toggle(
        "normalization.community_lexicon.enabled",
        "Community lexicon",
        "Apply the community pronunciation dictionaries for engines other than Eloquence.",
    ),
    optional(
        "normalization.community_lexicon.dir",
        "Community lexicon folder",
        "The folder holding the dictionary files; not set looks beside textweaver.",
    ),
    open_choice(
        "normalization.community_lexicon.language",
        "Community lexicon language",
        "The dictionaries' language.",
        &[("ENU", "US English"), ("DEU", "German")],
    ),
    toggle(
        "normalization.medical_lexicon.enabled",
        "Medical lexicon",
        "Read drug names, clinical terms and dosing abbreviations from a medical pronunciation list.",
    ),
    optional(
        "normalization.medical_lexicon.overlay",
        "Medical lexicon file",
        "Your own medical pronunciations, which win over the built-in ones. Not set reads medical-lexicon.toml in the settings folder.",
    ),
    // [reading]
    toggle(
        "reading.auto_resume",
        "Resume where you left off",
        "Go back to the saved position when a document opens.",
    ),
    number(
        "reading.nav_history_size",
        "Back history",
        "How many places Back remembers.",
        (1.0, 1000.0, 10.0),
        "places",
    ),
    toggle(
        "reading.wrap_navigation",
        "Wrap navigation",
        "Moving past the end of the document goes on from the start.",
    ),
    toggle(
        "reading.cursor_follows_speech",
        "Cursor follows speech",
        "The cursor moves with the word being read.",
    ),
    choice(
        "reading.citations",
        "Citations",
        "Citations in continuous reading: skipped, or said in words.",
        &[("off", "skipped"), ("words", "in words")],
    ),
    toggle(
        "reading.ocr",
        "Recognize scanned pages",
        "Read the text of scanned PDFs and pictures by recognizing it (OCR).",
    ),
    open_choice(
        "reading.ocr_lang",
        "Scanned text language",
        "The language of scanned text, as Tesseract codes such as fra or deu+eng. Empty means the document's own language, else English.",
        &[
            ("", "the document's"),
            ("eng", "English"),
            ("fra", "French"),
            ("deu", "German"),
            ("spa", "Spanish"),
        ],
    ),
    choice(
        "reading.ocr_engine",
        "OCR engine",
        "Which engine recognizes scanned pages. ocrs for English and Tesseract for other languages, or one of them always.",
        &[
            ("auto", "automatic"),
            ("ocrs", "ocrs"),
            ("tesseract", "Tesseract"),
            ("paddle", "PaddleOCR (experimental)"),
        ],
    ),
    choice(
        "reading.math_engine",
        "Math speech",
        "Which engine reads math aloud. textweaver's own, or MathCAT in ClearSpeak or SimpleSpeak, in the document's language. MathCAT needs a version that includes it; otherwise textweaver's own is used.",
        &[
            ("builtin", "textweaver"),
            ("mathcat", "MathCAT ClearSpeak"),
            ("mathcat_simplespeak", "MathCAT SimpleSpeak"),
        ],
    ),
    choice(
        "reading.math_display",
        "Math on screen",
        "How math looks in the reading view. As its source, such as x^2, or as Unicode, such as x with a superscript 2. Speech and edit mode always use the source.",
        &[("source", "source"), ("unicode", "Unicode")],
    ),
    choice(
        "reading.revisions",
        "Tracked changes",
        "How tracked changes in Word, OpenDocument, and RTF files are read. Said in place at high verbosity (automatic), always said, or never said, reading the final text. Applies when a document is opened.",
        &[
            ("auto", "automatic"),
            ("marked", "always say them"),
            ("final", "final text only"),
        ],
    ),
    choice(
        "reading.stop_at",
        "Stop at section end",
        "Where continuous reading stops by itself and says End of section. Never, at the next heading of any level, or at the next chapter: a section break, else a level 1 heading. Reading goes on from the heading with the read key.",
        &[
            ("off", "never"),
            ("heading", "next heading"),
            ("chapter", "next chapter"),
        ],
    ),
    number(
        "reading.stop_after_minutes",
        "Reading timer",
        "Continuous reading stops at a sentence end after this many minutes of reading. It says so. Pausing stops the clock; stopping starts it over. 0 turns the timer off.",
        (0.0, 240.0, 5.0),
        "minutes",
    ),
    toggle(
        "reading.recall_prompts",
        "Recall prompts",
        "At a section end, reading asks you to say what you remember. Reading stops at the next heading for this when Stop at section end is never. Reading goes on with the read key.",
    ),
    choice(
        "reading.book_audio",
        "Book audio",
        "What reads a DAISY talking book that has a recording. Its recorded narration, with the highlight following it and speech reading any text without audio, or speech only. Rate changes do not apply to the recording.",
        &[("auto", "recorded narration"), ("speech", "speech only")],
    ),
    choice(
        "reading.after_end",
        "After a document ends",
        "What follows the end of a document when the reading queue has another. Nothing, the next document named with the read key to read it, or the next document read at once. A document never starts unless you ask.",
        &[
            ("stop", "stop"),
            ("ask", "ask first"),
            ("next", "read the next"),
        ],
    ),
    toggle(
        "reading.read_comments",
        "Read Obsidian comments",
        "Read the comments in Obsidian notes, written between %% marks. Off leaves them out, as Obsidian's reading view does.",
    ),
    // [display]
    open_choice("display.theme", "Theme", "The color theme.", &[]),
    toggle(
        "display.follow_os_theme",
        "Follow the system theme",
        "Use a theme like the system's, light, dark, or high contrast, unless you picked one. Used from the next start.",
    ),
    internal(
        "display.theme_explicit",
        "Theme picked",
        "Set when you pick a theme; it stops following the system.",
    ),
    number(
        "display.wrap_width",
        "Wrap width",
        "Wrap lines at this many columns; 0 uses the whole width.",
        (0.0, 400.0, 10.0),
        "columns",
    ),
    number(
        "display.measure",
        "Line length",
        "How many characters a line holds in the window, from 25 to 90. 0 fills the window. The terminal uses the wrap width.",
        (0.0, 90.0, 1.0),
        "characters",
    ),
    number(
        "display.tab_width",
        "Tab width",
        "Columns a tab takes.",
        (1.0, 16.0, 1.0),
        "columns",
    ),
    toggle(
        "display.show_line_numbers",
        "Line numbers",
        "Show line numbers.",
    ),
    number(
        "display.scroll_margin",
        "Scroll margin",
        "Lines kept in view above and below the cursor.",
        (0.0, 20.0, 1.0),
        "lines",
    ),
    choice(
        "display.hints",
        "Key hints line",
        "Whether the terminal reader shows key hints on its bottom line. Automatic shows them when self-voicing and hides them with a screen reader. F1 and the keyboard shortcuts list always name the keys.",
        &[("auto", "automatic"), ("on", "on"), ("off", "off")],
    ),
    // [editing]
    toggle(
        "editing.autosave_recovery",
        "Recovery snapshots",
        "Keep a copy of unsaved work and offer it after a crash.",
    ),
    number(
        "editing.autosave_interval_secs",
        "Snapshot interval",
        "Seconds between recovery snapshots while there are unsaved changes.",
        (5.0, 3600.0, 5.0),
        "seconds",
    ),
    toggle(
        "editing.echo_characters",
        "Echo characters",
        "Say each character typed.",
    ),
    toggle("editing.echo_words", "Echo words", "Say each word typed."),
    toggle(
        "editing.echo_deletions",
        "Echo deletions",
        "Say what Backspace and Delete remove.",
    ),
    toggle(
        "editing.echo_lines_on_move",
        "Echo lines",
        "Say the line when the cursor moves to another line.",
    ),
    number(
        "editing.undo_steps",
        "Undo steps",
        "Most undo steps kept while editing.",
        (1.0, 100_000.0, 100.0),
        "steps",
    ),
    number(
        "editing.undo_memory_mb",
        "Undo memory",
        "Most memory the undo history may use.",
        (1.0, 4096.0, 16.0),
        "megabytes",
    ),
    // [authoring]
    text(
        "authoring.author",
        "Author",
        "The name textweaver writes on comments, replies, and documents from a template. Empty means textweaver on comments and no author in templates. Never taken from the computer.",
    ),
    toggle(
        "authoring.track_changes",
        "Track changes in Word files",
        "Save edits to a Word file as tracked changes a reviewer can accept. Off saves them as Markdown under a new name.",
    ),
    // [library]
    number(
        "library.recent_limit",
        "Recent files",
        "How many recent files are remembered.",
        (1.0, 500.0, 5.0),
        "files",
    ),
    list(
        "library.folders",
        "Library folders",
        "Folders whose documents the library lists, and whose positions sync between computers. Separate folders with semicolons.",
    ),
    // [keyboard]
    toggle(
        "keyboard.character_keys",
        "Single-key shortcuts",
        "Browse keys such as h and period. Off, dictation and typing never trigger commands.",
    ),
    choice(
        "keyboard.preset",
        "Keys",
        "The default keys: like NVDA's and JAWS's browse mode, or textweaver's earlier keys. Used from the next start.",
        &[("default", "screen reader style"), ("classic", "classic")],
    ),
    choice(
        "keyboard.digit_row",
        "Digit row",
        "How the terminal recognizes the digit keys for heading levels. Auto, or a French AZERTY keyboard. Used from the next start.",
        &[("auto", "automatic"), ("azerty", "AZERTY")],
    ),
    // [accessibility]
    choice(
        "accessibility.mode",
        "Accessibility mode",
        "Self-voicing speaks everything; screen reader leaves speech to your screen reader; hybrid voices reading only.",
        &[
            ("self-voicing", "self-voicing"),
            ("screen-reader", "screen reader"),
            ("hybrid", "hybrid"),
        ],
    ),
    choice(
        "accessibility.say_all",
        "Say all with a screen reader",
        "Continuous reading in screen-reader mode. A sentence at a time on the status line, or textweaver's voice.",
        &[
            ("screen", "on the status line"),
            ("voice", "with textweaver's voice"),
        ],
    ),
    choice(
        "accessibility.quiet_screen",
        "Quiet screen while reading",
        "Keep the screen still while textweaver reads aloud. On by default in hybrid mode.",
        &[("auto", "automatic"), ("true", "on"), ("false", "off")],
    ),
    choice(
        "accessibility.cursor",
        "Cursor",
        "Where the terminal's cursor waits. On what you are working on, or on the status line.",
        &[
            ("follow", "follows focus"),
            ("status", "on the status line"),
        ],
    ),
    choice(
        "accessibility.interface_announcements",
        "Interface announcements",
        "How much textweaver says about itself: dialogs, progress, hints, and routine confirmations. Errors and answers to what you asked are always said. Automatic is minimal with a screen reader, normal when self-voicing.",
        &[
            ("auto", "automatic"),
            ("off", "off"),
            ("minimal", "minimal"),
            ("normal", "normal"),
            ("full", "full"),
        ],
    ),
    internal(
        "accessibility.hybrid_offered",
        "Hybrid mode offered",
        "Set once textweaver has found a screen reader at startup and switched to hybrid mode. It does this only while the mode was never chosen.",
    ),
    // [export]
    choice(
        "export.audio_format",
        "Audio export format",
        "The format Export audio lists first. tw export-audio also uses it for a file name with no extension.",
        &[
            ("flac", "FLAC"),
            ("mp3", "MP3"),
            ("opus", "Opus"),
            ("ogg", "Ogg Vorbis"),
            ("wav", "WAV"),
            ("m4b", "M4B audiobook"),
            ("mp4", "MP4 video with captions"),
        ],
    ),
    choice(
        "export.subtitle_format",
        "Subtitle format",
        "The format of subtitles written without a file name.",
        &[("srt", "SubRip"), ("vtt", "WebVTT"), ("ass", "ASS karaoke")],
    ),
    choice(
        "export.subtitle_karaoke",
        "Subtitle karaoke",
        "How subtitle lines show the word being read. Off, underlined as it is spoken (WebVTT tags), or one cue per word in bold and underline.",
        &[
            ("off", "Off"),
            ("tags", "Underline as spoken"),
            ("lines", "One cue per word"),
        ],
    ),
    toggle(
        "export.subtitle_chapters",
        "Chapters file",
        "Also write a WebVTT chapters file beside the subtitles or the audio.",
    ),
    toggle(
        "export.subtitle_word_level",
        "Word subtitles",
        "One subtitle per word instead of caption lines.",
    ),
    toggle(
        "export.subtitles_with_audio",
        "Subtitles with audio",
        "Always write subtitles beside exported audio.",
    ),
    // [braille]
    choice(
        "braille.math_code",
        "Math braille",
        "The braille code for math in BRF files and while exploring a formula with MathCAT. Nemeth, or UEB mathematics. It needs a version that includes MathCAT; otherwise math is written as its spoken words.",
        &[("nemeth", "Nemeth"), ("ueb", "UEB")],
    ),
    choice(
        "braille.table_format",
        "Braille tables",
        "How BRF files lay out tables. Linear, one row per line with semicolons between entries; listed, each row a heading with each entry on its own line after its column heading; or stairstep, each entry two cells right of the one before, for tables of up to four columns.",
        &[
            ("linear", "linear"),
            ("listed", "listed"),
            ("stairstep", "stairstep"),
        ],
    ),
    choice(
        "braille.brf_code",
        "Braille code of BRF files",
        "The braille code BRF files are read in. UEB is for books made since 2016; EBAE, English Braille American Edition, is for older books. Reading a BRF file as print needs liblouis. Open the file again after a change.",
        &[("ueb", "UEB"), ("ebae", "EBAE")],
    ),
    choice(
        "braille.grade",
        "Braille grade",
        "Uncontracted (grade 1) or contracted (grade 2) braille, in BRF files and the Braille view. Contracted braille needs liblouis; without it, uncontracted braille is used.",
        &[
            ("uncontracted", "uncontracted (grade 1)"),
            ("contracted", "contracted (grade 2)"),
        ],
    ),
    number(
        "braille.display_cells",
        "Braille display cells",
        "How many cells your Braille display has. The Braille view shows this many cells at a time.",
        (
            DISPLAY_CELLS_RANGE.0 as f64,
            DISPLAY_CELLS_RANGE.1 as f64,
            1.0,
        ),
        "cells",
    ),
    toggle(
        "braille.viewer",
        "Braille view",
        "Show the current line or sentence as braille dots at the bottom of the app. Visual only: screen readers are not given its contents.",
    ),
    toggle(
        "braille.viewer_print_line",
        "Braille view print line",
        "Under each braille cell, the print letter or contraction it stands for.",
    ),
    toggle(
        "braille.viewer_cell_outlines",
        "Braille view cell outlines",
        "Draw an outline around each braille cell, so blank cells and spacing show.",
    ),
    // [reading_aids]
    number(
        "reading_aids.rsvp.wpm",
        "RSVP rate",
        "Words per minute of rapid serial visual presentation.",
        // The engine's own limits, which it clamps a saved rate to, so the
        // screen and settings.toml take the same range.
        (
            textweaver_aids::rsvp::MIN_WPM as f64,
            textweaver_aids::rsvp::MAX_WPM as f64,
            20.0,
        ),
        "words per minute",
    ),
    choice(
        "reading_aids.rsvp.pacing",
        "RSVP pacing",
        "What moves the RSVP word on: its own timer, or speech.",
        &[("timer", "its own timer"), ("external", "speech")],
    ),
    number(
        "reading_aids.rsvp.clause_pause",
        "RSVP clause pause",
        "Extra time after a comma, colon, dash, or bracket, in percent of a word's time.",
        PERCENT,
        "percent",
    ),
    number(
        "reading_aids.rsvp.sentence_pause",
        "RSVP sentence pause",
        "Extra time at the end of a sentence, in percent.",
        PERCENT,
        "percent",
    ),
    number(
        "reading_aids.rsvp.paragraph_pause",
        "RSVP paragraph pause",
        "Extra time at the end of a paragraph, in percent.",
        PERCENT,
        "percent",
    ),
    number(
        "reading_aids.rsvp.long_word_len",
        "RSVP long word",
        "Words longer than this many letters get extra time.",
        (1.0, 40.0, 1.0),
        "letters",
    ),
    number(
        "reading_aids.rsvp.long_word_step",
        "RSVP long word step",
        "Extra time per letter beyond a long word's length, in percent.",
        (0.0, 100.0, 5.0),
        "percent",
    ),
    number(
        "reading_aids.rsvp.long_word_max",
        "RSVP long word most",
        "Most extra time a long word gets, in percent.",
        PERCENT,
        "percent",
    ),
    toggle(
        "reading_aids.rsvp.show_previous",
        "RSVP previous word",
        "Show the previous word too.",
    ),
    toggle(
        "reading_aids.rsvp.show_next",
        "RSVP next word",
        "Show the next word too.",
    ),
    choice(
        "reading_aids.rsvp.position",
        "RSVP position",
        "Where the RSVP word appears.",
        &[
            ("top-left", "top left"),
            ("top-center", "top center"),
            ("top-right", "top right"),
            ("center-left", "middle left"),
            ("center", "center"),
            ("center-right", "middle right"),
            ("bottom-left", "bottom left"),
            ("bottom-center", "bottom center"),
            ("bottom-right", "bottom right"),
        ],
    ),
    number(
        "reading_aids.rsvp.font_size_pt",
        "RSVP size",
        "Size of the RSVP word in the app.",
        (8.0, 200.0, 2.0),
        "points",
    ),
    number(
        "reading_aids.rsvp.lead_words",
        "RSVP lead",
        "With speech pacing, show this many words ahead of the word spoken.",
        (-5.0, 5.0, 1.0),
        "words",
    ),
    toggle(
        "reading_aids.bionic",
        "Bionic reading",
        "Draw the start of each word in bold.",
    ),
    number(
        "reading_aids.bionic_options.ratio",
        "Bionic share",
        "How much of each word is bold.",
        (0.1, 0.9, 0.1),
        "",
    ),
    number(
        "reading_aids.bionic_options.min_word_len",
        "Bionic shortest word",
        "Words shorter than this are left alone.",
        (1.0, 20.0, 1.0),
        "letters",
    ),
    toggle(
        "reading_aids.bionic_options.skip_numbers",
        "Bionic skips numbers",
        "Leave words with digits alone.",
    ),
    toggle(
        "reading_aids.bionic_options.skip_urls",
        "Bionic skips addresses",
        "Leave web and email addresses alone.",
    ),
    toggle(
        "reading_aids.bionic_options.skip_code",
        "Bionic skips code",
        "Leave code alone.",
    ),
    number(
        "reading_aids.spacing.line_height",
        "Line height",
        "Line height as a multiple of the font size. 1.5 is the WCAG value.",
        (1.0, 3.0, 0.1),
        "",
    ),
    number(
        "reading_aids.spacing.paragraph_spacing",
        "Paragraph spacing",
        "Space after each paragraph, in multiples of the font size.",
        (0.0, 4.0, 0.25),
        "",
    ),
    number(
        "reading_aids.spacing.letter_spacing",
        "Letter spacing",
        "Extra space between letters, in multiples of the font size.",
        (0.0, 0.5, 0.02),
        "",
    ),
    number(
        "reading_aids.spacing.word_spacing",
        "Word spacing",
        "Extra space between words, in multiples of the font size.",
        (0.0, 1.0, 0.04),
        "",
    ),
    open_choice(
        "reading_aids.font.family",
        "Font",
        "The app's reading font. You can also type the name of any installed font.",
        &[
            ("system-ui", "the system font"),
            ("sans", "sans serif"),
            ("serif", "serif"),
            ("monospace", "monospace"),
            ("atkinson", "Atkinson Hyperlegible"),
            ("opendyslexic", "OpenDyslexic"),
            ("lexend", "Lexend"),
        ],
    ),
    number(
        "reading_aids.font.size_pt",
        "Font size",
        "The window's font size.",
        (6.0, 72.0, 1.0),
        "points",
    ),
    number(
        "reading_aids.font.weight",
        "Font weight",
        "400 is regular, 700 bold.",
        (100.0, 900.0, 100.0),
        "",
    ),
    choice(
        "reading_aids.ruler.mode",
        "Reading ruler",
        "Mark the current line, or a band of lines.",
        &[
            ("off", "off"),
            ("current_line", "current line"),
            ("ruler", "ruler"),
        ],
    ),
    choice(
        "reading_aids.ruler.scope",
        "Ruler covers",
        "A wrapped row, or the whole line.",
        &[("row", "a row"), ("line", "the whole line")],
    ),
    number(
        "reading_aids.ruler.rows_above",
        "Ruler rows above",
        "Rows of the band above the current one.",
        (0.0, 10.0, 1.0),
        "rows",
    ),
    number(
        "reading_aids.ruler.rows_below",
        "Ruler rows below",
        "Rows of the band below the current one.",
        (0.0, 10.0, 1.0),
        "rows",
    ),
    toggle(
        "reading_aids.ruler.mask_outside",
        "Ruler mask",
        "Dim the rows outside the band.",
    ),
    toggle(
        "reading_aids.syllables",
        "Syllables",
        "Draw words split into syllables with a middle dot; speech is unchanged.",
    ),
    toggle(
        "reading_aids.difficult_words",
        "Difficult words",
        "Underline rare words, and name them on word moves at high verbosity.",
    ),
    text(
        "reading_aids.syllable_options.separator",
        "Syllable separator",
        "What is drawn between syllables.",
    ),
    number(
        "reading_aids.syllable_options.left_min",
        "Syllable first break",
        "Fewest letters before the first break.",
        (1.0, 10.0, 1.0),
        "letters",
    ),
    number(
        "reading_aids.syllable_options.right_min",
        "Syllable last break",
        "Fewest letters after the last break.",
        (1.0, 10.0, 1.0),
        "letters",
    ),
    number(
        "reading_aids.syllable_options.min_word_len",
        "Syllable shortest word",
        "Words shorter than this are never split.",
        (1.0, 20.0, 1.0),
        "letters",
    ),
    toggle(
        "reading_aids.syllable_options.skip_urls",
        "Syllables skip addresses",
        "Leave web and email addresses alone.",
    ),
    toggle(
        "reading_aids.syllable_options.skip_code",
        "Syllables skip code",
        "Leave code alone.",
    ),
    toggle(
        "reading_aids.difficult_definitions",
        "Difficult word definitions",
        "With difficult words marked, at high verbosity also say a difficult word's first definition from the dictionary.",
    ),
    // [preview]
    choice(
        "preview.follow",
        "Browser preview follows",
        "When the browser preview reloads itself: never, after each save, or also when typing pauses. With never, press F5 in the browser after a save. It reloads through a small server on this computer only.",
        &[
            ("off", "nothing"),
            ("save", "each save"),
            ("typing", "your typing"),
        ],
    ),
    number(
        "preview.pane_delay_ms",
        "Preview pause",
        "How long typing must pause before a preview that follows your typing is rewritten.",
        (
            PREVIEW_DELAY_RANGE_MS.0 as f64,
            PREVIEW_DELAY_RANGE_MS.1 as f64,
            50.0,
        ),
        "milliseconds",
    ),
    toggle(
        "preview.pane",
        "Preview pane",
        "In edit mode, show the document as it reads beside the editor. F6 moves to it; the cursor stays in the editor.",
    ),
    list(
        "preview.trusted_folders",
        "Trusted preview folders",
        "Folders whose documents keep their raw HTML, scripts included, in the browser preview. Trust only folders of your own writing: a script in a trusted document can read the files beside it. Folders inside a trusted folder are trusted too. Empty trusts none, and every preview is cleaned of scripts and unsafe HTML.",
    ),
    // [lexicon] (Agent W3e)
    optional(
        "lexicon.glossary",
        "Glossary",
        "Your own glossary, looked up before the dictionary: term: definition lines, or star's JSON. Not set uses glossary.txt in the settings folder.",
    ),
    optional(
        "lexicon.data_file",
        "Dictionary file",
        "The define-word dictionary, lexicon-en.twlex. Not set looks beside the program.",
    ),
    // [stats]
    toggle(
        "stats.enabled",
        "Reading statistics",
        "Count the time read aloud, the furthest point, and sessions for each document.",
    ),
    // [summary] (W5s)
    number(
        "summary.sentences",
        "Summary sentences",
        "How many sentences Summarize and tw summarize give, 1 to 50.",
        (1.0, 50.0, 1.0),
        "sentences",
    ),
    // [dictation] (W6d)
    toggle(
        "dictation.speak_while_recording",
        "Speak while dictating",
        "Say dictated words as they come. Off, they are shown on the status line and said at each pause, so the microphone does not hear the voice.",
    ),
    optional(
        "dictation.model_dir",
        "Dictation model folder",
        "A folder holding a Whisper model for dictation. Not set uses the dictation model below, in the data folder.",
    ),
    // W8a-w: the model offered for download.
    open_choice(
        "dictation.model",
        "Dictation model",
        "The Whisper model dictation uses when no folder is set. Download the dictation model, in the Tools menu, gets it.",
        &[
            ("whisper-base.en", "base.en, the default"),
            ("whisper-small.en", "small.en, larger and more accurate"),
        ],
    ),
    // [interface]
    open_choice(
        "interface.language",
        "Interface language",
        "The language of textweaver's own words, changed at once. The voice follows it when the engine has one for it; otherwise the voice stays.",
        &[
            ("en", "English"),
            ("es", "Español"),
            ("fr", "Français"),
            ("de", "Deutsch"),
            ("pt", "Português"),
            ("ar", "العربية"),
        ],
    ),
    choice(
        "interface.rtl",
        "Right-to-left display",
        "Whether the terminal reader reorders right-to-left text for display. Automatic leaves it to terminals that do it themselves. Speech and the screen reader always get the text in reading order.",
        &[("auto", "automatic"), ("on", "on"), ("off", "off")],
    ),
    internal(
        "interface.recent_settings",
        "Recently changed settings",
        "The settings changed last on the settings screen, listed at its top.",
    ),
    // [gui]
    internal(
        "gui.window",
        "Window place and size",
        "Where the window was and how large, kept on this computer and never synced.",
    ),
    internal(
        "gui.last_version",
        "Version last run",
        "The version of the textweaver app last run on this computer, so it says Updated to once after an update. Never synced.",
    ),
    choice(
        "gui.graphics",
        "Graphics",
        "The graphics API the textweaver app draws with, from the next start. Automatic lets the graphics library choose; --graphics on the command line wins for one run.",
        &[
            ("auto", "automatic"),
            ("vulkan", "Vulkan"),
            ("dx12", "Direct3D 12, Windows only"),
            ("metal", "Metal, macOS only"),
            ("gl", "OpenGL"),
        ],
    ),
    choice(
        "gui.announce",
        "Announcements",
        "How the window's messages reach the screen reader, from the next start. A live region, or UI Automation notifications (Windows only).",
        &[
            ("live", "live region"),
            ("uia", "UI Automation notifications"),
        ],
    ),
    toggle(
        "gui.header",
        "Show the header",
        "Show the bar of Open, Font, Settings and Commands above the document. Off, the commands keep their keys and menu items.",
    ),
    toggle(
        "gui.toolbar",
        "Show the toolbar",
        "Show the bar of Play, Stop, the reading buttons and Edit. Off, the commands keep their keys and menu items.",
    ),
    list(
        "gui.header_buttons",
        "Header buttons",
        "The header's buttons, in order, as command ids separated by commas. Customize buttons in the View menu changes them one at a time. Ids this version does not know are kept but not shown.",
    ),
    list(
        "gui.toolbar_buttons",
        "Toolbar buttons",
        "The toolbar's buttons, in order, as command ids separated by commas. The terminal reader's key hints follow them. Customize buttons in the View menu changes them one at a time.",
    ),
    toggle(
        "gui.auto_hide_menu",
        "Hide the menu bar",
        "Windows: hide the window's menu bar until Alt or F10 shows it. It hides again when the menu closes. No effect on Linux, whose menus are the F10 list, or on macOS.",
    ),
    toggle(
        "gui.focus_mode",
        "Focus mode",
        "Hide the bars and the panel when the mouse rests a few seconds. The text then has the whole window. Moving the mouse shows them; keys do not. Screen readers still find every control.",
    ),
    toggle(
        "gui.speak_messages",
        "Speak textweaver's messages",
        "When textweaver reads aloud, also say its messages, typing and cursor moves in its voice, for reading by ear without a screen reader.",
    ),
    choice(
        "gui.sidebar",
        "Panel beside the document",
        "The panel the textweaver app shows beside the document. None, the Contents (the headings), or the Notes. The panel keys change it, and the window remembers the last one.",
        &[
            ("off", "none"),
            ("contents", "Contents"),
            ("notes", "Notes"),
        ],
    ),
    // [colors] (W6u): open choices, a named color or #rrggbb.
    open_choice(
        "colors.ruler",
        "Reading ruler color",
        "The band of the reading ruler and the marked current line. The ruler keeps its underline or bold. Both the terminal reader and the textweaver app use it. Choose a name, or type a hex code. Default: the theme's color.",
        crate::colors::COLOR_CHOICES,
    ),
    open_choice(
        "colors.difficult_words",
        "Difficult words color",
        "The underline of difficult words; they stay underlined and are named at high verbosity. Both the terminal reader and the textweaver app use it. Choose a name, or type a hex code. Default: the theme's color.",
        crate::colors::COLOR_CHOICES,
    ),
    open_choice(
        "colors.syllables",
        "Syllable marks color",
        "The middle dots between syllables. Both the terminal reader and the textweaver app use it. Choose a name, or type a hex code. Default: the theme's color.",
        crate::colors::COLOR_CHOICES,
    ),
    open_choice(
        "colors.misspellings",
        "Misspellings color",
        "The underline of misspelled words, which are also said. Not used yet: the window draws the theme's color. Choose a name, or type a hex code. Default: the theme's color.",
        crate::colors::COLOR_CHOICES,
    ),
    open_choice(
        "colors.lint",
        "Lint marks color",
        "The underline of Markdown lint and grammar problems, which are also said. Not used yet: the window draws the theme's color. Choose a name, or type a hex code. Default: the theme's color.",
        crate::colors::COLOR_CHOICES,
    ),
    open_choice(
        "colors.find_match",
        "Search match color",
        "The band behind search matches; they stay underlined. Choose a name, or type a hex code. Default: the theme's color.",
        crate::colors::COLOR_CHOICES,
    ),
    open_choice(
        "colors.selection",
        "Selection color",
        "The band behind selected text. Choose a name, or type a hex code. Default: the theme's color.",
        crate::colors::COLOR_CHOICES,
    ),
    open_choice(
        "colors.focus",
        "Focus color",
        "The focus outline and the focused item of a list; they stay bold. Choose a name, or type a hex code. Default: the theme's color.",
        crate::colors::COLOR_CHOICES,
    ),
    open_choice(
        "colors.links",
        "Link color",
        "The color of links. Links stay underlined. Choose a name, or type a hex code. Default: the theme's color.",
        crate::colors::COLOR_CHOICES,
    ),
    open_choice(
        "colors.headings",
        "Heading color",
        "The color of headings. Headings stay bold. Choose a name, or type a hex code. Default: the theme's color.",
        crate::colors::COLOR_CHOICES,
    ),
    open_choice(
        "colors.status_bar",
        "Status bar color",
        "The band of the status and title bars. Choose a name, or type a hex code. Default: the theme's color.",
        crate::colors::COLOR_CHOICES,
    ),
    open_choice(
        "colors.notes",
        "Note color",
        "The band behind text with a note; it stays italic and underlined. Choose a name, or type a hex code. Default: the theme's color.",
        crate::colors::COLOR_CHOICES,
    ),
    open_choice(
        "colors.bookmarks",
        "Bookmark color",
        "The band behind a bookmarked word; it stays bold and underlined. Choose a name, or type a hex code. Default: the theme's color.",
        crate::colors::COLOR_CHOICES,
    ),
    // [sync] (ADR-0049)
    toggle(
        "sync.enabled",
        "Sync",
        "Sync notes, highlights, bookmarks, and places with your other computers through the sync folder. Tools, Sync, Set up sync turns it on.",
    ),
    optional(
        "sync.folder",
        "Sync folder",
        "The folder your computers share. One kept in step by Syncthing, a cloud folder, or a USB stick.",
    ),
    text(
        "sync.device_name",
        "Computer name",
        "This computer's name in sync messages, such as laptop or lab. Empty uses Computer 1, Computer 2, and so on.",
    ),
    toggle(
        "sync.places",
        "Sync places",
        "Share where you are in each document, and the reading queue.",
    ),
    toggle("sync.notes", "Sync notes", "Share notes."),
    toggle("sync.highlights", "Sync highlights", "Share highlights."),
    toggle("sync.bookmarks", "Sync bookmarks", "Share bookmarks."),
    toggle(
        "sync.statistics",
        "Sync statistics",
        "Share each computer's reading time and sessions.",
    ),
    toggle(
        "sync.settings",
        "Sync settings",
        "Share the portable settings: rate, punctuation, theme, reading aids, and the like. The voice, the engine, the access mode, the key preset, and paths stay on each computer.",
    ),
    toggle(
        "sync.profiles",
        "Sync profiles",
        "Share your profiles; which one is in use stays on each computer.",
    ),
    toggle(
        "sync.key_overrides",
        "Sync key overrides",
        "Share keymap.toml. A Mac's keys are kept but not used on Windows or Linux, and the reverse.",
    ),
    toggle(
        "sync.words",
        "Sync word list",
        "Share your spelling word list.",
    ),
    toggle(
        "sync.glossary",
        "Sync glossary",
        "Share your glossary's entries and your pronunciations.",
    ),
    toggle(
        "sync.favorite_voices",
        "Sync favorite voices",
        "Share your favorite voices. One this computer does not have is listed as not on this computer.",
    ),
    choice(
        "sync.position_policy",
        "Place to resume",
        "Which place a document opens at when another computer has one too. The newest, the furthest, or ask.",
        &[
            ("newest", "the newest"),
            ("furthest", "the furthest"),
            ("ask", "ask"),
        ],
    ),
    // [components] (W8a-d; source, beta 1)
    text(
        "components.source",
        "Components source",
        "Your own components, used first. A GitHub repository as owner/name, or a folder on this computer. Empty uses none. Never put a password here. A private repository signs in with the GitHub CLI, or asks once for a token kept in the system credential store.",
    ),
    text(
        "components.mirror",
        "Components mirror",
        "Where optional components come from first: an https address or a folder on this computer. Empty uses their public sources. Never put a password here.",
    ),
    internal(
        "components.chooser_shown",
        "Components list shown",
        "The first-run list of optional components was shown.",
    ),
    // [updates] (B1-u1)
    toggle(
        "updates.check",
        "Check for updates",
        "Look for a newer textweaver once a day at start. It reads the public list of releases on GitHub and asks before downloading. Nothing about you is sent. Help, Check for updates checks any time.",
    ),
    internal(
        "updates.asked",
        "Updates question asked",
        "The first-run question about updates was asked.",
    ),
    internal(
        "updates.last_check",
        "Last update check",
        "When the last automatic check for updates ran, in seconds since 1970.",
    ),
    internal(
        "updates.declined",
        "Declined update",
        "The release you said no to; only a newer one is offered.",
    ),
    // [live] (beta 5): live documents. Sources are edited in
    // settings.toml; their passwords are in the credential store.
    optional(
        "live.log_folder",
        "Live log folder",
        "Where closed live logs are saved as JSON. Empty uses logs in the data folder.",
    ),
    toggle(
        "live.announce_new_entries",
        "Announce new live entries",
        "Send each new entry, whole, to the screen reader and Braille display.",
    ),
    toggle(
        "live.speak_new_entries",
        "Speak new live entries",
        "textweaver's own voice reads each new entry. Off by default.",
    ),
    number(
        "live.min_interval_seconds",
        "Live value interval",
        "In the values view, the fewest seconds between announcements of one field.",
        (0.0, 3600.0, 5.0),
        "seconds",
    ),
    number(
        "live.quiet_hint_seconds",
        "Quiet source hint",
        "Seconds without messages before a hint in words. 0 never hints.",
        (0.0, 3600.0, 10.0),
        "seconds",
    ),
    table(
        "live.sources",
        "Live sources",
        "MQTT connections opened as live documents. Edit in settings.toml; passwords stay in the credential store.",
    ),
    // [live.broker] (beta 5, phase 5b): the broker the app starts, and
    // the topics its senders publish on.
    list(
        "live.broker.listen",
        "Broker addresses",
        "Addresses the app's broker listens on, with or without a port. Empty is 127.0.0.1, this computer only.",
    ),
    number(
        "live.broker.port",
        "Broker port",
        "The broker's port for addresses without one. 0 uses 8883 with TLS, 1883 plain.",
        (0.0, 65535.0, 1.0),
        "",
    ),
    toggle(
        "live.broker.plain",
        "Plain broker",
        "The broker without TLS. Only on this computer or over Tailscale.",
    ),
    toggle(
        "live.broker.join_code",
        "Broker join code",
        "A join code each time the broker starts, for readers with no account.",
    ),
    list(
        "live.broker.join_topics",
        "Join code topics",
        "Topic filters a join code may read. # reads everything.",
    ),
    text(
        "live.broker.share_topic",
        "Publish topic",
        "The topic Publish this document live publishes on.",
    ),
    text(
        "live.broker.checkin_topic",
        "Check-in topic",
        "The topic for check-ins when the live source has no plain topic.",
    ),
    // [catalogs] (beta 7): book catalogs and reading position sync.
    // Servers are added with Add a server; their passwords and secret
    // addresses are in the credential store.
    optional(
        "catalogs.folder",
        "Catalog downloads folder",
        "Where books from catalogs are saved, a folder per server. Empty uses catalog-books in the data folder.",
    ),
    list(
        "catalogs.formats",
        "Catalog formats",
        "The formats Download and read takes, first one first. EPUB, DAISY, PDF, HTML and plain text lead by default.",
    ),
    number(
        "catalogs.largest_download",
        "Largest catalog download",
        "Books larger than this are not downloaded. 1024 megabytes is 1 GiB.",
        (1.0, 8192.0, 64.0),
        "megabytes",
    ),
    number(
        "catalogs.check_hours",
        "Hours between new book checks",
        "The fewest hours between two quiet checks of one catalog for new books.",
        (1.0, 168.0, 1.0),
        "hours",
    ),
    text(
        "catalogs.device_name",
        "Position sync device name",
        "The name position sync gives this device, at most 40 characters. Never the computer's own name.",
    ),
    internal(
        "catalogs.device_id",
        "Position sync device id",
        "This computer's random id for position sync, made once.",
    ),
    optional(
        "catalogs.sync_other_books",
        "Position sync for other books",
        "The server, by id, that books not from a catalog sync their place with. Empty is none.",
    ),
    number(
        "catalogs.sync_minutes",
        "Minutes between place sends",
        "While reading, the fewest minutes between two sends of your place.",
        (1.0, 60.0, 1.0),
        "minutes",
    ),
    choice(
        "catalogs.sync_ahead",
        "When another device is further on",
        "What happens when another device's newer place is further on than yours. Ask, always go there, or never go.",
        &[
            ("ask", "ask"),
            ("always", "always go there"),
            ("never", "never go there"),
        ],
    ),
    choice(
        "catalogs.sync_behind",
        "When another device is behind",
        "What happens when another device's newer place is behind yours. Stay quietly, or ask.",
        &[("ignore", "stay quietly"), ("ask", "ask")],
    ),
    table(
        "catalogs.servers",
        "Catalog servers",
        "Saved catalogs and position sync servers. Add them with Add a server; passwords stay in the credential store.",
    ),
];

/// The leaf paths of a settings JSON tree, with their values, in order.
/// `tables` are paths whose objects are values (maps), not sections.
fn leaves(prefix: &str, map: &Map<String, Value>, tables: &[&str], out: &mut Vec<(String, Value)>) {
    for (k, v) in map {
        let path = if prefix.is_empty() {
            k.clone()
        } else {
            format!("{prefix}.{k}")
        };
        match v {
            Value::Object(m) if !tables.contains(&path.as_str()) => leaves(&path, m, tables, out),
            _ => out.push((path, v.clone())),
        }
    }
}

/// The value at `path` in a settings JSON tree.
fn get<'a>(map: &'a Map<String, Value>, path: &str) -> Option<&'a Value> {
    let mut parts = path.split('.');
    let mut v = map.get(parts.next()?)?;
    for p in parts {
        v = v.as_object()?.get(p)?;
    }
    Some(v)
}

/// Sets the value at `path`, creating sections on the way.
fn set(map: &mut Map<String, Value>, path: &str, value: Value) {
    let parts: Vec<&str> = path.split('.').collect();
    let mut m = map;
    for p in &parts[..parts.len() - 1] {
        let entry = m
            .entry((*p).to_owned())
            .or_insert_with(|| Value::Object(Map::new()));
        if !entry.is_object() {
            *entry = Value::Object(Map::new());
        }
        let Value::Object(next) = entry else {
            return;
        };
        m = next;
    }
    if let Some(last) = parts.last() {
        m.insert((*last).to_owned(), value);
    }
}

/// Every setting's JSON, or an empty map when it cannot be written (it
/// always can: every value of `Settings` is JSON-safe).
fn json(settings: &Settings) -> Map<String, Value> {
    settings_to_json(settings).unwrap_or_default()
}

/// The schema [`SettingsSchema::generate`] makes, built once: it depends
/// on no state, and the menus read it for every toggle they show and
/// every change asks it first. [`App::settings_schema`] adds this session's
/// themes to a copy.
pub(crate) fn base_schema() -> &'static SettingsSchema {
    static SCHEMA: std::sync::LazyLock<SettingsSchema> =
        std::sync::LazyLock::new(SettingsSchema::generate);
    &SCHEMA
}

impl SettingsSchema {
    /// The schema of the store's settings: every key of a default
    /// `settings.toml`, with its [`INFO`]. Keys with no entry in [`INFO`]
    /// get a label made from the key and no help (the tests list them).
    pub fn generate() -> Self {
        let defaults = json(&Settings::default());
        let tables: Vec<&str> = INFO
            .iter()
            .filter(|i| matches!(i.kind, InfoKind::Table))
            .map(|i| i.path)
            .collect();
        let mut found = Vec::new();
        leaves("", &defaults, &tables, &mut found);
        // Section by section, then the ones kept by textweaver in the
        // store's order, not the JSON's sorted keys.
        found.sort_by_key(|(path, _)| {
            let info = INFO
                .iter()
                .position(|i| i.path == path)
                .unwrap_or(usize::MAX);
            sections::home_of(path).map_or((usize::MAX, info), |(i, row)| (i, row))
        });
        let settings = found
            .into_iter()
            .map(|(path, default)| {
                let home = sections::home_of(&path).map(|(i, _)| &sections::SECTIONS[i]);
                let info = INFO.iter().find(|i| i.path == path);
                let (label, help, kind, internal) = match info {
                    Some(i) => (
                        i.label,
                        i.help,
                        i.kind,
                        matches!(i.kind, InfoKind::Internal),
                    ),
                    None => ("", "", infer(&default), false),
                };
                let frontend = if TERMINAL_ONLY.contains(&path.as_str()) {
                    Frontend::Terminal
                } else if WINDOW_ONLY.contains(&path.as_str()) {
                    Frontend::Window
                } else {
                    Frontend::Both
                };
                Setting {
                    frontend,
                    kind: kind_of(kind, &default),
                    label: if label.is_empty() {
                        // Leaked once per unknown key; the tests keep this
                        // list empty.
                        Box::leak(fallback_label(&path).into_boxed_str())
                    } else {
                        label
                    },
                    help,
                    section: home.map_or("Kept by textweaver", |h| h.title),
                    section_id: home.map_or(sections::INTERNAL_SECTION, |h| h.id),
                    internal,
                    default,
                    path,
                }
            })
            .collect();
        SettingsSchema { settings }
    }

    /// The setting at `path`.
    pub fn get(&self, path: &str) -> Option<&Setting> {
        self.settings.iter().find(|s| s.path == path)
    }

    /// The settings shown on a settings screen or dialog (not the ones
    /// textweaver keeps for itself).
    pub fn visible(&self) -> impl Iterator<Item = &Setting> {
        self.settings.iter().filter(|s| !s.internal)
    }

    /// The settings shown in the window's settings dialog: the visible
    /// ones that do something in the window.
    pub fn in_window(&self) -> impl Iterator<Item = &Setting> {
        self.visible().filter(|s| s.frontend.in_window())
    }

    /// The sections `here`'s settings screen lists in `cx`: each section
    /// with a setting that applies there now, in order.
    pub fn sections_now(&self, cx: &SettingsContext, here: Frontend) -> Vec<&'static Section> {
        sections::SECTIONS
            .iter()
            .filter(|s| !self.in_section(s.id, cx, here).is_empty())
            .collect()
    }

    /// The settings section `id` lists on `here`'s screen in `cx`: the
    /// ones that apply now, in order, with the sound of Morse code at the
    /// top of Voice and speech while CW is the engine
    /// ([`sections::paths_now`]).
    pub fn in_section(&self, id: &str, cx: &SettingsContext, here: Frontend) -> Vec<&Setting> {
        sections::paths_now(id, cx)
            .into_iter()
            .filter_map(|p| self.get(p))
            .filter(|s| s.shown_on(here) && sections::applies(&s.path, cx).is_ok())
            .collect()
    }

    /// Every setting on `here`'s settings screen, whether it applies now
    /// or not, section by section: what All settings lists and a search
    /// looks through.
    pub fn all_on(&self, here: Frontend) -> impl Iterator<Item = &Setting> {
        self.settings.iter().filter(move |s| s.shown_on(here))
    }

    /// The schema as JSON, for JSON-RPC's `settings_schema`: each setting
    /// with `path`, `section`, `label`, `help`, `kind`, `default`, and, as
    /// the kind needs, `min`, `max`, `step`, `unit`, `choices`, `open`,
    /// and `optional`.
    pub fn to_json(&self) -> Value {
        Value::Array(self.settings.iter().map(Setting::to_json).collect())
    }
}

/// A kind for a key with no [`INFO`] entry, from its default value.
fn infer(default: &Value) -> InfoKind {
    match default {
        Value::Bool(_) => InfoKind::Toggle,
        Value::Number(_) => InfoKind::Number(f64::MIN, f64::MAX, 1.0, ""),
        Value::Array(_) => InfoKind::List,
        Value::Object(_) => InfoKind::Table,
        Value::Null | Value::String(_) => InfoKind::Text(true),
    }
}

/// "Tab width" from `display.tab_width`.
fn fallback_label(path: &str) -> String {
    let key = path.rsplit('.').next().unwrap_or(path).replace('_', " ");
    let mut c = key.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// The public kind for an [`InfoKind`]; choices stored as booleans (the
/// Eloquence dictionaries, quiet screen) become booleans.
fn kind_of(kind: InfoKind, default: &Value) -> SettingKind {
    match kind {
        InfoKind::Toggle => SettingKind::Toggle,
        InfoKind::Number(min, max, step, unit) => SettingKind::Number {
            min,
            max,
            step,
            unit,
            first: None,
        },
        InfoKind::NumberOr(min, max, step, unit, value, label) => SettingKind::Number {
            min,
            max,
            step,
            unit,
            first: Some(Choice {
                value: Value::String(value.to_owned()),
                label: label.to_owned(),
            }),
        },
        InfoKind::Choice(choices, open) => SettingKind::Choice {
            choices: choices
                .iter()
                .map(|(v, label)| Choice {
                    value: match *v {
                        "true" => Value::Bool(true),
                        "false" => Value::Bool(false),
                        _ => Value::String((*v).to_owned()),
                    },
                    label: (*label).to_owned(),
                })
                .collect(),
            open,
        },
        InfoKind::Text(optional) => SettingKind::Text { optional },
        InfoKind::List => SettingKind::List,
        InfoKind::Table => SettingKind::Table,
        InfoKind::Internal => match default {
            Value::Bool(_) => SettingKind::Toggle,
            _ => SettingKind::Text { optional: true },
        },
    }
}

/// A number as it reads aloud: no trailing zeros ("1.5", "300").
fn number_text(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        format!("{}", n as i64)
    } else {
        let s = format!("{n:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    }
}

/// A path or value as part of a message id: `speech-rate` for
/// `speech.rate`, `say-cap` for `say_cap`.
fn slug(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_owned()
}

/// A choice's value as part of its message id: `true` for a boolean
/// choice (the Eloquence dictionaries), the text otherwise.
fn value_key(v: &Value) -> String {
    match v {
        Value::Bool(b) => b.to_string(),
        other => plain(other),
    }
}

/// Message `id` in `c`, or `english` when no catalog has it (a theme or
/// font name, a setting added without a message).
/// A setting's unit after `value`, in the catalog's language: "1 word" and
/// "2 words" (`settings-unit-*`, a plural select on `$n`). A whole number
/// chooses the plural form; a fraction reads with the general one ("1.5
/// seconds").
fn unit_in(c: &Catalog, unit: &str, value: f64) -> String {
    let id = format!("settings-unit-{}", slug(unit));
    if !c.has(&id) {
        return unit.to_owned();
    }
    if value.fract() == 0.0 && value.abs() < 1e15 {
        c.fmt(&id, &args!["n" => value as i64])
    } else {
        c.fmt(&id, &args!["n" => number_text(value)])
    }
}

fn lookup(c: &Catalog, id: &str, english: &str) -> String {
    if c.has(id) {
        c.tr(id)
    } else {
        english.to_owned()
    }
}

/// The accessibility mode as the window offers it: two modes, "textweaver
/// reads aloud" (stored as hybrid; self-voicing shows as it too) and "my
/// screen reader reads" (stored as screen-reader). `settings.toml` keeps
/// its three values; the window's dialog and View menu show these two.
pub(crate) fn window_access_mode(base: &Setting) -> Setting {
    let mut s = base.clone();
    s.frontend = Frontend::Window;
    s.kind = SettingKind::Choice {
        choices: vec![
            Choice {
                value: Value::String("hybrid".into()),
                label: "textweaver reads aloud".into(),
            },
            Choice {
                value: Value::String("screen-reader".into()),
                label: "my screen reader reads".into(),
            },
        ],
        open: false,
    };
    s
}

/// The first sentence of `text`: up to the first period followed by a
/// space, unless it ends an abbreviation, a single character or a word
/// with a period inside ("z. B.", "e.g.").
fn first_sentence(text: &str) -> &str {
    let mut from = 0;
    while let Some(i) = text[from..].find(". ").map(|i| i + from) {
        let word = text[..i].rsplit(' ').next().unwrap_or_default();
        if !word.contains('.') && word.chars().count() > 1 {
            return &text[..=i];
        }
        from = i + 2;
    }
    text
}

impl Setting {
    /// True when `query` matches the setting, as the settings screens
    /// filter as you type: its label, section, path, help and unit, in
    /// English and in `c`'s language. An empty query matches every one.
    pub fn matches(&self, c: &Catalog, query: &str) -> bool {
        let unit = match &self.kind {
            SettingKind::Number { unit, .. } => unit,
            _ => "",
        };
        crate::lists::matches(
            &format!(
                "{} {} {} {} {unit} {} {} {}",
                self.label,
                self.section,
                self.path,
                self.help,
                self.label_in(c),
                self.section_in(c),
                self.help_in(c)
            ),
            query,
        )
    }

    /// The label in the catalog's language ("Rate"; `setting-*`).
    pub fn label_in(&self, c: &Catalog) -> String {
        lookup(c, &format!("setting-{}", slug(&self.path)), self.label)
    }

    /// The help in the catalog's language (`setting-*-help`).
    pub fn help_in(&self, c: &Catalog) -> String {
        if self.is_window_access_mode() {
            return c.tr("access-window-mode-help");
        }
        if self.help.is_empty() {
            return String::new();
        }
        lookup(c, &format!("setting-{}-help", slug(&self.path)), self.help)
    }

    /// True for the accessibility mode as the window offers it
    /// ([`window_access_mode`]).
    fn is_window_access_mode(&self) -> bool {
        self.path == "accessibility.mode" && self.frontend == Frontend::Window
    }

    /// True when the stored `value` is shown as `choice`: the same value,
    /// or, in the window's two modes, self-voicing shown as "textweaver
    /// reads aloud", whose stored value is hybrid.
    fn shows_as(&self, choice: &Value, value: &Value) -> bool {
        choice == value
            || (self.is_window_access_mode()
                && choice.as_str() == Some("hybrid")
                && value.as_str() == Some("self-voicing"))
    }

    /// True when `value` is a number's named first step ("same as
    /// character speed"); false for every other kind and value.
    pub fn is_first_step(&self, value: &Value) -> bool {
        matches!(
            &self.kind,
            SettingKind::Number { first: Some(f), .. } if self.shows_as(&f.value, value)
        )
    }

    /// The help's first sentence in the catalog's language: what is shown
    /// under the row and said as its description. F1 says the whole help.
    pub fn short_help_in(&self, c: &Catalog) -> String {
        first_sentence(&self.help_in(c)).to_owned()
    }

    /// The home section's title in the catalog's language (`section-*`).
    pub fn section_in(&self, c: &Catalog) -> String {
        lookup(c, &format!("section-{}", self.section_id), self.section)
    }

    /// True when the setting is on `here`'s settings screen: not kept by
    /// textweaver, and doing something in that frontend
    /// ([`Frontend::Both`] takes every frontend's).
    pub fn shown_on(&self, here: Frontend) -> bool {
        !self.internal
            && match here {
                Frontend::Both => true,
                Frontend::Terminal => self.frontend.in_terminal(),
                Frontend::Window => self.frontend.in_window(),
            }
    }

    /// A choice's label in the catalog's language (`choice-*`; a color
    /// setting's named colors are `color-name-*`, shared by all of them).
    pub fn choice_label_in(&self, c: &Catalog, choice: &Choice) -> String {
        // An input's label is made at run time from its name: never looked
        // up by its identity's text.
        if self.path == MIDI_INPUT
            && choice
                .value
                .as_str()
                .is_some_and(|v| !v.is_empty() && !CwSettings::is_midi_off(v))
        {
            return choice.label.clone();
        }
        // A sound device's label is its name, made at run time; the
        // system's default is a message of its own. "Keying now" is its
        // own words.
        if self.path == OUTPUT_DEVICE {
            return if choice.value.is_null() {
                c.tr("settings-device-default")
            } else {
                choice.label.clone()
            };
        }
        if self.path == KEYING_NOW {
            return choice.label.clone();
        }
        if self.is_window_access_mode() {
            return c.tr(if choice.value.as_str() == Some("screen-reader") {
                "access-window-choice-screen-reader"
            } else {
                "access-window-choice-reads-aloud"
            });
        }
        if crate::colors::is_color_setting(&self.path) {
            return lookup(
                c,
                &format!("color-name-{}", slug(&value_key(&choice.value))),
                &choice.label,
            );
        }
        lookup(
            c,
            &format!(
                "choice-{}-{}",
                slug(&self.path),
                slug(&value_key(&choice.value))
            ),
            &choice.label,
        )
    }

    /// `value` as said and shown: "on", "300 words per minute", "the
    /// sentence", "not set", "3 entries".
    pub fn describe(&self, value: &Value) -> String {
        self.describe_in(&Catalog::english(), value)
    }

    /// [`describe`](Self::describe) in the catalog's language.
    pub fn describe_in(&self, c: &Catalog, value: &Value) -> String {
        match (&self.kind, value) {
            // A choice whose list holds a null value reads as that
            // choice's label ("the system's default"), not "not set".
            (SettingKind::Choice { choices, .. }, Value::Null)
                if choices.iter().any(|x| x.value.is_null()) =>
            {
                choices
                    .iter()
                    .find(|x| x.value.is_null())
                    .map(|x| self.choice_label_in(c, x))
                    .unwrap_or_default()
            }
            (_, Value::Null) => c.tr("settings-not-set"),
            // A number's named first step reads as its name.
            (
                SettingKind::Number {
                    first: Some(first), ..
                },
                v,
            ) if self.shows_as(&first.value, v) => self.choice_label_in(c, first),
            (SettingKind::Toggle, Value::Bool(b)) => crate::words::on_off(c, *b),
            (SettingKind::Number { unit, .. }, Value::Number(n)) => {
                let value = n.as_f64().unwrap_or_default();
                let n = number_text(value);
                if unit.is_empty() {
                    n
                } else {
                    let unit = unit_in(c, unit, value);
                    c.fmt("settings-number-unit", &args!["n" => n, "unit" => unit])
                }
            }
            (SettingKind::Choice { choices, .. }, v) => choices
                .iter()
                .find(|x| self.shows_as(&x.value, v))
                .map(|x| self.choice_label_in(c, x))
                .unwrap_or_else(|| plain(v)),
            (SettingKind::List, Value::Array(items)) if items.is_empty() => c.tr("settings-none"),
            (SettingKind::List, Value::Array(items)) => items
                .iter()
                .map(plain)
                .collect::<Vec<_>>()
                .join(self.list_separator()),
            (SettingKind::Table, Value::Object(m)) => {
                c.fmt("settings-entries", &args!["n" => m.len()])
            }
            // An array of tables (the highlight palette) is counted too,
            // never shown as raw data.
            (SettingKind::Table, Value::Array(items)) => {
                c.fmt("settings-entries", &args!["n" => items.len()])
            }
            (_, Value::String(s)) if s.is_empty() => c.tr("settings-empty"),
            // A SAPI voice id is a registry path: show only its name.
            (_, Value::String(s)) if self.path == "speech.voice" && s.contains('\\') => {
                s.rsplit('\\').next().unwrap_or(s).to_owned()
            }
            (_, v) => plain(v),
        }
    }

    /// What separates a list setting's items when typed or shown: "; "
    /// for folders, whose names may hold commas (a folder named
    /// "Readings, Fall 2026"), and ", " for everything else.
    pub fn list_separator(&self) -> &'static str {
        if self.path.ends_with("folders") {
            "; "
        } else {
            ", "
        }
    }

    /// The value as text for a prompt: a number, the text, or the list's
    /// items joined by [`list_separator`](Self::list_separator).
    pub fn edit_text(&self, value: &Value) -> String {
        // A number at its named first step starts empty: an empty entry
        // keeps it, and a number leaves it.
        if self.is_first_step(value) {
            return String::new();
        }
        match value {
            Value::Array(items) => items
                .iter()
                .map(plain)
                .collect::<Vec<_>>()
                .join(self.list_separator()),
            Value::Null => String::new(),
            v => plain(v),
        }
    }

    /// Parses text typed for this setting into a value: a number, on or
    /// off, a choice (by value or label), text, or a list separated by
    /// [`list_separator`](Self::list_separator).
    pub fn parse(&self, text: &str) -> Result<Value, String> {
        self.parse_in(&Catalog::english(), text)
    }

    /// [`parse`](Self::parse), also taking on, off, and the choices in
    /// the catalog's language, and saying what is wrong in it.
    pub fn parse_in(&self, c: &Catalog, text: &str) -> Result<Value, String> {
        let t = text.trim();
        match &self.kind {
            SettingKind::Toggle => {
                let lower = t.to_lowercase();
                if matches!(lower.as_str(), "on" | "yes" | "true" | "1")
                    || lower == c.tr("common-on").to_lowercase()
                {
                    Ok(Value::Bool(true))
                } else if matches!(lower.as_str(), "off" | "no" | "false" | "0")
                    || lower == c.tr("common-off").to_lowercase()
                {
                    Ok(Value::Bool(false))
                } else {
                    Err(c.tr("settings-type-on-or-off"))
                }
            }
            SettingKind::Number {
                min,
                max,
                step,
                first,
                ..
            } => {
                // The named first step: an empty entry, its value, or its
                // name in English or the catalog's language.
                if let Some(f) = first {
                    let lower = t.to_lowercase();
                    if t.is_empty()
                        || plain(&f.value).to_lowercase() == lower
                        || f.label.to_lowercase() == lower
                        || self.choice_label_in(c, f).to_lowercase() == lower
                    {
                        return Ok(f.value.clone());
                    }
                }
                let n: f64 = t.replace(',', ".").parse().map_err(|_| match first {
                    Some(f) => c.fmt(
                        "settings-type-a-number-or-empty",
                        &args![
                            "min" => number_text(*min),
                            "max" => number_text(*max),
                            "name" => self.choice_label_in(c, f)
                        ],
                    ),
                    None => c.fmt(
                        "settings-type-a-number",
                        &args!["min" => number_text(*min), "max" => number_text(*max)],
                    ),
                })?;
                if n < *min || n > *max {
                    return Err(c.fmt(
                        "settings-outside",
                        &args![
                            "n" => number_text(n),
                            "min" => number_text(*min),
                            "max" => number_text(*max)
                        ],
                    ));
                }
                Ok(number_value(n, *step, &self.default))
            }
            SettingKind::Choice { choices, open } => {
                let lower = t.to_lowercase();
                if let Some(x) = choices.iter().find(|x| {
                    plain(&x.value).to_lowercase() == lower
                        || x.label.to_lowercase() == lower
                        || self.choice_label_in(c, x).to_lowercase() == lower
                }) {
                    return Ok(x.value.clone());
                }
                if *open && !t.is_empty() {
                    return Ok(Value::String(t.to_owned()));
                }
                let names: Vec<String> =
                    choices.iter().map(|x| self.choice_label_in(c, x)).collect();
                Err(c.fmt(
                    "settings-choose-one-of",
                    &args!["names" => names.join(", ")],
                ))
            }
            SettingKind::Text { optional } => {
                if t.is_empty() && *optional {
                    Ok(Value::Null)
                } else {
                    Ok(Value::String(text.to_owned()))
                }
            }
            SettingKind::List => Ok(Value::Array(
                t.split(self.list_separator().trim())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(|s| Value::String(s.to_owned()))
                    .collect(),
            )),
            SettingKind::Table => {
                Err(c.fmt("settings-edit-table", &args!["label" => self.label_in(c)]))
            }
        }
    }

    /// The value one step from `value`: `forward` is larger, the next
    /// choice, or on. `None` for text, lists, and tables.
    pub fn stepped(&self, value: &Value, forward: bool) -> Option<Value> {
        match &self.kind {
            SettingKind::Toggle => Some(Value::Bool(!value.as_bool().unwrap_or(false))),
            SettingKind::Number {
                min,
                max,
                step,
                first,
                ..
            } => {
                // The named first step sits just before the smallest value:
                // Right from it takes the smallest, Left stays on it, and
                // Left from the smallest takes it. Nothing wraps.
                if let Some(f) = first {
                    if self.shows_as(&f.value, value) {
                        return Some(if forward {
                            number_value(*min, *step, &self.default)
                        } else {
                            f.value.clone()
                        });
                    }
                    if !forward && value.as_f64().is_some_and(|n| n <= *min) {
                        return Some(f.value.clone());
                    }
                }
                let n = value.as_f64().unwrap_or(*min);
                let next = if forward { n + step } else { n - step };
                // Rounded, so 0.30000000000000004 reads 0.3.
                let rounded = (next * 1000.0).round() / 1000.0;
                Some(number_value(
                    rounded.clamp(*min, *max),
                    *step,
                    &self.default,
                ))
            }
            SettingKind::Choice { choices, .. } if !choices.is_empty() => {
                let n = choices.len();
                let at = choices.iter().position(|c| self.shows_as(&c.value, value));
                let i = match (at, forward) {
                    (Some(i), true) => (i + 1) % n,
                    (Some(i), false) => (i + n - 1) % n,
                    (None, _) => 0,
                };
                Some(choices[i].value.clone())
            }
            _ => None,
        }
    }

    fn to_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("path".into(), Value::String(self.path.clone()));
        m.insert("section".into(), Value::String(self.section.into()));
        m.insert("section_id".into(), Value::String(self.section_id.into()));
        m.insert("label".into(), Value::String(self.label.into()));
        m.insert("help".into(), Value::String(self.help.into()));
        m.insert("default".into(), self.default.clone());
        m.insert("internal".into(), Value::Bool(self.internal));
        m.insert(
            "frontend".into(),
            Value::String(self.frontend.name().into()),
        );
        let kind = match &self.kind {
            SettingKind::Toggle => "toggle",
            SettingKind::Number {
                min,
                max,
                step,
                unit,
                first,
            } => {
                m.insert("min".into(), serde_json::json!(min));
                m.insert("max".into(), serde_json::json!(max));
                m.insert("step".into(), serde_json::json!(step));
                m.insert("unit".into(), Value::String((*unit).into()));
                // Only a number with a named first step has `first`: the
                // value written for it, and its label.
                if let Some(f) = first {
                    m.insert(
                        "first".into(),
                        serde_json::json!({ "value": f.value, "label": f.label }),
                    );
                }
                "number"
            }
            SettingKind::Choice { choices, open } => {
                let list = choices
                    .iter()
                    .map(|c| serde_json::json!({ "value": c.value, "label": c.label }))
                    .collect();
                m.insert("choices".into(), Value::Array(list));
                m.insert("open".into(), Value::Bool(*open));
                "choice"
            }
            SettingKind::Text { optional } => {
                m.insert("optional".into(), Value::Bool(*optional));
                "text"
            }
            SettingKind::List => "list",
            SettingKind::Table => "table",
        };
        m.insert("kind".into(), Value::String(kind.into()));
        Value::Object(m)
    }
}

/// A number stored as the key's own type: whole for whole steps and whole
/// defaults.
fn number_value(n: f64, step: f64, default: &Value) -> Value {
    // A default that is text is a named first step ("same"): its numbers
    // are whole when its steps are. No other number has a text default.
    let whole =
        step.fract() == 0.0 && (default.is_i64() || default.is_u64() || default.is_string());
    if whole {
        serde_json::json!(n.round() as i64)
    } else {
        serde_json::json!((n * 1000.0).round() / 1000.0)
    }
}

/// A JSON value as plain text.
fn plain(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        Value::Bool(b) => if *b { "on" } else { "off" }.to_owned(),
        other => other.to_string(),
    }
}

/// One row of the settings screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Row {
    /// A setting, by its index in the screen's schema.
    Setting(usize),
    /// A section, by id: Enter opens it.
    Section(&'static str),
    /// All settings, those that do not apply now too: Enter opens it.
    All,
}

/// The id the screen keeps while All settings is open.
const ALL: &str = "all";

/// The settings screen's state while it is open.
#[derive(Clone, Debug)]
pub(crate) struct SettingsScreen {
    schema: SettingsSchema,
    /// The rows shown, in order.
    shown: Vec<Row>,
    /// The filter typed so far.
    pub(crate) filter: String,
    /// The setting whose new value the prompt is asking for, and the list
    /// item it was on (focused again when the list comes back).
    editing: Option<(usize, usize)>,
    /// A view of some settings only (View, Colors): the paths it shows.
    scope: Option<fn(&str) -> bool>,
    /// How many of the first items are the recently changed settings,
    /// listed again at the top (W6u).
    recent: usize,
    /// The section open (a section's id, or [`ALL`]); `None` lists the
    /// sections.
    open: Option<&'static str>,
}

impl SettingsScreen {
    /// True when the rows are settings with their reasons, not sections:
    /// a view of some settings, a search, or All settings.
    fn flat(&self) -> bool {
        self.scope.is_some() || !self.filter.trim().is_empty() || self.open == Some(ALL)
    }
}

/// The setting that chooses keying's MIDI input; its choices are filled at
/// run time.
const MIDI_INPUT: &str = "speech.cw.midi_input";

/// The setting that chooses the sound device; its choices are filled at
/// run time.
const OUTPUT_DEVICE: &str = "speech.output_device";

/// The row "Keying now": shown, never set, and not in `settings.toml`.
pub const KEYING_NOW: &str = sections::KEYING_NOW;
const KEYING_NOW_LABEL: &str = "Keying now";
const KEYING_NOW_HELP: &str = "What keys Morse code now: the keyboard keys, the mouse and each listening MIDI input. Off means CW keying is off. Change it with the rows below.";
const KEYS_SECTION_TITLE: &str = "Morse code: keys";
/// "CW settings saved per key": Delete asks before it forgets them (D9).
const CW_PROFILES: &str = "speech.cw.profiles";

/// `x` in words to a tenth: "6", "7.5".
fn tenths(x: f64) -> String {
    format!("{}", (x * 10.0).round() / 10.0)
}

/// The own-key settings, whose names are checked when they change.
const OWN_KEYS: [&str; 3] = [
    "speech.cw.keys_dit",
    "speech.cw.keys_dah",
    "speech.cw.keys_straight",
];

/// What is wrong with a key name typed for an own Morse key (the sources
/// spec's R17 and R19), as the message to add: unknown or refused. The
/// list is keying's own ([`textweaver_cw::KeyName`]).
fn own_key_fault(name: &str) -> Option<&'static str> {
    let name = name.trim();
    if name.is_empty() || name.eq_ignore_ascii_case("none") {
        return None;
    }
    match textweaver_cw::KeyName::parse(name) {
        Ok(_) => None,
        Err(textweaver_cw::KeyNameError::Refused) => Some("cw-keys-refused"),
        Err(textweaver_cw::KeyNameError::Unknown) => Some("cw-keys-unknown"),
    }
}

/// Most recently changed settings listed at the top of the screen.
pub const RECENT_SETTINGS: usize = 5;

impl App {
    /// The settings schema, with this session's theme names as the theme's
    /// choices.
    pub fn settings_schema(&self) -> SettingsSchema {
        let mut schema = base_schema().clone();
        let mut themes: Vec<(bool, Choice)> = self
            .themes
            .names()
            .into_iter()
            .map(|name| {
                // Grouped by AA, in words (W9b-d): the themes that meet AA
                // say so, the rest say "below AA".
                let theme = self.themes.resolve(name).0;
                let shown = self.theme_name_in_words(name, &theme.meta.display_name);
                let meets = textweaver_theme::check(theme).failures().count() == 0;
                let id = if meets {
                    "themes-choice-aa"
                } else {
                    "themes-choice-below-aa"
                };
                let label = self.msg_args(id, &args!["theme" => shown.as_str()]);
                let choice = Choice {
                    value: Value::String(name.to_owned()),
                    label,
                };
                (meets, choice)
            })
            .collect();
        // Every theme that meets AA comes first, the reader's own themes
        // too (they load after the built-ins), each group in cycle order.
        themes.sort_by_key(|(meets, _)| !meets);
        let themes: Vec<Choice> = themes.into_iter().map(|(_, c)| c).collect();
        let window = self.uses_window_modes();
        let morse = self.morse_features_shown();
        for s in &mut schema.settings {
            // While Morse code features are off, every Morse setting but
            // the switch is kept as textweaver's own: in no section, search
            // or help, though still read and set by its path (beta 8).
            if !morse && sections::morse_row(&s.path) {
                s.internal = true;
            }
            if window && s.path == "accessibility.mode" {
                *s = window_access_mode(s);
            }
            if s.path == "display.theme"
                && let SettingKind::Choice { choices, .. } = &mut s.kind
            {
                choices.clone_from(&themes);
            }
            if s.path == "speech.backend"
                && let SettingKind::Choice { choices, .. } = &mut s.kind
            {
                // Only the engines that can exist on this system: no Apple
                // speech on Windows, no SAPI 5 on Linux. (The settings
                // reference, generated, lists them all.)
                choices.retain(|c| {
                    c.value
                        .as_str()
                        .is_none_or(textweaver_speech::backends::exists_on_this_os)
                });
                // No CW among the engines while Morse code features are
                // off (beta 8, part I2).
                if !morse {
                    choices
                        .retain(|c| c.value.as_str() != Some(textweaver_engines::cw::BACKEND_ID));
                }
            }
            if s.path == MIDI_INPUT
                && let SettingKind::Choice { choices, .. } = &mut s.kind
            {
                choices.extend(self.midi_input_choices());
            }
            if s.path == OUTPUT_DEVICE
                && let SettingKind::Choice { choices, .. } = &mut s.kind
            {
                choices.extend(self.output_device_choices());
            }
        }
        // The row "Keying now", shown and never set, first of the keys;
        // not there while Morse code features are off.
        if morse
            && let Some(at) = schema
                .settings
                .iter()
                .position(|s| s.path == "speech.cw.keys_preset")
        {
            schema.settings.insert(at, self.keying_now_setting());
        }
        schema
    }

    /// The row "Keying now" (the sources spec's R55): what keys Morse code
    /// at this moment, in words. Its one choice is the words themselves,
    /// so Left, Right and Enter change nothing and say the row again
    /// ([`App::set_setting`]).
    fn keying_now_setting(&self) -> Setting {
        let words = self.keying_now_words();
        Setting {
            path: KEYING_NOW.to_owned(),
            section: KEYS_SECTION_TITLE,
            section_id: sections::KEYS_SECTION,
            label: KEYING_NOW_LABEL,
            help: KEYING_NOW_HELP,
            kind: SettingKind::Choice {
                choices: vec![Choice {
                    value: Value::String(words.clone()),
                    label: words.clone(),
                }],
                open: false,
            },
            default: Value::String(words),
            internal: false,
            frontend: Frontend::Both,
        }
    }

    /// The words of the row "Keying now": "off" while keying is off, else
    /// the parts that key ("Control, brackets, mouse"), or "no key", from
    /// what keying itself uses ([`App::cw_keying_now`]).
    fn keying_now_words(&self) -> String {
        self.cw_keying_now()
    }

    /// The sound devices as choices of `speech.output_device` (the midi
    /// spec's R35), from the copy of the list, never from a new listing:
    /// the system's default; each device by its id, named, the default
    /// one said so; then the saved device, when it is not connected.
    fn output_device_choices(&self) -> Vec<Choice> {
        let mut out = vec![Choice {
            value: Value::Null,
            label: self.msg("settings-device-default"),
        }];
        let devices = self.device_lists.output.items();
        for d in &devices {
            if out.iter().any(|c| c.value.as_str() == Some(d.id.as_str())) {
                continue;
            }
            let label = if d.default {
                self.msg_args(
                    "settings-device-is-default",
                    &args!["name" => d.name.as_str()],
                )
            } else {
                d.name.clone()
            };
            out.push(Choice {
                value: Value::String(d.id.clone()),
                label,
            });
        }
        if let Some(saved) = self.settings.speech.output_device.as_deref()
            && !saved.trim().is_empty()
            && !devices.iter().any(|d| d.id == saved)
        {
            out.push(Choice {
                value: Value::String(saved.to_owned()),
                label: self.msg_args("settings-device-not-connected", &args!["name" => saved]),
            });
        }
        out
    }

    /// The MIDI inputs as choices of `speech.cw.midi_input`, from the copy
    /// of the list (crate::device_lists), never from a new listing: each
    /// input once by its saved identity, named, numbered when names are
    /// shared ("CTR2-MIDI, 1 of 2"); then the saved input, when it is not
    /// connected ("not connected, CTR2-MIDI").
    fn midi_input_choices(&self) -> Vec<Choice> {
        use crate::cw_midi::{name_key, saved_id};
        let mut rows: Vec<(String, String)> = Vec::new();
        for p in self.device_lists.midi.items() {
            let id = saved_id(&p.id).into_owned();
            if !rows.iter().any(|r| r.0 == id) {
                rows.push((id, p.name));
            }
        }
        rows.sort_by_cached_key(|(id, name)| (name_key(name), id.clone()));
        let mut out: Vec<Choice> = rows
            .iter()
            .map(|(id, name)| {
                let same: Vec<&String> = rows
                    .iter()
                    .filter(|r| name_key(&r.1) == name_key(name))
                    .map(|r| &r.0)
                    .collect();
                let label = if same.len() > 1 {
                    let n = same.iter().position(|x| *x == id).unwrap_or(0) + 1;
                    self.msg_args(
                        "cw-midi-choice-numbered",
                        &args!["name" => name.as_str(), "n" => n, "count" => same.len()],
                    )
                } else {
                    name.clone()
                };
                Choice {
                    value: Value::String(id.clone()),
                    label,
                }
            })
            .collect();
        let cw = &self.settings.speech.cw;
        let saved = cw.midi_input.trim();
        if !saved.is_empty()
            && !CwSettings::is_midi_off(saved)
            && !rows.iter().any(|r| r.0 == saved)
        {
            let name = match cw.midi_input_name.trim() {
                "" => saved,
                name => name,
            };
            // "Not connected" only once a list was read: before it, the
            // input may well be there, so it reads as its name.
            let label = if self.device_lists.midi.has_list() {
                self.msg_args("cw-midi-choice-not-connected", &args!["name" => name])
            } else {
                name.to_owned()
            };
            out.push(Choice {
                value: Value::String(saved.to_owned()),
                label,
            });
        }
        out
    }

    /// The text the prompt for `s` starts with: for the MIDI input, the
    /// input's name rather than its identity; else the value as text.
    fn setting_edit_text(&self, s: &Setting, now: &Value) -> String {
        if s.path == MIDI_INPUT
            && now
                .as_str()
                .is_some_and(|v| !v.trim().is_empty() && !CwSettings::is_midi_off(v))
        {
            let cw = &self.settings.speech.cw;
            let connected = match &s.kind {
                SettingKind::Choice { choices, .. } => self
                    .device_lists
                    .midi
                    .items()
                    .iter()
                    .any(|p| crate::cw_midi::saved_id(&p.id) == cw.midi_input)
                    .then(|| choices.iter().find(|c| &c.value == now))
                    .flatten()
                    .map(|c| c.label.clone()),
                _ => None,
            };
            return connected.unwrap_or_else(|| match cw.midi_input_name.trim() {
                "" => cw.midi_input.clone(),
                name => name.to_owned(),
            });
        }
        s.edit_text(now)
    }

    /// The MIDI input was set through the settings: its name is written
    /// with it, from the copy of the list (never a new listing). An input
    /// with that identity gives its name; else text that fits exactly one
    /// input's name chooses that input; else the text is kept as typed
    /// and keying finds it by name.
    fn midi_input_set(&mut self, old: &Settings) {
        use crate::cw_midi::saved_id;
        let ports = self.device_lists.midi.items();
        let cw = &mut self.settings.speech.cw;
        let text = cw.midi_input.trim().to_owned();
        if text.is_empty() {
            cw.midi_input = text;
            cw.midi_input_name.clear();
            return;
        }
        // "Off" in any letter case is the off choice, saved as "off", and
        // never matched against an input's name.
        if CwSettings::is_midi_off(&text) {
            cw.midi_input = CW_MIDI_OFF.to_owned();
            cw.midi_input_name.clear();
            return;
        }
        if let Some(p) = ports.iter().find(|p| saved_id(&p.id) == text) {
            cw.midi_input_name.clone_from(&p.name);
            return;
        }
        let lower = text.to_lowercase();
        let fits: Vec<&crate::cw_midi::MidiPort> = ports
            .iter()
            .filter(|p| p.name.to_lowercase().contains(&lower))
            .collect();
        let ids: std::collections::BTreeSet<String> =
            fits.iter().map(|p| saved_id(&p.id).into_owned()).collect();
        if ids.len() == 1
            && let Some(p) = fits.first()
        {
            cw.midi_input = saved_id(&p.id).into_owned();
            cw.midi_input_name.clone_from(&p.name);
        } else if old.speech.cw.midi_input.trim() == text {
            // Chosen again as it was: the saved name stays.
            cw.midi_input_name
                .clone_from(&old.speech.cw.midi_input_name);
        } else {
            cw.midi_input_name.clear();
        }
    }

    /// A device list was read again: the settings screen shows its rows
    /// from the new copy.
    pub(crate) fn settings_lists_changed(&mut self) -> Vec<Effect> {
        if self.settings_screen.is_none() {
            return Vec::new();
        }
        let schema = self.settings_schema();
        if let Some(screen) = self.settings_screen.as_mut() {
            screen.schema = schema;
        }
        if self.list == Some(ListKind::Settings) {
            self.show_settings_list()
        } else {
            Vec::new()
        }
    }

    /// The current value of the setting at `path`, as JSON.
    pub fn setting_value(&self, path: &str) -> Option<Value> {
        if let Some(live) = self.live_setting_value(path) {
            return Some(live);
        }
        get(&json(&self.settings), path).cloned()
    }

    /// A row whose value is what is in effect now rather than what is
    /// saved: "Keying now", and the keying speed while a speed taken from
    /// the hand is in effect (D10), so the row says and steps from the
    /// speed the keyer uses.
    fn live_setting_value(&self, path: &str) -> Option<Value> {
        match path {
            KEYING_NOW => Some(Value::String(self.keying_now_words())),
            "speech.cw.keying_wpm" => self.cw_hand_speed().map(Value::from),
            _ => None,
        }
    }

    /// The values at each of `paths`, as [`setting_value`](Self::setting_value)
    /// gives one, from a single copy of the settings as JSON.
    pub fn setting_values(&self, paths: &[&str]) -> Vec<Option<Value>> {
        let tree = json(&self.settings);
        paths
            .iter()
            .map(|p| {
                self.live_setting_value(p)
                    .or_else(|| get(&tree, p).cloned())
            })
            .collect()
    }

    /// Changes the setting at `path` to `value` (JSON; `null` puts the
    /// default back), checked against the store's types and ranges, puts
    /// it into effect, and saves it. Returns what is said ("Rate, 300
    /// words per minute."), or why it was refused.
    pub fn set_setting(&mut self, path: &str, value: Value) -> Result<String, String> {
        let schema = self.settings_schema();
        let setting = schema
            .get(path)
            .ok_or_else(|| self.msg_args("settings-no-such-setting", &args!["path" => path]))?;
        // "Keying now" is shown, never set: any change says the row again.
        if path == KEYING_NOW {
            let c = self.catalog();
            let now = Value::String(self.keying_now_words());
            return Ok(c.fmt(
                "settings-changed",
                &args!["label" => setting.label_in(&c), "value" => setting.describe_in(&c, &now)],
            ));
        }
        let value =
            if value.is_null() && !matches!(setting.kind, SettingKind::Text { optional: true }) {
                setting.default.clone()
            } else {
                value
            };
        // A downloads folder that is not a full path is refused, never
        // put in place and quietly cleared.
        if path == "catalogs.folder"
            && let Some(f) = value.as_str()
            && !f.trim().is_empty()
            && let Some(problem) = textweaver_store::catalog_settings::catalog_folder_problem(f)
        {
            use textweaver_store::catalog_settings::FolderProblem;
            return Err(self.msg(match problem {
                FolderProblem::NotFull => "catalog-folder-not-full-path",
                FolderProblem::Root => "catalog-folder-root",
                FolderProblem::Name => "catalog-folder-bad-name",
            }));
        }
        // CW as the speech engine while Morse code features are off says
        // they are off, and changes nothing (beta 8, part I6).
        if let Some(why) = self.morse_setting_refused(path, &value) {
            return Err(why);
        }
        let mut tree = json(&self.settings);
        set(&mut tree, path, value);
        let mut new: Settings = serde_json::from_value(Value::Object(tree)).map_err(|e| {
            self.msg_args(
                "settings-cannot-be",
                &args!["label" => setting.label_in(self.cat()), "error" => e.to_string()],
            )
        })?;
        let clamped = new.validate();
        let old = std::mem::replace(&mut self.settings, new);
        self.settings_dirty = true;
        // The Morse learning tools' switch set here (a settings screen,
        // JSON-RPC) is the user's choice; sync and profiles never mark it.
        if path == crate::cw_learning::LEARNING_PATH {
            self.mark_learning_set();
        }
        // So is the switch for every Morse code feature (beta 8).
        if path == crate::cw_features::FEATURES_PATH {
            self.mark_features_set();
        }
        self.settings_changed(&old, path);
        self.cw_keying_setting_set(path);
        let now = self.setting_value(path).unwrap_or(Value::Null);
        // Said in the language now in effect (a language change is heard
        // in the new language).
        let c = self.catalog();
        let mut said = c.fmt(
            "settings-changed",
            &args!["label" => setting.label_in(&c), "value" => setting.describe_in(&c, &now)],
        );
        if !clamped.is_empty() {
            said.push(' ');
            said.push_str(&c.tr("settings-clamped"));
        }
        // Morse code features turned off moved speech off CW: said with
        // the change, since speech is never silent without a word.
        if let Some(note) = self.features_note.take() {
            said.push(' ');
            said.push_str(&note);
        }
        // A new engine takes over at once, through Restart speech, rather
        // than after a restart the reader might not know to do.
        let engine_changed =
            path == "speech.backend" && old.speech.backend != self.settings.speech.backend;
        if engine_changed {
            let _ = self.restart_speech_command();
        } else if let Some(extra) = restart_note(path) {
            said.push(' ');
            said.push_str(&c.tr(extra));
        }
        if crate::colors::is_color_setting(path) {
            let note = self.color_change_note(path);
            if !note.is_empty() {
                said.push(' ');
                said.push_str(&note);
            }
        }
        // An edge or a filter cut to half a dit at the keying speed in
        // effect says the value in effect (D2, D7, K4).
        let unit_ms = 1200.0 / f64::from(self.cw_keying_speed_in_effect());
        let cut = match path {
            "speech.cw.sidetone_edge_ms" => Some((
                f64::from(self.settings.speech.cw.sidetone_edge_ms),
                crate::cw_keying::sidetone_edge_ms(&self.settings, unit_ms),
            )),
            "speech.cw.contact_filter_ms" => Some((
                f64::from(self.settings.speech.cw.contact_filter_ms),
                crate::cw_keying::contact_filter_ms(&self.settings, unit_ms),
            )),
            _ => None,
        };
        if let Some((set_to, in_effect)) = cut
            && in_effect + 1e-9 < set_to
        {
            said.push(' ');
            said.push_str(&c.fmt("cw-in-effect-ms", &args!["ms" => tenths(in_effect)]));
        }
        // The character speed is only where keying starts while the speed
        // is taken from the straight key (D10).
        if path == "speech.cw.keying_wpm"
            && self.settings.speech.cw.keying_wpm == textweaver_store::CwOrSame::Same
            && self.settings.speech.cw.keying_speed_from_hand
        {
            said.push(' ');
            said.push_str(&c.tr("cw-keying-same-from-hand"));
        }
        // The letter gap that lifts the word gap above its row (D5).
        if path == "speech.cw.letter_gap" || path == "speech.cw.word_gap" {
            let lifted = crate::cw_keying::decoder_options(&self.settings).word_gap_units;
            if lifted > f64::from(self.settings.speech.cw.word_gap) {
                said.push(' ');
                said.push_str(&c.fmt("cw-word-gap-in-effect", &args!["units" => tenths(lifted)]));
            }
        }
        // Letters spaced wider than words run the words together (QW4).
        if path.starts_with("reading_aids.spacing.")
            && textweaver_aids::TextSpacing::from(&self.settings.reading_aids.spacing)
                .letter_exceeds_word()
        {
            said.push(' ');
            said.push_str(&c.tr("spacing-letter-without-word"));
        }
        // A device row's list not read yet, failed, or with no answer;
        // and a new reading after the change.
        if crate::device_lists::DEVICE_ROWS.contains(&path) {
            if let Some(note) = self.device_list_note(path, std::time::Instant::now()) {
                said.push(' ');
                said.push_str(&note);
            }
            self.refresh_device_lists();
        }
        // An own Morse key that is not a key name, or that is refused
        // (the sources spec's R20); the setting keeps the text as given.
        if OWN_KEYS.contains(&path)
            && let Some(Value::String(name)) = self.setting_value(path)
            && let Some(id) = own_key_fault(&name)
        {
            said.push(' ');
            said.push_str(&c.fmt(id, &args!["name" => name.trim()]));
        } else if OWN_KEYS.contains(&path)
            && let Some(Value::String(name)) = self.setting_value(path)
            && !name.trim().is_empty()
            && !name.trim().eq_ignore_ascii_case("none")
            && OWN_KEYS.iter().filter(|p| **p != path).any(|p| {
                matches!(self.setting_value(p), Some(Value::String(other))
                    if other.trim().eq_ignore_ascii_case(name.trim()))
            })
        {
            // The same key chosen twice (R20): it keys the first of dit,
            // dah, straight.
            said.push(' ');
            said.push_str(&c.fmt("cw-keys-shared", &args!["name" => name.trim()]));
        }
        // Changed from a search, a setting that does nothing now says so.
        if let Err(why) = sections::applies(path, &self.settings_context()) {
            said.push(' ');
            said.push_str(&why.message_in(&c));
        }
        if !setting.internal {
            self.remember_setting(path);
        }
        if path == "reading_aids.font.family" {
            // A reading font that is downloaded on first choice: asked after
            // this change is said (crate::font_download).
            self.fonts.offer_pending = true;
        }
        if path == "interface.language" {
            // In the new language: what happened to the voice, then the
            // title line, so the change is heard to have worked.
            if let Some(note) = self.language_note.take() {
                said.push(' ');
                said.push_str(&note);
            }
            said.push(' ');
            said.push_str(&self.status_sentence());
        }
        Ok(said)
    }

    /// Puts a changed setting into effect: the voice, the speech pipeline,
    /// the keys, the accessibility mode, the theme, the library.
    pub(crate) fn settings_changed(&mut self, old: &Settings, path: &str) {
        let top = path.split('.').next().unwrap_or_default();
        if matches!(top, "speech" | "normalization" | "highlight") || path == "reading.math_engine"
        {
            let config = textweaver_engines::service_config(&self.settings);
            self.speech.set_normalization(self.speech_normalization());
            self.speech.set_pacing(config.pacing);
            self.speech.set_pauses(config.pauses);
            self.apply_voice_settings();
            if self.settings.speech.voice != old.speech.voice {
                self.speech.set_voice(self.settings.speech.voice.clone());
            }
            if self.settings.speech.output_device != old.speech.output_device {
                // Open outputs move to the new device on their next look.
                textweaver_engines::apply_output_device(&self.settings);
            }
        }
        if path == MIDI_INPUT {
            self.midi_input_set(old);
        }
        if path.starts_with("speech.cw") && self.settings.speech.cw != old.speech.cw {
            self.apply_cw_settings();
        }
        // The Morse learning tools' switch: off stops a round or closes
        // the tree, from any source (R6).
        self.cw_learning_changed(old, path);
        // Morse code features' switch: off stops keying, closes Morse
        // lists and moves speech off CW, from any source (beta 8, I4).
        self.cw_features_changed(old);
        if self.settings.keyboard.character_keys != old.keyboard.character_keys {
            self.keymap
                .set_character_keys(self.settings.keyboard.character_keys);
        }
        if self.settings.accessibility.mode != old.accessibility.mode {
            self.access_mode =
                crate::access::access_mode_from_setting(self.settings.accessibility.mode);
        }
        if self.settings.accessibility.mode != old.accessibility.mode
            || self.settings.gui.speak_messages != old.gui.speak_messages
        {
            // The window's two modes and its switch (W9b-f).
            self.apply_window_mode();
        }
        if self.settings.display.theme != old.display.theme {
            self.settings.display.theme_explicit = true;
            self.check_theme_name();
        }
        // Turning "Follow the system theme" on again means it: a theme
        // picked earlier (one F5) no longer stops it for good.
        if self.settings.display.follow_os_theme && !old.display.follow_os_theme {
            self.settings.display.theme_explicit = false;
        }
        if top == "highlight" || self.settings.display.theme != old.display.theme {
            self.check_reading_colors();
        }
        if self.settings.interface.language != old.interface.language {
            self.apply_interface_language();
        }
        if self.settings.library.folders != old.library.folders
            || self.settings.sync.position_policy != old.sync.position_policy
        {
            self.library_sync = Self::make_library_sync(&self.settings);
        }
    }

    /// [`Command::SetSetting`](crate::Command::SetSetting).
    pub(crate) fn set_setting_command(&mut self, path: &str, value: Value) -> Vec<Effect> {
        let mut asked = Vec::new();
        match self.set_setting(path, value) {
            Ok(said) => {
                self.tell(&said);
                if self.fonts.offer_pending && !self.confirmation_pending() {
                    asked = self.offer_font_download();
                }
            }
            Err(why) => self.error(&why),
        }
        let mut effects = self.refresh_settings_screen();
        effects.extend(asked);
        effects
    }

    /// The Settings command: the settings screen, with the settings changed
    /// last at the top.
    pub(crate) fn open_settings_screen(&mut self) -> Vec<Effect> {
        self.open_settings_screen_with(None, "settings-intro")
    }

    /// The settings screen showing the settings `scope` takes (every one
    /// for `None`), introduced by message `intro` (with `$n`).
    pub(crate) fn open_settings_screen_with(
        &mut self,
        scope: Option<fn(&str) -> bool>,
        intro: &str,
    ) -> Vec<Effect> {
        self.refresh_device_lists();
        let schema = self.settings_schema();
        self.settings_screen = Some(SettingsScreen {
            schema,
            shown: Vec::new(),
            filter: String::new(),
            editing: None,
            scope,
            recent: 0,
            open: None,
        });
        self.fill_settings_rows();
        let n = self.settings_screen.as_ref().map_or(0, |s| {
            s.shown
                .iter()
                .filter(|r| matches!(r, Row::Setting(_) | Row::Section(_)))
                .count()
                - s.recent
        });
        // The whole screen lists its sections; a view, its settings.
        let intro = if scope.is_none() {
            "settings-intro-sections"
        } else {
            intro
        };
        let msg = self.msg_args(intro, &args!["n" => n]);
        self.say_result(&msg);
        self.show_settings_list()
    }

    /// What decides which settings apply now ([`sections::applies`]): the
    /// speech engine chosen, or, when the choice is automatic, the one
    /// running, this system, and the Morse learning tools' switch.
    pub fn settings_context(&self) -> SettingsContext {
        let chosen = self.settings.speech.backend.trim();
        let cx = if chosen.is_empty() || chosen.eq_ignore_ascii_case("auto") {
            SettingsContext::with_engine(self.speech.backend_id())
        } else {
            SettingsContext::with_engine(&chosen.to_ascii_lowercase())
        };
        cx.with_learning(self.settings.speech.cw.learning)
            .with_morse(self.morse_features_shown())
    }

    /// Works out the rows of the settings screen. The whole screen lists
    /// the recently changed settings, then its sections, then All
    /// settings; an open section lists its settings that apply now; a
    /// search, a view of some settings (View, Colors) and All settings
    /// list every setting they take, applying now or not.
    fn fill_settings_rows(&mut self) {
        let c = self.catalog();
        let cx = self.settings_context();
        let recent_paths = self.settings.interface.recent_settings.clone();
        let Some(screen) = self.settings_screen.as_mut() else {
            return;
        };
        let here = Frontend::Terminal;
        let query = screen.filter.clone();
        let scope = screen.scope;
        let flat = screen.flat();
        let open = screen.open;
        let schema = &screen.schema;
        let index = |s: &Setting| schema.settings.iter().position(|x| x.path == s.path);
        let visible = |s: &Setting| s.shown_on(here) && scope.is_none_or(|f| f(&s.path));
        let mut shown: Vec<Row> = Vec::new();
        let mut recent = 0;
        if flat {
            shown.extend(
                (0..schema.settings.len())
                    .filter(|&i| {
                        let s = &schema.settings[i];
                        visible(s) && s.matches(&c, &query)
                    })
                    .map(Row::Setting),
            );
        } else if let Some(id) = open {
            shown.extend(
                schema
                    .in_section(id, &cx, here)
                    .into_iter()
                    .filter_map(index)
                    .map(Row::Setting),
            );
        } else {
            for path in recent_paths.iter().take(RECENT_SETTINGS) {
                if let Some(i) = schema
                    .settings
                    .iter()
                    .position(|s| &s.path == path && visible(s))
                {
                    shown.push(Row::Setting(i));
                }
            }
            recent = shown.len();
            shown.extend(
                schema
                    .sections_now(&cx, here)
                    .into_iter()
                    .map(|sec| Row::Section(sec.id)),
            );
            shown.push(Row::All);
        }
        screen.recent = recent;
        screen.shown = shown;
    }

    /// Records `path` as the setting changed last (the top of the settings
    /// screen), saved with the settings.
    pub(crate) fn remember_setting(&mut self, path: &str) {
        let recent = &mut self.settings.interface.recent_settings;
        recent.retain(|p| p != path);
        recent.insert(0, path.to_owned());
        recent.truncate(RECENT_SETTINGS);
        self.settings_dirty = true;
    }

    /// A section's title in the catalog's language ("Voice and speech").
    fn section_title_in(c: &Catalog, id: &str) -> String {
        let english = sections::section(id).map_or(id, |s| s.title);
        lookup(c, &format!("section-{id}"), english)
    }

    /// The settings list's title and items, for the frontend.
    fn show_settings_list(&mut self) -> Vec<Effect> {
        let cx = self.settings_context();
        let Some(screen) = self.settings_screen.as_ref() else {
            return vec![Effect::Redraw];
        };
        let tree = json(&self.settings);
        let c = self.cat();
        let here = Frontend::Terminal;
        let flat = screen.flat();
        let items: Vec<String> = screen
            .shown
            .iter()
            .enumerate()
            .map(|(row, r)| match *r {
                Row::Setting(i) => {
                    let s = &screen.schema.settings[i];
                    let v = get(&tree, &s.path).cloned().unwrap_or(Value::Null);
                    let (label, value) = (s.label_in(c), s.describe_in(c, &v));
                    let mut line = if crate::colors::is_color_setting(&s.path) {
                        self.color_row(c, &label, &value, &s.path)
                    } else {
                        c.fmt("settings-item", &args!["label" => label, "value" => value])
                    };
                    if flat && let Err(why) = sections::applies(&s.path, &cx) {
                        line = c.fmt(
                            "settings-item-not-now",
                            &args!["item" => line, "why" => why.message_in(c)],
                        );
                    }
                    if row < screen.recent {
                        c.fmt("settings-item-recent", &args!["item" => line])
                    } else {
                        line
                    }
                }
                Row::Section(id) => c.fmt(
                    "settings-section-row",
                    &args![
                        "section" => Self::section_title_in(c, id),
                        "n" => screen.schema.in_section(id, &cx, here).len()
                    ],
                ),
                Row::All => c.fmt(
                    "settings-all-row",
                    &args!["n" => screen.schema.all_on(here).count()],
                ),
            })
            .collect();
        let title = if !screen.filter.is_empty() {
            c.fmt(
                "settings-title-matching",
                &args!["filter" => screen.filter.as_str()],
            )
        } else if let Some(id) = screen.open {
            let section = if id == ALL {
                c.tr("settings-all")
            } else {
                Self::section_title_in(c, id)
            };
            c.fmt("settings-title-section", &args!["section" => section])
        } else {
            c.tr("settings-title")
        };
        self.list = Some(ListKind::Settings);
        vec![Effect::ShowList { title, items }]
    }

    /// Enter or Right on a section's row (or All settings): opens it, on
    /// its first setting, and says what it holds.
    fn open_settings_section(&mut self, id: &'static str) -> Vec<Effect> {
        let c = self.catalog();
        let Some(screen) = self.settings_screen.as_mut() else {
            return vec![Effect::Redraw];
        };
        screen.open = Some(id);
        screen.filter.clear();
        self.fill_settings_rows();
        let n = self.settings_screen.as_ref().map_or(0, |s| s.shown.len());
        let msg = if id == ALL {
            c.fmt("settings-all-opened", &args!["n" => n])
        } else {
            c.fmt(
                "settings-section-opened",
                &args!["section" => Self::section_title_in(&c, id), "n" => n],
            )
        };
        self.say_result(&msg);
        self.pending_list_focus = Some(0);
        self.show_settings_list()
    }

    /// Escape on the settings screen while a section (or All settings) is
    /// open: back to the sections, on that section's row. `None` when the
    /// sections are showing, or a view of some settings, and Escape
    /// closes the screen.
    pub(crate) fn settings_back(&mut self) -> Option<Vec<Effect>> {
        if self.list != Some(ListKind::Settings) {
            return None;
        }
        let screen = self.settings_screen.as_mut()?;
        if screen.scope.is_some() {
            return None;
        }
        let id = screen.open.take()?;
        screen.filter.clear();
        self.fill_settings_rows();
        let at = self.settings_screen.as_ref().and_then(|s| {
            s.shown.iter().position(|r| match r {
                Row::All => id == ALL,
                Row::Section(x) => *x == id,
                Row::Setting(_) => false,
            })
        });
        self.pending_list_focus = Some(at.unwrap_or(0));
        let msg = self.msg("settings-back");
        self.say_dialog(&msg);
        Some(self.show_settings_list())
    }

    /// The list again after a change, when the screen is open.
    fn refresh_settings_screen(&mut self) -> Vec<Effect> {
        if self.settings_screen.is_some() && self.list == Some(ListKind::Settings) {
            // Morse code features turned on or off show or hide every
            // Morse setting: the screen's copy of the schema is taken
            // again when it no longer agrees with the switch.
            let morse = self.morse_features_shown();
            let stale = self.settings_screen.as_ref().is_some_and(|s| {
                s.schema
                    .get("speech.cw.wpm")
                    .is_some_and(|w| w.internal == morse)
            });
            if stale {
                let schema = self.settings_schema();
                if let Some(screen) = self.settings_screen.as_mut() {
                    screen.schema = schema;
                }
            }
            // A change can change what applies (a new speech engine), so
            // an open section is worked out again, and a new count said.
            let before = self.settings_screen.as_ref().map_or(0, |s| s.shown.len());
            self.fill_settings_rows();
            let section = self
                .settings_screen
                .as_ref()
                .filter(|s| !s.flat())
                .and_then(|s| s.open.map(|id| (id, s.shown.len())));
            if let Some((id, n)) = section
                && n != before
            {
                let c = self.catalog();
                let msg = c.fmt(
                    "settings-section-now",
                    &args!["section" => Self::section_title_in(&c, id), "n" => n],
                );
                self.tell(&msg);
            }
            self.show_settings_list()
        } else {
            vec![Effect::Redraw]
        }
    }

    /// Escape on the settings screen.
    pub(crate) fn close_settings_screen(&mut self) {
        self.settings_screen = None;
        let msg = self.msg("settings-closed");
        self.say_closed(
            &msg,
            textweaver_a11y::Verbosity::Low,
            textweaver_a11y::Importance::Dialog,
        );
    }

    /// The filter of the settings screen, when it is showing.
    pub(crate) fn settings_filter(&self) -> Option<&str> {
        match (&self.list, &self.settings_screen) {
            (Some(ListKind::Settings), Some(s)) => Some(&s.filter),
            _ => None,
        }
    }

    /// The settings screen's filter changed to `query`.
    pub(crate) fn filter_settings(&mut self, query: String) -> Vec<Effect> {
        let c = self.catalog();
        let Some(screen) = self.settings_screen.as_mut() else {
            return vec![Effect::Redraw];
        };
        screen.filter = query.clone();
        self.fill_settings_rows();
        let n = self.settings_screen.as_ref().map_or(0, |s| {
            s.shown
                .iter()
                .filter(|r| matches!(r, Row::Setting(_)))
                .count()
                - s.recent
        });
        let msg = if query.trim().is_empty() {
            c.fmt("settings-filter-cleared", &args!["n" => n])
        } else if n == 0 {
            c.fmt("settings-filter-none", &args!["query" => query.as_str()])
        } else {
            c.fmt("settings-filter-match", &args!["n" => n])
        };
        self.tell(&msg);
        self.show_settings_list()
    }

    /// The setting shown as item `n`.
    fn shown_setting(&self, n: usize) -> Option<(usize, Setting)> {
        let screen = self.settings_screen.as_ref()?;
        let Row::Setting(i) = *screen.shown.get(n)? else {
            return None;
        };
        Some((i, screen.schema.settings[i].clone()))
    }

    /// The section shown as item `n` (or [`ALL`]), when it is one.
    fn shown_section(&self, n: usize) -> Option<&'static str> {
        match self.settings_screen.as_ref()?.shown.get(n)? {
            Row::Section(id) => Some(id),
            Row::All => Some(ALL),
            Row::Setting(_) => None,
        }
    }

    /// F1 on a section's row: what it holds, and that Enter opens it.
    fn say_section_help(&mut self, id: &'static str) -> Vec<Effect> {
        let cx = self.settings_context();
        let c = self.catalog();
        let n = self.settings_screen.as_ref().map_or(0, |s| {
            if id == ALL {
                s.schema.all_on(Frontend::Terminal).count()
            } else {
                s.schema.in_section(id, &cx, Frontend::Terminal).len()
            }
        });
        let section = if id == ALL {
            c.tr("settings-all")
        } else {
            Self::section_title_in(&c, id)
        };
        let msg = c.fmt(
            "settings-section-help",
            &args!["section" => section, "n" => n],
        );
        self.tell(&msg);
        vec![Effect::Redraw]
    }

    /// Keys the settings screen handles itself: Left, Right, Enter,
    /// Delete. `None` leaves the key to the list.
    pub(crate) fn settings_list_key(&mut self, key: ListKey) -> Option<Vec<Effect>> {
        if self.list != Some(ListKind::Settings) {
            return None;
        }
        let n = self.list_model.as_ref().map_or(0, |l| l.selected);
        if let Some(id) = self.shown_section(n) {
            return match key {
                ListKey::Right | ListKey::Enter => Some(self.open_settings_section(id)),
                ListKey::Left | ListKey::Delete => Some(vec![Effect::Redraw]),
                ListKey::Introduce => Some(self.say_section_help(id)),
                _ => None,
            };
        }
        match key {
            ListKey::Left | ListKey::Right => Some(self.step_setting(n, key == ListKey::Right)),
            ListKey::Enter => Some(self.choose_setting(n)),
            ListKey::Delete => Some(self.reset_setting(n)),
            ListKey::Introduce => Some(self.say_setting_help(n)),
            _ => None,
        }
    }

    /// Delete on item `n`: the setting's default comes back, named
    /// ("Rate back to its default, 200 words per minute.").
    fn reset_setting(&mut self, n: usize) -> Vec<Effect> {
        let Some((_, s)) = self.shown_setting(n) else {
            return vec![Effect::Redraw];
        };
        // Forgetting every key's saved settings asks first (D9).
        if self.reset_asks_first(&s.path) {
            self.pending_list_focus = Some(n);
            self.ask_forget_cw_profiles();
            return vec![Effect::Redraw];
        }
        self.reset_setting_now(&s);
        self.pending_list_focus = Some(n);
        self.refresh_settings_screen()
    }

    /// True when putting the setting at `path` back to its default asks
    /// y or n first: "CW settings saved per key" while it holds any (D9).
    pub fn reset_asks_first(&self, path: &str) -> bool {
        path == CW_PROFILES && !self.settings.speech.cw.profiles.is_empty()
    }

    /// Asks before every key's saved keying settings are forgotten:
    /// "Forget the settings saved per key? y or n". A yes forgets them and
    /// says so as Delete does; a no keeps them.
    pub fn ask_forget_cw_profiles(&mut self) {
        self.pending_cw_profiles_reset = true;
        let question = self.msg("cw-profiles-forget-question");
        self.ask(&question);
    }

    /// The answer to [`ask_forget_cw_profiles`](Self::ask_forget_cw_profiles).
    pub(crate) fn confirm_cw_profiles_reset(
        &mut self,
        answer: crate::command::Confirm,
    ) -> Vec<Effect> {
        use crate::command::Confirm;
        match answer {
            Confirm::Repeat => {
                let question = self.msg("cw-profiles-forget-question");
                self.ask(&question);
                vec![Effect::Redraw]
            }
            Confirm::No => {
                self.pending_cw_profiles_reset = false;
                let msg = self.msg("common-kept");
                self.tell(&msg);
                self.refresh_settings_screen()
            }
            Confirm::Yes => {
                self.pending_cw_profiles_reset = false;
                if let Some(s) = self.settings_schema().get(CW_PROFILES).cloned() {
                    self.reset_setting_now(&s);
                }
                self.refresh_settings_screen()
            }
        }
    }

    /// Puts `s` back to its default and says so ("Rate back to its
    /// default, 200 words per minute."), or says why it cannot be.
    fn reset_setting_now(&mut self, s: &Setting) {
        match self.set_setting(&s.path, Value::Null) {
            Ok(_) => {
                let c = self.catalog();
                let now = self.setting_value(&s.path).unwrap_or(Value::Null);
                let msg = c.fmt(
                    "settings-reset",
                    &args!["label" => s.label_in(&c), "value" => s.describe_in(&c, &now)],
                );
                self.tell(&msg);
            }
            Err(why) => self.error(&why),
        }
    }

    /// F1 on item `n`: the setting's value, its default, and its help.
    fn say_setting_help(&mut self, n: usize) -> Vec<Effect> {
        let Some((_, s)) = self.shown_setting(n) else {
            return self.repeat_list_introduction();
        };
        let c = self.catalog();
        let now = self.setting_value(&s.path).unwrap_or(Value::Null);
        let msg = c.fmt(
            "settings-row-help",
            &args![
                "label" => s.label_in(&c),
                "value" => s.describe_in(&c, &now),
                "default" => s.describe_in(&c, &s.default),
                "help" => s.help_in(&c)
            ],
        );
        self.tell(&msg);
        vec![Effect::Redraw]
    }

    /// Left or Right on item `n`.
    fn step_setting(&mut self, n: usize, forward: bool) -> Vec<Effect> {
        let Some((_, s)) = self.shown_setting(n) else {
            return vec![Effect::Redraw];
        };
        let now = self.setting_value(&s.path).unwrap_or(Value::Null);
        match s.stepped(&now, forward) {
            Some(v) if v == now => {
                self.speech.earcon(textweaver_speech::Earcon::Boundary);
                let id = if forward {
                    "settings-largest"
                } else {
                    "settings-smallest"
                };
                let msg = self.msg_args(id, &args!["value" => s.describe_in(self.cat(), &now)]);
                self.tell(&msg);
                vec![Effect::Redraw]
            }
            Some(v) => self.set_setting_command(&s.path, v),
            None => {
                let msg = self.msg_args(
                    "settings-press-enter",
                    &args!["label" => s.label_in(self.cat())],
                );
                self.tell(&msg);
                vec![Effect::Redraw]
            }
        }
    }

    /// Enter on item `n` (or [`Command::Choose`](crate::Command::Choose)
    /// from a GUI or JSON-RPC): turns a switch on or off, takes the next
    /// choice, or asks for a new value.
    pub(crate) fn choose_setting(&mut self, n: usize) -> Vec<Effect> {
        // `choose` took the list kind; the screen stays.
        self.list = Some(ListKind::Settings);
        if let Some(id) = self.shown_section(n) {
            return self.open_settings_section(id);
        }
        let Some((i, s)) = self.shown_setting(n) else {
            return vec![Effect::Redraw];
        };
        let now = self.setting_value(&s.path).unwrap_or(Value::Null);
        // The list is shown again on the same item (a `Choose` from a GUI
        // or JSON-RPC closed it).
        let keep_focus = matches!(
            s.kind,
            SettingKind::Toggle | SettingKind::Table | SettingKind::Choice { open: false, .. }
        );
        if keep_focus {
            self.pending_list_focus = Some(n);
        }
        match &s.kind {
            SettingKind::Toggle => {
                self.set_setting_command(&s.path, Value::Bool(!now.as_bool().unwrap_or(false)))
            }
            SettingKind::Choice { open: false, .. } => match s.stepped(&now, true) {
                Some(v) => self.set_setting_command(&s.path, v),
                None => self.show_settings_list(),
            },
            SettingKind::Table => {
                let msg = self.msg_args(
                    "settings-table-item",
                    &args!["label" => s.label_in(self.cat()), "value" => s.describe_in(self.cat(), &now)],
                );
                self.tell(&msg);
                self.show_settings_list()
            }
            _ => {
                if let Some(screen) = self.settings_screen.as_mut() {
                    screen.editing = Some((i, n));
                }
                self.list = None;
                let mut effects = self.prompt(PromptPurpose::SettingValue);
                let current = self.setting_edit_text(&s, &now);
                let c = self.catalog();
                let msg = c.fmt(
                    "settings-editing",
                    &args![
                        "label" => s.label_in(&c),
                        "value" => s.describe_in(&c, &now),
                        "help" => s.short_help_in(&c)
                    ],
                );
                self.tell(&msg);
                if let Some(Effect::Prompt { label, .. }) = effects.first_mut() {
                    *label = format!("{} ({})", label, s.label_in(&c));
                }
                self.pending_prompt_text = Some(current);
                effects
            }
        }
    }

    /// The answer to the new-value prompt.
    pub(crate) fn answer_setting_value(&mut self, text: &str) -> Vec<Effect> {
        let Some((i, item)) = self.settings_screen.as_mut().and_then(|s| s.editing.take()) else {
            return vec![Effect::Redraw];
        };
        self.pending_list_focus = Some(item);
        let Some(s) = self
            .settings_screen
            .as_ref()
            .map(|screen| screen.schema.settings[i].clone())
        else {
            return vec![Effect::Redraw];
        };
        let now = self.setting_value(&s.path).unwrap_or(Value::Null);
        // An empty entry clears an optional text, and chooses a number's
        // named first step ("same as character speed").
        let may_unset = matches!(
            s.kind,
            SettingKind::Text { optional: true } | SettingKind::Number { first: Some(_), .. }
        );
        let shown = self.setting_edit_text(&s, &now);
        if text.trim() == shown.trim() || (text.trim().is_empty() && !may_unset) {
            let msg = self.msg("common-kept");
            self.note(&msg);
            return self.show_settings_list();
        }
        match s.parse_in(self.cat(), text) {
            Ok(v) => {
                let said = self.set_setting(&s.path, v);
                match said {
                    Ok(m) => self.tell(&m),
                    Err(why) => self.error(&why),
                }
            }
            Err(why) => self.error(&why),
        }
        self.show_settings_list()
    }

    /// Cancelling the new-value prompt goes back to the list.
    pub(crate) fn cancel_setting_value(&mut self) -> Vec<Effect> {
        if let Some((_, item)) = self.settings_screen.as_mut().and_then(|s| s.editing.take()) {
            self.pending_list_focus = Some(item);
        }
        let msg = self.msg("common-kept");
        self.note(&msg);
        self.show_settings_list()
    }
}

/// What to add when a setting takes effect only later: a message id.
fn restart_note(path: &str) -> Option<&'static str> {
    match path {
        "speech.backend"
        | "speech.eci.dictionaries"
        | "speech.eci.library"
        | "speech.eci.code_factory"
        | "speech.sapi.onecore"
        | "speech.apple.backend"
        | "speech.dectalk.library"
        | "speech.espeak.helper"
        | "speech.piper.voices"
        | "speech.piper.voice"
        | "speech.piper.phonemizer" => Some("settings-restart-speech"),
        "keyboard.preset"
        | "keyboard.digit_row"
        | "gui.announce"
        | "gui.graphics"
        | "display.follow_os_theme" => Some("settings-next-start"),
        _ => None,
    }
}

#[cfg(test)]
#[path = "settings_devices_tests.rs"]
mod device_tests;

#[cfg(test)]
mod tests {
    /// A setting whose help says a change waits for the next start or a
    /// restart says so when it is changed, and a setting that says so when
    /// changed has a help that says it too.
    #[test]
    fn restart_notes_match_the_helps() {
        let mut bad = Vec::new();
        for info in super::INFO {
            let help = info.help.to_lowercase();
            let says = help.contains("next start") || help.contains("restart");
            let noted = super::restart_note(info.path).is_some();
            if says != noted {
                bad.push(format!("{}: help {says}, note {noted}", info.path));
            }
        }
        assert!(bad.is_empty(), "restart notes and helps differ: {bad:?}");
    }

    #[test]
    fn the_short_help_is_the_first_sentence() {
        assert_eq!(first_sentence("One. Two."), "One.");
        assert_eq!(
            first_sentence("From 25 to 90. 0 fills it."),
            "From 25 to 90."
        );
        assert_eq!(
            first_sentence("Codes, z. B. deu. Leer."),
            "Codes, z. B. deu."
        );
        assert_eq!(
            first_sentence("Such as e.g. this. More."),
            "Such as e.g. this."
        );
        assert_eq!(first_sentence("Which one. ocrs or not."), "Which one.");
        assert_eq!(first_sentence("Only one."), "Only one.");
    }

    use super::*;

    /// Every way to key has a row, in the section of keys, with "Keying
    /// now" first (the sources spec's R54 and R55).
    #[test]
    fn every_source_has_a_row() {
        let app = App::new(crate::AppConfig::for_tests());
        let schema = app.settings_schema();
        let keys: Vec<&str> = schema
            .settings
            .iter()
            .filter(|s| s.section_id == sections::KEYS_SECTION)
            .map(|s| s.path.as_str())
            .collect();
        for path in [
            "speech.cw.keys_preset",
            "speech.cw.keys_dit",
            "speech.cw.keys_dah",
            "speech.cw.keys_straight",
            "speech.cw.mouse_keying",
            "speech.cw.midi_input",
        ] {
            assert!(keys.contains(&path), "{path} is not with the keys");
        }
        let ids = sections::paths_now(sections::KEYS_SECTION, &sections::SettingsContext::any());
        assert_eq!(ids.first().copied(), Some(KEYING_NOW), "{ids:?}");
    }

    /// The keying speed is a number from 5 to 60, by 1 (the keyer spec's
    /// request 4), with "same as character speed" before 5, and 12 by
    /// default (K1). The sidetone level has "same as CW volume" before 0.
    #[test]
    fn the_keying_speed_steps_within_5_to_60() {
        let schema = SettingsSchema::generate();
        let s = schema.get("speech.cw.keying_wpm").unwrap();
        let SettingKind::Number {
            min,
            max,
            step,
            unit,
            ref first,
        } = s.kind
        else {
            panic!("not a number: {:?}", s.kind);
        };
        assert_eq!((min, max, step, unit), (5.0, 60.0, 1.0, "words per minute"));
        let first = first.as_ref().expect("a named first step");
        assert_eq!(first.value, serde_json::json!("same"));
        assert_eq!(first.label, "same as character speed");
        assert_eq!(s.default, serde_json::json!(12));
        assert_eq!(s.describe(&serde_json::json!(12)), "12 words per minute");
        let level = schema.get("speech.cw.sidetone_level").unwrap();
        assert_eq!(level.default, serde_json::json!("same"));
        assert_eq!(level.describe(&level.default), "same as CW tone level");
        assert_eq!(level.describe(&serde_json::json!(40)), "40 percent");
        assert_eq!(
            level.stepped(&serde_json::json!(0), false),
            Some(serde_json::json!("same"))
        );
    }

    /// The RSVP rate takes on screen exactly the range the engine keeps a
    /// saved rate in: each end is a rate the engine uses as written, one
    /// past it is clamped to it, and the store keeps either end unchanged.
    /// Before, the screen stopped at 60 while the file and the engine
    /// took 50.
    #[test]
    fn the_rsvp_rate_range_is_the_engines() {
        let schema = SettingsSchema::generate();
        let s = schema.get("reading_aids.rsvp.wpm").unwrap();
        let SettingKind::Number { min, max, unit, .. } = s.kind else {
            panic!("not a number: {:?}", s.kind);
        };
        assert_eq!(unit, "words per minute");
        let clamped = |wpm: u32| {
            textweaver_aids::rsvp::RsvpSettings {
                wpm,
                ..Default::default()
            }
            .clamped_wpm()
        };
        for (end, past) in [(min, min - 1.0), (max, max + 1.0)] {
            assert_eq!(end.fract(), 0.0, "{end}");
            let end = end as u32;
            assert_eq!(clamped(end), end, "the engine changes {end}");
            assert_eq!(clamped(past as u32), end, "the engine takes {past}");
            let mut back = Settings::default();
            back.reading_aids.rsvp.wpm = end;
            back.validate();
            assert_eq!(back.reading_aids.rsvp.wpm, end, "the store changes {end}");
        }
    }

    /// "Keying now" is shown and never set: a change says the row again,
    /// changes nothing, and it reads "off" while keying is off.
    #[test]
    fn keying_now_is_said_again_and_never_saved() {
        let mut config = crate::AppConfig::for_tests();
        crate::testing::morse_features_on(&mut config.settings);
        let mut app = App::new(config);
        let before = app.settings.clone();
        assert_eq!(
            app.setting_value(KEYING_NOW),
            Some(Value::String("off".into()))
        );
        let said = app
            .set_setting(KEYING_NOW, Value::from("mouse"))
            .expect("said again, not refused");
        assert!(said.starts_with("Keying now"), "{said}");
        assert_eq!(app.settings, before);
        assert!(get(&json(&app.settings), KEYING_NOW).is_none());
    }

    /// An own key's name that is not a key is kept, and said with the fact
    /// first (the sources spec's R20).
    #[test]
    fn an_own_key_that_is_not_a_key_says_so() {
        let mut app = App::new(crate::AppConfig::for_tests());
        let said = app
            .set_setting("speech.cw.keys_dit", Value::from("Banana"))
            .unwrap();
        assert!(said.contains("Morse key not known: Banana"), "{said}");
        assert_eq!(app.settings.speech.cw.keys_dit, "Banana");
        let said = app
            .set_setting("speech.cw.keys_dah", Value::from("CapsLock"))
            .unwrap();
        assert!(said.contains("Morse key refused: CapsLock"), "{said}");
        let said = app
            .set_setting("speech.cw.keys_straight", Value::from("KeyQ"))
            .unwrap();
        assert!(!said.contains("Morse key"), "{said}");
        // The same key twice says so.
        let said = app
            .set_setting("speech.cw.keys_dah", Value::from("KeyQ"))
            .unwrap();
        assert!(said.contains("Morse key chosen twice: KeyQ"), "{said}");
    }

    /// Every key of `settings.toml` has an [`INFO`] entry, and every entry
    /// names a key that exists.
    /// Every label, help, section, choice, and unit shown on the settings
    /// screen is in en.ftl, as INFO words it, so the catalog cannot drift
    /// from the schema (W4d).
    #[test]
    fn english_catalog_matches_the_schema() {
        let c = Catalog::english();
        for s in SettingsSchema::generate().visible() {
            let id = format!("setting-{}", slug(&s.path));
            assert!(c.has(&id), "en.ftl has no {id}");
            assert_eq!(s.label_in(&c), s.label, "{id}");
            assert_eq!(s.help_in(&c), s.help, "{id}-help");
            assert_eq!(s.section_in(&c), s.section, "{}", s.path);
            match &s.kind {
                SettingKind::Choice { choices, .. } => {
                    for x in choices {
                        assert_eq!(
                            s.choice_label_in(&c, x),
                            x.label,
                            "{} {:?}",
                            s.path,
                            x.value
                        );
                    }
                }
                SettingKind::Number { unit, .. } if !unit.is_empty() => {
                    assert!(c.has(&format!("settings-unit-{}", slug(unit))), "{unit}");
                }
                _ => {}
            }
        }
        // Spanish on the settings screen, and a Spanish answer is taken.
        let es = Catalog::builtin("es").unwrap();
        let schema = SettingsSchema::generate();
        let toggle = schema.get("speech.auto_play").unwrap();
        assert_eq!(
            toggle.parse_in(&es, &es.tr("common-on")),
            Ok(Value::Bool(true))
        );
        assert_eq!(slug("reading_aids.rsvp.wpm"), "reading-aids-rsvp-wpm");
        assert_eq!(value_key(&Value::Bool(true)), "true");
    }

    /// Every setting a screen shows is in exactly one section, every
    /// path a section names is a setting, and the ones textweaver keeps
    /// for itself are in none.
    #[test]
    fn every_setting_is_in_exactly_one_section() {
        let schema = SettingsSchema::generate();
        for s in &schema.settings {
            let homes = sections::SECTIONS
                .iter()
                .filter(|sec| sec.paths.contains(&s.path.as_str()))
                .count();
            if s.internal {
                assert_eq!(homes, 0, "{} is kept by textweaver", s.path);
                assert_eq!(s.section_id, sections::INTERNAL_SECTION);
            } else {
                assert_eq!(
                    homes, 1,
                    "{} must be in exactly one section of SECTIONS in crates/textweaver-app/src/settings_sections.rs",
                    s.path
                );
            }
        }
        for sec in sections::SECTIONS {
            for p in sec.paths {
                let s = schema
                    .get(p)
                    .unwrap_or_else(|| panic!("{p} is not a setting"));
                assert_eq!(s.section_id, sec.id, "{p}");
                assert_eq!(s.section, sec.title, "{p}");
            }
        }
        // The schema lists them section by section.
        let order: Vec<usize> = schema
            .visible()
            .map(|s| sections::home_of(&s.path).unwrap().0)
            .collect();
        assert!(order.windows(2).all(|w| w[0] <= w[1]), "{order:?}");
    }

    /// The contexts the tests try: each engine on each system.
    fn contexts() -> Vec<SettingsContext> {
        let engines = [
            "eci", "sapi", "espeak", "speechd", "nsspeech", "avspeech", "dectalk", "omnivox",
            "piper", "cw", "null",
        ];
        let mut out = vec![SettingsContext::any()];
        for os in [
            sections::Os::Windows,
            sections::Os::MacOs,
            sections::Os::Other,
        ] {
            for e in engines {
                out.push(SettingsContext::on(e, os));
            }
        }
        out
    }

    /// Every section is short enough to scan, with any engine on any
    /// system, in either frontend; none is empty in the reference.
    #[test]
    fn sections_are_short() {
        let schema = SettingsSchema::generate();
        for cx in contexts().iter().skip(1) {
            for here in [Frontend::Terminal, Frontend::Window] {
                for sec in sections::SECTIONS {
                    let n = schema.in_section(sec.id, cx, here).len();
                    assert!(
                        n <= 15,
                        "{} has {n} settings with {cx:?} in {here:?}",
                        sec.title
                    );
                }
            }
        }
        for sec in sections::SECTIONS {
            assert!(!sec.paths.is_empty(), "{}", sec.title);
        }
    }

    /// The terminal reader and the textweaver app list the same sections
    /// in the same order, whatever the engine.
    #[test]
    fn both_frontends_list_the_same_sections() {
        let schema = SettingsSchema::generate();
        for cx in contexts() {
            let ids = |here| {
                schema
                    .sections_now(&cx, here)
                    .into_iter()
                    .map(|s| s.id)
                    .collect::<Vec<_>>()
            };
            assert_eq!(ids(Frontend::Terminal), ids(Frontend::Window), "{cx:?}");
        }
    }

    /// Voice and speech holds the engine's own settings: no voice with
    /// CW, CW's sound and prosigns with it, Eloquence's options only with
    /// Eloquence.
    #[test]
    fn voice_and_speech_follows_the_engine() {
        let schema = SettingsSchema::generate();
        let paths = |cx: &SettingsContext, id: &str| {
            schema
                .in_section(id, cx, Frontend::Terminal)
                .into_iter()
                .map(|s| s.path.as_str())
                .collect::<Vec<_>>()
        };
        let cw = SettingsContext::on("cw", sections::Os::Windows);
        let voice = paths(&cw, "voice");
        assert_eq!(
            voice,
            [
                "speech.backend",
                "speech.cw.wpm",
                "speech.cw.effective_wpm",
                "speech.cw.tone_hz",
                "speech.cw.volume",
                "speech.volume",
                "speech.cw.prosigns",
                "speech.cw.status_line",
                "speech.output_device",
                sections::MORSE_SWITCH,
            ]
        );
        assert!(!paths(&cw, "morse").contains(&"speech.cw.wpm"));
        let eci = SettingsContext::on("eci", sections::Os::Windows);
        let voice = paths(&eci, "voice");
        assert!(voice.contains(&"speech.voice") && voice.contains(&"speech.eci.library"));
        // The one switch for every Morse feature (beta 8) is in Voice and
        // speech with every engine; no other Morse setting is.
        assert_eq!(voice.last(), Some(&sections::MORSE_SWITCH));
        assert!(!voice.iter().any(|p| sections::morse_row(p)));
        assert!(!voice.contains(&"speech.sapi.onecore"));
        assert!(paths(&eci, "morse").contains(&"speech.cw.wpm"));
        let sapi_linux = SettingsContext::on("sapi", sections::Os::Other);
        assert!(!paths(&sapi_linux, "voice").contains(&"speech.sapi.onecore"));
    }

    #[test]
    fn the_schema_covers_every_setting() {
        let defaults = json(&Settings::default());
        let tables: Vec<&str> = INFO
            .iter()
            .filter(|i| matches!(i.kind, InfoKind::Table))
            .map(|i| i.path)
            .collect();
        let mut found = Vec::new();
        leaves("", &defaults, &tables, &mut found);
        let missing: Vec<&str> = found
            .iter()
            .map(|(p, _)| p.as_str())
            .filter(|p| !INFO.iter().any(|i| i.path == *p))
            .collect();
        assert!(
            missing.is_empty(),
            "settings with no label or help; add them to INFO in crates/textweaver-app/src/settings_schema.rs: {missing:?}"
        );
        let stale: Vec<&str> = INFO
            .iter()
            .map(|i| i.path)
            .filter(|p| !found.iter().any(|(f, _)| f == p))
            .collect();
        assert!(
            stale.is_empty(),
            "INFO entries for keys the store no longer has: {stale:?}"
        );
        for i in INFO {
            assert!(!i.label.is_empty() && !i.help.is_empty(), "{}", i.path);
            assert!(
                i.help.ends_with('.'),
                "help reads as a sentence: {}",
                i.path
            );
        }
    }

    /// Every default is inside its range and is one of its choices.
    #[test]
    fn defaults_fit_their_kinds() {
        let schema = SettingsSchema::generate();
        for s in &schema.settings {
            match (&s.kind, &s.default) {
                (SettingKind::Number { min, max, .. }, Value::Number(n)) => {
                    let n = n.as_f64().unwrap_or_default();
                    assert!(*min <= n && n <= *max, "{} default {n}", s.path);
                }
                (
                    SettingKind::Choice {
                        choices,
                        open: false,
                    },
                    v,
                ) => {
                    assert!(
                        choices.iter().any(|c| &c.value == v),
                        "{} default {v} is not a choice",
                        s.path
                    );
                }
                (SettingKind::Toggle, v) => assert!(v.is_boolean(), "{}", s.path),
                _ => {}
            }
        }
    }

    /// Every number's range is the store's: a value one step (or a hundred
    /// steps) past either end that the store's `validate` corrects comes
    /// back as the schema's
    /// bound (a clamp) or the default (a reset, as for the MIDI channel),
    /// so the screen and the store can never disagree on a limit. A value
    /// the key's type cannot hold (below zero or above 65,535 for a port)
    /// is refused by the type itself, which is a bound too. Many keys are
    /// not range-checked by the store at all; they pass unchanged.
    #[test]
    fn number_ranges_are_the_stores() {
        /// Ranges the screen keeps narrower than the store on purpose,
        /// each with its reason.
        const NARROWER_ON_SCREEN: &[(&str, &str)] = &[(
            "reading_aids.font.size_pt",
            "the dialog and the size keys stop at 72 points; settings.toml takes up to 144 (docs/reading-aids.md)",
        )];
        let schema = SettingsSchema::generate();
        let mut wrong = Vec::new();
        for s in &schema.settings {
            let SettingKind::Number { min, max, step, .. } = s.kind else {
                continue;
            };
            if NARROWER_ON_SCREEN.iter().any(|(p, _)| *p == s.path) {
                continue;
            }
            let probes = [
                (max + step, max),
                (max + 100.0 * step, max),
                (min - step, min),
                (min - 100.0 * step, min),
            ];
            for (past, bound) in probes {
                let mut tree = json(&Settings::default());
                set(&mut tree, &s.path, number_value(past, step, &s.default));
                let Ok(mut back) = serde_json::from_value::<Settings>(Value::Object(tree)) else {
                    continue;
                };
                back.validate();
                let got = get(&json(&back), &s.path).and_then(Value::as_f64);
                let near =
                    |want: f64| got.is_some_and(|g| (g - want).abs() <= 1e-4 * want.abs().max(1.0));
                let default = s.default.as_f64();
                if !near(past) && !near(bound) && !default.is_some_and(near) {
                    wrong.push(format!("{} = {past}: {got:?}, not {bound}", s.path));
                }
            }
        }
        assert!(
            wrong.is_empty(),
            "the schema and the store disagree: {wrong:#?}"
        );
    }

    /// Every choice is a value the store accepts.
    #[test]
    fn every_choice_deserializes() {
        let schema = SettingsSchema::generate();
        for s in &schema.settings {
            let SettingKind::Choice { choices, .. } = &s.kind else {
                continue;
            };
            for c in choices {
                let mut tree = json(&Settings::default());
                set(&mut tree, &s.path, c.value.clone());
                let back: Settings = serde_json::from_value(Value::Object(tree))
                    .unwrap_or_else(|e| panic!("{} = {}: {e}", s.path, c.value));
                let again = json(&back);
                assert_eq!(get(&again, &s.path), Some(&c.value), "{}", s.path);
            }
        }
    }

    /// Every number without a named first step behaves as before the
    /// named step existed: no `first` in its JSON, no text default, an
    /// empty entry refused, Left at the smallest value stays there, and
    /// its edit text is the number.
    #[test]
    fn plain_numbers_are_unchanged_by_the_named_step() {
        let schema = SettingsSchema::generate();
        let mut seen = 0;
        for s in &schema.settings {
            let SettingKind::Number {
                min, first: None, ..
            } = &s.kind
            else {
                continue;
            };
            seen += 1;
            let json = s.to_json();
            assert!(json.get("first").is_none(), "{}", s.path);
            assert!(!s.default.is_string(), "{}", s.path);
            assert!(s.parse("").is_err(), "{}", s.path);
            assert!(!s.is_first_step(&s.default), "{}", s.path);
            if *min > f64::MIN {
                let low = serde_json::json!(*min);
                let stepped = s.stepped(&low, false).and_then(|v| v.as_f64());
                assert_eq!(stepped, Some(*min), "{}", s.path);
                assert_eq!(s.edit_text(&low), plain(&low), "{}", s.path);
            }
        }
        assert!(seen > 50, "{seen}");
    }

    /// A number with a named first step: its name read, typed and
    /// stepped to, with nothing wrapping, and its JSON naming it.
    #[test]
    fn a_named_first_step_reads_types_and_steps() {
        let s = Setting {
            path: "speech.cw.keying_wpm".into(),
            section: "Morse code",
            section_id: "morse",
            label: "Test",
            help: "",
            kind: kind_of(
                InfoKind::NumberOr(
                    5.0,
                    60.0,
                    1.0,
                    "words per minute",
                    "same",
                    "same as character speed",
                ),
                &serde_json::json!(12),
            ),
            default: serde_json::json!(12),
            internal: false,
            frontend: Frontend::Both,
        };
        let same = serde_json::json!("same");
        assert_eq!(s.describe(&same), "same as character speed");
        assert_eq!(s.describe(&serde_json::json!(12)), "12 words per minute");
        assert!(s.is_first_step(&same));
        // Typed: empty, the value or the name; a number in range.
        for t in ["", "same", "Same as character speed"] {
            assert_eq!(s.parse(t), Ok(same.clone()), "{t:?}");
        }
        assert_eq!(s.parse("14"), Ok(serde_json::json!(14)));
        assert!(s.parse("4").is_err());
        assert!(s.parse("fast").unwrap_err().contains("Leave it empty for"));
        assert_eq!(s.edit_text(&same), "");
        // Stepped: never wraps.
        assert_eq!(s.stepped(&same, false), Some(same.clone()));
        assert_eq!(s.stepped(&same, true), Some(serde_json::json!(5)));
        assert_eq!(s.stepped(&serde_json::json!(5), false), Some(same.clone()));
        assert_eq!(
            s.stepped(&serde_json::json!(60), true),
            Some(serde_json::json!(60))
        );
        let json = s.to_json();
        assert_eq!(json["first"]["value"], same);
        assert_eq!(json["kind"], "number");
    }

    #[test]
    fn values_read_aloud_parse_and_step() {
        let schema = SettingsSchema::generate();
        let rate = schema.get("speech.rate").unwrap();
        assert_eq!(
            rate.describe(&serde_json::json!(300)),
            "300 words per minute"
        );
        assert_eq!(rate.parse("320"), Ok(serde_json::json!(320)));
        assert!(rate.parse("5").unwrap_err().contains("outside 50 to 900"));
        assert_eq!(
            rate.stepped(&serde_json::json!(890), true),
            Some(serde_json::json!(900))
        );
        let speed = schema.get("highlight.speed").unwrap();
        assert_eq!(
            speed.stepped(&serde_json::json!(1.0), true),
            Some(serde_json::json!(1.1))
        );
        let g = schema.get("highlight.granularity").unwrap();
        assert_eq!(
            g.describe(&serde_json::json!("both")),
            "the word and the sentence"
        );
        assert_eq!(g.parse("The sentence"), Ok(serde_json::json!("sentence")));
        let dict = schema.get("speech.eci.dictionaries").unwrap();
        assert_eq!(dict.describe(&Value::Bool(true)), "on");
        assert_eq!(
            dict.parse("C:\\dicts"),
            Ok(Value::String("C:\\dicts".into()))
        );
        let folders = schema.get("library.folders").unwrap();
        assert_eq!(folders.parse("a; b ;"), Ok(serde_json::json!(["a", "b"])));
        let voices = schema.get("speech.favorite_voices").unwrap();
        assert_eq!(voices.parse("a, b ,"), Ok(serde_json::json!(["a", "b"])));
        let voice = schema.get("speech.voice").unwrap();
        assert_eq!(voice.parse(" "), Ok(Value::Null));
        assert_eq!(voice.describe(&Value::Null), "not set");
        assert!(schema.get("display.theme_explicit").unwrap().internal);
        assert_eq!(fallback_label("display.tab_width"), "Tab width");
    }

    #[test]
    fn a_folder_with_a_comma_survives_a_round_trip() {
        let schema = SettingsSchema::generate();
        let folders = schema.get("library.folders").unwrap();
        let typed = "Readings, Fall 2026; Notes";
        let value = folders.parse(typed).unwrap();
        assert_eq!(value, serde_json::json!(["Readings, Fall 2026", "Notes"]));
        assert_eq!(folders.edit_text(&value), typed);
        assert_eq!(folders.parse(&folders.edit_text(&value)), Ok(value.clone()));
        // Through the settings file and back.
        let dir = tempfile::tempdir().unwrap();
        let store =
            textweaver_store::SettingsStore::new(textweaver_store::Paths::under(dir.path()));
        let mut s = textweaver_store::Settings::default();
        s.library.folders = serde_json::from_value(value.clone()).unwrap();
        store.save(&s).unwrap();
        let loaded = store.load().0;
        let back = serde_json::to_value(&loaded.library.folders).unwrap();
        assert_eq!(folders.edit_text(&back), typed);
    }

    #[test]
    fn the_schema_as_json_has_what_a_dialog_needs() {
        let j = SettingsSchema::generate().to_json();
        let rate = j
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["path"] == "speech.rate")
            .unwrap();
        assert_eq!(rate["kind"], "number");
        assert_eq!(rate["unit"], "words per minute");
        assert_eq!(rate["label"], "Rate");
    }

    /// Units read grammatically: "1 word", "2 words", "1.5 seconds", never
    /// "1 words" (the words report, QW4), in English and the others.
    #[test]
    fn units_agree_with_the_number() {
        let schema = SettingsSchema::generate();
        let en = Catalog::english();
        for s in &schema.settings {
            let SettingKind::Number { unit, .. } = &s.kind else {
                continue;
            };
            if unit.is_empty() {
                continue;
            }
            let one = s.describe_in(&en, &serde_json::json!(1));
            let unit_said = one.trim_start_matches("1 ");
            let plural = [
                "words", "rows", "times", "lines", "seconds", "steps", "points",
            ];
            assert!(
                !plural.contains(&unit_said) && !unit_said.ends_with(" words per minute"),
                "{}: {one}",
                s.path
            );
        }
        let lead = schema.get("highlight.lead_words").unwrap();
        assert_eq!(lead.describe(&serde_json::json!(1)), "1 word");
        assert_eq!(lead.describe(&serde_json::json!(3)), "3 words");
        let rows = schema.get("reading_aids.ruler.rows_above").unwrap();
        assert_eq!(rows.describe(&serde_json::json!(1)), "1 row");
        assert_eq!(rows.describe(&serde_json::json!(0)), "0 rows");
        // A multiple of the font size has no unit: its help says what it is.
        let spacing = schema
            .get("reading_aids.spacing.paragraph_spacing")
            .unwrap();
        assert_eq!(spacing.describe(&serde_json::json!(1)), "1");
        let de = Catalog::builtin("de").unwrap();
        assert_eq!(lead.describe_in(&de, &serde_json::json!(1)), "1 Wort");
        assert_eq!(lead.describe_in(&de, &serde_json::json!(2)), "2 Wörter");
        // The palette is counted, never shown as raw data; a SAPI voice
        // shows its name, not its registry path.
        let palette = schema.get("highlight.palette").unwrap();
        assert_eq!(
            palette.describe(&serde_json::json!([{"name": "important"}, {"name": "define"}])),
            "2 entries"
        );
        let voice = schema.get("speech.voice").unwrap();
        let sapi = r"x64:HKEY_LOCAL_MACHINE\SOFTWARE\Tokens\OpenEVV-AdultMale1";
        assert_eq!(
            voice.describe(&serde_json::json!(sapi)),
            "OpenEVV-AdultMale1"
        );
    }
}
